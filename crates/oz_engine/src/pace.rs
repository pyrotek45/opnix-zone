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

/// How large a share of the screen's pixels the world is drawn with, each way, found out by watching.
/// For a game that fills the window smoothly from any size (`present::Picture::each` nought).
///
/// Best told how long the graphics card itself was busy ([`card_time`]): that says at once how many
/// pixels it can do. How long whole frames take says much less. A screen that waits shows a frame that
/// is a hair late a whole picture later, so one of 18 ms and one of 30 look the same, and drawing
/// fewer pixels seems not to help until it suddenly does.
#[derive(Clone, Debug)]
pub struct Share {
    step: usize,
    /// How many frames were looked at since the last change, how long they took, and the longest.
    many: u32,
    took: f32,
    worst: f32,
    /// How long the card was busy in those that told.
    card: (u32, f32),
    /// How long all has been well.
    well: f32,
    sorry: f32,
    /// Only frame times are known: what they were before it came down, and from which size.
    before: Option<(usize, f32)>,
    /// It is something else that is slow: not tried again for so many seconds, and then for longer.
    hold: f32,
    vain: f32,
}

/// The sizes a picture can have; going from one to the next is hardly seen.
pub const SHARES: [f32; 10] = [1.0, 0.85, 0.72, 0.62, 0.53, 0.45, 0.38, 0.32, 0.27, 0.22];
/// How much of a frame's time the card may be busy: the rest is for frames that take longer.
const BUSY: f32 = 0.8;

/// How long the graphics card was busy with the last frame it told of, in seconds. Needs Bevy's
/// `RenderDiagnosticsPlugin`; None where cards do not tell (OpenGL, Metal).
pub fn card_time(told: &bevy::diagnostic::DiagnosticsStore) -> Option<f32> {
    let of_late = |d: &&bevy::diagnostic::Diagnostic| d.measurement().is_some_and(|m| m.time.elapsed().as_secs_f32() < 0.7);
    // (Whole passes only: what is inside them is told as well.)
    let whole = |d: &&bevy::diagnostic::Diagnostic| { let p = d.path().as_str(); p.ends_with("/elapsed_gpu") && p.starts_with("render/") && p.matches('/').count() == 2 };
    let ms: f64 = told.iter().filter(whole).filter(of_late).filter_map(|d| d.value()).sum();
    (ms > 0.0 && ms < 5000.0).then_some(ms as f32 / 1000.0)
}

impl Share {
    /// Begins with about so many pixels, for a window of so many.
    pub fn new(window: UVec2, pixels: f32) -> Self {
        let whole = (window.x * window.y).max(1) as f32;
        let step = SHARES.iter().position(|s| whole * s * s <= pixels).unwrap_or(SHARES.len() - 1);
        Self { step, many: 0, took: 0.0, worst: 0.0, card: (0, 0.0), well: 0.0, sorry: 1.0, before: None, hold: 0.0, vain: 8.0 }
    }
    pub fn share(&self) -> f32 {
        SHARES[self.step]
    }
    /// It is as small as it gets.
    pub fn least(&self) -> bool {
        self.step + 1 == SHARES.len()
    }

    fn down_to(&mut self, want: f32) {
        self.step = SHARES.iter().position(|s| *s <= want).unwrap_or(SHARES.len() - 1).max(self.step + 1).min(SHARES.len() - 1);
        self.well = 0.0;
        self.sorry = (self.sorry * 2.0).min(16.0);
    }

    /// `dt`: how long this frame took; `card`: how long the graphics card was busy with one, if it
    /// says so; `goal`: how long one may take. Says whether the size is another.
    pub fn watch(&mut self, dt: f32, card: Option<f32>, goal: f32) -> bool {
        // (One long frame is something being loaded.)
        self.took += dt.min(0.5);
        self.worst = self.worst.max(dt.min(0.5));
        self.many += 1;
        if let Some(c) = card { self.card = (self.card.0 + 1, self.card.1 + c) }
        let enough = self.many >= 24 || (self.took > 0.6 && self.many >= 4);
        if !enough {
            return false;
        }
        let mean = (self.took - self.worst) / (self.many - 1) as f32;
        let secs = self.took;
        let card = (self.card.0 * 2 > self.many).then(|| self.card.1 / self.card.0 as f32);
        (self.many, self.took, self.worst, self.card) = (0, 0.0, 0.0, (0, 0.0));
        let was = self.step;
        match card {
            Some(busy) => self.by_card(busy, goal * BUSY, secs),
            None => self.by_frame(mean, goal, secs),
        }
        self.step != was
    }

    fn by_card(&mut self, busy: f32, may: f32, secs: f32) {
        self.before = None;
        if busy > may {
            if !self.least() {
                self.down_to(self.share() * (may * 0.95 / busy).sqrt());
            }
            return;
        }
        self.well += secs;
        // (Up only if there is sure to be room for it.)
        if self.step > 0 && self.well > 1.5 + self.sorry * 0.5 && busy * (SHARES[self.step - 1] / self.share()).powi(2) < may * 0.88 {
            self.step -= 1;
            self.well = 0.0;
        }
    }

    fn by_frame(&mut self, mean: f32, goal: f32, secs: f32) {
        self.hold -= secs;
        let slow = mean > goal * 1.12;
        if let Some((step, was)) = self.before
            && slow
            && mean > was * 0.93
        {
            // Not yet? A screen that waits may hide it: far down once, before it is given up.
            if self.share() > SHARES[step] * 0.4 && !self.least() {
                self.down_to(SHARES[step] * 0.4);
                return;
            }
            // All those pixels were given up for nothing. (For now: it may be another place soon.)
            (self.step, self.before) = (step, None);
            (self.hold, self.vain, self.well) = (self.vain, (self.vain * 2.0).min(60.0), 0.0);
            return;
        }
        self.before = None;
        if slow {
            self.well = 0.0;
            if !self.least() && self.hold <= 0.0 {
                self.before = Some((self.step, mean));
                self.down_to(self.share() * (goal * 0.9 / mean).sqrt());
            }
            return;
        }
        self.vain = 8.0;
        self.well += secs;
        if self.step > 0 && self.well > 4.0 * self.sorry {
            self.well = 0.0;
            self.step -= 1;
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

    /// Frames that take `fixed` and so much more for the whole of the screen.
    fn settled(mut s: Share, fixed: f32, whole: f32, secs: f32) -> Share {
        let mut t = 0.0;
        while t < secs {
            let dt = (fixed + whole * s.share() * s.share()).max(1.0 / 60.0);
            s.watch(dt, None, 1.0 / 60.0);
            t += dt;
        }
        s
    }

    /// A screen that waits: a frame that is a little late is shown a whole picture later. Late frames, in
    /// seconds of the last forty, and the share it ended with.
    fn waiting(fixed: f32, whole: f32, tells: bool) -> (f32, f32) {
        let mut s = Share::new(UVec2::new(3440, 1440), 9e6);
        let (mut t, mut late) = (0.0, 0.0);
        while t < 60.0 {
            let busy = fixed + whole * s.share() * s.share();
            let dt = (busy * 60.0).ceil() / 60.0;
            s.watch(dt, tells.then_some(busy), 1.0 / 58.0);
            t += dt;
            if t > 20.0 && dt > 0.017 { late += dt }
        }
        (late, s.share())
    }

    #[test]
    fn a_screen_that_waits_does_not_fool_it() {
        for whole in [0.008, 0.014, 0.018, 0.022, 0.026, 0.030, 0.034, 0.045, 0.060, 0.090, 0.130] {
            let (late, share) = waiting(0.005, whole, true);
            assert!(late < 0.5, "{whole}: late for {late} s of 40, at {share}");
            // And no less sharp than it has to be.
            let next = SHARES[SHARES.iter().position(|s| *s == share).unwrap().saturating_sub(1)];
            assert!(share == 1.0 || 0.005 + whole * next * next > 0.0105, "{whole}: {share}");
            // Where the card does not tell it takes some trying, and may be tried again.
            let (late, share) = waiting(0.005, whole, false);
            assert!(late < 9.0, "{whole}: late for {late} s of 40, at {share}, untold");
        }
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
