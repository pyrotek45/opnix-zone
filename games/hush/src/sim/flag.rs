//! A place on the map somebody has marked, to find the way to it. Everyone has one, and
//! everyone sees them all.

use super::{
    far::Want,
    game::{Game, Snd},
    map::Floor,
    menu::MenuInput,
};
use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};

/// Metres from it at which one has got there, and it is taken away.
const THERE: f32 = 2.2;
/// How far the hand on the map goes at once, and how near something it stops at it: in cells.
const STRIDE: i32 = 2;
const CLOSE: f32 = 1.6;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flag {
    pub by: u8,
    pub at: Vec2,
}

impl Game {
    /// Where the delver in hand has put theirs.
    pub fn flag(&self) -> Option<Vec2> {
        self.flags.iter().find(|f| f.by == self.me).map(|f| f.at)
    }

    /// Puts it somewhere, or takes it away.
    pub fn set_flag(&mut self, at: Option<Vec2>) {
        if self.away {
            self.wants.push(Want::Flag(at));
        }
        let at = at.filter(|at| at.is_finite() && self.floor.index(Floor::cell(*at)).is_some());
        self.flags.retain(|f| f.by != self.me);
        self.flags.extend(at.map(|at| Flag { by: self.me, at }));
    }

    /// Whoever has got to theirs has no more need of it. For those played on this machine.
    pub(super) fn flag_step(&mut self) {
        if self.flag().is_some_and(|at| at.distance(self.body.at) < THERE) {
            self.set_flag(None);
            self.sound(Snd::Accept);
        }
    }

    fn is_known(&self, c: IVec2) -> bool {
        self.floor.index(c).is_some_and(|i| self.seen.get(i).copied().unwrap_or(false))
    }

    fn place_of(&self, i: usize) -> IVec2 {
        IVec2::new(i as i32 % self.floor.w, i as i32 / self.floor.w)
    }

    /// Where on the map the hand is, as the number of a cell: on oneself, to begin with.
    pub(super) fn map_place(&self, at: usize) -> usize {
        if at == 0 { self.floor.index(Floor::cell(self.body.at)).unwrap_or(0) } else { at.min(self.floor.tiles.len().saturating_sub(1)) }
    }

    /// Goes about the map, and marks a place on it. True if that was all there was to it.
    pub(super) fn map_step(&mut self, at: usize, input: &MenuInput) -> bool {
        let mut to = at;
        if let Some(way) = input.step {
            to = self.map_goes(at, IVec2::new(way.0, way.1));
        }
        if let Some(point) = input.point.filter(|p| self.is_known(self.place_of(*p))) {
            to = point;
        }
        if to != at && input.step.is_some() {
            self.sound(Snd::Move);
        }
        if let Some(open) = self.pages.last_mut() {
            open.at = to;
        }
        if input.accept || input.click {
            let place = Floor::middle(self.place_of(to));
            let there = self.flag().is_some_and(|f| f.distance(place) < CLOSE * super::map::CELL);
            self.set_flag((!there).then_some(place));
            self.sound(if there { Snd::Back } else { Snd::Accept });
            return true;
        }
        input.step.is_some()
    }

    /// The next place that way that has been seen; and if there is something close by, that.
    fn map_goes(&self, at: usize, way: IVec2) -> usize {
        let from = self.place_of(at);
        // What lies straight that way first, then what lies a little to the side of it.
        let far = self.floor.w.max(self.floor.h);
        let Some(to) = (STRIDE..far).chain(1..STRIDE).flat_map(|n| (0..=n / 2).flat_map(move |s| [from + way * n + way.perp() * s, from + way * n - way.perp() * s])).find(|c| self.is_known(*c) && self.floor.tile(*c).walks()) else { return at };
        let things = self.floor.props.iter().filter(|p| !p.used && p.prop.is_on_the_map()).map(|p| Floor::cell(p.at));
        let to = things.filter(|c| *c != from && self.is_known(*c) && (*c - from).dot(way) > 0 && (*c - to).as_vec2().length() < CLOSE).min_by_key(|c| (*c - to).length_squared()).unwrap_or(to);
        self.floor.index(to).unwrap_or(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{menu::{Page, Tab}, save::Save};

    fn on_the_map() -> Game {
        let mut g = Game::new(Save::new("ONE", 0, 0, 5));
        g.pages.clear();
        g.enter(1);
        g.seen.fill(true);
        g.open(Page::Book(Tab::Map));
        g
    }

    #[test]
    fn a_place_is_marked_and_found() {
        let mut g = on_the_map();
        g.menu_step(&MenuInput { accept: true, ..MenuInput::default() });
        assert!(g.flag().is_none(), "first one goes to the map");
        for way in [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 0), (1, 0), (0, 1), (0, 1)] {
            g.menu_step(&MenuInput { step: Some(way), ..MenuInput::default() });
        }
        g.menu_step(&MenuInput { accept: true, ..MenuInput::default() });
        let at = g.flag().expect("a mark");
        assert!(at.distance(g.body.at) > super::super::map::CELL);
        g.menu_step(&MenuInput { accept: true, ..MenuInput::default() });
        assert!(g.flag().is_none(), "and again takes it away");
        g.set_flag(Some(at));
        g.body.at = at;
        g.flag_step();
        assert!(g.flag().is_none(), "got there");
    }

    #[test]
    fn it_is_marked_with_the_mouse_too() {
        let mut g = on_the_map();
        let to = g.floor.index(Floor::cell(g.floor.props[0].at)).expect("in it");
        g.menu_step(&MenuInput { point: Some(to), click: true, ..MenuInput::default() });
        assert!(g.flag().is_some());
        g.menu_step(&MenuInput { back: true, ..MenuInput::default() });
        g.menu_step(&MenuInput { back: true, ..MenuInput::default() });
        assert!(g.pages.is_empty());
    }

    #[test]
    fn a_mark_from_nowhere_is_no_mark() {
        let mut g = on_the_map();
        for at in [Vec2::NAN, Vec2::splat(-50.0), Vec2::splat(1e9)] {
            g.set_flag(Some(at));
            assert!(g.flag().is_none());
        }
    }
}
