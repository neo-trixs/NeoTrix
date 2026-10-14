# Handoff — taste 熔炼＋F1/F2/F3 收口（2026-10-14 晚间）

## 1. 会话标识

- 承接：`2ad66cd99`（回流+漫游）· `616b7ff16`（首批清单+评测）。
- 本窗提交：`9ab316df9`（taste 熔炼＋F3 bin＋首批收口，5 文件）。
- 待交：FOLLOWUP 第三/四部分（第二批 G1–G4＋评测）＋本件。

## 2. 本窗完成（附证据）

- [x] taste-skill URL-only 熔炼：README/SKILL.md/tells.md/LICENSE 全走 raw
  （MIT 核验一致）；11 条映射（9 强化/1 design-only/1 不取），见
  `docs/architecture/ABSORPTION-TASTE-SKILL-2026-10-14.md`。
- [x] 落码：`ui-direction/references/tells.md`（适配改写）＋ SKILL.md 步骤 4
  两行接线；ui-direction 18/18 OK（纯文档改动）。
- [x] F3-B `nt-crystal-crawl` bin（nt_http 安全原语＋队列表单，7/7 单测；
  `Cargo.toml [[bin]]` 已登记）。
- [x] F1 冒烟绿：隔离 HOME `[轮1] 拉取2 处理2(回流0) 收敛2 …回流+4/待4`，
  exit 0，`jq` Episode 2，patterns +0（证据纪律，非缺陷）。
- [x] F2 `--quick`：本窗门绿；gateway-http（OTel 反向依赖，已提交）＋
  wecom-channel（未提交 `}` 中间态）红，皆他窗。
- [x] F3 真网抓取判环境阻塞：沙箱 DNS 全污染（example/github/raw 全进
  198.18.x），guard 正确拒收；消费侧由 F1 走通。

## 3. 未提交改动去向

| 文件 | 状态 |
|---|---|
| 上表 5 文件（`9ab316df9`） | 已提交，归属自查过 |
| FOLLOWUP 第三/四部分＋本件 | 本批待交（均为本窗新内容，无他人 hunk） |
| `ui-direction/SKILL.md` 2 行接线 | **故意不交**（文件属他窗未入库，`--only` 会卷入其 104 行；台账已披露；重建备份现成） |

## 4. 他窗现场（零触碰）

- `neobot.rs:1766` OTel 反向依赖（289a969ba 已提交）；`nt_agent.rs` wecom
  编辑中间态（未提交）；memmap 迁移（`0a2e513be` 已入库，自查确认未卷入）；
  Cargo 构建拥堵时段全部避让（F2/冒烟/单测均在后台排队执行）。

## 5. 给接手会话的话

- 第二批 G1–G4 见 FOLLOWUP 第三/四部分（评测已做，直接执行）。
- G1 复查：`git log --all --oneline -- <SKILL.md路径>` 非空即闭环。
- G2 重跑：有公网机器上一条命令（FOLLOWUP F3 行）。
- 禁止：代交 SKILL.md；修他窗两红门；沙箱内反复换域名重试抓取。

## 8. 收工自查（必填）

- [x] 本窗无自开 worktree（复用主树；隔离验证走过 `/tmp` 树，已 `remove --force` 回收）。
- [x] 未提交改动中本窗遗留：仅上表待交 2 文件＋SKILL.md 2 行（去向均已说明）。
- [x] 门记录带时间戳且为本窗实测（F1/F2/单测/门禁全有；F3 真网标环境阻塞未谎报绿）。
- [x] 新测试 7/7（crawl）＋全树 377/0（回归）＋ui 18/18；G1/G3 类"等待"项各有验收命令。
- [x] 他窗归因全部取证（文件+行+成因，无印象断言）。
