//! Every secret is found by somebody who knows nothing but what is told near it: the hint is found and
//! read with the button, and what it says is done with the button too.

mod hand;

use coldstart::{
    data::{secrets::{Secret, TALES}, touch::Touchy},
    sim::{
        Game, Input,
        body::Life,
        far::{Hosting, Visiting},
        game::{Ask, Emote, News, Phase, DAY_SECONDS, GREY_SECONDS, SIREN_SECONDS},
        secrets::STREETS,
        touch::{Fiddle, HINT, How, Spot, Touch},
    },
};
use glam::{IVec2, Vec2, Vec3};
use hand::*;

/// Chunks round home that are gone through for them.
const REACH: i32 = 24;

/// Where there is one of that kind that is complete: its hint, and all its parts, in order.
fn places_of(g: &mut Game, s: Secret, at: IVec2) -> (Vec<Spot>, Vec<(Spot, Touch)>) {
    let all: Vec<(Spot, Touch)> = g.places.chunk(at).touches.iter().enumerate().map(|(n, t)| ((at, n as u16), *t)).filter(|(_, t)| t.part.is_some_and(|p| p.0 == s)).collect();
    let hints = all.iter().filter(|(_, t)| t.part.is_some_and(|p| p.1 == HINT)).map(|(k, _)| *k).collect();
    let mut parts: Vec<(Spot, Touch)> = all.into_iter().filter(|(_, t)| t.part.is_some_and(|p| p.1 != HINT)).collect();
    parts.sort_by_key(|(_, t)| t.part.map_or(0, |p| p.1));
    (hints, parts)
}
/// Figures said in some words, one by one.
fn figures(words: &str) -> Vec<u8> { words.split(['.', ' ', ',', ':']).filter(|w| w.len() == 1).filter_map(|w| w.parse().ok()).collect() }

/// Reads the hint there with the button. What it says.
fn reads(g: &mut Game, hints: &[Spot]) -> Option<String> {
    for h in hints {
        if !stands_before(g, *h) { continue }
        let heard = said(&presses(g, false));
        if let Some(w) = heard.first() { return Some(w.clone()) }
    }
    None
}
fn sets_clock(g: &mut Game, seconds: f64) { g.clock = f64::from(g.day()) * DAY_SECONDS + seconds; }
fn next_day(g: &mut Game) { g.clock = f64::from(g.day() + 1) * DAY_SECONDS + 200.0; }

/// Goes by what the hint says. Whether it could be tried here at all.
#[allow(clippy::too_many_lines)]
fn solves(g: &mut Game, s: Secret, at: IVec2, words: &str, parts: &[(Spot, Touch)]) -> bool {
    let tap = |g: &mut Game, k: Spot| stands_before(g, k) && { presses(g, false); true };
    let hold = |g: &mut Game, k: Spot| stands_before(g, k) && { presses(g, true); true };
    let any = |g: &mut Game, what: &[Touchy]| -> Option<Spot> { let all = all_near(g, at, 3); all.into_iter().find(|(k, t)| what.contains(&t.what) && stands_before(g, *k)).map(|(k, _)| k) };
    match s {
        // Knock, and then harder: with a blade.
        Secret::HollowWall => {
            let k = parts[0].0;
            if !stands_before(g, k) { return false }
            assert!(said(&presses(g, false)).iter().any(|w| w.contains("HOLLOW")));
            let at = Input { yaw: g.hero.yaw, pitch: g.hero.pitch, ..Input::default() };
            for n in 0..120 { g.step(&Input { melee: n % 40 == 5, ..at }) }
            true
        }
        Secret::RedBook | Secret::StepsToNowhere => tap(g, parts[0].0),
        Secret::NumbersOnAir => {
            let code = figures(words);
            let code = &code[..3];
            let there = at + IVec2::X * STREETS;
            let (_, safe) = places_of(g, s, there);
            if safe.is_empty() || !stands_before(g, safe[0].0) { return false }
            presses(g, false);
            dials(g, code);
            true
        }
        Secret::KeyUnderMat => tap(g, parts[0].0) && tap(g, parts[1].0),
        Secret::ThirdGnome => tap(g, parts[2].0),
        Secret::StillDelivers | Secret::NineForty => {
            let number: Vec<u8> = if s == Secret::NineForty { words.chars().filter_map(|c| c.to_digit(10)).map(|d| d as u8).collect() } else { figures(words) };
            assert_eq!(number.len(), 4, "{words}");
            let Some(_) = any(g, &[Touchy::Telephone, Touchy::PhoneBox]) else { return false };
            presses(g, true);
            assert!(matches!(g.fiddle, Some(Fiddle::Digits { .. })));
            dials(g, &number);
            true
        }
        Secret::DoorAtDusk => {
            sets_clock(g, 300.0);
            if !tap(g, parts[0].0) { return false }
            assert!(!g.is_found(s), "it opens in broad daylight");
            sets_clock(g, GREY_SECONDS - SIREN_SECONDS + 5.0);
            assert_eq!(g.phase(), Phase::Siren);
            tap(g, parts[0].0)
        }
        Secret::FourSisters => {
            let lit: Vec<bool> = words.split([' ', ',']).filter_map(|w| match w { "LIT" => Some(true), "DARK" => Some(false), _ => None }).collect();
            assert_eq!(lit.len(), 4, "{words}");
            lit.iter().zip(parts).all(|(on, p)| !*on || tap(g, p.0))
        }
        Secret::YourGrave => { if !stands_before(g, parts[0].0) { return false } assert!(said(&presses(g, false)).iter().any(|w| w.contains("TEST"))); hold(g, parts[0].0) }
        Secret::LostSong => {
            let notes: Vec<Vec2> = words.split([' ', ',', '.']).filter_map(|w| match w { "UP" => Some(Vec2::Y), "DOWN" => Some(Vec2::NEG_Y), "LEFT" => Some(Vec2::NEG_X), "RIGHT" => Some(Vec2::X), _ => None }).collect();
            assert_eq!(notes.len(), 6, "{words}");
            if !tap(g, parts[0].0) { return false }
            for n in notes { sets(g, n, false); waits(g, 0.3); }
            sets(g, Vec2::ZERO, true);
            true
        }
        Secret::DuckTrail => parts.iter().all(|p| tap(g, p.0)),
        // Two are needed for it: `two_ring_the_four_bells`.
        Secret::FourBells => false,
        Secret::Thirteen => {
            if !stands_before(g, parts[0].0) { return false }
            presses(g, true);
            dials(g, &[1, 3]);
            waits(g, 0.2);
            assert!(g.hero.at.y > 6.0, "it does not go up: {}", g.hero.at);
            // There is a chair, and a way down again.
            let down = parts.iter().find(|p| p.1.part == Some((s, 1))).expect("a lift up there").0;
            assert!(tap(g, down), "no way down");
            waits(g, 0.2);
            assert!(g.hero.at.y < 6.0, "it does not go down");
            true
        }
        Secret::Scarecrow => (0..3).all(|_| g.is_found(s) || tap(g, parts[0].0)),
        Secret::OwesYou | Secret::LonelySeat => (0..3).all(|_| hold(g, parts[0].0)),
        Secret::KnockTwice => {
            if !stands_before(g, parts[0].0) { return false }
            presses(g, true);
            presses(g, true);
            waits(g, 7.0);
            true
        }
        Secret::FortyOne => { if !tap(g, parts[0].0) { return false } for _ in 0..43 { calms(g); waits(g, 1.0); } true }
        Secret::ShyMirror => {
            g.hero.lamp = true;
            if !tap(g, parts[0].0) { return false }
            assert!(!g.is_found(s), "it is not shy at all");
            g.hero.lamp = false;
            tap(g, parts[0].0)
        }
        Secret::WallAnswers => {
            let Some(k) = any(g, &[Touchy::WriteWall]) else { return false };
            presses(g, true);
            for _ in 0..3 { sets(g, Vec2::ZERO, true); }
            tap(g, k);
            assert!(!g.is_found(s), "it has not slept on it");
            next_day(g);
            tap(g, k)
        }
        Secret::OneCupADay => (0..3).all(|n| { let did = hold(g, parts[0].0) && hold(g, parts[0].0); assert!(n == 2 || !g.is_found(s), "twice a day counts twice"); next_day(g); did }),
        Secret::HighScore => {
            let Some(_) = any(g, &[Touchy::Arcade]) else { return false };
            presses(g, false);
            // It is played, one button and nothing else.
            let look = Input { yaw: g.hero.yaw, pitch: g.hero.pitch, ..Input::default() };
            for _ in 0..60 * 60 * 8 {
                let Some(Fiddle::Plays { round, .. }) = &g.fiddle else { break };
                if round.over { break }
                // Somebody who has beaten it stops trying.
                let press = round.hint() && !g.is_found(s) && round.score <= if round.game == 0 { 9 } else { 41 };
                g.hero.since_hurt = 9.0;
                if g.foes.len() > 3 { g.foes.clear() }
                g.hero.life.health = 90.0;
                g.step(&Input { tap: press, ..look });
            }
            waits(g, 0.2);
            true
        }
        Secret::OneSalute => {
            let Some(_) = any(g, &[Touchy::Statue]) else { return false };
            g.emote(6);
            assert!(matches!(g.hero.emote, Some(Emote { what: 6, .. })), "no salute");
            for _ in 0..90 { calms(g); g.step(&Input { yaw: g.hero.yaw, ..Input::default() }) }
            true
        }
        Secret::FiveCandles => parts.iter().all(|p| tap(g, p.0)),
        Secret::GreenMan => { if !tap(g, parts[0].0) { return false } waits(g, 10.0); true }
        // Smallest first, as it says.
        Secret::GlassSong => {
            let mut all = parts.to_vec();
            all.sort_by_key(|p| p.1.look);
            all.iter().all(|p| tap(g, p.0))
        }
    }
}

#[test]
fn every_secret_is_found_by_its_hint_alone() {
    let mut left: Vec<Secret> = TALES.iter().map(|t| t.what).filter(|s| *s != Secret::FourBells).collect();
    for seed in [44, 5, 7] {
        let mut chunks: Vec<IVec2> = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| IVec2::new(x, z))).collect();
        chunks.sort_by_key(|c| c.length_squared());
        // One world for each of them would be made anew every time: one for all, and each once.
        let mut g = game(seed);
        for c in chunks {
            if left.is_empty() { return }
            let here: Vec<Secret> = left.iter().copied().filter(|s| g.places.chunk(c).touches.iter().any(|t| t.part.is_some_and(|p| p.0 == *s && p.1 == HINT || p.0 == Secret::YourGrave))).collect();
            for s in here {
                let (mut hints, parts) = places_of(&mut g, s, c);
                // It is its own hint.
                if s == Secret::YourGrave { hints.push(parts[0].0) }
                g.hero.lamp = false;
                sets_clock(&mut g, 200.0);
                let Some(words) = reads(&mut g, &hints) else { println!("seed {seed}, {c}: the hint for {s:?} cannot be read: {:?}", g.prompt().map(|p| p.what)); continue };
                assert!(!g.is_found(s), "{s:?} is found by reading of it");
                let had = worth(&g);
                if !solves(&mut g, s, c, &words, &parts) { println!("seed {seed}, {c}: {s:?} cannot be tried: {:?}", g.prompt().map(|p| (p.what, p.tap))); continue }
                assert!(g.is_found(s), "seed {seed}, {c}: {s:?} was done as it says, and nothing happened: {words}");
                waits(&mut g, 0.3);
                let paid = worth(&g);
                assert!(paid > had || matches!(s.tale().prize, coldstart::data::secrets::Prize::Laugh | coldstart::data::secrets::Prize::Floats), "{s:?} gives nothing");
                // It is found once.
                let many = g.found().count();
                let (_, parts) = places_of(&mut g, s, c);
                if !matches!(s, Secret::HighScore | Secret::Thirteen | Secret::WallAnswers | Secret::DoorAtDusk | Secret::ShyMirror | Secret::OneCupADay) { let drops = g.drops.len(); solves(&mut g, s, c, &words, &parts); assert!(g.found().count() == many && g.drops.len() <= drops + 1, "{s:?} is found twice") }
                g.drops.clear();
                g.fiddle = None;
                left.retain(|l| *l != s);
            }
        }
    }
    assert!(left.is_empty(), "nobody found {left:?}");
}

struct Party { host: Game, hosting: Hosting, guest: Game, visiting: Visiting }
impl Party {
    fn turns(&mut self, n: usize) -> Vec<News> {
        let mut all = Vec::new();
        for _ in 0..n {
            for (up, _) in self.visiting.after(&mut self.guest) { self.hosting.hear(&mut self.host, self.guest.me, up) }
            self.host.step(&Input { yaw: self.host.hero.yaw, ..Input::default() });
            for (_, word, _) in self.hosting.after(&mut self.host) { self.visiting.hear(&mut self.guest, word) }
            self.guest.step(&Input { yaw: self.guest.hero.yaw, ..Input::default() });
            all.append(&mut self.guest.news);
            self.host.news.clear();
        }
        all
    }
}

#[test]
fn two_ring_the_four_bells() {
    let mut host = Game::new(44, Life::new("AL"));
    let mut hosting = Hosting::default();
    let life = Life::new("BO");
    let who = hosting.welcome(&mut host, &life).expect("room");
    let guest = Game::guest(host.places.world.seed, host.clock, who, life);
    let mut p = Party { host, hosting, guest, visiting: Visiting::default() };
    p.turns(4);
    let mut chunks: Vec<IVec2> = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| IVec2::new(x, z))).collect();
    chunks.sort_by_key(|c| c.length_squared());
    let (_, bells) = chunks.into_iter().find_map(|c| { let f = places_of(&mut p.host, Secret::FourBells, c); (f.1.len() == 4).then_some(f) }).expect("bells somewhere");
    let at = bells[1].1.foot;
    p.host.move_to(at + Vec3::Z);
    p.guest.move_to(at + Vec3::new(1.0, 0.0, 1.0));
    p.turns(6);
    // One alone cannot.
    for b in &bells { p.host.ask(Ask::Touch { chunk: b.0.0, n: b.0.1, how: How::Tap, way: Vec2::Y }); p.turns(20); }
    assert!(!p.host.is_found(Secret::FourBells));
    let mut heard = Vec::new();
    for (i, b) in bells.iter().enumerate() {
        let ask = Ask::Touch { chunk: b.0.0, n: b.0.1, how: How::Tap, way: Vec2::Y };
        if i % 2 == 0 { p.host.ask(ask) } else { p.guest.ask(ask) }
        heard.append(&mut p.turns(30));
    }
    assert!(p.host.is_found(Secret::FourBells) && p.guest.is_found(Secret::FourBells));
    assert!(heard.iter().any(|n| matches!(n, News::Secret { what: Secret::FourBells, near: true, .. })), "whoever rang two of them hears nothing of it");
    // Kept with the world, and told to whoever comes later.
    let again = Game::open(p.host.save(), Life::new("AL"));
    assert!(again.is_found(Secret::FourBells));
    let life = Life::new("CY");
    let who = p.hosting.welcome(&mut p.host, &life).expect("room");
    let mut late = Game::guest(p.host.places.world.seed, p.host.clock, who, life);
    let mut v = Visiting::default();
    p.host.step(&Input::default());
    for (w, word, _) in p.hosting.after(&mut p.host) { if w == who { v.hear(&mut late, word) } }
    late.step(&Input::default());
    assert!(late.is_found(Secret::FourBells));
}
