# R9 推迟设计说明：贸易域 ID newtype（2026-10-19）

status: plan
date: 2026-10-19
owner: 贸易/采购域（P2 续批窗口落稿）
supersedes: （无）；承接 `handoff-2026-10-18-trade-procurement-p2.md` §10.4 未执行项「R9（ID newtype）」

> 结论先行：**本批（P2 续批）推迟**。推迟不是因为难，是因为「大爆炸签名级重构 × 共享工作树」的组合会产生全仓中间态（任何他窗构建都会被半成品卡红）。下面是可直接开工的完整设计 + 改判条件。

## 问题（本域已实证的缺陷类，非假想）

- **已发生的真实缺陷**（P3-3 批，见 `handoff-2026-10-18-trade-procurement-p2.md` §3「⭐ 本批 E2E 首跑抓出的真实缺陷」）：`associate-shipment`/`associate-payment` 两 handler **参数反序**——store 签名是 `(shipment_id, po_id)`（`nt_trade_store.rs` 的 `associate_shipment_with_purchase_order` / `associate_payment_with_purchase_order`），handler 实传 `(&id=PO, &shipment_id)`。两参数**同为 `&str`** ⇒ 编译器静默通过；运行时恒 400；store 单测用正确序故全绿、dual_e2e 未覆盖 ⇒ **没有任何一层拦住**。
- **newtype 对这行代码的直接效果：编译不过（E0308）。** 这是 R9 的全部价值主张——把一整类「同型 ID 互换」缺陷从运行期提到编译期。

## 目标

- **主目标**：`associate_*` 类「同型 ID 互换」在 newtype 落地后**编译不过**（E0308）——以变异验证为准（见「证据」）。
- **本批可交付**：P0 定义层已入库（零风险）；P1–P4 待「改判条件」满足后以**单一原子提交**推进（见「施工顺序」）。

## 影响面（2026-10-19 主树实测；禁编数字，命令随行）

| 面 | 实测 | 命令要点 |
|---|---|---|
| store 方法 id 参数（`&str`） | **45 处**（`nt_trade_store.rs`） | `grep -nE '[a-z_]*id\s*:\s*&str'` |
| 贸易域 id 字段（`String`/`Option<String>`） | **156 处 / 27 文件**（`nt_act_trade/` 全目录，含 crm/pipeline/knowledge/full_cycle 等非购买链子系统） | `grep -nE 'pub ([a-z_]*id)\s*:\s*(Option<)?String'` |
| 其中购买链 5 文件（PO/PR/询价/物流/财务） | **46 处**（13+8+4+5+16） | 同上按文件 |
| api.rs 裸 String Path/Query 参数 | **57 处** | `grep -nE 'Path\([a-z_]+\): Path<String>'` |

## 约束

- **契约不变性**（把该重构排入的前提）：`#[serde(transparent)]` ⇒ HTTP JSON 表示不变（前端零改动）；SQLite 存量数据不变（**无 schema 迁移**）；**R11 刚建的 6 个 converter 往返测试是现成安全网**——newtype 落地后那 6 测必须仍全绿；若红 ⇒ 表示变了（不该发生），立即拦下。
- **原子性**：P1–P4 必须在**同一个提交**内完成（任何中间态 = 全仓 E0308 风暴，共享工作树下会卡红所有他窗构建）。
- **窗口约束**：需要一段「近净工作树 + 无他窗全量构建」的冻结期——多窗并行、他窗重构建常态；否则触「同文件两窗并行」红线。
- **仓库硬规则**：零 `unsafe`；错误走类型系统与 `?` 传播，不新增运行期断言路径。

## 未决问题

- 冻结窗口的可得性：「近净工作树 + 他窗停全量构建」的条件何时同时成立（由多窗协同节奏决定，非本域可控）。
- 非购买链子系统（crm/pipeline/knowledge/full_cycle… 余 110 字段 / 22 文件）的推进顺序未排定。
- `api.rs` 边界转换 helper 的集中形态（建议集中 1–2 个 helper，具体签名未拍板）。

## 设计（宏 + transparent + 分阶段）

### 生成宏（新文件 `nt_act_trade/nt_trade_ids.rs`）

```rust
macro_rules! trade_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)] // ← 关键：JSON/DB 字节表示零变化
        pub struct $name(String);
        impl $name {
            pub fn new(s: impl Into<String>) -> Self { Self(s.into()) }
            pub fn as_str(&self) -> &str { &self.0 }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}
trade_id!(/// 采购订单 ID。 PurchaseOrderId);
trade_id!(/// 采购申请单 ID。 PurchaseRequestId);
trade_id!(/// 询价单 ID。 InquiryId);
trade_id!(/// 供应商报价 ID。 QuoteId);
trade_id!(/// 货运记录 ID。 ShipmentId);
trade_id!(/// 收款证明 ID。 PaymentId);
trade_id!(/// 合同 ID。 ContractId);
trade_id!(/// 供应商 ID。 SupplierId);
```

> **勘误（2026-10-19，P0 实施实证）**：上面调用形态为示意——`trade_id!(/// 文档 Name);` **单行不合法**（`///` 是行注释，会吞掉同行 `Name);` ⇒ rustfmt 报 unclosed delimiter）。实现须用多行形态（`///` 独占一行，`Name` 与 `);` 各在后续行）；实际落位见 `nt_trade_ids.rs`（P0 已入库）。

**契约不变性**（把该重构排入的前提）：`#[serde(transparent)]` ⇒

- HTTP JSON 表示不变（前端零改动）；
- SQLite 存量数据不变（**无 schema 迁移**）；
- **R11 刚建的 6 个 converter 往返测试是现成安全网**：newtype 落地后那 6 测必须仍全绿；若红 ⇒ 表示变了（不该发生），立即拦下。

（分阶段表见「施工顺序」；验收见「证据」。）

## 改动文件

- **P0（已入库）**：新增 `nt_act_trade/nt_trade_ids.rs` + `mod.rs` 1 行——零存量改动。
- **P1**：购买链 5 文件字段类型替换（46 字段）+ 构造点 `::new()`。
- **P2**：`nt_trade_store.rs`（45 参数中购买链部分；内部 SQL 参数 `.as_str()`）。
- **P3**：`api.rs`（handler 边界转换 `Path(id)` → `XxxId::new(id)`；建议集中 1–2 个 helper）。
- **P4**：测试面 3 载体（trade 179 + e2e×2 + 夹具字面量；机械小改）。
- **P5+**：非购买链子系统 22 文件（余 110 字段，逐域独立推进）。

## 施工顺序（每阶段独立可提交、可回滚）

| 阶段 | 内容 | 触碰面 | 风险 |
|---|---|---|---|
| P0 | 新文件 `nt_trade_ids.rs`（宏 + 8 实例 + 单测：transparent 往返 + Display） | 1 新文件 + `mod.rs` 1 行 | 零（无存量改动） |
| P1 | 购买链 5 文件字段类型替换（46 字段）+ 构造点 `::new()` | 5 文件 + 构造点 | 中（随 R11 往返测试网） |
| P2 | store 签名 `&str` → newtype（45 参数中购买链部分）+ 内部 SQL 参数 `.as_str()` | `nt_trade_store.rs` | 中 |
| P3 | api.rs handler 边界转换（`Path(id)` → `XxxId::new(id)`；建议集中 1–2 个 helper） | api.rs | 中 |
| P4 | 测试面：trade 179 + e2e×2 + 夹具字面量 | 3 载体 | 低（机械） |
| P5+ | 非购买链子系统（crm/pipeline/knowledge/full_cycle… 余 110 字段） | 22 文件 | 逐域独立推进 |

**原子性要求**：P1–P4 必须在**同一个提交**内完成（任何中间态 = 全仓 E0308 风暴，共享工作树下会卡红所有他窗构建）。

## 风险

1. 全域 156 字段 / 27 文件 + 45 + 57 参数位点 ⇒ 大爆炸式改动面；本批同窗已背 R10/R11 验证队列；
2. **共享工作树**（多窗并行、他窗重构建常态）：中间态会卡红他窗构建，且可能叠加同文件 WIP ⇒ 触「同文件两窗并行」红线；
3. 需要一段「近净工作树 + 无他窗全量构建」窗口才能原子完成 P1–P4。

（各阶段风险列见「施工顺序」表。）

## 证据（P1–P4 完成后）

- `cargo test -p neotrix --lib -- nt_trade` **179→179**（数量不变，全绿）；
- `nt_trade_audit_e2e` + `nt_trade_dual_e2e` 全绿（HTTP 契约不变的行为证明）；
- `cargo check --all-targets -p neotrix` RC=0；
- **变异验证（必做）**：把 `associate_shipment_with_purchase_order` 两参数故意互换——旧代码编译必过、newtype 后应 **E0308** ⇒ 证明该重构确实拦住了动机缺陷类（「新门先证明会失败」同纪律应用于重构）。

## 改判条件（满足即可开工）

1. `git status --porcelain neotrix-core/` 近净（仅本窗文件或全净）；
2. 冻结期 ≥1 个构建周期（无他窗跑 `--all-targets`/`--tests` 全量）；
3. 本窗独占一个原子提交窗口（`--only` 含 P1–P4 全部触达文件，背靠背 add→commit）；
4. **P0（newtype 定义文件）无任何依赖**，任何窗口任何时候可先行——建议下一窗开工即落 P0（零风险），P1+ 等冻结条件。

## 备选（已评估）

- **仅签名级**（只改 store 参数、字段留 `String`）：转换噪音集中在 store 边界，改动面小，但 handler→store 调用点仍须手工 `::new()`；拦住 associate 类缺陷的效果相同，缺点是无字段级类型安全（DTO 内 `supplier_id`/`winning_supplier_id` 仍可互换）。**可作降级方案**，不推荐——「半途类型化」会在下一层重现同类项。
- **强类型枚举（UUID/ULID 化）**：超出 R9 范围（ID 生成本身是另一议题），明确排除。
