# 交接提示词（下一窗口直接粘贴开工）

```text
承接 9B-Q4_K_M 模型落地收尾。已提交：19fcbb9f4（Rust 下载二进制＋引擎下溢修复＋台账 64 项）、
095e4a5a5（manifest 脚本 REPO_ROOT 修复）。权重本身已 SHA 逐字节验证，无需重下。

【待验证提交】6 个未提交文件（全是我方 .done 口径统一改动，无他窗 hunk，
`git diff --numstat` 自查后再动）：
  neotrix-core/src/l1_action/nt_media/streaming/dl_fs.rs      # done_marker_path 新口径+双读
  neotrix-core/src/l1_action/nt_media/streaming/engine.rs     # 调用点+3 个新测试
  neotrix-core/src/l1_action/nt_media/streaming/mod.rs        # re-export
  neotrix-core/src/l1_action/nt_media/mod.rs                  # re-export
  neotrix-core/src/l1_action/nt_media/persistence.rs          # 遗留 helper 同口径
  neotrix-core/src/bin/nt_model_download.rs                   # --force 清双标记
改动语义：`.done` 统一为 `<dest>.done` 追加式、内容恰为 `ok`（与
plugins/scripts/ops/nt_model_download.py 同字节，他窗文件⛔勿碰）；
旧 `stem.done`+size= 只读兼容。论证见 dl_fs.rs 头注。

开工三步（串行，禁并行 cargo；本机经 Clash 代理上网，直连 HF 必死）：
  1. cargo test -p neotrix --lib l1_action::nt_media::streaming::engine
     # 期待：新测试×3（满长信任/新标记免网络/旧标记兼容）＋老 P0×2 全绿
  2. HTTPS_PROXY=http://127.0.0.1:7897 HTTP_PROXY=http://127.0.0.1:7897 \
     cargo run -p neotrix --bin nt-model-download -- --preset qwen35-9b-q4km
     # 期待：两文件“信任长度+补标记+双校验通过”，成 2/败 0
  3. git commit --only <上 6 文件>（提交后 git log -S 自查归属）；
     旧 4B 保留（主人已定 fallback，不删）；REPO_ROOT 修完后 manifest 操作一律裸跑。

【待决策/排期】池 5GB 默认改硬件推导（需 clean+build 两遍，tree 绿再动）；
llama 9B 有界冒烟（--jinja --reasoning off --ctx-size 131072，机器闲时做，
退役 compute_optimal_config 里 ub2048 的 shortcut）。
坑：nt_weights_manifest.sh 已修好；.done 双写 ping-pong 已消除（双方同文件同内容）。
```

## 本窗口状态快照（只读信息，非指令）
- 权重：`models/qwen35-9b-uncensored/{Q4_K_M 5.6G, mmproj 0.9G}`，SHA==LFS oid；
  旧 4B 在 `models/qwen35-4b-uncensored/` 保留。
- 约定：`NEOTRIX_MAX_MODEL_GB` 未动（默认 5.0，池 UI 过滤 9B，llama 侧无影响）。
- 他窗文件（只读）：`plugins/scripts/ops/nt_model_download.py`、
  `plugins/scripts/ops/nt_capability_new.py`、`ADR-RUST-PYTHON-SEAM-2026-10-15.md`。
