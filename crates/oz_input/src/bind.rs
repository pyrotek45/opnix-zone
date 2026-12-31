//! Keyboard keys and mouse buttons as things a player can bind, name and save.

use bevy::prelude::*;

/// A physical key or mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bind {
    Key(KeyCode),
    Mouse(MouseButton),
}

impl Bind {
    pub fn pressed(self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> bool {
        match self {
            Bind::Key(key) => keys.pressed(key),
            Bind::Mouse(button) => mouse.pressed(button),
        }
    }

    pub fn just_pressed(self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> bool {
        match self {
            Bind::Key(key) => keys.just_pressed(key),
            Bind::Mouse(button) => mouse.just_pressed(button),
        }
    }

    /// Short name for prompts and the settings file.
    pub fn name(self) -> String {
        match self {
            Bind::Mouse(MouseButton::Left) => "MOUSE1".into(),
            Bind::Mouse(MouseButton::Right) => "MOUSE2".into(),
            Bind::Mouse(MouseButton::Middle) => "MOUSE3".into(),
            Bind::Mouse(MouseButton::Back) => "MOUSE4".into(),
            Bind::Mouse(MouseButton::Forward) => "MOUSE5".into(),
            Bind::Mouse(MouseButton::Other(n)) => format!("MOUSE{}", n as u32 + 6),
            // (Never offered for binding, but games use it by default.)
            Bind::Key(KeyCode::Escape) => "ESC".into(),
            Bind::Key(key) => KEYS.iter().find(|(code, _)| *code == key).map_or("?".into(), |(_, name)| (*name).into()),
        }
    }

    pub fn parse(text: &str) -> Option<Bind> {
        let text = text.trim();
        if let Some(n) = text.strip_prefix("MOUSE").and_then(|n| n.parse::<u16>().ok()) {
            return Some(Bind::Mouse(match n {
                1 => MouseButton::Left,
                2 => MouseButton::Right,
                3 => MouseButton::Middle,
                4 => MouseButton::Back,
                5 => MouseButton::Forward,
                n => MouseButton::Other(n.saturating_sub(6)),
            }));
        }
        if text == "ESC" {
            return Some(Bind::Key(KeyCode::Escape));
        }
        KEYS.iter().find(|(_, name)| *name == text).map(|(code, _)| Bind::Key(*code))
    }
}

/// Keys that can be bound, with their names.
pub const KEYS: &[(KeyCode, &str)] = &[
    (KeyCode::KeyA, "A"),
    (KeyCode::KeyB, "B"),
    (KeyCode::KeyC, "C"),
    (KeyCode::KeyD, "D"),
    (KeyCode::KeyE, "E"),
    (KeyCode::KeyF, "F"),
    (KeyCode::KeyG, "G"),
    (KeyCode::KeyH, "H"),
    (KeyCode::KeyI, "I"),
    (KeyCode::KeyJ, "J"),
    (KeyCode::KeyK, "K"),
    (KeyCode::KeyL, "L"),
    (KeyCode::KeyM, "M"),
    (KeyCode::KeyN, "N"),
    (KeyCode::KeyO, "O"),
    (KeyCode::KeyP, "P"),
    (KeyCode::KeyQ, "Q"),
    (KeyCode::KeyR, "R"),
    (KeyCode::KeyS, "S"),
    (KeyCode::KeyT, "T"),
    (KeyCode::KeyU, "U"),
    (KeyCode::KeyV, "V"),
    (KeyCode::KeyW, "W"),
    (KeyCode::KeyX, "X"),
    (KeyCode::KeyY, "Y"),
    (KeyCode::KeyZ, "Z"),
    (KeyCode::Digit0, "0"),
    (KeyCode::Digit1, "1"),
    (KeyCode::Digit2, "2"),
    (KeyCode::Digit3, "3"),
    (KeyCode::Digit4, "4"),
    (KeyCode::Digit5, "5"),
    (KeyCode::Digit6, "6"),
    (KeyCode::Digit7, "7"),
    (KeyCode::Digit8, "8"),
    (KeyCode::Digit9, "9"),
    (KeyCode::F1, "F1"),
    (KeyCode::F2, "F2"),
    (KeyCode::F3, "F3"),
    (KeyCode::F4, "F4"),
    (KeyCode::F5, "F5"),
    (KeyCode::F6, "F6"),
    (KeyCode::F7, "F7"),
    (KeyCode::F8, "F8"),
    (KeyCode::F9, "F9"),
    (KeyCode::F10, "F10"),
    (KeyCode::F11, "F11"),
    (KeyCode::F12, "F12"),
    (KeyCode::Space, "SPACE"),
    (KeyCode::Tab, "TAB"),
    (KeyCode::CapsLock, "CAPS"),
    (KeyCode::Enter, "ENTER"),
    (KeyCode::Backspace, "BACKSPACE"),
    (KeyCode::ShiftLeft, "LSHIFT"),
    (KeyCode::ShiftRight, "RSHIFT"),
    (KeyCode::ControlLeft, "LCTRL"),
    (KeyCode::ControlRight, "RCTRL"),
    (KeyCode::AltLeft, "LALT"),
    (KeyCode::AltRight, "RALT"),
    (KeyCode::ArrowUp, "UP"),
    (KeyCode::ArrowDown, "DOWN"),
    (KeyCode::ArrowLeft, "LEFT"),
    (KeyCode::ArrowRight, "RIGHT"),
    (KeyCode::Backquote, "`"),
    (KeyCode::Minus, "-"),
    (KeyCode::Equal, "="),
    (KeyCode::BracketLeft, "["),
    (KeyCode::BracketRight, "]"),
    (KeyCode::Semicolon, ";"),
    (KeyCode::Quote, "'"),
    (KeyCode::Comma, ","),
    (KeyCode::Period, "."),
    (KeyCode::Slash, "/"),
    (KeyCode::Backslash, "\\"),
    (KeyCode::Insert, "INSERT"),
    (KeyCode::Delete, "DELETE"),
    (KeyCode::Home, "HOME"),
    (KeyCode::End, "END"),
    (KeyCode::PageUp, "PGUP"),
    (KeyCode::PageDown, "PGDN"),
    (KeyCode::Numpad0, "NUM0"),
    (KeyCode::Numpad1, "NUM1"),
    (KeyCode::Numpad2, "NUM2"),
    (KeyCode::Numpad3, "NUM3"),
    (KeyCode::Numpad4, "NUM4"),
    (KeyCode::Numpad5, "NUM5"),
    (KeyCode::Numpad6, "NUM6"),
    (KeyCode::Numpad7, "NUM7"),
    (KeyCode::Numpad8, "NUM8"),
    (KeyCode::Numpad9, "NUM9"),
    (KeyCode::NumpadAdd, "NUM+"),
    (KeyCode::NumpadSubtract, "NUM-"),
];
