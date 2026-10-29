## §3 证据/引文
- 上游：`https://github.com/hashcat/hashcat`（未独立读取，许可/机制未核实）。
- 落点：`crates/neotrix-gateway/src/model_router.rs`（本仓模型路由，支持 GPU/非 GPU 自动切换）。
- 落点：`neotrix-core/src/l5_cognition/nt_core_gwt/workspace.rs`（识海层激活竞争，f64::to_bits 比特等价判重，同 hashcat 位图索引语义相通）。
- 落点：`crates/neotrix-multi-agent/src/coordinator.rs`（多代理任务编排，与 hashcat workload 队列结构同构）。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_self_regulation.rs:178`（StalledProbeTracker 位相等判重，与 hashcat bitmap 加速候选过滤同构）。
- 落点：`neotrix-core/src/l5_cognition/nt_crystal_core/evolution.rs:279`（record_cycle 真实接线 stalled_probe.observe）。


