//! The wheel of what one has. A tap on the button that changes weapons only brings the next one. Held, it shows
//! the guns and blades worn and the best out of the bag, and the button for things what can be eaten, used and
//! thrown. Stick and mouse point, and letting go takes what is pointed at.

use super::{icons::Icons, options::{Do, name_buttons}, pages::{merit, rare_ink}, ui::short};
use crate::{
    data::stuff::Stuff,
    sim::{Game, bag::Item, body::Hand, deeds::Slot},
};
use bevy::math::Vec2;
use oz_engine::canvas::{self, AMBER, BLACK, Canvas, DIM, LINE, PALE, SHADE, fade};
use std::f32::consts::TAU;

/// Seconds a button is down before it is held and no longer a tap.
pub const HELD: f32 = 0.2;
/// How far the walking stick has to go from where it was before it points, and how far out it has to be.
const STIRS: f32 = 0.4;
/// While somebody who is alone chooses, the world goes on at a part of its pace, and for a moment after: seconds, share.
pub const PACE: (f32, f32) = (0.08, 0.3);
/// The most there is on it at once.
const MOST: usize = 8;
/// How far from the middle one has to point.
const FROM: f32 = 0.35;
/// Half the way across the wheel, and up it.
const WIDE: f32 = 150.0;
const HIGH: f32 = 88.0;
/// How dark it is behind the wheel.
const STEPS_BACK: f32 = 0.6;
const CELL: (i32, i32) = (74, 40);

/// One thing on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry { Arm(Slot, Item), Thing(Stuff) }

/// What became of a button that went down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press { Waits, Tapped, Held }

/// Whether a button that has been down for so many seconds was tapped or is held.
pub fn press(down: bool, seconds: f32) -> Press {
    if !down { Press::Tapped } else if seconds >= HELD { Press::Held } else { Press::Waits }
}

/// The wheel while it is open.
pub struct Quick {
    /// The button that brought it, and goes on by one.
    pub by: Do,
    /// Which way is pointed, and how far.
    pub at: Vec2,
    pub all: Vec<Entry>,
    /// What was in hand before the button was pressed.
    pub had: (Hand, Stuff),
    /// Where the walking stick was when it opened. Whoever was walking goes on, and points at nothing, until it moves.
    pub walked: Option<Vec2>,
}

impl Quick {
    pub fn new(g: &Game, by: Do, had: (Hand, Stuff)) -> Self {
        let mut q = Self { by, at: Vec2::ZERO, all: Vec::new(), had, walked: None };
        q.fill(g);
        q
    }
    /// What there is just now: what is worn first, then the best of the bag.
    pub fn fill(&mut self, g: &Game) {
        if self.by == Do::ItemNext {
            self.all = Stuff::ALL.into_iter().filter(|s| s.handy() && g.hero.life.bag.has(*s) > 0).take(MOST).map(Entry::Thing).collect();
            return;
        }
        let mut all: Vec<Entry> = [Slot::Gun(0), Slot::Gun(1), Slot::Blade].into_iter().filter_map(|s| Some(Entry::Arm(s, *g.worn(s)?))).collect();
        let mut bag: Vec<(usize, Item)> = g.hero.life.bag.items.iter().copied().enumerate().filter(|(_, i)| matches!(i, Item::Gun { .. } | Item::Blade { .. }) && !g.hero.life.bag.is_junk(i)).collect();
        bag.sort_by(|a, b| merit(&b.1).total_cmp(&merit(&a.1)));
        // Neither all guns nor all blades, whichever counts for more.
        let blades = bag.iter().filter(|b| matches!(b.1, Item::Blade { .. })).take(2).count();
        let guns = MOST - all.len() - blades;
        let (mut g_left, mut b_left) = (guns, blades);
        bag.retain(|(_, i)| { let left = if matches!(i, Item::Gun { .. }) { &mut g_left } else { &mut b_left }; let stays = *left > 0; *left = left.saturating_sub(1); stays });
        all.extend(bag.into_iter().map(|(n, i)| Entry::Arm(Slot::Bag(n), i)));
        self.all = all;
    }
    /// Which one is pointed at.
    pub fn on(&self) -> Option<usize> {
        let n = self.all.len();
        (n > 0 && self.at.length() > FROM).then(|| (self.at.x.atan2(self.at.y) / TAU * n as f32).round().rem_euclid(n as f32) as usize % n)
    }
    /// Points at what is in hand now.
    pub fn starts(&mut self, g: &Game) {
        let at = self.all.iter().position(|e| match e { Entry::Arm(Slot::Gun(n), _) => g.hero.life.hand == Hand::Gun(*n), Entry::Arm(Slot::Blade, _) => g.hero.life.hand == Hand::Blade, Entry::Thing(s) => g.hero.life.item == *s, Entry::Arm(..) => false });
        if let Some(n) = at { self.points_at(n) }
    }
    /// The walking stick points as well, once it has moved from where it was. Whether the legs have to wait for it.
    pub fn stick(&mut self, left: Vec2) -> bool {
        if self.walked.is_some_and(|w| w.distance(left) > STIRS) { self.walked = None }
        if self.walked.is_none() && left.length() > STIRS { self.at = left.clamp_length_max(1.0) }
        self.walked.is_none()
    }
    /// The next one round.
    pub fn turn(&mut self, by: i32) {
        let n = self.all.len() as i32;
        if n == 0 { return }
        self.points_at(self.on().map_or(0, |o| (o as i32 + by).rem_euclid(n)) as usize);
    }
    fn points_at(&mut self, to: usize) {
        let n = self.all.len();
        let a = to as f32 / n as f32 * TAU;
        self.at = Vec2::new(a.sin(), a.cos());
    }
    /// What is pointed at, taken. Whether there was something.
    pub fn take(&self, g: &mut Game) -> bool {
        match self.on().map(|n| self.all[n]) {
            Some(Entry::Arm(s, i)) => match self.find(g, s, &i) { Some(s) => g.take_in_hand(s), None => false },
            Some(Entry::Thing(s)) => { g.hero.life.item = s; true }
            None => false,
        }
    }
    /// What is pointed at, thrown down.
    pub fn drop(&mut self, g: &mut Game) -> bool {
        let did = match self.on().map(|n| self.all[n]) {
            Some(Entry::Arm(s, i)) => self.find(g, s, &i).is_some_and(|s| g.throw_down(s)),
            Some(Entry::Thing(s)) => { let had = g.hero.life.bag.has(s); g.toss_heap(s, 1); had > 0 }
            None => false,
        };
        self.fill(g);
        did
    }
    /// Where it is by now: the bag may have changed meanwhile.
    fn find(&self, g: &Game, s: Slot, i: &Item) -> Option<Slot> {
        if g.worn(s) == Some(i) { return Some(s) }
        g.hero.life.bag.items.iter().position(|o| o == i).map(Slot::Bag)
    }

    pub fn draw(&self, c: &mut Canvas, icons: &mut Icons, g: &Game, (mx, my): (i32, i32), o: &super::options::Options, d: &oz_input::hands::Devices) {
        // All else steps back while one chooses.
        c.rect(0, 0, c.w, c.h, fade(BLACK, STEPS_BACK));
        let (n, on) = (self.all.len(), self.on());
        for (k, e) in self.all.iter().enumerate() {
            let a = k as f32 / n as f32 * TAU;
            let (x, y) = (mx + (a.sin() * WIDE) as i32 - CELL.0 / 2, my - (a.cos() * HIGH) as i32 - CELL.1 / 2);
            let on = on == Some(k);
            let held = match e { Entry::Arm(Slot::Gun(n), _) => self.had.0 == Hand::Gun(*n), Entry::Arm(Slot::Blade, _) => self.had.0 == Hand::Blade, Entry::Thing(s) => self.had.1 == *s, Entry::Arm(..) => false };
            c.plate(x, y, CELL.0, CELL.1, if on { [88, 62, 30, 245] } else { SHADE }, if on { AMBER } else if held { PALE } else { LINE });
            match e {
                Entry::Arm(s, i) => {
                    icons.item(c, i, [x + 4, y + 4, CELL.0 - 8, CELL.1 - 12], 1.0);
                    c.rect(x, y + CELL.1 - 2, CELL.0, 2, rare_ink(i.rare()));
                    c.text(x + 3, y + 3, 1, PALE, &i.level().to_string());
                    // Which are on one's back, and which come out of the bag.
                    if !matches!(s, Slot::Bag(_)) { c.right(x + CELL.0 - 3, y + 3, 1, DIM, "WORN") }
                }
                Entry::Thing(s) => {
                    icons.stuff(c, *s, [x + 18, y + 4, 38, CELL.1 - 12], 1.0);
                    c.right(x + CELL.0 - 4, y + CELL.1 - 11, 1, PALE, &g.hero.life.bag.has(*s).to_string());
                }
            }
        }
        let (title, ink) = match on.map(|n| self.all[n]) {
            Some(Entry::Arm(_, i)) => (i.name(), rare_ink(i.rare())),
            Some(Entry::Thing(s)) => (s.name().to_string(), PALE),
            None if n == 0 => ("NOTHING TO CHOOSE FROM".into(), DIM),
            None => ("POINT AT ONE".into(), DIM),
        };
        let title = short(&title, 34);
        let wide = canvas::width(&title) + 14;
        c.rect(mx - wide / 2, my - 7, wide, 15, fade(BLACK, 0.7));
        c.centred(mx, my - 3, 1, ink, &title);
        let hint = name_buttons(&format!("LET GO OF {{{}}} TO TAKE   {{throw}} THROW DOWN   {{dodge}} BACK", oz_input::hands::Action::id(self.by)), o, d);
        let wide = canvas::width(&hint) + 10;
        let y = my + HIGH as i32 + CELL.1 / 2 + 6;
        c.rect(mx - wide / 2, y, wide, 13, fade(BLACK, 0.6));
        c.centred(mx, y + 3, 1, PALE, &hint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{data::stuff::Rare, sim::{body::Life, loot::thing}};
    use oz_core::rng::Rng;

    fn armed() -> Game {
        let mut g = Game::new(5, Life::new("TEST"));
        let mut rng = Rng::new(3);
        for n in 0..9 { g.hero.life.bag.items.push(thing(&mut rng, 4 + n, 1.0, Rare::Good, Some(u8::from(n % 3 == 2)))) }
        g
    }

    #[test]
    fn what_is_pointed_at_is_in_hand_and_nothing_is_lost() {
        let mut g = armed();
        let had = (g.hero.life.hand, g.hero.life.item);
        for n in 0..MOST {
            let mut q = Quick::new(&g, Do::Swap, had);
            assert_eq!(q.all.len(), MOST);
            let many = g.hero.life.bag.items.len() + g.hero.life.guns.iter().flatten().count();
            for _ in 0..=n { q.turn(1) }
            let Entry::Arm(_, want) = q.all[q.on().unwrap()] else { panic!() };
            assert!(q.take(&mut g));
            let now = match g.hero.life.hand { Hand::Gun(h) => g.hero.life.guns[usize::from(h)], Hand::Blade => Some(g.hero.life.blade) };
            assert_eq!(now, Some(want));
            assert_eq!(many, g.hero.life.bag.items.len() + g.hero.life.guns.iter().flatten().count());
        }
    }

    #[test]
    fn a_tap_is_no_hold() {
        assert_eq!(press(false, 0.0), Press::Tapped);
        assert_eq!(press(false, HELD * 0.9), Press::Tapped);
        assert_eq!(press(true, HELD * 0.9), Press::Waits);
        assert_eq!(press(true, HELD), Press::Held);
    }

    /// Whoever runs forward and holds the button has not pointed at what is on top.
    #[test]
    fn the_stick_that_walks_points_once_it_moves() {
        let g = armed();
        let mut q = Quick::new(&g, Do::Swap, (g.hero.life.hand, g.hero.life.item));
        q.turn(1);
        q.turn(1);
        q.walked = Some(Vec2::Y);
        let was = q.on();
        assert!(!q.stick(Vec2::Y));
        assert_eq!(q.on(), was);
        assert!(q.stick(Vec2::X));
        assert_eq!(q.on(), Some(MOST / 4));
        // Let go of, it stays where it pointed.
        assert!(q.stick(Vec2::ZERO));
        assert_eq!(q.on(), Some(MOST / 4));
    }

    #[test]
    fn one_can_throw_down_all_but_the_blade() {
        let mut g = armed();
        let mut q = Quick::new(&g, Do::Swap, (g.hero.life.hand, g.hero.life.item));
        for _ in 0..40 {
            let Some(n) = q.all.iter().position(|e| !matches!(e, Entry::Arm(Slot::Blade, _))) else { break };
            let a = n as f32 / q.all.len() as f32 * TAU;
            q.at = Vec2::new(a.sin(), a.cos());
            assert!(q.drop(&mut g));
        }
        assert_eq!((q.all.len(), g.hero.life.hand), (1, Hand::Blade));
        q.at = Vec2::Y;
        assert!(!q.drop(&mut g));
    }
}
