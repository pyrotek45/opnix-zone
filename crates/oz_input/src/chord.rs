//! A key or mouse button together with Ctrl, Shift or Alt: "CTRL+SHIFT+Z". For editors, which
//! have more shortcuts than there are keys.

use crate::bind::Bind;
use bevy::prelude::*;

/// Which of the holding keys are down. Either side counts, and so does the Mac's command key as Ctrl.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Held {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Held {
    /// What is held right now.
    pub fn now(keys: &ButtonInput<KeyCode>) -> Self {
        use KeyCode as K;
        Self {
            ctrl: keys.any_pressed([K::ControlLeft, K::ControlRight, K::SuperLeft, K::SuperRight]),
            shift: keys.any_pressed([K::ShiftLeft, K::ShiftRight]),
            alt: keys.any_pressed([K::AltLeft, K::AltRight]),
        }
    }
}

/// One key or button, and what has to be held with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub bind: Bind,
    pub held: Held,
}

impl Chord {
    /// As saved and shown: "CTRL+Z".
    pub fn name(self) -> String {
        let Held { ctrl, shift, alt } = self.held;
        let mut text = String::new();
        for (on, word) in [(ctrl, "CTRL+"), (shift, "SHIFT+"), (alt, "ALT+")] { if on { text += word } }
        text + &self.bind.name()
    }

    /// The other way round. None for what is no key.
    pub fn parse(text: &str) -> Option<Self> {
        let mut rest = text.trim();
        let mut held = Held::default();
        loop {
            if let Some(r) = rest.strip_prefix("CTRL+") { (held.ctrl, rest) = (true, r) }
            else if let Some(r) = rest.strip_prefix("SHIFT+") { (held.shift, rest) = (true, r) }
            else if let Some(r) = rest.strip_prefix("ALT+") { (held.alt, rest) = (true, r) }
            else { break }
        }
        Bind::parse(rest).map(|bind| Self { bind, held })
    }

    /// What the player has just pressed, for a screen that asks for a new shortcut. Ctrl, Shift
    /// and Alt wait for a key to go with them, and count by themselves when let go alone.
    pub fn listen(keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>) -> Option<Self> {
        let holding = |k: &KeyCode| matches!(k, KeyCode::ControlLeft | KeyCode::ControlRight | KeyCode::ShiftLeft | KeyCode::ShiftRight | KeyCode::AltLeft | KeyCode::AltRight | KeyCode::SuperLeft | KeyCode::SuperRight);
        let held = Held::now(keys);
        let known = |bind: Bind| (bind.name() != "?").then_some(bind);
        keys.get_just_pressed().filter(|k| !holding(k)).find_map(|k| known(Bind::Key(*k))).or_else(|| mouse.get_just_pressed().next().map(|b| Bind::Mouse(*b))).map(|bind| Self { bind, held })
            .or_else(|| keys.get_just_released().filter(|k| holding(k)).find_map(|k| known(Bind::Key(*k))).filter(|_| keys.get_pressed().next().is_none()).map(|bind| Self { bind, held: Held::default() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_come_back_as_written() {
        for text in ["Z", "CTRL+Z", "CTRL+SHIFT+Z", "ALT+MOUSE1", "SHIFT+[", "CTRL+SHIFT+ALT+F5", "MOUSE2", "LSHIFT"] {
            assert_eq!(Chord::parse(text).map(Chord::name).as_deref(), Some(text));
        }
        for text in ["", "CTRL+", "CTRL+WHAT", "+"] { assert_eq!(Chord::parse(text), None, "{text}") }
    }

    #[test]
    fn listening_waits_for_the_key_that_goes_with_ctrl() {
        let (mut keys, mouse) = (ButtonInput::default(), ButtonInput::default());
        keys.press(KeyCode::ControlLeft);
        assert_eq!(Chord::listen(&keys, &mouse), None);
        keys.clear();
        keys.press(KeyCode::KeyB);
        assert_eq!(Chord::listen(&keys, &mouse).unwrap().name(), "CTRL+B");
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::ShiftLeft);
        keys.clear();
        keys.release(KeyCode::ShiftLeft);
        assert_eq!(Chord::listen(&keys, &mouse).unwrap().name(), "LSHIFT");
    }
}
