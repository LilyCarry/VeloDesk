import React, { useState } from "react";
import { Keyboard } from "lucide-react";
import { DraggablePanel } from "../ui/DraggablePanel";

export interface VirtualKeyboardProps {
  onKeyEvent: (code: string, down: boolean) => void;
  onClose: () => void;
  isMobile?: boolean;
  disabled?: boolean;
}

interface KeyDef {
  label: string;
  code: string;
  width?: string;
  isMod?: boolean;
}

const ROWS_FULL: KeyDef[][] = [
  [
    { label: "Esc", code: "Escape", width: "w-11" },
    { label: "F1", code: "F1" },
    { label: "F2", code: "F2" },
    { label: "F3", code: "F3" },
    { label: "F4", code: "F4" },
    { label: "F5", code: "F5" },
    { label: "F6", code: "F6" },
    { label: "F7", code: "F7" },
    { label: "F8", code: "F8" },
    { label: "F9", code: "F9" },
    { label: "F10", code: "F10" },
    { label: "F11", code: "F11" },
    { label: "F12", code: "F12" },
    { label: "PrtSc", code: "PrintScreen", width: "w-12" },
    { label: "Del", code: "Delete", width: "w-11" },
  ],
  [
    { label: "`", code: "Backquote" },
    { label: "1", code: "Digit1" },
    { label: "2", code: "Digit2" },
    { label: "3", code: "Digit3" },
    { label: "4", code: "Digit4" },
    { label: "5", code: "Digit5" },
    { label: "6", code: "Digit6" },
    { label: "7", code: "Digit7" },
    { label: "8", code: "Digit8" },
    { label: "9", code: "Digit9" },
    { label: "0", code: "Digit0" },
    { label: "-", code: "Minus" },
    { label: "=", code: "Equal" },
    { label: "Back", code: "Backspace", width: "w-16" },
    { label: "Home", code: "Home", width: "w-12" },
  ],
  [
    { label: "Tab", code: "Tab", width: "w-14" },
    { label: "Q", code: "KeyQ" },
    { label: "W", code: "KeyW" },
    { label: "E", code: "KeyE" },
    { label: "R", code: "KeyR" },
    { label: "T", code: "KeyT" },
    { label: "Y", code: "KeyY" },
    { label: "U", code: "KeyU" },
    { label: "I", code: "KeyI" },
    { label: "O", code: "KeyO" },
    { label: "P", code: "KeyP" },
    { label: "[", code: "BracketLeft" },
    { label: "]", code: "BracketRight" },
    { label: "\\", code: "Backslash", width: "w-12" },
    { label: "PgUp", code: "PageUp", width: "w-12" },
  ],
  [
    { label: "Caps", code: "CapsLock", width: "w-16" },
    { label: "A", code: "KeyA" },
    { label: "S", code: "KeyS" },
    { label: "D", code: "KeyD" },
    { label: "F", code: "KeyF" },
    { label: "G", code: "KeyG" },
    { label: "H", code: "KeyH" },
    { label: "J", code: "KeyJ" },
    { label: "K", code: "KeyK" },
    { label: "L", code: "KeyL" },
    { label: ";", code: "Semicolon" },
    { label: "'", code: "Quote" },
    { label: "Enter", code: "Enter", width: "w-20" },
    { label: "PgDn", code: "PageDown", width: "w-12" },
  ],
  [
    { label: "Shift", code: "ShiftLeft", width: "w-20", isMod: true },
    { label: "Z", code: "KeyZ" },
    { label: "X", code: "KeyX" },
    { label: "C", code: "KeyC" },
    { label: "V", code: "KeyV" },
    { label: "B", code: "KeyB" },
    { label: "N", code: "KeyN" },
    { label: "M", code: "KeyM" },
    { label: ",", code: "Comma" },
    { label: ".", code: "Period" },
    { label: "/", code: "Slash" },
    { label: "Shift", code: "ShiftRight", width: "w-16", isMod: true },
    { label: "Up", code: "ArrowUp", width: "w-10" },
    { label: "End", code: "End", width: "w-12" },
  ],
  [
    { label: "Ctrl", code: "ControlLeft", width: "w-14", isMod: true },
    { label: "Win", code: "MetaLeft", width: "w-12", isMod: true },
    { label: "Alt", code: "AltLeft", width: "w-12", isMod: true },
    { label: "Space", code: "Space", width: "flex-1 min-w-[140px]" },
    { label: "Alt", code: "AltRight", width: "w-12", isMod: true },
    { label: "Ctrl", code: "ControlRight", width: "w-12", isMod: true },
    { label: "Left", code: "ArrowLeft", width: "w-10" },
    { label: "Down", code: "ArrowDown", width: "w-10" },
    { label: "Right", code: "ArrowRight", width: "w-10" },
  ],
];

const ROWS_MOBILE_COMPACT: KeyDef[][] = [
  [
    { label: "Esc", code: "Escape" },
    { label: "Tab", code: "Tab" },
    { label: "Ctrl", code: "ControlLeft", isMod: true },
    { label: "Alt", code: "AltLeft", isMod: true },
    { label: "Win", code: "MetaLeft", isMod: true },
    { label: "Del", code: "Delete" },
    { label: "Up", code: "ArrowUp" },
    { label: "Dn", code: "ArrowDown" },
    { label: "Lt", code: "ArrowLeft" },
    { label: "Rt", code: "ArrowRight" },
  ],
  [
    { label: "1", code: "Digit1" },
    { label: "2", code: "Digit2" },
    { label: "3", code: "Digit3" },
    { label: "4", code: "Digit4" },
    { label: "5", code: "Digit5" },
    { label: "6", code: "Digit6" },
    { label: "7", code: "Digit7" },
    { label: "8", code: "Digit8" },
    { label: "9", code: "Digit9" },
    { label: "0", code: "Digit0" },
  ],
  [
    { label: "Q", code: "KeyQ" },
    { label: "W", code: "KeyW" },
    { label: "E", code: "KeyE" },
    { label: "R", code: "KeyR" },
    { label: "T", code: "KeyT" },
    { label: "Y", code: "KeyY" },
    { label: "U", code: "KeyU" },
    { label: "I", code: "KeyI" },
    { label: "O", code: "KeyO" },
    { label: "P", code: "KeyP" },
  ],
  [
    { label: "A", code: "KeyA" },
    { label: "S", code: "KeyS" },
    { label: "D", code: "KeyD" },
    { label: "F", code: "KeyF" },
    { label: "G", code: "KeyG" },
    { label: "H", code: "KeyH" },
    { label: "J", code: "KeyJ" },
    { label: "K", code: "KeyK" },
    { label: "L", code: "KeyL" },
    { label: "Back", code: "Backspace" },
  ],
  [
    { label: "Shift", code: "ShiftLeft", width: "flex-[1.4]", isMod: true },
    { label: "Z", code: "KeyZ" },
    { label: "X", code: "KeyX" },
    { label: "C", code: "KeyC" },
    { label: "V", code: "KeyV" },
    { label: "B", code: "KeyB" },
    { label: "N", code: "KeyN" },
    { label: "M", code: "KeyM" },
    { label: "Enter", code: "Enter", width: "flex-[1.5]" },
  ],
  [
    { label: "-", code: "Minus" },
    { label: "=", code: "Equal" },
    { label: "/", code: "Slash" },
    { label: "Space", code: "Space", width: "flex-[3.5]" },
    { label: ",", code: "Comma" },
    { label: ".", code: "Period" },
    { label: ";", code: "Semicolon" },
  ],
];

export const VirtualKeyboard: React.FC<VirtualKeyboardProps> = ({
  onKeyEvent,
  onClose,
  isMobile = false,
  disabled = false,
}) => {
  const [layoutMode, setLayoutMode] = useState<"full" | "compact65" | "mobile">(
    isMobile ? "mobile" : "full",
  );
  const [latchedMods, setLatchedMods] = useState<Record<string, "latch" | "lock">>({});
  const [pressedKey, setPressedKey] = useState<string | null>(null);

  const releaseLatched = () => {
    const next: Record<string, "latch" | "lock"> = {};
    for (const [code, mode] of Object.entries(latchedMods)) {
      if (mode === "lock") {
        next[code] = "lock";
      } else {
        onKeyEvent(code, false);
      }
    }
    setLatchedMods(next);
  };

  const handleKeyClick = (k: KeyDef) => {
    if (disabled) return;
    if (k.isMod) {
      const current = latchedMods[k.code];
      if (!current) {
        onKeyEvent(k.code, true);
        setLatchedMods({ ...latchedMods, [k.code]: "latch" });
      } else if (current === "latch") {
        setLatchedMods({ ...latchedMods, [k.code]: "lock" });
      } else {
        onKeyEvent(k.code, false);
        const copy = { ...latchedMods };
        delete copy[k.code];
        setLatchedMods(copy);
      }
      return;
    }

    setPressedKey(k.code);
    onKeyEvent(k.code, true);
    setTimeout(() => {
      onKeyEvent(k.code, false);
      setPressedKey(null);
      releaseLatched();
    }, 45);
  };

  const handleClose = () => {
    for (const code of Object.keys(latchedMods)) {
      onKeyEvent(code, false);
    }
    setLatchedMods({});
    onClose();
  };

  const rows =
    layoutMode === "mobile"
      ? ROWS_MOBILE_COMPACT
      : layoutMode === "compact65"
        ? ROWS_FULL.slice(1)
        : ROWS_FULL;

  const cycleLayout = () => {
    if (isMobile) {
      setLayoutMode(layoutMode === "mobile" ? "compact65" : "mobile");
    } else {
      setLayoutMode(layoutMode === "full" ? "compact65" : "full");
    }
  };

  return (
    <DraggablePanel
      title={
        disabled
          ? "模拟键盘（只读模式已禁输）"
          : "模拟电脑键盘（单击修饰键粘滞，双击锁定）"
      }
      icon={Keyboard}
      initialX={72}
      initialY={340}
      pinnedMobile={isMobile}
      widthClass="w-[770px] max-w-[96vw]"
      onClose={handleClose}
      headerActions={
        <button
          type="button"
          onClick={cycleLayout}
          className="rounded-lg border border-white/10 bg-white/5 px-2 py-0.5 text-[11px] text-slate-300 hover:text-white cursor-pointer"
        >
          {layoutMode === "mobile"
            ? "切至 65% 键盘"
            : layoutMode === "compact65"
              ? isMobile
                ? "切回触控布局"
                : "切回完整 104"
              : "紧凑 65%"}
        </button>
      }
    >
      <div className="flex flex-col gap-1.5 overflow-x-auto">
        {rows.map((row, idx) => (
          <div key={idx} className="flex items-center gap-1">
            {row.map((k) => {
              const modState = latchedMods[k.code];
              const active = pressedKey === k.code || Boolean(modState);
              const sizeClass =
                layoutMode === "mobile"
                  ? `h-9 ${k.width || "flex-1"} min-w-[26px]`
                  : `h-8 ${k.width || "w-10"} shrink-0`;
              return (
                <button
                  key={`${idx}-${k.code}-${k.label}`}
                  type="button"
                  disabled={disabled}
                  onClick={() => handleKeyClick(k)}
                  className={`${sizeClass} flex items-center justify-center rounded-lg border text-[11px] font-medium transition cursor-pointer disabled:opacity-45 ${
                    modState === "lock"
                      ? "border-amber-400 bg-amber-400/25 text-amber-200"
                      : active
                        ? "border-[#00D4B8] bg-[#00D4B8]/25 text-[#00D4B8]"
                        : "border-white/10 bg-[#141A26]/90 text-slate-200 hover:border-white/25 hover:bg-[#1C2434] active:bg-[#00D4B8]/20"
                  }`}
                >
                  {k.label}
                </button>
              );
            })}
          </div>
        ))}
      </div>
    </DraggablePanel>
  );
};
