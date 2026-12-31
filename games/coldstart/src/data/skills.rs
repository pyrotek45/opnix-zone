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

/// Chosen, one for each level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Perk {
    // Alone.
    SteadyHands, Pockets, NightEyes, Insulated, LongStride, SecondWind, Reaper, Counterweight, Tinkerer, Frugal, Locksmith, LightFeet,
    Executioner, HotBarrel, GlassJaw, Carpenter, Slowburn, Magpie,
    // Together.
    Campfire, Medic, BackToBack, Shotgun, Quartermaster, Anthem, LastOneUp, Roadie,
}

impl Perk {
    #[rustfmt::skip]
    pub const ALL: [Perk; 26] = [
        Self::SteadyHands, Self::Pockets, Self::NightEyes, Self::Insulated, Self::LongStride, Self::SecondWind, Self::Reaper, Self::Counterweight, Self::Tinkerer, Self::Frugal, Self::Locksmith, Self::LightFeet,
        Self::Executioner, Self::HotBarrel, Self::GlassJaw, Self::Carpenter, Self::Slowburn, Self::Magpie,
        Self::Campfire, Self::Medic, Self::BackToBack, Self::Shotgun, Self::Quartermaster, Self::Anthem, Self::LastOneUp, Self::Roadie,
    ];
    /// The first of those that do something for friends.
    pub const TOGETHER: usize = 18;

    pub fn name(self) -> &'static str {
        [
            "STEADY HANDS", "POCKETS", "NIGHT EYES", "INSULATED", "LONG STRIDE", "SECOND WIND", "REAPER", "COUNTERWEIGHT", "TINKERER", "FRUGAL", "LOCKSMITH", "LIGHT FEET", "EXECUTIONER", "HOT BARREL", "GLASS JAW", "CARPENTER", "SLOW BURN",
            "MAGPIE", "CAMPFIRE STORIES", "FIELD MEDIC", "BACK TO BACK", "RIDING SHOTGUN", "QUARTERMASTER", "ANTHEM", "LAST ONE UP", "ROADIE",
        ][self as usize]
    }
    pub fn about(self) -> &'static str {
        [
            "RELOAD A THIRD FASTER.", "CARRY HALF AS MUCH AGAIN.", "SEE FURTHER INTO THE DARK.", "THE COLD TAKES HALF AS MUCH.", "RUN A TENTH FASTER, FOR LESS BREATH.", "ONCE A NIGHT, WHAT WOULD FINISH YOU DOES NOT.",
            "A KILL WITH A BLADE GIVES BACK HEALTH.", "HEAVY BLOWS STAGGER TWICE AS MUCH.", "TAKING THINGS APART GIVES HALF AS MUCH AGAIN.", "ONE ROUND IN SIX IS STILL IN THE GUN.", "LOCKS GIVE YOU TWICE THE ROOM.", "THEY HEAR YOU HALF AS FAR OFF.",
            "WHAT IS STAGGERED TAKES HALF AS MUCH AGAIN.", "THE FIRST ROUND AFTER A RELOAD HITS TWICE AS HARD.", "DO A THIRD MORE. TAKE A FIFTH MORE.", "BOARDS HOLD TWICE AS LONG, AND COST THE SAME.", "FIRE, SHOCK, ACID AND FROST TAKE HOLD MORE OFTEN.",
            "MORE TOKENS AND ROUNDS IN EVERYTHING.", "EVERYBODY AT YOUR FIRE LEARNS A QUARTER MORE.", "GET FRIENDS UP TWICE AS FAST. THEY GET UP WITH MORE.", "STANDING NEAR A FRIEND, BOTH OF YOU DO A SIXTH MORE.",
            "FROM ANY SEAT BUT THE DRIVER'S YOUR SHOTS ARE STEADY AND HIT HARDER.", "ROUNDS YOU PICK UP ARE PICKED UP FOR EVERYBODY NEAR, AS WELL.", "WHAT YOU PLAY ON THE GUITAR LASTS TWICE AS LONG.", "WITH A FRIEND DOWN YOU DO HALF AS MUCH AGAIN.",
            "CARS YOU SIT IN DRINK LESS AND BREAK LESS.",
        ][self as usize]
    }
    pub fn together(self) -> bool {
        self as usize >= Self::TOGETHER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perks_are_in_order() {
        for (i, p) in Perk::ALL.iter().enumerate() {
            assert_eq!(*p as usize, i);
        }
        assert!(Perk::Campfire.together() && !Perk::Magpie.together());
    }
}
