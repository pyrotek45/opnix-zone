//! Procedural sound effects. No audio files ship with the game.
//!
//! [`render_in`] makes a [`Clip`]; [`Clip::wav`] wraps it in a WAV container so any audio
//! backend can decode it. The recipes are kept by what they are: [`guns`], [`foley`] (hands,
//! feet and things), [`voices`], [`signals`] (what the game says), [`places`] (loops) and
//! [`engines`], all made with the tools in [`kit`]. Each sound is then brought to the level
//! [`Sfx::level`] gives it, which is where the mix is made.

pub mod engines;
mod foley;
mod guns;
mod kit;
mod places;
mod signals;
mod voices;

pub use guns::Voice;
pub use kit::loudness;

use foley::Floor;
use kit::{FIELD, Place, Tape};

pub const SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Sfx {
    /// Weapon report, as `WeaponDef::sound` has it.
    Shot(Voice),
    /// The same with a suppressor on.
    ShotQuiet(Voice),
    /// What the surroundings give back of a shot or a blast: a small gun's, a rifle's, a big
    /// gun's, an explosion's (0..=3).
    Tail(u8),
    Reload,
    DryFire,
    Hit,
    Kill,
    Explosion,
    EnemyShot,
    EnemyDeath,
    Hurt,
    UiMove,
    UiAccept,
    UiDeny,
    Buy,
    Build,
    Mine,
    OreGet,
    Horn,
    /// Won (or morning): brass, opening out.
    Dawn,
    /// Lost: brass, going down.
    Dusk,
    Alarm,
    /// A step on grass or earth.
    Step,
    /// Heavy landing after a jump or fall.
    Land,
    /// Weapon swap.
    Swap,
    /// A distant machine call in the dark.
    Growl,
    /// Headshot kill: a bright metallic ding.
    Headshot,
    /// Killstreak earned: a rising fanfare.
    Streak,
    /// Medal popup (double kill, revenge...): a short chime.
    Medal,
    /// A jet screaming overhead (airstrike).
    Jet,
    /// Low health.
    Heartbeat,
    /// Recon drone / UAV online.
    Radar,
    // Movement.
    /// Crouched or careful steps.
    StepSoft,
    /// What a sprint adds to a step: weight, and kit bouncing.
    StepHeavy,
    /// Steps on boards.
    StepWood,
    /// Steps on roads, paving and concrete.
    StepStone,
    /// Steps on plate and grating.
    StepMetal,
    /// Wading.
    StepWater,
    /// Crawling while prone.
    Crawl,
    Jump,
    /// Gear and cloth rustle (aiming, changing stance).
    Cloth,
    /// Pushing through a bush: loud enough to give you away.
    Rustle,
    // Weapon handling.
    MagOut,
    MagIn,
    /// Bolt / charging handle racked.
    Bolt,
    /// A spent casing tinkling on the ground.
    Shell,
    // Bullets arriving.
    /// A round passing close by.
    Whizz,
    ImpactDirt,
    ImpactConcrete,
    ImpactWood,
    /// A round hitting a robot.
    ImpactMetal,
    Ricochet,
    // Gear.
    PinPull,
    Throw,
    SmokeHiss,
    /// Ears ringing after a flashbang.
    FlashRing,
    Shatter,
    /// Metal tearing as a limb comes off.
    LimbOff,
    /// Parts clattering down.
    Debris,
    Thunder,
    DoorOpen,
    DoorBreak,
    /// Loops.
    Surf,
    NightDrone,
    Rain,
    /// The same rain from under a roof.
    RainRoof,
    Wind,
    /// The quiet of a room.
    RoomTone,
    /// The menu's music.
    Theme,
    /// A rocket's motor (loop).
    RocketFly,
    /// A killstreak drone's rotors (loop).
    DroneBuzz,
    /// A bird somewhere (one-shot).
    Birds,
    // Combat feedback (client-side juice).
    /// A crisp metallic tick for each hit you land.
    HitTick,
    /// A heavy thunk and a bright chime: you got the kill.
    KillConfirm,
    /// The low, rolling body of a big explosion.
    Rumble,
    /// The sharp crack and crackle of an explosion close by.
    Crack,
    /// Kill confirm for a headshot: the thunk, then a high ringing ping.
    KillHeadshot,
    /// A grenade or canister skipping off the ground.
    Clink,
    /// A robot's systems winding down as it dies.
    PowerDown,
    /// A heavy metal body hitting the ground.
    BodyFall,
    /// A quiet crackle from heat on a player.
    BurnSizzle,
    /// A cartridge seats under the loading gate.
    ShellInsert,
    // Horde.
    /// A spitter hawking up acid, and the glob bursting.
    Spit,
    /// A shrieker's scream: a torn, warbling siren.
    Shriek,
    /// A leaper coiling to pounce: a hiss of hydraulics.
    Pounce,
    /// Far off in the dark: a husk's long, broken moan.
    Moan,
    /// Old metal creaking in the wind.
    Creak,
    /// Something heavy dropped somewhere out of sight.
    Clang,
    /// Seeing stars: a twitter of little chirps, round and round.
    Dizzy,
    /// A dead husk's TV screen going off: a falling whine and a pop.
    ScreenOff,
    /// Metal dragged along the floor: a crawler hauling itself, a limper's foot.
    Scrape,
    /// A husk's idle voice: a wet, clicking mechanical burble.
    HuskGrowl,
    /// A husk's bark as it swings.
    HuskScream,
    /// A husk's dying cry: a voice box winding down.
    HuskDeath,
    // Vehicles.
    /// A tank or field gun going off.
    CannonShot,
    /// The next shell rammed home and the breech shut.
    Breech,
    /// A heavy hatch or car door.
    Hatch,
    /// A seeker looking, one that has found something, and what a pilot hears of it.
    SeekerTick,
    SeekerLock,
    LockWarning,
    Flares,
    /// Engines (loops, three takes: ticking over, working, flat out): a car's four cylinders, a
    /// carrier's diesel, a tank's. See [`engines`].
    EngineLight,
    EngineDiesel,
    EngineTank,
    /// Track links slapping down one after another (loop).
    Tracks,
    /// Rotors (loops): a small one buzzing round, a big one beating the air; and a jet's roar.
    RotorLight,
    RotorHeavy,
    JetEngine,
    /// A parachute snapping open.
    ChuteOpen,
    /// An engine turned over until it catches: a car's, a big diesel's.
    StartLight,
    StartHeavy,
}

/// Where a sound is heard, which changes how it sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Space {
    /// Outdoors, nearby.
    Open,
    /// Between houses.
    Street,
    /// Indoors.
    Room,
    /// Across the street or behind a wall: the edge is gone and the echo has caught up.
    Mid,
    /// Far away: dull, softer, with a long rolling tail.
    Far,
}

impl Space {
    /// What to make do with when a sound is not made for this place.
    pub fn next_best(self) -> Option<Self> {
        match self {
            Space::Open => None,
            Space::Far => Some(Space::Mid),
            _ => Some(Space::Open),
        }
    }
}

/// A finished sound.
pub struct Clip {
    pub samples: Vec<f32>,
    pub rate: u32,
    /// 2: left and right in turn.
    pub channels: u16,
}

impl Clip {
    /// 16-bit WAV file bytes.
    pub fn wav(&self) -> Vec<u8> {
        pcm_wav(&self.samples, self.rate, self.channels)
    }
}

impl Sfx {
    pub fn looping(self) -> bool {
        matches!(self, Sfx::Surf | Sfx::NightDrone | Sfx::Rain | Sfx::RainRoof | Sfx::Wind | Sfx::RoomTone | Sfx::Theme | Sfx::RocketFly | Sfx::DroneBuzz | Sfx::EngineLight | Sfx::EngineDiesel | Sfx::EngineTank | Sfx::Tracks | Sfx::RotorLight | Sfx::RotorHeavy | Sfx::JetEngine)
    }

    /// A tune or a tone: always at its own pitch and level.
    pub fn musical(self) -> bool {
        matches!(self, Sfx::UiMove | Sfx::UiAccept | Sfx::UiDeny | Sfx::Buy | Sfx::Dawn | Sfx::Dusk | Sfx::Horn | Sfx::Kill | Sfx::KillConfirm | Sfx::KillHeadshot | Sfx::Streak | Sfx::Medal | Sfx::Headshot | Sfx::Radar | Sfx::SeekerTick | Sfx::SeekerLock | Sfx::LockWarning | Sfx::FlashRing | Sfx::Alarm | Sfx::HitTick | Sfx::Hit | Sfx::OreGet)
    }

    /// Feet, whatever is under them.
    pub fn footfall(self) -> bool {
        matches!(self, Sfx::Step | Sfx::StepSoft | Sfx::StepHeavy | Sfx::StepWood | Sfx::StepStone | Sfx::StepMetal | Sfx::StepWater | Sfx::Crawl | Sfx::Land | Sfx::Jump)
    }

    /// Guns and bombs: what drowns out everything else.
    pub fn loud(self) -> bool {
        matches!(self, Sfx::Shot(_) | Sfx::Tail(_) | Sfx::EnemyShot | Sfx::CannonShot | Sfx::Explosion | Sfx::Rumble | Sfx::Crack | Sfx::Jet | Sfx::Thunder)
    }

    /// Every sound effect, what is needed first at the front.
    pub fn all() -> Vec<Sfx> {
        let mut all = vec![Sfx::UiMove, Sfx::UiAccept, Sfx::UiDeny, Sfx::Theme];
        all.extend(Voice::ALL.iter().copied().map(Sfx::Shot));
        all.extend((0..4).map(Sfx::Tail));
        all.extend([
            Sfx::Reload,
            Sfx::DryFire,
            Sfx::Hit,
            Sfx::Kill,
            Sfx::Explosion,
            Sfx::EnemyShot,
            Sfx::EnemyDeath,
            Sfx::Hurt,
            Sfx::Buy,
            Sfx::Build,
            Sfx::Mine,
            Sfx::OreGet,
            Sfx::Horn,
            Sfx::Dawn,
            Sfx::Dusk,
            Sfx::Alarm,
            Sfx::Step,
            Sfx::Land,
            Sfx::Swap,
            Sfx::Growl,
            Sfx::Headshot,
            Sfx::Streak,
            Sfx::Medal,
            Sfx::Jet,
            Sfx::Heartbeat,
            Sfx::Radar,
            Sfx::StepSoft,
            Sfx::StepHeavy,
            Sfx::StepWood,
            Sfx::StepStone,
            Sfx::StepMetal,
            Sfx::StepWater,
            Sfx::Crawl,
            Sfx::Jump,
            Sfx::Cloth,
            Sfx::Rustle,
            Sfx::MagOut,
            Sfx::MagIn,
            Sfx::Bolt,
            Sfx::Shell,
            Sfx::Whizz,
            Sfx::ImpactDirt,
            Sfx::ImpactConcrete,
            Sfx::ImpactWood,
            Sfx::ImpactMetal,
            Sfx::Ricochet,
            Sfx::PinPull,
            Sfx::Throw,
            Sfx::SmokeHiss,
            Sfx::FlashRing,
            Sfx::Shatter,
            Sfx::LimbOff,
            Sfx::Debris,
            Sfx::Thunder,
            Sfx::DoorOpen,
            Sfx::DoorBreak,
            Sfx::Surf,
            Sfx::NightDrone,
            Sfx::Rain,
            Sfx::RainRoof,
            Sfx::Wind,
            Sfx::RoomTone,
            Sfx::RocketFly,
            Sfx::DroneBuzz,
            Sfx::Birds,
            Sfx::HitTick,
            Sfx::KillConfirm,
            Sfx::Rumble,
            Sfx::Crack,
            Sfx::KillHeadshot,
            Sfx::Clink,
            Sfx::PowerDown,
            Sfx::BodyFall,
            Sfx::BurnSizzle,
            Sfx::ShellInsert,
            Sfx::Spit,
            Sfx::Shriek,
            Sfx::Pounce,
            Sfx::Moan,
            Sfx::Creak,
            Sfx::Clang,
            Sfx::Dizzy,
            Sfx::ScreenOff,
            Sfx::Scrape,
            Sfx::HuskGrowl,
            Sfx::HuskScream,
            Sfx::HuskDeath,
            Sfx::CannonShot,
            Sfx::Breech,
            Sfx::Hatch,
            Sfx::SeekerTick,
            Sfx::SeekerLock,
            Sfx::LockWarning,
            Sfx::Flares,
            Sfx::EngineLight,
            Sfx::EngineDiesel,
            Sfx::EngineTank,
            Sfx::Tracks,
            Sfx::RotorLight,
            Sfx::RotorHeavy,
            Sfx::JetEngine,
            Sfx::ChuteOpen,
            Sfx::StartLight,
            Sfx::StartHeavy,
        ]);
        all.extend(Voice::ALL.iter().copied().filter(|voice| voice.powder()).map(Sfx::ShotQuiet));
        all
    }

    /// How many differently seeded takes to render, so repeats never sound identical.
    pub fn variants(self) -> u32 {
        match self {
            Sfx::Step | Sfx::StepWood | Sfx::StepStone => 8,
            Sfx::StepMetal | Sfx::StepHeavy | Sfx::StepSoft | Sfx::StepWater => 6,
            Sfx::Shot(_) => 4,
            Sfx::Birds => 5,
            Sfx::ShotQuiet(_) | Sfx::Crawl | Sfx::ImpactDirt | Sfx::ImpactConcrete | Sfx::ImpactWood | Sfx::Shell | Sfx::Cloth => 4,
            Sfx::ImpactMetal | Sfx::Whizz | Sfx::Ricochet => 4,
            Sfx::Tail(_) | Sfx::Rumble | Sfx::Crack | Sfx::CannonShot | Sfx::Hatch | Sfx::HitTick | Sfx::LimbOff | Sfx::Rustle | Sfx::Land | Sfx::Jump | Sfx::Swap | Sfx::ShellInsert => 2,
            Sfx::Explosion | Sfx::Debris | Sfx::Thunder | Sfx::BodyFall => 3,
            Sfx::EngineLight | Sfx::EngineDiesel | Sfx::EngineTank => 3,
            Sfx::Clink | Sfx::Hurt | Sfx::BurnSizzle => 3,
            Sfx::Moan | Sfx::Creak | Sfx::Clang => 3,
            Sfx::Spit | Sfx::Shriek | Sfx::Dizzy | Sfx::Pounce | Sfx::Growl => 2,
            Sfx::Scrape | Sfx::HuskGrowl | Sfx::HuskScream | Sfx::HuskDeath => 3,
            _ => 1,
        }
    }

    /// And how many of them in `space`: further off they are harder to tell apart, and longer.
    pub fn takes(self, space: Space) -> u32 {
        match space {
            Space::Mid | Space::Far => self.variants().min(2),
            Space::Room if self.footfall() => self.variants().min(5),
            Space::Room => self.variants().min(3),
            _ => self.variants(),
        }
    }

    /// The places it is made for: where it is heard changes how it sounds.
    pub fn spaces(self) -> &'static [Space] {
        match self {
            Sfx::Tail(_) => &[Space::Open, Space::Street, Space::Room],
            // (What the street gives back of these is a sound of its own.)
            Sfx::Shot(_) | Sfx::CannonShot | Sfx::Explosion => &[Space::Open, Space::Mid, Space::Far],
            Sfx::Rumble | Sfx::Crack | Sfx::Thunder | Sfx::Jet => &[Space::Open, Space::Far],
            Sfx::Moan | Sfx::Clang | Sfx::Creak | Sfx::Growl | Sfx::Shriek | Sfx::HuskGrowl | Sfx::HuskScream | Sfx::HuskDeath | Sfx::EnemyShot | Sfx::DoorBreak | Sfx::Shatter | Sfx::Birds => &[Space::Open, Space::Room, Space::Mid],
            Sfx::Step | Sfx::StepWood | Sfx::StepStone | Sfx::StepMetal | Sfx::StepHeavy | Sfx::DoorOpen | Sfx::BodyFall | Sfx::Debris | Sfx::ImpactConcrete | Sfx::ImpactMetal | Sfx::Clink | Sfx::Hatch | Sfx::LimbOff => &[Space::Open, Space::Room],
            _ => &[Space::Open],
        }
    }

    /// How far it carries: metres to where it is down to about half. Feet stay close, guns are heard
    /// across the valley.
    pub fn carry(self) -> f32 {
        match self {
            Sfx::Shot(voice) => [26.0, 34.0, 44.0][usize::from(voice.answer())],
            Sfx::Tail(_) => 30.0,
            Sfx::CannonShot | Sfx::Explosion | Sfx::Rumble => 75.0,
            Sfx::Thunder | Sfx::Jet => 120.0,
            Sfx::Crack | Sfx::EnemyShot | Sfx::Alarm | Sfx::Horn => 26.0,
            Sfx::Moan | Sfx::Clang | Sfx::Creak | Sfx::Growl | Sfx::Shriek | Sfx::Birds => 22.0,
            _ => 12.0,
        }
    }

    /// How loud it is made ([`loudness`], dB). This is the mix: everything else only turns it
    /// down.
    pub fn level(self) -> f32 {
        match self {
            Sfx::Shot(voice) => voice.level(),
            Sfx::ShotQuiet(voice) => [-23.0, -22.0, -20.0][usize::from(voice.answer())],
            Sfx::Tail(size) => [-22.0, -19.0, -16.0, -14.0][usize::from(size.min(3))],
            Sfx::CannonShot | Sfx::Explosion => -7.0,
            Sfx::Rumble => -12.0,
            Sfx::Crack => -11.0,
            Sfx::Thunder => -13.0,
            Sfx::Jet => -12.0,
            Sfx::EnemyShot => -19.0,
            // Feet.
            Sfx::Step => -25.0,
            Sfx::StepStone => -24.0,
            Sfx::StepWood => -23.0,
            Sfx::StepMetal | Sfx::StepWater => -23.0,
            Sfx::StepSoft => -31.0,
            Sfx::StepHeavy => -25.0,
            Sfx::Crawl => -28.0,
            Sfx::Land => -18.0,
            Sfx::Jump | Sfx::Cloth => -29.0,
            Sfx::Rustle => -19.0,
            // Hands.
            Sfx::MagOut | Sfx::MagIn | Sfx::Bolt | Sfx::ShellInsert => -20.0,
            Sfx::Reload | Sfx::Swap | Sfx::PinPull => -24.0,
            Sfx::DryFire | Sfx::Throw => -26.0,
            Sfx::Shell => -32.0,
            // Bullets.
            Sfx::Whizz => -15.0,
            Sfx::Ricochet | Sfx::ImpactMetal => -19.0,
            Sfx::ImpactConcrete | Sfx::ImpactWood | Sfx::ImpactDirt => -21.0,
            Sfx::Hurt => -14.0,
            Sfx::BurnSizzle => -21.0,
            // What you are told.
            Sfx::HitTick => -17.0,
            Sfx::Hit => -26.0,
            Sfx::Kill => -19.0,
            Sfx::KillConfirm | Sfx::KillHeadshot => -12.5,
            Sfx::Headshot => -18.0,
            Sfx::Medal => -20.0,
            Sfx::Streak | Sfx::Dawn | Sfx::Dusk => -15.0,
            Sfx::Horn => -16.0,
            Sfx::Alarm => -19.0,
            Sfx::Radar => -22.0,
            Sfx::UiMove => -30.0,
            Sfx::UiAccept => -24.0,
            Sfx::UiDeny | Sfx::Buy | Sfx::OreGet => -22.0,
            Sfx::SeekerTick | Sfx::SeekerLock | Sfx::LockWarning => -18.0,
            Sfx::FlashRing => -21.0,
            Sfx::Heartbeat => -21.0,
            Sfx::Dizzy => -27.0,
            // Husks.
            Sfx::HuskGrowl => -20.0,
            Sfx::HuskScream | Sfx::HuskDeath => -16.0,
            Sfx::Shriek => -13.0,
            Sfx::Growl => -17.0,
            Sfx::Moan | Sfx::Creak | Sfx::Clang => -20.0,
            Sfx::Pounce | Sfx::Spit => -19.0,
            Sfx::EnemyDeath => -17.0,
            Sfx::Scrape => -25.0,
            Sfx::ScreenOff => -26.0,
            Sfx::BodyFall => -15.0,
            Sfx::PowerDown => -18.0,
            Sfx::LimbOff => -16.0,
            // Things.
            Sfx::Debris => -22.0,
            Sfx::Clink => -18.0,
            Sfx::Shatter | Sfx::DoorBreak => -14.0,
            Sfx::DoorOpen => -25.0,
            Sfx::Hatch | Sfx::Breech => -15.0,
            Sfx::Build | Sfx::Flares | Sfx::ChuteOpen => -14.0,
            Sfx::Mine => -24.0,
            Sfx::SmokeHiss => -20.0,
            Sfx::Birds => -24.0,
            // Loops.
            Sfx::Surf | Sfx::Wind | Sfx::Rain | Sfx::RainRoof => -17.0,
            Sfx::NightDrone => -26.0,
            Sfx::RoomTone => -30.0,
            Sfx::Theme => -20.0,
            Sfx::RocketFly => -11.0,
            Sfx::DroneBuzz => -16.0,
            // (Made at their level.)
            Sfx::EngineLight | Sfx::EngineDiesel | Sfx::EngineTank | Sfx::Tracks | Sfx::RotorLight | Sfx::RotorHeavy | Sfx::JetEngine | Sfx::StartLight | Sfx::StartHeavy => 0.0,
        }
    }
}

/// One take of a sound in a given place.
pub fn render_in(sfx: Sfx, take: u32, space: Space) -> Clip {
    if let Some(samples) = engine(sfx, take) {
        return Clip { samples, rate: engines::SAMPLE_RATE, channels: 1 };
    }
    let level = sfx.level();
    let round = match sfx {
        Sfx::Theme => Some((signals::theme(), 2)),
        Sfx::Surf => Some((places::surf(), 2)),
        Sfx::NightDrone => Some((places::night(), 2)),
        Sfx::Rain => Some((places::rain(), 2)),
        Sfx::RainRoof => Some((places::roof(), 2)),
        Sfx::Wind => Some((places::wind(), 2)),
        Sfx::RoomTone => Some((places::indoors(), 2)),
        Sfx::RocketFly => Some((places::rocket(), 1)),
        Sfx::DroneBuzz => Some((places::drone(), 1)),
        _ => None,
    };
    if let Some((mut samples, channels)) = round {
        settle(&mut samples, SAMPLE_RATE, usize::from(channels), level);
        // (The rain and the rocket have a top worth keeping; the rest is low.)
        let keep = matches!(sfx, Sfx::Rain | Sfx::RocketFly | Sfx::DroneBuzz | Sfx::Surf);
        return if keep { Clip { samples, rate: SAMPLE_RATE, channels } } else { thin(samples, 2, usize::from(channels), true) };
    }
    let seed = sfx_seed(sfx) ^ u64::from(take + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let spread = if sfx.musical() { 0.0 } else { (take as f32 - (sfx.variants() - 1) as f32 * 0.5) * 0.03 };
    let mut t = Tape::new(seed, 1.0 + spread);
    record(&mut t, sfx, take);
    let dry = t.s;
    // What is dull anyway needs only a half or a quarter of the samples.
    let by = match space {
        _ if matches!(sfx, Sfx::Horn | Sfx::Dawn | Sfx::Dusk | Sfx::Streak) => 2,
        _ if matches!(sfx, Sfx::Tail(_)) => if space == Space::Room { 1 } else { 2 },
        Space::Mid => 2,
        Space::Far => 4,
        _ => 1,
    };
    let Clip { samples: dry, rate, .. } = thin(dry, by, 1, false);
    let through = |place: &Place, straight: f32, cut: f32, back: f32| {
        let mut dull = [kit::low(cut * by as f32), kit::low(cut * by as f32)];
        let mut out: Vec<f32> = dry.iter().map(|x| dull.iter_mut().fold(*x, |x, f| f.run(x)) * straight).collect();
        kit::mix(&mut out, &place.answer(&dry, seed ^ 0xc3, by), 0, back);
        out
    };
    let (mut samples, channels, off) = match (sfx, space) {
        (Sfx::Tail(_), space) => {
            let place = match space {
                Space::Room => &kit::ROOM,
                Space::Street => &kit::STREET,
                _ => &FIELD,
            };
            let (l, r) = (place.answer(&dry, seed ^ 0xa1, by), place.answer(&dry, seed ^ 0xb2, by));
            (l.into_iter().zip(r).flat_map(|(l, r)| [l, r]).collect(), 2, 0.0)
        }
        // The band plays in a hall.
        (Sfx::Horn | Sfx::Dawn | Sfx::Dusk | Sfx::Streak, _) => {
            let hear = |seed: u64| {
                let mut out = dry.clone();
                kit::mix(&mut out, &kit::HALL.answer(&dry, seed, by), 0, 0.4);
                out
            };
            (hear(seed ^ 0xa1).into_iter().zip(hear(seed ^ 0xb2)).flat_map(|(l, r)| [l, r]).collect(), 2, 0.0)
        }
        (_, Space::Room) => (through(&kit::ROOM, 1.0, 16_000.0, 0.8), 1, 0.0),
        (_, Space::Mid) => (through(&FIELD, 1.0, 2600.0, 0.55), 1, -1.0),
        (_, Space::Far) => (through(&kit::DISTANCE, 0.5, 620.0, 1.0), 1, -3.0),
        _ => (dry, 1, 0.0),
    };
    settle(&mut samples, rate, channels, level + off);
    trim(&mut samples, channels);
    Clip { samples, rate, channels: channels as u16 }
}

/// What an engine makes, at its own rate.
fn engine(sfx: Sfx, take: u32) -> Option<Vec<f32>> {
    Some(match sfx {
        Sfx::EngineLight | Sfx::EngineDiesel | Sfx::EngineTank => engines::engine(sfx, take),
        Sfx::Tracks => engines::tracks(),
        Sfx::StartLight => engines::start(Sfx::EngineLight),
        Sfx::StartHeavy => engines::start(Sfx::EngineTank),
        Sfx::RotorLight | Sfx::RotorHeavy => engines::rotor(sfx == Sfx::RotorHeavy),
        Sfx::JetEngine => engines::jet(),
        _ => return None,
    })
}

/// Makes the plain sound.
fn record(t: &mut Tape, sfx: Sfx, take: u32) {
    match sfx {
        Sfx::Shot(voice) => guns::shot(t, voice, false),
        Sfx::ShotQuiet(voice) => guns::shot(t, voice, true),
        Sfx::Tail(size) => guns::report(t, size),
        Sfx::CannonShot => guns::cannon(t),
        Sfx::Explosion => guns::explosion(t),
        Sfx::Rumble => guns::rumble(t),
        Sfx::Crack => guns::crack(t),
        Sfx::Debris => guns::debris(t),
        Sfx::Thunder => guns::thunder(t),
        Sfx::Jet => guns::flyby(t),
        Sfx::Flares => guns::flares(t),
        Sfx::Step => foley::step(t, Floor::Earth, take),
        Sfx::StepStone => foley::step(t, Floor::Stone, take),
        Sfx::StepWood => foley::step(t, Floor::Wood, take),
        Sfx::StepMetal => foley::step(t, Floor::Metal, take),
        Sfx::StepWater => foley::step(t, Floor::Water, take),
        Sfx::StepSoft => foley::step_soft(t),
        Sfx::StepHeavy => foley::kit_bounce(t),
        Sfx::Crawl => foley::crawl(t),
        Sfx::Land => foley::land(t),
        Sfx::Jump => foley::jump(t),
        Sfx::Cloth => foley::cloth(t),
        Sfx::Rustle => foley::rustle(t),
        Sfx::Throw => foley::throw(t),
        Sfx::MagOut => foley::mag_out(t),
        Sfx::MagIn => foley::mag_in(t),
        Sfx::Bolt => foley::bolt(t),
        Sfx::Reload => foley::reload(t),
        Sfx::ShellInsert => foley::shell_insert(t),
        Sfx::DryFire => foley::dry_fire(t),
        Sfx::Swap => foley::swap(t),
        Sfx::Shell => foley::casing(t),
        Sfx::PinPull => foley::pin(t),
        Sfx::Clink => foley::clink(t),
        Sfx::Whizz => foley::whizz(t),
        Sfx::ImpactDirt => foley::impact_dirt(t),
        Sfx::ImpactWood => foley::impact_wood(t),
        Sfx::ImpactConcrete => foley::impact_stone(t),
        Sfx::ImpactMetal => foley::impact_metal(t, take),
        Sfx::Ricochet => foley::ricochet(t),
        Sfx::Hurt => foley::hurt(t),
        Sfx::BurnSizzle => foley::sizzle(t),
        Sfx::HitTick => foley::hit_tick(t),
        Sfx::Hatch => foley::hatch(t),
        Sfx::Breech => foley::breech(t),
        Sfx::ChuteOpen => foley::chute(t),
        Sfx::DoorOpen => foley::door_open(t),
        Sfx::DoorBreak => foley::door_break(t),
        Sfx::Shatter => foley::shatter(t),
        Sfx::LimbOff => foley::limb_off(t),
        Sfx::BodyFall => foley::body_fall(t),
        Sfx::PowerDown => foley::power_down(t),
        Sfx::ScreenOff => foley::screen_off(t),
        Sfx::SmokeHiss => foley::smoke(t),
        Sfx::Scrape => foley::scrape(t),
        Sfx::Creak => foley::creak(t),
        Sfx::Clang => foley::clang(t),
        Sfx::Build => foley::build(t),
        Sfx::Mine => foley::mine(t),
        Sfx::Heartbeat => foley::heartbeat(t),
        Sfx::EnemyShot => voices::zap(t),
        Sfx::EnemyDeath => voices::yelp(t),
        Sfx::Growl => voices::roar(t, take),
        Sfx::HuskGrowl => voices::growl(t, take),
        Sfx::HuskScream => voices::scream(t, take),
        Sfx::HuskDeath => voices::death(t, take),
        Sfx::Moan => voices::moan(t, take),
        Sfx::Shriek => voices::shriek(t, take),
        Sfx::Spit => voices::spit(t),
        Sfx::Pounce => voices::pounce(t),
        Sfx::UiMove => signals::moved(t),
        Sfx::UiAccept => signals::accept(t),
        Sfx::UiDeny => signals::deny(t),
        Sfx::Buy => signals::buy(t),
        Sfx::Hit => signals::hit(t),
        Sfx::Kill => signals::kill(t),
        Sfx::KillConfirm => signals::kill_confirm(t),
        Sfx::KillHeadshot => signals::kill_headshot(t),
        Sfx::Headshot => signals::headshot(t),
        Sfx::Medal => signals::medal(t),
        Sfx::Streak => signals::streak(t),
        Sfx::Horn => signals::horn(t),
        Sfx::Dawn => signals::dawn(t),
        Sfx::Dusk => signals::dusk(t),
        Sfx::Alarm => signals::alarm(t),
        Sfx::Radar => signals::radar(t),
        Sfx::OreGet => signals::ore(t),
        Sfx::Dizzy => signals::dizzy(t),
        Sfx::FlashRing => signals::ringing(t),
        Sfx::SeekerTick => signals::seeker_tick(t),
        Sfx::SeekerLock => signals::seeker_lock(t),
        Sfx::LockWarning => signals::lock_warning(t),
        Sfx::Birds => places::bird(t, take),
        // Loops and engines: see [`render_in`].
        Sfx::Surf | Sfx::NightDrone | Sfx::Rain | Sfx::RainRoof | Sfx::Wind | Sfx::RoomTone | Sfx::Theme | Sfx::RocketFly | Sfx::DroneBuzz => {}
        Sfx::EngineLight | Sfx::EngineDiesel | Sfx::EngineTank | Sfx::Tracks | Sfx::RotorLight | Sfx::RotorHeavy | Sfx::JetEngine | Sfx::StartLight | Sfx::StartHeavy => {}
    }
}

/// Brings a sound to its level. What would stick out over the top is leaned on, not cut.
fn settle(samples: &mut [f32], rate: u32, channels: usize, level: f32) {
    // (What the leaning takes off is put back once.)
    for _ in 0..2 {
        let gain = 10.0f32.powf((level - loudness(samples, rate, channels)) / 20.0);
        for s in samples.iter_mut() {
            let (x, knee) = (*s * gain, 0.6);
            *s = if x.abs() > knee { x.signum() * (knee + (0.97 - knee) * ((x.abs() - knee) / (0.97 - knee)).tanh()) } else { x };
        }
    }
}

/// Cuts the inaudible end off a sound (keeps a short fade so nothing clicks).
fn trim(out: &mut Vec<f32>, channels: usize) {
    let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let end = out.iter().rposition(|s| s.abs() > peak * 0.003).map_or(0, |i| (i / channels + 1) * channels);
    out.truncate(end);
    let frames = end / channels;
    let fade = (SAMPLE_RATE as usize / 40).min(frames);
    for i in 0..fade {
        let k = 1.0 - i as f32 / fade as f32;
        for c in 0..channels {
            out[(frames - fade + i) * channels + c] *= k;
        }
    }
}

/// Keeps every `by`-th sample of a sound that has nothing up there anyway: a half or a quarter
/// of the memory.
fn thin(samples: Vec<f32>, by: usize, channels: usize, round: bool) -> Clip {
    let rate = SAMPLE_RATE / by as u32;
    if by == 1 {
        return Clip { samples, rate, channels: channels as u16 };
    }
    let cut = rate as f32 * 0.4;
    let mut filters = vec![[kit::low(cut), kit::low(cut)]; channels];
    let mut out = Vec::with_capacity(samples.len() / by + channels);
    if round {
        // (What goes round comes out of its own end.)
        for frame in samples[samples.len().saturating_sub(4096 * channels)..].chunks_exact(channels) {
            for (x, pair) in frame.iter().zip(&mut filters) {
                pair.iter_mut().fold(*x, |x, f| f.run(x));
            }
        }
    }
    for (n, frame) in samples.chunks_exact(channels).enumerate() {
        for (x, pair) in frame.iter().zip(&mut filters) {
            let y = pair.iter_mut().fold(*x, |x, f| f.run(x));
            if n % by == 0 {
                out.push(y);
            }
        }
    }
    Clip { samples: out, rate, channels: channels as u16 }
}

fn sfx_seed(sfx: Sfx) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    sfx.hash(&mut hasher);
    hasher.finish()
}

/// Left and right by turns, as a file that anything can play.
pub fn stereo_wav(samples: &[f32], rate: u32) -> Vec<u8> {
    pcm_wav(samples, rate, 2)
}

fn pcm_wav(samples: &[f32], rate: u32, channels: u16) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
    bytes.extend_from_slice(&(channels * 2).to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_made_at_its_level() {
        let mut off = Vec::new();
        for sfx in Sfx::all() {
            for space in sfx.spaces() {
                let clip = render_in(sfx, sfx.variants() - 1, *space);
                let peak = clip.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                assert!(clip.samples.iter().all(|s| s.is_finite()), "{sfx:?} is not finite");
                let level = loudness(&clip.samples, clip.rate, usize::from(clip.channels));
                let made = sfx.level() - match space { Space::Mid => 1.0, Space::Far => 3.0, _ => 0.0 };
                if clip.samples.is_empty() || peak > 1.0 || (sfx.level() < 0.0 && (level - made).abs() > 3.0) {
                    off.push(format!("{sfx:?} {space:?}: {level:.1} dB for {made:.1}, peak {peak:.2}"));
                }
            }
        }
        assert!(off.is_empty(), "not as mixed:\n{}", off.join("\n"));
    }

    /// Nothing starts or ends with a click, or drags a constant along.
    #[test]
    fn nothing_clicks() {
        for sfx in Sfx::all().into_iter().filter(|s| !s.looping()) {
            let clip = render_in(sfx, 0, Space::Open);
            let end = clip.samples.last().copied().unwrap_or(0.0).abs();
            let mean = clip.samples.iter().sum::<f32>() / clip.samples.len() as f32;
            assert!(end < 0.01 && mean.abs() < 0.02, "{sfx:?} ends at {end}, leans {mean}");
        }
    }

    /// Loops go round without a seam: the step from the end to the start is like any other.
    #[test]
    fn loops_close() {
        for sfx in Sfx::all().into_iter().filter(|s| s.looping()) {
            let clip = render_in(sfx, 0, Space::Open);
            let (n, c) = (clip.samples.len(), usize::from(clip.channels));
            let most = (c..n).map(|i| (clip.samples[i] - clip.samples[i - c]).abs()).fold(0.0f32, f32::max);
            for ear in 0..c {
                let seam = (clip.samples[ear] - clip.samples[n - c + ear]).abs();
                assert!(seam <= most * 1.05 + 0.002, "{sfx:?} jumps {seam} at the seam (at most {most} elsewhere)");
            }
        }
    }

    #[test]
    fn takes_differ_and_guns_differ() {
        assert_ne!(render_in(Sfx::Step, 0, Space::Open).samples, render_in(Sfx::Step, 1, Space::Open).samples);
        assert_ne!(render_in(Sfx::Shot(Voice::Carbine), 0, Space::Open).samples, render_in(Sfx::ShotQuiet(Voice::Carbine), 0, Space::Open).samples);
    }

    #[test]
    fn wav_header_is_valid() {
        let bytes = Clip { samples: vec![0.0, 0.5, -0.5], rate: 22_050, channels: 1 }.wav();
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(bytes.len(), 44 + 6);
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 22_050);
        assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), 6);
    }
}
