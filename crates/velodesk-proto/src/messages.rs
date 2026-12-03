use serde::{Deserialize, Serialize};

pub use crate::input::{MacroStep, MouseButtonKind, SystemActionKind};
pub use crate::privacy::PrivacyConfig;
pub use crate::session::{ClientCapabilities, UnlockCapabilityStatus};
pub use crate::terminal::TerminalSize;
pub use crate::video::{
    CompressionMode, MonitorInfo, StreamConfig, StreamProfilePreset, VideoCodec,
};
pub use crate::window_isolate::{IsolateMode, WindowInfo};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlMessage {
    Auth {
        access_code: String,
        client_name: String,
        #[serde(default)]
        capabilities: ClientCapabilities,
    },
    AuthOk {
        host_id: String,
        host_name: String,
        os: String,
        monitors: Vec<MonitorInfo>,
        encoders: Vec<String>,
        privacy: PrivacyConfig,
        unlock_status: UnlockCapabilityStatus,
    },
    AuthError {
        reason: String,
    },
    SubscribeMonitor {
        config: StreamConfig,
    },
    UnsubscribeMonitor {
        monitor_id: u16,
    },
    UpdateStreamConfig {
        config: StreamConfig,
    },
    RequestKeyframe {
        monitor_id: u16,
    },
    MouseMove {
        monitor_id: u16,
        norm_x: f64,
        norm_y: f64,
        #[serde(default)]
        relative_dx: i32,
        #[serde(default)]
        relative_dy: i32,
        #[serde(default)]
        relative_mode: bool,
    },
    MouseButton {
        monitor_id: u16,
        button: MouseButtonKind,
        down: bool,
        norm_x: f64,
        norm_y: f64,
    },
    MouseWheel {
        monitor_id: u16,
        delta_x: f64,
        delta_y: f64,
    },
    KeyEvent {
        code: String,
        down: bool,
    },
    ShortcutCombo {
        keys: Vec<String>,
        hold_ms: u32,
    },
    MacroSequence {
        steps: Vec<MacroStep>,
    },
    TextInput {
        text: String,
    },
    SystemAction {
        action: SystemActionKind,
    },
    SetViewOnly {
        enabled: bool,
    },
    ViewOnlyStatus {
        enabled: bool,
    },
    TermOpen {
        term_id: String,
        cols: u16,
        rows: u16,
        #[serde(default)]
        shell: Option<String>,
    },
    TermInput {
        term_id: String,
        data: String,
    },
    TermResize {
        term_id: String,
        cols: u16,
        rows: u16,
    },
    TermClose {
        term_id: String,
    },
    TermOutput {
        term_id: String,
        data: String,
    },
    TermExit {
        term_id: String,
        code: i32,
    },
    ListWindows,
    WindowList {
        windows: Vec<WindowInfo>,
    },
    IsolateApp {
        window_id: u64,
        mode: IsolateMode,
    },
    RestoreApp {
        #[serde(default)]
        window_id: Option<u64>,
    },
    AppIsolationStatus {
        active_window_id: Option<u64>,
        window_title: Option<String>,
        mode: Option<IsolateMode>,
        stream_monitor_id: Option<u16>,
        note: Option<String>,
    },
    UpdatePrivacy {
        config: PrivacyConfig,
    },
    PrivacyStatus {
        active_curtain: bool,
        local_input_blocked: bool,
        config: PrivacyConfig,
        note: Option<String>,
    },
    ClipboardSync {
        text: String,
    },
    MonitorsChanged {
        monitors: Vec<MonitorInfo>,
    },
    Ping {
        seq: u64,
        client_ts_ms: u64,
    },
    Pong {
        seq: u64,
        client_ts_ms: u64,
        host_ts_ms: u64,
    },
    EncoderTelemetry {
        monitor_id: u16,
        actual_fps: f32,
        actual_kbps: u32,
        encode_ms: f32,
        encoder_name: String,
        width: u32,
        height: u32,
        codec: VideoCodec,
        #[serde(default)]
        target_fps: u32,
        #[serde(default)]
        target_kbps: u32,
        #[serde(default)]
        capture_ms: f32,
        #[serde(default)]
        dropped_frames: u32,
        #[serde(default)]
        loss_pct: f32,
        #[serde(default)]
        compression: CompressionMode,
        #[serde(default)]
        static_throttled: bool,
        #[serde(default)]
        src_width: u32,
        #[serde(default)]
        src_height: u32,
    },
    Error {
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_message_roundtrip() {
        let msg = ControlMessage::SubscribeMonitor {
            config: StreamConfig {
                monitor_id: 2,
                target_width: 1920,
                target_height: 1080,
                fps: 60,
                bitrate_kbps: 8000,
                codec: VideoCodec::H264,
                hdr: false,
                window_id: None,
                compression: CompressionMode::default(),
            },
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("\"type\":\"subscribe_monitor\""));
        let parsed: ControlMessage = serde_json::from_str(&json).unwrap();
        match parsed {
            ControlMessage::SubscribeMonitor { config } => {
                assert_eq!(config.monitor_id, 2);
                assert_eq!(config.bitrate_kbps, 8000);
                assert_eq!(config.window_id, None);
                assert_eq!(config.compression, CompressionMode::LowLatency);
            }
            _ => panic!("unexpected variant"),
        }
    }

    #[test]
    fn stream_config_window_id_defaults_when_omitted() {
        let legacy_json = r#"{
            "type": "subscribe_monitor",
            "config": {
                "monitor_id": 0,
                "target_width": 1280,
                "target_height": 720,
                "fps": 30,
                "bitrate_kbps": 3000,
                "codec": "mjpeg",
                "hdr": false
            }
        }"#;
        let parsed: ControlMessage = serde_json::from_str(legacy_json).unwrap();
        match parsed {
            ControlMessage::SubscribeMonitor { config } => {
                assert_eq!(config.window_id, None);
                assert_eq!(config.compression, CompressionMode::LowLatency);
            }
            _ => panic!("expected subscribe_monitor"),
        }
    }

    #[test]
    fn stream_config_sanitizes_even_dimensions() {
        let cfg = StreamConfig {
            monitor_id: 0,
            target_width: 1365,
            target_height: 767,
            fps: 300,
            bitrate_kbps: 10,
            codec: VideoCodec::Hevc,
            hdr: true,
            window_id: Some(42),
            compression: CompressionMode::HighEfficiency,
        }
        .sanitized(None);
        assert_eq!(cfg.target_width, 1364);
        assert_eq!(cfg.target_height, 766);
        assert_eq!(cfg.fps, 240);
        assert_eq!(cfg.bitrate_kbps, 250);
        assert_eq!(cfg.codec, VideoCodec::HevcHdr10);
        assert_eq!(cfg.window_id, Some(42));
    }

    #[test]
    fn view_only_and_terminal_and_isolate_roundtrip() {
        let messages = vec![
            ControlMessage::SetViewOnly { enabled: true },
            ControlMessage::ViewOnlyStatus { enabled: true },
            ControlMessage::TermOpen {
                term_id: "t1".into(),
                cols: 120,
                rows: 32,
                shell: None,
            },
            ControlMessage::TermInput {
                term_id: "t1".into(),
                data: "ls\n".into(),
            },
            ControlMessage::TermResize {
                term_id: "t1".into(),
                cols: 100,
                rows: 40,
            },
            ControlMessage::TermOutput {
                term_id: "t1".into(),
                data: "ok\r\n".into(),
            },
            ControlMessage::TermExit {
                term_id: "t1".into(),
                code: 0,
            },
            ControlMessage::TermClose {
                term_id: "t1".into(),
            },
            ControlMessage::ListWindows,
            ControlMessage::WindowList {
                windows: vec![WindowInfo {
                    id: 1001,
                    title: "Editor".into(),
                    process_name: "code.exe".into(),
                    x: 10,
                    y: 20,
                    width: 1280,
                    height: 720,
                    monitor_id: 0,
                    is_minimized: false,
                }],
            },
            ControlMessage::IsolateApp {
                window_id: 1001,
                mode: IsolateMode::MoveToMonitor {
                    monitor_id: 1,
                    fullscreen: true,
                },
            },
            ControlMessage::IsolateApp {
                window_id: 1001,
                mode: IsolateMode::DirectWindowCapture,
            },
            ControlMessage::RestoreApp {
                window_id: Some(1001),
            },
            ControlMessage::AppIsolationStatus {
                active_window_id: Some(1001),
                window_title: Some("Editor".into()),
                mode: Some(IsolateMode::DirectWindowCapture),
                stream_monitor_id: Some(0),
                note: Some("direct".into()),
            },
        ];

        for msg in messages {
            let json = serde_json::to_string(&msg).unwrap();
            let _decoded: ControlMessage = serde_json::from_str(&json).unwrap();
        }

        let move_json = serde_json::to_string(&ControlMessage::IsolateApp {
            window_id: 99,
            mode: IsolateMode::MoveToMonitor {
                monitor_id: 1,
                fullscreen: true,
            },
        })
        .unwrap();
        assert!(move_json.contains("\"type\":\"isolate_app\""));
        assert!(move_json.contains("\"kind\":\"move_to_monitor\""));

        let direct_json = serde_json::to_string(&ControlMessage::IsolateApp {
            window_id: 99,
            mode: IsolateMode::DirectWindowCapture,
        })
        .unwrap();
        assert!(direct_json.contains("\"kind\":\"direct_window_capture\""));
    }

    #[test]
    fn text_input_and_system_action_roundtrip() {
        let txt = ControlMessage::TextInput {
            text: "你好 VeloDesk!".into(),
        };
        let txt_json = serde_json::to_string(&txt).unwrap();
        assert!(txt_json.contains("\"type\":\"text_input\""));
        match serde_json::from_str::<ControlMessage>(&txt_json).unwrap() {
            ControlMessage::TextInput { text } => assert_eq!(text, "你好 VeloDesk!"),
            _ => panic!("expected text_input"),
        }

        let cases = [
            (SystemActionKind::LockDesktop, "lock_desktop"),
            (SystemActionKind::TaskManager, "task_manager"),
            (SystemActionKind::Reboot, "reboot"),
            (SystemActionKind::Shutdown, "shutdown"),
            (SystemActionKind::SendCad, "send_cad"),
        ];
        for (kind, expected_wire) in cases {
            let msg = ControlMessage::SystemAction { action: kind };
            let json = serde_json::to_string(&msg).unwrap();
            assert!(json.contains("\"type\":\"system_action\""));
            assert!(json.contains(&format!("\"action\":\"{expected_wire}\"")));
            match serde_json::from_str::<ControlMessage>(&json).unwrap() {
                ControlMessage::SystemAction { action } => assert_eq!(action, kind),
                _ => panic!("expected system_action"),
            }
        }
    }

    #[test]
    fn compression_mode_and_enriched_telemetry_roundtrip_and_defaults() {
        assert_eq!(CompressionMode::default(), CompressionMode::LowLatency);

        let modes = [
            (CompressionMode::LowLatency, "low_latency"),
            (CompressionMode::HighEfficiency, "high_efficiency"),
            (CompressionMode::CrispText, "crisp_text"),
            (CompressionMode::CompatMjpeg, "compat_mjpeg"),
        ];
        for (mode, expected) in modes {
            let json = serde_json::to_string(&mode).unwrap();
            assert_eq!(json, format!("\"{expected}\""));
            let decoded: CompressionMode = serde_json::from_str(&json).unwrap();
            assert_eq!(decoded, mode);
        }

        let full = ControlMessage::EncoderTelemetry {
            monitor_id: 1,
            actual_fps: 59.8,
            actual_kbps: 7420,
            encode_ms: 2.35,
            encoder_name: "hevc_nvenc".into(),
            width: 1920,
            height: 1080,
            codec: VideoCodec::Hevc,
            target_fps: 60,
            target_kbps: 8000,
            capture_ms: 1.4,
            dropped_frames: 2,
            loss_pct: 3.2,
            compression: CompressionMode::HighEfficiency,
            static_throttled: true,
            src_width: 2560,
            src_height: 1600,
        };
        let full_json = serde_json::to_string(&full).unwrap();
        assert!(full_json.contains("\"compression\":\"high_efficiency\""));
        match serde_json::from_str::<ControlMessage>(&full_json).unwrap() {
            ControlMessage::EncoderTelemetry {
                monitor_id,
                actual_fps,
                actual_kbps,
                encode_ms,
                encoder_name,
                width,
                height,
                codec,
                target_fps,
                target_kbps,
                capture_ms,
                dropped_frames,
                loss_pct,
                compression,
                static_throttled,
                src_width,
                src_height,
            } => {
                assert_eq!(monitor_id, 1);
                assert!((actual_fps - 59.8).abs() < 0.01);
                assert_eq!(actual_kbps, 7420);
                assert!((encode_ms - 2.35).abs() < 0.01);
                assert_eq!(encoder_name, "hevc_nvenc");
                assert_eq!((width, height), (1920, 1080));
                assert_eq!(codec, VideoCodec::Hevc);
                assert_eq!(target_fps, 60);
                assert_eq!(target_kbps, 8000);
                assert!((capture_ms - 1.4).abs() < 0.01);
                assert_eq!(dropped_frames, 2);
                assert!((loss_pct - 3.2).abs() < 0.01);
                assert_eq!(compression, CompressionMode::HighEfficiency);
                assert!(static_throttled);
                assert_eq!((src_width, src_height), (2560, 1600));
            }
            _ => panic!("expected encoder_telemetry"),
        }

        // Legacy EncoderTelemetry without new fields must deserialize with defaults
        let legacy_json = r#"{
            "type": "encoder_telemetry",
            "monitor_id": 0,
            "actual_fps": 30.0,
            "actual_kbps": 3500,
            "encode_ms": 4.5,
            "encoder_name": "h264_nvenc",
            "width": 1280,
            "height": 720,
            "codec": "h264"
        }"#;
        match serde_json::from_str::<ControlMessage>(legacy_json).unwrap() {
            ControlMessage::EncoderTelemetry {
                target_fps,
                target_kbps,
                capture_ms,
                dropped_frames,
                loss_pct,
                compression,
                static_throttled,
                src_width,
                src_height,
                ..
            } => {
                assert_eq!(target_fps, 0);
                assert_eq!(target_kbps, 0);
                assert_eq!(capture_ms, 0.0);
                assert_eq!(dropped_frames, 0);
                assert_eq!(loss_pct, 0.0);
                assert_eq!(compression, CompressionMode::LowLatency);
                assert!(!static_throttled);
                assert_eq!((src_width, src_height), (0, 0));
            }
            _ => panic!("expected encoder_telemetry"),
        }
    }
}
