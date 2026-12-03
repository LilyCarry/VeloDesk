import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Monitor,
  Plus,
  RefreshCw,
  Trash2,
  Zap,
  Wifi,
  Globe,
  Laptop,
  Play,
  SlidersHorizontal,
} from "lucide-react";
import { DeviceProbeState, probeAllDevices } from "../lib/deviceProbe";
import {
  SavedDevice,
  SessionConnectionTarget,
  StreamProfilePreset,
  buildWsUrl,
  formatDeviceId,
} from "../lib/types";
import { UpdateCheckCard } from "./UpdateCheckCard";

export interface DeviceHubProps {
  devices: SavedDevice[];
  onSaveDevices: (next: SavedDevice[]) => void;
  onConnect: (target: SessionConnectionTarget) => void;
  compactMobile?: boolean;
}

export const DeviceHub: React.FC<DeviceHubProps> = ({
  devices,
  onSaveDevices,
  onConnect,
  compactMobile = false,
}) => {
  const [quickAddr, setQuickAddr] = useState("127.0.0.1:19770");
  const [quickCode, setQuickCode] = useState("");
  const [quickRelay, setQuickRelay] = useState("");
  const [quickPreset, setQuickPreset] = useState<StreamProfilePreset>(
    compactMobile ? "balanced" : "dorm_lan",
  );
  const [showAddModal, setShowAddModal] = useState(false);

  const [newName, setNewName] = useState("寝室主力机");
  const [newDirectAddr, setNewDirectAddr] = useState("127.0.0.1:19770");
  const [newDeviceId, setNewDeviceId] = useState("");
  const [newRelayUrl, setNewRelayUrl] = useState("");
  const [newCode, setNewCode] = useState("");
  const [newPreset, setNewPreset] = useState<StreamProfilePreset>(
    compactMobile ? "balanced" : "dorm_lan",
  );
  const [probeMap, setProbeMap] = useState<Record<string, DeviceProbeState>>({});
  const [isProbing, setIsProbing] = useState(false);
  const probeGenRef = useRef(0);
  const targetSigRef = useRef<Record<string, string>>({});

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
    void runProbeAll(devices);
    const timer = window.setInterval(() => {
      void runProbeAll(devices);
    }, 10000);
    return () => window.clearInterval(timer);
  }, [devicesTargetKey, devices, runProbeAll]);

  const handleQuickConnect = (e: React.FormEvent) => {
    e.preventDefault();
    if (!quickAddr.trim()) return;
    onConnect({
      title: quickAddr.trim(),
      wsUrl: buildWsUrl(quickAddr, quickRelay || null),
      accessCode: quickCode.trim(),
      preset: quickPreset,
    });
  };

  const handleAddDevice = (e: React.FormEvent) => {
    e.preventDefault();
    const item: SavedDevice = {
      id: `dev-${Date.now()}`,
      name: newName.trim() || "未命名设备",
      device_id: newDeviceId.replace(/\s+/g, ""),
      direct_addr: newDirectAddr.trim(),
      relay_url: newRelayUrl.trim() || null,
      access_code: newCode.trim(),
      os: "windows",
      monitor_count: 1,
      last_connected_ms: null,
      preferred_preset: newPreset,
    };
    onSaveDevices([item, ...devices]);
    setShowAddModal(false);
  };

  const handleConnectDevice = (dev: SavedDevice) => {
    const targetAddr = dev.direct_addr || dev.device_id;
    onConnect({
      title: dev.name,
      wsUrl: buildWsUrl(targetAddr, dev.relay_url),
      accessCode: dev.access_code,
      preset: dev.preferred_preset,
      deviceId: dev.device_id,
    });
  };

  const handleDelete = (id: string) => {
    onSaveDevices(devices.filter((d) => d.id !== id));
  };

  return (
    <div
      className={`flex h-full flex-col gap-5 overflow-y-auto ${
        compactMobile ? "p-4 pb-8" : "p-6"
      }`}
    >
      {/* Quick Connect Bar (UU Remote style) */}
      <form
        onSubmit={handleQuickConnect}
        className="uu-card rounded-2xl p-4 shadow-xl sm:p-5"
      >
        <div className="mb-3 flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-[#00D4B8]/15 text-[#00D4B8]">
              <Zap className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-semibold text-white">快速远控连接</h2>
              <p className="text-xs text-slate-400">
                支持局域网/Tailscale 直连（IP:19770）或 9 位设备 ID 经 Relay 转发
              </p>
            </div>
          </div>
          <div className="flex items-center gap-1 rounded-xl bg-[#0B0E14] p-1 text-xs">
            {(
              [
                ["weak_net", "弱网省流"],
                ["balanced", "均衡 1080P"],
                ["dorm_lan", "原生高帧"],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => setQuickPreset(id)}
                className={`flex-1 rounded-lg px-2.5 py-1 transition sm:flex-none cursor-pointer ${
                  quickPreset === id
                    ? "bg-[#00D4B8]/20 font-medium text-[#00D4B8]"
                    : "text-slate-400 hover:text-slate-200"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
          <div className="md:col-span-5">
            <label className="mb-1 block text-[11px] text-slate-400">
              目标地址 (IP:Port) 或 9 位设备 ID
            </label>
            <input
              value={quickAddr}
              onChange={(e) => setQuickAddr(e.target.value)}
              placeholder="例如 100.x.y.z:19770 或 192.168.1.25:19770"
              className="w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3.5 py-2.5 text-sm text-white placeholder-slate-500 outline-none focus:border-[#00D4B8]"
            />
          </div>
          <div className="md:col-span-2">
            <label className="mb-1 block text-[11px] text-slate-400">
              访问验证码 / 密码
            </label>
            <input
              value={quickCode}
              onChange={(e) => setQuickCode(e.target.value)}
              placeholder="6 位数字"
              className="w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3.5 py-2.5 font-mono text-sm text-white placeholder-slate-500 outline-none focus:border-[#00D4B8]"
            />
          </div>
          <div className="md:col-span-3">
            <label className="mb-1 block text-[11px] text-slate-400">
              中继地址（仅设备 ID 跨网需要）
            </label>
            <input
              value={quickRelay}
              onChange={(e) => setQuickRelay(e.target.value)}
              placeholder="ws://relay:19780 (可选)"
              className="w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3.5 py-2.5 text-sm text-white placeholder-slate-500 outline-none focus:border-[#00D4B8]"
            />
          </div>
          <div className="flex items-end md:col-span-2">
            <button
              type="submit"
              className="uu-btn-primary flex w-full items-center justify-center gap-2 rounded-xl px-4 py-2.5 text-sm shadow-lg shadow-[#00D4B8]/15 transition cursor-pointer"
            >
              <Play className="h-4 w-4 fill-current" />
              立即连接
            </button>
          </div>
        </div>
      </form>

      {/* Saved Devices Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Monitor className="h-4 w-4 text-[#00D4B8]" />
          <h3 className="text-sm font-semibold text-slate-100">
            我的设备 ({devices.length})
          </h3>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void runProbeAll(devices)}
            className="flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-slate-200 transition hover:border-[#00D4B8]/50 hover:bg-[#00D4B8]/10 cursor-pointer"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 text-[#00D4B8] ${isProbing ? "animate-spin" : ""}`}
            />
            刷新
          </button>
          <button
            type="button"
            onClick={() => setShowAddModal(true)}
            className="flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/5 px-3 py-1.5 text-xs font-medium text-slate-200 transition hover:border-[#00D4B8]/50 hover:bg-[#00D4B8]/10 cursor-pointer"
          >
            <Plus className="h-3.5 w-3.5 text-[#00D4B8]" />
            添加设备
          </button>
        </div>
      </div>

      {/* Device Grid */}
      {devices.length === 0 ? (
        <div className="uu-card flex flex-1 flex-col items-center justify-center rounded-2xl border-dashed p-8 text-center">
          <Laptop className="mb-3 h-10 w-10 text-slate-500" />
          <p className="text-sm font-medium text-slate-300">暂无常用设备</p>
          <p className="mt-1 max-w-md text-xs text-slate-500">
            点击右上角“添加设备”保存寝室台式机、Ubuntu 工控机或实验室工作站，下次一键直连；也可以直接使用上方“快速远控连接”。
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {devices.map((dev) => {
            const probe = probeMap[dev.id];
            const status = probe?.status ?? "checking";
            const isOnline = status === "online";
            const isOffline = status === "offline";

            return (
              <div
                key={dev.id}
                className={`uu-card group flex flex-col justify-between rounded-2xl p-4 transition hover:border-[#00D4B8]/40 ${
                  isOffline ? "opacity-80" : ""
                }`}
              >
                <div>
                  <div className="flex items-start justify-between gap-2">
                    <div className="flex min-w-0 items-center gap-3">
                      <div
                        className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-xl ${
                          isOffline
                            ? "bg-slate-500/15 text-slate-400"
                            : "bg-[#00D4B8]/12 text-[#00D4B8]"
                        }`}
                      >
                        <Monitor className="h-5 w-5" />
                      </div>
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="truncate text-sm font-semibold text-white">
                            {dev.name}
                          </span>
                          {isOnline ? (
                            <span className="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 px-2 py-0.5 text-[11px] font-medium text-emerald-400">
                              <span className="h-1.5 w-1.5 rounded-full bg-emerald-400" />
                              在线
                              {probe?.rttMs !== undefined ? ` · ${probe.rttMs}ms` : ""}
                              {probe?.monitorCount !== undefined
                                ? ` · ${probe.monitorCount}屏`
                                : ""}
                            </span>
                          ) : isOffline ? (
                            <span className="inline-flex items-center gap-1.5 rounded-full bg-slate-500/15 px-2 py-0.5 text-[11px] font-medium text-slate-400">
                              <span className="h-1.5 w-1.5 rounded-full bg-slate-400" />
                              离线
                            </span>
                          ) : (
                            <span className="inline-flex items-center gap-1.5 rounded-full bg-sky-500/15 px-2 py-0.5 text-[11px] font-medium text-sky-300">
                              <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-sky-400" />
                              检测中
                            </span>
                          )}
                        </div>
                        <p className="mt-0.5 truncate font-mono text-xs text-slate-400">
                          {dev.direct_addr || formatDeviceId(dev.device_id)}
                        </p>
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => handleDelete(dev.id)}
                      title="移除设备"
                      className={`shrink-0 rounded-lg p-1.5 text-slate-500 transition hover:bg-rose-500/15 hover:text-rose-400 cursor-pointer ${
                        compactMobile ? "opacity-100" : "opacity-0 group-hover:opacity-100"
                      }`}
                    >
                      <Trash2 className="h-4 w-4" />
                    </button>
                  </div>

                  <div className="mt-4 flex flex-wrap items-center gap-2 text-[11px] text-slate-400">
                    <span className="inline-flex items-center gap-1 rounded-md bg-white/5 px-2 py-0.5">
                      {dev.direct_addr ? (
                        <>
                          <Wifi className="h-3 w-3 text-[#00D4B8]" />
                          直连优先
                        </>
                      ) : (
                        <>
                          <Globe className="h-3 w-3 text-sky-400" />
                          Relay 转发
                        </>
                      )}
                    </span>
                    <span className="inline-flex items-center gap-1 rounded-md bg-white/5 px-2 py-0.5">
                      <SlidersHorizontal className="h-3 w-3 text-slate-400" />
                      {dev.preferred_preset === "weak_net"
                        ? "弱网省流"
                        : dev.preferred_preset === "balanced"
                          ? "均衡模式"
                          : "寝室高帧"}
                    </span>
                    {probe?.os && (
                      <span className="inline-flex items-center rounded-md bg-white/5 px-2 py-0.5 uppercase text-slate-300">
                        {probe.os}
                      </span>
                    )}
                  </div>
                </div>

                <button
                  type="button"
                  onClick={() => handleConnectDevice(dev)}
                  className="uu-btn-primary mt-4 flex w-full items-center justify-center gap-2 rounded-xl py-2.5 text-xs shadow-md shadow-[#00D4B8]/10 transition cursor-pointer"
                >
                  <Play className="h-3.5 w-3.5 fill-current" />
                  进入桌面
                </button>
              </div>
            );
          })}
        </div>
      )}

      {/* Software Update Card */}
      <UpdateCheckCard variant="dark" />

      {/* Add Device Modal */}
      {showAddModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm">
          <form
            onSubmit={handleAddDevice}
            className="uu-card w-full max-w-md rounded-2xl p-5 shadow-2xl"
          >
            <h3 className="text-base font-semibold text-white">添加常用设备</h3>
            <div className="mt-4 space-y-3 text-xs">
              <div>
                <label className="mb-1 block text-slate-400">设备备注名</label>
                <input
                  value={newName}
                  onChange={(e) => setNewName(e.target.value)}
                  className="w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2 text-sm text-white outline-none focus:border-[#00D4B8]"
                  required
                />
              </div>
              <div>
                <label className="mb-1 block text-slate-400">
                  直连地址 (IP:Port，局域网/Tailscale 推荐)
                </label>
                <input
                  value={newDirectAddr}
                  onChange={(e) => setNewDirectAddr(e.target.value)}
                  placeholder="192.168.1.25:19770"
                  className="w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2 font-mono text-sm text-white outline-none focus:border-[#00D4B8]"
                />
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="mb-1 block text-slate-400">设备 ID (可选)</label>
                  <input
                    value={newDeviceId}
                    onChange={(e) => setNewDeviceId(e.target.value)}
                    placeholder="9 位数字"
                    className="w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2 font-mono text-sm text-white outline-none focus:border-[#00D4B8]"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-slate-400">默认访问密码</label>
                  <input
                    value={newCode}
                    onChange={(e) => setNewCode(e.target.value)}
                    placeholder="临时或固定密码"
                    className="w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2 font-mono text-sm text-white outline-none focus:border-[#00D4B8]"
                  />
                </div>
              </div>
              <div>
                <label className="mb-1 block text-slate-400">中继服务器 (可选)</label>
                <input
                  value={newRelayUrl}
                  onChange={(e) => setNewRelayUrl(e.target.value)}
                  placeholder="ws://your-server:19780"
                  className="w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2 text-sm text-white outline-none focus:border-[#00D4B8]"
                />
              </div>
              <div>
                <label className="mb-1 block text-slate-400">默认画质挡位</label>
                <select
                  value={newPreset}
                  onChange={(e) => setNewPreset(e.target.value as StreamProfilePreset)}
                  className="w-full rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2 text-sm text-white outline-none focus:border-[#00D4B8]"
                >
                  <option value="dorm_lan">寝室直连（原生分辨率 · 高帧 · 30Mbps）</option>
                  <option value="balanced">均衡模式（1080P · 60fps · 6Mbps）</option>
                  <option value="weak_net">弱网省流（720P · 30fps · 1.5Mbps）</option>
                </select>
              </div>
            </div>
            <div className="mt-5 flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setShowAddModal(false)}
                className="rounded-xl border border-white/10 px-4 py-2 text-xs text-slate-300 hover:bg-white/5 cursor-pointer"
              >
                取消
              </button>
              <button
                type="submit"
                className="uu-btn-primary rounded-xl px-4 py-2 text-xs cursor-pointer"
              >
                保存设备
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
