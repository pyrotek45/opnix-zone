//! An interface laid out for one size of window, and right in every other.
//!
//! Sizes in `Val::Px` are in the pixels a screen was drawn for; `UiScale` turns them into the
//! window's. What was measured in the window (the pointer, a place in the world seen through the
//! camera) has to be divided by `UiScale` before it becomes a `Val::Px`, or be given in percent.

use bevy::prelude::*;

/// What most screens here are drawn for. (A handheld has 1280 x 800.)
pub const DRAWN_FOR: Vec2 = Vec2::new(1280.0, 720.0);

/// How much larger everything has to be than drawn, so that all of it fits and fills the window.
pub fn fit(window: &Window, drawn_for: Vec2) -> f32 {
    const LEAST: f32 = 0.4;
    (window.size() / drawn_for).min_element().max(LEAST)
}

/// Sets it, if that would be seen. (Everything is laid out anew when it changes.)
pub fn set_scale(scale: &mut ResMut<UiScale>, wanted: f32) {
    const SEEN: f32 = 0.001;
    if (scale.0 - wanted).abs() > SEEN {
        scale.0 = wanted;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_it_fits_whatever_the_shape() {
        let window = |x, y| Window { resolution: bevy::window::WindowResolution::new(x, y), ..default() };
        assert_eq!(fit(&window(1280, 720), DRAWN_FOR), 1.0);
        assert_eq!(fit(&window(1280, 800), DRAWN_FOR), 1.0);
        assert_eq!(fit(&window(5120, 1440), DRAWN_FOR), 2.0);
        assert_eq!(fit(&window(720, 1440), DRAWN_FOR), 720.0 / 1280.0);
    }
}
