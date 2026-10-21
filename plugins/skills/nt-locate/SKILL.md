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
python3 plugins/scripts/ops/nt_locate.py --selftest            # 自检（纯 grep 层，不含 AST）
python3 plugins/scripts/ops/nt_locate.py --index off ...       # 强制走 grep（不用 codemap 索引）
python3 plugins/scripts/ops/nt_locate.py --audit --root .      # 索引 vs 文件系统覆盖率审计
```

## 三层定位（索引优先，grep 兜底）

- L1（100 分）：sourceFile basename 直达文件，行内再定 token 行
- L2（50+ 分）：选择器拆 token，按覆盖度排名
- L3（10 分）：selector 原串全文兜底

> **口径说明（2026-10-21 核对实现后订正）**：本工具**只有三层**，
> 没有 AST 层、也没有 tree-sitter 依赖；旧版本文档里的「L4（AST，+25/定义行
> 120 分）」与 `--no-ast` 开关**均不存在**（`nt_locate.py --help` 实测无此参数），
> 已删除以免下个 agent 按不存在的开关去调。AST 定位是**待做**项
> （见 TODO `nt-locate-ast-layer`），落点仍是本工具（tree-sitter 解析 .rs/.py，
> 命中行标最内层作用域 `fn/impl/struct`）。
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
