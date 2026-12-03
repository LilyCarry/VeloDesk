import { registerQualityFeature } from "./qualityFeature";
import { registerViewOnlyFeature } from "./viewOnlyFeature";
import { registerTerminalFeature } from "./terminalFeature";
import { registerAppIsolateFeature } from "./appIsolateFeature";
import { registerKeyboardFeature } from "./keyboardFeature";
import { registerShortcutsFeature } from "./shortcutsFeature";
import { registerPrivacyFeature } from "./privacyFeature";
import { registerInputModeFeature } from "./inputModeFeature";
import { registerClipboardFeature } from "./clipboardFeature";
import { registerTelemetryFeature } from "./telemetryFeature";
import { registerFullscreenFeature } from "./fullscreenFeature";
import { registerOrientationFeature } from "./orientationFeature";

let registered = false;

export function registerBuiltinFeatures(): void {
  if (registered) return;
  registered = true;

  // Adding a new feature button/popover/overlay is literally a 1-line registration:
  registerQualityFeature();
  registerViewOnlyFeature();
  registerTerminalFeature();
  registerAppIsolateFeature();
  registerKeyboardFeature();
  registerShortcutsFeature();
  registerPrivacyFeature();
  registerInputModeFeature();
  registerClipboardFeature();
  registerTelemetryFeature();
  registerFullscreenFeature();
  registerOrientationFeature();
}

export {
  registerQualityFeature,
  registerViewOnlyFeature,
  registerTerminalFeature,
  registerAppIsolateFeature,
  registerKeyboardFeature,
  registerShortcutsFeature,
  registerPrivacyFeature,
  registerInputModeFeature,
  registerClipboardFeature,
  registerTelemetryFeature,
  registerFullscreenFeature,
  registerOrientationFeature,
};
