import React from "react";

export interface ToggleRowProps {
  icon?: React.ComponentType<{ className?: string }>;
  label: string;
  description?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (next: boolean) => void;
}

export const ToggleRow: React.FC<ToggleRowProps> = ({
  icon: Icon,
  label,
  description,
  checked,
  disabled = false,
  onChange,
}) => {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={`flex w-full items-center justify-between gap-3 rounded-xl border px-3 py-2.5 text-left transition cursor-pointer disabled:opacity-45 ${
        checked
          ? "border-[#00D4B8]/55 bg-[#00D4B8]/12 text-[#00D4B8]"
          : "border-white/10 bg-[#0B0E14] text-slate-300 hover:border-white/20"
      }`}
    >
      <div className="flex min-w-0 items-start gap-2.5">
        {Icon && <Icon className="mt-0.5 h-3.5 w-3.5 shrink-0" />}
        <div className="min-w-0">
          <div className="text-xs font-medium">{label}</div>
          {description && (
            <div className="mt-0.5 text-[10px] leading-snug text-slate-400">
              {description}
            </div>
          )}
        </div>
      </div>
      <span
        className={`flex h-5 w-9 shrink-0 items-center rounded-full p-0.5 transition ${
          checked ? "bg-[#00D4B8]" : "bg-slate-700"
        }`}
      >
        <span
          className={`block h-4 w-4 rounded-full bg-white shadow transition ${
            checked ? "translate-x-4" : "translate-x-0"
          }`}
        />
      </span>
    </button>
  );
};
