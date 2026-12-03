use crate::decoder::has_ffmpeg;
use crate::fonts::install_cjk_fonts;
use crate::net::{spawn_remote_connection, NetEvent};
use crate::probe::{probe_device, probe_local_host_service, DeviceProbeState};
use crate::registry::HudActionId;
use crate::theme;
use crate::updater::{
    self, DownloadState, ReleaseAsset, UpdateCheckState, UpdateEvent,
};
use crate::views::home::{preset_to_str, render_home};
use crate::views::host_privacy::render_host_privacy;
use crate::views::session::{render_session, RemoteSession, TelemetrySnapshot};
use egui::{Color32, CornerRadius, Margin, RichText, Stroke};
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::{mpsc as std_mpsc, Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::runtime::Runtime;
use tracing::warn;
use velodesk_core::config::{
    load_devices, load_shortcuts, save_devices, save_shortcuts, SavedDevice, ShortcutItem,
};
use velodesk_host::{HostRuntime, HostStatusSnapshot};
use velodesk_proto::{CompressionMode, ControlMessage, StreamProfilePreset, VideoCodec};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainTab {
    Home,
    HostPrivacy,
}

#[derive(Debug, Clone)]
pub struct ConnectRequest {
    pub device_name: String,
    pub addr: String,
    pub access_code: String,
    pub preset: StreamProfilePreset,
    pub codec: VideoCodec,
    pub view_only: bool,
    pub open_terminal: bool,
}

#[derive(Debug)]
pub struct ProbeEvent {
    pub generation: u64,
    pub device_id: String,
    pub state: DeviceProbeState,
}

pub struct VeloDeskApp {
    pub rt: Arc<Runtime>,
    pub host: Option<Arc<HostRuntime>>,
    pub host_bound_addr: Option<SocketAddr>,
    pub host_bound_shared: Arc<Mutex<Option<Result<SocketAddr, String>>>>,
    pub host_error: Option<String>,
    pub external_service_snapshot: Option<HostStatusSnapshot>,
    pub external_service_port: u16,
    pub external_service_enabled: bool,
    svc_tx: std_mpsc::Sender<Option<HostStatusSnapshot>>,
    svc_rx: std_mpsc::Receiver<Option<HostStatusSnapshot>>,
    svc_probe_in_flight: bool,
    last_svc_probe_at: Option<Instant>,

    pub current_tab: MainTab,
    pub applied_dark_theme: bool,

    // Home quick connect form
    pub quick_addr: String,
    pub quick_code: String,
    pub quick_alias: String,
    pub quick_preset: StreamProfilePreset,
    pub quick_codec: VideoCodec,

    // Host settings inputs
    pub host_perm_password_input: String,
    pub host_unlock_secret_input: String,

    // Persisted lists
    pub devices: Vec<SavedDevice>,
    pub shortcuts: Vec<ShortcutItem>,

    // Device online/offline probing
    pub device_probes: HashMap<String, DeviceProbeState>,
    probe_tx: std_mpsc::Sender<ProbeEvent>,
    probe_rx: std_mpsc::Receiver<ProbeEvent>,
    probe_generation: u64,
    pub probe_in_flight: usize,
    last_probe_at: Option<Instant>,

    // Active remote session
    pub session: Option<RemoteSession>,

    // GitHub Releases auto-updater
    pub update_mirror_url: String,
    pub update_state: UpdateCheckState,
    pub update_download: DownloadState,
    update_tx: std_mpsc::Sender<UpdateEvent>,
    update_rx: std_mpsc::Receiver<UpdateEvent>,

    // Toast notification (message, expiry)
    pub toast: Option<(String, Instant)>,
    pub last_error_banner: Option<String>,
}

impl VeloDeskApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        rt: Arc<Runtime>,
        host: Option<Arc<HostRuntime>>,
        host_bound_shared: Arc<Mutex<Option<Result<SocketAddr, String>>>>,
        initial_host_error: Option<String>,
        initial_external_service: Option<HostStatusSnapshot>,
        external_service_port: u16,
        external_service_enabled: bool,
    ) -> Self {
        install_cjk_fonts(&cc.egui_ctx);
        theme::apply_light_theme(&cc.egui_ctx);

        let devices = load_devices().unwrap_or_default();
        let shortcuts = load_shortcuts().unwrap_or_default();
        let default_codec = if has_ffmpeg() {
            VideoCodec::H264
        } else {
            VideoCodec::Mjpeg
        };
        let (probe_tx, probe_rx) = std_mpsc::channel();
        let (update_tx, update_rx) = std_mpsc::channel();
        let (svc_tx, svc_rx) = std_mpsc::channel();

        let mut app = Self {
            rt,
            host,
            host_bound_addr: None,
            host_bound_shared,
            host_error: initial_host_error,
            external_service_snapshot: initial_external_service,
            external_service_port,
            external_service_enabled,
            svc_tx,
            svc_rx,
            svc_probe_in_flight: false,
            last_svc_probe_at: Some(Instant::now()),
            current_tab: MainTab::Home,
            applied_dark_theme: false,
            quick_addr: "127.0.0.1:19770".to_string(),
            quick_code: String::new(),
            quick_alias: String::new(),
            quick_preset: StreamProfilePreset::Balanced,
            quick_codec: default_codec,
            host_perm_password_input: String::new(),
            host_unlock_secret_input: String::new(),
            devices,
            shortcuts,
            device_probes: HashMap::new(),
            probe_tx,
            probe_rx,
            probe_generation: 0,
            probe_in_flight: 0,
            last_probe_at: None,
            session: None,
            update_mirror_url: String::new(),
            update_state: UpdateCheckState::Idle,
            update_download: DownloadState::Idle,
            update_tx,
            update_rx,
            toast: None,
            last_error_banner: None,
        };
        app.trigger_device_probes(&cc.egui_ctx, true);
        app
    }

    pub fn host_snapshot(&self) -> Option<HostStatusSnapshot> {
        self.host
            .as_ref()
            .map(|h| h.status())
            .or_else(|| self.external_service_snapshot.clone())
    }

    pub fn is_external_service_host(&self) -> bool {
        self.host.is_none() && self.external_service_snapshot.is_some()
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_secs(4)));
    }

    pub fn quick_name_or_addr(&self) -> String {
        let alias = self.quick_alias.trim();
        if !alias.is_empty() {
            alias.to_string()
        } else {
            self.quick_addr.trim().to_string()
        }
    }

    pub fn reload_devices(&mut self, ctx: &egui::Context) {
        match load_devices() {
            Ok(d) => {
                self.devices = d;
                self.trigger_device_probes(ctx, true);
                self.notify("已重新加载可控设备列表");
            }
            Err(e) => self.notify(format!("读取设备列表失败: {e}")),
        }
    }

    pub fn save_quick_device(&mut self, ctx: &egui::Context) {
        let addr = self.quick_addr.trim().to_string();
        if addr.is_empty() {
            self.notify("请先输入目标设备的 IP:Port 地址");
            return;
        }
        let name = self.quick_name_or_addr();
        let preset_str = preset_to_str(self.quick_preset).to_string();

        if let Some(existing) = self.devices.iter_mut().find(|d| d.direct_addr == addr) {
            existing.name = name;
            existing.access_code = self.quick_code.clone();
            existing.preferred_preset = preset_str;
        } else {
            self.devices.push(SavedDevice {
                id: uuid::Uuid::new_v4().to_string(),
                name,
                device_id: String::new(),
                direct_addr: addr,
                relay_url: None,
                access_code: self.quick_code.clone(),
                os: "windows".into(),
                monitor_count: 1,
                last_connected_ms: None,
                preferred_preset: preset_str,
            });
        }

        if let Err(e) = save_devices(&self.devices) {
            self.notify(format!("保存设备失败: {e}"));
        } else {
            self.trigger_device_probes(ctx, true);
            self.notify("设备已保存到本地列表");
        }
    }

    pub fn delete_device(&mut self, idx: usize) {
        if idx < self.devices.len() {
            let removed = self.devices.remove(idx);
            self.device_probes.remove(&removed.id);
            let _ = save_devices(&self.devices);
            self.notify(format!("已删除设备 {}", removed.name));
        }
    }

    pub fn trigger_device_probes(&mut self, ctx: &egui::Context, show_probing: bool) {
        self.probe_generation = self.probe_generation.wrapping_add(1);
        let generation = self.probe_generation;
        self.last_probe_at = Some(Instant::now());

        let valid_ids: HashSet<&str> = self.devices.iter().map(|d| d.id.as_str()).collect();
        self.device_probes
            .retain(|id, _| valid_ids.contains(id.as_str()));

        if self.devices.is_empty() {
            self.probe_in_flight = 0;
            return;
        }

        self.probe_in_flight = self.devices.len();
        for dev in self.devices.clone() {
            if show_probing || !self.device_probes.contains_key(&dev.id) {
                self.device_probes
                    .insert(dev.id.clone(), DeviceProbeState::Probing);
            }
            let tx = self.probe_tx.clone();
            let ctx_c = ctx.clone();
            self.rt.spawn(async move {
                let state = probe_device(&dev).await;
                let _ = tx.send(ProbeEvent {
                    generation,
                    device_id: dev.id,
                    state,
                });
                ctx_c.request_repaint();
            });
        }
    }

    fn poll_probe_events(&mut self) {
        let mut any_metadata_changed = false;
        while let Ok(ev) = self.probe_rx.try_recv() {
            if ev.generation != self.probe_generation {
                continue;
            }
            self.probe_in_flight = self.probe_in_flight.saturating_sub(1);
            if let DeviceProbeState::Online {
                ref os,
                monitor_count,
                ..
            } = ev.state
            {
                if let Some(dev) = self.devices.iter_mut().find(|d| d.id == ev.device_id) {
                    if !os.is_empty() && dev.os != *os {
                        dev.os = os.clone();
                        any_metadata_changed = true;
                    }
                    if monitor_count > 0 && dev.monitor_count != monitor_count {
                        dev.monitor_count = monitor_count;
                        any_metadata_changed = true;
                    }
                }
            }
            self.device_probes.insert(ev.device_id, ev.state);
        }
        if any_metadata_changed {
            let _ = save_devices(&self.devices);
        }
    }

    pub fn check_for_updates(&mut self, ctx: &egui::Context) {
        if matches!(self.update_state, UpdateCheckState::Checking) {
            return;
        }
        self.update_state = UpdateCheckState::Checking;
        let mirror = self.update_mirror_url.clone();
        let tx = self.update_tx.clone();
        let ctx_c = ctx.clone();
        self.rt.spawn(async move {
            let res = updater::fetch_latest_release(&mirror).await;
            let _ = tx.send(UpdateEvent::CheckFinished(res));
            ctx_c.request_repaint();
        });
    }

    pub fn download_selected_update(&mut self, ctx: &egui::Context, asset: ReleaseAsset) {
        if matches!(self.update_download, DownloadState::Downloading { .. }) {
            return;
        }
        self.update_download = DownloadState::Downloading {
            file_name: asset.name.clone(),
        };
        let mirror = self.update_mirror_url.clone();
        let tx = self.update_tx.clone();
        let ctx_c = ctx.clone();
        self.rt.spawn(async move {
            let res = updater::download_release_asset(&asset, &mirror).await;
            let _ = tx.send(UpdateEvent::DownloadFinished(res));
            ctx_c.request_repaint();
        });
    }

    fn poll_update_events(&mut self) {
        while let Ok(ev) = self.update_rx.try_recv() {
            match ev {
                UpdateEvent::CheckFinished(Ok(info)) => {
                    if updater::is_newer_version(updater::CURRENT_VERSION, &info.tag_name) {
                        let matched_asset = updater::select_platform_asset(&info.assets);
                        self.notify(format!("发现新版本 {}", info.tag_name));
                        self.update_state = UpdateCheckState::Available {
                            info,
                            matched_asset,
                        };
                    } else {
                        self.notify(format!("当前已是最新版本 ({})", info.tag_name));
                        self.update_state = UpdateCheckState::UpToDate {
                            latest_tag: info.tag_name,
                            html_url: info.html_url,
                        };
                    }
                }
                UpdateEvent::CheckFinished(Err(err)) => {
                    self.notify(format!("检查更新失败: {err}"));
                    self.update_state = UpdateCheckState::Error(err);
                }
                UpdateEvent::DownloadFinished(Ok(path)) => {
                    self.notify(format!("更新包已下载到 {}", path.display()));
                    self.update_download = DownloadState::Downloaded { path };
                }
                UpdateEvent::DownloadFinished(Err(err)) => {
                    self.notify(format!("下载更新失败: {err}"));
                    self.update_download = DownloadState::Error(err);
                }
            }
        }
    }

    pub fn start_session(&mut self, ctx: &egui::Context, req: ConnectRequest) {
        if req.addr.trim().is_empty() {
            self.notify("请输入目标地址（如 100.x.y.z:19770）");
            return;
        }
        if let Some(old) = self.session.take() {
            old.conn.disconnect();
        }
        self.last_error_banner = None;
        let client_name = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "VeloDesk-Native".to_string());

        let conn = spawn_remote_connection(
            self.rt.handle(),
            ctx.clone(),
            &req.addr,
            req.access_code,
            format!("{client_name} (Native)"),
        );
        self.session = Some(RemoteSession::new(
            req.device_name,
            conn,
            req.preset,
            req.codec,
            req.view_only,
            req.open_terminal,
        ));
    }

    fn poll_host_bind_result(&mut self) {
        if self.host_bound_addr.is_none() && self.host_error.is_none() {
            if let Ok(guard) = self.host_bound_shared.lock() {
                if let Some(ref res) = *guard {
                    match res {
                        Ok(addr) => self.host_bound_addr = Some(*addr),
                        Err(e) => self.host_error = Some(e.clone()),
                    }
                }
            }
        }
    }

    fn poll_external_service(&mut self, ctx: &egui::Context) {
        if self.host.is_some() || !self.external_service_enabled {
            return;
        }
        while let Ok(snap) = self.svc_rx.try_recv() {
            self.svc_probe_in_flight = false;
            self.external_service_snapshot = snap;
        }
        let due = self
            .last_svc_probe_at
            .map(|t| t.elapsed() >= Duration::from_secs(5))
            .unwrap_or(true);
        if due && !self.svc_probe_in_flight {
            self.svc_probe_in_flight = true;
            self.last_svc_probe_at = Some(Instant::now());
            let port = self.external_service_port;
            let tx = self.svc_tx.clone();
            let ctx_c = ctx.clone();
            self.rt.spawn(async move {
                let snap = probe_local_host_service(port).await;
                let _ = tx.send(snap);
                ctx_c.request_repaint();
            });
        }
    }

    fn poll_session_events(&mut self) {
        let mut disconnect_msg: Option<String> = None;
        let mut metadata_update: Option<(String, String, String, u16)> = None;
        let mut toast_msg: Option<String> = None;

        if let Some(ref mut session) = self.session {
            while let Ok(ev) = session.conn.event_rx.try_recv() {
                match ev {
                    NetEvent::Connecting(url) => {
                        session.status_banner = Some(format!("正在连接 {url} ..."));
                    }
                    NetEvent::AuthOk {
                        host_id,
                        host_name,
                        os,
                        monitors,
                        encoders,
                        privacy,
                        unlock_status,
                    } => {
                        session.connected = true;
                        session.status_banner = None;
                        session.host_id = host_id.clone();
                        session.host_name = host_name.clone();
                        session.host_os = os.clone();
                        session.monitors = monitors.clone();
                        session.encoders = encoders;
                        session.privacy = privacy;
                        session.unlock_status = unlock_status;

                        // Pick primary monitor (or first) and subscribe immediately
                        let primary_id = monitors
                            .iter()
                            .find(|m| m.is_primary)
                            .or_else(|| monitors.first())
                            .map(|m| m.id)
                            .unwrap_or(0);

                        // Choose secondary monitor as default move target if available
                        session.isolate_target_monitor = monitors
                            .iter()
                            .find(|m| m.id != primary_id)
                            .map(|m| m.id)
                            .unwrap_or(primary_id);

                        session.subscribe_monitor(primary_id);

                        if session.view_only {
                            session
                                .conn
                                .send(ControlMessage::SetViewOnly { enabled: true });
                        }
                        if session.pending_open_terminal {
                            session.pending_open_terminal = false;
                            session.active_popup = Some(HudActionId::Terminal);
                            session.open_terminal_if_needed();
                        }

                        metadata_update = Some((
                            session.conn.ws_url.clone(),
                            host_id,
                            os,
                            monitors.len() as u16,
                        ));
                    }
                    NetEvent::AuthError(reason) => {
                        disconnect_msg = Some(format!("访问认证失败: {reason}"));
                    }
                    NetEvent::RttMs(ms) => {
                        session.rtt_ms = ms;
                    }
                    NetEvent::TrafficBytes(b) => {
                        session.bytes_received = b;
                    }
                    NetEvent::DecoderFallbackToMjpeg { monitor_id, reason } => {
                        warn!("falling back to MJPEG for monitor {monitor_id}: {reason}");
                        session.custom_codec = VideoCodec::Mjpeg;
                        session.compression = CompressionMode::CompatMjpeg;
                        let cfg = session.build_stream_config(monitor_id);
                        session
                            .conn
                            .send(ControlMessage::UpdateStreamConfig { config: cfg });
                        toast_msg = Some(reason);
                    }
                    NetEvent::Control(ctrl) => match ctrl {
                        ControlMessage::MonitorsChanged { monitors } => {
                            if !monitors.is_empty() {
                                let valid: HashSet<u16> = monitors.iter().map(|m| m.id).collect();
                                let removed: Vec<u16> = session
                                    .open_tabs
                                    .iter()
                                    .copied()
                                    .filter(|id| !valid.contains(id))
                                    .collect();
                                for mid in removed {
                                    session.popped_out.remove(&mid);
                                    session.main_textures.remove(&mid);
                                    session.popout_textures.remove(&mid);
                                    session.popout_inputs.remove(&mid);
                                    session.telemetry.remove(&mid);
                                    session.decode_ms.remove(&mid);
                                    session.conn.unsubscribe_monitor(mid);
                                }
                                session.open_tabs.retain(|id| valid.contains(id));
                                if !valid.contains(&session.active_tab) {
                                    if let Some(&first) = session.open_tabs.first() {
                                        session.active_tab = first;
                                    } else if let Some(first_mon) = monitors.first() {
                                        session.subscribe_monitor(first_mon.id);
                                    }
                                }
                            }
                            session.monitors = monitors;
                        }
                        ControlMessage::ViewOnlyStatus { enabled } => {
                            session.view_only = enabled;
                        }
                        ControlMessage::WindowList { windows } => {
                            session.windows = windows;
                        }
                        ControlMessage::AppIsolationStatus {
                            active_window_id,
                            window_title,
                            mode,
                            stream_monitor_id,
                            note,
                        } => {
                            session.isolation.active_window_id = active_window_id;
                            session.isolation.window_title = window_title;
                            session.isolation.mode = mode;
                            session.isolation.stream_monitor_id = stream_monitor_id;
                            session.isolation.note = note;
                        }
                        ControlMessage::PrivacyStatus {
                            active_curtain,
                            local_input_blocked,
                            config,
                            note,
                        } => {
                            session.active_curtain = active_curtain;
                            session.local_input_blocked = local_input_blocked;
                            session.privacy = config;
                            session.privacy_note = note;
                        }
                        ControlMessage::TermOutput { term_id, data } => {
                            if session.term_id.as_deref() == Some(term_id.as_str()) {
                                session.append_term_output(&data);
                            }
                        }
                        ControlMessage::TermExit { term_id, code } => {
                            if session.term_id.as_deref() == Some(term_id.as_str()) {
                                session.term_exited = Some(code);
                                session.append_term_output(&format!(
                                    "\n[远端终端已退出，退出码 {code}]\n"
                                ));
                            }
                        }
                        ControlMessage::EncoderTelemetry {
                            monitor_id,
                            actual_fps,
                            actual_kbps,
                            encode_ms,
                            encoder_name,
                            width,
                            height,
                            codec,
                            target_fps,
                            target_kbps,
                            capture_ms,
                            dropped_frames,
                            loss_pct,
                            compression,
                            static_throttled,
                            src_width,
                            src_height,
                        } => {
                            session.telemetry.insert(
                                monitor_id,
                                TelemetrySnapshot {
                                    actual_fps,
                                    actual_kbps,
                                    encode_ms,
                                    encoder_name,
                                    width,
                                    height,
                                    codec,
                                    target_fps,
                                    target_kbps,
                                    capture_ms,
                                    dropped_frames,
                                    loss_pct,
                                    compression,
                                    static_throttled,
                                    src_width,
                                    src_height,
                                },
                            );
                        }
                        ControlMessage::Error { message } => {
                            toast_msg = Some(format!("远端提示: {message}"));
                        }
                        _ => {}
                    },
                    NetEvent::Disconnected(reason) => {
                        if disconnect_msg.is_none() {
                            disconnect_msg = Some(reason);
                        }
                    }
                }
            }

            if session.want_disconnect && disconnect_msg.is_none() {
                disconnect_msg = Some("已断开远程连接".into());
            }
        }

        if let Some((ws_url, host_id, os, mon_count)) = metadata_update {
            let now_ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .ok();
            let mut updated = false;
            for dev in &mut self.devices {
                if !dev.direct_addr.trim().is_empty()
                    && crate::net::normalize_ws_url(&dev.direct_addr) == ws_url
                {
                    dev.device_id = host_id.clone();
                    dev.os = os.clone();
                    dev.monitor_count = mon_count;
                    dev.last_connected_ms = now_ms;
                    updated = true;
                }
            }
            if updated {
                let _ = save_devices(&self.devices);
            }
        }

        if let Some(msg) = toast_msg {
            self.notify(msg);
        }

        if let Some(reason) = disconnect_msg {
            self.session = None;
            if reason != "已主动断开连接" && reason != "已断开远程连接" {
                self.last_error_banner = Some(reason.clone());
            }
            self.notify(reason);
        }
    }
}

impl eframe::App for VeloDeskApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_host_bind_result();
        self.poll_external_service(ctx);
        self.poll_session_events();
        self.poll_probe_events();
        self.poll_update_events();

        if self.session.is_none() && self.current_tab == MainTab::Home && !self.devices.is_empty() {
            let probe_due = self
                .last_probe_at
                .map(|t| t.elapsed() >= Duration::from_secs(10))
                .unwrap_or(true);
            if probe_due && self.probe_in_flight == 0 {
                self.trigger_device_probes(ctx, false);
            }
            let wait = self
                .last_probe_at
                .map(|t| Duration::from_secs(10).saturating_sub(t.elapsed()))
                .unwrap_or(Duration::from_secs(1))
                .max(Duration::from_millis(250));
            ctx.request_repaint_after(wait);
        }

        // Sync Light Mode (Home / Host) vs Dark Mode (Remote Session)
        let in_session = self.session.is_some();
        if in_session != self.applied_dark_theme {
            if in_session {
                theme::apply_session_dark_theme(ctx);
            } else {
                theme::apply_light_theme(ctx);
            }
            self.applied_dark_theme = in_session;
        }

        if let Some(ref mut session) = self.session {
            let mut save_shortcuts_flag = false;
            render_session(ctx, session, &mut self.shortcuts, &mut save_shortcuts_flag);
            if save_shortcuts_flag {
                let _ = save_shortcuts(&self.shortcuts);
            }
            // Refresh session timer/telemetry periodically even on static frames
            ctx.request_repaint_after(Duration::from_millis(500));
        } else {
            // Top UU Light Mode Header Navigation
            egui::TopBottomPanel::top("main_top_nav")
                .frame(
                    egui::Frame::new()
                        .fill(theme::BG_CARD)
                        .stroke(Stroke::new(1.0_f32, theme::BORDER_LIGHT))
                        .inner_margin(Margin::symmetric(18, 10)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        // Brand mark
                        egui::Frame::new()
                            .fill(theme::UU_BLUE)
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("VD")
                                        .strong()
                                        .size(14.0)
                                        .color(Color32::WHITE),
                                );
                            });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("VeloDesk Native")
                                .size(17.0)
                                .strong()
                                .color(theme::TEXT_PRIMARY),
                        );
                        ui.add_space(20.0);

                        nav_tab_btn(ui, "可控设备", MainTab::Home, &mut self.current_tab);
                        nav_tab_btn(
                            ui,
                            "本机被控与安全",
                            MainTab::HostPrivacy,
                            &mut self.current_tab,
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let host_badge = if let Some(addr) = self.host_bound_addr {
                                format!("本机被控在线 :{}", addr.port())
                            } else if let Some(ref svc) = self.external_service_snapshot {
                                format!("系统服务在线 :{}", svc.listen_port)
                            } else if self.host.is_none() {
                                "纯主控模式".to_string()
                            } else {
                                "被控端口待命".to_string()
                            };
                            let dot = if self.host_bound_addr.is_some()
                                || self.external_service_snapshot.is_some()
                            {
                                theme::STATUS_ONLINE
                            } else {
                                theme::STATUS_AMBER
                            };
                            egui::Frame::new()
                                .fill(theme::BG_CARD_SUBTLE)
                                .stroke(Stroke::new(1.0_f32, theme::BORDER_LIGHT))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::symmetric(10, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(
                                            egui::vec2(8.0, 8.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(r.center(), 4.0, dot);
                                        ui.label(
                                            RichText::new(host_badge)
                                                .size(12.0)
                                                .color(theme::TEXT_SECONDARY),
                                        );
                                    });
                                });

                            let ver_btn = match &self.update_state {
                                UpdateCheckState::Available { info, .. } => {
                                    egui::Button::new(
                                        RichText::new(format!("新版本 {}", info.tag_name))
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(theme::UU_BLUE)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(12))
                                }
                                _ => egui::Button::new(
                                    RichText::new(format!("v{}", updater::CURRENT_VERSION))
                                        .size(12.0)
                                        .color(theme::TEXT_SECONDARY),
                                )
                                .fill(theme::BG_CARD_SUBTLE)
                                .stroke(Stroke::new(1.0_f32, theme::BORDER_LIGHT))
                                .corner_radius(CornerRadius::same(12)),
                            };
                            if ui
                                .add(ver_btn)
                                .on_hover_text("查看本机版本与检查 GitHub Releases 更新")
                                .clicked()
                            {
                                self.current_tab = MainTab::HostPrivacy;
                            }
                        });
                    });
                });

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(theme::BG_CANVAS)
                        .inner_margin(Margin::symmetric(20, 14)),
                )
                .show(ctx, |ui| {
                    if let Some(err) = self.last_error_banner.clone() {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(0xFE, 0xF2, 0xF2))
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xFC, 0xA5, 0xA5)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(err).color(Color32::from_rgb(0xB9, 0x1C, 0x1C)),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("关闭").clicked() {
                                                self.last_error_banner = None;
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(10.0);
                    }

                    match self.current_tab {
                        MainTab::Home => render_home(self, ui),
                        MainTab::HostPrivacy => render_host_privacy(self, ui),
                    }
                });
        }

        // Toast overlay
        if let Some((msg, expiry)) = self.toast.clone() {
            if Instant::now() < expiry {
                egui::Area::new(egui::Id::new("velodesk_toast"))
                    .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 58.0))
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(0x1E, 0x20, 0x25, 238))
                            .stroke(Stroke::new(1.0_f32, theme::HUD_BORDER))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 7))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).color(Color32::WHITE).size(13.0));
                            });
                    });
                ctx.request_repaint_after(Duration::from_millis(250));
            } else {
                self.toast = None;
            }
        }
    }
}

fn nav_tab_btn(ui: &mut egui::Ui, label: &str, tab: MainTab, current: &mut MainTab) {
    let active = *current == tab;
    let btn = if active {
        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
            .fill(theme::UU_BLUE)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
    } else {
        egui::Button::new(RichText::new(label).color(theme::TEXT_SECONDARY))
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(8))
    };
    if ui.add_sized([118.0, 32.0], btn).clicked() {
        *current = tab;
    }
}
