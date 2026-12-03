/// Extensible UU Floating Control Bar button registry.
/// Adding a new control button to the remote session HUD only requires adding
/// a variant to `HudActionId` and one entry to `default_hud_actions()`.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HudActionId {
    Quality,
    ViewOnly,
    VirtualKeyboard,
    Shortcuts,
    AppIsolation,
    Terminal,
    Privacy,
    Disconnect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudTone {
    Normal,
    Accent,
    Warning,
    Danger,
}

#[derive(Debug, Clone)]
pub struct HudAction {
    pub id: HudActionId,
    pub label: &'static str,
    pub short_tag: &'static str,
    pub tooltip: &'static str,
    pub tone: HudTone,
    pub supports_toggle_active: bool,
}

pub fn default_hud_actions() -> Vec<HudAction> {
    vec![
        HudAction {
            id: HudActionId::Quality,
            label: "画质与帧率",
            short_tag: "HD",
            tooltip: "切换弱网/均衡/局域网预设或自定义分辨率、码率、帧率与 HDR",
            tone: HudTone::Normal,
            supports_toggle_active: true,
        },
        HudAction {
            id: HudActionId::ViewOnly,
            label: "仅观看",
            short_tag: "VIEW",
            tooltip: "切换仅观看模式（开启后禁止向远端发送鼠标与键盘输入）",
            tone: HudTone::Warning,
            supports_toggle_active: true,
        },
        HudAction {
            id: HudActionId::VirtualKeyboard,
            label: "虚拟键盘",
            short_tag: "KB",
            tooltip: "打开虚拟全键盘发送组合键或特殊按键",
            tone: HudTone::Normal,
            supports_toggle_active: true,
        },
        HudAction {
            id: HudActionId::Shortcuts,
            label: "自定义快捷键",
            short_tag: "KEY",
            tooltip: "打开快捷组合键栏（Ctrl+Alt+Del、任务管理器、自定义宏）",
            tone: HudTone::Normal,
            supports_toggle_active: true,
        },
        HudAction {
            id: HudActionId::AppIsolation,
            label: "单应用隔离",
            short_tag: "APP",
            tooltip: "仅采集单个应用窗口或将应用移至独立屏幕",
            tone: HudTone::Accent,
            supports_toggle_active: true,
        },
        HudAction {
            id: HudActionId::Terminal,
            label: "远程终端",
            short_tag: "TTY",
            tooltip: "打开远端 PTY 终端面板",
            tone: HudTone::Normal,
            supports_toggle_active: true,
        },
        HudAction {
            id: HudActionId::Privacy,
            label: "隐私安全",
            short_tag: "SEC",
            tooltip: "远端防窥黑屏、禁键鼠、断开锁屏与自动解锁开关",
            tone: HudTone::Warning,
            supports_toggle_active: true,
        },
        HudAction {
            id: HudActionId::Disconnect,
            label: "断开",
            short_tag: "END",
            tooltip: "结束当前远控会话并返回设备列表",
            tone: HudTone::Danger,
            supports_toggle_active: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn hud_registry_ids_are_unique_and_complete() {
        let actions = default_hud_actions();
        assert_eq!(actions.len(), 8);
        let ids: HashSet<_> = actions.iter().map(|a| a.id).collect();
        assert_eq!(ids.len(), actions.len());
    }
}
