//! A spring for what is held or worn: it goes to where it should be, and may go a little past.

/// How far something is from its rest, and how fast it is going.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
}

impl Spring {
    /// Goes on for `dt` seconds. `stiffness` sets the speed, `damping` below 1 overshoots a little.
    pub fn update(&mut self, target: f32, stiffness: f32, damping: f32, dt: f32) -> f32 {
        let c = 2.0 * stiffness.sqrt() * damping;
        // A few small steps keep stiff springs stable at low frame rates.
        let steps = 4;
        let h = dt / steps as f32;
        for _ in 0..steps {
            let accel = stiffness * (target - self.value) - c * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }
        self.value
    }
}
