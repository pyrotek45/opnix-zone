//! The proving ground: battles fought with nobody watching, to see whether every unit is worth
//! its price and has something that beats it, and whether bots finish what they begin.
//! `cargo run --release -p faultline --example balance` prints the tables.

use crate::{
    data::{Kind, People, Skill, Study, TICKS},
    land::{Land, Lay},
    mind::Level,
    rules::Mode,
    world::{Cmd, Seat, Stance, Want, World},
};
use glam::Vec2;
use std::sync::Arc;

/// One side of a trial: so many of each.
pub type Crowd = [(Kind, u32)];

/// How a trial ended.
#[derive(Clone, Copy, Debug)]
pub struct Outcome {
    /// Of what each side brought, by worth and health: what is left, 0 to 1.
    pub left: [f32; 2],
    pub seconds: f32,
}

impl Outcome {
    /// From -1 (the second side lost nothing) to 1 (the first lost nothing).
    pub fn score(&self) -> f32 {
        self.left[0] - self.left[1]
    }
}

/// What a trial is like.
#[derive(Clone, Copy, Debug)]
pub struct Trial {
    /// Both sides have learned what there is.
    pub studied: bool,
    /// The first side waits, dug in where it can.
    pub waits: bool,
    /// Tiles between them at the start.
    pub apart: f32,
    pub seed: u64,
}

impl Default for Trial {
    fn default() -> Self {
        Self { studied: false, waits: false, apart: 16.0, seed: 7 }
    }
}

fn arena() -> Arc<Land> {
    let mut land = Land::blank(64, 48);
    land.starts = vec![(8, 24), (56, 24)];
    Arc::new(land)
}

/// Two crowds in an open field, each used the way a good player would.
pub fn battle(a: &Crowd, b: &Crowd, how: Trial) -> Outcome {
    let land = arena();
    let people = |c: &Crowd| c.first().map_or(People::Anvil, |x| x.0.def().people);
    let seats = [a, b].map(people).into_iter().enumerate().map(|(i, p)| Some(Seat { people: if p == People::Wild { People::Anvil } else { p }, team: i as u8, start: 9, bot: None })).collect::<Vec<_>>();
    let mut w = World::new(land, &seats, how.seed, Mode::Story);
    w.open = true;
    if how.studied {
        for p in 0..2 {
            for s in Study::ALL {
                w.players[p].studies[s as usize] = 1;
            }
        }
    }
    // In ranks, the short-armed in front, on both sides of the middle.
    for (side, crowd) in [a, b].into_iter().enumerate() {
        let mut all: Vec<Kind> = crowd.iter().flat_map(|(k, n)| std::iter::repeat_n(*k, *n as usize)).collect();
        all.sort_by(|x, y| x.def().reach().total_cmp(&y.def().reach()));
        let sign = if side == 0 { -1.0 } else { 1.0 };
        let (mut x, mut y, mut deep) = (32.0 + sign * how.apart * 0.5, 0.0f32, 0.0f32);
        const FRONT: f32 = 13.0;
        let mut rank: Vec<(Kind, f32)> = Vec::new();
        let mut flush = |rank: &mut Vec<(Kind, f32)>, x: f32, y: f32| {
            for (k, at) in rank.drain(..) {
                w.add(k, side as u8, Vec2::new(x, 24.0 + at - y * 0.5)).energy = k.def().energy * 0.6;
            }
        };
        for k in all {
            let wide = k.def().radius * 2.0 + 0.2;
            if y + wide > FRONT {
                flush(&mut rank, x, y);
                x += sign * (deep + 0.2);
                (y, deep) = (0.0, 0.0);
            }
            rank.push((k, y + wide * 0.5));
            y += wide;
            deep = deep.max(wide);
        }
        flush(&mut rank, x, y);
    }
    let sum = |w: &World, side: u8| w.bodies.iter().filter(|b| b.owner == side && b.kind.is_army() && !b.kind.is_brief()).map(|b| b.kind.def().worth() * ((b.hp.max(0.0) + b.shield) / (w.full(b.kind) + b.kind.def().shield))).sum::<f32>();
    let start = [sum(&w, 0), sum(&w, 1)];
    let ids = |w: &World, side: u8| w.bodies.iter().filter(|b| b.owner == side && b.alive()).map(|b| b.id).collect::<Vec<u32>>();
    let mut cmds: Vec<(u8, Cmd)> = Vec::new();
    for side in 0..2u8 {
        if side == 1 || !how.waits {
            let to = Vec2::new(if side == 0 { 44.0 } else { 20.0 }, 24.0);
            cmds.push((side, Cmd::Order { units: ids(&w, side), want: Want::Fight(to), queue: false }));
        }
    }
    const LONGEST: u32 = 75;
    let mut quiet = 0;
    for t in 0..LONGEST * TICKS {
        w.step(std::mem::take(&mut cmds));
        if t % 4 == 0 {
            for side in 0..2u8 {
                hands(&w, side, how.waits && side == 0, &mut cmds);
            }
        }
        let now = [sum(&w, 0), sum(&w, 1)];
        if now[0] <= 0.0 || now[1] <= 0.0 {
            break;
        }
        // Neither can touch the other any more.
        let fights = w.events.iter().any(|e| matches!(e, crate::world::Event::Fired { .. }));
        quiet = if fights { 0 } else { quiet + 1 };
        if quiet > 12 * TICKS {
            break;
        }
        if t % 40 == 39 {
            for side in 0..2u8 {
                let foes: Vec<Vec2> = w.bodies.iter().filter(|b| b.owner == 1 - side && b.alive() && b.kind.is_army()).map(|b| b.at).collect();
                if let Some(to) = foes.first() && (side == 1 || !how.waits) {
                    let idle: Vec<u32> = w.bodies.iter().filter(|b| b.owner == side && b.idle() && b.target == 0 && b.stance == Stance::Up).map(|b| b.id).collect();
                    if !idle.is_empty() {
                        cmds.push((side, Cmd::Order { units: idle, want: Want::Fight(*to), queue: false }));
                    }
                }
            }
        }
    }
    Outcome { left: [0, 1].map(|s| sum(&w, s as u8) / start[s].max(1.0)), seconds: w.seconds() }
}

/// What a good player's fingers do in a fight.
fn hands(w: &World, side: u8, waits: bool, out: &mut Vec<(u8, Cmd)>) {
    let foes: Vec<&crate::world::Body> = w.bodies.iter().filter(|b| b.owner == 1 - side && b.alive() && b.kind.is_army()).collect();
    let mine: Vec<&crate::world::Body> = w.bodies.iter().filter(|b| b.owner == side && b.alive() && b.kind.is_army()).collect();
    let me = &w.players[side as usize];
    for b in &mine {
        let Some(foe) = foes.iter().min_by(|x, y| b.apart(x).total_cmp(&b.apart(y))) else { return };
        let far = b.apart(foe);
        let mut cast = |skill, at, who| out.push((side, Cmd::Cast { units: vec![b.id], skill, at, who, queue: false }));
        let ground = foes.iter().any(|f| !f.flies());
        let crowd = |p: Vec2, r: f32| foes.iter().filter(|f| f.at.distance(p) < r).count();
        match b.kind {
            Kind::Burr if b.stance == Stance::Up && (waits || far < 9.0) => cast(Skill::Dig, b.at, 0),
            Kind::Howitzer if b.stance == Stance::Up && ground && (waits || far < 12.0 && far > 3.5) => cast(Skill::Dig, b.at, 0),
            Kind::Thornback if b.stance == Stance::Up && ground && (waits || far < 7.8) => cast(Skill::Dig, b.at, 0),
            Kind::Thornback | Kind::Howitzer if b.dug() && !waits && far > 13.0 => cast(Skill::Dig, b.at, 0),
            Kind::Pike | Kind::Longbore if me.knows(Study::Redline) && b.haste == 0 && b.rest == 0 && far < 7.0 && b.hp > 30.0 => cast(Skill::Redline, b.at, 0),
            Kind::Warden if b.energy >= 50.0 && b.rest == 0 && far < 9.0 && !w.zones.iter().any(|z| z.at.distance(b.at) < 3.5 && z.what == crate::world::What::Dome) => cast(Skill::Barrier, b.at, 0),
            Kind::Chorus if b.energy >= 75.0 && b.rest == 0 && me.knows(Study::Discord) => {
                if let Some((n, at)) = foes.iter().filter(|f| f.at.distance(b.at) < 10.0).map(|f| (crowd(f.at, 2.0), f.at)).max_by_key(|x| x.0) && n >= 3 && mine.iter().filter(|m| m.at.distance(at) < 2.5).count() * 2 < n && !w.zones.iter().any(|z| z.at.distance(at) < 2.5) {
                    cast(Skill::Storm, at, 0);
                }
            }
            Kind::Matriarch if b.energy >= 50.0 && b.rest == 0 && far < 11.0 && ground => cast(Skill::Brood, b.at + (foe.at - b.at).clamp_length_max(6.0), 0),
            Kind::Nurse if b.energy >= 50.0 && b.rest == 0 => {
                if let Some(t) = mine.iter().find(|t| t.id != b.id && w.full(t.kind) - t.hp > 90.0 && t.at.distance(b.at) < 6.5 && t.kind.def().people == People::Bloom) {
                    cast(Skill::Mend, t.at, t.id);
                }
            }
            _ if let Some((skill, at, who)) = crate::mind::trick(w, b, &mine, &foes) => cast(skill, at, who),
            Kind::Prism if b.shield < 5.0 && b.rest == 0 && me.knows(Study::Blink) => cast(Skill::Blink, b.at + (b.at - foe.at).normalize_or(Vec2::X) * 5.0, 0),
            _ => {}
        }
    }
}

/// As many of a kind as this much ore buys.
pub fn bought(k: Kind, worth: f32) -> u32 {
    (worth / k.def().worth().max(10.0)).round().max(1.0) as u32
}

/// The same worth of one against the other, from both sides and both ways around.
pub fn duel(a: Kind, b: Kind, studied: bool) -> f32 {
    const WORTH: f32 = 1200.0;
    let mut sum = 0.0;
    for seed in [3, 11] {
        let how = Trial { studied, seed, ..Default::default() };
        let (n, m) = (bought(a, WORTH), bought(b, WORTH));
        // (Whole units never cost exactly the same: the price of what was too much counts back.)
        let fair = (m as f32 * b.def().worth() / (n as f32 * a.def().worth())).clamp(0.6, 1.6);
        let x = battle(&[(a, n)], &[(b, m)], how).score();
        let y = -battle(&[(b, m)], &[(a, n)], how).score();
        sum += (x + y) * 0.5 + (fair - 1.0) * 0.5;
    }
    (sum / 2.0).clamp(-1.0, 1.0)
}

/// Units judged in duels: everything that shoots, but not what only fights once.
pub fn fighters() -> Vec<Kind> {
    Kind::ALL.iter().copied().filter(|k| k.is_army() && k.def().armed() && k.def().people != People::Wild && !k.is_brief() && !crate::odds::helps(*k) && !matches!(k, Kind::Burr)).collect()
}

/// A whole game between bots; `swapped`: the first starts where the second would. Who won (255: nobody in time), after how many seconds, and the world.
pub fn game(land: Arc<Land>, sides: &[(People, Level, u8)], swapped: bool, seed: u64, most_minutes: u32) -> (u8, f32, World) {
    let seats: Vec<Option<Seat>> = sides.iter().enumerate().map(|(i, (p, l, plan))| Some(Seat { people: *p, team: i as u8 % 2, start: i as u8 ^ swapped as u8, bot: Some((*l, *plan)) })).collect();
    let mut w = World::new(land, &seats, seed, Mode::Battle);
    while w.over.is_none() && w.tick < most_minutes * 60 * TICKS {
        w.step(Vec::new());
    }
    (w.over.unwrap_or(255), w.seconds(), w)
}

/// A picture of a map or a battle from above, as a PPM file: for looking at recipes.
pub fn picture(w: &World) -> Vec<u8> {
    const SCALE: usize = 6;
    let lay = Lay::of(&w.land);
    let (wide, tall) = (lay.wide * SCALE, lay.tall * SCALE);
    let mut px = vec![[0u8; 3]; wide * tall];
    for y in 0..lay.tall {
        for x in 0..lay.wide {
            let i = y * lay.wide + x;
            let shade = (lay.height(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) * 26.0) as u8 + 20;
            let mut c = [shade, shade, shade + 15];
            if lay.hard[i] {
                c = if w.land.level[i] == 0 { [60, 15, 5] } else { [shade / 2, shade / 2, shade / 2] };
            } else if w.land.ramp[i] {
                c = [shade, shade, shade / 2];
            }
            if w.growth[i] > 0 {
                c[0] = c[0].saturating_add(50);
            }
            for a in 0..SCALE {
                for b in 0..SCALE {
                    px[(y * SCALE + a) * wide + x * SCALE + b] = c;
                }
            }
        }
    }
    let mut dot = |at: Vec2, r: f32, c: [u8; 3]| {
        let n = (r * SCALE as f32) as i32;
        for a in -n..=n {
            for b in -n..=n {
                let (x, y) = ((at.x * SCALE as f32) as i32 + b, (at.y * SCALE as f32) as i32 + a);
                if x >= 0 && y >= 0 && (x as usize) < wide && (y as usize) < tall {
                    px[y as usize * wide + x as usize] = c;
                }
            }
        }
    };
    for (_, at) in &w.land.props {
        dot(crate::land::middle(*at), 0.4, [70, 110, 70]);
    }
    for b in &w.bodies {
        let c = match (b.kind, b.owner) {
            (Kind::Ore, _) => [80, 170, 255],
            (Kind::Vent, _) => [80, 220, 80],
            (_, 0) => [255, 80, 60],
            (_, 1) => [255, 200, 40],
            (_, 2) => [220, 80, 255],
            (_, 3) => [60, 255, 220],
            (_, 6) => [255, 255, 255],
            _ => [150, 150, 150],
        };
        dot(b.at, if b.solid() { b.size() as f32 * 0.45 } else { b.radius() }, c);
    }
    let mut out = format!("P6 {wide} {tall} 255\n").into_bytes();
    out.extend(px.into_iter().flatten());
    out
}
