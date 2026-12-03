import React, { useState } from "react";
import {
  AppWindow,
  ChevronRight,
  Cpu,
  EyeOff,
  Globe,
  SquareTerminal,
} from "lucide-react";
import { getFeatureById, RemoteSessionContext } from "../../registry/featureRegistry";
import { DrawerHeader, UuSwitch } from "./UuSwitch";

export interface MoreDrawerPageProps {
  ctx: RemoteSessionContext;
  onBack: () => void;
  onCloseDrawer: () => void;
}

export const MoreDrawerPage: React.FC<MoreDrawerPageProps> = ({
  ctx,
  onBack,
  onCloseDrawer,
}) => {
  const [netExpanded, setNetExpanded] = useState(false);

  const webcodecsAvailable = typeof VideoDecoder !== "undefined";
  const transportLabel = ctx.wsUrl.includes("/ws/client/")
    ? "WS Relay 中继"
    : "WS LAN 直连";

  const invokeAndClose = (featureId: string) => {
    const plugin = getFeatureById(featureId);
    if (!plugin) return;
    plugin.onClick?.(ctx);
    onCloseDrawer();
  };

  return (
    <div className="flex h-full min-h-0 flex-1 flex-col">
      <DrawerHeader title="更多" onBack={onBack} />

      <div className="min-h-0 flex-1 space-y-2.5 overflow-y-auto overscroll-contain px-4 py-3.5 pb-6 text-xs">
        {/* 网络状态 (实时 X ms) */}
        <div className="overflow-hidden rounded-2xl bg-[#32353B]">
          <button
            type="button"
            onClick={() => {
              ctx.client?.sendPingNow();
              setNetExpanded((v) => !v);
            }}
            className="flex w-full items-center justify-between px-4 py-3.5 text-left active:bg-white/5 cursor-pointer"
          >
            <span className="flex items-center gap-3">
              <Globe className="h-[18px] w-[18px] text-white/90" />
              <span className="text-[14px] font-medium text-white">
                网络状态
              </span>
            </span>
            <span className="flex items-center gap-1 font-mono text-[12px] text-[#D1D5DB] tabular-nums">
              <span>实时 {ctx.rttMs !== null ? `${ctx.rttMs} ms` : "-- ms"}</span>
              <ChevronRight
                className={`h-4 w-4 text-[#9CA3AF] transition-transform ${
                  netExpanded ? "rotate-90" : ""
                }`}
              />
            </span>
          </button>

          {netExpanded && (
            <div className="space-y-1.5 border-t border-white/8 bg-[#2A2D33] px-4 py-3 text-[11px] text-[#D1D5DB]">
              <div className="flex justify-between">
                <span className="text-[#9CA3AF]">传输模式</span>
                <span>{transportLabel}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#9CA3AF]">网络抖动 (Jitter)</span>
                <span className="font-mono tabular-nums">
                  {ctx.jitterMs !== null ? `±${ctx.jitterMs} ms` : "--"}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#9CA3AF]">实时码率</span>
                <span className="font-mono tabular-nums">
                  {ctx.telemetry
                    ? `${(ctx.telemetry.actual_kbps / 1000).toFixed(2)} Mbps`
                    : "--"}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#9CA3AF]">编码耗时</span>
                <span className="font-mono tabular-nums">
                  {ctx.telemetry ? `${ctx.telemetry.encode_ms.toFixed(1)} ms` : "--"}
                </span>
              </div>
              <div className="flex justify-between items-center pt-1">
                <span className="text-[#9CA3AF]">左上角性能浮窗</span>
                <div className="flex rounded-lg bg-[#222428] p-0.5 text-[10px]">
                  <button
                    type="button"
                    onClick={() => ctx.setTelemetryMode("detailed")}
                    className={`rounded px-2 py-0.5 cursor-pointer ${
                      ctx.telemetryMode === "detailed"
                        ? "bg-[#3B82F6] text-white"
                        : "text-[#9CA3AF]"
                    }`}
                  >
                    详细
                  </button>
                  <button
                    type="button"
                    onClick={() => ctx.setTelemetryMode("compact")}
                    className={`rounded px-2 py-0.5 cursor-pointer ${
                      ctx.telemetryMode === "compact"
                        ? "bg-[#3B82F6] text-white"
                        : "text-[#9CA3AF]"
                    }`}
                  >
                    精简
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>

        {/* 远程终端 > */}
        <button
          type="button"
          onClick={() => invokeAndClose("terminal")}
          className="flex w-full items-center justify-between rounded-2xl bg-[#32353B] px-4 py-3.5 text-left active:bg-white/5 cursor-pointer"
        >
          <span className="flex items-center gap-3">
            <SquareTerminal className="h-[18px] w-[18px] text-white/90" />
            <span className="text-[14px] font-medium text-white">远程终端</span>
          </span>
          <ChevronRight className="h-4 w-4 text-[#9CA3AF]" />
        </button>

        {/* 单应用隔离 > */}
        <button
          type="button"
          onClick={() => invokeAndClose("app_isolate")}
          className="flex w-full items-center justify-between rounded-2xl bg-[#32353B] px-4 py-3.5 text-left active:bg-white/5 cursor-pointer"
        >
          <span className="flex items-center gap-3">
            <AppWindow className="h-[18px] w-[18px] text-white/90" />
            <span className="text-[14px] font-medium text-white">
              单应用隔离
            </span>
          </span>
          <span className="flex items-center gap-1.5 text-[12px] text-[#9CA3AF]">
            {ctx.isolationStatus?.active_window_id && (
              <span className="rounded bg-[#3B82F6]/25 px-1.5 py-0.5 text-[10px] text-[#3B82F6]">
                已开启
              </span>
            )}
            <ChevronRight className="h-4 w-4" />
          </span>
        </button>

        {/* 自动隐藏右侧工具栏 Toggle */}
        <div className="rounded-2xl bg-[#32353B] p-4">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <EyeOff className="h-[18px] w-[18px] shrink-0 text-white/90" />
              <span className="text-[14px] font-medium text-white">
                自动隐藏右侧工具栏
              </span>
            </div>
            <UuSwitch
              checked={ctx.autoHideRail}
              onChange={(v) => {
                ctx.setAutoHideRail(v);
                ctx.showToast(
                  v ? "已开启自动隐藏右侧工具栏" : "已固定显示右侧工具栏",
                );
              }}
              ariaLabel="自动隐藏右侧工具栏"
            />
          </div>
          <p className="mt-1.5 text-[11px] leading-relaxed text-[#9CA3AF]">
            开启后工具栏将在空闲时自动贴边收起，轻触右边缘即可唤出。
          </p>
        </div>

        {/* Live Encoder / Decoder Info */}
        <div className="rounded-2xl bg-[#32353B] p-4 space-y-2">
          <div className="flex items-center gap-2 text-[13px] font-medium text-white">
            <Cpu className="h-4 w-4 text-[#3B82F6]" />
            <span>编码器 / 解码器</span>
          </div>
          <div className="space-y-1 font-mono text-[11px] text-[#D1D5DB]">
            <div className="flex justify-between gap-2">
              <span className="text-[#9CA3AF]">编码器</span>
              <span className="truncate">
                {ctx.telemetry?.encoder_name || ctx.availableEncoders[0] || "--"}
              </span>
            </div>
            <div className="flex justify-between gap-2">
              <span className="text-[#9CA3AF]">解码器</span>
              <span>
                {webcodecsAvailable ? "WebCodecs 硬解" : "Canvas MJPEG"}
              </span>
            </div>
            <div className="flex justify-between gap-2">
              <span className="text-[#9CA3AF]">当前流规格</span>
              <span className="tabular-nums">
                {ctx.activeConfig.target_width}×{ctx.activeConfig.target_height} @{" "}
                {ctx.activeConfig.fps}fps ({ctx.activeConfig.codec.toUpperCase()})
              </span>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};
