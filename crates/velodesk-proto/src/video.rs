use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MonitorInfo {
    pub id: u16,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
    pub scale: f32,
    pub is_primary: bool,
    pub hdr_capable: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum VideoCodec {
    H264,
    Hevc,
    HevcHdr10,
    Mjpeg,
}

impl VideoCodec {
    pub fn to_wire_byte(self) -> u8 {
        match self {
            VideoCodec::H264 => 0,
            VideoCodec::Hevc => 1,
            VideoCodec::HevcHdr10 => 2,
            VideoCodec::Mjpeg => 3,
        }
    }

    pub fn from_wire_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(VideoCodec::H264),
            1 => Some(VideoCodec::Hevc),
            2 => Some(VideoCodec::HevcHdr10),
            3 => Some(VideoCodec::Mjpeg),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CompressionMode {
    /// H.264 ultra-low-latency CBR for LAN/Tailscale high-FPS streaming.
    #[default]
    LowLatency,
    /// HEVC / H.265 hardware VBR/CBR for ~40% bandwidth savings on 4G/5G and weak networks.
    HighEfficiency,
    /// H.264 High profile + spatial AQ for crisp IDE, terminal, and office text.
    CrispText,
    /// Pure-Rust SIMD MJPEG zero-dependency compatibility fallback.
    CompatMjpeg,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StreamProfilePreset {
    WeakNet,
    Balanced,
    DormLan,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StreamConfig {
    pub monitor_id: u16,
    pub target_width: u32,
    pub target_height: u32,
    pub fps: u32,
    pub bitrate_kbps: u32,
    pub codec: VideoCodec,
    pub hdr: bool,
    #[serde(default)]
    pub window_id: Option<u64>,
    #[serde(default)]
    pub compression: CompressionMode,
}

impl StreamConfig {
    pub fn sanitized(mut self, monitor: Option<&MonitorInfo>) -> Self {
        let max_w = monitor.map(|m| m.width).unwrap_or(3840).clamp(320, 7680);
        let max_h = monitor.map(|m| m.height).unwrap_or(2160).clamp(240, 4320);
        let w = if self.target_width == 0 {
            max_w
        } else {
            self.target_width.clamp(320, 7680)
        };
        let h = if self.target_height == 0 {
            max_h
        } else {
            self.target_height.clamp(240, 4320)
        };
        // H.264 / HEVC hardware encoders require even dimensions.
        self.target_width = (w / 2) * 2;
        self.target_height = (h / 2) * 2;
        self.fps = self.fps.clamp(5, 240);
        self.bitrate_kbps = self.bitrate_kbps.clamp(250, 120_000);
        if self.hdr && matches!(self.codec, VideoCodec::Hevc) {
            self.codec = VideoCodec::HevcHdr10;
        }
        self
    }
}
