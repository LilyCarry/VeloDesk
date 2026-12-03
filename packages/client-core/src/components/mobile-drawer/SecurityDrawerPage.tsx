import React from "react";
import { Clipboard, EyeOff, Lock, Unlock } from "lucide-react";
import { RemoteSessionContext } from "../../registry/featureRegistry";
import { DrawerHeader, UuSwitch } from "./UuSwitch";

export interface SecurityDrawerPageProps {
  ctx: RemoteSessionContext;
  onBack: () => void;
}

export const SecurityDrawerPage: React.FC<SecurityDrawerPageProps> = ({
  ctx,
  onBack,
}) => {
  return (
    <div className="flex h-full min-h-0 flex-1 flex-col">
      <DrawerHeader title="安全" onBack={onBack} />

      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto overscroll-contain px-4 py-3.5 pb-6">
        {/* Auto-unlock */}
        <div className="rounded-2xl bg-[#32353B] p-4">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <Unlock className="h-5 w-5 shrink-0 text-white" />
              <span className="text-[14px] font-medium text-white">
                自动解锁被控端
              </span>
            </div>
            <UuSwitch
              checked={ctx.privacy.auto_unlock_on_connect}
              onChange={(v) =>
                ctx.updatePrivacy({
                  ...ctx.privacy,
                  auto_unlock_on_connect: v,
                })
              }
              ariaLabel="自动解锁被控端"
            />
          </div>
          <p className="mt-2 text-[11px] leading-relaxed text-[#9CA3AF]">
            记住被控端登录凭据，连接后自动唤醒并解锁系统。
          </p>
        </div>

        {/* Local Encryption Note */}
        <p className="px-1 text-[11px] leading-relaxed text-[#9CA3AF]">
          VeloDesk 将仅在本地加密存储密码，不会上传你的密码信息。
        </p>

        {/* Auto-lock on Disconnect */}
        <div
          className={`rounded-2xl bg-[#32353B] p-4 ${
            !ctx.privacy.auto_lock_on_disconnect
              ? "border border-[#D97706]/75"
              : "border border-transparent"
          }`}
        >
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <Lock className="h-5 w-5 shrink-0 text-white" />
              <span className="text-[14px] font-medium text-white">
                远程结束后，被控端锁屏
              </span>
            </div>
            <UuSwitch
              checked={ctx.privacy.auto_lock_on_disconnect}
              onChange={(v) =>
                ctx.updatePrivacy({
                  ...ctx.privacy,
                  auto_lock_on_disconnect: v,
                })
              }
              ariaLabel="远程结束后被控端锁屏"
            />
          </div>
        </div>

        {/* Privacy Curtain (Black screen + block input) */}
        <div
          className={`rounded-2xl bg-[#32353B] p-4 ${
            !ctx.privacy.black_screen_block_input
              ? "border border-[#D97706]/75"
              : "border border-transparent"
          }`}
        >
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <EyeOff className="h-5 w-5 shrink-0 text-white" />
              <span className="text-[14px] font-medium text-white">
                被控端防窥模式（黑屏+禁键鼠）
              </span>
            </div>
            <UuSwitch
              checked={ctx.privacy.black_screen_block_input}
              onChange={(v) =>
                ctx.updatePrivacy({
                  ...ctx.privacy,
                  black_screen_block_input: v,
                })
              }
              ariaLabel="被控端防窥模式"
            />
          </div>
          <p className="mt-2 text-[11px] leading-relaxed text-[#9CA3AF]">
            开启后在被控端物理屏幕覆盖黑幕并禁止本地键鼠干扰，保护隐私安全。
          </p>
        </div>

        {/* Clipboard Sync */}
        <div className="rounded-2xl bg-[#32353B] p-4">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-2.5">
              <Clipboard className="h-5 w-5 shrink-0 text-white" />
              <span className="text-[14px] font-medium text-white">
                同步剪贴板
              </span>
            </div>
            <UuSwitch
              checked={ctx.autoSyncClipboard}
              onChange={(v) => {
                ctx.setAutoSyncClipboard(v);
                if (v) {
                  void ctx.syncClipboard();
                }
              }}
              ariaLabel="同步剪贴板"
            />
          </div>
          <p className="mt-2 text-[11px] leading-relaxed text-[#9CA3AF]">
            开启后可与被控端互相复制粘贴文字。
          </p>
        </div>
      </div>
    </div>
  );
};
