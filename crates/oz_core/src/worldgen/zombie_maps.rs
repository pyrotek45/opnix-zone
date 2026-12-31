//! The fixed maps of the horde mode (round-based survival against scrap husks).
//!
//! * **Cinder Works** - an abandoned foundry compound at night. You start in a walled
//!   courtyard; doors and rubble open onto a racked warehouse, a block of offices with the
//!   generator room, a furnace hall still glowing with slag and an open loading dock; further
//!   out a narrow cable tunnel runs the length of the west side, a long rolling mill crosses
//!   the north, a fenced scrap yard and a rail siding of boxcars ring the east and south, and
//!   last of all the casting floor, with its catwalk and the reforge up on it.
//! * **Blackfen Station** - a swamp research station in thick fog. You start on the landing
//!   pad; round it sit a reed-choked boardwalk, a greenhouse lab, a specimen lab of glowing
//!   tanks, a pump house and a cold store; beyond them a pipe tunnel, a long glass gallery,
//!   a hangar, the reed yard and the observatory, whose upper deck holds the reforge.
//! * **Duskfall Pyramid** - a burial valley in the desert at dusk, its canyons winding round a stepped pyramid
//!   with a passage through its base and the reforge on its summit.
//!
//! * **Hollowmoon Fair** - a travelling fair left standing in an autumn wood (see `fairground`).
//! * **Whiteout Lodge** - a mountain hotel cut off by snow, round a frozen lake (see `lodge`).
//!
//! Each is a set of separate buildings, at angles of their own, joined by winding paths cut
//! through the land (see `sites` and [`super::land`]). There is always a way round: a squad can
//! lead husks in a loop instead of backing into a dead end.
//!
//! Besides the geometry, each map fills in a [`HordeLayout`]: the zones and the doors
//! between them, barricaded windows (the only way husks get in) and where husks gather outside them, chalk
//! outlines of weapons for sale, perk machines, the salvage crate's spots, the reforge, the
//! generator, arc-grate traps and relay beacons. The simulation and the client both read it; nothing here is replicated.

use self::sites::{Sides, Way};
use super::land::{outside, Beyond, Land, Pose, Stroke};
use super::{Layout, Prop, PropKind, World};
use crate::{collide::Aabb, kit::gun, model::Paint, rng::Rng};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;

mod fairground;
mod hospital;
mod island;
mod lodge;
mod sites;

/// Wall thickness.
const T: f32 = 0.4;
/// Window openings: sill and top above the floor, and width.
pub const SILL: f32 = 1.0;
pub const LINTEL: f32 = 2.4;
pub const WINDOW: f32 = 1.5;
/// How tall a buyable doorway is.
pub const DOORWAY: f32 = 2.9;
/// Ground height of each map's play area.
const FOUNDRY_GROUND: f32 = 0.5;
const FEN_GROUND: f32 = 1.0;
const NECRO_GROUND: f32 = 0.5;

/// A place that opens as a whole: a building (or a storey of one), a yard, a clearing, a path.
/// Zone 0 is where the squad starts.
#[derive(Clone, Debug, Default)]
pub struct HordeZone {
    pub name: &'static str,
    /// Its rooms: rectangles, (x0, x1, z0, z1), each as it was drawn and how it stands.
    pub rooms: Vec<((f32, f32, f32, f32), Pose)>,
    /// Its open ground.
    pub open: Vec<Stroke>,
    /// The heights it spans, (bottom, top), when it is a storey of a building.
    pub levels: Option<(f32, f32)>,
    /// Long walls that its open ground stops at, (from, to, which way is out).
    pub fronts: Vec<(Vec2, Vec2, Vec2)>,
}

/// Open ground has ragged edges: this far past them still counts.
const EDGE: f32 = 0.9;

impl HordeZone {
    /// How far outside this zone's floor plan `p` is (0 or less inside).
    pub fn distance(&self, p: Vec2) -> f32 {
        let rooms = self.rooms.iter().map(|(rect, pose)| outside(*rect, pose.plan(p)));
        let open = self.open.iter().map(|s| s.distance(p) - EDGE);
        let past = self.fronts.iter().filter_map(|(a, b, out)| {
            let along = (*b - *a).normalize_or_zero();
            let t = (p - *a).dot(along);
            (-2.0..=a.distance(*b) + 2.0).contains(&t).then_some((p - *a).dot(*out))
        });
        rooms.fold(open.fold(f32::MAX, f32::min).max(past.fold(f32::MIN, f32::max)), f32::min)
    }

    /// Is `p` over this zone's floor plan (at any height)?
    pub fn contains(&self, p: Vec2) -> bool {
        self.distance(p) <= 0.0
    }

    /// Is `p` over this zone or within `margin` of it?
    pub fn within(&self, p: Vec2, margin: f32) -> bool {
        self.distance(p) <= margin
    }

    /// Is `p` in one of its rooms?
    pub fn roofed(&self, p: Vec2) -> bool {
        self.rooms.iter().any(|(rect, pose)| outside(*rect, pose.plan(p)) <= 0.0)
    }

    /// The point a fraction (0..1) of the way across the zone, both ways (of its room, else
    /// across its open ground stroke by stroke, and along each).
    pub fn point(&self, across: f32, along: f32) -> Vec2 {
        if let Some(((x0, x1, z0, z1), pose)) = self.rooms.first() {
            return pose.world(Vec2::new(x0 + (x1 - x0) * across, z0 + (z1 - z0) * along));
        }
        let i = ((across.clamp(0.0, 1.0) * self.open.len() as f32) as usize).min(self.open.len().saturating_sub(1));
        self.open.get(i).map_or(Vec2::ZERO, |s| s.a.lerp(s.b, along))
    }

    /// Is `p` in this zone: over its floor plan, and on its storey?
    pub fn holds(&self, p: Vec3) -> bool {
        self.on_level(p.y) && self.contains(p.xz())
    }

    fn on_level(&self, y: f32) -> bool {
        self.levels.is_none_or(|(low, high)| y >= low && y < high)
    }
}

/// A buyable door or pile of rubble between two zones.
#[derive(Clone, Copy, Debug)]
pub struct HordeDoor {
    /// What blocks the doorway while it is shut.
    pub aabb: Aabb,
    pub zones: (u8, u8),
    pub price: u32,
    /// Rubble rather than a steel shutter.
    pub debris: bool,
    /// The wall it sits in runs along X (else Z).
    pub along_x: bool,
}

impl HordeDoor {
    /// Straight through the doorway, one way.
    pub fn normal(&self) -> Vec2 {
        crate::collide::turned(if self.along_x { Vec2::Y } else { Vec2::X }, self.aabb.yaw)
    }
}

/// A window husks tear their way in through. Players board it back up.
#[derive(Clone, Copy, Debug)]
pub struct HordeWindow {
    /// Middle of the opening at floor level, in the middle of the wall.
    pub center: Vec3,
    pub along_x: bool,
    /// How far the wall is turned from that.
    pub yaw: f32,
    /// Unit vector out of the building (horizontal, x/z).
    pub out: Vec2,
    /// Where a husk stands inside once through, and outside while tearing at the boards.
    pub inside: Vec3,
    pub outside: Vec3,
    pub zone: u8,
    /// Where husks for this window turn up: out of sight, well outside every zone, with a
    /// clear straight walk in to `outside`.
    pub spawn: Vec3,
    /// How far either side of `spawn` (along the wall) is clear too.
    pub spread: f32,
}

impl HordeWindow {
    /// What stops players climbing out (and nothing else).
    pub fn blocker(&self) -> Aabb {
        let half = if self.along_x { Vec3::new(WINDOW * 0.5, 0.0, T * 0.5 + 0.05) } else { Vec3::new(T * 0.5 + 0.05, 0.0, WINDOW * 0.5) };
        Aabb::span(self.center + Vec3::new(-half.x, SILL - 0.05, -half.z), self.center + Vec3::new(half.x, LINTEL, half.z)).turned(self.yaw)
    }
}

/// A chalk outline on a wall: buy the gun, or ammo for it once you own it.
#[derive(Clone, Copy, Debug)]
pub struct WallBuy {
    /// On the wall face, at chest height.
    pub pos: Vec3,
    /// Out of the wall.
    pub normal: Vec2,
    /// Catalog weapon index (see [`crate::kit::gun`]).
    pub weapon: u8,
    pub price: u32,
    pub zone: u8,
}

/// The chalk frame drawn round every wall gun: width along the wall, and height (centred on
/// [`WallBuy::pos`]).
pub const CHALK_FRAME: Vec2 = Vec2::new(1.6, 0.8);
/// Clear space kept between a wall gun's outline and its frame, on every side.
pub const CHALK_MARGIN: f32 = 0.09;

/// How to draw a gun model inside its chalk frame: the uniform scale, and the model-space
/// point that goes at the frame's centre. `lo`/`hi` are the model's bounds (+Y up, -Z the
/// muzzle; length along Z goes along the wall). Long guns shrink to fit; small ones grow a
/// little, but not past 1.6 times life size.
pub fn chalk_fit(lo: Vec3, hi: Vec3) -> (f32, Vec3) {
    let size = (hi - lo).max(Vec3::splat(1e-3));
    let room = CHALK_FRAME - Vec2::splat(CHALK_MARGIN * 2.0);
    let scale = (room.x / size.z).min(room.y / size.y).min(1.6);
    (scale, (lo + hi) * 0.5)
}

/// A machine standing against a wall:a perk dispenser, a crate spot, the reforge, the switch.
#[derive(Clone, Copy, Debug)]
pub struct HordeMachine {
    /// Floor point in front of the machine, where you stand to use it.
    pub pos: Vec3,
    /// The way the machine faces (towards whoever uses it).
    pub facing: Vec2,
    pub zone: u8,
    /// Which perk, for perk machines.
    pub kind: u8,
}

/// An arc grate: a floor of live bars husks fry on while it runs, switched on (for points,
/// once the power is on) at a panel on the wall beside it, then cooling down for a while.
#[derive(Clone, Copy, Debug)]
pub struct HordeTrap {
    /// The live floor, (x0, x1, z0, z1).
    pub floor: (f32, f32, f32, f32),
    /// The switch panel.
    pub panel: HordeMachine,
    pub zone: u8,
    /// The floor is turned this far about its middle.
    pub yaw: f32,
}

impl HordeTrap {
    pub fn covers(&self, p: Vec2) -> bool {
        let (x0, x1, z0, z1) = self.floor;
        let c = Vec2::new(x0 + x1, z0 + z1) * 0.5;
        let p = c + crate::collide::turned(p - c, -self.yaw);
        p.x >= x0 && p.x <= x1 && p.y >= z0 && p.y <= z1
    }
}

/// Everything the horde mode needs to know about a map besides its blocks.
#[derive(Clone, Debug, Default)]
pub struct HordeLayout {
    pub name: &'static str,
    pub zones: Vec<HordeZone>,
    pub doors: Vec<HordeDoor>,
    pub windows: Vec<HordeWindow>,
    pub buys: Vec<WallBuy>,
    pub perks: Vec<HordeMachine>,
    /// Where the salvage crate can be; it starts at the first.
    pub crates: Vec<HordeMachine>,
    pub forge: Option<HordeMachine>,
    /// The gun bench in the starting room: endless upgrades for any gun, no power needed.
    pub bench: Option<HordeMachine>,
    /// The mod bench beside it: fit and level up weapon mods.
    pub mod_bench: Option<HordeMachine>,
    /// The generator: crank it (hold Use) to bring the power back.
    pub power: Option<HordeMachine>,
    pub traps: Vec<HordeTrap>,
    /// Relay beacons: switch every one on (a side job) for points and a power-up.
    pub relays: Vec<HordeMachine>,
    /// The three parts of the map's wonder weapon, lying about in far-flung rooms
    /// (`kind` is the part's number).
    pub parts: Vec<HordeMachine>,
    /// Where the wonder weapon is put together once every part is found.
    pub altar: Option<HordeMachine>,
    /// The map's secret: three little curios tucked on shelves and crates in far-apart rooms.
    /// Shoot all three and the map gives something back (see `oz_sim::zombies`).
    pub curios: Vec<Vec3>,
    /// A lighthouse lamp, whose beam the client sweeps round.
    pub beacon: Option<Vec3>,
    /// Ground height of the play area.
    pub ground: f32,
}

impl HordeLayout {
    /// The zone over a point of the floor plan, if any (the lowest storey, where zones stack).
    pub fn zone_at(&self, p: Vec2) -> Option<u8> {
        self.find(p, |_| true)
    }

    /// The zone `p` is in of those `among`: the room it is in, else the nearest open ground.
    fn find(&self, p: Vec2, among: impl Fn(&HordeZone) -> bool) -> Option<u8> {
        let mut best = None;
        for (i, z) in self.zones.iter().enumerate().filter(|(_, z)| among(z)) {
            let d = z.distance(p);
            if d <= 0.0 && z.roofed(p) {
                return Some(i as u8);
            }
            if d <= 0.0 && best.is_none_or(|(least, _)| d < least) {
                best = Some((d, i as u8));
            }
        }
        best.map(|(_, i)| i)
    }

    /// Whether a point is well inside an area whose way in is still closed, with doors `open`.
    pub fn shut_off(&self, p: Vec3, open: u64) -> bool {
        /// (Doorways and shared edges belong to both sides.)
        const EDGE: f32 = 0.6;
        let zones = self.open_zones(open);
        let mut inside = false;
        for (i, z) in self.zones.iter().enumerate().filter(|(_, z)| z.on_level(p.y)) {
            let d = z.distance(p.xz());
            if zones & (1 << i) != 0 {
                if d <= EDGE {
                    return false;
                }
            } else {
                inside |= d < -EDGE;
            }
        }
        inside
    }

    /// The zone a point is in, storey and all.
    pub fn zone_of(&self, p: Vec3) -> Option<u8> {
        self.find(p.xz(), |z| z.on_level(p.y))
    }

    /// Every machine on the map: perks, crate spots, the reforge, the generator, trap panels
    /// and relays.
    pub fn machines(&self) -> impl Iterator<Item = &HordeMachine> {
        self.perks.iter().chain(&self.crates).chain(self.forge.iter()).chain(self.bench.iter()).chain(self.mod_bench.iter()).chain(self.power.iter()).chain(self.traps.iter().map(|t| &t.panel)).chain(&self.relays).chain(&self.parts).chain(self.altar.iter())
    }

    /// Zones that are open with doors `open` (a bitmask of door indices) open.
    pub fn open_zones(&self, open: u64) -> u64 {
        let mut zones = 1u64;
        for (i, door) in self.doors.iter().enumerate() {
            if open & (1 << i) != 0 {
                zones |= (1 << door.zones.0) | (1 << door.zones.1);
            }
        }
        zones
    }
}

/// Perk ids (shared with the simulation's `zombies::perk`).
pub mod perk_id {
    pub const IRON_HIDE: u8 = 0;
    pub const QUICKFIX: u8 = 1;
    pub const HAIR_TRIGGER: u8 = 2;
    pub const PATCH_UP: u8 = 3;
    pub const FLEETFOOT: u8 = 4;
    pub const SPARE_SOCKET: u8 = 5;
    pub const SCRAP_MAGNET: u8 = 6;
}

/// An opening in a wall line, centred `at` (world coordinate along the line).
#[derive(Clone, Copy)]
enum Cut {
    /// A buyable doorway (or any open passage), `width` wide.
    Door(f32, f32),
    /// A barricaded window into zone `zone`; `out` is +1 when outside is the positive side.
    Window(f32, u8, f32),
    /// A plain interior doorway.
    Pass(f32, f32),
}

/// Ground height of a horde map's play area.
pub(super) fn ground(layout: Layout) -> f32 {
    match layout {
        Layout::Blackfen => FEN_GROUND,
        Layout::Necropolis => NECRO_GROUND,
        Layout::Isle => island::ISLE_GROUND,
        Layout::HollowFair => fairground::FAIR_GROUND,
        Layout::WhiteoutLodge => lodge::LODGE_GROUND,
        Layout::Hospital => hospital::HOSPITAL_GROUND,
        _ => FOUNDRY_GROUND,
    }
}

impl World {
    /// A straight wall from `a` to `b` (along one axis), `h` tall, with its cuts. Windows and
    /// doors are recorded in `lay`.
    fn zline(&mut self, lay: &mut HordeLayout, a: Vec2, b: Vec2, h: f32, cuts: &[Cut], paint: Paint) {
        let g = lay.ground;
        let along_x = (b.x - a.x).abs() > (b.y - a.y).abs();
        let (start, end) = if along_x { (a.x.min(b.x), a.x.max(b.x)) } else { (a.y.min(b.y), a.y.max(b.y)) };
        let across = if along_x { a.y } else { a.x };
        let mut openings = Vec::new();
        for cut in cuts {
            match *cut {
                Cut::Door(at, width) | Cut::Pass(at, width) => openings.push((at - width * 0.5 - start, at + width * 0.5 - start, 0.0, DOORWAY)),
                Cut::Window(at, zone, out) => {
                    openings.push((at - WINDOW * 0.5 - start, at + WINDOW * 0.5 - start, SILL, LINTEL));
                    let center = if along_x { Vec3::new(at, g, across) } else { Vec3::new(across, g, at) };
                    let n = if along_x { Vec2::new(0.0, out) } else { Vec2::new(out, 0.0) };
                    let n3 = Vec3::new(n.x, 0.0, n.y);
                    lay.windows.push(HordeWindow { center, along_x, yaw: 0.0, out: n, inside: center - n3 * 1.0, outside: center + n3 * 1.1, zone, spawn: center + n3 * 1.1, spread: 0.0 });
                    // A caged lamp over the inside of every window, so the way they come in
                    // reads at a glance in the dark.
                    let lamp = center - n3 * (T * 0.5 + 0.06) + Vec3::Y * (LINTEL + 0.22);
                    let half = if along_x { Vec3::new(0.32, 0.07, 0.06) } else { Vec3::new(0.06, 0.07, 0.32) };
                    self.decor(Aabb::new(lamp, half), Paint::Glow);
                    self.decor(Aabb::new(lamp + Vec3::Y * 0.09, half + Vec3::new(0.03, -0.05, 0.03)), Paint::Dark);
                }
            }
        }
        self.wall(along_x, (across - T * 0.5, across + T * 0.5), start, end - start, g, h, &openings, paint);
        // A dark plinth and a cap along the top read better than a bare slab.
        let span = |y0: f32, y1: f32, grow: f32| {
            if along_x {
                Aabb::span(Vec3::new(start, g + y0, across - T * 0.5 - grow), Vec3::new(end, g + y1, across + T * 0.5 + grow))
            } else {
                Aabb::span(Vec3::new(across - T * 0.5 - grow, g + y0, start), Vec3::new(across + T * 0.5 + grow, g + y1, end))
            }
        };
        self.decor(span(h - 0.12, h + 0.04, 0.06), Paint::Dark);
    }

    /// A buyable doorway's blocker, recorded in `lay`.
    fn buy_door(&mut self, lay: &mut HordeLayout, at: Vec2, along_x: bool, width: f32, zones: (u8, u8), price: u32, debris: bool) {
        let g = lay.ground;
        let half = if along_x { Vec3::new(width * 0.5, DOORWAY * 0.5, 0.32) } else { Vec3::new(0.32, DOORWAY * 0.5, width * 0.5) };
        lay.doors.push(HordeDoor { aabb: Aabb::new(Vec3::new(at.x, g + DOORWAY * 0.5, at.y), half), zones, price, debris, along_x });
    }

    /// A wall buy on the face of a wall: `at` is the point on the face, `normal` points out of it.
    fn wall_buy(lay: &mut HordeLayout, at: Vec2, normal: Vec2, weapon: usize, price: u32, zone: u8) {
        lay.buys.push(WallBuy { pos: Vec3::new(at.x, lay.ground + 1.45, at.y), normal, weapon: weapon as u8, price, zone });
    }

    /// A wall buy on an upper storey's wall (its floor at `floor`).
    #[allow(clippy::too_many_arguments)]
    fn wall_buy_on(lay: &mut HordeLayout, at: Vec2, normal: Vec2, weapon: usize, price: u32, zone: u8, floor: f32) {
        lay.buys.push(WallBuy { pos: Vec3::new(at.x, floor + 1.45, at.y), normal, weapon: weapon as u8, price, zone });
    }

    /// A machine body against a wall (`back` is the point on the wall face behind it).
    fn machine(&mut self, lay: &mut HordeLayout, back: Vec2, facing: Vec2, zone: u8, kind: u8, height: f32) -> HordeMachine {
        let g = lay.ground;
        let c = back + facing * 0.45;
        let half = if facing.x.abs() > 0.5 { Vec2::new(0.42, 0.6) } else { Vec2::new(0.6, 0.42) };
        if height > 0.0 {
            self.solid(Aabb::span(Vec3::new(c.x - half.x, g, c.y - half.y), Vec3::new(c.x + half.x, g + height, c.y + half.y)), Paint::Dark);
        }
        let front = back + facing * 1.4;
        HordeMachine { pos: Vec3::new(front.x, g, front.y), facing, zone, kind }
    }

    fn lamp(&mut self, p: Vec2) {
        self.props.push(Prop { kind: PropKind::Lamp, pos: Vec3::new(p.x, self.height(p.x, p.y), p.y), yaw: 0.0, scale: 1.0 });
    }

    /// A hanging work lamp under a ceiling at `y`.
    fn hanging_light(&mut self, p: Vec2, y: f32, paint: Paint) {
        self.decor(Aabb::span(Vec3::new(p.x - 0.02, y - 0.9, p.y - 0.02), Vec3::new(p.x + 0.02, y, p.y + 0.02)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(p.x - 0.35, y - 1.0, p.y - 0.2), Vec3::new(p.x + 0.35, y - 0.9, p.y + 0.2)), Paint::Steel);
        self.decor(Aabb::span(Vec3::new(p.x - 0.3, y - 1.03, p.y - 0.15), Vec3::new(p.x + 0.3, y - 1.0, p.y + 0.15)), paint);
    }

    /// A crate stack: low cover.
    fn crates(&mut self, p: Vec2, high: bool) {
        let g = self.height(p.x, p.y);
        self.solid(Aabb::span(Vec3::new(p.x - 0.6, g, p.y - 0.6), Vec3::new(p.x + 0.6, g + 1.1, p.y + 0.6)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(p.x - 0.62, g + 0.5, p.y - 0.62), Vec3::new(p.x + 0.62, g + 0.6, p.y + 0.62)), Paint::Dark);
        if high {
            self.solid(Aabb::span(Vec3::new(p.x - 0.5, g + 1.1, p.y - 0.45), Vec3::new(p.x + 0.4, g + 1.95, p.y + 0.45)), Paint::Wood);
        }
    }

    /// A machine standing on a floor at height `floor` (an upper deck), else as [`Self::machine`].
    #[allow(clippy::too_many_arguments)]
    fn machine_on(&mut self, lay: &mut HordeLayout, back: Vec2, facing: Vec2, zone: u8, kind: u8, height: f32, floor: f32) -> HordeMachine {
        let ground = lay.ground;
        lay.ground = floor;
        let m = self.machine(lay, back, facing, zone, kind, height);
        lay.ground = ground;
        m
    }

    /// An arc grate on the floor (`floor` is x0, x1, z0, z1) and its switch panel on the wall
    /// face at `back`.
    fn horde_trap(&mut self, lay: &mut HordeLayout, floor: (f32, f32, f32, f32), back: Vec2, facing: Vec2, zone: u8) {
        let g = lay.ground;
        let (x0, x1, z0, z1) = floor;
        self.flat(x0, x1, z0, z1, g + 0.012, Paint::Dark);
        // Hazard kerbs round the edge (flush with the floor: nothing to trip on).
        for (a, b) in [((x0, z0 - 0.12), (x1, z0)), ((x0, z1), (x1, z1 + 0.12)), ((x0 - 0.12, z0), (x0, z1)), ((x1, z0), (x1 + 0.12, z1))] {
            self.flat(a.0, b.0, a.1, b.1, g + 0.014, Paint::Gold);
        }
        let panel = self.machine(lay, back, facing, zone, 0, 0.0);
        lay.traps.push(HordeTrap { floor, panel, zone, yaw: 0.0 });
    }

    /// A relay beacon: a squat transmitter against the wall at `back`, on a floor at `floor`.
    fn relay(&mut self, lay: &mut HordeLayout, back: Vec2, facing: Vec2, zone: u8, floor: f32) {
        let m = self.machine_on(lay, back, facing, zone, 0, 1.2, floor);
        lay.relays.push(m);
    }

    /// A straight flight of stairs up to a deck at `top`, starting at the deck's edge `edge`
    /// (a Z coordinate) and running down along `dir` (+1 or -1 in Z), `x0..x1` wide.
    fn stairs_z(&mut self, x0: f32, x1: f32, edge: f32, dir: f32, base: f32, top: f32) {
        self.steps_z(x0, x1, edge, dir, base, top, (Paint::Iron, Paint::Steel), Paint::Dark);
    }

    /// As [`Self::stairs_z`], in the given paints (alternate treads, and the stringers).
    #[allow(clippy::too_many_arguments)]
    fn steps_z(&mut self, x0: f32, x1: f32, edge: f32, dir: f32, base: f32, top: f32, treads: (Paint, Paint), stringer: Paint) {
        const RUN: f32 = 0.45;
        let steps = ((top - base) / 0.32).round().max(2.0) as usize;
        let rise = (top - base) / steps as f32;
        for i in 1..steps {
            let (a, b) = (edge + dir * (i - 1) as f32 * RUN, edge + dir * i as f32 * RUN);
            let h = top - i as f32 * rise;
            self.solid(Aabb::span(Vec3::new(x0, base, a.min(b)), Vec3::new(x1, h, a.max(b))), if i % 2 == 0 { treads.1 } else { treads.0 });
        }
        // Stringers either side, stepping down with the treads: a thin lip just above each
        // one, never a flat wall standing beside the flight.
        for i in 1..steps {
            let (a, b) = (edge + dir * (i - 1) as f32 * RUN, edge + dir * i as f32 * RUN);
            let h = top - i as f32 * rise;
            for x in [x0 - 0.06, x1] {
                self.decor(Aabb::span(Vec3::new(x, base, a.min(b)), Vec3::new(x + 0.06, h + 0.1, a.max(b))), stringer);
            }
        }
    }

    /// An upper deck (x0..x1, z0..z1) with its top at `top`, a rail along the edge facing
    /// `rail_z` between `rail` x-limits, and posts under that edge.
    #[allow(clippy::too_many_arguments)]
    fn deck(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, base: f32, top: f32, rail_z: f32, rail: (f32, f32), posts: &[f32]) {
        self.solid(Aabb::span(Vec3::new(x0, top - 0.25, z0), Vec3::new(x1, top, z1)), Paint::Iron);
        self.decor(Aabb::span(Vec3::new(x0, top - 0.3, z0 - 0.02), Vec3::new(x1, top - 0.25, z1 + 0.02)), Paint::Dark);
        let inward = if rail_z <= z0 + 0.01 { 1.0 } else { -1.0 };
        for x in posts {
            let z = rail_z + inward * 0.25;
            self.solid(Aabb::span(Vec3::new(x - 0.18, base, z - 0.18), Vec3::new(x + 0.18, top - 0.25, z + 0.18)), Paint::Dark);
        }
        // The rail: a thin solid bar at waist height (and its posts as decor).
        self.solid(Aabb::span(Vec3::new(rail.0, top + 0.9, rail_z - 0.04), Vec3::new(rail.1, top + 1.0, rail_z + 0.04)), Paint::Gold);
        self.solid(Aabb::span(Vec3::new(rail.0, top, rail_z - 0.03), Vec3::new(rail.1, top + 0.12, rail_z + 0.03)), Paint::Dark);
        let mut x = rail.0;
        while x <= rail.1 + 0.01 {
            self.decor(Aabb::span(Vec3::new(x - 0.03, top, rail_z - 0.03), Vec3::new(x + 0.03, top + 0.9, rail_z + 0.03)), Paint::Dark);
            x += 2.0;
        }
        // Lamps under the deck.
        let mut x = x0 + 3.0;
        while x < x1 - 1.0 {
            self.decor(Aabb::span(Vec3::new(x - 0.3, top - 0.36, (z0 + z1) * 0.5 - 0.1), Vec3::new(x + 0.3, top - 0.3, (z0 + z1) * 0.5 + 0.1)), Paint::Glow);
            x += 8.0;
        }
    }

    /// Cinder Works: a foundry scattered along an ash valley: halls at every angle with lanes cut
    /// through the slag between them, and the yard, the dock and the rail siding out in the open.
    pub(super) fn cinder_works(&mut self, rng: &mut Rng) {
        let g = FOUNDRY_GROUND;
        let mut lay = HordeLayout { name: "CINDER WORKS", ground: g, ..Default::default() };
        use Cut::{Door, Pass, Window};
        let v = Vec2::new;
        lay.zones = Self::zones(&["COURTYARD", "WAREHOUSE", "OFFICES", "FURNACE HALL", "LOADING DOCK", "ROLLING MILL", "SCRAP YARD", "CABLE TUNNEL", "RAIL SIDING", "CASTING FLOOR"].map(|n| (n, None)));
        self.land = Some(Box::new(Land {
            ground: g,
            cliff: 5.0,
            thick: 16.0,
            beyond: Beyond::Hills,
            rough: 1.2,
            humps: 0.5,
            colors: [[0.30, 0.27, 0.24], [0.38, 0.33, 0.28], [0.24, 0.22, 0.22], [0.27, 0.23, 0.18], [0.22, 0.20, 0.18]],
            peaks: vec![(v(-8.0, 44.0), 16.0, 5.0), (v(-100.0, -60.0), 34.0, 11.0), (v(60.0, -48.0), 20.0, 6.0), (v(-60.0, 92.0), 30.0, 9.0)],
            ..Default::default()
        }));
        let brick = Paint::Brick;
        let sheet = Paint::Steel;
        let fence = Paint::Iron;
        let yard = Pose { from: v(0.0, -1.0), to: v(0.0, -4.0), yaw: 0.15 };
        let warehouse = Pose { from: v(-4.0, 21.0), to: v(-38.0, 30.0), yaw: 0.35 };
        let offices = Pose { from: v(22.0, -2.0), to: v(38.0, -12.0), yaw: -0.3 };
        let hall = Pose { from: v(29.0, 20.0), to: v(32.0, 28.0), yaw: 0.2 };
        let dock = Pose { from: v(-5.0, -22.0), to: v(-32.0, -36.0), yaw: -0.3 };
        let mill = Pose { from: v(17.0, 38.0), to: v(-14.0, 74.0), yaw: -0.1 };
        let scrap = Pose { from: v(52.0, 0.0), to: v(80.0, -1.0), yaw: 0.08 };
        let tunnel = Pose { from: v(-24.0, 0.0), to: v(-80.0, 14.0), yaw: 0.08 };
        let siding = Pose { from: v(17.0, -40.0), to: v(12.0, -80.0), yaw: 0.06 };
        let casting = Pose { from: v(37.0, 58.0), to: v(64.0, 72.0), yaw: -0.35 };

        // ---- The halls, each with its floor, its walls, its doors, its roof and what is in it.
        let halls: [(u8, Pose, (f32, f32, f32, f32), f32, Paint, Paint, Sides, &[Way]); 6] = [
            (1, warehouse, (-22.0, 14.0, 10.0, 32.0), 6.5, brick, Paint::Concrete,
                Sides { south: &[Window(-19.0, 1, 0.0), Window(-15.0, 1, 0.0), Door(0.0, 2.4)], north: &[Window(-12.5, 1, 0.0), Pass(-4.0, 2.4)], west: &[Pass(21.0, 2.4)], east: &[Pass(21.0, 2.4)], ..Default::default() },
                &[(v(0.0, 10.0), true, (0, 1), 750, false)]),
            (2, offices, (12.0, 32.0, -12.0, 8.0), 4.0, brick, Paint::Wood,
                Sides { south: &[Window(22.0, 2, 0.0), Window(28.5, 2, 0.0)], north: &[Pass(20.5, 2.4)], west: &[Door(-2.0, 2.4)], east: &[Window(-2.0, 2, 0.0)], ..Default::default() },
                &[(v(12.0, -2.0), false, (0, 2), 750, true)]),
            (3, hall, (14.0, 44.0, 8.0, 32.0), 9.0, brick, Paint::Iron,
                Sides { south: &[Door(19.0, 2.4), Window(36.0, 3, 0.0), Window(41.0, 3, 0.0)], north: &[Pass(24.0, 2.4)], west: &[Door(21.0, 2.4)], east: &[Door(26.0, 2.4)], ..Default::default() },
                &[(v(19.0, 8.0), true, (2, 3), 1000, true), (v(14.0, 21.0), false, (1, 3), 1000, false), (v(44.0, 26.0), false, (6, 3), 1250, true)]),
            (5, mill, (-26.0, 60.0, 32.0, 44.0), 7.5, sheet, Paint::Concrete,
                Sides { south: &[Door(-24.0, 2.4), Door(-4.0, 2.4), Door(24.0, 2.4)], north: &[Window(-20.0, 5, 0.0), Window(-8.0, 5, 0.0), Window(4.0, 5, 0.0), Window(36.0, 5, 0.0)], west: &[Window(38.0, 5, 0.0)], east: &[Pass(38.0, 2.4)], ..Default::default() },
                &[(v(-24.0, 32.0), true, (7, 5), 1000, false), (v(-4.0, 32.0), true, (1, 5), 1250, false), (v(24.0, 32.0), true, (3, 5), 1250, false)]),
            (7, tunnel, (-26.0, -22.0, -32.0, 32.0), 4.0, Paint::Concrete, Paint::Steel,
                Sides { south: &[Door(-24.0, 2.4)], north: &[Pass(-24.0, 2.4)], west: &[Window(-24.0, 7, 0.0), Window(-8.0, 7, 0.0), Window(8.0, 7, 0.0), Window(24.0, 7, 0.0)], east: &[Door(-22.0, 2.4), Door(21.0, 2.4)], ..Default::default() },
                &[(v(-24.0, -32.0), true, (8, 7), 1000, true), (v(-22.0, -22.0), false, (4, 7), 1000, true), (v(-22.0, 21.0), false, (1, 7), 1000, false)]),
            (9, casting, (14.0, 60.0, 44.0, 72.0), 10.0, brick, Paint::Iron,
                Sides { south: &[Door(36.0, 2.4), Window(50.0, 9, 0.0)], north: &[Window(24.0, 9, 0.0), Window(40.0, 9, 0.0), Window(52.0, 9, 0.0)], west: &[Door(49.0, 2.4)], east: &[Window(58.0, 9, 0.0)], ..Default::default() },
                &[(v(36.0, 44.0), true, (5, 9), 1500, false), (v(14.0, 49.0), false, (5, 9), 1500, true)]),
        ];
        for (zone, pose, rect, h, wall, floor, sides, ways) in halls {
            let m = self.mark(&lay);
            self.hall(&mut lay, rect, h, (wall, floor, Paint::Rust), sides, ways, false);
            match zone {
                1 => self.foundry_warehouse(&mut lay, rng),
                2 => self.foundry_offices(&mut lay, rng),
                3 => self.foundry_furnace(&mut lay, rng),
                5 => self.foundry_mill(&mut lay),
                7 => self.foundry_tunnel(&mut lay),
                _ => self.foundry_casting(&mut lay),
            }
            self.erect(&mut lay, m, &[zone], rect, pose);
        }

        // ---- Out in the open.
        for (zone, pose, paint) in [(0u8, yard, brick), (4, dock, brick), (6, scrap, fence), (8, siding, brick)] {
            let m = self.mark(&lay);
            match zone {
                0 => {
                    self.foundry_courtyard(&mut lay, rng);
                    Self::wall_buy(&mut lay, v(11.8, -1.0), Vec2::NEG_X, gun::PISTOL, 0, 0);
                    // Where the Cinder Heart is forged.
                    lay.altar = Some(self.machine(&mut lay, v(1.5, 9.8), Vec2::NEG_Y, 0, 0, 0.0));
                }
                4 => self.foundry_dock(&mut lay, rng),
                6 => self.foundry_yard(&mut lay),
                _ => self.foundry_siding(&mut lay),
            }
            self.back_up(&lay, &m, paint);
            self.set_down(&mut lay, m, pose);
        }
        self.clearing(&mut lay, 0, &[(-3.0, -5.0, 14.0), (4.0, -3.0, 13.5)]);
        self.clearing(&mut lay, 4, &[(-42.0, -31.0, 11.5), (-31.0, -37.0, 13.5), (-22.0, -40.0, 11.5)]);
        self.clearing(&mut lay, 6, &[(77.0, -28.0, 10.5), (81.0, -8.0, 11.5), (79.0, 10.0, 10.5), (82.0, 27.0, 10.5)]);
        self.clearing(&mut lay, 8, &[(-27.0, -77.5, 11.8), (12.0, -80.0, 11.8), (51.0, -82.3, 11.8)]);

        // ---- The ways between them.
        let out = |pose: Pose, x: f32, z: f32| pose.world(v(x, z));
        self.trail(&mut lay, 0, &[v(-9.0, -1.0), v(-21.0, 3.0), v(-33.0, 5.0), out(warehouse, 0.0, 9.5)], 2.8);
        self.trail(&mut lay, 0, &[v(10.0, -6.0), v(19.0, -15.0), out(offices, 11.5, -2.0)], 2.8);
        self.trail(&mut lay, 1, &[out(warehouse, 14.5, 21.0), v(-9.0, 19.0), v(3.0, 29.0), out(hall, 13.5, 21.0)], 2.6);
        self.trail(&mut lay, 1, &[out(warehouse, -4.0, 32.5), v(-29.0, 50.0), v(-36.0, 56.0), out(mill, -4.0, 31.5)], 2.6);
        self.trail(&mut lay, 1, &[out(warehouse, -22.5, 21.0), v(-65.0, 41.0), v(-69.0, 34.0), out(tunnel, -21.5, 21.0)], 2.6);
        self.trail(&mut lay, 2, &[out(offices, 20.5, 8.5), v(30.0, 6.0), v(20.0, 9.0), out(hall, 19.0, 7.5)], 2.6);
        self.trail(&mut lay, 3, &[out(hall, 24.0, 32.5), v(26.0, 50.0), v(10.0, 53.0), v(-2.0, 59.0), out(mill, 24.0, 31.5)], 2.6);
        self.trail(&mut lay, 4, &[v(-46.0, -30.0), v(-57.0, -27.0), v(-64.0, -14.0), out(tunnel, -21.5, -22.0)], 2.6);
        self.trail(&mut lay, 7, &[out(tunnel, -24.0, 32.5), v(-76.0, 56.0), v(-64.0, 55.0), out(mill, -24.0, 31.5)], 2.6);
        self.trail(&mut lay, 8, &[v(-32.0, -77.0), v(-54.0, -74.0), v(-70.0, -58.0), v(-86.0, -46.0), v(-83.0, -30.0), out(tunnel, -24.0, -32.5)], 2.8);
        self.trail(&mut lay, 6, &[out(hall, 44.5, 26.0), v(57.0, 30.0), v(64.0, 21.0), v(76.0, 20.0)], 2.8);
        self.trail(&mut lay, 5, &[out(mill, 60.5, 38.0), v(36.0, 75.0), v(36.0, 62.0), out(casting, 13.5, 49.0)], 2.8);
        self.trail(&mut lay, 5, &[v(36.0, 66.0), v(37.0, 53.0), v(46.0, 44.5), v(58.0, 47.0), out(casting, 36.0, 43.5)], 2.8);
        self.gated(&mut lay, &[v(-8.0, -12.0), v(-13.0, -21.0), v(-11.0, -29.0), v(-19.0, -36.0)], 2.8, 1, (0, 4), 1000, false, brick);
        self.gated(&mut lay, &[v(-29.0, -44.0), v(-31.0, -55.0), v(-22.0, -61.0), v(-20.0, -70.0)], 2.8, 1, (4, 8), 1250, false, brick);
        self.gated(&mut lay, &[v(56.0, -80.0), v(70.0, -73.0), v(71.0, -57.0), v(79.0, -46.0), v(78.0, -34.0)], 2.8, 1, (8, 6), 1250, true, fence);
        self.gated(&mut lay, &[v(81.0, 32.0), v(80.0, 44.0), v(70.0, 47.0), v(61.0, 45.0)], 2.8, 1, (6, 5), 1000, false, fence);

        // ---- Where they come from.
        self.front(&mut lay, 8, v(-22.0, -88.0), v(46.0, -92.1), true, 5, 4.0, fence, 0.0);
        for (zone, from, to, paint) in [
            (0u8, v(-10.0, -8.0), v(-27.0, -10.0), brick),
            (0, v(2.0, -12.0), v(4.0, -31.0), brick),
            (0, v(4.0, 4.0), v(10.0, 17.0), brick),
            (4, v(-36.0, -44.0), v(-48.0, -53.0), brick),
            (4, v(-38.0, -28.0), v(-43.0, -12.0), brick),
            (6, v(82.0, -26.0), v(97.0, -30.0), fence),
            (6, v(86.0, -4.0), v(101.0, -2.0), fence),
            (6, v(86.0, 28.0), v(101.0, 31.0), fence),
        ] {
            self.breach(&mut lay, zone, from, to, paint);
        }

        self.spawn = out(yard, -1.0, -2.0);
        self.wonder_parts(&mut lay, [(out(warehouse, -4.0, 22.0), 1), (out(scrap, 52.0, 0.0), 6), (out(siding, 18.0, -37.5), 8)]);
        self.finish_horde(lay);
        self.foundry_chimneys();
        self.wilds(rng, &[(PropKind::Tree, 2.4, 4.0), (PropKind::Ruin, 0.8, 1.4), (PropKind::Rock, 1.0, 2.6), (PropKind::Rock, 0.8, 1.6)], 260, 40);
    }

    fn foundry_courtyard(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // A dead flatbed and some pallets for cover; puddles.
        self.solid(Aabb::span(Vec3::new(3.0, g, -8.0), Vec3::new(5.6, g + 1.3, -2.5)), Paint::Steel);
        self.solid(Aabb::span(Vec3::new(3.1, g, -9.6), Vec3::new(5.5, g + 2.2, -8.0)), Paint::Coral);
        self.decor(Aabb::span(Vec3::new(3.3, g + 1.5, -9.62), Vec3::new(5.3, g + 2.0, -9.6)), Paint::Screen);
        for (x, z) in [(2.6, -7.2), (6.0, -7.2), (2.6, -3.3), (6.0, -3.3)] {
            self.decor(Aabb::span(Vec3::new(x - 0.2, g, z - 0.35), Vec3::new(x + 0.2, g + 0.7, z + 0.35)), Paint::Dark);
        }
        self.crates(Vec2::new(-7.5, 7.0), true);
        self.crates(Vec2::new(8.5, 6.0), false);
        self.crates(Vec2::new(-8.0, -9.5), false);
        for (x, z, w, d) in [(-3.0, 3.0, 2.4, 1.4), (6.5, 1.0, 1.6, 2.2), (-6.0, -2.0, 1.2, 1.0)] {
            self.flat(x - w, x + w, z - d, z + d, g + 0.006, Paint::Steel);
        }
        self.lamp(Vec2::new(-10.8, 8.8));
        self.lamp(Vec2::new(10.8, -10.8));
        Self::wall_buy(lay, Vec2::new(-6.0, 9.8), Vec2::NEG_Y, gun::DMR, 500, 0);
        Self::wall_buy(lay, Vec2::new(11.8, 5.0), Vec2::NEG_X, gun::MACHINE_PISTOL, 600, 0);
        let m = self.machine(lay, Vec2::new(-11.8, -10.0), Vec2::X, 0, perk_id::PATCH_UP, 2.2);
        lay.perks.push(m);
        // The gun bench and the mod bench, side by side on the west wall.
        lay.bench = Some(self.machine(lay, Vec2::new(-11.8, -3.5), Vec2::X, 0, 0, 1.0));
        lay.mod_bench = Some(self.machine(lay, Vec2::new(-11.8, 2.5), Vec2::X, 0, 0, 1.0));
        let _ = rng;
    }

    fn foundry_warehouse(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Pallet racks: tall rows with gaps to run through.
        for x in [-16.0, -9.0] {
            for (z0, z1) in [(13.5, 20.0), (23.0, 29.0)] {
                self.solid(Aabb::span(Vec3::new(x - 0.6, g, z0), Vec3::new(x + 0.6, g + 3.2, z1)), Paint::Steel);
                for k in 0..3 {
                    let y = g + 0.9 + k as f32 * 1.0;
                    self.decor(Aabb::span(Vec3::new(x - 0.65, y, z0 - 0.02), Vec3::new(x + 0.65, y + 0.08, z1 + 0.02)), Paint::Gold);
                }
            }
        }
        // A forklift and crates in the open bay.
        self.solid(Aabb::span(Vec3::new(1.0, g, 22.0), Vec3::new(2.4, g + 1.5, 24.4)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(1.1, g + 0.1, 21.2), Vec3::new(1.3, g + 2.6, 22.0)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(2.1, g + 0.1, 21.2), Vec3::new(2.3, g + 2.6, 22.0)), Paint::Dark);
        self.crates(Vec2::new(-3.0, 16.0), true);
        self.crates(Vec2::new(7.0, 26.0), true);
        self.crates(Vec2::new(8.4, 26.2), false);
        self.crates(Vec2::new(-4.5, 27.0), false);
        for x in [-14.0, -4.0, 6.0] {
            for z in [15.0, 27.0] {
                self.hanging_light(Vec2::new(x, z), g + 6.5, Paint::Glow);
            }
        }
        Self::wall_buy(lay, Vec2::new(8.0, 10.2), Vec2::Y, gun::SMG, 1000, 1);
        Self::wall_buy(lay, Vec2::new(-21.8, 15.0), Vec2::X, gun::PDW, 1100, 1);
        let m = self.machine(lay, Vec2::new(-12.5, 10.2), Vec2::Y, 1, perk_id::IRON_HIDE, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(6.0, 31.8), Vec2::NEG_Y, 1, 0, 0.0);
        lay.crates.push(c);
        let _ = rng;
    }

    fn foundry_offices(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // A partition with two doorways: the clerks' office west, the generator room east.
        self.zline(lay, Vec2::new(23.0, -12.0), Vec2::new(23.0, 8.0), 4.0, &[Cut::Pass(-7.0, 1.8), Cut::Pass(3.0, 1.8)], Paint::Bone);
        // Desks with their chairs to the north, so the way in from the window stays clear.
        for (x, z) in [(15.5, -7.6), (19.5, -7.6), (15.5, -2.6), (19.5, -2.6)] {
            self.desk(rng, Vec2::new(x, z), Vec2::Y, g);
        }
        self.filing_cabinets(Vec2::new(13.0, 1.0), 3, g);
        self.filing_cabinets(Vec2::new(14.0, -11.2), 2, g);
        // The generator: a big humming block with cables.
        self.solid(Aabb::span(Vec3::new(25.5, g, -4.0), Vec3::new(29.5, g + 2.3, 1.0)), Paint::Iron);
        self.decor(Aabb::span(Vec3::new(25.4, g + 1.6, -3.6), Vec3::new(25.45, g + 2.1, 0.6)), Paint::Screen);
        for k in 0..5 {
            let z = -3.4 + k as f32 * 0.9;
            self.decor(Aabb::span(Vec3::new(25.35, g + 0.5, z), Vec3::new(25.5, g + 1.2, z + 0.5)), Paint::Dark);
        }
        self.decor(Aabb::span(Vec3::new(27.3, g, 1.0), Vec3::new(27.6, g + 0.1, 7.6)), Paint::Dark);
        for z in [-6.0, 4.0] {
            self.hanging_light(Vec2::new(17.5, z), g + 4.0, Paint::Glow);
            self.hanging_light(Vec2::new(27.5, z), g + 4.0, Paint::Spark);
        }
        Self::wall_buy(lay, Vec2::new(12.2, -8.5), Vec2::X, gun::SHOTGUN, 1200, 2);
        Self::wall_buy(lay, Vec2::new(28.0, 7.8), Vec2::NEG_Y, gun::CARBINE, 1400, 2);
        let m = self.machine(lay, Vec2::new(16.0, 7.8), Vec2::NEG_Y, 2, perk_id::QUICKFIX, 2.2);
        lay.perks.push(m);
        let p = self.machine(lay, Vec2::new(31.8, -8.0), Vec2::NEG_X, 2, 0, 0.0);
        lay.power = Some(p);
    }

    fn foundry_furnace(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // The furnace: a brick block with a glowing mouth, a hood and a stack through the roof.
        let (x0, x1, z0, z1) = (29.0, 36.0, 17.0, 24.0);
        self.solid(Aabb::span(Vec3::new(x0, g, z0), Vec3::new(x1, g + 6.0, z1)), Paint::Rust);
        self.solid(Aabb::span(Vec3::new(x0 + 1.0, g + 6.0, z0 + 1.0), Vec3::new(x1 - 1.0, g + 14.0, z1 - 1.0)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(x0 + 1.0, g + 14.0, z0 + 1.0), Vec3::new(x1 - 1.0, g + 14.2, z1 - 1.0)), Paint::Spark);
        self.decor(Aabb::span(Vec3::new(x0 + 1.8, g + 0.6, z0 - 0.04), Vec3::new(x1 - 1.8, g + 2.6, z0)), Paint::Glow);
        self.decor(Aabb::span(Vec3::new(x0 + 2.3, g + 0.9, z0 - 0.05), Vec3::new(x1 - 2.3, g + 2.2, z0 - 0.04)), Paint::Spark);
        // Slag channels: glowing troughs behind kerbs (cover, and they light the hall).
        for (a, b) in [((17.0, 13.0), (27.0, 14.2)), ((37.5, 12.0), (42.5, 13.2)), ((17.0, 27.0), (26.0, 28.2))] {
            self.solid(Aabb::span(Vec3::new(a.0, g, a.1), Vec3::new(b.0, g + 0.7, b.1)), Paint::Iron);
            self.decor(Aabb::span(Vec3::new(a.0 + 0.2, g + 0.7, a.1 + 0.2), Vec3::new(b.0 - 0.2, g + 0.72, b.1 - 0.2)), Paint::Glow);
        }
        // Ladles and a crane rail overhead.
        self.decor(Aabb::span(Vec3::new(14.0, g + 7.4, 19.8), Vec3::new(44.0, g + 7.7, 20.4)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(23.6, g + 4.0, 19.4), Vec3::new(24.4, g + 7.4, 20.8)), Paint::Dark);
        self.solid(Aabb::span(Vec3::new(22.8, g + 2.6, 18.9), Vec3::new(25.2, g + 4.0, 21.3)), Paint::Iron);
        self.crates(Vec2::new(39.5, 28.0), true);
        self.crates(Vec2::new(19.0, 23.0), false);
        for (x, z) in [(20.0, 12.0), (38.0, 28.0), (20.0, 28.0), (40.0, 12.0)] {
            self.hanging_light(Vec2::new(x, z), g + 9.0, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(14.2, 27.0), Vec2::X, gun::BATTLE_RIFLE, 1600, 3);
        Self::wall_buy(lay, Vec2::new(43.8, 20.0), Vec2::NEG_X, gun::BULLPUP, 1400, 3);
        let m = self.machine(lay, Vec2::new(43.8, 10.5), Vec2::NEG_X, 3, perk_id::HAIR_TRIGGER, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(28.0, 8.2), Vec2::Y, 3, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(43.8, 15.5), Vec2::NEG_X, 3, g);
        let _ = rng;
    }

    fn foundry_dock(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Two trailers and a loading ramp.
        for (x, z) in [(-14.0, -21.0), (1.0, -24.0)] {
            self.solid(Aabb::span(Vec3::new(x - 1.3, g, z - 4.0), Vec3::new(x + 1.3, g + 2.8, z + 4.0)), Paint::Coral);
            for k in 0..6 {
                let zz = z - 3.6 + k as f32 * 1.45;
                self.decor(Aabb::span(Vec3::new(x - 1.33, g + 0.3, zz), Vec3::new(x + 1.33, g + 2.6, zz + 0.12)), Paint::Rust);
            }
        }
        self.solid(Aabb::span(Vec3::new(-6.0, g, -31.6), Vec3::new(-2.0, g + 1.1, -28.0)), Paint::Concrete);
        self.decor(Aabb::span(Vec3::new(-6.0, g + 1.1, -28.1), Vec3::new(-2.0, g + 1.14, -27.95)), Paint::Gold);
        self.crates(Vec2::new(8.0, -16.0), true);
        self.crates(Vec2::new(-18.0, -29.5), false);
        self.lamp(Vec2::new(-21.0, -31.0));
        self.lamp(Vec2::new(11.0, -13.0));
        Self::wall_buy(lay, Vec2::new(-8.0, -12.2), Vec2::NEG_Y, gun::BURST, 1200, 4);
        Self::wall_buy(lay, Vec2::new(11.8, -20.0), Vec2::NEG_X, gun::BREACHER, 1500, 4);
        let m = self.machine(lay, Vec2::new(-21.8, -14.5), Vec2::X, 4, perk_id::FLEETFOOT, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(8.0, -31.8), Vec2::Y, 4, 0, 0.0);
        lay.crates.push(c);
        let _ = rng;
    }

    /// The rolling mill: one long hall the length of the north side, roller tables down one
    /// wall and coils down the other, an arc grate in front of its middle window.
    fn foundry_mill(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for (x0, x1) in [(12.0, 22.0), (26.0, 32.0), (40.0, 50.0)] {
            self.solid(Aabb::span(Vec3::new(x0, g, 40.6), Vec3::new(x1, g + 1.0, 42.0)), Paint::Iron);
            let mut x = x0 + 0.3;
            while x < x1 - 0.2 {
                self.decor(Aabb::span(Vec3::new(x, g + 1.0, 40.7), Vec3::new(x + 0.3, g + 1.12, 41.9)), Paint::Steel);
                x += 1.0;
            }
        }
        for (x, z) in [(18.0, 34.2), (30.0, 34.2), (47.0, 34.6)] {
            self.column(Vec2::new(x, z), 0.8, g, g + 1.6, Paint::Copper);
        }
        self.crates(Vec2::new(-20.0, 34.0), true);
        // The overhead crane: rails along both walls and a bridge across.
        for z in [32.7, 43.3] {
            self.decor(Aabb::span(Vec3::new(-25.8, g + 6.0, z - 0.2), Vec3::new(59.8, g + 6.3, z + 0.2)), Paint::Gold);
        }
        self.decor(Aabb::span(Vec3::new(19.5, g + 5.7, 32.5), Vec3::new(20.5, g + 6.0, 43.5)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(19.8, g + 3.8, 37.6), Vec3::new(20.2, g + 5.7, 38.0)), Paint::Dark);
        for x in [-18.0, -6.0, 6.0, 18.0, 30.0, 42.0, 54.0] {
            self.hanging_light(Vec2::new(x, 38.0), g + 7.5, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(4.0, 32.2), Vec2::Y, gun::LEVER, 1000, 5);
        Self::wall_buy(lay, Vec2::new(40.0, 32.2), Vec2::Y, gun::DRUM_SMG, 1300, 5);
        let m = self.machine(lay, Vec2::new(-14.0, 43.8), Vec2::NEG_Y, 5, perk_id::SCRAP_MAGNET, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-16.0, 32.2), Vec2::Y, 5, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(9.0, 43.8), Vec2::NEG_Y, 5, g);
        self.horde_trap(lay, (-12.0, -4.0, 35.0, 42.6), Vec2::new(-10.0, 32.2), Vec2::Y, 5);
    }

    /// The scrap yard: a fenced lot of wrecks and a car crusher, open to the sky.
    fn foundry_yard(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // A wrecked car, scrap piles, the crusher in the corner.
        self.solid(Aabb::span(Vec3::new(46.5, g, 6.0), Vec3::new(50.0, g + 1.2, 11.0)), Paint::Coral);
        self.solid(Aabb::span(Vec3::new(47.0, g + 1.2, 7.2), Vec3::new(49.5, g + 1.9, 9.6)), Paint::Rust);
        self.decor(Aabb::span(Vec3::new(46.9, g + 1.3, 9.6), Vec3::new(49.6, g + 1.8, 9.65)), Paint::Screen);
        for (x0, x1, z0, z1, h) in [(52.0, 56.0, -9.0, -5.0, 1.7), (47.0, 51.0, -18.0, -14.0, 1.2), (53.0, 57.0, 22.0, 26.0, 1.4)] {
            self.solid(Aabb::span(Vec3::new(x0, g, z0), Vec3::new(x1, g + h, z1)), Paint::Rust);
            self.decor(Aabb::span(Vec3::new(x0 + 0.5, g + h, z0 + 0.5), Vec3::new(x1 - 0.8, g + h + 0.5, z1 - 0.6)), Paint::Iron);
        }
        self.solid(Aabb::span(Vec3::new(55.0, g, -31.8), Vec3::new(59.8, g + 3.0, -25.0)), Paint::Iron);
        self.decor(Aabb::span(Vec3::new(55.4, g + 3.0, -31.4), Vec3::new(59.4, g + 3.3, -25.4)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(54.96, g + 1.0, -30.0), Vec3::new(55.0, g + 2.2, -26.5)), Paint::Spark);
        // Floodlight masts.
        for (x, z) in [(45.0, -30.8), (59.0, 30.8), (45.0, 15.0)] {
            self.decor(Aabb::span(Vec3::new(x - 0.1, g, z - 0.1), Vec3::new(x + 0.1, g + 7.0, z + 0.1)), Paint::Dark);
            self.decor(Aabb::span(Vec3::new(x - 0.5, g + 7.0, z - 0.3), Vec3::new(x + 0.5, g + 7.4, z + 0.3)), Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(59.8, -12.0), Vec2::NEG_X, gun::CQB, 1200, 6);
        let c = self.machine(lay, Vec2::new(59.8, 10.0), Vec2::NEG_X, 6, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(44.2, -12.0), Vec2::X, 6, g);
    }

    /// The cable tunnel: a tight concrete run down the whole west side, pipes overhead, and an
    /// arc grate halfway along.
    fn foundry_tunnel(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for x in [-25.6, -22.4] {
            self.decor(Aabb::span(Vec3::new(x - 0.15, g + 3.0, -32.0), Vec3::new(x + 0.15, g + 3.3, 32.0)), Paint::Copper);
        }
        self.decor(Aabb::span(Vec3::new(-24.3, g + 3.6, -32.0), Vec3::new(-23.7, g + 3.7, 32.0)), Paint::Dark);
        let mut z = -28.0;
        while z < 30.0 {
            self.hanging_light(Vec2::new(-24.0, z), g + 4.0, if (z as i32 / 8) % 2 == 0 { Paint::Glow } else { Paint::Spark });
            // Bulkhead ribs.
            self.decor(Aabb::span(Vec3::new(-25.8, g + 3.4, z + 3.9), Vec3::new(-22.2, g + 4.0, z + 4.1)), Paint::Dark);
            z += 8.0;
        }
        Self::wall_buy(lay, Vec2::new(-22.2, 12.0), Vec2::NEG_X, gun::SHOTGUN, 1200, 7);
        self.horde_trap(lay, (-25.6, -22.4, -4.0, 4.0), Vec2::new(-22.2, -6.0), Vec2::NEG_X, 7);
    }

    /// The rail siding: a train of boxcars on the southern track, long lanes either side.
    fn foundry_siding(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for z in [-42.0, -36.5] {
            self.flat(-25.8, 59.8, z - 1.1, z + 1.1, g + 0.008, Paint::Dark);
            for dz in [-0.72, 0.72] {
                self.decor(Aabb::span(Vec3::new(-25.8, g, z + dz - 0.05), Vec3::new(59.8, g + 0.14, z + dz + 0.05)), Paint::Steel);
            }
        }
        for (k, (x0, x1)) in [(-14.0, -5.0), (-2.0, 7.0), (10.0, 19.0), (24.0, 33.0), (37.0, 46.0)].into_iter().enumerate() {
            let paint = [Paint::Coral, Paint::Rust, Paint::Teal, Paint::Rust, Paint::Coral][k];
            self.solid(Aabb::span(Vec3::new(x0, g, -43.4), Vec3::new(x1, g + 3.2, -40.6)), paint);
            self.decor(Aabb::span(Vec3::new(x0 - 0.05, g + 3.2, -43.5), Vec3::new(x1 + 0.05, g + 3.35, -40.5)), Paint::Dark);
            let mid = (x0 + x1) * 0.5;
            for z in [-43.42, -40.58] {
                self.decor(Aabb::span(Vec3::new(mid - 1.2, g + 0.5, z - 0.02), Vec3::new(mid + 1.2, g + 2.8, z + 0.02)), Paint::Dark);
            }
        }
        for p in [Vec2::new(-24.8, -46.8), Vec2::new(58.8, -46.8), Vec2::new(16.0, -33.2)] {
            self.lamp(p);
        }
        Self::wall_buy(lay, Vec2::new(6.0, -32.2), Vec2::NEG_Y, gun::SNIPER, 1750, 8);
        let c = self.machine(lay, Vec2::new(35.0, -47.8), Vec2::Y, 8, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(-6.0, -47.8), Vec2::Y, 8, g);
    }

    /// The casting floor: moulds and a ladle on the floor, a catwalk deck along the north wall
    /// (stairs at both ends) with the reforge up on it.
    fn foundry_casting(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        let top = g + 3.2;
        self.deck(22.0, 54.0, 64.0, 71.8, g, top, 64.0, (24.0, 52.0), &[30.0, 38.0, 46.0]);
        self.stairs_z(22.0, 24.0, 64.0, -1.0, g, top);
        self.stairs_z(52.0, 54.0, 64.0, -1.0, g, top);
        for (x, z) in [(26.0, 50.0), (48.0, 50.0), (26.0, 56.0), (48.0, 56.0)] {
            self.solid(Aabb::span(Vec3::new(x - 1.5, g, z - 1.0), Vec3::new(x + 1.5, g + 0.8, z + 1.0)), Paint::Iron);
            self.decor(Aabb::span(Vec3::new(x - 1.2, g + 0.8, z - 0.7), Vec3::new(x + 1.2, g + 0.82, z + 0.7)), Paint::Glow);
        }
        self.column(Vec2::new(37.0, 51.0), 1.3, g, g + 1.8, Paint::Rust);
        self.decor(Aabb::new(Vec3::new(37.0, g + 1.82, 51.0), Vec3::new(0.9, 0.02, 0.9)), Paint::Spark);
        for (x, z) in [(26.0, 58.0), (48.0, 58.0), (37.0, 47.0)] {
            self.hanging_light(Vec2::new(x, z), g + 10.0, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(14.2, 58.0), Vec2::X, gun::MINIGUN, 2500, 9);
        let m = self.machine(lay, Vec2::new(59.8, 50.0), Vec2::NEG_X, 9, perk_id::SPARE_SOCKET, 2.2);
        lay.perks.push(m);
        let f = self.machine_on(lay, Vec2::new(38.0, 71.8), Vec2::NEG_Y, 9, 0, 1.6, top);
        lay.forge = Some(f);
        self.relay(lay, Vec2::new(30.0, 71.8), Vec2::NEG_Y, 9, top);
        let c = self.machine(lay, Vec2::new(24.0, 44.2), Vec2::Y, 9, 0, 0.0);
        lay.crates.push(c);
    }

    /// Chimneys and silos of the dead works up on the slag round the valley.
    fn foundry_chimneys(&mut self) {
        for (x, z, h) in [(-8.0, 44.0, 20.0), (60.0, -46.0, 24.0), (104.0, 50.0, 26.0), (-100.0, 62.0, 22.0), (-58.0, -52.0, 18.0), (-52.0, 8.0, 17.0)] {
            let y = self.height(x, z) - 0.5;
            self.column(Vec2::new(x, z), 1.4, y, y + h, Paint::Rust);
            self.decor(Aabb::new(Vec3::new(x, y + h + 0.2, z), Vec3::new(1.1, 0.2, 1.1)), Paint::Spark);
            for k in 1..4 {
                self.decor(Aabb::new(Vec3::new(x, y + h * k as f32 * 0.25, z), Vec3::new(1.5, 0.14, 1.5)), Paint::Dark);
            }
        }
    }

    /// Blackfen Station: a research station strung out over the islets of a black fen, its sheds
    /// and glasshouses joined by causeways cut through the mangrove banks.
    pub(super) fn blackfen(&mut self, rng: &mut Rng) {
        let g = FEN_GROUND;
        let mut lay = HordeLayout { name: "BLACKFEN STATION", ground: g, ..Default::default() };
        use Cut::{Door, Pass, Window};
        let v = Vec2::new;
        lay.zones = Self::zones(&["LANDING PAD", "BOARDWALK", "GREENHOUSE", "SPECIMEN LAB", "PUMP HOUSE", "COLD STORE", "GLASS GALLERY", "OBSERVATORY", "PIPE TUNNEL", "REED YARD", "HANGAR"].map(|n| (n, None)));
        self.land = Some(Box::new(Land {
            ground: g,
            cliff: 3.9,
            thick: 9.0,
            beyond: Beyond::Fen,
            rough: 1.5,
            humps: 0.35,
            colors: [[0.20, 0.24, 0.15], [0.29, 0.25, 0.18], [0.17, 0.17, 0.13], [0.14, 0.22, 0.12], [0.15, 0.17, 0.12]],
            peaks: vec![(v(16.0, 40.0), 15.0, 3.0), (v(-60.0, -44.0), 14.0, 3.0), (v(24.0, -58.0), 13.0, 3.0)],
            ..Default::default()
        }));
        let (panel, metal, glass, fence, stone) = (Paint::Shell, Paint::Steel, Paint::Teal, Paint::Wood, Paint::Concrete);
        let pad = Pose { from: v(0.0, 0.0), to: v(-6.0, -30.0), yaw: 0.3 };
        let walk = Pose { from: v(-23.0, 1.5), to: v(-44.0, -14.0), yaw: -0.35 };
        let green = Pose { from: v(0.0, 20.0), to: v(0.0, 14.0), yaw: -0.2 };
        let lab = Pose { from: v(22.0, -1.0), to: v(36.0, -34.0), yaw: 0.35 };
        let pump = Pose { from: v(-14.0, -21.0), to: v(-34.0, -66.0), yaw: 0.25 };
        let cold = Pose { from: v(-25.0, 20.0), to: v(-48.0, 32.0), yaw: 0.3 };
        let gallery = Pose { from: v(2.0, 35.0), to: v(-8.0, 72.0), yaw: 0.12 };
        let dome = Pose { from: v(29.0, 20.0), to: v(62.0, 56.0), yaw: -0.5 };
        let tunnel = Pose { from: v(-38.0, -1.0), to: v(-84.0, 2.0), yaw: -0.15 };
        let reeds = Pose { from: v(7.0, -40.0), to: v(36.0, -81.0), yaw: -0.12 };
        let hangar = Pose { from: v(44.0, -11.0), to: v(80.0, -12.0), yaw: 0.1 };

        let halls: [(u8, Pose, (f32, f32, f32, f32), f32, Paint, Paint, Sides, &[Way]); 8] = [
            (2, green, (-14.0, 14.0, 10.0, 30.0), 4.2, panel, Paint::Bone,
                Sides { south: &[Door(0.0, 2.4)], north: &[Pass(-7.0, 2.4), Window(7.0, 2, 0.0)], west: &[Door(20.5, 2.4)], east: &[Window(20.5, 2, 0.0)], ..Default::default() },
                &[(v(0.0, 10.0), true, (0, 2), 1000, false), (v(-14.0, 20.5), false, (5, 2), 1000, false)]),
            (3, lab, (10.0, 34.0, -12.0, 10.0), 3.8, metal, Paint::Metal,
                Sides { south: &[Window(16.0, 3, 0.0), Window(22.0, 3, 0.0), Window(28.0, 3, 0.0)], north: &[Pass(28.2, 2.4)], west: &[Door(0.0, 2.4)], east: &[Pass(-7.0, 2.4)], ..Default::default() },
                &[(v(10.0, 0.0), false, (0, 3), 750, false)]),
            (4, pump, (-26.0, -2.0, -32.0, -10.0), 5.0, stone, Paint::Concrete,
                Sides { south: &[Door(-10.0, 2.4)], north: &[Door(-7.5, 2.4)], west: &[Window(-22.0, 4, 0.0), Window(-13.5, 4, 0.0)], east: &[Window(-24.0, 4, 0.0)], ..Default::default() },
                &[(v(-7.5, -10.0), true, (0, 4), 1250, false), (v(-10.0, -32.0), true, (9, 4), 1250, false)]),
            (5, cold, (-36.0, -14.0, 10.0, 30.0), 4.2, panel, Paint::Steel,
                Sides { south: &[Door(-25.0, 2.4)], north: &[Pass(-25.0, 2.4)], west: &[Window(18.0, 5, 0.0), Window(24.0, 5, 0.0)], east: &[Pass(20.0, 2.4)], ..Default::default() },
                &[(v(-25.0, 10.0), true, (1, 5), 1000, true)]),
            (6, gallery, (-40.0, 44.0, 30.0, 40.0), 4.6, glass, Paint::Steel,
                Sides { south: &[Door(-38.0, 2.4), Door(-25.0, 2.4), Door(-7.0, 2.4)], north: &[Window(-28.0, 6, 0.0), Window(-8.0, 6, 0.0), Window(12.0, 6, 0.0), Window(32.0, 6, 0.0)], west: &[Window(35.0, 6, 0.0)], east: &[Pass(35.0, 2.4)], ..Default::default() },
                &[(v(-38.0, 30.0), true, (8, 6), 1250, false), (v(-25.0, 30.0), true, (5, 6), 1250, false), (v(-7.0, 30.0), true, (2, 6), 1250, false)]),
            (7, dome, (14.0, 44.0, 10.0, 30.0), 7.0, metal, Paint::Metal,
                Sides { south: &[Door(22.0, 2.4), Door(39.0, 2.4)], west: &[Door(24.5, 2.4)], east: &[Window(13.0, 7, 0.0), Window(21.5, 7, 0.0)], ..Default::default() },
                &[(v(14.0, 24.5), false, (6, 7), 1500, false), (v(22.0, 10.0), true, (3, 7), 1500, false), (v(39.0, 10.0), true, (10, 7), 1500, true)]),
            (8, tunnel, (-40.0, -36.0, -32.0, 30.0), 3.4, stone, Paint::Concrete,
                Sides { south: &[Door(-38.0, 2.4)], north: &[Pass(-38.0, 2.4)], west: &[Window(-24.0, 8, 0.0), Window(-10.0, 8, 0.0), Window(6.0, 8, 0.0), Window(20.0, 8, 0.0)], east: &[Door(1.5, 2.4)], ..Default::default() },
                &[(v(-36.0, 1.5), false, (1, 8), 1000, true), (v(-38.0, -32.0), true, (9, 8), 1250, true)]),
            (10, hangar, (34.0, 54.0, -32.0, 10.0), 6.0, metal, Paint::Concrete,
                Sides { south: &[Door(44.0, 2.4)], north: &[Pass(39.0, 2.4)], west: &[Window(-22.0, 10, 0.0), Door(-7.0, 2.4)], east: &[Window(-22.0, 10, 0.0), Window(-7.0, 10, 0.0)], ..Default::default() },
                &[(v(34.0, -7.0), false, (3, 10), 1250, false), (v(44.0, -32.0), true, (9, 10), 1250, true)]),
        ];
        for (zone, pose, rect, h, wall, floor, sides, ways) in halls {
            let m = self.mark(&lay);
            self.hall(&mut lay, rect, h, (wall, floor, Paint::Iron), sides, ways, matches!(zone, 2 | 6));
            match zone {
                2 => self.fen_greenhouse(&mut lay, rng),
                3 => self.fen_lab(&mut lay, rng),
                4 => self.fen_pump(&mut lay, rng),
                5 => self.fen_cold(&mut lay, rng),
                6 => self.fen_gallery(&mut lay),
                7 => self.fen_observatory(&mut lay),
                8 => self.fen_tunnel(&mut lay),
                _ => self.fen_hangar(&mut lay),
            }
            self.erect(&mut lay, m, &[zone], rect, pose);
        }

        // ---- Out in the open.
        for (zone, pose, paint) in [(0u8, pad, metal), (1, walk, fence), (9, reeds, fence)] {
            let m = self.mark(&lay);
            match zone {
                0 => {
                    self.fen_pad(&mut lay, rng);
                    Self::wall_buy(&mut lay, v(2.5, 9.8), Vec2::NEG_Y, gun::PISTOL, 0, 0);
                    // Where the Mire Tempest is put together.
                    lay.altar = Some(self.machine(&mut lay, v(-9.8, 2.0), Vec2::X, 0, 0, 0.0));
                }
                1 => self.fen_boardwalk(&mut lay, rng),
                _ => self.fen_yard(&mut lay, rng),
            }
            self.back_up(&lay, &m, paint);
            self.set_down(&mut lay, m, pose);
        }
        self.clearing(&mut lay, 0, &[(-8.0, -31.0, 12.8), (-3.0, -29.0, 12.8)]);
        self.clearing(&mut lay, 1, &[(-54.0, -18.0, 9.5), (-44.0, -14.0, 11.0), (-35.0, -10.5, 9.5)]);
        self.clearing(&mut lay, 9, &[(-4.0, -85.5, 11.0), (36.0, -81.0, 11.6), (76.0, -76.0, 11.0)]);

        // ---- The causeways.
        let out = |pose: Pose, x: f32, z: f32| pose.world(v(x, z));
        self.trail(&mut lay, 0, &[v(-4.0, -20.0), v(5.0, -11.0), v(-1.0, -4.0), out(green, 0.0, 9.5)], 2.7);
        self.trail(&mut lay, 0, &[v(4.0, -28.0), v(14.0, -25.0), out(lab, 9.5, 0.0)], 2.7);
        self.trail(&mut lay, 0, &[v(-10.0, -39.0), v(-20.0, -46.0), out(pump, -7.5, -9.5)], 2.7);
        self.trail(&mut lay, 1, &[v(-50.0, -9.0), v(-59.0, 4.0), v(-49.0, 12.0), out(cold, -25.0, 9.5)], 2.6);
        self.trail(&mut lay, 1, &[v(-58.0, -18.0), v(-70.0, -12.0), v(-72.0, 2.0), out(tunnel, -35.5, 1.5)], 2.6);
        self.trail(&mut lay, 5, &[out(cold, -13.5, 20.0), v(-28.0, 29.0), v(-25.0, 16.0), out(green, -14.5, 20.5)], 2.6);
        self.trail(&mut lay, 5, &[out(cold, -25.0, 30.5), v(-51.0, 51.0), v(-38.0, 57.0), out(gallery, -25.0, 29.5)], 2.6);
        self.trail(&mut lay, 2, &[out(green, -7.0, 30.5), v(-5.0, 35.0), v(-17.0, 45.0), v(-13.0, 57.0), out(gallery, -7.0, 29.5)], 2.6);
        self.trail(&mut lay, 8, &[out(tunnel, -38.0, 30.5), v(-89.0, 45.0), v(-76.0, 51.0), v(-66.0, 63.0), v(-50.0, 63.0), out(gallery, -38.0, 29.5)], 2.6);
        self.trail(&mut lay, 6, &[out(gallery, 44.5, 35.0), v(41.0, 65.0), v(38.0, 54.0), out(dome, 13.5, 24.5)], 2.7);
        self.trail(&mut lay, 3, &[out(lab, 34.5, -7.0), v(58.0, -46.0), v(62.0, -29.0), v(57.0, -13.0), out(hangar, 33.5, -7.0)], 2.6);
        self.trail(&mut lay, 3, &[out(lab, 28.2, 10.5), v(48.0, -11.0), v(38.0, 2.0), v(44.0, 18.0), v(56.0, 29.0), out(dome, 22.0, 9.5)], 2.6);
        self.trail(&mut lay, 10, &[out(hangar, 39.0, 10.5), v(79.0, 22.0), v(88.0, 34.0), v(82.0, 45.0), out(dome, 39.0, 9.5)], 2.6);
        self.trail(&mut lay, 9, &[v(74.0, -76.0), v(83.0, -62.0), v(73.0, -48.0), out(hangar, 44.0, -32.5)], 2.7);
        self.trail(&mut lay, 9, &[v(-8.0, -86.0), v(-22.0, -91.0), v(-34.0, -86.0), out(pump, -10.0, -32.5)], 2.7);
        self.trail(&mut lay, 9, &[v(-30.0, -90.0), v(-56.0, -90.0), v(-71.0, -73.0), v(-65.0, -54.0), v(-79.0, -43.0), out(tunnel, -38.0, -32.5)], 2.7);
        self.gated(&mut lay, &[v(-15.0, -32.0), v(-25.0, -34.0), v(-29.0, -23.0), v(-34.0, -13.0)], 2.7, 1, (0, 1), 750, true, fence);

        // ---- Where they wade in from.
        self.front(&mut lay, 9, v(2.0, -95.6), v(70.0, -87.4), true, 4, 4.0, fence, 0.0);
        for (zone, from, to, paint) in [
            (0u8, v(-10.0, -24.0), v(-14.0, -7.0), metal),
            (0, v(4.0, -22.0), v(17.0, -13.0), metal),
            (0, v(3.0, -36.0), v(11.0, -52.0), metal),
            (1, v(-54.0, -22.0), v(-62.0, -35.0), fence),
            (1, v(-43.0, -20.0), v(-43.0, -37.0), fence),
            (9, v(80.0, -76.0), v(97.0, -72.0), fence),
        ] {
            self.breach(&mut lay, zone, from, to, paint);
        }

        self.spawn = out(pad, 0.0, 0.0);
        // (Where the supply crate is to begin with.)
        lay.crates.sort_by_key(|c| c.zone != 3);
        self.wonder_parts(&mut lay, [(out(cold, -25.0, 18.0), 5), (out(hangar, 44.0, -12.0), 10), (out(reeds, 8.0, -37.5), 9)]);
        self.finish_horde(lay);
        self.wilds(rng, &[(PropKind::Tree, 3.2, 5.2), (PropKind::Tree, 2.4, 4.0), (PropKind::Bush, 0.9, 1.7), (PropKind::Bush, 0.9, 1.7)], 420, 20);
        // A radio mast, and a boat gone down in the shallows.
        let mast = v(24.0, 36.0);
        let h = self.height(mast.x, mast.y);
        self.column(mast, 0.3, h - 0.5, h + 24.0, Paint::Steel);
        self.lights.push(crate::worldgen::MapLight { at: Vec3::new(mast.x, h + 23.5, mast.y), paint: Paint::Red, intensity: 60_000.0, range: 16.0, ..Default::default() });
    }

    fn fen_pad(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Helipad markings and edge lights.
        self.flat(-6.0, 6.0, -6.0, 6.0, g + 0.006, Paint::Steel);
        self.flat(-2.6, -1.8, -3.0, 3.0, g + 0.01, Paint::Gold);
        self.flat(1.8, 2.6, -3.0, 3.0, g + 0.01, Paint::Gold);
        self.flat(-1.8, 1.8, -0.4, 0.4, g + 0.01, Paint::Gold);
        for k in 0..8 {
            let a = k as f32 * TAU / 8.0;
            let p = Vec2::from_angle(a) * 6.4;
            self.decor(Aabb::new(Vec3::new(p.x, g + 0.08, p.y), Vec3::new(0.12, 0.08, 0.12)), if k % 2 == 0 { Paint::Green } else { Paint::Blue });
        }
        self.crates(Vec2::new(-7.5, 7.5), true);
        self.crates(Vec2::new(2.4, -6.2), false);
        self.crates(Vec2::new(-7.0, -2.6), false);
        self.lamp(Vec2::new(9.0, 9.0));
        self.lamp(Vec2::new(-9.0, -9.0));
        Self::wall_buy(lay, Vec2::new(-5.0, 9.8), Vec2::NEG_Y, gun::DMR, 500, 0);
        Self::wall_buy(lay, Vec2::new(-9.8, -5.5), Vec2::X, gun::MACHINE_PISTOL, 600, 0);
        let m = self.machine(lay, Vec2::new(9.8, 7.0), Vec2::NEG_X, 0, perk_id::PATCH_UP, 2.2);
        lay.perks.push(m);
        // The gun bench and the mod bench on the east wall, south of the door.
        lay.bench = Some(self.machine(lay, Vec2::new(9.8, -4.0), Vec2::NEG_X, 0, 0, 1.0));
        lay.mod_bench = Some(self.machine(lay, Vec2::new(9.8, -8.0), Vec2::NEG_X, 0, 0, 1.0));
        let _ = rng;
    }

    fn fen_boardwalk(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Planks down the middle, black water and reeds either side.
        self.flat(-36.0, -10.0, -1.4, 4.4, g + 0.03, Paint::Wood);
        let mut x = -35.5;
        while x < -10.0 {
            self.decor(Aabb::span(Vec3::new(x, g + 0.03, -1.4), Vec3::new(x + 0.06, g + 0.05, 4.4)), Paint::Dark);
            x += 0.9;
        }
        for (x0, x1, z0, z1) in [(-34.0, -24.0, -6.6, -2.0), (-21.0, -12.0, -6.6, -2.2), (-34.0, -27.0, 5.4, 9.6), (-22.0, -13.0, 5.8, 9.6)] {
            self.flat(x0, x1, z0, z1, g + 0.008, Paint::Shell);
            for _ in 0..4 {
                let p = Vec2::new(rng.range(x0, x1), rng.range(z0, z1));
                self.props.push(Prop { kind: PropKind::Bush, pos: Vec3::new(p.x, g, p.y), yaw: rng.range(0.0, TAU), scale: rng.range(0.8, 1.3) });
            }
        }
        // Rails along the walk (thin, walk-through).
        for z in [-1.4, 4.4] {
            self.decor(Aabb::span(Vec3::new(-36.0, g + 0.95, z - 0.04), Vec3::new(-10.0, g + 1.0, z + 0.04)), Paint::Wood);
        }
        self.crates(Vec2::new(-16.0, -5.5), true);
        for p in [Vec2::new(-30.0, 1.5), Vec2::new(-18.0, 1.5)] {
            self.lamp(p + Vec2::new(0.0, 3.2));
        }
        Self::wall_buy(lay, Vec2::new(-22.0, 9.8), Vec2::NEG_Y, gun::SMG, 1000, 1);
        Self::wall_buy(lay, Vec2::new(-35.8, -4.0), Vec2::X, gun::BREACHER, 1500, 1);
        let m = self.machine(lay, Vec2::new(-12.0, -6.8), Vec2::Y, 1, perk_id::QUICKFIX, 2.2);
        lay.perks.push(m);
        self.relay(lay, Vec2::new(-30.0, 9.8), Vec2::NEG_Y, 1, g);
    }

    fn fen_greenhouse(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Raised beds of glowing growth, with aisles between.
        for x in [-10.0, -4.0, 4.0, 10.0] {
            for (z0, z1) in [(13.0, 19.0), (22.0, 27.5)] {
                self.solid(Aabb::span(Vec3::new(x - 1.0, g, z0), Vec3::new(x + 1.0, g + 0.8, z1)), Paint::Wood);
                self.decor(Aabb::span(Vec3::new(x - 0.9, g + 0.8, z0 + 0.1), Vec3::new(x + 0.9, g + 0.83, z1 - 0.1)), Paint::Leaf);
                for k in 0..3 {
                    let z = z0 + 1.0 + k as f32 * ((z1 - z0 - 2.0) / 2.0);
                    self.props.push(Prop { kind: PropKind::Bush, pos: Vec3::new(x, g + 0.8, z), yaw: rng.range(0.0, TAU), scale: 0.7 });
                    self.decor(Aabb::new(Vec3::new(x + 0.6, g + 1.0, z), Vec3::new(0.05, 0.2, 0.05)), Paint::Green);
                }
            }
        }
        for x in [-7.0, 0.0, 7.0] {
            self.hanging_light(Vec2::new(x, 20.5), g + 4.2, Paint::Violet);
        }
        Self::wall_buy(lay, Vec2::new(13.8, 15.0), Vec2::NEG_X, gun::CARBINE, 1400, 2);
        let m = self.machine(lay, Vec2::new(-13.8, 27.5), Vec2::X, 2, perk_id::HAIR_TRIGGER, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(0.0, 29.8), Vec2::NEG_Y, 2, 0, 0.0);
        lay.crates.push(c);
    }

    fn fen_lab(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Specimen tanks: tall glowing cylinders in a row, and benches.
        for (x, z) in [(17.0, 5.5), (21.5, 5.5), (26.0, 5.5), (30.5, 5.5)] {
            self.solid(Aabb::span(Vec3::new(x - 0.9, g, z - 0.9), Vec3::new(x + 0.9, g + 0.4, z + 0.9)), Paint::Dark);
            self.column(Vec2::new(x, z), 0.75, g + 0.4, g + 2.8, Paint::Aether);
            self.decor(Aabb::new(Vec3::new(x, g + 1.5, z - 0.02), Vec3::new(0.25, 0.55, 0.25)), Paint::Dark);
            self.decor(Aabb::span(Vec3::new(x - 0.85, g + 2.8, z - 0.85), Vec3::new(x + 0.85, g + 3.1, z + 0.85)), Paint::Steel);
        }
        for (x, z) in [(17.0, -4.0), (24.0, -4.0)] {
            self.solid(Aabb::span(Vec3::new(x - 2.2, g, z - 0.5), Vec3::new(x + 2.2, g + 0.95, z + 0.5)), Paint::Bone);
            self.decor(Aabb::span(Vec3::new(x - 1.5, g + 0.95, z - 0.3), Vec3::new(x - 0.9, g + 1.3, z + 0.1)), Paint::Screen);
            self.decor(Aabb::span(Vec3::new(x + 0.5, g + 0.95, z - 0.2), Vec3::new(x + 0.7, g + 1.25, z)), Paint::Green);
        }
        self.solid(Aabb::span(Vec3::new(28.5, g, -8.0), Vec3::new(31.0, g + 1.0, -5.5)), Paint::Steel);
        self.decor(Aabb::span(Vec3::new(28.7, g + 1.0, -7.8), Vec3::new(30.8, g + 1.04, -5.7)), Paint::White);
        for x in [16.0, 24.0, 31.0] {
            self.hanging_light(Vec2::new(x, 0.5), g + 3.8, Paint::Aether);
        }
        Self::wall_buy(lay, Vec2::new(10.2, -7.0), Vec2::X, gun::PDW, 1100, 3);
        Self::wall_buy(lay, Vec2::new(10.2, 6.0), Vec2::X, gun::BULLPUP, 1400, 3);
        let m = self.machine(lay, Vec2::new(33.8, 0.0), Vec2::NEG_X, 3, perk_id::IRON_HIDE, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(16.0, 9.8), Vec2::NEG_Y, 3, 0, 0.0);
        lay.crates.push(c);
        let _ = rng;
    }

    fn fen_pump(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Pumps on plinths, pipes along the walls.
        for (x, z) in [(-20.0, -26.0), (-8.0, -18.0)] {
            self.solid(Aabb::span(Vec3::new(x - 1.6, g, z - 1.2), Vec3::new(x + 1.6, g + 1.6, z + 1.2)), Paint::Teal);
            self.column(Vec2::new(x, z), 0.5, g + 1.6, g + 2.6, Paint::Iron);
            self.decor(Aabb::span(Vec3::new(x - 1.62, g + 1.0, z - 0.4), Vec3::new(x - 1.6, g + 1.3, z + 0.4)), Paint::Green);
        }
        for z in [-31.2, -10.8] {
            self.decor(Aabb::span(Vec3::new(-25.6, g + 3.6, z - 0.18), Vec3::new(-2.4, g + 3.95, z + 0.18)), Paint::Copper);
        }
        self.crates(Vec2::new(-22.5, -12.2), true);
        self.crates(Vec2::new(-4.5, -29.5), false);
        for (x, z) in [(-18.0, -15.0), (-18.0, -27.0), (-7.0, -27.0)] {
            self.hanging_light(Vec2::new(x, z), g + 5.0, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(-25.8, -16.5), Vec2::X, gun::BATTLE_RIFLE, 1600, 4);
        let p = self.machine(lay, Vec2::new(-15.0, -31.8), Vec2::Y, 4, 0, 0.0);
        lay.power = Some(p);
        let c = self.machine(lay, Vec2::new(-25.8, -28.0), Vec2::X, 4, 0, 0.0);
        lay.crates.push(c);
        let _ = rng;
    }

    fn fen_cold(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Freezer racks and frosted panels.
        for z in [15.0, 21.0, 26.5] {
            self.solid(Aabb::span(Vec3::new(-31.0, g, z - 0.5), Vec3::new(-22.0, g + 2.2, z + 0.5)), Paint::Bone);
            self.decor(Aabb::span(Vec3::new(-31.05, g + 1.6, z - 0.52), Vec3::new(-21.95, g + 1.66, z + 0.52)), Paint::Blue);
        }
        for x in [-35.7, -14.3] {
            self.decor(Aabb::span(Vec3::new(x - 0.05, g + 0.4, 12.0), Vec3::new(x + 0.05, g + 3.6, 28.0)), Paint::White);
        }
        for z in [13.0, 24.0] {
            self.hanging_light(Vec2::new(-25.0, z), g + 4.2, Paint::Blue);
        }
        Self::wall_buy(lay, Vec2::new(-30.0, 10.2), Vec2::Y, gun::SHOTGUN, 1200, 5);
        let m = self.machine(lay, Vec2::new(-35.8, 13.0), Vec2::X, 5, perk_id::FLEETFOOT, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-18.0, 29.8), Vec2::NEG_Y, 5, 0, 0.0);
        lay.crates.push(c);
        let _ = rng;
    }

    /// The glass gallery: one long hall of specimen cases the width of the station, an arc
    /// grate in front of its west windows.
    fn fen_gallery(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for (x0, x1) in [(-34.0, -30.0), (-22.0, -16.0), (6.0, 11.0), (24.0, 29.0), (36.0, 40.0)] {
            self.solid(Aabb::span(Vec3::new(x0, g, 34.4), Vec3::new(x1, g + 1.0, 35.6)), Paint::Bone);
            self.decor(Aabb::span(Vec3::new(x0 + 0.2, g + 1.0, 34.6), Vec3::new(x1 - 0.2, g + 1.5, 35.4)), Paint::Aether);
            self.decor(Aabb::span(Vec3::new(x0, g + 1.5, 34.4), Vec3::new(x1, g + 1.56, 35.6)), Paint::Steel);
        }
        for x in [-30.0, -18.0, -6.0, 6.0, 18.0, 30.0, 40.0] {
            self.hanging_light(Vec2::new(x, 35.0), g + 4.5, Paint::Aether);
        }
        Self::wall_buy(lay, Vec2::new(-18.0, 39.8), Vec2::NEG_Y, gun::LEVER, 1000, 6);
        Self::wall_buy(lay, Vec2::new(30.0, 30.2), Vec2::Y, gun::DRUM_SMG, 1300, 6);
        let m = self.machine(lay, Vec2::new(22.0, 39.8), Vec2::NEG_Y, 6, perk_id::SCRAP_MAGNET, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(40.0, 39.8), Vec2::NEG_Y, 6, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(2.0, 39.8), Vec2::NEG_Y, 6, g);
        self.horde_trap(lay, (-12.0, -4.0, 31.0, 38.6), Vec2::new(-16.0, 30.2), Vec2::Y, 6);
    }

    /// The observatory: a tall dome room, the telescope on its plinth, and an upper deck along
    /// the north wall (stairs at both ends) with the reforge on it.
    fn fen_observatory(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        let top = g + 3.2;
        self.deck(20.0, 42.0, 24.0, 29.8, g, top, 24.0, (22.0, 40.0), &[26.0, 31.0, 36.0]);
        self.stairs_z(20.0, 22.0, 24.0, -1.0, g, top);
        self.stairs_z(40.0, 42.0, 24.0, -1.0, g, top);
        // The telescope: a plinth and a long tube pointing up at the roof hatch.
        self.solid(Aabb::span(Vec3::new(27.5, g, 12.5), Vec3::new(30.5, g + 1.2, 15.5)), Paint::Steel);
        self.column(Vec2::new(29.0, 14.0), 0.5, g + 1.2, g + 2.4, Paint::Dark);
        for k in 0..5 {
            let y = g + 2.4 + k as f32 * 0.7;
            self.decor(Aabb::new(Vec3::new(29.0, y, 14.0 + k as f32 * 0.35), Vec3::new(0.45, 0.36, 0.45)), if k == 4 { Paint::Aether } else { Paint::Bone });
        }
        self.decor(Aabb::span(Vec3::new(26.0, g + 6.95, 13.0), Vec3::new(32.0, g + 7.05, 17.0)), Paint::Blue);
        for (x, z) in [(18.0, 14.0), (38.0, 14.0), (31.0, 20.0)] {
            self.hanging_light(Vec2::new(x, z), g + 7.0, Paint::Violet);
        }
        Self::wall_buy(lay, Vec2::new(14.2, 19.0), Vec2::X, gun::SNIPER, 1750, 7);
        let m = self.machine(lay, Vec2::new(43.8, 17.5), Vec2::NEG_X, 7, perk_id::SPARE_SOCKET, 2.2);
        lay.perks.push(m);
        let f = self.machine_on(lay, Vec2::new(31.0, 29.8), Vec2::NEG_Y, 7, 0, 1.6, top);
        lay.forge = Some(f);
        self.relay(lay, Vec2::new(25.0, 29.8), Vec2::NEG_Y, 7, top);
    }

    /// The pipe tunnel: a tight run down the west side, pipes along both walls, an arc grate.
    fn fen_tunnel(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        for x in [-39.6, -36.4] {
            self.decor(Aabb::span(Vec3::new(x - 0.15, g + 2.5, -32.0), Vec3::new(x + 0.15, g + 2.8, 30.0)), Paint::Copper);
            self.decor(Aabb::span(Vec3::new(x - 0.1, g + 2.9, -32.0), Vec3::new(x + 0.1, g + 3.1, 30.0)), Paint::Teal);
        }
        let mut z = -28.0;
        while z < 28.0 {
            self.hanging_light(Vec2::new(-38.0, z), g + 3.4, Paint::Green);
            z += 9.0;
        }
        Self::wall_buy(lay, Vec2::new(-36.2, 14.0), Vec2::NEG_X, gun::CQB, 1200, 8);
        self.horde_trap(lay, (-39.6, -36.4, -6.0, 2.0), Vec2::new(-36.2, -8.0), Vec2::NEG_X, 8);
    }

    /// The reed yard: an open mudflat along the south, sluice kerbs and a beached skiff.
    fn fen_yard(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        for (x0, x1) in [(-34.0, -20.0), (-14.0, 2.0), (10.0, 30.0), (36.0, 50.0)] {
            self.solid(Aabb::span(Vec3::new(x0, g, -40.5), Vec3::new(x1, g + 0.6, -39.5)), Paint::Concrete);
            self.decor(Aabb::span(Vec3::new(x0, g + 0.01, -39.5), Vec3::new(x1, g + 0.03, -38.0)), Paint::Dark);
        }
        self.solid(Aabb::span(Vec3::new(0.0, g, -46.5), Vec3::new(6.0, g + 1.3, -43.5)), Paint::Rust);
        self.decor(Aabb::span(Vec3::new(1.0, g + 1.3, -46.0), Vec3::new(3.5, g + 2.2, -44.0)), Paint::White);
        for _ in 0..14 {
            let p = Vec2::new(rng.range(-38.0, 52.0), rng.range(-38.0, -34.0));
            self.props.push(Prop { kind: PropKind::Bush, pos: Vec3::new(p.x, g, p.y), yaw: rng.range(0.0, TAU), scale: rng.range(0.8, 1.3) });
        }
        for p in [Vec2::new(-38.8, -46.8), Vec2::new(52.8, -46.8), Vec2::new(14.0, -33.2), Vec2::new(-20.0, -46.8)] {
            self.lamp(p);
        }
        Self::wall_buy(lay, Vec2::new(0.0, -32.2), Vec2::NEG_Y, gun::BURST, 1200, 9);
        let c = self.machine(lay, Vec2::new(-16.0, -47.8), Vec2::Y, 9, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(26.0, -47.8), Vec2::Y, 9, g);
    }

    /// The hangar: a tall shed with a hover skiff up on blocks.
    fn fen_hangar(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        self.solid(Aabb::span(Vec3::new(46.0, g, -28.0), Vec3::new(51.0, g + 1.4, -20.0)), Paint::Teal);
        self.solid(Aabb::span(Vec3::new(47.0, g + 1.4, -26.0), Vec3::new(50.0, g + 2.4, -22.0)), Paint::White);
        self.decor(Aabb::span(Vec3::new(46.9, g + 1.6, -22.05), Vec3::new(50.1, g + 2.2, -22.0)), Paint::Screen);
        self.crates(Vec2::new(37.0, -29.5), true);
        self.crates(Vec2::new(52.0, -2.0), false);
        self.decor(Aabb::span(Vec3::new(34.0, g + 5.0, -14.2), Vec3::new(54.0, g + 5.3, -13.8)), Paint::Gold);
        for (x, z) in [(40.0, -20.0), (48.0, -8.0), (40.0, 2.0)] {
            self.hanging_light(Vec2::new(x, z), g + 6.0, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(34.2, 4.0), Vec2::X, gun::MINIGUN, 2500, 10);
        let c = self.machine(lay, Vec2::new(46.0, 9.8), Vec2::NEG_Y, 10, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(53.8, 3.0), Vec2::NEG_X, 10, g);
    }

    /// Runs `build` as if the map's ground were at `floor` (walls, doors, traps and machines on
    /// an upper storey).
    fn on_floor<R>(&mut self, lay: &mut HordeLayout, floor: f32, build: impl FnOnce(&mut Self, &mut HordeLayout) -> R) -> R {
        let ground = lay.ground;
        lay.ground = floor;
        let r = build(self, lay);
        lay.ground = ground;
        r
    }

    /// Hides the map's three curios: each on top of a prop (a crate, shelf, cabinet or table
    /// at chest height, with room above it) in a different room, well apart, out of the
    /// starting room and clear of anything to buy or use.
    fn place_curios(&self, lay: &mut HordeLayout) {
        let mut statics = crate::collide::StaticWorld::new(self.recipe.half_extent);
        for b in self.solids() {
            statics.add(b);
        }
        let mut busy: Vec<Vec3> = lay.perks.iter().chain(&lay.crates).chain(&lay.relays).chain(&lay.parts).map(|m| m.pos).collect();
        busy.extend([lay.forge, lay.bench, lay.mod_bench, lay.power, lay.altar].into_iter().flatten().map(|m| m.pos));
        busy.extend(lay.buys.iter().map(|b| b.pos));
        busy.extend(lay.traps.iter().map(|t| t.panel.pos));
        busy.extend(lay.doors.iter().map(|d| d.aabb.center));
        // Not on a window's sill either, where the boards go up.
        busy.extend(lay.windows.iter().map(|w| w.center));
        let salt = lay.name.bytes().fold(0x9e37_79b9u32, |h, b| h.rotate_left(5) ^ u32::from(b)).wrapping_mul(0x85eb_ca6b);
        let mut candidates: Vec<(u32, Vec3, u8)> = self
            .blocks
            .iter()
            .filter(|b| b.solid && !b.hidden)
            .filter_map(|b| {
                let (c, h) = (b.aabb.center, b.aabb.half);
                if h.x < 0.12 || h.z < 0.12 || h.x > 1.6 || h.z > 1.6 {
                    return None;
                }
                let top = c.y + h.y;
                let base = self.height(c.x, c.z).max(lay.ground).max(statics.support(c.x, c.z, c.y - h.y + 0.05));
                let raised = top - base;
                let spot = Vec3::new(c.x, top, c.z);
                let zone = lay.zone_of(spot + Vec3::Y * 0.3)?;
                let fits = (0.75..=2.3).contains(&raised)
                    && zone != 0
                    && !statics.blocked(c.x, c.z, top, 0.8, 0.22)
                    && busy.iter().all(|m| m.distance(spot) > 2.5);
                let key = ((c.x * 7.3 + c.z * 13.1 + top * 3.7) as i32 as u32 ^ salt).wrapping_mul(0x2c1b_3c6d);
                fits.then_some((key, spot + Vec3::Y * 0.2, zone))
            })
            .collect();
        candidates.sort_by_key(|c| c.0);
        for apart in [26.0, 16.0, 8.0, 0.0] {
            let mut picked: Vec<(Vec3, u8)> = Vec::new();
            for &(_, at, zone) in &candidates {
                if picked.len() < 3 && picked.iter().all(|(p, z)| *z != zone && p.distance(at) >= apart) {
                    picked.push((at, zone));
                }
            }
            if picked.len() == 3 {
                lay.curios = picked.into_iter().map(|(at, _)| at).collect();
                return;
            }
        }
    }
}

/// Duskfall Pyramid: a burial valley in the desert at dusk, cut deep into the rock. You start in
/// the dig camp at its mouth; canyons wind from there past the embalming hall and the scribe
/// house, the colonnades, the serpent well, the sun shrine, the tomb of kings, the obelisk garden
/// and the processional avenue, all the way round the great stepped pyramid in the middle: a
/// passage runs through its base past the burial chamber, and the reforge waits on its summit.
impl World {
    pub(super) fn necropolis(&mut self, rng: &mut Rng) {
        let g = NECRO_GROUND;
        let mut lay = HordeLayout { name: "DUSKFALL PYRAMID", ground: g, ..Default::default() };
        use Cut::{Door, Window};
        let v = Vec2::new;
        lay.zones = Self::zones(&["DIG CAMP", "EMBALMING HALL", "SCRIBE HOUSE", "WEST COLONNADE", "EAST COLONNADE", "SERPENT WELL", "SUN SHRINE", "TOMB OF KINGS", "OBELISK GARDEN", "PROCESSIONAL", "GREAT PYRAMID"].map(|n| (n, None)));
        self.land = Some(Box::new(Land {
            ground: g,
            cliff: 6.2,
            thick: 15.0,
            beyond: Beyond::Dunes,
            rough: 1.6,
            humps: 0.6,
            colors: [[0.62, 0.48, 0.30], [0.70, 0.55, 0.36], [0.52, 0.33, 0.20], [0.66, 0.46, 0.28], [0.60, 0.47, 0.31]],
            peaks: vec![(v(-38.0, 20.0), 18.0, 6.0), (v(40.0, 28.0), 16.0, 5.0), (v(-28.0, -44.0), 14.0, 5.0), (v(26.0, -44.0), 14.0, 4.0), (v(104.0, -78.0), 26.0, 8.0)],
            ..Default::default()
        }));
        let stone = Paint::Sandstone;
        let camp = Pose { from: v(0.0, -32.0), to: v(-10.0, -80.0), yaw: 0.1 };
        let embalming = Pose { from: v(-32.0, -32.0), to: v(-58.0, -66.0), yaw: 0.3 };
        let scribes = Pose { from: v(32.0, -32.0), to: v(40.0, -74.0), yaw: -0.35 };
        let west = Pose { from: v(-32.0, -9.0), to: v(-78.0, -24.0), yaw: 0.9 };
        let east = Pose { from: v(32.0, -9.0), to: v(76.0, -44.0), yaw: -0.7 };
        let well = Pose { from: v(-32.0, 9.0), to: v(-78.0, 20.0), yaw: 0.2 };
        let shrine = Pose { from: v(32.0, 9.0), to: v(78.0, 4.0), yaw: -0.15 };
        let tomb = Pose { from: v(-32.0, 32.0), to: v(-56.0, 66.0), yaw: -0.3 };
        let garden = Pose { from: v(32.0, 32.0), to: v(68.0, 52.0), yaw: 0.3 };
        let avenue = Pose { from: v(0.0, 32.0), to: v(6.0, 74.0), yaw: 0.15 };
        let pyramid = Pose { from: v(0.0, 0.0), to: v(0.0, -4.0), yaw: 0.4 };

        // ---- The three halls that stand on their own.
        let halls: [(u8, Pose, (f32, f32, f32, f32), Paint, Sides, &[Way]); 3] = [
            (1, embalming, (-46.0, -18.0, -46.0, -18.0), Paint::Slate,
                Sides { south: &[Window(-38.0, 1, 0.0), Window(-26.0, 1, 0.0)], north: &[Door(-32.0, 2.4)], west: &[Window(-38.0, 1, 0.0), Window(-28.0, 1, 0.0)], east: &[Door(-32.0, 2.4)], ..Default::default() },
                &[(v(-18.0, -32.0), false, (0, 1), 750, false), (v(-32.0, -18.0), true, (3, 1), 1000, true)]),
            (2, scribes, (18.0, 46.0, -46.0, -18.0), Paint::Planks,
                Sides { south: &[Window(25.0, 2, 0.0), Window(39.0, 2, 0.0)], north: &[Door(32.0, 2.4)], west: &[Door(-32.0, 2.4)], east: &[Window(-39.0, 2, 0.0), Window(-30.0, 2, 0.0)], ..Default::default() },
                &[(v(18.0, -32.0), false, (0, 2), 750, true), (v(32.0, -18.0), true, (4, 2), 1000, false)]),
            (7, tomb, (-46.0, -18.0, 18.0, 46.0), Paint::Slate,
                Sides { south: &[Door(-32.0, 2.4)], north: &[Window(-38.0, 7, 0.0), Window(-26.0, 7, 0.0)], west: &[Window(27.5, 7, 0.0), Window(40.0, 7, 0.0)], east: &[Door(32.0, 2.4)], ..Default::default() },
                &[(v(-32.0, 18.0), true, (5, 7), 1250, true), (v(-18.0, 32.0), false, (9, 7), 1250, false)]),
        ];
        for (zone, pose, rect, floor, sides, ways) in halls {
            let m = self.mark(&lay);
            self.hall(&mut lay, rect, 4.5, (stone, floor, Paint::Glyph), sides, ways, false);
            // Battered corners, and a gilt lintel over each way in.
            let (x0, x1, z0, z1) = rect;
            for x in [x0, x1] {
                for z in [z0, z1] {
                    self.solid(Aabb::span(Vec3::new(x - 0.7, g - 0.5, z - 0.7), Vec3::new(x + 0.7, g + 3.2, z + 0.7)), stone);
                    self.decor(Aabb::span(Vec3::new(x - 0.55, g + 3.2, z - 0.55), Vec3::new(x + 0.55, g + 5.1, z + 0.55)), stone);
                }
            }
            for &(at, along_x, ..) in ways {
                let half = if along_x { Vec3::new(1.9, 0.25, 0.42) } else { Vec3::new(0.42, 0.25, 1.9) };
                self.decor(Aabb::new(Vec3::new(at.x, g + DOORWAY + 0.25, at.y), half), Paint::Gold);
            }
            match zone {
                1 => self.necro_embalming(&mut lay, rng),
                2 => self.necro_scribes(&mut lay),
                _ => self.necro_tomb(&mut lay),
            }
            self.erect(&mut lay, m, &[zone], rect, pose);
        }

        // ---- Everything out under the sky.
        for (zone, pose, rect, r) in [
            (0u8, camp, (-18.0, 18.0, -46.0, -18.0), 7.0),
            (3, west, (-46.0, -18.0, -18.0, 0.0), 5.0),
            (4, east, (18.0, 46.0, -18.0, 0.0), 5.0),
            (5, well, (-46.0, -18.0, 0.0, 18.0), 5.0),
            (6, shrine, (18.0, 46.0, 0.0, 18.0), 5.0),
            (8, garden, (18.0, 46.0, 18.0, 46.0), 6.0),
            (9, avenue, (-18.0, 18.0, 18.0, 46.0), 7.0),
            (10, pyramid, (-18.5, 18.5, -18.5, 18.5), 7.5),
        ] {
            let m = self.mark(&lay);
            match zone {
                0 => {
                    self.necro_camp(&mut lay, rng);
                    Self::wall_buy(&mut lay, v(-17.8, -28.5), Vec2::X, gun::PISTOL, 0, 0);
                }
                3 => self.necro_colonnade(&mut lay, -1.0),
                4 => self.necro_colonnade(&mut lay, 1.0),
                5 => self.necro_well(&mut lay),
                6 => self.necro_shrine(&mut lay),
                8 => self.necro_garden(&mut lay, rng),
                9 => self.necro_processional(&mut lay),
                _ => self.necro_pyramid(&mut lay),
            }
            self.back_up(&lay, &m, stone);
            if zone == 6 {
                // The Duskfall Sunstaff is put together on the sun altar itself.
                lay.altar = Some(self.machine(&mut lay, v(36.0, 9.0), Vec2::NEG_X, 6, 0, 0.0));
            }
            self.set_down(&mut lay, m, pose);
            self.court(&mut lay, zone, pose, rect, r);
        }

        // ---- The canyons.
        let out = |pose: Pose, x: f32, z: f32| pose.world(v(x, z));
        self.trail(&mut lay, 0, &[v(-22.0, -78.0), v(-34.0, -75.0), out(embalming, -17.5, -32.0)], 2.8);
        self.trail(&mut lay, 0, &[v(3.0, -82.0), v(15.0, -84.0), out(scribes, 17.5, -32.0)], 2.8);
        self.trail(&mut lay, 3, &[out(embalming, -32.0, -17.5), v(-54.0, -42.0), v(-65.0, -36.0), v(-73.0, -29.0)], 2.7);
        self.trail(&mut lay, 4, &[out(scribes, 32.0, -17.5), v(39.0, -49.0), v(53.0, -48.0), v(68.0, -51.0)], 2.7);
        self.trail(&mut lay, 5, &[v(-72.0, 23.0), v(-62.0, 34.0), v(-50.0, 40.0), out(tomb, -32.0, 17.5)], 2.7);
        self.trail(&mut lay, 9, &[v(-6.0, 77.0), v(-20.0, 79.0), v(-31.0, 72.0), out(tomb, -17.5, 32.0)], 2.7);
        for (points, k, zones, price, debris) in [
            (&[v(-8.0, -70.0), v(-3.0, -58.0), v(-11.0, -44.0), v(-5.0, -30.0), v(-3.0, -20.0)][..], 2usize, (0u8, 10u8), 2000u32, false),
            (&[v(-72.0, -28.0), v(-54.0, -26.0), v(-42.0, -13.0), v(-26.0, -11.0), v(-14.0, -8.0)], 2, (3, 10), 2000, false),
            (&[v(70.0, -44.0), v(54.0, -35.0), v(44.0, -20.0), v(29.0, -15.0), v(14.0, -9.0)], 2, (4, 10), 2000, false),
            (&[v(70.0, 4.0), v(57.0, 0.0), v(46.0, 8.0), v(30.0, 2.0), v(14.0, 0.0)], 2, (6, 10), 2000, true),
            (&[v(4.0, 66.0), v(10.0, 49.0), v(-2.0, 37.0), v(5.0, 24.0), v(2.0, 10.0)], 1, (9, 10), 2000, false),
            (&[v(-84.0, -14.0), v(-88.0, -3.0), v(-79.0, 5.0), v(-78.0, 15.0)], 1, (3, 5), 1000, false),
            (&[v(83.0, -38.0), v(89.0, -25.0), v(80.0, -14.0), v(79.0, 0.0)], 1, (4, 6), 1000, true),
            (&[v(80.0, 8.0), v(89.0, 21.0), v(81.0, 32.0), v(74.0, 44.0)], 1, (6, 8), 1250, false),
            (&[v(60.0, 54.0), v(45.0, 52.0), v(35.0, 63.0), v(18.0, 72.0)], 1, (8, 9), 1250, true),
        ] {
            self.gated(&mut lay, points, 2.9, k, zones, price, debris, stone);
        }

        // ---- Where the dead come from: up out of the dunes, and out of cracks in the rock.
        self.front(&mut lay, 0, v(-25.0, -91.8), v(1.0, -94.4), true, 4, 4.5, stone, 0.0);
        self.front(&mut lay, 9, v(-7.0, 89.2), v(21.0, 85.0), false, 3, 4.5, stone, 0.0);
        for (zone, from, to) in [
            (3u8, v(-84.0, -18.0), v(-97.0, -14.0)),
            (3, v(-80.0, -28.0), v(-93.0, -38.0)),
            (4, v(82.0, -44.0), v(96.0, -53.0)),
            (4, v(72.0, -50.0), v(76.0, -67.0)),
            (5, v(-86.0, 22.0), v(-99.0, 24.0)),
            (5, v(-78.0, 24.0), v(-81.0, 41.0)),
            (6, v(86.0, 9.0), v(100.0, 14.0)),
            (6, v(86.0, 0.0), v(100.0, -5.0)),
            (8, v(76.0, 50.0), v(94.0, 48.0)),
            (8, v(76.0, 60.0), v(89.0, 73.0)),
            (8, v(64.0, 60.0), v(60.0, 79.0)),
            (10, v(-10.0, 6.0), v(-25.0, 19.0)),
            (10, v(12.0, 6.0), v(27.0, 19.0)),
        ] {
            self.breach(&mut lay, zone, from, to, stone);
        }

        self.spawn = out(camp, 0.0, -32.0);
        // (Where the supply crate is to begin with.)
        lay.crates.sort_by_key(|c| c.zone != 2);
        self.wonder_parts(&mut lay, [(out(embalming, -36.0, -40.0), 1), (out(tomb, -26.0, 42.0), 7), (out(garden, 40.0, 40.0), 8)]);
        self.finish_horde(lay);
        self.necro_outside();
        self.wilds(rng, &[(PropKind::Palm, 0.8, 1.2), (PropKind::Rock, 1.0, 2.8), (PropKind::Rock, 1.0, 2.0), (PropKind::Ruin, 0.8, 1.6)], 220, 46);
    }

    /// A fire bowl on a stand, with a real light over it.
    fn brazier(&mut self, p: Vec2, floor: f32) {
        self.solid(Aabb::span(Vec3::new(p.x - 0.18, floor, p.y - 0.18), Vec3::new(p.x + 0.18, floor + 0.95, p.y + 0.18)), Paint::Dark);
        self.decor(Aabb::span(Vec3::new(p.x - 0.42, floor + 0.95, p.y - 0.42), Vec3::new(p.x + 0.42, floor + 1.2, p.y + 0.42)), Paint::Copper);
        self.decor(Aabb::span(Vec3::new(p.x - 0.3, floor + 1.2, p.y - 0.3), Vec3::new(p.x + 0.3, floor + 1.42, p.y + 0.3)), Paint::Glow);
        self.decor(Aabb::span(Vec3::new(p.x - 0.14, floor + 1.42, p.y - 0.14), Vec3::new(p.x + 0.14, floor + 1.7, p.y + 0.14)), Paint::Spark);
        self.lights.push(super::MapLight { at: Vec3::new(p.x, floor + 2.0, p.y), paint: Paint::Glow, intensity: 60_000.0, range: 10.0, ..Default::default() });
        self.flames.push(Vec3::new(p.x, floor + 1.4, p.y));
    }

    /// A squared stone column with a base and a capital, `top` above the floor.
    fn pillar(&mut self, p: Vec2, top: f32, paint: Paint) {
        let g = NECRO_GROUND;
        self.solid(Aabb::span(Vec3::new(p.x - 0.55, g, p.y - 0.55), Vec3::new(p.x + 0.55, g + 0.35, p.y + 0.55)), Paint::Sandstone);
        self.solid(Aabb::span(Vec3::new(p.x - 0.4, g + 0.35, p.y - 0.4), Vec3::new(p.x + 0.4, g + top - 0.4, p.y + 0.4)), paint);
        self.decor(Aabb::span(Vec3::new(p.x - 0.62, g + top - 0.4, p.y - 0.62), Vec3::new(p.x + 0.62, g + top, p.y + 0.62)), Paint::Sandstone);
        self.decor(Aabb::span(Vec3::new(p.x - 0.42, g + top - 0.9, p.y - 0.42), Vec3::new(p.x + 0.42, g + top - 0.6, p.y + 0.42)), Paint::Teal);
    }

    /// A stone coffin with a gilded lid.
    fn sarcophagus(&mut self, c: Vec2, along_x: bool, floor: f32) {
        let half = if along_x { Vec2::new(1.1, 0.5) } else { Vec2::new(0.5, 1.1) };
        self.solid(Aabb::span(Vec3::new(c.x - half.x, floor, c.y - half.y), Vec3::new(c.x + half.x, floor + 0.85, c.y + half.y)), Paint::Sandstone);
        self.decor(Aabb::span(Vec3::new(c.x - half.x + 0.08, floor + 0.85, c.y - half.y + 0.08), Vec3::new(c.x + half.x - 0.08, floor + 0.97, c.y + half.y - 0.08)), Paint::Gold);
        let head = if along_x { Vec3::new(c.x + half.x - 0.35, floor + 1.02, c.y) } else { Vec3::new(c.x, floor + 1.02, c.y + half.y - 0.35) };
        self.decor(Aabb::new(head, Vec3::new(0.18, 0.06, 0.18)), Paint::Teal);
    }

    /// An obelisk: a tall tapering needle of carved stone with a gilt tip.
    fn obelisk(&mut self, p: Vec2, height: f32, base: f32) {
        self.solid(Aabb::span(Vec3::new(p.x - 1.0, base, p.y - 1.0), Vec3::new(p.x + 1.0, base + 0.6, p.y + 1.0)), Paint::Sandstone);
        let mut y = base + 0.6;
        let steps = 5;
        for k in 0..steps {
            let r = 0.62 - k as f32 * 0.07;
            let h = (height - 1.2) / steps as f32;
            self.solid(Aabb::span(Vec3::new(p.x - r, y, p.y - r), Vec3::new(p.x + r, y + h, p.y + r)), Paint::Glyph);
            y += h;
        }
        self.decor(Aabb::span(Vec3::new(p.x - 0.3, y, p.y - 0.3), Vec3::new(p.x + 0.3, y + 0.35, p.y + 0.3)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(p.x - 0.12, y + 0.35, p.y - 0.12), Vec3::new(p.x + 0.12, y + 0.6, p.y + 0.12)), Paint::Gold);
    }

    /// A crouching guardian beast on a plinth (blocky, faces along `face`).
    fn guardian(&mut self, p: Vec2, face: f32) {
        let g = NECRO_GROUND;
        self.solid(Aabb::span(Vec3::new(p.x - 0.8, g, p.y - 1.4), Vec3::new(p.x + 0.8, g + 0.9, p.y + 1.4)), Paint::Sandstone);
        self.decor(Aabb::span(Vec3::new(p.x - 0.6, g + 0.9, p.y - 1.1), Vec3::new(p.x + 0.6, g + 1.6, p.y + 1.1)), Paint::Sandstone);
        let head = Vec3::new(p.x, g + 2.0, p.y + face * 0.9);
        self.decor(Aabb::new(head, Vec3::new(0.45, 0.45, 0.4)), Paint::Sandstone);
        self.decor(Aabb::new(head + Vec3::new(0.0, 0.1, face * 0.41), Vec3::new(0.3, 0.08, 0.02)), Paint::Aether);
        for s in [-1.0, 1.0] {
            self.decor(Aabb::new(head + Vec3::new(s * 0.52, -0.15, 0.0), Vec3::new(0.08, 0.5, 0.3)), Paint::Teal);
        }
    }

    /// A canvas tent: poles, a canopy and a cot under it.
    fn tent(&mut self, c: Vec2, paint: Paint) {
        let g = NECRO_GROUND;
        for (dx, dz) in [(-1.6, -1.3), (1.6, -1.3), (-1.6, 1.3), (1.6, 1.3)] {
            self.decor(Aabb::span(Vec3::new(c.x + dx - 0.04, g, c.y + dz - 0.04), Vec3::new(c.x + dx + 0.04, g + 2.3, c.y + dz + 0.04)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(c.x - 1.8, g + 2.3, c.y - 1.5), Vec3::new(c.x + 1.8, g + 2.38, c.y + 1.5)), paint);
        self.decor(Aabb::span(Vec3::new(c.x - 1.8, g + 2.38, c.y - 0.5), Vec3::new(c.x + 1.8, g + 2.6, c.y + 0.5)), paint);
        self.decor(Aabb::span(Vec3::new(c.x - 1.8, g + 1.5, c.y - 1.52), Vec3::new(c.x + 1.8, g + 2.3, c.y - 1.48)), paint);
        self.solid(Aabb::span(Vec3::new(c.x - 1.0, g, c.y + 0.2), Vec3::new(c.x + 1.0, g + 0.45, c.y + 1.0)), Paint::Navy);
    }

    fn necro_camp(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // The dig: a roped-off trench of dark earth, a sieve frame and spoil heaps.
        self.flat(-9.0, 9.0, -26.0, -22.0, g + 0.008, Paint::Dark);
        for x in [-9.0, -3.0, 3.0, 9.0] {
            for z in [-26.0, -22.0] {
                self.decor(Aabb::span(Vec3::new(x - 0.05, g, z - 0.05), Vec3::new(x + 0.05, g + 0.9, z + 0.05)), Paint::Wood);
            }
        }
        for z in [-26.0, -22.0] {
            self.decor(Aabb::span(Vec3::new(-9.0, g + 0.82, z - 0.015), Vec3::new(9.0, g + 0.85, z + 0.015)), Paint::Red);
        }
        for (x, z, r) in [(-14.0, -22.0, 1.4), (13.0, -21.5, 1.1)] {
            self.solid(Aabb::span(Vec3::new(x - r, g, z - r), Vec3::new(x + r, g + 0.5, z + r)), Paint::Sand);
            self.decor(Aabb::span(Vec3::new(x - r * 0.6, g + 0.5, z - r * 0.6), Vec3::new(x + r * 0.6, g + 0.85, z + r * 0.6)), Paint::Sand);
        }
        self.tent(Vec2::new(-11.0, -40.0), Paint::Mustard);
        self.tent(Vec2::new(-4.0, -40.5), Paint::Cream);
        self.solid(Aabb::span(Vec3::new(5.0, g, -41.5), Vec3::new(8.0, g + 0.9, -40.0)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(5.4, g + 0.9, -41.2), Vec3::new(6.2, g + 1.2, -40.6)), Paint::Screen);
        self.decor(Aabb::span(Vec3::new(6.6, g + 0.9, -41.3), Vec3::new(7.6, g + 0.95, -40.3)), Paint::Cream);
        self.crates(Vec2::new(11.5, -43.5), true);
        self.crates(Vec2::new(-15.5, -43.0), false);
        self.crates(Vec2::new(14.5, -28.0), false);
        // String lights across the camp.
        let mut x = -15.0;
        while x <= 15.0 {
            self.decor(Aabb::new(Vec3::new(x, g + 3.3 - 0.25 * (x / 15.0).powi(2), -34.0), Vec3::new(0.07, 0.07, 0.07)), if (x as i32).rem_euclid(2) == 0 { Paint::Glow } else { Paint::Gold });
            x += 1.5;
        }
        for z in [-34.0] {
            for x in [-17.6, 17.6] {
                self.decor(Aabb::span(Vec3::new(x - 0.05, g, z - 0.05), Vec3::new(x + 0.05, g + 3.4, z + 0.05)), Paint::Wood);
            }
        }
        self.brazier(Vec2::new(-6.0, -30.0), g);
        self.brazier(Vec2::new(6.0, -30.0), g);
        self.lamp(Vec2::new(-16.5, -20.0));
        self.lamp(Vec2::new(16.5, -44.0));
        Self::wall_buy(lay, Vec2::new(-9.0, -18.2), Vec2::NEG_Y, gun::DMR, 500, 0);
        Self::wall_buy(lay, Vec2::new(-17.8, -24.0), Vec2::X, gun::MACHINE_PISTOL, 600, 0);
        let m = self.machine(lay, Vec2::new(17.8, -24.0), Vec2::NEG_X, 0, perk_id::PATCH_UP, 2.2);
        lay.perks.push(m);
        lay.bench = Some(self.machine(lay, Vec2::new(17.8, -37.0), Vec2::NEG_X, 0, 0, 1.0));
        lay.mod_bench = Some(self.machine(lay, Vec2::new(17.8, -41.5), Vec2::NEG_X, 0, 0, 1.0));
        let _ = rng;
    }

    fn necro_embalming(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        // Stone tables with shrouded shapes, jars along the walls, linen hung to dry.
        for (x, z) in [(-38.0, -34.0), (-30.0, -34.0), (-38.0, -26.0), (-30.0, -26.0)] {
            self.solid(Aabb::span(Vec3::new(x - 1.2, g, z - 0.55), Vec3::new(x + 1.2, g + 0.9, z + 0.55)), Paint::Sandstone);
            self.decor(Aabb::span(Vec3::new(x - 0.95, g + 0.9, z - 0.3), Vec3::new(x + 0.95, g + 1.15, z + 0.3)), Paint::Cream);
            self.decor(Aabb::new(Vec3::new(x + 0.75, g + 1.2, z), Vec3::new(0.18, 0.12, 0.2)), Paint::Bone);
        }
        for k in 0..8 {
            let x = -44.6 + k as f32 * 1.1;
            if (x + 38.0).abs() < 1.2 || (x + 26.0).abs() < 1.2 {
                continue;
            }
            let h = rng.range(0.5, 0.8);
            self.decor(Aabb::span(Vec3::new(x - 0.22, g, -20.0), Vec3::new(x + 0.22, g + h, -19.4)), if k % 3 == 0 { Paint::Teal } else { Paint::Sand });
            self.decor(Aabb::span(Vec3::new(x - 0.14, g + h, -19.9), Vec3::new(x + 0.14, g + h + 0.16, -19.5)), Paint::Gold);
        }
        for z in [-40.0, -22.0] {
            self.decor(Aabb::span(Vec3::new(-44.0, g + 3.4, z - 0.01), Vec3::new(-20.0, g + 3.42, z + 0.01)), Paint::Dark);
            let mut x = -43.0;
            while x < -21.0 {
                self.decor(Aabb::span(Vec3::new(x - 0.5, g + 2.3, z - 0.02), Vec3::new(x + 0.5, g + 3.4, z + 0.02)), Paint::Cream);
                x += 3.3;
            }
        }
        for (x, z) in [(-34.0, -30.0), (-24.0, -40.0)] {
            self.hanging_light(Vec2::new(x, z), g + 4.5, Paint::Glow);
        }
        self.brazier(Vec2::new(-21.0, -44.0), g);
        Self::wall_buy(lay, Vec2::new(-24.0, -18.2), Vec2::NEG_Y, gun::SMG, 1000, 1);
        Self::wall_buy(lay, Vec2::new(-18.2, -42.0), Vec2::NEG_X, gun::BREACHER, 1500, 1);
        let m = self.machine(lay, Vec2::new(-45.8, -22.0), Vec2::X, 1, perk_id::QUICKFIX, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-32.0, -45.8), Vec2::Y, 1, 0, 0.0);
        lay.crates.push(c);
        self.relay(lay, Vec2::new(-45.8, -43.0), Vec2::X, 1, g);
    }

    fn necro_scribes(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // Shelves of scroll pigeonholes, writing desks, a big star map on the floor.
        for z in [-42.0, -36.0] {
            self.solid(Aabb::span(Vec3::new(28.0, g, z - 0.4), Vec3::new(40.0, g + 2.2, z + 0.4)), Paint::Wood);
            for k in 0..12 {
                for row in 0..3 {
                    let x = 28.5 + k as f32;
                    let y = g + 0.4 + row as f32 * 0.65;
                    for s in [-1.0, 1.0] {
                        self.decor(Aabb::new(Vec3::new(x, y, z + s * 0.41), Vec3::new(0.3, 0.18, 0.01)), if (k + row) % 4 == 0 { Paint::Bone } else { Paint::Cream });
                    }
                }
            }
        }
        for (x, z) in [(24.0, -28.0), (31.0, -28.0), (38.0, -28.0)] {
            self.solid(Aabb::span(Vec3::new(x - 1.2, g, z - 0.6), Vec3::new(x + 1.2, g + 0.8, z + 0.6)), Paint::Wood);
            self.decor(Aabb::span(Vec3::new(x - 0.8, g + 0.8, z - 0.4), Vec3::new(x + 0.4, g + 0.82, z + 0.3)), Paint::Cream);
            self.decor(Aabb::new(Vec3::new(x + 0.8, g + 0.9, z), Vec3::new(0.08, 0.1, 0.08)), Paint::Dark);
        }
        self.flat(24.0, 40.0, -33.0, -31.0, g + 0.006, Paint::Navy);
        for k in 0..9 {
            let x = 25.0 + k as f32 * 1.8;
            self.flat(x - 0.12, x + 0.12, -32.2, -31.8 + if k % 2 == 0 { 0.3 } else { -0.3 }, g + 0.01, Paint::Gold);
        }
        for (x, z) in [(32.0, -39.0), (24.0, -24.0)] {
            self.hanging_light(Vec2::new(x, z), g + 4.5, Paint::Glow);
        }
        Self::wall_buy(lay, Vec2::new(18.2, -24.0), Vec2::X, gun::PDW, 1100, 2);
        Self::wall_buy(lay, Vec2::new(24.0, -18.2), Vec2::NEG_Y, gun::BULLPUP, 1400, 2);
        let m = self.machine(lay, Vec2::new(45.8, -22.0), Vec2::NEG_X, 2, perk_id::HAIR_TRIGGER, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(32.0, -45.8), Vec2::Y, 2, 0, 0.0);
        lay.crates.push(c);
    }

    fn necro_colonnade(&mut self, lay: &mut HordeLayout, side: f32) {
        let g = lay.ground;
        for x in [24.0, 30.0, 36.0, 42.0] {
            for z in [-14.5, -3.5] {
                self.pillar(Vec2::new(side * x, z), 4.4, if (x as i32 / 6) % 2 == 0 { Paint::Glyph } else { Paint::Sandstone });
            }
        }
        // Fallen drums from a broken column.
        self.solid(Aabb::span(Vec3::new(side * 27.0 - 0.6, g, -9.6), Vec3::new(side * 27.0 + 0.6, g + 0.7, -8.4)), Paint::Sandstone);
        self.decor(Aabb::span(Vec3::new(side * 28.6 - 0.45, g, -10.2), Vec3::new(side * 28.6 + 0.45, g + 0.55, -9.3)), Paint::Sandstone);
        // Lintels across the column tops.
        for z in [-14.5, -3.5] {
            let (x0, x1) = if side < 0.0 { (-42.6, -23.4) } else { (23.4, 42.6) };
            self.decor(Aabb::span(Vec3::new(x0, g + 4.0, z - 0.5), Vec3::new(x1, g + 4.4, z + 0.5)), Paint::Sandstone);
        }
        if side < 0.0 {
            // West: an arc grate between the columns.
            self.horde_trap(lay, (-38.0, -30.0, -11.0, -6.0), Vec2::new(-40.0, -0.2), Vec2::NEG_Y, 3);
            Self::wall_buy(lay, Vec2::new(-24.0, -0.2), Vec2::NEG_Y, gun::BATTLE_RIFLE, 1600, 3);
            self.brazier(Vec2::new(-20.0, -16.0), g);
        } else {
            // East.
            Self::wall_buy(lay, Vec2::new(24.0, -0.2), Vec2::NEG_Y, gun::CARBINE, 1400, 4);
            self.relay(lay, Vec2::new(45.8, -15.5), Vec2::NEG_X, 4, g);
            let c = self.machine(lay, Vec2::new(40.0, -0.2), Vec2::NEG_Y, 4, 0, 0.0);
            lay.crates.push(c);
            self.brazier(Vec2::new(20.0, -16.0), g);
        }
    }

    fn necro_well(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // The serpent well: a stone curb round a black shaft, a winch over it, snakes carved on the curb.
        let (c, r) = (Vec2::new(-38.0, 10.0), 1.9);
        for (x0, x1, z0, z1) in [(-r, r, -r, -r + 0.4), (-r, r, r - 0.4, r), (-r, -r + 0.4, -r, r), (r - 0.4, r, -r, r)] {
            self.solid(Aabb::span(Vec3::new(c.x + x0, g, c.y + z0), Vec3::new(c.x + x1, g + 0.9, c.y + z1)), Paint::Sandstone);
        }
        self.flat(c.x - r + 0.4, c.x + r - 0.4, c.y - r + 0.4, c.y + r - 0.4, g + 0.02, Paint::Dark);
        self.decor(Aabb::span(Vec3::new(c.x - r - 0.02, g + 0.4, c.y - r - 0.02), Vec3::new(c.x + r + 0.02, g + 0.6, c.y + r + 0.02)), Paint::Teal);
        for s in [-1.0, 1.0] {
            self.decor(Aabb::span(Vec3::new(c.x + s * (r - 0.2) - 0.08, g + 0.9, c.y - 0.08), Vec3::new(c.x + s * (r - 0.2) + 0.08, g + 2.6, c.y + 0.08)), Paint::Wood);
        }
        self.decor(Aabb::span(Vec3::new(c.x - r, g + 2.5, c.y - 0.1), Vec3::new(c.x + r, g + 2.7, c.y + 0.1)), Paint::Wood);
        self.decor(Aabb::span(Vec3::new(c.x - 0.02, g + 0.6, c.y - 0.02), Vec3::new(c.x + 0.02, g + 2.5, c.y + 0.02)), Paint::Cream);
        // Reed baskets and a water trough.
        self.solid(Aabb::span(Vec3::new(-44.0, g, 1.0), Vec3::new(-41.0, g + 0.7, 2.6)), Paint::Sandstone);
        self.flat(-43.8, -41.2, 1.2, 2.4, g + 0.66, Paint::Teal);
        self.brazier(Vec2::new(-22.0, 2.0), g);
        self.brazier(Vec2::new(-42.0, 16.0), g);
        Self::wall_buy(lay, Vec2::new(-18.2, 6.0), Vec2::NEG_X, gun::SHOTGUN, 1200, 5);
        let m = self.machine(lay, Vec2::new(-24.0, 17.8), Vec2::NEG_Y, 5, perk_id::FLEETFOOT, 2.2);
        lay.perks.push(m);
        let p = self.machine(lay, Vec2::new(-39.0, 17.8), Vec2::NEG_Y, 5, 0, 0.0);
        lay.power = Some(p);
    }

    fn necro_shrine(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // The sun altar: a stepped dais, a gilt disc on a frame, offering bowls.
        self.solid(Aabb::span(Vec3::new(36.0, g, 6.0), Vec3::new(42.0, g + 0.4, 12.0)), Paint::Sandstone);
        self.solid(Aabb::span(Vec3::new(37.0, g + 0.4, 7.0), Vec3::new(41.0, g + 0.8, 11.0)), Paint::Glyph);
        self.solid(Aabb::span(Vec3::new(38.4, g + 0.8, 8.4), Vec3::new(39.6, g + 1.8, 9.6)), Paint::Sandstone);
        self.decor(Aabb::new(Vec3::new(39.0, g + 3.2, 9.0), Vec3::new(0.08, 1.2, 1.2)), Paint::Gold);
        self.decor(Aabb::new(Vec3::new(39.0, g + 3.2, 9.0), Vec3::new(0.1, 0.5, 0.5)), Paint::Glow);
        self.lights.push(super::MapLight { at: Vec3::new(37.5, g + 3.0, 9.0), paint: Paint::Gold, intensity: 70_000.0, range: 12.0, ..Default::default() });
        for (x, z) in [(22.0, 2.0), (22.0, 16.0)] {
            self.pillar(Vec2::new(x, z), 4.4, Paint::Glyph);
        }
        self.brazier(Vec2::new(34.0, 5.0), g);
        self.brazier(Vec2::new(34.0, 13.0), g);
        Self::wall_buy(lay, Vec2::new(18.2, 3.5), Vec2::X, gun::LEVER, 1000, 6);
        Self::wall_buy(lay, Vec2::new(25.0, 17.8), Vec2::NEG_Y, gun::DRUM_SMG, 1300, 6);
        let m = self.machine(lay, Vec2::new(40.0, 17.8), Vec2::NEG_Y, 6, perk_id::IRON_HIDE, 2.2);
        lay.perks.push(m);
    }

    /// The tomb of kings: rows of coffins and a raised mastaba with a relay on top.
    fn necro_tomb(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        let top = g + 2.2;
        self.solid(Aabb::span(Vec3::new(-42.0, g, 26.0), Vec3::new(-33.0, top, 38.0)), Paint::Sandstone);
        self.decor(Aabb::span(Vec3::new(-42.05, top - 0.5, 25.95), Vec3::new(-32.95, top - 0.2, 38.05)), Paint::Glyph);
        self.steps_z(-38.5, -36.5, 26.0, -1.0, g, top, (Paint::Sandstone, Paint::Sandstone), Paint::Glyph);
        self.steps_z(-38.5, -36.5, 38.0, 1.0, g, top, (Paint::Sandstone, Paint::Sandstone), Paint::Glyph);
        self.sarcophagus(Vec2::new(-40.5, 32.0), false, top);
        self.sarcophagus(Vec2::new(-34.5, 32.0), false, top);
        self.relay(lay, Vec2::new(-37.5, 33.5), Vec2::NEG_Y, 7, top);
        for (x, z) in [(-42.5, 22.0), (-22.0, 22.0), (-22.0, 42.0)] {
            self.sarcophagus(Vec2::new(x, z), true, g);
        }
        for (x, z) in [(-30.0, 24.0), (-30.0, 40.0)] {
            self.hanging_light(Vec2::new(x, z), g + 4.5, Paint::Aether);
        }
        self.lights.push(super::MapLight { at: Vec3::new(-37.5, g + 4.0, 32.0), paint: Paint::Aether, intensity: 50_000.0, range: 12.0, ..Default::default() });
        Self::wall_buy(lay, Vec2::new(-18.2, 24.0), Vec2::NEG_X, gun::CQB, 1200, 7);
        let m = self.machine(lay, Vec2::new(-18.2, 41.0), Vec2::NEG_X, 7, perk_id::SCRAP_MAGNET, 2.2);
        lay.perks.push(m);
        let c = self.machine(lay, Vec2::new(-45.8, 33.0), Vec2::X, 7, 0, 0.0);
        lay.crates.push(c);
    }

    /// The obelisk garden: needles of stone among dry palms, and a scaffold deck along the
    /// south wall with a relay on it.
    fn necro_garden(&mut self, lay: &mut HordeLayout, rng: &mut Rng) {
        let g = lay.ground;
        let top = g + 3.4;
        self.deck(20.0, 44.0, 18.2, 23.0, g, top, 23.0, (22.2, 41.8), &[27.0, 37.0]);
        self.stairs_z(20.0, 22.0, 23.0, 1.0, g, top);
        self.stairs_z(42.0, 44.0, 23.0, 1.0, g, top);
        self.relay(lay, Vec2::new(32.0, 18.2), Vec2::Y, 8, top);
        self.obelisk(Vec2::new(38.5, 33.0), 9.0, g);
        self.obelisk(Vec2::new(27.0, 39.5), 7.0, g);
        for _ in 0..5 {
            let p = Vec2::new(rng.range(35.0, 44.0), rng.range(38.0, 44.0));
            self.props.push(Prop { kind: PropKind::Palm, pos: Vec3::new(p.x, g, p.y), yaw: rng.range(0.0, TAU), scale: rng.range(0.8, 1.1) });
        }
        self.flat(24.0, 34.0, 41.0, 44.5, g + 0.01, Paint::Teal);
        self.horde_trap(lay, (23.0, 33.0, 28.0, 32.0), Vec2::new(18.2, 29.0), Vec2::X, 8);
        self.brazier(Vec2::new(44.0, 26.0), g);
        Self::wall_buy(lay, Vec2::new(18.2, 40.0), Vec2::X, gun::MINIGUN, 2500, 8);
        let c = self.machine(lay, Vec2::new(32.0, 45.8), Vec2::NEG_Y, 8, 0, 0.0);
        lay.crates.push(c);
    }

    fn necro_processional(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // An avenue of guardians facing in, flagstones down the middle.
        self.flat(-3.0, 3.0, 18.0, 46.0, g + 0.006, Paint::Glyph);
        for z in [25.0, 32.0, 39.0] {
            self.guardian(Vec2::new(-8.0, z), -1.0);
            self.guardian(Vec2::new(8.0, z), -1.0);
        }
        self.brazier(Vec2::new(-4.5, 21.0), g);
        self.brazier(Vec2::new(4.5, 21.0), g);
        self.lamp(Vec2::new(-15.0, 44.0));
        self.lamp(Vec2::new(15.0, 44.0));
        Self::wall_buy(lay, Vec2::new(-17.8, 40.0), Vec2::X, gun::SNIPER, 1750, 9);
        Self::wall_buy(lay, Vec2::new(17.8, 24.0), Vec2::NEG_X, gun::BURST, 1200, 9);
        let c = self.machine(lay, Vec2::new(-9.0, 18.2), Vec2::Y, 9, 0, 0.0);
        lay.crates.push(c);
    }

    /// The great pyramid: three tiers with stairs up the north and south faces, a passage
    /// through its base past the burial chamber, and a shrine on the summit.
    fn necro_pyramid(&mut self, lay: &mut HordeLayout) {
        let g = lay.ground;
        // Tier heights in whole 0.32 m steps, so no stride up the stairs is too tall for a husk.
        let (a, b, c) = (g + 3.2, g + 5.12, g + 7.04);
        let s = Paint::Sandstone;
        // Tier one, hollow: the passage runs east-west (|z| < 1.6) and opens into the chamber
        // (|x|, |z| < 4) in the middle.
        self.solid(Aabb::span(Vec3::new(-12.0, g, -12.0), Vec3::new(12.0, a, -4.0)), s);
        self.solid(Aabb::span(Vec3::new(-12.0, g, 4.0), Vec3::new(12.0, a, 12.0)), s);
        for (x0, x1) in [(-12.0, -4.0), (4.0, 12.0)] {
            self.solid(Aabb::span(Vec3::new(x0, g, -4.0), Vec3::new(x1, a, -1.6)), s);
            self.solid(Aabb::span(Vec3::new(x0, g, 1.6), Vec3::new(x1, a, 4.0)), s);
        }
        self.solid(Aabb::span(Vec3::new(-12.0, g + 2.6, -4.0), Vec3::new(12.0, a, 4.0)), s);
        self.solid(Aabb::span(Vec3::new(-9.0, a, -9.0), Vec3::new(9.0, b, 9.0)), s);
        self.solid(Aabb::span(Vec3::new(-6.0, b, -6.0), Vec3::new(6.0, c, 6.0)), s);
        // Carved courses round each tier.
        for (h, y) in [(12.0, a), (9.0, b), (6.0, c)] {
            self.decor(Aabb::span(Vec3::new(-h - 0.03, y - 0.9, -h - 0.03), Vec3::new(h + 0.03, y - 0.3, h + 0.03)), Paint::Glyph);
        }
        // The passage mouths: gilt frames.
        for x in [-12.0, 12.0] {
            self.decor(Aabb::span(Vec3::new(x - 0.1, g + 2.6, -2.0), Vec3::new(x + 0.1, g + 2.9, 2.0)), Paint::Gold);
            for z in [-1.8, 1.8] {
                self.decor(Aabb::span(Vec3::new(x - 0.1, g, z - 0.2), Vec3::new(x + 0.1, g + 2.6, z + 0.2)), Paint::Gold);
            }
        }
        // Stairs up the south and north faces, one flight per tier.
        for (dir, edges) in [(-1.0, [-12.0, -9.0, -6.0]), (1.0, [12.0, 9.0, 6.0])] {
            let flights = [(edges[0], g, a), (edges[1], a, b), (edges[2], b, c)];
            for (edge, base, top) in flights {
                self.steps_z(-2.0, 2.0, edge, dir, base, top, (Paint::Sandstone, Paint::Glyph), Paint::Gold);
            }
        }
        // The summit shrine and its gilt cap.
        self.solid(Aabb::span(Vec3::new(-3.0, c, -3.0), Vec3::new(3.0, c + 2.6, 3.0)), Paint::Glyph);
        self.decor(Aabb::span(Vec3::new(-2.2, c + 2.6, -2.2), Vec3::new(2.2, c + 3.4, 2.2)), Paint::Sandstone);
        self.decor(Aabb::span(Vec3::new(-1.3, c + 3.4, -1.3), Vec3::new(1.3, c + 4.1, 1.3)), Paint::Gold);
        self.decor(Aabb::span(Vec3::new(-0.5, c + 4.1, -0.5), Vec3::new(0.5, c + 4.6, 0.5)), Paint::Gold);
        self.decor(Aabb::new(Vec3::new(0.0, c + 1.6, -3.02), Vec3::new(0.5, 0.5, 0.02)), Paint::Aether);
        self.lights.push(super::MapLight { at: Vec3::new(0.0, c + 5.2, 0.0), paint: Paint::Aether, intensity: 120_000.0, range: 18.0, ..Default::default() });
        // The burial chamber: a coffin under a faint light, the perk and the crate spot.
        self.sarcophagus(Vec2::new(0.0, -2.9), true, g);
        self.lights.push(super::MapLight { at: Vec3::new(0.0, g + 2.2, 0.0), paint: Paint::Aether, intensity: 30_000.0, range: 8.0, ..Default::default() });
        for x in [-3.9, 3.9] {
            self.decor(Aabb::span(Vec3::new(x - 0.1, g + 1.6, -3.9), Vec3::new(x + 0.1, g + 1.9, -3.4)), Paint::Glow);
        }
        let m = self.machine(lay, Vec2::new(-2.5, 4.0), Vec2::NEG_Y, 10, perk_id::SPARE_SOCKET, 2.2);
        lay.perks.push(m);
        let crate_spot = self.machine(lay, Vec2::new(2.5, 4.0), Vec2::NEG_Y, 10, 0, 0.0);
        lay.crates.push(crate_spot);
        // An arc grate in the west passage, its switch at the chamber end.
        self.horde_trap(lay, (-11.0, -6.0, -1.4, 1.4), Vec2::new(-5.0, -1.6), Vec2::Y, 10);
        // The reforge on the summit, a relay on the middle tier.
        let f = self.machine_on(lay, Vec2::new(0.0, -3.0), Vec2::NEG_Y, 10, 0, 1.6, c);
        lay.forge = Some(f);
        self.relay(lay, Vec2::new(6.0, 3.0), Vec2::X, 10, b);
        // Braziers at the court corners, a wall gun on the west wall.
        for (x, z) in [(-15.5, -15.5), (15.5, -15.5), (-15.5, 15.5), (15.5, 15.5)] {
            self.brazier(Vec2::new(x, z), g);
        }
        Self::wall_buy(lay, Vec2::new(-17.8, 12.0), Vec2::X, gun::HAND_CANNON, 1500, 10);
    }

    /// The desert round the valley: distant pyramids, a broken colossus up on the rim.
    fn necro_outside(&mut self) {
        // Two lesser pyramids on the skyline.
        for (c, half, tiers) in [(Vec2::new(-104.0, 92.0), 16.0, 6), (Vec2::new(104.0, 88.0), 12.0, 5)] {
            let base = self.height(c.x, c.y) - 1.0;
            for k in 0..tiers {
                let h = half * (1.0 - k as f32 / tiers as f32);
                let y = base + k as f32 * 2.2;
                self.decor(Aabb::span(Vec3::new(c.x - h, y, c.y - h), Vec3::new(c.x + h, y + 2.2, c.y + h)), Paint::Sandstone);
            }
        }
        // A toppled colossus: legs on a plinth, the head in the sand.
        let c = Vec2::new(-98.0, -66.0);
        let base = self.height(c.x, c.y);
        self.solid(Aabb::span(Vec3::new(c.x - 4.0, base - 0.5, c.y - 3.0), Vec3::new(c.x + 4.0, base + 1.5, c.y + 3.0)), Paint::Sandstone);
        for s in [-1.5, 1.5] {
            self.solid(Aabb::span(Vec3::new(c.x + s - 1.0, base + 1.5, c.y - 1.0), Vec3::new(c.x + s + 1.0, base + 7.0, c.y + 1.0)), Paint::Glyph);
        }
        let head = Vec2::new(-90.0, -78.0);
        let hb = self.height(head.x, head.y);
        self.solid(Aabb::span(Vec3::new(head.x - 2.5, hb - 0.8, head.y - 2.0), Vec3::new(head.x + 2.5, hb + 3.2, head.y + 2.0)), Paint::Sandstone);
        self.decor(Aabb::span(Vec3::new(head.x - 1.6, hb + 1.8, head.y + 2.0), Vec3::new(head.x - 0.6, hb + 2.2, head.y + 2.05)), Paint::Aether);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Biome, Weather, WorldRecipe};
    use super::*;
    use crate::collide::StaticWorld;

    fn statics(w: &World) -> StaticWorld {
        let mut s = StaticWorld::new(w.recipe.half_extent);
        for b in w.solids() {
            s.add(b);
        }
        s
    }

    #[test]
    fn horde_maps_are_complete_and_clear() {
        for layout in Layout::horde_maps() {
            let w = World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear));
            let what = format!("{layout:?}");
            let lay = w.horde.as_ref().expect("a horde map has a layout");
            let half = w.recipe.half_extent as i32;
            let area = (-half..half).flat_map(|x| (-half..half).map(move |z| Vec2::new(x as f32, z as f32))).map(|p| lay.zones.iter().filter(|z| z.contains(p)).count()).sum::<usize>() as f32;
            println!("{what}: {} blocks ({} solid), {} zones, {area:.0} m2, {} windows, {} doors, {} buys", w.blocks.len(), w.blocks.iter().filter(|b| b.solid).count(), lay.zones.len(), lay.windows.len(), lay.doors.len(), lay.buys.len());
            // Three curios, each in its own room, none in the starting room.
            assert_eq!(lay.curios.len(), 3, "{what}: curios");
            let rooms: Vec<_> = lay.curios.iter().map(|c| lay.zone_of(*c + Vec3::Y * 0.1)).collect();
            println!("{what}: curios {:?} in {:?}", lay.curios, rooms.iter().map(|z| z.map(|z| lay.zones[z as usize].name)).collect::<Vec<_>>());
            assert!(rooms.iter().all(|z| z.is_some_and(|z| z != 0)), "{what}: a curio outside the rooms or in the first");
            assert!(rooms[0] != rooms[1] && rooms[1] != rooms[2] && rooms[0] != rooms[2], "{what}: curios share a room");
            // Budgets: a few thousand blocks at most.
            // The island is the squad-sized one: about twice the others.
            let squad = layout == Layout::Isle;
            let blocks = if squad { 7000 } else { 4000 };
            assert!(w.blocks.len() > 300 && w.blocks.len() < blocks, "{what}: {} blocks", w.blocks.len());
            // Big: two to three times the floor the first versions had (about 3000 m2).
            let (lo, hi) = if squad { (14_000.0, 28_000.0) } else { (6500.0, 20_000.0) };
            assert!(area > lo && area < hi, "{what}: {area:.0} m2 of zones");
            assert!(lay.zones.len() >= 10 && lay.doors.len() >= 15, "{what}");
            assert!(lay.windows.len() >= 30, "{what}: {} windows", lay.windows.len());
            assert!(lay.buys.len() >= 15 && lay.perks.len() == 7 && lay.crates.len() >= 6, "{what}");
            assert!(lay.forge.is_some() && lay.power.is_some(), "{what}");
            assert!(lay.buys.iter().any(|b| b.zone == 0 && b.weapon as usize == gun::PISTOL && b.price == 0), "{what}: no free pistol in the starting room");
            assert!(lay.traps.len() >= 2 && lay.relays.len() >= 4 && lay.relays.len() <= 8, "{what}");
            // The wonder weapon: three parts in three different rooms, and an altar.
            assert!(lay.parts.len() == 3 && lay.altar.is_some(), "{what}");
            assert_eq!(lay.parts.iter().map(|p| p.zone).collect::<std::collections::HashSet<_>>().len(), 3, "{what}: parts share a room");
            // Each zone has a door or two (so there is always a way round), and no two rooms on
            // the same storey stand in one another.
            for (i, a) in lay.zones.iter().enumerate() {
                for b in &lay.zones[i + 1..] {
                    for x in 0..=10 {
                        for z in 0..=10 {
                            let p = a.point(x as f32 / 10.0, z as f32 / 10.0);
                            let stacked = matches!((a.levels, b.levels), (Some(a), Some(b)) if a.1 <= b.0 || b.1 <= a.0);
                            assert!(stacked || !(a.roofed(p) && b.roofed(p) && b.distance(p) < -0.1), "{what}: {} and {} overlap", a.name, b.name);
                        }
                    }
                }
                let doors = lay.doors.iter().filter(|d| d.zones.0 as usize == i || d.zones.1 as usize == i).count();
                assert!(doors >= 2, "{what}: {} is a dead end ({doors} door)", a.name);
            }
            // The perks are spread out: no zone has more than one machine.
            for z in 0..lay.zones.len() {
                assert!(lay.perks.iter().filter(|m| m.zone as usize == z).count() <= 1, "{what}: perks crowd {}", lay.zones[z].name);
            }
            assert!(lay.crates.iter().map(|c| c.zone).collect::<std::collections::HashSet<_>>().len() >= 6, "{what}: the crate moves between zones");
            assert!(w.doors.is_empty() && w.windows.is_empty(), "{what}: no swinging doors or glass");
            let s = statics(&w);
            let clear = |p: Vec3, why: &str| {
                assert!(w.in_bounds(p.x, p.z), "{what}: {why} {p:?} out of bounds");
                assert!(!s.blocked(p.x, p.z, p.y, 1.7, 0.3), "{what}: {why} {p:?} is inside a wall");
            };
            clear(Vec3::new(w.spawn.x, lay.ground, w.spawn.y), "spawn");
            for (i, win) in lay.windows.iter().enumerate() {
                clear(win.inside, &format!("window {i} inside"));
                clear(win.outside, &format!("window {i} outside"));
                let out = Vec3::new(win.out.x, 0.0, win.out.y);
                clear(win.outside + out * 4.0, &format!("window {i} approach"));
                // Outside really is outside: no zone holds it.
                assert!(lay.zone_at(win.outside.xz() + win.out * 2.0).is_none(), "{what}: window {i} opens into a zone");
                assert_eq!(lay.zone_at(win.inside.xz()), Some(win.zone), "{what}: window {i} at {} is in the wrong zone", win.inside);
                // Husks turn up well out in the open and walk straight in.
                let reach = win.spawn.xz().distance(win.outside.xz());
                assert!(reach >= 3.0, "{what}: window {i} has only {reach:.1} m of open ground outside");
                for k in 0..=20 {
                    let p = win.outside.lerp(win.spawn, k as f32 / 20.0);
                    clear(Vec3::new(p.x, w.height(p.x, p.z).max(lay.ground), p.z), &format!("window {i} lane"));
                    if k > 2 {
                        assert!(lay.zone_at(p.xz()).is_none(), "{what}: window {i}'s lane runs through a zone at {p:?}");
                    }
                }
            }
            for (i, m) in lay.machines().enumerate() {
                clear(m.pos, &format!("machine {i}"));
                assert_eq!(lay.zone_of(m.pos + Vec3::Y * 0.5), Some(m.zone), "{what}: machine {i} at {:?}", m.pos);
                // Standing on something: the ground, or a deck.
                let floor = s.tops_at(m.pos.x, m.pos.z).into_iter().any(|t| (t - m.pos.y).abs() < 0.05) || (m.pos.y - lay.ground).abs() < 0.05;
                assert!(floor, "{what}: machine {i} floats at {:?}", m.pos);
            }
            // The reforge is up on a deck.
            let forge = lay.forge.unwrap();
            assert!(forge.pos.y > lay.ground + 2.5, "{what}: the reforge should be up on the deck");
            for (i, trap) in lay.traps.iter().enumerate() {
                let (x0, x1, z0, z1) = trap.floor;
                for p in [Vec2::new(x0 + 0.3, z0 + 0.3), Vec2::new(x1 - 0.3, z1 - 0.3), Vec2::new((x0 + x1) * 0.5, (z0 + z1) * 0.5)] {
                    let c = Vec2::new(x0 + x1, z0 + z1) * 0.5;
                    let p = c + crate::collide::turned(p - c, trap.yaw);
                    assert_eq!(lay.zone_at(p), Some(trap.zone), "{what}: trap {i}'s floor leaves its zone");
                    clear(Vec3::new(p.x, lay.ground, p.y), &format!("trap {i} floor"));
                }
                assert!(trap.panel.pos.xz().distance(Vec2::new((x0 + x1) * 0.5, (z0 + z1) * 0.5)) < 10.0, "{what}: trap {i}'s panel is far from it");
            }
            for (i, buy) in lay.buys.iter().enumerate() {
                let stand = buy.pos + Vec3::new(buy.normal.x, 0.0, buy.normal.y) * 0.9;
                // Which storey: the highest floor under the outline.
                let floor = s.tops_at(stand.x, stand.z).into_iter().filter(|t| *t <= buy.pos.y - 0.3).fold(lay.ground, f32::max);
                clear(Vec3::new(stand.x, floor, stand.z), &format!("wall buy {i}"));
                // The outline sits on a wall face.
                let behind = buy.pos - Vec3::new(buy.normal.x, 0.0, buy.normal.y) * 0.3;
                assert!(s.blocked(behind.x, behind.z, floor, 1.7, 0.05), "{what}: wall buy {i} is not on a wall");
                assert_eq!(lay.zone_of(Vec3::new(stand.x, floor + 0.5, stand.z)), Some(buy.zone), "{what}: wall buy {i}");
                // The whole chalk frame is on solid wall (no window, door or corner under it).
                let along = Vec3::new(-buy.normal.y, 0.0, buy.normal.x);
                for (a, b) in [(-0.5, -0.5), (-0.5, 0.5), (0.5, -0.5), (0.5, 0.5), (0.0, 0.0)] {
                    let p = buy.pos + along * (a * CHALK_FRAME.x) + Vec3::Y * (b * CHALK_FRAME.y) - Vec3::new(buy.normal.x, 0.0, buy.normal.y) * 0.2;
                    assert!(s.blocked(p.x, p.z, p.y - 0.05, 0.1, 0.02), "{what}: wall buy {i}'s frame hangs off the wall at {p:?}");
                }
            }
            for (i, door) in lay.doors.iter().enumerate() {
                let c = door.aabb.center;
                // A doorway: nothing solid in it.
                let floor = (door.aabb.center.y - door.aabb.half.y).max(lay.ground);
                assert!(!s.blocked(c.x, c.z, floor, 1.7, 0.3), "{what}: door {i} is walled up");
                assert!(door.price >= 500);
            }
        }
    }

    /// Draws each horde map's plan from above (zones in colours, walls dark, windows red, doors
    /// green, machines white), to look at:
    /// `OPNIX_HORDE_DUMP=dir [OZ_MAP=HollowFair] cargo test -p oz_core draw_horde_plans -- --ignored`.
    #[test]
    #[ignore]
    fn draw_horde_plans() {
        const DOTS: i32 = 1000;
        let Ok(dir) = std::env::var("OPNIX_HORDE_DUMP") else { return };
        for layout in Layout::horde_maps() {
            let w = World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear));
            let (lay, s) = (w.horde.as_ref().unwrap(), statics(&w));
            let half = 118.0;
            let mut out = format!("P6 {DOTS} {DOTS} 255\n").into_bytes();
            for i in 0..DOTS * DOTS {
                let p = (Vec2::new((i % DOTS) as f32, (i / DOTS) as f32) / DOTS as f32 * 2.0 - 1.0) * half;
                let near = |q: Vec2, r: f32| q.distance(p) < r;
                let dot = if lay.windows.iter().any(|x| near(x.center.xz(), 0.9)) {
                    [230, 40, 40]
                } else if lay.windows.iter().any(|x| near(x.spawn.xz(), 0.7)) {
                    [255, 150, 150]
                } else if lay.doors.iter().any(|d| near(d.aabb.center.xz(), 1.1)) {
                    [30, 230, 60]
                } else if lay.machines().any(|m| near(m.pos.xz(), 0.6)) {
                    [255; 3]
                } else if s.blocked(p.x, p.y, lay.ground + 0.4, 1.4, 0.05) {
                    [20; 3]
                } else if let Some(z) = lay.zone_at(p) {
                    [(90 + z as u32 * 67 % 130) as u8, (90 + z as u32 * 41 % 130) as u8, (110 + z as u32 * 97 % 130) as u8]
                } else {
                    [(70.0 - w.rock(p).clamp(0.0, 12.0) * 3.0) as u8; 3]
                };
                out.extend(dot);
            }
            std::fs::write(format!("{dir}/{layout:?}.ppm"), out).unwrap();
        }
    }

    /// Writes each horde map's blocks and layout as plain text (for drawing overviews):
    /// `OPNIX_HORDE_DUMP=dir cargo test -p oz_core dump_horde_maps -- --ignored`.
    #[test]
    #[ignore]
    fn dump_horde_maps() {
        let Ok(dir) = std::env::var("OPNIX_HORDE_DUMP") else { return };
        for layout in Layout::horde_maps() {
            let w = World::generate(WorldRecipe::preset(layout, Biome::IronShoals, Weather::Clear));
            let lay = w.horde.as_ref().unwrap();
            let mut out = String::new();
            let m = |kind: &str, m: &HordeMachine, out: &mut String| out.push_str(&format!("machine {kind} {} {} {} {} {}\n", m.pos.x, m.pos.y, m.pos.z, m.zone, m.kind));
            for b in &w.blocks {
                let (lo, hi) = (b.aabb.center - b.aabb.half, b.aabb.center + b.aabb.half);
                out.push_str(&format!("block {} {} {} {} {} {} {} {:?}\n", b.solid as u8, lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, b.paint));
            }
            for z in &lay.zones {
                out.push_str(&format!("zone {} {} {}\n", z.point(0.5, 0.5).x, z.point(0.5, 0.5).y, z.name.replace(' ', "_")));
            }
            for d in &lay.doors {
                out.push_str(&format!("door {} {} {} {} {} {}\n", d.aabb.center.x, d.aabb.center.z, d.price, d.debris as u8, d.zones.0, d.zones.1));
            }
            for win in &lay.windows {
                out.push_str(&format!("window {} {} {} {} {}\n", win.center.x, win.center.z, win.spawn.x, win.spawn.z, win.zone));
            }
            for b in &lay.buys {
                out.push_str(&format!("buy {} {} {} {}\n", b.pos.x, b.pos.z, b.weapon, b.price));
            }
            for p in &lay.perks {
                m("perk", p, &mut out);
            }
            for c in &lay.crates {
                m("crate", c, &mut out);
            }
            for r in &lay.relays {
                m("relay", r, &mut out);
            }
            m("forge", lay.forge.as_ref().unwrap(), &mut out);
            m("power", lay.power.as_ref().unwrap(), &mut out);
            for t in &lay.traps {
                out.push_str(&format!("trap {} {} {} {}\n", t.floor.0, t.floor.1, t.floor.2, t.floor.3));
                m("panel", &t.panel, &mut out);
            }
            out.push_str(&format!("spawn {} {}\nhalf {}\n", w.spawn.x, w.spawn.y, w.recipe.half_extent));
            std::fs::write(format!("{dir}/{layout:?}.txt"), out).unwrap();
        }
    }
}
