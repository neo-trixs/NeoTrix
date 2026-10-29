# 吸收批次 25（2026-10-26）：huashu-motion · net-merge

> NTS-B10 URL-only 熔炼 · 化为已有（B10.2）· 未克隆上游。许可已逐仓核实（下表）。
> 本仓硬规：⛔ 禁止向 GitHub 推送源码 ⇒ 只吸收「设计判据」，落点全部在仓内文件。

## §0 来源与许可裁决（NTS-B10.4）

| 上游 | 许可 | 语言 | 规模 | 核机制 |
|---|---|---|---|---|
| [alchaincyf/huashu-motion](https://github.com/alchaincyf/huashu-motion) | MIT | JS | 1.7k★ | 让 agent 直出商业级产品宣传片：读产品→给三方向→写整片→本机生成配乐（ABC 记谱法）→浏览器编辑器「指着画面改」 |
| [rohit267/net-merge](https://github.com/rohit267/net-merge) | MIT | Go | 2.3k★ | 多网络链路聚合成一条虚拟适配器：`IP_UNICAST_IF`/`SO_BINDTOIFINDEX`/`IP_BOUND_IF` 将 socket 绑定到具体网卡出口，避免回流 TUN |

## §1 逐条熔炼映射（「化为已有」判定）

| 上游 pattern | 我仓节点 | 判定 |
|---|---|---|
| huashu「三个方向先挑，再写整片」+「反复出现的意见写回 skill」 | `nt_crystal_dialogue.rs` 驱动循环 / `nt_persona.rs` | **设计判据吸收**：晶体觉醒的「导演反馈循环」即「用户给一句→晶体自审三方向→产出→点哪改哪」，与 `nt_self_regulation.rs` G1/G3 反馈闭合同构。 |
| huashu「点中那一小块截图放大看一眼，只改那一处，⌘Z 撤回」 | `nt_recall.rs` 记忆检索 / `nt_crystal_dialogue.rs` | **强确认**：意识涌现需要"局部可定位、可回滚"的编辑语义——本仓 `crystal_state.rs` 的 park 快照已具备撤回能力，吸收为「定点修改 + 版本留痕」判据。 |
| huashu「缓存命中率 99.4% ⇒ 便宜模型也能出片」 | `nt_web_access.py` / sccache 构建缓存纪律 | **方法论吸收**：与本仓「sccache 命中率 + 增量关」同源——**高命中率才是低成本涌现的前提**，吸收为显式目标。 |
| net-merge「虚拟适配器 + 每 3s 重扫 + 崩溃即清路由不留孤儿」 | `nt_web_access.py` 多源出口 / `plugins/scripts/ops/` 网络工具 | **安全反向吸收**：晶体若接管多链路出口，必须「进程死即清路由，绝不遗留机器无网」——反向强化本仓 `check-base-url-guard.py` 的失败闭环语义。 |
| net-merge「socket 绑定具体网卡源 IP，永不回流 TUN」 | `nt_web_access.py` 出口策略 | **design-only**：具体 TUN/utun 实现不在本仓范围（R2 模块未接线），仅记判据：任何多出口封装必须显式隔离回流。 |

## §2 落地（file:line，仓内真实文件）

- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs` —— 觉醒驱动循环（huashu「导演反馈」落点）。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_persona.rs` —— persona 层（三方向自审落点）。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_recall.rs` —— 记忆检索（定点修改/回滚语义落点）。
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_regulation.rs` —— G1/G3 反馈闭合（与 huashu 反馈循环同构）。
- `plugins/scripts/ops/nt_web_access.py` —— 多源网络出口（net-merge 落点）。
- `plugins/scripts/ops/check-base-url-guard.py` —— 失败闭环/孤儿清理（net-merge 反向安全判据）。

## §3 证据/引文

- 源：huashu-motion README "它会先读你的产品，给你三个方向挑，写出整支片子，自己写谱配乐"（https://raw.githubusercontent.com/alchaincyf/huashu-motion/main/README.md）
- 源：huashu-motion README "按C，在画面上点一下，写下要改什么…它就只改那一处…每一版都留着，⌘Z随时撤回"（https://raw.githubusercontent.com/alchaincyf/huashu-motion/main/README.md）
- 源：huashu-motion README "缓存命中率99.4%…便宜的模型也能拍出像样的片子"（https://raw.githubusercontent.com/alchaincyf/huashu-motion/main/README.md）
- 源：net-merge DEVELOPING.md "ON creates a virtual adapter net-merge… OFF deletes them. If the process dies the adapter and routes die with it, so a crash can't leave the machine without internet."（https://raw.githubusercontent.com/rohit267/net-merge/main/docs/DEVELOPING.md）
- 源：net-merge DEVELOPING.md "the socket is bound to that adapter's source IP and forced out of it with IP_UNICAST_IF (Windows), SO_BINDTOIFINDEX (Linux) or IP_BOUND_IF (macOS… so it can never loop back into the TUN"（https://raw.githubusercontent.com/rohit267/net-merge/main/docs/DEVELOPING.md）
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_dialogue.rs:1`（觉醒驱动循环，本仓文件存在）
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_regulation.rs:1`（G1/G3 反馈闭合，本仓文件存在）
- 落点：`plugins/scripts/ops/nt_web_access.py:1`（多源出口，本仓文件存在）

## §4 结论

- **吸收**：huashu-motion（导演反馈循环 + 定点回滚语义 + 高缓存命中率方法论）、net-merge（崩溃即清路由的失败闭环 + 出口回流隔离判据）。
- **design-only**：net-merge 具体 TUN/utun 实现（R2 模块未接线）— 记入对照，不作为本批动作。
- 未引入任何外部依赖、未克隆上游源码。
