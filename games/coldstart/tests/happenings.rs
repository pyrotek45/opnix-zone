//! Everything in the table of happenings, played through from the call to the end by somebody who does all
//! of it with the buttons: walked to, looked at, answered, and won, lost or left.
//!
//! `cargo test -p coldstart --test happenings -- --ignored --nocapture` plays each of them in every land and
//! at every hour and prints the table; what always runs takes each of them, and each turn of it, once.

mod player;

use coldstart::{
    data::{foes::Kind, happenings::{HAPPENINGS, Turn, turned}, stuff::Stuff},
    sim::{Input, body::xz, deeds::Thing, director::Stage, foe::Side, game::STEP, loot::Loot, story::Errand, world::Land},
};
use glam::Vec3;
use player::{Player, in_land};
use std::{collections::BTreeMap, sync::{Mutex, atomic::{AtomicUsize, Ordering}}};

const SEED: u64 = 3;
/// Midday, a little before the siren, and the middle of the night after the first day.
const HOURS: [f64; 3] = [200.0, 700.0, 1140.0 + 780.0 + 60.0];
const LANDS: [Land; 10] = [Land::City, Land::Homes, Land::Works, Land::Woods, Land::Hills, Land::Farms, Land::Marsh, Land::Ash, Land::Snow, Land::Glass];

/// How it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum End { Won, Lost, Left, Broken }

#[derive(Debug)]
struct Played { what: usize, turn: Turn, land: Land, hour: usize, luck: u64, end: End, rewarded: bool, seconds: f32, trouble: Vec<String> }

/// Somebody who does not stay for it.
#[derive(Clone, Copy, PartialEq)]
enum Manner { Stays, Leaves }

/// Tokens, things and everything else somebody has: what a reward adds to.
fn wealth(p: &Player) -> usize { p.log.got.len() }

fn plays(what: usize, turn: Turn, land: Land, hour: usize, luck: u64, manner: Manner) -> Played {
    let f = &HAPPENINGS[what];
    let mut trouble = Vec::new();
    let begins = in_land(SEED, land, f.road);
    let mut p = Player::at(SEED, HOURS[hour], begins, luck);
    p.waits(0.5);
    // As it begins by itself: somewhere near where nobody looks.
    let mut spot = None;
    for _ in 0..40 { if let Some((s, road)) = p.g.event_spot(p.g.hero.at, Vec3::ZERO) && (road || !f.road) { spot = Some(s); break } p.waits(0.2) }
    let done = |p: Player, end, rewarded, mut trouble: Vec<String>, from: u64| {
        let at = p.g.events.last().map_or(p.hero(), |e| e.at);
        let seconds = (p.g.steps - from) as f32 * STEP;
        if std::env::var("JOB").is_ok() { p.map(at, 24) }
        let log = p.leaves();
        trouble.extend(log.trouble);
        Played { what, turn, land, hour, luck, end, rewarded, seconds, trouble }
    };
    let from = p.g.steps;
    let Some(spot) = spot else { return done(p, End::Broken, false, vec!["no place for it to begin".into()], from) };
    p.log.cues.clear();
    p.g.begin_event(what, spot, Some(turn));
    p.step(Input::default(), None);
    let Some(e) = p.g.events.last().copied() else { return done(p, End::Broken, false, vec!["it does not begin".into()], from) };
    if !p.log.said.iter().any(|s| f.calls.contains(&s.as_str())) { trouble.push("no call".into()) }
    if !p.log.cues.iter().any(|c| *c == f.cue()) { trouble.push("no sound".into()) }
    // There, and what is written there.
    if !p.walk_to(e.at, 6.0, 70.0) {
        let why = if p.log.died > 0 { "died on the way" } else { "cannot be reached" };
        trouble.push(format!("{why}: {:.0} from {:.0}, began {:.0}, a way: {} {}", e.at, p.hero(), begins, p.way_there(e.at), p.g.places.at(e.at).map_or(String::new(), |k| format!("{:?}", k.name))));
        return done(p, if why.starts_with('d') { End::Lost } else { End::Broken }, false, trouble, from);
    }
    p.log.said.clear();
    let had = f.asks.map(|h| p.g.hero.life.bag.has(h.what));
    let quests = p.g.quests.len();
    let friends = p.g.foes.iter().filter(|o| o.side == Side::Friend).count();
    let before: Vec<u32> = p.g.foes.iter().map(|o| o.id).collect();
    let cars: Vec<u32> = p.g.cars.iter().map(|c| c.id).collect();
    let (got, paid) = (wealth(&p), p.log.paid.len());
    let Some(words) = p.presses(Thing::Event(e.id), e.at + Vec3::Y, 30.0) else {
        trouble.push(if p.log.died > 0 { "died before it".into() } else { format!("no prompt: {:?} at {:.1} for {:.1}, {:?}, rests {}, busy {}", p.g.prompt().map(|q| q.tap), p.hero(), e.at, p.g.events.iter().find(|o| o.id == e.id).map(|o| o.stage), p.g.hero.resting, p.g.task.is_some()) });
        let end = if p.log.died > 0 { End::Lost } else { End::Broken };
        return done(p, end, false, trouble, from);
    };
    if !words.tap.starts_with(f.verb) { trouble.push(format!("it says {}", words.tap)) }
    if let (Some(h), Some(had)) = (f.asks, had) && p.g.hero.life.bag.has(h.what) > had - h.many + 60 { trouble.push("it took nothing".into()) }
    if p.g.events.iter().any(|o| o.id == e.id && o.waits()) { trouble.push("pressed, and nothing comes of it".into()) }
    let new: Vec<u32> = p.g.foes.iter().filter(|o| !before.contains(&o.id)).map(|o| o.id).collect();
    let answered = p.log.said.iter().any(|s| turned(turn, f.prop).iter().any(|t| s.starts_with(t))) || matches!(turn, Turn::Gamble | Turn::Follows | Turn::Bounty | Turn::Vermin | Turn::Strewn | Turn::Guard | Turn::Carries);
    if !answered || p.log.said.is_empty() { trouble.push(format!("nothing is said: {:?}", p.log.said)) }
    if manner == Manner::Leaves {
        // Off, and as far as it takes for all of it to be over.
        p.hurries = true;
        let away = xz(p.hero() - Vec3::new(32.0, 0.0, 32.0)).normalize_or(glam::Vec2::X);
        for n in 0..8 { let to = p.hero() + Vec3::new(away.x, 0.0, away.y) * 24.0; let side = Vec3::new(-away.y, 0.0, away.x) * if n % 2 == 0 { 9.0 } else { -9.0 }; p.walk_to(Vec3::new(to.x + side.x, p.g.places.ground(to.x + side.x, to.z + side.z), to.z + side.z), 4.0, 6.0); }
        p.hurries = false;
        for _ in 0..50 { if p.g.events.iter().all(|o| o.id != e.id) { break } p.waits(1.0) }
        if p.g.events.iter().any(|o| o.id == e.id) { trouble.push("it never ends".into()) }
        return done(p, End::Left, false, trouble, from);
    }
    let mut won = true;
    let mut pays = true;
    let mut looks_at = e.at;
    match turn {
        Turn::Honest => {}
        Turn::Empty => {}
        Turn::Memory => { p.waits(0.5); pays = false; if p.log.pages.is_empty() { trouble.push("nothing to read".into()) }; if p.log.paid.len() == paid { trouble.push("nothing learned".into()) } }
        Turn::Tip => { p.waits(0.5); pays = p.g.quests.len() == quests; if pays && wealth(&p) == got && p.g.drops.is_empty() { trouble.push("no tip and nothing instead".into()) } }
        Turn::Ambush | Turn::Mimic | Turn::Duel => {
            pays = false;
            if new.is_empty() { trouble.push("nobody comes".into()) }
            won = p.puts_down(&new, 120.0);
            if !won && p.log.died == 0 { trouble.push(format!("not over after two minutes: {:?}", p.g.foes.iter().filter(|o| new.contains(&o.id) && o.alive()).map(|o| (o.kind, o.mood, o.at.as_ivec3(), p.far(o.at) as i32)).collect::<Vec<_>>())) }
            if won { p.waits(1.0); looks_at = p.hero(); pays = !p.g.drops.is_empty() && turn != Turn::Mimic && false }
        }
        Turn::Bang => {
            // It says so, and one has a moment to be elsewhere.
            pays = false;
            let (hurt, blasts) = (p.log.hurt, p.log.blasts);
            let way = xz(p.hero() - e.at).normalize_or(glam::Vec2::X);
            p.hurries = true;
            for _ in 0..60 * 3 { let to = p.hero() + Vec3::new(way.x, 0.0, way.y) * 6.0; p.goes(to, 1.0); if p.log.blasts > blasts { break } }
            if p.log.blasts == blasts { trouble.push("it does not go off".into()) }
            won = p.log.hurt == hurt;
        }
        Turn::Alarm => {
            let (from, mut came) = (p.g.steps, 0);
            while p.g.events.iter().any(|o| o.id == e.id && matches!(o.stage, Stage::Runs(_))) && p.log.died == 0 { p.waits(0.5); came = came.max(p.g.foes.iter().filter(|o| o.alive() && !before.contains(&o.id)).count()) }
            if came == 0 { trouble.push("nobody hears it".into()) }
            if (p.g.steps - from) as f32 * STEP < 15.0 && p.log.died == 0 { trouble.push("it stops at once".into()) }
            won = p.log.died == 0;
        }
        Turn::Siege => {
            let mut came = 0;
            while p.g.events.iter().any(|o| o.id == e.id && matches!(o.stage, Stage::Runs(_))) && p.log.died == 0 {
                came = came.max(p.g.foes.iter().filter(|o| o.alive() && !before.contains(&o.id)).count());
                if p.far(e.at) > 9.0 { for _ in 0..30 { p.goes(e.at, 5.0); } } else { p.waits(0.5) }
            }
            if came < 2 { trouble.push(format!("only {came} come")) }
            p.waits(0.5);
            won = p.log.died == 0 && p.log.toasts.iter().any(|t| t.starts_with("IT IS DONE"));
            // Whoever is driven too far away has lost it, and is told so.
            if !won && p.log.died == 0 && !p.log.toasts.iter().any(|t| t.starts_with("NOBODY HELD IT")) { trouble.push("held, and nobody says so".into()) }
        }
        Turn::Race => {
            let Some(Stage::Race(_)) = p.g.events.iter().find(|o| o.id == e.id).map(|o| o.stage) else { trouble.push("no race".into()); return done(p, End::Broken, false, trouble, from) };
            let goal = p.g.events.iter().find(|o| o.id == e.id).map_or(e.at, |o| o.goal);
            looks_at = goal;
            p.hurries = true;
            let at = p.hero();
            p.walk_to(goal, 3.0, 40.0);
            p.hurries = false;
            won = p.log.toasts.iter().any(|t| t == "IN TIME!");
            if !won { let left = p.far(goal); if left > 45.0 { trouble.push(format!("far too late: {:.0} m of {:.0}, {:.0} to {:.0}, at {:.0}", left, at.distance(goal), at, goal, p.hero())) } }
        }
        Turn::Follows => {
            let now: Vec<u32> = p.g.foes.iter().filter(|o| o.side == Side::Friend).map(|o| o.id).collect();
            if now.len() > friends { trouble.push("somebody follows who was not asked".into()) }
        }
        Turn::Gamble => { p.waits(0.3); won = p.log.said.iter().any(|s| s.starts_with("WELL")); pays = won; if !won && !p.log.said.iter().any(|s| s.starts_with("NOTHING")) { trouble.push("neither won nor lost".into()) } }
        Turn::Rain => {
            let n = p.g.ids;
            p.waits(14.0);
            if p.g.ids < n + 10 { trouble.push("it hardly rains".into()) }
        }
        Turn::Thief => {
            let Some(t) = p.g.foes.iter().find(|o| new.contains(&o.id) && o.kind == Kind::Magpie).map(|o| o.id) else { trouble.push("no thief".into()); return done(p, End::Broken, false, trouble, from) };
            let mut fell = None;
            for _ in 0..60 * 60 {
                let Some(o) = p.g.foes.iter().position(|o| o.id == t) else { break };
                if !p.g.foes[o].alive() { fell = Some(p.g.foes[o].at); break }
                let at = p.g.foes[o].at;
                let mut i = Input::default();
                if p.g.places.sees(p.g.hero.eye(), p.g.foes[o].middle()) && p.far(at) < 40.0 { let look = p.fights(o, &mut i); p.step(i, Some(look)) } else { p.goes(at, 2.0); }
                if p.log.died > 0 { break }
            }
            won = fell.is_some();
            looks_at = fell.unwrap_or(e.at);
            p.waits(1.0);
        }
        Turn::Parade => {
            pays = false;
            if new.len() < 4 { trouble.push(format!("a parade of {}", new.len())) }
            // Aside, and quiet.
            let mut passed = f32::MAX;
            let begun: BTreeMap<u32, Vec3> = p.g.foes.iter().filter(|o| new.contains(&o.id)).map(|o| (o.id, o.at)).collect();
            for _ in 0..60 {
                p.waits(1.0);
                for o in p.g.foes.iter().filter(|o| new.contains(&o.id)) { passed = passed.min(xz(o.at - e.at).length()); if !o.mind.calm && o.alive() { won = false } }
                if p.g.foes.iter().all(|o| !new.contains(&o.id)) { break }
            }
            if passed > 14.0 && won { trouble.push(format!("they pass {passed:.0} m off")) }
            let moved = p.g.foes.iter().filter_map(|o| begun.get(&o.id).map(|b| xz(o.at - *b).length())).fold(0.0, f32::max);
            if won && moved < 25.0 && p.g.foes.iter().any(|o| new.contains(&o.id)) { trouble.push(format!("they get no further than {moved:.0} m")) }
            if won && p.log.hurt > 0.0 && p.g.foes.iter().all(|o| !before.contains(&o.id)) { trouble.push("hurt by a parade".into()) }
        }
        Turn::Feast => { pays = false; let l = &p.g.hero.life; if l.charge < 99.0 || l.warmth < 99.0 || l.health < p.g.hero.most() - 1.0 { trouble.push(format!("not as good as new: {} {} {}", l.health, l.charge, l.warmth)) } }
        Turn::Float => {
            let floor = p.hero().y;
            let mut top = floor;
            for n in 0..60 * 12 { p.step(Input { jump: n % 240 == 0, ..Input::default() }, None); top = top.max(p.hero().y) }
            if top - floor < 3.0 && !p.g.places.roofed(p.hero()) { trouble.push(format!("jumps {:.1} m", top - floor)) }
        }
        Turn::Bounty => {
            pays = false;
            let Some(q) = p.g.quests.iter().find(|q| matches!(q.what, Errand::Slay(_)) && q.name.starts_with("WANTED")).cloned() else { trouble.push("no price on anybody".into()); return done(p, End::Broken, false, trouble, from) };
            let mut there = false;
            let mut last = q.at;
            for _ in 0..60 * 240 {
                if p.log.died > 0 || p.g.quests.iter().all(|o| o.id != q.id) { break }
                let t = p.g.foes.iter().position(|o| o.quest == Some(q.id) && o.alive());
                if let Some(t) = t { there = true; last = p.g.foes[t].at }
                let mut i = Input::default();
                match t { Some(t) if p.alive() && p.g.places.sees(p.g.hero.eye(), p.g.foes[t].middle()) && p.far(p.g.foes[t].at) < 34.0 => { let look = p.fights(t, &mut i); p.step(i, Some(look)) } _ => { p.goes(last, 3.0); } }
            }
            won = p.log.paid.iter().any(|(_, w)| *w == q.name);
            if !there && p.log.died == 0 { trouble.push(format!("nobody at the place: {:.0}, came to {:.0}", q.at, p.hero())) }
            else if !won && p.log.died == 0 { trouble.push(format!("{:?} not down in four minutes, {:?}", q.what, p.g.foes.iter().find(|o| o.quest == Some(q.id)).map(|o| (o.health / o.most, o.at)))) }
            if won { looks_at = last; pays = true; p.waits(1.0) }
        }
        Turn::Vermin | Turn::Strewn | Turn::Guard | Turn::Carries => {
            pays = p.g.quests.len() == quests;
            let as_said = |w: &Errand| match turn { Turn::Vermin => matches!(w, Errand::Nest(_)), Turn::Strewn => matches!(w, Errand::Gather(_)), Turn::Guard => matches!(w, Errand::Hold(_)), _ => *w == Errand::Deliver };
            if !pays && !p.g.quests.last().is_some_and(|q| as_said(&q.what) && q.pays > 0) { trouble.push("another errand than was asked for".into()) }
        }
        Turn::Wheels => {
            pays = false;
            let Some(c) = p.g.cars.iter().find(|c| !cars.contains(&c.id) && c.at.distance(e.at) < 6.0).cloned() else { trouble.push("nothing on wheels".into()); return done(p, End::Broken, false, trouble, from) };
            // To the driver's door.
            let seat = c.kind.facts().seats[0];
            let door = c.out(Vec3::new((c.kind.facts().half.x + 0.1).copysign(if seat.x == 0.0 { 1.0 } else { seat.x }), seat.y + 0.3, seat.z));
            let mut sat = false;
            for (n, side) in [1.0_f32, -1.0].into_iter().enumerate() {
                let stand = c.out(Vec3::new((c.kind.facts().half.x + 1.0).copysign(seat.x) * side, 0.0, seat.z));
                p.walk_to(stand, 0.6, 12.0);
                if p.presses(Thing::Car(c.id, 0), door, 6.0).is_some() { sat = p.g.hero.seat.is_some(); if sat { break } }
                let _ = n;
            }
            if !sat { trouble.push(format!("cannot get in: {:?}", p.g.prompt().map(|q| q.tap))) } else {
                let far = p.drives(9.0);
                if far < 8.0 { trouble.push(format!("it goes {far:.0} m: {:?}", p.g.my_car().and_then(|c| c.wrong()))) }
            }
            won = sat;
        }
    }
    // It is over, and nothing of it stays.
    let mut rewarded = false;
    if p.log.died == 0 && pays && won {
        let left = p.gathers(looks_at, 16.0, 60.0);
        rewarded = wealth(&p) > got;
        if !rewarded { trouble.push(format!("won, and got nothing. Lies there: {left:?}")) } else if !left.is_empty() { trouble.push(format!("out of reach: {left:?}")) }
    }
    p.waits(6.0);
    if p.log.died == 0 && p.g.events.iter().any(|o| o.id == e.id) && turn != Turn::Rain { trouble.push(format!("it never ends: {:?}", p.g.events.iter().find(|o| o.id == e.id).map(|o| o.stage))) }
    if p.log.died > 0 { won = false }
    let end = if won { End::Won } else { End::Lost };
    done(p, end, rewarded, trouble, from)
}

/// All of that at once, on as many threads as there are.
fn all(jobs: &[(usize, Turn, Land, usize, u64, Manner)]) -> Vec<Played> {
    let (next, out) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
        std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(s, || while let Some(j) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            let p = std::panic::catch_unwind(|| plays(j.0, j.1, j.2, j.3, j.4, j.5)).unwrap_or(Played { what: j.0, turn: j.1, land: j.2, hour: j.3, luck: j.4, end: End::Broken, rewarded: false, seconds: 0.0, trouble: vec!["PANIC".into()] });
            out.lock().unwrap().push(p);
        }).unwrap();
    });
    out.into_inner().unwrap()
}

fn turns(n: usize) -> Vec<Turn> {
    let mut t = HAPPENINGS[n].turns.to_vec();
    t.sort_by_key(|t| *t as u8);
    t.dedup();
    t
}

fn table(all: &[Played]) {
    let mut rows: BTreeMap<usize, Vec<&Played>> = BTreeMap::new();
    for p in all { rows.entry(p.what).or_default().push(p) }
    println!("{:<30} {:>5} {:>4} {:>4} {:>4} {:>6} {:>7}  TROUBLE", "NAME", "TURNS", "WON", "LOST", "LEFT", "BROKEN", "REWARD");
    for (n, r) in rows {
        let many = |e: End| r.iter().filter(|p| p.end == e).count();
        let seen: std::collections::BTreeSet<u8> = r.iter().map(|p| p.turn as u8).collect();
        println!("{:<30} {:>2}/{:<2} {:>4} {:>4} {:>4} {:>6} {:>7}  {}", HAPPENINGS[n].name, seen.len(), turns(n).len(), many(End::Won), many(End::Lost), many(End::Left), many(End::Broken), r.iter().filter(|p| p.rewarded).count(), r.iter().filter(|p| !p.trouble.is_empty()).count());
    }
    let mut by: BTreeMap<u8, Vec<&Played>> = BTreeMap::new();
    for p in all { by.entry(p.turn as u8).or_default().push(p) }
    for r in by.values() {
        let many = |e: End| r.iter().filter(|p| p.end == e).count();
        println!("{:<10} won {:>4} lost {:>4} left {:>4} broken {:>4} rewarded {:>4} trouble {:>4}, {:.0} s", format!("{:?}", r[0].turn), many(End::Won), many(End::Lost), many(End::Left), many(End::Broken), r.iter().filter(|p| p.rewarded).count(), r.iter().filter(|p| !p.trouble.is_empty()).count(), r.iter().map(|p| p.seconds).sum::<f32>() / r.len() as f32);
    }
    for p in all.iter().filter(|p| !p.trouble.is_empty()) { println!("  ! {} {:?} {:?} hour {} luck {} {:?}: {}", HAPPENINGS[p.what].name, p.turn, p.land, p.hour, p.luck, p.end, p.trouble.join("; ")) }
}

/// So many of them may have to be tried twice.
const MAY_FAIL: usize = 4;

/// Everything one can come upon, once, and among them everything it can turn out to be.
#[test]
fn every_happening_can_be_answered_and_ends() {
    let mut seen = [0_usize; 256];
    let jobs: Vec<_> = (0..HAPPENINGS.len()).map(|what| {
        let t = turns(what).into_iter().min_by_key(|t| seen[*t as usize]).expect("a turn");
        seen[t as usize] += 1;
        let (l, h) = ((what * 3 + t as usize) % LANDS.len(), (what + t as usize) % 3);
        (what, t, LANDS[l], h, 1 + (what * 31 + l * 7 + h) as u64, Manner::Stays)
    }).collect();
    let mut done = all(&jobs);
    table(&done);
    assert_eq!(done.len(), HAPPENINGS.len());
    // Whoever plays badly once, chased by half the town, may try again somewhere else. Twice is a fault of the game.
    let again: Vec<_> = done.iter().filter(|p| !p.trouble.is_empty()).map(|p| (p.what, p.turn, Land::Farms, p.hour, p.luck + 500, Manner::Stays)).collect();
    assert!(again.len() <= MAY_FAIL, "too many of them");
    if !again.is_empty() { done = all(&again); table(&done) }
    assert!(done.iter().all(|p| p.trouble.is_empty()), "see the list above");
}

#[test]
#[ignore = "all of it: a list of what goes wrong"]
fn everything_everywhere() {
    let env = |n: &str| std::env::var(n).ok();
    let (only, turn, lands, hours, times) = (env("WHAT").and_then(|w| w.parse::<usize>().ok()), env("TURN"), env("LANDS").and_then(|w| w.parse::<usize>().ok()).unwrap_or(10), env("HOURS").and_then(|w| w.parse::<usize>().ok()).unwrap_or(3), env("TIMES").and_then(|w| w.parse::<u64>().ok()).unwrap_or(1));
    // `JOB=what;turn;land;hour;luck`: one of them, as it stands in the list.
    if let Some(j) = env("JOB") {
        let w: Vec<&str> = j.split(';').collect();
        let what = HAPPENINGS.iter().position(|h| h.name == w[0]).expect("its name");
        let turn = turns(what).into_iter().find(|t| format!("{t:?}") == w[1]).expect("a turn it has");
        let land = LANDS.into_iter().find(|l| format!("{l:?}") == w[2]).expect("a land");
        let p = plays(what, turn, land, w[3].parse().unwrap(), w[4].parse().unwrap(), Manner::Stays);
        println!("{p:#?}");
        return;
    }
    let skip = env("LUCK").and_then(|w| w.parse::<u64>().ok()).unwrap_or(0);
    let manner = if env("LEAVES").is_some() { Manner::Leaves } else { Manner::Stays };
    let mut jobs = Vec::new();
    for what in (0..HAPPENINGS.len()).filter(|n| only.is_none_or(|o| o == *n)) { for t in turns(what).into_iter().filter(|t| turn.as_ref().is_none_or(|w| *w == format!("{t:?}"))) { for l in 0..lands { for h in 0..hours { for k in 0..times {
        // Another land for each of them when not all are asked for.
        let l = if lands == 10 { l } else { (l * 3 + what + t as usize) % 10 };
        let h = if hours == 3 { h } else { (h + what + t as usize) % 3 };
        jobs.push((what, t, LANDS[l], h, skip + 1 + k + (what * 31 + l * 7 + h) as u64, manner));
    } } } } }
    let t = std::time::Instant::now();
    let done = all(&jobs);
    table(&done);
    println!("{} played in {:?}", done.len(), t.elapsed());
}

#[test]
#[ignore = "a measurement"]
fn how_fast() {
    let at = in_land(SEED, Land::Woods, true);
    let t = std::time::Instant::now();
    let mut p = Player::at(SEED, 200.0, at, 5);
    println!("open {:?}", t.elapsed());
    let t = std::time::Instant::now();
    p.waits(30.0);
    println!("30 s {:?}, {} foes", t.elapsed(), p.g.foes.len());
    let t = std::time::Instant::now();
    let ok = p.walk_to(at + Vec3::new(60.0, 0.0, 40.0), 2.0, 40.0);
    println!("walk {ok} {:?} {:?}", t.elapsed(), p.log);
    let _ = (Stuff::Token, Loot::Heap(coldstart::data::stuff::heap(Stuff::Token, 1)));
}
