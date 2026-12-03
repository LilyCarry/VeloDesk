use crate::capture::{RawFrame, ScreenCapturer};
use crate::input::{InputInjector, VELODESK_INPUT_MAGIC};
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::ptr::{copy_nonoverlapping, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use velodesk_proto::keys::lookup_key;
use velodesk_proto::messages::MouseButtonKind;
use velodesk_proto::{MonitorInfo, SystemActionKind};

use windows_sys::Win32::Foundation::{FreeLibrary, GetLastError, BOOL, HANDLE, HGLOBAL, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors,
    EnumDisplaySettingsW, GetDC, GetMonitorInfoW, ReleaseDC, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DEVMODEW, DIB_RGB_COLORS, ENUM_CURRENT_SETTINGS, HBITMAP, HDC,
    HGDIOBJ, HMONITOR, MONITORINFOEXW, SRCCOPY,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Shutdown::LockWorkStation;
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, OpenInputDesktop, SetThreadDesktop, HDESK,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE, MOUSEEVENTF_ABSOLUTE,
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForMonitor, SetProcessDpiAwarenessContext, SetThreadDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

const CF_UNICODETEXT_ID: u32 = 13;
const MONITORINFOF_PRIMARY: u32 = 1;
const XBUTTON1_DATA: u32 = 0x0001;
const XBUTTON2_DATA: u32 = 0x0002;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Attaches the calling thread to whichever desktop is currently receiving user input
/// (e.g. `Default`, `Winlogon` lock screen, or UAC secure desktop). Succeeds under
/// `LocalSystem` service privileges and returns `false` cleanly if unprivileged.
pub fn attach_thread_to_active_input_desktop() -> bool {
    const DESKTOP_READOBJECTS: u32 = 0x0001;
    const DESKTOP_CREATEWINDOW: u32 = 0x0002;
    const DESKTOP_CREATEMENU: u32 = 0x0004;
    const DESKTOP_HOOKCONTROL: u32 = 0x0008;
    const DESKTOP_JOURNALRECORD: u32 = 0x0010;
    const DESKTOP_JOURNALPLAYBACK: u32 = 0x0020;
    const DESKTOP_ENUMERATE: u32 = 0x0040;
    const DESKTOP_WRITEOBJECTS: u32 = 0x0080;
    const DESKTOP_SWITCHDESKTOP: u32 = 0x0100;
    const GENERIC_ALL: u32 = 0x1000_0000;
    const MAXIMUM_ALLOWED: u32 = 0x0200_0000;

    let desired = DESKTOP_READOBJECTS
        | DESKTOP_CREATEWINDOW
        | DESKTOP_CREATEMENU
        | DESKTOP_HOOKCONTROL
        | DESKTOP_JOURNALRECORD
        | DESKTOP_JOURNALPLAYBACK
        | DESKTOP_ENUMERATE
        | DESKTOP_WRITEOBJECTS
        | DESKTOP_SWITCHDESKTOP
        | GENERIC_ALL;

    unsafe {
        let mut hdesk: HDESK = OpenInputDesktop(0, 0, desired);
        if hdesk.is_null() {
            hdesk = OpenInputDesktop(0, 0, MAXIMUM_ALLOWED);
        }
        if hdesk.is_null() {
            return false;
        }
        let ok = SetThreadDesktop(hdesk) != 0;
        CloseDesktop(hdesk);
        ok
    }
}

struct GdiCaptureBuffer {
    mem_dc: HDC,
    dib: HBITMAP,
    old_obj: HGDIOBJ,
    bits_ptr: *mut u8,
    width: u32,
    height: u32,
}

// Safety: Win32 memory DCs and DIB sections are process-wide handles; exclusive access
// is enforced by the Mutex in WindowsCapturer.
unsafe impl Send for GdiCaptureBuffer {}

impl GdiCaptureBuffer {
    fn new(screen_dc: HDC, width: u32, height: u32) -> Result<Self> {
        unsafe {
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.is_null() {
                anyhow::bail!("CreateCompatibleDC failed");
            }

            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            };

            let mut bits_ptr: *mut c_void = null_mut();
            let dib = CreateDIBSection(
                mem_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits_ptr,
                null_mut(),
                0,
            );

            if dib.is_null() || bits_ptr.is_null() {
                if !dib.is_null() {
                    DeleteObject(dib);
                }
                DeleteDC(mem_dc);
                anyhow::bail!("CreateDIBSection failed");
            }

            let old_obj = SelectObject(mem_dc, dib);
            Ok(Self {
                mem_dc,
                dib,
                old_obj,
                bits_ptr: bits_ptr as *mut u8,
                width,
                height,
            })
        }
    }
}

impl Drop for GdiCaptureBuffer {
    fn drop(&mut self) {
        unsafe {
            if !self.mem_dc.is_null() {
                if !self.old_obj.is_null() {
                    SelectObject(self.mem_dc, self.old_obj);
                }
                if !self.dib.is_null() {
                    DeleteObject(self.dib);
                }
                DeleteDC(self.mem_dc);
            } else if !self.dib.is_null() {
                DeleteObject(self.dib);
            }
        }
    }
}

struct ScreenDcGuard(HDC);

impl Drop for ScreenDcGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                ReleaseDC(null_mut(), self.0);
            }
        }
    }
}

struct ThreadDpiGuard(DPI_AWARENESS_CONTEXT);

impl ThreadDpiGuard {
    fn enter_per_monitor_v2() -> Self {
        let prev =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        Self(prev)
    }
}

impl Drop for ThreadDpiGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                SetThreadDpiAwarenessContext(self.0);
            }
        }
    }
}

pub struct WindowsCapturer {
    locked_notice_logged: AtomicBool,
    buffers: Mutex<HashMap<u16, GdiCaptureBuffer>>,
}

impl WindowsCapturer {
    pub fn new() -> Self {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        Self {
            locked_notice_logged: AtomicBool::new(false),
            buffers: Mutex::new(HashMap::new()),
        }
    }

    fn clear_buffers(&self) {
        let mut cache = self.buffers.lock().unwrap_or_else(|e| e.into_inner());
        cache.clear();
    }

    fn try_capture_monitor_gdi(
        &self,
        mon: &MonitorInfo,
        out: &mut RawFrame,
    ) -> Result<std::result::Result<(), u32>> {
        let w = mon.width as i32;
        let h = mon.height as i32;
        let byte_len = (w as usize) * (h as usize) * 4;
        unsafe {
            let screen_dc = GetDC(null_mut());
            if screen_dc.is_null() {
                return Ok(Err(GetLastError()));
            }
            let _dc_guard = ScreenDcGuard(screen_dc);

            let mut cache = self.buffers.lock().unwrap_or_else(|e| e.into_inner());
            let needs_recreate = match cache.get(&mon.id) {
                Some(buf) => buf.width != mon.width || buf.height != mon.height,
                None => true,
            };
            if needs_recreate {
                // Drop any previous buffer for this monitor before allocating the new DIB section.
                cache.remove(&mon.id);
                let buf = GdiCaptureBuffer::new(screen_dc, mon.width, mon.height)?;
                cache.insert(mon.id, buf);
            }
            let buf = cache.get(&mon.id).expect("cached GDI buffer present");

            // Intentionally use SRCCOPY without CAPTUREBLT so WS_EX_LAYERED windows
            // (such as the privacy curtain) are never captured into the remote stream.
            let ok = BitBlt(buf.mem_dc, 0, 0, w, h, screen_dc, mon.x, mon.y, SRCCOPY);
            if ok == 0 {
                return Ok(Err(GetLastError()));
            }
            self.locked_notice_logged.store(false, Ordering::Relaxed);
            copy_nonoverlapping(buf.bits_ptr as *const u8, out.bgra.as_mut_ptr(), byte_len);
            Ok(Ok(()))
        }
    }

    fn handle_bitblt_failure(
        &self,
        monitor_id: u16,
        last_err: u32,
        out: &mut RawFrame,
    ) -> Result<()> {
        // Clear all cached DCs/DIBs immediately so stale pre-lock handles are never reused.
        self.clear_buffers();
        if last_err == 6 || last_err == 5 {
            if !self.locked_notice_logged.swap(true, Ordering::Relaxed) {
                tracing::warn!(
                    "desktop locked or secure desktop active (BitBlt err={}); streaming placeholder frame until unlocked",
                    last_err
                );
            }
            Self::fill_locked_placeholder(&mut out.bgra, out.width, out.height);
            return Ok(());
        }
        anyhow::bail!("BitBlt failed for monitor {} (err={})", monitor_id, last_err);
    }

    fn fill_rect_bgra(
        bgra: &mut [u8],
        stride_px: u32,
        max_h: u32,
        x0: u32,
        y0: u32,
        x1: u32,
        y1: u32,
        r: u8,
        g: u8,
        b: u8,
    ) {
        let cx0 = x0.min(stride_px);
        let cx1 = x1.min(stride_px);
        let cy0 = y0.min(max_h);
        let cy1 = y1.min(max_h);
        if cx0 >= cx1 || cy0 >= cy1 {
            return;
        }
        let stride_bytes = (stride_px as usize) * 4;
        for y in cy0..cy1 {
            let row = &mut bgra[(y as usize) * stride_bytes..((y as usize) + 1) * stride_bytes];
            for x in cx0..cx1 {
                let i = (x as usize) * 4;
                row[i] = b;
                row[i + 1] = g;
                row[i + 2] = r;
                row[i + 3] = 255;
            }
        }
    }

    fn fill_locked_placeholder(bgra: &mut [u8], width: u32, height: u32) {
        if width == 0 || height == 0 || bgra.len() < (width as usize) * (height as usize) * 4 {
            return;
        }
        // Dark-blue vertical gradient (#14223B -> #0B1324) so locked screen is clearly
        // distinguishable from a dead black stream.
        let stride_bytes = (width as usize) * 4;
        let h_denom = height.saturating_sub(1).max(1);
        for y in 0..height {
            let t = y as u32;
            let r = (20 - (9 * t) / h_denom) as u8;
            let g = (34 - (15 * t) / h_denom) as u8;
            let b = (59 - (23 * t) / h_denom) as u8;
            let row = &mut bgra[(y as usize) * stride_bytes..((y as usize) + 1) * stride_bytes];
            for px in row.chunks_exact_mut(4) {
                px[0] = b;
                px[1] = g;
                px[2] = r;
                px[3] = 255;
            }
        }

        // Centered bright framed card (#1E3354 fill with #38BDF8 sky-cyan border)
        let card_w = (width * 34 / 100).clamp(160, 760).min(width);
        let card_h = (height * 36 / 100).clamp(120, 480).min(height);
        let card_x = (width - card_w) / 2;
        let card_y = (height - card_h) / 2;
        let border = (card_h / 45).clamp(2, 5);

        Self::fill_rect_bgra(
            bgra,
            width,
            height,
            card_x,
            card_y,
            card_x + card_w,
            card_y + card_h,
            56,
            189,
            248,
        );
        Self::fill_rect_bgra(
            bgra,
            width,
            height,
            card_x + border,
            card_y + border,
            card_x + card_w.saturating_sub(border),
            card_y + card_h.saturating_sub(border),
            30,
            51,
            84,
        );

        // Centered padlock emblem inside the card
        let cx = width / 2;
        let cy = height / 2;
        let icon_s = (card_h / 3).clamp(36, 140);
        let body_w = icon_s;
        let body_h = (icon_s * 72) / 100;
        let body_x = cx.saturating_sub(body_w / 2);
        let body_y = cy.saturating_sub(body_h / 6);

        // Shackle arch (#38BDF8 sky-cyan)
        let shackle_w = (body_w * 64) / 100;
        let shackle_h = (icon_s * 48) / 100;
        let shackle_t = (icon_s / 8).max(4);
        let shackle_x = cx.saturating_sub(shackle_w / 2);
        let shackle_y = body_y.saturating_sub(shackle_h);
        Self::fill_rect_bgra(
            bgra,
            width,
            height,
            shackle_x,
            shackle_y,
            shackle_x + shackle_w,
            body_y,
            56,
            189,
            248,
        );
        Self::fill_rect_bgra(
            bgra,
            width,
            height,
            shackle_x + shackle_t,
            shackle_y + shackle_t,
            shackle_x + shackle_w.saturating_sub(shackle_t),
            body_y,
            30,
            51,
            84,
        );

        // Padlock body (#F1F5F9 crisp white)
        Self::fill_rect_bgra(
            bgra,
            width,
            height,
            body_x,
            body_y,
            body_x + body_w,
            body_y + body_h,
            241,
            245,
            249,
        );

        // Keyhole (#14223B dark navy)
        let kh_w = (body_w / 6).max(4);
        let kh_h = (body_h * 42 / 100).max(8);
        let kh_x = cx.saturating_sub(kh_w / 2);
        let kh_y = body_y + (body_h.saturating_sub(kh_h)) / 2;
        Self::fill_rect_bgra(
            bgra,
            width,
            height,
            kh_x,
            kh_y,
            kh_x + kh_w,
            kh_y + kh_h,
            20,
            34,
            59,
        );

        // Accent indicator bars beneath padlock
        let bar_w = (card_w * 54) / 100;
        let bar_h = (card_h / 18).clamp(4, 12);
        let bar_x = cx.saturating_sub(bar_w / 2);
        let bar_y = (body_y + body_h + (card_h / 10)).min(card_y + card_h.saturating_sub(border + bar_h + 2));
        Self::fill_rect_bgra(
            bgra,
            width,
            height,
            bar_x,
            bar_y,
            bar_x + bar_w,
            bar_y + bar_h,
            56,
            189,
            248,
        );
    }
}

unsafe extern "system" fn enum_monitor_cb(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _lprect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam as *mut Vec<MonitorInfo>);
    let mut info: MONITORINFOEXW = zeroed();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(hmonitor, &mut info as *mut MONITORINFOEXW as *mut _) != 0 {
        let rc = info.monitorInfo.rcMonitor;
        let len = info
            .szDevice
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.szDevice.len());
        let dev_name = String::from_utf16_lossy(&info.szDevice[..len]);

        let mut devmode: DEVMODEW = zeroed();
        devmode.dmSize = size_of::<DEVMODEW>() as u16;
        let mut width = (rc.right - rc.left).max(1) as u32;
        let mut height = (rc.bottom - rc.top).max(1) as u32;
        let mut refresh_hz = 60u32;

        if EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut devmode) != 0 {
            if devmode.dmPelsWidth > 0 && devmode.dmPelsHeight > 0 {
                width = devmode.dmPelsWidth;
                height = devmode.dmPelsHeight;
            }
            if devmode.dmDisplayFrequency > 1 {
                refresh_hz = devmode.dmDisplayFrequency;
            }
        }

        let mut dpi_x: u32 = 0;
        let mut dpi_y: u32 = 0;
        let scale = if GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) == 0
            && dpi_x > 0
        {
            (dpi_x as f32) / 96.0
        } else {
            let logical_w = (rc.right - rc.left).max(1) as f32;
            (width as f32) / logical_w
        };
        let id = list.len() as u16;
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

        list.push(MonitorInfo {
            id,
            name: if dev_name.is_empty() {
                format!("Display {}", id + 1)
            } else {
                dev_name
            },
            x: rc.left,
            y: rc.top,
            width,
            height,
            refresh_hz,
            scale,
            is_primary,
            hdr_capable: false,
        });
    }
    1
}

fn now_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

impl ScreenCapturer for WindowsCapturer {
    fn enumerate_monitors(&self) -> Result<Vec<MonitorInfo>> {
        let _dpi = ThreadDpiGuard::enter_per_monitor_v2();
        let mut monitors: Vec<MonitorInfo> = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                null_mut(),
                Some(enum_monitor_cb),
                &mut monitors as *mut Vec<MonitorInfo> as LPARAM,
            );
        }
        // Sort so primary monitor is first, then left-to-right, then re-assign stable index IDs.
        monitors.sort_by_key(|m| (!m.is_primary, m.x, m.y));
        for (idx, m) in monitors.iter_mut().enumerate() {
            m.id = idx as u16;
        }
        Ok(monitors)
    }

    fn capture_monitor_into(&self, monitor_id: u16, out: &mut RawFrame) -> Result<()> {
        let _dpi = ThreadDpiGuard::enter_per_monitor_v2();
        let monitors = self.enumerate_monitors()?;
        let mon = monitors
            .iter()
            .find(|m| m.id == monitor_id)
            .or_else(|| monitors.first())
            .context("no monitors found")?;

        let w = mon.width as usize;
        let h = mon.height as usize;
        let byte_len = w * h * 4;
        out.monitor_id = mon.id;
        out.width = mon.width;
        out.height = mon.height;
        out.timestamp_us = now_us();
        out.bgra.resize(byte_len, 0);

        match self.try_capture_monitor_gdi(mon, out)? {
            Ok(()) => Ok(()),
            Err(err) if err == 5 || err == 6 => {
                self.clear_buffers();
                if attach_thread_to_active_input_desktop() {
                    match self.try_capture_monitor_gdi(mon, out)? {
                        Ok(()) => return Ok(()),
                        Err(retry_err) => {
                            return self.handle_bitblt_failure(mon.id, retry_err, out);
                        }
                    }
                }
                self.handle_bitblt_failure(mon.id, err, out)
            }
            Err(err) => self.handle_bitblt_failure(mon.id, err, out),
        }
    }
}

pub struct WindowsInputInjector {
    capturer: Arc<dyn ScreenCapturer>,
}

impl WindowsInputInjector {
    pub fn new(capturer: Arc<dyn ScreenCapturer>) -> Self {
        Self { capturer }
    }

    fn virtual_coords_from_px(px: f64, py: f64) -> (i32, i32) {
        let _dpi = ThreadDpiGuard::enter_per_monitor_v2();
        unsafe {
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN) as f64;
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN) as f64;
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1) as f64;
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1) as f64;
            let abs_x = (((px - vx) * 65535.0) / (vw - 1.0).max(1.0)).round() as i32;
            let abs_y = (((py - vy) * 65535.0) / (vh - 1.0).max(1.0)).round() as i32;
            (abs_x.clamp(0, 65535), abs_y.clamp(0, 65535))
        }
    }

    fn normalized_virtual_coords(&self, monitor_id: u16, norm_x: f64, norm_y: f64) -> (i32, i32) {
        let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
        let mon = monitors
            .iter()
            .find(|m| m.id == monitor_id)
            .or_else(|| monitors.first());

        let (px, py) = if let Some(m) = mon {
            let nx = norm_x.clamp(0.0, 1.0);
            let ny = norm_y.clamp(0.0, 1.0);
            (
                m.x as f64 + nx * ((m.width.saturating_sub(1)) as f64),
                m.y as f64 + ny * ((m.height.saturating_sub(1)) as f64),
            )
        } else {
            (0.0, 0.0)
        };

        Self::virtual_coords_from_px(px, py)
    }

    fn send_mouse_button_flags(button: MouseButtonKind, down: bool) -> Result<()> {
        let (dw_flags, mouse_data) = match (button, down) {
            (MouseButtonKind::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0),
            (MouseButtonKind::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
            (MouseButtonKind::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
            (MouseButtonKind::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
            (MouseButtonKind::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
            (MouseButtonKind::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
            (MouseButtonKind::Back, true) => (MOUSEEVENTF_XDOWN, XBUTTON1_DATA),
            (MouseButtonKind::Back, false) => (MOUSEEVENTF_XUP, XBUTTON1_DATA),
            (MouseButtonKind::Forward, true) => (MOUSEEVENTF_XDOWN, XBUTTON2_DATA),
            (MouseButtonKind::Forward, false) => (MOUSEEVENTF_XUP, XBUTTON2_DATA),
        };
        Self::send_mouse(MOUSEINPUT {
            dx: 0,
            dy: 0,
            mouseData: mouse_data,
            dwFlags: dw_flags,
            time: 0,
            dwExtraInfo: VELODESK_INPUT_MAGIC,
        })
    }

    fn send_inputs_with_desktop_retry(inputs: &[INPUT]) {
        if inputs.is_empty() {
            return;
        }
        attach_thread_to_active_input_desktop();
        unsafe {
            let sent = SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
            if sent == 0 && attach_thread_to_active_input_desktop() {
                SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
            }
        }
    }

    fn send_mouse(mi: MOUSEINPUT) -> Result<()> {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 { mi },
        };
        Self::send_inputs_with_desktop_retry(&[input]);
        Ok(())
    }
}

impl InputInjector for WindowsInputInjector {
    fn mouse_move_abs(&self, monitor_id: u16, norm_x: f64, norm_y: f64) -> Result<()> {
        let (dx, dy) = self.normalized_virtual_coords(monitor_id, norm_x, norm_y);
        Self::send_mouse(MOUSEINPUT {
            dx,
            dy,
            mouseData: 0,
            dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
            time: 0,
            dwExtraInfo: VELODESK_INPUT_MAGIC,
        })
    }

    fn mouse_move_px(&self, px: i32, py: i32) -> Result<()> {
        let (dx, dy) = Self::virtual_coords_from_px(px as f64, py as f64);
        Self::send_mouse(MOUSEINPUT {
            dx,
            dy,
            mouseData: 0,
            dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
            time: 0,
            dwExtraInfo: VELODESK_INPUT_MAGIC,
        })
    }

    fn mouse_move_rel(&self, dx: i32, dy: i32) -> Result<()> {
        Self::send_mouse(MOUSEINPUT {
            dx,
            dy,
            mouseData: 0,
            dwFlags: MOUSEEVENTF_MOVE,
            time: 0,
            dwExtraInfo: VELODESK_INPUT_MAGIC,
        })
    }

    fn mouse_button(
        &self,
        monitor_id: u16,
        button: MouseButtonKind,
        down: bool,
        norm_x: f64,
        norm_y: f64,
    ) -> Result<()> {
        let _ = self.mouse_move_abs(monitor_id, norm_x, norm_y);
        Self::send_mouse_button_flags(button, down)
    }

    fn mouse_button_px(
        &self,
        button: MouseButtonKind,
        down: bool,
        px: i32,
        py: i32,
    ) -> Result<()> {
        let _ = self.mouse_move_px(px, py);
        Self::send_mouse_button_flags(button, down)
    }

    fn mouse_wheel(&self, delta_x: f64, delta_y: f64) -> Result<()> {
        if delta_y.abs() > 0.01 {
            let wheel = (-delta_y).round() as i32;
            Self::send_mouse(MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: wheel as u32,
                dwFlags: MOUSEEVENTF_WHEEL,
                time: 0,
                dwExtraInfo: VELODESK_INPUT_MAGIC,
            })?;
        }
        if delta_x.abs() > 0.01 {
            let hwheel = delta_x.round() as i32;
            Self::send_mouse(MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: hwheel as u32,
                dwFlags: MOUSEEVENTF_HWHEEL,
                time: 0,
                dwExtraInfo: VELODESK_INPUT_MAGIC,
            })?;
        }
        Ok(())
    }

    fn key_event(&self, code: &str, down: bool) -> Result<()> {
        let Some(mapping) = lookup_key(code) else {
            return Ok(());
        };
        let mut flags = KEYEVENTF_SCANCODE;
        if mapping.win_extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if !down {
            flags |= KEYEVENTF_KEYUP;
        }
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: mapping.win_scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: VELODESK_INPUT_MAGIC,
                },
            },
        };
        Self::send_inputs_with_desktop_retry(&[input]);
        Ok(())
    }

    fn type_text(&self, text: &str) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        let mut inputs: Vec<INPUT> = Vec::with_capacity(text.len() * 2);
        for code_unit in text.encode_utf16() {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: code_unit,
                        dwFlags: KEYEVENTF_UNICODE,
                        time: 0,
                        dwExtraInfo: VELODESK_INPUT_MAGIC,
                    },
                },
            });
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: code_unit,
                        dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: VELODESK_INPUT_MAGIC,
                    },
                },
            });
        }
        for chunk in inputs.chunks(256) {
            Self::send_inputs_with_desktop_retry(chunk);
        }
        Ok(())
    }
}

fn send_ctrl_shift_esc() {
    let seq = [
        ("ControlLeft", true),
        ("ShiftLeft", true),
        ("Escape", true),
        ("Escape", false),
        ("ShiftLeft", false),
        ("ControlLeft", false),
    ];
    let mut inputs = Vec::with_capacity(seq.len());
    for (code, down) in seq {
        if let Some(mapping) = lookup_key(code) {
            let mut flags = KEYEVENTF_SCANCODE;
            if mapping.win_extended {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            if !down {
                flags |= KEYEVENTF_KEYUP;
            }
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: 0,
                        wScan: mapping.win_scan,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: VELODESK_INPUT_MAGIC,
                    },
                },
            });
        }
    }
    WindowsInputInjector::send_inputs_with_desktop_retry(&inputs);
}

pub fn execute_system_action(action: SystemActionKind) -> Result<String> {
    match action {
        SystemActionKind::LockDesktop => {
            unsafe {
                if LockWorkStation() == 0 {
                    anyhow::bail!("LockWorkStation failed (err={})", GetLastError());
                }
            }
            Ok("已锁定 Windows 桌面".into())
        }
        SystemActionKind::TaskManager => {
            let mut session_id: u32 = 0;
            let in_service_session = unsafe {
                ProcessIdToSessionId(GetCurrentProcessId(), &mut session_id) != 0 && session_id == 0
            };
            if in_service_session {
                send_ctrl_shift_esc();
                return Ok("已发送 Ctrl+Shift+Esc 打开任务管理器".into());
            }
            match Command::new("taskmgr.exe")
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
            {
                Ok(_) => Ok("已启动任务管理器 (taskmgr.exe)".into()),
                Err(_) => {
                    send_ctrl_shift_esc();
                    Ok("已通过快捷键打开任务管理器".into())
                }
            }
        }
        SystemActionKind::Reboot => {
            let out = Command::new("shutdown")
                .args(["/r", "/t", "0"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .context("failed to execute shutdown /r /t 0")?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr);
                anyhow::bail!("重启命令失败: {}", err.trim());
            }
            Ok("已触发系统重启".into())
        }
        SystemActionKind::Shutdown => {
            let out = Command::new("shutdown")
                .args(["/s", "/t", "0"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .context("failed to execute shutdown /s /t 0")?;
            if !out.status.success() {
                let err = String::from_utf8_lossy(&out.stderr);
                anyhow::bail!("关机命令失败: {}", err.trim());
            }
            Ok("已触发系统关机".into())
        }
        SystemActionKind::SendCad => unsafe {
            type SendSasFn = unsafe extern "system" fn(BOOL);
            let lib_name: Vec<u16> = "sas.dll\0".encode_utf16().collect();
            let hmod = LoadLibraryW(lib_name.as_ptr());
            if hmod.is_null() {
                anyhow::bail!("无法加载 sas.dll (err={})", GetLastError());
            }
            let proc = GetProcAddress(hmod, b"SendSAS\0".as_ptr());
            if let Some(func) = proc {
                let send_sas: SendSasFn = std::mem::transmute(func);
                send_sas(0);
                FreeLibrary(hmod);
                Ok("已发送 Ctrl+Alt+Del 安全注意序列 (SendSAS)".into())
            } else {
                let err = GetLastError();
                FreeLibrary(hmod);
                anyhow::bail!("sas.dll 中未找到 SendSAS (err={err})");
            }
        },
    }
}

pub fn get_clipboard_text() -> Result<String> {
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return Ok(String::new());
        }
        let handle: HANDLE = GetClipboardData(CF_UNICODETEXT_ID);
        let text = if !handle.is_null() {
            let ptr = GlobalLock(handle as HGLOBAL) as *const u16;
            let res = if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                String::from_utf16_lossy(slice)
            } else {
                String::new()
            };
            GlobalUnlock(handle as HGLOBAL);
            res
        } else {
            String::new()
        };
        CloseClipboard();
        Ok(text)
    }
}

pub fn set_clipboard_text(text: &str) -> Result<()> {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    let byte_len = wide.len() * 2;
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            anyhow::bail!("OpenClipboard failed");
        }
        EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if hmem.is_null() {
            CloseClipboard();
            anyhow::bail!("GlobalAlloc failed");
        }
        let dst = GlobalLock(hmem) as *mut u16;
        if dst.is_null() {
            CloseClipboard();
            anyhow::bail!("GlobalLock failed");
        }
        copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
        GlobalUnlock(hmem);
        SetClipboardData(CF_UNICODETEXT_ID, hmem as HANDLE);
        CloseClipboard();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_placeholder_renders_distinct_non_black_card_and_padlock() {
        for (w, h) in [(1920u32, 1080u32), (2560u32, 1600u32), (640u32, 360u32)] {
            let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
            WindowsCapturer::fill_locked_placeholder(&mut bgra, w, h);

            // Top-left pixel should be dark-blue gradient (#14223B -> B=59, G=34, R=20, A=255)
            assert_eq!(&bgra[0..4], &[59, 34, 20, 255]);

            // Center pixel (inside padlock body / keyhole) and bright card pixels must be present
            let has_bright_accent = bgra
                .chunks_exact(4)
                .any(|px| px[2] >= 200 || (px[0] >= 240 && px[1] >= 180));
            assert!(
                has_bright_accent,
                "locked placeholder at {w}x{h} must contain bright card/padlock pixels"
            );
        }
    }

    #[test]
    fn bitblt_failure_clears_cached_gdi_buffers_and_fills_placeholder() {
        let capturer = WindowsCapturer::new();
        unsafe {
            let dc = GetDC(null_mut());
            assert!(!dc.is_null(), "GetDC(NULL) must succeed for GDI buffer allocation test");
            let buf = GdiCaptureBuffer::new(dc, 64, 64).expect("create DIB buffer");
            ReleaseDC(null_mut(), dc);
            capturer.buffers.lock().unwrap().insert(0, buf);
        }
        assert_eq!(capturer.buffers.lock().unwrap().len(), 1);

        let mut frame = RawFrame {
            monitor_id: 0,
            width: 320,
            height: 240,
            bgra: vec![0u8; 320 * 240 * 4],
            timestamp_us: 1,
        };

        // Simulate Win+L / secure desktop BitBlt failure (err=5 and err=6)
        capturer.handle_bitblt_failure(0, 5, &mut frame).unwrap();
        assert!(
            capturer.buffers.lock().unwrap().is_empty(),
            "GdiCaptureBuffer cache must be cleared on BitBlt err=5"
        );
        assert_eq!(&frame.bgra[0..4], &[59, 34, 20, 255]);

        // Re-populate buffer and test err=6
        unsafe {
            let dc = GetDC(null_mut());
            let buf = GdiCaptureBuffer::new(dc, 64, 64).expect("create DIB buffer");
            ReleaseDC(null_mut(), dc);
            capturer.buffers.lock().unwrap().insert(1, buf);
        }
        capturer.handle_bitblt_failure(1, 6, &mut frame).unwrap();
        assert!(
            capturer.buffers.lock().unwrap().is_empty(),
            "GdiCaptureBuffer cache must be cleared on BitBlt err=6"
        );

        // Non-lock error must still clear cache and return Err
        unsafe {
            let dc = GetDC(null_mut());
            let buf = GdiCaptureBuffer::new(dc, 64, 64).expect("create DIB buffer");
            ReleaseDC(null_mut(), dc);
            capturer.buffers.lock().unwrap().insert(2, buf);
        }
        assert!(capturer.handle_bitblt_failure(2, 87, &mut frame).is_err());
        assert!(capturer.buffers.lock().unwrap().is_empty());
    }
}
