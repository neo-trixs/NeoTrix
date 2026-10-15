# 快照登记表（ADR §8.3 的执行）

> 带日期的硬编码期望必须附三元组：最后实测日期 + 测量台 + 变了找谁。
> 缺“找谁”的为无主快照，下次变红直接重裁。本表 2026-10-15 建，后续变红即更新本表。
> 规矩：自测/门看住的值（living）不怕旧；没门看的值才怕——本表只收后者 + 已验证的前者抽查。

| # | 位置 | 期望内容 | 最后实测 | 测量台 | 状态 |
|---|---|---|---|---|---|
| S01 | `nt_model_download.py:35,38` | Q4_K_M / mmproj LFS oid（SHA-256） | 2026-10-15 | 上游 `x-linked-etag` 比对一致 | ✅ 门在（下载即验） |
| S02 | `config/plugin-manifest.toml:27` | `count_top_level = 68` | 2026-10-15 | `ls plugins/*.rs` 去 mod.rs 独立复核 | ✅ 门在（C5 audit） |
| S03 | `config/plugin-manifest.toml:87` | skills `count = 63` | 2026-10-15 | `find -name SKILL.md` 独立复核 | ✅ 门在（C5 audit） |
| S04 | `config/plugin-manifest.toml:99` | `gate_count = 51` | 2026-10-15 | `ls check-*.sh` 独立复核 | ✅ 门在（C5 audit） |
| S05 | `nt_jev_live_eval.py:242` | 中文句 14 token + `支付` 相交 + acc 1.0 | 2026-10-15 | `target/debug/nt_keywords`（`nt_keywords.rs` HEAD 干净） | ✅ 门在（自测锁死；二进制再变自测先红） |
| S06 | `nt_locate.py:269` | RsiCycle 锚点 100 分（次名 51） | 2026-10-15 | 本机 live tree 连跑三次 | ✅ 门在（自测锁死；重构致锚消失/并列即红） |
| S07 | `nt_model_fit.py` PRESETS | 5 档权重 GB + KV/档位结论 | 2026-10-15 | tree API + 本机 16G 实算 | ✅ 门在（自测真值表；权重变则预设错，属显性错） |
| S08 | `config/plugin-manifest.toml:28` | `count_modules = 6` | 2026-10-15 | `ls modules/` 去 mod.rs 独立复核一致 | ✅ 已验（门在 C5） |
| S09 | `config/plugin-manifest.toml:70` | `count = 4` | 2026-10-15 | `ls .opencode/agent/*.md` 独立复核一致 | ✅ 已验（门在 C5） |
| S10 | `nt_affected_gates.py:224` | 无接线门属“门框”非缺陷（示例数） | 2026-10-15 | 按 `selfcheck()` 原口径重测：68 门 / 0 幻影 / **22 notes**（10-09 的 15 已过期，附带修了 ROOT 少算一层、正文注释参判、短串双计三个 bug） | ✅ 已验 |
| S13 | PEP 723 通道 | `uv run --script` 可解析执行 | 2026-10-15 | `uv 0.13.1`；清华镜像源下隔离跑通（装包 + 自测绿）；官方源 TLS 被环境拦截 | ✅ 已验（走镜像源全通） |
| S11 | `check_tool_entrypoints.py:98` | 方法调用对裸名识别不可见（设计约束） | 2026-10-15 | 重读现行正则确认约束仍成立（`CALL_RE` 仍排前置 `.`） | ✅ 设计约束，非快照 |
| S12 | `check-layout.sh:139` | check-ignore 读索引行为 | 2026-10-15 | 实测：已入库 AGENTS.md 返 1，忽略路径 target 返 0，与记录一致 | ✅ 已验 |

注：S10 已肉眼可见可疑（门总数变了，其“15 个”分类计数很可能过期）——列为下次横扫优先复核项，不在本批改（改分类计数需读该文件全逻辑）。
