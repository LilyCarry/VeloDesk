import React from "react";
import {
  AppWindow,
  ArrowUpDown,
  Cable,
  ChevronRight,
  Eye,
  EyeOff,
  Grid2x2,
  LayoutGrid,
  LogOut,
  Monitor,
  RotateCw,
  ShieldAlert,
  ShieldCheck,
  SquareTerminal,
} from "lucide-react";
import { getFeatureById, RemoteSessionContext } from "../../registry/featureRegistry";
import { DrawerPage, formatTrafficMb, UuSwitch } from "./UuSwitch";

export interface MainDrawerPageProps {
  ctx: RemoteSessionContext;
  onNavigate: (page: DrawerPage) => void;
  onCloseDrawer: () => void;
  onDisconnect: () => void;
}

export const MainDrawerPage: React.FC<MainDrawerPageProps> = ({
  ctx,
  onNavigate,
  onCloseDrawer,
  onDisconnect,
}) => {
  const invokeFeature = (id: string, closeAfter: boolean) => {
    const plugin = getFeatureById(id);
    if (!plugin) return;
    plugin.onClick?.(ctx);
    if (closeAfter) {
      onCloseDrawer();
    }
  };

  const privacyNeedsAttention =
    !ctx.privacy.black_screen_block_input || !ctx.privacy.auto_lock_on_disconnect;

  const quickTiles = [
    {
      id: "exit",
      label: "退出远控",
      icon: LogOut,
      active: false,
      badge: null as string | null,
      onClick: () => {
        onCloseDrawer();
        onDisconnect();
      },
    },
    {
      id: "orientation",
      label: "旋转屏幕",
      icon: RotateCw,
      active: ctx.orientation !== "auto",
      badge:
        ctx.orientation === "landscape"
          ? "横"
          : ctx.orientation === "portrait"
            ? "竖"
            : null,
      onClick: () => invokeFeature("orientation", false),
    },
    {
      id: "view_only",
      label: "仅观看",
      icon: ctx.viewOnly ? Eye : EyeOff,
      active: ctx.viewOnly,
      badge: ctx.viewOnly ? "开" : null,
      onClick: () => invokeFeature("view_only", false),
    },
    {
      id: "terminal",
      label: "远程终端",
      icon: SquareTerminal,
      active: Boolean(ctx.openOverlays.terminal),
      badge: null as string | null,
      onClick: () => invokeFeature("terminal", true),
    },
    {
      id: "app_isolate",
      label: "单应用",
      icon: AppWindow,
      active:
        ctx.openPopoverId === "app_isolate" ||
        Boolean(ctx.isolationStatus?.active_window_id),
      badge: ctx.isolationStatus?.active_window_id ? "开" : null,
      onClick: () => invokeFeature("app_isolate", true),
    },
  ];

  const groupedMenuEntries: Array<{
    page: DrawerPage;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
  }> = [
    { page: "display", label: "显示", icon: Monitor },
    { page: "security", label: "安全", icon: ShieldCheck },
    { page: "peripherals", label: "外设", icon: Cable },
    { page: "more", label: "更多", icon: LayoutGrid },
  ];

  return (
    <div className="h-full min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 py-3.5 pb-6">
      {/* Top Traffic Counter */}
      <div className="flex items-center justify-between text-xs text-[#C4C9D4]">
        <div className="flex items-center gap-2">
          <span className="flex h-5 w-5 items-center justify-center rounded-full bg-white/15 text-white">
            <ArrowUpDown className="h-3 w-3" />
          </span>
          <span>本次连接已使用数据流量</span>
        </div>
        <span className="font-mono text-xs font-medium text-white tabular-nums">
          {formatTrafficMb(ctx.bytesReceived)}
        </span>
      </div>

      {/* Amber Privacy Status Link -> Navigates to < 安全 */}
      <button
        type="button"
        onClick={() => onNavigate("security")}
        className="mt-2.5 flex items-center justify-between rounded-xl py-1.5 text-left text-xs font-medium text-[#F59E0B] active:opacity-75 cursor-pointer"
      >
        <span className="flex items-center gap-2">
          <ShieldAlert className="h-4 w-4 shrink-0" />
          <span>
            {privacyNeedsAttention
              ? "隐私安全状态（未全部开启）"
              : "隐私安全状态（已开启防护）"}
          </span>
        </span>
        <ChevronRight className="h-4 w-4 shrink-0" />
      </button>

      {/* Horizontal Row of Rounded Square Quick Tiles */}
      <div className="mt-3 flex gap-2.5 overflow-x-auto pb-1.5">
        {quickTiles.map((tile) => {
          const Icon = tile.icon;
          return (
            <button
              key={tile.id}
              type="button"
              onClick={tile.onClick}
              className={`relative flex h-[68px] w-[62px] shrink-0 flex-col items-center justify-center gap-1.5 rounded-2xl transition active:scale-95 cursor-pointer ${
                tile.active
                  ? "bg-[#3B82F6]/25 text-white ring-1 ring-[#3B82F6]/80"
                  : "bg-[#32353B] text-[#E5E7EB]"
              }`}
            >
              {tile.badge && (
                <span className="absolute top-1 right-1 rounded bg-[#D97706] px-1 py-0.2 text-[9px] font-semibold leading-tight text-white">
                  {tile.badge}
                </span>
              )}
              <Icon className="h-5 w-5 stroke-[1.9]" />
              <span className="text-[11px] font-medium leading-none">
                {tile.label}
              </span>
            </button>
          );
        })}
      </div>

      {/* 操作 Section */}
      <div className="mt-3">
        <div className="mb-2 text-xs font-medium text-[#9CA3AF]">操作</div>

        <div className="overflow-hidden rounded-2xl bg-[#32353B]">
          {/* Blue / Dark Segmented Switch: 屏幕触控 | 鼠标指针 */}
          <div className="grid grid-cols-2 bg-[#2A2D33]">
            <button
              type="button"
              onClick={() => ctx.setMobileInputMode("touch")}
              className={`relative flex flex-col items-center justify-center py-3 text-sm font-medium transition cursor-pointer ${
                ctx.mobileInputMode === "touch"
                  ? "rounded-xl bg-[#3B82F6] text-white"
                  : "text-[#D1D5DB]"
              }`}
            >
              <span>屏幕触控</span>
              {ctx.mobileInputMode === "touch" && (
                <span className="mt-1 h-0.5 w-3 rounded-full bg-white/90" />
              )}
            </button>

            <button
              type="button"
              onClick={() => ctx.setMobileInputMode("virtual_mouse")}
              className={`relative flex flex-col items-center justify-center py-3 text-sm font-medium transition cursor-pointer ${
                ctx.mobileInputMode === "virtual_mouse"
                  ? "rounded-xl bg-[#3B82F6] text-white"
                  : "text-[#D1D5DB]"
              }`}
            >
              <span>鼠标指针</span>
              {ctx.mobileInputMode === "virtual_mouse" && (
                <span className="mt-1 h-0.5 w-3 rounded-full bg-white/90" />
              )}
            </button>
          </div>

          {/* Direct Touch Toggle */}
          <div className="flex items-center justify-between gap-3 px-4 py-3.5">
            <div className="min-w-0">
              <div className="text-[14px] font-medium text-white">直点触控</div>
              <div className="mt-0.5 text-[11px] leading-snug text-[#9CA3AF]">
                轻点左键、长按右键、双指上下滚屏与捏合缩放
              </div>
            </div>
            <UuSwitch
              checked={ctx.mobileInputMode === "touch"}
              onChange={(enabled) =>
                ctx.setMobileInputMode(enabled ? "touch" : "virtual_mouse")
              }
              ariaLabel="切换直点触控"
            />
          </div>

          <div className="mx-4 border-t border-white/8" />

          {/* Virtual Mouse Toggle */}
          <div className="flex items-center justify-between gap-3 px-4 py-3.5">
            <div className="min-w-0">
              <div className="text-[14px] font-medium text-white">虚拟鼠标</div>
              <div className="mt-0.5 text-[11px] leading-snug text-[#9CA3AF]">
                光标旁悬浮抽象鼠标体，支持左右中键、下侧拖移与双键滚动
              </div>
            </div>
            <UuSwitch
              checked={ctx.mobileInputMode === "virtual_mouse"}
              onChange={(enabled) =>
                ctx.setMobileInputMode(enabled ? "virtual_mouse" : "touch")
              }
              ariaLabel="切换虚拟鼠标"
            />
          </div>
        </div>
      </div>

      {/* 4 Grouped Menu Entries: 显示 / 安全 / 外设 / 更多 (Ref 159) */}
      <div className="mt-3.5 overflow-hidden rounded-2xl bg-[#32353B]">
        {groupedMenuEntries.map((entry, idx) => {
          const Icon = entry.icon;
          return (
            <React.Fragment key={entry.page}>
              {idx > 0 && <div className="mx-4 border-t border-white/8" />}
              <button
                type="button"
                onClick={() => onNavigate(entry.page)}
                className="flex w-full items-center justify-between px-4 py-3.5 text-left transition active:bg-white/5 cursor-pointer"
              >
                <span className="flex items-center gap-3">
                  <Icon className="h-[18px] w-[18px] text-white/90" />
                  <span className="text-[14px] font-medium text-white">
                    {entry.label}
                  </span>
                </span>
                <ChevronRight className="h-4 w-4 text-[#9CA3AF]" />
              </button>
            </React.Fragment>
          );
        })}
      </div>

      {/* Separate Bottom Card: 系统快捷操作 (Ref 159) */}
      <button
        type="button"
        onClick={() => onNavigate("system_actions")}
        className="mt-3 flex w-full items-center justify-between rounded-2xl bg-[#32353B] px-4 py-3.5 text-left transition active:bg-white/5 cursor-pointer"
      >
        <span className="flex items-center gap-3">
          <Grid2x2 className="h-[18px] w-[18px] text-white/90" />
          <span className="text-[14px] font-medium text-white">
            系统快捷操作
          </span>
        </span>
        <ChevronRight className="h-4 w-4 text-[#9CA3AF]" />
      </button>
    </div>
  );
};
