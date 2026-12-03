import React from "react";

export type PillAccent = "cyan" | "amber" | "rose" | "slate";

export interface ActionPillButtonProps {
  icon?: React.ComponentType<{ className?: string }>;
  label?: string;
  active?: boolean;
  accent?: PillAccent;
  badge?: string | null;
  title?: string;
  disabled?: boolean;
  size?: "sm" | "md" | "tile";
  onClick?: () => void;
  className?: string;
}

const ACTIVE_CLASSES: Record<PillAccent, string> = {
  cyan: "bg-[#00D4B8]/20 text-[#00D4B8] border-[#00D4B8]/40",
  amber: "bg-amber-400/20 text-amber-300 border-amber-400/40",
  rose: "bg-rose-500/20 text-rose-300 border-rose-500/40",
  slate: "bg-white/15 text-white border-white/25",
};

const IDLE_CLASSES: Record<PillAccent, string> = {
  cyan: "border-transparent text-slate-300 hover:bg-white/10 hover:text-white",
  amber: "border-transparent text-slate-300 hover:bg-amber-400/10 hover:text-amber-200",
  rose: "border-transparent text-rose-300 hover:bg-rose-500/20",
  slate: "border-transparent text-slate-300 hover:bg-white/10 hover:text-white",
};

export const ActionPillButton: React.FC<ActionPillButtonProps> = ({
  icon: Icon,
  label,
  active = false,
  accent = "cyan",
  badge = null,
  title,
  disabled = false,
  size = "sm",
  onClick,
  className = "",
}) => {
  if (size === "tile") {
    return (
      <button
        type="button"
        disabled={disabled}
        title={title || label}
        onClick={onClick}
        className={`relative flex flex-col items-center justify-center gap-1.5 rounded-2xl border px-2 py-3 text-center transition cursor-pointer disabled:opacity-40 ${
          active
            ? ACTIVE_CLASSES[accent]
            : "border-white/8 bg-[#121825]/90 text-slate-200 active:scale-95 hover:border-[#00D4B8]/40"
        } ${className}`}
      >
        {badge && (
          <span className="absolute top-1.5 right-1.5 rounded-full bg-[#00D4B8]/25 px-1.5 py-0.5 font-mono text-[9px] font-semibold text-[#00D4B8]">
            {badge}
          </span>
        )}
        {Icon && <Icon className="h-5 w-5" />}
        {label && <span className="text-[11px] font-medium leading-tight">{label}</span>}
      </button>
    );
  }

  return (
    <button
      type="button"
      disabled={disabled}
      title={title || label}
      onClick={onClick}
      className={`relative flex items-center gap-1.5 rounded-lg border transition cursor-pointer disabled:opacity-40 ${
        size === "md" ? "px-3 py-1.5 text-xs" : "px-2 py-1 text-[11px]"
      } ${active ? ACTIVE_CLASSES[accent] : IDLE_CLASSES[accent]} ${className}`}
    >
      {Icon && <Icon className={size === "md" ? "h-4 w-4 shrink-0" : "h-3.5 w-3.5 shrink-0"} />}
      {label && <span className="whitespace-nowrap font-medium">{label}</span>}
      {badge && (
        <span className="rounded bg-[#00D4B8]/25 px-1 py-0.2 font-mono text-[9px] text-[#00D4B8]">
          {badge}
        </span>
      )}
    </button>
  );
};
