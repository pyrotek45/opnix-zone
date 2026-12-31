//! What is worn and carried, and what makes one sword unlike the next: traits, and the
//! things with a name of their own.

use super::{
    arms::{Element, Weapon},
    charms::CHARMS,
    perks::{Perk::*, Perks},
    suits::{self, Suit, Weight},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Slot {
    Shield,
    Coat,
    Cap,
    Gloves,
    Boots,
    Shoulders,
    Cloak,
    Belt,
    Legs,
    Mask,
}

impl Slot {
    pub const COUNT: usize = 10;
    pub const ALL: [Slot; Self::COUNT] = [Slot::Shield, Slot::Coat, Slot::Cap, Slot::Gloves, Slot::Boots, Slot::Shoulders, Slot::Cloak, Slot::Belt, Slot::Legs, Slot::Mask];
    /// Where plain clothes go. Every other place is only for a piece of a suit.
    pub const PLAIN: [Slot; 4] = [Slot::Coat, Slot::Cap, Slot::Gloves, Slot::Boots];

    pub fn name(self) -> &'static str {
        ["SHIELD", "COAT", "CAP", "GLOVES", "BOOTS", "SHOULDERS", "CLOAK", "BELT", "LEGS", "MASK"][self as usize]
    }

    /// What one of this tier is worth by itself.
    pub fn worth(self, tier: i32) -> Vec<(super::perks::Perk, i32)> {
        match self {
            Slot::Shield => vec![(Guard, 6 + tier * 3)],
            Slot::Coat => vec![(Armour, 2 + tier), (Life, tier * 4)],
            Slot::Cap => vec![(Spirit, 1 + tier), (Life, tier * 2)],
            Slot::Gloves => vec![(Might, 1 + tier), (Shake, tier)],
            Slot::Boots => vec![(Breath, 3 + tier * 3)],
            Slot::Shoulders => vec![(Armour, 1 + tier / 3), (Shake, 1 + tier)],
            Slot::Cloak => vec![(Life, 2 + tier), (Mending, 1 + tier / 4)],
            Slot::Belt => vec![(Breath, 2 + tier), (Tonic, 5 + tier)],
            Slot::Legs => vec![(Armour, 1 + tier / 3), (Life, 2 + tier)],
            Slot::Mask => vec![(Lore, 1 + tier), (Clean, 2 + tier / 2)],
        }
    }
}

/// What the other hand can hold beside a shield or a second blade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Held {
    Buckler,
    Tower,
    Torch,
    Book,
    Relic,
}

impl Held {
    pub const ALL: [Held; 5] = [Held::Buckler, Held::Tower, Held::Torch, Held::Book, Held::Relic];

    pub fn name(self) -> &'static str {
        ["BUCKLER", "TOWER SHIELD", "TORCH", "HYMNAL", "SAINT'S HAND"][self as usize]
    }

    pub fn about(self) -> &'static str {
        match self {
            Held::Buckler => "NO BIGGER THAN A PLATE. IT STOPS LITTLE, AND TURNS ANYTHING ASIDE THAT IS MET AT THE RIGHT MOMENT.",
            Held::Tower => "A DOOR WITH A STRAP ON IT. NOTHING COMES THROUGH, AND NOBODY RUNS WITH IT.",
            Held::Torch => "PITCH AND SOMEBODY'S SHIRT. EVERY BLOW OF EITHER HAND BURNS.",
            Held::Book => "SUNG FROM BY PEOPLE WHO KNEW ALL THE WORDS. SPELLS COME EASIER WITH IT OPEN.",
            Held::Relic => "IT IS WARM. IT HOLDS BACK, IF YOU LET IT.",
        }
    }

    pub fn is_shield(self) -> bool {
        matches!(self, Held::Buckler | Held::Tower)
    }

    pub fn worth(self, tier: i32) -> Vec<(super::perks::Perk, i32)> {
        match self {
            Held::Buckler => vec![(Parry, 45 + tier * 3), (Riposte, 10 + tier * 2)],
            Held::Tower => vec![(Guard, 4 + tier * 2), (Bulwark, 30 + tier * 2), (Nimble, -25)],
            Held::Torch => vec![(Burn, 2 + tier / 3), (Oil, 40)],
            Held::Book => vec![(Lore, 14 + tier * 3), (Thrift, 8 + tier)],
            Held::Relic => vec![(Mending, 4 + tier), (Marrow, 2 + tier), (Spirit, 2 + tier)],
        }
    }
}

/// What the tiers are made of, one for each region.
pub const STUFF: [&str; 10] = ["OLD", "IRON", "TARRED", "BRASS", "THORNWOOD", "KILN", "TOWN", "SALT", "ROPEBOUND", "QUIET"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Trait(pub u8);

pub struct TraitFacts {
    pub name: &'static str,
    pub on_arms: bool,
    pub on_worn: bool,
    pub perks: Perks,
}

const fn t(name: &'static str, on_arms: bool, on_worn: bool, perks: Perks) -> TraitFacts {
    TraitFacts { name, on_arms, on_worn, perks }
}

pub static TRAITS: [TraitFacts; 33] = [
    t("KEEN", true, false, &[(Might, 12)]),
    t("QUICK", true, false, &[(Haste, 10)]),
    t("HEAVY", true, false, &[(Shake, 25), (Heavy, 15)]),
    t("BURNING", true, false, &[(Burn, 3)]),
    t("FREEZING", true, false, &[(Chill, 3)]),
    t("WEEPING", true, false, &[(Bleed, 3)]),
    t("TOLLING", true, false, &[(Toll, 3)]),
    t("THIRSTY", true, false, &[(Leech, 1)]),
    t("STEADY", true, true, &[(Ease, 10)]),
    t("PATIENT", true, true, &[(Riposte, 20)]),
    t("CRUEL", true, true, &[(Execute, 15)]),
    t("LUCKY", true, true, &[(Gold, 20), (Find, 1)]),
    t("STOUT", false, true, &[(Life, 12)]),
    t("DEEP", false, true, &[(Spirit, 5)]),
    t("LIGHT", false, true, &[(Nimble, 10), (Stride, 3)]),
    t("THORNED", false, true, &[(Thorns, 40)]),
    t("BRIGHT", false, true, &[(Lore, 10)]),
    t("LISTENING", false, true, &[(Parry, 12), (Clean, 8)]),
    t("HUNGRY", true, false, &[(Feast, 4)]),
    t("SIDELONG", true, true, &[(Backstab, 20)]),
    t("GRUDGING", true, false, &[(Grudge, 15)]),
    t("CROWDED", true, true, &[(Kin, 10)]),
    t("LEADEN", true, false, &[(Heavy, 18), (Shake, 6)]),
    t("SCHOLAR'S", false, true, &[(Thrift, 10)]),
    t("QUICK-TONGUED", false, true, &[(Quicktongue, 15)]),
    t("GRAVE", false, true, &[(Marrow, 5)]),
    t("HEALER'S", false, true, &[(Tonic, 25), (Mending, 2)]),
    t("RESTLESS", true, false, &[(Switch, 25)]),
    t("LEFT-HANDED", true, false, &[(Offhand, 20)]),
    t("BROAD", true, false, &[(Grip, 12)]),
    t("BRACED", false, true, &[(Bulwark, 15), (Guard, 3)]),
    t("PRYING", true, true, &[(Find, 1), (Execute, 8)]),
    t("QUARRELSOME", false, true, &[(Switch, 15), (Offhand, 10)]),
];

impl Trait {
    pub fn facts(self) -> &'static TraitFacts {
        &TRAITS[usize::from(self.0) % TRAITS.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum What {
    Arm(Weapon),
    Worn(Slot),
    Charm(u8),
    Held(Held),
    /// Part of a suit.
    Piece(Suit, Slot),
}

impl What {
    /// Whether the other hand can hold it while the first holds a weapon.
    pub fn fits_off(self) -> bool {
        match self {
            What::Arm(w) => !w.facts().two_hands,
            What::Worn(s) => s == Slot::Shield,
            What::Held(_) => true,
            What::Charm(_) | What::Piece(..) => false,
        }
    }

    /// Where on the body it is worn, if it is worn on the body.
    pub fn slot(self) -> Option<Slot> {
        match self {
            What::Worn(Slot::Shield) | What::Arm(_) | What::Charm(_) | What::Held(_) => None,
            What::Worn(slot) | What::Piece(_, slot) => Some(slot),
        }
    }

    /// How heavy it is to have on. Plain clothes are light.
    pub fn weight(self) -> Option<Weight> {
        match self {
            What::Piece(suit, _) => Some(suit.facts().weight),
            _ => self.slot().map(|_| Weight::Light),
        }
    }
}

/// What state a piece of a suit is in: anything from rubbish to the best there ever was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Quality {
    Wretched,
    Worn,
    Fine,
    Dread,
    /// There is one of it.
    Named,
}

impl Quality {
    pub const ALL: [Quality; 5] = [Quality::Wretched, Quality::Worn, Quality::Fine, Quality::Dread, Quality::Named];

    /// What it is called for it.
    pub fn word(self) -> &'static str {
        ["WRETCHED ", "WORN ", "", "DREAD ", ""][self as usize]
    }

    /// How much of what such a piece should be worth this one is.
    fn share(self) -> f32 {
        [0.6, 0.85, 1.05, 1.35, 1.45][self as usize]
    }
}

/// How well a piece of a suit is made, as those who made it wrote it.
pub fn grade(tier: u8) -> String {
    const STEPS: [(u8, &str); 5] = [(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut left = tier.saturating_add(1);
    let mut out = String::new();
    for (worth, sign) in STEPS {
        while left >= worth {
            out.push_str(sign);
            left -= worth;
        }
    }
    out
}

/// One thing in the pack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    pub id: u32,
    pub what: What,
    pub tier: u8,
    /// Bram's work on it.
    pub plus: u8,
    pub traits: Vec<Trait>,
    pub named: Option<u8>,
    pub fresh: bool,
    /// Marked as not for selling.
    pub kept: bool,
}

pub struct Named {
    pub name: &'static str,
    pub what: What,
    pub tale: &'static str,
    pub perks: Perks,
    /// The region it can be found in, or none: it is given or won, never found.
    pub from: Option<u8>,
}

const fn n(name: &'static str, what: What, from: Option<u8>, perks: Perks, tale: &'static str) -> Named {
    Named { name, what, tale, perks, from }
}
use What::{Arm, Held as Hold, Piece, Worn};

/// Places in [`NAMED`] the story hands out.
pub mod given {
    pub const ORINS_PEN: u8 = 24;
    pub const VALES_BLADE: u8 = 25;
    pub const DROWNED_STAFF: u8 = 26;
    pub const STRAW_CROWN: u8 = 27;
    pub const WHAT_YOU_WERE: u8 = 28;
    pub const MAES_KNIFE: u8 = 29;
    pub const NIGHT_LOG: u8 = 72;
    pub const JOSS_HOOK: u8 = 73;
    pub const RABBIT_BOOK: u8 = 74;
    pub const PRIZE: u8 = 75;
    pub const TAMS_SPADE: u8 = 76;
    pub const LAST_WORD: u8 = 77;
    pub const BOTH_HANDS: u8 = 78;
    pub const FORTY_FIRST: u8 = 79;
    pub const GOOD_PAPER: u8 = 80;
}

pub static NAMED: [Named; 114] = [
    n("SEXTON'S APOLOGY", Arm(Weapon::Mace), Some(1), &[(Shake, 40), (Feast, 5)], "SCRATCHED ON THE HAFT, SMALL: SORRY. SORRY. SORRY."),
    n("THE LONG GOODBYE", Arm(Weapon::Spear), Some(1), &[(Might, 14), (Bleed, 4)], "ROOK'S BROTHER CARRIED IT DOWN. ROOK CARRIED IT HALF WAY BACK."),
    n("HER OTHER SHOE", Worn(Slot::Boots), Some(1), &[(Nimble, 25), (Burst, 1)], "ONE BOOT. IT FITS EITHER FOOT. NOBODY COMES LOOKING."),
    n("WET MATCHES", Arm(Weapon::Lantern), Some(2), &[(Burn, 5), (Wildfire, 1)], "THEY LIGHT UNDER WATER. ONLY UNDER WATER, UNTIL NOW."),
    n("THE FERRYMAN'S SHARE", Worn(Slot::Coat), Some(2), &[(Life, 30), (Gold, 40)], "TWO COINS SEWN IN THE COLLAR, WHERE EYES WOULD BE."),
    n("LOW TIDE", Arm(Weapon::Hooks), Some(2), &[(Chill, 5), (Undertow, 1)], "THEY PULL. THEY HAVE ALWAYS PULLED."),
    n("NINE MINUTES EARLY", Arm(Weapon::Dagger), Some(3), &[(Haste, 22), (Longshadow, 1)], "IT ARRIVES BEFORE YOU DECIDE TO."),
    n("THE STOPPED HAND", Worn(Slot::Gloves), Some(3), &[(Stillness, 1), (Parry, 20)], "A CLOCK'S. THE LONG ONE."),
    n("OVERTIME", Arm(Weapon::Axe), Some(3), &[(Might, 18), (Ease, 25)], "THE WARDEN'S SPARE. IT DOES NOT TIRE, AND NOW NOR DO YOU."),
    n("WINTER ANTLER", Arm(Weapon::Bow), Some(4), &[(Chill, 5), (Backstab, 30)], "STRUNG WITH A SINGLE WHITE HAIR."),
    n("COAT OF WINGS", Worn(Slot::Coat), Some(4), &[(Nimble, 30), (NightEye, 1), (Stride, 8)], "TEN THOUSAND MOTHS AGREED TO THIS. ASK THEM WHY."),
    n("VEX'S EMPTY CHAIR", Worn(Slot::Shield), Some(4), &[(Mirror, 1), (Guard, 20)], "THE SEAT OF IT, ANYWAY. SOMEONE SAT HERE FOR A LONG TIME AND WON."),
    n("THE TENTH BELL", Arm(Weapon::Handbell), Some(5), &[(Echo, 1), (Toll, 5)], "POURED, BROKEN AND BURIED. THEY ONLY EVER TOLD THE TOWN ABOUT NINE."),
    n("KILNHEART", Worn(Slot::Gloves), Some(5), &[(Burn, 5), (Halo, 1)], "YOUR HANDS WILL NEVER BE COLD AGAIN. THINK ABOUT THAT."),
    n("SLAGTOOTH", Arm(Weapon::Greatblade), Some(5), &[(Heavy, 35), (Quake, 1)], "NOBODY FORGED IT. IT WAS WHAT WAS LEFT."),
    n("THE GOOD SCISSORS", Arm(Weapon::Hooks), Some(6), &[(Bleed, 5), (Rhythm, 1)], "FOR CLOTH ONLY. SOMEBODY'S MOTHER IS GOING TO BE FURIOUS."),
    n("SUNDAY CAP", Worn(Slot::Cap), Some(6), &[(Lesson, 25), (Sip, 2)], "WORN ONCE A WEEK FOR FORTY YEARS, AND ONCE MORE."),
    n("A RECEIPT", Worn(Slot::Shield), Some(6), &[(Thorns, 150), (Guard, 10)], "PAID IN FULL. THEY WILL WANT TO SEE IT."),
    n("LOT'S WIFE", Arm(Weapon::Scythe), Some(7), &[(Execute, 40), (Reaper, 1)], "DO NOT LOOK BACK AT WHAT IT CUT."),
    n("THE HIGH NOTE", Arm(Weapon::Staff), Some(7), &[(Lore, 25), (Twin, 1)], "ONLY CHILDREN AND DOGS CAN HEAR IT. AND THEM."),
    n("KNEELING BOOTS", Worn(Slot::Boots), Some(7), &[(Breath, 30), (Mending, 6)], "WORN THROUGH AT THE TOES."),
    n("SLACK ROPE", Worn(Slot::Gloves), Some(8), &[(Unheld, 1), (Haste, 12)], "NINE KNOTS, EACH ONE CUT."),
    n("THE UNRUNG", Arm(Weapon::Sword), Some(8), &[(Might, 20), (Shake, 30), (Softfoot, 1)], "IT MAKES NO SOUND WHEN IT LANDS. NOTHING IT TOUCHES DOES EITHER."),
    n("WHAT THE DARK WORE", Worn(Slot::Coat), Some(9), &[(Armour, 12), (Glass, 1)], "PUT IT ON. THERE. NOW IT HAS SOMEONE."),
    n("ORIN'S PEN", Arm(Weapon::Staff), None, &[(Lore, 30), (Thrift, 25), (Bloodink, 1)], "THE BOOK WAS NEVER BLANK. HE WAS WRITING IN WHAT WAS LEFT."),
    n("THE OTHER VALE", Arm(Weapon::Greatblade), None, &[(Might, 22), (Riposte, 40), (Wrath, 1)], "TWO SISTERS ORDERED TWO SWORDS. ONE WAS NEVER COLLECTED."),
    n("DEBTS OF THE DROWNED", Arm(Weapon::Staff), None, &[(Chill, 5), (Lore, 15), (Undertow, 1)], "EVERY NAME IN THE LEDGER, CARVED SMALLER AND SMALLER."),
    n("STRAW CROWN", Worn(Slot::Cap), None, &[(Might, 15), (Haste, 10), (Clean, 25), (Parry, 25)], "ITCHES. AS IT SHOULD."),
    n("WHAT YOU WERE", Arm(Weapon::Sword), None, &[(Might, 25), (Leech, 2), (Rhythm, 1)], "YOUR OWN SWORD, FROM THE LAST TIME. YOU LEFT IT IN SOMEONE."),
    n("MAE'S KNIFE", Arm(Weapon::Dagger), None, &[(Might, 20), (Riposte, 60), (Clean, 30), (Longshadow, 1)], "FOR CUTTING TONGUES OUT OF BELLS, AND BREAD. MOSTLY BREAD."),
    // Found later: the story's own six stay where they are.
    n("THE LAST NAIL", Arm(Weapon::Dagger), Some(1), &[(Execute, 35), (Marrow, 6)], "IT IS LONGER THAN THE LID IS THICK."),
    n("BORROWED HANDS", Worn(Slot::Gloves), Some(1), &[(Haste, 14), (Kin, 15)], "THEY FIT. THEY HOLD EACH OTHER WHEN YOU TAKE THEM OFF."),
    n("CHILD-CARRIER", Worn(Slot::Coat), Some(1), &[(Shoulder, 1), (Breath, 20), (Life, 15)], "MADE WIDE ACROSS THE BACK. SOMEONE HAS EMBROIDERED ONE SMALL HANDPRINT."),
    n("THE BATHER'S CAP", Worn(Slot::Cap), Some(2), &[(Chill, 3), (Mending, 5)], "STILL WET. IT WAS WET WHEN IT WAS KNITTED."),
    n("ANCHOR", Arm(Weapon::Greatblade), Some(2), &[(Shake, 45), (Undertow, 1), (Stride, -6)], "TAKE IT DOWN WITH YOU. THAT IS WHAT IT IS FOR."),
    n("NET MENDER", Arm(Weapon::Spear), Some(2), &[(Bleed, 5), (Ease, 20)], "SHE CAUGHT ONE OF THEM ONCE. IT ASKED FOR HER BY NAME."),
    n("NINE O'CLOCK", Arm(Weapon::Mace), Some(3), &[(Ninth, 1), (Might, 8)], "COUNT."),
    n("THE LONG HAND", Arm(Weapon::Sword), Some(3), &[(Haste, 12), (Riposte, 35)], "THE SHORT ONE IS IN THE WARDEN."),
    n("GLASS EYES", Worn(Slot::Cap), Some(3), &[(Clean, 25), (Find, 1)], "A PAIR. THEY LOOK AT DIFFERENT THINGS."),
    n("ANSWERS TO DEER", Worn(Slot::Boots), Some(4), &[(Stride, 14), (Softfoot, 1)], "THERE ARE TOES IN THE HOOVES."),
    n("SPLINTERBARK", Arm(Weapon::Bow), Some(4), &[(Bleed, 5), (Haste, 15)], "IT GREW IN THIS SHAPE. IT WAS WAITING FOR A STRING."),
    n("LAMP OF THE LOST", Arm(Weapon::Lantern), Some(4), &[(Blaze, 1), (Oil, 50), (Halo, 1)], "SHE LEFT IT ON FOR THEM. IT IS STILL ON."),
    n("TWICE-POURED", Arm(Weapon::Axe), Some(5), &[(Burn, 4), (Echo, 1)], "THE FIRST TIME IT WAS A CRADLE."),
    n("APRON OF ASH", Worn(Slot::Coat), Some(5), &[(Armour, 10), (Wildfire, 1), (Life, 10)], "THE POCKETS ARE FULL OF BUTTONS. THEY ARE NOT ALL MELTED."),
    n("AUNT'S BEST GLOVES", Worn(Slot::Gloves), Some(6), &[(Quicktongue, 25), (Lore, 15)], "TO THE ELBOW. TO THE SECOND ELBOW."),
    n("TABLE KNIFE", Arm(Weapon::Dagger), Some(6), &[(Leech, 2), (Feast, 6)], "SIX PLACES LAID. FIVE CHAIRS."),
    n("BEDPOST", Arm(Weapon::Mace), Some(6), &[(Might, 16), (Stillness, 1)], "NIGHTS, SCRATCHED IN FIVES. IT GOES ALL THE WAY ROUND."),
    n("OPEN DIAPASON", Arm(Weapon::Handbell), Some(7), &[(Toll, 6), (Knellborn, 1)], "THE LOWEST PIPE. YOU HEAR IT IN YOUR TEETH."),
    n("SALT-STIFF VEIL", Worn(Slot::Cap), Some(7), &[(Lore, 20), (Spirit, 12)], "LIFT IT AND YOU WILL SEE WHY SHE DID NOT."),
    n("NINE HANGINGS", Arm(Weapon::Scythe), Some(8), &[(Reaper, 1), (Might, 14), (Bleed, 3)], "THE HANDLE IS ALL ROPE. SOME OF IT IS WARM."),
    n("LET GO", Worn(Slot::Boots), Some(8), &[(Nimble, 30), (Longshadow, 1)], "THEY WERE FOUND AT THE BOTTOM, SIDE BY SIDE, VERY NEAT."),
    n("GRUDGE", Arm(Weapon::Hooks), Some(8), &[(Grudge, 45), (Haste, 10)], "IT REMEMBERS SO YOU CAN GET ON WITH YOUR LIFE."),
    n("EVERYONE'S COAT", Worn(Slot::Coat), Some(9), &[(Kin, 25), (Life, 25), (Marrow, 8)], "THERE IS ROOM. THERE IS ALWAYS ROOM."),
    n("NIGHT LIGHT", Arm(Weapon::Lantern), Some(9), &[(Blaze, 1), (Lastlight, 1), (Might, 18)], "A SMALL ONE, WITH A RABBIT ON IT. NOTHING HERE WILL GO NEAR IT."),
    // One way to each of these ([`super::deeds`]).
    n("NOT A MARK ON IT", Arm(Weapon::Rapier), None, &[(Clean, 30), (Rhythm, 1), (Might, 18), (Flow, 1)], "NOTHING HAS EVER TOUCHED IT, EITHER."),
    n("WHAT THE TENTH ONE SAID", Arm(Weapon::Maul), None, &[(Thunder, 1), (Toll, 5), (Shake, 40)], "THE CLAPPER OF IT. THERE IS A HAND ROUND THE OTHER END, AND THEN THERE IS YOURS."),
    n("SOMEBODY'S FACE", Worn(Slot::Cap), None, &[(Carrion, 1), (Life, 25), (Find, 2)], "IT WORE THIS ONE ON SUNDAYS. YOU THINK YOU WENT TO SCHOOL WITH THEM."),
    n("LIGHTS OUT", Arm(Weapon::Dagger), None, &[(Blackheart, 1), (NightEye, 1), (Backstab, 40)], "IT WAS PUT INTO YOUR HAND. YOU DID NOT SEE WHO BY."),
    n("THE THIRD TIME", Arm(Weapon::Halberd), None, &[(Ghostblow, 1), (Might, 20)], "ONE FOR WHO IS DEAD. TWO FOR HOW MANY. THREE, AND THEY COME AND LOOK."),
    n("RED HANDS", Worn(Slot::Gloves), None, &[(Leech, 2), (Wrath, 1), (Haste, 12)], "IT WASHES OFF. IT IS BACK BY MORNING."),
    n("SOMEBODY ELSE'S SACK", Hold(Held::Relic), None, &[(Debt, 1), (Gold, 60), (Magnet, 1)], "ONE DOLL. NINE WEDDING RINGS. A DOOR KEY. A TOOTH, WRAPPED IN A NOTE THAT SAYS THANK YOU."),
    n("THE FIFTH ONE'S COAT", Worn(Slot::Coat), None, &[(SecondWind, 1), (Softfoot, 1), (Armour, 8)], "FOUR CARRIED. ONE WAS CARRIED. IT FITS YOU VERY WELL."),
    n("SHUT EYES", Worn(Slot::Cap), None, &[(NightEye, 1), (Blackheart, 1), (Clean, 30)], "A STRIP OF BLACK CLOTH, FOR SOMEBODY WHO WAS TOLD NOT TO LOOK, AND DID NOT."),
    n("ONE RED THREAD", Worn(Slot::Boots), None, &[(Encore, 1), (Nimble, 25), (Wrath, 1)], "TIED ROUND THE LEFT ANKLE. THE OTHER END GOES UP THE STAIR."),
    n("THE POLITE NO", Hold(Held::Buckler), None, &[(Mirror, 1), (Bash, 1), (Parry, 30)], "THANK YOU, BUT NO. THANK YOU, BUT NO. THANK YOU, BUT NO."),
    n("THREE HUNDRED AND ONE", Arm(Weapon::Shortsword), None, &[(Haste, 18), (Ninth, 1), (Switch, 40)], "IT WAS IN THE STRAW THE WHOLE TIME. YOU MUST HAVE HIT IT TWENTY TIMES."),
    n("HER SCARF", Worn(Slot::Coat), None, &[(Carried, 1), (Mending, 8), (Life, 30)], "SOMEONE LEFT IT ON YOU. IT IS STILL WARM FROM THEM. THEY WERE OUT OF BREATH."),
    n("BARE FEET", Worn(Slot::Boots), None, &[(Softfoot, 1), (Stride, 16), (Backstab, 60)], "NOT BOOTS AT ALL. YOU HAVE ONLY REMEMBERED HOW YOU USED TO CROSS THE LANDING AT NIGHT."),
    n("WHAT IS LEFT", Hold(Held::Tower), None, &[(Bulwark, 40), (Thorns, 120), (Life, 40)], "YOU GAVE THE REST AWAY. THIS PART WOULD NOT GO."),
    n("FOUR CORNERS", Arm(Weapon::Greatblade), None, &[(Quake, 1), (Ghostblow, 1), (Heavy, 30)], "SNOW, AND MEAT, AND PAPER, AND PAINT. IT CUTS ALL FOUR."),
    n("HOLLOW BELL", Arm(Weapon::Handbell), None, &[(Echo, 1), (Knellborn, 1), (Thunder, 1)], "SHE CUT THE TONGUE OUT OF THIS ONE HERSELF. IT RINGS ALL THE SAME."),
    n("ALL THE WORDS", Hold(Held::Book), None, &[(Twin, 1), (Lore, 30), (Thrift, 25)], "EVERY STONE ON THE STAIR, IN ORDER. READ LIKE THAT, IT IS A LULLABY."),
    // For those who ran somebody's errand.
    n("NIGHT LOG", Hold(Held::Book), None, &[(Mending, 10), (Lore, 15), (SecondWind, 1)], "TWO O'CLOCK: ASLEEP. THREE O'CLOCK: ASLEEP. FOUR O'CLOCK: ASKED FOR HER FATHER. TOLD HER HE WAS COMING."),
    n("JOSS'S HOOK", Arm(Weapon::Hooks), None, &[(Undertow, 1), (Bleed, 5), (Leech, 2)], "THERE IS A SMALL BOW ON IT. YOU CANNOT BRING YOURSELF TO TAKE IT OFF."),
    n("THE RABBIT WHO STAYED UP", Hold(Held::Book), None, &[(Quicktongue, 35), (Coda, 3), (Spirit, 14)], "AND THE RABBIT SAID: I AM NOT TIRED. I AM NOT EVEN A BIT TIRED."),
    n("PAPER CROWN", Worn(Slot::Cap), None, &[(Lesson, 20), (Clean, 25), (Burst, 1), (Find, 1)], "FIRST PRIZE. IT DOES NOT SAY WHAT FOR."),
    n("TAM'S SPADE", Arm(Weapon::Halberd), None, &[(Execute, 45), (Marrow, 8), (Quake, 1)], "NINE NOTCHES ON THE HANDLE. THEN ONE, A GOOD WAY FURTHER DOWN."),
    n("THE LAST WORD", Arm(Weapon::Mace), None, &[(Shake, 30), (Toll, 5), (Quicktongue, 25)], "A TONGUE, CAST IN IRON. IT IS STILL A LITTLE WET."),
    n("BOTH HANDS", Worn(Slot::Gloves), None, &[(Ready, 40), (Craft, 25), (Might, 8)], "THEY HOLD YOURS FROM THE INSIDE."),
    n("THE FORTY-FIRST LAMP", Arm(Weapon::Lantern), None, &[(Burn, 6), (Beacon, 15), (Oil, 100)], "IT WAS OUTSIDE HER WINDOW. IT WAS NEVER ONCE LET GO OUT."),
    n("A SHEET OF GOOD PAPER", Hold(Held::Book), None, &[(Lore, 30), (Spite, 25), (Thrift, 15)], "EVERY NAME ON IT IS ONE OF YOURS NOW."),
    // Armour somebody was known by.
    n("THE SEXTON'S SHOULDERS", Piece(Suit::Gravewarden, Slot::Shoulders), Some(1), &[(Shake, 30), (Bulwark, 20), (Armour, 4)], "TWO STONES. BOTH HAVE YOUR NAME ON. ONE OF THEM HAS A DATE."),
    n("PIPER'S GRIN", Piece(Suit::Ratcatcher, Slot::Mask), Some(1), &[(Quicktongue, 20), (Gold, 30)], "THE RATS WENT FIRST. HE WAS NOT PAID, SO THEN THE CHILDREN."),
    n("LAST OF THE FORTY", Piece(Suit::Watch, Slot::Cloak), Some(1), &[(Vigil, 20), (SecondWind, 1)], "HE CAME BACK UP. HE SAID THE OTHERS WERE RIGHT BEHIND HIM."),
    n("WEEPING VEIL", Piece(Suit::Mourner, Slot::Mask), Some(2), &[(Lore, 15), (Mending, 6)], "IT IS WET ON THE INSIDE. IT IS ALWAYS WET ON THE INSIDE."),
    n("SOMETHING'S JAW", Piece(Suit::Drowned, Slot::Cap), Some(2), &[(Leech, 2), (Chill, 4)], "IT CLOSES A LITTLE WHEN YOU THINK OF FOOD."),
    n("THE TIDE'S HEM", Piece(Suit::Drowned, Slot::Cloak), Some(2), &[(Undertow, 1), (Nimble, 15)], "IT GOES OUT TWICE A DAY. YOU HAVE TO HOLD ON."),
    n("ELEVENTH RIB", Piece(Suit::Ossuary, Slot::Coat), Some(3), &[(Marrow, 10), (Life, 25)], "COUNT THEM. NOW COUNT YOURS."),
    n("SIX FRIENDS", Piece(Suit::Ossuary, Slot::Belt), Some(3), &[(Kin, 20), (Lesson, 20)], "THEY ALL TALK AT ONCE. ONE OF THEM IS GIVING GOOD ADVICE."),
    n("MINUTE HAND", Piece(Suit::Clockman, Slot::Gloves), Some(3), &[(Haste, 15), (Ninth, 1)], "IT MOVES WHEN YOU ARE NOT USING IT. ONLY EVER FORWARD."),
    n("STOPPED FACE", Piece(Suit::Clockman, Slot::Mask), Some(3), &[(Longshadow, 1), (Parry, 20)], "THREE MINUTES TO. IT IS NOT WRONG, IT IS WAITING."),
    n("THE WHITE HART", Piece(Suit::Stag, Slot::Cap), Some(4), &[(Stride, 12), (Execute, 30)], "TWELVE POINTS. THERE WERE THIRTEEN WHEN YOU PUT IT ON."),
    n("ALL HIS CHILDREN", Piece(Suit::Crowfather, Slot::Cloak), Some(4), &[(Burst, 1), (Nimble, 25)], "SOME OF THE FEATHERS ARE STILL BREATHING."),
    n("UNCOOLED", Piece(Suit::Kilnborn, Slot::Coat), Some(5), &[(Thorns, 120), (Pyre, 1), (Armour, 6)], "THERE IS A HAND-PRINT IN THE FRONT OF IT. FROM THE INSIDE."),
    n("HORNS OF THE FIRST POURING", Piece(Suit::Kilnborn, Slot::Cap), Some(5), &[(Burn, 5), (Heavy, 25)], "THE MOULD WAS FOR A BELL. SOMETHING IN IT DISAGREED."),
    n("LITTLE PEAL", Piece(Suit::Bellfounder, Slot::Belt), Some(5), &[(Toll, 4), (Knellborn, 1)], "NINE OF THEM, NO BIGGER THAN THIMBLES. THEY ANSWER THE BIG ONES."),
    n("PRIME CUTS", Piece(Suit::Butcher, Slot::Coat), Some(6), &[(Bleed, 5), (Feast, 6)], "THERE IS A DOTTED LINE ON THE FRONT. IT GOES ALL THE WAY ROUND."),
    n("THE LONG SMILE", Piece(Suit::Hanged, Slot::Mask), Some(6), &[(Spite, 20), (Clean, 25)], "SOMEBODY STARTED AT ONE CORNER AND DID NOT WANT TO STOP."),
    n("SAINT ELSE", Piece(Suit::Saint, Slot::Cap), Some(7), &[(Beacon, 12), (Spirit, 14), (Halo, 1)], "NOBODY REMEMBERS WHOSE. EVERYBODY REMEMBERS THE LIGHT."),
    n("KNEELERS", Piece(Suit::Saint, Slot::Legs), Some(7), &[(Mending, 8), (Life, 20)], "WORN THROUGH TO THE BONE, AND THEN SOME WAY INTO THAT."),
    n("ARTERY", Piece(Suit::Redhand, Slot::Cloak), Some(7), &[(Leech, 3), (Lastblood, 1)], "IT WAS WHITE. YOU CAN STILL SEE, HIGH UP, BETWEEN THE SHOULDERS."),
    n("THE LEFT ONE", Piece(Suit::Redhand, Slot::Gloves), Some(8), &[(Wrath, 1), (Might, 14)], "IT DID NOT KNOW WHAT THE OTHER ONE WAS DOING. IT SAYS."),
    n("NINE KNOTS", Piece(Suit::Hanged, Slot::Shoulders), Some(8), &[(Unheld, 1), (Nimble, 20), (Flow, 1)], "HE CAN SHOW YOU HOW TO GET OUT OF ALL OF THEM BUT ONE."),
    n("NOBODY'S CROWN", Piece(Suit::Quiet, Slot::Cap), Some(9), &[(Might, 20), (Reaper, 1), (Glass, 1)], "THERE IS A KINGDOM. YOU ARE STANDING IN ALL OF IT."),
    n("THE WEIGHT OF IT", Piece(Suit::Quiet, Slot::Shoulders), Some(9), &[(Armour, 10), (Quake, 1), (Stride, -4)], "SOMEBODY HAS TO CARRY IT. LOOK HOW WELL IT FITS."),
    // Won on the endless vigil ([`super::vows`]), in the order of its goals.
    n("WE WERE ALL THERE", Hold(Held::Relic), None, &[(Kin, 25), (Rally, 4), (Shoulder, 1)], "A LOCK OF HAIR FROM EACH OF YOU, IN ONE KNOT. NOBODY REMEMBERS CUTTING IT."),
    n("NOT ONCE", Worn(Slot::Boots), None, &[(Rhythm, 1), (Nimble, 30), (Longshadow, 1)], "THERE IS NO MARK ON THEM. THERE IS NO MARK UNDER THEM, EITHER."),
    n("NO TIME FOR THAT", Worn(Slot::Gloves), None, &[(Haste, 20), (Reaper, 1), (Stride, 8)], "THE FINGERS ARE ALREADY MOVING WHEN YOU PUT THEM ON."),
    n("EMPTY HANDS", Hold(Held::Buckler), None, &[(Parry, 30), (Riposte, 50), (Bash, 1)], "IT OFFERED. YOU SAID NO. IT GAVE YOU THIS FOR THAT."),
    n("THE TWO HUNDREDTH", Arm(Weapon::Axe), None, &[(Carrion, 1), (Bleed, 6), (Feast, 6)], "THE NOTCHES GO ROUND TWICE. THE LAST ONE IS STILL WET."),
    n("THE LONG WATCH", Arm(Weapon::Halberd), None, &[(Thunder, 1), (Might, 22), (Execute, 35)], "WHOEVER HOLDS IT IS ON DUTY. NOBODY HAS EVER BEEN RELIEVED."),
    n("COAT OF NO MOON", Worn(Slot::Coat), None, &[(Unbroken, 1), (Armour, 9), (Life, 35)], "HOLD IT UP TO THE LAMP. NOTHING. THE LAMP IS A LITTLE DIMMER."),
    n("THE CROWN DOWNSTAIRS", Worn(Slot::Cap), None, &[(Encore, 1), (Blackheart, 1), (Might, 20), (Life, 25)], "THERE IS A THRONE, A LONG WAY DOWN. IT HAS BEEN EMPTY SINCE YOU PUT THIS ON."),
    n("BOTTOMLESS", Arm(Weapon::Greatblade), None, &[(Ghostblow, 1), (Quake, 1), (Leech, 4), (Might, 28)], "DROP A STONE ALONG THE EDGE OF IT AND LISTEN. KEEP LISTENING."),
];

/// As good as anything is ever made, how often the forge betters a thing, and how many traits one has.
pub const MOST_TIER: u8 = 30;
pub const MOST_PLUS: u8 = 9;
pub const MOST_TRAITS: usize = 3;

/// What something plain of a tier is worth.
fn plain_worth(tier: f32) -> f32 {
    let t = tier + 1.0;
    12.0 * t * t + 18.0 * t
}

/// What a lucky find on a floor is worth on the average to somebody who buys, and rather more:
/// no gamble that costs this can be lived on.
pub fn worth_of_luck(floor: u16) -> u32 {
    const RATHER_MORE: f32 = 1.2;
    let tier = f32::from(floor.max(1) - 1) / 3.0 + 0.5;
    (plain_worth(tier.min(f32::from(MOST_TIER))) * RATHER_MORE) as u32
}

impl Thing {
    /// The same, as far as there can be such a thing. For what another machine says there is.
    pub fn made_sound(mut self) -> Self {
        if let What::Charm(c) = &mut self.what {
            *c %= CHARMS.len() as u8;
        }
        // Suits have no shields.
        if matches!(self.what, What::Piece(_, Slot::Shield)) {
            self.what = What::Worn(Slot::Shield);
        }
        self.tier = self.tier.min(MOST_TIER);
        self.plus = self.plus.min(MOST_PLUS);
        self.traits.retain(|t| usize::from(t.0) < TRAITS.len());
        self.traits.truncate(MOST_TRAITS);
        self.named = self.named.filter(|n| usize::from(*n) < NAMED.len());
        self
    }

    pub fn name(&self) -> String {
        let plus = if self.plus > 0 { format!(" +{}", self.plus) } else { String::new() };
        if let Some(named) = self.named {
            return format!("{}{plus}", NAMED[usize::from(named) % NAMED.len()].name);
        }
        let stuff = STUFF[usize::from(self.tier).min(STUFF.len() - 1)];
        let first = self.traits.first().map_or(String::new(), |t| format!("{} ", t.facts().name));
        match self.what {
            What::Arm(w) => format!("{first}{stuff} {}{plus}", w.facts().name),
            What::Worn(s) => format!("{first}{stuff} {}{plus}", s.name()),
            What::Held(h) => format!("{first}{stuff} {}{plus}", h.name()),
            What::Piece(suit, slot) => format!("{}{} {}{plus}", self.quality().word(), suit.piece(slot), grade(self.tier)),
            What::Charm(c) => CHARMS[usize::from(c) % CHARMS.len()].name.into(),
        }
    }

    pub fn about(&self) -> &'static str {
        match (self.named, self.what) {
            (Some(named), _) => NAMED[usize::from(named) % NAMED.len()].tale,
            (_, What::Arm(w)) => w.facts().about,
            (_, What::Charm(c)) => CHARMS[usize::from(c) % CHARMS.len()].about,
            (_, What::Held(h)) => h.about(),
            (_, What::Piece(suit, _)) => suit.facts().about,
            _ => "",
        }
    }

    /// 0 plain, 1 one trait, 2 two, 3 three, 4 a name of its own.
    pub fn rarity(&self) -> u8 {
        if self.named.is_some() || matches!(self.what, What::Charm(_)) { 4 } else { self.traits.len().min(3) as u8 }
    }

    pub fn quality(&self) -> Quality {
        Quality::ALL[usize::from(self.rarity()).min(Quality::ALL.len() - 1)]
    }

    /// Tier with Bram's work on it.
    pub fn strength(&self) -> f32 {
        f32::from(self.tier) + f32::from(self.plus) * 0.34
    }

    /// A weapon's harm for each blow, before whoever swings it.
    pub fn harm(&self) -> f32 {
        if let What::Arm(w) = self.what { w.facts().harm * (1.0 + 0.24 * self.strength()) } else { 0.0 }
    }

    /// Harm for each second of swinging it, for telling one weapon from another.
    pub fn pace(&self) -> f32 {
        let What::Arm(w) = self.what else { return 0.0 };
        let f = w.facts();
        let string: f32 = f.string.iter().map(|b| b.harm).sum();
        let time: f32 = f.string.iter().map(|b| f.wind * b.wind + f.rest * b.rest * 0.55).sum();
        self.harm() * string / time
    }

    /// What it does to whatever it hits, so plainly that it can be seen on it from across a room.
    pub fn element(&self) -> Element {
        if let What::Arm(w) = self.what && w.facts().element != Element::None {
            return w.facts().element;
        }
        if !matches!(self.what, What::Arm(_) | What::Held(_)) {
            return Element::None;
        }
        let perks = self.perks();
        let of = |p: super::perks::Perk| perks.iter().filter(|(k, _)| *k == p).map(|(_, n)| *n).sum::<i32>();
        [(of(Burn), Element::Fire), (of(Chill), Element::Frost), (of(Toll), Element::Toll), (of(Bleed), Element::Blood)].into_iter().filter(|(n, _)| *n > 0).max_by_key(|(n, _)| *n).map_or(Element::None, |(_, e)| e)
    }

    pub fn perks(&self) -> Vec<(super::perks::Perk, i32)> {
        let mut all = match self.what {
            What::Worn(slot) => slot.worth(i32::from(self.tier) + i32::from(self.plus) / 2),
            What::Charm(c) => CHARMS[usize::from(c) % CHARMS.len()].perks.to_vec(),
            What::Held(h) => h.worth(i32::from(self.tier) + i32::from(self.plus) / 2),
            What::Piece(suit, slot) => suits::worth(slot, suit.facts().weight, i32::from(self.tier) + i32::from(self.plus) / 2, self.quality().share()),
            What::Arm(_) => Vec::new(),
        };
        all.extend(self.traits.iter().flat_map(|t| t.facts().perks.iter().copied()));
        if let Some(named) = self.named {
            all.extend_from_slice(NAMED[usize::from(named) % NAMED.len()].perks);
        }
        // What it does twice over is said once.
        let mut sums: Vec<(super::perks::Perk, i32)> = Vec::with_capacity(all.len());
        for (perk, amount) in all {
            match sums.iter_mut().find(|(p, _)| *p == perk) {
                Some((_, sum)) => *sum += amount,
                None => sums.push((perk, amount)),
            }
        }
        sums
    }

    pub fn price(&self) -> u32 {
        let tier = u32::from(self.tier) + 1;
        let base = 12 * tier * tier + 18 * tier;
        base * (1 + u32::from(self.rarity())) + u32::from(self.plus) * 20 * tier
    }
}

/// Things that are used up. Kept as a count each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Use {
    Tonic,
    Cordial,
    Oil,
    Bread,
    Bellcord,
    Firepot,
    Saltbag,
    Whistle,
    /// A way up to the town that stays open behind whoever takes it.
    Portal,
}

impl Use {
    pub const ALL: [Use; 9] = [Use::Tonic, Use::Cordial, Use::Oil, Use::Bread, Use::Bellcord, Use::Firepot, Use::Saltbag, Use::Whistle, Use::Portal];

    /// Name, what it does, its price on the first floor, how many can be carried.
    pub fn facts(self) -> (&'static str, &'static str, u32, u8) {
        match self {
            Use::Tonic => ("TONIC", "HEALS 45% OF ALL LIFE. TAKES A MOMENT TO DRINK.", 25, 8),
            Use::Cordial => ("BLUE CORDIAL", "BRINGS BACK 60% OF ALL SPIRIT.", 30, 6),
            Use::Oil => ("LAMP OIL", "FILLS THE LAMP HALF WAY.", 12, 6),
            Use::Bread => ("NESS'S BREAD", "BREATH RETURNS TWICE AS FAST FOR A MINUTE, AND SOME LIFE WITH IT.", 18, 6),
            Use::Bellcord => ("BELLCORD", "PULL IT, AND WAKE AT THE WELL. EVERYTHING COMES WITH YOU.", 60, 3),
            Use::Firepot => ("FIREPOT", "THROW IT. THE FLOOR BURNS WHERE IT BREAKS.", 22, 9),
            Use::Saltbag => ("BAG OF SALT", "A HANDFUL AT YOUR FEET. NOTHING DEAD CAN STAND IT.", 28, 5),
            Use::Whistle => ("TIN WHISTLE", "EVERYTHING NEAR COMES TO LOOK. OR EVERYTHING FAR AWAY LEAVES YOU ALONE.", 15, 5),
            Use::Portal => ("SCROLL OF THE OPEN DOOR", "READ IT AND A DOOR OPENS IN THE AIR. ANYONE CAN STEP THROUGH TO THE TOWN, EVEN WITH SOMETHING AFTER THEM, AND BACK AGAIN TO THE SAME SPOT.", 75, 4),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From here on they are found again, and not given.
    const FOUND_AGAIN: usize = 81;

    #[test]
    fn the_things_the_story_gives_are_where_it_looks_for_them() {
        let name = |i: u8| NAMED[usize::from(i)].name;
        assert_eq!(name(given::ORINS_PEN), "ORIN'S PEN");
        assert_eq!(name(given::VALES_BLADE), "THE OTHER VALE");
        assert_eq!(name(given::DROWNED_STAFF), "DEBTS OF THE DROWNED");
        assert_eq!(name(given::STRAW_CROWN), "STRAW CROWN");
        assert_eq!(name(given::WHAT_YOU_WERE), "WHAT YOU WERE");
        assert_eq!(name(given::MAES_KNIFE), "MAE'S KNIFE");
        assert!(NAMED.iter().enumerate().all(|(i, n)| n.from.is_none() == ((24..30).contains(&i) || (54..FOUND_AGAIN).contains(&i) || i >= usize::from(super::super::vows::FIRST_THING))));
    }
}
