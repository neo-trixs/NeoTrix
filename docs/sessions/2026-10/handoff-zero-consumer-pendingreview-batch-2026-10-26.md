# 交接 — pending-review 首批真死删除（2026-10-26 第二批）

## 背景
继 2026-10-26 首批（819803d90 3 条）后，继续处置台账 pending-review 档。
本批筛选判据：**纯独立 `pub fn`，无 struct 字段依赖、无 trait impl、无 pub use 再导出、
无 cfg(test) 引用、无宏生成调用** ⇒ 最安全的「真死」档。

## 本批删除（5 条，全部来自 pending-review，commit 223c08afd）
| 符号 | 文件:行(原) | 现场证据 | 处置 |
|---|---|---|---|
| `test_file_count` | `nt_core_qtest.rs:396` | 独立 `&self` 方法，返回 `tests_by_file.len()`；全仓零调用 | 删除 |
| `name_cn` | `nt_core_layer.rs:171` | `Layer` enum 方法；全仓零调用；非 trait 方法 | 删除 |
| `parse_default` | `nt_elf_layout.rs:2259` | 便捷入口 `parse(data, default())`；全仓零调用（测试名含子串但体内不调） | 删除 |
| `intention_from_string` | `nt_core_hex.rs:467` | 纯函数；全仓零调用 | 删除 |
| `global_agent_map` + `static GLOBAL_AGENT_MAP` | `nt_core_telemetry.rs:1052/1045` | 唯一读取者是自身；删 fn 后 static 必须**连同**删，否则产生 unused warning | 删除 |

## 基线变化
- `zero-consumer-ledger-2026-10-21.tsv`：
  `pending-review` 208 → **203**；`deleted` 3 → **8**。
- `cargo check -p neotrix --lib` → **0 errors**（7 warnings 均为既有未用 import，非本次引入）。
- 复算：`rg -n` 排除注释行后 5 符号全仓命中 = 0（`parse_default` 的 2 处命中是
  另外两个测试函数**名字包含** `parse_defaults` 子串，函数体内零调用；`cargo check` 佐证无编译引用）。

## 关键教训（写入台账纪律）
- **删除范围必须精确含 doc 注释 + 空行**，否则孤立签名或孤立字段会破坏编译
  （本批 `global_agent_map` 第一次删错函数体、留下孤立签名 ⇒ cargo check 报
  unclosed delimiter ⇒ 现场修正后重提交）。R-P16 编辑后必须重读文件教训重申。
- 删除 `static` 静态时**必须连同其唯一读取者**（`global_agent_map()`）一起删，
  否则只产生 unused warning；反之亦然。

## 收工自查
- [x] 5 处真死删除，`cargo check -p neotrix --lib` 0 errors
- [x] 台账同步（5 行 → `deleted` + commit 223c08afd）
- [x] `nt_lock_audit.py` 0 可疑
- [x] 未触碰他窗 WIP（本批只动 5 个 l0_substrate 文件，均无他窗 WIP）
- [x] `rg_reliable` 复算零引用，说明 2 处 `parse_default` 测试名子串命中已排除

## 下一步
1. 吸收文档批次（用户给的链接资源 + arxiv DeLM + Claude 文章）：已克隆 20 仓 + 1 论文
   到 `/tmp/absorb-2026-10-26`，本批待落吸收文档（另窗/后续会话做）。
2. `pending-review` 余 203 条继续按本批判据逐条开码（优先纯 fn、无字段耦合档）。
3. session_core 执行面接线仍待 neobot 批次提交后接续。
