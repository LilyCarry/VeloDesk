import React, { useCallback, useEffect, useRef, useState } from "react";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import {
  Minus,
  Plus,
  SquareTerminal,
  Terminal,
  Trash2,
  X,
  OctagonX,
} from "lucide-react";
import {
  FeatureOverlayProps,
  registerFeature,
} from "../registry/featureRegistry";
import { DraggablePanel } from "../ui";

interface TermTab {
  id: string;
  label: string;
  shell: string | null;
  exitedCode: number | null;
}

let tabCounter = 1;

const TerminalOverlay: React.FC<FeatureOverlayProps> = ({ ctx, onClose }) => {
  const isMobile = ctx.platform === "android";
  const [tabs, setTabs] = useState<TermTab[]>([]);
  const [activeTabId, setActiveTabId] = useState<string | null>(null);
  const [shellChoice, setShellChoice] = useState<string>("default");
  const [fontSize, setFontSize] = useState<number>(isMobile ? 12 : 13);

  const hostRef = useRef<HTMLDivElement | null>(null);
  const termsRef = useRef<
    Map<
      string,
      {
        term: XTerm;
        fit: FitAddon;
        container: HTMLDivElement;
        opened: boolean;
      }
    >
  >(new Map());

  const createTab = useCallback(
    (shellOverride?: string) => {
      const id = `term-${Date.now().toString(36)}-${tabCounter++}`;
      const chosen = shellOverride ?? shellChoice;
      const shell = chosen === "default" ? null : chosen;
      const label =
        shell === "powershell"
          ? "PowerShell"
          : shell === "cmd"
            ? "CMD"
            : shell === "bash"
              ? "Bash"
              : `终端 #${tabCounter - 1}`;

      setTabs((prev) => [...prev, { id, label, shell, exitedCode: null }]);
      setActiveTabId(id);
    },
    [shellChoice],
  );

  // Create first tab on mount
  useEffect(() => {
    if (tabs.length === 0) {
      createTab();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Subscribe to backend term_output / term_exit
  useEffect(() => {
    return ctx.subscribeTermEvents({
      onOutput: ({ term_id, data }) => {
        const entry = termsRef.current.get(term_id);
        entry?.term.write(data);
      },
      onExit: ({ term_id, code }) => {
        const entry = termsRef.current.get(term_id);
        entry?.term.writeln(`\r\n\x1b[33m[进程已退出，退出码 ${code}]\x1b[0m`);
        setTabs((prev) =>
          prev.map((t) => (t.id === term_id ? { ...t, exitedCode: code } : t)),
        );
      },
    });
  }, [ctx]);

  // Mount / show xterm instances for each tab
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;

    for (const tab of tabs) {
      let entry = termsRef.current.get(tab.id);
      if (!entry) {
        const container = document.createElement("div");
        container.style.width = "100%";
        container.style.height = "100%";
        container.style.display = tab.id === activeTabId ? "block" : "none";
        host.appendChild(container);

        const term = new XTerm({
          cursorBlink: true,
          fontSize,
          fontFamily:
            '"JetBrains Mono", "Cascadia Code", Consolas, "Courier New", monospace',
          theme: {
            background: "#0B0E14",
            foreground: "#EDF2F7",
            cursor: "#00D4B8",
            cursorAccent: "#0B0E14",
            selectionBackground: "rgba(0, 212, 184, 0.3)",
            cyan: "#00D4B8",
            brightCyan: "#18B8FF",
          },
          convertEol: false,
        });
        const fit = new FitAddon();
        term.loadAddon(fit);
        term.open(container);
        fit.fit();

        term.onData((data) => {
          ctx.client?.termInput(tab.id, data);
        });

        term.onResize(({ cols, rows }) => {
          ctx.client?.termResize(tab.id, cols, rows);
        });

        const cols = Math.max(20, term.cols || 80);
        const rows = Math.max(8, term.rows || 24);
        ctx.client?.termOpen(tab.id, cols, rows, tab.shell);

        entry = { term, fit, container, opened: true };
        termsRef.current.set(tab.id, entry);
      }

      entry.container.style.display = tab.id === activeTabId ? "block" : "none";
      if (tab.id === activeTabId) {
        try {
          entry.fit.fit();
          entry.term.focus();
        } catch {
          // ignore fit race
        }
      }
    }

    // Cleanup removed tabs
    const validIds = new Set(tabs.map((t) => t.id));
    for (const [id, entry] of termsRef.current.entries()) {
      if (!validIds.has(id)) {
        ctx.client?.termClose(id);
        entry.term.dispose();
        entry.container.remove();
        termsRef.current.delete(id);
      }
    }
  }, [tabs, activeTabId, ctx.client, fontSize]);

  // Apply fontSize changes cleanly
  useEffect(() => {
    for (const entry of termsRef.current.values()) {
      entry.term.options.fontSize = fontSize;
      try {
        entry.fit.fit();
      } catch {
        // ignore
      }
    }
  }, [fontSize]);

  // ResizeObserver for fit addon
  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const ro = new ResizeObserver(() => {
      if (!activeTabId) return;
      const entry = termsRef.current.get(activeTabId);
      if (entry) {
        try {
          entry.fit.fit();
        } catch {
          // ignore
        }
      }
    });
    ro.observe(host);
    return () => ro.disconnect();
  }, [activeTabId]);

  // Dispose all PTYs when overlay closes
  useEffect(() => {
    const client = ctx.client;
    const map = termsRef.current;
    return () => {
      for (const [id, entry] of map.entries()) {
        client?.termClose(id);
        entry.term.dispose();
        entry.container.remove();
      }
      map.clear();
    };
  }, [ctx.client]);

  const closeTab = (id: string) => {
    const next = tabs.filter((t) => t.id !== id);
    setTabs(next);
    if (activeTabId === id) {
      setActiveTabId(next[next.length - 1]?.id ?? null);
    }
    if (next.length === 0) {
      onClose();
    }
  };

  const sendCtrlC = () => {
    if (!activeTabId) return;
    ctx.client?.termInput(activeTabId, "\x03");
  };

  const clearActive = () => {
    if (!activeTabId) return;
    termsRef.current.get(activeTabId)?.term.clear();
  };

  return (
    <DraggablePanel
      title="远程交互终端 (PTY)"
      icon={SquareTerminal}
      initialX={96}
      initialY={84}
      pinnedMobile={isMobile}
      widthClass="w-[780px] max-w-[96vw]"
      heightClass="h-[480px] max-h-[82vh]"
      onClose={onClose}
      headerActions={
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={sendCtrlC}
            title="发送 Ctrl+C 中断"
            className="flex items-center gap-1 rounded-lg border border-amber-400/35 bg-amber-400/12 px-2 py-0.5 text-[11px] text-amber-200 hover:bg-amber-400/25 cursor-pointer"
          >
            <OctagonX className="h-3 w-3" />
            Ctrl+C
          </button>
          <button
            type="button"
            onClick={clearActive}
            title="清屏"
            className="rounded-lg border border-white/10 bg-white/5 p-1 text-slate-300 hover:text-white cursor-pointer"
          >
            <Trash2 className="h-3.5 w-3.5" />
          </button>
          <div className="flex items-center rounded-lg border border-white/10 bg-white/5 px-1">
            <button
              type="button"
              onClick={() => setFontSize((s) => Math.max(10, s - 1))}
              className="p-0.5 text-slate-300 hover:text-white cursor-pointer"
              title="缩小字号"
            >
              <Minus className="h-3 w-3" />
            </button>
            <span className="px-1 font-mono text-[10px] text-slate-300 tabular-nums">
              {fontSize}
            </span>
            <button
              type="button"
              onClick={() => setFontSize((s) => Math.min(22, s + 1))}
              className="p-0.5 text-slate-300 hover:text-white cursor-pointer"
              title="放大字号"
            >
              <Plus className="h-3 w-3" />
            </button>
          </div>
        </div>
      }
    >
      {/* Multi-Tab Header */}
      <div className="mb-2 flex items-center justify-between gap-2 overflow-x-auto">
        <div className="flex items-center gap-1">
          {tabs.map((tab) => {
            const active = tab.id === activeTabId;
            return (
              <div
                key={tab.id}
                onClick={() => setActiveTabId(tab.id)}
                className={`flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] cursor-pointer ${
                  active
                    ? "border-[#00D4B8]/50 bg-[#00D4B8]/15 text-[#00D4B8]"
                    : "border-white/8 bg-[#0B0E14] text-slate-400 hover:text-slate-200"
                }`}
              >
                <Terminal className="h-3 w-3" />
                <span className="whitespace-nowrap">{tab.label}</span>
                {tab.exitedCode !== null && (
                  <span className="rounded bg-rose-500/20 px-1 font-mono text-[9px] text-rose-300">
                    exit {tab.exitedCode}
                  </span>
                )}
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    closeTab(tab.id);
                  }}
                  className="rounded p-0.5 text-slate-400 hover:bg-white/10 hover:text-white cursor-pointer"
                >
                  <X className="h-3 w-3" />
                </button>
              </div>
            );
          })}
        </div>

        <div className="flex shrink-0 items-center gap-1">
          <select
            value={shellChoice}
            onChange={(e) => setShellChoice(e.target.value)}
            className="rounded-lg border border-white/10 bg-[#0B0E14] px-2 py-1 text-[11px] text-slate-300 outline-none"
          >
            <option value="default">默认 Shell</option>
            <option value="powershell">PowerShell</option>
            <option value="cmd">CMD</option>
            <option value="bash">Bash</option>
          </select>
          <button
            type="button"
            onClick={() => createTab()}
            className="flex items-center gap-1 rounded-lg border border-[#00D4B8]/40 bg-[#00D4B8]/15 px-2 py-1 text-[11px] text-[#00D4B8] hover:bg-[#00D4B8]/25 cursor-pointer"
          >
            <Plus className="h-3 w-3" />
            新建
          </button>
        </div>
      </div>

      {/* Xterm Mount Host */}
      <div
        ref={hostRef}
        onKeyDown={(e) => e.stopPropagation()}
        onKeyUp={(e) => e.stopPropagation()}
        className="velodesk-xterm-host min-h-[260px] flex-1 overflow-hidden rounded-xl border border-white/10 bg-[#0B0E14]"
      />
    </DraggablePanel>
  );
};

export function registerTerminalFeature(): void {
  registerFeature({
    id: "terminal",
    label: "远程终端",
    shortLabel: "终端",
    description: "打开独立交互式远程 PTY 终端，支持多标签页",
    icon: SquareTerminal,
    group: "tools",
    platforms: ["desktop", "android", "popout"],
    order: 30,
    isActive: (ctx) => Boolean(ctx.openOverlays.terminal),
    onClick: (ctx) => ctx.toggleOverlay("terminal"),
    OverlayComponent: TerminalOverlay,
  });
}
