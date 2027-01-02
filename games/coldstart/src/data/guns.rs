//! Guns: ten makers, each with a way of its own, and a gun for every number there is. A gun is kept
//! as a [`GunSeed`]; [`GunSeed::build`] always makes the same one of it, on every machine.

use super::{fits::{COATS, Fit, Worked}, names, stuff::{Element, Rare, Stuff}};
use oz_core::{
    synth::Voice,
    arsenal::{
        Action, AttachmentTable, BarrelShape, Caliber, FireMode, Foregrip, GripShape, GunClass, GunFrame, GunLayout, MagShape, ReceiverShape, ReloadStyle, Resolved, SLOT_COUNT, StockShape, WeaponDef, WeaponState, ammo_for, resolve, slot,
        standard_attachments,
    },
    kit::blank_weapon,
    model::Paint,
    rng::Rng,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de, ser::SerializeTuple};
use std::sync::OnceLock;

/// Who made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Maker { Hollis, Vanta, Oxbow, Kestrel, Meridian, Brickworks, SaintRoche, Tallow, Parallax, Junction }

/// The one thing only this maker's guns do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quirk {
    /// A hit in the head does so much more on top.
    HeadHunter(f32),
    /// Nobody hears it further off than so many metres.
    Whisper(f32),
    /// The last round in the magazine does so many times the harm.
    LastWord(f32),
    /// The longer the trigger is held, the straighter it shoots.
    Settles,
    /// Fills itself while it is not fired: rounds a second. Uses cells only to be reloaded by hand.
    Recharges(f32),
    /// Every round goes off where it lands, so many metres round.
    Bursts(f32),
    /// A share of the harm comes back to whoever fires it, and a little to friends beside them.
    Mends(f32),
    /// Always alight.
    Burns,
    /// Rounds bend toward whoever was nearly hit, by so many radians.
    Bends(f32),
    /// Now and then it shoots and nothing is used up.
    Finds(f32),
}

/// All there is to know of a maker.
pub struct MakerFacts {
    pub name: &'static str,
    /// Stamped on the side.
    pub motto: &'static str,
    pub quirk: Quirk,
    pub says: &'static str,
    pub bodies: &'static [Paint],
    pub accents: &'static [Paint],
    pub furniture: &'static [Paint],
    pub shapes: &'static [ReceiverShape],
    pub stocks: &'static [StockShape],
    pub barrels: &'static [BarrelShape],
    pub makes: &'static [GunKind],
    pub harm: f32,
    pub pace: f32,
    pub magazine: f32,
    pub spread: f32,
    pub recoil: f32,
    pub reload: f32,
    /// Metres on the wider side of the usual.
    pub bulk: f32,
}

const PLAIN: MakerFacts = MakerFacts {
    name: "", motto: "", quirk: Quirk::Settles, says: "", bodies: &[Paint::Steel], accents: &[Paint::Dark], furniture: &[Paint::Polymer], shapes: &[ReceiverShape::Box], stocks: &[StockShape::Fixed],
    barrels: &[BarrelShape::Plain], makes: &GunKind::ALL, harm: 1.0, pace: 1.0, magazine: 1.0, spread: 1.0, recoil: 1.0, reload: 1.0, bulk: 1.0,
};

/// What sort of gun it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum GunKind { Pistol, Revolver, Smg, Rifle, Burst, Lever, Shotgun, Double, Sniper, Lmg, Launcher }

use GunKind::*;

static MAKERS: [MakerFacts; 10] = [
    MakerFacts {
        name: "HOLLIS & DAUGHTERS", motto: "MADE ONCE", quirk: Quirk::HeadHunter(0.6), says: "HEAD HITS DO FAR MORE. FEW ROUNDS, EACH OF THEM MEANT.",
        bodies: &[Paint::Gunmetal, Paint::Steel], accents: &[Paint::Gold, Paint::Copper], furniture: &[Paint::Walnut, Paint::Oak], shapes: &[ReceiverShape::Round, ReceiverShape::Box],
        stocks: &[StockShape::Sloped, StockShape::Fixed, StockShape::Thumbhole], barrels: &[BarrelShape::Plain, BarrelShape::Rib], makes: &[Pistol, Revolver, Rifle, Lever, Shotgun, Double, Sniper],
        harm: 1.35, pace: 0.78, magazine: 0.7, spread: 0.7, recoil: 1.25, ..PLAIN
    },
    MakerFacts {
        name: "VANTA", motto: "YOU DID NOT HEAR THIS", quirk: Quirk::Whisper(9.0), says: "QUIET. NOTHING COMES RUNNING.",
        bodies: &[Paint::Polymer, Paint::Dark], accents: &[Paint::Dark, Paint::Purple], furniture: &[Paint::Polymer], shapes: &[ReceiverShape::Sleek, ReceiverShape::Angular],
        stocks: &[StockShape::Skeleton, StockShape::Folding], barrels: &[BarrelShape::Shroud, BarrelShape::Plain], makes: &[Pistol, Smg, Rifle, Burst, Sniper],
        harm: 0.95, spread: 0.8, recoil: 0.7, magazine: 0.9, ..PLAIN
    },
    MakerFacts {
        name: "OXBOW", motto: "FENCE, FIELD, FAMILY", quirk: Quirk::LastWord(2.5), says: "THE LAST ROUND IN IT HITS MORE THAN TWICE AS HARD.",
        bodies: &[Paint::Rust, Paint::Iron], accents: &[Paint::Mustard, Paint::Olive], furniture: &[Paint::Wood, Paint::Oak], shapes: &[ReceiverShape::Box, ReceiverShape::Round],
        stocks: &[StockShape::Sloped, StockShape::Fixed], barrels: &[BarrelShape::Plain, BarrelShape::Rib, BarrelShape::Lug], makes: &[Revolver, Lever, Shotgun, Double, Sniper],
        harm: 1.15, reload: 0.85, recoil: 1.1, ..PLAIN
    },
    MakerFacts {
        name: "KESTREL", motto: "HOLD IT DOWN", quirk: Quirk::Settles, says: "THE LONGER YOU HOLD IT DOWN, THE STRAIGHTER IT SHOOTS.",
        bodies: &[Paint::Tan, Paint::Sand], accents: &[Paint::Coral, Paint::Mustard], furniture: &[Paint::Polymer, Paint::Olive], shapes: &[ReceiverShape::Slab, ReceiverShape::Angular],
        stocks: &[StockShape::Tube, StockShape::Skeleton], barrels: &[BarrelShape::Shroud, BarrelShape::Brake, BarrelShape::Fluted], makes: &[Smg, Rifle, Lmg],
        harm: 0.8, pace: 1.35, magazine: 1.5, spread: 1.8, recoil: 0.85, reload: 1.15, ..PLAIN
    },
    MakerFacts {
        name: "MERIDIAN", motto: "THE LIGHT IS ON US", quirk: Quirk::Recharges(1.6), says: "FILLS ITSELF UP WHILE YOU WAIT.",
        bodies: &[Paint::White, Paint::Haze, Paint::Porcelain], accents: &[Paint::Aether, Paint::Blue, Paint::Violet], furniture: &[Paint::Haze, Paint::Polymer], shapes: &[ReceiverShape::Sleek],
        stocks: &[StockShape::Skeleton, StockShape::Precision], barrels: &[BarrelShape::Rails, BarrelShape::Shroud], makes: &[Pistol, Smg, Rifle, Burst, Sniper],
        harm: 0.95, magazine: 0.8, spread: 0.6, recoil: 0.5, ..PLAIN
    },
    MakerFacts {
        name: "BRICKWORKS", motto: "IF IT STANDS, AGAIN", quirk: Quirk::Bursts(1.7), says: "EVERY ROUND GOES OFF. MIND THE WALLS, AND YOUR FRIENDS.",
        bodies: &[Paint::Brick, Paint::Iron], accents: &[Paint::Mustard, Paint::Dark], furniture: &[Paint::Iron, Paint::Rubber], shapes: &[ReceiverShape::Slab, ReceiverShape::Box],
        stocks: &[StockShape::Heavy, StockShape::Fixed], barrels: &[BarrelShape::Brake, BarrelShape::Lug], makes: &[Pistol, Shotgun, Rifle, Lmg, Launcher, Revolver],
        harm: 1.1, pace: 0.6, magazine: 0.6, spread: 1.3, recoil: 1.5, reload: 1.3, bulk: 1.18,
    },
    MakerFacts {
        name: "SAINT-ROCHE", motto: "DO SOME HARM", quirk: Quirk::Mends(0.05), says: "A LITTLE OF WHAT IT TAKES COMES BACK TO YOU, AND TO A FRIEND BESIDE YOU.",
        bodies: &[Paint::Cream, Paint::Ivory], accents: &[Paint::Red, Paint::Coral], furniture: &[Paint::Cream, Paint::Sage], shapes: &[ReceiverShape::Sleek, ReceiverShape::Round],
        stocks: &[StockShape::Folding, StockShape::Thumbhole], barrels: &[BarrelShape::Plain, BarrelShape::Shroud], makes: &[Pistol, Smg, Burst, Rifle, Shotgun],
        harm: 0.88, spread: 0.85, recoil: 0.8, ..PLAIN
    },
    MakerFacts {
        name: "TALLOW", motto: "KEEP WARM", quirk: Quirk::Burns, says: "EVERYTHING IT HITS IS ON FIRE.",
        bodies: &[Paint::Burnt, Paint::Copper], accents: &[Paint::Spark, Paint::Glow], furniture: &[Paint::Burnt, Paint::Walnut], shapes: &[ReceiverShape::Round],
        stocks: &[StockShape::Tube, StockShape::Skeleton], barrels: &[BarrelShape::Shroud, BarrelShape::Lug], makes: &[Pistol, Revolver, Smg, Shotgun, Double, Lmg],
        harm: 0.68, ..PLAIN
    },
    MakerFacts {
        name: "PARALLAX", motto: "IT WAS ALWAYS GOING TO", quirk: Quirk::Bends(0.075), says: "A SHOT THAT NEARLY HIT BENDS UNTIL IT DOES.",
        bodies: &[Paint::Violet, Paint::Slate, Paint::Petrol], accents: &[Paint::Violet, Paint::Aether], furniture: &[Paint::Glass, Paint::Slate], shapes: &[ReceiverShape::Angular, ReceiverShape::Sleek],
        stocks: &[StockShape::Precision, StockShape::Skeleton], barrels: &[BarrelShape::Rails, BarrelShape::Fluted, BarrelShape::Twin], makes: &[Pistol, Smg, Rifle, Burst, Sniper],
        harm: 0.82, spread: 1.2, recoil: 0.7, ..PLAIN
    },
    MakerFacts {
        name: "JUNCTION", motto: "WE HAD THESE LEFT OVER", quirk: Quirk::Finds(0.22), says: "ONE SHOT IN FIVE COSTS NOTHING. NOBODY KNOWS HOW.",
        bodies: &[Paint::Rust, Paint::Metal, Paint::Olive], accents: &[Paint::Teal, Paint::Coral, Paint::Mustard], furniture: &[Paint::Canvas, Paint::Wood, Paint::Rubber], shapes: &[ReceiverShape::Box, ReceiverShape::Slab, ReceiverShape::Round],
        stocks: &[StockShape::Skeleton, StockShape::Tube, StockShape::Heavy], barrels: &[BarrelShape::Plain, BarrelShape::Shroud, BarrelShape::Twin], makes: &[Pistol, Smg, Rifle, Shotgun, Lmg, Launcher],
        spread: 1.25, reload: 1.1, magazine: 1.15, ..PLAIN
    },
];

impl Maker {
    #[rustfmt::skip]
    pub const ALL: [Maker; 10] = [
        Maker::Hollis, Maker::Vanta, Maker::Oxbow, Maker::Kestrel, Maker::Meridian,
        Maker::Brickworks, Maker::SaintRoche, Maker::Tallow, Maker::Parallax, Maker::Junction,
    ];
    pub fn facts(self) -> &'static MakerFacts {
        &MAKERS[self as usize]
    }
}

impl GunKind {
    pub const ALL: [GunKind; 11] = [Pistol, Revolver, Smg, Rifle, Burst, Lever, Shotgun, Double, Sniper, Lmg, Launcher];

    pub fn name(self) -> &'static str {
        ["PISTOL", "REVOLVER", "SMG", "RIFLE", "BURST RIFLE", "REPEATER", "SHOTGUN", "DOUBLE", "LONG RIFLE", "MACHINE GUN", "LAUNCHER"][self as usize]
    }

    fn base(self) -> WeaponDef {
        let (b, frame) = (blank_weapon(), GunFrame::RIFLE);
        let gun = |f: GunFrame, d: WeaponDef| WeaponDef { frame: Some(f), ..d };
        match self {
            Pistol => gun(
                GunFrame { width: 0.065, height: 0.11, receiver: 0.24, barrel: 0.05, bore: 0.03, stock: StockShape::None, handguard: false, ..frame },
                WeaponDef { class: GunClass::Pistol, caliber: Caliber::Pistol, action: Action::Semi, mag: 12, damage: 26.0, interval: 0.15, reload: 0.95, spread: 0.012, ads_spread: 0.4, range: 25.0, recoil: 0.65, ads_fov: 58.0, sound: Voice::Pistol, weight: 0.9, ..b },
            ),
            Revolver => gun(
                GunFrame { width: 0.06, height: 0.11, receiver: 0.22, barrel: 0.17, bore: 0.036, mag: MagShape::Cylinder, stock: StockShape::None, handguard: false, grip: GripShape::Raked, ..frame },
                WeaponDef { class: GunClass::Pistol, caliber: Caliber::Magnum, action: Action::Semi, mag: 6, damage: 62.0, interval: 0.36, reload: 1.7, spread: 0.01, ads_spread: 0.3, range: 34.0, recoil: 1.9, ads_fov: 56.0, sound: Voice::BoltAction, weight: 1.3, ..b },
            ),
            Smg => gun(
                GunFrame { width: 0.075, height: 0.12, receiver: 0.3, barrel: 0.14, bore: 0.035, mag_len: 1.4, fore: Foregrip::Angled, ..frame },
                WeaponDef { class: GunClass::Smg, caliber: Caliber::Pistol, action: Action::Auto, mag: 30, damage: 17.0, interval: 0.075, reload: 1.4, spread: 0.02, ads_spread: 0.45, range: 14.0, recoil: 0.32, ads_fov: 58.0, sound: Voice::Smg, weight: 2.6, ..b },
            ),
            Rifle => gun(
                GunFrame { mag: MagShape::Curved, rails: true, ..frame },
                WeaponDef { class: GunClass::Rifle, caliber: Caliber::Rifle, action: Action::Auto, mag: 28, damage: 27.0, interval: 0.105, reload: 1.7, spread: 0.014, ads_spread: 0.25, range: 48.0, recoil: 0.55, ads_fov: 52.0, sound: Voice::Carbine, weight: 3.5, ..b },
            ),
            Burst => gun(
                GunFrame { layout: GunLayout::Bullpup, barrel: 0.26, ..frame },
                WeaponDef { class: GunClass::Rifle, caliber: Caliber::Rifle, action: Action::Burst(3), mag: 27, damage: 30.0, interval: 0.06, reload: 1.75, spread: 0.011, ads_spread: 0.25, range: 55.0, recoil: 0.5, ads_fov: 50.0, sound: Voice::Carbine, weight: 3.4, ..b },
            ),
            Lever => gun(
                GunFrame { receiver: 0.28, barrel: 0.46, bore: 0.034, mag: MagShape::Tube, stock: StockShape::Sloped, grip: GripShape::Lever, handguard: false, ..frame },
                WeaponDef { class: GunClass::Rifle, caliber: Caliber::Magnum, action: Action::Semi, reload_style: ReloadStyle::Single, mag: 8, damage: 74.0, interval: 0.55, reload: 0.36, spread: 0.008, ads_spread: 0.15, range: 60.0, recoil: 1.3, ads_fov: 48.0, sound: Voice::BoltAction, weight: 3.2, ..b },
            ),
            Shotgun => gun(
                GunFrame { height: 0.12, receiver: 0.32, barrel: 0.44, bore: 0.05, mag: MagShape::Tube, handguard: false, grip: GripShape::Wrist, stock: StockShape::Sloped, ..frame },
                WeaponDef { class: GunClass::Shotgun, caliber: Caliber::Shell, action: Action::Pump, reload_style: ReloadStyle::Single, mag: 6, damage: 17.0, interval: 0.72, reload: 0.42, pellets: 9, spread: 0.06, ads_spread: 0.65, range: 9.0, recoil: 1.6, ads_fov: 60.0, sound: Voice::PumpShotgun, weight: 3.4, ..b },
            ),
            Double => gun(
                GunFrame { height: 0.11, receiver: 0.24, barrel: 0.46, bore: 0.05, mag: MagShape::Internal, handguard: false, grip: GripShape::Wrist, stock: StockShape::Sloped, barrel_shape: BarrelShape::Twin, ..frame },
                WeaponDef { class: GunClass::Shotgun, caliber: Caliber::Shell, action: Action::Semi, mag: 2, damage: 22.0, interval: 0.22, reload: 1.5, pellets: 10, spread: 0.07, ads_spread: 0.7, range: 8.0, recoil: 2.2, ads_fov: 60.0, sound: Voice::PumpShotgun, weight: 3.0, ..b },
            ),
            Sniper => gun(
                GunFrame { receiver: 0.36, barrel: 0.56, bore: 0.036, mag_len: 0.6, bipod: false, ..frame },
                WeaponDef { class: GunClass::Sniper, caliber: Caliber::Magnum, action: Action::Bolt, mag: 5, damage: 150.0, interval: 1.15, reload: 2.3, spread: 0.03, ads_spread: 0.02, range: 130.0, recoil: 2.4, ads_fov: 24.0, sound: Voice::BoltAction, weight: 5.2, defaults: { let mut d = [0; SLOT_COUNT]; d[slot::OPTIC] = 5; d }, ..b },
            ),
            Lmg => gun(
                GunFrame { width: 0.1, height: 0.15, receiver: 0.4, barrel: 0.42, bore: 0.044, mag: MagShape::Belt, ..frame },
                WeaponDef { class: GunClass::Lmg, caliber: Caliber::Rifle, action: Action::Auto, reload_style: ReloadStyle::Belt, mag: 70, damage: 26.0, interval: 0.085, reload: 3.6, spread: 0.026, ads_spread: 0.35, range: 46.0, recoil: 0.5, ads_fov: 56.0, sound: Voice::HeavyMachineGun, weight: 7.5, ..b },
            ),
            Launcher => gun(
                GunFrame { width: 0.1, height: 0.14, receiver: 0.3, barrel: 0.3, bore: 0.09, mag: MagShape::Cylinder, handguard: false, ..frame },
                WeaponDef { class: GunClass::Launcher, caliber: Caliber::Rocket, action: Action::Semi, reload_style: ReloadStyle::Single, mag: 4, damage: 150.0, interval: 0.8, reload: 0.8, spread: 0.012, ads_spread: 0.4, range: 200.0, splash: 4.2, recoil: 2.0, mode: FireMode::Projectile { speed: 34.0, gravity: 9.0 }, ads_fov: 56.0, sound: Voice::Launcher, weight: 5.6, ..b },
            ),
        }
    }

    /// How far its shot is heard by what hunts, in metres.
    pub fn loud(self) -> f32 {
        [38.0, 50.0, 40.0, 58.0, 56.0, 60.0, 58.0, 62.0, 76.0, 64.0, 80.0][self as usize]
    }
}

/// A gun in eight bytes and a little: who made it, how rare it is, how strong, and the number
/// everything else about it is drawn from. What somebody has changed about it comes after that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GunSeed {
    pub seed: u32,
    pub maker: Maker,
    pub kind: GunKind,
    pub rare: Rare,
    pub level: u8,
    pub worked: Worked,
}

/// Set in the level of a gun that is written down when somebody has worked on it: only then does it say
/// how. So those that were written down before that could be done are read as they are, and what is sent of a
/// shot stays as short as it was.
const WORKED_ON: u8 = 0x80;

impl Serialize for GunSeed {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let worked = self.worked != Worked::NOT;
        let mut t = s.serialize_tuple(5 + usize::from(worked))?;
        t.serialize_element(&self.seed)?;
        t.serialize_element(&self.maker)?;
        t.serialize_element(&self.kind)?;
        t.serialize_element(&self.rare)?;
        t.serialize_element(&(self.level & !WORKED_ON | if worked { WORKED_ON } else { 0 }))?;
        if worked { t.serialize_element(&self.worked)? }
        t.end()
    }
}

impl<'de> Deserialize<'de> for GunSeed {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Reads;
        impl<'de> de::Visitor<'de> for Reads {
            type Value = GunSeed;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a gun")
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut a: A) -> Result<GunSeed, A::Error> {
                fn next<'de, T: Deserialize<'de>, A: de::SeqAccess<'de>>(a: &mut A, n: usize) -> Result<T, A::Error> {
                    a.next_element()?.ok_or_else(|| de::Error::invalid_length(n, &"a gun"))
                }
                let (seed, maker, kind, rare, level) = (next(&mut a, 0)?, next(&mut a, 1)?, next(&mut a, 2)?, next(&mut a, 3)?, next::<u8, A>(&mut a, 4)?);
                let worked = if level & WORKED_ON != 0 { next(&mut a, 5)? } else { Worked::NOT };
                Ok(GunSeed { seed, maker, kind, rare, level: (level & !WORKED_ON).max(1), worked })
            }
        }
        d.deserialize_tuple(6, Reads)
    }
}

/// Degrees one sees with the bare eye, to which what a sight shows is held.
const BARE_VIEW: f32 = 70.0;

/// The gun a [`GunSeed`] stands for, ready to be fired and drawn.
#[derive(Clone, Debug)]
pub struct Gun {
    pub seed: GunSeed,
    pub name: String,
    pub def: WeaponDef,
    pub parts: [u8; SLOT_COUNT],
    /// What its maker, and whoever had it before, put on it.
    pub born: [u8; SLOT_COUNT],
    pub stats: Resolved,
    pub quirk: Quirk,
    pub element: Element,
    /// How often a hit takes hold with its element.
    pub takes: f32,
    pub ammo: Stuff,
    /// What the storied ones say when they are looked at.
    pub tale: Option<&'static str>,
}

/// How much stronger each level of anything is than the one before.
pub const PER_LEVEL: f32 = 1.13;

/// All the parts there are.
pub fn parts() -> &'static AttachmentTable {
    static TABLE: OnceLock<AttachmentTable> = OnceLock::new();
    TABLE.get_or_init(standard_attachments)
}

impl GunSeed {
    /// Any gun, as strong as this level and as lucky as that.
    pub fn roll(rng: &mut Rng, level: u8, luck: f32) -> Self {
        let rare = Rare::roll(rng.unit(), luck);
        Self::of(rng, level, rare)
    }

    pub fn of(rng: &mut Rng, level: u8, rare: Rare) -> Self {
        let maker = Maker::ALL[rng.below(Maker::ALL.len())];
        let mut kind = *rng.pick(maker.facts().makes).unwrap_or(&Pistol);
        // Launchers and machine guns are not lying about near where it begins.
        if level < 4 && matches!(kind, Launcher | Lmg) {
            kind = if maker.facts().makes.contains(&Pistol) { Pistol } else { Smg };
        }
        Self { seed: rng.next_u64() as u32, maker, kind, rare, level: level.max(1), worked: Worked::NOT }
    }

    pub fn build(self) -> Gun {
        let mut rng = Rng::new(u64::from(self.seed) ^ (self.maker as u64) << 40 ^ (self.kind as u64) << 48);
        let m = self.maker.facts();
        let mut def = self.kind.base();
        let around = |rng: &mut Rng, by: f32| rng.range(1.0 - by, 1.0 + by);
        let energy = self.maker == Maker::Meridian;
        def.damage *= m.harm * around(&mut rng, 0.12) * self.rare.times() * PER_LEVEL.powi(i32::from(self.level) - 1);
        def.interval /= m.pace * around(&mut rng, 0.12);
        def.spread *= m.spread * around(&mut rng, 0.15);
        def.recoil *= m.recoil * around(&mut rng, 0.15);
        def.reload *= m.reload * around(&mut rng, 0.12);
        let grace = self.rare.grace();
        (def.recoil, def.spread, def.reload) = (def.recoil / grace, def.spread / grace, def.reload / grace);
        def.range *= around(&mut rng, 0.15);
        if self.kind != Double {
            def.mag = ((f32::from(def.mag) * m.magazine * around(&mut rng, 0.18) * grace).round() as u16).max(if self.kind == Launcher { 1 } else { 3 });
        }
        if energy {
            def.caliber = Caliber::Energy;
            def.reload_style = ReloadStyle::Magazine;
        }
        if let Some(f) = &mut def.frame {
            f.body = *rng.pick(m.bodies).unwrap_or(&f.body);
            f.accent = *rng.pick(m.accents).unwrap_or(&f.accent);
            f.furniture = *rng.pick(m.furniture).unwrap_or(&f.furniture);
            f.shape = *rng.pick(m.shapes).unwrap_or(&f.shape);
            f.width *= m.bulk;
            f.height *= m.bulk * rng.range(0.94, 1.08);
            f.receiver *= rng.range(0.92, 1.12);
            f.barrel *= rng.range(0.8, 1.25);
            if self.kind != Double {
                f.barrel_shape = *rng.pick(m.barrels).unwrap_or(&f.barrel_shape);
            }
            if !matches!(self.kind, Pistol | Revolver) && !matches!(f.grip, GripShape::Wrist | GripShape::Lever) {
                f.stock = *rng.pick(m.stocks).unwrap_or(&f.stock);
                f.carry = rng.chance(0.15);
            }
            if energy && f.mag != MagShape::Cylinder {
                f.mag = MagShape::Cell;
            } else if matches!(self.kind, Smg | Rifle) && rng.chance(0.25) {
                f.mag = *rng.pick(&[MagShape::Drum, MagShape::Top, MagShape::Box]).unwrap_or(&f.mag);
            }
        }
        // The rarer it is, the more somebody has hung on it.
        let mut equipped = def.defaults;
        let fits = 0.10 + 0.17 * self.rare as u8 as f32;
        for (at, variants) in parts().iter().enumerate().take(slot::AMMO) {
            if equipped[at] == 0 && rng.chance(fits) {
                let can: Vec<usize> = (1..variants.len()).filter(|v| def.accepts(variants[*v].classes) && !(energy && at == slot::MUZZLE)).collect();
                equipped[at] = rng.pick(&can).map_or(0, |v| *v as u8);
            }
        }
        if self.maker == Maker::Vanta && !matches!(self.kind, Launcher) {
            equipped[slot::MUZZLE] = 2;
        }
        if self.rare >= Rare::Fine && !energy && self.kind != Launcher && rng.chance(0.3) {
            equipped[slot::AMMO] = rng.below(ammo_for(def.caliber).len()) as u8;
        }
        // What it is called and what its hits do was settled with it. The rest is whoever has it now.
        let born = equipped;
        let equipped = self.worked.over(&def, born);
        if let (Some(f), Some(coat)) = (&mut def.frame, COATS.get(usize::from(self.worked.coat)).filter(|_| self.worked.coat > 0)) {
            (f.body, f.accent, f.furniture) = (coat.body, coat.accent, coat.furniture);
        }
        let state = WeaponState { equipped, ..WeaponState::fresh(&def) };
        let stats = resolve(&def, &state, parts());
        let element = if m.quirk == Quirk::Burns {
            Element::Fire
        } else if rng.chance([0.05, 0.15, 0.35, 0.6, 0.85, 1.0, 1.0, 1.0][self.rare as usize]) {
            Element::REAL[rng.below(4)]
        } else {
            Element::None
        };
        let takes = if m.quirk == Quirk::Burns { 1.0 } else if element == Element::None { 0.0 } else { (0.14 + 0.07 * self.rare as u8 as f32) * (stats.interval / 0.12).clamp(0.8, 4.0) }.min(0.9);
        let ammo = if energy { Stuff::Cell } else {
            match self.kind { Pistol | Smg | Revolver => Stuff::Light, Rifle | Burst | Lever | Sniper | Lmg => Stuff::Heavy, Shotgun | Double => Stuff::Shell, Launcher => Stuff::Rocket }
        };
        let (name, tale) = if self.rare >= Rare::Storied {
            let (name, tale) = names::storied(&mut rng);
            (name.to_string(), Some(tale))
        } else {
            (names::gun(&mut rng, self.maker, self.kind, element, self.rare), None)
        };
        // Rounds that burn set alight whatever the gun itself does.
        let (element, takes) = if stats.burn > 0.0 { (Element::Fire, takes.max((0.3 * (stats.interval / 0.12).clamp(0.8, 2.5)).min(0.9))) } else { (element, takes) };
        Gun { seed: self, name, def, parts: equipped, born, stats, quirk: m.quirk, element, takes, ammo, tale }
    }
}

impl Gun {
    /// Harm in a second of firing it, reloading left out.
    pub fn a_second(&self) -> f32 {
        self.stats.damage * f32::from(self.stats.pellets) / self.beat()
    }
    /// How much of what one sees is left to see through its sights: less is nearer.
    pub fn narrows(&self) -> f32 {
        (self.stats.ads_fov / BARE_VIEW).clamp(0.16, 0.86)
    }
    /// It is looked through, and not over: a tube with glass at both ends.
    pub fn has_tube(&self) -> bool {
        self.stats.scope.magnifies()
    }
    /// Seconds from one pull to the next, a burst counted as its rounds.
    fn beat(&self) -> f32 {
        match self.def.action {
            Action::Burst(n) => (self.stats.interval * f32::from(n) + 0.24) / f32::from(n),
            _ => self.stats.interval,
        }
    }
    /// How far off it is heard by what hunts.
    pub fn loud(&self) -> f32 {
        let loud = self.seed.kind.loud();
        match self.quirk {
            Quirk::Whisper(metres) => metres,
            _ if self.stats.quiet => loud * 0.35,
            // Less of a flash is less to notice.
            _ if self.stats.muzzle_flash < 100 => loud * (0.7 + 0.3 * f32::from(self.stats.muzzle_flash) / 100.0),
            _ => loud,
        }
    }
    /// What hangs on it now.
    pub fn hung(&self) -> impl Iterator<Item = Fit> + '_ {
        self.parts.iter().enumerate().filter_map(|(p, at)| Fit::off(&self.def, p, *at))
    }
    /// What it would fetch, without what hangs on it.
    pub fn worth(&self) -> u32 {
        ((14.0 + f32::from(self.seed.level) * 6.0) * (1.0 + (self.seed.rare as u8 as f32).powf(1.6))) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_is_the_same_gun_and_every_maker_makes_something() {
        let mut rng = Rng::new(4);
        for maker in Maker::ALL {
            for kind in maker.facts().makes {
                let seed = GunSeed { seed: rng.next_u64() as u32, maker, kind: *kind, rare: Rare::Fine, level: 7, worked: Worked::NOT };
                let (a, b) = (seed.build(), seed.build());
                assert_eq!(a.name, b.name);
                assert_eq!(a.parts, b.parts);
                assert!(a.stats.damage > 0.0 && a.stats.mag > 0 && a.stats.interval > 0.02, "{}", a.name);
                assert!(!oz_core::arsenal::assemble(&a.def, &a.parts).parts.is_empty());
            }
        }
    }

    #[test]
    fn a_gun_is_written_down_as_before_until_somebody_works_on_it() {
        let plain = GunSeed { seed: 77, maker: Maker::Kestrel, kind: Rifle, rare: Rare::Good, level: 9, worked: Worked::NOT };
        let before = bincode::serialize(&(77u32, Maker::Kestrel, Rifle, Rare::Good, 9u8)).unwrap();
        assert_eq!(bincode::serialize(&plain).unwrap(), before);
        let g = plain.build();
        let mut worked = plain;
        worked.worked = Worked::NOT.with(&g, slot::OPTIC, 3).with(&g, slot::BARREL, 1);
        (worked.worked.coat, worked.worked.charm) = (3, 2);
        for s in [plain, worked] {
            // Whatever comes after it is still read from where it begins.
            let all = bincode::serialize(&(s, 0xBEEF_u32)).unwrap();
            assert_eq!(bincode::deserialize::<(GunSeed, u32)>(&all).unwrap(), (s, 0xBEEF));
        }
        let w = worked.build();
        assert_eq!((w.name.as_str(), w.parts[slot::OPTIC], w.parts[slot::BARREL]), (g.name.as_str(), 3, 1));
        assert!(w.stats.range > g.stats.range);
    }

    #[test]
    fn rarer_and_higher_is_stronger() {
        let gun = |rare, level| GunSeed { seed: 9, maker: Maker::Hollis, kind: Rifle, rare, level, worked: Worked::NOT }.build().a_second();
        assert!(gun(Rare::Great, 5) > gun(Rare::Plain, 5));
        assert!(gun(Rare::Plain, 9) > gun(Rare::Plain, 5) * 1.4);
    }
}
