# skill+脚本插件化迁移路径（去 637 断链）

> 设计文档，非实施。基线：`PLUGIN-ARCH-2026-10-13.md`（架构）+
> `config/plugin-manifest.toml`（清单）+ 本窗实测。
> **核心结论：不直接搬。用「收敛字面量 → 门锁定 → 搬迁」三段式，
> 让 637 个引用先收敛到 <10 个收敛点，搬迁才安全。**

---

## 一、637 的构成（实测分类）

| 类 | 规模 | 搬了会怎样 | 例 |
|---|---|---|---|
| **已收敛** | 2 处 | 搬迁只改收敛点 | `nt_skills.rs:23 skills_dir()`、`nt_mind_skill_engine.rs:448 skills_dir()` |
| **未收敛硬路径** | ~10 处 | **搬迁必断**，必须先收敛 | 下表 |
| **文档注释** | ~600 处 | 不坏编译，但文档过期 | `/// skills/self-health/` 等 |
| **编译期硬编码** | **0** | —— | `include_str!/env!` 零命中（好消息） |

### 未收敛硬路径清单（逐一定点）

| # | 位置 | 字面量 | 改法 |
|---|---|---|---|
| H1 | `skill_loader.rs:349` | `PathBuf::from("skills")` | 改走 `skills_dir()` 收敛点 |
| H2 | `skill_loader.rs:531` | `format!("skills/{}", skill_name)` fallback | 同上 |
| H3 | `skill_loader.rs:784-785` | `format!("skills/{}", idx.file)` / `name` | 同上 |
| H4 | `check-layer-deps.sh:37` | `BASELINE="scripts/layer-deps-baseline.txt"` | 改走 `$NT_SCRIPTS_DIR`（见 §二） |
| H5 | `Makefile` + CI（6 文件） | `bash scripts/ops/...` 字面量 | 同上 |
| H6 | 脚本互调（79 .sh + 91 .py 内互相引用） | `scripts/...` 字面量 | 同上（分批，不一次性） |

> ⛔ H4–H6 不列全表（170 文件，列了就漂）。用 `nt_find.py` / `nt_locate.py`
> 现查。**指针守恒：本文只给定点方法，不存快照清单。**

---

## 二、收敛点设计（新增 <10 行，零行为变更）

### Rust 侧：复用已有 `skills_dir()`，不造新函数

`nt_skills.rs:23` 的 `skills_dir(data_dir)` 已是收敛核。H1–H3 改为调用它
（或等价的 `SkillLoader` 构造参数）。**不新增第二个收敛点**（两个收敛点
= 没有收敛点）。

### Shell/Python 侧：新增 `$NT_SCRIPTS_DIR`（默认 `scripts`）

```bash
# 每个引用 scripts/ 字面量的脚本头部加一行（共约 170 处，分批）：
: "${NT_SCRIPTS_DIR:=scripts}"
BASELINE="$NT_SCRIPTS_DIR/layer-deps-baseline.txt"
```

- 默认值 `scripts` ⇒ **零行为变更**，可逐个文件独立验证。
- Python 侧等价：`SCRIPTS_DIR = os.environ.get("NT_SCRIPTS_DIR", "scripts")`
 （放各文件头部，不新建共享模块——新建模块 = 新增依赖边，170 文件改 import 更危险）。
- ⛔ **不做「集中式路径注册表」**：那是第二份真源。本方案收敛点只有
  「环境变量默认值」这一处，语义极简。

---

## 三、三段式路线（每段可独立验收、可回滚）

### A段：收敛字面量（风险：低）

- [x] A1 ✅（2026-10-13）：H1–H3 改走 core 内 `WORKSPACE_SKILLS_DIR` 常量
      （`skill_loader.rs:19` 定义，357/540/794-795 三处调用；同一文件原子改）。
      注：未复用 neobot 侧 `skills_dir(data_dir)`——core 不能反向依赖 neobot
      （ADR 依赖方向），故收敛点落在 core 内部，两者正交。
      验收：`cargo check -p neotrix --lib` exit 0（skill_loader 零新增 warning）。
- [ ] A2：H4–H6 分批改 `$NT_SCRIPTS_DIR`（按目录分批：顶层门 → ops → probes，
      每批独立提交）。验收：改后立刻跑被改的门本身。
- [x] A3（Rust 侧）✅：`git grep 'PathBuf::from("skills")\|format!("skills/' -- '*.rs'`
      代码行 = **0 命中**（C6 门锁定，见 B1）。shell 侧待 A2。

### B段：门锁定（风险：零，纯新增）

- [x] B1 ✅（2026-10-13）：`check_plugin_manifest.py` 加 **C6**（`.rs` 代码行两种
      危险模式；`join("skills")` 另概念不碰；shell 侧是后续批次，边界如实声明）。
      定义行本身不含两种模式 ⇒ **无需白名单**（模式即判据，无例外即无漂移）。
- [x] B2 ✅：夹具E（受害文件 `probe_victim.rs`）+ 真树变异M4（工作树临时注入
      → 红 → 删除 → 绿，`git status` 确认零残留）。
- [x] B3 ✅：真树 `--strict` PASS 0/21；`--selftest` 五类全判红。
      附带修复门头 stale「三条」（实已 C1–C5）→ 改写为 C1–C6。

### C段：物理搬迁（风险：中，需专项窗口）

**前置**：A段 0 残留 + B段上线 + 他窗 `bin/*` 落定 + 干净检出验证。
- [ ] C1：`git mv skills plugins/skills` + `git mv scripts plugins/scripts`
      + 改收敛点默认值（Rust 1 处 + shell 默认值 1 处）。
- [ ] C2：全回归：`cargo check --all-targets` + 五族门全绿 + 元门 `--only` 全过。
- [ ] C3：文档注释批量改（~600 处，纯文本，不影响编译，单独提交）。
- [ ] C4：验收：干净检出（`git worktree add --detach HEAD`）从零构建+全门绿。

⛔ **C段任一步红 ⇒ 整段回滚**（`git mv` 回去 + 收敛点默认值改回），不带病推进。

---

## 四、为什么不是「直接搬」（637 的教训）

| 方案 | 改动面 | 风险 |
|---|---|---|
| 直接搬（阶2b） | 637 文件 + skill_loader + CI 全改 | 断链面不可控，他窗 WIP 必撞车 |
| **本方案（三段式）** | A段 ~180 文件（机械改默认值）+ B段 1 个门 + C段 2 条 `git mv` | 每段独立验证；C段只剩 2 条命令 + 2 处默认值 |

关键差异：**A段改的是「字面量→变量」（语义不变），C段改的是「变量默认值」
（单点）**。直接搬是把 637 个语义变更堆在一次提交里——这正是本仓
`LESSONS-2026-10-12` L8「迁移 ≠ 改路径」警告的形态。

---

## 五、与现有决策的关系

- **沿用**：`DIR-REMEDY` §四 P0「不搬文件、显式化归属」+ `PLUGIN-ARCH` facade 归位。
- **不冲突**：P0 的 manifest/registry 是「逻辑清单」；本文是「物理搬迁的安全路径」。
  两者正交——逻辑清单无论搬不搬都有用。
- **指针守恒**：本文不定点 170 个 shell 引用（用工具现查）；只定点 3 处 Rust
  硬路径（改动点必须精确）。
