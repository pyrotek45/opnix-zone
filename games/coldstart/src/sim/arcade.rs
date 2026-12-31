//! The two games on the machines that still have power. One button each.

use oz_core::rng::Rng;

/// The most points anybody is believed to have.
pub const MOST: u16 = 999;
/// The field, in dots.
pub const FIELD: (f32, f32) = (64.0, 48.0);

/// Moth: how quickly it falls, how hard it flaps, how fast the walls come, how far apart, and the gap.
const DROPS: f32 = 95.0;
const FLAPS: f32 = -34.0;
const COMES: f32 = 21.0;
const BETWEEN: f32 = 30.0;
const GAP: f32 = 19.0;
/// Where the moth is.
pub const MOTH_AT: f32 = 14.0;
/// Train: the mark it is to stop at, how hard it brakes, and how far off it may stop.
pub const MARK: f32 = 50.0;
const BRAKES: f32 = 30.0;
const OFF_MOST: f32 = 5.0;
/// Seconds it stands there before the next.
const STANDS: f32 = 0.7;

/// One go at one of them.
#[derive(Clone, Debug)]
pub struct Round {
    /// 0 is THE MOTH, 1 is 9:40.
    pub game: u8,
    pub score: u16,
    pub over: bool,
    /// Seconds since it was over; and since it began.
    pub since: f32,
    pub t: f32,
    /// The moth's height and pace; or where the train is, and its pace.
    pub at: f32,
    pub pace: f32,
    /// Walls: how far off, and where the middle of the gap is.
    pub walls: Vec<(f32, f32, bool)>,
    /// The train brakes.
    pub brakes: bool,
    stood: f32,
    begun: bool,
    rng: Rng,
}

impl Round {
    /// Begins one.
    pub fn new(game: u8, seed: u64) -> Self {
        let mut r = Self { game, score: 0, over: false, since: 0.0, t: 0.0, at: if game == 0 { FIELD.1 / 2.0 } else { 0.0 }, pace: if game == 0 { 0.0 } else { 22.0 }, walls: Vec::new(), brakes: false, stood: 0.0, begun: false, rng: Rng::new(seed) };
        if game == 0 { for i in 0..3 { let gap = r.gap(); r.walls.push((60.0 + i as f32 * BETWEEN, gap, false)) } }
        r
    }
    /// What it is called.
    pub fn name(&self) -> &'static str { if self.game == 0 { "THE MOTH" } else { "9:40" } }
    /// What to do, in a few words.
    pub fn about(&self) -> &'static str { if self.game == 0 { "FLAP. MISS THE WALLS." } else { "BRAKE. STOP AT THE LAMP." } }
    fn gap(&mut self) -> f32 { self.rng.range(GAP / 2.0 + 3.0, FIELD.1 - GAP / 2.0 - 3.0) }
    /// A moment of it.
    pub fn step(&mut self, press: bool, dt: f32) {
        self.t += dt;
        if self.over { self.since += dt; return }
        // It waits for whoever plays.
        if !self.begun { self.begun = press; if press && self.game == 0 { self.pace = FLAPS } return }
        if self.game == 0 { self.moth(press, dt) } else { self.train(press, dt) }
    }
    fn moth(&mut self, press: bool, dt: f32) {
        if press { self.pace = FLAPS } else { self.pace += DROPS * dt }
        self.at += self.pace * dt;
        let faster = 1.0 + f32::from(self.score.min(40)) * 0.012;
        for w in &mut self.walls { w.0 -= COMES * faster * dt }
        if self.walls[0].0 < -6.0 { self.walls.remove(0); let far = self.walls.last().map_or(60.0, |w| w.0) + BETWEEN; let gap = self.gap(); self.walls.push((far, gap, false)) }
        for w in &mut self.walls { if !w.2 && w.0 < MOTH_AT - 4.0 { w.2 = true; self.score += 1 } }
        let hits = self.walls.iter().any(|w| (w.0 - MOTH_AT).abs() < 3.4 && (self.at - w.1).abs() > GAP / 2.0 - 1.0);
        if hits || !(0.0..FIELD.1).contains(&self.at) { self.over = true }
    }
    fn train(&mut self, press: bool, dt: f32) {
        if self.stood > 0.0 { self.stood -= dt; if self.stood <= 0.0 { (self.at, self.brakes) = (0.0, false); self.pace = 22.0 + f32::from(self.score.min(60)) * 0.12 + self.rng.range(0.0, 7.0) } return }
        self.brakes |= press;
        if self.brakes { self.pace = (self.pace - BRAKES * dt).max(0.0) }
        self.at += self.pace * dt;
        if self.pace == 0.0 {
            let off = (self.at - MARK).abs();
            if off < OFF_MOST { self.score += if off < 1.0 { 9 } else if off < 2.5 { 5 } else { 2 }; self.stood = STANDS } else { self.over = true }
        } else if self.at > MARK + OFF_MOST * 2.0 { self.over = true }
    }
    /// What somebody would press who has got the hang of it: for whoever tries it out.
    pub fn hint(&self) -> bool {
        if !self.begun { return true }
        if self.game == 0 {
            let next = self.walls.iter().find(|w| w.0 > MOTH_AT - 4.0).map_or(24.0, |w| w.1);
            self.at > next + 3.2 && self.pace > -8.0
        } else { !self.brakes && self.stood <= 0.0 && self.at + self.pace * self.pace / (2.0 * BRAKES) >= MARK - 0.3 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_can_be_played_well_and_end_when_nobody_plays() {
        for game in 0..2 {
            for seed in 0..12 {
                let mut r = Round::new(game, seed);
                for _ in 0..60 * 60 { let p = r.hint(); r.step(p, 1.0 / 60.0); if r.over { break } }
                assert!(r.score > [9, 41][usize::from(game)], "game {game}, seed {seed}: only {}", r.score);
                let mut idle = Round::new(game, seed);
                idle.step(true, 1.0 / 60.0);
                for _ in 0..60 * 20 { idle.step(false, 1.0 / 60.0) }
                assert!(idle.over && idle.score < 3, "game {game} plays by itself");
            }
        }
    }
}
