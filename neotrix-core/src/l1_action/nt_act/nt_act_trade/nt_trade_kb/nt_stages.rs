//! 外贸流程阶段 — 12 节点 (标准数据格式的骨架)
//!
//! 取自本仓既有的 12 节点订单状态机 (`README` 流程图 + `nt_act_trade` 的
//! `OrderStatus`/`QuoteStatus`/`InquiryStatus` 三段), **不自造词表**。
//!
//! 作用: 把「整个外贸流程」显式化, 让每条知识、每个资产都能回答
//! 「我在第几步, 该看哪份资料」。没有 stage 的资产 = Agent 找不到它。

#![forbid(unsafe_code)]

use rusqlite::{params, Connection};

use super::nt_error::TradeKbResult;

/// 阶段定义 (code, 中文名, 英文名, 说明)。数组顺序即流程序, 不可重排。
pub const STAGES: &[(&str, &str, &str, &str)] = &[
    (
        "inquiry",
        "询盘接收",
        "Inquiry",
        "多渠道收单: 邮件/WhatsApp/阿里巴巴/展会/官网询价单",
    ),
    (
        "quoting",
        "报价",
        "Quotation",
        "规格标准化 → 精确取价 → 加价装配 → FOB/CIF 报价单",
    ),
    (
        "pi",
        "形式发票",
        "Proforma Invoice",
        "PI: 成交条件固化, 汇率与有效期锁定",
    ),
    (
        "contract",
        "合同签署",
        "Contract",
        "外销合同: 数量/金额/Incoterms 2020/质量异议期/仲裁条款",
    ),
    (
        "production",
        "生产",
        "Production",
        "排产/工艺/质检; 需注意供方档次与替代料授权",
    ),
    (
        "procurement",
        "采购",
        "Procurement",
        "向供应商下单 (价格库供应商来源), 比价与采购审批",
    ),
    (
        "warehousing",
        "仓储",
        "Warehousing",
        "包装 (包装箱规格/包装数量) 与出入库、报损",
    ),
    (
        "customs",
        "报关申报",
        "Customs Declaration",
        "报关单/商检/产地证; HS 归类 (阀门 8481 / 水表 9028)",
    ),
    (
        "arrival",
        "到岸",
        "Arrival",
        "到岸成本 (运费/保险/目的港费用); 客户清关与索赔",
    ),
    (
        "settlement",
        "外汇结算",
        "FX Settlement",
        "信用证/电汇; 收汇与远期结汇",
    ),
    (
        "rebate",
        "出口退税",
        "Export Rebate",
        "退税单证齐备性 (报关单/发票/收汇凭证)",
    ),
    (
        "collection",
        "回款与复购",
        "Collection",
        "尾款回收; 客户满意度与复购/转介绍",
    ),
];

/// 写入阶段表 (幂等)。
pub fn seed(conn: &Connection) -> TradeKbResult<()> {
    for (i, (code, zh, en, desc)) in STAGES.iter().enumerate() {
        conn.execute(
            "INSERT INTO trade_stage(code,seq,name_zh,name_en,description) VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(code) DO UPDATE SET seq=excluded.seq, name_zh=excluded.name_zh,
                name_en=excluded.name_en, description=excluded.description",
            params![code, (i + 1) as i64, zh, en, desc],
        )?;
    }
    Ok(())
}

/// 按路径/文件名推断流程阶段。
///
/// **这是启发式, 不是判定**: 归错阶段的后果是 Agent 在错误的步骤给出资料,
/// 所以只在关键词命中时返回, 命中不了就返回 None (留给人工/上游指定),
/// 绝不用"默认阶段"兜底 —— 兜底会让 `trade_stage` 看起来总是有值,
/// 从而掩盖分类失败 (R-SCAN-1b: 看着像有值 ≠ 真有值)。
pub fn infer_stage(rel_path: &str) -> Option<&'static str> {
    let p = rel_path;
    // 价格 / 报价 / 成本 ⇒ 报价阶段
    if has(p, &["价格表", "报价", "价格分工", "询价表", "定价"]) {
        return Some("quoting");
    }
    // 单证/合规 ⇒ customs。**关键词必须具体**: 早期版本用裸 "证" 匹配,
    // 结果 "公司资质证书/CE认证" 全部误判成 customs (实测), 而报价阶段
    // 恰恰要出示这些证书 —— 归错阶段 = agent 在错误的步骤给资料。
    if has(p, &["报关", "商检", "产地证", "原产地", "提单", "清关", "合同"]) {
        return Some("customs");
    }
    // 订单 / 出运 / 船期 / 交付 ⇒ 生产与仓储
    if has(p, &["订单", "船期", "出运", "发货", "交付", "单证"]) {
        return Some("production");
    }
    // 客户 / 询盘 / 线索 / 海关数据 / 广交会采购商 ⇒ 询盘获取
    if has(p, &["客户", "询盘", "询价", "线索", "海关数据", "采购商", "成交案例", "公海"]) {
        return Some("inquiry");
    }
    // 资质证书 ⇒ 报价阶段需要出示 (合规前置)
    if has(p, &["资质", "认证", "证书"]) {
        return Some("quoting");
    }
    // 样品 / 公司样本 ⇒ 报价阶段附件
    if has(p, &["样本", "图册", "宣传册", "展会资料", "展位"]) {
        return Some("quoting");
    }
    None
}

fn has(s: &str, keys: &[&str]) -> bool {
    keys.iter().any(|k| s.contains(k))
}

#[cfg(test)]
mod tests {
    use super::{infer_stage, seed, STAGES};

    #[test]
    fn stages_are_12_and_unique() {
        assert_eq!(STAGES.len(), 12, "12 节点流程");
        let mut codes: Vec<&str> = STAGES.iter().map(|(c, ..)| *c).collect();
        codes.sort_unstable();
        let before = codes.len();
        codes.dedup();
        assert_eq!(before, codes.len(), "stage code 必须唯一");
    }

    #[test]
    fn seed_is_idempotent() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(super::super::nt_schema::SCHEMA_DDL).unwrap();
        seed(&conn).unwrap();
        seed(&conn).unwrap();
        let n: i64 = conn
            .query_row("SELECT count(*) FROM trade_stage", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 12);
    }

    #[test]
    fn infer_stage_maps_key_paths() {
        assert_eq!(
            infer_stage("销售资料/价格表/2026年最新价格表/11、爱阀_报价模板-修改版.xlsx"),
            Some("quoting")
        );
        assert_eq!(
            infer_stage("销售资料/公司资质证书/CE认证/xxx.pdf"),
            Some("quoting")
        );
        assert_eq!(
            infer_stage("资源共享/海关数据/批次1.xlsx"),
            Some("inquiry")
        );
        assert_eq!(infer_stage("订单管理/2026年/周一涵/"), Some("production"));
    }

    /// 无命中必须返回 None。给默认阶段会掩盖分类失败, 让 `trade_stage`
    /// 看起来总有值 —— 那比空值危险得多。
    #[test]
    fn infer_stage_returns_none_when_no_signal() {
        assert_eq!(infer_stage("学习资料/尚老师培训课件/a.pdf"), None);
        assert_eq!(infer_stage("#recycle/x.bin"), None);
        assert_eq!(infer_stage(""), None);
    }
}