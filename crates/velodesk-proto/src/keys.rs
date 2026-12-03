#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyMapping {
    pub code: &'static str,
    pub win_scan: u16,
    pub win_extended: bool,
    pub win_vk: u16,
    pub linux_code: u16,
}

const fn km(
    code: &'static str,
    win_scan: u16,
    win_extended: bool,
    win_vk: u16,
    linux_code: u16,
) -> KeyMapping {
    KeyMapping {
        code,
        win_scan,
        win_extended,
        win_vk,
        linux_code,
    }
}

/// Complete W3C KeyboardEvent.code -> Windows Set-1 scancode / VK & Linux input-event-codes table.
pub static KEY_TABLE: &[KeyMapping] = &[
    // Function & system row
    km("Escape", 0x01, false, 0x1B, 1),
    km("F1", 0x3B, false, 0x70, 59),
    km("F2", 0x3C, false, 0x71, 60),
    km("F3", 0x3D, false, 0x72, 61),
    km("F4", 0x3E, false, 0x73, 62),
    km("F5", 0x3F, false, 0x74, 63),
    km("F6", 0x40, false, 0x75, 64),
    km("F7", 0x41, false, 0x76, 65),
    km("F8", 0x42, false, 0x77, 66),
    km("F9", 0x43, false, 0x78, 67),
    km("F10", 0x44, false, 0x79, 68),
    km("F11", 0x57, false, 0x7A, 87),
    km("F12", 0x58, false, 0x7B, 88),
    km("PrintScreen", 0x37, true, 0x2C, 99),
    km("ScrollLock", 0x46, false, 0x91, 70),
    km("Pause", 0x45, false, 0x13, 119),

    // Number row
    km("Backquote", 0x29, false, 0xC0, 41),
    km("Digit1", 0x02, false, 0x31, 2),
    km("Digit2", 0x03, false, 0x32, 3),
    km("Digit3", 0x04, false, 0x33, 4),
    km("Digit4", 0x05, false, 0x34, 5),
    km("Digit5", 0x06, false, 0x35, 6),
    km("Digit6", 0x07, false, 0x36, 7),
    km("Digit7", 0x08, false, 0x37, 8),
    km("Digit8", 0x09, false, 0x38, 9),
    km("Digit9", 0x0A, false, 0x39, 10),
    km("Digit0", 0x0B, false, 0x30, 11),
    km("Minus", 0x0C, false, 0xBD, 12),
    km("Equal", 0x0D, false, 0xBB, 13),
    km("Backspace", 0x0E, false, 0x08, 14),

    // Top letter row
    km("Tab", 0x0F, false, 0x09, 15),
    km("KeyQ", 0x10, false, 0x51, 16),
    km("KeyW", 0x11, false, 0x57, 17),
    km("KeyE", 0x12, false, 0x45, 18),
    km("KeyR", 0x13, false, 0x52, 19),
    km("KeyT", 0x14, false, 0x54, 20),
    km("KeyY", 0x15, false, 0x59, 21),
    km("KeyU", 0x16, false, 0x55, 22),
    km("KeyI", 0x17, false, 0x49, 23),
    km("KeyO", 0x18, false, 0x4F, 24),
    km("KeyP", 0x19, false, 0x50, 25),
    km("BracketLeft", 0x1A, false, 0xDB, 26),
    km("BracketRight", 0x1B, false, 0xDD, 27),
    km("Backslash", 0x2B, false, 0xDC, 43),

    // Home row
    km("CapsLock", 0x3A, false, 0x14, 58),
    km("KeyA", 0x1E, false, 0x41, 30),
    km("KeyS", 0x1F, false, 0x53, 31),
    km("KeyD", 0x20, false, 0x44, 32),
    km("KeyF", 0x21, false, 0x46, 33),
    km("KeyG", 0x22, false, 0x47, 34),
    km("KeyH", 0x23, false, 0x48, 35),
    km("KeyJ", 0x24, false, 0x4A, 36),
    km("KeyK", 0x25, false, 0x4B, 37),
    km("KeyL", 0x26, false, 0x4C, 38),
    km("Semicolon", 0x27, false, 0xBA, 39),
    km("Quote", 0x28, false, 0xDE, 40),
    km("Enter", 0x1C, false, 0x0D, 28),

    // Bottom letter row
    km("ShiftLeft", 0x2A, false, 0xA0, 42),
    km("KeyZ", 0x2C, false, 0x5A, 44),
    km("KeyX", 0x2D, false, 0x58, 45),
    km("KeyC", 0x2E, false, 0x43, 46),
    km("KeyV", 0x2F, false, 0x56, 47),
    km("KeyB", 0x30, false, 0x42, 48),
    km("KeyN", 0x31, false, 0x4E, 49),
    km("KeyM", 0x32, false, 0x4D, 50),
    km("Comma", 0x33, false, 0xBC, 51),
    km("Period", 0x34, false, 0xBE, 52),
    km("Slash", 0x35, false, 0xBF, 53),
    km("ShiftRight", 0x36, false, 0xA1, 54),

    // Modifiers & Space
    km("ControlLeft", 0x1D, false, 0xA2, 29),
    km("MetaLeft", 0x5B, true, 0x5B, 125),
    km("AltLeft", 0x38, false, 0xA4, 56),
    km("Space", 0x39, false, 0x20, 57),
    km("AltRight", 0x38, true, 0xA5, 100),
    km("MetaRight", 0x5C, true, 0x5C, 126),
    km("ContextMenu", 0x5D, true, 0x5D, 127),
    km("ControlRight", 0x1D, true, 0xA3, 97),

    // Navigation cluster
    km("Insert", 0x52, true, 0x2D, 110),
    km("Home", 0x47, true, 0x24, 102),
    km("PageUp", 0x49, true, 0x21, 104),
    km("Delete", 0x53, true, 0x2E, 111),
    km("End", 0x4F, true, 0x23, 107),
    km("PageDown", 0x51, true, 0x22, 109),
    km("ArrowUp", 0x48, true, 0x26, 103),
    km("ArrowLeft", 0x4B, true, 0x25, 105),
    km("ArrowDown", 0x50, true, 0x28, 108),
    km("ArrowRight", 0x4D, true, 0x27, 106),

    // Numpad
    km("NumLock", 0x45, true, 0x90, 69),
    km("NumpadDivide", 0x35, true, 0x6F, 98),
    km("NumpadMultiply", 0x37, false, 0x6A, 55),
    km("NumpadSubtract", 0x4A, false, 0x6D, 74),
    km("Numpad7", 0x47, false, 0x67, 71),
    km("Numpad8", 0x48, false, 0x68, 72),
    km("Numpad9", 0x49, false, 0x69, 73),
    km("NumpadAdd", 0x4E, false, 0x6B, 78),
    km("Numpad4", 0x4B, false, 0x64, 75),
    km("Numpad5", 0x4C, false, 0x65, 76),
    km("Numpad6", 0x4D, false, 0x66, 77),
    km("Numpad1", 0x4F, false, 0x61, 79),
    km("Numpad2", 0x50, false, 0x62, 80),
    km("Numpad3", 0x51, false, 0x63, 81),
    km("NumpadEnter", 0x1C, true, 0x0D, 96),
    km("Numpad0", 0x52, false, 0x60, 82),
    km("NumpadDecimal", 0x53, false, 0x6E, 83),
];

/// Look up key mapping by W3C KeyboardEvent.code or friendly alias (e.g. "Ctrl", "Win", "Alt", "Shift", "Del").
pub fn lookup_key(code: &str) -> Option<&'static KeyMapping> {
    let normalized = match code {
        "Ctrl" | "Control" => "ControlLeft",
        "Shift" => "ShiftLeft",
        "Alt" => "AltLeft",
        "Win" | "Meta" | "Super" => "MetaLeft",
        "Del" => "Delete",
        "Esc" => "Escape",
        "PrtSc" => "PrintScreen",
        other => other,
    };
    KEY_TABLE.iter().find(|k| k.code == normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_standard_and_aliases() {
        let a = lookup_key("KeyA").unwrap();
        assert_eq!(a.win_scan, 0x1E);
        assert_eq!(a.linux_code, 30);

        let ctrl = lookup_key("Ctrl").unwrap();
        assert_eq!(ctrl.code, "ControlLeft");
        assert_eq!(ctrl.linux_code, 29);

        let del = lookup_key("Del").unwrap();
        assert_eq!(del.code, "Delete");
        assert!(del.win_extended);
        assert_eq!(del.linux_code, 111);

        assert!(lookup_key("NonExistentKey").is_none());
    }
}
