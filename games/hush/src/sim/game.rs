//! One evening's play: a delver on a floor, and everything on it with them.

use serde::{Deserialize, Serialize};
use super::{
    party::{Call, Down, Soul},
    build,
    foe::Foe,
    hero::Body,
    map::{Floor, Prop, Tile, ahead, toward},
    menu::{Goods, MenuInput, Open, Page, Tab, Then},
    save::{Save, usual_harm, usual_life},
    town,
};
use crate::data::{
    words::WORDS,
    arms::{Element, Path},
    depths,
    foes::{Able, Kind, Missile},
    magic::Spell,
    gear::{Trait, Use, What},
    lords,
    perks::{Perk, Sum},
    regions::{self, REGIONS},
    story,
};
use glam::Vec2;
use oz_core::rng::Rng;

pub const STEP: f32 = 1.0 / 60.0;

/// What the buttons say. `light`, `heavy` and the rest are true on the step they go down.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub walk: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub sprint: bool,
    pub light: bool,
    pub light_held: bool,
    pub heavy: bool,
    pub block: bool,
    pub dodge: bool,
    pub act: bool,
    pub act_held: bool,
    pub cast: bool,
    pub item: bool,
    pub swap: bool,
    pub art: bool,
    pub lamp: bool,
    pub lock: bool,
    pub lock_step: i32,
    pub spell_step: i32,
    pub item_step: i32,
    pub pack: bool,
    pub journal: bool,
    pub pause: bool,
    /// Points out what is ahead to the others.
    pub ping: bool,
    /// Opens the page of things to say.
    pub say: bool,
    pub menu: MenuInput,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Snd {
    Step, WetStep, Dodge, Clean, Swing, BigSwing, Loose, Hit, BigHit, Reel, Kill, Block, Perfect, GuardBreak, Hurt, Tired,
    Wind, Now, Grab, Slam, Throw, Bell, Knell, Fire, Frost, Light, Heal, Ward, Blink, Drink, Gold, Find, Chest, Urn, Door, Gate, Locked, Secret,
    Lever, Spring, Snare, Water, Wake, FoeDie, LordWake, LordPart, LordDie, Level, Learn, Move, Accept, Back, Buy, Deny, Sleep, Fall, Talk, Lamp, LampOut, Draft,
    LowBell, MidBell, HighBell,
    /// The other weapon comes round.
    Draw,
    /// The art is there to be used; it is asked for; it is let go.
    Ready, ArtWind, Art,
    /// A guardian draws itself together for something large; it, or the floor, is struck; and a
    /// light comes down where one was marked.
    Gather, Crash, Strike,
    /// A page of the guide is turned.
    Page,
}

impl Input {
    /// What goes on being so until something else is said.
    pub fn held(&self) -> Self {
        Self { walk: self.walk, yaw: self.yaw, pitch: self.pitch, sprint: self.sprint, light_held: self.light_held, block: self.block, act_held: self.act_held, ..Self::default() }
    }

    /// Presses add up; what is held is as it is now.
    pub fn then(&self, new: Self) -> Self {
        let old = self;
        Self {
            light: old.light || new.light, heavy: old.heavy || new.heavy, dodge: old.dodge || new.dodge, act: old.act || new.act, cast: old.cast || new.cast, item: old.item || new.item,
            swap: old.swap || new.swap, art: old.art || new.art, lamp: old.lamp || new.lamp, lock: old.lock || new.lock, lock_step: if new.lock_step != 0 { new.lock_step } else { old.lock_step },
            spell_step: old.spell_step + new.spell_step, item_step: old.item_step + new.item_step, pack: old.pack || new.pack, journal: old.journal || new.journal, pause: old.pause || new.pause, ping: old.ping || new.ping, say: old.say || new.say,
            menu: MenuInput {
                step: new.menu.step.or(old.menu.step), accept: old.menu.accept || new.menu.accept, back: old.menu.back || new.menu.back, tab: if new.menu.tab != 0 { new.menu.tab } else { old.menu.tab },
                alt: old.menu.alt || new.menu.alt, point: new.menu.point.or(old.menu.point), click: old.menu.click || new.menu.click, close: old.menu.close || new.menu.close, drop: old.menu.drop || new.menu.drop,
                section: new.menu.section.or(old.menu.section),
            },
            ..new
        }
    }
}

/// Something that happened, for whoever shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fx {
    /// A sound, and where it came from if it was not the delver's own.
    Sound(Snd, Option<Vec2>),
    /// The hands began a blow: which way, how long until it lands, and until it is over.
    Swing(Path, f32, f32),
    /// Harm done: where, how much, whether it was a great one.
    Harm { at: Vec2, high: f32, amount: f32, great: bool, element: Element, mine: bool },
    /// Bits flying off something.
    Chips { at: Vec2, high: f32, element: Element, many: u8, from: Vec2 },
    /// A ring running out along the floor.
    Wave { at: Vec2, radius: f32, element: Element },
    Shake(f32),
    /// The head is knocked this way (the hurt, or the heft of a blow).
    Knock(Vec2),
    Rumble(f32, f32, f32),
    /// Red at the edges, 0..1.
    Bleed(f32),
    /// Large words across the middle, and small ones under them.
    Banner(String, String),
    /// This skill has just been learned.
    Learned(usize),
    /// What is shouted with an art.
    Cry(String),
    /// A line at the side.
    Note(String),
    /// The floor changed: build it all again.
    Enter,
    /// Tiles or props changed.
    Changed,
    Saved,
    /// Somebody points at something, and says what it is.
    Ping { who: u8, at: Vec2, high: f32, word: String },
}

/// Something in flight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub id: u32,
    pub at: Vec2,
    pub way: Vec2,
    /// How far off the floor it is, and how fast it climbs.
    pub high: f32,
    pub rise: f32,
    pub harm: f32,
    pub shake: f32,
    pub element: Element,
    /// Thrown by a foe, or by the delver.
    pub theirs: bool,
    /// Which delver's, if it is not theirs.
    pub whose: u8,
    pub missile: Missile,
    pub left: f32,
    pub blast: f32,
    pub pierce: bool,
    pub hit: [u32; 6],
    /// Loosed by a spell (rather than a bow).
    pub spell: bool,
    /// Drawn hard, and the last of its string.
    pub heavy: bool,
    pub last: bool,
    /// The foe that threw it.
    pub by: Option<u32>,
}

/// How high the eyes are, and the hand that looses things.
pub const EYE: f32 = 1.64;
const HAND: f32 = 1.45;

/// A place on the floor that keeps working.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Field {
    /// 0 until it is told of to somebody far off.
    pub id: u32,
    pub at: Vec2,
    pub radius: f32,
    pub harm: f32,
    pub element: Element,
    pub left: f32,
    pub tick: f32,
    pub theirs: bool,
    pub whose: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Loot {
    Gold(u32),
    Use(Use),
    /// What, its tier, its traits, its name, and how often the forge has bettered it.
    Thing(What, u8, Vec<Trait>, Option<u8>, u8),
    Book(Spell),
}

impl Loot {
    /// The most gold that is handed over at once.
    const MOST_GOLD: u32 = 1_000_000;

    /// The same, as far as there can be such a thing. For what another machine says there is.
    pub(super) fn made_sound(self) -> Self {
        match self {
            Loot::Gold(gold) => Loot::Gold(gold.min(Self::MOST_GOLD)),
            Loot::Thing(what, tier, traits, named, plus) => {
                let t = crate::data::gear::Thing { id: 0, what, tier, plus, traits, named, fresh: false, kept: false }.made_sound();
                Loot::Thing(t.what, t.tier, t.traits, t.named, t.plus)
            }
            Loot::Book(spell) => Loot::Book(crate::data::magic::Spell(spell.0 % crate::data::magic::SPELLS.len() as u8)),
            Loot::Use(thing) => Loot::Use(thing),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drop {
    pub id: u32,
    pub at: Vec2,
    pub loot: Loot,
    pub age: f32,
    /// Everyone finds their own.
    pub whose: u8,
}

/// A moth that came to the lamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Friend {
    pub at: Vec2,
    pub left: f32,
    pub wait: f32,
}

/// How many more foes there are on a floor for each friend, and how much more life each has.
const MORE_FOES: f32 = 0.52;

/// The kinds that are never made more of.
fn joins(kind: Kind) -> bool {
    !(kind.is_lord() || kind == Kind::Straw || kind.can(Able::Hides) || kind.can(Able::Stone))
}

fn party_life(kind: Kind, others: usize) -> f32 {
    // The first friend makes the most difference: from then on somebody is always free to hit.
    let (lord, rest) = [(1.0, 1.0), (2.3, 1.5), (3.3, 1.75), (4.2, 1.95)][others.min(3)];
    if kind.is_lord() { lord } else { rest }
}

/// How much harder each of them hits.
fn party_harm(others: usize) -> f32 {
    1.0 + 0.09 * others.min(3) as f32
}

/// The way friends come in, as far as a page has to know.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Door {
    pub open: bool,
    pub code: Option<String>,
    /// There is a whole invite to send, for when a code does not find them.
    pub invite: bool,
    pub word: String,
    /// Milliseconds to each and back.
    pub pings: Vec<(u8, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorAsk {
    Open,
    Shut,
    CopyCode,
    CopyInvite,
    PasteReply,
    SendHome(u8),
    /// Walks to them. This one the door has nothing to do with.
    GoTo(u8),
    /// Nor with this: something out of the pack for them.
    Give(u8),
    Trade(u8),
}

/// How the player asked to be treated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Harm taken, and the time there is to answer a blow: 1 is as it was meant.
    pub harm: f32,
    pub window: f32,
    /// 0 is no sudden ones, 2 is all of them.
    pub fright: u8,
}

impl Default for Rules {
    fn default() -> Self {
        Self { harm: 1.0, window: 1.0, fright: 2 }
    }
}

pub struct Game {
    pub save: Save,
    pub sum: Sum,
    pub floor: Floor,
    pub body: Body,
    pub foes: Vec<Foe>,
    pub shots: Vec<Shot>,
    pub fields: Vec<Field>,
    /// Places a guardian is about to strike.
    pub perils: Vec<super::feat::Peril>,
    pub drops: Vec<Drop>,
    pub friend: Option<Friend>,
    /// Cells that have been seen, for the map.
    pub seen: Vec<bool>,
    pub keys: u8,
    pub time: f32,
    /// Seconds the world holds still, and seconds it crawls.
    pub hitstop: f32,
    pub crawl: f32,
    pub fx: Vec<Fx>,
    pub(super) riddle: super::riddle::Riddle,
    /// What is strange about this floor, and how many had nothing of the kind.
    pub(super) night: super::omen::Night,
    pub(super) quiet: u32,
    pub pages: Vec<Open>,
    /// Steps from the delver to everywhere, kept up as they move.
    pub flow: Vec<u16>,
    pub(super) flow_from: glam::IVec2,
    /// The guardian whose hall is shut, by id.
    pub lord: Option<u32>,
    /// Guardians who have made their entrance tonight.
    pub(super) met: Vec<Kind>,
    pub rng: Rng,
    pub(super) ids: u32,
    /// Set when the evening is to end: back to the title.
    /// Somebody wants to go, and where to.
    pub leave: Option<super::menu::Leave>,
    pub(super) drafts: Vec<glam::IVec2>,
    /// Seconds since the last of life went.
    pub dying: Option<f32>,
    /// What the shops have today.
    pub shelves: Vec<(story::Who, Vec<Goods>)>,
    pub mark: super::menu::Bookmark,
    /// The player asked for the settings, which are not the rules' business.
    pub settings: bool,
    /// Or for the guide, which is not either.
    pub guide: bool,
    pub rules: Rules,
    /// Whose turn it is in hand, and everyone else ([`super::party`]).
    pub me: u8,
    pub others: Vec<Soul>,
    /// How many friends this floor has been filled for. Coming and going does not fill it again.
    pub(super) crowded: usize,
    /// Those of whom nothing has been heard for a moment. Nothing is handed to them.
    pub hushed: Vec<u8>,
    /// Who has been here tonight and gone home.
    pub(super) missed: Vec<(String, u64)>,
    pub down: Option<Down>,
    pub call: Option<Call>,
    pub(super) shared: usize,
    /// The world's own clock: it runs slower while everything crawls.
    pub world: f64,
    /// Seconds of it that went by in the last step: nought while it holds its breath.
    pub flowing: f32,
    /// Whoever is in hand is played on another machine, which alone says what befalls
    /// their body ([`super::far`]).
    pub far: bool,
    /// This machine only shows somebody else's night: what is done to the world is asked for.
    pub away: bool,
    pub wants: Vec<super::far::Want>,
    /// Who is trading with whom, and what is on the table.
    pub trades: Vec<super::trade::Trade>,
    pub sitting: Option<super::trade::Sitting>,
    /// This delver, on a machine that is not the host's, has agreed and not heard back.
    pub(super) sworn: bool,
    /// Trades that are done, for the machines of those who gave: who, which things, how much gold.
    pub settled: Vec<(u8, Vec<u32>, u32)>,
    /// The floor that was left to go up for a while, as it was; and which it is.
    pub(super) place: Option<Box<super::held::Place>>,
    pub kept: Option<u16>,
    /// What was put down in the town: it is there every time.
    pub(super) attic: Vec<(super::held::Left, Vec2)>,
    /// What the client knows of the door, and what was asked of it.
    pub door: Door,
    pub door_asks: Option<DoorAsk>,
    /// The run they are on, if this is an endless vigil and not the story ([`super::vigil`]).
    pub vigil: Option<super::vigil::Vigil>,
    /// The streak they are on ([`super::glory`]), and how much of a life each had a step ago.
    pub glory: super::glory::Glory,
    /// Who has somebody walking beside them ([`crate::data::perks::Perk::Company`]), and which it is.
    pub beside: Vec<(u8, u32)>,
    pub(super) lives: Vec<(u8, f32)>,
    /// The door they came through and the next one ([`super::doors`]), and seconds since the first
    /// behind it fell.
    pub ways: super::doors::Ways,
    /// How near the guardian of these floors is, and what comes of that.
    pub dread: super::dread::Dread,
    /// Places on the map somebody has marked, by whose they are.
    pub flags: Vec<super::flag::Flag>,
    pub(super) way_secs: f32,
    /// Blows that came down since last told of.
    pub(super) lands: Vec<super::far::Land>,
}

impl Game {
    /// Takes a delver up where they were left: always in the town.
    pub fn new(save: Save) -> Self {
        let floor = town::build(&save);
        let mut game = Self::on(save, floor);
        if game.save.errands.is_empty() {
            let quest = crate::data::quests::Quest::Stair;
            game.save.errands.push(super::save::Errand { quest, step: 0, count: 0, done: false });
        }
        game.restock();
        game.enter(0);
        if game.save.met.is_empty() {
            game.say("", story::OPENING, Then::Nothing);
        }
        game
    }

    /// Stands a delver on a floor, and nothing more.
    pub(super) fn on(save: Save, floor: Floor) -> Self {
        let sum = save.sum();
        Self {
            body: Body::new(&save, &sum, floor.start, floor.start_yaw), rng: Rng::new(save.seed ^ 0x5eed), sum, floor, save, foes: Vec::new(), shots: Vec::new(),
            fields: Vec::new(), perils: Vec::new(), drops: Vec::new(), friend: None, seen: Vec::new(), keys: 0, time: 0.0, hitstop: 0.0, crawl: 0.0, fx: Vec::new(), riddle: super::riddle::Riddle::default(), night: Default::default(), quiet: 0, pages: Vec::new(),
            flow: Vec::new(), flow_from: glam::IVec2::MIN, lord: None, met: Vec::new(), ids: 1, leave: None, drafts: Vec::new(), dying: None, shelves: Vec::new(), mark: Default::default(), settings: false, guide: false, rules: Rules::default(), me: 0, others: Vec::new(), crowded: 0, hushed: Vec::new(), missed: Vec::new(), down: None, call: None, shared: 0, world: 0.0, flowing: 0.0, far: false, away: false, wants: Vec::new(), trades: Vec::new(), sitting: None, sworn: false, settled: Vec::new(), place: None, kept: None, attic: Vec::new(), door: Door::default(), door_asks: None, vigil: None, glory: Default::default(), beside: Vec::new(), lives: Vec::new(), ways: Default::default(), dread: Default::default(), flags: Vec::new(), way_secs: 0.0, lands: Vec::new(),
        }
    }

    pub fn in_town(&self) -> bool {
        self.floor.number == 0
    }

    pub fn id(&mut self) -> u32 {
        self.ids += 1;
        self.ids
    }

    pub fn sound(&mut self, sound: Snd) {
        self.fx.push(Fx::Sound(sound, None));
    }
    pub fn sound_at(&mut self, sound: Snd, at: Vec2) {
        self.fx.push(Fx::Sound(sound, Some(at)));
    }
    pub fn note(&mut self, text: impl Into<String>) {
        self.fx.push(Fx::Note(text.into()));
    }

    /// The level foes here are.
    pub fn level(&self) -> f32 {
        if self.in_town() { 1.0 } else { regions::level(self.floor.number) + self.save.again as f32 * 12.0 }
    }

    /// Goes to a floor (0 is the town).
    pub fn enter(&mut self, number: u16) {
        if regions::vigil_level(number).is_some() {
            return self.enter_vigil(number);
        }
        if number > 0 && number != super::world::BARN {
            // One goes on from here: nobody holds the old rope.
            (self.place, self.kept) = (None, None);
        }
        self.everyone(Self::keep_body);
        self.take_way();
        if number > 0 {
            self.everyone(|g| g.body.rose = None);
            if self.in_town() && number != super::world::BARN {
                self.go_down_anew();
            }
        }
        self.stow();
        self.floor = if number == 0 { town::build(&self.save) } else { build::build(&self.save, number) };
        self.unstow();
        self.settle();
        if number > 0 {
            let first = number > self.save.deepest && regions::is_aside(number).is_none();
            if regions::is_aside(number).is_none() {
                self.save.deepest = self.save.deepest.max(number);
            }
            self.reached(number);
            let region = &REGIONS[self.floor.region];
            let sub = if number > regions::BOTTOM && regions::is_aside(number).is_none() {
                format!("THE DEEP STAIR, FLOOR {}", number - regions::BOTTOM)
            } else {
                format!("FLOOR {} OF {}", regions::nth(number) + 1, regions::FLOORS)
            };
            let about = if regions::nth(number) == 0 && !region.about.is_empty() { format!("{sub}.  {}", region.about) } else { sub };
            self.banner(region.name, about);
            if let Some(warning) = depths::warning(self.depth()).filter(|_| first) {
                self.fx.push(Fx::Note(warning.into()));
            }
        } else {
            self.banner("LOWMARCH", "");
        }
        self.foretell();
        self.count_way();
        self.fx.push(Fx::Enter);
    }

    /// Stands the delver and everyone else on the floor that is there now.
    pub(super) fn settle(&mut self) {
        (self.shots, self.fields, self.drops) = (Vec::new(), Vec::new(), Vec::new());
        self.perils.clear();
        (self.keys, self.lord, self.crawl) = (0, None, 0.0);
        self.riddle = Default::default();
        self.flags.clear();
        self.dread_begins();
        self.seen = vec![self.in_town(); self.floor.tiles.len()];
        self.stand_all();
        self.drafts.clear();
        self.crowded = self.others.len();
        let level = self.level();
        let spawns = self.floor.foes.clone();
        self.foes.clear();
        // There are more of them when there are more of you: here and there one has company.
        let more = self.others.len() as f32 * MORE_FOES;
        // And as many more, or fewer, as the door has it.
        let many = self.ways.now.many();
        let more = more + (many - 1.0).max(0.0);
        let mut owed = 0.0;
        for (kind, at) in spawns {
            if many < 1.0 && joins(kind) && !self.rng.chance(many) {
                continue;
            }
            self.add_foe(kind, at, level);
            if !joins(kind) {
                continue;
            }
            owed += more;
            if owed >= 1.0 {
                owed -= 1.0;
                self.add_beside(kind, at, level);
            }
        }
        self.raise_great();
        self.meet_company();
    }

    fn add_beside(&mut self, kind: Kind, at: Vec2, level: f32) {
        let beside = at + Vec2::from_angle(self.rng.range(0.0, std::f32::consts::TAU)) * 1.4;
        let beside = if self.floor.clear(at, beside, 0.4) { beside } else { at + Vec2::new(0.3, 0.2) };
        self.add_foe(kind, beside, level);
    }

    /// Here and there one has been down here longer than the rest. It is larger and harder,
    /// it has a name, and it has always kept something.
    fn raise_great(&mut self) {
        let number = self.floor.number;
        if number < 2 || self.in_town() || self.vigil.is_some() || number == super::world::BARN {
            return;
        }
        for _ in 0..depths::at(self.depth()).great + self.others.len() / 2 + self.ways.now.greats() {
            let fit: Vec<usize> = (0..self.foes.len()).filter(|i| {
                let f = &self.foes[*i];
                !f.kind.is_lord() && !f.great && !f.hidden && !f.stone && f.kind != Kind::Straw && !f.kind.can(Able::Bursts) && !f.kind.can(Able::Splits) && f.at.distance(self.floor.start) > 24.0
            }).collect();
            let Some(i) = self.rng.pick(&fit).copied() else { return };
            self.foes[i].make_great();
        }
    }

    pub fn add_foe(&mut self, kind: Kind, at: Vec2, level: f32) -> u32 {
        let id = self.id();
        let yaw = self.rng.range(-3.1, 3.1);
        let mut foe = Foe::new(id, kind, at, yaw, level);
        if kind.is_lord() || kind == Kind::Straw {
            foe.yaw = toward(self.floor.start - at);
            if lords::entrance(kind).is_some_and(|e| e.waits == lords::Posture::Turned) {
                foe.yaw += std::f32::consts::PI;
            }
        }
        foe.max *= party_life(kind, self.others.len());
        foe.harm *= party_harm(self.others.len());
        if self.vigil.is_some() && !foe.practice() {
            let night = crate::data::vows::night(self.night_of_vigil());
            (foe.max, foe.harm) = (foe.max * night.life, foe.harm * night.harm);
        }
        if !foe.practice() && !kind.is_lord() {
            let (life, harm) = self.ways.now.heft();
            (foe.max, foe.harm) = (foe.max * life, foe.harm * harm);
        }
        foe.life = foe.max;
        self.foes.push(foe);
        id
    }

    /// Somebody came or went: what is still standing is as much as it should be for those
    /// who are here now, and as hurt as it was.
    pub(super) fn regauge(&mut self, before: usize) {
        // Those who wait where the party left its place, too.
        let waiting = self.place.as_mut().map(|p| p.foes.iter_mut()).into_iter().flatten();
        for foe in self.foes.iter_mut().chain(waiting) {
            let k = party_life(foe.kind, self.others.len()) / party_life(foe.kind, before);
            (foe.life, foe.max) = (foe.life * k, foe.max * k);
            foe.harm *= party_harm(self.others.len()) / party_harm(before);
        }
        self.crowd_in();
    }

    /// Whoever comes halfway down is counted too: those who have not been met have company.
    pub(super) fn crowd_in(&mut self) {
        let more = self.others.len().saturating_sub(self.crowded);
        if more == 0 || self.in_town() || self.lord.is_some() || self.floor.number == super::world::BARN {
            return;
        }
        let apart: Vec<(Kind, Vec2, f32)> = self.foes.iter().filter(|f| f.alive() && !f.awake() && !f.hidden && !f.tame && !f.great && joins(f.kind))
            .filter(|f| self.bodies().all(|(_, b, _)| b.at.distance(f.at) > 16.0)).map(|f| (f.kind, f.at, f.level)).collect();
        self.crowded += more;
        let mut owed = 0.0;
        for (kind, at, level) in apart {
            owed += MORE_FOES * more as f32;
            if owed >= 1.0 {
                owed -= 1.0;
                self.add_beside(kind, at, level);
            }
        }
    }

    /// A friend far above this place, or far below it, is brought nearer to it: how much of
    /// their blows counts, and how much of what comes at them. The host sets the pace, and is
    /// left as they are.
    pub fn evened(&self) -> (f32, f32) {
        if self.me == 0 || self.others.is_empty() || self.in_town() {
            return (1.0, 1.0);
        }
        let (own, here) = (self.save.level as f32, self.level());
        let as_if = own.clamp((here - 2.0).max(1.0), here + 4.0);
        (usual_harm(as_if) / usual_harm(own), usual_life(own) / usual_life(as_if))
    }

    /// Writes what the body has left into the save.
    pub fn keep_body(&mut self) {
        self.save.life = self.body.life.max(1.0);
        self.save.spirit = self.body.spirit;
    }

    /// Adds everything up again after something changed.
    pub fn tally(&mut self) {
        self.sum = self.save.sum();
        let (life, spirit, breath) = (self.save.max_life(&self.sum), self.save.max_spirit(&self.sum), self.save.max_breath(&self.sum));
        let b = &mut self.body;
        (b.max_life, b.max_spirit, b.max_breath) = (life, spirit, breath);
        (b.life, b.spirit, b.breath) = (b.life.min(life), b.spirit.min(spirit), b.breath.min(breath));
    }

    pub fn paused(&self) -> bool {
        !self.pages.is_empty()
    }

    /// One sixtieth of a second.
    pub fn step(&mut self, input: &Input) {
        self.trade_step();
        self.flowing = 0.0;
        if !self.others.is_empty() {
            return self.step_party(input);
        }
        if self.paused() {
            self.menu_step(&input.menu);
            return;
        }
        if self.dying.is_some() {
            self.foes_step(STEP * 0.4);
            self.fall();
            return;
        }
        self.save.played += STEP;
        self.hear(input);
        if self.opens(input) {
            return;
        }
        if self.hitstop > 0.0 {
            self.hitstop -= STEP;
            self.body.late = self.body.late.then(*input);
            return;
        }
        let input = &std::mem::take(&mut self.body.late).then(*input);
        // After a clean dodge everything crawls but you.
        let crawling = self.crawl > 0.0;
        self.crawl -= STEP;
        self.time += STEP;
        self.hero_step(input, if crawling { STEP * 0.8 } else { STEP });
        let world = if crawling { STEP * 0.25 } else { STEP };
        self.flowing = world;
        self.world += f64::from(world);
        self.foes_step(world);
        self.ask_what_becomes();
        self.shots_step(world);
        self.fields_step(world);
        self.perils_step(world);
        self.omen_step(world);
        self.riddle_step();
        self.vigil_step(world);
        self.company_step(world);
        self.way_step(world);
        self.dread_step(world);
        self.flag_step();
        self.glory_step(world);
        self.friend_step(STEP);
        self.drops_step(STEP);
        self.floor_step(STEP);
        if self.body.life <= 0.0 && !self.paused() {
            self.fall();
        }
    }

    /// Whether a page was asked for.
    pub(super) fn opens(&mut self, input: &Input) -> bool {
        if input.pack && let Some(who) = self.asked() {
            self.sit_down(who);
            self.sound(Snd::Accept);
            return true;
        }
        if input.pack && !input.pause {
            self.open_book();
            self.sound(Snd::Accept);
            return true;
        }
        let page = if input.pause { Page::Pause } else if input.journal { Page::Book(Tab::Map) } else if input.say && !self.alone() { Page::Words } else { return false };
        self.open(page);
        self.sound(Snd::Accept);
        true
    }

    /// Keeps the field of steps to the delver, and what has been seen.
    pub(super) fn walk_flow(&mut self) {
        let from = Floor::cell(self.body.at);
        if from == self.flow_from {
            return;
        }
        self.flow_from = from;
        self.flow = self.floor.distances(from, |t| t.walks() || t == Tile::Door);
        let lit = if self.save.lamp && self.save.oil > 0.0 || self.sum.has(Perk::NightEye) { 6 } else { 3 };
        for y in -lit..=lit {
            for x in -lit..=lit {
                let c = from + glam::IVec2::new(x, y);
                if x * x + y * y > lit * lit + 2 {
                    continue;
                }
                let Some(i) = self.floor.index(c) else { continue };
                if self.seen[i] {
                    continue;
                }
                // A wall is seen when the open cell before it is.
                let open = self.floor.tiles[i].sees();
                let near = if open { c } else { c - glam::IVec2::new(x.signum(), y.signum()) };
                self.seen[i] = self.floor.sees(self.body.at, Floor::middle(near)) || !open && self.floor.sees(self.body.at, Floor::middle(c - glam::IVec2::new(x.signum(), 0))) || !open && self.floor.sees(self.body.at, Floor::middle(c - glam::IVec2::new(0, y.signum())));
            }
        }
    }

    pub fn throw(&mut self, at: Vec2, way: Vec2, theirs: bool, missile: Missile, speed: f32, harm: f32, element: Element) -> &mut Shot {
        let id = self.id();
        self.shots.push(Shot { id, at, way: way.normalize_or_zero() * speed, high: 1.25, rise: 0.0, harm, shake: 0.8, element, theirs, whose: self.me, missile, left: 2.6, blast: 0.0, pierce: false, hit: [0; 6], spell: false, heavy: false, last: false, by: None });
        self.shots.last_mut().expect("it was just pushed")
    }

    /// Looses something of the delver's own at a place and a height, from the hand, turned aside a little.
    pub fn loose(&mut self, (to, high): (Vec2, f32), aside: f32, missile: Missile, speed: f32, harm: f32, element: Element) -> &mut Shot {
        let way = self.body.ahead();
        let hand = self.body.at + way * 0.5;
        // What is at one's very feet is still a little way off.
        let flat = Some(to - hand).filter(|f| f.dot(way) > 0.15).unwrap_or(way * 0.15);
        let climb = high - HAND;
        let long = flat.length().hypot(climb).max(0.1);
        let shot = self.throw(hand, flat, false, missile, speed * flat.length() / long, harm, element);
        shot.way = Vec2::from_angle(aside).rotate(shot.way);
        (shot.high, shot.rise) = (HAND, speed * climb / long);
        shot
    }

    pub fn drop_loot(&mut self, at: Vec2, loot: Loot) {
        // Everyone finds the same, and none of it is anyone else's.
        self.everyone(|g| {
            let loot = match &loot {
                Loot::Gold(gold) => Loot::Gold((*gold as f32 * g.sum.more(Perk::Gold)) as u32),
                other => other.clone(),
            };
            g.drop_for(g.me, at, loot);
        });
    }

    /// Whether nothing would come of handing anything to them just now: the line is down, and
    /// what is on its way could be lost.
    pub(super) fn is_quiet(&mut self, to: Option<u8>) -> bool {
        let quiet = match to {
            Some(id) => self.hushed.contains(&id) || self.hushed.contains(&0),
            None => self.away && !self.hushed.is_empty(),
        };
        if quiet {
            self.note("THE LINE IS QUIET. WAIT A MOMENT.");
            self.sound(Snd::Deny);
        }
        quiet
    }

    /// Everything of one's own that still lies about is taken along. For when there is no
    /// going back for it.
    pub fn gather_up(&mut self) {
        let at = self.body.at;
        for d in self.drops.iter_mut().filter(|d| d.whose == self.me) {
            (d.at, d.age) = (at, 1.0);
        }
        self.drops_step(STEP);
    }

    /// Hands something to another, who finds it at their feet.
    pub(super) fn give_to(&mut self, to: u8, loot: Loot) {
        let Some(at) = self.others.iter().find(|o| o.id == to).map(|o| o.body.at) else { return };
        if self.away {
            return self.wants.push(super::far::Want::Give(to, loot));
        }
        self.hand_over(to, at, loot);
    }

    pub(super) fn hand_over(&mut self, to: u8, at: Vec2, loot: Loot) {
        let from = self.save.name.clone();
        self.drop_for(to, at, loot);
        self.with(to, |g| g.note(format!("FROM {from}:")));
    }

    pub(super) fn drop_for(&mut self, whose: u8, at: Vec2, loot: Loot) {
        let id = self.id();
        let mut to = at + Vec2::from_angle(self.rng.range(0.0, 6.3)) * self.rng.range(0.3, 0.9);
        if !self.floor.tile_at(to).walks() {
            to = at;
        }
        self.drops.push(Drop { id, at: to, loot, age: 0.0, whose });
    }

    /// Something worth having for this floor.
    pub fn drop_find(&mut self, at: Vec2, luck: u32) {
        let floor = self.depth();
        self.everyone(|g| {
            let (what, tier, traits, named) = g.save.roll(&mut g.rng, floor, luck);
            g.drop_for(g.me, at, Loot::Thing(what, tier, traits, named, 0));
        });
    }

    /// Looks along the view for what is worth pointing at, and points.
    pub(super) fn point_out(&mut self, yaw: f32, pitch: f32) {
        let way = ahead(yaw) * pitch.cos();
        let (from, eye) = (self.body.at, 1.6);
        let mut found = None;
        let (mut at, mut high) = (from, eye);
        for i in 1..150 {
            let k = i as f32 * 0.25;
            let (to, up) = (from + way * k, eye + pitch.sin() * k);
            if let Some(f) = self.foes.iter().find(|f| f.alive() && f.shows() && f.at.distance(to) < f.wide() + 0.25 && up < f.tall() + 0.3) {
                found = Some((f.at, f.tall() * 0.7, f.name()));
                break;
            }
            if !self.floor.tile_at(to).sees() || up < 0.05 {
                break;
            }
            (at, high) = (to, up);
        }
        let (at, high, word) = found.unwrap_or_else(|| {
            let near = |p: Vec2| p.distance(at) < 1.6;
            let prop = self.floor.props.iter().enumerate().filter(|(_, p)| near(p.at) && !p.used).map(|(i, p)| (p.at, self.prop_words(i))).find(|(_, w)| !w.is_empty());
            let drop = self.drops.iter().find(|d| near(d.at)).map(|d| (d.at, "SOMETHING DROPPED".to_string()));
            prop.or(drop).map_or((at, high.clamp(0.2, 2.4), "HERE".into()), |(p, w)| (p, 1.0, w))
        });
        self.fx.push(Fx::Ping { who: self.me, at, high, word });
        self.sound(Snd::MidBell);
    }

    /// Goes to a friend, if nothing is after either of them. Says whether it did.
    pub fn go_to(&mut self, id: u8) -> bool {
        let Some(to) = self.others.iter().find(|o| o.id == id).map(|o| o.body.at) else { return false };
        let hunted = |p: Vec2| self.foes.iter().any(|f| f.alive() && f.awake() && !f.tame && f.at.distance(p) < 14.0);
        if self.down.is_some() || self.dying.is_some() || self.body.since_hurt < 4.0 || self.lord.is_some() || hunted(self.body.at) || hunted(to) {
            return false;
        }
        let spot = (0..16).map(|i| to + Vec2::from_angle(i as f32 * 0.785) * if i < 8 { 1.3 } else { 0.9 }).find(|p| self.floor.tile_at(*p).walks() && self.floor.clear(to, *p, 0.35)).unwrap_or(to);
        self.sound_at(Snd::Blink, self.body.at);
        self.body.at = spot;
        self.body.yaw = toward(to - spot);
        self.body.pace = Vec2::ZERO;
        self.flow_from = glam::IVec2::MIN;
        self.sound(Snd::Blink);
        true
    }

    /// What so many come to, for the page of friends.
    pub fn crowd(&self) -> String {
        let n = self.others.len();
        format!("{} OF YOU: {:.1} TIMES AS MANY OF THEM, {:.1} TIMES THE LIFE IN EACH, {:.1} IN THEIR LORDS, AND THEY HIT {:.0}% HARDER.", n + 1, 1.0 + MORE_FOES * n as f32, party_life(Kind::Straw, n), party_life(Kind::Mae, n), (party_harm(n) - 1.0) * 100.0)
    }

    /// Something short, said out loud: everyone sees who said it and where.
    pub fn call_out(&mut self, word: usize) {
        let at = self.body.at;
        self.fx.push(Fx::Ping { who: self.me, at, high: 2.35, word: WORDS[word % WORDS.len()].says.into() });
        self.sound(Snd::HighBell);
    }

    /// A friend right ahead who could do with a tonic, if there is one to give.
    pub fn hurt_near(&self) -> Option<u8> {
        if self.save.count(crate::data::gear::Use::Tonic) == 0 || self.down.is_some() {
            return None;
        }
        let b = &self.body;
        self.others.iter().filter(|o| o.down.is_none() && o.body.life > 0.0 && o.body.life < o.body.max_life * 0.7 && o.body.at.distance(b.at) < 2.6)
            .filter(|o| (o.body.at - b.at).normalize_or_zero().dot(b.ahead()) > 0.75).min_by(|x, y| x.body.at.distance(b.at).total_cmp(&y.body.at.distance(b.at))).map(|o| o.id)
    }

    /// Pours one of one's own tonics into them.
    pub(super) fn nurse(&mut self, id: u8) {
        if self.is_quiet(Some(id)) {
            return;
        }
        let name = self.name_of(id).to_string();
        self.save.uses[crate::data::gear::Use::Tonic as usize] -= 1;
        self.note(format!("YOU GIVE {name} A TONIC."));
        self.sound(Snd::Drink);
        if self.away {
            return self.wants.push(super::far::Want::Nurse(id));
        }
        self.tend(id);
    }

    pub(super) fn tend(&mut self, id: u8) {
        let name = self.save.name.clone();
        self.with(id, |g| {
            if g.down.is_none() {
                g.heal(0.45);
                g.note(format!("{name} GIVES YOU A TONIC."));
            }
        });
    }

    /// What is ahead that can be used, and what doing so is called.
    pub fn prompt(&self) -> Option<(Target, String)> {
        let b = &self.body;
        let way = ahead(b.yaw);
        let mut best: Option<(f32, usize)> = None;
        for (i, p) in self.floor.props.iter().enumerate() {
            let to = p.at - b.at;
            let gap = to.length();
            let reach = if matches!(p.prop, Prop::Well) { 3.4 } else { build::REACH + 0.6 };
            if gap > reach || p.prop.quiet(p.used) || p.prop == Prop::Hand && self.has_been_given() || gap > 0.7 && to.normalize().dot(way) < 0.35 {
                continue;
            }
            if best.is_none_or(|(d, _)| gap < d) {
                best = Some((gap, i));
            }
        }
        if let Some((_, i)) = best {
            return Some((Target::Prop(i), self.prop_words(i)));
        }
        for far in [1.2, 2.0] {
            let cell = Floor::cell(b.at + way * far);
            let words = match self.floor.tile(cell) {
                Tile::Door => "OPEN",
                Tile::Open if Floor::cell(b.at) != cell && self.lord.is_none() && far > 1.5 => "SHUT THE DOOR",
                Tile::Locked if self.keys > 0 => "UNLOCK",
                Tile::Locked => "LOCKED: FIND A KEY ON THIS FLOOR",
                Tile::Gate if self.lord.is_some() => return None,
                Tile::Gate if self.vigil.is_some() => "SHUT UNTIL ALL OF THEM ARE DEAD",
                Tile::Gate => "SHUT: SOMETHING HERE RAISES IT",
                Tile::Hidden if self.drafts.contains(&cell) => "PUSH",
                _ => continue,
            };
            return Some((Target::Tile(cell), words.into()));
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Target {
    Prop(usize),
    Tile(glam::IVec2),
}
