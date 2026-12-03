use crate::OutboundPacket;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tracing::{debug, warn};
use velodesk_core::PtySession;
use velodesk_proto::ControlMessage;

pub struct TerminalService {
    sessions: Mutex<HashMap<u64, HashMap<String, Arc<PtySession>>>>,
}

impl TerminalService {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            sessions: Mutex::new(HashMap::new()),
        })
    }

    pub fn open(
        &self,
        session_id: u64,
        term_id: String,
        cols: u16,
        rows: u16,
        shell: Option<String>,
        out_tx: &mpsc::Sender<OutboundPacket>,
    ) {
        // Replace any existing PTY under the same (session_id, term_id)
        self.close(session_id, &term_id);

        let tx_out = out_tx.clone();
        let tid_out = term_id.clone();
        let tx_exit = out_tx.clone();
        let tid_exit = term_id.clone();

        match PtySession::spawn(
            cols,
            rows,
            shell.as_deref(),
            move |chunk| {
                if let Ok(json) = serde_json::to_string(&ControlMessage::TermOutput {
                    term_id: tid_out.clone(),
                    data: chunk,
                }) {
                    let _ = tx_out.blocking_send(OutboundPacket::Text(json));
                }
            },
            move |code| {
                if let Ok(json) = serde_json::to_string(&ControlMessage::TermExit {
                    term_id: tid_exit.clone(),
                    code,
                }) {
                    let _ = tx_exit.blocking_send(OutboundPacket::Text(json));
                }
            },
        ) {
            Ok(pty) => {
                debug!("opened PTY session_id={session_id} term_id={term_id} ({cols}x{rows})");
                let mut map = self.sessions.lock().unwrap();
                map.entry(session_id)
                    .or_default()
                    .insert(term_id, Arc::new(pty));
            }
            Err(e) => {
                warn!("failed to open PTY term_id={term_id}: {e}");
                if let Ok(json) = serde_json::to_string(&ControlMessage::Error {
                    message: format!("failed to open terminal {term_id}: {e}"),
                }) {
                    let _ = out_tx.try_send(OutboundPacket::Text(json));
                }
                if let Ok(json) = serde_json::to_string(&ControlMessage::TermExit {
                    term_id,
                    code: -1,
                }) {
                    let _ = out_tx.try_send(OutboundPacket::Text(json));
                }
            }
        }
    }

    pub fn input(&self, session_id: u64, term_id: &str, data: &str) {
        let pty = {
            let map = self.sessions.lock().unwrap();
            map.get(&session_id)
                .and_then(|terms| terms.get(term_id))
                .cloned()
        };
        if let Some(pty) = pty {
            if let Err(e) = pty.write_input(data) {
                warn!("PTY write_input error term_id={term_id}: {e}");
            }
        }
    }

    pub fn resize(&self, session_id: u64, term_id: &str, cols: u16, rows: u16) {
        let pty = {
            let map = self.sessions.lock().unwrap();
            map.get(&session_id)
                .and_then(|terms| terms.get(term_id))
                .cloned()
        };
        if let Some(pty) = pty {
            if let Err(e) = pty.resize(cols, rows) {
                warn!("PTY resize error term_id={term_id}: {e}");
            }
        }
    }

    pub fn close(&self, session_id: u64, term_id: &str) {
        let removed = {
            let mut map = self.sessions.lock().unwrap();
            map.get_mut(&session_id).and_then(|terms| terms.remove(term_id))
        };
        if let Some(pty) = removed {
            pty.close();
        }
    }

    pub fn cleanup_session(&self, session_id: u64) {
        let removed = {
            let mut map = self.sessions.lock().unwrap();
            map.remove(&session_id)
        };
        if let Some(terms) = removed {
            for (term_id, pty) in terms {
                debug!("cleaning up PTY on disconnect session_id={session_id} term_id={term_id}");
                pty.close();
            }
        }
    }

    pub fn active_count_for_session(&self, session_id: u64) -> usize {
        self.sessions
            .lock()
            .unwrap()
            .get(&session_id)
            .map(|m| m.len())
            .unwrap_or(0)
    }
}
