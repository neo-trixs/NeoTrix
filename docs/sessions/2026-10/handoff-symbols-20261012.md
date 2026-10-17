# 符号合集窗口交接（2026-10-12）

## 做了什么

用户提供的 12×12 手绘符号网格图 → **144 个单线矢量符号**，几何重绘，统一 gold 渐变。

**提交** `28e877f3d`（3 文件，+2424 行）：
- `scripts/ops/nt_symbols.py` — 校验器 + 渲染器 + `--selftest`（3 活态 + 11 坏态）
- `skills/assets/symbols/registry.json` — 144 格登记册，7 族
- `skills/assets/symbols/README.md` — 交付说明

`dist/`（sheet.svg/png、index.html、144 个单符号 SVG）被 `.gitignore` 挡住，**有意不进版本库** —— 可再生生成物，`--build --png` 可重建。工作树里保留作为交付物。

## 吸收的经验

### 1. cairosvg 字体链只取第一个名字，不做逐字回退

浏览器会按字形回退，cairosvg **不会**。链尾兜底是惰性的。

对照矩阵（2026-10-12 实测）：

| 单字体 | 中文 | `×` |
|---|---|---|
| PingFang SC | ✓ | ✗ LastResort |
| STHeiti | ✓ | ✓ |
| Helvetica Neue | ✗ | ✓ |
| 链 `PingFang SC, Helvetica Neue, sans-serif` | ✓ | ✗ ← 链首决定一切 |

⇒ 栅格化文本用 ASCII（`x` 而非 `×`）。**这与渐变 `userSpaceOnUse` 是同一条族律：别把资产押在渲染器容错上。**

### 2. 「渲染成功」≠「渲染正确」

我最初看到测试行 `PingFang SC ABC` 出图正常，就断定「PingFang 出中文」——**但那行里根本没有中文**。把测试输入换成真中文 + `×` 对照后，结论反转。

⇒ 字体/编码类判据必须喂**真实字符集**做对照矩阵，不能拿「没报错」当「正确」。

### 3. 负向断言要先消除输入歧义

「链尾兜底有效」和「链尾兜底无效」在 `PingFang SC` 单名字下**长得一模一样**（都出中文）。只有把链展开成 `PingFang, Helvetica` 才分得出。

## 遗留

- 134/144 格 `identity: null` —— 合法状态（源图无署名，逐格考据不可行）
- `check-layout --strict` 仍红 5 个根目录项（`LaurentMare-ocaml-torch/` 等），**全是既有的，非本窗口引入**
- `check-untracked-assets` 要求新文件 `git add` 前逐个体检 —— 已做（无 key/token；`_TOKEN_RE` 是 SVG path 数字正则变量名，非密钥）

## 复现

```sh
python3 scripts/ops/nt_symbols.py --selftest     # 活/死双态
python3 scripts/ops/nt_symbols.py --check        # PASS: 144 symbols, 12x12, 7 families
python3 scripts/ops/nt_symbols.py --build --png  # 重建 dist/
```
