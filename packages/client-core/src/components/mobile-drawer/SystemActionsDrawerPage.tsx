import React, { useState } from "react";
import { Lock, MonitorCog, Power, RotateCcw } from "lucide-react";
import { SystemActionKind } from "../../lib/types";
import { RemoteSessionContext } from "../../registry/featureRegistry";
import { DrawerHeader } from "./UuSwitch";

export interface SystemActionsDrawerPageProps {
  ctx: RemoteSessionContext;
  onBack: () => void;
  onCloseDrawer: () => void;
}

export const SystemActionsDrawerPage: React.FC<SystemActionsDrawerPageProps> = ({
  ctx,
  onBack,
  onCloseDrawer,
}) => {
  const [pendingConfirm, setPendingConfirm] = useState<"reboot" | "shutdown" | null>(
    null,
  );

  const dispatchAction = (action: SystemActionKind, label: string) => {
    if (ctx.viewOnly) {
      ctx.showToast("当前为仅观看模式，已禁止发送系统快捷操作");
      return;
    }
    ctx.client?.sendSystemAction(action);
    ctx.showToast(`已发送系统指令：${label}`);
    setPendingConfirm(null);
    onCloseDrawer();
  };

  return (
    <div className="flex h-full min-h-0 flex-1 flex-col">
      <DrawerHeader title="系统快捷操作" onBack={onBack} />

      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto overscroll-contain px-4 py-3.5 pb-6">
        {/* Merged Card: 锁定桌面 / 重启电脑 / 关机 (Ref 154) */}
        <div className="overflow-hidden rounded-2xl bg-[#32353B]">
          {/* 锁定桌面 */}
          <button
            type="button"
            onClick={() => dispatchAction("lock_desktop", "锁定桌面")}
            className="flex w-full items-center gap-3 px-4 py-3.5 text-left transition active:bg-white/5 cursor-pointer"
          >
            <Lock className="h-[18px] w-[18px] shrink-0 text-white/90" />
            <span className="text-[14px] font-medium text-white">锁定桌面</span>
          </button>

          <div className="mx-4 border-t border-white/8" />

          {/* 重启电脑 (Requires inline 2nd confirmation click) */}
          <div className="flex items-center justify-between gap-2 px-4 py-3.5">
            <button
              type="button"
              onClick={() =>
                setPendingConfirm((prev) => (prev === "reboot" ? null : "reboot"))
              }
              className="flex flex-1 items-center gap-3 text-left transition active:opacity-80 cursor-pointer"
            >
              <RotateCcw className="h-[18px] w-[18px] shrink-0 text-white/90" />
              <span className="text-[14px] font-medium text-white">
                重启电脑
              </span>
            </button>

            {pendingConfirm === "reboot" && (
              <div className="flex shrink-0 items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => setPendingConfirm(null)}
                  className="rounded-lg bg-white/10 px-2.5 py-1 text-[11px] text-[#D1D5DB] cursor-pointer"
                >
                  取消
                </button>
                <button
                  type="button"
                  onClick={() => dispatchAction("reboot", "重启电脑")}
                  className="rounded-lg bg-amber-500 px-2.5 py-1 text-[11px] font-semibold text-black cursor-pointer"
                >
                  确认重启
                </button>
              </div>
            )}
          </div>

          <div className="mx-4 border-t border-white/8" />

          {/* 关机 (Requires inline 2nd confirmation click) */}
          <div className="flex items-center justify-between gap-2 px-4 py-3.5">
            <button
              type="button"
              onClick={() =>
                setPendingConfirm((prev) =>
                  prev === "shutdown" ? null : "shutdown",
                )
              }
              className="flex flex-1 items-center gap-3 text-left transition active:opacity-80 cursor-pointer"
            >
              <Power className="h-[18px] w-[18px] shrink-0 text-white/90" />
              <span className="text-[14px] font-medium text-white">关机</span>
            </button>

            {pendingConfirm === "shutdown" && (
              <div className="flex shrink-0 items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => setPendingConfirm(null)}
                  className="rounded-lg bg-white/10 px-2.5 py-1 text-[11px] text-[#D1D5DB] cursor-pointer"
                >
                  取消
                </button>
                <button
                  type="button"
                  onClick={() => dispatchAction("shutdown", "关机")}
                  className="rounded-lg bg-rose-500 px-2.5 py-1 text-[11px] font-semibold text-white cursor-pointer"
                >
                  确认关机
                </button>
              </div>
            )}
          </div>
        </div>

        {/* Separate Card: 任务管理器 (Ref 154) */}
        <button
          type="button"
          onClick={() => dispatchAction("task_manager", "任务管理器")}
          className="flex w-full items-center gap-3 rounded-2xl bg-[#32353B] px-4 py-3.5 text-left transition active:bg-white/5 cursor-pointer"
        >
          <MonitorCog className="h-[18px] w-[18px] shrink-0 text-white/90" />
          <span className="text-[14px] font-medium text-white">任务管理器</span>
        </button>
      </div>
    </div>
  );
};
