# REDUNDANCY-AUDIT-2026-10-16 — 插件冗余与缺陷审计（首版）

> 结论先行：**5 个疑似冗余簇逐读证伪（分层/分级/分对象，无可并）**；
> 真缺陷 2 件（门上下文缺口＋自家删除债）已修，12→10；余 10 条他窗债务附主。
> 裸名相似 ≠ 冗余（同名≠同一符号在门侧的复现）。

## §0 冗余簇裁决（逐文件读头注＋调用链，非名义判断）

| 簇 | 成员 | 裁决 | 依据 |
|---|---|---|---|
| doc/claim/drift 5 件 | claims-numbers / doc-claims / doc-drift / drift-count / table-oracle | 不并：tracer／被证伪断言／模块文档＋死链／债务计数／删件守卫；drift-count **读** doc-drift（层级非重叠） | 头注＋`read_counts` grep 口径 |
| license 2 件 | check-license / check-license-js | 不并：vendored 记录一致性 vs npm 依赖侧（Rust 侧另有 deny.toml 真门） | 头注 scopes |
| manifest 4 件 | capability-manifests / plugin-manifest(.sh+.py) / nt_manifest / weights | 不并：能力声明 vs 插件装载点 vs 权重；.sh 壳＋ops/.py 核是 PLUGIN-ARCH **刻意分层**（元门看不见 ops/） | `exec python3 …check_plugin_manifest.py` |
| surface 3 件 | api / build / truth | 不并：Tauri 命令／构建面／存在性三分面（NTS-D10/R-P248 各有口径） | 头注 |
| neobot-check 18 件 | *.mjs 行为门 | 不并（抽样）：按 UI 切面各守一行为；退役有 RETIRED 档记因（已退 2 件，判据＝主体消失） | e2e 驱动＋RETIRED-2026-10-09 |

## §1 缺陷（本轮）

- **D1 门上下文缺口（已修）**：分诊表自声明"无效串/非实体"仍被判死。
  修：skip 家族加 3 字面标记（窄判据，裸提及仍死）；ROOTDOCS 合成夹具
  双断言（修前 2 死／修后仅裸死）；变异（去标记）回红 2。
- **D2 自家删除债（已认领）**：`a6c4de512` 删文件致 6 处历史引用成死链
  ＋自家分诊表无效串 1 条。修：前者基线认领（历史文档不改，类别③主义），
  后者随 D1 门修自动跳过；12→10，备份＋diff＋重跑三重验。
- **D3 他窗 10 条（上报不碰）**：`docs/ARCHITECTURE.md` 等 9 条出自今日他窗
  absorption 文档（路径大小写/已删对象）；`docs/sessions/HANDOFF-TEMPLATE`
  系 AGENTS.md 无扩展名近 miss（`HANDOFF-TEMPLATE.md` 存在，canon 文件不动）。
  drift-count 仍红（10>0）是**正确的红**，等主人修。

## §2 迭代纪律（本轮新增）

1. **删文件协议补一条**：`git rm` 后必 `rg <文件名> docs/ docs/sessions/`，
   历史引用走基线认领、新引用才改字——本轮删除门漏了这一环，drift 门补上。
2. **基线手改三件套**：先备份＋diff 只多不多＋改后重跑门（本基线曾被批量
   脚本写坏 128 条，头注有载）。
3. **认领禁批量**：`--update-baseline` 全量扫会把他窗新鲜债一起洗白；
   只认领自己的行，余红留给主人。
