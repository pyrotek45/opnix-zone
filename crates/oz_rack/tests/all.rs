//! Every module, held to the same promises.

use oz_rack::{
    Buf, Cmd, Ctl, Engine, Form, Io, MEM, Make, Patch, SCREEN,
    def::{Beat, Note},
    face::{ROWS, face},
    graph::JACKS,
    modules::{all, find},
    reel::Reel,
};
use std::{collections::HashSet, sync::Arc};

const SR: f32 = 48_000.0;

/// Runs a module by itself for `blocks`; `feed` fills inputs, `turn` may move settings.
fn run(def: &oz_rack::Def, p: &[f32], blocks: usize, plugged: u64, mut feed: impl FnMut(usize, usize) -> f32, notes: impl Fn(usize) -> Vec<Note>) -> (Vec<f32>, f32, f32) {
    let c = def.counts();
    let reel = def.reel.map(|(t, _)| Arc::new(Reel::new(t, 2.0, SR)));
    // Whatever takes a cassette gets one with a tune on it.
    let tapes: [Option<Arc<Reel>>; 2] = std::array::from_fn(|n| (n < c.wells).then(|| {
        let r = Reel::new(4, 6.0, SR);
        (0..2 * SR as usize).for_each(|s| (0..2).for_each(|t| r.put(t, s, (s as f32 * 0.02).sin() * 4.0)));
        Arc::new(r)
    }));
    let mut code = (def.make)(&Make { sr: SR, seed: 5, reel });
    let mut outs: Vec<Buf> = vec![[0.0; oz_rack::BLOCK]; c.outs.len()];
    let (mut leds, mut mem, mut screen) = (vec![0.0; c.leds.len()], [0.0; MEM], [0.0; SCREEN]);
    let (mut peak, mut loud, mut phone) = (vec![0.0f32; c.outs.len()], 0.0f32, 0.0f32);
    let mut beat = Beat { bpm: 120.0, per_frame: 2.0 / SR as f64, playing: true, beat: 0.0 };
    for b in 0..blocks {
        let ins: Vec<Buf> = (0..c.ins.len()).map(|n| std::array::from_fn(|s| if plugged >> n & 1 == 1 { feed(n, b * oz_rack::BLOCK + s) } else { 0.0 })).collect();
        let (mut air, mut phones) = ([0.0; oz_rack::BLOCK], [[0.0; oz_rack::BLOCK]; 2]);
        let list = notes(b);
        code(&mut Io { sr: SR, ins: &ins, plugged, outs: &mut outs, p, leds: &mut leds, mem: &mut mem, screen: &mut screen, beat, notes: &list, air: &mut air, phones: &mut phones, near: [1.2, 0.8], score: None, tapes: &tapes });
        beat.beat += beat.per_frame * oz_rack::BLOCK as f64;
        for (n, o) in outs.iter().enumerate() {
            for v in o {
                assert!(v.is_finite(), "{}: output {} is not a number in block {b}", def.key, c.outs[n]);
                peak[n] = peak[n].max(v.abs());
            }
        }
        for v in air.iter().chain(phones.iter().flatten()) {
            assert!(v.is_finite(), "{}: air is not a number", def.key);
        }
        loud = air.iter().fold(loud, |m, v| m.max(v.abs()));
        phone = phones.iter().flatten().fold(phone, |m, v| m.max(v.abs()));
        assert!(leds.iter().chain(&screen).all(|v| v.is_finite()), "{}: a light is not a number", def.key);
    }
    (peak, loud, phone)
}

fn defaults(def: &oz_rack::Def) -> Vec<f32> {
    def.counts().params.iter().map(|p| p.def).collect()
}

/// A bit of everything: tones for sounds, pulses for gates.
fn music(def: &oz_rack::Def) -> impl FnMut(usize, usize) -> f32 {
    let names = def.counts().ins;
    move |n, f| {
        let gate = ["GATE", "TRIG", "CLOCK", "RESET", "STRIKE", "PLUCK", "PING", "HIT", "KICK", "SNARE", "HAT", "PERC", "OPEN", "SET", "CLEAR", "HOLD", "PLAY", "REC", "DROP", "AGAIN", "SYNC", "RING"];
        if gate.iter().any(|g| names[n].starts_with(g)) {
            if f % 6000 > 60 && f % 6000 < 2600 { 8.0 } else { 0.0 }
        } else {
            (f as f32 * 220.0 * (1.0 + n as f32 * 0.5) / SR * std::f32::consts::TAU).sin() * 3.0
        }
    }
}

fn tune(b: usize) -> Vec<Note> {
    match b % 400 {
        10 => vec![Note { note: 60, on: true, vel: 0.8 }, Note { note: 64, on: true, vel: 0.5 }],
        250 => vec![Note { note: 60, on: false, vel: 0.0 }, Note { note: 64, on: false, vel: 0.0 }],
        _ => vec![],
    }
}

#[test]
fn there_are_plenty_and_every_key_is_its_own() {
    let mut seen = HashSet::new();
    for d in all() {
        assert!(seen.insert(d.key), "{} is there twice", d.key);
        assert!(d.help.len() > 20, "{} needs help", d.key);
        let c = d.counts();
        assert!(c.ins.len() <= JACKS && c.outs.len() <= 40 && c.leds.len() <= 40, "{}", d.key);
        for p in &c.params {
            assert!(p.def >= p.min && p.def <= p.max && p.min <= p.max, "{}: {}", d.key, p.name);
            assert!((p.value(p.turn(p.def)) - p.def).abs() < (p.max - p.min) * 0.01 + 1e-3, "{}: {} does not turn back to its default", d.key, p.name);
        }
    }
    let rack = all().iter().filter(|d| d.form == Form::Module).count();
    println!("{} things, {rack} for racks", all().len());
    assert!(rack >= 110, "{rack}");
}

#[test]
fn every_panel_fits_and_nothing_overlaps() {
    let mut tight = vec![];
    for (d, f, behind) in all().iter().flat_map(|d| [(d, Some(face(d)), false), (d, oz_rack::face::back(d), true)]).filter_map(|(d, f, b)| Some((d, f?, b))) {
        let c = d.counts();
        if d.form == Form::Module {
            assert_eq!(f.h, ROWS, "{}", d.key);
            assert!(f.w <= 16.0, "{} is {} cells wide", d.key, f.w);
        } else if let Form::Deck { h, .. } = d.form {
            if f.h > h + 0.01 || f.w < 0.5 { tight.push((d.key, f.h, h)) }
        } else if let Form::Unit { u } = d.form {
            let h = u as f32 * oz_rack::face::UNIT_H;
            let over = f.places.iter().map(|p| p.x + p.w * 0.5).fold(0.0, f32::max);
            if f.h > h + 0.01 { tight.push((d.key, f.h, h)) }
            assert!(over < f.w, "{} is too full", d.key);
        }
        let jacks = f.places.iter().filter(|p| matches!(p.ctl, Ctl::In(_) | Ctl::Out(_))).count();
        let here = behind || !oz_rack::face::plugs_behind(d);
        assert_eq!(jacks, if here { c.ins.len() + c.outs.len() } else { 0 }, "{}", d.key);
        for (n, a) in f.places.iter().enumerate() {
            assert!(a.x - a.w / 2.0 > -0.01 && a.x + a.w / 2.0 < f.w + 0.01 && a.y - a.h / 2.0 > if matches!(d.form, Form::Unit { .. }) || matches!(a.spot, oz_rack::face::Spot::Play | oz_rack::face::Spot::Power) { -0.01 } else { 0.6 } && a.y + a.h / 2.0 < f.h + 0.01, "{}: {:?} hangs over the edge of {}x{}", d.key, a, f.w, f.h);
            for b in &f.places[n + 1..] {
                assert!((a.x - b.x).abs() > (a.w + b.w) / 2.0 - 0.02 || (a.y - b.y).abs() > (a.h + b.h) / 2.0 - 0.02, "{}: {:?} lies over {:?}", d.key, a, b);
            }
        }
    }
    assert!(tight.is_empty(), "too small a box (wants, has): {tight:?}");
}

#[test]
fn every_module_does_something_as_it_comes() {
    let mut silent = vec![];
    for d in all().iter().filter(|d| !["blank", "cvrec", "sampler"].contains(&d.key)) {
        let n = d.counts().ins.len() as u32;
        let every = if n == 0 { 0 } else { u64::MAX >> (64 - n) };
        // (A full patch may hold a reset or a clear; a lone first cable is the other common case.)
        let mut p = defaults(d);
        if d.key == "slew" { p.fill(0.002) }
        if d.key == "turntable" { p[0] = 1.0 }
        if ["beatbox", "crunchbox"].contains(&d.key) { p[0] = 1.0 }
        if d.key == "boomer" { p[16] = 1.0 }
        if d.key == "trig16" { p[0] = 1.0 }
        if d.key == "looper" || d.key == "p_loop" { p[0] = 1.0 }
        let mut best = 0.0f32;
        for plugged in [every, every & 1, 0, every & 3] {
            let (peak, air, phones) = run(d, &p, 1500, plugged, music(d), tune);
            best = peak.iter().fold(best, |m, v| m.max(*v)).max(air * 5.0).max(phones * 5.0);
        }
        if best <= 0.3 {
            // Some wait for a hand on a knob or a recording: give them that.
            let turned: Vec<f32> = d.counts().params.iter().map(|p| if p.held { 0.0 } else { p.value(0.8) }).collect();
            let rec = d.counts().params.iter().position(|p| p.name.starts_with("REC"));
            let play = d.counts().params.iter().position(|p| p.name.starts_with("PLAY"));
            for held in [None, rec, play] {
                let mut p = turned.clone();
                if let Some(r) = held { p[r] = 1.0 }
                best = run(d, &p, 3000, every & 1, music(d), tune).0.iter().fold(best, |m, v| m.max(*v));
            }
        }
        if best <= 0.3 { silent.push((d.key, best)) }
    }
    assert!(silent.is_empty(), "silent: {silent:?}");
}

#[test]
fn nothing_blows_up_at_the_ends_of_its_knobs() {
    for d in all() {
        let c = d.counts();
        let n = c.ins.len() as u32;
        let every = if n == 0 { 0 } else { u64::MAX >> (64 - n) };
        for end in 0..4 {
            let p: Vec<f32> = c.params.iter().enumerate().map(|(k, p)| match end { 0 => p.min, 1 => p.max, 2 => if k % 2 == 0 { p.min } else { p.max }, _ => if k % 2 == 0 { p.max } else { p.min } }).collect();
            let mut m = music(d);
            let (peak, air, _) = run(d, &p, 900, every, |n, f| m(n, f) * 3.0, tune);
            for (k, v) in peak.iter().enumerate() {
                assert!(*v < 400.0, "{} reaches {v} V at {} with its knobs at end {end}", d.key, c.outs[k]);
            }
            assert!(air < 12.0, "{} is {air} loud", d.key);
        }
    }
}

struct Bench {
    patch: Patch,
    engine: Engine,
}

impl Bench {
    fn new() -> Self {
        Self { patch: Patch::new(SR), engine: Engine::new(SR) }
    }
    fn add(&mut self, id: u32, key: &str) {
        let cmd = self.patch.add(id, find(key).unwrap(), &[]).unwrap();
        self.engine.apply(cmd);
        self.replan();
    }
    fn replan(&mut self) {
        let plan = self.patch.plan();
        self.engine.apply(plan);
    }
    fn plug(&mut self, from: (u32, u8), to: (u32, u8)) {
        assert!(self.patch.plug(from, to));
        self.replan();
    }
    fn set(&mut self, id: u32, name: &str, value: f32) {
        let index = self.patch.def(id).unwrap().counts().params.iter().position(|p| p.name == name).unwrap();
        self.engine.apply(Cmd::Param { slot: self.patch.slot(id).unwrap(), index, value });
    }
    fn insert(&mut self, machine: u32, tape: Option<u32>) {
        let cmd = self.patch.insert(machine, 0, tape).unwrap();
        self.engine.apply(cmd);
    }
    fn press(&mut self, id: u32, name: &str) {
        self.set(id, name, 1.0);
        self.play(0.02);
        self.set(id, name, 0.0);
    }
    fn play(&mut self, seconds: f32) -> Vec<f32> {
        let mut out = vec![0.0; (seconds * SR) as usize * 2];
        self.engine.render(&mut out, |_| {});
        out
    }
}

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt()
}

/// The biggest jump of the slope: a click is a corner no music at this pitch has.
fn sharpest(v: &[f32]) -> f32 {
    v.chunks(2).map(|c| c[0]).collect::<Vec<_>>().windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn an_oscillator_is_only_heard_through_a_speaker() {
    let mut b = Bench::new();
    b.add(1, "vco");
    assert!(rms(&b.play(0.3)) < 1e-6);
    b.add(2, "monitor");
    b.plug((1, 0), (2, 0));
    b.play(0.3);
    assert!(rms(&b.play(0.3)) > 0.02);
    assert!(b.patch.unplug((2, 0)));
    b.replan();
    b.play(2.5);
    assert!(rms(&b.play(0.3)) < 1e-3);
}

#[test]
fn plugging_and_pulling_never_clicks() {
    let mut b = Bench::new();
    b.add(1, "vco");
    b.add(2, "phones");
    b.set(1, "TUNE", 110.0);
    b.engine.apply(Cmd::Phones(b.patch.slot(2)));
    b.plug((1, 0), (2, 0));
    b.play(0.5);
    let steady = sharpest(&b.play(0.3));
    for n in 0..12 {
        b.patch.unplug((2, 0));
        b.replan();
        let off = sharpest(&b.play(0.0213 + n as f32 * 0.0017));
        b.plug((1, 0), (2, 0));
        let on = sharpest(&b.play(0.0171 + n as f32 * 0.0013));
        assert!(off.max(on) < steady * 30.0 + 0.01, "{off} {on} against {steady}");
    }
}

#[test]
fn a_speaker_on_the_right_is_louder_on_the_right_and_softer_from_afar() {
    let mut b = Bench::new();
    b.add(1, "noise");
    b.add(2, "monitor");
    b.plug((1, 1), (2, 0));
    let slot = b.patch.slot(2).unwrap();
    b.engine.apply(Cmd::Stand { slot, stand: oz_rack::space::Stand { at: [1.5, 1.6, 0.0], ..Default::default() } });
    b.play(0.5);
    let near = b.play(0.5);
    let ear = |v: &[f32], c: usize| rms(&v.chunks(2).map(|f| f[c]).collect::<Vec<_>>());
    assert!(ear(&near, 1) > ear(&near, 0) * 1.3, "{} {}", ear(&near, 1), ear(&near, 0));
    b.engine.apply(Cmd::Stand { slot, stand: oz_rack::space::Stand { at: [3.9, 1.6, 0.0], ..Default::default() } });
    b.play(1.5);
    assert!(rms(&b.play(0.5)) < rms(&near) * 0.8);
}

#[test]
fn headphones_carry_only_what_is_plugged_into_them() {
    let mut b = Bench::new();
    b.add(1, "vco");
    b.add(2, "monitor");
    b.add(3, "phones");
    b.plug((1, 0), (2, 0));
    b.play(0.5);
    let room = rms(&b.play(0.3));
    b.engine.apply(Cmd::Phones(b.patch.slot(3)));
    b.play(0.6);
    let worn = rms(&b.play(0.3));
    assert!(worn < room * 0.3, "{worn} {room}");
    b.plug((1, 0), (3, 0));
    b.play(0.3);
    assert!(rms(&b.play(0.3)) > 0.1);
}

#[test]
fn cables_may_go_in_circles() {
    let mut b = Bench::new();
    for (id, key) in [(1, "vco"), (2, "delay"), (3, "mix4"), (4, "phones")] {
        b.add(id, key);
    }
    b.plug((1, 0), (3, 0));
    b.plug((3, 0), (2, 0));
    b.plug((2, 0), (3, 1));
    b.plug((2, 0), (4, 0));
    b.plug((2, 1), (2, 2));
    b.engine.apply(Cmd::Phones(b.patch.slot(4)));
    let v = b.play(3.0);
    assert!(v.iter().all(|x| x.abs() <= 1.0));
    assert!(rms(&v) > 0.01);
}

#[test]
fn tape_plays_back_what_it_recorded() {
    let mut b = Bench::new();
    for (id, key) in [(1, "vco"), (2, "fourtrack"), (3, "phones")] {
        b.add(id, key);
    }
    b.plug((1, 0), (2, 0));
    b.plug((2, 0), (3, 0));
    b.engine.apply(Cmd::Phones(b.patch.slot(3)));
    b.insert(2, Some(9));
    let press = |b: &mut Bench, name: &str| b.press(2, name);
    press(&mut b, "REC");
    b.play(1.5);
    press(&mut b, "STOP");
    b.patch.unplug((2, 0));
    b.replan();
    press(&mut b, "REWIND");
    b.play(0.8);
    assert!(rms(&b.play(0.1)) < 0.01);
    press(&mut b, "PLAY");
    b.play(0.5);
    assert!(rms(&b.play(0.4)) > 0.1, "nothing on the tape");
    assert!(b.patch.reel(9).unwrap().copy(0).len() > 60_000);
}

/// Recorded in one machine, taken out, played in every other one that takes a cassette.
#[test]
fn a_cassette_plays_wherever_it_is_put() {
    let mut b = Bench::new();
    b.add(1, "vco");
    b.add(2, "cassette");
    b.plug((1, 0), (2, 0));
    b.press(2, "REC");
    b.play(0.3);
    assert!(b.patch.reel(9).is_none(), "nothing to record on");
    b.insert(2, Some(9));
    b.press(2, "REC");
    b.play(1.5);
    b.press(2, "STOP");
    b.insert(2, None);
    let long = b.patch.reel(9).unwrap().copy(0).len();
    assert!((60_000..90_000).contains(&long), "{long}");
    b.add(3, "phones");
    b.engine.apply(Cmd::Phones(b.patch.slot(3)));
    let mut heard = 0;
    for d in all().iter().filter(|d| d.counts().wells > 0) {
        b.add(4, d.key);
        let left = d.counts().outs.iter().position(|n| *n == "LEFT").unwrap() as u8;
        b.plug((4, left), (3, 0));
        assert!(rms(&b.play(0.4)) < 0.01, "{} hums", d.key);
        b.insert(4, Some(9));
        assert!(rms(&b.play(0.2)) < 0.01, "{} starts by itself", d.key);
        if let Some(p) = d.counts().params.iter().find(|p| p.name.starts_with("PLAY")) { b.press(4, &p.name) } else { b.engine.apply(Cmd::Note { slot: b.patch.slot(4).unwrap(), note: Note { note: 60, on: true, vel: 1.0 } }); }
        b.play(0.3);
        assert!(rms(&b.play(0.3)) > 0.02, "{} plays nothing", d.key);
        let sound = b.play(0.3);
        b.insert(4, None);
        let after = b.play(0.4);
        let (a, s) = (sharpest(&after), sharpest(&sound));
        assert!(a < s * 30.0 + 0.01, "{} clicks when its tape goes: {a} against {s}", d.key);
        let gone = b.patch.remove(4).unwrap();
        b.replan();
        b.engine.apply(gone);
        b.play(0.3);
        heard += 1;
    }
    assert!(heard >= 6, "{heard}");
}

#[test]
fn everybody_hears_the_same_and_a_late_guest_catches_up() {
    let build = || {
        let mut b = Bench::new();
        for (id, key) in [(1, "studio"), (2, "loopluck"), (3, "vco"), (4, "phones")] {
            b.add(id, key);
        }
        b.plug((1, 2), (2, 0));
        b.plug((2, 0), (3, 0));
        b.plug((3, 2), (4, 0));
        b.engine.apply(Cmd::Phones(b.patch.slot(4)));
        b.engine.apply(Cmd::Play { playing: true, bpm: 120.0, beat: Some(0.0) });
        b
    };
    let (mut a, mut c) = (build(), build());
    assert_eq!(a.play(2.0), c.play(2.0));
    // The guest arrives now: a fresh studio, given the beat and what the modules remember.
    let mut late = build();
    let view = a.engine.view.lock().unwrap();
    let mem = Box::new(view.looks[a.patch.slot(2).unwrap()].mem);
    let beat = view.looks[a.patch.slot(1).unwrap()].beat;
    drop(view);
    late.engine.apply(Cmd::Mem { slot: late.patch.slot(2).unwrap(), mem });
    late.engine.apply(Cmd::Play { playing: true, bpm: 120.0, beat: Some(beat) });
    a.play(1.0);
    late.play(1.0);
    let pitch = |b: &Bench| b.engine.view.lock().unwrap().looks[b.patch.slot(2).unwrap()].mem[2];
    assert_eq!(pitch(&a), pitch(&late));
}

/// Not a promise about any computer, but a big studio must be far from the edge on this one.
#[test]
fn a_hundred_modules_run_in_real_time() {
    let mut b = Bench::new();
    let mut id = 0;
    for d in all().iter().filter(|d| d.form == Form::Module) {
        id += 1;
        b.add(id, d.key);
    }
    let start = std::time::Instant::now();
    b.play(1.0);
    let load = start.elapsed().as_secs_f32();
    println!("every module at once: {:.0}% of real time ({id} modules)", load * 100.0);
    if !cfg!(debug_assertions) {
        assert!(load < 0.6, "{load}");
    }
}

/// These two say nothing until they have been given something.
#[test]
fn recorders_give_back_what_they_were_told() {
    for (key, from, rec) in [("sampler", 0u8, "REC"), ("cvrec", 2, "RECORD")] {
        let mut b = Bench::new();
        for (id, k) in [(1, "vco"), (2, key), (3, "phones")] {
            b.add(id, k);
        }
        b.engine.apply(Cmd::Play { playing: true, bpm: 120.0, beat: Some(0.0) });
        b.plug((1, 0), (2, from));
        b.plug((2, 0), (3, 0));
        b.engine.apply(Cmd::Phones(b.patch.slot(3)));
        b.set(2, rec, 1.0);
        b.play(3.0);
        b.set(2, rec, 0.0);
        b.patch.unplug((2, from));
        b.replan();
        b.play(0.5);
        let c = b.patch.def(2).unwrap().counts();
        if c.params.iter().any(|p| p.name == "PLAY") {
            b.set(2, "PLAY", 1.0);
        }
        assert!(rms(&b.play(0.6)) > 0.01, "{key}");
    }
}

/// Not a test of anything but a table to look at: how loud everything new is as it comes.
#[test]
#[ignore]
fn loudness_table() {
    for d in all().iter().filter(|d| !matches!(d.form, Form::Module)) {
        let c = d.counts();
        let mut p = defaults(d);
        for (n, q) in c.params.iter().enumerate() { if q.name.starts_with("KICK ") && (q.name.ends_with(" 1") || q.name.ends_with(" 9")) { p[n] = 1.0 } }
        let every = if c.ins.is_empty() { 0 } else { 1 };
        let start = std::time::Instant::now();
        let (peak, air, _) = run(d, &p, 6000, every, music(d), tune);
        println!("{:12} {:5.1}% air {air:4.2} peaks {:?}", d.key, start.elapsed().as_secs_f32() / 2.0 * 100.0, peak.iter().take(4).map(|v| (v * 10.0).round() / 10.0).collect::<Vec<_>>());
    }
}

#[test]
fn the_computer_plays_what_is_plugged_into_it() {
    use oz_rack::score::{Lane, Part, REST, Song, Tone};
    let mut b = Bench::new();
    for (id, key) in [(1, "computer"), (2, "glassbox"), (3, "twin"), (4, "monitor"), (5, "u_drums"), (6, "monitor")] {
        b.add(id, key);
    }
    let jack = |b: &Bench, id: u32, name: &str, out: bool| {
        let c = b.patch.def(id).unwrap().counts();
        (id, if out { c.outs } else { c.ins }.iter().position(|n| *n == name).unwrap() as u8)
    };
    let mut song = Song::default();
    let bright = b.patch.def(2).unwrap().counts().params.iter().position(|p| p.name == "BRIGHT").unwrap() as u16;
    let mut steps = vec![REST; 128];
    steps[0] = 250;
    song.patterns[0].parts[0] = Part { notes: vec![Tone { at: 0, long: 96, note: 60, vel: 100 }, Tone { at: 192, long: 96, note: 67, vel: 100 }], lanes: vec![Lane { knob: "BRIGHT".into(), at: bright, steps }] };
    song.patterns[0].parts[1].notes = vec![Tone { at: 0, long: 6, note: 0, vel: 127 }];
    b.engine.apply(Cmd::Score { slot: b.patch.slot(1).unwrap(), song: std::sync::Arc::new(song.fixed()) });
    let (synth, drums) = (jack(&b, 2, "MIDI", false), jack(&b, 5, "MIDI", false));
    b.set(2, "SPEAKER", 1.0);
    let (one, two) = (jack(&b, 1, "MIDI 1", true), jack(&b, 1, "MIDI 2", true));
    b.plug(one, synth);
    b.plug(two, drums);
    b.plug((5, 0), (6, 0));
    assert!(rms(&b.play(0.5)) < 1e-3, "it plays before anybody pressed play");
    b.engine.apply(Cmd::Play { playing: true, bpm: 120.0, beat: Some(0.0) });
    assert!(rms(&b.play(0.4)) > 0.003);
    let moved = |b: &Bench| b.engine.view.lock().unwrap().looks[b.patch.slot(2).unwrap()].moved[0];
    assert_eq!(moved(&b), (bright as u8, 1.0));
    // Pulled out in the middle of a note: nothing hangs, and the knob is its owner's again.
    b.patch.unplug(synth);
    b.patch.unplug(drums);
    b.replan();
    b.play(6.0);
    assert!(rms(&b.play(0.5)) < 1e-3, "a note hangs");
    assert_eq!(moved(&b).0, 255);
}

/// What drums and synths say they play, they play when the note comes in by cable.
#[test]
fn everything_that_plays_notes_hears_them_by_cable() {
    use oz_rack::{def::{Ctl, Group}, score::{Song, Tone}};
    for d in all().iter().filter(|d| d.counts().ins.contains(&"MIDI")) {
        let keys = d.ctls.iter().any(|c| matches!(c, Ctl::Keys { .. } | Ctl::Pads { .. }));
        if !(keys && d.group != Group::Amp && d.key != "tapekeys" || ["acidbox", "boomer", "rhythmbox", "circles", "u_drums", "u_bells"].contains(&d.key)) {
            continue;
        }
        let loud = |plays: bool| {
            let mut b = Bench::new();
            b.add(1, "computer");
            b.add(2, d.key);
            b.add(3, "monitor");
            let c = d.counts();
            for (k, p) in c.params.iter().enumerate() {
                // (Its own steps and dances off: only the note is to be heard.)
                if p.name == "SPEAKER" || p.name == "ACOUSTIC" { b.engine.apply(Cmd::Param { slot: b.patch.slot(2).unwrap(), index: k, value: 1.0 }) } else if p.name.starts_with("HITS") || d.key == "rhythmbox" && ["KICK", "SNARE", "HAT", "EXTRA"].contains(&p.name.as_str()) { b.engine.apply(Cmd::Param { slot: b.patch.slot(2).unwrap(), index: k, value: 0.0 }) } else { continue };
            }
            if d.key == "acidbox" { b.set(2, "PATTERN", 0.0); }
            let mut song = Song::default();
            if plays { song.patterns[0].parts[0].notes = vec![Tone { at: 0, long: 200, note: if keys || d.key == "acidbox" || d.key == "u_bells" { 60 } else { 0 }, vel: 110 }] }
            b.engine.apply(Cmd::Score { slot: b.patch.slot(1).unwrap(), song: std::sync::Arc::new(song.fixed()) });
            b.plug((1, 0), (2, c.ins.iter().position(|n| *n == "MIDI").unwrap() as u8));
            if !c.outs.is_empty() { b.plug((2, 0), (3, 0)); }
            b.play(0.3);
            b.engine.apply(Cmd::Play { playing: true, bpm: 120.0, beat: Some(0.0) });
            rms(&b.play(0.7))
        };
        let (with, without) = (loud(true), loud(false));
        assert!(with > without * 1.3 + 0.001, "{} stays silent: {with} {without}", d.key);
    }
}

/// Every machine has a play button of its own, and a cable is what keeps two of them together.
#[test]
fn machines_play_by_themselves_and_together_by_cable() {
    let mut b = Bench::new();
    for (id, key) in [(1, "boomer"), (2, "crunchbox"), (3, "groovebox")] {
        b.add(id, key);
    }
    let slot = |b: &Bench, id: u32| b.patch.slot(id).unwrap();
    let looks = |b: &Bench, id: u32| { let v = b.engine.view.lock().unwrap(); let l = &v.looks[b.patch.slot(id).unwrap()]; (l.beat, l.playing) };
    b.play(0.5);
    assert!((1..4).all(|id| !looks(&b, id).1), "nothing plays before it is told to");
    let one = slot(&b, 1);
    b.engine.apply(Cmd::Time { slot: one, playing: true, bpm: 90.0, beat: Some(0.0) });
    b.play(1.0);
    assert!(looks(&b, 1).1 && !looks(&b, 2).1);
    assert!((looks(&b, 1).0 - 1.5).abs() < 0.02, "{:?}", looks(&b, 1));
    // The next has its own tempo.
    let two = slot(&b, 2);
    b.engine.apply(Cmd::Time { slot: two, playing: true, bpm: 150.0, beat: Some(0.0) });
    b.play(1.0);
    assert!((looks(&b, 1).0 - 3.0).abs() < 0.02 && (looks(&b, 2).0 - 2.5).abs() < 0.02);
    // One after another down a line of cables: all where the first is, whatever they were told.
    let jack = |b: &Bench, id: u32, out: bool| { let c = b.patch.def(id).unwrap().counts(); (id, if out { c.outs.iter().position(|n| *n == oz_rack::time::SYNC_OUT) } else { c.ins.iter().position(|n| *n == oz_rack::time::SYNC) }.unwrap() as u8) };
    b.plug(jack(&b, 1, true), jack(&b, 2, false));
    b.plug(jack(&b, 2, true), jack(&b, 3, false));
    b.play(0.5);
    assert!(looks(&b, 3).1 && looks(&b, 1).0 == looks(&b, 2).0 && looks(&b, 1).0 == looks(&b, 3).0);
    b.engine.apply(Cmd::Time { slot: one, playing: false, bpm: 90.0, beat: None });
    b.play(0.1);
    assert!((1..4).all(|id| !looks(&b, id).1));
}

/// A clock that is only a voltage does as well.
#[test]
fn ticks_from_anywhere_keep_time() {
    let mut b = Bench::new();
    b.add(1, "clock");
    b.add(2, "boomer");
    b.set(1, "TEMPO", 100.0);
    let sync = b.patch.def(2).unwrap().counts().ins.iter().position(|n| *n == oz_rack::time::SYNC).unwrap() as u8;
    b.plug((1, 0), (2, sync));
    b.play(3.0);
    let v = b.engine.view.lock().unwrap();
    let l = &v.looks[b.patch.slot(2).unwrap()];
    assert!(l.playing && (l.bpm - 100.0).abs() < 1.0, "{} {}", l.playing, l.bpm);
}

#[test]
fn switched_off_it_is_silent_without_a_click() {
    let mut b = Bench::new();
    b.add(1, "vco");
    b.add(2, "phones");
    b.plug((1, 2), (2, 0));
    b.engine.apply(Cmd::Phones(b.patch.slot(2)));
    b.play(0.5);
    let slot = b.patch.slot(1).unwrap();
    let usual = sharpest(&b.play(0.2));
    b.engine.apply(Cmd::Power { slot, on: false });
    let going = b.play(0.2);
    assert!(sharpest(&going) < usual * 1.6, "{} {usual}", sharpest(&going));
    assert!(rms(&b.play(0.1)) < 1e-4);
    b.engine.apply(Cmd::Power { slot, on: true });
    let coming = b.play(0.2);
    assert!(sharpest(&coming) < usual * 1.6 && rms(&coming) > 0.01);
}

/// Whatever is wider for its SYNC jack would run into its neighbour in a rack that was saved before.
#[test]
fn a_jack_for_time_makes_nothing_wider() {
    let without: Vec<_> = all().iter().filter(|d| d.time != oz_rack::time::Time::None && !d.ctls.iter().any(|c| matches!(c, oz_rack::Ctl::In("CLOCK" | "SYNC")))).map(|d| d.key).collect();
    println!("no room for one: {without:?}");
    for d in all().iter().filter(|d| d.ctls.contains(&oz_rack::Ctl::In(oz_rack::time::SYNC))) {
        let mut old = d.clone();
        old.ctls.retain(|c| !matches!(c, oz_rack::Ctl::In(n) | oz_rack::Ctl::Out(n) if n.starts_with("SYNC")));
        let (a, b) = (oz_rack::face::face(d), oz_rack::face::face(&old));
        assert!(a.w <= b.w && a.h <= b.h.max(oz_rack::face::ROWS), "{}: {} x {} was {} x {}", d.key, a.w, a.h, b.w, b.h);
    }
}

/// Out of the box, on a table, play pressed: there has to be something to hear.
#[test]
fn what_plays_by_itself_has_something_to_play() {
    let mut silent = vec![];
    for d in all().iter().filter(|d| d.time.runs() && d.form != Form::Module && !matches!(d.key, "computer" | "loopads")) {
        let mut b = Bench::new();
        b.add(1, d.key);
        b.add(2, "phones");
        // (Steps are for people to light.)
        for p in d.counts().params.iter().filter(|p| p.name == "KICK 1" || p.name == "SNARE 5") { b.set(1, &p.name, 1.0) }
        let out = d.counts().outs.iter().position(|n| matches!(*n, "LEFT" | "OUT" | "MIX" | "ALL")).unwrap_or(0) as u8;
        b.plug((1, out), (2, 0));
        b.engine.apply(Cmd::Phones(b.patch.slot(2)));
        let slot = b.patch.slot(1).unwrap();
        b.engine.apply(Cmd::Time { slot, playing: true, bpm: 120.0, beat: Some(0.0) });
        let level = rms(&b.play(4.0));
        println!("{}: {level:.4}", d.key);
        if level < 0.002 { silent.push(d.key) }
    }
    assert!(silent.is_empty(), "{silent:?}");
}
