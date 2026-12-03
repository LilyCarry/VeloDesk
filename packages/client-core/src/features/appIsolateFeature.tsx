import React, { useEffect, useState } from "react";
import {
  AppWindow,
  Layers,
  Monitor,
  RefreshCw,
  RotateCcw,
  Search,
} from "lucide-react";
import {
  FeaturePopoverProps,
  registerFeature,
} from "../registry/featureRegistry";
import { GlassPopover, SegmentTabs } from "../ui";

const AppIsolatePopover: React.FC<FeaturePopoverProps> = ({ ctx, onClose }) => {
  const { monitors, windows, windowsLoading, isolationStatus } = ctx;
  const [query, setQuery] = useState("");
  const [selectedWinId, setSelectedWinId] = useState<number | null>(
    isolationStatus?.active_window_id ?? null,
  );
  const [modeKind, setModeKind] = useState<"move_to_monitor" | "direct_window_capture">(
    "move_to_monitor",
  );

  // Prefer secondary / virtual monitor by default if available
  const secondaryMonitor = monitors.find((m) => !m.is_primary) || monitors[0];
  const [targetMonitorId, setTargetMonitorId] = useState<number>(
    secondaryMonitor?.id ?? 0,
  );
  const [fullscreen, setFullscreen] = useState(true);

  useEffect(() => {
    ctx.refreshWindows();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const filtered = windows.filter((w) => {
    if (!query.trim()) return true;
    const q = query.trim().toLowerCase();
    return (
      w.title.toLowerCase().includes(q) ||
      w.process_name.toLowerCase().includes(q)
    );
  });

  const handleApply = () => {
    if (selectedWinId === null) return;
    if (modeKind === "move_to_monitor") {
      ctx.isolateApp(selectedWinId, {
        kind: "move_to_monitor",
        monitor_id: targetMonitorId,
        fullscreen,
      });
    } else {
      ctx.isolateApp(selectedWinId, { kind: "direct_window_capture" });
    }
  };

  return (
    <GlassPopover
      title="单应用隔离投屏"
      subtitle="将指定窗口迁至副屏/虚拟屏全屏，或直接单窗口采集"
      onClose={onClose}
      widthClass="w-[410px] max-w-[94vw]"
      headerRight={
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => {
              if (ctx.viewOnly) {
                ctx.showToast("当前为仅观看模式，已禁止键鼠发送");
                return;
              }
              ctx.client?.sendShortcutCombo(["MetaLeft", "Tab"], 50);
              ctx.showToast("已发送任务视图 (Win+Tab)");
              onClose();
            }}
            title="发送 Win+Tab 查看所有远程窗口"
            className="rounded-lg border border-white/10 bg-white/5 px-2 py-1 text-[10px] font-medium text-slate-200 hover:border-[#00D4B8]/50 hover:text-[#00D4B8] cursor-pointer"
          >
            Win+Tab
          </button>
          <button
            type="button"
            onClick={() => ctx.refreshWindows()}
            title="刷新窗口列表"
            className="rounded-lg border border-white/10 bg-white/5 p-1 text-slate-300 hover:border-[#00D4B8]/50 hover:text-[#00D4B8] cursor-pointer"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${windowsLoading ? "animate-spin" : ""}`} />
          </button>
        </div>
      }
    >
      <div className="space-y-3">
        {/* Active Isolation Banner + 1-click Restore */}
        {isolationStatus?.active_window_id !== null &&
          isolationStatus?.active_window_id !== undefined && (
            <div className="flex items-center justify-between gap-2 rounded-xl border border-[#00D4B8]/45 bg-[#00D4B8]/12 px-3 py-2">
              <div className="min-w-0">
                <div className="truncate font-medium text-[#00D4B8]">
                  已隔离：{isolationStatus.window_title || `窗口 #${isolationStatus.active_window_id}`}
                </div>
                {isolationStatus.note && (
                  <div className="truncate text-[10px] text-slate-300">
                    {isolationStatus.note}
                  </div>
                )}
              </div>
              <button
                type="button"
                onClick={() => ctx.restoreApp(isolationStatus.active_window_id)}
                className="flex shrink-0 items-center gap-1 rounded-lg bg-rose-500/20 px-2.5 py-1 text-[11px] font-medium text-rose-200 hover:bg-rose-500/35 cursor-pointer"
              >
                <RotateCcw className="h-3 w-3" />
                还原窗口
              </button>
            </div>
          )}

        {/* Mode Selector */}
        <SegmentTabs
          value={modeKind}
          onChange={setModeKind}
          className="w-full justify-between"
          options={[
            { value: "move_to_monitor", label: "迁移至副屏/虚拟屏" },
            { value: "direct_window_capture", label: "单窗口直接采集" },
          ]}
        />

        {/* Monitor Target Picker (when MoveToMonitor) */}
        {modeKind === "move_to_monitor" && (
          <div className="space-y-2 rounded-xl border border-white/8 bg-[#0B0E14] p-2.5">
            <div className="flex items-center justify-between text-[11px] text-slate-400">
              <span>目标显示器</span>
              <label className="flex items-center gap-1.5 text-slate-300 cursor-pointer">
                <input
                  type="checkbox"
                  checked={fullscreen}
                  onChange={(e) => setFullscreen(e.target.checked)}
                />
                最大化全屏显示
              </label>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {monitors.map((m) => (
                <button
                  key={m.id}
                  type="button"
                  onClick={() => setTargetMonitorId(m.id)}
                  className={`flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] cursor-pointer ${
                    targetMonitorId === m.id
                      ? "border-[#00D4B8] bg-[#00D4B8]/15 text-[#00D4B8]"
                      : "border-white/10 bg-white/5 text-slate-300 hover:border-white/25"
                  }`}
                >
                  <Monitor className="h-3 w-3" />
                  <span>
                    屏 #{m.id + 1} {m.is_primary ? "(主)" : "(副/虚拟)"}
                  </span>
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Window Search */}
        <div className="relative">
          <Search className="pointer-events-none absolute top-2 left-2.5 h-3.5 w-3.5 text-slate-500" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜索远程窗口标题或进程名..."
            className="w-full rounded-xl border border-white/10 bg-[#0B0E14] py-1.5 pr-3 pl-8 text-xs text-white placeholder-slate-500 outline-none focus:border-[#00D4B8]"
          />
        </div>

        {/* Host Window List */}
        <div className="max-h-52 space-y-1.5 overflow-y-auto pr-0.5">
          {filtered.length === 0 ? (
            <div className="rounded-xl border border-dashed border-white/10 py-6 text-center text-[11px] text-slate-500">
              {windowsLoading ? "正在枚举远程窗口..." : "未找到匹配的远程窗口"}
            </div>
          ) : (
            filtered.map((w) => {
              const selected = selectedWinId === w.id;
              return (
                <button
                  key={w.id}
                  type="button"
                  onClick={() => setSelectedWinId(w.id)}
                  className={`flex w-full items-center justify-between gap-2 rounded-xl border px-3 py-2 text-left transition cursor-pointer ${
                    selected
                      ? "border-[#00D4B8]/70 bg-[#00D4B8]/15"
                      : "border-white/8 bg-[#0B0E14] hover:border-white/20"
                  }`}
                >
                  <div className="min-w-0 flex-1">
                    <div className="truncate font-medium text-white">
                      {w.title || "(无标题窗口)"}
                    </div>
                    <div className="mt-0.5 flex items-center gap-2 font-mono text-[10px] text-slate-400">
                      <span className="truncate">{w.process_name}</span>
                      <span>·</span>
                      <span>
                        {w.width}x{w.height}
                      </span>
                      {w.is_minimized && (
                        <span className="rounded bg-white/10 px-1 text-[9px]">
                          最小化
                        </span>
                      )}
                    </div>
                  </div>
                  <span className="shrink-0 rounded-md bg-white/5 px-1.5 py-0.5 font-mono text-[10px] text-slate-300">
                    屏#{w.monitor_id + 1}
                  </span>
                </button>
              );
            })
          )}
        </div>

        {/* Action Row */}
        <div className="flex items-center justify-between gap-2 pt-1">
          <button
            type="button"
            onClick={() => ctx.restoreApp(null)}
            className="flex items-center gap-1 rounded-lg border border-white/10 px-3 py-1.5 text-slate-300 hover:bg-white/5 cursor-pointer"
          >
            <RotateCcw className="h-3 w-3" />
            还原窗口
          </button>
          <button
            type="button"
            disabled={selectedWinId === null}
            onClick={handleApply}
            className="uu-btn-primary flex items-center gap-1.5 rounded-lg px-4 py-1.5 cursor-pointer disabled:opacity-40"
          >
            <Layers className="h-3.5 w-3.5" />
            开始隔离
          </button>
        </div>
      </div>
    </GlassPopover>
  );
};

export function registerAppIsolateFeature(): void {
  registerFeature({
    id: "app_isolate",
    label: "应用隔离",
    shortLabel: "单应用",
    description: "将单个应用窗口迁移到副屏或直接单窗口采集",
    icon: AppWindow,
    group: "display",
    platforms: ["desktop", "android", "popout"],
    order: 40,
    isActive: (ctx) =>
      ctx.openPopoverId === "app_isolate" ||
      Boolean(ctx.isolationStatus?.active_window_id),
    badge: (ctx) => (ctx.isolationStatus?.active_window_id ? "隔离" : null),
    onClick: (ctx) => ctx.togglePopover("app_isolate"),
    PopoverComponent: AppIsolatePopover,
  });
}
