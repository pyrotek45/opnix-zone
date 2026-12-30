//! Players who do one odd thing and nothing else: everything on an early attack, guns in the
//! other's base, no army at all, a single kind of unit. The bots have to live with all of them.
//! `cargo run --release -p faultline --example balance odd` prints how each does.

use crate::{
    data::{Kind, People, Skill, TICKS, made_by},
    land::{Land, Spot},
    mind::Level,
    rules::Mode,
    world::{Body, Cmd, Order, Seat, Want, World},
};
use glam::Vec2;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Odd {
    /// All workers attack in the first second.
    Workers,
    /// Few workers, one kind of unit from as early as it can be had, always attacking.
    Early(Kind),
    /// Guns next to the enemy's base.
    Guns,
    /// Three bases before the first unit.
    Greedy(Kind),
    /// Nothing but guns at home.
    Shell,
    /// A sound economy, and an army of only this.
    Only(Kind),
    /// Workers all over the map, so that there is always one more building to find.
    Everywhere,
}

/// What it wants to have before it attacks, in worth of army, and how many workers and bases.
struct Aims {
    workers: usize,
    bases: usize,
    makers: usize,
    army: f32,
}

impl Odd {
    pub fn all(p: People) -> Vec<Odd> {
        let mut out = vec![Odd::Workers, Odd::Guns, Odd::Shell, Odd::Everywhere];
        let units = || Kind::ALL.iter().copied().filter(move |k| k.def().people == p && k.is_army() && k.def().armed() && !matches!(k, Kind::Grub));
        out.extend(units().filter(|k| k.def().needs.len() <= 1 && k.def().worth() < 160.0).map(Odd::Early));
        out.extend(units().map(Odd::Only));
        out.extend(units().filter(|k| k.def().worth() > 90.0 && k.def().worth() < 180.0).take(2).map(Odd::Greedy));
        out
    }
    fn aims(self) -> Aims {
        match self {
            Odd::Workers => Aims { workers: 12, bases: 1, makers: 0, army: 0.0 },
            Odd::Early(_) => Aims { workers: 14, bases: 1, makers: 3, army: 200.0 },
            Odd::Guns => Aims { workers: 16, bases: 1, makers: 1, army: f32::MAX },
            Odd::Greedy(_) => Aims { workers: 50, bases: 3, makers: 6, army: 2500.0 },
            Odd::Shell | Odd::Everywhere => Aims { workers: 30, bases: 2, makers: 1, army: f32::MAX },
            Odd::Only(_) => Aims { workers: 38, bases: 2, makers: 5, army: 1300.0 },
        }
    }
    fn unit(self) -> Option<Kind> {
        match self {
            Odd::Early(k) | Odd::Greedy(k) | Odd::Only(k) => Some(k),
            _ => None,
        }
    }
}

fn feeder(p: People) -> Kind {
    match p {
        People::Bloom => Kind::Sporecap,
        People::Lattice => Kind::Node,
        _ => Kind::Hab,
    }
}
fn tap(p: People) -> Kind {
    match p {
        People::Bloom => Kind::Siphon,
        People::Lattice => Kind::Tap,
        _ => Kind::Smelter,
    }
}

/// All buildings a kind rests on, the first ones first.
fn ground(k: Kind, out: &mut Vec<Kind>) {
    for n in made_by(k).into_iter().chain(k.def().needs.iter().copied()) {
        if n.is_unit() {
            ground(n, out);
        } else if !n.is_hq() && !out.contains(&n) {
            ground(n, out);
            out.push(n);
        }
    }
}

/// Free places around a point, the nearest first.
fn place(w: &World, me: u8, k: Kind, hub: Vec2, from: i32, to: i32) -> Option<Spot> {
    let mut all: Vec<(i32, i32)> = (-to..=to).flat_map(|y| (-to..=to).map(move |x| (x, y))).filter(|(x, y)| x * x + y * y >= from * from).collect();
    all.sort_by_key(|(x, y)| (x * x + y * y, *x, *y));
    let rocks: Vec<Vec2> = w.bodies.iter().filter(|b| matches!(b.kind, Kind::Ore | Kind::Vent) && b.at.distance(hub) < 14.0).map(|b| b.at).collect();
    all.into_iter().map(|(x, y)| ((hub.x as i32 + x).max(0) as u16, (hub.y as i32 + y).max(0) as u16)).find(|s| {
        let at = Vec2::new(s.0 as f32, s.1 as f32);
        (k.is_hq() || rocks.iter().all(|r| r.distance(at) > 4.0)) && s.0.is_multiple_of(2) && w.obstacle(me, k, *s).is_none()
    })
}

/// What this one says now.
pub fn play(odd: Odd, w: &World, me: u8) -> Vec<Cmd> {
    let mut out = Vec::new();
    if !w.tick.is_multiple_of(10) {
        return out;
    }
    let (p, foe) = (&w.players[me as usize], &w.players[1 - me as usize]);
    let people = p.people();
    let aims = odd.aims();
    let mine: Vec<&Body> = w.mine(me).collect();
    let workers: Vec<&&Body> = mine.iter().filter(|b| b.kind.is_worker()).collect();
    let target = w.bodies.iter().filter(|b| b.owner == 1 - me && b.alive() && b.kind.is_building() && w.sees(p.team, b)).map(|b| b.at).min_by(|a, b| a.distance(p.start).total_cmp(&b.distance(p.start))).unwrap_or(foe.start);
    if odd == Odd::Workers {
        if w.tick % 100 == 10 {
            out.push(Cmd::Order { units: workers.iter().map(|b| b.id).collect(), want: Want::Fight(target), queue: false });
            // (Workers do not fight on the way: each takes somebody.)
            for (n, b) in workers.iter().enumerate() {
                let near: Vec<u32> = w.bodies.iter().filter(|o| o.owner == 1 - me && o.alive() && w.sees(p.team, o) && o.at.distance(b.at) < 7.0).map(|o| o.id).collect();
                if !near.is_empty() {
                    out.push(Cmd::Order { units: vec![b.id], want: Want::Strike(near[n % near.len()]), queue: false });
                }
            }
        }
        return out;
    }
    let (mut ore, mut flux) = (p.ore as i32, p.flux as i32);
    let coming = |k: Kind| mine.iter().flat_map(|b| &b.orders).filter(|o| matches!(o, Order::Build(x, _) if *x == k)).count();
    let have = |k: Kind| mine.iter().filter(|b| b.kind == k).count() + coming(k);
    let hqs: Vec<&&Body> = mine.iter().filter(|b| b.kind.is_hq()).collect();
    let Some(hq) = hqs.first() else { return out };
    for b in mine.iter().flat_map(|b| &b.orders) {
        if let Order::Build(k, _) = b {
            ore -= w.cost(*k).0 as i32;
            flux -= w.cost(*k).1 as i32;
        }
    }
    let free = |near: Vec2| workers.iter().filter(|b| !b.orders.iter().any(|o| matches!(o, Order::Build(..) | Order::Help(_)))).min_by(|a, b| a.at.distance(near).total_cmp(&b.at.distance(near))).map(|b| b.id);
    let mut build = |k: Kind, spot: Option<Spot>, ore: &mut i32, flux: &mut i32| {
        let cost = w.cost(k);
        if let Some(s) = spot && *ore >= cost.0 as i32 && *flux >= cost.1 as i32 && let Some(id) = free(Vec2::new(s.0 as f32, s.1 as f32)) {
            out.push(Cmd::Build { units: vec![id], kind: k, at: s, queue: false });
        }
        // (Saved up for, one thing after the other.)
        *ore -= cost.0 as i32;
        *flux -= cost.1 as i32;
    };
    // Room for more, then what is needed for what is wanted, then more bases and more makers.
    let feed = feeder(people);
    let room = p.room as i32 - p.used as i32;
    if room < 8 + have(Kind::Muster).max(hqs.len()) as i32 * 4 && p.room < 400 && coming(feed) == 0 && !mine.iter().any(|b| b.kind == feed && !b.done()) {
        build(feed, place(w, me, feed, hq.at, 5, 14), &mut ore, &mut flux);
    }
    let mut wanted = Vec::new();
    let guard = people.guard();
    let unit = odd.unit();
    ground(unit.unwrap_or(guard), &mut wanted);
    let needs_flux = unit.is_some_and(|k| k.def().flux > 0) || wanted.iter().any(|k| k.def().flux > 0) || guard.def().flux > 0;
    if needs_flux && have(tap(people)) < hqs.len().max(1) + (aims.bases > 1) as usize && workers.len() > 13 {
        let k = tap(people);
        let vent = w.bodies.iter().filter(|b| b.kind == Kind::Vent && hqs.iter().any(|h| h.at.distance(b.at) < 11.0)).map(|b| (b.at.x as u16, b.at.y as u16)).find(|s| w.obstacle(me, k, *s).is_none());
        if vent.is_some() && coming(k) == 0 {
            build(k, vent, &mut ore, &mut flux);
        }
    }
    for t in mine.iter().filter(|b| b.kind.is_tap() && b.done()) {
        let on = workers.iter().filter(|b| b.orders.iter().any(|o| *o == Order::Gather(t.id))).count();
        // (One of those at the ore: whoever is here already would only lose the thread.)
        let digs = |b: &&&&Body| b.load == 0 && !b.orders.iter().any(|o| matches!(o, Order::Build(..) | Order::Help(_)) || matches!(o, Order::Gather(id) if w.get(*id).is_some_and(|g| g.kind.is_tap())));
        if on < 3 && let Some(id) = workers.iter().filter(digs).min_by(|a, b| a.at.distance(t.at).total_cmp(&b.at.distance(t.at))).map(|b| b.id) {
            out.push(Cmd::Order { units: vec![id], want: Want::Smart(t.id), queue: false });
        }
    }
    let mut build = |k: Kind, spot: Option<Spot>, ore: &mut i32, flux: &mut i32| {
        let cost = w.cost(k);
        if let Some(s) = spot && *ore >= cost.0 as i32 && *flux >= cost.1 as i32 && let Some(id) = free(Vec2::new(s.0 as f32, s.1 as f32)) {
            out.push(Cmd::Build { units: vec![id], kind: k, at: s, queue: false });
        }
        *ore -= cost.0 as i32;
        *flux -= cost.1 as i32;
    };
    let greedy = matches!(odd, Odd::Greedy(_));
    let grown = workers.len() >= 19;
    if hqs.len() + coming(people.hq()) < aims.bases && (grown || greedy) {
        let spot = w.sites.iter().copied().filter(|s| w.obstacle(me, people.hq(), *s).is_none()).min_by(|a, b| Vec2::new(a.0 as f32, a.1 as f32).distance(p.start).total_cmp(&Vec2::new(b.0 as f32, b.1 as f32).distance(p.start)));
        // (Nobody has been there yet: someone goes and looks.)
        if spot.is_none() && let Some(s) = w.sites.iter().filter(|s| !hqs.iter().any(|h| h.at.distance(Vec2::new(s.0 as f32, s.1 as f32)) < 8.0)).min_by(|a, b| Vec2::new(a.0 as f32, a.1 as f32).distance(p.start).total_cmp(&Vec2::new(b.0 as f32, b.1 as f32).distance(p.start))) {
            if w.tick % 200 == 10 && let Some(id) = free(p.start) {
                out.push(Cmd::Order { units: vec![id], want: Want::Move(Vec2::new(s.0 as f32, s.1 as f32)), queue: false });
            }
        } else {
            build(people.hq(), spot, &mut ore, &mut flux);
        }
    } else if !greedy || hqs.len() >= aims.bases {
        for k in &wanted {
            if have(*k) == 0 && w.open_to(me, *k) {
                build(*k, place(w, me, *k, hq.at, 5, 15), &mut ore, &mut flux);
                break;
            }
        }
        let maker = unit.and_then(made_by).map(|m| if m.is_unit() { made_by(m).unwrap_or(m) } else { m });
        if let Some(m) = maker && !m.is_hq() && w.has(me, m) && have(m) < aims.makers && ore > 150 {
            build(m, place(w, me, m, hq.at, 5, 16), &mut ore, &mut flux);
        }
        if unit.is_none() && w.open_to(me, guard) {
            let near = match odd {
                Odd::Guns => target + (hq.at - target).normalize_or(Vec2::X) * 9.0,
                Odd::Everywhere => w.sites.get((w.tick / 400) as usize % w.sites.len().max(1)).map_or(hq.at, |s| Vec2::new(s.0 as f32, s.1 as f32)),
                _ => hqs[(w.tick / 100) as usize % hqs.len()].at,
            };
            // (A crew for them first.)
            if people == People::Anvil && !w.crewed(me, near) {
                build(Kind::Muster, place(w, me, Kind::Muster, near, 0, 8), &mut ore, &mut flux);
            } else if people == People::Lattice && !w.powered(me, near) {
                build(Kind::Node, place(w, me, Kind::Node, near, 0, 6), &mut ore, &mut flux);
            } else {
                let k = if odd == Odd::Everywhere && people != People::Bloom { feed } else { guard };
                build(k, place(w, me, k, near, 1, 9), &mut ore, &mut flux);
            }
        }
        // Somebody has to go there and look before anything can be placed.
        if odd == Odd::Guns && w.tick % 600 == 610 % 600 && let Some(id) = free(p.start) {
            out.push(Cmd::Order { units: vec![id], want: Want::Move(target), queue: false });
        }
    }
    // Workers, and the one unit.
    let growing = mine.iter().flat_map(|b| &b.queue).filter(|j| j.task == crate::world::Task::Make(people.worker())).count();
    if workers.len() + growing < aims.workers && growing < hqs.len() * 2 && ore >= 50 {
        out.push(Cmd::Make { from: hqs.iter().map(|h| h.id).collect(), kind: people.worker() });
        ore -= 50;
    }
    for b in workers.iter().filter(|b| b.idle()) {
        if let Some(o) = w.next_ore(hqs.iter().map(|h| h.at).min_by(|x, y| x.distance(b.at).total_cmp(&y.distance(b.at))).unwrap_or(b.at), 0) {
            out.push(Cmd::Order { units: vec![b.id], want: Want::Smart(o), queue: false });
        }
    }
    if let Some(k) = unit {
        let mut k = k;
        // What grows out of another needs that one first.
        if let Some(m) = made_by(k).filter(|m| m.is_unit()) && mine.iter().filter(|b| b.kind == m).count() < 2 {
            k = m;
        }
        for _ in 0..4 {
            let cost = w.cost(k);
            if ore < cost.0 as i32 || flux < cost.1 as i32 || !w.open_to(me, k) {
                break;
            }
            let from: Vec<u32> = mine.iter().filter(|b| b.done() && b.kind.def().makes.contains(&k) && b.queue.len() < 2).map(|b| b.id).collect();
            if made_by(k) == Some(Kind::Gate) {
                let nodes: Vec<Vec2> = mine.iter().filter(|b| b.kind == Kind::Node && b.done()).map(|b| b.at).collect();
                let spot = nodes.iter().flat_map(|n| (0..12).map(move |i| *n + Vec2::new((i % 4) as f32 * 1.8 - 2.7, (i / 4) as f32 * 1.8 + 1.7))).nth((w.tick / 10) as usize % (nodes.len() * 12).max(1));
                if let Some(at) = spot {
                    out.push(Cmd::Project { kind: k, at });
                }
                break;
            }
            if from.is_empty() {
                break;
            }
            out.push(Cmd::Make { from: if from.len() > 1 && k.def().needs.len() < 9 { vec![from[(w.tick / 10) as usize % from.len()]] } else { from }, kind: k });
            ore -= cost.0 as i32;
            flux -= cost.1 as i32;
        }
        let army: Vec<&&Body> = mine.iter().filter(|b| b.kind.is_army() && b.done()).collect();
        let worth: f32 = army.iter().map(|b| b.kind.def().worth()).sum();
        let out_there = army.iter().any(|b| b.at.distance(p.start) > 40.0);
        if w.tick % 60 == 10 && (worth >= aims.army || out_there && worth > aims.army * 0.3 || p.used > 360) {
            out.push(Cmd::Order { units: army.iter().filter(|b| !b.dug()).map(|b| b.id).collect(), want: Want::Fight(target), queue: false });
        }
        // Those that fight dug in, do.
        for b in army.iter().filter(|b| matches!(b.kind, Kind::Howitzer | Kind::Thornback | Kind::Burr)) {
            let near = w.bodies.iter().any(|o| o.owner == 1 - me && o.alive() && !o.flies() && w.sees(p.team, o) && o.at.distance(b.at) < b.kind.def().reach() + 1.0);
            if near != b.dug() && w.tick % 40 == 10 {
                out.push(Cmd::Cast { units: vec![b.id], skill: Skill::Dig, at: b.at, who: 0, queue: false });
            }
        }
    }
    out
}

/// One odd player against a bot: whether it won (nobody yet: `None`), and after how long.
pub fn against(land: Arc<Land>, people: People, odd: Odd, foe: (People, Level, u8), seed: u64, minutes: u32) -> (Option<bool>, f32, World) {
    let seats = [Some(Seat { people, team: 0, start: 0, bot: None }), Some(Seat { people: foe.0, team: 1, start: 1, bot: Some((foe.1, foe.2)) })];
    let mut w = World::new(land, &seats, seed, Mode::Battle);
    while w.over.is_none() && w.tick < minutes * 60 * TICKS {
        let cmds = play(odd, &w, 0).into_iter().map(|c| (0, c)).collect();
        w.step(cmds);
    }
    (w.over.map(|o| o == 0), w.seconds(), w)
}
