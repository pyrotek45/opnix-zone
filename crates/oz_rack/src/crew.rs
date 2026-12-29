//! Many processors on one patch.
//!
//! Modules that do not listen to one another can play at the same time. The sound thread lays out
//! what there is to do ([`Crew::play`]) and does it itself, with as many hands beside it as were
//! hired: whoever is free takes the next piece all of whose sources are done. Nobody is ever waited
//! for that has nothing in hand, and nothing is locked or allocated, so should every hand be busy
//! elsewhere the sound thread simply plays it all alone.

use std::{
    cell::UnsafeCell,
    hint::spin_loop,
    sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering::{AcqRel, Acquire, Relaxed, Release, SeqCst}}},
    thread::{self, JoinHandle},
};

/// How often to look again before letting others have the processor.
const SPINS: u32 = 400;

/// What has to be done before what.
#[derive(Default)]
pub struct Order {
    pieces: Vec<Piece>,
    /// Pieces ready to be taken, one after another as they become so (and one more: 0 is none yet).
    ready: Vec<AtomicU32>,
}

struct Piece {
    /// How many others have to be done first; how many of them are not.
    after: u32,
    left: AtomicU32,
    before: Vec<u32>,
}

impl Order {
    /// `after[n]`: what piece `n` needs done first, each once and none twice; all of it comes earlier.
    pub fn new(after: &[Vec<usize>]) -> Self {
        let mut pieces: Vec<Piece> = after.iter().map(|a| Piece { after: a.len() as u32, left: AtomicU32::new(0), before: Vec::new() }).collect();
        for (n, a) in after.iter().enumerate() {
            for from in a {
                debug_assert!(*from < n);
                pieces[*from].before.push(n as u32);
            }
        }
        Self { ready: pieces.iter().map(|_| AtomicU32::new(0)).collect(), pieces }
    }
}

/// What is being done just now.
#[derive(Clone, Copy)]
struct Job {
    order: *const Order,
    work: *const (dyn Fn(usize) + Sync),
}

#[derive(Default)]
struct Yard {
    /// Goes up with every job.
    turn: AtomicU32,
    /// There is a job, and `job` may be read by whoever counted themselves in at `inside` first.
    open: AtomicBool,
    inside: AtomicU32,
    quit: AtomicBool,
    job: UnsafeCell<Option<Job>>,
    taken: AtomicU32,
    given: AtomicU32,
    done: AtomicU32,
}

// SAFETY: `job` is written only while the yard is shut and nobody is inside (`Crew::play`), and read
// only by those who are inside while it is open. What it points to outlives that.
unsafe impl Sync for Yard {}
// SAFETY: as above; the pointers in it are never followed outside of a job.
unsafe impl Send for Yard {}

impl Yard {
    fn give(&self, order: &Order, piece: u32) {
        let at = self.given.fetch_add(1, AcqRel) as usize;
        order.ready[at].store(piece + 1, Release);
    }

    fn take(&self, order: &Order) -> Option<usize> {
        loop {
            let at = self.taken.load(Acquire);
            if at >= self.given.load(Acquire) {
                return None;
            }
            if self.taken.compare_exchange_weak(at, at + 1, AcqRel, Relaxed).is_ok() {
                // (Its place was given out a moment before it was put there.)
                loop {
                    let piece = order.ready[at as usize].load(Acquire);
                    if piece > 0 {
                        return Some(piece as usize - 1);
                    }
                    spin_loop();
                }
            }
        }
    }

    /// Takes piece after piece until all are done.
    fn labour(&self, order: &Order, work: &(dyn Fn(usize) + Sync)) {
        let mut idle = 0;
        while self.done.load(Acquire) < order.pieces.len() as u32 {
            let Some(piece) = self.take(order) else {
                idle += 1;
                if idle % SPINS == 0 { thread::yield_now() } else { spin_loop() }
                continue;
            };
            idle = 0;
            work(piece);
            for next in &order.pieces[piece].before {
                if order.pieces[*next as usize].left.fetch_sub(1, AcqRel) == 1 {
                    self.give(order, *next);
                }
            }
            self.done.fetch_add(1, AcqRel);
        }
    }

    fn wait_for_work(&self) {
        let mut seen = 0;
        loop {
            let mut looked = 0;
            while self.turn.load(Acquire) == seen {
                if self.quit.load(Acquire) {
                    return;
                }
                looked += 1;
                if looked < SPINS { spin_loop() } else { thread::park() }
            }
            seen = self.turn.load(Acquire);
            self.inside.fetch_add(1, SeqCst);
            if self.open.load(SeqCst) {
                // SAFETY: the yard is open and this thread counted itself in before it looked, so
                // `play` neither changes the job nor returns to its caller before this is over.
                if let Some(job) = unsafe { *self.job.get() } {
                    let (order, work) = unsafe { (&*job.order, &*job.work) };
                    self.labour(order, work);
                }
            }
            self.inside.fetch_sub(1, SeqCst);
        }
    }
}

/// The hands beside the sound thread.
pub struct Crew {
    yard: Arc<Yard>,
    hands: Vec<JoinHandle<()>>,
}

impl Crew {
    /// Hires so many. `begin` is the first thing each of them does.
    pub fn new(hands: usize, begin: fn()) -> Self {
        let yard = Arc::new(Yard::default());
        let hands = (0..hands)
            .filter_map(|n| {
                let yard = yard.clone();
                thread::Builder::new().name(format!("sound {}", n + 2)).spawn(move || { begin(); yard.wait_for_work() }).ok()
            })
            .collect();
        Self { yard, hands }
    }

    pub fn hands(&self) -> usize {
        self.hands.len()
    }

    /// Does `work` for every piece, each after those it needs, on this thread and the hands. All of
    /// it is done when this returns.
    pub fn play(&self, order: &Order, work: &(dyn Fn(usize) + Sync)) {
        let yard = &*self.yard;
        for (piece, ready) in order.pieces.iter().zip(&order.ready) {
            piece.left.store(piece.after, Relaxed);
            ready.store(0, Relaxed);
        }
        yard.taken.store(0, Relaxed);
        yard.given.store(0, Relaxed);
        yard.done.store(0, Relaxed);
        for (n, piece) in order.pieces.iter().enumerate() {
            if piece.after == 0 {
                yard.give(order, n as u32);
            }
        }
        // SAFETY: the yard is shut and empty since the last job (or there was none), and whoever
        // comes in now leaves again without looking. Only how long it lives is left out of the type.
        unsafe {
            *yard.job.get() = Some(Job { order, work: std::mem::transmute::<*const (dyn Fn(usize) + Sync + '_), *const (dyn Fn(usize) + Sync + 'static)>(work) });
        }
        yard.open.store(true, SeqCst);
        yard.turn.fetch_add(1, SeqCst);
        // (As many as there can be something for.)
        self.hands.iter().take(order.pieces.len().saturating_sub(1)).for_each(|h| h.thread().unpark());
        yard.labour(order, work);
        yard.open.store(false, SeqCst);
        // Whoever is still inside has seen that all is done, or is about to.
        let mut looked = 0u32;
        while yard.inside.load(SeqCst) > 0 {
            looked += 1;
            if looked.is_multiple_of(SPINS) { thread::yield_now() } else { spin_loop() }
        }
    }
}

impl Drop for Crew {
    fn drop(&mut self) {
        self.yard.quit.store(true, SeqCst);
        for hand in self.hands.drain(..) {
            hand.thread().unpark();
            let _ = hand.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_done_once_and_in_order() {
        // A made-up tangle: each needs a few of those before it.
        let after: Vec<Vec<usize>> = (0..200usize).map(|n| { let mut a: Vec<usize> = [n / 2, n.saturating_sub(7), n * 3 / 4].into_iter().filter(|m| *m < n && n % 5 != 0).collect(); a.sort(); a.dedup(); a }).collect();
        let order = Order::new(&after);
        for hands in [0, 1, 3, 7] {
            let crew = Crew::new(hands, || {});
            for _ in 0..500 {
                let (done, clock) = ((0..200).map(|_| AtomicU32::new(0)).collect::<Vec<_>>(), AtomicU32::new(1));
                crew.play(&order, &|n| {
                    assert!(after[n].iter().all(|m| done[*m].load(Acquire) > 0), "{n} came too early");
                    assert_eq!(done[n].swap(clock.fetch_add(1, AcqRel), AcqRel), 0);
                });
                assert!(done.iter().all(|d| d.load(Acquire) > 0));
            }
        }
    }
}
