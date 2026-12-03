import React, { useEffect, useState } from "react";
import {
  Plus,
  Trash2,
  X,
  Radio,
  ArrowUp,
  ArrowDown,
  Download,
  Upload,
} from "lucide-react";
import { MacroStep, ShortcutItem } from "../lib/types";

export interface ShortcutEditorModalProps {
  shortcuts: ShortcutItem[];
  onSave: (next: ShortcutItem[]) => void;
  onClose: () => void;
}

const COMMON_KEYS = [
  "ControlLeft",
  "ShiftLeft",
  "AltLeft",
  "MetaLeft",
  "Delete",
  "Escape",
  "Tab",
  "Enter",
  "Space",
  "PrintScreen",
  "F1",
  "F2",
  "F4",
  "F5",
  "F11",
  "F12",
  "KeyA",
  "KeyC",
  "KeyD",
  "KeyL",
  "KeyR",
  "KeyS",
  "KeyV",
  "KeyW",
  "KeyX",
  "KeyZ",
];

export const ShortcutEditorModal: React.FC<ShortcutEditorModalProps> = ({
  shortcuts,
  onSave,
  onClose,
}) => {
  const [items, setItems] = useState<ShortcutItem[]>(shortcuts);
  const [label, setLabel] = useState("");
  const [accent, setAccent] = useState("cyan");
  const [isMacro, setIsMacro] = useState(false);
  const [keys, setKeys] = useState<string[]>(["ControlLeft", "KeyC"]);
  const [holdMs, setHoldMs] = useState(50);
  const [steps, setSteps] = useState<MacroStep[]>([
    { keys: ["ControlLeft", "KeyC"], hold_ms: 50, delay_after_ms: 120 },
  ]);
  const [recording, setRecording] = useState(false);
  const [pinned, setPinned] = useState(true);

  useEffect(() => {
    if (!recording) return;
    const held = new Set<string>();
    const onDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      held.add(e.code);
      setKeys(Array.from(held));
    };
    const onUp = (e: KeyboardEvent) => {
      e.preventDefault();
      setRecording(false);
    };
    window.addEventListener("keydown", onDown, true);
    window.addEventListener("keyup", onUp, true);
    return () => {
      window.removeEventListener("keydown", onDown, true);
      window.removeEventListener("keyup", onUp, true);
    };
  }, [recording]);

  const handleAdd = (e: React.FormEvent) => {
    e.preventDefault();
    if (!label.trim()) return;
    const item: ShortcutItem = {
      id: `custom-${Date.now()}`,
      label: label.trim(),
      accent,
      is_macro: isMacro,
      keys: isMacro ? [] : keys,
      hold_ms: holdMs,
      steps: isMacro ? steps : [],
      pinned,
    };
    const next = [...items, item];
    setItems(next);
    onSave(next);
    setLabel("");
  };

  const toggleKeyInCombo = (code: string) => {
    setKeys((prev) =>
      prev.includes(code) ? prev.filter((k) => k !== code) : [...prev, code],
    );
  };

  const moveItem = (idx: number, dir: -1 | 1) => {
    const target = idx + dir;
    if (target < 0 || target >= items.length) return;
    const copy = [...items];
    const [moved] = copy.splice(idx, 1);
    copy.splice(target, 0, moved);
    setItems(copy);
    onSave(copy);
  };

  const removeItem = (id: string) => {
    const next = items.filter((i) => i.id !== id);
    setItems(next);
    onSave(next);
  };

  const togglePin = (id: string) => {
    const next = items.map((i) => (i.id === id ? { ...i, pinned: !i.pinned } : i));
    setItems(next);
    onSave(next);
  };

  const handleExport = () => {
    const blob = new Blob([JSON.stringify(items, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "velodesk-shortcuts.json";
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleImport = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    file.text().then((txt) => {
      try {
        const parsed = JSON.parse(txt);
        if (Array.isArray(parsed)) {
          setItems(parsed);
          onSave(parsed);
        }
      } catch {
        // ignore bad json
      }
    });
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      onMouseDown={(e) => e.stopPropagation()}
      onTouchStart={(e) => e.stopPropagation()}
    >
      <div className="uu-card flex max-h-[88vh] w-full max-w-3xl flex-col rounded-2xl p-5 shadow-2xl">
        <div className="flex items-center justify-between border-b border-white/10 pb-3">
          <div>
            <h3 className="text-base font-semibold text-white">自定义快捷键与宏序列编辑器</h3>
            <p className="text-xs text-slate-400">
              配置独立快捷键栏按钮，支持组合键实时录制与多步按键宏
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleExport}
              className="flex items-center gap-1 rounded-lg border border-white/10 bg-white/5 px-2.5 py-1 text-xs text-slate-300 hover:text-white cursor-pointer"
            >
              <Download className="h-3.5 w-3.5" />
              导出
            </button>
            <label className="flex cursor-pointer items-center gap-1 rounded-lg border border-white/10 bg-white/5 px-2.5 py-1 text-xs text-slate-300 hover:text-white">
              <Upload className="h-3.5 w-3.5" />
              导入
              <input
                type="file"
                accept="application/json"
                className="hidden"
                onChange={handleImport}
              />
            </label>
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white cursor-pointer"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        <div className="mt-4 grid flex-1 grid-cols-1 gap-5 overflow-y-auto md:grid-cols-12">
          {/* Existing list */}
          <div className="space-y-2 md:col-span-6">
            <h4 className="text-xs font-semibold text-slate-300">
              已有快捷键 ({items.length})
            </h4>
            <div className="space-y-1.5">
              {items.map((item, idx) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between rounded-xl border border-white/8 bg-[#0B0E14] px-3 py-2 text-xs"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate font-medium text-white">{item.label}</span>
                      {item.is_macro && (
                        <span className="rounded bg-purple-500/20 px-1.5 py-0.5 text-[10px] text-purple-300">
                          宏 {item.steps.length}步
                        </span>
                      )}
                    </div>
                    <p className="truncate font-mono text-[10px] text-slate-400">
                      {item.is_macro
                        ? item.steps.map((s) => s.keys.join("+")).join(" -> ")
                        : item.keys.join(" + ")}
                    </p>
                  </div>
                  <div className="ml-2 flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => togglePin(item.id)}
                      className={`rounded px-1.5 py-0.5 text-[10px] cursor-pointer ${
                        item.pinned
                          ? "bg-[#00D4B8]/20 text-[#00D4B8]"
                          : "bg-white/5 text-slate-400"
                      }`}
                    >
                      {item.pinned ? "固定栏" : "已隐藏"}
                    </button>
                    <button
                      type="button"
                      onClick={() => moveItem(idx, -1)}
                      className="p-1 text-slate-400 hover:text-white cursor-pointer"
                    >
                      <ArrowUp className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => moveItem(idx, 1)}
                      className="p-1 text-slate-400 hover:text-white cursor-pointer"
                    >
                      <ArrowDown className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => removeItem(item.id)}
                      className="p-1 text-slate-500 hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>

          {/* New shortcut form */}
          <form
            onSubmit={handleAdd}
            className="space-y-3 rounded-xl border border-white/8 bg-[#0B0E14] p-4 md:col-span-6"
          >
            <h4 className="text-xs font-semibold text-white">新建快捷键 / 宏</h4>
            <div className="grid grid-cols-2 gap-2 text-xs">
              <div>
                <label className="mb-1 block text-slate-400">显示名称</label>
                <input
                  value={label}
                  onChange={(e) => setLabel(e.target.value)}
                  placeholder="例如：重启终端 / Win+R"
                  className="w-full rounded-lg border border-white/10 bg-[#131822] px-2.5 py-1.5 text-white outline-none focus:border-[#00D4B8]"
                  required
                />
              </div>
              <div>
                <label className="mb-1 block text-slate-400">标签色彩</label>
                <select
                  value={accent}
                  onChange={(e) => setAccent(e.target.value)}
                  className="w-full rounded-lg border border-white/10 bg-[#131822] px-2.5 py-1.5 text-white outline-none"
                >
                  <option value="cyan">青蓝（常用）</option>
                  <option value="amber">琥珀（系统）</option>
                  <option value="rose">洋红（高危）</option>
                  <option value="slate">中性灰</option>
                </select>
              </div>
            </div>

            <div className="flex items-center justify-between text-xs">
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => setIsMacro(false)}
                  className={`rounded-lg px-2.5 py-1 cursor-pointer ${
                    !isMacro ? "bg-[#00D4B8]/20 text-[#00D4B8]" : "bg-white/5 text-slate-400"
                  }`}
                >
                  单次组合键
                </button>
                <button
                  type="button"
                  onClick={() => setIsMacro(true)}
                  className={`rounded-lg px-2.5 py-1 cursor-pointer ${
                    isMacro ? "bg-[#00D4B8]/20 text-[#00D4B8]" : "bg-white/5 text-slate-400"
                  }`}
                >
                  多步宏序列
                </button>
              </div>
              <label className="flex items-center gap-1.5 text-slate-300">
                <input
                  type="checkbox"
                  checked={pinned}
                  onChange={(e) => setPinned(e.target.checked)}
                />
                固定到快捷栏
              </label>
            </div>

            {!isMacro ? (
              <div className="space-y-2">
                <div className="flex items-center justify-between">
                  <span className="text-[11px] text-slate-400">
                    当前组合:{" "}
                    <span className="font-mono text-[#00D4B8]">
                      {keys.join(" + ") || "未选择"}
                    </span>
                  </span>
                  <button
                    type="button"
                    onClick={() => setRecording(!recording)}
                    className={`flex items-center gap-1 rounded-lg px-2.5 py-1 text-[11px] cursor-pointer ${
                      recording
                        ? "bg-rose-500/25 text-rose-300 animate-pulse"
                        : "bg-white/10 text-slate-200 hover:bg-[#00D4B8]/20"
                    }`}
                  >
                    <Radio className="h-3 w-3" />
                    {recording ? "请按下组合键..." : "实时录制"}
                  </button>
                </div>

                <div className="flex flex-wrap gap-1">
                  {COMMON_KEYS.map((code) => (
                    <button
                      key={code}
                      type="button"
                      onClick={() => toggleKeyInCombo(code)}
                      className={`rounded border px-1.5 py-0.5 font-mono text-[10px] cursor-pointer ${
                        keys.includes(code)
                          ? "border-[#00D4B8] bg-[#00D4B8]/20 text-[#00D4B8]"
                          : "border-white/10 bg-[#131822] text-slate-400"
                      }`}
                    >
                      {code.replace("Left", "").replace("Key", "")}
                    </button>
                  ))}
                </div>

                <div className="flex items-center gap-2 text-xs">
                  <span className="text-slate-400">按住时长 (ms):</span>
                  <input
                    type="number"
                    min={15}
                    max={1500}
                    value={holdMs}
                    onChange={(e) => setHoldMs(Number(e.target.value) || 50)}
                    className="w-20 rounded-lg border border-white/10 bg-[#131822] px-2 py-1 text-white"
                  />
                </div>
              </div>
            ) : (
              <div className="space-y-2 text-xs">
                {steps.map((st, i) => (
                  <div key={i} className="flex items-center gap-2 rounded-lg bg-[#131822] p-2">
                    <span className="text-slate-500">#{i + 1}</span>
                    <input
                      value={st.keys.join("+")}
                      onChange={(e) => {
                        const next = [...steps];
                        next[i] = {
                          ...st,
                          keys: e.target.value
                            .split("+")
                            .map((s) => s.trim())
                            .filter(Boolean),
                        };
                        setSteps(next);
                      }}
                      placeholder="ControlLeft+KeyC"
                      className="flex-1 rounded border border-white/10 bg-[#0B0E14] px-2 py-1 font-mono text-[11px] text-white"
                    />
                    <input
                      type="number"
                      value={st.delay_after_ms}
                      onChange={(e) => {
                        const next = [...steps];
                        next[i] = { ...st, delay_after_ms: Number(e.target.value) || 0 };
                        setSteps(next);
                      }}
                      title="步后延迟 ms"
                      className="w-16 rounded border border-white/10 bg-[#0B0E14] px-1.5 py-1 font-mono text-[11px] text-white"
                    />
                  </div>
                ))}
                <button
                  type="button"
                  onClick={() =>
                    setSteps([
                      ...steps,
                      { keys: ["Enter"], hold_ms: 40, delay_after_ms: 80 },
                    ])
                  }
                  className="flex items-center gap-1 text-[11px] text-[#00D4B8] hover:underline cursor-pointer"
                >
                  <Plus className="h-3 w-3" />
                  追加步骤
                </button>
              </div>
            )}

            <button
              type="submit"
              className="uu-btn-primary flex w-full items-center justify-center gap-1.5 rounded-xl py-2 text-xs cursor-pointer"
            >
              <Plus className="h-3.5 w-3.5" />
              添加到快捷栏
            </button>
          </form>
        </div>
      </div>
    </div>
  );
};
