//! Delvers on other machines. Two rules keep it from ever pulling anyone about:
//!
//! * **Everyone is the only judge of their own delver.** Walking, dodging, blocking, and
//!   what their blade meets are settled at once on the machine they are played on, against
//!   what they can see. Nothing the host says moves them back.
//! * **The host is the only judge of the world.** Foes, doors, chests, the story. Guests
//!   are shown it a moment late ([`Clock`]), always between two things that were true, so
//!   it never has to be guessed and then corrected.
//!
//! What one side does to the other's things is sent as a difference: so much life off this
//! foe ([`Dealt`]), so much gold to that delver ([`Gift`]). Differences add up whatever
//! order they come in. Nothing here knows about sockets; see [`crate::net`] for those.

use super::{
    foe::{Act, Foe, State},
    game::{Drop, Field, Fx, Game, Input, STEP, Shot, Snd, Target},
    hero::{Body, Do},
    map::{Floor, Placed, Tile},
    menu::Page,
    party::{Call, Down, Soul},
    save::Save,
};
use crate::data::{
    foes::Kind,
    gear::{Slot, Trait, What},
    lords::Feat,
    magic::Spell,
    story::Who,
};
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Steps between two tellings of where everything is.
const EVERY: u32 = 2;
/// Farther than this a foe is not told of. (They are drawn within 46 m.)
const SIGHT: f32 = 50.0;
/// Seconds a landing blow goes on being told of, in case a telling is lost.
const RETELL: f64 = 0.35;

// ---- what is said ------------------------------------------------------------------------

/// What can be seen of a delver.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    pub at: Vec2,
    pub pace: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub now: Do,
    pub t: f32,
    pub blocking: bool,
    /// Carrying a light that burns.
    pub lit: bool,
    pub life: f32,
    pub max_life: f32,
    pub unseen: f32,
    pub down: Option<Down>,
}

/// What is told of a delver once, and again when it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub name: String,
    pub people: u8,
    pub calling: u8,
    pub level: u32,
    /// What is in the hand: kind, tier, and its name if it has one. What is worn, as it is shown.
    pub hand: Option<(What, u8, Option<u8>)>,
    pub worn: Vec<super::wardrobe::Seen>,
    pub off: Option<(What, u8, Option<u8>)>,
    /// What the thing in hand does to what it hits, to be seen on it.
    pub traits: Vec<Trait>,
    pub looks: crate::data::looks::Looks,
    /// Which of the dyes their cloth has been in.
    pub dye: u8,
}

/// A guest's own body, told thirty times a second. Only the newest matters.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Me {
    pub step: u32,
    /// The last place they were put by the host; anything older is from before that.
    pub placed: u32,
    pub act_held: bool,
    pub shown: Shown,
}

/// A foe, small.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    id: u32,
    kind: Kind,
    at: [i16; 2],
    yaw: i16,
    life: f32,
    max: f32,
    stance: u8,
    state: u8,
    mv: u8,
    blow: u8,
    t: u16,
    long: u16,
    to: Option<[i16; 2]>,
    marks: u16,
    part: u8,
    next: u8,
    whom: u8,
}

/// A blow that came down, and when.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Land {
    pub at: f64,
    pub foe: u32,
    pub mv: u8,
    pub blow: u8,
}

/// The world at one moment.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snap {
    pub at: f64,
    pub visit: u32,
    /// The last thing the guest did to a foe that is counted in here.
    pub heard: u32,
    pub foes: Vec<Seen>,
    pub others: Vec<(u8, Shown)>,
    pub lands: Vec<Land>,
    pub lord: Option<u32>,
    pub keys: u8,
    pub dying: Option<f32>,
    pub lift: f32,
    /// What is strange here, for how long, and how many have fallen on this floor.
    pub odd: Option<(super::omen::Strange, f32)>,
    pub felled: u32,
}

/// What a guest did to a foe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Dealt {
    pub id: u32,
    pub life: f32,
    pub stance: f32,
    pub burn: f32,
    pub chill: f32,
    pub bleed: f32,
    pub toll: f32,
    pub slow: Option<(f32, f32)>,
    pub shove: Vec2,
    pub loot: u32,
    pub cracked: bool,
    pub fence: bool,
    pub woke: bool,
    pub lost: bool,
    pub ended: Option<(bool, bool)>,
    /// 1 flinched, 2 reels, 3 was turned aside.
    pub state: u8,
}

/// What a guest wants done to the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Want {
    Act(Target),
    Door(IVec2, bool),
    Found(IVec2),
    Broke(usize),
    Key(usize),
    Sprung(usize),
    Pick { page: Page, at: usize, alt: bool },
    Home,
    /// Marks a place on the map, or takes the mark away.
    Flag(Option<Vec2>),
    /// Pours a tonic into somebody.
    Nurse(u8),
    /// Reads the scroll that opens a door to the town.
    Portal,
    Hatch,
    Crawl(f32),
    /// A spell of theirs heals whoever is near them.
    Share(f32),
    /// An art of theirs brings those near them nearer to one of their own.
    Duet,
    /// An art of theirs gets those up who are down within so many metres.
    Raise(f32),
    /// And this one has everything within so many metres after them, for so many seconds.
    Taunt(f32, f32),
    Gone(u32),
    Shot(Shot),
    Field(Field),
    Dealt(u32, Vec<Dealt>),
    Fx(Vec<Fx>),
    Fell,
    /// Something of theirs for another.
    Give(u8, super::game::Loot),
    Trade(super::trade::TradeSay),
    /// Something of theirs, put down where they stand.
    Leave(super::held::Left),
    /// Up to the town, and everybody's place kept.
    Climb,
    /// And down again to it.
    Return,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Up {
    Me(Me),
    /// Their delver as they are now, whenever that changes.
    Save(Box<Save>),
    /// Which floor they were on, where they stood, and what they ask for.
    Want(u32, Shown, Vec<Want>),
}

/// What the host's world gives a guest, or takes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gift {
    pub level: i64,
    pub lesson: i64,
    pub points: i64,
    pub gold: i64,
    pub given: i32,
    pub oil: Option<f32>,
    pub lamp: Option<bool>,
    pub second_wind: Option<bool>,
    pub uses: Vec<(u8, i16)>,
    pub spells: Vec<Spell>,
    pub things: Vec<(What, u8, Vec<Trait>, Option<u8>, u8)>,
    pub deeds: Vec<u8>,
    /// Goals of the vigil they have met.
    pub vows: Vec<u8>,
    pub felled: Vec<(Kind, u32)>,
    pub life: f32,
    pub spirit: f32,
    pub pace: Vec2,
    pub lock: Option<Option<u32>>,
}

/// Something that happened in the host's world.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Happen {
    Floor { visit: u32, placed: u32, floor: Box<Floor>, seen: Vec<u8>, at: Vec2, yaw: f32, life: f32, spirit: f32 },
    Place { placed: u32, at: Vec2 },
    Tile(IVec2, Tile),
    Prop(usize, Placed),
    /// Props came or went: all of them again.
    Props(Vec<Placed>),
    Seen(Vec<u8>),
    Shot(Shot),
    Gone(u32),
    Field(Field),
    /// A guardian has marked a place.
    Peril(super::feat::Peril),
    /// None of those marked will come down after all.
    Calm,
    Drop(Drop),
    Fx(Vec<Fx>),
    Page(Page),
    Gift(Box<Gift>),
    Tale(Box<Save>),
    Look(u8, Option<Look>),
    Up(f32),
    Call(Option<Call>),
    Trades(Vec<super::trade::Trade>),
    /// What has been put down on this floor.
    Left(Vec<super::held::Left>),
    /// The floor where everybody's place is kept.
    Kept(Option<u16>),
    /// How the vigil goes.
    Vigil(super::vigil::Watch),
    /// The doors: which they went through, how that goes, and what is settled about the next.
    Ways(super::doors::Ways),
    /// How the way on is held.
    Dread(super::dread::Stand),
    /// Every place on the map that somebody has marked.
    Flags(Vec<super::flag::Flag>),
    /// The streak went on, was cut short, or is over.
    Glory(super::glory::Glory),
    /// The vigil begins anew, and they with it.
    Fresh(Box<Save>),
    /// They have agreed: these things and this much gold are no longer theirs.
    Settled(Vec<u32>, u32),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Word {
    Snap(Snap),
    Happen(f64, Vec<Happen>),
}

// ---- small things ------------------------------------------------------------------------

/// Plays back what was told at an even pace, a little behind it, however unevenly it
/// comes. It never runs backwards and never runs past what is known.
#[derive(Clone, Debug, Default)]
pub struct Clock {
    pub play: f64,
    /// Theirs less ours, evened out, and how much that jumps about.
    lead: f64,
    shake: f64,
    newest: f64,
    begun: bool,
}

impl Clock {
    pub fn heard(&mut self, now: f64, stamp: f64) {
        if !self.begun {
            *self = Self { play: stamp - 0.09, lead: stamp - now, shake: 0.01, newest: stamp, begun: true };
            return;
        }
        if stamp <= self.newest {
            return;
        }
        self.newest = stamp;
        let off = stamp - now - self.lead;
        if off.abs() > 1.0 {
            // They stopped for a while, or we did.
            self.lead = stamp - now;
            return;
        }
        self.lead += off * 0.08;
        self.shake += (off.abs() - self.shake) * if off.abs() > self.shake { 0.25 } else { 0.02 };
    }

    /// How far behind the newest it means to stay.
    pub fn delay(&self) -> f64 {
        (0.05 + self.shake * 2.5).clamp(0.06, 0.30)
    }

    /// Moves on by one step, at `pace` of the usual speed (a held breath, a slow moment).
    pub fn step(&mut self, now: f64, dt: f64, pace: f64) -> f64 {
        if !self.begun {
            return 0.0;
        }
        let behind = now + self.lead - self.delay() - self.play;
        let before = self.play;
        if behind.abs() > 1.2 {
            self.play = now + self.lead - self.delay();
        } else {
            // Slow moments are only had when there is room for them.
            let pace = if behind < 0.35 { pace } else { 1.0 };
            self.play += dt * pace * (1.0 + behind * 1.5).clamp(0.6, 1.25);
        }
        self.play = self.play.min(self.newest).max(before);
        self.play - before
    }
}

fn small(at: Vec2) -> [i16; 2] {
    (at * 100.0).round().as_i16vec2().to_array()
}
fn large(at: [i16; 2]) -> Vec2 {
    Vec2::new(f32::from(at[0]), f32::from(at[1])) / 100.0
}
fn ms(t: f32) -> u16 {
    (t * 1000.0).clamp(0.0, 65_000.0) as u16
}

fn pack(bits: &[bool]) -> Vec<u8> {
    bits.chunks(8).map(|c| c.iter().enumerate().fold(0, |b, (i, on)| b | u8::from(*on) << i)).collect()
}
fn unpack(into: &mut [bool], bits: &[u8]) {
    for (i, on) in into.iter_mut().enumerate() {
        *on |= bits.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1);
    }
}

impl Shown {
    pub fn of(body: &Body, save: &Save, down: Option<Down>) -> Self {
        Self {
            at: body.at, pace: body.pace, yaw: body.yaw, pitch: body.pitch, now: body.now, t: body.t, blocking: body.blocking, lit: save.lamp && save.oil > 0.0,
            life: body.life, max_life: body.max_life, unseen: body.unseen, down,
        }
    }

    fn onto(&self, body: &mut Body) {
        (body.at, body.pace, body.yaw, body.pitch) = (self.at, self.pace, self.yaw, self.pitch);
        (body.now, body.t, body.blocking) = (self.now, self.t, self.blocking);
        if self.life < body.life - 0.5 {
            body.since_hurt = 0.0;
        }
        (body.life, body.max_life, body.unseen) = (self.life, self.max_life, self.unseen);
    }

    fn between(a: &Self, b: &Self, k: f32) -> Self {
        if a.at.distance(b.at) > 4.0 {
            return if k < 0.5 { *a } else { *b };
        }
        let same = std::mem::discriminant(&a.now) == std::mem::discriminant(&b.now) && b.t >= a.t;
        Self {
            at: a.at.lerp(b.at, k), pace: a.pace.lerp(b.pace, k), yaw: a.yaw + super::map::turn(a.yaw, b.yaw) * k, pitch: a.pitch + (b.pitch - a.pitch) * k,
            t: if same { a.t + (b.t - a.t) * k } else { a.t + k * EVERY as f32 * STEP }, ..*a
        }
    }
}

impl Look {
    pub fn of(save: &Save) -> Self {
        Self { name: save.name.clone(), people: save.people, calling: save.calling, level: save.level, hand: save.arm().map(|t| (t.what, t.tier, t.named)), worn: save.dressed().worn.into_iter().flatten().collect(), dye: save.wardrobe.dye, off: save.other().map(|t| (t.what, t.tier, t.named)), traits: save.arm().map_or_else(Vec::new, |t| t.traits.clone()), looks: save.looks }
    }

    /// Enough of a delver to be drawn and to stand among the others.
    fn save(&self) -> Save {
        let mut save = Save::new(&self.name, self.people, self.calling, 1);
        (save.level, save.looks, save.wardrobe.dye) = (self.level, self.looks, self.dye);
        save.pack.clear();
        (save.hands, save.off, save.hand, save.worn, save.charms) = ([None; 2], [None; 2], 0, [None; Slot::COUNT], [None; 3]);
        if let Some((what, tier, named)) = self.hand {
            save.hands[0] = Some(save.gain(what, tier, self.traits.clone(), named));
        }
        if let Some((what, tier, named)) = self.off {
            save.off[0] = Some(save.gain(what, tier, Vec::new(), named));
        }
        for seen in &self.worn {
            if let Some(slot) = seen.what.slot() {
                // As many traits as make it look that well made; which they are nobody sees.
                let traits = if seen.named.is_some() { Vec::new() } else { vec![Trait(0); usize::from(seen.quality as u8)] };
                save.worn[slot as usize] = Some(save.gain(seen.what, seen.tier, traits, seen.named));
            }
        }
        save
    }
}

impl Seen {
    fn of(f: &Foe) -> Self {
        let mut s = Self {
            id: f.id, kind: f.kind, at: small(f.at), yaw: (super::map::turn(0.0, f.yaw) * 10_000.0) as i16, life: f.life, max: f.max, stance: (f.stance / f.sturdy().max(0.01) * 255.0).clamp(0.0, 255.0) as u8,
            state: 0, mv: 0, blow: 0, t: 0, long: 0, to: None, part: f.part as u8, next: f.next as u8, whom: f.whom, marks: 0,
        };
        for (i, on) in [f.cracked, f.stone, f.hidden, f.risen, f.small, f.burn > 0.0, f.chill > 0.0, f.bleed > 0.0, f.loot > 0, f.chill > 1.0, f.slow.1 > 0.0, f.toll > 0.0, f.great, f.tame, f.ally].into_iter().enumerate() {
            s.marks |= u16::from(on) << i;
        }
        (s.state, s.t) = match f.state {
            State::Idle => (0, 0),
            State::Hunt => (1, 0),
            State::Wind { mv, blow, t, long } => {
                (s.blow, s.long) = (blow as u8, ms(long));
                s.mv = f.kind.moves(f.part).iter().position(|m| *m == mv).unwrap_or(0) as u8;
                (2, ms(t))
            }
            State::Rest { t } => (3, ms(t)),
            State::Reel { t } => (4, ms(t)),
            State::Flinch { t } => (5, ms(t)),
            State::Rise { t } => (6, ms(t)),
            State::Under { t, to } => {
                s.to = Some(small(to));
                (7, ms(t))
            }
            State::Dead { t } => (8, ms(t)),
            State::Show { act, t, long } => {
                (s.mv, s.long) = (act as u8, ms(long));
                (9, ms(t))
            }
            State::Feat { feat, t, long } => {
                (s.mv, s.long) = (feat as u8, ms(long));
                (10, ms(t))
            }
        };
        s
    }

    /// What it is doing, that long after this was told.
    fn state(&self, on: f32) -> State {
        let t = f32::from(self.t) / 1000.0;
        let less = (t - on).max(0.0);
        match self.state {
            0 => State::Idle,
            2 => {
                let moves = self.kind.moves(self.part.into());
                let mv = moves[usize::from(self.mv) % moves.len()];
                State::Wind { mv, blow: usize::from(self.blow).min(mv.then.len()), t: t + on, long: f32::from(self.long) / 1000.0 }
            }
            3 => State::Rest { t: less },
            4 => State::Reel { t: less },
            5 => State::Flinch { t: less },
            6 => State::Rise { t: less },
            7 => State::Under { t: less, to: large(self.to.unwrap_or(self.at)) },
            8 => State::Dead { t: t + on },
            9 => State::Show { act: [Act::Entrance, Act::Turn, Act::Taunt][usize::from(self.mv) % 3], t: t + on, long: f32::from(self.long) / 1000.0 },
            10 => State::Feat { feat: Feat::ALL[usize::from(self.mv) % Feat::ALL.len()], t: t + on, long: f32::from(self.long) / 1000.0 },
            _ => State::Hunt,
        }
    }

    fn mark(&self, i: u16) -> bool {
        self.marks >> i & 1 == 1
    }
}

impl Gift {
    /// What changed about a delver while the host had them in hand.
    fn between(was: &Known, soul: &Soul) -> Option<Self> {
        let (a, b) = (&was.save, &soul.save);
        let less = |a: f32, b: f32| if (a - b).abs() > 0.001 { b - a } else { 0.0 };
        let mut g = Self {
            life: less(was.life, soul.body.life), spirit: less(was.spirit, soul.body.spirit), pace: soul.body.pace - was.pace, lock: (soul.body.lock != was.lock).then_some(soul.body.lock),
            ..Self::default()
        };
        // Most steps, nothing has.
        if a != b {
            (g.level, g.lesson, g.points) = (i64::from(b.level) - i64::from(a.level), i64::from(b.lesson) - i64::from(a.lesson), i64::from(b.points) - i64::from(a.points));
            (g.gold, g.given) = (i64::from(b.gold) - i64::from(a.gold), b.given - a.given);
            g.oil = (b.oil != a.oil).then_some(b.oil);
            g.lamp = (b.lamp != a.lamp).then_some(b.lamp);
            g.second_wind = (b.second_wind != a.second_wind).then_some(b.second_wind);
            g.uses = (0..b.uses.len()).filter(|i| b.uses[*i] != a.uses[*i]).map(|i| (i as u8, i16::from(b.uses[i]) - i16::from(a.uses[i]))).collect();
            g.spells = b.spells.iter().filter(|s| !a.spells.contains(s)).copied().collect();
            g.deeds = b.deeds.iter().filter(|d| !a.deeds.contains(d)).copied().collect();
            g.vows = b.vows.iter().filter(|v| !a.vows.contains(v)).copied().collect();
            g.things = b.pack.iter().filter(|t| t.id >= a.next_id).map(|t| (t.what, t.tier, t.traits.clone(), t.named, t.plus)).collect();
            g.felled = b.felled.iter().map(|(k, n)| (*k, n - a.felled.iter().find(|(j, _)| j == k).map_or(0, |(_, m)| *m).min(*n))).filter(|(_, n)| *n > 0).collect();
        }
        (g != Self::default()).then_some(g)
    }
}

// ---- the host's side ---------------------------------------------------------------------

/// How a guest was when last heard from, so that what the host does to them can be told.
struct Known {
    save: Save,
    life: f32,
    spirit: f32,
    pace: Vec2,
    at: Vec2,
    lock: Option<u32>,
}

impl Known {
    fn of(soul: &Soul) -> Self {
        Self { save: soul.save.clone(), life: soul.body.life, spirit: soul.body.spirit, pace: soul.body.pace, at: soul.body.at, lock: soul.body.lock }
    }
}

struct Seat {
    id: u8,
    known: Known,
    clock: Clock,
    told: VecDeque<(f64, Me)>,
    placed: u32,
    heard: u32,
    /// Whether they have come to the floor there is now.
    here: bool,
    down: bool,
    out: Vec<Happen>,
    looks: Vec<(u8, Look)>,
}

#[derive(Default)]
pub struct Hosting {
    seats: Vec<Seat>,
    step: u32,
    visit: u32,
    tiles: Vec<Tile>,
    props: Vec<Placed>,
    seen: Vec<bool>,
    shots: Vec<u32>,
    /// Whether a guardian had anything marked when they were last told.
    perils: bool,
    tale: Option<Box<Save>>,
    call: Option<Call>,
    lands: Vec<Land>,
    trades: Vec<super::trade::Trade>,
    left: usize,
    watch: super::vigil::Watch,
    ways: super::doors::Ways,
    stand: super::dread::Stand,
    flags: Vec<super::flag::Flag>,
    glory: super::glory::Glory,
    /// Seconds since that was told.
    glory_age: f32,
}

impl Hosting {
    pub fn is_empty(&self) -> bool {
        self.seats.is_empty()
    }

    /// Someone comes in. Says which place is theirs.
    pub fn welcome(&mut self, game: &mut Game, save: Save) -> Option<u8> {
        let id = game.join(save)?;
        if self.seats.is_empty() {
            self.learn_floor(game);
            // What flies and burns already is told of below, and only there.
            self.shots = game.shots.iter().map(|s| s.id).collect();
            for i in 0..game.fields.len() {
                if game.fields[i].id == 0 {
                    game.fields[i].id = game.id();
                }
            }
            for i in 0..game.perils.len() {
                game.perils[i].id = game.id();
            }
        }
        let soul = game.others.iter_mut().find(|o| o.id == id)?;
        soul.far = true;
        let known = Known::of(soul);
        self.seats.push(Seat { id, known, clock: Clock::default(), told: VecDeque::new(), placed: 0, heard: 0, here: false, down: false, out: Vec::new(), looks: Vec::new() });
        let n = self.seats.len() - 1;
        self.seats[n].out.push(Happen::Tale(Box::new(tale(&game.save))));
        self.show_floor(game, n);
        for shot in &game.shots {
            self.seats[n].out.push(Happen::Shot(*shot));
        }
        for field in &game.fields {
            self.seats[n].out.push(Happen::Field(*field));
        }
        for peril in &game.perils {
            self.seats[n].out.push(Happen::Peril(*peril));
        }
        if let Some(vigil) = &game.vigil {
            self.seats[n].out.push(Happen::Vigil(vigil.watch.clone()));
        }
        self.seats[n].out.push(Happen::Ways(game.ways.clone()));
        self.seats[n].out.push(Happen::Dread(game.dread.stand));
        self.seats[n].out.push(Happen::Flags(game.flags.clone()));
        self.seats[n].out.push(Happen::Glory(game.glory));
        if game.call.is_some() {
            self.seats[n].out.push(Happen::Call(game.call.clone()));
        }
        Some(id)
    }

    pub fn part(&mut self, game: &mut Game, id: u8) {
        self.seats.retain(|s| s.id != id);
        game.part(id);
        for s in &mut self.seats {
            s.looks.retain(|(who, _)| *who != id);
            s.out.push(Happen::Look(id, None));
        }
    }

    fn learn_floor(&mut self, game: &Game) {
        self.visit += 1;
        self.tiles.clone_from(&game.floor.tiles);
        self.props.clone_from(&game.floor.props);
        self.seen.clone_from(&game.seen);
        self.left = game.floor.left.len();
    }

    /// What was given or taken in the step in which the floor changed. Where they stand and how
    /// they are is told with the floor itself.
    fn settle_up(&mut self, game: &Game, n: usize) {
        let s = &mut self.seats[n];
        let Some(o) = game.others.iter().find(|o| o.id == s.id) else { return };
        if let Some(gift) = Gift::between(&s.known, o) {
            s.out.push(Happen::Gift(Box::new(Gift { life: 0.0, spirit: 0.0, pace: Vec2::ZERO, lock: None, ..gift })));
        }
    }

    /// They are as they were on their first day.
    fn renew(&mut self, game: &Game, n: usize) {
        let s = &mut self.seats[n];
        if let Some(o) = game.others.iter().find(|o| o.id == s.id) {
            s.out.push(Happen::Fresh(Box::new(o.save.clone())));
        }
    }

    fn show_floor(&mut self, game: &mut Game, n: usize) {
        let s = &mut self.seats[n];
        let Some(o) = game.others.iter_mut().find(|o| o.id == s.id) else { return };
        s.placed += 1;
        (s.here, s.down) = (false, o.down.is_some());
        s.told.clear();
        s.known = Known::of(o);
        s.out.push(Happen::Kept(game.kept));
        s.out.push(Happen::Floor {
            visit: self.visit, placed: s.placed, floor: Box::new(game.floor.clone()), seen: pack(&game.seen), at: o.body.at, yaw: o.body.yaw,
            life: o.body.life / o.body.max_life, spirit: o.body.spirit / o.body.max_spirit.max(1.0),
        });
    }

    /// Takes in what a guest said. `now` is this machine's clock, in seconds.
    pub fn hear(&mut self, game: &mut Game, id: u8, word: Up, now: f64) {
        let Some(n) = self.seats.iter().position(|s| s.id == id) else { return };
        let visit = self.visit;
        match word {
            // Still where they were on the last floor.
            Up::Me(_) if game.fx.contains(&Fx::Enter) => {}
            Up::Me(me) => {
                let s = &mut self.seats[n];
                if me.placed != s.placed || !sound(&me.shown) {
                    return;
                }
                let stamp = f64::from(me.step) * f64::from(STEP);
                s.here = true;
                s.clock.heard(now, stamp);
                if s.told.back().is_none_or(|(t, _)| *t < stamp) {
                    s.told.push_back((stamp, me));
                    if s.told.len() > 40 {
                        s.told.pop_front();
                    }
                }
            }
            Up::Save(save) => {
                // What they had in the run before this one is gone, even if word of it comes late.
                let late = game.vigil.as_ref().is_some_and(|v| save.nights != v.run);
                if save.is_whole() && !late && let Some(o) = game.others.iter_mut().find(|o| o.id == id) {
                    // What was given them this moment is told before it is written over.
                    if let Some(gift) = Gift::between(&self.seats[n].known, o) {
                        self.seats[n].out.push(Happen::Gift(Box::new(gift)));
                    }
                    let mut save = save.made_sound();
                    // The story stays the host's.
                    o.save.trade_tale(&mut save);
                    o.save = save;
                    game.with(id, |g| {
                        let life = (g.body.life, g.body.max_life);
                        g.tally();
                        (g.body.life, g.body.max_life) = life;
                    });
                    self.remember(game, n);
                }
            }
            Up::Want(on, shown, wants) => {
                for want in wants {
                    let stale = on != visit && !matches!(want, Want::Dealt(..) | Want::Give(..) | Want::Trade(_) | Want::Leave(_));
                    if !stale && sound(&shown) {
                        self.grant(game, n, &shown, want);
                    }
                }
            }
        }
    }

    fn remember(&mut self, game: &Game, n: usize) {
        if let Some(o) = game.others.iter().find(|o| o.id == self.seats[n].id) {
            self.seats[n].known = Known::of(o);
        }
    }

    /// Does what a guest asks, with them in hand, where they stood when they asked.
    fn grant(&mut self, game: &mut Game, n: usize, shown: &Shown, want: Want) {
        let id = self.seats[n].id;
        let Some(o) = game.others.iter_mut().find(|o| o.id == id) else { return };
        let from = o.fx.len();
        let stood = o.body.at;
        if o.down.is_none() && self.seats[n].here {
            (o.body.at, o.body.yaw) = (shown.at, shown.yaw);
        }
        // What their own machine has shown them already.
        let mut knew = false;
        match want {
            Want::Act(target) => {
                let ok = match target {
                    Target::Prop(i) => game.floor.props.get(i).is_some_and(|p| !p.prop.quiet(p.used) && p.at.distance(shown.at) < 6.0),
                    Target::Tile(cell) => Floor::middle(cell).distance(shown.at) < 8.0,
                };
                if ok {
                    game.with(id, |g| g.act_on(target));
                }
            }
            Want::Door(cell, open) => {
                let now = game.floor.tile(cell);
                knew = true;
                if open && now == Tile::Door || !open && now == Tile::Open {
                    game.with(id, |g| g.act_on(Target::Tile(cell)));
                }
                // Somebody was in the way. Theirs is put back as it is here.
                if !open && game.floor.tile(cell) == Tile::Open {
                    self.seats[n].out.push(Happen::Tile(cell, Tile::Open));
                }
            }
            Want::Found(cell) => {
                knew = true;
                if game.floor.tile(cell) == Tile::Hidden {
                    game.with(id, |g| g.open_hidden(cell));
                }
            }
            Want::Broke(i) => {
                knew = true;
                if game.floor.props.get(i).is_some_and(|p| !p.used && matches!(p.prop, super::map::Prop::Urn | super::map::Prop::Barrel)) {
                    game.with(id, |g| g.break_urn(i));
                }
            }
            Want::Share(share) => {
                if share.is_finite() {
                    game.with(id, |g| g.heal_near(share.clamp(0.0, 0.5)));
                }
            }
            Want::Duet => game.with(id, Game::duet),
            Want::Raise(reach) => {
                if reach.is_finite() {
                    game.with(id, |g| g.raise_near(reach.clamp(0.0, 20.0)));
                }
            }
            Want::Taunt(reach, secs) => {
                if reach.is_finite() && secs.is_finite() {
                    game.with(id, |g| g.taunt(reach.clamp(0.0, 20.0), secs.clamp(0.0, 10.0)));
                }
            }
            Want::Key(i) => {
                if game.floor.props.get(i).is_some_and(|p| !p.used && p.prop == super::map::Prop::Key) {
                    game.floor.props[i].used = true;
                    game.keys += 1;
                    game.with(id, |g| {
                        g.sound(Snd::Find);
                        g.note("A KEY.");
                    });
                }
            }
            Want::Sprung(i) => {
                knew = true;
                if let Some(super::map::Prop::Snare(snare)) = game.floor.props.get(i).filter(|p| !p.used).map(|p| p.prop) {
                    game.with(id, |g| g.spring_snare(i, snare));
                }
            }
            Want::Pick { page, at, alt } => {
                let open = match page {
                    // The row may have moved since they saw it: only what is asked of the host.
                    Page::Talk(who) => game.is_quest(who, at),
                    Page::Event { event, prop } => game.floor.props.get(prop).is_some_and(|p| !p.used && p.prop == super::map::Prop::Event(event)),
                    // Only who is still held down there, and only where they are.
                    Page::Free(who) => matches!(who, Who::Rook | Who::Vex | Who::Orin) && game.floor.find(|p| p == super::map::Prop::Person(who)).is_some(),
                    // These are in the town and nowhere else.
                    Page::Rope | Page::Sleep => game.in_town(),
                    _ => page.is_the_hosts(),
                };
                if open {
                    game.with(id, |g| {
                        g.pages.clear();
                        g.open(page.clone());
                        g.choose_on(page.clone(), at, alt);
                        g.pages.retain(|p| p.page != page);
                    });
                } else {
                    game.with(id, |g| g.note("SOMEBODY WAS THERE BEFORE YOU."));
                }
            }
            Want::Leave(left) => {
                let left = match left {
                    super::held::Left::Thing(t) => super::held::Left::Thing(t.made_sound()),
                    left => left,
                };
                game.with(id, |g| g.leave_here(left));
            }
            Want::Climb => game.with(id, Game::climb),
            Want::Return => game.with(id, Game::go_back),
            Want::Trade(say) => game.with(id, |g| g.trade_said(say)),
            Want::Give(to, loot) => {
                // Whoever it was for has gone: it goes back to the one who gave it.
                let to = if game.ids().contains(&to) && !game.hushed.contains(&to) { to } else { id };
                let at = game.bodies().find(|(who, ..)| *who == to).map(|(_, b, _)| b.at);
                if let Some(at) = at {
                    game.with(id, |g| g.hand_over(to, at, loot.made_sound()));
                }
            }
            Want::Home => game.with(id, |g| g.swallow(crate::data::gear::Use::Bellcord)),
            Want::Flag(at) => game.with(id, |g| g.set_flag(at)),
            Want::Nurse(to) => game.with(id, |g| g.tend(to)),
            Want::Portal => game.with(id, |g| g.swallow(crate::data::gear::Use::Portal)),
            Want::Hatch => {
                if game.in_town() && game.floor.find(|p| p == super::map::Prop::Hatch).is_none() {
                    game.enter_hatch();
                }
            }
            Want::Crawl(secs) => {
                if secs.is_finite() {
                    game.crawl = game.crawl.max(secs.min(1.0));
                }
            }
            Want::Gone(shot) => {
                game.shots.retain(|s| s.id != shot);
            }
            Want::Shot(mut shot) => {
                let numbers = [shot.at.x, shot.at.y, shot.way.x, shot.way.y, shot.high, shot.rise, shot.harm, shot.shake, shot.left, shot.blast];
                if numbers.iter().all(|n| n.is_finite()) {
                    (shot.theirs, shot.whose) = (false, id);
                    game.shots.push(shot);
                }
            }
            Want::Field(mut field) => {
                if [field.at.x, field.at.y, field.radius, field.harm, field.left, field.tick].iter().all(|n| n.is_finite()) {
                    (field.theirs, field.whose, field.id) = (false, id, 0);
                    game.fields.push(field);
                }
            }
            Want::Dealt(seq, all) => {
                self.seats[n].heard = seq;
                knew = true;
                game.with(id, |g| {
                    for d in &all {
                        g.take_dealt(d);
                    }
                });
            }
            Want::Fx(mut all) => {
                // What there is to see and hear, and nothing that says what the world does.
                all.retain(|fx| fx.is_shared() && !matches!(fx, Fx::Enter | Fx::Changed | Fx::Saved));
                for o in game.others.iter_mut().filter(|o| o.id != id) {
                    o.fx.extend(all.iter().cloned());
                    o.shared = o.fx.len();
                }
                game.fx.extend(all);
                game.shared = game.fx.len();
            }
            Want::Fell => {
                if game.others.iter().any(|o| o.id == id && o.down.is_none()) {
                    game.with(id, Game::go_down);
                    self.seats[n].down = true;
                    if let Some(o) = game.others.iter_mut().find(|o| o.id == id) {
                        o.fx.truncate(from);
                        o.shared = o.fx.len();
                    }
                }
            }
        }
        if let Some(o) = game.others.iter_mut().find(|o| o.id == id) {
            if knew {
                let mut n = 0;
                o.fx.retain(|fx| {
                    n += 1;
                    n <= from || !matches!(fx, Fx::Chips { .. } | Fx::Rumble(..) | Fx::Shake(_) | Fx::Sound(Snd::Kill | Snd::Urn | Snd::Secret | Snd::Door | Snd::Snare, _))
                });
                o.shared = o.fx.len();
            }
            if o.body.at == shown.at {
                o.body.at = stood;
            }
        }
    }

    /// Before each step, and before [`Self::hear`]: stands every guest where they said they
    /// were.
    pub fn before(&mut self, game: &mut Game, now: f64) {
        if game.fx.contains(&Fx::Enter) {
            // What was said on the last floor is about the last floor.
            for s in &mut self.seats {
                s.told.clear();
            }
        }
        for s in &mut self.seats {
            let Some(o) = game.others.iter_mut().find(|o| o.id == s.id) else { continue };
            if !s.here {
                // Still on the stairs. Nothing here has seen them yet.
                (o.body.unseen, o.body.pace) = (1.0, Vec2::ZERO);
                s.known.pace = Vec2::ZERO;
                continue;
            }
            s.clock.step(now, f64::from(STEP), 1.0);
            let play = s.clock.play;
            while s.told.len() > 2 && s.told[1].0 <= play {
                s.told.pop_front();
            }
            let Some((t0, a)) = s.told.front() else { continue };
            let shown = match s.told.get(1) {
                Some((t1, b)) => Shown::between(&a.shown, &b.shown, ((play - t0) / (t1 - t0)).clamp(0.0, 1.0) as f32),
                None => a.shown,
            };
            o.input = Input { act_held: a.act_held, yaw: shown.yaw, pitch: shown.pitch, ..Input::default() };
            shown.onto(&mut o.body);
            (o.save.lamp, o.save.oil) = (shown.lit, if shown.lit { o.save.oil.max(0.05) } else { o.save.oil });
            (s.known.save.lamp, s.known.save.oil) = (o.save.lamp, o.save.oil);
            (s.known.life, s.known.pace, s.known.at) = (o.body.life, o.body.pace, o.body.at);
        }
    }

    /// After each step: everything there is to tell, whom to tell it, and whether only the
    /// newest of it matters.
    pub fn after(&mut self, game: &mut Game) -> Vec<(u8, Word, bool)> {
        let mut out = Vec::new();
        self.lands.append(&mut game.lands);
        self.lands.retain(|l| game.world - l.at < RETELL);
        if self.seats.is_empty() {
            return out;
        }
        self.step += 1;
        let entered = game.fx.contains(&Fx::Enter) || game.floor.tiles.len() != self.tiles.len();
        if entered {
            self.learn_floor(game);
            self.shots.clear();
            // Nothing of what they had is theirs any more: there is no difference to tell.
            let renewed = game.vigil.as_mut().is_some_and(|v| std::mem::take(&mut v.renewed));
            for n in 0..self.seats.len() {
                if renewed {
                    self.renew(game, n);
                } else {
                    self.settle_up(game, n);
                }
                self.show_floor(game, n);
            }
        } else {
            self.tell_floor(game);
        }
        if self.ways != game.ways {
            self.ways.clone_from(&game.ways);
            self.tell_all(&Happen::Ways(self.ways.clone()));
        }
        if self.stand != game.dread.stand {
            self.stand = game.dread.stand;
            self.tell_all(&Happen::Dread(self.stand));
        }
        if self.flags != game.flags {
            self.flags.clone_from(&game.flags);
            self.tell_all(&Happen::Flags(self.flags.clone()));
        }
        // Theirs runs down by itself, as this does.
        let expected = self.glory.left - self.glory_age;
        if self.glory.streak != game.glory.streak || (game.glory.left - expected).abs() > 0.5 {
            (self.glory, self.glory_age) = (game.glory, 0.0);
            self.tell_all(&Happen::Glory(self.glory));
        } else {
            self.glory_age += game.flowing;
        }
        if let Some(watch) = game.vigil.as_ref().map(|v| &v.watch).filter(|w| **w != self.watch) {
            self.watch.clone_from(watch);
            self.tell_all(&Happen::Vigil(watch.clone()));
        }
        let story = tale(&game.save);
        if self.tale.as_deref() != Some(&story) {
            self.tell_all(&Happen::Tale(Box::new(story.clone())));
            self.tale = Some(Box::new(story));
        }
        if self.call != game.call && (self.call.is_none() != game.call.is_none() || self.call.as_ref().map(|c| (c.to, c.by)) != game.call.as_ref().map(|c| (c.to, c.by))) {
            self.tell_all(&Happen::Call(game.call.clone()));
            self.call.clone_from(&game.call);
        }
        // What flies, what burns.
        let gone: Vec<u32> = self.shots.iter().filter(|id| !game.shots.iter().any(|s| s.id == **id)).copied().collect();
        for id in gone {
            self.shots.retain(|s| *s != id);
            self.tell_all(&Happen::Gone(id));
        }
        for i in 0..game.shots.len() {
            let shot = game.shots[i];
            if !self.shots.contains(&shot.id) {
                self.shots.push(shot.id);
                self.tell_but(shot.whose, !shot.theirs, &Happen::Shot(shot));
            }
        }
        for i in 0..game.fields.len() {
            if game.fields[i].id == 0 {
                game.fields[i].id = game.id();
                let field = game.fields[i];
                self.tell_but(field.whose, !field.theirs, &Happen::Field(field));
            }
        }
        if game.perils.is_empty() && self.perils {
            self.tell_all(&Happen::Calm);
        }
        self.perils = !game.perils.is_empty();
        for i in 0..game.perils.len() {
            if game.perils[i].id == 0 {
                game.perils[i].id = game.id();
                self.tell_all(&Happen::Peril(game.perils[i]));
            }
        }
        // Each one's own.
        let looks: Vec<(u8, Look)> = if self.step % 20 == 1 || entered { std::iter::once((game.me, Look::of(&game.save))).chain(game.others.iter().map(|o| (o.id, Look::of(&o.save)))).collect() } else { Vec::new() };
        for (who, ids, gold) in std::mem::take(&mut game.settled) {
            if let Some(s) = self.seats.iter_mut().find(|s| s.id == who) {
                s.out.push(Happen::Settled(ids, gold));
            }
        }
        if self.trades != game.trades {
            self.trades.clone_from(&game.trades);
            self.tell_all(&Happen::Trades(self.trades.clone()));
        }
        for s in &mut self.seats {
            for (id, look) in looks.iter().filter(|(id, _)| *id != s.id) {
                match s.looks.iter_mut().find(|(who, _)| who == id) {
                    Some((_, known)) if known == look => {}
                    Some((_, known)) => {
                        known.clone_from(look);
                        s.out.push(Happen::Look(*id, Some(look.clone())));
                    }
                    None => {
                        s.looks.push((*id, look.clone()));
                        s.out.push(Happen::Look(*id, Some(look.clone())));
                    }
                }
            }
            let mut i = 0;
            while i < game.drops.len() {
                if game.drops[i].whose == s.id { s.out.push(Happen::Drop(game.drops.remove(i))) } else { i += 1 }
            }
            let Some(o) = game.others.iter_mut().find(|o| o.id == s.id) else { continue };
            if o.body.at.distance(s.known.at) > 0.5 {
                s.placed += 1;
                s.told.clear();
                s.out.push(Happen::Place { placed: s.placed, at: o.body.at });
            }
            if s.down && o.down.is_none() {
                s.out.push(Happen::Up(o.body.life / o.body.max_life));
                (s.known.life, s.known.spirit) = (o.body.life, o.body.spirit);
            }
            s.down = o.down.is_some();
            if let Some(gift) = Gift::between(&s.known, o) {
                s.out.push(Happen::Gift(Box::new(gift)));
            }
            let (played, pages) = (o.save.played, std::mem::take(&mut o.pages));
            s.known = Known::of(o);
            s.known.save.played = played;
            s.out.extend(pages.into_iter().map(|p| Happen::Page(p.page)));
            let mut fx = std::mem::take(&mut o.fx);
            o.shared = 0;
            fx.retain(|f| !matches!(f, Fx::Enter | Fx::Changed));
            if !fx.is_empty() {
                s.out.push(Happen::Fx(fx));
            }
            if !s.out.is_empty() {
                out.push((s.id, Word::Happen(game.world, std::mem::take(&mut s.out)), false));
            }
        }
        if self.step.is_multiple_of(EVERY) {
            for s in &self.seats {
                out.push((s.id, Word::Snap(self.snap(game, s)), true));
            }
        }
        out
    }

    fn snap(&self, game: &Game, s: &Seat) -> Snap {
        let me = game.others.iter().find(|o| o.id == s.id);
        let at = me.map_or(game.body.at, |o| o.body.at);
        Snap {
            at: game.world, visit: self.visit, heard: s.heard, foes: game.foes.iter().filter(|f| f.at.distance(at) < SIGHT || f.kind.is_lord()).map(Seen::of).collect(),
            others: std::iter::once((game.me, Shown::of(&game.body, &game.save, game.down))).chain(game.others.iter().filter(|o| o.id != s.id).map(|o| (o.id, Shown::of(&o.body, &o.save, o.down)))).collect(),
            lands: self.lands.clone(), lord: game.lord, keys: game.keys, dying: game.dying, lift: me.and_then(|o| o.down).map_or(0.0, |d| d.lift), odd: game.strange_for(), felled: game.night.felled,
        }
    }

    fn tell_all(&mut self, what: &Happen) {
        for s in &mut self.seats {
            s.out.push(what.clone());
        }
    }
    fn tell_but(&mut self, whose: u8, but: bool, what: &Happen) {
        for s in self.seats.iter_mut().filter(|s| !but || s.id != whose) {
            s.out.push(what.clone());
        }
    }

    fn tell_floor(&mut self, game: &Game) {
        if self.tiles != game.floor.tiles {
            for i in 0..self.tiles.len() {
                if self.tiles[i] != game.floor.tiles[i] {
                    self.tiles[i] = game.floor.tiles[i];
                    let cell = IVec2::new(i as i32 % game.floor.w, i as i32 / game.floor.w);
                    self.tell_all(&Happen::Tile(cell, self.tiles[i]));
                }
            }
        }
        if self.left != game.floor.left.len() {
            self.left = game.floor.left.len();
            self.tell_all(&Happen::Left(game.floor.left.clone()));
        }
        if self.props.len() != game.floor.props.len() {
            self.props.clone_from(&game.floor.props);
            self.tell_all(&Happen::Props(self.props.clone()));
        } else if self.props != game.floor.props {
            for i in 0..self.props.len() {
                if self.props[i] != game.floor.props[i] {
                    self.props[i] = game.floor.props[i];
                    self.tell_all(&Happen::Prop(i, self.props[i]));
                }
            }
        }
        // The map is everyone's.
        if self.step.is_multiple_of(90) && self.seen != game.seen {
            self.seen.clone_from(&game.seen);
            self.tell_all(&Happen::Seen(pack(&self.seen)));
        }
    }
}

/// Only what of a save is the story.
fn tale(save: &Save) -> Save {
    let (mut out, mut all) = (Save::new("", 0, 0, 0), save.clone());
    out.trade_tale(&mut all);
    out
}

fn sound(s: &Shown) -> bool {
    s.at.is_finite() && s.pace.is_finite() && s.yaw.is_finite() && s.life.is_finite() && s.max_life.is_finite() && s.max_life > 0.0
}

impl Game {
    /// What was done to a foe elsewhere is done to it here.
    fn take_dealt(&mut self, d: &Dealt) {
        let Some(i) = self.foes.iter().position(|f| f.id == d.id) else { return };
        let me = self.me;
        let foe = &mut self.foes[i];
        let numbers = [d.life, d.stance, d.burn, d.chill, d.bleed, d.toll, d.shove.x, d.shove.y, d.slow.map_or(0.0, |s| s.0 + s.1)];
        if !foe.solid() || foe.ally || !numbers.iter().all(|n| n.is_finite()) {
            return;
        }
        if d.woke {
            foe.wake();
        }
        let together = d.life > 0.0 && matches!(foe.state, State::Reel { .. }) && foe.sore != me && foe.struck < super::hero::TOGETHER_WITHIN;
        if d.life > 0.0 {
            foe.stirred_up();
            (foe.sore, foe.struck, foe.stance_wait, foe.smug) = (me, 0.0, 0.0, 0);
            foe.hurried();
        }
        foe.life -= d.life * if together { super::hero::TOGETHER } else { 1.0 };
        foe.stance -= d.stance;
        foe.burn += d.burn;
        foe.chill += d.chill;
        foe.bleed += d.bleed;
        foe.toll += d.toll;
        foe.shove += d.shove;
        if d.loot > foe.loot {
            (foe.loot, foe.robbed) = (d.loot, me);
        }
        foe.cracked |= d.cracked;
        if d.fence {
            foe.fence = 2.4;
        }
        if let Some(slow) = d.slow {
            foe.slow = slow;
        }
        if d.lost {
            foe.lose_sight();
        }
        if d.state == 3 && !matches!(foe.state, State::Reel { .. }) {
            foe.state = State::Rest { t: 1.15 };
        }
        if d.state == 2 {
            foe.stance = foe.stance.min(0.0);
        }
        let (at, tall) = (foe.at, foe.tall());
        self.credit(me, d.life, false);
        if together {
            self.together_at(at, tall);
        }
        if d.life > 0.0 || d.state > 0 {
            self.foe_shaken(i);
        }
        if let Some((finished, reeling)) = d.ended {
            self.foes[i].life = 0.0;
            self.foe_dies(i, finished, reeling);
        } else if self.foes[i].life <= 0.0 {
            self.foe_dies(i, false, false);
        }
    }
}

// ---- the guest's side --------------------------------------------------------------------

/// What was done to a foe here and is not yet in what the host says of it.
struct Owed {
    seq: u32,
    dealt: Dealt,
    /// Seconds since, and seconds since the host's telling had it in.
    age: f32,
    known: Option<f32>,
}

pub struct Guest {
    clock: Clock,
    /// Their own story, kept safe while they are in somebody else's.
    home: Save,
    snaps: VecDeque<Snap>,
    later: VecDeque<(f64, Vec<Happen>)>,
    visit: u32,
    placed: u32,
    step: u32,
    seq: u32,
    owed: Vec<Owed>,
    /// What lay about for them on the floor they went up from, and which floor that is.
    lay: Option<((u16, i32, i32, [u32; 2]), Vec<super::game::Drop>)>,
    landed: Vec<Land>,
    looks: Vec<(u8, Look)>,
    shots: Vec<u32>,
    sent: Option<Save>,
    sent_for: u32,
    /// Words that wait to go out.
    out: Vec<(Up, bool)>,
    /// The host's floor has been seen.
    pub ready: bool,
}

/// A foe before a step, to see what the step did to it.
#[derive(Clone, Copy)]
struct Before {
    id: u32,
    life: f32,
    stance: f32,
    burn: f32,
    chill: f32,
    bleed: f32,
    toll: f32,
    slow: (f32, f32),
    shove: Vec2,
    loot: u32,
    cracked: bool,
    fence: f32,
    awake: bool,
    state: State,
}

impl Guest {
    /// Sits down at somebody's table with one's own delver.
    pub fn new(save: Save, id: u8) -> (Self, Game) {
        let home = save.clone();
        let mut game = Game::new(save);
        game.fx.clear();
        game.pages.clear();
        (game.me, game.away) = (id, true);
        // Numbers of one's own, which nobody else gives out.
        game.ids = u32::from(id) << 26;
        let guest = Self {
            clock: Clock::default(), home, snaps: VecDeque::new(), later: VecDeque::new(), visit: 0, placed: 0, step: 0, seq: 0, owed: Vec::new(), lay: None, landed: Vec::new(), looks: Vec::new(), shots: Vec::new(), sent: None, sent_for: 0,
            out: Vec::new(), ready: false,
        };
        (guest, game)
    }

    /// Sits down to somebody's vigil: `run` is who one is for as long as it lasts, and `home`
    /// stays as it was.
    pub fn on_vigil(home: Save, run: Save, id: u8) -> (Self, Game) {
        let (mut guest, mut game) = Self::new(run, id);
        guest.home = home;
        game.save.errands.clear();
        game.vigil = Some(Default::default());
        (guest, game)
    }

    /// The delver as they are to be written down: what they carry, and their own story.
    pub fn save(&self, game: &Game) -> Save {
        if game.vigil.is_some() {
            // Only how deep they came, and what they won, is kept of a vigil.
            return self.home.after_the_vigil(&game.save);
        }
        let (mut save, mut home) = (game.as_written(), self.home.clone());
        save.trade_tale(&mut home);
        if game.dying.is_none() {
            (save.life, save.spirit) = (game.body.life.max(1.0), game.body.spirit);
        }
        save
    }

    pub fn hear(&mut self, word: Word, now: f64) {
        match word {
            Word::Snap(snap) => {
                self.clock.heard(now, snap.at);
                if self.snaps.back().is_none_or(|s| s.at < snap.at) {
                    self.snaps.push_back(snap);
                }
            }
            Word::Happen(at, all) => self.later.push_back((at, all)),
        }
    }

    /// The visit is over: what is still on its way to their pack, or out of it, is seen to.
    pub fn settle_up(&mut self, game: &mut Game) {
        for (_, all) in std::mem::take(&mut self.later) {
            for what in all {
                if matches!(what, Happen::Drop(_) | Happen::Gift(_) | Happen::Settled(..)) {
                    self.happens(game, what, 0.0);
                }
            }
        }
    }

    pub fn said(&mut self) -> Vec<(Up, bool)> {
        std::mem::take(&mut self.out)
    }

    /// How far behind the host this machine shows the world, in seconds.
    pub fn delay(&self) -> f64 {
        self.clock.delay()
    }

    /// One sixtieth of a second on this machine.
    pub fn step(&mut self, game: &mut Game, input: &Input, now: f64) {
        self.step += 1;
        // The world holds its breath with one's own hands, and slows with one's own dodge.
        let pace = if game.hitstop > 0.0 { 0.0 } else if game.crawl > 0.0 { 0.45 } else { 1.0 };
        let on = self.clock.step(now, f64::from(STEP), pace) as f32;
        game.flowing = on;
        while self.later.front().is_some_and(|(at, _)| !self.ready || *at <= self.clock.play) {
            let Some((at, all)) = self.later.pop_front() else { break };
            for what in all {
                self.happens(game, what, (self.clock.play - at).clamp(0.0, 0.5) as f32);
            }
        }
        if !self.ready {
            return;
        }
        game.crawl -= STEP;
        game.time += STEP;
        game.glory_step(on);
        let lands = self.show(game, on);
        // From here on, what changes about a foe was done by this delver.
        let before: Vec<Before> = game.foes.iter().map(|f| Before { id: f.id, life: f.life, stance: f.stance, burn: f.burn, chill: f.chill, bleed: f.bleed, toll: f.toll, slow: f.slow, shove: f.shove, loot: f.loot, cracked: f.cracked, fence: f.fence, awake: f.awake(), state: f.state }).collect();
        let from = game.fx.len();
        if game.dying.is_some() {
            game.body.pace = Vec2::ZERO;
        } else if let Some(down) = game.down {
            game.body.pace = Vec2::ZERO;
            game.down = Some(Down { t: down.t + STEP, ..down });
        } else {
            game.trade_step();
            game.one(input);
            for land in lands {
                let Some(i) = game.foes.iter().position(|f| f.id == land.foe) else { continue };
                let foe = &game.foes[i];
                // One's own blow has already knocked it off its feet.
                let broken = matches!(foe.state, State::Reel { .. } | State::Flinch { .. } | State::Dead { .. });
                let moves = foe.kind.moves(foe.part);
                let mv = moves[usize::from(land.mv) % moves.len()];
                let blow = usize::from(land.blow).min(mv.then.len());
                let omen = if blow == 0 { mv.omen } else { mv.then[blow - 1].0 };
                let sweeps = matches!(omen, crate::data::foes::Omen::Ring | crate::data::foes::Omen::Triangle);
                if !broken && omen != crate::data::foes::Omen::Dart && (sweeps || foe.whom == game.me) {
                    game.foe_reaches(i, mv, blow);
                }
            }
        }
        game.shots_step(on);
        game.fields_step(on);
        game.perils_step(on);
        if game.body.life <= 0.0 && game.down.is_none() && game.dying.is_none() {
            game.go_down();
            game.wants.push(Want::Fell);
        }
        self.reckon(game, &before);
        // What others would see or hear of it.
        let at = game.body.at;
        let heard: Vec<Fx> = game.fx[from.min(game.fx.len())..].iter().filter_map(|fx| match fx {
            Fx::Sound(Snd::Kill | Snd::Urn | Snd::Secret | Snd::Snare | Snd::Door | Snd::Bell, _) => None,
            Fx::Sound(sound, None) if super::party::overheard(*sound) => Some(Fx::Sound(*sound, Some(at))),
            Fx::Enter | Fx::Changed | Fx::Saved => None,
            fx => fx.is_shared().then(|| fx.of_another()),
        }).collect();
        if !heard.is_empty() {
            game.wants.push(Want::Fx(heard));
        }
        self.speak(game, input.act_held);
    }

    /// Stands the foes and the others as they were at the moment that is being shown. Says
    /// which blows come down in it.
    fn show(&mut self, game: &mut Game, on: f32) -> Vec<Land> {
        let play = self.clock.play;
        while self.snaps.len() > 1 && (self.snaps[1].at <= play || self.snaps[0].visit != self.visit) {
            self.snaps.pop_front();
        }
        for o in &mut self.owed {
            o.age += STEP;
        }
        let Some(a) = self.snaps.front().filter(|s| s.visit == self.visit) else { return Vec::new() };
        let b = self.snaps.get(1).filter(|s| s.visit == self.visit);
        let k = b.map_or(0.0, |b| ((play - a.at) / (b.at - a.at)).clamp(0.0, 1.0) as f32);
        let since = (play - a.at).max(0.0) as f32;
        (game.lord, game.keys, game.dying) = (a.lord, a.keys, a.dying);
        game.hear_strange(a.odd, a.felled);
        if let Some(down) = &mut game.down {
            down.lift = a.lift;
        }

        for o in &mut self.owed {
            if let Some(known) = &mut o.known {
                *known += on;
            } else if o.seq <= a.heard {
                o.known = Some(0.0);
            }
        }
        self.owed.retain(|o| o.known.is_none_or(|k| k < 1.2) && o.age < 5.0);

        let level = game.level();
        let mut old = std::mem::take(&mut game.foes);
        for s in &a.foes {
            let mut foe = match old.iter().position(|f| f.id == s.id) {
                Some(i) => old.swap_remove(i),
                None => {
                    let mut foe = Foe::new(s.id, s.kind, large(s.at), 0.0, level);
                    foe.life = s.life;
                    foe
                }
            };
            let next = b.and_then(|b| b.foes.iter().find(|n| n.id == s.id));
            let (from, yaw) = (large(s.at), f32::from(s.yaw) / 10_000.0);
            let (mut at, mut turned) = (from, yaw);
            if let Some(n) = next {
                let (to, toward) = (large(n.at), f32::from(n.yaw) / 10_000.0);
                // It went under and came up elsewhere: that is not walked.
                at = if from.distance(to) > 1.5 && matches!(s.state, 7 | 10) { if k < 1.0 { from } else { to } } else { from.lerp(to, k) };
                turned = yaw + super::map::turn(yaw, toward) * k;
            }
            let was = foe.at;
            let share = |s: u8| f32::from(s) / 255.0 * foe.sturdy();
            let (mut life, mut stance, mut state) = (s.life, share(s.stance), s.state(since));
            let (mut bleed, mut burn, mut chill) = (f32::from(u8::from(s.mark(7))), f32::from(u8::from(s.mark(5))), if s.mark(9) { 1.5 } else { f32::from(u8::from(s.mark(6))) * 0.8 });
            for o in self.owed.iter().filter(|o| o.dealt.id == s.id) {
                let d = &o.dealt;
                // The shove slides out here at once, and is let go of as the host's own comes through.
                let slid = |t: f32| 0.5 * (1.0 - (-6.0 * t).exp());
                at += d.shove * (slid(o.age) - o.known.map_or(0.0, slid));
                if o.known.is_some() {
                    continue;
                }
                life -= d.life;
                stance -= d.stance;
                burn += d.burn;
                chill += d.chill;
                bleed += d.bleed;
                match d.state {
                    _ if d.ended.is_some() && !s.kind.is_lord() => state = State::Dead { t: o.age },
                    2 => state = State::Reel { t: (1.9 - o.age).max(0.1) },
                    3 => state = State::Rest { t: (1.15 - o.age).max(0.1) },
                    1 if !matches!(state, State::Reel { .. } | State::Wind { .. } | State::Dead { .. }) => state = State::Flinch { t: (0.3 - o.age).max(0.05) },
                    _ if d.woke && matches!(state, State::Idle) => state = State::Hunt,
                    _ => {}
                }
            }
            // Someone else hit it.
            if life < foe.life - 0.5 && !self.owed.iter().any(|o| o.dealt.id == s.id && o.age < 0.1) {
                foe.struck = 0.0;
            } else {
                foe.struck += STEP;
            }
            (foe.at, foe.yaw) = (at, turned);
            foe.pace = if on > 0.0 { (at - was) / on } else { foe.pace };
            if foe.pace.length() > 25.0 {
                foe.pace = Vec2::ZERO;
            }
            (foe.life, foe.max, foe.stance, foe.state) = (life.max(if matches!(state, State::Dead { .. }) { 0.0 } else { 1.0 }), s.max, stance.max(0.0), state);
            (foe.cracked, foe.stone, foe.hidden, foe.risen, foe.small, foe.great, foe.tame, foe.ally) = (s.mark(0), s.mark(1), s.mark(2), s.mark(3), s.mark(4), s.mark(12), s.mark(13), s.mark(14));
            (foe.burn, foe.chill, foe.bleed, foe.toll, foe.loot) = (burn, chill, bleed, f32::from(u8::from(s.mark(11))), u32::from(s.mark(8)));
            foe.slow = if s.mark(10) { (0.5, 1.0) } else { (1.0, 0.0) };
            foe.fence -= STEP;
            (foe.part, foe.next, foe.whom, foe.shove, foe.ended) = (s.part.into(), s.next.into(), s.whom, Vec2::ZERO, None);
            game.foes.push(foe);
        }

        for (id, shown) in &a.others {
            let next = b.and_then(|b| b.others.iter().find(|(who, _)| who == id));
            let shown = next.map_or(*shown, |(_, n)| Shown::between(shown, n, k));
            if let Some(o) = game.others.iter_mut().find(|o| o.id == *id) {
                shown.onto(&mut o.body);
                o.down = shown.down;
                (o.save.lamp, o.save.oil) = (shown.lit, if shown.lit { 1.0 } else { 0.0 });
            }
        }

        // The same landing is told of many times over; it is felt once.
        let mut lands = Vec::new();
        for s in self.snaps.iter().filter(|s| s.visit == self.visit) {
            for land in &s.lands {
                if land.at <= play && !self.landed.contains(land) {
                    self.landed.push(*land);
                    if play - land.at < 0.2 {
                        lands.push(*land);
                    }
                }
            }
        }
        self.landed.retain(|l| play - l.at < 3.0);
        lands
    }

    /// Finds out what the step did to each foe, and owes it.
    fn reckon(&mut self, game: &mut Game, before: &[Before]) {
        let mut all = Vec::new();
        for f in &game.foes {
            let Some(b) = before.iter().find(|b| b.id == f.id) else { continue };
            let changed = std::mem::discriminant(&b.state) != std::mem::discriminant(&f.state);
            let d = Dealt {
                id: f.id, life: b.life - f.life, stance: b.stance - f.stance, burn: f.burn - b.burn, chill: f.chill - b.chill, bleed: f.bleed - b.bleed, toll: f.toll - b.toll, slow: (f.slow != b.slow).then_some(f.slow),
                shove: f.shove - b.shove, loot: if f.loot != b.loot { f.loot } else { 0 }, cracked: f.cracked && !b.cracked, fence: f.fence > b.fence + 1.0, woke: !b.awake && f.awake(), lost: b.awake && !f.awake(), ended: f.ended,
                state: match f.state {
                    State::Flinch { .. } if changed || f.struck == 0.0 => 1,
                    State::Reel { .. } if changed => 2,
                    State::Rest { .. } if changed => 3,
                    _ => 0,
                },
            };
            if d != (Dealt { id: f.id, ..Dealt::default() }) {
                all.push(d);
            }
        }
        if !all.is_empty() {
            self.seq += 1;
            self.owed.extend(all.iter().map(|d| Owed { seq: self.seq, dealt: *d, age: 0.0, known: None }));
            game.wants.push(Want::Dealt(self.seq, all));
        }
        for s in &game.shots {
            if !s.theirs && s.whose == game.me && !self.shots.contains(&s.id) {
                self.shots.push(s.id);
                game.wants.push(Want::Shot(*s));
            }
        }
        let gone: Vec<u32> = self.shots.iter().filter(|id| !game.shots.iter().any(|s| s.id == **id)).copied().collect();
        self.shots.retain(|id| !gone.contains(id));
        game.wants.extend(gone.into_iter().map(Want::Gone));
        for i in 0..game.fields.len() {
            if game.fields[i].id == 0 {
                game.fields[i].id = game.id();
                game.wants.push(Want::Field(game.fields[i]));
            }
        }
    }

    fn speak(&mut self, game: &mut Game, act_held: bool) {
        let shown = Shown::of(&game.body, &game.save, game.down);
        // Their things, when they have changed and stayed so a moment, or are needed now.
        let needs = game.wants.iter().any(|w| matches!(w, Want::Act(_) | Want::Pick { .. } | Want::Home | Want::Trade(_) | Want::Portal));
        if needs || self.step - self.sent_for > 30 {
            self.sent_for = self.step;
            let old = self.sent.as_ref();
            let mut new = game.save.clone();
            // These run down by themselves; now and then is often enough.
            if let Some(old) = old {
                (new.played, new.life, new.spirit) = (old.played, old.life, old.spirit);
                if (new.oil - old.oil).abs() < 0.04 && !needs {
                    new.oil = old.oil;
                }
            }
            if old != Some(&new) {
                self.sent = Some(new.clone());
                self.out.push((Up::Save(Box::new(new)), false));
            }
        }
        if !game.wants.is_empty() {
            self.out.push((Up::Want(self.visit, shown, std::mem::take(&mut game.wants)), false));
        }
        if self.step.is_multiple_of(EVERY) {
            self.out.push((Up::Me(Me { step: self.step, placed: self.placed, act_held, shown }), true));
        }
    }

    fn happens(&mut self, game: &mut Game, what: Happen, late: f32) {
        match what {
            Happen::Floor { visit, placed, floor, seen, at, yaw, life, spirit } => {
                (self.visit, self.placed, self.ready) = (visit, placed, true);
                self.owed.clear();
                game.perils.clear();
                self.shots.clear();
                self.landed.clear();
                // What lay about for them where they were is there when they come back.
                let place = |f: &super::map::Floor| (f.number, f.w, f.h, f.start.to_array().map(f32::to_bits));
                if game.vigil.is_some() {
                    // There is no coming back for it.
                    game.gather_up();
                }
                let lay = std::mem::take(&mut game.drops);
                if !game.in_town() {
                    self.lay = Some((place(&game.floor), lay));
                }
                game.floor = *floor;
                let found = self.lay.take_if(|(at, _)| *at == place(&game.floor)).map(|(_, all)| all).unwrap_or_default();
                (game.shots, game.fields, game.drops, game.foes) = (Vec::new(), Vec::new(), found, Vec::new());
                (game.keys, game.lord, game.crawl, game.hitstop, game.friend, game.dying, game.down, game.call) = (0, None, 0.0, 0.0, None, None, None, None);
                game.drafts.clear();
                game.seen = vec![false; game.floor.tiles.len()];
                unpack(&mut game.seen, &seen);
                game.pages.retain(|p| matches!(p.page, Page::Say { .. }));
                let art = game.body.art;
                game.body = Body::new(&game.save, &game.sum, at, yaw);
                game.body.art = art;
                (game.body.life, game.body.spirit) = ((game.body.max_life * life).max(1.0), game.body.max_spirit * spirit);
                game.flow_from = IVec2::MIN;
                game.walk_flow();
                if game.in_town() {
                    game.restock();
                } else if game.vigil.is_some() {
                    game.arrive();
                }
                game.fx.push(Fx::Enter);
                game.fx.push(Fx::Saved);
            }
            Happen::Vigil(watch) => {
                if let Some(vigil) = &mut game.vigil {
                    vigil.watch = watch;
                }
            }
            Happen::Ways(ways) => game.ways = ways,
            Happen::Dread(stand) => game.dread.stand = stand,
            Happen::Flags(flags) => game.flags = flags,
            Happen::Glory(glory) => game.glory = glory,
            Happen::Fresh(save) => {
                game.save = *save;
                game.drops.clear();
                (game.body.art, self.sent) = (0.0, None);
                game.tally();
            }
            Happen::Place { placed, at } => {
                self.placed = placed;
                (game.body.at, game.flow_from) = (at, IVec2::MIN);
            }
            Happen::Tile(cell, tile) => {
                if game.floor.tile(cell) != tile {
                    game.floor.set(cell, tile);
                    game.flow_from = IVec2::MIN;
                    game.fx.push(Fx::Changed);
                }
            }
            Happen::Prop(i, p) => {
                if game.floor.props.get(i).is_some_and(|old| *old != p) {
                    game.floor.props[i] = p;
                    game.fx.push(Fx::Changed);
                }
            }
            Happen::Props(all) => {
                game.floor.props = all;
                game.fx.push(Fx::Changed);
            }
            Happen::Seen(bits) => unpack(&mut game.seen, &bits),
            Happen::Shot(mut shot) => {
                shot.at += shot.way * late;
                shot.high += shot.rise * late;
                shot.left -= late;
                game.shots.push(shot);
            }
            Happen::Gone(id) => game.shots.retain(|s| s.id != id),
            Happen::Field(field) => game.fields.push(field),
            Happen::Peril(mut peril) => {
                peril.t += late;
                game.perils.push(peril);
            }
            Happen::Calm => game.perils.clear(),
            Happen::Drop(drop) => game.drops.push(drop),
            Happen::Fx(all) => game.fx.extend(all),
            Happen::Page(page) => game.open(page),
            Happen::Gift(gift) => take_gift(game, &gift),
            Happen::Tale(mut tale) => {
                let stale = (game.save.nights, game.save.seed) != (tale.nights, tale.seed);
                let slept = tale.nights > game.save.nights && tale.falls == game.save.falls;
                // How many they ever carried is their own to say.
                tale.most_boons = tale.most_boons.max(game.save.most_boons);
                game.save.trade_tale(&mut tale);
                game.shed_boons();
                if stale {
                    if slept {
                        game.save.stocked = 0;
                    }
                    game.restock();
                    game.pages.retain(|p| !matches!(p.page, Page::Shop { .. }));
                }
            }
            Happen::Look(id, None) => {
                self.looks.retain(|(who, _)| *who != id);
                game.others.retain(|o| o.id != id);
            }
            Happen::Look(id, Some(look)) => {
                let save = look.save();
                let sum = save.sum();
                self.looks.retain(|(who, _)| *who != id);
                self.looks.push((id, look));
                if let Some(o) = game.others.iter_mut().find(|o| o.id == id) {
                    (o.save, o.sum) = (save, sum);
                } else {
                    let mut soul = Soul::stranger(id, save, sum, game.body.at);
                    // Until they are told of, they are not here.
                    (soul.body.at, soul.far) = (Vec2::splat(-90.0), true);
                    game.others.push(soul);
                }
            }
            Happen::Up(share) => {
                if game.down.is_some() {
                    game.get_up(share);
                }
            }
            Happen::Call(call) => game.call = call,
            Happen::Trades(trades) => game.trades = trades,
            Happen::Left(left) => game.floor.left = left,
            Happen::Kept(floor) => game.kept = floor,
            Happen::Settled(ids, gold) => game.part_with(&ids, gold),
        }
    }
}

/// More than this do not fall in one telling.
const MOST_AT_ONCE: u32 = 1000;

fn take_gift(game: &mut Game, g: &Gift) {
    let s = &mut game.save;
    let add = |n: u32, more: i64| i64::from(n).saturating_add(more).clamp(0, u32::MAX.into()) as u32;
    (s.level, s.points, s.gold) = (add(s.level, g.level).max(1), add(s.points, g.points), add(s.gold, g.gold));
    s.lesson = add(s.lesson, g.lesson);
    s.given += g.given;
    if let Some(oil) = g.oil {
        s.oil = oil;
    }
    if let Some(lamp) = g.lamp {
        s.lamp = lamp;
    }
    if let Some(wind) = g.second_wind {
        s.second_wind = wind;
    }
    for (i, n) in &g.uses {
        if let Some(have) = s.uses.get_mut(usize::from(*i)) {
            *have = (i16::from(*have) + n).clamp(0, 99) as u8;
        }
    }
    for spell in &g.spells {
        if !s.spells.contains(spell) {
            s.spells.push(*spell);
            if s.ready.len() < super::save::SPELLS_READY {
                s.ready.push(*spell);
            }
        }
    }
    for (what, tier, traits, named, plus) in &g.things {
        let id = s.gain(*what, *tier, traits.clone(), *named);
        if let Some(t) = s.pack.iter_mut().find(|t| t.id == id) {
            t.plus = *plus;
        }
    }
    for deed in &g.deeds {
        if !s.deeds.contains(deed) {
            s.deeds.push(*deed);
        }
    }
    for vow in &g.vows {
        if !s.vows.contains(vow) {
            s.vows.push(*vow);
        }
    }
    for (kind, n) in &g.felled {
        for _ in 0..(*n).min(MOST_AT_ONCE) {
            s.fell(*kind);
        }
    }
    if g.level != 0 || g.given != 0 {
        game.tally();
    }
    let b = &mut game.body;
    if game.down.is_none() {
        let least = if b.life > 0.0 && g.life > 0.0 { 1.0 } else { 0.0 };
        b.life = (b.life + g.life).clamp(least, b.max_life);
    }
    b.spirit = (b.spirit + g.spirit).clamp(0.0, b.max_spirit);
    b.pace += g.pace;
    if let Some(lock) = g.lock {
        b.lock = lock;
    }
}
