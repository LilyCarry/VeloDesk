use anyhow::Result;
use std::sync::{Arc, Mutex};
use velodesk_proto::{PrivacyConfig, UnlockCapabilityStatus};

#[derive(Debug, Clone)]
pub struct PrivacyRuntime {
    pub active_curtain: bool,
    pub local_input_blocked: bool,
    pub config: PrivacyConfig,
    pub last_note: Option<String>,
}

pub trait PrivacyController: Send + Sync {
    fn set_curtain_and_block(&self, enable: bool) -> Result<Option<String>>;
    fn lock_workstation(&self) -> Result<Option<String>>;
    fn wake_and_unlock(&self) -> Result<Option<String>>;
    fn unlock_status(&self) -> UnlockCapabilityStatus;
}

pub struct PrivacyManager {
    controller: Arc<dyn PrivacyController>,
    dry_run: bool,
    state: Mutex<PrivacyRuntime>,
}

impl PrivacyManager {
    pub fn new(
        controller: Arc<dyn PrivacyController>,
        initial_config: PrivacyConfig,
        dry_run: bool,
    ) -> Self {
        Self {
            controller,
            dry_run,
            state: Mutex::new(PrivacyRuntime {
                active_curtain: false,
                local_input_blocked: false,
                config: initial_config,
                last_note: None,
            }),
        }
    }

    pub fn current_state(&self) -> PrivacyRuntime {
        self.state.lock().unwrap().clone()
    }

    pub fn unlock_status(&self) -> UnlockCapabilityStatus {
        self.controller.unlock_status()
    }

    pub fn apply_session_start(&self) -> PrivacyRuntime {
        let cfg = self.state.lock().unwrap().config;
        let mut notes = Vec::new();

        if cfg.auto_unlock_on_connect {
            if self.dry_run {
                notes.push("dry-run: auto-unlock triggered".to_string());
            } else {
                match self.controller.wake_and_unlock() {
                    Ok(Some(n)) => notes.push(n),
                    Ok(None) => {}
                    Err(e) => notes.push(format!("auto-unlock warning: {e}")),
                }
            }
        }

        let mut active_curtain = false;
        let mut local_input_blocked = false;
        if cfg.black_screen_block_input {
            if self.dry_run {
                active_curtain = true;
                local_input_blocked = true;
                notes.push("dry-run: black-screen & local-input-block enabled".to_string());
            } else {
                match self.controller.set_curtain_and_block(true) {
                    Ok(note) => {
                        active_curtain = true;
                        local_input_blocked = true;
                        if let Some(n) = note {
                            notes.push(n);
                        }
                    }
                    Err(e) => notes.push(format!("curtain error: {e}")),
                }
            }
        }

        let mut guard = self.state.lock().unwrap();
        guard.active_curtain = active_curtain;
        guard.local_input_blocked = local_input_blocked;
        guard.last_note = if notes.is_empty() {
            None
        } else {
            Some(notes.join("; "))
        };
        guard.clone()
    }

    pub fn apply_config_update(&self, new_cfg: PrivacyConfig, has_active_session: bool) -> PrivacyRuntime {
        let prev_curtain = {
            let mut guard = self.state.lock().unwrap();
            guard.config = new_cfg;
            guard.active_curtain
        };

        let mut notes = Vec::new();
        let want_curtain = has_active_session && new_cfg.black_screen_block_input;
        let mut active_curtain = prev_curtain;
        let mut local_input_blocked = prev_curtain;

        if want_curtain != prev_curtain {
            if self.dry_run {
                active_curtain = want_curtain;
                local_input_blocked = want_curtain;
                notes.push(format!(
                    "dry-run: black-screen & local-input-block {}",
                    if want_curtain { "enabled" } else { "disabled" }
                ));
            } else {
                match self.controller.set_curtain_and_block(want_curtain) {
                    Ok(note) => {
                        active_curtain = want_curtain;
                        local_input_blocked = want_curtain;
                        if let Some(n) = note {
                            notes.push(n);
                        }
                    }
                    Err(e) => notes.push(format!("curtain toggle error: {e}")),
                }
            }
        }

        let mut guard = self.state.lock().unwrap();
        guard.active_curtain = active_curtain;
        guard.local_input_blocked = local_input_blocked;
        guard.last_note = if notes.is_empty() {
            None
        } else {
            Some(notes.join("; "))
        };
        guard.clone()
    }

    pub fn apply_session_end(&self) -> PrivacyRuntime {
        let (cfg, was_curtain) = {
            let guard = self.state.lock().unwrap();
            (guard.config, guard.active_curtain)
        };
        let mut notes = Vec::new();

        if was_curtain {
            if self.dry_run {
                notes.push("dry-run: black-screen & local-input-block disabled".to_string());
            } else {
                match self.controller.set_curtain_and_block(false) {
                    Ok(Some(n)) => notes.push(n),
                    Ok(None) => {}
                    Err(e) => notes.push(format!("curtain teardown error: {e}")),
                }
            }
        }

        if cfg.auto_lock_on_disconnect {
            if self.dry_run {
                notes.push("dry-run: auto-lock triggered".to_string());
            } else {
                match self.controller.lock_workstation() {
                    Ok(Some(n)) => notes.push(n),
                    Ok(None) => {}
                    Err(e) => notes.push(format!("auto-lock error: {e}")),
                }
            }
        }

        let mut guard = self.state.lock().unwrap();
        guard.active_curtain = false;
        guard.local_input_blocked = false;
        guard.last_note = if notes.is_empty() {
            None
        } else {
            Some(notes.join("; "))
        };
        guard.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockPrivacy {
        curtain_calls: AtomicUsize,
        lock_calls: AtomicUsize,
        unlock_calls: AtomicUsize,
    }

    impl PrivacyController for MockPrivacy {
        fn set_curtain_and_block(&self, _enable: bool) -> Result<Option<String>> {
            self.curtain_calls.fetch_add(1, Ordering::SeqCst);
            Ok(None)
        }
        fn lock_workstation(&self) -> Result<Option<String>> {
            self.lock_calls.fetch_add(1, Ordering::SeqCst);
            Ok(None)
        }
        fn wake_and_unlock(&self) -> Result<Option<String>> {
            self.unlock_calls.fetch_add(1, Ordering::SeqCst);
            Ok(None)
        }
        fn unlock_status(&self) -> UnlockCapabilityStatus {
            UnlockCapabilityStatus {
                configured: false,
                supported: true,
                detail: "mock".into(),
            }
        }
    }

    #[test]
    fn dry_run_never_calls_real_os_hooks() {
        let mock = Arc::new(MockPrivacy {
            curtain_calls: AtomicUsize::new(0),
            lock_calls: AtomicUsize::new(0),
            unlock_calls: AtomicUsize::new(0),
        });
        let mgr = PrivacyManager::new(
            mock.clone(),
            PrivacyConfig {
                black_screen_block_input: true,
                auto_lock_on_disconnect: true,
                auto_unlock_on_connect: true,
            },
            true,
        );
        let s1 = mgr.apply_session_start();
        assert!(s1.active_curtain);
        assert!(s1.local_input_blocked);
        let s2 = mgr.apply_session_end();
        assert!(!s2.active_curtain);
        assert_eq!(mock.curtain_calls.load(Ordering::SeqCst), 0);
        assert_eq!(mock.lock_calls.load(Ordering::SeqCst), 0);
        assert_eq!(mock.unlock_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn live_mode_invokes_controller_lifecycle() {
        let mock = Arc::new(MockPrivacy {
            curtain_calls: AtomicUsize::new(0),
            lock_calls: AtomicUsize::new(0),
            unlock_calls: AtomicUsize::new(0),
        });
        let mgr = PrivacyManager::new(
            mock.clone(),
            PrivacyConfig {
                black_screen_block_input: true,
                auto_lock_on_disconnect: true,
                auto_unlock_on_connect: true,
            },
            false,
        );
        let s1 = mgr.apply_session_start();
        assert!(s1.active_curtain);
        assert_eq!(mock.unlock_calls.load(Ordering::SeqCst), 1);
        assert_eq!(mock.curtain_calls.load(Ordering::SeqCst), 1);

        let s2 = mgr.apply_session_end();
        assert!(!s2.active_curtain);
        assert_eq!(mock.curtain_calls.load(Ordering::SeqCst), 2);
        assert_eq!(mock.lock_calls.load(Ordering::SeqCst), 1);
    }
}
