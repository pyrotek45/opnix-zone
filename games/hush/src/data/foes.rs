//! What walks the stair. A foe's strength is written in fights, not points: how many plain
//! hits it takes and what share of a delver's life a blow of its costs, both at its own
//! depth. So a rattlebone on the first floor and one far down are the same fight.

pub use oz_core::body::Body;
use super::arms::Element;
use serde::{Deserialize, Serialize};

pub use oz_engine::omens::Omen;

/// One thing a foe does from one wind-up. The order never changes, so it can be learned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub omen: Omen,
    /// Seconds from the mark to the blow.
    pub wind: f32,
    /// Metres the blow reaches, and how far it carries the foe.
    pub reach: f32,
    pub step: f32,
    /// Of the foe's own harm.
    pub harm: f32,
    /// Blows that follow at once, each this many seconds after the one before.
    pub then: &'static [(Omen, f32)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Missile {
    Arrow,
    Wisp,
    Spark,
    Coal,
    Note,
    Salt,
    Dust,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Able {
    /// Gets up again once, unless the last blow of a string or a heavy one ends it.
    Rises,
    Throws(Missile),
    /// Keeps this far away.
    Shy(f32),
    Flies,
    /// Its blows drink the lamp.
    Douses,
    /// Goes under, and comes up beside you.
    Dives,
    /// Plain blows from the front ring off its shell.
    Shelled,
    /// Stone while it is looked at.
    Stone,
    /// Looks like something else until it is touched.
    Hides,
    /// Heals the others.
    Mends,
    /// Wakes everything near.
    Calls,
    /// Goes off when it dies.
    Bursts,
    /// Steps through the dark.
    Blinks,
    /// Takes gold, and runs with it.
    Steals,
    /// Its blows keep the time of the weapon in your hand.
    Copies,
    /// Its blows hold the feet.
    Roots,
    /// Two small ones come out of it.
    Splits,
    /// Turns aside what it can see coming: hit it after its own blow, or behind.
    Fences,
    /// Never marks its blows.
    Silent,
    /// Brings up others as the fight goes on.
    Rings(Kind),
    /// Puts out the lamp in the last part of the fight.
    Darkens,
    /// Dodges.
    Dodges,
    /// Sets the floor on fire.
    Kindles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Kind {
    Straw,
    Rattlebone, BoneArcher, GraveMoth, Ghoul,
    Drownling, EelWisp, Shellguard, LampEater,
    CogHound, BrassSentry, SparkMite, Chimer,
    Bramblewolf, DustNurse, OwlKnight, Rootsnare,
    SlagHulk, CinderImp, BellowsMan, Mouldling,
    Sleepwalker, Neighbour, Taxman, Lamplighter,
    SaltNun, Hymnal, Choirling, PillarSaint,
    Ropejack, Gargoyle, Clapper, Tongueless,
    Hushling, Nothing, LateShadow,
    Pallbearer, Candlewight, HollowSquire, Stillstone, HungryChest,
    Choirless, Ferrywife, Hourwarden, LanternStag, Bellfounder, OtherHesk, Choirmother, Mae, FirstSleeper,
    Miremaw, FifthDelver, StrawKing,
    // Found later. New ones go last: saves count them by place.
    Handful, Veil, LateGuest, NotADeer, PouringTick, LongAunt, Organist, Spinster, Everyone, UnmadeBed, Piggyback,
    // The places aside, their guardians, and two that go where they like.
    RimeWalker, HarnessDog, Drifter, Molar, Swallowed, BellTongue, Blot, Reader, Bookworm, Tumbler, TwinCalf, BalloonMan,
    NightNurse, SwallowedWord, KeeperOfNames, Ringmaster, TenthBell, Collector,
}

pub struct Facts {
    pub name: &'static str,
    pub body: Body,
    /// Plain hits to end it, and the share of all life one plain blow of its takes (percent).
    pub hits: f32,
    pub bite: f32,
    /// What must be broken before it reels.
    pub sturdy: f32,
    /// Metres a second, metres across, metres tall.
    pub pace: f32,
    pub wide: f32,
    pub tall: f32,
    pub weak: Element,
    pub able: &'static [Able],
    /// Three lists for a guardian, one for each part of its fight; the rest use the first.
    pub moves: [&'static [Move]; 3],
    /// Seconds it stands open after its blows.
    pub open: f32,
    /// What beats it, for the book of foes.
    pub beaten: &'static str,
}

/// A move told by a white ring, so many seconds before it lands: a shield stops it.
const fn ring(wind: f32) -> Move {
    Move::told(Ring, wind)
}
/// A red diamond goes through a shield.
const fn diamond(wind: f32) -> Move {
    Move::told(Diamond, wind)
}
/// An orange triangle hits all round.
const fn triangle(wind: f32) -> Move {
    Move::told(Triangle, wind)
}
/// A blue dart flies.
const fn dart(wind: f32) -> Move {
    Move::told(Dart, wind)
}

impl Move {
    const fn told(omen: Omen, wind: f32) -> Self {
        Self { omen, wind, reach: 2.1, step: 0.0, harm: 1.0, then: &[] }
    }
    /// Metres it reaches.
    const fn reach(self, reach: f32) -> Self {
        Self { reach, ..self }
    }
    /// Metres they come forward with it.
    const fn step(self, step: f32) -> Self {
        Self { step, ..self }
    }
    /// The share of their bite it does.
    const fn harm(self, harm: f32) -> Self {
        Self { harm, ..self }
    }
    /// What follows it, and how many seconds after.
    const fn then(self, then: &'static [(Omen, f32)]) -> Self {
        Self { then, ..self }
    }
}

use Able::*;
use Omen::{Dart, Diamond, Ring, Triangle};

const HIT: Move = ring(0.62).reach(2.1).step(0.8);
const PAIR: Move = ring(0.60).reach(2.1).step(0.8).harm(0.8).then(&[(Ring, 0.50)]);

const FOE: Facts = Facts {
    name: "", body: Body::Man, hits: 4.0, bite: 16.0, sturdy: 3.0, pace: 2.6, wide: 0.45, tall: 1.8, weak: Element::None,
    able: &[], moves: [&[HIT, PAIR], &[], &[]], open: 0.75, beaten: "",
};
const LORD: Facts = Facts { hits: 60.0, bite: 22.0, sturdy: 16.0, pace: 3.0, wide: 0.8, tall: 2.8, open: 1.0, ..FOE };

static FACTS: [Facts; 82] = [
    Facts { name: "STRAW WARDEN", hits: 9999.0, bite: 0.0, pace: 0.0, sturdy: 6.0,
        moves: [&[ring(0.9).reach(2.2), diamond(0.9).reach(2.2), ring(0.8).reach(2.2).then(&[(Ring, 0.6)])], &[], &[]], beaten: "IT WILL NOT MIND.", ..FOE },
    // Bone Crypt.
    Facts { name: "RATTLEBONE", hits: 3.5, weak: Element::Toll, able: &[Rises], beaten: "FINISH IT WITH THE LAST BLOW OF A STRING OR A HEAVY ONE, OR IT GETS UP AGAIN.", ..FOE },
    Facts { name: "BONE ARCHER", hits: 2.6, bite: 12.0, pace: 2.4, able: &[Throws(Missile::Arrow), Shy(8.0)],
        moves: [&[dart(0.8).reach(18.0), dart(0.8).reach(18.0), dart(0.9).reach(18.0).harm(0.8).then(&[(Dart, 0.35)])], &[], &[]], beaten: "SIDESTEP THE ARROW, NOT THE ARCHER. IT RUNS OUT OF ROOM.", ..FOE },
    Facts { name: "GRAVE MOTH", body: Body::Moth, hits: 1.6, bite: 9.0, sturdy: 1.0, pace: 4.2, wide: 0.4, tall: 1.6, weak: Element::Fire, able: &[Flies, Douses],
        moves: [&[diamond(0.5).reach(1.7).step(1.6)], &[], &[]], open: 0.9, beaten: "IT WANTS THE LAMP. LET IT COME, STEP ASIDE, SWAT IT." },
    Facts { name: "GHOUL", hits: 4.2, bite: 14.0, pace: 3.9, weak: Element::Fire,
        moves: [&[ring(0.45).reach(2.0).step(1.2).harm(0.8).then(&[(Ring, 0.42)]), ring(0.45).reach(2.0).step(1.2).harm(0.8).then(&[(Ring, 0.42)]), ring(0.45).reach(2.0).step(1.2).harm(0.8).then(&[(Ring, 0.88)])], &[], &[]], beaten: "QUICK, QUICK. QUICK, QUICK. QUICK, AND LATE.", ..FOE },
    // Drowned Halls.
    Facts { name: "DROWNLING", hits: 4.5, bite: 18.0, pace: 2.2, weak: Element::Fire, able: &[Dives],
        moves: [&[diamond(0.75).reach(2.2).step(1.0), ring(0.6).reach(2.1).step(0.6).harm(0.7).then(&[(Diamond, 0.62)])], &[], &[]], beaten: "A SLAP, AND THEN THE HAND STAYS. DODGE THE HAND.", ..FOE },
    Facts { name: "EEL WISP", body: Body::Wisp, hits: 2.2, bite: 12.0, sturdy: 1.0, pace: 3.2, wide: 0.35, tall: 1.5, weak: Element::Frost, able: &[Flies, Throws(Missile::Wisp), Shy(6.0)],
        moves: [&[dart(0.7).reach(14.0).then(&[(Dart, 0.4)]), dart(0.7).reach(14.0)], &[], &[]], beaten: "TWO, THEN ONE. CLOSE ON IT AFTER THE ONE.", ..FOE },
    Facts { name: "SHELLGUARD", body: Body::Crab, hits: 6.0, bite: 20.0, sturdy: 5.0, pace: 1.8, wide: 0.75, tall: 1.4, weak: Element::Toll, able: &[Shelled],
        moves: [&[HIT, ring(0.7).reach(2.3).step(0.6).harm(0.9).then(&[(Ring, 0.66)]), triangle(0.95).reach(3.2).harm(1.1)], &[], &[]], open: 1.0, beaten: "ITS FRONT IS ALL SHELL. HEAVY BLOWS CRACK IT. SO DOES WALKING ROUND." },
    Facts { name: "LAMP EATER", body: Body::Robe, hits: 4.0, bite: 14.0, pace: 2.8, tall: 2.2, weak: Element::Light, able: &[Douses, Shy(3.5)],
        moves: [&[diamond(0.8).reach(2.6).step(1.6).harm(0.8), HIT], &[], &[]], beaten: "FED ON YOUR LIGHT IT GETS QUICKER. TURN THE LAMP DOWN, OR BE QUICKER.", ..FOE },
    // Vault of Stopped Clocks.
    Facts { name: "COG HOUND", body: Body::Beast, hits: 4.0, bite: 16.0, pace: 4.8, wide: 0.55, tall: 1.1, weak: Element::Toll,
        moves: [&[diamond(0.6).reach(2.6).step(3.0), ring(0.45).reach(2.0).step(0.8).harm(0.7).then(&[(Ring, 0.36)])], &[], &[]], beaten: "IT LEAPS STRAIGHT. BE BESIDE THE LINE.", ..FOE },
    Facts { name: "BRASS SENTRY", hits: 6.5, bite: 22.0, sturdy: 6.0, pace: 1.9, wide: 0.6, tall: 2.1, weak: Element::Frost, able: &[Fences],
        moves: [&[ring(0.75).reach(2.8).step(0.8), ring(0.75).reach(2.8).step(0.8).harm(0.8).then(&[(Ring, 0.55), (Ring, 0.45)]), diamond(0.85).reach(3.2).step(1.4).harm(1.1)], &[], &[]], open: 1.0, beaten: "IT PARRIES WHAT IT SEES. LET IT SWING FIRST.", ..FOE },
    Facts { name: "SPARK MITE", body: Body::Crab, hits: 1.2, bite: 10.0, sturdy: 1.0, pace: 4.4, wide: 0.3, tall: 0.5, weak: Element::Frost, able: &[Bursts],
        moves: [&[ring(0.4).reach(1.6).step(1.0).harm(0.8)], &[], &[]], beaten: "IT GOES OFF WHEN IT DIES. LET ITS FRIENDS BE NEAR.", ..FOE },
    Facts { name: "CHIMER", body: Body::Robe, hits: 3.2, bite: 12.0, pace: 2.2, tall: 2.2, weak: Element::Fire, able: &[Calls, Throws(Missile::Note), Shy(8.0)],
        moves: [&[dart(0.75).reach(16.0).harm(0.9), triangle(1.1).reach(4.0).harm(0.8)], &[], &[]], beaten: "IT WAKES THE FLOOR. IT GOES FIRST.", ..FOE },
    // Mothwood.
    Facts { name: "BRAMBLEWOLF", body: Body::Beast, hits: 4.5, bite: 17.0, pace: 5.0, wide: 0.55, tall: 1.2, weak: Element::Fire, able: &[Dodges],
        moves: [&[ring(0.45).reach(2.0).step(1.2).harm(0.8).then(&[(Diamond, 0.7)]), diamond(0.6).reach(2.8).step(3.4)], &[], &[]], beaten: "THEY CIRCLE. THE ONE YOU CANNOT SEE IS THE ONE THAT BITES.", ..FOE },
    Facts { name: "DUST NURSE", body: Body::Moth, hits: 3.0, bite: 9.0, pace: 3.0, wide: 0.5, tall: 2.0, weak: Element::Fire, able: &[Flies, Mends, Throws(Missile::Dust), Shy(9.0)],
        moves: [&[dart(0.9).reach(14.0)], &[], &[]], beaten: "SHE PUTS THEM BACK TOGETHER. SHE GOES FIRST.", ..FOE },
    Facts { name: "OWL KNIGHT", hits: 6.0, bite: 20.0, sturdy: 5.0, pace: 3.0, tall: 2.1, weak: Element::Toll, able: &[Fences, Dodges],
        moves: [&[ring(0.55).reach(2.7).step(1.0).harm(0.9).then(&[(Ring, 0.45)]), diamond(0.8).reach(3.2).step(2.0).harm(1.1), ring(0.55).reach(2.7).step(1.0).harm(0.7).then(&[(Ring, 0.38), (Diamond, 0.8)])], &[], &[]], beaten: "ITS HEAD TURNS ALL THE WAY ROUND. ITS FEET DO NOT.", ..FOE },
    Facts { name: "ROOTSNARE", body: Body::Crab, hits: 5.0, bite: 14.0, sturdy: 4.0, pace: 1.3, wide: 0.7, tall: 1.6, weak: Element::Fire, able: &[Roots, Hides],
        moves: [&[diamond(0.8).reach(4.2).harm(0.8), triangle(1.0).reach(3.4)], &[], &[]], open: 1.1, beaten: "NOT EVERY STUMP IS A STUMP. BURN THE ONES THAT BREATHE." },
    // The Kilns.
    Facts { name: "SLAG HULK", hits: 9.0, bite: 28.0, sturdy: 8.0, pace: 1.7, wide: 0.8, tall: 2.6, weak: Element::Frost, able: &[Kindles],
        moves: [&[ring(0.95).reach(3.0).step(0.8), triangle(1.15).reach(4.2).harm(1.1), ring(0.9).reach(3.0).step(0.8).harm(0.8).then(&[(Triangle, 0.9)])], &[], &[]], open: 1.3, beaten: "IT IS SLOW, AND THEN IT IS NOT YOUR PROBLEM ANY MORE. TAKE YOUR TIME.", ..FOE },
    Facts { name: "CINDER IMP", hits: 2.4, bite: 12.0, sturdy: 1.5, pace: 4.4, wide: 0.35, tall: 1.1, weak: Element::Frost, able: &[Throws(Missile::Coal), Shy(5.0), Dodges],
        moves: [&[dart(0.55).reach(14.0), ring(0.4).reach(1.9).step(1.4).harm(0.8)], &[], &[]], beaten: "IT THROWS, IT LAUGHS, IT STANDS STILL TO LAUGH.", ..FOE },
    Facts { name: "BELLOWS-MAN", hits: 5.0, bite: 16.0, sturdy: 4.0, pace: 2.0, wide: 0.6, tall: 2.0, weak: Element::Blood, able: &[Kindles, Bursts],
        moves: [&[diamond(0.9).reach(5.5).harm(0.9).then(&[(Diamond, 0.5)]), HIT], &[], &[]], beaten: "HE BREATHES IN FOR A LONG TIME. THAT IS WHEN.", ..FOE },
    Facts { name: "MOULDLING", hits: 3.6, bite: 14.0, pace: 2.8, weak: Element::Toll, able: &[Splits],
        moves: [&[HIT, PAIR, diamond(0.7).reach(2.3).step(1.2)], &[], &[]], beaten: "IT WAS POURED IN TWO HALVES. BOTH OF THEM REMEMBER.", ..FOE },
    // Lowmarch Below.
    Facts { name: "SLEEPWALKER", hits: 4.4, bite: 18.0, pace: 1.6, weak: Element::Toll, able: &[Rises],
        moves: [&[diamond(0.9).reach(2.2).step(0.8), ring(0.5).reach(2.1).step(0.8).harm(0.8).then(&[(Ring, 1.0)])], &[], &[]], beaten: "THEY DO NOT KNOW THEY ARE HITTING YOU.", ..FOE },
    Facts { name: "NEIGHBOUR", hits: 4.4, bite: 18.0, pace: 3.2, able: &[Copies],
        moves: [&[HIT, PAIR, ring(0.6).reach(2.2).step(0.8).harm(0.8).then(&[(Ring, 0.4), (Ring, 0.4)])], &[], &[]], beaten: "THEY WATCHED YOU TRAIN. THEY SWING WHAT YOU SWING.", ..FOE },
    Facts { name: "TAXMAN", body: Body::Robe, hits: 4.0, bite: 8.0, pace: 4.0, tall: 2.1, able: &[Steals, Blinks],
        moves: [&[diamond(0.6).reach(2.3).step(1.6)], &[], &[]], beaten: "HE TAKES A TENTH AND LEAVES. CATCH HIM AND TAKE IT ALL BACK.", ..FOE },
    Facts { name: "LAMPLIGHTER", hits: 5.6, bite: 19.0, sturdy: 4.0, pace: 2.6, tall: 2.2, weak: Element::Frost, able: &[Kindles],
        moves: [&[ring(0.7).reach(3.6).step(0.6).harm(0.9).then(&[(Ring, 0.6)]), triangle(1.0).reach(4.0), diamond(0.75).reach(4.0).step(1.0)], &[], &[]], beaten: "HIS POLE IS LONG. INSIDE IT HE HAS NOTHING.", ..FOE },
    // Salt Choir.
    Facts { name: "SALT NUN", body: Body::Robe, hits: 4.6, bite: 16.0, pace: 2.6, tall: 2.1, weak: Element::Toll, able: &[Mends, Throws(Missile::Salt), Shy(7.0)],
        moves: [&[dart(0.7).reach(16.0).harm(0.8).then(&[(Dart, 0.35), (Dart, 0.35)]), triangle(1.0).reach(3.6)], &[], &[]], beaten: "SHE SINGS THEM WHOLE. MAKE HER STOP.", ..FOE },
    Facts { name: "HYMNAL", body: Body::Wisp, hits: 2.6, bite: 14.0, sturdy: 1.0, pace: 3.4, wide: 0.4, tall: 1.7, weak: Element::Fire, able: &[Flies, Throws(Missile::Note), Shy(8.0), Blinks],
        moves: [&[dart(0.6).reach(18.0).harm(0.8).then(&[(Dart, 0.3), (Dart, 0.3)]), dart(0.6).reach(18.0).harm(1.2)], &[], &[]], beaten: "IT OPENS TO SING. HIT THE PAGE, NOT THE COVER.", ..FOE },
    Facts { name: "CHOIRLING", body: Body::Child, hits: 2.2, bite: 12.0, sturdy: 1.0, pace: 3.8, wide: 0.3, tall: 1.2, able: &[Calls],
        moves: [&[ring(0.45).reach(1.8).step(1.0).harm(0.8).then(&[(Ring, 0.32)]), triangle(0.8).reach(2.6).harm(0.9)], &[], &[]], beaten: "NEVER ONE. COUNT THEM FIRST.", ..FOE },
    Facts { name: "PILLAR SAINT", hits: 8.0, bite: 28.0, sturdy: 9.0, pace: 1.8, wide: 0.75, tall: 3.0, weak: Element::Toll, able: &[Hides, Shelled],
        moves: [&[ring(0.9).reach(3.2).step(0.8).then(&[(Ring, 0.8)]), triangle(1.1).reach(4.4).harm(1.1), diamond(0.9).reach(3.4).step(1.6).harm(1.1)], &[], &[]], open: 1.2, beaten: "WHAT STANDS SO STILL IS LISTENING.", ..FOE },
    // Unrung Tower.
    Facts { name: "ROPEJACK", hits: 5.0, bite: 18.0, pace: 4.2, weak: Element::Fire, able: &[Dodges, Roots],
        moves: [&[diamond(0.65).reach(6.0).harm(0.7).then(&[(Ring, 0.7)]), ring(0.45).reach(2.1).step(1.4).harm(0.8).then(&[(Ring, 0.4), (Ring, 0.6)])], &[], &[]], beaten: "THE ROPE COMES STRAIGHT. THE KNIFE COMES AFTER.", ..FOE },
    Facts { name: "GARGOYLE", body: Body::Beast, hits: 7.0, bite: 24.0, sturdy: 7.0, pace: 3.4, wide: 0.7, tall: 1.6, weak: Element::Toll, able: &[Hides, Shelled],
        moves: [&[diamond(0.75).reach(3.4).step(4.5).harm(1.1), ring(0.6).reach(2.6).step(0.8).harm(0.8).then(&[(Triangle, 0.9)])], &[], &[]], open: 1.1, beaten: "IT DROPS ON WHAT PASSES UNDER. SO PASS, AND COME BACK." },
    Facts { name: "CLAPPER", hits: 6.4, bite: 26.0, sturdy: 6.0, pace: 2.3, wide: 0.6, tall: 2.3, weak: Element::Frost,
        moves: [&[ring(0.8).reach(3.0).step(0.8).then(&[(Ring, 0.8), (Ring, 0.8)]), triangle(1.0).reach(4.2).harm(1.1).then(&[(Triangle, 0.8)])], &[], &[]], beaten: "LEFT. RIGHT. LEFT. IT CANNOT DO ANYTHING ELSE. IT WAS HUNG THAT WAY.", ..FOE },
    Facts { name: "TONGUELESS", body: Body::Robe, hits: 5.0, bite: 20.0, pace: 3.0, tall: 2.3, able: &[Silent, Blinks],
        moves: [&[ring(0.7).reach(2.6).step(1.2).harm(0.9), diamond(0.8).reach(2.6).step(1.6)], &[], &[]], beaten: "IT CANNOT WARN YOU. WATCH THE HANDS.", ..FOE },
    // The Hush.
    Facts { name: "HUSHLING", body: Body::Hole, hits: 4.6, bite: 20.0, pace: 3.4, tall: 1.6, weak: Element::Light, able: &[Blinks],
        moves: [&[ring(0.5).reach(2.2).step(1.4).harm(0.9).then(&[(Ring, 0.42)]), diamond(0.65).reach(2.6).step(2.2)], &[], &[]], beaten: "IT IS ONLY WHERE THE LIGHT ISN'T.", ..FOE },
    Facts { name: "NOTHING", body: Body::Hole, hits: 7.5, bite: 28.0, sturdy: 8.0, pace: 2.0, wide: 0.7, tall: 3.0, weak: Element::Toll, able: &[Silent, Douses],
        moves: [&[ring(0.95).reach(3.2).step(1.0), triangle(1.15).reach(4.4)], &[], &[]], open: 1.2, beaten: "MAKE A SOUND. IT HAS NEVER HEARD ONE." },
    Facts { name: "LATE SHADOW", hits: 5.6, bite: 22.0, sturdy: 4.0, pace: 3.6, weak: Element::Light, able: &[Copies, Dodges, Fences],
        moves: [&[ring(0.5).reach(2.4).step(1.0).harm(0.8).then(&[(Ring, 0.42), (Ring, 0.85)]), diamond(0.7).reach(2.8).step(2.0)], &[], &[]], beaten: "IT DOES WHAT YOU DID, A LITTLE AFTER. DO SOMETHING STUPID.", ..FOE },
    // Anywhere.
    Facts { name: "PALLBEARER", hits: 8.0, bite: 24.0, sturdy: 7.0, pace: 1.9, wide: 0.7, tall: 2.4, weak: Element::Fire,
        moves: [&[HIT, ring(0.7).reach(2.6).step(0.8), triangle(1.05).reach(3.8).harm(1.2)], &[], &[]], open: 1.2, beaten: "TWICE FROM THE SIDE, THEN THE COFFIN COMES DOWN FLAT.", ..FOE },
    Facts { name: "CANDLEWIGHT", body: Body::Wisp, hits: 2.4, bite: 12.0, sturdy: 1.0, pace: 3.0, wide: 0.35, tall: 1.6, weak: Element::Frost, able: &[Flies, Throws(Missile::Coal), Shy(6.0), Blinks],
        moves: [&[dart(0.7).reach(14.0), dart(0.7).reach(14.0).harm(0.8).then(&[(Dart, 0.5)])], &[], &[]], beaten: "IT MOVES WHEN HIT. GUESS WHERE.", ..FOE },
    Facts { name: "HOLLOW SQUIRE", hits: 6.0, bite: 19.0, sturdy: 5.0, pace: 2.8, able: &[Fences],
        moves: [&[HIT, ring(0.55).reach(2.4).step(1.0).harm(0.8).then(&[(Ring, 0.46)]), diamond(0.7).reach(3.0).step(1.8).harm(1.1)], &[], &[]], beaten: "IT TURNS ASIDE WHAT IT SEES COMING. ANSWER IT, DO NOT ASK.", ..FOE },
    Facts { name: "STILLSTONE", hits: 6.0, bite: 26.0, sturdy: 6.0, pace: 6.5, tall: 2.0, weak: Element::Toll, able: &[Stone],
        moves: [&[diamond(0.55).reach(2.2).step(0.8)], &[], &[]], open: 1.4, beaten: "LOOK AT IT. DO NOT STOP LOOKING AT IT.", ..FOE },
    Facts { name: "HUNGRY CHEST", body: Body::Chest, hits: 6.5, bite: 26.0, sturdy: 5.0, pace: 2.8, wide: 0.6, tall: 1.2, weak: Element::Fire, able: &[Hides],
        moves: [&[diamond(0.6).reach(2.4).step(2.0), diamond(0.6).reach(2.4).step(1.4).harm(0.8).then(&[(Diamond, 0.6), (Diamond, 0.6)])], &[], &[]], beaten: "REAL ONES DO NOT BREATHE.", ..FOE },
    // Guardians.
    Facts { name: "THE CHOIRLESS", hits: 42.0, weak: Element::Fire, able: &[Rings(Kind::Rattlebone)],
        moves: [
        &[ring(0.75).reach(3.2).step(1.0), ring(0.75).reach(3.2).step(1.0).harm(0.8).then(&[(Ring, 0.75)]), triangle(1.1).reach(5.0)],
        &[ring(0.75).reach(3.2).step(1.0).harm(0.8).then(&[(Ring, 0.75)]), diamond(0.9).reach(3.4).step(2.0).harm(1.1), triangle(1.1).reach(5.0)],
        &[ring(0.75).reach(3.2).step(1.0).harm(0.8).then(&[(Ring, 0.75), (Ring, 0.75)]), diamond(0.9).reach(3.4).step(2.4).harm(1.1), ring(0.75).reach(3.2).step(1.0).harm(0.8).then(&[(Triangle, 1.5)])],
    ], beaten: "HE KEEPS TIME. WHATEVER HE DOES, THE BEATS ARE EVEN.", ..LORD },
    Facts { name: "THE FERRYWIFE", body: Body::Robe, hits: 46.0, weak: Element::Light, able: &[Dives, Darkens],
        moves: [
        &[ring(0.7).reach(3.4).step(1.2), ring(0.7).reach(3.4).step(1.2), diamond(0.85).reach(3.6).step(2.0).harm(1.1)],
        &[ring(0.65).reach(3.4).step(1.2).harm(0.9).then(&[(Ring, 0.6)]), diamond(0.8).reach(3.6).step(2.0).harm(1.1), triangle(1.1).reach(5.0)],
        &[ring(0.6).reach(3.4).step(1.2).harm(0.8).then(&[(Diamond, 0.65)]), ring(0.65).reach(3.4).step(1.2), triangle(1.0).reach(5.0).then(&[(Diamond, 0.9)])],
    ], beaten: "SHE GOES UNDER, AND COMES UP BESIDE YOU. LISTEN FOR THE WATER, THEN TURN.", ..LORD },
    Facts { name: "THE HOURWARDEN", hits: 54.0, sturdy: 20.0, tall: 3.4, weak: Element::Frost, able: &[],
        moves: [
        &[ring(0.9).reach(3.8).step(0.8), diamond(0.95).reach(4.0).step(2.4).harm(1.1), ring(0.9).reach(3.8).step(0.8).harm(0.8).then(&[(Ring, 0.7)]), triangle(1.2).reach(5.6)],
        &[ring(0.85).reach(3.8).step(0.8).harm(0.7).then(&[(Ring, 0.7), (Ring, 0.55)]), diamond(0.85).reach(4.0).step(2.4).harm(1.1), triangle(1.1).reach(5.6)],
        &[ring(0.8).reach(3.8).step(0.8).harm(0.6).then(&[(Ring, 0.7), (Ring, 0.55), (Diamond, 0.45)]), triangle(1.0).reach(5.6), diamond(0.8).reach(4.0).step(2.4).then(&[(Diamond, 0.6)])],
    ], beaten: "A CLOCK THAT IS WOUND UP: EACH BLOW SOONER THAN THE LAST.", ..LORD },
    Facts { name: "THE LANTERN STAG", body: Body::Stag, hits: 52.0, pace: 5.0, wide: 1.0, tall: 3.2, weak: Element::Fire, able: &[Blinks, Darkens],
        moves: [
        &[diamond(0.9).reach(3.4).step(9.0).harm(1.1), ring(0.65).reach(3.2).step(1.0).harm(0.9), diamond(0.9).reach(3.4).step(9.0).harm(1.1)],
        &[diamond(0.85).reach(3.4).step(9.0).then(&[(Diamond, 1.1)]), ring(0.6).reach(3.2).step(1.0).harm(0.8).then(&[(Ring, 0.5)]), triangle(1.1).reach(5.4)],
        &[diamond(0.8).reach(3.4).step(9.0).then(&[(Diamond, 1.0), (Diamond, 0.8)]), triangle(1.0).reach(5.4), ring(0.6).reach(3.2).step(1.0).harm(0.8).then(&[(Ring, 0.5)])],
    ], beaten: "WHEN IT IS GONE, THE LANTERN IN ITS HORNS IS NOT. FACE THE LIGHT.", ..LORD },
    Facts { name: "THE BELLFOUNDER", hits: 62.0, sturdy: 24.0, pace: 2.2, wide: 1.0, tall: 3.4, weak: Element::Frost, able: &[Kindles, Shelled, Throws(Missile::Coal)],
        moves: [
        &[ring(1.0).reach(3.8).step(0.8), triangle(1.2).reach(5.4), dart(0.8).reach(18.0).harm(0.7).then(&[(Dart, 0.5)])],
        &[ring(0.95).reach(3.8).step(0.8).harm(0.9).then(&[(Ring, 0.85)]), dart(0.8).reach(18.0).harm(0.7).then(&[(Dart, 0.45), (Dart, 0.45)]), triangle(1.15).reach(5.4)],
        &[triangle(1.1).reach(5.4).harm(0.9).then(&[(Triangle, 1.0)]), ring(0.9).reach(3.8).step(0.8).harm(0.9).then(&[(Ring, 0.8), (Diamond, 0.7)]), dart(0.8).reach(18.0).harm(0.7).then(&[(Dart, 0.4), (Dart, 0.4), (Dart, 0.4)])],
    ], beaten: "HOT, HE IS SOFT. COLD, HE CRACKS. A HEAVY BLOW OPENS THE SHELL.", ..LORD },
    Facts { name: "THE OTHER HESK", hits: 56.0, pace: 3.4, wide: 0.55, tall: 2.0, weak: Element::Toll, able: &[Copies, Fences, Dodges],
        moves: [
        &[ring(0.6).reach(2.8).step(1.2).harm(0.8).then(&[(Ring, 0.45)]), ring(0.6).reach(2.8).step(1.2).harm(0.7).then(&[(Ring, 0.45), (Ring, 0.7)]), diamond(0.8).reach(3.2).step(2.4).harm(1.1)],
        &[ring(0.55).reach(2.8).step(1.2).harm(0.7).then(&[(Ring, 0.42), (Ring, 0.42)]), diamond(0.75).reach(3.2).step(2.4).then(&[(Ring, 0.6)]), triangle(1.0).reach(4.6)],
        &[ring(0.5).reach(2.8).step(1.2).harm(0.7).then(&[(Ring, 0.4), (Ring, 0.4), (Diamond, 0.75)]), diamond(0.7).reach(3.2).step(2.4).then(&[(Diamond, 0.6)]), ring(0.9).reach(2.8).step(1.2).harm(1.2)],
    ], beaten: "WHATEVER IS IN YOUR HAND IS IN HIS. CHANGE IT AND HE STUMBLES.", ..LORD },
    Facts { name: "THE CHOIRMOTHER", body: Body::Robe, hits: 60.0, tall: 3.6, pace: 2.6, weak: Element::Toll, able: &[Rings(Kind::Choirling), Throws(Missile::Note), Shy(6.0)],
        moves: [
        &[dart(0.75).reach(20.0).harm(0.7).then(&[(Dart, 0.5), (Dart, 0.5)]), triangle(1.1).reach(5.6), ring(0.75).reach(3.4).step(1.4)],
        &[dart(0.7).reach(20.0).harm(0.7).then(&[(Dart, 0.4), (Dart, 0.4), (Dart, 0.8)]), ring(0.7).reach(3.4).step(1.4).harm(0.8).then(&[(Ring, 0.6)]), triangle(1.05).reach(5.6)],
        &[dart(0.7).reach(20.0).harm(0.6).then(&[(Dart, 0.35), (Dart, 0.35), (Dart, 0.35), (Dart, 0.7)]), triangle(1.0).reach(5.6).harm(0.9).then(&[(Triangle, 1.0)]), diamond(0.8).reach(3.6).step(3.0).harm(1.1)],
    ], beaten: "SHE SINGS IN FOURS AND BREATHES BETWEEN. LIVE IN THE BREATH.", ..LORD },
    Facts { name: "MAE, TONGUE-CUTTER", hits: 58.0, pace: 4.2, wide: 0.45, tall: 1.8, bite: 20.0, able: &[Dodges, Fences],
        moves: [
        &[ring(0.45).reach(2.5).step(1.4).harm(0.7).then(&[(Ring, 0.38), (Ring, 0.7)]), diamond(0.65).reach(3.0).step(3.4), ring(0.45).reach(2.5).step(1.4).harm(0.8).then(&[(Ring, 0.38)])],
        &[ring(0.42).reach(2.5).step(1.4).harm(0.7).then(&[(Ring, 0.36), (Diamond, 0.6)]), ring(0.42).reach(2.5).step(1.4).harm(0.6).then(&[(Ring, 0.36), (Ring, 0.36), (Ring, 0.8)]), diamond(0.6).reach(3.0).step(3.4).then(&[(Diamond, 0.6)])],
        &[ring(0.4).reach(2.5).step(1.4).harm(0.6).then(&[(Ring, 0.34), (Ring, 0.34), (Diamond, 0.6), (Ring, 0.5)]), diamond(0.6).reach(3.0).step(3.4).then(&[(Diamond, 0.55)]), triangle(0.95).reach(4.4)],
    ], beaten: "SHE FIGHTS LIKE YOU. SHE EVEN GETS OUT OF BREATH. SHE TAUGHT YOU THAT.", ..LORD },
    Facts { name: "THE FIRST SLEEPER", body: Body::Child, hits: 72.0, pace: 3.0, wide: 0.7, tall: 2.6, able: &[Blinks, Darkens, Throws(Missile::Note)],
        moves: [
        &[ring(0.65).reach(3.0).step(1.4).harm(0.9), dart(0.75).reach(20.0).harm(0.7).then(&[(Dart, 0.4), (Dart, 0.4)]), triangle(1.1).reach(5.6)],
        &[ring(0.6).reach(3.0).step(1.4).harm(0.7).then(&[(Ring, 0.42), (Ring, 0.85)]), diamond(0.8).reach(3.4).step(4.0), triangle(1.05).reach(5.6).harm(0.9).then(&[(Triangle, 1.0)])],
        &[ring(0.8).reach(3.0).step(1.4).harm(0.9).then(&[(Ring, 0.7)]), diamond(0.9).reach(3.4).step(4.0), ring(0.8).reach(3.0).step(1.4).harm(0.9).then(&[(Diamond, 0.9)])],
    ], beaten: "FIRST A CHILD. THEN A TOWN. THEN A SILENCE THAT MARKS NOTHING. YOU KNOW THE STEPS BY NOW.", ..LORD },
    // Nobody has to meet these.
    Facts { name: "MIREMAW", body: Body::Crab, hits: 60.0, bite: 26.0, wide: 1.3, tall: 2.6, sturdy: 22.0, pace: 2.4, weak: Element::Fire, able: &[Dives, Shelled],
        moves: [
        &[ring(0.85).reach(3.8).step(1.0), diamond(0.95).reach(4.0).step(3.0).harm(1.1), triangle(1.2).reach(6.0)],
        &[ring(1.1).reach(3.8).step(1.0).then(&[(Ring, 0.42)]), diamond(0.9).reach(4.0).step(3.0).harm(1.1), triangle(1.15).reach(6.0)],
        &[diamond(1.0).reach(4.0).step(3.0).harm(0.9).then(&[(Ring, 0.42), (Diamond, 0.8)]), triangle(1.1).reach(6.0).then(&[(Triangle, 0.9)])],
    ], beaten: "WAVES: THE LONG ONE FIRST, THE SHORT ONE HARD BEHIND IT.", ..LORD },
    Facts { name: "THE FIFTH DELVER", hits: 50.0, wide: 0.45, tall: 1.8, pace: 4.0, bite: 20.0, able: &[Copies, Dodges],
        moves: [
        &[ring(0.5).reach(2.6).step(1.2).harm(0.8).then(&[(Ring, 0.42), (Ring, 0.7)]), diamond(0.65).reach(3.0).step(3.0)],
        &[ring(0.45).reach(2.6).step(1.2).harm(0.7).then(&[(Ring, 0.4), (Ring, 0.4), (Ring, 0.8)]), diamond(0.65).reach(3.0).step(3.0).then(&[(Diamond, 0.55)])],
        &[ring(0.42).reach(2.6).step(1.2).harm(0.7).then(&[(Ring, 0.38), (Diamond, 0.6)]), triangle(0.95).reach(4.2), diamond(0.6).reach(3.0).step(3.0).then(&[(Ring, 0.5)])],
    ], beaten: "IT KNOWS EVERYTHING YOU KNEW WHEN YOU DIED. YOU HAVE LEARNED SOMETHING SINCE.", ..LORD },
    Facts { name: "THE STRAW KING", hits: 66.0, bite: 24.0, sturdy: 18.0, pace: 3.4, tall: 3.2, weak: Element::Fire, able: &[Rings(Kind::Straw), Blinks],
        moves: [
        &[ring(0.9).reach(3.6).step(1.0), diamond(0.9).reach(3.6).step(2.4), ring(0.8).reach(3.6).step(1.0).harm(0.8).then(&[(Ring, 0.6)])],
        &[ring(0.7).reach(3.6).step(1.0).harm(0.8).then(&[(Ring, 0.6), (Diamond, 0.8)]), triangle(1.1).reach(5.6), diamond(0.85).reach(3.6).step(2.4)],
        &[ring(0.55).reach(3.6).step(1.0).harm(0.7).then(&[(Ring, 0.45), (Ring, 0.45), (Ring, 0.9)]), triangle(1.0).reach(5.6).harm(0.9).then(&[(Triangle, 0.9)]), diamond(0.75).reach(3.6).step(2.4).then(&[(Diamond, 0.6)])],
    ], beaten: "EVERYTHING HESK EVER TAUGHT, ALL AT ONCE.", ..LORD },
    // The odd ones: one to a region, and two that go where they like.
    Facts { name: "HANDFUL", body: Body::Crab, hits: 4.4, bite: 13.0, pace: 3.6, wide: 0.55, tall: 1.2, weak: Element::Fire, able: &[Roots],
        moves: [&[diamond(0.65).reach(2.3).step(1.8).harm(0.8).then(&[(Ring, 0.60), (Ring, 0.34)]), ring(0.5).reach(2.0).step(1.0).harm(0.7).then(&[(Ring, 0.34), (Ring, 0.34)])], &[], &[]], open: 1.0, beaten: "FIRST IT HOLDS YOU. THEN IT CLAPS. DODGE THE HOLD AND THERE IS NOTHING TO CLAP FOR.", ..FOE },
    Facts { name: "THE VEIL", body: Body::Wisp, hits: 4.0, bite: 14.0, pace: 2.0, wide: 0.5, tall: 2.0, weak: Element::Light, able: &[Flies, Roots, Blinks],
        moves: [&[diamond(0.9).reach(3.0).step(1.4), triangle(1.0).reach(3.4).harm(0.9)], &[], &[]], open: 1.1, beaten: "SHE COMES DOWN OVER YOU, SLOWLY, LIKE BEING PUT TO BED. STEP BACK FROM IT.", ..FOE },
    Facts { name: "LATE GUEST", hits: 5.2, bite: 20.0, sturdy: 5.0, pace: 2.5, wide: 0.55, tall: 2.3, weak: Element::Toll, able: &[Hides],
        moves: [&[ring(0.8).reach(2.4).step(0.8).harm(0.8).then(&[(Ring, 0.8), (Ring, 0.8)]), ring(0.8).reach(2.4).step(0.8).harm(0.8).then(&[(Ring, 0.8), (Ring, 0.4)]), triangle(1.2).reach(3.6).harm(1.1)], &[], &[]], open: 1.2, beaten: "IT STRIKES THREE, ON THE BEAT. EVERY SECOND TIME THE THIRD IS EARLY.", ..FOE },
    Facts { name: "NOT A DEER", hits: 5.0, bite: 20.0, sturdy: 3.6, pace: 4.6, wide: 0.5, tall: 2.5, weak: Element::Fire, able: &[Silent, Dodges],
        moves: [&[diamond(0.75).reach(3.0).step(3.6), ring(0.55).reach(2.6).step(1.2).harm(0.8).then(&[(Ring, 0.75)])], &[], &[]], open: 0.95, beaten: "IT MARKS NOTHING. BUT IT ALWAYS STANDS UP STRAIGHT FIRST.", ..FOE },
    Facts { name: "POURING TICK", body: Body::Crab, hits: 4.6, bite: 18.0, sturdy: 3.5, pace: 2.6, wide: 0.6, tall: 1.3, weak: Element::Frost, able: &[Bursts, Kindles],
        moves: [&[diamond(0.7).reach(2.4).step(1.4).harm(0.9), triangle(1.0).reach(3.4)], &[], &[]], open: 1.1, beaten: "FULL TO THE BRIM. DO NOT BE NEAR WHEN YOU SPILL IT. HAVE SOMEBODY ELSE BE NEAR." },
    Facts { name: "THE LONG AUNT", body: Body::Robe, hits: 7.0, bite: 22.0, sturdy: 6.0, pace: 2.3, wide: 0.55, tall: 3.1, weak: Element::Fire, able: &[Roots],
        moves: [&[diamond(0.9).reach(5.0).harm(0.8).then(&[(Ring, 0.8)]), ring(0.85).reach(4.2).step(0.4).then(&[(Ring, 0.7)]), ring(0.85).reach(4.2).step(0.4).harm(0.9).then(&[(Diamond, 1.0)])], &[], &[]], open: 1.2, beaten: "SHE CAN REACH YOU FROM THERE. SHE CANNOT REACH YOU FROM HERE. GET UNDER HER ARMS." },
    Facts { name: "THE ORGANIST", hits: 6.2, bite: 14.0, sturdy: 6.0, pace: 2.0, wide: 0.6, tall: 2.3, weak: Element::Toll, able: &[Throws(Missile::Note), Shy(7.0)],
        moves: [&[dart(0.8).reach(18.0).harm(0.6).then(&[(Dart, 0.3), (Dart, 0.3), (Dart, 0.6), (Dart, 0.3)]), triangle(1.1).reach(4.4), dart(0.8).reach(18.0).harm(0.6).then(&[(Dart, 0.6), (Dart, 0.3), (Dart, 0.3)])], &[], &[]], open: 1.6, beaten: "WHEN THE PHRASE IS OVER HE HAS TO BREATHE. SO BE THERE BY THE LAST NOTE.", ..FOE },
    Facts { name: "THE SPINSTER", body: Body::Crab, hits: 6.4, bite: 22.0, sturdy: 5.0, pace: 3.8, wide: 0.75, tall: 1.8, weak: Element::Fire, able: &[Roots, Blinks],
        moves: [&[diamond(0.8).reach(5.6).harm(0.6).then(&[(Diamond, 0.9)]), ring(0.5).reach(2.6).step(1.6).harm(0.8).then(&[(Ring, 0.35), (Ring, 0.7)]), diamond(0.7).reach(3.4).step(4.0)], &[], &[]], open: 1.0, beaten: "SHE THROWS A ROPE, AND THEN SHE COMES DOWN IT. THE SECOND ONE IS THE TEETH." },
    Facts { name: "EVERYONE", body: Body::Robe, hits: 7.0, bite: 22.0, sturdy: 5.0, pace: 2.4, wide: 0.65, tall: 2.6, weak: Element::Light, able: &[Splits, Calls],
        moves: [&[ring(0.65).reach(2.8).step(1.0).harm(0.7).then(&[(Ring, 0.45), (Ring, 0.45), (Ring, 0.45)]), diamond(0.85).reach(3.0).step(2.0), triangle(1.1).reach(4.2)], &[], &[]], open: 1.2, beaten: "LET THEM ALL HAVE THEIR TURN. THERE ARE FOUR. THEN IT IS YOURS." },
    Facts { name: "UNMADE BED", body: Body::Crab, hits: 7.5, bite: 25.0, sturdy: 6.0, pace: 3.4, wide: 0.8, tall: 1.6, weak: Element::Fire, able: &[Hides, Roots],
        moves: [&[diamond(0.75).reach(2.8).step(2.8), diamond(0.75).reach(2.8).step(2.0).harm(0.7).then(&[(Diamond, 0.7)]), triangle(1.0).reach(3.4)], &[], &[]], open: 1.2, beaten: "THERE ARE NO BEDS DOWN HERE. THERE IS ONE. THIS IS NOT IT." },
    Facts { name: "PIGGYBACK", hits: 6.0, bite: 20.0, sturdy: 4.5, pace: 2.9, wide: 0.55, tall: 2.1, weak: Element::Light, able: &[Calls, Throws(Missile::Dust)],
        moves: [&[ring(0.7).reach(2.6).step(0.8), dart(0.6).reach(12.0).harm(0.7).then(&[(Ring, 1.0)]), ring(0.6).reach(2.6).step(0.8).harm(0.8).then(&[(Ring, 0.5), (Diamond, 0.8)])], &[], &[]], open: 1.0, beaten: "ONE OF THEM IS TIRED. HE WOULD LIKE YOU TO HURRY UP.", ..FOE },
    // Winterglass.
    Facts { name: "RIME WALKER", hits: 5.6, bite: 21.0, sturdy: 5.0, pace: 1.7, wide: 0.5, tall: 1.95, weak: Element::Fire, able: &[Rises],
        moves: [&[ring(1.0).reach(2.5).step(1.0).harm(1.1), diamond(0.85).reach(2.4).step(1.4).harm(0.9), ring(1.0).reach(2.5).step(1.0).harm(0.8).then(&[(Ring, 0.42)])], &[], &[]], open: 1.1, beaten: "IT CREAKS, AND THEN FOR A LONG TIME NOTHING, AND THEN IT HITS. HEAVY BLOWS BREAK IT FOR GOOD.", ..FOE },
    Facts { name: "HARNESS DOG", body: Body::Beast, hits: 3.6, bite: 15.0, pace: 5.4, wide: 0.5, tall: 1.15, weak: Element::Fire, able: &[Calls, Dodges],
        moves: [&[diamond(0.55).reach(2.8).step(3.6).harm(0.9), ring(0.42).reach(2.0).step(1.2).harm(0.7).then(&[(Ring, 0.34), (Ring, 0.34)])], &[], &[]], beaten: "THEY STILL PULL TOGETHER. PUT ONE BETWEEN YOU AND THE OTHERS.", ..FOE },
    Facts { name: "DRIFTER", body: Body::Crab, hits: 4.8, bite: 17.0, sturdy: 3.5, pace: 2.4, wide: 0.7, tall: 1.3, weak: Element::Fire, able: &[Hides, Dives, Roots],
        moves: [&[diamond(0.7).reach(2.8).step(1.0).harm(0.9), triangle(0.95).reach(3.2)], &[], &[]], open: 1.1, beaten: "SNOW DOES NOT PILE UP IN THE MIDDLE OF A PATH BY ITSELF." },
    // The Throat.
    Facts { name: "MOLAR", body: Body::Crab, hits: 6.4, bite: 24.0, sturdy: 6.0, pace: 2.1, wide: 0.7, tall: 1.35, weak: Element::Toll, able: &[Shelled],
        moves: [&[diamond(0.8).reach(2.6).step(2.4), ring(0.7).reach(2.4).step(0.8).harm(0.8).then(&[(Ring, 0.5), (Diamond, 0.8)]), triangle(1.0).reach(3.2)], &[], &[]], open: 1.2, beaten: "IT IS ALL TOOTH FROM THE FRONT. FROM BEHIND IT IS ALL NERVE." },
    Facts { name: "SWALLOWED", hits: 5.0, bite: 17.0, pace: 2.3, tall: 1.75, weak: Element::Fire, able: &[Bursts],
        moves: [&[diamond(0.75).reach(2.2).step(1.0).harm(0.9), ring(0.55).reach(2.1).step(1.0).harm(0.8).then(&[(Ring, 0.6)])], &[], &[]], open: 1.0, beaten: "IT ONLY WANTS TO BE HELPED OUT OF THERE. IT GOES OFF WHEN IT IS.", ..FOE },
    Facts { name: "BELL TONGUE", body: Body::Crab, hits: 4.4, bite: 18.0, sturdy: 3.0, pace: 2.9, wide: 0.5, tall: 1.5, weak: Element::Frost, able: &[Roots, Dodges],
        moves: [&[diamond(0.8).reach(5.2).harm(0.8).then(&[(Ring, 0.75)]), ring(0.6).reach(2.8).step(1.0).harm(0.9).then(&[(Ring, 0.6)])], &[], &[]], open: 1.0, beaten: "IT DRAWS ALL THE WAY BACK BEFORE IT COMES. THE LONGER THE BACK, THE LONGER THE LICK." },
    // The Stacks.
    Facts { name: "BLOT", body: Body::Crab, hits: 1.8, bite: 10.0, sturdy: 1.0, pace: 4.6, wide: 0.35, tall: 0.75, weak: Element::Light, able: &[Splits],
        moves: [&[diamond(0.5).reach(1.9).step(2.0).harm(0.9), ring(0.42).reach(1.7).step(1.0).harm(0.6).then(&[(Ring, 0.34)])], &[], &[]], beaten: "SPILL IT AND THERE ARE TWO. SPILL THEM SMALL ENOUGH AND THERE ARE NONE.", ..FOE },
    Facts { name: "THE READER", hits: 5.4, bite: 22.0, sturdy: 4.0, pace: 3.2, wide: 0.45, tall: 2.6, weak: Element::Fire, able: &[Silent, Hides],
        moves: [&[ring(0.7).reach(3.2).step(1.2).harm(0.9).then(&[(Ring, 0.7)]), diamond(0.8).reach(3.6).step(1.8)], &[], &[]], open: 1.1, beaten: "HE WILL NOT SAY WHEN. HE CLOSES THE BOOK FIRST.", ..FOE },
    Facts { name: "BOOKWORM", body: Body::Beast, hits: 5.0, bite: 16.0, sturdy: 3.5, pace: 3.4, wide: 0.55, tall: 1.05, weak: Element::Fire, able: &[Dives, Throws(Missile::Dust)],
        moves: [&[diamond(0.65).reach(2.6).step(2.6), dart(0.7).reach(12.0).harm(0.7), ring(0.5).reach(2.1).step(0.8).harm(0.7).then(&[(Ring, 0.4)])], &[], &[]], open: 1.0, beaten: "IT EATS ITS WAY UNDER THE BOARDS. STAND WHERE IT WENT DOWN AND IT CANNOT COME UP BEHIND YOU." },
    // The Last Fair.
    Facts { name: "TUMBLER", hits: 4.0, bite: 17.0, sturdy: 2.5, pace: 4.6, wide: 0.45, tall: 1.6, weak: Element::Toll, able: &[Dodges],
        moves: [&[ring(0.5).reach(2.3).step(2.4).harm(0.7).then(&[(Ring, 0.36), (Ring, 0.72)]), diamond(0.7).reach(2.8).step(4.2)], &[], &[]], beaten: "HOP, HOP, AND LAND. THE LANDING IS THE ONE THAT IS LATE.", ..FOE },
    Facts { name: "TWIN CALF", body: Body::Beast, hits: 6.6, bite: 21.0, sturdy: 5.0, pace: 3.8, wide: 0.7, tall: 1.45, weak: Element::Frost,
        moves: [&[diamond(0.85).reach(3.0).step(5.0).harm(1.1), ring(0.6).reach(2.4).step(0.8).harm(0.8).then(&[(Ring, 0.36)]), ring(0.6).reach(2.4).step(0.8).harm(0.7).then(&[(Ring, 0.36), (Diamond, 0.9)])], &[], &[]], open: 1.1, beaten: "ONE HEAD BITES AND THEN THE OTHER DOES, BEFORE YOU HAVE BREATHED OUT. HOLD THE SHIELD UP FOR BOTH.", ..FOE },
    Facts { name: "BALLOON SELLER", body: Body::Robe, hits: 4.2, bite: 14.0, pace: 2.2, tall: 2.2, weak: Element::Fire, able: &[Throws(Missile::Wisp), Shy(8.0), Calls, Blinks],
        moves: [&[dart(0.75).reach(16.0).harm(0.8).then(&[(Dart, 0.45), (Dart, 0.45)]), triangle(1.05).reach(3.6).harm(0.9)], &[], &[]], open: 1.1, beaten: "HE LETS THEM GO THREE AT A TIME. HE IS NOT HOLDING ANY AFTER THAT.", ..FOE },
    // Their guardians.
    Facts { name: "THE NIGHT NURSE", hits: 46.0, bite: 18.0, wide: 0.7, tall: 2.9, pace: 2.6, weak: Element::Fire, able: &[Throws(Missile::Salt), Rings(Kind::RimeWalker), Darkens],
        moves: [
        &[ring(0.9).reach(3.4).step(1.4), dart(0.8).reach(18.0).harm(0.6).then(&[(Dart, 0.35), (Dart, 0.35)]), diamond(0.95).reach(3.6).step(2.6).harm(1.1)],
        &[ring(0.85).reach(3.4).step(1.4).harm(0.9).then(&[(Ring, 0.85)]), triangle(1.15).reach(5.4), dart(0.75).reach(18.0).harm(0.6).then(&[(Dart, 0.3), (Dart, 0.3), (Dart, 0.6)])],
        &[ring(0.8).reach(3.4).step(1.4).harm(0.8).then(&[(Ring, 0.8), (Diamond, 0.6)]), triangle(1.05).reach(5.4).harm(0.9).then(&[(Triangle, 1.0)]), diamond(0.85).reach(3.6).step(3.0)],
    ], beaten: "SHE IS SLOW WITH COLD, AND EVERYTHING SHE DOES IS LATE. WAIT FOR HER. SHE WAITED LONG ENOUGH.", ..LORD },
    Facts { name: "THE SWALLOWED WORD", body: Body::Crab, hits: 58.0, bite: 24.0, sturdy: 20.0, pace: 2.4, wide: 1.2, tall: 2.9, weak: Element::Frost, able: &[Roots, Dives, Throws(Missile::Note)],
        moves: [
        &[diamond(0.95).reach(5.6).harm(0.8).then(&[(Ring, 0.8)]), ring(0.85).reach(3.8).step(1.0), triangle(1.2).reach(5.6)],
        &[diamond(0.9).reach(5.6).harm(0.7).then(&[(Diamond, 0.75)]), dart(0.8).reach(18.0).harm(0.7).then(&[(Dart, 0.4), (Dart, 0.8)]), triangle(1.1).reach(5.6), ring(0.8).reach(3.8).step(1.0).harm(0.8).then(&[(Ring, 0.55)])],
        &[diamond(0.85).reach(5.6).harm(0.7).then(&[(Diamond, 0.7), (Ring, 0.6)]), triangle(1.05).reach(5.6).harm(0.9).then(&[(Triangle, 0.95)]), dart(0.75).reach(18.0).harm(0.6).then(&[(Dart, 0.35), (Dart, 0.35), (Dart, 0.7)])],
    ], beaten: "IT IS TRYING TO SAY SOMETHING. IT TAKES A BREATH FIRST. THAT IS YOURS.", ..LORD },
    Facts { name: "THE KEEPER OF NAMES", body: Body::Robe, hits: 52.0, tall: 3.5, pace: 2.8, weak: Element::Fire, able: &[Blinks, Throws(Missile::Note), Rings(Kind::Blot)],
        moves: [
        &[ring(0.7).reach(3.6).step(1.2).harm(0.9).then(&[(Ring, 0.6)]), dart(0.75).reach(20.0).harm(0.7).then(&[(Dart, 0.45)]), diamond(0.85).reach(3.8).step(2.4)],
        &[ring(0.65).reach(3.6).step(1.2).harm(0.8).then(&[(Ring, 0.5), (Ring, 0.5)]), triangle(1.1).reach(5.4), diamond(0.8).reach(3.8).step(2.4).then(&[(Diamond, 0.8)])],
        &[ring(0.6).reach(3.6).step(1.2).harm(0.7).then(&[(Ring, 0.42), (Ring, 0.42), (Ring, 0.42), (Diamond, 0.8)]), dart(0.7).reach(20.0).harm(0.6).then(&[(Dart, 0.35), (Dart, 0.35), (Dart, 0.7)]), triangle(1.0).reach(5.4).harm(0.9).then(&[(Triangle, 0.95)])],
    ], beaten: "SHE HAS FOUR ARMS AND USES THEM IN ORDER. COUNT AS SHE DOES: ONE, TWO, THREE, FOUR, AND TURN THE PAGE.", ..LORD },
    Facts { name: "THE RINGMASTER", hits: 54.0, bite: 19.0, wide: 0.6, tall: 2.7, pace: 3.6, weak: Element::Toll, able: &[Rings(Kind::Tumbler), Dodges],
        moves: [
        &[diamond(0.75).reach(6.4).harm(0.9), ring(0.65).reach(3.0).step(1.6).harm(0.8).then(&[(Ring, 0.5)]), diamond(0.75).reach(6.4).harm(0.7).then(&[(Diamond, 0.6)])],
        &[diamond(0.7).reach(6.4).harm(0.7).then(&[(Diamond, 0.65), (Diamond, 0.65)]), ring(0.6).reach(3.0).step(1.6).harm(0.8).then(&[(Ring, 0.42), (Triangle, 1.0)]), diamond(0.8).reach(3.4).step(5.0).harm(1.1)],
        &[diamond(0.7).reach(6.4).harm(0.7).then(&[(Diamond, 0.6), (Diamond, 0.6), (Diamond, 0.95)]), ring(0.55).reach(3.0).step(1.6).harm(0.7).then(&[(Ring, 0.4), (Ring, 0.4), (Diamond, 0.8)]), triangle(1.0).reach(5.2).harm(0.9).then(&[(Triangle, 0.9)])],
    ], beaten: "THE WHIP IS LONG AND THE ARM IS SHORT. BETWEEN CRACKS, BE UNDER HIS HAT.", ..LORD },
    // Two that come looking.
    Facts { name: "THE TENTH BELL", hits: 34.0, bite: 24.0, sturdy: 14.0, pace: 2.5, wide: 0.9, tall: 2.9, weak: Element::Frost, able: &[Shelled],
        moves: [
        &[triangle(1.1).reach(5.0).harm(0.9), diamond(0.9).reach(3.4).step(3.4), ring(0.85).reach(3.4).step(1.0).then(&[(Ring, 0.85)])],
        &[triangle(1.0).reach(5.0).harm(0.8).then(&[(Triangle, 1.0)]), ring(0.8).reach(3.4).step(1.0).harm(0.8).then(&[(Ring, 0.8), (Diamond, 0.7)])],
        &[triangle(1.0).reach(5.0).harm(0.8).then(&[(Triangle, 0.9), (Triangle, 0.9)]), diamond(0.8).reach(3.4).step(3.4).then(&[(Diamond, 0.9)]), ring(0.75).reach(3.4).step(1.0).harm(0.8).then(&[(Ring, 0.7)])],
    ], beaten: "YOU CAN HEAR IT COMING FROM TWO ROOMS OFF. THE CRACK IS AT THE BACK. SO IS THE HAND.", ..LORD },
    Facts { name: "THE COLLECTOR", hits: 32.0, bite: 21.0, sturdy: 12.0, pace: 3.7, wide: 0.6, tall: 2.5, weak: Element::Light, able: &[Copies, Blinks, Dodges],
        moves: [
        &[ring(0.6).reach(2.9).step(1.6).harm(0.8).then(&[(Ring, 0.45)]), diamond(0.75).reach(3.2).step(3.4), ring(0.6).reach(2.9).step(1.6).harm(0.7).then(&[(Ring, 0.42), (Ring, 0.75)])],
        &[ring(0.55).reach(2.9).step(1.6).harm(0.7).then(&[(Ring, 0.4), (Diamond, 0.7)]), diamond(0.7).reach(3.2).step(3.4).harm(0.9).then(&[(Diamond, 0.65)]), triangle(1.0).reach(4.4)],
        &[ring(0.5).reach(2.9).step(1.6).harm(0.7).then(&[(Ring, 0.38), (Ring, 0.38), (Ring, 0.75)]), diamond(0.65).reach(3.2).step(3.4).harm(0.9).then(&[(Diamond, 0.6), (Ring, 0.6)]), triangle(0.95).reach(4.4)],
    ], beaten: "IT WANTS THE HEAD, SO IT ALWAYS COMES IN HIGH. IT HAS ROOM ON THE BELT FOR ONE MORE.", ..LORD },
];

impl Kind {
    /// How many there are, the straw warden included.
    pub const COUNT: usize = FACTS.len();

    pub fn all() -> impl Iterator<Item = Kind> {
        // The variants run in the table's order with no gaps, so counting them is enough.
        const ALL: [Kind; FACTS.len()] = [
            Kind::Straw, Kind::Rattlebone, Kind::BoneArcher, Kind::GraveMoth, Kind::Ghoul, Kind::Drownling, Kind::EelWisp, Kind::Shellguard, Kind::LampEater,
            Kind::CogHound, Kind::BrassSentry, Kind::SparkMite, Kind::Chimer, Kind::Bramblewolf, Kind::DustNurse, Kind::OwlKnight, Kind::Rootsnare,
            Kind::SlagHulk, Kind::CinderImp, Kind::BellowsMan, Kind::Mouldling, Kind::Sleepwalker, Kind::Neighbour, Kind::Taxman, Kind::Lamplighter,
            Kind::SaltNun, Kind::Hymnal, Kind::Choirling, Kind::PillarSaint, Kind::Ropejack, Kind::Gargoyle, Kind::Clapper, Kind::Tongueless,
            Kind::Hushling, Kind::Nothing, Kind::LateShadow, Kind::Pallbearer, Kind::Candlewight, Kind::HollowSquire, Kind::Stillstone, Kind::HungryChest,
            Kind::Choirless, Kind::Ferrywife, Kind::Hourwarden, Kind::LanternStag, Kind::Bellfounder, Kind::OtherHesk, Kind::Choirmother, Kind::Mae, Kind::FirstSleeper,
            Kind::Miremaw, Kind::FifthDelver, Kind::StrawKing,
            Kind::Handful, Kind::Veil, Kind::LateGuest, Kind::NotADeer, Kind::PouringTick, Kind::LongAunt, Kind::Organist, Kind::Spinster, Kind::Everyone, Kind::UnmadeBed, Kind::Piggyback,
            Kind::RimeWalker, Kind::HarnessDog, Kind::Drifter, Kind::Molar, Kind::Swallowed, Kind::BellTongue, Kind::Blot, Kind::Reader, Kind::Bookworm, Kind::Tumbler, Kind::TwinCalf, Kind::BalloonMan, Kind::NightNurse, Kind::SwallowedWord, Kind::KeeperOfNames, Kind::Ringmaster, Kind::TenthBell, Kind::Collector,
        ];
        ALL.into_iter()
    }

    pub fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }

    /// One of those with a hall of its own.
    pub fn is_lord(self) -> bool {
        (Kind::Choirless..=Kind::StrawKing).contains(&self) || (Kind::NightNurse..=Kind::Collector).contains(&self)
    }

    pub fn can(self, able: Able) -> bool {
        self.facts().able.contains(&able)
    }

    pub fn missile(self) -> Option<Missile> {
        self.facts().able.iter().find_map(|a| if let Throws(m) = a { Some(*m) } else { None })
    }

    pub fn shy(self) -> f32 {
        self.facts().able.iter().find_map(|a| if let Shy(d) = a { Some(*d) } else { None }).unwrap_or(0.0)
    }

    /// What it does in this part of its fight.
    pub fn moves(self, part: usize) -> &'static [Move] {
        let moves = &self.facts().moves;
        if moves[part.min(2)].is_empty() { moves[0] } else { moves[part.min(2)] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_in_order_and_every_blow_can_be_answered() {
        for (i, kind) in Kind::all().enumerate() {
            assert_eq!(kind as usize, i);
            let f = kind.facts();
            assert!(!f.name.is_empty() && !f.beaten.is_empty());
            for part in 0..3 {
                assert!(!kind.moves(part).is_empty(), "{}", f.name);
                for m in kind.moves(part) {
                    assert!(m.wind >= 0.4, "{} is too quick to see", f.name);
                    // A dodge can begin again a third of a second after the last one began.
                    assert!(m.then.iter().all(|(omen, gap)| *gap >= if *omen == Omen::Dart { 0.28 } else { 0.32 }), "{} leaves no time", f.name);
                    assert!(m.omen != Omen::Dart || kind.missile().is_some(), "{} has nothing to throw", f.name);
                }
            }
        }
        assert_eq!(Kind::FirstSleeper.facts().name, "THE FIRST SLEEPER");
        assert_eq!(Kind::StrawKing.facts().name, "THE STRAW KING");
    }
}
