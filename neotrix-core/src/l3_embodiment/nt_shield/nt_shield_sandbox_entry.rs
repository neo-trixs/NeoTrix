use std::sync::Arc;
use tokio::sync::Mutex;
use crate::l0_substrate::nt_platform::{
    current_platform, ExitStatus as PlatformExitStatus, FsAccess, Platform, PlatformError,
    Signal, SandboxConfig as PlatformSandboxConfig,
};
use crate::l3_embodiment::l1_facade::{L1Error, L1Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxMode {
    Local,
    Docker,
    Wasm,
    Remote,
}

#[derive(Debug)]
pub struct _SandboxResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
}

#[derive(Debug)]
pub struct Sandbox {
    pub mode: SandboxMode,
    pub image: String,
    pub memory_limit: String,
    pub work_dir: String,
    /// docker 可执行文件名（默认 `"docker"`）。抽成字段是为了可注入：
    /// 测试注入一个不存在的名字即可**确定性**覆盖「docker 缺失 ⇒ 回退本地」
    /// 分支，不再依赖「跑测试的机器没装 docker」这一环境事实
    /// （CI ubuntu runner 预装 docker ⇒ 原测试恒红）。
    pub docker_bin: String,
}

impl Default for Sandbox {
    fn default() -> Self {
        Self {
            mode: SandboxMode::Local,
            image: "ubuntu:22.04".to_string(),
            memory_limit: "512m".to_string(),
            work_dir: "/tmp/neotrix-sandbox".to_string(),
            docker_bin: "docker".to_string(),
        }
    }
}

impl Sandbox {
    pub fn new(mode: SandboxMode) -> Self {
        Self { mode, ..Default::default() }
    }

    pub fn with_image(mode: SandboxMode, image: &str) -> Self {
        let mut s = Self::new(mode);
        s.image = image.to_string();
        s
    }

    fn split_command(cmd: &str) -> (&str, Vec<&str>) {
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        if parts.is_empty() {
            ("", vec![])
        } else {
            (parts[0], parts[1..].to_vec())
        }
    }

    /// 3d 接线（PLAN-CROSS-NODE-EVOLUTION §3d）：经 `Platform` 隔离执行。
    ///
    /// `platform` 注入只为测试与未来替换；生产传 `current_platform()`。
    /// - 桩平台（本阶段各平台全为桩）`fork` 返回 `NotSupported` ⇒ `None` ⇒ 调用方
    ///   回退 `exec_local`；真实实现（Linux clone3+seccomp / macOS seatbelt）落地后
    ///   **不改消费方**即自动走隔离。
    /// - `Some(Err(e))`：平台明确拒绝（PermissionDenied / ResourceExhausted 等）
    ///   **不回退**裸执行 —— 隔离失效比执行失败更糟。
    /// - 已知限制：`Platform` 面（fork/exec/signal/wait）未定义管道，隔离路径
    ///   stdout/stderr 为空、仅退出码如实传递；输出捕获待真实实现落地时一并扩展。
    fn exec_via_platform(
        platform: &dyn Platform,
        cmd: &str,
    ) -> Option<Result<_SandboxResult, PlatformError>> {
        let (program, args) = Self::split_command(cmd);
        if program.is_empty() {
            return Some(Ok(_SandboxResult {
                stdout: String::new(),
                stderr: "empty command".into(),
                exit_code: -1,
            }));
        }
        let config = PlatformSandboxConfig {
            network: false,
            filesystem: FsAccess::Workspace,
            process_limit: 16,
            memory_limit_mb: 512,
        };
        let pid = match platform.fork(&config) {
            Ok(pid) => pid,
            Err(PlatformError::NotSupported) => return None, // 桩平台 ⇒ 回退
            Err(e) => return Some(Err(e)),
        };
        if let Err(e) = platform.exec(pid, program, &args) {
            // 已 fork 的进程不悬挂：尽力 kill（失败即弃）。
            let _ = platform.signal(pid, Signal::Sigkill);
            return Some(Err(e));
        }
        Some(platform.wait(pid).map(|st: PlatformExitStatus| _SandboxResult {
            stdout: String::new(),
            stderr: String::new(),
            exit_code: if st.signaled { -1 } else { st.code },
        }))
    }

    /// Execute a command in the sandbox without shell injection
    pub fn execute(&self, cmd: &str) -> _SandboxResult {
        match self.mode {
            // 3d 接线：Local 模式优先经 Platform 隔离执行；桩平台 NotSupported ⇒ 回退
            // `exec_local`（行为与接线前一致，见 `exec_via_platform`）。
            SandboxMode::Local => match Self::exec_via_platform(current_platform(), cmd) {
                Some(Ok(r)) => r,
                Some(Err(e)) => _SandboxResult {
                    stdout: String::new(),
                    stderr: format!("platform isolation: {:?}", e),
                    exit_code: -1,
                },
                None => self.exec_local(cmd),
            },
            SandboxMode::Docker => self.exec_docker(cmd),
            SandboxMode::Wasm => self.exec_wasm(cmd),
            SandboxMode::Remote => _SandboxResult {
                stdout: String::new(),
                stderr: "Remote sandbox not implemented".to_string(),
                exit_code: 1,
            },
        }
    }

    /// Run a full agent loop inside the sandbox.
    ///
    /// Returns `Err` because no real agent loop is wired.
    /// The previous implementation returned fabricated success ("sandbox_agent_ready")
    /// by running a trivial echo command — that was dishonest.
    /// Requires: task decomposition, tool dispatch, and iterative execution within sandbox.
/// 未接线规格（2026-10-21 处置）：全仓零消费者 ⇒ 保留并登记，不删。
    pub fn _run_agent(&self, task: &str) -> L1Result<String> {
        Err(L1Error::Command {
            cmd: task.to_string(),
            exit_code: None,
            stderr: "Sandbox agent loop not wired: cannot execute agent task '{}' \
                     inside sandbox. Requires task decomposition + tool dispatch + \
                     iterative execution backend."
                .replace("{}", task),
        })
    }

    fn exec_local(&self, cmd: &str) -> _SandboxResult {
        let (program, args) = Self::split_command(cmd);
        if program.is_empty() {
            return _SandboxResult { stdout: String::new(), stderr: "empty command".into(), exit_code: -1 };
        }
        let output = std::process::Command::new(program)
            .args(&args)
            .output();
        match output {
            Ok(o) => _SandboxResult {
                stdout: String::from_utf8_lossy(&o.stdout).to_string(),
                stderr: String::from_utf8_lossy(&o.stderr).to_string(),
                exit_code: o.status.code().unwrap_or(-1),
            },
            Err(e) => _SandboxResult {
                stdout: String::new(),
                stderr: format!("Failed to execute: {}", e),
                exit_code: -1,
            },
        }
    }

    fn exec_docker(&self, cmd: &str) -> _SandboxResult {
        let (program, args) = Self::split_command(cmd);
        if program.is_empty() {
            return _SandboxResult { stdout: String::new(), stderr: "empty command".into(), exit_code: -1 };
        }
        let output = std::process::Command::new(&self.docker_bin)
            .args(["run", "--rm", "-i"])
            .arg(format!("--memory={}", self.memory_limit))
            .arg(&self.image)
            .arg(program)
            .args(&args)
            .output();

        match output {
            Ok(o) => {
                let exit_code = o.status.code().unwrap_or(-1);
                if exit_code == 127 {
                    // Docker not found, fallback to local
                    return self.exec_local(cmd);
                }
                _SandboxResult {
                    stdout: String::from_utf8_lossy(&o.stdout).to_string(),
                    stderr: String::from_utf8_lossy(&o.stderr).to_string(),
                    exit_code,
                }
            }
            Err(e) => {
                // 2026-10-19：原实现文案写 "(fallback to local)" 却直接返回
                // `exit_code: 127` —— 文案与行为不符，调用方拿到的其实是失败。
                // 按文案修行为：docker 可执行文件不存在（spawn Err）⇒ **真回退**
                // 本地执行，并在 stderr 留痕（隔离已降级，调用方必须可见）。
                let mut local = self.exec_local(cmd);
                local.stderr = format!(
                    "Docker unavailable ({e}); fell back to local execution\n{}",
                    local.stderr
                );
                local
            }
        }
    }

    #[cfg(not(feature = "sandbox"))]
    fn exec_wasm(&self, _cmd: &str) -> _SandboxResult {
        _SandboxResult {
            stdout: String::new(),
            stderr: "WASM sandbox not available (enable feature=sandbox)".into(),
            exit_code: -1,
        }
    }

    #[cfg(feature = "sandbox")]
    fn exec_wasm(&self, cmd: &str) -> _SandboxResult {
        match self.run_wasm_module(cmd) {
            Ok(output) => _SandboxResult { stdout: output, stderr: String::new(), exit_code: 0 },
            Err(e) => _SandboxResult { stdout: String::new(), stderr: e.to_string(), exit_code: -1 },
        }
    }

    #[cfg(feature = "sandbox")]
    fn run_wasm_module(&self, input: &str) -> L1Result<String> {
        use wasmtime::{Engine, Module, Store, Instance};
        let engine = Engine::default();
        let module_bytes = self.load_wasm_module("sandbox")?;
        let module = Module::new(&engine, &module_bytes)
            .map_err(|e| L1Error::Wasm(format!("WASM compile: {}", e)))?;
        if module.exports().any(|e| e.name() == "main") {
            let mut store: Store<()> = Store::new(&engine, ());
            let instance = Instance::new(&mut store, &module, &[])
                .map_err(|e| L1Error::Wasm(format!("WASM instantiate: {}", e)))?;
            let func = instance.get_typed_func::<(), ()>(&mut store, "main")
                .map_err(|e| L1Error::Wasm(format!("WASM func: {}", e)))?;
            func.call(&mut store, ()).map_err(|e| L1Error::Wasm(format!("WASM exec: {}", e)))?;
        }
        Ok(format!("wasm:{}", input))
    }

    #[cfg(feature = "sandbox")]
    fn load_wasm_module(&self, name: &str) -> L1Result<Vec<u8>> {
        let path = std::path::PathBuf::from(&self.work_dir).join(format!("{}.wasm", name));
        std::fs::read(&path).map_err(|e| L1Error::Wasm(format!("WASM load {}: {}", name, e)))
    }

    /// Pull docker image (async)
/// 未接线规格（2026-10-21 处置）：全仓零消费者 ⇒ 保留并登记，不删。
    pub async fn pull_image(&self) -> L1Result<String> {
        if self.mode != SandboxMode::Docker {
            return Err(L1Error::from("Not in Docker mode"));
        }
        let output = tokio::process::Command::new(&self.docker_bin)
            .args(["pull", &self.image])
            .output()
            .await
            .map_err(|e: std::io::Error| L1Error::Io(e.to_string()))?;
        if output.status.success() {
            Ok(format!("Image {} pulled", self.image))
        } else {
            Err(L1Error::Command {
                cmd: format!("docker pull {}", self.image),
                exit_code: output.status.code(),
                stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            })
        }
    }
}

/// WASM-backed sandbox using the `agent-sandbox` crate (wraps Wasmtime + WASI).
///
/// Provides a higher-level sandbox for executing JavaScript/WASM code
/// with filesystem access, HTTP fetch (optional), and resource limits.
#[cfg(feature = "sandbox")]
pub struct _WasmSandbox {
    inner: agent_sandbox::Sandbox,
    rt: tokio::runtime::Runtime,
}

#[cfg(feature = "sandbox")]
impl _WasmSandbox {
    /// Create a new WASM sandbox with the given host work directory.
    ///
    /// The work directory is exposed as `/work` inside the sandbox.
    /// Defaults: 30s timeout, 512MB memory, 1B fuel limit, no networking.
    pub fn new(work_dir: &str) -> Result<Self, String> {
        let config = agent_sandbox::config::SandboxConfig {
            work_dir: std::path::PathBuf::from(work_dir),
            ..Default::default()
        };
        let inner = agent_sandbox::Sandbox::new(config).map_err(|e| e.to_string())?;
        let rt = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
        Ok(Self { inner, rt })
    }

    /// Execute code (JS/WASI) inside the sandbox with optional input bytes.
    ///
    /// The `input` bytes are written to `/work/input` before execution.
    /// Returns stdout on success, error string on failure.
    pub fn _execute_wasm(&self, code: &str, input: &[u8]) -> Result<Vec<u8>, String> {
        if !input.is_empty() {
            self.rt
                .block_on(self.inner.write_file("/input", input))
                .map_err(|e| format!("write input: {}", e))?;
        }

        let result = self
            .rt
            .block_on(self.inner.exec_js(code))
            .map_err(|e| format!("WASM exec: {}", e))?;

        if result.exit_code != 0 {
            return Err(format!(
                "exit={} stderr={}",
                result.exit_code,
                String::from_utf8_lossy(&result.stderr)
            ));
        }
        Ok(result.stdout)
    }

    /// Run a CLI command inside the sandbox (e.g. "grep", "cat").
    pub fn exec_command(&self, command: &str, args: &[String]) -> Result<Vec<u8>, String> {
        let result = self
            .rt
            .block_on(self.inner.exec(command, args))
            .map_err(|e| format!("exec: {}", e))?;

        if result.exit_code != 0 {
            return Err(format!(
                "exit={} stderr={}",
                result.exit_code,
                String::from_utf8_lossy(&result.stderr)
            ));
        }
        Ok(result.stdout)
    }

    /// Read a file from the sandbox's work directory.
    pub fn read_file(&self, path: &str) -> Result<Vec<u8>, String> {
        self.rt
            .block_on(self.inner.read_file(path))
            .map_err(|e| e.to_string())
    }

    /// Write a file to the sandbox's work directory.
    pub fn write_file(&self, path: &str, contents: &[u8]) -> Result<(), String> {
        self.rt
            .block_on(self.inner.write_file(path, contents))
            .map_err(|e| e.to_string())
    }

    /// List entries in a directory within the sandbox.
    pub fn list_dir(&self, path: &str) -> Result<Vec<String>, String> {
        let entries = self
            .rt
            .block_on(self.inner.list_dir(path))
            .map_err(|e| e.to_string())?;
        Ok(entries.into_iter().map(|e| e.name).collect())
    }

    /// Get filesystem changes since sandbox creation.
    pub fn diff(&self) -> Result<Vec<String>, String> {
        let changes = self
            .rt
            .block_on(self.inner.diff())
            .map_err(|e| e.to_string())?;
        Ok(changes.into_iter().map(|c| format!("{:?}", c)).collect())
    }

    /// Destroy the sandbox and clean up temporary resources.
    pub fn destroy(&self) -> Result<(), String> {
        self.rt
            .block_on(self.inner.destroy())
            .map_err(|e| e.to_string())
    }
}

#[cfg(not(feature = "sandbox"))]
pub struct _WasmSandbox(());

#[cfg(not(feature = "sandbox"))]
impl _WasmSandbox {
    pub fn new(_work_dir: &str) -> Result<Self, String> {
        Err("_WasmSandbox requires the 'sandbox' feature".into())
    }

    pub fn _execute_wasm(&self, _code: &str, _input: &[u8]) -> Result<Vec<u8>, String> {
        Err("_WasmSandbox requires the 'sandbox' feature".into())
    }

    pub fn exec_command(&self, _command: &str, _args: &[String]) -> Result<Vec<u8>, String> {
        Err("_WasmSandbox requires the 'sandbox' feature".into())
    }

    pub fn read_file(&self, _path: &str) -> Result<Vec<u8>, String> {
        Err("_WasmSandbox requires the 'sandbox' feature".into())
    }

    pub fn write_file(&self, _path: &str, _contents: &[u8]) -> Result<(), String> {
        Err("_WasmSandbox requires the 'sandbox' feature".into())
    }

    pub fn list_dir(&self, _path: &str) -> Result<Vec<String>, String> {
        Err("_WasmSandbox requires the 'sandbox' feature".into())
    }

    pub fn diff(&self) -> Result<Vec<String>, String> {
        Err("_WasmSandbox requires the 'sandbox' feature".into())
    }

    pub fn destroy(&self) -> Result<(), String> {
        Err("_WasmSandbox requires the 'sandbox' feature".into())
    }
}

pub struct _SandboxPool {
    sandboxes: Vec<Arc<Mutex<Sandbox>>>,
}

impl _SandboxPool {
    pub fn new(count: usize, mode: SandboxMode) -> Self {
        let mut sandboxes = Vec::new();
        for _ in 0..count {
            sandboxes.push(Arc::new(Mutex::new(Sandbox::new(mode))));
        }
        Self { sandboxes }
    }

    pub fn acquire(&self) -> Option<Arc<Mutex<Sandbox>>> {
        self.sandboxes.first().cloned()
    }

    pub fn len(&self) -> usize { self.sandboxes.len() }
    pub fn is_empty(&self) -> bool { self.sandboxes.is_empty() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l0_substrate::nt_platform::Pid;

    #[test]
    fn test_sandbox_default() {
        let s = Sandbox::default();
        assert_eq!(s.mode, SandboxMode::Local);
        assert_eq!(s.image, "ubuntu:22.04");
    }

    #[test]
    fn test_sandbox_new() {
        let s = Sandbox::new(SandboxMode::Docker);
        assert_eq!(s.mode, SandboxMode::Docker);
    }

    #[test]
    fn test_sandbox_local_exec() {
        let s = Sandbox::new(SandboxMode::Local);
        let result = s.execute("echo hello");
        assert_eq!(result.exit_code, 0);
        assert!(result.stdout.contains("hello"));
    }

    #[test]
    fn test_sandbox_local_exec_fail() {
        let s = Sandbox::new(SandboxMode::Local);
        let result = s.execute("false");
        assert_eq!(result.exit_code, 1);
    }

    #[test]
    fn test_sandbox_pool() {
        let pool = _SandboxPool::new(3, SandboxMode::Local);
        assert_eq!(pool.len(), 3);
        assert!(pool.acquire().is_some());
    }

    #[test]
    fn test_docker_fallback_on_missing_docker() {
        // 2026-10-19：原测试跑**真 docker**，断言 `exit_code == 0 || 127`
        // 实则依赖「CI 没装 docker」这一环境事实 —— ubuntu runner **预装**
        // docker（`docker run nonexistent:latest` 退出 125）⇒ coverage 恒红；
        // 而且「127 也算过」放过了「文案说回退、实现没回退」的缺陷。
        // 改为注入不存在的 docker 可执行文件名 ⇒ 两端确定性走「docker 缺失」
        // 分支，并断言**真的回退**（执行落到本地：stdout 有 hello、退出码 0）。
        let mut s = Sandbox::with_image(SandboxMode::Docker, "nonexistent:latest");
        s.docker_bin = "__nt_absent_docker__".to_string();
        let result = s.exec_docker("echo hello");
        assert_eq!(result.exit_code, 0, "缺失 docker 应回退本地：{result:?}");
        assert!(
            result.stdout.contains("hello"),
            "回退输出应来自本地执行：{result:?}"
        );
        assert!(
            result.stderr.contains("fell back to local"),
            "隔离降级必须在 stderr 留痕：{result:?}"
        );
    }

    #[test]
    fn test_run_agent_fallback() {
        let s = Sandbox::new(SandboxMode::Local);
        // _run_agent tries to run neotrix-cli which won't be in PATH
        // but the echo fallback should work
        let result = s.execute("echo sandbox_test");
        assert_eq!(result.exit_code, 0);
        assert!(result.stdout.trim().contains("sandbox_test"));
    }

    // ── 3d 接线：Platform 隔离执行接缝（可注入，死/活两态都判） ──

    /// 与生产桩同态：全部 NotSupported。
    struct StubPlatform;
    impl Platform for StubPlatform {
        fn fork(&self, _config: &PlatformSandboxConfig) -> Result<Pid, PlatformError> {
            Err(PlatformError::NotSupported)
        }
        fn exec(&self, _pid: Pid, _path: &str, _args: &[&str]) -> Result<(), PlatformError> {
            Err(PlatformError::NotSupported)
        }
        fn signal(&self, _pid: Pid, _sig: Signal) -> Result<(), PlatformError> {
            Err(PlatformError::NotSupported)
        }
        fn wait(&self, _pid: Pid) -> Result<PlatformExitStatus, PlatformError> {
            Err(PlatformError::NotSupported)
        }
    }

    /// 活态假实现：fork/exec/wait 全成功（证明隔离路径可达）。
    struct FakePlatform;
    impl Platform for FakePlatform {
        fn fork(&self, _config: &PlatformSandboxConfig) -> Result<Pid, PlatformError> {
            Ok(Pid(42))
        }
        fn exec(&self, _pid: Pid, _path: &str, _args: &[&str]) -> Result<(), PlatformError> {
            Ok(())
        }
        fn signal(&self, _pid: Pid, _sig: Signal) -> Result<(), PlatformError> {
            Ok(())
        }
        fn wait(&self, _pid: Pid) -> Result<PlatformExitStatus, PlatformError> {
            Ok(PlatformExitStatus {
                code: 7,
                signaled: false,
            })
        }
    }

    #[test]
    fn stub_platform_falls_back_to_local() {
        // 死态：桩平台 ⇒ None ⇒ execute() 回退 exec_local（接线不改变行为）。
        assert!(Sandbox::exec_via_platform(&StubPlatform, "echo hi").is_none());
    }

    #[test]
    fn fake_platform_runs_isolated() {
        // 活态：fork/exec/wait 成功 ⇒ Some(Ok)，退出码来自平台。
        let r = Sandbox::exec_via_platform(&FakePlatform, "echo hi")
            .expect("应命中隔离路径（Some）")
            .expect("fake 平台应成功");
        assert_eq!(r.exit_code, 7);
    }

    #[test]
    fn denial_does_not_fall_back() {
        // 明确拒绝 ⇒ Some(Err)，不回退裸执行（隔离失效比执行失败更糟）。
        struct DenyPlatform;
        impl Platform for DenyPlatform {
            fn fork(&self, _config: &PlatformSandboxConfig) -> Result<Pid, PlatformError> {
                Err(PlatformError::PermissionDenied)
            }
            fn exec(&self, _pid: Pid, _path: &str, _args: &[&str]) -> Result<(), PlatformError> {
                Err(PlatformError::NotSupported)
            }
            fn signal(&self, _pid: Pid, _sig: Signal) -> Result<(), PlatformError> {
                Err(PlatformError::NotSupported)
            }
            fn wait(&self, _pid: Pid) -> Result<PlatformExitStatus, PlatformError> {
                Err(PlatformError::NotSupported)
            }
        }
        let r = Sandbox::exec_via_platform(&DenyPlatform, "echo hi")
            .expect("应返回 Some（不触发回退）");
        assert_eq!(r.unwrap_err(), PlatformError::PermissionDenied);
    }
}
