// NeoTrix build.rs
// iOS bridge uses uniffi proc-macros (#[uniffi::export], #[derive(uniffi::Record)])
// No UDL scaffolding generation needed — proc-macro metadata is compiled into the lib.

fn main() {
    // The UDL file is kept as documentation of the FFI surface.
    // Actual bindings are generated from proc-macro metadata via:
    //   uniffi-bindgen-swift --library target/.../libneotrix.a
    //
    // 2026-10-27：`\n` 结尾（原先漏掉）—— cargo 对此容忍，但 sccache 在
    // direct/preprocessor 模式下追踪 build script 输出时，缺终止换行会让
    // 它的输入哈希不稳定 ⇒ 实测表现为 `Non-cacheable reasons: missing input`
    // （每次编译都重新执行、永不进缓存）。判据以 `--show-stats` 为准。
    println!("cargo:rerun-if-changed=src/l0_substrate/ffi/neotrix.udl\n");
}
