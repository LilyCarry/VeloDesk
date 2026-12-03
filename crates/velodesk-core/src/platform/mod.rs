use crate::capture::ScreenCapturer;
use crate::input::InputInjector;
use crate::privacy::PrivacyController;
use anyhow::Result;
use std::sync::Arc;
use velodesk_proto::{SystemActionKind, UnlockCapabilityStatus};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod windows_privacy;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod linux_privacy;

pub fn create_capturer() -> Result<Arc<dyn ScreenCapturer>> {
    #[cfg(windows)]
    {
        return Ok(Arc::new(windows::WindowsCapturer::new()));
    }
    #[cfg(target_os = "linux")]
    {
        return Ok(Arc::new(linux::LinuxCapturer::new()?));
    }
    #[allow(unreachable_code)]
    Err(anyhow::anyhow!("unsupported OS for screen capture"))
}

pub fn create_input_injector(capturer: Arc<dyn ScreenCapturer>) -> Result<Arc<dyn InputInjector>> {
    #[cfg(windows)]
    {
        return Ok(Arc::new(windows::WindowsInputInjector::new(capturer)));
    }
    #[cfg(target_os = "linux")]
    {
        return Ok(Arc::new(linux::LinuxInputInjector::new(capturer)?));
    }
    #[allow(unreachable_code)]
    Err(anyhow::anyhow!("unsupported OS for input injection"))
}

pub fn create_privacy_controller() -> Arc<dyn PrivacyController> {
    #[cfg(windows)]
    {
        return Arc::new(windows_privacy::WindowsPrivacyController::new());
    }
    #[cfg(target_os = "linux")]
    {
        return Arc::new(linux_privacy::LinuxPrivacyController::new());
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        panic!("unsupported OS")
    }
}

pub fn get_clipboard_text() -> Result<String> {
    #[cfg(windows)]
    {
        return windows::get_clipboard_text();
    }
    #[cfg(target_os = "linux")]
    {
        return linux::get_clipboard_text();
    }
    #[allow(unreachable_code)]
    Ok(String::new())
}

pub fn set_clipboard_text(text: &str) -> Result<()> {
    #[cfg(windows)]
    {
        return windows::set_clipboard_text(text);
    }
    #[cfg(target_os = "linux")]
    {
        return linux::set_clipboard_text(text);
    }
    #[allow(unreachable_code)]
    Ok(())
}

pub fn protect_secret(plain: &[u8]) -> Result<Vec<u8>> {
    #[cfg(windows)]
    {
        return windows_privacy::dpapi_protect(plain);
    }
    #[cfg(not(windows))]
    {
        Ok(plain.to_vec())
    }
}

pub fn unprotect_secret(cipher: &[u8]) -> Result<Vec<u8>> {
    #[cfg(windows)]
    {
        return windows_privacy::dpapi_unprotect(cipher);
    }
    #[cfg(not(windows))]
    {
        Ok(cipher.to_vec())
    }
}

pub fn platform_unlock_status(configured: bool) -> UnlockCapabilityStatus {
    #[cfg(windows)]
    {
        return UnlockCapabilityStatus {
            configured,
            supported: true,
            detail: if configured {
                "DPAPI 凭据已配置；连接时将唤醒屏幕并准备解锁".into()
            } else {
                "支持唤醒显示器；如需自动解锁锁屏界面，请配置本机解锁凭据（使用 Windows DPAPI 本机加密存储）".into()
            },
        };
    }
    #[cfg(target_os = "linux")]
    {
        return UnlockCapabilityStatus {
            configured,
            supported: true,
            detail: "Linux 通过 loginctl unlock-session 与 X11 DPMS 唤醒执行解锁".into(),
        };
    }
    #[allow(unreachable_code)]
    UnlockCapabilityStatus::default()
}

pub fn execute_system_action(action: SystemActionKind, dry_run: bool) -> Result<String> {
    if dry_run {
        let desc = match action {
            SystemActionKind::LockDesktop => "dry-run: lock_desktop",
            SystemActionKind::TaskManager => "dry-run: task_manager",
            SystemActionKind::Reboot => "dry-run: reboot",
            SystemActionKind::Shutdown => "dry-run: shutdown",
            SystemActionKind::SendCad => "dry-run: send_cad",
        };
        return Ok(desc.to_string());
    }

    #[cfg(windows)]
    {
        return windows::execute_system_action(action);
    }
    #[cfg(target_os = "linux")]
    {
        return linux::execute_system_action(action);
    }
    #[allow(unreachable_code)]
    Err(anyhow::anyhow!("unsupported OS for system action"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn execute_system_action_dry_run_is_safe_and_descriptive() {
        for (action, expected) in [
            (SystemActionKind::LockDesktop, "dry-run: lock_desktop"),
            (SystemActionKind::TaskManager, "dry-run: task_manager"),
            (SystemActionKind::Reboot, "dry-run: reboot"),
            (SystemActionKind::Shutdown, "dry-run: shutdown"),
            (SystemActionKind::SendCad, "dry-run: send_cad"),
        ] {
            let msg = execute_system_action(action, true).expect("dry-run should succeed");
            assert_eq!(msg, expected);
        }
    }
}
