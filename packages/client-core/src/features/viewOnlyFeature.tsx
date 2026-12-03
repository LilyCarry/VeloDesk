import React from "react";
import { Eye, EyeOff } from "lucide-react";
import { FeatureOverlayProps, registerFeature } from "../registry/featureRegistry";

const ViewOnlyBadgeOverlay: React.FC<FeatureOverlayProps> = ({ ctx }) => {
  if (!ctx.viewOnly) return null;
  return (
    <div
      className={`uu-glass pointer-events-auto fixed bottom-4 z-30 flex items-center gap-2 rounded-full border border-amber-400/50 bg-amber-500/15 px-3 py-1.5 text-xs text-amber-200 shadow-lg select-none ${
        ctx.platform === "android" ? "right-16" : "right-4"
      }`}
      onMouseDown={(e) => e.stopPropagation()}
      onTouchStart={(e) => e.stopPropagation()}
    >
      <Eye className="h-3.5 w-3.5 text-amber-300" />
      <span className="font-medium">只读观摩模式（键鼠输入已禁用）</span>
      <button
        type="button"
        onClick={() => ctx.setViewOnly(false)}
        className="rounded-full bg-amber-400/20 px-2 py-0.5 text-[10px] font-semibold text-amber-100 hover:bg-amber-400/35 cursor-pointer"
      >
        恢复控制
      </button>
    </div>
  );
};

export function registerViewOnlyFeature(): void {
  registerFeature({
    id: "view_only",
    label: (ctx) => (ctx.viewOnly ? "只读中" : "只读模式"),
    shortLabel: "只读",
    description: "开启后服务端与本地同时禁止鼠标键盘输入，仅观看屏幕",
    icon: Eye,
    getIcon: (ctx) => (ctx.viewOnly ? Eye : EyeOff),
    group: "security",
    platforms: ["desktop", "android", "popout"],
    order: 20,
    accent: "amber",
    isActive: (ctx) => ctx.viewOnly,
    badge: (ctx) => (ctx.viewOnly ? "RO" : null),
    onClick: (ctx) => ctx.setViewOnly(!ctx.viewOnly),
    OverlayComponent: ViewOnlyBadgeOverlay,
    alwaysRenderOverlay: true,
  });
}
