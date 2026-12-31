//! Delvers who play by themselves.
#![allow(dead_code)]

use glam::Vec2;
use hush::{
    data::{foes::{Kind, Omen}, gear::Use},
    sim::{Game, Input, foe::State, hero::Do, map::{Floor, Tile, toward, turn}, menu::MenuInput},
};

pub struct Bot {
    /// Seconds before a blow lands at which they dodge; none never do.
    pub dodge: Option<f32>,
    pub blows: u32,
    pub hurt: u32,
}

impl Bot {
    /// Walks one step toward a cell, round corners, hitting whatever is close.
    pub fn ask(&mut self, game: &mut Game, to: Vec2, fight: bool) -> Input {
        let mut input = Input { yaw: game.body.yaw, ..Input::default() };
        if game.paused() {
            input.menu = MenuInput { accept: true, ..MenuInput::default() };
            return input;
        }
        let at = game.body.at;
        let field = game.floor.distances(Floor::cell(to), |t| t.walks() || matches!(t, Tile::Door));
        let next = if Floor::cell(at) == Floor::cell(to) { to } else { game.floor.downhill(&field, at).unwrap_or(to) };
        let mut yaw = toward(next - at);
        let foe = game.foes.iter().filter(|f| f.shows() && f.awake() && f.kind != Kind::Straw && f.at.distance(at) < 7.0 && game.floor.sees(at, f.at)).min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
        let mut walk = Vec2::Y;
        if let Some(foe) = foe.filter(|_| fight) {
            let gap = foe.at.distance(at) - foe.wide() - 0.42;
            yaw = toward(foe.at - at);
            let reach = game.weapon().facts().reach;
            walk = if gap > reach * 0.7 { Vec2::Y } else { Vec2::ZERO };
            let open = !matches!(foe.state, State::Wind { .. });
            input.light = gap < reach && open && game.body.breath > 12.0 && matches!(game.body.now, Do::Stand | Do::Strike { landed: true, .. });
            if let Some(dodge) = self.dodge {
                for f in &game.foes {
                    if let Some((omen, _, left)) = f.omen()
                        && left < dodge && omen != Omen::Dart && f.at.distance(at) < 6.0 {
                            input.dodge = true;
                            input.light = false;
                            walk = Vec2::new(0.6, -0.8);
                        }
                }
            }
            if game.body.life < game.body.max_life * 0.35 {
                input.item = true;
                game.save.ready_use = 0;
            }
        }
        if let Some(dodge) = self.dodge.filter(|_| fight) {
            // What is marked is walked out of; what is nearly here is dodged.
            let soon = game.perils.iter().filter_map(|p| p.strikes_in(at).filter(|_| game.floor.sees(p.at, at)).map(|left| (left, p))).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((left, p)) = soon {
                if left < dodge {
                    input.dodge = true;
                    input.light = false;
                }
                if let Some(out) = p.way_out(at) {
                    let turned = toward(out) - yaw;
                    walk = Vec2::new(-turned.sin(), turned.cos());
                    input.light = false;
                }
            }
        }
        input.walk = walk;
        input.yaw = game.body.yaw + turn(game.body.yaw, yaw).clamp(-0.25, 0.25);
        // Doors.
        input.act = game.prompt().is_some_and(|(t, _)| matches!(t, hush::sim::game::Target::Tile(_))) && !matches!(game.prompt(), Some((_, w)) if w == "SHUT THE DOOR");
        self.blows += u32::from(input.light);
        input
    }

    pub fn step(&mut self, game: &mut Game, to: Vec2, fight: bool) {
        let input = self.ask(game, to, fight);
        let life = game.body.life;
        game.step(&input);
        self.hurt += u32::from(game.body.life < life - 1.0);
        game.fx.clear();
    }

    pub fn walk(&mut self, game: &mut Game, to: Vec2, secs: f32) -> bool {
        let floor = game.floor.number;
        for _ in 0..(secs * 60.0) as u32 {
            if game.floor.number != floor {
                return false;
            }
            if game.body.at.distance(to) < 1.9 && !game.paused() {
                return true;
            }
            self.step(game, to, true);
        }
        false
    }
}

const TOO_MANY_PAGES: usize = 12;

/// On the ground, or beside the trunk or pillar that is in the middle of the cell.
pub fn stands(game: &Game, at: Vec2) -> bool {
    let tile = game.floor.tile_at(at);
    tile.walks() || tile.round().is_some_and(|round| at.distance(Floor::middle(Floor::cell(at))) > round)
}

/// What is always true, whatever was done.
pub fn check(game: &Game, what: &str) {
    for (id, body, _) in game.bodies() {
        assert!(body.at.is_finite() && body.pace.is_finite() && body.life.is_finite() && body.breath.is_finite() && body.spirit.is_finite(), "{what}: delver {id} is {body:?}");
        assert!(stands(game, body.at), "{what}: delver {id} stands in {:?} at {}", game.floor.tile_at(body.at), body.at);
        assert!(body.life <= body.max_life + 0.01 && body.spirit <= body.max_spirit + 0.01, "{what}: more life than there is");
    }
    for save in std::iter::once(&game.save).chain(game.others.iter().map(|o| &o.save)) {
        for id in save.hands.iter().chain(&save.off).chain(&save.worn).chain(&save.charms).flatten() {
            assert!(save.thing(*id).is_some(), "{what}: {id} is worn, and not there");
        }
        for (n, t) in save.pack.iter().enumerate() {
            assert!(save.pack[..n].iter().all(|o| o.id != t.id), "{what}: two things are number {}", t.id);
        }
        for (n, c) in save.charms.iter().enumerate().filter(|(_, c)| c.is_some()) {
            let kind = |c: &Option<u32>| c.and_then(|id| save.thing(id)).map(|t| t.what);
            assert!(save.charms[..n].iter().all(|o| kind(o) != kind(c)), "{what}: two of the same charm are on");
        }
        for u in Use::ALL {
            assert!(save.count(u) <= u.facts().3, "{what}: {} of {u:?}", save.count(u));
        }
        assert!(save.is_whole() && (0.0..=1.0).contains(&save.oil), "{what}: oil {}", save.oil);
    }
    for foe in &game.foes {
        assert!(foe.at.is_finite() && foe.life.is_finite() && foe.yaw.is_finite(), "{what}: {:?} is at {}", foe.kind, foe.at);
        assert!(!foe.solid() || stands(game, foe.at) || game.floor.tile_at(foe.at) == Tile::Deep, "{what}: {:?} is in {:?} in {:?}", foe.kind, game.floor.tile_at(foe.at), foe.state);
    }
    assert!(game.pages.len() < TOO_MANY_PAGES, "{what}: {} pages", game.pages.len());
}
