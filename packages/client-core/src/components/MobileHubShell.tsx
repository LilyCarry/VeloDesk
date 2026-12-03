import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  Command,
  Copy,
  Eye,
  Monitor,
  MonitorSmartphone,
  MoreVertical,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  Settings,
  ShieldCheck,
  SlidersHorizontal,
  SquareTerminal,
  Trash2,
  Wifi,
  X,
  Zap,
} from "lucide-react";
import {
  DeviceProbeState,
  probeAllDevices,
  probeDevice,
} from "../lib/deviceProbe";
import {
  onAndroidBackPressed,
  writeClipboardText,
} from "../lib/platformBridge";
import {
  buildWsUrl,
  formatDeviceId,
  MobileInputMode,
  OrientationMode,
  SavedDevice,
  SessionConnectionTarget,
  ShortcutItem,
  StreamProfilePreset,
} from "../lib/types";
import { MobileWallpaper, OsBadgeIcon } from "./MobileWallpaper";
import { ShortcutEditorModal } from "./ShortcutEditorModal";
import { UpdateCheckCard } from "./UpdateCheckCard";

export interface MobileHubShellProps {
  devices: SavedDevice[];
  shortcuts: ShortcutItem[];
  onSaveDevices: (next: SavedDevice[]) => void;
  onSaveShortcuts: (next: ShortcutItem[]) => void;
  onConnect: (target: SessionConnectionTarget) => void;
}

type BottomTab = "devices" | "quick" | "shortcuts" | "settings";

const PRESET_META: Record<
  StreamProfilePreset,
  { label: string; desc: string }
> = {
  weak_net: { label: "弱网省流", desc: "720P · 30fps · 1.5Mbps" },
  balanced: { label: "均衡 1080P", desc: "1080P · 60fps · 6Mbps" },
  dorm_lan: { label: "原生高帧", desc: "原生分辨率 · 高帧 · 30Mbps" },
  custom: { label: "自定义", desc: "会话中自定义参数" },
};

export const MobileHubShell: React.FC<MobileHubShellProps> = ({
  devices,
  shortcuts,
  onSaveDevices,
  onSaveShortcuts,
  onConnect,
}) => {
  const [activeTab, setActiveTab] = useState<BottomTab>("devices");
  const [onlineExpanded, setOnlineExpanded] = useState(true);
  const [offlineExpanded, setOfflineExpanded] = useState(true);
  const [probeMap, setProbeMap] = useState<Record<string, DeviceProbeState>>({});
  const [isProbing, setIsProbing] = useState(false);
  const probeGenRef = useRef(0);
  const targetSigRef = useRef<Record<string, string>>({});
  const [selectedDeviceId, setSelectedDeviceId] = useState<string | null>(null);
  const [detailMenuOpen, setDetailMenuOpen] = useState(false);
  const [showPresetSheet, setShowPresetSheet] = useState(false);

  // Add / Edit Device modal
  const [deviceModalMode, setDeviceModalMode] = useState<"add" | "edit" | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [formName, setFormName] = useState("CARRY");
  const [formAddr, setFormAddr] = useState("100.64.0.1:19770");
  const [formCode, setFormCode] = useState("");
  const [formDeviceId, setFormDeviceId] = useState("");
  const [formRelay, setFormRelay] = useState("");
  const [formOs, setFormOs] = useState("windows");
  const [formPreset, setFormPreset] = useState<StreamProfilePreset>("balanced");

  // Quick connect form
  const [quickAddr, setQuickAddr] = useState("100.64.0.1:19770");
  const [quickCode, setQuickCode] = useState("");
  const [quickRelay, setQuickRelay] = useState("");
  const [quickPreset, setQuickPreset] = useState<StreamProfilePreset>("balanced");
  const [quickSaveDevice, setQuickSaveDevice] = useState(true);
  const [quickDeviceName, setQuickDeviceName] = useState("");

  // Mobile default preferences (persisted in localStorage)
  const [defaultInputMode, setDefaultInputMode] = useState<MobileInputMode>(() => {
    try {
      return (localStorage.getItem("velodesk_mobile_input") as MobileInputMode) || "virtual_mouse";
    } catch {
      return "virtual_mouse";
    }
  });
  const [defaultOrientation, setDefaultOrientation] = useState<OrientationMode>(() => {
    try {
      return (localStorage.getItem("velodesk_mobile_orient") as OrientationMode) || "landscape";
    } catch {
      return "landscape";
    }
  });

  const [showShortcutModal, setShowShortcutModal] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (toastTimerRef.current !== null) {
        window.clearTimeout(toastTimerRef.current);
      }
    };
  }, []);

  const selectedDevice = devices.find((d) => d.id === selectedDeviceId) || null;

  const devicesTargetKey = useMemo(
    () =>
      devices
        .map((d) => `${d.id}:${d.direct_addr}:${d.relay_url ?? ""}:${d.device_id}`)
        .join("|"),
    [devices],
  );

  const runProbeAll = useCallback(async (targetDevices: SavedDevice[]) => {
    const gen = ++probeGenRef.current;
    if (targetDevices.length === 0) {
      setProbeMap({});
      setIsProbing(false);
      return;
    }
    setIsProbing(true);
    try {
      const results = await probeAllDevices(targetDevices);
      if (probeGenRef.current !== gen) return;
      setProbeMap(results);
    } finally {
      if (probeGenRef.current === gen) {
        setIsProbing(false);
      }
    }
  }, []);

  const refreshSingleDevice = useCallback(async (dev: SavedDevice) => {
    const gen = ++probeGenRef.current;
    setProbeMap((prev) => ({
      ...prev,
      [dev.id]: {
        ...(prev[dev.id] || {}),
        status: "checking",
        checkedAt: prev[dev.id]?.checkedAt ?? 0,
      },
    }));
    const result = await probeDevice(dev);
    if (probeGenRef.current !== gen) return;
    setProbeMap((prev) => ({
      ...prev,
      [dev.id]: result,
    }));
  }, []);

  useEffect(() => {
    const nextSigs: Record<string, string> = {};
    for (const dev of devices) {
      nextSigs[dev.id] = `${dev.direct_addr}|${dev.relay_url ?? ""}|${dev.device_id}`;
    }
    const prevSigs = targetSigRef.current;
    targetSigRef.current = nextSigs;

    setProbeMap((prev) => {
      const next: Record<string, DeviceProbeState> = {};
      for (const dev of devices) {
        const existing = prev[dev.id];
        if (existing && prevSigs[dev.id] === nextSigs[dev.id]) {
          next[dev.id] = existing;
        } else {
          next[dev.id] = { status: "checking", checkedAt: 0 };
        }
      }
      return next;
    });
  }, [devicesTargetKey, devices]);

  useEffect(() => {
    if (activeTab !== "devices") return;
    void runProbeAll(devices);
    const timer = window.setInterval(() => {
      void runProbeAll(devices);
    }, 10000);
    return () => window.clearInterval(timer);
  }, [activeTab, devicesTargetKey, devices, runProbeAll]);

  const pushToast = (msg: string) => {
    setToast(msg);
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      toastTimerRef.current = null;
      setToast(null);
    }, 2200);
  };

  // Android hardware back handling inside Mobile Hub
  useEffect(() => {
    return onAndroidBackPressed(() => {
      if (deviceModalMode) {
        setDeviceModalMode(null);
        return;
      }
      if (showPresetSheet) {
        setShowPresetSheet(false);
        return;
      }
      if (detailMenuOpen) {
        setDetailMenuOpen(false);
        return;
      }
      if (showShortcutModal) {
        setShowShortcutModal(false);
        return;
      }
      if (selectedDeviceId) {
        setSelectedDeviceId(null);
        return;
      }
      if (activeTab !== "devices") {
        setActiveTab("devices");
      }
    });
  }, [
    deviceModalMode,
    showPresetSheet,
    detailMenuOpen,
    showShortcutModal,
    selectedDeviceId,
    activeTab,
  ]);

  const openAddDeviceModal = () => {
    setEditingId(null);
    setFormName("");
    setFormAddr("");
    setFormCode("");
    setFormDeviceId("");
    setFormRelay("");
    setFormOs("windows");
    setFormPreset("balanced");
    setDeviceModalMode("add");
  };

  const openEditDeviceModal = (dev: SavedDevice) => {
    setEditingId(dev.id);
    setFormName(dev.name);
    setFormAddr(dev.direct_addr);
    setFormCode(dev.access_code);
    setFormDeviceId(dev.device_id);
    setFormRelay(dev.relay_url || "");
    setFormOs(dev.os || "windows");
    setFormPreset(dev.preferred_preset || "balanced");
    setDetailMenuOpen(false);
    setDeviceModalMode("edit");
  };

  const handleSubmitDevice = (e: React.FormEvent) => {
    e.preventDefault();
    const addr = formAddr.trim();
    const devId = formDeviceId.replace(/\s+/g, "");
    if (!addr && !devId) {
      pushToast("请填写直连地址 (IP:Port) 或 9 位设备 ID");
      return;
    }
    const name = formName.trim() || addr.split(":")[0] || "我的电脑";

    if (deviceModalMode === "edit" && editingId) {
      const next = devices.map((d) =>
        d.id === editingId
          ? {
              ...d,
              name,
              direct_addr: addr,
              device_id: devId,
              access_code: formCode.trim(),
              relay_url: formRelay.trim() || null,
              os: formOs,
              preferred_preset: formPreset,
            }
          : d,
      );
      onSaveDevices(next);
      pushToast("设备信息已更新");
    } else {
      const item: SavedDevice = {
        id: `dev-${Date.now()}`,
        name,
        device_id: devId,
        direct_addr: addr,
        relay_url: formRelay.trim() || null,
        access_code: formCode.trim(),
        os: formOs,
        monitor_count: 1,
        last_connected_ms: null,
        preferred_preset: formPreset,
      };
      onSaveDevices([item, ...devices]);
      pushToast("已添加到可控设备");
    }
    setDeviceModalMode(null);
  };

  const handleDeleteDevice = (id: string) => {
    onSaveDevices(devices.filter((d) => d.id !== id));
    setDetailMenuOpen(false);
    if (selectedDeviceId === id) {
      setSelectedDeviceId(null);
    }
    pushToast("已移除设备");
  };

  const connectToDevice = (
    dev: SavedDevice,
    overrides?: Partial<SessionConnectionTarget>,
  ) => {
    const targetAddr = dev.direct_addr || dev.device_id;
    onConnect({
      title: dev.name,
      wsUrl: buildWsUrl(targetAddr, dev.relay_url),
      accessCode: dev.access_code,
      preset: dev.preferred_preset || "balanced",
      deviceId: dev.device_id,
      initialInputMode: defaultInputMode,
      initialOrientation: defaultOrientation,
      ...overrides,
    });
  };

  const handleQuickConnectSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const addr = quickAddr.trim();
    if (!addr) {
      pushToast("请输入目标 IP:端口 或 9 位设备 ID");
      return;
    }

    if (quickSaveDevice) {
      const exists = devices.some(
        (d) => d.direct_addr === addr || (d.device_id && d.device_id === addr.replace(/\s+/g, "")),
      );
      if (!exists) {
        const item: SavedDevice = {
          id: `dev-${Date.now()}`,
          name: quickDeviceName.trim() || addr.split(":")[0] || "远控主机",
          device_id: addr.includes(".") || addr.includes(":") ? "" : addr.replace(/\s+/g, ""),
          direct_addr: addr.includes(".") || addr.includes(":") ? addr : "",
          relay_url: quickRelay.trim() || null,
          access_code: quickCode.trim(),
          os: "windows",
          monitor_count: 1,
          last_connected_ms: Date.now(),
          preferred_preset: quickPreset,
        };
        onSaveDevices([item, ...devices]);
      }
    }

    onConnect({
      title: quickDeviceName.trim() || addr,
      wsUrl: buildWsUrl(addr, quickRelay.trim() || null),
      accessCode: quickCode.trim(),
      preset: quickPreset,
      initialInputMode: defaultInputMode,
      initialOrientation: defaultOrientation,
    });
  };

  const updateDevicePreset = (dev: SavedDevice, preset: StreamProfilePreset) => {
    const next = devices.map((d) =>
      d.id === dev.id ? { ...d, preferred_preset: preset } : d,
    );
    onSaveDevices(next);
    setShowPresetSheet(false);
    pushToast(`已将默认画质设为：${PRESET_META[preset].label}`);
  };

  const handleSelectDefaultInput = (mode: MobileInputMode) => {
    setDefaultInputMode(mode);
    try {
      localStorage.setItem("velodesk_mobile_input", mode);
    } catch {
      // ignore
    }
  };

  const handleSelectDefaultOrient = (mode: OrientationMode) => {
    setDefaultOrientation(mode);
    try {
      localStorage.setItem("velodesk_mobile_orient", mode);
    } catch {
      // ignore
    }
  };

  // ==================== DEVICE DETAIL PAGE (Ref Image 4) ====================
  if (selectedDevice) {
    const detailProbe = probeMap[selectedDevice.id];
    const detailStatus = detailProbe?.status ?? "checking";

    return (
      <div className="flex h-full w-full flex-col bg-[#F4F6F9] text-[#111827] select-none">
        {/* Top Bar */}
        <header className="relative flex shrink-0 items-center justify-between px-4 pt-[max(env(safe-area-inset-top),14px)] pb-3">
          <div className="flex min-w-0 items-center gap-2.5">
            <button
              type="button"
              onClick={() => {
                setDetailMenuOpen(false);
                setSelectedDeviceId(null);
              }}
              aria-label="返回设备列表"
              className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-[#111827] active:bg-black/5 cursor-pointer"
            >
              <ChevronLeft className="h-6 w-6 stroke-[2.2]" />
            </button>

            <button
              type="button"
              onClick={() => void refreshSingleDevice(selectedDevice)}
              title="点击刷新设备状态"
              className={`inline-flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium transition active:scale-95 cursor-pointer ${
                detailStatus === "online"
                  ? "border border-emerald-500/30 bg-emerald-500/15 text-emerald-700"
                  : detailStatus === "offline"
                    ? "border border-slate-300 bg-slate-200/80 text-slate-600"
                    : "border border-sky-300/70 bg-sky-50 text-sky-700"
              }`}
            >
              <span
                className={`h-2 w-2 rounded-full ${
                  detailStatus === "online"
                    ? "bg-emerald-500"
                    : detailStatus === "offline"
                      ? "bg-slate-400"
                      : "animate-pulse bg-sky-500"
                }`}
              />
              <span>
                {detailStatus === "online"
                  ? `在线${detailProbe?.rttMs !== undefined ? ` · ${detailProbe.rttMs}ms` : ""}${detailProbe?.monitorCount !== undefined ? ` · ${detailProbe.monitorCount}屏` : ""}`
                  : detailStatus === "offline"
                    ? "离线"
                    : "检测中"}
              </span>
              <RefreshCw
                className={`h-3 w-3 opacity-75 ${detailStatus === "checking" ? "animate-spin" : ""}`}
              />
            </button>

            <h1 className="truncate text-[20px] font-bold tracking-tight text-[#111827]">
              {selectedDevice.name}
            </h1>
          </div>

          <button
            type="button"
            onClick={() => setDetailMenuOpen((v) => !v)}
            aria-label="设备操作菜单"
            className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full text-[#374151] active:bg-black/5 cursor-pointer"
          >
            <MoreVertical className="h-5 w-5" />
          </button>

          {/* Dropdown Menu */}
          {detailMenuOpen && (
            <>
              <div
                className="fixed inset-0 z-20"
                onClick={() => setDetailMenuOpen(false)}
              />
              <div className="absolute top-14 right-4 z-30 w-44 overflow-hidden rounded-2xl border border-[#E5E7EB] bg-white py-1.5 shadow-[0_12px_32px_rgba(15,23,42,0.14)]">
                <button
                  type="button"
                  onClick={() => openEditDeviceModal(selectedDevice)}
                  className="flex w-full items-center gap-2.5 px-4 py-2.5 text-left text-sm text-[#1F2937] active:bg-[#F3F4F6] cursor-pointer"
                >
                  <Pencil className="h-4 w-4 text-[#2979FF]" />
                  编辑设备
                </button>
                <button
                  type="button"
                  onClick={() => {
                    const addr = selectedDevice.direct_addr || selectedDevice.device_id;
                    void writeClipboardText(addr);
                    setDetailMenuOpen(false);
                    pushToast(`已复制地址：${addr}`);
                  }}
                  className="flex w-full items-center gap-2.5 px-4 py-2.5 text-left text-sm text-[#1F2937] active:bg-[#F3F4F6] cursor-pointer"
                >
                  <Copy className="h-4 w-4 text-[#6B7280]" />
                  复制连接地址
                </button>
                <div className="my-1 border-t border-[#F3F4F6]" />
                <button
                  type="button"
                  onClick={() => handleDeleteDevice(selectedDevice.id)}
                  className="flex w-full items-center gap-2.5 px-4 py-2.5 text-left text-sm text-[#EF4444] active:bg-rose-50 cursor-pointer"
                >
                  <Trash2 className="h-4 w-4" />
                  删除设备
                </button>
              </div>
            </>
          )}
        </header>

        {/* Scrollable Content */}
        <main className="flex-1 overflow-y-auto px-4 pb-8">
          {/* Unified Hero Card */}
          <div className="overflow-hidden rounded-2xl bg-white shadow-[0_4px_20px_rgba(15,23,42,0.06)]">
            {/* 16:9 Blue Abstract Wallpaper CTA */}
            <button
              type="button"
              onClick={() => connectToDevice(selectedDevice)}
              className="group relative block aspect-video w-full overflow-hidden text-left cursor-pointer"
            >
              <MobileWallpaper className="h-full w-full transition-transform duration-300 group-active:scale-[1.02]" />
              {/* Subtle top-right address chip */}
              <div className="absolute top-3 right-3 rounded-full bg-black/45 px-2.5 py-0.5 font-mono text-[11px] text-white/90 backdrop-blur-xs">
                {selectedDevice.direct_addr || formatDeviceId(selectedDevice.device_id)}
              </div>
              {/* Bottom gradient & centered CTA */}
              <div className="absolute inset-x-0 bottom-0 flex items-end justify-center bg-gradient-to-t from-black/75 via-black/30 to-transparent pt-10 pb-4">
                <span className="flex items-center gap-1 text-[17px] font-medium tracking-wide text-white drop-shadow-xs">
                  进入桌面
                  <ChevronRight className="h-5 w-5" />
                </span>
              </div>
            </button>

            {/* Attached 4-Column Action Strip */}
            <div className="grid grid-cols-4 divide-x divide-[#F1F5F9] bg-white py-3.5">
              <button
                type="button"
                onClick={() =>
                  connectToDevice(selectedDevice, { initialViewOnly: true })
                }
                className="flex flex-col items-center justify-center gap-1.5 py-1 text-[#1F2937] active:opacity-65 cursor-pointer"
              >
                <Eye className="h-5 w-5 text-[#1F2937] stroke-[1.8]" />
                <span className="text-[12px] font-medium">仅观看</span>
              </button>

              <button
                type="button"
                onClick={() =>
                  connectToDevice(selectedDevice, { initialOpenOverlay: "terminal" })
                }
                className="flex flex-col items-center justify-center gap-1.5 py-1 text-[#1F2937] active:opacity-65 cursor-pointer"
              >
                <SquareTerminal className="h-5 w-5 text-[#1F2937] stroke-[1.8]" />
                <span className="text-[12px] font-medium">远程终端</span>
              </button>

              <button
                type="button"
                onClick={() =>
                  connectToDevice(selectedDevice, { preset: "dorm_lan" })
                }
                className="flex flex-col items-center justify-center gap-1.5 py-1 text-[#1F2937] active:opacity-65 cursor-pointer"
              >
                <Monitor className="h-5 w-5 text-[#1F2937] stroke-[1.8]" />
                <span className="text-[12px] font-medium">多屏直连</span>
              </button>

              <button
                type="button"
                onClick={() => setShowPresetSheet(true)}
                className="flex flex-col items-center justify-center gap-1.5 py-1 text-[#1F2937] active:opacity-65 cursor-pointer"
              >
                <SlidersHorizontal className="h-5 w-5 text-[#1F2937] stroke-[1.8]" />
                <span className="text-[12px] font-medium">画质预设</span>
              </button>
            </div>
          </div>

          {/* Quick Launch Section (快速启动) */}
          <section className="mt-7">
            <div className="mb-3 flex items-center justify-between">
              <h2 className="text-[16px] font-semibold text-[#111827]">快速启动</h2>
              <span className="text-[11px] text-[#6B7280]">
                当前画质：{PRESET_META[selectedDevice.preferred_preset || "balanced"].label}
              </span>
            </div>

            <button
              type="button"
              onClick={() =>
                connectToDevice(selectedDevice, {
                  initialOpenPopover: "app_isolate",
                })
              }
              className="flex min-h-[260px] w-full flex-col items-center justify-center gap-3 rounded-2xl border-[1.5px] border-dashed border-[#D1D5DB] bg-transparent text-[#4B5563] transition active:bg-black/[0.02] cursor-pointer"
            >
              <div className="flex h-12 w-12 items-center justify-center rounded-full bg-[#E5E7EB] text-[#4B5563]">
                <Plus className="h-6 w-6 stroke-[2]" />
              </div>
              <span className="text-[13px] font-medium text-[#374151]">添加应用</span>
              <span className="text-[11px] text-[#9CA3AF]">
                连接主机并打开单应用隔离选择器
              </span>
            </button>
          </section>
        </main>

        {/* Quality Preset Bottom Sheet */}
        {showPresetSheet && (
          <div
            className="fixed inset-0 z-40 flex items-end justify-center bg-black/45 p-3 backdrop-blur-xs"
            onClick={() => setShowPresetSheet(false)}
          >
            <div
              onClick={(e) => e.stopPropagation()}
              className="w-full max-w-md rounded-3xl bg-white p-5 shadow-2xl"
            >
              <div className="mb-4 flex items-center justify-between">
                <h3 className="text-[16px] font-semibold text-[#111827]">选择默认画质预设</h3>
                <button
                  type="button"
                  onClick={() => setShowPresetSheet(false)}
                  className="rounded-full p-1 text-[#6B7280] active:bg-[#F3F4F6] cursor-pointer"
                >
                  <X className="h-5 w-5" />
                </button>
              </div>
              <div className="space-y-2.5">
                {(["weak_net", "balanced", "dorm_lan"] as const).map((preset) => {
                  const active = (selectedDevice.preferred_preset || "balanced") === preset;
                  return (
                    <button
                      key={preset}
                      type="button"
                      onClick={() => updateDevicePreset(selectedDevice, preset)}
                      className={`flex w-full items-center justify-between rounded-2xl border px-4 py-3.5 text-left transition cursor-pointer ${
                        active
                          ? "border-[#2979FF] bg-[#EFF6FF]"
                          : "border-[#E5E7EB] bg-[#F9FAFB]"
                      }`}
                    >
                      <div>
                        <div className="text-sm font-semibold text-[#111827]">
                          {PRESET_META[preset].label}
                        </div>
                        <div className="mt-0.5 text-xs text-[#6B7280]">
                          {PRESET_META[preset].desc}
                        </div>
                      </div>
                      {active && (
                        <span className="flex h-6 w-6 items-center justify-center rounded-full bg-[#2979FF] text-white">
                          <Check className="h-3.5 w-3.5" />
                        </span>
                      )}
                    </button>
                  );
                })}
              </div>
              <button
                type="button"
                onClick={() => {
                  setShowPresetSheet(false);
                  connectToDevice(selectedDevice);
                }}
                className="mt-4 flex w-full items-center justify-center gap-2 rounded-2xl bg-[#2979FF] py-3 text-sm font-semibold text-white active:opacity-90 cursor-pointer"
              >
                <Play className="h-4 w-4 fill-current" />
                使用当前画质进入桌面
              </button>
            </div>
          </div>
        )}

        {/* Edit Device Modal */}
        {deviceModalMode && renderDeviceModal()}

        {toast && (
          <div className="pointer-events-none fixed bottom-10 left-1/2 z-50 -translate-x-1/2 rounded-full bg-[#111827]/90 px-4 py-2 text-xs font-medium text-white shadow-lg">
            {toast}
          </div>
        )}
      </div>
    );
  }

  function renderDeviceModal() {
    return (
      <div
        className="fixed inset-0 z-50 flex items-end justify-center bg-black/45 p-3 backdrop-blur-xs sm:items-center"
        onClick={() => setDeviceModalMode(null)}
      >
        <form
          onSubmit={handleSubmitDevice}
          onClick={(e) => e.stopPropagation()}
          className="w-full max-w-md rounded-3xl bg-white p-5 text-[#111827] shadow-2xl"
        >
          <div className="mb-4 flex items-center justify-between">
            <h3 className="text-[16px] font-bold text-[#111827]">
              {deviceModalMode === "edit" ? "编辑设备" : "添加可控设备"}
            </h3>
            <button
              type="button"
              onClick={() => setDeviceModalMode(null)}
              className="rounded-full p-1 text-[#6B7280] active:bg-[#F3F4F6] cursor-pointer"
            >
              <X className="h-5 w-5" />
            </button>
          </div>

          <div className="space-y-3 text-xs">
            <div>
              <label className="mb-1 block font-medium text-[#4B5563]">设备名称</label>
              <input
                value={formName}
                onChange={(e) => setFormName(e.target.value)}
                placeholder="例如 CARRY / 寝室台式机"
                className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3.5 py-2.5 text-sm text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF] focus:bg-white"
              />
            </div>

            <div>
              <label className="mb-1 block font-medium text-[#4B5563]">
                直连地址（局域网 / Tailscale IP:19770）
              </label>
              <input
                value={formAddr}
                onChange={(e) => setFormAddr(e.target.value)}
                placeholder="100.x.y.z:19770 或 192.168.1.25:19770"
                className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3.5 py-2.5 font-mono text-sm text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF] focus:bg-white"
              />
            </div>

            <div className="grid grid-cols-2 gap-2.5">
              <div>
                <label className="mb-1 block font-medium text-[#4B5563]">
                  访问密码 / 验证码
                </label>
                <input
                  value={formCode}
                  onChange={(e) => setFormCode(e.target.value)}
                  placeholder="6 位数字或固定密码"
                  className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3 py-2.5 font-mono text-sm text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF] focus:bg-white"
                />
              </div>
              <div>
                <label className="mb-1 block font-medium text-[#4B5563]">系统类型</label>
                <select
                  value={formOs}
                  onChange={(e) => setFormOs(e.target.value)}
                  className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3 py-2.5 text-sm text-[#111827] outline-none focus:border-[#2979FF] focus:bg-white"
                >
                  <option value="windows">Windows</option>
                  <option value="linux">Linux / Ubuntu</option>
                  <option value="macos">macOS</option>
                </select>
              </div>
            </div>

            <div className="grid grid-cols-2 gap-2.5">
              <div>
                <label className="mb-1 block font-medium text-[#4B5563]">
                  9 位设备 ID (可选)
                </label>
                <input
                  value={formDeviceId}
                  onChange={(e) => setFormDeviceId(e.target.value)}
                  placeholder="仅中继需要"
                  className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3 py-2 font-mono text-sm text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF] focus:bg-white"
                />
              </div>
              <div>
                <label className="mb-1 block font-medium text-[#4B5563]">默认画质</label>
                <select
                  value={formPreset}
                  onChange={(e) => setFormPreset(e.target.value as StreamProfilePreset)}
                  className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3 py-2 text-sm text-[#111827] outline-none focus:border-[#2979FF] focus:bg-white"
                >
                  <option value="balanced">均衡 1080P</option>
                  <option value="dorm_lan">原生高帧</option>
                  <option value="weak_net">弱网省流</option>
                </select>
              </div>
            </div>

            <div>
              <label className="mb-1 block font-medium text-[#4B5563]">
                中继地址 Relay (可选)
              </label>
              <input
                value={formRelay}
                onChange={(e) => setFormRelay(e.target.value)}
                placeholder="ws://relay:19780"
                className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3.5 py-2 font-mono text-xs text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF] focus:bg-white"
              />
            </div>
          </div>

          <div className="mt-5 flex gap-2.5">
            <button
              type="button"
              onClick={() => setDeviceModalMode(null)}
              className="flex-1 rounded-xl border border-[#E5E7EB] bg-white py-2.5 text-sm font-medium text-[#4B5563] active:bg-[#F3F4F6] cursor-pointer"
            >
              取消
            </button>
            <button
              type="submit"
              className="flex-1 rounded-xl bg-[#2979FF] py-2.5 text-sm font-semibold text-white shadow-sm active:opacity-90 cursor-pointer"
            >
              {deviceModalMode === "edit" ? "保存修改" : "保存设备"}
            </button>
          </div>
        </form>
      </div>
    );
  }

  // ==================== MAIN SHELL WITH BOTTOM NAV (Ref Image 5) ====================
  return (
    <div className="flex h-full w-full flex-col bg-[#F4F6F9] text-[#111827] select-none">
      {/* Main Tab Body */}
      <div className="min-h-0 flex-1 overflow-y-auto px-4 pt-[max(env(safe-area-inset-top),16px)] pb-6">
        {activeTab === "devices" && (() => {
          const checkingDevices = devices.filter(
            (d) => !probeMap[d.id] || probeMap[d.id].status === "checking",
          );
          const onlineDevices = devices.filter(
            (d) => probeMap[d.id]?.status === "online",
          );
          const offlineDevices = devices.filter(
            (d) => probeMap[d.id]?.status === "offline",
          );

          const renderDeviceCard = (dev: SavedDevice) => {
            const probe = probeMap[dev.id];
            const status = probe?.status ?? "checking";
            const effectiveOs = probe?.os || dev.os;
            const isOffline = status === "offline";
            const isChecking = status === "checking";

            return (
              <button
                key={dev.id}
                type="button"
                onClick={() => setSelectedDeviceId(dev.id)}
                className={`flex h-[88px] w-full items-center overflow-hidden rounded-2xl text-left shadow-[0_2px_12px_rgba(15,23,42,0.04)] transition active:scale-[0.99] cursor-pointer ${
                  isOffline ? "bg-white/80 opacity-75" : "bg-white"
                }`}
              >
                {/* Left Stylized Desktop Wallpaper Thumbnail */}
                <div className="relative h-full w-[132px] shrink-0 overflow-hidden">
                  <MobileWallpaper
                    className={`h-full w-full ${isOffline ? "grayscale-[55%] opacity-80" : ""}`}
                  />
                  <span className="absolute top-2 left-2 inline-flex items-center gap-1 rounded-full bg-black/68 px-2 py-0.5 text-[10px] font-medium text-white backdrop-blur-xs">
                    <span
                      className={`h-1.5 w-1.5 rounded-full ${
                        status === "online"
                          ? "bg-[#22C55E]"
                          : isOffline
                            ? "bg-slate-400"
                            : "animate-pulse bg-sky-400"
                      }`}
                    />
                    {status === "online" ? "在线" : isOffline ? "离线" : "检测中"}
                  </span>
                </div>

                {/* Right Info + Chevron */}
                <div className="flex min-w-0 flex-1 items-center justify-between px-4">
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <span
                        className={`truncate text-[16px] font-semibold ${
                          isOffline ? "text-[#4B5563]" : "text-[#111827]"
                        }`}
                      >
                        {dev.name}
                      </span>
                      {status === "online" && probe?.rttMs !== undefined && (
                        <span className="shrink-0 rounded-full bg-emerald-50 px-1.5 py-0.5 font-mono text-[10px] font-medium text-emerald-700">
                          {probe.rttMs}ms
                        </span>
                      )}
                      {status === "online" && probe?.monitorCount !== undefined && (
                        <span className="shrink-0 rounded-full bg-[#EFF6FF] px-1.5 py-0.5 text-[10px] font-medium text-[#2979FF]">
                          {probe.monitorCount}屏
                        </span>
                      )}
                      {isChecking && (
                        <span className="shrink-0 rounded-full bg-sky-50 px-1.5 py-0.5 text-[10px] font-medium text-sky-700">
                          探测中
                        </span>
                      )}
                    </div>
                    <div className="mt-1.5 flex items-center gap-2">
                      <OsBadgeIcon os={effectiveOs} className="h-3 w-3" />
                      <span className="truncate font-mono text-[11px] text-[#8C93A0]">
                        {dev.direct_addr || formatDeviceId(dev.device_id)}
                      </span>
                    </div>
                  </div>
                  <ChevronRight className="ml-2 h-5 w-5 shrink-0 text-[#9CA3AF]" />
                </div>
              </button>
            );
          };

          return (
            <div>
              {/* Top Header matching Ref Image 5 */}
              <header className="mb-4 flex items-center justify-between">
                <h1 className="text-[24px] font-bold tracking-tight text-[#111827]">
                  可控设备
                </h1>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => void runProbeAll(devices)}
                    aria-label="刷新设备状态"
                    title="刷新设备状态"
                    className="inline-flex h-8 w-8 items-center justify-center rounded-full bg-[#E6EAF0] text-[#374151] active:bg-[#DCE2EA] cursor-pointer"
                  >
                    <RefreshCw
                      className={`h-3.5 w-3.5 ${isProbing ? "animate-spin text-[#2979FF]" : ""}`}
                    />
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setOnlineExpanded(true);
                      setOfflineExpanded(true);
                    }}
                    className="inline-flex items-center gap-1.5 rounded-full bg-[#E6EAF0] px-3.5 py-1.5 text-[13px] font-medium text-[#1F2937] active:bg-[#DCE2EA] cursor-pointer"
                  >
                    <MonitorSmartphone className="h-3.5 w-3.5 text-[#374151]" />
                    全部设备
                  </button>
                  <button
                    type="button"
                    onClick={openAddDeviceModal}
                    className="inline-flex items-center gap-1 rounded-full bg-[#2979FF] px-3.5 py-1.5 text-[13px] font-medium text-white shadow-xs active:opacity-90 cursor-pointer"
                  >
                    <Plus className="h-3.5 w-3.5 stroke-[2.5]" />
                    添加
                  </button>
                </div>
              </header>

              {devices.length === 0 ? (
                <div className="flex flex-col items-center justify-center rounded-2xl border-[1.5px] border-dashed border-[#D1D5DB] bg-white/70 px-6 py-12 text-center">
                  <div className="mb-3 flex h-12 w-12 items-center justify-center rounded-2xl bg-[#EFF6FF] text-[#2979FF]">
                    <MonitorSmartphone className="h-6 w-6" />
                  </div>
                  <div className="text-sm font-semibold text-[#111827]">暂无常用设备</div>
                  <p className="mt-1 max-w-xs text-xs leading-relaxed text-[#6B7280]">
                    点击右上角「+ 添加」保存局域网或 Tailscale 主机，或切换至底部「快速连接」立即直连。
                  </p>
                  <div className="mt-4 flex gap-2.5">
                    <button
                      type="button"
                      onClick={openAddDeviceModal}
                      className="inline-flex items-center gap-1 rounded-xl bg-[#2979FF] px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                    >
                      <Plus className="h-3.5 w-3.5" />
                      添加设备
                    </button>
                    <button
                      type="button"
                      onClick={() => setActiveTab("quick")}
                      className="inline-flex items-center gap-1 rounded-xl border border-[#E5E7EB] bg-white px-4 py-2 text-xs font-medium text-[#374151] cursor-pointer"
                    >
                      <Zap className="h-3.5 w-3.5 text-[#2979FF]" />
                      快速连接
                    </button>
                  </div>
                </div>
              ) : (
                <div className="space-y-5">
                  {/* Checking Devices Section while initial probe is in flight */}
                  {checkingDevices.length > 0 && (
                    <div>
                      <div className="mb-3 flex items-center gap-1.5 text-[13px] font-medium text-sky-700">
                        <span className="h-2 w-2 animate-pulse rounded-full bg-sky-500" />
                        <span>检测中 {checkingDevices.length}</span>
                      </div>
                      <div className="space-y-3">
                        {checkingDevices.map(renderDeviceCard)}
                      </div>
                    </div>
                  )}

                  {/* Collapsible Online Devices Section */}
                  <div>
                    <button
                      type="button"
                      onClick={() => setOnlineExpanded((v) => !v)}
                      className="mb-3 flex items-center gap-1.5 text-[13px] font-medium text-[#6B7280] cursor-pointer"
                    >
                      <span className="h-2 w-2 rounded-full bg-[#22C55E]" />
                      <span>在线设备 {onlineDevices.length}</span>
                      {onlineExpanded ? (
                        <ChevronUp className="h-4 w-4 text-[#9CA3AF]" />
                      ) : (
                        <ChevronDown className="h-4 w-4 text-[#9CA3AF]" />
                      )}
                    </button>

                    {onlineExpanded &&
                      (onlineDevices.length > 0 ? (
                        <div className="space-y-3">
                          {onlineDevices.map(renderDeviceCard)}
                        </div>
                      ) : (
                        checkingDevices.length === 0 && (
                          <div className="rounded-2xl border border-dashed border-[#E5E7EB] bg-white/60 px-4 py-5 text-center text-xs text-[#9CA3AF]">
                            暂无在线设备
                          </div>
                        )
                      ))}
                  </div>

                  {/* Collapsible Offline Devices Section */}
                  {offlineDevices.length > 0 && (
                    <div>
                      <button
                        type="button"
                        onClick={() => setOfflineExpanded((v) => !v)}
                        className="mb-3 flex items-center gap-1.5 text-[13px] font-medium text-[#6B7280] cursor-pointer"
                      >
                        <span className="h-2 w-2 rounded-full bg-slate-400" />
                        <span>离线设备 {offlineDevices.length}</span>
                        {offlineExpanded ? (
                          <ChevronUp className="h-4 w-4 text-[#9CA3AF]" />
                        ) : (
                          <ChevronDown className="h-4 w-4 text-[#9CA3AF]" />
                        )}
                      </button>

                      {offlineExpanded && (
                        <div className="space-y-3">
                          {offlineDevices.map(renderDeviceCard)}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}
            </div>
          );
        })()}

        {/* ==================== QUICK CONNECT TAB ==================== */}
        {activeTab === "quick" && (
          <div>
            <header className="mb-4">
              <h1 className="text-[24px] font-bold tracking-tight text-[#111827]">
                快速连接
              </h1>
              <p className="mt-1 text-xs text-[#6B7280]">
                支持局域网 / Tailscale 直连（如 100.x.y.z:19770）或 9 位设备 ID
              </p>
            </header>

            <form
              onSubmit={handleQuickConnectSubmit}
              className="space-y-4 rounded-2xl bg-white p-4 shadow-[0_2px_12px_rgba(15,23,42,0.04)]"
            >
              <div>
                <label className="mb-1.5 block text-xs font-medium text-[#4B5563]">
                  目标主机地址 (IP:端口) 或 9 位设备 ID
                </label>
                <input
                  value={quickAddr}
                  onChange={(e) => setQuickAddr(e.target.value)}
                  placeholder="100.x.y.z:19770 或 192.168.1.25:19770"
                  className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3.5 py-3 font-mono text-sm text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF] focus:bg-white"
                  required
                />
              </div>

              <div>
                <label className="mb-1.5 block text-xs font-medium text-[#4B5563]">
                  访问验证码 / 固定密码
                </label>
                <input
                  value={quickCode}
                  onChange={(e) => setQuickCode(e.target.value)}
                  placeholder="输入电脑端显示的 6 位验证码或密码"
                  className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3.5 py-3 font-mono text-sm text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF] focus:bg-white"
                />
              </div>

              <div>
                <label className="mb-1.5 block text-xs font-medium text-[#4B5563]">
                  画质预设
                </label>
                <div className="grid grid-cols-3 gap-2 rounded-xl bg-[#F4F6F9] p-1">
                  {(
                    [
                      ["weak_net", "弱网 720P"],
                      ["balanced", "均衡 1080P"],
                      ["dorm_lan", "原生高帧"],
                    ] as const
                  ).map(([id, label]) => (
                    <button
                      key={id}
                      type="button"
                      onClick={() => setQuickPreset(id)}
                      className={`rounded-lg py-2 text-xs font-medium transition cursor-pointer ${
                        quickPreset === id
                          ? "bg-white text-[#2979FF] shadow-xs"
                          : "text-[#6B7280]"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <label className="mb-1.5 block text-xs font-medium text-[#4B5563]">
                  中继服务器地址（仅 9 位设备 ID 跨网需要，直连留空）
                </label>
                <input
                  value={quickRelay}
                  onChange={(e) => setQuickRelay(e.target.value)}
                  placeholder="ws://relay:19780 (可选)"
                  className="w-full rounded-xl border border-[#E5E7EB] bg-[#F9FAFB] px-3.5 py-2.5 font-mono text-xs text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF] focus:bg-white"
                />
              </div>

              <div className="rounded-xl bg-[#F9FAFB] p-3">
                <label className="flex items-center justify-between text-xs font-medium text-[#374151] cursor-pointer">
                  <span>连接时保存到「我的设备」</span>
                  <input
                    type="checkbox"
                    checked={quickSaveDevice}
                    onChange={(e) => setQuickSaveDevice(e.target.checked)}
                    className="h-4 w-4 accent-[#2979FF]"
                  />
                </label>
                {quickSaveDevice && (
                  <input
                    value={quickDeviceName}
                    onChange={(e) => setQuickDeviceName(e.target.value)}
                    placeholder="备注名称（可选，如 CARRY）"
                    className="mt-2.5 w-full rounded-lg border border-[#E5E7EB] bg-white px-3 py-2 text-xs text-[#111827] placeholder-[#9CA3AF] outline-none focus:border-[#2979FF]"
                  />
                )}
              </div>

              <button
                type="submit"
                className="flex w-full items-center justify-center gap-2 rounded-2xl bg-[#2979FF] py-3.5 text-sm font-semibold text-white shadow-md shadow-[#2979FF]/20 active:opacity-90 cursor-pointer"
              >
                <Play className="h-4 w-4 fill-current" />
                立即连接桌面
              </button>
            </form>

            <div className="mt-4 flex items-start gap-2.5 rounded-2xl bg-white p-3.5 text-xs text-[#6B7280] shadow-[0_2px_10px_rgba(15,23,42,0.03)]">
              <Wifi className="mt-0.5 h-4 w-4 shrink-0 text-[#2979FF]" />
              <div className="leading-relaxed">
                若通过 Tailscale 跨网直连，请输入电脑端 Tailscale IP 加默认端口{" "}
                <span className="font-mono font-medium text-[#111827]">:19770</span>
                ，并确保电脑端 VeloDesk 服务正在运行。
              </div>
            </div>
          </div>
        )}

        {/* ==================== SHORTCUTS TAB ==================== */}
        {activeTab === "shortcuts" && (
          <div>
            <header className="mb-4 flex items-center justify-between">
              <h1 className="text-[24px] font-bold tracking-tight text-[#111827]">
                快捷键
              </h1>
              <button
                type="button"
                onClick={() => setShowShortcutModal(true)}
                className="inline-flex items-center gap-1 rounded-full bg-[#2979FF] px-3.5 py-1.5 text-[13px] font-medium text-white cursor-pointer"
              >
                <Plus className="h-3.5 w-3.5 stroke-[2.5]" />
                管理 / 新增
              </button>
            </header>

            <div className="space-y-2.5">
              {shortcuts.map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between rounded-2xl bg-white px-4 py-3.5 shadow-[0_2px_10px_rgba(15,23,42,0.04)]"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-sm font-semibold text-[#111827]">
                        {item.label}
                      </span>
                      {item.is_macro && (
                        <span className="rounded-full bg-[#EFF6FF] px-2 py-0.5 text-[10px] font-medium text-[#2979FF]">
                          宏 · {item.steps.length}步
                        </span>
                      )}
                    </div>
                    <div className="mt-0.5 truncate font-mono text-[11px] text-[#6B7280]">
                      {item.is_macro
                        ? item.steps.map((s) => s.keys.join("+")).join(" -> ")
                        : item.keys.join(" + ")}
                    </div>
                  </div>
                  <span
                    className={`ml-3 shrink-0 rounded-full px-2.5 py-1 text-[11px] font-medium ${
                      item.pinned
                        ? "bg-[#EFF6FF] text-[#2979FF]"
                        : "bg-[#F3F4F6] text-[#9CA3AF]"
                    }`}
                  >
                    {item.pinned ? "快捷栏显示" : "已隐藏"}
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* ==================== SETTINGS TAB ==================== */}
        {activeTab === "settings" && (
          <div>
            <header className="mb-4">
              <h1 className="text-[24px] font-bold tracking-tight text-[#111827]">
                设置
              </h1>
            </header>

            <div className="space-y-3">
              {/* Default Input Mode */}
              <div className="rounded-2xl bg-white p-4 shadow-[0_2px_10px_rgba(15,23,42,0.04)]">
                <div className="text-sm font-semibold text-[#111827]">默认操控方式</div>
                <p className="mt-0.5 text-xs text-[#6B7280]">
                  进入远程桌面后默认启用的触控/鼠标模式
                </p>
                <div className="mt-3 grid grid-cols-2 gap-2 rounded-xl bg-[#F4F6F9] p-1">
                  <button
                    type="button"
                    onClick={() => handleSelectDefaultInput("virtual_mouse")}
                    className={`rounded-lg py-2 text-xs font-medium transition cursor-pointer ${
                      defaultInputMode === "virtual_mouse"
                        ? "bg-[#2979FF] text-white shadow-xs"
                        : "text-[#4B5563]"
                    }`}
                  >
                    虚拟鼠标（指针）
                  </button>
                  <button
                    type="button"
                    onClick={() => handleSelectDefaultInput("touch")}
                    className={`rounded-lg py-2 text-xs font-medium transition cursor-pointer ${
                      defaultInputMode === "touch"
                        ? "bg-[#2979FF] text-white shadow-xs"
                        : "text-[#4B5563]"
                    }`}
                  >
                    屏幕触控（直点）
                  </button>
                </div>
              </div>

              {/* Default Orientation */}
              <div className="rounded-2xl bg-white p-4 shadow-[0_2px_10px_rgba(15,23,42,0.04)]">
                <div className="text-sm font-semibold text-[#111827]">远控屏幕方向</div>
                <p className="mt-0.5 text-xs text-[#6B7280]">
                  进入远控会话时的默认屏幕旋转策略
                </p>
                <div className="mt-3 grid grid-cols-3 gap-2 rounded-xl bg-[#F4F6F9] p-1">
                  {(
                    [
                      ["landscape", "默认横屏"],
                      ["portrait", "默认竖屏"],
                      ["auto", "跟随系统"],
                    ] as const
                  ).map(([mode, label]) => (
                    <button
                      key={mode}
                      type="button"
                      onClick={() => handleSelectDefaultOrient(mode)}
                      className={`rounded-lg py-2 text-xs font-medium transition cursor-pointer ${
                        defaultOrientation === mode
                          ? "bg-[#2979FF] text-white shadow-xs"
                          : "text-[#4B5563]"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              {/* Update Check Card */}
              <UpdateCheckCard variant="light" />

              {/* Security & Info */}
              <div className="rounded-2xl bg-white p-4 shadow-[0_2px_10px_rgba(15,23,42,0.04)]">
                <div className="flex items-center gap-2 text-sm font-semibold text-[#111827]">
                  <ShieldCheck className="h-4 w-4 text-[#2979FF]" />
                  本地隐私与安全说明
                </div>
                <p className="mt-1.5 text-xs leading-relaxed text-[#6B7280]">
                  VeloDesk 仅在当前设备本地存储你的主机地址与访问密码，不会上传至任何第三方服务器。远控连接直连局域网或 Tailscale 加密隧道。
                </p>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Bottom White Navigation Bar (Ref Image 5) */}
      <nav className="grid shrink-0 grid-cols-4 border-t border-[#E5E7EB] bg-white pt-2 pb-[max(env(safe-area-inset-bottom),10px)]">
        {(
          [
            { id: "devices", label: "我的设备", icon: MonitorSmartphone },
            { id: "quick", label: "快速连接", icon: Zap },
            { id: "shortcuts", label: "快捷键", icon: Command },
            { id: "settings", label: "设置", icon: Settings },
          ] as const
        ).map((tab) => {
          const Icon = tab.icon;
          const active = activeTab === tab.id;
          return (
            <button
              key={tab.id}
              type="button"
              onClick={() => setActiveTab(tab.id)}
              className={`flex flex-col items-center justify-center gap-1 py-0.5 transition cursor-pointer ${
                active ? "text-[#2979FF]" : "text-[#6B7280]"
              }`}
            >
              <Icon className={`h-5 w-5 ${active ? "stroke-[2.2]" : "stroke-[1.8]"}`} />
              <span className={`text-[11px] ${active ? "font-semibold" : "font-medium"}`}>
                {tab.label}
              </span>
            </button>
          );
        })}
      </nav>

      {/* Modals */}
      {deviceModalMode && renderDeviceModal()}

      {showShortcutModal && (
        <ShortcutEditorModal
          shortcuts={shortcuts}
          onSave={onSaveShortcuts}
          onClose={() => setShowShortcutModal(false)}
        />
      )}

      {toast && (
        <div className="pointer-events-none fixed bottom-20 left-1/2 z-50 -translate-x-1/2 rounded-full bg-[#111827]/90 px-4 py-2 text-xs font-medium text-white shadow-lg">
          {toast}
        </div>
      )}
    </div>
  );
};
