use crate::capture::RawFrame;
use anyhow::{Context, Result};
use jpeg_encoder::{ColorType, Encoder as JpegEncoder};
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::OnceLock;
use std::thread::JoinHandle;
use std::time::Instant;
use tracing::{debug, warn};
use velodesk_proto::{BinaryFrameHeader, CompressionMode, StreamConfig, VideoCodec};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct EncodedFrame {
    pub header: BinaryFrameHeader,
    pub payload: Vec<u8>,
    pub encode_ms: f32,
    pub encoder_name: String,
}

static PROBED_ENCODERS: OnceLock<Vec<String>> = OnceLock::new();
static FFMPEG_BIN: OnceLock<std::ffi::OsString> = OnceLock::new();

fn resolve_ffmpeg_bin() -> &'static std::ffi::OsStr {
    FFMPEG_BIN
        .get_or_init(|| {
            if let Ok(env_path) = std::env::var("VELODESK_FFMPEG") {
                let trimmed = env_path.trim();
                if !trimmed.is_empty() && std::path::Path::new(trimmed).is_file() {
                    return std::ffi::OsString::from(trimmed);
                }
            }

            if let Ok(exe_path) = std::env::current_exe() {
                if let Some(dir) = exe_path.parent() {
                    let bin_name = if cfg!(windows) {
                        "ffmpeg.exe"
                    } else {
                        "ffmpeg"
                    };
                    let sibling = dir.join(bin_name);
                    if sibling.is_file() {
                        return sibling.into_os_string();
                    }
                }
            }

            #[cfg(windows)]
            {
                for candidate in [
                    r"C:\Program Files\VeloDesk\ffmpeg.exe",
                    r"C:\ProgramData\VeloDesk\ffmpeg.exe",
                ] {
                    let p = std::path::Path::new(candidate);
                    if p.is_file() {
                        return p.as_os_str().to_os_string();
                    }
                }
            }

            std::ffi::OsString::from("ffmpeg")
        })
        .as_os_str()
}

fn new_ffmpeg_cmd() -> Command {
    let mut cmd = Command::new(resolve_ffmpeg_bin());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Probe hardware and software encoders actually usable on this machine.
/// Always includes `"mjpeg-rust"`.
pub fn probe_available_encoders() -> Vec<String> {
    PROBED_ENCODERS
        .get_or_init(|| {
            let mut available = Vec::new();
            let listed = new_ffmpeg_cmd()
                .args(["-hide_banner", "-encoders"])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .output();

            if let Ok(out) = listed {
                if out.status.success() {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let candidates = [
                        "h264_nvenc",
                        "hevc_nvenc",
                        "h264_qsv",
                        "hevc_qsv",
                        "h264_amf",
                        "hevc_amf",
                        "h264_vaapi",
                        "hevc_vaapi",
                        "libx264",
                        "libx265",
                    ];
                    for enc in candidates {
                        if stdout.contains(enc) && test_ffmpeg_encoder(enc) {
                            available.push(enc.to_string());
                        }
                    }
                }
            }
            available.push("mjpeg-rust".to_string());
            available
        })
        .clone()
}

fn test_ffmpeg_encoder(encoder: &str) -> bool {
    let mut cmd = new_ffmpeg_cmd();
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "lavfi",
        "-i",
        "color=c=black:s=256x256:r=30",
        "-frames:v",
        "1",
        "-pix_fmt",
        "yuv420p",
        "-c:v",
        encoder,
        "-f",
        "null",
        "-",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());

    match cmd.status() {
        Ok(status) => status.success(),
        Err(_) => false,
    }
}

const H264_ENCODER_ORDER: &[&str] = &[
    "h264_nvenc",
    "h264_qsv",
    "h264_amf",
    "h264_vaapi",
    "libx264",
];

const HEVC_ENCODER_ORDER_LOW_LATENCY: &[&str] = &[
    "hevc_nvenc",
    "hevc_qsv",
    "hevc_amf",
    "hevc_vaapi",
    "libx265",
];

const HEVC_ENCODER_ORDER_HIGH_EFFICIENCY: &[&str] = &[
    "hevc_nvenc",
    "hevc_amf",
    "hevc_qsv",
    "hevc_vaapi",
    "libx265",
];

fn first_available<'a>(candidates: &[&'a str], available: &[String]) -> Option<&'a str> {
    candidates
        .iter()
        .copied()
        .find(|cand| available.iter().any(|e| e == cand))
}

pub fn actual_codec_for_encoder(encoder: &str, config: &StreamConfig) -> VideoCodec {
    if encoder.starts_with("hevc_") || encoder == "libx265" {
        if config.hdr || matches!(config.codec, VideoCodec::HevcHdr10) {
            VideoCodec::HevcHdr10
        } else {
            VideoCodec::Hevc
        }
    } else if encoder.starts_with("h264_") || encoder == "libx264" {
        VideoCodec::H264
    } else {
        VideoCodec::Mjpeg
    }
}

pub fn pick_best_ffmpeg_encoder(codec: VideoCodec, available: &[String]) -> Option<String> {
    let order: &[&str] = match codec {
        VideoCodec::H264 => H264_ENCODER_ORDER,
        VideoCodec::Hevc | VideoCodec::HevcHdr10 => HEVC_ENCODER_ORDER_LOW_LATENCY,
        VideoCodec::Mjpeg => return None,
    };

    first_available(order, available).map(str::to_string)
}

pub fn pick_encoder_for_config(
    config: &StreamConfig,
    available: &[String],
) -> Option<(String, VideoCodec)> {
    if config.compression == CompressionMode::CompatMjpeg || config.codec == VideoCodec::Mjpeg {
        return None;
    }

    let chosen = match config.compression {
        CompressionMode::CompatMjpeg => return None,
        CompressionMode::HighEfficiency => {
            first_available(HEVC_ENCODER_ORDER_HIGH_EFFICIENCY, available)
                .or_else(|| first_available(H264_ENCODER_ORDER, available))
        }
        CompressionMode::CrispText => first_available(H264_ENCODER_ORDER, available),
        CompressionMode::LowLatency => {
            if matches!(config.codec, VideoCodec::Hevc | VideoCodec::HevcHdr10) {
                first_available(HEVC_ENCODER_ORDER_LOW_LATENCY, available)
                    .or_else(|| first_available(H264_ENCODER_ORDER, available))
            } else {
                first_available(H264_ENCODER_ORDER, available)
            }
        }
    };

    chosen.map(|enc| (enc.to_string(), actual_codec_for_encoder(enc, config)))
}

/// Fast BGRA -> RGB24 downscaler (nearest/box-friendly) into reusable buffer.
pub fn scale_bgra_to_rgb(
    bgra: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
    out_rgb: &mut Vec<u8>,
) {
    let expected = (src_w as usize) * (src_h as usize) * 4;
    if bgra.len() < expected || src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        out_rgb.clear();
        return;
    }

    let out_len = (dst_w as usize) * (dst_h as usize) * 3;
    out_rgb.resize(out_len, 0);

    if src_w == dst_w && src_h == dst_h {
        for (px, dst) in bgra.chunks_exact(4).zip(out_rgb.chunks_exact_mut(3)) {
            dst[0] = px[2]; // R
            dst[1] = px[1]; // G
            dst[2] = px[0]; // B
        }
        return;
    }

    let x_ratio = ((src_w as u64) << 16) / (dst_w as u64);
    let y_ratio = ((src_h as u64) << 16) / (dst_h as u64);
    let src_stride = (src_w as usize) * 4;
    let dst_stride = (dst_w as usize) * 3;

    for y in 0..dst_h as usize {
        let sy = (((y as u64) * y_ratio) >> 16) as usize;
        let src_row = &bgra[sy * src_stride..(sy + 1) * src_stride];
        let dst_row = &mut out_rgb[y * dst_stride..(y + 1) * dst_stride];
        for x in 0..dst_w as usize {
            let sx = (((x as u64) * x_ratio) >> 16) as usize;
            let si = sx * 4;
            let di = x * 3;
            dst_row[di] = src_row[si + 2];
            dst_row[di + 1] = src_row[si + 1];
            dst_row[di + 2] = src_row[si];
        }
    }
}

pub struct MjpegRustEncoder {
    config: StreamConfig,
    quality: u8,
    rgb_buf: Vec<u8>,
    jpeg_buf: Vec<u8>,
}

impl MjpegRustEncoder {
    pub fn new(config: StreamConfig) -> Self {
        Self {
            config,
            quality: 75,
            rgb_buf: Vec::new(),
            jpeg_buf: Vec::with_capacity(256 * 1024),
        }
    }

    pub fn encoder_name(&self) -> String {
        format!("mjpeg-rust(q{})", self.quality)
    }

    pub fn update_config(&mut self, config: StreamConfig) {
        self.config = config;
    }

    pub fn encode(&mut self, raw: &RawFrame) -> Result<EncodedFrame> {
        let t0 = Instant::now();
        let w = self.config.target_width.min(u16::MAX as u32);
        let h = self.config.target_height.min(u16::MAX as u32);
        scale_bgra_to_rgb(&raw.bgra, raw.width, raw.height, w, h, &mut self.rgb_buf);

        self.jpeg_buf.clear();
        let enc = JpegEncoder::new(&mut self.jpeg_buf, self.quality);
        enc.encode(&self.rgb_buf, w as u16, h as u16, ColorType::Rgb)
            .context("jpeg encode failed")?;

        // Adaptive quality loop toward target bitrate
        let target_bytes = ((self.config.bitrate_kbps as f64) * 1000.0 / 8.0)
            / (self.config.fps.max(1) as f64);
        let actual_bytes = self.jpeg_buf.len() as f64;
        if actual_bytes > target_bytes * 1.18 && self.quality > 18 {
            self.quality = self.quality.saturating_sub(4).max(18);
        } else if actual_bytes < target_bytes * 0.78 && self.quality < 92 {
            self.quality = (self.quality + 2).min(92);
        }

        let encode_ms = t0.elapsed().as_secs_f32() * 1000.0;
        Ok(EncodedFrame {
            header: BinaryFrameHeader {
                codec: VideoCodec::Mjpeg,
                is_keyframe: true,
                is_hdr: false,
                monitor_id: raw.monitor_id,
                width: w,
                height: h,
                timestamp_us: raw.timestamp_us,
            },
            payload: self.jpeg_buf.clone(),
            encode_ms,
            encoder_name: format!("mjpeg-rust(q{})", self.quality),
        })
    }
}

/// Parses Annex-B H.264 or HEVC byte streams into complete Access Units (frames),
/// guaranteeing that keyframe Access Units always start with VPS/SPS/PPS parameter sets.
pub struct AnnexBParser {
    is_hevc: bool,
    buf: Vec<u8>,
    current_au: Vec<u8>,
    has_vcl_in_au: bool,
    au_is_keyframe: bool,
    vps: Option<Vec<u8>>,
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
}

impl AnnexBParser {
    pub fn new(is_hevc: bool) -> Self {
        Self {
            is_hevc,
            buf: Vec::with_capacity(512 * 1024),
            current_au: Vec::with_capacity(256 * 1024),
            has_vcl_in_au: false,
            au_is_keyframe: false,
            vps: None,
            sps: None,
            pps: None,
        }
    }

    pub fn push(&mut self, data: &[u8]) -> Vec<(Vec<u8>, bool)> {
        self.buf.extend_from_slice(data);
        let mut out = Vec::new();
        self.drain_complete_nals(&mut out);
        if self.buf.len() > 16 * 1024 * 1024 {
            self.buf.clear();
        }
        out
    }

    pub fn flush(&mut self) -> Option<(Vec<u8>, bool)> {
        if !self.buf.is_empty() {
            let nal = std::mem::take(&mut self.buf);
            let mut out = Vec::new();
            self.process_nal(&nal, &mut out);
            if !out.is_empty() {
                return out.into_iter().next();
            }
        }
        self.finish_au()
    }

    fn find_start_code(slice: &[u8], from: usize) -> Option<(usize, usize)> {
        if slice.len() < from + 3 {
            return None;
        }
        let mut i = from;
        while i + 2 < slice.len() {
            if slice[i] == 0 && slice[i + 1] == 0 {
                if slice[i + 2] == 1 {
                    return Some((i, 3));
                }
                if i + 3 < slice.len() && slice[i + 2] == 0 && slice[i + 3] == 1 {
                    return Some((i, 4));
                }
            }
            i += 1;
        }
        None
    }

    fn drain_complete_nals(&mut self, out: &mut Vec<(Vec<u8>, bool)>) {
        let Some((first_pos, first_sc_len)) = Self::find_start_code(&self.buf, 0) else {
            return;
        };
        let mut cursor = first_pos;
        let mut sc_len = first_sc_len;

        while let Some((next_pos, next_sc_len)) = Self::find_start_code(&self.buf, cursor + sc_len) {
            let nal_with_sc = self.buf[cursor..next_pos].to_vec();
            self.process_nal(&nal_with_sc, out);
            cursor = next_pos;
            sc_len = next_sc_len;
        }

        if cursor > 0 {
            self.buf.drain(0..cursor);
        }
    }

    fn nal_header_offset(nal_with_sc: &[u8]) -> Option<usize> {
        if nal_with_sc.len() >= 4 && nal_with_sc[0..4] == [0, 0, 0, 1] {
            Some(4)
        } else if nal_with_sc.len() >= 3 && nal_with_sc[0..3] == [0, 0, 1] {
            Some(3)
        } else {
            None
        }
    }

    fn process_nal(&mut self, nal_with_sc: &[u8], out: &mut Vec<(Vec<u8>, bool)>) {
        let Some(hdr_idx) = Self::nal_header_offset(nal_with_sc) else {
            return;
        };
        if hdr_idx >= nal_with_sc.len() {
            return;
        }

        if self.is_hevc {
            let nal_type = (nal_with_sc[hdr_idx] >> 1) & 0x3F;
            match nal_type {
                35 => {
                    // AUD
                    if let Some(au) = self.finish_au() {
                        out.push(au);
                    }
                    self.current_au.extend_from_slice(nal_with_sc);
                }
                32 => {
                    if self.has_vcl_in_au {
                        if let Some(au) = self.finish_au() {
                            out.push(au);
                        }
                    }
                    self.vps = Some(nal_with_sc.to_vec());
                    self.current_au.extend_from_slice(nal_with_sc);
                }
                33 => {
                    if self.has_vcl_in_au {
                        if let Some(au) = self.finish_au() {
                            out.push(au);
                        }
                    }
                    self.sps = Some(nal_with_sc.to_vec());
                    self.current_au.extend_from_slice(nal_with_sc);
                }
                34 => {
                    if self.has_vcl_in_au {
                        if let Some(au) = self.finish_au() {
                            out.push(au);
                        }
                    }
                    self.pps = Some(nal_with_sc.to_vec());
                    self.current_au.extend_from_slice(nal_with_sc);
                }
                0..=31 => {
                    // VCL slice
                    let first_slice_in_pic = nal_with_sc
                        .get(hdr_idx + 2)
                        .map(|b| (b & 0x80) != 0)
                        .unwrap_or(false);
                    if self.has_vcl_in_au && first_slice_in_pic {
                        if let Some(au) = self.finish_au() {
                            out.push(au);
                        }
                    }
                    self.has_vcl_in_au = true;
                    if (16..=21).contains(&nal_type) {
                        self.au_is_keyframe = true;
                    }
                    self.current_au.extend_from_slice(nal_with_sc);
                }
                _ => {
                    self.current_au.extend_from_slice(nal_with_sc);
                }
            }
        } else {
            let nal_type = nal_with_sc[hdr_idx] & 0x1F;
            match nal_type {
                9 => {
                    // AUD
                    if let Some(au) = self.finish_au() {
                        out.push(au);
                    }
                    self.current_au.extend_from_slice(nal_with_sc);
                }
                7 => {
                    if self.has_vcl_in_au {
                        if let Some(au) = self.finish_au() {
                            out.push(au);
                        }
                    }
                    self.sps = Some(nal_with_sc.to_vec());
                    self.current_au.extend_from_slice(nal_with_sc);
                }
                8 => {
                    if self.has_vcl_in_au {
                        if let Some(au) = self.finish_au() {
                            out.push(au);
                        }
                    }
                    self.pps = Some(nal_with_sc.to_vec());
                    self.current_au.extend_from_slice(nal_with_sc);
                }
                1..=5 => {
                    let first_mb_is_zero = nal_with_sc
                        .get(hdr_idx + 1)
                        .map(|b| (b & 0x80) != 0)
                        .unwrap_or(false);
                    if self.has_vcl_in_au && first_mb_is_zero {
                        if let Some(au) = self.finish_au() {
                            out.push(au);
                        }
                    }
                    self.has_vcl_in_au = true;
                    if nal_type == 5 {
                        self.au_is_keyframe = true;
                    }
                    self.current_au.extend_from_slice(nal_with_sc);
                }
                _ => {
                    self.current_au.extend_from_slice(nal_with_sc);
                }
            }
        }
    }

    fn finish_au(&mut self) -> Option<(Vec<u8>, bool)> {
        if !self.has_vcl_in_au || self.current_au.is_empty() {
            return None;
        }
        let mut au = std::mem::take(&mut self.current_au);
        let is_key = self.au_is_keyframe;
        self.has_vcl_in_au = false;
        self.au_is_keyframe = false;

        if is_key {
            // Ensure parameter sets precede keyframe VCL for WebCodecs VideoDecoder
            let mut prefix = Vec::new();
            if self.is_hevc {
                if let Some(vps) = &self.vps {
                    if !contains_subslice(&au, vps) {
                        prefix.extend_from_slice(vps);
                    }
                }
            }
            if let Some(sps) = &self.sps {
                if !contains_subslice(&au, sps) {
                    prefix.extend_from_slice(sps);
                }
            }
            if let Some(pps) = &self.pps {
                if !contains_subslice(&au, pps) {
                    prefix.extend_from_slice(pps);
                }
            }
            if !prefix.is_empty() {
                prefix.extend_from_slice(&au);
                au = prefix;
            }
        }

        Some((au, is_key))
    }
}

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

pub struct FfmpegVideoEncoder {
    config: StreamConfig,
    actual_codec: VideoCodec,
    src_width: u32,
    src_height: u32,
    encoder_name: String,
    child: Child,
    stdin: Option<ChildStdin>,
    rx: Receiver<(Vec<u8>, bool)>,
    reader_handle: Option<JoinHandle<()>>,
    last_ts_us: u64,
}

impl FfmpegVideoEncoder {
    pub fn new(
        config: StreamConfig,
        src_width: u32,
        src_height: u32,
        encoder_name: String,
    ) -> Result<Self> {
        let actual_codec = actual_codec_for_encoder(&encoder_name, &config);
        let is_hevc = matches!(actual_codec, VideoCodec::Hevc | VideoCodec::HevcHdr10);
        let is_hdr = is_hevc && (config.hdr || matches!(actual_codec, VideoCodec::HevcHdr10));
        let gop = (config.fps * 2).clamp(15, 240).to_string();
        let fps_str = config.fps.to_string();
        let src_size = format!("{src_width}x{src_height}");
        let bitrate_k = format!("{}k", config.bitrate_kbps);
        let maxrate_k = format!("{}k", (config.bitrate_kbps * 12) / 10);
        let bufsize_k = format!("{}k", (config.bitrate_kbps / 2).max(200));

        let vf = if is_hdr {
            format!(
                "scale={}:{}:flags=fast_bilinear,format=p010le",
                config.target_width, config.target_height
            )
        } else {
            format!(
                "scale={}:{}:flags=fast_bilinear,format=yuv420p",
                config.target_width, config.target_height
            )
        };

        let mut args: Vec<String> = vec![
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-fflags".into(),
            "nobuffer".into(),
            "-flags".into(),
            "low_delay".into(),
            "-f".into(),
            "rawvideo".into(),
            "-pix_fmt".into(),
            "bgra".into(),
            "-s".into(),
            src_size,
            "-r".into(),
            fps_str.clone(),
            "-i".into(),
            "pipe:0".into(),
            "-vf".into(),
            vf,
            "-c:v".into(),
            encoder_name.clone(),
            "-g".into(),
            gop,
            "-b:v".into(),
            bitrate_k,
            "-maxrate".into(),
            maxrate_k,
            "-bufsize".into(),
            bufsize_k,
        ];

        match encoder_name.as_str() {
            "h264_nvenc" | "hevc_nvenc" => {
                match config.compression {
                    CompressionMode::HighEfficiency => {
                        args.extend([
                            "-preset".into(),
                            "p3".into(),
                            "-tune".into(),
                            "ull".into(),
                            "-rc".into(),
                            "vbr".into(),
                            "-cq".into(),
                            "26".into(),
                        ]);
                    }
                    CompressionMode::CrispText if encoder_name == "h264_nvenc" => {
                        args.extend([
                            "-profile:v".into(),
                            "high".into(),
                            "-preset".into(),
                            "p3".into(),
                            "-tune".into(),
                            "ll".into(),
                            "-rc".into(),
                            "cbr".into(),
                            "-spatial-aq".into(),
                            "1".into(),
                            "-aq-strength".into(),
                            "8".into(),
                        ]);
                    }
                    _ => {
                        args.extend([
                            "-preset".into(),
                            "p1".into(),
                            "-tune".into(),
                            "ull".into(),
                            "-rc".into(),
                            "cbr".into(),
                            "-zerolatency".into(),
                            "1".into(),
                        ]);
                    }
                }
                args.extend([
                    "-bf".into(),
                    "0".into(),
                    "-rc-lookahead".into(),
                    "0".into(),
                    "-delay".into(),
                    "0".into(),
                    "-forced-idr".into(),
                    "1".into(),
                    "-aud".into(),
                    "1".into(),
                    "-bsf:v".into(),
                    "dump_extra=freq=keyframe".into(),
                    "-flush_packets".into(),
                    "1".into(),
                ]);
                if is_hdr && encoder_name == "hevc_nvenc" {
                    args.extend([
                        "-profile:v".into(),
                        "main10".into(),
                        "-color_primaries".into(),
                        "bt2020".into(),
                        "-color_trc".into(),
                        "smpte2084".into(),
                        "-colorspace".into(),
                        "bt2020nc".into(),
                    ]);
                }
            }
            "h264_qsv" | "hevc_qsv" => {
                if config.compression == CompressionMode::CrispText && encoder_name == "h264_qsv" {
                    args.extend(["-profile:v".into(), "high".into()]);
                }
                args.extend([
                    "-preset".into(),
                    "veryfast".into(),
                    "-bf".into(),
                    "0".into(),
                    "-aud".into(),
                    "1".into(),
                    "-flush_packets".into(),
                    "1".into(),
                ]);
            }
            "h264_amf" | "hevc_amf" => {
                if config.compression == CompressionMode::CrispText && encoder_name == "h264_amf" {
                    args.extend(["-profile:v".into(), "high".into()]);
                }
                args.extend([
                    "-usage".into(),
                    "ultralowlatency".into(),
                    "-bf".into(),
                    "0".into(),
                    "-aud".into(),
                    "1".into(),
                    "-flush_packets".into(),
                    "1".into(),
                ]);
            }
            "libx264" => {
                if config.compression == CompressionMode::CrispText {
                    args.extend([
                        "-profile:v".into(),
                        "high".into(),
                        "-preset".into(),
                        "veryfast".into(),
                        "-tune".into(),
                        "zerolatency".into(),
                        "-crf".into(),
                        "18".into(),
                    ]);
                } else {
                    args.extend([
                        "-preset".into(),
                        "ultrafast".into(),
                        "-tune".into(),
                        "zerolatency".into(),
                    ]);
                }
                args.extend([
                    "-bf".into(),
                    "0".into(),
                    "-flush_packets".into(),
                    "1".into(),
                    "-x264-params".into(),
                    "aud=1:repeat-headers=1:scenecut=0:bframes=0".into(),
                ]);
            }
            "libx265" => {
                args.extend([
                    "-preset".into(),
                    "ultrafast".into(),
                    "-tune".into(),
                    "zerolatency".into(),
                    "-bf".into(),
                    "0".into(),
                    "-flush_packets".into(),
                    "1".into(),
                    "-x265-params".into(),
                    "aud=1:repeat-headers=1:bframes=0".into(),
                ]);
            }
            _ => {}
        }

        let out_fmt = if is_hevc { "hevc" } else { "h264" };
        args.extend(["-f".into(), out_fmt.into(), "pipe:1".into()]);

        debug!("spawning ffmpeg encoder: {:?}", args);

        let mut child = new_ffmpeg_cmd()
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("failed to spawn ffmpeg ({encoder_name})"))?;

        let stdin = child.stdin.take();
        let mut stdout = child.stdout.take().context("missing ffmpeg stdout")?;
        if let Some(mut stderr) = child.stderr.take() {
            let name = encoder_name.clone();
            std::thread::spawn(move || {
                let mut err_buf = String::new();
                let _ = stderr.read_to_string(&mut err_buf);
                if !err_buf.trim().is_empty() {
                    warn!("ffmpeg [{name}] stderr: {}", err_buf.trim());
                }
            });
        }

        let (tx, rx) = mpsc::sync_channel::<(Vec<u8>, bool)>(8);
        let reader_handle = std::thread::spawn(move || {
            let mut parser = AnnexBParser::new(is_hevc);
            let mut buf = [0u8; 64 * 1024];
            loop {
                match stdout.read(&mut buf) {
                    Ok(0) => {
                        if let Some(au) = parser.flush() {
                            let _ = tx.try_send(au);
                        }
                        break;
                    }
                    Ok(n) => {
                        for au in parser.push(&buf[..n]) {
                            if tx.try_send(au).is_err() {
                                // Drop if consumer lags
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(Self {
            config,
            actual_codec,
            src_width,
            src_height,
            encoder_name,
            child,
            stdin,
            rx,
            reader_handle: Some(reader_handle),
            last_ts_us: 0,
        })
    }

    pub fn actual_codec(&self) -> VideoCodec {
        self.actual_codec
    }

    pub fn encoder_name(&self) -> &str {
        &self.encoder_name
    }

    pub fn encode(&mut self, raw: &RawFrame) -> Result<Vec<EncodedFrame>> {
        let t0 = Instant::now();
        self.last_ts_us = raw.timestamp_us;

        let expected = (self.src_width as usize) * (self.src_height as usize) * 4;
        if raw.bgra.len() < expected {
            anyhow::bail!("raw frame smaller than expected");
        }

        if let Some(stdin) = self.stdin.as_mut() {
            stdin.write_all(&raw.bgra[..expected])?;
            stdin.flush()?;
        } else {
            anyhow::bail!("ffmpeg stdin closed");
        }

        let mut out = Vec::new();
        // Wait briefly for FFmpeg to emit the freshly encoded AU on this same tick
        if let Ok((payload, is_key)) = self.rx.recv_timeout(std::time::Duration::from_millis(8)) {
            out.push(self.wrap_au(payload, is_key, t0));
        }
        while let Ok((payload, is_key)) = self.rx.try_recv() {
            out.push(self.wrap_au(payload, is_key, t0));
        }
        Ok(out)
    }

    fn wrap_au(&self, payload: Vec<u8>, is_keyframe: bool, t0: Instant) -> EncodedFrame {
        let is_hevc = matches!(self.actual_codec, VideoCodec::Hevc | VideoCodec::HevcHdr10);
        EncodedFrame {
            header: BinaryFrameHeader {
                codec: self.actual_codec,
                is_keyframe,
                is_hdr: is_hevc
                    && (self.config.hdr || matches!(self.actual_codec, VideoCodec::HevcHdr10)),
                monitor_id: self.config.monitor_id,
                width: self.config.target_width,
                height: self.config.target_height,
                timestamp_us: self.last_ts_us,
            },
            payload,
            encode_ms: t0.elapsed().as_secs_f32() * 1000.0,
            encoder_name: self.encoder_name.clone(),
        }
    }
}

impl Drop for FfmpegVideoEncoder {
    fn drop(&mut self) {
        self.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(handle) = self.reader_handle.take() {
            let _ = handle.join();
        }
    }
}

enum ActiveBackend {
    Ffmpeg(FfmpegVideoEncoder),
    Mjpeg(MjpegRustEncoder),
}

pub struct UnifiedEncoder {
    config: StreamConfig,
    available: Vec<String>,
    src_dims: (u32, u32),
    backend: ActiveBackend,
}

impl UnifiedEncoder {
    pub fn new(config: StreamConfig, src_width: u32, src_height: u32) -> Self {
        let available = probe_available_encoders();
        let backend = Self::build_backend(&config, src_width, src_height, &available);
        Self {
            config,
            available,
            src_dims: (src_width, src_height),
            backend,
        }
    }

    fn build_backend(
        config: &StreamConfig,
        src_w: u32,
        src_h: u32,
        available: &[String],
    ) -> ActiveBackend {
        if let Some((enc_name, actual_codec)) = pick_encoder_for_config(config, available) {
            let mut eff_cfg = config.clone();
            eff_cfg.codec = actual_codec;
            match FfmpegVideoEncoder::new(eff_cfg, src_w, src_h, enc_name.clone()) {
                Ok(ff) => return ActiveBackend::Ffmpeg(ff),
                Err(e) => {
                    warn!("failed to start ffmpeg ({enc_name}), falling back to MJPEG: {e}");
                }
            }
        }
        let mut mj_cfg = config.clone();
        mj_cfg.codec = VideoCodec::Mjpeg;
        mj_cfg.hdr = false;
        ActiveBackend::Mjpeg(MjpegRustEncoder::new(mj_cfg))
    }

    pub fn update_config(&mut self, new_config: StreamConfig) {
        if new_config == self.config {
            return;
        }
        let wants_mjpeg = new_config.codec == VideoCodec::Mjpeg
            || new_config.compression == CompressionMode::CompatMjpeg;
        let same_mjpeg = matches!(self.backend, ActiveBackend::Mjpeg(_)) && wants_mjpeg;
        self.config = new_config.clone();
        if same_mjpeg {
            if let ActiveBackend::Mjpeg(ref mut mj) = self.backend {
                mj.update_config(new_config);
            }
        } else {
            self.backend = Self::build_backend(
                &self.config,
                self.src_dims.0,
                self.src_dims.1,
                &self.available,
            );
        }
    }

    pub fn is_pipelined(&self) -> bool {
        matches!(self.backend, ActiveBackend::Ffmpeg(_))
    }

    pub fn actual_codec(&self) -> VideoCodec {
        match &self.backend {
            ActiveBackend::Ffmpeg(ff) => ff.actual_codec(),
            ActiveBackend::Mjpeg(_) => VideoCodec::Mjpeg,
        }
    }

    pub fn encoder_name(&self) -> String {
        match &self.backend {
            ActiveBackend::Ffmpeg(ff) => ff.encoder_name().to_string(),
            ActiveBackend::Mjpeg(mj) => mj.encoder_name(),
        }
    }

    pub fn src_dims(&self) -> (u32, u32) {
        self.src_dims
    }

    pub fn encode(&mut self, raw: &RawFrame) -> Result<Vec<EncodedFrame>> {
        if (raw.width, raw.height) != self.src_dims && raw.width > 0 && raw.height > 0 {
            self.src_dims = (raw.width, raw.height);
            self.backend = Self::build_backend(
                &self.config,
                raw.width,
                raw.height,
                &self.available,
            );
        }

        match &mut self.backend {
            ActiveBackend::Ffmpeg(ff) => match ff.encode(raw) {
                Ok(frames) => Ok(frames),
                Err(e) => {
                    warn!("ffmpeg encode failed ({e}), switching to MJPEG fallback");
                    let mut mj_cfg = self.config.clone();
                    mj_cfg.codec = VideoCodec::Mjpeg;
                    mj_cfg.hdr = false;
                    let mut mj = MjpegRustEncoder::new(mj_cfg);
                    let f = mj.encode(raw)?;
                    self.backend = ActiveBackend::Mjpeg(mj);
                    Ok(vec![f])
                }
            },
            ActiveBackend::Mjpeg(mj) => Ok(vec![mj.encode(raw)?]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annexb_parser_splits_h264_and_attaches_sps_pps_to_idr() {
        let mut parser = AnnexBParser::new(false);
        let aud = [0, 0, 0, 1, 0x09, 0x10];
        let sps = [0, 0, 0, 1, 0x67, 0x42, 0xE0, 0x1F];
        let pps = [0, 0, 0, 1, 0x68, 0xCE, 0x3C, 0x80];
        let idr = [0, 0, 0, 1, 0x65, 0x88, 0x84, 0x21];
        let p_frame = [0, 0, 0, 1, 0x41, 0x9A, 0x22, 0x11];

        let mut stream = Vec::new();
        stream.extend_from_slice(&aud);
        stream.extend_from_slice(&sps);
        stream.extend_from_slice(&pps);
        stream.extend_from_slice(&idr);
        stream.extend_from_slice(&aud);
        stream.extend_from_slice(&p_frame);
        stream.extend_from_slice(&aud);

        let mut aus = parser.push(&stream);
        if let Some(last) = parser.flush() {
            aus.push(last);
        }
        assert_eq!(aus.len(), 2);
        assert!(aus[0].1, "first AU must be keyframe");
        assert!(contains_subslice(&aus[0].0, &sps));
        assert!(contains_subslice(&aus[0].0, &pps));
        assert!(!aus[1].1, "second AU must be P-frame");
    }

    #[test]
    fn annexb_parser_reattaches_sps_pps_on_subsequent_idr_and_hevc() {
        // H.264: second IDR arrives without inline SPS/PPS; parser must prepend cached SPS+PPS.
        let mut h264 = AnnexBParser::new(false);
        let aud = [0, 0, 0, 1, 0x09, 0x10];
        let sps = [0, 0, 0, 1, 0x67, 0x64, 0x00, 0x33]; // High@5.1 (supports 2560x1600)
        let pps = [0, 0, 0, 1, 0x68, 0xCE, 0x3C, 0x80];
        let idr = [0, 0, 0, 1, 0x65, 0x88, 0x84, 0x21];
        let p_frame = [0, 0, 0, 1, 0x41, 0x9A, 0x22, 0x11];

        let mut h264_stream = Vec::new();
        h264_stream.extend_from_slice(&aud);
        h264_stream.extend_from_slice(&sps);
        h264_stream.extend_from_slice(&pps);
        h264_stream.extend_from_slice(&idr);
        h264_stream.extend_from_slice(&aud);
        h264_stream.extend_from_slice(&p_frame);
        h264_stream.extend_from_slice(&aud);
        h264_stream.extend_from_slice(&idr);

        let mut aus = h264.push(&h264_stream);
        if let Some(last) = h264.flush() {
            aus.push(last);
        }
        assert_eq!(aus.len(), 3);
        assert!(aus[0].1 && contains_subslice(&aus[0].0, &sps) && contains_subslice(&aus[0].0, &pps));
        assert!(!aus[1].1);
        assert!(aus[2].1, "second IDR must be marked keyframe");
        assert!(contains_subslice(&aus[2].0, &sps));
        assert!(contains_subslice(&aus[2].0, &pps));

        // HEVC: VPS (32), SPS (33), PPS (34), IDR_W_RADL (19), TRAIL_R (1), subsequent IDR_N_LP (20)
        let mut hevc = AnnexBParser::new(true);
        let h_aud = [0, 0, 0, 1, 35 << 1, 0x01, 0x50];
        let vps = [0, 0, 0, 1, 32 << 1, 0x01, 0x0C, 0x01];
        let h_sps = [0, 0, 0, 1, 33 << 1, 0x01, 0x01, 0x60];
        let h_pps = [0, 0, 0, 1, 34 << 1, 0x01, 0xC1, 0x73];
        let h_idr1 = [0, 0, 0, 1, 19 << 1, 0x01, 0xAF, 0x00];
        let h_p = [0, 0, 0, 1, 1 << 1, 0x01, 0xD0, 0x00];
        let h_idr2 = [0, 0, 0, 1, 20 << 1, 0x01, 0xAF, 0x01];

        let mut hevc_stream = Vec::new();
        hevc_stream.extend_from_slice(&h_aud);
        hevc_stream.extend_from_slice(&vps);
        hevc_stream.extend_from_slice(&h_sps);
        hevc_stream.extend_from_slice(&h_pps);
        hevc_stream.extend_from_slice(&h_idr1);
        hevc_stream.extend_from_slice(&h_aud);
        hevc_stream.extend_from_slice(&h_p);
        hevc_stream.extend_from_slice(&h_aud);
        hevc_stream.extend_from_slice(&h_idr2);

        let mut hevc_aus = hevc.push(&hevc_stream);
        if let Some(last) = hevc.flush() {
            hevc_aus.push(last);
        }
        assert_eq!(hevc_aus.len(), 3);
        assert!(hevc_aus[0].1);
        assert!(!hevc_aus[1].1);
        assert!(hevc_aus[2].1);
        assert!(contains_subslice(&hevc_aus[2].0, &vps));
        assert!(contains_subslice(&hevc_aus[2].0, &h_sps));
        assert!(contains_subslice(&hevc_aus[2].0, &h_pps));
    }

    #[test]
    fn mjpeg_encoder_scales_and_encodes_valid_jpeg() {
        let mut raw = RawFrame {
            monitor_id: 0,
            width: 640,
            height: 360,
            bgra: vec![128; 640 * 360 * 4],
            timestamp_us: 1000,
        };
        // Paint a gradient
        for y in 0..360 {
            for x in 0..640 {
                let idx = (y * 640 + x) * 4;
                raw.bgra[idx] = (x % 256) as u8;
                raw.bgra[idx + 1] = (y % 256) as u8;
                raw.bgra[idx + 2] = 200;
                raw.bgra[idx + 3] = 255;
            }
        }
        let cfg = StreamConfig {
            monitor_id: 0,
            target_width: 320,
            target_height: 180,
            fps: 30,
            bitrate_kbps: 1500,
            codec: VideoCodec::Mjpeg,
            hdr: false,
            window_id: None,
            compression: CompressionMode::CompatMjpeg,
        };
        let mut enc = MjpegRustEncoder::new(cfg);
        let frame = enc.encode(&raw).unwrap();
        assert_eq!(frame.header.width, 320);
        assert_eq!(frame.header.height, 180);
        assert_eq!(&frame.payload[0..2], &[0xFF, 0xD8]); // JPEG SOI
        assert_eq!(&frame.payload[frame.payload.len() - 2..], &[0xFF, 0xD9]); // JPEG EOI
    }

    #[test]
    fn compression_mode_selects_expected_encoder_and_actual_codec() {
        let full_avail = vec![
            "h264_nvenc".to_string(),
            "hevc_nvenc".to_string(),
            "h264_amf".to_string(),
            "hevc_amf".to_string(),
            "libx264".to_string(),
            "libx265".to_string(),
            "mjpeg-rust".to_string(),
        ];
        let h264_only = vec![
            "h264_nvenc".to_string(),
            "libx264".to_string(),
            "mjpeg-rust".to_string(),
        ];

        let base = StreamConfig {
            monitor_id: 0,
            target_width: 1920,
            target_height: 1080,
            fps: 60,
            bitrate_kbps: 8000,
            codec: VideoCodec::H264,
            hdr: false,
            window_id: None,
            compression: CompressionMode::LowLatency,
        };

        assert_eq!(
            pick_encoder_for_config(&base, &full_avail),
            Some(("h264_nvenc".into(), VideoCodec::H264))
        );

        let mut he = base.clone();
        he.compression = CompressionMode::HighEfficiency;
        assert_eq!(
            pick_encoder_for_config(&he, &full_avail),
            Some(("hevc_nvenc".into(), VideoCodec::Hevc))
        );
        // When HEVC encoders are unavailable, HighEfficiency falls back to H.264 and reports VideoCodec::H264!
        assert_eq!(
            pick_encoder_for_config(&he, &h264_only),
            Some(("h264_nvenc".into(), VideoCodec::H264))
        );

        let mut he_hdr = he.clone();
        he_hdr.hdr = true;
        assert_eq!(
            pick_encoder_for_config(&he_hdr, &full_avail),
            Some(("hevc_nvenc".into(), VideoCodec::HevcHdr10))
        );
        // If HDR was requested on HighEfficiency without HEVC, fallback is H264 (non-HDR10)
        assert_eq!(
            pick_encoder_for_config(&he_hdr, &h264_only),
            Some(("h264_nvenc".into(), VideoCodec::H264))
        );

        let mut crisp = base.clone();
        crisp.compression = CompressionMode::CrispText;
        assert_eq!(
            pick_encoder_for_config(&crisp, &full_avail),
            Some(("h264_nvenc".into(), VideoCodec::H264))
        );

        let mut mj = base;
        mj.compression = CompressionMode::CompatMjpeg;
        assert_eq!(pick_encoder_for_config(&mj, &full_avail), None);
    }
}
