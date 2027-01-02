//! The game itself: who is in it, what time it is, and what they do to each other. One machine keeps
//! the world; every machine keeps its own hero, and asks for whatever is not its own ([`Ask`]). What
//! comes of it is told to everybody ([`Tell`]).

use super::{
    others::Shows,
    touch::{How, Shared, State},
    bag::Item,
    body::{Hero, Input, Life, TALL, WIDE, xz},
    car::Car,
    director::{Director, Event, Stage},
    foe::{Foe, Side},
    places::{Changed, Places, What},
    story::Quest,
    together::{Known, Pinged, Pointed, Note, Noted},
    deeds::Task,
    loot::{Came, Drop, Loot},
    world::{CHUNK, chunk_of},
};
use crate::data::{
    cues::Cue,
    guns::GunSeed,
    blades::BladeSeed,
    recipes::Works,
    skills::{Boost, Perk, Skill},
    stuff::{Element, Heap, Stuff},
};
use glam::{IVec2, Vec2, Vec3};
use oz_core::{cost, model::Paint, rng::Rng};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Seconds of one step of the rules.
pub const STEP: f32 = 1.0 / 60.0;
/// The hours in which there is a little light, the last minute of them with the siren going; and
/// those in which there is none.
pub const GREY_SECONDS: f64 = 780.0;
pub const SIREN_SECONDS: f64 = 60.0;
pub const CURFEW_SECONDS: f64 = 300.0;
pub const DAY_SECONDS: f64 = GREY_SECONDS + CURFEW_SECONDS;
/// How much faster the clock goes while everybody sleeps.
const SLEEP_TIMES: f64 = 22.0;
/// Metres round the fire at home in which nothing dares to come.
pub const SANCTUARY: f32 = 74.0;
/// And round the middle of the fair, out to its corners.
pub const FAIR_SAFE: f32 = 46.0;
/// The most who can be out there together.
pub const MOST_PLAYERS: usize = 4;

/// Metres within which something that happens to everybody happens to one.
const NEAR_EVENT: f32 = 24.0;
/// From how many metres one gets to know somebody, and what one learns by it.
const MEETS_FROM: f32 = 26.0;
const MEETING: f32 = 15.0;
/// And what counts as close by, for whoever fights.
const CLOSE: f32 = 6.0;
/// Health the Reaper gives for each one felled with a blade.
const REAPS: f32 = 9.0;

/// Which of the players: the one who keeps the world is 0.
pub type Who = u8;

/// What part of the day it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Grey,
    Siren,
    Curfew,
}
impl Phase {
    pub fn curfew(self) -> bool {
        self == Phase::Curfew
    }
    pub fn name(self) -> &'static str {
        ["CLEAR", "THE BLACK COMES", "THE BLACK"][self as usize]
    }
}

/// Whose something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Whose {
    Hero(Who),
    Foe(u32),
}

/// What flies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotKind {
    Rocket,
    Bolt,
    Bullet,
    Thrown(Stuff),
    /// It comes from above, and goes off where it lands.
    Parcel,
    /// The same, from much further up, and it was worth something once.
    Star,
}

/// Something on its way through the air.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub id: u32,
    pub whose: Whose,
    pub at: Vec3,
    pub vel: Vec3,
    pub gravity: f32,
    pub kind: ShotKind,
    pub harm: f32,
    pub reach: f32,
    pub element: Element,
    /// Seconds until it is over by itself.
    pub left: f32,
    pub level: u8,
}

/// Something that lies there and burns, shines or plays.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Patch {
    pub at: Vec3,
    pub what: Stuff,
    pub left: f32,
    pub harm: f32,
    /// Who threw it. Only whoever keeps the world has to know.
    #[serde(skip)]
    pub by: Option<Who>,
}

/// A hit on its way to whoever keeps count.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Blow {
    pub foe: u32,
    pub harm: f32,
    pub shake: f32,
    pub element: Element,
    pub takes: bool,
    pub push: Vec2,
    pub head: bool,
    pub at: Vec3,
    pub blade: bool,
}

/// Where things are kept that belong to everybody.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Keep {
    /// The one at home.
    Stash,
    Chest(IVec2, u32),
    Boot(u32),
}

/// What is asked of the one who keeps the world.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Ask {
    Leave { at: Vec3, heaps: Vec<Heap> },
    Toss { at: Vec3, vel: Vec3, item: Item },
    Fired { from: Vec3, to: Vec3, gun: GunSeed },
    MendNear { at: Vec3, by: f32 },
    Batter { chunk: IVec2, gate: u16, harm: f32 },
    Damage { chunk: IVec2, id: u32, harm: f32 },
    Blasted { at: Vec3, reach: f32, element: Element },
    Blow(Blow),
    Parried { foe: u32 },
    Launch(Shot),
    Patch(Patch),
    Noise { at: Vec3, metres: f32 },
    /// A door opened or shut.
    Gate { chunk: IVec2, gate: u16 },
    Board { chunk: IVec2, gate: u16, health: f32 },
    Unboard { chunk: IVec2, gate: u16 },
    Open { chunk: IVec2, hold: u16, luck: f32 },
    Clear { chunk: IVec2, mess: u16 },
    Page { chunk: IVec2, page: u16 },
    Lamp { chunk: IVec2, lamp: u16 },
    Place { what: Works, at: Vec3, turn: u8 },
    TakeDown { chunk: IVec2, id: u32 },
    Toggle { chunk: IVec2, id: u32 },
    Grab { id: u32 },
    Store { chest: Keep, heap: Option<Heap>, item: Option<Item> },
    Fetch { chest: Keep, heap: Option<Heap>, item: Option<Item> },
    Sit { car: u32, seat: u8 },
    Rise,
    Fix { car: u32, part: u8, by: f32 },
    Refuel { car: u32, litres: f32 },
    /// To the brim, at a pump.
    Pump { car: u32 },
    /// The whole of it, for tokens.
    Service { car: u32 },
    Answer { event: u32 },
    /// Something of a meeting is used, and what was given for it.
    Meet { id: u32, n: u8, paid: Option<Heap> },
    Hire { at: Vec3, name: String },
    Accept { quest: Quest },
    HandIn { quest: u32 },
    Drop { quest: u32 },
    /// Somebody begins to get this one up, or lets go of them.
    Raise { who: Who, on: bool, more: bool },
    /// What the others see and hear of what one does.
    Shows(Vec<Shows>),
    /// One that goes along is to wait, or to come along again.
    Friend { id: u32 },
    Ping { at: Vec3, what: Pointed },
    Say { words: u8 },
    Tune { good: f32, longer: bool },
    /// A place on the map everybody is to see, or none any more.
    Mark { at: Option<Vec3> },
    /// A note on the map at a place, in place of what was noted there, or none any more.
    Note { at: Vec3, what: Option<Note> },
    /// Something said at a table where two trade.
    Table(super::trade::Says),
    /// Embers into the great fire.
    Kindle { many: u16 },
    /// The bell at the Pit.
    Ring,
    /// A race, a range or a mast is to begin.
    Begin { what: super::pastime::Sport, at: Vec3 },
    /// A target was hit.
    Target { n: u8 },
    /// The ball goes that way.
    Kick { vel: Vec3 },
    /// Something hangs on the magnet: how steady the hand was.
    Fish { at: Vec3, well: f32 },
    Dig { at: Vec3 },
    /// One of the two wheels of a vault.
    Wheel { at: Vec3 },
    /// The stake is paid.
    Dice { at: Vec3 },
    /// The night tram is called to where somebody stands, and goes there.
    Tram { at: Vec3, to: Vec3 },
    /// Soup for everybody round a place; and a fuse for all who are down.
    Soup { at: Vec3 },
    Fuse,
    Firework { at: Vec3 },
    /// A thief has so many of one's tokens.
    Stolen { foe: u32, many: u16 },
    /// Something handed to another, wherever they are.
    Hand { to: Who, what: Loot },
    /// A car nobody drives was run into, and goes on like that.
    Shove { car: u32, vel: Vec2 },
    /// A thing held up for the others to see.
    Show { what: Item },
    /// A part of a car is hit, and that much worse for it.
    Dent { car: u32, part: u8, by: f32 },
    /// Land that has been seen, and what was found on it.
    Seen { chunks: Vec<IVec2>, found: Option<Known> },
    /// Taken straight out of a chest, for something made or built beside it.
    Spend { chest: Keep, heaps: Vec<Heap> },
    /// Something everybody should hear of.
    Tell { words: String },
    Hello { life: Box<Life> },
    Bye,
    /// Somebody lays a hand on something, or a shot meets it: which, how, and from which way.
    Touch { chunk: IVec2, n: u16, how: How, way: Vec2 },
    /// An elevator is wanted on a floor.
    Lift { chunk: IVec2, n: u8, floor: u8 },
}

/// What everybody, or one of them, is told.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Tell {
    Roster(Vec<Named>),
    Chunk(IVec2, Changed),
    Drop(Drop),
    Gone(u32),
    /// Something found.
    Give(Loot),
    /// Something that had been somebody's already: it is no find, and nothing is added to it.
    Back(Loot),
    /// It was not there any more: what was given for it comes back.
    Refund(Vec<Heap>),
    Quests(Vec<Quest>, u8),
    /// Something of the long story is told: of which chapter, and what.
    Tale(u8, super::story::Beat),
    Events(Vec<Event>),
    Encounters(Vec<super::encounters::Encounter>),
    /// Everybody so near is thrown aside, and hurt.
    Shoved { at: Vec3, reach: f32, harm: f32, push: Vec3, away: f32 },
    Shot(Shot),
    Patch(Patch),
    Blast { at: Vec3, reach: f32, element: Element },
    Cue { cue: Cue, at: Vec3 },
    Judge { foe: u32, attack: u8, at: Vec3, way: Vec2 },
    Died { foe: u32, at: Vec3, kind: crate::data::foes::Kind, by: Whose, blade: bool, level: u8, again: bool },
    Paid { tokens: u16, learned: f32, words: String },
    Toast(String),
    Speech { at: Vec3, words: String },
    Note(u16),
    /// Somebody is on their feet again, and who did it.
    Raised { who: Who, by: Who, more: bool },
    Shows { who: Who, all: Vec<Shows> },
    Mend(f32),
    /// Somebody is suddenly better off, or something is.
    Rises { at: Vec3, good: bool },
    /// What the great fire has had by now, and whether that was enough for the next step.
    Kindled { embers: u16, more: bool },
    Hearth(u16),
    /// How it stands in the Pit.
    Bout { now: Option<super::pit::Bout>, best: u16 },
    Pastime(Option<super::pastime::Pastime>),
    /// Somebody stands by the mast that is waking, or nobody does.
    Held(bool),
    Target { at: Vec3, friend: bool, who: Who },
    Ball(super::ball::Ball),
    Goal { side: u8, score: [u8; 2] },
    Firework { at: Vec3 },
    /// Where something is buried that is known of.
    Hoards(Vec<Vec3>),
    Wheel { at: Vec3, left: f32, who: Who },
    Pot(Option<super::pastime::Pot>),
    Rolled(super::pastime::Rolled),
    Today(super::pastime::Today),
    /// What was done where, today.
    Did(Vec<((i32, i32, u8), u8)>),
    /// Everybody near this eats until they are as good as new.
    Feast { at: Vec3 },
    /// Somebody close by took the night tram, and takes this one along.
    Aboard { to: Vec3 },
    /// Everybody near this weighs next to nothing for a while.
    Floats { at: Vec3, seconds: f32 },
    Fired { who: Who, from: Vec3, to: Vec3, gun: GunSeed },
    Seat(Option<(u32, u8)>),
    Car(Box<Car>),
    CarGone(u32),
    Ping { who: Who, at: Vec3, what: Pointed },
    Say { who: Who, words: u8 },
    Tune { good: f32, at: Vec3, longer: bool },
    Dawn(u32),
    Marks(Vec<(Who, Vec3)>),
    Notes(Vec<Noted>),
    Table(super::trade::Hears),
    Handed { from: Who, what: Loot },
    Shown { by: Who, what: Item },
    Seen { chunks: Vec<IVec2>, found: Vec<Known> },
    Keep(Keep, Vec<u16>, Vec<Item>),
    /// Rounds somebody near found for everybody.
    Rounds(crate::data::stuff::Heap),
    /// What came of a hand laid on something, how it is now, and what is said of it.
    Touched { chunk: IVec2, n: u16, how: How, state: State, words: String },
    /// What is known of secrets, walls and records.
    Shared(Shared),
    /// Somebody found one.
    Secret { n: u8, who: Who, at: Vec3 },
    /// How far a tower has been climbed, or that it is nobody's any more.
    Climb { chunk: IVec2, climb: Option<super::garrison::Climb> },
    /// How an elevator is.
    Cab { chunk: IVec2, n: u8, lift: super::lift::Lift },
    /// A lift lets one out there.
    Lifted { at: Vec3 },
    /// Water comes down over everything near.
    Wet { at: Vec3 },
}

/// Who is who.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub id: Who,
    pub name: String,
    pub paint: u8,
    pub level: u8,
}

/// What another player looks like from here, as they say it themselves.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pose {
    pub at: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// The share that is left, from 0 to 1.
    pub health: f32,
    pub down: Option<f32>,
    pub crouch: bool,
    pub lamp: bool,
    pub resting: bool,
    pub aim: f32,
    /// 0: nothing, 1: a blow, 2: a dodge, 3: blocking, 4: reloading, [`THROWS`], [`EATS`], [`MENDS`],
    /// [`REELS`], [`WORKS`], from [`EMOTES_FROM`] on one of the [`EMOTES`]; and seconds into it.
    pub doing: u8,
    pub t: f32,
    /// Which blow; of what is thrown or swallowed, which [`Stuff`].
    pub blow: u8,
    /// They stand on something.
    pub grounded: bool,
    pub gun: Option<GunSeed>,
    pub blade: Option<BladeSeed>,
    pub seat: Option<(u32, u8)>,
    pub seen: f32,
    pub noise: f32,
    pub stories: bool,
    pub back_to_back: bool,
    pub shares: bool,
    /// They carry an ember, or run hot: seen from far off.
    pub ember: bool,
    pub hot: bool,
    /// Any car they sit in lasts longer.
    pub roadie: bool,
    /// What they build stands up to more, and turrets near them hit harder: by so much.
    pub builds: f32,
    pub turrets: f32,
    /// On the way into their seat, or out of it.
    pub board: Option<super::car::Board>,
    /// What of a car they have open.
    pub opens: Option<(u32, super::car::Part)>,
    /// The train they are in, and where in it.
    pub rail: Option<super::train::Aboard>,
}

/// Another player.
#[derive(Clone, Debug)]
pub struct Mate {
    pub id: Who,
    pub name: String,
    pub paint: u8,
    pub level: u8,
    pub pose: Pose,
    pub at: Vec3,
    pub down: bool,
    pub stories: bool,
    pub back_to_back: bool,
    /// Seconds since they were heard of.
    pub since: f32,
}

/// Something that happened, for the eyes and ears on this machine.
#[derive(Clone, Debug)]
pub enum News {
    Learned(Skill, u8),
    Level(u8),
    Step { surface: Paint, loud: f32 },
    Hurt { amount: f32, through: f32, from: Vec3 },
    Toast(String),
    Speech { at: Vec3, words: String },
    Down,
    Died,
    Moved,
    Fired { who: Who, from: Vec3, to: Vec3, gun: GunSeed, silent: bool },
    Harm { at: Vec3, amount: f32, head: bool, element: Element, foe: u32 },
    Blast { at: Vec3, reach: f32, element: Element },
    Struck { at: Vec3, normal: Vec3, paint: Paint },
    Clean,
    Rises { at: Vec3, good: bool },
    /// Something another did or felt, that looks different from outside.
    Others { who: Who, what: Shows },
    /// The white light of it, and whether one looked.
    Flash { at: Vec3, blinds: bool },
    /// One of a kind never seen before.
    Met(crate::data::foes::Kind),
    /// One runs hot.
    Hot,
    /// The long story goes on: who speaks, what they say, and whether it comes over the radio.
    Tale { title: &'static str, words: &'static str, radio: bool },
    /// A piece of it that can be looked at as a film comes right before the words for it.
    Scene { chapter: u8, beat: super::story::Beat, at: Vec3 },
    /// The great fire has had another one.
    Kindled { step: u8, left: u16, more: bool, words: &'static str },
    Reels(u16),
    Round(u16),
    /// A ring of a race is behind one.
    Through(Vec3),
    /// A target falls over.
    Target { at: Vec3, friend: bool, mine: bool },
    Goal { side: u8, score: [u8; 2], over: bool },
    Firework(Vec3),
    /// The dice lie still: whether one has won, if one was in it.
    Rolled { won: Option<bool>, pot: u16, at: Vec3 },
    /// There is less left to do today.
    Today,
    /// Two hands meet.
    Five(Vec3),
    /// So many tokens are gone.
    Robbed(u16),
    Parry { at: Vec3 },
    Dummy(Vec3),
    Cue(Cue),
    CueAt(Cue, Vec3),
    Died2 { at: Vec3, kind: crate::data::foes::Kind, mine: bool },
    Got(Loot),
    Page(u16),
    Paid { tokens: u16, words: String },
    Dawn(u32),
    /// They are at a home of their own now, with so many things that make it one.
    Comfort(u8),
    /// A great one has found somebody for the first time, and where its head is.
    Meets { kind: crate::data::foes::Kind, at: Vec3 },
    Siren,
    Curfew,
    Ping { who: Who, at: Vec3, what: Pointed },
    Found(Known),
    /// Somebody holds a thing up for one to see.
    Shown { by: Who, what: Item },
    Handed { from: Who, what: Loot },
    Crash(f32),
    /// Somebody was run over: where, which way they went, and how hard, from 0 to 1.
    Ram { at: Vec3, way: Vec3, hard: f32 },
    /// The ice cracks under something: 1 is through.
    Ice { at: Vec3, how: f32 },
    /// Something goes down where it broke.
    Sinks { at: Vec3 },
    /// Somebody sits down to trade.
    Trades,
    /// Where one wanted to go is reached.
    Arrived,
    /// The night tram let one out.
    Tram,
    /// A shop, a bench or a chest: a page that opens by itself.
    Opens(Page),
    /// A sound that is played faster or slower than it was made: notes.
    Played { cue: Cue, at: Vec3, rate: f32 },
    /// Something was touched, for the eyes.
    Touched { what: crate::data::touch::Touchy, at: Vec3, how: How, on: bool, broken: bool },
    /// Somebody found a secret; near enough to have part in it, or not.
    Secret { what: crate::data::secrets::Secret, at: Vec3, near: bool },
}

/// A page about something in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    Shop { chunk: IVec2, person: u16 },
    /// Across a table from a friend.
    Trade,
    Bench,
    Cook,
    Chest(Keep),
    Quests(Vec3),
    Car(u32),
    Teacher,
}

/// All that is kept of a world.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WorldSave {
    pub seed: u64,
    pub clock: f64,
    pub changed: Vec<(IVec2, Changed)>,
    pub cars: Vec<Car>,
    pub quests: Vec<Quest>,
    pub chapter: u8,
    pub stash: (Vec<u16>, Vec<Item>),
    pub friends: Vec<(String, crate::data::foes::Kind, u8)>,
    pub ids: u32,
    pub seen: Vec<IVec2>,
    pub known: Vec<Known>,
    pub notes: Vec<Noted>,
    // From version 2 on, at the end: an older one ends here, and has nothing of any of these.
    /// What has been put into the great fire, and whether the first has come down.
    pub embers: u16,
    pub first_fell: bool,
    pub best_round: u16,
    pub pit_ember: u32,
    /// What was bought and learned for tokens, in this world and in those of others.
    pub trades: Vec<Traded>,
    /// A mark for each [`Kind`](crate::data::foes::Kind) one has met.
    pub met: u64,
    // From version 3 on.
    pub hoards: Vec<Vec3>,
    pub today: super::pastime::Today,
    pub did: Vec<((i32, i32, u8), u8)>,
    // At the end since: one written before has nothing of these.
    /// What lies about, that somebody meant to come back for.
    pub lying: Vec<Drop>,
    pub boarded: Boarded,
    /// Who will call again, and why.
    pub owed: Vec<super::encounters::Owed>,
    /// Secrets, writing on walls, records, and what has given what it had.
    pub kept: super::touch::Kept,
    /// Beside which bed whoever plays here wakes up: the last they lay in.
    pub wakes: Option<Vec3>,
    /// Which telling of the long story the number of the chapter goes by (see [`super::story::TELLING`]).
    pub telling: u8,
    /// The marks of `met` for the kinds after the first sixty-four.
    pub met_more: u64,
}

impl WorldSave {
    /// All the marks of who was met, as one.
    pub fn all_met(&self) -> u128 {
        Self::whole(self.met, self.met_more)
    }
    fn whole(first: u64, more: u64) -> u128 {
        u128::from(first) | u128::from(more) << u64::BITS
    }
    /// The same marks, as the two halves they are kept in.
    pub fn halves(met: u128) -> (u64, u64) {
        (met as u64, (met >> u64::BITS) as u64)
    }
    /// For one from before the land was made differently: the same numbers in a chunk are other cupboards,
    /// lamps, heaps and pages now, so what is known of those is forgotten. What people built, boarded up and
    /// stashed stays, and so do vaults and masts, which have numbers of their own.
    pub fn after_the_land_changed(&mut self) {
        for (_, c) in &mut self.changed {
            c.opened.retain(|n, _| *n >= super::pastime::VAULT);
            for list in [&mut c.dark, &mut c.cleared, &mut c.taken] { list.clear() }
        }
        self.changed.retain(|(_, c)| *c != Changed::default());
    }
}

/// What the boards under the outermost one of a door or window hold, the lowest first: by chunk and gate.
pub type Boarded = BTreeMap<(i32, i32, u16), Vec<f32>>;

/// What the shops of one world have sold somebody. Kept, so that going out and coming in again fills no
/// shelf and buys no second lesson.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Traded {
    pub seed: u64,
    pub taught: u32,
    pub bought: Vec<((i32, i32, u16), u32)>,
}
/// How many worlds are remembered.
const WORLDS: usize = 8;

pub struct Game {
    pub me: Who,
    /// This is the machine that keeps the world.
    pub keeps: bool,
    pub places: Places,
    pub hero: Hero,
    pub mates: Vec<Mate>,
    /// Who gets whom up. Whoever keeps the world counts; everybody has the same.
    pub helps: Vec<super::help::Help>,
    pub(super) helping: Option<super::help::Helping>,
    /// The great ones that have been met face to face since one came in.
    pub(super) met_great: Vec<u32>,
    /// What came from the others and is shown when it was.
    pub lines: super::far::Lines,
    /// How much of the news the others know of.
    pub(super) shared_to: usize,
    pub foes: Vec<Foe>,
    /// How everybody was last drawn: what is shot at is what is seen.
    pub shown: super::shown::Shown,
    pub cars: Vec<Car>,
    pub drops: Vec<Drop>,
    pub shots: Vec<Shot>,
    pub patches: Vec<Patch>,
    pub events: Vec<Event>,
    pub encounters: Vec<super::encounters::Encounter>,
    /// Something of them has changed that the others have not been told yet.
    pub(super) meets_changed: bool,
    /// Which way those of them that walk have in mind.
    pub(super) strolls: std::collections::HashMap<u32, super::encounters::Stroll>,
    pub pace: super::pace::Pace,
    pub owed: Vec<super::encounters::Owed>,
    pub quests: Vec<Quest>,
    /// Which of them this player has before their eyes.
    pub follows: super::story::Follows,
    pub chapter: u8,
    /// What stands where the last chapter ended, and where that was.
    pub scene: Option<(Vec3, crate::data::lore::Scene)>,
    /// Which quests are being stood by, and for how long nobody of each that hides has fallen.
    pub(super) stands: Vec<super::story::Stand>,
    pub(super) sought: HashMap<u32, (u8, f32)>,
    /// How often MARROW has called in this chapter, and which one that is.
    pub(super) calls: Option<(u8, u8, f32)>,
    pub stash: (Vec<u16>, Vec<Item>),
    pub clock: f64,
    pub news: Vec<News>,
    pub rng: Rng,
    pub task: Option<Task>,
    /// What takes a while and goes on by itself.
    pub work: Option<super::deeds::Work>,
    /// What is being made, the one in hand first.
    pub making: Vec<super::deeds::Making>,
    /// What the middle of the view was on a moment ago: it is not let go of for something as good.
    pub(super) looked: Option<super::deeds::Thing>,
    /// The car a pump fills, where several stand: the one last sat in, until another is chosen.
    pub(super) fuels: Option<u32>,
    /// How many boards each tree has given already, and how often each opening has taught one something.
    pub(super) chopped: HashMap<super::touch::Spot, u16>,
    pub(super) nailed: HashMap<(IVec2, u16), u8>,
    /// Seconds one has stood at a pump at the wheel; less than nothing when that has been seen to.
    pub(super) at_pump: f32,
    /// What this machine wants from the one that keeps the world, when it is not itself.
    pub asked: Vec<Ask>,
    /// What is to be told, and to whom: nobody in particular means everybody.
    pub told: Vec<(Option<Who>, Tell)>,
    pub director: Director,
    /// Who is looking for a way just now, how far they have got, and in which step they last went on with it.
    pub(super) seeking: Option<(u32, super::path::Search, u64)>,
    pub ids: u32,
    shot_ids: u32,
    pub steps: u64,
    /// Everybody is asleep.
    pub sleeping: bool,
    /// What the hero has bought, and what they were offered, today.
    pub bought: BTreeMap<(i32, i32, u16), u32>,
    pub taught: u32,
    /// The day on which one last drank, counted from 1.
    pub drank: u32,
    /// The stove last cooked on, and until which step it stays warm.
    pub stove: Option<(Vec3, u64)>,
    trades: Vec<Traded>,
    /// What there was no room for, and until which step that need not be said again.
    pub(super) no_room: Vec<(Stuff, u64)>,
    /// What was asked for lately and has been brought: whoever brings it a moment later has theirs back.
    pub(super) brought: Vec<(u32, crate::data::stuff::Heap)>,
    /// A mark for each [`Kind`](crate::data::foes::Kind) one has met.
    pub met: u128,
    pub embers: u16,
    pub first_fell: bool,
    /// A star on its way down has one in it.
    pub(super) owes_ember: bool,
    pub bout: Option<super::pit::Bout>,
    pub best_round: u16,
    /// Something has just left the hands of the hero for good: worth writing down.
    pub gave: bool,
    /// What lies there and is to be put on as soon as one has it.
    pub(super) wish: super::swaps::Wish,
    pub(super) next_hand: super::swaps::Next,
    pub(super) pit_ember: u32,
    pub(super) pit_hurries: f32,
    /// From which step on each car, and the train, is heard to sound its horn again.
    pub(super) honked: HashMap<u32, u64>,
    pub(super) train_blew: u64,
    /// From which step on a train hurts whoever drives again.
    pub(super) train_struck: u64,
    /// The last black somebody has lived through.
    lived: u32,
    /// What the reels show, for how long they have run, and what was won.
    pub reels: Option<([u8; 3], f32, u16)>,
    /// What they are at together, and the rings when it is a race.
    pub pastime: Option<super::pastime::Pastime>,
    pub(super) runs: super::speaker::Runs,
    pub rings: Vec<Vec3>,
    /// Somebody stands near enough to the mast that is waking; seconds until more of them come.
    pub mast_held: bool,
    pub(super) mast_wave: f32,
    /// What is buried and known of.
    pub hoards: Vec<Vec3>,
    pub(super) hoard_glint: f32,
    /// Wheels that are turned: which, seconds left, and by whom.
    pub wheels: Vec<(Vec3, f32, Who)>,
    pub pot: Option<super::pastime::Pot>,
    /// What the dice show, and for how long they have.
    pub rolled: Option<(super::pastime::Rolled, f32)>,
    pub today: super::pastime::Today,
    pub did: Vec<((i32, i32, u8), u8)>,
    pub(super) boarded: Boarded,
    /// Everything that is not as it was made, for a while; what is kept of it; and what one's hands are at.
    pub touches: super::touch::Touches,
    pub kept: super::touch::Kept,
    pub(super) clues: super::secrets::Clues,
    pub fiddle: Option<super::touch::Fiddle>,
    pub fiddled: f32,
    pub ball: super::ball::Ball,
    pub(super) touched: f32,
    pub pings: Vec<Pinged>,
    /// Where each of them wants to go.
    pub marks: Vec<(Who, Vec3)>,
    /// What they have written on the map.
    pub notes: Vec<Noted>,
    /// Tables at which two trade: of all of them, for whoever keeps the world, and one's own.
    pub tables: Vec<super::trade::Laid>,
    pub table: Option<super::trade::Seat>,
    pub(super) sat: bool,
    /// Which chunks somebody has seen, and the places worth a name among them.
    pub seen: HashSet<IVec2>,
    pub known: Vec<Known>,
    /// By which bed the hero wakes: the last they lay in.
    pub wakes: Option<Vec3>,
}

/// Where everybody begins, looking north at the great fire, and where they wake when there is no bed for them.
/// How much of what a shot does to somebody it does to a door, a pane or a wall that was built.
const THROUGH_A_DOOR: f32 = 0.4;
/// Metres from whatever burns within which nothing is taken to be between: it may stand in something.
const STANDS_IN: f32 = 0.9;
/// Metres from an engine within which one is plugged into it.
const PLUGS: f32 = 5.0;
const BY_THE_FIRE: Vec3 = Vec3::new(32.0, 0.1, 39.0);

/// Metres round somebody within which what was put up makes the place their home.
pub(super) const HOME_REACHES: f32 = 11.0;

impl Game {
    /// A world as it is before anybody has done anything.
    pub fn new(seed: u64, life: Life) -> Self {
        Self::open(WorldSave { seed, ..WorldSave::default() }, life)
    }

    pub fn open(save: WorldSave, life: Life) -> Self {
        let mut places = Places::new(save.seed);
        places.changed = save.changed.into_iter().collect();
        let mut g = Self {
            follows: super::story::Follows::AsItComes, me: 0, keeps: true, places, hero: Hero::new({ let mut life = life; life.put_right(); life }, Vec3::new(32.0, 0.5, 48.0)), mates: Vec::new(), helps: Vec::new(), met_great: Vec::new(), helping: None, lines: super::far::Lines::default(), shared_to: 0, foes: Vec::new(), shown: super::shown::Shown::new(), cars: save.cars, drops: save.lying, shots: Vec::new(), patches: Vec::new(), events: Vec::new(), encounters: Vec::new(), meets_changed: false, pace: super::pace::Pace::default(), owed: save.owed, quests: save.quests, chapter: save.chapter, scene: None, calls: None, stash: save.stash, clock: save.clock,
            news: Vec::new(), rng: Rng::new(save.seed ^ save.clock.to_bits()), task: None, work: None, making: Vec::new(), looked: None, fuels: None, chopped: HashMap::new(), nailed: HashMap::new(), at_pump: 0.0, asked: Vec::new(), told: Vec::new(), director: Director::default(), seeking: None, ids: save.ids.max(1), shot_ids: 0, steps: 0, sleeping: false, bought: BTreeMap::new(), taught: 0, drank: 0, stove: None, trades: Vec::new(), touches: HashMap::new(), kept: save.kept, clues: super::secrets::Clues::default(), fiddle: None, fiddled: 0.0, train_struck: 0, lived: super::black::which(save.clock, Vec3::new(32.0, 0.0, 32.0)).max(0) as u32, strolls: std::collections::HashMap::new(), no_room: Vec::new(), brought: Vec::new(), met: WorldSave::whole(save.met, save.met_more), embers: save.embers, first_fell: save.first_fell, owes_ember: false, bout: None, gave: false, wish: None, next_hand: None, best_round: save.best_round, pit_ember: save.pit_ember, pit_hurries: 0.0, honked: HashMap::new(), train_blew: 0, pastime: None, runs: Default::default(), rings: Vec::new(), mast_held: true, mast_wave: 0.0, hoards: save.hoards, hoard_glint: 0.0, wheels: Vec::new(), pot: None, rolled: None, today: save.today, did: save.did, boarded: save.boarded, ball: super::ball::Ball::default(), touched: 0.0, reels: None, pings: Vec::new(), marks: Vec::new(), notes: save.notes, tables: Vec::new(), table: None, sat: false, seen: save.seen.into_iter().collect(), known: save.known, wakes: save.wakes, stands: Vec::new(), sought: HashMap::new(),
        };
        if save.telling < super::story::TELLING { g.told_anew() }
        // Before anything is held against the most there can be.
        g.hero.hearth = g.hearth_health();
        // Whoever left while they were down gets up again.
        if g.hero.life.health <= 0.0 { g.hero.life.health = g.hero.most() * super::body::GETS_UP_WITH }
        let bed = g.bed();
        g.move_to(bed);
        g.face_the_room();
        g.news.clear();
        if g.quests.is_empty() && g.chapter == 0 {
            // The first thing anybody sees is the fire and who sits round it, not a bedroom wall.
            g.move_to(BY_THE_FIRE);
            g.hero.yaw = 0.0;
            g.news.clear();
            g.begin_story();
        }
        for (name, kind, level) in save.friends {
            let beside = g.places.free_near(g.hero.at + Vec3::X, super::body::WIDE, super::body::TALL, 3.0).unwrap_or(bed);
            g.befriend(name, kind, level, beside);
            // They are at home, and stay there until somebody asks them along.
            if let Some(f) = g.foes.last_mut() { f.heel = super::foe::Heel::Waits }
        }
        if !g.foes.is_empty() { g.news.clear() }
        g
    }

    /// For somebody who comes to another's world.
    pub fn guest(seed: u64, clock: f64, me: Who, life: Life) -> Self {
        let mut g = Self::open(WorldSave { seed, clock, chapter: 99, ..WorldSave::default() }, life);
        (g.me, g.keeps, g.chapter) = (me, false, 0);
        g
    }

    /// Takes up again what was bought in this world.
    pub fn remember(&mut self, trades: Vec<Traded>) {
        self.trades = trades;
        let seed = self.places.world.seed;
        if let Some(n) = self.trades.iter().position(|t| t.seed == seed) { let t = self.trades.remove(n); (self.taught, self.bought) = (t.taught, t.bought.into_iter().collect()) }
    }
    /// What was bought here, before what was bought elsewhere.
    pub fn dealt(&self) -> Vec<Traded> {
        let day = self.day();
        let here = Traded { seed: self.places.world.seed, taught: self.taught, bought: self.bought.iter().filter(|(_, d)| **d >= day).map(|(k, d)| (*k, *d)).collect() };
        std::iter::once(here).chain(self.trades.iter().cloned()).take(WORLDS).collect()
    }

    /// Whoever is seen for the first time is something to remember.
    fn meets(&mut self) {
        if !self.steps.is_multiple_of(30) || self.hero.down.is_some() { return }
        let eye = self.hero.eye();
        let new = self.foes.iter().filter(|f| f.alive() && f.wild() && f.awake() && self.met & (1 << f.kind as u32) == 0 && f.at.distance(eye) < MEETS_FROM).find(|f| self.places.sees(eye, f.middle())).map(|f| f.kind);
        if let Some(k) = new {
            self.met |= 1 << k as u32;
            self.news.push(News::Met(k));
            self.grow(MEETING + 10.0 * f32::from(k.facts().from_level));
        }
    }
    /// How many of them one has met, and how many there are.
    pub fn acquaintances(&self) -> (u32, usize) {
        (self.met.count_ones(), crate::data::foes::Kind::MANY - 1)
    }

    pub fn save(&self) -> WorldSave {
        WorldSave {
            hoards: self.hoards.clone(), today: self.today, did: self.did.clone(), lying: self.drops.iter().filter(|d| d.is_there()).copied().collect(), boarded: self.boarded.clone(), owed: self.all_owed(), kept: self.kept.clone(), wakes: self.wakes, telling: super::story::TELLING,
            embers: self.embers, // One still on its way down has to come again.
            first_fell: self.first_fell && !self.owes_ember, best_round: self.best_round, pit_ember: self.pit_ember, trades: self.dealt(), met: WorldSave::halves(self.met).0, met_more: WorldSave::halves(self.met).1,
            seed: self.places.world.seed, clock: self.clock, changed: self.places.changed.iter().filter(|(_, c)| **c != Changed::default()).map(|(c, k)| (*c, k.clone())).collect(), cars: self.cars.iter().filter(|c| c.used).cloned().map(|mut c| { c.seats = [None; 4]; c }).collect(),
            quests: self.quests.clone(), chapter: self.chapter, stash: self.stash.clone(), friends: self.foes.iter().filter(|f| f.side == Side::Friend).map(|f| (f.name.clone().unwrap_or_default(), f.kind, f.level)).collect(), ids: self.ids, seen: self.seen.iter().copied().collect(), known: self.known.clone(), notes: self.notes.clone(),
        }
    }

    // ---- What time it is ----

    pub fn day(&self) -> u32 {
        (self.clock / DAY_SECONDS) as u32
    }
    /// Seconds since the black went by, where the hero is.
    pub fn hour(&self) -> f64 {
        super::black::since(self.clock, self.hero.at)
    }
    /// What it is like where the hero is.
    pub fn phase(&self) -> Phase {
        self.phase_at(self.hero.at)
    }
    /// What it is like there.
    pub fn phase_at(&self, at: Vec3) -> Phase {
        super::black::phase(self.clock, at)
    }
    /// The how manieth black comes next there, or is there.
    pub fn which(&self, at: Vec3) -> u32 {
        super::black::which(self.clock, at).max(0) as u32
    }
    /// Seconds until the part of the day after this one that matters: the curfew, or the grey.
    pub fn until(&self) -> f64 {
        if self.phase().curfew() { DAY_SECONDS - self.hour() } else { GREY_SECONDS - self.hour() }
    }
    /// How much light there is out there, from 0 to 1.
    pub fn grey(&self) -> f32 {
        super::black::light(self.clock, self.hero.at) * self.hearth_light()
    }

    // ---- Who is where ----

    /// Where everybody is: the hero first.
    pub fn everybody(&self) -> impl Iterator<Item = Vec3> + '_ {
        std::iter::once(self.hero.at).chain(self.mates.iter().map(|m| m.at))
    }
    pub fn players(&self) -> usize {
        1 + self.mates.len()
    }
    pub fn friends_near(&self, metres: f32) -> usize {
        self.foes.iter().filter(|f| f.side == Side::Friend && f.alive() && f.at.distance(self.hero.at) < metres).count()
    }
    /// The middle of the safe place this is in: home, or the fair.
    pub fn safe_middle(at: Vec3) -> Option<Vec2> {
        let mid = |c: IVec2| (c.as_vec2() + 0.5) * CHUNK;
        [(mid(IVec2::ZERO), SANCTUARY), (mid(super::fairground::AT), FAIR_SAFE)].into_iter().find(|(m, r)| xz(at).distance(*m) < *r).map(|m| m.0)
    }
    pub fn in_sanctuary(at: Vec3) -> bool {
        Self::safe_middle(at).is_some()
    }
    pub fn level_here(&self) -> u8 {
        super::world::level_at(xz(self.hero.at))
    }

    /// Where the hero wakes: by the last bed they lay in, wherever that is; or the nearest cot somebody put up, or home.
    pub fn bed(&mut self) -> Vec3 {
        let at = self.hero.at;
        if let Some(own) = self.wakes {
            self.need_land(own);
            // Boards over every door are taken down from the inside: it need only have room.
            if let Some(p) = self.places.free_near(own - Vec3::Y * 0.3, WIDE, TALL, 3.0) { return p }
        }
        let cot = self.places.changed.values().flat_map(|c| &c.placed).filter(|p| p.what == Works::Cot).map(|p| p.at).filter(|p| p.distance(at) < 900.0).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
        if let Some(c) = cot {
            return c + Vec3::Y * 0.6;
        }
        let home = self.places.chunk(IVec2::ZERO);
        // The first bed there is room beside, with a way out of the room it is in.
        home.stations.iter().filter(|s| s.0 == super::chunk::Station::Bed).filter_map(|s| {
            let low = s.1 - Vec3::Y * 0.5;
            self.places.free_near(low, WIDE, TALL, 3.0).filter(|p| self.places.way_out(*p, WIDE, TALL))
        }).next().unwrap_or(BY_THE_FIRE)
    }

    /// Turns the hero to where there is most room, and not to a wall.
    pub fn face_the_room(&mut self) {
        const WAYS: u8 = 16;
        const FAR: f32 = 12.0;
        let eye = self.hero.eye();
        let room = |yaw: f32| self.places.ray(eye, super::body::look(yaw, 0.0), FAR).map_or(FAR, |s| s.far);
        let best = (0..WAYS).map(|n| f32::from(n) * std::f32::consts::TAU / f32::from(WAYS)).max_by(|a, b| room(*a).total_cmp(&room(*b)));
        if let Some(yaw) = best { (self.hero.yaw, self.hero.pitch) = (yaw, 0.0) }
    }

    /// Makes the land round a place, now.
    pub fn need_land(&mut self, at: Vec3) {
        let c = chunk_of(at);
        for x in -1..=1 {
            for z in -1..=1 {
                self.places.chunk(c + IVec2::new(x, z));
            }
        }
    }

    // ---- Telling ----

    pub fn cue(&mut self, cue: Cue) {
        self.news.push(News::Cue(cue));
    }
    pub fn toast(&mut self, words: impl Into<String>) {
        self.news.push(News::Toast(words.into()));
    }
    pub fn new_shot_id(&mut self) -> u32 {
        self.shot_ids += 1;
        self.shot_ids * 8 + u32::from(self.me)
    }
    pub fn new_id(&mut self) -> u32 {
        self.ids += 1;
        self.ids
    }
    pub fn launch(&mut self, shot: Shot) {
        self.shots.push(shot);
        self.ask(Ask::Launch(shot));
    }
    /// Something can be heard, this far off.
    pub fn make_noise(&mut self, metres: f32) {
        self.hero.noise = self.hero.noise.max(metres);
        if metres > 18.0 {
            self.ask(Ask::Noise { at: self.hero.at, metres });
        }
    }

    /// Asks for something: settled at once by whoever keeps the world.
    pub fn ask(&mut self, ask: Ask) {
        self.gave |= matches!(ask, Ask::Toss { .. } | Ask::Leave { .. } | Ask::Store { .. } | Ask::Hand { .. } | Ask::Table(_) | Ask::Kindle { .. } | Ask::Dice { .. });
        if self.keeps { self.settle(0, ask) } else { self.asked.push(ask) }
    }
    /// Tells everybody, this machine as well.
    pub fn tell(&mut self, tell: Tell) {
        if !self.mates.is_empty() {
            self.told.push((None, tell.clone()));
        }
        self.hear(tell);
    }
    /// Tells one of them.
    pub fn tell_one(&mut self, who: Who, tell: Tell) {
        if who == self.me { self.hear(tell) } else { self.told.push((Some(who), tell)) }
    }
    /// Tells everybody but the one it came from, who knows already.
    pub fn tell_others(&mut self, but: Who, tell: Tell) {
        let others: Vec<Who> = self.mates.iter().map(|m| m.id).filter(|m| *m != but).collect();
        for o in others {
            self.told.push((Some(o), tell.clone()));
        }
        if but != self.me {
            self.hear(tell);
        }
    }

    // ---- The step ----

    pub fn step(&mut self, input: &Input) {
        self.steps += 1;
        self.knows_follow();
        // A hit that lands holds everything for a moment, when nobody else would notice.
        if self.hero.hitstop > 0.0 {
            self.hero.hitstop -= STEP;
            if self.mates.is_empty() {
                self.listen(input);
                self.hero.asked.iter_mut().for_each(|a| *a = (*a - STEP).max(0.0));
                return;
            }
        }
        for m in &mut self.mates { m.since += STEP }
        self.shares_news();
        self.line_step();
        self.mates_apart();
        self.pass_time();
        let part = cost::part("  need land");
        self.need_land_near();
        drop(part);
        if self.steps.is_multiple_of(6) {
            self.look_round();
        }
        // Whoever turns a dial does not walk about meanwhile.
        let input = self.helps_input(input, STEP);
        let input = &self.fiddle_step(&input, STEP);
        self.listen(input);
        // Whoever starts a fight is in one.
        if input.fire || input.melee || input.throw { self.hero.unseen = 0.0 }
        self.emotes_step(input, STEP);
        self.lifts_step(STEP);
        { let _p = cost::part("  body"); self.body_step(input, STEP) }
        { let _p = cost::part("  arms"); self.arms_step(input, STEP) }
        { let _p = cost::part("  use"); self.use_step(input, STEP) }
        { let _p = cost::part("  drive"); self.drive_step(input, STEP); self.horns_step(); self.trains_sound(STEP) }
        { let _p = cost::part("  shots"); self.shots_step(STEP) }
        self.drops_step(STEP);
        self.hero.noise = (self.hero.noise - 26.0 * STEP).max(0.0);
        self.pings.retain_mut(|p| { p.left -= STEP; p.left > 0.0 });
        self.explore();
        self.shows_bag();
        self.cools(STEP);
        self.meets();
        self.meets_great();
        self.ember_step();
        self.reels_step(STEP);
        self.pastimes_step(STEP);
        self.ball_step(STEP);
        self.touch_step(STEP);
        self.shows_step();
        self.secrets_step();
        if self.keeps {
            self.helps_step(STEP);
            { let _p = cost::part("  foes"); self.foes_step(STEP) }
            self.works_step(STEP);
            { let _p = cost::part("  direct"); self.direct(STEP) }
            self.quests_step();
            self.pit_step(STEP);
        } else {
            if let Some(b) = &mut self.bout { b.wait = (b.wait - STEP).max(0.0) }
            self.encounters_step(STEP);
            self.beams();
            // What runs out runs out here as well: it is told of only when something comes of it.
            for e in &mut self.events { if let Stage::Runs(t) | Stage::Race(t) | Stage::Over(t) = &mut e.stage { *t = (*t - STEP).max(0.0) } }
        }
        self.shares_news();
    }

    fn pass_time(&mut self) {
        let was = (self.which(self.hero.at), self.phase());
        let everybody = self.hero.resting && self.mates.iter().all(|m| m.pose.resting);
        let hunted = self.foes.iter().any(|f| f.wild() && f.alive() && f.hunts() && self.everybody().any(|p| p.distance(f.at) < 14.0));
        self.sleeping = everybody && !hunted && (self.phase().curfew() || self.hour() > GREY_SECONDS - 240.0);
        // Everywhere but where it is kept the time is what it was there in the moment that is shown.
        self.clock = self.lines.clock().unwrap_or(self.clock + f64::from(STEP) * if self.sleeping { SLEEP_TIMES } else { 1.0 });
        let now = (self.which(self.hero.at), self.phase());
        // It has gone by. Whoever drives in and out of it has lived through it once.
        if now.0 > was.0 && now.0 > self.lived {
            self.lived = now.0;
            self.hero.life.nights += 1;
            self.hero.wind_left = true;
            self.news.push(News::Dawn(now.0));
            self.grow(90.0 + 20.0 * f32::from(self.level_here()));
            if self.hero.resting {
                self.hero.resting = false;
                self.hero.life.health = self.hero.most();
            }
        }
        if now.1 != was.1 {
            match now.1 {
                Phase::Siren => self.news.push(News::Siren),
                Phase::Curfew => self.news.push(News::Curfew),
                Phase::Grey => if was.1 == Phase::Curfew { self.sat_it_out() },
            }
        }
    }

    fn need_land_near(&mut self) {
        // Usually it is there already, made by whoever draws it.
        let ahead = self.hero.vel * 1.2;
        for p in [self.hero.at, self.hero.at + ahead] {
            let c = chunk_of(p);
            let f = p / CHUNK - p.div_euclid(Vec3::splat(CHUNK)).floor();
            let near = |v: f32| if v < 0.3 { -1 } else if v > 0.7 { 1 } else { 0 };
            let (x, z) = (near(f.x), near(f.z));
            for d in [IVec2::ZERO, IVec2::new(x, 0), IVec2::new(0, z), IVec2::new(x, z)] {
                self.places.chunk(c + d);
            }
        }
        if self.keeps {
            let others: Vec<Vec3> = self.mates.iter().map(|m| m.at).collect();
            for p in others {
                self.places.chunk(chunk_of(p));
            }
        }
    }

    /// Finds out how things are where the hero stands: in the light, under a roof, by a fire.
    fn look_round(&mut self) {
        let at = self.hero.at;
        let roofed = self.places.roofed(at);
        let c = chunk_of(at);
        let mut lit = 0.0_f32;
        let mut fire = false;
        let mut power = false;
        let eye = self.hero.eye();
        let mut shelter = 0.0;
        let mut makes_home = 0_u32;
        for d in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
            let c = c + IVec2::new(d.0, d.1);
            let Some(chunk) = self.places.made.get(&c) else { continue };
            let changed = self.places.changed.get(&c);
            for (n, l) in chunk.lamps.iter().enumerate() {
                if l.at.distance(at) < l.reach && !changed.is_some_and(|k| k.dark.contains(&(n as u16))) && !self.lamp_broken(c, l.at) {
                    lit = lit.max(l.power * (1.0 - l.at.distance(at) / l.reach));
                }
            }
            fire |= chunk.stations.iter().any(|s| s.1.distance(at) < 5.0 && self.is_hot(chunk, s.0, s.1) && self.shines_on(s.1 + Vec3::Y * 0.6, eye, None));
            for p in changed.iter().flat_map(|k| &k.placed) {
                let far = p.at.distance(at);
                if far < HOME_REACHES && p.what.cosy() && (p.on || !matches!(p.what, Works::Fire | Works::Lamp | Works::Generator)) { makes_home |= 1 << p.what as u32 }
                if p.on && far < 9.0 && matches!(p.what, Works::Fire | Works::Lamp | Works::Generator) && self.shines_on(p.at + Vec3::Y * 0.5, eye, Some(What::Placed(c, p.id))) {
                    match p.what {
                        Works::Fire => { lit = lit.max(1.2 - far / 9.0); fire |= far < 5.5 }
                        Works::Lamp => lit = lit.max(1.0 - far / 9.0),
                        Works::Generator => { fire |= far < 9.0; power |= far < PLUGS }
                        _ => {}
                    }
                }
            }
        }
        if roofed {
            shelter = self.shelter(at);
        }
        for p in self.patches.iter().filter(|p| matches!(p.what, Stuff::Flare | Stuff::Firebomb) && p.at.distance(at) < 12.0) {
            if !self.shines_on(p.at + Vec3::Y * 0.3, eye, None) { continue }
            lit = lit.max(1.0 - p.at.distance(at) / 12.0);
        }
        lit = lit.max(self.touch_light(at));
        let night = self.phase().curfew();
        let ember = self.carries() > 0;
        let h = &mut self.hero;
        (h.roofed, h.shelter, h.fire_near, h.power_near) = (roofed, shelter, fire, power);
        // Without a roof, walls and something that burns it is only furniture in the snow.
        h.cosy = if roofed && shelter > 0.4 && fire { (makes_home.count_ones() as u8).min(super::body::COMFORT_MOST) } else { 0 };
        h.lit = lit.clamp(0.0, 1.0);
        let lamp = if h.lamp && h.seat.is_none() { 0.34 } else { 0.0 };
        let open = if roofed { 1.0 - 0.85 * shelter } else { 1.0 };
        let base = if night { 0.22 } else { 0.46 };
        let moving = (xz(h.vel).length() / 9.0).min(0.35);
        let low = if h.crouch { 0.5 } else { 1.0 };
        let want = ((base + moving) * low + (h.lit * 0.5).max(lamp) + if h.seat.is_some() { 0.3 } else { 0.0 }) * open;
        let want = if ember { want * super::ember::SHOWS } else { want };
        h.seen += (want.clamp(0.02, 1.0) - h.seen) * 0.35;
    }

    /// The warmth and the light of something reach a place: no wall is between. What burns may stand in
    /// something, so the last of the way does not count.
    fn shines_on(&self, from: Vec3, eye: Vec3, own: Option<What>) -> bool {
        let d = from - eye;
        let far = d.length();
        far < STANDS_IN || self.places.ray(eye, d / far, far).is_none_or(|w| w.far > far - STANDS_IN || Some(w.what) == own || matches!(w.what, What::Gate(c, n) if !self.places.made.get(&c).is_some_and(|k| k.gates[usize::from(n)].door) && self.places.shut(c, n).boards == 0))
    }

    /// Whether something to cook on is lit: a stove is where somebody lives, or for a while after it was used.
    fn is_hot(&self, chunk: &super::chunk::Chunk, s: super::chunk::Station, at: Vec3) -> bool {
        use super::chunk::Station;
        match s {
            Station::Fire => true,
            Station::Stove => chunk.home(at + Vec3::Y * 0.5).is_some_and(|h| h.1.sort == super::build::Sort::Home) || self.stove.is_some_and(|(p, until)| p.distance(at) < 0.5 && self.steps < until),
            _ => false,
        }
    }

    /// How closed the room is somebody is in, from 0 to 1.
    pub fn shelter(&self, at: Vec3) -> f32 {
        let Some(chunk) = self.places.at(at) else { return 0.0 };
        let Some((n, home)) = chunk.home(at) else {
            // Something they built: walls are looked for in eight directions.
            let shut = (0..8).filter(|i| self.places.ray(at + Vec3::Y * 1.2, super::body::look(*i as f32 * 0.785, 0.0), 14.0).is_some()).count();
            return (shut as f32 / 8.0).powi(2);
        };
        let c = chunk.at;
        // Only the floor they are on, and the way in.
        let gates = chunk.gates.iter().enumerate().filter(|(_, g)| usize::from(g.home) == n && g.out != Vec3::ZERO && ((g.mid.y - at.y).abs() < 2.6 || g.mid.y - home.min.y < 2.6));
        let (mut all, mut shut) = (0.0, 0.0);
        for (i, g) in gates {
            let weight = if g.mid.y - home.min.y < 2.6 { 2.0 } else { 1.0 };
            all += weight;
            let s = self.places.shut(c, i as u16);
            shut += weight * if s.dark(g.door) { 1.0 } else if s.boards == 1 { 0.75 } else if s.shut() { 0.3 } else { 0.0 };
        }
        if all == 0.0 { 1.0 } else { shut / all }
    }

    /// How well a place keeps what warmth there is in it.
    pub fn home_warmth(&self) -> f32 {
        1.0 + 0.06 * self.hero.skill(Skill::Homes)
    }

    /// What is on the way through the air here.
    fn shots_step(&mut self, dt: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|s| {
            s.left -= dt;
            let mine = s.whose == Whose::Hero(self.me);
            s.vel.y -= s.gravity * dt;
            let by = s.vel * dt;
            let far = by.length();
            let dir = by.normalize_or(Vec3::NEG_Y);
            let wall = self.line(s.at, dir, far + 0.05);
            let reach = wall.map_or(far, |w| w.far);
            match s.whose {
                Whose::Hero(_) => {
                    let mark = if matches!(s.kind, ShotKind::Rocket | ShotKind::Thrown(Stuff::Firebomb)) { self.mark(s.at, dir, reach) } else { None };
                    if mark.is_some() || (wall.is_some() && !matches!(s.kind, ShotKind::Thrown(Stuff::Pipebomb | Stuff::Flare | Stuff::MusicBox))) || (s.left <= 0.0) {
                        let at = s.at + dir * (mark.map_or(reach, |m| m.far) - 0.1).max(0.0);
                        if mine { self.goes_off(s, at) }
                        return false;
                    }
                    if let Some(w) = wall {
                        // It bounces, and comes to rest.
                        s.at += dir * (w.far - 0.06).max(0.0);
                        s.vel = (s.vel - 2.0 * s.vel.dot(w.normal) * w.normal) * 0.42;
                        if s.vel.length() < 1.6 && !matches!(s.kind, ShotKind::Thrown(Stuff::Pipebomb)) {
                            if mine { self.goes_off(s, s.at) }
                            return false;
                        }
                        return true;
                    }
                }
                Whose::Foe(id) => {
                    // Each machine answers for its own hero.
                    let h = &self.hero;
                    let mid = h.at + Vec3::Y * h.tall() * 0.55;
                    let t = (mid - s.at).dot(dir).clamp(0.0, reach);
                    let off = s.at + dir * t - mid;
                    if xz(off).length() < 0.42 && off.y.abs() < h.tall() * 0.6 && h.down.is_none() && s.reach == 0.0 {
                        let from = s.at - s.vel * 0.2;
                        if !self.car_takes(s.harm) { self.taken(Some(id), s.harm, s.element, true, from) }
                        return false;
                    }
                    let hit_other = self.keeps && s.reach == 0.0 && self.shot_meets(s, dir, reach);
                    if hit_other { return false }
                    if let Some(w) = wall {
                        let at = s.at + dir * w.far;
                        if s.reach > 0.0 { self.comes_down(s, at + w.normal * 0.1); return false }
                        let paint = self.made_of(&w, at);
                        self.here(News::Struck { at, normal: w.normal, paint });
                        if self.keeps {
                            match w.what {
                                What::Gate(c, n) => self.batter(c, n, s.harm * THROUGH_A_DOOR, false),
                                What::Placed(c, n) => self.damage(c, n, s.harm * THROUGH_A_DOOR),
                                What::Car(car) => self.shot_dents(car, at),
                                _ => {}
                            }
                        }
                        return false;
                    }
                }
            }
            s.at += by;
            s.left > 0.0 && s.at.y > -30.0
        });
        shots.append(&mut self.shots);
        self.shots = shots;
        let me = self.hero.at;
        let mut burn = 0.0_f32;
        for p in &mut self.patches {
            p.left -= dt;
        }
        if self.steps.is_multiple_of(30) && self.patches.iter().any(|p| p.what == Stuff::Firebomb && p.at.distance(me) < 2.3 && self.shines_on(p.at + Vec3::Y * 0.3, self.hero.eye(), None)) { burn = 6.0 }
        if burn > 0.0 && self.hero.seat.is_none() {
            let at = self.hero.at;
            self.hurt(burn, at);
        }
        self.patches.retain(|p| p.left > 0.0);
    }

    /// Something from above is down: everybody answers for themselves, as with any other shot.
    fn comes_down(&mut self, s: &Shot, at: Vec3) {
        self.news.push(News::Blast { at, reach: s.reach, element: s.element });
        self.news.push(News::CueAt(Cue::Blast, at));
        let h = &self.hero;
        let off = at.distance(h.at + Vec3::Y * 0.4);
        if h.down.is_none() && off < s.reach && self.sees(at + Vec3::Y * 0.3, h.eye()) {
            let harm = s.harm * (1.0 - 0.55 * off / s.reach);
            let from = match s.whose { Whose::Foe(id) => Some(id), Whose::Hero(_) => None };
            if !self.car_takes(harm) { self.taken(from, harm, s.element, false, at) }
        }
        if self.keeps { self.breaks(at, s.reach); self.heard(at, 34.0); if s.kind == ShotKind::Star { self.star_fell(at, s.level) } }
    }

    /// Where something that falls will come down, and in how many seconds.
    pub fn will_land(&self, s: &Shot) -> (Vec3, f32) {
        const BY: f32 = 0.08;
        let (mut at, mut vel, mut t) = (s.at, s.vel, 0.0);
        while t < 6.0 {
            vel.y -= s.gravity * BY;
            let by = vel * BY;
            if let Some(w) = self.line(at, by.normalize_or(Vec3::NEG_Y), by.length()) { return (at + by.normalize_or(Vec3::NEG_Y) * w.far, t) }
            at += by;
            t += BY;
        }
        (at, t)
    }

    fn goes_off(&mut self, s: &Shot, at: Vec3) {
        match s.kind {
            ShotKind::Rocket | ShotKind::Thrown(Stuff::Pipebomb) => {
                self.burst(at, s.reach, s.harm, s.element, 1.4);
                self.make_noise(70.0);
                // One's own as well: it does not ask who threw it.
                let off = at.distance(self.hero.at + Vec3::Y);
                if off < s.reach * 0.75 && self.places.sees(at + Vec3::Y * 0.3, self.hero.eye()) { self.hurt(34.0 * (1.0 - off / s.reach), at) }
            }
            ShotKind::Thrown(what) => {
                let left = match what { Stuff::Flare => 45.0, Stuff::Firebomb => 8.0, _ => 16.0 };
                self.ask(Ask::Patch(Patch { at, what, left, harm: s.harm, by: None }));
                if what == Stuff::Firebomb { self.burst(at, 2.4, s.harm * 0.7, Element::Fire, 0.6) }
            }
            _ => {}
        }
    }

    // ---- What is asked, settled by the one who keeps the world ----

    pub fn settle(&mut self, who: Who, ask: Ask) {
        match ask {
            Ask::Leave { at, heaps } => for h in heaps { self.throw_back(Loot::Heap(h), at + Vec3::Y * 0.6, 2.2) },
            Ask::Toss { at, vel, item } => { let id = self.new_id(); self.tell(Tell::Drop(Drop { id, at, vel, what: Loot::Item(item), had: true, age: 0.0, rests: false })) }
            Ask::Fired { from, to, gun } => { self.shot_past(who, from, to); self.tell_others(who, Tell::Fired { who, from, to, gun }) }
            Ask::MendNear { at, by } => {
                let near: Vec<Who> = self.mates.iter().filter(|m| m.at.distance(at) < 9.0).map(|m| m.id).collect();
                near.into_iter().filter(|m| *m != who).for_each(|m| self.tell_one(m, Tell::Mend(by)));
                if who != self.me && self.hero.at.distance(at) < 9.0 { self.mend(by) }
            }
            Ask::Batter { chunk, gate, harm } => self.batter(chunk, gate, harm, true),
            Ask::Damage { chunk, id, harm } => self.damage(chunk, id, harm),
            Ask::Blasted { at, reach, element } => { self.breaks(at, reach); self.blast_strikes(who, at, reach); self.tell_others(who, Tell::Blast { at, reach, element }); self.blast_touches(who, at, reach) }
            Ask::Blow(b) => self.struck(who, &b),
            Ask::Parried { foe } => self.parried(foe),
            Ask::Launch(s) => self.tell_others(who, Tell::Shot(s)),
            Ask::Patch(p) => self.tell(Tell::Patch(Patch { by: Some(who), ..p })),
            Ask::Noise { at, metres } => self.heard(at, metres),
            Ask::Lift { chunk, n, floor } => self.lift_called(who, chunk, n, floor),
            Ask::Gate { chunk, gate } => self.swing_gate(chunk, gate),
            Ask::Board { chunk, gate, health } => self.board(who, chunk, gate, health),
            Ask::Unboard { chunk, gate } => self.unboard(who, chunk, gate),
            Ask::Open { chunk, hold, luck } => self.open_hold(who, chunk, hold, luck),
            Ask::Clear { chunk, mess } => self.change(chunk, |c| { if !c.cleared.contains(&mess) { c.cleared.push(mess) } }),
            Ask::Page { chunk, page } => {
                let Some((_, note)) = self.places.chunk(chunk).pages.get(usize::from(page)).copied() else { return };
                self.change(chunk, |c| { if !c.taken.contains(&page) { c.taken.push(page) } });
                self.tell(Tell::Note(note));
            }
            Ask::Lamp { chunk, lamp } => self.change(chunk, |c| { if let Some(n) = c.dark.iter().position(|l| *l == lamp) { c.dark.remove(n); } else { c.dark.push(lamp) } }),
            Ask::Place { what, at, turn } => self.place(who, what, at, turn),
            Ask::TakeDown { chunk, id } => self.take_down(who, chunk, id),
            Ask::Toggle { chunk, id } => self.change(chunk, |c| { if let Some(p) = c.placed.iter_mut().find(|p| p.id == id) { p.on = !p.on } }),
            Ask::Grab { id } => {
                if let Some(d) = self.drops.iter().find(|d| d.id == id).cloned() {
                    self.tell(Tell::Gone(id));
                    self.tell_one(who, if d.had { Tell::Back(d.what) } else { Tell::Give(d.what) });
                    if !d.had { self.shares_rounds(who, d.what) }
                }
            }
            Ask::Store { chest, heap, item } => self.store(who, chest, heap, item),
            Ask::Fetch { chest, heap, item } => self.fetch(who, chest, heap, item),
            Ask::Sit { car, seat } => self.sit(who, car, seat),
            Ask::Rise => self.rise(who),
            Ask::Fix { car, part, by } => self.fixed(who, car, part, by),
            Ask::Refuel { car, litres } => self.filled(who, car, litres),
            Ask::Pump { car } => self.pumped(car),
            Ask::Dent { car, part, by } => self.dent(car, part, by),
            Ask::Service { car } => { if let Some(c) = self.cars.iter_mut().find(|c| c.id == car) { c.used = true; c.parts = [1.0; 4]; c.fuel = c.kind.facts().tank } self.show_car(car) }
            Ask::Answer { event } => self.answer(who, event),
            Ask::Meet { id, n, paid } => self.meets_used(who, id, n, paid),
            Ask::Hire { at, name } => { let level = super::world::level_at(xz(at)).max(self.party_level()); self.befriend(name, crate::data::foes::Kind::Usher, level, at); if let Some(f) = self.foes.last_mut() { f.mind.leader = who } }
            Ask::Accept { mut quest } => {
                if self.quests.len() >= super::story::MOST_QUESTS || self.quests.iter().any(|q| q.at == quest.at && q.what == quest.what) { return }
                quest.id = self.new_id();
                self.turns_over();
                self.set_today(quest.at, quest.what.mark(), 1);
                self.quests.push(quest);
                self.tell_quests();
            }
            Ask::HandIn { quest } => self.hand_in(who, quest),
            Ask::Drop { quest } => {
                // Whoever thinks better of it can ask for it again.
                if let Some((at, mark)) = self.quests.iter().find(|q| q.id == quest && q.chapter.is_none()).map(|q| (q.at, q.what.mark())) { self.set_today(at, mark, 0) }
                self.quests.retain(|q| q.id != quest || q.chapter.is_some()); self.tell_quests() }
            Ask::Raise { who: down, on, more } => self.raises(who, down, on, more),
            Ask::Shows(all) => self.tell_others(who, Tell::Shows { who, all }),
            Ask::Friend { id } => self.friend_told(who, id),
            Ask::Ping { at, what } => self.tell(Tell::Ping { who, at, what }),
            Ask::Mark { at } => {
                self.marks.retain(|m| m.0 != who);
                if let Some(at) = at { self.marks.push((who, at)) }
                let marks = self.marks.clone();
                self.tell(Tell::Marks(marks));
            }
            Ask::Note { at, what } => {
                self.notes.retain(|n| xz(n.at).distance(xz(at)) > super::together::NOTE_NEAR);
                if let Some(what) = what { if self.notes.len() >= super::together::MOST_NOTES { self.notes.remove(0); } self.notes.push(Noted { who, at, what }) }
                let notes = self.notes.clone();
                self.tell(Tell::Notes(notes));
            }
            Ask::Stolen { foe, many } => if let Some(f) = self.foes.iter_mut().find(|f| f.id == foe && f.alive()) { f.mind.holds = f.mind.holds.saturating_add(many); f.mind.flees = true },
            Ask::Kindle { many } => self.kindle(who, many),
            Ask::Ring => self.ring_bell(who),
            Ask::Begin { what, at } => self.begins(what, at),
            Ask::Tram { at, to } => self.tram_leaves(who, at, to),
            Ask::Soup { at } => self.tell(Tell::Feast { at }),
            Ask::Fuse => {
                let down: Vec<Who> = std::iter::once((self.me, self.hero.down.is_some())).chain(self.mates.iter().map(|m| (m.id, m.down))).filter(|w| w.1).map(|w| w.0).collect();
                for d in down { self.tell(Tell::Raised { who: d, by: who, more: true }); let at = self.of(d); self.tell(Tell::Cue { cue: Cue::Shock, at }); self.tell(Tell::Rises { at, good: true }) }
            }
            Ask::Target { n } => self.target_hit(who, n),
            Ask::Kick { vel } => self.kicked(who, vel),
            Ask::Fish { at, well } => self.casts(who, at, well),
            Ask::Dig { at } => self.digs_up(who, at),
            Ask::Wheel { at } => self.turns_wheel(who, at),
            Ask::Dice { at } => self.stakes(who, at),
            Ask::Firework { at } => self.lights_firework(at),
            Ask::Table(says) => self.at_table(who, says),
            Ask::Show { what } => self.tell_others(who, Tell::Shown { by: who, what }),
            // Whoever it was for may have gone home on the way.
            Ask::Hand { to, what } => if to == self.me || self.mates.iter().any(|m| m.id == to) { self.tell_one(to, Tell::Handed { from: who, what }) } else {
                self.tell_one(who, Tell::Back(what));
                self.tell_one(who, Tell::Toast("THEY ARE GONE. YOU HAVE IT BACK.".into()));
            },
            Ask::Shove { car, vel } => self.shoved(car, vel),
            Ask::Seen { chunks, found } => { if found.as_ref().is_some_and(|k| who == self.me || !self.known.iter().any(|o| o.at == k.at)) { self.did_deed(super::pastime::Deed::Find, 1) } self.tell_others(who, Tell::Seen { chunks, found: found.into_iter().collect() }) }
            Ask::Spend { chest, heaps } => self.spend_from(chest, &heaps),
            Ask::Tell { words } => self.tell_others(who, Tell::Toast(words)),
            Ask::Say { words } => self.tell(Tell::Say { who, words }),
            Ask::Tune { good, longer } => { let at = self.of(who); self.tell(Tell::Tune { good, at, longer }) }
            Ask::Touch { chunk, n, how, way } => self.hand_laid(who, (chunk, n), how, way),
            Ask::Hello { .. } | Ask::Bye => {}
        }
    }

    /// Where one of them is.
    pub fn of(&self, who: Who) -> Vec3 {
        if who == self.me { self.hero.at } else { self.mates.iter().find(|m| m.id == who).map_or(self.hero.at, |m| m.at) }
    }
    /// How good the best of them is.
    pub fn party_level(&self) -> u8 {
        self.mates.iter().map(|m| m.level).chain([self.hero.life.level]).max().unwrap_or(1)
    }

    /// Changes a chunk for good, and tells everybody how it is now.
    pub fn change(&mut self, chunk: IVec2, how: impl FnOnce(&mut Changed)) {
        let c = self.places.changed.entry(chunk).or_default();
        how(c);
        let now = c.clone();
        if !self.mates.is_empty() {
            self.told.push((None, Tell::Chunk(chunk, now)));
        }
    }

    // ---- What is told ----

    /// What is heard was told to everybody it is for: nothing that comes of it is told again.
    pub fn hear(&mut self, tell: Tell) {
        self.shares_news();
        self.hears(tell);
        self.all_know();
    }
    fn hears(&mut self, tell: Tell) {
        match tell {
            Tell::Roster(all) => {
                self.mates.retain(|m| all.iter().any(|n| n.id == m.id));
                let me = self.me;
                for n in all.into_iter().filter(|n| n.id != me) {
                    if let Some(m) = self.mates.iter_mut().find(|m| m.id == n.id) { (m.name, m.paint, m.level) = (n.name, n.paint, n.level) } else { self.meet(n) }
                }
            }
            Tell::Chunk(c, k) => { self.places.changed.insert(c, k); }
            Tell::Drop(d) => self.drops.push(d),
            Tell::Gone(id) => self.drops.retain(|d| d.id != id),
            Tell::Give(l) => self.got(l, Came::Found),
            Tell::Touched { chunk, n, how, state, words } => self.hears_touch((chunk, n), how, state, words),
            Tell::Shared(s) => self.kept.shared = s,
            Tell::Secret { n, who, at } => self.hears_secret(n, who, at),
            Tell::Lifted { at } => { self.move_to(at); self.cue(Cue::Ding) }
            Tell::Wet { at } => self.hears_wet(at),
            Tell::Back(l) => self.got(l, Came::Back),
            Tell::Refund(heaps) => self.pockets(&heaps),
            // It was never anybody's: whoever has their pockets full of it goes without.
            Tell::Rounds(h) => { self.hero.life.bag.put(h); }
            Tell::Quests(q, chapter) => (self.quests, self.chapter) = (q, chapter),
            Tell::Tale(n, beat) => self.tale(n, beat),
            Tell::Climb { chunk, climb } => self.hears_climb(chunk, climb),
            Tell::Cab { chunk, n, lift } => { self.places.lifts.insert((chunk, n), lift); }
            Tell::Events(e) => self.events = e,
            Tell::Encounters(e) => self.encounters = e,
            Tell::Shoved { at, reach, harm, push, away } => self.feels_shove(at, reach, harm, push, away),
            Tell::Shot(s) => self.shots.push(s),
            Tell::Patch(p) => { self.patches.push(p); if p.what == Stuff::Firebomb { self.news.push(News::CueAt(Cue::Burn, p.at)) } }
            Tell::Blast { at, reach, element } => self.news.push(News::Blast { at, reach, element }),
            Tell::Cue { cue, at } => self.news.push(News::CueAt(cue, at)),
            Tell::Judge { foe, attack, at, way } => self.judge(foe, attack, at, way),
            Tell::Died { foe, at, kind, by, blade, level, again } => { self.somebody_died(foe, at, kind, by, blade); if !again { self.learns_from(at, kind, by, level) } },
            Tell::Paid { tokens, learned, words } => {
                let tokens = (f32::from(tokens) * (1.0 + self.hero.boost(Boost::Pays))) as u16;
                self.pockets(&[crate::data::stuff::heap(Stuff::Token, tokens)]);
                self.grow(learned);
                self.cue(Cue::QuestDone);
                self.news.push(News::Paid { tokens, words });
            }
            Tell::Toast(t) => self.toast(t),
            Tell::Speech { at, words } => self.news.push(News::Speech { at, words }),
            Tell::Note(n) => self.page(n),
            Tell::Raised { who, by, more } => self.raised(who, by, more),
            Tell::Shows { who, all } => self.hears_shows(who, all),
            Tell::Mend(by) => self.mend(by),
            Tell::Aboard { to } => self.steps_off(to),
            Tell::Feast { at } => {
                self.news.push(News::Rises { at, good: true });
                if self.hero.at.distance(at) < NEAR_EVENT && self.hero.down.is_none() {
                    let most = self.hero.most();
                    let l = &mut self.hero.life;
                    (l.health, l.charge, l.warmth) = (most, 100.0, 100.0);
                    l.cheer = l.cheer.max(300.0);
                    self.cue(Cue::Eat);
                    self.toast("AS GOOD AS NEW");
                }
            }
            Tell::Floats { at, seconds } => {
                self.news.push(News::Rises { at, good: true });
                if self.hero.at.distance(at) < NEAR_EVENT { self.hero.floats = seconds; self.cue(Cue::Shock); self.toast("YOU WEIGH NEXT TO NOTHING. JUMP!") }
            }
            Tell::Kindled { embers, more } => self.kindled(embers, more),
            Tell::Hearth(embers) => self.embers = embers,
            Tell::Bout { now, best } => {
                if let Some(b) = now && b.wait == 0.0 && self.bout.is_none_or(|w| w.round != b.round) { self.news.push(News::Round(b.round)) }
                (self.bout, self.best_round) = (now, best);
            }
            Tell::Ball(b) => self.ball = b,
            Tell::Goal { side, score } => self.goal(side, score),
            Tell::Pastime(_) | Tell::Held(_) | Tell::Target { .. } | Tell::Firework { .. } | Tell::Hoards(_) | Tell::Wheel { .. } | Tell::Pot(_) | Tell::Rolled(_) | Tell::Today(_) | Tell::Did(_) => self.hears_pastime(tell),
            Tell::Rises { at, good } => self.news.push(News::Rises { at, good }),
            Tell::Fired { who, from, to, gun } => self.news.push(News::Fired { who, from, to, gun, silent: false }),
            Tell::Seat(s) => self.seated(s),
            Tell::Car(c) => { let mine = self.hero.seat == Some((c.id, 0)); if let Some(o) = self.cars.iter_mut().find(|o| o.id == c.id) { if mine { (o.parts, o.fuel, o.seats, o.heaps, o.items) = (c.parts, c.fuel, c.seats, c.heaps, c.items) } else {
                // How it moves is told elsewhere, and shown in its own time.
                let was = o.clone();
                *o = *c;
                if self.lines.tells_of(o.id) { (o.at, o.yaw, o.pitch, o.roll, o.vel, o.rise, o.steer, o.skids) = (was.at, was.yaw, was.pitch, was.roll, was.vel, was.rise, was.steer, was.skids) }
            } } else { self.cars.push(*c) } self.keeps_its_seat(); }
            Tell::CarGone(id) => self.cars.retain(|c| c.id != id),
            Tell::Ping { who, at, what } => { self.pings.retain(|p| p.who != who); self.pings.push(Pinged { who, at, what, left: super::together::PING_SECONDS }); self.news.push(News::Ping { who, at, what }); self.cue(Cue::Ping) }
            Tell::Marks(m) => self.marks = m,
            Tell::Notes(n) => self.notes = n,
            Tell::Table(h) => self.table_says(h),
            Tell::Shown { by, what } => self.news.push(News::Shown { by, what }),
            Tell::Handed { from, what } => { let name = self.name_of(from); self.got(what, Came::Back); self.toast(format!("{name} GAVE YOU {}", super::together::words_for(&what))); self.news.push(News::Handed { from, what }) }
            Tell::Seen { chunks, found } => { self.seen.extend(chunks); for f in found { if !self.known.iter().any(|k| k.at == f.at) { self.known.push(f) } } }
            Tell::Say { who, words } => {
                let name = self.name_of(who);
                let at = self.of(who);
                self.news.push(News::Speech { at: at + Vec3::Y * 2.0, words: format!("{name}: {}", SHOUTS[usize::from(words) % SHOUTS.len()]) });
            }
            Tell::Tune { good, at, longer } => if self.hero.at.distance(at) < 16.0 {
                self.hero.life.tune = self.hero.life.tune.max(200.0 * good * if longer { 2.0 } else { 1.0 });
                self.toast("THE MUSIC DOES YOU GOOD");
            },
            Tell::Dawn(_) => {}
            Tell::Keep(b, heaps, items) => self.boxed(b, heaps, items),
        }
    }

    fn meet(&mut self, n: Named) {
        let at = self.hero.at;
        self.toast(format!("{} IS HERE", n.name));
        self.cue(Cue::Quest);
        self.mates.push(Mate { id: n.id, name: n.name, paint: n.paint, level: n.level, pose: Pose { at, ..Pose::default() }, at, down: false, stories: false, back_to_back: false, since: 0.0 });
    }

    fn page(&mut self, n: u16) {
        self.cue(Cue::Page);
        if !self.hero.life.pages.contains(&n) {
            self.hero.life.pages.push(n);
            self.grow(45.0);
        }
        self.news.push(News::Page(n));
    }

    /// What a fight taught: whoever did it, and whoever is near as well.
    fn learns_from(&mut self, at: Vec3, kind: crate::data::foes::Kind, by: Whose, level: u8) {
        let mine = by == Whose::Hero(self.me);
        if mine || self.hero.at.distance(at) < 60.0 {
            let worth = 9.0 * kind.facts().threat * (1.0 + 0.12 * f32::from(level));
            let night = self.omen().map_or(1.0, |n| n.facts().learned);
            self.grow(worth * night * if mine { 1.0 } else { 0.7 });
        }
    }
    fn somebody_died(&mut self, foe: u32, at: Vec3, kind: crate::data::foes::Kind, by: Whose, blade: bool) {
        if !self.keeps
            && let Some(f) = self.foes.iter_mut().find(|f| f.id == foe) { f.fall() }
        let mine = by == Whose::Hero(self.me);
        self.news.push(News::Died2 { at, kind, mine });
        if mine {
            self.hero.life.felled += 1;
            let near = self.hero.at.distance(at) < CLOSE;
            self.warms(super::ember::Warms::Felled { near, blade, great: kind.facts().great });
            let reaps = self.hero.perk(Perk::Reaper);
            if blade && reaps > 0.0 { self.mend(REAPS * reaps) }
            let h = &mut self.hero;
            h.breath = (h.breath + h.breath_most() * h.boost(Boost::KillBreath)).min(h.breath_most());
            if self.rng.chance(self.hero.boost(Boost::Graves)) { self.finds_more() }
            if !blade { self.learn(Skill::Guns, 2.0 * kind.facts().threat) }
        }
    }

    /// How the hero is, for everybody else.
    pub fn pose(&self) -> Pose {
        let h = &self.hero;
        use super::body::Do;
        let emote = h.emote.or_else(|| self.ride_emote()).or_else(|| self.perch_emote()).or_else(|| self.bench_emote());
        let (doing, t, blow) = match h.now {
            _ if emote.is_some() => emote.map_or((0, 0.0, 0), |e| (EMOTES_FROM + e.what, e.t, 0)),
            Do::Strike { n, heavy, .. } => (1, h.t, n + if heavy { 100 } else { 0 }),
            Do::Dodge { .. } => (2, h.t, 0),
            _ if h.block.is_some() => (3, 0.0, 0),
            _ if h.thrown_wait > 0.0 && h.used.is_some() => h.used.map_or((0, 0.0, 0), |(what, long)| (match what.facts().sort { crate::data::stuff::Sort::Thrown => THROWS, crate::data::stuff::Sort::Aid => MENDS, _ => EATS }, long - h.thrown_wait, what as u8)),
            Do::Stagger { .. } => (REELS, h.t, 0),
            _ if self.task.is_some() || self.fiddle.is_some() => (WORKS, self.steps as f32 % 600.0 * STEP, 0),
            _ => h.arms.reload.map_or((0, 0.0, 0), |t| (4, t, 0)),
        };
        Pose {
            at: h.at, vel: h.vel, yaw: emote.map_or(h.yaw, |e| e.yaw), pitch: h.pitch, health: h.life.health / h.most(), down: h.down, crouch: h.crouch, lamp: h.lamp, resting: h.resting, aim: if h.seat.is_some() { self.has_up() } else { h.arms.aim }, doing, t, blow, grounded: h.on_ground, gun: h.gun().map(|g| g.0.seed), blade: Some(h.blade.seed), seat: h.seat, seen: h.seen, noise: h.noise,
            stories: h.perk(Perk::Campfire) > 0.0, back_to_back: h.perk(Perk::BackToBack) > 0.0, shares: h.perk(Perk::Quartermaster) > 0.0, ember: self.carries() > 0, hot: h.hot > 0.0, roadie: h.perk(Perk::Roadie) > 0.0, builds: h.boost(Boost::Builds), turrets: h.boost(Boost::Turrets), board: h.board, opens: h.opens, rail: self.rides_train(),
        }
    }
    /// How another is, from their own machine.
    pub fn posed(&mut self, who: Who, p: Pose) {
        if let Some(m) = self.mates.iter_mut().find(|m| m.id == who) {
            (m.down, m.stories, m.back_to_back, m.since, m.at) = (p.down.is_some(), p.stories, p.back_to_back, if self.keeps { m.since } else { 0.0 }, p.at);
            m.pose = p;
        }
    }
}

/// What can be said without typing.
pub const SHOUTS: [&str; 8] = ["OVER HERE!", "HELP!", "THANK YOU.", "GET IN!", "QUIET.", "I NEED ROUNDS.", "LET'S GO HOME.", "HA HA HA."];

/// What can be done with one's arms and legs for the others to see.
pub const EMOTES: [&str; 8] = ["WAVE", "DANCE", "SIT DOWN", "HIGH FIVE", "CLAP", "BOW", "SALUTE", "CHEER"];
/// Which of them is which, where it matters.
pub const DANCES: u8 = 1;
pub const SITS: u8 = 2;
pub const FIVES: u8 = 3;
/// Not one of them, but what somebody does in a cabin of the big wheel.
pub const RIDES: u8 = 8;
/// What else a [`Pose`] can be doing, besides nothing, a blow, a dodge, blocking and reloading: throwing and
/// eating something, mending oneself, reeling from a hit, and working at something with both hands. Who gets
/// somebody up is in [`Game::helps`].
pub const THROWS: u8 = 5;
pub const EATS: u8 = 6;
pub const MENDS: u8 = 7;
pub const REELS: u8 = 8;
pub const WORKS: u8 = 9;
/// From here on a [`Pose`]'s `doing` is one of the [`EMOTES`].
pub const EMOTES_FROM: u8 = 10;
/// Seconds each of them takes. Dancing and sitting go on until one has had enough.
const EMOTE_SECONDS: [f32; 8] = [2.6, f32::MAX, f32::MAX, 4.0, 3.2, 2.4, 2.4, 2.8];
/// How near two have to be for their hands to meet, and to dance together.
const FIVE_REACH: f32 = 2.7;
const DANCES_NEAR: f32 = 9.0;
/// Seconds of dancing together after which it does one good.
const DANCED: f32 = 6.0;
/// Seconds a hand stays up after it was met, for the other machine to see it.
const FIVE_STAYS: f32 = 0.5;

/// Something somebody does for the others to see.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Emote {
    pub what: u8,
    pub t: f32,
    /// Which way they stand meanwhile: one can look round oneself.
    pub yaw: f32,
    /// The other hand has been met.
    pub met: bool,
}

impl Game {
    /// Begins one of the [`EMOTES`].
    pub fn emote(&mut self, what: u8) {
        let h = &mut self.hero;
        if h.down.is_some() || h.seat.is_some() || h.rides.is_some() || h.sits() || h.resting || usize::from(what) >= EMOTES.len() { return }
        h.emote = Some(Emote { what, t: 0.0, yaw: h.yaw, met: false });
        if matches!(what, 4 | 7) { self.cue(if what == 4 { Cue::Clap } else { Cue::Good }) }
    }
    /// Whether another holds a hand up.
    pub fn offers_five(&self, who: Who) -> bool {
        self.mates.iter().any(|m| m.id == who && m.pose.doing == EMOTES_FROM + FIVES && m.at.distance(self.hero.at) < FIVE_REACH)
    }
    fn emotes_step(&mut self, input: &Input, dt: f32) {
        let Some(mut e) = self.hero.emote else { return };
        let was = e.t;
        e.t += dt;
        let ends = input.go.length() > 0.3 || input.jump || input.dodge || input.fire || input.melee || input.aim || self.hero.since_hurt < 0.1 || self.hero.seat.is_some() || self.hero.down.is_some() || self.task.is_some();
        if ends || e.t > EMOTE_SECONDS[usize::from(e.what)] { self.hero.emote = None; return }
        if e.what == FIVES && !e.met && e.t > 0.15 && let Some(m) = self.mates.iter().find(|m| self.offers_five(m.id)) {
            let at = (m.at + self.hero.at) / 2.0 + Vec3::Y * 1.75;
            e.met = true;
            e.t = EMOTE_SECONDS[usize::from(FIVES)] - FIVE_STAYS;
            self.hero.life.cheer = self.hero.life.cheer.max(180.0);
            self.hero.shake = self.hero.shake.max(0.25);
            self.news.push(News::Five(at));
        }
        if e.what == DANCES && was < DANCED && e.t >= DANCED && self.mates.iter().any(|m| m.pose.doing == EMOTES_FROM + DANCES && m.at.distance(self.hero.at) < DANCES_NEAR) {
            self.hero.life.cheer = self.hero.life.cheer.max(240.0);
            self.toast("NOBODY DANCES LIKE THE TWO OF YOU");
            self.cue(Cue::Good);
        }
        self.hero.emote = Some(e);
    }
}
