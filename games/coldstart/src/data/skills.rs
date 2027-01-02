//! What is learned by doing it, and what is chosen when enough has been learned.

use serde::{Deserialize, Serialize};

/// Learned by doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Skill { Guns, Blades, Body, Craft, Engines, Cooking, Scavenging, Homes }

impl Skill {
    pub const ALL: [Skill; 8] = [Self::Guns, Self::Blades, Self::Body, Self::Craft, Self::Engines, Self::Cooking, Self::Scavenging, Self::Homes];

    pub fn name(self) -> &'static str {
        ["GUNS", "BLADES", "BODY", "CRAFT", "ENGINES", "COOKING", "SCAVENGING", "HOMEMAKING"][self as usize]
    }
    /// How it is learned, and what each level gives.
    pub fn about(self) -> &'static str {
        [
            "LEARNED BY HITTING WITH THEM. EACH LEVEL: 2% MORE HARM, STEADIER HANDS, QUICKER TO RELOAD.",
            "LEARNED BY LANDING BLOWS AND TURNING THEM ASIDE. EACH LEVEL: 3% MORE HARM.",
            "LEARNED ON YOUR FEET: RUNNING, HIKING, DODGING. EACH LEVEL: MORE HEALTH AND BREATH.",
            "LEARNED AT THE BENCH. EACH LEVEL: MORE OUT OF THE SAME SCRAP, AND BETTER GUNS OUT OF IT.",
            "LEARNED UNDER A BONNET AND BEHIND A WHEEL. EACH LEVEL: LESS FUEL, FEWER PARTS, TOUGHER CARS.",
            "LEARNED OVER A FIRE. EACH LEVEL: MEALS DO MORE, FOR LONGER.",
            "LEARNED IN OTHER PEOPLE'S CUPBOARDS. EACH LEVEL: BETTER FINDS, QUICKER HANDS.",
            "LEARNED WITH A HAMMER AND A BROOM. EACH LEVEL: STRONGER BOARDS, WARMER ROOMS.",
        ][self as usize]
    }
}

/// The most a skill can be.
pub const SKILL_MOST: u8 = 20;

/// What has to be done for the next level of a skill that is at this one.
pub fn skill_next(level: u8) -> f32 {
    55.0 * (1.0 + f32::from(level)).powf(1.45)
}
/// The same for the whole of a character.
pub fn level_next(level: u8) -> f32 {
    220.0 * f32::from(level).powf(1.5)
}

/// What a perk changes, each in its own measure: a share more or less, or points where it says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Boost {
    /// Shots go that much less wide.
    Spread,
    /// More harm within [`CLOSE`] metres.
    Close,
    /// Guns kick less.
    Kick,
    /// More harm for whoever is nearly gone.
    Spite,
    /// More harm to heads.
    Head,
    /// More harm past [`FAR_OFF`] metres.
    Far,
    /// More harm to the great ones.
    Great,
    /// More harm by what goes off.
    Blast,
    /// More harm by blades.
    Blade,
    /// Less breath for blows and dodges.
    Effort,
    /// Everything hurts less.
    Hide,
    /// The share of one's breath a kill gives back.
    KillBreath,
    /// Plate holds more.
    Plate,
    /// Plate mends sooner.
    PlateSoon,
    /// One gets warm in a fight sooner.
    Heat,
    /// What is on a blade takes hold more often.
    BladeTakes,
    /// More breath.
    Breath,
    /// Health, in points.
    Health,
    /// One runs down more slowly.
    Charge,
    /// One mends faster by oneself.
    Mends,
    /// Falls hurt less.
    Falls,
    /// Food and patches do more.
    Eats,
    /// One lasts longer on the ground.
    Lasts,
    /// What falls has more on it.
    Graves,
    /// Kilograms.
    Carry,
    /// What one sells fetches more.
    Sells,
    /// Shops ask less.
    Buys,
    /// Better finds.
    Luck,
    /// Errands pay more.
    Pays,
    /// One learns faster.
    Learns,
    /// How often there is more in something.
    Deep,
    /// Cars drink less.
    Fuel,
    /// Crashes hurt one less.
    Crash,
    /// What is fixed is fixed better.
    Fixes,
    /// More harm from any seat.
    Seat,
    /// Running them over does more.
    Ram,
    /// Cars pull harder.
    Power,
    /// Quicker reloads from a seat.
    SeatReload,
    /// Crashes cost a car less.
    Doors,
    /// Cars hold the road better.
    Grip,
    /// Neither cold nor empty on wheels.
    Away,
    /// What one builds lasts longer.
    Builds,
    /// Having eaten well lasts longer.
    Cheer,
    /// One's turrets hit harder.
    Turrets,
    /// The comfort of a home stays longer.
    Comfort,
    /// More harm in the black.
    Black,
}

/// Metres within which something is close, and past which it is far off; and the share of health below which there is spite.
pub const CLOSE: f32 = 6.0;
pub const FAR_OFF: f32 = 25.0;
pub const SPITEFUL: f32 = 0.34;

/// Chosen, one for each level. The first [`Perk::IN_CORES`] are kept in saved lives and cores by their number: new ones go to the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Perk {
    SteadyHands, Pockets, NightEyes, Insulated, LongStride, SecondWind, Reaper, Counterweight, Tinkerer, Frugal, Locksmith, LightFeet, Executioner,
    HotBarrel, GlassJaw, Carpenter, Slowburn, Magpie, Campfire, Medic, BackToBack, Shotgun, Quartermaster, Anthem, LastOneUp, Roadie, TightGroup,
    PointBlank, SoftShoulder, Spite, DeadEye, LongArm, GiantSlayer, BigBang, HeavyHands, QuickWrists, ThickSkull, SecondHelping, Apron, IronGuard,
    Bloodlust, Festering, BigLungs, ThickBlood, SlowClock, Regrowth, CatsFeet, IronStomach, Stubborn, GraveRobber, PackMule, SilverTongue, Haggler,
    SharpEye, FindersKeepers, Bookworm, DeepCupboards, Sipper, CrashDummy, GreaseMonkey, DriveBy, Bumper, LeadFoot, NoHands, ThickDoors, StickyTyres,
    Getaway, Mason, CooksHands, GuardDog, Hearth, NightWatch,
}

/// One of the trees perks grow on: three abreast and [`Tree::HIGH`] deep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tree { Guns, Blades, Body, Finds, Road, Home }

impl Tree {
    /// All of them, in the order they are shown.
    pub const ALL: [Tree; 6] = [Self::Guns, Self::Blades, Self::Body, Self::Finds, Self::Road, Self::Home];
    /// How many stand side by side, and how many rows there are.
    pub const WIDE: usize = 3;
    /// Rows of a tree, the roots first.
    pub const HIGH: usize = 4;

    /// What it is called.
    pub fn name(self) -> &'static str {
        ["GUNSLINGER", "BUTCHER", "SURVIVOR", "MAGPIE", "ROAD HOG", "KEEPER"][self as usize]
    }
    /// What it is about, in a line.
    pub fn about(self) -> &'static str {
        ["LOUD WORK, DONE WELL.", "QUIET WORK, DONE WET.", "NOT DYING IS A SKILL.", "IT WAS LIKE THIS WHEN YOU GOT HERE.", "EVERYTHING IS A RAMP.", "SOMEBODY HAS TO KEEP THE LIGHT ON."][self as usize]
    }
    /// What grows on it, row by row from the roots.
    pub fn perks(self) -> &'static [Perk; Self::WIDE * Self::HIGH] {
        use Perk::*;
        static ALL: [[Perk; Tree::WIDE * Tree::HIGH]; 6] = [
            [TightGroup, SteadyHands, PointBlank, SoftShoulder, HotBarrel, Spite, DeadEye, Frugal, Slowburn, LongArm, GiantSlayer, BigBang],
            [HeavyHands, QuickWrists, ThickSkull, Counterweight, SecondHelping, Apron, Executioner, Reaper, IronGuard, GlassJaw, Bloodlust, Festering],
            [BigLungs, ThickBlood, SlowClock, LongStride, Regrowth, Insulated, CatsFeet, IronStomach, NightEyes, LightFeet, SecondWind, Stubborn],
            [Pockets, Locksmith, GraveRobber, PackMule, Tinkerer, Magpie, SilverTongue, Haggler, SharpEye, FindersKeepers, Bookworm, DeepCupboards],
            [Sipper, Shotgun, CrashDummy, GreaseMonkey, DriveBy, Bumper, LeadFoot, NoHands, ThickDoors, StickyTyres, Roadie, Getaway],
            [Carpenter, Campfire, Medic, Mason, CooksHands, BackToBack, GuardDog, Hearth, Quartermaster, NightWatch, Anthem, LastOneUp],
        ];
        &ALL[self as usize]
    }
}

impl Perk {
    /// How many of them a core may hold: those there were when the first cores were found.
    pub const IN_CORES: usize = 26;
    /// Every one there is, by its number.
    #[rustfmt::skip]
    pub const ALL: [Perk; 72] = [
        Self::SteadyHands, Self::Pockets, Self::NightEyes, Self::Insulated, Self::LongStride, Self::SecondWind, Self::Reaper, Self::Counterweight,
        Self::Tinkerer, Self::Frugal, Self::Locksmith, Self::LightFeet, Self::Executioner, Self::HotBarrel, Self::GlassJaw, Self::Carpenter,
        Self::Slowburn, Self::Magpie, Self::Campfire, Self::Medic, Self::BackToBack, Self::Shotgun, Self::Quartermaster, Self::Anthem,
        Self::LastOneUp, Self::Roadie, Self::TightGroup, Self::PointBlank, Self::SoftShoulder, Self::Spite, Self::DeadEye, Self::LongArm,
        Self::GiantSlayer, Self::BigBang, Self::HeavyHands, Self::QuickWrists, Self::ThickSkull, Self::SecondHelping, Self::Apron, Self::IronGuard,
        Self::Bloodlust, Self::Festering, Self::BigLungs, Self::ThickBlood, Self::SlowClock, Self::Regrowth, Self::CatsFeet, Self::IronStomach,
        Self::Stubborn, Self::GraveRobber, Self::PackMule, Self::SilverTongue, Self::Haggler, Self::SharpEye, Self::FindersKeepers, Self::Bookworm,
        Self::DeepCupboards, Self::Sipper, Self::CrashDummy, Self::GreaseMonkey, Self::DriveBy, Self::Bumper, Self::LeadFoot, Self::NoHands,
        Self::ThickDoors, Self::StickyTyres, Self::Getaway, Self::Mason, Self::CooksHands, Self::GuardDog, Self::Hearth, Self::NightWatch,
    ];

    /// What it is called.
    #[rustfmt::skip]
    pub fn name(self) -> &'static str {
        [
            "STEADY HANDS", "POCKETS", "NIGHT EYES", "INSULATED", "LONG STRIDE", "SECOND WIND", "REAPER", "COUNTERWEIGHT", "TINKERER", "FRUGAL",
            "LOCKSMITH", "LIGHT FEET", "EXECUTIONER", "HOT BARREL", "GLASS JAW", "CARPENTER", "SLOW BURN", "MAGPIE", "CAMPFIRE STORIES",
            "FIELD MEDIC", "BACK TO BACK", "RIDING SHOTGUN", "QUARTERMASTER", "ANTHEM", "LAST ONE UP", "ROADIE", "TIGHT GROUP", "POINT BLANK",
            "SOFT SHOULDER", "SPITE", "DEAD EYE", "LONG ARM", "GIANT SLAYER", "BIG BANG", "HEAVY HANDS", "QUICK WRISTS", "THICK SKULL",
            "SECOND HELPING", "BUTCHER'S APRON", "IRON GUARD", "BLOODLUST", "FESTERING EDGE", "BIG LUNGS", "THICK BLOOD", "SLOW CLOCK",
            "IT GROWS BACK", "CAT'S FEET", "IRON STOMACH", "TOO STUBBORN", "GRAVE ROBBER", "PACK MULE", "SILVER TONGUE", "HAGGLER", "SHARP EYE",
            "FINDERS KEEPERS", "BOOKWORM", "DEEP CUPBOARDS", "SIPPER", "CRASH DUMMY", "GREASE MONKEY", "DRIVE-BY", "BUMPER CAR", "LEAD FOOT",
            "LOOK, NO HANDS", "THICK DOORS", "STICKY TYRES", "GETAWAY", "MASON", "COOK'S HANDS", "GUARD DOG", "HEARTH", "NIGHT WATCH",
        ][self as usize]
    }
    /// What it does.
    #[rustfmt::skip]
    pub fn about(self) -> &'static str {
        [
            "RELOAD A THIRD FASTER.",
            "CARRY HALF AS MUCH AGAIN.",
            "SEE FURTHER INTO THE DARK.",
            "THE COLD TAKES HALF AS MUCH.",
            "RUN A TENTH FASTER, FOR LESS BREATH.",
            "ONCE A NIGHT, WHAT WOULD FINISH YOU DOES NOT.",
            "A KILL WITH A BLADE GIVES BACK HEALTH.",
            "HEAVY BLOWS STAGGER TWICE AS MUCH.",
            "TAKING THINGS APART GIVES HALF AS MUCH AGAIN.",
            "ONE ROUND IN SIX IS STILL IN THE GUN.",
            "LOCKS GIVE YOU TWICE THE ROOM.",
            "THEY HEAR YOU HALF AS FAR OFF.",
            "WHAT IS STAGGERED TAKES HALF AS MUCH AGAIN.",
            "THE FIRST ROUND AFTER A RELOAD HITS TWICE AS HARD.",
            "DO A THIRD MORE. TAKE A FIFTH MORE.",
            "BOARDS HOLD TWICE AS LONG, AND COST THE SAME.",
            "FIRE, SHOCK, ACID AND FROST TAKE HOLD MORE OFTEN.",
            "MORE TOKENS AND ROUNDS IN EVERYTHING.",
            "EVERYBODY AT YOUR FIRE LEARNS A QUARTER MORE.",
            "GET FRIENDS UP TWICE AS FAST. THEY GET UP WITH MORE.",
            "STANDING NEAR A FRIEND, BOTH OF YOU DO A SIXTH MORE.",
            "FROM ANY SEAT BUT THE DRIVER'S YOUR SHOTS ARE STEADY AND HIT HARDER.",
            "ROUNDS YOU PICK UP ARE PICKED UP FOR EVERYBODY NEAR, AS WELL.",
            "WHAT YOU PLAY ON THE GUITAR LASTS TWICE AS LONG.",
            "WITH A FRIEND DOWN YOU DO HALF AS MUCH AGAIN.",
            "CARS YOU SIT IN DRINK LESS AND BREAK LESS.",
            "SHOTS FROM THE HIP AND FROM THE EYE GO A QUARTER LESS WIDE.",
            "WITHIN SIX METRES ROUNDS DO A QUARTER MORE. SMELL ITS BREATH.",
            "GUNS KICK A THIRD LESS.",
            "WITH LESS THAN A THIRD OF YOUR HEALTH YOU DO A THIRD MORE HARM.",
            "HEADSHOTS DO A THIRD MORE. THEY HAD A HEAD. HAD.",
            "PAST TWENTY-FIVE METRES ROUNDS DO A QUARTER MORE.",
            "THE GREAT ONES TAKE A QUARTER MORE. THE TALLER, THE FUNNIER.",
            "WHATEVER OF YOURS GOES OFF DOES HALF AS MUCH AGAIN.",
            "BLADES DO A FIFTH MORE.",
            "BLOWS AND DODGES TAKE A THIRD LESS BREATH.",
            "EVERYTHING HURTS A TENTH LESS. THERE IS LESS IN THERE TO HURT.",
            "WHATEVER YOU PUT DOWN GIVES YOU A THIRD OF YOUR BREATH BACK.",
            "YOUR PLATE HOLDS A THIRD MORE.",
            "YOUR PLATE MENDS IN HALF THE TIME.",
            "FIGHTING WARMS YOU HALF AS MUCH AGAIN. YOU RUN HOT SOONER.",
            "FIRE, SHOCK, ACID AND FROST ON YOUR BLADE TAKE HOLD TWICE AS OFTEN.",
            "A THIRD MORE BREATH.",
            "TWENTY-FIVE MORE HEALTH.",
            "YOU RUN DOWN A THIRD MORE SLOWLY.",
            "YOU MEND BY YOURSELF TWICE AS FAST.",
            "FALLS HURT A THIRD OF WHAT THEY DID.",
            "FOOD AND PATCH KITS DO HALF AS MUCH AGAIN. YES, ALSO THAT CAN.",
            "DOWN, YOU LAST TWICE AS LONG, AND YOU GET UP WITH MORE.",
            "WHAT FALLS HAS ROUNDS AND SCRAP ON IT A THIRD MORE OFTEN.",
            "SIXTY KILOGRAMS MORE. NOBODY ASKS ABOUT YOUR BACK.",
            "WHAT YOU SELL FETCHES A QUARTER MORE.",
            "EVERYTHING IN A SHOP COSTS A SEVENTH LESS.",
            "BETTER THINGS IN EVERYTHING YOU OPEN.",
            "ERRANDS PAY A THIRD MORE TOKENS.",
            "YOU LEARN EVERYTHING A SIXTH FASTER.",
            "ONE IN THREE THINGS YOU OPEN HAS A FALSE BOTTOM, AND MORE IN IT.",
            "WHAT YOU DRIVE DRINKS A THIRD LESS.",
            "CRASHES HURT YOU LESS THAN HALF AS MUCH.",
            "WHAT YOU FIX ON A CAR IS FIXED HALF AS WELL AGAIN.",
            "FROM ANY SEAT YOUR ROUNDS DO A FIFTH MORE.",
            "RUNNING THEM OVER DOES HALF AS MUCH AGAIN. HONK.",
            "WHAT YOU DRIVE PULLS A SIXTH HARDER AND GOES A LITTLE FASTER.",
            "FROM A SEAT YOU RELOAD HALF AS FAST AGAIN.",
            "CRASHES COST YOUR CAR HALF AS MUCH.",
            "WHAT YOU DRIVE HOLDS THE ROAD A SIXTH BETTER.",
            "ON WHEELS YOU NEITHER FREEZE NOR RUN DOWN.",
            "WHAT YOU BUILD STANDS UP TO THREE QUARTERS MORE.",
            "EATING WELL LASTS HALF AS LONG AGAIN.",
            "TURRETS YOU PUT UP HIT HALF AS HARD AGAIN. THEY LIKE YOU.",
            "THE COMFORT OF A HOME STAYS WITH YOU TWICE AS LONG.",
            "WHILE THE BLACK IS OVER YOU, YOU DO A QUARTER MORE HARM.",
        ][self as usize]
    }
    /// It does something for friends as well.
    pub fn together(self) -> bool {
        matches!(self, Self::Campfire | Self::Medic | Self::BackToBack | Self::Shotgun | Self::Quartermaster | Self::Anthem | Self::LastOneUp | Self::Roadie)
    }
    /// What it changes and by how much. The older ones are asked for by name where they matter.
    pub fn boost(self) -> Option<(Boost, f32)> {
        Some(match self {
            Self::TightGroup => (Boost::Spread, 0.25),
            Self::PointBlank => (Boost::Close, 0.25),
            Self::SoftShoulder => (Boost::Kick, 0.33),
            Self::Spite => (Boost::Spite, 0.35),
            Self::DeadEye => (Boost::Head, 0.35),
            Self::LongArm => (Boost::Far, 0.25),
            Self::GiantSlayer => (Boost::Great, 0.25),
            Self::BigBang => (Boost::Blast, 0.5),
            Self::HeavyHands => (Boost::Blade, 0.2),
            Self::QuickWrists => (Boost::Effort, 0.33),
            Self::ThickSkull => (Boost::Hide, 0.1),
            Self::SecondHelping => (Boost::KillBreath, 0.33),
            Self::Apron => (Boost::Plate, 0.33),
            Self::IronGuard => (Boost::PlateSoon, 0.5),
            Self::Bloodlust => (Boost::Heat, 0.5),
            Self::Festering => (Boost::BladeTakes, 1.0),
            Self::BigLungs => (Boost::Breath, 0.33),
            Self::ThickBlood => (Boost::Health, 25.0),
            Self::SlowClock => (Boost::Charge, 0.33),
            Self::Regrowth => (Boost::Mends, 1.0),
            Self::CatsFeet => (Boost::Falls, 0.67),
            Self::IronStomach => (Boost::Eats, 0.5),
            Self::Stubborn => (Boost::Lasts, 1.0),
            Self::GraveRobber => (Boost::Graves, 0.33),
            Self::PackMule => (Boost::Carry, 60.0),
            Self::SilverTongue => (Boost::Sells, 0.25),
            Self::Haggler => (Boost::Buys, 0.15),
            Self::SharpEye => (Boost::Luck, 0.5),
            Self::FindersKeepers => (Boost::Pays, 0.33),
            Self::Bookworm => (Boost::Learns, 0.17),
            Self::DeepCupboards => (Boost::Deep, 0.33),
            Self::Sipper => (Boost::Fuel, 0.35),
            Self::CrashDummy => (Boost::Crash, 0.6),
            Self::GreaseMonkey => (Boost::Fixes, 0.5),
            Self::DriveBy => (Boost::Seat, 0.2),
            Self::Bumper => (Boost::Ram, 0.5),
            Self::LeadFoot => (Boost::Power, 0.17),
            Self::NoHands => (Boost::SeatReload, 0.5),
            Self::ThickDoors => (Boost::Doors, 0.5),
            Self::StickyTyres => (Boost::Grip, 0.17),
            Self::Getaway => (Boost::Away, 1.0),
            Self::Mason => (Boost::Builds, 0.75),
            Self::CooksHands => (Boost::Cheer, 0.5),
            Self::GuardDog => (Boost::Turrets, 0.5),
            Self::Hearth => (Boost::Comfort, 1.0),
            Self::NightWatch => (Boost::Black, 0.25),
            _ => return None,
        })
    }

    /// The tree it grows on, and where: how far from the left, and how far from the roots.
    pub fn place(self) -> (Tree, usize, usize) {
        Tree::ALL.into_iter().find_map(|t| t.perks().iter().position(|p| *p == self).map(|n| (t, n % Tree::WIDE, n / Tree::WIDE))).expect("every perk grows on a tree")
    }
    /// Those of which one has to be had first: the ones it hangs on. A root hangs on none.
    pub fn hangs_on(self) -> impl Iterator<Item = Perk> {
        let (tree, across, row) = self.place();
        (0..Tree::WIDE).filter(move |x| row > 0 && x.abs_diff(across) <= 1).map(move |x| tree.perks()[(row.max(1) - 1) * Tree::WIDE + x])
    }
    /// Whether it can be had by whoever has those.
    pub fn is_open(self, has: &[Perk]) -> bool {
        self.place().2 == 0 || self.hangs_on().any(|p| has.contains(&p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perks_are_in_order() {
        for (i, p) in Perk::ALL.iter().enumerate() {
            assert_eq!(*p as usize, i);
            assert!(!p.name().is_empty() && p.about().ends_with('.'));
            // Only those of old are known by name to the rules.
            assert_eq!(p.boost().is_some(), i >= Perk::IN_CORES, "{p:?} does nothing");
        }
        assert!(Perk::Campfire.together() && !Perk::Magpie.together());
    }

    #[test]
    fn every_perk_grows_on_one_tree_and_can_be_reached() {
        for p in Perk::ALL {
            assert_eq!(Tree::ALL.iter().flat_map(|t| t.perks()).filter(|q| **q == p).count(), 1, "{p:?}");
            // From the roots up, one after another.
            let mut has = Vec::new();
            for _ in 0..Tree::HIGH { let (tree, ..) = p.place(); let next: Vec<Perk> = tree.perks().iter().copied().filter(|q| q.is_open(&has)).collect(); has = next }
            assert!(has.contains(&p));
            assert_eq!(p.is_open(&[]), p.place().2 == 0);
        }
    }
}
