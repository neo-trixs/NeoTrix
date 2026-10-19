# neotrix-app（应用图标 v2，macOS 27 / Liquid Glass 世代）

> 2026-10-18 落盘。对标产品（rakazo）桌面图标 + mac 最新风格：
> **单一主体占满画面、全出血 squircle、系统呈现深度（不烘焙外投影）**。
> 程序化绘制、零外部素材、零模型调用、可复现（沿用 `neobot-spiral` 管线方法，
> v1 原稿/产物一律不动 —— 跨窗影响面隔离）。

## 与 v1（neobot-spiral）的差异（诚实清单）

| 项 | v1 | v2 | 理由 |
|---|---|---|---|
| 画布占用 | PAD=64（896/1024） | **全出血 1024** | macOS 26+ Icon Composer 世代图标满幅 |
| 外部投影 | 烘焙（blur 38） | **不烘焙** | 深度由系统呈现；烘焙投影是 Big Sur 世代旧法 |
| 螺旋跨度 | 520/896 | **640/1024** | 大主体（对标 rakazo），小尺寸可辨 |
| 带宽 | 44 | **56** | 同上 |
| 虚线圈 | alpha 200 / w4 | alpha 130 / w3 | 弱化为纹理，16px 不糊 |
| 祥云四角 | 有 | **去** | 细节减少，主体更突出 |
| 顶部光 | 58 | **72** | Liquid Glass 顶光更明确 |
| 边缘内光 | 顶亮 | **顶亮 + 底暗内线** | 玻璃厚度感 |

品牌延续（与 v1 同）：对角金→珊瑚→紫 stops `(255,197,70)→(255,104,92)→(166,84,240)`、
白螺旋 + 珊瑚 tape 刻度、superellipse n=4.8（Apple squircle 近似）、nt-sym-082 螺旋路径。

## 落盘清单

| 路径 | 作用 |
|---|---|
| `draw_app_icon.py` | **单一事实源**：几何/配色 + 渲染器 + `--selftest`（死/活双态）+ `--dump-layers`（跨平台层导出） |
| `master-1024.png` | 1024×1024 主稿（唯一主稿，全平台从这里派生） |
| `make_iconset.sh` | 主稿 → `app.iconset/`（10 件尺寸链校验）→ `NeoTrix.icns` |
| `app.iconset/` | macOS 全尺寸集 16→512@2x |
| `NeoTrix.icns` | `iconutil` 出品（ic12 型） |
| `android/` | **Android 腿**：`res/` 自适应全套（25 PNG + 2 XML，五档密度）+ 接触表预览（见 `android/README.md`） |

复现：

```sh
python3 draw_app_icon.py            # 重渲染主稿
python3 draw_app_icon.py --selftest # L2 契约（stops 真值表 + squircle 死/活态）
./make_iconset.sh                   # iconset + icns（含 10 件校验）
python3 draw_app_icon.py --dump-layers .android-layers  # Android 腿：层分离
python3 ../../../../scripts/ops/nt_appicon_android.py \
  --src .android-layers/layer-subject.png --bg-src .android-layers/layer-bg.png \
  --out android/res --preview android/preview-android.png
```

## 派生消费者

- `desktop-ui/icons/`（Tauri 壳）：`icon.png` + `icon.iconset/` + `NeoTrix.icns`
  （`tauri.conf.json` `bundle.icon` 指向）。派生 = 拷贝本目录产物，⛔ 不另行绘制。
- **Android**（2026-10-19）：`android/res/` 自适应图标全套 → 接 Android 工程时整树拷入。
  生成器 `plugins/scripts/ops/nt_appicon_android.py`（技法吸收自 `kuafuai/andee`，
  干净室重写；边界见 `android/README.md`）。
