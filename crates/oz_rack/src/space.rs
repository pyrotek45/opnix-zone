//! Sound in a room, heard by one person. Every loudspeaker reaches the ears straight and off
//! each wall, a little later at the far ear, duller from behind or through a wall, and feeds the
//! room's own ringing, which is long in a bare room and short in one full of sofas and foam.

use crate::{
    BLOCK, Buf,
    dsp::{Hall, Line, One, pole},
};

const SOUND: f32 = 343.0;
/// Straight, and off four walls, floor and ceiling.
const PATHS: usize = 7;

/// Where somebody listens from. Metres; the room is centred on the origin with its floor at 0.
#[derive(Clone, Copy, Debug)]
pub struct Ears {
    pub at: [f32; 3],
    /// Points out of the right ear.
    pub right: [f32; 3],
    pub ahead: [f32; 3],
}

impl Default for Ears {
    fn default() -> Self {
        Self { at: [0.0, 1.6, 0.0], right: [1.0, 0.0, 0.0], ahead: [0.0, 0.0, -1.0] }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub size: [f32; 3],
    /// 0 bare concrete, 1 padded all over.
    pub soft: f32,
}

impl Default for Room {
    fn default() -> Self {
        Self { size: [8.0, 3.2, 7.0], soft: 0.35 }
    }
}

impl Room {
    /// Seconds until the ringing has fallen 60 dB (Sabine's rule).
    pub fn ring(&self) -> f32 {
        let [w, h, d] = self.size;
        let skin = 2.0 * (w * h + w * d + h * d);
        (0.161 * w * h * d / (skin * (0.06 + 0.5 * self.soft.clamp(0.0, 1.0)))).clamp(0.08, 4.0)
    }
    pub fn holds(&self, at: [f32; 3]) -> bool {
        at[0].abs() < self.size[0] * 0.5 && at[2].abs() < self.size[2] * 0.5 && at[1] < self.size[1] && at[1] > -0.5
    }
}

/// Where a thing that makes sound stands.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stand {
    pub at: [f32; 3],
    /// The way it faces; zero sounds the same all round.
    pub face: [f32; 3],
    /// 0 clear, 1 something solid between it and the ears.
    pub hidden: f32,
}

#[derive(Clone, Copy, Default)]
struct Path {
    delay: [f32; 2],
    gain: [f32; 2],
}

/// One thing that makes sound, on its way to two ears.
pub struct Voice {
    line: Line,
    now: [Path; PATHS],
    dull: [One; 2],
    wall: [One; 2],
    cut: f32,
    fresh: bool,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Voice {
    pub fn new(sr: f32) -> Self {
        Self { line: Line::seconds(0.3, sr), now: [Path::default(); PATHS], dull: [One(0.0); 2], wall: [One(0.0); 2], cut: 16_000.0, fresh: true }
    }

    fn paths(stand: &Stand, ears: &Ears, room: &Room, sr: f32) -> ([Path; PATHS], f32) {
        let [w, h, d] = room.size.map(|s| s * 0.5);
        let p = stand.at;
        let inside = room.holds(p) && room.holds(ears.at);
        let images = [
            p,
            [2.0 * w - p[0], p[1], p[2]],
            [-2.0 * w - p[0], p[1], p[2]],
            [p[0], p[1], 2.0 * d - p[2]],
            [p[0], p[1], -2.0 * d - p[2]],
            [p[0], -p[1], p[2]],
            [p[0], 4.0 * h - p[1], p[2]],
        ];
        let bounce = 0.75 * (1.0 - 0.85 * room.soft.clamp(0.0, 1.0));
        let mut out = [Path::default(); PATHS];
        let mut cut = 16_000.0;
        for (n, (image, path)) in images.iter().zip(&mut out).enumerate() {
            let v = sub(*image, ears.at);
            let far = dot(v, v).sqrt().max(0.05);
            let side = dot(v, ears.right) / far;
            let ahead = dot(v, ears.ahead) / far;
            // A metre away is full level; nearer grows only a little, so nobody is hurt.
            let mut gain = 1.0 / far.max(0.6);
            // Cabinets beam: behind one is quieter. (Mirrored sound left it some other way.)
            let facing = dot(stand.face, stand.face);
            if facing > 0.1 && n == 0 {
                let off = -dot(v, stand.face) / far;
                gain *= 0.62 + 0.38 * off;
                cut *= 0.35 + 0.65 * (off * 0.5 + 0.5);
            }
            if n > 0 {
                gain *= if inside { bounce } else { 0.0 };
            } else {
                gain *= 1.0 - 0.6 * stand.hidden;
                cut *= (1.0 - 0.8 * stand.hidden) * (0.72 + 0.28 * ahead);
                if !inside && room.holds(p) != room.holds(ears.at) {
                    gain *= 0.35;
                    cut = cut.min(700.0);
                }
            }
            for ear in 0..2 {
                let toward = if ear == 0 { -side } else { side };
                path.gain[ear] = gain * (0.68 + 0.32 * toward);
                // The far ear hears it up to two thirds of a millisecond later.
                path.delay[ear] = (far / SOUND + 0.00033 * (1.0 - toward)) * sr;
            }
        }
        (out, cut.clamp(200.0, 16_000.0))
    }

    /// Adds what the ears get to `out`, and what the room gets to `send`.
    pub fn run(&mut self, air: &Buf, stand: &Stand, ears: &Ears, room: &Room, sr: f32, out: &mut [Buf; 2], send: &mut Buf) {
        let (goal, cut) = Self::paths(stand, ears, room, sr);
        if self.fresh {
            self.now = goal;
            for p in &mut self.now {
                p.gain = [0.0; 2];
            }
            self.cut = cut;
            self.fresh = false;
        }
        // Somebody sat down across the room or a speaker was put elsewhere: start again quietly
        // instead of sliding there.
        for (now, goal) in self.now.iter_mut().zip(&goal) {
            if (now.delay[0] - goal.delay[0]).abs() > 0.004 * sr {
                *now = Path { delay: goal.delay, gain: [0.0; 2] };
            }
        }
        self.cut += (cut - self.cut) * 0.02;
        let k = pole(self.cut, sr);
        // Walls take the top off.
        let kw = pole(4500.0 - 2800.0 * room.soft, sr);
        // A walk moves the gains and delays along smoothly (and bends the pitch as it should).
        const EASE: f32 = 0.0175;
        const MOST: f32 = 0.012 * BLOCK as f32;
        const EACH: f32 = 1.0 / BLOCK as f32;
        for s in 0..BLOCK {
            self.line.push(air[s]);
            send[s] += air[s] * 0.2;
        }
        for ear in 0..2 {
            let (mut near, mut far) = ([0.0; BLOCK], [0.0; BLOCK]);
            for (n, (now, goal)) in self.now.iter_mut().zip(&goal).enumerate() {
                let (gain, back) = (now.gain[ear], now.delay[ear]);
                let (louder, later) = (goal.gain[ear] - gain, goal.delay[ear] - back);
                // (The last hundredth of a frame is not worth sliding for.)
                now.gain[ear] = if louder.abs() < 1e-5 { goal.gain[ear] } else { gain + louder * EASE };
                now.delay[ear] = if later.abs() < 0.002 { back } else { back + (later * EASE).clamp(-MOST, MOST) };
                if gain != 0.0 || now.gain[ear] != 0.0 {
                    self.line.add(back, (now.delay[ear] - back) * EACH, gain, (now.gain[ear] - gain) * EACH, if n == 0 { &mut near } else { &mut far });
                }
            }
            for s in 0..BLOCK {
                out[ear][s] += self.dull[ear].lp(near[s], k) + self.wall[ear].lp(far[s], kw);
            }
        }
    }
}

/// The ringing of the room itself.
pub struct Ring {
    hall: Hall,
    seconds: f32,
    size: f32,
}

impl Ring {
    pub fn new(sr: f32) -> Self {
        Self { hall: Hall::new(sr), seconds: 0.4, size: 0.3 }
    }
    pub fn run(&mut self, send: &Buf, room: &Room, inside: bool, out: &mut [Buf; 2]) {
        self.seconds += (room.ring() - self.seconds) * 0.002;
        let [w, h, d] = room.size;
        self.size += (((w * h * d).cbrt() / 16.0).clamp(0.12, 1.0) - self.size) * 0.0005;
        let level = if inside { 0.55 } else { 0.05 } * (self.seconds * 0.7).sqrt().min(1.0);
        for s in 0..BLOCK {
            let [l, r] = self.hall.run(send[s], send[s] * 0.94, self.size, self.seconds, 7000.0 - 4000.0 * room.soft);
            out[0][s] += l * level;
            out[1][s] += r * level;
        }
    }
}
