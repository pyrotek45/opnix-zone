//! The endless vigil: a run with no story and no bottom. The party gathers in a camp, and
//! once it goes down nobody else comes in. Every level is one shut place and so many waves
//! of what lives there; under each lies a camp where gold is spent; each is deeper than the
//! last. When all of them have fallen it is over, and what counts is how deep they came.
//!
//! Each delver goes down as they were on their first day ([`Save::for_the_vigil`]). Nothing of
//! a run gets into the story, or the other way about; all that is kept is the deepest level.
//! The host's machine runs the waves; guests are told how they go by a [`Watch`].

use super::{
    build,
    foe::State,
    game::{Fx, Game, Snd},
    map::{Floor, Prop, Tile},
    menu::Page,
    omen::Strange,
    save::Save,
};
use crate::data::{
    depths,
    foes::{Able, Kind},
    regions::{self, REGIONS, WANDERERS},
    vows,
};
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};

/// Waves on the first levels, one more every so many levels, and the most there are.
const WAVES: u16 = 2;
const A_WAVE_EVERY: u16 = 4;
const MOST_WAVES: u16 = 5;
/// Foes on a level: so many, so many more for each level down, and the most, for one alone.
const FOES: f32 = 4.0;
const FOES_A_LEVEL: f32 = 1.2;
const MOST_FOES: f32 = 38.0;
/// How many more for each friend, as on the stair.
const FOES_A_FRIEND: f32 = 0.45;
/// How many are on their feet at once: at first, one more every so many levels, the most, and
/// more for each friend. The rest wait their turn.
const AT_ONCE: usize = 6;
const ONE_MORE_EVERY: usize = 3;
const MOST_AT_ONCE: usize = 13;
const AT_ONCE_A_FRIEND: usize = 2;
/// Seconds between coming to a level and its first wave, and between the end of a wave and
/// the next.
const FIRST: f32 = 3.5;
const BREATHER: f32 = 3.0;
/// Seconds between one of a wave and the next to come in.
const ONE_BY_ONE: f32 = 0.55;
/// The next wave does not wait for ever: when so few of the last are left, or after so long.
const FEW_LEFT: f32 = 0.2;
const TOO_LONG: f32 = 50.0;
/// Steps away, out of sight, that they come from; and anywhere, if there is no such place.
const NEAR: (u16, u16) = (6, 18);
const ANYWHERE: (u16, u16) = (3, 200);
/// How often those that have lost their way are put on it again, in seconds.
const ROUSED_EVERY: f32 = 2.0;
/// So few are left that one is shown where.
const POINTED_AT: u16 = 3;

/// The first level that can have something of its own about it.
const STRANGE_FROM: u16 = 3;
/// The first level with one of the old ones on it, and one more every so many levels.
const GREAT_FROM: u16 = 4;
const A_GREAT_EVERY: u16 = 9;
/// The first level where they do not all belong to the place, and how many do not.
const MIXED_FROM: u16 = 6;
const STRANGERS: f32 = 0.25;
const WANDER_FROM: u16 = 3;
const WANDERS: f32 = 0.10;

/// What it is worth to live through a level: gold, and gold for every level its foes are;
/// and lessons, as a share of what somebody of that level needs for the next.
const PAY: f32 = 90.0;
const PAY_A_LEVEL: f32 = 22.0;
const LESSON: f32 = 0.65;
/// The share of their life the fallen get up with when a level is over.
const GOT_UP_WITH: f32 = 0.3;

/// How a run goes, as far as everyone in it has to know.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Watch {
    /// How hard it is: which of [`vows::NIGHTS`].
    pub night: u8,
    /// They have gone down: nobody else comes in.
    pub sealed: bool,
    /// Which wave it is, from 1, and of how many.
    pub wave: u16,
    pub waves: u16,
    /// Of those that have been sent and those that wait behind them, how many still live.
    pub left: u16,
    /// The way on is open.
    pub clear: bool,
}

/// A run of the vigil. Only the host's machine knows all of it.
#[derive(Clone, Debug, Default)]
pub struct Vigil {
    pub watch: Watch,
    /// Which run it is: no two are dug alike.
    pub run: u32,
    /// Fallen since they went down, and seconds since then.
    pub felled: u32,
    pub secs: f32,
    /// How deep each had come before this run, and how many goals they had met.
    before: Vec<(u8, u16, usize)>,
    /// Seconds since they came to this level.
    here: f32,
    /// Those of the wave who have not come in yet.
    coming: Vec<Kind>,
    /// How many of them are to be old ones.
    greats: usize,
    /// Seconds until the next thing happens, since the wave began, and until they are roused.
    wait: f32,
    since: f32,
    rouse: f32,
    /// What is to befall this level, on its second wave.
    strange: Option<Strange>,
    /// Those whose line went dead on the way: they alone may come in again, as they were.
    absent: Vec<Save>,
    /// Everybody has begun anew in this very step ([`super::far`]).
    pub(super) renewed: bool,
}

impl Vigil {
    fn of(run: u32, night: u8) -> Self {
        Self { run, watch: Watch { night, ..Watch::default() }, ..Self::default() }
    }
}

/// How many waves there are on a level.
fn waves(level: u16) -> u16 {
    if level.is_multiple_of(regions::VIGIL_LORDS) { 1 } else { (WAVES + level / A_WAVE_EVERY).min(MOST_WAVES) }
}

/// How many foes there are on a level, all its waves together.
fn foes(level: u16, others: usize, night: u8, door: &super::doors::Way) -> usize {
    let alone = (FOES + FOES_A_LEVEL * f32::from(level)).min(MOST_FOES);
    // A guardian's level is about the guardian.
    let share = if level.is_multiple_of(regions::VIGIL_LORDS) { 0.4 } else { 1.0 };
    (alone * vows::night(night).many * door.many() * share * (1.0 + FOES_A_FRIEND * others as f32)).round() as usize
}

/// How many of those come in that wave (from 1): each wave is larger than the one before it.
fn in_wave(all: usize, wave: u16, waves: u16) -> usize {
    let upto = |n: u16| {
        // 2 + 3 + 4 ... parts.
        let parts = |n: u16| usize::from(n) * (usize::from(n) + 3) / 2;
        all * parts(n) / parts(waves).max(1)
    };
    (upto(wave) - upto(wave.saturating_sub(1))).max(1)
}

impl Game {
    /// Sits somebody down in the camp where a vigil begins. `save` is who they are; what comes
    /// of the run is in [`Game::save`], and none of it is to be written down but
    /// [`Save::best_vigil`].
    pub fn vigil(save: &Save, run: u32) -> Self {
        let run = run >> 1;
        let save = save.for_the_vigil(run);
        let floor = build::build(&save, regions::GATHERING);
        let mut game = Self::on(save, floor);
        game.vigil = Some(Vigil::of(run, vows::NORMAL));
        game.enter(regions::GATHERING);
        game
    }

    /// The level of the vigil they are on; for a camp, the one above it.
    pub fn vigil_level(&self) -> Option<u16> {
        regions::vigil_level(self.floor.number)
    }

    pub fn in_camp(&self) -> bool {
        regions::is_camp(self.floor.number)
    }

    /// In the first camp, with nobody gone down yet.
    pub fn is_gathering(&self) -> bool {
        self.floor.number == regions::GATHERING
    }

    /// They have gone down on a vigil, and nobody else can join them.
    pub fn is_sealed(&self) -> bool {
        self.vigil.as_ref().is_some_and(|v| v.watch.sealed)
    }

    // ---- coming in ---------------------------------------------------------------------

    /// Whether this delver may come in, and as whom: themselves; or, on a vigil, as they were
    /// on their first day, or when their line went dead.
    pub fn admits(&mut self, save: Save) -> Result<Save, &'static str> {
        let Some(vigil) = &mut self.vigil else { return Ok(save) };
        if !vigil.watch.sealed {
            return Ok(save.for_the_vigil(vigil.run));
        }
        match vigil.absent.iter().position(|a| a.name == save.name && a.seed == save.seed) {
            Some(i) => Ok(vigil.absent.swap_remove(i)),
            None => Err("THEY HAVE GONE DOWN ON A VIGIL, AND SHUT THE WAY BEHIND THEM. KNOCK AGAIN WHEN IT IS OVER."),
        }
    }

    /// Somebody's line went dead, or they went home: they may come back to this run as they were.
    pub(super) fn is_missed(&mut self, save: &Save) {
        if let Some(vigil) = self.vigil.as_mut().filter(|v| v.watch.sealed) {
            vigil.absent.push(save.clone());
        }
    }

    /// Somebody was shown out, and is not to come back.
    pub fn is_not_missed(&mut self, name: &str, seed: u64) {
        if let Some(vigil) = &mut self.vigil {
            vigil.absent.retain(|a| a.name != name || a.seed != seed);
        }
    }

    // ---- from floor to floor -----------------------------------------------------------

    /// Somebody is at the stair of the first camp.
    pub(super) fn ask_to_begin(&mut self) {
        self.sound(Snd::Accept);
        if self.me == 0 {
            return self.open(Page::SetOut);
        }
        let host = self.name_of(0).to_string();
        self.note(format!("{host} SAYS WHEN. TELL THEM YOU ARE READY."));
        let ready = format!("{} IS READY TO GO DOWN.", self.save.name);
        self.note_others(&ready);
    }

    /// Down they go, all who are here, and the way is shut behind them.
    pub(super) fn begin_vigil(&mut self) {
        if !self.is_gathering() || self.away || self.me != 0 {
            return self.sound(Snd::Deny);
        }
        let night = self.night_of_vigil();
        let mut before = Vec::new();
        self.everyone(|g| {
            before.push((g.me, g.save.best_vigil[usize::from(night)], g.save.vows.len()));
            g.pages.clear();
        });
        let Some(vigil) = &mut self.vigil else { return };
        (vigil.watch.sealed, vigil.before, vigil.renewed) = (true, before, false);
        self.sound(Snd::Knell);
        self.enter(regions::vigil_floor(1));
    }

    /// Goes to a floor of the vigil.
    pub(super) fn enter_vigil(&mut self, number: u16) {
        (self.place, self.kept) = (None, None);
        // What lies about up here is not left behind: there is no coming back for it.
        self.everyone(|g| {
            if !g.far {
                g.gather_up();
            }
            g.keep_body();
            g.body.rose = None;
        });
        self.take_way();
        self.floor = build::build(&self.save, number);
        self.settle();
        (self.night, self.quiet) = (Default::default(), 0);
        let level = self.vigil_level().unwrap_or(0);
        self.everyone(Self::arrive);
        if let Some(vigil) = &mut self.vigil {
            let Watch { sealed, night, .. } = vigil.watch;
            vigil.here = 0.0;
            vigil.watch = Watch { sealed, night, clear: regions::is_camp(number), ..Watch::default() };
            vigil.coming.clear();
        }
        if number == regions::GATHERING {
            self.banner("THE ENDLESS VIGIL", "NOBODY COMES IN ONCE YOU HAVE GONE DOWN.");
        } else if self.in_camp() {
            self.banner("A CAMP", format!("LEVEL {level} IS BEHIND YOU. SPEND WHAT YOU HAVE."));
        } else {
            self.begin_level(level);
            self.judge();
            let above = regions::depth(regions::vigil_floor(level.saturating_sub(1).max(1)));
            if let Some(warning) = depths::learnt(above, self.depth()) {
                self.everyone(|g| g.note(warning));
            }
        }
        self.fx.push(Fx::Enter);
        self.fx.push(Fx::Saved);
    }

    /// Whoever is in hand has come to a floor of the vigil. A guest's own machine does this for
    /// them as well.
    pub(super) fn arrive(&mut self) {
        let level = self.vigil_level().unwrap_or(0);
        self.save.deepest = self.depth();
        if self.in_camp() {
            // Other people, other things.
            (self.save.stocked, self.save.oil) = (0, 1.0);
            self.restock();
        } else {
            let best = &mut self.save.best_vigil[usize::from(self.night_of_vigil())];
            *best = level.max(*best);
        }
    }

    fn begin_level(&mut self, level: u16) {
        let lords = regions::is_lords(self.floor.number);
        let night = vows::night(self.night_of_vigil());
        let door = &self.ways.now;
        let (many, more_greats, odd) = (foes(level, self.others.len(), self.night_of_vigil(), door), door.greats(), door.strange());
        self.time_way(many);
        let strange = (!lords && level >= STRANGE_FROM && self.rng.chance(night.strange)).then(|| [Strange::Blackout, Strange::RedHour, Strange::Toll][self.rng.below(3)]);
        let strange = odd.or(strange);
        let greats = more_greats + if lords || level < GREAT_FROM { 0 } else { usize::from(1 + (level - GREAT_FROM) / A_GREAT_EVERY) + night.greats + self.others.len() / 2 };
        let Some(vigil) = &mut self.vigil else { return };
        (vigil.watch.waves, vigil.wait, vigil.since, vigil.strange, vigil.greats) = (waves(level), FIRST, 0.0, strange, greats);
        let place = REGIONS[self.floor.region].name;
        self.banner(format!("LEVEL {level}"), if lords { format!("{place}. ITS GUARDIAN IS HOME.") } else { place.into() });
    }

    // ---- what there is to win ----------------------------------------------------------

    /// How hard this vigil is: which of [`vows::NIGHTS`].
    pub fn night_of_vigil(&self) -> u8 {
        self.vigil.as_ref().map_or(vows::NORMAL, |v| v.watch.night.min(vows::NIGHTS.len() as u8 - 1))
    }

    /// The host makes it harder or easier, before they go down.
    pub(super) fn choose_night(&mut self, night: usize) {
        if !self.is_gathering() || self.away || self.me != 0 || night >= vows::NIGHTS.len() {
            return self.sound(Snd::Deny);
        }
        if let Some(vigil) = &mut self.vigil {
            vigil.watch.night = night as u8;
        }
        self.sound(Snd::Accept);
        let night = &vows::NIGHTS[night];
        self.note_others(&format!("IT WILL BE {}: {}.", night.name, night.hard));
    }

    /// Whoever has done what a goal asks gets what it gives, there and then.
    fn judge(&mut self) {
        let Some(vigil) = &self.vigil else { return };
        let run = vows::Run { night: vigil.watch.night, level: self.vigil_level().unwrap_or(0), clear: vigil.watch.clear, friends: self.others.len(), felled: vigil.felled, secs: vigil.secs, ..Default::default() };
        let here = vigil.here;
        self.everyone(|g| {
            let run = vows::Run { untouched: g.down.is_none() && g.body.since_hurt > here, boons: g.save.boons.len(), gold: g.save.gold, ..run };
            for (i, goal) in vows::GOALS.iter().enumerate() {
                if !g.save.vows.contains(&(i as u8)) && goal.is_met(&run) {
                    g.meets(i as u8);
                }
            }
        });
    }

    /// Whoever is in hand has met a goal.
    pub fn meets(&mut self, vow: u8) {
        let Some(goal) = vows::GOALS.get(usize::from(vow)) else { return };
        self.save.vows.push(vow);
        if let vows::Prize::Thing(named) = goal.gives {
            self.give_named(named);
        }
        self.fx.push(Fx::Banner(format!("WON: {}", goal.name()), goal.text()));
        self.sound(Snd::Secret);
        self.fx.push(Fx::Rumble(0.6, 0.6, 0.5));
        self.fx.push(Fx::Shake(0.25));
        self.fx.push(Fx::Saved);
    }

    // ---- the waves ---------------------------------------------------------------------

    /// Those who have to die before the way is open.
    fn standing(&self) -> usize {
        self.foes.iter().filter(|f| f.alive() && !f.kind.is_lord() && !f.tame && !f.practice()).count()
    }

    /// One step of the run, on the machine whose world it is.
    pub(super) fn vigil_step(&mut self, dt: f32) {
        if self.away || self.in_camp() || self.dying.is_some() {
            return;
        }
        let Some(level) = self.vigil_level() else { return };
        let standing = self.standing();
        let guarded = self.is_guarded();
        let Some(vigil) = &mut self.vigil else { return };
        vigil.secs += dt;
        vigil.here += dt;
        if vigil.watch.clear {
            return;
        }
        vigil.watch.left = (standing + vigil.coming.len()) as u16;
        vigil.wait -= dt;
        vigil.since += dt;
        vigil.rouse -= dt;
        if vigil.rouse <= 0.0 {
            vigil.rouse = ROUSED_EVERY;
            self.rouse();
        }
        let Some(vigil) = &mut self.vigil else { return };
        if !vigil.coming.is_empty() {
            let most = (AT_ONCE + usize::from(level) / ONE_MORE_EVERY).min(MOST_AT_ONCE) + AT_ONCE_A_FRIEND * self.others.len();
            if vigil.wait <= 0.0 && standing < most {
                vigil.wait = ONE_BY_ONE;
                self.send_one();
            }
            return;
        }
        let (wave, waves) = (vigil.watch.wave, vigil.watch.waves);
        if wave < waves {
            let few = (in_wave(foes(level, self.others.len(), vigil.watch.night, &self.ways.now), wave.max(1), waves) as f32 * FEW_LEFT) as usize;
            if wave == 0 && vigil.wait <= 0.0 || wave > 0 && (standing <= few || vigil.since > TOO_LONG) {
                self.next_wave(level);
            }
            return;
        }
        // The bell is still being rung for more of them.
        if standing > 0 || self.strange() == Some(Strange::Toll) {
            return;
        }
        if self.floor.hall.is_some() && guarded {
            self.open_the_hall();
            return;
        }
        self.level_is_over(level);
    }

    fn next_wave(&mut self, level: u16) {
        let Some(vigil) = &mut self.vigil else { return };
        vigil.watch.wave += 1;
        // The first has been waited for already.
        (vigil.wait, vigil.since) = (if vigil.watch.wave == 1 { 0.0 } else { BREATHER }, 0.0);
        let (wave, waves) = (vigil.watch.wave, vigil.watch.waves);
        let strange = if wave == waves.min(2) { vigil.strange.take() } else { None };
        let many = in_wave(foes(level, self.others.len(), vigil.watch.night, &self.ways.now), wave, waves);
        let coming = (0..many).fold(Vec::new(), |mut all, _| {
            let kind = self.one_of_them(level, all.iter().any(|k: &Kind| k.can(Able::Mends)));
            all.push(kind);
            all
        });
        if let Some(vigil) = &mut self.vigil {
            vigil.watch.left += coming.len() as u16;
            vigil.coming = coming;
        }
        self.sound(Snd::Bell);
        if waves > 1 {
            self.banner("", if wave == waves { "THE LAST OF THEM ARE COMING.".into() } else { format!("WAVE {wave} OF {waves}.") });
        }
        if let Some(strange) = strange {
            self.befall(strange);
        }
    }

    /// Somebody for this level: mostly those who live there.
    fn one_of_them(&mut self, level: u16, mended: bool) -> Kind {
        // Nothing that waits to be found, or runs off with what it has: the gate would wait for it.
        let comes = |k: &Kind| !k.is_lord() && *k != Kind::Straw && ![Able::Hides, Able::Stone, Able::Steals].iter().any(|a| k.can(*a)) && !(mended && k.can(Able::Mends));
        if level >= WANDER_FROM && self.rng.chance(WANDERS) {
            let all: Vec<Kind> = WANDERERS.into_iter().filter(comes).collect();
            if let Some(kind) = self.rng.pick(&all) {
                return *kind;
            }
        }
        let region = if level >= MIXED_FROM && self.rng.chance(STRANGERS) { self.rng.below(REGIONS.len()) } else { self.floor.region };
        // The first level holds back the worst of them, as the first floor does.
        const KNOWN_AT_FIRST: usize = 2;
        let all: Vec<Kind> = REGIONS[region].foes.iter().take(if level == 1 { KNOWN_AT_FIRST } else { usize::MAX }).copied().filter(comes).collect();
        self.rng.pick(&all).copied().unwrap_or(Kind::Rattlebone)
    }

    /// The next of the wave comes in, out of sight of whoever it is after.
    fn send_one(&mut self) {
        let up: Vec<u8> = self.bodies().filter(|(_, _, up)| *up).map(|(id, ..)| id).collect();
        let whom = self.rng.pick(&up).copied().unwrap_or(self.me);
        let Some(at) = self.with(whom, |g| g.some_way_off(NEAR.0, NEAR.1).or_else(|| g.some_way_off(ANYWHERE.0, ANYWHERE.1))) else { return };
        let Some(vigil) = &mut self.vigil else { return };
        let Some(kind) = vigil.coming.pop() else { return };
        // The old ones come last of all.
        let last = vigil.watch.wave == vigil.watch.waves;
        let great = last && vigil.greats > 0 && vigil.coming.len() < vigil.greats * 2 && !kind.can(Able::Bursts) && !kind.can(Able::Splits);
        if great {
            vigil.greats -= 1;
        }
        self.with(whom, |g| g.send(kind, at));
        if great && let Some(f) = self.foes.last_mut() {
            f.make_great();
        }
        self.sound_at(Snd::Wake, at);
    }

    /// Nobody here gives up looking. (Unless they have been made to, for as long as that lasts.)
    fn rouse(&mut self) {
        if self.bodies().any(|(_, b, _)| b.unseen > 0.0) {
            return;
        }
        for f in self.foes.iter_mut().filter(|f| f.alive() && !f.kind.is_lord() && !f.tame && !f.practice()) {
            f.wake();
        }
    }

    fn lift_gates(&mut self) {
        for gate in build::raise_gates(&mut self.floor) {
            self.sound_at(Snd::Gate, gate);
        }
        self.everyone(|g| g.flow_from = IVec2::MIN);
        self.fx.push(Fx::Shake(0.3));
        self.fx.push(Fx::Changed);
    }

    /// All that were outside a guardian's hall are dead.
    fn open_the_hall(&mut self) {
        // It is said once: from then on it is open, or shut behind them.
        let Some((_, gate)) = self.floor.hall.filter(|(_, gate)| self.lord.is_none() && self.floor.tile(*gate) == Tile::Gate) else { return };
        self.lift_gates();
        // A door, as it is on the stair: there is still something on the other side of it.
        self.floor.set(gate, Tile::Door);
        self.banner("", "ONE IS LEFT. ITS DOOR IS NOT LOCKED ANY MORE.");
        self.sound(Snd::Knell);
    }

    fn level_is_over(&mut self, level: u16) {
        self.end_strange();
        self.lift_gates();
        self.shots.retain(|s| !s.theirs);
        self.fields.retain(|f| !f.theirs);
        let here = self.level();
        let gold = ((PAY + PAY_A_LEVEL * here) * vows::night(self.night_of_vigil()).pay * self.ways.now.gold()) as u32;
        self.everyone(|g| {
            if g.down.is_some() {
                g.get_up(GOT_UP_WITH);
            }
            g.save.earn(gold);
        });
        if let Some(vigil) = &mut self.vigil {
            (vigil.watch.clear, vigil.watch.left) = (true, 0);
        }
        self.sound(Snd::Secret);
        self.fx.push(Fx::Rumble(0.4, 0.4, 0.3));
        self.banner(format!("LEVEL {level} IS QUIET"), format!("THE WAY DOWN IS OPEN. {gold} GOLD FOR EACH OF YOU."));
        self.way_pays("");
        self.tell_shares();
        self.teach(LESSON * super::save::needed_at(here));
        self.judge();
        self.fx.push(Fx::Saved);
    }

    /// Something of the vigil's has died.
    pub(super) fn vigil_felled(&mut self) {
        if let Some(vigil) = &mut self.vigil {
            vigil.felled += 1;
        }
    }

    // ---- the end of it -----------------------------------------------------------------

    /// All of them have fallen, or had enough: everybody is in the first camp again, as new, and
    /// is told how deep they came.
    pub(super) fn vigil_ends(&mut self) {
        let Some(old) = self.vigil.take() else { return };
        let level = self.vigil_level().unwrap_or(0);
        let night = old.watch.night;
        // One step on from the last, stirred: the same for everyone, and never the same again.
        let run = (old.run ^ (self.rng.next_u64() as u32)) >> 1;
        // Not through `everyone`: the story of whoever is in hand is the host's.
        self.save = self.save.for_the_vigil(run);
        for o in &mut self.others {
            o.save = o.save.for_the_vigil(run);
        }
        self.everyone(|g| {
            g.pages.clear();
            (g.down, g.friend, g.body.art) = (None, None, 0.0);
            g.tally();
            (g.body.life, g.body.spirit) = (g.body.max_life, g.body.max_spirit);
        });
        self.dying = None;
        self.drops.clear();
        self.vigil = Some(Vigil { renewed: true, ..Vigil::of(run, night) });
        self.enter(regions::GATHERING);
        self.everyone(|g| {
            let (before, had) = old.before.iter().find(|b| b.0 == g.me).map_or((0, 0), |b| (b.1, b.2));
            let won = g.save.vows.get(had..).unwrap_or_default().to_vec();
            g.open(Page::Tally { night, level, felled: old.felled, secs: old.secs as u32, before, won });
        });
        self.fx.push(Fx::Saved);
    }

    // ---- what is said of it ------------------------------------------------------------

    /// What to do next, for the corner of the view.
    pub(super) fn vigil_says(&self) -> Option<String> {
        let vigil = self.vigil.as_ref()?;
        let level = self.vigil_level()?;
        let w = &vigil.watch;
        Some(if self.is_gathering() {
            if self.alone() { "GO TO THE STAIR TO CHOOSE HOW HARD, AND BEGIN.".into() } else if self.me == 0 { "WAIT FOR EVERYONE. THEN GO TO THE STAIR.".into() } else { format!("GET READY. {} SAYS WHEN.", self.name_of(0)) }
        } else if self.in_camp() {
            format!("SPEND YOUR GOLD. THEN DOWN TO LEVEL {}.", level + 1)
        } else if w.clear {
            format!("LEVEL {level}. THE WAY DOWN IS OPEN.")
        } else if w.wave == 0 {
            format!("LEVEL {level}. THEY ARE COMING.")
        } else if w.left == 0 && self.floor.hall.is_some() {
            format!("LEVEL {level}. ITS GUARDIAN IS LEFT.")
        } else if w.waves > 1 {
            format!("LEVEL {level}. WAVE {} OF {}. {} LEFT.", w.wave, w.waves, w.left)
        } else {
            format!("LEVEL {level}. {} LEFT.", w.left)
        } + &self.way_says().map_or(String::new(), |line| format!(" {line}")))
    }

    /// Where that is.
    pub(super) fn vigil_points(&self) -> Option<Vec2> {
        let watch = &self.vigil.as_ref()?.watch;
        if watch.clear || self.in_camp() {
            return self.floor.find(|p| p == Prop::Down).map(|i| self.floor.props[i].at);
        }
        if watch.left == 0 && watch.wave > 0 {
            return self.floor.hall.filter(|_| self.lord.is_none()).map(|(_, gate)| Floor::middle(gate));
        }
        if watch.left > POINTED_AT || watch.wave < watch.waves {
            return None;
        }
        let here = self.body.at;
        self.foes.iter().filter(|f| f.alive() && !f.tame && !f.kind.is_lord() && !matches!(f.state, State::Dead { .. })).map(|f| f.at).min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_level_asks_for_more_than_the_last() {
        // Like with like: guardians' levels are about the guardian.
        let plain: Vec<u16> = (1..400u16).filter(|l| !l.is_multiple_of(regions::VIGIL_LORDS)).collect();
        for w in plain.windows(2) {
            assert!(foes(w[0], 0, 1, &Default::default()) <= foes(w[1], 0, 1, &Default::default()) && waves(w[0]) <= waves(w[1]));
        }
        for level in 1..400 {
            let at = |l| regions::level(regions::vigil_floor(l));
            assert!(at(level + 1) > at(level), "{level}");
            assert!(regions::depth(regions::vigil_floor(level + 1)) >= regions::depth(regions::vigil_floor(level)));
            assert!(foes(level, 3, 1, &Default::default()) > foes(level, 0, 1, &Default::default()) && foes(level, 0, 3, &Default::default()) > foes(level, 0, 0, &Default::default()));
        }
    }

    #[test]
    fn the_waves_of_a_level_come_to_all_of_it() {
        for level in 1..60 {
            for others in 0..4 {
                let (all, waves) = (foes(level, others, 1, &Default::default()), waves(level));
                let each: Vec<usize> = (1..=waves).map(|w| in_wave(all, w, waves)).collect();
                assert_eq!(each.iter().sum::<usize>(), all, "{level}: {each:?}");
                assert!(each.iter().all(|n| *n > 0));
            }
        }
    }
}
