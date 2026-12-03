import React from "react";
import { Keyboard } from "lucide-react";
import { MobileKeyboardPanel } from "../components/MobileKeyboardPanel";
import { VirtualKeyboard } from "../components/VirtualKeyboard";
import {
  FeatureOverlayProps,
  registerFeature,
} from "../registry/featureRegistry";

const KeyboardOverlay: React.FC<FeatureOverlayProps> = ({ ctx, onClose }) => {
  if (ctx.platform === "android") {
    return <MobileKeyboardPanel ctx={ctx} onClose={onClose} />;
  }
  return (
    <VirtualKeyboard
      isMobile={false}
      disabled={ctx.viewOnly}
      onKeyEvent={(code, down) => {
        if (ctx.viewOnly) return;
        ctx.client?.sendKeyEvent(code, down);
      }}
      onClose={onClose}
    />
  );
};

export function registerKeyboardFeature(): void {
  registerFeature({
    id: "keyboard",
    label: "模拟键盘",
    shortLabel: "键盘",
    icon: Keyboard,
    group: "input",
    platforms: ["desktop", "android", "popout"],
    order: 50,
    isActive: (ctx) => Boolean(ctx.openOverlays.keyboard),
    onClick: (ctx) => ctx.toggleOverlay("keyboard"),
    OverlayComponent: KeyboardOverlay,
  });
}
