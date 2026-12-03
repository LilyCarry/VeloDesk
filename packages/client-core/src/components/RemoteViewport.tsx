import React, { useEffect, useRef, useState } from "react";
import { CanvasVideoDecoder, DecoderStats, ParsedBinaryFrame } from "../lib/decoder";
import { EncoderTelemetry, MonitorInfo, StreamConfig, TelemetryMode } from "../lib/types";
import { StreamingTelemetryHud } from "./StreamingTelemetryHud";

export interface RemoteViewportProps {
  monitor: MonitorInfo;
  streamConfig?: StreamConfig;
  relativeMouse: boolean;
  viewOnly?: boolean;
  showTelemetry: boolean;
  telemetryMode?: TelemetryMode;
  telemetry: EncoderTelemetry | null;
  rttMs: number | null;
  jitterMs?: number | null;
  sessionElapsedSec?: number;
  bytesReceived?: number;
  transportLabel?: string;
  registerFrameSink: (
    monitorId: number,
    sink: (frame: ParsedBinaryFrame) => void,
  ) => () => void;
  registerDecoderReset?: (monitorId: number, resetFn: () => void) => () => void;
  onNeedKeyframe: (monitorId: number) => void;
  onFallbackToMjpeg?: (monitorId: number, reason: string) => void;
  onFrameRendered?: (monitorId: number) => void;
  onMouseMove: (
    monitorId: number,
    nx: number,
    ny: number,
    relativeMode: boolean,
    dx: number,
    dy: number,
  ) => void;
  onMouseButton: (
    monitorId: number,
    button: "left" | "right" | "middle" | "back" | "forward",
    down: boolean,
    nx: number,
    ny: number,
  ) => void;
  onMouseWheel: (monitorId: number, dx: number, dy: number) => void;
  onFocusViewport: (monitorId: number) => void;
}

function mapMouseButton(
  btn: number,
): "left" | "right" | "middle" | "back" | "forward" {
  switch (btn) {
    case 0:
      return "left";
    case 1:
      return "middle";
    case 2:
      return "right";
    case 3:
      return "back";
    case 4:
      return "forward";
    default:
      return "left";
  }
}

export const RemoteViewport: React.FC<RemoteViewportProps> = ({
  monitor,
  streamConfig,
  relativeMouse,
  viewOnly = false,
  showTelemetry,
  telemetryMode = "detailed",
  telemetry,
  rttMs,
  jitterMs = null,
  sessionElapsedSec = 0,
  bytesReceived = 0,
  transportLabel = "WS LAN · NoDelay",
  registerFrameSink,
  registerDecoderReset,
  onNeedKeyframe,
  onFallbackToMjpeg,
  onFrameRendered,
  onMouseMove,
  onMouseButton,
  onMouseWheel,
  onFocusViewport,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const decoderRef = useRef<CanvasVideoDecoder | null>(null);
  const [decoderStats, setDecoderStats] = useState<DecoderStats>({
    decodeMs: 0,
    decoderEngine: typeof VideoDecoder !== "undefined" ? "WebCodecs GPU" : "Canvas MJPEG",
    decodedFps: 0,
  });
  const callbacksRef = useRef({
    onNeedKeyframe,
    onFallbackToMjpeg,
    onFrameRendered,
  });
  callbacksRef.current = {
    onNeedKeyframe,
    onFallbackToMjpeg,
    onFrameRendered,
  };

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const ctx = canvas.getContext("2d", { alpha: false });
    if (ctx) {
      ctx.fillStyle = "#000000";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
    }

    let receivedFrame = false;
    let retryTimer: number | null = null;
    const clearRetryTimer = () => {
      if (retryTimer !== null) {
        clearTimeout(retryTimer);
        retryTimer = null;
      }
    };
    const scheduleKeyframeRetry = () => {
      receivedFrame = false;
      clearRetryTimer();
      retryTimer = window.setTimeout(() => {
        retryTimer = null;
        if (!receivedFrame) {
          callbacksRef.current.onNeedKeyframe(monitor.id);
        }
      }, 1500);
    };

    const dec = new CanvasVideoDecoder(canvas, {
      onNeedKeyframe: () => callbacksRef.current.onNeedKeyframe(monitor.id),
      onFallbackToMjpeg: (reason) =>
        callbacksRef.current.onFallbackToMjpeg?.(monitor.id, reason),
      onFrameRendered: () => {
        receivedFrame = true;
        clearRetryTimer();
        callbacksRef.current.onFrameRendered?.(monitor.id);
      },
    });
    decoderRef.current = dec;

    const unregisterReset = registerDecoderReset?.(monitor.id, () => {
      dec.reset(true);
      scheduleKeyframeRetry();
    });

    scheduleKeyframeRetry();
    const unregisterSink = registerFrameSink(monitor.id, (frame) => {
      void dec.renderFrame(frame);
    });

    return () => {
      clearRetryTimer();
      unregisterReset?.();
      unregisterSink();
      dec.reset(true);
      decoderRef.current = null;
    };
  }, [monitor.id, registerFrameSink, registerDecoderReset]);

  useEffect(() => {
    if (!showTelemetry) return;
    const sample = () => {
      if (decoderRef.current) {
        setDecoderStats(decoderRef.current.getStats());
      }
    };
    sample();
    const timer = window.setInterval(sample, 1000);
    return () => window.clearInterval(timer);
  }, [showTelemetry, monitor.id]);

  // Release pointer lock if viewOnly is turned on
  useEffect(() => {
    if (viewOnly && document.pointerLockElement === canvasRef.current) {
      document.exitPointerLock?.();
    }
  }, [viewOnly]);

  const computeNormalized = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const el = canvasRef.current;
    if (!el) return { nx: 0.5, ny: 0.5 };
    const rect = el.getBoundingClientRect();
    const nx = Math.min(1, Math.max(0, (e.clientX - rect.left) / Math.max(1, rect.width)));
    const ny = Math.min(1, Math.max(0, (e.clientY - rect.top) / Math.max(1, rect.height)));
    return { nx, ny };
  };

  return (
    <div
      className="relative flex h-full w-full items-center justify-center overflow-hidden bg-black"
      onClick={() => {
        onFocusViewport(monitor.id);
        if (
          !viewOnly &&
          relativeMouse &&
          canvasRef.current &&
          document.pointerLockElement !== canvasRef.current
        ) {
          canvasRef.current.requestPointerLock?.();
        }
      }}
    >
      <canvas
        ref={canvasRef}
        width={monitor.width}
        height={monitor.height}
        onContextMenu={(e) => e.preventDefault()}
        onMouseMove={(e) => {
          if (viewOnly) return;
          const { nx, ny } = computeNormalized(e);
          onMouseMove(
            monitor.id,
            nx,
            ny,
            relativeMouse && document.pointerLockElement === canvasRef.current,
            e.movementX,
            e.movementY,
          );
        }}
        onMouseDown={(e) => {
          e.preventDefault();
          onFocusViewport(monitor.id);
          if (viewOnly) return;
          const { nx, ny } = computeNormalized(e);
          onMouseButton(monitor.id, mapMouseButton(e.button), true, nx, ny);
        }}
        onMouseUp={(e) => {
          e.preventDefault();
          if (viewOnly) return;
          const { nx, ny } = computeNormalized(e);
          onMouseButton(monitor.id, mapMouseButton(e.button), false, nx, ny);
        }}
        onWheel={(e) => {
          e.preventDefault();
          if (viewOnly) return;
          onMouseWheel(monitor.id, e.deltaX, e.deltaY);
        }}
        className={`max-h-full max-w-full object-contain ${
          viewOnly ? "cursor-default" : "cursor-crosshair"
        }`}
      />

      {showTelemetry && (
        <StreamingTelemetryHud
          mode={telemetryMode}
          monitor={monitor}
          config={streamConfig}
          telemetry={telemetry}
          decoderStats={decoderStats}
          rttMs={rttMs}
          jitterMs={jitterMs}
          sessionElapsedSec={sessionElapsedSec}
          bytesReceived={bytesReceived}
          transportLabel={transportLabel}
          compactPosition="desktop"
        />
      )}
    </div>
  );
};
