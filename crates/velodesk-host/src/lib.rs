pub mod features;

use anyhow::Result;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use features::app_isolation_service::AppIsolationService;
use features::input_guard::InputGuardService;
use features::privacy_service::PrivacyService;
use features::terminal_service::TerminalService;
use features::video_stream::VideoStreamService;
use features::FeatureRouter;
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message as TungMessage;
use tracing::{error, info, warn};
use velodesk_core::config::{load_host_config, save_host_config, HostPersistentConfig};
use velodesk_core::encoder::probe_available_encoders;
use velodesk_core::platform::{
    create_capturer, create_input_injector, create_privacy_controller,
};
use velodesk_core::privacy::{PrivacyManager, PrivacyRuntime};
use velodesk_core::{create_window_manager, ScreenCapturer, WindowManager};
use velodesk_proto::{ControlMessage, MonitorInfo, PrivacyConfig, UnlockCapabilityStatus};

#[derive(Debug, Clone)]
pub struct HostOptions {
    pub listen_port: Option<u16>,
    pub dry_run_privacy: bool,
    pub relay_url: Option<String>,
}

impl Default for HostOptions {
    fn default() -> Self {
        Self {
            listen_port: None,
            dry_run_privacy: false,
            relay_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveSessionInfo {
    pub session_id: u64,
    pub client_name: String,
    pub subscribed_monitors: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostStatusSnapshot {
    pub device_id: String,
    pub host_name: String,
    pub os: String,
    pub listen_port: u16,
    pub temp_code: String,
    pub has_permanent_password: bool,
    pub relay_url: Option<String>,
    pub monitors: Vec<MonitorInfo>,
    pub encoders: Vec<String>,
    pub privacy: PrivacyConfig,
    pub active_curtain: bool,
    pub local_input_blocked: bool,
    pub unlock_status: UnlockCapabilityStatus,
    pub active_sessions: Vec<ActiveSessionInfo>,
}

#[derive(Debug, Clone)]
pub enum OutboundPacket {
    Text(String),
    Binary(Arc<Vec<u8>>),
    Close,
}

pub(crate) struct SessionSlot {
    pub(crate) client_name: String,
    pub(crate) tx: mpsc::Sender<OutboundPacket>,
    pub(crate) monitors: HashSet<u16>,
}

pub struct HostRuntime {
    config: Arc<Mutex<HostPersistentConfig>>,
    listen_port_override: Option<u16>,
    relay_url_override: Option<String>,
    capturer: Arc<dyn ScreenCapturer>,
    #[allow(dead_code)]
    window_mgr: Arc<dyn WindowManager>,
    encoders: Vec<String>,
    sessions: Arc<Mutex<HashMap<u64, SessionSlot>>>,
    router: Arc<FeatureRouter>,
    next_session_id: AtomicU64,
    running: AtomicBool,
}

impl HostRuntime {
    pub fn new(opts: HostOptions) -> Result<Arc<Self>> {
        let cfg = load_host_config()?;
        let capturer = create_capturer()?;
        let window_mgr = create_window_manager(capturer.clone())?;
        let input = create_input_injector(capturer.clone())?;
        let privacy_ctrl = create_privacy_controller();
        let privacy_mgr = Arc::new(PrivacyManager::new(
            privacy_ctrl,
            cfg.privacy,
            opts.dry_run_privacy,
        ));
        let encoders = probe_available_encoders();

        let config = Arc::new(Mutex::new(cfg));
        let sessions = Arc::new(Mutex::new(HashMap::new()));

        let video = VideoStreamService::new(
            Arc::clone(&capturer),
            Arc::clone(&window_mgr),
            Arc::clone(&sessions),
        );
        let input_guard =
            InputGuardService::new(input, Arc::clone(&window_mgr), opts.dry_run_privacy);
        let privacy = PrivacyService::new(
            Arc::clone(&config),
            privacy_mgr,
            Arc::clone(&sessions),
        );
        let terminal = TerminalService::new();
        let app_isolation =
            AppIsolationService::new(Arc::clone(&capturer), Arc::clone(&window_mgr));

        let router = Arc::new(FeatureRouter::new(
            video,
            input_guard,
            privacy,
            terminal,
            app_isolation,
        ));

        Ok(Arc::new(Self {
            config,
            listen_port_override: opts.listen_port,
            relay_url_override: opts.relay_url,
            capturer,
            window_mgr,
            encoders,
            sessions,
            router,
            next_session_id: AtomicU64::new(1),
            running: AtomicBool::new(false),
        }))
    }

    pub fn listen_port(&self) -> u16 {
        self.listen_port_override
            .unwrap_or_else(|| self.config.lock().unwrap().listen_port)
    }

    pub fn effective_relay_url(&self) -> Option<String> {
        self.relay_url_override
            .clone()
            .or_else(|| self.config.lock().unwrap().relay_url.clone())
    }

    pub fn list_monitors(&self) -> Result<Vec<MonitorInfo>> {
        self.capturer.enumerate_monitors()
    }

    pub fn status(&self) -> HostStatusSnapshot {
        let cfg = self.config.lock().unwrap().clone();
        let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
        let pr = self.router.privacy.current_state();
        let unlock_status = self.router.privacy.unlock_status();
        let sessions = self
            .sessions
            .lock()
            .unwrap()
            .iter()
            .map(|(id, s)| ActiveSessionInfo {
                session_id: *id,
                client_name: s.client_name.clone(),
                subscribed_monitors: s.monitors.iter().copied().collect(),
            })
            .collect();

        HostStatusSnapshot {
            device_id: cfg.device_id,
            host_name: cfg.host_name,
            os: std::env::consts::OS.to_string(),
            listen_port: self.listen_port(),
            temp_code: cfg.temp_code,
            has_permanent_password: cfg
                .permanent_password
                .as_ref()
                .map(|p| !p.is_empty())
                .unwrap_or(false),
            relay_url: self.effective_relay_url(),
            monitors,
            encoders: self.encoders.clone(),
            privacy: pr.config,
            active_curtain: pr.active_curtain,
            local_input_blocked: pr.local_input_blocked,
            unlock_status,
            active_sessions: sessions,
        }
    }

    pub fn rotate_temp_code(&self) -> Result<String> {
        let code_num: u32 = rand::rng().random_range(100_000..999_999);
        let code = format!("{code_num}");
        let mut cfg = self.config.lock().unwrap();
        cfg.temp_code = code.clone();
        save_host_config(&cfg)?;
        Ok(code)
    }

    pub fn set_permanent_password(&self, password: Option<String>) -> Result<()> {
        let mut cfg = self.config.lock().unwrap();
        cfg.permanent_password = password.filter(|s| !s.is_empty());
        save_host_config(&cfg)?;
        Ok(())
    }

    pub fn set_relay_url(&self, relay_url: Option<String>) -> Result<()> {
        let mut cfg = self.config.lock().unwrap();
        cfg.relay_url = relay_url.filter(|s| !s.trim().is_empty());
        save_host_config(&cfg)?;
        Ok(())
    }

    pub fn update_privacy(&self, new_cfg: PrivacyConfig) -> Result<PrivacyRuntime> {
        self.router.privacy.update_privacy(new_cfg)
    }

    pub fn disconnect_all_sessions(&self) {
        let txs: Vec<mpsc::Sender<OutboundPacket>> = self
            .sessions
            .lock()
            .unwrap()
            .values()
            .map(|s| s.tx.clone())
            .collect();
        for tx in txs {
            let _ = tx.try_send(OutboundPacket::Close);
        }
    }

    fn verify_access_code(&self, candidate: &str) -> bool {
        let cfg = self.config.lock().unwrap();
        if candidate == cfg.temp_code {
            return true;
        }
        if let Some(ref perm) = cfg.permanent_password {
            if !perm.is_empty() && candidate == perm {
                return true;
            }
        }
        false
    }

    fn register_session(
        &self,
        client_name: String,
        tx: mpsc::Sender<OutboundPacket>,
    ) -> (u64, PrivacyRuntime) {
        let session_id = self.next_session_id.fetch_add(1, Ordering::SeqCst);
        let was_empty = {
            let mut sessions = self.sessions.lock().unwrap();
            let empty = sessions.is_empty();
            sessions.insert(
                session_id,
                SessionSlot {
                    client_name,
                    tx,
                    monitors: HashSet::new(),
                },
            );
            empty
        };
        let runtime = if was_empty {
            self.router.privacy.on_first_session_connected()
        } else {
            self.router.privacy.current_state()
        };
        (session_id, runtime)
    }

    fn unregister_session(&self, session_id: u64) {
        {
            let mut sessions = self.sessions.lock().unwrap();
            sessions.remove(&session_id);
        }
        self.router.on_session_disconnected(session_id);

        let is_now_empty = self.sessions.lock().unwrap().is_empty();
        if is_now_empty {
            self.router.privacy.on_last_session_disconnected();
        }
    }
}

struct NoDelayTcpListener(tokio::net::TcpListener);

impl axum::serve::Listener for NoDelayTcpListener {
    type Io = tokio::net::TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            match self.0.accept().await {
                Ok((stream, addr)) => {
                    let _ = stream.set_nodelay(true);
                    return (stream, addr);
                }
                Err(e) => {
                    warn!("tcp accept error: {e}");
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.0.local_addr()
    }
}

pub async fn start_host_server(rt: Arc<HostRuntime>) -> Result<SocketAddr> {
    if rt.running.swap(true, Ordering::SeqCst) {
        anyhow::bail!("host server already running");
    }

    let port = rt.listen_port();
    let app = build_host_router(Arc::clone(&rt));

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = NoDelayTcpListener(tokio::net::TcpListener::bind(addr).await?);
    let bound_addr = listener.0.local_addr()?;
    info!("VeloDesk host listening on ws://{bound_addr}/ws (TCP_NODELAY)");

    let rt_serve = Arc::clone(&rt);
    tokio::spawn(async move {
        if let Err(e) = axum::serve(listener, app).await {
            error!("host server error: {e}");
        }
        rt_serve.running.store(false, Ordering::SeqCst);
    });

    if let Some(relay_url) = rt.effective_relay_url() {
        let rt_relay = Arc::clone(&rt);
        tokio::spawn(async move {
            run_relay_connector(rt_relay, relay_url).await;
        });
    }

    Ok(bound_addr)
}

fn build_host_router(rt: Arc<HostRuntime>) -> Router {
    Router::new()
        .route("/ws", get(ws_handler))
        .route("/health", get(health_handler).options(health_options_handler))
        .with_state(rt)
}

fn health_cors_headers() -> [(axum::http::HeaderName, &'static str); 4] {
    [
        (axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (axum::http::header::ACCESS_CONTROL_ALLOW_METHODS, "GET, OPTIONS"),
        (axum::http::header::ACCESS_CONTROL_ALLOW_HEADERS, "*"),
        (axum::http::header::CACHE_CONTROL, "no-store"),
    ]
}

async fn health_handler(State(rt): State<Arc<HostRuntime>>) -> impl IntoResponse {
    (health_cors_headers(), Json(rt.status()))
}

async fn health_options_handler() -> impl IntoResponse {
    (axum::http::StatusCode::NO_CONTENT, health_cors_headers())
}

async fn ws_handler(ws: WebSocketUpgrade, State(rt): State<Arc<HostRuntime>>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_axum_ws(socket, rt))
}

async fn send_auth_handshake(
    rt: &Arc<HostRuntime>,
    access_code: &str,
    client_name: String,
    out_tx: &mpsc::Sender<OutboundPacket>,
) -> Option<u64> {
    if rt.verify_access_code(access_code) {
        let (sid, pr) = rt.register_session(client_name, out_tx.clone());
        let snap = rt.status();
        let ok_msg = ControlMessage::AuthOk {
            host_id: snap.device_id,
            host_name: snap.host_name,
            os: snap.os,
            monitors: snap.monitors,
            encoders: snap.encoders,
            privacy: pr.config,
            unlock_status: snap.unlock_status,
        };
        if let Ok(json) = serde_json::to_string(&ok_msg) {
            let _ = out_tx.send(OutboundPacket::Text(json)).await;
        }
        let ps = ControlMessage::PrivacyStatus {
            active_curtain: pr.active_curtain,
            local_input_blocked: pr.local_input_blocked,
            config: pr.config,
            note: pr.last_note,
        };
        if let Ok(json) = serde_json::to_string(&ps) {
            let _ = out_tx.send(OutboundPacket::Text(json)).await;
        }
        Some(sid)
    } else {
        let err_msg = ControlMessage::AuthError {
            reason: "访问密码错误".into(),
        };
        if let Ok(json) = serde_json::to_string(&err_msg) {
            let _ = out_tx.send(OutboundPacket::Text(json)).await;
        }
        let _ = out_tx.send(OutboundPacket::Close).await;
        None
    }
}

async fn handle_axum_ws(socket: WebSocket, rt: Arc<HostRuntime>) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (out_tx, mut out_rx) = mpsc::channel::<OutboundPacket>(128);

    let send_task = tokio::spawn(async move {
        while let Some(pkt) = out_rx.recv().await {
            match pkt {
                OutboundPacket::Text(t) => {
                    if ws_tx.send(Message::Text(t.into())).await.is_err() {
                        break;
                    }
                }
                OutboundPacket::Binary(b) => {
                    if ws_tx.send(Message::Binary((*b).clone().into())).await.is_err() {
                        break;
                    }
                }
                OutboundPacket::Close => {
                    let _ = ws_tx.close().await;
                    break;
                }
            }
        }
    });

    let mut authed_session_id: Option<u64> = None;

    while let Some(Ok(msg)) = ws_rx.next().await {
        let Message::Text(text) = msg else {
            if matches!(msg, Message::Close(_)) {
                break;
            }
            continue;
        };

        let Ok(ctrl) = serde_json::from_str::<ControlMessage>(&text) else {
            continue;
        };

        let Some(sid) = authed_session_id else {
            if let ControlMessage::Auth {
                access_code,
                client_name,
                ..
            } = ctrl
            {
                if let Some(sid) = send_auth_handshake(&rt, &access_code, client_name, &out_tx).await {
                    authed_session_id = Some(sid);
                } else {
                    break;
                }
            }
            continue;
        };

        rt.router.dispatch(sid, ctrl, &out_tx).await;
    }

    if let Some(sid) = authed_session_id {
        rt.unregister_session(sid);
    }
    send_task.abort();
}

#[derive(Debug, Deserialize)]
struct RelayCommand {
    #[serde(rename = "type")]
    kind: String,
    channel_id: Option<String>,
}

async fn run_relay_connector(rt: Arc<HostRuntime>, relay_base: String) {
    let base = relay_base.trim_end_matches('/');
    loop {
        let snap = rt.status();
        let reg_url = format!("{base}/ws/host/{}", snap.device_id);
        match tokio_tungstenite::connect_async_with_config(&reg_url, None, true).await {
            Ok((ws, _)) => {
                info!("connected to relay at {reg_url}");
                let (mut tx, mut rx) = ws.split();
                let reg_payload = serde_json::json!({
                    "type": "register",
                    "device_id": snap.device_id,
                    "host_name": snap.host_name,
                    "os": snap.os,
                    "monitors": snap.monitors,
                    "listen_port": snap.listen_port,
                });
                let _ = tx.send(TungMessage::Text(reg_payload.to_string().into())).await;

                while let Some(Ok(msg)) = rx.next().await {
                    if let TungMessage::Text(txt) = msg {
                        if let Ok(cmd) = serde_json::from_str::<RelayCommand>(&txt) {
                            if cmd.kind == "open_tunnel" {
                                if let Some(cid) = cmd.channel_id {
                                    let rt_c = Arc::clone(&rt);
                                    let tunnel_url = format!("{base}/ws/tunnel/{cid}");
                                    tokio::spawn(async move {
                                        handle_relay_tunnel(rt_c, tunnel_url).await;
                                    });
                                }
                            }
                        }
                    }
                }
                warn!("relay connection closed, reconnecting...");
            }
            Err(e) => {
                warn!("relay connect failed ({e}), retrying in 5s");
            }
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

async fn handle_relay_tunnel(rt: Arc<HostRuntime>, tunnel_url: String) {
    let Ok((ws, _)) = tokio_tungstenite::connect_async_with_config(&tunnel_url, None, true).await
    else {
        return;
    };
    let (mut ws_tx, mut ws_rx) = ws.split();
    let (out_tx, mut out_rx) = mpsc::channel::<OutboundPacket>(128);

    let send_task = tokio::spawn(async move {
        while let Some(pkt) = out_rx.recv().await {
            match pkt {
                OutboundPacket::Text(t) => {
                    if ws_tx.send(TungMessage::Text(t.into())).await.is_err() {
                        break;
                    }
                }
                OutboundPacket::Binary(b) => {
                    if ws_tx
                        .send(TungMessage::Binary((*b).clone().into()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
                OutboundPacket::Close => {
                    let _ = ws_tx.close().await;
                    break;
                }
            }
        }
    });

    let mut authed_session_id: Option<u64> = None;

    while let Some(Ok(msg)) = ws_rx.next().await {
        let TungMessage::Text(text) = msg else {
            if matches!(msg, TungMessage::Close(_)) {
                break;
            }
            continue;
        };
        let Ok(ctrl) = serde_json::from_str::<ControlMessage>(&text) else {
            continue;
        };
        let Some(sid) = authed_session_id else {
            if let ControlMessage::Auth {
                access_code,
                client_name,
                ..
            } = ctrl
            {
                if let Some(sid) = send_auth_handshake(&rt, &access_code, client_name, &out_tx).await {
                    authed_session_id = Some(sid);
                } else {
                    break;
                }
            }
            continue;
        };
        rt.router.dispatch(sid, ctrl, &out_tx).await;
    }

    if let Some(sid) = authed_session_id {
        rt.unregister_session(sid);
    }
    send_task.abort();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use velodesk_core::capture::RawFrame;
    use velodesk_core::InputInjector;
    use velodesk_proto::{IsolateMode, MouseButtonKind, WindowInfo};

    struct MockCapturer {
        monitors: Vec<MonitorInfo>,
    }

    impl ScreenCapturer for MockCapturer {
        fn enumerate_monitors(&self) -> Result<Vec<MonitorInfo>> {
            Ok(self.monitors.clone())
        }

        fn capture_monitor_into(&self, monitor_id: u16, out: &mut RawFrame) -> Result<()> {
            out.monitor_id = monitor_id;
            out.width = 640;
            out.height = 360;
            out.bgra.resize(640 * 360 * 4, 0);
            Ok(())
        }
    }

    #[derive(Default)]
    struct MockInput {
        abs_moves: Mutex<Vec<(u16, f64, f64)>>,
        px_moves: Mutex<Vec<(i32, i32)>>,
        px_buttons: Mutex<Vec<(MouseButtonKind, bool, i32, i32)>>,
        keys: Mutex<Vec<(String, bool)>>,
        typed_texts: Mutex<Vec<String>>,
        wheels: AtomicUsize,
    }

    impl InputInjector for MockInput {
        fn mouse_move_abs(&self, monitor_id: u16, norm_x: f64, norm_y: f64) -> Result<()> {
            self.abs_moves.lock().unwrap().push((monitor_id, norm_x, norm_y));
            Ok(())
        }
        fn mouse_move_px(&self, px: i32, py: i32) -> Result<()> {
            self.px_moves.lock().unwrap().push((px, py));
            Ok(())
        }
        fn mouse_move_rel(&self, _dx: i32, _dy: i32) -> Result<()> {
            Ok(())
        }
        fn mouse_button(
            &self,
            _monitor_id: u16,
            _button: MouseButtonKind,
            _down: bool,
            _norm_x: f64,
            _norm_y: f64,
        ) -> Result<()> {
            Ok(())
        }
        fn mouse_button_px(
            &self,
            button: MouseButtonKind,
            down: bool,
            px: i32,
            py: i32,
        ) -> Result<()> {
            self.px_buttons
                .lock()
                .unwrap()
                .push((button, down, px, py));
            Ok(())
        }
        fn mouse_wheel(&self, _delta_x: f64, _delta_y: f64) -> Result<()> {
            self.wheels.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn key_event(&self, code: &str, down: bool) -> Result<()> {
            self.keys.lock().unwrap().push((code.to_string(), down));
            Ok(())
        }
        fn type_text(&self, text: &str) -> Result<()> {
            self.typed_texts.lock().unwrap().push(text.to_string());
            Ok(())
        }
    }

    struct MockWindowMgr {
        windows: Mutex<Vec<WindowInfo>>,
        moved: Mutex<Vec<(u64, u16, bool)>>,
        restored: Mutex<Vec<u64>>,
        focused: Mutex<Vec<u64>>,
    }

    impl MockWindowMgr {
        fn sample() -> Self {
            Self {
                windows: Mutex::new(vec![WindowInfo {
                    id: 777,
                    title: "Code Editor".into(),
                    process_name: "code.exe".into(),
                    x: 200,
                    y: 100,
                    width: 1001,
                    height: 501,
                    monitor_id: 0,
                    is_minimized: false,
                }]),
                moved: Mutex::new(Vec::new()),
                restored: Mutex::new(Vec::new()),
                focused: Mutex::new(Vec::new()),
            }
        }
    }

    impl WindowManager for MockWindowMgr {
        fn list_windows(&self) -> Result<Vec<WindowInfo>> {
            Ok(self.windows.lock().unwrap().clone())
        }
        fn get_window_info(&self, window_id: u64) -> Result<Option<WindowInfo>> {
            Ok(self
                .windows
                .lock()
                .unwrap()
                .iter()
                .find(|w| w.id == window_id)
                .cloned())
        }
        fn move_window_to_monitor(
            &self,
            window_id: u64,
            monitor: &MonitorInfo,
            fullscreen: bool,
        ) -> Result<WindowInfo> {
            self.moved
                .lock()
                .unwrap()
                .push((window_id, monitor.id, fullscreen));
            let mut list = self.windows.lock().unwrap();
            let win = list
                .iter_mut()
                .find(|w| w.id == window_id)
                .ok_or_else(|| anyhow::anyhow!("missing window"))?;
            win.monitor_id = monitor.id;
            win.x = monitor.x;
            win.y = monitor.y;
            Ok(win.clone())
        }
        fn restore_window(&self, window_id: u64) -> Result<bool> {
            self.restored.lock().unwrap().push(window_id);
            Ok(true)
        }
        fn restore_all_windows(&self) -> Result<usize> {
            Ok(0)
        }
        fn capture_window_into(
            &self,
            _window_id: u64,
            monitor_id: u16,
            out: &mut RawFrame,
        ) -> Result<()> {
            out.monitor_id = monitor_id;
            out.width = 640;
            out.height = 360;
            out.bgra.resize(640 * 360 * 4, 0);
            Ok(())
        }
        fn focus_window(&self, window_id: u64) -> Result<()> {
            self.focused.lock().unwrap().push(window_id);
            Ok(())
        }
    }

    fn make_mock_monitors() -> Vec<MonitorInfo> {
        vec![
            MonitorInfo {
                id: 0,
                name: "Primary".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                refresh_hz: 60,
                scale: 1.0,
                is_primary: true,
                hdr_capable: false,
            },
            MonitorInfo {
                id: 1,
                name: "Secondary".into(),
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
                refresh_hz: 60,
                scale: 1.0,
                is_primary: false,
                hdr_capable: false,
            },
        ]
    }

    #[tokio::test]
    async fn view_only_blocks_all_input_and_direct_capture_maps_window_rect() {
        let capturer: Arc<dyn ScreenCapturer> = Arc::new(MockCapturer {
            monitors: make_mock_monitors(),
        });
        let win_mgr = Arc::new(MockWindowMgr::sample());
        let win_mgr_dyn: Arc<dyn WindowManager> = win_mgr.clone();
        let mock_input = Arc::new(MockInput::default());
        let input_dyn: Arc<dyn InputInjector> = mock_input.clone();

        let sessions = Arc::new(Mutex::new(HashMap::new()));
        let video = VideoStreamService::new(capturer.clone(), win_mgr_dyn.clone(), sessions);
        let guard = InputGuardService::new(input_dyn, win_mgr_dyn.clone(), true);
        let isolation = AppIsolationService::new(capturer, win_mgr_dyn);

        let (tx, mut rx) = mpsc::channel(32);

        // Enable view-only
        guard.set_view_only(1, true, &tx);
        let pkt = rx.recv().await.unwrap();
        match pkt {
            OutboundPacket::Text(t) => {
                assert!(t.contains("\"type\":\"view_only_status\""));
                assert!(t.contains("\"enabled\":true"));
            }
            _ => panic!("expected text"),
        }

        // All inputs must be dropped while view_only is enabled
        guard.handle_mouse_move(1, 0, 0.5, 0.5, 0, 0, false, &video, &isolation);
        guard.handle_mouse_button(1, 0, MouseButtonKind::Left, true, 0.5, 0.5, &video, &isolation);
        guard.handle_mouse_wheel(1, 0.0, 120.0);
        guard.handle_key_event(1, "KeyA", true);
        guard.handle_text_input(1, "blocked_text");
        guard.handle_system_action(1, velodesk_proto::SystemActionKind::LockDesktop, &tx);
        assert!(mock_input.abs_moves.lock().unwrap().is_empty());
        assert!(mock_input.px_moves.lock().unwrap().is_empty());
        assert!(mock_input.keys.lock().unwrap().is_empty());
        assert!(mock_input.typed_texts.lock().unwrap().is_empty());
        assert_eq!(mock_input.wheels.load(Ordering::SeqCst), 0);
        assert!(rx.try_recv().is_err());

        // Disable view-only and activate DirectWindowCapture for window 777 (rect: x=200, y=100, w=1001, h=501)
        guard.set_view_only(1, false, &tx);
        let _ = rx.recv().await;

        guard.handle_text_input(1, "你好VeloDesk");
        assert_eq!(
            *mock_input.typed_texts.lock().unwrap(),
            vec!["你好VeloDesk".to_string()]
        );

        guard.handle_system_action(1, velodesk_proto::SystemActionKind::LockDesktop, &tx);
        let action_pkt = rx.recv().await.unwrap();
        match action_pkt {
            OutboundPacket::Text(t) => {
                assert!(t.contains("\"type\":\"error\""));
                assert!(t.contains("dry-run: lock_desktop"));
            }
            _ => panic!("expected system action feedback text"),
        }

        isolation.isolate_app(1, 777, IsolateMode::DirectWindowCapture, &video, &tx);
        let status_pkt = rx.recv().await.unwrap();
        match status_pkt {
            OutboundPacket::Text(t) => {
                assert!(t.contains("\"type\":\"app_isolation_status\""));
                assert!(t.contains("\"kind\":\"direct_window_capture\""));
            }
            _ => panic!("expected isolation status"),
        }

        // Send normalized (0.5, 0.5) -> expected screen pixel: (200 + 500, 100 + 250) = (700, 350)
        guard.handle_mouse_move(1, 0, 0.5, 0.5, 0, 0, false, &video, &isolation);
        guard.handle_mouse_button(1, 0, MouseButtonKind::Left, true, 0.5, 0.5, &video, &isolation);
        assert_eq!(*mock_input.px_moves.lock().unwrap(), vec![(700, 350)]);
        assert_eq!(
            *mock_input.px_buttons.lock().unwrap(),
            vec![(MouseButtonKind::Left, true, 700, 350)]
        );
        assert_eq!(*win_mgr.focused.lock().unwrap(), vec![777]);
    }

    #[tokio::test]
    async fn app_isolation_moves_and_auto_restores_on_disconnect() {
        let capturer: Arc<dyn ScreenCapturer> = Arc::new(MockCapturer {
            monitors: make_mock_monitors(),
        });
        let win_mgr = Arc::new(MockWindowMgr::sample());
        let win_mgr_dyn: Arc<dyn WindowManager> = win_mgr.clone();
        let sessions = Arc::new(Mutex::new(HashMap::new()));
        let video = VideoStreamService::new(capturer.clone(), win_mgr_dyn.clone(), sessions);
        let isolation = AppIsolationService::new(capturer, win_mgr_dyn);

        let (tx, mut rx) = mpsc::channel(32);

        isolation.list_windows(&tx);
        let list_pkt = rx.recv().await.unwrap();
        match list_pkt {
            OutboundPacket::Text(t) => {
                assert!(t.contains("\"type\":\"window_list\""));
                assert!(t.contains("Code Editor"));
            }
            _ => panic!("expected window list"),
        }

        isolation.isolate_app(
            42,
            777,
            IsolateMode::MoveToMonitor {
                monitor_id: 1,
                fullscreen: true,
            },
            &video,
            &tx,
        );
        let iso_pkt = rx.recv().await.unwrap();
        match iso_pkt {
            OutboundPacket::Text(t) => {
                assert!(t.contains("\"type\":\"app_isolation_status\""));
                assert!(t.contains("\"stream_monitor_id\":1"));
            }
            _ => panic!("expected isolation status"),
        }
        assert_eq!(*win_mgr.moved.lock().unwrap(), vec![(777, 1, true)]);

        // Disconnect session 42 -> must auto-restore window 777
        isolation.cleanup_session(42);
        assert_eq!(*win_mgr.restored.lock().unwrap(), vec![777]);
    }

    #[tokio::test]
    async fn terminal_service_streams_output_and_cleans_up_on_disconnect() {
        let term = TerminalService::new();
        let (tx, mut rx) = mpsc::channel(64);

        term.open(7, "t-1".into(), 80, 24, None, &tx);
        assert_eq!(term.active_count_for_session(7), 1);

        term.input(7, "t-1", "echo VELODESK_HOST_TERM_OK\r\n");

        let mut saw_marker = false;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        while tokio::time::Instant::now() < deadline {
            if let Ok(Some(OutboundPacket::Text(json))) =
                tokio::time::timeout(Duration::from_millis(300), rx.recv()).await
            {
                if let Ok(ControlMessage::TermOutput { term_id, data }) =
                    serde_json::from_str::<ControlMessage>(&json)
                {
                    if term_id == "t-1" && data.contains("VELODESK_HOST_TERM_OK") {
                        saw_marker = true;
                        break;
                    }
                }
            }
        }
        assert!(saw_marker, "expected TermOutput containing VELODESK_HOST_TERM_OK");

        term.cleanup_session(7);
        assert_eq!(term.active_count_for_session(7), 0);
    }

    #[test]
    fn cli_overrides_do_not_overwrite_persisted_config() {
        let rt = HostRuntime::new(HostOptions {
            listen_port: Some(19799),
            dry_run_privacy: true,
            relay_url: Some("ws://127.0.0.1:19780".into()),
        })
        .unwrap();
        assert_eq!(rt.listen_port(), 19799);
        assert_eq!(rt.status().listen_port, 19799);
        assert_eq!(rt.effective_relay_url().as_deref(), Some("ws://127.0.0.1:19780"));
        let persisted = load_host_config().unwrap();
        assert_ne!(persisted.listen_port, 19799);
    }

    #[tokio::test]
    async fn health_endpoint_returns_cors_headers_and_snapshot() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let rt = HostRuntime::new(HostOptions {
            listen_port: Some(0),
            dry_run_privacy: true,
            relay_url: None,
        })
        .unwrap();
        let app = build_host_router(Arc::clone(&rt));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream
            .write_all(b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.unwrap();
        let resp = String::from_utf8_lossy(&raw);
        let (head, body) = resp.split_once("\r\n\r\n").expect("valid HTTP response");
        let head_lower = head.to_ascii_lowercase();
        assert!(head.starts_with("HTTP/1.1 200"));
        assert!(head_lower.contains("access-control-allow-origin: *"));
        assert!(head_lower.contains("access-control-allow-methods: get, options"));
        assert!(head_lower.contains("access-control-allow-headers: *"));
        assert!(head_lower.contains("cache-control: no-store"));

        let snap: HostStatusSnapshot = serde_json::from_str(body).expect("valid HostStatusSnapshot JSON");
        assert_eq!(snap.device_id, rt.status().device_id);

        // Verify OPTIONS preflight
        let mut opt_stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        opt_stream
            .write_all(b"OPTIONS /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut opt_raw = Vec::new();
        opt_stream.read_to_end(&mut opt_raw).await.unwrap();
        let opt_resp = String::from_utf8_lossy(&opt_raw);
        let opt_lower = opt_resp.to_ascii_lowercase();
        assert!(opt_resp.starts_with("HTTP/1.1 204"));
        assert!(opt_lower.contains("access-control-allow-origin: *"));

        server_task.abort();
    }

    #[tokio::test]
    async fn no_delay_tcp_listener_sets_tcp_nodelay_on_accept() {
        use axum::serve::Listener as _;

        let raw = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = raw.local_addr().unwrap();
        let mut listener = NoDelayTcpListener(raw);

        let client_fut = tokio::net::TcpStream::connect(addr);
        let (accept_res, client_res) = tokio::join!(listener.accept(), client_fut);
        let (server_stream, _peer) = accept_res;
        let _client_stream = client_res.unwrap();
        assert!(server_stream.nodelay().unwrap());
    }
}
