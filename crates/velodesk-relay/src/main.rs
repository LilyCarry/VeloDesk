use anyhow::Result;
use axum::extract::ws::{Message, WebSocket};
use axum::extract::{Path, State, WebSocketUpgrade};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, oneshot};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;
use uuid::Uuid;
use velodesk_proto::MonitorInfo;

#[derive(Parser, Debug)]
#[command(name = "velodesk-relay", about = "VeloDesk rendezvous & WebSocket relay server")]
struct Args {
    #[arg(long, default_value_t = 19780)]
    port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HostRegistration {
    device_id: String,
    host_name: String,
    os: String,
    monitors: Vec<MonitorInfo>,
    listen_port: u16,
}

struct RegisteredHost {
    info: HostRegistration,
    ctrl_tx: mpsc::Sender<String>,
}

struct RelayState {
    hosts: Mutex<HashMap<String, RegisteredHost>>,
    pending_tunnels: Mutex<HashMap<String, oneshot::Sender<WebSocket>>>,
}

impl RelayState {
    fn new() -> Self {
        Self {
            hosts: Mutex::new(HashMap::new()),
            pending_tunnels: Mutex::new(HashMap::new()),
        }
    }
}

struct NoDelayTcpListener(tokio::net::TcpListener);

impl axum::serve::Listener for NoDelayTcpListener {
    type Io = tokio::net::TcpStream;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            match self.0.accept().await {
                Ok((stream, addr)) => {
                    let _ = stream.set_nodelay(true);
                    return (stream, addr);
                }
                Err(e) => {
                    warn!("relay tcp accept error: {e}");
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                }
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.0.local_addr()
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();
    let state = Arc::new(RelayState::new());
    let app = build_relay_router(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], args.port));
    let listener = NoDelayTcpListener(tokio::net::TcpListener::bind(addr).await?);
    info!("VeloDesk Relay listening on ws://{addr} (TCP_NODELAY)");
    axum::serve(listener, app).await?;
    Ok(())
}

fn build_relay_router(state: Arc<RelayState>) -> Router {
    Router::new()
        .route("/health", get(health).options(cors_options))
        .route("/api/devices", get(list_devices).options(cors_options))
        .route("/ws/host/{device_id}", get(host_ws))
        .route("/ws/client/{device_id}", get(client_ws))
        .route("/ws/tunnel/{channel_id}", get(tunnel_ws))
        .with_state(state)
}

fn cors_headers() -> [(axum::http::HeaderName, &'static str); 4] {
    [
        (axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (axum::http::header::ACCESS_CONTROL_ALLOW_METHODS, "GET, OPTIONS"),
        (axum::http::header::ACCESS_CONTROL_ALLOW_HEADERS, "*"),
        (axum::http::header::CACHE_CONTROL, "no-store"),
    ]
}

async fn cors_options() -> impl IntoResponse {
    (axum::http::StatusCode::NO_CONTENT, cors_headers())
}

async fn health(State(state): State<Arc<RelayState>>) -> impl IntoResponse {
    let count = state.hosts.lock().unwrap().len();
    (
        cors_headers(),
        Json(serde_json::json!({ "status": "ok", "online_hosts": count })),
    )
}

async fn list_devices(State(state): State<Arc<RelayState>>) -> impl IntoResponse {
    let items: Vec<HostRegistration> = state
        .hosts
        .lock()
        .unwrap()
        .values()
        .map(|h| h.info.clone())
        .collect();
    (cors_headers(), Json(items))
}

async fn host_ws(
    Path(device_id): Path<String>,
    ws: WebSocketUpgrade,
    State(state): State<Arc<RelayState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| async move {
        let (mut tx, mut rx) = socket.split();
        let (ctrl_tx, mut ctrl_rx) = mpsc::channel::<String>(32);

        let writer = tokio::spawn(async move {
            while let Some(msg) = ctrl_rx.recv().await {
                if tx.send(Message::Text(msg.into())).await.is_err() {
                    break;
                }
            }
        });

        while let Some(Ok(msg)) = rx.next().await {
            if let Message::Text(txt) = msg {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt) {
                    if val.get("type").and_then(|v| v.as_str()) == Some("register") {
                        if let Ok(reg) = serde_json::from_value::<HostRegistration>(val) {
                            info!("host registered: {} ({})", reg.device_id, reg.host_name);
                            state.hosts.lock().unwrap().insert(
                                device_id.clone(),
                                RegisteredHost {
                                    info: reg,
                                    ctrl_tx: ctrl_tx.clone(),
                                },
                            );
                        }
                    }
                }
            }
        }

        state.hosts.lock().unwrap().remove(&device_id);
        writer.abort();
        info!("host disconnected: {device_id}");
    })
}

async fn client_ws(
    Path(device_id): Path<String>,
    ws: WebSocketUpgrade,
    State(state): State<Arc<RelayState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |mut client_socket| async move {
        let ctrl_tx = {
            let hosts = state.hosts.lock().unwrap();
            hosts.get(&device_id).map(|h| h.ctrl_tx.clone())
        };

        let Some(ctrl_tx) = ctrl_tx else {
            let _ = client_socket
                .send(Message::Text(
                    serde_json::json!({
                        "type": "auth_error",
                        "reason": "目标设备不在线或未连接中继服务器"
                    })
                    .to_string()
                    .into(),
                ))
                .await;
            return;
        };

        let channel_id = Uuid::new_v4().to_string();
        let (tx, rx) = oneshot::channel();
        state
            .pending_tunnels
            .lock()
            .unwrap()
            .insert(channel_id.clone(), tx);

        let open_cmd = serde_json::json!({
            "type": "open_tunnel",
            "channel_id": channel_id,
        })
        .to_string();

        if ctrl_tx.send(open_cmd).await.is_err() {
            state.pending_tunnels.lock().unwrap().remove(&channel_id);
            return;
        }

        let Ok(Ok(host_tunnel)) =
            tokio::time::timeout(std::time::Duration::from_secs(10), rx).await
        else {
            state.pending_tunnels.lock().unwrap().remove(&channel_id);
            warn!("relay tunnel handshake timed out for {device_id}");
            return;
        };

        bridge_sockets(client_socket, host_tunnel).await;
    })
}

async fn tunnel_ws(
    Path(channel_id): Path<String>,
    ws: WebSocketUpgrade,
    State(state): State<Arc<RelayState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| async move {
        if let Some(tx) = state.pending_tunnels.lock().unwrap().remove(&channel_id) {
            let _ = tx.send(socket);
        }
    })
}

async fn bridge_sockets(a: WebSocket, b: WebSocket) {
    let (mut a_tx, mut a_rx) = a.split();
    let (mut b_tx, mut b_rx) = b.split();

    let a_to_b = async {
        while let Some(Ok(msg)) = a_rx.next().await {
            let is_close = matches!(msg, Message::Close(_));
            if b_tx.send(msg).await.is_err() || is_close {
                break;
            }
        }
    };

    let b_to_a = async {
        while let Some(Ok(msg)) = b_rx.next().await {
            let is_close = matches!(msg, Message::Close(_));
            if a_tx.send(msg).await.is_err() || is_close {
                break;
            }
        }
    };

    tokio::select! {
        _ = a_to_b => {},
        _ = b_to_a => {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn fetch_raw(addr: SocketAddr, req: &str) -> String {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.unwrap();
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[tokio::test]
    async fn relay_health_and_devices_include_cors_and_no_store() {
        let state = Arc::new(RelayState::new());
        let app = build_relay_router(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        for path in ["/health", "/api/devices"] {
            let resp = fetch_raw(
                addr,
                &format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"),
            )
            .await;
            let lower = resp.to_ascii_lowercase();
            assert!(resp.starts_with("HTTP/1.1 200"), "{path}: {resp}");
            assert!(lower.contains("access-control-allow-origin: *"), "{path}");
            assert!(lower.contains("cache-control: no-store"), "{path}");
        }

        srv.abort();
    }

    #[tokio::test]
    async fn relay_no_delay_tcp_listener_sets_tcp_nodelay_on_accept() {
        use axum::serve::Listener as _;

        let raw = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = raw.local_addr().unwrap();
        let mut listener = NoDelayTcpListener(raw);

        let client_fut = tokio::net::TcpStream::connect(addr);
        let (accept_res, client_res) = tokio::join!(listener.accept(), client_fut);
        let (server_stream, _peer) = accept_res;
        let _client_stream = client_res.unwrap();
        assert!(server_stream.nodelay().unwrap());
    }
}
