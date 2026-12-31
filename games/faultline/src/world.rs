//! The battlefield as every machine keeps it: bodies, players, and one step of time after
//! another. Nothing here asks a clock, a random device or the system's mathematics, so the same
//! commands give the same battle everywhere; that is what online play and replays rest on.

use crate::{
    data::{BURN_SECONDS, Boon, FED, Flight, Kind, People, Skill, Study, TICKS, WIND_TICKS, tag},
    land::{Land, Lay, Spot, corner, heart, middle},
    mind::Mind,
    path::Paths,
    rules::Director,
};
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, sync::Arc};

/// How many places a building sends its people through, one after the other.
const RALLY_PLACES: usize = 8;

/// The owner of what belongs to nobody, and of the creatures of the land.
pub const NOBODY: u8 = 250;
pub const WILD: u8 = 6;
/// Most supply anyone can have, in halves.
pub const CROWD: u32 = 400;
/// Jobs waiting in one building.
pub const LINE: usize = 5;
/// What an airlift brings.
pub const CRATE_ORE: u32 = 120;
/// What the dead pay, and each who fell since on top.
const TITHE_ORE: u32 = 80;
const TITHE_EACH: u32 = 10;
/// What a barter gives away, and what comes back for ore and for flux.
const BARTER_GIVES: u32 = 60;
const BARTER_FLUX: u32 = 90;
const BARTER_ORE: u32 = 190;
/// Eggs a hive has by itself, at most; and with its surge.
const EGGS: u8 = 3;
const EGGS_MOST: u8 = 12;
/// Seconds of being quickened left up to which it may be done again.
const QUICK_ENOUGH: f32 = 3.0;
const EGG_SECONDS: f32 = 8.5;
const ORE_LOAD: u8 = 5;
const FLUX_LOAD: u8 = 4;
const DIG_SECONDS: f32 = 2.0;
const DRAW_SECONDS: f32 = 1.6;
/// Seconds a builder waits for a place to become free, and how often they try when they are held up.
const BUILDER_WAITS: f32 = 12.0;
const BUILDER_TRIES: f32 = 4.0;
/// Seconds a builder waits at the place for enough ore and flux.
const BUILDER_SAVES: f32 = 45.0;
const STANDS_THERE: &str = "SOMEONE STANDS THERE";

/// The places right next to one, nearest first.
pub fn beside(s: Spot) -> impl Iterator<Item = Spot> {
    const NEAR: i32 = 2;
    let mut all: Vec<(i32, i32)> = (-NEAR..=NEAR).flat_map(|y| (-NEAR..=NEAR).map(move |x| (x, y))).filter(|o| *o != (0, 0)).collect();
    all.sort_by_key(|(x, y)| x * x + y * y);
    all.into_iter().map(move |(x, y)| ((s.0 as i32 + x).max(0) as u16, (s.1 as i32 + y).max(0) as u16))
}

/// How far from a node a building still works.
pub const NODE_REACH: f32 = 6.5;
/// A unit projected into the field needs this long to be there.
const PROJECT_SECONDS: f32 = 4.0;
/// Seconds without being hit until shields come back, and how fast.
const SHIELD_WAIT: f32 = 8.0;
const SHIELD_SPEED: f32 = 2.5;
const ENERGY_SPEED: f32 = 0.7;
/// How far from a house that makes something a sentry can stand.
pub const CREW_REACH: f32 = 14.0;
/// How far from under a transport there has to be ground.
const DROP_REACH: f32 = 2.5;
/// What of its price a wreck holds.
const WRECK_SHARE: f32 = 0.35;
const WRECK_SECONDS: u32 = 90;
/// How far from a mast or an anchorage the Gale can let a house down; and how far a new anchorage.
pub const ROPE_REACH: f32 = 14.0;
const TOW_REACH: f32 = 60.0;
/// How far from a lantern or a belfry a watchfire stands.
pub const LIGHT_REACH: f32 = 9.0;
/// How whole somebody is who got up out of a cinder.
const RISEN_WHOLE: f32 = 0.5;
/// What a blow keeps of itself with each jump, and how far it jumps.
const LEAP_KEEPS: f32 = 0.75;
const LEAP_REACH: f32 = 3.2;
/// How many tiles around it something that bursts reaches.
const BURST_REACH: f32 = 1.9;
/// Seconds shards and echoes stay.
const SHARD_SECONDS: f32 = 14.0;
const ECHO_SECONDS: f32 = 16.0;
/// How near a bellringer somebody has to fall to give it strength, and how much.
const KNELL_REACH: f32 = 9.0;
const KNELL_ENERGY: f32 = 8.0;
/// Whoever stays within this many tiles while on their way, for so many seconds, has arrived if the
/// goal is near, and after much longer gives it up wherever it is.
const TREAD: f32 = 0.9;
const TREAD_SHORT: f32 = 4.0;
const TREAD_LONG: f32 = 15.0;
const TREAD_NEAR: f32 = 4.5;
/// Most of the fallen that count for one tithe.
const TITHE_MOST: u16 = 10;
/// Ticks between two looks at who stands near a lamp, a flag or a mire.
const AURA_EVERY: u32 = 10;
/// Tiles within which idle friends come to help whoever is struck.
const CALL: f32 = 6.0;
/// Seconds between two warnings that a base is under attack.
const WARN_EVERY: u32 = 8 * TICKS;

pub fn ticks(seconds: f32) -> u32 {
    (seconds * TICKS as f32) as u32
}

/// Something to do, one after the other.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Order {
    /// To a place; the second is where the whole group goes, whose way everyone shares.
    Move(Vec2, Vec2),
    /// The same, but fighting whatever is met.
    Fight(Vec2, Vec2),
    Strike(u32),
    Follow(u32),
    Gather(u32),
    Build(Kind, Spot),
    /// Mend it, finish building it, or cut it up.
    Help(u32),
    Patrol(Vec2, Vec2),
    Hold,
    Cast(Skill, Vec2, u32),
    Board(u32),
}

/// Standing, or in the ground (or, for a gun, dug in).
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum Stance {
    #[default]
    Up,
    /// Ticks until it is down, or up again.
    Digging(u8),
    Rising(u8),
    Dug,
    /// A building on its feet.
    Walking,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Task {
    Make(Kind),
    Learn(Study),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Job {
    pub task: Task,
    /// Ticks of work left, and in all.
    pub left: f32,
    pub all: f32,
    /// Has found room and begun.
    pub on: bool,
}

/// One thing on the field.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Body {
    pub id: u32,
    pub kind: Kind,
    pub owner: u8,
    pub at: Vec2,
    /// Where it was a tick ago.
    pub was: Vec2,
    pub face: Vec2,
    pub hp: f32,
    pub shield: f32,
    pub energy: f32,
    pub orders: VecDeque<Order>,
    /// Being built or projected: 0 to 1, and then there.
    pub built: f32,
    pub stance: Stance,
    pub queue: Vec<Job>,
    /// Where those made here go, one place after the other, and what they were sent to there (0: nothing).
    pub rally: Vec<(Vec2, u32)>,
    pub target: u32,
    /// Ticks until each arm is ready.
    pub cool: [u16; 2],
    /// Ticks until its skill is.
    pub rest: u16,
    /// Ticks of haste, and of being held back.
    pub haste: u16,
    pub slow: u16,
    pub dash: u8,
    /// The tick it was last hit, and by whom.
    pub hurt: u32,
    pub hurt_by: u32,
    pub kills: u16,
    /// What a worker carries: how much, and whether it is flux.
    pub load: u8,
    pub flux: bool,
    pub work: u16,
    /// Left in ore, vents, taps and wrecks.
    pub amount: u16,
    /// Who works on it now, and since what tick.
    pub claim: (u32, u32),
    pub hands: u8,
    pub eggs: u8,
    pub egg: u16,
    pub cargo: Vec<Body>,
    /// The tick it is gone by itself. 0: never.
    pub ends: u32,
    pub stuck: u8,
    way: Vec2,
    way_goal: Vec2,
    way_until: u32,
    /// Where it was sent last: it goes back there after chasing someone off.
    pub post: Vec2,
    /// Where its last step began.
    last: Vec2,
    /// Where they have been treading about, and since when.
    tread: (Vec2, u32),
    /// Growth around it has come this far.
    pub reach: f32,
    /// Fired this tick, and so stands.
    pub firing: u32,
    /// Ticks it still walks slower.
    pub chill: u16,
    /// Harm a burn has still to do, how much of it in a tick, and who lit it.
    pub burn: f32,
    burn_rate: f32,
    burn_by: (u8, u32),
    /// Wind gathered, 0 to 1.
    pub wind: f32,
    /// Quicker by this share, and more armor, each until a tick.
    pub brisk: (f32, u32),
    pub guarded: (f32, u32),
    /// Shares what it suffers with another, until a tick.
    pub bound: (u32, u32),
    /// Got up out of a cinder: it will not a second time.
    pub risen: bool,
}

impl Body {
    pub fn done(&self) -> bool {
        self.built >= 1.0
    }
    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }
    pub fn radius(&self) -> f32 {
        self.kind.def().radius
    }
    pub fn flies(&self) -> bool {
        self.kind.def().flies()
    }
    pub fn dug(&self) -> bool {
        self.stance == Stance::Dug
    }
    pub fn walks(&self) -> bool {
        self.stance == Stance::Walking
    }
    /// The tile a building is set on.
    pub fn from(&self) -> IVec2 {
        let s = self.kind.def().size.max(1) as f32;
        (self.at - s * 0.5).round().as_ivec2()
    }
    pub fn size(&self) -> u8 {
        self.kind.def().size.max(1)
    }
    /// Takes up tiles.
    pub fn solid(&self) -> bool {
        self.kind.def().size > 0 && !self.walks()
    }
    pub fn tags(&self) -> u8 {
        self.kind.def().tags
    }
    /// In the ground where nobody sees it (a howitzer digs in, but in plain sight).
    pub fn buried(&self) -> bool {
        self.dug() && self.kind != Kind::Howitzer
    }
    pub fn unseen(&self) -> bool {
        self.kind.def().hidden || self.buried()
    }
    pub fn idle(&self) -> bool {
        self.orders.is_empty()
    }
    /// Workers at work walk through each other.
    fn slips(&self) -> bool {
        self.kind.is_worker() && matches!(self.orders.front(), Some(Order::Gather(_)))
    }
    /// How far the edges of the two are apart.
    pub fn apart(&self, o: &Body) -> f32 {
        edge(self.at, self.radius(), o)
    }
}

/// How far a round thing is from the edge of another, square if that is a building.
fn edge(at: Vec2, r: f32, o: &Body) -> f32 {
    let size = o.kind.def().size;
    if size > 0 {
        let half = size as f32 * 0.5;
        let near = at.clamp(o.at - half, o.at + half);
        at.distance(near) - r
    } else {
        at.distance(o.at) - r - o.radius()
    }
}

/// On its way to do harm.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub from: Vec2,
    pub to: Vec2,
    pub target: u32,
    pub by: u32,
    pub owner: u8,
    pub kind: Kind,
    pub arm: u8,
    pub left: f32,
    pub all: f32,
    pub high: bool,
    /// How much harder than usual it hits.
    pub more: f32,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum What {
    Dome,
    Storm,
    Snare,
    /// Shots from afar do half in it.
    Mist,
    /// A whirlwind that goes looking for enemies.
    Squall,
    /// Burning ground.
    Fire,
}

/// A place where something goes on for a while.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Zone {
    pub what: What,
    pub at: Vec2,
    pub reach: f32,
    pub until: u32,
    pub owner: u8,
    /// Of a dome: what it can still take.
    pub hp: f32,
}

/// How a player did, for the page at the end.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Tale {
    pub mined: u32,
    pub drawn: u32,
    pub made: u32,
    pub lost: u32,
    /// Worth of what was destroyed.
    pub broke: u32,
    pub broken: u32,
    /// Who was lost, and how many of them.
    pub dead: Vec<(Kind, u16)>,
    /// The worth of what each kind of its own has destroyed.
    pub felled: Vec<(Kind, u32)>,
    pub best: u32,
    /// Every five seconds: army, income of the last minute, workers.
    pub line: Vec<(u32, u32, u16)>,
    /// What was built, and when.
    pub log: Vec<(u32, Kind)>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Player {
    pub people: Option<People>,
    pub team: u8,
    pub ore: u32,
    pub flux: u32,
    /// Halves.
    pub used: u32,
    pub room: u32,
    pub studies: [u8; Study::COUNT],
    pub out: bool,
    /// Allies may command what is theirs.
    pub shares: bool,
    pub bot: Option<Box<Mind>>,
    pub tale: Tale,
    pub warned: u32,
    /// Ore and flux for bots that are given more, in hundredths of what they gather.
    pub bonus: u16,
    pub start: Vec2,
    /// Who fell in fights with this one since the last tithe.
    pub fallen: u16,
}

impl Player {
    pub fn people(&self) -> People {
        self.people.unwrap_or(People::Wild)
    }
    pub fn level(&self, s: Study) -> u8 {
        self.studies[s as usize]
    }
    pub fn knows(&self, s: Study) -> bool {
        self.level(s) > 0
    }
}

/// What happened in a tick, for eyes and ears.
#[derive(Clone, Debug)]
pub enum Event {
    Fired { id: u32, kind: Kind, arm: u8, from: Vec2, to: Vec2, target: u32, high: bool },
    Landed { kind: Kind, arm: u8, at: Vec2, high: bool },
    Struck(u32),
    /// Somebody came out of a transport, and has another number from now on.
    Down { was: u32, id: u32 },
    Died { kind: Kind, at: Vec2, face: Vec2, owner: u8, seen: u8 },
    Born { id: u32, kind: Kind, owner: u8, at: Vec2 },
    Founded { kind: Kind, owner: u8, at: Vec2 },
    Built { kind: Kind, owner: u8, at: Vec2 },
    Learned { player: u8, study: Study, level: u8 },
    Used { skill: Skill, owner: u8, from: Vec2, to: Vec2 },
    Attacked { player: u8, at: Vec2, base: bool },
    Cannot { player: u8, why: &'static str },
    Ping { player: u8, at: Vec2 },
    Said(String),
    Shown(Vec2),
    Out(u8),
    Dug(Vec2, bool),
    Crate(Vec2),
    /// A spark jumps on.
    Leapt { kind: Kind, from: Vec2, to: Vec2, high: bool },
    /// Something went off where it fell.
    Burst { kind: Kind, at: Vec2, high: bool },
    /// Someone got up again.
    Rose { id: u32, at: Vec2 },
}

/// What a group is told; becomes an [`Order`] for each.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Want {
    Move(Vec2),
    Fight(Vec2),
    /// The right thing to do with what was clicked: strike, gather, mend, follow, board.
    Smart(u32),
    Strike(u32),
    Patrol(Vec2),
    Hold,
    Stop,
    /// Spread out along a line; true: fighting.
    Line(Vec2, Vec2, bool),
}

/// What players say. Everything that changes a battle from outside is one of these.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Cmd {
    Order { units: Vec<u32>, want: Want, queue: bool },
    Build { units: Vec<u32>, kind: Kind, at: Spot, queue: bool },
    /// From whichever of these has the least to do.
    Make { from: Vec<u32>, kind: Kind },
    Learn { from: Vec<u32>, study: Study },
    Project { kind: Kind, at: Vec2 },
    /// The nth job, or the building itself.
    Cancel { id: u32, job: Option<u8> },
    Rally { from: Vec<u32>, at: Vec2, on: u32, queue: bool },
    Cast { units: Vec<u32>, skill: Skill, at: Vec2, who: u32, queue: bool },
    Gift { to: u8, ore: u32, flux: u32 },
    Share(bool),
    Ping(Vec2),
    GiveUp,
    /// The host: a bot plays for this one while they are away.
    Away(u8, bool),
}

impl Cmd {
    /// Orders come from other machines, which may say anything: every place in them is brought
    /// onto the map. False: it is no place at all.
    pub fn tidy(&mut self, size: Vec2) -> bool {
        // (No screen sends more than there can be units.)
        const MOST: usize = 1000;
        let mut good = match self {
            Cmd::Order { units, .. } | Cmd::Build { units, .. } | Cmd::Cast { units, .. } => units.len() <= MOST,
            Cmd::Make { from, .. } | Cmd::Learn { from, .. } | Cmd::Rally { from, .. } => from.len() <= MOST,
            _ => true,
        };
        let mut fix = |p: &mut Vec2| {
            good &= p.is_finite();
            *p = p.clamp(Vec2::ZERO, size - 0.01);
        };
        match self {
            Cmd::Order { want, .. } => match want {
                Want::Move(p) | Want::Fight(p) | Want::Patrol(p) => fix(p),
                Want::Line(a, b, _) => {
                    fix(a);
                    fix(b);
                }
                _ => {}
            },
            Cmd::Project { at, .. } | Cmd::Rally { at, .. } | Cmd::Cast { at, .. } | Cmd::Ping(at) => fix(at),
            _ => {}
        }
        good
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct World {
    pub tick: u32,
    next: u32,
    luck: u64,
    /// By rising number.
    pub bodies: Vec<Body>,
    pub shots: Vec<Shot>,
    pub zones: Vec<Zone>,
    pub players: Vec<Player>,
    /// For each team and tile: 0 never seen, 1 seen before, 2 seen now, 3 and hidden things too.
    pub sight: Vec<Vec<u8>>,
    /// How fresh the growth on each tile is.
    pub growth: Vec<u8>,
    pub director: Director,
    pub over: Option<u8>,
    /// Everyone sees everything.
    pub open: bool,
    #[serde(skip)]
    pub land: Arc<Land>,
    #[serde(skip)]
    pub lay: Lay,
    #[serde(skip)]
    pub paths: Paths2,
    #[serde(skip)]
    pub events: Vec<Event>,
    #[serde(skip)]
    near: Buckets,
    /// For each tile, a bit for every team that has seen growth there last: so that it does not
    /// show itself creeping on in the dark.
    grown: Vec<u8>,
    /// For each ore and vent, what every team has last seen in it.
    stock: std::collections::BTreeMap<u32, [u16; 7]>,
    /// Finished nodes: owner and place.
    #[serde(skip)]
    pub nodes: Vec<(u8, Vec2)>,
    /// Where a headquarters would stand best: next to every field of ore.
    #[serde(skip)]
    pub sites: Vec<Spot>,
    /// What those get who hit something this tick: whom, kills, health. (They may be out of the
    /// list while they strike.)
    #[serde(skip)]
    credit: Vec<(u32, u16, f32)>,
    /// Who gets up on whose side, and where.
    #[serde(skip)]
    called: Vec<(u8, Vec2)>,
}

/// (A copy of the world starts with no ways found: they are found again, and come out the same.)
#[derive(Default)]
pub struct Paths2(pub Paths);
impl Clone for Paths2 {
    fn clone(&self) -> Self {
        Self(self.0.like())
    }
}

/// Who is where, in squares of four tiles.
#[derive(Default, Clone)]
struct Buckets {
    across: usize,
    down: usize,
    cells: Vec<Vec<u32>>,
}
const CELL: f32 = 4.0;

impl Buckets {
    fn fill(&mut self, bodies: &[Body], wide: usize, tall: usize) {
        (self.across, self.down) = (wide / CELL as usize + 1, tall / CELL as usize + 1);
        self.cells.resize(self.across * self.down, Vec::new());
        self.cells.iter_mut().for_each(Vec::clear);
        for (i, b) in bodies.iter().enumerate() {
            let (x, y) = ((b.at.x / CELL) as usize, (b.at.y / CELL) as usize);
            self.cells[y.min(self.down - 1) * self.across + x.min(self.across - 1)].push(i as u32);
        }
    }
    /// Places in the list of everyone who may be this near (and some who are not).
    fn around(&self, at: Vec2, reach: f32, mut f: impl FnMut(usize)) {
        if self.cells.is_empty() {
            return;
        }
        // (Large things stick out of their square.)
        let r = reach + 2.6;
        let (x0, x1) = (((at.x - r).max(0.0) / CELL) as usize, (((at.x + r).max(0.0) / CELL) as usize).min(self.across - 1));
        let (y0, y1) = (((at.y - r).max(0.0) / CELL) as usize, (((at.y + r).max(0.0) / CELL) as usize).min(self.down - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.cells[y * self.across + x].iter().for_each(|i| f(*i as usize));
            }
        }
    }
}

/// How a battle is set out.
#[derive(Clone, Debug)]
pub struct Seat {
    pub people: People,
    pub team: u8,
    pub start: u8,
    pub bot: Option<(crate::mind::Level, u8)>,
}

impl World {
    pub fn new(land: Arc<Land>, seats: &[Option<Seat>], seed: u64, mode: crate::rules::Mode) -> World {
        let lay = Lay::of(&land);
        let n = lay.hard.len();
        let paths = Paths2(Paths::new(&lay));
        let teams = seats.iter().flatten().map(|s| s.team as usize + 1).max().unwrap_or(1).max(1) + 1;
        let mut w = World {
            tick: 0, next: 1, luck: seed | 1, bodies: Vec::new(), shots: Vec::new(), zones: Vec::new(), players: Vec::new(), sight: vec![vec![if mode == crate::rules::Mode::Story { 0 } else { 1 }; n]; teams.max(7)], growth: vec![0; n], grown: vec![0; n], stock: Default::default(),
            director: Director::new(mode, &land), over: None, open: false, land: land.clone(), lay, paths, events: Vec::new(), near: Buckets::default(), nodes: Vec::new(), sites: Vec::new(), credit: Vec::new(), called: Vec::new(),
        };
        w.sites = sites(&land, &w.lay);
        for (spot, amount) in &land.ores {
            w.add(Kind::Ore, NOBODY, middle(*spot)).amount = *amount;
        }
        for spot in &land.vents {
            w.add(Kind::Vent, NOBODY, middle(*spot)).amount = crate::land::FLUX;
        }
        for (i, seat) in seats.iter().enumerate() {
            let mut p = Player { out: true, team: i as u8 % 6, ..Default::default() };
            if let Some(s) = seat {
                p = Player { people: Some(s.people), team: s.team, ore: 50, shares: false, ..Default::default() };
                if let Some((level, plan)) = s.bot {
                    p.bonus = level.bonus();
                    p.bot = Some(Box::new(Mind::new(level, plan, seed ^ (i as u64 * 7_919 + 13))));
                }
                p.start = land.starts.get(s.start as usize).map_or(Vec2::new(land.wide as f32, land.tall as f32) * 0.5, |s| middle(*s));
            }
            w.players.push(p);
        }
        // The wild comes last, against everybody.
        while w.players.len() <= WILD as usize {
            let team = w.players.len() as u8;
            w.players.push(Player { out: true, team, ..Default::default() });
        }
        w.players[WILD as usize].team = 6;
        for (i, seat) in seats.iter().enumerate() {
            if let Some(s) = seat && let Some(at) = land.starts.get(s.start as usize) {
                w.settle(i as u8, *at);
            }
        }
        for p in &land.placed {
            let owner = if p.owner == 6 { WILD } else { p.owner };
            if owner == WILD || w.players.get(owner as usize).is_some_and(|p| !p.out) {
                let at = if p.kind.is_building() { heart(p.at, p.kind.def().size) } else { middle(p.at) };
                w.add(p.kind, owner, at);
            }
        }
        w.census();
        w.look();
        w
    }

    /// A headquarters and twelve workers.
    fn settle(&mut self, owner: u8, at: Spot) {
        let people = self.players[owner as usize].people();
        let at = heart(at, 5);
        self.add(people.hq(), owner, at).energy = 25.0;
        let ores: Vec<(u32, Vec2)> = self.bodies.iter().filter(|b| b.kind == Kind::Ore && b.at.distance(at) < 12.0).map(|b| (b.id, b.at)).collect();
        let mean = ores.iter().map(|o| o.1).sum::<Vec2>() / ores.len().max(1) as f32;
        for i in 0..12 {
            let way = (mean - at).normalize_or(Vec2::Y);
            let place = at + way * 3.4 + Vec2::new(-way.y, way.x) * (i as f32 - 5.5) * 0.5;
            let b = self.add(people.worker(), owner, place);
            if !ores.is_empty() {
                b.orders.push_back(Order::Gather(ores[i % ores.len()].0));
            }
        }
    }

    /// Puts what is not kept in a copy back in: after one came over the wire.
    pub fn revive(&mut self, land: Arc<Land>) {
        self.lay = Lay::of(&land);
        self.paths = Paths2(Paths::new(&self.lay));
        self.sites = sites(&land, &self.lay);
        self.land = land;
        for b in self.bodies.iter().filter(|b| b.solid()) {
            self.paths.0.hold(b.from(), b.size(), true);
        }
        self.census();
    }

    pub fn seconds(&self) -> f32 {
        self.tick as f32 / TICKS as f32
    }

    /// 0..1, the same on every machine.
    pub fn chance(&mut self) -> f32 {
        self.luck ^= self.luck << 13;
        self.luck ^= self.luck >> 7;
        self.luck ^= self.luck << 17;
        (self.luck >> 40) as f32 / (1u64 << 24) as f32
    }

    /// For telling whether two machines still see the same.
    pub fn sum(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64 ^ self.tick as u64;
        let mut mix = |v: u32| h = (h ^ v as u64).wrapping_mul(0x0000_0100_0000_01b3);
        for b in &self.bodies {
            [b.id, b.at.x.to_bits(), b.at.y.to_bits(), b.hp.to_bits(), b.shield.to_bits(), b.orders.len() as u32].into_iter().for_each(&mut mix);
        }
        for p in &self.players {
            [p.ore, p.flux, p.used].into_iter().for_each(&mut mix);
        }
        h
    }

    // ---- Who and what --------------------------------------------------------------------------

    pub fn place(&self, id: u32) -> Option<usize> {
        self.bodies.binary_search_by_key(&id, |b| b.id).ok()
    }
    pub fn get(&self, id: u32) -> Option<&Body> {
        self.place(id).map(|i| &self.bodies[i])
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Body> {
        self.place(id).map(|i| &mut self.bodies[i])
    }
    pub fn team(&self, owner: u8) -> u8 {
        self.players.get(owner as usize).map_or(255, |p| p.team)
    }
    pub fn hostile(&self, a: u8, b: u8) -> bool {
        a != NOBODY && b != NOBODY && self.team(a) != self.team(b)
    }
    /// May this player command what is the other's?
    pub fn commands(&self, player: u8, owner: u8) -> bool {
        player == owner || owner < WILD && self.team(player) == self.team(owner) && self.players.get(owner as usize).is_some_and(|p| p.shares)
    }
    pub fn mine(&self, player: u8) -> impl Iterator<Item = &Body> {
        self.bodies.iter().filter(move |b| b.owner == player && b.alive())
    }
    pub fn count(&self, player: u8, kind: Kind) -> usize {
        self.mine(player).filter(|b| b.kind == kind).count()
    }
    pub fn has(&self, player: u8, kind: Kind) -> bool {
        self.mine(player).any(|b| b.kind == kind && b.done())
    }
    /// Everything needed for it is there.
    pub fn open_to(&self, player: u8, kind: Kind) -> bool {
        kind.def().needs.iter().all(|k| self.has(player, *k))
    }

    fn tweak(&self, kind: Kind) -> Option<&crate::land::Tweak> {
        self.land.tweaks.iter().find(|t| t.kind == kind)
    }
    fn times(steps: Option<i8>) -> f32 {
        (1.0 + steps.unwrap_or(0) as f32 * 0.1).max(0.1)
    }
    pub fn full(&self, kind: Kind) -> f32 {
        kind.def().hp * Self::times(self.tweak(kind).map(|t| t.health))
    }
    /// The health of this very one when nothing is wrong with it: those who grow have more.
    pub fn whole(&self, b: &Body) -> f32 {
        self.full(b.kind) * self.grown_by(b)
    }
    /// How much bigger and stronger its kills have made it.
    pub fn grown_by(&self, b: &Body) -> f32 {
        let grows = b.kind.def().grows;
        if grows == 0.0 {
            return 1.0;
        }
        let much = if self.players.get(b.owner as usize).is_some_and(|p| p.knows(Study::Appetite)) { 2.0 } else { 1.0 };
        1.0 + grows * much * b.kills.min(FED) as f32
    }
    /// Ore and flux for one, or for all that come out of one egg.
    pub fn cost(&self, kind: Kind) -> (u32, u32) {
        let d = kind.def();
        let k = Self::times(self.tweak(kind).map(|t| t.cost)) * d.brood as f32;
        ((d.ore as f32 * k) as u32, (d.flux as f32 * k) as u32)
    }
    pub fn cost_of(&self, player: u8, study: Study) -> (u32, u32, f32) {
        let d = study.def();
        let k = 1.0 + 0.5 * self.players[player as usize].level(study) as f32;
        ((d.ore as f32 * k) as u32, (d.flux as f32 * k) as u32, d.seconds * k)
    }
    /// Tiles in a second, right now.
    pub fn speed(&self, b: &Body) -> f32 {
        let d = b.kind.def();
        let p = self.players.get(b.owner as usize);
        let knows = |s| p.is_some_and(|p| p.knows(s));
        let mut v = if b.walks() { 1.3 } else { d.speed } * Self::times(self.tweak(b.kind).map(|t| t.speed));
        v *= match b.kind {
            Kind::Wasp | Kind::Bulwark if knows(Study::Drives) => 1.2,
            Kind::Skitter | Kind::Popper if knows(Study::Quicksilver) => 1.4,
            Kind::Sentinel | Kind::Glint if knows(Study::Stride) => 1.35,
            Kind::Behemoth if knows(Study::Fever) => 1.25,
            Kind::Wrecker if knows(Study::Whistle) => 1.2,
            Kind::Hound | Kind::Revenant if knows(Study::Hunger) => 1.2,
            Kind::Skiff | Kind::Tusker | Kind::Bola if knows(Study::Sails) => 1.25,
            _ => 1.0,
        };
        if d.people == People::Bloom && !d.flies() && !b.kind.is_worker() && self.growth[self.lay.tile(b.at)] > 0 {
            v *= if b.kind == Kind::Nurse { 2.2 } else { 1.3 };
        }
        if b.haste > 0 {
            v *= 1.5;
        }
        v *= 1.0 + self.brisk(b);
        if b.slow > 0 {
            v *= 0.4;
        } else if b.chill > 0 {
            v *= 0.62;
        }
        if b.dash > 0 {
            v *= 4.5;
        }
        v
    }
    /// How much quicker somebody with a flag or a pipe makes it.
    fn brisk(&self, b: &Body) -> f32 {
        if b.brisk.1 > self.tick { b.brisk.0 } else { 0.0 }
    }
    /// How far this arm of a body reaches.
    pub fn range(&self, b: &Body, arm: usize) -> f32 {
        let a = &b.kind.def().arms[arm];
        let knows = |s| self.players.get(b.owner as usize).is_some_and(|p| p.knows(s));
        a.range
            + match b.kind {
                Kind::Longbore | Kind::Howitzer if knows(Study::Optics) => 1.5,
                Kind::Barb | Kind::Spitter if knows(Study::Glands) => 1.0,
                Kind::Spinner if knows(Study::Appetite) => 1.0,
                Kind::Linesman | Kind::Pyre if knows(Study::Fuse) => 1.0,
                _ => 0.0,
            }
    }
    /// Which arm it can use on that now.
    pub fn arm_for(&self, b: &Body, t: &Body) -> Option<usize> {
        b.kind.def().arms.iter().position(|a| (if t.flies() { a.air } else { a.ground }) && a.dug.is_none_or(|d| d == b.dug()) && (!b.dug() || a.dug == Some(true)))
    }

    /// 0: nothing there; 1: known from before; 2: seen.
    pub fn seen_at(&self, team: u8, p: Vec2) -> u8 {
        if self.open {
            return 3;
        }
        self.sight.get(team as usize).map_or(0, |s| s[self.lay.tile(p)])
    }
    pub fn sees(&self, team: u8, b: &Body) -> bool {
        if self.team(b.owner) == team || self.open {
            return true;
        }
        let need = if b.unseen() { 3 } else { 2 };
        if self.seen_at(team, b.at) >= need {
            return true;
        }
        // Buildings are seen by their corners.
        b.solid() && {
            let half = b.size() as f32 * 0.5 - 0.2;
            [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].iter().any(|(x, y)| self.seen_at(team, b.at + Vec2::new(*x, *y) * half) >= need)
        }
    }

    /// Whether this team knows of growth on a tile.
    pub fn knows_growth(&self, team: u8, tile: usize) -> bool {
        if self.open || self.sight.get(team as usize).is_some_and(|s| s[tile] >= 2) { self.growth[tile] > 0 } else { self.grown[tile] & 1 << team.min(7) != 0 }
    }
    /// What is left in some ore, a vent or a wreck, as far as this team knows.
    pub fn left_in(&self, team: Option<u8>, b: &Body) -> u16 {
        match (team, self.stock.get(&b.id)) {
            (Some(t), Some(s)) if !self.open => s[t.min(6) as usize],
            _ => b.amount,
        }
    }
    /// Whether it is drawn and can be pointed at: the land's own things once they were found.
    pub fn shows(&self, team: u8, b: &Body) -> bool {
        matches!(b.kind, Kind::Ore | Kind::Vent) && self.seen_at(team, b.at) > 0 || self.sees(team, b)
    }

    /// A building or unit is made, whole and finished.
    pub fn add(&mut self, kind: Kind, owner: u8, at: Vec2) -> &mut Body {
        let d = kind.def();
        let face = (Vec2::new(self.land.wide as f32, self.land.tall as f32) * 0.5 - at).normalize_or(Vec2::Y);
        let b = Body {
            id: self.next, kind, owner, at, was: at, face: if kind.is_building() { Vec2::Y } else { face }, hp: self.full(kind), shield: d.shield, energy: d.energy * 0.25, built: 1.0, eggs: if kind == Kind::Hive { EGGS } else { 0 }, post: at, ..Default::default()
        };
        self.next += 1;
        if b.solid() {
            self.paths.0.hold(b.from(), b.size(), true);
        }
        self.bodies.push(b);
        let i = self.bodies.len() - 1;
        &mut self.bodies[i]
    }

    fn cannot(&mut self, player: u8, why: &'static str) {
        self.events.push(Event::Cannot { player, why });
    }

    pub fn can_pay(&self, player: u8, (ore, flux): (u32, u32)) -> bool {
        self.players.get(player as usize).is_some_and(|p| p.ore >= ore && p.flux >= flux)
    }
    fn pay(&mut self, player: u8, (ore, flux): (u32, u32)) -> bool {
        let p = &mut self.players[player as usize];
        if p.ore < ore {
            self.cannot(player, "NOT ENOUGH ORE");
            false
        } else if p.flux < flux {
            self.cannot(player, "NOT ENOUGH FLUX");
            false
        } else {
            p.ore -= ore;
            p.flux -= flux;
            true
        }
    }
    fn refund(&mut self, player: u8, (ore, flux): (u32, u32), share: f32) {
        if let Some(p) = self.players.get_mut(player as usize) {
            p.ore += (ore as f32 * share) as u32;
            p.flux += (flux as f32 * share) as u32;
        }
    }

    // ---- Where buildings go ----------------------------------------------------------------------

    pub fn powered(&self, player: u8, at: Vec2) -> bool {
        self.nodes.iter().any(|(o, p)| *o == player && p.distance(at) <= NODE_REACH)
    }
    /// Lattice buildings only work near a node.
    pub fn works(&self, b: &Body) -> bool {
        b.done() && (b.kind.def().people != People::Lattice || matches!(b.kind, Kind::Core | Kind::Node | Kind::Tap) || self.powered(b.owner, b.at))
    }

    /// Why this cannot stand there, as far as this player can know; nothing if it can.
    pub fn obstacle(&self, player: u8, kind: Kind, spot: Spot) -> Option<&'static str> {
        self.hindrance(player, kind, spot, false)
    }

    /// Whether somebody from a house nearby can man a gun there.
    pub fn crewed(&self, player: u8, at: Vec2) -> bool {
        self.bodies.iter().any(|b| b.alive() && b.done() && b.solid() && !b.kind.def().makes.is_empty() && b.kind.def().people == People::Anvil && self.team(b.owner) == self.team(player) && b.at.distance(at) <= CREW_REACH)
    }
    /// Whether the Gale can let this down there.
    pub fn moored(&self, player: u8, kind: Kind, at: Vec2) -> bool {
        self.bodies.iter().any(|b| {
            let far = match b.kind {
                Kind::Anchorage if kind.is_hq() => TOW_REACH,
                Kind::Mast if kind.is_hq() => return false,
                Kind::Anchorage | Kind::Mast => ROPE_REACH,
                _ => return false,
            };
            b.owner == player && b.alive() && b.done() && b.at.distance(at) <= far
        })
    }
    /// Everywhere a house of that kind may be tied or lit from: the middle, and how far.
    pub fn holds(&self, player: u8, kind: Kind) -> Vec<(Vec2, f32)> {
        let own = self.bodies.iter().filter(|b| b.owner == player && b.alive() && b.done());
        match kind.def().people {
            People::Gale if kind.is_hq() => own.filter(|b| b.kind == Kind::Anchorage).map(|b| (b.at, TOW_REACH)).collect(),
            People::Gale => own.filter(|b| matches!(b.kind, Kind::Anchorage | Kind::Mast)).map(|b| (b.at, ROPE_REACH)).collect(),
            People::Toll if kind == Kind::Watchfire => own.filter(|b| matches!(b.kind, Kind::Lantern | Kind::Belfry)).map(|b| (b.at, LIGHT_REACH)).collect(),
            _ => Vec::new(),
        }
    }
    /// Whether there is one of the Toll's own lights near.
    pub fn lit(&self, player: u8, at: Vec2) -> bool {
        self.bodies.iter().any(|b| b.owner == player && b.alive() && b.done() && matches!(b.kind, Kind::Lantern | Kind::Belfry) && b.at.distance(at) <= LIGHT_REACH)
    }
    /// The same; with `truly`, also for reasons the player has not seen. Those must not be told
    /// before a worker is there, or holding a building over the dark would show who is in it.
    fn hindrance(&self, player: u8, kind: Kind, spot: Spot, truly: bool) -> Option<&'static str> {
        let d = kind.def();
        let from = corner(spot, d.size);
        let team = self.team(player);
        if kind.is_tap() {
            let vent = self.bodies.iter().find(|b| b.kind == Kind::Vent && b.at == middle(spot));
            return match vent {
                None => Some("ONLY ON A FLUX VENT"),
                Some(v) if self.bodies.iter().any(|b| b.kind.is_tap() && b.at == v.at && (truly || !self.hostile(player, b.owner) || self.sees(team, b))) => Some("THIS VENT IS TAKEN"),
                Some(_) if d.people == People::Gale && !self.moored(player, kind, middle(spot)) => Some("ONLY NEAR A MAST"),
                Some(_) => None,
            };
        }
        let hidden: Vec<&Body> = if truly { Vec::new() } else { self.bodies.iter().filter(|b| b.solid() && self.hostile(player, b.owner) && !self.sees(team, b)).collect() };
        for y in from.y..from.y + d.size as i32 {
            for x in from.x..from.x + d.size as i32 {
                let Some(i) = self.paths.0.index(x, y) else { return Some("NOT THERE") };
                let secret = hidden.iter().any(|b| { let (lo, n) = (b.from(), b.size() as i32); x >= lo.x && y >= lo.y && x < lo.x + n && y < lo.y + n });
                if !self.lay.flat[i] || self.paths.0.held[i] > 0 && !secret {
                    return Some("SOMETHING IS IN THE WAY");
                }
                if d.people == People::Bloom && kind != Kind::Hive && !(if truly { self.growth[i] > 0 } else { self.knows_growth(team, i) }) {
                    return Some("ONLY ON GROWTH");
                }
                if d.people != People::Bloom && (if truly { self.growth[i] > 0 } else { self.knows_growth(team, i) }) {
                    return Some("NOT ON GROWTH");
                }
            }
        }
        if kind.is_hq() && self.bodies.iter().any(|b| matches!(b.kind, Kind::Ore | Kind::Vent) && b.amount > 0 && crate::land::gap(from, d.size, (b.at.x as u16, b.at.y as u16), b.size()) < 3) {
            return Some("TOO CLOSE TO THE ORE");
        }
        if d.people == People::Lattice && !matches!(kind, Kind::Core | Kind::Node) && !self.powered(player, heart(spot, d.size)) {
            return Some("ONLY NEAR A NODE");
        }
        // (The Bloom need growth for theirs and the Lattice a node: guns in someone else's base
        // cost everybody a building there first.)
        if kind == Kind::Sentry && !self.crewed(player, heart(spot, d.size)) {
            return Some("NO CREW NEAR: FOUNDRY, YARD, SHOP OR DOCK");
        }
        if d.people == People::Gale && !self.moored(player, kind, heart(spot, d.size)) {
            return Some(if kind.is_hq() { "TOO FAR FROM AN ANCHORAGE" } else { "ONLY NEAR A MAST" });
        }
        if kind == Kind::Watchfire && !self.lit(player, heart(spot, d.size)) {
            return Some("ONLY NEAR A LANTERN");
        }
        // Whoever stands there and is not ours stays.
        let (lo, hi) = (from.as_vec2(), from.as_vec2() + d.size as f32);
        let foreign = self.bodies.iter().any(|b| !b.solid() && !b.flies() && b.kind != Kind::Wreck && self.hostile(player, b.owner) && self.sees(team, b) && b.at.cmpgt(lo - 0.3).all() && b.at.cmplt(hi + 0.3).all());
        foreign.then_some(STANDS_THERE)
    }

    /// A building begins here. (Paid for already.)
    fn found(&mut self, player: u8, kind: Kind, spot: Spot) -> u32 {
        let at = heart(spot, kind.def().size);
        let amount = if kind.is_tap() { self.bodies.iter().find(|b| b.kind == Kind::Vent && b.at == middle(spot)).map_or(0, |v| v.amount) } else { 0 };
        let shield = kind.def().shield;
        let b = self.add(kind, player, at);
        (b.built, b.amount) = (0.0, amount);
        b.hp *= 0.1;
        b.shield = shield * 0.1;
        let id = b.id;
        self.events.push(Event::Founded { kind, owner: player, at });
        let log = &mut self.players[player as usize].tale.log;
        if log.len() < 80 {
            log.push((self.tick, kind));
        }
        id
    }

    // ---- What players say -------------------------------------------------------------------------

    pub fn apply(&mut self, player: u8, mut cmd: Cmd) {
        if !cmd.tidy(Vec2::new(self.lay.wide as f32, self.lay.tall as f32)) {
            return;
        }
        if let Cmd::Away(who, away) = cmd {
            if let Some(p) = self.players.get_mut(who as usize) && !p.out {
                p.bot = away.then(|| Box::new(Mind::new(crate::mind::Level::Hard, 0, who as u64 + 5)));
                p.shares = away;
            }
            return;
        }
        if self.players.get(player as usize).is_none_or(|p| p.out) || self.over.is_some() {
            return;
        }
        match cmd {
            Cmd::Order { units, want, queue } => self.order(player, &units, want, queue),
            Cmd::Build { units, kind, at, queue } => self.send_builder(player, &units, kind, at, queue),
            Cmd::Make { from, kind } => self.make(player, &from, kind),
            Cmd::Learn { from, study } => self.learn(player, &from, study),
            Cmd::Project { kind, at } => self.project(player, kind, at),
            Cmd::Cancel { id, job } => self.cancel(player, id, job),
            Cmd::Rally { from, at, on, queue } => {
                if !at.is_finite() {
                    return;
                }
                let on = self.tap_on(player, on);
                for id in from.iter().take(200) {
                    if let Some(i) = self.place(*id) && self.commands(player, self.bodies[i].owner) && (self.bodies[i].kind.is_building() || self.bodies[i].kind.is_pod()) {
                        let way = &mut self.bodies[i].rally;
                        if !queue {
                            way.clear();
                        }
                        if way.len() < RALLY_PLACES {
                            way.push((at, on));
                        }
                    }
                }
            }
            Cmd::Cast { units, skill, at, who, queue } => self.cast(player, &units, skill, at, who, queue),
            Cmd::Gift { to, ore, flux } => {
                let friend = to != player && self.team(to) == self.team(player) && self.players.get(to as usize).is_some_and(|p| !p.out);
                if friend {
                    let p = &mut self.players[player as usize];
                    let (ore, flux) = (ore.min(p.ore), flux.min(p.flux));
                    p.ore -= ore;
                    p.flux -= flux;
                    let p = &mut self.players[to as usize];
                    (p.ore, p.flux) = (p.ore.saturating_add(ore), p.flux.saturating_add(flux));
                }
            }
            Cmd::Share(on) => self.players[player as usize].shares = on,
            Cmd::Ping(at) => self.events.push(Event::Ping { player, at }),
            Cmd::GiveUp => self.lose(player),
            Cmd::Away(..) => {}
        }
    }

    /// Those of these that this player may command, are units, and are really there.
    fn mine_of(&self, player: u8, units: &[u32]) -> Vec<usize> {
        let mut out: Vec<usize> = units.iter().take(400).filter_map(|id| self.place(*id)).filter(|i| {
            let b = &self.bodies[*i];
            self.commands(player, b.owner) && b.alive() && (b.kind.is_unit() || b.walks()) && b.done()
        }).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub(crate) fn give(&mut self, i: usize, order: Order, queue: bool) {
        let b = &mut self.bodies[i];
        if !queue {
            b.orders.clear();
            (b.target, b.stuck, b.work) = (0, 0, 0);
        }
        if b.orders.len() < 24 {
            b.orders.push_back(order);
        }
    }

    /// The vent stays under what was built on it: whoever is sent to it means the building.
    fn tap_on(&self, player: u8, id: u32) -> u32 {
        let Some(vent) = self.get(id).filter(|t| t.kind == Kind::Vent) else { return id };
        self.bodies.iter().find(|b| b.kind.is_tap() && b.alive() && b.at == vent.at && self.commands(player, b.owner)).map_or(id, |b| b.id)
    }

    fn order(&mut self, player: u8, units: &[u32], want: Want, queue: bool) {
        let mut who = self.mine_of(player, units);
        // A gun that is dug in does not hear "go there", and does not walk off to it when it gets up later.
        if !matches!(want, Want::Hold | Want::Stop | Want::Strike(_)) && !queue && !who.is_empty() {
            let foe = if let Want::Smart(id) = want { self.get(id).is_some_and(|t| t.owner != NOBODY && self.hostile(player, t.owner)) } else { false };
            who.retain(|i| foe || !(self.bodies[*i].kind.is_dug_gun() && matches!(self.bodies[*i].stance, Stance::Dug | Stance::Digging(_))));
            if who.is_empty() {
                return self.cannot(player, "DUG IN: IT HAS TO GET UP FIRST");
            }
        }
        if who.is_empty() {
            return;
        }
        let sane = |p: &Vec2| p.is_finite();
        match want {
            Want::Move(to) | Want::Fight(to) if sane(&to) => {
                let fight = matches!(want, Want::Fight(_));
                for (i, spot) in self.spots(&who, to) {
                    self.give(i, if fight { Order::Fight(spot, to) } else { Order::Move(spot, to) }, queue);
                }
            }
            Want::Patrol(to) if sane(&to) => {
                for (i, spot) in self.spots(&who, to) {
                    let from = self.bodies[i].at;
                    self.give(i, Order::Patrol(spot, from), queue);
                }
            }
            Want::Line(a, b, fight) if sane(&a) && sane(&b) => {
                // Everyone to the place on the line that is theirs already, so nobody crosses.
                let way = (b - a).normalize_or(Vec2::X);
                let mut who = who;
                who.sort_by(|x, y| self.bodies[*x].at.dot(way).total_cmp(&self.bodies[*y].at.dot(way)).then(x.cmp(y)));
                // (Deep enough that they fit.)
                let room: f32 = who.iter().map(|i| self.bodies[*i].radius() * 2.0 + 0.1).sum();
                let ranks = (room / a.distance(b).max(1.0)).ceil().max(1.0) as usize;
                let back = Vec2::new(-way.y, way.x);
                let mean = who.iter().map(|i| self.bodies[*i].at).sum::<Vec2>() / who.len() as f32;
                let back = if (mean - a).dot(back) < 0.0 { -back } else { back };
                // The short-armed stand in front.
                let files = who.len().div_ceil(ranks);
                for (f, file) in who.chunks_mut(ranks).enumerate() {
                    file.sort_by(|x, y| self.bodies[*x].kind.def().reach().total_cmp(&self.bodies[*y].kind.def().reach()).then(x.cmp(y)));
                    let mut deep = 0.0;
                    for i in file.iter() {
                        let k = if files > 1 { f as f32 / (files - 1) as f32 } else { 0.5 };
                        let spot = a.lerp(b, k) + back * deep;
                        deep += self.bodies[*i].radius() * 2.0 + 0.2;
                        let spot = if self.bodies[*i].flies() { spot } else { self.paths.0.nearest(spot) };
                        self.give(*i, if fight { Order::Fight(spot, spot) } else { Order::Move(spot, spot) }, queue);
                    }
                }
            }
            Want::Hold => who.iter().for_each(|i| self.give(*i, Order::Hold, queue)),
            Want::Stop => {
                for i in who {
                    self.bodies[i].orders.clear();
                    (self.bodies[i].target, self.bodies[i].post) = (0, self.bodies[i].at);
                }
            }
            Want::Strike(id) | Want::Smart(id) => {
                let id = self.tap_on(player, id);
                let bare = self.get(id).is_some_and(|t| t.kind == Kind::Vent && t.amount > 0 && !self.bodies.iter().any(|b| b.kind.is_tap() && b.at == t.at));
                if bare && who.iter().any(|i| self.bodies[*i].kind.is_worker()) {
                    self.cannot(player, "BUILD ON THE VENT FIRST, THEN SEND THREE WORKERS");
                }
                let Some(t) = self.get(id).filter(|t| t.alive()).cloned() else { return };
                let foe = self.hostile(player, t.owner) && t.owner != NOBODY;
                if foe && !self.sees(self.team(player), &t) {
                    return;
                }
                for i in who {
                    let b = &self.bodies[i];
                    let people = b.kind.def().people;
                    // A transport that is sent to somebody of ours on foot takes them aboard.
                    if b.kind == Kind::Skyhook && matches!(want, Want::Smart(_)) && t.owner == b.owner && t.kind.is_unit() && !t.flies() && !t.dug() {
                        let hook = b.id;
                        self.give(i, Order::Follow(id), queue);
                        if let Some(n) = self.place(id).filter(|_| !queue) {
                            self.give(n, Order::Board(hook), false);
                        }
                        continue;
                    }
                    let order = if t.id == b.id {
                        continue;
                    } else if foe || matches!(want, Want::Strike(_)) && t.owner != NOBODY {
                        // (Whoever has nothing that reaches them goes along with the others.)
                        if b.kind.def().arms.iter().any(|a| if t.flies() { a.air } else { a.ground }) { Order::Strike(id) } else { Order::Follow(id) }
                    } else if b.kind.is_worker() && (t.kind == Kind::Ore || t.kind.is_tap() && t.owner == b.owner && t.done()) {
                        Order::Gather(id)
                    } else if b.kind.is_worker() && b.load > 0 && t.kind.is_hq() && t.owner == b.owner && t.done() {
                        let next = self.next_ore(t.at, 0);
                        Order::Gather(next.unwrap_or(0))
                    } else if b.kind == Kind::Rivet && (t.kind == Kind::Wreck || t.tags() & (tag::MECH | tag::BUILDING) != 0 && t.kind.def().people == People::Anvil && (!t.done() || t.hp < self.full(t.kind))) {
                        Order::Help(id)
                    } else if t.kind == Kind::Skyhook && t.owner == b.owner && !b.flies() && people != People::Wild && !b.walks() {
                        Order::Board(id)
                    } else if t.owner == NOBODY || t.kind.is_building() {
                        Order::Move(self.paths.0.nearest(t.at), t.at)
                    } else {
                        Order::Follow(id)
                    };
                    self.give(i, order, queue);
                }
            }
            _ => {}
        }
    }

    /// Where each of a group ends up around a place: as they stand now if they stand together,
    /// packed close if they come from all over or are told to where they already are.
    fn spots(&self, who: &[usize], to: Vec2) -> Vec<(usize, Vec2)> {
        let n = who.len() as f32;
        let mean = who.iter().map(|i| self.bodies[*i].at).sum::<Vec2>() / n;
        let wide = who.iter().map(|i| self.bodies[*i].radius()).sum::<f32>() / n;
        let spread = n.sqrt() * wide * 2.6 + 1.5;
        let far = who.iter().map(|i| self.bodies[*i].at.distance(mean)).fold(0.0, f32::max);
        let put = |i: usize, p: Vec2| (i, if self.bodies[i].flies() { p.clamp(Vec2::ONE, Vec2::new(self.lay.wide as f32, self.lay.tall as f32) - 1.0) } else { self.paths.0.nearest(p) });
        if who.len() == 1 {
            return vec![put(who[0], to)];
        }
        if far < spread && mean.distance(to) > far {
            return who.iter().map(|i| put(*i, to + self.bodies[*i].at - mean)).collect();
        }
        // A honeycomb, filled from the middle by those who are nearest.
        let mut who = who.to_vec();
        who.sort_by(|a, b| self.bodies[*a].at.distance_squared(to).total_cmp(&self.bodies[*b].at.distance_squared(to)).then(a.cmp(b)));
        let (step, tall) = (wide * 2.15, 0.866);
        let mut cells: Vec<Vec2> = Vec::new();
        let r = (n.sqrt() as i32 / 2 + 2).min(24);
        for y in -r..=r {
            for x in -r..=r {
                let c = Vec2::new(x as f32 + if y & 1 == 0 { 0.0 } else { 0.5 }, y as f32 * tall) * step;
                cells.push(c);
            }
        }
        cells.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()).then(a.x.total_cmp(&b.x)).then(a.y.total_cmp(&b.y)));
        who.iter().zip(cells).map(|(i, c)| put(*i, to + c)).collect()
    }

    fn send_builder(&mut self, player: u8, units: &[u32], kind: Kind, at: Spot, queue: bool) {
        if !kind.is_building() {
            return;
        }
        if kind.def().people == People::Gale {
            return self.let_down(player, units, kind, at);
        }
        let mut who: Vec<usize> = self.mine_of(player, units).into_iter().filter(|i| self.bodies[*i].kind.is_worker() && self.bodies[*i].kind.def().people == kind.def().people).collect();
        let owner = who.first().map_or(player, |i| self.bodies[*i].owner);
        who.retain(|i| self.bodies[*i].owner == owner);
        if !self.open_to(owner, kind) {
            return self.cannot(player, "SOMETHING ELSE IS NEEDED FIRST");
        }
        if let Some(why) = self.obstacle(owner, kind, at) {
            return self.cannot(player, why);
        }
        // (Sent off all the same: until the builder is there, or a little later, there may be enough.)
        if !self.can_pay(owner, self.cost(kind)) && !queue {
            let why = if self.players[owner as usize].ore < self.cost(kind).0 { "NOT ENOUGH ORE YET: IT WAITS THERE" } else { "NOT ENOUGH FLUX YET: IT WAITS THERE" };
            self.cannot(player, why);
        }
        let place = heart(at, kind.def().size);
        // Whoever is nearest, and rather someone who is not already building.
        let busy = |b: &Body| b.orders.iter().filter(|o| matches!(o, Order::Build(..))).count() as f32;
        let Some(i) = who.into_iter().min_by(|a, b| {
            let far = |i: usize| self.bodies[i].at.distance(place) + busy(&self.bodies[i]) * 30.0;
            far(*a).total_cmp(&far(*b)).then(a.cmp(b))
        }) else { return };
        let was = self.bodies[i].orders.iter().find(|o| matches!(o, Order::Gather(_))).cloned();
        let more = queue && !matches!(self.bodies[i].orders.front(), Some(Order::Gather(_)));
        self.give(i, Order::Build(kind, at), more);
        // Back to the ore when it is done.
        if let Some(gather) = was {
            self.bodies[i].orders.push_back(gather);
        }
    }

    /// The Gale's houses come from above: whoever asked goes on with what they were doing.
    fn let_down(&mut self, player: u8, units: &[u32], kind: Kind, at: Spot) {
        let asks = |b: &Body| self.commands(player, b.owner) && b.alive() && b.done() && b.kind.def().people == People::Gale && (b.kind.is_worker() || b.kind.is_hq() || b.kind.is_feeder());
        let Some(owner) = units.iter().take(400).filter_map(|id| self.get(*id)).find(|b| asks(b)).map(|b| b.owner) else { return };
        if !self.open_to(owner, kind) {
            return self.cannot(player, "SOMETHING ELSE IS NEEDED FIRST");
        }
        if let Some(why) = self.hindrance(owner, kind, at, true) {
            return self.cannot(player, why);
        }
        if self.pay(owner, self.cost(kind)) {
            self.found(owner, kind, at);
        }
    }

    fn make(&mut self, player: u8, from: &[u32], kind: Kind) {
        let mut makers: Vec<usize> = from.iter().take(200).filter_map(|id| self.place(*id)).filter(|i| self.commands(player, self.bodies[*i].owner) && self.bodies[*i].alive() && self.bodies[*i].done() && self.bodies[*i].kind.def().makes.contains(&kind)).collect();
        // (Named twice, one skitter would become two poppers.)
        makers.sort_unstable();
        makers.dedup();
        let Some(first) = makers.first() else { return };
        let owner = self.bodies[*first].owner;
        // (Friends who share may be chosen together with one's own: each pays only for their own.)
        makers.retain(|i| self.bodies[*i].owner == owner);
        if !self.open_to(owner, kind) {
            return self.cannot(player, "SOMETHING ELSE IS NEEDED FIRST");
        }
        let maker = self.bodies[makers[0]].kind;
        makers.retain(|i| self.bodies[*i].kind == maker);
        if maker == Kind::Gate {
            return self.cannot(player, "CHOOSE WHERE TO PROJECT IT");
        }
        let cost = self.cost(kind);
        let job = Job { task: Task::Make(kind), left: ticks(kind.def().seconds) as f32, all: ticks(kind.def().seconds) as f32, on: false };
        let room = |w: &Self| {
            let p = &w.players[owner as usize];
            p.used + kind.def().supply as u32 * kind.def().brood as u32 <= p.room.min(CROWD)
        };
        if maker == Kind::Hive {
            if !room(self) {
                return self.cannot(player, "MORE ROOM IS NEEDED: GROW A SPORECAP");
            }
            let Some(i) = makers.into_iter().max_by_key(|i| (self.bodies[*i].eggs, u32::MAX - self.bodies[*i].id)).filter(|i| self.bodies[*i].eggs > 0) else {
                return self.cannot(player, "NO EGGS LEFT IN THIS HIVE");
            };
            if !self.pay(owner, cost) {
                return;
            }
            self.bodies[i].eggs -= 1;
            let (at, rally, n) = (self.bodies[i].at, self.bodies[i].rally.clone(), self.bodies[i].id + self.next);
            // In rows on the side away from the ore.
            let place = at + Vec2::new((n % 7) as f32 * 0.8 - 2.4, 3.1 + (n / 7 % 3) as f32 * 0.7);
            let place = self.paths.0.nearest(place);
            let egg = self.add(Kind::Egg, owner, place);
            (egg.queue, egg.rally) = (vec![Job { on: true, ..job }], rally);
            self.players[owner as usize].used += kind.def().supply as u32 * kind.def().brood as u32;
            return;
        }
        if maker.is_unit() {
            // It grows into something else, right where it is. Each of them, as long as it can be paid.
            for i in makers {
                let more = (kind.def().supply as u32).saturating_sub(maker.def().supply as u32);
                let p = &self.players[owner as usize];
                if p.used + more > p.room.min(CROWD) {
                    return self.cannot(player, "MORE ROOM IS NEEDED: GROW A SPORECAP");
                }
                if self.bodies[i].stance != Stance::Up {
                    continue;
                }
                if !self.pay(owner, cost) {
                    return;
                }
                let (at, whole) = (self.bodies[i].at, self.bodies[i].hp / self.full(maker));
                (self.bodies[i].hp, self.bodies[i].ends) = (0.0, 1);
                let egg = self.add(Kind::Egg, owner, at);
                // (How whole it was, for the case that it is given up: an egg is no healer.)
                (egg.queue, egg.energy) = (vec![Job { on: true, ..job.clone() }], whole);
                self.players[owner as usize].used += more;
            }
            return;
        }
        let Some(i) = makers.into_iter().filter(|i| self.bodies[*i].queue.len() < LINE && !self.bodies[*i].walks()).min_by_key(|i| (!self.works(&self.bodies[*i]), self.bodies[*i].queue.len(), self.bodies[*i].id)) else {
            return self.cannot(player, "NOTHING CAN TAKE ANOTHER ORDER");
        };
        if self.pay(owner, cost) {
            self.bodies[i].queue.push(job);
        }
    }

    fn learn(&mut self, player: u8, from: &[u32], study: Study) {
        let Some(i) = from.iter().take(200).filter_map(|id| self.place(*id)).filter(|i| self.commands(player, self.bodies[*i].owner) && self.bodies[*i].alive() && self.bodies[*i].done() && self.bodies[*i].kind.def().studies.contains(&study)).min_by_key(|i| self.bodies[*i].queue.len()) else { return };
        let owner = self.bodies[i].owner;
        if self.bodies.iter().any(|b| b.owner == owner && b.queue.iter().any(|j| j.task == Task::Learn(study))) {
            return self.cannot(player, "ALREADY BEING LEARNED");
        }
        if self.players[owner as usize].level(study) >= study.def().levels {
            return self.cannot(player, "NOTHING MORE TO LEARN THERE");
        }
        if study.def().needs.is_some_and(|k| !self.has(owner, k)) {
            return self.cannot(player, "SOMETHING ELSE IS NEEDED FIRST");
        }
        if self.bodies[i].queue.len() >= LINE {
            return self.cannot(player, "NOTHING CAN TAKE ANOTHER ORDER");
        }
        let (ore, flux, seconds) = self.cost_of(owner, study);
        if self.pay(owner, (ore, flux)) {
            let all = ticks(seconds) as f32;
            self.bodies[i].queue.push(Job { task: Task::Learn(study), left: all, all, on: false });
        }
    }

    /// Whether a unit can be projected there: near a node, on free ground, in sight.
    pub fn can_project(&self, player: u8, kind: Kind, at: Vec2) -> Option<&'static str> {
        if !self.powered(player, at) {
            Some("ONLY NEAR A NODE")
        } else if self.seen_at(self.team(player), at) < 2 {
            Some("NOBODY SEES THAT PLACE")
        } else if !self.paths.0.free_at(at) {
            Some("SOMETHING IS IN THE WAY")
        } else if self.bodies.iter().any(|b| !b.solid() && !b.flies() && b.kind != Kind::Wreck && self.sees(self.team(player), b) && b.at.distance(at) < b.radius() + kind.def().radius - 0.15) {
            Some("SOMEONE STANDS THERE")
        } else {
            None
        }
    }

    fn project(&mut self, player: u8, kind: Kind, at: Vec2) {
        if !at.is_finite() || !Kind::Gate.def().makes.contains(&kind) {
            return;
        }
        if !self.open_to(player, kind) {
            return self.cannot(player, "SOMETHING ELSE IS NEEDED FIRST");
        }
        if let Some(why) = self.can_project(player, kind, at) {
            return self.cannot(player, why);
        }
        let Some(i) = self.bodies.iter().position(|b| b.owner == player && b.alive() && b.kind == Kind::Gate && b.rest == 0 && self.works(b)) else {
            return self.cannot(player, "NO GATE IS READY");
        };
        let p = &self.players[player as usize];
        if p.used + kind.def().supply as u32 > p.room.min(CROWD) {
            return self.cannot(player, "MORE ROOM IS NEEDED: PLACE A NODE");
        }
        if !self.pay(player, self.cost(kind)) {
            return;
        }
        self.bodies[i].rest = ticks(kind.def().seconds) as u16;
        self.bodies[i].egg = self.bodies[i].rest;
        self.players[player as usize].used += kind.def().supply as u32;
        let full = kind.def().shield;
        let b = self.add(kind, player, at);
        (b.built, b.shield) = (0.0, full);
        self.events.push(Event::Used { skill: Skill::Blink, owner: player, from: at, to: at });
    }

    fn cancel(&mut self, player: u8, id: u32, job: Option<u8>) {
        // (What fell or was given up in this same step is still in the list, but pays nothing back.)
        let Some(i) = self.place(id).filter(|i| self.bodies[*i].alive() && self.commands(player, self.bodies[*i].owner)) else { return };
        let (owner, kind) = (self.bodies[i].owner, self.bodies[i].kind);
        // (Whoever fell is not sold: getting up again was not paid for.)
        if kind == Kind::Cinder {
            return;
        }
        if kind == Kind::Egg {
            (self.bodies[i].hp, self.bodies[i].ends) = (0.0, 1);
            if let Some(Job { task: Task::Make(k), .. }) = self.bodies[i].queue.first() {
                let k = *k;
                self.refund(owner, self.cost(k), 0.75);
                // Whoever was growing into something else is itself again.
                if let Some(was) = crate::data::made_by(k).filter(|m| m.is_unit()) {
                    let (at, whole) = (self.bodies[i].at, self.bodies[i].energy);
                    let hp = (self.full(was) * whole).max(1.0);
                    self.add(was, owner, at).hp = hp;
                }
            }
        } else if let Some(n) = job {
            if (n as usize) < self.bodies[i].queue.len() {
                let j = self.bodies[i].queue.remove(n as usize);
                let cost = match j.task {
                    Task::Make(k) => self.cost(k),
                    Task::Learn(s) => {
                        let c = self.cost_of(owner, s);
                        (c.0, c.1)
                    }
                };
                self.refund(owner, cost, 1.0);
            }
        } else if kind.is_building() && !self.bodies[i].done() {
            self.refund(owner, self.cost(kind), 0.75);
            let (inside, at) = (std::mem::take(&mut self.bodies[i].cargo), self.bodies[i].at);
            // (Without a wreck: three quarters back and a third out of the scrap would be a business.)
            (self.bodies[i].hp, self.bodies[i].ends) = (0.0, 1);
            let b = &self.bodies[i];
            let seen = (0..WILD).filter(|t| self.sees(*t, b)).fold(0u8, |m, t| m | 1 << t);
            self.events.push(Event::Died { kind, at: b.at, face: b.face, owner, seen });
            self.unload(inside, at, true);
        }
    }

    fn cast(&mut self, player: u8, units: &[u32], skill: Skill, at: Vec2, who: u32, queue: bool) {
        if !at.is_finite() {
            return;
        }
        let d = skill.def();
        let mut able: Vec<usize> = units.iter().take(400).filter_map(|id| self.place(*id)).filter(|i| {
            let b = &self.bodies[*i];
            self.commands(player, b.owner) && b.alive() && b.done() && b.kind.def().skills.contains(&skill)
        }).collect();
        able.sort_unstable();
        able.dedup();
        let Some(first) = able.first().copied() else { return };
        let owner = self.bodies[first].owner;
        // (What a friend has learned does not help one's own.)
        able.retain(|i| self.bodies[*i].owner == owner);
        if skill == Skill::Dig {
            // (Nor what one kind can by nature the others beside it.)
            able.retain(|i| self.may_dig(owner, self.bodies[*i].kind));
        }
        if able.is_empty() || d.needs.is_some_and(|s| !self.players[owner as usize].knows(s)) {
            return self.cannot(player, "THIS HAS TO BE LEARNED FIRST");
        }
        let ready = |b: &Body| b.energy >= d.energy && b.rest == 0;
        // (Nobody can point at what they do not see.)
        let who = if self.get(who).is_some_and(|t| self.sees(self.team(player), t)) { who } else { 0 };
        match skill {
            Skill::Redline => {
                for i in able {
                    let b = &mut self.bodies[i];
                    if b.hp > 11.0 && b.rest == 0 {
                        b.hp -= 10.0;
                        (b.haste, b.rest) = (ticks(8.0) as u16, ticks(d.rest) as u16);
                        let (at, owner) = (b.at, b.owner);
                        self.events.push(Event::Used { skill, owner, from: at, to: at });
                    }
                }
            }
            Skill::Dig => {
                // All of them the same way, whichever most are not yet.
                let down = able.iter().any(|i| self.bodies[*i].stance == Stance::Up);
                for i in able {
                    let (down_in, up_in) = self.digs_in(owner, self.bodies[i].kind);
                    let b = &mut self.bodies[i];
                    if down && b.stance == Stance::Up {
                        b.stance = Stance::Digging(down_in);
                        b.orders.clear();
                    } else if !down && b.stance == Stance::Dug {
                        b.stance = Stance::Rising(up_in);
                    } else {
                        continue;
                    }
                    let at = b.at;
                    self.events.push(Event::Dug(at, down));
                }
            }
            Skill::Detonate => able.into_iter().for_each(|i| self.bodies[i].orders = VecDeque::from([Order::Cast(skill, self.bodies[i].at, 0)])),
            Skill::Surge | Skill::Overdrive | Skill::Barter | Skill::Tithe => {
                let Some(i) = able.iter().copied().filter(|i| ready(&self.bodies[*i])).find(|i| skill != Skill::Surge || self.bodies[*i].eggs < EGGS_MOST) else {
                    let full = able.iter().any(|i| ready(&self.bodies[*i]));
                    return self.cannot(player, if full { "THIS HIVE IS FULL OF EGGS" } else { "NOT ENOUGH ENERGY" });
                };
                self.bodies[i].energy -= d.energy;
                let at = self.bodies[i].at;
                if skill == Skill::Surge {
                    self.bodies[i].eggs = (self.bodies[i].eggs + 3).min(EGGS_MOST);
                } else {
                    let p = &mut self.players[owner as usize];
                    match skill {
                        Skill::Tithe => {
                            p.ore += TITHE_ORE + TITHE_EACH * p.fallen.min(TITHE_MOST) as u32;
                            p.fallen = 0;
                        }
                        Skill::Barter if p.ore.max(p.flux) < BARTER_GIVES => {
                            self.bodies[i].energy += d.energy;
                            return self.cannot(player, "NOTHING TO TRADE WITH");
                        }
                        Skill::Barter if p.ore >= p.flux => (p.ore, p.flux) = (p.ore - BARTER_GIVES, p.flux + BARTER_FLUX),
                        Skill::Barter => (p.ore, p.flux) = (p.ore + BARTER_ORE, p.flux - BARTER_GIVES),
                        _ => p.ore += CRATE_ORE,
                    }
                    self.events.push(Event::Crate(at));
                }
                self.events.push(Event::Used { skill, owner, from: at, to: at });
            }
            Skill::Uproot => {
                for i in able {
                    if self.bodies[i].stance == Stance::Up && self.bodies[i].queue.is_empty() {
                        let (from, size) = (self.bodies[i].from(), self.bodies[i].size());
                        self.paths.0.hold(from, size, false);
                        self.bodies[i].stance = Stance::Walking;
                        self.bodies[i].orders.clear();
                    } else if !self.bodies[i].queue.is_empty() {
                        self.cannot(player, "IT IS STILL WORKING");
                    }
                }
            }
            Skill::Settle => {
                let i = able[0];
                if self.bodies[i].walks() {
                    self.give(i, Order::Cast(skill, at, 0), queue);
                }
            }
            Skill::Quicken => {
                let Some(i) = able.into_iter().find(|i| ready(&self.bodies[*i])) else { return self.cannot(player, "NOT ENOUGH ENERGY") };
                let Some(t) = self.place(who).filter(|t| self.bodies[*t].owner == owner && self.bodies[*t].kind.is_building() && self.bodies[*t].done()) else { return self.cannot(player, "CHOOSE ONE OF YOUR BUILDINGS") };
                if self.bodies[t].haste > ticks(QUICK_ENOUGH) as u16 {
                    return self.cannot(player, "IT IS QUICK ALREADY");
                }
                self.bodies[i].energy -= d.energy;
                self.bodies[t].haste = ticks(20.0) as u16;
                let (from, to) = (self.bodies[i].at, self.bodies[t].at);
                self.events.push(Event::Used { skill, owner, from, to });
            }
            Skill::Unload => able.into_iter().for_each(|i| self.give(i, Order::Cast(skill, at, 0), queue)),
            Skill::Load => {
                let i = able[0];
                if let Some(t) = self.place(who).filter(|t| self.bodies[*t].owner == owner && self.bodies[*t].kind.is_unit() && !self.bodies[*t].flies()) {
                    let hook = self.bodies[i].id;
                    self.give(t, Order::Board(hook), false);
                    self.give(i, Order::Follow(who), queue);
                }
            }
            Skill::Blink => {
                let ready: Vec<usize> = able.into_iter().filter(|i| ready(&self.bodies[*i])).collect();
                for (i, spot) in self.spots(&ready, at) {
                    if queue {
                        self.give(i, Order::Cast(skill, spot, 0), true);
                    } else {
                        // At once, and then on with whatever it was doing. (The last word counts.)
                        self.bodies[i].orders.retain(|o| !matches!(o, Order::Cast(s, ..) if *s == skill));
                        self.bodies[i].orders.push_front(Order::Cast(skill, spot, 0));
                    }
                }
            }
            Skill::Gust => {
                for i in able.into_iter().filter(|i| ready(&self.bodies[*i])).take(1).collect::<Vec<_>>() {
                    self.bodies[i].energy -= d.energy;
                    self.bodies[i].rest = ticks(d.rest) as u16;
                    let at = self.bodies[i].at;
                    self.gust(at, owner);
                    self.events.push(Event::Used { skill, owner, from: at, to: at });
                }
            }
            Skill::Hook | Skill::Bind | Skill::Trade if self.get(who).is_none_or(|t| !self.can_seize(owner, skill, t)) => self.cannot(player, "NOT ON THAT ONE"),
            Skill::Mend if !self.get(who).is_some_and(|t| self.can_graft(owner, t)) => self.cannot(player, "ONLY ON A HURT, LIVING FRIEND"),
            // One of them does it: the nearest that can.
            Skill::Barrier | Skill::Storm | Skill::Mend | Skill::Brood | Skill::Snare | Skill::Hook | Skill::Mist | Skill::Squall | Skill::Echoes | Skill::Bind | Skill::Trade => {
                let to = self.get(who).map_or(at, |t| t.at);
                let waits = |b: &Body| b.orders.iter().any(|o| matches!(o, Order::Cast(s, ..) if *s == skill));
                let best = able.into_iter().filter(|i| ready(&self.bodies[*i]) && (queue || !waits(&self.bodies[*i]))).min_by(|a, b| self.bodies[*a].at.distance_squared(to).total_cmp(&self.bodies[*b].at.distance_squared(to)).then(a.cmp(b)));
                match best {
                    Some(i) if queue => self.give(i, Order::Cast(skill, at, who), true),
                    Some(i) => self.bodies[i].orders.push_front(Order::Cast(skill, at, who)),
                    None => self.cannot(player, "NOT ENOUGH ENERGY"),
                }
            }
        }
    }

    /// Whether somebody can be pulled away, tied to another, or traded places with.
    pub fn can_seize(&self, owner: u8, skill: Skill, t: &Body) -> bool {
        let foe = self.hostile(owner, t.owner);
        let small = t.tags() & tag::HUGE == 0;
        t.alive() && t.done() && t.kind.is_unit() && !t.dug() && match skill {
            Skill::Bind => foe,
            Skill::Hook => foe && small,
            _ => small && t.owner != NOBODY && (foe || t.owner == owner),
        }
    }

    /// Everyone of theirs near a place is thrown back from it.
    fn gust(&mut self, at: Vec2, owner: u8) {
        const REACH: f32 = 5.0;
        const FAR: f32 = 3.0;
        let who: Vec<usize> = (0..self.bodies.len()).filter(|i| {
            let b = &self.bodies[*i];
            b.alive() && self.hostile(owner, b.owner) && b.kind.is_unit() && b.at.distance(at) < REACH + b.radius()
        }).collect();
        for i in who {
            self.throw(i, at, FAR);
        }
    }

    /// Throws someone away from a place, as far as there is ground. Not the huge, nor who is dug in.
    fn throw(&mut self, i: usize, from: Vec2, far: f32) {
        let b = &self.bodies[i];
        if b.solid() || b.dug() || b.kind.is_pod() || b.tags() & tag::HUGE != 0 || b.kind.def().steady || !b.alive() {
            return;
        }
        let far = far * if b.tags() & tag::HEAVY != 0 { 0.7 } else { 1.0 };
        let way = (b.at - from).normalize_or(b.face);
        let (mut at, flies) = (b.at, b.flies());
        let (w, h) = (self.lay.wide as f32 - 0.6, self.lay.tall as f32 - 0.6);
        const STEP: f32 = 0.25;
        for _ in 0..(far / STEP) as u32 {
            let next = (at + way * STEP).clamp(Vec2::splat(0.6), Vec2::new(w, h));
            if !flies && !self.paths.0.free_at(next) {
                break;
            }
            at = next;
        }
        (self.bodies[i].at, self.bodies[i].way_until) = (at, 0);
    }

    /// Whether a nurse of this player can do something for it.
    fn can_graft(&self, owner: u8, t: &Body) -> bool {
        self.team(t.owner) == self.team(owner) && t.done() && !t.kind.is_pod() && t.tags() & tag::BIO != 0 && t.hp < self.whole(t)
    }

    /// Ticks it takes to dig in, and to get up again, however it is told to.
    fn digs_in(&self, owner: u8, kind: Kind) -> (u8, u8) {
        let quick = kind.def().people == People::Anvil && self.players.get(owner as usize).is_some_and(|p| p.knows(Study::Drives));
        let long = match kind {
            Kind::Howitzer => 2.6,
            Kind::Burr => 2.0,
            Kind::Thornback => 1.4,
            _ => 0.9,
        } * if quick { 0.5 } else { 1.0 };
        (ticks(long) as u8, ticks(long * 0.8) as u8)
    }

    pub fn may_dig(&self, owner: u8, kind: Kind) -> bool {
        !matches!(kind, Kind::Skitter | Kind::Spitter | Kind::Mantid) || self.players.get(owner as usize).is_some_and(|p| p.knows(Study::Burrow))
    }

    // ---- One step of time ------------------------------------------------------------------------

    pub fn step(&mut self, cmds: Vec<(u8, Cmd)>) {
        self.tick += 1;
        self.events.clear();
        for (player, cmd) in cmds {
            self.apply(player, cmd);
        }
        for p in 0..self.players.len() {
            if self.players[p].out || self.over.is_some() {
                continue;
            }
            if let Some(mut mind) = self.players[p].bot.take() {
                let cmds = mind.think(self, p as u8);
                self.players[p].bot = Some(mind);
                for c in cmds {
                    self.apply(p as u8, c);
                }
            }
        }
        self.census();
        let mut near = std::mem::take(&mut self.near);
        near.fill(&self.bodies, self.lay.wide, self.lay.tall);
        self.near = near;
        self.weather();
        for b in &mut self.bodies {
            (b.was, b.hands) = (b.at, 0);
        }
        self.smoulder();
        if self.tick.is_multiple_of(AURA_EVERY) {
            self.auras();
        }
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if b.kind.is_land() || !b.alive() {
                if b.kind == Kind::Wreck && b.ends <= self.tick {
                    self.bodies[i].hp = 0.0;
                }
                continue;
            }
            // Out of the list while it acts, so that it can look at everyone else.
            let stand_in = Body { id: b.id, kind: b.kind, owner: b.owner, at: b.at, was: b.was, hp: b.hp, built: b.built, stance: b.stance, ..Default::default() };
            let mut b = std::mem::replace(&mut self.bodies[i], stand_in);
            self.act(&mut b);
            self.bodies[i] = b;
        }
        self.fly();
        self.linger();
        self.reward();
        self.shove();
        self.bury();
        if self.tick.is_multiple_of(10) {
            self.grow();
        }
        if self.tick.is_multiple_of(4) {
            self.look();
        }
        if self.tick.is_multiple_of(5 * TICKS) {
            self.note();
        }
        let mut director = std::mem::take(&mut self.director);
        director.step(self);
        self.director = director;
    }

    /// Those who run gather wind; those who stand lose it again.
    fn weather(&mut self) {
        /// Ticks it takes to lose all of it.
        const CALM_TICKS: f32 = 30.0;
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if b.kind.def().wind == 0.0 || !b.alive() {
                continue;
            }
            let quick = if self.players.get(b.owner as usize).is_some_and(|p| p.knows(Study::Tailwind)) { 2.0 } else { 1.0 };
            let ran = b.at.distance(b.was) > b.kind.def().speed / TICKS as f32 * 0.6;
            let more = if ran { quick / WIND_TICKS } else { -1.0 / CALM_TICKS };
            self.bodies[i].wind = (b.wind + more).clamp(0.0, 1.0);
        }
    }

    /// Burns go on doing harm.
    fn smoulder(&mut self) {
        const EVERY: u32 = 5;
        if !self.tick.is_multiple_of(EVERY) {
            return;
        }
        for i in 0..self.bodies.len() {
            let b = &mut self.bodies[i];
            if b.burn <= 0.0 || !b.alive() {
                continue;
            }
            let all = (b.burn_rate * EVERY as f32).min(b.burn);
            b.burn -= all;
            let (shield, (owner, by)) = (b.shield, b.burn_by);
            self.wound(i, (shield - all).max(0.0), (all - shield).max(0.0), owner, by);
        }
    }

    /// What lamps, flags, mirrors and mires do for everyone near them.
    fn auras(&mut self) {
        // (A little longer than until the next look, so that it does not flicker.)
        let until = self.tick + AURA_EVERY + 2;
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            let Some((boon, reach)) = b.kind.def().aura.filter(|_| b.alive() && b.done() && !b.walks()) else { continue };
            if !self.works(b) {
                continue;
            }
            let (id, at, team) = (b.id, b.at, self.team(b.owner));
            let mut who: Vec<usize> = Vec::new();
            self.near.around(at, reach, |j| {
                let o = &self.bodies[j];
                let mate = self.team(o.owner) == team;
                if o.alive() && o.owner != NOBODY && !o.kind.is_land() && o.at.distance(at) <= reach + o.radius() && mate == (boon != Boon::Mire) && !(o.id == id && matches!(boon, Boon::Mend(_))) {
                    who.push(j);
                }
            });
            for j in who {
                let whole = self.whole(&self.bodies[j]);
                let o = &mut self.bodies[j];
                match boon {
                    Boon::Mend(much) if o.kind.is_unit() => o.hp = (o.hp + much * AURA_EVERY as f32 / TICKS as f32).min(whole).max(o.hp),
                    Boon::Haste(much) if o.kind.is_unit() => o.brisk = (much, until),
                    Boon::Guard(much) => o.guarded = (much, until),
                    Boon::Mire if o.kind.is_unit() && !o.flies() && !o.kind.def().steady => o.chill = o.chill.max(AURA_EVERY as u16 + 2),
                    _ => {}
                }
            }
        }
    }

    /// Kills are counted, and who drinks or grows by them does.
    fn reward(&mut self) {
        for (id, kills, health) in std::mem::take(&mut self.credit) {
            let Some(i) = self.place(id).filter(|i| self.bodies[*i].alive()) else { continue };
            let before = self.whole(&self.bodies[i]);
            self.bodies[i].kills = self.bodies[i].kills.saturating_add(kills);
            let whole = self.whole(&self.bodies[i]);
            let b = &mut self.bodies[i];
            b.hp = (b.hp + health + (whole - before)).min(whole);
        }
        for (owner, at) in std::mem::take(&mut self.called) {
            let ends = self.tick + ticks(ECHO_SECONDS);
            let spot = self.paths.0.nearest(at);
            self.add(Kind::Echo, owner, spot).ends = ends;
        }
    }

    /// Who has how much room, and where the nodes are.
    fn census(&mut self) {
        let mut sums = vec![(0u32, 0u32); self.players.len()];
        self.nodes.clear();
        for b in &self.bodies {
            let Some(s) = sums.get_mut(b.owner as usize) else { continue };
            if !b.alive() {
                continue;
            }
            let d = b.kind.def();
            s.0 += d.supply as u32 + b.cargo.iter().map(|c| c.kind.def().supply as u32).sum::<u32>();
            for j in b.queue.iter().filter(|j| j.on) {
                if let Task::Make(k) = j.task {
                    s.0 += k.def().supply as u32 * k.def().brood as u32;
                }
            }
            if b.done() {
                s.1 += d.feeds as u32;
                if b.kind == Kind::Node {
                    self.nodes.push((b.owner, b.at));
                }
            }
        }
        for (p, (used, room)) in self.players.iter_mut().zip(sums) {
            (p.used, p.room) = (used, room.min(CROWD));
        }
    }

    fn act(&mut self, b: &mut Body) {
        let d = b.kind.def();
        if b.ends > 0 && b.ends <= self.tick {
            b.hp = 0.0;
            return;
        }
        let [first, second] = &mut b.cool;
        for c in [first, second, &mut b.rest, &mut b.haste, &mut b.slow, &mut b.chill] {
            *c = c.saturating_sub(1);
        }
        b.dash = b.dash.saturating_sub(1);
        // (A gate has no jobs that could go quicker: it rests less.)
        if b.kind == Kind::Gate && b.haste > 0 && self.tick.is_multiple_of(2) {
            b.rest = b.rest.saturating_sub(1);
            // (Guns are loaded on board too.)
            for c in &mut b.cargo {
                c.rest = c.rest.saturating_sub(1);
                c.cool.iter_mut().for_each(|k| *k = k.saturating_sub(1));
            }
        }
        if !b.done() {
            self.come_to_be(b);
            return;
        }
        // What comes back by itself.
        let calm = (self.tick - b.hurt.min(self.tick)) as f32 / TICKS as f32;
        if d.energy > 0.0 {
            b.energy = (b.energy + ENERGY_SPEED / TICKS as f32).min(d.energy);
        }
        let full = self.whole(b);
        if b.shield < d.shield {
            let quick = self.players.get(b.owner as usize).is_some_and(|p| p.knows(Study::Resonance));
            if calm > if quick { SHIELD_WAIT * 0.5 } else { SHIELD_WAIT } {
                b.shield = (b.shield + SHIELD_SPEED / TICKS as f32).min(d.shield);
            }
        }
        if b.hp < full {
            let p = self.players.get(b.owner as usize);
            let mend = match d.people {
                People::Bloom if b.buried() => 5.0,
                People::Bloom if self.growth[self.lay.tile(b.at)] > 0 => 1.1,
                People::Bloom => 0.4,
                People::Anvil if d.size == 0 && calm > 6.0 && p.is_some_and(|p| p.knows(Study::Tending)) => 1.6,
                _ => 0.0,
            };
            b.hp = (b.hp + mend / TICKS as f32).min(full);
        }
        match b.stance {
            Stance::Digging(n) => {
                b.stance = if n == 0 { Stance::Dug } else { Stance::Digging(n - 1) };
                return;
            }
            Stance::Rising(n) => {
                b.stance = if n == 0 { Stance::Up } else { Stance::Rising(n - 1) };
                return;
            }
            _ => {}
        }
        if b.kind == Kind::Hive && b.eggs < EGGS {
            b.egg += 1;
            if b.egg as f32 >= EGG_SECONDS * TICKS as f32 {
                (b.egg, b.eggs) = (0, b.eggs + 1);
            }
        }
        if !b.queue.is_empty() {
            self.work(b);
            if !b.alive() {
                return;
            }
        }
        if b.kind == Kind::Fieldhand && b.energy >= 1.0 {
            self.tend(b);
        }
        if d.size > 0 && !b.walks() {
            if d.armed() && self.works(b) {
                self.guard(b, 0.0, false);
            }
            return;
        }
        if !b.kind.is_pod() {
            self.obey(b);
        }
    }

    /// Being built, grown or projected.
    fn come_to_be(&mut self, b: &mut Body) {
        let d = b.kind.def();
        let seconds = if d.size == 0 { PROJECT_SECONDS } else { d.seconds };
        // Anvil's buildings wait for hands (which put their work in themselves).
        if d.people != People::Anvil || d.size == 0 {
            self.build_up(b, 1.0 / (seconds * TICKS as f32));
        } else if b.hands == 0 && b.built <= 0.0 {
            b.built = 1e-4;
        }
    }

    fn build_up(&mut self, b: &mut Body, part: f32) {
        let d = b.kind.def();
        b.built += part;
        if d.size > 0 {
            b.hp = (b.hp + self.full(b.kind) * 0.9 * part).min(self.full(b.kind));
            b.shield = (b.shield + d.shield * 0.9 * part).min(d.shield);
        }
        if b.built >= 1.0 {
            b.built = 1.0;
            b.post = b.at;
            if d.size > 0 {
                self.events.push(Event::Built { kind: b.kind, owner: b.owner, at: b.at });
                if b.kind == Kind::Hive {
                    b.eggs = 1;
                }
                // Whoever went down with the first stone comes up again.
                let inside = std::mem::take(&mut b.cargo);
                let door = self.door(b);
                let ore = if b.kind.is_tap() { Some(b.id) } else { self.next_ore(b.at, 0) };
                for mut c in inside {
                    if c.orders.is_empty() {
                        c.orders.extend(ore.map(Order::Gather));
                    }
                    self.unload(vec![c], door, true);
                }
            } else {
                self.events.push(Event::Born { id: b.id, kind: b.kind, owner: b.owner, at: b.at });
                self.players[b.owner as usize].tale.made += 1;
            }
        }
    }

    /// The first job of a building or an egg.
    fn work(&mut self, b: &mut Body) {
        if !b.kind.is_pod() && !self.works(b) || b.walks() {
            return;
        }
        let owner = b.owner as usize;
        if !b.queue[0].on {
            if let Task::Make(k) = b.queue[0].task {
                let need = k.def().supply as u32 * k.def().brood as u32;
                let p = &mut self.players[owner];
                if p.used + need > p.room.min(CROWD) {
                    if self.tick.is_multiple_of(10 * TICKS) {
                        self.cannot(b.owner, "MORE ROOM IS NEEDED");
                    }
                    return;
                }
                p.used += need;
            }
            b.queue[0].on = true;
        }
        b.queue[0].left -= if b.haste > 0 { 1.5 } else { 1.0 };
        if b.queue[0].left > 0.0 {
            return;
        }
        let job = b.queue.remove(0);
        match job.task {
            Task::Learn(s) => {
                self.players[owner].studies[s as usize] += 1;
                let level = self.players[owner].studies[s as usize];
                self.events.push(Event::Learned { player: b.owner, study: s, level });
            }
            Task::Make(k) => {
                let egg = b.kind.is_pod();
                let cinder = b.kind == Kind::Cinder;
                for n in 0..k.def().brood {
                    let at = if egg { b.at + Vec2::new(n as f32 * 0.4 - 0.2 * (k.def().brood - 1) as f32, 0.0) } else { self.door(b) };
                    let at = if k.def().flies() { at } else { self.paths.0.nearest(at) };
                    let mut orders = VecDeque::new();
                    for &(to, on) in &b.rally {
                        let ore = self.get(on).filter(|t| t.kind == Kind::Ore || t.kind.is_tap()).map(|t| t.id);
                        // (That rock is used up: then the next one beside it.)
                        let ore = ore.or_else(|| if k.is_worker() && on != 0 && self.get(on).is_none() { self.next_ore(to, 0) } else { None });
                        orders.push_back(match ore {
                            Some(id) if k.is_worker() => Order::Gather(id),
                            _ if k.def().flies() => Order::Move(to, to),
                            _ if cinder => Order::Fight(self.paths.0.nearest(to), to),
                            _ => Order::Move(self.paths.0.nearest(to), to),
                        });
                    }
                    if b.rally.is_empty() && k.is_worker() && let Some(id) = self.next_ore(b.at, 0) {
                        orders.push_back(Order::Gather(id));
                    }
                    let (id, face) = {
                        let u = self.add(k, b.owner, at);
                        u.orders = orders;
                        u.face = (at - b.at).normalize_or(if cinder { b.face } else { Vec2::Y });
                        if cinder {
                            (u.hp, u.risen, u.kills) = (u.hp * RISEN_WHOLE, true, b.kills);
                        }
                        (u.id, u.at)
                    };
                    if cinder {
                        self.events.push(Event::Rose { id, at: face });
                        continue;
                    }
                    self.events.push(Event::Born { id, kind: k, owner: b.owner, at: face });
                    self.players[owner].tale.made += 1;
                }
                if egg {
                    (b.hp, b.ends) = (0.0, 1);
                }
            }
        }
    }

    /// Where someone comes out of a building: on the side they are going to.
    fn door(&self, b: &Body) -> Vec2 {
        let to = b.rally.last().map_or(b.at + Vec2::new(0.0, 9.0), |r| r.0);
        let half = b.size() as f32 * 0.5 + 0.5;
        let way = to - b.at;
        let k = half / way.x.abs().max(way.y.abs()).max(0.01);
        b.at + way * k
    }

    /// The nearest ore to a place that not too many are at; `not` is the one just left.
    pub fn next_ore(&self, at: Vec2, not: u32) -> Option<u32> {
        let mut best: Option<(f32, u32)> = None;
        for o in self.bodies.iter().filter(|o| o.kind == Kind::Ore && o.amount > 0) {
            let far = o.at.distance(at);
            if far > 16.0 || o.id == not {
                continue;
            }
            let taken = o.claim.0 != 0 && o.claim.1 + 3 >= self.tick;
            let score = far + if taken { 5.0 } else { 0.0 };
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, o.id));
            }
        }
        best.map(|b| b.1)
    }

    /// Mends the machine nearby that needs it most.
    fn tend(&mut self, b: &mut Body) {
        let mut best: Option<(f32, usize)> = None;
        self.near.around(b.at, 5.0, |i| {
            let t = &self.bodies[i];
            let full = self.whole(t);
            if t.alive() && t.done() && t.id != b.id && t.hp < full && t.tags() & tag::MECH != 0 && t.kind.is_unit() && self.team(t.owner) == self.team(b.owner) && t.owner != NOBODY && b.apart(t) < 4.5 {
                let share = t.hp / full;
                if best.is_none_or(|b| share < b.0) {
                    best = Some((share, i));
                }
            }
        });
        let Some((_, i)) = best else {
            b.target = 0;
            return;
        };
        let full = self.whole(&self.bodies[i]);
        let t = &mut self.bodies[i];
        t.hp = (t.hp + 12.0 / TICKS as f32).min(full);
        b.energy -= 3.5 / TICKS as f32;
        b.target = t.id;
    }

    // ---- Moving -----------------------------------------------------------------------------------

    /// One step towards something; true once it is this near.
    fn go(&mut self, b: &mut Body, goal: Vec2, from: IVec2, size: u8, near: f32) -> bool {
        let far = b.at.distance(goal);
        if far <= near.max(0.02) {
            b.stuck = 0;
            return true;
        }
        if b.dug() {
            return false;
        }
        let step = self.speed(b) / TICKS as f32;
        let to = if b.flies() {
            goal
        } else {
            let wide = b.radius().min(0.45) * 0.8;
            if self.tick >= b.way_until || b.way.distance_squared(b.at) < 0.09 || b.way_goal.distance_squared(goal) > 0.25 {
                b.way = self.paths.0.next(b.at, goal, from, size, wide);
                b.way_goal = goal;
                b.way_until = self.tick + 5 + b.id % 4;
            }
            b.way
        };
        let mut way = (to - b.at).normalize_or(b.face);
        // Someone is in the way: around them, half of everyone on each side.
        let moved = b.at.distance(b.last);
        b.last = b.at;
        if moved < step * 0.35 {
            b.stuck = b.stuck.saturating_add(1);
        } else {
            b.stuck = b.stuck.saturating_sub(2);
        }
        if b.stuck > 5 {
            let side = if (b.id ^ (self.tick / 24)) & 1 == 0 { 0.866 } else { -0.866 };
            way = Vec2::new(way.x * 0.5 - way.y * side, way.x * side + way.y * 0.5);
        }
        b.face = way;
        b.at = if to.distance(b.at) <= step { to } else { b.at + way * step };
        let (w, h) = (self.lay.wide as f32 - 0.6, self.lay.tall as f32 - 0.6);
        b.at = b.at.clamp(Vec2::splat(0.6), Vec2::new(w, h));
        b.at.distance(goal) <= near.max(0.02)
    }

    fn go_to(&mut self, b: &mut Body, goal: Vec2, hub: Vec2, near: f32) -> bool {
        let hub = self.paths.0.nearest(hub);
        self.go(b, goal, hub.floor().as_ivec2(), 1, near)
    }

    /// Towards another body, until the edges are this near.
    fn close_in(&mut self, b: &mut Body, t: &Body, near: f32) -> bool {
        if b.apart(t) <= near {
            b.stuck = 0;
            return true;
        }
        if t.solid() {
            let half = t.size() as f32 * 0.5;
            let goal = b.at.clamp(t.at - half - b.radius() * 0.8, t.at + half + b.radius() * 0.8);
            let goal = if b.at.distance(goal) < 0.1 { t.at } else { goal };
            self.go(b, goal, t.from(), t.size(), 0.0);
        } else {
            self.go(b, t.at, t.at.floor().as_ivec2(), 1, 0.0);
        }
        b.apart(t) <= near
    }

    // ---- Fighting --------------------------------------------------------------------------------

    /// Someone worth shooting at within so many tiles of it.
    fn spot_foe(&self, b: &Body, reach: f32) -> u32 {
        let team = self.team(b.owner);
        let mut best: Option<(f32, u32)> = None;
        self.near.around(b.at, reach, |i| {
            let t = &self.bodies[i];
            if t.owner == NOBODY || !t.alive() || self.team(t.owner) == team {
                return;
            }
            let Some(arm) = self.arm_for(b, t) else { return };
            let far = b.apart(t);
            if far > reach || far + b.radius() < b.kind.def().arms[arm].nearest || !self.sees(team, t) {
                return;
            }
            let d = t.kind.def();
            let a = &b.kind.def().arms[arm];
            // What shoots back comes first, then what runs, then what stands.
            let mut score = far + if t.kind.is_building() && !d.armed() { 40.0 } else if t.kind == Kind::Egg { 45.0 } else if t.kind == Kind::Cinder { 5.0 } else if !d.armed() && d.energy == 0.0 { 12.0 } else if t.kind.is_worker() { 7.0 } else { 0.0 };
            // What it can reach from here, and what it was made for.
            if far > a.range {
                score += 4.0;
            }
            if a.versus != 0 && d.tags & a.versus != 0 {
                score -= 1.5;
            }
            if t.id == b.target {
                score -= 1.2;
            }
            if best.is_none_or(|b| score < b.0 || score == b.0 && t.id < b.1) {
                best = Some((score, t.id));
            }
        });
        best.map_or(0, |b| b.1)
    }

    /// Shoots at its target if that can be done from here; `chase`: goes after it. False: there is
    /// nothing to do.
    fn strike(&mut self, b: &mut Body, chase: bool) -> bool {
        let Some(i) = self.place(b.target) else { return false };
        if !self.bodies[i].alive() || self.bodies[i].owner == NOBODY || !self.sees(self.team(b.owner), &self.bodies[i]) {
            return false;
        }
        let Some(arm) = self.arm_for(b, &self.bodies[i]) else { return false };
        let a = &b.kind.def().arms[arm];
        let range = self.range(b, arm);
        let far = b.apart(&self.bodies[i]);
        // (Someone already shooting does not run after every half step back.)
        let slack = if self.tick - b.firing.min(self.tick) < 12 { 0.35 } else { 0.0 };
        if far <= range + slack && far + b.radius() >= a.nearest {
            b.face = (self.bodies[i].at - b.at).normalize_or(b.face);
            b.stuck = 0;
            b.last = b.at;
            b.firing = self.tick;
            if b.cool[arm] == 0 {
                self.fire(b, i, arm);
            }
            return true;
        }
        if !chase || b.dug() {
            return false;
        }
        let t = self.bodies[i].clone_lite();
        if b.kind == Kind::Mantid && b.rest == 0 && far > 1.2 && far < 5.0 && !t.solid() {
            (b.dash, b.rest) = (6, ticks(7.0) as u16);
            self.events.push(Event::Used { skill: Skill::Dig, owner: b.owner, from: b.at, to: t.at });
        }
        self.close_in(b, &t, range * 0.98);
        true
    }

    fn fire(&mut self, b: &mut Body, i: usize, arm: usize) {
        let a = &b.kind.def().arms[arm];
        let every = a.every * TICKS as f32 / if b.haste > 0 { 1.5 } else { 1.0 } / (1.0 + self.brisk(b));
        b.cool[arm] = every as u16;
        let more = (1.0 + b.wind * b.kind.def().wind) * self.grown_by(b);
        b.wind = 0.0;
        let t = &self.bodies[i];
        let (to, high, id) = (t.at, t.flies(), t.id);
        self.events.push(Event::Fired { id: b.id, kind: b.kind, arm: arm as u8, from: b.at, to, target: id, high });
        match a.flight {
            Flight::Now => {
                self.land(b.kind, arm, b.owner, b.id, to, id, high, more);
                if b.kind == Kind::Popper {
                    (b.hp, b.hurt) = (0.0, self.tick);
                }
            }
            Flight::Line(wide) => {
                let way = (to - b.at).normalize_or(b.face);
                let long = self.range(b, arm) + b.radius();
                let (at, team) = (b.at, self.team(b.owner));
                let mut hit: Vec<usize> = Vec::new();
                self.near.around(at + way * long * 0.5, long * 0.5 + 1.0, |j| {
                    let o = &self.bodies[j];
                    if !o.alive() || o.owner == NOBODY || self.team(o.owner) == team || o.flies() != high {
                        return;
                    }
                    let along = (o.at - at).dot(way);
                    let off = (o.at - at - way * along.clamp(0.0, long)).length();
                    if along > -0.2 && along < long + o.radius() && off < wide + o.radius() {
                        hit.push(j);
                    }
                });
                hit.sort_unstable();
                for j in hit {
                    self.harm(j, b.kind, arm, b.owner, b.id, more);
                }
            }
            Flight::Homing(v) | Flight::Lob(v) => {
                let all = (b.at.distance(to) / v * TICKS as f32).max(1.0);
                self.shots.push(Shot { from: b.at, to, target: if matches!(a.flight, Flight::Lob(_)) { 0 } else { id }, by: b.id, owner: b.owner, kind: b.kind, arm: arm as u8, left: all, all, high, more });
            }
        }
        if b.kind == Kind::Burr {
            b.stance = Stance::Rising(4);
        }
    }

    /// What an arm does where it lands.
    #[allow(clippy::too_many_arguments)]
    fn land(&mut self, kind: Kind, arm: usize, owner: u8, by: u32, at: Vec2, target: u32, high: bool, more: f32) {
        let a = &kind.def().arms[arm];
        self.events.push(Event::Landed { kind, arm: arm as u8, at, high });
        let first = self.place(target).filter(|i| self.bodies[*i].alive());
        if let Some(i) = first {
            self.harm(i, kind, arm, owner, by, more);
            self.leap(i, kind, arm, owner, by, more);
        }
        if a.blaze > 0.0 && !high {
            self.zones.push(Zone { what: What::Fire, at, reach: a.splash, until: self.tick + ticks(a.blaze), owner, hp: 0.0 });
        }
        if a.splash > 0.0 {
            let team = self.team(owner);
            let mut hit: Vec<(usize, f32)> = Vec::new();
            self.near.around(at, a.splash, |j| {
                let o = &self.bodies[j];
                if Some(j) == first || !o.alive() || o.owner == NOBODY || self.team(o.owner) == team || o.flies() != high || o.id == by {
                    return;
                }
                let far = edge(at, 0.0, o);
                if far < a.splash {
                    // All of it near the middle, half at the rim.
                    hit.push((j, if far < a.splash * 0.4 { 1.0 } else if far < a.splash * 0.7 { 0.75 } else { 0.5 }));
                }
            });
            hit.sort_unstable_by_key(|h| h.0);
            for (j, share) in hit {
                self.harm(j, kind, arm, owner, by, share * more);
            }
        }
    }

    /// A blow that jumps on to those who stand near the first.
    fn leap(&mut self, first: usize, kind: Kind, arm: usize, owner: u8, by: u32, more: f32) {
        let a = &kind.def().arms[arm];
        if a.leaps == 0 {
            return;
        }
        let further = if kind == Kind::Thunderhead && self.players.get(owner as usize).is_some_and(|p| p.knows(Study::Conductor)) { 2 } else { 0 };
        let team = self.team(owner);
        let (mut had, mut share) = (vec![first], more);
        for _ in 0..a.leaps + further {
            let from = self.bodies[had[had.len() - 1]].at;
            let mut next: Option<(f32, usize)> = None;
            self.near.around(from, LEAP_REACH, |j| {
                let o = &self.bodies[j];
                let can = if o.flies() { a.air } else { a.ground };
                if had.contains(&j) || !can || !o.alive() || o.owner == NOBODY || self.team(o.owner) == team || o.kind.is_land() || !self.sees(team, o) {
                    return;
                }
                let far = edge(from, 0.0, o);
                if far < LEAP_REACH && next.is_none_or(|n| far < n.0 || far == n.0 && j < n.1) {
                    next = Some((far, j));
                }
            });
            let Some((_, j)) = next else { break };
            share *= LEAP_KEEPS;
            let (to, high) = (self.bodies[j].at, self.bodies[j].flies());
            self.events.push(Event::Leapt { kind, from, to, high });
            self.harm(j, kind, arm, owner, by, share);
            had.push(j);
        }
    }

    /// What one blow of an arm takes from someone.
    pub fn blow(&self, kind: Kind, arm: usize, owner: u8, t: &Body) -> f32 {
        let a = &kind.def().arms[arm];
        let p = self.players.get(owner as usize);
        let level = p.map_or(0, |p| p.level(Study::Arms));
        let mut one = a.damage + if t.tags() & a.versus != 0 { a.bonus } else { 0.0 };
        if kind == Kind::Thornback && p.is_some_and(|p| p.knows(Study::Fever)) {
            one *= 1.2;
        }
        if kind == Kind::Popper && t.kind.is_building() {
            one += 55.0;
        }
        one += a.braced * t.wind;
        one * (1.0 + 0.1 * level as f32) * Self::times(self.tweak(kind).map(|t| t.damage))
    }
    pub fn armor(&self, t: &Body) -> f32 {
        let d = t.kind.def();
        d.armor + if t.guarded.1 > self.tick { t.guarded.0 } else { 0.0 } + if t.kind.is_unit() { self.players.get(t.owner as usize).map_or(0, |p| p.level(Study::Plate)) as f32 } else { 0.0 } + if t.kind == Kind::Bulwark { 1.0 } else { 0.0 }
    }

    fn harm(&mut self, i: usize, kind: Kind, arm: usize, owner: u8, by: u32, share: f32) {
        let a = &kind.def().arms[arm];
        let mut one = self.blow(kind, arm, owner, &self.bodies[i]) * share;
        if matches!(a.flight, Flight::Homing(_)) {
            one *= self.bodies[i].kind.def().door;
        }
        // A dome takes what comes from afar.
        if a.range > 2.5 {
            let at = self.bodies[i].at;
            let team = self.team(self.bodies[i].owner);
            let all = one * a.hits as f32;
            let teams: Vec<u8> = self.players.iter().map(|p| p.team).collect();
            if let Some(z) = self.zones.iter_mut().find(|z| z.what == What::Dome && z.hp > 0.0 && z.at.distance(at) < z.reach && teams.get(z.owner as usize) == Some(&team)) {
                z.hp -= all;
                if z.hp <= 0.0 {
                    z.until = 0;
                }
                return;
            }
        }
        if a.range > 2.5 && self.zones.iter().any(|z| z.what == What::Mist && z.at.distance(self.bodies[i].at) < z.reach && self.team(z.owner) == self.team(self.bodies[i].owner)) {
            one *= 0.5;
        }
        // What stays with whoever is hit.
        if self.bodies[i].kind.is_unit() {
            if a.chill > 0.0 && !self.bodies[i].kind.def().steady {
                self.bodies[i].chill = self.bodies[i].chill.max(ticks(a.chill) as u16);
            }
            if a.push > 0.0 && let Some(from) = self.get(by).map(|b| b.at) {
                self.throw(i, from, a.push);
            }
        }
        if a.burn > 0.0 && !self.bodies[i].kind.is_building() {
            let hot = if kind == Kind::Kettle && self.players.get(owner as usize).is_some_and(|p| p.knows(Study::Whistle)) { 1.5 } else { 1.0 };
            let all = a.burn * share * hot;
            let b = &mut self.bodies[i];
            if all >= b.burn {
                (b.burn, b.burn_rate, b.burn_by) = (all, all / (BURN_SECONDS * TICKS as f32), (owner, by));
            }
        }
        let armor = self.armor(&self.bodies[i]);
        let mut shield = self.bodies[i].shield;
        let before = shield + self.bodies[i].hp.max(0.0);
        let mut flesh = 0.0;
        for _ in 0..a.hits {
            if shield >= one * a.shorts {
                shield -= one * a.shorts;
            } else {
                flesh += (one - shield / a.shorts - armor).max(0.5);
                shield = 0.0;
            }
        }
        let drinks = kind.def().drain;
        if drinks > 0.0 && !self.bodies[i].kind.is_building() && self.hostile(owner, self.bodies[i].owner) {
            let deep = if self.players.get(owner as usize).is_some_and(|p| p.knows(Study::Hunger)) { 2.0 } else { 1.0 };
            let done = (before - shield - (self.bodies[i].hp - flesh).max(0.0)).max(0.0);
            self.credit.push((by, 0, done * drinks * deep));
        }
        self.wound(i, shield, flesh, owner, by);
    }

    fn wound(&mut self, i: usize, shield: f32, flesh: f32, owner: u8, by: u32) {
        // Two who are tied together share it.
        let (other, until) = self.bodies[i].bound;
        if until > self.tick {
            let all = (self.bodies[i].shield - shield).max(0.0) + flesh;
            if let Some(j) = self.place(other).filter(|j| *j != i && self.bodies[*j].alive()) {
                let has = self.bodies[j].shield;
                let half = all * 0.5;
                self.hurt(j, (has - half).max(0.0), (half - has).max(0.0), owner, by);
            }
        }
        self.hurt(i, shield, flesh, owner, by);
    }

    fn hurt(&mut self, i: usize, shield: f32, flesh: f32, owner: u8, by: u32) {
        let tick = self.tick;
        let b = &mut self.bodies[i];
        let before = b.hp;
        let first = b.hurt + ticks(0.5) < tick;
        b.shield = shield;
        b.hp -= flesh;
        (b.hurt, b.hurt_by) = (tick, by);
        let (victim, at, base, id) = (b.owner, b.at, b.kind.is_building() || b.kind.is_worker(), b.id);
        // Those with nothing to do answer.
        // (Not to a friend who was told to strike them.)
        if b.idle() && b.target == 0 && b.kind.def().armed() && !b.kind.is_worker() && b.stance == Stance::Up && self.hostile(victim, owner) {
            self.bodies[i].target = by;
        }
        let fell = before > 0.0 && self.bodies[i].hp <= 0.0;
        // And so do idle friends beside them. (Who was told to hold, or anything else, does that.)
        if first && by != 0 {
            let team = self.team(victim);
            let mut near = Vec::new();
            self.near.around(at, CALL, |n| {
                let f = &self.bodies[n];
                if n != i && f.idle() && f.target == 0 && f.alive() && f.done() && f.kind.def().armed() && f.kind.is_unit() && !f.kind.is_worker() && f.stance == Stance::Up && self.team(f.owner) == team {
                    near.push(n);
                }
            });
            if let Some(foe) = self.place(by).filter(|k| self.team(self.bodies[*k].owner) != team && self.sees(team, &self.bodies[*k])) {
                near.retain(|n| self.arm_for(&self.bodies[*n], &self.bodies[foe]).is_some());
                for n in near {
                    self.bodies[n].target = by;
                }
            }
        }
        self.events.push(Event::Struck(id));
        if let Some(p) = self.players.get_mut(victim as usize) && p.warned + WARN_EVERY < tick {
            p.warned = tick;
            self.events.push(Event::Attacked { player: victim, at, base });
        }
        if fell {
            let worth = self.bodies[i].kind.def().worth() as u32;
            let foe = self.hostile(owner, victim);
            let fighter = self.bodies[i].kind.is_unit() && !self.bodies[i].kind.is_brief();
            if foe && (fighter || base) {
                self.credit.push((by, 1, 0.0));
                if fighter && self.get(by).is_some_and(|k| k.kind.def().raises) {
                    self.called.push((owner, at));
                }
            }
            if foe && fighter {
                for p in [owner, victim] {
                    if let Some(p) = self.players.get_mut(p as usize) {
                        p.fallen = p.fallen.saturating_add(1);
                    }
                }
            }
            let by_kind = self.get(by).map(|k| k.kind);
            if let Some(p) = self.players.get_mut(owner as usize) && foe {
                p.tale.broke += worth;
                if let Some(k) = by_kind {
                    match p.tale.felled.iter_mut().find(|d| d.0 == k) {
                        Some(d) => d.1 += worth,
                        None => p.tale.felled.push((k, worth)),
                    }
                }
            }
            if let Some(p) = self.players.get_mut(victim as usize) {
                p.tale.broken += worth;
                p.tale.lost += 1;
                match p.tale.dead.iter_mut().find(|d| d.0 == self.bodies[i].kind) {
                    Some(d) => d.1 += 1,
                    None => p.tale.dead.push((self.bodies[i].kind, 1)),
                }
            }
        }
    }

    /// Looks out for enemies and shoots; goes after them this far from its post.
    fn guard(&mut self, b: &mut Body, leash: f32, chase: bool) -> bool {
        if b.target != 0 && self.strike(b, chase) {
            // (Now and then something better comes along.)
            if self.tick % 10 == b.id % 10 {
                let better = self.spot_foe(b, self.farthest(b).max(leash));
                if better != 0 {
                    b.target = better;
                }
            }
            return true;
        }
        b.target = 0;
        if self.tick % 4 == b.id % 4 {
            b.target = self.spot_foe(b, self.farthest(b).max(leash));
            if b.target != 0 {
                return self.strike(b, chase);
            }
        }
        false
    }
    fn farthest(&self, b: &Body) -> f32 {
        (0..b.kind.def().arms.len()).filter(|a| b.kind.def().arms[*a].dug.is_none_or(|d| d == b.dug())).map(|a| self.range(b, a)).fold(0.0, f32::max)
    }

    // ---- Doing as told -----------------------------------------------------------------------------

    fn obey(&mut self, b: &mut Body) {
        let d = b.kind.def();
        let armed = d.armed() && !b.kind.is_worker();
        // (Workers do not start anything, but fight when they are sent to.)
        let fights = d.armed();
        // (Whoever rests, lies in the ground or was carried here is not treading on the spot. This once ran
        // on while they stood about, and the next order they got was over before it began.)
        if b.orders.is_empty() || b.dug() || b.tread.0.distance_squared(b.at) > TREAD.powi(2) {
            b.tread = (b.at, self.tick);
        }
        let Some(order) = b.orders.front().cloned() else {
            if armed {
                /// Tiles someone who was not sent will run after an enemy.
                const LEASH: f32 = 9.0;
                // (Whoever is dug in runs after nobody: where they lie is their place.)
                if b.dug() {
                    b.post = b.at;
                }
                let strayed = b.at.distance(b.post) > LEASH;
                if strayed {
                    b.target = 0;
                }
                if (strayed || !self.guard(b, 6.5, true)) && !b.dug() && b.at.distance(b.post) > 1.5 {
                    let post = b.post;
                    if self.go_to(b, post, post, 0.8) || b.stuck > 20 {
                        b.post = b.at;
                    }
                }
            } else if b.kind == Kind::Rivet && self.tick % 20 == b.id % 20 {
                self.make_useful(b);
            }
            return;
        };
        if b.dug() && !matches!(order, Order::Hold | Order::Cast(..)) {
            // Who is sent to fight and has somebody in range from down there sees to them first.
            // (It looks round every few ticks only, and does not get up before it has.)
            if armed && matches!(order, Order::Fight(..)) && (self.guard(b, 0.0, false) || self.tick % 4 != b.id % 4) {
                return;
            }
            // (A gun in the ground cannot go along, and does not keep it for later.)
            if b.kind.is_dug_gun() && !matches!(order, Order::Strike(_)) {
                b.orders.pop_front();
                return;
            }
            // Digging was the last word: whoever wants to walk gets up first.
            if matches!(order, Order::Move(..) | Order::Fight(..) | Order::Follow(_) | Order::Patrol(..) | Order::Board(_)) && !b.kind.is_dug_gun() {
                b.stance = Stance::Rising(self.digs_in(b.owner, b.kind).1);
            } else if let Order::Strike(id) = order {
                // Guns that are dug in shoot at whom they are told to, as long as they can.
                b.target = id;
                if !self.strike(b, false) {
                    b.target = 0;
                    if self.get(id).is_none_or(|t| !t.alive() || !self.sees(self.team(b.owner), t)) {
                        b.orders.pop_front();
                    } else {
                        self.guard(b, 0.0, false);
                    }
                }
            } else if armed {
                self.guard(b, 0.0, false);
            }
            return;
        }
        if d.roams && matches!(order, Order::Move(..) | Order::Follow(_)) {
            self.pass_by(b);
        }
        let goal = if let Order::Move(to, _) | Order::Fight(to, _) = order { Some(to) } else { None };
        let done = match order {
            Order::Move(to, hub) => {
                let there = self.go_to(b, to, hub, 0.05);
                there || b.stuck > 14 && b.at.distance(to) < 1.0 + 0.4 * b.radius() * 6.0 || b.stuck > 110
            }
            Order::Fight(to, hub) => {
                if b.kind == Kind::Fieldhand && b.target != 0 || fights && self.guard(b, self.farthest(b).max(6.0) + 1.5, true) {
                    false
                } else {
                    let there = self.go_to(b, to, hub, 0.05);
                    there || b.stuck > 20 && b.at.distance(to) < 3.0 || b.stuck > 200
                }
            }
            Order::Strike(id) => {
                b.target = id;
                if self.strike(b, true) {
                    false
                } else if let Some(at) = self.get(id).filter(|t| t.alive() && !self.sees(self.team(b.owner), t)).map(|t| t.at) {
                    // Out of sight: on to where they were last seen, and at whoever is there.
                    b.orders[0] = Order::Fight(if b.flies() { at } else { self.paths.0.nearest(at) }, at);
                    b.target = 0;
                    false
                } else {
                    true
                }
            }
            Order::Follow(id) => match self.get(id).filter(|t| t.alive()).map(Body::clone_lite) {
                Some(t) if self.sees(self.team(b.owner), &t) => {
                    self.close_in(b, &t, 0.8);
                    false
                }
                Some(t) => {
                    b.orders[0] = Order::Move(if b.flies() { t.at } else { self.paths.0.nearest(t.at) }, t.at);
                    false
                }
                None => true,
            },
            Order::Patrol(to, back) => {
                if armed && self.guard(b, self.farthest(b).max(6.0) + 1.5, true) {
                    return;
                }
                if self.go_to(b, to, to, 0.3) || b.stuck > 40 {
                    b.stuck = 0;
                    b.orders[0] = Order::Patrol(back, to);
                }
                false
            }
            Order::Hold => {
                if armed {
                    self.guard(b, 0.0, false);
                }
                b.orders.len() > 1
            }
            Order::Gather(id) => self.gather(b, id),
            Order::Build(kind, spot) => self.build(b, kind, spot),
            Order::Help(id) => self.help(b, id),
            Order::Board(id) => self.board(b, id),
            Order::Cast(skill, at, who) => self.perform(b, skill, at, who),
        };
        // Whoever dances on the spot is as near as they will get.
        let still = self.tick.saturating_sub(b.tread.1);
        let done = done || goal.is_some_and(|to| still >= ticks(TREAD_SHORT) && (b.at.distance(to) < TREAD_NEAR || still >= ticks(TREAD_LONG)));
        if done || goal.is_none() || b.firing == self.tick {
            b.tread = (b.at, self.tick);
        }
        if done {
            b.orders.pop_front();
            (b.target, b.stuck, b.work) = (0, 0, 0);
            b.post = b.at;
        }
    }

    /// Shoots at what is near without stopping for it.
    fn pass_by(&mut self, b: &mut Body) {
        if b.cool[0] > 0 {
            return;
        }
        let reach = self.range(b, 0);
        let foe = self.spot_foe(b, reach);
        let Some(i) = self.place(foe) else { return };
        if let Some(arm) = self.arm_for(b, &self.bodies[i]) && b.apart(&self.bodies[i]) <= self.range(b, arm) {
            self.fire(b, i, arm);
        }
    }

    fn gather(&mut self, b: &mut Body, id: u32) -> bool {
        if b.load > 0 {
            // Home with it.
            let mut home: Option<(f32, usize)> = None;
            for (i, h) in self.bodies.iter().enumerate() {
                if h.owner == b.owner && h.kind.is_hq() && h.done() && h.alive() && !h.walks() {
                    let far = h.at.distance_squared(b.at);
                    if home.is_none_or(|x| far < x.0) {
                        home = Some((far, i));
                    }
                }
            }
            let Some((_, i)) = home else { return true };
            let hq = self.bodies[i].clone_lite();
            if self.close_in(b, &hq, 0.15) {
                let p = &mut self.players[b.owner as usize];
                let extra = (b.load as u32 * p.bonus as u32 + self.tick % 100) / 100;
                if b.flux {
                    p.flux += b.load as u32 + extra;
                    p.tale.drawn += b.load as u32;
                } else {
                    p.ore += b.load as u32 + extra;
                    p.tale.mined += b.load as u32;
                }
                b.load = 0;
            }
            return false;
        }
        let Some(i) = self.place(id).filter(|i| {
            let t = &self.bodies[*i];
            t.alive() && t.amount > 0 && (t.kind == Kind::Ore || t.kind.is_tap() && t.owner == b.owner && t.done())
        }) else {
            return match self.next_ore(b.at, id) {
                Some(next) => {
                    b.orders[0] = Order::Gather(next);
                    false
                }
                None => true,
            };
        };
        let t = self.bodies[i].clone_lite();
        let claim = self.bodies[i].claim;
        let taken = claim.0 != b.id && claim.0 != 0 && claim.1 + 2 >= self.tick;
        if !self.close_in(b, &t, 0.12) {
            return false;
        }
        b.face = (t.at - b.at).normalize_or(b.face);
        if taken {
            // Another rock nearby may be free; otherwise wait here.
            if t.kind == Kind::Ore && self.tick % 8 == b.id % 8 {
                let free = self.bodies.iter().filter(|o| o.kind == Kind::Ore && o.amount > 0 && o.id != id && o.at.distance(t.at) < 7.0 && o.claim.1 + 2 < self.tick).min_by(|x, y| x.at.distance_squared(b.at).total_cmp(&y.at.distance_squared(b.at)));
                if let Some(o) = free {
                    b.orders[0] = Order::Gather(o.id);
                }
            }
            return false;
        }
        self.bodies[i].claim = (b.id, self.tick);
        b.work += 1;
        let flux = t.kind != Kind::Ore;
        if b.work as f32 >= if flux { DRAW_SECONDS } else { DIG_SECONDS } * TICKS as f32 {
            let load = if flux { FLUX_LOAD } else { ORE_LOAD } as u16;
            let load = load.min(self.bodies[i].amount);
            self.bodies[i].amount -= load;
            if self.bodies[i].amount == 0 && !flux {
                self.bodies[i].hp = 0.0;
            }
            self.bodies[i].claim = (0, 0);
            (b.load, b.flux, b.work) = (load as u8, flux, 0);
        }
        false
    }

    fn build(&mut self, b: &mut Body, kind: Kind, spot: Spot) -> bool {
        let at = heart(spot, kind.def().size);
        let half = kind.def().size as f32 * 0.5;
        let edge = b.at.distance(b.at.clamp(at - half, at + half)) - b.radius();
        let near = if kind.def().people == People::Bloom && !kind.is_tap() { -0.5 } else { 0.5 };
        if edge > near && b.at.distance(at) > 0.4 {
            // Held up on the way: they try again before they give up.
            if b.stuck > 60 {
                (b.stuck, b.work) = (0, b.work + ticks(BUILDER_WAITS / BUILDER_TRIES) as u16);
            }
            // Almost there and no further is as good as stuck.
            if b.at.distance(at) < half + 1.5 {
                b.work += 1;
            }
            let stuck = b.work as u32 > ticks(BUILDER_WAITS);
            if stuck && !kind.is_tap() && let Some(other) = beside(spot).find(|s| self.hindrance(b.owner, kind, *s, false).is_none()) && b.orders[0] != Order::Build(kind, other) && self.chance() < 0.75 {
                // (Not forever: now and then they do give up.)
                (b.orders[0], b.work) = (Order::Build(kind, other), 0);
                return false;
            }
            if stuck {
                self.cannot(b.owner, "THE BUILDER DOES NOT GET THERE");
            }
            let goal = if near < 0.0 { at } else { b.at.clamp(at - half - 0.7, at + half + 0.7) };
            // (Off a corner it can be next to the place and yet too far from it.)
            let goal = if b.at.distance(goal) < 0.2 { at } else { goal };
            let from = corner(spot, kind.def().size);
            self.go(b, goal, from, kind.def().size, 0.0);
            return stuck;
        }
        if !self.open_to(b.owner, kind) {
            self.cannot(b.owner, "SOMETHING ELSE IS NEEDED FIRST");
            return true;
        }
        if let Some(why) = self.hindrance(b.owner, kind, spot, true) {
            // Whoever stands there may go, and light or ropes may come: they wait a while.
            let passes = why == STANDS_THERE || why.starts_with("ONLY NEAR");
            if passes && b.work < ticks(BUILDER_WAITS) as u16 {
                if self.tick.is_multiple_of(3 * TICKS) {
                    self.cannot(b.owner, why);
                }
                b.work += 1;
                return false;
            }
            // Something was there that could not be seen from afar: then right next to it.
            if let Some(other) = beside(spot).find(|s| self.hindrance(b.owner, kind, *s, true).is_none()).filter(|_| !kind.is_tap()) {
                b.orders[0] = Order::Build(kind, other);
                b.work = 0;
                return false;
            }
            self.cannot(b.owner, why);
            return true;
        }
        if !self.can_pay(b.owner, self.cost(kind)) {
            // Waits for the ore, and only says so when it takes long.
            b.work += 1;
            if (b.work as u32) < ticks(BUILDER_SAVES) {
                return false;
            }
        }
        if !self.pay(b.owner, self.cost(kind)) {
            return true;
        }
        b.work = 0;
        let id = self.found(b.owner, kind, spot);
        match kind.def().people {
            People::Anvil => {
                b.orders.pop_front();
                b.orders.push_front(Order::Help(id));
                false
            }
            People::Bloom => {
                // It is the building now.
                (b.hp, b.ends) = (0.0, 1);
                false
            }
            People::Toll => {
                // Down with the first stone; what it had to do afterwards is not forgotten.
                let mut inside = b.clone();
                inside.orders.pop_front();
                if let Some(site) = self.get_mut(id) {
                    site.cargo.push(inside);
                }
                (b.hp, b.ends) = (0.0, 1);
                false
            }
            _ => {
                b.at = self.paths.0.nearest(b.at);
                true
            }
        }
    }

    /// Building on, mending, or cutting up.
    fn help(&mut self, b: &mut Body, id: u32) -> bool {
        let Some(i) = self.place(id).filter(|i| self.bodies[*i].alive()) else { return true };
        let t = self.bodies[i].clone_lite();
        if !self.close_in(b, &t, 0.35) {
            return b.stuck > 80;
        }
        b.face = (t.at - b.at).normalize_or(b.face);
        b.firing = self.tick;
        let d = t.kind.def();
        self.bodies[i].hands = self.bodies[i].hands.saturating_add(1);
        if t.kind == Kind::Wreck {
            b.work += 1;
            if b.work >= 4 {
                b.work = 0;
                let take = self.bodies[i].amount.min(1);
                self.bodies[i].amount -= take;
                self.players[b.owner as usize].ore += take as u32;
                if self.bodies[i].amount == 0 {
                    self.bodies[i].hp = 0.0;
                }
            }
            return false;
        }
        // The first pair of hands counts whole, each further one half.
        let share = if self.bodies[i].hands <= 1 { 1.0 } else { 0.5 };
        let part = share / (d.seconds.max(5.0) * TICKS as f32);
        if !t.done() {
            let mut site = std::mem::take(&mut self.bodies[i]);
            // (Its number stays in the list, which is searched by it.)
            self.bodies[i].id = site.id;
            self.build_up(&mut site, part);
            let done = site.done();
            self.bodies[i] = site;
            if done && b.orders.len() == 1 {
                if t.kind.is_tap() {
                    b.orders.push_back(Order::Gather(id));
                } else if let Some(o) = self.next_ore(b.at, 0) {
                    b.orders.push_back(Order::Gather(o));
                }
            }
            return done;
        }
        let full = self.full(t.kind);
        if t.hp >= full {
            return true;
        }
        // Mending costs a quarter of the price for all of it, paid before it is done: whoever
        // stops and starts again all the time does not get it for nothing.
        b.work += 1;
        if b.work % 8 == 1 {
            let price = (self.cost(t.kind).0 as f32 * 0.25 * part * 8.0 * 1.6).ceil() as u32;
            let p = &mut self.players[b.owner as usize];
            if p.ore < price {
                return true;
            }
            p.ore -= price;
        }
        self.bodies[i].hp = (t.hp + full * part * 1.6).min(full);
        false
    }

    /// A rivet with nothing to do mends what is near.
    fn make_useful(&mut self, b: &mut Body) {
        let mut best: Option<(f32, u32)> = None;
        self.near.around(b.at, 7.0, |i| {
            let t = &self.bodies[i];
            if t.owner == b.owner && t.alive() && t.id != b.id && t.kind.def().people == People::Anvil && (!t.done() || t.hp < self.full(t.kind)) {
                let far = b.apart(t);
                if far < 7.0 && best.is_none_or(|x| far < x.0) {
                    best = Some((far, t.id));
                }
            }
        });
        if let Some((_, id)) = best {
            b.orders.push_back(Order::Help(id));
        }
    }

    fn board(&mut self, b: &mut Body, id: u32) -> bool {
        let Some(i) = self.place(id).filter(|i| self.bodies[*i].alive() && self.bodies[*i].owner == b.owner) else { return true };
        let room: u32 = self.bodies[i].cargo.iter().map(|c| c.kind.def().supply as u32).sum();
        if room + b.kind.def().supply as u32 > 16 {
            self.cannot(b.owner, "NO ROOM ON BOARD");
            return true;
        }
        let t = self.bodies[i].clone_lite();
        if self.close_in(b, &t, 0.6) {
            let mut inside = b.clone();
            inside.orders.clear();
            self.bodies[i].cargo.push(inside);
            (b.hp, b.ends) = (0.0, 1);
        }
        false
    }

    /// Everyone out, around a place.
    fn unload(&mut self, cargo: Vec<Body>, at: Vec2, all: bool) -> Vec<Body> {
        let mut left = Vec::new();
        for (n, c) in cargo.into_iter().enumerate() {
            let off = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y, Vec2::ONE, Vec2::NEG_ONE, Vec2::new(1.0, -1.0)][n % 8];
            let spot = self.paths.0.nearest(at + off * 0.9);
            if n > 0 && !all {
                left.push(c);
                continue;
            }
            let id = self.next;
            self.next += 1;
            self.events.push(Event::Down { was: c.id, id });
            self.bodies.push(Body { id, at: spot, was: spot, post: spot, target: 0, ..c });
        }
        left
    }

    fn perform(&mut self, b: &mut Body, skill: Skill, at: Vec2, who: u32) -> bool {
        let d = skill.def();
        let target = self.get(who).filter(|t| t.alive() && self.sees(self.team(b.owner), t)).map(Body::clone_lite);
        if d.aim == crate::data::Aim::Unit && target.is_none() {
            return true;
        }
        let to = target.as_ref().map_or(at, |t| t.at);
        match skill {
            Skill::Detonate => {
                self.land(b.kind, 0, b.owner, b.id, b.at, 0, false, 1.0);
                b.hp = 0.0;
                return true;
            }
            Skill::Blink => {
                if b.rest > 0 {
                    return true;
                }
                let way = to - b.at;
                let far = way.length().min(d.range);
                let mut spot = b.at + way.normalize_or(b.face) * far;
                // As far as there is ground to stand on.
                let mut k = far;
                while !self.paths.0.free_at(spot) && k > 0.5 {
                    k -= 0.5;
                    spot = b.at + way.normalize_or(b.face) * k;
                }
                if self.seen_at(self.team(b.owner), spot) < 2 {
                    self.cannot(b.owner, "NOBODY OF YOURS SEES THAT PLACE");
                } else if k > 0.5 {
                    self.events.push(Event::Used { skill, owner: b.owner, from: b.at, to: spot });
                    (b.at, b.was, b.rest, b.way_until) = (spot, spot, ticks(d.rest) as u16, 0);
                }
                return true;
            }
            Skill::Unload => {
                if b.at.distance(to) > 0.6 {
                    self.go(b, to, to.floor().as_ivec2(), 1, 0.5);
                    return false;
                }
                // (Not across a cliff or a wall to wherever there is ground next.)
                if !b.cargo.is_empty() && self.paths.0.nearest(b.at).distance(b.at) > DROP_REACH {
                    self.cannot(b.owner, "NO GROUND TO SET THEM DOWN");
                    return true;
                }
                if self.tick.is_multiple_of(6) {
                    let cargo = std::mem::take(&mut b.cargo);
                    b.cargo = self.unload(cargo, b.at, false);
                }
                return b.cargo.is_empty();
            }
            Skill::Settle => {
                let size = b.kind.def().size;
                let spot = ((to.x - size as f32 * 0.5 + 0.5) as i32 + size as i32 / 2, (to.y - size as f32 * 0.5 + 0.5) as i32 + size as i32 / 2);
                let spot = (spot.0.max(0) as u16, spot.1.max(0) as u16);
                let place = heart(spot, size);
                if b.at.distance(place) > 0.15 {
                    self.go(b, place, place.floor().as_ivec2(), 1, 0.1);
                    return b.stuck > 100;
                }
                if let Some(why) = self.hindrance(b.owner, b.kind, spot, true) {
                    self.cannot(b.owner, why);
                    return true;
                }
                (b.at, b.stance, b.face) = (place, Stance::Up, Vec2::Y);
                self.paths.0.hold(b.from(), b.size(), true);
                self.events.push(Event::Founded { kind: b.kind, owner: b.owner, at: b.at });
                return true;
            }
            _ => {}
        }
        if b.energy < d.energy || b.rest > 0 || skill == Skill::Mend && !target.as_ref().is_some_and(|t| self.can_graft(b.owner, t)) {
            return true;
        }
        if matches!(skill, Skill::Hook | Skill::Bind | Skill::Trade) && !target.as_ref().is_some_and(|t| self.can_seize(b.owner, skill, t)) {
            return true;
        }
        if b.at.distance(to) > d.range {
            self.go(b, to, self.paths.0.nearest(to).floor().as_ivec2(), 1, d.range * 0.98);
            if b.stuck > 80 {
                self.cannot(b.owner, "TOO FAR, AND NO WAY THERE");
            }
            return b.stuck > 80;
        }
        b.face = (to - b.at).normalize_or(b.face);
        b.energy -= d.energy;
        b.rest = ticks(d.rest) as u16;
        let until = |s: f32| self.tick + ticks(s);
        match skill {
            Skill::Barrier => self.zones.push(Zone { what: What::Dome, at: to, reach: 3.2, until: until(11.0), owner: b.owner, hp: 220.0 }),
            Skill::Storm => self.zones.push(Zone { what: What::Storm, at: to, reach: 1.7, until: until(3.0), owner: b.owner, hp: 0.0 }),
            Skill::Snare => self.zones.push(Zone { what: What::Snare, at: to, reach: 2.6, until: until(5.0), owner: b.owner, hp: 0.0 }),
            Skill::Mend => {
                let full = target.as_ref().map_or(0.0, |t| self.whole(t));
                if let Some(t) = self.get_mut(who).filter(|t| t.tags() & tag::BIO != 0) {
                    t.hp = (t.hp + 100.0).min(full);
                }
            }
            Skill::Brood => {
                let ends = until(18.0);
                for n in 0..4 {
                    let spot = self.paths.0.nearest(to + [Vec2::new(-0.4, -0.4), Vec2::new(0.4, -0.4), Vec2::new(-0.4, 0.4), Vec2::new(0.4, 0.4)][n]);
                    self.add(Kind::Grub, b.owner, spot).ends = ends;
                }
            }
            Skill::Echoes => {
                let ends = until(ECHO_SECONDS);
                for n in 0..3 {
                    let spot = self.paths.0.nearest(to + [Vec2::new(-0.5, -0.3), Vec2::new(0.5, -0.3), Vec2::new(0.0, 0.5)][n]);
                    self.add(Kind::Echo, b.owner, spot).ends = ends;
                }
            }
            Skill::Mist => self.zones.push(Zone { what: What::Mist, at: to, reach: 3.4, until: until(9.0), owner: b.owner, hp: 0.0 }),
            Skill::Squall => {
                let long = if self.players.get(b.owner as usize).is_some_and(|p| p.knows(Study::Conductor)) { 12.0 } else { 8.0 };
                self.zones.push(Zone { what: What::Squall, at: to, reach: 1.7, until: until(long), owner: b.owner, hp: 0.0 });
            }
            Skill::Hook => {
                // In front of the gallows, or as near as there is ground.
                let near = b.radius() + target.as_ref().map_or(0.5, Body::radius) + 0.15;
                let spot = b.at + (to - b.at).normalize_or(b.face) * near;
                let flies = target.as_ref().is_some_and(Body::flies);
                let spot = if flies { spot } else { self.paths.0.nearest(spot) };
                if let Some(t) = self.get_mut(who) {
                    (t.at, t.way_until, t.chill) = (spot, 0, t.chill.max(ticks(1.5) as u16));
                }
                b.target = who;
            }
            Skill::Bind => {
                const FROM: f32 = 5.0;
                let foe = self.get(who).map_or(NOBODY, |t| t.owner);
                let other = self.bodies.iter().filter(|o| o.id != who && self.can_seize(b.owner, skill, o) && self.team(o.owner) == self.team(foe) && o.at.distance(to) < FROM && self.sees(self.team(b.owner), o)).max_by(|x, y| x.kind.def().worth().total_cmp(&y.kind.def().worth()).then(y.id.cmp(&x.id))).map(|o| o.id);
                let Some(other) = other else {
                    b.energy += d.energy;
                    self.cannot(b.owner, "NOBODY NEAR TO TIE IT TO");
                    return true;
                };
                let ends = until(12.0);
                for (one, two) in [(who, other), (other, who)] {
                    if let Some(t) = self.get_mut(one) {
                        t.bound = (two, ends);
                    }
                }
            }
            Skill::Trade => {
                let flies = target.as_ref().is_some_and(Body::flies);
                let mine = b.at;
                b.at = self.paths.0.nearest(to);
                (b.was, b.way_until) = (b.at, 0);
                let theirs = if flies { mine } else { self.paths.0.nearest(mine) };
                if let Some(t) = self.get_mut(who) {
                    (t.at, t.was, t.way_until, t.target) = (theirs, theirs, 0, 0);
                }
            }
            _ => {}
        }
        self.events.push(Event::Used { skill, owner: b.owner, from: b.at, to });
        true
    }

    // ---- The rest of a step ------------------------------------------------------------------------

    fn fly(&mut self) {
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|s| {
            if s.target != 0 && let Some(t) = self.get(s.target) {
                s.to = t.at;
            }
            s.left -= 1.0;
            if s.left > 0.0 {
                return true;
            }
            self.land(s.kind, s.arm as usize, s.owner, s.by, s.to, s.target, s.high, s.more);
            false
        });
        shots.append(&mut self.shots);
        self.shots = shots;
    }

    /// What goes on in places: discord, snares, fires and whirlwinds.
    fn linger(&mut self) {
        /// Harm in a second.
        const DISCORD: f32 = 80.0 / 3.0;
        const SQUALL: f32 = 15.0;
        const FIRE: f32 = 9.0;
        /// What a dome does to enemies who wade into it.
        const STING: f32 = 5.0;
        /// How fast a whirlwind goes, and how far it looks.
        const WANDERS: f32 = 1.9;
        const LOOKS: f32 = 9.0;
        const EVERY: u32 = 2;
        let tick = self.tick;
        self.zones.retain(|z| z.until > tick);
        if !tick.is_multiple_of(EVERY) {
            return;
        }
        // (Two on the same place are no worse than one.)
        let mut burnt: Vec<usize> = Vec::new();
        // (Nor two domes; but a dome does not keep a fire off.)
        let mut stung: Vec<usize> = Vec::new();
        for n in 0..self.zones.len() {
            if self.zones[n].what == What::Squall {
                let (at, owner) = (self.zones[n].at, self.zones[n].owner);
                // (Only after whom its owner sees: it is no hound for the hidden.)
                let team = self.team(owner);
                let prey = self.bodies.iter().filter(|b| b.alive() && b.kind.is_unit() && self.hostile(owner, b.owner) && self.sees(team, b) && b.at.distance(at) < LOOKS).min_by(|a, b| a.at.distance_squared(at).total_cmp(&b.at.distance_squared(at)).then(a.id.cmp(&b.id))).map(|b| b.at);
                if let Some(to) = prey {
                    self.zones[n].at = at + (to - at).clamp_length_max(WANDERS * EVERY as f32 / TICKS as f32);
                }
            }
            let z = self.zones[n].clone();
            let harm = match z.what {
                What::Mist => continue,
                What::Dome => STING,
                What::Snare => 0.0,
                What::Storm => DISCORD,
                What::Squall => SQUALL,
                What::Fire => FIRE,
            };
            let mut hit: Vec<usize> = Vec::new();
            self.near.around(z.at, z.reach, |i| {
                let b = &self.bodies[i];
                if b.alive() && b.owner != NOBODY && !b.kind.is_building() && b.at.distance(z.at) < z.reach + b.radius() * 0.5 {
                    hit.push(i);
                }
            });
            hit.sort_unstable();
            for i in hit {
                let foe = self.hostile(z.owner, self.bodies[i].owner);
                match z.what {
                    What::Snare if !self.bodies[i].flies() && foe => self.bodies[i].slow = 6,
                    What::Snare => {}
                    What::Dome if !foe || self.bodies[i].flies() => {}
                    What::Fire if self.bodies[i].flies() => {}
                    What::Fire | What::Squall if !foe => {}
                    What::Dome if stung.contains(&i) => {}
                    _ if z.what != What::Dome && burnt.contains(&i) => {}
                    _ => {
                        if z.what == What::Dome {
                            stung.push(i);
                            if !self.bodies[i].kind.def().steady {
                                self.bodies[i].chill = self.bodies[i].chill.max(6);
                            }
                        } else {
                            burnt.push(i);
                        }
                        let all = harm / TICKS as f32 * EVERY as f32;
                        let shield = self.bodies[i].shield;
                        self.wound(i, (shield - all).max(0.0), (all - shield).max(0.0), z.owner, 0);
                    }
                }
            }
        }
    }

    /// Nobody stands in anybody.
    fn shove(&mut self) {
        let mut near = std::mem::take(&mut self.near);
        near.fill(&self.bodies, self.lay.wide, self.lay.tall);
        let tick = self.tick;
        // How easily someone is moved aside: those who shoot, hold or dug in stay.
        let give = |b: &Body| -> f32 {
            if b.dug() || matches!(b.stance, Stance::Digging(_) | Stance::Rising(_)) || !b.done() {
                0.0
            } else if b.firing + 3 >= tick || matches!(b.orders.front(), Some(Order::Hold)) {
                0.12
            } else if b.idle() {
                0.8
            } else {
                1.0
            }
        };
        let mut push = vec![Vec2::ZERO; self.bodies.len()];
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if b.solid() || b.kind.is_land() || !b.alive() || b.slips() || b.kind.is_pod() || b.buried() {
                continue;
            }
            let (at, r, air, gb) = (b.at, b.radius(), b.flies(), give(b));
            near.around(at, r, |j| {
                if j <= i {
                    return;
                }
                let o = &self.bodies[j];
                if o.solid() || o.kind.is_land() || !o.alive() || o.slips() || o.kind.is_pod() || o.flies() != air || o.buried() {
                    return;
                }
                let way = o.at - at;
                let far = way.length();
                let need = (r + o.radius()) * if air { 0.8 } else { 0.96 };
                if far >= need {
                    return;
                }
                let way = if far > 1e-3 { way / far } else if (i ^ j) & 1 == 0 { Vec2::X } else { Vec2::Y };
                let go = give(o);
                let all = (gb + go).max(1e-3);
                let deep = ((need - far) * 0.7).min(0.22);
                push[i] -= way * deep * gb / all;
                push[j] += way * deep * go / all;
            });
        }
        self.near = near;
        for (i, p) in push.into_iter().enumerate() {
            let b = &self.bodies[i];
            if b.solid() || b.kind.is_land() || !b.alive() {
                continue;
            }
            let mut at = b.at + p.clamp_length_max(0.3);
            if !b.flies() && !b.slips() {
                at = self.paths.0.push_out(at, b.radius().min(0.45));
                // Walled in by what was built around them: they squeeze through to where there is room.
                if !b.kind.is_worker() && !self.paths.0.free_at(at) {
                    at += (self.paths.0.nearest(at) - at).clamp_length_max(0.1);
                }
            }
            self.bodies[i].at = at;
        }
    }

    fn bury(&mut self) {
        if self.bodies.iter().all(Body::alive) {
            return;
        }
        let bodies = std::mem::take(&mut self.bodies);
        let (mut left, mut gone) = (Vec::with_capacity(bodies.len()), Vec::new());
        for b in bodies {
            if b.alive() { left.push(b) } else { gone.push(b) }
        }
        self.bodies = left;
        for b in gone {
            if b.solid() {
                self.paths.0.hold(b.from(), b.size(), false);
            }
            if b.kind.is_tap() && b.amount > 0 && let Some(v) = self.bodies.iter_mut().find(|v| v.kind == Kind::Vent && v.at == b.at) {
                v.amount = b.amount;
            }
            // (Those who changed into something else, or went home, leave nothing.)
            if b.kind.is_land() || b.ends == 1 {
                continue;
            }
            let seen = (0..6).filter(|t| self.sees(*t, &b)).fold(0u8, |m, t| m | 1 << t);
            self.events.push(Event::Died { kind: b.kind, at: b.at, face: b.face, owner: b.owner, seen });
            let d = b.kind.def();
            if d.tags & tag::MECH != 0 && d.ore >= 50 || b.kind.is_building() && d.people == People::Anvil {
                let (at, amount) = (b.at, ((self.cost(b.kind).0 as f32 / d.brood.max(1) as f32).min(d.ore as f32) * WRECK_SHARE * b.built) as u16);
                let at = if d.flies() { self.paths.0.nearest(at) } else { at };
                let ends = self.tick + WRECK_SECONDS * TICKS;
                if amount > 0 {
                    let w = self.add(Kind::Wreck, NOBODY, at);
                    (w.amount, w.ends, w.face) = (amount, ends, b.face);
                }
            }
            if self.players.get(b.owner as usize).is_some_and(|p| p.out) {
                continue;
            }
            self.fall(&b);
            // The hook breaks: half of what hung on it is lost.
            let cargo = b.cargo.into_iter().enumerate().filter(|(n, _)| n % 2 == 0).map(|(_, c)| c).collect();
            self.unload(cargo, b.at, true);
        }
    }

    /// What comes after somebody fell: a cinder, pieces, a bang.
    fn fall(&mut self, b: &Body) {
        let d = b.kind.def();
        // (Those whose time was up did not fall.)
        if b.ends > 0 && b.ends <= self.tick || !b.done() {
            return;
        }
        if d.rises > 0.0 && !b.risen {
            let all = ticks(d.rises * if self.players.get(b.owner as usize).is_some_and(|p| p.knows(Study::Vigil)) { 0.5 } else { 1.0 }) as f32;
            let to = b.orders.iter().rev().find_map(|o| if let Order::Fight(_, to) | Order::Move(_, to) = o { Some(*to) } else { None });
            let c = self.add(Kind::Cinder, b.owner, b.at);
            c.queue = vec![Job { task: Task::Make(b.kind), left: all, all, on: true }];
            (c.rally, c.face, c.kills) = (to.map(|t| (t, 0)).into_iter().collect(), b.face, b.kills);
        }
        if let Some((piece, n)) = d.splits {
            let parts = self.players.get(b.owner as usize).is_some_and(|p| p.knows(Study::Parting));
            let (n, long) = if piece == Kind::Shard && parts { (n + 1, 2.0) } else { (n, 1.0) };
            let ends = self.tick + ticks(if piece == Kind::Shard { SHARD_SECONDS } else { ECHO_SECONDS } * long);
            for k in 0..n {
                let off = [Vec2::new(-0.4, 0.0), Vec2::new(0.4, 0.0), Vec2::new(0.0, 0.4), Vec2::new(0.0, -0.4)][k as usize % 4];
                let spot = self.paths.0.nearest(b.at + off * b.radius().max(0.6) * 1.6);
                self.add(piece, b.owner, spot).ends = ends;
            }
        }
        if d.bursts > 0.0 {
            // (What flies comes down on those below.)
            self.events.push(Event::Burst { kind: b.kind, at: b.at, high: b.flies() });
            for i in 0..self.bodies.len() {
                let o = &self.bodies[i];
                if o.alive() && self.hostile(b.owner, o.owner) && !o.flies() && edge(b.at, 0.0, o) < BURST_REACH {
                    let shield = o.shield;
                    self.wound(i, (shield - d.bursts).max(0.0), (d.bursts - shield).max(0.0), b.owner, 0);
                }
            }
        }
        if b.kind.is_unit() && !b.kind.is_brief() {
            for r in self.bodies.iter_mut().filter(|r| r.kind == Kind::Bellringer && r.alive() && r.at.distance(b.at) < KNELL_REACH) {
                r.energy = (r.energy + KNELL_ENERGY).min(r.kind.def().energy);
            }
        }
    }

    fn grow(&mut self) {
        for g in &mut self.growth {
            *g = g.saturating_sub(1);
        }
        for i in 0..self.bodies.len() {
            let b = &self.bodies[i];
            if b.kind.def().people != People::Bloom || !b.kind.is_building() || !b.done() || !b.alive() {
                continue;
            }
            let most = match b.kind {
                Kind::Hive => 11.0,
                Kind::Sporecap => 9.0,
                _ => 5.0,
            };
            // (The first hive has been there for a while.)
            let reach = if self.tick <= 10 { most } else { (b.reach + 0.12).min(most) };
            self.bodies[i].reach = reach;
            let at = self.bodies[i].at;
            let r = reach as i32 + 1;
            let (cx, cy) = (at.x as i32, at.y as i32);
            for y in cy - r..=cy + r {
                for x in cx - r..=cx + r {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    if p.distance_squared(at) <= reach * reach && let Some(i) = self.paths.0.index(x, y) && !self.lay.hard[i] {
                        self.growth[i] = 24;
                    }
                }
            }
        }
    }

    /// What every team sees.
    fn look(&mut self) {
        for s in &mut self.sight {
            s.iter_mut().for_each(|v| *v = (*v).min(1));
        }
        let (w, h) = (self.lay.wide as i32, self.lay.tall as i32);
        for b in &self.bodies {
            if b.owner == NOBODY || !b.alive() {
                continue;
            }
            let team = self.players.get(b.owner as usize).map_or(6, |p| p.team) as usize;
            let Some(sight) = self.sight.get_mut(team) else { continue };
            let d = b.kind.def();
            let r = if !b.done() { 4.0 } else if b.buried() { d.sight * 0.7 } else { d.sight };
            let eyes = d.sees_hidden && b.done();
            let top = if d.flies() { 9 } else { self.lay.level[self.lay.tile(b.at)] };
            let (cx, cy) = (b.at.x as i32, b.at.y as i32);
            let n = r as i32;
            for y in (cy - n).max(0)..=(cy + n).min(h - 1) {
                for x in (cx - n).max(0)..=(cx + n).min(w - 1) {
                    if ((x - cx) * (x - cx) + (y - cy) * (y - cy)) as f32 <= r * r {
                        let i = (y * w + x) as usize;
                        if self.lay.level[i] <= top {
                            sight[i] = sight[i].max(if eyes { 3 } else { 2 });
                        }
                    }
                }
            }
        }
        self.director.show(&mut self.sight, self.tick, w, h);
        for (team, sight) in self.sight.iter().enumerate().take(7) {
            for (i, _) in sight.iter().enumerate().filter(|s| *s.1 >= 2) {
                self.grown[i] = self.grown[i] & !(1 << team) | ((self.growth[i] > 0) as u8) << team;
            }
        }
        for b in self.bodies.iter().filter(|b| matches!(b.kind, Kind::Ore | Kind::Vent)) {
            let known = self.stock.entry(b.id).or_insert([b.amount; 7]);
            for (t, k) in known.iter_mut().enumerate() {
                if self.sight.get(t).is_some_and(|s| s[self.lay.tile(b.at)] >= 2) {
                    *k = b.amount;
                }
            }
        }
    }

    /// Worth of a player's army.
    pub fn army(&self, player: u8) -> u32 {
        self.mine(player).filter(|b| b.kind.is_army()).map(|b| b.kind.def().worth() as u32).sum()
    }

    fn note(&mut self) {
        for p in 0..self.players.len() {
            if self.players[p].out {
                continue;
            }
            let army = self.army(p as u8);
            let workers = self.mine(p as u8).filter(|b| b.kind.is_worker()).count() as u16;
            let t = &mut self.players[p].tale;
            t.best = t.best.max(army);
            t.line.push((army, t.mined + t.drawn, workers));
        }
    }

    /// Out of the game: all that is theirs falls down.
    pub fn lose(&mut self, player: u8) {
        if let Some(p) = self.players.get_mut(player as usize) && !p.out {
            p.out = true;
            p.bot = None;
            self.events.push(Event::Out(player));
            for b in self.bodies.iter_mut().filter(|b| b.owner == player) {
                b.hp = 0.0;
            }
        }
    }
}

/// Next to each field of ore, the place from which it is nearest.
fn sites(land: &Land, lay: &Lay) -> Vec<Spot> {
    let mut fields: Vec<Vec<Vec2>> = Vec::new();
    for (o, _) in &land.ores {
        let p = middle(*o);
        match fields.iter_mut().find(|f| f.iter().any(|q| q.distance(p) < 5.0)) {
            Some(f) => f.push(p),
            None => fields.push(vec![p]),
        }
    }
    let mut out: Vec<Spot> = Vec::new();
    for f in fields.iter().filter(|f| f.len() >= 3) {
        let mean = f.iter().sum::<Vec2>() / f.len() as f32;
        let mut best: Option<(f32, Spot)> = None;
        for y in -11..=11 {
            for x in -11..=11 {
                let at = (mean.x as i32 + x, mean.y as i32 + y);
                if at.0 < 3 || at.1 < 3 || at.0 >= land.wide as i32 - 3 || at.1 >= land.tall as i32 - 3 {
                    continue;
                }
                let spot = (at.0 as u16, at.1 as u16);
                let far: f32 = f.iter().map(|o| o.distance(middle(spot))).sum();
                if best.is_some_and(|b| far >= b.0) || !lay.room(land, spot, 5) {
                    continue;
                }
                let from = corner(spot, 5);
                let near = |o: Spot, s: u8| crate::land::gap(from, 5, o, s) < 3;
                if !land.ores.iter().any(|(o, _)| near(*o, 1)) && !land.vents.iter().any(|v| near(*v, 3)) {
                    best = Some((far, spot));
                }
            }
        }
        out.extend(best.map(|b| b.1));
    }
    out
}

impl Body {
    /// All but the lists: enough to walk to it or shoot at it.
    fn clone_lite(&self) -> Body {
        Body { id: self.id, kind: self.kind, owner: self.owner, at: self.at, face: self.face, hp: self.hp, shield: self.shield, built: self.built, stance: self.stance, amount: self.amount, kills: self.kills, ..Default::default() }
    }
}
