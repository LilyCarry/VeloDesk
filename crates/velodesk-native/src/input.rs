use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect};
use velodesk_proto::{ControlMessage, MouseButtonKind};

/// Fit a video stream with `src_aspect` (`width / height`) cleanly inside `container`
/// while preserving aspect ratio (centered letterboxing).
pub fn fit_video_rect(container: Rect, src_w: u32, src_h: u32) -> Rect {
    let cw = container.width().max(1.0);
    let ch = container.height().max(1.0);
    let aspect = if src_w > 0 && src_h > 0 {
        src_w as f32 / src_h as f32
    } else {
        16.0 / 9.0
    };

    let (w, h) = if cw / ch > aspect {
        let h = ch;
        (h * aspect, h)
    } else {
        let w = cw;
        (w, w / aspect)
    };
    Rect::from_center_size(container.center(), egui::vec2(w, h))
}

/// Convert a screen-space pointer coordinate to `[0.0, 1.0]` normalized coordinates
/// relative to `video_rect`. Returns `None` if pointer is outside `video_rect`.
pub fn pointer_to_norm(pos: Pos2, video_rect: Rect) -> Option<(f64, f64)> {
    if !video_rect.contains(pos) || video_rect.width() <= 0.0 || video_rect.height() <= 0.0 {
        return None;
    }
    let nx = ((pos.x - video_rect.left()) / video_rect.width()).clamp(0.0, 1.0) as f64;
    let ny = ((pos.y - video_rect.top()) / video_rect.height()).clamp(0.0, 1.0) as f64;
    Some((nx, ny))
}

pub fn pointer_button_to_kind(btn: PointerButton) -> MouseButtonKind {
    match btn {
        PointerButton::Primary => MouseButtonKind::Left,
        PointerButton::Secondary => MouseButtonKind::Right,
        PointerButton::Middle => MouseButtonKind::Middle,
        PointerButton::Extra1 => MouseButtonKind::Back,
        PointerButton::Extra2 => MouseButtonKind::Forward,
    }
}

/// Map `egui::Key` to W3C `KeyboardEvent.code` accepted by `velodesk_proto::keys::lookup_key`.
pub fn egui_key_to_w3c(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::Escape => "Escape",
        Key::F1 => "F1",
        Key::F2 => "F2",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F6 => "F6",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F10 => "F10",
        Key::F11 => "F11",
        Key::F12 => "F12",

        Key::Backtick => "Backquote",
        Key::Num0 => "Digit0",
        Key::Num1 => "Digit1",
        Key::Num2 => "Digit2",
        Key::Num3 => "Digit3",
        Key::Num4 => "Digit4",
        Key::Num5 => "Digit5",
        Key::Num6 => "Digit6",
        Key::Num7 => "Digit7",
        Key::Num8 => "Digit8",
        Key::Num9 => "Digit9",
        Key::Minus => "Minus",
        Key::Equals | Key::Plus => "Equal",
        Key::Backspace => "Backspace",

        Key::Tab => "Tab",
        Key::Q => "KeyQ",
        Key::W => "KeyW",
        Key::E => "KeyE",
        Key::R => "KeyR",
        Key::T => "KeyT",
        Key::Y => "KeyY",
        Key::U => "KeyU",
        Key::I => "KeyI",
        Key::O => "KeyO",
        Key::P => "KeyP",
        Key::OpenBracket => "BracketLeft",
        Key::CloseBracket => "BracketRight",
        Key::Backslash => "Backslash",

        Key::A => "KeyA",
        Key::S => "KeyS",
        Key::D => "KeyD",
        Key::F => "KeyF",
        Key::G => "KeyG",
        Key::H => "KeyH",
        Key::J => "KeyJ",
        Key::K => "KeyK",
        Key::L => "KeyL",
        Key::Semicolon => "Semicolon",
        Key::Quote => "Quote",
        Key::Enter => "Enter",

        Key::Z => "KeyZ",
        Key::X => "KeyX",
        Key::C => "KeyC",
        Key::V => "KeyV",
        Key::B => "KeyB",
        Key::N => "KeyN",
        Key::M => "KeyM",
        Key::Comma => "Comma",
        Key::Period => "Period",
        Key::Slash => "Slash",

        Key::Space => "Space",
        Key::Insert => "Insert",
        Key::Home => "Home",
        Key::PageUp => "PageUp",
        Key::Delete => "Delete",
        Key::End => "End",
        Key::PageDown => "PageDown",
        Key::ArrowUp => "ArrowUp",
        Key::ArrowLeft => "ArrowLeft",
        Key::ArrowDown => "ArrowDown",
        Key::ArrowRight => "ArrowRight",
        _ => return None,
    })
}

#[derive(Default)]
pub struct InputTracker {
    last_norm: Option<(u16, f64, f64)>,
    last_modifiers: Modifiers,
}

impl InputTracker {
    /// Collect remote mouse, wheel, and keyboard events for an active video viewport.
    /// Returns an empty list when `view_only` is true, except releasing any
    /// previously-held modifiers cleanly if keyboard input was active.
    pub fn collect_events(
        &mut self,
        ctx: &egui::Context,
        monitor_id: u16,
        video_rect: Rect,
        canvas_hovered: bool,
        view_only: bool,
        allow_keyboard: bool,
    ) -> Vec<ControlMessage> {
        if view_only {
            self.last_norm = None;
            return self.release_held_modifiers();
        }

        let mut out = Vec::new();
        let (events, pointer_pos, modifiers) =
            ctx.input(|i| (i.events.clone(), i.pointer.hover_pos(), i.modifiers));

        // 1. Mouse move (normalized to video_rect)
        if canvas_hovered {
            if let Some(pos) = pointer_pos {
                if let Some((nx, ny)) = pointer_to_norm(pos, video_rect) {
                    let moved = match self.last_norm {
                        Some((m, lx, ly)) => {
                            m != monitor_id || (nx - lx).abs() > 0.0005 || (ny - ly).abs() > 0.0005
                        }
                        None => true,
                    };
                    if moved {
                        self.last_norm = Some((monitor_id, nx, ny));
                        out.push(ControlMessage::MouseMove {
                            monitor_id,
                            norm_x: nx,
                            norm_y: ny,
                            relative_dx: 0,
                            relative_dy: 0,
                            relative_mode: false,
                        });
                    }
                }
            }
        }

        // 2. Modifier state transitions (Ctrl / Alt / Shift)
        if allow_keyboard {
            if modifiers.ctrl != self.last_modifiers.ctrl {
                out.push(ControlMessage::KeyEvent {
                    code: "ControlLeft".into(),
                    down: modifiers.ctrl,
                });
            }
            if modifiers.alt != self.last_modifiers.alt {
                out.push(ControlMessage::KeyEvent {
                    code: "AltLeft".into(),
                    down: modifiers.alt,
                });
            }
            if modifiers.shift != self.last_modifiers.shift {
                out.push(ControlMessage::KeyEvent {
                    code: "ShiftLeft".into(),
                    down: modifiers.shift,
                });
            }
            self.last_modifiers = modifiers;
        } else {
            out.extend(self.release_held_modifiers());
        }

        // 3. Discrete pointer buttons, scroll wheel, and key events
        for ev in events {
            match ev {
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => {
                    if canvas_hovered {
                        if let Some((nx, ny)) = pointer_to_norm(pos, video_rect) {
                            self.last_norm = Some((monitor_id, nx, ny));
                            out.push(ControlMessage::MouseButton {
                                monitor_id,
                                button: pointer_button_to_kind(button),
                                down: pressed,
                                norm_x: nx,
                                norm_y: ny,
                            });
                        }
                    }
                }
                Event::MouseWheel { delta, .. } => {
                    if canvas_hovered {
                        // Scale egui scroll delta to standard mouse wheel ticks (~120 per notch).
                        let dx = (delta.x * 4.0) as f64;
                        let dy = (delta.y * 4.0) as f64;
                        if dx.abs() > 0.01 || dy.abs() > 0.01 {
                            out.push(ControlMessage::MouseWheel {
                                monitor_id,
                                delta_x: dx,
                                delta_y: dy,
                            });
                        }
                    }
                }
                Event::Key {
                    key,
                    physical_key,
                    pressed,
                    repeat,
                    ..
                } => {
                    if allow_keyboard && !repeat {
                        let k = physical_key.unwrap_or(key);
                        if let Some(code) = egui_key_to_w3c(k) {
                            out.push(ControlMessage::KeyEvent {
                                code: code.to_string(),
                                down: pressed,
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        out
    }

    pub fn release_held_modifiers(&mut self) -> Vec<ControlMessage> {
        let mut out = Vec::new();
        if self.last_modifiers.ctrl {
            out.push(ControlMessage::KeyEvent {
                code: "ControlLeft".into(),
                down: false,
            });
        }
        if self.last_modifiers.alt {
            out.push(ControlMessage::KeyEvent {
                code: "AltLeft".into(),
                down: false,
            });
        }
        if self.last_modifiers.shift {
            out.push(ControlMessage::KeyEvent {
                code: "ShiftLeft".into(),
                down: false,
            });
        }
        self.last_modifiers = Modifiers::default();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use velodesk_proto::lookup_key;

    #[test]
    fn mapped_keys_exist_in_proto_key_table() {
        let keys = [
            Key::Escape,
            Key::A,
            Key::Z,
            Key::Num0,
            Key::Num9,
            Key::Enter,
            Key::Space,
            Key::Backspace,
            Key::Tab,
            Key::Delete,
            Key::ArrowUp,
            Key::F1,
            Key::F12,
        ];
        for k in keys {
            let code = egui_key_to_w3c(k).expect("key must map");
            assert!(lookup_key(code).is_some(), "missing {code} in KEY_TABLE");
        }
    }

    #[test]
    fn video_rect_fit_and_norm_mapping() {
        let container = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(1000.0, 1000.0));
        let fitted = fit_video_rect(container, 1920, 1080);
        assert!((fitted.width() - 1000.0).abs() < 0.1);
        assert!((fitted.height() - 562.5).abs() < 0.5);

        let center_norm = pointer_to_norm(fitted.center(), fitted).unwrap();
        assert!((center_norm.0 - 0.5).abs() < 0.001);
        assert!((center_norm.1 - 0.5).abs() < 0.001);
        assert!(pointer_to_norm(Pos2::new(10.0, 10.0), fitted).is_none());
    }

    #[test]
    fn release_held_modifiers_clears_state() {
        let mut tracker = InputTracker {
            last_norm: Some((0, 0.5, 0.5)),
            last_modifiers: Modifiers {
                ctrl: true,
                alt: true,
                shift: false,
                ..Default::default()
            },
        };
        let released = tracker.release_held_modifiers();
        assert_eq!(released.len(), 2);
        assert!(!tracker.last_modifiers.ctrl);
        assert!(!tracker.last_modifiers.alt);
        assert!(tracker.release_held_modifiers().is_empty());
    }
}
