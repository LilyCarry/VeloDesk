use anyhow::Result;
use clap::Parser;
use std::path::{Path, PathBuf};
use tracing_subscriber::EnvFilter;
use velodesk_core::set_config_dir_override;
use velodesk_host::{start_host_server, HostOptions, HostRuntime};

#[derive(Parser, Debug)]
#[command(name = "velodesk-host", about = "VeloDesk remote control host daemon")]
struct Args {
    #[arg(long)]
    port: Option<u16>,
    #[arg(long)]
    relay: Option<String>,
    #[arg(long, default_value_t = false)]
    dry_run_privacy: bool,
    #[arg(long, default_value_t = false)]
    service: bool,
    #[arg(long, default_value_t = false, hide = true)]
    session_worker: bool,
    #[arg(long)]
    config_dir: Option<PathBuf>,
}

fn quote_win_arg(arg: &str) -> String {
    let escaped = arg.replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn build_worker_cmdline(
    exe_path: &Path,
    config_dir: Option<&Path>,
    opts: &HostOptions,
) -> String {
    let mut parts = vec![
        quote_win_arg(&exe_path.to_string_lossy()),
        "--session-worker".to_string(),
    ];
    if let Some(dir) = config_dir {
        parts.push("--config-dir".to_string());
        parts.push(quote_win_arg(&dir.to_string_lossy()));
    }
    if let Some(port) = opts.listen_port {
        parts.push("--port".to_string());
        parts.push(port.to_string());
    }
    if let Some(ref relay) = opts.relay_url {
        let trimmed = relay.trim();
        if !trimmed.is_empty() {
            parts.push("--relay".to_string());
            parts.push(quote_win_arg(trimmed));
        }
    }
    if opts.dry_run_privacy {
        parts.push("--dry-run-privacy".to_string());
    }
    parts.join(" ")
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();
    let config_dir = args.config_dir.clone();
    if let Some(ref dir) = config_dir {
        set_config_dir_override(dir.clone());
    }

    let opts = HostOptions {
        listen_port: args.port,
        dry_run_privacy: args.dry_run_privacy,
        relay_url: args.relay,
    };

    if args.service {
        #[cfg(windows)]
        {
            return win_service::run_as_service(opts, config_dir);
        }
        #[cfg(not(windows))]
        {
            anyhow::bail!("--service is only supported on Windows");
        }
    }

    run_interactive(opts, args.session_worker)
}

fn run_interactive(opts: HostOptions, is_session_worker: bool) -> Result<()> {
    let tokio_rt = tokio::runtime::Runtime::new()?;
    tokio_rt.block_on(async move {
        let rt = HostRuntime::new(opts)?;
        let snap = rt.status();
        let bound = start_host_server(rt.clone()).await?;
        let role = if is_session_worker {
            "VeloDesk Host Session Worker (SYSTEM)"
        } else {
            "VeloDesk Host"
        };
        println!(
            "{role} ready | ID={} | TempCode={} | Listen=ws://{bound}/ws | Monitors={} | Encoders={:?}",
            snap.device_id,
            snap.temp_code,
            snap.monitors.len(),
            snap.encoders
        );

        tokio::signal::ctrl_c().await?;
        rt.disconnect_all_sessions();
        Ok(())
    })
}

#[cfg(windows)]
mod win_service {
    use super::build_worker_cmdline;
    use anyhow::{Context, Result};
    use std::ffi::{c_void, OsString};
    use std::mem::size_of;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};
    use std::sync::{mpsc, OnceLock};
    use std::time::{Duration, Instant};
    use tracing::{error, info, warn};
    use velodesk_host::HostOptions;
    use windows_service::service::{
        ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
        ServiceType,
    };
    use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
    use windows_service::{define_windows_service, service_dispatcher};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, WAIT_TIMEOUT};
    use windows_sys::Win32::Security::{
        DuplicateTokenEx, SecurityIdentification, SetTokenInformation, TokenPrimary,
        TokenSessionId, TOKEN_ALL_ACCESS,
    };
    use windows_sys::Win32::System::Environment::{
        CreateEnvironmentBlock, DestroyEnvironmentBlock,
    };
    use windows_sys::Win32::System::RemoteDesktop::WTSGetActiveConsoleSessionId;
    use windows_sys::Win32::System::Threading::{
        CreateProcessAsUserW, GetCurrentProcess, OpenProcessToken, TerminateProcess,
        WaitForSingleObject, CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, NORMAL_PRIORITY_CLASS,
        PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTUPINFOW,
    };

    pub const SERVICE_NAME: &str = "VeloDeskHost";
    const INVALID_SESSION_ID: u32 = 0xFFFF_FFFF;

    #[derive(Debug, Clone)]
    struct WorkerSpawnConfig {
        opts: HostOptions,
        config_dir: Option<PathBuf>,
    }

    #[derive(Debug, Clone, Copy)]
    enum ServiceEvent {
        Stop,
        SessionChange,
    }

    struct WorkerHandle {
        process: HANDLE,
        pid: u32,
        session_id: u32,
    }

    struct HandleGuard(HANDLE);

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    struct EnvBlockGuard(*mut c_void);

    impl Drop for EnvBlockGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    DestroyEnvironmentBlock(self.0);
                }
            }
        }
    }

    static SERVICE_CONFIG: OnceLock<WorkerSpawnConfig> = OnceLock::new();

    define_windows_service!(ffi_service_main, service_main);

    pub fn run_as_service(opts: HostOptions, config_dir: Option<PathBuf>) -> Result<()> {
        let _ = SERVICE_CONFIG.set(WorkerSpawnConfig { opts, config_dir });
        service_dispatcher::start(SERVICE_NAME, ffi_service_main)
            .map_err(|e| anyhow::anyhow!("service_dispatcher::start failed: {e}"))
    }

    fn service_main(_arguments: Vec<OsString>) {
        if let Err(e) = run_service_inner() {
            error!("VeloDeskHost service error: {e:#}");
        }
    }

    fn make_status(
        current_state: ServiceState,
        controls_accepted: ServiceControlAccept,
        exit_code: ServiceExitCode,
        wait_hint: Duration,
    ) -> ServiceStatus {
        ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state,
            controls_accepted,
            exit_code,
            checkpoint: 0,
            wait_hint,
            process_id: None,
        }
    }

    fn worker_still_alive(worker: &WorkerHandle) -> bool {
        unsafe { WaitForSingleObject(worker.process, 0) == WAIT_TIMEOUT }
    }

    fn terminate_worker(worker: WorkerHandle) {
        unsafe {
            if WaitForSingleObject(worker.process, 0) == WAIT_TIMEOUT {
                let _ = TerminateProcess(worker.process, 0);
                let _ = WaitForSingleObject(worker.process, 3000);
            }
            CloseHandle(worker.process);
        }
    }

    fn to_utf16_nul(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn spawn_system_worker_in_session(
        session_id: u32,
        exe_path: &Path,
        cfg: &WorkerSpawnConfig,
    ) -> Result<WorkerHandle> {
        let mut self_token: HANDLE = null_mut();
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &mut self_token) } == 0 {
            let err = unsafe { GetLastError() };
            anyhow::bail!("OpenProcessToken failed (win32={err})");
        }
        let _self_token_guard = HandleGuard(self_token);

        let mut dup_token: HANDLE = null_mut();
        if unsafe {
            DuplicateTokenEx(
                self_token,
                TOKEN_ALL_ACCESS,
                null(),
                SecurityIdentification,
                TokenPrimary,
                &mut dup_token,
            )
        } == 0
        {
            let err = unsafe { GetLastError() };
            anyhow::bail!("DuplicateTokenEx failed (win32={err})");
        }
        let _dup_token_guard = HandleGuard(dup_token);

        let sid_val = session_id;
        if unsafe {
            SetTokenInformation(
                dup_token,
                TokenSessionId,
                (&sid_val as *const u32).cast::<c_void>(),
                size_of::<u32>() as u32,
            )
        } == 0
        {
            let err = unsafe { GetLastError() };
            anyhow::bail!("SetTokenInformation(TokenSessionId={session_id}) failed (win32={err})");
        }

        let mut env_block: *mut c_void = null_mut();
        let env_flag = if unsafe { CreateEnvironmentBlock(&mut env_block, dup_token, 0) } != 0 {
            CREATE_UNICODE_ENVIRONMENT
        } else {
            env_block = null_mut();
            0
        };
        let _env_guard = EnvBlockGuard(env_block);

        let mut desktop_utf16 = to_utf16_nul("winsta0\\default");
        let mut cmd_utf16 = to_utf16_nul(&build_worker_cmdline(
            exe_path,
            cfg.config_dir.as_deref(),
            &cfg.opts,
        ));

        let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
        si.cb = size_of::<STARTUPINFOW>() as u32;
        si.lpDesktop = desktop_utf16.as_mut_ptr();
        si.dwFlags = STARTF_USESHOWWINDOW;
        si.wShowWindow = 0;

        let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        let ok = unsafe {
            CreateProcessAsUserW(
                dup_token,
                null(),
                cmd_utf16.as_mut_ptr(),
                null(),
                null(),
                0,
                CREATE_NO_WINDOW | NORMAL_PRIORITY_CLASS | env_flag,
                env_block,
                null(),
                &si,
                &mut pi,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            anyhow::bail!("CreateProcessAsUserW failed for session {session_id} (win32={err})");
        }

        if !pi.hThread.is_null() {
            unsafe {
                CloseHandle(pi.hThread);
            }
        }

        Ok(WorkerHandle {
            process: pi.hProcess,
            pid: pi.dwProcessId,
            session_id,
        })
    }

    fn run_service_inner() -> Result<()> {
        let (event_tx, event_rx) = mpsc::channel::<ServiceEvent>();

        let status_handle =
            service_control_handler::register(SERVICE_NAME, move |control_event| match control_event
            {
                ServiceControl::Stop | ServiceControl::Shutdown => {
                    let _ = event_tx.send(ServiceEvent::Stop);
                    ServiceControlHandlerResult::NoError
                }
                ServiceControl::SessionChange(_) => {
                    let _ = event_tx.send(ServiceEvent::SessionChange);
                    ServiceControlHandlerResult::NoError
                }
                ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
                _ => ServiceControlHandlerResult::NotImplemented,
            })?;

        status_handle.set_service_status(make_status(
            ServiceState::StartPending,
            ServiceControlAccept::empty(),
            ServiceExitCode::Win32(0),
            Duration::from_secs(10),
        ))?;

        let cfg = SERVICE_CONFIG
            .get()
            .cloned()
            .unwrap_or_else(|| WorkerSpawnConfig {
                opts: HostOptions::default(),
                config_dir: None,
            });
        let exe_path = std::env::current_exe().context("resolve current_exe for worker spawn")?;

        status_handle.set_service_status(make_status(
            ServiceState::Running,
            ServiceControlAccept::STOP
                | ServiceControlAccept::SHUTDOWN
                | ServiceControlAccept::SESSION_CHANGE,
            ServiceExitCode::Win32(0),
            Duration::default(),
        ))?;
        info!(
            "VeloDeskHost Session-0 watchdog started (worker={})",
            exe_path.display()
        );

        let mut active_worker: Option<WorkerHandle> = None;
        let mut next_spawn_allowed = Instant::now();

        loop {
            let active_session = unsafe { WTSGetActiveConsoleSessionId() };

            if let Some(worker) = active_worker.take() {
                if !worker_still_alive(&worker) {
                    warn!(
                        "Session-{} SYSTEM worker (pid={}) exited; scheduling respawn",
                        worker.session_id, worker.pid
                    );
                    unsafe {
                        CloseHandle(worker.process);
                    }
                    next_spawn_allowed = Instant::now() + Duration::from_millis(800);
                } else if active_session != INVALID_SESSION_ID && worker.session_id != active_session
                {
                    info!(
                        "Active console session switched ({} -> {}); restarting worker",
                        worker.session_id, active_session
                    );
                    terminate_worker(worker);
                    next_spawn_allowed = Instant::now();
                } else {
                    active_worker = Some(worker);
                }
            }

            if active_worker.is_none()
                && active_session != INVALID_SESSION_ID
                && Instant::now() >= next_spawn_allowed
            {
                match spawn_system_worker_in_session(active_session, &exe_path, &cfg) {
                    Ok(worker) => {
                        info!(
                            "Spawned Session-{} SYSTEM worker (pid={})",
                            worker.session_id, worker.pid
                        );
                        active_worker = Some(worker);
                    }
                    Err(e) => {
                        error!("Failed to spawn Session-{active_session} SYSTEM worker: {e:#}");
                        next_spawn_allowed = Instant::now() + Duration::from_secs(3);
                    }
                }
            }

            match event_rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(ServiceEvent::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(ServiceEvent::SessionChange) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }

        let _ = status_handle.set_service_status(make_status(
            ServiceState::StopPending,
            ServiceControlAccept::empty(),
            ServiceExitCode::Win32(0),
            Duration::from_secs(5),
        ));

        if let Some(worker) = active_worker.take() {
            terminate_worker(worker);
        }

        status_handle.set_service_status(make_status(
            ServiceState::Stopped,
            ServiceControlAccept::empty(),
            ServiceExitCode::Win32(0),
            Duration::default(),
        ))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_cmdline_includes_flags_and_quotes_paths() {
        let exe = Path::new(r"C:\Program Files\VeloDesk\velodesk-host.exe");
        let cfg_dir = Path::new(r"C:\ProgramData\VeloDesk");
        let opts = HostOptions {
            listen_port: Some(19770),
            dry_run_privacy: true,
            relay_url: Some("ws://127.0.0.1:19780".to_string()),
        };

        let cmd = build_worker_cmdline(exe, Some(cfg_dir), &opts);
        assert!(cmd.starts_with(r#""C:\Program Files\VeloDesk\velodesk-host.exe" --session-worker"#));
        assert!(cmd.contains(r#"--config-dir "C:\ProgramData\VeloDesk""#));
        assert!(cmd.contains("--port 19770"));
        assert!(cmd.contains(r#"--relay "ws://127.0.0.1:19780""#));
        assert!(cmd.contains("--dry-run-privacy"));
    }
}
