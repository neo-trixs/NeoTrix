//! 贸易域汇率快照（D2 纯逻辑面）——「把当时的汇率钉在单据上」的不可协商底座。
//!
//! # 背景：为什么需要「快照」而不是「查现汇率」
//!
//! 贸易面现在有 `fx_rate` 字段（`orchestrator.rs` / `finance_compliance.rs` /
//! `trade_core.rs`），但那个字段**只在空中流转、不落快照** ⇒ 结算与退款时用的是
//! **当下的**汇率。后果是：一张三个月前开的 PO，今天复算时算出的本位币金额
//! 与当时入账的金额**对不上**，而谁也说不清差额是汇率波动还是算错了。
//!
//! ⇒ 单据（PO / 报价 / 付款）必须在**成交那一刻**把汇率**连同报价时刻与来源**
//! 一起钉住（= 快照），历史单据才能用**当时的**汇率**复算**、**重放**、**对账**。
//! 查现汇率只能回答「现在值多少」，回答不了「当时按多少算的」。
//!
//! # 为什么金额与汇率都必须是整数（全程零 f64）
//!
//! - `0.1_f64 + 0.2_f64 == 0.30000000000000004`（≠ `0.3`）⇒ 逐笔累加进
//!   现行 DDL 的 `REAL` 列后，台账与分录对账**恒差一分**，且差额随笔数漂移
//!   ——这是「钱对不上」的**结构性**根因，不是显示层问题，格式化只能遮症状。
//! - 「浮点金额 × 100 得整数分」这条路**本身就漏**：`0.07_f64 * 100.0 ==
//!   7.000000000000001`、`0.29_f64 * 100.0 == 28.999999999999996`。
//! - `1.005_f64` 本身已偏（约 `1.00499999999999989`），`* 100` 得
//!   `100.49999999999999`，`round()` 得 `100` 而 half-up 期望 `101`。
//! - 汇率更脆：`1.035_f64 * 1e6 == 1034999.9999999999`（**不是** `1035000`）；
//!   `1.0000005_f64 * 1e6 == 1000000.5000000001`（**不是**十进制精确值
//!   `1000000.5`）⇒ half-up 的**边界值在 f64 里根本不精确**。
//!   ⇒ 汇率快照若由 f64 构造，历史单据的复算结果会随**取整路径**漂移。
//!
//! ⇒ 本文件**解析走字符串逐位**、**换算走 i128 中间量 + 整数除法 + half-up**，
//! **全程零 f64 参与**（`rate_minor` 是 1e-6 微单位整数，如 `1.1` ⇒ `1_100_000`）。
//! 与同族 D1 文件 `nt_trade_money.rs`（金额整数化）同律：整数账本的对账差异
//! 只能是「人写错了」，不会是「浮点尾差」。
//!
//! # 范围声明（本文件**只提供纯逻辑**）
//!
//! 本文件只提供**类型 + 解析 + 舍入 + 换算 + 展示 + 溢出保护**：
//! - **不改**现有 `f64` 的 `fx_rate` 字段与其结构体定义；
//! - **不改** DDL、不加 migration；
//! - **不落库**。
//!
//! 落库列（PO / 报价 / 付款三表）、写路径、读路径由**后续独立任务**处理
//! （`nt_trade_store.rs` 他窗 WIP 中）；本文件是那条路的
//! **可独立交付面**（先有可测的纯逻辑，后有落库与契约）。
//!
//! # 为什么 [`FxSource`] 只有两个变体
//!
//! **仓内无外部汇率源**（结算试算要求调用方显式给 `fx_rate`）⇒ 快照的 rate
//! **只能来自调用方**。故 `FxSource` 只有 `Manual`（人工/调用方给定）与
//! `Api`（外部 API 提供，**本仓尚未接入 ⇒ 仅为区分位**）两个变体。
//! 保留 `Api` 是为了让「将来接入自动汇率源」这件事**在类型层面可区分**
//! （审计时能回答「这单据的汇率是人填的还是机器取的」），而**不是**现在就
//! 假装有外部源。
//!
//! # 错误风格
//!
//! 与同目录 `nt_trade_money.rs` 同律：失败返回 `Result<_, String>` 且原因
//! 写进错误串（可被调用方按关键字分流）；生产代码**不** `unwrap`/`expect`/
//! `panic!`（测试内可用 `expect`）。

#![forbid(unsafe_code)]

/// 汇率的小数位数：快照里的汇率是 **1e-6 微单位**整数。
///
/// `1.1` ⇒ `1_100_000`；`0.5` ⇒ `500_000`。
pub const FX_RATE_SCALE: u32 = 6;

/// 汇率快照的缩放因子（= `10^FX_RATE_SCALE` = 1_000_000）。
pub const FX_RATE_SCALE_FACTOR: i128 = 1_000_000;

/// 汇率来源（仓内**无外部汇率源** ⇒ 只能来自调用方 ⇒ 必须可区分）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FxSource {
    /// 人工/调用方给定（`fx_rate` 由调用方显式传入）。
    Manual,
    /// 由某个外部 API 提供（本仓尚未接入 ⇒ 仅为区分位）。
    Api,
}

/// 汇率快照（落库面用；本文件**只提供纯逻辑**，不改 DDL）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxSnapshot {
    /// 汇率：**1e-6 微单位**（6 位小数）的整数 ⇒ 如 1.1 ⇒ 1_100_000。
    pub rate_minor: i64,
    /// 本位币（如 "USD"）。
    pub base_currency: String,
    /// 报价时刻（Unix 秒）。
    pub quoted_at: i64,
    /// 来源。
    pub source: FxSource,
}

impl FxSnapshot {
    /// 从十进制字符串建快照（**⛔ 禁 f64**：`1.035_f64 * 1e6 ==
    /// 1034999.9999999999`、`1.0000005_f64 * 1e6 == 1000000.5000000001`
    /// ——这类误差会直接进账）。
    ///
    /// 规则：
    /// - 可选前导 `-`（**不接受 `+`**）；
    /// - **须有整数位**（`.5` 拒绝）；小数点后**须至少一位数字**（`1.` 拒绝）；
    /// - 只接受 ASCII 数字与**至多一个小数点**（指数形式 `1e3` 拒绝、空白拒绝、
    ///   千分位 `1,000` 拒绝）；
    /// - 舍入 = **half-up（绝对值口径，`.5` 远离零进位）**：`1.0000005` ⇒
    ///   `1_000_001`，`-1.0000005` ⇒ `-1_000_001`；
    /// - 超出 `i64` 可表示范围 ⇒ Err（口径：`|rate_minor| <= i64::MAX`，故
    ///   `i64::MIN` 不可达——负值下界刻意与正值对称，避免「±边界不等价」，
    ///   与 `nt_trade_money.rs` 同口径）；
    /// - `base_currency` 口径见 [`FxSnapshot::capture`] 的说明（**宽松**：只拒
    ///   空串/纯空白/非字母，**不**强制 3 位大写）。
    ///
    /// `quoted_at`（Unix 秒）**原样透传**，本函数不校验其合理性。
    pub fn capture(
        base_currency: &str,
        rate_str: &str,
        quoted_at: i64,
        source: FxSource,
    ) -> Result<Self, String> {
        let currency = validate_base_currency(base_currency)?;
        let rate_minor = parse_rate_minor(rate_str)?;
        Ok(Self {
            rate_minor,
            base_currency: currency,
            quoted_at,
            source,
        })
    }

    /// 还原成十进制字符串（固定 6 位小数，如 "1.100000"）。
    ///
    /// 零值 ⇒ `"0.000000"`；负值 ⇒ 负号在前（`-1.100000`）。
    pub fn rate_string(&self) -> String {
        let negative = self.rate_minor < 0;
        let digits = self.rate_minor.unsigned_abs().to_string();
        let scale = FX_RATE_SCALE as usize;
        let mut out = String::with_capacity(digits.len() + scale + 3);
        if negative {
            out.push('-');
        }
        if digits.len() <= scale {
            out.push('0');
            out.push('.');
            for _ in 0..(scale - digits.len()) {
                out.push('0');
            }
            out.push_str(&digits);
        } else {
            let split = digits.len() - scale;
            out.push_str(&digits[..split]);
            out.push('.');
            out.push_str(&digits[split..]);
        }
        out
    }

    /// 用快照换算金额（**整数运算 + half-up 舍入**，⛔ 禁 f64）。
    ///
    /// `amount_minor` 是**源币**最小单位整数（如分）；返回**目标币**最小单位整数。
    ///
    /// 算式：`target = half_up(amount_minor * rate_minor / 1_000_000)`，
    /// 乘除都在 **i128** 里做（`i64 × i64` 恒不溢出 i128）⇒ 先乘后除不会
    /// 中途溢出；**最终结果**超出 `i64` ⇒ `Err`。
    ///
    /// 舍入 = **half-up（绝对值口径）**：`.5` 远离零进位 ⇒ `0.5` 分 ⇒ `1` 分；
    /// 负金额对称（`-0.5` ⇒ `-1`）。
    ///
    /// ⚠️ **精度口径**：本函数只做「**同最小单位粒度**」下的线性换算。
    /// 跨币种精度差异（如 JPY 0 位 vs USD 2 位）由**调用方**先用
    /// `nt_trade_money.rs` 的 `exponent` 口径处理；本文件**不**引入币种精度
    /// 概念（避免与 `MoneyCurrency` 重复定义权威）。
    pub fn convert_minor(&self, amount_minor: i64) -> Result<i64, String> {
        let product = (amount_minor as i128)
            .checked_mul(self.rate_minor as i128)
            .ok_or_else(convert_overflow_message)?;
        let negative = product < 0;
        let magnitude = product.unsigned_abs();
        let mut quotient = magnitude / FX_RATE_SCALE_FACTOR as u128;
        let remainder = magnitude % FX_RATE_SCALE_FACTOR as u128;
        // half-up：余数 ≥ 一半 ⇒ 进位（绝对值口径 ⇒ 负数对称）
        if remainder * 2 >= FX_RATE_SCALE_FACTOR as u128 {
            quotient += 1;
        }
        if quotient > i64::MAX as u128 {
            return Err(convert_overflow_message());
        }
        let magnitude_i64 = quotient as i64;
        Ok(if negative { -magnitude_i64 } else { magnitude_i64 })
    }
}

/// 校验本位币代码（**宽松口径**）。
///
/// 口径：**只拒空串 / 纯空白 / 含非 ASCII 字母的字符**；**不**强制「3 位大写」
/// —— 真实世界的币种标识不止 ISO 4217 的 3 位大写码（还有历史码、结算口径码、
/// 调用方自定义口径），自造「必须 3 位大写」的严格性会把**合法**输入挡在门外，
/// 而严格性带来的好处（防错码）远小于误拒成本。
///
/// 通过校验后**原样保留**（**不** trim、**不**转大写）⇒ 快照记录的是
/// 调用方给的**原口径**，便于回溯「这单据当时写的是什么」。
fn validate_base_currency(base_currency: &str) -> Result<String, String> {
    if base_currency.trim().is_empty() {
        return Err("本位币为空串".to_string());
    }
    if let Some(bad) = base_currency.chars().find(|ch| !ch.is_ascii_alphabetic()) {
        return Err(format!(
            "本位币含非法字符 {bad:?}（只接受 ASCII 字母，不强制长度与大小写）"
        ));
    }
    Ok(base_currency.to_string())
}

/// 解析十进制字符串 ⇒ 1e-6 微单位整数（**字符串逐位，全程整数，零 f64**）。
fn parse_rate_minor(raw: &str) -> Result<i64, String> {
    if raw.is_empty() {
        return Err("汇率为空串".to_string());
    }
    let bytes = raw.as_bytes();
    let mut idx = 0usize;
    let negative = match bytes[0] {
        b'-' => {
            idx = 1;
            true
        }
        b'+' => return Err("汇率不接受显式正号 '+'（只允许可选前导 '-'）".to_string()),
        _ => false,
    };

    // 整数位
    let int_start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    let int_part = &raw[int_start..idx];
    if int_part.is_empty() {
        if idx < bytes.len() {
            if bytes[idx] == b'.' {
                return Err("汇率缺少整数位（小数点前无数字）".to_string());
            }
            return Err(illegal_char_message(bytes[idx], idx));
        }
        return Err("汇率缺少整数位".to_string());
    }

    // 小数位
    let mut frac_part = "";
    if idx < bytes.len() && bytes[idx] == b'.' {
        idx += 1;
        let frac_start = idx;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            idx += 1;
        }
        frac_part = &raw[frac_start..idx];
        if frac_part.is_empty() {
            return Err("汇率小数点后缺少数字".to_string());
        }
    }

    // 尾随垃圾（含第二个小数点、指数形式、空白、非 ASCII 字符）
    if idx < bytes.len() {
        return Err(illegal_char_message(bytes[idx], idx));
    }

    let scale = FX_RATE_SCALE as usize;
    let frac_bytes = frac_part.as_bytes();

    // 整数位 → 绝对值（u64 累乘，溢出即拒）
    let mut int_value: u64 = 0;
    for byte in int_part.as_bytes() {
        let digit = u64::from(byte - b'0');
        int_value = int_value
            .checked_mul(10)
            .and_then(|value| value.checked_add(digit))
            .ok_or_else(|| overflow_message(raw))?;
    }
    // × 1e6
    let mut minor_abs = int_value
        .checked_mul(1_000_000u64)
        .ok_or_else(|| overflow_message(raw))?;
    // 小数位前 6 位（不足补零；最多 999_999 ⇒ 不会溢出）
    let mut frac_scaled: u64 = 0;
    for i in 0..scale {
        let digit = if i < frac_bytes.len() {
            u64::from(frac_bytes[i] - b'0')
        } else {
            0
        };
        frac_scaled = frac_scaled
            .checked_mul(10)
            .and_then(|value| value.checked_add(digit))
            .ok_or_else(|| overflow_message(raw))?;
    }
    minor_abs = minor_abs
        .checked_add(frac_scaled)
        .ok_or_else(|| overflow_message(raw))?;

    // half-up：被丢弃的小数位首位 ≥ 5 ⇒ 进位（绝对值口径 ⇒ 负数对称）
    if frac_bytes.len() > scale && frac_bytes[scale] >= b'5' {
        minor_abs = minor_abs
            .checked_add(1)
            .ok_or_else(|| overflow_message(raw))?;
    }

    if minor_abs > i64::MAX as u64 {
        return Err(overflow_message(raw));
    }
    let rate_minor = if negative {
        -(minor_abs as i64)
    } else {
        minor_abs as i64
    };
    Ok(rate_minor)
}

/// 汇率解析溢出错误（统一措辞，便于调用方按关键字分流）。
fn overflow_message(raw: &str) -> String {
    format!("汇率超出 i64 可表示范围: {raw}")
}

/// 换算溢出错误（统一措辞，便于调用方按关键字分流）。
fn convert_overflow_message() -> String {
    "金额换算溢出 i64".to_string()
}

/// 非法字符错误（按字符类别给出可分流的原因）。
fn illegal_char_message(byte: u8, pos: usize) -> String {
    match byte {
        b'e' | b'E' => format!(
            "汇率不接受指数形式（位置 {pos} 的 'e'）：只支持纯十进制字符串"
        ),
        b'.' => format!("汇率小数点位置非法（位置 {pos}）：至多一个小数点且须在整数位之后"),
        b' ' | b'\t' | b'\r' | b'\n' => format!("汇率不含空白（位置 {pos}）"),
        _ => {
            if byte.is_ascii_graphic() {
                format!("汇率含非法字符 '{}'（位置 {pos}）", byte as char)
            } else {
                format!("汇率含非法字节 0x{byte:02X}（位置 {pos}）")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一个快照（测试便利函数；source 默认 `Manual`）。
    fn snap(rate_minor: i64) -> FxSnapshot {
        FxSnapshot {
            rate_minor,
            base_currency: "USD".to_string(),
            quoted_at: 1_700_000_000,
            source: FxSource::Manual,
        }
    }

    /// 由十进制串建快照（测试便利函数）。
    fn capture(rate_str: &str) -> FxSnapshot {
        FxSnapshot::capture("USD", rate_str, 1_700_000_000, FxSource::Manual)
            .expect("该汇率串应可解析")
    }

    #[test]
    fn 解析_基本值_映射到_1e6_微单位() {
        assert_eq!(capture("1.1").rate_minor, 1_100_000, "1.1 ⇒ 1_100_000");
        assert_eq!(capture("1").rate_minor, 1_000_000, "1 ⇒ 1_000_000");
        assert_eq!(capture("0.5").rate_minor, 500_000, "0.5 ⇒ 500_000");
        assert_eq!(capture("0").rate_minor, 0, "0 ⇒ 0");
        assert_eq!(capture("2.25").rate_minor, 2_250_000, "2.25 ⇒ 2_250_000");
        assert_eq!(capture("7.2").rate_minor, 7_200_000, "7.2 ⇒ 7_200_000");
    }

    #[test]
    fn 解析_half_up_第七位_五及以上进位() {
        assert_eq!(
            capture("1.0000005").rate_minor,
            1_000_001,
            "1.0000005 ⇒ half-up ⇒ 1_000_001"
        );
        assert_eq!(
            capture("1.0000004").rate_minor,
            1_000_000,
            "1.0000004 ⇒ 不进位 ⇒ 1_000_000"
        );
        assert_eq!(capture("1.0000009").rate_minor, 1_000_001);
        assert_eq!(capture("1.0000015").rate_minor, 1_000_002, "1.0000015 ⇒ 1_000_002");
        assert_eq!(capture("0.0000005").rate_minor, 1, "0.0000005 ⇒ 1");
        assert_eq!(capture("0.0000004").rate_minor, 0, "0.0000004 ⇒ 0");
    }

    #[test]
    fn 解析_half_up_负数_绝对值舍入后取负() {
        assert_eq!(
            capture("-1.0000005").rate_minor,
            -1_000_001,
            "-1.0000005 ⇒ half-up（远离零）⇒ -1_000_001"
        );
        assert_eq!(capture("-1.0000004").rate_minor, -1_000_000);
        assert_eq!(capture("-1.1").rate_minor, -1_100_000);
        assert_eq!(capture("-0.5").rate_minor, -500_000);
        assert_eq!(capture("-1").rate_minor, -1_000_000);
    }

    #[test]
    fn 解析_非法输入_逐条_Err_且原因可辨() {
        for bad in [
            "", "abc", "1e3", "1.2.3", "+1", "1.", ".5", " 1", "1 ", "1,000", "1E3", "--1",
            "-", "0x10", "1-",
        ] {
            assert!(
                FxSnapshot::capture("USD", bad, 0, FxSource::Manual).is_err(),
                "非法输入须拒收: {bad:?}"
            );
        }
        let err = |bad: &str| {
            FxSnapshot::capture("USD", bad, 0, FxSource::Manual)
                .expect_err("该输入应被拒收")
        };
        assert!(err("").contains("空串"), "空串须报「空串」");
        assert!(err("abc").contains("非法字符"), "abc 须报「非法字符」");
        assert!(err("1e3").contains("指数"), "1e3 须报「指数」");
        assert!(err("1.2.3").contains("小数点"), "1.2.3 须报「小数点」");
        assert!(err("+1").contains("正号"), "+1 须报「正号」");
        assert!(err(".5").contains("整数位"), ".5 须报「整数位」");
        assert!(err("1.").contains("小数点后"), "1. 须报「小数点后」");
        assert!(err(" 1").contains("空白"), "含空白须报「空白」");
    }

    #[test]
    fn 解析_超_i64_溢出_Err_边界内精确() {
        assert!(
            FxSnapshot::capture("USD", "9223372036854775808", 0, FxSource::Manual).is_err(),
            "i64::MAX + 1 须 Err"
        );
        assert!(
            FxSnapshot::capture("USD", "-9223372036854775809", 0, FxSource::Manual).is_err(),
            "负向超界须 Err"
        );
        assert!(
            FxSnapshot::capture("USD", "99999999999999999999999", 0, FxSource::Manual).is_err(),
            "超长整数位须 Err"
        );
        assert!(
            FxSnapshot::capture("USD", "9223372036855", 0, FxSource::Manual).is_err(),
            "9223372036855 × 1e6 超出 i64 须 Err"
        );
        // 边界内：恰好 i64::MAX
        let max = FxSnapshot::capture("USD", "9223372036854.775807", 0, FxSource::Manual)
            .expect("边界内应可解析");
        assert_eq!(max.rate_minor, i64::MAX, "边界值须精确等于 i64::MAX");
        // 边界外一位
        assert!(
            FxSnapshot::capture("USD", "9223372036854.775808", 0, FxSource::Manual).is_err(),
            "边界外一位须 Err"
        );
        // 进位溢出：half-up 的 +1 越过上界 ⇒ Err（不得回绕）
        assert!(
            FxSnapshot::capture("USD", "9223372036854.7758075", 0, FxSource::Manual).is_err(),
            "half-up 进位溢出须 Err"
        );
    }

    #[test]
    fn rate_string_固定六位小数() {
        assert_eq!(snap(1_100_000).rate_string(), "1.100000");
        assert_eq!(snap(-1_100_000).rate_string(), "-1.100000");
        assert_eq!(snap(0).rate_string(), "0.000000");
        assert_eq!(snap(1).rate_string(), "0.000001");
        assert_eq!(snap(-1).rate_string(), "-0.000001");
        assert_eq!(snap(1_000_000).rate_string(), "1.000000");
        assert_eq!(snap(999_999).rate_string(), "0.999999");
        assert_eq!(snap(500_000).rate_string(), "0.500000");
        assert_eq!(snap(1_234_567_890).rate_string(), "1234.567890");
    }

    #[test]
    fn rate_string_再解析_往返稳定() {
        for raw in ["1.1", "1", "0.5", "0", "-1.1", "7.2", "0.000001"] {
            let snapshot = capture(raw);
            let again = FxSnapshot::capture("USD", &snapshot.rate_string(), 0, FxSource::Manual)
                .expect("还原串应可解析");
            assert_eq!(again.rate_minor, snapshot.rate_minor, "往返须稳定: {raw}");
        }
    }

    #[test]
    fn convert_minor_精确整数路径() {
        let rate = capture("1.1");
        assert_eq!(
            rate.convert_minor(10_000).expect("换算应成功"),
            11_000,
            "10000 分 × 1.1 ⇒ 11000 分（精确整数路径，无浮点残渣）"
        );
        let one = capture("1");
        assert_eq!(one.convert_minor(12_345).expect("换算应成功"), 12_345);
        assert_eq!(one.convert_minor(0).expect("换算应成功"), 0);
        let half = capture("0.5");
        assert_eq!(half.convert_minor(10_000).expect("换算应成功"), 5_000);
    }

    #[test]
    fn convert_minor_half_up_舍入() {
        let almost = capture("1.0000005");
        assert_eq!(
            almost.convert_minor(1).expect("换算应成功"),
            1,
            "1 分 × 1.0000005 ⇒ 1.0000005 分 ⇒ half-up ⇒ 1"
        );
        let half = capture("0.5");
        assert_eq!(
            half.convert_minor(1).expect("换算应成功"),
            1,
            "1 分 × 0.5 ⇒ 0.5 分 ⇒ half-up ⇒ 1"
        );
        assert_eq!(half.convert_minor(2).expect("换算应成功"), 1, "2 × 0.5 = 1.0 ⇒ 1");
        assert_eq!(half.convert_minor(3).expect("换算应成功"), 2, "3 × 0.5 = 1.5 ⇒ half-up ⇒ 2");
        let one_half = capture("1.5");
        assert_eq!(
            one_half.convert_minor(1).expect("换算应成功"),
            2,
            "1 分 × 1.5 ⇒ 1.5 分 ⇒ half-up ⇒ 2"
        );
        let two_half = capture("2.5");
        assert_eq!(two_half.convert_minor(1).expect("换算应成功"), 3, "1 × 2.5 ⇒ 3");
        let just_under = capture("1.0000004");
        assert_eq!(
            just_under.convert_minor(1).expect("换算应成功"),
            1,
            "1 分 × 1.0000004 ⇒ 1.0000004 分 ⇒ 余数不足半 ⇒ 1"
        );
    }

    #[test]
    fn convert_minor_负金额_对称() {
        let rate = capture("1.1");
        assert_eq!(
            rate.convert_minor(-10_000).expect("换算应成功"),
            -11_000,
            "-10000 分 × 1.1 ⇒ -11000 分"
        );
        let half = capture("0.5");
        assert_eq!(
            half.convert_minor(-1).expect("换算应成功"),
            -1,
            "-1 分 × 0.5 ⇒ -0.5 ⇒ half-up（远离零）⇒ -1"
        );
        let one_half = capture("1.5");
        assert_eq!(one_half.convert_minor(-1).expect("换算应成功"), -2, "-1 × 1.5 ⇒ -2");
    }

    #[test]
    fn convert_minor_溢出_Err() {
        let doubled = snap(2_000_000);
        assert!(
            doubled.convert_minor(i64::MAX).is_err(),
            "i64::MAX × 2.0 超出 i64 须 Err"
        );
        assert!(
            doubled.convert_minor(i64::MIN).is_err(),
            "i64::MIN × 2.0 超出 i64 须 Err"
        );
        let huge = snap(i64::MAX);
        assert!(
            huge.convert_minor(1_000_001).is_err(),
            "1_000_001 × i64::MAX 超出 i64 须 Err"
        );
        // 边界内不得误报：i64::MAX × 1.0 恰好可表示
        let one = snap(1_000_000);
        assert_eq!(
            one.convert_minor(i64::MAX).expect("边界内不应报错"),
            i64::MAX
        );
        // 同上界：i64::MAX 汇率 × 1_000_000 恰好还原为 i64::MAX（不得误报）
        assert_eq!(
            huge.convert_minor(1_000_000).expect("边界内不应报错"),
            i64::MAX
        );
    }

    #[test]
    fn base_currency_宽松口径_只拒空与空白与非字母() {
        assert!(
            FxSnapshot::capture("", "1.1", 0, FxSource::Manual).is_err(),
            "空串须 Err"
        );
        assert!(
            FxSnapshot::capture("   ", "1.1", 0, FxSource::Manual).is_err(),
            "纯空白须 Err"
        );
        assert!(
            FxSnapshot::capture("\t", "1.1", 0, FxSource::Manual).is_err(),
            "制表符须 Err"
        );
        assert!(
            FxSnapshot::capture("US1", "1.1", 0, FxSource::Manual).is_err(),
            "含数字须 Err"
        );
        // 合法值原样保留（不 trim、不转大写）
        let usd = FxSnapshot::capture("USD", "1.1", 0, FxSource::Manual).expect("USD 应合法");
        assert_eq!(usd.base_currency, "USD");
        let lower = FxSnapshot::capture("usd", "1.1", 0, FxSource::Manual).expect("usd 应合法");
        assert_eq!(lower.base_currency, "usd", "原样保留，不转大写");
        let two = FxSnapshot::capture("US", "1.1", 0, FxSource::Manual).expect("两位应合法");
        assert_eq!(two.base_currency, "US", "不强制 3 位");
    }

    #[test]
    fn 来源与时刻_原样保留_且两来源可区分() {
        let manual =
            FxSnapshot::capture("USD", "1.1", 1_700_000_000, FxSource::Manual).expect("应可建快照");
        let api =
            FxSnapshot::capture("USD", "1.1", 1_700_000_000, FxSource::Api).expect("应可建快照");
        assert_eq!(manual.quoted_at, 1_700_000_000, "报价时刻须原样保留");
        assert_eq!(api.quoted_at, 1_700_000_000, "报价时刻须原样保留");
        assert_eq!(manual.source, FxSource::Manual);
        assert_eq!(api.source, FxSource::Api);
        assert_ne!(manual.source, api.source, "两种来源须可区分");
        assert_ne!(manual, api, "仅来源不同即视为不同快照");
    }

    #[test]
    fn 快照_内容_逐字段可核对() {
        let snapshot =
            FxSnapshot::capture("CNY", "7.2", 1_699_999_999, FxSource::Manual).expect("应可建快照");
        assert_eq!(snapshot.rate_minor, 7_200_000);
        assert_eq!(snapshot.base_currency, "CNY");
        assert_eq!(snapshot.quoted_at, 1_699_999_999);
        assert_eq!(snapshot.source, FxSource::Manual);
    }

    #[test]
    fn 反证_f64_路径给不出期望值_整数化不是洁癖() {
        // f64 × 1e6 不总是精确整数 ⇒ 整数化是必要的，不是审美选择
        // （反例均为实测值：1.035×1e6 = 1034999.9999999999 ≠ 1035000）
        assert_ne!(
            1.035f64 * 1_000_000.0,
            1_035_000.0f64,
            "f64×1e6 确有残渣"
        );
        assert_ne!(0.07f64 * 100.0, 7.0f64, "f64×100 确有残渣");
        assert_ne!(0.1f64 + 0.2f64, 0.3f64, "f64 加法确有残渣");
        // half-up 的边界值在 f64 里不精确（1.0000005×1e6 = 1000000.5000000001）
        assert_ne!(
            1.0000005f64 * 1_000_000.0,
            1_000_000.5f64,
            "f64 下的 half-up 边界值不精确"
        );
        // 整数路径给得出
        assert_eq!(capture("1.1").rate_minor, 1_100_000);
        assert_eq!(capture("1.035").rate_minor, 1_035_000);
        assert_eq!(capture("1.0000005").rate_minor, 1_000_001);
    }
}
