# neotrix-app/android —— Android 自适应启动图标（res 直用树）

> 2026-10-19 落盘。**派生自** `../master-1024.png`（全平台唯一主稿，本目录不另绘）。
> 生成器 `plugins/scripts/ops/nt_appicon_android.py` —— 技法吸收自 `kuafuai/andee`
> 的 launcher 图标管线，**干净室重写、未复制其代码**（其许可 Apache-2.0 + 附加条款，
> A.1(d) 禁止「装入你出售的产品」；边界取证见
> `docs/architecture/absorption/ABSORPTION-USER-BATCH-10-2026-10-19.md`）。

## 结构（整树可拷入任意 Android 工程 `app/src/main/res/`）

| 路径 | 内容 |
|---|---|
| `res/mipmap-anydpi-v26/ic_launcher.xml` · `ic_launcher_round.xml` | 自适应声明（background / foreground / **monochrome** 三引用） |
| `res/mipmap-{m,h,x,xx,xxx}hdpi/ic_launcher_background.png` | 108dp 背景（渐变 + 顶光板，全出血） |
| `res/mipmap-{…}/ic_launcher_foreground.png` | 108dp 前景（白螺旋 + 环带 + 珊瑚刻度，透明底） |
| `res/mipmap-{…}/ic_launcher_monochrome.png` | 108dp 主题层（黑=实体、透明=镂空；Android 13+ 主题图标） |
| `res/mipmap-{…}/ic_launcher.png` | 48dp 传统图（背景+主体合成，**独立构建**） |
| `res/mipmap-{…}/ic_launcher_round.png` | 48dp 传统圆形版 |

尺寸链（dp × 密度）：108/48 · 162/72 · 216/96 · 324/144 · 432/192。

## 复现（两步，纯 PIL，秒级）

```sh
cd plugins/skills/assets/icons/neotrix-app
python3 draw_app_icon.py --dump-layers .android-layers   # 层分离（bg 板 + 主体透明层）
python3 ../../../../scripts/ops/nt_appicon_android.py \
  --src .android-layers/layer-subject.png --bg-src .android-layers/layer-bg.png \
  --out android/res --preview android/preview-android.png
python3 ../../../../scripts/ops/nt_appicon_android.py --check android/res
```

`.android-layers/` 是中间产物（不提交）。`--dump-layers` 从同一渲染流程导出，
主稿 `master-1024.png` SHA 不变（refactor 后已对照验证）。

## 判据（生成器内写死的设计常量）

- 系统把 108dp 画布**中央 72dp** 铺满图标位、外围可能被遮 ⇒ 主动内容收束到 **0.86 × 可见圆**；
- **外接圆定尺** + 整体下移最小化「到画布中心最大距离」（本稿对称 ⇒ +0.0px；半径 380.8px）；
- 全部层**同一次变换**（同 scale + 同组整数 offset，防单色层与前景 1px 错位）；
- 传统图 48dp **独立构建**（0.90 × 半边长），不从自适应画布缩下来；
- 预乘 alpha LANCZOS 缩放（防透明边缘暗边）；前景/传统图只锐化 RGB（percent 40）。

## 校验与预览

- `--check`：25 张 PNG 尺寸链 + 2 份 XML 三引用（`✓ check ok`）；
- `preview-android.png`：真实像素接触表（自适应真尺寸 / 圆形遮罩 / squircle 遮罩 /
  传统 / 单色，五档 + 48px×6 最近邻放大）—— 本稿已肉眼核验。

## 消费者（记录不撒谎）

仓库尚无 Android 工程 ⇒ 本目录是**就绪资产**：接 Android 工程时整树拷入 `res/` 即用。

- macOS 腿已接：`../app.iconset/` + `../NeoTrix.icns` → `desktop-ui/`（Tauri）。
- Windows `.ico`：未做（与 `neobot-spiral` 同状，另立项）。
