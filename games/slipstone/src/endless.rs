//! Runs without an end. The course comes in stretches, made up as you go and each finished by
//! the pilot before you see it; the gate at the end of one leads into the next, a little harder.

use crate::race::Handling;
use crate::{
    campaign::{Entry, Track},
    level::{Kind, Laws, Level, Skin},
    physics::{Course, Event as Happened, Runner},
    pilot::Way,
    race::{BAD, GOLD, GOOD, Launch, Phase, Racer, Rig, Run, Scene, Source},
    save::{Profile, Settings},
    sound::{Fx, Speaker},
    stage::{Kit, Stage},
};
use bevy::{light::NotShadowCaster, prelude::*};
use oz_core::rng::Rng;
use std::{
    f32::consts::{FRAC_PI_2, PI},
    sync::{Arc, Mutex},
};

pub const STYLES: [&str; 11] = ["A BIT OF ALL", "SPEEDWAY", "SKY HOPS", "ICE RIVER", "MACHINE ROW", "ROLLER COASTER", "TWISTER TUBE", "THE DROP", "PINBALL ALLEY", "SUPER SLIDE", "BOUNCE HOUSE"];
/// None of them: straight on, for when nothing else works out.
const PLAIN: u8 = 99;
pub const GRADES: [&str; 4] = ["EASY", "NORMAL", "HARD", "INSANE"];
pub const FALLS: [&str; 4] = ["ONE", "THREE", "FIVE", "ANY NUMBER"];
pub const CHASES: [&str; 3] = ["NOBODY", "THE DARK", "THE FAST DARK"];
pub const LOOKS: [&str; 6] = ["CHANGES", "SKY GARDENS", "NEON HARBOR", "GLASSWIND", "CINDERWORKS", "FAR ORBIT"];
pub const RULES: [&str; 4] = ["NORMAL", "MOON GRAVITY", "TURBO", "BOUNCY"];
pub const SEEDS: [&str; 2] = ["NEW EVERY TIME", "TODAY'S, THE SAME FOR ALL"];

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub style: u8,
    pub grade: u8,
    pub falls: u8,
    pub chase: u8,
    pub look: u8,
    pub rules: u8,
    pub seed: u64,
}

impl Plan {
    pub fn new(s: &Settings) -> Self {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let seed = if s.run_seed == 1 { now.as_secs() / 86_400 } else { now.as_nanos() as u64 | 1 << 60 };
        Self { style: s.run_style, grade: s.run_grade, falls: s.run_falls, chase: s.run_chase, look: s.run_look, rules: s.run_rules, seed }
    }

    /// What a distance is compared with: only the same kind of run.
    pub fn key(&self, handling: Handling) -> String {
        format!("{}-{}-{}-{}-{}-{}", self.style, self.grade, self.falls, self.chase, self.rules, handling as u8)
    }

    /// As it may come over the wire.
    pub fn sane(self) -> Self {
        let most = |v: u8, list: &[&str]| v.min(list.len() as u8 - 1);
        Self { style: most(self.style, &STYLES), grade: most(self.grade, &GRADES), falls: most(self.falls, &FALLS), chase: most(self.chase, &CHASES), look: most(self.look, &LOOKS), rules: most(self.rules, &RULES), seed: self.seed }
    }

    /// In a few words.
    pub fn told(&self) -> String {
        let mut out = vec![GRADES[self.grade as usize]];
        out.extend((self.chase > 0).then_some(CHASES[self.chase as usize]));
        out.extend((self.rules > 0).then_some(RULES[self.rules as usize]));
        out.push(["ONE FALL", "THREE FALLS", "FIVE FALLS", "FALLS DO NOT COUNT"][self.falls as usize]);
        out.join("   ")
    }

    pub fn most_falls(&self) -> Option<u32> {
        [Some(1), Some(3), Some(5), None][self.falls as usize % 4]
    }

    fn laws(&self) -> Laws {
        let [gravity, speed, jump, bounce] = [[100, 100, 100, 100], [45, 100, 90, 100], [100, 140, 100, 100], [100, 100, 110, 200]][self.rules as usize % 4];
        Laws { gravity, speed, jump, bounce }
    }
}

pub struct Stretch {
    pub entry: Entry,
    /// Metres along the way at each point of the route.
    along: Vec<f32>,
}

impl Stretch {
    fn new(entry: Entry) -> Self {
        let mut sum = 0.0;
        let mut last = entry.level.start().0;
        let along = entry
            .route
            .iter()
            .map(|w| {
                sum += w.at.distance(last);
                last = w.at;
                sum
            })
            .collect();
        Self { entry, along }
    }

    pub fn length(&self) -> f32 {
        self.along.last().copied().unwrap_or(1.0)
    }

    /// How far along `at` is, looking a little ahead of and behind point `near`.
    fn progress(&self, at: Vec3, near: &mut usize) -> f32 {
        let route = &self.entry.route;
        let mut best = (f32::MAX, 0.0, *near);
        for i in near.saturating_sub(4)..(*near + 10).min(route.len().saturating_sub(1)) {
            let (a, b) = (route[i].at, route[i + 1].at);
            let k = ((at - a).dot(b - a) / (b - a).length_squared().max(0.01)).clamp(0.0, 1.0);
            let gap = a.lerp(b, k).distance(at);
            if gap < best.0 {
                best = (gap, self.along[i] + (self.along[i + 1] - self.along[i]) * k, i);
            }
        }
        *near = best.2;
        best.1
    }

    /// The place `metres` along, and the way it leads.
    fn place(&self, metres: f32) -> (Vec3, Vec3) {
        let route: &[Way] = &self.entry.route;
        let i = self.along.partition_point(|m| *m < metres).clamp(1, route.len() - 1);
        let (a, b) = (route[i - 1].at, route[i].at);
        let k = (metres - self.along[i - 1]) / (self.along[i] - self.along[i - 1]).max(0.01);
        (a.lerp(b, k.clamp(-3.0, 1.0)), (b - a).normalize_or(Vec3::NEG_Z))
    }
}

/// Stretches from the host of a room. Nobody makes their own there: the same sums can come out a
/// hair different on another kind of computer, and with them the course.
static GIVEN: Mutex<Made> = Mutex::new(Vec::new());

/// As it goes over the wire: the level, and the points of the way.
pub fn pack(s: &Stretch) -> (Vec<u8>, Vec<[f32; 3]>) {
    (s.entry.level.to_bytes(), s.entry.route.iter().map(|w| w.at.into()).collect())
}

pub fn receive(plan: Plan, n: u32, level: &[u8], way: &[[f32; 3]]) {
    let points = || way.iter().map(|p| Vec3::from(*p));
    let Some(level) = Level::from_bytes(level).filter(|_| way.len() > 1 && points().all(|p| p.is_finite())) else { return };
    let route = points().map(|at| Way { at, speed: 10.0, act: crate::pilot::Act::Roll }).collect();
    let mut all = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|m| m.0 == plan && m.1 != n);
    all.push((plan, n, Arc::new(Stretch::new(Entry { level, route }))));
}

fn given(plan: &Plan, n: u32) -> Option<Arc<Stretch>> {
    GIVEN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|m| m.0 == *plan && m.1 == n).map(|m| m.2.clone())
}

/// The stretch if it is made; else somebody sets to work on it.
pub fn ready(plan: &Plan, n: u32) -> Option<Arc<Stretch>> {
    static MAKING: Mutex<Option<(Plan, u32)>> = Mutex::new(None);
    let had = MADE.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|m| m.0 == *plan && m.1 == n).map(|m| m.2.clone());
    let mut making = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    if had.is_none() && *making != Some((*plan, n)) {
        *making = Some((*plan, n));
        ahead(*plan, n);
    }
    had
}

type Made = Vec<(Plan, u32, Arc<Stretch>)>;
static MADE: Mutex<Made> = Mutex::new(Vec::new());

/// The nth stretch of a run; the same plan always gives the same.
pub fn stretch(plan: &Plan, n: u32) -> Arc<Stretch> {
    let find = || MADE.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|m| m.0 == *plan && m.1 == n).map(|m| m.2.clone());
    if let Some(had) = find() {
        return had;
    }
    let made = Arc::new(Stretch::new(make(plan, n)));
    let mut all = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if all.len() > 6 {
        // (The first one stays: starting over needs it.)
        let old = all.iter().position(|m| m.1 != 0 || m.0 != *plan).unwrap_or(0);
        all.remove(old);
    }
    all.push((*plan, n, made.clone()));
    made
}

fn make(plan: &Plan, n: u32) -> Entry {
    // (Falls and chase do not change the course: the same day's run is the same for everyone.)
    let seed = (plan.seed ^ (plan.style as u64) << 20 ^ (plan.grade as u64) << 24 ^ (plan.rules as u64) << 28).wrapping_add((n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let mut rng = Rng::new(seed);
    let hard = (plan.grade as f32 * 0.24 + n as f32 * (0.05 + plan.grade as f32 * 0.02)).min(1.15);
    let world = if plan.look == 0 { ((plan.seed % 5) as u32 + n) as u8 % 5 } else { plan.look - 1 };
    for tries in 0..60 {
        // Tamer each time it turned out not to be possible.
        let mut entry = lay(&mut rng, plan, hard * (1.0 - tries as f32 * 0.02).max(0.2), 7 + (n as usize).min(4), world);
        entry.level.laws = plan.laws();
        let course = Course::new(&entry.level);
        if let Some((drove, _)) = crate::pilot::best(&course, &entry.route)
            && drove.falls == 0
        {
            return entry;
        }
    }
    let mut plain = lay(&mut rng, &Plan { style: PLAIN, rules: 0, ..*plan }, 0.0, 6, world);
    plain.level.laws = plan.laws();
    plain
}

fn lay(rng: &mut Rng, plan: &Plan, hard: f32, parts: usize, world: u8) -> Entry {
    let mut t = Track::new("ENDLESS", "How far can you get?");
    // Even numbers from easy to hard, give or take.
    let pick = |rng: &mut Rng, easy: f32, tough: f32| -> i32 {
        let k = (hard + rng.range(-0.15, 0.15)).clamp(0.0, 1.2);
        ((easy + (tough - easy) * k) * 0.5).round() as i32 * 2
    };
    let width = pick(rng, 14.0, 8.0).max(6);
    t.wide(width);
    if plan.style == 3 {
        t.skin = Skin::Ice;
    }
    if plan.rules == 2 {
        t.pace(18.0);
    }
    t.flat(40);
    let mut last = 99;
    // These are long, or lead a long way down.
    let parts = match plan.style {
        6 | 7 => parts.div_ceil(3) + 1,
        8 | 9 => parts.div_ceil(2) + 1,
        _ => parts,
    };
    for part in 0..parts {
        // Bends lead back to straight ahead, so the way never crosses itself.
        let side = match t.rot {
            1 => 1,
            3 => -1,
            _ => if rng.chance(0.5) { 1 } else { -1 },
        };
        let straight = t.rot == 0;
        let choices: &[u8] = match plan.style {
            0 => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 20, 22, 23, 26],
            1 => &[0, 0, 1, 4, 5, 6, 9, 16],
            2 => &[0, 2, 2, 3, 3, 10, 11],
            3 => &[0, 0, 1, 7, 8, 17],
            4 => &[0, 12, 13, 14, 15, 18],
            5 => &[1, 5, 7, 8, 9, 9, 16],
            6 => &[20, 20, 21, 16],
            7 => &[24, 25],
            8 => &[22, 27, 13],
            9 => &[23, 28, 8, 29],
            10 => &[10, 26, 26, 3],
            _ => &[0, 1],
        };
        let mut what = choices[rng.below(choices.len())];
        for _ in 0..6 {
            if what != last {
                break;
            }
            what = choices[rng.below(choices.len())];
        }
        // Back to straight ahead before long.
        if !straight && what != 0 && rng.chance(0.6) {
            what = 0;
        }
        last = what;
        let bank = pick(rng, 34.0, 28.0);
        match what {
            0 => { let (r, drop) = (pick(rng, 34.0, 22.0), pick(rng, 0.0, 10.0)); t.bend(side, r, bank, -drop.max(0)).flat(16); }
            1 => { let d = pick(rng, 8.0, 24.0); t.hill(-d, d * 2 + 14).flat(18); }
            2 => { let l = pick(rng, 8.0, 18.0); t.flat(16).gap(l, 0).flat(28); }
            3 => {
                // Stones across the sky.
                let (l, size) = (pick(rng, 6.0, 12.0), pick(rng, 18.0, 12.0));
                t.flat(12).pace(11.0);
                for _ in 0..3 {
                    t.gap(l, 0).flat(size);
                }
                t.pace(16.0).gap(l, -2).flat(26);
            }
            4 => { let s = pick(rng, 28.0, 36.0); t.flat(12).boost(6, s).flat(36).bend(side, 44, 42, -4).flat(18); }
            5 => { let r = pick(rng, 8.0, 10.0); t.flat(14).boost(8, 32).flat(14).looped(r, side).flat(28); }
            6 => { let l = pick(rng, 26.0, 40.0); t.flat(12).boost(8, 30).ramp(6, 14).fly(l, -10).wide(width.max(14)).flat(50).wide(width); }
            7 => { let h = pick(rng, 2.0, 4.0); t.wave(48, -8, h.max(2), 3).flat(18); }
            8 => { t.flat(8).tube(8, 46, -8).flat(20); }
            9 => { let r = pick(rng, 30.0, 24.0); t.spiral(side, r, 34, -(r + 4), 4).flat(20); }
            10 => { let up = pick(rng, 4.0, 10.0); t.flat(14).bounce(16, 14, up, 10.0).flat(28); }
            11 => {
                // A floor that does not wait.
                t.flat(10);
                for _ in 0..pick(rng, 3.0, 6.0) {
                    t.put(Kind::Crumble, [0, 0, 4], &[8, 8, 4]);
                    t.at = t.spot([0, 0, 8]);
                }
                t.way_at([0, 0, 0], crate::pilot::Act::Roll);
                t.flat(20);
            }
            12 => { let s = pick(rng, 50.0, 36.0); t.flat(14).ferry(18, 0, s).flat(20); }
            13 => { let s = pick(rng, 56.0, 40.0); t.flat(14).pinwheel(18, s, if hard > 0.7 { 3 } else { 2 }).flat(18); }
            14 => { t.flat(12).piano(40, 2, 40).flat(18); }
            15 => { t.flat(12).logs(5, 5).flat(20); }
            16 => { t.flat(12).boost(6, 34).flat(12).corkscrew(8, 50, side).flat(24); }
            17 => { let r = pick(rng, 28.0, 22.0); t.bend(side, r, bank, -4).flat(8).bend(-side, r, bank, -4).flat(18); }
            20 | 21 => {
                // One tube, or one that lets go above the next.
                let mut drum = |t: &mut Track, long: i32| {
                    let turn = pick(rng, 130.0, 70.0);
                    let (holes, drop) = (pick(rng, 2.0, 9.0).clamp(1, 9), pick(rng, 6.0, 14.0));
                    t.drum(10, long, -drop, [turn, holes, rng.below(100) as i32, rng.below(2) as i32]);
                };
                t.wide(8).flat(14).pace(12.0);
                drum(&mut t, 60);
                if what == 21 {
                    t.at = t.spot([0, -5, 0]);
                    drum(&mut t, 50);
                }
                t.wide(width.max(12)).flat(24).pace(16.0).wide(width);
            }
            24 | 25 => {
                let floors: Vec<[i32; 5]> = (0..4 + rng.below(3))
                    .map(|_| {
                        let gaps = if hard > 0.8 { 1 + rng.below(2) } else { 2 + rng.below(2) } as i32;
                        let hot = (pick(rng, 0.0, 5.0) + rng.below(2) as i32 - 1).clamp(0, gaps * 2);
                        [pick(rng, 120.0, 60.0), gaps, hot, rng.below(100) as i32, rng.below(2) as i32]
                    })
                    .collect();
                t.wide(10).flat(16).shaft(12, 10, &floors).wide(width.max(12)).flat(28).wide(width);
            }
            22 | 27 => {
                let rows = pick(rng, 4.0, 8.0);
                t.flat(8).wide(24).pace(12.0).pinball(rows, 14, side).pace(16.0).wide(width).flat(20);
            }
            23 | 28 | 29 => {
                // Half-pipes, straight and round corners, all downhill.
                t.flat(10);
                for turn in [0, side, 0, -side, 0].into_iter().skip(rng.below(2)).take(if what == 29 { 3 } else { 5 }) {
                    let drop = pick(rng, 8.0, 14.0);
                    if turn == 0 {
                        t.lead(Kind::Pipe, &[10, 40, -drop]);
                    } else {
                        t.lead(Kind::PipeBend, &[28, 10, -drop / 2, (turn > 0) as i32]);
                    }
                }
                t.wide(width.max(14)).flat(30).wide(width);
            }
            26 => {
                t.flat(14);
                for _ in 0..2 + rng.below(2) {
                    let up = pick(rng, 0.0, 6.0);
                    t.bounce(16, 14, up, 10.0).flat(20);
                }
                t.flat(12);
            }
            _ => { t.flat(16).dodge(Kind::Hammer, 8, &[width + 4, 4, 65, pick(rng, 34.0, 26.0), 0], 16).flat(20); }
        }
        if part % 2 == 1 {
            t.check();
        }
    }
    while t.rot != 0 {
        let side = if t.rot == 3 { -1 } else { 1 };
        t.bend(side, 30, 34, 0).flat(12);
    }
    t.flat(16).goal();
    t.build(world)
}

// ---- Running it ---------------------------------------------------------------------------

/// The run going on.
#[derive(Resource, Default)]
pub struct Trek {
    plan: Option<Plan>,
    now: Option<Arc<Stretch>>,
    n: u32,
    /// Metres of the stretches before.
    before: f32,
    near: usize,
    here: f32,
    pub far: f32,
    /// Where the dark is, along this stretch.
    dark: f32,
    falls: u32,
    waited: f32,
    beat: f32,
    pub over: Option<Over>,
    /// In a room: the next stretch has not come yet.
    pub waits: bool,
    /// Best before this run.
    pub best: f32,
    said: u32,
    /// Where its distance goes in the profile.
    key: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Over {
    pub metres: f32,
    pub stretches: u32,
    pub best: bool,
    pub caught: bool,
}

impl Trek {
    /// A run given up half way still counts for as far as it went.
    fn keep(&self, profile: &mut Profile) {
        if self.over.is_none() && self.far > self.best && !self.key.is_empty() && profile.went(&self.key, self.far as u32) {
            profile.save();
        }
    }

    pub fn falls_left(&self) -> Option<u32> {
        self.plan?.most_falls().map(|m| m.saturating_sub(self.falls))
    }

    /// Metres between the marble and the dark.
    pub fn behind(&self) -> Option<f32> {
        (self.plan?.chase > 0).then_some(self.here - self.dark)
    }
}

/// The wall of dark, where there is one.
#[derive(Component)]
pub struct Dark;

/// How long the dark waits before it sets off.
const HEAD_START: f32 = 3.0;

#[allow(clippy::too_many_arguments)]
pub fn go(
    time: Res<Time>,
    mut trek: ResMut<Trek>,
    mut run: ResMut<Run>,
    mut stage: ResMut<Stage>,
    mut racers: Query<&mut Racer>,
    mut profile: ResMut<Profile>,
    mut speaker: ResMut<Speaker>,
    mut sparks: ResMut<crate::fx::Sparks>,
    mut rigs: Query<&mut Rig>,
    scene: Res<Scene>,
    club: Res<crate::online::Club>,
) {
    let together = run.source == Source::Online;
    let plan = match run.source {
        Source::Endless(plan) => Some(plan),
        Source::Online => club.endless(),
        _ => None,
    };
    let Some(plan) = plan else {
        if trek.plan.is_some() {
            trek.keep(&mut profile);
            *trek = Trek::default();
        }
        return;
    };
    // Who is home already looks on: wherever the one they watch is.
    if together && trek.over.is_some() && trek.plan == Some(plan) {
        let watched = run.watch.and_then(|e| racers.get(e).ok()).and_then(|r| r.remote.as_ref().map(|f| f.stretch));
        if let Some(there) = watched.filter(|n| *n != trek.n).and_then(|n| given(&plan, n).map(|s| (n, s))) {
            trek.n = there.0;
            stage.show(&there.1.entry.level, 1, false);
            run.level = there.1.entry.level.clone();
            trek.now = Some(there.1);
        }
        return;
    }
    let Some(mut racer) = racers.iter_mut().find(|r| r.seat.is_some()) else { return };
    if *scene != Scene::Race {
        return;
    }
    // A fresh start.
    if trek.plan != Some(plan) || run.phase == Phase::Ready && trek.waited != 0.0 || trek.over.is_some() && run.phase == Phase::Ready {
        trek.keep(&mut profile);
        let key = plan.key(run.handling);
        let now = if together { given(&plan, 0) } else { Some(stretch(&plan, 0)) };
        if now.is_none() {
            return;
        }
        *trek = Trek { key, plan: Some(plan), now, dark: -16.0, best: profile.far(&plan.key(run.handling)) as f32, ..default() };
        if !together {
            ahead(plan, 1);
        }
    }
    let Some(now) = trek.now.clone() else { return };
    if run.phase != Phase::Going || run.paused {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    trek.waited += dt;
    let mut near = trek.near;
    trek.here = now.progress(racer.run.pos, &mut near);
    trek.near = near;
    trek.far = trek.far.max(trek.before + trek.here);
    // Through the gate and straight on.
    if racer.run.finished.is_some() {
        racer.events.retain(|e| !matches!(e, Happened::Finish { .. }));
        let next = if together {
            let next = given(&plan, trek.n + 1);
            trek.waits = next.is_none();
            let Some(next) = next else { return };
            next
        } else {
            ahead(plan, trek.n + 2);
            stretch(&plan, trek.n + 1)
        };
        let gap = trek.here - trek.dark;
        trek.before += now.length();
        trek.n += 1;
        trek.near = 0;
        trek.here = 0.0;
        trek.dark = -gap.min(60.0);
        stage.show(&next.entry.level, 1, false);
        run.level = next.entry.level.clone();
        let old = racer.run.clone();
        let speed = old.vel.xz().length().clamp(8.0, 26.0);
        let mut me = Runner::new(&stage.course);
        let way = Quat::from_rotation_y(me.facing as f32 * FRAC_PI_2) * Vec3::NEG_Z;
        me.vel = way * speed;
        (me.ticks, me.falls, me.cuts, me.nature, me.own_wait, me.power, me.rot) = (old.ticks, old.falls, old.cuts + 1, old.nature, old.own_wait, old.power, old.rot);
        racer.was = (me.pos, me.rot);
        racer.run = me;
        racer.say(format!("STRETCH {}", trek.n + 1), GOLD, 1.8);
        speaker.play(Fx::Stretch);
        racer.flash(GOLD, 0.6);
        sparks.ring(racer.run.pos, GOLD, 40);
        for mut rig in &mut rigs {
            rig.kick(1.0);
        }
        trek.now = Some(next);
        return;
    }
    // A round number, every so often; and the moment the old best is passed.
    let hundred = (trek.far / 100.0) as u32;
    if trek.best > 20.0 && trek.far > trek.best && trek.said != u32::MAX {
        trek.said = u32::MAX;
        racer.say("NEW BEST!", GOLD, 2.0);
        speaker.play(Fx::Record);
        let pos = racer.run.pos;
        sparks.confetti(pos + Vec3::Y, 40);
    } else if trek.said != u32::MAX && hundred > trek.said {
        trek.said = hundred;
        racer.say(format!("{} M", hundred * 100), Vec3::ONE, 1.2);
        speaker.play_as(Fx::Mark, 0.7, 1.0 + (hundred % 10) as f32 * 0.05);
        racer.flash(Vec3::ONE, 0.25);
    }
    if racer.run.falls > trek.falls {
        trek.falls = racer.run.falls;
        let mut near = near.saturating_sub(12);
        // Back at a gate behind: look for it from the start of the stretch.
        let mut best = f32::MAX;
        for (i, w) in now.entry.route.iter().enumerate() {
            let gap = w.at.distance(racer.run.pos);
            if gap < best {
                (best, near) = (gap, i.saturating_sub(1));
            }
        }
        trek.here = now.progress(racer.run.pos, &mut near);
        trek.near = near;
        trek.dark = trek.dark.min(trek.here - 24.0);
        match trek.falls_left() {
            Some(1) => racer.say("LAST ONE", BAD, 1.8),
            Some(n) if n > 0 => racer.say(format!("{n} FALLS LEFT"), BAD, 1.8),
            _ => {}
        }
    }
    let mut caught = false;
    if plan.chase > 0 && trek.waited > HEAD_START {
        let pace = [0.0, 6.5, 10.0][plan.chase as usize % 3] * (1.0 + plan.grade as f32 * 0.08 + trek.n as f32 * 0.06);
        // Never so far behind that it is forgotten.
        trek.dark = (trek.dark + pace * dt).max(trek.here - 70.0);
        caught = trek.dark > trek.here;
        // A heart beating faster the nearer it is.
        let gap = trek.here - trek.dark;
        trek.beat -= dt;
        if gap < 26.0 && trek.beat <= 0.0 && !caught {
            trek.beat = 0.42 + gap.max(0.0) * 0.022;
            speaker.play_as(Fx::Heart, 1.0 - gap.max(0.0) / 40.0, 1.0);
        }
    }
    if caught || trek.falls_left() == Some(0) {
        let best = profile.went(&plan.key(run.handling), trek.far as u32) && racer.pilot.is_none();
        trek.over = Some(Over { metres: trek.far, stretches: trek.n + 1, best, caught });
        racer.run.finished = Some(racer.run.ms());
        racer.say(if best { "NEW BEST" } else if caught { "THE DARK HAS YOU" } else { "RUN OVER" }, if best { GOOD } else { BAD }, 3.0);
        speaker.play(if best { Fx::Record } else { Fx::Fall });
        run.phase = Phase::Done(0.0);
        profile.save();
    }
}

impl Trek {
    /// Which stretch of a room's run we are on.
    pub fn stretch(&self) -> u32 {
        self.n
    }
}

/// Makes a stretch while the one before is being rolled.
fn ahead(plan: Plan, n: u32) {
    std::thread::spawn(move || stretch(&plan, n));
}

pub fn dark(
    mut commands: Commands,
    trek: Res<Trek>,
    run: Res<Run>,
    time: Res<Time>,
    mut kit: ResMut<Kit>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut walls: Query<(Entity, &mut Transform), With<Dark>>,
) {
    let place = match (run.source.clone(), trek.now.as_ref(), trek.plan) {
        (Source::Endless(_) | Source::Online, Some(now), Some(plan)) if plan.chase > 0 && (trek.over.is_none() || run.source != Source::Online) && matches!(run.phase, Phase::Going | Phase::Done(_)) => Some(now.place(trek.dark)),
        _ => None,
    };
    let Some((at, way)) = place else {
        walls.iter().for_each(|w| commands.entity(w.0).despawn());
        return;
    };
    let t = time.elapsed_secs();
    let pose = Transform::from_translation(at + Vec3::Y * 1.5).looking_to(way, Vec3::Y).with_scale(Vec3::splat(1.0 + (t * 5.0).sin() * 0.03));
    if let Some((_, mut had)) = walls.iter_mut().next() {
        *had = pose;
        return;
    }
    // (Seen from the front only: it reaches the camera before the marble, and must not cover the view.)
    let night = kit.cached_public(&mut materials, "the dark", || StandardMaterial { base_color: Color::linear_rgba(0.01, 0.0, 0.02, 0.93), alpha_mode: AlphaMode::Blend, unlit: true, fog_enabled: false, ..default() });
    let edge = kit.glow(&mut materials, Vec3::new(1.0, 0.05, 0.35), 7.0);
    let (disc, torus) = (kit.disc.clone(), kit.thin_torus.clone());
    commands.spawn((Dark, pose, Visibility::default())).with_children(|c| {
        for i in 0..4 {
            let k = i as f32;
            c.spawn((Mesh3d(disc.clone()), MeshMaterial3d(night.clone()), Transform::from_xyz(0.0, 0.0, k * 1.6).with_rotation(Quat::from_rotation_y(PI)).with_scale(Vec3::splat(22.0 - k * 1.5)), NotShadowCaster));
        }
        for i in 0..3 {
            let k = i as f32;
            c.spawn((
                Mesh3d(torus.clone()),
                MeshMaterial3d(edge.clone()),
                Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)).with_scale(Vec3::new(11.0 - k * 3.4, 3.0, 11.0 - k * 3.4)),
                crate::marbles::Whirl(Vec3::new(0.3 - k * 0.3, 1.0, 0.2), 1.4 - k * 1.1),
                NotShadowCaster,
            ));
        }
    });
}

/// Lets the pilot roll, for pictures and checks.
pub fn autopilot(world: &mut World) {
    let trek = world.resource::<Trek>();
    let Some(plan) = trek.plan else { return };
    // (Made here even in a room: only then does the way say what to do at each point.)
    let now = stretch(&plan, trek.n);
    // (Kept for good: a handful of stretches, only ever in a script.)
    let now: &'static Stretch = Box::leak(Box::new(Stretch::new(Entry { level: now.entry.level.clone(), route: now.entry.route.clone() })));
    let nerve = crate::pilot::best(&Course::new(&now.entry.level), &now.entry.route).map_or(1.0, |b| b.1);
    let mut racers = world.query::<&mut Racer>();
    for mut racer in racers.iter_mut(world).filter(|r| r.remote.is_none()) {
        racer.pilot = Some(crate::pilot::Pilot::new(&now.entry.route, nerve));
    }
    let mut run = world.resource_mut::<Run>();
    if run.phase == Phase::Ready {
        run.phase = Phase::Going;
    }
}

/// Starts a run as the settings have it.
pub fn launch(settings: &Settings, plan: Option<Plan>) -> Launch {
    let plan = plan.unwrap_or_else(|| Plan::new(settings));
    Launch { source: Source::Endless(plan), level: stretch(&plan, 0).entry.level.clone(), players: vec![crate::controls::Hold::Anything], from: None, again: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stretch_from_the_host_is_the_same_course() {
        for style in [0, 6, 7] {
            let plan = Plan { style, grade: 1, falls: 1, chase: 1, look: 0, rules: 0, seed: 9 };
            let mine = Stretch::new(make(&plan, 1));
            let (level, way) = pack(&mine);
            assert!(level.len() + way.len() * 12 < 12_000, "{} and {}", level.len(), way.len());
            receive(plan, 1, &level, &way);
            let theirs = given(&plan, 1).unwrap();
            assert_eq!((&theirs.entry.level, theirs.length()), (&mine.entry.level, mine.length()));
            receive(plan, 2, &level[..20], &way);
            receive(plan, 2, &level, &[[f32::NAN; 3]; 9]);
            assert!(given(&plan, 2).is_none());
        }
    }

    #[test]
    fn stretches_are_long_repeat_exactly_and_can_be_finished() {
        let mut plain = 0;
        for style in 0..STYLES.len() as u8 {
            for (grade, n) in [(0, 0), (1, 2), (3, 6)] {
                let plan = Plan { style, grade, falls: 1, chase: 0, look: 0, rules: (style + grade) % 4, seed: 77 + style as u64 };
                let began = std::time::Instant::now();
                let s = Stretch::new(make(&plan, n));
                println!("{} {} {n}: {:.0} m, {} pieces, {:?}", STYLES[style as usize], GRADES[grade as usize], s.length(), s.entry.level.pieces.len(), began.elapsed());
                assert!(s.length() > 90.0);
                plain += (s.entry.level.pieces.len() < 14 && style != 1) as u32;
                assert_eq!(s.entry.level, make(&plan, n).level);
                let course = Course::new(&s.entry.level);
                assert!(crate::pilot::best(&course, &s.entry.route).is_some_and(|(d, _)| d.falls == 0));
                // Along the way the metres only grow.
                let mut near = 0;
                assert!(s.progress(s.entry.route[0].at, &mut near) < 40.0);
                let half = s.place(s.length() * 0.5).0;
                let mut near = s.entry.route.iter().position(|w| w.at.distance(half) < 60.0).unwrap_or(0);
                assert!(s.progress(half, &mut near) > 20.0);
            }
        }
        assert!(plain < 4, "{plain} were made plain");
    }
}
