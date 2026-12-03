import { Maximize2, Minimize2 } from "lucide-react";
import { registerFeature } from "../registry/featureRegistry";

export function registerFullscreenFeature(): void {
  registerFeature({
    id: "fullscreen",
    label: (ctx) =>
      ctx.platform === "android"
        ? ctx.isFullscreen
          ? "退出沉浸"
          : "沉浸全屏"
        : ctx.isFullscreen
          ? "退出全屏"
          : "全屏",
    shortLabel: "全屏",
    icon: Maximize2,
    getIcon: (ctx) => (ctx.isFullscreen ? Minimize2 : Maximize2),
    group: "display",
    platforms: ["desktop", "android", "popout"],
    order: 100,
    isActive: (ctx) => ctx.isFullscreen,
    onClick: (ctx) => ctx.toggleFullscreen(),
  });
}
