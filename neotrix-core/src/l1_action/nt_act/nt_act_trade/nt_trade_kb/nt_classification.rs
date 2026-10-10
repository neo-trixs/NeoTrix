//! 资产分类 — 图文/视频/表格分门别类
//!
//! 素材库是一个**混合资产池**: 同一批业务资料里既有 xlsx 价格表、也有产品图、
//! 展会视频、PDF 证书、PPT 案例。要让 agent 能"找到该看哪份", 必须先把
//! 池子切成可检索的类别。
//!
//! 分类三轴 (`kind` / `topic` / `trade_stage`) 各自独立可组合:
//! - `kind`   — **格式轴**: 表格/图文/视频/文档/压缩包。回答"这文件是什么形态"
//! - `topic`  — **语义轴**: 价格表/资质/案例/图纸/产品图/展会。回答"这文件讲什么"
//! - `trade_stage` — **流程轴** (见 [`super::nt_stages`])。回答"哪一步用得上"
//!
//! ⛔ 分类不做"未知即兜底": 认不出就归 `other`, 让统计里能看见失败面,
//! 而不是把一切都塞进 `other` 之外还标成某个类别 (假精度)。

#![forbid(unsafe_code)]

/// 资产形态 (格式轴)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    /// 表格 (xlsx/xls/csv/tsv)
    Table,
    /// 演示文稿 (ppt/pptx)
    Slide,
    /// 文档 (doc/docx/rtf/odt)
    Doc,
    /// PDF
    Pdf,
    /// 图片 (jpg/png/gif/bmp/webp/tiff/heic)
    Image,
    /// 视频 (mp4/avi/mov/wmv/mkv/flv/m4v/rmvb)
    Video,
    /// 音频 (mp3/wav/wma/amr/aac)
    Audio,
    /// 压缩包 (zip/rar/7z/tar/gz)
    Archive,
    /// 矢量/工程图 (dwg/dxf/step/igs/stl/sldprt)
    Cad,
    /// 其他/未识别
    Other,
}

impl AssetKind {
    /// 数据库存储值。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Slide => "slide",
            Self::Doc => "doc",
            Self::Pdf => "pdf",
            Self::Image => "image",
            Self::Video => "video",
            Self::Audio => "audio",
            Self::Archive => "archive",
            Self::Cad => "cad",
            Self::Other => "other",
        }
    }
}

/// 语义主题 (topic 轴)。返回 `Option`: 认不出返回 None, 不硬塞。
pub fn classify_kind(file_name: &str) -> AssetKind {
    let ext = ext_lower(file_name);
    match ext.as_str() {
        "xlsx" | "xls" | "xlsm" | "csv" | "tsv" | "et" => AssetKind::Table,
        "pptx" | "ppt" | "pps" | "ppsx" | "dps" => AssetKind::Slide,
        "docx" | "doc" | "rtf" | "odt" | "wps" => AssetKind::Doc,
        "pdf" => AssetKind::Pdf,
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "heic"
        | "raw" | "psd" | "ai" | "svg" => AssetKind::Image,
        "mp4" | "avi" | "mov" | "wmv" | "mkv" | "flv" | "m4v" | "rmvb" | "rm" | "3gp" => {
            AssetKind::Video
        }
        "mp3" | "wav" | "wma" | "amr" | "aac" | "flac" | "m4a" => AssetKind::Audio,
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "tgz" => AssetKind::Archive,
        "dwg" | "dxf" | "step" | "stp" | "igs" | "iges" | "stl" | "sldprt" | "sldasm" => {
            AssetKind::Cad
        }
        _ => AssetKind::Other,
    }
}

/// 语义主题 (topic 轴)。返回 `Option<&'static str>`: 认不出返回 None。
pub fn classify_topic(rel_path: &str) -> Option<&'static str> {
    if has(rel_path, &["价格表", "报价", "定价", "询价表"]) {
        Some("价格表")
    } else if has(rel_path, &["资质", "认证", "证书", "API", "CE", "WRAS", "ISO", "UL", "FM"]) {
        Some("资质证书")
    } else if has(rel_path, &["案例", "业绩", "项目"]) {
        Some("项目案例")
    } else if has(rel_path, &["图纸", "CAD", "dwg", "模型"]) {
        Some("技术图纸")
    } else if has(rel_path, &["检测报告", "第三方", "第3方", "报告"]) {
        Some("检测报告")
    } else if has(rel_path, &["海关数据", "采购商", "客户", "询盘", "询价"]) {
        Some("客户线索")
    } else if has(rel_path, &["展会", "展位", "广交会", "展画"]) {
        Some("展会物料")
    } else if has(rel_path, &["视频", "视频素材", "待剪辑"]) {
        Some("产品视频")
    } else if has(rel_path, &["产品图", "产品配套", "大尺寸产品图", "西语站"]) {
        Some("产品图片")
    } else if has(rel_path, &["培训", "课件", "学习资料", "分享"]) {
        Some("培训资料")
    } else if has(rel_path, &["订单", "船期", "出运", "单证"]) {
        Some("订单单证")
    } else {
        None
    }
}

fn ext_lower(file_name: &str) -> String {
    file_name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn has(s: &str, keys: &[&str]) -> bool {
    keys.iter().any(|k| s.contains(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_kind_covers_all_media_classes() {
        assert_eq!(classify_kind("价格表.xlsx"), AssetKind::Table);
        assert_eq!(classify_kind("a.XLS"), AssetKind::Table, "大写扩展名也要认");
        assert_eq!(classify_kind("公司样本.pptx"), AssetKind::Slide);
        assert_eq!(classify_kind("证书.pdf"), AssetKind::Pdf);
        assert_eq!(classify_kind("产品图.JPG"), AssetKind::Image);
        assert_eq!(classify_kind("发货案例.mp4"), AssetKind::Video);
        assert_eq!(classify_kind("语音.wav"), AssetKind::Audio);
        assert_eq!(classify_kind("备份.zip"), AssetKind::Archive);
        assert_eq!(classify_kind("阀体.dwg"), AssetKind::Cad);
        assert_eq!(classify_kind("readme"), AssetKind::Other, "无扩展名 → other");
        assert_eq!(classify_kind("a.weird"), AssetKind::Other);
    }

    #[test]
    fn classify_kind_matches_observed_smb_extensions() {
        // 素材库实测出现的扩展名 —— 这几个必须能归位
        for (f, want) in [
            ("Thumbs.db", AssetKind::Other),
            ("mdbx.dat", AssetKind::Other),
            ("未标题-1.psd", AssetKind::Image),
            ("新建 PPT 演示文稿.ppt", AssetKind::Slide),
            ("菲律宾海水淡化项目.mp4", AssetKind::Video),
            ("海运询价表.xls", AssetKind::Table),
            ("价格分工.xls", AssetKind::Table),
        ] {
            assert_eq!(classify_kind(f), want, "file={f}");
        }
    }

    #[test]
    fn classify_topic_returns_none_when_unknown() {
        assert_eq!(classify_topic("驱动精灵搬家目录/x.txt"), None);
        assert_eq!(classify_topic(""), None);
    }

    #[test]
    fn classify_topic_maps_observed_dirs() {
        assert_eq!(classify_topic("销售资料/价格表/2026年最新价格表/11、x.xlsx"), Some("价格表"));
        assert_eq!(classify_topic("销售资料/公司资质证书/API证书/a.pdf"), Some("资质证书"));
        assert_eq!(classify_topic("销售资料/销售案例/格鲁吉亚项目案例.pdf"), Some("项目案例"));
        assert_eq!(classify_topic("待剪辑阀门视频素材/a.mp4"), Some("产品视频"));
        assert_eq!(classify_topic("营销资料/产品配套/a.jpg"), Some("产品图片"));
        assert_eq!(classify_topic("销售资料/检测报告模板/a.pdf"), Some("检测报告"));
    }
}