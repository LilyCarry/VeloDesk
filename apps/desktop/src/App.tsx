import { useCallback, useEffect, useState } from "react";
import { Command, Laptop, MonitorSmartphone, ShieldCheck } from "lucide-react";
import {
  DeviceHub,
  HostPanel,
  HostStatusSnapshot,
  MobileHubShell,
  RemoteSession,
  SavedDevice,
  SessionConnectionTarget,
  ShortcutEditorModal,
  ShortcutItem,
  StreamProfilePreset,
  detectPlatform,
  getHostStatus,
  loadDevices,
  loadShortcuts,
  registerBuiltinFeatures,
  saveDevices,
  saveShortcuts,
} from "@velodesk/client-core";

registerBuiltinFeatures();

type NavTab = "control" | "host";

export function App() {
  const params = new URLSearchParams(window.location.search);
  const isPopout = params.get("mode") === "popout";
  const platform = detectPlatform(isPopout);
  const isAndroid = platform === "android";

  const [navTab, setNavTab] = useState<NavTab>("control");
  const [hostStatus, setHostStatus] = useState<HostStatusSnapshot | null>(null);
  const [devices, setDevices] = useState<SavedDevice[]>([]);
  const [shortcuts, setShortcuts] = useState<ShortcutItem[]>([]);
  const [showShortcutLibrary, setShowShortcutLibrary] = useState(false);

  const [activeSession, setActiveSession] = useState<SessionConnectionTarget | null>(() => {
    if (isPopout) {
      return {
        title: params.get("title") || "独立显示器窗口",
        wsUrl: params.get("wsUrl") || "ws://127.0.0.1:19770/ws",
        accessCode: params.get("code") || "",
        preset: (params.get("preset") as StreamProfilePreset) || "dorm_lan",
      };
    }
    return null;
  });

  const refreshAll = useCallback(async () => {
    const [st, devs, scs] = await Promise.all([
      isAndroid ? Promise.resolve(null) : getHostStatus(),
      loadDevices(),
      loadShortcuts(),
    ]);
    if (st) setHostStatus(st);
    setDevices(devs);
    setShortcuts(scs);
  }, [isAndroid]);

  useEffect(() => {
    void refreshAll();
    if (!isPopout && !isAndroid) {
      const timer = window.setInterval(() => {
        void getHostStatus().then((st) => {
          if (st) setHostStatus(st);
        });
      }, 4000);
      return () => clearInterval(timer);
    }
  }, [isPopout, isAndroid, refreshAll]);

  const handleSaveDevices = async (next: SavedDevice[]) => {
    setDevices(next);
    await saveDevices(next);
  };

  const handleSaveShortcuts = async (next: ShortcutItem[]) => {
    setShortcuts(next);
    await saveShortcuts(next);
  };

  // Dedicated detached monitor window mode
  if (isPopout && activeSession) {
    const monId = Number(params.get("monitorId") || "0");
    const label = params.get("label") || "popout";
    return (
      <RemoteSession
        target={activeSession}
        platform="popout"
        shortcuts={shortcuts}
        onSaveShortcuts={handleSaveShortcuts}
        popoutMonitorId={monId}
        windowLabel={label}
        onExit={() => window.close()}
      />
    );
  }

  // Active Remote Control Session (Desktop or Android)
  if (activeSession) {
    return (
      <RemoteSession
        target={activeSession}
        platform={platform}
        shortcuts={shortcuts}
        onSaveShortcuts={handleSaveShortcuts}
        onExit={() => setActiveSession(null)}
      />
    );
  }

  // Android Mobile Hub Shell (?platform=android or VeloAndroid WebView) — Clean Light Mode UU Remote UI
  if (isAndroid) {
    return (
      <MobileHubShell
        devices={devices}
        shortcuts={shortcuts}
        onSaveDevices={handleSaveDevices}
        onSaveShortcuts={handleSaveShortcuts}
        onConnect={(t) => setActiveSession(t)}
      />
    );
  }

  // Desktop UU-Remote-style Main Hub Shell (Left obsidian rail + main panel)
  return (
    <div className="flex h-full w-full bg-[#0B0E14] text-[#EDF2F7]">
      {/* Left Navigation Sidebar */}
      <aside className="flex w-56 shrink-0 flex-col justify-between border-r border-white/8 bg-[#0E131D] p-4 select-none">
        <div>
          {/* Brand */}
          <div className="mb-6 flex items-center gap-2.5 px-2">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-[#00D4B8] to-[#18B8FF] font-black text-[#06131A] shadow-lg shadow-[#00D4B8]/20">
              V
            </div>
            <div>
              <div className="text-sm font-bold tracking-wide text-white">VeloDesk</div>
              <div className="text-[10px] text-[#00D4B8]">开源高速远程控制</div>
            </div>
          </div>

          {/* Nav items */}
          <nav className="space-y-1.5 text-xs font-medium">
            <button
              type="button"
              onClick={() => setNavTab("control")}
              className={`flex w-full items-center gap-2.5 rounded-xl px-3 py-2.5 transition cursor-pointer ${
                navTab === "control"
                  ? "bg-[#00D4B8]/15 text-[#00D4B8]"
                  : "text-slate-400 hover:bg-white/5 hover:text-slate-200"
              }`}
            >
              <MonitorSmartphone className="h-4 w-4" />
              远程控制
            </button>

            <button
              type="button"
              onClick={() => setNavTab("host")}
              className={`flex w-full items-center gap-2.5 rounded-xl px-3 py-2.5 transition cursor-pointer ${
                navTab === "host"
                  ? "bg-[#00D4B8]/15 text-[#00D4B8]"
                  : "text-slate-400 hover:bg-white/5 hover:text-slate-200"
              }`}
            >
              <Laptop className="h-4 w-4" />
              本机被控与隐私
            </button>

            <button
              type="button"
              onClick={() => setShowShortcutLibrary(true)}
              className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2.5 text-slate-400 transition hover:bg-white/5 hover:text-slate-200 cursor-pointer"
            >
              <Command className="h-4 w-4" />
              自定义快捷键库
            </button>
          </nav>
        </div>

        {/* Bottom Host Quick Pill */}
        <div className="rounded-2xl border border-white/8 bg-[#0B0E14] p-3 text-[11px]">
          <div className="flex items-center justify-between text-slate-400">
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 rounded-full bg-emerald-400" />
              本机服务就绪
            </span>
            <ShieldCheck className="h-3.5 w-3.5 text-[#00D4B8]" />
          </div>
          <div className="mt-1.5 font-mono text-xs font-semibold text-white">
            {hostStatus ? hostStatus.device_id : "加载中..."}
          </div>
          <div className="mt-0.5 text-[10px] text-slate-500">
            {hostStatus
              ? `端口 ${hostStatus.listen_port} · ${hostStatus.monitors.length} 屏`
              : "等待本地守护线程"}
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <main className="min-w-0 flex-1 overflow-hidden">
        {navTab === "control" ? (
          <DeviceHub
            devices={devices}
            onSaveDevices={handleSaveDevices}
            onConnect={(t) => setActiveSession(t)}
          />
        ) : (
          <HostPanel status={hostStatus} onRefresh={() => void refreshAll()} />
        )}
      </main>

      {showShortcutLibrary && (
        <ShortcutEditorModal
          shortcuts={shortcuts}
          onSave={handleSaveShortcuts}
          onClose={() => setShowShortcutLibrary(false)}
        />
      )}
    </div>
  );
}

export default App;
