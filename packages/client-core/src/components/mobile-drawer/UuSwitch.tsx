import React from "react";
import { ChevronLeft } from "lucide-react";

export type DrawerPage =
  | "main"
  | "display"
  | "security"
  | "peripherals"
  | "more"
  | "system_actions";

export interface UuSwitchProps {
  checked: boolean;
  onChange: (next: boolean) => void;
  ariaLabel: string;
}

export const UuSwitch: React.FC<UuSwitchProps> = ({
  checked,
  onChange,
  ariaLabel,
}) => (
  <button
    type="button"
    role="switch"
    aria-checked={checked}
    aria-label={ariaLabel}
    onClick={() => onChange(!checked)}
    className={`relative inline-flex h-[26px] w-[46px] shrink-0 items-center rounded-full p-0.5 transition-colors duration-200 cursor-pointer ${
      checked ? "bg-[#3B82F6]" : "bg-[#1C1E22] ring-1 ring-white/15"
    }`}
  >
    <span
      className={`h-[22px] w-[22px] rounded-full bg-white shadow-sm transition-transform duration-200 ${
        checked ? "translate-x-5" : "translate-x-0"
      }`}
    />
  </button>
);

export interface DrawerHeaderProps {
  title: string;
  onBack: () => void;
}

export const DrawerHeader: React.FC<DrawerHeaderProps> = ({ title, onBack }) => (
  <div className="flex shrink-0 items-center justify-between border-b border-white/8 px-3 py-3">
    <button
      type="button"
      onClick={onBack}
      aria-label="返回操作菜单"
      className="flex h-8 w-8 items-center justify-center rounded-full text-white active:bg-white/10 cursor-pointer"
    >
      <ChevronLeft className="h-5 w-5" />
    </button>
    <span className="text-[15px] font-semibold text-white">{title}</span>
    <div className="w-8" />
  </div>
);

export function formatTrafficMb(bytes: number): string {
  const mb = bytes / (1024 * 1024);
  return `${mb.toFixed(2)} MB`;
}
