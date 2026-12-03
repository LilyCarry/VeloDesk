import React from "react";
import { EyeOff, Lock, Shield, Unlock } from "lucide-react";
import {
  FeaturePopoverProps,
  registerFeature,
} from "../registry/featureRegistry";
import { GlassPopover, ToggleRow } from "../ui";

const PrivacyPopover: React.FC<FeaturePopoverProps> = ({ ctx, onClose }) => {
  const { privacy } = ctx;

  return (
    <GlassPopover
      title="远控隐私防护开关"
      subtitle="实时同步至被控端守护进程"
      onClose={onClose}
      widthClass="w-[330px] max-w-[92vw]"
    >
      <div className="space-y-2">
        <ToggleRow
          icon={EyeOff}
          label="被控黑屏与禁本地键鼠"
          description="物理屏幕覆盖防窥黑幕，禁止本地键鼠干扰"
          checked={privacy.black_screen_block_input}
          onChange={(v) =>
            ctx.updatePrivacy({ ...privacy, black_screen_block_input: v })
          }
        />
        <ToggleRow
          icon={Lock}
          label="断开控制后自动锁屏"
          description="所有远控端断开或掉线后自动锁定主机"
          checked={privacy.auto_lock_on_disconnect}
          onChange={(v) =>
            ctx.updatePrivacy({ ...privacy, auto_lock_on_disconnect: v })
          }
        />
        <ToggleRow
          icon={Unlock}
          label="连入时自动唤醒解锁"
          description="使用本机安全存储凭据自动唤醒桌面"
          checked={privacy.auto_unlock_on_connect}
          onChange={(v) =>
            ctx.updatePrivacy({ ...privacy, auto_unlock_on_connect: v })
          }
        />
      </div>
    </GlassPopover>
  );
};

export function registerPrivacyFeature(): void {
  registerFeature({
    id: "privacy",
    label: "隐私防护",
    shortLabel: "隐私",
    icon: Shield,
    group: "security",
    platforms: ["desktop", "android", "popout"],
    order: 70,
    isActive: (ctx) => ctx.activeCurtain || ctx.openPopoverId === "privacy",
    badge: (ctx) => (ctx.activeCurtain ? "黑幕" : null),
    onClick: (ctx) => ctx.togglePopover("privacy"),
    PopoverComponent: PrivacyPopover,
  });
}
