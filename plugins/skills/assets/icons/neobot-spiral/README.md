# neobot-spiral（品牌图标，2026-10-13 已落盘）

> 来源：`draw_spiral_icon.py` 程序化绘制（改编自 pixel-dragons/draw_dragons.py
> `draw_mac_app_icon`，零外部素材、零模型调用、可复现）。
> 设计：对角金→珊瑚→紫渐变 squircle + 白色 nt-sym-082 紧螺旋 + 珊瑚红 tape 刻度
> + 虚线圆环 + 祥云四角。dragon 八色系保留不动；旧 `neobot/`、`neotrix-core/`
> 图标集的删除是他窗 WIP，本目录是**新增并存**，不代定删除。

## 落盘清单（2026-10-13 已执行）

- `draw_spiral_icon.py` — 生成脚本（改编，非复制：1024 直出、红刻度、虚线环）
- `master-1024.png` — 1024×1024 主稿（本窗程序化生成，非用户上传文件）
- `spiral.iconset/` — macOS 全尺寸集 10 件（16→512@2x，经 `sips -z` 切，尺寸已验）
- `icon.icns` — `iconutil -c icns` 出品（764050 字节，ic12 型，已验）
- 复现：`python3 draw_spiral_icon.py`（PIL，秒级）

## 模板接线

`nt-desktop init --template tauri --icon <png>`：PNG 签名门（8 字节魔数，
非 PNG 拒绝）→ 拷入 `src-tauri/icons/icon.png`（覆盖占位 1x1）→
`bundle.icon` 指过去（见 `TAURI_CONF_JSON` 注释）。Windows `.ico` 另立项
（`sips`/`iconutil` 不出 ico，需他工具）。
