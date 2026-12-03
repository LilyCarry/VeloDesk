import { Activity } from "lucide-react";
import { registerFeature } from "../registry/featureRegistry";

export function registerTelemetryFeature(): void {
  registerFeature({
    id: "telemetry",
    label: "性能浮窗",
    shortLabel: "帧率",
    description: "显示/隐藏实时编码帧率、码率与延迟浮窗",
    icon: Activity,
    group: "display",
    platforms: ["desktop", "android", "popout"],
    order: 95,
    isActive: (ctx) => ctx.showTelemetry,
    onClick: (ctx) => ctx.toggleTelemetry(),
  });
}
