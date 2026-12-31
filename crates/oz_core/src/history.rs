//! Undo that never forgets: going back and doing something else starts a new branch, and the
//! old one stays there to return to.

/// Steps kept unless told otherwise.
pub const KEEP: usize = 300;

/// One state of the thing being edited.
#[derive(Clone, Debug)]
struct Step<T> {
    state: T,
    parent: Option<usize>,
    /// The branch taken last from here, which is where "redo" goes.
    next: Option<usize>,
    /// Counts up for ever, so a step can be named even after old ones were dropped.
    number: u64,
}

/// A tree of states, with one of them current. The current one may still be changing: it is
/// written down when it is left.
#[derive(Clone, Debug)]
pub struct History<T> {
    steps: Vec<Step<T>>,
    at: usize,
    keep: usize,
    count: u64,
}

/// A step as a list of branches shows it, newest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// For [`History::go`].
    pub number: u64,
    /// The step it came from.
    pub parent: Option<u64>,
    /// Which column to draw it in; 0 is the branch that is current.
    pub lane: usize,
    /// It is the current one.
    pub here: bool,
    /// It lies between the beginning and the current one.
    pub on_path: bool,
}

impl<T: Clone> History<T> {
    /// Starts with one state and nothing to undo.
    pub fn new(state: T) -> Self {
        Self::keeping(state, KEEP)
    }

    /// The same, with room for `keep` steps.
    pub fn keeping(state: T, keep: usize) -> Self {
        Self { steps: vec![Step { state, parent: None, next: None, number: 0 }], at: 0, keep: keep.max(2), count: 0 }
    }

    /// Call before a change, with the state as it is now: a new step begins, as a branch of its
    /// own if this one was left before.
    pub fn begin(&mut self, now: &T) {
        self.steps[self.at].state = now.clone();
        self.count += 1;
        let new = self.steps.len();
        self.steps[self.at].next = Some(new);
        self.steps.push(Step { state: now.clone(), parent: Some(self.at), next: None, number: self.count });
        self.at = new;
        while self.steps.len() > self.keep { self.forget() }
    }

    /// Forgets the step just begun, when nothing came of it: its state is as before.
    pub fn take_back(&mut self) {
        let last = self.steps.len() - 1;
        if self.at != last { return }
        let Some(p) = self.steps[last].parent else { return };
        self.steps.pop();
        self.at = p;
        self.steps[p].next = self.steps.iter().rposition(|s| s.parent == Some(p));
    }

    /// Is there anything before this?
    pub fn can_undo(&self) -> bool {
        self.steps[self.at].parent.is_some()
    }

    /// Is there anything after this?
    pub fn can_redo(&self) -> bool {
        self.steps[self.at].next.is_some()
    }

    /// One step back: gives the state to show instead of `now`.
    pub fn undo(&mut self, now: &T) -> Option<T> {
        let to = self.steps[self.at].parent?;
        Some(self.jump(now, to))
    }

    /// One step on, along the branch that was taken last.
    pub fn redo(&mut self, now: &T) -> Option<T> {
        let to = self.steps[self.at].next?;
        Some(self.jump(now, to))
    }

    /// Straight to a step, on whatever branch it is.
    pub fn go(&mut self, now: &T, number: u64) -> Option<T> {
        let to = self.steps.iter().position(|s| s.number == number)?;
        (to != self.at).then(|| self.jump(now, to))
    }

    fn jump(&mut self, now: &T, to: usize) -> T {
        self.steps[self.at].state = now.clone();
        self.at = to;
        // "Redo" from anywhere on the way leads here again.
        let mut i = to;
        while let Some(p) = self.steps[i].parent {
            self.steps[p].next = Some(i);
            i = p;
        }
        self.steps[to].state.clone()
    }

    /// The state of a step and of the one before it. `now` stands in for the current one.
    pub fn look<'a>(&'a self, now: &'a T, number: u64) -> Option<(&'a T, Option<&'a T>)> {
        let state = |i: usize| if i == self.at { now } else { &self.steps[i].state };
        let i = self.steps.iter().position(|s| s.number == number)?;
        Some((state(i), self.steps[i].parent.map(state)))
    }

    /// How many ends there are; more than one means something was undone and done differently.
    pub fn branches(&self) -> usize {
        self.steps.iter().filter(|s| s.next.is_none()).count()
    }

    /// Every step, newest first, each in the lane of its branch.
    pub fn rows(&self) -> Vec<Row> {
        let mut path = vec![false; self.steps.len()];
        let mut i = Some(self.at);
        while let Some(k) = i { path[k] = true; i = self.steps[k].parent }
        // The current branch goes on along `next` to its end, all in lane 0.
        let mut lane = vec![usize::MAX; self.steps.len()];
        let mut i = Some(0);
        while let Some(k) = i { lane[k] = 0; i = self.steps[k].next }
        let mut lanes = 0;
        for first in 0..self.steps.len() {
            if lane[first] != usize::MAX { continue }
            lanes += 1;
            let mut i = Some(first);
            while let Some(k) = i { lane[k] = lanes; i = self.steps[k].next }
        }
        (0..self.steps.len()).rev().map(|k| Row { number: self.steps[k].number, parent: self.steps[k].parent.map(|p| self.steps[p].number), lane: lane[k], here: k == self.at, on_path: path[k] }).collect()
    }

    /// Drops the oldest step that nobody stands on: first the ends of old branches, then the beginning.
    fn forget(&mut self) {
        let mut path = vec![false; self.steps.len()];
        let mut i = Some(self.at);
        while let Some(k) = i { path[k] = true; i = self.steps[k].parent }
        let parent: Vec<bool> = { let mut p = vec![false; self.steps.len()]; for s in &self.steps { if let Some(k) = s.parent { p[k] = true } } p };
        let gone = (0..self.steps.len()).find(|k| !path[*k] && !parent[*k]).unwrap_or(0);
        let before = self.steps[gone].parent;
        self.steps.remove(gone);
        let moved = |i: usize| if i > gone { i - 1 } else { i };
        for s in &mut self.steps {
            s.parent = s.parent.filter(|p| *p != gone).map(moved);
            s.next = s.next.filter(|p| *p != gone).map(moved);
        }
        self.at = moved(self.at);
        // A branch that lost its end leads into another one, if there is one.
        if let Some(p) = before.map(moved) && self.steps[p].next.is_none() {
            self.steps[p].next = self.steps.iter().rposition(|s| s.parent == Some(p));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A number being edited, with its history.
    struct Desk(i32, History<i32>);
    impl Desk {
        fn set(&mut self, v: i32) { self.1.begin(&self.0); self.0 = v }
        fn undo(&mut self) -> bool { self.1.undo(&self.0).map(|v| self.0 = v).is_some() }
        fn redo(&mut self) -> bool { self.1.redo(&self.0).map(|v| self.0 = v).is_some() }
        fn go(&mut self, n: u64) -> bool { self.1.go(&self.0, n).map(|v| self.0 = v).is_some() }
    }

    #[test]
    fn going_back_and_doing_something_else_keeps_both() {
        let mut d = Desk(0, History::new(0));
        for v in 1..=3 { d.set(v) }
        assert!(d.undo() && d.undo() && d.0 == 1);
        d.set(10);
        d.set(11);
        assert_eq!((d.1.branches(), d.redo()), (2, false));
        assert!(d.go(3) && d.0 == 3, "the first branch is still there");
        assert!(d.undo() && d.undo() && d.0 == 1);
        assert!(d.redo() && d.0 == 2, "redo follows the branch used last");
        assert!(d.go(5) && d.0 == 11 && d.undo() && d.0 == 10);
        assert!(!d.go(99));
        let rows = d.1.rows();
        assert_eq!(rows.len(), 6);
        assert!(rows.windows(2).all(|w| w[0].number > w[1].number));
        assert!(rows.iter().filter(|r| r.on_path).all(|r| r.lane == 0));
        assert_eq!(rows.iter().filter(|r| r.lane == 1).count(), 2);
    }

    #[test]
    fn a_step_can_go_on_changing_until_it_is_left() {
        let mut d = Desk(0, History::new(0));
        d.set(1);
        d.0 = 2;
        d.0 = 3;
        assert_eq!(d.1.look(&d.0, 1), Some((&3, Some(&0))));
        assert!(d.undo() && d.0 == 0 && d.redo() && d.0 == 3);
    }

    #[test]
    fn a_step_that_came_to_nothing_leaves_no_trace() {
        let mut d = Desk(0, History::new(0));
        d.set(1);
        d.undo();
        d.1.begin(&d.0);
        d.1.take_back();
        assert_eq!((d.1.rows().len(), d.redo(), d.0), (2, true, 1));
        d.undo();
        d.1.take_back();
        assert_eq!(d.1.rows().len(), 2, "only the newest can be taken back");
    }

    #[test]
    fn it_stays_small_and_in_order() {
        let mut d = Desk(0, History::keeping(0, 20));
        for v in 1..400 {
            d.set(v);
            if v % 7 == 0 { for _ in 0..3 { d.undo(); } }
            if v % 11 == 0 { let all = d.1.rows(); d.go(all[(v as usize * 5) % all.len()].number); }
            let rows = d.1.rows();
            assert!(rows.len() <= 20 && rows.iter().filter(|r| r.here).count() == 1);
            assert!(rows.iter().all(|r| r.parent.is_none_or(|p| p < r.number && rows.iter().any(|q| q.number == p))));
            assert_eq!(rows.iter().filter(|r| r.parent.is_none()).count(), 1, "one beginning");
        }
        let mut n = 0;
        while d.undo() { n += 1 }
        while d.redo() { n -= 1 }
        assert!(n <= 0);
    }
}
