use std::sync::Arc;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;
use velodesk_core::config::{
    clear_unlock_credential, load_devices, load_shortcuts, save_devices, save_shortcuts,
    store_unlock_credential, SavedDevice, ShortcutItem,
};
use velodesk_host::{start_host_server, HostOptions, HostRuntime, HostStatusSnapshot};
use velodesk_proto::{MonitorInfo, PrivacyConfig};

struct AppState {
    host: Arc<HostRuntime>,
}

#[tauri::command]
fn get_host_status(state: State<'_, AppState>) -> HostStatusSnapshot {
    state.host.status()
}

#[tauri::command]
fn list_local_monitors(state: State<'_, AppState>) -> Result<Vec<MonitorInfo>, String> {
    state.host.list_monitors().map_err(|e| e.to_string())
}

#[tauri::command]
fn update_host_privacy(
    state: State<'_, AppState>,
    config: PrivacyConfig,
) -> Result<HostStatusSnapshot, String> {
    state
        .host
        .update_privacy(config)
        .map_err(|e| e.to_string())?;
    Ok(state.host.status())
}

#[tauri::command]
fn rotate_temp_code(state: State<'_, AppState>) -> Result<String, String> {
    state.host.rotate_temp_code().map_err(|e| e.to_string())
}

#[tauri::command]
fn set_permanent_password(
    state: State<'_, AppState>,
    password: Option<String>,
) -> Result<HostStatusSnapshot, String> {
    state
        .host
        .set_permanent_password(password)
        .map_err(|e| e.to_string())?;
    Ok(state.host.status())
}

#[tauri::command]
fn set_relay_url(
    state: State<'_, AppState>,
    relay_url: Option<String>,
) -> Result<HostStatusSnapshot, String> {
    state
        .host
        .set_relay_url(relay_url)
        .map_err(|e| e.to_string())?;
    Ok(state.host.status())
}

#[tauri::command]
fn set_unlock_credential_cmd(
    state: State<'_, AppState>,
    secret: String,
) -> Result<HostStatusSnapshot, String> {
    if secret.is_empty() {
        clear_unlock_credential().map_err(|e| e.to_string())?;
    } else {
        store_unlock_credential(&secret).map_err(|e| e.to_string())?;
    }
    Ok(state.host.status())
}

#[tauri::command]
fn disconnect_all_sessions(state: State<'_, AppState>) -> HostStatusSnapshot {
    state.host.disconnect_all_sessions();
    state.host.status()
}

#[tauri::command]
fn load_devices_cmd() -> Result<Vec<SavedDevice>, String> {
    load_devices().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_devices_cmd(devices: Vec<SavedDevice>) -> Result<(), String> {
    save_devices(&devices).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_shortcuts_cmd() -> Result<Vec<ShortcutItem>, String> {
    load_shortcuts().map_err(|e| e.to_string())
}

#[tauri::command]
fn save_shortcuts_cmd(items: Vec<ShortcutItem>) -> Result<(), String> {
    save_shortcuts(&items).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_monitor_window(
    app: AppHandle,
    label: String,
    route: String,
    title: String,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.set_focus();
        return Ok(());
    }

    let mut builder = WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(route.into()))
        .title(&title)
        .inner_size(width.unwrap_or(1120.0), height.unwrap_or(700.0))
        .min_inner_size(640.0, 420.0)
        .background_color(tauri::window::Color(11, 14, 20, 255));

    if let (Some(px), Some(py)) = (x, y) {
        builder = builder.position(px, py);
    }

    builder.build().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn focus_window(app: AppHandle, label: String) -> Result<(), String> {
    if let Some(win) = app.get_webview_window(&label) {
        win.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn close_window(app: AppHandle, label: String) -> Result<(), String> {
    if let Some(win) = app.get_webview_window(&label) {
        win.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn list_open_windows(app: AppHandle) -> Vec<String> {
    app.webview_windows().keys().cloned().collect()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .try_init();

    let host = HostRuntime::new(HostOptions::default()).expect("initialize HostRuntime");
    let host_for_setup = Arc::clone(&host);

    tauri::Builder::default()
        .manage(AppState { host })
        .setup(move |_app| {
            let h = Arc::clone(&host_for_setup);
            tauri::async_runtime::spawn(async move {
                match start_host_server(h).await {
                    Ok(addr) => info!("embedded VeloDesk host running on ws://{addr}/ws"),
                    Err(e) => error!("embedded host server failed: {e}"),
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_host_status,
            list_local_monitors,
            update_host_privacy,
            rotate_temp_code,
            set_permanent_password,
            set_relay_url,
            set_unlock_credential_cmd,
            disconnect_all_sessions,
            load_devices_cmd,
            save_devices_cmd,
            load_shortcuts_cmd,
            save_shortcuts_cmd,
            open_monitor_window,
            focus_window,
            close_window,
            list_open_windows,
        ])
        .run(tauri::generate_context!())
        .expect("error while running VeloDesk");
}
