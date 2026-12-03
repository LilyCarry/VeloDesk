import React from "react";
import { X } from "lucide-react";

export interface GlassPopoverProps {
  title: string;
  subtitle?: string;
  onClose?: () => void;
  widthClass?: string;
  headerRight?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
}

export const GlassPopover: React.FC<GlassPopoverProps> = ({
  title,
  subtitle,
  onClose,
  widthClass = "w-[360px] max-w-[92vw]",
  headerRight,
  children,
  className = "",
}) => {
  return (
    <div
      className={`uu-glass rounded-2xl p-4 text-xs shadow-2xl ${widthClass} ${className}`}
      onMouseDown={(e) => e.stopPropagation()}
      onTouchStart={(e) => e.stopPropagation()}
    >
      <div className="mb-3 flex items-start justify-between gap-2 border-b border-white/8 pb-2.5">
        <div className="min-w-0">
          <div className="font-semibold text-white">{title}</div>
          {subtitle && (
            <div className="mt-0.5 truncate font-mono text-[10px] text-slate-400">
              {subtitle}
            </div>
          )}
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          {headerRight}
          {onClose && (
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white cursor-pointer"
              aria-label="关闭"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>
      {children}
    </div>
  );
};
