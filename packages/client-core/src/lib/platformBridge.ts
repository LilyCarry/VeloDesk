import {
  HostStatusSnapshot,
  MonitorInfo,
  OrientationMode,
  PlatformKind,
  PrivacyConfig,
  SavedDevice,
  ShortcutItem,
} from "./types";

export interface VeloAndroidBridge {
  setImmersive(enabled: boolean): void;
  setOrientation(mode: string): void;
  setKeepScreenOn(enabled: boolean): void;
  getClipboardText(): string;
  setClipboardText(text: string): void;
  loadStorage(key: string): string;
  saveStorage(key: string, value: string): void;
  isAndroidNative(): boolean;
  getAppVersion?(): string;
  downloadAndInstallApk?(url: string, fileName: string): void;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
    VeloAndroid?: VeloAndroidBridge;
  }
}

export function isTauriEnv(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

export function isAndroidNativeEnv(): boolean {
  if (typeof window === "undefined") return false;
  try {
    return Boolean(window.VeloAndroid?.isAndroidNative?.());
  } catch {
    return false;
  }
}

export function detectPlatform(isPopout = false): PlatformKind {
  if (typeof window !== "undefined") {
    const params = new URLSearchParams(window.location.search);
    if (params.get("platform") === "android" || isAndroidNativeEnv()) {
      return "android";
    }
  }
  return isPopout ? "popout" : "desktop";
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export const DEFAULT_SHORTCUTS: ShortcutItem[] = [
  {
    id: "preset-cad",
    label: "Ctrl+Alt+Del",
    accent: "amber",
    is_macro: false,
    keys: ["ControlLeft", "AltLeft", "Delete"],
    hold_ms: 60,
    steps: [],
    pinned: true,
  },
  {
    id: "preset-taskmgr",
    label: "任务管理器",
    accent: "cyan",
    is_macro: false,
    keys: ["ControlLeft", "ShiftLeft", "Escape"],
    hold_ms: 50,
    steps: [],
    pinned: true,
  },
  {
    id: "preset-desktop",
    label: "显示桌面",
    accent: "cyan",
    is_macro: false,
    keys: ["MetaLeft", "KeyD"],
    hold_ms: 50,
    steps: [],
    pinned: true,
  },
  {
    id: "preset-alttab",
    label: "切换窗口",
    accent: "slate",
    is_macro: false,
    keys: ["AltLeft", "Tab"],
    hold_ms: 50,
    steps: [],
    pinned: true,
  },
  {
    id: "preset-lock",
    label: "快速锁屏",
    accent: "rose",
    is_macro: false,
    keys: ["MetaLeft", "KeyL"],
    hold_ms: 50,
    steps: [],
    pinned: true,
  },
  {
    id: "preset-snip",
    label: "区域截图",
    accent: "cyan",
    is_macro: false,
    keys: ["MetaLeft", "ShiftLeft", "KeyS"],
    hold_ms: 50,
    steps: [],
    pinned: true,
  },
];

function readPersistentKey(key: string): string | null {
  if (isAndroidNativeEnv()) {
    try {
      const val = window.VeloAndroid?.loadStorage(key);
      if (val && val.length > 0) return val;
    } catch {
      // fall through to localStorage
    }
  }
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function writePersistentKey(key: string, value: string): void {
  if (isAndroidNativeEnv()) {
    try {
      window.VeloAndroid?.saveStorage(key, value);
    } catch {
      // ignore
    }
  }
  try {
    localStorage.setItem(key, value);
  } catch {
    // ignore
  }
}

export async function readClipboardText(): Promise<string> {
  if (isAndroidNativeEnv()) {
    try {
      return window.VeloAndroid?.getClipboardText() || "";
    } catch {
      return "";
    }
  }
  try {
    return (await navigator.clipboard?.readText()) || "";
  } catch {
    return "";
  }
}

export async function writeClipboardText(text: string): Promise<void> {
  if (isAndroidNativeEnv()) {
    try {
      window.VeloAndroid?.setClipboardText(text);
      return;
    } catch {
      // fallback
    }
  }
  try {
    await navigator.clipboard?.writeText(text);
  } catch {
    // ignore
  }
}

export function setAndroidImmersive(enabled: boolean): void {
  if (isAndroidNativeEnv()) {
    try {
      window.VeloAndroid?.setImmersive(enabled);
    } catch {
      // ignore
    }
  }
}

export function setAndroidOrientation(mode: OrientationMode): void {
  if (isAndroidNativeEnv()) {
    try {
      window.VeloAndroid?.setOrientation(mode);
    } catch {
      // ignore
    }
  }
}

export function setAndroidKeepScreenOn(enabled: boolean): void {
  if (isAndroidNativeEnv()) {
    try {
      window.VeloAndroid?.setKeepScreenOn(enabled);
    } catch {
      // ignore
    }
  }
}

export function onAndroidBackPressed(handler: () => void): () => void {
  if (typeof window === "undefined") return () => {};
  const listener = () => handler();
  window.addEventListener("velodesk:android-back", listener);
  return () => window.removeEventListener("velodesk:android-back", listener);
}

export function getAndroidAppVersion(): string | null {
  if (!isAndroidNativeEnv()) return null;
  try {
    const v = window.VeloAndroid?.getAppVersion?.();
    return v && v.trim().length > 0 ? v.trim() : null;
  } catch {
    return null;
  }
}

export async function getHostStatus(): Promise<HostStatusSnapshot | null> {
  if (!isTauriEnv()) return null;
  return tauriInvoke<HostStatusSnapshot>("get_host_status");
}

export async function listLocalMonitors(): Promise<MonitorInfo[]> {
  if (!isTauriEnv()) return [];
  return tauriInvoke<MonitorInfo[]>("list_local_monitors");
}

export async function updateHostPrivacy(
  config: PrivacyConfig,
): Promise<HostStatusSnapshot | null> {
  if (!isTauriEnv()) return null;
  return tauriInvoke<HostStatusSnapshot>("update_host_privacy", { config });
}

export async function rotateTempCode(): Promise<string> {
  if (!isTauriEnv()) return "000000";
  return tauriInvoke<string>("rotate_temp_code");
}

export async function setPermanentPassword(
  password: string | null,
): Promise<HostStatusSnapshot | null> {
  if (!isTauriEnv()) return null;
  return tauriInvoke<HostStatusSnapshot>("set_permanent_password", { password });
}

export async function setRelayUrl(
  relayUrl: string | null,
): Promise<HostStatusSnapshot | null> {
  if (!isTauriEnv()) return null;
  return tauriInvoke<HostStatusSnapshot>("set_relay_url", { relayUrl });
}

export async function setUnlockCredential(
  secret: string,
): Promise<HostStatusSnapshot | null> {
  if (!isTauriEnv()) return null;
  return tauriInvoke<HostStatusSnapshot>("set_unlock_credential_cmd", { secret });
}

export async function disconnectAllSessions(): Promise<HostStatusSnapshot | null> {
  if (!isTauriEnv()) return null;
  return tauriInvoke<HostStatusSnapshot>("disconnect_all_sessions");
}

export async function loadDevices(): Promise<SavedDevice[]> {
  if (isTauriEnv()) {
    return tauriInvoke<SavedDevice[]>("load_devices_cmd");
  }
  const raw = readPersistentKey("velodesk_devices");
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

export async function saveDevices(devices: SavedDevice[]): Promise<void> {
  if (isTauriEnv()) {
    await tauriInvoke("save_devices_cmd", { devices });
    return;
  }
  writePersistentKey("velodesk_devices", JSON.stringify(devices));
}

export async function loadShortcuts(): Promise<ShortcutItem[]> {
  if (isTauriEnv()) {
    return tauriInvoke<ShortcutItem[]>("load_shortcuts_cmd");
  }
  const raw = readPersistentKey("velodesk_shortcuts");
  if (!raw) return DEFAULT_SHORTCUTS;
  try {
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) && parsed.length > 0 ? parsed : DEFAULT_SHORTCUTS;
  } catch {
    return DEFAULT_SHORTCUTS;
  }
}

export async function saveShortcuts(items: ShortcutItem[]): Promise<void> {
  if (isTauriEnv()) {
    await tauriInvoke("save_shortcuts_cmd", { items });
    return;
  }
  writePersistentKey("velodesk_shortcuts", JSON.stringify(items));
}

export async function openMonitorWindow(params: {
  label: string;
  route: string;
  title: string;
  x?: number;
  y?: number;
  width?: number;
  height?: number;
}): Promise<void> {
  if (isTauriEnv()) {
    await tauriInvoke("open_monitor_window", params);
    return;
  }
  window.open(params.route, params.label, "width=1120,height=700");
}

export async function closeWindowByLabel(label: string): Promise<void> {
  if (isTauriEnv()) {
    await tauriInvoke("close_window", { label });
  } else {
    window.close();
  }
}

export async function emitCrossWindowEvent(
  eventName: string,
  payload: unknown,
): Promise<void> {
  if (isTauriEnv()) {
    const { emit } = await import("@tauri-apps/api/event");
    await emit(eventName, payload);
  }
  if (typeof BroadcastChannel !== "undefined") {
    const bc = new BroadcastChannel("velodesk-window-bus");
    bc.postMessage({ eventName, payload });
    bc.close();
  }
}

export async function listenCrossWindowEvent<T>(
  eventName: string,
  handler: (payload: T) => void,
): Promise<() => void> {
  const cleanups: Array<() => void> = [];
  if (isTauriEnv()) {
    const { listen } = await import("@tauri-apps/api/event");
    const unlisten = await listen<T>(eventName, (ev) => handler(ev.payload));
    cleanups.push(unlisten);
  }
  if (typeof BroadcastChannel !== "undefined") {
    const bc = new BroadcastChannel("velodesk-window-bus");
    bc.onmessage = (ev) => {
      if (ev.data?.eventName === eventName) {
        handler(ev.data.payload as T);
      }
    };
    cleanups.push(() => bc.close());
  }
  return () => {
    for (const fn of cleanups) fn();
  };
}
