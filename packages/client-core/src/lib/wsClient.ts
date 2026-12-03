import { detectWebCodecsSupport, parseBinaryFrame, ParsedBinaryFrame } from "./decoder";
import {
  AppIsolationStatusPayload,
  EncoderTelemetry,
  IsolateMode,
  MacroStep,
  MonitorInfo,
  PrivacyConfig,
  PrivacyStatusPayload,
  StreamConfig,
  SystemActionKind,
  TermExitPayload,
  TermOutputPayload,
  UnlockCapabilityStatus,
  ViewOnlyStatusPayload,
  WindowInfo,
} from "./types";

export interface AuthOkPayload {
  host_id: string;
  host_name: string;
  os: string;
  monitors: MonitorInfo[];
  encoders: string[];
  privacy: PrivacyConfig;
  unlock_status: UnlockCapabilityStatus;
}

export interface RemoteClientCallbacks {
  onAuthOk?: (payload: AuthOkPayload) => void;
  onAuthError?: (reason: string) => void;
  onFrame?: (monitorId: number, frame: ParsedBinaryFrame) => void;
  onTelemetry?: (telemetry: EncoderTelemetry) => void;
  onPrivacyStatus?: (status: PrivacyStatusPayload) => void;
  onViewOnlyStatus?: (status: ViewOnlyStatusPayload) => void;
  onTermOutput?: (payload: TermOutputPayload) => void;
  onTermExit?: (payload: TermExitPayload) => void;
  onWindowList?: (windows: WindowInfo[]) => void;
  onAppIsolationStatus?: (status: AppIsolationStatusPayload) => void;
  onClipboard?: (text: string) => void;
  onRttMs?: (rttMs: number, jitterMs: number) => void;
  onJitterMs?: (jitterMs: number) => void;
  onReconnecting?: (attempt: number, maxAttempts: number) => void;
  onReconnected?: () => void;
  onClose?: (reason: string) => void;
}

const CONNECT_TIMEOUT_MS = 8000;
const MAX_RECONNECT_ATTEMPTS = 5;
const RECONNECT_BASE_DELAY_MS = 1000;
const RECONNECT_MAX_DELAY_MS = 8000;

export class RemoteWsClient {
  private ws: WebSocket | null = null;
  private callbacks: RemoteClientCallbacks;
  private pingTimer: number | null = null;
  private connectTimer: number | null = null;
  private reconnectTimer: number | null = null;
  private seq = 1;
  private currentUrl = "";
  private currentAccessCode = "";
  private currentClientName = "VeloDesk-Client";
  private opened = false;
  private authenticated = false;
  private hasAuthenticatedOnce = false;
  private manualClosed = false;
  private settledError = false;
  private reconnectAttempt = 0;
  private bytesReceived = 0;
  private connectedSinceMs: number | null = null;
  private lastActivityMs = 0;
  private lastRttMs: number | null = null;
  private jitterMs = 0;
  private clientCaps = { h264: false, hevc: false };

  constructor(callbacks: RemoteClientCallbacks) {
    this.callbacks = callbacks;
  }

  public getBytesReceived(): number {
    return this.bytesReceived;
  }

  public getConnectedSinceMs(): number | null {
    return this.connectedSinceMs;
  }

  public getLastActivityMs(): number {
    return this.lastActivityMs;
  }

  public isConnected(): boolean {
    return Boolean(this.ws && this.ws.readyState === WebSocket.OPEN && this.authenticated);
  }

  public isReconnecting(): boolean {
    return this.reconnectAttempt > 0 && !this.manualClosed && !this.authenticated;
  }

  public getJitterMs(): number {
    return Math.round(this.jitterMs);
  }

  public getClientCapabilities(): { h264: boolean; hevc: boolean } {
    return { ...this.clientCaps };
  }

  public sendPingNow(): void {
    this.send({
      type: "ping",
      seq: this.seq++,
      client_ts_ms: Date.now(),
    });
  }

  public getSessionElapsedSec(): number {
    if (this.connectedSinceMs === null) return 0;
    return Math.max(0, Math.floor((Date.now() - this.connectedSinceMs) / 1000));
  }

  public reconnectNow(): void {
    if (this.manualClosed || !this.currentUrl || !this.hasAuthenticatedOnce) return;
    this.clearReconnectTimer();
    this.closeActiveSocketOnly();
    void this.openSocket();
  }

  public async connect(wsUrl: string, accessCode: string, clientName = "VeloDesk-Client") {
    this.close();
    this.manualClosed = false;
    this.hasAuthenticatedOnce = false;
    this.reconnectAttempt = 0;
    this.currentUrl = wsUrl;
    this.currentAccessCode = accessCode;
    this.currentClientName = clientName;
    this.bytesReceived = 0;
    this.connectedSinceMs = null;
    this.lastActivityMs = 0;
    this.lastRttMs = null;
    this.jitterMs = 0;

    let caps = { h264: false, hevc: false };
    try {
      caps = await detectWebCodecsSupport();
    } catch {
      // Fallback safely on WebViews without WebCodecs
    }
    this.clientCaps = caps;

    if (this.manualClosed) return;
    this.openSocket();
  }

  private openSocket() {
    this.clearReconnectTimer();
    this.closeActiveSocketOnly();
    this.opened = false;
    this.authenticated = false;
    this.settledError = false;

    const wsUrl = this.currentUrl;
    const accessCode = this.currentAccessCode;
    const clientName = this.currentClientName;
    const caps = this.clientCaps;

    let ws: WebSocket;
    try {
      ws = new WebSocket(wsUrl);
    } catch (err) {
      const detail = err instanceof Error ? err.message : String(err);
      this.settledError = true;
      if (this.hasAuthenticatedOnce) {
        this.scheduleReconnectOrFail(
          `无法重建连接 ${wsUrl}（${detail}）`,
        );
      } else {
        this.callbacks.onAuthError?.(
          `无法创建连接 ${wsUrl}（地址格式无效或被安全策略拦截：${detail}）`,
        );
      }
      return;
    }

    ws.binaryType = "arraybuffer";
    this.ws = ws;
    let socketEnded = false;

    this.connectTimer = window.setTimeout(() => {
      if (this.ws !== ws || this.opened || this.settledError || socketEnded) return;
      socketEnded = true;
      this.settledError = true;
      this.stopTimers();
      try {
        ws.onopen = null;
        ws.onmessage = null;
        ws.onerror = null;
        ws.onclose = null;
        ws.close();
      } catch {
        // ignore close error
      }
      if (this.ws === ws) {
        this.ws = null;
      }
      const timeoutMsg =
        `连接超时（8 秒未响应）：${wsUrl}（请确认电脑端已运行、端口 19770 已放行且 Tailscale/局域网互通）`;
      if (this.hasAuthenticatedOnce) {
        this.scheduleReconnectOrFail(timeoutMsg);
      } else {
        this.callbacks.onAuthError?.(timeoutMsg);
      }
    }, CONNECT_TIMEOUT_MS);

    ws.onopen = () => {
      if (this.ws !== ws || this.settledError || this.manualClosed) return;
      this.opened = true;
      this.lastActivityMs = Date.now();
      this.clearConnectTimer();
      this.send({
        type: "auth",
        access_code: accessCode,
        client_name: clientName,
        capabilities: {
          webcodecs_h264: caps.h264,
          webcodecs_hevc: caps.hevc,
          hdr_display: window.matchMedia?.("(dynamic-range: high)")?.matches ?? false,
        },
      });
      this.pingTimer = window.setInterval(() => {
        this.send({
          type: "ping",
          seq: this.seq++,
          client_ts_ms: Date.now(),
        });
      }, 2000);
    };

    ws.onmessage = (ev) => {
      if (this.ws !== ws || this.manualClosed) return;
      this.lastActivityMs = Date.now();
      if (ev.data instanceof ArrayBuffer) {
        this.bytesReceived += ev.data.byteLength;
        const parsed = parseBinaryFrame(ev.data);
        if (parsed) {
          this.callbacks.onFrame?.(parsed.header.monitorId, parsed);
        }
        return;
      }

      if (typeof ev.data === "string") {
        this.bytesReceived += ev.data.length;
        try {
          const msg = JSON.parse(ev.data);
          switch (msg.type) {
            case "auth_ok": {
              const wasReconnect = this.hasAuthenticatedOnce && this.reconnectAttempt > 0;
              this.authenticated = true;
              this.hasAuthenticatedOnce = true;
              this.reconnectAttempt = 0;
              if (this.connectedSinceMs === null) {
                this.connectedSinceMs = Date.now();
              }
              this.callbacks.onAuthOk?.(msg as AuthOkPayload);
              if (wasReconnect) {
                this.callbacks.onReconnected?.();
              }
              break;
            }
            case "auth_error":
              this.settledError = true;
              this.hasAuthenticatedOnce = false;
              this.reconnectAttempt = 0;
              this.clearReconnectTimer();
              this.callbacks.onAuthError?.(
                `认证失败（${wsUrl}）：${msg.reason || "访问密码或验证码错误"}`,
              );
              break;
            case "encoder_telemetry":
              this.callbacks.onTelemetry?.(msg as EncoderTelemetry);
              break;
            case "privacy_status":
              this.callbacks.onPrivacyStatus?.(msg as PrivacyStatusPayload);
              break;
            case "view_only_status":
              this.callbacks.onViewOnlyStatus?.({ enabled: Boolean(msg.enabled) });
              break;
            case "term_output":
              this.callbacks.onTermOutput?.({
                term_id: String(msg.term_id || ""),
                data: String(msg.data || ""),
              });
              break;
            case "term_exit":
              this.callbacks.onTermExit?.({
                term_id: String(msg.term_id || ""),
                code: typeof msg.code === "number" ? msg.code : 0,
              });
              break;
            case "window_list":
              this.callbacks.onWindowList?.(Array.isArray(msg.windows) ? msg.windows : []);
              break;
            case "app_isolation_status":
              this.callbacks.onAppIsolationStatus?.(msg as AppIsolationStatusPayload);
              break;
            case "clipboard_sync":
              this.callbacks.onClipboard?.(msg.text || "");
              break;
            case "pong":
              if (typeof msg.client_ts_ms === "number") {
                const rtt = Math.max(0, Date.now() - msg.client_ts_ms);
                if (this.lastRttMs !== null) {
                  const diff = Math.abs(rtt - this.lastRttMs);
                  this.jitterMs =
                    this.jitterMs === 0 ? diff : this.jitterMs * 0.75 + diff * 0.25;
                }
                this.lastRttMs = rtt;
                const roundedJitter = Math.round(this.jitterMs);
                this.callbacks.onRttMs?.(rtt, roundedJitter);
                this.callbacks.onJitterMs?.(roundedJitter);
              }
              break;
          }
        } catch {
          // ignore malformed JSON
        }
      }
    };

    ws.onclose = (ev) => {
      if (this.ws !== ws || socketEnded) return;
      socketEnded = true;
      this.stopTimers();
      this.ws = null;
      if (this.manualClosed || this.settledError) return;
      if (this.hasAuthenticatedOnce) {
        this.authenticated = false;
        this.scheduleReconnectOrFail(
          `远程连接已断开：${this.currentUrl}（状态码 ${ev.code}${ev.reason ? ` · ${ev.reason}` : ""}）`,
        );
      } else if (!this.opened) {
        this.settledError = true;
        this.callbacks.onAuthError?.(
          `无法连接 ${this.currentUrl}（状态码 ${ev.code}，请确认电脑端已运行且 Tailscale/局域网互通）`,
        );
      } else {
        this.settledError = true;
        this.callbacks.onAuthError?.(
          `连接在握手认证前被关闭：${this.currentUrl}（状态码 ${ev.code}${ev.reason ? ` · ${ev.reason}` : ""}）`,
        );
      }
    };

    ws.onerror = () => {
      if (this.ws !== ws || this.settledError || socketEnded) return;
      socketEnded = true;
      this.stopTimers();
      try {
        ws.onopen = null;
        ws.onmessage = null;
        ws.onerror = null;
        ws.onclose = null;
        ws.close();
      } catch {
        // ignore
      }
      if (this.ws === ws) {
        this.ws = null;
      }
      if (this.manualClosed) return;
      if (this.hasAuthenticatedOnce) {
        this.authenticated = false;
        this.scheduleReconnectOrFail(
          `网络传输异常：${this.currentUrl}（请检查当前网络稳定性）`,
        );
      } else if (!this.opened) {
        this.settledError = true;
        this.callbacks.onAuthError?.(
          `无法连接 ${this.currentUrl}（请确认电脑端已运行且 Tailscale/局域网互通）`,
        );
      } else {
        this.settledError = true;
        this.callbacks.onAuthError?.(
          `连接在握手阶段出现网络异常：${this.currentUrl}`,
        );
      }
    };
  }

  private scheduleReconnectOrFail(finalReason: string) {
    if (this.manualClosed) return;
    if (this.reconnectAttempt >= MAX_RECONNECT_ATTEMPTS) {
      this.settledError = true;
      this.callbacks.onClose?.(
        `${finalReason}（已自动重连 ${MAX_RECONNECT_ATTEMPTS} 次仍未恢复）`,
      );
      return;
    }
    this.reconnectAttempt += 1;
    const delayMs = Math.min(
      RECONNECT_MAX_DELAY_MS,
      RECONNECT_BASE_DELAY_MS * Math.pow(2, this.reconnectAttempt - 1),
    );
    this.callbacks.onReconnecting?.(this.reconnectAttempt, MAX_RECONNECT_ATTEMPTS);
    this.clearReconnectTimer();
    this.reconnectTimer = window.setTimeout(() => {
      this.reconnectTimer = null;
      if (this.manualClosed) return;
      this.openSocket();
    }, delayMs);
  }

  public send(msg: Record<string, unknown>) {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(msg));
    }
  }

  public subscribeMonitor(config: StreamConfig) {
    this.send({ type: "subscribe_monitor", config });
  }

  public unsubscribeMonitor(monitorId: number) {
    this.send({ type: "unsubscribe_monitor", monitor_id: monitorId });
  }

  public updateStreamConfig(config: StreamConfig) {
    this.send({ type: "update_stream_config", config });
  }

  public requestKeyframe(monitorId: number) {
    this.send({ type: "request_keyframe", monitor_id: monitorId });
  }

  public sendMouseMove(
    monitorId: number,
    normX: number,
    normY: number,
    relativeMode = false,
    relativeDx = 0,
    relativeDy = 0,
  ) {
    this.send({
      type: "mouse_move",
      monitor_id: monitorId,
      norm_x: normX,
      norm_y: normY,
      relative_dx: relativeDx,
      relative_dy: relativeDy,
      relative_mode: relativeMode,
    });
  }

  public sendMouseButton(
    monitorId: number,
    button: "left" | "right" | "middle" | "back" | "forward",
    down: boolean,
    normX: number,
    normY: number,
  ) {
    this.send({
      type: "mouse_button",
      monitor_id: monitorId,
      button,
      down,
      norm_x: normX,
      norm_y: normY,
    });
  }

  public sendMouseWheel(monitorId: number, deltaX: number, deltaY: number) {
    this.send({
      type: "mouse_wheel",
      monitor_id: monitorId,
      delta_x: deltaX,
      delta_y: deltaY,
    });
  }

  public sendKeyEvent(code: string, down: boolean) {
    this.send({ type: "key_event", code, down });
  }

  public sendShortcutCombo(keys: string[], holdMs = 50) {
    this.send({ type: "shortcut_combo", keys, hold_ms: holdMs });
  }

  public sendMacroSequence(steps: MacroStep[]) {
    this.send({ type: "macro_sequence", steps });
  }

  public sendTextInput(text: string) {
    this.send({ type: "text_input", text });
  }

  public sendSystemAction(action: SystemActionKind) {
    this.send({ type: "system_action", action });
  }

  public updatePrivacy(config: PrivacyConfig) {
    this.send({ type: "update_privacy", config });
  }

  public setViewOnly(enabled: boolean) {
    this.send({ type: "set_view_only", enabled });
  }

  public termOpen(termId: string, cols: number, rows: number, shell?: string | null) {
    this.send({
      type: "term_open",
      term_id: termId,
      cols,
      rows,
      shell: shell ?? null,
    });
  }

  public termInput(termId: string, data: string) {
    this.send({ type: "term_input", term_id: termId, data });
  }

  public termResize(termId: string, cols: number, rows: number) {
    this.send({ type: "term_resize", term_id: termId, cols, rows });
  }

  public termClose(termId: string) {
    this.send({ type: "term_close", term_id: termId });
  }

  public listWindows() {
    this.send({ type: "list_windows" });
  }

  public isolateApp(windowId: number, mode: IsolateMode) {
    this.send({
      type: "isolate_app",
      window_id: windowId,
      mode,
    });
  }

  public restoreApp(windowId?: number | null) {
    this.send({
      type: "restore_app",
      window_id: windowId ?? null,
    });
  }

  public syncClipboard(text: string) {
    this.send({ type: "clipboard_sync", text });
  }

  private clearReconnectTimer() {
    if (this.reconnectTimer !== null) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
  }

  private clearConnectTimer() {
    if (this.connectTimer !== null) {
      clearTimeout(this.connectTimer);
      this.connectTimer = null;
    }
  }

  private stopTimers() {
    this.clearConnectTimer();
    if (this.pingTimer !== null) {
      clearInterval(this.pingTimer);
      this.pingTimer = null;
    }
  }

  private closeActiveSocketOnly() {
    this.stopTimers();
    if (this.ws) {
      this.ws.onopen = null;
      this.ws.onmessage = null;
      this.ws.onclose = null;
      this.ws.onerror = null;
      try {
        this.ws.close();
      } catch {
        // ignore
      }
      this.ws = null;
    }
  }

  public close() {
    this.manualClosed = true;
    this.reconnectAttempt = 0;
    this.clearReconnectTimer();
    this.closeActiveSocketOnly();
  }
}
