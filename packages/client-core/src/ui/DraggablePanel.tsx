import React, { useRef, useState } from "react";
import { GripHorizontal, X } from "lucide-react";

export interface DraggablePanelProps {
  title: string;
  icon?: React.ComponentType<{ className?: string }>;
  initialX?: number;
  initialY?: number;
  widthClass?: string;
  heightClass?: string;
  pinnedMobile?: boolean;
  headerActions?: React.ReactNode;
  onClose: () => void;
  children: React.ReactNode;
  className?: string;
}

export const DraggablePanel: React.FC<DraggablePanelProps> = ({
  title,
  icon: Icon,
  initialX = 72,
  initialY = 96,
  widthClass = "w-[740px] max-w-[95vw]",
  heightClass = "",
  pinnedMobile = false,
  headerActions,
  onClose,
  children,
  className = "",
}) => {
  const [pos, setPos] = useState({ x: initialX, y: initialY });
  const dragRef = useRef<{
    startX: number;
    startY: number;
    origX: number;
    origY: number;
  } | null>(null);

  const handleDragStart = (e: React.PointerEvent) => {
    if (pinnedMobile) return;
    if ((e.target as HTMLElement).closest("button, input, select")) return;
    dragRef.current = {
      startX: e.clientX,
      startY: e.clientY,
      origX: pos.x,
      origY: pos.y,
    };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  };

  const handleDragMove = (e: React.PointerEvent) => {
    if (!dragRef.current || pinnedMobile) return;
    const maxW = typeof window !== "undefined" ? window.innerWidth - 120 : 1200;
    const maxH = typeof window !== "undefined" ? window.innerHeight - 64 : 800;
    setPos({
      x: Math.min(maxW, Math.max(8, dragRef.current.origX + (e.clientX - dragRef.current.startX))),
      y: Math.min(maxH, Math.max(44, dragRef.current.origY + (e.clientY - dragRef.current.startY))),
    });
  };

  const handleDragEnd = () => {
    dragRef.current = null;
  };

  return (
    <div
      style={pinnedMobile ? undefined : { left: pos.x, top: pos.y }}
      className={`uu-glass fixed z-40 flex flex-col rounded-2xl p-3 shadow-2xl select-none ${
        pinnedMobile
          ? "left-2 right-16 bottom-2 max-h-[82vh]"
          : `${widthClass} ${heightClass}`
      } ${className}`}
      onMouseDown={(e) => e.stopPropagation()}
      onTouchStart={(e) => e.stopPropagation()}
    >
      <div
        onPointerDown={handleDragStart}
        onPointerMove={handleDragMove}
        onPointerUp={handleDragEnd}
        className={`mb-2 flex items-center justify-between gap-2 border-b border-white/8 pb-2 ${
          pinnedMobile ? "" : "cursor-grab active:cursor-grabbing"
        }`}
      >
        <div className="flex min-w-0 items-center gap-2 text-xs font-medium text-slate-200">
          {!pinnedMobile && <GripHorizontal className="h-4 w-4 shrink-0 text-slate-400" />}
          {Icon && <Icon className="h-3.5 w-3.5 shrink-0 text-[#00D4B8]" />}
          <span className="truncate">{title}</span>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          {headerActions}
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white cursor-pointer"
            aria-label="关闭"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>
      {children}
    </div>
  );
};
