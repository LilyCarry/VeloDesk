import { RotateCw, Smartphone } from "lucide-react";
import { OrientationMode } from "../lib/types";
import { registerFeature } from "../registry/featureRegistry";

const NEXT_ORIENTATION: Record<OrientationMode, OrientationMode> = {
  auto: "landscape",
  landscape: "portrait",
  portrait: "auto",
};

const LABELS: Record<OrientationMode, string> = {
  auto: "自动旋转",
  landscape: "锁定横屏",
  portrait: "锁定竖屏",
};

export function registerOrientationFeature(): void {
  registerFeature({
    id: "orientation",
    label: (ctx) => LABELS[ctx.orientation],
    shortLabel: (ctx) => LABELS[ctx.orientation],
    description: "通过原生 Android 壳锁定横屏、竖屏或自动旋转",
    icon: RotateCw,
    getIcon: (ctx) => (ctx.orientation === "portrait" ? Smartphone : RotateCw),
    group: "display",
    platforms: ["android"],
    order: 110,
    isActive: (ctx) => ctx.orientation !== "auto",
    badge: (ctx) =>
      ctx.orientation === "landscape"
        ? "横"
        : ctx.orientation === "portrait"
          ? "竖"
          : null,
    onClick: (ctx) => {
      const next = NEXT_ORIENTATION[ctx.orientation];
      ctx.setOrientation(next);
      ctx.showToast(`屏幕方向已切换：${LABELS[next]}`);
    },
  });
}
