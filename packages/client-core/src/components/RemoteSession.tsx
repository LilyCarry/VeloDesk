import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AlertTriangle, ArrowDownLeft, Loader2, Monitor, RefreshCw } from "lucide-react";
import { ParsedBinaryFrame } from "../lib/decoder";
import {
  closeWindowByLabel,
  emitCrossWindowEvent,
  listenCrossWindowEvent,
  onAndroidBackPressed,
  openMonitorWindow,
  readClipboardText,
  setAndroidImmersive,
  setAndroidKeepScreenOn,
  setAndroidOrientation,
  writeClipboardText,
} from "../lib/platformBridge";
import {
  AppIsolationStatusPayload,
  CompressionMode,
  EncoderTelemetry,
  IsolateMode,
  MobileInputMode,
  MonitorInfo,
  MonitorTabState,
  OrientationMode,
  PlatformKind,
  PrivacyConfig,
  SessionConnectionTarget,
  ShortcutItem,
  StreamConfig,
  StreamProfilePreset,
  TelemetryMode,
  VideoCodec,
  WindowInfo,
  buildPresetConfig,
  sanitizeStreamConfig,
} from "../lib/types";
import { RemoteWsClient } from "../lib/wsClient";
import { registerBuiltinFeatures } from "../features";
import {
  getFeaturesForPlatform,
  RemoteSessionContext,
  TermEventSubscriber,
} from "../registry/featureRegistry";
import { FloatingHud } from "./FloatingHud";
import { MobileControlRail } from "./MobileControlRail";
import { MobileViewport } from "./MobileViewport";
import { MonitorTabBar } from "./MonitorTabBar";
import { RemoteViewport } from "./RemoteViewport";

export interface RemoteSessionProps {
  target: SessionConnectionTarget;
  shortcuts: ShortcutItem[];
  onSaveShortcuts: (next: ShortcutItem[]) => void;
  platform?: PlatformKind;
  popoutMonitorId?: number | null;
  windowLabel?: string;
  onExit: () => void;
}

export const RemoteSession: React.FC<RemoteSessionProps> = ({
  target,
  shortcuts,
  onSaveShortcuts,
  platform = "desktop",
  popoutMonitorId = null,
  windowLabel = "main",
  onExit,
}) => {
  // Ensure built-in feature plugins are registered once
  registerBuiltinFeatures();

  const isPopout = platform === "popout" || popoutMonitorId !== null;
  const isAndroid = platform === "android";

  const clientRef = useRef<RemoteWsClient | null>(null);
  const frameSinksRef = useRef<Map<number, (frame: ParsedBinaryFrame) => void>>(new Map());
  const pendingKeyframesRef = useRef<Map<number, ParsedBinaryFrame>>(new Map());
  const decoderResettersRef = useRef<Map<number, () => void>>(new Map());
  const termSubscribersRef = useRef<Set<TermEventSubscriber>>(new Set());
  const containerRef = useRef<HTMLDivElement | null>(null);
  const preferredMonitorIdRef = useRef<number | null>(popoutMonitorId);
  const activeMonitorIdRef = useRef<number>(popoutMonitorId ?? 0);
  const tabsRef = useRef<MonitorTabState[]>([]);
  const splitViewRef = useRef<boolean>(false);
  const connectedRef = useRef<boolean>(false);
  const errorTextRef = useRef<string | null>(null);
  const wasHiddenRef = useRef<boolean>(false);
  const lastResumeAtRef = useRef<number>(0);
  const resumeLivenessTimerRef = useRef<number | null>(null);

  const [statusText, setStatusText] = useState("正在连接目标主机...");
  const [errorText, setErrorText] = useState<string | null>(null);
  const [connected, setConnected] = useState(false);

  const [hostTitle, setHostTitle] = useState(target.title);
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [encoders, setEncoders] = useState<string[]>(["mjpeg-rust"]);
  const [tabs, setTabs] = useState<MonitorTabState[]>([]);
  const [activeMonitorId, setActiveMonitorId] = useState<number>(popoutMonitorId ?? 0);
  const [detachedMonitorIds, setDetachedMonitorIds] = useState<number[]>([]);
  const [splitView, setSplitView] = useState(false);

  const [telemetryByMon, setTelemetryByMon] = useState<Record<number, EncoderTelemetry>>({});
  const [rttMs, setRttMs] = useState<number | null>(null);
  const [jitterMs, setJitterMs] = useState<number | null>(null);
  const [reconnectingInfo, setReconnectingInfo] = useState<{
    attempt: number;
    maxAttempts: number;
  } | null>(null);
  const [bytesReceived, setBytesReceived] = useState<number>(0);
  const [sessionElapsedSec, setSessionElapsedSec] = useState<number>(0);
  const [autoSyncClipboard, setAutoSyncClipboard] = useState<boolean>(true);
  const [mobileDrawerOpen, setMobileDrawerOpen] = useState<boolean>(false);
  const [retryNonce, setRetryNonce] = useState<number>(0);
  const [privacy, setPrivacy] = useState<PrivacyConfig>({
    black_screen_block_input: false,
    auto_lock_on_disconnect: false,
    auto_unlock_on_connect: false,
  });
  const [activeCurtain, setActiveCurtain] = useState(false);
  const [viewOnly, setViewOnlyState] = useState(Boolean(target.initialViewOnly));
  const [relativeMouse, setRelativeMouse] = useState(false);
  const [mobileInputMode, setMobileInputMode] = useState<MobileInputMode>(
    target.initialInputMode ?? "virtual_mouse",
  );
  const [orientation, setOrientationState] = useState<OrientationMode>(
    target.initialOrientation ?? "landscape",
  );
  const [isFullscreen, setIsFullscreen] = useState(isAndroid);
  const [showTelemetry, setShowTelemetry] = useState(true);
  const [telemetryMode, setTelemetryModeState] = useState<TelemetryMode>(() => {
    try {
      const saved = localStorage.getItem("velodesk_telemetry_mode");
      return saved === "compact" ? "compact" : "detailed";
    } catch {
      return "detailed";
    }
  });
  const [antiCutout, setAntiCutout] = useState(false);
  const [autoHideRail, setAutoHideRail] = useState(false);
  const [viewportZoom, setViewportZoom] = useState(1);

  const [windows, setWindows] = useState<WindowInfo[]>([]);
  const [windowsLoading, setWindowsLoading] = useState(false);
  const [isolationStatus, setIsolationStatus] = useState<AppIsolationStatusPayload | null>(null);

  const [openPopoverId, setOpenPopoverId] = useState<string | null>(null);
  const [openOverlays, setOpenOverlays] = useState<Record<string, boolean>>({
    shortcuts: !isAndroid,
  });
  const [toast, setToast] = useState<string | null>(null);

  const reconnectingRef = useRef(false);
  const viewOnlyRef = useRef(viewOnly);
  viewOnlyRef.current = viewOnly;
  activeMonitorIdRef.current = activeMonitorId;
  tabsRef.current = tabs;
  splitViewRef.current = splitView;
  connectedRef.current = connected;
  errorTextRef.current = errorText;

  const toastTimerRef = useRef<number | null>(null);
  useEffect(() => {
    return () => {
      if (toastTimerRef.current !== null) {
        clearTimeout(toastTimerRef.current);
      }
    };
  }, []);

  const setTelemetryMode = useCallback((mode: TelemetryMode) => {
    setTelemetryModeState(mode);
    try {
      localStorage.setItem("velodesk_telemetry_mode", mode);
    } catch {
      // ignore
    }
  }, []);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    if (toastTimerRef.current !== null) clearTimeout(toastTimerRef.current);
    toastTimerRef.current = window.setTimeout(() => {
      toastTimerRef.current = null;
      setToast(null);
    }, 2600);
  }, []);

  const registerFrameSink = useCallback(
    (monitorId: number, sink: (frame: ParsedBinaryFrame) => void) => {
      frameSinksRef.current.set(monitorId, sink);
      const pending = pendingKeyframesRef.current.get(monitorId);
      if (pending) {
        pendingKeyframesRef.current.delete(monitorId);
        sink(pending);
      }
      return () => {
        if (frameSinksRef.current.get(monitorId) === sink) {
          frameSinksRef.current.delete(monitorId);
        }
      };
    },
    [],
  );

  const registerDecoderReset = useCallback(
    (monitorId: number, resetFn: () => void) => {
      decoderResettersRef.current.set(monitorId, resetFn);
      return () => {
        if (decoderResettersRef.current.get(monitorId) === resetFn) {
          decoderResettersRef.current.delete(monitorId);
        }
      };
    },
    [],
  );

  const handleNeedKeyframe = useCallback((monitorId: number) => {
    clientRef.current?.requestKeyframe(monitorId);
  }, []);

  const handleFallbackToMjpeg = useCallback(
    (monitorId: number, _reason: string) => {
      const existing = tabsRef.current.find((t) => t.monitorId === monitorId);
      if (!existing || existing.config.codec === "mjpeg") {
        return;
      }
      const nextCfg = sanitizeStreamConfig({
        ...existing.config,
        codec: "mjpeg",
        hdr: false,
      });
      setTabs((prev) =>
        prev.map((t) => (t.monitorId === monitorId ? { ...t, config: nextCfg } : t)),
      );
      clientRef.current?.updateStreamConfig(nextCfg);
      clientRef.current?.requestKeyframe(monitorId);
      showToast("硬解异常，已自动切换为 MJPEG 兼容模式");
    },
    [showToast],
  );

  const subscribeTermEvents = useCallback((subscriber: TermEventSubscriber) => {
    termSubscribersRef.current.add(subscriber);
    return () => {
      termSubscribersRef.current.delete(subscriber);
    };
  }, []);

  const initialOrientationRef = useRef<OrientationMode>(target.initialOrientation ?? "landscape");
  const backStateRef = useRef({
    mobileDrawerOpen,
    openPopoverId,
    openOverlays,
    onExit,
  });
  backStateRef.current = {
    mobileDrawerOpen,
    openPopoverId,
    openOverlays,
    onExit,
  };

  // Android native lifecycle: apply keep-screen-on, immersive & orientation on mount/unmount ONLY
  // so toggling drawers, popovers, or overlays never flips the screen orientation.
  useEffect(() => {
    if (!isAndroid) return;
    setAndroidKeepScreenOn(true);
    setAndroidImmersive(true);
    setAndroidOrientation(initialOrientationRef.current);

    const unlistenBack = onAndroidBackPressed(() => {
      const st = backStateRef.current;
      if (st.mobileDrawerOpen) {
        setMobileDrawerOpen(false);
        return;
      }
      if (st.openPopoverId) {
        setOpenPopoverId(null);
        return;
      }
      const openOverlayKeys = Object.entries(st.openOverlays)
        .filter(([, v]) => v)
        .map(([k]) => k);
      if (openOverlayKeys.length > 0) {
        setOpenOverlays((prev) => ({
          ...prev,
          [openOverlayKeys[openOverlayKeys.length - 1]]: false,
        }));
        return;
      }
      clientRef.current?.close();
      st.onExit();
    });

    return () => {
      unlistenBack();
      setAndroidKeepScreenOn(false);
      setAndroidImmersive(false);
      setAndroidOrientation("auto");
    };
  }, [isAndroid]);

  // Sample traffic bytes & session elapsed seconds cleanly once per second
  useEffect(() => {
    if (!connected) return;
    const timer = window.setInterval(() => {
      const c = clientRef.current;
      if (!c) return;
      setBytesReceived(c.getBytesReceived());
      setSessionElapsedSec(c.getSessionElapsedSec());
    }, 1000);
    return () => clearInterval(timer);
  }, [connected]);

  // Connect WebSocket
  useEffect(() => {
    setErrorText(null);
    setConnected(false);
    setReconnectingInfo(null);
    reconnectingRef.current = false;
    setJitterMs(null);
    setBytesReceived(0);
    setSessionElapsedSec(0);
    setStatusText(`正在连接 ${target.wsUrl} ...`);

    const client = new RemoteWsClient({
      onAuthOk: (auth) => {
        const isSeamlessReconnect = reconnectingRef.current && tabsRef.current.length > 0;
        reconnectingRef.current = false;
        setReconnectingInfo(null);
        setConnected(true);
        setErrorText(null);
        setHostTitle(auth.host_name || target.title);
        setMonitors(auth.monitors);
        setEncoders(auth.encoders);
        setPrivacy(auth.privacy);

        pendingKeyframesRef.current.clear();

        if (isSeamlessReconnect) {
          const validTabs = tabsRef.current.filter((t) =>
            auth.monitors.some((m) => m.id === t.monitorId),
          );
          if (validTabs.length > 0) {
            for (const tab of validTabs) {
              decoderResettersRef.current.get(tab.monitorId)?.();
              client.subscribeMonitor(tab.config);
              client.requestKeyframe(tab.monitorId);
            }
            if (viewOnlyRef.current) {
              client.setViewOnly(true);
            }
            return;
          }
        }

        const caps = client.getClientCapabilities();
        const hostHasHevc = auth.encoders.some(
          (e) => e.includes("hevc") || e.includes("265"),
        );
        const hostHasH264 = auth.encoders.some(
          (e) => e.includes("h264") || e.includes("264"),
        );
        const canHevc = caps.hevc && hostHasHevc;
        const canH264 = caps.h264 && hostHasH264;

        let defaultCodec: VideoCodec;
        let defaultCompression: CompressionMode;
        if (target.preset === "weak_net" && canHevc) {
          defaultCodec = "hevc";
          defaultCompression = "high_efficiency";
        } else if (target.preset === "dorm_lan" && canH264) {
          defaultCodec = "h264";
          defaultCompression = "low_latency";
        } else if (canH264) {
          defaultCodec = "h264";
          defaultCompression = "low_latency";
        } else if (canHevc) {
          defaultCodec = "hevc";
          defaultCompression = "high_efficiency";
        } else {
          defaultCodec = "mjpeg";
          defaultCompression = "compat_mjpeg";
        }

        const preferredMonId =
          popoutMonitorId !== null
            ? popoutMonitorId
            : preferredMonitorIdRef.current;
        const startMon =
          (preferredMonId !== null
            ? auth.monitors.find((m) => m.id === preferredMonId)
            : undefined) ||
          auth.monitors.find((m) => m.is_primary) ||
          auth.monitors[0];

        if (startMon) {
          const cfg = sanitizeStreamConfig(
            buildPresetConfig(startMon, target.preset, defaultCodec, defaultCompression),
            startMon,
          );
          setTabs([
            {
              monitorId: startMon.id,
              config: cfg,
              preset: target.preset,
            },
          ]);
          preferredMonitorIdRef.current = startMon.id;
          setActiveMonitorId(startMon.id);
          client.subscribeMonitor(cfg);
          client.requestKeyframe(startMon.id);
        }

        if (target.initialViewOnly) {
          setViewOnlyState(true);
          client.setViewOnly(true);
        }
        if (target.initialOpenOverlay) {
          const overlayId = target.initialOpenOverlay;
          setOpenOverlays((prev) => ({ ...prev, [overlayId]: true }));
        }
        if (target.initialOpenPopover) {
          const popId = target.initialOpenPopover;
          setOpenPopoverId(popId);
          if (popId === "app_isolate") {
            setWindowsLoading(true);
            client.listWindows();
          }
        }
      },
      onAuthError: (reason) => {
        setErrorText(reason);
        setConnected(false);
      },
      onFrame: (monitorId, frame) => {
        const sink = frameSinksRef.current.get(monitorId);
        if (sink) {
          sink(frame);
        } else if (frame.header.isKeyframe) {
          // Buffer keyframe arriving before React mounts/rebinds the viewport sink
          pendingKeyframesRef.current.set(monitorId, frame);
        }
      },
      onTelemetry: (t) => {
        setTelemetryByMon((prev) => ({ ...prev, [t.monitor_id]: t }));
      },
      onPrivacyStatus: (ps) => {
        setPrivacy(ps.config);
        setActiveCurtain(ps.active_curtain);
        if (ps.note) {
          showToast(ps.note);
        }
      },
      onViewOnlyStatus: (vs) => {
        setViewOnlyState(vs.enabled);
        showToast(vs.enabled ? "已开启只读模式（键鼠已锁定）" : "已恢复远程控制权限");
      },
      onTermOutput: (payload) => {
        for (const sub of termSubscribersRef.current) {
          sub.onOutput(payload);
        }
      },
      onTermExit: (payload) => {
        for (const sub of termSubscribersRef.current) {
          sub.onExit(payload);
        }
      },
      onWindowList: (list) => {
        setWindows(list);
        setWindowsLoading(false);
      },
      onAppIsolationStatus: (st) => {
        setIsolationStatus(st);
        if (st.note) {
          showToast(st.note);
        }
        // If backend switched stream to another monitor or direct window capture, sync active tab
        if (st.stream_monitor_id !== null && st.stream_monitor_id !== undefined) {
          setActiveMonitorId(st.stream_monitor_id);
        }
      },
      onClipboard: (text) => {
        if (text) {
          void writeClipboardText(text);
          showToast("已接收远程剪贴板文本");
        }
      },
      onRttMs: (rtt, jitter) => {
        setRttMs(rtt);
        setJitterMs(jitter);
      },
      onReconnecting: (attempt, maxAttempts) => {
        reconnectingRef.current = true;
        setReconnectingInfo({ attempt, maxAttempts });
        showToast(`连接中断，正在自动重连 (${attempt}/${maxAttempts})...`);
      },
      onReconnected: () => {
        reconnectingRef.current = false;
        setReconnectingInfo(null);
        showToast("网络已恢复，已自动重连");
      },
      onClose: (reason) => {
        reconnectingRef.current = false;
        setReconnectingInfo(null);
        setConnected(false);
        setStatusText(reason);
        setErrorText(reason);
      },
    });

    clientRef.current = client;
    const clientName = isAndroid
      ? "VeloDesk-Android"
      : isPopout
        ? `VeloDesk-Win-${popoutMonitorId}`
        : "VeloDesk-Desktop";
    void client.connect(target.wsUrl, target.accessCode, clientName);

    return () => {
      if (resumeLivenessTimerRef.current !== null) {
        clearTimeout(resumeLivenessTimerRef.current);
        resumeLivenessTimerRef.current = null;
      }
      pendingKeyframesRef.current.clear();
      client.close();
      clientRef.current = null;
    };
  }, [
    target.wsUrl,
    target.accessCode,
    target.preset,
    target.title,
    target.initialViewOnly,
    target.initialOpenOverlay,
    target.initialOpenPopover,
    popoutMonitorId,
    isPopout,
    isAndroid,
    showToast,
    retryNonce,
  ]);

  // Recover cleanly after phone lock/unlock, app background/foreground, or tab visibility restore
  useEffect(() => {
    const clearResumeTimer = () => {
      if (resumeLivenessTimerRef.current !== null) {
        clearTimeout(resumeLivenessTimerRef.current);
        resumeLivenessTimerRef.current = null;
      }
    };

    const triggerResumeRecovery = (
      source: "visibility" | "pageshow" | "android_resume" | "focus",
    ) => {
      if (document.visibilityState === "hidden") return;
      if (
        source === "focus" &&
        !isAndroid &&
        !wasHiddenRef.current &&
        connectedRef.current &&
        !errorTextRef.current
      ) {
        return;
      }

      const now = Date.now();
      if (now - lastResumeAtRef.current < 400) return;
      lastResumeAtRef.current = now;
      wasHiddenRef.current = false;
      clearResumeTimer();

      const client = clientRef.current;
      if (!client || errorTextRef.current) {
        setErrorText(null);
        setStatusText("屏幕唤醒，正在自动重连...");
        setRetryNonce((n) => n + 1);
        return;
      }
      if (client.isReconnecting()) {
        client.reconnectNow();
        return;
      }
      if (!client.isConnected()) {
        setErrorText(null);
        setStatusText("屏幕唤醒，正在自动重连...");
        setRetryNonce((n) => n + 1);
        return;
      }

      const visibleMonitorIds =
        !isAndroid && splitViewRef.current && tabsRef.current.length > 1
          ? tabsRef.current.map((t) => t.monitorId)
          : [activeMonitorIdRef.current];

      for (const mid of visibleMonitorIds) {
        decoderResettersRef.current.get(mid)?.();
        client.requestKeyframe(mid);
      }

      const resumeStartMs = Date.now();
      client.sendPingNow();
      resumeLivenessTimerRef.current = window.setTimeout(() => {
        resumeLivenessTimerRef.current = null;
        if (clientRef.current !== client) return;
        if (!client.isConnected() || client.getLastActivityMs() < resumeStartMs) {
          client.close();
          setErrorText(null);
          setStatusText("连接已休眠，正在自动重连...");
          setRetryNonce((n) => n + 1);
        }
      }, 3500);
    };

    const onVisibilityChange = () => {
      if (document.visibilityState === "hidden") {
        wasHiddenRef.current = true;
      } else if (document.visibilityState === "visible") {
        triggerResumeRecovery("visibility");
      }
    };
    const onPageShow = () => triggerResumeRecovery("pageshow");
    const onFocus = () => triggerResumeRecovery("focus");
    const onAndroidResume = () => triggerResumeRecovery("android_resume");

    document.addEventListener("visibilitychange", onVisibilityChange);
    window.addEventListener("pageshow", onPageShow);
    window.addEventListener("focus", onFocus);
    window.addEventListener("velodesk:android-resume", onAndroidResume);

    return () => {
      clearResumeTimer();
      document.removeEventListener("visibilitychange", onVisibilityChange);
      window.removeEventListener("pageshow", onPageShow);
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("velodesk:android-resume", onAndroidResume);
    };
  }, [isAndroid]);

  // Listen for dock-back events from detached windows in desktop main window
  useEffect(() => {
    if (isPopout || isAndroid) return;
    let unlisten: (() => void) | undefined;
    void listenCrossWindowEvent<{ monitorId: number }>("velodesk:dock-monitor", (payload) => {
      const monId = payload.monitorId;
      setDetachedMonitorIds((prev) => prev.filter((id) => id !== monId));
      setTabs((prev) => {
        if (prev.some((t) => t.monitorId === monId)) return prev;
        const mon = monitors.find((m) => m.id === monId) || monitors[0];
        if (!mon) return prev;
        const codec = prev[0]?.config.codec || "h264";
        const cfg = buildPresetConfig(mon, target.preset, codec);
        clientRef.current?.subscribeMonitor(cfg);
        return [...prev, { monitorId: monId, config: cfg, preset: target.preset }];
      });
      setActiveMonitorId(monId);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [isPopout, isAndroid, monitors, target.preset]);

  // Forward physical keyboard events to active remote host (suppressed when viewOnly or terminal focused)
  useEffect(() => {
    if (!connected || isAndroid) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (viewOnly) return;
      const el = e.target as HTMLElement | null;
      const tag = el?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (el?.closest(".velodesk-xterm-host")) return;
      e.preventDefault();
      clientRef.current?.sendKeyEvent(e.code, true);
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (viewOnly) return;
      const el = e.target as HTMLElement | null;
      const tag = el?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (el?.closest(".velodesk-xterm-host")) return;
      e.preventDefault();
      clientRef.current?.sendKeyEvent(e.code, false);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
    };
  }, [connected, isAndroid, viewOnly]);

  const handleSelectTab = useCallback((monitorId: number) => {
    preferredMonitorIdRef.current = monitorId;
    setActiveMonitorId(monitorId);
    clientRef.current?.requestKeyframe(monitorId);
  }, []);

  const handleSelectMobileMonitor = useCallback(
    (monitorId: number) => {
      const mon = monitors.find((m) => m.id === monitorId);
      if (!mon) return;
      const currentTabs = tabsRef.current;
      const currentActive = currentTabs.find((t) => t.monitorId === activeMonitorIdRef.current) || currentTabs[0];

      // Already on this monitor: reset decoder cleanly and request a fresh keyframe
      if (currentTabs.length === 1 && currentTabs[0].monitorId === monitorId) {
        decoderResettersRef.current.get(monitorId)?.();
        clientRef.current?.requestKeyframe(monitorId);
        return;
      }

      const preset = currentActive?.preset || target.preset;
      const codec = currentActive?.config.codec || "h264";
      const cfg = sanitizeStreamConfig(buildPresetConfig(mon, preset, codec), mon);

      // 1. Unsubscribe previous monitor(s) cleanly and clear stale buffered keyframes
      for (const existing of currentTabs) {
        if (existing.monitorId !== monitorId) {
          clientRef.current?.unsubscribeMonitor(existing.monitorId);
          pendingKeyframesRef.current.delete(existing.monitorId);
        }
      }
      pendingKeyframesRef.current.delete(monitorId);

      // 2. Switch React state immediately so MobileViewport binds registerFrameSink(monitorId)
      preferredMonitorIdRef.current = monitorId;
      setTabs([{ monitorId, config: cfg, preset }]);
      setActiveMonitorId(monitorId);

      // 3. Subscribe new monitor with sanitized config and explicitly request an immediate keyframe
      clientRef.current?.subscribeMonitor(cfg);
      clientRef.current?.requestKeyframe(monitorId);
    },
    [monitors, target.preset],
  );

  const handleAddMonitorTab = useCallback(
    (monitorId: number) => {
      if (isAndroid) {
        handleSelectMobileMonitor(monitorId);
        return;
      }
      if (tabs.some((t) => t.monitorId === monitorId)) {
        handleSelectTab(monitorId);
        return;
      }
      const mon = monitors.find((m) => m.id === monitorId);
      if (!mon) return;
      const codec = tabs[0]?.config.codec || "h264";
      const cfg = sanitizeStreamConfig(buildPresetConfig(mon, target.preset, codec), mon);
      pendingKeyframesRef.current.delete(monitorId);
      preferredMonitorIdRef.current = monitorId;
      setTabs((prev) => [...prev, { monitorId, config: cfg, preset: target.preset }]);
      setActiveMonitorId(monitorId);
      clientRef.current?.subscribeMonitor(cfg);
      clientRef.current?.requestKeyframe(monitorId);
    },
    [tabs, monitors, target.preset, isAndroid, handleSelectMobileMonitor, handleSelectTab],
  );

  const handleCloseTab = (monitorId: number) => {
    if (tabs.length <= 1) return;
    clientRef.current?.unsubscribeMonitor(monitorId);
    pendingKeyframesRef.current.delete(monitorId);
    const next = tabs.filter((t) => t.monitorId !== monitorId);
    setTabs(next);
    if (activeMonitorId === monitorId && next[0]) {
      preferredMonitorIdRef.current = next[0].monitorId;
      setActiveMonitorId(next[0].monitorId);
      clientRef.current?.requestKeyframe(next[0].monitorId);
    }
    if (next.length <= 1) {
      setSplitView(false);
    }
  };

  const handleReorderTabs = (fromIdx: number, toIdx: number) => {
    setTabs((prev) => {
      const copy = [...prev];
      const [moved] = copy.splice(fromIdx, 1);
      copy.splice(toIdx, 0, moved);
      return copy;
    });
  };

  const handlePopOutTab = async (monitorId: number, x?: number, y?: number) => {
    const mon = monitors.find((m) => m.id === monitorId);
    const label = `mon-${monitorId}-${Date.now().toString(36)}`;
    const params = new URLSearchParams({
      mode: "popout",
      monitorId: String(monitorId),
      wsUrl: target.wsUrl,
      code: target.accessCode,
      title: `${hostTitle} - 显示器 ${monitorId + 1}`,
      preset: target.preset,
      label,
    });
    await openMonitorWindow({
      label,
      route: `/?${params.toString()}`,
      title: `${hostTitle} - 显示器 ${monitorId + 1}${mon ? ` (${mon.width}x${mon.height})` : ""}`,
      x,
      y,
      width: 1120,
      height: 700,
    });

    setDetachedMonitorIds((prev) =>
      prev.includes(monitorId) ? prev : [...prev, monitorId],
    );

    if (tabs.length > 1 && tabs.some((t) => t.monitorId === monitorId)) {
      handleCloseTab(monitorId);
    }
  };

  const handleDockBack = async () => {
    if (popoutMonitorId === null) return;
    await emitCrossWindowEvent("velodesk:dock-monitor", { monitorId: popoutMonitorId });
    clientRef.current?.close();
    await closeWindowByLabel(windowLabel);
  };

  const handleChangeConfig = useCallback((next: StreamConfig, preset: StreamProfilePreset) => {
    const sanitized = sanitizeStreamConfig(next);
    setTabs((prev) =>
      prev.map((t) =>
        t.monitorId === sanitized.monitor_id ? { ...t, config: sanitized, preset } : t,
      ),
    );
    clientRef.current?.updateStreamConfig(sanitized);
    clientRef.current?.requestKeyframe(sanitized.monitor_id);
  }, []);

  const handleSetViewOnly = useCallback((enabled: boolean) => {
    setViewOnlyState(enabled);
    clientRef.current?.setViewOnly(enabled);
  }, []);

  const handleSyncClipboard = useCallback(async () => {
    const txt = await readClipboardText();
    clientRef.current?.syncClipboard(txt);
    showToast(txt ? "已推送本地剪贴板到远程" : "已请求拉取远程剪贴板");
  }, [showToast]);

  const handleSetOrientation = useCallback((mode: OrientationMode) => {
    setOrientationState(mode);
    setAndroidOrientation(mode);
  }, []);

  const handleToggleFullscreen = useCallback(() => {
    if (isAndroid) {
      setIsFullscreen((prev) => {
        const next = !prev;
        setAndroidImmersive(next);
        return next;
      });
      return;
    }
    if (!document.fullscreenElement) {
      containerRef.current
        ?.requestFullscreen?.()
        .then(() => setIsFullscreen(true))
        .catch(() => {});
    } else {
      document
        .exitFullscreen?.()
        .then(() => setIsFullscreen(false))
        .catch(() => {});
    }
  }, [isAndroid]);

  const handleRefreshWindows = useCallback(() => {
    setWindowsLoading(true);
    clientRef.current?.listWindows();
  }, []);

  const handleIsolateApp = useCallback(
    (windowId: number, mode: IsolateMode) => {
      clientRef.current?.isolateApp(windowId, mode);
      if (mode.kind === "move_to_monitor") {
        // Also ensure target monitor tab is opened
        handleAddMonitorTab(mode.monitor_id);
      } else {
        // DirectWindowCapture updates active tab's stream config with window_id
        setTabs((prev) =>
          prev.map((t) => {
            if (t.monitorId !== activeMonitorId) return t;
            const nextCfg: StreamConfig = { ...t.config, window_id: windowId };
            clientRef.current?.updateStreamConfig(nextCfg);
            return { ...t, config: nextCfg };
          }),
        );
      }
    },
    [activeMonitorId, handleAddMonitorTab],
  );

  const handleRestoreApp = useCallback(
    (windowId?: number | null) => {
      clientRef.current?.restoreApp(windowId ?? null);
      setTabs((prev) =>
        prev.map((t) => {
          if (!t.config.window_id) return t;
          const nextCfg: StreamConfig = { ...t.config, window_id: null };
          clientRef.current?.updateStreamConfig(nextCfg);
          return { ...t, config: nextCfg };
        }),
      );
    },
    [],
  );

  const handleDisconnect = useCallback(() => {
    clientRef.current?.close();
    if (isPopout) {
      void closeWindowByLabel(windowLabel);
    } else {
      onExit();
    }
  }, [isPopout, windowLabel, onExit]);

  const activeTab = tabs.find((t) => t.monitorId === activeMonitorId) || tabs[0];
  const activeMonitor =
    monitors.find((m) => m.id === (activeTab?.monitorId ?? 0)) || monitors[0];

  const sessionCtx = useMemo<RemoteSessionContext | null>(() => {
    if (!activeMonitor || !activeTab) return null;
    return {
      platform,
      client: clientRef.current,
      monitors,
      activeMonitor,
      activeConfig: activeTab.config,
      activePreset: activeTab.preset,
      availableEncoders: encoders,
      telemetry: telemetryByMon[activeMonitor.id] || null,
      rttMs,
      jitterMs,
      bytesReceived,
      sessionElapsedSec,
      wsUrl: target.wsUrl,
      autoSyncClipboard,
      privacy,
      activeCurtain,
      viewOnly,
      relativeMouse,
      mobileInputMode,
      orientation,
      isFullscreen,
      showTelemetry,
      telemetryMode,
      antiCutout,
      autoHideRail,
      viewportZoom,
      shortcuts,
      windows,
      windowsLoading,
      isolationStatus,
      openPopoverId,
      openOverlays,
      setOpenPopoverId,
      togglePopover: (id) =>
        setOpenPopoverId((prev) => (prev === id ? null : id)),
      toggleOverlay: (id) =>
        setOpenOverlays((prev) => ({ ...prev, [id]: !prev[id] })),
      setOverlayOpen: (id, open) =>
        setOpenOverlays((prev) => ({ ...prev, [id]: open })),
      changeConfig: handleChangeConfig,
      setViewOnly: handleSetViewOnly,
      setRelativeMouse,
      setMobileInputMode,
      setOrientation: handleSetOrientation,
      toggleFullscreen: handleToggleFullscreen,
      toggleTelemetry: () => setShowTelemetry((v) => !v),
      setTelemetryMode,
      setAntiCutout,
      setAutoHideRail,
      setViewportZoom,
      updatePrivacy: (next) => clientRef.current?.updatePrivacy(next),
      setAutoSyncClipboard,
      syncClipboard: handleSyncClipboard,
      saveShortcuts: onSaveShortcuts,
      refreshWindows: handleRefreshWindows,
      isolateApp: handleIsolateApp,
      restoreApp: handleRestoreApp,
      showToast,
      subscribeTermEvents,
    };
  }, [
    platform,
    monitors,
    activeMonitor,
    activeTab,
    encoders,
    telemetryByMon,
    rttMs,
    jitterMs,
    bytesReceived,
    sessionElapsedSec,
    target.wsUrl,
    autoSyncClipboard,
    privacy,
    activeCurtain,
    viewOnly,
    relativeMouse,
    mobileInputMode,
    orientation,
    isFullscreen,
    showTelemetry,
    telemetryMode,
    antiCutout,
    autoHideRail,
    viewportZoom,
    shortcuts,
    windows,
    windowsLoading,
    isolationStatus,
    openPopoverId,
    openOverlays,
    handleChangeConfig,
    handleSetViewOnly,
    handleSetOrientation,
    handleToggleFullscreen,
    setTelemetryMode,
    handleSyncClipboard,
    onSaveShortcuts,
    handleRefreshWindows,
    handleIsolateApp,
    handleRestoreApp,
    showToast,
    subscribeTermEvents,
  ]);

  if (errorText) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-4 bg-[#0B0E14] p-6 text-center">
        <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-rose-500/15 text-rose-400">
          <AlertTriangle className="h-6 w-6" />
        </div>
        <h3 className="text-base font-semibold text-white">连接未能建立</h3>
        <p className="max-w-md text-xs leading-relaxed text-slate-300">{errorText}</p>
        <div className="max-w-md rounded-xl border border-white/10 bg-white/5 px-3 py-1.5 font-mono text-[11px] text-slate-400 break-all">
          {target.wsUrl}
        </div>
        <div className="flex items-center gap-2.5 pt-1">
          <button
            type="button"
            onClick={() => (isPopout ? void closeWindowByLabel(windowLabel) : onExit())}
            className="rounded-xl border border-white/15 bg-white/5 px-5 py-2 text-xs text-slate-200 hover:bg-white/10 cursor-pointer"
          >
            返回
          </button>
          <button
            type="button"
            onClick={() => setRetryNonce((n) => n + 1)}
            className="uu-btn-primary flex items-center gap-1.5 rounded-xl px-5 py-2 text-xs cursor-pointer"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            重新连接
          </button>
        </div>
      </div>
    );
  }

  if (!connected || !activeMonitor || !activeTab || !sessionCtx) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-3 bg-[#0B0E14] p-6 text-center">
        <Loader2 className="h-8 w-8 animate-spin text-[#3B82F6]" />
        <p className="text-sm font-medium text-slate-200">{statusText}</p>
        <p className="max-w-md font-mono text-[11px] text-slate-500 break-all">
          {target.wsUrl}
        </p>
        <button
          type="button"
          onClick={() => (isPopout ? void closeWindowByLabel(windowLabel) : onExit())}
          className="mt-1 rounded-xl border border-white/10 px-4 py-1.5 text-xs text-slate-400 hover:text-white cursor-pointer"
        >
          取消连接
        </button>
      </div>
    );
  }

  const platformFeatures = getFeaturesForPlatform(platform);
  const transportLabel = target.wsUrl.includes("/ws/client/")
    ? "WS Relay"
    : /\b100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\./.test(target.wsUrl)
      ? "Tailscale · NoDelay"
      : "WS LAN · NoDelay";

  return (
    <div
      ref={containerRef}
      className={`relative flex h-full w-full ${isAndroid ? "flex-row" : "flex-col"} bg-black`}
    >
      {/* Top Bar: Desktop MonitorTabBar or Popout Header (Hidden on Android for full-screen immersion) */}
      {!isAndroid &&
        (isPopout ? (
          <div className="flex h-9 shrink-0 items-center justify-between border-b border-white/10 bg-[#0D1119] px-3 text-xs select-none">
            <div className="flex items-center gap-2">
              <Monitor className="h-3.5 w-3.5 text-[#00D4B8]" />
              <span className="font-medium text-white">
                {hostTitle} · 显示器 {activeMonitor.id + 1}
              </span>
              <span className="font-mono text-[11px] text-slate-400">
                {activeMonitor.width}x{activeMonitor.height}
              </span>
            </div>
            <button
              type="button"
              onClick={handleDockBack}
              className="flex items-center gap-1 rounded-lg border border-[#00D4B8]/40 bg-[#00D4B8]/15 px-2.5 py-1 text-[11px] text-[#00D4B8] hover:bg-[#00D4B8]/25 cursor-pointer"
            >
              <ArrowDownLeft className="h-3.5 w-3.5" />
              合并回主窗口
            </button>
          </div>
        ) : (
          <MonitorTabBar
            title={hostTitle}
            allMonitors={monitors}
            tabs={tabs}
            activeMonitorId={activeMonitorId}
            detachedMonitorIds={detachedMonitorIds}
            splitView={splitView}
            onSelectTab={handleSelectTab}
            onAddMonitorTab={handleAddMonitorTab}
            onCloseTab={handleCloseTab}
            onReorderTabs={handleReorderTabs}
            onPopOutTab={handlePopOutTab}
            onToggleSplitView={() => setSplitView(!splitView)}
            onBackHome={handleDisconnect}
          />
        ))}

      {/* Main Viewport Area: Android MobileViewport vs Desktop Single/Split RemoteViewport */}
      {isAndroid ? (
        <div className="relative min-w-0 flex-1 overflow-hidden">
          <MobileViewport
            monitor={activeMonitor}
            streamConfig={activeTab.config}
            inputMode={mobileInputMode}
            viewOnly={viewOnly}
            showTelemetry={showTelemetry}
            telemetryMode={telemetryMode}
            telemetry={telemetryByMon[activeMonitor.id] || null}
            rttMs={rttMs}
            jitterMs={jitterMs}
            sessionElapsedSec={sessionElapsedSec}
            bytesReceived={bytesReceived}
            transportLabel={transportLabel}
            targetHeight={activeTab.config.target_height}
            antiCutout={antiCutout}
            viewportZoom={viewportZoom}
            registerFrameSink={registerFrameSink}
            registerDecoderReset={registerDecoderReset}
            onNeedKeyframe={handleNeedKeyframe}
            onFallbackToMjpeg={handleFallbackToMjpeg}
            onMouseMove={(mid, nx, ny) => {
              if (viewOnly) return;
              clientRef.current?.sendMouseMove(mid, nx, ny, false, 0, 0);
            }}
            onMouseButton={(mid, btn, down, nx, ny) => {
              if (viewOnly) return;
              clientRef.current?.sendMouseButton(mid, btn, down, nx, ny);
            }}
            onMouseWheel={(mid, dx, dy) => {
              if (viewOnly) return;
              clientRef.current?.sendMouseWheel(mid, dx, dy);
            }}
          />
        </div>
      ) : (
        <div
          className={`relative flex-1 overflow-hidden ${
            splitView && tabs.length > 1
              ? "grid grid-cols-1 gap-1 bg-[#0B0E14] md:grid-cols-2"
              : "flex"
          }`}
        >
          {(splitView && !isPopout ? tabs : [activeTab]).map((tab) => {
            const mon = monitors.find((m) => m.id === tab.monitorId);
            if (!mon) return null;
            return (
              <div
                key={tab.monitorId}
                className={`relative h-full w-full ${
                  splitView && tab.monitorId === activeMonitorId
                    ? "ring-1 ring-[#00D4B8]/70"
                    : ""
                }`}
              >
                <RemoteViewport
                  monitor={mon}
                  streamConfig={tab.config}
                  relativeMouse={relativeMouse}
                  viewOnly={viewOnly}
                  showTelemetry={showTelemetry}
                  telemetryMode={telemetryMode}
                  telemetry={telemetryByMon[mon.id] || null}
                  rttMs={rttMs}
                  jitterMs={jitterMs}
                  sessionElapsedSec={sessionElapsedSec}
                  bytesReceived={bytesReceived}
                  transportLabel={transportLabel}
                  registerFrameSink={registerFrameSink}
                  registerDecoderReset={registerDecoderReset}
                  onNeedKeyframe={handleNeedKeyframe}
                  onFallbackToMjpeg={handleFallbackToMjpeg}
                  onMouseMove={(mid, nx, ny, rel, dx, dy) => {
                    if (viewOnly) return;
                    clientRef.current?.sendMouseMove(mid, nx, ny, rel, dx, dy);
                  }}
                  onMouseButton={(mid, btn, down, nx, ny) => {
                    if (viewOnly) return;
                    clientRef.current?.sendMouseButton(mid, btn, down, nx, ny);
                  }}
                  onMouseWheel={(mid, dx, dy) => {
                    if (viewOnly) return;
                    clientRef.current?.sendMouseWheel(mid, dx, dy);
                  }}
                  onFocusViewport={(mid) => setActiveMonitorId(mid)}
                />
              </div>
            );
          })}
        </div>
      )}

      {/* Registry-Driven Controls: MobileControlRail (Android) vs FloatingHud (Desktop/Popout) */}
      {isAndroid ? (
        <MobileControlRail
          ctx={sessionCtx}
          hostTitle={hostTitle}
          drawerOpen={mobileDrawerOpen}
          setDrawerOpen={setMobileDrawerOpen}
          onSelectMonitor={handleSelectMobileMonitor}
          onDisconnect={handleDisconnect}
          hidden={Boolean(openOverlays.keyboard)}
        />
      ) : (
        <FloatingHud ctx={sessionCtx} onDisconnect={handleDisconnect} />
      )}

      {/* Dynamically Mounted Feature Overlays (Terminal, VirtualKeyboard, ShortcutBar, ViewOnlyBadge, etc.) */}
      {platformFeatures.map((plugin) => {
        const Overlay = plugin.OverlayComponent;
        if (!Overlay) return null;
        const shouldShow = plugin.alwaysRenderOverlay
          ? true
          : Boolean(openOverlays[plugin.id]);
        if (!shouldShow) return null;
        return (
          <Overlay
            key={plugin.id}
            ctx={sessionCtx}
            onClose={() => sessionCtx.setOverlayOpen(plugin.id, false)}
          />
        );
      })}

      {/* Reconnecting Banner */}
      {reconnectingInfo && (
        <div
          className={`uu-glass pointer-events-none fixed top-4 z-50 flex items-center gap-2 rounded-full border border-amber-400/45 bg-amber-500/15 px-3.5 py-1.5 text-xs font-medium text-amber-200 shadow-xl ${
            isAndroid ? "right-16" : "right-4"
          }`}
        >
          <Loader2 className="h-3.5 w-3.5 animate-spin text-amber-300" />
          <span>
            正在自动重连 ({reconnectingInfo.attempt}/{reconnectingInfo.maxAttempts})...
          </span>
        </div>
      )}

      {/* Toast Notification */}
      {toast && (
        <div
          className={`uu-glass pointer-events-none fixed top-20 z-50 rounded-xl border border-[#3B82F6]/45 px-3.5 py-2 text-xs text-white shadow-xl ${
            isAndroid ? "right-16" : "right-4 border-[#00D4B8]/40 text-[#00D4B8]"
          }`}
        >
          {toast}
        </div>
      )}
    </div>
  );
};
