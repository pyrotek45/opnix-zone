//! What lies on the ground: turf, sand, bare rock, fallen leaves. Every corner of the ground has a
//! share of each, and what is drawn goes from one to the next by degrees, the grass thinning out
//! into the sand and the rock coming up through both.

use super::{Biome, Floor, Layout, World, battlefield};
use crate::{noise, texture::Surface};
use glam::Vec2;

/// How many kinds of cover a map has.
pub const KINDS: usize = 6;

/// How much of each of a map's kinds lies on one spot: what it is mostly, what lies in patches on
/// that, what is under the trees, what is on the beach, the rock of its slopes, and ice.
pub type Shares = [f32; KINDS];

/// Where the kinds stand in [`Shares`].
const BASE: usize = 0;
const PATCH: usize = 1;
const LITTER: usize = 2;
const BEACH: usize = 3;
const ROCK: usize = 4;
const ICE: usize = 5;

/// A cover's code starts here, so that it is not taken for one texture alone.
pub const CODED: f32 = 1000.0;
/// A code is this many times the one texture's layer, and the other's.
pub const PER_LAYER: u32 = 64;

/// The six kinds of cover of a map.
pub fn kinds(layout: Layout, biome: Biome) -> [Surface; KINDS] {
    use Surface::*;
    if !layout.is_country() {
        return match biome {
            Biome::FrostbiteStation => [Snowpack, Scree, Litter, Strand, Crag, Ice],
            Biome::EmberAtoll => [Ground, Sand, Litter, Strand, Crag, Ice],
            Biome::BlackwaterCaldera => [Ground, Scree, Litter, Strand, Basalt, Ice],
            _ => [Turf, Ground, Litter, Strand, Crag, Ice],
        };
    }
    match layout.floor() {
        Floor::Meadow => [Turf, Ground, Litter, Strand, Crag, Ice],
        Floor::Snow => [Snowpack, Scree, Litter, Scree, Crag, Ice],
        Floor::Desert => [Ground, Sand, Litter, Strand, RedRock, Ice],
        Floor::Ash => [Scree, Basalt, Ground, Strand, Basalt, Ice],
        Floor::Jungle => [Turf, Ground, Litter, Strand, Crag, Ice],
        Floor::Autumn => [Turf, Litter, Litter, Strand, Crag, Ice],
        Floor::Glow => [Ground, Scree, Litter, Strand, Crag, Ice],
        Floor::Stone => [Turf, Scree, Litter, Strand, Marble, Ice],
    }
}

/// The three corners of a face as the shader reads them: which two kinds it is made of (the same
/// at all three), and how much of the second there is.
pub fn code(kinds: &[Surface; KINDS], corners: &[Shares; 3]) -> [[f32; 2]; 3] {
    let mut all: [(usize, f32); KINDS] = std::array::from_fn(|k| (k, corners.iter().map(|c| c[k]).sum()));
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    // (In one order whichever there is more of, so that the next face goes on from this one.)
    let (a, b) = (all[0].0.min(all[1].0), all[0].0.max(all[1].0));
    let which = CODED + (kinds[a].layer() * PER_LAYER + kinds[b].layer()) as f32;
    corners.map(|c| [which, c[b] / (c[a] + c[b]).max(1e-4)])
}

fn smooth(t: f32) -> f32 {
    noise::smooth(t)
}

impl World {
    /// What lies at `p`, `y` up on a slope of normal `up`. `low` and `top` are where the beach ends
    /// and the bare heights begin on the maps that have no better idea.
    pub(super) fn cover(&self, p: Vec2, y: f32, up: f32, low: f32, top: f32) -> Shares {
        let mut out = Shares::default();
        // Each lies over the ones before it.
        let mut lay = |k: usize, share: f32| {
            let share = share.clamp(0.0, 1.0);
            out.iter_mut().for_each(|v| *v *= 1.0 - share);
            out[k] += share;
        };
        lay(BASE, 1.0);
        let seed = self.recipe.seed ^ 0xc0fe;
        let patches = smooth((noise::fbm(seed, p.x * 0.042, p.y * 0.042, 3) - 0.04) / 0.2);
        if self.recipe.layout.is_country() {
            let g = battlefield::underfoot(self.recipe.layout, p, y - self.water, up);
            lay(PATCH, patches * if g.dunes { smooth((up - 0.9) / 0.07) } else { 0.5 });
            lay(PATCH, g.worn);
            lay(LITTER, g.litter);
            lay(BEACH, g.beach);
            lay(ROCK, g.rock);
            lay(ICE, g.ice);
        } else {
            let ragged = 0.35 * noise::fbm(self.recipe.seed ^ 0xb1e, p.x * 0.11, p.y * 0.11, 2);
            lay(PATCH, patches * 0.6);
            lay(BEACH, smooth((low - y - ragged) / 0.7 + 0.5));
            lay(ROCK, smooth((y - top + ragged * 2.0) / 1.6 + 0.5).max(smooth((0.86 - up) / 0.09)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_side_by_side_agree_along_their_edge() {
        let kinds = kinds(Layout::GullCove, Biome::IronShoals);
        let (turf, sand, both) = ([1.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0, 0.0, 0.0], [0.5, 0.0, 0.0, 0.5, 0.0, 0.0]);
        let (one, other) = (code(&kinds, &[turf, both, both]), code(&kinds, &[both, sand, both]));
        assert_eq!(one[0][0], other[0][0], "the same two kinds");
        assert!((one[1][1] - other[0][1]).abs() < 1e-6 && one[0][1] < 0.01 && other[1][1] > 0.99);
    }

    #[test]
    fn a_code_names_both_layers() {
        for layout in Layout::VERSUS.into_iter().chain(Layout::WAR) {
            let kinds = kinds(layout, Biome::IronShoals);
            let [first, ..] = code(&kinds, &[[1.0, 0.0, 0.0, 0.0, 0.9, 0.0]; 3]);
            let n = (first[0] - CODED) as u32;
            assert_eq!((n / PER_LAYER, n % PER_LAYER), (kinds[BASE].layer(), kinds[ROCK].layer()));
        }
        assert!(Surface::ALL.len() < PER_LAYER as usize);
    }
}
