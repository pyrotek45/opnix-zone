//! Stage directions for films (see `oz_arcade::film`): an empty field, whoever is wanted on it,
//! what they do, and where the eye is. Who is meant is said by number, as in `Kind::ALL`.

use crate::{
    data::{Kind, Study, TICKS},
    desk::{Desk, Rail, View},
    mind::{Level, Mind},
    round::Round,
    rules::{Director, Mode},
    world::{Cmd, Want, World},
};
use bevy::prelude::*;
use oz_arcade::script::Words;

/// Every kind, for a word that means all of somebody's.
const ALL: f32 = -1.0;

fn battle(w: &mut Mut<Round>, f: impl FnOnce(&mut World)) {
    if let Some(b) = w.world.as_mut() {
        f(b);
    }
}

fn kind(n: f32) -> Kind {
    Kind::ALL[(n.max(0.0) as usize).min(Kind::ALL.len() - 1)]
}

/// Those of one side that are meant and can be told anything.
fn cast(b: &World, owner: u8, which: f32) -> Vec<u32> {
    b.mine(owner).filter(|x| x.alive() && if which <= ALL { x.kind.is_army() } else { x.kind == kind(which) }).map(|x| x.id).collect()
}

fn view(n: &[f32]) -> Option<View> {
    let [x, y, far, tilt, turn, ..] = *n else { return None };
    Some(View { at: Vec2::new(x, y), far, tilt, turn })
}

pub fn words(words: &mut Words) {
    // `stage`: everybody leaves, everything is known, nobody wins, and the panels are gone.
    // `stage 1`: the same, but the first seat stays a player with panels, for showing how it is played.
    words.0.push(("stage", |w, n| {
        let played = n.first() == Some(&1.0);
        let mut r = w.resource_mut::<Round>();
        if !played {
            r.me = None;
        }
        battle(&mut r, |b| {
            b.bodies.retain(|x| x.kind.is_land() && x.kind != Kind::Wreck);
            b.shots.clear();
            b.zones.clear();
            b.growth.fill(0);
            b.director = Director::new(Mode::Story, &b.land.clone());
            b.open = true;
            for p in &mut b.players {
                (p.bot, p.ore, p.flux) = (None, 9000, 9000);
                for s in Study::ALL {
                    p.studies[s as usize] = 1;
                }
            }
            // (Whoever has nothing at all is out: something of each stands where nobody looks.)
            let (wide, tall) = (b.lay.wide as f32, b.lay.tall as f32);
            for (owner, at) in [(0, Vec2::new(4.0, tall - 4.0)), (1, Vec2::new(wide - 4.0, 4.0))] {
                b.add(Kind::Sentry, owner, at);
            }
        });
        let mut d = w.resource_mut::<Desk>();
        d.bare = !played;
        d.chosen.clear();
    }));
    words.0.push(("bare", |w, n| w.resource_mut::<Desk>().bare = n.first() != Some(&0.0)));
    // `put kind owner how-many x y`: in ranks around that place, looking at the others.
    words.0.push(("put", |w, n| {
        let [k, owner, many, x, y, ..] = *n else { return };
        battle(&mut w.resource_mut::<Round>(), |b| {
            let (k, many) = (kind(k), many.max(1.0) as usize);
            let across = (many as f32).sqrt().ceil() as usize;
            let gap = k.def().radius * 2.0 + 0.35;
            let face = if owner == 0.0 { Vec2::X } else { Vec2::NEG_X };
            for i in 0..many {
                let (row, line) = (i % across, i / across);
                let at = Vec2::new(x, y) + Vec2::new(line as f32 - (many.div_ceil(across) - 1) as f32 * 0.5, row as f32 - (across - 1) as f32 * 0.5) * gap;
                let body = b.add(k, owner as u8, at);
                body.energy = k.def().energy;
                body.face = face;
            }
        });
    }));
    // `go owner kind x y` and `fight owner kind x y`; kind -1 is the whole army.
    fn send(w: &mut bevy::prelude::World, n: &[f32], want: fn(Vec2) -> Want) {
        let [owner, k, x, y, ..] = *n else { return };
        let mut r = w.resource_mut::<Round>();
        let units = r.world.as_ref().map_or(Vec::new(), |b| cast(b, owner as u8, k));
        r.direct(owner as u8, Cmd::Order { units, want: want(Vec2::new(x, y)), queue: false });
    }
    words.0.push(("go", |w, n| send(w, n, Want::Move)));
    words.0.push(("charge", |w, n| send(w, n, Want::Fight)));
    // `cast owner kind which x y`: the kind's nth skill, there or at whoever is nearest to there.
    words.0.push(("cast", |w, n| {
        let [owner, k, which, x, y, ..] = *n else { return };
        let mut r = w.resource_mut::<Round>();
        let Some(b) = r.world.as_ref() else { return };
        let at = Vec2::new(x, y);
        let units = cast(b, owner as u8, k);
        let Some(skill) = kind(k).def().skills.get(which as usize).copied() else { return };
        let who = b.mine(owner as u8).filter(|o| o.alive() && !units.contains(&o.id)).min_by(|p, q| p.at.distance(at).total_cmp(&q.at.distance(at))).map_or(0, |o| o.id);
        r.direct(owner as u8, Cmd::Cast { units, skill, at, who, queue: false });
    }));
    // `project kind owner x y`, next to a node.
    words.0.push(("project", |w, n| {
        let [k, owner, x, y, ..] = *n else { return };
        w.resource_mut::<Round>().direct(owner as u8, Cmd::Project { kind: kind(k), at: Vec2::new(x, y) });
    }));
    // `hurt owner kind share`: so much of their hull is left.
    words.0.push(("hurt", |w, n| {
        let [owner, k, share, ..] = *n else { return };
        battle(&mut w.resource_mut::<Round>(), |b| {
            for id in cast(b, owner as u8, k) {
                if let Some(x) = b.get_mut(id) {
                    x.hp *= share;
                }
            }
        });
    }));
    // `begun owner kind share`: it is still being built, that far.
    words.0.push(("begun", |w, n| {
        let [owner, k, share, ..] = *n else { return };
        battle(&mut w.resource_mut::<Round>(), |b| {
            for id in cast(b, owner as u8, k) {
                if let Some(x) = b.get_mut(id) {
                    x.built = share;
                    x.hp *= share.max(0.1);
                }
            }
        });
    }));
    // `mend owner kind x y`: they help with what is nearest to there.
    words.0.push(("mend", |w, n| {
        let [owner, k, x, y, ..] = *n else { return };
        let mut r = w.resource_mut::<Round>();
        let Some(b) = r.world.as_ref() else { return };
        let (at, units) = (Vec2::new(x, y), cast(b, owner as u8, k));
        let Some(who) = b.mine(owner as u8).filter(|o| !units.contains(&o.id)).min_by(|p, q| p.at.distance(at).total_cmp(&q.at.distance(at))).map(|o| o.id) else { return };
        r.direct(owner as u8, Cmd::Order { units, want: Want::Smart(who), queue: false });
    }));
    // `eye x y far tilt turn`, and `glide x y far tilt turn seconds` from there.
    words.0.push(("eye", |w, n| {
        let Some(v) = view(n) else { return };
        w.resource_mut::<Desk>().rail = Some(Rail { from: v, to: v, gone: 0.0, seconds: 0.0 });
    }));
    words.0.push(("glide", |w, n| {
        let Some(to) = view(n) else { return };
        let mut d = w.resource_mut::<Desk>();
        let from = d.rail.map_or(to, |r| r.now());
        d.rail = Some(Rail { from, to, gone: 0.0, seconds: n.get(5).copied().unwrap_or(5.0) });
    }));
    // `auto level plan`: a bot plays for the first seat, with all its panels showing.
    words.0.push(("auto", |w, n| {
        const LEVELS: [Level; 4] = [Level::Easy, Level::Medium, Level::Hard, Level::Brutal];
        let (level, plan) = (LEVELS[n.first().map_or(3, |l| *l as usize).min(3)], n.get(1).map_or(0, |p| *p as u8));
        battle(&mut w.resource_mut::<Round>(), |b| b.players[0].bot = Some(Box::new(Mind::new(level, plan, 3))));
    }));
    // `skip seconds`: the battle goes on that long at once.
    words.0.push(("skip", |w, n| {
        let ticks = (n.first().copied().unwrap_or(0.0) * TICKS as f32) as u32;
        battle(&mut w.resource_mut::<Round>(), |b| (0..ticks).for_each(|_| b.step(Vec::new())));
    }));
    // `take kind`: the first seat has all of that kind in hand; -1 is the whole army.
    words.0.push(("take", |w, n| {
        let units = w.resource::<Round>().world.as_ref().map_or(Vec::new(), |b| cast(b, 0, n.first().copied().unwrap_or(ALL)));
        w.resource_mut::<Desk>().chosen = units;
    }));
    // `hand`: the mouse is drawn, which no picture has otherwise.
    words.0.push(("hand", |w, _| w.resource_mut::<Desk>().hand = true));
    // `free`: the eye goes back to whoever plays.
    words.0.push(("free", |w, _| w.resource_mut::<Desk>().rail = None));
}
