// Shared Core Library
export * from "./lib/types";
export * from "./lib/decoder";
export * from "./lib/deviceProbe";
export * from "./lib/updater";
export * from "./lib/wsClient";
export * from "./lib/platformBridge";

// UI Primitives
export * from "./ui";

// Declarative Feature Plugin Registry
export * from "./registry/featureRegistry";
export * from "./features";

// Shared Components
export { DeviceHub } from "./components/DeviceHub";
export type { DeviceHubProps } from "./components/DeviceHub";
export { HostPanel } from "./components/HostPanel";
export type { HostPanelProps } from "./components/HostPanel";
export { MonitorTabBar } from "./components/MonitorTabBar";
export type { MonitorTabBarProps } from "./components/MonitorTabBar";
export { RemoteViewport } from "./components/RemoteViewport";
export type { RemoteViewportProps } from "./components/RemoteViewport";
export { MobileViewport } from "./components/MobileViewport";
export type { MobileViewportProps } from "./components/MobileViewport";
export { VirtualMouseOverlay } from "./components/VirtualMouseOverlay";
export type { VirtualMouseOverlayProps } from "./components/VirtualMouseOverlay";
export { FloatingHud } from "./components/FloatingHud";
export type { FloatingHudProps } from "./components/FloatingHud";
export { MobileFloatingBall } from "./components/MobileFloatingBall";
export type { MobileFloatingBallProps } from "./components/MobileFloatingBall";
export { MobileControlRail } from "./components/MobileControlRail";
export type { MobileControlRailProps } from "./components/MobileControlRail";
export { MobileKeyboardPanel } from "./components/MobileKeyboardPanel";
export type { MobileKeyboardPanelProps } from "./components/MobileKeyboardPanel";
export { MobileHubShell } from "./components/MobileHubShell";
export type { MobileHubShellProps } from "./components/MobileHubShell";
export { MobileWallpaper, OsBadgeIcon } from "./components/MobileWallpaper";
export type { MobileWallpaperProps, OsBadgeIconProps } from "./components/MobileWallpaper";
export { RemoteSession } from "./components/RemoteSession";
export type { RemoteSessionProps } from "./components/RemoteSession";
export { ShortcutBar } from "./components/ShortcutBar";
export type { ShortcutBarProps } from "./components/ShortcutBar";
export { ShortcutEditorModal } from "./components/ShortcutEditorModal";
export type { ShortcutEditorModalProps } from "./components/ShortcutEditorModal";
export { VirtualKeyboard } from "./components/VirtualKeyboard";
export type { VirtualKeyboardProps } from "./components/VirtualKeyboard";
export { UpdateCheckCard } from "./components/UpdateCheckCard";
export type { UpdateCheckCardProps } from "./components/UpdateCheckCard";
