//! What is out there. Every one of them was built to do a job, and most are still at it.

use oz_engine::omens::Omen;
use super::stuff::Element;
use serde::{Deserialize, Serialize};

/// What they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Kind {
    Husk, Runner, Crawler, Boiler, Screamer, Warden, Lineman, Hound, Tick, Hauler, Mannequin, Lamphead,
    Strider, Usher, Kite, Rustler, Collector, Choir, Concierge, Foreman, Dummy,
    // New ones go last: a kept world names its errands' marks by number.
    Magpie, Nurse, Postmaster, Doorman, Vendor, Photographer, Plough, Matron, Champion,
    Bellhop, Doll, LittleDoll, PiggyBank, Tuner, Moth, Gasman, Lamplighter, DrumMajor, Angel, Undertaker, Ballerina, Angler, Magician, LostProperty, Janitor,
    Gardener, Fireman, Barber, Cook, Wallflower, Commuter, StiltWalker, Scarecrow, Carousel, Teddy, Owl, Wasp, Conductor, Locomotive, Chandelier,
    Crier, Watchman, Outage, WavingMan,
}

/// How one is put together: which joints it has, and how it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// On two legs.
    Man,
    /// On its arms: there are no legs any more.
    Crawl,
    /// On four.
    Beast,
    /// Small and round, on many.
    Mite,
    /// Three long legs and a head up among the wires.
    Tripod,
    /// In the air.
    Flyer,
}

/// How an attack is made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// A blow at arm's length.
    Swipe,
    /// It throws itself this many metres.
    Lunge(f32),
    /// Shakes everything within so many metres. A shield is no help.
    Slam(f32),
    /// Sends something off: metres a second.
    Shot(f32),
    /// A beam that is warm first and hot after.
    Beam,
    /// Goes up, and itself with it.
    Blast(f32),
    /// Calls the others.
    Scream,
    /// Dives this many metres and takes what is in your pockets.
    Snatch(f32),
    /// Mends the others within so many metres, and stands the fallen up again.
    Mend(f32),
    /// Lets out so many small ones.
    Brood(u8),
    /// Something heavy, high over whatever is in between; it goes off this far round where it lands.
    Lob(f32),
    /// Out it goes, a while after it fell, and whoever stands round it within so many metres with it.
    LastBreath(f32),
    /// A hook on a line this long: whoever it catches is brought here.
    Pull(f32),
    /// Is gone, and stands this far behind you.
    Blink(f32),
    /// So many shots at once, side by side: metres a second.
    Volley(u8, f32),
    /// Drives all the others within so many metres on.
    Rally(f32),
    /// A light so white that whoever looks into it sees nothing for a while.
    Flash(f32),
}

impl How {
    /// It only makes sense from a distance.
    pub fn far_off(self) -> bool {
        matches!(self, How::Shot(_) | How::Beam | How::Lob(_) | How::Volley(..))
    }
    /// It is a blow of the body: what stands between the two of them stops it.
    pub fn by_hand(self) -> bool {
        matches!(self, How::Swipe | How::Lunge(_) | How::Slam(_) | How::Snatch(_) | How::Pull(_))
    }
    /// The mark that says how it comes. What hurts nobody has none.
    pub fn omen(self) -> Option<Omen> {
        Some(match self {
            How::Swipe | How::Lunge(_) | How::Snatch(_) => Omen::Ring,
            How::Pull(_) | How::Flash(_) => Omen::Diamond,
            How::Slam(_) | How::Blast(_) | How::LastBreath(_) => Omen::Triangle,
            How::Shot(_) | How::Beam | How::Lob(_) | How::Volley(..) => Omen::Dart,
            How::Scream | How::Mend(_) | How::Brood(_) | How::Blink(_) | How::Rally(_) => return None,
        })
    }
}

/// What is peculiar about a kind, besides what it can do to you. Every one of these is a thing to find
/// out, and then to use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Habit {
    /// It stands about as something else until somebody is close, and no noise wakes it.
    Poses,
    /// Comes only while nobody looks.
    Shy,
    /// Comes only while somebody does.
    WantsEyes,
    /// Sees nothing further off than an arm, and hears everything twice as far.
    Blind,
    /// Sees whoever is lit from far off, and hardly anybody else.
    LovesLight,
    /// Darkness hides nobody from it.
    SeesInTheDark,
    /// Leaves so many of another kind when it falls.
    Splits(Kind, u8),
    /// Goes up a moment after it fell.
    GoesUp,
    /// The ground burns where it went.
    LeavesFire,
    /// The others within so many metres take less than half of what hits them.
    Shelters(f32),
    /// Grows with everyone that falls near it.
    Mourns,
    /// Is somewhere else when a bullet comes. A blade it does not expect.
    StepsAside,
    /// Gets up once more, unless a blade or a shot in the head ended it.
    GetsUp,
    /// Mends by itself, for as long as nothing burns or eats it.
    GrowsBack,
    /// Faster the less is left of it.
    Rages,
    /// Wants to be away as soon as it sees anybody.
    Runs,
    /// Has so many tokens on it, and more further out.
    Holds(u16),
    /// Would rather be so many metres from you.
    Keeps(f32),
    /// So many of them, always together.
    Pack(u8),
}

/// One thing it can do.
#[derive(Clone, Copy, Debug)]
pub struct Attack {
    pub how: How,
    pub harm: f32,
    /// Seconds you have, and seconds it needs afterwards.
    pub wind: f32,
    pub rest: f32,
    /// From how far it is begun.
    pub from: f32,
    pub element: Element,
}

/// Seconds anybody has at the least between the mark of a blow and the blow.
const WIND_LEAST: f32 = 0.55;

const fn a(how: How, harm: f32, wind: f32, rest: f32, from: f32) -> Attack {
    let wind = if wind < WIND_LEAST { WIND_LEAST } else { wind };
    Attack { how, harm, wind, rest, from, element: Element::None }
}

/// How one of them notices somebody. How far it sees is in its [`Facts`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Senses {
    /// How far to either side of where it looks it sees (degrees): 180 is all the way round.
    pub to_the_side: f32,
    /// Metres within which it notices somebody anywhere round it, by a draught or a smell.
    pub near: f32,
    /// How much further than others a noise reaches it.
    pub ears: f32,
}

const fn s(to_the_side: f32, near: f32, ears: f32) -> Senses { Senses { to_the_side, near, ears } }

/// All there is to know of a kind.
pub struct Facts {
    pub name: &'static str,
    pub about: &'static str,
    pub build: Build,
    pub tall: f32,
    pub wide: f32,
    pub health: f32,
    /// How much it takes to stagger it.
    pub poise: f32,
    /// Share of a hit from the front its plate stops; acid eats this.
    pub plate: f32,
    pub walk: f32,
    pub run: f32,
    pub sees: f32,
    /// How much worse it is than one [`Kind::Husk`]: what the night pays for it, and what it is worth.
    pub threat: f32,
    /// How far out it begins to turn up, in levels.
    pub from_level: u8,
    pub great: bool,
    pub habits: &'static [Habit],
    pub attacks: &'static [Attack],
}

const HUSK: Facts = Facts {
    name: "HUSK", about: "IT WAS SOMEBODY'S BODY ONCE, WAITING FOR SOMEBODY. NOBODY WAS EVER PUT IN.", build: Build::Man, tall: 1.8, wide: 0.36, health: 85.0, poise: 2.4, plate: 0.0, walk: 1.0, run: 2.9, sees: 24.0, threat: 1.0,
    from_level: 1, great: false, habits: &[], attacks: &[a(How::Swipe, 13.0, 0.55, 0.8, 1.7), a(How::Lunge(2.6), 16.0, 0.75, 1.1, 3.6)],
};

static FACTS: [Facts; Kind::MANY] = [
    HUSK,
    Facts { name: "RUNNER", about: "A COURIER. IT STILL HAS SOMETHING FOR YOU.", health: 60.0, poise: 1.4, walk: 1.6, run: 6.4, threat: 1.3, from_level: 2, attacks: &[a(How::Swipe, 11.0, 0.38, 0.5, 1.7), a(How::Lunge(4.5), 15.0, 0.55, 0.9, 5.5)], ..HUSK },
    Facts { name: "CRAWLER", about: "LOOK DOWN.", build: Build::Crawl, tall: 0.7, health: 55.0, walk: 0.8, run: 3.2, threat: 0.8, attacks: &[a(How::Swipe, 12.0, 0.45, 0.7, 1.5), a(How::Lunge(3.0), 18.0, 0.6, 1.2, 3.8)], ..HUSK },
    Facts { name: "BOILER", about: "IT KEPT A WHOLE STREET WARM. THE VALVE WENT YEARS AGO.", tall: 1.95, wide: 0.55, health: 130.0, poise: 4.5, run: 2.3, threat: 1.8, from_level: 3, attacks: &[Attack { element: Element::Fire, ..a(How::Blast(4.2), 48.0, 1.2, 0.1, 2.4) }], ..HUSK },
    Facts { name: "SCREAMER", about: "SHE READ THE NEWS.", health: 65.0, walk: 0.9, run: 3.4, sees: 34.0, threat: 2.0, from_level: 3, attacks: &[a(How::Scream, 0.0, 1.5, 7.0, 26.0), a(How::Swipe, 10.0, 0.5, 0.8, 1.7)], ..HUSK },
    Facts { name: "WARDEN", about: "THE CURFEW IS STILL THE LAW. GO ROUND IT.", tall: 2.05, wide: 0.46, health: 210.0, poise: 7.0, plate: 0.65, walk: 1.2, run: 3.1, threat: 3.2, from_level: 4, attacks: &[Attack { element: Element::Shock, ..a(How::Swipe, 24.0, 0.7, 0.9, 2.3) }, a(How::Slam(3.4), 28.0, 1.0, 1.3, 2.8)], ..HUSK },
    Facts { name: "LINEMAN", about: "HE KEEPS THE LINES UP. YOU ARE STANDING ON ONE.", tall: 2.1, health: 95.0, walk: 1.2, run: 3.2, sees: 34.0, threat: 2.2, from_level: 3, attacks: &[Attack { element: Element::Shock, ..a(How::Shot(17.0), 17.0, 0.9, 1.6, 22.0) }, a(How::Swipe, 14.0, 0.5, 0.8, 1.8)], ..HUSK },
    Facts { name: "HOUND", about: "GOOD BOY.", build: Build::Beast, tall: 0.95, wide: 0.42, health: 62.0, poise: 1.6, walk: 2.0, run: 7.4, sees: 30.0, threat: 1.5, from_level: 2, habits: &[Habit::Pack(2)], attacks: &[a(How::Lunge(5.0), 15.0, 0.42, 0.7, 5.8), a(How::Swipe, 11.0, 0.35, 0.55, 1.7)], ..HUSK },
    Facts { name: "TICK", about: "THEY CLEANED THE WINDOWS.", build: Build::Mite, tall: 0.4, wide: 0.24, health: 16.0, poise: 0.4, walk: 2.2, run: 5.2, threat: 0.35, habits: &[Habit::Pack(4)], attacks: &[a(How::Lunge(2.4), 6.0, 0.32, 0.6, 2.8)], ..HUSK },
    Facts { name: "HAULER", about: "FOUR HUNDRED BOXES A SHIFT. IT HAS RUN OUT OF BOXES.", tall: 2.7, wide: 0.8, health: 520.0, poise: 16.0, plate: 0.25, walk: 1.3, run: 4.4, threat: 6.0, from_level: 5, attacks: &[a(How::Lunge(9.0), 44.0, 0.95, 1.7, 11.0), a(How::Slam(4.4), 38.0, 0.95, 1.2, 3.2), a(How::Swipe, 30.0, 0.65, 0.8, 2.7)], ..HUSK },
    Facts { name: "MANNEQUIN", about: "IT DOES NOT MOVE. NOT WHILE YOU LOOK.", health: 110.0, poise: 3.0, walk: 0.0, run: 8.5, sees: 40.0, threat: 2.4, from_level: 4, habits: &[Habit::Shy, Habit::Poses], attacks: &[a(How::Swipe, 26.0, 0.30, 1.1, 1.5)], ..HUSK },
    Facts { name: "LAMPHEAD", about: "A STREET LAMP, WHERE NO LAMP WAS YESTERDAY.", tall: 3.7, wide: 0.42, health: 230.0, poise: 8.0, walk: 0.0, run: 3.8, sees: 11.0, threat: 4.0, from_level: 6, habits: &[Habit::Poses], attacks: &[a(How::Swipe, 34.0, 0.7, 0.9, 3.4), a(How::Slam(4.0), 30.0, 1.0, 1.2, 3.6)], ..HUSK },
    Facts { name: "STRIDER", about: "THREE LEGS, ONE LIGHT, NO HURRY. IT COUNTED THE CROWDS.", build: Build::Tripod, tall: 7.4, wide: 1.5, health: 1500.0, poise: 40.0, plate: 0.35, walk: 1.8, run: 3.6, sees: 60.0, threat: 14.0, from_level: 5, great: true, habits: &[], attacks: &[Attack { element: Element::Fire, ..a(How::Beam, 34.0, 1.5, 2.0, 32.0) }, a(How::Slam(5.5), 46.0, 1.2, 1.3, 6.0)] },
    Facts { name: "USHER", about: "IT WILL SEE YOU TO THE DOOR.", tall: 1.9, health: 120.0, poise: 3.2, walk: 1.4, run: 5.0, threat: 2.2, from_level: 2, attacks: &[a(How::Swipe, 15.0, 0.42, 0.32, 1.9), a(How::Swipe, 15.0, 0.30, 0.32, 1.9), a(How::Lunge(4.0), 22.0, 0.55, 1.0, 4.8)], ..HUSK },
    Facts { name: "KITE", about: "IT TOOK PICTURES AT WEDDINGS.", build: Build::Flyer, tall: 0.5, wide: 0.4, health: 48.0, poise: 1.0, walk: 2.4, run: 5.6, sees: 38.0, threat: 1.6, from_level: 3, habits: &[Habit::Pack(2), Habit::Keeps(8.0)], attacks: &[a(How::Shot(22.0), 10.0, 0.6, 1.1, 20.0)], ..HUSK },
    Facts { name: "RUSTLER", about: "HAS A NAME, AND A GUN, AND WANTS YOURS.", health: 100.0, poise: 2.4, walk: 1.6, run: 4.8, sees: 42.0, threat: 2.0, habits: &[Habit::Keeps(11.0)], attacks: &[a(How::Shot(70.0), 9.0, 0.5, 0.35, 30.0), a(How::Shot(70.0), 9.0, 0.16, 0.9, 30.0), a(How::Swipe, 14.0, 0.45, 0.7, 1.8)], ..HUSK },
    Facts { name: "COLLECTOR", about: "IT GATHERS WHAT IS LEFT OF PEOPLE. IT HAS NOTICED YOU HAVE SOME.", tall: 3.2, wide: 0.6, health: 900.0, poise: 22.0, walk: 1.6, run: 5.4, sees: 50.0, threat: 10.0, from_level: 9, great: true, attacks: &[a(How::Lunge(8.0), 46.0, 0.75, 1.0, 9.5), a(How::Swipe, 34.0, 0.5, 0.5, 3.2), a(How::Slam(5.0), 40.0, 1.0, 1.2, 4.0)], ..HUSK },
    Facts { name: "CHOIR", about: "SEVEN VOICES. ONE OF THEM IS YOURS.", build: Build::Flyer, tall: 2.6, wide: 0.9, health: 640.0, poise: 14.0, plate: 0.0, walk: 1.4, run: 3.0, sees: 44.0, threat: 9.0, from_level: 11, great: true, habits: &[Habit::Keeps(8.0)], attacks: &[Attack { element: Element::Frost, ..a(How::Shot(13.0), 26.0, 0.8, 0.7, 26.0) }, a(How::Scream, 0.0, 1.8, 6.0, 26.0)] },
    Facts { name: "THE CONCIERGE", about: "YOU DO NOT HAVE A RESERVATION.", tall: 2.6, wide: 0.6, health: 1250.0, poise: 24.0, plate: 0.2, walk: 1.6, run: 5.2, sees: 60.0, threat: 12.0, great: true, attacks: &[a(How::Swipe, 26.0, 0.5, 0.3, 2.8), a(How::Lunge(8.0), 38.0, 0.7, 0.9, 9.5), a(How::Slam(5.0), 40.0, 1.05, 1.0, 4.2), a(How::Shot(24.0), 20.0, 0.6, 0.6, 24.0)], ..HUSK },
    Facts { name: "THE FOREMAN", about: "NOBODY EVER TOLD IT THE JOB WAS FINISHED.", tall: 3.3, wide: 0.95, health: 1700.0, poise: 34.0, plate: 0.35, walk: 1.5, run: 4.8, sees: 60.0, threat: 14.0, great: true, attacks: &[Attack { element: Element::Fire, ..a(How::Slam(6.0), 48.0, 1.05, 1.0, 4.6) }, a(How::Lunge(10.0), 46.0, 0.85, 1.3, 12.0), a(How::Swipe, 34.0, 0.6, 0.5, 3.2), Attack { element: Element::Fire, ..a(How::Shot(18.0), 28.0, 0.8, 0.8, 26.0) }], ..HUSK },
    Facts { name: "PRACTICE DUMMY", about: "IT HOLDS NOTHING AGAINST YOU.", health: 1.0e9, poise: 1.0e9, walk: 0.0, run: 0.0, sees: 0.0, threat: 0.0, attacks: &[], ..HUSK },
    Facts { name: "MAGPIE", about: "IT LIKES THINGS THAT SHINE. YOUR TOKENS SHINE. SHOOT IT DOWN AND THEY ARE YOURS AGAIN.", build: Build::Flyer, tall: 0.6, wide: 0.42, health: 58.0, poise: 1.0, walk: 2.6, run: 6.6, sees: 34.0, threat: 1.6, from_level: 2, habits: &[Habit::Holds(10), Habit::Keeps(3.0)], attacks: &[a(How::Snatch(6.0), 5.0, 0.6, 0.8, 6.5)], ..HUSK },
    Facts { name: "NURSE", about: "SHE MENDS THEM. SHE EVEN STANDS THEM UP AGAIN. SEE TO HER FIRST.", tall: 1.75, wide: 0.34, health: 92.0, poise: 1.8, walk: 1.2, run: 3.9, sees: 30.0, threat: 2.6, from_level: 3, habits: &[Habit::Keeps(15.0)], attacks: &[a(How::Mend(15.0), 0.0, 1.5, 2.6, 26.0), a(How::Swipe, 11.0, 0.5, 0.8, 1.7)], ..HUSK },
    Facts { name: "POSTMASTER", about: "EVERY PARCEL ARRIVES. STEP OUT OF THE RING BEFORE IT DOES.", tall: 1.95, wide: 0.42, health: 120.0, poise: 3.4, walk: 1.0, run: 2.8, sees: 44.0, threat: 2.8, from_level: 4, habits: &[Habit::Keeps(15.0)], attacks: &[Attack { element: Element::Fire, ..a(How::Lob(3.2), 34.0, 0.9, 2.0, 38.0) }, a(How::Swipe, 16.0, 0.6, 0.8, 1.8)], ..HUSK },
    Facts { name: "DOORMAN", about: "HE STILL HAS THE DOOR. NOTHING GETS THROUGH IT, SO GO ROUND.", tall: 2.0, wide: 0.44, health: 150.0, poise: 4.5, plate: 0.93, walk: 1.0, run: 3.0, threat: 2.8, from_level: 3, attacks: &[a(How::Swipe, 20.0, 0.75, 1.1, 2.0), a(How::Lunge(5.0), 26.0, 0.8, 1.5, 5.8)], ..HUSK },
    Facts { name: "OUT OF ORDER", about: "IT IS NOT A VENDING MACHINE. IT PAYS LIKE ONE.", tall: 2.1, wide: 0.56, health: 340.0, poise: 9.0, plate: 0.2, walk: 0.0, run: 4.0, sees: 8.5, threat: 4.0, from_level: 2, habits: &[Habit::Poses, Habit::Holds(24)], attacks: &[a(How::Slam(3.4), 28.0, 0.9, 1.0, 2.8), a(How::Shot(19.0), 14.0, 0.5, 0.35, 18.0), a(How::Lunge(5.5), 26.0, 0.7, 1.1, 6.5)], ..HUSK },
    Facts { name: "PHOTOGRAPHER", about: "SMILE. OR BETTER, LOOK AWAY.", tall: 1.95, health: 88.0, poise: 2.0, walk: 1.3, run: 4.6, sees: 34.0, threat: 2.4, from_level: 5, attacks: &[a(How::Flash(16.0), 0.0, 1.1, 0.5, 14.0), a(How::Swipe, 19.0, 0.42, 0.6, 1.8)], ..HUSK },
    Facts { name: "PLOUGH", about: "IT CLEARED THE HIGH ROAD. PUT A WALL BEHIND YOU, AND STEP ASIDE.", build: Build::Beast, tall: 1.8, wide: 0.85, health: 640.0, poise: 18.0, plate: 0.6, walk: 1.5, run: 5.2, sees: 34.0, threat: 7.0, from_level: 5, attacks: &[a(How::Lunge(16.0), 42.0, 1.0, 1.4, 17.0), a(How::Swipe, 26.0, 0.6, 0.8, 2.4)], ..HUSK },
    Facts { name: "THE MATRON", about: "SHE RAN THE NURSERY. SHE STILL DOES.", build: Build::Mite, tall: 2.1, wide: 1.15, health: 1150.0, poise: 26.0, plate: 0.15, walk: 1.2, run: 3.6, sees: 46.0, threat: 11.0, from_level: 7, great: true, habits: &[], attacks: &[a(How::Brood(4), 0.0, 1.4, 3.0, 28.0), a(How::Swipe, 32.0, 0.6, 0.6, 3.0), a(How::Lunge(6.0), 38.0, 0.85, 1.1, 7.5)] },
    Facts { name: "THE UNDEFEATED", about: "NINE HUNDRED AND TWELVE TO NOTHING. IT WOULD LOVE TO LOSE.", tall: 2.5, wide: 0.62, health: 1300.0, poise: 26.0, walk: 1.8, run: 5.6, sees: 60.0, threat: 12.0, great: true, attacks: &[a(How::Swipe, 24.0, 0.42, 0.22, 2.7), a(How::Swipe, 24.0, 0.3, 0.22, 2.7), a(How::Lunge(7.0), 38.0, 0.65, 0.9, 8.5), a(How::Slam(4.6), 40.0, 1.0, 1.1, 4.0)], ..HUSK },
    Facts { name: "BELLHOP", about: "HE CARRIES YOUR BAGS. SOMETHING IN THEM MOVES.", tall: 1.75, health: 95.0, walk: 1.2, run: 3.6, threat: 1.6, from_level: 2, habits: &[Habit::Splits(Kind::Tick, 3)], attacks: &[a(How::Swipe, 15.0, 0.6, 0.8, 1.9), a(How::Slam(2.6), 18.0, 0.9, 1.1, 2.2)], ..HUSK },
    Facts { name: "NESTING DOLL", about: "THERE IS ANOTHER ONE IN IT. THERE ALWAYS IS.", tall: 2.0, wide: 0.5, health: 150.0, poise: 4.0, walk: 0.9, run: 2.6, threat: 2.2, from_level: 3, habits: &[Habit::Splits(Kind::LittleDoll, 2)], attacks: &[a(How::Swipe, 18.0, 0.6, 0.8, 2.0), a(How::Slam(3.0), 24.0, 1.0, 1.2, 2.6)], ..HUSK },
    Facts { name: "LITTLE DOLL", about: "NOBODY IS IN THIS ONE. YOU CAN HEAR HER ASKING.", tall: 1.05, wide: 0.27, health: 38.0, poise: 0.8, walk: 1.2, run: 5.2, threat: 0.6, from_level: 3, habits: &[], attacks: &[a(How::Lunge(3.4), 11.0, 0.42, 0.7, 4.0)], ..HUSK },
    Facts { name: "PIGGY BANK", about: "IT SAVED ALL ITS LIFE. IT DOES NOT MEAN TO STOP NOW. CATCH IT.", build: Build::Beast, tall: 0.95, wide: 0.4, health: 120.0, poise: 3.0, walk: 1.0, run: 6.0, sees: 20.0, threat: 1.8, from_level: 2, habits: &[Habit::Runs, Habit::Holds(60)], attacks: &[a(How::Swipe, 6.0, 0.5, 1.0, 1.4)], ..HUSK },
    Facts { name: "PIANO TUNER", about: "HE IS BLIND. HE HEARS A SHOE. CROUCH, OR THROW SOMETHING.", tall: 2.1, health: 170.0, poise: 5.0, walk: 0.8, run: 6.2, sees: 34.0, threat: 3.0, from_level: 3, habits: &[Habit::Blind], attacks: &[a(How::Swipe, 34.0, 0.55, 0.9, 2.2), a(How::Lunge(6.0), 36.0, 0.6, 1.2, 7.0)], ..HUSK },
    Facts { name: "MOTH", about: "IT LOVES A LAMP. PUT YOURS OUT.", build: Build::Flyer, tall: 0.9, wide: 0.42, health: 44.0, poise: 1.0, walk: 1.8, run: 6.0, sees: 36.0, threat: 1.3, from_level: 3, habits: &[Habit::LovesLight, Habit::Pack(2)], attacks: &[a(How::Swipe, 11.0, 0.45, 0.8, 1.7)], ..HUSK },
    Facts { name: "GASMAN", about: "HE CAME ABOUT THE LEAK. HE IS THE LEAK. SHOOT HIM WHILE HE STANDS AMONG FRIENDS.", tall: 1.85, wide: 0.42, health: 105.0, poise: 2.8, walk: 1.0, run: 3.1, threat: 2.0, from_level: 3, habits: &[Habit::GoesUp], attacks: &[a(How::Swipe, 14.0, 0.6, 0.8, 1.8), Attack { element: Element::Acid, ..a(How::LastBreath(4.6), 34.0, 1.1, 0.1, 0.0) }], ..HUSK },
    Facts { name: "LAMPLIGHTER", about: "NO LAMPS ARE LEFT, SO HE LIGHTS THE STREET.", tall: 2.0, health: 125.0, poise: 3.0, walk: 1.3, run: 4.0, threat: 2.8, from_level: 5, habits: &[Habit::LeavesFire], attacks: &[Attack { element: Element::Fire, ..a(How::Swipe, 20.0, 0.6, 0.7, 2.8) }, Attack { element: Element::Fire, ..a(How::Lob(2.6), 24.0, 0.8, 1.6, 20.0) }], ..HUSK },
    Facts { name: "DRUM MAJOR", about: "WHERE HE BEATS TIME THEY ALL MARCH FASTER. STOP THE MUSIC.", tall: 2.0, wide: 0.44, health: 140.0, poise: 3.6, walk: 1.2, run: 3.8, sees: 32.0, threat: 2.8, from_level: 4, habits: &[Habit::Keeps(10.0)], attacks: &[a(How::Rally(18.0), 0.0, 1.2, 4.0, 26.0), a(How::Swipe, 16.0, 0.5, 0.7, 2.0)], ..HUSK },
    Facts { name: "GUARDIAN ANGEL", about: "IT TAKES HALF OF WHAT IS MEANT FOR THEM. SHOOT THE ANGEL FIRST.", build: Build::Flyer, tall: 1.2, wide: 0.42, health: 80.0, poise: 1.6, walk: 1.6, run: 3.6, sees: 32.0, threat: 2.8, from_level: 5, habits: &[Habit::Shelters(12.0), Habit::Keeps(12.0)], attacks: &[Attack { element: Element::Frost, ..a(How::Shot(15.0), 11.0, 0.9, 2.2, 22.0) }], ..HUSK },
    Facts { name: "UNDERTAKER", about: "EVERY ONE THAT FALLS NEAR HIM MAKES HIM LARGER. BURY HIM FIRST.", tall: 2.2, wide: 0.42, health: 190.0, poise: 5.0, walk: 1.0, run: 3.0, threat: 3.4, from_level: 5, habits: &[Habit::Mourns], attacks: &[a(How::Swipe, 26.0, 0.65, 0.8, 2.6), a(How::Slam(3.6), 28.0, 1.0, 1.1, 3.0)], ..HUSK },
    Facts { name: "BALLERINA", about: "SHE STEPS ASIDE FROM BULLETS. SHE HAS NEVER SEEN A SWORD.", tall: 1.8, wide: 0.32, health: 84.0, poise: 2.2, walk: 1.5, run: 5.4, threat: 2.4, from_level: 4, habits: &[Habit::StepsAside], attacks: &[a(How::Swipe, 14.0, 0.34, 0.2, 2.0), a(How::Swipe, 14.0, 0.28, 0.6, 2.0), a(How::Lunge(5.0), 20.0, 0.5, 0.9, 6.0)], ..HUSK },
    Facts { name: "ANGLER", about: "THE SEA IS GONE. HE FISHES THE STREET.", tall: 1.95, wide: 0.42, health: 135.0, poise: 3.4, walk: 1.0, run: 3.2, sees: 34.0, threat: 2.8, from_level: 4, habits: &[Habit::Keeps(9.0)], attacks: &[a(How::Pull(15.0), 9.0, 0.85, 1.0, 14.0), a(How::Swipe, 26.0, 0.4, 0.8, 2.3)], ..HUSK },
    Facts { name: "MAGICIAN", about: "NOW YOU SEE HIM. HE IS BEHIND YOU.", tall: 2.0, health: 105.0, poise: 2.4, walk: 1.3, run: 3.8, sees: 34.0, threat: 3.0, from_level: 5, habits: &[], attacks: &[a(How::Blink(2.6), 0.0, 0.8, 0.1, 24.0), a(How::Swipe, 24.0, 0.55, 0.9, 2.0), Attack { element: Element::Shock, ..a(How::Volley(3, 15.0), 11.0, 0.8, 1.4, 20.0) }], ..HUSK },
    Facts { name: "LOST PROPERTY", about: "A BOX, ALL BY ITSELF. SOMEBODY WILL BE GLAD OF IT.", build: Build::Mite, tall: 0.75, wide: 0.48, health: 190.0, poise: 5.0, plate: 0.2, walk: 0.0, run: 5.6, sees: 4.6, threat: 3.0, from_level: 2, habits: &[Habit::Poses, Habit::Holds(24)], attacks: &[a(How::Lunge(4.6), 28.0, 0.45, 0.8, 5.5), a(How::Swipe, 22.0, 0.4, 0.5, 2.0)], ..HUSK },
    Facts { name: "JANITOR", about: "HE IS NOT DONE UNTIL HE IS DONE. FINISH HIM WITH STEEL, OR IN THE HEAD.", tall: 1.85, health: 110.0, poise: 2.8, walk: 1.0, run: 3.3, threat: 2.0, from_level: 2, habits: &[Habit::GetsUp], attacks: &[a(How::Swipe, 18.0, 0.6, 0.7, 2.6), a(How::Swipe, 18.0, 0.45, 0.9, 2.6)], ..HUSK },
    Facts { name: "GARDENER", about: "IT WATERS ITSELF, AND GROWS BACK. DO NOT LET IT REST.", tall: 1.9, wide: 0.46, health: 170.0, poise: 4.0, walk: 0.9, run: 2.8, threat: 2.8, from_level: 5, habits: &[Habit::GrowsBack, Habit::Keeps(8.0)], attacks: &[Attack { element: Element::Acid, ..a(How::Volley(3, 14.0), 10.0, 0.7, 1.3, 16.0) }, a(How::Swipe, 20.0, 0.6, 0.8, 2.0)], ..HUSK },
    Facts { name: "FIREMAN", about: "YOU ARE WARM. HE PUTS OUT WARM THINGS.", tall: 2.05, wide: 0.46, health: 190.0, poise: 5.5, plate: 0.35, walk: 1.2, run: 3.4, threat: 3.4, from_level: 6, habits: &[Habit::Keeps(8.0)], attacks: &[Attack { element: Element::Frost, ..a(How::Volley(5, 18.0), 9.0, 0.75, 1.5, 17.0) }, a(How::Swipe, 26.0, 0.6, 0.8, 2.4)], ..HUSK },
    Facts { name: "BARBER", about: "A LITTLE OFF THE TOP. AND THE SIDES. AND THE SIDES. AND THE SIDES.", tall: 1.85, health: 90.0, poise: 1.8, walk: 1.5, run: 5.9, threat: 2.4, from_level: 5, habits: &[], attacks: &[a(How::Swipe, 10.0, 0.28, 0.12, 1.9), a(How::Swipe, 10.0, 0.22, 0.12, 1.9), a(How::Swipe, 16.0, 0.45, 0.9, 2.0), a(How::Lunge(4.0), 14.0, 0.4, 0.4, 5.0)], ..HUSK },
    Facts { name: "COOK", about: "DINNER HAS BEEN READY FOR NINE YEARS.", tall: 1.95, wide: 0.52, health: 180.0, poise: 5.0, walk: 1.0, run: 3.0, threat: 2.8, from_level: 4, habits: &[Habit::Holds(8)], attacks: &[a(How::Shot(16.0), 18.0, 0.65, 0.9, 17.0), Attack { element: Element::Fire, ..a(How::Slam(3.2), 24.0, 0.95, 1.1, 2.6) }, a(How::Swipe, 24.0, 0.6, 0.6, 2.2)], ..HUSK },
    Facts { name: "WALLFLOWER", about: "IT ONLY COMES WHILE YOU LOOK AT IT. LOOK AWAY, IF YOU CAN.", tall: 2.2, health: 150.0, poise: 4.0, walk: 0.0, run: 4.6, sees: 40.0, threat: 3.2, from_level: 6, habits: &[Habit::WantsEyes], attacks: &[a(How::Swipe, 34.0, 0.5, 1.0, 2.0)], ..HUSK },
    Facts { name: "COMMUTER", about: "LATE. LATE. LATE. LATE. GET IT TO HIT A WALL.", tall: 1.85, wide: 0.4, health: 115.0, poise: 3.4, walk: 1.8, run: 6.4, threat: 2.4, from_level: 4, habits: &[], attacks: &[a(How::Lunge(13.0), 30.0, 0.7, 1.0, 14.0), a(How::Swipe, 14.0, 0.45, 0.7, 1.8)], ..HUSK },
    Facts { name: "STILT WALKER", about: "THE CIRCUS LEFT. PART OF IT DID NOT NOTICE.", tall: 4.4, wide: 0.5, health: 260.0, poise: 5.0, walk: 1.6, run: 4.6, sees: 48.0, threat: 4.4, from_level: 7, habits: &[], attacks: &[a(How::Slam(3.8), 32.0, 0.85, 0.9, 3.4), a(How::Lunge(7.0), 34.0, 0.8, 1.2, 8.5)], ..HUSK },
    Facts { name: "SCARECROW", about: "THERE ARE NO CROWS ANY MORE. IT WORKED.", tall: 2.1, health: 130.0, poise: 3.0, walk: 0.0, run: 5.0, sees: 9.0, threat: 2.6, from_level: 2, habits: &[Habit::Poses], attacks: &[a(How::Scream, 0.0, 1.0, 6.0, 12.0), a(How::Swipe, 22.0, 0.45, 0.6, 2.0), a(How::Lunge(4.0), 24.0, 0.6, 1.0, 5.0)], ..HUSK },
    Facts { name: "CAROUSEL HORSE", about: "THREE TURNS FOR A TOKEN. THEY STILL COME ROUND.", build: Build::Beast, tall: 1.55, wide: 0.5, health: 130.0, poise: 4.5, walk: 2.0, run: 7.0, sees: 34.0, threat: 2.4, from_level: 5, habits: &[Habit::Pack(3)], attacks: &[a(How::Lunge(10.0), 24.0, 0.7, 1.2, 11.0), a(How::Swipe, 18.0, 0.5, 0.8, 2.0)], ..HUSK },
    Facts { name: "TEDDY", about: "IT WANTS A HUG. THE LESS IS LEFT OF IT THE MORE IT WANTS ONE.", tall: 2.6, wide: 0.75, health: 430.0, poise: 12.0, walk: 1.0, run: 3.2, threat: 5.0, from_level: 6, habits: &[Habit::Rages], attacks: &[a(How::Swipe, 34.0, 0.7, 0.6, 2.8), a(How::Lunge(6.0), 38.0, 0.8, 1.1, 7.5), a(How::Slam(4.0), 34.0, 1.0, 1.0, 3.2)], ..HUSK },
    Facts { name: "NIGHT OWL", about: "THE DARK DOES NOT HIDE YOU FROM IT. IT TELLS THE OTHERS.", build: Build::Flyer, tall: 0.9, wide: 0.4, health: 66.0, poise: 1.2, walk: 1.8, run: 5.0, sees: 44.0, threat: 2.4, from_level: 6, habits: &[Habit::SeesInTheDark, Habit::Keeps(11.0)], attacks: &[a(How::Scream, 0.0, 1.2, 7.0, 30.0), Attack { element: Element::Shock, ..a(How::Shot(18.0), 13.0, 0.7, 1.4, 22.0) }], ..HUSK },
    Facts { name: "WASP", about: "THERE WAS HONEY ONCE. THEY WERE NEVER THE ONES WHO MADE IT.", build: Build::Flyer, tall: 0.45, wide: 0.25, health: 17.0, poise: 0.4, walk: 2.6, run: 6.6, sees: 30.0, threat: 0.5, from_level: 4, habits: &[Habit::Pack(5)], attacks: &[Attack { element: Element::Acid, ..a(How::Swipe, 6.0, 0.35, 0.7, 1.6) }], ..HUSK },
    Facts { name: "THE CONDUCTOR", about: "NINE YEARS OF THE SAME PIECE. YOU CAME IN LATE.", tall: 2.7, wide: 0.5, health: 1150.0, poise: 22.0, walk: 1.5, run: 4.6, sees: 54.0, threat: 11.0, from_level: 8, great: true, habits: &[Habit::Pack(1)], attacks: &[a(How::Rally(26.0), 0.0, 1.2, 1.5, 30.0), a(How::Blink(3.6), 0.0, 0.8, 0.1, 26.0), Attack { element: Element::Shock, ..a(How::Volley(7, 14.0), 20.0, 0.9, 1.0, 26.0) }, a(How::Swipe, 34.0, 0.5, 0.5, 3.4)], ..HUSK },
    Facts { name: "THE LAST TRAIN", about: "IT LEFT THE RAILS TO LOOK FOR PASSENGERS. STAND BEFORE A WALL.", build: Build::Beast, tall: 2.9, wide: 1.15, health: 1700.0, poise: 38.0, plate: 0.55, walk: 1.8, run: 6.0, sees: 56.0, threat: 14.0, from_level: 10, great: true, habits: &[Habit::LeavesFire], attacks: &[a(How::Lunge(26.0), 60.0, 1.3, 1.6, 28.0), Attack { element: Element::Fire, ..a(How::Volley(5, 15.0), 22.0, 0.9, 1.1, 26.0) }, a(How::Slam(5.4), 44.0, 1.0, 1.0, 4.4)] },
    Facts { name: "THE CHANDELIER", about: "THE BALL IS OVER. IT HAS COME DOWN TO SAY SO.", build: Build::Flyer, tall: 2.6, wide: 1.0, health: 980.0, poise: 18.0, walk: 1.4, run: 3.8, sees: 50.0, threat: 11.0, from_level: 9, great: true, habits: &[Habit::Shelters(14.0)], attacks: &[Attack { element: Element::Fire, ..a(How::Volley(9, 12.0), 20.0, 0.9, 1.2, 26.0) }, a(How::Slam(5.0), 44.0, 1.1, 1.3, 4.5), Attack { element: Element::Frost, ..a(How::Lob(3.6), 34.0, 0.9, 1.0, 34.0) }], ..HUSK },
    Facts { name: "THE CRIER", about: "IT STOOD OVER THE TOWN HALL AND TOLD EVERYBODY WHEN TO HIDE. NOW IT WALKS, AND IT IS WHY. SHOOT THE SIRENS.", tall: 14.0, wide: 1.3, health: 2600.0, poise: 60.0, plate: 0.45, walk: 2.6, run: 5.4, sees: 95.0, threat: 34.0, from_level: 3, great: true, attacks: &[a(How::Slam(6.5), 58.0, 1.35, 1.2, 5.5), Attack { element: Element::Shock, ..a(How::Volley(5, 24.0), 24.0, 1.3, 1.6, 60.0) }, a(How::Lob(4.2), 46.0, 1.4, 1.6, 48.0), a(How::Scream, 0.0, 2.6, 1.5, 70.0)], ..HUSK },
    Facts { name: "THE NIGHT WATCHMAN", about: "HE WAS TO PUT OUT EVERY LIGHT IN TOWN. HE IS VERY GOOD AT HIS JOB. HIS OWN LAMP IS THE ONLY ONE LEFT: SHOOT IT, OR STAY OUT OF IT.", tall: 11.5, wide: 1.2, health: 2300.0, poise: 52.0, plate: 0.3, walk: 2.3, run: 5.0, sees: 90.0, threat: 30.0, from_level: 4, great: true, habits: &[Habit::LovesLight], attacks: &[a(How::Slam(6.0), 54.0, 1.3, 1.2, 5.2), Attack { element: Element::Fire, ..a(How::Beam, 30.0, 1.1, 1.3, 55.0) }, a(How::Flash(34.0), 0.0, 1.6, 1.4, 34.0), a(How::Lob(4.0), 44.0, 1.4, 1.5, 46.0)], ..HUSK },
    Facts { name: "THE OUTAGE", about: "THE POWER WENT OUT. THIS IS WHERE IT WENT. IT DRAGS ITS WIRES BEHIND IT, AND YOU TO IT. BREAK THE GLASS IT WEARS.", tall: 16.0, wide: 1.5, health: 3200.0, poise: 70.0, plate: 0.5, walk: 2.4, run: 4.8, sees: 85.0, threat: 38.0, from_level: 7, great: true, attacks: &[Attack { element: Element::Shock, ..a(How::Slam(8.0), 60.0, 1.5, 1.3, 6.5) }, Attack { element: Element::Shock, ..a(How::Volley(9, 20.0), 24.0, 1.4, 1.6, 60.0) }, Attack { element: Element::Shock, ..a(How::Pull(26.0), 22.0, 1.3, 1.2, 26.0) }, Attack { element: Element::Shock, ..a(How::Lob(5.0), 46.0, 1.4, 1.6, 50.0) }], ..HUSK },
    Facts { name: "THE WAVING MAN", about: "EVERYTHING MUST GO. HE DANCED OVER A CAR LOT FOR NINE YEARS WITH NOBODY LOOKING. SOMEBODY IS LOOKING NOW.", tall: 12.5, wide: 1.1, health: 1900.0, poise: 44.0, walk: 3.0, run: 6.4, sees: 80.0, threat: 28.0, from_level: 2, great: true, habits: &[Habit::Rages, Habit::GoesUp], attacks: &[a(How::Slam(7.5), 46.0, 1.1, 0.8, 8.0), a(How::Lob(4.5), 38.0, 1.2, 1.2, 44.0), a(How::Volley(7, 17.0), 20.0, 1.0, 1.2, 45.0), a(How::Rally(40.0), 0.0, 1.4, 1.0, 50.0)], ..HUSK },
];

impl Kind {
    pub const MANY: usize = 65;
    #[rustfmt::skip]
    pub const ALL: [Kind; Kind::MANY] = [
        Self::Husk, Self::Runner, Self::Crawler, Self::Boiler, Self::Screamer, Self::Warden, Self::Lineman, Self::Hound, Self::Tick, Self::Hauler, Self::Mannequin, Self::Lamphead,
        Self::Strider, Self::Usher, Self::Kite, Self::Rustler, Self::Collector, Self::Choir, Self::Concierge, Self::Foreman, Self::Dummy,
        Self::Magpie, Self::Nurse, Self::Postmaster, Self::Doorman, Self::Vendor, Self::Photographer, Self::Plough, Self::Matron, Self::Champion,
        Self::Bellhop, Self::Doll, Self::LittleDoll, Self::PiggyBank, Self::Tuner, Self::Moth, Self::Gasman, Self::Lamplighter, Self::DrumMajor, Self::Angel, Self::Undertaker, Self::Ballerina, Self::Angler, Self::Magician, Self::LostProperty, Self::Janitor, Self::Gardener, Self::Fireman, Self::Barber, Self::Cook, Self::Wallflower, Self::Commuter, Self::StiltWalker, Self::Scarecrow, Self::Carousel, Self::Teddy, Self::Owl, Self::Wasp, Self::Conductor, Self::Locomotive, Self::Chandelier, Self::Crier, Self::Watchman, Self::Outage, Self::WavingMan,
    ];
    /// Those who come by, from the one met first to the one met last.
    pub const GIANTS: [Kind; 4] = [Self::WavingMan, Self::Crier, Self::Watchman, Self::Outage];
    pub fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }
    /// How it sees and hears.
    pub fn senses(self) -> Senses {
        use Kind::*;
        match self {
            // Built to stand about: they look ahead, and not very well.
            Husk | Commuter | Mannequin | Wallflower | Scarecrow | Usher | Doorman | Bellhop => s(72.0, 2.6, 0.9),
            Runner | Rustler | Janitor | Barber | Cook => s(80.0, 3.2, 1.15),
            // Its face is close to the floor.
            Crawler => s(58.0, 3.5, 1.4),
            // It hisses, and hardly hears anything else. The large ones are no better, and turn slowly.
            Boiler | Gasman | Hauler | Plough | Fireman | Locomotive => s(55.0, 2.2, 0.45),
            // They have a nose, and ears.
            Hound | Carousel | Teddy => s(105.0, 7.0, 2.0),
            Tick | Wasp | Moth => s(140.0, 5.0, 1.3),
            // Machines that look for a living, and are deaf.
            Kite | Lamphead | Photographer | Lamplighter | Angler => s(62.0, 1.5, 0.35),
            // Its head goes all the way round.
            Owl => s(180.0, 4.0, 1.9),
            // Whoever sings or tunes hears a pin fall.
            Choir | Tuner | DrumMajor | Conductor | Ballerina => s(50.0, 2.5, 2.2),
            // It sees from up there over everything, and not what is at its feet.
            Strider | StiltWalker => s(110.0, 0.0, 0.7),
            Crier => s(100.0, 0.0, 1.5),
            // He follows his lamp. The mast hums too loudly to hear much, and cloth has no ears at all.
            Watchman => s(48.0, 0.0, 1.0),
            Outage => s(110.0, 0.0, 0.5),
            WavingMan => s(130.0, 0.0, 0.4),
            // The great ones are not come up behind that easily.
            Concierge | Foreman | Matron | Champion | Chandelier => s(120.0, 5.0, 1.3),
            Dummy => s(0.0, 0.0, 0.0),
            _ => s(80.0, 3.0, 1.0),
        }
    }
    /// The same for whoever reads about it.
    pub fn notices(self) -> String {
        let (f, s) = (self.facts(), self.senses());
        let eyes = if self.has(Habit::Blind) { "BLIND." } else if self.has(Habit::LovesLight) { "SEES ONLY WHO IS LIT." } else if self.has(Habit::SeesInTheDark) { "SEES IN THE DARK." } else if s.to_the_side > 130.0 { "SEES ALL ROUND." } else if f.sees > 42.0 { "SEES FAR." } else if s.to_the_side < 65.0 { "SEES ONLY AHEAD." } else { "SEES AS YOU DO." };
        let ears = if self.has(Habit::Blind) || s.ears > 1.7 { "HEARS EVERYTHING." } else if s.ears > 1.1 { "HEARS WELL." } else if s.ears < 0.6 { "NEARLY DEAF." } else { "HEARS AS YOU DO." };
        format!("{eyes} {ears}")
    }
    /// It is so tall that it steps over cars and fences, and the others go about between its legs.
    pub fn strides(self) -> bool {
        self.giant() || self.facts().build == Build::Tripod
    }
    /// It is as tall as a house, and comes by: the whole land is a street to it.
    pub fn giant(self) -> bool {
        Self::GIANTS.contains(&self)
    }
    /// How many things it wears on its head that can be broken off it: sirens, a lamp, the glass of a mast.
    pub fn sirens(self) -> u8 {
        match self { Kind::Crier => 3, Kind::Watchman => 1, Kind::Outage => 2, _ => 0 }
    }
    /// It cannot do this any more once all of those are broken.
    pub fn needs_sirens(self, how: How) -> bool {
        match self {
            Kind::Crier => matches!(how, How::Scream | How::Volley(..)),
            Kind::Watchman => matches!(how, How::Beam | How::Flash(_)),
            Kind::Outage => matches!(how, How::Volley(..) | How::Pull(_)),
            _ => false,
        }
    }
    /// How much more a hit in its head does than one in anybody else's.
    pub fn head_hurts(self) -> f32 {
        if self.sirens() > 0 { 1.6 } else { 1.0 }
    }
    /// It is after somebody for as long as those are no further off than this, in metres. One can get away from all of them.
    pub fn follows_to(self) -> f32 {
        if self.giant() { 120.0 } else { (self.facts().sees * 1.15).clamp(26.0, 55.0) }
    }
    /// Where the head is, from the feet, and how large.
    pub fn head(self) -> (f32, f32) {
        let f = self.facts();
        match f.build {
            Build::Man => (f.tall - 0.14 * f.tall / 1.8, 0.17 * f.tall / 1.8),
            Build::Crawl => (0.45, 0.2),
            Build::Beast => (0.75 * f.tall / 0.95, 0.22 * f.tall / 0.95),
            Build::Mite => (f.tall * 0.5, if f.great { 0.42 } else { 0.0 }),
            Build::Tripod => (f.tall - 1.0, 0.75),
            Build::Flyer => match self { Kind::Angel => (1.04, 0.17), Kind::Owl => (0.77, 0.22), Kind::Moth => (0.69, 0.17), Kind::Magpie => (0.42, 0.14), _ => (f.tall * 0.5, f.wide * 0.45) },
        }
    }
    /// How far before its feet the head is.
    pub fn head_ahead(self) -> f32 {
        let f = self.facts();
        match f.build { Build::Beast => 0.47 * f.tall, Build::Crawl => 0.4, Build::Tripod => 1.1, Build::Mite => f.tall * 0.4, Build::Flyer if self == Kind::Magpie => 0.28, _ => 0.05 }
    }
    /// It stands about as something else until somebody is close, and no noise wakes it.
    pub fn poses(self) -> bool {
        self.has(Habit::Poses)
    }
    pub fn has(self, h: Habit) -> bool {
        self.facts().habits.contains(&h)
    }
    /// The first of its habits for which there is an answer.
    pub fn habit<T>(self, of: impl FnMut(&Habit) -> Option<T>) -> Option<T> {
        self.facts().habits.iter().find_map(of)
    }
    /// It can be met inside: it goes through a door, and turns round in a hall.
    pub fn fits(self) -> bool {
        let f = self.facts();
        !f.great && f.tall < 2.65 && f.wide < 0.8 && matches!(f.build, Build::Man | Build::Crawl | Build::Mite | Build::Beast) && !self.has(Habit::Runs)
    }
    /// How high over the ground it stays.
    pub fn aloft(self) -> f32 {
        match self { Kind::Kite => 3.4, Kind::Magpie => 2.0, Kind::Choir => 1.6, Kind::Moth => 1.0, Kind::Wasp => 1.15, Kind::Angel => 2.8, Kind::Owl => 3.6, Kind::Chandelier => 1.5, _ => 0.0 }
    }
}

/// Now and then one of them is more than its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Twist { Plated, Fevered, Livewire, Weeping, Quiet, Swollen, Twin }

impl Twist {
    pub const ALL: [Twist; 7] = [Self::Plated, Self::Fevered, Self::Livewire, Self::Weeping, Self::Quiet, Self::Swollen, Self::Twin];

    pub fn name(self) -> &'static str {
        ["PLATED", "FEVERED", "LIVEWIRE", "WEEPING", "QUIET", "SWOLLEN", "TWICE-MADE"][self as usize]
    }
    pub fn element(self) -> Element {
        match self { Twist::Fevered => Element::Fire, Twist::Livewire => Element::Shock, Twist::Weeping => Element::Acid, _ => Element::None }
    }
}

/// What walks about here, and how often: by the level of the place, and whether it is dark in the
/// way that counts.
pub fn who_walks(level: u8, curfew: bool, chance: f32) -> Kind {
    use Kind::*;
    let shares: [(Kind, f32); 53] = [
        (Husk, 10.0), (Runner, if curfew { 6.0 } else { 3.0 }), (Crawler, 3.0), (Tick, 1.5), (Hound, if curfew { 3.0 } else { 1.5 }), (Boiler, 1.4), (Screamer, 1.0), (Lineman, 1.6), (Kite, 1.0), (Warden, if curfew { 1.8 } else { 0.8 }),
        (Mannequin, 0.9), (Hauler, 0.5), (Lamphead, 0.6), (Collector, 0.18), (Choir, 0.15),
        (Magpie, 0.9), (Nurse, 1.1), (Postmaster, 0.9), (Doorman, 1.2), (Vendor, if curfew { 0.0 } else { 0.5 }), (Photographer, 1.0), (Plough, 0.45), (Matron, 0.14),
        (Bellhop, 1.1), (Doll, 0.9), (PiggyBank, 0.45), (Tuner, 0.9), (Moth, 0.9), (Gasman, 1.1), (Lamplighter, 0.8), (DrumMajor, 0.8), (Angel, 0.8), (Undertaker, 0.7), (Ballerina, 0.9), (Angler, 0.8), (Magician, 0.8), (LostProperty, if curfew { 0.0 } else { 0.55 }), (Janitor, 1.4), (Gardener, 0.7),
        (Fireman, 0.7), (Barber, 0.9), (Cook, 0.8), (Wallflower, 0.6), (Commuter, 0.9), (StiltWalker, 0.45), (Scarecrow, if curfew { 0.0 } else { 0.7 }), (Carousel, 0.45), (Teddy, 0.5), (Owl, 0.6), (Wasp, 0.55), (Conductor, 0.13), (Locomotive, 0.12), (Chandelier, 0.12),
    ];
    let here = |k: Kind| k.facts().from_level <= level;
    let all: f32 = shares.iter().filter(|(k, _)| here(*k)).map(|(_, s)| s).sum();
    let mut left = chance.clamp(0.0, 0.9999) * all;
    for (kind, share) in shares {
        if here(kind) {
            left -= share;
            if left < 0.0 {
                return kind;
            }
        }
    }
    Husk
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_can_do_something_and_leaves_time_to_answer() {
        for k in Kind::ALL {
            let f = k.facts();
            assert!(k == Kind::Dummy || !f.attacks.is_empty(), "{}", f.name);
            for a in f.attacks {
                assert!(a.wind >= 0.15, "{}", f.name);
            }
        }
    }

    #[test]
    fn it_begins_with_husks_and_gets_worse() {
        assert!((0..100).all(|i| who_walks(1, false, i as f32 / 100.0).facts().from_level <= 1));
        assert!((0..400).any(|i| who_walks(12, true, i as f32 / 400.0) == Kind::Choir));
        // Everything with a share is met somewhere.
        for k in Kind::ALL.into_iter().filter(|k| !matches!(k, Kind::Dummy | Kind::Strider | Kind::Usher | Kind::Rustler | Kind::Concierge | Kind::Foreman | Kind::Champion | Kind::LittleDoll) && !k.giant()) { assert!((0..4000).any(|i| who_walks(12, false, i as f32 / 4000.0) == k), "{k:?}") }
    }
}
