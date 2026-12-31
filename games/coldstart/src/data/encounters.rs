//! What can come one's way that has rules of its own: games, chases, bargains, things that walk past,
//! and people who are not done with one yet. What each of them does is in [`crate::sim::encounters`],
//! what it looks like in [`crate::client`]. How it ends is settled when it begins, and cannot be seen
//! from outside.

use serde::{Deserialize, Serialize};

/// Which of them it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Meeting {
    /// Something on wheels that would rather not be caught.
    Runaway,
    /// Somebody small counts to ten.
    HideAndSeek,
    /// A light that keeps ahead.
    LampAhead,
    /// Move while it looks away.
    RedLight,
    /// A bus that has not stopped for nine years.
    NightBus,
    /// Tokens now, more of them later.
    Lender,
    /// Not to be opened before tomorrow.
    Parcel,
    /// Two under two beams, and one pair of hands.
    TwoVoices,
    /// Three wires, one of them the right one.
    Wires,
    /// Two plates that want to be held down at once.
    TwoPlates,
    /// Somebody with a candle that must not go out.
    LanternWalk,
    /// Ten paces, turn, and not before the bell.
    TenPaces,
    /// The furniture is leaving.
    Stampede,
    /// A thing under a cloth, to whoever pays most.
    Auction,
    /// It only walks while nobody looks.
    BehindYou,
    /// Where the ring lies the lightning comes down.
    LooseSky,
    /// A house on legs. It is shy.
    WalkingHouse,
    /// Four bells and a tune to give back.
    Bells,
    /// Three cups and a ball.
    Cups,
    /// They carry somebody past. Walk along, quietly.
    Funeral,
    /// Something enormous that cannot get up.
    Giant,
    /// It loses a box at every bend.
    MovingVan,
    /// A bride here, a groom somewhere else.
    Wedding,
    /// They sleep, round something worth having.
    Sleepers,
    /// One chair too few.
    Chairs,
    /// Hung on more balloons than he meant to be.
    BalloonMan,
    /// The mail goes over. It could come down.
    AirMail,
    /// A light that goes round, and what it guards.
    Searchlight,
    /// Take me in before the siren.
    Shelter,
    /// Three heads, and one that tells the truth.
    Liars,
    /// The same one, every few days, and better each time.
    Rival,
    /// Somebody knocks from under the ice.
    UnderIce,
    /// There is a price on somebody, and the face looks familiar.
    YourFace,
    /// Somebody one has met before, about what was done then. Never by chance.
    CallsAgain,
    // The small ones: a few seconds, and on.
    /// The wind has something.
    Blown,
    /// Somebody on the way to somewhere else.
    PasserBy,
    /// One token, and another, and another.
    Trail,
    /// Down it comes.
    Falling,
    /// It walks along for a while, as if it had always done so.
    Cat,
}

/// What it does for whoever meets it. No two alike come one after the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Flavour { Danger, Wonder, Humour, Loot, Story, People }

/// Where it can begin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    /// On open ground ahead, out of sight, with this many metres free all round.
    Ahead(f32),
    /// The same, beside a road.
    Road(f32),
    /// It comes past, out of the fog and into it again.
    Past,
    /// The same, overhead.
    Over,
    /// Where nobody looks just now.
    Behind,
    /// On a frozen lake.
    Ice,
    /// Right there: it comes from the sky or on the wind.
    Here,
}

/// At what hour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When { Always, Light, Dark, BeforeTheSiren }

/// All there is to know of one of them.
pub struct Facts {
    pub name: &'static str,
    pub flavour: Flavour,
    /// Only a moment: something else may follow soon.
    pub small: bool,
    pub place: Where,
    pub when: When,
    /// How often, next to the others. 0 is never by chance.
    pub weight: f32,
    /// In how many ways it can turn out.
    pub fates: u8,
    /// Heard or thought when it begins: one of them.
    pub calls: &'static [&'static str],
}

use Flavour::{Danger, Humour, Loot, People, Story, Wonder};
use Where::{Ahead, Behind, Here, Ice, Over, Past, Road};
use When::{Always, BeforeTheSiren, Dark, Light};

#[allow(clippy::too_many_arguments)]
const fn f(name: &'static str, flavour: Flavour, small: bool, place: Where, when: When, weight: f32, fates: u8, calls: &'static [&'static str]) -> Facts {
    Facts { name, flavour, small, place, when, weight, fates, calls }
}

static FACTS: [Facts; Meeting::MANY] = [
    f("SOMETHING ON WHEELS", Humour, false, Ahead(1.0), Always, 1.6, 4, &["SQUEAK. SQUEAK. IT STOPS WHEN YOU STOP.", "A TROLLEY. IT LOOKS AT YOU. HOW DOES IT LOOK AT YOU?"]),
    f("HIDE AND SEEK", People, false, Ahead(2.5), Light, 1.3, 3, &["ONE. TWO. THREE. WILL YOU PLAY? NOBODY EVER PLAYS.", "I'M THE BEST AT HIDING. I HID FROM ALL OF IT."]),
    f("A LIGHT, AHEAD", Wonder, false, Ahead(0.6), Always, 1.6, 4, &["A LIGHT. IT WAITS FOR YOU. IT DOES NOT WAIT LONG."]),
    f("RED LIGHT, GREEN LIGHT", Danger, false, Ahead(2.0), Always, 1.3, 3, &["RED. GREEN. RED. SHE NEVER BLINKS.", "WHEN IT IS RED NOBODY MOVES. NOBODY."]),
    f("LINE 13", Danger, false, Past, Always, 1.4, 4, &["A HORN. BRAKES, THAT DO NOT.", "THE 13 IS RUNNING. NOBODY IS DRIVING IT."]),
    f("MR PENNY LENDS", People, false, Road(1.2), Always, 1.1, 1, &["SHORT OF TOKENS? EVERYBODY IS. I AM NOT.", "NO PAPERS! NO QUESTIONS! ONLY A VERY GOOD MEMORY!"]),
    f("NOT BEFORE TOMORROW", Story, false, Road(1.2), Always, 1.1, 2, &["YOU HAVE AN HONEST FACE. IS IT YOURS? CAN YOU KEEP SOMETHING?"]),
    f("TWO VOICES", People, false, Ahead(3.0), Always, 1.4, 3, &["OVER HERE! NOT HIM! ME!", "HELP! DON'T LISTEN TO THE OTHER ONE!"]),
    f("RED, BLUE OR YELLOW", Danger, false, Ahead(1.2), Always, 1.3, 4, &["BEEP. BEEP. BEEP. SOMEBODY PAINTED A SMILE ON IT."]),
    f("BOTH AT ONCE", Loot, false, Ahead(2.0), Always, 1.3, 3, &["TWO PLATES IN THE GROUND, AND SOMETHING HEAVY BETWEEN THEM."]),
    f("SHE CARRIES THE FLAME", Story, false, Ahead(1.0), Always, 1.2, 3, &["WALK WITH ME? IT GOES OUT WHEN NOBODY IS THERE.", "IT HAS BURNED SINCE THE LAST MORNING. IT MUST NOT GO OUT."]),
    f("TEN PACES", People, false, Ahead(2.0), Always, 1.2, 3, &["TEN PACES. THEN THE BELL. I HOPE YOU ARE BETTER THAN THE LAST ONE."]),
    f("THE FURNITURE IS LEAVING", Humour, false, Past, Always, 1.4, 3, &["THE GROUND SHAKES. CHAIRS. IT IS CHAIRS.", "IS THAT A WARDROBE? IS IT RUNNING?"]),
    f("GOING, GOING", Humour, false, Ahead(2.5), Light, 1.3, 4, &["LOT NINE! WHO WILL START ME AT FIFTEEN? THE LADY WITH NO ARMS!"]),
    f("STEPS BEHIND YOU", Danger, false, Behind, Always, 1.5, 4, &["YOU STOP. THE STEPS TAKE ONE MORE."]),
    f("THE SKY IS OUT OF ORDER", Danger, false, Ahead(2.0), Always, 1.2, 3, &["YOUR TEETH TASTE OF COPPER. DO NOT STAND IN THE RINGS."]),
    f("A HOUSE, WALKING", Wonder, false, Past, Always, 1.5, 3, &["A HOUSE GOES BY. SLOWLY. IT IS SHY. DO NOT RUN.", "THE CHIMNEY SMOKES. THE FRONT STEPS ARE A LITTLE OUT OF BREATH."]),
    f("FOUR BELLS", Wonder, false, Ahead(3.0), Always, 1.2, 3, &["A TUNE. IT STOPS, AND WAITS FOR SOMEBODY TO GIVE IT BACK."]),
    f("THREE CUPS", Humour, false, Ahead(1.4), Always, 1.4, 3, &["WHERE IS IT? WHERE IS IT? THE HAND IS QUICKER THAN THE LENS!"]),
    f("SOMEBODY'S FUNERAL", Story, false, Past, Always, 1.2, 3, &["HATS OFF. LAMPS OUT. WALK.", "THEY CARRY IT ON THEIR SHOULDERS. IT DOES NOT SEEM HEAVY."]),
    f("IT CANNOT GET UP", Story, false, Ahead(4.0), Always, 1.0, 2, &["IT BREATHES. THE WHOLE STREET BREATHES WITH IT."]),
    f("MOVING DAY", Loot, false, Past, Always, 1.4, 3, &["AN ENGINE, FAR TOO FAST. BOXES, FAR TOO LOOSE."]),
    f("SHE IS STILL WAITING", People, false, Ahead(2.0), Light, 1.2, 3, &["HAVE YOU SEEN HIM? HE HAS A FLOWER, HERE. HE IS ONLY NINE YEARS LATE."]),
    f("DO NOT WAKE THEM", Danger, false, Ahead(3.0), Always, 1.3, 3, &["SNORING. SEVEN DIFFERENT KINDS. SOMETHING SHINES IN THE MIDDLE."]),
    f("ONE CHAIR TOO FEW", Humour, false, Ahead(3.0), Always, 1.2, 3, &["ROUND AND ROUND THE CHAIRS! WHEN IT STOPS, SIT!"]),
    f("HE WANTED TO SEE THE SUN", Wonder, false, Over, Always, 1.3, 3, &["DOWN THERE! HELLO! COULD YOU SHOOT ME? A LITTLE?", "TOO MANY! I TOOK TOO MANY!"]),
    f("AIR MAIL", Loot, false, Over, Always, 1.4, 4, &["PROPELLERS. THE MAIL GOES OVER. THE STRING LOOKS THIN."]),
    f("THE LIGHT GOES ROUND", Danger, false, Ahead(2.5), Dark, 1.6, 3, &["STAND IN THE LIGHT AND BE COUNTED. STAND IN THE LIGHT."]),
    f("BEFORE THE SIREN", People, false, Ahead(1.0), BeforeTheSiren, 7.0, 2, &["PLEASE. ANYWHERE WITH A ROOF. BEFORE IT RINGS. PLEASE."]),
    f("THREE HEADS", Humour, false, Ahead(2.5), Always, 1.2, 1, &["DIG HERE! NOT THERE! DON'T LISTEN TO HIM!"]),
    f("THE ONE WHO KEEPS COUNT", Danger, false, Ahead(1.2), Always, 0.9, 1, &["YOU. YES. YOU WILL DO. LET ME WRITE THIS DOWN."]),
    f("KNOCKING, FROM BELOW", Wonder, false, Ice, Always, 4.0, 3, &["KNOCK. UNDER YOUR FEET. KNOCK. IT FOLLOWS YOU."]),
    f("THAT IS YOUR FACE", People, false, Road(1.0), Always, 1.0, 3, &["A NEW POSTER. THE NOSE IS WRONG. THE REST IS YOU."]),
    f("SOMEBODY YOU KNOW", Story, false, Ahead(0.8), Always, 0.0, 1, &["THERE YOU ARE."]),
    f("THE WIND HAS SOMETHING", Loot, true, Here, Always, 2.2, 4, &["SOMETHING BLOWS ACROSS THE ROAD."]),
    f("SOMEBODY GOES BY", People, true, Past, Always, 2.2, 4, &["EVENING.", "MIND THE THIRD LAMP. IT ISN'T ONE.", "THEY SAY SOMEBODY LIT A FIRE. A REAL ONE.", "DON'T STOP ON MY ACCOUNT. I NEVER DO.", "I LEFT THE OVEN ON. NINE YEARS AGO."]),
    f("ONE, AND ANOTHER", Loot, true, Ahead(0.6), Always, 1.6, 3, &["A TOKEN, ON THE GROUND. AND ANOTHER. AND ANOTHER."]),
    f("DOWN IT COMES", Wonder, true, Here, Always, 1.4, 2, &["THE FOG LIGHTS UP FROM ABOVE."]),
    f("A TIN CAT", Humour, true, Behind, Always, 1.6, 3, &["MRP."]),
];

impl Meeting {
    pub const MANY: usize = 39;
    #[rustfmt::skip]
    pub const ALL: [Meeting; Meeting::MANY] = [
        Self::Runaway, Self::HideAndSeek, Self::LampAhead, Self::RedLight, Self::NightBus, Self::Lender, Self::Parcel, Self::TwoVoices, Self::Wires, Self::TwoPlates, Self::LanternWalk, Self::TenPaces, Self::Stampede, Self::Auction, Self::BehindYou, Self::LooseSky,
        Self::WalkingHouse, Self::Bells, Self::Cups, Self::Funeral, Self::Giant, Self::MovingVan, Self::Wedding, Self::Sleepers, Self::Chairs, Self::BalloonMan, Self::AirMail, Self::Searchlight, Self::Shelter, Self::Liars, Self::Rival, Self::UnderIce, Self::YourFace, Self::CallsAgain,
        Self::Blown, Self::PasserBy, Self::Trail, Self::Falling, Self::Cat,
    ];
    pub fn facts(self) -> &'static Facts {
        &FACTS[self as usize]
    }
}

/// Why somebody calls again, days later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Later {
    /// Tokens were lent.
    Loan,
    /// The parcel was kept shut, or it was not.
    ParcelKept,
    ParcelOpened,
    /// Whoever was pulled out was worth it, or was not.
    Grateful,
    Robber,
    /// What was mended comes when it is needed; what was finished had a brother.
    GiantFriend,
    GiantBrother,
    /// They want to go on where they stopped.
    Rival,
    /// They were given a roof for the night.
    Guest,
    /// They have seen the poster.
    Hunters,
}

/// What those say who only pass, once they are spoken to.
pub const SMALL_TALK: [&str; 12] = [
    "LEFT, LEFT, RIGHT. OR WAS THAT THE WAY TO MY SISTER'S?", "I SELL SHADE. IT'S A BAD YEAR.", "DO YOU KNOW WHAT I MISS? QUEUES.", "I'VE COUNTED MY STEPS SINCE THE COAST. DON'T TALK TO ME, I'LL... OH NO.",
    "IF YOU SEE A TALL ONE WITH A HAT, YOU DIDN'T SEE ME.", "THE FOG'S THINNER THAN YESTERDAY. DON'T YOU THINK? SAY YES.", "MY LAMP TALKS TO ME. IT SAYS HELLO.", "I WAS A STATUE FOR TWO YEARS. IT'S STEADY WORK.",
    "SOMEBODY'S PLANTING SOMETHING UP NORTH. IN THE DARK! GOOD FOR THEM.", "KEEP YOUR FEET DRY AND YOUR BATTERY WARM. MY MOTHER SAID THAT. SHE WAS A KETTLE.", "THEY TURNED IT OFF, YOU KNOW. IT DIDN'T GO OUT. THEY TURNED IT OFF.", "NICE GUN. IS IT HAPPY?",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_in_order_and_say_something() {
        for (n, m) in Meeting::ALL.into_iter().enumerate() {
            assert_eq!(n, m as usize);
            let f = m.facts();
            assert!(!f.calls.is_empty() && f.fates > 0, "{}", f.name);
        }
        assert!(Meeting::ALL.iter().filter(|m| !m.facts().small && m.facts().weight > 0.0).count() >= 30);
    }

    #[test]
    fn there_is_enough_of_every_flavour() {
        for v in [Danger, Wonder, Humour, Loot, Story, People] { assert!(Meeting::ALL.iter().filter(|m| m.facts().flavour == v && m.facts().weight > 0.0).count() >= 4, "{v:?}") }
    }
}
