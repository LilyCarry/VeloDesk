use anyhow::{Context, Result};
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use velodesk_proto::TerminalSize;

pub struct PtySession {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Arc<Mutex<Option<Box<dyn Write + Send>>>>,
    killer: Mutex<Option<Box<dyn ChildKiller + Send + Sync>>>,
    closed: Arc<AtomicBool>,
}

impl PtySession {
    pub fn spawn<FOut, FExit>(
        cols: u16,
        rows: u16,
        shell: Option<&str>,
        on_output: FOut,
        on_exit: FExit,
    ) -> Result<Self>
    where
        FOut: Fn(String) + Send + 'static,
        FExit: Fn(i32) + Send + 'static,
    {
        let size = TerminalSize::sanitized(cols, rows);
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: size.rows,
                cols: size.cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .context("failed to open PTY pair")?;

        let cmd = build_shell_command(shell);
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .context("failed to spawn PTY shell process")?;
        let killer = child.clone_killer();
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .context("failed to clone PTY reader")?;
        let writer = Arc::new(Mutex::new(Some(
            pair.master
                .take_writer()
                .context("failed to take PTY writer")?,
        )));

        let closed = Arc::new(AtomicBool::new(false));
        let closed_reader = Arc::clone(&closed);
        #[cfg(windows)]
        let writer_for_dsr = Arc::clone(&writer);

        std::thread::Builder::new()
            .name("velodesk-pty-reader".into())
            .spawn(move || {
                let mut buf = [0u8; 4096];
                let mut pending = Vec::<u8>::new();
                #[cfg(windows)]
                let mut initial_dsr_handled = false;

                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if closed_reader.load(Ordering::Relaxed) {
                                break;
                            }
                            pending.extend_from_slice(&buf[..n]);
                            #[allow(unused_mut)]
                            let mut chunk = drain_valid_utf8(&mut pending);

                            // portable-pty 0.9 sets PSEUDOCONSOLE_INHERIT_CURSOR on Windows,
                            // which causes ConPTY to emit an initial "\x1b[6n" DSR query and
                            // block output until it receives "\x1b[1;1R". Answer and strip that
                            // handshake once so both xterm.js and headless clients work cleanly.
                            #[cfg(windows)]
                            if !initial_dsr_handled && chunk.contains("\x1b[6n") {
                                initial_dsr_handled = true;
                                chunk = chunk.replacen("\x1b[6n", "", 1);
                                if let Ok(mut wguard) = writer_for_dsr.lock() {
                                    if let Some(w) = wguard.as_mut() {
                                        let _ = w.write_all(b"\x1b[1;1R");
                                        let _ = w.flush();
                                    }
                                }
                            }

                            if !chunk.is_empty() {
                                on_output(chunk);
                            }
                        }
                        Err(_) => break,
                    }
                }
                if !pending.is_empty() && !closed_reader.load(Ordering::Relaxed) {
                    on_output(String::from_utf8_lossy(&pending).into_owned());
                }
                let exit_code = match child.wait() {
                    Ok(status) => status.exit_code() as i32,
                    Err(_) => -1,
                };
                if !closed_reader.load(Ordering::Relaxed) {
                    on_exit(exit_code);
                }
            })
            .context("failed to spawn PTY reader thread")?;

        Ok(Self {
            master: Mutex::new(pair.master),
            writer,
            killer: Mutex::new(Some(killer)),
            closed,
        })
    }

    pub fn write_input(&self, data: &str) -> Result<()> {
        if self.closed.load(Ordering::Relaxed) {
            return Ok(());
        }
        let mut guard = self.writer.lock().unwrap();
        if let Some(writer) = guard.as_mut() {
            writer.write_all(data.as_bytes())?;
            writer.flush()?;
        }
        Ok(())
    }

    pub fn resize(&self, cols: u16, rows: u16) -> Result<()> {
        if self.closed.load(Ordering::Relaxed) {
            return Ok(());
        }
        let size = TerminalSize::sanitized(cols, rows);
        let master = self.master.lock().unwrap();
        master.resize(PtySize {
            rows: size.rows,
            cols: size.cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        Ok(())
    }

    pub fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(mut killer) = self.killer.lock().unwrap().take() {
            let _ = killer.kill();
        }
        let _ = self.writer.lock().unwrap().take();
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        self.close();
    }
}

fn build_shell_command(shell: Option<&str>) -> CommandBuilder {
    if let Some(custom) = shell.map(str::trim).filter(|s| !s.is_empty()) {
        let mut cmd = CommandBuilder::new(custom);
        cmd.env("TERM", "xterm-256color");
        return cmd;
    }

    #[cfg(windows)]
    {
        let mut cmd = CommandBuilder::new("powershell.exe");
        cmd.arg("-NoLogo");
        cmd.env("TERM", "xterm-256color");
        cmd
    }

    #[cfg(not(windows))]
    {
        let default_shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        let mut cmd = CommandBuilder::new(default_shell);
        cmd.env("TERM", "xterm-256color");
        cmd
    }
}

/// Drains all complete UTF-8 bytes from `pending`, preserving any incomplete trailing
/// multi-byte UTF-8 sequence (up to 3 bytes) for the next read chunk.
fn drain_valid_utf8(pending: &mut Vec<u8>) -> String {
    match std::str::from_utf8(pending) {
        Ok(valid) => {
            let out = valid.to_string();
            pending.clear();
            out
        }
        Err(e) => {
            let valid_up_to = e.valid_up_to();
            let mut out = String::new();
            if valid_up_to > 0 {
                out.push_str(std::str::from_utf8(&pending[..valid_up_to]).unwrap_or(""));
            }
            if let Some(err_len) = e.error_len() {
                // Invalid byte sequence: replace and advance past it
                out.push('\u{FFFD}');
                pending.drain(..(valid_up_to + err_len));
                if !pending.is_empty() {
                    out.push_str(&drain_valid_utf8(pending));
                }
            } else {
                // Incomplete multi-byte character at end of buffer; keep trailing bytes
                pending.drain(..valid_up_to);
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    #[test]
    fn utf8_boundary_draining_preserves_multibyte_chars() {
        let mut buf = vec![0xE4, 0xB8]; // first 2 bytes of '中' (E4 B8 AD)
        assert_eq!(drain_valid_utf8(&mut buf), "");
        assert_eq!(buf.len(), 2);
        buf.push(0xAD);
        assert_eq!(drain_valid_utf8(&mut buf), "中");
        assert!(buf.is_empty());
    }

    #[test]
    fn pty_session_echo_and_drop_cleanup() {
        let (tx, rx) = mpsc::channel::<String>();
        let session = PtySession::spawn(
            80,
            24,
            None,
            move |chunk| {
                let _ = tx.send(chunk);
            },
            |_code| {},
        )
        .expect("spawn pty");

        session
            .write_input("echo VELODESK_UNIT_PTY_OK\r\n")
            .expect("write input");

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut collected = String::new();
        while Instant::now() < deadline {
            if let Ok(chunk) = rx.recv_timeout(Duration::from_millis(200)) {
                collected.push_str(&chunk);
                if collected.contains("VELODESK_UNIT_PTY_OK") {
                    break;
                }
            }
        }
        assert!(
            collected.contains("VELODESK_UNIT_PTY_OK"),
            "expected PTY output to contain marker, got: {collected:?}"
        );
        session.resize(100, 30).expect("resize pty");
        drop(session);
    }
}
