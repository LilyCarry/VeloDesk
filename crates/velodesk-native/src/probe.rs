use serde::Deserialize;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use velodesk_core::config::SavedDevice;
use velodesk_host::HostStatusSnapshot;
use velodesk_proto::MonitorInfo;

const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const DEFAULT_HOST_PORT: u16 = 19770;
const DEFAULT_RELAY_PORT: u16 = 19780;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceProbeState {
    Probing,
    Online {
        rtt_ms: u64,
        os: String,
        monitor_count: u16,
        host_name: String,
    },
    Offline,
}

#[derive(Debug, Deserialize)]
struct RelayDeviceEntry {
    device_id: String,
    #[serde(default)]
    host_name: String,
    #[serde(default)]
    os: String,
    #[serde(default)]
    monitors: Vec<MonitorInfo>,
}

pub async fn probe_device(dev: &SavedDevice) -> DeviceProbeState {
    if !dev.direct_addr.trim().is_empty() {
        return probe_direct(&dev.direct_addr).await;
    }
    if let Some(ref relay_url) = dev.relay_url {
        if !relay_url.trim().is_empty() {
            return probe_via_relay(relay_url, dev).await;
        }
    }
    DeviceProbeState::Offline
}

pub async fn probe_local_host_service(port: u16) -> Option<HostStatusSnapshot> {
    let connect_addr = format!("127.0.0.1:{port}");
    let body = timeout(Duration::from_millis(450), async move {
        let mut stream = TcpStream::connect(&connect_addr).await.ok()?;
        let req = format!(
            "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(req.as_bytes()).await.ok()?;
        stream.flush().await.ok()?;
        read_http_response(&mut stream).await
    })
    .await
    .ok()??;
    serde_json::from_slice::<HostStatusSnapshot>(&body).ok()
}

async fn probe_direct(raw_addr: &str) -> DeviceProbeState {
    let Some((body, rtt_ms)) = http_get(raw_addr, DEFAULT_HOST_PORT, "/health").await else {
        return DeviceProbeState::Offline;
    };
    let Ok(snap) = serde_json::from_slice::<HostStatusSnapshot>(&body) else {
        return DeviceProbeState::Offline;
    };
    DeviceProbeState::Online {
        rtt_ms,
        os: snap.os,
        monitor_count: snap.monitors.len() as u16,
        host_name: snap.host_name,
    }
}

async fn probe_via_relay(relay_url: &str, dev: &SavedDevice) -> DeviceProbeState {
    let Some((body, rtt_ms)) = http_get(relay_url, DEFAULT_RELAY_PORT, "/api/devices").await else {
        return DeviceProbeState::Offline;
    };
    let Ok(entries) = serde_json::from_slice::<Vec<RelayDeviceEntry>>(&body) else {
        return DeviceProbeState::Offline;
    };

    let target_id = dev.device_id.trim();
    let target_name = dev.name.trim();
    let matched = entries.into_iter().find(|entry| {
        if !target_id.is_empty() {
            entry.device_id == target_id
        } else {
            !target_name.is_empty() && entry.host_name == target_name
        }
    });

    match matched {
        Some(entry) => DeviceProbeState::Online {
            rtt_ms,
            os: entry.os,
            monitor_count: entry.monitors.len() as u16,
            host_name: entry.host_name,
        },
        None => DeviceProbeState::Offline,
    }
}

fn parse_http_target(raw: &str, default_port: u16) -> Option<(String, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("wss://") {
        return None;
    }

    let without_scheme = if lower.starts_with("http://") {
        &trimmed["http://".len()..]
    } else if lower.starts_with("ws://") {
        &trimmed["ws://".len()..]
    } else {
        trimmed
    };

    let authority = without_scheme
        .split('/')
        .next()
        .unwrap_or("")
        .trim();
    if authority.is_empty() {
        return None;
    }

    let connect_addr = if authority.starts_with('[') {
        if let Some(close_idx) = authority.find(']') {
            let after = &authority[close_idx + 1..];
            if after.starts_with(':') && after.len() > 1 {
                authority.to_string()
            } else {
                format!("{authority}:{default_port}")
            }
        } else {
            return None;
        }
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        if host.is_empty() || port.is_empty() || port.parse::<u16>().is_err() {
            return None;
        }
        authority.to_string()
    } else {
        format!("{authority}:{default_port}")
    };

    Some((connect_addr.clone(), connect_addr))
}

async fn http_get(raw_target: &str, default_port: u16, path: &str) -> Option<(Vec<u8>, u64)> {
    let (connect_addr, host_header) = parse_http_target(raw_target, default_port)?;
    let start = Instant::now();

    let body = timeout(PROBE_TIMEOUT, async move {
        let mut stream = TcpStream::connect(&connect_addr).await.ok()?;
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: {host_header}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(req.as_bytes()).await.ok()?;
        stream.flush().await.ok()?;
        read_http_response(&mut stream).await
    })
    .await
    .ok()??;

    let rtt_ms = start.elapsed().as_millis() as u64;
    Some((body, rtt_ms))
}

async fn read_http_response(stream: &mut TcpStream) -> Option<Vec<u8>> {
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 4096];

    let header_end = loop {
        if let Some(pos) = find_header_end(&buf) {
            break pos;
        }
        if buf.len() >= MAX_RESPONSE_BYTES {
            return None;
        }
        let n = stream.read(&mut tmp).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&tmp[..n]);
    };

    let head_str = std::str::from_utf8(&buf[..header_end]).ok()?;
    let mut lines = head_str.split("\r\n");
    let status_line = lines.next()?;
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    if !(200..300).contains(&status_code) {
        return None;
    }

    let mut content_length: Option<usize> = None;
    let mut is_chunked = false;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            let name = name.trim();
            let value = value.trim();
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.parse::<usize>().ok();
            } else if name.eq_ignore_ascii_case("transfer-encoding")
                && value.to_ascii_lowercase().contains("chunked")
            {
                is_chunked = true;
            }
        }
    }

    let body_start = header_end + 4;
    if let Some(len) = content_length {
        if len > MAX_RESPONSE_BYTES {
            return None;
        }
        while buf.len() < body_start + len {
            let n = stream.read(&mut tmp).await.ok()?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..n]);
        }
        if buf.len() < body_start + len {
            return None;
        }
        return Some(buf[body_start..body_start + len].to_vec());
    }

    loop {
        if is_chunked {
            if let Some(decoded) = decode_chunked(&buf[body_start..]) {
                return Some(decoded);
            }
        }
        if buf.len() >= MAX_RESPONSE_BYTES {
            return None;
        }
        let n = stream.read(&mut tmp).await.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }

    if is_chunked {
        decode_chunked(&buf[body_start..])
    } else {
        Some(buf[body_start..].to_vec())
    }
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn decode_chunked(mut data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let crlf = data.windows(2).position(|w| w == b"\r\n")?;
        let size_line = std::str::from_utf8(&data[..crlf]).ok()?;
        let size_hex = size_line.split(';').next()?.trim();
        let chunk_len = usize::from_str_radix(size_hex, 16).ok()?;
        data = &data[crlf + 2..];
        if chunk_len == 0 {
            return Some(out);
        }
        if data.len() < chunk_len + 2 {
            return None;
        }
        out.extend_from_slice(&data[..chunk_len]);
        if &data[chunk_len..chunk_len + 2] != b"\r\n" {
            return None;
        }
        data = &data[chunk_len + 2..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;
    use velodesk_proto::{PrivacyConfig, UnlockCapabilityStatus};

    fn sample_device(direct_addr: &str, relay_url: Option<&str>) -> SavedDevice {
        SavedDevice {
            id: "dev-1".into(),
            name: "Workstation".into(),
            device_id: "123456789".into(),
            direct_addr: direct_addr.into(),
            relay_url: relay_url.map(str::to_string),
            access_code: String::new(),
            os: String::new(),
            monitor_count: 1,
            last_connected_ms: None,
            preferred_preset: "balanced".into(),
        }
    }

    fn sample_snapshot(host_name: &str, os: &str, monitor_count: usize) -> HostStatusSnapshot {
        let monitors = (0..monitor_count)
            .map(|i| MonitorInfo {
                id: i as u16,
                name: format!("Display {i}"),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                refresh_hz: 60,
                scale: 1.0,
                is_primary: i == 0,
                hdr_capable: false,
            })
            .collect();
        HostStatusSnapshot {
            device_id: "123456789".into(),
            host_name: host_name.into(),
            os: os.into(),
            listen_port: 19770,
            temp_code: "111222".into(),
            has_permanent_password: false,
            relay_url: None,
            monitors,
            encoders: vec!["mjpeg".into()],
            privacy: PrivacyConfig::default(),
            active_curtain: false,
            local_input_blocked: false,
            unlock_status: UnlockCapabilityStatus::default(),
            active_sessions: Vec::new(),
        }
    }

    #[test]
    fn parse_http_target_handles_variants() {
        assert_eq!(
            parse_http_target("127.0.0.1:19770", 19770),
            Some(("127.0.0.1:19770".into(), "127.0.0.1:19770".into()))
        );
        assert_eq!(
            parse_http_target("100.64.0.8", 19770),
            Some(("100.64.0.8:19770".into(), "100.64.0.8:19770".into()))
        );
        assert_eq!(
            parse_http_target("ws://10.0.0.5:19770/ws", 19770),
            Some(("10.0.0.5:19770".into(), "10.0.0.5:19770".into()))
        );
        assert_eq!(
            parse_http_target("http://relay.local:19780/", 19780),
            Some(("relay.local:19780".into(), "relay.local:19780".into()))
        );
        assert_eq!(parse_http_target("", 19770), None);
        assert_eq!(parse_http_target("https://example.com", 19780), None);
    }

    #[tokio::test]
    async fn probe_direct_parses_health_snapshot() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let snap = sample_snapshot("Lab-PC", "windows", 3);
        let body = serde_json::to_string(&snap).unwrap();

        let srv = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut req_buf = [0u8; 512];
                let _ = sock.read(&mut req_buf).await;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let dev = sample_device(&addr.to_string(), None);
        let res = probe_device(&dev).await;
        match res {
            DeviceProbeState::Online {
                os,
                monitor_count,
                host_name,
                ..
            } => {
                assert_eq!(os, "windows");
                assert_eq!(monitor_count, 3);
                assert_eq!(host_name, "Lab-PC");
            }
            other => panic!("expected Online, got {other:?}"),
        }
        srv.abort();
    }

    #[tokio::test]
    async fn probe_relay_only_queries_api_devices() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let body = serde_json::json!([
            {
                "device_id": "123456789",
                "host_name": "Relay-Host",
                "os": "linux",
                "monitors": [
                    { "id": 0, "name": "eDP-1", "x": 0, "y": 0, "width": 1920, "height": 1080, "refresh_hz": 60, "scale": 1.0, "is_primary": true, "hdr_capable": false },
                    { "id": 1, "name": "HDMI-1", "x": 1920, "y": 0, "width": 2560, "height": 1440, "refresh_hz": 60, "scale": 1.0, "is_primary": false, "hdr_capable": false }
                ],
                "listen_port": 19770
            }
        ])
        .to_string();

        let srv = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut req_buf = [0u8; 512];
                let n = sock.read(&mut req_buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&req_buf[..n]);
                assert!(req.starts_with("GET /api/devices HTTP/1.1"));
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let dev = sample_device("", Some(&format!("ws://{addr}")));
        let res = probe_device(&dev).await;
        match res {
            DeviceProbeState::Online {
                os,
                monitor_count,
                host_name,
                ..
            } => {
                assert_eq!(os, "linux");
                assert_eq!(monitor_count, 2);
                assert_eq!(host_name, "Relay-Host");
            }
            other => panic!("expected Online, got {other:?}"),
        }
        srv.abort();
    }

    #[tokio::test]
    async fn probe_unreachable_returns_offline() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);

        let dev = sample_device(&addr.to_string(), None);
        assert_eq!(probe_device(&dev).await, DeviceProbeState::Offline);
    }
}
