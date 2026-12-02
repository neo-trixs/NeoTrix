<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/public/logo-animated.svg">
    <img src="docs/public/logo-animated.svg" alt="NeoTrix" width="560">
  </picture>
</p>

<p align="center">
  <b>The open-source cognitive OS that measures, analyzes, and improves its own reasoning.</b>
</p>

<p align="center">
  Not an IDE plugin. Not an LLM wrapper. A cognitive operating system — from a bare-metal
  microkernel to a desktop app, one capability spine.
</p>

<p align="center">
  <a href="https://img.shields.io/badge/license-MIT-green"><img src="https://img.shields.io/badge/license-MIT-green" alt="License"></a>
  <a href="#"><img src="https://img.shields.io/badge/language-Rust-orange" alt="Rust"></a>
  <a href="#"><img src="https://img.shields.io/badge/unsafe-0-success" alt="Unsafe"></a>
  <a href="#"><img src="https://img.shields.io/badge/version-0.30.0-blue" alt="Version"></a>
  <a href="#"><img src="https://img.shields.io/badge/tests-23%2C329-blue" alt="Tests"></a>
  <a href="#"><img src="https://img.shields.io/badge/LOC-1.4M-8b5cf6" alt="LOC"></a>
  <a href="#"><img src="https://img.shields.io/badge/capabilities-373-ffd76a" alt="Capability modules"></a>
  <a href="https://github.com/neo-trixs/NeoTrix/stargazers"><img src="https://img.shields.io/github/stars/neo-trixs/NeoTrix" alt="Stars"></a>
</p>

<p align="center">
  <a href="#-quick-start"><strong>Quick Start</strong></a> ·
  <a href="#-architecture"><strong>Architecture</strong></a> ·
  <a href="#-why-neotrix"><strong>Why NeoTrix</strong></a> ·
  <a href="#-capability-graph"><strong>Capability Graph</strong></a> ·
  <a href="https://neo-trixs.github.io"><strong>Star Map</strong></a> ·
  <a href="llms.txt"><strong>llms.txt</strong></a>
</p>

---

## ✨ Quick Start

**From source** (the only path that is green today — binaries are not published yet):

```bash
git clone https://github.com/neo-trixs/NeoTrix.git
cd NeoTrix
cargo build --release     # workspace of 33 crates
cargo run                 # the `neo` CLI
```

**Planned with the first release:** a signed install script
(`curl -fsSL https://neotrix.ai/install | bash`), Homebrew and a Tauri desktop
installer. Until the release lands, treat those commands as roadmap, not instructions.

**State at a glance** (v0.30.0)

| Metric | Value |
|---|---|
| Crates | **33** in one workspace |
| Rust sources | 3,440 files · ~1.4M lines |
| Test functions | **23,329** |
| Unsafe code | **0 in `neo-core`**; confined to thin platform-boundary crates (mmap, sysctl, FFI, bare-metal allocator) |
| Capability modules | **373** registered · 931 capability tags · 87 dependency links |
| Knowledge base | 881k nodes, SQLite + FTS5 + BM25 + embeddings |
| Architecture gates | **13** machine-checked gates (`nt_arch_audit`) |
| CLI binaries | 32 `nt-*` binaries, 50+ command modules |
| Desktop | Tauri v2, 59 command modules |
| License | MIT |

---

## 🧠 Why NeoTrix?

Every existing code agent — Claude Code, Codex, OpenCode, Cursor, Aider — follows the
same pattern: send a prompt to an LLM, parse the response, apply diffs. None of them
evaluate their own reasoning quality. None of them learn from past trajectories. None
of them can boot without an operating system underneath.

NeoTrix is built on a different premise: **an agent that cannot inspect and improve its
own reasoning is a tool, not an agent.**

| Capability | NeoTrix | Typical agent |
|---|---|---|
| Reasoning | E8 64-state deterministic router + Observer | Static prompt → response |
| Self-improvement | SEAL loop + evolution daemon + autofixer | Manual prompt tweaks |
| Self-verification | 13 architecture gates, each with a live probe | Test suite only |
| Knowledge | 4096-dim VSA hypercube + 881k-node KB | Nothing persistent |
| Attention | GWT routing across specialists | No routing |
| Bare metal | ntOS `no_std` microkernel, capability tokens, QEMU boot gate | Needs a host OS |
| Reflexes | 21,280-byte INT8 recurrent model, zero floats, atomic hot-swap | None |
| Capability inventory | 373 registry nodes reconciled with code by the topology gate | Hand-written feature list |
| Unsafe | 0 in `neo-core`; unsafe only in audited boundary crates | Varies |

---

## 🏗 Architecture

**13 capability families fold into 8 code galaxies across an L0–L6 layer stack.** The
capability registry (`.neo/capability_registry.json`) is the single source of truth; the
topology gate (`nt_capability_topology.py`) fails the build if a registry node claims a
module that does not exist in the tree, or if a tracked source path has no coordinate.

```
┌──────────────────────────────────────────────────────────────────────┐
│  L5  CONSCIOUSNESS   ConsciousnessTree · GWT · IIT-φ · SEAL loop     │
├──────────────────────────────────────────────────────────────────────┤
│  L4  COGNITION       E8 64-state reasoning · PRM · policy · memory   │
├──────────────────────────────────────────────────────────────────────┤
│  L3  EMBODIMENT      ntOS microkernel · capability tokens · NFI v1   │
├──────────────────────────────────────────────────────────────────────┤
│  L2  PERCEPTION      world models (RGM-JEPA, TD-JEPA) · senses       │
├──────────────────────────────────────────────────────────────────────┤
│  L1  ACTION          sandbox · disk guard · MCP gateway · agents     │
├──────────────────────────────────────────────────────────────────────┤
│  L0  SUBSTRATE       KB · VSA · FTS5 · telemetry · memory budget     │
└──────────────────────────────────────────────────────────────────────┘
        NT-CORE · NT-MIND · NT-MEMORY · NT-WORLD · NT-ACT · NT-IO ·
        NT-SHIELD · NT-REPAIR      (8 galaxies, one capability spine)
```

### Core engines

| Engine | What it does |
|---|---|
| **E8 Reasoning Engine** | Deterministic 64-state reasoning space over 6 binary axes (Abstraction, Scope, Method, Depth, Mode, Stance). An Observer classifies each step as Productive, Oscillating, Stuck or DeadEnd — no sampling. |
| **SEAL Self-Evolution Loop** | 7-step current ring (Perceive → Represent → Reason → Act → Evolve → Guard → Interface) driving snapshot, gap analysis, self-edit, reward, absorb. Each mutation can promote a champion or roll back. |
| **ConsciousnessTree** | 11-branch meta-cognition loop (Soil → Roots → Trunk → Branches → Fruits → Core) tracking cross-domain health, module maturity and evolution velocity. |
| **VSA HyperCube** | 4096-dim vector-symbolic store with MAP operations (bind / bundle / permute) for compositional recall. |
| **GWT Attention Router** | Global Workspace Theory routing; specialists compete for the workspace through salience, with coalition formation and decay. |
| **ntOS microkernel** | `no_std` x86_64 NeoKernel: agent task table, syscall surface, capability-checked tool invocation, unforgeable capability tokens with attenuation, revocation and expiry. Bare-metal boot is a CI gate (`ntos-boot`, QEMU). |
| **Reflex layer** | 21,280-byte INT8 recurrent decision model — zero floats, atomic hot-swap, offline `.jpack` parity gate. It sits under the LLM, not beside it. |
| **NT-SHIELD** | Sandbox, credential vault, proxy pool, fingerprint management, jailbreak/injection taxonomy, reasoning-trace protection. |

---

## 🕸 Capability Graph

The capability map is not a diagram drawn by hand — it is rendered from the registry:

- **373 capability modules** across **8 galaxies** (core 53 · mind 71 · memory 49 · world 38 ·
  act 42 · io 81 · shield 28 · repair 11)
- **931 capability tags** (callable surface) and **87 dependency links**
- every node reconciled against real source paths by `nt_capability_topology.py`
  (`UNMAPPED_PATH` and `GHOST_MODULE` are build failures)
- the same numbers drive the interactive star map at <https://neo-trixs.github.io>

```bash
python3 plugins/scripts/ops/nt_capability_topology.py --check   # galaxy gate
python3 tools/build_galaxy.py . galaxy.js                       # rebuild the map data
```

---

## 🔒 Verification as a feature

NeoTrix audits its own architecture, not just its tests. `nt_arch_audit.py` runs 13 gates:
layer-dependency direction, naming, truth-surface (claimed-but-uncompiled code), task-ledger
molt, gate-no-effect audit, decorative-symbol noise, unwired-spec ratchet, capability
liveness, CI wiring, tool entrypoints, site parity (capability registry vs the published
star map), documentation drift and crate-count adjudication.
A gate that cannot fail is treated as a bug, and every gate carries a probe proving it can.

```bash
make arch-audit        # or: python3 plugins/scripts/ops/nt_arch_audit.py
make boot-gate         # ntOS bare-metal boot under QEMU (CI job: ntos-boot)
cargo test --workspace # 23,329 test functions
```

---

## 🚀 Roadmap

- **ntOS on real hardware** — bare-metal gate is green under QEMU; next is a physical
  x86_64 target and the NFI v1 driver surface.
- **Reflex model v2** — learn the reflex table from real sessions instead of the shipped
  21,280-byte weights, keeping the zero-float, hot-swap contract.
- **First public release** — signed macOS/Linux binaries, install script, Homebrew, and the
  Tauri desktop installer with an agent view, command catalog and live awareness panels.
- **Portable capability packs** — export a galaxy subgraph so another agent can install one
  slice of the capability spine.

---

## 📚 Documentation

- **Homepage / star map** — <https://neo-trixs.github.io>
- **Guide** — getting started, CLI, desktop, configuration, rules
- **API** — overview, events, MCP ecosystem
- **llms.txt** — [machine-readable entry point](llms.txt) for AI agents (pointers, one
  source of truth per topic)
- **Design docs** — `docs/` (architecture blueprint, standards, absorption records)

## License

MIT — see [LICENSE](LICENSE). No proprietary carve-outs: the whole workspace is MIT.
