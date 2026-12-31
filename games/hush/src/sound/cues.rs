//! Every sound that is not music: the hands, the blows, what is struck, who is in the dark,
//! and what a place sounds like when nothing is happening in it.

use crate::{data::{foes::{Body, Kind}, regions::Layout}, sim::Snd};
use oz_sound::{shelf, tone::*};

/// What it has for a voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[rustfmt::skip]
pub enum Voice { Bone, Wet, Beast, Child, Robe, Brass, Moth, Stone, Fire, Man, Shade, Straw }

/// What it is doing with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    /// Nothing. It is only there.
    Lurk,
    /// It has seen you.
    See,
    /// It draws back.
    Wind,
    Hurt,
    Die,
    Step,
}

/// What a blade finds when it gets there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stuff { Flesh, Bone, Metal, Stone, Cloth, Straw, Nothing }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ground { Stone, Wet, Wood, Leaf, Ash, Salt, Mud }

/// What is in the air of a place, far off or behind you.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[rustfmt::skip]
pub enum Far { Whisper, Sob, Hum, Knock, Bell, Drip, Creak, Slam, Scrape, Tick, Howl, Owl, Rumble, Hammer, Chant, Gasp, Behind, Dog, Shutter }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bed { Wind, Rain, Crypt, Water, Clocks, Wood, Fire, Street, Nave, Tower, Hush, Heart, Lamp }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    Snd(Snd),
    Foe(Voice, Act),
    Struck(Stuff, bool),
    Step(Ground),
    Far(Far),
    Bed(Bed),
    /// Blood, landing. The body, falling.
    Spatter,
    Fall,
    Breath,
}

pub fn voice(kind: Kind) -> (Voice, f32) {
    use Kind::*;
    let v = match kind {
        Rattlebone | BoneArcher | Choirless | Molar => Voice::Bone,
        Ghoul | Drownling | Sleepwalker | Mouldling | EelWisp | Ferrywife | Miremaw | Handful | Veil | Swallowed | BellTongue | Blot | SwallowedWord => Voice::Wet,
        CogHound | BrassSentry | Hourwarden | Clapper | SparkMite | Lamplighter | LateGuest | TenthBell | Collector => Voice::Brass,
        Bramblewolf | LanternStag | Rootsnare | HungryChest | NotADeer | UnmadeBed | HarnessDog | Bookworm | TwinCalf | Drifter => Voice::Beast,
        Choirling | FirstSleeper | Piggyback => Voice::Child,
        GraveMoth | DustNurse | Hymnal => Voice::Moth,
        Shellguard | Stillstone | Gargoyle | PillarSaint => Voice::Stone,
        SlagHulk | CinderImp | BellowsMan | Bellfounder | Candlewight | PouringTick => Voice::Fire,
        Hushling | Nothing | LateShadow | Everyone => Voice::Shade,
        Straw | StrawKing => Voice::Straw,
        LampEater | Chimer | Taxman | SaltNun | Tongueless | Choirmother | LongAunt | Spinster | Reader | BalloonMan | NightNurse | KeeperOfNames => Voice::Robe,
        _ => Voice::Man,
    };
    // Large things speak lower.
    let f = kind.facts();
    (v, (1.85 / f.tall.max(0.8)).powf(0.55).clamp(0.62, 1.45) * if f.body == Body::Child { 0.95 } else { 1.0 })
}

pub fn stuff(kind: Kind) -> Stuff {
    match voice(kind).0 {
        Voice::Bone => Stuff::Bone,
        Voice::Brass => Stuff::Metal,
        Voice::Stone => Stuff::Stone,
        Voice::Moth | Voice::Robe => Stuff::Cloth,
        Voice::Straw => Stuff::Straw,
        Voice::Shade => Stuff::Nothing,
        Voice::Fire => if kind == Kind::SlagHulk || kind == Kind::Bellfounder { Stuff::Metal } else { Stuff::Flesh },
        _ => Stuff::Flesh,
    }
}

/// How long a place rings, how dull it is, and how much it says back; its bed, what is
/// underfoot, and what is heard in it now and then.
pub fn place(town: bool, layout: Layout) -> ([f32; 3], Bed, Ground, &'static [Far]) {
    use Far::*;
    if town {
        return ([0.9, 0.55, 0.12], Bed::Rain, Ground::Mud, &[Creak, Dog, Shutter, Knock, Owl, Sob]);
    }
    match layout {
        Layout::Rooms => ([1.9, 0.40, 0.30], Bed::Crypt, Ground::Stone, &[Whisper, Scrape, Knock, Drip, Bell, Behind, Rumble]),
        Layout::Halls => ([3.4, 0.30, 0.42], Bed::Water, Ground::Stone, &[Drip, Drip, Sob, Hum, Rumble, Gasp, Behind]),
        Layout::Mirror => ([2.2, 0.22, 0.30], Bed::Clocks, Ground::Wood, &[Tick, Tick, Slam, Bell, Creak, Behind]),
        Layout::Wood => ([1.2, 0.60, 0.20], Bed::Wood, Ground::Leaf, &[Owl, Howl, Creak, Whisper, Behind, Hum]),
        Layout::Foundry => ([2.8, 0.45, 0.34], Bed::Fire, Ground::Ash, &[Hammer, Rumble, Slam, Scrape, Hammer]),
        Layout::Streets => ([1.0, 0.50, 0.18], Bed::Street, Ground::Stone, &[Shutter, Knock, Sob, Hum, Dog, Behind, Gasp]),
        Layout::Naves => ([5.0, 0.24, 0.55], Bed::Nave, Ground::Salt, &[Chant, Chant, Gasp, Whisper, Bell]),
        Layout::Rings => ([4.0, 0.30, 0.45], Bed::Tower, Ground::Wood, &[Bell, Creak, Creak, Slam, Howl, Behind]),
        Layout::Islands => ([6.0, 0.65, 0.50], Bed::Hush, Ground::Stone, &[Hum, Gasp, Whisper, Behind, Sob]),
        Layout::Snow => ([0.7, 0.72, 0.08], Bed::Wind, Ground::Salt, &[Howl, Creak, Dog, Sob, Behind, Knock]),
        Layout::Flesh => ([1.3, 0.70, 0.22], Bed::Heart, Ground::Wet, &[Drip, Gasp, Rumble, Hum, Sob, Behind]),
        Layout::Stacks => ([2.6, 0.55, 0.24], Bed::Clocks, Ground::Wood, &[Whisper, Creak, Whisper, Scrape, Slam, Behind]),
        Layout::Fair => ([0.9, 0.50, 0.14], Bed::Street, Ground::Leaf, &[Bell, Creak, Shutter, Dog, Behind, Hum]),
    }
}

impl shelf::Cue for Cue {
    fn takes(self) -> u32 {
        takes(self)
    }
    fn draw(self, take: u32) -> Vec<i16> {
        draw(self, take)
    }
}

fn takes(cue: Cue) -> u32 {
    match cue {
        Cue::Step(_) => 6,
        Cue::Struck(..) => 4,
        Cue::Foe(_, Act::Step | Act::Lurk | Act::Hurt) => 3,
        Cue::Foe(..) | Cue::Spatter | Cue::Fall => 2,
        Cue::Snd(Snd::Swing | Snd::BigSwing | Snd::Block | Snd::Hurt | Snd::Dodge) => 3,
        Cue::Snd(Snd::Urn | Snd::Gold | Snd::Throw | Snd::Slam | Snd::Loose | Snd::Talk | Snd::Page) => 2,
        Cue::Far(_) => 2,
        _ => 1,
    }
}

fn throat(t: &mut Tape, at: f32, long: f32, pitch: &[(f32, f32)], mouths: &[(f32, Mouth)], size: f32, rough: f32, air: f32, gain: f32) {
    let shake = (t.dice.range(4.0, 9.0), 0.012 + rough * 0.03);
    t.throat(at, long, &Throat { pitch, mouths, size, rough, air, shake }, 0.03, long * 0.35, gain);
}

/// Metal on metal: bright, and gone, but for one part of it.
fn clang(t: &mut Tape, at: f32, hz: f32, half: f32, gain: f32) {
    let parts: Vec<(f32, f32, f32)> = [1.0f32, 1.41, 2.07, 2.76, 3.51, 4.33, 5.70].into_iter().map(|r| (r * t.dice.range(0.985, 1.015), t.dice.range(0.35, 1.0) / r.sqrt(), half * t.dice.range(0.5, 1.2) / r.powf(0.6))).collect();
    t.ring(at, hz, &parts, gain * 0.5).air(at, 0.06, (7000.0, 3200.0), 0.7, 0.0004, 0.007, gain * 0.7);
}

/// What is wet and gives way.
fn gore(t: &mut Tape, at: f32, gain: f32) {
    t.air(at, 0.16, (900.0, 260.0), 1.2, 0.002, 0.030, gain).grains(at + 0.01, 0.16, 26, (300.0, 2200.0), (0.002, 0.010), gain * 0.8);
}

fn draw(cue: Cue, take: u32) -> Vec<i16> {
    let seed = {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        format!("{cue:?}").hash(&mut h);
        h.finish() as u32
    } ^ take.wrapping_mul(7919);
    let mut d = Dice::new(seed);
    let j = |d: &mut Dice, by: f32| 1.0 + d.both() * by;
    match cue {
        Cue::Bed(b) => bed(b, seed),
        Cue::Struck(s, great) => struck(s, great, seed, &mut d),
        Cue::Foe(v, act) => foe(v, act, seed, &mut d),
        Cue::Far(f) => far(f, seed, &mut d),
        Cue::Step(g) => step(g, seed, &mut d),
        Cue::Spatter => {
            let mut t = Tape::new(0.7, seed);
            t.grains(0.0, 0.45, 34, (500.0, 2600.0), (0.002, 0.008), 1.0).low(3400.0);
            t.done(0.5)
        }
        Cue::Fall => {
            let mut t = Tape::new(1.0, seed);
            t.thump(0.0, (120.0, 48.0), 0.03, 0.07, 1.0).air(0.0, 0.3, (600.0, 160.0), 0.8, 0.003, 0.05, 0.8).thump(0.15 * j(&mut d, 0.2), (90.0, 52.0), 0.02, 0.05, 0.5).grains(0.02, 0.3, 14, (300.0, 1500.0), (0.003, 0.010), 0.4);
            t.done(0.8)
        }
        Cue::Breath => {
            let mut t = Tape::new(2.2, seed);
            t.whoosh(0.0, 0.7, (900.0, 1700.0, 1300.0), 1.3, 0.75, 0.6).whoosh(0.85, 1.0, (1200.0, 800.0, 420.0), 1.2, 0.2, 0.9).lift(1100.0, 3.0, 0.5);
            t.done(0.4)
        }
        Cue::Snd(s) => snd(s, seed, &mut d),
    }
}

fn struck(s: Stuff, great: bool, seed: u32, d: &mut Dice) -> Vec<i16> {
    let mut t = Tape::new(if great { 1.5 } else { 0.9 }, seed);
    let k = if great { 1.0 } else { 0.72 };
    // First the edge, then the weight of it, and then whatever it was made of.
    t.air(0.0, 0.03, (5200.0, 2400.0), 0.8, 0.0003, 0.004, 0.9);
    t.thump(0.0, (d.range(190.0, 230.0) * (1.3 - k * 0.3), 52.0), 0.018, 0.045 + 0.05 * k, 1.1 * k);
    match s {
        Stuff::Flesh => {
            gore(&mut t, 0.004, 1.0 * k);
            t.air(0.0, 0.08, (420.0, 170.0), 1.0, 0.001, 0.02, 1.0);
            if great {
                // Something in there breaks.
                t.grains(0.03, 0.06, 5, (700.0, 1900.0), (0.003, 0.010), 1.2);
                gore(&mut t, 0.09, 0.6);
            }
        }
        Stuff::Bone => {
            for i in 0..if great { 7 } else { 4 } {
                let (at, f) = (i as f32 * 0.018 * d.range(0.6, 1.4), d.range(520.0, 1900.0));
                t.ring(at, f, &[(1.0, 1.0, 0.014), (1.67, 0.6, 0.009), (2.9, 0.4, 0.005)], 0.9 / (1.0 + i as f32 * 0.35));
            }
            t.grains(0.02, 0.22, 16, (900.0, 3600.0), (0.001, 0.005), 0.5);
        }
        Stuff::Metal => {
            let f = d.range(420.0, 610.0);
            clang(&mut t, 0.0, f, if great { 0.16 } else { 0.09 }, 0.9);
            t.grains(0.0, 0.12, 12, (3500.0, 8000.0), (0.001, 0.003), 0.4);
        }
        Stuff::Stone => {
            t.air(0.0, 0.10, (1400.0, 500.0), 0.7, 0.0005, 0.016, 1.0).grains(0.01, 0.35, 30, (500.0, 3000.0), (0.001, 0.007), 0.7);
        }
        Stuff::Cloth => {
            t.air(0.0, 0.14, (2600.0, 700.0), 0.7, 0.002, 0.022, 0.8).grains(0.0, 0.10, 14, (1500.0, 5000.0), (0.001, 0.004), 0.5);
            gore(&mut t, 0.01, 0.45);
        }
        Stuff::Straw => {
            t.grains(0.0, 0.16, 44, (1800.0, 6000.0), (0.0007, 0.003), 0.8).thump(0.0, (140.0, 80.0), 0.02, 0.04, 0.6);
        }
        Stuff::Nothing => {
            // It goes in, and there is too much room in there.
            t.whoosh(0.0, 0.5, (300.0, 900.0, 90.0), 2.0, 0.15, 1.0).growl(0.02, 0.5, (90.0, 38.0), (700.0, 90.0), 0.02, (0.01, 0.4), 0.6);
        }
    }
    if great {
        // The crack of it, and then the floor hears.
        t.air(0.0, 0.05, (3200.0, 900.0), 0.6, 0.0002, 0.009, 1.1).thump(0.0, (88.0, 34.0), 0.05, 0.13, 1.0).thump(0.025, (62.0, 27.0), 0.07, 0.19, 0.8);
    } else {
        t.thump(0.0, (96.0, 44.0), 0.03, 0.06, 0.6);
    }
    t.drive(2.0).room(0.35, 0.09);
    t.done(if great { 0.96 } else { 0.86 })
}

fn step(g: Ground, seed: u32, d: &mut Dice) -> Vec<i16> {
    let mut t = Tape::new(0.42, seed);
    let toe = d.range(0.055, 0.085);
    t.thump(0.0, (d.range(120.0, 150.0), 60.0), 0.012, 0.018, 0.6);
    match g {
        Ground::Stone => {
            t.air(0.0, 0.05, (1100.0, 500.0), 0.8, 0.001, 0.008, 0.7).air(toe, 0.05, (1700.0, 900.0), 0.8, 0.001, 0.007, 0.35).grains(0.0, 0.1, 8, (1500.0, 4500.0), (0.0008, 0.003), 0.35);
        }
        Ground::Wet => {
            t.air(0.0, 0.22, (700.0, 1500.0), 1.0, 0.012, 0.035, 0.8).grains(0.02, 0.28, 24, (500.0, 2400.0), (0.003, 0.012), 0.6);
        }
        Ground::Wood => {
            let f = d.range(150.0, 200.0);
            t.ring(0.0, f, &[(1.0, 1.0, 0.03), (2.3, 0.6, 0.018), (3.9, 0.3, 0.010)], 0.7).air(toe, 0.04, (900.0, 600.0), 0.9, 0.001, 0.008, 0.3);
        }
        Ground::Leaf => {
            t.grains(0.0, 0.18, 32, (1600.0, 6500.0), (0.0006, 0.004), 0.7).air(0.0, 0.12, (500.0, 300.0), 0.8, 0.004, 0.02, 0.5);
        }
        Ground::Ash => {
            t.air(0.0, 0.12, (1500.0, 700.0), 0.6, 0.004, 0.02, 0.6).grains(0.0, 0.14, 16, (900.0, 3200.0), (0.001, 0.004), 0.5);
        }
        Ground::Salt => {
            t.grains(0.0, 0.16, 46, (2400.0, 8000.0), (0.0005, 0.002), 0.7).air(0.0, 0.08, (2600.0, 1600.0), 0.8, 0.002, 0.014, 0.35);
        }
        Ground::Mud => {
            t.air(0.0, 0.12, (480.0, 240.0), 1.4, 0.004, 0.025, 0.9).grains(0.05, 0.14, 12, (350.0, 1300.0), (0.004, 0.012), 0.6);
        }
    }
    t.done(0.5)
}

fn foe(v: Voice, act: Act, seed: u32, d: &mut Dice) -> Vec<i16> {
    use Act::*;
    let mut t = Tape::new(match act { Lurk => 2.6, See => 1.9, Wind => 0.75, Hurt => 0.8, Die => 2.6, Step => 0.5 }, seed);
    let r = d.range(0.92, 1.09);
    if act == Step {
        match v {
            Voice::Bone => { t.ring(0.0, 900.0 * r, &[(1.0, 1.0, 0.008), (1.7, 0.5, 0.006)], 0.8).ring(0.05, 1300.0 * r, &[(1.0, 1.0, 0.006)], 0.5).thump(0.0, (120.0, 70.0), 0.01, 0.02, 0.4); }
            Voice::Wet => { t.air(0.0, 0.2, (600.0, 1200.0), 1.2, 0.01, 0.03, 0.8).grains(0.0, 0.2, 16, (400.0, 1800.0), (0.003, 0.01), 0.6); }
            Voice::Brass => { t.thump(0.0, (150.0, 60.0), 0.02, 0.03, 0.8); clang(&mut t, 0.0, 700.0 * r, 0.03, 0.5); }
            Voice::Stone => { t.thump(0.0, (110.0, 40.0), 0.03, 0.06, 1.0).grains(0.0, 0.25, 22, (400.0, 2200.0), (0.002, 0.008), 0.6); }
            Voice::Beast => { t.thump(0.0, (110.0, 60.0), 0.01, 0.02, 0.7).grains(0.0, 0.03, 4, (2200.0, 5000.0), (0.0008, 0.002), 0.6); }
            Voice::Moth => { for i in 0..5 { t.air(i as f32 * 0.07, 0.06, (900.0, 400.0), 1.0, 0.01, 0.012, 0.6); } }
            Voice::Robe | Voice::Shade => { t.whoosh(0.0, 0.42, (900.0, 1600.0, 700.0), 0.9, 0.5, 0.7); }
            Voice::Straw => { t.grains(0.0, 0.2, 26, (1800.0, 6000.0), (0.0007, 0.003), 0.7); }
            Voice::Fire => { t.thump(0.0, (100.0, 45.0), 0.02, 0.04, 0.8).grains(0.0, 0.3, 14, (900.0, 4000.0), (0.001, 0.004), 0.5); }
            Voice::Child => { t.air(0.0, 0.05, (700.0, 450.0), 1.0, 0.002, 0.01, 0.8).thump(0.0, (170.0, 110.0), 0.01, 0.012, 0.4); }
            Voice::Man => { t.thump(0.0, (110.0, 58.0), 0.015, 0.025, 0.8).whoosh(0.05, 0.4, (500.0, 900.0, 600.0), 0.9, 0.5, 0.5); }
        }
        return t.done(0.6);
    }
    match (v, act) {
        // No lungs. It is only the parts of it, and the wind through them.
        (Voice::Bone, _) => {
            let (many, over, up) = match act { Lurk => (16, 2.0, 0.8), See => (46, 1.2, 1.25), Wind => (12, 0.5, 1.4), Hurt => (14, 0.25, 1.1), _ => (54, 1.5, 0.75) };
            for i in 0..many {
                let k = i as f32 / many as f32;
                let at = match act { See | Wind => k.sqrt() * over, Die => k * k * over, _ => d.unit() * over };
                let f = d.range(500.0, 1900.0) * up * if act == Die { 1.0 - k * 0.3 } else { 1.0 };
                t.ring(at, f, &[(1.0, 1.0, 0.010), (1.71, 0.6, 0.007), (3.0, 0.3, 0.004)], d.range(0.2, 0.9));
            }
            let g = match act { Lurk => 0.6, See => 1.2, _ => 0.7 };
            t.whoosh(0.0, over * 1.2, (300.0, 850.0, 360.0), 7.0, 0.45, g).whoosh(0.05, over * 1.1, (460.0, 1300.0, 520.0), 9.0, 0.5, g * 0.7);
            if act == Die {
                t.thump(1.1, (120.0, 60.0), 0.02, 0.05, 0.7);
            }
        }
        (Voice::Wet, _) => {
            let (long, p): (f32, &[(f32, f32)]) = match act {
                Lurk => (2.2, &[(0.0, 62.0), (1.0, 84.0), (2.2, 48.0)]),
                See => (1.5, &[(0.0, 90.0), (0.35, 210.0), (1.5, 78.0)]),
                Wind => (0.6, &[(0.0, 70.0), (0.6, 170.0)]),
                Hurt => (0.45, &[(0.0, 190.0), (0.45, 80.0)]),
                _ => (2.2, &[(0.0, 170.0), (0.5, 120.0), (2.2, 34.0)]),
            };
            throat(&mut t, 0.0, long, p, &[(0.0, OO), (long * 0.4, OH), (long, OO)], 1.25 * r, 0.75, 0.30, 1.0);
            // It has never got the water out.
            for _ in 0..(long * 13.0) as usize {
                let (at, f) = (d.unit() * long * 0.95, d.range(240.0, 720.0));
                let mut ph = 0.0f32;
                t.put(at, 0.09, |t, _| { ph = (ph + f * (1.0 + t * 7.0) / RATE as f32).fract(); (ph * std::f32::consts::TAU).sin() * pluck(t, 0.006, 0.016) * 0.35 });
            }
        }
        (Voice::Beast, _) => {
            let (long, p): (f32, &[(f32, f32)]) = match act {
                Lurk => (2.2, &[(0.0, 44.0), (1.1, 58.0), (2.2, 40.0)]),
                See => (1.4, &[(0.0, 70.0), (0.3, 165.0), (1.4, 60.0)]),
                Wind => (0.6, &[(0.0, 60.0), (0.6, 120.0)]),
                Hurt => (0.4, &[(0.0, 330.0), (0.4, 170.0)]),
                _ => (2.0, &[(0.0, 260.0), (0.5, 150.0), (2.0, 44.0)]),
            };
            throat(&mut t, 0.0, long, p, &[(0.0, UR), (long * 0.4, AH), (long, UR)], 1.15 * r, 0.9, 0.35, 1.0);
            throat(&mut t, 0.03, long * 0.9, &[(0.0, p[0].1 * 0.5), (long, p[p.len() - 1].1 * 0.5)], &[(0.0, OH)], 1.7, 0.9, 0.1, 0.6);
        }
        (Voice::Child, Lurk) => {
            // It is only humming.
            for (at, long, n) in [(0.0, 0.75, 7.0), (0.75, 0.4, 3.0), (1.2, 0.8, 5.0)] {
                throat(&mut t, at, long, &[(0.0, hertz(69.0 + n - 2.0) * r)], &[(0.0, OO)], 0.78, 0.03, 0.35, 0.6);
            }
        }
        (Voice::Child, See) => {
            for i in 0..5 {
                let f = d.range(380.0, 520.0);
                throat(&mut t, i as f32 * 0.17, 0.14, &[(0.0, f * 1.2), (0.14, f)], &[(0.0, EE), (0.14, EH)], 0.74, 0.12, 0.35, 0.9);
            }
            throat(&mut t, 0.95, 0.8, &[(0.0, 460.0), (0.8, 880.0)], &[(0.0, EE)], 0.72, 0.5, 0.3, 0.7);
        }
        (Voice::Child, _) => {
            let (long, p): (f32, &[(f32, f32)]) = match act { Wind => (0.5, &[(0.0, 320.0), (0.5, 640.0)]), Hurt => (0.35, &[(0.0, 720.0), (0.35, 480.0)]), _ => (1.9, &[(0.0, 640.0), (0.6, 520.0), (1.9, 210.0)]) };
            throat(&mut t, 0.0, long, p, &[(0.0, EE), (long, AH)], 0.76, 0.25, 0.35, 1.0);
        }
        (Voice::Robe, _) => {
            let (long, f) = match act { Lurk => (2.3, 1.0), See => (1.5, 1.7), Wind => (0.62, 1.4), Hurt => (0.5, 1.5), _ => (2.3, 1.2) };
            // Several of them under there, and none of them has breath enough.
            for i in 0..4 {
                let (a, b) = (d.range(110.0, 190.0) * f, d.range(90.0, 240.0) * f);
                throat(&mut t, i as f32 * 0.04, long * d.range(0.8, 1.0), &[(0.0, a), (long, if act == Die { b * 0.5 } else { b })], &[(0.0, [OO, EH, AH, UR][i]), (long, [EE, OO, OH, EH][i])], d.range(0.9, 1.15), 0.3, 0.85, 0.6);
            }
            if act != Lurk {
                t.turned();
            }
        }
        (Voice::Brass, _) => {
            let (ticks, long) = match act { Lurk => (7, 2.2), See => (22, 1.2), Wind => (9, 0.55), Hurt => (4, 0.3), _ => (30, 1.7) };
            for i in 0..ticks {
                let k = i as f32 / ticks as f32;
                let at = match act { See | Wind => k.powf(0.6), Die => k.powf(1.8), _ => k } * long;
                t.ring(at, d.range(1300.0, 1700.0), &[(1.0, 1.0, 0.006), (2.3, 0.6, 0.004), (0.3, 0.5, 0.012)], 0.7);
            }
            if act != Lurk {
                clang(&mut t, if act == Die { 1.2 } else { 0.0 }, 330.0 * r, if act == Die { 0.4 } else { 0.10 }, 0.8);
            }
            // Something wants oil.
            throat(&mut t, 0.0, long, &[(0.0, 30.0), (long * 0.6, 62.0), (long, 26.0)], &[(0.0, [420.0, 1300.0, 2900.0]), (long, [620.0, 1700.0, 3300.0])], 1.0, 0.8, 0.05, 0.6);
        }
        (Voice::Moth, _) => {
            let (long, rate) = match act { Lurk => (1.8, 13.0), See => (1.4, 24.0), Wind => (0.55, 30.0), Hurt => (0.4, 34.0), _ => (1.8, 16.0) };
            let mut f = Filter::default();
            t.put(0.0, long, |t, d| { let w = ((t * rate).fract() - 0.5).abs() * 2.0; f.run(d.both(), 500.0 + 900.0 * w, 1.0).1 * w.powi(2) * swell(t, long, 0.1, 0.4) * 1.4 });
            if act != Lurk {
                throat(&mut t, 0.0, long * 0.8, &[(0.0, 900.0), (long * 0.8, if act == Die { 260.0 } else { 1300.0 })], &[(0.0, EE)], 0.6, 0.6, 0.5, 0.5);
            }
        }
        (Voice::Stone, _) => {
            let long = match act { Lurk => 2.0, See => 1.5, Wind => 0.6, Hurt => 0.35, _ => 2.0 };
            t.growl(0.0, long, (46.0 * r, 32.0), (400.0, 160.0), 0.03, (0.05, long * 0.5), 0.8).grains(0.0, long * 0.9, (long * 60.0) as u32, (260.0, 1800.0), (0.002, 0.010), 0.8).air(0.0, long, (500.0, 240.0), 1.0, 0.05, long * 0.3, 0.7);
            if act == Die {
                for i in 0..5 { t.thump(0.2 + i as f32 * 0.27 * d.range(0.7, 1.2), (110.0, 40.0), 0.03, 0.06, 0.9); }
            }
        }
        (Voice::Fire, _) => {
            let long = match act { Lurk => 2.2, See => 1.5, Wind => 0.65, Hurt => 0.4, _ => 2.2 };
            t.whoosh(0.0, long, (180.0, 620.0, 200.0), 0.8, 0.35, 1.2).grains(0.0, long, (long * 26.0) as u32, (900.0, 5000.0), (0.001, 0.004), 0.6);
            throat(&mut t, 0.02, long * 0.95, &[(0.0, 52.0), (long * 0.4, if act == See { 130.0 } else { 74.0 }), (long, 40.0)], &[(0.0, OH), (long * 0.5, AH), (long, OH)], 1.5 * r, 0.9, 0.4, 0.9);
        }
        (Voice::Shade, _) => {
            let long = match act { Lurk => 2.3, See => 1.6, Wind => 0.65, Hurt => 0.5, _ => 2.3 };
            t.growl(0.0, long, (40.0, if act == Die { 22.0 } else { 58.0 }), (130.0, 900.0), 0.03, (long * 0.7, 0.05), 0.8);
            for i in 0..3 {
                throat(&mut t, i as f32 * 0.05, long * 0.9, &[(0.0, d.range(200.0, 320.0)), (long, d.range(70.0, 110.0))], &[(0.0, [EE, AH, OO][i]), (long, [OO, EE, AH][i])], 1.0, 0.2, 0.92, 0.7);
            }
            // The wrong way round.
            t.turned();
        }
        (Voice::Straw, _) => {
            let long = match act { Lurk => 1.8, Die => 1.6, See => 1.1, _ => 0.4 };
            t.grains(0.0, long, (long * 90.0) as u32, (1500.0, 6000.0), (0.0006, 0.003), 0.7).growl(0.0, long, (70.0, 95.0), (300.0, 500.0), 0.01, (0.1, 0.2), 0.35);
        }
        (Voice::Man, _) => {
            let (long, p, m): (f32, &[(f32, f32)], &[(f32, Mouth)]) = match act {
                Lurk => (2.3, &[(0.0, 88.0), (0.9, 104.0), (2.3, 70.0)], &[(0.0, OO), (1.0, OH), (2.3, OO)]),
                See => (1.5, &[(0.0, 120.0), (0.4, 270.0), (1.5, 130.0)], &[(0.0, OH), (0.4, AH), (1.5, UR)]),
                Wind => (0.6, &[(0.0, 95.0), (0.6, 180.0)], &[(0.0, UR), (0.6, AH)]),
                Hurt => (0.4, &[(0.0, 230.0), (0.4, 120.0)], &[(0.0, AH), (0.4, UR)]),
                _ => (2.2, &[(0.0, 210.0), (0.4, 170.0), (2.2, 48.0)], &[(0.0, AH), (0.9, OH), (2.2, OO)]),
            };
            throat(&mut t, 0.0, long, p, m, 1.04 * r, 0.42, 0.32, 1.0);
            // And under it, someone else saying the same.
            let low: Vec<_> = p.iter().map(|(t, f)| (*t, f * 0.497)).collect();
            throat(&mut t, 0.03, long * 0.95, &low, m, 1.35, 0.8, 0.2, 0.55);
        }
    }
    t.room(0.5, 0.06);
    t.done(match act { Lurk => 0.55, Wind => 0.7, _ => 0.85 })
}

fn far(f: Far, seed: u32, d: &mut Dice) -> Vec<i16> {
    let mut t = Tape::new(3.6, seed);
    let cut = match f {
        Far::Whisper => {
            // Words, if you could only stop breathing long enough to hear which.
            let mut at = 0.0;
            for _ in 0..9 {
                let long = d.range(0.08, 0.24);
                let (a, b) = ([AH, EE, OO, EH, OH][(d.unit() * 4.99) as usize], [AH, EE, OO, EH, OH][(d.unit() * 4.99) as usize]);
                throat(&mut t, at, long, &[(0.0, 120.0)], &[(0.0, a), (long, b)], 0.95, 0.0, 1.0, 0.8);
                if d.unit() < 0.6 {
                    t.air(at, 0.06, (6500.0, 5000.0), 1.0, 0.01, 0.02, 0.5);
                }
                at += long + d.range(0.0, 0.10);
            }
            7000.0
        }
        Far::Sob => {
            for i in 0..5 {
                let f = d.range(330.0, 420.0) * (1.0 - i as f32 * 0.04);
                throat(&mut t, 0.2 + i as f32 * 0.42 * d.range(0.85, 1.1), 0.30, &[(0.0, f * 0.9), (0.08, f * 1.15), (0.30, f * 0.8)], &[(0.0, OO), (0.3, UR)], 0.88, 0.15, 0.5, 0.8);
            }
            throat(&mut t, 2.4, 0.9, &[(0.0, 360.0), (0.9, 220.0)], &[(0.0, OO)], 0.88, 0.1, 0.6, 0.6);
            1700.0
        }
        Far::Hum => {
            for (at, long, n) in [(0.0, 0.9, 7.0), (0.95, 0.5, 3.0), (1.5, 0.9, 5.0), (2.45, 0.9, 2.0)] {
                throat(&mut t, at, long, &[(0.0, hertz(67.0 + n))], &[(0.0, OO)], 0.82, 0.02, 0.35, 0.7);
            }
            2400.0
        }
        Far::Knock => {
            for i in 0..3 {
                t.ring(0.1 + i as f32 * 0.34, 140.0, &[(1.0, 1.0, 0.035), (2.4, 0.6, 0.02), (4.1, 0.3, 0.01)], 0.9);
            }
            1100.0
        }
        Far::Bell => {
            t.ring(0.0, 208.0 * d.range(0.94, 1.06), &[(0.5, 0.8, 1.3), (1.0, 0.8, 0.9), (1.19, 0.8, 0.8), (1.5, 0.4, 0.5), (2.0, 0.8, 0.6), (2.67, 0.2, 0.2)], 1.0);
            1300.0
        }
        Far::Drip => {
            for i in 0..2 {
                let (f, mut p) = (d.range(800.0, 1500.0), 0.0f32);
                t.put(i as f32 * d.range(0.3, 0.9), 0.12, |t, _| { p = (p + f * (1.0 + t * 9.0) / RATE as f32).fract(); (p * std::f32::consts::TAU).sin() * pluck(t, 0.002, 0.015) });
            }
            6000.0
        }
        Far::Creak => {
            let top = d.range(200.0, 340.0);
            throat(&mut t, 0.1, 1.9, &[(0.0, 22.0), (0.8, 48.0), (1.3, 30.0), (1.9, 66.0)], &[(0.0, [top, top * 3.1, top * 7.0]), (1.9, [top * 1.6, top * 3.7, top * 8.2])], 1.0, 0.5, 0.05, 1.0);
            3000.0
        }
        Far::Slam => {
            t.thump(0.0, (110.0, 42.0), 0.03, 0.10, 1.0).ring(0.0, 130.0, &[(1.0, 0.8, 0.06), (1.8, 0.5, 0.04), (3.2, 0.3, 0.02)], 0.9).air(0.0, 0.2, (900.0, 200.0), 0.8, 0.001, 0.03, 0.9);
            800.0
        }
        Far::Scrape => {
            t.growl(0.1, 2.4, (58.0, 71.0), (700.0, 1100.0), 0.05, (0.3, 0.6), 0.5).grains(0.1, 2.3, 120, (700.0, 3000.0), (0.002, 0.008), 0.8);
            2000.0
        }
        Far::Tick => {
            for i in 0..6 {
                t.ring(0.05 + i as f32 * 0.5, if i % 2 == 0 { 1900.0 } else { 1500.0 }, &[(1.0, 1.0, 0.006), (0.25, 0.7, 0.016)], 0.8);
            }
            5000.0
        }
        Far::Howl => {
            throat(&mut t, 0.1, 3.0, &[(0.0, 230.0), (0.7, 430.0), (1.8, 410.0), (3.0, 210.0)], &[(0.0, OO), (1.0, OH), (3.0, OO)], 1.0, 0.12, 0.25, 1.0);
            1500.0
        }
        Far::Owl => {
            for (at, long) in [(0.1, 0.22), (0.55, 0.14), (0.75, 0.5)] {
                throat(&mut t, at, long, &[(0.0, 340.0), (long, 320.0)], &[(0.0, OO)], 0.9, 0.0, 0.3, 0.9);
            }
            1600.0
        }
        Far::Rumble => {
            t.growl(0.0, 3.4, (34.0, 27.0), (120.0, 90.0), 0.02, (1.0, 1.6), 1.0).air(0.0, 3.4, (140.0, 70.0), 0.8, 1.0, 0.9, 1.4);
            260.0
        }
        Far::Hammer => {
            for i in 0..4 {
                clang(&mut t, 0.05 + i as f32 * 0.72, 520.0, 0.10, 0.8);
                t.thump(0.05 + i as f32 * 0.72, (120.0, 60.0), 0.02, 0.05, 0.6);
            }
            1500.0
        }
        Far::Chant => {
            for n in [38.0, 45.0, 50.0, 53.0] {
                throat(&mut t, d.unit() * 0.1, 3.3, &[(0.0, hertz(n)), (1.8, hertz(n)), (2.0, hertz(n - 2.0)), (3.3, hertz(n - 2.0))], &[(0.0, OH), (1.8, AH), (3.3, OO)], 1.1, 0.05, 0.25, 0.6);
            }
            1200.0
        }
        Far::Gasp => {
            // Close.
            t.whoosh(0.0, 0.55, (1100.0, 2400.0, 2000.0), 1.6, 0.8, 1.0).lift(1700.0, 4.0, 0.7);
            8000.0
        }
        Far::Behind => {
            // Someone who stops when you stop, but not quite.
            for i in 0..3 {
                let s = step(Ground::Stone, seed + i, d);
                let one = Tape { s: s.iter().map(|x| f32::from(*x) / 32_768.0).collect(), dice: Dice::new(1) };
                t.mix(&one, i as f32 * 0.52, 1.4 - i as f32 * 0.3);
            }
            2400.0
        }
        Far::Dog => {
            for i in 0..3 {
                throat(&mut t, i as f32 * 0.38 * d.range(0.8, 1.3), 0.17, &[(0.0, 260.0), (0.05, 430.0), (0.17, 210.0)], &[(0.0, OH), (0.06, AH), (0.17, UR)], 0.95, 0.5, 0.3, 1.0);
            }
            1100.0
        }
        Far::Shutter => {
            for i in 0..4 {
                t.ring(i as f32 * d.range(0.2, 0.5), 230.0, &[(1.0, 1.0, 0.02), (2.2, 0.6, 0.012), (4.0, 0.3, 0.006)], d.range(0.4, 1.0));
            }
            1800.0
        }
    };
    t.low(cut);
    if !matches!(f, Far::Whisper | Far::Gasp) {
        t.room(2.2, 0.22);
    }
    t.done(if matches!(f, Far::Rumble) { 0.9 } else { 0.6 })
}

/// What goes on and on. Each of them turns over in a different time, so that they never quite repeat.
fn bed(b: Bed, seed: u32) -> Vec<i16> {
    let mut t = Tape::new(if matches!(b, Bed::Heart) { 1.0 } else { 11.0 }, seed);
    let long = t.s.len() as f32 / RATE as f32;
    let wind = |t: &mut Tape, hz: f32, deep: f32, q: f32, rate: f32, gain: f32| {
        let mut f = Filter::default();
        let p = t.dice.unit();
        t.put(0.0, long, |t, d| {
            // Two slow swells that do not agree make weather.
            let w = ((t * rate + p) * std::f32::consts::TAU).sin() * 0.6 + ((t * rate * 2.37 + p * 3.0) * std::f32::consts::TAU).sin() * 0.4;
            f.run(d.both(), hz * (1.0 + deep * w), q).1 * (0.6 + 0.4 * w) * gain * 2.0
        });
    };
    match b {
        Bed::Wind => { wind(&mut t, 420.0, 0.5, 2.0, 0.11, 1.0); wind(&mut t, 900.0, 0.4, 6.0, 0.17, 0.35); }
        Bed::Rain => {
            wind(&mut t, 340.0, 0.5, 1.4, 0.10, 0.7);
            wind(&mut t, 780.0, 0.35, 7.0, 0.19, 0.25);
            t.grains(0.0, long, 2600, (1200.0, 6000.0), (0.0008, 0.004), 0.30).air(0.0, long, (3600.0, 3600.0), 0.5, 0.01, 99.0, 0.09);
        }
        Bed::Crypt => { wind(&mut t, 150.0, 0.3, 1.2, 0.09, 1.0); wind(&mut t, 520.0, 0.25, 11.0, 0.13, 0.35); t.growl(0.0, long, (41.0, 41.0), (110.0, 110.0), 0.004, (0.01, 0.01), 0.25); }
        Bed::Water => {
            wind(&mut t, 260.0, 0.4, 1.0, 0.13, 0.9);
            wind(&mut t, 700.0, 0.4, 2.0, 0.21, 0.35);
            for _ in 0..70 {
                let (at, f, mut p) = (t.dice.unit() * (long - 0.2), t.dice.range(260.0, 900.0), 0.0f32);
                let g = t.dice.range(0.05, 0.22);
                t.put(at, 0.14, |t, _| { p = (p + f * (1.0 + t * 5.0) / RATE as f32).fract(); (p * std::f32::consts::TAU).sin() * pluck(t, 0.008, 0.022) * g });
            }
        }
        Bed::Clocks => {
            wind(&mut t, 180.0, 0.2, 1.4, 0.09, 0.7);
            // Every one of them stopped, it says. Listen.
            for (every, f, g) in [(1.0f32, 1500.0, 0.16), (0.7, 2300.0, 0.07), (1.7, 760.0, 0.12)] {
                let mut at = 0.1;
                while at < long - 0.05 {
                    t.ring(at, f, &[(1.0, 1.0, 0.005), (0.27, 0.8, 0.012)], g);
                    at += every;
                }
            }
            t.growl(0.0, long, (55.0, 55.0), (180.0, 180.0), 0.006, (0.01, 0.01), 0.16);
        }
        Bed::Wood => { wind(&mut t, 620.0, 0.5, 0.8, 0.12, 0.7); wind(&mut t, 2200.0, 0.4, 0.7, 0.16, 0.4); wind(&mut t, 310.0, 0.3, 9.0, 0.07, 0.4); t.grains(0.0, long, 160, (1800.0, 6000.0), (0.0008, 0.003), 0.22); }
        Bed::Fire => { wind(&mut t, 120.0, 0.3, 0.9, 0.23, 1.3); wind(&mut t, 420.0, 0.4, 0.8, 0.31, 0.5); t.grains(0.0, long, 420, (700.0, 5200.0), (0.0008, 0.006), 0.55).growl(0.0, long, (36.0, 36.0), (130.0, 130.0), 0.008, (0.01, 0.01), 0.4); }
        Bed::Street => { wind(&mut t, 280.0, 0.4, 3.0, 0.08, 0.7); wind(&mut t, 640.0, 0.2, 12.0, 0.11, 0.35); t.growl(0.0, long, (49.0, 49.0), (140.0, 140.0), 0.009, (0.01, 0.01), 0.22); }
        Bed::Nave => { for (n, r) in [(50.0f32, 0.07f32), (57.0, 0.11), (62.0, 0.09), (65.0, 0.13)] { wind(&mut t, hertz(n), 0.004, 60.0, r, 1.6); } wind(&mut t, 200.0, 0.3, 1.0, 0.10, 0.5); }
        Bed::Tower => { wind(&mut t, 480.0, 0.6, 3.0, 0.14, 0.9); wind(&mut t, 1100.0, 0.4, 9.0, 0.19, 0.3); wind(&mut t, 130.0, 0.3, 1.0, 0.09, 0.8); }
        // Your own blood, mostly.
        Bed::Hush => { t.growl(0.0, long, (28.0, 28.0), (80.0, 80.0), 0.003, (0.01, 0.01), 0.8).put(0.0, long, |t, _| (t * 7400.0 * std::f32::consts::TAU).sin() * 0.012); wind(&mut t, 90.0, 0.2, 1.0, 0.07, 0.9); }
        Bed::Heart => { t.thump(0.0, (80.0, 42.0), 0.03, 0.055, 1.0).thump(0.26, (70.0, 38.0), 0.03, 0.065, 0.7).low(170.0); t.level(0.9); return t.ink(); }
        Bed::Lamp => { t.air(0.0, long, (380.0, 380.0), 1.0, 0.01, 99.0, 0.4).grains(0.0, long, 60, (1200.0, 5000.0), (0.0006, 0.002), 0.4); }
    }
    let mut t = t.looped(1.5);
    t.level(0.5);
    t.ink()
}

#[allow(clippy::too_many_lines)]
fn snd(s: Snd, seed: u32, d: &mut Dice) -> Vec<i16> {
    use Snd::*;
    let mut t = Tape::new(match s { Bell | Knell | LordDie | LordWake | LordPart | Secret | Level | Sleep => 5.0, Gate | Fall | Reel | Lever | Gather | Crash => 2.4, _ => 1.4 }, seed);
    let r = d.range(0.94, 1.07);
    let note = |t: &mut Tape, at: f32, n: f32, half: f32, g: f32| { t.ring(at, hertz(n), &[(1.0, 1.0, half), (1.003, 0.5, half * 1.1), (2.76, 0.10, half * 0.2), (5.4, 0.15, half * 0.08)], g); };
    let mut peak = 0.8;
    match s {
        Page => {
            // Paper: lifted, drawn through the air, and laid down.
            t.grains(0.0, 0.10, 16, (2600.0, 7000.0), (0.001, 0.004), 0.5);
            t.whoosh(0.02, 0.20 * r, (1500.0, 4200.0, 2300.0), 0.9, 0.6, 0.8).grains(0.05, 0.16, 22, (1800.0, 6200.0), (0.001, 0.005), 0.45);
            t.air(0.22 * r, 0.05, (900.0, 420.0), 0.8, 0.001, 0.012, 0.55);
            peak = 0.42;
        }
        Step | WetStep => return step(if s == Step { Ground::Stone } else { Ground::Wet }, seed, d),
        Swing => { t.whoosh(0.0, 0.26 * r, (500.0, 2300.0 * r, 700.0), 1.5, 0.55, 1.0).whoosh(0.02, 0.2, (2000.0, 5200.0, 2400.0), 2.4, 0.55, 0.30); peak = 0.55; }
        BigSwing => { t.whoosh(0.0, 0.42 * r, (180.0, 1000.0 * r, 260.0), 1.2, 0.6, 1.2).whoosh(0.04, 0.34, (900.0, 2800.0, 1000.0), 2.0, 0.6, 0.35).growl(0.0, 0.4, (55.0, 90.0), (180.0, 420.0), 0.03, (0.2, 0.15), 0.4); peak = 0.75; }
        Dodge => { t.whoosh(0.0, 0.3, (300.0, 1100.0 * r, 400.0), 0.8, 0.35, 1.0).air(0.18, 0.12, (700.0, 300.0), 0.9, 0.004, 0.02, 0.8).thump(0.2, (110.0, 60.0), 0.01, 0.02, 0.5); peak = 0.55; }
        // It gathers; it is let go; it is there again.
        ArtWind => { t.whoosh(0.0, 0.46, (120.0, 1900.0, 3600.0), 1.6, 0.94, 1.1).growl(0.0, 0.46, (36.0, 92.0), (140.0, 1200.0), 0.02, (0.4, 0.03), 0.8); for (at, n) in [(0.0, 50.0), (0.12, 57.0), (0.24, 62.0)] { note(&mut t, at, n, 0.12, 0.4); } peak = 0.75; }
        Art => {
            t.thump(0.0, (150.0, 24.0), 0.09, 0.45, 1.6).air(0.0, 0.9, (2600.0, 90.0), 0.7, 0.0006, 0.12, 1.1).growl(0.0, 1.0, (52.0, 30.0), (1100.0, 90.0), 0.02, (0.004, 0.7), 0.9);
            for n in [38.0, 50.0, 57.0, 63.0] { note(&mut t, 0.0, n, 0.7, 0.4); }
            t.drive(1.8).room(1.6, 0.18);
            peak = 0.98;
        }
        Ready => { for (at, n) in [(0.0, 62.0), (0.09, 69.0), (0.18, 74.0)] { note(&mut t, at, n, 0.4, 0.5); } t.growl(0.0, 0.6, (62.0, 74.0), (300.0, 900.0), 0.01, (0.2, 0.3), 0.4); peak = 0.55; }
        Clean => {
            // The world stops to look.
            t.whoosh(0.0, 0.5, (3000.0, 900.0, 120.0), 1.2, 0.08, 1.0).growl(0.0, 1.1, (180.0, 38.0), (900.0, 110.0), 0.01, (0.004, 0.9), 0.8);
            note(&mut t, 0.02, 86.0, 0.3, 0.35);
            note(&mut t, 0.02, 93.0, 0.25, 0.2);
        }
        Loose => { t.ring(0.0, 190.0 * r, &[(1.0, 1.0, 0.03), (2.0, 0.6, 0.02), (3.1, 0.3, 0.01)], 0.8).whoosh(0.01, 0.3, (3200.0, 2100.0, 700.0), 2.0, 0.06, 0.9).air(0.0, 0.03, (2500.0, 1200.0), 0.8, 0.0004, 0.005, 0.7); peak = 0.7; }
        Hit => return struck(Stuff::Flesh, false, seed, d),
        BigHit => return struck(Stuff::Flesh, true, seed, d),
        Reel => {
            t.thump(0.0, (160.0, 34.0), 0.05, 0.16, 1.2).air(0.0, 0.16, (3600.0, 500.0), 0.7, 0.0005, 0.03, 1.0);
            clang(&mut t, 0.0, 230.0, 0.30, 0.8);
            note(&mut t, 0.0, 62.0, 0.5, 0.5);
            t.drive(1.8).room(0.9, 0.14);
            peak = 0.95;
        }
        Kill => { t.thump(0.0, (170.0, 30.0), 0.045, 0.15, 1.3).air(0.0, 0.10, (4200.0, 700.0), 0.7, 0.0004, 0.02, 1.0); gore(&mut t, 0.01, 1.0); gore(&mut t, 0.10, 0.6); t.grains(0.03, 0.10, 8, (600.0, 1700.0), (0.004, 0.012), 1.1).drive(1.8).room(0.5, 0.10); peak = 0.96; }
        Block => { clang(&mut t, 0.0, 300.0 * r, 0.06, 0.8); t.ring(0.0, 120.0, &[(1.0, 1.0, 0.05), (2.2, 0.5, 0.03)], 0.9).thump(0.0, (150.0, 60.0), 0.02, 0.06, 1.0).drive(1.6).room(0.4, 0.1); peak = 0.85; }
        Draw => { t.whoosh(0.0, 0.22, (1400.0, 5600.0, 7000.0), 2.6, 0.75, 1.0).ring(0.03, 2350.0 * r, &[(1.0, 1.0, 0.10), (1.52, 0.5, 0.07), (2.31, 0.35, 0.05)], 0.35); peak = 0.5; }
        Perfect => { clang(&mut t, 0.0, 640.0, 0.34, 1.0); clang(&mut t, 0.012, 963.0, 0.28, 0.6); t.thump(0.0, (190.0, 50.0), 0.02, 0.09, 1.2).grains(0.0, 0.2, 26, (4000.0, 9000.0), (0.0008, 0.003), 0.5).drive(1.4).room(0.9, 0.16); peak = 0.96; }
        GuardBreak => { t.thump(0.0, (140.0, 36.0), 0.05, 0.14, 1.2).grains(0.0, 0.35, 30, (500.0, 2600.0), (0.002, 0.012), 1.0); clang(&mut t, 0.0, 170.0, 0.10, 0.8); t.drive(1.8); peak = 0.95; }
        Hurt => {
            struck_into(&mut t, seed, d);
            let f = d.range(150.0, 185.0);
            throat(&mut t, 0.02, 0.32, &[(0.0, f * 1.35), (0.32, f * 0.8)], &[(0.0, EH), (0.32, UR)], 1.0, 0.45, 0.35, 0.8);
            peak = 0.95;
        }
        Tired => { t.whoosh(0.0, 0.5, (900.0, 1500.0, 1000.0), 1.4, 0.7, 0.7).whoosh(0.5, 0.7, (1000.0, 700.0, 400.0), 1.3, 0.2, 1.0); peak = 0.45; }
        Wind => { t.whoosh(0.0, 0.5, (160.0, 700.0, 500.0), 1.6, 0.9, 1.0); peak = 0.45; }
        Now => { note(&mut t, 0.0, 81.0, 0.05, 1.0); peak = 0.35; }
        Grab => {
            // Not a sound a shield is any use against.
            t.growl(0.0, 0.7, (70.0, 140.0), (300.0, 1900.0), 0.03, (0.5, 0.1), 1.0).whoosh(0.0, 0.7, (400.0, 2400.0, 1600.0), 4.0, 0.9, 0.8);
            peak = 0.7;
        }
        Slam => { t.thump(0.0, (130.0, 28.0), 0.06, 0.2, 1.4).air(0.0, 0.5, (900.0, 90.0), 0.7, 0.001, 0.08, 1.2).grains(0.02, 0.6, 40, (300.0, 2000.0), (0.003, 0.012), 0.8).drive(1.9).room(0.8, 0.14); peak = 0.98; }
        Throw => { t.whoosh(0.0, 0.34, (500.0, 1700.0 * r, 600.0), 1.4, 0.35, 1.0); peak = 0.55; }
        Bell => { t.ring(0.0, 146.8, &[(0.5, 0.8, 1.6), (1.0, 0.7, 1.1), (1.005, 0.4, 1.1), (1.19, 0.8, 0.9), (1.5, 0.4, 0.5), (2.0, 1.0, 0.7), (2.67, 0.3, 0.3), (3.0, 0.3, 0.2), (4.2, 0.25, 0.1), (5.4, 0.2, 0.06)], 1.0).thump(0.0, (180.0, 90.0), 0.01, 0.03, 0.5); }
        Knell => { t.ring(0.0, 110.0, &[(0.5, 1.0, 1.5), (1.0, 0.8, 1.0), (1.19, 0.9, 0.9), (1.5, 0.5, 0.5), (2.0, 1.0, 0.6), (2.51, 0.4, 0.3), (3.0, 0.4, 0.2), (4.2, 0.4, 0.1), (5.4, 0.3, 0.06)], 1.0).thump(0.0, (140.0, 34.0), 0.05, 0.2, 1.3).drive(1.5); peak = 0.96; }
        Fire => { t.whoosh(0.0, 1.1, (220.0, 1100.0, 180.0), 0.7, 0.14, 1.4).grains(0.05, 0.9, 46, (900.0, 5500.0), (0.001, 0.005), 0.6).thump(0.0, (110.0, 40.0), 0.05, 0.10, 0.9).drive(1.3); peak = 0.9; }
        Frost => {
            for i in 0..12 { let at = i as f32 * 0.035 * d.range(0.7, 1.3); let n = d.range(88.0, 104.0); note(&mut t, at, n, 0.06, 0.5); }
            t.grains(0.0, 0.5, 50, (3000.0, 10_000.0), (0.0005, 0.003), 0.7).whoosh(0.0, 0.7, (4000.0, 1800.0, 500.0), 1.0, 0.08, 0.6).thump(0.0, (120.0, 60.0), 0.03, 0.07, 0.6);
        }
        Light => { for (i, n) in [74.0, 81.0, 86.0, 93.0].into_iter().enumerate() { note(&mut t, i as f32 * 0.03, n, 0.22, 0.5); } t.whoosh(0.0, 0.7, (1200.0, 5000.0, 2500.0), 1.4, 0.12, 0.7).thump(0.0, (150.0, 70.0), 0.02, 0.06, 0.6); }
        Heal => { for (i, n) in [57.0, 64.0, 69.0, 72.0].into_iter().enumerate() { throat(&mut t, i as f32 * 0.06, 1.1, &[(0.0, hertz(n))], &[(0.0, OO), (1.1, AH)], 0.92, 0.0, 0.35, 0.5); } peak = 0.55; }
        Ward => { t.growl(0.0, 0.9, (110.0, 165.0), (400.0, 1500.0), 0.006, (0.12, 0.6), 0.6); note(&mut t, 0.05, 69.0, 0.35, 0.5); note(&mut t, 0.05, 76.0, 0.3, 0.4); peak = 0.65; }
        Blink => { t.whoosh(0.0, 0.5, (200.0, 3200.0, 5000.0), 1.4, 0.85, 1.1).growl(0.0, 0.5, (40.0, 170.0), (200.0, 1500.0), 0.02, (0.4, 0.04), 0.7).thump(0.44, (140.0, 40.0), 0.02, 0.07, 0.9); }
        Drink => { for i in 0..3 { let (at, f, mut p) = (0.05 + i as f32 * 0.2, d.range(260.0, 330.0), 0.0f32); t.put(at, 0.12, |t, _| { p = (p + f * (1.0 + t * 4.0) / RATE as f32).fract(); (p * std::f32::consts::TAU).sin() * pluck(t, 0.012, 0.024) }); t.air(at, 0.08, (500.0, 900.0), 2.0, 0.01, 0.015, 0.5); } t.whoosh(0.75, 0.5, (1100.0, 800.0, 400.0), 1.2, 0.2, 0.7); peak = 0.55; }
        Gold => { for i in 0..5 { let f = d.range(3100.0, 4600.0); t.ring(i as f32 * d.range(0.03, 0.06), f, &[(1.0, 1.0, 0.035), (1.6, 0.6, 0.02), (2.4, 0.3, 0.012)], d.range(0.3, 0.8)); } peak = 0.5; }
        Find => { for (at, n) in [(0.0, 62.0), (0.11, 69.0), (0.22, 74.0), (0.38, 77.0)] { note(&mut t, at, n, 0.35, 0.6); } peak = 0.6; }
        Chest => { throat(&mut t, 0.0, 0.7, &[(0.0, 28.0), (0.7, 62.0)], &[(0.0, [300.0, 900.0, 2100.0]), (0.7, [480.0, 1300.0, 2700.0])], 1.0, 0.5, 0.05, 0.9); t.ring(0.0, 900.0, &[(1.0, 1.0, 0.02), (2.7, 0.5, 0.01)], 0.6).thump(0.72, (120.0, 60.0), 0.02, 0.06, 1.0); }
        Urn => { t.thump(0.0, (180.0, 90.0), 0.01, 0.03, 0.8); for _ in 0..16 { let (at, f) = (d.unit().powi(2) * 0.4, d.range(900.0, 3800.0)); t.ring(at, f, &[(1.0, 1.0, 0.014), (1.6, 0.6, 0.009), (2.8, 0.3, 0.005)], d.range(0.2, 0.7)); } t.air(0.0, 0.12, (3500.0, 1500.0), 0.7, 0.0005, 0.016, 0.9); }
        Door => { throat(&mut t, 0.0, 0.95, &[(0.0, 26.0), (0.5, 54.0), (0.95, 38.0)], &[(0.0, [260.0, 820.0, 2000.0]), (0.95, [420.0, 1200.0, 2600.0])], 1.0, 0.6, 0.06, 0.9); t.thump(0.0, (110.0, 60.0), 0.02, 0.05, 0.9).thump(1.0, (90.0, 48.0), 0.02, 0.08, 0.7).room(0.8, 0.14); }
        Gate => { t.grains(0.0, 0.9, 70, (900.0, 4200.0), (0.004, 0.02), 0.7).growl(0.0, 0.95, (52.0, 70.0), (300.0, 700.0), 0.04, (0.1, 0.1), 0.6).thump(0.95, (110.0, 30.0), 0.05, 0.2, 1.4); clang(&mut t, 0.95, 160.0, 0.35, 0.9); t.drive(1.4).room(1.4, 0.18); peak = 0.96; }
        Locked => { for at in [0.0, 0.13, 0.22] { t.ring(at, 520.0, &[(1.0, 1.0, 0.012), (2.4, 0.6, 0.008)], 0.8).thump(at, (130.0, 80.0), 0.01, 0.02, 0.7); } peak = 0.6; }
        Secret => { t.growl(0.0, 1.8, (38.0, 44.0), (160.0, 260.0), 0.02, (0.2, 0.6), 0.8).grains(0.0, 1.7, 90, (260.0, 1500.0), (0.003, 0.012), 0.8); for (at, n) in [(1.0, 62.0), (1.25, 65.0), (1.5, 69.0), (1.75, 76.0), (2.1, 74.0)] { note(&mut t, at, n, 0.6, 0.45); } t.room(1.6, 0.16); }
        Lever => { t.ring(0.0, 420.0, &[(1.0, 1.0, 0.02), (2.6, 0.6, 0.012)], 0.8).thump(0.0, (120.0, 60.0), 0.02, 0.05, 0.9).growl(0.15, 1.4, (46.0, 38.0), (200.0, 140.0), 0.03, (0.1, 0.7), 0.6).grains(0.15, 1.3, 50, (300.0, 1400.0), (0.003, 0.01), 0.6); }
        Spring => { clang(&mut t, 0.0, 880.0, 0.06, 0.9); t.whoosh(0.0, 0.2, (2400.0, 4000.0, 1500.0), 1.6, 0.2, 0.8); }
        Snare => { t.ring(0.0, 1100.0, &[(1.0, 1.0, 0.01), (0.3, 0.8, 0.02)], 0.9).growl(0.05, 0.5, (60.0, 90.0), (300.0, 900.0), 0.03, (0.05, 0.2), 0.6); }
        Water => { t.air(0.0, 0.9, (700.0, 260.0), 0.8, 0.02, 0.13, 1.2).grains(0.02, 0.9, 80, (350.0, 2600.0), (0.004, 0.016), 0.7).thump(0.0, (110.0, 45.0), 0.05, 0.10, 0.9); }
        Wake => { t.growl(0.0, 0.8, (70.0, 110.0), (200.0, 800.0), 0.02, (0.05, 0.5), 0.6); peak = 0.3; }
        FoeDie => { gore(&mut t, 0.0, 1.0); t.thump(0.1, (110.0, 50.0), 0.02, 0.07, 1.0); }
        LordWake => { t.thump(0.0, (110.0, 26.0), 0.12, 0.6, 1.5).growl(0.0, 3.6, (38.0, 33.0), (1200.0, 90.0), 0.015, (0.004, 2.8), 1.1).growl(0.0, 3.0, (57.0, 50.0), (1600.0, 120.0), 0.012, (0.004, 2.2), 0.7).air(0.0, 1.6, (1400.0, 90.0), 0.7, 0.001, 0.25, 0.9); throat(&mut t, 0.3, 2.2, &[(0.0, 60.0), (0.7, 118.0), (2.2, 44.0)], &[(0.0, OH), (0.7, AH), (2.2, OO)], 1.7, 0.9, 0.35, 0.9); t.drive(1.9).room(2.4, 0.2); peak = 0.98; }
        LordPart => { t.thump(0.0, (120.0, 28.0), 0.08, 0.35, 1.4).growl(0.0, 2.4, (46.0, 62.0), (900.0, 200.0), 0.02, (0.004, 1.8), 0.9); throat(&mut t, 0.1, 1.6, &[(0.0, 90.0), (0.4, 190.0), (1.6, 60.0)], &[(0.0, OH), (0.4, AH), (1.6, UR)], 1.5, 0.9, 0.3, 0.9); t.drive(1.7).room(1.8, 0.18); peak = 0.96; }
        // The air goes out of the room, and up; then the floor; then a light, from a long way over it.
        Gather => { t.whoosh(0.0, 0.95, (90.0, 700.0, 2600.0), 1.4, 0.92, 1.1).growl(0.0, 1.1, (31.0, 74.0), (120.0, 1500.0), 0.02, (0.8, 0.15), 1.0); for (at, n) in [(0.0, 38.0), (0.28, 45.0), (0.52, 50.0), (0.74, 56.0)] { note(&mut t, at, n, 0.5, 0.35); } t.drive(1.5).room(1.4, 0.16); peak = 0.9; }
        Crash => { t.thump(0.0, (130.0 * r, 22.0), 0.12, 0.55, 1.7).air(0.0, 1.1, (3000.0, 80.0), 0.7, 0.0005, 0.16, 1.2).grains(0.03, 1.1, 90, (180.0, 1900.0), (0.004, 0.02), 1.0).growl(0.0, 1.2, (44.0, 28.0), (700.0, 80.0), 0.03, (0.004, 1.0), 0.8).drive(2.0).room(1.7, 0.18); peak = 0.98; }
        Strike => { t.whoosh(0.0, 0.10, (5200.0, 1800.0, 400.0), 1.4, 0.7, 0.7).thump(0.06, (170.0 * r, 40.0), 0.04, 0.18, 1.3).air(0.06, 0.5, (4200.0, 300.0), 0.8, 0.0005, 0.07, 0.9); note(&mut t, 0.06, 69.0, 0.25, 0.3); t.drive(1.5).room(0.9, 0.14); peak = 0.8; }
        LordDie => { t.thump(0.0, (120.0, 24.0), 0.12, 0.8, 1.5).air(0.0, 2.6, (900.0, 60.0), 0.7, 0.002, 0.5, 1.0); throat(&mut t, 0.05, 3.2, &[(0.0, 150.0), (0.6, 120.0), (3.2, 26.0)], &[(0.0, AH), (1.2, OH), (3.2, OO)], 1.6, 0.8, 0.4, 1.0); t.ring(0.9, 146.8, &[(0.5, 0.8, 1.2), (1.0, 0.7, 0.8), (1.19, 0.7, 0.7), (2.0, 0.8, 0.5), (3.0, 0.2, 0.2)], 0.6).drive(1.6).room(2.6, 0.2); peak = 0.97; }
        Level => { for (at, n) in [(0.0, 50.0), (0.0, 57.0), (0.16, 62.0), (0.32, 65.0), (0.48, 69.0), (0.7, 74.0)] { note(&mut t, at, n, 0.9, 0.5); } for n in [50.0, 57.0, 62.0, 65.0] { throat(&mut t, 0.5, 2.6, &[(0.0, hertz(n))], &[(0.0, OO), (1.0, AH), (2.6, OO)], 1.0, 0.0, 0.3, 0.3); } peak = 0.75; }
        Learn => { for (at, n) in [(0.0, 57.0), (0.1, 64.0), (0.2, 72.0)] { note(&mut t, at, n, 0.5, 0.6); } t.whoosh(0.0, 0.8, (600.0, 2400.0, 900.0), 1.4, 0.4, 0.4); peak = 0.6; }
        Move => { t.ring(0.0, 760.0, &[(1.0, 1.0, 0.006), (2.7, 0.4, 0.004), (0.4, 0.5, 0.010)], 1.0); peak = 0.20; }
        Accept => { t.ring(0.0, 520.0, &[(1.0, 1.0, 0.016), (2.1, 0.5, 0.010), (0.5, 0.7, 0.03)], 1.0).thump(0.0, (150.0, 80.0), 0.01, 0.03, 0.8); peak = 0.40; }
        Back => { t.ring(0.0, 380.0, &[(1.0, 1.0, 0.012), (2.1, 0.5, 0.008), (0.5, 0.6, 0.02)], 1.0).air(0.0, 0.05, (900.0, 500.0), 0.9, 0.002, 0.01, 0.4); peak = 0.32; }
        Buy => { for i in 0..4 { let f = d.range(2900.0, 4200.0); t.ring(i as f32 * 0.06, f, &[(1.0, 1.0, 0.03), (1.6, 0.5, 0.02)], 0.6); } t.thump(0.26, (140.0, 80.0), 0.01, 0.03, 0.9); peak = 0.5; }
        Deny => { t.thump(0.0, (110.0, 72.0), 0.01, 0.04, 1.0).thump(0.12, (92.0, 60.0), 0.01, 0.05, 1.0).ring(0.0, 180.0, &[(1.0, 0.6, 0.03), (2.3, 0.3, 0.02)], 0.6); peak = 0.5; }
        Sleep => { for (at, n) in [(0.0, 69.0), (0.7, 65.0), (1.05, 67.0), (1.75, 64.0), (2.1, 65.0), (2.45, 64.0), (2.8, 62.0)] { note(&mut t, at, n + 5.0, 0.6, 0.5); } peak = 0.45; }
        Fall => { t.whoosh(0.0, 1.1, (1400.0, 600.0, 120.0), 0.8, 0.3, 1.2).thump(1.05, (130.0, 28.0), 0.06, 0.2, 1.5).grains(1.05, 0.5, 26, (300.0, 1800.0), (0.003, 0.01), 0.8).room(1.4, 0.16); peak = 0.95; }
        Talk => { let mut at = 0.0; for _ in 0..4 { let (f, long) = (d.range(105.0, 150.0), d.range(0.07, 0.13)); let m = [AH, OH, EH, UR, OO][(d.unit() * 4.99) as usize]; throat(&mut t, at, long, &[(0.0, f), (long, f * 0.92)], &[(0.0, m), (long, UR)], 1.05, 0.12, 0.4, 0.7); at += long + 0.02; } t.low(2400.0); peak = 0.34; }
        Lamp => { t.grains(0.0, 0.05, 6, (2000.0, 6000.0), (0.001, 0.004), 1.0).whoosh(0.06, 0.5, (300.0, 900.0, 300.0), 0.8, 0.2, 0.9); peak = 0.45; }
        LampOut => { t.whoosh(0.0, 0.5, (1500.0, 700.0, 200.0), 1.0, 0.08, 1.0).growl(0.1, 1.2, (62.0, 41.0), (300.0, 90.0), 0.01, (0.1, 0.9), 0.8); peak = 0.7; }
        // The same bell, larger and smaller: see `client::sound`.
        LowBell | MidBell | HighBell => {}
        Draft => { t.whoosh(0.0, 1.3, (300.0, 900.0, 400.0), 4.0, 0.5, 1.0); peak = 0.4; }
    }
    t.done(peak)
}

/// The blow, from the inside.
fn struck_into(t: &mut Tape, _: u32, d: &mut Dice) {
    t.thump(0.0, (d.range(140.0, 170.0), 38.0), 0.03, 0.10, 1.4).air(0.0, 0.10, (1500.0, 300.0), 0.8, 0.0008, 0.02, 0.9);
    gore(t, 0.004, 0.7);
    t.drive(1.6);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_makes_a_sound_and_none_of_it_is_too_long() {
        let mut all = vec![Cue::Spatter, Cue::Fall, Cue::Breath];
        for v in [Voice::Bone, Voice::Wet, Voice::Beast, Voice::Child, Voice::Robe, Voice::Brass, Voice::Moth, Voice::Stone, Voice::Fire, Voice::Man, Voice::Shade, Voice::Straw] {
            all.extend([Act::Lurk, Act::See, Act::Wind, Act::Hurt, Act::Die, Act::Step].map(|a| Cue::Foe(v, a)));
        }
        for g in [Stuff::Flesh, Stuff::Bone, Stuff::Metal, Stuff::Stone, Stuff::Cloth, Stuff::Straw, Stuff::Nothing] {
            all.extend([Cue::Struck(g, false), Cue::Struck(g, true)]);
        }
        all.extend([Snd::Swing, Snd::Hurt, Snd::Perfect, Snd::Kill, Snd::LordWake, Snd::Talk, Snd::Clean, Snd::Move, Snd::Page, Snd::Gather, Snd::Crash, Snd::Strike].map(Cue::Snd));
        for cue in all {
            let s = draw(cue, 0);
            let most = s.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
            assert!(most > 3000, "{cue:?} is hardly there: {most}");
            assert!(s.len() < RATE as usize * 6, "{cue:?} goes on");
        }
    }
}
