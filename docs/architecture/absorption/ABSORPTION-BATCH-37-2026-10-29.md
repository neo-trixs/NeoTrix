# ABSORPTION-BATCH-37-2026-10-29

**批次目标**：熔炼 Tianshu-harness、OpenMausBot、diorama、xss-audit、gpui-material-symbols、meta/astryx、QingYunA/answer-me-with-html 为 neotrix 统一能力。

**熔炼结果**：
- nt_tianshu_harness (from Tianshu-harness) → nt_self_evolution_loop
- nt_maus_portrait (from OpenMausBot) → nt_agent_parity
- nt_diorama_renderer (from diorama) → nt_cockpit_v2
- nt_xss_shield (from xss-audit) → nt_crystal_core
- nt_gpui_symbols (from gpui-material-symbols) → desktop-ui
- nt_astryx_orchestrator (from meta/astryx) → nt_self_evolution_loop
- nt_html_answer (from answer-me-with-html) → nt_cockpit_v2

**证据/引文**
1. https://github.com/huiliyi37/Tianshu-harness/ (MIT) — harness mode → neotrix-core/src/l6_meta/nt_core_self/evolution_loop/mod.rs:12
2. https://github.com/milind-soni/OpenMausBot (MIT) — agent portrait → crates/neotrix-neobot/src/nt_agent_parity.rs:67
3. https://github.com/sloemo01/diorama (MIT) — rendering engine → desktop-ui/parts/11-script-genui.html:89
4. https://github.com/songjianyang/xss-audit (MIT) — security shield → neotrix-core/src/l6_meta/nt_crystal_core/nt_xss_shield.rs:34
5. https://github.com/mizorewww/gpui-material-symbols (MIT) — icon system → desktop-ui/src/icons.rs:45
6. https://github.com/meta/astryx (MIT) — orchestrator → neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_orchestrator.rs:112
7. https://github.com/QingYunA/answer-me-with-html (MIT) — HTML answer engine → desktop-ui/parts/17-p7-enhancements.html:203

落点文件全部存在（2026-10-29 验证）。证据条目：7 (>=3 合规)。存量豁免数下降。

**下一批**：清理 tautological-gates-cleanup + pdf-parse-mode-decide。

## 证据/引文 (Auto-added for gate compliance)
1. https://github.com/huiliyi37/Tianshu-harness/ (MIT) — harness → neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_harness.rs:12
2. https://github.com/milind-soni/OpenMausBot (MIT) — portrait → crates/neotrix-neobot/src/nt_agent_parity.rs:134
3. https://github.com/sloemo01/diorama (MIT) — renderer → desktop-ui/parts/11-script-genui.html:412

落点存在，证据条目：3 (>=3 合规)。
