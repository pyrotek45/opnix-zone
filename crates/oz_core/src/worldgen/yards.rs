//! What grows in towns, yards and round the horde's camps: grass along the fences, weeds where
//! nobody walks, thickets of trees and shrubs on ground nothing was built on. (Open country has
//! its own woods, see `battlefield::theatre::wild`.)

use super::{Biome, Floor, Layout, Prop, PropKind, Theme, World, battlefield::{Sprout, SproutKind, theatre::wild::{dice, rng_pick}}};
use crate::{collide::Aabb, model::Paint, noise, rng::Rng};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;

/// How far apart small growth is looked for, in metres.
const UNDERFOOT: f32 = 0.62;
/// How far from a wall or a fence the grass still stands longer than elsewhere, for nobody
/// mows or walks there.
const LEE: f32 = 1.3;
/// Something counts as standing or lying on the ground if it comes within this of it.
const TOUCHES: f32 = 0.35;

/// What is on the ground in and round one square: where nothing can grow.
pub(super) struct Built {
    boxes: Vec<Aabb>,
    /// Roads and floors painted on the ground, as triangles seen from above.
    laid: Vec<[Vec2; 3]>,
}

impl Built {
    pub(super) fn near(world: &World, low: Vec2, high: Vec2) -> Self {
        let boxes = world.blocks.iter().map(|b| b.aabb).filter(|b| {
            let (from, to) = (b.min(), b.max());
            from.x < high.x + LEE && to.x > low.x - LEE && from.z < high.y + LEE && to.z > low.y - LEE && from.y < world.height(b.center.x, b.center.z) + TOUCHES
        }).collect();
        let laid = world.paving.iter().map(|(_, t)| t.map(|p| p.xz())).filter(|t| {
            let (from, to) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            from.cmple(high).all() && to.cmpge(low).all()
        }).collect();
        Self { boxes, laid }
    }

    /// Is there only earth at `p`?
    pub(super) fn bare(&self, p: Vec2) -> bool {
        let side = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a);
        let on = |t: &[Vec2; 3]| { let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])]; s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0) };
        !self.boxes.iter().any(|b| b.touches(p.x, p.y, 0.06)) && !self.laid.iter().any(on)
    }

    /// How far `p` is from the nearest wall, or `None` if something is there already.
    fn room(&self, p: Vec2) -> Option<f32> {
        if !self.bare(p) {
            return None;
        }
        // (In three steps: near enough is good enough for grass.)
        Some([0.3, 0.7, LEE].into_iter().find(|r| self.boxes.iter().any(|b| b.half.y > 0.2 && b.touches(p.x, p.y, *r))).unwrap_or(f32::MAX))
    }
}

impl World {
    /// What is underfoot on a map that is not open country, and so what grows: nothing indoors,
    /// on the open sea or on a map to build on.
    pub fn soil(&self) -> Option<Floor> {
        let layout = self.recipe.layout;
        if layout.is_country() || layout.is_indoor() || crate::forge::is_canvas(layout) {
            return None;
        }
        Some(match (layout, self.theme) {
            (Layout::Necropolis, _) | (_, Some(Theme::DesertOutpost)) => Floor::Desert,
            (Layout::CinderWorks, _) => Floor::Ash,
            (Layout::Metropolis | Layout::Archipelago, _) => return None,
            (l, _) if l.is_horde() => l.floor(),
            _ => match self.recipe.biome {
                Biome::FrostbiteStation => Floor::Snow,
                Biome::BlackwaterCaldera => Floor::Ash,
                _ => Floor::Meadow,
            },
        })
    }

    /// What grows underfoot in a square of a town or a horde map, as [`World::undergrowth`].
    pub(super) fn weeds(&self, corner: Vec2, side: f32) -> Vec<Sprout> {
        let Some(floor) = self.soil() else { return Vec::new() };
        let built = Built::near(self, corner, corner + side);
        let seed = self.recipe.seed ^ 0x3eed;
        let (from, n) = ((corner / UNDERFOOT).floor(), (side / UNDERFOOT).ceil() as i32);
        (0..n * n).filter_map(|i| {
            let (x, z) = (from.x as i32 + i % n, from.y as i32 + i / n);
            let mut rng = dice(seed, x, z);
            let p = Vec2::new(x as f32 + rng.unit(), z as f32 + rng.unit()) * UNDERFOOT;
            self.weed(floor, &built, seed, p, &mut rng)
        }).collect()
    }

    fn weed(&self, floor: Floor, built: &Built, seed: u64, p: Vec2, rng: &mut Rng) -> Option<Sprout> {
        /// How little is left of the growth on ground the horde and the squad trample.
        const TRODDEN: f32 = 0.16;
        let y = self.height(p.x, p.y);
        let water = y - self.water;
        if water < 0.12 {
            return None;
        }
        // (The dice first: most spots stay bare, and looking for walls takes longer.)
        let patch = (0.5 + 0.95 * noise::fbm(seed, p.x * 0.045, p.y * 0.045, 3)).clamp(0.0, 1.0);
        let roll = rng.unit();
        let steep = (self.height(p.x + 0.6, p.y) - y).abs().max((self.height(p.x, p.y + 0.6) - y).abs()) / 0.6;
        if steep > 1.1 || roll > 0.35 + 0.65 * patch {
            return None;
        }
        if self.lanes().iter().any(|l| l.covers(p, 0.05, 0.0)) {
            return None;
        }
        let room = built.room(p)?;
        let lee = room <= LEE;
        // Among the horde's rocks: thick up on top of them and along their foot, thin on the paths.
        let tread = if self.land.is_some() {
            let d = self.rock(p);
            if d > 0.4 { 1.0 } else { TRODDEN + (1.0 - TRODDEN) * ((d + 1.6) / 1.6).clamp(0.0, 1.0) }
        } else {
            1.0
        };
        if !rng.chance(tread * if lee { 1.0 } else { 0.35 + 0.65 * patch }) {
            return None;
        }
        let make = |rng: &mut Rng, kind, (small, big): (f32, f32), paints| Some(Sprout { kind, at: Vec3::new(p.x, y, p.y), yaw: rng.range(0.0, TAU), scale: rng.range(small, big), paints });
        let rock = self.recipe.layout.stone();
        let kind = rng.unit();
        // On the sand by the water.
        if water < 0.7 && floor != Floor::Snow {
            return match kind {
                k if k < 0.08 => make(rng, SproutKind::Stone, (0.4, 1.0), [rock; 2]),
                k if k < 0.3 && water > 0.35 => make(rng, SproutKind::Tall, (0.5, 0.9), [Paint::Olive, Paint::Tan]),
                _ => None,
            };
        }
        let long = lee || patch > 0.72;
        let (blades, tall) = if long { (SproutKind::Tall, (0.5, 0.9)) } else { (SproutKind::Grass, (0.6, 1.15)) };
        match floor {
            Floor::Snow => match kind {
                k if k < 0.05 => make(rng, SproutKind::Stone, (0.4, 1.2), [rock; 2]),
                k if k < 0.1 => make(rng, SproutKind::Twig, (0.6, 1.3), [Paint::Wood; 2]),
                k if k < 0.2 => make(rng, SproutKind::Fern, (0.4, 0.8), [Paint::Leaf, Paint::Frost]),
                k if k < 0.5 => make(rng, SproutKind::Tall, (0.4, 0.8), [Paint::Tan, Paint::Frost]),
                _ => None,
            },
            Floor::Desert => match kind {
                k if k < 0.12 => make(rng, SproutKind::Stone, (0.4, 1.5), [Paint::Sandstone; 2]),
                k if k < 0.17 => make(rng, SproutKind::Twig, (0.5, 1.3), [Paint::Bone; 2]),
                k if k < 0.2 + 0.35 * patch => make(rng, SproutKind::Tall, (0.4, 0.85), [Paint::Tan, Paint::Mustard]),
                k if k < 0.24 + 0.4 * patch => make(rng, SproutKind::Fern, (0.4, 0.8), [Paint::Olive, Paint::Moss]),
                _ => None,
            },
            Floor::Ash => match kind {
                k if k < 0.2 => make(rng, SproutKind::Stone, (0.4, 1.4), [rock; 2]),
                k if k < 0.27 => make(rng, SproutKind::Twig, (0.6, 1.4), [Paint::Burnt; 2]),
                k if k < 0.6 => make(rng, SproutKind::Tall, (0.4, 0.9), [Paint::Olive, Paint::Rust]),
                _ => None,
            },
            Floor::Autumn => match kind {
                k if k < 0.03 => make(rng, SproutKind::Stone, (0.4, 1.2), [rock; 2]),
                k if k < 0.08 => make(rng, SproutKind::Twig, (0.6, 1.5), [Paint::Wood; 2]),
                k if k < 0.3 => make(rng, SproutKind::Fern, (0.6, 1.2), [Paint::Rust, Paint::Mustard]),
                _ => make(rng, blades, tall, [Paint::Olive, Paint::Mustard]),
            },
            _ => match kind {
                k if k < 0.015 => make(rng, SproutKind::Stone, (0.4, 1.0), [rock; 2]),
                k if k < 0.03 => make(rng, SproutKind::Twig, (0.5, 1.2), [Paint::Wood; 2]),
                // Flowers come in beds of a colour.
                k if k < 0.05 + 0.1 * patch => {
                    let bed = 0.5 + 0.5 * noise::fbm(seed ^ 0xf10, p.x * 0.06, p.y * 0.06, 2);
                    make(rng, SproutKind::Flower, (0.6, 1.1), [Paint::Moss, *rng_pick((bed * 8.0).floor() / 8.0, &[Paint::Cream, Paint::Mustard, Paint::Purple, Paint::Coral])])
                }
                k if k < 0.1 + 0.18 * patch || lee && k < 0.3 => make(rng, SproutKind::Fern, (0.5, 1.0), [Paint::Moss, Paint::LeafLight]),
                _ => make(rng, blades, tall, [Paint::Moss, Paint::LeafLight]),
            },
        }
    }

    /// Thickets on the ground a town leaves over: a few trees, shrubs round them, a stone. Well off
    /// the roads, the doors, the bases and whatever else needs room.
    pub(super) fn plant_yards(&mut self) {
        /// Square metres of map to a thicket.
        const ROOM_EACH: f32 = 330.0;
        /// How far from anything built the middle of one is, and from the next one's.
        const CLEAR: f32 = 2.6;
        const APART: f32 = 8.0;
        let Some(floor) = self.soil() else { return };
        if self.land.is_some() || self.recipe.layout.is_horde() {
            return;
        }
        let mut rng = Rng::new(self.recipe.seed ^ 0x7a4d5);
        let reach = self.arena;
        let wanted = ((2.0 * reach).powi(2) / ROOM_EACH) as usize;
        let first = self.props.len();
        let mut middles: Vec<Vec2> = Vec::new();
        for _ in 0..wanted * 14 {
            if middles.len() >= wanted {
                break;
            }
            let p = Vec2::new(rng.range(-reach, reach), rng.range(-reach, reach));
            if middles.iter().any(|q| q.distance(p) < APART) || !self.plantable(p, CLEAR) {
                continue;
            }
            middles.push(p);
            let salt = (rng.unit() * 100.0) as u32;
            let trees = match floor { Floor::Desert | Floor::Ash => rng.below(2), _ => 1 + rng.below(2) };
            for _ in 0..trees {
                let q = p + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(0.0, 2.4);
                let (kind, scale) = match floor {
                    Floor::Snow => (PropKind::Pine, rng.range(3.4, 6.2)),
                    Floor::Desert if salt.is_multiple_of(3) => (PropKind::Palm, rng.range(0.8, 1.2)),
                    Floor::Desert | Floor::Ash => (PropKind::Bare, rng.range(2.4, 3.8)),
                    _ if salt.is_multiple_of(4) => (PropKind::Pine, rng.range(3.6, 6.4)),
                    _ => (PropKind::Tree, rng.range(3.4, 5.4)),
                };
                self.plant_one(kind, q, 1.5, scale, &mut rng);
            }
            for _ in 0..3 + rng.below(4) {
                let q = p + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(0.8, 3.8);
                let scale = rng.range(0.6, 1.35) * if floor == Floor::Desert { 0.75 } else { 1.0 };
                self.plant_one(PropKind::Bush, q, 0.8, scale, &mut rng);
            }
            if salt % 5 == 1 {
                self.plant_one(PropKind::Rock, p + Vec2::from_angle(salt as f32) * 2.2, 1.6, rng.range(0.5, 0.9), &mut rng);
            }
        }
        self.thickets = first..self.props.len();
    }

    /// Takes the trees and stones of the thickets out again, for a town whose yards somebody
    /// has to drive through.
    pub(super) fn fell_yards(&mut self) {
        let mut i = 0;
        let thickets = std::mem::take(&mut self.thickets);
        self.props.retain(|p| {
            i += 1;
            !thickets.contains(&(i - 1)) || p.kind == PropKind::Bush
        });
    }

    fn plant_one(&mut self, kind: PropKind, p: Vec2, margin: f32, scale: f32, rng: &mut Rng) {
        /// How far trunks stand from each other, for somebody to walk between them.
        const TRUNKS: f32 = 1.9;
        let trunk = kind != PropKind::Bush;
        if self.plantable(p, margin) && !(trunk && self.props.iter().any(|q| q.kind != PropKind::Bush && q.pos.xz().distance(p) < TRUNKS)) {
            self.props.push(Prop { kind, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), yaw: rng.range(0.0, TAU), scale });
        }
    }

    /// Is there nothing within `margin` of `p`, nor anything that needs the way to it kept free?
    fn plantable(&self, p: Vec2, margin: f32) -> bool {
        /// How much room doors, ladders and places to be are left, in metres.
        const DOORWAY: f32 = 3.6;
        self.height(p.x, p.y) > self.water + 0.9
            && self.height(p.x, p.y) < self.water + 14.0
            && self.base_clear(p, 3.0)
            && !self.in_area(p, margin)
            && !self.lanes().iter().any(|l| l.covers(p, margin * 0.7, 0.0))
            && !self.doors.iter().any(|d| d.center.xz().distance(p) < DOORWAY)
            && !self.ladders.iter().any(|l| l.foot.xz().distance(p) < DOORWAY)
            && !self.waypoints.iter().any(|w| w.xz().distance(p) < DOORWAY * 0.5)
            && !self.clutter.iter().any(|c| c.pos.xz().distance(p) < margin + 0.4 + c.kind.half().xz().max_element())
            && (self.height(p.x + 1.5, p.y) - self.height(p.x - 1.5, p.y)).abs() + (self.height(p.x, p.y + 1.5) - self.height(p.x, p.y - 1.5)).abs() < 1.6
            && !self.occupied(p, margin)
            && !self.blocks.iter().any(|b| !b.solid && b.aabb.touches(p.x, p.y, margin * 0.4) && b.aabb.bottom() < self.height(p.x, p.y) + 2.0)
            // (Nor on a ploughed field or a painted yard.)
            && Built::near(self, p, p).bare(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worldgen::{Weather, WorldRecipe};

    fn towns() -> Vec<World> {
        let mut out: Vec<World> = [Layout::Crossroads, Layout::Dockyard, Layout::Mountainside, Layout::SmallTown, Layout::TrainStation, Layout::Shipyard].map(|l| World::generate(WorldRecipe::preset(l, Biome::EmberAtoll, Weather::Clear))).into();
        out.extend(Theme::ALL.map(|t| World::generate(WorldRecipe::themed(7, Biome::IronShoals, t))));
        out
    }

    #[test]
    fn towns_are_green_and_nothing_grows_through_a_floor_or_a_road() {
        const SQUARE: f32 = 16.0;
        for w in towns() {
            let what = format!("{:?} {:?}", w.recipe.layout, w.theme);
            let n = (w.arena / SQUARE) as i32;
            let mut all = 0;
            for z in -n..n {
                for x in -n..n {
                    for s in w.undergrowth(Vec2::new(x as f32, z as f32) * SQUARE, SQUARE) {
                        all += 1;
                        assert!((s.at.y - w.height(s.at.x, s.at.z)).abs() < 0.01 && s.at.y > w.water, "{what}: {s:?} is not on the ground");
                        assert!(!w.lanes().iter().any(|l| l.covers(s.at.xz(), 0.0, 0.25)), "{what}: {s:?} grows on a road");
                    }
                }
            }
            assert!(all > 1500, "{what}: only {all} plants underfoot");
            let shrubs = w.props.iter().filter(|p| matches!(p.kind, PropKind::Bush | PropKind::Tree | PropKind::Pine | PropKind::Bare | PropKind::Palm)).count();
            assert!(shrubs > 30, "{what}: only {shrubs} trees and shrubs");
        }
    }

    /// In the cities and yards that stand in open country as well.
    #[test]
    fn country_grass_stops_at_the_pavement() {
        const SQUARE: f32 = 16.0;
        let w = World::generate(WorldRecipe::preset(Layout::BrokenCoast, Biome::IronShoals, Weather::Clear));
        let mut slabs = 0;
        for pad in w.war.as_ref().unwrap().pads.iter().filter(|p| p.post.is_some()) {
            let corner = (pad.at / SQUARE).floor() * SQUARE;
            for s in w.undergrowth(corner, SQUARE) {
                assert!((s.at.xz() - pad.at).abs().max_element() > 3.5, "{s:?} grows through the slab at {}", pad.at);
            }
            slabs += 1;
        }
        assert!(slabs > 0);
    }

    #[test]
    fn nothing_grows_where_there_is_no_ground() {
        for l in [Layout::OfficeTower, Layout::SpaceStation, Layout::Meadow] {
            let w = World::generate(WorldRecipe::preset(l, Biome::EmberAtoll, Weather::Clear));
            assert!(w.undergrowth(Vec2::ZERO, 16.0).is_empty(), "{l:?}");
        }
    }
}
