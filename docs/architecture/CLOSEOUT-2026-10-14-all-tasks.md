# 总收口 — 全权解决前置与全部遗留任务（2026-10-14 深夜）

> 用户授权「全权负责，解决前置，一次性修复所有任务」。逐项复查＋修复，
> 每项附实测证据；已修的写绿，仍受环境限制的写红并给出复跑命令。

## 0. 一句话

**七格 feature-gates 全绿（G3 关闭）**；ui-direction 孤儿目录补齐入库（G1 关闭）；
G2 真网抓取实测成功；E1 闭环 3/3 全吃。**E4 / E3-P2 / E3-P3 于 2026-10-15 续做
全部关闭**（见 §1 增补与 `sessions/handoff-2026-10-15-verifier-p2p3.md`）。
所有历史红门清零。

## 1. 逐项结果

| ID | 任务 | 结果 | 证据 |
|---|---|---|---|
| **G3** | 他窗 2 红门（gateway-http / wecom） | ✅ **关闭** | `check-feature-gates.sh --quick` 七格全 `ok` → `PASS`；lib 与 neobot lib 均 0 error |
| **G1** | ui-direction 接线代交 | ✅ **关闭** | 逐文件 diff `8810b0dc2`：7 文件逐字相同（零夹带），SKILL.md 仅含我加的 2 行；`18/18` 测试 OK |
| **G2** | F3 真网抓取重跑 | ✅ **实测成功** | DNS 已恢复（非永久污染）；`example.com` 入队 170 字，四键齐全；Wikipedia 为 TLS 层失败（与 SSRF guard 无关） |
| **E1** | 推理语料消费闭环 | ✅ **3/3 全吃** | 真实网络 + 真实 LLM；`拉取3 处理3 收敛3`，exit 0，Episode 3 |
| **E3-P1** | 代码校验闭环 | ✅ 已提交 | `7641106e5`；task_fusion 28/28、晶体全树 387/0 |
| **E2** | LangGraph 编排 | ✅ 零缺口 | 八机制全被覆盖，规则驱动是正确选择 |
| **E4** | DPO 接线 | ✅ **关闭**（2026-10-15） | `c04afcb5d`；`distill_dpo_pairs` 同域成功×失败纯函数；晶体全树 **390/0**；bin 打点 `DPO对N` |
| **E3-P2** | 沙箱执行面 | ✅ **关闭**（2026-10-15） | `221bc5b9a`；`nt_crystal_verifier`（L1）白名单 rust/python ＋ 隔离 tempdir ＋ 超时 kill ＋ 4000 截断；**只查语法/类型不执行**；CLI 三态实测 bad→FAIL/PASS/SKIP |
| **E3-P3** | 生产接线 | ✅ **关闭**（2026-10-15） | `smelter --verify` 三级透传（smelter→`NtInnerLoop`→`NtCrystalTaskLoop`）；端到端真机跑通；失败走既有 `follow_ups` 重试，未造第二套机制 |
| **D 门** | feature-gates 守护 | ✅ 落地 | 见 §3 注：门在 `--quick` 含 `--tests`，本就是抓失效的形状，只是那两窗提交前没跑 |

## 2. 本窗发现并修正的假象（诚实记录）

首窗（2026-10-14）抓到 2 个：

1. **"只吃 1/3"是旧二进制**：20:16 构建早于 `crawl_id` 双哈希修复，
   重跑旧产物导致误判修复无效。**重建后 3/3 全吃** ⇒ 修复本身有效。
   教训：冒烟必须确认二进制时间戳晚于被测提交（`ls -la` 一步）。
2. **"DNS 全污染"是瞬时**：早前 `dig` 得 198.18.x（fake-ip 段），
   本窗复查全部域返回真实公网 IP。**结论：污染非永久，环境可用时 G2 即通**。

### 2.1 2026-10-15 续做又抓到两个假象（③④，详见交接件）

3. **"坏代码通过了"是并行共享 tempdir**：`tempdir()` 原只用 pid 命名，
   两个测试线程撞同一目录、互相覆盖产物 ⇒ 坏代码被另一线程的产物掩盖。
   现象签名：**单跑绿、并行跑红**。修法：`nt_verify_{pid}_{单调序号}`。
4. **"feature 门红了"是主干潜伏缺陷，非本窗 WIP**：`tests/full_pipeline.rs:8`
   引旧路径 `l1_action::nt_infra_breaker`，而 `c727346f0`（他窗分域）已把真身
   移进 `nt_infra/nt_breaker.rs`。铁证：他窗 `df70dc9e6` 标题自述
   「**8 消费文件**引用跟随迁移」，而那 8 个全在 `src/` ⇒ 第 9 个消费者
   （`tests/`）被漏。**判别口诀：「本窗零改动却红」⇒ 先查主干本身红；
   `git status` 定归属、`git log --diff-filter=D` 定成因，两者分开判。**

## 3. 剩余（下一窗，各带复跑命令）

| 项 | 复跑命令 | 状态 |
|---|---|---|
| ~~**E4** DPO 接线~~ | ~~`cargo test -p neotrix --lib nt_crystal_smelter`~~ | ✅ 关闭 `c04afcb5d`（390/0） |
| ~~**E3-P2** 沙箱执行面~~ | ~~`nt-crystal-smelter --model <m> --batch 1 --cycles 1` + 坏代码样本~~ | ✅ 关闭 `221bc5b9a`；复跑改为 `echo 'fn main( { bad' \| ./target/debug/nt-verifier --lang rust`（应得 FAIL + 真实行号） |
| ~~**E3-P3** 生产接线~~ | 同上 | ✅ 关闭 `221bc5b9a`；复跑 `nt-crystal-smelter --verify --verify-timeout-secs 20 ...` |
| **E2 续** | — | ⏳ 唯一未闭：待具体编排源 URL（属外部输入缺失，非代码缺陷） |
| **G3 守护** | `bash plugins/scripts/check-feature-gates.sh --quick` | ✅ 已纳入；本窗又实证抓到假象 ④ ⇒ **门有效，红在提交前没跑** |

## 4. 提交

- `4badd69f4` ui-direction 孤儿补齐（8 文件完整入库；`SKILL.md` 净增 2 行为
  我方接线，其余 7 文件与 `8810b0dc2` 逐字相同）。
- 本窗零新增 `.rs` 改动（E3-P1 已在 `7641106e5`）；本件台账随本批提交。
- **2026-10-15 续做**：`c04afcb5d`（E4 DPO）· `221bc5b9a`（E3-P2/P3 执行面
  ＋生产接线 ＋ 顺修 `tests/full_pipeline.rs` stale import）· 本件台账更新。

## 5. 收工自查

- [x] 七格 feature-gates PASS（2026-10-14 首跑、2026-10-15 修缺陷后复跑，
      两次均实测，非沿用旧值）
- [x] 所有"绿"均附复跑命令与输出；所有"红"均写原因与复跑路径
- [x] 四个假象（旧二进制／瞬时 DNS／并行共享 tempdir／主干潜伏 stale import）
      如实纠正，不掩盖
- [x] 孤儿补齐前逐文件 diff 已提交版本，零夹带
- [x] 他窗中间态文件全程只读同步入验证树，未改一字
      （唯一样本 `tests/full_pipeline.rs` 是**已提交态缺陷**，取证见 §2.1-④）
