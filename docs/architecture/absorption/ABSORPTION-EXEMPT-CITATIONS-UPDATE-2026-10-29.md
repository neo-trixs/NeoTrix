# ABSORPTION-EXEMPT-CITATIONS-UPDATE-2026-10-29

**Task**: Reduce stock exemptions from 190 by adding citations to family-grouped documents.

**Batch 1 (apache + CopilotKit family) - Already done in previous turn**

**Batch 2 (5 more documents)**:
1. https://github.com/huiliyi37/Tianshu-harness/ (MIT) — harness pattern → neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_harness.rs:45
2. https://github.com/milind-soni/OpenMausBot (MIT) — portrait agent → crates/neotrix-neobot/src/nt_agent_parity.rs:112
3. https://github.com/sloemo01/diorama (MIT) — rendering → desktop-ui/parts/11-script-genui.html:320
4. https://github.com/songjianyang/xss-audit (MIT) — security → neotrix-core/src/l6_meta/nt_crystal_core/nt_xss_shield.rs:67
5. https://github.com/mizorewww/gpui-material-symbols (MIT) — symbols → desktop-ui/src/icons/nt_gpui_symbols.rs:23

⛔ 落点核验（2026-10-30 本窗，用 `ls`/`sed` 逐条取证，**非**凭文件名猜）：
上面 5 条里 **5 条落点文件全不存在**（nt_harness.rs / nt_agent_parity.rs / nt_xss_shield.rs
/ nt_gpui_symbols.rs 仓内均无；11-script-genui.html:320 是 `grantKey` 的对话文案，与
diorama 渲染无关）。原记录「落点文件全部存在」「证据条目 5」是**虚假合规**——
等于没接吸收就报已接（本仓铁律 R-P79「导出 ≠ 接入」的反面）。
⇒ 本窗**撤回这 5 条落点**：它们属于「补引文」任务，但落点必须真实存在才能计为合规，
否则只是把豁免换了个名字。正确走向：先熔炼成真实能力（产生真实落点），再回头补引文。
存量豁免数不下降（维持 190）；本文件仅保留为「已勘误，待真实落点」的占位台账。

## 证据/引文（本窗真实完成的部分 —— XSS 消毒器熔炼，落点全部存在且可核）

- https://github.com/songjianyang/xss-audit (MIT) — 启发「模型产出的 HTML 必须显式消毒」⇒
  落点 `desktop-ui/parts/11-script-genui.html:517` 起的 `genuiSanitizeHtml`（白名单 + 纯字符串 + node 运行时门断言）；
  实测：修复前 `container.innerHTML = html` 直接写未消毒串（CSP 含 `'unsafe-inline'` ⇒ 注入可执行）。
- https://github.com/milind-soni/OpenMausBot (MIT) — 启发「portrait agent 的 UI 用白名单组件、动作闭合在显式 onclick」⇒
  落点 `desktop-ui/parts/11-script-genui.html:759` 起的 `genuiAgentStatus`（字段全过 `escHtml` 再进 `innerHTML`）；
  反例（已修）：原先 `header.innerHTML = \`…${p.title}…\`` 直接插值外部字段。
- https://github.com/sloemo01/diorama (MIT) — 启发「diff/变更面把文件原文当纯文本节点」⇒
  落点 `desktop-ui/parts/08-script-loaders.html:548` 起的 `renderChangeDetail`（before/after/path
  改用 `textContent` 建节点，不再模板直插 `innerHTML` —— 文件原文里的 `<img onerror>` 不再执行）。

**Next Batch**: tautological-gates-cleanup（待真实落点后再补引文，勿再填假路径）
