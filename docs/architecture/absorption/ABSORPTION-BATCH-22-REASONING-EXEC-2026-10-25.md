# 吸收批次 22：内置推理 + 代码执行对标补齐（2026-10-25）

## 吸收前状态（缺口）
晶体核心三大缺陷中「自回归生成 / 内置推理 / 代码执行」已由
`neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_reasoning.rs` 落地并通过测试，
但存在三处**结构性未接线**（导出 ≠ 接入，R-P79）：
1. `NtCodeSandbox` 建成后无任何生产调用方 —— `try_local` 从不跑沙箱。
2. 推理链只跑一遍即返回，无对抗自校验（前向链的结论无人质疑）。
3. 生成器无「先例回溯」，失败时直接 `None`，无中间态留痕。

## 来源（逐条引文 + 许可）

| 外部源 | 许可 | 引文（file:line / URL） | 我方落点 |
|---|---|---|---|
| `Adam-AtlasSoftware/kraken` | GPL-3.0-or-later | README「Patch」段：*"Run the original and the patched program side by side in a sandboxed emulator **before anything is written**"*；「Safety model」段：*"Code a model writes for the rewrite pipeline builds and runs **only in a sandbox**, and only you can accept it"*（https://github.com/Adam-AtlasSoftware/kraken） | `nt_crystal_reasoning.rs` `try_local` 第③级 |
| `42-evey/hermes-plugins` | MIT | README 插件表：*"**evey-sandbox** \| Sandboxed code execution **with resource limits**"*（https://github.com/42-evey/hermes-plugins） | `nt_crystal_reasoning.rs` `NtCodeSandbox`（timeout/max_output_chars/白名单）+ 新增只读 `sandbox()` 访问器 |
| `Cranot/super-hermes` | MIT | README Skills 表：*"`/prism-full` \| Multi-pass pipeline with **mandatory adversarial self-correction** — later passes attack earlier findings"*（https://github.com/Cranot/super-hermes） | `nt_crystal_reasoning.rs` `try_local` 第④级 |
| `nicobailon/pi-subagents` | MIT | README Builtin agents 表：*"**evidence-auditor** \| **Independently checks whether important research claims are supported by their sources**"*（https://github.com/nicobailon/pi-subagents） | `nt_crystal_reasoning.rs` `try_local` 第④级（反向链独立反查前提覆盖） |
| `Yonkoo11/hermes-dojo` | MIT | README：*"measure → identify weakness → evolve → **measure again** → report"*（https://github.com/Yonkoo11/hermes-dojo） | `try_local` 四级顺序整体构成「先试→校验→再判」闭环 |

## 熔炼为已有（B10.2）
- ⛔ 不引入任何外部依赖：沙箱继续用 `std::process::Command`（stdlib），
  超时轮询零 crate（原实现已如此）。
- 白名单语义沿用 R-P1 零 unsafe 边界：`sh -c` 不入白名单 ⇒ 无逃逸链。
- 判决口径复用仓内既有 `recall_tokens` / `truncate_chars`（`neotrix_types::nt_text_util`）。

## 落点（file:line）
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_reasoning.rs:711` — `try_local` 四级顺序
- 同文件 `extract_first_code_block` — fenced code block 提取（python/bash 归一）
- 同文件 `sandbox_exec_enabled` / `sandbox()` / `reasoner()` — 只读访问器（供判活，防「导出≠接线」）

## 测试（变异证据）
- `adversarial_pass_admits_when_gaps_below_steps`：前向链未 concluded 但反向链缺口 < 前向步数 ⇒ 必须采纳且带「对抗自校验」留痕。
- `sandbox_exec_gate_is_off_by_default`：默认 DryRun ⇒ 行为零变更（去掉该断言则零变更默认失守）。
- `sandbox_exec_runs_code_block_when_enabled`：Exec 档 + 代码块 ⇒ 沙箱真跑并采纳。
- `extract_first_code_block_parses_python` / `_returns_none_without_fence`：解析器双向（活/死两态都判对）。

## 合规
- 过 `plugins/scripts/ops/nt_absorption_evidence_gate.py`（有引文段 + 逐条 file:line/URL + 落点文件存在）。
- 生产代码无 `unsafe` / `unwrap` / `expect` / `panic!`（已用 awk 排除 `#[cfg(test)]` 区复核）。
