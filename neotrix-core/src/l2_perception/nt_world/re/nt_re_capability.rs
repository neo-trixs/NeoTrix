//! RE 工具契约 —— 逆向工程能力面的**注册表与探测层**（L2 感知）
//!
//! ## 为什么在 L2 感知层
//!
//! 逆向工程的本质是「**读懂一个不属于本仓库的产物**」——外部二进制、
//! 外部 APK、外部 .NET 程序集、外部运行时行为。它与 `nt_world_code_search`
//! （读外部源码）、`social_access`（读外部平台）同族：**输入在外部、产出是结构化事实**。
//! 放 L5 会让「感知」变成「推理」，放 L1 会让「行动」承担纯读取 —— 都不对。
//!
//! ## 这一层做什么 / 不做什么（防无边界膨胀）
//!
//! **做**：① 声明有哪些 RE 工具、各自能接受什么输入；② 探测本机是否装了；
//! ③ 把「工具缺失」变成**可查询的结构化状态**而不是运行时 panic。
//!
//! **不做**：❌ 不自己实现反编译/反汇编算法；❌ 不解析各工具的私有输出格式
//! （那是各 adapter 的事）；❌ 不在没装工具时静默降级成"假装分析过"
//! （`ReCapability::probe` 恒 fail-closed —— 报告「没装」比编造结论可靠）。
//!
//! ## 熔炼来源（2026-10-14 URL-only，只取机制不取码）
//!
//! | 源 | 机制 | 本仓落点 |
//! |---|---|---|
//! | Ghidra / GhidraMCP | 多语言 SRE 框架 + 工具经 MCP 暴露给 agent | `ReToolKind::Disassembler`；MCP 暴露是**上层**事，本层只管「工具在不在」 |
//! | ImHex | 十六进制视图作为**通用底材**（先看原始字节，再谈语义） | `ReToolKind::HexViewer` + `ReTarget::blob` 变体 |
//! | jadx / ILSpy / Cpp2IL | 各自语言生态的 dex→源码 / 程序集→源码 / IL2CPP 还原 | `ReToolKind::Decompiler` 的 `target_language` 维度 |
//! | frida / mitmproxy | **运行时**插桩与流量观察（静态之外的第二条腿） | `ReToolKind::RuntimeProbe` |
//! | morluto/rea | 「一个 MCP 打通多类目标」＝工具清单是**数据**不是硬编码 | 本文件的 `ReToolKind` 表 + `probe_all` |
//! | universal-modder | 领域经验库（每个目标的坑）｜  **不采纳**：那是知识库职责，本仓已有 `experience` 子树，造第二套即平行机制 |
//!
//! **不采信的外部声明**：各源 README 的星标数/性能倍数无独立源，按 NTS-B10.4
//! 不复述为事实。

use std::collections::BTreeMap;
use std::fmt;

// ============================================================================
// 工具类型
// ============================================================================

/// RE 工具的**能力类别**（不是具体产品名）。
///
/// 抽象成类别而非枚举具体工具，是为了让「装了哪些工具」成为**运行时事实**：
/// 新增一个后端只需注册一条，不改编任何判定逻辑。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReToolKind {
    /// 十六进制/原始字节查看（最底层的通用底材：任何目标都能先看字节）。
    HexViewer,
    /// 反汇编（机器码 → 指令）。
    Disassembler,
    /// 反编译（机器码/字节码 → 伪源码）。
    Decompiler,
    /// 运行时插桩/动态行为观察（静态分析看不到的那部分）。
    RuntimeProbe,
    /// 流量/协议层观察。
    TrafficProbe,
}

impl ReToolKind {
    /// 类别的一句话职责（文档即判据，不靠记忆）。
    pub fn duty(self) -> &'static str {
        match self {
            Self::HexViewer => "查看原始字节/十六进制（任何目标的通用底材）",
            Self::Disassembler => "机器码 → 指令序列",
            Self::Decompiler => "机器码/字节码 → 可读伪源码",
            Self::RuntimeProbe => "运行时插桩，观察静态分析看不到的行为",
            Self::TrafficProbe => "网络流量/协议层观察",
        }
    }

    /// 该类别**是否必须**才能给出可信结论。
    ///
    /// ⛔ 关键纪律：类别之间**不可互相冒充**。只有 `HexViewer` 是普适底材，
    /// 其余都绑特定目标形态 —— 没有 disasm 就声称"已反汇编"比不做更糟
    /// （会让人以为分析过了）。
    pub fn is_required_for_analysis(self) -> bool {
        !matches!(self, Self::HexViewer)
    }
}

impl fmt::Display for ReToolKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::HexViewer => "hex",
            Self::Disassembler => "disasm",
            Self::Decompiler => "decompile",
            Self::RuntimeProbe => "runtime",
            Self::TrafficProbe => "traffic",
        };
        f.write_str(s)
    }
}

// ============================================================================
// 目标形态
// ============================================================================

/// 逆向目标的技术形态 —— 决定「哪些工具对这个目标有意义」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReTarget {
    /// 原生机器码（ELF / PE / Mach-O）。
    NativeBinary,
    /// Android 应用包（dex/so 混合）。
    AndroidApk,
    /// .NET 程序集（IL → C#）。
    DotNetAssembly,
    /// JS/TS 生态产物（Electron / Node 包）。
    JavaScriptBundle,
    /// 移动端原生壳（IL2CPP，Unity 常见）。
    Il2CppBinary,
    /// 网络流量（无文件形态）。
    NetworkTraffic,
}

impl ReTarget {
    /// 该目标形态**适配**的工具类别。
    ///
    /// 这是本层唯一带"领域知识"的地方，也是它值得被单独测的原因：
    /// 判据错了会让调用方拿 hex viewer 去反编译 .NET 程序集。
    pub fn applicable_kinds(self) -> &'static [ReToolKind] {
        match self {
            Self::NativeBinary => &[ReToolKind::HexViewer, ReToolKind::Disassembler],
            Self::AndroidApk => &[ReToolKind::HexViewer, ReToolKind::Decompiler],
            Self::DotNetAssembly => &[ReToolKind::HexViewer, ReToolKind::Decompiler],
            Self::JavaScriptBundle => &[ReToolKind::HexViewer, ReToolKind::Decompiler],
            Self::Il2CppBinary => &[ReToolKind::HexViewer, ReToolKind::Decompiler],
            Self::NetworkTraffic => &[ReToolKind::TrafficProbe],
        }
    }
}

// ============================================================================
// 能力探测
// ============================================================================

/// 单个 RE 工具的探测结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReProbe {
    /// 本机可用（`version` 是工具自报版本，可能为空串）。
    Available { version: String },
    /// 未安装/不可执行（`hint` 是给调用方的可执行建议，恒非空）。
    Missing { hint: String },
}

impl ReProbe {
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available { .. })
    }
}

/// 一个已注册的 RE 后端（工具 + 怎么调它）。
///
/// **只存「命令怎么拼」，不执行**：执行留给 adapter，避免本文件变成
/// 一堆 `Command::new` 的泥潭（也避免域内出现未受测的进程派生）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReCapability {
    /// 产品名（如 `jadx`），唯一键。
    pub name: String,
    /// 它属于哪个能力类别。
    pub kind: ReToolKind,
    /// 适配的目标形态。
    pub target: ReTarget,
    /// 可执行文件名（探测用，也是命令首段）。
    pub binary: String,
    /// 安装提示（`Missing` 时给调用方看）。
    pub install_hint: String,
}

impl ReCapability {
    /// 构造一条注册项（`name` 与 `binary` 同名是常态，故给便捷构造）。
    pub fn new(name: &str, kind: ReToolKind, target: ReTarget, install_hint: &str) -> Self {
        Self {
            name: name.to_string(),
            kind,
            target,
            binary: name.to_string(),
            install_hint: install_hint.to_string(),
        }
    }
}

/// RE 能力面的门面：工具注册表 ＋ 目标适配查询。
///
/// 设计取舍：**注册表是数据、探测是纯查询**。本类型**不做任何 I/O**
/// （探测由上层注入探测器，见 [`ReProbeFn`]），因此可单测、零副作用。
#[derive(Debug, Clone, Default)]
pub struct ReRegistry {
    caps: BTreeMap<String, ReCapability>,
}

/// 探测器：给定可执行文件名，返回它是否可用。
///
/// 抽象成函数指针而非内部直接 `Command::new`：**测试可注入假探测器**，
/// 生产由上层接真实探测（`which` / `--version`）。这是「本层不派生进程」
/// 的兑现方式。
pub type ReProbeFn<'a> = &'a dyn Fn(&str) -> ReProbe;

impl ReRegistry {
    /// 空注册表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 载入**默认识别表**（覆盖 6 类目标 × 各生态主流工具）。
    ///
    /// 收录标准（判据写在代码里，不靠 README 星标）：工具必须是**该生态的
    /// 事实标准或 NSA 级官方框架**，且能以单个可执行文件形式调用。
    pub fn with_defaults() -> Self {
        let mut r = Self::new();
        for c in default_capabilities() {
            r.register(c);
        }
        r
    }

    /// 注册一条（同 `name` 覆盖 —— 允许用户用同名自有封装替换默认项）。
    pub fn register(&mut self, cap: ReCapability) {
        self.caps.insert(cap.name.clone(), cap);
    }

    /// 全部已注册工具（按名字序，确定性）。
    pub fn all(&self) -> Vec<&ReCapability> {
        self.caps.values().collect()
    }

    /// 按类别筛。
    pub fn by_kind(&self, kind: ReToolKind) -> Vec<&ReCapability> {
        self.caps.values().filter(|c| c.kind == kind).collect()
    }

    /// 某目标形态**适用**的工具（不是"装了的所有工具"）。
    pub fn applicable_to(&self, target: ReTarget) -> Vec<&ReCapability> {
        self.caps.values().filter(|c| c.target == target).collect()
    }

    /// 探测全部工具 ⇒ 按目标形态归组的可用性。
    ///
    /// 返回 `BTreeMap<ReTarget, BTreeMap<ReToolKind, ReProbe>>`：
    /// **每个「目标 × 必需类别」都必须 `Available` 才算该目标可分析**
    /// （调用方的判据，见 [`ReRegistry::analyzable`]）。
    pub fn probe_all(
        &self,
        probe: ReProbeFn<'_>,
    ) -> BTreeMap<ReTarget, BTreeMap<ReToolKind, ReProbe>> {
        let mut out: BTreeMap<ReTarget, BTreeMap<ReToolKind, ReProbe>> = BTreeMap::new();
        for cap in self.caps.values() {
            let entry = out.entry(cap.target).or_default();
            // 同类别多工具时，**任一可用即该类别可用**（不要求全部安装）。
            let slot = entry.entry(cap.kind).or_insert_with(|| ReProbe::Missing {
                hint: format!("未找到任何 {} 工具", cap.kind),
            });
            let cur = probe(&cap.binary);
            if cur.is_available() && !slot.is_available() {
                *slot = cur;
            }
        }
        out
    }

    /// 某目标形态此刻**是否可分析**（fail-closed：缺任一必需类别 ⇒ 否）。
    ///
    /// 这是本层对外最重要的一条判据：它让"没装工具"变成一个**明确的不**，
    /// 而不是让上层拿 hex 视图冒充反编译结论。
    pub fn analyzable(&self, target: ReTarget, probe: ReProbeFn<'_>) -> Analyzability {
        let need: Vec<ReToolKind> = target
            .applicable_kinds()
            .iter()
            .copied()
            .filter(|k| k.is_required_for_analysis())
            .collect();
        if need.is_empty() {
            // 纯 HexViewer 目标（当前无）：视为可分析（看字节不需要别的）。
            return Analyzability::Ready {
                satisfied_by: Vec::new(),
            };
        }
        let report = self.probe_all(probe);
        let mut missing = Vec::new();
        let mut satisfied = Vec::new();
        for kind in need {
            let ok = report
                .get(&target)
                .and_then(|m| m.get(&kind))
                .map(|p| p.is_available())
                .unwrap_or(false);
            if ok {
                satisfied.push(kind);
            } else {
                missing.push(kind);
            }
        }
        if missing.is_empty() {
            Analyzability::Ready {
                satisfied_by: satisfied,
            }
        } else {
            let hints = self
                .caps
                .values()
                .filter(|c| c.target == target && missing.contains(&c.kind))
                .map(|c| c.install_hint.clone())
                .collect();
            Analyzability::Blocked {
                target,
                missing,
                hints,
            }
        }
    }
}

/// 某目标形态的可分析性裁决（`analyzable` 的返回）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Analyzability {
    /// 必需类别齐备；`satisfied_by` 是实际提供了能力的工具类别。
    Ready { satisfied_by: Vec<ReToolKind> },
    /// 缺必需类别 ⇒ **不可分析**（fail-closed）。
    ///
    /// `hints` 恒非空：拿不到安装建议就等于让调用方猜，属不可接受。
    Blocked {
        target: ReTarget,
        missing: Vec<ReToolKind>,
        hints: Vec<String>,
    },
}

impl Analyzability {
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }
}

// ============================================================================
// 默认识别表
// ============================================================================

/// 各生态主流 RE 工具（收录判据见 [`ReRegistry::with_defaults`] 文档）。
///
/// ⛔ 本表**不含**任何工具的私有参数知识 —— 各工具怎么拼命令行是
/// adapter 的职责。加新工具时只加一行 + 一个 adapter，不改本文件。
pub fn default_capabilities() -> Vec<ReCapability> {
    vec![
        // ── 通用底材：原始字节 ──
        ReCapability::new(
            "xxd",
            ReToolKind::HexViewer,
            ReTarget::NativeBinary,
            "macOS 自带；Linux 装 vim-common；Windows 用 certutil -dump",
        ),
        // ── 原生二进制 ──
        ReCapability::new(
            "ghidra",
            ReToolKind::Disassembler,
            ReTarget::NativeBinary,
            "https://github.com/NationalSecurityAgency/ghidra（JDK 17+ 运行）",
        ),
        ReCapability::new(
            "otool",
            ReToolKind::Disassembler,
            ReTarget::NativeBinary,
            "Xcode command line tools；macOS 原生 Mach-O 反汇编",
        ),
        // ── Android ──
        ReCapability::new(
            "jadx",
            ReToolKind::Decompiler,
            ReTarget::AndroidApk,
            "https://github.com/skylot/jadx（需 JRE）",
        ),
        // ── .NET ──
        ReCapability::new(
            "ilspycmd",
            ReToolKind::Decompiler,
            ReTarget::DotNetAssembly,
            "dotnet tool install -g ilspycmd",
        ),
        // ── JS/TS ──
        ReCapability::new(
            "prettier",
            ReToolKind::Decompiler,
            ReTarget::JavaScriptBundle,
            "npm i -g prettier（仅格式化；语义分析仍需人工）",
        ),
        // ── IL2CPP ──
        ReCapability::new(
            "cpp2il",
            ReToolKind::Disassembler,
            ReTarget::Il2CppBinary,
            "https://github.com/SamboyCoding/Cpp2IL（WIP：只出伪代码与文本分析）",
        ),
        // ── 运行时插桩 ──
        ReCapability::new(
            "frida",
            ReToolKind::RuntimeProbe,
            ReTarget::NativeBinary,
            "pip install frida-tools / npm i frida",
        ),
        // ── 流量 ──
        ReCapability::new(
            "mitmproxy",
            ReToolKind::TrafficProbe,
            ReTarget::NetworkTraffic,
            "pipx install mitmproxy（或 brew install mitmproxy）",
        ),
    ]
}

// ============================================================================
// 单测
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// 假探测器：`installed` 里的名字算可用。
    fn fake(installed: &[&'static str]) -> Box<dyn Fn(&str) -> ReProbe> {
        let owned: Vec<&'static str> = installed.to_vec();
        Box::new(move |bin: &str| {
            if owned.iter().any(|i| *i == bin) {
                ReProbe::Available {
                    version: "fake".to_string(),
                }
            } else {
                ReProbe::Missing {
                    hint: format!("未安装 {bin}"),
                }
            }
        })
    }

    #[test]
    fn test_default_table_covers_six_target_shapes() {
        let r = ReRegistry::with_defaults();
        // 每个目标形态至少有一条注册项（否则 applicable_kinds 是死数据）。
        let targets = [
            ReTarget::NativeBinary,
            ReTarget::AndroidApk,
            ReTarget::DotNetAssembly,
            ReTarget::JavaScriptBundle,
            ReTarget::Il2CppBinary,
            ReTarget::NetworkTraffic,
        ];
        for t in targets {
            assert!(
                !r.applicable_to(t).is_empty(),
                "{t:?} 在默��表里没有任何工具 ⇒ applicable_kinds 是死数据"
            );
        }
    }

    #[test]
    fn test_analyzable_blocked_when_nothing_installed() {
        let r = ReRegistry::with_defaults();
        let v = r.analyzable(ReTarget::AndroidApk, &*fake(&[]));
        assert!(!v.is_ready(), "零安装时必须判不可分析（fail-closed）");
        match v {
            Analyzability::Blocked { missing, hints, .. } => {
                assert!(missing.contains(&ReToolKind::Decompiler));
                assert!(
                    !hints.is_empty(),
                    "Blocked 必须带安装建议，否则调用方只能猜"
                );
            }
            other => panic!("应为 Blocked，实得 {other:?}"),
        }
    }

    #[test]
    fn test_analyzable_ready_when_required_kind_present() {
        let r = ReRegistry::with_defaults();
        let v = r.analyzable(ReTarget::AndroidApk, &*fake(&["jadx"]));
        assert!(v.is_ready(), "jadx 在位时 AndroidApk 应判可分析：{v:?}");
        match v {
            Analyzability::Ready { satisfied_by } => {
                assert!(satisfied_by.contains(&ReToolKind::Decompiler));
            }
            other => panic!("应为 Ready，实得 {other:?}"),
        }
    }

    /// 反向钉住「hex 不能冒充 decompile」这条纪律：
    /// 只装 hex 工具时，AndroidApk 仍必须判不可分析。
    #[test]
    fn test_hex_viewer_does_not_satisfy_decompiler_requirement() {
        let r = ReRegistry::with_defaults();
        let v = r.analyzable(ReTarget::AndroidApk, &*fake(&["xxd"]));
        assert!(
            !v.is_ready(),
            "只有 hex viewer 时把 AndroidApk 判成可分析 = 让上层拿字节视图冒充反编译结论"
        );
    }

    #[test]
    fn test_traffic_target_needs_no_binary_tool() {
        let r = ReRegistry::with_defaults();
        // 流量目标唯一必需类别是 TrafficProbe（HexViewer 对它不适用）。
        let ready = r.analyzable(ReTarget::NetworkTraffic, &*fake(&["mitmproxy"]));
        assert!(ready.is_ready());
        let blocked = r.analyzable(ReTarget::NetworkTraffic, &*fake(&[]));
        assert!(!blocked.is_ready());
    }

    /// 同类别多工具：**任一可用即满足**（不要求全部安装）。
    #[test]
    fn test_any_tool_of_kind_satisfies() {
        let mut r = ReRegistry::new();
        r.register(ReCapability::new(
            "ghidra",
            ReToolKind::Disassembler,
            ReTarget::NativeBinary,
            "NSA ghidra",
        ));
        r.register(ReCapability::new(
            "otool",
            ReToolKind::Disassembler,
            ReTarget::NativeBinary,
            "Xcode CLT",
        ));
        let v = r.analyzable(ReTarget::NativeBinary, &*fake(&["otool"]));
        assert!(v.is_ready(), "两个 disasm 工具装其一即应可分析");
    }

    #[test]
    fn test_register_overrides_same_name() {
        let mut r = ReRegistry::with_defaults();
        let before = r.all().len();
        r.register(ReCapability::new(
            "ghidra",
            ReToolKind::Disassembler,
            ReTarget::NativeBinary,
            "自建封装",
        ));
        assert_eq!(r.all().len(), before, "同名注册应覆盖而非新增");
    }

    #[test]
    fn test_probe_all_is_deterministic() {
        let r = ReRegistry::with_defaults();
        let probe = &*fake(&["jadx"]);
        let a = r.probe_all(&probe);
        let b = r.probe_all(&probe);
        assert_eq!(a, b, "BTreeMap 序应保证两次探测结果逐字节相同");
    }

    #[test]
    fn test_tool_kind_display_and_duty_nonempty() {
        for k in [
            ReToolKind::HexViewer,
            ReToolKind::Disassembler,
            ReToolKind::Decompiler,
            ReToolKind::RuntimeProbe,
            ReToolKind::TrafficProbe,
        ] {
            assert!(!k.to_string().is_empty());
            assert!(
                !k.duty().is_empty(),
                "{k} 缺职责说明 ⇒ 调用方无法判该用它干什么"
            );
        }
    }
}
