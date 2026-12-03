use egui::ColorImage;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Instant;
use tracing::{debug, warn};
use velodesk_proto::{BinaryFrameHeader, VideoCodec};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static HAS_FFMPEG: OnceLock<bool> = OnceLock::new();

pub fn has_ffmpeg() -> bool {
    *HAS_FFMPEG.get_or_init(|| {
        let mut cmd = Command::new("ffmpeg");
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

pub struct DecodedFrame {
    pub generation: u64,
    pub decode_ms: f32,
    pub image: ColorImage,
}

pub type FrameMailbox = Arc<Mutex<HashMap<u16, DecodedFrame>>>;

const MAX_DECODE_WIDTH: u32 = 7680;
const MAX_DECODE_HEIGHT: u32 = 4320;

/// Persistent ffmpeg pipe decoder for H.264 / HEVC Annex-B elementary streams.
struct FfmpegPipeDecoder {
    codec: VideoCodec,
    width: u32,
    height: u32,
    child: Child,
    stdin: Option<ChildStdin>,
    reader_thread: Option<JoinHandle<()>>,
    dead: Arc<std::sync::atomic::AtomicBool>,
    pending_ts: Arc<Mutex<VecDeque<Instant>>>,
}

impl FfmpegPipeDecoder {
    fn spawn(
        monitor_id: u16,
        codec: VideoCodec,
        width: u32,
        height: u32,
        mailbox: FrameMailbox,
        egui_ctx: egui::Context,
        gen_counter: Arc<std::sync::atomic::AtomicU64>,
    ) -> anyhow::Result<Self> {
        let input_fmt = match codec {
            VideoCodec::H264 => "h264",
            VideoCodec::Hevc | VideoCodec::HevcHdr10 => "hevc",
            VideoCodec::Mjpeg => anyhow::bail!("MJPEG does not use ffmpeg pipe"),
        };

        let mut cmd = Command::new("ffmpeg");
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let size_arg = format!("{width}x{height}");
        cmd.args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-probesize",
            "32768",
            "-analyzeduration",
            "0",
            "-fflags",
            "nobuffer",
            "-flags",
            "low_delay",
            "-f",
            input_fmt,
            "-i",
            "pipe:0",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            &size_arg,
            "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

        let mut child = cmd.spawn()?;
        let stdin = child.stdin.take();
        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| anyhow::anyhow!("ffmpeg stdout pipe unavailable"))?;

        let dead = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let dead_reader = Arc::clone(&dead);
        let pending_ts: Arc<Mutex<VecDeque<Instant>>> = Arc::new(Mutex::new(VecDeque::with_capacity(16)));
        let pending_ts_reader = Arc::clone(&pending_ts);

        let frame_bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(3))
            .ok_or_else(|| anyhow::anyhow!("frame dimensions overflow: {width}x{height}"))?;
        let reader_thread = thread::Builder::new()
            .name(format!("vd-dec-m{monitor_id}"))
            .spawn(move || {
                let mut rgb_buf = vec![0u8; frame_bytes];
                let mut ema_decode_ms: f32 = 0.0;
                loop {
                    if stdout.read_exact(&mut rgb_buf).is_err() {
                        break;
                    }
                    let sample_ms = pending_ts_reader
                        .lock()
                        .ok()
                        .and_then(|mut q| q.pop_front())
                        .map(|t| t.elapsed().as_secs_f32() * 1000.0)
                        .unwrap_or(0.0);
                    if sample_ms > 0.0 {
                        ema_decode_ms = if ema_decode_ms <= 0.0 {
                            sample_ms
                        } else {
                            ema_decode_ms * 0.7 + sample_ms * 0.3
                        };
                    }
                    let image =
                        ColorImage::from_rgb([width as usize, height as usize], &rgb_buf);
                    let generation = gen_counter
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                        + 1;
                    if let Ok(mut map) = mailbox.lock() {
                        map.insert(
                            monitor_id,
                            DecodedFrame {
                                generation,
                                decode_ms: ema_decode_ms,
                                image,
                            },
                        );
                    }
                    egui_ctx.request_repaint();
                }
                dead_reader.store(true, std::sync::atomic::Ordering::Relaxed);
            })?;

        debug!("spawned ffmpeg {input_fmt} decoder for monitor {monitor_id} ({width}x{height})");

        Ok(Self {
            codec,
            width,
            height,
            child,
            stdin,
            reader_thread: Some(reader_thread),
            dead,
            pending_ts,
        })
    }

    fn write_packet(&mut self, payload: &[u8]) -> bool {
        if self.dead.load(std::sync::atomic::Ordering::Relaxed) {
            return false;
        }
        if let Ok(mut q) = self.pending_ts.lock() {
            while q.len() >= 32 {
                q.pop_front();
            }
            q.push_back(Instant::now());
        }
        let Some(stdin) = self.stdin.as_mut() else {
            return false;
        };
        if stdin.write_all(payload).is_err() {
            self.dead.store(true, std::sync::atomic::Ordering::Relaxed);
            return false;
        }
        let _ = stdin.flush();
        true
    }
}

impl Drop for FfmpegPipeDecoder {
    fn drop(&mut self) {
        self.dead.store(true, std::sync::atomic::Ordering::Relaxed);
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(h) = self.reader_thread.take() {
            let _ = h.join();
        }
    }
}

/// Manages MJPEG and H.264/HEVC decoders across all subscribed monitors.
pub struct DecoderPool {
    mailbox: FrameMailbox,
    egui_ctx: egui::Context,
    pipes: HashMap<u16, FfmpegPipeDecoder>,
    waiting_keyframe: HashMap<u16, bool>,
    mjpeg_decode_ms: HashMap<u16, f32>,
    gen_counter: Arc<std::sync::atomic::AtomicU64>,
}

impl DecoderPool {
    pub fn new(mailbox: FrameMailbox, egui_ctx: egui::Context) -> Self {
        Self {
            mailbox,
            egui_ctx,
            pipes: HashMap::new(),
            waiting_keyframe: HashMap::new(),
            mjpeg_decode_ms: HashMap::new(),
            gen_counter: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        }
    }

    /// Decode a single VDFR frame payload. Returns `Err(reason)` if H.264/HEVC
    /// ffmpeg pipe cannot be started so caller can fall back to MJPEG.
    pub fn decode_frame(
        &mut self,
        header: BinaryFrameHeader,
        payload: &[u8],
    ) -> Result<(), String> {
        if header.width == 0
            || header.height == 0
            || header.width > MAX_DECODE_WIDTH
            || header.height > MAX_DECODE_HEIGHT
            || payload.is_empty()
        {
            return Ok(());
        }

        match header.codec {
            VideoCodec::Mjpeg => {
                // Drop any old ffmpeg pipe for this monitor if codec switched to MJPEG.
                self.pipes.remove(&header.monitor_id);
                self.waiting_keyframe.remove(&header.monitor_id);
                let dec_start = Instant::now();
                match decode_mjpeg_to_color_image(payload) {
                    Ok(image) => {
                        let sample_ms = dec_start.elapsed().as_secs_f32() * 1000.0;
                        let ema = self
                            .mjpeg_decode_ms
                            .entry(header.monitor_id)
                            .and_modify(|prev| *prev = *prev * 0.7 + sample_ms * 0.3)
                            .or_insert(sample_ms);
                        let decode_ms = *ema;
                        let generation = self
                            .gen_counter
                            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                            + 1;
                        if let Ok(mut map) = self.mailbox.lock() {
                            map.insert(
                                header.monitor_id,
                                DecodedFrame {
                                    generation,
                                    decode_ms,
                                    image,
                                },
                            );
                        }
                        self.egui_ctx.request_repaint();
                    }
                    Err(e) => {
                        debug!("MJPEG decode skipped frame: {e}");
                    }
                }
                Ok(())
            }
            VideoCodec::H264 | VideoCodec::Hevc | VideoCodec::HevcHdr10 => {
                if !has_ffmpeg() {
                    return Err("本机未检测到 ffmpeg，自动切换至纯 Rust MJPEG 解码".into());
                }

                let need_respawn = match self.pipes.get(&header.monitor_id) {
                    Some(p) => {
                        p.codec != header.codec
                            || p.width != header.width
                            || p.height != header.height
                            || p.dead.load(std::sync::atomic::Ordering::Relaxed)
                    }
                    None => true,
                };

                if need_respawn {
                    self.pipes.remove(&header.monitor_id);
                    if !header.is_keyframe {
                        self.waiting_keyframe.insert(header.monitor_id, true);
                        return Ok(());
                    }
                    match FfmpegPipeDecoder::spawn(
                        header.monitor_id,
                        header.codec,
                        header.width,
                        header.height,
                        Arc::clone(&self.mailbox),
                        self.egui_ctx.clone(),
                        Arc::clone(&self.gen_counter),
                    ) {
                        Ok(pipe) => {
                            self.pipes.insert(header.monitor_id, pipe);
                            self.waiting_keyframe.insert(header.monitor_id, false);
                        }
                        Err(e) => {
                            warn!("failed to spawn ffmpeg decoder: {e}");
                            return Err(format!("ffmpeg 解码进程启动失败 ({e})，自动切换 MJPEG"));
                        }
                    }
                }

                if let Some(pipe) = self.pipes.get_mut(&header.monitor_id) {
                    if !pipe.write_packet(payload) {
                        self.pipes.remove(&header.monitor_id);
                        self.waiting_keyframe.insert(header.monitor_id, true);
                    }
                }
                Ok(())
            }
        }
    }

    pub fn remove_monitor(&mut self, monitor_id: u16) {
        self.pipes.remove(&monitor_id);
        self.waiting_keyframe.remove(&monitor_id);
        self.mjpeg_decode_ms.remove(&monitor_id);
        if let Ok(mut map) = self.mailbox.lock() {
            map.remove(&monitor_id);
        }
    }
}

pub fn decode_mjpeg_to_color_image(jpeg_bytes: &[u8]) -> anyhow::Result<ColorImage> {
    let mut decoder = jpeg_decoder::Decoder::new(jpeg_bytes);
    let pixels = decoder.decode()?;
    let info = decoder
        .info()
        .ok_or_else(|| anyhow::anyhow!("missing JPEG metadata"))?;
    let w = info.width as usize;
    let h = info.height as usize;

    match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => Ok(ColorImage::from_rgb([w, h], &pixels)),
        jpeg_decoder::PixelFormat::L8 => {
            let mut rgb = Vec::with_capacity(w * h * 3);
            for g in pixels {
                rgb.push(g);
                rgb.push(g);
                rgb.push(g);
            }
            Ok(ColorImage::from_rgb([w, h], &rgb))
        }
        jpeg_decoder::PixelFormat::CMYK32 => {
            let mut rgb = Vec::with_capacity(w * h * 3);
            for chunk in pixels.chunks_exact(4) {
                let c = chunk[0] as f32 / 255.0;
                let m = chunk[1] as f32 / 255.0;
                let y = chunk[2] as f32 / 255.0;
                let k = chunk[3] as f32 / 255.0;
                rgb.push(((1.0 - c) * (1.0 - k) * 255.0) as u8);
                rgb.push(((1.0 - m) * (1.0 - k) * 255.0) as u8);
                rgb.push(((1.0 - y) * (1.0 - k) * 255.0) as u8);
            }
            Ok(ColorImage::from_rgb([w, h], &rgb))
        }
        other => anyhow::bail!("unsupported JPEG pixel format: {other:?}"),
    }
}
