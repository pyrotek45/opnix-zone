//! How each guardian makes something of itself: what it does while it waits, how it comes on
//! before the fight, what hangs in the air about it, and what it says when it turns on you.

use super::{arms::Element, foes::Kind};
use serde::{Deserialize, Serialize};

/// Seconds an entrance takes the first time, and when they have met before.
pub const ENTRANCE: f32 = 9.8;
pub const MET: f32 = 2.2;
/// The end of an entrance: the shout, and the way it is thrown at you.
pub const SHOUT: f32 = 0.9;
/// Nothing cuts an entrance short before this.
pub const HEARD_OUT: f32 = 1.1;
/// Seconds it takes to change, part way through a fight.
pub const TURN: f32 = 2.8;
/// How far into that what it has become breaks out of it.
pub const TURN_BREAKS: f32 = 1.7;
/// Seconds it is pleased with itself. It is open all that while.
pub const TAUNT: f32 = 1.7;
/// Blows it has to land, with none in return, before it is.
pub const TAUNT_AFTER: u8 = 2;
/// Seconds from its last wound until what is in it gets out.
pub const BURST: f32 = 2.5;
/// Seconds after that for which it has the picture to itself.
pub const SEEN_OUT: f32 = 1.5;
/// And until there is nothing left.
pub const GONE: f32 = 4.6;

/// What a guardian does when it wants the whole room to see: larger than any blow, told by light
/// on the floor, and never to be blocked. Step out of what is marked; dodge through what runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Feat {
    /// Up out of sight, and down again on whoever it was looking at.
    Fall,
    /// Off the floor with its arms up, while light comes down wherever anybody stands.
    Rain,
    /// The floor struck, over and over, and a ring running out from each.
    Rings,
    /// Lines of light walking out from its feet to the walls.
    Spokes,
    /// The floor in slices, every other one lit; and then those between.
    Slices,
    /// Walls of light turning about it, to be dodged through as they come round.
    Beams,
}

impl Feat {
    /// All of them, in the order they are sent by.
    pub const ALL: [Self; 6] = [Self::Fall, Self::Rain, Self::Rings, Self::Spokes, Self::Slices, Self::Beams];
}

/// Seconds between one feat and the next, in each part of its fight.
pub const FEAT_EVERY: [f32; 3] = [12.0, 9.5, 7.0];
/// Seconds from the end of its entrance, or of a change, to the first.
pub const FIRST_FEAT: f32 = 5.0;
pub const FEAT_AFTER_TURN: f32 = 0.4;
/// Seconds it stands open when one is over.
pub const SPENT: f32 = 1.9;

/// What a body does with itself to be looked at. Each is one pose, come to slowly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
    /// Down on one knee, head bowed; then all the way up.
    Kneel,
    /// Off the floor, arms open.
    Float,
    /// Its back to you. It knows.
    Turned,
    /// Folded up small, and then joint by joint far too tall.
    Unfold,
    /// Up on its back legs, or as near as it has.
    Rear,
    /// Arms wide, chest open, whatever is in there lit.
    Kindle,
    /// One arm out, and down to the floor.
    Bow,
    /// It stands as you stand.
    Mirror,
}

/// What hangs in the air about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    /// Rising, and going out.
    Embers,
    /// Slow, and up, like the dust in a church.
    Motes,
    /// Down, and across.
    Snow,
    /// Up out of the floor, falling back.
    Drops,
    /// Chaff, going round.
    Chaff,
    /// Nothing, in pieces.
    Dark,
}

/// All there is to know of one entrance.
#[derive(Debug)]
pub struct Entrance {
    pub kind: Kind,
    /// Under its name.
    pub title: &'static str,
    /// What is said, or heard, while it gets up.
    pub says: &'static str,
    /// As it is found, and as it shows itself.
    pub waits: Posture,
    pub shows: Posture,
    pub air: Air,
    /// Linear colour of its light.
    pub light: [f32; 3],
    /// Metres it comes toward you while it shows itself.
    pub walks: f32,
    /// At two thirds of its life, and at one third.
    pub turns: [&'static str; 2],
    pub taunts: [&'static str; 2],
    /// What it does before everybody: one from the start, one more with the first change, and
    /// two with the last.
    pub feats: [Feat; 4],
}

impl Entrance {
    /// Its next feat, after so many in this part of its fight: first the new one, then those it
    /// has shown already.
    pub fn feat(&self, part: usize, done: usize) -> Feat {
        const HAS: [usize; 3] = [1, 2, 4];
        let part = part.min(HAS.len() - 1);
        let (new, all) = (part, HAS[part]);
        self.feats[(new + done) % all]
    }

    /// What its changes run out along the floor as.
    pub fn element(&self) -> Element {
        match self.air {
            Air::Embers => Element::Fire,
            Air::Motes | Air::Chaff => Element::Toll,
            Air::Snow | Air::Drops => Element::Frost,
            Air::Dark => Element::Light,
        }
    }
}

use Feat::{Beams, Fall, Rain, Rings, Slices, Spokes};

const EMBER: [f32; 3] = [1.0, 0.36, 0.08];
const TALLOW: [f32; 3] = [1.0, 0.70, 0.30];
const DEEP: [f32; 3] = [0.16, 0.62, 0.70];
const MOON: [f32; 3] = [0.55, 0.72, 1.0];
const MOSS: [f32; 3] = [0.42, 1.0, 0.46];
const VEIN: [f32; 3] = [0.90, 0.08, 0.07];
const VIOLET: [f32; 3] = [0.56, 0.26, 0.86];

static ENTRANCES: [Entrance; 18] = [
    Entrance {
        kind: Kind::Choirless, title: "WHO KEEPS THE HOURS FOR NOBODY", says: "SOMEBODY IS STILL COUNTING. HE STOPS WHEN HE SEES YOU.",
        waits: Posture::Kneel, shows: Posture::Kindle, air: Air::Motes, light: TALLOW, walks: 0.0,
        turns: ["HE RINGS UP THE BONES.", "HE RINGS THEM UP AGAIN."], taunts: ["HE BEATS TIME WITH ONE HAND. YOU ARE BEHIND.", "ONE, TWO, HE NODS. ONE, TWO."],
        feats: [Rings, Spokes, Slices, Beams],
    },
    Entrance {
        kind: Kind::Ferrywife, title: "WHO TAKES THEM ACROSS", says: "THE WATER GOES STILL SO THAT IT CAN HEAR HER.",
        waits: Posture::Turned, shows: Posture::Float, air: Air::Drops, light: DEEP, walks: 1.0,
        turns: ["SHE GOES ROUND BEHIND.", "SHE PUTS OUT THE LIGHT."], taunts: ["SHE HOLDS OUT HER HAND FOR THE FARE.", "YOU ARE HEAVIER THAN YOU LOOK, SHE SAYS."],
        feats: [Rain, Fall, Beams, Rings],
    },
    Entrance {
        kind: Kind::Hourwarden, title: "WOUND FOR THE LAST TIME", says: "THE KEY IN HIS BACK BEGINS TO TURN. NOBODY IS TURNING IT.",
        waits: Posture::Kneel, shows: Posture::Unfold, air: Air::Motes, light: TALLOW, walks: 0.0,
        turns: ["THE HOUR STRIKES.", "THE LAST HOUR STRIKES."], taunts: ["HE LOOKS AT YOU AS ONE LOOKS AT A CLOCK.", "LATE, SAYS SOMETHING IN HIM. LATE. LATE."],
        feats: [Spokes, Beams, Rings, Slices],
    },
    Entrance {
        kind: Kind::LanternStag, title: "THE ONLY LIGHT IN THE WOOD", says: "EVERY TREE HERE IS LEANING THE SAME WAY. TOWARD IT.",
        waits: Posture::Turned, shows: Posture::Rear, air: Air::Motes, light: MOSS, walks: 0.0,
        turns: ["THE TREES LEAN IN TO SEE.", "THE LANTERN IN ITS HORNS IS THE ONLY ONE LIT."], taunts: ["IT LOWERS ITS HEAD, SO THAT YOU MAY SEE WHO IS IN THE LANTERN.", "IT PAWS THE GROUND, AND THE GROUND LETS IT."],
        feats: [Fall, Slices, Rain, Beams],
    },
    Entrance {
        kind: Kind::Bellfounder, title: "WHO POURED ALL NINE", says: "HE PUTS DOWN HIS LADLE. HE HAS BEEN WAITING FOR MORE METAL.",
        waits: Posture::Turned, shows: Posture::Kindle, air: Air::Embers, light: EMBER, walks: 1.6,
        turns: ["HE OPENS THE KILN DOOR IN HIS CHEST.", "LET IT TAKE FROM ME INSTEAD, HE SAYS. LET IT TAKE FROM ME."], taunts: ["HE LISTENS TO HOW YOU RING.", "THIN, HE SAYS. THERE IS TIN IN YOU."],
        feats: [Rings, Fall, Slices, Beams],
    },
    Entrance {
        kind: Kind::OtherHesk, title: "WHO TAUGHT YOU EVERYTHING", says: "STAND UP STRAIGHT, HE SAYS. LET ME LOOK AT YOU.",
        waits: Posture::Turned, shows: Posture::Mirror, air: Air::Dark, light: MOON, walks: 2.6,
        turns: ["MOVE LATE, HE SAYS. EVERYONE MOVES TOO SOON.", "WHOSE ROOM IS IT, HE SAYS. WHOSE ROOM IS IT."], taunts: ["AGAIN, HE SAYS. FROM THE BEGINNING.", "I SHOWED YOU THAT, HE SAYS. I SHOWED YOU THE ANSWER, TOO."],
        feats: [Fall, Spokes, Beams, Rings],
    },
    Entrance {
        kind: Kind::Choirmother, title: "WHO SINGS THEM DOWN", says: "SHE OPENS HER MOUTH, AND EVERY CANDLE LEANS AWAY FROM IT.",
        waits: Posture::Turned, shows: Posture::Float, air: Air::Snow, light: MOON, walks: 1.0,
        turns: ["THE CHILDREN COME IN ON THE SECOND VERSE.", "SHE OPENS HER MOUTH FOR VERSE NINE. NOTHING COMES OUT."], taunts: ["SHE HOLDS THE NOTE. SHE CAN HOLD IT ALL NIGHT.", "FLAT, SHE SAYS, KINDLY."],
        feats: [Rain, Beams, Rings, Slices],
    },
    Entrance {
        kind: Kind::Mae, title: "TONGUE-CUTTER", says: "SHE WIPES HER EYES WITH THE HAND THAT HAS THE KNIFE IN IT.",
        waits: Posture::Turned, shows: Posture::Mirror, air: Air::Motes, light: VEIN, walks: 2.4,
        turns: ["\"THAT'S IT. LATER. LATER THAN THAT.\"", "SHE IS CRYING, AND SHE HASN'T SLOWED DOWN AT ALL."], taunts: ["\"STAY DOWN. PLEASE. I'LL CARRY YOU. I ALWAYS DO.\"", "\"YOU'RE LOOKING AT THE KNIFE. LOOK AT ME.\""],
        feats: [Fall, Slices, Rain, Beams],
    },
    Entrance {
        kind: Kind::FirstSleeper, title: "SIX YEARS OLD", says: "SHE SITS UP IN BED. EVERYTHING STOPS, SO AS NOT TO FRIGHTEN HER.",
        waits: Posture::Unfold, shows: Posture::Float, air: Air::Dark, light: VIOLET, walks: 0.0,
        turns: ["SHE PUTS ON THE WHOLE TOWN, LIKE A COAT THAT IS TOO BIG.", "HUSH."], taunts: ["SHE PUTS ONE FINGER TO HER LIPS.", "IS IT MORNING, SHE SAYS. IT IS NOT."],
        feats: [Rain, Spokes, Slices, Beams],
    },
    Entrance {
        kind: Kind::Miremaw, title: "WHAT THE POND WAS DUG ROUND", says: "THAT WAS NOT AN ISLAND.",
        waits: Posture::Unfold, shows: Posture::Rear, air: Air::Drops, light: DEEP, walks: 0.0,
        turns: ["THE WATER RISES.", "MIREMAW IS HUNGRY."], taunts: ["IT CLACKS, ONE SIDE AND THEN THE OTHER. IT IS LAYING A TABLE.", "IT TASTES WHERE YOU WERE STANDING."],
        feats: [Rings, Fall, Beams, Rain],
    },
    Entrance {
        kind: Kind::FifthDelver, title: "WHO WENT DOWN BEFORE YOU", says: "IT HAS YOUR BOOTS ON. IT SHOWS YOU THAT THEY ARE YOURS.",
        waits: Posture::Turned, shows: Posture::Mirror, air: Air::Dark, light: VEIN, walks: 2.0,
        turns: ["IT SMILES WHEN YOU DO. A LITTLE AFTER.", "I REMEMBER THIS PART, IT SAYS."], taunts: ["THIS IS WHERE I DIED TOO, IT SAYS.", "IT WAITS FOR YOU TO TRY THE OTHER ONE."],
        feats: [Fall, Beams, Rings, Slices],
    },
    Entrance {
        kind: Kind::StrawKing, title: "FORTY YEARS OF PRACTICE", says: "EVERY POST IN THE BARN TURNS ROUND TO SEE.",
        waits: Posture::Kneel, shows: Posture::Kindle, air: Air::Chaff, light: TALLOW, walks: 0.8,
        turns: ["FORTY YEARS OF STRAW GETS UP.", "AGAIN, SAYS THE KING. AGAIN. AGAIN."], taunts: ["HE SETS HIMSELF BACK UP AS HE WAS, AND WAITS.", "THE STRAW LAUGHS. IT IS ONLY DRY."],
        feats: [Spokes, Slices, Fall, Beams],
    },
    Entrance {
        kind: Kind::NightNurse, title: "WHO SAT UP WITH THEM", says: "THERE, SHE SAYS. YOU SHOULD NOT BE OUT OF BED.",
        waits: Posture::Turned, shows: Posture::Float, air: Air::Snow, light: MOON, walks: 1.4,
        turns: ["SHE PUTS ANOTHER ONE ON THE FIRE. THERE IS NO FIRE.", "GO BACK TO SLEEP, SHE SAYS. IT IS ONLY SNOW."], taunts: ["SHE FEELS FOR YOUR FOREHEAD, FROM THERE.", "YOU ARE COLD, SHE SAYS, PLEASED."],
        feats: [Rain, Spokes, Slices, Beams],
    },
    Entrance {
        kind: Kind::SwallowedWord, title: "WHAT NOBODY SAID IN TIME", says: "IT TAKES A BREATH. ALL THE AIR IN THE ROOM GOES WITH IT.",
        waits: Posture::Unfold, shows: Posture::Rear, air: Air::Drops, light: VEIN, walks: 0.0,
        turns: ["IT HAS ALMOST GOT IT OUT.", "MAMA, IT SAYS."], taunts: ["IT PRACTISES THE SHAPE OF IT AT YOU.", "M, IT SAYS. M. M."],
        feats: [Rings, Rain, Beams, Spokes],
    },
    Entrance {
        kind: Kind::KeeperOfNames, title: "WHO CUTS THEM OUT", says: "SHE LICKS A FINGER, AND TURNS TO A NEW PAGE.",
        waits: Posture::Turned, shows: Posture::Unfold, air: Air::Chaff, light: TALLOW, walks: 0.6,
        turns: ["SHE LOOKS YOU UP.", "SHE HAS FOUND THE PAGE WITH YOU ON IT. SHE TAKES OUT THE SMALL SCISSORS."], taunts: ["SHE MAKES A SMALL MARK BY YOUR NAME.", "SHE ASKS HOW IT IS SPELLED."],
        feats: [Spokes, Beams, Rain, Slices],
    },
    Entrance {
        kind: Kind::Ringmaster, title: "TONIGHT, AND EVERY NIGHT", says: "THE LAMPS COME UP. LADIES AND GENTLEMEN, HE SAYS, TO THE EMPTY SEATS.",
        waits: Posture::Turned, shows: Posture::Bow, air: Air::Embers, light: VEIN, walks: 1.8,
        turns: ["LADIES AND GENTLEMEN. THE FALLING ONES.", "HE LOOKS UP AT ONE EMPTY SEAT, AS HE HAS EVERY NIGHT, AND BOWS TO IT."], taunts: ["HE HOLDS HIS HAT OUT TO THE HOUSE. THE HOUSE IS SILENT.", "A LITTLE HIGHER NEXT TIME, HE SAYS. THEY CANNOT SEE AT THE BACK."],
        feats: [Fall, Slices, Spokes, Beams],
    },
    Entrance {
        kind: Kind::TenthBell, title: "THE ONE THEY BURIED", says: "IT RINGS ONCE. SOMETHING INSIDE IT KNOCKS BACK.",
        waits: Posture::Kneel, shows: Posture::Kindle, air: Air::Motes, light: TALLOW, walks: 0.0,
        turns: ["THE CRACK RUNS A LITTLE FARTHER.", "THE HAND INSIDE IT IS KNOCKING."], taunts: ["IT HUMS THE NOTE YOU ARE.", "IT SWAYS. IT HAS ALL NIGHT."],
        feats: [Rings, Fall, Slices, Beams],
    },
    Entrance {
        kind: Kind::Collector, title: "WHO HAS ROOM FOR ONE MORE", says: "IT HOLDS UP A HEAD, AND LOOKS FROM IT TO YOU.",
        waits: Posture::Turned, shows: Posture::Unfold, air: Air::Dark, light: VEIN, walks: 1.4,
        turns: ["IT CHANGES ITS HEAD.", "IT TRIES YOURS ON, WITH ITS EYES."], taunts: ["IT MEASURES YOU, WITH A PIECE OF STRING.", "IT PATS THE EMPTY HOOK."],
        feats: [Fall, Rings, Beams, Rain],
    },
];

/// How this one comes on, if it is of those who do.
pub fn entrance(kind: Kind) -> Option<&'static Entrance> {
    ENTRANCES.iter().find(|e| e.kind == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_guardian_has_an_entrance_and_something_to_say() {
        for kind in Kind::all() {
            assert_eq!(kind.is_lord(), entrance(kind).is_some(), "{kind:?}");
        }
        for e in &ENTRANCES {
            assert!(e.turns.iter().chain(&e.taunts).chain([&e.title, &e.says]).all(|line| !line.is_empty() && line.len() < 90), "{:?}", e.kind);
        }
    }

    #[test]
    fn each_part_of_a_fight_opens_with_what_it_has_not_shown_yet() {
        for e in &ENTRANCES {
            for part in 0..3 {
                assert_eq!(e.feat(part, 0), e.feats[part], "{:?}", e.kind);
                // And it goes round all it has by then.
                let has = [1, 2, 4][part];
                let all: Vec<Feat> = (0..has).map(|n| e.feat(part, n)).collect();
                assert!(e.feats[..has].iter().all(|f| all.contains(f)), "{:?} {part}: {all:?}", e.kind);
            }
        }
    }
}
