# Handoff 2026-10-12: 像素龙图集 + 教程提炼画龙能力

## 完成内容

### 移除旧风格
- 删除 `1_16bit_side_dragon.png`、`2_32bit_crystal_dragon.png` 及其绘制函数
- 剩余 4 张重编号为 1–4

### 教程提炼 (CLIP STUDIO TIPS #5781)
从 https://tips.clip-studio.com/zh-tw/articles/5781 提炼 6 条解剖学要点:
1. 龙头比人扁, 眼偏两侧无眼白, 嘴大露齿
2. 颈长·胸鼓·四肢粗短自然弯·足似踮脚
3. 翼=手: 上臂:前臂≈1:2, 指骨直(块状), 拇指多变
4. 鳞: 微弯(非平), 随轮廓走, 头鳞比身鳞难
5. 装饰对称, 脊椎刺需脊背外弯留空间
6. 四肢只能前后摆, 翼可如人手表现

### 新增 helper (已接入生产)
- `draw_scales()` — 沿椭圆轮廓排微弯鳞片 (chevron 形)
- `draw_bat_wing()` — 蝙蝠翼指骨结构 (暂未用, 保留备用)
- `draw_spine_ridge()` — 脊椎背鳍对称三角连续排列

### 应用到现有龙
- Q版龙①: 身体两侧铺微弯鳞片 (BODY_HI, 4×3 网格)
- 吉卜力龙③: 头身铺鳞片 (SHADE, 5×4) + 翼加指骨放射线 + 头后三角背鳍
- ④⑤ 继承共享 chibi_eye/CHIBI_PAL 五官 DNA, 不变

### 盲盒风优化 (方案 A)
- Q版龙①: tiny :3嘴 → 张嘴笑+舌头 + 毛茸茸柔光点 + 小星星道具
- 图标④: 纯圆→蛋形脸(腮宽颚窄) + 椭圆角→尖三角角(9×14) + 鼻孔 + 嘴放大1.5x

### SVG 图案融入
- 图标④: 小星星 → SVG #5781 金色螺旋曲线 (渐变金 #F0E3C4→#D6AC58→#C2933F)

### 目录迁移
- `output/pixel-dragons/` → `skills/assets/pixel-dragons/`
- 脚本 OUT 路径同步更新

## 版本控制
| 提交 | 说明 |
|---|---|
| `482e7b346` | feat: 教程提炼画龙能力 + 4 张成品入库 |
| `ae44ad7c0` | feat: 吸收盲盒风优化图标④ + Q版龙① |
| `590c827a8` | refactor: 迁移到 skills/assets + 融入 SVG 金色螺旋图案 |

- `git log -S "draw_scales"` 确认归属干净
- `git log -S "spiral_pts"` 确认归属干净

## 文件清单
| 文件 | 说明 |
|---|---|
| `skills/assets/pixel-dragons/draw_dragons.py` | 唯一生成脚本 |
| `skills/assets/pixel-dragons/1_cute_baby_dragon.png` | Q版龙 (48×48 → ×12 = 576px) |
| `skills/assets/pixel-dragons/2_minimal_neon_dragon.png` | 迷你档 (24×24 → ×19 = 456px) |
| `skills/assets/pixel-dragons/3_ghibli_dragon.png` | 吉卜力水彩 (128×128 → ×6 = 768px) |
| `skills/assets/pixel-dragons/4_mac_app_icon.png` | Mac squircle 图标 (512px + 阴影) |

## 复现
```sh
python3 skills/assets/pixel-dragons/draw_dragons.py
```
