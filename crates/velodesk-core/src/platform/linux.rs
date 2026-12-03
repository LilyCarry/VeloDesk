use crate::capture::{RawFrame, ScreenCapturer};
use crate::input::InputInjector;
use anyhow::{Context, Result};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{info, warn};
use velodesk_proto::keys::lookup_key;
use velodesk_proto::messages::MouseButtonKind;
use velodesk_proto::{MonitorInfo, SystemActionKind};
use x11rb::connection::Connection;
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

pub struct LinuxCapturer {
    conn: Mutex<RustConnection>,
    root: u32,
}

impl LinuxCapturer {
    pub fn new() -> Result<Self> {
        let (conn, screen_num) =
            RustConnection::connect(None).context("failed to connect to X11 display")?;
        let root = conn.setup().roots[screen_num].root;
        Ok(Self {
            conn: Mutex::new(conn),
            root,
        })
    }
}

fn now_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

impl ScreenCapturer for LinuxCapturer {
    fn enumerate_monitors(&self) -> Result<Vec<MonitorInfo>> {
        let conn = self.conn.lock().unwrap();
        let mut monitors = Vec::new();
        if let Ok(res_cookie) = randr::get_screen_resources(&*conn, self.root) {
            if let Ok(res) = res_cookie.reply() {
                for crtc in &res.crtcs {
                    if let Ok(info_cookie) = randr::get_crtc_info(&*conn, *crtc, 0) {
                        if let Ok(info) = info_cookie.reply() {
                            if info.width == 0 || info.height == 0 {
                                continue;
                            }
                            let name = info
                                .outputs
                                .first()
                                .and_then(|out| {
                                    randr::get_output_info(&*conn, *out, 0)
                                        .ok()
                                        .and_then(|c| c.reply().ok())
                                        .map(|o| String::from_utf8_lossy(&o.name).to_string())
                                })
                                .unwrap_or_else(|| format!("Display {}", monitors.len() + 1));

                            monitors.push(MonitorInfo {
                                id: monitors.len() as u16,
                                name,
                                x: info.x as i32,
                                y: info.y as i32,
                                width: info.width as u32,
                                height: info.height as u32,
                                refresh_hz: 60,
                                scale: 1.0,
                                is_primary: info.x == 0 && info.y == 0,
                                hdr_capable: false,
                            });
                        }
                    }
                }
            }
        }

        if monitors.is_empty() {
            let screen = &conn.setup().roots[0];
            monitors.push(MonitorInfo {
                id: 0,
                name: "X11-Primary".into(),
                x: 0,
                y: 0,
                width: screen.width_in_pixels as u32,
                height: screen.height_in_pixels as u32,
                refresh_hz: 60,
                scale: 1.0,
                is_primary: true,
                hdr_capable: false,
            });
        }

        monitors.sort_by_key(|m| (!m.is_primary, m.x, m.y));
        for (i, m) in monitors.iter_mut().enumerate() {
            m.id = i as u16;
        }
        Ok(monitors)
    }

    fn capture_monitor_into(&self, monitor_id: u16, out: &mut RawFrame) -> Result<()> {
        let monitors = self.enumerate_monitors()?;
        let mon = monitors
            .iter()
            .find(|m| m.id == monitor_id)
            .or_else(|| monitors.first())
            .context("no X11 monitor found")?;

        let conn = self.conn.lock().unwrap();
        let reply = conn
            .get_image(
                ImageFormat::Z_PIXMAP,
                self.root,
                mon.x as i16,
                mon.y as i16,
                mon.width as u16,
                mon.height as u16,
                u32::MAX,
            )?
            .reply()?;

        out.monitor_id = mon.id;
        out.width = mon.width;
        out.height = mon.height;
        out.timestamp_us = now_us();
        out.bgra.clear();
        out.bgra.extend_from_slice(&reply.data);
        Ok(())
    }
}

// Linux /dev/uinput constants
const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_REL: u16 = 0x02;
const SYN_REPORT: u16 = 0;
const REL_X: u16 = 0x00;
const REL_Y: u16 = 0x01;
const REL_WHEEL: u16 = 0x08;
const REL_HWHEEL: u16 = 0x06;
const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;
const BTN_SIDE: u16 = 0x113;
const BTN_EXTRA: u16 = 0x114;

const UI_SET_EVBIT: libc::c_ulong = 0x40045564;
const UI_SET_KEYBIT: libc::c_ulong = 0x40045565;
const UI_SET_RELBIT: libc::c_ulong = 0x40045566;
const UI_DEV_CREATE: libc::c_ulong = 0x5501;
const UI_DEV_DESTROY: libc::c_ulong = 0x5502;

#[repr(C)]
struct UinputUserDev {
    name: [u8; 80],
    id: InputId,
    ff_effects_max: u32,
    absmax: [i32; 64],
    absmin: [i32; 64],
    absfuzz: [i32; 64],
    absflat: [i32; 64],
}

#[repr(C)]
struct InputId {
    bustype: u16,
    vendor: u16,
    product: u16,
    version: u16,
}

#[repr(C)]
struct InputEvent {
    tv_sec: libc::time_t,
    tv_usec: libc::suseconds_t,
    type_: u16,
    code: u16,
    value: i32,
}

struct UinputDevice {
    file: File,
}

impl UinputDevice {
    fn open() -> Result<Self> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/uinput")
            .context("cannot open /dev/uinput (check udev rules)")?;
        let fd = file.as_raw_fd();
        unsafe {
            libc::ioctl(fd, UI_SET_EVBIT, EV_KEY as libc::c_int);
            libc::ioctl(fd, UI_SET_EVBIT, EV_REL as libc::c_int);
            libc::ioctl(fd, UI_SET_RELBIT, REL_X as libc::c_int);
            libc::ioctl(fd, UI_SET_RELBIT, REL_Y as libc::c_int);
            libc::ioctl(fd, UI_SET_RELBIT, REL_WHEEL as libc::c_int);
            libc::ioctl(fd, UI_SET_RELBIT, REL_HWHEEL as libc::c_int);
            for code in 1..=248 {
                libc::ioctl(fd, UI_SET_KEYBIT, code as libc::c_int);
            }
            for btn in [BTN_LEFT, BTN_RIGHT, BTN_MIDDLE, BTN_SIDE, BTN_EXTRA] {
                libc::ioctl(fd, UI_SET_KEYBIT, btn as libc::c_int);
            }
        }

        let mut dev: UinputUserDev = unsafe { std::mem::zeroed() };
        let label = b"VeloDesk Virtual Input";
        dev.name[..label.len()].copy_from_slice(label);
        dev.id = InputId {
            bustype: 0x03, // USB
            vendor: 0x1D6B,
            product: 0x5644,
            version: 1,
        };
        let dev_bytes = unsafe {
            std::slice::from_raw_parts(
                (&dev as *const UinputUserDev) as *const u8,
                std::mem::size_of::<UinputUserDev>(),
            )
        };
        file.write_all(dev_bytes)?;
        unsafe {
            libc::ioctl(fd, UI_DEV_CREATE);
        }
        info!("created /dev/uinput virtual keyboard/mouse device");
        Ok(Self { file })
    }

    fn emit(&mut self, type_: u16, code: u16, value: i32) -> Result<()> {
        let ev = InputEvent {
            tv_sec: 0,
            tv_usec: 0,
            type_,
            code,
            value,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(
                (&ev as *const InputEvent) as *const u8,
                std::mem::size_of::<InputEvent>(),
            )
        };
        self.file.write_all(bytes)?;
        Ok(())
    }

    fn syn(&mut self) -> Result<()> {
        self.emit(EV_SYN, SYN_REPORT, 0)
    }
}

impl Drop for UinputDevice {
    fn drop(&mut self) {
        unsafe {
            libc::ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY);
        }
    }
}

pub struct LinuxInputInjector {
    capturer: Arc<dyn ScreenCapturer>,
    uinput: Mutex<Option<UinputDevice>>,
    x11: Mutex<Option<(RustConnection, u32)>>,
}

impl LinuxInputInjector {
    pub fn new(capturer: Arc<dyn ScreenCapturer>) -> Result<Self> {
        let uinput = match UinputDevice::open() {
            Ok(d) => Some(d),
            Err(e) => {
                warn!("uinput unavailable ({e}), falling back to X11 XTest");
                None
            }
        };
        let x11 = RustConnection::connect(None)
            .ok()
            .map(|(c, idx)| {
                let root = c.setup().roots[idx].root;
                (c, root)
            });
        Ok(Self {
            capturer,
            uinput: Mutex::new(uinput),
            x11: Mutex::new(x11),
        })
    }

    fn abs_xy(&self, monitor_id: u16, norm_x: f64, norm_y: f64) -> (i16, i16) {
        let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
        let mon = monitors
            .iter()
            .find(|m| m.id == monitor_id)
            .or_else(|| monitors.first());
        if let Some(m) = mon {
            let px = (m.x as f64 + norm_x.clamp(0.0, 1.0) * (m.width.saturating_sub(1) as f64))
                .round() as i16;
            let py = (m.y as f64 + norm_y.clamp(0.0, 1.0) * (m.height.saturating_sub(1) as f64))
                .round() as i16;
            (px, py)
        } else {
            (0, 0)
        }
    }
}

impl InputInjector for LinuxInputInjector {
    fn mouse_move_abs(&self, monitor_id: u16, norm_x: f64, norm_y: f64) -> Result<()> {
        let (x, y) = self.abs_xy(monitor_id, norm_x, norm_y);
        self.mouse_move_px(x as i32, y as i32)
    }

    fn mouse_move_px(&self, px: i32, py: i32) -> Result<()> {
        let x = px.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        let y = py.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        if let Some((ref conn, root)) = *self.x11.lock().unwrap() {
            let _ = conn.xtest_fake_input(6, 0, 0, root, x, y, 0);
            let _ = conn.flush();
        }
        Ok(())
    }

    fn mouse_move_rel(&self, dx: i32, dy: i32) -> Result<()> {
        if let Some(ref mut ui) = *self.uinput.lock().unwrap() {
            ui.emit(EV_REL, REL_X, dx)?;
            ui.emit(EV_REL, REL_Y, dy)?;
            ui.syn()?;
        }
        Ok(())
    }

    fn mouse_button(
        &self,
        monitor_id: u16,
        button: MouseButtonKind,
        down: bool,
        norm_x: f64,
        norm_y: f64,
    ) -> Result<()> {
        let (x, y) = self.abs_xy(monitor_id, norm_x, norm_y);
        self.mouse_button_px(button, down, x as i32, y as i32)
    }

    fn mouse_button_px(
        &self,
        button: MouseButtonKind,
        down: bool,
        px: i32,
        py: i32,
    ) -> Result<()> {
        let _ = self.mouse_move_px(px, py);
        if let Some(ref mut ui) = *self.uinput.lock().unwrap() {
            let code = match button {
                MouseButtonKind::Left => BTN_LEFT,
                MouseButtonKind::Right => BTN_RIGHT,
                MouseButtonKind::Middle => BTN_MIDDLE,
                MouseButtonKind::Back => BTN_SIDE,
                MouseButtonKind::Forward => BTN_EXTRA,
            };
            ui.emit(EV_KEY, code, if down { 1 } else { 0 })?;
            ui.syn()?;
        } else if let Some((ref conn, root)) = *self.x11.lock().unwrap() {
            let detail = match button {
                MouseButtonKind::Left => 1,
                MouseButtonKind::Middle => 2,
                MouseButtonKind::Right => 3,
                MouseButtonKind::Back => 8,
                MouseButtonKind::Forward => 9,
            };
            let ev_type = if down { 4 } else { 5 };
            let _ = conn.xtest_fake_input(ev_type, detail, 0, root, 0, 0, 0);
            let _ = conn.flush();
        }
        Ok(())
    }

    fn mouse_wheel(&self, delta_x: f64, delta_y: f64) -> Result<()> {
        if let Some(ref mut ui) = *self.uinput.lock().unwrap() {
            let step_y = (-delta_y / 120.0).round() as i32;
            let step_x = (delta_x / 120.0).round() as i32;
            if step_y != 0 {
                ui.emit(EV_REL, REL_WHEEL, step_y)?;
            }
            if step_x != 0 {
                ui.emit(EV_REL, REL_HWHEEL, step_x)?;
            }
            ui.syn()?;
        }
        Ok(())
    }

    fn key_event(&self, code: &str, down: bool) -> Result<()> {
        let Some(mapping) = lookup_key(code) else {
            return Ok(());
        };
        if let Some(ref mut ui) = *self.uinput.lock().unwrap() {
            ui.emit(EV_KEY, mapping.linux_code, if down { 1 } else { 0 })?;
            ui.syn()?;
        } else if let Some((ref conn, root)) = *self.x11.lock().unwrap() {
            let keycode = (mapping.linux_code + 8) as u8;
            let ev_type = if down { 2 } else { 3 };
            let _ = conn.xtest_fake_input(ev_type, keycode, 0, root, 0, 0, 0);
            let _ = conn.flush();
        }
        Ok(())
    }

    fn type_text(&self, text: &str) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        if text.is_ascii() {
            let mut mapped: Vec<(&'static str, bool)> = Vec::with_capacity(text.len());
            let mut all_mapped = true;
            for ch in text.chars() {
                if let Some(pair) = ascii_char_to_key(ch) {
                    mapped.push(pair);
                } else {
                    all_mapped = false;
                    break;
                }
            }
            if all_mapped {
                for (code, shift) in mapped {
                    if shift {
                        self.key_event("ShiftLeft", true)?;
                    }
                    self.key_event(code, true)?;
                    self.key_event(code, false)?;
                    if shift {
                        self.key_event("ShiftLeft", false)?;
                    }
                }
                return Ok(());
            }
        }
        set_clipboard_text(text)?;
        self.execute_combo(&["ControlLeft".into(), "KeyV".into()], 30)
    }
}

fn ascii_char_to_key(ch: char) -> Option<(&'static str, bool)> {
    let pair = match ch {
        'a' => ("KeyA", false),
        'b' => ("KeyB", false),
        'c' => ("KeyC", false),
        'd' => ("KeyD", false),
        'e' => ("KeyE", false),
        'f' => ("KeyF", false),
        'g' => ("KeyG", false),
        'h' => ("KeyH", false),
        'i' => ("KeyI", false),
        'j' => ("KeyJ", false),
        'k' => ("KeyK", false),
        'l' => ("KeyL", false),
        'm' => ("KeyM", false),
        'n' => ("KeyN", false),
        'o' => ("KeyO", false),
        'p' => ("KeyP", false),
        'q' => ("KeyQ", false),
        'r' => ("KeyR", false),
        's' => ("KeyS", false),
        't' => ("KeyT", false),
        'u' => ("KeyU", false),
        'v' => ("KeyV", false),
        'w' => ("KeyW", false),
        'x' => ("KeyX", false),
        'y' => ("KeyY", false),
        'z' => ("KeyZ", false),
        'A' => ("KeyA", true),
        'B' => ("KeyB", true),
        'C' => ("KeyC", true),
        'D' => ("KeyD", true),
        'E' => ("KeyE", true),
        'F' => ("KeyF", true),
        'G' => ("KeyG", true),
        'H' => ("KeyH", true),
        'I' => ("KeyI", true),
        'J' => ("KeyJ", true),
        'K' => ("KeyK", true),
        'L' => ("KeyL", true),
        'M' => ("KeyM", true),
        'N' => ("KeyN", true),
        'O' => ("KeyO", true),
        'P' => ("KeyP", true),
        'Q' => ("KeyQ", true),
        'R' => ("KeyR", true),
        'S' => ("KeyS", true),
        'T' => ("KeyT", true),
        'U' => ("KeyU", true),
        'V' => ("KeyV", true),
        'W' => ("KeyW", true),
        'X' => ("KeyX", true),
        'Y' => ("KeyY", true),
        'Z' => ("KeyZ", true),
        '0' => ("Digit0", false),
        '1' => ("Digit1", false),
        '2' => ("Digit2", false),
        '3' => ("Digit3", false),
        '4' => ("Digit4", false),
        '5' => ("Digit5", false),
        '6' => ("Digit6", false),
        '7' => ("Digit7", false),
        '8' => ("Digit8", false),
        '9' => ("Digit9", false),
        ' ' => ("Space", false),
        '\n' | '\r' => ("Enter", false),
        '\t' => ("Tab", false),
        '-' => ("Minus", false),
        '_' => ("Minus", true),
        '=' => ("Equal", false),
        '+' => ("Equal", true),
        '.' => ("Period", false),
        ',' => ("Comma", false),
        '/' => ("Slash", false),
        '?' => ("Slash", true),
        ';' => ("Semicolon", false),
        ':' => ("Semicolon", true),
        _ => return None,
    };
    Some(pair)
}

pub fn execute_system_action(action: SystemActionKind) -> Result<String> {
    match action {
        SystemActionKind::LockDesktop => {
            let status = Command::new("loginctl").arg("lock-session").status()?;
            if !status.success() {
                anyhow::bail!("loginctl lock-session exited with {status}");
            }
            Ok("已锁定 Linux 会话".into())
        }
        SystemActionKind::TaskManager => {
            for bin in ["gnome-system-monitor", "xfce4-taskmanager", "ksysguard"] {
                if Command::new(bin).spawn().is_ok() {
                    return Ok(format!("已启动 {bin}"));
                }
            }
            anyhow::bail!("未找到可用的系统监视器程序")
        }
        SystemActionKind::Reboot => {
            let status = Command::new("systemctl").arg("reboot").status()?;
            if !status.success() {
                anyhow::bail!("systemctl reboot exited with {status}");
            }
            Ok("已触发系统重启".into())
        }
        SystemActionKind::Shutdown => {
            let status = Command::new("systemctl").arg("poweroff").status()?;
            if !status.success() {
                anyhow::bail!("systemctl poweroff exited with {status}");
            }
            Ok("已触发系统关机".into())
        }
        SystemActionKind::SendCad => Ok("Linux 不支持 Windows SendSAS".into()),
    }
}

pub fn get_clipboard_text() -> Result<String> {
    let out = Command::new("xclip")
        .args(["-o", "-selection", "clipboard"])
        .output();
    match out {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).to_string()),
        _ => Ok(String::new()),
    }
}

pub fn set_clipboard_text(text: &str) -> Result<()> {
    if let Ok(mut child) = Command::new("xclip")
        .args(["-i", "-selection", "clipboard"])
        .stdin(Stdio::piped())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
    Ok(())
}
