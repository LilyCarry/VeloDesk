use crate::privacy::PrivacyController;
use anyhow::Result;
use std::process::Command;
use std::sync::Mutex;
use tracing::warn;
use velodesk_proto::UnlockCapabilityStatus;

pub struct LinuxPrivacyController {
    disabled_devices: Mutex<Vec<String>>,
}

impl LinuxPrivacyController {
    pub fn new() -> Self {
        Self {
            disabled_devices: Mutex::new(Vec::new()),
        }
    }

    fn toggle_xinput_devices(&self, disable: bool) -> Result<()> {
        if disable {
            let out = Command::new("xinput").arg("list").output()?;
            let text = String::from_utf8_lossy(&out.stdout);
            let mut ids = Vec::new();
            for line in text.lines() {
                if line.contains("Virtual core") || line.contains("VeloDesk Virtual Input") {
                    continue;
                }
                if let Some(pos) = line.find("id=") {
                    let rest = &line[pos + 3..];
                    if let Some(id_str) = rest.split_whitespace().next() {
                        if Command::new("xinput")
                            .args(["disable", id_str])
                            .status()
                            .map(|s| s.success())
                            .unwrap_or(false)
                        {
                            ids.push(id_str.to_string());
                        }
                    }
                }
            }
            *self.disabled_devices.lock().unwrap() = ids;
        } else {
            let ids = std::mem::take(&mut *self.disabled_devices.lock().unwrap());
            for id in ids {
                let _ = Command::new("xinput").args(["enable", &id]).status();
            }
        }
        Ok(())
    }
}

impl Drop for LinuxPrivacyController {
    fn drop(&mut self) {
        let _ = self.toggle_xinput_devices(false);
        let _ = Command::new("xset").args(["dpms", "force", "on"]).status();
    }
}

impl PrivacyController for LinuxPrivacyController {
    fn set_curtain_and_block(&self, enable: bool) -> Result<Option<String>> {
        if enable {
            let _ = Command::new("xset").args(["dpms", "force", "off"]).status();
            if let Err(e) = self.toggle_xinput_devices(true) {
                warn!("xinput disable failed: {e}");
            }
            Ok(Some("已尝试关闭物理显示输出并屏蔽本地 xinput 设备".into()))
        } else {
            let _ = Command::new("xset").args(["dpms", "force", "on"]).status();
            let _ = self.toggle_xinput_devices(false);
            Ok(Some("已恢复物理显示与本地 xinput 设备".into()))
        }
    }

    fn lock_workstation(&self) -> Result<Option<String>> {
        if Command::new("loginctl")
            .arg("lock-session")
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Ok(Some("已通过 loginctl 锁定桌面会话".into()));
        }
        let _ = Command::new("xdg-screensaver").arg("lock").status();
        Ok(Some("已尝试锁定桌面".into()))
    }

    fn wake_and_unlock(&self) -> Result<Option<String>> {
        let _ = Command::new("xset").args(["dpms", "force", "on"]).status();
        let _ = Command::new("loginctl").arg("unlock-session").status();
        Ok(Some("已唤醒显示并尝试 loginctl 解锁会话".into()))
    }

    fn unlock_status(&self) -> UnlockCapabilityStatus {
        crate::config::unlock_capability_status()
    }
}
