import { Crosshair, Hand, MousePointer2 } from "lucide-react";
import { registerFeature } from "../registry/featureRegistry";

export function registerInputModeFeature(): void {
  registerFeature({
    id: "input_mode",
    label: (ctx) => {
      if (ctx.platform === "android") {
        return ctx.mobileInputMode === "virtual_mouse" ? "虚拟鼠标" : "直触模式";
      }
      return ctx.relativeMouse ? "相对鼠标" : "绝对鼠标";
    },
    shortLabel: (ctx) =>
      ctx.platform === "android"
        ? ctx.mobileInputMode === "virtual_mouse"
          ? "虚拟鼠标"
          : "直触"
        : "相对鼠标",
    description: "桌面端切换相对/绝对鼠标，Android 端切换直触/抽象虚拟鼠标",
    icon: Crosshair,
    getIcon: (ctx) => {
      if (ctx.platform === "android") {
        return ctx.mobileInputMode === "virtual_mouse" ? MousePointer2 : Hand;
      }
      return Crosshair;
    },
    group: "input",
    platforms: ["desktop", "android", "popout"],
    order: 80,
    accent: (ctx) => (ctx.platform === "android" ? "cyan" : "amber"),
    isActive: (ctx) =>
      ctx.platform === "android"
        ? ctx.mobileInputMode === "virtual_mouse"
        : ctx.relativeMouse,
    badge: (ctx) =>
      ctx.platform === "android"
        ? ctx.mobileInputMode === "virtual_mouse"
          ? "鼠"
          : "触"
        : null,
    onClick: (ctx) => {
      if (ctx.platform === "android") {
        const next =
          ctx.mobileInputMode === "virtual_mouse" ? "touch" : "virtual_mouse";
        ctx.setMobileInputMode(next);
        ctx.showToast(
          next === "virtual_mouse"
            ? "已切换为抽象虚拟鼠标模式（左右中键 + 下侧拖移 + 双键滚动）"
            : "已切换为直触模式（点击左键 / 长按右键 / 双指滚屏缩放）",
        );
      } else {
        const next = !ctx.relativeMouse;
        ctx.setRelativeMouse(next);
        ctx.showToast(
          next ? "已开启相对鼠标模式（点击画面锁定指针）" : "已切回绝对指针模式",
        );
      }
    },
  });
}
