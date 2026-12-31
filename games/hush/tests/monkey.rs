//! Hands that do anything at all: every button, on every page, on every floor, alone and with
//! others. Nothing they do may break what is always true. `HUSH_MONKEY=300` plays 300 games.

mod common;

use common::{Bot, check};
use glam::Vec2;
use hush::{
    data::regions,
    sim::{Game, Input, game::STEP, map::Prop, menu::MenuInput, save::Save},
};
use oz_core::rng::Rng;

const GAMES: u64 = 24;
const SECONDS: f32 = 60.0;
/// How long the hands go on doing one thing.
const MOOD_STEPS: std::ops::Range<usize> = 10..90;
/// More than anyone could come by in a minute.
const TOO_MUCH_GOLD: u32 = 1_000_000;

fn any(rng: &mut Rng, now: &Input) -> Input {
    let odds = |rng: &mut Rng, share: f32| rng.chance(share);
    let menu = MenuInput {
        step: odds(rng, 0.12).then(|| *rng.pick(&[(0, 1), (0, -1), (1, 0), (-1, 0)]).unwrap()),
        accept: odds(rng, 0.10), back: odds(rng, 0.03), tab: if odds(rng, 0.03) { 1 } else { 0 }, alt: odds(rng, 0.02),
        point: odds(rng, 0.05).then(|| rng.below(40)), click: odds(rng, 0.02), drop: odds(rng, 0.02), close: odds(rng, 0.02), section: odds(rng, 0.01).then(|| rng.below(12)),
    };
    Input {
        light: odds(rng, 0.06), heavy: odds(rng, 0.02), dodge: odds(rng, 0.02), act: odds(rng, 0.05), cast: odds(rng, 0.02), item: odds(rng, 0.01), swap: odds(rng, 0.02),
        lamp: odds(rng, 0.005), lock: odds(rng, 0.02), lock_step: if odds(rng, 0.02) { 1 } else { 0 }, spell_step: if odds(rng, 0.02) { 1 } else { 0 }, item_step: if odds(rng, 0.02) { 1 } else { 0 },
        pack: odds(rng, 0.004), journal: odds(rng, 0.002), pause: odds(rng, 0.002), ping: odds(rng, 0.01), say: odds(rng, 0.002), menu, ..*now
    }
}

fn delver(name: &str, floor: u16, seed: u64) -> Save {
    let mut save = Save::new(name, (seed % 6) as u8, (seed / 2 % 6) as u8, seed);
    let depth = regions::depth(floor).max(1);
    save.level = 1 + u32::from(depth);
    (save.points, save.gold, save.deepest) = (save.level, 900, depth);
    let mut rng = Rng::new(seed);
    for _ in 0..12 {
        let (what, tier, traits, named) = save.roll(&mut rng, depth, 2);
        let id = save.gain(what, tier, traits, named);
        save.wear(id);
    }
    save.uses.fill(2);
    save.spells = hush::data::magic::Spell::all().collect();
    save.ready = rng.pick(&[[5, 7, 13, 20], [8, 9, 10, 11], [0, 3, 18, 23], [24, 25, 26, 33]]).unwrap().map(hush::data::magic::Spell).to_vec();
    save
}

#[test]
fn nothing_that_can_be_pressed_breaks_anything() {
    let games = std::env::var("HUSH_MONKEY").ok().and_then(|n| n.parse().ok()).unwrap_or(GAMES);
    let begin = std::env::var("HUSH_MONKEY_FROM").ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    let next = std::sync::atomic::AtomicU64::new(begin);
    let broken = std::sync::atomic::AtomicU64::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if seed >= begin + games {
                    break;
                }
                if std::panic::catch_unwind(|| play(seed)).is_err() {
                    broken.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
            });
        }
    });
    assert_eq!(broken.into_inner(), 0, "games that broke something");
}

fn play(seed: u64) {
    let mut rng = Rng::new(seed * 7919 + 1);
    let floors: Vec<u16> = (0..=regions::BOTTOM + 3).chain((0..regions::WAYS_ASIDE.len()).map(regions::aside)).collect();
    let floor = floors[(seed as usize * 5) % floors.len()];
    let mut game = Game::new(delver("ONE", floor, seed));
    game.pages.clear();
    for n in 0..seed % 4 {
        game.join(delver("OTHER", floor, seed * 31 + n)).expect("there is room");
    }
    game.enter(floor);
    let mut moods = vec![(0usize, Input::default()); game.others.len() + 1];
    let mut bot = Bot { dodge: Some(0.2), blows: 0, hurt: 0 };
    for step in 0..(SECONDS / STEP) as usize {
        for (left, now) in &mut moods {
            if *left == 0 {
                *left = MOOD_STEPS.start + rng.below(MOOD_STEPS.len());
                *now = Input {
                    walk: Vec2::new(rng.range(-1.0, 1.0), rng.range(-0.4, 1.0)), yaw: now.yaw + rng.range(-1.2, 1.2), pitch: rng.range(-0.6, 0.4),
                    sprint: rng.chance(0.3), block: rng.chance(0.2), light_held: rng.chance(0.2), act_held: rng.chance(0.2), ..Input::default()
                };
            }
            *left -= 1;
        }
        let mut mine = any(&mut rng, &moods[0].1);
        mine.act &= !game.prompt().is_some_and(|(_, words)| words.contains("UP")) || rng.chance(0.05);
        mine.pause &= step % 4 == 0;
        // Half of them know where they are going, or nothing much would ever be met.
        if seed.is_multiple_of(2) && !game.paused() && let Some(to) = game.floor.find(|p| if step % 2400 < 1200 { p == Prop::Down } else { matches!(p, Prop::Chest { .. } | Prop::Event(_)) }).map(|i| game.floor.props[i].at) {
            let led = bot.ask(&mut game, to, true);
            mine = Input { walk: led.walk, yaw: led.yaw, act: led.act || mine.act, light: led.light || mine.light, ..mine };
        }
        for (n, other) in game.others.iter_mut().enumerate() {
            if let Some((_, now)) = moods.get(n + 1) {
                other.input = any(&mut rng, now);
            }
        }
        game.step(&mine);
        game.fx.clear();
        game.wants.clear();
        if step % 7 == 0 {
            let gold = std::iter::once(&game.save).chain(game.others.iter().map(|o| &o.save)).map(|s| s.gold).max();
            assert!(gold < Some(TOO_MUCH_GOLD), "game {seed}: {gold:?} gold");
            check(&game, &format!("game {seed}, floor {} (from {floor}), second {:.1}, page {:?}", game.floor.number, step as f32 * STEP, game.pages.last().map(|p| &p.page)));
        }
        // Down again: there is more to break there.
        game.leave = None;
        if game.in_town() && !game.paused() && floor > 0 && step % 600 == 0 {
            game.enter(floors[rng.below(floors.len())]);
        }
        // Most are nursed along, so that what is awake stays after them.
        if !seed.is_multiple_of(3) && step % 120 == 0 {
            game.everyone(|g| g.body.life = g.body.max_life);
        }
    }
}
