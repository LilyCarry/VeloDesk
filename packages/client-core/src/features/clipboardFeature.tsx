import { Clipboard } from "lucide-react";
import { registerFeature } from "../registry/featureRegistry";

export function registerClipboardFeature(): void {
  registerFeature({
    id: "clipboard",
    label: "剪贴板",
    shortLabel: "剪贴板",
    description: "同步本机与远程主机剪贴板文本",
    icon: Clipboard,
    group: "tools",
    platforms: ["desktop", "android", "popout"],
    order: 90,
    onClick: (ctx) => {
      void ctx.syncClipboard();
    },
  });
}
