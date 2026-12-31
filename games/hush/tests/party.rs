//! Whether two, three and four have as hard a time of it as one. Everybody here plays on one
//! machine, and none of them plays especially well.

mod common;

use common::Bot;
use glam::Vec2;
use hush::{
    data::{foes::Kind, regions, story::Who},
    sim::{Game, Input, game::STEP, menu::Page, save::Save},
};

fn delver(name: &str, floor: u16, level: u32, seed: u64) -> Save {
    let mut save = Save::new(name, 0, seed as u8 % 4, seed);
    save.level = level;
    save.mae_met = true;
    save.met.push(Who::Hesk);
    for t in &mut save.pack {
        t.tier = (regions::depth(floor) / 3) as u8;
    }
    let sum = save.sum();
    save.life = save.max_life(&sum);
    save
}

#[derive(Debug, Default, Clone, Copy)]
struct Told {
    won: bool,
    secs: f32,
    /// Of a whole life, how much each lost altogether; and how often anyone went down.
    lost: f32,
    downs: u32,
}

fn play(many: usize, floor: u16, dodge: Option<f32>, seed: u64, set: impl Fn(&mut Game) -> Vec<u32>, levels: [i32; 4]) -> Told {
    let level = |i: usize| (regions::level(floor) as i32 + levels[i]).max(1) as u32;
    let mut game = Game::new(delver("ONE", floor, level(0), seed));
    game.pages.clear();
    for i in 1..many {
        game.join(delver(["", "TWO", "THREE", "FOUR"][i], floor, level(i), seed + i as u64)).expect("a seat");
    }
    game.enter(floor);
    let kept = set(&mut game);
    let mut bots: Vec<Bot> = (0..many).map(|i| Bot { dodge: dodge.map(|d| d + i as f32 * 0.02), blows: 0, hurt: 0 }).collect();
    let mut told = Told::default();
    let mut was = vec![(1.0f32, false); many];
    while told.secs < 300.0 {
        told.secs += STEP;
        let mut asks = Vec::new();
        for id in game.ids() {
            let ask = game.with(id, |g| {
                let to = g.fallen_near().map(|_| g.body.at).or_else(|| g.foes.iter().filter(|f| f.alive()).min_by(|a, b| a.at.distance(g.body.at).total_cmp(&b.at.distance(g.body.at))).map(|f| f.at)).unwrap_or(g.body.at);
                let mut ask = bots[usize::from(id)].ask(g, to, true);
                // Whoever is near one who is down gets them up, when nothing is about to land.
                if g.fallen_near().is_some() && !ask.dodge {
                    ask = Input { act_held: true, yaw: ask.yaw, ..Input::default() };
                }
                ask
            });
            asks.push((id, ask));
        }
        for (id, ask) in &asks[1..] {
            game.others.iter_mut().find(|o| o.id == *id).expect("seated").input = *ask;
        }
        let first = asks[0].1;
        game.step(&first);
        for (id, body, up) in game.bodies() {
            let share = body.life / body.max_life;
            let (before, down) = was[usize::from(id)];
            told.lost += (before - share).max(0.0) / many as f32;
            told.downs += u32::from(!up && !down);
            was[usize::from(id)] = (share, !up);
        }
        if game.dying.is_some() || game.floor.number != floor {
            return told;
        }
        let over = game.foes.iter().filter(|f| kept.contains(&f.id)).all(|f| !f.alive()) || game.pages.iter().any(|p| matches!(p.page, Page::MaeChoice | Page::EndChoice));
        if over {
            told.won = true;
            return told;
        }
    }
    told
}

fn lord(kind: Kind) -> impl Fn(&mut Game) -> Vec<u32> {
    move |g| {
        let i = g.foes.iter().position(|f| f.kind == kind).expect("it is on its floor");
        let (middle, id) = (g.foes[i].at, g.foes[i].id);
        g.foes.retain(|f| f.id == id);
        for id in g.ids() {
            g.with(id, |g| g.body.at = middle + Vec2::from_angle(1.57 + f32::from(id) * 0.4) * 6.0);
        }
        vec![id]
    }
}

/// A room of whatever walks there: as many more of it as a real floor has for that many.
fn pack(g: &mut Game) -> Vec<u32> {
    let at = g.body.at;
    let level = g.level();
    let kinds: Vec<Kind> = g.foes.iter().map(|f| f.kind).filter(|k| !k.is_lord() && *k != Kind::Straw).take(3 + g.others.len() * 3 / 4).collect();
    if std::env::var("SAY").is_ok() {
        println!("floor {} of {}: {kinds:?}", g.floor.number, g.others.len() + 1);
    }
    g.foes.clear();
    let mut all = Vec::new();
    for (i, k) in kinds.into_iter().enumerate() {
        let spot = (4..12).map(|n| at + Vec2::from_angle(i as f32 * 1.3 + n as f32 * 0.7) * (4.0 + (n % 3) as f32)).find(|to| g.floor.clear(at, *to, 0.5)).unwrap_or(at + Vec2::X);
        all.push(g.add_foe(k, spot, level));
        g.foes.last_mut().expect("added").wake();
    }
    all
}

fn mean(all: &[Told]) -> (f32, f32, f32, f32) {
    let n = all.len() as f32;
    (all.iter().filter(|t| t.won).count() as f32 / n, all.iter().map(|t| t.secs).sum::<f32>() / n, all.iter().map(|t| t.lost).sum::<f32>() / n, all.iter().map(|t| t.downs).sum::<u32>() as f32 / n)
}

#[test]
fn guardians_are_as_hard_for_four_as_for_one() {
    let lords: Vec<(usize, Kind)> = regions::REGIONS.iter().map(|r| r.lord).enumerate().collect();
    let mut rows = Vec::new();
    std::thread::scope(|s| {
        let runs: Vec<_> = (1..=4).map(|many| {
            let lords = &lords;
            s.spawn(move || {
                let mut all = Vec::new();
                for (r, kind) in lords {
                    for seed in [5, 17] {
                        all.push(play(many, regions::lords_floor(*r), Some(0.14), seed, lord(*kind), [0; 4]));
                    }
                }
                all
            })
        }).collect();
        for (i, r) in runs.into_iter().enumerate() {
            let all = r.join().unwrap();
            let m = mean(&all);
            println!("lords, {}: won {:.2}, {:.0} s, lost {:.2} lives each, {:.1} downs", i + 1, m.0, m.1, m.2, m.3);
            if std::env::var("SAY").is_ok() {
                for (t, (_, k)) in all.chunks(2).zip(&lords) {
                    println!("    {k:?} {t:?}");
                }
            }
            rows.push(m);
        }
    });
    for (i, m) in rows.iter().enumerate().skip(1) {
        let one = rows[0];
        assert!(m.0 >= one.0 - 0.1, "{} win less: {}", i + 1, m.0);
        assert!((0.7..1.4).contains(&(m.1 / one.1)), "{} take {} s to one's {}", i + 1, m.1, one.1);
        assert!((0.6..1.4).contains(&(m.2 / one.2)), "{} lose {} lives to one's {}", i + 1, m.2, one.2);
    }
}

#[test]
fn rooms_are_as_hard_for_four_as_for_one() {
    for many in 1..=4 {
        let mut all = Vec::new();
        for floor in [2, 5, 8, 11, 14, 17, 20] {
            for seed in [3, 9, 21, 40] {
                all.push(play(many, floor, Some(0.14), seed, pack, [0; 4]));
            }
        }
        let m = mean(&all);
        println!("rooms, {many}: won {:.2}, {:.0} s, lost {:.2} lives each, {:.1} downs", m.0, m.1, m.2, m.3);
        assert!(m.0 >= 0.55 && (0.3..1.0).contains(&m.2) && m.1 < 45.0);
    }
}

#[test]
fn a_friend_of_any_level_can_come() {
    for more in [-20, -8, 0, 12, 40] {
        let mut all = Vec::new();
        for floor in [8, 14, 20] {
            for seed in [3, 9, 21, 40] {
                all.push(play(2, floor, Some(0.14), seed, pack, [0, more, 0, 0]));
            }
        }
        let m = mean(&all);
        if std::env::var("SAY").is_ok() {
            println!("{more:+} {all:#?}");
        }
        println!("a friend {more:+} levels: won {:.2}, {:.0} s, lost {:.2} lives each, {:.1} downs", m.0, m.1, m.2, m.3);
        // These never go round behind what is armoured in front, and one such fight can be
        // longer than all the others: so the middle one, not the mean.
        let mut secs: Vec<f32> = all.iter().map(|t| t.secs).collect();
        secs.sort_by(f32::total_cmp);
        let middle = secs[secs.len() / 2];
        assert!(m.0 >= 0.6 && middle > 5.0 && middle < 35.0, "it is not the same game with them: {middle} s");
    }
}

/// `cargo test -p hush --test party each_kind -- --ignored --nocapture`
#[test]
#[ignore = "says how long one of each takes; for whoever sets the numbers"]
fn each_kind() {
    let floors: Vec<u16> = (0..9).map(|r| r * 3 + 2).collect();
    std::thread::scope(|s| {
        for part in floors.chunks(3) {
            s.spawn(move || {
                for floor in part {
                    let region = &regions::REGIONS[usize::from((floor - 1) / 3)];
                    for kind in region.foes.iter().chain(&regions::WANDERERS) {
                        let one = |g: &mut Game| {
                            let (at, level) = (g.body.at, g.level());
                            let spot = (0..12).map(|n| at + Vec2::from_angle(n as f32 * 0.7) * 5.0).find(|to| g.floor.clear(at, *to, 0.5)).unwrap_or(at + Vec2::X);
                            g.foes.clear();
                            let id = g.add_foe(*kind, spot, level);
                            g.foes[0].wake();
                            vec![id]
                        };
                        let m = |many| mean(&[3, 9, 21].map(|seed| play(many, *floor, Some(0.14), seed, one, [0; 4])));
                        let (a, b) = (m(1), m(2));
                        println!("{floor:>2} {:<14} one: won {:.2} {:>4.0} s lost {:.2}   two: won {:.2} {:>4.0} s lost {:.2}", format!("{kind:?}"), a.0, a.1, a.2, b.0, b.1, b.2);
                    }
                }
            });
        }
    });
}
