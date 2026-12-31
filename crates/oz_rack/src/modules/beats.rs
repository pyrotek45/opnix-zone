//! Drum machines: whole boxes that keep time and hit things.

use super::{keys::Drum, kit::*, units::gain};

/// Sixteenths since play was pressed, late on every other one by `swing`; -1 when stopped.
fn sixteenth(io: &Io, s: usize, swing: f32) -> i64 {
    if !io.beat.playing {
        return -1;
    }
    let b = io.beat_at(s) * 4.0 + 1e-6;
    let n = b.down() as i64;
    if n & 1 == 1 && b.part() < swing as f64 * 0.33 { n - 1 } else { n }
}

fn grid(names: &[&'static str]) -> Vec<Ctl> {
    names.iter().map(|n| steps(n, 16)).collect()
}

/// Kick, snare, hat, ghost of each style, a line of sixteen for each.
const STYLES: &[&str] = &["ROCK", "DISCO", "SHUFFLE", "BOSSA", "WALTZ", "REGGAE", "MARCH", "SAMBA", "SOUL", "HALF TIME", "MOTORIK", "RUMBA"];
const AND: &[&str] = &["NOTHING", "ROCK", "DISCO", "SHUFFLE", "BOSSA", "WALTZ", "REGGAE", "MARCH", "SAMBA", "SOUL", "HALF TIME", "MOTORIK", "RUMBA"];
const LINES: [[&[u8; 16]; 4]; 12] = [
    [b"x.......x.x.....", b"....x.......x...", b"x.x.x.x.x.x.x.x.", b"................"],
    [b"x...x...x...x...", b"....x.......x...", b"..x...x...x...x.", b"x..x..x.x..x..x."],
    [b"x.....x.x.......", b"....x.......x...", b"x..xx..xx..xx..x", b"................"],
    [b"x..xx..xx..xx..x", b"................", b"x.x.x.x.x.x.x.x.", b"x..x..x...x..x.."],
    [b"x...........x...", b"....x...x.......", b"x...x...x...x...", b"................"],
    [b"........x.......", b"........x.......", b"..x...x...x...x.", b"...x......x....."],
    [b"x.......x.......", b"....x.xx....xxxx", b"x...x...x...x...", b"................"],
    [b"x..xx..xx..xx..x", b"..x..x....x..x..", b"xxxxxxxxxxxxxxxx", b"x.x..x.x.x..x.x."],
    [b"x.x....x..x.....", b"....x..x.x..x..x", b"x.x.x.x.x.x.x.x.", b"................"],
    [b"x.....x.........", b"........x.......", b"x.x.x.x.x.x.x.xx", b".............x.."],
    [b"x..x..x.x..x..x.", b"....x.......x...", b"x.x.x.x.x.x.x.x.", b"................"],
    [b"x.....x.....x...", b"................", b"x.xxx.xxx.xxx.xx", b"x..x...x..x.x..."],
];

pub fn all() -> Vec<Def> {
    let boom = [
        &grid(&["ACCENT", "KICK", "SNARE", "CLAP", "HAT", "OPEN", "TOM", "BELL", "SHAKER"])[..],
        &[knob("KICK TUNE", 28.0, 90.0, 46.0).unit("Hz"), secs("KICK LONG", 0.08, 4.0, 0.9), amt("KICK SNAP", 0.35), amt("SNARE TONE", 0.5), amt("SNAPPY", 0.6), secs("OPEN LONG", 0.05, 1.5, 0.35), amt("ACCENT", 0.5), amt("SWING", 0.0), amt("KICK", 0.9), amt("SNARE", 0.7), amt("HATS", 0.45), amt("REST", 0.55), db("DRIVE", 0.0, 24.0, 3.0), knob("LEVEL", 0.0, 1.5, 0.9), amt("SPEAKER", 0.4), out("LEFT"), out("RIGHT"), out("KICK"), out("SNARE"), out("HATS"), out("TRIG")],
    ].concat();
    let crunch = [
        &[BARS][..],
        &grid(&["KICK", "SNARE", "HAT", "OPEN", "CLAP", "RIM", "TOM", "CRASH"])[..],
        &[sw("KIT", &["STREET", "ROOM", "ATTIC", "GIANT"], 0), semi("TUNE", 12.0), sw("BITS", &["12", "8", "6"], 0), freq("RATE", 2000.0, 48_000.0, 24_000.0), amt("SWING", 0.35), amt("GHOSTS", 0.15), freq("FILTER", 200.0, 18_000.0, 11_000.0), amt("SQUASH", 0.4), knob("LEVEL", 0.0, 1.5, 0.9), amt("SPEAKER", 0.4), out("LEFT"), out("RIGHT"), out("KICK"), out("SNARE"), Ctl::Pads { n: 8 }],
    ].concat();
    let mut rings: Vec<Ctl> = vec![DOTS];
    for (n, k) in [("1", 0u8), ("2", 1), ("3", 2), ("4", 5)] {
        let names: [&'static str; 5] = match n { "1" => ["SOUND 1", "HITS 1", "STEPS 1", "TURN 1", "LEVEL 1"], "2" => ["SOUND 2", "HITS 2", "STEPS 2", "TURN 2", "LEVEL 2"], "3" => ["SOUND 3", "HITS 3", "STEPS 3", "TURN 3", "LEVEL 3"], _ => ["SOUND 4", "HITS 4", "STEPS 4", "TURN 4", "LEVEL 4"] };
        let (hits, long) = [(4.0, 16.0), (2.0, 16.0), (7.0, 12.0), (3.0, 8.0)][n.parse::<usize>().map_or(0, |n| n - 1)];
        rings.extend([sw(names[0], &["KICK", "SNARE", "HAT", "CLAP", "TOM", "RIM", "BELL", "SHAKER"], k), knob(names[1], 0.0, 16.0, hits), knob(names[2], 2.0, 16.0, long), knob(names[3], 0.0, 15.0, if n == "2" { 4.0 } else { 0.0 }), amt(names[4], [0.9, 0.7, 0.45, 0.5][n.parse::<usize>().map_or(0, |n| n - 1)])]);
    }
    rings.extend([sw("KIT", &["MACHINE", "WOOD", "TINY", "GIANT"], 1), semi("TUNE", 12.0), amt("SPEAKER", 0.4), knob("LEVEL", 0.0, 1.5, 0.9), out("LEFT"), out("RIGHT"), out("1"), out("2"), out("3"), out("4")]);
    let rhythm = [led("KICK", Tint::Red), led("SNARE", Tint::Amber), led("HAT", Tint::Green), led("EXTRA", Tint::Cyan), sw("STYLE", STYLES, 3), sw("AND", AND, 0), tog("KICK", true), tog("SNARE", true), tog("HAT", true), tog("EXTRA", true), push("FILL"), att("TONE", 0.0), amt("LEVEL", 0.7), amt("SPEAKER", 0.5), out("OUT"), out("KICK"), out("BEAT")];
    vec![
        def("boomer", "BOOM MACHINE", Machine, "Nothing in it was ever a drum: pure electricity, and a kick that can last four seconds. ACCENT makes a step matter. Turn KICK LONG up and call the neighbours.", &boom, |mk| {
            let sr = mk.sr;
            const G: usize = 144;
            let mut d: [Drum; 8] = std::array::from_fn(|n| Drum::new(mk.seed + n as u64));
            let (mut last, mut kick, mut t, mut hard, mut n, mut f, mut trig, mut long, mut open) = (-1i64, Phase(0.0), 99.0f32, 1.0f32, Noise::new(mk.seed ^ 9), Svf::default(), 0.0f32, One(1.0), One(0.0));
            Box::new(move |io| {
                let drive = gain(io.p[G + 12]);
                // Notes from outside come on top of its own steps.
                for q in io.notes.iter().filter(|q| q.on) {
                    match q.note as usize % 8 {
                        0 => { t = 0.0; hard = q.vel; long.0 = 0.3 }
                        k => { d[k].hit(q.vel); if k == 3 { d[4].hush() }; if k == 4 { open.0 = 1.0 } }
                    }
                    trig = 0.012 * sr;
                }
                for s in 0..BLOCK {
                    let now = sixteenth(io, s, io.p[G + 7]);
                    if now != last && now >= 0 {
                        let at = (now % 16) as usize;
                        let v = if io.p[at] > 0.5 { 1.0 } else { 1.0 - io.p[G + 6] * 0.55 };
                        let mut any = false;
                        for k in 1..9 { if io.p[k * 16 + at] > 0.5 { any = true; if k == 1 { t = 0.0; hard = v; long.0 = 0.3 } else { d[k - 1].hit(v); if k == 4 { d[4].hush() }
                                if k == 5 { open.0 = 1.0 } } } }
                        if any { trig = 0.012 * sr }
                        io.mem[40] = at as f64 + 1.0;
                    }
                    if now < 0 { io.mem[40] = 0.0 }
                    last = now;
                    t += 1.0 / sr;
                    let env = long.lp((-t * 2.6 / io.p[G + 1]).fade(), 0.02);
                    kick.step(io.p[G] * (1.0 + 2.6 * (-t * 48.0).fade()) / sr);
                    let k = if t < 12.0 { soft((kick.sin() * env + n.next() * (-t * 420.0).fade() * io.p[G + 2] * 0.7) * hard * (1.0 + drive * 0.25)) } else { 0.0 };
                    let w = n.next();
                    let sn = d[1].run(1, sr, 0.85 + io.p[G + 3] * 0.4, 0.0);
                    let sn = sn * 0.7 + f.run(w * sn.abs().sqrt(), svf_g(4200.0, sr), 1.0).bp * io.p[G + 4] * 0.9;
                    let cl = d[2].run(4, sr, 1.0, 0.0);
                    let hat = d[3].run(2, sr, 1.0, 0.0);
                    let fade = open.lp(0.0, 1.0 - (-1.0 / (io.p[G + 5] * 0.5 * sr)).fade());
                    let op = d[4].run(3, sr, 1.0, 0.0) * fade.max(0.0).sqrt();
                    let rest = [d[5].run(5, sr, 0.9, 0.0), d[6].run(11, sr, 1.0, 0.0) * 0.7, d[7].run(12, sr, 1.0, 0.0) * 0.8];
                    let (k, sn, h) = (k * io.p[G + 8] * 1.1, sn * io.p[G + 9], (hat + op) * io.p[G + 10]);
                    let r = io.p[G + 11];
                    let l = k + sn + h * 0.8 + (cl * 0.9 + rest[0] * 1.1 + rest[1] * 0.6 + rest[2]) * r;
                    let q = k + sn + h * 0.95 + (cl * 0.8 + rest[0] * 0.7 + rest[1] + rest[2] * 0.6) * r;
                    let w = 0.75 * drive;
                    let (l, q) = (soft(l * w) / (0.35 + 0.65 * drive.min(3.0)) * 6.0 * io.p[G + 13], soft(q * w) / (0.35 + 0.65 * drive.min(3.0)) * 6.0 * io.p[G + 13]);
                    trig -= 1.0;
                    for (n, v) in [l, q, k * 5.0, sn * 5.0, h * 5.0, if trig > 0.0 { GATE } else { 0.0 }].into_iter().enumerate() { io.o(n, s, v) }
                    io.air[s] = (l + q) * io.p[G + 14] * 0.1;
                }
            })
        }).deck(12.4, 11.6),
        def("crunchbox", "CRUNCH MACHINE", Machine, "Drums from a room, squeezed into twelve dirty bits and played a little late. SWING is the whole point. Hit the pads over the top; GHOSTS adds quiet ones you did not ask for.", &crunch, |mk| {
            let sr = mk.sr;
            const G: usize = 128;
            let mut d: [Drum; 8] = std::array::from_fn(|n| Drum::new(mk.seed + n as u64 * 3));
            const KIND: [usize; 8] = [0, 1, 2, 3, 4, 8, 6, 9];
            let (mut last, mut p, mut keep, mut f, mut e, mut v) = (-1i64, Phase(1.0), [0.0f32; 4], [Svf::default(); 2], One(0.0), [0.0f32; 8]);
            let seed = mk.seed;
            Box::new(move |io| {
                for q in io.notes.iter().filter(|q| q.on) { let k = q.note as usize % 8; d[k].hit(q.vel); if k == 2 { d[3].hush() } }
                let (tune, real) = [(0.92, 0.55), (1.0, 1.0), (1.35, 0.8), (0.55, 0.7)][io.sw(G)];
                let tune = tune * (io.p[G + 1] / 12.0).two();
                let steps = [2048.0, 128.0, 32.0][io.sw(G + 2)];
                for s in 0..BLOCK {
                    let now = sixteenth(io, s, io.p[G + 4]);
                    if now != last && now >= 0 {
                        let at = (now % 16) as usize;
                        for k in 0..8 {
                            let luck = dice(seed, now as u64 * 8 + k as u64);
                            if io.p[k * 16 + at] > 0.5 { d[k].hit(if at.is_multiple_of(4) { 0.95 } else { 0.72 } + luck * 0.05); if k == 2 { d[3].hush() } }
                            else if (k == 1 || k == 2) && luck < io.p[G + 5] * 0.35 { d[k].hit(0.22) }
                        }
                        io.mem[40] = at as f64 + 1.0;
                    }
                    if now < 0 { io.mem[40] = 0.0 }
                    last = now;
                    let take = p.step((io.p[G + 3] / sr).min(1.0)) || io.p[G + 3] >= sr * 0.99;
                    let (mut l, mut r, mut a) = (0.0, 0.0, [0.0f32; 2]);
                    for k in 0..8 {
                        let y = d[k].run(KIND[k], sr, tune, real) * [1.15, 0.95, 0.42, 0.42, 0.6, 0.6, 0.8, 0.45][k];
                        v[k] = y.abs().max(v[k] * 0.9996);
                        if k < 2 { a[k] = y }
                        let pan = [0.5, 0.5, 0.6, 0.6, 0.44, 0.36, 0.64, 0.4][k];
                        l += y * (1.0 - pan) * 1.5;
                        r += y * pan * 1.5;
                    }
                    if take { for (k, y) in [l, r, a[0], a[1]].into_iter().enumerate() { keep[k] = (y * steps).near() / steps } }
                    let m = keep[0].abs().max(keep[1].abs());
                    let env = { let k = if m > e.0 { 0.02 } else { glide(0.12, sr) }; e.lp(m, k) };
                    let g = (1.0 + io.p[G + 7] * 1.6) / (1.0 + env * io.p[G + 7] * 3.2) * io.p[G + 8];
                    let cut = svf_g(io.p[G + 6], sr);
                    let y: [f32; 2] = std::array::from_fn(|c| soft(f[c].run(keep[c], cut, 0.9).lp * g) * 6.2);
                    io.o(0, s, y[0]);
                    io.o(1, s, y[1]);
                    io.o(2, s, keep[2] * 5.0);
                    io.o(3, s, keep[3] * 5.0);
                    io.air[s] = (y[0] + y[1]) * io.p[G + 9] * 0.1;
                }
                for k in 0..128 { io.screen[k] = if k % 16 > 13 { 0.0 } else { v[k / 16].min(1.0) } }
            })
        }).deck(12.4, 14.2),
        def("rhythmbox", "RHYTHM BOX", Machine, "A wooden box from beside an organ, with twelve dances in it. Two at once make a third that nobody has danced yet. FILL while it is held.", &rhythm, |mk| {
            let sr = mk.sr;
            let mut d: [Drum; 5] = std::array::from_fn(|n| Drum::new(mk.seed + n as u64));
            let (mut last, mut f, mut beat) = (-1i64, [Svf::default(); 2], 0.0f32);
            Box::new(move |io| {
                let (a, b) = (io.sw(0).min(11), io.sw(1));
                for q in io.notes.iter().filter(|q| q.on) {
                    let k = q.note as usize % 4;
                    d[k].hit(q.vel);
                    io.led(k, 1.0);
                }
                for s in 0..BLOCK {
                    let now = sixteenth(io, s, 0.0);
                    if now != last && now >= 0 {
                        // (A waltz has three in the bar.)
                        let long = if a == 4 { 12 } else { 16 };
                        let at = (now % long) as usize;
                        if now % 4 == 0 { beat = 0.012 * sr }
                        for k in 0..4 {
                            let mut hit = LINES[a][k][at] == b'x' || b > 0 && LINES[(b - 1).min(11)][k][at] == b'x';
                            if io.p[6] > 0.5 { hit |= match k { 1 => true, 0 => at.is_multiple_of(2), _ => false } }
                            if hit && io.on(2 + k) { d[k].hit(if at.is_multiple_of(4) { 0.9 } else { 0.62 }); io.led(k, 1.0) }
                        }
                    }
                    last = now;
                    let y = [d[0].run(0, sr, 1.35, 0.35) * 0.9, d[1].run(1, sr, 1.5, 0.1) * 0.55, d[2].run(12, sr, 1.5, 0.0) * 0.45, d[3].run(8, sr, 1.15, 0.0) * 0.8];
                    let m = y.iter().sum::<f32>();
                    // (An old small speaker inside, whatever it is plugged into.)
                    let m = f[0].run(m, svf_g(75.0, sr), 1.2).hp;
                    let m = f[1].run(m, svf_g(6500.0 * (io.p[7] * 1.6).two(), sr), 1.2).lp;
                    let o = soft(m * 1.3) * 6.0 * io.p[8];
                    beat -= 1.0;
                    io.o(0, s, o);
                    io.o(1, s, y[0] * 5.0);
                    io.o(2, s, if beat > 0.0 { GATE } else { 0.0 });
                    io.air[s] = o * io.p[9] * 0.2;
                }
                for k in 0..4 { io.led(k, 0.0) }
            })
        }).deck(10.4, 6.4),
        def("circles", "CIRCLE MACHINE", Machine, "Four wheels with pegs in them, each as long as it likes. HITS are spread as evenly as they go; wheels of different sizes take minutes to meet again.", &rings, |mk| {
            let sr = mk.sr;
            let mut d: [Drum; 4] = std::array::from_fn(|n| Drum::new(mk.seed + n as u64));
            const KIND: [usize; 8] = [0, 1, 2, 4, 6, 8, 11, 12];
            let (mut last, mut t) = (-1i64, [0.0f32; 4]);
            Box::new(move |io| {
                let peg = |io: &Io, k: usize, n: i64| { let p = &io.p[k * 5..]; let (hits, long) = (p[1].near() as i64, p[2].near().max(1.0) as i64); let at = (n - p[3].near() as i64).rem_euclid(long); (at * hits).rem_euclid(long) < hits };
                let (tune, real) = [(1.0, 0.0), (1.0, 1.0), (2.1, 0.3), (0.55, 0.6)][io.sw(20)];
                let tune = tune * (io.p[21] / 12.0).two();
                for q in io.notes.iter().filter(|q| q.on) {
                    let k = q.note as usize % 4;
                    d[k].hit(q.vel);
                    t[k] = 0.012 * sr;
                }
                for s in 0..BLOCK {
                    let now = sixteenth(io, s, 0.0);
                    if now != last && now >= 0 { for k in 0..4 { if peg(io, k, now) { d[k].hit(0.85); t[k] = 0.012 * sr } } }
                    last = now;
                    let (mut l, mut r) = (0.0, 0.0);
                    for k in 0..4 {
                        let y = d[k].run(KIND[io.sw(k * 5).min(7)], sr, tune, real) * io.p[k * 5 + 4];
                        t[k] -= 1.0;
                        io.o(2 + k, s, if t[k] > 0.0 { GATE } else { 0.0 });
                        let pan = [0.5, 0.42, 0.66, 0.3][k];
                        l += y * (1.0 - pan) * 1.5;
                        r += y * pan * 1.5;
                    }
                    let g = io.p[23];
                    io.o(0, s, soft(l) * 6.0 * g);
                    io.o(1, s, soft(r) * 6.0 * g);
                    io.air[s] = (soft(l) + soft(r)) * 0.6 * g * io.p[22];
                }
                // The wheels, pegs only, and where each is now.
                for x in io.screen.iter_mut() { *x = 0.0 }
                for k in 0..4 {
                    let (long, far) = (io.p[k * 5 + 2].near().max(1.0) as usize, 0.95 - k as f32 * 0.2);
                    for n in 0..16 {
                        let q = k * 32 + n * 2;
                        let now = last.max(0) as usize % long;
                        let (n, far) = if n < long && peg(io, k, n as i64) { (n, far) } else { (now, far + 0.05) };
                        let a = n as f32 / long as f32;
                        io.screen[q] = sin1(a) * far;
                        io.screen[q + 1] = sin1(a + 0.25) * far;
                    }
                }
            })
        }).deck(9.4, 12.2),
        def("loopads", "LOOP PADS", Machine, "Press REC and play: sixteen pads, and whatever you hit comes round again exactly in time. Keep adding. WIPE starts over.", &[
            BARS, led("REC", Tint::Red), tog("REC", false), sw("LENGTH", &["1 BAR", "2 BARS", "4 BARS"], 1), push("WIPE"), tog("PLAY", true), sw("KIT", &["MACHINE", "WOOD", "TINY", "GIANT"], 0), semi("TUNE", 12.0), amt("SWING", 0.0), amt("ROOM", 0.15), knob("LEVEL", 0.0, 1.5, 0.9), amt("SPEAKER", 0.4), out("LEFT"), out("RIGHT"), out("ANY"), Ctl::Pads { n: 16 },
        ], |mk| {
            let sr = mk.sr;
            let mut d: [Drum; 16] = std::array::from_fn(|n| Drum::new(mk.seed + n as u64));
            let (mut last, mut hall, mut any) = (-1i64, Hall::new(sr), 0.0f32);
            let mut skip = [-1i64; 16];
            // mem 0 to 21: what is hit when, sixteen bits a step, three steps to a number.
            let read = |mem: &[f64; crate::MEM], at: usize| (mem[at / 3] as u64 >> (at % 3 * 16)) as u16;
            Box::new(move |io| {
                let long = [16i64, 32, 64][io.sw(1)];
                if io.p[2] > 0.5 { io.mem[..22].fill(0.0) }
                for q in io.notes.iter().filter(|q| q.on) {
                    let k = q.note as usize % 16;
                    d[k].hit(q.vel);
                    any = 0.012 * sr;
                    if k == 2 { d[3].hush() }
                    if io.on(0) && io.beat.playing {
                        let near = (io.beat_at(0) * 4.0).near() as i64;
                        let at = near.rem_euclid(long) as usize;
                        io.mem[at / 3] = (io.mem[at / 3] as u64 | 1u64 << (at % 3 * 16 + k)) as f64;
                        // (Just heard: not again a moment later.)
                        skip[k] = near;
                    }
                }
                let (tune, real) = [(1.0, 0.0), (1.0, 1.0), (2.1, 0.3), (0.55, 0.6)][io.sw(4)];
                let tune = tune * (io.p[5] / 12.0).two();
                for s in 0..BLOCK {
                    let now = sixteenth(io, s, io.p[6]);
                    if now != last && now >= 0 && io.on(3) {
                        let bits = read(io.mem, now.rem_euclid(long) as usize);
                        for k in 0..16 { if bits >> k & 1 == 1 && skip[k] != now { d[k].hit(0.8); any = 0.012 * sr; if k == 2 { d[3].hush() } } }
                    }
                    last = now;
                    let (mut l, mut r) = (0.0, 0.0);
                    for (k, d) in d.iter_mut().enumerate() { let y = d.run(k, sr, tune, real); let pan = [0.5, 0.5, 0.65, 0.65, 0.45, 0.3, 0.45, 0.6, 0.4, 0.75, 0.25, 0.7, 0.3, 0.35, 0.5, 0.5][k]; l += y * (1.0 - pan) * 1.3; r += y * pan * 1.3 }
                    let h = hall.run(l, r, 0.3, 1.1, 6000.0);
                    let g = io.p[8];
                    let (l, r) = (soft(l + h[0] * io.p[7]) * 6.0 * g, soft(r + h[1] * io.p[7]) * 6.0 * g);
                    any -= 1.0;
                    io.o(0, s, l);
                    io.o(1, s, r);
                    io.o(2, s, if any > 0.0 { GATE } else { 0.0 });
                    io.air[s] = (l + r) * io.p[9] * 0.1;
                }
                io.leds[0] = io.p[0] * if (io.beat.beat * 2.0).part() < 0.6 { 1.0 } else { 0.35 };
                // The loop from left to right, taller where more is hit, and where it is now.
                let here = if last >= 0 { last.rem_euclid(long) } else { -1 };
                for x in 0..128usize {
                    let at = x * long as usize / 128;
                    let v = read(io.mem, at).count_ones() as f32 * 0.24;
                    io.screen[x] = if at as i64 == here { v.max(0.12) + 0.15 } else { v };
                }
            })
        }).deck(8.4, 12.4),
    ]
}

fn db(name: &'static str, min: f32, max: f32, def: f32) -> Ctl {
    knob(name, min, max, def).unit("dB")
}
