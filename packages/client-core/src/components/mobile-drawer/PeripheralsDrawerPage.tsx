import React, { useEffect, useState } from "react";
import { Activity, Command, Gamepad2, Keyboard, Mouse } from "lucide-react";
import { getFeatureById, RemoteSessionContext } from "../../registry/featureRegistry";
import { DrawerHeader, UuSwitch } from "./UuSwitch";

export interface PeripheralsDrawerPageProps {
  ctx: RemoteSessionContext;
  onBack: () => void;
}

export const PeripheralsDrawerPage: React.FC<PeripheralsDrawerPageProps> = ({
  ctx,
  onBack,
}) => {
  const [gamepadCount, setGamepadCount] = useState(0);

  useEffect(() => {
    const refreshPads = () => {
      try {
        const pads = navigator.getGamepads?.() ?? [];
        setGamepadCount(Array.from(pads).filter(Boolean).length);
      } catch {
        setGamepadCount(0);
      }
    };
    refreshPads();
    window.addEventListener("gamepadconnected", refreshPads);
    window.addEventListener("gamepaddisconnected", refreshPads);
    return () => {
      window.removeEventListener("gamepadconnected", refreshPads);
      window.removeEventListener("gamepaddisconnected", refreshPads);
    };
  }, []);

  const hardwareRows = [
    {
      label: "手柄",
      icon: Gamepad2,
      status: gamepadCount > 0 ? `已连接 (${gamepadCount})` : "无",
    },
    {
      label: "键盘",
      icon: Keyboard,
      status: ctx.openOverlays.keyboard ? "面板已打开" : "虚拟/外接就绪",
    },
    {
      label: "鼠标",
      icon: Mouse,
      status: ctx.mobileInputMode === "virtual_mouse" ? "虚拟鼠标" : "直点触控",
    },
  ];

  const handleToggleShortcutsBar = () => {
    const plugin = getFeatureById("shortcuts");
    if (plugin?.onClick) {
      plugin.onClick(ctx);
    } else {
      ctx.toggleOverlay("shortcuts");
    }
  };

  const handleToggleTelemetry = () => {
    const plugin = getFeatureById("telemetry");
    if (plugin?.onClick) {
      plugin.onClick(ctx);
    } else {
      ctx.toggleTelemetry();
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-1 flex-col">
      <DrawerHeader title="外设" onBack={onBack} />

      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto overscroll-contain px-4 py-3.5 pb-6">
        {/* Hardware Status Card (Ref 156) */}
        <div className="overflow-hidden rounded-2xl bg-[#32353B]">
          {hardwareRows.map((row, idx) => {
            const Icon = row.icon;
            return (
              <React.Fragment key={row.label}>
                {idx > 0 && <div className="mx-4 border-t border-white/8" />}
                <div className="flex items-center justify-between px-4 py-3.5">
                  <div className="flex items-center gap-3">
                    <Icon className="h-[18px] w-[18px] text-white/90" />
                    <span className="text-[14px] font-medium text-white">
                      {row.label}
                    </span>
                  </div>
                  <span className="text-[12px] text-[#9CA3AF]">
                    {row.status}
                  </span>
                </div>
              </React.Fragment>
            );
          })}
        </div>

        {/* Toggles Card (Ref 156 bottom + brief) */}
        <div className="overflow-hidden rounded-2xl bg-[#32353B]">
          <div className="flex items-center justify-between gap-3 px-4 py-3.5">
            <div className="min-w-0">
              <div className="flex items-center gap-2.5">
                <Command className="h-[18px] w-[18px] shrink-0 text-white/90" />
                <span className="text-[14px] font-medium text-white">
                  显示悬浮快捷键栏
                </span>
              </div>
              <p className="mt-1.5 text-[11px] leading-relaxed text-[#9CA3AF]">
                开启后可在屏幕底部快速触发常用组合键与宏序列。
              </p>
            </div>
            <UuSwitch
              checked={Boolean(ctx.openOverlays.shortcuts)}
              onChange={handleToggleShortcutsBar}
              ariaLabel="显示悬浮快捷键栏"
            />
          </div>

          <div className="mx-4 border-t border-white/8" />

          <div className="flex items-center justify-between gap-3 px-4 py-3.5">
            <div className="min-w-0">
              <div className="flex items-center gap-2.5">
                <Activity className="h-[18px] w-[18px] shrink-0 text-white/90" />
                <span className="text-[14px] font-medium text-white">
                  性能浮窗
                </span>
              </div>
              <p className="mt-1.5 text-[11px] leading-relaxed text-[#9CA3AF]">
                在左上角显示实时连接时长、帧率、码率与延迟信息。
              </p>
            </div>
            <UuSwitch
              checked={ctx.showTelemetry}
              onChange={handleToggleTelemetry}
              ariaLabel="性能浮窗"
            />
          </div>

          {ctx.showTelemetry && (
            <>
              <div className="mx-4 border-t border-white/8" />
              <div className="flex items-center justify-between gap-3 px-4 py-3">
                <span className="text-[12px] text-[#D1D5DB]">浮窗详细度</span>
                <div className="flex rounded-lg bg-[#222428] p-0.5 text-[11px]">
                  <button
                    type="button"
                    onClick={() => ctx.setTelemetryMode("detailed")}
                    className={`rounded-md px-2.5 py-1 font-medium cursor-pointer ${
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
                    className={`rounded-md px-2.5 py-1 font-medium cursor-pointer ${
                      ctx.telemetryMode === "compact"
                        ? "bg-[#3B82F6] text-white"
                        : "text-[#9CA3AF]"
                    }`}
                  >
                    精简
                  </button>
                </div>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
};
