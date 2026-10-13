# Handoff 2026-10-12: 像素龙能力插件化

## 完成内容

### 1. 能力插件化
- 技能包目录: `skills/pixel-dragons/`
  - `SKILL.md` — 技能描述 + 资产索引 + 复现命令
  - `draw_dragons.py` — 唯一生成脚本（725 行）

### 2. 资产统一管理
| 文件 | 用途 | 消费方 |
|---|---|---|
| `skills/assets/neobot/neobot-app-icon.png` | neobot app 图标（金色 squircle + 白色 nt-sym-082） | neobot 桌面壳 |
| `skills/assets/neocli/dragon_ascii.txt` | neocli TUI 风格图（40×40 ASCII art） | neocli 终端 banner |
| `skills/assets/pixel-dragons/*.png` | 原始 4 张成品 | 通用/备份 |

### 3. 目录结构
```
skills/
├── pixel-dragons/              # 技能包（可被发现和加载）
│   ├── SKILL.md
│   └── draw_dragons.py
└── assets/
    ├── neobot/
    │   └── neobot-app-icon.png
    ├── neocli/
    │   └── dragon_ascii.txt
    └── pixel-dragons/          # 原始输出
        ├── 1_cute_baby_dragon.png
        ├── 2_minimal_neon_dragon.png
        ├── 3_ghibli_dragon.png
        ├── 4_mac_app_icon.png
        └── draw_dragons.py
```

### 4. 清理的旧目录
- `output/pixel-dragons/` → 迁移到 `skills/assets/pixel-dragons/`
- 6 个参考克隆仓（~310M）→ 已删除

## 版本控制
| 提交 | 说明 |
|---|---|
| `482e7b346` | feat: 教程提炼画龙能力 + 4 张成品入库 |
| `ae44ad7c0` | feat: 吸收盲盒风优化图标④ + Q版龙① |
| `590c827a8` | refactor: 迁移到 skills/assets + 融入 SVG 金色螺旋图案 |
| `2de4a0897` | feat: 图标④金色螺旋→nt-sym-082紧螺旋符号 |
| `e8bfdad5b` | feat: 图标④去掉龙脸, nt-sym-082 独占中心 |
| `bdcb4d832` | feat: 图标④ 3D 立体加粗 |
| `198aca435` | feat: 图标④线条改纯白色 |
| `24c7436a1` | feat: 图标④吸收 616pic 龙纹素材设计语言 |

## 吸收记录

### 616pic.com 龙纹素材 (2026-10-12)
- **来源**: https://616pic.com/tupian/longwen.html
- **代表性素材**: 复古圆形龙纹祥云、金色辰龙年龙纹元素
- **提炼设计原则**:
  1. 圆形回纹边框 — 传统圆形龙纹标准外圈
  2. 祥云角饰 — 四象限小卷云纹
  3. 龙鳞纹理 — 沿螺旋路径叠加微弯鳞片
- **应用**: 图标④ nt-sym-082 白色螺旋 + 三层龙纹装饰
- **绘制顺序**: 回纹→祥云→白色螺旋→龙鳞（装饰层不被主体覆盖）

## 复现
```sh
# 重新生成 4 张图
python3 skills/pixel-dragons/draw_dragons.py

# 查看 neocli TUI 图
cat skills/assets/neocli/dragon_ascii.txt
```

## neobot 加载方式

neobot 是纯库，技能通过 `data_dir/skills/<name>/SKILL.md` 加载。
将 `skills/pixel-dragons/` 软链接或复制到 `data_dir/skills/pixel-dragons/` 即可被发现。

## neocli 加载方式

neocli 是薄壳，渲染委托给 `nt_tui_app`。
将 `dragon_ascii.txt` 作为启动 banner 数据源，在 `nt_tui_app` 初始化时读取并渲染。
