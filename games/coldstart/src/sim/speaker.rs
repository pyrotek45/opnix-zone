//! What the loudspeakers ask for: games for whoever stands there, alone or with everybody. A line to hold, a light
//! to stand in, a parcel that ticks, somebody to hunt, lights to snatch, a grandmother to see home, pins to drive
//! over, and something that must not see you move. The one who keeps the world runs them; what does not change is
//! worked out by everybody for themselves.

use super::{
    body::xz,
    foe::Mood,
    game::{Game, Tell, Who},
    loot::{Loot, thing},
    pastime::{Deed, EACH, Entrant, Pastime, Sport, course, crossing, medal},
    world::{World, chunk_of, chunk_seed, level_at},
};
use crate::data::{cues::Cue, foes::{Kind, Twist}, stuff::Rare};
use glam::{Vec2, Vec3};
use oz_core::rng::Rng;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// What a game has besides those who play it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Round {
    /// Where one has to be: the light, the door, the start, whoever is hunted or seen home.
    pub spot: Vec3,
    /// What lies or stands about. Which of it is gone is in [`Pastime::flat`].
    pub things: Vec<Vec3>,
    /// What runs out: seconds of a fuse or until the next wave, or how well somebody is, of a hundred.
    pub left: f32,
    /// How much of that there was; or the metres somebody has come.
    pub all: f32,
    /// Which wave it is, how often it was handed on, or how many push.
    pub n: u8,
    /// Who has it.
    pub holder: Option<Who>,
    /// Whom it is about.
    pub foe: Option<u32>,
}

/// What only the one who keeps the world needs to know of it.
#[derive(Default)]
pub struct Runs {
    /// Where everybody was a moment ago.
    was: Vec<(Who, Vec3)>,
    /// Seconds until something may happen again, and since everybody was told.
    wait: f32,
    told: f32,
    /// Those who came for it.
    foes: Vec<u32>,
    /// Seconds until a loudspeaker calls by itself.
    calls: f32,
}

/// All there is to know of one of these games.
pub struct Facts {
    pub name: &'static str,
    /// What is called out when it begins.
    pub how: &'static str,
    /// Seconds it takes at the most.
    pub seconds: f32,
    /// It is run along streets.
    pub streets: bool,
    /// Nobody is hurt by it: it may be played where nothing wild comes.
    pub peaceful: bool,
    /// It is everybody's together, and not one against the other.
    pub shared: bool,
}

/// Everything a loudspeaker can ask for.
pub const SPOKEN: [Sport; 8] = [Sport::Siege, Sport::Pins, Sport::Hill, Sport::Parcel, Sport::Statues, Sport::Escort, Sport::Scramble, Sport::Hunt];

/// The facts of each, or nothing for what has a post of its own.
pub fn facts(s: Sport) -> Option<&'static Facts> {
    const fn f(name: &'static str, how: &'static str, seconds: f32, streets: bool, peaceful: bool, shared: bool) -> Facts { Facts { name, how, seconds, streets, peaceful, shared } }
    static SIEGE: Facts = f("HOLD THE LINE", "FIVE WAVES. STAY BY THE LOUDSPEAKER. BUILD!", 420.0, false, false, true);
    static HILL: Facts = f("IN THE LIGHT", "STAND IN THE LIGHT. IT MOVES. THEY WANT IT TOO.", 100.0, false, false, false);
    static PARCEL: Facts = f("IT TICKS", "TAKE IT TO THE GREEN LIGHT. IT HATES ENGINES. TOUCH A FRIEND TO HAND IT ON.", 180.0, true, true, true);
    static HUNT: Facts = f("WANTED", "ONE OF THEM IS MARKED. FIND IT AND PUT IT DOWN.", 180.0, false, false, true);
    static SCRAMBLE: Facts = f("FINDERS KEEPERS", "SNATCH THE LIGHTS. WHOEVER HAS MOST WINS.", 60.0, false, true, false);
    static ESCORT: Facts = f("SEE GRANDMOTHER HOME", "SHE ONLY ROLLS WHILE SOMEBODY IS WITH HER. KEEP THEM OFF.", 300.0, true, false, true);
    static PINS: Facts = f("BOWLING WITH ENGINES", "KNOCK THE PINS DOWN ALONG THE STREET. FASTER IS BETTER.", 80.0, true, true, false);
    static STATUES: Facts = f("DO NOT MOVE", "TO THE WHITE LINE FIRST, THEN BACK HERE. NEVER MOVE WHILE IT LOOKS.", 120.0, false, true, false);
    Some(match s { Sport::Siege => &SIEGE, Sport::Hill => &HILL, Sport::Parcel => &PARCEL, Sport::Hunt => &HUNT, Sport::Scramble => &SCRAMBLE, Sport::Escort => &ESCORT, Sport::Pins => &PINS, Sport::Statues => &STATUES, Sport::Race | Sport::Range | Sport::Mast => return None })
}

/// Under which number it is counted how often a loudspeaker was played at today.
const PLAYED: u8 = EACH - 2;
/// Whoever comes this near while it goes on takes part as well.
const JOINS: f32 = 26.0;
/// From how far off both the loudspeaker and the game somebody has gone home.
const GONE: f32 = 150.0;
/// How often a second everybody is told of what moves.
const TELLS: f32 = 0.5;
/// Seconds from one call of a loudspeaker to the next, and from how far it is heard.
const CALLS: f32 = 300.0;
const CALLS_FROM: f32 = 190.0;

/// Waves of the line, seconds after which the next one comes in any case, and the least between two.
pub const WAVES: u8 = 5;
const WAVE_SECONDS: f32 = 50.0;
const WAVE_REST: f32 = 7.0;
/// How near one stays to hold the line.
const LINE: f32 = 48.0;

/// How wide the light is, seconds it stays, and how far off it goes.
pub const LIGHT_WIDE: f32 = 5.0;
const LIGHT_STAYS: f32 = 22.0;
const LIGHT_FAR: (f32, f32) = (12.0, 38.0);
/// Tenths of a second in it for gold, silver and bronze.
const LIT: [i16; 3] = [550, 380, 200];

/// Metres a second the fuse of a parcel is cut for; how near is a touch; seconds it gives, until it goes on, and how
/// often that helps; how much faster it burns in a car; and how near the door is near enough.
const FUSE_PACE: f32 = 4.3;
const TOUCH: f32 = 2.1;
const TOUCH_GIVES: f32 = 4.0;
const TOUCH_AGAIN: f32 = 2.0;
const TOUCHES: u8 = 6;
const HATES_ENGINES: f32 = 2.6;
const DOOR: f32 = 4.0;
/// What is left of the fuse for gold and silver, as a share.
const SPARED: [f32; 2] = [0.30, 0.12];
/// How far its bang reaches, and how hard it is.
const BANG: (f32, f32) = (6.0, 46.0);

/// Metres to whoever is hunted, seconds for gold and silver, and how much tougher it is than its like.
const PREY_FAR: (f32, f32) = (60.0, 105.0);
const PREY_SECONDS: [f32; 2] = [60.0, 110.0];
const PREY_TOUGH: f32 = 2.6;

/// Lights to snatch: so many, and for each player; how far they lie; how near is near enough.
const LIGHTS: (usize, usize) = (14, 6);
const LIGHTS_FAR: (f32, f32) = (7.0, 40.0);
const SNATCH: f32 = 1.7;

/// How far her way is, how near one has to be for her to roll, and how fast: with one, and for each more.
const HER_WAY: f32 = 230.0;
const WITH_HER: f32 = 8.0;
const HER_PACE: (f32, f32) = (2.1, 0.6);
/// How near they have to be to hurt her, and what each does in a second, of a hundred.
const AT_HER: f32 = 2.7;
const HURTS_HER: f32 = 2.2;
/// Seconds from one lot of them to the next.
const HER_WAVES: f32 = 17.0;

/// Pins, metres from one to the next, how far to the side they stand, and how fast one has to be to fell them.
const PINS: usize = 40;
const PINS_APART: f32 = 8.0;
const PINS_WIDE: f32 = 3.0;
const FELLS: f32 = 3.0;

/// Metres from the loudspeaker to the line; how near is there; what counts as moving (m/s); seconds it lets one stop
/// in; and seconds for gold and silver.
const TO_THE_LINE: f32 = 36.0;
const AT_THE_LINE: f32 = 3.0;
const MOVES: f32 = 1.1;
const LETS_STOP: f32 = 0.55;
const CROSSED: [f32; 2] = [42.0, 65.0];
/// Seconds it looks away, and looks.
const AWAY: (f32, f32) = (1.7, 4.4);
const LOOKS: (f32, f32) = (1.5, 3.0);

/// What the loudspeaker here asks for now: another one each day, and after each game.
pub fn offer(world: &World, at: Vec3, day: u32, played: u8) -> Sport {
    let streets = course(world, crossing(at)).len() >= 8;
    let all: Vec<Sport> = SPOKEN.into_iter().filter(|s| facts(*s).is_some_and(|f| (streets || !f.streets) && (f.peaceful || !Game::in_sanctuary(at)))).collect();
    let first = chunk_seed(world.seed ^ 0x5bea, chunk_of(at)) % all.len().max(1) as u64;
    all[(first as usize + day as usize + usize::from(played)) % all.len()]
}

/// Whether it looks after so many seconds, and for how long it has.
pub fn looks(at: Vec3, t: f32) -> (bool, f32) {
    let mut rng = Rng::new(chunk_seed(0x10_0c, chunk_of(at)));
    let (mut when, mut looking) = (0.0, false);
    for _ in 0..200 {
        let long = if looking { rng.range(LOOKS.0, LOOKS.1) } else { rng.range(AWAY.0, AWAY.1) };
        if t < when + long { return (looking, t - when) }
        when += long;
        looking = !looking;
    }
    (false, 0.0)
}

/// So many metres along a way, and which way it goes there.
pub fn along(from: Vec3, way: &[Vec3], metres: f32) -> (Vec3, Vec2) {
    let (mut a, mut left, mut dir) = (from, metres, Vec2::Y);
    for b in way {
        let d = a.distance(*b);
        if d > 0.01 { dir = xz(*b - a) / d }
        if left <= d { return (a.lerp(*b, left / d.max(0.01)), dir) }
        left -= d;
        a = *b;
    }
    (a, dir)
}
fn start(at: Vec3) -> Vec3 { let c = crossing(at).as_vec2() * super::world::CHUNK; Vec3::new(c.x, 0.0, c.y) }

/// How far she has to go along these streets.
pub fn her_way(at: Vec3, rings: &[Vec3]) -> f32 { super::pastime::length(crossing(at), rings).min(HER_WAY) }

impl Pastime {
    /// How somebody does in it, of all who play.
    fn best(&self) -> Option<&Entrant> {
        let most = self.entrants.iter().map(|e| e.score).max()?;
        let mut all = self.entrants.iter().filter(|e| e.score == most);
        all.next().filter(|_| all.next().is_none())
    }
}

impl Game {
    /// What the loudspeaker there asks for now.
    pub fn asks(&self, at: Vec3) -> Sport { if self.own_speaker(at).is_some() { Sport::Siege } else { offer(&self.places.world, at, self.day(), self.did_today(at, PLAYED)) } }

    /// As if it had been played there once more.
    pub fn was_played(&mut self, at: Vec3) { let n = self.did_today(at, PLAYED).wrapping_add(1); self.set_today(at, PLAYED, n) }

    /// Somewhere one can stand, about so far from a place.
    fn stands_near(&mut self, at: Vec3, far: (f32, f32)) -> Option<Vec3> {
        (0..40).find_map(|_| {
            let (a, r) = (self.rng.range(0.0, TAU), self.rng.range(far.0, far.1));
            self.bare_ground(at + Vec3::new(a.cos() * r, 0.0, a.sin() * r))
        })
    }
    /// The ground there, if nothing stands on it and it is out of doors.
    pub(super) fn bare_ground(&self, p: Vec3) -> Option<Vec3> {
        let k = self.places.at(p)?;
        let at = Vec3::new(p.x, self.places.ground(p.x, p.z), p.z);
        (at.y > -2.0 && k.home(at + Vec3::Y * 0.5).is_none() && self.places.blocked(at + Vec3::Y * 0.1, 0.5, 1.7).is_none() && !self.places.ice(at)).then_some(at)
    }

    /// Sets one of these up. Says whether it could be.
    pub(super) fn sets_up(&mut self, p: &mut Pastime) -> bool {
        self.runs = Runs { calls: CALLS, ..Runs::default() };
        let (at, world, near) = (p.at, self.places.world, p.entrants.len());
        let way = course(&world, crossing(at));
        let r = &mut p.round;
        r.spot = at;
        match p.what {
            Sport::Hill => match self.stands_near(at, (6.0, 16.0)) { Some(s) => (r.spot, r.left) = (s, LIGHT_STAYS), None => return false },
            Sport::Parcel => {
                // Half of the way round, which is as far from here as it goes.
                let Some(to) = way.get(way.len() / 2).copied() else { return false };
                r.spot = to.with_y(self.places.ground(to.x, to.z));
                r.all = super::pastime::length(crossing(at), &way[..=way.len() / 2]) / FUSE_PACE + 6.0;
                r.left = r.all;
                r.holder = p.entrants.iter().min_by(|a, b| self.of(a.who).distance(at).total_cmp(&self.of(b.who).distance(at))).map(|e| e.who);
            }
            Sport::Scramble => {
                let many = LIGHTS.0 + LIGHTS.1 * near.saturating_sub(1);
                for _ in 0..many * 3 { if r.things.len() < many && let Some(s) = self.stands_near(at, LIGHTS_FAR) && r.things.iter().all(|t| t.distance(s) > 3.5) { r.things.push(s) } }
                if r.things.len() < 6 { return false }
            }
            Sport::Pins => {
                let (from, long) = (start(at), super::pastime::length(crossing(at), &way));
                for n in 0..PINS {
                    let m = 14.0 + n as f32 * PINS_APART;
                    if m > long { break }
                    let (c, dir) = along(from, &way, m);
                    let q = c + Vec3::new(-dir.y, 0.0, dir.x) * self.rng.range(-PINS_WIDE, PINS_WIDE);
                    r.things.push(q.with_y(self.places.ground(q.x, q.z)));
                }
                if r.things.len() < 10 { return false }
            }
            Sport::Statues => {
                let turn = self.rng.range(0.0, TAU);
                let Some(s) = (0..64).find_map(|n| { let a = turn + n as f32 * TAU / 16.0; self.bare_ground(at + Vec3::new(a.cos(), 0.0, a.sin()) * (TO_THE_LINE - (n / 16) as f32 * 5.0)) }) else { return false };
                r.spot = s;
            }
            Sport::Escort => { r.left = 100.0; r.spot = along(start(at), &way, 0.0).0 }
            Sport::Siege | Sport::Hunt => {}
            Sport::Race | Sport::Range | Sport::Mast => return false,
        }
        true
    }

    /// What everybody can work out for themselves while it goes on.
    pub(super) fn plays_along(&mut self, dt: f32) {
        let Some(p) = self.pastime.as_mut().filter(|p| p.t > 0.0) else { return };
        let r = &mut p.round;
        match p.what {
            Sport::Parcel => {
                let was = r.left;
                // The shorter the fuse, the quicker it ticks.
                let every = (r.left / r.all.max(1.0)).clamp(0.16, 1.0);
                r.left -= dt;
                if (was / every).ceil() != (r.left / every).ceil() { let at = r.holder.map_or(r.spot, |h| self.of(h)); self.news.push(super::game::News::CueAt(if every < 0.35 { Cue::Beep } else { Cue::Tick }, at + Vec3::Y)) }
            }
            Sport::Escort => {
                if r.n > 0 && r.left > 0.0 { r.all = (r.all + (HER_PACE.0 + HER_PACE.1 * f32::from(r.n.min(4) - 1)) * dt).min(her_way(p.at, &self.rings)) }
                let (at, _) = along(start(p.at), &self.rings, r.all);
                r.spot = at.with_y(self.places.ground(at.x, at.z));
            }
            Sport::Statues => {
                let ((a, _), (b, _)) = (looks(p.at, p.t - dt), looks(p.at, p.t));
                if a != b { let at = p.at; self.news.push(super::game::News::CueAt(if b { Cue::Shriek } else { Cue::Muzak }, at)) }
            }
            Sport::Hill | Sport::Siege => r.left -= dt,
            _ => {}
        }
    }

    /// Now and then one of them calls by itself, where somebody goes by who has nothing else to do.
    pub(super) fn speakers_call(&mut self, dt: f32) {
        self.runs.calls += dt;
        if self.runs.calls < CALLS || self.pastime.is_some() || Self::in_sanctuary(self.hero.at) { return }
        let all: Vec<Vec3> = self.everybody().collect();
        let at = self.places.made.values().flat_map(|k| k.stations.iter()).filter(|s| s.0 == super::chunk::Station::Speaker).map(|s| s.1).filter(|s| all.iter().any(|a| a.distance(*s) < CALLS_FROM)).min_by(|a, b| a.distance(self.hero.at).total_cmp(&b.distance(self.hero.at)));
        let Some(at) = at else { self.runs.calls = CALLS - 20.0; return };
        self.runs.calls = 0.0;
        let f = facts(self.asks(at)).map_or("", |f| f.name);
        self.tell(Tell::Toast(format!("A LOUDSPEAKER CALLS: {f}")));
        self.tell(Tell::Cue { cue: Cue::Static, at });
        if let Some((name, what, spot)) = self.worth_a_visit(chunk_of(at)) { self.tell(Tell::Seen { chunks: vec![chunk_of(at)], found: vec![super::together::Known { at: chunk_of(at), name, what, spot }] }) }
    }

    /// One of them goes on, a tenth of a second at a time.
    pub(super) fn runs_round(&mut self, mut p: Pastime, dt: f32) {
        let Some(f) = facts(p.what) else { return };
        let at = p.at;
        // Whoever comes by while it goes on is in it.
        let all: Vec<(Who, Vec3, bool, bool)> = std::iter::once((self.me, self.hero.at, self.hero.down.is_some(), self.hero.seat.is_some())).chain(self.mates.iter().map(|m| (m.id, m.at, m.down, m.pose.seat.is_some()))).collect();
        let mut news = false;
        for a in &all { if a.1.distance(at) < JOINS && !p.entrants.iter().any(|e| e.who == a.0) { p.entrants.push(Entrant { who: a.0, score: 0, time: None, wheels: false }); news = true } }
        let up: Vec<(Who, Vec3, bool)> = all.iter().filter(|a| !a.2 && p.entrants.iter().any(|e| e.who == a.0)).map(|a| (a.0, a.1, a.3)).collect();
        if !up.iter().any(|u| u.1.distance(at) < GONE || u.1.distance(p.round.spot) < GONE || p.round.things.iter().any(|t| u.1.distance(*t) < GONE)) { self.round_over(&p, 0, "NOBODY LEFT TO PLAY"); return }
        self.runs.wait -= dt;
        self.runs.told += dt;
        let near = up.len();
        let foes = |g: &Self| g.foes.iter().filter(|f| f.alive() && g.runs.foes.contains(&f.id)).count();
        let mut over: Option<(u8, String)> = None;
        match p.what {
            Sport::Siege => {
                let held = up.iter().any(|u| u.1.distance(at) < LINE);
                if !held { over = Some((by_waves(p.round.n.saturating_sub(1)), "THE LINE IS LOST".into())) }
                else if self.runs.wait <= 0.0 && (foes(self) == 0 || p.round.left <= 0.0) {
                    if p.round.n >= WAVES { over = Some((3, "THE LINE HOLDS".into())) } else {
                        p.round.n += 1;
                        (p.round.left, self.runs.wait) = (WAVE_SECONDS, WAVE_REST);
                        let before = self.comes_for(at, 2 + usize::from(p.round.n) + 2 * (near - 1), (26.0, 46.0));
                        if p.round.n >= 3 { self.heavy_comes(at, p.round.n) }
                        // Nobody found a way here: the same wave once more, in a moment.
                        if self.foes.len() == before { p.round.n -= 1; self.runs.wait = 1.0 } else { for e in &mut p.entrants { e.score = i16::from(p.round.n) } }
                        self.tell(Tell::Cue { cue: Cue::Horn, at: at + Vec3::Y * 3.0 });
                        news = true;
                    }
                }
            }
            Sport::Hill => {
                let inside = |q: Vec3| xz(q).distance(xz(p.round.spot)) < LIGHT_WIDE && (q.y - p.round.spot.y).abs() < 3.0;
                let taken = self.foes.iter().any(|f| f.alive() && f.wild() && inside(f.at));
                p.round.n = u8::from(taken);
                if !taken { for e in &mut p.entrants { if up.iter().any(|u| u.0 == e.who && inside(u.1)) { e.score += (dt * 10.0).round() as i16 } } }
                if p.round.left <= 0.0 && let Some(s) = self.stands_near(at, LIGHT_FAR) { (p.round.spot, p.round.left) = (s, LIGHT_STAYS); self.tell(Tell::Cue { cue: Cue::Chime, at: s }); news = true }
                if self.runs.wait <= 0.0 { self.runs.wait = 15.0; self.comes_for(p.round.spot, 1 + near, (24.0, 42.0)); }
                if p.t > f.seconds { over = Some((0, String::new())) }
            }
            Sport::Parcel => {
                let holder = p.round.holder.and_then(|h| up.iter().find(|u| u.0 == h)).copied();
                match holder {
                    None => p.round.holder = up.first().map(|u| u.0),
                    Some((who, here, wheels)) => {
                        if wheels { p.round.left -= dt * (HATES_ENGINES - 1.0) }
                        if here.distance(p.round.spot) < DOOR { let share = p.round.left / p.round.all.max(1.0); over = Some((1 + SPARED.iter().filter(|s| share >= **s).count() as u8, format!("DELIVERED WITH {:.0} SECONDS LEFT", p.round.left.max(0.0)))) }
                        else if self.runs.wait <= 0.0 && let Some(o) = up.iter().find(|u| u.0 != who && u.1.distance(here) < TOUCH) {
                            self.runs.wait = TOUCH_AGAIN;
                            p.round.holder = Some(o.0);
                            if p.round.n < TOUCHES { p.round.n += 1; p.round.left = (p.round.left + TOUCH_GIVES).min(p.round.all) }
                            self.tell(Tell::Cue { cue: Cue::Swap, at: o.1 });
                            news = true;
                        }
                        if over.is_none() && p.round.left <= 0.0 { self.explode(here + Vec3::Y * 0.5, BANG.0, BANG.1 * super::foe::Foe::strength(level_at(xz(here)))); over = Some((0, "IT WAS NOT A CLOCK".into())) }
                    }
                }
            }
            Sport::Hunt => match p.round.foe {
                None => if self.runs.wait <= 0.0 {
                    self.runs.wait = 1.0;
                    if let Some(s) = self.out_of_sight(at, PREY_FAR.0, PREY_FAR.1) {
                        let level = level_at(xz(at)).max(self.party_level().saturating_sub(1)).max(1) + 1;
                        let kind = *self.rng.pick(&[Kind::Warden, Kind::Boiler, Kind::Hauler]).unwrap_or(&Kind::Warden);
                        let twist = *self.rng.pick(&[Twist::Plated, Twist::Fevered, Twist::Livewire]).unwrap_or(&Twist::Plated);
                        let id = { let f = self.comes_in(kind, level, s); f.twist = Some(twist); f.most *= PREY_TOUGH; f.health = f.most; f.name = Some("THE WANTED ONE".into()); f.mood = Mood::Walk; f.id };
                        (p.round.foe, p.round.spot) = (Some(id), s);
                        self.wave(s, 2 + near, 24.0, 40.0);
                        news = true;
                    } else if p.t > 12.0 { over = Some((0, "IT GOT AWAY".into())) }
                },
                Some(id) => match self.foes.iter().find(|f| f.id == id).map(|f| (f.alive(), f.at)) {
                    Some((true, here)) => { p.round.spot = here; if p.t > f.seconds { over = Some((0, "IT GOT AWAY".into())) } }
                    gone => over = Some(if gone.is_some() || up.iter().any(|u| u.1.distance(p.round.spot) < 90.0) { (1 + PREY_SECONDS.iter().filter(|s| p.t <= **s).count() as u8, format!("TAKEN DOWN IN {:.0} SECONDS", p.t)) } else { (0, "IT GOT AWAY".into()) }),
                },
            },
            Sport::Scramble => {
                for n in 0..p.round.things.len() {
                    let t = p.round.things[n];
                    if p.flat & 1 << n != 0 { continue }
                    if let Some(u) = up.iter().find(|u| u.1.distance(t) < SNATCH) { p.flat |= 1 << n; if let Some(e) = p.entrants.iter_mut().find(|e| e.who == u.0) { e.score += 1 } self.tell(Tell::Target { at: t + Vec3::Y * 0.9, friend: false, who: u.0 }); news = true }
                }
                if p.flat.count_ones() as usize == p.round.things.len() || p.t > f.seconds { over = Some((by_share(&p, [0.95, 0.7, 0.4]), String::new())) }
            }
            Sport::Pins => {
                for u in &up {
                    let Some(was) = self.runs.was.iter().find(|w| w.0 == u.0).map(|w| w.1) else { continue };
                    let d = xz(u.1 - was);
                    if d.length() / dt < FELLS || d.length() > 12.0 { continue }
                    let wide = if u.2 { 1.5 } else { 0.9 };
                    for n in 0..p.round.things.len() {
                        if p.flat & 1 << n != 0 { continue }
                        let t = p.round.things[n];
                        let k = (xz(t - was).dot(d) / d.length_squared()).clamp(0.0, 1.0);
                        if (xz(was) + d * k).distance(xz(t)) < wide && (t.y - u.1.y).abs() < 2.5 { p.flat |= 1 << n; if let Some(e) = p.entrants.iter_mut().find(|e| e.who == u.0) { e.score += 1 } self.tell(Tell::Target { at: t + Vec3::Y * 0.9, friend: false, who: u.0 }); news = true }
                    }
                }
                if p.flat.count_ones() as usize == p.round.things.len() || p.t > f.seconds { over = Some((by_share(&p, [0.9, 0.65, 0.4]), String::new())) }
            }
            Sport::Statues => {
                let (looking, since) = looks(at, p.t);
                for u in &up {
                    let Some(was) = self.runs.was.iter().find(|w| w.0 == u.0).map(|w| w.1) else { continue };
                    let Some(e) = p.entrants.iter_mut().find(|e| e.who == u.0) else { continue };
                    if e.time.is_some() { continue }
                    if e.score == 0 { if xz(u.1).distance(xz(p.round.spot)) < AT_THE_LINE { e.score = 1; news = true; self.tell_one(u.0, Tell::Toast("NOW BACK. STAND STILL WHEN IT LOOKS.".into())); self.tell_one(u.0, Tell::Cue { cue: Cue::Ding, at: u.1 }) } continue }
                    if looking && since > LETS_STOP && (u.2 || u.1.distance(was) / dt > MOVES) {
                        e.score = 0;
                        news = true;
                        self.tell_one(u.0, Tell::Toast("IT SAW YOU. BACK TO THE LINE.".into()));
                        self.tell(Tell::Cue { cue: Cue::Laugh, at });
                        self.tell_one(u.0, Tell::Shoved { at: u.1 + Vec3::Y * 0.5, reach: 2.0, harm: 0.0, push: (u.1 - at).with_y(0.0).normalize_or_zero() * 7.0 + Vec3::Y * 3.0, away: 0.0 });
                    } else if xz(u.1).distance(xz(at)) < AT_THE_LINE { e.score = 2; e.time = Some(p.t); news = true; self.tell(Tell::Cue { cue: Cue::Ding, at }) }
                }
                if p.t > f.seconds || p.entrants.iter().all(|e| e.time.is_some()) { over = Some((0, String::new())) }
            }
            Sport::Escort => {
                let spot = p.round.spot;
                let with = up.iter().filter(|u| u.1.distance(spot) < WITH_HER).count() as u8;
                if with != p.round.n { p.round.n = with; news = true }
                let at_her = self.foes.iter().filter(|f| f.alive() && f.wild() && f.at.distance(spot) < AT_HER + f.kind.facts().wide * 0.5).count();
                if at_her > 0 { let was = p.round.left; p.round.left = (p.round.left - at_her as f32 * HURTS_HER * dt).max(0.0); if (was / 10.0).ceil() != (p.round.left / 10.0).ceil() { self.tell(Tell::Cue { cue: Cue::CarHorn, at: spot }) } }
                if self.runs.wait <= 0.0 { self.runs.wait = HER_WAVES; self.comes_for(spot, 1 + near + usize::from(p.t > 50.0), (24.0, 42.0)); }
                // They want her, until somebody is in their way.
                let after = &self.runs.foes;
                for f in self.foes.iter_mut().filter(|f| f.mind.target.is_none() && after.contains(&f.id)) { f.mind.goal = Some(spot) }
                if p.round.left <= 0.0 { over = Some((0, "SHE SAYS SHE WILL WALK NEXT TIME".into())) }
                else if p.round.all >= her_way(at, &self.rings) - 0.5 { over = Some((if p.round.left >= 80.0 { 3 } else if p.round.left >= 45.0 { 2 } else { 1 }, "SHE IS HOME. SHE GAVE YOU A SWEET.".into())) }
                else if p.t > f.seconds { over = Some((0, "SHE FELL ASLEEP ON THE WAY".into())) }
            }
            Sport::Race | Sport::Range | Sport::Mast => {}
        }
        self.runs.was = all.iter().map(|a| (a.0, a.1)).collect();
        self.pastime = Some(p.clone());
        match over {
            Some((got, words)) => self.round_over(&p, got, &words),
            None => if news || self.runs.told > TELLS && !matches!(p.what, Sport::Pins | Sport::Scramble | Sport::Statues) { self.runs.told = 0.0; self.show_pastime() },
        }
    }

    /// Some of them come for a place. Gives how many there were before.
    fn comes_for(&mut self, to: Vec3, many: usize, far: (f32, f32)) -> usize {
        let before = self.foes.len();
        self.wave(to, many, far.0, far.1);
        let mut new = Vec::new();
        for f in self.foes.iter_mut().skip(before) { (f.mood, f.mind.goal) = (Mood::Hunt, Some(to)); new.push(f.id) }
        self.runs.foes.extend(new);
        before
    }
    fn heavy_comes(&mut self, to: Vec3, n: u8) {
        let Some(s) = self.out_of_sight(to, 34.0, 52.0) else { return };
        let f = self.comes_in([Kind::Hauler, Kind::Warden, Kind::Boiler][usize::from(n) % 3], level_at(xz(to)).max(1) + n / 3, s);
        (f.mood, f.mind.goal) = (Mood::Hunt, Some(to));
        let id = f.id;
        self.runs.foes.push(id);
    }

    /// It is over: everybody gets what they earned, and the loudspeaker thinks of something else.
    fn round_over(&mut self, p: &Pastime, got: u8, words: &str) {
        let Some(f) = facts(p.what) else { return };
        let alone = p.entrants.len() < 2;
        let mut most = 0;
        for e in &p.entrants {
            let (mine, how) = match p.what {
                Sport::Hill => (LIT.iter().filter(|l| e.score >= **l).count() as u8, format!("{:.0} SECONDS IN THE LIGHT", f32::from(e.score) / 10.0)),
                Sport::Statues => match e.time { Some(t) => (1 + CROSSED.iter().filter(|s| t <= **s).count() as u8, format!("THERE IN {t:.0} SECONDS")), None => (0, "IT IS STILL LOOKING".into()) },
                Sport::Pins | Sport::Scramble => (got, if alone { format!("{} OF {}", e.score, p.round.things.len()) } else { format!("{} OF {}, {} OF THEM YOURS", p.flat.count_ones(), p.round.things.len(), e.score) }),
                _ => (got, words.to_string()),
            };
            most = most.max(mine);
            self.pays_medal(e.who, p.at, p.what, mine, if mine > 0 { format!("{}: {how}", medal(mine)) } else { how });
        }
        if !f.shared && !alone && let Some(w) = p.best().map(|w| w.who) {
            let name = self.name_of(w);
            self.tell(Tell::Toast(format!("{name} WINS")));
        }
        if most > 0 {
            self.did_deed(Deed::Game, 1);
            self.tell(Tell::Firework { at: p.at + Vec3::Y * 15.0 });
            // What was hard for all of them is paid to all of them.
            // At one's own walls once a day: it could be called all night.
            if f.shared && !f.peaceful && most > 1 && (self.own_speaker(p.at).is_none() || self.did_today(p.at, PLAYED) == 0) {
                let level = level_at(xz(p.at)).max(1);
                let mut rng = self.rng.fork();
                for e in &p.entrants { let least = if most > 2 { Rare::spoils(rng.unit(), 1.0 + 0.03 * f32::from(level)) } else { Rare::Fine }; let t = thing(&mut rng, level, 1.8, least, None); self.tell_one(e.who, Tell::Give(Loot::Item(t))) }
            }
        }
        self.tell(Tell::Cue { cue: if most > 0 { Cue::Cheer } else { Cue::Whistle }, at: p.at });
        self.was_played(p.at);
        self.ends_pastime();
    }

    /// Where whoever plays here has to go now, and what that is.
    pub fn sport_spot(&self) -> Option<(Vec3, &'static str)> {
        let p = self.pastime.as_ref()?;
        let e = p.entrants.iter().find(|e| e.who == self.me)?;
        if p.t < 0.0 || e.time.is_some() { return None }
        Some(match p.what {
            Sport::Hill => (p.round.spot, "THE LIGHT"),
            Sport::Parcel => (p.round.spot, "TO HERE"),
            Sport::Hunt if p.round.foe.is_some() => (p.round.spot, "WANTED"),
            Sport::Escort => (p.round.spot, "GRANDMOTHER"),
            Sport::Siege => (p.at, "THE LINE"),
            Sport::Statues => if e.score == 0 { (p.round.spot, "THE LINE") } else { (p.at, "BACK HERE") },
            _ => return None,
        })
    }
}

fn by_waves(held: u8) -> u8 { match held { 5.. => 3, 3 | 4 => 2, 2 => 1, _ => 0 } }
fn by_share(p: &Pastime, least: [f32; 3]) -> u8 {
    let share = p.flat.count_ones() as f32 / p.round.things.len().max(1) as f32;
    least.iter().filter(|l| share >= **l).count() as u8
}
