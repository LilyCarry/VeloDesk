import React, { useState } from "react";
import { ChevronDown, Eye, EyeOff, PhoneOff } from "lucide-react";
import {
  getFeaturesForPlatform,
  RemoteSessionContext,
  resolveFeatureAccent,
  resolveFeatureIcon,
  resolveFeatureLabel,
} from "../registry/featureRegistry";
import { ActionPillButton } from "../ui";

export interface FloatingHudProps {
  ctx: RemoteSessionContext;
  onDisconnect: () => void;
}

export const FloatingHud: React.FC<FloatingHudProps> = ({ ctx, onDisconnect }) => {
  const [expanded, setExpanded] = useState(false);

  const features = getFeaturesForPlatform(ctx.platform);
  const activePopoverPlugin = ctx.openPopoverId
    ? features.find((f) => f.id === ctx.openPopoverId && f.PopoverComponent)
    : undefined;
  const ActivePopover = activePopoverPlugin?.PopoverComponent;

  const isOpen = expanded || Boolean(activePopoverPlugin);

  return (
    <div
      className="fixed top-11 left-1/2 z-30 flex -translate-x-1/2 flex-col items-center select-none"
      onMouseEnter={() => setExpanded(true)}
      onMouseLeave={() => {
        if (!ctx.openPopoverId) setExpanded(false);
      }}
      onMouseDown={(e) => e.stopPropagation()}
    >
      {/* Collapsed Status Pill vs Expanded Registry-Driven UU Bar */}
      {!isOpen ? (
        <button
          type="button"
          onClick={() => setExpanded(true)}
          className="uu-glass flex items-center gap-2 rounded-full px-3.5 py-1 text-[11px] text-slate-200 shadow-lg hover:border-[#00D4B8]/50 cursor-pointer"
        >
          <span
            className={`h-2 w-2 rounded-full ${
              ctx.viewOnly ? "bg-amber-400" : "bg-[#00D4B8]"
            }`}
          />
          <span className="tabular-nums font-mono">
            {ctx.telemetry
              ? `${Math.round(ctx.telemetry.actual_fps)}fps`
              : `${ctx.activeConfig.fps}fps`}{" "}
            · {(ctx.activeConfig.bitrate_kbps / 1000).toFixed(1)}M
          </span>
          {ctx.rttMs !== null && (
            <span className="font-mono text-emerald-400 tabular-nums">
              {ctx.rttMs}ms
            </span>
          )}
          {ctx.viewOnly && <Eye className="h-3 w-3 text-amber-300" />}
          {ctx.activeCurtain && <EyeOff className="h-3 w-3 text-[#00D4B8]" />}
          <ChevronDown className="h-3 w-3 text-slate-400" />
        </button>
      ) : (
        <div className="uu-glass flex max-w-[96vw] flex-wrap items-center justify-center gap-1 rounded-2xl px-2.5 py-1.5 shadow-2xl">
          {features.map((plugin) => {
            const Icon = resolveFeatureIcon(plugin, ctx);
            const label = resolveFeatureLabel(plugin, ctx, true);
            const accent = resolveFeatureAccent(plugin, ctx);
            const active = plugin.isActive ? plugin.isActive(ctx) : false;
            const badge = plugin.badge ? plugin.badge(ctx) : null;

            return (
              <ActionPillButton
                key={plugin.id}
                icon={Icon}
                label={label}
                accent={accent}
                active={active}
                badge={badge}
                title={plugin.description || resolveFeatureLabel(plugin, ctx, false)}
                onClick={() => plugin.onClick?.(ctx)}
              />
            );
          })}

          {ctx.showTelemetry && (
            <button
              type="button"
              onClick={() =>
                ctx.setTelemetryMode(
                  ctx.telemetryMode === "detailed" ? "compact" : "detailed",
                )
              }
              title="切换左上角性能浮窗详细/精简模式"
              className="rounded-lg border border-white/10 bg-white/5 px-2 py-1 text-[11px] text-slate-300 hover:border-[#00D4B8]/50 hover:text-[#00D4B8] cursor-pointer"
            >
              {ctx.telemetryMode === "detailed" ? "详尽指标" : "精简指标"}
            </button>
          )}

          <div className="mx-0.5 h-4 w-px bg-white/10" />

          <button
            type="button"
            onClick={onDisconnect}
            className="flex items-center gap-1 rounded-lg bg-rose-500/20 px-2.5 py-1 text-[11px] font-medium text-rose-300 hover:bg-rose-500/35 cursor-pointer"
          >
            <PhoneOff className="h-3.5 w-3.5" />
            断开
          </button>
        </div>
      )}

      {/* Active Feature Popover (Dynamically Resolved from Feature Registry) */}
      {ActivePopover && (
        <div className="mt-2">
          <ActivePopover ctx={ctx} onClose={() => ctx.setOpenPopoverId(null)} />
        </div>
      )}
    </div>
  );
};
