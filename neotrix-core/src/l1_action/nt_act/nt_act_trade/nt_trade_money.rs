//! 贸易域金额整数化（D1 纯逻辑面）——「以最小单位整数记账」的不可协商底座。
//!
//! # 为什么金额必须整数化（而不是继续用 f64 记账）
//!
//! 1. **累积误差**：二进制浮点无法精确表示 `0.1`；`0.1 + 0.2` 得
//!    `0.30000000000000004`。逐笔累加进现行 DDL 的 `REAL` 列
//!    （`trade_deals.expected_amount` / `trade_payments.amount` …）后，
//!    台账与分录对账**恒差一分**，且差额随笔数漂移——这是「钱对不上」的
//!    结构性根因，不是显示层问题，格式化只能遮住症状。
//! 2. **货币语义**：`0.1` 在 USD/EUR/CNY/GBP 是 1 角（exponent=2），
//!    在 JPY/KRW 是 1 日元（exponent=0）。`f64` 本身**不携带币种精度**，
//!    于是「同一个小数」在不同币种下含义不同；整数化后精度由 `exponent`
//!    显式承载，金额成为「(最小单位整数, 精度)」的**自描述值**。
//! 3. **可审计**：整数账本的对账差异只能是「人写错了」，不会是「浮点尾差」；
//!    `minor` 落库后逐位可比、可审计、可重放。
//!
//! # 为什么不能用 `f64 * 100` 做换算
//!
//! - `0.07_f64 * 100.0 == 7.000000000000001`（二进制近似 ⇒ 误差直接进账）。
//! - `0.29_f64 * 100.0 == 28.999999999999996`（**少**一分钱 ⇒ 账不平）。
//! - `1.005_f64` 本身已偏（实际约 `1.00499999999999989`），`* 100` 得
//!   `100.49999999999999`，`round()` 得 `100` 而非 half-up 期望的 `101`。
//! - `0.1_f64 + 0.2_f64 == 0.30000000000000004`（加法误差）。
//!
//! ⚠️ **勘误（2026-10-20 19:4x）**：本文件初版写的反证是 `0.1_f64 * 100.0 == 10.000000000000002`
//! —— **该等式不成立**（实测 `0.1*100 == 10.0` 恰好整点；同类反证见上）。
//! ⇒ 结论不变（f64 不可用于记账），但**证据换成实测为真的那几条**。
//! ⇒ 纪律：**文档里的数值反证也要实测**（子会话实测后回填，本窗同步订正）。
//!
//! 本文件**只走字符串逐位解析**（整数位 + 小数位手工进位），记账路径
//! **全程 `i64` 整数运算，零 f64 参与**。
//!
//! # 与「双写过渡」的关系（范围声明）
//!
//! 本文件**只提供纯逻辑**（类型 + 解析 + 舍入 + 展示 + 溢出保护）：
//! - **不改**现有 `REAL` 字段与其结构体定义；
//! - **不改** DDL、不加 migration；
//! - **不改** HTTP 契约（网关仍收 `f64`）。
//!
//! 「双写」（`amount_minor INTEGER` 与 `amount REAL` 并存、旧读旧、新算新）
//! 与 HTTP 契约切换，由**后续独立任务**处理；本文件是那条路的
//! **可独立交付面**（先有可测的纯逻辑，后有落库与契约）。
//!
//! # 命名说明
//!
//! 币种类型命名 [`MoneyCurrency`]（**不叫** `Currency`）：`nt_act_trade` 层
//! 已从 `unified_types` 再导出同名 `Currency`（展示向枚举，**不携带精度**），
//! 同名会造成再导出歧义（E0252）。两者语义不同，迁移由后续任务处理——
//! 本文件**不改** `unified_types`。
//!
//! # 错误风格
//!
//! 与同目录 `nt_trade_store.rs` 同律：失败返回 `Result<_, String>` 且原因
//! 写进错误串（可被调用方按关键字分流）；生产代码**不** `unwrap`/`expect`/
//! `panic!`（测试内可用 `expect`）。

#![forbid(unsafe_code)]

/// 未知币种的**默认**小数位（ISO 4217 未登记货币的通行假设 = 2）。
///
/// 这是**假设**不是事实。故未知币种另有两条显式判别路径：
/// [`MoneyCurrency::is_known`]（false）与 [`MoneyCurrency::try_exponent`]
/// （Err）⇒ 杜绝「静默按 USD 记账」。
pub const DEFAULT_UNKNOWN_EXPONENT: u8 = 2;

/// 贸易域币种（ISO 4217 子集 + **显式**未知分支）。
///
/// 与 `unified_types::Currency` **同名不同义**：后者是展示向枚举
/// （`Other(String)` 但**不携带精度**，且任意串都被吞成 `Other`）；
/// 本枚举额外承载 `exponent()`（币种精度）与未知币种的显式判别。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MoneyCurrency {
    /// 美元（2 位小数）。
    Usd,
    /// 欧元（2 位小数）。
    Eur,
    /// 人民币（2 位小数）。
    Cny,
    /// 日元（0 位小数）。
    Jpy,
    /// 韩元（0 位小数）。
    Krw,
    /// 英镑（2 位小数）。
    Gbp,
    /// 未知币种：保留原始代码（去空白后转大写），精度按
    /// [`DEFAULT_UNKNOWN_EXPONENT`] **假定**，但 [`MoneyCurrency::is_known`]
    /// 为假、`try_exponent()` 报错 ⇒ 调用方可显式拦截。
    Other(String),
}

impl MoneyCurrency {
    /// 由 ISO 4217 代码构造（大小写不敏感；两端空白会被去掉）。
    ///
    /// 未登记代码 ⇒ `Other(大写代码)`（**不静默当 USD**）。
    pub fn from_code(code: &str) -> Self {
        let normalized = code.trim().to_ascii_uppercase();
        match normalized.as_str() {
            "USD" => Self::Usd,
            "EUR" => Self::Eur,
            "CNY" => Self::Cny,
            "JPY" => Self::Jpy,
            "KRW" => Self::Krw,
            "GBP" => Self::Gbp,
            _ => Self::Other(normalized),
        }
    }

    /// ISO 4217 代码（未知币种返回其原始代码的大写形式）。
    pub fn code(&self) -> &str {
        match self {
            Self::Usd => "USD",
            Self::Eur => "EUR",
            Self::Cny => "CNY",
            Self::Jpy => "JPY",
            Self::Krw => "KRW",
            Self::Gbp => "GBP",
            Self::Other(code) => code.as_str(),
        }
    }

    /// 币种小数位（USD/EUR/CNY/GBP = 2；JPY/KRW = 0）。
    ///
    /// **未知币种按 [`DEFAULT_UNKNOWN_EXPONENT`]（2）处理** —— 这是通行
    /// 假设而非事实；「必须确认精度」的路径请改用
    /// [`MoneyCurrency::try_exponent`]。
    pub fn exponent(&self) -> u8 {
        match self {
            Self::Usd | Self::Eur | Self::Cny | Self::Gbp => 2,
            Self::Jpy | Self::Krw => 0,
            Self::Other(_) => DEFAULT_UNKNOWN_EXPONENT,
        }
    }

    /// 币种小数位（**未知币种 ⇒ Err**）：「未确认精度即拒收」的路径用它。
    pub fn try_exponent(&self) -> Result<u8, String> {
        match self {
            Self::Other(code) => Err(format!(
                "未知币种 {code:?}：小数位未确认（默认假定 {DEFAULT_UNKNOWN_EXPONENT} 位，拒绝记账）"
            )),
            _ => Ok(self.exponent()),
        }
    }

    /// 是否为已登记币种（`Other` ⇒ false）。
    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Other(_))
    }

    /// 本域已登记币种的 ISO 代码（静态表；供 UI 下拉/入参校验）。
    pub fn known_codes() -> &'static [&'static str] {
        &["USD", "EUR", "CNY", "JPY", "KRW", "GBP"]
    }
}

impl std::fmt::Display for MoneyCurrency {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

/// 贸易域金额（最小单位整数 + 该金额的小数位）。
///
/// `minor` 是**最小单位整数**（USD/EUR/CNY/GBP = 分，JPY/KRW = 元）；
/// `exponent` 是该金额的**小数位数**（0 表示无小数）。
///
/// 本类型**不含币种字段**：币种精度由 `exponent` 承载，币种身份由调用方
/// （[`MoneyCurrency`]）持有 ⇒ 杜绝「同一串数字跨币种复用」的张冠李戴。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Money {
    /// 最小单位整数（分 / 元 / …）。
    pub minor: i64,
    /// 该金额的小数位数（USD = 2，JPY/KRW = 0）。
    pub exponent: u8,
}

impl Money {
    /// 由最小单位整数构造（**不做任何换算/舍入**）。
    pub fn from_minor(minor: i64, exponent: u8) -> Self {
        Self { minor, exponent }
    }

    /// 零金额（给定精度）。
    pub fn zero(exponent: u8) -> Self {
        Self { minor: 0, exponent }
    }

    /// 解析十进制字符串 ⇒ 最小单位整数（**字符串逐位，全程 `i64`，零 f64**）。
    ///
    /// 规则：
    /// - 可选前导 `-`（**不接受 `+`**）；
    /// - **须有整数位**（`.5` 拒绝）；小数点后**须至少一位数字**（`1.` 拒绝）；
    /// - 只接受 ASCII 数字与**至多一个小数点**（指数形式 `1e3` 拒绝、空白拒绝、
    ///   千分位 `1,000` 拒绝）；
    /// - 舍入 = **half-up（绝对值口径，`.5` 远离零进位）**：`1.005` ⇒ `101`，
    ///   `-1.005` ⇒ `-101`；
    /// - 超出 `i64` 可表示范围 ⇒ Err（口径：`|minor| <= i64::MAX`，故
    ///   `i64::MIN` 不可达——负值下界刻意与正值对称，避免「±边界不等价」）。
    pub fn parse_major(raw: &str, exponent: u8) -> Result<Self, String> {
        if raw.is_empty() {
            return Err("金额为空串".to_string());
        }
        let bytes = raw.as_bytes();
        let mut idx = 0usize;
        let negative = match bytes[0] {
            b'-' => {
                idx = 1;
                true
            }
            b'+' => return Err("金额不接受显式正号 '+'（只允许可选前导 '-'）".to_string()),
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
                    return Err("金额缺少整数位（小数点前无数字）".to_string());
                }
                return Err(illegal_char_message(bytes[idx], idx));
            }
            return Err("金额缺少整数位".to_string());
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
                return Err("金额小数点后缺少数字".to_string());
            }
        }

        // 尾随垃圾（含第二个小数点、指数形式、空白、非 ASCII 字符）
        if idx < bytes.len() {
            return Err(illegal_char_message(bytes[idx], idx));
        }

        let exp = exponent as usize;
        let frac_bytes = frac_part.as_bytes();

        // minor = 整数位 * 10^exp + 小数位前 exp 位（不足补零）
        let mut int_value: u64 = 0;
        for byte in int_part.as_bytes() {
            let digit = u64::from(byte - b'0');
            int_value = int_value
                .checked_mul(10)
                .and_then(|value| value.checked_add(digit))
                .ok_or_else(|| overflow_message(raw))?;
        }
        let mut scaled_int = int_value;
        for _ in 0..exp {
            scaled_int = scaled_int
                .checked_mul(10)
                .ok_or_else(|| overflow_message(raw))?;
        }
        let mut frac_scaled: u64 = 0;
        for i in 0..exp {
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
        let mut minor_abs = scaled_int
            .checked_add(frac_scaled)
            .ok_or_else(|| overflow_message(raw))?;

        // half-up：被丢弃的小数位首位 ≥ 5 ⇒ 进位（绝对值口径 ⇒ 负数对称）
        if frac_bytes.len() > exp && frac_bytes[exp] >= b'5' {
            minor_abs = minor_abs
                .checked_add(1)
                .ok_or_else(|| overflow_message(raw))?;
        }

        if minor_abs > i64::MAX as u64 {
            return Err(overflow_message(raw));
        }
        let minor = if negative {
            -(minor_abs as i64)
        } else {
            minor_abs as i64
        };
        Ok(Self { minor, exponent })
    }

    /// 按币种解析（**未知币种按默认 2 位假定**）。
    ///
    /// 宽松口：调用方若不检查 [`MoneyCurrency::is_known`]，未知币种会被按
    /// 2 位记账 —— 故要求「显式可区分」的路径请改用
    /// [`Money::parse_for_known_currency`]。
    pub fn parse_for_currency(raw: &str, currency: &MoneyCurrency) -> Result<Self, String> {
        Self::parse_major(raw, currency.exponent())
    }

    /// 按币种解析（**未知币种 ⇒ Err**，不猜精度）。
    pub fn parse_for_known_currency(raw: &str, currency: &MoneyCurrency) -> Result<Self, String> {
        let exponent = currency.try_exponent()?;
        Self::parse_major(raw, exponent)
    }

    /// 相加（精度不一致 ⇒ Err；`i64` 溢出 ⇒ Err）。
    pub fn checked_add(&self, other: &Money) -> Result<Self, String> {
        if self.exponent != other.exponent {
            return Err(format!(
                "金额精度不一致，无法相加: exponent {} vs {}",
                self.exponent, other.exponent
            ));
        }
        let minor = self
            .minor
            .checked_add(other.minor)
            .ok_or_else(|| "金额相加溢出 i64".to_string())?;
        Ok(Self {
            minor,
            exponent: self.exponent,
        })
    }

    /// 相减（精度不一致 ⇒ Err；`i64` 溢出 ⇒ Err）。
    pub fn checked_sub(&self, other: &Money) -> Result<Self, String> {
        if self.exponent != other.exponent {
            return Err(format!(
                "金额精度不一致，无法相减: exponent {} vs {}",
                self.exponent, other.exponent
            ));
        }
        let minor = self
            .minor
            .checked_sub(other.minor)
            .ok_or_else(|| "金额相减溢出 i64".to_string())?;
        Ok(Self {
            minor,
            exponent: self.exponent,
        })
    }

    /// 还原为十进制字符串（按 `exponent` 补位；负号在前；`-0` 归一为 `0`）。
    ///
    /// 例：`Money { minor: 123456, exponent: 2 }` ⇒ `"1234.56"`；
    /// `Money { minor: 5, exponent: 2 }` ⇒ `"0.05"`；
    /// `Money { minor: -5, exponent: 2 }` ⇒ `"-0.05"`；
    /// `Money { minor: 1234, exponent: 0 }` ⇒ `"1234"`。
    pub fn to_major_string(&self) -> String {
        let exp = self.exponent as usize;
        let negative = self.minor < 0;
        let digits = self.minor.unsigned_abs().to_string();
        let mut out = String::with_capacity(digits.len() + exp + 3);
        if negative {
            out.push('-');
        }
        if exp == 0 {
            out.push_str(&digits);
            return out;
        }
        if digits.len() <= exp {
            out.push_str("0.");
            for _ in 0..(exp - digits.len()) {
                out.push('0');
            }
            out.push_str(&digits);
        } else {
            let split = digits.len() - exp;
            out.push_str(&digits[..split]);
            out.push('.');
            out.push_str(&digits[split..]);
        }
        out
    }

    /// 还原为 `f64`（**仅供过渡期展示；不可用于记账/累加/比较**）。
    ///
    /// 浮点无法精确表示小数 ⇒ 本函数是「给人看」的出口，不是记账口；
    /// 记账路径一律用 `minor`（整数）。
    pub fn to_major_f64(&self) -> f64 {
        let divisor = 10f64.powi(i32::from(self.exponent));
        self.minor as f64 / divisor
    }
}

impl std::fmt::Display for Money {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_major_string())
    }
}

/// 金额超界错误（统一措辞，便于调用方按关键字分流）。
fn overflow_message(raw: &str) -> String {
    format!("金额超出 i64 可表示范围: {raw}")
}

/// 非法字符错误（按字符类别给出可分流的原因）。
fn illegal_char_message(byte: u8, pos: usize) -> String {
    match byte {
        b'e' | b'E' => format!(
            "金额不接受指数形式（位置 {pos} 的 'e'）：只支持纯十进制字符串"
        ),
        b'.' => format!("金额小数点位置非法（位置 {pos}）：至多一个小数点且须在整数位之后"),
        b' ' | b'\t' | b'\r' | b'\n' => format!("金额不含空白（位置 {pos}）"),
        _ => {
            if byte.is_ascii_graphic() {
                format!("金额含非法字符 '{}'（位置 {pos}）", byte as char)
            } else {
                format!("金额含非法字节 0x{byte:02X}（位置 {pos}）")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// USD 金额（2 位小数）解析。
    fn usd(raw: &str) -> Money {
        Money::parse_major(raw, MoneyCurrency::Usd.exponent()).expect("USD 金额应可解析")
    }

    /// JPY 金额（0 位小数）解析。
    fn jpy(raw: &str) -> Money {
        Money::parse_major(raw, MoneyCurrency::Jpy.exponent()).expect("JPY 金额应可解析")
    }

    #[test]
    fn 十进制相加_整数路径精确_无浮点残渣() {
        let a = usd("0.1");
        let b = usd("0.2");
        assert_eq!(a.minor, 10);
        assert_eq!(b.minor, 20);
        let sum = a.checked_add(&b).expect("0.1 + 0.2");
        assert_eq!(sum.minor, 30, "整数路径须得 30 分（精确）");
        assert_eq!(sum.to_major_string(), "0.30");
        // 反证（记录浮点残渣的存在，不作为记账路径）：
        assert_ne!(0.1f64 + 0.2f64, 0.3f64, "f64 路径确实不等 ⇒ 整数化不是洁癖");
    }

    #[test]
    fn half_up_正数_1_005_进位到_101() {
        assert_eq!(usd("1.005").minor, 101, "100.5 ⇒ half-up ⇒ 101");
        assert_eq!(usd("1.004").minor, 100);
        assert_eq!(usd("1.006").minor, 101);
        assert_eq!(usd("1.0051").minor, 101);
        assert_eq!(usd("1.0049").minor, 100);
        assert_eq!(usd("0.005").minor, 1, "0.5 分 ⇒ 进位到 1 分");
    }

    #[test]
    fn half_up_负数_绝对值舍入后取负() {
        assert_eq!(usd("-1.005").minor, -101, "-100.5 ⇒ half-up（远离零）⇒ -101");
        assert_eq!(usd("-1.004").minor, -100);
        assert_eq!(usd("-0.05").minor, -5);
        assert_eq!(usd("-0.005").minor, -1);
    }

    #[test]
    fn 整数位_按精度补位() {
        assert_eq!(usd("1").minor, 100, "USD exponent=2 ⇒ 1 ⇒ 100 分");
        assert_eq!(usd("1").to_major_string(), "1.00");
        assert_eq!(usd("0").minor, 0);
    }

    #[test]
    fn 币种精度_JPY_0位_USD_2位() {
        let jpy_money = Money::parse_for_currency("1234", &MoneyCurrency::Jpy).expect("JPY");
        assert_eq!(jpy_money.minor, 1234, "JPY exponent=0 ⇒ 1234 ⇒ 1234");
        assert_eq!(jpy_money.to_major_string(), "1234");
        let usd_money = Money::parse_for_currency("1234", &MoneyCurrency::Usd).expect("USD");
        assert_eq!(usd_money.minor, 123400, "USD exponent=2 ⇒ 1234 ⇒ 123400");
        assert_eq!(usd_money.to_major_string(), "1234.00");
    }

    #[test]
    fn 非法输入_逐条_Err_且原因可辨() {
        for bad in [
            "", "abc", "1.2.3", "1e3", "+1", "1.", ".5", " 1", "1 ", "1,000", "-", "1.2.3.4",
            "1E3", "0x10", "--1", "1-",
        ] {
            assert!(
                Money::parse_major(bad, 2).is_err(),
                "非法输入须拒收: {bad:?}"
            );
        }
        assert!(Money::parse_major("", 2).unwrap_err().contains("空串"));
        assert!(Money::parse_major("abc", 2).unwrap_err().contains("非法字符"));
        assert!(Money::parse_major("1.2.3", 2).unwrap_err().contains("小数点"));
        assert!(Money::parse_major("1e3", 2).unwrap_err().contains("指数"));
        assert!(Money::parse_major("+1", 2).unwrap_err().contains("正号"));
        assert!(Money::parse_major(".5", 2).unwrap_err().contains("整数位"));
        assert!(Money::parse_major("1.", 2).unwrap_err().contains("小数点后"));
    }

    #[test]
    fn 超_i64_溢出_Err() {
        assert!(Money::parse_major("9223372036854775808", 2).is_err());
        assert!(Money::parse_major("-9223372036854775809", 2).is_err());
        assert!(Money::parse_major("99999999999999999999999", 2).is_err());
        assert!(Money::parse_major("92233720368547758.08", 2).is_err());
        // 边界内：i64::MAX 恰好可表示
        let max = Money::parse_major("9223372036854775807", 0).expect("i64::MAX 应可解析");
        assert_eq!(max.minor, i64::MAX);
    }

    #[test]
    fn checked_add_溢出_Err_边界内精确() {
        let max = Money::from_minor(i64::MAX, 2);
        assert!(
            max.checked_add(&Money::from_minor(1, 2)).is_err(),
            "i64::MAX + 1 须 Err"
        );
        let min = Money::from_minor(i64::MIN, 2);
        assert!(
            min.checked_add(&Money::from_minor(-1, 2)).is_err(),
            "i64::MIN + (-1) 须 Err"
        );
        // 边界内不得误报：MAX + MIN = -1
        let crossed = max.checked_add(&min).expect("MAX+MIN 不溢出");
        assert_eq!(crossed.minor, -1);
        let normal = usd("0.1").checked_add(&usd("0.2")).expect("0.1+0.2");
        assert_eq!(normal.minor, 30);
    }

    #[test]
    fn checked_sub_溢出_Err() {
        let min = Money::from_minor(i64::MIN, 2);
        assert!(
            min.checked_sub(&Money::from_minor(1, 2)).is_err(),
            "i64::MIN - 1 须 Err"
        );
        let normal = usd("1234.56").checked_sub(&usd("0.06")).expect("1234.56-0.06");
        assert_eq!(normal.minor, 123450);
    }

    #[test]
    fn 精度不一致_加减_Err() {
        let usd_money = Money::from_minor(100, 2);
        let jpy_money = Money::from_minor(100, 0);
        assert!(usd_money.checked_add(&jpy_money).is_err());
        assert!(usd_money.checked_sub(&jpy_money).is_err());
    }

    #[test]
    fn to_major_string_往返() {
        assert_eq!(
            Money {
                minor: 123456,
                exponent: 2
            }
            .to_major_string(),
            "1234.56"
        );
        assert_eq!(
            Money {
                minor: -123456,
                exponent: 2
            }
            .to_major_string(),
            "-1234.56"
        );
        assert_eq!(
            Money {
                minor: 5,
                exponent: 2
            }
            .to_major_string(),
            "0.05"
        );
        assert_eq!(
            Money {
                minor: -5,
                exponent: 2
            }
            .to_major_string(),
            "-0.05"
        );
        assert_eq!(
            Money {
                minor: 0,
                exponent: 2
            }
            .to_major_string(),
            "0.00"
        );
        assert_eq!(
            Money {
                minor: 1234,
                exponent: 0
            }
            .to_major_string(),
            "1234"
        );
        assert_eq!(
            Money {
                minor: -1234,
                exponent: 0
            }
            .to_major_string(),
            "-1234"
        );
        assert_eq!(Money::from_minor(123456, 2).to_string(), "1234.56");
    }

    #[test]
    fn 解析再还原_往返稳定() {
        for raw in ["1234.56", "0.05", "-0.05", "1", "0", "0.30"] {
            let money = usd(raw);
            let again = Money::parse_major(&money.to_major_string(), 2).expect("还原串应可解析");
            assert_eq!(again, money, "往返须稳定: {raw}");
        }
    }

    #[test]
    fn 未知币种_显式可区分_不静默按_USD() {
        let unknown = MoneyCurrency::from_code("xyz");
        assert!(!unknown.is_known(), "未知币种须显式可辨");
        assert_eq!(
            unknown.exponent(),
            DEFAULT_UNKNOWN_EXPONENT,
            "宽松口按默认 2 位假定"
        );
        assert!(
            unknown.try_exponent().is_err(),
            "严格口须报「未知币种」"
        );
        // 宽松口：按默认位解析，但调用方自己能判别
        let loose = Money::parse_for_currency("1.00", &unknown).expect("宽松口按默认位解析");
        assert_eq!(loose.minor, 100);
        // 严格口：未知币种直接拒收
        assert!(
            Money::parse_for_known_currency("1.00", &unknown).is_err(),
            "严格口须拒收未知币种"
        );
        assert!(Money::parse_for_known_currency("1.00", &MoneyCurrency::Cny).is_ok());
    }

    #[test]
    fn 币种代码_大小写不敏感_与登记表一致() {
        assert_eq!(MoneyCurrency::from_code("USD"), MoneyCurrency::Usd);
        assert_eq!(MoneyCurrency::from_code(" jpy "), MoneyCurrency::Jpy);
        assert_eq!(MoneyCurrency::from_code("eur").exponent(), 2);
        assert_eq!(MoneyCurrency::from_code("CNY").exponent(), 2);
        assert_eq!(MoneyCurrency::from_code("GBP").exponent(), 2);
        assert_eq!(MoneyCurrency::from_code("KRW").exponent(), 0);
        assert_eq!(MoneyCurrency::from_code("JPY").exponent(), 0);
        assert_eq!(MoneyCurrency::from_code("XYZ").code(), "XYZ");
        assert_eq!(MoneyCurrency::Usd.code(), "USD");
        assert_eq!(MoneyCurrency::Usd.to_string(), "USD");
        assert_eq!(MoneyCurrency::known_codes().len(), 6);
        for code in MoneyCurrency::known_codes() {
            let currency = MoneyCurrency::from_code(code);
            assert!(currency.is_known(), "登记表内的代码须为已知: {code}");
            assert!(currency.try_exponent().is_ok());
        }
    }

    #[test]
    fn JPY_零位小数_half_up_舍入() {
        assert_eq!(jpy("1.5").minor, 2, "JPY 1.5 ⇒ half-up ⇒ 2");
        assert_eq!(jpy("1.4").minor, 1);
        assert_eq!(jpy("1.6").minor, 2);
        assert_eq!(jpy("-1.5").minor, -2);
        assert_eq!(jpy("1234").minor, 1234);
    }

    #[test]
    fn to_major_f64_仅展示_与字符串对照() {
        let money = usd("1234.56");
        assert!(
            (money.to_major_f64() - 1234.56).abs() < 1e-9,
            "展示值须与字符串一致"
        );
        assert_eq!(Money::from_minor(0, 2).to_major_f64(), 0.0);
        // 反证：f64 路径给不出 half-up 期望值（这正是不能用 f64×100 的原因）
        let naive = "1.005".parse::<f64>().expect("f64 解析") * 100.0;
        assert_eq!(
            naive.round(),
            100.0,
            "f64×100 ⇒ 100（≠ half-up 的 101）"
        );
    }
}
