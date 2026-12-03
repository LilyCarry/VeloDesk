use crate::{OutboundPacket, SessionSlot};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tracing::{info, warn};
use velodesk_core::capture::RawFrame;
use velodesk_core::encoder::UnifiedEncoder;
use velodesk_core::{ScreenCapturer, WindowManager};
use velodesk_proto::{ControlMessage, StreamConfig, VideoCodec};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StreamKey {
    pub monitor_id: u16,
    pub window_id: Option<u64>,
}

enum WorkerCommand {
    UpdateConfig(StreamConfig),
    ForceKeyframe,
    Stop,
}

struct StreamWorker {
    cmd_tx: std::sync::mpsc::Sender<WorkerCommand>,
    subscribers: HashSet<u64>,
    config: StreamConfig,
    join: Option<JoinHandle<()>>,
}

pub struct VideoStreamService {
    capturer: Arc<dyn ScreenCapturer>,
    window_mgr: Arc<dyn WindowManager>,
    sessions: Arc<Mutex<HashMap<u64, SessionSlot>>>,
    workers: Mutex<HashMap<StreamKey, StreamWorker>>,
    /// Tracks each session's active StreamKey per monitor_id slot so
    /// UpdateStreamConfig / UnsubscribeMonitor / DirectWindowCapture transitions seamlessly.
    session_targets: Mutex<HashMap<(u64, u16), StreamKey>>,
}

impl VideoStreamService {
    pub(crate) fn new(
        capturer: Arc<dyn ScreenCapturer>,
        window_mgr: Arc<dyn WindowManager>,
        sessions: Arc<Mutex<HashMap<u64, SessionSlot>>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            capturer,
            window_mgr,
            sessions,
            workers: Mutex::new(HashMap::new()),
            session_targets: Mutex::new(HashMap::new()),
        })
    }

    pub fn active_window_for_session_monitor(&self, session_id: u64, monitor_id: u16) -> Option<u64> {
        let targets = self.session_targets.lock().unwrap();
        targets
            .get(&(session_id, monitor_id))
            .and_then(|k| k.window_id)
    }

    pub fn first_subscribed_monitor(&self, session_id: u64) -> Option<u16> {
        let targets = self.session_targets.lock().unwrap();
        targets
            .keys()
            .filter(|(sid, _)| *sid == session_id)
            .map(|(_, mid)| *mid)
            .min()
    }

    pub fn set_session_window_target(
        self: &Arc<Self>,
        session_id: u64,
        monitor_id: u16,
        window_id: Option<u64>,
    ) {
        let existing_cfg = {
            let targets = self.session_targets.lock().unwrap();
            let Some(old_key) = targets.get(&(session_id, monitor_id)).copied() else {
                return;
            };
            if old_key.window_id == window_id {
                return;
            }
            let workers = self.workers.lock().unwrap();
            workers.get(&old_key).map(|w| w.config.clone())
        };

        if let Some(mut cfg) = existing_cfg {
            cfg.window_id = window_id;
            self.subscribe(session_id, cfg);
        }
    }

    pub fn subscribe(self: &Arc<Self>, session_id: u64, raw_cfg: StreamConfig) {
        let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
        let mon_info = monitors.iter().find(|m| m.id == raw_cfg.monitor_id);
        let cfg = raw_cfg.sanitized(mon_info);
        let key = StreamKey {
            monitor_id: cfg.monitor_id,
            window_id: cfg.window_id,
        };

        // If this session was previously streaming a different window_id on this monitor slot, detach first.
        let prev_key = {
            let mut targets = self.session_targets.lock().unwrap();
            targets.insert((session_id, cfg.monitor_id), key)
        };
        if let Some(old_key) = prev_key {
            if old_key != key {
                self.detach_session_from_worker(session_id, old_key);
            }
        }

        if let Some(slot) = self.sessions.lock().unwrap().get_mut(&session_id) {
            slot.monitors.insert(cfg.monitor_id);
        }

        let mut workers = self.workers.lock().unwrap();
        if let Some(worker) = workers.get_mut(&key) {
            worker.subscribers.insert(session_id);
            worker.config = cfg.clone();
            let _ = worker.cmd_tx.send(WorkerCommand::UpdateConfig(cfg));
            let _ = worker.cmd_tx.send(WorkerCommand::ForceKeyframe);
            return;
        }

        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
        let mut subscribers = HashSet::new();
        subscribers.insert(session_id);

        let svc = Arc::clone(self);
        let worker_cfg = cfg.clone();
        let thread_name = match key.window_id {
            Some(wid) => format!("velodesk-win-{}-{wid}", key.monitor_id),
            None => format!("velodesk-mon-{}", key.monitor_id),
        };
        let join = match std::thread::Builder::new().name(thread_name).spawn(move || {
            run_stream_worker(svc, key, worker_cfg, cmd_rx);
        }) {
            Ok(j) => j,
            Err(e) => {
                warn!("failed to spawn video stream worker thread: {e}");
                return;
            }
        };

        workers.insert(
            key,
            StreamWorker {
                cmd_tx,
                subscribers,
                config: cfg,
                join: Some(join),
            },
        );
    }

    pub fn update_config(self: &Arc<Self>, session_id: u64, raw_cfg: StreamConfig) {
        let monitors = self.capturer.enumerate_monitors().unwrap_or_default();
        let mon_info = monitors.iter().find(|m| m.id == raw_cfg.monitor_id);
        let cfg = raw_cfg.sanitized(mon_info);
        let desired_key = StreamKey {
            monitor_id: cfg.monitor_id,
            window_id: cfg.window_id,
        };

        let current_key = {
            let targets = self.session_targets.lock().unwrap();
            targets.get(&(session_id, cfg.monitor_id)).copied()
        };

        if current_key != Some(desired_key) {
            // Switching between Monitor capture and DirectWindowCapture (or different window)
            self.subscribe(session_id, cfg);
            return;
        }

        if let Some(worker) = self.workers.lock().unwrap().get_mut(&desired_key) {
            worker.config = cfg.clone();
            let _ = worker.cmd_tx.send(WorkerCommand::UpdateConfig(cfg));
        }
    }

    pub fn request_keyframe(&self, session_id: u64, monitor_id: u16) {
        let key = {
            let targets = self.session_targets.lock().unwrap();
            targets
                .get(&(session_id, monitor_id))
                .copied()
                .unwrap_or(StreamKey {
                    monitor_id,
                    window_id: None,
                })
        };
        if let Some(worker) = self.workers.lock().unwrap().get(&key) {
            let _ = worker.cmd_tx.send(WorkerCommand::ForceKeyframe);
        }
    }

    pub fn unsubscribe(&self, session_id: u64, monitor_id: u16) {
        if let Some(slot) = self.sessions.lock().unwrap().get_mut(&session_id) {
            slot.monitors.remove(&monitor_id);
        }
        let removed_key = {
            let mut targets = self.session_targets.lock().unwrap();
            targets.remove(&(session_id, monitor_id))
        };
        if let Some(key) = removed_key {
            self.detach_session_from_worker(session_id, key);
        } else {
            self.detach_session_from_worker(
                session_id,
                StreamKey {
                    monitor_id,
                    window_id: None,
                },
            );
        }
    }

    pub fn cleanup_session(&self, session_id: u64) {
        let keys: Vec<StreamKey> = {
            let mut targets = self.session_targets.lock().unwrap();
            let matching: Vec<(u64, u16)> = targets
                .keys()
                .copied()
                .filter(|(sid, _)| *sid == session_id)
                .collect();
            matching
                .into_iter()
                .filter_map(|k| targets.remove(&k))
                .collect()
        };
        for key in keys {
            self.detach_session_from_worker(session_id, key);
        }
    }

    fn detach_session_from_worker(&self, session_id: u64, key: StreamKey) {
        let mut stop_worker: Option<StreamWorker> = None;
        {
            let mut workers = self.workers.lock().unwrap();
            if let Some(worker) = workers.get_mut(&key) {
                worker.subscribers.remove(&session_id);
                if worker.subscribers.is_empty() {
                    stop_worker = workers.remove(&key);
                }
            }
        }
        if let Some(mut w) = stop_worker {
            let _ = w.cmd_tx.send(WorkerCommand::Stop);
            if let Some(j) = w.join.take() {
                let _ = j.join();
            }
        }
    }

    fn send_to_subscribers(&self, key: StreamKey, packet: OutboundPacket) -> bool {
        let targets: Vec<mpsc::Sender<OutboundPacket>> = {
            let workers = self.workers.lock().unwrap();
            let Some(worker) = workers.get(&key) else {
                return false;
            };
            let sessions = self.sessions.lock().unwrap();
            worker
                .subscribers
                .iter()
                .filter_map(|sid| sessions.get(sid).map(|s| s.tx.clone()))
                .collect()
        };
        let is_video = matches!(packet, OutboundPacket::Binary(_));
        let mut dropped_any = false;
        for tx in targets {
            // Cap in-flight video queue at <=4 frames (~60ms max) to avoid Wi-Fi/5G bufferbloat lag,
            // while never dropping control/telemetry text packets.
            if is_video && tx.max_capacity().saturating_sub(tx.capacity()) >= 4 {
                dropped_any = true;
                continue;
            }
            if let Err(mpsc::error::TrySendError::Full(_)) = tx.try_send(packet.clone()) {
                if is_video {
                    dropped_any = true;
                }
            }
        }
        dropped_any
    }
}

impl Drop for VideoStreamService {
    fn drop(&mut self) {
        let workers: Vec<StreamWorker> = {
            let mut map = self.workers.lock().unwrap_or_else(|e| e.into_inner());
            map.drain().map(|(_, w)| w).collect()
        };
        for mut w in workers {
            let _ = w.cmd_tx.send(WorkerCommand::Stop);
            if let Some(j) = w.join.take() {
                let _ = j.join();
            }
        }
    }
}

const STATIC_HEARTBEAT_INTERVAL: Duration = Duration::from_millis(500);
const MAX_EMPTY_PRIME_FRAMES: u8 = 4;
const RECOVERY_IDR_COOLDOWN: Duration = Duration::from_millis(600);

#[inline]
pub(crate) fn should_skip_static_frame(
    emitted_keyframe: bool,
    sent_frames_since_reset: u32,
    force_send_next: bool,
    is_dirty: bool,
    elapsed_since_last_sent: Duration,
) -> bool {
    let has_ready_keyframe = emitted_keyframe && sent_frames_since_reset > 0;
    has_ready_keyframe
        && !force_send_next
        && !is_dirty
        && elapsed_since_last_sent < STATIC_HEARTBEAT_INTERVAL
}

/// Fast sampled 64-bit FNV-1a hash over a BGRA frame buffer.
/// Samples ~4096 evenly-spaced 4-byte pixels across the entire frame (<0.2ms).
pub(crate) fn sample_frame_hash(bgra: &[u8]) -> u64 {
    const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;
    const TARGET_SAMPLES: usize = 4096;

    let mut hash = FNV_OFFSET_BASIS;
    for b in (bgra.len() as u64).to_le_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }

    let pixel_count = bgra.len() / 4;
    if pixel_count == 0 {
        for &b in bgra {
            hash ^= b as u64;
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        return hash;
    }

    // Use an odd stride when > 1 so sampling staggers across columns even for power-of-2 widths.
    let raw_step = (pixel_count / TARGET_SAMPLES).max(1);
    let step_pixels = if raw_step > 1 { raw_step | 1 } else { 1 };

    for px in bgra.chunks_exact(4).step_by(step_pixels) {
        for &b in px {
            hash ^= b as u64;
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }

    hash
}

fn capture_target(
    svc: &VideoStreamService,
    key: StreamKey,
    raw: &mut RawFrame,
) -> anyhow::Result<()> {
    match key.window_id {
        Some(wid) => svc.window_mgr.capture_window_into(wid, key.monitor_id, raw),
        None => svc.capturer.capture_monitor_into(key.monitor_id, raw),
    }
}

fn run_stream_worker(
    svc: Arc<VideoStreamService>,
    key: StreamKey,
    initial_cfg: StreamConfig,
    cmd_rx: std::sync::mpsc::Receiver<WorkerCommand>,
) {
    let mut cfg = initial_cfg;
    let mut raw = RawFrame::default();
    if let Err(e) = capture_target(&svc, key, &mut raw) {
        warn!("initial capture failed for {:?}: {e}", key);
    }
    let src_w = raw.width.max(640);
    let src_h = raw.height.max(360);
    let mut encoder = UnifiedEncoder::new(cfg.clone(), src_w, src_h);

    let mut telemetry_tick = Instant::now();
    let mut sent_in_window = 0u32;
    let mut dropped_in_window = 0u32;
    let mut encoded_in_window = 0u32;
    let mut skipped_in_window = 0u32;
    let mut bytes_in_window = 0u64;
    let mut encode_ms_sum = 0.0f32;
    let mut capture_ms_sum = 0.0f32;
    let mut capture_count = 0u32;
    let mut last_encoder_name = encoder.encoder_name();

    let mut last_src_dims = encoder.src_dims();
    let mut last_frame_hash: u64 = 0;
    let mut last_sent_instant = Instant::now();
    let mut last_recovery_idr: Option<Instant> = None;
    let mut need_recovery_idr = false;
    let mut force_send_next = true;
    let mut empty_prime_count = 0u8;
    let mut emitted_keyframe = false;
    let mut sent_frames_since_reset: u32 = 0;

    loop {
        let frame_start = Instant::now();
        let mut config_updated = false;
        let mut force_keyframe = need_recovery_idr;
        need_recovery_idr = false;
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                WorkerCommand::UpdateConfig(new_cfg) => {
                    cfg = new_cfg;
                    config_updated = true;
                }
                WorkerCommand::ForceKeyframe => {
                    force_keyframe = true;
                }
                WorkerCommand::Stop => {
                    info!("stream worker {:?} stopping", key);
                    return;
                }
            }
        }
        if force_keyframe {
            encoder =
                UnifiedEncoder::new(cfg.clone(), raw.width.max(640), raw.height.max(360));
            last_encoder_name = encoder.encoder_name();
            last_src_dims = encoder.src_dims();
            emitted_keyframe = false;
            sent_frames_since_reset = 0;
            force_send_next = true;
            empty_prime_count = 0;
        } else if config_updated {
            encoder.update_config(cfg.clone());
            last_encoder_name = encoder.encoder_name();
            last_src_dims = encoder.src_dims();
            emitted_keyframe = false;
            sent_frames_since_reset = 0;
            force_send_next = true;
            empty_prime_count = 0;
        }

        let cap_t0 = Instant::now();
        if let Err(e) = capture_target(&svc, key, &mut raw) {
            warn!("capture error on {:?}: {e}", key);
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        capture_ms_sum += cap_t0.elapsed().as_secs_f32() * 1000.0;
        capture_count += 1;

        if raw.width > 0 && raw.height > 0 && (raw.width, raw.height) != last_src_dims {
            last_src_dims = (raw.width, raw.height);
            emitted_keyframe = false;
            sent_frames_since_reset = 0;
            force_send_next = true;
            empty_prime_count = 0;
        }

        let frame_hash = sample_frame_hash(&raw.bgra)
            .wrapping_mul(0x100000001b3)
            ^ (((raw.width as u64) << 32) | (raw.height as u64));
        let is_dirty = frame_hash != last_frame_hash;
        let skip_frame = should_skip_static_frame(
            emitted_keyframe,
            sent_frames_since_reset,
            force_send_next,
            is_dirty,
            last_sent_instant.elapsed(),
        );

        if skip_frame {
            skipped_in_window += 1;
        } else {
            match encoder.encode(&raw) {
                Ok(encoded_frames) => {
                    let sent_any = !encoded_frames.is_empty();
                    for ef in encoded_frames {
                        let is_keyframe = ef.header.is_keyframe;
                        let frame_codec = ef.header.codec;
                        if is_keyframe {
                            emitted_keyframe = true;
                        }
                        sent_frames_since_reset = sent_frames_since_reset.saturating_add(1);
                        last_encoder_name = ef.encoder_name;
                        encode_ms_sum += ef.encode_ms;
                        encoded_in_window += 1;
                        let packet_bytes = ef.header.encode_frame(&ef.payload);
                        let pkt_len = packet_bytes.len() as u64;
                        let dropped = svc.send_to_subscribers(
                            key,
                            OutboundPacket::Binary(Arc::new(packet_bytes)),
                        );
                        if dropped {
                            dropped_in_window += 1;
                            if !is_keyframe && !matches!(frame_codec, VideoCodec::Mjpeg) {
                                let cooldown_ok = last_recovery_idr
                                    .map(|t| t.elapsed() >= RECOVERY_IDR_COOLDOWN)
                                    .unwrap_or(true);
                                if cooldown_ok {
                                    last_recovery_idr = Some(Instant::now());
                                    need_recovery_idr = true;
                                }
                            }
                        } else {
                            sent_in_window += 1;
                            bytes_in_window += pkt_len;
                        }
                    }
                    if sent_any {
                        last_frame_hash = frame_hash;
                        last_sent_instant = Instant::now();
                    }
                    if is_dirty && encoder.is_pipelined() {
                        // Push one trailing flush frame so pipelined encoders emit the changed frame immediately.
                        force_send_next = true;
                        empty_prime_count = 0;
                    } else if sent_any || !encoder.is_pipelined() {
                        force_send_next = false;
                        empty_prime_count = 0;
                    } else {
                        // Pipelined encoder returned 0 frames (still priming); keep forcing up to cap.
                        empty_prime_count = empty_prime_count.saturating_add(1);
                        if empty_prime_count >= MAX_EMPTY_PRIME_FRAMES {
                            force_send_next = false;
                            empty_prime_count = 0;
                        }
                    }
                }
                Err(e) => {
                    warn!("encode error on {:?}: {e}", key);
                }
            }
        }

        let elapsed_s = telemetry_tick.elapsed().as_secs_f32();
        if elapsed_s >= 1.0 {
            let actual_fps = (sent_in_window as f32) / elapsed_s;
            let actual_kbps = (((bytes_in_window as f32) * 8.0) / 1000.0 / elapsed_s) as u32;
            let encode_ms = if encoded_in_window > 0 {
                encode_ms_sum / (encoded_in_window as f32)
            } else {
                0.0
            };
            let capture_ms = if capture_count > 0 {
                capture_ms_sum / (capture_count as f32)
            } else {
                0.0
            };
            let total_frames = sent_in_window + dropped_in_window;
            let loss_pct = if total_frames > 0 {
                (dropped_in_window as f32) * 100.0 / (total_frames as f32)
            } else {
                0.0
            };
            let static_throttled = skipped_in_window > encoded_in_window;
            if let Ok(json) = serde_json::to_string(&ControlMessage::EncoderTelemetry {
                monitor_id: key.monitor_id,
                actual_fps,
                actual_kbps,
                encode_ms,
                encoder_name: if last_encoder_name.is_empty() {
                    encoder.encoder_name()
                } else {
                    last_encoder_name.clone()
                },
                width: cfg.target_width,
                height: cfg.target_height,
                codec: encoder.actual_codec(),
                target_fps: cfg.fps,
                target_kbps: cfg.bitrate_kbps,
                capture_ms,
                dropped_frames: dropped_in_window,
                loss_pct,
                compression: cfg.compression,
                static_throttled,
                src_width: raw.width,
                src_height: raw.height,
            }) {
                svc.send_to_subscribers(key, OutboundPacket::Text(json));
            }
            telemetry_tick = Instant::now();
            sent_in_window = 0;
            dropped_in_window = 0;
            encoded_in_window = 0;
            skipped_in_window = 0;
            bytes_in_window = 0;
            encode_ms_sum = 0.0;
            capture_ms_sum = 0.0;
            capture_count = 0;
        }

        let target_interval = Duration::from_micros(1_000_000 / (cfg.fps.max(1) as u64));
        let spent = frame_start.elapsed();
        if spent < target_interval {
            std::thread::sleep(target_interval - spent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        sample_frame_hash, should_skip_static_frame, StreamKey, StreamWorker, VideoStreamService,
        STATIC_HEARTBEAT_INTERVAL,
    };
    use crate::{OutboundPacket, SessionSlot};
    use anyhow::Result;
    use std::collections::{HashMap, HashSet};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tokio::sync::mpsc;
    use velodesk_core::capture::RawFrame;
    use velodesk_core::{ScreenCapturer, WindowManager};
    use velodesk_proto::{
        BinaryFrameHeader, CompressionMode, MonitorInfo, StreamConfig, VideoCodec, WindowInfo,
    };

    #[test]
    fn static_frame_skip_never_runs_before_keyframe_emitted() {
        // Even with identical frame hash and force_send_next == false, never skip before first keyframe!
        assert!(!should_skip_static_frame(
            false,
            0,
            false,
            false,
            Duration::from_millis(10)
        ));
        assert!(!should_skip_static_frame(
            false,
            5,
            false,
            false,
            Duration::from_millis(10)
        ));
        assert!(!should_skip_static_frame(
            true,
            0,
            false,
            false,
            Duration::from_millis(10)
        ));

        // Once keyframe was emitted and sent, static frames skip until heartbeat interval
        assert!(should_skip_static_frame(
            true,
            1,
            false,
            false,
            Duration::from_millis(10)
        ));
        assert!(!should_skip_static_frame(
            true,
            1,
            false,
            false,
            STATIC_HEARTBEAT_INTERVAL
        ));
        assert!(!should_skip_static_frame(
            true,
            1,
            true,
            false,
            Duration::from_millis(10)
        ));
        assert!(!should_skip_static_frame(
            true,
            1,
            false,
            true,
            Duration::from_millis(10)
        ));
    }

    struct StaticCapturer {
        monitors: Vec<MonitorInfo>,
        bgra: Vec<u8>,
    }

    impl StaticCapturer {
        fn new(width: u32, height: u32) -> Self {
            let mut bgra = vec![0u8; (width as usize) * (height as usize) * 4];
            for (idx, px) in bgra.chunks_exact_mut(4).enumerate() {
                px[0] = ((idx * 3) & 0xff) as u8;
                px[1] = ((idx >> 4) & 0xff) as u8;
                px[2] = 0x38;
                px[3] = 0xff;
            }
            Self {
                monitors: vec![MonitorInfo {
                    id: 2,
                    name: "DISPLAY1".into(),
                    x: -2560,
                    y: 0,
                    width,
                    height,
                    refresh_hz: 60,
                    scale: 1.5,
                    is_primary: false,
                    hdr_capable: false,
                }],
                bgra,
            }
        }
    }

    impl ScreenCapturer for StaticCapturer {
        fn enumerate_monitors(&self) -> Result<Vec<MonitorInfo>> {
            Ok(self.monitors.clone())
        }
        fn capture_monitor_into(&self, monitor_id: u16, out: &mut RawFrame) -> Result<()> {
            let m = &self.monitors[0];
            out.monitor_id = monitor_id;
            out.width = m.width;
            out.height = m.height;
            out.timestamp_us = 42;
            out.bgra.resize(self.bgra.len(), 0);
            out.bgra.copy_from_slice(&self.bgra);
            Ok(())
        }
    }

    struct DummyWinMgr;
    impl WindowManager for DummyWinMgr {
        fn list_windows(&self) -> Result<Vec<WindowInfo>> { Ok(vec![]) }
        fn get_window_info(&self, _id: u64) -> Result<Option<WindowInfo>> { Ok(None) }
        fn move_window_to_monitor(&self, _id: u64, _m: &MonitorInfo, _f: bool) -> Result<WindowInfo> {
            anyhow::bail!("unused")
        }
        fn restore_window(&self, _id: u64) -> Result<bool> { Ok(false) }
        fn restore_all_windows(&self) -> Result<usize> { Ok(0) }
        fn capture_window_into(&self, _w: u64, _m: u16, _out: &mut RawFrame) -> Result<()> {
            anyhow::bail!("unused")
        }
        fn focus_window(&self, _id: u64) -> Result<()> { Ok(()) }
    }

    #[tokio::test]
    async fn static_screen_emits_keyframe_on_subscribe_and_force_keyframe() {
        let capturer: Arc<dyn ScreenCapturer> = Arc::new(StaticCapturer::new(640, 360));
        let win_mgr: Arc<dyn WindowManager> = Arc::new(DummyWinMgr);
        let (tx, mut rx) = mpsc::channel(32);
        let mut sessions_map = HashMap::new();
        sessions_map.insert(
            1u64,
            SessionSlot {
                client_name: "test".into(),
                tx,
                monitors: HashSet::new(),
            },
        );
        let sessions = Arc::new(Mutex::new(sessions_map));
        let svc = VideoStreamService::new(capturer, win_mgr, sessions);

        svc.subscribe(
            1,
            StreamConfig {
                monitor_id: 2,
                target_width: 640,
                target_height: 360,
                fps: 30,
                bitrate_kbps: 2000,
                codec: VideoCodec::H264,
                hdr: false,
                window_id: None,
                compression: CompressionMode::LowLatency,
            },
        );

        let mut got_initial_keyframe = false;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(4);
        while tokio::time::Instant::now() < deadline {
            match tokio::time::timeout(Duration::from_millis(200), rx.recv()).await {
                Ok(Some(OutboundPacket::Binary(bytes))) => {
                    let (hdr, payload) = BinaryFrameHeader::decode_frame(&bytes).unwrap();
                    if hdr.is_keyframe && !payload.is_empty() {
                        got_initial_keyframe = true;
                        break;
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => {}
            }
        }
        assert!(got_initial_keyframe, "must emit initial keyframe even on static screen");

        // Drain queued packets, then force a fresh keyframe on the same static screen.
        while rx.try_recv().is_ok() {}
        svc.request_keyframe(1, 2);

        let mut got_forced_keyframe = false;
        let deadline2 = tokio::time::Instant::now() + Duration::from_secs(4);
        while tokio::time::Instant::now() < deadline2 {
            match tokio::time::timeout(Duration::from_millis(200), rx.recv()).await {
                Ok(Some(OutboundPacket::Binary(bytes))) => {
                    let (hdr, payload) = BinaryFrameHeader::decode_frame(&bytes).unwrap();
                    if hdr.is_keyframe && !payload.is_empty() {
                        got_forced_keyframe = true;
                        break;
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => {}
            }
        }
        assert!(got_forced_keyframe, "request_keyframe must emit fresh keyframe even on static screen");
        svc.cleanup_session(1);
    }

    #[test]
    fn sampled_frame_hash_matches_identical_and_detects_region_change() {
        let width = 1920usize;
        let height = 1080usize;
        let mut frame_a = vec![0u8; width * height * 4];
        for (idx, px) in frame_a.chunks_exact_mut(4).enumerate() {
            px[0] = (idx & 0xff) as u8;
            px[1] = ((idx >> 8) & 0xff) as u8;
            px[2] = 0x42;
            px[3] = 0xff;
        }
        let frame_b = frame_a.clone();
        assert_eq!(
            sample_frame_hash(&frame_a),
            sample_frame_hash(&frame_b),
            "identical BGRA buffers must produce identical hashes"
        );

        // Mutate a single 64x64 region in the middle of the frame.
        let mut frame_changed = frame_a.clone();
        let region_x = width / 2;
        let region_y = height / 2;
        for y in region_y..(region_y + 64) {
            for x in region_x..(region_x + 64) {
                let off = (y * width + x) * 4;
                frame_changed[off] ^= 0x55;
                frame_changed[off + 1] ^= 0xaa;
                frame_changed[off + 2] ^= 0x33;
            }
        }
        assert_ne!(
            sample_frame_hash(&frame_a),
            sample_frame_hash(&frame_changed),
            "1-region pixel change must produce a different hash"
        );
    }

    #[test]
    fn send_to_subscribers_reports_binary_queue_depth_drops_only() {
        let capturer: Arc<dyn ScreenCapturer> = Arc::new(StaticCapturer::new(640, 360));
        let win_mgr: Arc<dyn WindowManager> = Arc::new(DummyWinMgr);
        let (tx, mut rx) = mpsc::channel(8);
        let mut sessions_map = HashMap::new();
        sessions_map.insert(
            1u64,
            SessionSlot {
                client_name: "test".into(),
                tx: tx.clone(),
                monitors: HashSet::new(),
            },
        );
        let svc = VideoStreamService::new(capturer, win_mgr, Arc::new(Mutex::new(sessions_map)));
        let key = StreamKey {
            monitor_id: 0,
            window_id: None,
        };
        let (cmd_tx, _cmd_rx) = std::sync::mpsc::channel();
        let mut subscribers = HashSet::new();
        subscribers.insert(1u64);
        svc.workers.lock().unwrap().insert(
            key,
            StreamWorker {
                cmd_tx,
                subscribers,
                config: StreamConfig {
                    monitor_id: 0,
                    target_width: 640,
                    target_height: 360,
                    fps: 30,
                    bitrate_kbps: 2000,
                    codec: VideoCodec::H264,
                    hdr: false,
                    window_id: None,
                    compression: CompressionMode::LowLatency,
                },
                join: None,
            },
        );

        let bin = Arc::new(vec![1u8, 2, 3]);
        for _ in 0..4 {
            assert!(!svc.send_to_subscribers(key, OutboundPacket::Binary(Arc::clone(&bin))));
        }
        // Queue depth is now 4 -> next binary frame must be dropped and return true
        assert!(svc.send_to_subscribers(key, OutboundPacket::Binary(Arc::clone(&bin))));
        // Text control/telemetry packets must never report binary drop even when queue depth >= 4
        assert!(!svc.send_to_subscribers(key, OutboundPacket::Text("{\"type\":\"pong\"}".into())));

        while rx.try_recv().is_ok() {}
    }
}
