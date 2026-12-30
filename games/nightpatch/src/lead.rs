//! Cables in the hand. Pressing a jack takes hold of the plug that is in it, or begins a new cable
//! if there is none. It stays in the hand, whatever else is clicked, until it lands in a jack, is
//! put back or is thrown away: nothing is ever lost by letting go in the wrong place.

use crate::{
    panel,
    session::Session,
    sound::{Fx, Sound},
    studio::{Cable, Id, Op},
};
use bevy::prelude::*;
use oz_rack::face::Spot;

/// An input: the thing it is on, and which of its inputs.
type Input = (Id, u8);

/// One cable or several, held by the plugs at one end.
#[derive(Clone, Debug)]
pub struct Lead {
    /// The jacks the other ends are in, and the color of each cable.
    pub ends: Vec<(Id, Spot, u8)>,
    /// The plugs in the hand go into inputs (else into outputs).
    into: bool,
    /// The cables that were taken out for this: none if it is a new one.
    out: Vec<(Input, Cable)>,
    /// All that were in the jack, and which of them is held: all, or one of them counted from 1.
    pub all: Vec<(Input, Cable)>,
    pub only: usize,
    /// The jack it was taken from.
    home: (Id, Spot),
    /// Has been away from there since.
    left: bool,
    /// When it was taken.
    since: f32,
}

/// A click that comes before this many seconds are over has not been dragged anywhere.
const CLICK: f32 = 0.12;

/// What became of it.
#[derive(Debug, PartialEq)]
pub enum Now {
    Held,
    Landed,
    Gone,
}

impl Lead {
    fn new(home: (Id, Spot), color: u8, since: f32) -> Self {
        Self { ends: vec![(home.0, home.1, color)], into: matches!(home.1, Spot::Out(_)), out: vec![], all: vec![], only: 0, home, left: false, since }
    }

    /// A press on a jack. `fresh`: a new cable, whatever is plugged in there.
    pub fn press(id: Id, spot: Spot, fresh: bool, color: u8, clock: f32, session: &mut Session, sound: &mut Sound) -> Option<Self> {
        let all: Vec<(Input, Cable)> = match spot {
            Spot::In(n) => session.studio.cables.get(&(id, n as u8)).map(|c| ((id, n as u8), *c)).into_iter().collect(),
            Spot::Out(n) if !fresh => session.studio.cables.iter().filter(|(_, c)| c.from == (id, n as u8)).map(|(to, c)| (*to, *c)).collect(),
            Spot::Out(_) => vec![],
            _ => return None,
        };
        if all.is_empty() {
            return Some(Self::new((id, spot), color, clock));
        }
        Self::pull(all, (id, spot), clock, session, sound)
    }

    /// Takes the plugs of these out of a jack they all share; their other ends stay where they are.
    pub fn pull(all: Vec<(Input, Cable)>, home: (Id, Spot), clock: f32, session: &mut Session, sound: &mut Sound) -> Option<Self> {
        let mut lead = Self { ends: vec![], into: matches!(home.1, Spot::In(_)), out: vec![], all, only: 0, home, left: false, since: clock };
        lead.lift(session, sound);
        (!lead.ends.is_empty()).then_some(lead)
    }

    fn lift(&mut self, session: &mut Session, sound: &mut Sound) {
        for (n, (to, c)) in self.all.iter().enumerate() {
            if (self.only == 0 || self.only == n + 1) && session.act(Op::Unplug { to: *to }, sound) {
                self.out.push((*to, *c));
                self.ends.push(if self.into { (c.from.0, Spot::Out(c.from.1 as usize), c.color) } else { (to.0, Spot::In(to.1 as usize), c.color) });
            }
        }
    }

    /// Of several that were in one jack: all of them, or the next one alone. The rest go back in.
    pub fn choose(&mut self, step: i32, session: &mut Session, sound: &mut Sound) {
        if self.all.len() < 2 {
            return;
        }
        self.only = (self.only as i32 + step).rem_euclid(self.all.len() as i32 + 1) as usize;
        self.restore(session, sound);
        self.ends.clear();
        self.lift(session, sound);
    }

    fn restore(&mut self, session: &mut Session, sound: &mut Sound) {
        for (to, c) in self.out.drain(..) {
            // (Unless somebody else has put another one there meanwhile.)
            if session.studio.cables.get(&to).is_none_or(|now| *now == c) {
                session.act(Op::Plug { from: c.from, to, color: c.color }, sound);
            }
        }
    }

    /// As if it had never been touched. A new one is let go of.
    pub fn put_back(&mut self, session: &mut Session, sound: &mut Sound) {
        self.restore(session, sound);
        self.ends.clear();
    }

    /// What puts everything back where it was, for undoing later.
    fn before(&self) -> Vec<Op> {
        self.out.iter().map(|(to, c)| Op::Plug { from: c.from, to: *to, color: c.color }).collect()
    }

    /// Leaves out what was taken out.
    pub fn throw(&mut self, session: &mut Session) {
        session.keep(self.before());
        (self.out, self.ends) = (vec![], vec![]);
    }

    /// Whether what is in the hand goes in there.
    pub fn fits(&self, spot: Spot) -> bool {
        matches!((spot, self.into), (Spot::In(_), true) | (Spot::Out(_), false))
    }

    fn land(&mut self, id: Id, spot: Spot, session: &mut Session, sound: &mut Sound) -> bool {
        let mut back = self.before();
        let mut any = false;
        for (far, end, color) in &self.ends {
            let (from, to) = match (*end, spot) {
                (Spot::Out(a), Spot::In(b)) => ((*far, a as u8), (id, b as u8)),
                (Spot::In(b), Spot::Out(a)) => ((id, a as u8), (*far, b as u8)),
                _ => continue,
            };
            let op = Op::Plug { from, to, color: *color };
            let undo = session.studio.undo(&op);
            if session.act(op, sound) {
                back.splice(0..0, undo);
                any = true;
            }
        }
        if any {
            session.keep(back);
            (self.out, self.all) = (vec![], vec![]);
        }
        any
    }

    /// A moment with it in the hand. `at`: the jack looked at; `down`, `up`: the button.
    pub fn hold(&mut self, at: Option<(Id, Spot)>, down: bool, up: bool, clock: f32, session: &mut Session, sound: &mut Sound) -> Now {
        let home = at == Some(self.home);
        self.left |= !home;
        if !(down || up && self.left && clock - self.since > CLICK) {
            return Now::Held;
        }
        match at {
            // Back where it came from: a click puts it there, and so does a drag that comes back.
            Some(_) if home => {
                self.put_back(session, sound);
                Now::Gone
            }
            Some((id, spot)) if self.fits(spot) && self.land(id, spot, session, sound) => Now::Landed,
            _ => Now::Held,
        }
    }

    /// The next color, for all of them.
    pub fn repaint(&mut self) {
        self.ends.iter_mut().for_each(|e| e.2 = (e.2 + 1) % panel::CABLES.len() as u8);
    }

    pub fn color(&self) -> u8 {
        self.ends.first().map_or(0, |e| e.2)
    }

    /// Another from the same jack as the one that has just landed.
    pub fn another(&self, clock: f32) -> Option<Self> {
        let (id, spot, color) = *self.ends.first()?;
        self.into.then(|| Self { left: true, ..Self::new((id, spot), color, clock) })
    }
}

/// What it sounds like.
pub fn heard(now: &Now, at: Vec3, sound: &mut Sound) {
    match now {
        Now::Landed => sound.fx(Fx::PlugIn, Some(at), 0.6),
        Now::Gone => sound.fx(Fx::PlugIn, Some(at), 0.35),
        Now::Held => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::starts;
    use std::collections::BTreeMap;

    struct Hand { s: Session, sound: Sound }

    impl Hand {
        fn new() -> Self {
            let (mut s, mut sound) = (Session::default(), Sound::open(256, true));
            s.enter(starts::night(), 0, &mut sound);
            Self { s, sound }
        }
        fn cables(&self) -> BTreeMap<Input, Cable> {
            self.s.studio.cables.iter().map(|(to, c)| (*to, *c)).collect()
        }
        fn press(&mut self, id: Id, spot: Spot, fresh: bool) -> Lead {
            Lead::press(id, spot, fresh, 0, 0.0, &mut self.s, &mut self.sound).unwrap()
        }
        fn hold(&mut self, l: &mut Lead, at: Option<(Id, Spot)>, down: bool, up: bool) -> Now {
            l.hold(at, down, up, 1.0, &mut self.s, &mut self.sound)
        }
        /// Some input with a cable in it, an input of another thing, and an output with two cables or more.
        fn jacks(&self) -> (Input, Input, (Id, u8)) {
            let all = self.cables();
            let many = all.values().map(|c| c.from).find(|f| all.values().filter(|c| c.from == *f).count() > 1).unwrap();
            let a = *all.iter().find(|c| c.1.from != many).unwrap().0;
            let b = *all.keys().find(|k| k.0 != a.0).unwrap();
            (a, b, many)
        }
    }

    fn spot_in(i: Input) -> (Id, Spot) { (i.0, Spot::In(i.1 as usize)) }

    #[test]
    fn a_plug_stays_in_the_hand_until_it_lands() {
        let mut h = Hand::new();
        let was = h.cables();
        let (a, b, _) = h.jacks();
        let home = spot_in(a);
        let mut l = h.press(home.0, home.1, false);
        assert!(!h.cables().contains_key(&a), "it is out");
        // Letting go of the button where it was pressed, or over nothing, or clicking on a wall.
        assert_eq!(h.hold(&mut l, Some(home), false, true), Now::Held);
        for (down, up) in [(false, true), (true, false)] {
            assert_eq!(h.hold(&mut l, None, down, up), Now::Held);
        }
        let to = spot_in(b);
        assert_eq!(h.hold(&mut l, Some(to), true, false), Now::Landed);
        assert_eq!(h.cables()[&b].from, was[&a].from);
        // One step takes all of it back, the cable that made way too.
        assert!(h.s.step_back(false, &mut h.sound));
        assert_eq!(h.cables(), was);
    }

    #[test]
    fn it_is_put_back_as_it_was_or_thrown_away() {
        let mut h = Hand::new();
        let was = h.cables();
        let (a, _, _) = h.jacks();
        let home = spot_in(a);
        let mut l = h.press(home.0, home.1, false);
        l.put_back(&mut h.s, &mut h.sound);
        assert_eq!(h.cables(), was);
        assert!(!h.s.step_back(false, &mut h.sound), "nothing happened, so there is nothing to take back");
        let mut l = h.press(home.0, home.1, false);
        assert_eq!(h.hold(&mut l, Some(home), true, false), Now::Gone, "a second click on the same jack");
        assert_eq!(h.cables(), was);
        let mut l = h.press(home.0, home.1, false);
        l.throw(&mut h.s);
        assert!(!h.cables().contains_key(&a));
        assert!(h.s.step_back(false, &mut h.sound));
        assert_eq!(h.cables(), was);
    }

    #[test]
    fn an_output_gives_all_its_plugs_or_one() {
        let mut h = Hand::new();
        let was = h.cables();
        let (_, _, many) = h.jacks();
        let n = was.values().filter(|c| c.from == many).count();
        let spot = Spot::Out(many.1 as usize);
        let mut l = h.press(many.0, spot, false);
        assert_eq!((l.ends.len(), h.cables().len()), (n, was.len() - n));
        l.choose(1, &mut h.s, &mut h.sound);
        assert_eq!((l.ends.len(), h.cables().len()), (1, was.len() - 1));
        l.choose(-1, &mut h.s, &mut h.sound);
        assert_eq!(l.ends.len(), n);
        // Into another output: the far ends are where they were.
        let other = was.values().map(|c| c.from).find(|f| *f != many).unwrap();
        assert_eq!(h.hold(&mut l, Some((other.0, Spot::Out(other.1 as usize))), false, true), Now::Landed);
        assert!(was.iter().all(|(to, c)| h.cables()[to].from == if c.from == many { other } else { c.from }));
        assert!(h.s.step_back(false, &mut h.sound));
        assert_eq!(h.cables(), was);
        // And one more from it leaves those in it alone.
        let l = h.press(many.0, spot, true);
        assert_eq!((l.ends.len(), h.cables()), (1, was));
    }
}
