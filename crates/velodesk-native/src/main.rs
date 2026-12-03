#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod decoder;
mod fonts;
mod input;
mod net;
mod probe;
mod registry;
mod theme;
mod updater;
mod views;

use app::VeloDeskApp;
use clap::Parser;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;
use velodesk_host::{start_host_server, HostOptions, HostRuntime};

#[derive(Debug, Parser)]
#[command(
    name = "velodesk-native",
    about = "VeloDesk ultra-low-RAM pure-Rust native remote desktop (Host + Controller)"
)]
struct Cli {
    /// Override embedded host WebSocket listen port (default from config: 19770)
    #[arg(long)]
    port: Option<u16>,

    /// Run embedded host privacy curtain in dry-run mode (safe for local testing)
    #[arg(long, default_value_t = false)]
    dry_run_privacy: bool,

    /// Optional relay WebSocket base URL for embedded host
    #[arg(long)]
    relay: Option<String>,

    /// Disable embedded host server (run as pure controller only)
    #[arg(long, default_value_t = false)]
    no_host: bool,
}

fn main() -> eframe::Result<()> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .try_init();

    let cli = Cli::parse();

    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .thread_name("velodesk-native-rt")
            .build()
            .expect("failed to initialize tokio runtime"),
    );

    let host_bound_shared: Arc<Mutex<Option<Result<SocketAddr, String>>>> =
        Arc::new(Mutex::new(None));
    let mut initial_host_error: Option<String> = None;

    let host = if cli.no_host {
        None
    } else {
        match HostRuntime::new(HostOptions {
            listen_port: cli.port,
            dry_run_privacy: cli.dry_run_privacy,
            relay_url: cli.relay,
        }) {
            Ok(h) => {
                let h_serve = Arc::clone(&h);
                let bound_slot = Arc::clone(&host_bound_shared);
                rt.spawn(async move {
                    match start_host_server(h_serve).await {
                        Ok(addr) => {
                            info!("embedded VeloDesk host running on ws://{addr}/ws");
                            if let Ok(mut g) = bound_slot.lock() {
                                *g = Some(Ok(addr));
                            }
                        }
                        Err(e) => {
                            error!("embedded VeloDesk host server failed: {e}");
                            if let Ok(mut g) = bound_slot.lock() {
                                *g = Some(Err(e.to_string()));
                            }
                        }
                    }
                });
                Some(h)
            }
            Err(e) => {
                error!("failed to initialize HostRuntime: {e}");
                initial_host_error = Some(e.to_string());
                None
            }
        }
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("VeloDesk Native")
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([820.0, 540.0]),
        ..Default::default()
    };

    eframe::run_native(
        "VeloDesk Native",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(VeloDeskApp::new(
                cc,
                Arc::clone(&rt),
                host,
                host_bound_shared,
                initial_host_error,
            )))
        }),
    )
}
