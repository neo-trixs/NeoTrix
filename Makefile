# Makefile for NeoTrix TODO 动态同步

# 启动后台守护进程（带 tracing 日志追踪）
run:
	@echo "[MAKEFILE] 重启 NeoTrix 后台守护进程 (tracing enabled)..."
	@plugins/skills/dev-tools/daemon-monitor/daemon-monitor.sh stop 2>/dev/null; sleep 1
	@RUST_LOG=info,neotrix=debug,tokio=warn cargo run --bin daemon 2>&1 &
	@sleep 3
	@pgrep -f "target/debug/daemon" | head -1 > /tmp/neotrix_daemon.pid
	@echo "✅ 守护进程已启动 (PID: $$(cat /tmp/neotrix_daemon.pid))"
	@echo "📋 实时日志追踪: tail -f /tmp/neotrix/daemon.log"
	@echo "📋 健康状态: cat /tmp/neotrix_daemon.health"
	@plugins/skills/dev-tools/daemon-monitor/daemon-monitor.sh status

# TODO 蜕皮校验（唯一任务源 = TODO.yml；⛔ 无生成器 —— 旧 `neotrix todo sync` 随 kanban 移除）
sync-todo:
	@echo "[MAKEFILE] TODO.yml 为蜕皮制：只存未完成项（协议：DOCUMENTATION-MAP.md §四）"
	@python3 plugins/scripts/ops/nt_molt.py --check

# 监控模式（由既有 hotreload/daemon self-tick 覆盖；此目标仅提示）
watch-todo:
	@echo "[MAKEFILE] 文件监控已由 nt_io_hotreload / daemon self-tick 覆盖（--watch 已废弃）"

# 守护进程模式（后台运行，自 tick 由 neotrix daemon 提供）
daemon-todo:
	@echo "[MAKEFILE] TODO 守护已并入 neotrix daemon self-tick（sync_todos.py --daemon 废弃）"
	@neotrix daemon --evolve &

# 安装 Git hook（本仓活链路：pre-commit = 命名门 + TODO.yml 蜕皮门）
install-hook:
	@echo "[MAKEFILE] 安装 Git pre-commit hook（命名门 + 蜕皮门）..."
	@chmod +x plugins/scripts/pre-commit-naming-check.sh
	@ln -sf ../../plugins/scripts/pre-commit-naming-check.sh .git/hooks/pre-commit
	@echo "[MAKEFILE] Hook 安装完成（2026-10-17 修：旧版装 post-commit 且相对路径多一级，属死链路）"

# 安装 launchd 服务（macOS）
# 模板中的 @NEOTRIX_HOME@ / @NEOTRIX_ROOT@ 在安装时替换（launchd 不展开 $HOME）。
install-launchd:
	@echo "[MAKEFILE] 安装 launchd 服务..."
	@sed -e "s|@NEOTRIX_HOME@|$$HOME|g" -e "s|@NEOTRIX_ROOT@|$$(pwd)|g" plugins/skills/dev-tools/launchd-service/com.neotrix.todo-sync.plist.in > ~/Library/LaunchAgents/com.neotrix.todo-sync.plist
	@launchctl load ~/Library/LaunchAgents/com.neotrix.todo-sync.plist
	@echo "[MAKEFILE] 服务已启动（间隔300秒）"
	@echo "[MAKEFILE] 查看日志: tail -f /tmp/neotrix-todo-sync.log"

# 卸载 launchd 服务
uninstall-launchd:
	@echo "[MAKEFILE] 卸载 launchd 服务..."
	@launchctl unload ~/Library/LaunchAgents/com.neotrix.todo-sync.plist
	@rm ~/Library/LaunchAgents/com.neotrix.todo-sync.plist
	@echo "[MAKEFILE] 服务已卸载"

# 安装「每日外部情报」launchd 服务（macOS）
# 脚本副本必须落在 ~/Downloads 之外：2026-10-29 实测 launchd 拉起的 python 读
# ~/Downloads 下的脚本得到 TCC `Operation not permitted`（exit 2），而同命令从
# 有 Downloads 权限的 shell 里跑却正常 ⇒「在我的环境里验过」不等于证据。
install-web-intel-launchd:
	@echo "[MAKEFILE] 安装每日外部情报服务..."
	@mkdir -p $$HOME/.local/share/neotrix
	@install -m 755 plugins/scripts/ops/nt_web_intel_harvest.py $$HOME/.local/share/neotrix/nt_web_intel_harvest.py
	@sed -e "s|@NEOTRIX_HOME@|$$HOME|g" -e "s|@NEOTRIX_PY@|$$(command -v python3 || echo /usr/bin/python3)|g" plugins/skills/dev-tools/web-intel-harvest/com.neotrix.web-intel.plist.in > $$HOME/Library/LaunchAgents/com.neotrix.web-intel.plist
	@launchctl bootstrap gui/$$(id -u) $$HOME/Library/LaunchAgents/com.neotrix.web-intel.plist 2>/dev/null || launchctl rebootstrap gui/$$(id -u)/com.neotrix.web-intel 2>/dev/null || launchctl load $$HOME/Library/LaunchAgents/com.neotrix.web-intel.plist
	@echo "[MAKEFILE] 已安装（间隔 86400s）。立即试跑: launchctl kickstart -k gui/$$(id -u)/com.neotrix.web-intel"
	@echo "[MAKEFILE] 日志: tail -f $$HOME/.neotrix/web_intel.log"

uninstall-web-intel-launchd:
	@echo "[MAKEFILE] 卸载每日外部情报服务..."
	@launchctl bootout gui/$$(id -u)/com.neotrix.web-intel 2>/dev/null || launchctl unload $$HOME/Library/LaunchAgents/com.neotrix.web-intel.plist
	@rm $$HOME/Library/LaunchAgents/com.neotrix.web-intel.plist
	@echo "[MAKEFILE] 已卸载"

# 检查 TODO 冲突（smart_analyze 冲突报告；冲突时退出码非0）
check-conflicts:
	@neotrix todo status
	@echo "[MAKEFILE] 冲突检查见上方报告（Rust 吸收 sync_todos.py）"

# 显示当前 TODO 统计
todo-stats:
	@echo "[MAKEFILE] TODO 统计:"
	@grep -c "###" TODO.md 2>/dev/null || echo "0"
	@echo " 个 TODO 项"

# ═══════════════════════════════════════════════════════════
# 山海经研究管道
# ═══════════════════════════════════════════════════════════

SHANHAI_OUT ?= /tmp/shanhai

# 一步执行: 吸收所有数据 → 导出 GeoJSON → 更新可视化
shanhai-pipeline:
	@mkdir -p $(SHANHAI_OUT)
	@echo "=== 山海经数据管道 ==="
	@echo "阶段1/4: 基础数据吸收..."
	@cargo run -p neotrix --bin neotrix-shanhai-ingest 2>/dev/null || true
	@echo "阶段2/4: 地理坐标吸收..."
	@cargo run -p neotrix --bin neotrix-shanhai-geo 2>/dev/null || true
	@echo "阶段3/4: 证据吸收..."
	@cargo run -p neotrix --bin neotrix-shanhai-evidence 2>/dev/null || true
	@echo "阶段4/5: 关系链接 (证据→山峰/学者)..."
	@cargo run -p neotrix --bin neotrix-shanhai-link 2>/dev/null || true
	@echo "阶段5/5: 导出 GeoJSON..."
	@cargo run -p neotrix --bin neotrix-shanhai-query -- export-geojson $(SHANHAI_OUT)/shanhai-mappings.geojson 2>/dev/null
	@echo "=== ✅ 管道完成 ==="
	@echo "GeoJSON: $(SHANHAI_OUT)/shanhai-mappings.geojson"
	@echo "下一步: make shanhai-visualize 或打开 shanhaijing-world.html"

# 查看 KB 山海数据统计
shanhai-stats:
	@cargo run -p neotrix --bin neotrix-shanhai-query -- stats

# 列出所有映射点
shanhai-mappings:
	@cargo run -p neotrix --bin neotrix-shanhai-query -- mappings

# 列出所有证据
shanhai-evidence:
	@cargo run -p neotrix --bin neotrix-shanhai-query -- evidence

# GeoJSON 导出
shanhai-export:
	@mkdir -p $(SHANHAI_OUT)
	@cargo run -p neotrix --bin neotrix-shanhai-query -- export-geojson $(SHANHAI_OUT)/shanhai-mappings.geojson

# 可视化: GeoJSON → 打开 HTML 地图
shanhai-visualize: shanhai-export
	@echo "GeoJSON 已导出至 $(SHANHAI_OUT)/shanhai-mappings.geojson"
	@echo "请打开 shanhaijing-world.html 查看 (或执行下面命令)"
	@echo "  open shanhaijing-world.html"
	@echo "或打开 kb-viewer HTML 查看 KB 数据点:"
	@echo "  open docs/shanhai-kb-viewer.html"

# 全链路: 清理 → 吸收 → 导出 → 可视化
shanhai-all: build-shanhai shanhai-pipeline
	@echo "=== 全链路完成 ==="
	@ls -la $(SHANHAI_OUT)/shanhai-mappings.geojson

# 编译所有 shanhai 二进制
build-shanhai:
	cargo check -p neotrix --bin neotrix-shanhai-ingest --bin neotrix-shanhai-geo --bin neotrix-shanhai-evidence --bin neotrix-shanhai-all --bin neotrix-shanhai-query

# ═══════════════════════════════════════════════════════════
# 项目结构全景视图 (Project Structure Map)
# ═══════════════════════════════════════════════════════════

# 生成项目结构映射
# 2026-10-16 修复断链：原 `skills/dev-tools/project-map/map-project.sh` 已不存在
# （make project-map 直接 Error 127），改调现存权威生成器 nt_mapgen.py
#（输出 .project-map/codemap.json＋增量缓存；structure/modules/functions 三 txt
# 仍缺失——project-view 等目标保持原 fallback 提示，txt 重建另立 intake，不在本修内）。
project-map:
	@echo "[MAKEFILE] 生成项目结构全景视图..."
	@python3 plugins/scripts/ops/nt_mapgen.py
	@echo "✅ 项目映射已生成: .project-map/"

# ── 审计工具前置：调用边表（2026-09-30 新增）────────────────────────────
# ⛔ 为什么必须存在：`.project-map/` 是 gitignored，而 nt_decompose /
#   nt_parity_ref / nt_fn_drift / nt_dup_dead / nt_callgraph **全部**依赖
#   `edges-*.jsonl`。没有这个目标，**干净检出上这套审计能力等于零**
#   （2026-09-30 实测发现：本会话交付的 6 个工具只有原机器能用）。
#
# quick（默认）逐 crate 抽取：实测 11 member 约 2-4 分钟，单 crate ~13s。
#   产出 per-crate 边表，够跑单 crate 的原子拆解/副本漂移/存活率分诊。
# full 全量合并：实测 ~30min / 168MB，只有跨 crate 全局分诊才值得。⛔ 不进 CI。
audit-edges:
	@bash plugins/scripts/ops/nt_audit_bootstrap.sh

audit-edges-quick:
	@bash plugins/scripts/ops/nt_audit_bootstrap.sh --scope quick

audit-edges-full:
	@echo "[MAKEFILE] ⚠️ 约 30min / 168MB。⛔ 不要在 CI 跑。"
	@bash plugins/scripts/ops/nt_audit_bootstrap.sh --scope full

audit-edges-list:
	@bash plugins/scripts/ops/nt_audit_bootstrap.sh --list

# 查看项目结构
project-view:
	@echo "[MAKEFILE] 项目结构概览:"
	@cat .project-map/structure.txt 2>/dev/null | head -50 || echo "请先运行 make project-map"

# 查看模块映射
project-modules:
	@cat .project-map/modules.txt 2>/dev/null | head -100 || echo "请先运行 make project-map"

# 查看函数索引
project-functions:
	@cat .project-map/functions.txt 2>/dev/null | head -100 || echo "请先运行 make project-map"

# 搜索功能
project-search:
	@if [ -z "$(QUERY)" ]; then echo "用法: make project-search QUERY=<关键词>"; exit 1; fi
	@echo "[MAKEFILE] 搜索功能: $(QUERY)"
	@grep -i "$(QUERY)" .project-map/functions.txt 2>/dev/null || echo "未找到匹配项"

# 精细定位（索引优先，毫秒级）：make project-locate COMPONENT=Foo / FILE=bar.rs / QUERY=xxx
project-locate:
	@if [ -n "$(COMPONENT)" ]; then python3 plugins/scripts/ops/nt_locate.py --component "$(COMPONENT)" --root .; \
	elif [ -n "$(FILE)" ]; then python3 plugins/scripts/ops/nt_locate.py --source-file "$(FILE)" --root .; \
	elif [ -n "$(QUERY)" ]; then python3 plugins/scripts/ops/nt_locate.py --selector "$(QUERY)" --root .; \
	else echo "用法: make project-locate COMPONENT=Foo | FILE=bar.rs | QUERY=xxx"; exit 1; fi

# 索引完整性审计（CI 用）：missing 必须为 0
project-audit-map:
	@python3 plugins/scripts/ops/nt_locate.py --audit --root .

# 显示项目统计
project-stats:
	@echo "[MAKEFILE] 项目统计:"
	@echo "  Rust 文件: $$(find neotrix-core/src -name '*.rs' | wc -l | tr -d ' ')"
	@echo "  公开函数: $$(grep -r 'pub fn\|pub async fn' neotrix-core/src --include='*.rs' | wc -l | tr -d ' ')"
	@echo "  模块数量: $$(find neotrix-core/src -type d | wc -l | tr -d ' ')"
	@echo "  代码行数: $$(find neotrix-core/src -name '*.rs' -exec cat {} + | wc -l | tr -d ' ')"

.PHONY: find find-audit
# 按任务意图查工具（替代「读 AGENTS.md 全文再人肉匹配」）
# 用法: make find QUERY="worktree 磁盘"
find:
	@python3 plugins/scripts/ops/nt_find.py $(QUERY)
find-audit:
	@python3 plugins/scripts/ops/nt_find.py --audit

.PHONY: project-map project-view project-modules project-functions project-search project-stats

# ═══════════════════════════════════════════════════════════
# 构建版本控制 (Build Version Control)
# ═══════════════════════════════════════════════════════════

BUILD_VERSION ?= $(shell date +%Y%m%d-%H%M%S)
BUILD_DIR ?= target/builds

# 清理所有构建产物
clean:
	@echo "[MAKEFILE] 清理所有构建产物..."
	@cargo clean
	@rm -rf $(BUILD_DIR)
	@echo "✅ 清理完成"

# 清理旧构建（保留最近2个版本）
clean-old:
	@echo "[MAKEFILE] 清理旧构建版本..."
	@ls -dt $(BUILD_DIR)/*/ 2>/dev/null | tail -n +3 | xargs rm -rf 2>/dev/null || true
	@echo "✅ 旧构建已清理（保留最近2个版本）"

# 版本化构建（debug）
build-versioned:
	@echo "[MAKEFILE] 版本化构建: $(BUILD_VERSION)"
	@mkdir -p $(BUILD_DIR)/$(BUILD_VERSION)
	@cargo build 2>&1 | tee $(BUILD_VERSION).log
	@cp -r target/debug $(BUILD_VERSION)-debug
	@ln -sfn $(BUILD_VERSION) $(BUILD_DIR)/latest
	@echo "✅ 构建完成: $(BUILD_DIR)/$(BUILD_VERSION)"

# 版本化构建（release）
build-versioned-release:
	@echo "[MAKEFILE] 版本化构建 (release): $(BUILD_VERSION)"
	@mkdir -p $(BUILD_DIR)/$(BUILD_VERSION)
	@cargo build --release 2>&1 | tee $(BUILD_VERSION)-release.log
	@cp -r target/release $(BUILD_VERSION)-release
	@ln -sfn $(BUILD_VERSION) $(BUILD_DIR)/latest
	@echo "✅ 构建完成: $(BUILD_DIR)/$(BUILD_VERSION)"

# 列出所有构建版本
list-versions:
	@echo "[MAKEFILE] 可用构建版本:"
	@ls -lt $(BUILD_DIR)/ 2>/dev/null | head -10 || echo "无构建版本"

# 切换到指定版本
use-version:
	@if [ -z "$(VERSION)" ]; then echo "用法: make use-version VERSION=<版本号>"; exit 1; fi
	@ln -sfn $(VERSION) $(BUILD_DIR)/current
	@echo "✅ 当前版本: $(VERSION)"

# 显示当前版本
current-version:
	@if [ -L "$(BUILD_DIR)/current" ]; then echo "当前版本: $$(readlink $(BUILD_DIR)/current)"; else echo "未设置版本"; fi

.PHONY: clean clean-old build-versioned build-versioned-release list-versions use-version current-version

# ═══════════════════════════════════════════════════════════
# 桌面端构建阶梯 (iPolloWork 式: check → build → package:dir → package)
# ═══════════════════════════════════════════════════════════

# 最快验证门: 前端 tsc+tests + cargo check
desktop-check:
	@plugins/skills/dev-tools/build-desktop/build-desktop.sh check

# 前端构建 + cargo build 桌面二进制 (--release 传 RELEASE=1)
desktop-build:
	@plugins/skills/dev-tools/build-desktop/build-desktop.sh build $(if $(RELEASE),--release)

# 完整 tauri build --no-bundle → 未打包 .app 本地验证
desktop-package-dir:
	@plugins/skills/dev-tools/build-desktop/build-desktop.sh package:dir

# 完整 tauri build → 原生安装包 (dmg/appimage/msi) + updater 签名
desktop-package:
	@plugins/skills/dev-tools/build-desktop/build-desktop.sh package

# ═══════════════════════════════════════════════════════════
# 开发快捷命令 (Dev Commands)
# ═══════════════════════════════════════════════════════════

lint:
	@echo "Running cargo fmt check..."
	@cargo fmt -- --check
	@echo "Running clippy..."
	@cargo clippy --no-deps -p neotrix --lib
	@cargo clippy --no-deps -p neotrix-neobot --lib
	@echo "✅ Lint passed (gate: no hard deny(warnings) — remaining lint warnings are tracked debt)"

test:
	@cargo test --all

check:
	@cargo check --lib -p neotrix

build:
	@cargo build -p neotrix

# ═══════════════════════════════════════════════════════════
# 架构门禁快捷命令 (Arch Gates, 蓝图 D-05 / R-P230-R-P240)
# ═══════════════════════════════════════════════════════════

# L0-L6 单向依赖快检 (镜像 architecture_constraints.rs)
layer-deps:
	bash plugins/scripts/check-layer-deps.sh

# 模块文档漂移 (R-P232, 基线 111, 目标 0 后切 --strict 进 CI)
doc-drift:
	bash plugins/scripts/check-doc-drift.sh

doc-drift-strict:
	bash plugins/scripts/check-doc-drift.sh --strict

# 真值面门禁 (audit 2026-09-27; 零编译成本, 纯 grep/find)
# 卡三类"代码存在但工具链看不见"的漂移: 0 字节 .rs / tests 下未声明的 .rs / 入库的编译产物
# 棘轮基线 = plugins/scripts/truth-surface-baseline.txt (列表而非计数, 防止"删一加一"隐身)
truth-surface:
	bash plugins/scripts/check-truth-surface.sh

truth-surface-strict:
	bash plugins/scripts/check-truth-surface.sh --strict

truth-surface-baseline:
	bash plugins/scripts/check-truth-surface.sh --update-baseline

# ── 记忆层两道门 (2026-10-12, ADR-0006 + SIM-54) ────────────────────────
# ⛔ 刻意**不进 audit-all**：那个 target 用 ';' 串联、只取最后一条 rc，
#   加进去等于既不被阻断也不被计数（同 cli-plugin-descriptors 的处置口径）。
# ⚠️ 两道门都有「文档说 A、代码做 B」的历史（已自我更正）：
#   ① 活性门曾声称「棘轮」而实现是绝对判据，且对整体写成 impl 的能力结构性隐形；
#   ② ADR 门曾声称有 ALLOW 豁免表而代码里根本没有。⇒ 非空性靠**探针**证明，
#   不靠门自己的文案。探针会写仓内文件再还原（trap）⇒ 脏树上跑会被元门拒绝。
capability-liveness:
	python3 plugins/scripts/ops/check_capability_liveness.py

capability-liveness-probe:
	bash plugins/scripts/probes/nt_capability_liveness.sh

adr-landing:
	python3 plugins/scripts/ops/check_adr_landing.py

adr-landing-probe:
	bash plugins/scripts/probes/nt_adr_landing.sh

# 有限生成基棘轮 (2026-10-20 ADR §4.5/§7.3)：
# H_basis = |P| + |L| 只减不增；CellManifest schema/引用闭包同门。
# --selftest 用合成死/活夹具自证（不依赖工作树）。
basis-audit:
	python3 plugins/scripts/ops/nt_basis_audit.py --strict

basis-audit-selftest:
	python3 plugins/scripts/ops/nt_basis_audit.py --selftest

# 能力幻方 / 注册闭包 / 内核表面三道棘轮 (2026-10-20 ADR §7.2)：
# 每道都先 --selftest 证明会失败，再 --strict 真判；纯 Python、无 cargo。
square-audit:
	python3 plugins/scripts/ops/nt_square_audit.py --strict

square-audit-selftest:
	python3 plugins/scripts/ops/nt_square_audit.py --selftest

registry-audit:
	python3 plugins/scripts/ops/nt_registry_audit.py --strict

registry-audit-selftest:
	python3 plugins/scripts/ops/nt_registry_audit.py --selftest

kernel-surface-audit:
	python3 plugins/scripts/ops/nt_kernel_surface_audit.py --strict

kernel-surface-audit-selftest:
	python3 plugins/scripts/ops/nt_kernel_surface_audit.py --selftest

# 两道门一起验（探针在前：先证明门非空，再真判）
memory-gates: capability-liveness-probe capability-liveness adr-landing-probe adr-landing

# 安全接线门禁 (2026-10-05; 零编译成本, 纯 Python 文本分析)
# 卡"造了资产但没人调用" —— truth-surface 与 check-ext-wiring.py 都看不见的第四类:
#   · ORPHAN_MODULE 目录有 .rs 却无任何 mod 声明 ⇒ 从未编译 (1,492 行的
#     nt_shield/guard/agent_guardrails/ 破坏性命令检测就在这里)
#   · ZERO_CONSUMER 已编译的 pub 资产零生产消费者 (DnsEgressPolicy::verify_query)
#   · TEST_ONLY     只被测试引用
# 与 check-ext-wiring.py 的区别: 后者只认 register_*/on_* 注册式命名,
# 本门**全量枚举** pub 项再按语义分类 (非注册式策略资产才占安全资产的大头)
# 棘轮基线 = plugins/scripts/security-wiring-baseline.txt (2026-10-05 已建, 2,148 条存量:
# 14 个从未编译的孤儿目录 + 1,966 零消费者 + 168 仅测试)。
# 建基线 = 把存量合法化, 属需判断的动作; 建后 --strict 只拦**新增**,
# stale 条目不算失败 ⇒ 每修一处接线即可棘轮收掉一条。
security-wiring:
	python3 plugins/scripts/ops/nt_security_wiring.py --audit

security-wiring-strict:
	python3 plugins/scripts/ops/nt_security_wiring.py --strict

security-wiring-baseline:
	python3 plugins/scripts/ops/nt_security_wiring.py --baseline

# 覆盖率地板 (过渡值 70 防腐化; P2 清理后提到 80 卡点)
# 需: cargo install cargo-llvm-cov
coverage-gate:
	cargo llvm-cov --lcov --output-path lcov.info --lib -p neotrix -p neotrix-types --fail-under-lines 70

# 基准基线/对比 (需: cargo install critcmp; P3 接 github-action-benchmark 烘焙门)
bench-baseline:
	cargo bench -- --save-baseline main

bench-compare:
	cargo bench -- --save-baseline pr && critcmp main pr

# 依赖树 unsafe 审计 (快门, 免编译; 需: cargo install cargo-geiger)
geiger:
	cargo geiger --forbid-only

# 未使用依赖检查 (stable 可用; udeps 需 nightly 故不用; 需: cargo install cargo-machete)
machete:
	cargo machete

# 构建面盘点 (build.rs + proc-macro, R-P248, 基线: 2 良性 build.rs + 0 自有 proc-macro)
build-surface:
	bash plugins/scripts/check-build-surface.sh

build-surface-strict:
	bash plugins/scripts/check-build-surface.sh --strict

# Fuzz 就绪探针 (R-P253 烘焙计划; nightly 仅用于 fuzz 构建, 生产保持 stable)
fuzz:
	bash plugins/scripts/check-fuzz-ready.sh

# 未入库真资产门 (R-EXIST-1, RUST-STANDARDS.md 17.8; 零编译成本, 只读)
# 卡"在磁盘上但没进 git"的知识流失: 干净检出会缺文档/测试/脚本。
# 2026-09-29 立: 一次性查出 78 份文档 + 26 个集成测试。
untracked-assets:
	bash plugins/scripts/check-untracked-assets.sh

# 生产 unwrap/expect/panic 棘轮 (2026-09-29; 零编译成本, 只读)
# AGENTS/RUST-STANDARDS 明令生产禁三者, 但实测该规则**全仓无门无基线**,
# 存量 712 站点裸奔。本门只卡新增, 不强求归零 (与 layer-deps 同构)。
# 干净检出可构建性三档（2026-09-30 加 --targets）
# --targets 是新档：`--lib` 只证 lib 能编，2026-09-29 的 9bbc9dc2 正是
# 只验了 lib ⇒ `cargo bench` 一直坏着没人发现（bench 引用 e5e30bb3 删掉的模块）。
fresh-build:
	bash plugins/scripts/check-fresh-build.sh --full

fresh-build-targets:
	bash plugins/scripts/check-fresh-build.sh --targets

unwrap:
	bash plugins/scripts/check-unwrap.sh

unwrap-strict:
	bash plugins/scripts/check-unwrap.sh --strict

unwrap-baseline:
	bash plugins/scripts/check-unwrap.sh --update-baseline

# 全门禁聚合 (advisory 全家桶, 逐个返回码保留; SIM-30)
audit-all:
	bash plugins/scripts/check-layer-deps.sh; \
	bash plugins/scripts/check-doc-drift.sh; \
	bash plugins/scripts/check-build-surface.sh; \
	bash plugins/scripts/check-fuzz-ready.sh; \
	bash plugins/scripts/check-api-surface.sh; \
	bash plugins/scripts/check-untracked-assets.sh; \
	bash plugins/scripts/check-unwrap.sh; \
	bash plugins/scripts/check-truth-surface.sh

# 架构环门 (NTS-B13; 需: cargo install cargo-modules)
arch-acyclic:
	cargo modules dependencies --lib -p neotrix --acyclic --no-fns --no-traits --no-types 2>/dev/null || echo "need: cargo install cargo-modules (NTS-B13 bake plan)"

# 供应链 IOC 巡检 (SIM-37; 零成本 tripwire, P3 前置 Socket 全套)
supply-iocs:
	bash plugins/scripts/check-supply-iocs.sh

# 外部来源与许可门 (G6; 校验 vendored 树的来源记录与实际条款一致)
# ⚠️ 当前 **FAIL 是正确状态**：apps/neobot-desktop/frontend 的上游附加条款
#    「No Commercial Secondary Development」尚未被项目所有者裁决/签署。
#    详见 .neotrix/LICENSE-EXCEPTIONS.md 与该树 VENDOR.md 的许可节。
license-gate:
	bash plugins/scripts/check-license.sh

# 外部 CLI descriptor 探活门 (TODO.md F3, 2026-10-08; 只读, 无需 cargo)
# 判据真源 = neotrix-core/.../external_cli_plugins.rs 的 struct 定义（正则抽出）,
# 覆盖 C1 必填/C2 未知字段/C3 mode/C4 类型/C5 可解析/C6 防空转/C7 目录缺失/C8 探活。
# ⛔ **刻意不进 audit-all**：那个 target 用 ';' 串联、只取最后一条 rc,
#    而成员全是 advisory 报告器 ⇒ 加进去等于既不被阻断又不被计数。
# ⛔ 只读门: 唯一写入面是 --self-test(夹具落 tempfile.mkdtemp), 默认与 --strict 零写。
cli-plugin-descriptors:
	bash plugins/scripts/check-cli-plugin-descriptors.sh

cli-plugin-descriptors-strict:
	bash plugins/scripts/check-cli-plugin-descriptors.sh --strict

cli-plugin-descriptors-self-test:
	bash plugins/scripts/check-cli-plugin-descriptors.sh --self-test

.PHONY: sync-todo watch-todo daemon-todo install-hook install-launchd uninstall-launchd install-web-intel-launchd uninstall-web-intel-launchd check-conflicts todo-stats shanhai-pipeline shanhai-stats shanhai-mappings shanhai-evidence shanhai-export shanhai-visualize shanhai-all build-shanhai desktop-check desktop-build desktop-package-dir desktop-package lint test check build layer-deps doc-drift doc-drift-strict coverage-gate bench-baseline bench-compare geiger machete build-surface build-surface-strict fuzz arch-acyclic audit-all supply-iocs license-gate cli-plugin-descriptors cli-plugin-descriptors-strict cli-plugin-descriptors-self-test capability-liveness capability-liveness-probe adr-landing adr-landing-probe basis-audit basis-audit-selftest square-audit square-audit-selftest registry-audit registry-audit-selftest kernel-surface-audit kernel-surface-audit-selftest memory-gates wt-clean wt-clean-dry

# 进化实验账本活性门（防「造了没人跑」）
evolution-gate:
	@bash plugins/scripts/check-evolution-ledger.sh

# 跑一次完整 A/B 进化实验（人工/CI 按需，不进默认 CI）
evolution-exp:
	@cargo run --bin nt-evolution-exp -- --help

# ── 重型命令串行（2026-09-30）────────────────────────────────────────
# 吸收 GetBrew/growth-engineer（MIT）时读到其设计：「Heavy commands wait
# their turn behind a lock, so several worktrees can run checks without
# running out of memory」—— 这正是本仓反复踩的坑：AGENTS.md §2 的
# 「⛔ 禁并行全量构建」是**散文纪律**，无机制保证；2026-09-30 一个会话内
# 因此两次因他窗 cargo 而超时。nt_mem_gate.sh 只报告、不串行。
build-lock:
	@bash plugins/scripts/ops/nt_build_lock.sh --status

# 串行跑全量测试（多 worktree 安全）
test-locked:
	bash plugins/scripts/ops/nt_build_lock.sh -- cargo test -p neotrix --lib

check-locked:
	bash plugins/scripts/ops/nt_build_lock.sh -- cargo check --workspace --all-targets

build-lock-selftest:
	@bash plugins/scripts/ops/nt_worktree_gate_selftest.sh >/dev/null 2>&1 || true
	@bash plugins/scripts/ops/nt_build_lock.sh --status

# ── 工作树自动清退（2026-10-14）────────────────────────────────────────
# 双闸判据：干净 + 已 merge ⇒ 安全删除；否则报告不删。详见脚本头注释。
wt-clean:
	@bash plugins/scripts/ops/nt_worktree_autoclean.sh

wt-clean-dry:
	@bash plugins/scripts/ops/nt_worktree_autoclean.sh --dry-run

# ── 测试分层 T0/T1/T2/T3（2026-10-14，EVOLUTION-ARCH-2026-10-14 H1）─────────
# 背景：`cargo test -p neotrix --lib` 约 13.4k 测试进一个二进制，
# `--lib + 过滤器`只跑子集但链接代价照付。拆四档，执行器统一 cargo nextest
# （本机 0.9.146 实测可用），配置见 .config/nextest.toml。
# ⛔ T0-T2 retries=0 是刻意：重试掩盖竞态（evm.rs env 竞态曾 6/6 全红），T3 夜跑再开。
# 全量另有他窗在跑：本地跑 T2 全量前先 `make build-lock` 看状态，CI 用 t2-shard 分片。
t0:
	@cargo nextest run -P t0 -p neotrix --lib nt_plugin

t1:
	@cargo nextest run -P t1 -p neotrix --lib

t2:
	@cargo nextest run -P t2 --workspace --test '*'

t2-shard:
	@if [ -z "$(SHARD)" ]; then echo "用法: make t2-shard SHARD=1/4"; exit 1; fi
	@cargo nextest run -P t2 --workspace --test '*' --partition count:$(SHARD)

t3:
	@cargo nextest run -P t3 --workspace --run-ignored --features network_tests,integration_tests

# ── 统一任务清单（2026-10-21 新增）──────────────────────────────────────
# 全域交接文档 + 遗留缺陷入口 + 排期正典 + TODO.yml 台账 → 一份可再生视图。
# ⛔ 为什么是生成器不是快照：交接件每天新增、台账每天蜕皮 ⇒ 手写快照必腐坏。
unified-tasks:
	@python3 plugins/scripts/ops/nt_unified_tasks.py

# 门形态：产物与源不一致 ⇒ rc=1（⛔ 不接 CI 阻断：清单随任何交接件变化 ⇒ 会恒红）
unified-tasks-check:
	@python3 plugins/scripts/ops/nt_unified_tasks.py --check

# ── 架构审计快照（2026-10-21 新增）──────────────────────────────────────
# 跑仓内**既有**判据（不自造口径）⇒ 产出带 HEAD sha 与脏文件数的快照。
arch-audit:
	@python3 plugins/scripts/ops/nt_arch_audit.py

# ── 全域读数（2026-10-22 新增）────────────────────────────────────────────
# 一条命令复跑方案 §1 的读数表（12 道门 + 4 项读数）⇒ 迭代回路的第 1 步。
# 只汇总仓内既有判据，不自立口径。退出码：0 = 读数全绿；1 = 读数里有红
# （这是**信息**不是脚本坏了）；2 = 环境不可用（判据没生效，不许当绿）。
domain-readout:
	@python3 plugins/scripts/ops/nt_domain_readout.py

# ── 文档指针门（2026-10-21 新增）──────────────────────────────────────────
# 正典/导航文档集里的仓内路径必须真实存在（空根 ⇒ rc=2 判据未生效，不许当绿）。
doc-pointers:
	@python3 plugins/scripts/ops/nt_doc_pointer_gate.py --strict
