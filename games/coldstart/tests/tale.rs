//! The long story, walked from one end to the other.

use coldstart::{
    data::{lore::{CHAPTERS, Scene}, stuff::Stuff},
    sim::{
        Game, Input,
        body::Life,
        game::{News, WorldSave},
        loot::Loot,
        story::{BY_THE_HEARTH, Errand, TOLD, WALKED},
    },
};
use glam::Vec3;

fn steps(g: &mut Game, many: u32, tales: &mut Vec<(&'static str, bool)>) {
    for _ in 0..many {
        g.hero.life.health = 100.0;
        g.step(&Input::default());
        for n in g.news.drain(..) { if let News::Tale { title, radio, .. } = n { tales.push((title, radio)) } }
    }
}
fn goes_to(g: &mut Game, at: Vec3) {
    g.need_land(at);
    g.move_to(at);
}

#[test]
fn the_whole_road_can_be_walked_and_ends_in_the_morning() {
    let mut g = Game::open(WorldSave { seed: 7, ..WorldSave::default() }, Life::new("ONE"));
    g.first_fell = true;
    let mut tales = Vec::new();
    steps(&mut g, 30, &mut tales);
    assert_eq!(tales, [(CHAPTERS[0].title, false)], "it begins by saying what it is about");
    let mut from = g.hero.at;
    for (n, c) in CHAPTERS.iter().enumerate() {
        tales.clear();
        let q = g.quests.iter().find(|q| q.chapter == Some(n as u8)).cloned().unwrap_or_else(|| panic!("there is a chapter {n}"));
        // A bit of the way, and MARROW calls; but only once for each stretch.
        let whole = (q.at - from).length();
        for k in [0.6, 0.35, 0.1_f32] { goes_to(&mut g, q.at + (from - q.at).normalize_or(Vec3::X) * (c.away * k).min(whole)); steps(&mut g, 40, &mut tales); }
        assert!(tales.iter().filter(|t| t.1).count() <= 3 && tales.iter().any(|t| t.1), "{n}: {tales:?}");
        if c.goal != coldstart::data::lore::Goes::Slay { assert!(g.scenes().any(|s| s.1 == c.scene && s.0 == q.at), "{n}: something is there") }
        // On the ground, in the hand, or already in the fire.
        let embers = |g: &Game| usize::from(g.embers) + usize::from(g.carries()) + g.drops.iter().filter(|d| matches!(d.what, Loot::Heap(h) if h.what == Stuff::Ember)).count();
        g.drops.clear();
        let had = embers(&g);
        if let Errand::Slay(_) = q.what { g.quests.iter_mut().find(|o| o.id == q.id).unwrap().left = 0 } else { goes_to(&mut g, q.at + Vec3::Y * 0.1) }
        steps(&mut g, 40, &mut tales);
        assert_eq!(usize::from(g.chapter), n + 1);
        assert_eq!(embers(&g), had + 1, "{n}: a piece of the sun was kept there");
        assert!(g.scenes().any(|s| s.1 == c.scene));
        from = q.at;
    }
    assert!(g.quests.iter().all(|q| q.chapter.is_none()) && g.chapter == WALKED);
    assert!(g.scenes().any(|s| s == (BY_THE_HEARTH, Scene::Marrow)), "MARROW came home");
    // Not yet: the fire is small.
    goes_to(&mut g, BY_THE_HEARTH + Vec3::X * 3.0);
    tales.clear();
    steps(&mut g, 60, &mut tales);
    assert!(tales.is_empty() && g.chapter == WALKED);
    g.embers = 55;
    steps(&mut g, 60, &mut tales);
    assert_eq!((tales.len(), g.chapter), (1, TOLD), "once, and only once");
    // And it is still told when the world is opened again.
    let again = Game::open(g.save(), g.hero.life.clone());
    assert!(again.chapter == TOLD && again.scenes().any(|s| s.0 == BY_THE_HEARTH));
}
