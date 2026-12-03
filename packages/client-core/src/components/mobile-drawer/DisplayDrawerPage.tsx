import React, { useEffect, useState } from "react";
import { ChevronRight, Monitor, Smartphone, Sparkles } from "lucide-react";
import {
  codecForCompression,
  CompressionMode,
  defaultCompressionForCodec,
  sanitizeStreamConfig,
  StreamProfilePreset,
  VideoCodec,
} from "../../lib/types";
import { RemoteSessionContext } from "../../registry/featureRegistry";
import { DrawerHeader, UuSwitch } from "./UuSwitch";

export interface DisplayDrawerPageProps {
  ctx: RemoteSessionContext;
  onBack: () => void;
  onSelectMonitor: (monitorId: number) => void;
}

type QualityModeTab = "preset" | "custom";

interface QualityPresetCard {
  id: string;
  label: string;
  sub: string;
  bitrateKbps: number;
  maxW: number | null;
  presetKey: StreamProfilePreset;
}

const QUALITY_PRESETS: QualityPresetCard[] = [
  {
    id: "auto",
    label: "自动",
    sub: "6M",
    bitrateKbps: 6000,
    maxW: 1920,
    presetKey: "balanced",
  },
  {
    id: "hd",
    label: "高清",
    sub: "8M",
    bitrateKbps: 8000,
    maxW: 1920,
    presetKey: "balanced",
  },
  {
    id: "uhd",
    label: "超清",
    sub: "14M",
    bitrateKbps: 14000,
    maxW: 2560,
    presetKey: "dorm_lan",
  },
  {
    id: "native",
    label: "原画",
    sub: "30M",
    bitrateKbps: 30000,
    maxW: null,
    presetKey: "dorm_lan",
  },
];

const FPS_OPTIONS = [30, 60, 90, 144] as const;
const ZOOM_OPTIONS = [
  { value: 1, label: "100% (推荐)" },
  { value: 1.25, label: "125%" },
  { value: 1.5, label: "150%" },
  { value: 2, label: "200%" },
];

const COMPRESSION_OPTIONS: Array<{
  id: CompressionMode;
  label: string;
  desc: string;
}> = [
  { id: "low_latency", label: "低延迟 H.264", desc: "ULL 极速编码" },
  { id: "high_efficiency", label: "高效 HEVC 省流40%", desc: "弱网/4G 首选" },
  { id: "crisp_text", label: "锐利文字", desc: "代码/文档清晰" },
  { id: "compat_mjpeg", label: "兼容 MJPEG", desc: "零依赖兜底" },
];

export const DisplayDrawerPage: React.FC<DisplayDrawerPageProps> = ({
  ctx,
  onBack,
  onSelectMonitor,
}) => {
  const { activeMonitor, activeConfig, availableEncoders } = ctx;

  const [qualityTab, setQualityTab] = useState<QualityModeTab>(
    ctx.activePreset === "custom" ? "custom" : "preset",
  );
  const [resExpanded, setResExpanded] = useState(false);
  const [zoomExpanded, setZoomExpanded] = useState(false);
  const [customResOpen, setCustomResOpen] = useState(false);

  const [customW, setCustomW] = useState(activeConfig.target_width);
  const [customH, setCustomH] = useState(activeConfig.target_height);
  const [customKbps, setCustomKbps] = useState(activeConfig.bitrate_kbps);
  const [customCodec, setCustomCodec] = useState<VideoCodec>(activeConfig.codec);
  const [customHdr, setCustomHdr] = useState(activeConfig.hdr);

  useEffect(() => {
    setCustomW(activeConfig.target_width);
    setCustomH(activeConfig.target_height);
    setCustomKbps(activeConfig.bitrate_kbps);
    setCustomCodec(activeConfig.codec);
    setCustomHdr(activeConfig.hdr);
  }, [
    activeConfig.target_width,
    activeConfig.target_height,
    activeConfig.bitrate_kbps,
    activeConfig.codec,
    activeConfig.hdr,
  ]);

  const hasHevc = availableEncoders.some(
    (e) => e.includes("hevc") || e.includes("265"),
  );
  const hasH264 = availableEncoders.some(
    (e) => e.includes("h264") || e.includes("264"),
  );
  const activeCompression: CompressionMode =
    activeConfig.compression ?? defaultCompressionForCodec(activeConfig.codec);

  const handleSelectCompression = (mode: CompressionMode) => {
    const hdr = mode === "compat_mjpeg" ? false : mode === "high_efficiency" ? activeConfig.hdr : false;
    const nextCodec = codecForCompression(mode, hdr);
    const next = sanitizeStreamConfig(
      {
        ...activeConfig,
        compression: mode,
        codec: nextCodec,
        hdr,
      },
      activeMonitor,
    );
    setCustomCodec(next.codec);
    setCustomHdr(next.hdr);
    ctx.changeConfig(next, ctx.activePreset);
    const meta = COMPRESSION_OPTIONS.find((c) => c.id === mode);
    ctx.showToast(`压缩模式已切换：${meta?.label ?? mode}`);
  };

  const handleSelectFps = (fps: number) => {
    const next = sanitizeStreamConfig(
      { ...activeConfig, fps },
      activeMonitor,
    );
    ctx.changeConfig(next, ctx.activePreset);
    ctx.showToast(`帧率已切换为 ${fps} 帧`);
  };

  const handleSelectPresetCard = (card: QualityPresetCard) => {
    const monW = activeMonitor.width;
    const monH = activeMonitor.height;
    const targetW =
      card.maxW !== null ? Math.min(monW, card.maxW) : monW;
    const targetH = Math.round((targetW * monH) / Math.max(1, monW));
    const next = sanitizeStreamConfig(
      {
        ...activeConfig,
        target_width: targetW,
        target_height: targetH,
        bitrate_kbps: card.bitrateKbps,
      },
      activeMonitor,
    );
    ctx.changeConfig(next, card.presetKey);
    setCustomKbps(next.bitrate_kbps);
    setCustomW(next.target_width);
    setCustomH(next.target_height);
    ctx.showToast(
      `画质已设为 ${card.label} (${card.sub} · ${next.target_width}x${next.target_height})`,
    );
  };

  const handleApplyCustomBitrate = (
    overrideKbps?: number,
    overrideCodec?: VideoCodec,
    overrideHdr?: boolean,
  ) => {
    const kbps = overrideKbps ?? customKbps;
    const codecInput = overrideCodec ?? customCodec;
    const hdr = overrideHdr ?? customHdr;
    const nextCodec: VideoCodec =
      hdr && codecInput !== "mjpeg" ? "hevc_hdr10" : codecInput;
    const nextCompression: CompressionMode =
      nextCodec === "mjpeg"
        ? "compat_mjpeg"
        : nextCodec === "hevc" || nextCodec === "hevc_hdr10"
          ? "high_efficiency"
          : activeCompression === "crisp_text"
            ? "crisp_text"
            : "low_latency";
    const next = sanitizeStreamConfig(
      {
        ...activeConfig,
        bitrate_kbps: kbps,
        codec: nextCodec,
        compression: nextCompression,
        hdr,
      },
      activeMonitor,
    );
    ctx.changeConfig(next, "custom");
  };

  const handleApplyResolution = (w: number, h: number, label: string) => {
    const next = sanitizeStreamConfig(
      {
        ...activeConfig,
        target_width: w,
        target_height: h,
      },
      activeMonitor,
    );
    ctx.changeConfig(next, ctx.activePreset);
    setCustomW(next.target_width);
    setCustomH(next.target_height);
    setCustomResOpen(false);
    setResExpanded(false);
    ctx.showToast(`分辨率已设为 ${label} (${next.target_width}×${next.target_height})`);
  };

  const activeBitrateKbps =
    qualityTab === "custom" ? customKbps : activeConfig.bitrate_kbps;
  const estMbPerMin = Math.round((activeBitrateKbps / 8 / 1024) * 60);

  const isNativeRes =
    activeConfig.target_width === activeMonitor.width &&
    activeConfig.target_height === activeMonitor.height;

  const activePresetCardId =
    qualityTab === "preset"
      ? activeConfig.bitrate_kbps >= 25000
        ? "native"
        : activeConfig.bitrate_kbps >= 12000
          ? "uhd"
          : activeConfig.bitrate_kbps >= 7500
            ? "hd"
            : "auto"
      : "";

  return (
    <div className="flex h-full min-h-0 flex-1 flex-col">
      <DrawerHeader title="显示" onBack={onBack} />

      <div className="min-h-0 flex-1 space-y-3.5 overflow-y-auto overscroll-contain px-4 py-3.5 pb-6 text-xs">
        {/* 帧率与画面 */}
        <div>
          <div className="mb-2 text-[12px] font-medium text-[#9CA3AF]">
            帧率与画面
          </div>

          {/* 4-option FPS segmented bar */}
          <div className="grid grid-cols-4 rounded-xl bg-[#2E3138] p-1">
            {FPS_OPTIONS.map((fps, idx) => {
              const active = activeConfig.fps === fps;
              return (
                <button
                  key={fps}
                  type="button"
                  onClick={() => handleSelectFps(fps)}
                  className={`relative flex flex-col items-center justify-center rounded-lg py-2.5 text-[13px] font-medium transition cursor-pointer ${
                    active
                      ? "bg-[#3B82F6] text-white"
                      : "text-[#D1D5DB] hover:text-white"
                  } ${
                    !active && idx > 0
                      ? "before:absolute before:left-0 before:top-2.5 before:bottom-2.5 before:w-px before:bg-white/10"
                      : ""
                  }`}
                >
                  <span>{fps} 帧</span>
                  {active && (
                    <span className="mt-1 h-0.5 w-3 rounded-full bg-white" />
                  )}
                </button>
              );
            })}
          </div>

          {/* Quality Mode & Presets / Custom Bitrate */}
          <div className="mt-2.5 overflow-hidden rounded-2xl bg-[#32353B]">
            <div className="grid grid-cols-2 bg-[#2B2E35] p-1">
              <button
                type="button"
                onClick={() => setQualityTab("preset")}
                className={`flex flex-col items-center justify-center rounded-xl py-2.5 text-[13px] font-medium transition cursor-pointer ${
                  qualityTab === "preset"
                    ? "bg-[#3B82F6] text-white"
                    : "text-[#D1D5DB]"
                }`}
              >
                <span>预设画质</span>
                {qualityTab === "preset" && (
                  <span className="mt-1 h-0.5 w-3 rounded-full bg-white" />
                )}
              </button>
              <button
                type="button"
                onClick={() => setQualityTab("custom")}
                className={`flex flex-col items-center justify-center rounded-xl py-2.5 text-[13px] font-medium transition cursor-pointer ${
                  qualityTab === "custom"
                    ? "bg-[#3B82F6] text-white"
                    : "text-[#D1D5DB]"
                }`}
              >
                <span>自定义码率</span>
                {qualityTab === "custom" && (
                  <span className="mt-1 h-0.5 w-3 rounded-full bg-white" />
                )}
              </button>
            </div>

            {qualityTab === "preset" ? (
              <div className="grid grid-cols-4 gap-1 p-1.5">
                {QUALITY_PRESETS.map((card) => {
                  const active = activePresetCardId === card.id;
                  return (
                    <button
                      key={card.id}
                      type="button"
                      onClick={() => handleSelectPresetCard(card)}
                      className={`flex flex-col items-center justify-center rounded-xl py-2.5 transition cursor-pointer ${
                        active
                          ? "bg-[#3B82F6] text-white"
                          : "bg-transparent text-[#E5E7EB] hover:bg-white/5"
                      }`}
                    >
                      <span className="text-[13px] font-medium">
                        {card.label}
                      </span>
                      <span
                        className={`mt-0.5 font-mono text-[11px] ${
                          active ? "text-white/90" : "text-[#9CA3AF]"
                        }`}
                      >
                        {card.sub}
                      </span>
                      {active && (
                        <span className="mt-1 h-0.5 w-3 rounded-full bg-white" />
                      )}
                    </button>
                  );
                })}
              </div>
            ) : (
              <div className="space-y-3 p-3.5">
                <div>
                  <div className="mb-1.5 flex items-center justify-between text-[11px]">
                    <span className="text-[#9CA3AF]">码率调节 (0.5 - 80 Mbps)</span>
                    <span className="font-mono text-[#3B82F6] font-semibold">
                      {(customKbps / 1000).toFixed(1)} Mbps
                    </span>
                  </div>
                  <input
                    type="range"
                    min={500}
                    max={80000}
                    step={500}
                    value={customKbps}
                    onChange={(e) => setCustomKbps(Number(e.target.value))}
                    onPointerUp={() => handleApplyCustomBitrate(customKbps)}
                    onTouchEnd={() => handleApplyCustomBitrate(customKbps)}
                    className="w-full accent-[#3B82F6]"
                  />
                </div>

                <div>
                  <div className="mb-1.5 text-[11px] text-[#9CA3AF]">
                    视频编码器
                  </div>
                  <div className="grid grid-cols-3 gap-1.5">
                    <button
                      type="button"
                      disabled={!hasH264 && availableEncoders.length > 0}
                      onClick={() => {
                        setCustomCodec("h264");
                        handleApplyCustomBitrate(undefined, "h264", customHdr);
                      }}
                      className={`rounded-xl py-2 text-[11px] font-medium cursor-pointer disabled:opacity-40 ${
                        customCodec === "h264"
                          ? "bg-[#3B82F6] text-white"
                          : "bg-[#222428] text-[#D1D5DB]"
                      }`}
                    >
                      H.264 硬解
                    </button>
                    <button
                      type="button"
                      disabled={!hasHevc}
                      onClick={() => {
                        setCustomCodec("hevc");
                        handleApplyCustomBitrate(undefined, "hevc", customHdr);
                      }}
                      className={`rounded-xl py-2 text-[11px] font-medium cursor-pointer disabled:opacity-40 ${
                        customCodec === "hevc" || customCodec === "hevc_hdr10"
                          ? "bg-[#3B82F6] text-white"
                          : "bg-[#222428] text-[#D1D5DB]"
                      }`}
                    >
                      HEVC
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setCustomCodec("mjpeg");
                        setCustomHdr(false);
                        handleApplyCustomBitrate(undefined, "mjpeg", false);
                      }}
                      className={`rounded-xl py-2 text-[11px] font-medium cursor-pointer ${
                        customCodec === "mjpeg"
                          ? "bg-[#3B82F6] text-white"
                          : "bg-[#222428] text-[#D1D5DB]"
                      }`}
                    >
                      MJPEG
                    </button>
                  </div>
                </div>

                <div className="flex items-center justify-between pt-0.5">
                  <span className="flex items-center gap-1.5 text-[12px] text-white">
                    <Sparkles className="h-3.5 w-3.5 text-amber-400" />
                    HDR 10-bit
                  </span>
                  <UuSwitch
                    checked={customHdr}
                    onChange={(v) => {
                      const nextHdr = hasHevc ? v : false;
                      setCustomHdr(nextHdr);
                      if (nextHdr && customCodec === "mjpeg") {
                        setCustomCodec("hevc");
                        handleApplyCustomBitrate(undefined, "hevc", true);
                      } else {
                        handleApplyCustomBitrate(undefined, customCodec, nextHdr);
                      }
                    }}
                    ariaLabel="HDR 10-bit"
                  />
                </div>
              </div>
            )}
          </div>

          <p className="mt-2 px-0.5 text-[11px] text-[#9CA3AF] tabular-nums">
            使用流量时，预估消耗：{estMbPerMin} MB/分钟
          </p>

          {/* 4 Smart Compression Modes */}
          <div className="mt-3 rounded-2xl bg-[#32353B] p-3">
            <div className="mb-2 flex items-center justify-between text-[11px]">
              <span className="font-medium text-[#D1D5DB]">压缩模式</span>
              <span className="font-mono text-[#9CA3AF]">
                {activeConfig.codec.toUpperCase()}
              </span>
            </div>
            <div className="grid grid-cols-2 gap-1.5">
              {COMPRESSION_OPTIONS.map((opt) => {
                const active = activeCompression === opt.id;
                const disabled =
                  (opt.id === "high_efficiency" && !hasHevc) ||
                  ((opt.id === "low_latency" || opt.id === "crisp_text") &&
                    !hasH264 &&
                    availableEncoders.length > 0);
                return (
                  <button
                    key={opt.id}
                    type="button"
                    disabled={disabled}
                    onClick={() => handleSelectCompression(opt.id)}
                    className={`flex flex-col items-start rounded-xl px-3 py-2 text-left transition cursor-pointer disabled:opacity-40 ${
                      active
                        ? "bg-[#3B82F6] text-white"
                        : "bg-[#24272D] text-[#D1D5DB] hover:bg-white/10"
                    }`}
                  >
                    <span className="text-[12px] font-medium">{opt.label}</span>
                    <span
                      className={`mt-0.5 text-[10px] ${
                        active ? "text-white/85" : "text-[#9CA3AF]"
                      }`}
                    >
                      {opt.desc}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>
        </div>

        {/* 多显示屏管理 */}
        <div>
          <div className="mb-2 flex items-center justify-between text-[12px] text-[#9CA3AF]">
            <span className="font-medium">多显示屏管理</span>
            <span className="text-[11px]">右栏上下滑快速切屏</span>
          </div>

          <div className="space-y-2.5">
            {ctx.monitors.map((m) => {
              const selected = m.id === activeMonitor.id;
              return (
                <div
                  key={m.id}
                  className="overflow-hidden rounded-2xl bg-[#32353B]"
                >
                  <button
                    type="button"
                    onClick={() => {
                      if (!selected) {
                        onSelectMonitor(m.id);
                      }
                    }}
                    className="flex w-full items-center gap-3 px-4 py-3.5 text-left cursor-pointer"
                  >
                    <span
                      className={`flex h-4 w-4 shrink-0 items-center justify-center rounded-full ${
                        selected
                          ? "bg-[#3B82F6] ring-2 ring-[#3B82F6]/30"
                          : "bg-[#222428] ring-1 ring-white/20"
                      }`}
                    >
                      {selected && (
                        <span className="h-1.5 w-1.5 rounded-full bg-white" />
                      )}
                    </span>
                    <Monitor className="h-4 w-4 shrink-0 text-white/80" />
                    <span className="truncate text-[13px] font-medium text-white">
                      显示屏 {m.id + 1}
                      {m.name ? ` (${m.name})` : ""}
                    </span>
                  </button>

                  {selected && (
                    <div className="border-t border-white/8 bg-[#2E3137]">
                      {/* 分辨率 Row */}
                      <button
                        type="button"
                        onClick={() => setResExpanded((v) => !v)}
                        className="flex w-full items-center justify-between px-4 py-3 text-left transition active:bg-white/5 cursor-pointer"
                      >
                        <span className="text-[13px] text-white">分辨率</span>
                        <span className="flex items-center gap-1 text-[12px] text-[#D1D5DB]">
                          <span className="font-mono tabular-nums">
                            {isNativeRes
                              ? `跟随被控端 (${activeConfig.target_width} × ${activeConfig.target_height})`
                              : `${activeConfig.target_width} × ${activeConfig.target_height}`}
                          </span>
                          <ChevronRight
                            className={`h-4 w-4 text-[#9CA3AF] transition-transform ${
                              resExpanded ? "rotate-90" : ""
                            }`}
                          />
                        </span>
                      </button>

                      {resExpanded && (
                        <div className="space-y-2 border-t border-white/5 bg-[#25282E] px-4 py-2.5">
                          <div className="flex flex-wrap gap-1.5">
                            {(
                              [
                                ["原生", activeMonitor.width, activeMonitor.height],
                                ["2K", 2560, 1440],
                                ["1080P", 1920, 1080],
                                ["720P", 1280, 720],
                              ] as const
                            ).map(([tag, w, h]) => (
                              <button
                                key={tag}
                                type="button"
                                onClick={() => handleApplyResolution(w, h, tag)}
                                className={`rounded-lg px-2.5 py-1 text-[11px] font-medium cursor-pointer ${
                                  activeConfig.target_width === w &&
                                  activeConfig.target_height === h
                                    ? "bg-[#3B82F6] text-white"
                                    : "bg-[#32353B] text-[#D1D5DB]"
                                }`}
                              >
                                {tag}
                              </button>
                            ))}
                            <button
                              type="button"
                              onClick={() => setCustomResOpen((v) => !v)}
                              className={`rounded-lg px-2.5 py-1 text-[11px] font-medium cursor-pointer ${
                                customResOpen
                                  ? "bg-[#3B82F6] text-white"
                                  : "bg-[#32353B] text-[#D1D5DB]"
                              }`}
                            >
                              自定义宽高
                            </button>
                          </div>

                          {customResOpen && (
                            <div className="flex items-center gap-1.5 pt-1">
                              <input
                                type="number"
                                min={320}
                                max={7680}
                                step={2}
                                value={customW}
                                onChange={(e) =>
                                  setCustomW(Number(e.target.value) || 1280)
                                }
                                className="w-20 rounded-lg bg-[#1A1C21] px-2 py-1 font-mono text-xs text-white outline-none ring-1 ring-white/15 focus:ring-[#3B82F6]"
                              />
                              <span className="text-[#9CA3AF]">×</span>
                              <input
                                type="number"
                                min={240}
                                max={4320}
                                step={2}
                                value={customH}
                                onChange={(e) =>
                                  setCustomH(Number(e.target.value) || 720)
                                }
                                className="w-20 rounded-lg bg-[#1A1C21] px-2 py-1 font-mono text-xs text-white outline-none ring-1 ring-white/15 focus:ring-[#3B82F6]"
                              />
                              <button
                                type="button"
                                onClick={() =>
                                  handleApplyResolution(customW, customH, "自定义")
                                }
                                className="ml-auto rounded-lg bg-[#3B82F6] px-2.5 py-1 text-[11px] font-medium text-white cursor-pointer"
                              >
                                应用
                              </button>
                            </div>
                          )}
                        </div>
                      )}

                      <div className="mx-4 border-t border-white/8" />

                      {/* 缩放 Row */}
                      <button
                        type="button"
                        onClick={() => setZoomExpanded((v) => !v)}
                        className="flex w-full items-center justify-between px-4 py-3 text-left transition active:bg-white/5 cursor-pointer"
                      >
                        <span className="text-[13px] text-white">缩放</span>
                        <span className="flex items-center gap-1 text-[12px] text-[#D1D5DB]">
                          <span>
                            {Math.round(ctx.viewportZoom * 100)}%
                            {ctx.viewportZoom === 1 ? " (推荐)" : ""}
                          </span>
                          <ChevronRight
                            className={`h-4 w-4 text-[#9CA3AF] transition-transform ${
                              zoomExpanded ? "rotate-90" : ""
                            }`}
                          />
                        </span>
                      </button>

                      {zoomExpanded && (
                        <div className="flex flex-wrap gap-1.5 border-t border-white/5 bg-[#25282E] px-4 py-2.5">
                          {ZOOM_OPTIONS.map((opt) => (
                            <button
                              key={opt.value}
                              type="button"
                              onClick={() => {
                                ctx.setViewportZoom(opt.value);
                                setZoomExpanded(false);
                                ctx.showToast(`画面缩放已设为 ${opt.label}`);
                              }}
                              className={`rounded-lg px-2.5 py-1 text-[11px] font-medium cursor-pointer ${
                                ctx.viewportZoom === opt.value
                                  ? "bg-[#3B82F6] text-white"
                                  : "bg-[#32353B] text-[#D1D5DB]"
                              }`}
                            >
                              {opt.label}
                            </button>
                          ))}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </div>

        {/* 自适应防遮挡 Bottom Card (Ref 157) */}
        <div className="rounded-2xl bg-[#32353B] p-4">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <Smartphone className="h-5 w-5 shrink-0 text-white" />
              <span className="text-[14px] font-medium text-white">
                自适应防遮挡
              </span>
            </div>
            <UuSwitch
              checked={ctx.antiCutout}
              onChange={(v) => {
                ctx.setAntiCutout(v);
                ctx.showToast(
                  v ? "已开启自适应防遮挡（避开挖孔/刘海区域）" : "已关闭自适应防遮挡",
                );
              }}
              ariaLabel="自适应防遮挡"
            />
          </div>
          <p className="mt-2 text-[11px] leading-relaxed text-[#9CA3AF]">
            开启后，跟随当前显示屏分辨率的画面将会避开摄像头等遮挡区域。
          </p>
        </div>
      </div>
    </div>
  );
};
