pub mod app_isolation_service;
pub mod input_guard;
pub mod privacy_service;
pub mod terminal_service;
pub mod video_stream;

use crate::OutboundPacket;
use app_isolation_service::AppIsolationService;
use input_guard::InputGuardService;
use privacy_service::PrivacyService;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use terminal_service::TerminalService;
use tokio::sync::mpsc;
use velodesk_core::platform::{get_clipboard_text, set_clipboard_text};
use velodesk_proto::ControlMessage;
use video_stream::VideoStreamService;

pub struct FeatureRouter {
    pub video: Arc<VideoStreamService>,
    pub input_guard: Arc<InputGuardService>,
    pub privacy: Arc<PrivacyService>,
    pub terminal: Arc<TerminalService>,
    pub app_isolation: Arc<AppIsolationService>,
}

impl FeatureRouter {
    pub fn new(
        video: Arc<VideoStreamService>,
        input_guard: Arc<InputGuardService>,
        privacy: Arc<PrivacyService>,
        terminal: Arc<TerminalService>,
        app_isolation: Arc<AppIsolationService>,
    ) -> Self {
        Self {
            video,
            input_guard,
            privacy,
            terminal,
            app_isolation,
        }
    }

    pub async fn dispatch(
        &self,
        session_id: u64,
        ctrl: ControlMessage,
        out_tx: &mpsc::Sender<OutboundPacket>,
    ) {
        match ctrl {
            // Video streaming
            ControlMessage::SubscribeMonitor { config } => {
                self.video.subscribe(session_id, config);
            }
            ControlMessage::UnsubscribeMonitor { monitor_id } => {
                self.video.unsubscribe(session_id, monitor_id);
            }
            ControlMessage::UpdateStreamConfig { config } => {
                self.video.update_config(session_id, config);
            }
            ControlMessage::RequestKeyframe { monitor_id } => {
                self.video.request_keyframe(session_id, monitor_id);
            }

            // View-Only & Input Guard
            ControlMessage::SetViewOnly { enabled } => {
                self.input_guard.set_view_only(session_id, enabled, out_tx);
            }
            ControlMessage::MouseMove {
                monitor_id,
                norm_x,
                norm_y,
                relative_dx,
                relative_dy,
                relative_mode,
            } => {
                self.input_guard.handle_mouse_move(
                    session_id,
                    monitor_id,
                    norm_x,
                    norm_y,
                    relative_dx,
                    relative_dy,
                    relative_mode,
                    &self.video,
                    &self.app_isolation,
                );
            }
            ControlMessage::MouseButton {
                monitor_id,
                button,
                down,
                norm_x,
                norm_y,
            } => {
                self.input_guard.handle_mouse_button(
                    session_id,
                    monitor_id,
                    button,
                    down,
                    norm_x,
                    norm_y,
                    &self.video,
                    &self.app_isolation,
                );
            }
            ControlMessage::MouseWheel {
                delta_x, delta_y, ..
            } => {
                self.input_guard
                    .handle_mouse_wheel(session_id, delta_x, delta_y);
            }
            ControlMessage::KeyEvent { code, down } => {
                self.input_guard.handle_key_event(session_id, &code, down);
            }
            ControlMessage::ShortcutCombo { keys, hold_ms } => {
                self.input_guard
                    .handle_shortcut_combo(session_id, keys, hold_ms);
            }
            ControlMessage::MacroSequence { steps } => {
                self.input_guard.handle_macro_sequence(session_id, steps);
            }
            ControlMessage::TextInput { text } => {
                self.input_guard.handle_text_input(session_id, &text);
            }
            ControlMessage::SystemAction { action } => {
                self.input_guard
                    .handle_system_action(session_id, action, out_tx);
            }

            // Interactive PTY Remote Terminal
            ControlMessage::TermOpen {
                term_id,
                cols,
                rows,
                shell,
            } => {
                self.terminal
                    .open(session_id, term_id, cols, rows, shell, out_tx);
            }
            ControlMessage::TermInput { term_id, data } => {
                self.terminal.input(session_id, &term_id, &data);
            }
            ControlMessage::TermResize {
                term_id,
                cols,
                rows,
            } => {
                self.terminal.resize(session_id, &term_id, cols, rows);
            }
            ControlMessage::TermClose { term_id } => {
                self.terminal.close(session_id, &term_id);
            }

            // Single-App Isolation
            ControlMessage::ListWindows => {
                self.app_isolation.list_windows(out_tx);
            }
            ControlMessage::IsolateApp { window_id, mode } => {
                self.app_isolation
                    .isolate_app(session_id, window_id, mode, &self.video, out_tx);
            }
            ControlMessage::RestoreApp { window_id } => {
                self.app_isolation
                    .restore_app(session_id, window_id, &self.video, out_tx);
            }

            // Privacy
            ControlMessage::UpdatePrivacy { config } => {
                let _ = self.privacy.update_privacy(config);
            }

            // Clipboard
            ControlMessage::ClipboardSync { text } => {
                if text.is_empty() {
                    if let Ok(host_clip) = get_clipboard_text() {
                        if let Ok(json) = serde_json::to_string(&ControlMessage::ClipboardSync {
                            text: host_clip,
                        }) {
                            let _ = out_tx.try_send(OutboundPacket::Text(json));
                        }
                    }
                } else if !self.input_guard.is_view_only(session_id) {
                    let _ = set_clipboard_text(&text);
                }
            }

            // Ping / Pong
            ControlMessage::Ping { seq, client_ts_ms } => {
                let host_ts_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                if let Ok(json) = serde_json::to_string(&ControlMessage::Pong {
                    seq,
                    client_ts_ms,
                    host_ts_ms,
                }) {
                    let _ = out_tx.try_send(OutboundPacket::Text(json));
                }
            }

            _ => {}
        }
    }

    pub fn on_session_disconnected(&self, session_id: u64) {
        self.video.cleanup_session(session_id);
        self.input_guard.cleanup_session(session_id);
        self.terminal.cleanup_session(session_id);
        self.app_isolation.cleanup_session(session_id);
    }
}
