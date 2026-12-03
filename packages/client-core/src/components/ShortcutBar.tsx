import React, { useState } from "react";
import { Command, Settings2, X } from "lucide-react";
import { MacroStep, ShortcutItem } from "../lib/types";
import { ShortcutEditorModal } from "./ShortcutEditorModal";

export interface ShortcutBarProps {
  shortcuts: ShortcutItem[];
  onSaveShortcuts: (next: ShortcutItem[]) => void;
  onSendCombo: (keys: string[], holdMs: number) => void;
  onSendMacro: (steps: MacroStep[]) => void;
  onClose: () => void;
  disabled?: boolean;
  isMobile?: boolean;
}

export const ShortcutBar: React.FC<ShortcutBarProps> = ({
  shortcuts,
  onSaveShortcuts,
  onSendCombo,
  onSendMacro,
  onClose,
  disabled = false,
  isMobile = false,
}) => {
  const [editing, setEditing] = useState(false);

  const visibleItems = shortcuts.filter((s) => s.pinned);

  const accentStyle = (accent: string) => {
    switch (accent) {
      case "amber":
        return "border-amber-400/35 bg-amber-400/12 text-amber-200 hover:bg-amber-400/25";
      case "rose":
        return "border-rose-400/35 bg-rose-400/12 text-rose-200 hover:bg-rose-400/25";
      case "cyan":
        return "border-[#00D4B8]/35 bg-[#00D4B8]/12 text-[#00D4B8] hover:bg-[#00D4B8]/25";
      default:
        return "border-white/15 bg-white/5 text-slate-200 hover:bg-white/15";
    }
  };

  return (
    <>
      <div
        className={`uu-glass fixed bottom-3 z-30 flex items-center gap-1.5 rounded-2xl px-3 py-2 shadow-2xl select-none ${
          isMobile
            ? "left-1/2 max-w-[calc(100vw-72px)] -translate-x-[calc(50%+28px)]"
            : "left-1/2 max-w-[94vw] -translate-x-1/2"
        }`}
        onMouseDown={(e) => e.stopPropagation()}
        onTouchStart={(e) => e.stopPropagation()}
      >
        <div className="mr-1 flex shrink-0 items-center gap-1.5 border-r border-white/10 pr-2 text-xs text-slate-400">
          <Command className="h-3.5 w-3.5 text-[#00D4B8]" />
          <span className="hidden sm:inline">快捷组合</span>
        </div>

        <div className="flex max-w-[65vw] items-center gap-1.5 overflow-x-auto">
          {visibleItems.map((item) => (
            <button
              key={item.id}
              type="button"
              disabled={disabled}
              onClick={() => {
                if (disabled) return;
                if (item.is_macro) {
                  onSendMacro(item.steps);
                } else {
                  onSendCombo(item.keys, item.hold_ms);
                }
              }}
              className={`shrink-0 rounded-xl border px-2.5 py-1 text-xs font-medium transition cursor-pointer disabled:opacity-45 ${accentStyle(
                item.accent,
              )}`}
            >
              {item.label}
            </button>
          ))}
        </div>

        <button
          type="button"
          onClick={() => setEditing(true)}
          title="自定义快捷键与宏"
          className="ml-1 flex shrink-0 items-center gap-1 rounded-xl border border-white/10 bg-white/5 px-2.5 py-1 text-xs text-slate-300 hover:border-[#00D4B8]/50 hover:text-white cursor-pointer"
        >
          <Settings2 className="h-3.5 w-3.5" />
          <span className="hidden sm:inline">自定义</span>
        </button>

        <button
          type="button"
          onClick={onClose}
          title="收起快捷栏"
          className="shrink-0 rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white cursor-pointer"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>

      {editing && (
        <ShortcutEditorModal
          shortcuts={shortcuts}
          onSave={onSaveShortcuts}
          onClose={() => setEditing(false)}
        />
      )}
    </>
  );
};
