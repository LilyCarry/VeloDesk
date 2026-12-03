use crate::capture::{RawFrame, ScreenCapturer};
use anyhow::Result;
use std::sync::Arc;
use velodesk_proto::{MonitorInfo, WindowInfo};

pub trait WindowManager: Send + Sync {
    fn list_windows(&self) -> Result<Vec<WindowInfo>>;
    fn get_window_info(&self, window_id: u64) -> Result<Option<WindowInfo>>;
    fn move_window_to_monitor(
        &self,
        window_id: u64,
        monitor: &MonitorInfo,
        fullscreen: bool,
    ) -> Result<WindowInfo>;
    fn restore_window(&self, window_id: u64) -> Result<bool>;
    fn restore_all_windows(&self) -> Result<usize>;
    fn capture_window_into(&self, window_id: u64, monitor_id: u16, out: &mut RawFrame) -> Result<()>;
    fn focus_window(&self, window_id: u64) -> Result<()>;
}

pub fn create_window_manager(capturer: Arc<dyn ScreenCapturer>) -> Result<Arc<dyn WindowManager>> {
    #[cfg(windows)]
    {
        return Ok(Arc::new(win_impl::WindowsWindowManager::new(capturer)));
    }
    #[cfg(target_os = "linux")]
    {
        return Ok(Arc::new(linux_impl::LinuxWindowManager::new(capturer)?));
    }
    #[allow(unreachable_code)]
    Err(anyhow::anyhow!("unsupported OS for window manager"))
}

fn find_monitor_for_rect(monitors: &[MonitorInfo], x: i32, y: i32, w: u32, h: u32) -> u16 {
    if monitors.is_empty() {
        return 0;
    }
    let cx = x.saturating_add((w / 2) as i32);
    let cy = y.saturating_add((h / 2) as i32);
    if let Some(m) = monitors.iter().find(|m| {
        cx >= m.x
            && cx < m.x.saturating_add(m.width as i32)
            && cy >= m.y
            && cy < m.y.saturating_add(m.height as i32)
    }) {
        return m.id;
    }
    monitors[0].id
}

fn now_us() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

#[cfg(windows)]
mod win_impl {
    use super::{find_monitor_for_rect, now_us, WindowManager};
    use crate::capture::{RawFrame, ScreenCapturer};
    use anyhow::{Context, Result};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::{copy_nonoverlapping, null_mut};
    use std::sync::{Arc, Mutex};
    use tracing::debug;
    use velodesk_proto::{MonitorInfo, WindowInfo};

    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, GetWindowDC,
        ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongW, GetWindowPlacement, GetWindowRect, GetWindowTextLengthW,
        GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
        SetForegroundWindow, SetWindowPlacement, SetWindowPos, ShowWindow, GWL_EXSTYLE,
        SWP_FRAMECHANGED, SWP_NOZORDER, SWP_SHOWWINDOW, SW_MAXIMIZE, SW_RESTORE, WINDOWPLACEMENT,
        WS_EX_TOOLWINDOW,
    };

    const PW_RENDERFULLCONTENT: u32 = 2;

    #[derive(Clone)]
    struct SavedWinState {
        placement: WINDOWPLACEMENT,
        rect: RECT,
    }

    pub struct WindowsWindowManager {
        capturer: Arc<dyn ScreenCapturer>,
        saved_placements: Mutex<HashMap<u64, SavedWinState>>,
    }

    impl WindowsWindowManager {
        pub fn new(capturer: Arc<dyn ScreenCapturer>) -> Self {
            Self {
                capturer,
                saved_placements: Mutex::new(HashMap::new()),
            }
        }

        fn hwnd_from_id(window_id: u64) -> HWND {
            window_id as usize as HWND
        }

        fn read_window_info(hwnd: HWND, monitors: &[MonitorInfo]) -> Option<WindowInfo> {
            unsafe {
                if IsWindow(hwnd) == 0 || IsWindowVisible(hwnd) == 0 {
                    return None;
                }
                let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                if (ex_style & WS_EX_TOOLWINDOW) != 0 {
                    return None;
                }
                let title_len = GetWindowTextLengthW(hwnd);
                if title_len <= 0 {
                    return None;
                }
                let mut title_buf = vec![0u16; (title_len + 1) as usize];
                let copied = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
                if copied <= 0 {
                    return None;
                }
                let title = String::from_utf16_lossy(&title_buf[..copied as usize])
                    .trim()
                    .to_string();
                if title.is_empty()
                    || title == "Program Manager"
                    || title == "Windows Input Experience"
                {
                    return None;
                }

                let is_minimized = IsIconic(hwnd) != 0;
                let mut rect: RECT = zeroed();
                if GetWindowRect(hwnd, &mut rect) == 0 {
                    return None;
                }
                let width = (rect.right - rect.left).max(0) as u32;
                let height = (rect.bottom - rect.top).max(0) as u32;
                if !is_minimized && (width < 60 || height < 40) {
                    return None;
                }

                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                let process_name = query_process_basename(pid);
                let monitor_id = find_monitor_for_rect(monitors, rect.left, rect.top, width, height);

                Some(WindowInfo {
                    id: hwnd as usize as u64,
                    title,
                    process_name,
                    x: rect.left,
                    y: rect.top,
                    width,
                    height,
                    monitor_id,
                    is_minimized,
                })
            }
        }
    }

    fn query_process_basename(pid: u32) -> String {
        if pid == 0 {
            return String::new();
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return String::new();
            }
            let mut buf = vec![0u16; 512];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(handle);
            if ok == 0 || size == 0 {
                return String::new();
            }
            let full = String::from_utf16_lossy(&buf[..size as usize]);
            full.rsplit(['\\', '/'])
                .next()
                .unwrap_or(&full)
                .to_string()
        }
    }

    struct EnumContext<'a> {
        monitors: &'a [MonitorInfo],
        out: Vec<WindowInfo>,
    }

    unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut EnumContext<'_>);
        if let Some(info) = WindowsWindowManager::read_window_info(hwnd, ctx.monitors) {
            ctx.out.push(info);
        }
        1
    }

    impl WindowManager for WindowsWindowManager {
        fn list_windows(&self) -> Result<Vec<WindowInfo>> {
            let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
            let mut ctx = EnumContext {
                monitors: &monitors,
                out: Vec::new(),
            };
            unsafe {
                EnumWindows(
                    Some(enum_windows_cb),
                    &mut ctx as *mut EnumContext<'_> as LPARAM,
                );
            }
            Ok(ctx.out)
        }

        fn get_window_info(&self, window_id: u64) -> Result<Option<WindowInfo>> {
            let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
            let hwnd = Self::hwnd_from_id(window_id);
            Ok(Self::read_window_info(hwnd, &monitors))
        }

        fn move_window_to_monitor(
            &self,
            window_id: u64,
            monitor: &MonitorInfo,
            fullscreen: bool,
        ) -> Result<WindowInfo> {
            let hwnd = Self::hwnd_from_id(window_id);
            unsafe {
                if IsWindow(hwnd) == 0 {
                    anyhow::bail!("window {window_id} no longer exists");
                }

                // Save original placement once so RestoreApp returns to true pre-isolation geometry.
                {
                    let mut saved = self.saved_placements.lock().unwrap();
                    if !saved.contains_key(&window_id) {
                        let mut wp: WINDOWPLACEMENT = zeroed();
                        wp.length = size_of::<WINDOWPLACEMENT>() as u32;
                        let mut rect: RECT = zeroed();
                        GetWindowPlacement(hwnd, &mut wp);
                        GetWindowRect(hwnd, &mut rect);
                        saved.insert(window_id, SavedWinState { placement: wp, rect });
                    }
                }

                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }

                let (target_x, target_y, target_w, target_h) = if fullscreen {
                    (
                        monitor.x,
                        monitor.y,
                        monitor.width as i32,
                        monitor.height as i32,
                    )
                } else {
                    let mut cur: RECT = zeroed();
                    GetWindowRect(hwnd, &mut cur);
                    let w = (cur.right - cur.left)
                        .clamp(320, monitor.width.max(320) as i32);
                    let h = (cur.bottom - cur.top)
                        .clamp(240, monitor.height.max(240) as i32);
                    let x = monitor.x + ((monitor.width as i32 - w) / 2).max(0);
                    let y = monitor.y + ((monitor.height as i32 - h) / 2).max(0);
                    (x, y, w, h)
                };

                SetWindowPos(
                    hwnd,
                    null_mut(),
                    target_x,
                    target_y,
                    target_w,
                    target_h,
                    SWP_NOZORDER | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
                );

                if fullscreen {
                    ShowWindow(hwnd, SW_MAXIMIZE);
                }

                SetForegroundWindow(hwnd);
            }

            let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
            Self::read_window_info(hwnd, &monitors)
                .context("window disappeared after move_window_to_monitor")
        }

        fn restore_window(&self, window_id: u64) -> Result<bool> {
            let saved = {
                let mut map = self.saved_placements.lock().unwrap();
                map.remove(&window_id)
            };
            let Some(state) = saved else {
                return Ok(false);
            };
            let hwnd = Self::hwnd_from_id(window_id);
            unsafe {
                if IsWindow(hwnd) == 0 {
                    return Ok(false);
                }
                ShowWindow(hwnd, SW_RESTORE);
                SetWindowPlacement(hwnd, &state.placement);
                let w = (state.rect.right - state.rect.left).max(100);
                let h = (state.rect.bottom - state.rect.top).max(100);
                if state.placement.showCmd != SW_MAXIMIZE as u32 {
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        state.rect.left,
                        state.rect.top,
                        w,
                        h,
                        SWP_NOZORDER | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
                    );
                }
            }
            debug!("restored window {window_id}");
            Ok(true)
        }

        fn restore_all_windows(&self) -> Result<usize> {
            let ids: Vec<u64> = {
                let map = self.saved_placements.lock().unwrap();
                map.keys().copied().collect()
            };
            let mut restored = 0usize;
            for id in ids {
                if self.restore_window(id).unwrap_or(false) {
                    restored += 1;
                }
            }
            Ok(restored)
        }

        fn capture_window_into(
            &self,
            window_id: u64,
            monitor_id: u16,
            out: &mut RawFrame,
        ) -> Result<()> {
            let hwnd = Self::hwnd_from_id(window_id);
            unsafe {
                if IsWindow(hwnd) == 0 {
                    anyhow::bail!("window {window_id} no longer exists");
                }
                let mut rect: RECT = zeroed();
                if GetWindowRect(hwnd, &mut rect) == 0 {
                    anyhow::bail!("GetWindowRect failed for window {window_id}");
                }
                let w = (rect.right - rect.left).max(2);
                let h = (rect.bottom - rect.top).max(2);
                let byte_len = (w as usize) * (h as usize) * 4;

                out.monitor_id = monitor_id;
                out.width = w as u32;
                out.height = h as u32;
                out.timestamp_us = now_us();
                out.bgra.resize(byte_len, 0);

                let screen_dc = GetDC(null_mut());
                if screen_dc.is_null() {
                    anyhow::bail!("GetDC(NULL) failed");
                }
                let mem_dc = CreateCompatibleDC(screen_dc);
                if mem_dc.is_null() {
                    ReleaseDC(null_mut(), screen_dc);
                    anyhow::bail!("CreateCompatibleDC failed");
                }

                let mut bmi: BITMAPINFO = zeroed();
                bmi.bmiHeader = BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down DIB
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
                    DeleteDC(mem_dc);
                    ReleaseDC(null_mut(), screen_dc);
                    anyhow::bail!("CreateDIBSection failed for window capture");
                }

                let old_obj = SelectObject(mem_dc, dib);
                let mut ok = PrintWindow(hwnd, mem_dc, PW_RENDERFULLCONTENT);
                if ok == 0 {
                    ok = PrintWindow(hwnd, mem_dc, 0);
                }
                if ok == 0 {
                    let win_dc = GetWindowDC(hwnd);
                    if !win_dc.is_null() {
                        ok = BitBlt(mem_dc, 0, 0, w, h, win_dc, 0, 0, SRCCOPY);
                        ReleaseDC(hwnd, win_dc);
                    }
                }

                if ok != 0 {
                    copy_nonoverlapping(bits_ptr as *const u8, out.bgra.as_mut_ptr(), byte_len);
                }

                SelectObject(mem_dc, old_obj);
                DeleteObject(dib);
                DeleteDC(mem_dc);
                ReleaseDC(null_mut(), screen_dc);

                if ok == 0 {
                    anyhow::bail!("PrintWindow/BitBlt failed for window {window_id}");
                }
            }
            Ok(())
        }

        fn focus_window(&self, window_id: u64) -> Result<()> {
            let hwnd = Self::hwnd_from_id(window_id);
            unsafe {
                if IsWindow(hwnd) != 0 {
                    if IsIconic(hwnd) != 0 {
                        ShowWindow(hwnd, SW_RESTORE);
                    }
                    SetForegroundWindow(hwnd);
                }
            }
            Ok(())
        }
    }

    impl Drop for WindowsWindowManager {
        fn drop(&mut self) {
            let _ = self.restore_all_windows();
        }
    }
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{find_monitor_for_rect, now_us, WindowManager};
    use crate::capture::{RawFrame, ScreenCapturer};
    use anyhow::{Context, Result};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use velodesk_proto::{MonitorInfo, WindowInfo};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        AtomEnum, ConfigureWindowAux, ConnectionExt as _, ImageFormat, StackMode,
    };
    use x11rb::rust_connection::RustConnection;

    #[derive(Clone, Copy)]
    struct SavedLinuxGeom {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    }

    pub struct LinuxWindowManager {
        capturer: Arc<dyn ScreenCapturer>,
        conn: Mutex<RustConnection>,
        root: u32,
        saved_placements: Mutex<HashMap<u64, SavedLinuxGeom>>,
    }

    impl LinuxWindowManager {
        pub fn new(capturer: Arc<dyn ScreenCapturer>) -> Result<Self> {
            let (conn, screen_num) =
                RustConnection::connect(None).context("failed to connect to X11 display")?;
            let root = conn.setup().roots[screen_num].root;
            Ok(Self {
                capturer,
                conn: Mutex::new(conn),
                root,
                saved_placements: Mutex::new(HashMap::new()),
            })
        }

        fn intern_atom(conn: &RustConnection, name: &[u8]) -> Result<u32> {
            Ok(conn.intern_atom(false, name)?.reply()?.atom)
        }

        fn read_window_info(
            conn: &RustConnection,
            root: u32,
            win: u32,
            monitors: &[MonitorInfo],
        ) -> Option<WindowInfo> {
            let geom = conn.get_geometry(win).ok()?.reply().ok()?;
            let trans = conn
                .translate_coordinates(win, root, 0, 0)
                .ok()?
                .reply()
                .ok()?;

            let net_wm_name = Self::intern_atom(conn, b"_NET_WM_NAME").ok()?;
            let utf8_string = Self::intern_atom(conn, b"UTF8_STRING").ok()?;
            let title = conn
                .get_property(false, win, net_wm_name, utf8_string, 0, 1024)
                .ok()
                .and_then(|c| c.reply().ok())
                .filter(|r| !r.value.is_empty())
                .map(|r| String::from_utf8_lossy(&r.value).to_string())
                .or_else(|| {
                    conn.get_property(false, win, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 1024)
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .filter(|r| !r.value.is_empty())
                        .map(|r| String::from_utf8_lossy(&r.value).to_string())
                })
                .unwrap_or_default();

            let title = title.trim().to_string();
            if title.is_empty() {
                return None;
            }

            let net_wm_pid = Self::intern_atom(conn, b"_NET_WM_PID").ok();
            let process_name = net_wm_pid
                .and_then(|atom| {
                    conn.get_property(false, win, atom, AtomEnum::CARDINAL, 0, 1)
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .and_then(|r| r.value32()?.next())
                })
                .and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).ok())
                .map(|s| s.trim().to_string())
                .unwrap_or_default();

            let net_wm_state = Self::intern_atom(conn, b"_NET_WM_STATE").ok();
            let hidden_atom = Self::intern_atom(conn, b"_NET_WM_STATE_HIDDEN").ok();
            let is_minimized = match (net_wm_state, hidden_atom) {
                (Some(state_atom), Some(hidden)) => conn
                    .get_property(false, win, state_atom, AtomEnum::ATOM, 0, 32)
                    .ok()
                    .and_then(|c| c.reply().ok())
                    .and_then(|r| r.value32().map(|mut it| it.any(|a| a == hidden)))
                    .unwrap_or(false),
                _ => false,
            };

            let x = trans.dst_x as i32;
            let y = trans.dst_y as i32;
            let width = geom.width as u32;
            let height = geom.height as u32;
            let monitor_id = find_monitor_for_rect(monitors, x, y, width, height);

            Some(WindowInfo {
                id: win as u64,
                title,
                process_name,
                x,
                y,
                width,
                height,
                monitor_id,
                is_minimized,
            })
        }
    }

    impl WindowManager for LinuxWindowManager {
        fn list_windows(&self) -> Result<Vec<WindowInfo>> {
            let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
            let conn = self.conn.lock().unwrap();
            let client_list_atom = Self::intern_atom(&conn, b"_NET_CLIENT_LIST")?;
            let reply = conn
                .get_property(false, self.root, client_list_atom, AtomEnum::WINDOW, 0, 1024)?
                .reply()?;
            let mut out = Vec::new();
            if let Some(iter) = reply.value32() {
                for win in iter {
                    if let Some(info) = Self::read_window_info(&conn, self.root, win, &monitors) {
                        out.push(info);
                    }
                }
            }
            Ok(out)
        }

        fn get_window_info(&self, window_id: u64) -> Result<Option<WindowInfo>> {
            let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
            let conn = self.conn.lock().unwrap();
            Ok(Self::read_window_info(
                &conn,
                self.root,
                window_id as u32,
                &monitors,
            ))
        }

        fn move_window_to_monitor(
            &self,
            window_id: u64,
            monitor: &MonitorInfo,
            fullscreen: bool,
        ) -> Result<WindowInfo> {
            let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
            let win = window_id as u32;
            let conn = self.conn.lock().unwrap();
            let info = Self::read_window_info(&conn, self.root, win, &monitors)
                .context("window not found on X11")?;

            {
                let mut saved = self.saved_placements.lock().unwrap();
                saved.entry(window_id).or_insert(SavedLinuxGeom {
                    x: info.x,
                    y: info.y,
                    width: info.width,
                    height: info.height,
                });
            }

            let (w, h) = if fullscreen {
                (monitor.width, monitor.height)
            } else {
                (
                    info.width.clamp(320, monitor.width.max(320)),
                    info.height.clamp(240, monitor.height.max(240)),
                )
            };
            let x = if fullscreen {
                monitor.x
            } else {
                monitor.x + ((monitor.width as i32 - w as i32) / 2).max(0)
            };
            let y = if fullscreen {
                monitor.y
            } else {
                monitor.y + ((monitor.height as i32 - h as i32) / 2).max(0)
            };

            let aux = ConfigureWindowAux::new()
                .x(x)
                .y(y)
                .width(w)
                .height(h)
                .stack_mode(StackMode::ABOVE);
            conn.configure_window(win, &aux)?;
            conn.flush()?;

            Self::read_window_info(&conn, self.root, win, &monitors)
                .context("window disappeared after configure_window")
        }

        fn restore_window(&self, window_id: u64) -> Result<bool> {
            let saved = {
                let mut map = self.saved_placements.lock().unwrap();
                map.remove(&window_id)
            };
            let Some(g) = saved else {
                return Ok(false);
            };
            let conn = self.conn.lock().unwrap();
            let aux = ConfigureWindowAux::new()
                .x(g.x)
                .y(g.y)
                .width(g.width)
                .height(g.height);
            let _ = conn.configure_window(window_id as u32, &aux);
            let _ = conn.flush();
            Ok(true)
        }

        fn restore_all_windows(&self) -> Result<usize> {
            let ids: Vec<u64> = {
                let map = self.saved_placements.lock().unwrap();
                map.keys().copied().collect()
            };
            let mut restored = 0usize;
            for id in ids {
                if self.restore_window(id).unwrap_or(false) {
                    restored += 1;
                }
            }
            Ok(restored)
        }

        fn capture_window_into(
            &self,
            window_id: u64,
            monitor_id: u16,
            out: &mut RawFrame,
        ) -> Result<()> {
            let win = window_id as u32;
            let conn = self.conn.lock().unwrap();
            let geom = conn.get_geometry(win)?.reply()?;
            let w = geom.width.max(2);
            let h = geom.height.max(2);
            let reply = conn
                .get_image(ImageFormat::Z_PIXMAP, win, 0, 0, w, h, u32::MAX)?
                .reply()?;

            out.monitor_id = monitor_id;
            out.width = w as u32;
            out.height = h as u32;
            out.timestamp_us = now_us();
            out.bgra.clear();
            out.bgra.extend_from_slice(&reply.data);
            Ok(())
        }

        fn focus_window(&self, window_id: u64) -> Result<()> {
            let conn = self.conn.lock().unwrap();
            let aux = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
            let _ = conn.configure_window(window_id as u32, &aux);
            let _ = conn.flush();
            Ok(())
        }
    }

    impl Drop for LinuxWindowManager {
        fn drop(&mut self) {
            let _ = self.restore_all_windows();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_monitor_maps_center_point() {
        let monitors = vec![
            MonitorInfo {
                id: 0,
                name: "Primary".into(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                refresh_hz: 60,
                scale: 1.0,
                is_primary: true,
                hdr_capable: false,
            },
            MonitorInfo {
                id: 1,
                name: "Secondary".into(),
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
                refresh_hz: 60,
                scale: 1.0,
                is_primary: false,
                hdr_capable: false,
            },
        ];
        assert_eq!(find_monitor_for_rect(&monitors, 100, 100, 800, 600), 0);
        assert_eq!(find_monitor_for_rect(&monitors, 2000, 100, 800, 600), 1);
        assert_eq!(find_monitor_for_rect(&monitors, -500, -500, 100, 100), 0);
    }
}
