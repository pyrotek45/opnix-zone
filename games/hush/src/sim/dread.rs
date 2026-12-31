//! The way down to a guardian. Every floor of a region is one step nearer to it, and it knows: it
//! sends some of its own after those who come, more often the nearer they are; and before the way
//! on is open they have to stand their ground there, against wave after wave, with one of the old
//! ones at the end. On its own floor that is before the door of its hall.
//!
//! The fights come to the delvers. Nobody has to walk about looking for one.

use super::{
    game::{Fx, Game, Loot, Snd},
    map::{Floor, Prop, Tile},
};
use crate::data::{foes::Able, heralds::{self, Herald}, regions::{self, REGIONS}};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Metres from the stair, or from the door of a hall, at which they come.
const NEAR_IT: f32 = 9.0;
/// Seconds until the first are sent, and between those and the next, on each of the three floors.
const FIRST_HUNT: [f32; 3] = [38.0, 30.0, 24.0];
const NEXT_HUNT: [f32; 3] = [75.0, 60.0, 50.0];
/// How many times they are sent on each.
const HUNTS: [u8; 3] = [1, 2, 2];
/// How many hunt together at the top, floors down for one more, and how many more a friend brings.
const PACK: f32 = 2.0;
const PACK_DEEPER: f32 = 9.0;
const PACK_A_FRIEND: f32 = 1.0;
/// Waves at the stair, twice, and at the door of the hall.
const WAVES: [u8; 3] = [2, 2, 3];
/// How many in the first wave at the top; and how many more for each wave, so many floors down,
/// and a friend; and the most there ever are.
const WAVE: f32 = 2.0;
/// The same on the very first floor of all.
const FIRST_WAVE: f32 = 1.0;
const WAVE_LATER: f32 = 1.0;
const WAVE_DEEPER: f32 = 6.0;
const WAVE_A_FRIEND: f32 = 1.5;
const WAVE_MOST: usize = 12;
/// Seconds between one wave and the next, and from the first word to the first of them.
const BREATHER: f32 = 2.6;
/// Seconds between one of them and the next.
const ONE_BY_ONE: f32 = 0.45;
/// Seconds after which whoever is left of a wave is fetched to where the fight is.
const FETCHED_AFTER: f32 = 35.0;
/// How often a place for one of them is looked for.
const TRIES: u32 = 24;
/// How many steps away they come from.
const COMES_FROM: (u16, u16) = (4, 11);
const HUNTS_FROM: (u16, u16) = (8, 18);
/// What it is worth to have stood: a share of a level, gold, and the share of life that comes back.
const LESSON: f32 = 0.10;
const GOLD: f32 = 26.0;
const GOLD_A_LEVEL: f32 = 11.0;
const HEALS: f32 = 0.45;
/// And the share of it that comes back before it begins, and after each wave.
const BREATH: f32 = 0.35;
const CATCH_IT: f32 = 0.15;

/// How the way on is held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stand {
    /// Nobody has come to it yet.
    #[default]
    Waits,
    /// They are coming: which wave of how many, and how many are left of it.
    On { wave: u8, waves: u8, left: u16 },
    Won,
}

/// How near its guardian this floor is, and what comes of that.
#[derive(Clone, Debug, Default)]
pub struct Dread {
    pub stand: Stand,
    hunts: u8,
    /// Seconds until the next are sent, or the next wave; and since the last came.
    wait: f32,
    since: f32,
    coming: u16,
    /// Old ones still to come in this wave.
    greats: u16,
    /// Those who came to the stand.
    who: Vec<u32>,
}

impl Game {
    /// Which of the three floors down to a guardian this is, and whose they are. None where nobody
    /// has heard of anybody: in the town, in the barn, on a vigil.
    pub fn nearness(&self) -> Option<(usize, &'static Herald)> {
        let floor = self.floor.number;
        if floor == 0 || floor == super::world::BARN || self.vigil.is_some() {
            return None;
        }
        let step = if self.floor.hall.is_some() { 2 } else { usize::from(regions::nth(floor)).min(1) };
        heralds::herald(REGIONS[self.floor.region].lord).map(|h| (step, h))
    }

    /// Whether they are standing their ground just now.
    pub fn stands(&self) -> bool {
        matches!(self.dread.stand, Stand::On { .. })
    }

    /// The way on: the stair, or the door of the hall.
    pub(super) fn way_on(&self) -> Option<Vec2> {
        match self.floor.hall {
            Some((_, gate)) if self.is_guarded() => Some(Floor::middle(gate)),
            _ => self.floor.find(|p| p == Prop::Down).map(|i| self.floor.props[i].at),
        }
    }

    /// Whether the way on is not to be had yet.
    pub(super) fn is_barred(&self) -> bool {
        self.nearness().is_some() && self.dread.stand != Stand::Won && self.floor.hall.is_none()
    }

    pub(super) fn dread_begins(&mut self) {
        self.dread = Dread { wait: self.nearness().map_or(0.0, |(step, _)| FIRST_HUNT[step]), ..Dread::default() };
    }

    pub(super) fn dread_step(&mut self, dt: f32) {
        if self.away || self.dying.is_some() || self.lord.is_some() {
            return;
        }
        let Some((step, herald)) = self.nearness() else { return };
        match self.dread.stand {
            Stand::Waits => {
                if self.somebody_at_it() {
                    self.stand_begins(step, herald);
                } else {
                    self.hunt_step(step, herald, dt);
                }
            }
            Stand::On { .. } => self.stand_step(step, herald, dt),
            Stand::Won => {}
        }
    }

    fn somebody_at_it(&self) -> bool {
        let Some(to) = self.way_on() else { return false };
        // Nobody sees into a door: before it is where one has to be.
        let before = self.floor.hall.map_or(to, |(middle, gate)| {
            let out = gate - Floor::cell(middle);
            Floor::middle(gate + if out.x.abs() > out.y.abs() { glam::IVec2::new(out.x.signum(), 0) } else { glam::IVec2::new(0, out.y.signum()) })
        });
        self.bodies().any(|(_, b, up)| up && b.at.distance(to) < NEAR_IT && self.floor.sees(b.at, before))
    }

    fn hunt_step(&mut self, step: usize, herald: &Herald, dt: f32) {
        if self.dread.hunts >= HUNTS[step] || self.strange().is_some() {
            return;
        }
        // Not on top of a fight, and not to somebody who has just come down the stair.
        let busy = self.foes.iter().any(|f| f.awake() && f.alive() && !f.tame && f.at.distance(self.body.at) < 16.0);
        let gone = self.bodies().any(|(_, b, _)| b.at.distance(self.floor.start) > 9.0);
        if busy || !gone || self.paused() && self.alone() {
            return;
        }
        self.dread.wait -= dt;
        if self.dread.wait > 0.0 {
            return;
        }
        self.dread.hunts += 1;
        self.dread.wait = NEXT_HUNT[step];
        let many = (PACK + step as f32 * 0.5 + f32::from(self.depth()) / PACK_DEEPER + self.others.len() as f32 * PACK_A_FRIEND) as usize;
        // (On the very first floor it is one: it knows no better yet.)
        for _ in 0..if self.depth() > 1 { many } else { 1 + self.others.len() } {
            self.comes(HUNTS_FROM);
        }
        // The last of them is led by somebody, the nearer it is.
        if self.dread.hunts == HUNTS[step] && step > 0 {
            self.is_led();
        }
        if self.dread.hunts == 1 {
            self.banner("", herald.hunts[step]);
        } else {
            self.banner("", "THEY HAVE FOUND YOU AGAIN.");
        }
        self.sound(Snd::Knell);
        self.fx.push(Fx::Shake(0.35));
        self.fx.push(Fx::Rumble(0.5, 0.3, 0.5));
    }

    /// One of those who live here comes for somebody. Where from, in steps from them.
    fn comes(&mut self, (near, far): (u16, u16)) -> Option<u32> {
        let up: Vec<u8> = self.bodies().filter(|(_, _, up)| *up).map(|(id, ..)| id).collect();
        let whom = self.rng.pick(&up).copied()?;
        // Nobody comes out of the hall itself.
        let hall = self.floor.hall.map(|(middle, gate)| (middle, (Floor::middle(gate) - middle).abs().max_element()));
        let outside = |at: &Vec2| hall.is_none_or(|(middle, half)| (*at - middle).abs().max_element() > half);
        let at = (0..TRIES).find_map(|n| self.with(whom, |g| if n < TRIES / 2 { g.some_way_off(near, far) } else { g.some_way_off(2, 30) }).filter(outside))?;
        let kind = self.local();
        let id = self.with(whom, |g| g.send(kind, at));
        self.fx.push(Fx::Wave { at, radius: 1.2, element: crate::data::arms::Element::None });
        Some(id)
    }

    /// The one that came last is one of the old ones.
    fn is_led(&mut self) {
        if let Some(f) = self.foes.last_mut().filter(|f| !f.great && !f.kind.can(Able::Bursts) && !f.kind.can(Able::Splits)) {
            f.make_great();
        }
    }

    fn stand_begins(&mut self, step: usize, herald: &Herald) {
        let hall = self.floor.hall;
        let waves = WAVES[step];
        self.dread = Dread { stand: Stand::On { wave: 0, waves, left: 0 }, wait: BREATHER, ..Dread::default() };
        if let Some((_, gate)) = hall && matches!(self.floor.tile(gate), Tile::Door | Tile::Open) {
            self.floor.set(gate, Tile::Gate);
            self.fx.push(Fx::Changed);
            self.sound_at(Snd::Gate, Floor::middle(gate));
        }
        self.everyone(|g| if g.down.is_none() { g.heal(BREATH) });
        let title = ["THE FIRST STAND", "THE SECOND STAND", "THE LAST STAND"][step];
        self.banner(title, herald.stands[step]);
        self.sound(Snd::LordWake);
        self.sound(Snd::Knell);
        self.fx.push(Fx::Shake(0.7));
        self.fx.push(Fx::Rumble(0.8, 0.6, 0.6));
        self.light_the_bowls();
    }

    /// Whatever bowls there are about the stair take fire.
    fn light_the_bowls(&mut self) {
        if self.floor.hall.is_some() {
            return;
        }
        for i in 0..self.floor.props.len() {
            let p = self.floor.props[i];
            if p.prop == Prop::Brazier && !p.used {
                self.floor.props[i].used = true;
                self.sound_at(Snd::Fire, p.at);
                self.fx.push(Fx::Chips { at: p.at, high: 1.5, element: crate::data::arms::Element::Fire, many: 12, from: Vec2::ZERO });
            }
        }
    }

    fn stand_step(&mut self, step: usize, herald: &Herald, dt: f32) {
        let Stand::On { mut wave, waves, .. } = self.dread.stand else { return };
        self.dread.who.retain(|id| self.foes.iter().any(|f| f.id == *id && f.alive() && !f.tame));
        self.dread.wait -= dt;
        self.dread.since += dt;
        let standing = self.dread.who.len();
        if self.dread.coming > 0 {
            if self.dread.wait <= 0.0 {
                self.dread.wait = ONE_BY_ONE;
                self.dread.coming -= 1;
                if let Some(id) = self.comes(COMES_FROM) {
                    self.dread.who.push(id);
                    if self.dread.coming < self.dread.greats {
                        self.is_led();
                    }
                }
            }
        } else if standing == 0 && self.dread.wait <= 0.0 {
            if wave == waves {
                return self.stand_is_won(step, herald);
            }
            wave += 1;
            let depth = f32::from(self.depth());
            let many = if depth > 1.0 { WAVE } else { FIRST_WAVE } + WAVE_LATER * f32::from(wave - 1) + depth / WAVE_DEEPER + WAVE_A_FRIEND * self.others.len() as f32;
            self.dread.coming = (many as usize).min(WAVE_MOST) as u16;
            // (On the very first floor nobody leads them yet.)
            self.dread.greats = if wave == waves && depth > 1.0 { 1 + (self.others.len() / 2) as u16 + u16::from(step == 2 && depth > 8.0) } else { 0 };
            (self.dread.wait, self.dread.since) = (0.0, 0.0);
            self.sound(Snd::Bell);
            self.fx.push(Fx::Shake(0.25));
            if wave > 1 {
                self.everyone(|g| if g.down.is_none() { g.heal(CATCH_IT) });
                self.banner("", if wave == waves { "THE LAST OF THEM, AND WHOEVER LEADS THEM." } else { "MORE OF THEM." });
            }
        } else if standing > 0 {
            // Nobody has to go and look for the last one.
            let late = self.dread.since > FETCHED_AFTER;
            if late {
                self.dread.since = 0.0;
            }
            for id in self.dread.who.clone() {
                let Some(i) = self.foes.iter().position(|f| f.id == id) else { continue };
                let lost = late && self.bodies().all(|(_, b, _)| b.at.distance(self.foes[i].at) > 12.0);
                if lost && let Some(at) = self.some_way_off(3, 7) {
                    self.foes[i].at = at;
                }
                if !self.foes[i].awake() {
                    self.foes[i].wake();
                }
            }
        } else if self.dread.wait <= -1.0 {
            self.dread.wait = BREATHER;
        }
        self.dread.stand = Stand::On { wave, waves, left: self.dread.coming + self.dread.who.len() as u16 };
    }

    fn stand_is_won(&mut self, step: usize, herald: &Herald) {
        self.dread.stand = Stand::Won;
        self.dread.who.clear();
        if let Some((_, gate)) = self.floor.hall && self.floor.tile(gate) == Tile::Gate {
            self.floor.set(gate, Tile::Door);
            self.sound_at(Snd::Gate, Floor::middle(gate));
            self.fx.push(Fx::Changed);
        }
        let level = self.level();
        self.everyone(|g| {
            g.flow_from = glam::IVec2::MIN;
            if g.down.is_some() {
                g.get_up(HEALS);
            }
            g.heal(HEALS);
            g.body.spirit = g.body.max_spirit;
            g.body.art = 1.0;
        });
        let at = self.body.at + self.body.ahead() * 1.2;
        let at = if self.floor.tile_at(at).walks() { at } else { self.body.at };
        self.drop_loot(at, Loot::Gold((GOLD + GOLD_A_LEVEL * level) as u32));
        self.drop_find(at, 3 + 2 * step as u32);
        self.teach(LESSON * super::save::needed_at(level));
        self.banner(if step == 2 { "THE DOOR IS OPEN" } else { "THE WAY DOWN IS OPEN" }, herald.yields[step]);
        self.sound(Snd::Secret);
        self.sound(Snd::Knell);
        self.fx.push(Fx::Shake(0.4));
        self.fx.push(Fx::Rumble(0.5, 0.5, 0.4));
        self.fx.push(Fx::Saved);
    }

    /// What to do about it, for the corner of the view.
    pub(super) fn dread_says(&self) -> Option<String> {
        let (step, _) = self.nearness()?;
        let place = if step == 2 { "ITS DOOR" } else { "THE STAIR" };
        match self.dread.stand {
            Stand::On { wave: 0, .. } => Some("STAND YOUR GROUND. THEY ARE COMING.".into()),
            Stand::On { wave, waves, left } => Some(format!("STAND YOUR GROUND. WAVE {wave} OF {waves}. {left} LEFT.")),
            Stand::Waits => Some(format!("FIGHT YOUR WAY TO {place}.")),
            Stand::Won if step == 2 && self.is_guarded() => Some("ITS DOOR IS OPEN. GO IN WHEN YOU ARE READY.".into()),
            Stand::Won => Some("THE WAY DOWN IS OPEN.".into()),
        }
    }

    /// Where that is: the lever first, if there is a gate before it.
    pub(super) fn dread_points(&self) -> Option<Vec2> {
        self.nearness()?;
        let lever = self.floor.find(|p| p == Prop::Lever).map(|i| self.floor.props[i]).filter(|p| !p.used && self.floor.tiles.contains(&Tile::Gate) && !self.stands());
        lever.map(|p| p.at).or_else(|| self.way_on())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{Input, save::Save};

    fn at_the_way_on(floor: u16) -> Game {
        let mut save = Save::new("ONE", 0, 0, 5);
        save.level = 5;
        save.mae_met = true;
        let mut g = Game::new(save);
        g.pages.clear();
        g.enter(floor);
        g.pages.clear();
        g.foes.retain(|f| f.kind.is_lord());
        let to = g.way_on().expect("a way on");
        let from = g.floor.distances(Floor::cell(g.floor.start), |t| t.walks() || matches!(t, Tile::Door | Tile::Gate));
        // A few steps before it, on the side one comes from.
        let mut at = to;
        for _ in 0..2 {
            at = g.floor.downhill(&from, at).unwrap_or(at);
        }
        g.body.at = at;
        g
    }

    /// Lets it go on, with everybody who comes falling at once.
    fn fight(g: &mut Game, secs: f32) -> usize {
        let mut fell = 0;
        for _ in 0..(secs * 60.0) as u32 {
            g.pages.clear();
            g.body.life = g.body.max_life;
            for f in g.foes.iter_mut().filter(|f| f.alive() && !f.kind.is_lord()) {
                fell += 1;
                f.state = crate::sim::foe::State::Dead { t: 0.0 };
            }
            g.step(&Input { yaw: g.body.yaw, ..Input::default() });
            if g.dread.stand == Stand::Won {
                break;
            }
        }
        fell
    }

    #[test]
    fn the_way_on_is_held_until_all_of_them_are_down() {
        for floor in [1, 2, 3, 9, 14] {
            let mut g = at_the_way_on(floor);
            g.step(&Input::default());
            assert!(g.stands(), "floor {floor}: {:?} {:?} at {:?}, {} pages, dying {:?}, {:?}", g.dread, g.way_on(), g.body.at, g.pages.len(), g.dying.is_some(), g.floor.start);
            let gate = g.floor.hall.map(|(_, gate)| gate);
            assert!(gate.is_none_or(|gate| g.floor.tile(gate) == Tile::Gate));
            assert!(gate.is_some() || g.is_barred());
            let fell = fight(&mut g, 60.0);
            assert_eq!(g.dread.stand, Stand::Won, "floor {floor}");
            assert!(fell >= 3 && !g.is_barred(), "floor {floor}: {fell}");
            assert!(gate.is_none_or(|gate| g.floor.tile(gate) == Tile::Door));
        }
    }

    #[test]
    fn they_are_hunted_more_the_nearer_they_come() {
        let mut sent = Vec::new();
        for floor in [1, 2] {
            let mut save = Save::new("ONE", 0, 0, 5);
            save.level = 5;
            let mut g = Game::new(save);
            g.pages.clear();
            g.enter(floor);
            g.foes.clear();
            // Somewhere that is neither the start nor the way on.
            let on = g.way_on().expect("a way on");
            g.body.at = (0..g.floor.tiles.len() as i32).map(|i| Floor::middle(glam::IVec2::new(i % g.floor.w, i / g.floor.w))).find(|c| g.floor.tile_at(*c).walks() && c.distance(on) > 20.0 && c.distance(g.floor.start) > 14.0).expect("room");
            sent.push(fight(&mut g, 150.0));
        }
        assert!(sent[0] >= 1 && sent[1] > sent[0], "{sent:?}");
    }

    #[test]
    fn nobody_is_hunted_in_the_town() {
        let mut g = Game::new(Save::new("ONE", 0, 0, 5));
        g.pages.clear();
        assert!(g.nearness().is_none());
        fight(&mut g, 5.0);
        assert_eq!(g.dread.stand, Stand::Waits);
    }
}
