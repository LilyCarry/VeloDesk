use crate::input::{fit_video_rect, InputTracker};
use crate::net::RemoteConnection;
use crate::registry::{default_hud_actions, HudActionId, HudTone};
use crate::theme;
use crate::views::home::{codec_label, preset_label};
use egui::{
    Align2, Color32, Context, CornerRadius, Margin, RichText, Stroke, TextureHandle,
    TextureOptions, Ui, Vec2, ViewportBuilder, ViewportId,
};
use std::collections::{HashMap, HashSet};
use std::time::Instant;
use velodesk_core::config::ShortcutItem;
use velodesk_proto::{
    CompressionMode, ControlMessage, IsolateMode, MonitorInfo, PrivacyConfig, StreamConfig,
    StreamProfilePreset, UnlockCapabilityStatus, VideoCodec, WindowInfo,
};

#[derive(Debug, Clone)]
pub struct TelemetrySnapshot {
    pub actual_fps: f32,
    pub actual_kbps: u32,
    pub encode_ms: f32,
    pub encoder_name: String,
    pub width: u32,
    pub height: u32,
    pub codec: VideoCodec,
    pub target_fps: u32,
    pub target_kbps: u32,
    pub capture_ms: f32,
    pub dropped_frames: u32,
    pub loss_pct: f32,
    pub compression: CompressionMode,
    pub static_throttled: bool,
    pub src_width: u32,
    pub src_height: u32,
}

pub fn compression_label(mode: CompressionMode) -> &'static str {
    match mode {
        CompressionMode::LowLatency => "低延迟游戏",
        CompressionMode::HighEfficiency => "高效压缩 HEVC",
        CompressionMode::CrispText => "锐利文字",
        CompressionMode::CompatMjpeg => "兼容 MJPEG",
    }
}

#[derive(Debug, Clone)]
pub struct AppIsolationState {
    pub active_window_id: Option<u64>,
    pub window_title: Option<String>,
    pub mode: Option<IsolateMode>,
    pub stream_monitor_id: Option<u16>,
    pub note: Option<String>,
}

pub struct RemoteSession {
    pub device_name: String,
    pub conn: RemoteConnection,
    pub started_at: Instant,
    pub connected: bool,
    pub status_banner: Option<String>,

    pub host_id: String,
    pub host_name: String,
    pub host_os: String,
    pub monitors: Vec<MonitorInfo>,
    pub encoders: Vec<String>,
    pub unlock_status: UnlockCapabilityStatus,

    // Multi-monitor tab bar & pop-out state
    pub open_tabs: Vec<u16>,
    pub active_tab: u16,
    pub popped_out: HashSet<u16>,

    // Stream config & presets
    pub preset: StreamProfilePreset,
    pub custom_width: u32,
    pub custom_height: u32,
    pub custom_fps: u32,
    pub custom_bitrate_kbps: u32,
    pub custom_codec: VideoCodec,
    pub custom_hdr: bool,
    pub compression: CompressionMode,

    // Textures (generation, handle) per monitor for main & pop-out viewports
    pub main_textures: HashMap<u16, (u64, TextureHandle)>,
    pub popout_textures: HashMap<u16, (u64, TextureHandle)>,

    // Telemetry & stats
    pub telemetry: HashMap<u16, TelemetrySnapshot>,
    pub decode_ms: HashMap<u16, f32>,
    pub rtt_ms: u64,
    pub bytes_received: u64,

    // Control states
    pub view_only: bool,
    pub pending_open_terminal: bool,
    pub active_popup: Option<HudActionId>,

    // Virtual keyboard sticky modifiers
    pub vkb_ctrl: bool,
    pub vkb_alt: bool,
    pub vkb_shift: bool,
    pub vkb_meta: bool,

    // App isolation
    pub windows: Vec<WindowInfo>,
    pub isolation: AppIsolationState,
    pub isolate_target_monitor: u16,

    // Remote privacy
    pub privacy: PrivacyConfig,
    pub active_curtain: bool,
    pub local_input_blocked: bool,
    pub privacy_note: Option<String>,

    // Remote terminal
    pub term_id: Option<String>,
    pub term_output: String,
    pub term_input_line: String,
    pub term_exited: Option<i32>,

    // Shortcut editor inline state
    pub new_shortcut_label: String,
    pub new_shortcut_keys: String,

    // Input trackers (main + per-popout)
    pub main_input: InputTracker,
    pub popout_inputs: HashMap<u16, InputTracker>,

    // Should close session back to Home
    pub want_disconnect: bool,
}

impl RemoteSession {
    pub fn new(
        device_name: String,
        conn: RemoteConnection,
        preset: StreamProfilePreset,
        codec: VideoCodec,
        view_only: bool,
        open_terminal: bool,
    ) -> Self {
        let (w, h, fps, bitrate) = preset_defaults(preset);
        let compression = match codec {
            VideoCodec::Mjpeg => CompressionMode::CompatMjpeg,
            VideoCodec::Hevc | VideoCodec::HevcHdr10 => CompressionMode::HighEfficiency,
            VideoCodec::H264 => CompressionMode::LowLatency,
        };
        Self {
            device_name,
            conn,
            started_at: Instant::now(),
            connected: false,
            status_banner: Some("正在连接远端主机...".into()),
            host_id: String::new(),
            host_name: String::new(),
            host_os: String::new(),
            monitors: Vec::new(),
            encoders: Vec::new(),
            unlock_status: UnlockCapabilityStatus::default(),
            open_tabs: Vec::new(),
            active_tab: 0,
            popped_out: HashSet::new(),
            preset,
            custom_width: w,
            custom_height: h,
            custom_fps: fps,
            custom_bitrate_kbps: bitrate,
            custom_codec: codec,
            custom_hdr: false,
            compression,
            main_textures: HashMap::new(),
            popout_textures: HashMap::new(),
            telemetry: HashMap::new(),
            decode_ms: HashMap::new(),
            rtt_ms: 0,
            bytes_received: 0,
            view_only,
            pending_open_terminal: open_terminal,
            active_popup: None,
            vkb_ctrl: false,
            vkb_alt: false,
            vkb_shift: false,
            vkb_meta: false,
            windows: Vec::new(),
            isolation: AppIsolationState {
                active_window_id: None,
                window_title: None,
                mode: None,
                stream_monitor_id: None,
                note: None,
            },
            isolate_target_monitor: 0,
            privacy: PrivacyConfig::default(),
            active_curtain: false,
            local_input_blocked: false,
            privacy_note: None,
            term_id: None,
            term_output: String::new(),
            term_input_line: String::new(),
            term_exited: None,
            new_shortcut_label: String::new(),
            new_shortcut_keys: String::new(),
            main_input: InputTracker::default(),
            popout_inputs: HashMap::new(),
            want_disconnect: false,
        }
    }

    pub fn build_stream_config(&self, monitor_id: u16) -> StreamConfig {
        let mon = self.monitors.iter().find(|m| m.id == monitor_id);
        let (w, h, fps, bitrate) = match self.preset {
            StreamProfilePreset::WeakNet => (1280, 720, 15, 1000),
            StreamProfilePreset::Balanced => (1920, 1080, 30, 4000),
            StreamProfilePreset::DormLan => (
                mon.map(|m| m.width).unwrap_or(0),
                mon.map(|m| m.height).unwrap_or(0),
                60,
                16000,
            ),
            StreamProfilePreset::Custom => (
                self.custom_width,
                self.custom_height,
                self.custom_fps,
                self.custom_bitrate_kbps,
            ),
        };
        let codec = match self.compression {
            CompressionMode::CompatMjpeg => VideoCodec::Mjpeg,
            CompressionMode::HighEfficiency => {
                if self.custom_hdr {
                    VideoCodec::HevcHdr10
                } else {
                    VideoCodec::Hevc
                }
            }
            CompressionMode::LowLatency | CompressionMode::CrispText => VideoCodec::H264,
        };
        StreamConfig {
            monitor_id,
            target_width: w,
            target_height: h,
            fps,
            bitrate_kbps: bitrate,
            codec,
            hdr: self.custom_hdr,
            window_id: None,
            compression: self.compression,
        }
        .sanitized(mon)
    }

    pub fn subscribe_monitor(&mut self, monitor_id: u16) {
        if !self.open_tabs.contains(&monitor_id) {
            self.open_tabs.push(monitor_id);
        }
        self.active_tab = monitor_id;
        let cfg = self.build_stream_config(monitor_id);
        self.conn.send(ControlMessage::SubscribeMonitor { config: cfg });
    }

    pub fn apply_stream_config_to_all_open(&self) {
        for &mid in &self.open_tabs {
            let cfg = self.build_stream_config(mid);
            self.conn
                .send(ControlMessage::UpdateStreamConfig { config: cfg });
        }
    }

    pub fn open_terminal_if_needed(&mut self) {
        if self.term_id.is_none() || self.term_exited.is_some() {
            let tid = format!("native-term-{}", uuid::Uuid::new_v4().simple());
            self.term_id = Some(tid.clone());
            self.term_exited = None;
            self.conn.send(ControlMessage::TermOpen {
                term_id: tid,
                cols: 100,
                rows: 28,
                shell: None,
            });
        }
    }

    pub fn append_term_output(&mut self, raw: &str) {
        let clean = strip_ansi_sequences(raw);
        self.term_output.push_str(&clean);
        // Cap scrollback to keep RAM ultra-low (~64KB max).
        if self.term_output.len() > 64 * 1024 {
            let cut = self.term_output.len() - 48 * 1024;
            let safe_cut = self
                .term_output
                .char_indices()
                .find(|(i, _)| *i >= cut)
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.term_output.drain(0..safe_cut);
        }
    }

    fn monitor_label(&self, monitor_id: u16) -> String {
        if let Some(m) = self.monitors.iter().find(|m| m.id == monitor_id) {
            let primary = if m.is_primary { "主屏" } else { "副屏" };
            format!("显示器 {} ({primary} {}x{})", m.id + 1, m.width, m.height)
        } else {
            format!("显示器 {}", monitor_id + 1)
        }
    }
}

pub fn preset_defaults(preset: StreamProfilePreset) -> (u32, u32, u32, u32) {
    match preset {
        StreamProfilePreset::WeakNet => (1280, 720, 15, 1000),
        StreamProfilePreset::Balanced => (1920, 1080, 30, 4000),
        StreamProfilePreset::DormLan => (1920, 1080, 60, 16000),
        StreamProfilePreset::Custom => (1920, 1080, 30, 6000),
    }
}

/// Render the full Remote Session View (top browser-style multi-monitor tab bar,
/// main video canvas, floating UU control HUD, popups, and popped-out native OS windows).
pub fn render_session(
    ctx: &Context,
    session: &mut RemoteSession,
    shortcuts: &mut Vec<ShortcutItem>,
    save_shortcuts_cb: &mut bool,
) {
    // 1. Browser-style Multi-Monitor Tab Bar at top
    egui::TopBottomPanel::top("session_monitor_tabs")
        .frame(
            egui::Frame::new()
                .fill(theme::HUD_BG)
                .stroke(Stroke::new(1.0_f32, theme::HUD_BORDER))
                .inner_margin(Margin::symmetric(10, 6)),
        )
        .show(ctx, |ui| {
            render_monitor_tab_bar(ui, session);
        });

    // 2. Central Video Canvas for active docked tab
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::SESSION_BG).inner_margin(Margin::ZERO))
        .show(ctx, |ui| {
            let active_mid = session.active_tab;
            if session.popped_out.contains(&active_mid) {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(120.0);
                        ui.label(
                            RichText::new(format!(
                                "{} 已在独立原生窗口中显示",
                                session.monitor_label(active_mid)
                            ))
                            .size(16.0)
                            .color(theme::HUD_TEXT),
                        );
                        ui.add_space(12.0);
                        if ui.add(theme::primary_button("归位到此标签页")).clicked() {
                            session.popped_out.remove(&active_mid);
                        }
                    });
                });
            } else {
                let allow_kbd = session.active_popup.is_none()
                    && !ctx.wants_keyboard_input();
                render_video_viewport(
                    ctx,
                    ui,
                    session,
                    active_mid,
                    false,
                    allow_kbd,
                );
            }
        });

    // 3. Minimal Top-Left Telemetry Overlay (UU style)
    render_telemetry_overlay(ctx, session, session.active_tab);

    // 4. UU Floating Control Bar (bottom-center, driven by HudAction registry)
    render_floating_hud_bar(ctx, session);

    // 5. Active HUD Popup Panels
    render_active_popup(ctx, session, shortcuts, save_shortcuts_cb);

    // 6. Popped-out independent native OS windows via ctx.show_viewport_immediate
    let popped_ids: Vec<u16> = session.popped_out.iter().copied().collect();
    let mut dock_back_ids: Vec<u16> = Vec::new();
    for mid in popped_ids {
        let title = format!(
            "VeloDesk - {} - {}",
            if session.host_name.is_empty() {
                &session.device_name
            } else {
                &session.host_name
            },
            session.monitor_label(mid)
        );
        let vp_id = ViewportId::from_hash_of(("velodesk_native_popout", mid));
        ctx.show_viewport_immediate(
            vp_id,
            ViewportBuilder::default()
                .with_title(title)
                .with_inner_size([1120.0, 680.0])
                .with_min_inner_size([480.0, 320.0]),
            |pop_ctx, _class| {
                if pop_ctx.input(|i| i.viewport().close_requested()) {
                    dock_back_ids.push(mid);
                }

                egui::TopBottomPanel::top(format!("popout_top_{mid}"))
                    .frame(
                        egui::Frame::new()
                            .fill(theme::HUD_BG)
                            .stroke(Stroke::new(1.0_f32, theme::HUD_BORDER))
                            .inner_margin(Margin::symmetric(10, 5)),
                    )
                    .show(pop_ctx, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(session.monitor_label(mid))
                                    .strong()
                                    .color(theme::HUD_TEXT),
                            );
                            if session.view_only {
                                ui.label(
                                    RichText::new("[仅观看]")
                                        .color(theme::STATUS_AMBER)
                                        .strong(),
                                );
                            }
                            if let Some(t) = session.telemetry.get(&mid) {
                                ui.label(
                                    RichText::new(format!(
                                        "{:.0} fps | {} kbps | {}x{} | {}",
                                        t.actual_fps,
                                        t.actual_kbps,
                                        t.width,
                                        t.height,
                                        codec_label(t.codec)
                                    ))
                                    .monospace()
                                    .size(12.0)
                                    .color(theme::HUD_MUTED),
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("归位主窗口").clicked() {
                                        dock_back_ids.push(mid);
                                    }
                                    if ui.button("刷新关键帧").clicked() {
                                        session.conn.send(ControlMessage::RequestKeyframe {
                                            monitor_id: mid,
                                        });
                                    }
                                },
                            );
                        });
                    });

                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(theme::SESSION_BG)
                            .inner_margin(Margin::ZERO),
                    )
                    .show(pop_ctx, |ui| {
                        let allow_kbd = !pop_ctx.wants_keyboard_input();
                        render_video_viewport(pop_ctx, ui, session, mid, true, allow_kbd);
                    });
            },
        );
    }

    for mid in dock_back_ids {
        session.popped_out.remove(&mid);
        session.popout_textures.remove(&mid);
        session.popout_inputs.remove(&mid);
        session.active_tab = mid;
    }
}

fn render_monitor_tab_bar(ui: &mut Ui, session: &mut RemoteSession) {
    let mut tab_to_close: Option<u16> = None;
    let mut tab_to_popout: Option<u16> = None;
    let mut monitor_to_add: Option<u16> = None;

    ui.horizontal(|ui| {
        // Host title badge
        let host_title = if session.host_name.is_empty() {
            session.device_name.clone()
        } else {
            session.host_name.clone()
        };
        let dot_color = if session.connected {
            theme::STATUS_ONLINE
        } else {
            theme::STATUS_AMBER
        };
        let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(dot_rect.center(), 4.5, dot_color);
        ui.label(
            RichText::new(host_title)
                .strong()
                .color(theme::HUD_TEXT),
        );
        ui.separator();

        // Open monitor tabs
        let tabs_snapshot = session.open_tabs.clone();
        for mid in tabs_snapshot {
            let is_active = session.active_tab == mid;
            let is_popped = session.popped_out.contains(&mid);
            let fill = if is_active {
                theme::UU_BLUE
            } else {
                theme::HUD_CARD
            };
            let text_color = if is_active {
                Color32::WHITE
            } else {
                theme::HUD_TEXT
            };

            egui::Frame::new()
                .fill(fill)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let label = if is_popped {
                            format!("{} [独立]", session.monitor_label(mid))
                        } else {
                            session.monitor_label(mid)
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(label).size(12.5).color(text_color),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            session.active_tab = mid;
                        }

                        // Pop-out / Dock toggle button
                        let pop_label = if is_popped { "归位" } else { "弹出" };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(pop_label)
                                        .size(11.0)
                                        .color(if is_active {
                                            Color32::from_rgb(0xDB, 0xEA, 0xFE)
                                        } else {
                                            theme::HUD_MUTED
                                        }),
                                )
                                .frame(false),
                            )
                            .on_hover_text("使用独立原生窗口打开/归位此显示器")
                            .clicked()
                        {
                            tab_to_popout = Some(mid);
                        }

                        if session.open_tabs.len() > 1 {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("x").size(12.0).color(text_color),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("关闭此显示器标签并停止订阅")
                                .clicked()
                            {
                                tab_to_close = Some(mid);
                            }
                        }
                    });
                });
        }

        // "+" button to add any host monitor on demand
        ui.menu_button(
            RichText::new("+ 添加屏幕").size(12.5).color(theme::HUD_TEXT),
            |ui| {
                if session.monitors.is_empty() {
                    ui.label("等待主机返回显示器列表...");
                } else {
                    for m in &session.monitors {
                        let already = session.open_tabs.contains(&m.id);
                        let label = format!(
                            "显示器 {} ({}x{}){} {}",
                            m.id + 1,
                            m.width,
                            m.height,
                            if m.is_primary { " [主屏]" } else { "" },
                            if already { "(已打开)" } else { "" }
                        );
                        if ui.button(label).clicked() {
                            monitor_to_add = Some(m.id);
                            ui.close_menu();
                        }
                    }
                }
            },
        );

        // Right side: active app isolation indicator or view-only badge
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if session.view_only {
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x45, 0x1A, 0x03))
                    .stroke(Stroke::new(1.0_f32, theme::STATUS_AMBER))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("仅观看模式 (输入已锁定)")
                                .size(12.0)
                                .color(theme::STATUS_AMBER),
                        );
                    });
            }
            if let Some(ref title) = session.isolation.window_title {
                egui::Frame::new()
                    .fill(Color32::from_rgb(0x17, 0x25, 0x54))
                    .stroke(Stroke::new(1.0_f32, theme::UU_BLUE))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("应用隔离: {title}"))
                                    .size(12.0)
                                    .color(Color32::WHITE),
                            );
                            if ui.small_button("恢复").clicked() {
                                session
                                    .conn
                                    .send(ControlMessage::RestoreApp { window_id: None });
                            }
                        });
                    });
            }
        });
    });

    if let Some(mid) = monitor_to_add {
        session.subscribe_monitor(mid);
    }
    if let Some(mid) = tab_to_popout {
        if session.popped_out.contains(&mid) {
            session.popped_out.remove(&mid);
            session.popout_textures.remove(&mid);
            session.popout_inputs.remove(&mid);
            session.active_tab = mid;
        } else {
            session.popped_out.insert(mid);
        }
    }
    if let Some(mid) = tab_to_close {
        session.open_tabs.retain(|&id| id != mid);
        session.popped_out.remove(&mid);
        session.main_textures.remove(&mid);
        session.popout_textures.remove(&mid);
        session.popout_inputs.remove(&mid);
        session.telemetry.remove(&mid);
        session.decode_ms.remove(&mid);
        session.conn.unsubscribe_monitor(mid);
        if session.active_tab == mid {
            if let Some(&first) = session.open_tabs.first() {
                session.active_tab = first;
            }
        }
    }
}

fn render_video_viewport(
    ctx: &Context,
    ui: &mut Ui,
    session: &mut RemoteSession,
    monitor_id: u16,
    is_popout: bool,
    allow_keyboard: bool,
) {
    // Upload newest decoded frame from mailbox into GPU texture if generation advanced.
    let maybe_new_frame = {
        let map = session.conn.mailbox.lock().ok();
        let current_gen = if is_popout {
            session.popout_textures.get(&monitor_id).map(|(g, _)| *g)
        } else {
            session.main_textures.get(&monitor_id).map(|(g, _)| *g)
        }
        .unwrap_or(0);

        map.and_then(|m| {
            m.get(&monitor_id).and_then(|f| {
                if f.generation > current_gen {
                    Some((f.generation, f.decode_ms, f.image.clone()))
                } else {
                    None
                }
            })
        })
    };

    if let Some((gen, dec_ms, img)) = maybe_new_frame {
        session.decode_ms.insert(monitor_id, dec_ms);
        let textures = if is_popout {
            &mut session.popout_textures
        } else {
            &mut session.main_textures
        };
        if let Some((stored_gen, handle)) = textures.get_mut(&monitor_id) {
            handle.set(img, TextureOptions::LINEAR);
            *stored_gen = gen;
        } else {
            let name = if is_popout {
                format!("vd_pop_m{monitor_id}")
            } else {
                format!("vd_main_m{monitor_id}")
            };
            let handle = ctx.load_texture(name, img, TextureOptions::LINEAR);
            textures.insert(monitor_id, (gen, handle));
        }
    }

    let container = ui.available_rect_before_wrap();
    let resp = ui.allocate_rect(container, egui::Sense::click_and_drag());

    let tex_info = {
        let textures = if is_popout {
            &session.popout_textures
        } else {
            &session.main_textures
        };
        textures
            .get(&monitor_id)
            .map(|(_, h)| (h.id(), h.size()))
    };

    if let Some((tex_id, tex_size)) = tex_info {
        let video_rect = fit_video_rect(container, tex_size[0] as u32, tex_size[1] as u32);
        ui.painter().image(
            tex_id,
            video_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );

        let hovered = resp.hovered();
        let tracker = if is_popout {
            session.popout_inputs.entry(monitor_id).or_default()
        } else {
            &mut session.main_input
        };
        let msgs = tracker.collect_events(
            ctx,
            monitor_id,
            video_rect,
            hovered,
            session.view_only,
            allow_keyboard,
        );
        for m in msgs {
            session.conn.send(m);
        }
    } else {
        // Placeholder while waiting for first decoded frame
        let msg = session
            .status_banner
            .as_deref()
            .unwrap_or("正在等待远端视频首帧...");
        ui.painter().text(
            container.center(),
            Align2::CENTER_CENTER,
            msg,
            egui::FontId::proportional(16.0),
            theme::HUD_MUTED,
        );
    }
}

fn format_rate(kbps: u32) -> String {
    if kbps >= 1000 {
        format!("{:.1}M", kbps as f32 / 1000.0)
    } else {
        format!("{kbps}K")
    }
}

fn render_telemetry_overlay(ctx: &Context, session: &RemoteSession, monitor_id: u16) {
    let elapsed = session.started_at.elapsed().as_secs();
    let hh = elapsed / 3600;
    let mm = (elapsed % 3600) / 60;
    let ss = elapsed % 60;
    let mb = session.bytes_received as f64 / (1024.0 * 1024.0);
    let dec_ms = session.decode_ms.get(&monitor_id).copied().unwrap_or(0.0);

    egui::Area::new(egui::Id::new("session_telemetry_overlay"))
        .anchor(Align2::LEFT_TOP, Vec2::new(12.0, 48.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(0x11, 0x13, 0x18, 185))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0x3A, 0x3F, 0x4B, 140)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new(format!(
                                "{hh:02}:{mm:02}:{ss:02}  |  屏#{}  |  {mb:.2} MB",
                                monitor_id + 1
                            ))
                            .monospace()
                            .size(11.5)
                            .color(theme::HUD_TEXT),
                        );
                        if let Some(t) = session.telemetry.get(&monitor_id) {
                            let target_fps = if t.target_fps > 0 {
                                t.target_fps
                            } else {
                                session.custom_fps
                            };
                            let fps_line = if t.static_throttled {
                                format!("{:.1} / {} fps [静默降帧]", t.actual_fps, target_fps)
                            } else {
                                format!("{:.1} / {} fps", t.actual_fps, target_fps)
                            };
                            let fps_color = if t.static_throttled {
                                theme::STATUS_AMBER
                            } else {
                                theme::STATUS_ONLINE
                            };
                            ui.label(
                                RichText::new(fps_line)
                                    .monospace()
                                    .size(11.5)
                                    .color(fps_color),
                            );

                            let target_kbps = if t.target_kbps > 0 {
                                t.target_kbps
                            } else {
                                session.custom_bitrate_kbps
                            };
                            ui.label(
                                RichText::new(format!(
                                    "码率 {} / {} bps",
                                    format_rate(t.actual_kbps),
                                    format_rate(target_kbps)
                                ))
                                .monospace()
                                .size(11.5)
                                .color(theme::HUD_TEXT),
                            );

                            ui.label(
                                RichText::new(format!(
                                    "{} · {} ({})",
                                    compression_label(t.compression),
                                    t.encoder_name,
                                    codec_label(t.codec)
                                ))
                                .monospace()
                                .size(11.5)
                                .color(theme::HUD_MUTED),
                            );

                            ui.label(
                                RichText::new(format!(
                                    "采集 {:.1} · 编码 {:.1} · 解码 {:.1} ms",
                                    t.capture_ms, t.encode_ms, dec_ms
                                ))
                                .monospace()
                                .size(11.5)
                                .color(theme::HUD_MUTED),
                            );

                            let res_text = if t.src_width > 0 && t.src_height > 0 {
                                format!("{}x{} -> {}x{}", t.src_width, t.src_height, t.width, t.height)
                            } else {
                                format!("{}x{}", t.width, t.height)
                            };
                            ui.label(
                                RichText::new(format!("分辨率 {res_text}"))
                                    .monospace()
                                    .size(11.5)
                                    .color(theme::HUD_MUTED),
                            );

                            let net_color = if t.loss_pct >= 1.0 || session.rtt_ms >= 150 {
                                theme::STATUS_DANGER
                            } else if session.rtt_ms >= 60 || t.dropped_frames > 0 {
                                theme::STATUS_AMBER
                            } else {
                                theme::STATUS_ONLINE
                            };
                            ui.label(
                                RichText::new(format!(
                                    "RTT {} ms  |  丢包 {:.1}% ({} 帧)",
                                    session.rtt_ms, t.loss_pct, t.dropped_frames
                                ))
                                .monospace()
                                .size(11.5)
                                .color(net_color),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!(
                                    "RTT {} ms  |  解码 {:.1} ms",
                                    session.rtt_ms, dec_ms
                                ))
                                .monospace()
                                .size(11.5)
                                .color(theme::HUD_MUTED),
                            );
                        }
                    });
                });
        });
}

fn render_floating_hud_bar(ctx: &Context, session: &mut RemoteSession) {
    let actions = default_hud_actions();
    egui::Area::new(egui::Id::new("uu_floating_hud_bar"))
        .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -14.0))
        .show(ctx, |ui| {
            theme::hud_bar_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for act in &actions {
                        let is_active = if !act.supports_toggle_active {
                            false
                        } else {
                            match act.id {
                                HudActionId::ViewOnly => session.view_only,
                                HudActionId::AppIsolation => {
                                    session.active_popup == Some(act.id)
                                        || session.isolation.active_window_id.is_some()
                                }
                                HudActionId::Privacy => {
                                    session.active_popup == Some(act.id) || session.active_curtain
                                }
                                _ => session.active_popup == Some(act.id),
                            }
                        };

                        let (fill, fg) = if act.tone == HudTone::Danger {
                            (theme::STATUS_DANGER, Color32::WHITE)
                        } else if is_active {
                            match act.tone {
                                HudTone::Warning => (theme::STATUS_AMBER, Color32::BLACK),
                                _ => (theme::UU_BLUE, Color32::WHITE),
                            }
                        } else {
                            (theme::HUD_CARD, theme::HUD_TEXT)
                        };

                        let btn_text = format!("[{}] {}", act.short_tag, act.label);
                        let resp = ui
                            .add(
                                egui::Button::new(RichText::new(btn_text).size(12.5).color(fg))
                                    .fill(fill)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_active { fill } else { theme::HUD_BORDER },
                                    ))
                                    .corner_radius(CornerRadius::same(8)),
                            )
                            .on_hover_text(act.tooltip);

                        if resp.clicked() {
                            handle_hud_action_click(session, act.id);
                        }
                    }
                });
            });
        });
}

fn handle_hud_action_click(session: &mut RemoteSession, id: HudActionId) {
    match id {
        HudActionId::ViewOnly => {
            let next = !session.view_only;
            session.view_only = next;
            session
                .conn
                .send(ControlMessage::SetViewOnly { enabled: next });
        }
        HudActionId::Disconnect => {
            session.conn.disconnect();
            session.want_disconnect = true;
        }
        HudActionId::AppIsolation => {
            if session.active_popup == Some(id) {
                session.active_popup = None;
            } else {
                session.active_popup = Some(id);
                session.conn.send(ControlMessage::ListWindows);
            }
        }
        HudActionId::Terminal => {
            if session.active_popup == Some(id) {
                session.active_popup = None;
            } else {
                session.active_popup = Some(id);
                session.open_terminal_if_needed();
            }
        }
        other => {
            if session.active_popup == Some(other) {
                session.active_popup = None;
            } else {
                session.active_popup = Some(other);
            }
        }
    }
}

fn render_active_popup(
    ctx: &Context,
    session: &mut RemoteSession,
    shortcuts: &mut Vec<ShortcutItem>,
    save_shortcuts_cb: &mut bool,
) {
    let Some(popup) = session.active_popup else {
        return;
    };

    let mut open = true;
    match popup {
        HudActionId::Quality => {
            egui::Window::new("画质与编码配置")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -72.0))
                .show(ctx, |ui| {
                    render_quality_popup(ui, session);
                });
        }
        HudActionId::VirtualKeyboard => {
            egui::Window::new("虚拟键盘")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -72.0))
                .show(ctx, |ui| {
                    render_virtual_keyboard_popup(ui, session);
                });
        }
        HudActionId::Shortcuts => {
            egui::Window::new("自定义快捷键与宏")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(480.0)
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -72.0))
                .show(ctx, |ui| {
                    render_shortcuts_popup(ui, session, shortcuts, save_shortcuts_cb);
                });
        }
        HudActionId::AppIsolation => {
            egui::Window::new("单应用窗口隔离")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_size([520.0, 340.0])
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -72.0))
                .show(ctx, |ui| {
                    render_app_isolation_popup(ui, session);
                });
        }
        HudActionId::Terminal => {
            egui::Window::new("远端 PTY 终端")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_size([680.0, 380.0])
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -72.0))
                .show(ctx, |ui| {
                    render_terminal_popup(ui, session);
                });
        }
        HudActionId::Privacy => {
            egui::Window::new("远端隐私安全控制")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_width(400.0)
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -72.0))
                .show(ctx, |ui| {
                    render_remote_privacy_popup(ui, session);
                });
        }
        HudActionId::ViewOnly | HudActionId::Disconnect => {}
    }

    if !open {
        session.active_popup = None;
    }
}

fn render_quality_popup(ui: &mut Ui, session: &mut RemoteSession) {
    ui.label(RichText::new("快捷画质预设").strong());
    ui.horizontal(|ui| {
        for p in [
            StreamProfilePreset::WeakNet,
            StreamProfilePreset::Balanced,
            StreamProfilePreset::DormLan,
            StreamProfilePreset::Custom,
        ] {
            let selected = session.preset == p;
            if ui.selectable_label(selected, preset_label(p)).clicked() {
                session.preset = p;
                if p != StreamProfilePreset::Custom {
                    let (w, h, fps, kbps) = preset_defaults(p);
                    session.custom_width = w;
                    session.custom_height = h;
                    session.custom_fps = fps;
                    session.custom_bitrate_kbps = kbps;
                    session.apply_stream_config_to_all_open();
                }
            }
        }
    });

    ui.separator();
    ui.label(RichText::new("编码与自定义参数").strong());
    egui::Grid::new("quality_custom_grid")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label("压缩模式");
            ui.horizontal(|ui| {
                for mode in [
                    CompressionMode::LowLatency,
                    CompressionMode::HighEfficiency,
                    CompressionMode::CrispText,
                    CompressionMode::CompatMjpeg,
                ] {
                    let selected = session.compression == mode;
                    if ui
                        .selectable_label(selected, compression_label(mode))
                        .clicked()
                    {
                        session.compression = mode;
                        session.custom_codec = match mode {
                            CompressionMode::CompatMjpeg => VideoCodec::Mjpeg,
                            CompressionMode::HighEfficiency => VideoCodec::Hevc,
                            CompressionMode::LowLatency | CompressionMode::CrispText => {
                                VideoCodec::H264
                            }
                        };
                        session.apply_stream_config_to_all_open();
                    }
                }
            });
            ui.end_row();

            ui.label("视频编码器");
            ui.horizontal(|ui| {
                for c in [VideoCodec::H264, VideoCodec::Hevc, VideoCodec::Mjpeg] {
                    if ui
                        .selectable_value(&mut session.custom_codec, c, codec_label(c))
                        .clicked()
                    {
                        session.compression = match c {
                            VideoCodec::Mjpeg => CompressionMode::CompatMjpeg,
                            VideoCodec::Hevc | VideoCodec::HevcHdr10 => {
                                CompressionMode::HighEfficiency
                            }
                            VideoCodec::H264 => {
                                if matches!(
                                    session.compression,
                                    CompressionMode::CrispText
                                ) {
                                    CompressionMode::CrispText
                                } else {
                                    CompressionMode::LowLatency
                                }
                            }
                        };
                    }
                }
            });
            ui.end_row();

            ui.label("目标分辨率");
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(&mut session.custom_width)
                        .range(640..=3840)
                        .speed(16)
                        .prefix("W:"),
                );
                ui.label("x");
                ui.add(
                    egui::DragValue::new(&mut session.custom_height)
                        .range(360..=2160)
                        .speed(16)
                        .prefix("H:"),
                );
                if ui.small_button("720P").clicked() {
                    session.preset = StreamProfilePreset::Custom;
                    session.custom_width = 1280;
                    session.custom_height = 720;
                }
                if ui.small_button("1080P").clicked() {
                    session.preset = StreamProfilePreset::Custom;
                    session.custom_width = 1920;
                    session.custom_height = 1080;
                }
                if ui.small_button("2K").clicked() {
                    session.preset = StreamProfilePreset::Custom;
                    session.custom_width = 2560;
                    session.custom_height = 1440;
                }
            });
            ui.end_row();

            ui.label("目标帧率 (FPS)");
            ui.add(egui::Slider::new(&mut session.custom_fps, 5..=144).suffix(" fps"));
            ui.end_row();

            ui.label("目标码率 (Kbps)");
            ui.add(
                egui::Slider::new(&mut session.custom_bitrate_kbps, 250..=50_000)
                    .logarithmic(true)
                    .suffix(" kbps"),
            );
            ui.end_row();

            ui.label("HDR10 传输");
            ui.checkbox(&mut session.custom_hdr, "开启 HEVC HDR10（需主机支持）");
            ui.end_row();
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.add(theme::primary_button("立即应用到所有画面")).clicked() {
            session.preset = StreamProfilePreset::Custom;
            session.apply_stream_config_to_all_open();
        }
        if ui.button("请求刷新关键帧").clicked() {
            session.conn.send(ControlMessage::RequestKeyframe {
                monitor_id: session.active_tab,
            });
        }
    });
}

fn render_virtual_keyboard_popup(ui: &mut Ui, session: &mut RemoteSession) {
    if session.view_only {
        ui.label(
            RichText::new("当前处于仅观看模式，虚拟键盘已禁用。")
                .color(theme::STATUS_AMBER),
        );
        return;
    }

    // Sticky modifiers row
    ui.horizontal(|ui| {
        ui.label(RichText::new("粘滞修饰键:").color(theme::HUD_MUTED));
        toggle_mod_btn(ui, "Ctrl", &mut session.vkb_ctrl);
        toggle_mod_btn(ui, "Alt", &mut session.vkb_alt);
        toggle_mod_btn(ui, "Shift", &mut session.vkb_shift);
        toggle_mod_btn(ui, "Win", &mut session.vkb_meta);
        if ui.button("释放修饰键").clicked() {
            session.vkb_ctrl = false;
            session.vkb_alt = false;
            session.vkb_shift = false;
            session.vkb_meta = false;
        }
    });
    ui.add_space(4.0);

    let rows: &[&[(&str, &str)]] = &[
        &[
            ("Esc", "Escape"),
            ("F1", "F1"),
            ("F2", "F2"),
            ("F3", "F3"),
            ("F4", "F4"),
            ("F5", "F5"),
            ("F6", "F6"),
            ("F7", "F7"),
            ("F8", "F8"),
            ("F9", "F9"),
            ("F10", "F10"),
            ("F11", "F11"),
            ("F12", "F12"),
            ("Del", "Delete"),
        ],
        &[
            ("`", "Backquote"),
            ("1", "Digit1"),
            ("2", "Digit2"),
            ("3", "Digit3"),
            ("4", "Digit4"),
            ("5", "Digit5"),
            ("6", "Digit6"),
            ("7", "Digit7"),
            ("8", "Digit8"),
            ("9", "Digit9"),
            ("0", "Digit0"),
            ("-", "Minus"),
            ("=", "Equal"),
            ("Bksp", "Backspace"),
        ],
        &[
            ("Tab", "Tab"),
            ("Q", "KeyQ"),
            ("W", "KeyW"),
            ("E", "KeyE"),
            ("R", "KeyR"),
            ("T", "KeyT"),
            ("Y", "KeyY"),
            ("U", "KeyU"),
            ("I", "KeyI"),
            ("O", "KeyO"),
            ("P", "KeyP"),
            ("[", "BracketLeft"),
            ("]", "BracketRight"),
            ("\\", "Backslash"),
        ],
        &[
            ("A", "KeyA"),
            ("S", "KeyS"),
            ("D", "KeyD"),
            ("F", "KeyF"),
            ("G", "KeyG"),
            ("H", "KeyH"),
            ("J", "KeyJ"),
            ("K", "KeyK"),
            ("L", "KeyL"),
            (";", "Semicolon"),
            ("'", "Quote"),
            ("Enter", "Enter"),
        ],
        &[
            ("Z", "KeyZ"),
            ("X", "KeyX"),
            ("C", "KeyC"),
            ("V", "KeyV"),
            ("B", "KeyB"),
            ("N", "KeyN"),
            ("M", "KeyM"),
            (",", "Comma"),
            (".", "Period"),
            ("/", "Slash"),
            ("Space", "Space"),
        ],
        &[
            ("Home", "Home"),
            ("End", "End"),
            ("PgUp", "PageUp"),
            ("PgDn", "PageDown"),
            ("Up", "ArrowUp"),
            ("Left", "ArrowLeft"),
            ("Down", "ArrowDown"),
            ("Right", "ArrowRight"),
        ],
    ];

    for row in rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for &(label, code) in *row {
                let min_w = match label {
                    "Space" => 96.0,
                    "Enter" | "Bksp" => 54.0,
                    _ => 34.0,
                };
                if ui
                    .add_sized([min_w, 28.0], egui::Button::new(label))
                    .clicked()
                {
                    let mut combo = Vec::new();
                    if session.vkb_ctrl {
                        combo.push("ControlLeft".to_string());
                    }
                    if session.vkb_alt {
                        combo.push("AltLeft".to_string());
                    }
                    if session.vkb_shift {
                        combo.push("ShiftLeft".to_string());
                    }
                    if session.vkb_meta {
                        combo.push("MetaLeft".to_string());
                    }
                    if combo.is_empty() {
                        session.conn.send(ControlMessage::KeyEvent {
                            code: code.to_string(),
                            down: true,
                        });
                        session.conn.send(ControlMessage::KeyEvent {
                            code: code.to_string(),
                            down: false,
                        });
                    } else {
                        combo.push(code.to_string());
                        session.conn.send(ControlMessage::ShortcutCombo {
                            keys: combo,
                            hold_ms: 50,
                        });
                    }
                }
            }
        });
    }
}

fn toggle_mod_btn(ui: &mut Ui, label: &str, active: &mut bool) {
    let btn = if *active {
        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
            .fill(theme::UU_BLUE)
    } else {
        egui::Button::new(label)
    };
    if ui.add(btn).clicked() {
        *active = !*active;
    }
}

fn render_shortcuts_popup(
    ui: &mut Ui,
    session: &mut RemoteSession,
    shortcuts: &mut Vec<ShortcutItem>,
    save_shortcuts_cb: &mut bool,
) {
    if session.view_only {
        ui.label(
            RichText::new("仅观看模式下无法触发快捷键。").color(theme::STATUS_AMBER),
        );
    }

    ui.horizontal_wrapped(|ui| {
        for item in shortcuts.iter() {
            let btn = egui::Button::new(RichText::new(&item.label).size(13.0))
                .corner_radius(CornerRadius::same(8));
            if ui
                .add_enabled(!session.view_only, btn)
                .on_hover_text(item.keys.join(" + "))
                .clicked()
            {
                if item.is_macro && !item.steps.is_empty() {
                    session.conn.send(ControlMessage::MacroSequence {
                        steps: item.steps.clone(),
                    });
                } else if !item.keys.is_empty() {
                    session.conn.send(ControlMessage::ShortcutCombo {
                        keys: item.keys.clone(),
                        hold_ms: item.hold_ms.max(40),
                    });
                }
            }
        }
    });

    ui.separator();
    ui.label(RichText::new("新增自定义快捷键").size(12.5).color(theme::HUD_MUTED));
    ui.horizontal(|ui| {
        ui.add_sized(
            [110.0, 26.0],
            egui::TextEdit::singleline(&mut session.new_shortcut_label).hint_text("名称，如 复制"),
        );
        ui.add_sized(
            [210.0, 26.0],
            egui::TextEdit::singleline(&mut session.new_shortcut_keys)
                .hint_text("按键组合，如 Ctrl+KeyC"),
        );
        if ui.add(theme::primary_button("添加")).clicked() {
            let label = session.new_shortcut_label.trim().to_string();
            let keys: Vec<String> = session
                .new_shortcut_keys
                .split('+')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if !label.is_empty() && !keys.is_empty() {
                shortcuts.push(ShortcutItem {
                    id: format!("custom-{}", uuid::Uuid::new_v4().simple()),
                    label,
                    accent: "cyan".into(),
                    is_macro: false,
                    keys,
                    hold_ms: 50,
                    steps: vec![],
                    pinned: true,
                });
                session.new_shortcut_label.clear();
                session.new_shortcut_keys.clear();
                *save_shortcuts_cb = true;
            }
        }
    });
}

fn render_app_isolation_popup(ui: &mut Ui, session: &mut RemoteSession) {
    ui.horizontal(|ui| {
        if ui.add(theme::primary_button("刷新远端窗口列表")).clicked() {
            session.conn.send(ControlMessage::ListWindows);
        }
        if session.isolation.active_window_id.is_some() {
            if ui.add(theme::danger_button("恢复完整桌面")).clicked() {
                session
                    .conn
                    .send(ControlMessage::RestoreApp { window_id: None });
            }
        }
        if session.monitors.len() > 1 {
            ui.label("移屏目标:");
            egui::ComboBox::from_id_salt("isolate_mon_combo")
                .selected_text(format!("显示器 {}", session.isolate_target_monitor + 1))
                .width(100.0)
                .show_ui(ui, |ui| {
                    for m in &session.monitors {
                        ui.selectable_value(
                            &mut session.isolate_target_monitor,
                            m.id,
                            format!("显示器 {}", m.id + 1),
                        );
                    }
                });
        }
    });

    if let Some(ref note) = session.isolation.note {
        ui.add_space(4.0);
        ui.label(RichText::new(note).size(12.0).color(theme::HUD_MUTED));
    }
    ui.separator();

    egui::ScrollArea::vertical()
        .max_height(240.0)
        .show(ui, |ui| {
            if session.windows.is_empty() {
                ui.label(
                    RichText::new("暂无可隔离窗口，点击上方「刷新远端窗口列表」获取。")
                        .color(theme::HUD_MUTED),
                );
            } else {
                let target_mon = session.isolate_target_monitor;
                let has_multi_mon = session.monitors.len() > 1;
                for w in &session.windows {
                    egui::Frame::new()
                        .fill(theme::HUD_CARD)
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&w.title).strong());
                                    ui.label(
                                        RichText::new(format!(
                                            "{}  |  {}x{}  |  屏 {}",
                                            w.process_name,
                                            w.width,
                                            w.height,
                                            w.monitor_id + 1
                                        ))
                                        .size(11.5)
                                        .color(theme::HUD_MUTED),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.add(theme::primary_button("直接采集")).clicked() {
                                            session.conn.send(ControlMessage::IsolateApp {
                                                window_id: w.id,
                                                mode: IsolateMode::DirectWindowCapture,
                                            });
                                        }
                                        if has_multi_mon && ui.button("移至副屏").clicked() {
                                            session.conn.send(ControlMessage::IsolateApp {
                                                window_id: w.id,
                                                mode: IsolateMode::MoveToMonitor {
                                                    monitor_id: target_mon,
                                                    fullscreen: true,
                                                },
                                            });
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(4.0);
                }
            }
        });
}

fn render_terminal_popup(ui: &mut Ui, session: &mut RemoteSession) {
    ui.horizontal(|ui| {
        let status = match (&session.term_id, session.term_exited) {
            (Some(_), None) => "终端已连接",
            (Some(_), Some(code)) => {
                ui.label(
                    RichText::new(format!("进程已退出 (code {code})"))
                        .color(theme::STATUS_AMBER),
                );
                ""
            }
            (None, _) => "未开启",
        };
        if !status.is_empty() {
            ui.label(RichText::new(status).color(theme::STATUS_ONLINE));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("重启终端").clicked() {
                if let Some(old_id) = session.term_id.take() {
                    session
                        .conn
                        .send(ControlMessage::TermClose { term_id: old_id });
                }
                session.term_output.clear();
                session.open_terminal_if_needed();
            }
            if ui.button("清屏").clicked() {
                session.term_output.clear();
            }
            if ui.button("Ctrl+C").clicked() {
                if let Some(ref tid) = session.term_id {
                    session.conn.send(ControlMessage::TermInput {
                        term_id: tid.clone(),
                        data: "\x03".into(),
                    });
                }
            }
            if ui.button("Tab").clicked() {
                if let Some(ref tid) = session.term_id {
                    session.conn.send(ControlMessage::TermInput {
                        term_id: tid.clone(),
                        data: "\t".into(),
                    });
                }
            }
        });
    });

    ui.separator();

    egui::Frame::new()
        .fill(Color32::from_rgb(0x0D, 0x10, 0x16))
        .stroke(Stroke::new(1.0_f32, theme::HUD_BORDER))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.add(
                        egui::Label::new(
                            RichText::new(if session.term_output.is_empty() {
                                "等待远端终端输出..."
                            } else {
                                &session.term_output
                            })
                            .monospace()
                            .size(12.5)
                            .color(Color32::from_rgb(0xE2, 0xE8, 0xF0)),
                        )
                        .wrap(),
                    );
                });
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let resp = ui.add_sized(
            [ui.available_width() - 78.0, 28.0],
            egui::TextEdit::singleline(&mut session.term_input_line)
                .font(egui::TextStyle::Monospace)
                .hint_text("输入命令后按 Enter 发送..."),
        );
        let send_enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let clicked = ui.add_sized([68.0, 28.0], theme::primary_button("发送")).clicked();

        if send_enter || clicked {
            if let Some(ref tid) = session.term_id {
                let mut payload = std::mem::take(&mut session.term_input_line);
                payload.push('\r');
                session.conn.send(ControlMessage::TermInput {
                    term_id: tid.clone(),
                    data: payload,
                });
            }
            resp.request_focus();
        }
    });
}

fn render_remote_privacy_popup(ui: &mut Ui, session: &mut RemoteSession) {
    ui.horizontal(|ui| {
        let curtain_str = if session.active_curtain {
            "防窥黑屏: 已激活"
        } else {
            "防窥黑屏: 未激活"
        };
        ui.label(
            RichText::new(curtain_str).color(if session.active_curtain {
                theme::STATUS_AMBER
            } else {
                theme::HUD_MUTED
            }),
        );
        ui.separator();
        let blk_str = if session.local_input_blocked {
            "被控键鼠: 已禁用"
        } else {
            "被控键鼠: 正常"
        };
        ui.label(RichText::new(blk_str).color(theme::HUD_MUTED));
    });

    if let Some(ref note) = session.privacy_note {
        ui.label(RichText::new(note).size(12.0).color(theme::HUD_MUTED));
    }

    ui.separator();
    let mut cfg = session.privacy;
    let mut changed = false;

    changed |= ui
        .checkbox(&mut cfg.black_screen_block_input, "被控端防窥黑屏 + 禁键鼠")
        .changed();
    changed |= ui
        .checkbox(&mut cfg.auto_lock_on_disconnect, "远程结束后锁屏")
        .changed();
    changed |= ui
        .checkbox(&mut cfg.auto_unlock_on_connect, "连入自动解锁")
        .changed();

    if changed {
        session.privacy = cfg;
        session
            .conn
            .send(ControlMessage::UpdatePrivacy { config: cfg });
    }
}

/// Strip ANSI CSI / OSC escape sequences so remote PTY output renders cleanly.
pub fn strip_ansi_sequences(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    // CSI sequence ends with 0x40..=0x7E
                    while let Some(nc) = chars.next() {
                        if ('@'..='~').contains(&nc) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    // OSC sequence ends with BEL (\x07) or ST (\x1b\\)
                    while let Some(nc) = chars.next() {
                        if nc == '\x07' {
                            break;
                        }
                        if nc == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_ansi_keeps_plain_text() {
        let raw = "\x1b[32mhello\x1b[0m world\r\n\x1b]0;PowerShell\x07line2";
        assert_eq!(strip_ansi_sequences(raw), "hello world\nline2");
    }
}
