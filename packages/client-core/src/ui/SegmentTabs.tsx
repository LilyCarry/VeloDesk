export interface SegmentOption<T extends string> {
  value: T;
  label: string;
}

export interface SegmentTabsProps<T extends string> {
  options: ReadonlyArray<SegmentOption<T>>;
  value: T;
  onChange: (value: T) => void;
  className?: string;
}

export function SegmentTabs<T extends string>({
  options,
  value,
  onChange,
  className = "",
}: SegmentTabsProps<T>) {
  return (
    <div
      className={`inline-flex items-center gap-1 rounded-xl border border-white/8 bg-[#0B0E14] p-1 text-xs ${className}`}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            onClick={() => onChange(opt.value)}
            className={`rounded-lg px-2.5 py-1 transition cursor-pointer ${
              active
                ? "bg-[#00D4B8]/20 font-medium text-[#00D4B8]"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}
