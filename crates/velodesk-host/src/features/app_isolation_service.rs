use crate::features::video_stream::VideoStreamService;
use crate::OutboundPacket;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tracing::{info, warn};
use velodesk_core::{ScreenCapturer, WindowManager};
use velodesk_proto::{ControlMessage, IsolateMode};

#[derive(Debug, Clone)]
struct SessionIsolationState {
    active_window_id: u64,
    mode: IsolateMode,
    stream_monitor_id: u16,
    moved_window_ids: HashSet<u64>,
}

pub struct AppIsolationService {
    capturer: Arc<dyn ScreenCapturer>,
    window_mgr: Arc<dyn WindowManager>,
    sessions: Mutex<HashMap<u64, SessionIsolationState>>,
}

impl AppIsolationService {
    pub fn new(
        capturer: Arc<dyn ScreenCapturer>,
        window_mgr: Arc<dyn WindowManager>,
    ) -> Arc<Self> {
        Arc::new(Self {
            capturer,
            window_mgr,
            sessions: Mutex::new(HashMap::new()),
        })
    }

    pub fn active_direct_capture_window(&self, session_id: u64, monitor_id: u16) -> Option<u64> {
        let map = self.sessions.lock().unwrap();
        let state = map.get(&session_id)?;
        if matches!(state.mode, IsolateMode::DirectWindowCapture)
            && state.stream_monitor_id == monitor_id
        {
            Some(state.active_window_id)
        } else {
            None
        }
    }

    pub fn list_windows(&self, out_tx: &mpsc::Sender<OutboundPacket>) {
        match self.window_mgr.list_windows() {
            Ok(windows) => {
                if let Ok(json) = serde_json::to_string(&ControlMessage::WindowList { windows }) {
                    let _ = out_tx.try_send(OutboundPacket::Text(json));
                }
            }
            Err(e) => {
                warn!("list_windows failed: {e}");
                if let Ok(json) = serde_json::to_string(&ControlMessage::Error {
                    message: format!("failed to list windows: {e}"),
                }) {
                    let _ = out_tx.try_send(OutboundPacket::Text(json));
                }
            }
        }
    }

    pub fn isolate_app(
        &self,
        session_id: u64,
        window_id: u64,
        mode: IsolateMode,
        video: &Arc<VideoStreamService>,
        out_tx: &mpsc::Sender<OutboundPacket>,
    ) {
        // If session was previously isolating a different window in MoveToMonitor mode, restore it first.
        let prev_moved: Vec<u64> = {
            let mut map = self.sessions.lock().unwrap();
            if let Some(prev) = map.get_mut(&session_id) {
                let to_restore: Vec<u64> = prev
                    .moved_window_ids
                    .iter()
                    .copied()
                    .filter(|id| *id != window_id)
                    .collect();
                for id in &to_restore {
                    prev.moved_window_ids.remove(id);
                }
                to_restore
            } else {
                Vec::new()
            }
        };
        for old_wid in prev_moved {
            let _ = self.window_mgr.restore_window(old_wid);
        }

        match mode.clone() {
            IsolateMode::MoveToMonitor {
                monitor_id,
                fullscreen,
            } => {
                let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
                let Some(target_mon) = monitors
                    .iter()
                    .find(|m| m.id == monitor_id)
                    .or_else(|| monitors.first())
                else {
                    self.send_error(out_tx, "no monitors available for app isolation");
                    return;
                };

                match self
                    .window_mgr
                    .move_window_to_monitor(window_id, target_mon, fullscreen)
                {
                    Ok(win) => {
                        let stream_mon_id = target_mon.id;
                        // Ensure stream on this monitor is not stuck in DirectWindowCapture
                        video.set_session_window_target(session_id, stream_mon_id, None);
                        let mut moved = HashSet::new();
                        moved.insert(window_id);
                        self.sessions.lock().unwrap().insert(
                            session_id,
                            SessionIsolationState {
                                active_window_id: window_id,
                                mode: mode.clone(),
                                stream_monitor_id: stream_mon_id,
                                moved_window_ids: moved,
                            },
                        );
                        info!(
                            "isolated window {window_id} ({}) on monitor {stream_mon_id} (fullscreen={fullscreen})",
                            win.title
                        );
                        self.send_status(
                            out_tx,
                            ControlMessage::AppIsolationStatus {
                                active_window_id: Some(window_id),
                                window_title: Some(win.title),
                                mode: Some(mode),
                                stream_monitor_id: Some(stream_mon_id),
                                note: Some(format!(
                                    "Window moved to monitor {}",
                                    stream_mon_id + 1
                                )),
                            },
                        );
                    }
                    Err(e) => {
                        warn!("move_window_to_monitor failed for {window_id}: {e}");
                        self.send_error(out_tx, &format!("isolate app failed: {e}"));
                    }
                }
            }
            IsolateMode::DirectWindowCapture => {
                let win = match self.window_mgr.get_window_info(window_id) {
                    Ok(Some(w)) => w,
                    Ok(None) => {
                        self.send_error(out_tx, &format!("window {window_id} not found"));
                        return;
                    }
                    Err(e) => {
                        self.send_error(out_tx, &format!("failed to inspect window {window_id}: {e}"));
                        return;
                    }
                };

                let stream_mon_id = video
                    .first_subscribed_monitor(session_id)
                    .unwrap_or(win.monitor_id);

                video.set_session_window_target(session_id, stream_mon_id, Some(window_id));

                self.sessions.lock().unwrap().insert(
                    session_id,
                    SessionIsolationState {
                        active_window_id: window_id,
                        mode: IsolateMode::DirectWindowCapture,
                        stream_monitor_id: stream_mon_id,
                        moved_window_ids: HashSet::new(),
                    },
                );

                info!(
                    "enabled direct window capture for window {window_id} ({}) on slot {stream_mon_id}",
                    win.title
                );
                self.send_status(
                    out_tx,
                    ControlMessage::AppIsolationStatus {
                        active_window_id: Some(window_id),
                        window_title: Some(win.title),
                        mode: Some(IsolateMode::DirectWindowCapture),
                        stream_monitor_id: Some(stream_mon_id),
                        note: Some("Direct window capture active".into()),
                    },
                );
            }
        }
    }

    pub fn restore_app(
        &self,
        session_id: u64,
        window_id: Option<u64>,
        video: &Arc<VideoStreamService>,
        out_tx: &mpsc::Sender<OutboundPacket>,
    ) {
        let removed = self.sessions.lock().unwrap().remove(&session_id);
        let mut restored_any = false;

        if let Some(state) = removed {
            if matches!(state.mode, IsolateMode::DirectWindowCapture) {
                video.set_session_window_target(session_id, state.stream_monitor_id, None);
            }
            for wid in state.moved_window_ids {
                if self.window_mgr.restore_window(wid).unwrap_or(false) {
                    restored_any = true;
                }
            }
            if let Some(explicit_id) = window_id {
                if self.window_mgr.restore_window(explicit_id).unwrap_or(false) {
                    restored_any = true;
                }
            }
        } else if let Some(explicit_id) = window_id {
            if self.window_mgr.restore_window(explicit_id).unwrap_or(false) {
                restored_any = true;
            }
        }

        let note = if restored_any {
            Some("Window restored to original position".into())
        } else {
            Some("App isolation cleared".into())
        };

        self.send_status(
            out_tx,
            ControlMessage::AppIsolationStatus {
                active_window_id: None,
                window_title: None,
                mode: None,
                stream_monitor_id: None,
                note,
            },
        );
    }

    pub fn cleanup_session(&self, session_id: u64) {
        let removed = self.sessions.lock().unwrap().remove(&session_id);
        if let Some(state) = removed {
            for wid in state.moved_window_ids {
                let _ = self.window_mgr.restore_window(wid);
            }
        }
    }

    fn send_status(&self, out_tx: &mpsc::Sender<OutboundPacket>, msg: ControlMessage) {
        if let Ok(json) = serde_json::to_string(&msg) {
            let _ = out_tx.try_send(OutboundPacket::Text(json));
        }
    }

    fn send_error(&self, out_tx: &mpsc::Sender<OutboundPacket>, msg: &str) {
        if let Ok(json) = serde_json::to_string(&ControlMessage::Error {
            message: msg.to_string(),
        }) {
            let _ = out_tx.try_send(OutboundPacket::Text(json));
        }
    }
}
