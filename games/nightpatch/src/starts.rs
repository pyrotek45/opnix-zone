//! Studios to begin with, wired up and playing.

use crate::{
    shared::What,
    studio::{Id, Op, Place, Room, Studio, Thing},
    things::find,
};
use oz_rack::{
    modules,
    score::{Lane, Row, SCALES, Song, TICKS, Tone},
};

/// Sets a studio up by the names on things.
pub struct Setup {
    pub studio: Studio,
    next: Id,
    /// What could not be done: a jack by the wrong name, no room for something. A test wants none.
    pub wrong: Vec<String>,
}

impl Setup {
    pub fn new(name: &str, room: Room, bpm: f32) -> Self {
        Self { studio: Studio { name: name.into(), room: room.fixed(), bpm, ..Studio::default() }, next: 1, wrong: Vec::new() }
    }

    /// Writes a song into a computer.
    fn song(&mut self, id: Id, write: impl FnOnce(&mut Song)) {
        if let Some(What::Song(song, _)) = self.studio.things.get_mut(&id).and_then(|t| t.shared.as_mut()).map(|s| &mut s.what) {
            write(song);
            **song = song.clone().fixed();
        }
    }

    pub fn done(self) -> Studio {
        assert!(!cfg!(test) || self.wrong.is_empty(), "{}: {:#?}", self.studio.name, self.wrong);
        self.studio
    }

    fn add(&mut self, thing: Thing) -> Id {
        let id = self.next;
        self.next += 1;
        let key = thing.key.clone();
        let done = self.studio.apply(&Op::Add { id, thing });
        if !done {
            self.wrong.push(format!("{key} has no room"));
        }
        // What plays cassettes has one in it.
        let wells = find(&key).map_or(0, crate::studio::wells);
        for x in 0..wells {
            let tape = Thing { color: [13, 6, 8, 3, 7][self.next as usize % 5], ..Thing::new("tape", Place::Rack { rack: id, row: 0, x: x as u16 }) };
            self.studio.apply(&Op::Add { id: self.next, thing: tape });
            self.next += 1;
        }
        id
    }

    /// Studio gear from the top down, starting so many units from the top.
    pub fn units<const N: usize>(&mut self, bay: Id, row: u8, keys: [&str; N]) -> [Id; N] {
        let mut row = row;
        keys.map(|key| {
            let id = self.add(Thing::new(key, Place::Rack { rack: bay, row, x: 0 }));
            row += crate::studio::units_of(key).unwrap_or(1);
            id
        })
    }

    /// Writes on something.
    pub fn label(&mut self, id: Id, words: &str) {
        self.studio.apply(&Op::Write { id, words: words.into() });
    }

    /// Left to left and right to right.
    pub fn pair(&mut self, from: Id, to: Id, outs: [&str; 2], ins: [&str; 2], color: u8) {
        for n in 0..2 {
            self.plug(from, to, &format!("{} > {}", outs[n], ins[n]), color);
        }
    }

    /// Stands something in the room; `y` for what is not on the floor.
    pub fn put(&mut self, key: &str, at: [f32; 3], turn: f32) -> Id {
        self.add(Thing::new(key, Place::Room { at, yaw: turn.to_radians() }))
    }

    pub fn paint(&mut self, id: Id, color: u8) -> Id {
        self.studio.apply(&Op::Paint { id, color });
        id
    }

    /// On top of a table: across and forward from its middle.
    pub fn on(&mut self, key: &str, table: Id, x: f32, z: f32, turn: f32) -> Id {
        let (at, yaw, top) = match self.studio.things.get(&table) {
            Some(Thing { key, place: Place::Room { at, yaw }, .. }) => (*at, *yaw, find(key).and_then(|i| i.top).unwrap_or(0.0)),
            _ => ([0.0; 3], 0.0, 0.0),
        };
        // (The big desk has a shelf along its back.)
        let top = if z < -0.22 && self.studio.things.get(&table).is_some_and(|t| t.key == "desk_big") { top + 0.145 } else { top };
        let (s, c) = yaw.sin_cos();
        self.add(Thing::new(key, Place::Room { at: [at[0] + x * c + z * s, at[1] + top, at[2] - x * s + z * c], yaw: yaw + turn.to_radians() }))
    }

    /// Modules side by side, from the left.
    pub fn row<const N: usize>(&mut self, rack: Id, row: u8, keys: [&str; N]) -> [Id; N] {
        let mut x = 0;
        keys.map(|key| {
            let place = self.studio.slot(key, rack, row, x, None).unwrap_or(Place::Rack { rack, row, x });
            if let Place::Rack { x: at, .. } = place {
                x = at + crate::studio::halves(key).unwrap_or(1);
            }
            self.add(Thing::new(key, place))
        })
    }

    /// Turns a knob, by the name on it.
    pub fn set(&mut self, id: Id, all: &[(&str, f32)]) {
        let Some(m) = self.studio.things.get(&id).and_then(|t| find(&t.key)?.module()) else { return };
        let params = modules::all()[m].counts().params;
        for (name, value) in all {
            let n = params.iter().position(|p| p.name == *name);
            if n.is_none() {
                self.wrong.push(format!("{} has no {name}", modules::all()[m].key));
            }
            if let Some(n) = n {
                self.nth(id, n, *value);
            }
        }
    }
    pub fn nth(&mut self, id: Id, index: usize, value: f32) {
        self.studio.apply(&Op::Param { id, index: index as u16, value });
    }

    /// `"OUT > IN"`, by the names on the jacks.
    pub fn plug(&mut self, from: Id, to: Id, names: &str, color: u8) {
        let jacks = |id: Id| self.studio.things.get(&id).and_then(|t| find(&t.key)?.module()).map(|m| modules::all()[m].counts());
        let (Some(a), Some(b), Some((out, into))) = (jacks(from), jacks(to), names.split_once(" > ")) else { return };
        let ends = (a.outs.iter().position(|n| *n == out), b.ins.iter().position(|n| *n == into));
        if ends.0.is_none() || ends.1.is_none() {
            let key = |id: Id| self.studio.things.get(&id).map(|t| t.key.clone()).unwrap_or_default();
            self.wrong.push(format!("{} has no {names} to {}", key(from), key(to)));
        }
        if let (Some(a), Some(b)) = ends {
            self.studio.apply(&Op::Plug { from: (from, a as u8), to: (to, b as u8), color });
        }
    }
}

const RED: u8 = 0;
const ORANGE: u8 = 1;
const YELLOW: u8 = 2;
const GREEN: u8 = 3;
const MINT: u8 = 4;
const BLUE: u8 = 5;
const VIOLET: u8 = 7;
const PINK: u8 = 8;
const WHITE: u8 = 9;

/// A lived-in room over the city, with a whole band patched up.
/// Studios to start from.
pub const ALL: [(&str, fn() -> Studio); 5] = [("NIGHT STUDIO", night), ("THE BIG ROOM", big_room), ("THE LOUNGE", lounge), ("CABIN", cabin), ("EMPTY ROOM", empty)];

pub fn night() -> Studio {
    let room = Room { size: [9.4, 3.2, 7.4], wall: 0, wall_color: 7, floor: 0, windows: [2, 0, 0, 0], outside: 0, light: 0.42, strip: 11, strip_light: 0.55, panel_light: 0.6 };
    let mut s = Setup::new("NIGHT STUDIO", room, 104.0);

    // The desk, under the window.
    let desk = s.put("desk_big", [0.2, 0.0, -2.75], 0.0);
    let mix = s.on("desk", desk, -0.42, -0.02, 0.0);
    let tape = s.on("fourtrack", desk, 0.07, -0.02, 0.0);
    let master = s.on("master", desk, 0.44, 0.02, 0.0);
    let phones = s.on("phones", desk, 0.66, 0.02, 0.0);
    let pads = s.on("pads", desk, -0.9, 0.12, 0.0);
    let keys = s.on("keys", desk, 0.05, 0.33, 0.0);
    let shelf = 0.76 + 0.145;
    let left = s.put("monitor", [0.2 - 0.95, shelf, -3.1], 22.0);
    let right = s.put("monitor", [0.2 + 0.95, shelf, -3.1], -22.0);
    let lamp = s.on("lamp_lava", desk, 1.02, 0.1, 0.0);
    s.paint(lamp, 12);
    let bonsai = s.put("plant_bonsai", [0.2, shelf, -3.1], 0.0);
    s.paint(bonsai, 6);
    s.on("mug", desk, 0.82, 0.3, 40.0);
    s.put("chair", [0.2, 0.0, -1.75], 180.0);
    let sub = s.put("subwoofer", [-1.6, 0.0, -3.2], 15.0);

    // The big rack on the left wall, everything the band needs.
    let rack = s.put("rack_wall", [-4.46, 0.0, -1.1], 90.0);
    let [clock, euclid, trig, burst, bass_seq, luck, quant, slow, wob] = s.row(rack, 0, ["studio", "euclid", "trig16", "burst", "seq8", "loopluck", "quant", "lfo", "wobble"]);
    let [chords, chord, swarm, twin, sub_osc, fm, string, mallet, vowel, noise] = s.row(rack, 1, ["seq8", "chord", "swarm", "twin", "sub", "fm2", "string", "mallet", "vowel", "noise"]);
    let [kick, snare, hat, clap, rim, shaker, bell, ladder, svf, acid, lpg] = s.row(rack, 2, ["kick", "snare", "hat", "clap", "rim", "shaker", "bell", "ladder", "svf", "acid", "lpg"]);
    let [env, shapes, vca, vca2, drums, lead, echo, chorus, room, duck, comp] = s.row(rack, 3, ["adsr", "ad2", "vca", "vca", "mixst", "mixst", "tapeecho", "chorus", "reverb", "duck", "comp"]);
    let [scope, spectrum, meter, lights, orbit, random, chaos, mult, life, harm] = s.row(rack, 4, ["scope", "spectrum", "meter", "lights", "orbit", "random", "chaos", "mult", "life", "harm"]);

    // Drums.
    s.plug(clock, trig, "1/16 > CLOCK", WHITE);
    s.plug(clock, trig, "START > RESET", WHITE);
    for (line, steps) in [(0, [0, 7, 10].as_slice()), (1, &[4, 12]), (2, &[2, 6, 10, 14, 15]), (3, &[3, 11, 14])] {
        for step in steps {
            s.nth(trig, line * 16 + step, 1.0);
        }
    }
    s.plug(trig, kick, "A > TRIG", RED);
    s.plug(trig, snare, "B > TRIG", RED);
    s.plug(trig, clap, "B > TRIG", RED);
    s.plug(trig, hat, "C > TRIG", ORANGE);
    s.plug(trig, rim, "D > TRIG", ORANGE);
    s.set(kick, &[("TUNE", 46.0), ("DECAY", 0.42), ("PUNCH", 0.55)]);
    s.plug(kick, drums, "OUT > IN 1", RED);
    s.plug(snare, drums, "OUT > IN 2", ORANGE);
    s.plug(hat, drums, "OUT > IN 3", YELLOW);
    s.plug(rim, drums, "OUT > IN 4", YELLOW);
    s.set(drums, &[("LEVEL 1", 0.75), ("LEVEL 2", 0.42), ("LEVEL 3", 0.3), ("LEVEL 4", 0.32), ("PAN 3", 0.3), ("PAN 4", -0.45), ("SEND 2", 0.25), ("SEND 4", 0.4)]);

    // Bass.
    s.plug(clock, euclid, "1/16 > CLOCK", WHITE);
    s.set(euclid, &[("HITS A", 7.0), ("TURN A", 0.0), ("HITS B", 5.0), ("TURN B", 3.0)]);
    s.plug(euclid, bass_seq, "A > CLOCK", GREEN);
    s.plug(clock, bass_seq, "START > RESET", WHITE);
    for (n, v) in [-24.0, -24.0, -12.0, -24.0, -21.0, -24.0, -17.0, -14.0].into_iter().enumerate() {
        s.nth(bass_seq, n, v);
    }
    s.plug(bass_seq, twin, "PITCH > PITCH", GREEN);
    s.plug(twin, acid, "MIX > IN", GREEN);
    s.plug(euclid, acid, "A > GATE", MINT);
    s.plug(euclid, shapes, "A > TRIG A", MINT);
    s.set(acid, &[("CUTOFF", 260.0), ("RESONANCE", 0.45), ("ENVELOPE", 0.5), ("DECAY", 0.22)]);
    s.set(shapes, &[("FALL A", 0.34), ("FALL B", 0.8)]);
    s.plug(acid, vca, "OUT > IN", GREEN);
    s.plug(shapes, vca, "A > CV", MINT);
    s.plug(vca, lead, "OUT > IN 1", GREEN);

    // Chords, turning over every bar.
    s.plug(clock, chords, "BAR > CLOCK", WHITE);
    s.plug(clock, chords, "START > RESET", WHITE);
    for (n, v) in [-12.0, -16.0, -9.0, -14.0].into_iter().enumerate() {
        s.nth(chords, n, v);
    }
    s.set(chords, &[("LENGTH", 4.0)]);
    s.plug(chords, chord, "PITCH > PITCH", BLUE);
    s.set(chord, &[("SHAPE", 6.0), ("WAVE", 0.35), ("WIDE", 0.5)]);
    s.plug(chord, ladder, "LEFT > IN", BLUE);
    s.plug(slow, ladder, "TRI > CUTOFF", VIOLET);
    s.set(slow, &[("RATE", 0.07), ("DEPTH", 0.6)]);
    s.set(ladder, &[("CUTOFF", 720.0), ("RESONANCE", 0.3), ("CV", 0.35)]);
    // (Swelling with every bar, and gone when the clock stops.)
    s.plug(chords, env, "GATE > GATE", MINT);
    s.set(env, &[("ATTACK", 0.25), ("SUSTAIN", 0.8), ("RELEASE", 1.6)]);
    s.plug(ladder, vca2, "LOW 24 > IN", BLUE);
    s.plug(env, vca2, "ENV > CV", MINT);
    s.plug(vca2, chorus, "OUT > LEFT", BLUE);
    s.plug(chorus, lead, "LEFT > IN 2", BLUE);
    s.plug(chorus, lead, "RIGHT > IN 3", BLUE);

    // A melody of chance, on a string.
    s.plug(clock, luck, "1/8 > CLOCK", WHITE);
    s.set(luck, &[("LOCK", 0.86), ("RANGE", 0.5), ("SCALE", 4.0)]);
    s.plug(luck, quant, "PITCH > IN 1", PINK);
    s.set(quant, &[("SHIFT", 12.0), ("SCALE", 4.0)]);
    s.plug(quant, string, "OUT 1 > PITCH", PINK);
    s.plug(luck, string, "GATE > PLUCK", PINK);
    s.plug(string, echo, "OUT > LEFT", PINK);
    s.set(echo, &[("TIME", 0.433), ("AGAIN", 0.45), ("MIX", 0.42)]);
    s.plug(echo, lead, "LEFT > IN 4", PINK);
    s.set(lead, &[("LEVEL 1", 0.55), ("LEVEL 2", 0.34), ("LEVEL 3", 0.34), ("LEVEL 4", 0.55), ("PAN 2", -0.7), ("PAN 3", 0.7), ("PAN 4", 0.2), ("SEND 2", 0.3), ("SEND 3", 0.3), ("SEND 4", 0.55)]);
    s.plug(lead, room, "SEND > LEFT", VIOLET);
    s.set(room, &[("MIX", 1.0), ("DECAY", 3.2)]);
    s.plug(room, lead, "LEFT > BACK L", VIOLET);
    s.plug(room, lead, "RIGHT > BACK R", VIOLET);
    s.plug(lead, duck, "LEFT > LEFT", MINT);
    s.plug(lead, duck, "RIGHT > RIGHT", MINT);
    s.plug(trig, duck, "A > TRIG", RED);
    s.set(duck, &[("AMOUNT", 0.45)]);
    s.plug(drums, comp, "LEFT > LEFT", ORANGE);
    s.plug(drums, comp, "RIGHT > RIGHT", ORANGE);

    // Things to look at.
    s.plug(ladder, scope, "BAND > IN", BLUE);
    s.plug(duck, spectrum, "LEFT > IN", MINT);
    s.plug(comp, meter, "LEFT > LEFT", ORANGE);
    s.plug(comp, meter, "RIGHT > RIGHT", ORANGE);
    s.plug(comp, lights, "LEFT > IN", ORANGE);
    s.plug(chaos, orbit, "X > X", VIOLET);
    s.plug(chaos, orbit, "Y > Y", VIOLET);
    s.plug(clock, life, "1/8 > CLOCK", WHITE);
    let _ = (burst, wob, swarm, sub_osc, fm, mallet, vowel, noise, shaker, bell, svf, lpg, random, mult, harm);

    // Over to the desk, where people mix.
    for (n, (from, names, pan)) in [(duck, "LEFT > 1", -0.8), (duck, "RIGHT > 2", 0.8), (comp, "LEFT > 3", -0.6), (comp, "RIGHT > 4", 0.6)].into_iter().enumerate() {
        s.plug(from, mix, names, [MINT, MINT, ORANGE, ORANGE][n]);
        s.nth(mix, n * 6 + 3, pan);
    }
    let night = s.put("stand_keys", [2.55, 0.0, -2.35], -28.0);
    let poly = s.on("poly", night, 0.0, 0.0, 0.0);
    s.plug(poly, mix, "LEFT > 5", YELLOW);
    s.plug(poly, mix, "RIGHT > 6", YELLOW);
    s.plug(pads, mix, "LEFT > 7", RED);
    s.plug(tape, mix, "LEFT > 8", WHITE);
    s.plug(poly, tape, "LEFT > IN 1", YELLOW);
    s.plug(pads, tape, "LEFT > IN 2", RED);
    s.plug(mix, master, "LEFT > LEFT", WHITE);
    s.plug(mix, master, "RIGHT > RIGHT", WHITE);
    s.plug(master, left, "LEFT > IN", WHITE);
    s.plug(master, right, "RIGHT > IN", WHITE);
    s.plug(left, sub, "THRU > IN", WHITE);
    s.plug(mix, phones, "PHONES L > LEFT", WHITE);
    s.plug(mix, phones, "PHONES R > RIGHT", WHITE);
    s.set(sub, &[("LEVEL", 0.45)]);
    // The keyboard on the desk plays the harmonics.
    s.plug(keys, harm, "PITCH > PITCH", YELLOW);

    // To live in.
    s.put("stool", [2.2, 0.0, -1.55], 0.0);
    let rug = s.put("rug_long", [0.4, 0.0, 0.7], 0.0);
    s.paint(rug, 9);
    s.put("sofa", [0.5, 0.0, 2.95], 180.0);
    let table = s.put("table_low", [0.5, 0.0, 1.6], 0.0);
    s.on("globe", table, -0.32, 0.05, 0.0);
    s.on("mug", table, 0.25, -0.1, 120.0);
    s.put("armchair", [2.7, 0.0, 1.9], -125.0);
    s.put("piano", [4.32, 0.0, -0.6], -90.0);
    s.put("bench", [3.55, 0.0, -0.6], 90.0);
    s.put("drumkit", [-2.6, 0.0, 2.3], 145.0);
    let seat = s.put("stool", [-2.95, 0.0, 2.95], 0.0);
    s.paint(seat, 0);
    s.put("plant_split", [4.05, 0.0, -3.0], 0.0);
    s.put("plant_palm", [4.1, 0.0, 3.1], 0.0);
    s.put("plant_snake", [-2.7, 0.0, -3.3], 0.0);
    s.put("plant_hang", [-1.9, 3.2, -3.1], 0.0);
    s.put("lamp_floor", [2.0, 0.0, 3.2], 0.0);
    s.put("lamp_paper", [2.9, 3.2, 1.4], 0.0);
    s.put("neon_wave", [0.5, 1.95, 3.7], 180.0);
    let bar = s.put("lamp_bar", [4.7, 2.0, -0.6], -90.0);
    s.paint(bar, 12);
    s.put("foam", [-4.7, 1.6, 1.6], 90.0);
    s.put("foam", [-4.7, 1.6, 2.55], 90.0);
    s.put("panel_wood", [4.7, 1.75, 1.6], -90.0);
    s.put("poster_sun", [-1.5, 1.7, 3.7], 180.0);
    s.put("poster_robot", [2.35, 1.75, 3.7], 180.0);
    s.put("cat", [1.6, 0.0, 0.2], 200.0);
    let shelf = s.put("shelf_records", [-0.0, 0.0, -0.0], 0.0);
    s.studio.apply(&Op::Move { id: shelf, place: Place::Room { at: [4.48, 0.0, 1.05], yaw: -std::f32::consts::FRAC_PI_2 } });
    s.on("turntable", shelf, 0.3, 0.0, 0.0);
    s.on("books", shelf, -0.5, 0.0, 10.0);
    s.done()
}

/// Machines that play by themselves, a dance floor, and a big screen that watches the music.
pub fn lounge() -> Studio {
    let room = Room { size: [11.0, 3.6, 8.6], wall: 0, wall_color: 8, floor: 1, windows: [0, 2, 0, 0], outside: 1, light: 0.34, strip: 6, strip_light: 0.8, panel_light: 0.7 };
    let mut s = Setup::new("THE LOUNGE", room, 118.0);
    let desk = s.put("desk_big", [-3.4, 0.0, -3.2], 0.0);
    let mix = s.on("desk", desk, -0.42, -0.02, 0.0);
    let master = s.on("master", desk, 0.3, 0.02, 0.0);
    let phones = s.on("phones", desk, 0.62, 0.02, 0.0);
    let left = s.put("monitor", [-4.5, 0.905, -3.55], 22.0);
    let right = s.put("monitor", [-2.3, 0.905, -3.55], -22.0);
    s.put("bar_stool", [-3.4, 0.0, -2.3], 0.0);
    let one = s.put("cart", [-1.55, 0.0, -3.2], 0.0);
    let groove = s.on("groovebox", one, 0.0, 0.0, 0.0);
    let two = s.put("cart", [-5.0, 0.0, -1.4], 90.0);
    let acid = s.on("acidbox", two, 0.0, 0.0, 0.0);
    let three = s.put("cart", [-5.0, 0.0, 0.3], 90.0);
    let lead = s.on("leadbox", three, 0.0, 0.0, 0.0);
    s.plug(groove, mix, "LEFT > 1", ORANGE);
    s.plug(groove, mix, "RIGHT > 2", ORANGE);
    s.nth(mix, 3, -0.8);
    s.nth(mix, 9, 0.8);
    s.plug(acid, mix, "OUT > 3", GREEN);
    s.plug(lead, mix, "OUT > 4", PINK);
    s.plug(mix, master, "LEFT > LEFT", WHITE);
    s.plug(mix, master, "RIGHT > RIGHT", WHITE);
    s.plug(master, left, "LEFT > IN", WHITE);
    s.plug(master, right, "RIGHT > IN", WHITE);
    s.plug(mix, phones, "PHONES L > LEFT", WHITE);
    s.plug(mix, phones, "PHONES R > RIGHT", WHITE);
    let screen = s.put("wallscreen", [1.6, 1.95, -4.28], 0.0);
    s.nth(screen, 0, 4.0);
    s.plug(master, screen, "LEFT > LEFT", BLUE);
    s.plug(master, screen, "RIGHT > RIGHT", BLUE);
    s.put("dancefloor", [1.6, 0.0, -1.5], 0.0);
    s.put("disco", [1.6, 3.6, -1.5], 0.0);
    for (x, turn) in [(-0.4, 0.0), (3.6, 0.0)] {
        let lamp = s.put("spot", [x, 3.6, 0.6], turn + 180.0);
        s.nth(lamp, 1, if x < 0.0 { 0.55 } else { 0.9 });
        s.plug(groove, lamp, "KICK > LEFT", RED);
    }
    let laser = s.put("laser", [1.6, 0.0, -3.9], 0.0);
    s.plug(groove, laser, "CHORDS > LEFT", MINT);
    let tubes = s.put("tubes", [4.2, 0.0, -3.7], -20.0);
    s.plug(groove, tubes, "DRUMS > LEFT", YELLOW);
    s.put("sofa", [1.2, 0.0, 2.4], 180.0);
    s.put("sofa", [3.6, 0.0, 2.4], 180.0);
    let table = s.put("table_low", [2.4, 0.0, 1.2], 0.0);
    s.on("rubber_duck", table, 0.2, 0.0, 30.0);
    s.on("pizza", table, -0.25, 0.0, 10.0);
    s.put("arcade", [-1.2, 0.0, 3.8], 180.0);
    s.put("vending", [-2.4, 0.0, 3.8], 180.0);
    s.put("football", [-3.2, 0.0, 1.8], 0.0);
    s.put("neon_wave", [2.4, 2.2, 4.3], 180.0);
    s.put("poster_cat", [-3.8, 1.75, 4.3], 180.0);
    s.put("poster_moon", [-4.8, 1.75, 4.3], 180.0);
    s.put("plant_palm", [4.9, 0.0, 3.7], 0.0);
    s.put("plant_split", [-5.0, 0.0, 3.7], 0.0);
    s.put("whiteboard", [-5.5, 1.75, 2.0], 90.0);
    s.done()
}

/// A recording studio: the big desk, wide racks full of gear, amplifiers, and everything on tape.
/// Three patterns of four bars over A minor, F, C and G, and a song made of them.
fn first_song(song: &mut Song) {
    let tone = |step: u32, long: u32, note: u8, vel: u8| Tone { at: (step * TICKS) as u16, long: (long * TICKS) as u16, note, vel };
    let chords = [[57, 60, 64, 67], [53, 57, 60, 64], [55, 60, 64, 67], [55, 59, 62, 69]];
    (song.key, song.scale) = (9, SCALES.iter().position(|s| s.0 == "MINOR").unwrap_or(0) as u8);
    song.swing = 10;
    for (p, pattern) in song.patterns.iter_mut().take(3).enumerate() {
        pattern.bars = 4;
        for bar in 0..4 {
            let b = bar as u32 * 16;
            let mut drum = |note: u8, steps: &[u32], vel: u8| pattern.parts[0].notes.extend(steps.iter().map(|s| tone(b + s, 1, note, if s % 4 == 0 { vel } else { vel - 30 })));
            if p < 2 { drum(0, &[0, 3, 10], 112) }
            if p == 1 { drum(1, &[4, 12], 105) }
            if p == 1 && bar == 3 { drum(1, &[14, 15], 90) }
            drum(3, if p == 1 { &[0, 2, 4, 6, 8, 10, 12, 14, 15] } else { &[2, 6, 10, 14] }, 90);
            if p == 2 { drum(7, &[0, 2, 3, 4, 6, 8, 10, 11, 12, 14], 80) }
            for n in chords[bar] {
                if p == 1 {
                    pattern.parts[1].notes.extend([(0, 3), (6, 2), (10, 4)].map(|(s, l)| tone(b + s, l, n, 92)));
                } else {
                    pattern.parts[1].notes.push(tone(b, 15, n, 80));
                }
            }
            if p > 0 {
                for (k, s) in [0u32, 3, 6, 8, 11, 14].into_iter().enumerate() {
                    pattern.parts[2].notes.push(tone(b + s, 2, chords[bar][[0, 2, 3, 1, 2, 3][k]] + if k == 4 { 24 } else { 12 }, 70 + (k as u8 % 3) * 14));
                }
            }
        }
        // The keyboard opens slowly.
        let from = [0.25, 0.45, 0.2][p];
        pattern.parts[1].lanes.push(Lane { knob: "CUTOFF".into(), at: 0, steps: (0..64).map(|s| ((from + s as f32 / 64.0 * [0.2, 0.25, 0.4][p]) * 250.0) as u8).collect() });
    }
    song.rows = [(0, 1), (1, 2), (2, 1), (1, 2)].map(|(pattern, times)| Row { pattern, times, mutes: 0 }).to_vec();
    song.cue.song = true;
}

pub fn big_room() -> Studio {
    const LR: [&str; 2] = ["LEFT", "RIGHT"];
    let room = Room { size: [12.0, 3.4, 9.4], wall: 2, wall_color: 4, floor: 5, windows: [2, 0, 0, 0], outside: 1, light: 0.4, strip: 1, strip_light: 0.45, panel_light: 0.62 };
    let mut s = Setup::new("THE BIG ROOM", room, 96.0);

    // The desk, the loudspeakers behind it, a rack at each hand.
    let desk = s.put("console", [0.0, 0.0, -2.5], 0.0);
    let towers = [s.put("tower", [-1.55, 0.0, -4.0], 14.0), s.put("tower", [1.55, 0.0, -4.0], -14.0)];
    let sub = s.put("subwoofer", [0.0, 0.0, -4.15], 0.0);
    s.put("chair", [0.0, 0.0, -1.35], 180.0);
    s.put("rug_long", [0.0, 0.0, -1.2], 0.0);
    let left = s.put("bay_mid", [-1.62, 0.0, -2.15], 38.0);
    let right = s.put("bay_mid", [1.62, 0.0, -2.15], -38.0);
    let [see, glue, tone, warm, wall, meter] = s.units(left, 0, ["u_see", "u_bus", "u_air", "u_warmth", "u_wall", "u_loud"]);
    let [hall, plate, echo, side, pump, bass_mu, _, _] = s.units(right, 0, ["x_hall", "x_plate", "x_echo", "u_fast", "u_pump", "u_mu", "x_cloud", "x_jet"]);

    // Two more along the wall, ready for anything.
    let far = s.put("bay_tall", [-5.6, 0.0, -2.6], 90.0);
    s.units(far, 0, ["u_ten", "u_eq", "u_bands", "u_light", "u_strip", "u_pre", "u_sweep", "u_twin", "u_gate", "u_ess", "u_punch", "u_quiet", "u_spark", "u_wide", "u_line", "u_phones", "u_bay"]);
    let low = s.put("bay_tall", [-5.6, 0.0, -1.62], 90.0);
    let [.., bells, _] = s.units(low, 0, ["x_spring", "x_pitch", "x_mouth", "x_ring", "x_gated", "x_wide", "x_phase", "x_every", "x_crush", "x_spin", "u_bells", "u_drums"]);

    // Drum machines.
    let bench = s.put("desk_corner", [-3.4, 0.0, 4.1], 180.0);
    let boom = s.on("boomer", bench, 1.2, 0.0, 0.0);
    let crunch = s.on("crunchbox", bench, 0.62, 0.0, 0.0);
    let circles = s.on("circles", bench, 0.14, 0.0, 0.0);
    s.on("loopads", bench, -0.3, 0.0, 0.0);
    let rhythm = s.on("rhythmbox", bench, -0.76, 0.0, 0.0);
    for quiet in [boom, crunch, circles, rhythm] {
        s.set(quiet, &[("SPEAKER", 0.0)]);
    }
    s.on("lamp_mushroom", bench, -1.3, 0.0, 0.0);
    s.plug(boom, desk, "KICK > 1", RED);
    s.plug(boom, desk, "SNARE > 2", RED);
    s.plug(boom, desk, "HATS > 3", RED);
    s.pair(circles, desk, LR, ["11", "12"], ORANGE);

    // Guitars, their pedals and amplifiers.
    let guitar = s.put("guitar", [3.4, 0.0, 0.9], -60.0);
    let bass = s.put("bassguitar", [3.5, 0.0, 2.1], -75.0);
    s.put("amp_stack", [5.72, 0.0, -2.3], -90.0);
    let tweed = s.put("amp_tweed", [5.75, 0.0, -1.3], -90.0);
    s.put("amp_clean", [5.75, 0.0, -0.45], -90.0);
    let deep = s.put("amp_bass", [5.66, 0.0, 0.5], -90.0);
    s.put("amp_night", [5.72, 0.0, 1.45], -90.0);
    s.put("amp_spin", [5.65, 0.0, 2.4], -90.0);
    s.put("amp_cold", [5.75, 0.0, 3.3], -90.0);
    let fuzz = s.put("pd_warm", [4.2, 0.0, -0.3], -90.0);
    let shake = s.put("pd_swirl", [4.2, 0.0, 0.0], -90.0);
    for (n, key) in ["pd_fuzz", "pd_wah", "pd_iron", "pd_octave", "pd_twin", "pd_hold"].into_iter().enumerate() {
        s.put(key, [4.2, 0.0, -1.95 + n as f32 * 0.26], -90.0);
    }
    let squash = s.put("pd_squash", [4.3, 0.0, 1.6], -90.0);
    s.set(guitar, &[("PLAY", 1.0), ("ACOUSTIC", 0.0)]);
    s.set(bass, &[("ACOUSTIC", 0.0)]);
    // Somebody has to pluck them until you do: two rows of steps in a case on the floor.
    let case = s.put("rack_desk", [3.1, 0.0, -0.4], -50.0);
    let [clock, walk, chords, euclid] = s.row(case, 0, ["studio", "seq8", "seq8", "euclid"]);
    s.plug(clock, euclid, "1/16 > CLOCK", WHITE);
    s.plug(euclid, walk, "A > CLOCK", GREEN);
    s.plug(clock, walk, "START > RESET", WHITE);
    s.plug(clock, chords, "BAR > CLOCK", WHITE);
    s.plug(clock, chords, "START > RESET", WHITE);
    for (n, v) in [-3.0, -3.0, 0.0, -3.0, 4.0, 2.0, 0.0, -5.0].into_iter().enumerate() {
        s.nth(walk, n, v);
    }
    for (n, v) in [-3.0, -7.0, 0.0, -5.0].into_iter().enumerate() {
        s.nth(chords, n, v);
    }
    s.set(chords, &[("LENGTH", 4.0)]);
    s.plug(walk, bass, "PITCH > PITCH", GREEN);
    s.plug(walk, bass, "GATE > GATE", GREEN);
    s.plug(chords, guitar, "PITCH > PITCH", YELLOW);
    s.plug(clock, guitar, "1/4 > GATE", YELLOW);
    s.plug(guitar, fuzz, "OUT > IN", YELLOW);
    s.plug(fuzz, shake, "OUT > IN", YELLOW);
    s.plug(shake, tweed, "OUT > IN", YELLOW);
    s.plug(tweed, desk, "LINE > 5", YELLOW);
    s.plug(bass, squash, "OUT > IN", GREEN);
    s.plug(squash, deep, "OUT > IN", GREEN);
    s.plug(deep, bass_mu, "LINE > LEFT", GREEN);
    s.plug(bass_mu, desk, "LEFT > 4", GREEN);

    // A keyboard that makes way for the kick.
    let keys = s.put("poly", [-2.6, 0.0, 0.7], 160.0);
    s.pair(keys, side, LR, LR, BLUE);
    s.plug(boom, side, "KICK > KEY", RED);
    s.pair(side, desk, LR, ["7", "8"], BLUE);

    // The computer: it plays the drums, the keyboard and the bells, and the big screen shows how.
    let office = s.put("desk_mid", [-5.5, 0.0, 1.0], 90.0);
    let computer = s.on("computer", office, 0.0, 0.0, 0.0);
    s.put("chair", [-4.55, 0.0, 1.0], -90.0);
    let screen = s.put("wallscreen", [5.95, 2.2, 0.0], -90.0);
    s.set(screen, &[("CHANNEL", 8.0)]);
    s.plug(computer, boom, "MIDI 1 > MIDI", ORANGE);
    s.plug(computer, keys, "MIDI 2 > MIDI", ORANGE);
    s.plug(computer, bells, "MIDI 3 > MIDI", ORANGE);
    s.pair(bells, desk, LR, ["13", "14"], ORANGE);
    s.song(computer, first_song);

    // For when the take is done.
    s.put("games_table", [-2.55, 0.0, 2.2], 0.0);
    s.put("bar_stool", [-2.55, 0.0, 3.05], 180.0);
    s.put("bar_stool", [-2.55, 0.0, 1.35], 0.0);
    s.put("dartboard", [-5.98, 1.62, 2.75], 90.0);
    s.put("arcade_duo", [-5.56, 0.0, 4.0], 90.0);
    // Something to throw, and somewhere to throw it.
    s.put("hoop", [2.2, 2.15, 4.7], 180.0);
    s.put("ball", [2.6, 0.0, 3.4], 0.0);

    // Rooms and echoes, on the sends.
    s.plug(desk, hall, "AUX 1 > LEFT", VIOLET);
    s.pair(hall, plate, LR, LR, VIOLET);
    s.pair(plate, desk, LR, ["RET 1 L", "RET 1 R"], VIOLET);
    s.set(hall, &[("MIX", 1.0)]);
    s.set(plate, &[("MIX", 0.2)]);
    s.set(echo, &[("MIX", 0.3)]);

    // Everything with tape in it.
    let table = s.put("desk_big", [1.2, 0.0, 4.0], 180.0);
    let deck = s.on("cassette", table, 0.88, 0.05, 0.0);
    let delay = s.on("tapedelay", table, 0.33, 0.05, 0.0);
    s.on("fourtrack", table, -0.22, 0.05, 0.0);
    s.on("player", table, -0.62, 0.1, 0.0);
    s.on("dubdeck", table, -0.95, 0.05, 0.0);
    for (n, words) in ["DEMOS", "RAIN ON THE ROOF", "DO NOT ERASE", "SIDE B"].into_iter().enumerate() {
        let tape = s.on("tape", table, -0.5 + n as f32 * 0.14, 0.37, 8.0 - n as f32 * 7.0);
        s.paint(tape, [13, 6, 8, 7][n]);
        s.label(tape, words);
    }
    s.on("lamp_desk", table, 1.08, -0.3, 200.0);
    s.on("lamp_salt", table, -1.08, -0.3, 0.0);
    let round = s.put("table_low", [3.2, 0.0, 4.2], 180.0);
    s.on("boombox", round, 0.15, 0.0, 0.0);
    s.on("tape_case", round, -0.42, 0.0, 0.0);
    s.plug(desk, delay, "AUX 2 > LEFT", PINK);
    s.pair(delay, desk, LR, ["RET 2 L", "RET 2 R"], PINK);
    s.set(delay, &[("INPUT", 0.6)]);

    // The way out: glue, tone, tape colour, a wall, the needles, the master.
    let end = s.put("table_round", [2.62, 0.0, -2.9], 0.0);
    let master = s.on("master", end, 0.0, 0.0, 0.0);
    for w in [desk, glue, tone, warm, wall, meter, see, master].windows(2) {
        s.pair(w[0], w[1], LR, LR, WHITE);
    }
    s.pair(wall, deck, LR, LR, MINT);
    s.pair(deck, desk, LR, ["9", "10"], MINT);
    s.set(master, &[("LEVEL", 0.55)]);
    s.plug(master, towers[0], "LEFT > IN", WHITE);
    s.plug(master, towers[1], "RIGHT > IN", WHITE);
    s.plug(towers[0], sub, "THRU > IN", WHITE);
    let ears = s.put("phones", [-0.45, 0.0, -3.4], 0.0);
    s.pair(desk, ears, ["PHONE L", "PHONE R"], LR, WHITE);
    let _ = (pump, echo);

    let strip = |n: usize, k: usize| n * 12 + k;
    for (n, level, hall, echo, pan) in [(0, 0.7, 0.0, 0.0, 0.0), (1, 0.64, 0.25, 0.1, 0.0), (2, 0.55, 0.1, 0.0, 0.2), (3, 0.72, 0.0, 0.0, 0.0), (4, 0.66, 0.2, 0.25, -0.3), (6, 0.6, 0.3, 0.1, -0.7), (7, 0.6, 0.3, 0.1, 0.7), (10, 0.34, 0.2, 0.2, -0.5), (11, 0.34, 0.2, 0.2, 0.5)] {
        let params = crate::reach::counts()[find("console").and_then(|i| i.module()).unwrap_or(0)].params.clone();
        for (k, v) in [(5, hall), (6, echo), (7, pan), (11, level)] {
            let p = &params[strip(n, k)];
            // (How far each is turned, not what it says.)
            let t = if k == 7 { (v + 1.0) * 0.5 } else { v };
            s.nth(desk, strip(n, k), p.value(t));
        }
    }

    // Somewhere to listen.
    s.put("sofa", [0.0, 0.0, 1.7], 180.0);
    s.put("rug_check", [0.0, 0.0, 0.8], 0.0);
    let low = s.put("table_low", [0.0, 0.0, 0.75], 0.0);
    s.on("mug", low, 0.2, 0.05, 30.0);
    s.put("lamp_arc", [-1.6, 0.0, 2.0], 40.0);
    s.put("lamp_floor", [5.5, 0.0, -3.4], 0.0);
    s.put("plant_palm", [-4.9, 0.0, -4.0], 0.0);
    s.put("lamp_tube", [5.75, 0.0, -2.95], 0.0);
    s.put("lamp_pendant", [3.6, 3.4, 0.6], 0.0);
    s.put("plant_split", [5.2, 0.0, 4.1], 0.0);
    s.put("guitars", [-5.6, 0.0, 0.6], 90.0);
    s.done()
}

/// Snow outside, a fire inside, and little enough to begin with.
pub fn cabin() -> Studio {
    let room = Room { size: [7.0, 2.9, 6.0], wall: 2, wall_color: 4, floor: 0, windows: [2, 0, 0, 1], outside: 4, light: 0.3, strip: 1, strip_light: 0.25, panel_light: 0.55 };
    let mut s = Setup::new("CABIN", room, 78.0);
    let desk = s.put("desk_big", [0.0, 0.0, -2.2], 0.0);
    let mix = s.on("desk", desk, -0.42, -0.02, 0.0);
    let tape = s.on("fourtrack", desk, 0.07, -0.02, 0.0);
    let master = s.on("master", desk, 0.44, 0.02, 0.0);
    let phones = s.on("phones", desk, 0.66, 0.02, 0.0);
    let glass = s.on("glassbox", desk, 0.0, 0.33, 0.0);
    let left = s.put("monitor", [-0.95, 0.905, -2.5], 22.0);
    let right = s.put("monitor", [0.95, 0.905, -2.5], -22.0);
    s.plug(glass, mix, "LEFT > 1", BLUE);
    s.plug(glass, mix, "RIGHT > 2", BLUE);
    s.plug(glass, tape, "LEFT > IN 1", BLUE);
    s.plug(tape, mix, "LEFT > 3", YELLOW);
    s.plug(mix, master, "LEFT > LEFT", WHITE);
    s.plug(mix, master, "RIGHT > RIGHT", WHITE);
    s.plug(master, left, "LEFT > IN", WHITE);
    s.plug(master, right, "RIGHT > IN", WHITE);
    s.plug(mix, phones, "PHONES L > LEFT", WHITE);
    s.plug(mix, phones, "PHONES R > RIGHT", WHITE);
    s.put("chair", [0.0, 0.0, -1.2], 180.0);
    s.put("fireplace", [3.2, 0.0, 0.3], -90.0);
    s.put("rug_round", [1.3, 0.0, 0.5], 0.0);
    s.put("armchair", [1.1, 0.0, 1.5], 140.0);
    s.put("piano", [-0.6, 0.0, 2.6], 180.0);
    s.put("bench", [-0.6, 0.0, 1.8], 0.0);
    s.put("cat", [2.0, 0.0, 0.4], -70.0);
    s.put("plant_snake", [-3.1, 0.0, -2.5], 0.0);
    s.put("lamp_floor", [2.9, 0.0, 2.5], 0.0);
    s.done()
}

/// Yours to fill.
pub fn empty() -> Studio {
    Setup::new("EMPTY ROOM", Room { size: [8.0, 3.0, 7.0], wall_color: 1, light: 0.6, ..Room::default() }, 110.0).done()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_studio_is_sound() {
        let s = night();
        assert!(s.things.len() > 90 && s.cables.len() > 60, "{} {}", s.things.len(), s.cables.len());
        sounds_right("night", &s);
    }

    #[test]
    fn the_lounge_plays_by_itself() {
        sounds_right("lounge", &lounge());
    }

    #[test]
    fn the_big_room_plays_by_itself() {
        sounds_right("big room", &big_room());
    }

    #[test]
    fn every_first_studio_can_be_built() {
        for (name, make) in ALL {
            let s = make();
            assert_eq!(s.name, name);
            assert!(s.things.values().all(|t| find(&t.key).is_some()));
        }
    }

    /// Somebody who comes in hears a room, not a band: machines wait to be played.
    #[test]
    fn a_room_is_quiet_until_something_plays() {
        let mut loudest = (0.0, "");
        for (name, make) in ALL {
            let mut sound = crate::sound::Sound::open(0, true);
            sound.kept = Some(vec![]);
            let s = make();
            sound.load(&s);
            sound.ears(bevy::math::Vec3::new(0.2, 1.2, 0.0), bevy::math::Quat::IDENTITY);
            for _ in 0..150 { sound.pump(1.0 / 50.0) }
            let kept = sound.kept.take().unwrap();
            let tail = &kept[kept.len() / 2..];
            let loud = (tail.iter().map(|v| v * v).sum::<f32>() / tail.len().max(1) as f32).sqrt();
            println!("QUIET {name}: {loud:.4}");
            if loud > 0.004 {
                let v = sound.view.lock().unwrap();
                for ((to, n), c) in &s.cables {
                    if !matches!(s.things[to].key.as_str(), "desk" | "console" | "monitor" | "amp" | "master") { continue }
                    let l = v.looks[sound.patch.slot(c.from.0).unwrap()].outs[c.from.1 as usize];
                    println!("  {} {} -> {} {n}: {l:.3}", c.from.0, s.things[&c.from.0].key, s.things[to].key);
                }
            }
            loudest = if loud > loudest.0 { (loud, name) } else { loudest };
            assert!(!s.plays());
        }
        assert!(loudest.0 < 0.004, "{loudest:?}");
    }

    fn sounds_right(name: &str, s: &Studio) {
        let mut sound = crate::sound::Sound::open(0, true);
        sound.kept = Some(vec![]);
        let mut s = s.clone();
        assert!(s.apply(&Op::Play { playing: true }) && s.plays());
        let s = &s;
        sound.load(s);
        sound.ears(bevy::math::Vec3::new(0.2, 1.2, -1.7), bevy::math::Quat::IDENTITY);
        for _ in 0..400 {
            sound.pump(1.0 / 50.0);
        }
        let kept = sound.kept.take().unwrap();
        let tail = &kept[kept.len() / 2..];
        let loud = (tail.iter().map(|v| v * v).sum::<f32>() / tail.len() as f32).sqrt();
        let peak = tail.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(loud > 0.03 && loud < 0.35 && peak <= 1.0, "{name}: level {loud}, peak {peak}");
        if let Some(to) = std::env::var_os("NIGHTPATCH_WAV") {
            std::fs::write(to, crate::save::wav(&kept, 48_000)).unwrap();
        }
    }
}
