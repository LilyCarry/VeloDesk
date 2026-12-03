import React from "react";
import { Command } from "lucide-react";
import { ShortcutBar } from "../components/ShortcutBar";
import {
  FeatureOverlayProps,
  registerFeature,
} from "../registry/featureRegistry";

const ShortcutsOverlay: React.FC<FeatureOverlayProps> = ({ ctx, onClose }) => {
  if (ctx.platform === "android" && ctx.openOverlays.keyboard) {
    return null;
  }
  return (
    <ShortcutBar
      shortcuts={ctx.shortcuts}
      disabled={ctx.viewOnly}
      isMobile={ctx.platform === "android"}
      onSaveShortcuts={ctx.saveShortcuts}
      onSendCombo={(keys, holdMs) => {
        if (ctx.viewOnly) return;
        ctx.client?.sendShortcutCombo(keys, holdMs);
      }}
      onSendMacro={(steps) => {
        if (ctx.viewOnly) return;
        ctx.client?.sendMacroSequence(steps);
      }}
      onClose={onClose}
    />
  );
};

export function registerShortcutsFeature(): void {
  registerFeature({
    id: "shortcuts",
    label: "快捷键",
    shortLabel: "快捷栏",
    icon: Command,
    group: "input",
    platforms: ["desktop", "android", "popout"],
    order: 60,
    isActive: (ctx) => Boolean(ctx.openOverlays.shortcuts),
    onClick: (ctx) => ctx.toggleOverlay("shortcuts"),
    OverlayComponent: ShortcutsOverlay,
  });
}
