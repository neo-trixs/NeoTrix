# Handoff — 9B-Q4_K_M 模型落地（2026-10-15）

## 1. 结论
`HauhauCS/Qwen3.5-9B-Uncensored-HauhauCS-Aggressive` 的 `Q4_K_M`（5.24GB）+
`mmproj-BF16`（0.92GB）已落到 `models/qwen35-9b-uncensored/`，
SHA-256 与上游 LFS oid 逐字节一致。旧 4B 保留未删（fallback，见 §5）。
提交 `19fcbb9f4`（4 文件，纯我方 hunk，已 `git log -S` 自查）。

## 2. 证据（无截断）
- `shasum -a 256` 实测：
  `2ca636d9e81d3d…`（Q4_K_M）/ `05f662501f8bd…`（mmproj）== HF tree 的 `lfs.oid`
  （revision `0a41c68809d375475f954be12ba7c40efa56c2a9`，代理 API 实测）。
- `nt_weights_manifest.sh provenance` 7/7 ✓；MANIFEST 60→64 项。
- `cargo check -p neotrix --bin nt-model-download` 绿（含引擎修复）；
  Rust bin 单测 5/5 绿（tree 尚可编译时跑出）。
- 他窗 Python 镜像硬编码的两个 oid 与我独立取值完全一致（三方交叉：我/HF tree/他窗脚本）。

## 3. 他窗并发实录（皆有证据，非归因）
- 15:27 他窗建 `plugins/scripts/ops/nt_model_download.py`；15:29 两权重落盘，
  `.done` 内容为 `ok`（Python 口径 `<dest>.done`），非 Rust 引擎口径 ⇒ 文件是他窗脚本拉的。
- 我的 Rust 二进制因全量链接（7m46s）启动晚，撞上满长文件触发引擎 `:291` 下溢 panic。
- 16:05 他窗新建 `nt_tool_runner.rs`（缺 `mod tests` 右括号，mtime<60s 中间态，未碰）。
- 16:12 他窗提交 `9c113861f` 触及 `nt_weights_manifest.sh` 并引入与我完全相同的 2 条 9B
  PROVENANCE（`git log -S` 证实首引为该提交）⇒ 我的 `--only` 提交对该文件无 diff，
  HEAD 第 183–184 行即目标内容，无丢失。commit message 里“台账 PROVENANCE”一行
  实际归属他窗，特此纠正；MANIFEST 60→64 重生成确是我方。
- 当前 lib 红：`nt_tool_runner.rs` 未闭合 + trade-kb 区 `wait_timeout`/`E0282`
 （均无我方符号，`rg` 证实不在我文件内）。我方 `cargo check` 在 tree 可编译窗口已绿。

## 4. 待下个窗口（tree 变绿后，串行跑，禁并行 cargo）
1. `cargo test -p neotrix --lib l1_action::nt_media::streaming::engine`
  （含新回归 `满长无done标记时不panic且补标记`）；
2. `HTTPS_PROXY=http://127.0.0.1:7897 cargo run -p neotrix --bin nt-model-download -- --preset qwen35-9b-q4km`
  （预期：信任长度+补引擎 `.done`+双校验通过；直连必败，见 §5）；
3. `scan_models` 确认 9B 成为最优（按体积降序自动接管，无需改配置）。

## 5. 坑位（后来者必读）
- **直连 HF 必死**：本机 DNS 被 TUN 劫持（`huggingface.co→198.18.0.69`），TLS 握手即掐；
  唯一出口 `http://127.0.0.1:7897`（Clash 实测）。`hf-mirror.com` 对该仓库 308 回源，无缓存。
- **`.done` 双口径**：Rust 引擎 `stem.done`（多行）vs Python `<dest>.done`（`ok`）。
  互不识别但互不破坏；引擎侧已修成满长信任（`engine.rs:290-305` 注释写清与 2026-10-02 删除的早退的区别）。
- **`nt_weights_manifest.sh:30` 的 `REPO_ROOT` 推导还停在 `scripts/` 旧布局**，
  裸跑会把清单截断成 0 项（已踩，用 `git checkout` 恢复过一次）。必须
  `REPO_ROOT="$PWD" bash …` 跑；修脚本本身留待（他窗正高频改该目录，避免撞车）。
- **4B 未删**：`models/qwen35-4b-uncensored/`（3.9GB）保留做 fallback；磁盘余 172GB 无压力。
  真删需主人明确指令（权重 gitignored，删即重下）。
- **ADR-RUST-PYTHON-SEAM-2026-10-15 已接受**：Rust bin 留核（§7.1 点名保留），日常调用走
  Python 镜像；新增 bin 需 ≥2 生产调用方证据。

## 6. 收工自查（§8）
- [x] `nt_worktree_gate.sh check`：本窗口未开 worktree（主树直做），无残留可收。
- [x] 提交 `--only` 5 路径，实际落 4 文件（第 5 路径他窗先合入同内容）；`git log -S` 自查归属无夹带。
- [x] 他窗归因均附证据（时间戳/marker 格式/commit hash），未动他窗任何文件。
- [x] 快捷方式：无（`--force` 语义修正已随二进制提交，无 deferred 项）。
