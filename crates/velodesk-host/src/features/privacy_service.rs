use crate::{OutboundPacket, SessionSlot};
use anyhow::Result;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use velodesk_core::config::{save_host_config, HostPersistentConfig};
use velodesk_core::privacy::{PrivacyManager, PrivacyRuntime};
use velodesk_proto::{ControlMessage, PrivacyConfig, UnlockCapabilityStatus};

pub struct PrivacyService {
    config: Arc<Mutex<HostPersistentConfig>>,
    privacy: Arc<PrivacyManager>,
    sessions: Arc<Mutex<HashMap<u64, SessionSlot>>>,
}

impl PrivacyService {
    pub(crate) fn new(
        config: Arc<Mutex<HostPersistentConfig>>,
        privacy: Arc<PrivacyManager>,
        sessions: Arc<Mutex<HashMap<u64, SessionSlot>>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            config,
            privacy,
            sessions,
        })
    }

    pub fn current_state(&self) -> PrivacyRuntime {
        self.privacy.current_state()
    }

    pub fn unlock_status(&self) -> UnlockCapabilityStatus {
        self.privacy.unlock_status()
    }

    pub fn on_first_session_connected(&self) -> PrivacyRuntime {
        self.privacy.apply_session_start()
    }

    pub fn on_last_session_disconnected(&self) -> PrivacyRuntime {
        self.privacy.apply_session_end()
    }

    pub fn update_privacy(&self, new_cfg: PrivacyConfig) -> Result<PrivacyRuntime> {
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.privacy = new_cfg;
            save_host_config(&cfg)?;
        }
        let has_sessions = !self.sessions.lock().unwrap().is_empty();
        let runtime = self.privacy.apply_config_update(new_cfg, has_sessions);
        self.broadcast_control(&ControlMessage::PrivacyStatus {
            active_curtain: runtime.active_curtain,
            local_input_blocked: runtime.local_input_blocked,
            config: runtime.config,
            note: runtime.last_note.clone(),
        });
        Ok(runtime)
    }

    fn broadcast_control(&self, msg: &ControlMessage) {
        if let Ok(json) = serde_json::to_string(msg) {
            let pkt = OutboundPacket::Text(json);
            let sessions = self.sessions.lock().unwrap();
            for slot in sessions.values() {
                let _ = slot.tx.try_send(pkt.clone());
            }
        }
    }
}
