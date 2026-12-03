use crate::input::VELODESK_INPUT_MAGIC;
use crate::privacy::PrivacyController;
use anyhow::Result;
use std::mem::{size_of, zeroed};
use std::ptr::{copy_nonoverlapping, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::thread::JoinHandle;
use tracing::{info, warn};
use velodesk_proto::UnlockCapabilityStatus;

use windows_sys::Win32::Foundation::{
    GetLastError, HLOCAL, HWND, LPARAM, LRESULT, LocalFree, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
use windows_sys::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::{
    SetThreadExecutionState, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
};
use windows_sys::Win32::System::Shutdown::LockWorkStation;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::HiDpi::{
    SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetMessageW, GetSystemMetrics, PostQuitMessage, PostThreadMessageW, RegisterClassExW,
    SetLayeredWindowAttributes, SetWindowDisplayAffinity, SetWindowsHookExW, ShowWindow,
    TranslateMessage, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, LWA_ALPHA, MSG, MSLLHOOKSTRUCT,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_SHOWNA,
    WDA_EXCLUDEFROMCAPTURE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_DESTROY, WM_QUIT, WNDCLASSEXW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);
static CURTAIN_THREAD_ID: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn curtain_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn ll_keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && HOOK_ACTIVE.load(Ordering::Relaxed) {
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        // Allow remote-injected events from VeloDesk
        if kb.dwExtraInfo == VELODESK_INPUT_MAGIC {
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }
        // Emergency local escape: Ctrl + Alt + Shift + Home immediately releases curtain/block
        if kb.vkCode == 0x24 {
            let ctrl = (GetAsyncKeyState(0x11) as u16 & 0x8000) != 0;
            let alt = (GetAsyncKeyState(0x12) as u16 & 0x8000) != 0;
            let shift = (GetAsyncKeyState(0x10) as u16 & 0x8000) != 0;
            if ctrl && alt && shift {
                HOOK_ACTIVE.store(false, Ordering::SeqCst);
                let tid = CURTAIN_THREAD_ID.load(Ordering::SeqCst);
                if tid != 0 {
                    PostThreadMessageW(tid, WM_QUIT, 0, 0);
                }
                return CallNextHookEx(null_mut(), code, wparam, lparam);
            }
        }
        return 1; // Block local physical keyboard
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn ll_mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && HOOK_ACTIVE.load(Ordering::Relaxed) {
        let ms = &*(lparam as *const MSLLHOOKSTRUCT);
        if ms.dwExtraInfo == VELODESK_INPUT_MAGIC {
            return CallNextHookEx(null_mut(), code, wparam, lparam);
        }
        return 1; // Block local physical mouse
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

struct CurtainGuard {
    thread_id: u32,
    join: Option<JoinHandle<()>>,
}

impl CurtainGuard {
    fn start() -> Result<Self> {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Result<u32>>(1);
        let join = std::thread::Builder::new()
            .name("velodesk-privacy-curtain".into())
            .spawn(move || unsafe {
                let tid = GetCurrentThreadId();
                CURTAIN_THREAD_ID.store(tid, Ordering::SeqCst);
                HOOK_ACTIVE.store(true, Ordering::SeqCst);

                SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

                let hinstance = GetModuleHandleW(null_mut());
                let class_name: Vec<u16> = "VeloDeskPrivacyCurtain\0".encode_utf16().collect();
                let wc = WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    style: 0,
                    lpfnWndProc: Some(curtain_wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinstance,
                    hIcon: null_mut(),
                    hCursor: null_mut(),
                    hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
                    lpszMenuName: null_mut(),
                    lpszClassName: class_name.as_ptr(),
                    hIconSm: null_mut(),
                };
                RegisterClassExW(&wc);

                let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
                let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
                let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1920);
                let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1080);

                let hwnd = CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                    class_name.as_ptr(),
                    class_name.as_ptr(),
                    WS_POPUP | WS_VISIBLE,
                    vx,
                    vy,
                    vw,
                    vh,
                    null_mut(),
                    null_mut(),
                    hinstance,
                    null_mut(),
                );

                if hwnd.is_null() {
                    let err = GetLastError();
                    HOOK_ACTIVE.store(false, Ordering::SeqCst);
                    let _ = tx.send(Err(anyhow::anyhow!("CreateWindowExW failed: {err}")));
                    return;
                }

                // Mark layered with full opacity (alpha=255): physical displays show solid black,
                // while GDI BitBlt(..., SRCCOPY) without CAPTUREBLT skips layered windows completely.
                if SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA) == 0 {
                    warn!("SetLayeredWindowAttributes(LWA_ALPHA, 255) returned 0");
                }
                // Also exclude from DXGI/DWM screen capture so the remote user sees the real desktop.
                if SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) == 0 {
                    warn!("SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE) returned 0");
                }
                ShowWindow(hwnd, SW_SHOWNA);

                let kb_hook: HHOOK =
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hinstance, 0);
                let ms_hook: HHOOK =
                    SetWindowsHookExW(WH_MOUSE_LL, Some(ll_mouse_proc), hinstance, 0);

                let _ = tx.send(Ok(tid));

                let mut msg: MSG = zeroed();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                HOOK_ACTIVE.store(false, Ordering::SeqCst);
                CURTAIN_THREAD_ID.store(0, Ordering::SeqCst);
                if !kb_hook.is_null() {
                    UnhookWindowsHookEx(kb_hook);
                }
                if !ms_hook.is_null() {
                    UnhookWindowsHookEx(ms_hook);
                }
                DestroyWindow(hwnd);
            })?;

        let thread_id = rx.recv()??;
        info!("Windows privacy curtain + input block started (emergency escape: Ctrl+Alt+Shift+Home)");
        Ok(Self {
            thread_id,
            join: Some(join),
        })
    }
}

impl Drop for CurtainGuard {
    fn drop(&mut self) {
        HOOK_ACTIVE.store(false, Ordering::SeqCst);
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        info!("Windows privacy curtain + input block stopped");
    }
}

pub struct WindowsPrivacyController {
    guard: Mutex<Option<CurtainGuard>>,
}

impl WindowsPrivacyController {
    pub fn new() -> Self {
        Self {
            guard: Mutex::new(None),
        }
    }
}

impl PrivacyController for WindowsPrivacyController {
    fn set_curtain_and_block(&self, enable: bool) -> Result<Option<String>> {
        let mut slot = self.guard.lock().unwrap();
        if enable {
            if slot.is_none() {
                *slot = Some(CurtainGuard::start()?);
            }
            Ok(Some(
                "已开启物理黑屏与本地键鼠屏蔽（紧急退出：Ctrl+Alt+Shift+Home）".into(),
            ))
        } else {
            *slot = None;
            Ok(Some("已恢复物理屏幕与本地键鼠".into()))
        }
    }

    fn lock_workstation(&self) -> Result<Option<String>> {
        unsafe {
            if LockWorkStation() == 0 {
                anyhow::bail!("LockWorkStation failed");
            }
        }
        Ok(Some("已自动锁定 Windows 桌面".into()))
    }

    fn wake_and_unlock(&self) -> Result<Option<String>> {
        unsafe {
            SetThreadExecutionState(ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED);
        }
        let has_cred = crate::config::load_unlock_credential()
            .ok()
            .flatten()
            .is_some();
        if has_cred {
            Ok(Some(
                "已唤醒显示器；注：非系统服务模式下 Windows UAC/Winlogon 凭据注入受安全桌面限制，已就绪唤醒".into(),
            ))
        } else {
            Ok(Some("已唤醒显示器并阻止息屏".into()))
        }
    }

    fn unlock_status(&self) -> UnlockCapabilityStatus {
        crate::config::unlock_capability_status()
    }
}

pub fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>> {
    unsafe {
        let mut in_blob = CRYPT_INTEGER_BLOB {
            cbData: plain.len() as u32,
            pbData: plain.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: null_mut(),
        };
        if CryptProtectData(
            &mut in_blob,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
            &mut out_blob,
        ) == 0
        {
            anyhow::bail!("CryptProtectData failed");
        }
        let mut out = vec![0u8; out_blob.cbData as usize];
        copy_nonoverlapping(out_blob.pbData, out.as_mut_ptr(), out.len());
        LocalFree(out_blob.pbData as HLOCAL);
        Ok(out)
    }
}

pub fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>> {
    unsafe {
        let mut in_blob = CRYPT_INTEGER_BLOB {
            cbData: cipher.len() as u32,
            pbData: cipher.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: null_mut(),
        };
        if CryptUnprotectData(
            &mut in_blob,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
            &mut out_blob,
        ) == 0
        {
            anyhow::bail!("CryptUnprotectData failed");
        }
        let mut out = vec![0u8; out_blob.cbData as usize];
        copy_nonoverlapping(out_blob.pbData, out.as_mut_ptr(), out.len());
        LocalFree(out_blob.pbData as HLOCAL);
        Ok(out)
    }
}
