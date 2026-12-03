import type { ComponentType } from "react";
import type { PillAccent } from "../ui/ActionPillButton";
import type {
  AppIsolationStatusPayload,
  EncoderTelemetry,
  IsolateMode,
  MobileInputMode,
  MonitorInfo,
  OrientationMode,
  PlatformKind,
  PrivacyConfig,
  ShortcutItem,
  StreamConfig,
  StreamProfilePreset,
  TelemetryMode,
  TermExitPayload,
  TermOutputPayload,
  WindowInfo,
} from "../lib/types";
import type { RemoteWsClient } from "../lib/wsClient";

export type FeatureGroup =
  | "quality"
  | "control"
  | "input"
  | "tools"
  | "security"
  | "display";

export interface TermEventSubscriber {
  onOutput: (payload: TermOutputPayload) => void;
  onExit: (payload: TermExitPayload) => void;
}

export interface RemoteSessionContext {
  platform: PlatformKind;
  client: RemoteWsClient | null;
  monitors: MonitorInfo[];
  activeMonitor: MonitorInfo;
  activeConfig: StreamConfig;
  activePreset: StreamProfilePreset;
  availableEncoders: string[];
  telemetry: EncoderTelemetry | null;
  rttMs: number | null;
  jitterMs: number | null;
  bytesReceived: number;
  sessionElapsedSec: number;
  wsUrl: string;
  autoSyncClipboard: boolean;
  privacy: PrivacyConfig;
  activeCurtain: boolean;
  viewOnly: boolean;
  relativeMouse: boolean;
  mobileInputMode: MobileInputMode;
  orientation: OrientationMode;
  isFullscreen: boolean;
  showTelemetry: boolean;
  telemetryMode: TelemetryMode;
  antiCutout: boolean;
  autoHideRail: boolean;
  viewportZoom: number;
  shortcuts: ShortcutItem[];
  windows: WindowInfo[];
  windowsLoading: boolean;
  isolationStatus: AppIsolationStatusPayload | null;
  openPopoverId: string | null;
  openOverlays: Record<string, boolean>;
  setOpenPopoverId: (id: string | null) => void;
  togglePopover: (id: string) => void;
  toggleOverlay: (id: string) => void;
  setOverlayOpen: (id: string, open: boolean) => void;
  changeConfig: (next: StreamConfig, preset: StreamProfilePreset) => void;
  setViewOnly: (enabled: boolean) => void;
  setRelativeMouse: (enabled: boolean) => void;
  setMobileInputMode: (mode: MobileInputMode) => void;
  setOrientation: (mode: OrientationMode) => void;
  toggleFullscreen: () => void;
  toggleTelemetry: () => void;
  setTelemetryMode: (mode: TelemetryMode) => void;
  setAntiCutout: (enabled: boolean) => void;
  setAutoHideRail: (enabled: boolean) => void;
  setViewportZoom: (zoom: number) => void;
  updatePrivacy: (next: PrivacyConfig) => void;
  setAutoSyncClipboard: (enabled: boolean) => void;
  syncClipboard: () => Promise<void>;
  saveShortcuts: (next: ShortcutItem[]) => void;
  refreshWindows: () => void;
  isolateApp: (windowId: number, mode: IsolateMode) => void;
  restoreApp: (windowId?: number | null) => void;
  showToast: (msg: string) => void;
  subscribeTermEvents: (subscriber: TermEventSubscriber) => () => void;
}

export interface FeaturePopoverProps {
  ctx: RemoteSessionContext;
  onClose: () => void;
}

export interface FeatureOverlayProps {
  ctx: RemoteSessionContext;
  onClose: () => void;
}

export interface RemoteFeaturePlugin {
  id: string;
  label: string | ((ctx: RemoteSessionContext) => string);
  shortLabel?: string | ((ctx: RemoteSessionContext) => string);
  description?: string;
  icon: ComponentType<{ className?: string }>;
  getIcon?: (ctx: RemoteSessionContext) => ComponentType<{ className?: string }>;
  group: FeatureGroup;
  platforms: PlatformKind[];
  order: number;
  accent?: PillAccent | ((ctx: RemoteSessionContext) => PillAccent);
  isActive?: (ctx: RemoteSessionContext) => boolean;
  badge?: (ctx: RemoteSessionContext) => string | null;
  onClick?: (ctx: RemoteSessionContext) => void;
  PopoverComponent?: ComponentType<FeaturePopoverProps>;
  OverlayComponent?: ComponentType<FeatureOverlayProps>;
  /**
   * When true, OverlayComponent is mounted whenever isActive(ctx) or openOverlays[id] is true
   * (useful for passive badges like View-Only indicator).
   */
  alwaysRenderOverlay?: boolean;
}

const featureMap = new Map<string, RemoteFeaturePlugin>();

export function registerFeature(plugin: RemoteFeaturePlugin): void {
  featureMap.set(plugin.id, plugin);
}

export function unregisterFeature(id: string): void {
  featureMap.delete(id);
}

export function getFeatureById(id: string): RemoteFeaturePlugin | undefined {
  return featureMap.get(id);
}

export function getFeaturesForPlatform(platform: PlatformKind): RemoteFeaturePlugin[] {
  return Array.from(featureMap.values())
    .filter((f) => f.platforms.includes(platform))
    .sort((a, b) => a.order - b.order);
}

export function resolveFeatureLabel(
  plugin: RemoteFeaturePlugin,
  ctx: RemoteSessionContext,
  useShort = false,
): string {
  if (useShort && plugin.shortLabel !== undefined) {
    return typeof plugin.shortLabel === "function"
      ? plugin.shortLabel(ctx)
      : plugin.shortLabel;
  }
  return typeof plugin.label === "function" ? plugin.label(ctx) : plugin.label;
}

export function resolveFeatureIcon(
  plugin: RemoteFeaturePlugin,
  ctx: RemoteSessionContext,
): ComponentType<{ className?: string }> {
  return plugin.getIcon ? plugin.getIcon(ctx) : plugin.icon;
}

export function resolveFeatureAccent(
  plugin: RemoteFeaturePlugin,
  ctx: RemoteSessionContext,
): PillAccent {
  if (!plugin.accent) return "cyan";
  return typeof plugin.accent === "function" ? plugin.accent(ctx) : plugin.accent;
}
