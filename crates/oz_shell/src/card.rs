//! What draws the picture: a graphics card of its own, one that is part of the processor, an old
//! one, or no card at all. A game knows from it how much to ask for before the first frame.

use bevy::{prelude::*, render::renderer::RenderAdapterInfo};

/// What the graphics card is, as far as it matters.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Card {
    /// One with memory of its own.
    #[default]
    Big,
    /// Part of the processor.
    Small,
    /// One from before Vulkan, spoken to in OpenGL.
    Old,
    /// None at all: the processor draws every pixel by itself.
    None,
}

impl Card {
    /// The card that is drawn with, and what it is called. Says so in the log.
    pub fn of(info: Option<&RenderAdapterInfo>) -> (Self, String) {
        let Some(info) = info else { return default() };
        let card = Self::told(&format!("{:?}", info.device_type), &format!("{:?}", info.backend));
        let name = if card == Card::Old { format!("{} (OPENGL)", info.name) } else { info.name.clone() };
        info!("drawing with {name} ({card:?})");
        if card == Card::None {
            warn!("no graphics card was found: the processor draws everything, which is very slow. Is its driver installed?");
        }
        (card, name)
    }

    fn told(kind: &str, by: &str) -> Self {
        match kind {
            "Cpu" => Card::None,
            _ if by == "Gl" => Card::Old,
            "IntegratedGpu" => Card::Small,
            _ => Card::Big,
        }
    }

    /// How many pixels to begin with, before anything was watched (for `oz_engine::pace::Share::new`).
    pub fn pixels(self) -> f32 {
        match self {
            Card::Big => 9.0e6,
            Card::Small => 2.6e6,
            Card::Old => 0.5e6,
            Card::None => 0.06e6,
        }
    }

    /// Better begun with the least a game can show.
    pub fn is_weak(self) -> bool {
        matches!(self, Card::Old | Card::None)
    }
}

/// How many layers a `D2Array` picture of so many should be given. Spoken to in OpenGL a picture is
/// taken for a flat one if it has a single layer, and for the sides of cubes if they come in sixes,
/// whatever it says: then nothing is seen of it. One layer more, never looked at, tells it apart.
pub fn layers(many: usize) -> usize {
    if many <= 1 { 2 } else if many.is_multiple_of(6) { many + 1 } else { many }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_never_taken_for_cubes() {
        for n in 0..40 {
            let l = layers(n);
            assert!(l >= n && l > 1 && !l.is_multiple_of(6));
        }
    }

    #[test]
    fn cards_are_told_apart() {
        for (kind, by, card) in [("DiscreteGpu", "Vulkan", Card::Big), ("IntegratedGpu", "Vulkan", Card::Small), ("IntegratedGpu", "Gl", Card::Old), ("Other", "Gl", Card::Old), ("Cpu", "Gl", Card::None), ("Cpu", "Vulkan", Card::None)] {
            assert_eq!(Card::told(kind, by), card, "{kind} {by}");
        }
        assert!(Card::Big.pixels() > Card::Small.pixels() && Card::Small.pixels() > Card::Old.pixels());
    }
}
