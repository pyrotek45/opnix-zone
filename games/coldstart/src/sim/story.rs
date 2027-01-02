//! What there is to go out for: errands from the board, tips from strangers, and the long way after
//! somebody called Marrow.

use super::{
    body::xz,
    build::Sort as House,
    foe::{Foe, Side},
    game::{Game, News, Tell, Who},
    loot::{Loot, thing},
    pastime::Deed,
    world::{CHUNK, Land, REGION, World, chunk_of, chunk_seed, level_at, middle_of},
};
use crate::data::{
    cues::Cue,
    foes::{Kind, who_walks},
    lore::{BY_THE_FIRE, CALLS_AT, CHAPTERS, ENDS, Goes, Ground, Scene},
    names,
    stuff::{Heap, KINDS, Rare, Stuff, heap},
};
use glam::{IVec2, Vec3};
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Parts of a metre in which a place is told.
const FINE: f32 = 32.0;
/// How many can be kept in mind.
pub const MOST_QUESTS: usize = 6;
/// Of how many it is known what was brought, for whoever comes with the same a moment later.
const BROUGHT_MOST: usize = 12;

/// What one comes down to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    /// Go there and find somebody.
    Find,
    /// Get to the top of it.
    Climb,
    Slay(Kind),
    /// Clear a house of so many of them.
    Nest(u8),
    /// Bring so much of something to any board.
    Fetch(Heap),
    /// Take something there.
    Deliver,
    /// Stand by it for so many seconds, whoever comes.
    Hold(u8),
    /// So many things, one after another: where the next one lies is where it is.
    Gather(u8),
    /// Do so much of something, wherever one likes: a job that a board has again as soon as it is done.
    Job(Deed, u8),
}

/// Which of the errands somebody wants to have before their eyes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Follows {
    /// None was chosen: the story, and without one whatever was taken first.
    #[default]
    AsItComes,
    /// This one, by its number.
    Quest(u32),
    /// One that was asked for and has no number yet: where it is, and what.
    Asked(Vec3, Errand),
}

/// How many a board has at a time, and how many it thinks of to get that many.
const ON_A_BOARD: usize = 4;
const ASKED_FOR: usize = 14;
/// How much more an errand pays than the way there and the trouble would.
const ERRANDS_PAY: f32 = 2.6;
/// Tokens nobody from a board pays less than.
const LEAST_PAID: f32 = 70.0;
/// Under which number it is written down how many errands were done today; how much more each after the first pays, for
/// how many of them; and every how manieth pays with a gun.
const ROW: u8 = u8::MAX;
const ROW_MORE: f32 = 0.15;
const ROW_MOST: u8 = 6;
const ROW_ARMS: u8 = 3;

/// What is told of a chapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Beat {
    /// What it is about.
    Begins,
    /// MARROW calls: which of the calls it is.
    Calls(u8),
    /// It is done, there: and this is what was found.
    Found([i32; 3]),
    /// All of it is done.
    Ends,
    /// What is heard at the so-many-th thing that was gathered, or when more of them come.
    Bit(u8),
}

/// The chapter count of whoever has walked the whole way, and of whoever has seen the morning as well.
pub const WALKED: u8 = CHAPTERS.len() as u8;
pub const TOLD: u8 = WALKED + 1;
/// Raised whenever chapters are put between others: a world from before finds its place again in the new ones.
pub const TELLING: u8 = 1;
/// Which chapter each of the seven there were at first is now, and then the end of it, and the morning.
const WERE: [u8; 9] = [0, 1, 2, 3, 6, 13, 16, WALKED, TOLD];
/// Where MARROW sits from then on, by the great fire.
pub const BY_THE_HEARTH: Vec3 = Vec3::new(35.4, 0.0, 34.6);
/// Metres to MARROW from which they speak, and seconds between two things they say.
const HEARS_MARROW: f32 = 9.0;
const MARROW_SPEAKS: u64 = 60 * 26;

/// Something to be done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quest {
    pub id: u32,
    pub what: Errand,
    pub name: String,
    pub about: String,
    pub at: Vec3,
    /// Tokens, and how good the thing is that comes with them.
    pub pays: u16,
    pub least: Rare,
    pub left: u8,
    /// Whoever it is about has been met.
    pub met: bool,
    pub chapter: Option<u8>,
}

impl Quest {
    /// What comes with the tokens, in words: from EPIC on it is a gun.
    pub fn gives(&self) -> String { if self.least >= Rare::Great { format!("AND A GUN: {}", self.least.name()) } else { format!("AND SOMETHING {}", self.least.name()) } }
}

impl Errand {
    /// Under which number it is written down that a place has asked for this today. Those of the
    /// [sports](super::pastime::Sport) are all below [`ASKED`].
    pub(super) fn mark(self) -> u8 {
        const OTHERS: u8 = ASKED + KINDS as u8;
        match self { Self::Fetch(h) => ASKED + h.what as u8, Self::Find => OTHERS, Self::Climb => OTHERS + 1, Self::Slay(_) => OTHERS + 2, Self::Nest(_) => OTHERS + 3, Self::Deliver => OTHERS + 4, Self::Hold(_) => OTHERS + 5, Self::Job(d, _) => OTHERS + 7 + d as u8, Self::Gather(_) => OTHERS + 6 }
    }
}
/// The first of the numbers for errands.
const ASKED: u8 = 100;

impl Quest {
    /// How much of it is done, and of how much, where there is something to count.
    pub fn progress(&self) -> Option<(u8, u8)> {
        match self.what { Errand::Nest(n) | Errand::Gather(n) | Errand::Hold(n) | Errand::Job(_, n) => Some((n.saturating_sub(self.left), n)), _ => None }
    }
    /// How one goes about it, in a sentence.
    pub fn how(&self) -> &'static str {
        match self.what {
            Errand::Find => "GO TO THE MARK. IT IS DONE AS SOON AS YOU ARE THERE.",
            Errand::Climb => "CLEAR EACH FLOOR, AND THE STAIRS TO THE NEXT LET YOU UP. IT IS DONE ON THE ROOF.",
            Errand::Slay(_) => "GO TO THE MARK. IT WAITS THERE. WHAT IT PAYS LIES WHERE IT FALLS.",
            Errand::Nest(_) => "CLEAR THE PLACE AT THE MARK. WHOEVER HIDES COMES LOOKING FOR YOU AFTER A WHILE.",
            Errand::Fetch(_) => "HAND IT OVER AT ANY BOARD. WHAT YOU CARRY COUNTS.",
            Errand::Deliver => "TAKE IT TO THE MARK. NOTHING HAS TO BE CARRIED IN THE HAND.",
            Errand::Hold(_) => "BUILD FIRST, THEN STEP UP TO IT, AND STAY CLOSE UNTIL THE TIME IS UP.",
            Errand::Gather(_) => "PICK UP WHAT IS AT THE MARK. IT MOVES ON TO THE NEXT ONE.",
            Errand::Job(..) => "DO IT WHEREVER YOU LIKE. ALL OF YOU COUNT, AND IT PAYS AT ONCE.",
        }
    }
    /// One line on what is left to be done.
    pub fn line(&self) -> String {
        match self.what {
            Errand::Job(d, n) => format!("{}: {} OF {n}", d.words(u16::from(n)), n.saturating_sub(self.left)),
            Errand::Find => "GO THERE".into(),
            Errand::Climb => "CLIMB TO THE ROOF".into(),
            Errand::Slay(k) => format!("PUT DOWN {}", k.facts().name),
            Errand::Nest(_) => format!("{} LEFT IN THERE", self.left),
            Errand::Fetch(h) => format!("BRING {} {} TO A BOARD", h.many, h.what.name()),
            Errand::Deliver => "TAKE IT THERE".into(),
            Errand::Hold(n) if self.left >= n => "STEP UP TO IT TO BEGIN. BUILD FIRST.".into(),
            Errand::Hold(_) => format!("HOLD IT: {} SECONDS", self.left),
            Errand::Gather(n) => format!("FOUND {} OF {n}. ON TO THE NEXT", n.saturating_sub(self.left)),
        }
    }
}

/// The nearest place of a kind, about so far from another.
fn seek(w: &World, rng: &mut Rng, from: Vec3, away: f32, fits: impl Fn(Land) -> bool) -> IVec2 {
    let turn = rng.range(0.0, TAU);
    for ring in 0..14 {
        for i in 0..12 {
            let a = turn + i as f32 * TAU / 12.0;
            let r = away + ring as f32 * CHUNK * 1.5 * if ring % 2 == 0 { 1.0 } else { -0.5 };
            let c = chunk_of(from + Vec3::new(a.cos(), 0.0, a.sin()) * r);
            if fits(w.land(c)) { return c }
        }
    }
    chunk_of(from + Vec3::X * away)
}

/// Radians the long story goes round Kindling from one chapter to the next, how far from it the first of them is, and how
/// much farther each one is than the last (m). MARROW walked south, and then round and round, always farther out.
const ROUND: f32 = 0.55;
const FIRST: f32 = 900.0;
const WIDER: f32 = 265.0;
/// Metres there are at least from one chapter to the next, and how often it is looked for farther out to have that.
const A_JOURNEY: f32 = 700.0;
const LOOKS_AGAIN: u32 = 12;
/// What is told goes round this.
const KINDLING: Vec3 = Vec3::new(CHUNK / 2.0, 0.0, CHUNK / 2.0);
/// Where on the spiral a chapter is, and anything between two of them: so many radians from the south, and so far out.
fn winds(n: f32) -> (f32, f32) { (n * ROUND, FIRST + n * WIDER) }
/// The same as a place. Before the first one it comes from home.
pub fn on_spiral(n: f32) -> Vec3 {
    let (a, r) = winds(n.max(0.0));
    KINDLING + Vec3::new(a.sin(), 0.0, a.cos()) * r * (n + 1.0).clamp(0.0, 1.0)
}
/// Which way MARROW's lamp on the first tower looks from there: to where the one who counts walks.
pub fn lamp_looks(g: &Game, at: Vec3) -> f32 {
    let to = g.quests.iter().find(|q| q.chapter == Some(LAMP_AT + 1)).map_or(on_spiral(f32::from(LAMP_AT + 1)), |q| q.at) - at;
    to.x.atan2(to.z)
}
/// The chapter at whose end that lamp stands.
const LAMP_AT: u8 = 1;
/// Metres from the chapter before to this one.
pub fn leg(n: usize) -> f32 { on_spiral(n as f32).distance(on_spiral(n as f32 - 1.0)) }

/// The nearest place of a kind that lies on: at least so far from there, that way or a little to either side.
fn onward(from: Vec3, turn: f32, wide: f32, away: f32, mut fits: impl FnMut(IVec2) -> bool) -> Option<IVec2> {
    /// In how many steps to either side, and how much further it is looked for (chunks).
    const STEPS: i32 = 12;
    const RINGS: i32 = 46;
    for ring in 0..RINGS {
        let r = away + ring as f32 * CHUNK;
        // The straightest way first.
        for i in (0..=STEPS).flat_map(|i| [i, -i]) {
            let a = turn + i as f32 / STEPS as f32 * wide;
            let c = chunk_of(from + Vec3::new(a.sin(), 0.0, a.cos()) * r);
            if fits(c) { return Some(c) }
        }
    }
    None
}

/// Somebody stands by something until it is done.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stand {
    quest: u32,
    left: f32,
    /// Seconds until more of them come, and how often they have.
    next: f32,
    waves: u8,
    /// Seconds nobody has been there.
    alone: f32,
}
/// Seconds something is held for somebody from the board, and how many things lie strewn along a road.
const HOLDS_FOR: u8 = 60;
const STREWN: u8 = 3;
/// From so near it begins (m), so near one has to stay, and seconds after which it has to be begun again.
const STEPS_UP: f32 = 1.7;
const STAYS: f32 = 17.0;
const GIVEN_UP: f32 = 12.0;
/// Seconds between the first and the second time they come, and by how much that gets shorter each time, down to this.
const WAVES: (f32, f32, f32) = (15.0, 0.9, 9.0);
/// How many come the first time with nobody but one there, and at the most.
const WAVE: (usize, usize) = (3, 10);
/// From so far off they come (m).
const WAVE_FROM: (f32, f32) = (24.0, 46.0);
/// A thing that is gathered is taken from so near (m), and the next lies so far on.
const GATHERS: f32 = 2.6;
const NEXT_ONE: f32 = 190.0;
/// How often in a second errands are looked after, and the seconds without one of them falling after which the rest come looking.
const LOOKED_AFTER: u64 = 15;
const COMES_LOOKING: f32 = 35.0;
/// Metres to which somebody by the road sends one, how much more they pay than a board, and how many places they think of.
const ROADSIDE: (f32, f32) = (80.0, 220.0);
const ROADSIDE_PAYS: f32 = 1.5;
const ASKS_AGAIN: usize = 12;
/// Metres from the place at which somebody is there, and from which whoever belongs to it has strayed.
const IS_THERE: f32 = 45.0;
const STRAYED: f32 = 60.0;

impl Game {
    /// What there is to do that a board or a radio knows of today, without those taken already.
    pub fn offers(&mut self, at: Vec3) -> Vec<Quest> {
        let c = chunk_of(at);
        let mut rng = Rng::new(chunk_seed(self.places.world.seed ^ u64::from(self.day()) << 8, c));
        // Where one is taken, the next one comes up: a board is never done with.
        let mut all: Vec<Quest> = Vec::new();
        for _ in 0..ASKED_FOR {
            if all.len() >= ON_A_BOARD { break }
            if let Some(q) = self.errand(&mut rng, at) && self.did_today(q.at, q.what.mark()) == 0 && !all.iter().any(|o| o.at == q.at && o.what.mark() == q.what.mark()) { all.push(q) }
        }
        all
    }

    pub fn offer_near(&mut self, at: Vec3) -> Option<Quest> {
        // Nobody is told of a thing they have no room for.
        if self.quests.len() >= MOST_QUESTS { return None }
        let mut rng = self.rng.fork();
        self.errand(&mut rng, at)
    }

    fn errand(&mut self, rng: &mut Rng, from: Vec3) -> Option<Quest> {
        let away = rng.range(180.0, 520.0);
        let who = names::someone(rng);
        let sort = rng.below(11);
        if sort > 7 { return Some(self.a_job(rng)) }
        self.errand_of(rng, from, away, &who, sort)
    }

    /// What somebody by the road asks for to one's face: close by, and better paid than what hangs on a board.
    pub(super) fn asked_by_the_road(&mut self, turn: crate::data::happenings::Turn, from: Vec3) -> Option<Quest> {
        if self.quests.len() >= MOST_QUESTS { return None }
        use crate::data::happenings::Turn;
        let sort = match turn { Turn::Vermin => 3, Turn::Strewn => 7, Turn::Guard => 6, Turn::Carries => 5, _ => return None };
        let mut rng = self.rng.fork();
        for _ in 0..ASKS_AGAIN {
            let away = rng.range(ROADSIDE.0, ROADSIDE.1);
            let who = names::someone(&mut rng);
            let Some(mut q) = self.errand_of(&mut rng, from, away, &who, sort) else { continue };
            if self.quests.iter().any(|o| o.at == q.at) { continue }
            q.pays = (f32::from(q.pays) * ROADSIDE_PAYS) as u16;
            return Some(q);
        }
        None
    }

    fn errand_of(&mut self, rng: &mut Rng, from: Vec3, away: f32, who: &str, sort: usize) -> Option<Quest> {
        let w = self.places.world;
        let urban = |l: Land| matches!(l, Land::City | Land::Homes);
        let c = match sort {
            0 | 6 | 7 => seek(&w, rng, from, away, |l| matches!(l, Land::Woods | Land::Farms | Land::Hills | Land::Marsh)),
            1 => seek(&w, rng, from, away, |l| l == Land::City),
            2 => seek(&w, rng, from, away, |l| !matches!(l, Land::Kindling | Land::Settlement)),
            5 => {
                let r = chunk_of(from).div_euclid(IVec2::splat(REGION));
                let all: Vec<IVec2> = (-1..=1).flat_map(|x| (-1..=1).map(move |z| r + IVec2::new(x, z))).map(|r| w.settlement(r)).filter(|c| w.land(*c) == Land::Settlement && middle_of(*c).distance(xz(from)) > 120.0).collect();
                *rng.pick(&all)?
            }
            _ => seek(&w, rng, from, away, urban),
        };
        let chunk = self.places.chunk(c);
        let mid = middle_of(c);
        let ground = Vec3::new(mid.x, chunk.height(mid.x, mid.y), mid.y);
        let level = level_at(mid).max(1);
        let lair = rng.pick(&chunk.lairs).copied().unwrap_or(ground);
        let open = rng.pick(&chunk.open).copied().unwrap_or(ground);
        let (what, name, about, at) = match sort {
            1 if chunk.throne.is_some() => {
                let t = chunk.throne?;
                let house = chunk.home(t).map_or("THE TOWER", |h| h.1.name.as_str());
                (Errand::Climb, format!("A LIGHT ON {house}"), format!("{who} SEES IT EVERY NIGHT. SOMEBODY SHOULD GO UP AND LOOK. ON THE STAIRS THEY SAY THE GOOD THINGS ARE ON THE ROOF."), t)
            }
            2 => {
                let kinds: Vec<Kind> = [Kind::Warden, Kind::Hauler, Kind::Lamphead, Kind::Strider, Kind::Usher, Kind::Boiler].into_iter().filter(|k| k.facts().from_level <= level + 1).collect();
                let kind = *rng.pick(&kinds).unwrap_or(&Kind::Usher);
                (Errand::Slay(kind), format!("THE {} OF {}", kind.facts().name.trim_start_matches("THE "), names::place(rng)), format!("IT TOOK {who}'S CART, AND THEN IT TOOK {who}'S LEG. {}", kind.facts().about), open)
            }
            3 => {
                let many = 5 + level.min(9) / 2;
                (Errand::Nest(many), format!("NOISES IN {who}'S OLD HOUSE"), format!("{who} WOULD LIKE TO GO HOME. SOMETHING ELSE LIVES THERE NOW. ABOUT {many} OF THEM."), lair)
            }
            4 => {
                let (s, n) = [(Stuff::Parts, 5), (Stuff::Cloth, 12), (Stuff::Shroom, 8), (Stuff::Fuel, 10), (Stuff::Battery, 3), (Stuff::Stew, 2), (Stuff::Wire, 8)][rng.below(7)];
                (Errand::Fetch(heap(s, n)), format!("{who} NEEDS {}", s.name()), format!("{n} OF THEM. DO NOT ASK WHAT FOR."), from)
            }
            5 => (Errand::Deliver, format!("A LETTER FOR {}", chunk.name.clone().unwrap_or_else(|| names::place(rng))), format!("{who} WROTE IT NINE YEARS AGO AND ONLY NOW FOUND A STAMP."), ground),
            6 => (Errand::Hold(HOLDS_FOR), format!("{who}'S GENERATOR"), format!("IT WARMS A WHOLE STREET, AND IT TAKES {HOLDS_FOR} SECONDS TO START. IT IS ALSO VERY LOUD. PUT UP A WALL FIRST."), open),
            7 => (Errand::Gather(STREWN), format!("WHAT FELL OFF {who}'S CART"), format!("{STREWN} BOXES, ALL ALONG THE WAY. {who} ONLY NOTICED AT HOME."), open),
            _ => (Errand::Find, format!("{who} NEVER CAME BACK"), format!("{who} WENT OUT FOR {} AND SAID IT WOULD TAKE AN HOUR.", ["WOOD", "MUSHROOMS", "A WALK", "THE POST", "HELP"][rng.below(5)]), if sort == 0 { open } else { lair }),
        };
        let far = xz(at - from).length();
        let harder = match what { Errand::Climb => 90.0, Errand::Slay(k) => 14.0 * k.facts().threat + 25.0, Errand::Nest(n) => 8.0 * f32::from(n), Errand::Hold(n) => 1.4 * f32::from(n), Errand::Gather(n) => 22.0 * f32::from(n), Errand::Fetch(h) => f32::from(h.many) * h.what.facts().worth as f32 * 2.0, _ => 25.0 };
        // It has to be worth more than going through cupboards for as long.
        let more = if matches!(what, Errand::Fetch(_)) { 1.6 } else { ERRANDS_PAY };
        let pays = ((far * 0.12 + harder) * (1.0 + 0.10 * f32::from(level)) * more).max(LEAST_PAID) as u16;
        let left = match what { Errand::Nest(n) | Errand::Hold(n) | Errand::Gather(n) => n, _ => 1 };
        let least = match what { Errand::Slay(k) if k.facts().great => Rare::Storied, Errand::Climb | Errand::Slay(_) | Errand::Hold(_) => Rare::Great, Errand::Nest(_) | Errand::Gather(_) | Errand::Deliver => Rare::Fine, _ => Rare::Good };
        Some(Quest { id: 0, what, name, about, at, pays, least, left, met: false, chapter: None })
    }
    /// The errand that is followed: it stands on the screen, and has its mark in the world.
    pub fn followed(&self) -> Option<&Quest> {
        let chosen = match self.follows { Follows::AsItComes => None, Follows::Quest(id) => self.quests.iter().find(|q| q.id == id), Follows::Asked(at, what) => self.quests.iter().find(|q| q.at == at && q.what == what) };
        chosen.or_else(|| self.quests.iter().find(|q| q.chapter.is_some())).or_else(|| self.quests.first())
    }
    /// It is followed from now on. Gives back whether there is such a one.
    pub fn tracks(&mut self, id: u32) -> bool {
        let is = self.quests.iter().any(|q| q.id == id);
        if is { self.follows = Follows::Quest(id) }
        is
    }
    /// An errand is taken, and followed as soon as it is on the list.
    pub fn takes_on(&mut self, quest: Quest) {
        self.follows = Follows::Asked(quest.at, quest.what);
        self.ask(super::game::Ask::Accept { quest });
        self.knows_follow();
    }
    /// What was asked for has its number now.
    pub(super) fn knows_follow(&mut self) {
        if let Follows::Asked(at, what) = self.follows && let Some(q) = self.quests.iter().find(|q| q.at == at && q.what == what) { self.follows = Follows::Quest(q.id) }
    }
    /// How many errands were done today, how much more the next one pays (percent), and whether a gun comes with it.
    pub fn errands_today(&self) -> (u8, u32, bool) {
        let n = self.did_today(Vec3::ZERO, ROW);
        (n, (ROW_MORE * 100.0 * f32::from(n.min(ROW_MOST))).round() as u32, n.saturating_add(1).is_multiple_of(ROW_ARMS))
    }
    /// Something one may do wherever one likes, and again and again.
    fn a_job(&self, rng: &mut Rng) -> Quest {
        let level = f32::from(self.party_level());
        let who = names::someone(rng);
        // What it is, how much of it, what that is worth, and how good the thing is that comes with it.
        let all: [(Deed, u8, f32, Rare, &str, &str); 13] = [
            (Deed::Fell, 12, 130.0, Rare::Fine, "PEST CONTROL", "THEY GOT INTO THE WALLS, THE ATTIC AND THE CHOIR. ANY OF THEM WILL DO."),
            (Deed::Fell, 30, 330.0, Rare::Great, "A PROPER CLEAR-OUT", "MAKE IT SO QUIET THAT ONE CAN HEAR THE KETTLE AGAIN. THE GUN IS MY UNCLE'S. HE WON'T ASK."),
            (Deed::Great, 1, 420.0, Rare::Storied, "SOMETHING ENORMOUS", "IT STEPPED ON THE BAKERY. TWICE. PICK ANY THAT IS TALLER THAN A HOUSE. I KEPT SOMETHING FOR WHOEVER DARES."),
            (Deed::Great, 2, 900.0, Rare::Mythic, "GIANT KILLER", "TWO OF THEM. PEOPLE WILL SAY IT WAS LUCK. TAKE THIS, AND LET THEM TALK."),
            (Deed::Open, 15, 110.0, Rare::Good, "TAKING STOCK", "SEE WHAT IS LEFT IN THE CUPBOARDS. KEEP IT. I ONLY WANT TO KNOW."),
            (Deed::Find, 3, 190.0, Rare::Fine, "HOLES IN THE MAP", "WHOEVER DREW IT STOPPED FOR LUNCH. GO AND LOOK WHAT IS THERE."),
            (Deed::Board, 6, 90.0, Rare::Good, "DRAUGHTY", "PUT BOARDS UP. ANYWHERE. IT WHISTLES, AND IT KNOWS MY NAME."),
            (Deed::Dig, 1, 170.0, Rare::Fine, "WHAT UNCLE BURIED", "HE NEVER SAID WHERE. HE NEVER SAID WHAT. HE SMILED, THOUGH."),
            (Deed::Mast, 1, 320.0, Rare::Great, "HELLO? HELLO?", "WAKE ONE OF THE MASTS. I HAVE A JOKE READY, AND NOBODY TO TELL IT TO."),
            (Deed::Vault, 1, 300.0, Rare::Great, "I FORGOT THE NUMBER", "OPEN A VAULT, ANY VAULT. WHAT IS IN IT IS YOURS, AND SO IS THIS."),
            (Deed::Race, 2, 210.0, Rare::Fine, "FASTER", "TWO MEDALS. I HAVE MONEY ON YOU. IT IS ALL OF MY MONEY."),
            (Deed::Shoot, 2, 180.0, Rare::Fine, "STEADY HANDS", "TWO MEDALS AT A RANGE. GRANDMOTHER IS WATCHING."),
            (Deed::Game, 2, 300.0, Rare::Great, "THE LOUDSPEAKERS ARE LONELY", "PLAY ALONG, TWICE, AND DO IT WELL. OTHERWISE THEY START TO SING."),
        ];
        let (deed, many, worth, least, name, about) = *rng.pick(&all).unwrap_or(&all[0]);
        Quest { id: 0, what: Errand::Job(deed, many), name: name.into(), about: format!("{who}: {about}"), at: Vec3::ZERO, pays: (worth * (1.0 + 0.10 * level)) as u16, least, left: many, met: false, chapter: None }
    }
    /// Somebody did something a job asks for.
    pub(super) fn job_goes_on(&mut self, what: Deed, many: u16) {
        let mut done = Vec::new();
        let mut news = false;
        for q in &mut self.quests { if let Errand::Job(d, _) = q.what && d == what && q.left > 0 { q.left = q.left.saturating_sub(many.min(255) as u8); news = true; if q.left == 0 { done.push(q.id) } } }
        if news && !self.mates.is_empty() { let (q, c) = (self.quests.clone(), self.chapter); self.told.push((None, Tell::Quests(q, c))) }
        for id in done { self.finish(id, self.me) }
    }

    // ---- Marrow ----

    /// A world in which the story was shorter: it goes on from the same place in the longer one.
    pub(super) fn told_anew(&mut self) {
        let now = |n: u8| WERE.get(usize::from(n)).copied();
        if let Some(n) = now(self.chapter) { self.chapter = n }
        for q in &mut self.quests { q.chapter = q.chapter.and_then(now) }
    }

    /// The next chapter, from wherever the last one ended.
    pub fn begin_story(&mut self) {
        let n = usize::from(self.chapter);
        let Some(ch) = CHAPTERS.get(n) else { return };
        let from = self.quests.iter().find(|q| q.chapter.is_some()).map_or(self.hero.at, |q| q.at);
        self.quests.retain(|q| q.chapter.is_none());
        let what = match ch.goal { Goes::Find => Errand::Find, Goes::Climb => Errand::Climb, Goes::Slay(k) => Errand::Slay(k), Goes::Hold(n) => Errand::Hold(n), Goes::Gather(n) => Errand::Gather(n), Goes::Clear(n) => Errand::Nest(n) };
        // Round Kindling, and always farther from it than where one is.
        let (turn, out) = winds(n as f32);
        let out = out.max(xz(from - KINDLING).length() + 150.0);
        // What there are few of is looked for further round, sooner than much further out.
        let wide = match ch.ground { Ground::Tower => 1.7, Ground::Glass => 1.3, _ => 0.45 };
        let open = matches!(what, Errand::Slay(_) | Errand::Gather(_));
        let mut at = self.further_on((KINDLING, turn, wide, out), ch.ground, open);
        // A chapter is a journey, never next door to the last one.
        for more in 1..=LOOKS_AGAIN { if n == 0 || xz(at - from).length() > A_JOURNEY { break } at = self.further_on((KINDLING, turn, wide, out + more as f32 * CHUNK * 1.5), ch.ground, open) }
        let left = match what { Errand::Hold(n) | Errand::Gather(n) | Errand::Nest(n) => n, _ => 1 };
        let id = self.new_id();
        self.quests.insert(0, Quest { id, what, name: ch.title.into(), about: ch.text.into(), at, pays: 200 + 110 * n as u16, least: Rare::spoils(self.rng.unit(), 1.0 + 0.11 * n as f32), left, met: false, chapter: Some(n as u8) });
        self.tell_quests();
        self.tell(Tell::Tale(n as u8, Beat::Begins));
    }

    /// A spot that way from there, and at least so far, on the sort of ground that is asked for; under the open sky if it has to be.
    fn further_on(&mut self, (from, turn, wide, away): (Vec3, f32, f32, f32), ground: Ground, open: bool) -> Vec3 {
        let w = self.places.world;
        if ground == Ground::Tower {
            let places = &mut self.places;
            let mut at = None;
            onward(from, turn, wide, away, |c| { if w.land(c) != Land::City { return false } at = places.chunk(c).throne; at.is_some() });
            if let Some(t) = at { return t }
        }
        // A house is low: what has to be held in it has few doors, and nobody lives above.
        let low = |k: &super::chunk::Chunk| k.homes.iter().filter(|h| !h.tower && h.floors <= 2).find_map(|h| k.lairs.iter().copied().filter(|l| l.cmpge(h.min).all() && l.cmple(h.max).all()).min_by(|a, b| a.y.total_cmp(&b.y)));
        if matches!(ground, Ground::Lonely | Ground::Lived) && !open {
            let places = &mut self.places;
            let mut at = None;
            onward(from, turn, wide, away, |c| {
                let l = w.land(c);
                if !if ground == Ground::Lived { l == Land::Homes } else { matches!(l, Land::Homes | Land::Hills | Land::Woods | Land::Farms) } { return false }
                at = low(&places.chunk(c));
                at.is_some()
            });
            if let Some(l) = at { return l }
        }
        let fits = |l: Land| match ground { Ground::Glass => l == Land::Glass, Ground::Bare => matches!(l, Land::Snow | Land::Hills), _ => !l.urban() && l != Land::Settlement };
        let c = onward(from, turn, wide, away, |c| fits(w.land(c))).or_else(|| onward(from, turn, wide, away, |c| !w.land(c).urban())).unwrap_or_else(|| chunk_of(from + Vec3::new(turn.sin(), 0.0, turn.cos()) * away));
        let k = self.places.chunk(c);
        let m = middle_of(c);
        k.open.first().copied().unwrap_or(Vec3::new(m.x, k.height(m.x, m.y), m.y))
    }

    /// Something of the long story reaches this machine.
    pub(super) fn tale(&mut self, n: u8, beat: Beat) {
        let Some(c) = CHAPTERS.get(usize::from(n)) else {
            if beat == Beat::Ends { self.news.push(News::Scene { chapter: n, beat, at: BY_THE_HEARTH }); self.chapter = TOLD; self.cue(Cue::Storied); self.news.push(News::Tale { title: ENDS.0, words: ENDS.1, radio: false }) }
            return;
        };
        let (title, words, radio) = match beat {
            Beat::Begins => (c.title, c.text, false),
            Beat::Calls(i) => (c.voice.title(), c.calls[usize::from(i).min(2)], true),
            // What is picked up has a voice of its own.
            Beat::Bit(i) => match c.bits.get(usize::from(i)) { Some(w) => (if matches!(c.goal, Goes::Gather(_)) { c.title } else { c.voice.title() }, *w, !matches!(c.goal, Goes::Gather(_))), None => return },
            Beat::Found(at) => { self.scene = Some((glam::IVec3::from_array(at).as_vec3() / FINE, c.scene)); self.cue(Cue::QuestDone); (c.title, c.found, false) }
            Beat::Ends => return,
        };
        // Whoever looks at it as a film is not told it a second time: the one comes right before the other.
        match beat { Beat::Found(at) => self.news.push(News::Scene { chapter: n, beat, at: glam::IVec3::from_array(at).as_vec3() / FINE }), Beat::Begins if n == 0 => self.news.push(News::Scene { chapter: n, beat, at: super::ember::HEARTH }), _ => {} }
        self.news.push(News::Tale { title, words, radio });
    }

    /// What stands at the end of the chapter one is in, or of the one before: where, and what.
    pub fn scenes(&self) -> impl Iterator<Item = (Vec3, Scene)> + '_ {
        let ahead = self.quests.iter().filter_map(|q| CHAPTERS.get(usize::from(q.chapter?)).filter(|c| !matches!(c.goal, Goes::Slay(_))).map(|c| (q.at, c.scene)));
        let home = (self.chapter >= WALKED && self.chapter <= TOLD).then_some((BY_THE_HEARTH, Scene::Marrow));
        self.scene.into_iter().chain(ahead).chain(home)
    }

    /// MARROW calls while somebody is on the way, and talks by the fire once home.
    fn marrow_speaks(&mut self) {
        let all: Vec<Vec3> = self.everybody().collect();
        let near = |p: Vec3| all.iter().map(|a| xz(*a - p).length()).fold(f32::MAX, f32::min);
        if self.chapter >= WALKED && self.chapter <= TOLD {
            if self.chapter == WALKED && self.fire_step() == super::ember::SUNRISE && !self.phase().curfew() && near(super::ember::HEARTH) < 24.0 {
                self.chapter = TOLD;
                self.tell(Tell::Tale(WALKED, Beat::Ends));
                self.tell_quests();
            } else if self.steps.is_multiple_of(MARROW_SPEAKS) && near(BY_THE_HEARTH) < HEARS_MARROW {
                let last = BY_THE_FIRE.len() - 1;
                let n = if self.chapter == TOLD && !self.phase().curfew() { last } else { self.rng.below(last) };
                self.tell(Tell::Speech { at: BY_THE_HEARTH + Vec3::Y * 1.9, words: BY_THE_FIRE[n].into() });
            }
            return;
        }
        let Some((n, at)) = self.quests.iter().find_map(|q| Some((q.chapter?, q.at))) else { return };
        if usize::from(n) >= CHAPTERS.len() { return }
        // Of the way as it was when it was first looked at.
        let way = self.calls.filter(|k| k.0 == n).map_or_else(|| leg(usize::from(n)).min(near(at).max(A_JOURNEY)), |k| k.2);
        let share = near(at) / way;
        let due = CALLS_AT.iter().filter(|k| share < **k).count() as u8;
        // Whoever comes back to a world has heard what was said before.
        let Some((_, said, _)) = self.calls.filter(|k| k.0 == n) else { self.calls = Some((n, due, way)); return };
        if due > said {
            self.calls = Some((n, due, way));
            self.tell(Tell::Tale(n, Beat::Calls(due - 1)));
        }
    }

    pub(super) fn tell_quests(&mut self) {
        self.tell(Tell::Cue { cue: Cue::Quest, at: self.hero.at });
        if !self.mates.is_empty() { let q = self.quests.clone(); let c = self.chapter; self.told.push((None, Tell::Quests(q, c))) }
    }

    pub(super) fn quests_step(&mut self) {
        self.marrow_speaks();
        if !self.steps.is_multiple_of(LOOKED_AFTER) { return }
        let all: Vec<Vec3> = self.everybody().collect();
        let near = |p: Vec3, r: f32| all.iter().any(|a| a.distance(p) < r);
        let mut meet = Vec::new();
        let mut done = Vec::new();
        for q in &mut self.quests {
            match q.what {
                Errand::Slay(_) | Errand::Nest(_) => {
                    // Whoever wandered off with nobody near is there again when somebody comes back.
                    if near(q.at, 75.0) && !self.foes.iter().any(|f| f.quest == Some(q.id) && f.alive()) && q.left > 0 { q.met = true; meet.push(q.clone()) }
                    if q.left == 0 { done.push(q.id) }
                }
                Errand::Find | Errand::Climb => if near(q.at, if q.what == Errand::Climb { 5.0 } else { 4.5 }) { done.push(q.id) },
                Errand::Deliver => if near(q.at, 26.0) { done.push(q.id) },
                Errand::Fetch(_) | Errand::Hold(_) | Errand::Gather(_) | Errand::Job(..) => {}
            }
        }
        for q in meet { let q = Quest { what: if let Errand::Nest(_) = q.what { Errand::Nest(q.left) } else { q.what }, ..q }; self.bring(&q) }
        self.strays(&all);
        for n in (0..self.quests.len()).rev() {
            let q = self.quests[n].clone();
            let over = match q.what { Errand::Hold(most) => self.stands_by(&q, most, &all), Errand::Gather(many) => self.gathers(&q, many, &all), _ => false };
            if over { done.push(q.id) }
        }
        for id in done { self.finish(id, self.me) }
    }

    /// Whoever belongs to an errand and has not been found for a while comes looking: nobody has to search the last of them
    /// out from under the floor, or from three streets on.
    fn strays(&mut self, all: &[Vec3]) {
        let quests: Vec<(u32, Vec3, u8)> = self.quests.iter().filter(|q| matches!(q.what, Errand::Slay(_) | Errand::Nest(_)) && q.left > 0).map(|q| (q.id, q.at, q.left)).collect();
        self.sought.retain(|id, _| quests.iter().any(|q| q.0 == *id));
        for (id, at, left) in quests {
            let Some(who) = all.iter().copied().filter(|a| a.distance(at) < IS_THERE).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))) else { self.sought.remove(&id); continue };
            let s = self.sought.entry(id).or_insert((left, 0.0));
            if s.0 != left { *s = (left, 0.0) }
            s.1 += LOOKED_AFTER as f32 * super::game::STEP;
            if s.1 < COMES_LOOKING { continue }
            s.1 = 0.0;
            let lairs: Vec<Vec3> = self.places.made.get(&chunk_of(at)).map(|k| k.lairs.iter().copied().filter(|l| l.distance(at) < STRAYED).collect()).unwrap_or_default();
            let unseen = lairs.into_iter().filter(|l| !self.witnessed(*l) && l.distance(who) > 4.0).min_by(|a, b| a.distance(who).total_cmp(&b.distance(who)));
            let far: Vec<u32> = self.foes.iter().filter(|f| f.quest == Some(id) && f.alive() && !self.witnessed(f.at)).map(|f| f.id).collect();
            for f in self.foes.iter_mut().filter(|f| f.quest == Some(id) && f.alive()) {
                if let Some(l) = unseen && far.contains(&f.id) && f.kind.fits() { f.at = l }
                (f.mood, f.mind.goal) = (super::foe::Mood::Hunt, Some(who));
            }
        }
    }

    /// Something is held until its time is up. It begins when somebody steps up to it, so that there is time to build.
    fn stands_by(&mut self, q: &Quest, most: u8, all: &[Vec3]) -> bool {
        let dt = LOOKED_AFTER as f32 * super::game::STEP;
        let near = all.iter().map(|a| a.distance(q.at)).fold(f32::MAX, f32::min);
        let Some(n) = self.stands.iter().position(|s| s.quest == q.id) else {
            if near < STEPS_UP {
                self.stands.push(Stand { quest: q.id, left: f32::from(most), next: 1.5, waves: 0, alone: 0.0 });
                self.tell(Tell::Cue { cue: Cue::Horn, at: q.at + Vec3::Y * 3.0 });
                self.tell(Tell::Toast(format!("HOLD IT FOR {most} SECONDS. STAY CLOSE.")));
                self.set_left(q.id, most.saturating_sub(1));
            }
            return false;
        };
        let mut s = self.stands[n];
        if near > STAYS {
            s.alone += dt;
            if s.alone > GIVEN_UP {
                self.stands.remove(n);
                self.set_left(q.id, most);
                self.tell(Tell::Toast("NOBODY HELD IT. STEP UP TO IT TO BEGIN AGAIN.".into()));
                return false;
            }
        } else {
            s.alone = 0.0;
            s.left -= dt;
            s.next -= dt;
        }
        if s.next <= 0.0 {
            self.more_come(q, s.waves);
            s.next = (WAVES.0 * WAVES.1.powi(i32::from(s.waves))).max(WAVES.2);
            s.waves += 1;
        }
        self.stands[n] = s;
        if s.left <= 0.0 { self.stands.remove(n); return true }
        self.set_left(q.id, s.left.ceil() as u8);
        false
    }
    fn set_left(&mut self, id: u32, left: u8) {
        let Some(q) = self.quests.iter_mut().find(|q| q.id == id && q.left != left) else { return };
        q.left = left;
        if !self.mates.is_empty() { let (q, c) = (self.quests.clone(), self.chapter); self.told.push((None, Tell::Quests(q, c))) }
    }
    /// More of them come to where something is held: each time a few more, and now and then a heavy one.
    fn more_come(&mut self, q: &Quest, n: u8) {
        if let Some(c) = q.chapter && usize::from(n) < CHAPTERS[usize::from(c).min(CHAPTERS.len() - 1)].bits.len() { self.tell(Tell::Tale(c, Beat::Bit(n))) }
        let level = level_at(xz(q.at)).max(1) + n / 3;
        let many = (WAVE.0 + usize::from(n) + 2 * (self.players() - 1)).min(WAVE.1);
        for i in 0..many {
            if self.foes.len() >= super::director::MOST_FOES { return }
            let Some(at) = self.out_of_sight(q.at, WAVE_FROM.0, WAVE_FROM.1) else { continue };
            let kind = if n > 1 && i == 0 { [Kind::Warden, Kind::Boiler, Kind::Hauler][usize::from(n) % 3] } else { (0..40).map(|_| who_walks(level, true, self.rng.unit())).find(|k| k.fits() && k.aloft() == 0.0).unwrap_or(Kind::Husk) };
            let f = self.comes_in(kind, level, at);
            (f.mood, f.mind.goal) = (super::foe::Mood::Hunt, Some(q.at));
        }
    }

    /// One thing after another is picked up: what is on it is heard, and the next one is further on.
    fn gathers(&mut self, q: &Quest, many: u8, all: &[Vec3]) -> bool {
        if !all.iter().any(|a| a.distance(q.at) < GATHERS) { return false }
        let n = many.saturating_sub(q.left);
        if let Some(c) = q.chapter { self.tell(Tell::Tale(c, Beat::Bit(n))) }
        self.tell(Tell::Cue { cue: Cue::Secret, at: q.at });
        if q.left <= 1 { return true }
        // On along the way round.
        let d = q.at - KINDLING;
        let turn = d.x.atan2(d.z) + FRAC_PI_2 * 0.7;
        let at = self.further_on((q.at, turn, 0.7, NEXT_ONE), Ground::Wild, true);
        if let Some(q) = self.quests.iter_mut().find(|o| o.id == q.id) { q.at = at }
        self.set_left(q.id, q.left - 1);
        false
    }

    pub(super) fn quest_kill(&mut self, f: &Foe) {
        if f.side == Side::Friend { return }
        let Some(id) = f.quest else { return };
        if let Some(q) = self.quests.iter_mut().find(|q| q.id == id) {
            q.left = q.left.saturating_sub(1);
            // They went for somebody, and fell where that was: what they had lies there too.
            if q.left == 0 && matches!(q.what, Errand::Slay(_)) { q.at = f.at }
            if !self.mates.is_empty() { let q = self.quests.clone(); let c = self.chapter; self.told.push((None, Tell::Quests(q, c))) }
        }
    }

    pub(super) fn hand_in(&mut self, who: Who, id: u32) {
        let Some(q) = self.quests.iter().find(|q| q.id == id) else {
            // Two brought it at once, and each has given it out of their hands.
            if let Some((_, h)) = self.brought.iter().find(|b| b.0 == id).copied() { self.tell_one(who, Tell::Refund(vec![h])) }
            return;
        };
        if let Errand::Fetch(h) = q.what {
            // What was handed over has been paid by whoever brought it; only the world is told.
            if self.brought.len() >= BROUGHT_MOST { self.brought.remove(0); }
            self.brought.push((id, h));
            self.finish(id, who);
        }
    }

    /// Gives what is asked for, from the hero's own bag.
    pub fn bring_goods(&mut self, id: u32) {
        let Some(Errand::Fetch(h)) = self.quests.iter().find(|q| q.id == id).map(|q| q.what) else { return };
        if self.hero.life.bag.pay(&[h]) { self.ask(super::game::Ask::HandIn { quest: id }) } else { self.toast(format!("{} OF {} {}", self.hero.life.bag.has(h.what), h.many, h.what.name())); self.cue(Cue::Deny) }
    }

    /// It is done: what it pays lies where it was done, or beside whoever brought what was asked for.
    fn finish(&mut self, id: u32, by: Who) {
        let Some(n) = self.quests.iter().position(|q| q.id == id) else { return };
        let q = self.quests[n].clone();
        let job = matches!(q.what, Errand::Job(..));
        let level = f32::from(if job { self.party_level() } else { level_at(xz(q.at)) });
        // One errand after another on the same day pays more each time, and every third pays with a gun as well.
        let row = if q.chapter.is_some() { 0 } else { self.turns_over(); let n = self.did_today(Vec3::ZERO, ROW).saturating_add(1); self.set_today(Vec3::ZERO, ROW, n); n };
        let more = ROW_MORE * f32::from(row.saturating_sub(1).min(ROW_MOST));
        let pays = (f32::from(q.pays) * (1.0 + more)) as u16;
        let learned = (70.0 + f32::from(q.pays) * 0.3) * (1.0 + 0.08 * level) * if q.chapter.is_some() { 3.0 } else { 1.0 };
        self.tell(Tell::Paid { tokens: pays, learned, words: q.name.clone() });
        if more > 0.0 { self.tell(Tell::Toast(format!("{row} ERRANDS TODAY: {:.0}% MORE", more * 100.0))) }
        self.did_deed(Deed::Errand, 1);
        let armed = row > 0 && row.is_multiple_of(ROW_ARMS);
        if job {
            // It was done anywhere: what it pays is put into their hands.
            self.set_today(q.at, q.what.mark(), 0);
            let mut rng = self.rng.fork();
            let all: Vec<Who> = std::iter::once(self.me).chain(self.mates.iter().map(|m| m.id)).collect();
            for who in all { for least in [Some(q.least), armed.then_some(Rare::Great)].into_iter().flatten() { let t = thing(&mut rng, (level as u8).max(1), 2.0, least, (least >= Rare::Great).then_some(0)); self.tell_one(who, Tell::Give(Loot::Item(t))) } }
        } else {
            let at = if matches!(q.what, Errand::Fetch(_)) { self.of(by) } else { q.at };
            if q.least >= Rare::Great { self.arms_all(at, q.least); self.reward(at, 1, Rare::Good) } else { for _ in 0..self.players() { self.reward(at, 1, q.least) } }
            if armed { self.arms_all(at, Rare::Great) }
        }
        if matches!(q.what, Errand::Find) && q.chapter.is_none() { self.tell(Tell::Speech { at: q.at + Vec3::Y * 1.8, words: "YOU CAME. NOBODY EVER COMES. TAKE THIS, I'LL FIND MY OWN WAY NOW.".into() }) }
        if let Some(c) = q.chapter {
            self.tell(Tell::Tale(c, Beat::Found((q.at * FINE).as_ivec3().to_array())));
            // Each of them kept a piece of it. It belongs in the fire at home.
            // Whoever has their hands full does not lose it: it finds its own way there.
            if self.carries() >= super::ember::CARRIES { self.kindle(self.me, 1) } else { self.leaves_ember(q.at + Vec3::new(0.9, 0.8, 0.4)) }
            self.chapter = c + 1;
            self.begin_story();
            // The old one goes when there is no next.
            if usize::from(self.chapter) >= CHAPTERS.len() { self.quests.retain(|q| q.id != id) }
        } else {
            self.quests.retain(|q| q.id != id);
        }
        self.tell_quests();
        let _ = House::House;
    }
}
