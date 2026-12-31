//! What somebody elsewhere said, and when it was: kept for a moment, so that it can be shown evenly and
//! in its own order, however unevenly it came. What is shown is always a little while ago, by the same
//! little while for everything that comes from there.

use std::collections::VecDeque;

/// Steps what is shown is behind the newest that could have come: one telling, and one step for luck.
const BEHIND: f64 = super::far::EVERY as f64 + 1.0;
/// Steps for which it is remembered how late something came.
const REMEMBERS: u64 = 120;
/// Steps by which the latest may hold up all the others: what comes later than that is shown when it comes.
const LATEST: i64 = 24;
/// Steps by which one that got lost counts as late.
const LOST: u64 = 6;
/// How much faster or slower than it was something is shown until it is where it should be again, and from
/// how many steps on it leaps instead.
const STRETCH: f64 = 0.2;
const LEAPS: f64 = 60.0;
/// Steps it goes on by itself when nothing comes any more. Then it stands still.
pub(super) const GOES_ON: f64 = 9.0;
/// The most that is kept.
const KEEPS: usize = 64;

/// What came from one place.
#[derive(Clone, Debug)]
pub(super) struct Line<T> {
    kept: VecDeque<(u64, T)>,
    /// When (in our steps) something came, and how far their count was ahead of ours by it.
    came: VecDeque<(u64, i64)>,
    shown: Option<f64>,
}
impl<T> Default for Line<T> {
    fn default() -> Self {
        Self { kept: VecDeque::new(), came: VecDeque::new(), shown: None }
    }
}

/// What to show: the last that was, the one after it, how much of the way between them it is, and steps since
/// the first of them.
pub(super) struct Between<'a, T> {
    pub was: &'a T,
    pub step: u64,
    pub next: Option<&'a T>,
    pub k: f32,
    pub past: f32,
}

impl<T> Line<T> {
    /// Takes in what was so at their `step`, in our step `now`. What is older than the last is not wanted.
    pub fn hear(&mut self, step: u64, now: u64, what: T) {
        let last = self.kept.back().map(|k| k.0);
        if last.is_some_and(|l| step <= l) { return }
        let missed = last.map_or(0, |l| (step - l).saturating_sub(super::far::EVERY).min(LOST));
        self.came.push_back((now, step as i64 - now as i64 - missed as i64));
        self.kept.push_back((step, what));
        if self.kept.len() > KEEPS { self.kept.pop_front(); }
    }
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
    pub fn newest(&self) -> Option<&T> {
        self.kept.back().map(|k| &k.1)
    }
    /// Which of their steps is shown.
    pub fn shown(&self) -> Option<f64> {
        self.shown
    }

    /// One step of ours further.
    pub fn go_on(&mut self, now: u64) {
        let Some(newest) = self.kept.back().map(|k| k.0) else { return };
        while self.came.len() > 1 && self.came.front().is_some_and(|c| c.0 + REMEMBERS < now) { self.came.pop_front(); }
        let (low, high) = self.came.iter().fold((i64::MAX, i64::MIN), |(l, h), c| (l.min(c.1), h.max(c.1)));
        let want = now as f64 + low.max(high - LATEST) as f64 - BEHIND;
        let next = match self.shown {
            Some(s) if (want - s).abs() < LEAPS => { let off = want - (s + 1.0); s + 1.0 + (off * 0.1).clamp(-STRETCH, STRETCH) }
            _ => want,
        };
        // Never back, but for a leap: what was shown was.
        let next = match self.shown { Some(s) if (want - s).abs() < LEAPS => next.min(newest as f64 + GOES_ON).max(s), _ => next.min(newest as f64 + GOES_ON) };
        self.shown = Some(next);
        while self.kept.len() > 1 && (self.kept[1].0 as f64) <= next { self.kept.pop_front(); }
    }

    /// What there is to show now.
    pub fn between(&self) -> Option<Between<'_, T>> {
        let shown = self.shown?;
        let (step, was) = self.kept.front()?;
        let past = (shown - *step as f64).max(0.0) as f32;
        let next = self.kept.get(1);
        let k = next.map_or(0.0, |n| (past / (n.0 - step).max(1) as f32).min(1.0));
        Some(Between { was, step: *step, next: next.map(|n| &n.1), k, past })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_shown_evenly_however_it_comes() {
        let mut rng = oz_core::rng::Rng::new(3);
        // Every third step something is said; it takes 5 to 14 steps, and one in twelve never comes.
        let mut under_way: Vec<(u64, u64)> = Vec::new();
        let (mut line, mut last, mut most, mut behind) = (Line::default(), None::<f32>, 0.0_f32, 0.0_f64);
        for now in 1..3000_u64 {
            if now.is_multiple_of(3) && !rng.chance(0.08) { under_way.push((now + 5 + rng.below(10) as u64, now + 700)) }
            under_way.retain(|(due, step)| { let here = *due <= now; if here { line.hear(*step, now, *step as f32) } !here });
            line.go_on(now);
            let Some(b) = line.between() else { continue };
            let at = b.next.map_or(*b.was + b.past, |n| *b.was + (*n - *b.was) * b.k);
            if let Some(l) = last && now > 300 { most = most.max((at - l - 1.0_f32).abs()) }
            last = Some(at);
            behind = behind.max((now + 700) as f64 - line.shown().unwrap());
        }
        assert!(most < 0.3, "it jumps by {most} steps");
        assert!(behind < 34.0, "it is {behind} steps behind");
    }

    #[test]
    fn a_silent_one_stands_still_and_comes_back() {
        let mut line = Line::default();
        for now in 1..60_u64 { if now.is_multiple_of(3) { line.hear(now, now, now) } line.go_on(now) }
        for now in 60..200_u64 { line.go_on(now) }
        assert!(line.shown().unwrap() <= 57.0 + GOES_ON);
        for now in 200..260_u64 { if now.is_multiple_of(3) { line.hear(now, now, now) } line.go_on(now) }
        assert!(259.0 - line.shown().unwrap() < 30.0);
    }
}
