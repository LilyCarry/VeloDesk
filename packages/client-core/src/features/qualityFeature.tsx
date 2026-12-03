import React, { useEffect, useState } from "react";
import { Sliders, Sparkles } from "lucide-react";
import {
  buildPresetConfig,
  codecForCompression,
  CompressionMode,
  defaultCompressionForCodec,
  StreamProfilePreset,
  VideoCodec,
} from "../lib/types";
import { FeaturePopoverProps, registerFeature } from "../registry/featureRegistry";
import { GlassPopover, SegmentTabs } from "../ui";

const PRESET_LABELS: Record<StreamProfilePreset, string> = {
  weak_net: "弱网",
  balanced: "均衡",
  dorm_lan: "高帧",
  custom: "自定义",
};

const COMPRESSION_OPTIONS: Array<{
  id: CompressionMode;
  label: string;
}> = [
  { id: "low_latency", label: "低延迟 H.264" },
  { id: "high_efficiency", label: "高效 HEVC 省流40%" },
  { id: "crisp_text", label: "锐利文字" },
  { id: "compat_mjpeg", label: "兼容 MJPEG" },
];

const QualityPopover: React.FC<FeaturePopoverProps> = ({ ctx, onClose }) => {
  const { activeMonitor: monitor, activeConfig: config, activePreset, availableEncoders } = ctx;

  const [customW, setCustomW] = useState(config.target_width);
  const [customH, setCustomH] = useState(config.target_height);
  const [customFps, setCustomFps] = useState(config.fps);
  const [customKbps, setCustomKbps] = useState(config.bitrate_kbps);
  const [customCodec, setCustomCodec] = useState<VideoCodec>(config.codec);
  const [customCompression, setCustomCompression] = useState<CompressionMode>(
    config.compression ?? defaultCompressionForCodec(config.codec),
  );
  const [customHdr, setCustomHdr] = useState(config.hdr);

  useEffect(() => {
    setCustomW(config.target_width);
    setCustomH(config.target_height);
    setCustomFps(config.fps);
    setCustomKbps(config.bitrate_kbps);
    setCustomCodec(config.codec);
    setCustomCompression(config.compression ?? defaultCompressionForCodec(config.codec));
    setCustomHdr(config.hdr);
  }, [config]);

  const hasHevc = availableEncoders.some((e) => e.includes("hevc") || e.includes("265"));
  const hasH264 = availableEncoders.some((e) => e.includes("h264") || e.includes("264"));
  const clientCaps = ctx.client?.getClientCapabilities() ?? { h264: true, hevc: false };

  const applyPreset = (p: StreamProfilePreset) => {
    if (p === "custom") return;
    let preferredCodec = config.codec;
    let preferredCompression = config.compression ?? defaultCompressionForCodec(config.codec);
    if (p === "weak_net" && hasHevc && clientCaps.hevc) {
      preferredCodec = "hevc";
      preferredCompression = "high_efficiency";
    } else if (p === "dorm_lan" && hasH264 && clientCaps.h264) {
      preferredCodec = "h264";
      preferredCompression = "low_latency";
    }
    const next = buildPresetConfig(monitor, p, preferredCodec, preferredCompression);
    next.window_id = config.window_id ?? null;
    ctx.changeConfig(next, p);
    ctx.showToast(`已切换画质挡位：${PRESET_LABELS[p]}`);
    onClose();
  };

  const applyCustom = () => {
    const nextHdr = customCompression === "compat_mjpeg" ? false : customHdr;
    const nextCodec: VideoCodec =
      nextHdr && customCodec !== "mjpeg" ? "hevc_hdr10" : customCodec;
    ctx.changeConfig(
      {
        monitor_id: monitor.id,
        target_width: customW - (customW % 2),
        target_height: customH - (customH % 2),
        fps: customFps,
        bitrate_kbps: customKbps,
        codec: nextCodec,
        compression: customCompression,
        hdr: nextHdr,
        window_id: config.window_id ?? null,
      },
      "custom",
    );
    ctx.showToast("已应用自定义画质参数");
    onClose();
  };

  return (
    <GlassPopover
      title="画质与编码参数"
      subtitle={`显示器 #${monitor.id + 1} (${monitor.width}x${monitor.height})`}
      onClose={onClose}
      widthClass="w-[360px] max-w-[92vw]"
    >
      <div className="space-y-3">
        <SegmentTabs
          value={activePreset}
          onChange={applyPreset}
          className="w-full justify-between"
          options={[
            { value: "weak_net", label: "弱网 720P" },
            { value: "balanced", label: "均衡 1080P" },
            { value: "dorm_lan", label: "寝室高帧" },
            { value: "custom", label: "自定义" },
          ]}
        />

        <div className="grid grid-cols-2 gap-2">
          <div>
            <label className="mb-1 block text-slate-400">目标宽度 (px)</label>
            <input
              type="number"
              min={320}
              max={7680}
              step={2}
              value={customW}
              onChange={(e) => setCustomW(Number(e.target.value) || 1280)}
              className="w-full rounded-lg border border-white/10 bg-[#0B0E14] px-2.5 py-1.5 font-mono text-white outline-none focus:border-[#00D4B8]"
            />
          </div>
          <div>
            <label className="mb-1 block text-slate-400">目标高度 (px)</label>
            <input
              type="number"
              min={240}
              max={4320}
              step={2}
              value={customH}
              onChange={(e) => setCustomH(Number(e.target.value) || 720)}
              className="w-full rounded-lg border border-white/10 bg-[#0B0E14] px-2.5 py-1.5 font-mono text-white outline-none focus:border-[#00D4B8]"
            />
          </div>
        </div>

        <div className="flex flex-wrap gap-1.5">
          {(
            [
              ["720P", 1280, 720],
              ["1080P", 1920, 1080],
              ["2K", 2560, 1440],
              ["原生", monitor.width, monitor.height],
            ] as const
          ).map(([tag, w, h]) => (
            <button
              key={tag}
              type="button"
              onClick={() => {
                setCustomW(w);
                setCustomH(h);
              }}
              className="rounded-lg border border-white/10 bg-white/5 px-2 py-0.5 text-[11px] text-slate-300 hover:border-[#00D4B8]/50 cursor-pointer"
            >
              {tag}
            </button>
          ))}
        </div>

        <div>
          <div className="mb-1 flex justify-between text-slate-400">
            <span>目标码率</span>
            <span className="font-mono text-[#00D4B8] tabular-nums">
              {(customKbps / 1000).toFixed(1)} Mbps ({customKbps} kbps)
            </span>
          </div>
          <input
            type="range"
            min={500}
            max={80000}
            step={500}
            value={customKbps}
            onChange={(e) => setCustomKbps(Number(e.target.value))}
            className="w-full accent-[#00D4B8]"
          />
        </div>

        <div className="grid grid-cols-2 gap-2">
          <div>
            <label className="mb-1 block text-slate-400">帧率 (FPS)</label>
            <select
              value={customFps}
              onChange={(e) => setCustomFps(Number(e.target.value))}
              className="w-full rounded-lg border border-white/10 bg-[#0B0E14] px-2.5 py-1.5 text-white outline-none"
            >
              {[15, 30, 60, 90, 120, 144].map((f) => (
                <option key={f} value={f}>
                  {f} FPS
                </option>
              ))}
            </select>
          </div>
          <div>
            <label className="mb-1 block text-slate-400">视频编码</label>
            <select
              value={customCodec}
              onChange={(e) => {
                const nextCodec = e.target.value as VideoCodec;
                setCustomCodec(nextCodec);
                setCustomCompression(defaultCompressionForCodec(nextCodec));
                if (nextCodec === "mjpeg") setCustomHdr(false);
              }}
              className="w-full rounded-lg border border-white/10 bg-[#0B0E14] px-2.5 py-1.5 text-white outline-none"
            >
              {hasH264 && <option value="h264">H.264 (硬件加速)</option>}
              {hasHevc && <option value="hevc">HEVC / H.265</option>}
              <option value="mjpeg">MJPEG (零依赖兼容)</option>
            </select>
          </div>
        </div>

        <div>
          <label className="mb-1 block text-slate-400">压缩模式</label>
          <div className="grid grid-cols-2 gap-1.5">
            {COMPRESSION_OPTIONS.map((opt) => {
              const active = customCompression === opt.id;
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
                  onClick={() => {
                    setCustomCompression(opt.id);
                    const nextHdr = opt.id === "compat_mjpeg" ? false : customHdr;
                    if (opt.id === "compat_mjpeg") setCustomHdr(false);
                    setCustomCodec(codecForCompression(opt.id, nextHdr));
                  }}
                  className={`rounded-lg border px-2.5 py-1.5 text-left text-[11px] font-medium transition cursor-pointer disabled:opacity-40 ${
                    active
                      ? "border-[#00D4B8]/60 bg-[#00D4B8]/20 text-[#00D4B8]"
                      : "border-white/10 bg-[#0B0E14] text-slate-300 hover:border-white/25"
                  }`}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </div>

        <label className="flex items-center justify-between rounded-xl border border-white/10 bg-[#0B0E14] px-3 py-2">
          <span className="flex items-center gap-1.5 text-slate-200">
            <Sparkles className="h-3.5 w-3.5 text-amber-400" />
            HDR 10-bit (HEVC PQ)
          </span>
          <input
            type="checkbox"
            checked={customHdr}
            disabled={!hasHevc}
            onChange={(e) => setCustomHdr(e.target.checked)}
          />
        </label>

        <div className="flex justify-end gap-2 pt-1">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-white/10 px-3 py-1.5 text-slate-300 hover:bg-white/5 cursor-pointer"
          >
            取消
          </button>
          <button
            type="button"
            onClick={applyCustom}
            className="uu-btn-primary rounded-lg px-3.5 py-1.5 cursor-pointer"
          >
            应用配置
          </button>
        </div>
      </div>
    </GlassPopover>
  );
};

export function registerQualityFeature(): void {
  registerFeature({
    id: "quality",
    label: (ctx) => `画质·${PRESET_LABELS[ctx.activePreset]}`,
    shortLabel: "画质",
    icon: Sliders,
    group: "quality",
    platforms: ["desktop", "android", "popout"],
    order: 10,
    isActive: (ctx) => ctx.openPopoverId === "quality",
    badge: (ctx) =>
      ctx.activeConfig.hdr ? "HDR" : `${ctx.activeConfig.fps}fps`,
    onClick: (ctx) => ctx.togglePopover("quality"),
    PopoverComponent: QualityPopover,
  });
}
