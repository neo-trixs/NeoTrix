---
name: pixel-dragons
description: 手绘像素风龙图集——纯 PIL 程序化绘制（无 AI 模型），输出 4 张成品
---

# Skill: Pixel Dragons

## 用途

手绘像素风龙图集——纯 PIL 程序化绘制（无 AI 模型），输出 4 张成品。

## 资产

| 文件 | 用途 | 消费方 |
|---|---|---|
| `../assets/neobot/neobot-app-icon.png` | neobot app 图标 | neobot 桌面壳 |
| `../assets/neocli/dragon_ascii.txt` | neocli TUI 风格图 | neocli 终端 banner |
| `../assets/pixel-dragons/*.png` | 原始 4 张成品 | 通用 |

## 复现

```sh
python3 plugins/skills/pixel-dragons/draw_dragons.py
```

输出 4 张 PNG 到 `skills/assets/pixel-dragons/`。

## 依赖

- Python 3.8+
- Pillow (`pip install Pillow`)

## 设计规范

- **统一风格**：共享 `CHIBI_PAL` 调色板 + `chibi_eye()` 圆瞳大眼 + 深藏青描边
- **Q版龙①**：盲盒风——张嘴笑+舌头、毛茸茸柔光点、小星星道具
- **吉卜力龙③**：水彩抖动色阶 + 鳞片 + 翼指骨 + 背鳍
- **Mac图标④**：squircle + 金→珊瑚→紫对角渐变 + nt-sym-082 白色紧螺旋

## 历史

- 2026-10-12: 从 CLIP STUDIO TIPS #5781 提炼画龙解剖学，新增鳞片/翼/背鳍 helper
- 2026-10-12: 吸收盲盒风优化，图标④ 融入 nt-sym-082 符号
