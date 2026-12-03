import React, { useRef, useState } from "react";
import {
  ArrowLeft,
  Columns2,
  ExternalLink,
  Monitor,
  Plus,
  X,
} from "lucide-react";
import { MonitorInfo, MonitorTabState } from "../lib/types";

export interface MonitorTabBarProps {
  title: string;
  allMonitors: MonitorInfo[];
  tabs: MonitorTabState[];
  activeMonitorId: number;
  detachedMonitorIds: number[];
  splitView: boolean;
  onSelectTab: (monitorId: number) => void;
  onAddMonitorTab: (monitorId: number) => void;
  onCloseTab: (monitorId: number) => void;
  onReorderTabs: (fromIdx: number, toIdx: number) => void;
  onPopOutTab: (monitorId: number, screenX?: number, screenY?: number) => void;
  onToggleSplitView: () => void;
  onBackHome: () => void;
}

export const MonitorTabBar: React.FC<MonitorTabBarProps> = ({
  title,
  allMonitors,
  tabs,
  activeMonitorId,
  detachedMonitorIds,
  splitView,
  onSelectTab,
  onAddMonitorTab,
  onCloseTab,
  onReorderTabs,
  onPopOutTab,
  onToggleSplitView,
  onBackHome,
}) => {
  const [showPicker, setShowPicker] = useState(false);
  const [dragState, setDragState] = useState<{
    monitorId: number;
    startX: number;
    startY: number;
    curX: number;
    curY: number;
    willDetach: boolean;
  } | null>(null);
  const barRef = useRef<HTMLDivElement | null>(null);

  const handleTabPointerDown = (e: React.PointerEvent, monitorId: number) => {
    if (e.button !== 0) return;
    if ((e.target as HTMLElement).closest("button[data-tab-action]")) {
      return;
    }
    const startX = e.clientX;
    const startY = e.clientY;
    const onMove = (mv: PointerEvent) => {
      const dy = Math.abs(mv.clientY - startY);
      const dx = Math.abs(mv.clientX - startX);
      if (dx > 6 || dy > 6) {
        setDragState({
          monitorId,
          startX,
          startY,
          curX: mv.clientX,
          curY: mv.clientY,
          willDetach: dy > 44,
        });
      }
    };
    const onUp = (up: PointerEvent) => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      const dy = Math.abs(up.clientY - startY);
      if (dy > 44) {
        onPopOutTab(monitorId, up.screenX - 480, up.screenY - 40);
      } else if (Math.abs(up.clientX - startX) > 36 && barRef.current) {
        const fromIdx = tabs.findIndex((t) => t.monitorId === monitorId);
        const shift = up.clientX > startX ? 1 : -1;
        const toIdx = Math.max(0, Math.min(tabs.length - 1, fromIdx + shift));
        if (fromIdx !== -1 && fromIdx !== toIdx) {
          onReorderTabs(fromIdx, toIdx);
        }
      }
      setDragState(null);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  const minX = Math.min(...allMonitors.map((m) => m.x), 0);
  const minY = Math.min(...allMonitors.map((m) => m.y), 0);
  const maxX = Math.max(...allMonitors.map((m) => m.x + m.width), 1920);
  const maxY = Math.max(...allMonitors.map((m) => m.y + m.height), 1080);
  const spanW = Math.max(1, maxX - minX);
  const spanH = Math.max(1, maxY - minY);

  return (
    <div
      ref={barRef}
      className="relative z-40 flex h-10 shrink-0 items-center justify-between border-b border-white/10 bg-[#0D1119] px-2 select-none"
    >
      <div className="flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto">
        <button
          type="button"
          onClick={onBackHome}
          title="返回设备中心"
          className="flex items-center gap-1 rounded-lg px-2 py-1 text-xs text-slate-400 hover:bg-white/10 hover:text-white cursor-pointer"
        >
          <ArrowLeft className="h-3.5 w-3.5" />
          <span className="max-w-[110px] truncate font-medium text-slate-200">
            {title}
          </span>
        </button>

        <div className="h-4 w-px bg-white/10" />

        {/* Browser-style monitor tabs */}
        <div className="flex items-center gap-1">
          {tabs.map((tab) => {
            const mon = allMonitors.find((m) => m.id === tab.monitorId);
            const active = tab.monitorId === activeMonitorId;
            return (
              <div
                key={tab.monitorId}
                onPointerDown={(e) => handleTabPointerDown(e, tab.monitorId)}
                onClick={() => onSelectTab(tab.monitorId)}
                title="点击切换；拖出标签栏可拆分为独立窗口"
                className={`group flex h-8 cursor-pointer items-center gap-2 rounded-t-xl border-x border-t px-3 text-xs transition ${
                  active
                    ? "border-white/15 bg-[#161D2B] text-white"
                    : "border-transparent bg-transparent text-slate-400 hover:bg-white/5 hover:text-slate-200"
                }`}
              >
                <Monitor
                  className={`h-3.5 w-3.5 ${
                    active ? "text-[#00D4B8]" : "text-slate-500"
                  }`}
                />
                <span className="whitespace-nowrap font-medium">
                  显示器 {tab.monitorId + 1}
                  {mon?.is_primary ? " (主)" : ""}
                </span>
                <span className="hidden font-mono text-[10px] text-slate-500 sm:inline">
                  {mon ? `${mon.width}x${mon.height}` : ""}
                </span>

                <button
                  type="button"
                  data-tab-action="popout"
                  onClick={(e) => {
                    e.stopPropagation();
                    onPopOutTab(tab.monitorId);
                  }}
                  title="拆分为独立窗口"
                  className="rounded p-0.5 text-slate-500 opacity-60 hover:bg-white/10 hover:text-[#00D4B8] group-hover:opacity-100 cursor-pointer"
                >
                  <ExternalLink className="h-3 w-3" />
                </button>

                {tabs.length > 1 && (
                  <button
                    type="button"
                    data-tab-action="close"
                    onClick={(e) => {
                      e.stopPropagation();
                      onCloseTab(tab.monitorId);
                    }}
                    title="关闭标签页"
                    className="rounded p-0.5 text-slate-500 opacity-60 hover:bg-rose-500/20 hover:text-rose-300 group-hover:opacity-100 cursor-pointer"
                  >
                    <X className="h-3 w-3" />
                  </button>
                )}
              </div>
            );
          })}
        </div>

        {/* "+" Add Monitor Topology Picker button */}
        <div className="relative">
          <button
            type="button"
            onClick={() => setShowPicker(!showPicker)}
            title="按需添加或查看多显示器拓扑"
            className="flex h-7 w-7 items-center justify-center rounded-lg border border-white/10 bg-white/5 text-slate-300 hover:border-[#00D4B8]/60 hover:text-[#00D4B8] cursor-pointer"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>

          {showPicker && (
            <div className="uu-glass fixed top-11 left-20 z-50 w-[400px] max-w-[92vw] rounded-2xl p-4 shadow-2xl">
              <div className="mb-2 flex items-center justify-between text-xs">
                <span className="font-semibold text-white">
                  多显示器拓扑选择器 ({allMonitors.length} 块屏幕)
                </span>
                <button
                  type="button"
                  onClick={() => setShowPicker(false)}
                  className="text-slate-400 hover:text-white cursor-pointer"
                >
                  关闭
                </button>
              </div>
              <p className="mb-3 text-[11px] text-slate-400">
                点击任意屏幕加入标签页，或点击右上角图标直接作为独立窗口打开
              </p>

              <div className="relative h-40 w-full rounded-xl border border-white/10 bg-[#0B0E14] p-3">
                <div className="relative h-full w-full">
                  {allMonitors.map((m) => {
                    const left = ((m.x - minX) / spanW) * 100;
                    const top = ((m.y - minY) / spanH) * 100;
                    const width = (m.width / spanW) * 100;
                    const height = (m.height / spanH) * 100;
                    const inTab = tabs.some((t) => t.monitorId === m.id);
                    const isDetached = detachedMonitorIds.includes(m.id);

                    return (
                      <div
                        key={m.id}
                        style={{
                          left: `${left}%`,
                          top: `${top}%`,
                          width: `${width}%`,
                          height: `${height}%`,
                        }}
                        className="absolute p-1"
                      >
                        <div
                          onClick={() => {
                            onAddMonitorTab(m.id);
                            setShowPicker(false);
                          }}
                          className={`relative flex h-full w-full cursor-pointer flex-col items-center justify-center rounded-lg border text-center transition ${
                            inTab
                              ? "border-[#00D4B8] bg-[#00D4B8]/15 text-[#00D4B8]"
                              : isDetached
                                ? "border-sky-400 bg-sky-400/15 text-sky-300"
                                : "border-white/20 bg-white/5 text-slate-300 hover:border-[#00D4B8]/60"
                          }`}
                        >
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              onPopOutTab(m.id);
                              setShowPicker(false);
                            }}
                            title="直接以独立窗口打开"
                            className="absolute top-1 right-1 rounded p-0.5 hover:bg-white/15 cursor-pointer"
                          >
                            <ExternalLink className="h-3 w-3" />
                          </button>
                          <span className="text-xs font-semibold">
                            显示器 {m.id + 1}
                            {m.is_primary ? " (主)" : ""}
                          </span>
                          <span className="font-mono text-[10px] opacity-80">
                            {m.width}x{m.height}@{m.refresh_hz}
                          </span>
                          <span className="mt-0.5 rounded bg-black/40 px-1.5 py-0.5 text-[9px]">
                            {inTab ? "标签页中" : isDetached ? "独立窗口" : "点击添加"}
                          </span>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Right side: Split-View toggle */}
      <div className="flex items-center gap-1.5 pl-2">
        {tabs.length > 1 && (
          <button
            type="button"
            onClick={onToggleSplitView}
            className={`flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] transition cursor-pointer ${
              splitView
                ? "border-[#00D4B8]/60 bg-[#00D4B8]/15 text-[#00D4B8]"
                : "border-white/10 bg-white/5 text-slate-300 hover:text-white"
            }`}
          >
            <Columns2 className="h-3.5 w-3.5" />
            {splitView ? "退出同屏并排" : `同屏并排 (${tabs.length})`}
          </button>
        )}
      </div>

      {/* Drag tear-off visual feedback */}
      {dragState && (
        <div
          style={{ left: dragState.curX + 14, top: dragState.curY + 14 }}
          className={`pointer-events-none fixed z-50 rounded-xl border px-3 py-1.5 text-xs shadow-2xl ${
            dragState.willDetach
              ? "border-[#00D4B8] bg-[#00D4B8]/25 text-[#00D4B8]"
              : "border-white/20 bg-[#141A26]/90 text-slate-200"
          }`}
        >
          {dragState.willDetach
            ? `松手将 显示器 ${dragState.monitorId + 1} 拆分为独立窗口`
            : `移动 显示器 ${dragState.monitorId + 1}`}
        </div>
      )}
    </div>
  );
};
