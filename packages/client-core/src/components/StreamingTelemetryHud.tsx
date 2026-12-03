import React from "react";
import { DecoderStats } from "../lib/decoder";
import {
  CompressionMode,
  EncoderTelemetry,
  MonitorInfo,
  StreamConfig,
  TelemetryMode,
} from "../lib/types";

export interface StreamingTelemetryHudProps {
  mode: TelemetryMode;
  monitor: MonitorInfo;
  config?: StreamConfig;
  telemetry: EncoderTelemetry | null;
  decoderStats: DecoderStats;
  rttMs: number | null;
  jitterMs: number | null;
  sessionElapsedSec: number;
  bytesReceived: number;
  transportLabel: string;
  compactPosition?: "mobile" | "desktop";
}

function formatElapsedHms(totalSec: number): string {
  const s = Math.max(0, Math.floor(totalSec));
  const hh = String(Math.floor(s / 3600)).padStart(2, "0");
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

function formatRatePair(actualKbps: number, targetKbps?: number): string {
  const formatSingle = (kbps: number) => {
    if (kbps >= 1000) return `${(kbps / 1000).toFixed(2)} Mbps`;
    return `${Math.round(kbps)} Kbps`;
  };
  if (targetKbps && targetKbps > 0) {
    if (actualKbps >= 1000 || targetKbps >= 1000) {
      return `${(actualKbps / 1000).toFixed(2)} / ${(targetKbps / 1000).toFixed(1)} Mbps`;
    }
    return `${Math.round(actualKbps)} / ${Math.round(targetKbps)} Kbps`;
  }
  return formatSingle(actualKbps);
}

function formatTrafficMb(bytes: number): string {
  if (!bytes || bytes <= 0) return "0.0 MB";
  const mb = bytes / (1024 * 1024);
  if (mb >= 1024) {
    return `${(mb / 1024).toFixed(2)} GB`;
  }
  return `${mb.toFixed(1)} MB`;
}

function formatCompressionLabel(
  mode: CompressionMode | undefined,
  codec: string | undefined,
): string {
  if (mode === "high_efficiency") return "HEVC Eff";
  if (mode === "crisp_text") return "H.264 文字";
  if (mode === "compat_mjpeg" || codec === "mjpeg") return "MJPEG";
  if (codec === "hevc" || codec === "hevc_hdr10") return "HEVC";
  return "H.264 ULL";
}

function formatResolutionTag(height: number): string {
  if (height >= 2100) return "4K";
  if (height >= 1400) return "1440P";
  if (height >= 1040) return "1080P";
  if (height >= 700) return "720P";
  return `${height}P`;
}

export const StreamingTelemetryHud: React.FC<StreamingTelemetryHudProps> = ({
  mode,
  monitor,
  config,
  telemetry,
  decoderStats,
  rttMs,
  jitterMs,
  sessionElapsedSec,
  bytesReceived,
  transportLabel,
  compactPosition = "mobile",
}) => {
  const actualFps = telemetry ? telemetry.actual_fps : decoderStats.decodedFps;
  const targetFps = telemetry?.target_fps ?? config?.fps ?? monitor.refresh_hz ?? 60;
  const actualKbps = telemetry?.actual_kbps ?? 0;
  const targetKbps = telemetry?.target_kbps ?? config?.bitrate_kbps;
  const effectiveCompression =
    telemetry?.compression ?? config?.compression ?? "low_latency";
  const effectiveCodec = telemetry?.codec ?? config?.codec;
  const encoderName = telemetry?.encoder_name || "--";
  const captureMs = telemetry?.capture_ms ?? 0;
  const encodeMs = telemetry?.encode_ms ?? 0;
  const decodeMs = decoderStats.decodeMs;
  const lossPct = telemetry?.loss_pct ?? 0;
  const srcW = telemetry?.src_width || monitor.width;
  const srcH = telemetry?.src_height || monitor.height;
  const outW = telemetry?.width || config?.target_width || monitor.width;
  const outH = telemetry?.height || config?.target_height || monitor.height;

  const rttColorClass =
    rttMs === null
      ? "text-white/85"
      : rttMs >= 150
        ? "text-rose-400"
        : rttMs >= 60
          ? "text-amber-400"
          : "text-emerald-400";

  const lossColorClass =
    lossPct > 1 ? "text-rose-400 font-semibold" : "text-white/75";

  if (mode === "compact") {
    return (
      <div
        className={`pointer-events-none absolute z-10 flex flex-col font-mono text-[11px] leading-[1.45] text-white/85 drop-shadow-[0_1px_2px_rgba(0,0,0,0.95)] tabular-nums select-none ${
          compactPosition === "mobile"
            ? "top-4 left-2.5"
            : "top-3 left-3 rounded-xl bg-black/55 px-2.5 py-1.5 backdrop-blur-sm border border-white/10"
        }`}
      >
        <span>{formatElapsedHms(sessionElapsedSec)}</span>
        <span>{transportLabel}</span>
        <span>
          {actualFps.toFixed(1)} / {targetFps} fps
        </span>
        <span>{formatRatePair(actualKbps, targetKbps)}</span>
        <span className={rttColorClass}>
          {rttMs !== null ? `${rttMs} ms` : "-- ms"}
          {jitterMs !== null ? ` ±${jitterMs} ms` : ""}
        </span>
        <span>
          {formatResolutionTag(outH)} · 屏#{monitor.id + 1}
        </span>
      </div>
    );
  }

  return (
    <div
      className={`pointer-events-none absolute z-10 flex max-w-[260px] flex-col gap-0.5 rounded-xl border border-white/10 bg-black/55 px-2.5 py-2 font-mono text-[10.5px] leading-[1.38] text-white/85 shadow-lg backdrop-blur-sm drop-shadow-[0_1px_2px_rgba(0,0,0,0.85)] tabular-nums select-none ${
        compactPosition === "mobile" ? "top-3 left-2.5" : "top-3 left-3"
      }`}
    >
      {/* 1. Elapsed + Link Badge */}
      <div className="flex items-center justify-between gap-2 text-white">
        <span className="font-semibold">{formatElapsedHms(sessionElapsedSec)}</span>
        <span className="rounded bg-[#00D4B8]/20 px-1.5 py-0.2 text-[9.5px] text-[#00D4B8]">
          {transportLabel}
        </span>
      </div>

      {/* 2. FPS + Static Throttle */}
      <div className="flex items-center gap-1.5">
        <span>
          {actualFps.toFixed(1)} / {targetFps} fps
        </span>
        {telemetry?.static_throttled && (
          <span className="rounded bg-amber-500/20 px-1 py-0.2 text-[9px] text-amber-300">
            静默省流
          </span>
        )}
      </div>

      {/* 3. Bitrate live vs target */}
      <div>{formatRatePair(actualKbps, targetKbps)}</div>

      {/* 4. Compression & Encoder */}
      <div className="truncate text-sky-300">
        {formatCompressionLabel(effectiveCompression, effectiveCodec)} · {encoderName}
      </div>

      {/* 5. Decoder */}
      <div className="text-white/75">{decoderStats.decoderEngine}</div>

      {/* 6. RTT + Jitter */}
      <div className={rttColorClass}>
        RTT {rttMs !== null ? `${rttMs} ms` : "-- ms"}
        {jitterMs !== null ? ` ±${jitterMs} ms` : ""}
      </div>

      {/* 7. Pipeline Breakdown */}
      <div className="text-white/80">
        Cap {captureMs.toFixed(1)} · Enc {encodeMs.toFixed(1)} · Dec {decodeMs.toFixed(1)} ms
      </div>

      {/* 8. Drop / Loss rate */}
      <div className={lossColorClass}>
        {lossPct.toFixed(1)}% loss
        {telemetry?.dropped_frames ? ` (${telemetry.dropped_frames} drop)` : ""}
      </div>

      {/* 9. Resolution & Screen */}
      <div className="truncate text-white/80">
        {srcW}x{srcH} -&gt; {outW}x{outH} · 屏#{monitor.id + 1}
      </div>

      {/* 10. Cumulative Traffic */}
      <div className="text-white/70">流量 {formatTrafficMb(bytesReceived)}</div>
    </div>
  );
};
