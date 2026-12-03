export type VideoCodec = "h264" | "hevc" | "hevc_hdr10" | "mjpeg";

export type CompressionMode =
  | "low_latency"
  | "high_efficiency"
  | "crisp_text"
  | "compat_mjpeg";

export type TelemetryMode = "detailed" | "compact";

export type StreamProfilePreset = "weak_net" | "balanced" | "dorm_lan" | "custom";

export type PlatformKind = "desktop" | "android" | "popout";

export type MobileInputMode = "touch" | "virtual_mouse";

export type OrientationMode = "landscape" | "portrait" | "auto";

export type SystemActionKind =
  | "lock_desktop"
  | "task_manager"
  | "reboot"
  | "shutdown"
  | "send_cad";

export interface MonitorInfo {
  id: number;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  refresh_hz: number;
  scale: number;
  is_primary: boolean;
  hdr_capable: boolean;
}

export interface StreamConfig {
  monitor_id: number;
  target_width: number;
  target_height: number;
  fps: number;
  bitrate_kbps: number;
  codec: VideoCodec;
  hdr: boolean;
  compression?: CompressionMode;
  window_id?: number | null;
}

export interface PrivacyConfig {
  black_screen_block_input: boolean;
  auto_lock_on_disconnect: boolean;
  auto_unlock_on_connect: boolean;
}

export interface UnlockCapabilityStatus {
  configured: boolean;
  supported: boolean;
  detail: string;
}

export interface ActiveSessionInfo {
  session_id: number;
  client_name: string;
  subscribed_monitors: number[];
}

export interface HostStatusSnapshot {
  device_id: string;
  host_name: string;
  os: string;
  listen_port: number;
  temp_code: string;
  has_permanent_password: boolean;
  relay_url: string | null;
  monitors: MonitorInfo[];
  encoders: string[];
  privacy: PrivacyConfig;
  active_curtain: boolean;
  local_input_blocked: boolean;
  unlock_status: UnlockCapabilityStatus;
  active_sessions: ActiveSessionInfo[];
}

export interface SavedDevice {
  id: string;
  name: string;
  device_id: string;
  direct_addr: string;
  relay_url: string | null;
  access_code: string;
  os: string;
  monitor_count: number;
  last_connected_ms: number | null;
  preferred_preset: StreamProfilePreset;
}

export interface MacroStep {
  keys: string[];
  hold_ms: number;
  delay_after_ms: number;
}

export interface ShortcutItem {
  id: string;
  label: string;
  accent: string;
  is_macro: boolean;
  keys: string[];
  hold_ms: number;
  steps: MacroStep[];
  pinned: boolean;
}

export interface EncoderTelemetry {
  monitor_id: number;
  actual_fps: number;
  actual_kbps: number;
  encode_ms: number;
  encoder_name: string;
  width: number;
  height: number;
  codec: VideoCodec;
  target_fps?: number;
  target_kbps?: number;
  capture_ms?: number;
  dropped_frames?: number;
  loss_pct?: number;
  compression?: CompressionMode;
  static_throttled?: boolean;
  src_width?: number;
  src_height?: number;
}

export interface PrivacyStatusPayload {
  active_curtain: boolean;
  local_input_blocked: boolean;
  config: PrivacyConfig;
  note: string | null;
}

export interface ViewOnlyStatusPayload {
  enabled: boolean;
}

export interface TermOutputPayload {
  term_id: string;
  data: string;
}

export interface TermExitPayload {
  term_id: string;
  code: number;
}

export interface WindowInfo {
  id: number;
  title: string;
  process_name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  monitor_id: number;
  is_minimized: boolean;
}

export type IsolateMode =
  | { kind: "move_to_monitor"; monitor_id: number; fullscreen: boolean }
  | { kind: "direct_window_capture" };

export interface AppIsolationStatusPayload {
  active_window_id: number | null;
  window_title: string | null;
  mode: IsolateMode | null;
  stream_monitor_id: number | null;
  note: string | null;
}

export interface SessionConnectionTarget {
  title: string;
  wsUrl: string;
  accessCode: string;
  preset: StreamProfilePreset;
  deviceId?: string;
  initialViewOnly?: boolean;
  initialOpenOverlay?: string;
  initialOpenPopover?: string;
  initialInputMode?: MobileInputMode;
  initialOrientation?: OrientationMode;
}

export function buildWsUrl(addrOrId: string, relayUrl?: string | null): string {
  const trimmed = addrOrId.trim();
  if (trimmed.startsWith("ws://") || trimmed.startsWith("wss://")) {
    return trimmed;
  }
  if (trimmed.includes(":")) {
    return `ws://${trimmed}/ws`;
  }
  if (trimmed.includes(".")) {
    return `ws://${trimmed}:19770/ws`;
  }
  const relayBase = (relayUrl || "ws://127.0.0.1:19780").replace(/\/$/, "");
  const cleanId = trimmed.replace(/\s+/g, "");
  return `${relayBase}/ws/client/${cleanId}`;
}

export interface MonitorTabState {
  monitorId: number;
  config: StreamConfig;
  preset: StreamProfilePreset;
}

export function isValidCompressionMode(val: unknown): val is CompressionMode {
  return (
    val === "low_latency" ||
    val === "high_efficiency" ||
    val === "crisp_text" ||
    val === "compat_mjpeg"
  );
}

export function defaultCompressionForCodec(codec: VideoCodec): CompressionMode {
  if (codec === "mjpeg") return "compat_mjpeg";
  if (codec === "hevc" || codec === "hevc_hdr10") return "high_efficiency";
  return "low_latency";
}

export function codecForCompression(
  compression: CompressionMode,
  hdr = false,
): VideoCodec {
  switch (compression) {
    case "compat_mjpeg":
      return "mjpeg";
    case "high_efficiency":
      return hdr ? "hevc_hdr10" : "hevc";
    case "crisp_text":
    case "low_latency":
    default:
      return hdr ? "hevc_hdr10" : "h264";
  }
}

export function sanitizeStreamConfig(
  config: StreamConfig,
  monitor?: MonitorInfo,
): StreamConfig {
  const rawW = Number.isFinite(config.target_width) && config.target_width > 0
    ? config.target_width
    : monitor?.width || 1920;
  const rawH = Number.isFinite(config.target_height) && config.target_height > 0
    ? config.target_height
    : monitor?.height || 1080;
  const clampedW = Math.max(320, Math.min(7680, Math.round(rawW / 2) * 2));
  const clampedH = Math.max(240, Math.min(4320, Math.round(rawH / 2) * 2));
  const clampedFps = Math.max(
    1,
    Math.min(144, Math.round(Number.isFinite(config.fps) ? config.fps : 60)),
  );
  const clampedBitrate = Math.max(
    250,
    Math.min(100000, Math.round(Number.isFinite(config.bitrate_kbps) ? config.bitrate_kbps : 6000)),
  );
  let codec: VideoCodec =
    config.codec === "h264" ||
    config.codec === "hevc" ||
    config.codec === "hevc_hdr10" ||
    config.codec === "mjpeg"
      ? config.codec
      : "h264";
  const compression: CompressionMode = isValidCompressionMode(config.compression)
    ? config.compression
    : defaultCompressionForCodec(codec);
  if (compression === "compat_mjpeg") {
    codec = "mjpeg";
  }
  const hdr = codec === "mjpeg" ? false : codec === "hevc_hdr10" ? true : Boolean(config.hdr);
  return {
    monitor_id: Math.max(0, Math.floor(config.monitor_id)),
    target_width: clampedW,
    target_height: clampedH,
    fps: clampedFps,
    bitrate_kbps: clampedBitrate,
    codec,
    hdr,
    compression,
    window_id: config.window_id ?? null,
  };
}

export function buildPresetConfig(
  monitor: MonitorInfo,
  preset: StreamProfilePreset,
  preferredCodec: VideoCodec = "h264",
  preferredCompression?: CompressionMode,
): StreamConfig {
  const compression = preferredCompression ?? defaultCompressionForCodec(preferredCodec);
  if (preset === "weak_net") {
    return sanitizeStreamConfig(
      {
        monitor_id: monitor.id,
        target_width: 1280,
        target_height: 720,
        fps: 30,
        bitrate_kbps: 1500,
        codec: preferredCodec,
        hdr: false,
        compression,
        window_id: null,
      },
      monitor,
    );
  }
  if (preset === "balanced") {
    const w = Math.min(monitor.width, 1920);
    const h = Math.round((w * monitor.height) / Math.max(1, monitor.width));
    return sanitizeStreamConfig(
      {
        monitor_id: monitor.id,
        target_width: w - (w % 2),
        target_height: h - (h % 2),
        fps: 60,
        bitrate_kbps: 6000,
        codec: preferredCodec,
        hdr: false,
        compression,
        window_id: null,
      },
      monitor,
    );
  }
  // dorm_lan / native high-rate
  return sanitizeStreamConfig(
    {
      monitor_id: monitor.id,
      target_width: monitor.width - (monitor.width % 2),
      target_height: monitor.height - (monitor.height % 2),
      fps: Math.min(Math.max(monitor.refresh_hz || 60, 60), 144),
      bitrate_kbps: 30000,
      codec: preferredCodec,
      hdr: false,
      compression,
      window_id: null,
    },
    monitor,
  );
}

export function formatDeviceId(id: string): string {
  const digits = id.replace(/\s+/g, "");
  if (digits.length === 9) {
    return `${digits.slice(0, 3)} ${digits.slice(3, 6)} ${digits.slice(6, 9)}`;
  }
  return id;
}
