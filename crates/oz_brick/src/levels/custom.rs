//! Levels players make: a short list of pieces that compiles to a `Level`, and a check that
//! drives reference machines over it to see whether it can be won.

use super::*;
use crate::{designs::{Design, LAPSES, Style}, level::Wind, sim::{RATE, Sim}};
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, atomic::{AtomicBool, AtomicUsize, Ordering}};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Table,
    Cabinet,
    Board,
    Ramp,
    Log,
    Rock,
    Bridge,
    Pool,
    Belt,
    Roller,
    Turntable,
    Lift,
    Press,
    Gate,
    Fan,
    Crate,
    Ball,
    Skittle,
    Cargo,
    /// Where the flag stands. Every plan has exactly one.
    Finish,
    /// Falling off after it brings a machine back here.
    Check,
    Coin,
    Steps,
    Bumps,
    Rubble,
    Seesaw,
    Sweeper,
    Hammer,
    Tunnel,
    /// From here on it is another room.
    Door,
}

/// A number the player can change besides place and size.
#[derive(Clone, Copy, Debug)]
pub struct Dial {
    pub name: &'static str,
    pub lo: f32,
    pub hi: f32,
    pub step: f32,
}

pub struct Spec {
    pub name: &'static str,
    pub blurb: &'static str,
    /// Length along the course, height (or thickness, or travel), width.
    pub size: [f32; 3],
    pub least: [f32; 3],
    pub most: [f32; 3],
    /// What the three sizes are called; empty = cannot be changed.
    pub sizes: [&'static str; 3],
    pub dial: Option<(Dial, f32)>,
    pub turns: bool,
    /// `at` is on the surface things drive on, rather than under the piece.
    pub top: bool,
    pub ground: Ground,
    pub colour: u32,
}

const FULL: f32 = WIDE * 2.0;

impl Kind {
    pub const ALL: [Kind; 30] = [Kind::Table, Kind::Cabinet, Kind::Board, Kind::Ramp, Kind::Bridge, Kind::Log, Kind::Rock, Kind::Pool, Kind::Belt, Kind::Roller, Kind::Turntable, Kind::Lift, Kind::Press, Kind::Gate, Kind::Fan, Kind::Crate, Kind::Ball, Kind::Skittle, Kind::Cargo, Kind::Check, Kind::Coin, Kind::Steps, Kind::Bumps, Kind::Rubble, Kind::Tunnel, Kind::Seesaw, Kind::Sweeper, Kind::Hammer, Kind::Door, Kind::Finish];

    pub fn spec(self) -> Spec {
        use Ground as G;
        let base = Spec { name: "", blurb: "", size: [24.0, 1.6, FULL], least: [2.0, 0.4, 2.0], most: [160.0, 30.0, 80.0], sizes: ["Length", "Height", "Width"], dial: None, turns: false, top: false, ground: G::Wood, colour: OAK };
        let dial = |name, lo, hi, step, at| Some((Dial { name, lo, hi, step }, at));
        match self {
            Kind::Table => Spec { name: "Table", blurb: "A top on four legs.", least: [8.0, 1.6, 8.0], sizes: ["Length", "", "Width"], top: true, ..base },
            Kind::Cabinet => Spec { name: "Block", blurb: "Solid all the way to the floor.", sizes: ["Length", "", "Width"], top: true, colour: PINE, ..base },
            Kind::Board => Spec { name: "Board", blurb: "Hangs where you put it. Make it tall for a wall, thin for a step.", sizes: ["Length", "Thickness", "Width"], most: [160.0, 20.0, 80.0], top: true, turns: true, colour: PINE, ..base },
            Kind::Ramp => Spec { name: "Ramp", blurb: "Something to drive up. Turn it round to drive down.", size: [16.0, 5.0, FULL], turns: true, colour: YELLOW, ..base },
            Kind::Log => Spec { name: "Log", blurb: "A round bump across the way.", size: [4.0, 1.2, FULL], least: [1.0, 0.2, 4.0], most: [40.0, 12.0, 40.0], sizes: ["Across", "Sticks out", "Width"], colour: WALNUT, ..base },
            Kind::Rock => Spec { name: "Rock", blurb: "Half buried. Does not move.", size: [7.0, 2.0, 7.0], least: [2.0, 0.4, 2.0], most: [24.0, 12.0, 24.0], sizes: ["Across", "Sticks out", ""], ground: G::Stone, colour: STONE, ..base },
            Kind::Bridge => Spec { name: "Plank bridge", blurb: "Loose planks, pinned end to end. It sags.", size: [22.4, 0.6, 18.0], least: [6.4, 0.6, 6.0], most: [64.0, 0.6, 26.0], sizes: ["Length", "", "Width"], top: true, colour: PINE, ..base },
            Kind::Pool => Spec { name: "Pool", blurb: "Deep water with a bank at each end.", size: [36.0, 12.0, FULL], least: [20.0, 12.0, FULL], most: [90.0, 12.0, FULL], sizes: ["Length", "", ""], top: true, ground: G::Tile, colour: 0x5aa7b5, ..base },
            Kind::Belt => Spec { name: "Conveyor", blurb: "Carries what stands on it. Below zero it runs towards you.", dial: dial("Speed", -20.0, 20.0, 1.0, -6.0), sizes: ["Length", "", "Width"], top: true, ground: G::Rubber, colour: DARK, ..base },
            Kind::Roller => Spec { name: "Roller", blurb: "Turns for ever, one way or the other.", size: [7.0, 7.0, 24.0], least: [2.0, 2.0, 6.0], most: [24.0, 24.0, 40.0], sizes: ["Across", "", "Width"], dial: dial("Turns", -6.0, 6.0, 0.5, 2.0), top: true, ground: G::Metal, colour: CHROME, ..base },
            Kind::Turntable => Spec { name: "Turntable", blurb: "A big flat wheel lying down.", size: [24.0, 1.2, 24.0], least: [8.0, 1.2, 8.0], most: [40.0, 1.2, 40.0], sizes: ["Across", "", ""], dial: dial("Turns", -3.0, 3.0, 0.1, 0.5), top: true, ground: G::Glass, colour: 0xbfe3ea, ..base },
            Kind::Lift => Spec { name: "Lift", blurb: "Goes up and comes down again, for ever.", size: [32.0, 10.0, FULL], least: [8.0, 1.0, 8.0], sizes: ["Length", "Rises", "Width"], dial: dial("Seconds", 1.0, 12.0, 0.5, 5.0), top: true, ground: G::Metal, colour: YELLOW, ..base },
            Kind::Press => Spec { name: "Press", blurb: "Up and down. Go when it lifts.", size: [3.0, 6.0, 20.0], least: [1.0, 1.0, 4.0], most: [16.0, 16.0, 40.0], dial: dial("Seconds", 0.8, 8.0, 0.2, 2.2), ground: G::Metal, colour: RED, ..base },
            Kind::Gate => Spec { name: "Gate", blurb: "Shut until something drives over its plate.", size: [1.0, 11.0, FULL], least: [1.0, 4.0, 8.0], most: [4.0, 20.0, 40.0], sizes: ["", "Height", "Width"], dial: dial("Plate before it", 8.0, 60.0, 1.0, 14.0), ground: G::Metal, colour: BLUE, ..base },
            Kind::Fan => Spec { name: "Fan", blurb: "Blows across the way. Turn it to blow another way.", size: [30.0, 16.0, FULL], least: [6.0, 4.0, 8.0], sizes: ["Length", "Height", "Width"], dial: dial("Wind", 4.0, 60.0, 2.0, 16.0), turns: true, ground: G::Metal, colour: 0xdfe5ea, ..base },
            Kind::Crate => Spec { name: "Crate", blurb: "Loose. Can be pushed, climbed or knocked over.", size: [3.0, 3.0, 3.0], least: [0.6, 0.6, 0.6], most: [30.0, 16.0, 26.0], dial: dial("Weight", 0.05, 1.5, 0.05, 0.2), turns: true, colour: 0xb8874d, ..base },
            Kind::Ball => Spec { name: "Ball", blurb: "Loose, and it rolls.", size: [3.0, 3.0, 3.0], least: [0.8, 0.8, 0.8], most: [16.0, 16.0, 16.0], sizes: ["Across", "", ""], dial: dial("Weight", 0.05, 1.5, 0.05, 0.1), ground: G::Rubber, colour: RED, ..base },
            Kind::Skittle => Spec { name: "Skittle", blurb: "A loose round post, standing up.", size: [1.6, 6.0, 1.6], least: [0.6, 1.0, 0.6], most: [12.0, 20.0, 12.0], sizes: ["Across", "Height", ""], dial: dial("Weight", 0.05, 1.5, 0.05, 0.15), ground: G::Plastic, colour: WHITE, ..base },
            Kind::Cargo => Spec { name: "Cargo", blurb: "Has to reach the flag as well. Push it, carry it or tow it.", size: [3.0, 3.0, 3.0], least: [1.0, 1.0, 1.0], most: [8.0, 8.0, 12.0], dial: dial("Weight", 0.05, 1.5, 0.05, 0.1), ground: G::Paper, colour: 0xf0c040, ..base },
            Kind::Check => Spec { name: "Checkpoint", blurb: "Who falls off after it comes back here. Needs a level stretch of road, sixteen studs each way.", size: [2.0, 24.0, FULL], least: [2.0, 24.0, 10.0], most: [2.0, 24.0, 80.0], sizes: ["", "", "Width"], ground: G::Plastic, colour: GREEN, ..base },
            Kind::Coin => Spec { name: "Gold stud", blurb: "To pick up on the way. Nobody has to.", size: [2.6, 2.6, 2.6], least: [2.6; 3], most: [2.6; 3], sizes: [""; 3], ground: G::Metal, colour: 0xffc21e, ..base },
            Kind::Steps => Spec { name: "Stairs", blurb: "Up in steps. Turn it round to go down.", size: [24.0, 4.0, FULL], least: [4.0, 0.5, 4.0], dial: dial("Steps", 2.0, 12.0, 1.0, 4.0), turns: true, ground: G::Stone, colour: STONE, ..base },
            Kind::Bumps => Spec { name: "Bumps", blurb: "Round bars across the way, one after another.", size: [24.0, 0.8, FULL], least: [4.0, 0.2, 4.0], most: [120.0, 5.0, 80.0], sizes: ["Length", "Sticks out", "Width"], dial: dial("How many", 2.0, 20.0, 1.0, 5.0), colour: BLUE, ground: G::Plastic, ..base },
            Kind::Rubble => Spec { name: "Rubble", blurb: "Stones all over the place. None of them moves.", size: [28.0, 1.0, FULL], least: [6.0, 0.3, 6.0], most: [120.0, 5.0, 80.0], sizes: ["Length", "Sticks out", "Width"], dial: dial("How many", 3.0, 40.0, 1.0, 10.0), ground: G::Stone, colour: STONE, ..base },
            Kind::Seesaw => Spec { name: "Seesaw", blurb: "A board that tips over its middle when you drive across.", size: [36.0, 1.0, 20.0], least: [10.0, 0.6, 6.0], most: [70.0, 3.0, 40.0], sizes: ["Length", "Thickness", "Width"], dial: dial("Weight", 0.05, 1.5, 0.05, 0.4), top: true, colour: RED, ..base },
            Kind::Sweeper => Spec { name: "Sweeper", blurb: "A bar that goes round and round and pushes along what it meets.", size: [24.0, 2.0, 24.0], least: [6.0, 0.6, 6.0], most: [60.0, 6.0, 60.0], sizes: ["Across", "Height", ""], dial: dial("Turns", -4.0, 4.0, 0.2, 1.0), ground: G::Rubber, colour: RED, ..base },
            Kind::Hammer => Spec { name: "Hammer", blurb: "A ball on a pole, swinging across. Go when it is out of the way.", size: [6.0, 6.0, 6.0], least: [2.0; 3], most: [14.0; 3], sizes: ["Across", "", ""], dial: dial("Seconds", 1.6, 10.0, 0.2, 3.4), ground: G::Metal, colour: DARK, ..base },
            Kind::Tunnel => Spec { name: "Tunnel", blurb: "Two walls and a roof. Mind your head.", size: [30.0, 9.0, FULL], least: [4.0, 3.0, 8.0], most: [160.0, 24.0, 80.0], sizes: ["Length", "Room inside", "Width"], turns: true, ground: G::Brick, colour: 0xa8553f, ..base },
            Kind::Door => Spec { name: "Doorway", blurb: "From here on it is another room. Only from one indoor place to another, and rooms need two hundred studs.", size: [2.0, 40.0, FULL], least: [2.0, 40.0, FULL], most: [2.0, 40.0, FULL], sizes: [""; 3], dial: dial("Room", 0.0, (Place::ALL.len() - 1) as f32, 1.0, 1.0), colour: WHITE, ..base },
            Kind::Finish => Spec { name: "Finish", blurb: "Where the flag is. There is always one.", size: [40.0, 1.2, FULL], least: [16.0, 1.2, 12.0], most: [80.0, 1.2, 80.0], sizes: ["Length", "", "Width"], top: true, colour: OAK, ..base },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub kind: Kind,
    /// Middle of the piece; its top or its underside, see `Spec::top`.
    pub at: [f32; 3],
    pub size: [f32; 3],
    /// Degrees about the upright.
    #[serde(default)]
    pub turn: i16,
    pub ground: Ground,
    pub colour: u32,
    #[serde(default)]
    pub dial: f32,
}

fn within(v: f32, lo: f32, hi: f32, or: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { or }
}

impl Piece {
    pub fn new(kind: Kind, at: Vec3) -> Self {
        let s = kind.spec();
        Self { kind, at: at.to_array(), size: s.size, turn: 0, ground: s.ground, colour: s.colour, dial: s.dial.map_or(0.0, |d| d.1) }
    }

    /// Everything back inside what the piece allows.
    pub fn tidy(&mut self) {
        let s = self.kind.spec();
        for i in 0..3 {
            self.size[i] = within(self.size[i], s.least[i], s.most[i], s.size[i]);
        }
        // Round things have one measure.
        if matches!(self.kind, Kind::Rock | Kind::Turntable | Kind::Ball | Kind::Skittle | Kind::Sweeper | Kind::Hammer) { self.size[2] = self.size[0] }
        if matches!(self.kind, Kind::Ball | Kind::Roller | Kind::Hammer) { self.size[1] = self.size[0] }
        // More than half out of the ground and it would hang in the air.
        if matches!(self.kind, Kind::Log | Kind::Rock) { self.size[1] = self.size[1].min(self.size[0]) }
        if self.kind == Kind::Bridge { self.size[0] = (self.size[0] / 3.2).round() * 3.2 }
        self.at = [within(self.at[0], -40.0, FAR, 20.0), within(self.at[1], -12.0, 40.0, 0.0), within(self.at[2], -ASIDE, ASIDE, 0.0)];
        if self.kind == Kind::Finish { self.at[0] = self.at[0].max(self.size[0] * 0.5 + 4.0) }
        self.turn = if s.turns { self.turn.rem_euclid(360) } else { 0 };
        self.dial = s.dial.map_or(0.0, |(d, at)| within(self.dial, d.lo, d.hi, at));
        self.colour &= 0xff_ffff;
    }

    /// The box it takes up before turning: lowest and highest corner about its middle.
    pub fn reach(&self) -> (Vec3, Vec3) {
        let (h, y) = (Vec3::from_array(self.size) * 0.5, self.size[1]);
        let (lo, hi) = match self.kind {
            Kind::Lift => (-1.0, 0.0),
            Kind::Pool => (-3.0, 0.6),
            Kind::Table | Kind::Belt => (-1.6, 0.0),
            Kind::Coin => (0.8, 3.4),
            k if k.spec().top => (-y, 0.0),
            _ => (0.0, y),
        };
        (vec3(-h.x, lo, -h.z), vec3(h.x, hi, h.z))
    }

    /// Mostly air: what is in it is meant before it is.
    pub fn airy(&self) -> bool {
        matches!(self.kind, Kind::Fan | Kind::Check | Kind::Door | Kind::Tunnel | Kind::Hammer)
    }

    pub fn middle(&self) -> Vec3 {
        Vec3::from_array(self.at)
    }

    pub fn rot(&self) -> Quat {
        Quat::from_rotation_y((self.turn as f32).to_radians())
    }

    /// Nothing but this piece.
    pub fn alone(&self) -> Level {
        let mut l = Level::new("", Place::Bedroom, "", "");
        self.make(&mut l);
        l
    }

    fn make(&self, l: &mut Level) {
        let (at, [sx, sy, sz], rot) = (self.middle(), self.size, self.rot());
        let (lo, hi) = self.reach();
        let solid = Block::span(at + lo, at + hi, self.ground, self.colour);
        let round = |mid: Vec3, across: f32, long: f32, form: Form, rot: Quat| Block { at: mid, size: vec3(across, long, across), rot, form, ..solid };
        let side = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let mut turning = |block: Block, by: Vec3, time: f32, button: Option<usize>, spin: Vec3| l.movers.push(Mover { block, by, time, button, spin, swing: Vec3::ZERO });
        match self.kind {
            Kind::Table | Kind::Cabinet | Kind::Finish => {
                l.blocks.push(solid);
                let under = at.y + lo.y;
                if self.kind == Kind::Table {
                    for x in [-sx * 0.5 + 2.0, sx * 0.5 - 2.0] { for z in [-sz * 0.5 + 2.0, sz * 0.5 - 2.0] {
                        l.blocks.push(Block::span(vec3(at.x + x - 1.0, BELOW, at.z + z - 1.0), vec3(at.x + x + 1.0, under, at.z + z + 1.0), self.ground, self.colour));
                    } }
                } else {
                    let inset = 0.3_f32.min(sx * 0.1);
                    l.blocks.push(Block::span(vec3(at.x + lo.x + inset, BELOW, at.z + lo.z + inset), vec3(at.x + hi.x - inset, under, at.z + hi.z - inset), self.ground, darker(self.colour)));
                }
                if self.kind == Kind::Finish {
                    l.goal = Zone::new([at.x - sx * 0.5 + (sx * 0.25).min(10.0), at.y - 0.5, at.z - sz * 0.5], [at.x + sx * 0.5 - 2.0, at.y + 24.0, at.z + sz * 0.5]);
                }
            }
            Kind::Check => l.checks.push(crate::level::Check { at, wide: sz }),
            Kind::Coin => l.coins.push(at + Vec3::Y * 2.1),
            Kind::Door => l.rooms.push((at.x, Place::ALL[(self.dial.max(0.0) as usize).min(Place::ALL.len() - 1)])),
            Kind::Steps => {
                let n = self.dial.max(1.0) as usize;
                let (deep, high) = (sx / n as f32, sy / n as f32);
                for i in 0..n {
                    // Each reaches to the far end, so that nothing shows through.
                    let (x, h) = (i as f32 * deep - sx * 0.5, (i + 1) as f32 * high);
                    l.blocks.push(Block { at: at + rot * vec3((x + sx * 0.5) * 0.5, h - high * 0.5, 0.0), size: vec3(sx * 0.5 - x, high, sz), rot, ..solid });
                }
            }
            Kind::Bumps => {
                let n = self.dial.max(1.0) as usize;
                let across = (sy * 2.6).clamp(1.0, (sx / n as f32).max(sy * 2.0).max(1.0));
                for i in 0..n { l.blocks.push(round(at + vec3((i as f32 + 0.5) / n as f32 * sx - sx * 0.5, sy - across * 0.5, 0.0), across, sz, Form::Drum, side)) }
            }
            Kind::Rubble => for i in 0..self.dial.max(1.0) as usize {
                // Spread evenly without a pattern showing.
                let (p, q, h) = ((i as f32 * 0.618 + 0.3).fract(), (i as f32 * 0.755 + 0.5).fract(), 0.6 + 0.4 * ((i * 7) % 5) as f32 / 4.0);
                let across = sy * (3.4 + (i % 3) as f32 * 0.9);
                l.blocks.push(round(at + vec3((p - 0.5) * (sx - 3.0), sy * h - across * 0.5, (q - 0.5) * (sz - 3.0)), across, across, Form::Ball, Quat::IDENTITY));
            },
            Kind::Seesaw => {
                l.pins.push(Pin { a: None, b: l.props.len(), at: at - Vec3::Y * sy * 0.5, axis: Vec3::Z });
                l.props.push(Prop { block: solid, density: self.dial, cargo: false });
                l.blocks.push(round(at - Vec3::Y * (sy + 1.3), 2.4, sz, Form::Drum, side));
                l.blocks.push(Block::span(vec3(at.x - 1.0, BELOW, at.z - sz * 0.4), vec3(at.x + 1.0, at.y - sy - 1.3, at.z + sz * 0.4), self.ground, darker(self.colour)));
            }
            Kind::Sweeper => {
                turning(Block { at: at + Vec3::Y * (sy * 0.5 + 0.4), size: vec3(sx, sy, 1.6), ..solid }, Vec3::ZERO, 1.0, None, vec3(0.0, self.dial, 0.0));
                l.blocks.push(round(at + Vec3::Y * (sy * 0.5 + 0.4), 2.6, sy + 1.6, Form::Drum, Quat::IDENTITY));
            }
            Kind::Hammer => l.movers.push(Mover { block: Block { at: at + Vec3::Y * (sx * 0.5 + 0.8), ..round(at, sx, sx, Form::Ball, Quat::IDENTITY) }, by: Vec3::ZERO, time: self.dial, button: None, spin: Vec3::X * 0.8, swing: Vec3::Y * 24.0 }),
            Kind::Tunnel => {
                let bit = |mid: Vec3, size: Vec3| Block { at: at + rot * mid, size, rot, ..solid };
                l.blocks.push(bit(vec3(0.0, sy + 0.8, 0.0), vec3(sx, 1.6, sz)));
                for z in [-1.0, 1.0] { l.blocks.push(bit(vec3(0.0, sy * 0.5, z * (sz * 0.5 - 0.6)), vec3(sx, sy, 1.2))) }
            }
            Kind::Board => l.blocks.push(solid.turned(rot)),
            Kind::Ramp => l.blocks.push(solid.turned(rot).form(Form::Ramp)),
            Kind::Belt => l.blocks.push(solid.flowing(self.dial)),
            Kind::Log => l.blocks.push(round(at + Vec3::Y * (sy - sx * 0.5), sx, sz, Form::Drum, side)),
            Kind::Rock => l.blocks.push(round(at + Vec3::Y * (sy - sx * 0.5), sx, sx, Form::Ball, Quat::IDENTITY)),
            Kind::Bridge => {
                let (n, first, x0) = ((sx / 3.2).round() as usize, l.props.len(), at.x - sx * 0.5);
                for i in 0..n {
                    let x = x0 + 0.1 + i as f32 * 3.2;
                    let colour = if i % 2 == 0 { self.colour } else { darker(self.colour) };
                    l.props.push(Prop { block: Block::span(vec3(x, at.y - 0.7, at.z - sz * 0.5), vec3(x + 3.0, at.y - 0.1, at.z + sz * 0.5), self.ground, colour), density: 0.5, cargo: false });
                    l.pins.push(Pin { a: i.checked_sub(1).map(|k| first + k), b: first + i, at: vec3(x - 0.1, at.y - 0.4, at.z), axis: Vec3::Z });
                }
                l.pins.push(Pin { a: None, b: first + n - 1, at: vec3(x0 + n as f32 * 3.2, at.y - 0.4, at.z), axis: Vec3::Z });
            }
            Kind::Pool => {
                let (x0, x1, y) = (at.x - sx * 0.5, at.x + sx * 0.5, at.y);
                l.water.push(Zone::new([x0, y - 12.0, -WIDE], [x1, y - 1.4, WIDE]));
                l.blocks.push(Block::span(vec3(x0, y - 14.0, -WIDE), vec3(x1, y - 12.0, WIDE), Ground::Tile, self.colour));
                for (a, b, y0, y1) in [(x0 - 1.0, x0 + 8.0, 0.6, -4.4), (x1 - 8.0, x1 + 1.0, -4.4, 0.6)] {
                    l.blocks.push(slope(vec3(a, y + y0, at.z), vec3(b, y + y1, at.z), sz, self.ground, self.colour));
                }
            }
            Kind::Roller => turning(round(at - Vec3::Y * sx * 0.5, sx, sz, Form::Drum, side), Vec3::ZERO, 1.0, None, vec3(0.0, 0.0, -self.dial)),
            Kind::Turntable => turning(round(at - Vec3::Y * sy * 0.5, sx, sy, Form::Drum, Quat::IDENTITY), Vec3::ZERO, 1.0, None, vec3(0.0, self.dial, 0.0)),
            Kind::Lift => turning(solid, Vec3::Y * sy, self.dial, None, Vec3::ZERO),
            Kind::Press => turning(Block { at: solid.at + Vec3::Y * 1.2, ..solid }, Vec3::Y * 11.0, self.dial, None, Vec3::ZERO),
            Kind::Gate => {
                turning(Block { at: solid.at + Vec3::Y * 0.1, ..solid }, Vec3::Y * (sy + 1.0), 1.3, Some(l.buttons.len()), Vec3::ZERO);
                l.buttons.push(Button { at: at + vec3(-self.dial, 0.2, 0.0), size: 7.0, latch: true, ..Button::PLATE });
            }
            Kind::Fan => {
                // Turning it turns the wind; the stretch it blows over stays where it is.
                l.winds.push(Wind { zone: Zone { lo: at + lo, hi: at + hi }, blow: rot * Vec3::NEG_Z * self.dial });
            }
            Kind::Crate | Kind::Cargo => l.props.push(Prop { block: Block { at: solid.at + Vec3::Y * 0.03, ..solid.turned(rot) }, density: self.dial, cargo: self.kind == Kind::Cargo }),
            Kind::Ball => l.props.push(Prop { block: round(solid.at + Vec3::Y * 0.03, sx, sx, Form::Ball, Quat::IDENTITY), density: self.dial, cargo: false }),
            Kind::Skittle => l.props.push(Prop { block: round(solid.at + Vec3::Y * 0.03, sx, sy, Form::Drum, Quat::IDENTITY), density: self.dial, cargo: false }),
        }
    }
}

fn darker(c: u32) -> u32 {
    let k = |s: u32| ((c >> s & 0xff) * 7 / 10) << s;
    k(16) | k(8) | k(0)
}

/// A slab whose top runs from one point to another.
fn slope(a: Vec3, b: Vec3, wide: f32, ground: Ground, colour: u32) -> Block {
    let d = b - a;
    let rot = Quat::from_rotation_z(d.y.atan2(d.x));
    Block { at: (a + b) * 0.5 - rot * Vec3::Y * 0.6, size: vec3(d.length() + 0.1, 1.2, wide), rot, ..Block::span(Vec3::ZERO, Vec3::ONE, ground, colour) }
}

pub const MOST: usize = 400;
/// How far along and to either side pieces can be put.
pub const FAR: f32 = 1100.0;
pub const ASIDE: f32 = 40.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub name: String,
    #[serde(default)]
    pub by: String,
    pub place: Place,
    /// Percent of ordinary.
    pub gravity: u16,
    pub par_parts: usize,
    pub par_time: f32,
    pub pieces: Vec<Piece>,
    /// Somebody, or one of the reference machines, has reached the flag since the last change.
    #[serde(default)]
    pub won: bool,
    /// Which reference machine did (a place in `proven::all`).
    #[serde(default)]
    pub winner: Option<usize>,
}

impl Default for Plan {
    fn default() -> Self {
        Self { name: "My Level".into(), by: String::new(), place: Place::Bedroom, gravity: 100, par_parts: 20, par_time: 10.0, pieces: vec![Piece::new(Kind::Finish, vec3(25.0, 0.0, 0.0))], won: false, winner: None }
    }
}

fn plain(s: &str, most: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(most).collect::<String>().trim().to_string()
}

impl Plan {
    /// Makes anything that came from a file or a friend safe to use.
    pub fn tidy(&mut self) {
        self.name = plain(&self.name, 28);
        if self.name.is_empty() { self.name = "My Level".into() }
        self.by = plain(&self.by, 16);
        self.gravity = self.gravity.clamp(15, 200);
        self.par_parts = self.par_parts.clamp(1, 200);
        self.par_time = within(self.par_time, 1.0, 300.0, 10.0);
        let mut flags = 0;
        self.pieces.retain(|p| p.kind != Kind::Finish || { flags += 1; flags == 1 });
        if flags == 0 { self.pieces.insert(0, Piece::new(Kind::Finish, vec3(30.0, 0.0, 0.0))) }
        // The flag is never what gets left out.
        let flag = self.pieces.iter().position(|p| p.kind == Kind::Finish).unwrap_or(0);
        self.pieces.swap(0, flag);
        self.pieces.truncate(MOST);
        self.pieces.iter_mut().for_each(Piece::tidy);
    }

    pub fn level(&self) -> Level {
        let blurb = if self.by.is_empty() { "A level of your own.".to_string() } else { format!("Made by {}.", self.by) };
        let mut l = Make::new("", self.place, "", "").table(-37.0, 0.0, 0.0, Ground::Wood, OAK).0;
        l.name = self.name.clone().into();
        l.blurb = blurb.into();
        l.tip = "Whoever made this knows how.".into();
        l.start.x = -19.0;
        l.gravity = self.gravity as f32 / 100.0;
        (l.par_parts, l.par_time) = (self.par_parts, self.par_time);
        for p in &self.pieces { p.make(&mut l) }
        l.checks.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        l.rooms.sort_by(|a, b| a.0.total_cmp(&b.0));
        let deep = self.pieces.iter().filter(|p| p.kind != Kind::Pool).map(|p| p.at[1]).fold(0.0, f32::min);
        l.floor = deep - 14.0;
        l
    }

    /// Why this cannot be played as it is.
    pub fn problem(&self) -> Option<String> {
        // Put back in the air, a machine would only fall again.
        if let Some(c) = self.pieces.iter().filter(|p| p.kind == Kind::Check).find(|c| [-13.0, 0.0, 13.0].iter().any(|d| {
            let x = c.at[0] + d;
            !(c.at[1].abs() < 0.3 && x < 0.0) && !self.pieces.iter().any(|p| p.kind.spec().top && (p.at[1] - c.at[1]).abs() < 0.3 && (p.at[0] - x).abs() <= p.size[0] * 0.5 + 0.01)
        })) { return Some(format!("The checkpoint at {:.0} needs more level road under it", c.at[0])) }
        self.pieces.iter().filter(|p| !matches!(p.kind, Kind::Fan | Kind::Check | Kind::Coin | Kind::Door)).find(|p| {
            let (lo, hi) = p.reach();
            let half = glam::Mat3::from_quat(p.rot()).abs() * ((hi - lo) * 0.5);
            let mid = p.middle() + (lo + hi) * 0.5;
            mid.x - half.x < -1.0 && mid.x + half.x > -36.0 && mid.y + half.y > 0.15 && mid.y - half.y < 20.0 && (mid.z.abs() - half.z) < WIDE
        }).map(|p| format!("{} is on the starting mat", p.kind.spec().name))
    }
}

/// How long a course the generator makes, in stretches.
pub const SIZES: [(&str, usize); 4] = [("Small", 4), ("Medium", 9), ("Big", 18), ("Huge", 34)];

struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.roll() }
    fn of<T: Copy>(&mut self, all: &[T]) -> T { all[(self.roll() * all.len() as f32) as usize % all.len()] }
}

/// What a road is made of in a place, and what lies about there.
fn paving(place: Place) -> [(Ground, u32); 3] {
    use Ground as G;
    match place {
        Place::Kitchen | Place::Bathroom => [(G::Tile, WHITE), (G::Tile, 0xa9d8c8), (G::Wood, PINE)],
        Place::Garage | Place::Workshop | Place::Site => [(G::Concrete, STONE), (G::Metal, STEEL), (G::Wood, OAK)],
        Place::Backyard | Place::FrontYard | Place::Playground => [(G::Grass, GRASS), (G::Dirt, DIRT), (G::Stone, STONE)],
        Place::Beach => [(G::Sand, SAND), (G::Wood, PINE), (G::Stone, STONE)],
        Place::Winter => [(G::Fabric, 0xf2f6fa), (G::Wood, WALNUT), (G::Fabric, 0xdfe8f0)],
        Place::Moon => [(G::Dirt, 0xb4b4bc), (G::Metal, CHROME), (G::Stone, 0x8e8e96)],
        Place::Mall | Place::Museum => [(G::Tile, 0xd8d3c8), (G::Stone, 0xe4dfd6), (G::Rubber, DARK)],
        Place::LivingRoom | Place::Party | Place::Floor => [(G::Carpet, 0x8a5a66), (G::Wood, OAK), (G::Fabric, 0x5c7f9e)],
        _ => [(G::Wood, OAK), (G::Wood, PINE), (G::Paper, BLUE)],
    }
}

impl Plan {
    /// A course nobody has seen before. `hard` goes from 0 to 1.
    pub fn rolled(size: usize, hard: f32, place: Place, seed: u64) -> Self {
        let mut p = Plan { name: format!("Surprise {}", seed % 1000), place, ..Plan::default() };
        // Not every place has its own weight.
        if place == Place::Moon { p.gravity = 40 }
        p.pieces[0].at[0] = p.pieces[0].size[0] * 0.5;
        p.pieces.push(Piece { size: [16.0, 1.2, FULL], ground: paving(place)[0].0, colour: paving(place)[0].1, ..Piece::new(Kind::Cabinet, vec3(8.0, 0.0, 0.0)) });
        p.pieces[0].at[0] = 36.0;
        for i in 0..SIZES[size.min(3)].1 { if !p.extend(hard, seed.wrapping_add(i as u64 * 7919), i % 4 == 3) { break } }
        (p.par_parts, p.par_time) = (24, (p.pieces[0].at[0] / 14.0).ceil());
        p.tidy();
        p
    }

    /// Puts one more stretch in front of the flag, with a checkpoint after it if asked. False
    /// when there is no more room.
    pub fn extend(&mut self, hard: f32, seed: u64, check: bool) -> bool {
        let mut d = Dice(seed ^ 0x9e37_79b9_7f4a_7c15);
        for _ in 0..3 { d.roll(); }
        let flag = self.pieces[0];
        let (mut x, mut y) = (flag.at[0] - flag.size[0] * 0.5, flag.at[1]);
        if x > FAR - 180.0 || self.pieces.len() + 24 > MOST { return false }
        let pave = paving(self.place);
        let (ground, colour) = d.of(&pave);
        let mut new: Vec<Piece> = Vec::new();
        let hard = hard.clamp(0.0, 1.0);
        let road = |new: &mut Vec<Piece>, x: &mut f32, y: f32, len: f32| {
            new.push(Piece { size: [len, 1.2, FULL], ground, colour, ..Piece::new(Kind::Table, vec3(*x + len * 0.5, y, 0.0)) });
            *x += len;
        };
        let put = |k: Kind, x: f32, y: f32| Piece::new(k, vec3(x, y, 0.0));
        let begun = x;
        // The road never climbs out of reach, nor sinks to the floor.
        let low = matches!(self.place, Place::Lake | Place::FrontYard | Place::Floor);
        let (top, bottom) = (16.0, if low { -4.0 } else { -10.0 });
        match (d.roll() * 15.0) as usize {
            0 => { road(&mut new, &mut x, y, 40.0); new.push(Piece { size: [28.0, d.between(0.4, 0.7 + hard * 0.7), FULL], ..put(Kind::Rubble, x - 20.0, y) }) }
            1 => { road(&mut new, &mut x, y, 36.0); let n = d.between(3.0, 6.9).floor(); new.push(Piece { size: [24.0, d.between(0.3, 0.6 + hard * 0.7), FULL], dial: n, colour: d.of(&[RED, BLUE, YELLOW, GREEN]), ..put(Kind::Bumps, x - 18.0, y) }) }
            2 | 3 => { x += (d.between(3.0, 5.0 + hard * 5.0) * if self.gravity < 60 { 1.4 } else { 1.0 }).round(); y = (y - d.between(0.0, 3.0).round()).max(bottom); road(&mut new, &mut x, y, 34.0) }
            4 | 5 if y < top => {
                let (run, rise) = (24.0, d.between(3.0, 5.0 + hard * 5.0).round());
                new.push(Piece { size: [run, rise, FULL], ground, ..put(Kind::Ramp, x + run * 0.5, y) });
                x += run; y += rise;
                road(&mut new, &mut x, y, 24.0);
            }
            4..=6 => {
                let (run, drop) = (26.0, d.between(3.0, 7.0).round().min(y - bottom).max(1.0));
                y -= drop;
                new.push(Piece { size: [run, drop, FULL], ground, turn: 180, ..put(Kind::Ramp, x + run * 0.5, y) });
                x += run;
                road(&mut new, &mut x, y, 24.0);
            }
            7 if y < top => {
                let (n, high) = (d.between(3.0, 5.9).floor(), d.between(0.5, 0.8 + hard * 0.5));
                let run = n * 9.0;
                new.push(Piece { size: [run, n * high, FULL], dial: n, ..put(Kind::Steps, x + run * 0.5, y) });
                x += run; y += n * high;
                road(&mut new, &mut x, y, 26.0);
            }
            7 | 8 => { let n = d.between(5.0, 9.9).floor() * 3.2; new.push(Piece { size: [n, 0.6, 18.0], ..put(Kind::Bridge, x + n * 0.5, y) }); x += n; road(&mut new, &mut x, y, 24.0) }
            9 => { new.push(Piece { size: [28.0, 1.6, FULL], dial: d.of(&[-6.0, -4.0, 7.0, 10.0]), ..put(Kind::Belt, x + 14.0, y) }); x += 28.0; road(&mut new, &mut x, y, 20.0) }
            10 => { road(&mut new, &mut x, y, 44.0); new.push(put(Kind::Gate, x - 16.0, y)) }
            11 => { road(&mut new, &mut x, y, 34.0); new.push(if hard > 0.4 && d.roll() > 0.5 { put(Kind::Hammer, x - 17.0, y) } else { Piece { size: [3.0, 6.0, 20.0], ..put(Kind::Press, x - 17.0, y) } }) }
            12 => { road(&mut new, &mut x, y, 40.0); new.push(Piece { size: [28.0, 10.0, FULL], ..put(Kind::Tunnel, x - 20.0, y) }) }
            13 => { road(&mut new, &mut x, y, 40.0); let ice = new.len() - 1; (new[ice].ground, new[ice].colour) = (Ground::Slippery, 0xcfe8f4); if d.roll() < hard { new.push(Piece { dial: 14.0, turn: d.of(&[0, 180]), ..put(Kind::Fan, x - 20.0, y) }) } }
            _ => {
                road(&mut new, &mut x, y, 38.0);
                for i in 0..6 { let s = d.between(1.0, 1.6 + hard); let at = vec3(x - 30.0 + i as f32 * 4.4, y, d.between(-10.0, 10.0)); new.push(Piece { size: [s; 3], dial: 0.1, colour: d.of(&[RED, BLUE, YELLOW, GREEN]), ..Piece::new(Kind::Crate, at) }) }
            }
        }
        // Something to look out for, on the road or a little above it.
        if d.roll() < 0.7 { new.push(Piece::new(Kind::Coin, vec3(d.between(begun + 6.0, x - 6.0), y.max(flag.at[1]), d.of(&[-8.0, 0.0, 0.0, 8.0])))) }
        if check { road(&mut new, &mut x, y, 36.0); new.push(put(Kind::Check, x - 18.0, y)) }
        self.pieces.extend(new);
        let flag = &mut self.pieces[0];
        (flag.at[0], flag.at[1]) = (x + flag.size[0] * 0.5, y);
        self.pieces.iter_mut().for_each(Piece::tidy);
        true
    }
}

#[derive(Clone, Debug)]
pub struct Win {
    /// Place in `proven::all`.
    pub index: usize,
    pub name: String,
    pub time: f32,
    pub parts: usize,
}

/// How a check is going, readable while it runs.
#[derive(Default)]
pub struct Check {
    pub tried: AtomicUsize,
    pub of: AtomicUsize,
    pub stop: AtomicBool,
    pub wins: Mutex<Vec<Win>>,
    /// Furthest anybody came, 0 to 1.
    reach: Mutex<f32>,
}

impl Check {
    pub fn reach(&self) -> f32 {
        *self.reach.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn won(&self) -> Vec<Win> {
        self.wins.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Lets the reference machines try, on a few threads, until enough of them have won.
    /// `prepare` puts up whatever else is solid.
    pub fn run(&self, level: &Level, prepare: impl Fn(&mut Sim) + Sync) {
        let all = crate::proven::all();
        let wet = !level.water.is_empty();
        let busy = level.movers.iter().any(|m| m.button.is_none());
        // One of each sort, spread over the whole story; those made for this kind of trouble first.
        let mut seen = Vec::new();
        let mut order: Vec<usize> = (0..all.len()).map(|i| i * 97 % all.len()).filter(|i| {
            let name = all[*i].1.name();
            let new = !seen.contains(&name) && (wet || !matches!(all[*i].1, Design::Boat { .. }));
            if new { seen.push(name) }
            new
        }).collect();
        order.sort_by_key(|i| match all[*i].1 { Design::Boat { .. } => 0, Design::Rover(_) => 2, _ => 1 });
        order.truncate(60);
        self.of.store(order.len(), Ordering::Relaxed);
        let long = level.length().max(0.0);
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| for _ in 0..3 {
            s.spawn(|| while let Some(i) = order.get(next.fetch_add(1, Ordering::Relaxed)).copied() {
                if self.stop.load(Ordering::Relaxed) || self.won().len() >= 5 { return }
                let (n, design, style) = &all[i];
                let style = match style { Style::Steady(t) if busy => Style::Patient(*t), s => *s };
                let build = design.build(*n);
                let parts = build.parts.len();
                let mut sim = Sim::new(level.clone());
                prepare(&mut sim);
                let m = sim.add_machine(build, 0.0);
                let (mut far, mut since) = (f32::MIN, 0);
                let patience = if busy { 14.0 } else { 4.0 };
                for t in 0..((60.0 + long * 0.25) * RATE) as usize {
                    if self.stop.load(Ordering::Relaxed) { return }
                    sim.machines[m].pad = if t < 20 { Default::default() } else { design.pad(style, &sim, m) };
                    sim.step();
                    sim.events.clear();
                    let x = sim.receiver_at(m).map_or(f32::MIN, |p| p.x);
                    if x > far + 0.5 { (far, since) = (x, t) }
                    if sim.machines[m].finished.is_some() || sim.machines[m].fell || sim.machines[m].rescues > LAPSES || (t - since) as f32 > patience * RATE { break }
                }
                let part = ((far - level.start.x) / (level.goal.lo.x - level.start.x)).clamp(0.0, 1.0);
                if let Ok(mut r) = self.reach.lock() { *r = r.max(part) }
                if let Some(time) = sim.machines[m].finished && let Ok(mut w) = self.wins.lock() { w.push(Win { index: i, name: design.name(), time, parts }) }
                self.tried.fetch_add(1, Ordering::Relaxed);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(p: &Plan) -> Vec<Win> {
        let c = Check::default();
        c.run(&p.level(), |_| {});
        c.won()
    }

    fn plan(finish: Vec3, pieces: &[Piece]) -> Plan {
        let mut p = Plan::default();
        p.pieces[0].at = finish.to_array();
        p.pieces.extend(pieces);
        p.tidy();
        p
    }

    #[test]
    fn a_new_plan_can_be_won() {
        let mut p = Plan::default();
        p.tidy();
        assert_eq!(p.problem(), None);
        assert!(check(&p).len() >= 3);
    }

    #[test]
    fn an_endless_gap_cannot() {
        assert!(check(&plan(vec3(150.0, 0.0, 0.0), &[])).is_empty());
    }

    /// Every piece on a flat floor on the way to the flag: it holds together, and somebody passes.
    #[test]
    fn every_piece_makes_a_level_somebody_wins() {
        let bad: Vec<String> = std::thread::scope(|s| {
            let jobs: Vec<_> = Kind::ALL.into_iter().filter(|k| *k != Kind::Finish).map(|k| s.spawn(move || {
                let mut it = Piece::new(k, vec3(k.spec().size[0] * 0.5, 0.0, 0.0));
                let end = it.size[0];
                let flat = |x0: f32, x1: f32| Piece { size: [x1 - x0, 1.6, FULL], ..Piece::new(Kind::Board, vec3((x0 + x1) * 0.5, 0.0, 0.0)) };
                let p = match k {
                    // Driven on: it is the only way over.
                    Kind::Table | Kind::Cabinet | Kind::Board | Kind::Bridge | Kind::Pool | Kind::Belt | Kind::Roller | Kind::Turntable => plan(vec3(end + 20.0, 0.0, 0.0), &[it]),
                    Kind::Lift => { it.at[0] += 0.6; plan(vec3(end + 21.2, 10.0, 0.0), &[it]) }
                    Kind::Ramp => plan(vec3(end + 20.0, it.size[1], 0.0), &[it]),
                    Kind::Seesaw => { it.size = [30.0, 1.0, 20.0]; it.at[0] = 15.5; plan(vec3(51.0, 0.0, 0.0), &[it]) }
                    // In the way: on a floor.
                    _ => { it.at[0] = 24.0; if k == Kind::Cargo { it.dial = 0.05 } plan(vec3(64.0, 0.0, 0.0), &[flat(0.0, 44.0), it]) }
                };
                let l = p.level();
                if p.problem().is_some() || !l.blocks.iter().chain(l.props.iter().map(|p| &p.block)).chain(l.movers.iter().map(|m| &m.block)).all(|b| b.at.is_finite() && b.size.min_element() > 0.0) { return Some(format!("{k:?} is broken")) }
                let won = check(&p);
                // Pushing cargo straight takes a plough, which no reference machine has.
                (won.is_empty() && k != Kind::Cargo).then(|| format!("nobody passes {k:?}"))
            })).collect();
            jobs.into_iter().filter_map(|j| j.join().unwrap()).collect()
        });
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn nonsense_from_a_friend_is_put_right() {
        let mut p = Plan { name: "a\n\u{7}".repeat(50), gravity: 0, par_time: f32::NAN, pieces: Vec::new(), ..Plan::default() };
        for k in Kind::ALL { for v in [f32::NAN, f32::INFINITY, -1e9, 1e9] { p.pieces.push(Piece { at: [v; 3], size: [v; 3], dial: v, turn: i16::MIN, ..Piece::new(k, Vec3::ZERO) }) } }
        for _ in 0..500 { p.pieces.push(Piece::new(Kind::Crate, Vec3::ZERO)) }
        p.tidy();
        assert!(p.pieces.len() <= MOST && p.pieces.iter().filter(|p| p.kind == Kind::Finish).count() == 1 && p.name.len() <= 28);
        assert!(p.pieces.iter().all(|p| p.at.iter().chain(&p.size).all(|v| v.is_finite())));
        let mut sim = Sim::new(p.level());
        sim.run(0.2);
        assert!(sim.is_finite());
    }

    /// Made-up courses are sound, and the easy ones are nearly all winnable.
    #[test]
    fn surprises_can_be_won() {
        let lost: Vec<String> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..12u64).map(|i| s.spawn(move || {
                let (size, hard) = ([0, 1, 2][i as usize % 3], (i % 4) as f32 / 3.0);
                let p = Plan::rolled(size, hard, Place::ALL[i as usize * 3 % Place::ALL.len()], 1000 + i * 31);
                assert_eq!(p.problem(), None, "{i}");
                assert!(p.pieces.iter().filter(|p| p.kind == Kind::Check).count() >= size, "{i}");
                check(&p).is_empty().then(|| format!("{i}: size {size}, {hard:.1} hard, {:.0} long", p.level().length()))
            })).collect();
            jobs.into_iter().filter_map(|j| j.join().unwrap()).collect()
        });
        println!("{lost:?}");
        assert!(lost.len() <= 4, "{lost:?}");
        let huge = Plan::rolled(3, 0.5, Place::Mall, 5);
        assert!(huge.level().length() > 700.0 && huge.pieces.len() < MOST, "{}", huge.level().length());
    }

    #[test]
    fn a_checkpoint_needs_a_road() {
        let c = |x: f32| Piece::new(Kind::Check, vec3(x, 0.0, 0.0));
        let road = |a: f32, z: f32| Piece { size: [z - a, 1.2, FULL], ..Piece::new(Kind::Board, vec3((a + z) * 0.5, 0.0, 0.0)) };
        assert!(plan(vec3(120.0, 0.0, 0.0), &[road(0.0, 40.0), c(35.0)]).problem().unwrap().contains("checkpoint"));
        let good = plan(vec3(120.0, 0.0, 0.0), &[road(0.0, 40.0), road(40.0, 90.0), c(38.0)]);
        assert_eq!(good.problem(), None);
        // Off the far end of the road: back it comes, and it can try again.
        let mut sim = Sim::new(good.level());
        let m = sim.add_machine(crate::designs::Design::Rover(crate::designs::Rover { len: 12, axles: vec![(1, "wheel_m", Some("motor")), (10, "wheel_m", Some("motor"))], receiver: 8, weights: vec![], batteries: 1 }).build(20), 0.0);
        let mut seen = 0;
        for t in 0..60 * 40 {
            if t > 20 { sim.machines[m].pad = crate::designs::pilot(&sim, m, 1.0) }
            sim.step();
            seen += sim.events.iter().filter(|e| matches!(e, crate::sim::Event::Check { .. })).count();
            sim.events.clear();
            if sim.machines[m].rescues == 2 { break }
        }
        assert_eq!((seen, sim.machines[m].check, sim.machines[m].rescues, sim.machines[m].fell), (1, 1, 2, false));
        assert!((sim.receiver_at(m).unwrap().x - 38.0).abs() < 8.0 && sim.is_finite());
    }

    #[test]
    fn nothing_may_stand_on_the_mat() {
        let on = plan(vec3(30.0, 0.0, 0.0), &[Piece::new(Kind::Crate, vec3(-10.0, 0.0, 0.0))]);
        assert!(on.problem().unwrap().contains("Crate"));
        let beside = plan(vec3(30.0, 0.0, 0.0), &[Piece::new(Kind::Crate, vec3(5.0, 0.0, 0.0))]);
        assert_eq!(beside.problem(), None);
    }
}
