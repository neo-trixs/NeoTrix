# desktop-ui — neobot 桌面壳（Tauri）

产品线：`neobot` 桌面端。窗口壳 + IPC 在 `src/main.rs`；**界面唯一真源在 `parts/`**。

## 目录与数据流

```
parts/*.html ──(build-prototype.sh 按文件名字典序拼接)──► prototype/index.html ──(tauri frontendDist)──► 二进制内嵌
```

- `parts/` 是**唯一真源**：01 head（含主题变量）→ 02/03/04 CSS → 05 主面板 DOM → 06–11 JS。
- `prototype/index.html` 是**产物**（⛔ 勿手改）：`sh parts/build-prototype.sh` 生成，**随真源一起提交**。
- `ui-contract.json` 是**产物**（⛔ 勿手改）：`python3 plugins/scripts/ops/nt_ui_contract.py --update` 生成。
- `capabilities/` 是 Tauri ACL（零权限起步，逐一登记）；`gen/schemas` 由 tauri 生成。

## 改 UI 的正确顺序（改动最少、门最先知道）

1. 改 `parts/`（不要改 `prototype/`）。
2. `sh parts/build-prototype.sh`
3. `python3 plugins/scripts/ops/nt_ui_contract.py --update`（刷新契约；新动作/新命令不仅要写，还要过判据）
4. `python3 plugins/scripts/ops/nt_ui_contract.py --check --strict`（本地先过：漂移 + 静态判据）
5. 构建/真跑：`cargo build --release`（在 `desktop-ui/` 下）；前端行为用真窗门验证（见下）。

## 门的面与分工（静态 vs 真跑）

| 门 | 面 | 判据 |
|---|---|---|
| `check-token-drift.py` | 颜色 token | 硬编码色 vs nt-design-tokens |
| `check-desktop-capabilities.py` | Tauri ACL | capabilities 非空且合法 |
| `nt_ui_contract.py --check --strict` | **静态契约** | invoke 载荷键（lowerCamel）× Rust 形参 / cmd 注册 / S1 动作表 cli+run / 重复 id / JS 引用对账 / 契约漂移 |
| `nt_neobot_realprobe.py` | **真窗真跑** | 隔离实例 + 遥测环序（R1–R4：boot 亮横幅 / 重试复隐 / 发送失败重亮 / 任务面详情回归）；渲染与交互只在它这层成立；无 GUI 自证走 `--selftest`（夹具 A–G，含 osacompile 语法校验） |

⛔ 契约门**不替代**真窗验证；真窗门**不替代**契约门——载荷键对不上这类缺陷在真窗里表现为「静默空列表」，肉眼难抓（2026-10-02 事故：22 门全绿而消息从不落库）。

## 契约面（为什么有 ui-contract.json）

吸收 [longbridge/nsh](https://github.com/longbridge/nsh)（Apache-2.0）三纪律：
**模型可读文档是框架组件 / 框架自带检查 / 拒绝信息要教会修法**。
`ui-contract.json` 让 agent 与脚本不必在 158KB HTML 里猜：id 库存（含可及名来源）、
动作表（label+cli+run）、39 处 invoke（命令+载荷键）、快捷键、流事件标签（电脑/任务/录屏）、
真源命令清单、findings（含修法）。生成器与判据：`plugins/scripts/ops/nt_ui_contract.py`
（`--selftest` 16 条合成夹具自证能失败）。

## 本地自用构建（不走官方发布渠道）

无需 Apple Developer ID / 公证 / 更新端点：

```sh
cd desktop-ui
sh parts/build-prototype.sh
python3 ../plugins/scripts/ops/nt_ui_contract.py --update
cargo tauri build --bundles app
# 产物：target/release/bundle/macos/neobot.app
```

- `tauri.conf.json` 的 `createUpdaterArtifacts` 已置 `false`：本地构建不需要 updater 签名私钥。
- 本机自用直接 `open target/release/bundle/macos/neobot.app`；未公证的包只适合本机/自签场景，⛔ 不要当官方分发产物。
- 需要 `cargo-tauri`（`cargo install tauri-cli --version '^2'`）；UI 改动仍先过 `nt_ui_contract.py --check --strict`。
