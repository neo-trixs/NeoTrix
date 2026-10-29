# _superseded — 下线但保留溯源的桌面壳片段

## 17-p7-enhancements.html（2026-10-29 下线）

- 原状：存在于 `desktop-ui/parts/` 但从未被 `build-prototype.sh` 拼进 prototype
  ⇒ UI 契约门判 `part_not_assembled`（写了等于没写）。
- 内容与在役真源重复且更劣：同一批 id（`approval-threshold`、`p7-sync-status`、
  `inquiry-path`…）已由 `05-main-panel.html:181` 的 `settings-sec-p7` 提供，
  行为接线由 `13-script-erp.html`（`save-approval-config` / `run-platform-sync` /
  `test-client-transform`，走真实 invoke）提供。
- 若当初直接把它拼进去，会触发 `duplicate_id`（重复 id），且它自带的
  `alert()` 假按钮与 `settings-tab-p7` 手写切换会和 `12-script-boot.html` 的
  `activateSettingsTab` 打架 ⇒ 删除是唯一不引入新缺陷的处理方式。
- 保留本文件仅为溯源；勿放回 parts/。
