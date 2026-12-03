import React, { useCallback, useEffect, useRef, useState } from "react";
import { CanvasVideoDecoder, DecoderStats, ParsedBinaryFrame } from "../lib/decoder";
import {
  EncoderTelemetry,
  MobileInputMode,
  MonitorInfo,
  StreamConfig,
  TelemetryMode,
} from "../lib/types";
import { StreamingTelemetryHud } from "./StreamingTelemetryHud";
import { VirtualMouseOverlay } from "./VirtualMouseOverlay";

export interface MobileViewportProps {
  monitor: MonitorInfo;
  streamConfig?: StreamConfig;
  inputMode: MobileInputMode;
  viewOnly?: boolean;
  showTelemetry: boolean;
  telemetryMode?: TelemetryMode;
  telemetry: EncoderTelemetry | null;
  rttMs: number | null;
  jitterMs?: number | null;
  sessionElapsedSec: number;
  bytesReceived?: number;
  transportLabel?: string;
  targetHeight?: number;
  antiCutout?: boolean;
  viewportZoom?: number;
  registerFrameSink: (
    monitorId: number,
    sink: (frame: ParsedBinaryFrame) => void,
  ) => () => void;
  registerDecoderReset?: (monitorId: number, resetFn: () => void) => () => void;
  onNeedKeyframe: (monitorId: number) => void;
  onFallbackToMjpeg?: (monitorId: number, reason: string) => void;
  onFrameRendered?: (monitorId: number) => void;
  onMouseMove: (monitorId: number, nx: number, ny: number) => void;
  onMouseButton: (
    monitorId: number,
    button: "left" | "right" | "middle",
    down: boolean,
    nx: number,
    ny: number,
  ) => void;
  onMouseWheel: (monitorId: number, dx: number, dy: number) => void;
}

const LONG_PRESS_MS = 450;

export const MobileViewport: React.FC<MobileViewportProps> = ({
  monitor,
  streamConfig,
  inputMode,
  viewOnly = false,
  showTelemetry,
  telemetryMode = "detailed",
  telemetry,
  rttMs,
  jitterMs = null,
  sessionElapsedSec,
  bytesReceived = 0,
  transportLabel = "WS LAN · NoDelay",
  targetHeight: _targetHeight,
  antiCutout = false,
  viewportZoom = 1,
  registerFrameSink,
  registerDecoderReset,
  onNeedKeyframe,
  onFallbackToMjpeg,
  onFrameRendered,
  onMouseMove,
  onMouseButton,
  onMouseWheel,
}) => {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const decoderRef = useRef<CanvasVideoDecoder | null>(null);
  const rippleTimerRef = useRef<number | null>(null);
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

  const [viewportSize, setViewportSize] = useState({ width: 0, height: 0 });
  const [scale, setScale] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [cursorNorm, setCursorNorm] = useState({ nx: 0.5, ny: 0.5 });
  const cursorNormRef = useRef({ nx: 0.5, ny: 0.5 });
  const [ripple, setRipple] = useState<{ x: number; y: number; kind: "left" | "right" } | null>(
    null,
  );

  // Sync container size for exact cursor <-> screen coordinate projection
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const update = () => {
      const r = el.getBoundingClientRect();
      setViewportSize({ width: r.width, height: r.height });
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Apply explicit zoom preset from Display drawer
  useEffect(() => {
    setScale(viewportZoom);
    if (viewportZoom <= 1.01) {
      setPan({ x: 0, y: 0 });
    }
  }, [viewportZoom]);

  // Video decoder hookup: bound strictly to monitor.id so routine parent re-renders
  // (telemetry/RTT/timer ticks) never tear down the active WebCodecs decoder.
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    // Reset zoom/pan and clear stale pixels when switching monitors
    setScale(1);
    setPan({ x: 0, y: 0 });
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

  useEffect(() => {
    return () => {
      if (rippleTimerRef.current !== null) {
        window.clearTimeout(rippleTimerRef.current);
      }
    };
  }, []);

  const showRipple = useCallback((x: number, y: number, kind: "left" | "right") => {
    setRipple({ x, y, kind });
    if (rippleTimerRef.current !== null) {
      window.clearTimeout(rippleTimerRef.current);
    }
    rippleTimerRef.current = window.setTimeout(() => {
      rippleTimerRef.current = null;
      setRipple(null);
    }, 280);
  }, []);

  const clientToNormalized = useCallback((clientX: number, clientY: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return { nx: 0.5, ny: 0.5 };
    const rect = canvas.getBoundingClientRect();
    const nx = Math.min(1, Math.max(0, (clientX - rect.left) / Math.max(1, rect.width)));
    const ny = Math.min(1, Math.max(0, (clientY - rect.top) / Math.max(1, rect.height)));
    return { nx, ny };
  }, []);

  // Project normalized cursor [0..1] to pixel position inside containerRef
  const getCursorScreenPos = useCallback(() => {
    const container = containerRef.current;
    const canvas = canvasRef.current;
    if (!container || !canvas) {
      return {
        x: viewportSize.width * cursorNorm.nx,
        y: viewportSize.height * cursorNorm.ny,
      };
    }
    const cRect = container.getBoundingClientRect();
    const vRect = canvas.getBoundingClientRect();
    return {
      x: vRect.left - cRect.left + cursorNorm.nx * vRect.width,
      y: vRect.top - cRect.top + cursorNorm.ny * vRect.height,
    };
  }, [cursorNorm.nx, cursorNorm.ny, viewportSize.width, viewportSize.height, scale, pan]);

  // Move abstract virtual mouse cursor by screen pixel delta
  const handleVirtualMouseDelta = useCallback(
    (dxScreen: number, dyScreen: number) => {
      const canvas = canvasRef.current;
      const rect = canvas?.getBoundingClientRect();
      const w = Math.max(1, rect?.width || viewportSize.width || 1);
      const h = Math.max(1, rect?.height || viewportSize.height || 1);
      const nextNx = Math.min(1, Math.max(0, cursorNormRef.current.nx + dxScreen / w));
      const nextNy = Math.min(1, Math.max(0, cursorNormRef.current.ny + dyScreen / h));
      cursorNormRef.current = { nx: nextNx, ny: nextNy };
      setCursorNorm({ nx: nextNx, ny: nextNy });
      if (!viewOnly) {
        onMouseMove(monitor.id, nextNx, nextNy);
      }
    },
    [monitor.id, onMouseMove, viewOnly, viewportSize.height, viewportSize.width],
  );

  // Gesture tracking for viewport background (Direct Touch + 2-finger scroll/pinch)
  const gestureRef = useRef({
    mode: "idle" as "idle" | "single" | "two_finger",
    startX: 0,
    startY: 0,
    lastX: 0,
    lastY: 0,
    moved: false,
    longPressFired: false,
    longPressTimer: null as number | null,
    twoStartDist: 0,
    twoLastDist: 0,
    twoLastMidX: 0,
    twoLastMidY: 0,
    twoScaleStart: 1,
    twoGestureKind: "undecided" as "undecided" | "pinch" | "scroll",
  });

  const clearLongPress = () => {
    if (gestureRef.current.longPressTimer !== null) {
      clearTimeout(gestureRef.current.longPressTimer);
      gestureRef.current.longPressTimer = null;
    }
  };

  useEffect(() => {
    const resetGesture = () => {
      clearLongPress();
      gestureRef.current.mode = "idle";
      gestureRef.current.moved = false;
      gestureRef.current.longPressFired = false;
    };
    const onVisibility = () => {
      if (document.visibilityState === "hidden") {
        resetGesture();
      }
    };
    window.addEventListener("blur", resetGesture);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("blur", resetGesture);
      document.removeEventListener("visibilitychange", onVisibility);
      resetGesture();
    };
  }, []);

  const handleTouchStart = (e: React.TouchEvent) => {
    const g = gestureRef.current;
    if (e.touches.length === 2) {
      clearLongPress();
      const [t0, t1] = [e.touches[0], e.touches[1]];
      const dist = Math.hypot(t1.clientX - t0.clientX, t1.clientY - t0.clientY);
      g.mode = "two_finger";
      g.twoStartDist = dist;
      g.twoLastDist = dist;
      g.twoLastMidX = (t0.clientX + t1.clientX) / 2;
      g.twoLastMidY = (t0.clientY + t1.clientY) / 2;
      g.twoScaleStart = scale;
      g.twoGestureKind = "undecided";
      return;
    }

    if (e.touches.length === 1) {
      const t = e.touches[0];
      g.mode = "single";
      g.startX = t.clientX;
      g.startY = t.clientY;
      g.lastX = t.clientX;
      g.lastY = t.clientY;
      g.moved = false;
      g.longPressFired = false;

      if (inputMode === "touch" && !viewOnly) {
        clearLongPress();
        const cRect = containerRef.current?.getBoundingClientRect();
        const rx = t.clientX - (cRect?.left || 0);
        const ry = t.clientY - (cRect?.top || 0);
        g.longPressTimer = window.setTimeout(() => {
          g.longPressTimer = null;
          if (!g.moved && g.mode === "single") {
            g.longPressFired = true;
            const { nx, ny } = clientToNormalized(t.clientX, t.clientY);
            onMouseMove(monitor.id, nx, ny);
            onMouseButton(monitor.id, "right", true, nx, ny);
            window.setTimeout(() => onMouseButton(monitor.id, "right", false, nx, ny), 40);
            showRipple(rx, ry, "right");
          }
        }, LONG_PRESS_MS);
      }
    }
  };

  const handleTouchMove = (e: React.TouchEvent) => {
    const g = gestureRef.current;

    if (e.touches.length === 2 && g.mode === "two_finger") {
      const [t0, t1] = [e.touches[0], e.touches[1]];
      const dist = Math.hypot(t1.clientX - t0.clientX, t1.clientY - t0.clientY);
      const midX = (t0.clientX + t1.clientX) / 2;
      const midY = (t0.clientY + t1.clientY) / 2;
      const distDeltaFromStart = Math.abs(dist - g.twoStartDist);
      const midDy = midY - g.twoLastMidY;
      const midDx = midX - g.twoLastMidX;

      if (g.twoGestureKind === "undecided") {
        if (distDeltaFromStart > 18) {
          g.twoGestureKind = "pinch";
        } else if (Math.abs(midDy) > 6) {
          g.twoGestureKind = "scroll";
        }
      }

      if (g.twoGestureKind === "pinch") {
        const nextScale = Math.min(3.5, Math.max(1, g.twoScaleStart * (dist / Math.max(1, g.twoStartDist))));
        setScale(nextScale);
        if (nextScale <= 1.01) {
          setPan({ x: 0, y: 0 });
        } else {
          setPan((prev) => ({ x: prev.x + midDx, y: prev.y + midDy }));
        }
      } else if (g.twoGestureKind === "scroll" && !viewOnly) {
        onMouseWheel(monitor.id, 0, midDy * 2.4);
      }

      g.twoLastDist = dist;
      g.twoLastMidX = midX;
      g.twoLastMidY = midY;
      return;
    }

    if (e.touches.length === 1 && g.mode === "single") {
      const t = e.touches[0];
      const totalMove = Math.hypot(t.clientX - g.startX, t.clientY - g.startY);
      const dx = t.clientX - g.lastX;
      const dy = t.clientY - g.lastY;
      g.lastX = t.clientX;
      g.lastY = t.clientY;

      if (totalMove > 10) {
        g.moved = true;
        clearLongPress();
      }

      // If zoomed in, allow single-finger panning on background
      if (scale > 1.02 && g.moved) {
        setPan((prev) => ({ x: prev.x + dx, y: prev.y + dy }));
      }
    }
  };

  const handleTouchEnd = (e: React.TouchEvent) => {
    const g = gestureRef.current;
    clearLongPress();

    if (g.mode === "single" && e.touches.length === 0) {
      if (inputMode === "touch" && !g.moved && !g.longPressFired && !viewOnly) {
        const t = e.changedTouches[0];
        if (t) {
          const { nx, ny } = clientToNormalized(t.clientX, t.clientY);
          const cRect = containerRef.current?.getBoundingClientRect();
          showRipple(t.clientX - (cRect?.left || 0), t.clientY - (cRect?.top || 0), "left");
          onMouseMove(monitor.id, nx, ny);
          onMouseButton(monitor.id, "left", true, nx, ny);
          window.setTimeout(() => onMouseButton(monitor.id, "left", false, nx, ny), 35);
        }
      }
      g.mode = "idle";
    } else if (e.touches.length === 0) {
      g.mode = "idle";
    }
  };

  const cursorPos = getCursorScreenPos();

  return (
    <div
      ref={containerRef}
      style={
        antiCutout
          ? {
              paddingLeft: "max(env(safe-area-inset-left, 0px), 24px)",
              paddingRight: "max(env(safe-area-inset-right, 0px), 24px)",
              paddingTop: "env(safe-area-inset-top, 0px)",
              paddingBottom: "env(safe-area-inset-bottom, 0px)",
            }
          : undefined
      }
      onTouchStart={handleTouchStart}
      onTouchMove={handleTouchMove}
      onTouchEnd={handleTouchEnd}
      onTouchCancel={handleTouchEnd}
      className="velodesk-touch-none relative flex h-full w-full items-center justify-center overflow-hidden bg-black"
    >
      <div
        style={{
          transform: `translate3d(${pan.x}px, ${pan.y}px, 0) scale(${scale})`,
        }}
        className="flex h-full w-full items-center justify-center will-change-transform"
      >
        <canvas
          ref={canvasRef}
          width={monitor.width}
          height={monitor.height}
          onContextMenu={(e) => e.preventDefault()}
          className="max-h-full max-w-full object-contain"
        />
      </div>

      {/* Tap / Long-Press Ripple Feedback in Direct Touch Mode */}
      {ripple && (
        <div
          style={{ left: ripple.x - 18, top: ripple.y - 18 }}
          className={`pointer-events-none absolute z-10 h-9 w-9 rounded-full border-2 animate-ping ${
            ripple.kind === "right"
              ? "border-amber-400 bg-amber-400/20"
              : "border-[#00D4B8] bg-[#00D4B8]/20"
          }`}
        />
      )}

      {/* Zoom Reset Pill when zoomed in */}
      {scale > 1.05 && (
        <button
          type="button"
          onTouchStart={(e) => e.stopPropagation()}
          onClick={() => {
            setScale(1);
            setPan({ x: 0, y: 0 });
          }}
          className="uu-glass absolute top-3 right-3 z-20 rounded-full px-3 py-1 font-mono text-[11px] text-[#00D4B8] shadow-lg cursor-pointer"
        >
          {Math.round(scale * 100)}% 重置缩放
        </button>
      )}

      {/* Abstract Virtual Mouse Mode */}
      {inputMode === "virtual_mouse" && (
        <VirtualMouseOverlay
          cursorScreenX={cursorPos.x}
          cursorScreenY={cursorPos.y}
          viewportWidth={viewportSize.width}
          viewportHeight={viewportSize.height}
          viewOnly={viewOnly}
          onMoveCursorByDelta={handleVirtualMouseDelta}
          onMouseButton={(btn, down) => {
            if (viewOnly) return;
            const { nx, ny } = cursorNormRef.current;
            onMouseButton(monitor.id, btn, down, nx, ny);
          }}
          onMouseWheel={(dx, dy) => {
            if (viewOnly) return;
            onMouseWheel(monitor.id, dx, dy);
          }}
        />
      )}

      {/* Left-Side Streaming Telemetry HUD (Detailed / Compact) */}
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
          compactPosition="mobile"
        />
      )}
    </div>
  );
};
