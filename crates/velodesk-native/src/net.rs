use crate::decoder::{has_ffmpeg, DecoderPool, FrameMailbox};
use futures_util::{SinkExt, StreamExt};
use std::collections::{HashMap, VecDeque};
use std::sync::{mpsc as std_mpsc, Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::runtime::Handle;
use tokio::sync::mpsc as tokio_mpsc;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tracing::{info, warn};
use velodesk_proto::{
    BinaryFrameHeader, ClientCapabilities, ControlMessage, MonitorInfo, PrivacyConfig,
    UnlockCapabilityStatus,
};

#[derive(Debug)]
pub enum NetCommand {
    Send(ControlMessage),
    UnsubscribeLocal(u16),
    Disconnect,
}

#[derive(Debug)]
pub enum NetEvent {
    Connecting(String),
    AuthOk {
        host_id: String,
        host_name: String,
        os: String,
        monitors: Vec<MonitorInfo>,
        encoders: Vec<String>,
        privacy: PrivacyConfig,
        unlock_status: UnlockCapabilityStatus,
    },
    AuthError(String),
    Control(ControlMessage),
    RttMs(u64),
    TrafficBytes(u64),
    DecoderFallbackToMjpeg {
        monitor_id: u16,
        reason: String,
    },
    Disconnected(String),
}

enum DecodeWork {
    Frame {
        header: BinaryFrameHeader,
        payload: Vec<u8>,
    },
    RemoveMonitor(u16),
}

const MAX_DECODE_QUEUE_FRAMES: usize = 4;

#[derive(Default)]
struct DecodeQueueState {
    items: VecDeque<DecodeWork>,
    closed: bool,
}

#[derive(Clone, Default)]
struct DecodeQueue {
    inner: Arc<(Mutex<DecodeQueueState>, Condvar)>,
}

impl DecodeQueue {
    fn push_frame(&self, header: BinaryFrameHeader, payload: Vec<u8>) {
        let (lock, cv) = &*self.inner;
        let Ok(mut st) = lock.lock() else {
            return;
        };
        if st.closed {
            return;
        }
        let frame_count = st
            .items
            .iter()
            .filter(|w| matches!(w, DecodeWork::Frame { .. }))
            .count();
        if frame_count >= MAX_DECODE_QUEUE_FRAMES {
            if header.is_keyframe {
                // Evict queued non-keyframes for this monitor so IDR frames are never starved.
                st.items.retain(|w| match w {
                    DecodeWork::Frame { header: h, .. } => {
                        h.monitor_id != header.monitor_id || h.is_keyframe
                    }
                    DecodeWork::RemoveMonitor(_) => true,
                });
                // If still full, pop the oldest frame.
                let still_full = st
                    .items
                    .iter()
                    .filter(|w| matches!(w, DecodeWork::Frame { .. }))
                    .count()
                    >= MAX_DECODE_QUEUE_FRAMES;
                if still_full {
                    if let Some(pos) = st
                        .items
                        .iter()
                        .position(|w| matches!(w, DecodeWork::Frame { .. }))
                    {
                        st.items.remove(pos);
                    }
                }
            } else {
                // Drop oldest non-keyframe to favor freshest frame, or drop incoming if all keyframes.
                if let Some(pos) = st.items.iter().position(|w| {
                    matches!(w, DecodeWork::Frame { header: h, .. } if !h.is_keyframe)
                }) {
                    st.items.remove(pos);
                } else {
                    return;
                }
            }
        }
        st.items.push_back(DecodeWork::Frame { header, payload });
        cv.notify_one();
    }

    fn remove_monitor(&self, monitor_id: u16) {
        let (lock, cv) = &*self.inner;
        let Ok(mut st) = lock.lock() else {
            return;
        };
        if st.closed {
            return;
        }
        st.items.retain(|w| match w {
            DecodeWork::Frame { header, .. } => header.monitor_id != monitor_id,
            DecodeWork::RemoveMonitor(m) => *m != monitor_id,
        });
        st.items.push_back(DecodeWork::RemoveMonitor(monitor_id));
        cv.notify_one();
    }

    fn shutdown(&self) {
        let (lock, cv) = &*self.inner;
        if let Ok(mut st) = lock.lock() {
            st.closed = true;
            st.items.clear();
            cv.notify_all();
        }
    }

    fn pop_blocking(&self) -> Option<DecodeWork> {
        let (lock, cv) = &*self.inner;
        let mut st = lock.lock().ok()?;
        loop {
            if let Some(work) = st.items.pop_front() {
                if st.closed && matches!(work, DecodeWork::Frame { .. }) {
                    return None;
                }
                return Some(work);
            }
            if st.closed {
                return None;
            }
            st = cv.wait(st).ok()?;
        }
    }
}

pub struct RemoteConnection {
    pub cmd_tx: tokio_mpsc::UnboundedSender<NetCommand>,
    pub event_rx: std_mpsc::Receiver<NetEvent>,
    pub mailbox: FrameMailbox,
    pub ws_url: String,
    decode_queue: DecodeQueue,
}

impl RemoteConnection {
    pub fn send(&self, msg: ControlMessage) {
        let _ = self.cmd_tx.send(NetCommand::Send(msg));
    }

    pub fn unsubscribe_monitor(&self, monitor_id: u16) {
        let _ = self
            .cmd_tx
            .send(NetCommand::Send(ControlMessage::UnsubscribeMonitor {
                monitor_id,
            }));
        let _ = self.cmd_tx.send(NetCommand::UnsubscribeLocal(monitor_id));
    }

    pub fn disconnect(&self) {
        let _ = self.cmd_tx.send(NetCommand::Disconnect);
        self.decode_queue.shutdown();
    }
}

impl Drop for RemoteConnection {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(NetCommand::Disconnect);
        self.decode_queue.shutdown();
    }
}

pub fn normalize_ws_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "ws://127.0.0.1:19770/ws".to_string();
    }
    if trimmed.starts_with("ws://") || trimmed.starts_with("wss://") {
        // Ensure a path exists
        if let Some(after_scheme) = trimmed.split("://").nth(1) {
            if !after_scheme.contains('/') {
                return format!("{trimmed}/ws");
            }
        }
        return trimmed.to_string();
    }
    let stripped = trimmed
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/');
    if stripped.contains('/') {
        format!("ws://{stripped}")
    } else if stripped.contains(':') {
        format!("ws://{stripped}/ws")
    } else {
        format!("ws://{stripped}:19770/ws")
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn spawn_remote_connection(
    rt: &Handle,
    egui_ctx: egui::Context,
    raw_addr: &str,
    access_code: String,
    client_name: String,
) -> RemoteConnection {
    let ws_url = normalize_ws_url(raw_addr);
    let (cmd_tx, mut cmd_rx) = tokio_mpsc::unbounded_channel::<NetCommand>();
    let (event_tx, event_rx) = std_mpsc::channel::<NetEvent>();
    let mailbox: FrameMailbox = Arc::new(Mutex::new(HashMap::new()));

    let mailbox_dec = Arc::clone(&mailbox);
    let ctx_dec = egui_ctx.clone();
    let event_tx_dec = event_tx.clone();
    let decode_queue = DecodeQueue::default();
    let decode_queue_worker = decode_queue.clone();
    let decode_queue_net = decode_queue.clone();

    // Dedicated frame decoding worker so WS loop and egui UI never stall.
    let _ = thread::Builder::new()
        .name("vd-native-decoder".into())
        .spawn(move || {
            let mut pool = DecoderPool::new(mailbox_dec, ctx_dec.clone());
            while let Some(work) = decode_queue_worker.pop_blocking() {
                match work {
                    DecodeWork::Frame { header, payload } => {
                        if let Err(reason) = pool.decode_frame(header, &payload) {
                            let _ = event_tx_dec.send(NetEvent::DecoderFallbackToMjpeg {
                                monitor_id: header.monitor_id,
                                reason,
                            });
                            ctx_dec.request_repaint();
                        }
                    }
                    DecodeWork::RemoveMonitor(mid) => {
                        pool.remove_monitor(mid);
                    }
                }
            }
        });

    let ws_url_task = ws_url.clone();
    rt.spawn(async move {
        let _ = event_tx.send(NetEvent::Connecting(ws_url_task.clone()));
        egui_ctx.request_repaint();

        let connect_fut = tokio::time::timeout(
            Duration::from_secs(8),
            tokio_tungstenite::connect_async_with_config(&ws_url_task, None, true),
        );

        let ws_stream = tokio::select! {
            connect_res = connect_fut => {
                match connect_res {
                    Ok(Ok((ws, _))) => ws,
                    Ok(Err(e)) => {
                        let _ = event_tx.send(NetEvent::Disconnected(format!(
                            "无法连接 {ws_url_task} ({e})，请确认目标设备已运行且局域网/Tailscale 互通"
                        )));
                        decode_queue_net.shutdown();
                        egui_ctx.request_repaint();
                        return;
                    }
                    Err(_) => {
                        let _ = event_tx.send(NetEvent::Disconnected(format!(
                            "连接 {ws_url_task} 超时 (8s)，请检查 IP、端口或防火墙设置"
                        )));
                        decode_queue_net.shutdown();
                        egui_ctx.request_repaint();
                        return;
                    }
                }
            }
            maybe_cmd = async {
                loop {
                    match cmd_rx.recv().await {
                        Some(NetCommand::Disconnect) | None => break,
                        Some(_) => {}
                    }
                }
            } => {
                let _ = maybe_cmd;
                decode_queue_net.shutdown();
                return;
            }
        };

        info!("native client connected to {ws_url_task} (TCP_NODELAY enabled)");
        let (mut ws_tx, mut ws_rx) = ws_stream.split();

        let ffmpeg_ok = has_ffmpeg();
        let auth_msg = ControlMessage::Auth {
            access_code,
            client_name,
            capabilities: ClientCapabilities {
                webcodecs_h264: ffmpeg_ok,
                webcodecs_hevc: ffmpeg_ok,
                hdr_display: false,
            },
        };
        if let Ok(json) = serde_json::to_string(&auth_msg) {
            if let Err(e) = ws_tx.send(WsMessage::Text(json.into())).await {
                let _ = event_tx.send(NetEvent::Disconnected(format!("发送认证消息失败: {e}")));
                decode_queue_net.shutdown();
                egui_ctx.request_repaint();
                return;
            }
        }

        let mut ping_interval = tokio::time::interval(Duration::from_secs(2));
        ping_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut ping_seq: u64 = 0;
        let mut total_bytes: u64 = 0;
        let mut last_reported_bytes: u64 = 0;

        let disconnect_reason: String = loop {
            tokio::select! {
                maybe_cmd = cmd_rx.recv() => {
                    match maybe_cmd {
                        Some(NetCommand::Send(ctrl)) => {
                            if let Ok(json) = serde_json::to_string(&ctrl) {
                                if let Err(e) = ws_tx.send(WsMessage::Text(json.into())).await {
                                    break format!("发送控制指令失败: {e}");
                                }
                            }
                        }
                        Some(NetCommand::UnsubscribeLocal(mid)) => {
                            decode_queue_net.remove_monitor(mid);
                        }
                        Some(NetCommand::Disconnect) | None => {
                            let _ = ws_tx.close().await;
                            break "已主动断开连接".to_string();
                        }
                    }
                }
                _ = ping_interval.tick() => {
                    ping_seq += 1;
                    let ping = ControlMessage::Ping {
                        seq: ping_seq,
                        client_ts_ms: now_ms(),
                    };
                    if let Ok(json) = serde_json::to_string(&ping) {
                        if ws_tx.send(WsMessage::Text(json.into())).await.is_err() {
                            break "心跳发送失败，连接已断开".to_string();
                        }
                    }
                    if total_bytes != last_reported_bytes {
                        last_reported_bytes = total_bytes;
                        let _ = event_tx.send(NetEvent::TrafficBytes(total_bytes));
                        egui_ctx.request_repaint();
                    }
                }
                maybe_ws = ws_rx.next() => {
                    match maybe_ws {
                        Some(Ok(WsMessage::Binary(data))) => {
                            total_bytes = total_bytes.saturating_add(data.len() as u64);
                            match BinaryFrameHeader::decode_frame(&data) {
                                Ok((header, payload)) => {
                                    decode_queue_net.push_frame(header, payload.to_vec());
                                }
                                Err(e) => {
                                    warn!("invalid VDFR frame: {e}");
                                }
                            }
                        }
                        Some(Ok(WsMessage::Text(txt))) => {
                            total_bytes = total_bytes.saturating_add(txt.len() as u64);
                            match serde_json::from_str::<ControlMessage>(&txt) {
                                Ok(ControlMessage::AuthOk {
                                    host_id,
                                    host_name,
                                    os,
                                    monitors,
                                    encoders,
                                    privacy,
                                    unlock_status,
                                }) => {
                                    let _ = event_tx.send(NetEvent::AuthOk {
                                        host_id,
                                        host_name,
                                        os,
                                        monitors,
                                        encoders,
                                        privacy,
                                        unlock_status,
                                    });
                                    egui_ctx.request_repaint();
                                }
                                Ok(ControlMessage::AuthError { reason }) => {
                                    let _ = event_tx.send(NetEvent::AuthError(reason.clone()));
                                    egui_ctx.request_repaint();
                                    break format!("认证失败: {reason}");
                                }
                                Ok(ControlMessage::Pong { client_ts_ms, .. }) => {
                                    let rtt = now_ms().saturating_sub(client_ts_ms);
                                    let _ = event_tx.send(NetEvent::RttMs(rtt));
                                    egui_ctx.request_repaint();
                                }
                                Ok(other) => {
                                    let _ = event_tx.send(NetEvent::Control(other));
                                    egui_ctx.request_repaint();
                                }
                                Err(e) => {
                                    warn!("unrecognized control message: {e}");
                                }
                            }
                        }
                        Some(Ok(WsMessage::Close(_))) => {
                            break "远端主机关闭了连接".to_string();
                        }
                        Some(Ok(_)) => {}
                        Some(Err(e)) => {
                            break format!("网络连接中断: {e}");
                        }
                        None => {
                            break "网络连接已结束".to_string();
                        }
                    }
                }
            }
        };

        decode_queue_net.shutdown();
        let _ = event_tx.send(NetEvent::Disconnected(disconnect_reason));
        egui_ctx.request_repaint();
    });

    RemoteConnection {
        cmd_tx,
        event_rx,
        mailbox,
        ws_url,
        decode_queue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use velodesk_proto::VideoCodec;

    #[test]
    fn decode_queue_prioritizes_keyframes_and_shuts_down() {
        let q = DecodeQueue::default();
        let make_hdr = |seq: u32, is_keyframe: bool| BinaryFrameHeader {
            monitor_id: 0,
            codec: VideoCodec::H264,
            is_keyframe,
            is_hdr: false,
            timestamp_us: seq as u64,
            width: 1920,
            height: 1080,
        };
        for seq in 1..=4 {
            q.push_frame(make_hdr(seq, false), vec![seq as u8]);
        }
        q.push_frame(make_hdr(5, true), vec![5]);
        let popped = q.pop_blocking().unwrap();
        match popped {
            DecodeWork::Frame { header, .. } => {
                assert!(header.is_keyframe && header.timestamp_us == 5)
            }
            _ => panic!("expected keyframe"),
        }
        q.shutdown();
        assert!(q.pop_blocking().is_none());
    }

    #[test]
    fn normalize_ws_urls_correctly() {
        assert_eq!(normalize_ws_url("100.64.1.2:19770"), "ws://100.64.1.2:19770/ws");
        assert_eq!(normalize_ws_url("192.168.1.10"), "ws://192.168.1.10:19770/ws");
        assert_eq!(
            normalize_ws_url("ws://100.64.1.2:19770/ws"),
            "ws://100.64.1.2:19770/ws"
        );
        assert_eq!(
            normalize_ws_url("ws://100.64.1.2:19770"),
            "ws://100.64.1.2:19770/ws"
        );
    }
}
