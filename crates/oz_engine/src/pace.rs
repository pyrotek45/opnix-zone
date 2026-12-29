//! How much a machine can be asked to draw, found out by watching it.
//!
//! [`Worth::watch`] is told how long each frame took. A machine that cannot keep up is asked
//! for less: first for less detail, and when that is not enough, for larger pixels. One that
//! has kept up easily for a good while is asked for more, more warily each time it was wrong.

use bevy::{prelude::*, window::Monitor};

/// How much is worth drawing just now: nought is least and two is most.
#[derive(Resource)]
pub struct Worth {
    pub level: usize,
    slow: f32,
    fast: f32,
    /// AUTO makes each pixel this much larger when less detail was not enough.
    coarse: u32,
    /// How often AUTO has had to come down again, so that it does not go to and fro for ever.
    sorry: f32,
    /// How often a second the slowest screen here can show anything at all.
    screen: f32,
}
impl Default for Worth {
    fn default() -> Self {
        Self { level: 1, coarse: 0, slow: 0.0, fast: 0.0, sorry: 1.0, screen: 60.0 }
    }
}
impl Worth {
    /// One that begins there.
    pub fn at(level: usize) -> Self {
        Self { level: level.min(2), ..Self::default() }
    }
    /// A screen that shows fifty pictures a second is not a machine that cannot keep up.
    pub fn screens<'a>(&mut self, all: impl Iterator<Item = &'a Monitor>) {
        let slowest = all.filter_map(|m| m.refresh_rate_millihertz).map(|r| r as f32 / 1000.0).fold(60.0, f32::min);
        self.screen = if slowest > 20.0 { slowest } else { 60.0 };
    }
    pub fn coarser(&self) -> u32 {
        self.coarse
    }
    pub fn lights(&self) -> usize {
        [2, 4, 6][self.level]
    }
    pub fn moon_shadows(&self) -> bool {
        self.level > 0
    }
    /// The hand lamp's shadows are what makes a corridor frightening. They go last.
    pub fn lamp_shadows(&self) -> bool {
        self.level > 0
    }
    pub fn mist(&self) -> usize {
        [8, 14, 22][self.level]
    }

    /// `ask` is what somebody has chosen, 0 to 2; with nothing chosen the frame decides. Says
    /// whether anything is different.
    pub fn watch(&mut self, ask: Option<usize>, dt: f32) -> bool {
        let was = (self.level, self.coarse);
        if let Some(level) = ask {
            (self.level, self.coarse) = (level.min(2), 0);
            return was != (self.level, self.coarse);
        }
        // One long frame is a door opening. Many are a machine that cannot keep up.
        let dt = dt.min(0.1);
        self.slow = if dt * self.screen > 1.0 / 0.87 { self.slow + dt } else { (self.slow - dt * 2.0).max(0.0) };
        self.fast = if dt * self.screen < 1.0 / 0.93 { self.fast + dt } else { (self.fast - dt * 4.0).max(0.0) };
        if self.slow > 1.5 && (self.level > 0 || self.coarse < 2) {
            if self.level > 0 { self.level -= 1 } else { self.coarse += 1 }
            self.sorry *= 3.0;
            (self.slow, self.fast) = (0.0, 0.0);
        } else if self.fast > 12.0 * self.sorry && (self.level < 2 || self.coarse > 0) {
            if self.coarse > 0 { self.coarse -= 1 } else { self.level += 1 }
            (self.slow, self.fast) = (0.0, 0.0);
        }
        was != (self.level, self.coarse)
    }
}

/// How large a share of the screen's pixels the world is drawn with, each way, found out by watching.
/// For a game that fills the window smoothly from any size (`present::Picture::each` nought).
///
/// It comes down as soon as frames take too long, and as far at once as they are too long. Where
/// fewer pixels do not help it is something else that is slow, and the picture is left sharp.
#[derive(Clone, Debug)]
pub struct Share {
    step: usize,
    /// How many frames were looked at since the last change, how long they took, and the longest.
    many: u32,
    took: f32,
    worst: f32,
    /// How long all has been well.
    well: f32,
    sorry: f32,
    /// What frames took before it last came down, and from where.
    before: Option<(usize, f32)>,
    /// No lower than this: it did not help.
    floor: usize,
}

/// The sizes a picture can have; going from one to the next is hardly seen.
pub const SHARES: [f32; 10] = [1.0, 0.85, 0.72, 0.62, 0.53, 0.45, 0.38, 0.32, 0.27, 0.22];

impl Share {
    /// Begins with about so many pixels, for a window of so many.
    pub fn new(window: UVec2, pixels: f32) -> Self {
        let whole = (window.x * window.y).max(1) as f32;
        let step = SHARES.iter().position(|s| whole * s * s <= pixels).unwrap_or(SHARES.len() - 1);
        Self { step, many: 0, took: 0.0, worst: 0.0, well: 0.0, sorry: 1.0, before: None, floor: SHARES.len() - 1 }
    }
    pub fn share(&self) -> f32 {
        SHARES[self.step]
    }
    /// It is as small as it gets, or as small as is any use.
    pub fn least(&self) -> bool {
        self.step >= self.floor
    }

    /// `dt`: how long this frame took; `goal`: how long one may take. Says whether the size is another.
    pub fn watch(&mut self, dt: f32, goal: f32) -> bool {
        // (One long frame is something being loaded.)
        self.took += dt.min(0.5);
        self.worst = self.worst.max(dt.min(0.5));
        self.many += 1;
        let enough = self.many >= 24 || (self.took > 0.6 && self.many >= 4);
        if !enough {
            return false;
        }
        let mean = (self.took - self.worst) / (self.many - 1) as f32;
        let secs = self.took;
        (self.many, self.took, self.worst) = (0, 0.0, 0.0);
        if let Some((step, was)) = self.before.take()
            && mean > was * 0.93
            && mean > goal * 1.12
        {
            // All those pixels were given up for nothing.
            self.floor = step;
            self.step = step;
            self.well = 0.0;
            return true;
        }
        if mean > goal * 1.12 {
            self.well = 0.0;
            if self.step < self.floor {
                let want = self.share() * (goal / mean).sqrt();
                let to = SHARES.iter().position(|s| *s <= want).unwrap_or(SHARES.len() - 1).clamp(self.step + 1, self.floor);
                self.before = Some((self.step, mean));
                self.step = to;
                self.sorry = (self.sorry * 2.0).min(32.0);
                return true;
            }
            return false;
        }
        self.well += secs;
        if self.step > 0 && self.well > 4.0 * self.sorry {
            self.well = 0.0;
            self.step -= 1;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_machine_is_asked_for_less_and_a_fast_one_for_more() {
        let run = |w: &mut Worth, dt: f32, secs: f32| (0..(secs / dt) as u32).for_each(|_| { w.watch(None, dt); });
        let mut w = Worth::default();
        run(&mut w, 1.0 / 30.0, 8.0);
        assert_eq!((w.level, w.coarser()), (0, 2));
        let mut w = Worth::default();
        run(&mut w, 1.0 / 60.0, 30.0);
        assert_eq!((w.level, w.coarser()), (2, 0));
        w.watch(Some(0), 0.016);
        assert_eq!(w.level, 0);
        // Nor is one with a slow screen.
        let mut w = Worth { screen: 50.0, ..Worth::default() };
        run(&mut w, 1.0 / 50.0, 30.0);
        assert_eq!((w.level, w.coarser()), (2, 0));
        // A door that opens now and then is not a slow machine.
        let mut w = Worth::default();
        for _ in 0..20 {
            w.watch(None, 0.09);
            run(&mut w, 1.0 / 60.0, 0.5);
        }
        assert!(w.level >= 1);
    }

    /// Frames that take `fixed` and so much more for the whole of the screen.
    fn settled(mut s: Share, fixed: f32, whole: f32, secs: f32) -> Share {
        let mut t = 0.0;
        while t < secs {
            let dt = (fixed + whole * s.share() * s.share()).max(1.0 / 60.0);
            s.watch(dt, 1.0 / 60.0);
            t += dt;
        }
        s
    }

    #[test]
    fn the_picture_is_as_sharp_as_the_machine_allows() {
        let wide = UVec2::new(3440, 1440);
        let new = || Share::new(wide, 5e6);
        assert_eq!(settled(new(), 0.002, 0.010, 20.0).share(), 1.0, "a fast one draws it all");
        let slow = settled(new(), 0.002, 0.060, 60.0);
        assert!((0.38..=0.53).contains(&slow.share()), "{}", slow.share());
        // Quickly, too: nobody plays through a minute of standing still.
        let soon = settled(new(), 0.002, 0.200, 2.5);
        assert!(soon.share() < 0.4, "{}", soon.share());
        // Where it is not the pixels, they stay.
        let other = settled(new(), 0.040, 0.0005, 30.0);
        assert_eq!(other.share(), 1.0);
        // It begins where it was told to, and works its way up.
        assert!(Share::new(wide, 1.3e6).share() < 0.55);
        assert_eq!(settled(Share::new(wide, 1.3e6), 0.002, 0.008, 60.0).share(), 1.0);
    }
}
