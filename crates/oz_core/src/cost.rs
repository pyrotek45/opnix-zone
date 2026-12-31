//! What each part of a program costs, for whoever makes it quicker: name a part with [`part`], begin with
//! [`watch`], and [`take`] what was spent. As long as nobody watches, a part costs next to nothing.
//!
//! Time is that of the processor, for the thread that asks, where the system tells it (Linux): what else
//! the computer is doing does not count. Elsewhere it is the wall clock's.

use std::{
    cell::RefCell,
    sync::atomic::{AtomicBool, Ordering},
};

static WATCHED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static SPENT: RefCell<Vec<(&'static str, f64)>> = const { RefCell::new(Vec::new()) };
    static COUNTED: RefCell<Vec<(&'static str, u64)>> = const { RefCell::new(Vec::new()) };
}

/// From now on parts are counted, or no longer.
pub fn watch(on: bool) {
    WATCHED.store(on, Ordering::Relaxed);
}

/// Whether anybody counts.
pub fn is_watched() -> bool {
    WATCHED.load(Ordering::Relaxed)
}

/// Milliseconds this thread has had of a processor so far.
#[cfg(target_os = "linux")]
pub fn thread_ms() -> f64 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: it writes to the one it is given and to nothing else.
    unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t) };
    t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6
}

/// Milliseconds since the first time this was asked.
#[cfg(not(target_os = "linux"))]
pub fn thread_ms() -> f64 {
    static FIRST: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    FIRST.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1e3
}

/// A part of the work that goes on until this is dropped.
#[must_use = "it is over as soon as this is dropped"]
pub struct Part(Option<(&'static str, f64)>);

/// Begins a part. Parts may be in one another: each has all that happened in it.
pub fn part(name: &'static str) -> Part {
    Part(is_watched().then(|| (name, thread_ms())))
}

impl Drop for Part {
    fn drop(&mut self) {
        if let Some((name, began)) = self.0 { add(name, thread_ms() - began) }
    }
}

/// Counts so many milliseconds for a part of this thread's.
pub fn add(name: &'static str, ms: f64) {
    SPENT.with_borrow_mut(|all| match all.iter_mut().find(|p| p.0 == name) {
        Some(p) => p.1 += ms,
        None => all.push((name, ms)),
    });
}

/// Counts work instead of time: so much more of something this thread did. A busy machine does not change it, and so a
/// test can say how much of it there may be.
pub fn count(what: &'static str, many: u64) {
    if !is_watched() { return }
    COUNTED.with_borrow_mut(|all| match all.iter_mut().find(|p| p.0 == what) {
        Some(p) => p.1 += many,
        None => all.push((what, many)),
    });
}

/// What this thread counted since the last time, and forgets it.
pub fn counted() -> Vec<(&'static str, u64)> {
    COUNTED.with_borrow_mut(std::mem::take)
}

/// What this thread spent on each part since the last time, and forgets it.
pub fn take() -> Vec<(&'static str, f64)> {
    SPENT.with_borrow_mut(std::mem::take)
}

/// Many pictures, and what each part took of them.
#[derive(Default)]
pub struct Ledger {
    pictures: Vec<(f64, Vec<(&'static str, f64)>)>,
}

/// What so many readings come to, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sum {
    pub mean: f64,
    /// One in a hundred is worse than this.
    pub p99: f64,
    pub worst: f64,
}

impl Sum {
    pub fn of(all: impl Iterator<Item = f64>) -> Self {
        let mut all: Vec<f64> = all.collect();
        if all.is_empty() { return Self::default() }
        all.sort_by(f64::total_cmp);
        let at = |k: f64| all[((all.len() as f64 * k) as usize).min(all.len() - 1)];
        Self { mean: all.iter().sum::<f64>() / all.len() as f64, p99: at(0.99), worst: at(1.0) }
    }
}

impl Ledger {
    /// Writes down one picture: how long all of it took, and its parts.
    pub fn picture(&mut self, whole: f64, parts: Vec<(&'static str, f64)>) {
        self.pictures.push((whole, parts));
    }
    /// All pictures together.
    pub fn whole(&self) -> Sum {
        Sum::of(self.pictures.iter().map(|p| p.0))
    }
    /// How many took longer than this.
    pub fn over(&self, ms: f64) -> usize {
        self.pictures.iter().filter(|p| p.0 > ms).count()
    }
    /// Each part, the dearest first.
    pub fn parts(&self) -> Vec<(&'static str, Sum)> {
        let mut names: Vec<&'static str> = self.pictures.iter().flat_map(|p| p.1.iter().map(|p| p.0)).collect();
        names.sort_unstable();
        names.dedup();
        let of = |p: &(f64, Vec<(&'static str, f64)>), name| p.1.iter().find(|p| p.0 == name).map_or(0.0, |p| p.1);
        let mut all: Vec<_> = names.into_iter().map(|n| (n, Sum::of(self.pictures.iter().map(|p| of(p, n))))).collect();
        all.sort_by(|a, b| b.1.mean.total_cmp(&a.1.mean));
        all
    }
    /// The worst pictures: which, how long, and what took most of it.
    pub fn worst(&self, many: usize) -> Vec<(usize, f64, Vec<(&'static str, f64)>)> {
        let mut all: Vec<_> = self.pictures.iter().enumerate().collect();
        all.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        all.into_iter().take(many).map(|(n, (whole, parts))| {
            let mut parts = parts.clone();
            parts.sort_by(|a, b| b.1.total_cmp(&a.1));
            parts.truncate(6);
            (n, *whole, parts)
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_counted_only_while_somebody_watches() {
        { let _p = part("before"); }
        assert!(take().is_empty());
        watch(true);
        {
            let _whole = part("whole");
            let _p = part("some");
            count("stones", 2);
            count("stones", 3);
            let began = thread_ms();
            while thread_ms() - began < 1.0 { std::hint::spin_loop() }
        }
        watch(false);
        let got = take();
        assert!(got.len() == 2 && got.iter().all(|p| p.1 >= 0.9), "{got:?}");
        assert!(take().is_empty());
        count("stones", 9);
        assert_eq!(counted(), [("stones", 5)]);
    }

    #[test]
    fn a_ledger_finds_the_dear_part_and_the_bad_picture() {
        let mut l = Ledger::default();
        for n in 0..200 { l.picture(if n == 70 { 9.0 } else { 1.0 }, if n == 70 { vec![("land", 8.0)] } else { vec![("foes", 0.5)] }) }
        assert_eq!((l.over(8.0), l.whole().worst, l.whole().p99), (1, 9.0, 1.0));
        assert_eq!(l.parts()[0].0, "foes");
        assert_eq!((l.worst(1)[0].0, l.worst(1)[0].2[0].0), (70, "land"));
    }
}
