//! A hand, for tests: it stands before things, looks at them and presses the button, as a player does.
#![allow(dead_code)]

use coldstart::{
    data::touch::Touchy,
    sim::{Game, Input, body::Life, deeds::Thing, game::News, touch::{How, Spot, Touch}},
};
use glam::{IVec2, Vec3};

pub fn game(seed: u64) -> Game {
    let mut g = Game::new(seed, Life::new("TEST"));
    g.hero.life.tune = 99_999.0;
    g
}
/// Everybody else who might come by is sent away, and the hand is well.
pub fn calms(g: &mut Game) {
    g.foes.clear();
    g.events.clear();
    g.hero.life.health = g.hero.life.health.max(90.0);
    g.hero.since_hurt = 99.0;
}
pub fn looks_at(g: &Game, at: Vec3) -> Input {
    let to = at - g.hero.eye();
    Input { yaw: (-to.x).atan2(-to.z), pitch: to.y.atan2(to.x.hypot(to.z)), ..Input::default() }
}
/// A few moments, with everything that was heard in them.
pub fn waits(g: &mut Game, seconds: f32) -> Vec<News> {
    let still = Input { yaw: g.hero.yaw, pitch: g.hero.pitch, ..Input::default() };
    let mut all = Vec::new();
    for _ in 0..(seconds * 60.0).ceil() as u32 { g.step(&still); all.append(&mut g.news); }
    all
}
/// All places a hand may be laid on within so many chunks of there, the nearest first.
pub fn all_near(g: &mut Game, mid: IVec2, reach: i32) -> Vec<(Spot, Touch)> {
    let mut chunks: Vec<IVec2> = (-reach..=reach).flat_map(|x| (-reach..=reach).map(move |z| mid + IVec2::new(x, z))).collect();
    chunks.sort_by_key(|c| (*c - mid).length_squared());
    chunks.into_iter().flat_map(|c| g.places.chunk(c).touches.iter().enumerate().map(|(n, t)| ((c, n as u16), *t)).collect::<Vec<_>>()).collect()
}
/// Goes and stands where it can be used, and looks at it. Whether the button is for it.
pub fn stands_before(g: &mut Game, spot: Spot) -> bool {
    let Some(t) = g.touch(spot) else { return false };
    if g.hero.perch.is_some() { g.stands_up() }
    let aim = g.touch_box(spot, &t).at;
    for far in [1.3_f32, 0.9, 1.8, 0.6, 2.2] {
        for turn in 0..12 {
            // From the front first.
            let a = t.yaw + [0.0, 0.5, -0.5, 1.0, -1.0, 1.5, -1.5, 2.0, -2.0, 2.5, -2.5, 3.1][turn];
            let p = Vec3::new(aim.x + a.sin() * far, t.foot.y, aim.z + a.cos() * far);
            let floor = g.places.support(p + Vec3::Y * 0.5, 0.3, 0.9);
            if (floor - t.foot.y).abs() > 1.2 { continue }
            let p = Vec3::new(p.x, floor, p.z);
            if g.places.blocked(p + Vec3::Y * 0.4, 0.3, 1.3).is_some() { continue }
            g.move_to(p);
            calms(g);
            let i = looks_at(g, aim);
            g.step(&i);
            let i = looks_at(g, aim);
            g.step(&i);
            // What is in a thing comes first, and what the thing is after that.
            if let Some(Thing::Hold(c, n)) = g.prompt().map(|p| p.what) && t.foot.distance(g.hero.at) < 2.5 { let day = g.day(); g.places.changed.entry(c).or_default().opened.insert(n, day); g.step(&i); }
            if g.prompt().is_some_and(|p| p.what == Thing::Touch(spot.0, spot.1)) { return true }
        }
    }
    false
}
/// Presses the button, or the second one. What was heard.
pub fn presses(g: &mut Game, second: bool) -> Vec<News> {
    let at = Input { yaw: g.hero.yaw, pitch: g.hero.pitch, ..Input::default() };
    let mut all = Vec::new();
    for n in 0..2 { g.step(&Input { tap: n == 0 && !second, other: n == 0 && second, ..at }); all.append(&mut g.news); }
    for _ in 0..12 { g.step(&at); all.append(&mut g.news); }
    all
}
/// One button more, while there is something to set, play or write.
pub fn sets(g: &mut Game, go: glam::Vec2, tap: bool) -> Vec<News> {
    let at = Input { yaw: g.hero.yaw, pitch: g.hero.pitch, ..Input::default() };
    g.step(&Input { go, tap, ..at });
    g.step(&at);
    std::mem::take(&mut g.news)
}
/// Sets a number, figure by figure.
pub fn dials(g: &mut Game, figures: &[u8]) -> Vec<News> {
    let mut all = Vec::new();
    let mut now = 0;
    for f in figures {
        while now != *f { all.append(&mut sets(g, glam::Vec2::Y, false)); now = (now + 1) % 10; }
        all.append(&mut sets(g, glam::Vec2::ZERO, true));
    }
    all
}
pub fn said(news: &[News]) -> Vec<String> { news.iter().filter_map(|n| if let News::Speech { words, .. } = n { Some(words.clone()) } else { None }).collect() }
pub fn touched(news: &[News], what: Touchy) -> bool { news.iter().any(|n| matches!(n, News::Touched { what: w, how, .. } if *w == what && *how != How::Rests)) }
/// All that somebody has that is worth something.
pub fn worth(g: &Game) -> u32 { g.hero.life.bag.heaps.iter().map(|n| u32::from(*n)).sum::<u32>() + g.hero.life.bag.items.len() as u32 + g.drops.len() as u32 }
