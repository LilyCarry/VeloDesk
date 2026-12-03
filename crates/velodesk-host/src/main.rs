use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;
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
    #[arg(long)]
    config_dir: Option<PathBuf>,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();
    if let Some(config_dir) = args.config_dir {
        set_config_dir_override(config_dir);
    }

    let opts = HostOptions {
        listen_port: args.port,
        dry_run_privacy: args.dry_run_privacy,
        relay_url: args.relay,
    };

    if args.service {
        #[cfg(windows)]
        {
            return win_service::run_as_service(opts);
        }
        #[cfg(not(windows))]
        {
            anyhow::bail!("--service is only supported on Windows");
        }
    }

    run_interactive(opts)
}

fn run_interactive(opts: HostOptions) -> Result<()> {
    let tokio_rt = tokio::runtime::Runtime::new()?;
    tokio_rt.block_on(async move {
        let rt = HostRuntime::new(opts)?;
        let snap = rt.status();
        let bound = start_host_server(rt).await?;
        println!(
            "VeloDesk Host ready | ID={} | TempCode={} | Listen=ws://{}/ws | Monitors={} | Encoders={:?}",
            snap.device_id,
            snap.temp_code,
            bound,
            snap.monitors.len(),
            snap.encoders
        );

        tokio::signal::ctrl_c().await?;
        Ok(())
    })
}

#[cfg(windows)]
mod win_service {
    use anyhow::Result;
    use std::ffi::OsString;
    use std::sync::{mpsc, OnceLock};
    use std::time::Duration;
    use tracing::{error, info};
    use velodesk_host::{start_host_server, HostOptions, HostRuntime};
    use windows_service::service::{
        ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
        ServiceType,
    };
    use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
    use windows_service::{define_windows_service, service_dispatcher};

    pub const SERVICE_NAME: &str = "VeloDeskHost";
    static SERVICE_OPTS: OnceLock<HostOptions> = OnceLock::new();

    define_windows_service!(ffi_service_main, service_main);

    pub fn run_as_service(opts: HostOptions) -> Result<()> {
        let _ = SERVICE_OPTS.set(opts);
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

    fn run_service_inner() -> Result<()> {
        let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>();

        let status_handle =
            service_control_handler::register(SERVICE_NAME, move |control_event| match control_event
            {
                ServiceControl::Stop | ServiceControl::Shutdown => {
                    let _ = shutdown_tx.send(());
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

        let opts = SERVICE_OPTS.get().cloned().unwrap_or_default();
        let tokio_rt = match tokio::runtime::Runtime::new() {
            Ok(rt) => rt,
            Err(e) => {
                let _ = status_handle.set_service_status(make_status(
                    ServiceState::Stopped,
                    ServiceControlAccept::empty(),
                    ServiceExitCode::ServiceSpecific(1),
                    Duration::default(),
                ));
                return Err(e.into());
            }
        };

        let host_rt = match tokio_rt.block_on(async {
            let rt = HostRuntime::new(opts)?;
            let snap = rt.status();
            let bound = start_host_server(rt.clone()).await?;
            info!(
                "VeloDeskHost Windows Service listening on ws://{bound}/ws (ID={})",
                snap.device_id
            );
            Ok::<_, anyhow::Error>(rt)
        }) {
            Ok(rt) => rt,
            Err(e) => {
                let _ = status_handle.set_service_status(make_status(
                    ServiceState::Stopped,
                    ServiceControlAccept::empty(),
                    ServiceExitCode::ServiceSpecific(2),
                    Duration::default(),
                ));
                return Err(e);
            }
        };

        status_handle.set_service_status(make_status(
            ServiceState::Running,
            ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
            ServiceExitCode::Win32(0),
            Duration::default(),
        ))?;

        let _ = shutdown_rx.recv();

        let _ = status_handle.set_service_status(make_status(
            ServiceState::StopPending,
            ServiceControlAccept::empty(),
            ServiceExitCode::Win32(0),
            Duration::from_secs(5),
        ));

        host_rt.disconnect_all_sessions();
        drop(tokio_rt);

        status_handle.set_service_status(make_status(
            ServiceState::Stopped,
            ServiceControlAccept::empty(),
            ServiceExitCode::Win32(0),
            Duration::default(),
        ))?;
        Ok(())
    }
}
