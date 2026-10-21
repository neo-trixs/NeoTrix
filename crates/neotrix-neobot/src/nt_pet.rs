//! 桌宠内容 —— 宠物清单 / 资源包导入 / 精灵图供给。
//!
//! # 与上游的关系
//!
//! 协议与校验语义取自 `dsh-harness-desktop 0.19.1` 的
//! `src-tauri/src/bridge/pet.rs`（MIT）：包上限、manifest 规则、
//! 网格推断、错误码字面量（`PET_*`）全部对齐 —— 前端按这些字面量
//! 分支，改一个词就是改一次前端行为。
//!
//! # 本文件只做纯函数
//!
//! 全部函数收显式 `root: &Path`（`<data_dir>/pets/<source>`），
//! 不读环境、不碰 Tauri —— `data_dir` 的拼法是 app 壳的事
//! （`apps/neobot-desktop`），库里拼路径等于把「桌面建的 CLI 看不见」
//! 那类 bug 再造一次。调用方见 app 侧 `pet.rs`。
//!
//! # 安全边界（与上游同）
//!
//! ① 包 32MB / 条目 512 / 解后 128MB 三道 cap；② zip 内链接条目直接拒
//! （`enclosed_name` 防 zip-slip 只是第一层）；③ manifest id 限
//! `1..=64 ascii [a-z0-9-_]`；④ 相对路径拒绝 `\`、`:`、NUL、绝对路径与 `..`。
//! 任何一条放宽，导入包就从「换皮肤」变成「写任意文件」。

use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

use base64::Engine as _;
use serde::{Deserialize, Serialize};

/// 导入包上限（压缩后）。与上游同。
pub const PET_PACKAGE_MAX_BYTES: usize = 32 * 1024 * 1024;
/// 导入包条目上限。与上游同。
pub const PET_PACKAGE_MAX_ENTRIES: usize = 512;
/// 导入包解后上限。与上游同。
pub const PET_PACKAGE_MAX_UNCOMPRESSED_BYTES: u64 = 128 * 1024 * 1024;
/// `pet.json` 上限。与上游同。
pub const PET_MANIFEST_MAX_BYTES: u64 = 64 * 1024;
/// 精灵图上限。与上游同。
pub const PET_SPRITESHEET_MAX_BYTES: u64 = 8 * 1024 * 1024;
const PET_SPRITE_V1: u8 = 1;
const PET_SPRITE_V2: u8 = 2;
const PET_SPRITE_COLUMNS: u8 = 8;
const PET_SPRITE_V1_ROWS: u8 = 9;
const PET_SPRITE_V2_ROWS: u8 = 11;
const PET_SPRITESHEET_MAX_DIMENSION: u32 = 16_384;
const PET_SPRITESHEET_MAX_PIXELS: u64 = 64 * 1024 * 1024;

/// 宠物来源（目录名即取值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetSource {
    Chat,
    Codex,
}

impl PetSource {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "chat" => Ok(Self::Chat),
            "codex" => Ok(Self::Codex),
            _ => Err("PET_SOURCE_INVALID: source must be chat|codex".to_owned()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Codex => "codex",
        }
    }
}

/// `pet.json` 受支持字段（camelCase；与上游同）。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PetManifest {
    pub id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sprite_version_number: Option<u8>,
    pub spritesheet_path: String,
}

/// 列表项（来源限定 id，避免 chat/codex 同名覆盖；与上游同形）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PetListItem {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub thumbnail: Option<String>,
    pub source: String,
}

/// 精灵图资产（data URL 直渲染；与上游同形）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PetAsset {
    pub id: String,
    pub spritesheet: String,
    pub sprite_version_number: u8,
    pub columns: u8,
    pub rows: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpriteGrid {
    version: u8,
    columns: u8,
    rows: u8,
}

pub fn valid_manifest_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn validate_manifest_id(id: &str) -> Result<(), String> {
    if valid_manifest_id(id) {
        Ok(())
    } else {
        Err("PET_ID_INVALID: manifest id must be 1..=64 ascii letters/digits/-/_".to_owned())
    }
}

pub fn qualified_id(source: PetSource, manifest_id: &str) -> String {
    format!("{}:{manifest_id}", source.as_str())
}

/// `source:manifest_id` 解析（`get_pet_asset` 的 id 形态；与上游同）。
pub fn parse_qualified_id(id: &str) -> Result<(PetSource, &str), String> {
    let (source, manifest_id) = id
        .split_once(':')
        .ok_or_else(|| "PET_ID_INVALID: filesystem pet id must be source-qualified".to_owned())?;
    let source = PetSource::parse(source)?;
    validate_manifest_id(manifest_id)?;
    Ok((source, manifest_id))
}

/// 相对路径守卫（与上游 `safe_relative_path` 同规则）。
fn safe_relative_path(value: &str) -> Result<PathBuf, String> {
    if value.is_empty() || value.contains('\0') || value.contains('\\') || value.contains(':') {
        return Err("PET_PATH_INVALID: path must be a plain relative path".to_owned());
    }
    let path = Path::new(value);
    if path.is_absolute() {
        return Err("PET_PATH_INVALID: absolute paths are not allowed".to_owned());
    }
    for comp in path.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err("PET_PATH_INVALID: .. and prefixes are not allowed".to_owned()),
        }
    }
    Ok(path.to_path_buf())
}

/// 跟随符号链接后仍必须留在目录内（与上游 `contained_file` 同）。
fn contained_file(directory: &Path, relative: &str) -> Result<PathBuf, String> {
    let target = directory.join(safe_relative_path(relative)?);
    // 链接不存在时 canonicalize 报错 ⇒ 按「不在目录内」处理，不区分。
    let canon_dir = directory.canonicalize().unwrap_or_else(|_| directory.to_path_buf());
    let canon_target = target.canonicalize().map_err(|_| {
        "PET_PATH_INVALID: target does not exist inside pet directory".to_owned()
    })?;
    if !canon_target.starts_with(&canon_dir) {
        return Err("PET_PATH_INVALID: target escapes pet directory".to_owned());
    }
    Ok(canon_target)
}

fn read_bounded_file(path: &Path, cap: u64, code: &str) -> Result<Vec<u8>, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("{code}: {e}"))?;
    let mut buf = Vec::new();
    // take +1：读满 cap+1 即超限（与「正好 cap」区分）。
    let n = f
        .take(cap + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("{code}: {e}"))?;
    if n as u64 > cap {
        return Err(format!("{code}: file exceeds {cap} bytes"));
    }
    Ok(buf)
}

fn parse_manifest_bytes(bytes: &[u8]) -> Result<PetManifest, String> {
    let manifest: PetManifest = serde_json::from_slice(bytes)
        .map_err(|e| format!("PET_MANIFEST_INVALID: invalid pet.json: {e}"))?;
    validate_manifest_id(&manifest.id)?;
    if let Some(version) = manifest.sprite_version_number {
        if version != PET_SPRITE_V1 && version != PET_SPRITE_V2 {
            return Err(format!(
                "PET_SPRITE_VERSION_UNSUPPORTED: spriteVersionNumber must be {PET_SPRITE_V1} or {PET_SPRITE_V2}"
            ));
        }
    }
    safe_relative_path(&manifest.spritesheet_path)?;
    Ok(manifest)
}

fn read_manifest(directory: &Path) -> Result<PetManifest, String> {
    let bytes = read_bounded_file(
        &directory.join("pet.json"),
        PET_MANIFEST_MAX_BYTES,
        "PET_MANIFEST_READ_FAILED",
    )?;
    parse_manifest_bytes(&bytes)
}

/// 图集尺寸 sniff（PNG IHDR + WebP VP8X/VP8L/VP8；与上游同规则）。
///
/// 只读文件头，不解码像素 —— 8MB 的图集解码一次只为量尺寸是浪费，
/// 且解码器是比头解析大得多的攻击面。
/// 从字节流读大端 `u32`（PNG IHDR 的宽/高）。
///
/// 刻意用 `get(..)` 而非 `[..]` 索引：**切片越界本身就是 panic**，
/// `try_into().unwrap()` 是**第二层** panic ⇒ 两层都去掉。
fn be32_at(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..at + 4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_be_bytes)
}

fn spritesheet_dimensions(
    bytes: &[u8],
    declared: Option<u8>,
) -> Result<(&'static str, SpriteGrid), String> {
    let (mime, width, height) = if bytes.len() >= 24 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        if bytes.get(12..16) != Some(b"IHDR".as_slice()) {
            return Err("PET_ASSET_FORMAT_INVALID: PNG is missing IHDR".to_owned());
        }
        (
            "image/png",
            // 原为 `bytes[16..20].try_into().unwrap()`：
            //   **切片本身也会 panic**（越界），`unwrap` 只是第二层 panic。
            //   ⇒ 用 `get(..)` + `ok_or(..)?`：越界返回 `Err`，与函数签名一致。
            be32_at(bytes, 16).ok_or("PET_ASSET_FORMAT_INVALID: PNG 宽字段越界")?,
            be32_at(bytes, 20).ok_or("PET_ASSET_FORMAT_INVALID: PNG 高字段越界")?,
        )
    } else if bytes.len() >= 30 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let chunk = &bytes[12..16];
        let (width, height) = match chunk {
            b"VP8X" if bytes.len() >= 30 => (
                1 + u32::from(bytes[24]) + (u32::from(bytes[25]) << 8) + (u32::from(bytes[26]) << 16),
                1 + u32::from(bytes[27]) + (u32::from(bytes[28]) << 8) + (u32::from(bytes[29]) << 16),
            ),
            b"VP8L" if bytes.len() >= 25 && bytes[20] == 0x2f => (
                1 + u32::from(bytes[21]) + ((u32::from(bytes[22]) & 0x3f) << 8),
                1 + (u32::from(bytes[22]) >> 6)
                    + (u32::from(bytes[23]) << 2)
                    + ((u32::from(bytes[24]) & 0x0f) << 10),
            ),
            b"VP8 " if bytes.len() >= 30 && bytes[23..26] == [0x9d, 0x01, 0x2a] => (
                u32::from(u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3fff),
                u32::from(u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3fff),
            ),
            _ => {
                return Err(
                    "PET_ASSET_FORMAT_INVALID: unsupported or malformed WebP header".to_owned(),
                )
            }
        };
        ("image/webp", width, height)
    } else {
        return Err("PET_ASSET_FORMAT_INVALID: spritesheet must be PNG or WebP".to_owned());
    };

    let pixels = u64::from(width) * u64::from(height);
    if width == 0
        || height == 0
        || width > PET_SPRITESHEET_MAX_DIMENSION
        || height > PET_SPRITESHEET_MAX_DIMENSION
        || pixels > PET_SPRITESHEET_MAX_PIXELS
    {
        return Err(format!(
            "PET_ASSET_DIMENSIONS_INVALID: spritesheet dimensions exceed {PET_SPRITESHEET_MAX_DIMENSION}px or {PET_SPRITESHEET_MAX_PIXELS} pixels"
        ));
    }
    Ok((mime, sprite_grid(declared, width, height)?))
}

/// 由图集高度定网格（声明只在两布局都整除时消歧；与上游同）。
fn sprite_grid(declared: Option<u8>, width: u32, height: u32) -> Result<SpriteGrid, String> {
    if !width.is_multiple_of(u32::from(PET_SPRITE_COLUMNS)) {
        return Err(format!(
            "PET_ASSET_DIMENSIONS_INVALID: spritesheet width must be divisible by {PET_SPRITE_COLUMNS} columns"
        ));
    }
    let v1 = height.is_multiple_of(u32::from(PET_SPRITE_V1_ROWS));
    let v2 = height.is_multiple_of(u32::from(PET_SPRITE_V2_ROWS));
    let version = match (v1, v2) {
        (false, false) => {
            return Err(format!(
                "PET_ASSET_DIMENSIONS_INVALID: spritesheet height must be divisible by {PET_SPRITE_V1_ROWS} (v1) or {PET_SPRITE_V2_ROWS} (v2) rows"
            ))
        }
        (true, false) => PET_SPRITE_V1,
        (false, true) => PET_SPRITE_V2,
        (true, true) => declared.unwrap_or(PET_SPRITE_V2),
    };
    Ok(SpriteGrid {
        version,
        columns: PET_SPRITE_COLUMNS,
        rows: if version == PET_SPRITE_V1 {
            PET_SPRITE_V1_ROWS
        } else {
            PET_SPRITE_V2_ROWS
        },
    })
}

fn read_spritesheet(
    directory: &Path,
    relative: &str,
    declared: Option<u8>,
) -> Result<(String, SpriteGrid), String> {
    let path = contained_file(directory, relative)?;
    let bytes = read_bounded_file(&path, PET_SPRITESHEET_MAX_BYTES, "PET_ASSET_READ_FAILED")?;
    let (mime, grid) = spritesheet_dimensions(&bytes, declared)?;
    Ok((
        format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)),
        grid,
    ))
}

fn immediate_pet_directories(root: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = match std::fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("PET_ROOT_READ_FAILED: {e}")),
    };
    let mut out = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("PET_ROOT_READ_FAILED: {e}"))?;
        let path = entry.path();
        // 跟随链接判定：链接进来的目录不算宠物目录（与上游 `path_exists_including_symlink` 同纪律）。
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir && !path.is_symlink() {
            out.push(path);
        }
    }
    Ok(out)
}

fn manifest_to_list_item(source: PetSource, directory: &Path, manifest: PetManifest) -> PetListItem {
    let name = manifest
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(&manifest.id)
        .to_owned();
    let description = manifest
        .description
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());
    // 缩略图失败即无缩略图，不拦整条列表 —— 一张坏图不该让十个宠物消失。
    let thumbnail = read_spritesheet(directory, &manifest.spritesheet_path, manifest.sprite_version_number)
        .map(|(url, _)| url)
        .ok();
    PetListItem {
        id: qualified_id(source, &manifest.id),
        name,
        description,
        thumbnail,
        source: source.as_str().to_owned(),
    }
}

/// 列出某来源的宠物（坏 manifest 的目录跳过；与上游 `list_pets` 同策略）。
///
/// 跳过不是吞错：`read_manifest` 失败的目录不是宠物（缺 pet.json），
///
/// 列出来才是错 —— 界面会显示一个点不开的东西。
pub fn list_pets(root: &Path, source: PetSource) -> Result<Vec<PetListItem>, String> {
    let mut items = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for directory in immediate_pet_directories(root)? {
        let Ok(manifest) = read_manifest(&directory) else {
            continue;
        };
        let id = qualified_id(source, &manifest.id);
        if ids.insert(id) {
            items.push(manifest_to_list_item(source, &directory, manifest));
        }
    }
    items.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(items)
}

/// 按限定 id 找宠物目录（与上游 `find_pet_directory` 同）。
pub fn find_pet_directory(root: &Path, manifest_id: &str) -> Result<Option<(PathBuf, PetManifest)>, String> {
    for directory in immediate_pet_directories(root)? {
        let Ok(manifest) = read_manifest(&directory) else {
            continue;
        };
        if manifest.id == manifest_id {
            return Ok(Some((directory, manifest)));
        }
    }
    Ok(None)
}

/// 读精灵图资产（data URL 直渲染；与上游 `get_pet_asset` 同）。
pub fn pet_asset(root: &Path, source: PetSource, manifest_id: &str) -> Result<PetAsset, String> {
    let (directory, manifest) = find_pet_directory(root, manifest_id)?.ok_or_else(|| {
        format!("PET_NOT_FOUND: pet {} was not found", qualified_id(source, manifest_id))
    })?;
    let (spritesheet, grid) = read_spritesheet(
        &directory,
        &manifest.spritesheet_path,
        manifest.sprite_version_number,
    )?;
    Ok(PetAsset {
        id: qualified_id(source, &manifest.id),
        spritesheet,
        sprite_version_number: grid.version,
        columns: grid.columns,
        rows: grid.rows,
    })
}

/// 导入资源包（base64 zip；与上游 `import_pet` 同规则）。
///
/// 包内必须有且仅有一个 `pet.json`（包装目录不限层）；同 id 已存在即拒；
/// 暂存目录失败即清，不留 `.staging` 垃圾。
pub fn import_pet(root: &Path, name: &str, data: &str) -> Result<PetListItem, String> {
    // 前端协议仍带文件名，但它是不可信展示数据（Unicode/空格），只用于报错文案。
    let _ = name;
    let encoded_limit = PET_PACKAGE_MAX_BYTES.div_ceil(3) * 4;
    if data.len() > encoded_limit {
        return Err(format!(
            "PET_PACKAGE_TOO_LARGE: pet package must not exceed {PET_PACKAGE_MAX_BYTES} compressed bytes"
        ));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.as_bytes())
        .map_err(|e| format!("PET_PACKAGE_DECODE_FAILED: invalid base64 payload: {e}"))?;
    if bytes.len() > PET_PACKAGE_MAX_BYTES {
        return Err(format!(
            "PET_PACKAGE_TOO_LARGE: pet package must not exceed {PET_PACKAGE_MAX_BYTES} compressed bytes"
        ));
    }

    let staging_root = root.join(".staging");
    std::fs::create_dir_all(&staging_root)
        .map_err(|e| format!("PET_STAGING_FAILED: {e}"))?;
    let staging = staging_root.join(uuid::Uuid::new_v4().to_string());
    let result = import_pet_staged(root, &staging, &bytes);
    // 暂存无论成败都清：失败留下的半包下次会被当成宠物目录扫描。
    let _ = std::fs::remove_dir_all(&staging);
    result
}

fn import_pet_staged(root: &Path, staging: &Path, bytes: &[u8]) -> Result<PetListItem, String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("PET_ARCHIVE_INVALID: {e}"))?;
    if archive.len() > PET_PACKAGE_MAX_ENTRIES {
        return Err(format!(
            "PET_ARCHIVE_TOO_MANY_ENTRIES: at most {PET_PACKAGE_MAX_ENTRIES} entries"
        ));
    }
    let mut total_uncompressed: u64 = 0;
    let mut entries: Vec<(PathBuf, bool)> = Vec::new();
    for i in 0..archive.len() {
        let file = archive
            .by_index(i)
            .map_err(|e| format!("PET_ARCHIVE_INVALID: {e}"))?;
        // 链接条目直接拒（`enclosed_name` 只防 `..`，不防链接本身）。
        let enclosed = file
            .enclosed_name()
            .ok_or_else(|| "PET_ARCHIVE_LINK_FORBIDDEN: archive links are not allowed".to_owned())?;
        if let Some(mode) = file.unix_mode() {
            let file_type = mode & 0o170000;
            if file_type != 0 && file_type != 0o040000 && file_type != 0o100000 {
                return Err("PET_ARCHIVE_LINK_FORBIDDEN: archive links are not allowed".to_owned());
            }
        }
        let is_dir = file.is_dir();
        let rel = enclosed.to_path_buf();
        if is_dir {
            std::fs::create_dir_all(staging.join(&rel))
                .map_err(|e| format!("PET_STAGING_FAILED: {e}"))?;
        } else {
            total_uncompressed = total_uncompressed.saturating_add(file.size());
            if total_uncompressed > PET_PACKAGE_MAX_UNCOMPRESSED_BYTES {
                return Err(format!(
                    "PET_ARCHIVE_TOO_LARGE: uncompressed payload exceeds {PET_PACKAGE_MAX_UNCOMPRESSED_BYTES} bytes"
                ));
            }
            if let Some(parent) = staging.join(&rel).parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("PET_STAGING_FAILED: {e}"))?;
            }
            // take +1：与 read_bounded_file 同一手法，区分「正好 cap」与超限。
            let mut out = std::fs::File::create(staging.join(&rel))
                .map_err(|e| format!("PET_STAGING_FAILED: {e}"))?;
            let mut limited = file.take(PET_PACKAGE_MAX_UNCOMPRESSED_BYTES + 1);
            let mut buf = [0u8; 8192];
            let mut written: u64 = 0;
            loop {
                let n = limited.read(&mut buf).map_err(|e| format!("PET_ARCHIVE_INVALID: {e}"))?;
                if n == 0 {
                    break;
                }
                written += n as u64;
                if written > PET_PACKAGE_MAX_UNCOMPRESSED_BYTES {
                    return Err(format!(
                        "PET_ARCHIVE_TOO_LARGE: uncompressed payload exceeds {PET_PACKAGE_MAX_UNCOMPRESSED_BYTES} bytes"
                    ));
                }
                out.write_all(&buf[..n])
                    .map_err(|e| format!("PET_STAGING_FAILED: {e}"))?;
            }
        }
        entries.push((rel, is_dir));
    }

    // 包内有且仅有一个 pet.json（包装目录不限；元数据条目忽略；与上游同）。
    let mut manifests = Vec::new();
    for (rel, is_dir) in &entries {
        if *is_dir || ignored_archive_entry(rel) {
            continue;
        }
        if rel.file_name().and_then(|v| v.to_str()) == Some("pet.json") {
            manifests.push(rel.clone());
        }
    }
    if manifests.len() != 1 {
        return Err("PET_MANIFEST_INVALID: package must contain exactly one pet.json".to_owned());
    }
    let manifest_rel = &manifests[0];
    let manifest_dir = staging.join(manifest_rel.parent().unwrap_or_else(|| Path::new("")));
    let manifest_bytes = read_bounded_file(
        &manifest_dir.join("pet.json"),
        PET_MANIFEST_MAX_BYTES,
        "PET_MANIFEST_READ_FAILED",
    )?;
    let manifest = parse_manifest_bytes(&manifest_bytes)?;
    // 精灵图必须在包里可读 —— 读不出来等于导入一个点不开的宠物。
    let _ = read_spritesheet(
        &manifest_dir,
        &manifest.spritesheet_path,
        manifest.sprite_version_number,
    )?;
    let target = root.join(&manifest.id);
    if target.exists() || target.is_symlink() {
        return Err(format!("PET_ALREADY_IMPORTED: pet {} already exists", manifest.id));
    }
    if find_pet_directory(root, &manifest.id)?.is_some() {
        return Err(format!("PET_ALREADY_IMPORTED: pet {} already exists", manifest.id));
    }
    std::fs::rename(&manifest_dir, &target).map_err(|e| format!("PET_IMPORT_FAILED: {e}"))?;
    Ok(PetListItem {
        id: format!("codex:{}", manifest.id),
        name: manifest.display_name.unwrap_or_else(|| manifest.id.clone()),
        description: manifest.description,
        thumbnail: None,
        source: "codex".to_owned(),
    })
}

/// 归档里与宠物无关的条目（与上游 `ignored_archive_entry` 同）。
fn ignored_archive_entry(path: &Path) -> bool {
    path.components().any(|component| {
        let Component::Normal(part) = component else {
            return true;
        };
        let name = part.to_string_lossy();
        matches!(
            name.as_ref(),
            "__MACOSX" | ".DS_Store" | "Thumbs.db" | "desktop.ini" | ".staging"
        ) || name.starts_with("._")
    })
}

/// 内置海豚播种：`pets/codex/neobot-dolphin/` 缺席即写 pet.json + 精灵图。
///
/// 种子只写一次：已存在（用户删了重装/自己改过）绝不覆盖 ——
/// 覆盖等于把用户的修改回滚掉，而调用方以为只是「确保存在」.
///
/// 静态单帧特例：种子图是方形图标，不是 8 列动画表，
/// 落盘时不走动画网格校验（方图过不了 8×9/11 整除）。
/// 这是对上游校验的有意偏离：上游只有动画表，没有静态图；
/// 硬把方图塞进网格会切出碎帧。1×1 在组件里能否渲染**待目检**
/// （与 WKWebView 真机验证同一缺口），但落盘形状可测。
pub fn seed_dolphin(root: &Path, png_bytes: &[u8]) -> Result<bool, String> {
    let target = root.join("neobot-dolphin");
    if target.exists() || target.is_symlink() {
        return Ok(false);
    }
    // PNG 头先验：非 PNG/坏头直接拒，不写半个种子。
    if png_bytes.len() < 24 || !png_bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("PET_SEED_FAILED: seed image is not a PNG".to_owned());
    }
    let staging = root.join(".staging-seed");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| format!("PET_SEED_FAILED: {e}"))?;
    let result = (|| -> Result<bool, String> {
        std::fs::write(staging.join("spritesheet.png"), png_bytes)
            .map_err(|e| format!("PET_SEED_FAILED: {e}"))?;
        let manifest = PetManifest {
            id: "neobot-dolphin".to_owned(),
            display_name: Some("海豚".to_owned()),
            description: Some("NeoBot 内置".to_owned()),
            sprite_version_number: Some(PET_SPRITE_V1),
            spritesheet_path: "spritesheet.png".to_owned(),
        };
        let body = serde_json::to_string_pretty(&pet_manifest_json(&manifest))
            .map_err(|e| format!("PET_SEED_FAILED: {e}"))?;
        std::fs::write(staging.join("pet.json"), body)
            .map_err(|e| format!("PET_SEED_FAILED: {e}"))?;
        // 回读只验 manifest 合法（id/路径），不验动画网格 —— 静态单帧无网格可言。
        let _ = read_manifest(&staging)?;
        std::fs::rename(&staging, &target).map_err(|e| format!("PET_SEED_FAILED: {e}"))?;
        Ok(true)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

/// 种子资产的静态网格（1×1：整张即一帧；与 `seed_dolphin` 落盘配套）。
///
/// 这不是推断出来的，是声明：种子图没有动画网格可言。
/// 调用方（app 侧 `get_pet_asset`）对种子 id 走这条，不走 `pet_asset` 的网格校验.
pub fn seed_dolphin_grid() -> (u8, u8, u8) {
    (PET_SPRITE_V1, 1, 1)
}

/// `PetManifest` 的 camelCase JSON 形（种子写盘用；读侧由 serde 担）。
fn pet_manifest_json(m: &PetManifest) -> serde_json::Value {
    serde_json::json!({
        "id": m.id,
        "displayName": m.display_name,
        "description": m.description,
        "spriteVersionNumber": m.sprite_version_number,
        "spritesheetPath": m.spritesheet_path,
    })
}

// ── 运动学（dsh-pet MIT 移植，2026-10-19）──────────────────────────────
//
// 来源：dsh-pet（MIT，Copyright (c) 2026 PC2005-cloud）的
// `src/shared/{physics,displays,motion,pickers}.ts`。这里只搬纯计算，
// 不搬 DOM / rAF / 配置读取；坐标语义与上游一致：抛掷状态 = 宠物包围盒
// 左上角像素坐标，速度单位 px/s。宠物包围盒宽高比固定 9:16
// （高 = 宽 × 9/16，与上游舞台几何一致）。
//
// 语义要点（改之前先读上游注释）：
// ① 多屏是**工作区并集**，不是外接矩形：外接矩形里的空洞是墙，不是地面。
// ② 跨屏放行无状态：越界侧探一像素，有邻屏就原样放行（不改位置、不改归属）；
//    探测用**完整面板**（含任务栏），反弹/休息线仍按工作区（脚不踩任务栏）。
// ③ 松手初速 = 端点均值与峰值加权 + 末段加速度增益，再过软上限、乘总力度；
//    停手过久 / 窗口过短 / 低于死区都返回 None（温柔放下）。
// ④ 所有函数无副作用；随机性由调用方以 `r ∈ [0,1)` 传入，便于单测复现。

/// 轴对齐矩形（与上游 `Rect` 同形；单位由调用方决定）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// 矩形右缘（不含）。
pub fn pet_rect_right(r: PetRect) -> f64 {
    r.x + r.width
}

/// 矩形下缘（不含）。
pub fn pet_rect_bottom(r: PetRect) -> f64 {
    r.y + r.height
}

/// 点是否落在矩形内（右/下缘不含：相邻两屏缝隙为 0 时点归左/上那块）。
pub fn pet_point_in_rect(r: PetRect, x: f64, y: f64) -> bool {
    x >= r.x && x < pet_rect_right(r) && y >= r.y && y < pet_rect_bottom(r)
}

/// 点被哪块屏覆盖；无则 -1。重叠时取列表中第一块（与 Chromium「先发现者优先」一致）。
pub fn pet_index_at_point(rects: &[PetRect], x: f64, y: f64) -> i32 {
    for (i, r) in rects.iter().enumerate() {
        if pet_point_in_rect(*r, x, y) {
            return i as i32;
        }
    }
    -1
}

/// 点到矩形的最短距离平方（点在矩形内为 0）。
fn pet_dist_to_rect_sq(r: PetRect, x: f64, y: f64) -> f64 {
    let dx = (r.x - x).max(0.0).max(x - pet_rect_right(r));
    let dy = (r.y - y).max(0.0).max(y - pet_rect_bottom(r));
    dx * dx + dy * dy
}

/// 离点最近的屏下标（空列表 -1）。用于宠物落在空洞里时归位。
pub fn pet_nearest_index(rects: &[PetRect], x: f64, y: f64) -> i32 {
    let mut best = -1;
    let mut best_d = f64::INFINITY;
    for (i, r) in rects.iter().enumerate() {
        let d = pet_dist_to_rect_sq(*r, x, y);
        if d < best_d {
            best_d = d;
            best = i as i32;
        }
    }
    best
}

/// 点所在屏；不在任何屏上时取最近的那块（列表为空则 None）。
pub fn pet_resolve_rect(rects: &[PetRect], x: f64, y: f64) -> Option<PetRect> {
    let hit = pet_index_at_point(rects, x, y);
    if hit >= 0 {
        return rects.get(hit as usize).copied();
    }
    let nearest = pet_nearest_index(rects, x, y);
    if nearest < 0 {
        None
    } else {
        rects.get(nearest as usize).copied()
    }
}

/// 把点夹进指定矩形（右/下缘留 1px，保证夹取结果仍满足 `pet_point_in_rect`）。
pub fn pet_clamp_point_in_rect(r: PetRect, x: f64, y: f64) -> (f64, f64) {
    (
        x.clamp(r.x, pet_rect_right(r) - 1.0),
        y.clamp(r.y, pet_rect_bottom(r) - 1.0),
    )
}

/// 把点夹进并集：已在并集内原样返回，否则夹进最近的那块屏（空列表原样返回）。
pub fn pet_clamp_point_to_region(rects: &[PetRect], x: f64, y: f64) -> (f64, f64) {
    if pet_index_at_point(rects, x, y) >= 0 {
        return (x, y);
    }
    let nearest = pet_nearest_index(rects, x, y);
    if nearest < 0 {
        return (x, y);
    }
    rects
        .get(nearest as usize)
        .map_or((x, y), |r| pet_clamp_point_in_rect(*r, x, y))
}

/// 外接矩形（空列表返回 0×0；只作诊断/坐标系基准，边界判定一律走并集）。
pub fn pet_bounding_rect(rects: &[PetRect]) -> PetRect {
    if rects.is_empty() {
        return PetRect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
    }
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for r in rects {
        x0 = x0.min(r.x);
        y0 = y0.min(r.y);
        x1 = x1.max(pet_rect_right(*r));
        y1 = y1.max(pet_rect_bottom(*r));
    }
    PetRect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    }
}

/// 外接矩形中不属于任何屏的面积占比 0~1（矩形不重叠时精确；诊断用）。
pub fn pet_region_hole_ratio(rects: &[PetRect]) -> f64 {
    let hull = pet_bounding_rect(rects);
    let hull_area = hull.width * hull.height;
    if hull_area <= 0.0 {
        return 0.0;
    }
    let region_area: f64 = rects.iter().map(|r| r.width * r.height).sum();
    (1.0 - region_area / hull_area).max(0.0)
}

/// 抛掷物理参数（默认值 = 上游 `DEFAULT_PHYSICS` 的五个纯手感字段）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetPhysicsParams {
    /// 重力加速度（px/s²）；0 = 无重力。
    pub gravity: f64,
    /// 碰墙/碰地恢复系数 0~1。
    pub restitution: f64,
    /// 地面水平摩擦（/s）。
    pub ground_friction: f64,
    /// 顶部是否反弹；false = 顶部无边界（可飞出屏幕，靠重力落回）。
    pub ceiling_bounce: bool,
    /// 总力度：初速、软上限、死区整体线性缩放（> 0）。
    pub throw_power: f64,
}

impl Default for PetPhysicsParams {
    fn default() -> Self {
        Self {
            gravity: 1400.0,
            restitution: 0.78,
            ground_friction: 2.5,
            ceiling_bounce: true,
            throw_power: 1.0,
        }
    }
}

/// 拖拽弹簧刚度：越大跟手越紧。
pub const PET_SPRING_K: f64 = 200.0;
/// 拖拽弹簧阻尼：ζ = c/(2√k) ≈ 1.06，过阻尼不 overshoot。
pub const PET_SPRING_C: f64 = 30.0;
/// 拖拽轨迹保留窗口（ms）：只留最近这一段做初速估算。
pub const PET_TRAIL_KEEP_MS: f64 = 200.0;
/// 初速估算窗口（ms）。
pub const PET_RELEASE_WINDOW_MS: f64 = 150.0;
/// 松手前停顿超过它 = 温柔放下（不带残余速度）。
pub const PET_RELEASE_STALE_MS: f64 = 150.0;
/// 窗口太短视为不可估算（ms）。
pub const PET_MIN_SPAN_MS: f64 = 20.0;
/// 分段速度的最小 dt（ms）：过密采样向前合并，防抖动放大成虚假峰值。
pub const PET_SEG_MIN_DT_MS: f64 = 8.0;
/// 低于此速度 = 不抛（原地放下），px/s。
pub const PET_DEAD_ZONE_SPEED: f64 = 500.0;
/// 甩出速度软上限（px/s）：`cap*(1-e^(-s/cap))`，渐近不超过 cap。
pub const PET_MAX_THROW_SPEED: f64 = 3600.0;
/// 初速大小 = 端点均值*(1-w) + 窗口峰值*w。
pub const PET_PEAK_WEIGHT: f64 = 0.5;
/// 参考加速度（px/s²）：末段加速达到它即吃满增益。
pub const PET_ACCEL_REF: f64 = 8000.0;
/// 加速度增益上限：仍在加速的甩动最多放大 60%。
pub const PET_ACCEL_GAIN_MAX: f64 = 0.6;
/// 单步最大 dt（s）：防后台标签页/卡顿恢复后的巨帧跳变。
pub const PET_MAX_STEP_DT: f64 = 0.05;
/// 落地时 |vy| 小于它直接停竖直。
pub const PET_REST_VY: f64 = 40.0;
/// 地面上 |vx| 小于它认为已静止。
pub const PET_REST_VX: f64 = 15.0;
/// Q 弹默认下压幅度：高度压到 55%。
pub const PET_SQ_SQUASH: f64 = 0.55;
/// 落地冲击速度基准：低于此 = 轻落（按下限幅度）。
pub const PET_SQ_SOFT_SPEED: f64 = 300.0;
/// 落地冲击速度上限：达到/超过此 = 重砸（吃满最大下压）。
pub const PET_SQ_HARD_SPEED: f64 = 1500.0;
/// 落地最大下压幅度（轻落下限为 0.8）。
pub const PET_SQ_MAX_SQUASH: f64 = 0.55;
/// 基准宠物宽（px）：`moves.minDist/maxDist` 是按它标定的绝对像素。
pub const PET_REF_WIDTH: f64 = 462.0;
/// 抛掷指令的力度锚点：`power = 1.0` 对应软钳速**前**的 1200 px/s。
pub const PET_THROW_SPEED_ANCHOR: f64 = 1200.0;

/// 宠物包围盒高（9:16）。
fn pet_body_height(size: f64) -> f64 {
    size * 9.0 / 16.0
}

/// 过阻尼弹簧单轴速度步进：调用方随后 `x += v*dt`。
///
/// `power` 同时乘 K/C：系统形态不变，收敛速度快 p 倍。
pub fn pet_spring_step(v: f64, x: f64, target: f64, dt: f64, power: f64) -> f64 {
    v + ((target - x) * PET_SPRING_K - v * PET_SPRING_C) * power * dt
}

/// 软钳速：`cap*(1-e^(-s/cap))`，任意速度下单调可区分、渐近不超过 cap。
pub fn pet_soft_clamp_speed(speed: f64) -> f64 {
    if speed <= 0.0 {
        return 0.0;
    }
    PET_MAX_THROW_SPEED * (1.0 - (-speed / PET_MAX_THROW_SPEED).exp())
}

/// 抛掷指令 (angle, power) → 初速度 (vx, vy)，px/s。
///
/// `angle` 单位度，`0` = 正右，**逆时针为正**；屏幕坐标 y 向下，故 `vy` 取负号
/// （「往上抛」写 90，而不是 270）。任意实数角度按 360 周期成立。
pub fn pet_throw_velocity(angle_deg: f64, power: f64) -> (f64, f64) {
    let speed = pet_soft_clamp_speed(power * PET_THROW_SPEED_ANCHOR);
    let rad = angle_deg * std::f64::consts::PI / 180.0;
    (rad.cos() * speed, -rad.sin() * speed)
}

/// 一次轨迹采样（t = 时间戳 ms；x/y = 指针绝对坐标 px）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetDragSample {
    pub t_ms: f64,
    pub x: f64,
    pub y: f64,
}

/// 剔除超过保留窗口（200ms）的旧采样；采样按时间追加即可。
pub fn pet_trim_trail(trail: &[PetDragSample], now_ms: f64) -> Vec<PetDragSample> {
    let cutoff = now_ms - PET_TRAIL_KEEP_MS;
    let start = trail
        .iter()
        .position(|s| s.t_ms >= cutoff)
        .unwrap_or(trail.len());
    trail[start..].to_vec()
}

/// 由拖拽轨迹估算松手初速 (vx, vy)，px/s。
///
/// 方向 = 窗口首末端点位移方向（抗抖）；大小 = 端点平均与峰值按
/// `PET_PEAK_WEIGHT` 加权，末段仍在加速时按 `PET_ACCEL_REF` 比例增益
/// （最多 `PET_ACCEL_GAIN_MAX`），再过软钳速、整体乘 `throw_power`。
///
/// 返回 None = 温柔放下（轨迹为空 / 停留过久 / 窗口太短 / 低于死区），调用方不抛。
pub fn pet_estimate_release_velocity(
    trail: &[PetDragSample],
    now_ms: f64,
    physics: &PetPhysicsParams,
) -> Option<(f64, f64)> {
    let last = trail.last()?;
    if now_ms - last.t_ms > PET_RELEASE_STALE_MS {
        return None;
    }
    let win: Vec<PetDragSample> = trail
        .iter()
        .copied()
        .filter(|s| now_ms - s.t_ms <= PET_RELEASE_WINDOW_MS)
        .collect();
    if win.len() < 2 {
        return None;
    }
    let first = win.first()?;
    let last = win.last()?;
    let span_ms = last.t_ms - first.t_ms;
    if span_ms < PET_MIN_SPAN_MS {
        return None;
    }
    let base_vx = (last.x - first.x) / span_ms * 1000.0;
    let base_vy = (last.y - first.y) / span_ms * 1000.0;
    let base_speed = base_vx.hypot(base_vy);
    if base_speed < 1e-6 {
        // 窗口内几乎纯抖动：没有可靠方向，按原地放下处理。
        return None;
    }
    // 分段速度（过密采样向前合并，dt 下限 PET_SEG_MIN_DT_MS）。
    let mut segs: Vec<(f64, f64)> = Vec::new();
    let mut px = first.x;
    let mut py = first.y;
    let mut pt = first.t_ms;
    for s in win.iter().skip(1) {
        let dt = s.t_ms - pt;
        if dt >= PET_SEG_MIN_DT_MS {
            segs.push(((s.x - px).hypot(s.y - py) / dt * 1000.0, s.t_ms));
            px = s.x;
            py = s.y;
            pt = s.t_ms;
        }
    }
    let peak_speed = if segs.is_empty() {
        base_speed
    } else {
        segs.iter().map(|s| s.0).fold(0.0, f64::max)
    };
    // 末段加速度：末段速度相对首段的斜率（仍在加速的甩动放大初速）。
    let mut accel = 0.0;
    if segs.len() >= 2 {
        if let (Some(first_seg), Some(last_seg)) = (segs.first(), segs.last()) {
            let span_s = ((last_seg.1 - first_seg.1) / 1000.0).max(PET_MIN_SPAN_MS / 1000.0);
            accel = (last_seg.0 - first_seg.0) / span_s;
        }
    }
    let speed_before_clamp = ((1.0 - PET_PEAK_WEIGHT) * base_speed + PET_PEAK_WEIGHT * peak_speed)
        * (1.0 + (accel.max(0.0) / PET_ACCEL_REF).min(1.0) * PET_ACCEL_GAIN_MAX);
    let speed = pet_soft_clamp_speed(speed_before_clamp) * physics.throw_power;
    if speed < PET_DEAD_ZONE_SPEED {
        return None;
    }
    Some((base_vx / base_speed * speed, base_vy / base_speed * speed))
}

/// 抛掷边界：包围盒左上角的允许活动范围（「身体贴边」语义）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetThrowBounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// 由 W/H/size 计算抛掷边界：身体（盒内缩 `side_allow`）贴屏幕边缘才反弹。
pub fn pet_throw_bounds(w: f64, h: f64, size: f64, side_allow: f64) -> PetThrowBounds {
    PetThrowBounds {
        min_x: -side_allow,
        min_y: 0.0,
        max_x: w - size + side_allow,
        max_y: h - pet_body_height(size),
    }
}

/// 同 `pet_throw_bounds`，但基于任意工作区矩形（原点不必是 0）。
pub fn pet_throw_bounds_in(area: PetRect, size: f64, side_allow: f64) -> PetThrowBounds {
    PetThrowBounds {
        min_x: area.x - side_allow,
        min_y: area.y,
        max_x: pet_rect_right(area) - size + side_allow,
        max_y: pet_rect_bottom(area) - pet_body_height(size),
    }
}

/// 抛体当前状态（包围盒左上角 px + 速度 px/s）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetThrowState {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}

/// 抛体单步结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetThrowStep {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    /// 本步是否碰边/落地。
    pub bounced: bool,
    /// 贴地且低速（或碰边后整体低速）：调用方应停止循环。
    pub at_rest: bool,
}

/// 抛体单步积分 + 单矩形边界反弹。
pub fn pet_throw_step(
    s: PetThrowState,
    dt_raw: f64,
    b: PetThrowBounds,
    physics: &PetPhysicsParams,
) -> PetThrowStep {
    let dt = dt_raw.clamp(0.0, PET_MAX_STEP_DT);
    let mut x = s.x;
    let mut y = s.y;
    let mut vx = s.vx;
    let mut vy = s.vy;
    vy += physics.gravity * dt;
    x += vx * dt;
    y += vy * dt;
    let mut bounced = false;
    if x < b.min_x {
        x = b.min_x;
        vx = vx.abs() * physics.restitution;
        bounced = true;
    } else if x > b.max_x {
        x = b.max_x;
        vx = -vx.abs() * physics.restitution;
        bounced = true;
    }
    if y < b.min_y {
        // ceiling_bounce=false：顶部无边界，不夹不弹——宠物飞出屏幕顶部，
        // 靠重力落回（y 保持越界状态）。
        if physics.ceiling_bounce {
            y = b.min_y;
            vy = vy.abs() * physics.restitution;
            bounced = true;
        }
    } else if y >= b.max_y {
        y = b.max_y;
        vx *= (1.0 - physics.ground_friction * dt).max(0.0);
        if vy.abs() < PET_REST_VY {
            vy = 0.0;
        } else {
            vy = -vy.abs() * physics.restitution;
        }
        bounced = true;
    }
    let speed = vx.hypot(vy);
    let at_rest = (y >= b.max_y - 1.0 && vy.abs() < 1.0 && vx.abs() < PET_REST_VX)
        || (bounced && speed < PET_REST_VY && vy.abs() < 1.0);
    PetThrowStep {
        x,
        y,
        vx,
        vy,
        bounced,
        at_rest,
    }
}

/// 抛掷空间：**每块屏一套 AABB**，而不是整个桌面一个大 AABB。
///
/// 不规则多屏布局下外接矩形含空洞，用它当边界会让宠物飞进不可见区域。
#[derive(Debug, Clone, PartialEq)]
pub struct PetThrowSpace {
    /// 逐屏的包围盒左上角允许范围（与 `areas` 同序）。
    pub bounds: Vec<PetThrowBounds>,
    /// 逐屏工作区（反弹/归属判定）。
    pub areas: Vec<PetRect>,
    /// 逐屏**完整面板**（含任务栏区，与 `areas` 同序）：越界侧「有没有邻屏」的
    /// 探测用面板而非工作区——任务栏在接缝处时工作区之间会有无主条带，
    /// 把它当墙会让宠物永远穿不过上下叠放的屏。缺省 = `areas`。
    pub panels: Vec<PetRect>,
    /// 宠物包围盒宽。
    pub size: f64,
    /// 身体相对包围盒左右各内缩的量。
    pub side_allow: f64,
}

/// 由工作区列表构造抛掷空间（单块屏时等价于 `pet_throw_bounds`）。
///
/// `panels` 长度不符/缺失 → 退化为 `areas`（老主进程/单屏保持旧行为）。
pub fn pet_throw_space(
    areas: Vec<PetRect>,
    panels: Option<Vec<PetRect>>,
    size: f64,
    side_allow: f64,
) -> PetThrowSpace {
    let bounds = areas
        .iter()
        .map(|a| pet_throw_bounds_in(*a, size, side_allow))
        .collect();
    let panels = match panels {
        Some(p) if p.len() == areas.len() => p,
        _ => areas.clone(),
    };
    PetThrowSpace {
        bounds,
        areas,
        panels,
        size,
        side_allow,
    }
}

fn pet_bound_at(space: &PetThrowSpace, index: usize) -> PetThrowBounds {
    space.bounds.get(index).copied().unwrap_or(PetThrowBounds {
        min_x: 0.0,
        min_y: 0.0,
        max_x: 0.0,
        max_y: 0.0,
    })
}

fn pet_panel_at(space: &PetThrowSpace, index: usize) -> PetRect {
    space
        .panels
        .get(index)
        .copied()
        .or_else(|| space.areas.get(index).copied())
        .unwrap_or(PetRect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        })
}

/// 宠物当前该归属哪块屏：身体中心所在屏；落在空洞里时取最近的一块。
///
/// 上游空列表返回 -1；`usize` 下用 `usize::MAX` 表示「无屏」。
pub fn pet_screen_of_box(space: &PetThrowSpace, x: f64, y: f64) -> usize {
    match pet_box_screen(space, x, y) {
        Some(i) => i,
        None => usize::MAX,
    }
}

fn pet_box_screen(space: &PetThrowSpace, x: f64, y: f64) -> Option<usize> {
    let cx = x + space.size / 2.0;
    let cy = y + pet_body_height(space.size) / 2.0;
    let hit = pet_index_at_point(&space.areas, cx, cy);
    if hit >= 0 {
        return Some(hit as usize);
    }
    let nearest = pet_nearest_index(&space.areas, cx, cy);
    if nearest < 0 {
        None
    } else {
        Some(nearest as usize)
    }
}

/// 多屏抛掷单步结果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetThrowRegionStep {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    /// 归属屏下标；`usize::MAX` = 空空间（对应上游 -1）。
    pub screen: usize,
    pub bounced: bool,
    pub at_rest: bool,
}

/// 多屏抛掷步进：与 `pet_throw_step` 同一套物理，区别是边界取自
/// **身体中心所在屏**，且越界后多问一句「越出去的那一侧到底有没有屏」。
///
/// 越界条件与 `pet_throw_step` 逐字相同；命中后探一下越界侧：
/// 探测点 = 该边外第一像素 × 身体中心的另一轴坐标。
/// - 那里有别的屏 ⇒ **原样放行**（不夹不弹），宠物自然跨屏飞行 / 落到下一块屏；
/// - 那里什么都没有 ⇒ 按该边反弹。
///
/// 探测目标与探测点都用**完整面板**（`space.panels`，含任务栏区）而不是工作区：
/// 任务栏位于上下两块屏的接缝时，按工作区探测会把它当墙。放行时**不改位置、
/// 也不记录「当前屏」**——下一帧照样由身体中心重新定位。不能改成「越界即切屏」：
/// 相邻两屏的 AABB 在缝隙处留有 2×side_allow 宽的重叠盲区，切过去会逐帧对跳。
///
/// `lock_screen`（上游 `lockScreen >= 0`，配置 `confineToScreen` 开启）：
/// 边界恒取锁定屏，两轴邻屏探测一律跳过——屏缝与空洞一样当墙。
/// 索引越界（飞行途中拔掉显示器）即退回不锁定。
pub fn pet_throw_step_region(
    s: PetThrowState,
    dt_raw: f64,
    space: &PetThrowSpace,
    physics: &PetPhysicsParams,
    lock_screen: Option<usize>,
) -> PetThrowRegionStep {
    let dt = dt_raw.clamp(0.0, PET_MAX_STEP_DT);
    let mut x = s.x;
    let mut y = s.y;
    let mut vx = s.vx;
    let mut vy = s.vy;
    vy += physics.gravity * dt;
    x += vx * dt;
    y += vy * dt;
    let screen_count = space.areas.len();
    if screen_count == 0 {
        return PetThrowRegionStep {
            x,
            y,
            vx,
            vy,
            screen: usize::MAX,
            bounced: false,
            at_rest: false,
        };
    }
    let locked = match lock_screen {
        Some(i) if i < screen_count => Some(i),
        _ => None,
    };
    let pick = |i: usize| locked.unwrap_or(i);
    let mut bounced = false;

    // ---- 横向：边界来自身体中心所在屏，放行与否看缝外同高度处有没有像素 ----
    let mut cur = pet_box_screen(space, x, y).unwrap_or(0);
    let mut b = pet_bound_at(space, pick(cur));
    let panel = pet_panel_at(space, pick(cur));
    let cy = y + pet_body_height(space.size) / 2.0;
    if x < b.min_x
        && (locked.is_some() || pet_index_at_point(&space.panels, panel.x - 1.0, cy) < 0)
    {
        x = b.min_x;
        vx = vx.abs() * physics.restitution;
        bounced = true;
    } else if x > b.max_x
        && (locked.is_some() || pet_index_at_point(&space.panels, pet_rect_right(panel), cy) < 0)
    {
        x = b.max_x;
        vx = -vx.abs() * physics.restitution;
        bounced = true;
    }

    // ---- 纵向（横向若被夹回，身体中心可能已换屏，重新定位）----
    cur = pet_box_screen(space, x, y).unwrap_or(0);
    b = pet_bound_at(space, pick(cur));
    let panel = pet_panel_at(space, pick(cur));
    let cx = x + space.size / 2.0;
    if y < b.min_y {
        // ceiling_bounce=false：顶部无边界，不夹不弹，靠重力落回。
        if physics.ceiling_bounce
            && (locked.is_some() || pet_index_at_point(&space.panels, cx, panel.y - 1.0) < 0)
        {
            y = b.min_y;
            vy = vy.abs() * physics.restitution;
            bounced = true;
        }
    } else if y >= b.max_y {
        // 下方还有一块屏（上下排布的桌面）⇒ 不当地面，继续往下掉。
        if locked.is_some() || pet_index_at_point(&space.panels, cx, pet_rect_bottom(panel)) < 0 {
            y = b.max_y;
            vx *= (1.0 - physics.ground_friction * dt).max(0.0);
            if vy.abs() < PET_REST_VY {
                vy = 0.0;
            } else {
                vy = -vy.abs() * physics.restitution;
            }
            bounced = true;
        }
    }

    cur = pick(pet_box_screen(space, x, y).unwrap_or(0));
    b = pet_bound_at(space, cur);
    let speed = vx.hypot(vy);
    let at_rest = (y >= b.max_y - 1.0 && vy.abs() < 1.0 && vx.abs() < PET_REST_VX)
        || (bounced && speed < PET_REST_VY && vy.abs() < 1.0);
    PetThrowRegionStep {
        x,
        y,
        vx,
        vy,
        screen: cur,
        bounced,
        at_rest,
    }
}

/// Q 弹挤压曲线：`u ∈ [0,1]` 进度 → scaleY 值。
///
/// 下压段（0~0.45）ease-in 压缩；回弹段（0.45~1）easeOutBack 带回弹过冲
/// （约 4%，硬上限 1.12）。两端共用同一曲线，点击回应与落地共用。
pub fn pet_squash_scale(u: f64, squash: f64) -> f64 {
    if u < 0.45 {
        let p = u / 0.45;
        return 1.0 - (1.0 - squash) * p * p;
    }
    let p = (u - 0.45) / 0.55;
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    let q = p - 1.0;
    let f = 1.0 + c3 * q * q * q + c1 * q * q;
    (squash + (1.0 - squash) * f.max(0.0)).min(1.12)
}

/// 落地冲击速度 → 下压幅度 scaleY 值（速度越大压得越狠）。
///
/// 轻落下限 0.8：重力 1400、恢复 0.78 下典型落地速度 400~1500px/s，
/// 映射太保守会让常规甩抛的落地 Q 弹回到「不明显」。
pub fn pet_landing_squash(impact_speed: f64) -> f64 {
    let t = ((impact_speed.abs() - PET_SQ_SOFT_SPEED) / (PET_SQ_HARD_SPEED - PET_SQ_SOFT_SPEED))
        .clamp(0.0, 1.0);
    (1.0 - t * (1.0 - PET_SQ_MAX_SQUASH)).min(0.8)
}

/// 一只参与碰撞的宠物：位置（包围盒左上角 px）+ 速度 + 宽（质量 ∝ size²）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetCollider {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub size: f64,
}

/// 两只宠物碰撞（近乎弹性：动量守恒 + 恢复系数 0.995）。
///
/// 质量 ∝ size²；碰撞法向 = 两包围盒中心连线方向；法向速度分量按一维动量
/// 公式重分配，切向分量各自保留（无切向摩擦）。返回 `(fvx, fvy, hvx, hvy)`。
///
/// 返回 None = 中心重合无法定法向 / 正在分离（vrel ≤ 0，避免重复弹跳抖动）。
pub fn pet_collide(fly: PetCollider, hit: PetCollider) -> Option<(f64, f64, f64, f64)> {
    const E: f64 = 0.995;
    let fly_half_h = pet_body_height(fly.size) / 2.0;
    let hit_half_h = pet_body_height(hit.size) / 2.0;
    let cx = hit.x + hit.size / 2.0 - (fly.x + fly.size / 2.0);
    let cy = hit.y + hit_half_h - (fly.y + fly_half_h);
    let dist = cx.hypot(cy);
    if dist < 1e-6 {
        // 中心重合：无法定碰撞法向，跳过本帧。
        return None;
    }
    let nx = cx / dist;
    let ny = cy / dist;
    // 相对速度在法向的投影（碰撞方向 = fly → hit，正 = 正在接近）。
    let vrel = (fly.vx - hit.vx) * nx + (fly.vy - hit.vy) * ny;
    if vrel <= 0.0 {
        // 正在分离：不再弹（避免重叠帧反复触发）。
        return None;
    }
    let m1 = fly.size * fly.size;
    let m2 = hit.size * hit.size;
    let v1n = fly.vx * nx + fly.vy * ny;
    let v2n = hit.vx * nx + hit.vy * ny;
    let v1n2 = ((m1 - E * m2) * v1n + (1.0 + E) * m2 * v2n) / (m1 + m2);
    let v2n2 = ((m2 - E * m1) * v2n + (1.0 + E) * m1 * v1n) / (m1 + m2);
    // 切向分量（原速度 − 法向分量）不变 + 新法向分量。
    Some((
        fly.vx - v1n * nx + v1n2 * nx,
        fly.vy - v1n * ny + v1n2 * ny,
        hit.vx - v2n * nx + v2n2 * nx,
        hit.vy - v2n * ny + v2n2 * ny,
    ))
}

/// 支持的角落（与上游 CSS 角落语义一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// 角落 + 边距 → 宠物包围盒左上角像素坐标。
///
/// `area` 传入时角落取**那块屏**而不是视口外接矩形：不规则多屏布局下外接矩形
/// 的角落可能压根不属于任何显示器（配了该角落的宠物开机即隐身）。
pub fn pet_anchor_pixel(
    corner: PetCorner,
    margin_x: f64,
    margin_y: f64,
    size: f64,
    w: f64,
    h: f64,
    area: Option<PetRect>,
) -> (f64, f64) {
    let height = pet_body_height(size);
    let a = area.unwrap_or(PetRect {
        x: 0.0,
        y: 0.0,
        width: w,
        height: h,
    });
    let left = a.x + margin_x;
    let top = a.y + margin_y;
    let right = a.x + a.width - size - margin_x;
    let bottom = a.y + a.height - height - margin_y;
    match corner {
        PetCorner::TopLeft => (left, top),
        PetCorner::TopRight => (right, top),
        PetCorner::BottomLeft => (left, bottom),
        PetCorner::BottomRight => (right, bottom),
    }
}

/// 计算一次漫游的目标中心 x；目标越出边界（含边距）时返回 None。
///
/// `r ∈ [0,1)` 由调用方给（替代上游 `Math.random()`，保持纯函数）。
/// 距离取 `[min_dist, max_dist)` 的整数（与上游 `randomBetween` 同）。
///
/// `side_allow` = 左右透明边余量：边界按「身体」贴边而不是按整个视频盒贴边。
/// `areas` 传入时边界改判**工作区并集**：落点的身体两侧各留 `margin` 后仍须
/// 落在某块屏上（两侧可分属不同屏 = 允许骑缝行走）；外接矩形里的空洞没有屏
/// ⇒ 走不进去。不传时按 `w`/`h` 单矩形判定。
///
/// `h` 仅为与上游签名对齐（单矩形分支只用 `w`；比例换算由调用方做），
/// 故此处不参与判定。
// 豁免理由：该函数的参数表刻意与上游契约逐项对齐（`_h` 仅为占位对齐），
// 改成结构体传参会破坏「与上游同签名」这条对齐关系。
#[allow(clippy::too_many_arguments)]
pub fn pet_plan_move(
    cx: f64,
    cy: f64,
    w: f64,
    _h: f64,
    dir: i8,
    min_dist: f64,
    max_dist: f64,
    margin: f64,
    half_w: f64,
    side_allow: f64,
    areas: Option<&[PetRect]>,
    r: f64,
) -> Option<f64> {
    let distance = (min_dist + r * (max_dist - min_dist)).floor();
    let target = cx + dir as f64 * distance;
    if let Some(areas) = areas {
        if !areas.is_empty() {
            // 身体左右缘各外扩 margin 后都得落在某块屏上（可分属不同屏 = 骑缝）。
            let body_half = half_w - side_allow;
            if pet_index_at_point(areas, target - body_half - margin, cy) < 0 {
                return None;
            }
            if pet_index_at_point(areas, target + body_half + margin, cy) < 0 {
                return None;
            }
            return Some(target);
        }
    }
    // margin 语义 =「身体到屏幕边缘的安全距」：盒中心可到 margin + halfW - side。
    let left_bound = margin + half_w - side_allow;
    let right_bound = w - margin - half_w + side_allow;
    if target < left_bound || target > right_bound {
        return None;
    }
    Some(target)
}

/// 按权重选择一项：`r ∈ [0,1)` 落在哪一段就返回哪一项的下标。
///
/// 空列表 / 总权 ≤ 0 → None；顺序累减，`t <= 0` 即命中（与上游一致）。
pub fn pet_pick_weighted(weights: &[f64], r: f64) -> Option<usize> {
    if weights.is_empty() {
        return None;
    }
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let r = if r.is_nan() {
        0.0
    } else {
        r.clamp(0.0, 1.0 - f64::EPSILON)
    };
    let mut t = r * total;
    for (i, w) in weights.iter().enumerate() {
        t -= *w;
        if t <= 0.0 {
            return Some(i);
        }
    }
    weights.len().checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn tmp_root() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "nt-pet-test-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).expect("建临时目录");
        p
    }

    /// 最小 PNG（只要 IHDR 头；本模块只读头，不解码像素）。
    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let mut v = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
        v.extend_from_slice(&13u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&width.to_be_bytes());
        v.extend_from_slice(&height.to_be_bytes());
        v.extend_from_slice(&[8, 2, 0, 0, 0]);
        v
    }

    fn write_pet(dir: &Path, id: &str, width: u32, height: u32) {
        std::fs::create_dir_all(dir).expect("建宠物目录");
        std::fs::write(
            dir.join("pet.json"),
            serde_json::json!({
                "id": id,
                "displayName": id,
                "spriteVersionNumber": 1,
                "spritesheetPath": "spritesheet.png",
            })
            .to_string(),
        )
        .expect("写 manifest");
        std::fs::write(dir.join("spritesheet.png"), png_bytes(width, height)).expect("写图");
    }

    #[test]
    fn manifest_id字符集与上游一致() {
        assert!(valid_manifest_id("neobot-dolphin"));
        assert!(valid_manifest_id("a"));
        assert!(!valid_manifest_id(""));
        assert!(!valid_manifest_id("a/b"));
        assert!(!valid_manifest_id("a:b"));
        assert!(!valid_manifest_id("有中文"));
        assert!(!valid_manifest_id(&"x".repeat(65)));
    }

    #[test]
    fn 限定id解析() {
        assert_eq!(parse_qualified_id("codex:abc").expect("解析").0, PetSource::Codex);
        assert!(parse_qualified_id("abc").is_err());
        assert!(parse_qualified_id("ssh:abc").is_err());
    }

    #[test]
    fn 网格按高度消歧() {
        // 宽 8 整除；高 99 = 9×11，两布局都整除 ⇒ 缺省 v2。
        let g = sprite_grid(None, 8, 99).expect("网格");
        assert_eq!((g.version, g.columns, g.rows), (2, 8, 11));
        // 高 90 = 9×10 ⇒ v1。
        let g = sprite_grid(None, 8, 90).expect("网格");
        assert_eq!((g.version, g.columns, g.rows), (1, 8, 9));
        // 宽不整除 ⇒ 拒。
        assert!(sprite_grid(None, 7, 90).is_err());
        // 高都不整除 ⇒ 拒。
        assert!(sprite_grid(None, 8, 91).is_err());
    }

    #[test]
    fn 列表跳过坏目录但不报错() {
        let root = tmp_root();
        write_pet(&root.join("good"), "good", 8, 90);
        std::fs::create_dir_all(root.join("empty")).expect("空目录");
        std::fs::write(root.join("junk.txt"), "x").expect("杂文件");
        let items = list_pets(&root, PetSource::Codex).expect("列表");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "codex:good");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn 资产读出data_url与网格() {
        let root = tmp_root();
        write_pet(&root.join("good"), "good", 8, 90);
        let asset = pet_asset(&root, PetSource::Codex, "good").expect("资产");
        assert_eq!(asset.id, "codex:good");
        assert_eq!((asset.sprite_version_number, asset.columns, asset.rows), (1, 8, 9));
        assert!(asset.spritesheet.starts_with("data:image/png;base64,"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn 越界路径被拒() {
        assert!(safe_relative_path("../x").is_err());
        assert!(safe_relative_path("/etc/passwd").is_err());
        assert!(safe_relative_path("a\\b").is_err());
        assert!(safe_relative_path("a:b").is_err());
        assert!(safe_relative_path("ok/dir").is_ok());
    }

    #[test]
    fn 种子只写一次且可被列表读到() {
        let root = tmp_root();
        // 非 PNG 直接拒。
        assert!(seed_dolphin(&root, b"nope").is_err());
        let png = png_bytes(32, 32);
        assert!(seed_dolphin(&root, &png).expect("播种"));
        // 第二次是 Ok(false)，不是覆盖。
        assert!(!seed_dolphin(&root, &png).expect("重播"));
        let items = list_pets(&root, PetSource::Codex).expect("列表");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "codex:neobot-dolphin");
        assert_eq!(items[0].name, "海豚");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn 导入包往返_装得进列得出读得出() {
        use std::io::Write as _;
        let root = tmp_root();
        // 现场造一个合法包（Stored 免压缩；pet.json 在根）。
        let manifest = serde_json::json!({
            "id": "roundtrip",
            "displayName": "往返",
            "spriteVersionNumber": 1,
            "spritesheetPath": "sheet.png",
        })
        .to_string();
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            w.start_file("pet.json", zip::write::SimpleFileOptions::default())
                .expect("写 manifest");
            w.write_all(manifest.as_bytes()).expect("写内容");
            w.start_file("sheet.png", zip::write::SimpleFileOptions::default())
                .expect("写图");
            w.write_all(&png_bytes(8, 90)).expect("写像素");
            w.finish().expect("封包");
        }
        let data = base64::engine::general_purpose::STANDARD.encode(buf.into_inner());
        let item = import_pet(&root, "x.zip", &data).expect("导入");
        assert_eq!(item.id, "codex:roundtrip");
        // 重导同 id 被拒。
        assert!(import_pet(&root, "x.zip", &data).is_err());
        let items = list_pets(&root, PetSource::Codex).expect("列表");
        assert_eq!(items.len(), 1);
        let asset = pet_asset(&root, PetSource::Codex, "roundtrip").expect("资产");
        assert_eq!((asset.sprite_version_number, asset.columns, asset.rows), (1, 8, 9));
        assert!(asset.spritesheet.starts_with("data:image/png;base64,"));
        let _ = std::fs::remove_dir_all(&root);
    }

    // ── 运动学测试（dsh-pet MIT 移植；语义对齐上游 displays/physics 测试）──

    fn 近似(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn 矩形(x: f64, y: f64, width: f64, height: f64) -> PetRect {
        PetRect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn 单屏区域步进与普通步进逐位一致() {
        let area = 矩形(0.0, 0.0, 1920.0, 1080.0);
        let space = pet_throw_space(vec![area], None, 462.0, 144.375);
        let bounds = pet_throw_bounds(1920.0, 1080.0, 462.0, 144.375);
        let physics = PetPhysicsParams::default();
        let mut plain = PetThrowState {
            x: 300.0,
            y: 200.0,
            vx: 1700.0,
            vy: -900.0,
        };
        let mut region = plain;
        for i in 0..600 {
            let a = pet_throw_step(plain, 1.0 / 60.0, bounds, &physics);
            let b = pet_throw_step_region(region, 1.0 / 60.0, &space, &physics, None);
            assert_eq!(a.x, b.x, "第 {i} 步 x");
            assert_eq!(a.y, b.y, "第 {i} 步 y");
            assert_eq!(a.vx, b.vx, "第 {i} 步 vx");
            assert_eq!(a.vy, b.vy, "第 {i} 步 vy");
            assert_eq!(a.bounced, b.bounced, "第 {i} 步 bounced");
            assert_eq!(a.at_rest, b.at_rest, "第 {i} 步 at_rest");
            plain = PetThrowState {
                x: a.x,
                y: a.y,
                vx: a.vx,
                vy: a.vy,
            };
            region = PetThrowState {
                x: b.x,
                y: b.y,
                vx: b.vx,
                vy: b.vy,
            };
        }
    }

    #[test]
    fn 撞墙反弹_右墙与左墙对称() {
        let physics = PetPhysicsParams {
            gravity: 0.0,
            ..Default::default()
        };
        let bounds = pet_throw_bounds(1000.0, 1000.0, 100.0, 0.0);
        let right = pet_throw_step(
            PetThrowState {
                x: 899.0,
                y: 100.0,
                vx: 1000.0,
                vy: 0.0,
            },
            0.05,
            bounds,
            &physics,
        );
        assert_eq!(right.x, bounds.max_x);
        assert!(近似(right.vx, -780.0), "右墙 vx={}", right.vx);
        let left = pet_throw_step(
            PetThrowState {
                x: 1.0,
                y: 100.0,
                vx: -1000.0,
                vy: 0.0,
            },
            0.05,
            bounds,
            &physics,
        );
        assert_eq!(left.x, bounds.min_x);
        assert!(近似(left.vx, 780.0), "左墙 vx={}", left.vx);
    }

    #[test]
    fn 地面摩擦与静止判定() {
        let physics = PetPhysicsParams {
            gravity: 0.0,
            ..Default::default()
        };
        let bounds = pet_throw_bounds(1000.0, 1000.0, 100.0, 0.0);
        let ground = |vx: f64, vy: f64| {
            pet_throw_step(
                PetThrowState {
                    x: 100.0,
                    y: bounds.max_y,
                    vx,
                    vy,
                },
                0.05,
                bounds,
                &physics,
            )
        };
        // 摩擦：vx 10 → 8.75；|vy| 0 < 40 ⇒ 竖直停住。
        let slow = ground(10.0, 0.0);
        assert!(近似(slow.vx, 8.75));
        assert_eq!(slow.vy, 0.0);
        assert!(slow.at_rest, "低速贴地应静止");
        // 水平仍快 ⇒ 不静止。
        assert!(!ground(100.0, 0.0).at_rest);
        // |vy| ≥ REST_VY ⇒ 反弹（50 × 0.78 = 39）。
        assert!(近似(ground(100.0, 50.0).vy, -39.0));
        // |vy| < REST_VY ⇒ 竖直速度清零。
        assert_eq!(ground(100.0, 39.0).vy, 0.0);
    }

    #[test]
    fn 顶部反弹开关() {
        let bounds = pet_throw_bounds(1000.0, 1000.0, 100.0, 0.0);
        let no_ceiling = PetPhysicsParams {
            gravity: 0.0,
            ceiling_bounce: false,
            ..Default::default()
        };
        let free = pet_throw_step(
            PetThrowState {
                x: 100.0,
                y: 0.0,
                vx: 0.0,
                vy: -100.0,
            },
            0.05,
            bounds,
            &no_ceiling,
        );
        assert!(近似(free.y, -5.0), "顶部不夹：y={}", free.y);
        assert_eq!(free.vy, -100.0);
        assert!(!free.bounced);
        let bounce = PetPhysicsParams {
            gravity: 0.0,
            ..Default::default()
        };
        let hit = pet_throw_step(
            PetThrowState {
                x: 100.0,
                y: 0.0,
                vx: 0.0,
                vy: -100.0,
            },
            0.05,
            bounds,
            &bounce,
        );
        assert_eq!(hit.y, 0.0);
        assert!(近似(hit.vy, 78.0), "顶部反弹 vy={}", hit.vy);
        assert!(hit.bounced);
    }

    #[test]
    fn 估速_空轨迹过久窗口过短与死区都拒绝() {
        let physics = PetPhysicsParams::default();
        assert!(pet_estimate_release_velocity(&[], 0.0, &physics).is_none());
        let stale = [
            PetDragSample {
                t_ms: 0.0,
                x: 0.0,
                y: 0.0,
            },
            PetDragSample {
                t_ms: 10.0,
                x: 1000.0,
                y: 0.0,
            },
        ];
        // 停手 190ms > 150ms ⇒ 温柔放下。
        assert!(pet_estimate_release_velocity(&stale, 200.0, &physics).is_none());
        // 窗口 10ms < 20ms ⇒ 不可估算。
        assert!(pet_estimate_release_velocity(&stale, 10.0, &physics).is_none());
        // 10px / 100ms = 100px/s < 500 死区 ⇒ 不抛。
        let slow = [
            PetDragSample {
                t_ms: 0.0,
                x: 0.0,
                y: 0.0,
            },
            PetDragSample {
                t_ms: 100.0,
                x: 10.0,
                y: 0.0,
            },
        ];
        assert!(pet_estimate_release_velocity(&slow, 100.0, &physics).is_none());
    }

    #[test]
    fn 估速_方向正确且受软上限与总力度约束() {
        let physics = PetPhysicsParams::default();
        let trail = [
            PetDragSample {
                t_ms: 0.0,
                x: 0.0,
                y: 0.0,
            },
            PetDragSample {
                t_ms: 100.0,
                x: 1000.0,
                y: 500.0,
            },
        ];
        let (vx, vy) = pet_estimate_release_velocity(&trail, 100.0, &physics).expect("应可估速");
        assert!(vx > 0.0 && vy > 0.0, "方向应为右下：({vx}, {vy})");
        assert!(近似(vy / vx, 0.5), "方向应保持端点位移方向");
        let speed = vx.hypot(vy);
        assert!(speed <= PET_MAX_THROW_SPEED * physics.throw_power + 1e-9);
        // throwPower 在软上限之后整体缩放。
        let strong = PetPhysicsParams {
            throw_power: 2.0,
            ..Default::default()
        };
        let (vx2, vy2) = pet_estimate_release_velocity(&trail, 100.0, &strong).expect("应可估速");
        assert!(近似(vx2.hypot(vy2), speed * 2.0));
        assert!(vx2.hypot(vy2) <= PET_MAX_THROW_SPEED * 2.0 + 1e-9);
    }

    #[test]
    fn 轨迹只留最近200毫秒() {
        let trail = [0.0, 100.0, 150.0, 250.0].map(|t| PetDragSample {
            t_ms: t,
            x: t,
            y: 0.0,
        });
        let kept = pet_trim_trail(&trail, 300.0);
        assert_eq!(kept.len(), 3);
        assert_eq!(kept[0].t_ms, 100.0);
        assert_eq!(kept[2].t_ms, 250.0);
    }

    #[test]
    fn 挤压曲线两端归一且中段过冲() {
        assert_eq!(pet_squash_scale(0.0, PET_SQ_SQUASH), 1.0);
        assert_eq!(pet_squash_scale(1.0, PET_SQ_SQUASH), 1.0);
        assert!(pet_squash_scale(0.2, PET_SQ_SQUASH) < 1.0, "下压段应小于 1");
        let mut max = 0.0_f64;
        for i in 0..=100 {
            max = max.max(pet_squash_scale(i as f64 / 100.0, PET_SQ_SQUASH));
        }
        assert!(max > 1.0, "回弹段应有过冲");
        assert!(max <= 1.12, "过冲不得超过 1.12：{max}");
    }

    #[test]
    fn 落地冲击越大压得越狠() {
        // 轻落下限 0.8（不是 1.0）。
        assert_eq!(pet_landing_squash(0.0), 0.8);
        let medium = pet_landing_squash(900.0);
        let hard = pet_landing_squash(1500.0);
        assert!(0.8 > medium && medium > hard, "冲击越大值越小");
        assert!(近似(hard, PET_SQ_MAX_SQUASH));
        assert_eq!(pet_landing_squash(-1500.0), hard, "取绝对值");
        assert_eq!(pet_landing_squash(3000.0), hard, "超过上限即截断");
    }

    #[test]
    fn 空洞取最近屏且低矮l形有洞() {
        let areas = [
            矩形(0.0, 0.0, 1000.0, 1000.0),
            矩形(0.0, 1000.0, 500.0, 500.0),
        ];
        // (600,1200) 是 L 形的洞：到第一块 200px、到第二块 100px。
        assert!(!pet_point_in_rect(areas[0], 600.0, 1200.0));
        assert_eq!(pet_index_at_point(&areas, 600.0, 1200.0), -1);
        assert_eq!(pet_nearest_index(&areas, 600.0, 1200.0), 1);
        assert_eq!(pet_resolve_rect(&areas, 600.0, 1200.0), Some(areas[1]));
        let ratio = pet_region_hole_ratio(&areas);
        assert!(ratio > 0.0, "L 形外接矩形应有空洞");
        assert!(近似(ratio, 1.0 / 6.0), "洞占比={ratio}");
        // 空洞里的点被拉回最近屏。
        let (cx, cy) = pet_clamp_point_to_region(&areas, 600.0, 1200.0);
        assert!(pet_point_in_rect(areas[1], cx, cy));
        // 已在并集内的点原样返回。
        assert_eq!(
            pet_clamp_point_to_region(&areas, 100.0, 100.0),
            (100.0, 100.0)
        );
    }

    #[test]
    fn 互撞近似交换速度且分离与重合返回none() {
        let fly = PetCollider {
            x: 0.0,
            y: 0.0,
            vx: 100.0,
            vy: 0.0,
            size: 100.0,
        };
        let hit = PetCollider {
            x: 100.0,
            y: 0.0,
            vx: -100.0,
            vy: 0.0,
            size: 100.0,
        };
        let (fvx, fvy, hvx, hvy) = pet_collide(fly, hit).expect("对心相撞应弹开");
        // e = 0.995 ⇒ 等质量近似交换，但各损失 0.5%。
        assert!(近似(fvx, -99.5), "fly vx={fvx}");
        assert!(近似(fvy, 0.0));
        assert!(近似(hvx, 99.5), "hit vx={hvx}");
        assert!(近似(hvy, 0.0));
        // 正在分离 ⇒ None。
        assert!(pet_collide(
            PetCollider { vx: -100.0, ..fly },
            PetCollider { vx: 100.0, ..hit }
        )
        .is_none());
        // 中心重合 ⇒ 无法定法向 ⇒ None。
        assert!(pet_collide(fly, PetCollider { x: 0.0, ..hit }).is_none());
    }

    #[test]
    fn 漫游规划_单屏越界拒绝且屏内可达() {
        let (w, h, margin, half_w, side) = (1920.0, 1080.0, 24.0, 231.0, 144.375);
        let out = pet_plan_move(
            100.0, 500.0, w, h, -1, 300.0, 300.0, margin, half_w, side, None, 0.0,
        );
        assert!(out.is_none(), "越过左边界应不可达");
        let inside = pet_plan_move(
            500.0, 500.0, w, h, 1, 300.0, 300.0, margin, half_w, side, None, 0.0,
        );
        assert_eq!(inside, Some(800.0));
    }

    #[test]
    fn 漫游规划_并集空洞拒绝而骑缝放行() {
        let areas = [
            矩形(0.0, 0.0, 2560.0, 1392.0),
            矩形(2560.0, -532.0, 1235.0, 2147.0),
        ];
        let (w, h, margin, half_w, side) = (3795.0, 2147.0, 24.0, 231.0, 144.375);
        // 主屏上方 y=-300：向左走 600 会走出副屏左缘进入空洞 ⇒ 不可达。
        let hole = pet_plan_move(
            2900.0,
            -300.0,
            w,
            h,
            -1,
            600.0,
            600.0,
            margin,
            half_w,
            side,
            Some(&areas),
            0.0,
        );
        assert!(hole.is_none(), "落点身体缘进空洞应拒绝");
        // 同一高度向右走 600 仍在副屏内 ⇒ 可达。
        let right = pet_plan_move(
            2900.0,
            -300.0,
            w,
            h,
            1,
            600.0,
            600.0,
            margin,
            half_w,
            side,
            Some(&areas),
            0.0,
        );
        assert!(right.is_some());
        // 主副屏同高度：跨缝 500px 允许骑缝。
        let seam = pet_plan_move(
            2300.0,
            700.0,
            w,
            h,
            1,
            500.0,
            500.0,
            margin,
            half_w,
            side,
            Some(&areas),
            0.0,
        );
        assert_eq!(seam, Some(2800.0));
    }

    #[test]
    fn 加权选择_首末段与空池() {
        let weights = [0.5, 0.5];
        assert_eq!(pet_pick_weighted(&weights, 0.0), Some(0));
        assert_eq!(pet_pick_weighted(&weights, 0.99), Some(1));
        let uneven = [3.0, 1.0];
        assert_eq!(pet_pick_weighted(&uneven, 0.0), Some(0));
        assert_eq!(pet_pick_weighted(&uneven, 0.99), Some(1));
        assert_eq!(pet_pick_weighted(&[0.0, 0.0], 0.5), None);
        assert_eq!(pet_pick_weighted(&[], 0.5), None);
        // r 夹到 [0,1)：越界值不会取到不存在的档。
        assert_eq!(pet_pick_weighted(&weights, 1.5), Some(1));
        assert_eq!(pet_pick_weighted(&weights, -1.0), Some(0));
    }

    #[test]
    fn 跨屏放行_屏缝不是墙() {
        let space = pet_throw_space(
            vec![
                矩形(0.0, 0.0, 1000.0, 1000.0),
                矩形(1000.0, 0.0, 1000.0, 1000.0),
            ],
            None,
            100.0,
            0.0,
        );
        let physics = PetPhysicsParams::default();
        // 从右屏向左飞：一步越过右屏左缘，缝外是左屏 ⇒ 原样放行。
        let r = pet_throw_step_region(
            PetThrowState {
                x: 1005.0,
                y: 100.0,
                vx: -600.0,
                vy: 0.0,
            },
            1.0 / 60.0,
            &space,
            &physics,
            None,
        );
        assert!(r.x < 1000.0, "应越过屏缝：x={}", r.x);
        assert_eq!(r.vx, -600.0, "放行不得改动速度");
        assert!(!r.bounced, "屏缝不是墙");
        assert_eq!(r.screen, 1);
    }

    #[test]
    fn 跨屏探测_缝外无屏则反弹() {
        // 两屏之间留 100px 空洞。
        let space = pet_throw_space(
            vec![
                矩形(0.0, 0.0, 1000.0, 1000.0),
                矩形(1100.0, 0.0, 1000.0, 1000.0),
            ],
            None,
            100.0,
            0.0,
        );
        let r = pet_throw_step_region(
            PetThrowState {
                x: 1105.0,
                y: 100.0,
                vx: -600.0,
                vy: 0.0,
            },
            1.0 / 60.0,
            &space,
            &PetPhysicsParams::default(),
            None,
        );
        assert_eq!(r.x, 1100.0, "缝外无屏应夹回本屏边界");
        assert!(r.vx > 0.0, "应反弹：vx={}", r.vx);
        assert!(r.bounced);
        assert_eq!(r.screen, 1);
    }

    #[test]
    fn 任务栏条带靠完整面板放行而工作区仍当墙() {
        // 上下叠放：上屏工作区底 900，面板底 948；下屏从 948 开始。
        let areas = [
            矩形(0.0, 0.0, 1000.0, 900.0),
            矩形(0.0, 948.0, 1000.0, 900.0),
        ];
        let panels = [
            矩形(0.0, 0.0, 1000.0, 948.0),
            矩形(0.0, 948.0, 1000.0, 900.0),
        ];
        let with_panels = pet_throw_space(areas.to_vec(), Some(panels.to_vec()), 100.0, 0.0);
        let without_panels = pet_throw_space(areas.to_vec(), None, 100.0, 0.0);
        let physics = PetPhysicsParams {
            gravity: 0.0,
            ..Default::default()
        };
        let start = PetThrowState {
            x: 100.0,
            y: 840.0,
            vx: 0.0,
            vy: 300.0,
        };
        // 面板探测到下方的屏 ⇒ 放行，继续下坠。
        let pass = pet_throw_step_region(start, 0.05, &with_panels, &physics, None);
        assert!(!pass.bounced, "任务栏条带不是墙");
        assert!(近似(pass.y, 855.0));
        // 无面板（退化）⇒ 按工作区底反弹，停在上屏工作区底。
        let wall = pet_throw_step_region(start, 0.05, &without_panels, &physics, None);
        assert!(wall.bounced);
        assert_eq!(wall.y, with_panels.bounds[0].max_y);
        // 面板缺失/长度不符 ⇒ 退化为 areas。
        assert_eq!(without_panels.panels, without_panels.areas);
    }
}
