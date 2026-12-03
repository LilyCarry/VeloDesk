import React, { useEffect, useRef, useState } from "react";
import {
  ChevronLeft,
  Keyboard,
  LayoutGrid,
  Monitor,
  SlidersHorizontal,
  X,
} from "lucide-react";
import {
  getFeatureById,
  getFeaturesForPlatform,
  RemoteSessionContext,
} from "../registry/featureRegistry";
import {
  DisplayDrawerPage,
  DrawerPage,
  MainDrawerPage,
  MoreDrawerPage,
  PeripheralsDrawerPage,
  SecurityDrawerPage,
  SystemActionsDrawerPage,
} from "./mobile-drawer";

export interface MobileControlRailProps {
  ctx: RemoteSessionContext;
  hostTitle: string;
  drawerOpen: boolean;
  setDrawerOpen: (open: boolean) => void;
  onSelectMonitor: (monitorId: number) => void;
  onDisconnect: () => void;
  hidden?: boolean;
}

export const MobileControlRail: React.FC<MobileControlRailProps> = ({
  ctx,
  hostTitle: _hostTitle,
  drawerOpen,
  setDrawerOpen,
  onSelectMonitor,
  onDisconnect,
  hidden = false,
}) => {
  const [drawerPage, setDrawerPage] = useState<DrawerPage>("main");
  const [privacyBannerDismissed, setPrivacyBannerDismissed] = useState(false);
  const [railPeeking, setRailPeeking] = useState(false);

  const railSwipeRef = useRef<{
    touchId: number | null;
    startX: number;
    startY: number;
    swiped: boolean;
  }>({ touchId: null, startX: 0, startY: 0, swiped: false });

  // Reset sub-page whenever drawer closes
  useEffect(() => {
    if (!drawerOpen) {
      setDrawerPage("main");
    }
  }, [drawerOpen]);

  // Auto-collapse peeked rail after inactivity when autoHideRail is enabled
  useEffect(() => {
    if (!ctx.autoHideRail || !railPeeking || drawerOpen || ctx.openPopoverId) {
      return;
    }
    const timer = window.setTimeout(() => setRailPeeking(false), 4500);
    return () => clearTimeout(timer);
  }, [ctx.autoHideRail, railPeeking, drawerOpen, ctx.openPopoverId]);

  useEffect(() => {
    if (!ctx.autoHideRail) {
      setRailPeeking(false);
    }
  }, [ctx.autoHideRail]);

  const features = getFeaturesForPlatform("android");
  const activePopoverPlugin = ctx.openPopoverId
    ? features.find((f) => f.id === ctx.openPopoverId && f.PopoverComponent)
    : undefined;
  const ActivePopover = activePopoverPlugin?.PopoverComponent;

  const invokeFeature = (id: string, closeDrawerAfter = true) => {
    const plugin = getFeatureById(id);
    if (!plugin) return;
    plugin.onClick?.(ctx);
    if (closeDrawerAfter) {
      setDrawerOpen(false);
    }
  };

  const handleShowDesktop = () => {
    if (ctx.viewOnly) {
      ctx.showToast("当前为仅观看模式，已禁止键鼠发送");
      return;
    }
    ctx.client?.sendShortcutCombo(["MetaLeft", "KeyD"], 50);
    ctx.showToast("已发送显示桌面 (Win+D)");
  };

  const handleShowAllWindows = () => {
    setDrawerOpen(false);
    const appIsolate = getFeatureById("app_isolate");
    if (appIsolate) {
      appIsolate.onClick?.(ctx);
    } else if (!ctx.viewOnly) {
      ctx.client?.sendShortcutCombo(["MetaLeft", "Tab"], 50);
    }
  };

  const handleToggleKeyboard = () => {
    setDrawerOpen(false);
    ctx.setOpenPopoverId(null);
    invokeFeature("keyboard", true);
  };

  const handleToggleVirtualMousePill = () => {
    const inputPlugin = getFeatureById("input_mode");
    if (inputPlugin) {
      inputPlugin.onClick?.(ctx);
    } else {
      ctx.setMobileInputMode(
        ctx.mobileInputMode === "virtual_mouse" ? "touch" : "virtual_mouse",
      );
    }
  };

  const cycleMonitorByStep = (step: 1 | -1) => {
    if (ctx.monitors.length <= 1) {
      ctx.showToast("当前被控端仅检测到 1 块显示器");
      return;
    }
    const idx = ctx.monitors.findIndex((m) => m.id === ctx.activeMonitor.id);
    const base = idx >= 0 ? idx : 0;
    const nextIdx = (base + step + ctx.monitors.length) % ctx.monitors.length;
    const nextMon = ctx.monitors[nextIdx];
    if (nextMon) {
      onSelectMonitor(nextMon.id);
      ctx.showToast(
        `已切换至 显示器 #${nextMon.id + 1} (${nextMon.width}x${nextMon.height})`,
      );
    }
  };

  const handleRailTouchStart = (e: React.TouchEvent) => {
    e.stopPropagation();
    const t = e.changedTouches[0];
    if (!t) return;
    railSwipeRef.current = {
      touchId: t.identifier,
      startX: t.clientX,
      startY: t.clientY,
      swiped: false,
    };
  };

  const handleRailTouchMove = (e: React.TouchEvent) => {
    e.stopPropagation();
    const st = railSwipeRef.current;
    if (st.touchId === null || st.swiped) return;
    const t = Array.from(e.changedTouches).find(
      (c) => c.identifier === st.touchId,
    );
    if (!t) return;
    const dx = t.clientX - st.startX;
    const dy = t.clientY - st.startY;
    if (Math.abs(dy) > 36 && Math.abs(dy) > Math.abs(dx)) {
      st.swiped = true;
      cycleMonitorByStep(dy < 0 ? 1 : -1);
    }
  };

  const handleRailTouchEnd = (e: React.TouchEvent) => {
    e.stopPropagation();
    if (railSwipeRef.current.swiped) {
      e.preventDefault();
    }
    railSwipeRef.current.touchId = null;
  };

  const railCollapsed =
    ctx.autoHideRail && !railPeeking && !drawerOpen && !ActivePopover;

  if (hidden) {
    return null;
  }

  return (
    <>
      {/* Optional Dismissible Top Privacy Hint Banner */}
      {!ctx.privacy.black_screen_block_input &&
        !privacyBannerDismissed &&
        !drawerOpen &&
        !ActivePopover && (
          <div
            onTouchStart={(e) => e.stopPropagation()}
            onMouseDown={(e) => e.stopPropagation()}
            className="fixed top-3 left-1/2 z-25 flex -translate-x-[calc(50%+28px)] items-center gap-2.5 rounded-xl bg-[#0D111A]/88 px-3.5 py-2 text-xs text-white shadow-xl backdrop-blur-md select-none"
          >
            <button
              type="button"
              onClick={() => {
                setDrawerPage("security");
                setDrawerOpen(true);
              }}
              className="whitespace-nowrap font-medium text-white cursor-pointer"
            >
              被控端防窥模式未设置
            </button>
            <button
              type="button"
              onClick={() => setPrivacyBannerDismissed(true)}
              className="whitespace-nowrap font-medium text-[#3B82F6] cursor-pointer"
            >
              不再提示
            </button>
            <button
              type="button"
              onClick={() => setPrivacyBannerDismissed(true)}
              aria-label="关闭提示"
              className="text-slate-400 hover:text-white cursor-pointer"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

      {/* Crisp White Floating Mouse Pill Button just left of Right Rail */}
      {!drawerOpen && !ActivePopover && !railCollapsed && (
        <button
          type="button"
          onTouchStart={(e) => e.stopPropagation()}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={handleToggleVirtualMousePill}
          aria-label={
            ctx.mobileInputMode === "virtual_mouse"
              ? "隐藏抽象虚拟鼠标"
              : "召唤抽象虚拟鼠标"
          }
          title={
            ctx.mobileInputMode === "virtual_mouse"
              ? "抽象虚拟鼠标（点击切回直点触控）"
              : "点击召唤抽象虚拟鼠标"
          }
          className={`fixed top-1/2 right-[66px] z-25 flex h-11 w-7 -translate-y-1/2 flex-col items-center justify-start rounded-full pt-2 shadow-[0_4px_16px_rgba(0,0,0,0.65)] transition active:scale-95 cursor-pointer ${
            ctx.mobileInputMode === "virtual_mouse"
              ? "bg-white text-[#14171D] ring-2 ring-[#3B82F6]/70"
              : "bg-white/78 text-[#14171D]"
          }`}
        >
          <span className="h-3 w-1 rounded-full bg-[#14171D]" />
        </button>
      )}

      {/* Right Slide-Over Dark Charcoal Drawer */}
      {drawerOpen && !ActivePopover && (
        <>
          <div
            onTouchStart={(e) => e.stopPropagation()}
            onMouseDown={(e) => e.stopPropagation()}
            onClick={() => setDrawerOpen(false)}
            className="fixed inset-0 right-14 z-35 bg-black/35"
          />

          <aside
            onTouchStart={(e) => e.stopPropagation()}
            onMouseDown={(e) => e.stopPropagation()}
            className="fixed top-0 right-14 bottom-0 z-40 flex w-[328px] max-w-[calc(100vw-56px)] flex-col overflow-hidden border-l border-white/10 bg-[#222428]/95 text-white shadow-2xl backdrop-blur-md select-none"
          >
            {drawerPage === "main" ? (
              <MainDrawerPage
                ctx={ctx}
                onNavigate={setDrawerPage}
                onCloseDrawer={() => setDrawerOpen(false)}
                onDisconnect={onDisconnect}
              />
            ) : drawerPage === "display" ? (
              <DisplayDrawerPage
                ctx={ctx}
                onBack={() => setDrawerPage("main")}
                onSelectMonitor={onSelectMonitor}
              />
            ) : drawerPage === "security" ? (
              <SecurityDrawerPage
                ctx={ctx}
                onBack={() => setDrawerPage("main")}
              />
            ) : drawerPage === "peripherals" ? (
              <PeripheralsDrawerPage
                ctx={ctx}
                onBack={() => setDrawerPage("main")}
              />
            ) : drawerPage === "more" ? (
              <MoreDrawerPage
                ctx={ctx}
                onBack={() => setDrawerPage("main")}
                onCloseDrawer={() => setDrawerOpen(false)}
              />
            ) : (
              <SystemActionsDrawerPage
                ctx={ctx}
                onBack={() => setDrawerPage("main")}
                onCloseDrawer={() => setDrawerOpen(false)}
              />
            )}
          </aside>
        </>
      )}

      {/* Active Feature Popover Sheet */}
      {ActivePopover && (
        <div
          className="fixed inset-0 right-14 z-45 flex items-center justify-center bg-black/60 p-3 backdrop-blur-xs"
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

      {/* Collapsed Right-Edge Handle when autoHideRail is enabled */}
      {railCollapsed ? (
        <button
          type="button"
          onTouchStart={(e) => e.stopPropagation()}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => setRailPeeking(true)}
          aria-label="展开右侧工具栏"
          className="fixed top-1/2 right-0 z-50 flex h-14 w-5 -translate-y-1/2 items-center justify-center rounded-l-xl border border-r-0 border-white/15 bg-black/75 text-white/80 shadow-lg backdrop-blur-sm active:scale-95 cursor-pointer"
        >
          <ChevronLeft className="h-3.5 w-3.5" />
        </button>
      ) : (
        /* Far-Right Docked Black Vertical Rail (w-14 bg-black/95) */
        <nav
          aria-label="远控快捷操作栏"
          onTouchStart={handleRailTouchStart}
          onTouchMove={handleRailTouchMove}
          onTouchEnd={handleRailTouchEnd}
          onTouchCancel={() => {
            railSwipeRef.current.touchId = null;
          }}
          onMouseDown={(e) => e.stopPropagation()}
          className="z-50 flex h-full w-14 shrink-0 flex-col items-center justify-around border-l border-white/10 bg-black/95 py-3 text-[#D1D5DB] select-none"
        >
          {ctx.monitors.length > 1 && (
            <button
              type="button"
              onClick={() => cycleMonitorByStep(1)}
              title="上下滑动工具栏或点击切换屏幕"
              className="rounded-full bg-white/10 px-2 py-0.5 font-mono text-[9px] text-[#3B82F6] active:scale-95 cursor-pointer"
            >
              {ctx.monitors.findIndex((m) => m.id === ctx.activeMonitor.id) + 1}/
              {ctx.monitors.length}
            </button>
          )}
          {/* 1. 操作 -> Right Slide-Over Drawer */}
          <button
            type="button"
            onClick={() => {
              ctx.setOpenPopoverId(null);
              setDrawerOpen(!drawerOpen);
            }}
            className={`flex w-full flex-col items-center justify-center gap-1 py-2 transition active:scale-95 cursor-pointer ${
              drawerOpen ? "text-[#3B82F6]" : "text-[#E5E7EB]"
            }`}
          >
            <SlidersHorizontal className="h-5 w-5 stroke-[1.8]" />
            <span className="text-[10px] font-medium leading-tight">操作</span>
          </button>

          {/* 2. 键盘 -> Bottom 3-Tab Keyboard Panel via featureRegistry */}
          <button
            type="button"
            onClick={handleToggleKeyboard}
            className={`flex w-full flex-col items-center justify-center gap-1 py-2 transition active:scale-95 cursor-pointer ${
              ctx.openOverlays.keyboard ? "text-[#3B82F6]" : "text-[#E5E7EB]"
            }`}
          >
            <Keyboard className="h-5 w-5 stroke-[1.8]" />
            <span className="text-[10px] font-medium leading-tight">键盘</span>
          </button>

          {/* 3. 显示桌面 -> MetaLeft + KeyD */}
          <button
            type="button"
            onClick={handleShowDesktop}
            className="flex w-full flex-col items-center justify-center gap-1 py-2 text-[#E5E7EB] transition active:scale-95 cursor-pointer"
          >
            <Monitor className="h-5 w-5 stroke-[1.8]" />
            <span className="text-[10px] font-medium leading-tight">
              显示桌面
            </span>
          </button>

          {/* 4. 展示所有窗口 -> App Isolation Picker via featureRegistry */}
          <button
            type="button"
            onClick={handleShowAllWindows}
            className={`flex w-full flex-col items-center justify-center gap-1 py-2 transition active:scale-95 cursor-pointer ${
              ctx.openPopoverId === "app_isolate" ||
              Boolean(ctx.isolationStatus?.active_window_id)
                ? "text-[#3B82F6]"
                : "text-[#E5E7EB]"
            }`}
          >
            <LayoutGrid className="h-5 w-5 stroke-[1.8]" />
            <span className="px-1 text-center text-[10px] font-medium leading-tight">
              展示所有窗口
            </span>
          </button>
        </nav>
      )}
    </>
  );
};
