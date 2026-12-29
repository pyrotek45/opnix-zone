//! Guitars, what they are plugged into, and the pedals on the floor between.

use super::{kit::*, outboard::Shift, units::{Curve, Hold, Tone, db, gain, level}};

/// What makes one amplifier different from another.
struct Valves {
    /// How far GAIN goes, how many valves it goes through and how lopsided they are.
    push: f32,
    stages: usize,
    lean: f32,
    /// Bass taken away before the valves, so a wall of gain stays tight.
    tight: f32,
    /// The cabinet: where it starts and stops, and the bark in the middle.
    low: f32,
    high: f32,
    bark: (f32, f32),
    loud: f32,
    extra: Extra,
}

#[derive(Clone, Copy, PartialEq)]
enum Extra {
    Shake,
    Bite,
    Chorus,
    Deep,
}

const GLASS: Valves = Valves { push: 14.0, stages: 1, lean: 0.12, tight: 40.0, low: 70.0, high: 5400.0, bark: (2600.0, 0.5), loud: 1.0, extra: Extra::Shake };
const TWEED: Valves = Valves { push: 34.0, stages: 2, lean: 0.35, tight: 60.0, low: 85.0, high: 4300.0, bark: (1500.0, 0.7), loud: 1.0, extra: Extra::Bite };
const STACK: Valves = Valves { push: 46.0, stages: 2, lean: 0.25, tight: 130.0, low: 75.0, high: 4600.0, bark: (2300.0, 1.0), loud: 1.7, extra: Extra::Bite };
const NIGHT: Valves = Valves { push: 62.0, stages: 3, lean: 0.18, tight: 210.0, low: 62.0, high: 5000.0, bark: (3000.0, 0.8), loud: 1.7, extra: Extra::Deep };
const FRIDGE: Valves = Valves { push: 26.0, stages: 1, lean: 0.3, tight: 20.0, low: 36.0, high: 3600.0, bark: (800.0, 0.4), loud: 1.8, extra: Extra::Deep };
const BEDROOM: Valves = Valves { push: 42.0, stages: 1, lean: 0.45, tight: 110.0, low: 130.0, high: 3600.0, bark: (1900.0, 1.1), loud: 0.6, extra: Extra::Bite };
const COLD: Valves = Valves { push: 8.0, stages: 1, lean: 0.0, tight: 30.0, low: 65.0, high: 7000.0, bark: (3400.0, 0.35), loud: 1.1, extra: Extra::Chorus };

/// GAIN, BASS, MIDDLE, TREBLE, whatever is special about it, REVERB, VOLUME; in; line out.
fn amplifier(mk: &Make, a: Valves) -> Run {
    let sr = mk.sr;
    let (mut tight, mut tone, mut dc, mut cab, mut bark, mut hall, mut w) = (One(0.0), [Tone::default(); 3], [Dc::default(); 3], [Svf::default(); 3], Tone::default(), Hall::new(sr), Phase(0.0));
    let (mut line, mut before, mut sag, mut v, mut smooth) = (Line::seconds(0.03, sr), 0.0f32, One(0.0), 0.0f32, One(0.0));
    let (gt, gl, gh, gb) = (pole(a.tight, sr), svf_g(a.low, sr), svf_g(a.high, sr), svf_g(a.bark.0, sr));
    let (give_in, dull, tones, turn, lean) = (glide(0.06, sr), pole(9000.0, sr), [140.0, 650.0, 2400.0].map(|f| svf_g(f, sr)), match a.extra { Extra::Chorus => 0.6, _ => 5.4 } / sr, soft(a.lean));
    Box::new(move |io| {
        let push = gain(io.p[0] * a.push) * 0.16;
        let level = io.p[6] * io.p[6];
        // (The hotter it runs the more it makes up by itself.)
        let even = 5.0 / (1.0 + io.p[0] * a.push * 0.045);
        let [bass, middle, treble] = [1, 2, 3].map(|n| gain(io.p[n]) - 1.0);
        for s in 0..BLOCK {
            let x = io.i(0, s);
            let x = tight.hp(x, gt) + x * 0.05;
            // The power supply gives in a little when it is pushed.
            let give = 1.0 - 0.3 * sag.lp((x.abs() * push).min(1.0), give_in);
            let mut y = 0.0;
            // Twice for each frame: valves make overtones the rate has no room for.
            for half in [(x + before) * 0.5, x] {
                let mut z = half * push * give;
                for n in 0..a.stages { z = soft(z * if n == 0 { 1.0 } else { 2.4 } + a.lean) - lean; if n + 1 < a.stages { z = dc[n].run(z) } }
                y += z * 0.5;
            }
            before = x;
            let y = smooth.lp(y, dull) * even;
            let t = tone[0].run([y, 0.0], Curve::Low, tones[0], bass, 1.5);
            let t = tone[1].run(t, Curve::Bell, tones[1], middle, 1.4);
            let mut y = tone[2].run(t, Curve::High, tones[2], treble, 1.4)[0];
            let e = io.p[4];
            w.step(turn);
            match a.extra {
                Extra::Shake => y *= 1.0 - e * (0.5 + 0.5 * w.sin()),
                Extra::Bite => { let q = bark.run([y, 0.0], Curve::Bell, gb, a.bark.1 + e * 2.0, 0.8)[0]; y = q }
                Extra::Deep => y += cab[2].run(y, gl, 0.5).bp * e * 0.9,
                Extra::Chorus => { line.push(y); y = mix(y, y * 0.7 + line.read((0.007 + 0.0022 * w.sin()) * sr) * 0.7, e) }
            }
            let y = cab[0].run(y, gl, 1.1).hp;
            let y = cab[1].run(y, gh, 1.0);
            let y = y.lp + y.bp * 0.12 * a.bark.1;
            let r = hall.run(y, y, 0.25, 1.9, 4200.0);
            let y = dc[2].run(y + (r[0] + r[1]) * 0.45 * io.p[5]);
            io.o(0, s, soft(y * 0.14) / 0.14 * level * 1.6);
            io.air[s] = soft(y * 0.2 * level * 1.9) * a.loud;
            v = (y.abs() * 0.2).max(v * 0.9997);
        }
        io.leds[0] = 0.35 + v.min(0.65);
    })
}

fn panel(extra: &'static str, start: f32, gained: f32) -> Vec<Ctl> {
    vec![led("ON", Tint::Red), amt("GAIN", gained), db("BASS", -15.0, 15.0, 2.0), db("MIDDLE", -15.0, 15.0, 0.0), db("TREBLE", -15.0, 15.0, 2.0), amt(extra, start), amt("REVERB", 0.15), amt("VOLUME", 0.6), inp("IN"), out("LINE")]
}

// ---- Guitars ----------------------------------------------------------------------------------

const MODES: [&[f32]; 4] = [&[0.0, 2.0, 3.0, 5.0, 7.0, 8.0, 10.0], &[0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0], &[0.0, 3.0, 5.0, 6.0, 7.0, 10.0, 12.0], &[0.0, 2.0, 3.0, 5.0, 7.0, 9.0, 10.0]];

fn degree(mode: usize, n: i32) -> f32 {
    let m = MODES[mode.min(3)];
    m[n.rem_euclid(7) as usize] + 12.0 * n.div_euclid(7) as f32
}

struct String_ {
    line: Line,
    long: f32,
    bright: One,
    pick: f32,
    /// How hard, how long ago, how long until it is struck.
    vel: f32,
    t: f32,
    wait: f32,
    next: f32,
    off: f32,
    /// For how long it has all but stood still.
    faint: f32,
}

/// Six strings (or four), struck by pads, by a voltage, or by themselves in time.
fn guitar(mk: &Make, bass: bool) -> Run {
    let sr = mk.sr;
    let mut st: [String_; 6] = std::array::from_fn(|_| String_ { line: Line::seconds(0.05, sr), long: 200.0, bright: One(0.0), pick: 0.0, vel: 0.0, t: 99.0, wait: -1.0, next: 200.0, off: 0.0, faint: 0.0 });
    let (mut n, mut e, mut pick, mut body, mut held, mut last, mut dc, mut turn) = (Noise::new(mk.seed), Edge::default(), Tone::default(), Tone::default(), None::<i32>, -1i64, Dc::default(), 0usize);
    let low = if bass { -32.0 } else { -20.0 };
    // KEY, SCALE, PLAY, STRUM, MUTE, TONE, SPREAD, LEVEL, SPEAK
    Box::new(move |io| {
        let (mode, play) = (io.sw(1), io.sw(2));
        let strike = |st: &mut [String_; 6], semis: f32, chord: bool, vel: f32, up: bool, spread: f32, turn: &mut usize| {
            let minor = [0, 1, 2, 3, 4, 5, 6].into_iter().map(|k| degree(mode, k)).any(|v| v == 3.0);
            let shape: &[f32] = match (bass, chord, play) {
                (true, ..) | (_, false, _) => &[0.0],
                (_, _, 0) => &[0.0, 7.0, 12.0],
                (_, _, 1) if minor => &[0.0, 7.0, 12.0, 15.0, 19.0, 24.0],
                (_, _, 1) => &[0.0, 7.0, 12.0, 16.0, 19.0, 24.0],
                _ => &[0.0, 7.0, 14.0, 15.0, 19.0, 22.0],
            };
            let single = shape.len() == 1;
            for (k, s) in shape.iter().enumerate() {
                let q = if single { *turn = (*turn + 1) % 6; *turn } else { k };
                let hz = 261.63 * ((semis + s) / 12.0).two();
                st[q].next = (sr / hz.clamp(28.0, 2400.0)).max(8.0);
                st[q].vel = vel * if single { 1.0 } else { 0.75 };
                st[q].wait = if single { 0.0 } else { (if up { shape.len() - 1 - k } else { k }) as f32 * spread * 0.028 };
            }
            if single { for (q, s) in st.iter_mut().enumerate() { if q != *turn { s.off = s.off.max(12.0) } } } else { for s in &mut st[shape.len()..] { s.off = 20.0 } }
        };
        let root = low + io.p[0];
        for note in io.notes {
            let k = note.note as i32;
            if note.on {
                // The lower pads are chords, the upper ones single notes for a tune above them.
                let chord = k < 8;
                held = Some(k);
                last = (io.beat_at(0) * 4.0 + 1e-6).down() as i64;
                strike(&mut st, root + if chord { degree(mode, k) } else { 12.0 + degree(mode, k - 8) }, chord, 0.45 + note.vel * 0.55, false, io.p[6], &mut turn);
            } else if held == Some(k) {
                held = None;
                if !bass { for s in &mut st { s.off = s.off.max(3.5) } } else { for s in &mut st { s.off = s.off.max(14.0) } }
            }
        }
        // While a pad is held it can keep playing in time.
        if io.sw(3) > 0 && let Some(k) = held && io.beat.playing {
            let now = (io.beat_at(0) * 4.0 + 1e-6).down() as i64;
            if now != last {
                last = now;
                let at = now.rem_euclid(16) as usize;
                let hit = [b"x.x.x.x.x.x.x.x.", b"x..xx.x.x..xx.x.", b"..x...x...x...x.", b"xxxxxxxxxxxxxxxx", b"x..x..x...x.x..."][io.sw(3) - 1][at] == b'x';
                if hit { strike(&mut st, root + if k < 8 { degree(mode, k) } else { 12.0 + degree(mode, k - 8) }, k < 8, if at.is_multiple_of(4) { 0.95 } else { 0.7 }, at % 4 == 2, io.p[6], &mut turn) }
            }
        }
        let mute = io.p[4];
        let dull = 0.5 - 0.46 * (1.0 - mute).min(1.0) * if bass { 0.8 } else { 1.0 };
        let ring = if bass { 5.5 } else { 4.2 } * (1.0 - mute * 0.965);
        let (per, cut, wood) = (1.0 / sr, svf_g(if bass { 700.0 } else { 1600.0 } + io.p[5] * 2400.0, sr), svf_g(210.0, sr));
        let keep = |q: &String_| (-(6.9 / ring + q.off) * q.long * per).fade();
        let mut keeps: [f32; 6] = std::array::from_fn(|n| keep(&st[n]));
        for s in 0..BLOCK {
            if e.rise(io.i(1, s)) { strike(&mut st, low + 20.0 + io.i(0, s) * 12.0 + if bass { -12.0 } else { 0.0 }, io.sw(2) != 3, 0.85, false, io.p[6], &mut turn); keeps = std::array::from_fn(|n| keep(&st[n])) }
            let mut y = 0.0;
            for (q, hold) in st.iter_mut().zip(&mut keeps) {
                if q.wait >= 0.0 {
                    q.wait -= per;
                    if q.wait < 0.0 { q.long = q.next; q.t = 0.0; q.off = 0.0; q.pick = 1.0; q.faint = 0.0; *hold = keep(q) }
                }
                if q.t > 14.0 { continue }
                q.t += per;
                // A pick is a short scratch, darker when it is soft.
                let scratch = if q.t * sr < q.long { n.next() * q.vel } else { 0.0 };
                q.pick = q.bright.lp(scratch, 0.25 + q.vel * 0.5);
                let old = q.line.read(q.long - 1.5);
                let older = q.line.read(q.long - 0.5);
                let z = (old * (1.0 - dull) + older * dull) * *hold + q.pick;
                q.line.push(z);
                q.faint = if z.abs() > 1e-5 { 0.0 } else { q.faint + per };
                if q.faint > 0.05 { q.t = 99.0 }
                y += z - q.line.read(q.long * if io.p[5] > 0.5 { 0.13 } else { 0.31 }) * 0.6;
            }
            let y = pick.run([y, 0.0], Curve::Bell, cut, 0.5 + io.p[5] * 1.3, 0.9)[0];
            let y = dc.run(y) * io.p[7];
            io.o(0, s, soft(y * 0.5) * 7.0);
            io.air[s] = soft(body.run([y, 0.0], Curve::Low, wood, 0.8, 0.9)[0] * 0.5) * 0.8 * io.p[8];
        }
        let v = io.outs[0].iter().fold(0.0f32, |m, v| m.max(v.abs()));
        io.led(0, v * 0.25);
    })
}

// ---- Pedals -----------------------------------------------------------------------------------

/// One in, one out, and a switch for the foot that never clicks.
fn pedal(mk: &Make, mut f: impl FnMut(&mut Io, usize, f32) -> f32 + Send + 'static) -> Run {
    let (mut on, k) = (One(1.0), glide(0.006, mk.sr));
    Box::new(move |io| {
        for s in 0..BLOCK {
            let x = io.i(0, s);
            let y = f(io, s, x);
            io.o(0, s, mix(x, y, on.lp(io.p[0], k)));
        }
        io.led(0, io.p[0]);
    })
}

/// What it is called on the floor, and which box it is.
const FLOOR: &[(&str, &str, &str)] = &[("p_drive", "drive", "DRIVE PEDAL"), ("p_echo", "delay", "ECHO PEDAL"), ("p_tape", "tapeecho", "TAPE ECHO UNIT"), ("p_room", "reverb", "REVERB PEDAL"), ("p_chorus", "chorus", "CHORUS PEDAL"), ("p_phaser", "phaser", "PHASER PEDAL"), ("p_loop", "looper", "LOOP STATION")];

pub fn all() -> Vec<Def> {
    let lit = led("", Tint::Red);
    let on = tog("ON", true);
    let (i, o) = (inp("IN"), out("OUT"));
    let strum: &[&str] = &["OFF", "1/8", "ROCK", "OFFBEAT", "1/16", "SYNCO"];
    let axe = |name: &'static [&'static str], s: u8| vec![led("", Tint::Amber), semi("KEY", 12.0), sw("SCALE", &["MINOR", "MAJOR", "BLUES", "DORIAN"], 0), sw("PLAY", name, s), sw("STRUM", strum, 0), amt("MUTE", 0.0), amt("TONE", 0.5), amt("STRUM TIME", 0.35), knob("LEVEL", 0.0, 1.5, 0.9), amt("ACOUSTIC", 0.3), inp("PITCH"), inp("GATE"), out("OUT"), Ctl::Pads { n: 16 }];
    let mut list = vec![
        def("guitar", "ELECTRIC GUITAR", Amp, "Plug it into an amplifier. The lower eight pads are chords in your key, the upper eight single notes; hold one with STRUM on and it plays along. MUTE is the edge of your hand.", &axe(&["POWER", "FULL", "RICH", "NOTES"], 0), |mk| guitar(mk, false)).deck(7.4, 11.4),
        def("bassguitar", "BASS GUITAR", Amp, "Four thick strings. The same sixteen pads, an octave down and one note at a time. Hold a pad with STRUM on for a line that never tires.", &axe(&["FINGERS", "PICK"], 0), |mk| guitar(mk, true)).deck(7.4, 11.4),
        def("amp_clean", "GLASS COMBO", Amp, "Clean, bright and wet with reverb. SHAKE is its tremolo. Loved by surfers and by people who cry in bars.", &panel("SHAKE", 0.0, 0.35), |mk| amplifier(mk, GLASS)).deck(9.4, 3.4),
        def("amp_tweed", "TWEED COMBO", Amp, "Small, old, and breaks up as soon as you mean it. BITE opens the middle.", &panel("BITE", 0.4, 0.55), |mk| amplifier(mk, TWEED)).deck(9.4, 3.4),
        def("amp_stack", "WALL OF SOUND", Amp, "A head on two cabinets, taller than you are. Everything on it goes to the end.", &panel("BITE", 0.5, 0.6), |mk| amplifier(mk, STACK)).deck(9.4, 3.4),
        def("amp_night", "NIGHT HEAD", Amp, "Three valves too many. Tight, low and enormous; DEEP moves the furniture. Put a gate in front.", &panel("DEEP", 0.5, 0.65), |mk| amplifier(mk, NIGHT)).deck(9.4, 3.4),
        def("amp_bass", "BIG BASS RIG", Amp, "Eight speakers in a box the size of a fridge, and about as heavy.", &panel("DEEP", 0.4, 0.3), |mk| amplifier(mk, FRIDGE)).deck(9.4, 3.4),
        def("amp_small", "BEDROOM AMP", Amp, "One tiny angry speaker. Half of the great riffs were written on one of these after midnight.", &panel("BITE", 0.6, 0.5), |mk| amplifier(mk, BEDROOM)).deck(8.4, 3.4),
        def("amp_cold", "COLD CHORUS COMBO", Amp, "No valves at all: clean as ice, with a chorus made of mist.", &panel("CHORUS", 0.7, 0.3), |mk| amplifier(mk, COLD)).deck(9.4, 3.4),
        def("amp_spin", "SPINNING CABINET", Amp, "A wooden wardrobe with a horn that turns. Every organ wants one; guitars do too. FAST takes a moment to get there.", &[
            led("HORN", Tint::Amber), sw("SPEED", &["STOP", "SLOW", "FAST"], 1), amt("DRIVE", 0.35), amt("HORN", 0.55), amt("VOLUME", 0.6), i, inp("FAST"), out("MIC L"), out("MIC R"),
        ], |mk| {
            let sr = mk.sr;
            let (mut a, mut b, mut va, mut vb, mut f, mut l, mut cab) = (Phase(0.0), Phase(0.4), 0.8f32, 0.7f32, Svf::default(), [Line::seconds(0.01, sr), Line::seconds(0.01, sr)], [Svf::default(); 2]);
            Box::new(move |io| for s in 0..BLOCK {
                let (wa, wb) = [(0.0, 0.0), (0.8, 0.7), (6.7, 5.9)][if io.i(1, s) > 1.0 { 2 } else { io.sw(0) }];
                va += (wa - va) * glide(0.5, sr);
                vb += (wb - vb) * glide(1.9, sr);
                a.step(va / sr);
                b.step(vb / sr);
                let w = 0.08 + io.p[1] * io.p[1] * 0.8;
                let y = soft(io.i(0, s) * w + 0.06) / w.max(0.14);
                let q = f.run(y, svf_g(800.0, sr), 1.4);
                l[0].push(cab[0].run(q.hp + q.bp * 0.5, svf_g(5200.0, sr), 1.1).lp);
                l[1].push(cab[1].run(q.lp + q.bp * 0.5, svf_g(48.0, sr), 1.1).hp);
                let g = io.p[3] * io.p[3] * 1.8;
                let hear = |off: f32| {
                    let (p, q) = (sin1(a.0 + off), sin1(b.0 + off));
                    (l[0].read((0.0012 + p * 0.00055) * sr) * (1.0 + p * 0.5) * io.p[2] * 1.7 + l[1].read((0.002 + q * 0.0004) * sr) * (1.0 + q * 0.3) * (1.0 - io.p[2]) * 2.0) * g
                };
                let (x, y) = (hear(0.0), hear(0.25));
                io.o(0, s, x);
                io.o(1, s, y);
                io.air[s] = soft((x + y) * 0.14) * 1.2;
                if s == 0 { io.led(0, a.sin().max(0.0)) }
            })
        }).deck(7.4, 3.4),
        def("pd_wah", "WAH PEDAL", Pedal, "Rock TOES back and forth, or let it listen (FEEL) or keep time (CLOCK). A link to a real pedal or a cable in FOOT is best of all.", &[lit, on, amt("TOES", 0.45).big(), sw("WHO", &["FOOT", "FEEL", "CLOCK"], 1), amt("PEAK", 0.6), i, inp("FOOT"), o], |mk| {
            let sr = mk.sr;
            let (mut f, mut e, mut v) = (Svf::default(), One(0.0), One(0.4));
            pedal(mk, move |io, s, x| {
                let k = if x.abs() > e.0 { glide(0.004, sr) } else { glide(0.16, sr) };
                let feel = (e.lp(x.abs(), k) * 0.42).min(1.0);
                let toe = match io.sw(2) { 0 => io.p[1], 1 => io.p[1] * 0.5 + feel, _ => io.p[1] * 0.3 + 0.5 - 0.5 * ((io.beat_at(s) * 2.0).part() as f32 * std::f32::consts::TAU).cos() * 0.9 } + io.i(1, s) * 0.2;
                let t = v.lp(toe.clamp(0.0, 1.0), glide(0.008, sr));
                let y = f.run(x, svf_g(330.0 * (t * 2.75).two(), sr), 0.55 - io.p[3] * 0.4);
                soft((y.bp * (0.9 + io.p[3] * 0.4) + y.lp * 0.15) * 0.16) * 7.0
            })
        }).deck(4.4, 6.8),
        def("pd_fuzz", "FUZZ PEDAL", Pedal, "Two transistors and no manners. BIAS starves it until notes spit and die.", &[lit, on, amt("FUZZ", 0.75).big(), amt("TONE", 0.5), amt("BIAS", 0.2), amt("LEVEL", 0.5), i, o], |mk| {
            let sr = mk.sr;
            let (mut hp, mut lp, mut dc, mut last) = (One(0.0), One(0.0), Dc::default(), 0.0f32);
            pedal(mk, move |io, _, x| {
                let g = gain(io.p[1] * 58.0) * 0.12;
                let x = hp.hp(x, pole(60.0, sr));
                let mut y = 0.0;
                for half in [(x + last) * 0.5, x] {
                    let z = half * g - io.p[3] * 1.4 * (g * 0.05).min(1.0);
                    // (One side is cut hard, the other bends.)
                    y += if z > 0.0 { (z * 1.4).min(0.92) } else { soft(z * 0.8) } * 0.5;
                }
                last = x;
                lp.lp(dc.run(y), pole(900.0 * (io.p[2] * 3.6).two(), sr)) * 7.0 * io.p[4]
            })
        }).deck(4.4, 6.8),
        def("pd_warm", "OVERDRIVE PEDAL", Pedal, "The green sort: keeps the middle, loses the mud, pushes an amp over the edge.", &[lit, on, amt("DRIVE", 0.45).big(), amt("TONE", 0.5), amt("LEVEL", 0.6), i, o], |mk| {
            let sr = mk.sr;
            let (mut a, mut lp, mut last) = (One(0.0), One(0.0), 0.0f32);
            pedal(mk, move |io, _, x| {
                let m = a.hp(x, pole(620.0, sr));
                let g = gain(6.0 + io.p[1] * 34.0) * 0.12;
                let y = (soft((m + last) * 0.5 * g) + soft(m * g)) * 0.5;
                last = m;
                (lp.lp(y * 5.5, pole(1100.0 * (io.p[2] * 2.8).two(), sr)) + x * 0.55) * io.p[3] * 1.5
            })
        }).deck(4.4, 6.8),
        def("pd_iron", "DISTORTION PEDAL", Pedal, "All of it. SCOOP takes the middle out so everybody knows what kind of band this is.", &[lit, on, amt("GRIND", 0.7).big(), amt("SCOOP", 0.5), db("LOW", -12.0, 12.0, 3.0), db("HIGH", -12.0, 12.0, 0.0), amt("LEVEL", 0.45), i, o], |mk| {
            let sr = mk.sr;
            let (mut hp, mut lp, mut f, mut dc, mut last) = (One(0.0), One(0.0), [Tone::default(); 3], Dc::default(), 0.0f32);
            pedal(mk, move |io, _, x| {
                let x = hp.hp(x, pole(170.0, sr));
                let g = gain(io.p[1] * 56.0) * 0.12;
                let mut y = 0.0;
                for half in [(x + last) * 0.5, x] { y += soft(soft(half * g + 0.1) * 2.6) * 0.5 }
                last = x;
                let y = lp.lp(dc.run(y), pole(6200.0, sr)) * 5.0;
                let y = f[0].run([y, 0.0], Curve::Bell, svf_g(620.0, sr), gain(io.p[2] * -16.0) - 1.0, 1.2);
                let y = f[1].run(y, Curve::Low, svf_g(120.0, sr), gain(io.p[3]) - 1.0, 1.3);
                f[2].run(y, Curve::High, svf_g(3200.0, sr), gain(io.p[4]) - 1.0, 1.4)[0] * io.p[5] * 1.5
            })
        }).deck(5.4, 6.8),
        def("pd_octave", "OCTAVE PEDAL", Pedal, "Adds one below, two below and one above. One note at a time below, or it gets lost, which is also good.", &[lit, on, amt("DRY", 0.7), amt("ONE DOWN", 0.7), amt("TWO DOWN", 0.0), amt("ONE UP", 0.0), i, o], |mk| {
            let sr = mk.sr;
            let (mut f, mut e, mut a, mut b, mut high, mut lp, mut dc, mut top) = ([Svf::default(); 2], 0.0f32, 1.0f32, 1.0f32, false, [One(0.0); 2], Dc::default(), Svf::default());
            pedal(mk, move |io, _, x| {
                let y = f[0].run(x, svf_g(260.0, sr), 1.2).lp;
                let y = f[1].run(y, svf_g(260.0, sr), 1.2).lp;
                e = y.abs().max(e * (1.0 - 3.0 / sr));
                // Turns over at every other time the wave comes up.
                if !high && y > e * 0.25 && e > 0.02 { high = true; a = -a; if a > 0.0 { b = -b } } else if high && y < -e * 0.25 { high = false }
                let one = lp[0].lp(y * a, pole(420.0, sr));
                let two = lp[1].lp(y.abs() * b, pole(260.0, sr));
                let up = top.run(dc.run(x.abs()) * 1.6, svf_g(300.0, sr), 1.2).hp;
                soft((x * io.p[1] + one * io.p[2] * 2.2 + two * io.p[3] * 2.4 + up * io.p[4] * 1.6) * 0.12) * 8.3
            })
        }).deck(4.4, 6.8),
        def("pd_squash", "SQUEEZE PEDAL", Pedal, "Every note as loud as the last, and longer than it ought to be. For country, funk and slides.", &[lit, on, amt("SUSTAIN", 0.5).big(), amt("SNAP", 0.5), amt("LEVEL", 0.55), i, inp("KEY"), o], |mk| {
            let sr = mk.sr;
            let mut h = Hold::default();
            pedal(mk, move |io, s, x| {
                let d = h.run(level(io.or(1, s, x)), -4.0 - io.p[1] * 34.0, 8.0, 5.0, glide(0.001 + io.p[2] * io.p[2] * 0.05, sr), glide(0.22, sr));
                if s == 0 { io.led(0, 0.0) }
                x * gain(d + io.p[1] * 22.0) * io.p[3] * 1.7
            })
        }).deck(4.4, 6.8),
        def("pd_shake", "TREMOLO PEDAL", Pedal, "Louder, softer, louder. IN TIME ties it to the studio's clock; SHAPE goes from a wave to a chopper.", &[lit, on, knob("SPEED", 0.5, 14.0, 5.0).unit("Hz").big(), amt("DEPTH", 0.7), amt("SHAPE", 0.2), sw("IN TIME", &["FREE", "1/4", "1/8", "1/8 T", "1/16"], 0), i, o], |mk| {
            let sr = mk.sr;
            let (mut w, mut v) = (Phase(0.0), One(1.0));
            pedal(mk, move |io, s, x| {
                w.step(io.p[1] / sr);
                let p = if io.sw(4) > 0 { (io.beat_at(s) * [1.0, 2.0, 3.0, 4.0][io.sw(4) - 1]).part() as f32 } else { w.0 };
                let y = sin1(p + 0.25) * (1.0 + io.p[3] * io.p[3] * 14.0);
                let g = v.lp(1.0 - io.p[2] * (0.5 - 0.5 * soft(y) / soft(1.0 + io.p[3] * io.p[3] * 14.0)), glide(0.0015, sr));
                x * g
            })
        }).deck(4.4, 6.8),
        def("pd_swirl", "SWIRL PEDAL", Pedal, "A lamp, four mirrors, and a slow heartbeat. VIBRATO takes the straight sound away and only the seasick one is left.", &[lit, on, knob("SPEED", 0.1, 9.0, 1.2).unit("Hz").big(), amt("DEPTH", 0.7), sw("MODE", &["CHORUS", "VIBRATO"], 0), i, o], |mk| {
            let sr = mk.sr;
            let (mut w, mut z) = (Phase(0.0), [0.0f32; 4]);
            pedal(mk, move |io, _, x| {
                w.step(io.p[1] / sr);
                let lamp = 0.5 + 0.5 * w.sin();
                let lamp = lamp * lamp * io.p[2];
                let mut y = x;
                for (n, q) in z.iter_mut().enumerate() { let g = svf_g([90.0, 420.0, 1900.0, 900.0][n] * (lamp * 2.8).two(), sr); let a = (g - 1.0) / (g + 1.0); let o = a * y + *q; *q = y - a * o; y = o }
                if io.on(3) { y } else { (x + y) * 0.7 }
            })
        }).deck(4.4, 6.8),
        def("pd_jet", "FLANGER PEDAL", Pedal, "A plane over the stage. AGAIN makes it a metal one.", &[lit, on, knob("SPEED", 0.05, 6.0, 0.3).unit("Hz").big(), amt("DEPTH", 0.8), att("AGAIN", 0.6), i, inp("SWEEP"), o], |mk| {
            let sr = mk.sr;
            let (mut w, mut l, mut old) = (Phase(0.0), Line::seconds(0.03, sr), 0.0f32);
            pedal(mk, move |io, s, x| {
                w.step(io.p[1] / sr);
                l.push(x + soft(old * 0.15) * 6.2 * io.p[3]);
                let v = if io.has(1) { io.i(1, s) * 0.2 } else { w.tri() };
                old = l.read((0.0047 + 0.0042 * v.clamp(-1.0, 1.0) * io.p[2]) * sr);
                (x + old) * 0.75
            })
        }).deck(4.4, 6.8),
        def("pd_back", "BACKWARDS PEDAL", Pedal, "Plays what you just played, the wrong way round. Slow notes, long LENGTH, instant dream.", &[lit, on, secs("LENGTH", 0.15, 2.0, 0.7).big(), amt("AGAIN", 0.2), amt("MIX", 0.7), i, o], |mk| {
            let sr = mk.sr;
            let (mut l, mut t, mut old) = (Line::seconds(4.3, sr), Phase(0.0), 0.0f32);
            pedal(mk, move |io, _, x| {
                l.push(x + soft(old * 0.12) * 8.0 * io.p[2] * 0.9);
                let long = io.p[1] * sr;
                t.step(1.0 / long);
                let tap = |p: f32| { let w = sin1(p * 0.5); l.read(p * long * 2.0 + 2.0) * w * w };
                old = tap(t.0) + tap((t.0 + 0.5).part());
                mix(x, old * 1.2, io.p[3])
            })
        }).deck(4.4, 6.8),
        def("pd_hold", "FREEZE PEDAL", Pedal, "Play a chord, press HOLD: it stays. Play over it. Press again to let it go.", &[lit, on, tog("HOLD", false), secs("FADE", 0.02, 4.0, 0.6), amt("LEVEL", 0.7), i, inp("HOLD"), o], |mk| {
            let sr = mk.sr;
            let (mut hall, mut a, mut was) = (Hall::new(sr), One(0.0), One(0.0));
            pedal(mk, move |io, s, x| {
                let hold = io.on(1) || io.i(1, s) > 1.0;
                // (Always listening, so what is held is what was just heard.)
                let feed = was.lp(!hold as u8 as f32, glide(0.01, sr));
                let r = hall.run(x * feed, x * feed, 0.5, if hold { 1e5 } else { 0.5 }, 18_000.0);
                let g = a.lp(hold as u8 as f32, glide(io.p[2], sr));
                x + (r[0] + r[1]) * 0.8 * g * io.p[3]
            })
        }).deck(4.4, 6.8),
        def("pd_swell", "SWELL PEDAL", Pedal, "Takes the pick away: every note breathes in like a bow. Straight into a long echo, please.", &[lit, on, secs("RISE", 0.02, 2.0, 0.35).big(), amt("FEEL", 0.5), i, o], |mk| {
            let sr = mk.sr;
            let (mut e, mut g, mut t) = ([One(0.0); 2], One(0.0), 9.0f32);
            pedal(mk, move |io, _, x| {
                let v = x.abs();
                let k = if v > e[0].0 { glide(0.001, sr) } else { glide(0.05, sr) };
                let fast = e[0].lp(v, k);
                let slow = e[1].lp(v, glide(0.05, sr));
                t += 1.0 / sr;
                if fast > slow * (2.6 - io.p[2] * 1.4) + 0.05 && t > 0.09 { t = 0.0 }
                let k = if t < 0.012 { glide(0.004, sr) } else { glide(io.p[1], sr) };
                x * g.lp((t >= 0.012) as u8 as f32, k) * 1.3
            })
        }).deck(4.4, 6.8),
        def("pd_volume", "VOLUME PEDAL", Pedal, "The simplest one, and the one that never leaves the board.", &[lit, on, amt("TOES", 0.8).big(), i, inp("FOOT"), o], |mk| {
            let mut v = One(0.6);
            let k = glide(0.01, mk.sr);
            pedal(mk, move |io, s, x| { let t = (io.p[1] + io.i(1, s) * 0.2).clamp(0.0, 1.0); x * v.lp(t * t * 1.5, k) })
        }).deck(4.4, 6.4),
        def("pd_twin", "DOUBLER PEDAL", Pedal, "Two guitarists for the price of one, neither quite in tune. FIFTH and OCTAVE bring a third.", &[lit, on, sw("WITH", &["TWIN", "FOURTH", "FIFTH", "OCTAVE"], 0), amt("LOOSE", 0.4), amt("LEVEL", 0.6), i, out("OUT"), out("TWIN")], |mk| {
            let sr = mk.sr;
            let (mut sh, mut l, mut w, mut on) = (Shift::new(0.045, sr), Line::seconds(0.08, sr), Phase(0.0), One(1.0));
            Box::new(move |io| for s in 0..BLOCK {
                let x = io.i(0, s);
                w.step(0.31 / sr);
                let off = (w.sin() + sin1(w.0 * 3.0 + 0.2) * 0.4) * io.p[2] * 0.004;
                let y = sh.run(x, [1.0, 1.3348, 1.4983, 2.0][io.sw(1)] * (1.0 + off));
                l.push(y);
                let y = l.read((0.012 + io.p[2] * 0.03) * sr) * io.p[3];
                let g = on.lp(io.p[0], 0.003);
                io.o(0, s, x + if io.has(1) { 0.0 } else { y * g });
                io.o(1, s, y * g);
                if s == 0 { io.led(0, io.p[0]) }
            })
        }).deck(4.4, 6.8),
    ];
    // Boxes that also go in racks, for the floor.
    let boxes = super::fx::all();
    for (key, from, name) in FLOOR {
        if let Some(d) = boxes.iter().find(|d| d.key == *from) {
            let wide = if *from == "looper" { 6.4 } else { 5.4 };
            list.push(Def { key, name, group: Pedal, ..d.clone() }.deck(wide, 6.4));
        }
    }
    list
}
