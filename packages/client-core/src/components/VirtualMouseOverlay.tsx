import React, { useCallback, useEffect, useRef, useState } from "react";
import { ArrowUpDown, Move } from "lucide-react";

export interface VirtualMouseOverlayProps {
  cursorScreenX: number;
  cursorScreenY: number;
  viewportWidth: number;
  viewportHeight: number;
  viewOnly?: boolean;
  onMoveCursorByDelta: (dxScreen: number, dyScreen: number) => void;
  onMouseButton: (button: "left" | "right" | "middle", down: boolean) => void;
  onMouseWheel: (deltaX: number, deltaY: number) => void;
}

const MOUSE_W = 112;
const MOUSE_H = 148;
const CHORD_WINDOW_MS = 45;

export const VirtualMouseOverlay: React.FC<VirtualMouseOverlayProps> = ({
  cursorScreenX,
  cursorScreenY,
  viewportWidth,
  viewportHeight,
  viewOnly = false,
  onMoveCursorByDelta,
  onMouseButton,
  onMouseWheel,
}) => {
  const [leftPressed, setLeftPressed] = useState(false);
  const [rightPressed, setRightPressed] = useState(false);
  const [middlePressed, setMiddlePressed] = useState(false);
  const [gripActive, setGripActive] = useState(false);
  const [dualScrollActive, setDualScrollActive] = useState(false);

  const stateRef = useRef({
    leftTouchId: null as number | null,
    rightTouchId: null as number | null,
    middleTouchId: null as number | null,
    gripTouchId: null as number | null,
    leftDownSent: false,
    rightDownSent: false,
    leftTimer: null as number | null,
    rightTimer: null as number | null,
    dualScroll: false,
    dualLastLeftY: 0,
    dualLastRightY: 0,
    leftLastX: 0,
    leftLastY: 0,
    rightLastX: 0,
    rightLastY: 0,
    middleLastX: 0,
    middleLastY: 0,
    gripLastX: 0,
    gripLastY: 0,
    mouseGripPointerId: null as number | null,
    tapReleaseTimers: [] as number[],
  });

  const scheduleTapRelease = (button: "left" | "right") => {
    const st = stateRef.current;
    const timer = window.setTimeout(() => {
      st.tapReleaseTimers = st.tapReleaseTimers.filter((id) => id !== timer);
      onMouseButton(button, false);
    }, 35);
    st.tapReleaseTimers.push(timer);
  };

  const onMouseButtonRef = useRef(onMouseButton);
  onMouseButtonRef.current = onMouseButton;

  const resetAllTouches = useCallback(() => {
    const st = stateRef.current;
    if (st.leftTimer !== null) {
      clearTimeout(st.leftTimer);
      st.leftTimer = null;
    }
    if (st.rightTimer !== null) {
      clearTimeout(st.rightTimer);
      st.rightTimer = null;
    }
    for (const tid of st.tapReleaseTimers) {
      clearTimeout(tid);
    }
    st.tapReleaseTimers = [];
    if (st.leftDownSent) {
      onMouseButtonRef.current("left", false);
      st.leftDownSent = false;
    }
    if (st.rightDownSent) {
      onMouseButtonRef.current("right", false);
      st.rightDownSent = false;
    }
    if (st.middleTouchId !== null) {
      onMouseButtonRef.current("middle", false);
    }
    st.leftTouchId = null;
    st.rightTouchId = null;
    st.middleTouchId = null;
    st.gripTouchId = null;
    st.dualScroll = false;
    setLeftPressed(false);
    setRightPressed(false);
    setMiddlePressed(false);
    setGripActive(false);
    setDualScrollActive(false);
  }, []);

  // Cleanup any held buttons/timers on unmount, blur, backgrounding, or viewOnly toggle
  useEffect(() => {
    if (!viewOnly) return;
    resetAllTouches();
  }, [viewOnly, resetAllTouches]);

  useEffect(() => {
    const onBlur = () => resetAllTouches();
    const onVisibility = () => {
      if (document.visibilityState === "hidden") {
        resetAllTouches();
      }
    };
    window.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", onVisibility);
      resetAllTouches();
    };
  }, [resetAllTouches]);

  const enterDualScroll = (leftY: number, rightY: number) => {
    const st = stateRef.current;
    if (st.leftTimer !== null) {
      clearTimeout(st.leftTimer);
      st.leftTimer = null;
    }
    if (st.rightTimer !== null) {
      clearTimeout(st.rightTimer);
      st.rightTimer = null;
    }
    if (st.leftDownSent) {
      onMouseButton("left", false);
      st.leftDownSent = false;
    }
    if (st.rightDownSent) {
      onMouseButton("right", false);
      st.rightDownSent = false;
    }
    st.dualScroll = true;
    st.dualLastLeftY = leftY;
    st.dualLastRightY = rightY;
    setDualScrollActive(true);
  };

  // --- LEFT ZONE TOUCH HANDLERS ---
  const handleLeftTouchStart = (e: React.TouchEvent) => {
    e.stopPropagation();
    if (viewOnly) return;
    const t = e.changedTouches[0];
    if (!t) return;
    const st = stateRef.current;
    st.leftTouchId = t.identifier;
    st.leftLastX = t.clientX;
    st.leftLastY = t.clientY;
    st.dualLastLeftY = t.clientY;
    setLeftPressed(true);

    if (st.rightTouchId !== null) {
      const rightStillActive = Array.from(e.touches).some(
        (c) => c.identifier === st.rightTouchId,
      );
      if (rightStillActive) {
        enterDualScroll(t.clientY, st.dualLastRightY || t.clientY);
        return;
      }
      if (st.rightTimer !== null) {
        clearTimeout(st.rightTimer);
        st.rightTimer = null;
      }
      if (st.rightDownSent) {
        onMouseButton("right", false);
        st.rightDownSent = false;
      }
      st.rightTouchId = null;
      setRightPressed(false);
    }

    st.leftTimer = window.setTimeout(() => {
      st.leftTimer = null;
      if (!st.dualScroll && st.leftTouchId !== null) {
        st.leftDownSent = true;
        onMouseButton("left", true);
      }
    }, CHORD_WINDOW_MS);
  };

  const handleLeftTouchMove = (e: React.TouchEvent) => {
    e.stopPropagation();
    const st = stateRef.current;
    if (st.leftTouchId === null) return;
    const t = Array.from(e.changedTouches).find((c) => c.identifier === st.leftTouchId);
    if (!t) return;
    if (st.dualScroll) {
      const dy = t.clientY - st.dualLastLeftY;
      st.dualLastLeftY = t.clientY;
      if (Math.abs(dy) >= 1) {
        onMouseWheel(0, dy * 1.6);
      }
      return;
    }
    if (viewOnly) return;
    const dx = t.clientX - st.leftLastX;
    const dy = t.clientY - st.leftLastY;
    st.leftLastX = t.clientX;
    st.leftLastY = t.clientY;
    if (Math.abs(dx) >= 0.5 || Math.abs(dy) >= 0.5) {
      if (st.leftTimer !== null) {
        clearTimeout(st.leftTimer);
        st.leftTimer = null;
        if (!st.leftDownSent) {
          st.leftDownSent = true;
          onMouseButton("left", true);
        }
      }
      onMoveCursorByDelta(dx, dy);
    }
  };

  const handleLeftTouchEnd = (e: React.TouchEvent) => {
    e.stopPropagation();
    const st = stateRef.current;
    const ended = Array.from(e.changedTouches).some(
      (c) => c.identifier === st.leftTouchId,
    );
    if (!ended) return;

    const wasPending = st.leftTimer !== null;
    if (st.leftTimer !== null) {
      clearTimeout(st.leftTimer);
      st.leftTimer = null;
    }

    if (!st.dualScroll && !viewOnly) {
      if (wasPending) {
        // Fast tap: fire down + up cleanly
        onMouseButton("left", true);
        scheduleTapRelease("left");
      } else if (st.leftDownSent) {
        onMouseButton("left", false);
        st.leftDownSent = false;
      }
    }

    st.leftTouchId = null;
    setLeftPressed(false);
    if (st.rightTouchId === null) {
      st.dualScroll = false;
      setDualScrollActive(false);
    }
    if (e.touches.length === 0) {
      resetAllTouches();
    }
  };

  // --- RIGHT ZONE TOUCH HANDLERS ---
  const handleRightTouchStart = (e: React.TouchEvent) => {
    e.stopPropagation();
    if (viewOnly) return;
    const t = e.changedTouches[0];
    if (!t) return;
    const st = stateRef.current;
    st.rightTouchId = t.identifier;
    st.rightLastX = t.clientX;
    st.rightLastY = t.clientY;
    st.dualLastRightY = t.clientY;
    setRightPressed(true);

    if (st.leftTouchId !== null) {
      const leftStillActive = Array.from(e.touches).some(
        (c) => c.identifier === st.leftTouchId,
      );
      if (leftStillActive) {
        enterDualScroll(st.dualLastLeftY || t.clientY, t.clientY);
        return;
      }
      if (st.leftTimer !== null) {
        clearTimeout(st.leftTimer);
        st.leftTimer = null;
      }
      if (st.leftDownSent) {
        onMouseButton("left", false);
        st.leftDownSent = false;
      }
      st.leftTouchId = null;
      setLeftPressed(false);
    }

    st.rightTimer = window.setTimeout(() => {
      st.rightTimer = null;
      if (!st.dualScroll && st.rightTouchId !== null) {
        st.rightDownSent = true;
        onMouseButton("right", true);
      }
    }, CHORD_WINDOW_MS);
  };

  const handleRightTouchMove = (e: React.TouchEvent) => {
    e.stopPropagation();
    const st = stateRef.current;
    if (st.rightTouchId === null) return;
    const t = Array.from(e.changedTouches).find((c) => c.identifier === st.rightTouchId);
    if (!t) return;
    if (st.dualScroll) {
      const dy = t.clientY - st.dualLastRightY;
      st.dualLastRightY = t.clientY;
      if (Math.abs(dy) >= 1) {
        onMouseWheel(0, dy * 1.6);
      }
      return;
    }
    if (viewOnly) return;
    const dx = t.clientX - st.rightLastX;
    const dy = t.clientY - st.rightLastY;
    st.rightLastX = t.clientX;
    st.rightLastY = t.clientY;
    if (Math.abs(dx) >= 0.5 || Math.abs(dy) >= 0.5) {
      if (st.rightTimer !== null) {
        clearTimeout(st.rightTimer);
        st.rightTimer = null;
        if (!st.rightDownSent) {
          st.rightDownSent = true;
          onMouseButton("right", true);
        }
      }
      onMoveCursorByDelta(dx, dy);
    }
  };

  const handleRightTouchEnd = (e: React.TouchEvent) => {
    e.stopPropagation();
    const st = stateRef.current;
    const ended = Array.from(e.changedTouches).some(
      (c) => c.identifier === st.rightTouchId,
    );
    if (!ended) return;

    const wasPending = st.rightTimer !== null;
    if (st.rightTimer !== null) {
      clearTimeout(st.rightTimer);
      st.rightTimer = null;
    }

    if (!st.dualScroll && !viewOnly) {
      if (wasPending) {
        onMouseButton("right", true);
        scheduleTapRelease("right");
      } else if (st.rightDownSent) {
        onMouseButton("right", false);
        st.rightDownSent = false;
      }
    }

    st.rightTouchId = null;
    setRightPressed(false);
    if (st.leftTouchId === null) {
      st.dualScroll = false;
      setDualScrollActive(false);
    }
    if (e.touches.length === 0) {
      resetAllTouches();
    }
  };

  // --- MIDDLE BUTTON TOUCH HANDLERS ---
  const handleMiddleTouchStart = (e: React.TouchEvent) => {
    e.stopPropagation();
    if (viewOnly) return;
    const t = e.changedTouches[0];
    if (!t) return;
    const st = stateRef.current;
    st.middleTouchId = t.identifier;
    st.middleLastX = t.clientX;
    st.middleLastY = t.clientY;
    setMiddlePressed(true);
    onMouseButton("middle", true);
  };

  const handleMiddleTouchMove = (e: React.TouchEvent) => {
    e.stopPropagation();
    if (viewOnly) return;
    const st = stateRef.current;
    if (st.middleTouchId === null) return;
    const t = Array.from(e.changedTouches).find((c) => c.identifier === st.middleTouchId);
    if (!t) return;
    const dx = t.clientX - st.middleLastX;
    const dy = t.clientY - st.middleLastY;
    st.middleLastX = t.clientX;
    st.middleLastY = t.clientY;
    if (Math.abs(dx) >= 0.5 || Math.abs(dy) >= 0.5) {
      onMoveCursorByDelta(dx, dy);
    }
  };

  const handleMiddleTouchEnd = (e: React.TouchEvent) => {
    e.stopPropagation();
    const st = stateRef.current;
    const ended = Array.from(e.changedTouches).some(
      (c) => c.identifier === st.middleTouchId,
    );
    if (!ended) return;
    st.middleTouchId = null;
    setMiddlePressed(false);
    if (!viewOnly) {
      onMouseButton("middle", false);
    }
    if (e.touches.length === 0) {
      resetAllTouches();
    }
  };

  // --- BOTTOM GRIP ZONE TOUCH HANDLERS (MOVES CURSOR + MOUSE BODY TOGETHER) ---
  const handleGripTouchStart = (e: React.TouchEvent) => {
    e.stopPropagation();
    const t = e.changedTouches[0];
    if (!t) return;
    const st = stateRef.current;
    st.gripTouchId = t.identifier;
    st.gripLastX = t.clientX;
    st.gripLastY = t.clientY;
    setGripActive(true);
  };

  const handleGripTouchMove = (e: React.TouchEvent) => {
    e.stopPropagation();
    const st = stateRef.current;
    if (st.gripTouchId === null) return;
    const t = Array.from(e.changedTouches).find((c) => c.identifier === st.gripTouchId);
    if (!t) return;
    const dx = t.clientX - st.gripLastX;
    const dy = t.clientY - st.gripLastY;
    st.gripLastX = t.clientX;
    st.gripLastY = t.clientY;
    if (dx !== 0 || dy !== 0) {
      onMoveCursorByDelta(dx, dy);
    }
  };

  const handleGripTouchEnd = (e: React.TouchEvent) => {
    e.stopPropagation();
    const st = stateRef.current;
    const ended = Array.from(e.changedTouches).some(
      (c) => c.identifier === st.gripTouchId,
    );
    if (!ended) return;
    st.gripTouchId = null;
    setGripActive(false);
    if (e.touches.length === 0) {
      resetAllTouches();
    }
  };

  // --- POINTER FALLBACK FOR NON-TOUCH DESKTOP PREVIEW (?platform=android) ---
  const handleGripPointerDown = (e: React.PointerEvent) => {
    if (e.pointerType === "touch") return;
    e.stopPropagation();
    const st = stateRef.current;
    st.mouseGripPointerId = e.pointerId;
    st.gripLastX = e.clientX;
    st.gripLastY = e.clientY;
    setGripActive(true);
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  };

  const handleGripPointerMove = (e: React.PointerEvent) => {
    if (e.pointerType === "touch") return;
    const st = stateRef.current;
    if (st.mouseGripPointerId !== e.pointerId) return;
    e.stopPropagation();
    const dx = e.clientX - st.gripLastX;
    const dy = e.clientY - st.gripLastY;
    st.gripLastX = e.clientX;
    st.gripLastY = e.clientY;
    if (dx !== 0 || dy !== 0) {
      onMoveCursorByDelta(dx, dy);
    }
  };

  const handleGripPointerUp = (e: React.PointerEvent) => {
    if (e.pointerType === "touch") return;
    const st = stateRef.current;
    if (st.mouseGripPointerId !== e.pointerId) return;
    e.stopPropagation();
    st.mouseGripPointerId = null;
    setGripActive(false);
  };

  const handleButtonPointer = (
    button: "left" | "right" | "middle",
    down: boolean,
    e: React.PointerEvent,
  ) => {
    if (e.pointerType === "touch") return;
    e.stopPropagation();
    if (viewOnly) return;
    if (button === "left") setLeftPressed(down);
    if (button === "right") setRightPressed(down);
    if (button === "middle") setMiddlePressed(down);
    onMouseButton(button, down);
  };

  // Compute anchored body position right next to cursor arrow, keeping it reachable at screen edges
  let bodyX = cursorScreenX + 16;
  let bodyY = cursorScreenY + 20;
  if (viewportWidth > 0 && bodyX + MOUSE_W > viewportWidth - 8) {
    bodyX = Math.max(8, cursorScreenX - MOUSE_W - 12);
  }
  if (viewportHeight > 0 && bodyY + MOUSE_H > viewportHeight - 8) {
    bodyY = Math.max(8, cursorScreenY - MOUSE_H - 12);
  }

  return (
    <div className="velodesk-touch-none pointer-events-none absolute inset-0 z-20 overflow-hidden">
      {/* Crisp Remote Cursor Arrow anchored at exact click point */}
      <div
        style={{
          transform: `translate3d(${cursorScreenX}px, ${cursorScreenY}px, 0)`,
        }}
        className="pointer-events-none absolute top-0 left-0 will-change-transform"
      >
        <svg
          width="24"
          height="24"
          viewBox="0 0 24 24"
          fill="none"
          className="drop-shadow-[0_2px_6px_rgba(0,0,0,0.85)]"
        >
          <path
            d="M2.5 2L19.5 11.2L11.6 13.2L8.4 20.8L2.5 2Z"
            fill="#EDF2F7"
            stroke="#00D4B8"
            strokeWidth="1.75"
            strokeLinejoin="round"
          />
        </svg>
      </div>

      {/* Abstract Virtual Mouse Body (~112x148px) moving directly with the cursor */}
      <div
        style={{
          width: MOUSE_W,
          height: MOUSE_H,
          transform: `translate3d(${bodyX}px, ${bodyY}px, 0)`,
        }}
        className={`velodesk-touch-none pointer-events-auto absolute top-0 left-0 flex flex-col overflow-hidden rounded-t-[44px] rounded-b-[48px] border backdrop-blur-md transition-colors will-change-transform ${
          dualScrollActive
            ? "border-[#18B8FF] bg-[#0B1420]/85 shadow-[0_0_24px_rgba(24,184,255,0.45)]"
            : viewOnly
              ? "border-amber-400/40 bg-[#0F141D]/60 opacity-60"
              : "border-[#00D4B8]/45 bg-[#0F141D]/78 shadow-[0_12px_32px_rgba(0,0,0,0.68)]"
        }`}
      >
        {/* Upper Half: Left Zone + Middle Button + Right Zone */}
        <div className="relative flex h-[70px] w-full shrink-0 border-b border-white/15">
          {/* Left Zone (左侧) */}
          <div
            data-virtual-mouse-zone="left"
            onTouchStart={handleLeftTouchStart}
            onTouchMove={handleLeftTouchMove}
            onTouchEnd={handleLeftTouchEnd}
            onTouchCancel={handleLeftTouchEnd}
            onPointerDown={(e) => handleButtonPointer("left", true, e)}
            onPointerUp={(e) => handleButtonPointer("left", false, e)}
            className={`flex flex-1 flex-col items-center justify-center border-r border-white/10 pr-2 pt-2 transition-colors ${
              leftPressed || dualScrollActive
                ? "bg-[#00D4B8]/35 text-[#00D4B8]"
                : "bg-white/[0.03] text-slate-300"
            }`}
          >
            <span className="text-[11px] font-bold tracking-wide">左</span>
            <span className="font-mono text-[9px] opacity-70">L</span>
          </div>

          {/* Right Zone (右侧) */}
          <div
            data-virtual-mouse-zone="right"
            onTouchStart={handleRightTouchStart}
            onTouchMove={handleRightTouchMove}
            onTouchEnd={handleRightTouchEnd}
            onTouchCancel={handleRightTouchEnd}
            onPointerDown={(e) => handleButtonPointer("right", true, e)}
            onPointerUp={(e) => handleButtonPointer("right", false, e)}
            className={`flex flex-1 flex-col items-center justify-center pl-2 pt-2 transition-colors ${
              rightPressed || dualScrollActive
                ? "bg-[#00D4B8]/35 text-[#00D4B8]"
                : "bg-white/[0.03] text-slate-300"
            }`}
          >
            <span className="text-[11px] font-bold tracking-wide">右</span>
            <span className="font-mono text-[9px] opacity-70">R</span>
          </div>

          {/* Center Middle Button (中间中键) */}
          <div
            data-virtual-mouse-zone="middle"
            onTouchStart={handleMiddleTouchStart}
            onTouchMove={handleMiddleTouchMove}
            onTouchEnd={handleMiddleTouchEnd}
            onTouchCancel={handleMiddleTouchEnd}
            onPointerDown={(e) => handleButtonPointer("middle", true, e)}
            onPointerUp={(e) => handleButtonPointer("middle", false, e)}
            className={`absolute top-2.5 left-1/2 z-10 flex h-12 w-6 -translate-x-1/2 flex-col items-center justify-center gap-1 rounded-full border shadow-md transition-colors ${
              middlePressed || dualScrollActive
                ? "border-[#18B8FF] bg-[#18B8FF]/45 text-white"
                : "border-white/25 bg-[#162030]/95 text-[#00D4B8]"
            }`}
          >
            <span className="h-1 w-2.5 rounded-full bg-current opacity-80" />
            <span className="h-1 w-2.5 rounded-full bg-current opacity-80" />
            <span className="h-1 w-2.5 rounded-full bg-current opacity-80" />
          </div>
        </div>

        {/* Lower Half: Bottom Grip Zone (下侧按住移动) */}
        <div
          data-virtual-mouse-zone="grip"
          onTouchStart={handleGripTouchStart}
          onTouchMove={handleGripTouchMove}
          onTouchEnd={handleGripTouchEnd}
          onTouchCancel={handleGripTouchEnd}
          onPointerDown={handleGripPointerDown}
          onPointerMove={handleGripPointerMove}
          onPointerUp={handleGripPointerUp}
          onPointerCancel={handleGripPointerUp}
          className={`flex flex-1 flex-col items-center justify-center gap-1 px-2 transition-colors ${
            dualScrollActive
              ? "bg-[#18B8FF]/20 text-[#18B8FF]"
              : gripActive
                ? "bg-[#00D4B8]/25 text-[#00D4B8]"
                : "bg-[#0B0E14]/45 text-slate-300"
          }`}
        >
          {dualScrollActive ? (
            <>
              <ArrowUpDown className="h-4 w-4 animate-pulse" />
              <span className="text-[10px] font-semibold">双键滚动</span>
            </>
          ) : (
            <>
              <Move className="h-4 w-4 text-[#00D4B8]" />
              <span className="text-[10px] font-medium opacity-85">按住移动</span>
              <div className="mt-0.5 flex gap-1 opacity-45">
                <span className="h-1 w-1 rounded-full bg-[#00D4B8]" />
                <span className="h-1 w-1 rounded-full bg-[#00D4B8]" />
                <span className="h-1 w-1 rounded-full bg-[#00D4B8]" />
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
};
