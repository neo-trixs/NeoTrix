---
name: nt-locate
description: 精准定位到代码点再下刀 — 选择器/组件名/sourceFile → 文件:行三层定位，微操作闭环
origin: NeoTrix
triggers: 定位, 定点, 微操作, 精准修改, locate, micro-edit, pinpoint, 定点修改
condition: task:edit
---

# nt-locate — 精准定位微操作（Agentation 思想吸收）

人类点选/标注必须落地到可微操作的代码点。改码前先定点，读上下文再下刀。

## 工具

`plugins/scripts/ops/nt_locate.py`（只读零依赖，rg 优先）：

```bash
python3 plugins/scripts/ops/nt_locate.py --component CrystalIterState --source-file handlers_crystal.rs --root .
python3 plugins/scripts/ops/nt_locate.py --selector ".sidebar > button.primary" --root .
python3 plugins/scripts/ops/nt_locate.py --selftest            # 自检：三层 + AST 夹具 + 降级夹具
python3 plugins/scripts/ops/nt_locate.py --index off ...       # 强制走 grep（不用 codemap 索引）
python3 plugins/scripts/ops/nt_locate.py --ast off ...         # 不用 AST 层（只走三层）
python3 plugins/scripts/ops/nt_locate.py --ast on ...          # 缺 tree-sitter 即报错退出（禁静默降级）
python3 plugins/scripts/ops/nt_locate.py --audit --root .      # 索引 vs 文件系统覆盖率审计
```

## 定位分层（索引优先，grep 兜底，AST 增强）

- L1（100 分）：sourceFile basename 直达文件，行内再定 token 行
- L2（50+ 分）：选择器拆 token，按覆盖度排名
- L3（10 分）：selector 原串全文兜底
- **AST 增强**（tree-sitter，2026-10-21 落地）：不改分数、不改排序，只给命中**补字段**：
  `scope`（最内层作用域，如 `fn foo` / `impl Bar`）、`scope_path`（作用域链）、
  `def_line`（component 命中定义名时给定义行）、`def_kind`（`struct`/`impl`/`class`…）

> **AST 层的真实口径（2026-10-21 实测后订正）**
>
> - 开关是 `--ast auto|on|off`（**不是**旧文档写的 `--no-ast`）：`auto`=有则用、
>   不可用则**可见降级**（stderr 打印「AST 层不可用，已降级到三层定位」+ 缺失包名）；
>   `on`=不可用即**失败退出**（禁静默降级）；`off`=完全不用（仍输出空 AST 字段，JSON 形状稳定）。
> - **可用性探测在子进程里做**：tree-sitter 与语言包 ABI 不兼容时**解析会直接崩进程**
>   （实测 rc=139）⇒ 冒烟解析必须在子进程跑，父进程不能拿自己试。
> - **AST 增强也在子进程里做**（`--ast-enrich` 内部模式，stdin/stdout 走 JSON）：
>   子进程崩溃 ⇒ 父进程可见降级，**永不连带崩掉调用方**。
> - 需要 `tree_sitter` + `tree_sitter_rust` + `tree_sitter_python`（**可选依赖**，
>   缺失即降级）；本机实测 tree_sitter 0.26.0 与语言包需 `Language(capsule)` 新 API
>   （旧式 `Parser(capsule)` 会 TypeError），脚本已兼容新旧两版。
> - 解析对象按 `(mtime, 长度)` 缓存，文件未变则复用 ⇒ 重复定位不重复解析。
> - ✅ **AST 增强在真实文件上可用**（2026-10-21 修复后实测）：`scope` / `scope_path` /
>   `def_line` / `def_kind` 均正常给出（如 `scope=impl Default for RsiCycle`、`def_line=926`）。
> - ⚠️ **本机最大的坑**：tree_sitter 0.26 的 **Point 结构**
>   （`node.start_point` / `node.end_point`）**一读就损坏进程** —— 随后任何节点访问
>   都 SIGSEGV（faulthandler 栈落在 `bytes_subscript`）。**字节偏移
>   （`start_byte`/`end_byte`）是好的** ⇒ 本工具的行号一律用「字节偏移 + 行首索引」
>   自己算，⛔ 不读 Point；`--selftest` 里有守卫断言（谁用回 Point 谁红）。
>   ⛔ 误判陷阱：**「parse 成功」与「只读 offset 的遍历正常」都不足以排除这个坑**
>   —— 必须**先读 Point 再读 offset** 才会崩（顺序敏感）。
> - 子进程隔离**保留**：它防的是更粗的一类故障（语言包缺失/版本不匹配 ⇒ 解析期崩溃），
>   与上面的 Point 坑是两件事。
>
> 另有**索引模式**：默认优先读 `.project-map/codemap.json`（`--index` 指定，
> `--index=off` 强制 grep）；索引可能陈旧 ⇒ `--audit` 可查覆盖率，
> 陈旧时改用 grep 定点。

## 微操作闭环

```
点选/标注 → nt_locate 定点 → 读上下文（R-P16 先读后写）→ 最小改动
  → rustfmt 自查 → 单测/cargo 验证 → handoff 记账
```

## 铁律

- 无定点不下刀：拿不到 file:line 就继续找，不许凭印象改
- Agentation 标注到来时：annotation(JSON/Markdown) → `agentation_to_cards.py` 入库 →
  本 skill 按 element/component 定点 → 修 → 单测
