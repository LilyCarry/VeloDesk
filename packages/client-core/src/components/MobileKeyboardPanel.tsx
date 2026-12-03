import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  Delete,
  Pencil,
  Send,
  X,
} from "lucide-react";
import { MacroStep, ShortcutItem } from "../lib/types";
import { RemoteSessionContext } from "../registry/featureRegistry";
import { ShortcutEditorModal } from "./ShortcutEditorModal";

export interface MobileKeyboardPanelProps {
  ctx: RemoteSessionContext;
  onClose: () => void;
}

type KeyboardTab = "ime" | "shortcuts" | "pc_keyboard";

interface PcKeyDef {
  label: string;
  subLabel?: string;
  code: string;
  flex?: string;
  isSpacer?: boolean;
  icon?: "backspace" | "arrow_up" | "arrow_down" | "arrow_left" | "arrow_right";
}

interface PresetTile {
  id: string;
  comboText: string;
  title: string;
  keys: string[];
  holdMs: number;
  isMacro?: boolean;
  steps?: MacroStep[];
}

const DEFAULT_UU_PRESETS: PresetTile[] = [
  { id: "uu-win-r", comboText: "Win+R", title: "运行", keys: ["MetaLeft", "KeyR"], holdMs: 50 },
  { id: "uu-caps", comboText: "Caps Lock", title: "大小写锁定", keys: ["CapsLock"], holdMs: 50 },
  { id: "uu-copy", comboText: "Ctrl+C", title: "复制", keys: ["ControlLeft", "KeyC"], holdMs: 50 },
  { id: "uu-paste", comboText: "Ctrl+V", title: "粘贴", keys: ["ControlLeft", "KeyV"], holdMs: 50 },
  { id: "uu-cut", comboText: "Ctrl+X", title: "剪切", keys: ["ControlLeft", "KeyX"], holdMs: 50 },
  { id: "uu-all", comboText: "Ctrl+A", title: "全选", keys: ["ControlLeft", "KeyA"], holdMs: 50 },
  { id: "uu-undo", comboText: "Ctrl+Z", title: "撤销", keys: ["ControlLeft", "KeyZ"], holdMs: 50 },
  { id: "uu-save", comboText: "Ctrl+S", title: "保存", keys: ["ControlLeft", "KeyS"], holdMs: 50 },
  { id: "uu-win", comboText: "Win", title: "开始", keys: ["MetaLeft"], holdMs: 50 },
  { id: "uu-desktop", comboText: "Win+D", title: "显示桌面", keys: ["MetaLeft", "KeyD"], holdMs: 50 },
  { id: "uu-wintab", comboText: "Win+Tab", title: "切换窗口", keys: ["MetaLeft", "Tab"], holdMs: 50 },
  { id: "uu-lock", comboText: "Win+L", title: "锁定屏幕", keys: ["MetaLeft", "KeyL"], holdMs: 50 },
];

const MODIFIER_KEYS = [
  { label: "Ctrl", code: "ControlLeft" },
  { label: "Shift", code: "ShiftLeft" },
  { label: "Alt", code: "AltLeft" },
  { label: "Win", code: "MetaLeft", isWin: true },
];

const PAGE_1_ROWS: PcKeyDef[][] = [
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
    { label: "", code: "Backspace", icon: "backspace" },
  ],
  [
    { label: "Z", code: "KeyZ", flex: "flex-1" },
    { label: "X", code: "KeyX", flex: "flex-1" },
    { label: "C", code: "KeyC", flex: "flex-1" },
    { label: "V", code: "KeyV", flex: "flex-1" },
    { label: "B", code: "KeyB", flex: "flex-1" },
    { label: "N", code: "KeyN", flex: "flex-1" },
    { label: "M", code: "KeyM", flex: "flex-1" },
    { label: "Space", code: "Space", flex: "flex-[2]" },
    { label: "Enter", code: "Enter", flex: "flex-[1.5]" },
  ],
];

const PAGE_2_ROWS: PcKeyDef[][] = [
  [
    { label: "—", subLabel: "_", code: "Minus" },
    { label: "+", subLabel: "=", code: "Equal" },
    { label: "{ [", code: "BracketLeft" },
    { label: "} ]", code: "BracketRight" },
    { label: "| \\", code: "Backslash" },
    { label: ": ;", code: "Semicolon" },
    { label: "\" '", code: "Quote" },
    { label: "< ,", code: "Comma" },
    { label: "> .", code: "Period" },
    { label: "? /", code: "Slash" },
  ],
  [
    { label: "F1", code: "F1" },
    { label: "F2", code: "F2" },
    { label: "F3", code: "F3" },
    { label: "F4", code: "F4" },
    { label: "PrtScr", code: "PrintScreen" },
    { label: "ScrLK", code: "ScrollLock" },
    { label: "Pause", code: "Pause" },
    { label: "Esc", code: "Escape" },
    { label: "Tab", code: "Tab" },
    { label: "~ `", code: "Backquote" },
  ],
  [
    { label: "F5", code: "F5" },
    { label: "F6", code: "F6" },
    { label: "F7", code: "F7" },
    { label: "F8", code: "F8" },
    { label: "Ins", code: "Insert" },
    { label: "Home", code: "Home" },
    { label: "PgUp", code: "PageUp" },
    { label: "Caps", code: "CapsLock" },
    { label: "", code: "ArrowUp", icon: "arrow_up" },
    { label: "", code: "__spacer__", isSpacer: true },
  ],
  [
    { label: "F9", code: "F9" },
    { label: "F10", code: "F10" },
    { label: "F11", code: "F11" },
    { label: "F12", code: "F12" },
    { label: "Del", code: "Delete" },
    { label: "End", code: "End" },
    { label: "PgDn", code: "PageDown" },
    { label: "", code: "ArrowLeft", icon: "arrow_left" },
    { label: "", code: "ArrowDown", icon: "arrow_down" },
    { label: "", code: "ArrowRight", icon: "arrow_right" },
  ],
];

function formatKeyComboLabel(keys: string[]): string {
  return keys
    .map((k) => {
      if (k === "ControlLeft" || k === "ControlRight") return "Ctrl";
      if (k === "ShiftLeft" || k === "ShiftRight") return "Shift";
      if (k === "AltLeft" || k === "AltRight") return "Alt";
      if (k === "MetaLeft" || k === "MetaRight") return "Win";
      if (k === "Escape") return "Esc";
      if (k === "Delete") return "Del";
      if (k === "CapsLock") return "Caps";
      if (k.startsWith("Key")) return k.slice(3);
      if (k.startsWith("Digit")) return k.slice(5);
      return k;
    })
    .join("+");
}

function toCustomPresetTile(item: ShortcutItem): PresetTile {
  return {
    id: item.id,
    comboText: item.is_macro
      ? `宏(${item.steps.length}步)`
      : formatKeyComboLabel(item.keys) || item.label,
    title: item.label,
    keys: item.keys,
    holdMs: item.hold_ms,
    isMacro: item.is_macro,
    steps: item.steps,
  };
}

let lastActiveTab: KeyboardTab = "pc_keyboard";

export const MobileKeyboardPanel: React.FC<MobileKeyboardPanelProps> = ({
  ctx,
  onClose,
}) => {
  const [activeTab, setActiveTab] = useState<KeyboardTab>(lastActiveTab);
  const [editingShortcuts, setEditingShortcuts] = useState(false);

  // Tab 1: IME State
  const imeInputRef = useRef<HTMLInputElement | null>(null);
  const composingRef = useRef(false);
  const [imeText, setImeText] = useState("");
  const [instantSend, setInstantSend] = useState(true);

  // Tab 3: PC Keyboard State
  const [comboMode, setComboMode] = useState(false);
  const [latchedMods, setLatchedMods] = useState<string[]>([]);
  const [latchedKeys, setLatchedKeys] = useState<string[]>([]);
  const [pressedKey, setPressedKey] = useState<string | null>(null);
  const [keyboardPage, setKeyboardPage] = useState<0 | 1>(0);
  const swipeRef = useRef<{ startX: number; startY: number } | null>(null);

  useEffect(() => {
    lastActiveTab = activeTab;
    if (activeTab === "ime") {
      const timer = window.setTimeout(() => {
        imeInputRef.current?.focus();
      }, 60);
      return () => clearTimeout(timer);
    }
  }, [activeTab]);

  // Release any latched keys on unmount
  useEffect(() => {
    return () => {
      for (const code of latchedMods) {
        ctx.client?.sendKeyEvent(code, false);
      }
      for (const code of latchedKeys) {
        ctx.client?.sendKeyEvent(code, false);
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const releaseAllLatched = (mods: string[], keys: string[]) => {
    for (const code of keys) {
      ctx.client?.sendKeyEvent(code, false);
    }
    for (const code of mods) {
      ctx.client?.sendKeyEvent(code, false);
    }
    setLatchedMods([]);
    setLatchedKeys([]);
  };

  const handleClosePanel = () => {
    releaseAllLatched(latchedMods, latchedKeys);
    onClose();
  };

  // --- Tab 1: IME Handlers ---
  const sendCommittedText = (text: string) => {
    if (!text) return;
    if (ctx.viewOnly) {
      ctx.showToast("当前为仅观看模式，已禁止键鼠发送");
      return;
    }
    ctx.client?.sendTextInput(text);
  };

  const handleImeSubmit = () => {
    if (ctx.viewOnly) {
      ctx.showToast("当前为仅观看模式，已禁止键鼠发送");
      return;
    }
    if (imeText.length > 0) {
      sendCommittedText(imeText);
      setImeText("");
    } else {
      ctx.client?.sendKeyEvent("Enter", true);
      window.setTimeout(() => ctx.client?.sendKeyEvent("Enter", false), 35);
    }
    imeInputRef.current?.focus();
  };

  // --- Tab 2: Shortcuts Merged List ---
  const shortcutTiles = useMemo(() => {
    const presetSigSet = new Set(
      DEFAULT_UU_PRESETS.map((p) => p.keys.join("+")),
    );
    const customTiles = ctx.shortcuts
      .filter((s) => s.is_macro || !presetSigSet.has(s.keys.join("+")))
      .map(toCustomPresetTile);
    return [...DEFAULT_UU_PRESETS, ...customTiles];
  }, [ctx.shortcuts]);

  // --- Tab 3: PC Keyboard Handlers ---
  const handleToggleComboMode = () => {
    if (comboMode) {
      releaseAllLatched(latchedMods, latchedKeys);
      setComboMode(false);
    } else {
      setComboMode(true);
    }
  };

  const handleModifierTap = (code: string) => {
    if (ctx.viewOnly) {
      ctx.showToast("当前为仅观看模式，已禁止键鼠发送");
      return;
    }
    if (!comboMode) {
      setPressedKey(code);
      ctx.client?.sendKeyEvent(code, true);
      window.setTimeout(() => {
        ctx.client?.sendKeyEvent(code, false);
        setPressedKey(null);
      }, 45);
      return;
    }
    if (latchedMods.includes(code)) {
      ctx.client?.sendKeyEvent(code, false);
      setLatchedMods((prev) => prev.filter((c) => c !== code));
    } else {
      ctx.client?.sendKeyEvent(code, true);
      setLatchedMods((prev) => [...prev, code]);
    }
  };

  const handlePcKeyTap = (key: PcKeyDef) => {
    if (key.isSpacer) return;
    if (ctx.viewOnly) {
      ctx.showToast("当前为仅观看模式，已禁止键鼠发送");
      return;
    }

    if (comboMode) {
      // Fire latched modifiers + this key together, or latch/fire cleanly
      if (latchedMods.length > 0) {
        const comboMods = [...latchedMods];
        const comboExtra = [...latchedKeys];
        setPressedKey(key.code);
        ctx.client?.sendKeyEvent(key.code, true);
        window.setTimeout(() => {
          ctx.client?.sendKeyEvent(key.code, false);
          setPressedKey(null);
          releaseAllLatched(comboMods, comboExtra);
        }, 50);
        return;
      }
      // If no modifier latched yet in comboMode, latch or fire?
      // Wait: tapping a regular key alone fires it and releases any latched keys
      setPressedKey(key.code);
      ctx.client?.sendKeyEvent(key.code, true);
      window.setTimeout(() => {
        ctx.client?.sendKeyEvent(key.code, false);
        setPressedKey(null);
      }, 45);
      return;
    }

    setPressedKey(key.code);
    ctx.client?.sendKeyEvent(key.code, true);
    window.setTimeout(() => {
      ctx.client?.sendKeyEvent(key.code, false);
      setPressedKey(null);
    }, 45);
  };

  const handleDeckTouchStart = (e: React.TouchEvent) => {
    const t = e.touches[0];
    if (!t) return;
    swipeRef.current = { startX: t.clientX, startY: t.clientY };
  };

  const handleDeckTouchEnd = (e: React.TouchEvent) => {
    const start = swipeRef.current;
    swipeRef.current = null;
    if (!start) return;
    const t = e.changedTouches[0];
    if (!t) return;
    const dx = t.clientX - start.startX;
    const dy = t.clientY - start.startY;
    if (Math.abs(dx) > 48 && Math.abs(dx) > Math.abs(dy) * 1.4) {
      setKeyboardPage(dx < 0 ? 1 : 0);
    }
  };

  const renderPcKeyContent = (k: PcKeyDef) => {
    if (k.icon === "backspace") {
      return <Delete className="h-4 w-4 text-[#E5E7EB]" />;
    }
    if (k.icon === "arrow_up") {
      return <span className="text-[11px] leading-none">▲</span>;
    }
    if (k.icon === "arrow_down") {
      return <span className="text-[11px] leading-none">▼</span>;
    }
    if (k.icon === "arrow_left") {
      return <span className="text-[11px] leading-none">◀</span>;
    }
    if (k.icon === "arrow_right") {
      return <span className="text-[11px] leading-none">▶</span>;
    }
    if (k.subLabel) {
      return (
        <span className="flex flex-col items-center leading-tight">
          <span className="text-[11px]">{k.label}</span>
          <span className="text-[10px] text-[#9CA3AF]">{k.subLabel}</span>
        </span>
      );
    }
    return <span className="text-[13px] font-medium">{k.label}</span>;
  };

  const currentRows = keyboardPage === 0 ? PAGE_1_ROWS : PAGE_2_ROWS;

  return (
    <>
      <div
        onMouseDown={(e) => e.stopPropagation()}
        onTouchStart={(e) => e.stopPropagation()}
        className="fixed inset-x-0 bottom-0 z-40 flex flex-col border-t border-white/10 bg-[#12141A] shadow-[0_-12px_36px_rgba(0,0,0,0.75)] select-none"
      >
        {/* Top Tab Bar (#1F2229) matching Ref 150-153 */}
        <div className="flex h-11 shrink-0 items-center bg-[#1F2229] px-3">
          <div className="grid flex-1 grid-cols-3">
            {(
              [
                ["ime", "输入法"],
                ["shortcuts", "快捷键"],
                ["pc_keyboard", "电脑键盘"],
              ] as const
            ).map(([tabId, label]) => {
              const active = activeTab === tabId;
              return (
                <button
                  key={tabId}
                  type="button"
                  onClick={() => setActiveTab(tabId)}
                  className={`relative flex h-11 items-center justify-center text-[14px] font-medium transition cursor-pointer ${
                    active ? "text-[#3B82F6]" : "text-[#D1D5DB]"
                  }`}
                >
                  <span>{label}</span>
                  {active && (
                    <span className="absolute bottom-0 h-[2.5px] w-14 rounded-full bg-[#3B82F6]" />
                  )}
                </button>
              );
            })}
          </div>

          <button
            type="button"
            onClick={handleClosePanel}
            aria-label="关闭键盘面板"
            className="ml-2 flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-[#E5E7EB] text-[#1F2229] transition active:scale-95 cursor-pointer"
          >
            <X className="h-3.5 w-3.5 stroke-[2.6]" />
          </button>
        </div>

        {/* Tab 1: 输入法 (Ref 153) */}
        {activeTab === "ime" && (
          <div className="bg-[#12141A] px-3 py-3">
            <div className="flex items-center gap-2">
              <input
                ref={imeInputRef}
                type="text"
                autoFocus
                disabled={ctx.viewOnly}
                value={imeText}
                placeholder={
                  ctx.viewOnly
                    ? "只读模式已禁止输入"
                    : "在此输入中英文或粘贴文本，将直接发送至被控端..."
                }
                onCompositionStart={() => {
                  composingRef.current = true;
                }}
                onCompositionEnd={(e) => {
                  composingRef.current = false;
                  const committed = e.data || e.currentTarget.value;
                  if (instantSend && committed) {
                    sendCommittedText(committed);
                    setImeText("");
                  }
                }}
                onChange={(e) => {
                  const val = e.target.value;
                  const inputType = (
                    e.nativeEvent as InputEvent | undefined
                  )?.inputType;
                  if (
                    instantSend &&
                    !composingRef.current &&
                    inputType !== "insertCompositionText"
                  ) {
                    if (val.length > 0) {
                      sendCommittedText(val);
                      setImeText("");
                      return;
                    }
                  }
                  setImeText(val);
                }}
                onKeyDown={(e) => {
                  if (ctx.viewOnly) return;
                  if (e.key === "Backspace" && imeText === "" && !composingRef.current) {
                    e.preventDefault();
                    ctx.client?.sendKeyEvent("Backspace", true);
                    window.setTimeout(
                      () => ctx.client?.sendKeyEvent("Backspace", false),
                      30,
                    );
                    return;
                  }
                  if (e.key === "Enter" && !composingRef.current) {
                    e.preventDefault();
                    handleImeSubmit();
                  }
                }}
                className="min-w-0 flex-1 rounded-xl border border-white/10 bg-[#1F2229] px-3.5 py-2 text-sm text-white placeholder-[#9CA3AF] outline-none focus:border-[#3B82F6]"
              />

              <button
                type="button"
                onClick={() => setInstantSend((v) => !v)}
                className={`shrink-0 rounded-xl px-2.5 py-2 text-xs font-medium transition cursor-pointer ${
                  instantSend
                    ? "bg-[#3B82F6]/20 text-[#3B82F6] ring-1 ring-[#3B82F6]/50"
                    : "bg-[#272A32] text-[#D1D5DB]"
                }`}
              >
                {instantSend ? "即时发送" : "手动发送"}
              </button>

              <button
                type="button"
                disabled={ctx.viewOnly}
                onClick={handleImeSubmit}
                className="flex shrink-0 items-center gap-1 rounded-xl bg-[#3B82F6] px-3.5 py-2 text-xs font-semibold text-white active:opacity-85 disabled:opacity-45 cursor-pointer"
              >
                <Send className="h-3.5 w-3.5" />
                发送
              </button>
            </div>
          </div>
        )}

        {/* Tab 2: 快捷键 (Ref 150) */}
        {activeTab === "shortcuts" && (
          <div className="bg-[#12141A] px-3 py-3">
            <div className="grid grid-flow-col grid-rows-2 auto-cols-[minmax(96px,1fr)] gap-2 overflow-x-auto pb-0.5">
              {/* First Tile: Blue 编辑 Button */}
              <button
                type="button"
                onClick={() => setEditingShortcuts(true)}
                className="flex h-[60px] flex-col items-center justify-center gap-1 rounded-xl text-[#3B82F6] transition active:bg-white/5 cursor-pointer"
              >
                <Pencil className="h-4 w-4" />
                <span className="text-[13px] font-medium">编辑</span>
              </button>

              {shortcutTiles.map((tile) => (
                <button
                  key={tile.id}
                  type="button"
                  disabled={ctx.viewOnly}
                  onClick={() => {
                    if (ctx.viewOnly) return;
                    if (tile.isMacro && tile.steps) {
                      ctx.client?.sendMacroSequence(tile.steps);
                    } else {
                      ctx.client?.sendShortcutCombo(tile.keys, tile.holdMs);
                    }
                    ctx.showToast(`已发送快捷键：${tile.comboText}`);
                  }}
                  className="flex h-[60px] flex-col items-center justify-center rounded-xl bg-[#272A32] px-2 text-center transition active:bg-[#3B82F6]/30 disabled:opacity-45 cursor-pointer"
                >
                  <span className="max-w-full truncate text-[12px] font-medium text-white">
                    {tile.comboText}
                  </span>
                  <span className="mt-0.5 max-w-full truncate text-[11px] text-[#9CA3AF]">
                    {tile.title}
                  </span>
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Tab 3: 电脑键盘 (Ref 151, 152 — 2-Page Swipe + Combo Mode) */}
        {activeTab === "pc_keyboard" && (
          <div
            onTouchStart={handleDeckTouchStart}
            onTouchEnd={handleDeckTouchEnd}
            className="flex flex-col gap-1.5 bg-[#12141A] px-2 pt-2 pb-2"
          >
            {/* Top Bar: 组合键模式 + 4 Wide Modifiers */}
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={handleToggleComboMode}
                className="flex h-9 shrink-0 items-center gap-1.5 px-1.5 text-[12px] font-medium text-[#E5E7EB] cursor-pointer"
              >
                <span
                  className={`flex h-4 w-4 items-center justify-center rounded border transition ${
                    comboMode
                      ? "border-[#3B82F6] bg-[#3B82F6] text-white"
                      : "border-white/70 bg-transparent"
                  }`}
                >
                  {comboMode && <Check className="h-3 w-3 stroke-[3]" />}
                </span>
                <span>组合键模式</span>
              </button>

              <div className="grid flex-1 grid-cols-4 gap-1.5">
                {MODIFIER_KEYS.map((mod) => {
                  const active =
                    latchedMods.includes(mod.code) || pressedKey === mod.code;
                  return (
                    <button
                      key={mod.code}
                      type="button"
                      disabled={ctx.viewOnly}
                      onClick={() => handleModifierTap(mod.code)}
                      className={`flex h-9 items-center justify-center rounded-lg text-[13px] font-medium transition cursor-pointer disabled:opacity-45 ${
                        active
                          ? "bg-[#3B82F6] text-white"
                          : "bg-[#272A32] text-[#E5E7EB] active:bg-[#3B82F6]/40"
                      }`}
                    >
                      {mod.isWin ? (
                        <svg
                          viewBox="0 0 16 16"
                          className="h-4 w-4 fill-current"
                          aria-label="Win"
                        >
                          <path d="M1 2.6L7.3 1.7v5.8H1V2.6zm7.1-1l6.9-1v6.9H8.1V1.6zM1 8.3h6.3v5.9L1 13.3V8.3zm7.1 0H15v6.8l-6.9-1V8.3z" />
                        </svg>
                      ) : (
                        mod.label
                      )}
                    </button>
                  );
                })}
              </div>
            </div>

            {/* 4 Key Rows */}
            <div className="flex flex-col gap-1.5">
              {currentRows.map((row, rowIdx) => {
                const isFlexFourthPage1 = keyboardPage === 0 && rowIdx === 3;
                return (
                  <div
                    key={`${keyboardPage}-${rowIdx}`}
                    className={
                      isFlexFourthPage1
                        ? "flex gap-1.5"
                        : "grid grid-cols-10 gap-1.5"
                    }
                  >
                    {row.map((k, keyIdx) => {
                      if (k.isSpacer) {
                        return <div key={`sp-${rowIdx}-${keyIdx}`} />;
                      }
                      const active =
                        pressedKey === k.code || latchedKeys.includes(k.code);
                      return (
                        <button
                          key={`${keyboardPage}-${rowIdx}-${k.code}`}
                          type="button"
                          disabled={ctx.viewOnly}
                          onClick={() => handlePcKeyTap(k)}
                          className={`${
                            isFlexFourthPage1 ? k.flex || "flex-1" : ""
                          } flex h-10 items-center justify-center rounded-lg font-medium transition cursor-pointer disabled:opacity-45 ${
                            active
                              ? "bg-[#3B82F6] text-white"
                              : "bg-[#272A32] text-[#E5E7EB] active:bg-[#3B82F6]/40"
                          }`}
                        >
                          {renderPcKeyContent(k)}
                        </button>
                      );
                    })}
                  </div>
                );
              })}
            </div>

            {/* Bottom 2-Dot Page Indicator */}
            <div className="mt-0.5 flex items-center justify-center gap-2 py-0.5">
              {[0, 1].map((p) => (
                <button
                  key={p}
                  type="button"
                  aria-label={`切换到第 ${p + 1} 页键盘`}
                  onClick={() => setKeyboardPage(p as 0 | 1)}
                  className={`h-1 w-5 rounded-full transition cursor-pointer ${
                    keyboardPage === p ? "bg-white" : "bg-white/30"
                  }`}
                />
              ))}
            </div>
          </div>
        )}
      </div>

      {editingShortcuts && (
        <ShortcutEditorModal
          shortcuts={ctx.shortcuts}
          onSave={ctx.saveShortcuts}
          onClose={() => setEditingShortcuts(false)}
        />
      )}
    </>
  );
};
