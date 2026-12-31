//! Whether writing can be read on what is behind it. A game's colors are tested with this, so a
//! pretty gray that nobody can read is found by `cargo test` and not on somebody's sofa.
//!
//! ```
//! use oz_core::{glam::Vec3, legible::{WRITING, contrast}};
//! assert!(contrast(Vec3::ONE, Vec3::ZERO) > 20.0);
//! assert!(contrast(Vec3::splat(0.5), Vec3::splat(0.4)) < WRITING);
//! ```

use glam::Vec3;

/// The least contrast for writing one has to read. (The measure and the numbers are those of the
/// Web Content Accessibility Guidelines, level AA.)
pub const WRITING: f32 = 4.5;
/// Enough for large letters, icons, bars and the edge of what is chosen.
pub const LARGE: f32 = 3.0;

/// From here on letters count as large, in pixels of a window 720 high.
pub const LARGE_PIXELS: f32 = 24.0;
/// Nothing is written smaller, in the same pixels: from a sofa it is only gray.
pub const LEAST_PIXELS: f32 = 13.0;

/// How bright it seems, 0..1, for a color as it is written in code (sRGB, 0..1).
pub fn brightness(color: Vec3) -> f32 {
    let linear = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    Vec3::new(linear(color.x), linear(color.y), linear(color.z)).dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// How far two colors are apart: 1 for the same, 21 for black and white.
pub fn contrast(one: Vec3, other: Vec3) -> f32 {
    let (a, b) = (brightness(one), brightness(other));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// What is seen of a panel that lets `1 - alpha` of what is behind it through.
pub fn over(panel: Vec3, alpha: f32, behind: Vec3) -> Vec3 {
    behind.lerp(panel, alpha)
}

/// The worst contrast of writing on a see-through panel, whatever the world behind it does.
pub fn contrast_on_glass(writing: Vec3, panel: Vec3, alpha: f32) -> f32 {
    [Vec3::ZERO, Vec3::ONE].map(|behind| contrast(writing, over(panel, alpha, behind))).into_iter().fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_is_measured_as_everybody_does() {
        assert!((contrast(Vec3::ONE, Vec3::ZERO) - 21.0).abs() < 0.01);
        assert_eq!(contrast(Vec3::X, Vec3::X), 1.0);
        // #767676 on white is known as the lightest gray that passes.
        let gray = Vec3::splat(118.0 / 255.0);
        assert!((contrast(gray, Vec3::ONE) - 4.54).abs() < 0.01);
        assert_eq!(contrast(gray, Vec3::ONE), contrast(Vec3::ONE, gray));
    }

    #[test]
    fn a_panel_that_lets_the_sky_through_is_no_ground_for_white() {
        assert!(contrast_on_glass(Vec3::ONE, Vec3::ZERO, 0.3) < WRITING);
        assert!(contrast_on_glass(Vec3::ONE, Vec3::ZERO, 0.8) > WRITING);
    }
}
