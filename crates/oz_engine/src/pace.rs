//! How much a machine can be asked to draw, found out by watching it.
//!
//! [`Worth::watch`] is told how long each frame took. A machine that cannot keep up is asked
//! for less: first for less detail, and when that is not enough, for larger pixels. One that
//! has kept up easily for a good while is asked for more, more warily each time it was wrong.
//!
//! [`Pace`] is the other way to go about it: what is drawn stays as it was chosen, and only the
//! number of pixels follows the machine, for as long as that helps. ([`crate::small`] draws so.)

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
    /// It has gone up since it last came down.
    climbed: bool,
    /// How often a second the slowest screen here can show anything at all.
    screen: f32,
}
impl Default for Worth {
    fn default() -> Self {
        Self { level: 1, coarse: 0, slow: 0.0, fast: 0.0, sorry: 1.0, climbed: false, screen: 60.0 }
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
    /// Forgets how it went of late: something was loaded, which says nothing of what can be drawn.
    pub fn rest(&mut self) {
        (self.slow, self.fast) = (0.0, 0.0);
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
            // More than this was too much, which is not tried again soon: each time is seen.
            self.sorry *= if std::mem::take(&mut self.climbed) { 40.0 } else { 3.0 };
            (self.slow, self.fast) = (0.0, 0.0);
        } else if self.fast > 12.0 * self.sorry && (self.level < 2 || self.coarse > 0) {
            if self.coarse > 0 { self.coarse -= 1 } else { self.level += 1 }
            self.climbed = true;
            (self.slow, self.fast) = (0.0, 0.0);
        }
        was != (self.level, self.coarse)
    }
}

// ---- How many pixels ------------------------------------------------------------------------

/// More pixels than this are not even tried at first (2560 x 1440).
const EASY: f32 = 3.7e6;
/// Never fewer than this (960 x 540), whatever the machine: there would be nothing left to see.
const LEAST: f32 = 0.52e6;
/// Nor less than this share of the window, each way.
const LEAST_SHARE: f32 = 0.6;
/// A step smaller than this many times is not worth taking: nobody could measure whether it helped.
const WORTH_A_STEP: f32 = 1.08;
/// Frames a second nobody needs more of, and those everybody should have.
const MOST_WANTED: f32 = 90.0;
const LEAST_WANTED: f32 = 50.0;
/// Seconds of frames looked at before deciding anything.
const LOOK: f32 = 1.0;
/// But no fewer frames than this: on a slow machine a second is only two or three, and says little.
const LOOK_FRAMES: u32 = 4;
/// After a change this many seconds and frames do not count: it is slow itself, and frames asked for
/// before it are still on their way.
const SETTLE: f32 = 0.4;
const SETTLE_FRAMES: u32 = 4;
/// A single frame that took longer than this many seconds is a hitch and says nothing about pixels.
/// Two and more in a row are how quick the machine is.
const HITCH: f32 = 0.25;
/// Seconds until fewer pixels are tried again after they did not help: the first time, and at most.
const FIRST_DOUBT: f32 = 3.0;
const LAST_DOUBT: f32 = 90.0;

/// The share of the wanted resolution the world is drawn at, each way.
#[derive(Resource, Debug, Clone)]
pub struct Pace {
    pub share: f32,
    clock: f32,
    frames: u32,
    /// The last frame was one of those longer than [`HITCH`].
    stalled: bool,
    /// Seconds before frames count again (a change of size is itself a slow frame).
    settle: f32,
    settle_frames: u32,
    /// What was changed last, to see whether it helped: the share and the frame time before.
    trial: Option<(f32, f32)>,
    /// Seconds until trying more pixels, or fewer, again; and how long a failure bars it.
    up: f32,
    down: f32,
    patience: f32,
    /// How long it bars fewer pixels when those did not help. Short at first: a level that has only
    /// just appeared is slower than the loading before it, whatever is done.
    doubt: f32,
    /// Pixels wanted, to start afresh when the window or a setting changes.
    size: f32,
}

impl Default for Pace {
    fn default() -> Self {
        Self { share: 1.0, clock: 0.0, frames: 0, stalled: false, settle: 2.0, settle_frames: 0, trial: None, up: 8.0, down: 0.0, patience: 15.0, doubt: FIRST_DOUBT, size: 0.0 }
    }
}

impl Pace {
    fn floor(&self) -> f32 {
        (LEAST / self.size.max(1.0)).sqrt().clamp(LEAST_SHARE, 1.0)
    }

    /// A window of `size` pixels, all told.
    pub fn fit(&mut self, size: f32) {
        if (size - self.size).abs() > 1.0 {
            *self = Self { size, share: (EASY / size.max(1.0)).sqrt().min(1.0), ..default() };
        }
    }

    /// Nothing worth measuring is drawn just now: a pause, or another window in front.
    pub fn rest(&mut self) {
        self.settle = self.settle.max(0.5);
        self.stalled = false;
    }

    fn change(&mut self, share: f32, frame: f32) {
        self.trial = Some((self.share, frame));
        self.share = share;
        self.settle();
    }

    fn settle(&mut self) {
        (self.settle, self.settle_frames) = (SETTLE, SETTLE_FRAMES);
    }

    /// One frame that took `dt` seconds, when `goal` seconds would do.
    pub fn frame(&mut self, dt: f32, goal: f32) {
        self.up -= dt;
        self.down -= dt;
        self.settle -= dt;
        let hitch = dt > HITCH && !self.stalled;
        self.stalled = dt > HITCH;
        let settled = self.settle <= 0.0 && self.settle_frames == 0;
        self.settle_frames = self.settle_frames.saturating_sub(1);
        if !settled || hitch {
            return;
        }
        self.clock += dt;
        self.frames += 1;
        if self.clock < LOOK || self.frames < LOOK_FRAMES {
            return;
        }
        let frame = self.clock / self.frames as f32;
        (self.clock, self.frames) = (0.0, 0);
        let slow = frame > goal * 1.08;
        if let Some((share, before)) = self.trial.take() {
            if share < self.share && slow {
                // More was too much: back, and longer until the next try.
                self.share = share;
                self.settle();
                self.up = self.patience;
                self.patience = (self.patience * 2.0).min(240.0);
                return;
            }
            if share > self.share && frame > before * 0.95 {
                // Fewer pixels changed nothing: they are not what takes the time.
                self.share = share;
                self.settle();
                self.down = self.doubt;
                self.doubt = (self.doubt * 2.5).min(LAST_DOUBT);
                return;
            }
        }
        if slow && self.down <= 0.0 && self.share > self.floor() * WORTH_A_STEP {
            // As far as it takes, if time goes with the pixels, but never a leap.
            let wanted = (goal / frame).sqrt().clamp(0.78, 0.92);
            let next = self.share * wanted;
            self.change(if next < self.floor() * WORTH_A_STEP { self.floor() } else { next }, frame);
            self.up = self.up.max(12.0);
        } else if !slow && self.up <= 0.0 && self.share < 1.0 {
            self.change((self.share * 1.09).min(1.0), frame);
            self.up = 6.0;
        }
    }
}

/// Seconds a frame may take: as many frames as the screen shows, within reason. (The least of
/// several screens': the window may be on any of them.)
pub fn goal(monitors: &Query<&Monitor>) -> f32 {
    let shown = monitors.iter().filter_map(|m| m.refresh_rate_millihertz).min().map_or(60.0, |r| r as f32 / 1000.0);
    1.0 / shown.clamp(LEAST_WANTED, MOST_WANTED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_is_not_slowness() {
        let mut w = Worth::at(2);
        for _ in 0..200 { w.watch(None, 0.09); w.rest() }
        assert_eq!((w.level, w.coarser()), (2, 0));
        for _ in 0..200 { w.watch(None, 0.09); }
        assert!(w.level < 2);
    }

    #[test]
    fn a_slow_machine_is_asked_for_less_and_a_fast_one_for_more() {
        let run = |w: &mut Worth, dt: f32, secs: f32| (0..(secs / dt) as u32).for_each(|_| { w.watch(None, dt); });
        let mut w = Worth::default();
        run(&mut w, 1.0 / 30.0, 8.0);
        assert_eq!((w.level, w.coarser()), (0, 2));
        let mut w = Worth::default();
        run(&mut w, 1.0 / 60.0, 30.0);
        assert_eq!((w.level, w.coarser()), (2, 0));
        // One that can nearly do it does not try again and again.
        let mut w = Worth::default();
        let mut changes = 0;
        for _ in 0..60 * 300 {
            let dt = if w.level == 2 { 1.0 / 40.0 } else { 1.0 / 60.0 };
            changes += usize::from(w.watch(None, dt));
        }
        assert_eq!((w.level, changes), (1, 2));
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

    /// A card that takes `fixed` ms a frame and `each` ms per million pixels, for `secs`.
    fn play(pace: &mut Pace, fixed: f32, each: f32, secs: f32) -> (f32, u32) {
        let (mut t, mut changes, mut ms) = (0.0, 0, 0.0);
        while t < secs {
            let was = pace.share;
            ms = (fixed + each * pace.size * was * was / 1e6).max(1000.0 / 60.0);
            pace.frame(ms / 1000.0, 1.0 / 60.0);
            changes += u32::from(pace.share != was);
            t += ms / 1000.0;
        }
        (ms, changes)
    }

    #[test]
    fn fewer_pixels_until_it_is_smooth_then_steady() {
        // 5120 x 1440 on a card that manages about 3 million pixels in time.
        let mut pace = Pace::default();
        pace.fit(5120.0 * 1440.0);
        assert!(pace.share < 0.75, "starts at something reasonable");
        play(&mut pace, 3.0, 4.6, 15.0);
        let (ms, _) = play(&mut pace, 3.0, 4.6, 0.5);
        assert!(ms < 18.1, "{ms} ms at {}", pace.share);
        // And does not keep fiddling: a few tries for more in the minutes after.
        let (_, changes) = play(&mut pace, 3.0, 4.6, 300.0);
        assert!(changes <= 14, "{changes} changes in five minutes");
    }

    #[test]
    fn the_slowest_machines_are_helped_too_and_a_hitch_is_not_slowness() {
        let mut pace = Pace::default();
        pace.fit(1280.0 * 720.0);
        play(&mut pace, 30.0, 600.0, 15.0);
        assert!(pace.share < 0.8, "still at {}", pace.share);
        assert_eq!(play(&mut pace, 30.0, 600.0, 60.0).1, 0, "and leaves it there");
        let mut pace = Pace::default();
        pace.fit(1920.0 * 1080.0);
        for _ in 0..20 {
            play(&mut pace, 4.0, 2.0, 2.0);
            pace.frame(1.5, 1.0 / 60.0);
        }
        assert_eq!(pace.share, 1.0);
    }

    #[test]
    fn a_quick_loading_screen_does_not_fool_it_for_long() {
        let mut pace = Pace::default();
        pace.fit(1280.0 * 720.0);
        play(&mut pace, 80.0, 0.0, 3.1);
        play(&mut pace, 40.0, 300.0, 15.0);
        assert!(pace.share < 0.8, "still at {}", pace.share);
    }

    #[test]
    fn all_the_pixels_a_quick_card_can_take() {
        let mut pace = Pace::default();
        pace.fit(3440.0 * 1440.0);
        play(&mut pace, 2.0, 1.0, 60.0);
        assert_eq!(pace.share, 1.0);
        // An ordinary screen is left alone.
        let mut pace = Pace::default();
        pace.fit(1920.0 * 1080.0);
        assert_eq!((pace.share, play(&mut pace, 4.0, 2.0, 60.0).1), (1.0, 0));
    }

    #[test]
    fn a_slow_processor_does_not_cost_sharpness() {
        let mut pace = Pace::default();
        pace.fit(1920.0 * 1080.0);
        let mut blurred = 0.0;
        for _ in 0..240 {
            play(&mut pace, 30.0, 0.1, 0.5);
            blurred += f32::from(u8::from(pace.share < 0.99)) * 0.5;
        }
        assert!(blurred < 12.0, "{blurred} s of two minutes blurred for nothing");
    }
}
