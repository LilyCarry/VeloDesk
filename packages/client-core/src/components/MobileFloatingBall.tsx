import React, { useRef, useState } from "react";
import {
  Eye,
  Monitor,
  PhoneOff,
  SlidersHorizontal,
  X,
} from "lucide-react";
import {
  getFeaturesForPlatform,
  RemoteSessionContext,
  resolveFeatureAccent,
  resolveFeatureIcon,
  resolveFeatureLabel,
} from "../registry/featureRegistry";
import { ActionPillButton } from "../ui";

export interface MobileFloatingBallProps {
  ctx: RemoteSessionContext;
  hostTitle: string;
  onSelectMonitor: (monitorId: number) => void;
  onDisconnect: () => void;
}

const BALL_SIZE = 48;
const EDGE_MARGIN = 10;

export const MobileFloatingBall: React.FC<MobileFloatingBallProps> = ({
  ctx,
  hostTitle,
  onSelectMonitor,
  onDisconnect,
}) => {
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [ballPos, setBallPos] = useState(() => ({
    x:
      typeof window !== "undefined"
        ? Math.max(EDGE_MARGIN, window.innerWidth - BALL_SIZE - EDGE_MARGIN)
        : 300,
    y: typeof window !== "undefined" ? Math.round(window.innerHeight * 0.32) : 220,
  }));
  const [dragging, setDragging] = useState(false);

  const dragRef = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    origX: number;
    origY: number;
    moved: boolean;
  } | null>(null);

  const features = getFeaturesForPlatform("android");
  const activePopoverPlugin = ctx.openPopoverId
    ? features.find((f) => f.id === ctx.openPopoverId && f.PopoverComponent)
    : undefined;
  const ActivePopover = activePopoverPlugin?.PopoverComponent;

  const handleBallPointerDown = (e: React.PointerEvent) => {
    e.stopPropagation();
    dragRef.current = {
      pointerId: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      origX: ballPos.x,
      origY: ballPos.y,
      moved: false,
    };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  };

  const handleBallPointerMove = (e: React.PointerEvent) => {
    const d = dragRef.current;
    if (!d || d.pointerId !== e.pointerId) return;
    e.stopPropagation();
    const dx = e.clientX - d.startX;
    const dy = e.clientY - d.startY;
    if (Math.hypot(dx, dy) > 6) {
      d.moved = true;
      setDragging(true);
    }
    const maxW = Math.max(EDGE_MARGIN, window.innerWidth - BALL_SIZE - EDGE_MARGIN);
    const maxH = Math.max(EDGE_MARGIN, window.innerHeight - BALL_SIZE - EDGE_MARGIN);
    setBallPos({
      x: Math.min(maxW, Math.max(EDGE_MARGIN, d.origX + dx)),
      y: Math.min(maxH, Math.max(EDGE_MARGIN, d.origY + dy)),
    });
  };

  const handleBallPointerUp = (e: React.PointerEvent) => {
    const d = dragRef.current;
    if (!d || d.pointerId !== e.pointerId) return;
    e.stopPropagation();
    dragRef.current = null;
    setDragging(false);

    if (!d.moved) {
      setDrawerOpen(true);
      return;
    }

    // Snap smoothly to nearest left or right screen edge
    const screenW = window.innerWidth;
    const snapX =
      ballPos.x + BALL_SIZE / 2 < screenW / 2
        ? EDGE_MARGIN
        : Math.max(EDGE_MARGIN, screenW - BALL_SIZE - EDGE_MARGIN);
    setBallPos((prev) => ({ x: snapX, y: prev.y }));
  };

  return (
    <>
      {/* Edge-Snapping Semi-Transparent Floating Ball */}
      {!drawerOpen && !ActivePopover && (
        <button
          type="button"
          onTouchStart={(e) => e.stopPropagation()}
          onPointerDown={handleBallPointerDown}
          onPointerMove={handleBallPointerMove}
          onPointerUp={handleBallPointerUp}
          onPointerCancel={handleBallPointerUp}
          style={{
            width: BALL_SIZE,
            height: BALL_SIZE,
            transform: `translate3d(${ballPos.x}px, ${ballPos.y}px, 0)`,
          }}
          aria-label="打开控制菜单"
          className={`velodesk-touch-none fixed top-0 left-0 z-30 flex items-center justify-center rounded-full border bg-[#0F141D]/78 text-[#00D4B8] shadow-[0_6px_22px_rgba(0,0,0,0.65)] backdrop-blur-md cursor-pointer ${
            dragging ? "" : "transition-transform duration-200 ease-out"
          } ${
            ctx.viewOnly
              ? "border-amber-400/70 text-amber-300"
              : "border-[#00D4B8]/60"
          }`}
        >
          <div className="flex flex-col items-center justify-center">
            <SlidersHorizontal className="h-5 w-5" />
            {ctx.rttMs !== null && (
              <span className="mt-0.5 font-mono text-[8px] leading-none text-slate-300 tabular-nums">
                {ctx.rttMs}ms
              </span>
            )}
          </div>
        </button>
      )}

      {/* UU-Styled Feature Grid Drawer */}
      {drawerOpen && !ActivePopover && (
        <div
          className="fixed inset-0 z-40 flex items-end justify-center bg-black/60 p-3 backdrop-blur-xs sm:items-center"
          onTouchStart={(e) => e.stopPropagation()}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => setDrawerOpen(false)}
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="uu-glass w-full max-w-md rounded-3xl p-4 shadow-2xl"
          >
            {/* Header */}
            <div className="mb-3 flex items-center justify-between border-b border-white/10 pb-3">
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="h-2 w-2 rounded-full bg-[#00D4B8]" />
                  <span className="truncate text-sm font-semibold text-white">
                    {hostTitle}
                  </span>
                  {ctx.viewOnly && (
                    <span className="inline-flex items-center gap-1 rounded-full bg-amber-400/20 px-2 py-0.5 text-[10px] text-amber-200">
                      <Eye className="h-3 w-3" />
                      只读
                    </span>
                  )}
                </div>
                <div className="mt-0.5 font-mono text-[10px] text-slate-400 tabular-nums">
                  {ctx.telemetry
                    ? `${Math.round(ctx.telemetry.actual_fps)}fps · ${(ctx.telemetry.actual_kbps / 1000).toFixed(1)}Mbps`
                    : `${ctx.activeConfig.fps}fps`}{" "}
                  · RTT {ctx.rttMs !== null ? `${ctx.rttMs}ms` : "--"}
                </div>
              </div>
              <button
                type="button"
                onClick={() => setDrawerOpen(false)}
                className="rounded-xl p-1.5 text-slate-400 hover:bg-white/10 hover:text-white cursor-pointer"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            {/* Monitor Switcher */}
            {ctx.monitors.length > 1 && (
              <div className="mb-3 flex items-center gap-1.5 overflow-x-auto pb-1">
                {ctx.monitors.map((m) => {
                  const active = m.id === ctx.activeMonitor.id;
                  return (
                    <button
                      key={m.id}
                      type="button"
                      onClick={() => {
                        onSelectMonitor(m.id);
                        setDrawerOpen(false);
                      }}
                      className={`flex shrink-0 items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs transition cursor-pointer ${
                        active
                          ? "border-[#00D4B8] bg-[#00D4B8]/18 text-[#00D4B8]"
                          : "border-white/10 bg-[#0B0E14] text-slate-300"
                      }`}
                    >
                      <Monitor className="h-3.5 w-3.5" />
                      <span>
                        显示器 {m.id + 1}
                        {m.is_primary ? " (主)" : ""}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}

            {/* Dynamic Grid of Android-Registered Feature Plugins */}
            <div className="grid grid-cols-4 gap-2">
              {features.map((plugin) => {
                const Icon = resolveFeatureIcon(plugin, ctx);
                const label = resolveFeatureLabel(plugin, ctx, true);
                const accent = resolveFeatureAccent(plugin, ctx);
                const active = plugin.isActive ? plugin.isActive(ctx) : false;
                const badge = plugin.badge ? plugin.badge(ctx) : null;

                return (
                  <ActionPillButton
                    key={plugin.id}
                    size="tile"
                    icon={Icon}
                    label={label}
                    accent={accent}
                    active={active}
                    badge={badge}
                    onClick={() => {
                      plugin.onClick?.(ctx);
                      if (!plugin.PopoverComponent) {
                        setDrawerOpen(false);
                      }
                    }}
                  />
                );
              })}
            </div>

            {/* Disconnect Action */}
            <button
              type="button"
              onClick={() => {
                setDrawerOpen(false);
                onDisconnect();
              }}
              className="mt-3 flex w-full items-center justify-center gap-2 rounded-2xl border border-rose-500/35 bg-rose-500/18 py-2.5 text-xs font-semibold text-rose-200 active:scale-98 cursor-pointer"
            >
              <PhoneOff className="h-4 w-4" />
              断开远程连接
            </button>
          </div>
        </div>
      )}

      {/* Active Feature Popover Modal Sheet on Android */}
      {ActivePopover && (
        <div
          className="fixed inset-0 z-40 flex items-center justify-center bg-black/65 p-3 backdrop-blur-xs"
          onTouchStart={(e) => e.stopPropagation()}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => {
            ctx.setOpenPopoverId(null);
            setDrawerOpen(false);
          }}
        >
          <div onClick={(e) => e.stopPropagation()}>
            <ActivePopover
              ctx={ctx}
              onClose={() => {
                ctx.setOpenPopoverId(null);
                setDrawerOpen(false);
              }}
            />
          </div>
        </div>
      )}
    </>
  );
};
