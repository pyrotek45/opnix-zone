//! What is laid over the world while one is out in it: how one is, what is in the hands, who is where,
//! what was heard, and what a button would do now.

use super::{Play, chart::{self, View, ink}, signs::{self, Look as Of}, options::{Do, Options, Set, name_buttons}, pages::{distance, rare_ink}, sky::Eye, ui::Ui};
use crate::{
    sim::ember::SUNRISE,
    data::skills::level_next,
    data::{cues::Cue, foes::Kind, lore::NOTES, nights::Night, stuff::{Element, Stuff}},
    sim::{Game, body::{Hand, flat}, director::Stage, foe::Mood, game::{EMOTES, News, Phase, SHOUTS}, loot::Loot, together::Known},
};
use bevy::prelude::*;
use oz_engine::{canvas::{self, AMBER, BLACK, DIM, Ink, LINE, PALE, SHADE, fade, mix, wrap}, omens};
use oz_input::hands::Devices;

/// Dots the cross in the middle opens for a kick of one.
const OPENS_BY: f32 = 5.0;
/// Rows from the top that the compass and the clock take up.
const UNDER_CLOCK: i32 = 46;
/// Metres from which one is told that somebody is about to strike; from which that is told through a wall and larger; and how
/// far from the middle, of the whole picture, an arrow stands for one that is not in it.
const MARKS_TO: f32 = 26.0;
const MARKS_NEAR: f32 = 7.0;
/// Of the mark for the next ring of a race: how high over the road it is (m), how near the edge of the picture it becomes an
/// arrow, how long that is, and its color.
const RING_TOP: f32 = 8.6;
const RING_EDGE: i32 = 24;
const RING_ARROW: i32 = 13;
const RING_INK: Ink = [255, 206, 84, 255];
const MARKS_OUT: (f32, f32) = (0.24, 0.32);
const BAD: Ink = [226, 72, 56, 255];
/// The share of health below which a friend's bar turns red.
const LOW: f32 = 0.3;
const GOOD: Ink = [134, 214, 120, 255];
const COLD: Ink = [120, 190, 226, 255];
const PLATE: Ink = [128, 172, 206, 255];

/// What is said this near to what was said before, in metres, is said by the same one, and takes its place.
const SAME_MOUTH: f32 = 1.5;

struct Number { at: Vec3, words: String, ink: Ink, age: f32, size: i32, drift: f32, foe: u32 }
struct Line { words: String, ink: Ink, age: f32, many: u32, what: Option<Loot> }
struct Said { at: Vec3, words: String, age: f32, long: f32 }

/// How long it is calm before the next thing is told.
const CALM_FOR: f32 = 0.5;
/// Seconds something of the long story stays: as long as it takes to be said, and to be read.
fn tale_seconds(words: &str) -> f32 {
    3.6 + words.len() as f32 * 0.052
}

/// What the screen remembers for a moment.
#[derive(Resource, Default)]
pub struct Hud {
    numbers: Vec<Number>,
    toasts: Vec<Line>,
    /// What was picked up.
    got: Vec<Line>,
    said: Vec<Said>,
    captions: Vec<(String, f32, f32)>,
    hurts: Vec<(Vec3, f32)>,
    /// Seconds since one of our shots landed, whether on a head, and whether it was the last one needed.
    hit: (f32, bool, bool),
    banner: Option<(String, String, f32, Ink)>,
    /// The place that was just found, and for how long that has been said: small and high up, for one is looking at it.
    found: Option<(String, f32)>,
    page: Option<(u16, f32)>,
    /// What of the long story is still to be told: who says it, what, over the radio, and for how long already.
    tales: Vec<(&'static str, &'static str, bool, f32)>,
    /// What somebody holds up for one to see, and for how long already.
    held_up: Option<(crate::sim::game::Who, crate::sim::bag::Item, f32)>,
    red: f32,
    shown: (f32, f32),
    /// How full the bar of the level is drawn, and how much it still glows from what was learned just now.
    learned: (f32, f32),
    lesson: Option<(usize, f32)>,
    /// Seconds since something large was written across the screen: one thing is told after another.
    calm: f32,
    /// The next thing told is seen as a film.
    filmed: bool,
    /// Those met for the first time, and for how long the first of them has been introduced.
    met: Vec<Kind>,
    met_for: f32,
    pub parry: f32,
    /// What the hand holds is written large for a moment after it is taken up.
    taken: f32,
    hand: Option<Hand>,
    dawned: f32,
    /// Seconds the list of the day is still shown for.
    today: f32,
    /// How many of them fell one after another, seconds left to go on with it, and since the last.
    chain: (u32, f32, f32),
    /// What fell, newest last.
    fell: Vec<Line>,
    /// How far the plates at the bottom are knocked out of place, in pixels.
    knock: Vec2,
    /// What was in the gun last frame, and how much the number still jumps.
    rounds: (u16, f32),
    /// Seconds a prompt has been there, and which.
    prompt: (f32, String),
}

/// Seconds the list of the day is shown for once something on it is done.
const TODAY_SHOWS: f32 = 8.0;
/// Seconds between two of them for the count to go on.
const CHAIN: f32 = 6.0;
/// What a count is called, from two on.
const CHAINS: [&str; 7] = ["TWO", "THREE", "SCRAPYARD", "SPARE PARTS", "ASSEMBLY LINE", "FACTORY SETTINGS", "THE LAST SHIFT"];

/// A flame and a bolt, for how warm one is and how much is left in one.
const BOLT: [&str; 9] = ["...##", "..##.", ".##..", "#####", "..##.", ".##..", "##...", "#....", "....."];
const FLAME: [&str; 9] = ["...#...", "...##..", "..###..", ".##o##.", ".#ooo##", "##oOo##", "#ooOOo#", ".#oOo#.", "..###.."];

/// The ring of work that goes on by itself: pixels from its middle, and of how many dots it is made.
const WORK_RING: f32 = 17.0;
const WORK_DOTS: f32 = 160.0;
/// How far from the middle of the view a prompt stands: least and most below it, and most aside, in pixels.
const PROMPT_LOW: i32 = 30;
const PROMPT_LOWEST: i32 = 84;
const PROMPT_ASIDE: i32 = 110;

/// What is told once, and the text of it.
#[rustfmt::skip]
const LESSONS: [&str; 24] = [
    "{walk} WALKS, {look} LOOKS. {run} RUNS WHILE YOU HAVE THE BREATH FOR IT.",
    "{use} OPENS, TAKES AND SPEAKS. LOOK INTO EVERYTHING.",
    "{fire} FIRES. ROUNDS ARE FEW: {aim} AIMS, AND HEADS COUNT DOUBLE.",
    "{melee} HITS WITH THE BLADE, WHATEVER IS IN YOUR HANDS. A BLADE NEVER RUNS DRY.",
    "THE SPARK OVER ITS HEAD IS A BLOW COMING. {aim} JUST BEFORE IT LANDS THROWS IT BACK, WITH THE BLADE OUT.",
    "RED MEANS IT CANNOT BE BLOCKED. {dodge} GETS YOU OUT OF THE WAY.",
    "{reload} RELOADS.",
    "{lamp} IS YOUR LAMP. IT SHOWS YOU THINGS, AND THEM YOU.",
    "{throw} USES WHAT IS READY; {item_next} CHANGES WHAT THAT IS. HOLD IT TO CHOOSE.",
    "THE BLACK IS A MINUTE AWAY. GET INSIDE AND BOARD THE DOORS AND WINDOWS ({other} AT ONE; A BLADE CUTS BOARDS OUT OF TREES), OR GET IN A CAR AND DRIVE SOUTH.",
    "THE BLACK. EVERY LAMP CAN BE SEEN FROM OUTSIDE. PUT THEM OUT, KEEP LOW, KEEP QUIET. OR FIGHT.",
    "{build} BUILDS: A FIRE, A BENCH, A COT, WALLS. WHAT YOU PUT UP STAYS.",
    "YOU ARE GETTING COLD. A FIRE, A ROOF, A HOT MEAL.",
    "YOU ARE RUNNING DOWN. EAT SOMETHING, OR A BATTERY WILL DO.",
    "YOU HAVE A PERK TO CHOOSE: {pack}, THEN SELF.",
    "{map} SHOWS THE MAP. MARK A PLACE AND EVERYBODY SEES IT.",
    "{ping} POINTS THINGS OUT TO FRIENDS. TWICE, IT SHOUTS; {swap} THEN TURNS TO WAVING AND DANCING.",
    "BLADES, GUNS AND PLATE WEAR DOWN. CLEAN THEM AT A BENCH.",
    "A CAR WANTS AN ENGINE, TYRES, A BATTERY AND FUEL. LOOK UNDER THE BONNET TO SEE WHAT IS WRONG.",
    "{crouch} CHANGES WHERE YOU SEE FROM. {jump} IS THE HANDBRAKE, {melee} THE HORN, {use} GETS OUT, {other} CHANGES SEATS.",
    "YOU CARRY TOO MUCH TO RUN. PUT SOME OF IT IN A CHEST, A BOOT, OR A FRIEND.",
    "A TOWER. THE GOOD CHEST IS ON THE ROOF, AND SO IS WHOEVER THINKS IT IS THEIRS.",
    "THERE IS A FAIR TWO BLOCKS SOUTH OF HOME. NOTHING HUNTS THERE, AND THERE IS PLENTY TO WIN.",
    "HOLD {swap} TO CHOOSE A WEAPON, OUT OF YOUR PACK TOO. ON THE GROUND, {other} SWAPS IT FOR YOURS.",
];

/// How far over the head of whoever is hit the number stands (m), how long the next hits are added to it (s), and how far
/// it keeps from where one aims (dots).
const NUMBER_OVER: f32 = 0.34;
const NUMBER_ADDS: f32 = 0.3;
const SIGHTS_CLEAR: (i32, i32) = (34, 34);
/// From how near a friend counts as somebody one might be waiting for (m).
const WAITS_FOR: f32 = 45.0;

/// The dials of what one sits in, and above them the seats as seen from over it, each in the ink of whoever has it.
fn car_plate(c: &mut canvas::Canvas, g: &Game, car: &crate::sim::car::Car, (x, y): (i32, i32), (mx, my): (i32, i32), now: f32) {
    let f = car.kind.facts();
    c.rect(x - 158, y - 6, 164, 58, fade(BLACK, 0.42));
    let pace = format!("{:.0}", car.pace().abs() * 3.6);
    c.bold(x - 60 - canvas::width(&pace) * 3, y - 1, 3, PALE, &pace);
    c.text(x - 54, y + 12, 1, DIM, "KM/H");
    c.text(x - 152, y + 26, 1, if car.fuel < f.tank * 0.15 { BAD } else { DIM }, "FUEL");
    c.bar(x - 110, y + 28, 106, 3, car.fuel / f.tank, AMBER);
    for (n, p) in ["ENGI", "TYRE", "BATT", "BODY"].iter().enumerate() {
        let (xx, v) = (x - 152 + n as i32 * 38, car.parts[n]);
        c.text(xx, y + 37, 1, if v < 0.3 { BAD } else { DIM }, p);
        c.bar(xx, y + 47, 32, 2, v, if v < 0.3 { BAD } else if v < 0.6 { AMBER } else { GOOD });
    }
    if !car.runs() && let Some(wrong) = car.wrong() { c.centred(mx, my + 66, 1, BAD, wrong) } else if let Some(feels) = car.feels() { c.text(x - 152, y - 1, 1, if (now * 2.0).fract() < 0.5 { AMBER } else { BAD }, &super::ui::cut(feels, 14)); }

    // ---- The seats ----
    /// How large a seat is drawn, and how many dots a metre of the car is.
    const SEAT: i32 = 11;
    const DOTS: f32 = 13.0;
    let (most, least) = f.seats.iter().fold((f32::MIN, f32::MAX), |(a, b), s| (a.max(s.z), b.min(s.z)));
    let long = ((most - least) * DOTS) as i32 + SEAT + 8;
    let wide = ((f.half.x * 1.1 * DOTS) as i32).max(SEAT / 2 + 3);
    let top = y - 14 - long;
    c.rect(x - 158, top - 4, 164, long + 8, fade(BLACK, 0.42));
    let mid = x - 158 + wide + 8;
    c.frame(mid - wide, top, wide * 2, long, LINE);
    // Its front is up.
    for k in 0..4 { c.rect(mid - 3 + k, top - 1 - k + 3, 7 - 2 * k, 1, DIM) }
    for (n, s) in f.seats.iter().enumerate() {
        let (sx, sy) = (mid + (s.x * DOTS) as i32 - SEAT / 2, top + 5 + ((s.z - least) * DOTS) as i32);
        match car.seats[n] {
            Some(who) => { let i = ink(chart::paint_of(g, who)); c.rect(sx, sy, SEAT, SEAT, i); c.rect(sx + 2, sy + 2, SEAT - 4, 3, mix(i, [255, 255, 255, 255], 0.45)) }
            None => c.frame(sx, sy, SEAT, SEAT, [96, 90, 84, 255]),
        }
        if n == 0 { c.ring(sx as f32 + SEAT as f32 / 2.0, sy as f32 + SEAT as f32 / 2.0, 3.0, 1.2, if car.seats[0].is_some() { BLACK } else { DIM }) }
    }
    let out: Vec<&str> = g.mates.iter().filter(|m| !car.seats.contains(&Some(m.id)) && m.at.distance(car.at) < WAITS_FOR).map(|m| m.name.as_str()).collect();
    let taken = car.seats.iter().flatten().count();
    let tx = mid + wide + 8;
    c.text(tx, top + 1, 1, PALE, &format!("{taken} OF {} SEATS", f.seats.len()));
    let room = f.seats.len() - taken.min(f.seats.len());
    let (words, i) = if g.mates.is_empty() { (String::new(), DIM) } else if out.is_empty() { ("ALL IN".into(), GOOD) } else if room == 0 { ("FULL".into(), AMBER) } else if out.len() == 1 { (format!("NOT {}", super::ui::cut(out[0], 9)), AMBER) } else { (format!("{} NOT IN YET", out.len()), AMBER) };
    c.text(tx, top + 12, 1, i, &words);
}

/// Seconds somebody new is introduced.
const MET_SECONDS: f32 = 6.5;
/// For how long one sees what somebody holds up.
const HELD_UP_SECONDS: f32 = 9.0;

/// Which lesson would help now.
fn lesson(g: &Game, o: &Options) -> Option<usize> {
    let h = &g.hero;
    let near = g.foes.iter().filter(|f| f.alive() && f.wild() && f.hunts()).map(|f| f.at.distance(h.at)).fold(99.0, f32::min);
    let wants = |n: usize| match n {
        0 => h.seat.is_none(), 1 => h.seat.is_none() && g.prompt().is_some(), 2 => near < 25.0 && matches!(h.life.hand, Hand::Gun(_)), 3 => near < 4.0, 4 => g.foes.iter().any(|f| f.mood == Mood::Wind && f.at.distance(h.at) < 5.0), 5 => g.foes.iter().any(|f| f.mood == Mood::Wind && f.at.distance(h.at) < 9.0 && f.attack().is_some_and(|a| matches!(a.how, crate::data::foes::How::Slam(_)))),
        6 => h.gun().is_some() && h.loaded() == 0, 7 => h.roofed && !h.lamp && near > 12.0, 8 => h.life.health < h.most() * 0.5, 9 => g.phase() == Phase::Siren, 10 => g.phase() == Phase::Curfew, 11 => g.clock > 200.0 && near > 20.0 && h.life.bag.has(Stuff::Wood) >= 6, 12 => h.life.warmth < 40.0, 13 => h.life.charge < 40.0,
        14 => h.life.points > 0 && near > 15.0, 15 => g.clock > 90.0 && near > 20.0, 16 => !g.mates.is_empty(), 17 => h.life.guns.iter().flatten().any(|i| i.wear() > 0.35), 18 => g.cars.iter().any(|c| c.at.distance(h.at) < 6.0 && !c.runs()), 19 => h.seat.is_some_and(|s| s.1 == 0), 20 => h.laden(),
        21 => g.places.at(h.at).and_then(|k| k.home(h.at)).is_some_and(|x| x.1.tower), 22 => g.clock > 45.0 && Game::in_sanctuary(h.at) && !g.known.iter().any(|k| k.at == crate::sim::fairground::AT), 23 => near > 12.0 && h.life.bag.items.iter().any(|i| matches!(i, crate::sim::bag::Item::Gun { .. } | crate::sim::bag::Item::Blade { .. })), _ => false,
    };
    // The pressing ones first.
    [4, 5, 6, 9, 10, 2, 3, 0, 1, 12, 13, 8, 23, 19, 18, 20, 7, 14, 21, 22, 16, 15, 11, 17].into_iter().find(|n| o.taught & (1 << n) == 0 && wants(*n))
}

/// The words for something heard, for whoever does not hear it.
fn caption(c: Cue) -> Option<&'static str> {
    Some(match c {
        Cue::Groan => "GROANING", Cue::Growl => "GROWLING", Cue::Shriek | Cue::Scream => "A SCREAM", Cue::FoeStep => "HEAVY STEPS", Cue::Servo => "SERVOS TURNING", Cue::WindUp => "SOMETHING DRAWS BACK", Cue::Beep => "BEEPING", Cue::Horn => "A DEEP HORN", Cue::Bark => "BARKING", Cue::Caw => "A BIRD LAUGHS", Cue::Hatch => "SOMETHING HATCHES", Cue::Lob => "A PARCEL IS SENT", Cue::Flash => "A SHUTTER CLICKS", Cue::Heal => "SOMETHING IS MENDED", Cue::Blast => "A BLAST", Cue::Glass => "GLASS BREAKS",
        Cue::WoodHit => "SOMETHING BEATS ON WOOD", Cue::WoodBreak => "BOARDS GIVE WAY", Cue::DoorOpen => "A DOOR OPENS", Cue::SirenFar => "A SIREN, FAR OFF", Cue::Crier => "THE CRIER SOUNDS ITS SIRENS", Cue::CrierFar => "SOMETHING TALL WAILS, FAR OFF", Cue::CrierTalk => "A VOICE FROM HIGH UP, WITHOUT WORDS", Cue::MastHum => "WIRES HUM, FAR TOO LOUD", Cue::TubeRoar => "CLOTH FLAPS, AND LAUGHS", Cue::Phone => "A PHONE RINGS", Cue::Bell => "A BELL", Cue::Whistle => "A WHISTLE", Cue::Cheer => "PEOPLE CHEER", Cue::Rocket => "FIREWORKS", Cue::Slides => "DOORS SLIDE", Cue::Chime => "A CHIME", Cue::Muzak => "ELEVATOR MUSIC", Cue::Vault => "SOMETHING HEAVY ROLLS ASIDE", Cue::Knock => "KNOCKING", Cue::TrainHorn => "THE TRAIN", Cue::CarHorn => "A CAR HORN", Cue::Crash => "A CRASH", Cue::Pluck => "A GUITAR",
        Cue::Pistol | Cue::Revolver | Cue::Smg | Cue::Rifle | Cue::Long | Cue::Shotgun | Cue::Heavy => "SHOTS", _ => return None,
    })
}

/// The colour a night is spoken of in.
fn night_ink(n: Night) -> Ink {
    match n { Night::Usual | Night::Red => BAD, Night::Fog => [190, 205, 214, 255], Night::Stars => [140, 180, 255, 255], Night::Hounds => AMBER, Night::Quiet => [200, 200, 205, 255], Night::Aurora => [110, 240, 180, 255] }
}

fn element_ink(e: Element) -> Ink {
    match e { Element::None => PALE, Element::Fire => [255, 150, 60, 255], Element::Shock => [120, 190, 255, 255], Element::Acid => [150, 230, 80, 255], Element::Frost => [170, 230, 250, 255] }
}

impl Hud {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    fn toast(&mut self, words: String, ink: Ink) {
        if let Some(t) = self.toasts.iter_mut().find(|t| t.words == words) { t.age = t.age.min(0.3); return }
        self.toasts.push(Line { words, ink, age: 0.0, many: 0, what: None });
        if self.toasts.len() > 5 { self.toasts.remove(0); }
    }

    /// Takes in what happened this frame.
    pub fn hear(&mut self, news: &[News], g: &Game, o: &Options) {
        for n in news {
            match n {
                News::Toast(t) => self.toast(t.clone(), PALE),
                News::Learned(s, l) => self.toast(format!("{} {l}", s.name()), GOOD),
                News::Level(l) => self.banner = Some((format!("LEVEL {l}"), "ONE PERK TO CHOOSE".into(), 0.0, AMBER)),
                News::Hurt { from, amount, .. } => { let k = (amount * 0.5).clamp(2.0, 9.0) * o.part(Set::Shake); self.knock = Vec2::new(if (amount * 7.0) as i32 % 2 == 0 { k } else { -k }, k * 0.6); self.hurts.push((*from, 0.0)); self.red = (self.red + amount * 0.02).min(1.0) }
                News::Speech { at, words } => { self.said.retain(|s| s.at.distance(*at) > SAME_MOUTH); self.said.push(Said { at: *at, words: words.clone(), age: 0.0, long: 2.4 + words.len() as f32 * 0.055 }) }
                News::Harm { at, amount, head, element, foe } => {
                    self.hit = (0.0, *head, false);
                    let share = o.part(Set::Shake);
                    self.knock.y -= share;
                    if o.on(Set::Numbers) {
                        // Pellets and quick guns add up instead of piling up.
                        // It stands over the head of whoever was hit, never on them: that is where one aims.
                        let at = &g.foes.iter().find(|f| f.id == *foe && *foe != 0).map_or(*at + Vec3::Y * NUMBER_OVER, |f| { let (h, r) = f.head(); h + Vec3::Y * (r + NUMBER_OVER) });
                        if let Some(m) = self.numbers.iter_mut().find(|m| m.age < NUMBER_ADDS && (m.foe == *foe && *foe != 0 || m.at.distance(*at) < 0.9) && m.words.parse::<f32>().is_ok()) { m.words = format!("{:.0}", m.words.parse::<f32>().unwrap_or(0.0) + amount); m.age = 0.0; if *head { m.size = 2 } }
                        else { self.numbers.push(Number { at: *at, words: format!("{amount:.0}"), ink: if *head { [255, 214, 90, 255] } else { element_ink(*element) }, age: 0.0, size: if *head { 2 } else { 1 }, drift: ((self.numbers.len() * 7) % 5) as f32 - 2.0, foe: *foe }) }
                        if self.numbers.len() > 40 { self.numbers.remove(0); }
                    }
                }
                News::Died2 { mine: true, kind, .. } => {
                    self.hit = (0.0, self.hit.1, true);
                    self.chain = (if self.chain.1 > 0.0 { self.chain.0 + 1 } else { 1 }, CHAIN, 0.0);
                    self.fell.push(Line { words: kind.facts().name.into(), ink: if self.hit.1 { [255, 214, 90, 255] } else { PALE }, age: 0.0, many: 0, what: None });
                    if self.fell.len() > 3 { self.fell.remove(0); }
                }
                News::Arrived => self.banner = Some(("YOU ARE THERE".into(), "YOUR MARK IS TAKEN DOWN.".into(), 0.0, GOOD)),
                News::Clean => self.toast("CLEAN AWAY".into(), COLD),
                News::Parry { at } => { self.parry = 1.0; self.numbers.push(Number { at: *at + Vec3::Y * 0.4, words: "THROWN BACK".into(), ink: [255, 214, 90, 255], age: 0.0, size: 1, drift: 0.0, foe: 0 }) }
                News::Got(Loot::Heap(h)) if h.what == Stuff::Ember => self.banner = Some(("AN EMBER".into(), "TAKE IT HOME TO THE GREAT FIRE. EVERYTHING SEES YOU NOW.".into(), 0.0, AMBER)),
                News::Got(l) => {
                    let (words, ink, many) = match l { Loot::Heap(h) => (h.what.name().to_string(), PALE, u32::from(h.many)), Loot::Item(i) => (i.name(), rare_ink(i.rare()), 0) };
                    if let Some(m) = self.got.iter_mut().find(|m| m.words == words && m.many > 0) { m.many += many; m.age = 0.08 } else { self.got.push(Line { words, ink, age: 0.0, many, what: Some(*l) }) }
                    if self.got.len() > 8 { self.got.remove(0); }
                }
                News::Handed { from, what } => self.toast(format!("{} GAVE YOU {}", g.name_of(*from), crate::sim::together::words_for(what)), ink(chart::paint_of(g, *from))),
                News::Shown { by, what } => self.held_up = Some((*by, *what, 0.0)),
                News::Page(n) => self.page = Some((*n, 0.0)),
                // What is shown as a film is not told beside it as well: its words come right after it.
                News::Scene { chapter, beat, .. } => self.filmed = o.on(Set::Films) && !crate::data::cuts::film(*chapter, *beat).is_empty(),
                News::Tale { .. } if std::mem::take(&mut self.filmed) => {}
                News::Tale { title, words, radio } => self.tales.push((title, words, *radio, 0.0)),
                // Some give thanks and nothing else: then there is no sum to read, and no name of an errand.
                News::Paid { tokens, words } => self.banner = Some((if words.is_empty() { "THANK YOU".into() } else { words.clone() }, if *tokens > 0 { format!("{tokens} TOKENS") } else { "YOU LEARNED SOMETHING.".into() }, 0.0, AMBER)),
                News::Dawn(_) => { self.banner = Some(("IT HAS GONE BY".to_owned(), if g.fire_step() == SUNRISE { "THE MORNING. IT CAME." } else { "YOU ARE STILL HERE." }.into(), 0.0, PALE)); self.dawned = 0.0 }
                News::Comfort(n) => self.banner = Some(("THIS IS A HOME".into(), format!("{n} THINGS MAKE IT ONE: MORE HEALTH, YOU LEARN FASTER, THE COLD WAITS"), 0.0, AMBER)),
                // Its name, and the first thing there is to say about it.
                News::Meets { kind, .. } => { let f = kind.facts(); self.banner = Some((f.name.into(), format!("{}.", f.about.split(['.', ':']).next().unwrap_or_default()), 0.0, BAD)) }
                News::Siren => { let n = g.tonight(); self.banner = Some((if n == Night::Usual { "THE BLACK COMES" } else { n.facts().name }.into(), n.facts().warning.into(), 0.0, night_ink(n))) }
                News::Curfew => { let n = g.tonight(); self.banner = Some((n.facts().name.into(), n.facts().begins.into(), 0.0, night_ink(n))) }
                News::Today => self.today = TODAY_SHOWS,
                News::Goal { side, score, over } => self.banner = Some((if *over { "THAT IS THE GAME".into() } else { "GOAL".into() }, format!("{} : {}", score[0], score[1]), 0.0, if *side == 0 { [96, 214, 214, 255] } else { [240, 120, 92, 255] })),
                News::Rolled { won: Some(won), pot, .. } => self.toast(if *won { format!("YOU WIN {pot} TOKENS") } else { "NOT THIS TIME".into() }, if *won { AMBER } else { PALE }),
                News::Five(_) => self.toast("HIGH FIVE!".into(), AMBER),
                News::Met(k) => if self.met.len() < 3 { self.met.push(*k) },
                News::Hot => self.banner = Some(("RUNNING HOT".into(), "STAY ON THEM.".into(), 1.6, [255, 170, 80, 255])),
                News::Kindled { step, left, more, words } => self.banner = Some((if *step == SUNRISE { "THE SUN IS UP".into() } else if *more { format!("THE GREAT FIRE: {step} OF {SUNRISE}") } else { format!("{left} MORE") }, (*words).into(), 0.0, AMBER)),
                News::Round(n) => self.banner = Some((format!("ROUND {n}"), if n % 5 == 0 { "THE UNDEFEATED" } else { "HERE THEY COME" }.into(), 1.0, AMBER)),
                News::Reels(won) => if *won > crate::sim::pit::PULL { self.banner = Some((format!("{won} TOKENS"), if *won >= 500 { "THE SUN! THREE OF THEM! THE MACHINE CRIES A LITTLE." } else { "THE MACHINE PAYS." }.into(), 0.8, AMBER)) },
                News::Robbed(n) => { self.toast(format!("IT TOOK {n} TOKENS! SHOOT IT DOWN"), BAD) }
                News::Ping { who, what, .. } => self.toast(format!("{}: {}", g.name_of(*who), what.words()), if what.danger() { BAD } else { ink(chart::paint_of(g, *who)) }),
                News::Found(Known { name, .. }) => self.found = Some((name.clone(), 0.0)),
                News::Died => self.banner = Some(("PUT BACK TOGETHER".into(), "HALF OF WHAT YOU CARRIED LIES WHERE YOU FELL.".into(), 0.0, BAD)),
                News::CueAt(c, at) if o.on(Set::Captions) => if let Some(w) = caption(*c) && at.distance(g.hero.at) > 2.0 {
                    let d = *at - g.hero.at;
                    let f = flat(g.hero.yaw);
                    let side = (d.x * -f.y + d.z * f.x) / Vec2::new(d.x, d.z).length().max(0.1);
                    if let Some(c) = self.captions.iter_mut().find(|c| c.0 == w) { (c.1, c.2) = (0.0, side) } else { self.captions.push((w.into(), 0.0, side)) }
                    if self.captions.len() > 5 { self.captions.remove(0); }
                },
                _ => {}
            }
        }
    }

    /// Under a page nothing is drawn but what is said to somebody just now.
    /// `top` is for pages with something to press at the bottom.
    pub fn toasts_only(&mut self, ui: &mut Ui, top: bool, dt: f32) {
        self.age(dt);
        let (mx, h) = (ui.c.w / 2, ui.c.h);
        for (n, t) in self.toasts.iter().rev().take(3).enumerate() {
            let y = if top { 14 + n as i32 * 14 } else { h - 30 - n as i32 * 14 };
            let wide = canvas::width(&t.words);
            let mx = if top { ui.c.w - wide / 2 - 18 } else { mx };
            ui.c.rect(mx - wide / 2 - 6, y - 3, wide + 12, 13, fade(BLACK, 0.8));
            ui.c.centred(mx, y, 1, t.ink, &t.words);
        }
    }

    fn age(&mut self, dt: f32) {
        for n in &mut self.numbers { n.age += dt; n.at.y += dt * 0.9 * (1.0 - n.age).max(0.0) }
        self.numbers.retain(|n| n.age < 1.0);
        for t in &mut self.toasts { t.age += dt }
        self.toasts.retain(|t| t.age < 4.0);
        if let Some(t) = self.tales.first_mut().filter(|t| t.3 > 0.0 || self.calm > CALM_FOR) { t.3 += dt; if t.3 > tale_seconds(t.1) { self.tales.remove(0); } }
        for t in &mut self.got { t.age += dt }
        self.got.retain(|t| t.age < 3.6);
        for s in &mut self.said { s.age += dt }
        self.said.retain(|s| s.age < s.long);
        for c in &mut self.captions { c.1 += dt }
        self.captions.retain(|c| c.1 < 2.5);
        for h in &mut self.hurts { h.1 += dt }
        self.hurts.retain(|h| h.1 < 1.2);
        self.hit.0 += dt;
        (self.chain.1, self.chain.2) = (self.chain.1 - dt, self.chain.2 + dt);
        for f in &mut self.fell { f.age += dt }
        self.fell.retain(|f| f.age < 2.6);
        self.rounds.1 *= (-14.0 * dt).exp();
        // It swings back rather than creeping.
        self.knock *= -(-16.0 * dt).exp();
        if self.knock.length() < 0.5 { self.knock = Vec2::ZERO }
        self.red *= (-2.6 * dt).exp();
        self.parry *= (-5.0 * dt).exp();
        if let Some(b) = &mut self.banner { b.2 += dt; if b.2 > BANNER_SECONDS { self.banner = None } } else if let Some(f) = &mut self.found { f.1 += dt; if f.1 > BANNER_SECONDS { self.found = None } }
        self.calm = if self.banner.is_some() || self.found.is_some() { 0.0 } else { self.calm + dt };
        if let Some(p) = &mut self.page { p.1 += dt; if p.1 > 14.0 { self.page = None } }
    }
}

/// For how long the big words in the middle are there.
const BANNER_SECONDS: f32 = 4.2;
/// Metres from a great one, and from one as tall as a house, within which one is in a fight with it.
const FIGHTS: (f32, f32) = (40.0, 80.0);
/// How tall the name of a place just found is, with what is below it.
const FOUND_TALL: i32 = 38;
/// Between what is said in the world and the edge of the screen.
const SAID_EDGE: i32 = 14;

/// Where the panel of a tale is, as from where, how far across and how tall. Never through the big words in the middle.
fn tale_box(words: &str, (w, h): (i32, i32), banner: bool) -> [i32; 3] {
    let long = 232.min(w / 2 - 30);
    let tall = 26 + wrap(words, long - 22).len() as i32 * 11;
    [(h / 2 - tall / 2 - 8).max(if banner { h / 4 + 38 } else { 0 }), long, tall]
}

/// How far below the little map the lines on what there is to do reach.
const AIMS_TALL: i32 = 70;

/// The middle of what somebody says in the world, `wide` across: on the screen, and beside the panel of a tale.
fn said_at(x: i32, [y, wide, tall]: [i32; 3], w: i32, told: Option<[i32; 3]>) -> i32 {
    // At the top right are the little map and what there is to do, and both are written over whatever is there.
    let right = if y < LITTLE + AIMS_TALL { LITTLE + SAID_EDGE + 16 } else { SAID_EDGE };
    let x = x.clamp(wide / 2 + SAID_EDGE, (w - wide / 2 - right).max(wide / 2 + SAID_EDGE));
    told.filter(|t| y < t[0] + t[2] && y + tall > t[0]).map_or(x, |t| x.max(12 + t[1] + SAID_EDGE + wide / 2))
}

/// How tall the list of the day is, and how much at the bottom right the gun or the dials of a car take.
const DAY_LIST: i32 = 44;
const DIALS: i32 = 62;

/// Arrows toward whoever is after one and not in sight: how far off they may be (m), how far from the middle of the picture the
/// arrows are as a share of it, how large they are far off and near by, how many there are at the most, and how near to each
/// other (rad) two of them become one.
const COMERS_TO: f32 = 34.0;
const COMERS_OUT: (f32, f32) = (0.15, 0.22);
const COMERS_SIZE: (f32, f32) = (7.0, 14.0);
const COMERS_MOST: usize = 5;
const COMERS_ONE: f32 = 0.22;

/// Who is coming: a red arrow for each that cannot be seen, and a small one over the head of each that can.
fn comers(c: &mut canvas::Canvas, look: &Look, g: &Game, now: f32, marks: bool) {
    let eye = look.eye;
    let mut all: Vec<_> = g.foes.iter().filter(|f| f.alive() && f.wild() && f.hunts()).map(|f| (f.at.distance(g.hero.at), f)).filter(|(far, _)| *far < COMERS_TO).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut drawn: Vec<f32> = Vec::new();
    for (far, f) in all {
        let near = 1.0 - far / COMERS_TO;
        let head = f.head().0 + Vec3::Y * 0.3;
        if let Some((x, y)) = look.at(head).filter(|(x, y)| *x > 4 && *x < look.w - 4 && *y > 4 && *y < look.h - 4) {
            // Before a blow there is another mark in its place.
            if marks && f.mood == Mood::Wind { continue }
            for i in 0..3 { c.rect(x - 2 + i, y - 3 + i, 5 - i * 2, 1, fade(BAD, 0.45 + 0.5 * near)) }
            continue;
        }
        if drawn.len() >= COMERS_MOST { continue }
        let (to, ahead, across) = (f.at - eye.at, flat(eye.yaw), eye.turn.mul_vec3(Vec3::X));
        let a = (to.x * across.x + to.z * across.z).atan2(to.x * ahead.x + to.z * ahead.y);
        if drawn.iter().any(|b| (a - b).sin().abs() < COMERS_ONE && (a - b).cos() > 0.0) { continue }
        drawn.push(a);
        let way = (a.sin(), -a.cos());
        // Right behind one it beats.
        let beats = if near > 0.7 { 0.75 + 0.25 * (now * 12.0).sin() } else { 1.0 };
        let (x, y) = (look.w as f32 * (0.5 + way.0 * COMERS_OUT.0), look.h as f32 * 0.5 + way.1 * COMERS_OUT.1 * look.h as f32);
        let long = COMERS_SIZE.0 + (COMERS_SIZE.1 - COMERS_SIZE.0) * near;
        for (grown, ink) in [(2.0, fade(BLACK, 0.5)), (0.0, fade(BAD, (0.5 + 0.5 * near) * beats))] {
            let mut k = -grown;
            while k < long + grown * 0.5 {
                let wide = (k + grown) * 0.62;
                let p = |s: f32| ((x - way.0 * k - way.1 * s) as i32, (y - way.1 * k + way.0 * s) as i32);
                c.line(p(wide), p(-wide), ink);
                k += 0.5;
            }
        }
    }
}


/// Lines that end at the right edge, on a dark ground: a bright sign may be behind them.
pub fn beside(c: &mut canvas::Canvas, right: i32, y: i32, lines: &[(Ink, String)]) {
    let lines: Vec<_> = lines.iter().filter(|l| !l.1.is_empty()).collect();
    let wide = lines.iter().map(|l| canvas::width(&l.1)).max().unwrap_or(0) + 8;
    c.rect(right + 4 - wide, y - 3, wide, lines.len() as i32 * 10 + 4, fade(BLACK, 0.7));
    for (n, (ink, words)) in lines.iter().enumerate() { c.right(right, y + n as i32 * 10, 1, *ink, words) }
}

/// How far to either side the compass shows, in radians.
const COMPASS: f32 = 1.25;
/// Pixels across the bar under the errand that is followed.
const QUEST_BAR: i32 = 96;
/// Pixels across the little map.
const LITTLE: i32 = 92;

struct Look<'a> { eye: &'a Eye, w: i32, h: i32 }
impl Look<'_> {
    fn at(&self, p: Vec3) -> Option<(i32, i32)> {
        self.eye.on_screen(p, self.w as f32 / self.h as f32).map(|p| ((p.x * self.w as f32) as i32, (p.y * self.h as f32) as i32))
    }
    /// The same, but held at the edge of the screen when it is not in sight.
    fn kept(&self, p: Vec3, edge: i32) -> (i32, i32, bool) {
        if let Some((x, y)) = self.at(p) && x > edge && y > edge && x < self.w - edge && y < self.h - edge - 40 { return (x, y, true) }
        let d = self.eye.turn.inverse() * (p - self.eye.at);
        let v = Vec2::new(d.x, -d.y).normalize_or(Vec2::Y);
        let v = if d.z > 0.0 && v.y.abs() < 0.2 { Vec2::new(v.x.signum(), 0.2).normalize() } else { v };
        let k = ((self.w / 2 - edge) as f32 / v.x.abs().max(1e-3)).min((self.h / 2 - edge - 24) as f32 / v.y.abs().max(1e-3));
        (self.w / 2 + (v.x * k) as i32, self.h / 2 + (v.y * k) as i32, false)
    }
}

#[allow(clippy::too_many_lines)]
pub fn draw(ui: &mut Ui, hud: &mut Hud, play: &mut Play, eye: &Eye, o: &mut Options, d: &Devices, dt: f32, now: f32) {
    let Some(g) = &play.game else { return };
    play.desk.atlas.tick(g, dt);
    hud.age(dt);
    let (w, h) = (ui.c.w, ui.c.h);
    let look = Look { eye, w, h };
    let hero = &g.hero;
    let l = &hero.life;
    let c = &mut ui.c;
    let (mx, my) = (w / 2, h / 2);

    let part = oz_core::cost::part("  p:signs");
    // ---- How badly it hurts, round the edge ----
    let low = (1.0 - l.health / (hero.most() * 0.35)).clamp(0.0, 1.0);
    let edge = (hud.red * 0.8).max(low * (0.35 + 0.15 * (now * 4.0).sin())).min(0.85);
    let cold = (1.0 - l.warmth / 30.0).clamp(0.0, 1.0) * 0.4;
    for (share, ink) in [(edge, [150, 14, 10, 255]), (cold, [150, 196, 226, 255])] {
        if share > 0.02 { for k in 0..22 { let i = fade(ink, share * (1.0 - k as f32 / 22.0).powi(2) * 0.5); c.rect(k, k, w - 2 * k, 1, i); c.rect(k, h - 1 - k, w - 2 * k, 1, i); c.rect(k, k + 1, 1, h - 2 * k - 2, i); c.rect(w - 1 - k, k + 1, 1, h - 2 * k - 2, i) } }
    }

    if hero.resting || hero.down.is_some() {
        let k = if hero.down.is_some() { 0.45 } else if g.sleeping { 0.8 } else { 0.35 };
        c.rect(0, 0, w, h, fade([4, 4, 8, 255], k));
    }

    // ---- Marks in the world: friends, pings, marks, errands ----
    let signs = if play.film.spare { Vec::new() } else { signs::pressing(&signs::all(g), hero.at) };
    // While a tale is told, its title stands there and nowhere else.
    let told = hud.tales.first().filter(|t| t.3 > 0.0).map(|t| tale_box(t.1, (w, h), hud.banner.is_some()));
    let titled = |s: &signs::Sign| told.is_some() && matches!(s.look, Of::Errand { story: true, .. });
    // Where the names of friends are: how far off something is goes above it there.
    let named: Vec<(i32, i32)> = signs.iter().filter(|s| matches!(s.look, Of::Mate { down: false })).filter_map(|s| look.at(s.at + Vec3::Y * s.over())).collect();
    let mut under_eye: Option<(i32, String, Ink)> = None;
    for s in &signs {
        let far = s.at.distance(hero.at);
        if far > s.stands() || matches!(s.look, Of::Errand { .. } | Of::Way { .. } | Of::Camp | Of::Car) && far < 8.0 { continue }
        let over = s.at + Vec3::Y * s.over();
        if let Of::Mate { down: false } = s.look {
            if o.n(Set::Names) == 0 && far > 30.0 { continue }
            let (x, y, seen) = look.kept(over, 16);
            // One who is not in sight is at the edge of the screen, while they are near enough to matter.
            if !seen { if far > 7.0 { signs::draw(c, s, x, y, None, 0.8, now); c.centred(x, y + 7, 1, fade(s.ink, 0.8), &distance(far)) } continue }
            let health = g.mates.iter().find(|m| m.id == s.who).map_or(1.0, |m| m.pose.health.clamp(0.0, 1.0));
            let k = if far < 60.0 { 1.0 } else { 0.75 };
            c.centred(x, y - 13, 1, fade(s.ink, k), &s.name);
            if far < 40.0 { c.rect(x - 15, y - 4, 30, 4, fade(BLACK, 0.7)); c.rect(x - 14, y - 3, (28.0 * health) as i32, 2, if health < 0.3 { BAD } else { GOOD }) } else { c.centred(x, y - 3, 1, fade(s.ink, 0.75), &distance(far)) }
            continue;
        }
        let must = matches!(s.look, Of::Way { mine: true } | Of::Ping { .. } | Of::Mate { .. } | Of::Errand { followed: true, .. });
        let (x, y, seen) = look.kept(over, 18);
        if !seen && !must { continue }
        let near_eye = (x - mx).abs().max((y - my).abs());
        let share = if must || near_eye < 60 { 1.0 } else { 0.6 };
        signs::draw(c, s, x, y, None, share, now);
        if let Of::Mate { down: true } = s.look {
            let left = g.mates.iter().find(|m| m.id == s.who).and_then(|m| m.pose.down).unwrap_or(0.0);
            c.centred(x, y + 13, 1, BAD, &format!("{} {left:.0}", s.name));
        } else { let meets = named.iter().any(|n| (n.0 - x).abs() < 40 && (n.1 - 9 - (y + 11)).abs() < 14); c.centred(x, if meets { y - 18 } else { y + 8 }, 1, fade(s.ink, share), &distance(far)) }
        if near_eye < 40 && !titled(s) && under_eye.as_ref().is_none_or(|u| u.0 > near_eye) && !matches!(s.look, Of::Mate { .. }) { under_eye = Some((near_eye, s.name.clone(), s.ink)); if near_eye < 26 { c.centred(x, y + 18, 1, fade(s.ink, 0.9), &s.name) } }
    }
    for s in &hud.said {
        let far = s.at.distance(hero.at);
        if far > 45.0 { continue }
        if let Some((x, y)) = look.at(s.at) {
            let lines = wrap(&s.words, 190);
            let shown = ((s.age * 42.0) as usize).max(1);
            let mut left = shown;
            let wide = lines.iter().map(|l| canvas::width(l)).max().unwrap_or(10);
            // Under the compass and the clock, never over them.
            let y0 = (y - lines.len() as i32 * 10 - 6).clamp(UNDER_CLOCK, h - 90);
            let x = said_at(x, [y0 - 4, wide, lines.len() as i32 * 10 + 6], w, told);
            c.rect(x - wide / 2 - 5, y0 - 4, wide + 10, lines.len() as i32 * 10 + 6, fade(BLACK, 0.66));
            for (n, line) in lines.iter().enumerate() { let t: String = line.chars().take(left).collect(); left = left.saturating_sub(line.len()); c.text(x - wide / 2, y0 + n as i32 * 10, 1, PALE, &t) ; }
        }
    }
    drop(part);
    let part = oz_core::cost::part("  p:middle");
    // ---- Whatever is being looked at that would rather one did not ----
    let counted = g.pastime.is_some() || g.bout.is_some() && hero.at.distance(crate::sim::pit::MIDDLE) < 45.0;
    let dir = eye.dir();
    let aimed = g.foes.iter().filter(|f| f.alive() && f.wild()).map(|f| (f, f.middle() - eye.at)).filter(|(f, v)| { let far = v.length(); far < 60.0 && v.normalize_or_zero().dot(dir) > (1.0 - (f.kind.facts().wide.max(0.4) / far.max(1.0)).powi(2)).min(0.9995) }).min_by(|a, b| a.1.length().total_cmp(&b.1.length()));
    let aimed = aimed.filter(|(f, _)| g.places.sees(eye.at, f.middle())).map(|(f, _)| f);
    // What is left of a great one is seen for as long as the fight goes on, wherever one looks.
    let fought = || g.foes.iter().filter(|f| f.alive() && f.wild() && f.hunts() && f.kind.facts().great).map(|f| (f, f.at.distance(hero.at))).filter(|(f, far)| *far < if f.kind.giant() { FIGHTS.1 } else { FIGHTS.0 }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(f, _)| f);
    // Its name stands there large when one meets it: the bar waits until that is gone.
    if let Some(f) = aimed.or_else(fought).filter(|_| hud.banner.is_none()) {
        let facts = f.kind.facts();
        let wide = if facts.great { 220 } else { 110 };
        // Under the clock of whatever is being played.
        let y = if counted { 92 } else { 46 } + if hud.found.is_some() { FOUND_TALL } else { 0 };
        let name = f.twist.map_or(facts.name.to_string(), |t| format!("{} {}", t.name(), facts.name));
        c.centred(mx, y, 1, if f.level > l.level + 2 { BAD } else { PALE }, &format!("{name}   {}", f.level));
        c.bar(mx - wide / 2, y + 11, wide, 3, f.health / f.most, [214, 70, 52, 255]);
        // Where it will lose its temper.
        if facts.great { for share in crate::sim::foe::FURIES { c.rect(mx - wide / 2 + (wide as f32 * share) as i32, y + 10, 1, 5, BLACK) } }
        if facts.plate > 0.0 && f.plate > 0.0 { c.bar(mx - wide / 2, y + 17, wide, 1, f.plate, PLATE) }
        c.bar(mx - wide / 2, y + 16 + if f.plate > 0.0 { 5 } else { 0 }, wide, 1, f.mind.shake / facts.poise.max(1.0), [255, 214, 90, 255]);
    }
    if o.on(Set::Marks) {
        // Who is about to strike, how, and when: over their head, or at the edge of what one sees.
        for f in g.foes.iter().filter(|f| f.alive() && f.wild() && f.mood == Mood::Wind) {
            let Some(a) = f.attack() else { continue };
            let (Some(omen), far) = (a.how.omen(), f.at.distance(hero.at)) else { continue };
            let head = f.head().0;
            if far > if a.how.far_off() { a.from.max(MARKS_TO) + f.kind.facts().tall } else { MARKS_TO } || far > MARKS_NEAR && !g.places.sees(eye.at, head) { continue }
            let (along, left) = ((f.t / a.wind).clamp(0.0, 1.0), a.wind - f.t);
            let size = if far < MARKS_NEAR { 2.0 } else { 1.5 };
            match look.at(head + Vec3::Y * (0.32 * (f.kind.facts().tall / 1.8).clamp(0.6, 3.0))).filter(|(x, _)| *x > 6 && *x < w - 6) {
                Some((x, y)) => omens::mark(c, x as f32, (y as f32).clamp(50.0, h as f32 - 60.0), omen, along, left, size),
                None => {
                    let to = head - eye.at;
                    let across = eye.turn.mul_vec3(Vec3::X);
                    let a = (to.x * across.x + to.z * across.z).atan2(to.x * flat(eye.yaw).x + to.z * flat(eye.yaw).y);
                    let way = (a.sin(), -a.cos());
                    omens::aside(c, mx as f32 + way.0 * MARKS_OUT.0 * w as f32, my as f32 + way.1 * MARKS_OUT.1 * h as f32, way, omen, left, size);
                }
            }
        }
    }
    if o.on(Set::Comers) && hero.down.is_none() { comers(c, &look, g, now, o.on(Set::Marks)) }
    // The ring one has to go through next: how far it is, over it, or an arrow that says which way to turn.
    if let Some(ring) = g.next_ring() {
        let top = g.places.ground(ring.x, ring.z) + RING_TOP;
        let far = format!("{:.0} M", ring.distance(hero.at));
        match look.at(Vec3::new(ring.x, top, ring.z)).filter(|(x, _)| *x > RING_EDGE && *x < w - RING_EDGE) {
            Some((x, y)) => {
                let y = y.clamp(UNDER_CLOCK + 22, h - 90);
                for i in 0..6 { c.rect(x - 6 + i, y - 6 + i, 13 - i * 2, 1, RING_INK) }
                c.centred(x + 1, y - 17, 1, BLACK, &far);
                c.centred(x, y - 18, 1, RING_INK, &far);
            }
            None => {
                let (to, ahead) = (ring - eye.at, flat(eye.yaw));
                let across = eye.turn.mul_vec3(Vec3::X);
                let a = (to.x * across.x + to.z * across.z).atan2(to.x * ahead.x + to.z * ahead.y);
                let way = (a.sin(), -a.cos());
                let (x, y) = (mx as f32 + way.0 * MARKS_OUT.0 * w as f32, my as f32 + way.1 * MARKS_OUT.1 * h as f32);
                for i in 0..RING_ARROW * 2 {
                    let k = i as f32 * 0.5;
                    let p = |s: f32| ((x - way.0 * k - way.1 * k * s) as i32, (y - way.1 * k + way.0 * k * s) as i32);
                    c.line(p(0.8), p(-0.8), RING_INK);
                }
                let (tx, ty) = ((x - way.0 * 26.0) as i32, (y - way.1 * 22.0) as i32 - 3);
                c.centred(tx + 1, ty + 1, 1, BLACK, &far);
                c.centred(tx, ty, 1, RING_INK, &far);
            }
        }
    }
    for n in &hud.numbers { if let Some((x, y)) = look.at(n.at) {
        // Large and white for a moment, then as large as it is; it jumps, and falls as it goes.
        let k = 1.0 - (n.age - 0.6).max(0.0) / 0.4;
        let size = n.size + i32::from(n.age < 0.07);
        let ink = if n.age < 0.05 { [255, 255, 255, 255] } else { n.ink };
        let hop = (n.age * 34.0 - n.age * n.age * 60.0) as i32;
        let (x, mut y) = (x + (n.drift * n.age * 14.0) as i32, y - hop - (size - n.size) * 4);
        // Out of the sights, whatever is looked at: over them if it would be in them.
        if (x - mx).abs() < SIGHTS_CLEAR.0 && (y - my).abs() < SIGHTS_CLEAR.1 { y = my - SIGHTS_CLEAR.1 }
        let k = k * (1.0 - 0.45 * play.aims);
        for (dx, dy) in [(1, 1), (-1, 0), (1, 0), (0, -1), (0, 1)] { c.centred(x + dx, y + dy, size, fade(BLACK, k * 0.7), &n.words) }
        c.centred(x, y, size, fade(ink, k), &n.words);
    } }
    // ---- What fell, and how many in a row ----
    for (n, f) in hud.fell.iter().rev().enumerate() {
        let k = (1.0 - (f.age - 1.8).max(0.0) / 0.8) * (f.age * 10.0).min(1.0) * (1.0 - n as f32 * 0.22);
        // To the left of the middle, where neither a prompt nor a card comes.
        let x = mx - 62 - canvas::width(&f.words) - ((1.0 - (f.age * 9.0).min(1.0)) * 26.0) as i32;
        let y = my + n as i32 * 11 - 4;
        for i in 0..5 { c.dot(x + i, y + 1 + i, fade(f.ink, k)); c.dot(x + 4 - i, y + 1 + i, fade(f.ink, k)) }
        c.text(x + 10, y, 1, fade(f.ink, k), &f.words);
    }
    if hud.chain.0 > 1 && hud.chain.1 > 0.0 {
        let (many, left, since) = hud.chain;
        let (x, y) = (mx - 92, my - 36);
        let k = left.min(1.0);
        let size = 2 + i32::from(since < 0.09);
        let hot = mix(AMBER, BAD, (many as f32 / 9.0).min(1.0));
        let words = format!("X{many}");
        c.right(x + 41, y + 1 - size * 2, size, fade(BLACK, k * 0.8), &words);
        c.right(x + 40, y - size * 2, size, fade(if since < 0.06 { [255, 255, 255, 255] } else { hot }, k), &words);
        c.right(x + 40, y + 15, 1, fade(PALE, k * 0.85), CHAINS[(many as usize - 2).min(CHAINS.len() - 1)]);
        c.rect(x + 40 - (44.0 * left / CHAIN) as i32, y + 25, (44.0 * left / CHAIN) as i32, 1, fade(hot, k));
    }
    // ---- Going fast ----
    let fast = g.my_car().map_or_else(|| (Vec2::new(hero.vel.x, hero.vel.z).length() - 7.5) / 9.0, |car| (car.pace().abs() - 16.0) / 20.0).clamp(0.0, 1.0) * o.part(Set::Shake);
    if fast > 0.02 {
        for n in 0..(fast * 22.0) as i32 {
            // Each lasts a moment, and comes back somewhere else.
            let beat = now * 7.0 + n as f32 * 0.618;
            let (turn, k) = ((beat.floor() * 2.4 + n as f32 * 1.7) % std::f32::consts::TAU, beat.fract());
            let (s, t) = turn.sin_cos();
            let on = |r: f32| (mx + (s * r * w as f32 * 0.6) as i32, my - (t * r * h as f32 * 0.6) as i32);
            c.line(on(0.72 + 0.3 * k), on(0.80 + 0.36 * k), fade(PALE, 0.16 * fast * (1.0 - k)));
        }
    }

    // ---- The middle ----
    let seated = hero.seat.is_some_and(|s| s.1 == 0);
    if hero.down.is_none() && !hero.resting && !seated && g.task.is_none() && g.fiddle.is_none() && play.build.is_none() {
        let gun = matches!(l.hand, Hand::Gun(_)) && hero.gun().is_some();
        if gun && play.aims > THROUGH_TUBE && hero.gun().is_some_and(|(g, _)| g.has_tube()) { tube(c, (play.aims - THROUGH_TUBE) / (1.0 - THROUGH_TUBE)) } else if gun {
            let aim = play.aims;
            let r = ((g.spread().tan() / (eye.fov.to_radians() / 2.0).tan()) * h as f32 / 2.0).max(2.0) as i32 + 2 + (play.opens * OPENS_BY) as i32;
            let i = fade(PALE, 0.85 * (1.0 - aim * 1.2).max(0.0));
            for (dx, dy, vw, vh) in [(-r - 4, 0, 4, 1), (r + 1, 0, 4, 1), (0, -r - 4, 1, 4), (0, r + 1, 1, 4)] { c.rect(mx + dx + 1, my + dy + 1, vw, vh, fade(BLACK, 0.5 * (1.0 - aim))); c.rect(mx + dx, my + dy, vw, vh, i) }
            if aim < 0.7 { c.dot(mx, my, i) }
            // The dot of a sight that has one.
            if aim > 0.8 && hero.gun().is_some_and(|(g, _)| g.parts[oz_core::arsenal::slot::OPTIC] > 0) { let red = [255, 70, 48, 255]; c.rect(mx - 1, my - 1, 3, 3, fade(red, 0.35)); c.dot(mx, my, red) }
        } else { c.rect(mx - 1, my - 1, 2, 2, fade(PALE, 0.7)) }
        let (long_seen, r, long, thick) = if hud.hit.2 { (0.34, 9.0, 8, true) } else if hud.hit.1 { (0.22, 7.0, 6, true) } else { (0.15, 5.0, 4, false) };
        if hud.hit.0 < long_seen {
            // It is there at once, larger than it stays, and draws together.
            let k = 1.0 - hud.hit.0 / long_seen;
            let i = fade(if hud.hit.2 { BAD } else if hud.hit.1 { [255, 214, 90, 255] } else { PALE }, k);
            let r = (r * (0.55 + 0.75 * k * k)) as i32 + 1;
            for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let line = |c: &mut canvas::Canvas, by: i32, i| c.line((mx + sx * r + by, my + sy * r), (mx + sx * (r + long) + by, my + sy * (r + long)), i);
                line(c, sx, fade(BLACK, k * 0.6));
                if thick { line(c, -sx, i) }
                line(c, 0, i);
            }
        }
        // Reloading, round the middle.
        if let (Some(t), Some((gun, _))) = (hero.arms.reload, hero.gun()) { let k = t / gun.stats.reload.max(0.1); c.rect(mx - 20, my + 18, 40, 2, fade(BLACK, 0.7)); c.rect(mx - 20, my + 18, (40.0 * k.clamp(0.0, 1.0)) as i32, 2, PALE) }
    }
    for (from, age) in &hud.hurts {
        let to = *from - eye.at;
        let a = (to.x * eye.turn.mul_vec3(Vec3::X).x + to.z * eye.turn.mul_vec3(Vec3::X).z).atan2(to.x * flat(eye.yaw).x + to.z * flat(eye.yaw).y);
        for k in -6..=6 { let b = a + k as f32 * 0.045; for r in 0..4 { let r = 62.0 + r as f32; c.dot(mx + (b.sin() * r) as i32, my - (b.cos() * r) as i32, fade(BAD, (1.0 - age / 1.2) * (1.0 - (k as f32).abs() / 8.0))) } }
    }

    if play.film.spare { return }
    drop(part);
    let part = oz_core::cost::part("  p:compass");
    // ---- The compass, the hour ----
    let cw = 300.min(w - 260);
    for k in 0..cw { let i = fade(BLACK, 0.62 * (1.0 - ((k - cw / 2).abs() as f32 / (cw / 2) as f32).powi(3))); c.rect(mx - cw / 2 + k, 5, 1, 16, i) }
    let turned = |a: f32| (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let across = |a: f32| mx + (a / COMPASS * cw as f32 / 2.0) as i32;
    for n in 0..24 {
        let a = turned((n as f32 * 15.0).to_radians() + eye.yaw);
        if a.abs() > COMPASS { continue }
        let (x, k) = (across(a), 1.0 - (a / COMPASS).powi(2) * 0.8);
        match n { 0 => { c.bold(x - 2, 9, 1, fade([236, 110, 88, 255], k), "N") } 6 => c.centred(x, 9, 1, fade(PALE, k), "E"), 12 => c.centred(x, 9, 1, fade(PALE, k), "S"), 18 => c.centred(x, 9, 1, fade(PALE, k), "W"), n if n % 3 == 0 => c.rect(x, 11, 1, 5, fade(DIM, k)), _ => c.rect(x, 13, 1, 2, fade(DIM, k * 0.8)) };
    }
    // The same signs as on the map, where they are from here.
    let mut ahead: Option<(f32, &signs::Sign)> = None;
    for s in &signs {
        let far = Vec2::new(s.at.x - eye.at.x, s.at.z - eye.at.z).length();
        if !s.keeps() && far > 450.0 || far < 2.0 { continue }
        let a = turned((s.at.x - eye.at.x).atan2(-(s.at.z - eye.at.z)) + eye.yaw);
        if a.abs() > COMPASS && !s.keeps() { continue }
        let x = across(a.clamp(-COMPASS, COMPASS) * 0.97);
        let k = if a.abs() > COMPASS { 0.6 } else if s.keeps() { 1.0 } else { 0.85 };
        signs::draw(c, s, x, 13, None, k, now);
        let up = s.at.y - hero.at.y;
        if far < 90.0 && up.abs() > signs::STOREY && s.keeps() { for n in 0..3 { c.rect(x - 2 + n, if up > 0.0 { 4 - n + 1 } else { 21 + n }, 5 - 2 * n, 1, PALE) } }
        if a.abs() < 0.09 && !matches!(s.look, Of::Foe(_)) && !titled(s) && ahead.is_none_or(|b| b.0 > a.abs()) { ahead = Some((a.abs(), s)) }
    }
    c.rect(mx, 20, 1, 3, PALE);
    if let Some((_, s)) = ahead { c.centred(mx, 35, 1, s.ink, &format!("{}  {}", s.name, distance(s.at.distance(hero.at)))) }
    let phase = g.phase();
    let left = g.until();
    let time = format!("{}:{:02}", (left / 60.0) as i32, (left % 60.0) as i32);
    let clock = if phase.curfew() { format!("{}   GONE IN {time}", g.tonight().facts().name) } else if left < crate::sim::black::SOON { format!("{}   {} N   {time}", g.tonight().facts().name, distance(crate::sim::black::off(g.clock, hero.at).0 as f32)) } else { format!("CLEAR {time}") };
    let alarm = left < 90.0 || phase != Phase::Grey;
    c.centred(mx, 25, 1, if alarm { mix(night_ink(g.tonight()), PALE, (now * 3.0).sin() * 0.5 + 0.5) } else { fade(DIM, 0.9) }, &clock);

    // The last seconds of it are counted, and it says what there is still time for.
    if let Some(left) = super::dread::counts(g) && hero.down.is_none() {
        let beat = 1.0 - left.fract();
        let y = h / 4 - 8;
        c.centred(mx, y, if beat < 0.25 { 5 } else { 4 }, fade(BAD, 1.0 - 0.6 * beat), &format!("{}", left.ceil() as i32));
        let words = if hero.seat.is_some() { "DRIVE SOUTH. DO NOT STOP." } else if g.places.roofed(hero.at) { "SHUT THE DOORS. KEEP AWAY FROM THE WINDOWS." } else { "GET INSIDE." };
        c.centred(mx, y + 46, 1, PALE, words);
    }

    drop(part);
    let part = oz_core::cost::part("  p:below");
    // ---- One's own state, bottom left ----
    let (kx, ky) = (hud.knock.x as i32, hud.knock.y as i32);
    let x = 12 + kx;
    let y = h - 72 + ky;
    hud.shown.0 += (l.health - hud.shown.0) * (1.0 - (-7.0 * dt).exp());
    c.rect(x - 4, y - 4, 156, 70, fade(BLACK, 0.42));
    if hero.guard_most() > 0.0 { c.bar(x, y, 146, 4, hero.guard / hero.guard_most(), PLATE); for k in 1..4 { c.rect(x + 146 * k / 4, y, 1, 4, fade(BLACK, 0.8)) } }
    c.rect(x - 1, y + 7, 148, 11, SHADE);
    c.rect(x, y + 8, (146.0 * (hud.shown.0 / hero.most()).clamp(0.0, 1.0)) as i32, 9, [255, 214, 170, 120]);
    c.rect(x, y + 8, (146.0 * (l.health / hero.most()).clamp(0.0, 1.0)) as i32, 9, if low > 0.0 { mix(BAD, [255, 120, 90, 255], (now * 5.0).sin() * 0.5 + 0.5) } else { [206, 74, 56, 255] });
    c.text(x + 4, y + 9, 1, PALE, &format!("{:.0}", l.health.ceil()));
    c.bar(x, y + 21, 146, 2, hero.breath / hero.breath_most().max(1.0), if hero.breath < 15.0 { BAD } else { [214, 206, 170, 255] });
    // How warm the fight has made one: a line that fills, and burns once it is full.
    if hero.heat > 1.0 {
        let hot = hero.hot > 0.0;
        let i = if hot { mix([255, 120, 40, 255], [255, 226, 150, 255], (now * 9.0).sin() * 0.5 + 0.5) } else { mix([150, 70, 40, 255], [255, 150, 60, 255], hero.heat / 100.0) };
        c.bar(x, y - 9, 146, 3, hero.heat / 100.0, i);
        c.text(x, y - 19, 1, i, if hot { "RUNNING HOT" } else { "HEAT" });
    }
    for (n, (v, name, i)) in [(l.charge, "CHARGE", [240, 200, 84, 255]), (l.warmth, "WARMTH", if l.warmth < 35.0 { COLD } else { [236, 140, 74, 255] })].into_iter().enumerate() {
        let xx = x + n as i32 * 76;
        let i = if v < 25.0 && (now * 3.0).fract() < 0.5 { BAD } else { i };
        c.sprite(xx, y + 27, 1, if n == 0 { &BOLT } else { &FLAME }, |b| match b { b'o' => mix(i, [255, 220, 110, 255], 0.5), b'O' => [255, 240, 190, 255], _ => i });
        c.text(xx + 11, y + 27, 1, if v < 25.0 { BAD } else { DIM }, name);
        c.bar(xx + 11, y + 36, 59, 2, v / 100.0, i);
    }
    let mut xx = x;
    let mut sign = |c: &mut canvas::Canvas, t: &str, i: Ink| { c.text(xx, y + 45, 1, i, t); xx += canvas::width(t) + 8 };
    if hero.roofed { sign(c, if hero.shelter > 0.85 { "SHUT TIGHT" } else if hero.shelter > 0.5 { "SHELTER" } else { "A ROOF" }, if hero.shelter > 0.85 { GOOD } else { DIM }) }
    // What the two bars do to one, in words: they do something from full to empty.
    use crate::sim::body::{BAD as BADLY, FULL, LOW as WANTING};
    if l.warmth < BADLY { sign(c, "FREEZING", BAD) } else if l.warmth < WANTING { sign(c, "COLD: NOTHING HEALS", BAD) }
    if l.charge < BADLY { sign(c, "NEARLY EMPTY", BAD) } else if l.charge < WANTING { sign(c, "HUNGRY: NOTHING HEALS", BAD) }
    if l.warmth >= FULL && l.charge >= FULL { sign(c, "AT YOUR BEST", GOOD) }
    if l.cheer > 0.0 { sign(c, "WELL FED", GOOD) }
    if l.tune > 0.0 { sign(c, "MUSIC", GOOD) }
    if hero.laden() { sign(c, "LADEN", BAD) }
    if Game::in_sanctuary(hero.at) { sign(c, "SAFE", AMBER) }
    // ---- The level, and how far it is to the next ----
    let full = (l.learned / level_next(l.level)).clamp(0.0, 1.0);
    if full > hud.learned.0 + 0.002 && hud.learned.1 < 0.5 { hud.learned.1 = 1.0 }
    // A new level begins at the left again.
    if full < hud.learned.0 - 0.02 { hud.learned.0 = 0.0 }
    hud.learned.0 += (full - hud.learned.0) * (1.0 - (-5.0 * dt).exp());
    hud.learned.1 = (hud.learned.1 - dt * 1.4).max(0.0);
    let glow = hud.learned.1;
    let badge = l.level.to_string();
    let wide = canvas::width(&badge) + 8;
    c.rect(x, y + 54, wide, 11, mix([96, 62, 26, 255], [255, 214, 120, 255], glow));
    c.text(x + 4, y + 56, 1, PALE, &badge);
    let (bar, long) = (x + wide + 3, 143 - wide);
    c.rect(bar, y + 57, long, 5, SHADE);
    c.rect(bar, y + 57, (long as f32 * full) as i32, 5, [255, 236, 180, 200]);
    c.rect(bar, y + 57, (long as f32 * hud.learned.0) as i32, 5, mix(AMBER, [255, 250, 220, 255], glow));
    for k in 1..5 { c.rect(bar + long * k / 5, y + 57, 1, 5, fade(BLACK, 0.55)) }
    if l.points > 0 { let words = if l.points == 1 { "A PERK TO CHOOSE".to_string() } else { format!("{} PERKS TO CHOOSE", l.points) }; c.text(x + 208, h - 23, 1, fade(GOOD, 0.7 + 0.3 * (now * 3.0).sin()), &words); }
    // An eye that opens the better one is seen.
    let ex = x + 172;
    let ey = h - 20;
    let open = (hero.seen * 5.0).round() as i32;
    let hunted = g.foes.iter().any(|f| f.wild() && f.alive() && f.hunts() && f.at.distance(hero.at) < 50.0);
    let ei = if hunted { BAD } else { mix(DIM, AMBER, hero.seen) };
    for k in -8..=8_i32 { let hgt = ((1.0 - (k as f32 / 8.0).powi(2)) * open as f32) as i32; c.dot(ex + k, ey - hgt, ei); c.dot(ex + k, ey + hgt, ei) }
    if open > 1 { c.disc(ex, ey, (open / 2).max(1), ei) }
    let loud = (hero.noise / 40.0).clamp(0.0, 1.0);
    for k in 0..4 { c.rect(ex + 14 + k * 3, ey + 3 - k, 2, 2 + k * 2, if loud * 4.0 > k as f32 { PALE } else { LINE }) }

    // ---- Those who are along, above it ----
    for (n, m) in g.mates.iter().enumerate() {
        let y = h - 114 - n as i32 * 24;
        let i = ink(m.paint);
        c.rect(x - 4, y - 3, 130, 21, fade(BLACK, 0.42));
        c.rect(x - 4, y - 3, 2, 21, if m.down { BAD } else { i });
        c.text(x + 2, y, 1, i, &m.name);
        let far = m.at.distance(hero.at);
        c.right(x + 122, y, 1, if m.down { BAD } else { DIM }, &if m.down { "DOWN".into() } else if m.pose.resting { "ASLEEP".into() } else { distance(far) });
        c.bar(x + 2, y + 11, 120, 3, m.pose.health, if m.pose.health < LOW { BAD } else { [206, 74, 56, 255] });
        if m.since > 2.0 { c.right(x + 122, y + 9, 1, DIM, "...") }
    }

    // ---- What is in the hands, bottom right ----
    if !seated {
        let (x, y) = (w - 12 + kx, h - 50 + ky);
        c.rect(x - 158, y - 6, 164, 52, fade(BLACK, 0.42));
        if hud.hand != Some(l.hand) { hud.hand = Some(l.hand); hud.taken = 2.6 }
        hud.taken -= dt;
        match hero.gun() {
            Some((gun, _)) => {
                let loaded = hero.loaded();
                let dry = loaded * 4 <= gun.stats.mag;
                // A shot makes the number jump and throws the picture back.
                if loaded != hud.rounds.0 { hud.rounds = (loaded, 1.0) }
                let jump = (hud.rounds.1 * 3.0 * o.part(Set::Shake)).round() as i32;
                c.bold(x - canvas::width(&loaded.to_string()) * 3 - 42, y - 1 - jump, 3, if hud.rounds.1 > 0.8 { [255, 255, 255, 255] } else if loaded == 0 { BAD } else if dry { AMBER } else { PALE }, &loaded.to_string());
                c.text(x - 38, y + 11, 1, DIM, &format!("/ {}", l.bag.has(gun.ammo)));
                c.text(x - 38, y, 1, element_ink(gun.element), gun.ammo.name().split(' ').next().unwrap_or(""));
                if hero.arms.jammed { c.right(x - 2, y - 18, 1, BAD, "JAMMED") }
                c.right(x - 2, y + 25, 1, fade(rare_ink(gun.seed.rare), 0.9), &super::ui::short(&gun.name, 26));
                play.desk.icons.item(c, &crate::sim::bag::Item::gun(gun.seed), [x - 156 - jump, y - 3 - jump / 2, 60, 26], 0.95);
            }
            None => { c.right(x - 2, y + 25, 1, rare_ink(hero.blade.seed.rare), &super::ui::short(&hero.blade.name, 26)); play.desk.icons.item(c, &l.blade, [x - 156, y - 3, 150, 26], 0.95) }
        }
        let have = l.bag.has(l.item);
        play.desk.icons.stuff(c, l.item, [x - 156, y + 31, 20, 13], if have > 0 { 1.0 } else { 0.35 });
        c.text(x - 132, y + 35, 1, if have > 0 { PALE } else { DIM }, &format!("{} {}", have, l.item.name()));
        c.right(x - 2, y + 35, 1, DIM, &name_buttons("{throw}", o, d));
    }
    // Everybody in it sees how it is doing, and who sits where. Who has a gun in hand has it under that.
    if let Some(car) = g.my_car() { car_plate(c, g, car, (w - 12, if seated { h - 56 } else { h - 122 }), (mx, my), now) }

    drop(part);
    let part = oz_core::cost::part("  p:little map");
    // ---- The little map ----
    let mut under = 34;
    if o.on(Set::Little) {
        let turns = o.n(Set::Little) == 2;
        let v = View { mid: Vec2::new(hero.at.x, hero.at.z), scale: if hero.seat.is_some() { 0.32 } else { 0.62 }, at: [w - LITTLE - 10, 8, LITTLE, LITTLE], yaw: if turns { eye.yaw } else { 0.0 }, round: true };
        let (x, y, r) = (v.at[0] + LITTLE / 2, v.at[1] + LITTLE / 2, LITTLE / 2);
        c.disc(x, y, r + 3, [10, 10, 14, 225]);
        play.desk.atlas.land(c, g, &v);
        c.ring(x as f32, y as f32, r as f32 + 1.0, 2.0, [66, 56, 48, 255]);
        for (n, name) in ["N", "E", "S", "W"].iter().enumerate() {
            let a = n as f32 * std::f32::consts::FRAC_PI_2 + v.yaw;
            let (lx, ly) = (x + (a.sin() * (r as f32 + 1.0)) as i32, y - (a.cos() * (r as f32 + 1.0)) as i32);
            if n == 0 { c.disc(lx, ly, 6, [150, 52, 40, 255]); c.centred(lx + 1, ly - 3, 1, PALE, name) } else { c.disc(lx, ly, 2, [150, 132, 110, 255]) }
        }
        signs::on_map(c, g, &play.desk.atlas, &v, &signs, None, eye.yaw, now);
        let k = g.places.at(hero.at);
        let place = k.and_then(|k| k.home(hero.at).map(|h| h.1.name.clone()).or_else(|| k.name.clone())).unwrap_or_else(|| g.places.world.land(crate::sim::world::chunk_of(hero.at)).name().into());
        beside(c, w - 10, LITTLE + 18, &[(PALE, place.chars().take(28).collect()), (if g.level_here() > l.level + 2 { BAD } else { DIM }, format!("LEVEL {}", g.level_here()))]);
        under = LITTLE + 44;
    }
    // The card of what is looked at has this corner to itself.
    let carded = hud.held_up.is_some() || play.build.is_none() && g.prompt().is_some_and(|p| matches!(p.what, crate::sim::deeds::Thing::Drop(id) if g.drops.iter().any(|x| x.id == id && matches!(x.what, Loot::Item(_)))));
    // What it is all for, wherever one is: how far the fire is, and home with what one carries.
    if !carded {
        let (step, left) = (g.fire_step(), g.embers_to_go());
        let has = g.carries();
        if has > 0 && !Game::in_sanctuary(hero.at) {
            beside(c, w - 10, under, &[(mix(AMBER, [255, 236, 180, 255], (now * 4.0).sin() * 0.5 + 0.5), if has == 1 { "CARRY THE EMBER HOME".into() } else { format!("CARRY {has} EMBERS HOME") }), (DIM, distance(hero.at.distance(crate::sim::ember::HEARTH)))]);
            under += 26;
        } else if step < SUNRISE && (Game::in_sanctuary(hero.at) || has > 0) {
            beside(c, w - 10, under, &[(AMBER, format!("THE GREAT FIRE  {step} OF {SUNRISE}")), (DIM, if has > 0 { "PUT IT INTO THE FIRE".to_string() } else { format!("{left} MORE EMBER{}. THE GREAT ONES KEEP THEM", if left == 1 { "" } else { "S" }) })]);
            under += 26;
        }
    }
    if let Some(b) = g.bout.filter(|_| hero.at.distance(crate::sim::pit::MIDDLE) < 45.0) {
        c.centred(mx, 40, 2, AMBER, &if b.wait > 0.0 { format!("ROUND {} IN {:.0}", b.round + 1, b.wait.ceil()) } else { format!("ROUND {}", b.round) });
        c.centred(mx, 58, 1, DIM, &if b.wait > 0.0 { format!("BEST: {}", g.best_round) } else { format!("{} LEFT", b.left) });
    }
    super::pastimes::hud(c, g, (mx, my), now);
    super::touch::hud(c, g, (mx, my), &|text| name_buttons(text, o, d), now);
    if let Some((show, t, won)) = g.reels {
        // Three windows, each still when its reel is.
        for (n, stop) in crate::sim::pit::REEL_STOPS.into_iter().enumerate() {
            let (x, y) = (mx - 87 + n as i32 * 60, my + 46);
            let still = t >= stop;
            let k = if still { usize::from(show[n]) } else { ((t * 17.0) as usize + n * 2) % crate::sim::pit::REELS.len() };
            let lit = t >= crate::sim::pit::REEL_STOPS[2] && won > 0;
            c.rect(x - 1, y - 1, 56, 24, if lit { AMBER } else { LINE });
            c.rect(x, y, 54, 22, if lit && (now * 8.0).fract() < 0.5 { [92, 60, 20, 255] } else { BLACK });
            c.centred(x + 27, y + 8, 1, if still { PALE } else { DIM }, crate::sim::pit::REELS[k]);
        }
    }
    if !carded && let Some((_, floors, climb)) = g.climbing() {
        let roof = climb.held >= floors;
        let left = match climb.left { 0 => "THEY ARE HERE SOMEWHERE".to_string(), n => format!("{n} OF THEM LEFT") };
        beside(c, w - 10, under, &[(BAD, if roof { "THE ROOF IS OPEN".into() } else { format!("FLOOR {} OF {floors} IS HELD", climb.held + 1) }), (DIM, if roof { "WHAT THEY KEEP IS UP THERE".into() } else { left })]);
        // How far up one is, as a stack of floors.
        for f in 0..i32::from(floors) { let n = i32::from(climb.held); c.rect(w - 22 - f * 7, under + 21, 5, 3, if f < n { GOOD } else if f == n { if (now * 2.0).fract() < 0.6 { BAD } else { DIM } } else { LINE }) }
        under += 32;
    }
    // The board of a halt, or what is called out in a train.
    if !carded && let Some((name, rows)) = g.timetable() {
        let mut lines = vec![(AMBER, name)];
        lines.extend(rows.into_iter().map(|r| (PALE, r)));
        beside(c, w - 10, under, &lines);
        under += lines.len() as i32 * 10 + 6;
    }
    if !carded && let Some(q) = g.followed().filter(|q| q.chapter.is_none() || told.is_none()) {
        beside(c, w - 10, under, &[(AMBER, q.name.clone()), (DIM, format!("{}  {}", q.line(), if q.at == Vec3::ZERO { String::new() } else { distance(q.at.distance(hero.at)) }))]);
        under += 26;
        // How much of it is done.
        if let Some((n, of)) = q.progress() { c.bar(w - 10 - QUEST_BAR, under - 5, QUEST_BAR, 2, f32::from(n) / f32::from(of.max(1)), GOOD); under += 3 }
    }
    hud.today -= dt;
    // With large words the list of the day may not fit above the gun and the dials; the pause page has it too.
    if !carded && under + DAY_LIST <= h - if hero.seat.is_some() { DIALS + 130 } else { DIALS } && (hud.today > 0.0 || Game::in_sanctuary(hero.at)) { under = super::pastimes::today(c, g, w - 10, under, hud.today > 0.0) }
    for e in g.events.iter().filter(|e| hud.held_up.is_none() && matches!(e.stage, Stage::Race(_) | Stage::Runs(_)) && e.at.distance(hero.at) < 400.0) {
        let (Stage::Race(s) | Stage::Runs(s)) = e.stage else { continue };
        let there = if matches!(e.stage, Stage::Race(_)) { format!("GET THERE: {}", distance(e.goal.distance(hero.at))) } else { String::new() };
        beside(c, w - 10, under, &[(BAD, format!("{} {s:.0}", e.facts().name)), (DIM, there)]);
        under += 24;
    }
    for (what, todo) in g.encounters.iter().filter(|e| hud.held_up.is_none() && (e.at.distance(hero.at) < 70.0 || e.who == Some(g.me))).filter_map(|e| g.encounter_lines(e)) {
        beside(c, w - 10, under, &[(AMBER, what), (PALE, todo)]);
        under += 24;
    }
    for (n, t) in hud.got.iter().rev().take(4).enumerate() {
        let k = (1.0 - (t.age - 2.8).max(0.0) / 0.8).min(t.age * 8.0);
        let words = if t.many > 0 { format!("+{} {}", t.many, t.words) } else { t.words.clone() };
        // It comes in past where it stays, and settles.
        let in_ = (t.age * 5.0).min(1.0);
        let off = ((1.0 - in_).powi(2) * 60.0 - (in_ * std::f32::consts::PI).sin() * 6.0) as i32;
        let (x, y) = (w - 10 + off, h - 80 - n as i32 * 16);
        let wide = canvas::width(&words) + 34;
        c.rect(x - wide, y - 4, wide + 4, 15, fade(BLACK, 0.5 * k));
        c.rect(x + 2, y - 4, 2, 15, fade(t.ink, k));
        c.right(x - 26, y, 1, if t.age < 0.12 { [255, 255, 255, 255] } else { fade(t.ink, k) }, &words);
        match t.what { Some(Loot::Heap(heap)) => play.desk.icons.stuff(c, heap.what, [x - 22, y - 3, 20, 13], k), Some(Loot::Item(i)) => play.desk.icons.item(c, &i, [x - 24, y - 3, 24, 13], k), None => {} }
    }
    let mut y = if counted { 74 } else { 62 };
    if hud.banner.is_none() && super::dread::counts(g).is_none() && hero.down.is_none() && let Some((name, t)) = &hud.found {
        let k = (t * 3.0).min(1.0).min((BANNER_SECONDS - t) * 1.6).clamp(0.0, 1.0);
        let size = if canvas::width(name) * 2 < w - 2 * (LITTLE + 24) { 2 } else { 1 };
        let top = if counted { y } else { 52 };
        let wide = (canvas::width(name) * size).max(canvas::width("ON THE MAP NOW")) + 24;
        c.rect(mx - wide / 2, top - 5, wide, FOUND_TALL - 4, fade(BLACK, 0.5 * k));
        c.rect(mx - wide / 2, top - 5, wide, 1, fade(AMBER, 0.7 * k));
        c.centred(mx, top, size, fade(AMBER, k), name);
        c.centred(mx, top + 19, 1, fade(PALE, k), "ON THE MAP NOW");
        y = top + FOUND_TALL;
    }
    for t in &hud.toasts {
        let k = (1.0 - (t.age - 3.2).max(0.0) / 0.8).min(t.age * 8.0);
        let wide = canvas::width(&t.words);
        c.rect(mx - wide / 2 - 6, y - 3, wide + 12, 13, fade(BLACK, 0.55 * k));
        c.centred(mx, y, 1, fade(t.ink, k), &t.words);
        y += 15;
    }
    for (n, (t, age, side)) in hud.captions.iter().enumerate() { let words = if *side < -0.35 { format!("< {t}") } else if *side > 0.35 { format!("{t} >") } else { t.clone() }; c.centred(mx, h - 60 - n as i32 * 11, 1, fade(PALE, 1.0 - (age - 1.8).max(0.0) / 0.7), &format!("[{words}]")) }
    if hero.down.is_none() && let Some((big, small, t, i)) = &hud.banner {
        let k = (t * 3.0).min(1.0).min((BANNER_SECONDS - t) * 1.6).clamp(0.0, 1.0);
        let y = h / 4;
        let size = if canvas::width(big) * 3 < w - 40 { 3 } else { 2 };
        let wide = (canvas::width(big) * size).max(canvas::width(small)) + 50;
        for r in 0..46 { c.rect(mx - wide / 2, y - 12 + r, wide, 1, fade(BLACK, k * 0.62 * (1.0 - ((r as f32 - 23.0) / 23.0).powi(2)))) }
        // The letters come apart from each other as it goes, and drop in one by one.
        let apart = (t * 1.3) as i32;
        let whole = canvas::width(big) * size + apart * (big.len() as i32 - 1);
        let mut x = mx - whole / 2;
        for (n, letter) in big.chars().enumerate() {
            let s = letter.to_string();
            let own = ((t - n as f32 * 0.025) * 6.0).clamp(0.0, 1.0);
            let drop = ((1.0 - own).powi(2) * -16.0) as i32;
            c.text(x + 1, y + 1 + drop, size, fade(BLACK, k * own), &s);
            c.text(x, y + drop, size, fade(if own < 1.0 { [255, 255, 255, 255] } else { *i }, k * own), &s);
            x += canvas::width(&s) * size + size + apart;
        }
        let line = ((wide / 2) as f32 * (1.0 - (1.0 - (t * 2.5).min(1.0)).powi(3))) as i32;
        c.rect(mx - line, y - 9, line * 2, 1, fade(*i, k * 0.7));
        c.rect(mx - line, y + 37, line * 2, 1, fade(*i, k * 0.7));
        c.centred(mx, y + 24, 1, fade(PALE, k), small);
    }
    if let Some((n, t)) = hud.page {
        let note = &NOTES[usize::from(n) % NOTES.len()];
        let sheet = 276.min(mx - 30);
        let lines: Vec<String> = wrap(note.text, sheet - 26);
        let k = (t * 4.0).min(1.0).min((14.0 - t) * 2.0);
        let (px, ph) = (14 - ((1.0 - k) * 300.0) as i32, 30 + lines.len() as i32 * 11);
        c.rect(px + 2, 42, sheet, ph, [0, 0, 0, 150]);
        c.rect(px, 40, sheet, ph, [206, 194, 164, 245]);
        c.bold(px + 12, 48, 1, [96, 44, 34, 255], note.title);
        for (i, line) in lines.iter().enumerate() { c.text(px + 12, 63 + i as i32 * 11, 1, [44, 40, 44, 255], line); }
    }

    if let Some((by, i, t)) = &mut hud.held_up {
        *t += dt;
        // It comes in from the side, and goes the same way.
        let k = (*t * 5.0).min((HELD_UP_SECONDS - *t) * 5.0).clamp(0.0, 1.0);
        let x = w - (176.0 * (1.0 - (1.0 - k).powi(3))) as i32;
        let y = LITTLE + 42;
        c.rect(x - 6, y, 180, 150, fade(BLACK, 0.86));
        c.right(x + 164, y + 6, 1, chart::ink(chart::paint_of(g, *by)), &format!("{} SHOWS YOU", g.name_of(*by)));
        card(c, &mut play.desk.icons, g, i, x, y + 18);
        if *t > HELD_UP_SECONDS { hud.held_up = None }
    }
    if let Some((title, words, radio, t)) = hud.tales.first() {
        // On the left, out of the way of whatever is being shot at.
        let [y, long, tall] = tale_box(words, (w, h), hud.banner.is_some());
        let lines = wrap(words, long - 22);
        let k = (t * 3.0).min((tale_seconds(words) - t) * 2.0).clamp(0.0, 1.0);
        let x = 12 - ((1.0 - k).powi(2) * 40.0) as i32;
        c.rect(x, y, long, tall, fade(BLACK, 0.68 * k));
        c.rect(x, y, 2, tall, fade(AMBER, k));
        c.text(x + 11, y + 7, 1, fade(AMBER, k), title);
        // A voice from far away has a line that jumps.
        if *radio { for n in 0..14 { let up = (((now * 13.0 + n as f32 * 1.7).sin() + (now * 7.3 + n as f32 * 2.9).sin()).abs() * if t * 34.0 < words.len() as f32 { 3.4 } else { 0.4 }) as i32; c.rect(x + long - 52 + n * 3, y + 10 - up, 2, 1 + up * 2, fade(AMBER, 0.8 * k)) } }
        let mut left = (t * 34.0) as usize;
        for (n, line) in lines.iter().enumerate() { let part: String = line.chars().take(left).collect(); left = left.saturating_sub(line.len()); c.text(x + 11, y + 20 + n as i32 * 11, 1, fade(PALE, k), &part); }
    }

    drop(part);
    let _part = oz_core::cost::part("  p:words");
    // ---- What a button would do ----
    if let Some(t) = &g.task {
        let (x, y, wide) = (mx - 110, my + 40, 220);
        c.plate(x - 14, y - 30, wide + 28, 72, SHADE, LINE);
        c.centred(mx, y - 22, 1, PALE, &t.job.name());
        c.rect(x, y, wide, 12, [30, 28, 34, 255]);
        let (a, b) = (((t.spot - t.room / 2.0).max(0.0) * wide as f32) as i32, ((t.spot + t.room / 2.0).min(1.0) * wide as f32) as i32);
        c.rect(x + a, y, b - a, 12, [150, 104, 40, 255]);
        c.rect(x + (a + b) / 2 - 3, y, 6, 12, AMBER);
        let n = x + (t.needle * wide as f32) as i32;
        c.rect(n - 1, y - 4, 3, 20, if t.since < 0.18 { if t.good { GOOD } else { BAD } } else { PALE });
        for k in 0..t.need { c.rect(x + i32::from(k) * 12, y + 20, 9, 4, if k < t.hits { GOOD } else { LINE }) }
        c.centred(mx, y + 31, 1, DIM, &name_buttons("{use} NOW!   {dodge} LET IT BE", o, d));
    } else if let Some(left) = hero.down {
        c.centred(mx, my - 40, 3, BAD, "DOWN");
        c.centred(mx, my - 12, 1, PALE, if let Some(h) = g.helped(g.me) { format!("{} IS GETTING YOU UP.", g.name_of(h.by)) } else if g.mates.iter().any(|m| !m.down) { "HANG ON. SOMEBODY CAN GET YOU UP.".into() } else { String::from("NOBODY IS COMING.") }.as_str());
        c.bar(mx - 70, my + 4, 140, 4, left / 40.0, BAD);
        if hero.getting_up > 0.0 { c.bar(mx - 70, my + 14, 140, 4, hero.getting_up, GOOD) }
        let words = name_buttons(match (play.gives_up > 0.0, g.mates.is_empty()) { (true, _) => "{use} AGAIN TO GIVE UP", (_, true) => "{use} TO GIVE UP", _ => "{use} TO GIVE UP   {ping} CALL FOR HELP" }, o, d);
        let wide = canvas::width(&words) + 12;
        c.rect(mx - wide / 2, my + 21, wide, 13, fade(BLACK, 0.7));
        c.centred(mx, my + 24, 1, PALE, &words);
        if play.gives_up > 0.0 { c.bar(mx - 40, my + 36, 80, 3, play.gives_up / super::GIVES_UP, PALE) }
    } else if hero.resting {
        let asleep = g.mates.iter().filter(|m| m.pose.resting).count() + 1;
        c.centred(mx, my - 10, 2, PALE, if g.sleeping { "ASLEEP" } else { "LYING DOWN" });
        if !g.sleeping { c.centred(mx, my + 14, 1, DIM, &if asleep < g.players() { format!("{asleep} OF {} LIE DOWN. IT PASSES QUICKLY WHEN ALL DO.", g.players()) } else if g.phase() == Phase::Grey { "TOO EARLY TO SLEEP. THE FIRE IS NICE, THOUGH.".into() } else { "NOT WITH THEM SO NEAR".into() }) }
        c.centred(mx, my + 30, 1, DIM, &name_buttons("{use} GET UP", o, d));
    } else if let Some((far, left, name)) = g.work.as_ref().map(|k| (k.part(), k.long - k.t, k.job.name())).or_else(|| g.helper(g.me).map(|h| (h.k, h.left(), format!("GETTING {} UP", g.name_of(h.who))))) {
        // It goes on by itself: a ring that fills, and what stops it.
        let (x, y) = (mx as f32, my as f32);
        c.ring(x, y, WORK_RING + 1.5, 6.0, fade(BLACK, 0.55));
        for n in 0..(far * WORK_DOTS) as i32 { let a = n as f32 / WORK_DOTS * std::f32::consts::TAU; for r in [-1.0, 0.0, 1.0] { c.dot(mx + (a.sin() * (WORK_RING + r)) as i32, my - (a.cos() * (WORK_RING + r)) as i32, AMBER) } }
        c.centred(mx, my - 3, 1, PALE, &format!("{:.0}", left.max(0.0).ceil()));
        let stops = name_buttons("{use} STOPS IT", o, d);
        let wide = canvas::width(&name).max(canvas::width(&stops)) + 14;
        c.rect(mx - wide / 2, my + 28, wide, 27, fade(BLACK, 0.62));
        c.centred(mx, my + 32, 1, PALE, &name);
        c.centred(mx, my + 44, 1, DIM, &stops);
    } else if play.shout.is_none() && play.quick.is_none() && let Some(p) = play.prompt.as_ref().filter(|_| !super::use_loads(d, o, g)) {
        let key = format!("{:?}{}", p.what, p.tap);
        if hud.prompt.1 != key { hud.prompt = (0.0, key) }
        hud.prompt.0 += dt;
        // Beside the thing, a little under its middle; never far from where one looks, nor right on it.
        let (px, py) = if hero.seat.is_some() { (mx, my + PROMPT_LOW) } else { look.at(p.section.at - Vec3::Y * p.section.half.y * 0.5).unwrap_or((mx, my)) };
        let (px, py) = (px.clamp(mx - PROMPT_ASIDE, mx + PROMPT_ASIDE), (py + 10).clamp(my + PROMPT_LOW, my + PROMPT_LOWEST));
        let y = py + ((1.0 - (hud.prompt.0 * 9.0).min(1.0)).powi(2) * 6.0) as i32;
        // How a door or a window is now stands over what can be done with it.
        if let crate::sim::deeds::Thing::Gate(chunk, n) = p.what && hero.seat.is_none() {
            let s = g.places.shut(chunk, n);
            let through = if g.window_ahead().is_some_and(|w| (w.0, w.1) == (chunk, n)) { name_buttons(".  {jump} GOES THROUGH", o, d) } else { String::new() };
            let words = format!("{}{through}", g.gate_state(chunk, n));
            let wide = canvas::width(&words);
            c.rect(px - wide / 2 - 5, y - 20, wide + 10, 14, fade(BLACK, 0.62));
            c.centred(px, y - 17, 1, if s.shut() { GOOD } else { BAD }, &words);
        }
        // Out of what drives one gets by holding it.
        let holds = super::is_under_way(g).then(|| format!("HOLD TO {}", p.tap));
        if holds.is_some() && let Some(t) = play.gets_out { c.bar(px - 40, y + 32, 80, 3, (t / super::GETS_OUT).min(1.0), AMBER) }
        let said = [(Do::Use, holds.as_ref().or(Some(&p.tap))), (Do::Other, p.other.as_ref())];
        for (row, (name, words)) in said.iter().filter_map(|(a, w)| w.filter(|w| !w.is_empty()).map(|w| (o.binds.prompt(d, *a), w))).enumerate() {
            let (key, ink) = (canvas::width(&name), if row == 0 { PALE } else { DIM });
            let wide = canvas::width(words) + key + 18;
            let (x, y) = (px - wide / 2, y + row as i32 * 16);
            c.rect(x - 5, y - 4, wide + 10, 15, fade(BLACK, 0.62));
            c.plate(x, y - 2, key + 8, 11, [48, 42, 40, 255], if row == 0 { AMBER } else { LINE });
            c.text(x + 4, y, 1, ink, &name);
            c.text(x + key + 16, y, 1, ink, words);
        }
        // What lies there can be judged before it is taken.
        if let crate::sim::deeds::Thing::Drop(id) = p.what && let Some(Loot::Item(i)) = g.drops.iter().find(|x| x.id == id).map(|x| x.what) { card(c, &mut play.desk.icons, g, &i, mx + 60, my - 50) }
    }
    // ---- A line of help ----
    if o.on(Set::Teach) && g.task.is_none() && g.fiddle.is_none() && hero.down.is_none() && play.build.is_none() && play.shout.is_none() && play.quick.is_none() {
        if let Some(k) = hud.met.first().copied().filter(|_| hud.banner.is_none()) {
            // Who that is, and what there is to know: short enough to read while running.
            hud.met_for += dt;
            let t = hud.met_for;
            let k2 = (t * 5.0).min(1.0).min((MET_SECONDS - t) * 2.0).max(0.0);
            let (know, all) = g.acquaintances();
            let lines = wrap(&format!("{} {}", k.facts().about, k.notices()), 280);
            let wide = lines.iter().map(|l| canvas::width(l)).max().unwrap_or(0).max(canvas::width(k.facts().name) * 2 + 50) + 16;
            let y = h - 92 - lines.len() as i32 * 11;
            c.rect(mx - wide / 2, y - 6, wide, lines.len() as i32 * 11 + 26, fade(BLACK, 0.72 * k2));
            c.rect(mx - wide / 2, y - 6, 2, lines.len() as i32 * 11 + 26, fade(if k.facts().great { BAD } else { AMBER }, k2));
            c.text(mx - wide / 2 + 9, y, 2, fade(if k.facts().great { BAD } else { AMBER }, k2), k.facts().name);
            c.right(mx + wide / 2 - 6, y + 4, 1, fade(DIM, k2), &format!("{know}/{all}"));
            for (i, line) in lines.iter().enumerate() { c.text(mx - wide / 2 + 9, y + 18 + i as i32 * 11, 1, fade(PALE, k2), line); }
            if t > MET_SECONDS { hud.met.remove(0); hud.met_for = 0.0 }
        } else if let Some((n, t)) = &mut hud.lesson {
            *t += dt;
            let k = (*t * 3.0).min(1.0).min((8.0 - *t) * 2.0).clamp(0.0, 1.0);
            let lines = wrap(&name_buttons(LESSONS[*n], o, d), 300);
            let y = h - 74 - lines.len() as i32 * 11;
            let wide = lines.iter().map(|l| canvas::width(l)).max().unwrap_or(0);
            c.rect(mx - wide / 2 - 8, y - 5, wide + 16, lines.len() as i32 * 11 + 7, fade(BLACK, 0.66 * k));
            c.rect(mx - wide / 2 - 8, y - 5, 2, lines.len() as i32 * 11 + 7, fade(AMBER, k));
            for (i, line) in lines.iter().enumerate() { c.centred(mx, y + i as i32 * 11, 1, fade(PALE, k), line) }
            if *t > 8.0 { o.taught |= 1 << *n; hud.lesson = None; play.taught = true }
        } else if hud.calm > CALM_FOR && hud.tales.is_empty() && let Some(n) = lesson(g, o) { hud.lesson = Some((n, 0.0)) }
    }
    if let Some(q) = &play.quick { q.draw(c, &mut play.desk.icons, g, (mx, my), o, d) }
    // ---- Shouting ----
    if let Some(at) = play.shout {
        let names: &[&str] = if play.gestures { &EMOTES } else { &SHOUTS };
        super::pastimes::choice(c, (mx, my), names, picked(at), &name_buttons(if play.gestures { "{use} DO IT   {swap} WORDS   {dodge} BACK" } else { "{use} SAY IT   {swap} GESTURES   {dodge} BACK" }, o, d));
    }
}

/// From how far up at the eye a scope is looked through.
pub const THROUGH_TUBE: f32 = 0.82;
/// How much of the height of the screen the glass takes.
const GLASS: f32 = 0.47;

/// What one sees through a scope: a round of the world, a cross on it, and the dark of the tube.
fn tube(c: &mut canvas::Canvas, k: f32) {
    let (w, h) = (c.w, c.h);
    let (mx, my) = (w / 2, h / 2);
    let r = h as f32 * (GLASS + 0.10 * (1.0 - k));
    let dark: Ink = [4, 4, 7, 255];
    for y in 0..h {
        let dy = (y - my) as f32;
        let half = if dy.abs() < r { (r * r - dy * dy).sqrt() as i32 } else { 0 };
        c.rect(0, y, mx - half, 1, dark);
        c.rect(mx + half, y, w - mx - half, 1, dark);
    }
    for (off, share) in [(0.0, 0.85), (2.0, 0.5), (4.0, 0.28), (6.0, 0.14)] { c.ring(mx as f32, my as f32, r - off, 2.0, fade(dark, share)) }
    let thin = [16, 14, 18, 230];
    let (gap, thick) = (5, (r * 0.42) as i32);
    let far = r as i32;
    c.rect(mx - far, my, far - gap, 1, thin);
    c.rect(mx + gap, my, far - gap, 1, thin);
    c.rect(mx, my + gap, 1, far - gap, thin);
    c.rect(mx - far, my - 1, far - thick, 3, thin);
    c.rect(mx + thick, my - 1, far - thick, 3, thin);
    c.rect(mx - 1, my + thick, 3, far - thick, thin);
    for n in 1..5 { c.rect(mx - 3, my + n * 14, 7, 1, thin); }
    c.dot(mx, my, [255, 92, 60, 255]);
}

/// Which shout the wheel points at.
pub fn picked(at: Vec2) -> Option<u8> {
    let n = SHOUTS.len() as f32;
    (at.length() > 0.35).then(|| ((at.x.atan2(at.y) / std::f32::consts::TAU * n).round().rem_euclid(n)) as u8)
}

/// A thing that lies there, in short, beside what is worn.
pub fn card(c: &mut canvas::Canvas, icons: &mut super::icons::Icons, g: &Game, i: &crate::sim::bag::Item, x: i32, y: i32) {
    use crate::sim::bag::Item;
    let ink = rare_ink(i.rare());
    let name = wrap(&i.name(), 150);
    let mut lines: Vec<(String, String, i32)> = Vec::new();
    let sign = |a: f32, b: Option<f32>, less: bool| b.map_or(0, |b| if (a - b).abs() < a.abs() * 0.03 { 0 } else if (a > b) != less { 1 } else { -1 });
    match i {
        Item::Gun { seed, .. } => {
            let a = seed.build();
            let b = g.hero.gun().map(|g| g.0).or(g.hero.built[0].as_ref());
            lines.push(("A SECOND".into(), format!("{:.0}", a.a_second()), sign(a.a_second(), b.map(|b| b.a_second()), false)));
            lines.push(("HARM".into(), format!("{:.0}{}", a.stats.damage, if a.stats.pellets > 1 { format!(" X{}", a.stats.pellets) } else { String::new() }), sign(a.stats.damage, b.map(|b| b.stats.damage), false)));
            lines.push(("MAGAZINE".into(), a.stats.mag.to_string(), sign(f32::from(a.stats.mag), b.map(|b| f32::from(b.stats.mag)), false)));
            lines.push((seed.maker.facts().name.into(), a.ammo.name().into(), 0));
        }
        Item::Blade { seed, .. } => { let a = seed.build(); let b = &g.hero.blade; lines.push(("HARM".into(), format!("{:.0}", a.harm), sign(a.harm, Some(b.harm), false))); lines.push(("REACH".into(), format!("{:.1} M", a.facts().reach), sign(a.facts().reach, Some(b.facts().reach), false))) }
        Item::Plate { seed, .. } => { let a = seed.build(); lines.push(("TAKES FOR YOU".into(), format!("{:.0}", a.guard), sign(a.guard, g.hero.plate.as_ref().map(|p| p.guard), false))) }
        Item::Core { seed } => for p in seed.build().gives { lines.push((p.name().into(), String::new(), 0)) },
        Item::Fit { fit, .. } => {
            lines.extend(wrap(&fit.about(), 148).into_iter().map(|l| (l, String::new(), 0)));
            lines.push(if g.gun_for(*fit).is_some() { ("GOES ON YOUR GUN".into(), String::new(), 0) } else { ("GOES ON NEITHER OF YOURS".into(), String::new(), 0) });
        }
    }
    let h = 52 + name.len() as i32 * 10 + lines.len() as i32 * 11;
    c.plate(x, y, 164, h, [12, 12, 18, 225], ink);
    icons.item(c, i, [x + 32, y + 5, 100, 34], 1.0);
    let mut yy = y + 43;
    for n in &name { c.text(x + 8, yy, 1, ink, n); yy += 10 }
    if !matches!(i, Item::Fit { .. }) { c.right(x + 156, y + 5, 1, DIM, &i.level().to_string()); }
    for (a, b, s) in lines { c.text(x + 8, yy + 2, 1, DIM, &a); c.right(x + 156, yy + 2, 1, match s { 1 => GOOD, -1 => BAD, _ => PALE }, &b); yy += 11 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_points_where_the_stick_does() {
        assert_eq!(picked(Vec2::ZERO), None);
        assert_eq!(picked(Vec2::Y), Some(0));
        assert_eq!(picked(Vec2::X), Some(2));
        assert_eq!(picked(-Vec2::Y), Some(4));
        assert_eq!(picked(-Vec2::X), Some(6));
    }

    #[test]
    fn every_lesson_fits_and_names_real_buttons() {
        let (o, d) = (Options::default(), Devices::default());
        for l in LESSONS { assert!(!name_buttons(l, &o, &d).contains('{'), "{l}"); assert!(wrap(l, 300).len() <= 4) }
    }

    #[test]
    fn what_is_said_stays_on_the_screen_and_beside_a_tale() {
        let (w, h) = (640, 400);
        let told = tale_box("MARROW WALKED OUT LAST WINTER TO FIND THE SUN, AND THE RADIO SAYS MARROW IS ALIVE.", (w, h), false);
        for x in [-300, 0, 90, 320, 600, 2000] {
            for y in [30, 160, 190, 300] {
                let (wide, tall) = (180, 26);
                let left = said_at(x, [y, wide, tall], w, Some(told)) - wide / 2;
                assert!(left >= SAID_EDGE && left + wide <= w - SAID_EDGE, "{x} {y}");
                assert!(y >= told[0] + told[2] || y + tall <= told[0] || left > 12 + told[1], "{x} {y}");
            }
        }
    }

    #[test]
    fn a_place_that_is_found_waits_for_the_big_words() {
        let mut hud = Hud { banner: Some(("LEVEL 2".into(), String::new(), 0.0, AMBER)), found: Some(("THE PIT".into(), 0.0)), ..Hud::default() };
        hud.age(1.0);
        assert_eq!(hud.found.as_ref().map(|f| f.1), Some(0.0));
        hud.age(BANNER_SECONDS);
        hud.age(1.0);
        assert!(hud.banner.is_none() && hud.found.as_ref().is_some_and(|f| f.1 > 0.0));
        assert_eq!(hud.calm, 0.0, "lessons wait for it as well");
        hud.age(BANNER_SECONDS);
        assert!(hud.found.is_none());
    }
}
