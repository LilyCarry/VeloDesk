use crate::features::app_isolation_service::AppIsolationService;
use crate::features::video_stream::VideoStreamService;
use crate::OutboundPacket;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use velodesk_core::{execute_system_action, InputInjector, WindowManager};
use velodesk_proto::{ControlMessage, MacroStep, MouseButtonKind, SystemActionKind};

pub struct InputGuardService {
    input: Arc<dyn InputInjector>,
    window_mgr: Arc<dyn WindowManager>,
    dry_run_system_actions: bool,
    view_only_sessions: Mutex<HashMap<u64, bool>>,
}

impl InputGuardService {
    pub fn new(
        input: Arc<dyn InputInjector>,
        window_mgr: Arc<dyn WindowManager>,
        dry_run_system_actions: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            input,
            window_mgr,
            dry_run_system_actions,
            view_only_sessions: Mutex::new(HashMap::new()),
        })
    }

    pub fn set_view_only(
        &self,
        session_id: u64,
        enabled: bool,
        out_tx: &mpsc::Sender<OutboundPacket>,
    ) {
        self.view_only_sessions
            .lock()
            .unwrap()
            .insert(session_id, enabled);
        if let Ok(json) = serde_json::to_string(&ControlMessage::ViewOnlyStatus { enabled }) {
            let _ = out_tx.try_send(OutboundPacket::Text(json));
        }
    }

    pub fn is_view_only(&self, session_id: u64) -> bool {
        self.view_only_sessions
            .lock()
            .unwrap()
            .get(&session_id)
            .copied()
            .unwrap_or(false)
    }

    pub fn cleanup_session(&self, session_id: u64) {
        self.view_only_sessions.lock().unwrap().remove(&session_id);
    }

    fn resolve_direct_capture_window(
        &self,
        session_id: u64,
        monitor_id: u16,
        video: &VideoStreamService,
        isolation: &AppIsolationService,
    ) -> Option<u64> {
        video
            .active_window_for_session_monitor(session_id, monitor_id)
            .or_else(|| isolation.active_direct_capture_window(session_id, monitor_id))
    }

    fn map_norm_to_window_px(&self, window_id: u64, norm_x: f64, norm_y: f64) -> Option<(i32, i32)> {
        let win = self.window_mgr.get_window_info(window_id).ok()??;
        let nx = norm_x.clamp(0.0, 1.0);
        let ny = norm_y.clamp(0.0, 1.0);
        let px = win.x + (nx * (win.width.saturating_sub(1) as f64)).round() as i32;
        let py = win.y + (ny * (win.height.saturating_sub(1) as f64)).round() as i32;
        Some((px, py))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_mouse_move(
        &self,
        session_id: u64,
        monitor_id: u16,
        norm_x: f64,
        norm_y: f64,
        relative_dx: i32,
        relative_dy: i32,
        relative_mode: bool,
        video: &VideoStreamService,
        isolation: &AppIsolationService,
    ) {
        if self.is_view_only(session_id) || !norm_x.is_finite() || !norm_y.is_finite() {
            return;
        }
        if relative_mode {
            let _ = self.input.mouse_move_rel(relative_dx, relative_dy);
            return;
        }
        if let Some(wid) = self.resolve_direct_capture_window(session_id, monitor_id, video, isolation) {
            if let Some((px, py)) = self.map_norm_to_window_px(wid, norm_x, norm_y) {
                let _ = self.input.mouse_move_px(px, py);
                return;
            }
        }
        let _ = self.input.mouse_move_abs(monitor_id, norm_x, norm_y);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_mouse_button(
        &self,
        session_id: u64,
        monitor_id: u16,
        button: MouseButtonKind,
        down: bool,
        norm_x: f64,
        norm_y: f64,
        video: &VideoStreamService,
        isolation: &AppIsolationService,
    ) {
        if self.is_view_only(session_id) || !norm_x.is_finite() || !norm_y.is_finite() {
            return;
        }
        if let Some(wid) = self.resolve_direct_capture_window(session_id, monitor_id, video, isolation) {
            if let Some((px, py)) = self.map_norm_to_window_px(wid, norm_x, norm_y) {
                if down {
                    let _ = self.window_mgr.focus_window(wid);
                }
                let _ = self.input.mouse_button_px(button, down, px, py);
                return;
            }
        }
        let _ = self
            .input
            .mouse_button(monitor_id, button, down, norm_x, norm_y);
    }

    pub fn handle_mouse_wheel(&self, session_id: u64, delta_x: f64, delta_y: f64) {
        if self.is_view_only(session_id) || !delta_x.is_finite() || !delta_y.is_finite() {
            return;
        }
        let _ = self.input.mouse_wheel(delta_x, delta_y);
    }

    pub fn handle_key_event(&self, session_id: u64, code: &str, down: bool) {
        if self.is_view_only(session_id) {
            return;
        }
        let _ = self.input.key_event(code, down);
    }

    pub fn handle_shortcut_combo(&self, session_id: u64, keys: Vec<String>, hold_ms: u32) {
        if self.is_view_only(session_id) {
            return;
        }
        let input = Arc::clone(&self.input);
        tokio::task::spawn_blocking(move || {
            let _ = input.execute_combo(&keys, hold_ms);
        });
    }

    pub fn handle_macro_sequence(&self, session_id: u64, steps: Vec<MacroStep>) {
        if self.is_view_only(session_id) {
            return;
        }
        let input = Arc::clone(&self.input);
        tokio::task::spawn_blocking(move || {
            let _ = input.execute_macro(&steps);
        });
    }

    pub fn handle_text_input(&self, session_id: u64, text: &str) {
        if self.is_view_only(session_id) {
            return;
        }
        let _ = self.input.type_text(text);
    }

    pub fn handle_system_action(
        &self,
        session_id: u64,
        action: SystemActionKind,
        out_tx: &mpsc::Sender<OutboundPacket>,
    ) {
        if self.is_view_only(session_id) {
            return;
        }
        let feedback = match execute_system_action(action, self.dry_run_system_actions) {
            Ok(msg) => {
                tracing::info!(session_id, ?action, "{msg}");
                msg
            }
            Err(e) => {
                tracing::warn!(session_id, ?action, "system action failed: {e}");
                format!("系统操作失败: {e}")
            }
        };
        if let Ok(json) = serde_json::to_string(&ControlMessage::Error { message: feedback }) {
            let _ = out_tx.try_send(OutboundPacket::Text(json));
        }
    }
}
