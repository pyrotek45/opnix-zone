//! Build orders: what to put up and make, and when. Bots play by them, and players can have one
//! shown step by step while they play.

use crate::data::{Kind as K, People, Study};

/// One thing in a build order.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Put(K),
    /// So many of these in all.
    Have(K, u8),
    Learn(Study),
    /// Another headquarters, at the next field of ore.
    Expand,
}

pub struct Plan {
    pub name: &'static str,
    pub people: People,
    /// What it is for, and what beats it.
    pub about: &'static str,
    /// (supply it is time at, what)
    pub steps: &'static [(u8, Step)],
    /// What the army is made of afterwards, and how much of each.
    pub army: &'static [(K, u8)],
    /// Seconds after which a bot goes on its first attack.
    pub push: u16,
}

use Step::*;

pub static PLANS: &[Plan] = &[
    // ---- Anvil ------------------------------------------------------------------------------
    Plan {
        name: "STEADY HANDS", people: People::Anvil, push: 420, about: "ONE YARD, THEN A SECOND BASE. PIKES IN FRONT OF LONGBORES AND HOWITZERS. GOOD AGAINST EVERYTHING, BEST AGAINST NOTHING.",
        steps: &[(14, Put(K::Hab)), (16, Put(K::Muster)), (16, Put(K::Smelter)), (19, Have(K::Pike, 2)), (20, Expand), (21, Put(K::Hab)), (22, Put(K::Shop)), (24, Have(K::Bulwark, 2)), (28, Put(K::Muster)), (30, Put(K::Armory)), (31, Put(K::Smelter)), (32, Learn(Study::Redline)), (34, Have(K::Howitzer, 1)), (38, Put(K::Muster)), (40, Learn(Study::Arms))],
        army: &[(K::Pike, 6), (K::Longbore, 3), (K::Bulwark, 2), (K::Howitzer, 2), (K::Fieldhand, 1)],
    },
    Plan {
        name: "BREAD RIOT", people: People::Anvil, push: 225, about: "THREE YARDS AND NO SECOND BASE. PIKES AND BULWARKS AT THEIR DOOR BEFORE THEY ARE READY. IF IT IS HELD, YOU ARE BEHIND.",
        steps: &[(14, Put(K::Hab)), (15, Put(K::Muster)), (16, Put(K::Muster)), (18, Have(K::Pike, 2)), (19, Put(K::Hab)), (22, Put(K::Muster)), (24, Have(K::Bulwark, 2)), (26, Put(K::Hab)), (34, Put(K::Hab)), (40, Expand)],
        army: &[(K::Pike, 8), (K::Bulwark, 3)],
    },
    Plan {
        name: "THE POST IS HERE", people: People::Anvil, push: 330, about: "WASPS AMONG THEIR WORKERS WHILE YOU TAKE BASES. EVERY MINUTE THEY SPEND AT HOME IS YOURS. A SPINE OR TWO STOPS IT.",
        steps: &[(14, Put(K::Hab)), (16, Put(K::Muster)), (16, Put(K::Smelter)), (19, Have(K::Pike, 1)), (20, Expand), (21, Put(K::Shop)), (22, Put(K::Hab)), (26, Have(K::Wasp, 4)), (30, Put(K::Armory)), (32, Put(K::Hab)), (34, Learn(Study::Drives)), (36, Put(K::Shop)), (38, Put(K::Smelter)), (44, Expand)],
        army: &[(K::Wasp, 4), (K::Howitzer, 3), (K::Bulwark, 2), (K::Burr, 1), (K::Pike, 5)],
    },
    Plan {
        name: "DEAF CREWS", people: People::Anvil, push: 560, about: "GUNS THAT DIG IN, BURRS ON THE PATHS, AND ONE SLOW STEP AFTER ANOTHER. WALKS OVER THE GROUND, WEAK AGAINST THE SKY.",
        steps: &[(14, Put(K::Hab)), (16, Put(K::Muster)), (16, Put(K::Smelter)), (19, Have(K::Bulwark, 1)), (20, Put(K::Shop)), (21, Expand), (22, Put(K::Hab)), (24, Put(K::Armory)), (26, Put(K::Smelter)), (28, Have(K::Burr, 2)), (30, Have(K::Howitzer, 2)), (34, Put(K::Shop)), (38, Learn(Study::Optics)), (42, Put(K::Sentry)), (46, Put(K::Shop)), (50, Learn(Study::Drives)), (54, Expand)],
        army: &[(K::Howitzer, 5), (K::Bulwark, 3), (K::Burr, 1), (K::Lance, 1), (K::Pike, 5), (K::Kettle, 1), (K::Wrecker, 1)],
    },
    Plan {
        name: "CROP DUSTERS", people: People::Anvil, push: 440, about: "KESTRELS OVER THE CLIFFS, WHERE NOTHING LOOKS UP. PUNISHES WHO FORGOT ABOUT THE AIR. BARBS AND PRISMS END IT.",
        steps: &[(14, Put(K::Hab)), (16, Put(K::Muster)), (16, Put(K::Smelter)), (19, Have(K::Pike, 2)), (20, Expand), (21, Put(K::Smelter)), (22, Put(K::Skydock)), (24, Put(K::Hab)), (28, Have(K::Kestrel, 2)), (32, Put(K::Skydock)), (34, Put(K::Armory)), (38, Learn(Study::Arms)), (44, Put(K::Muster)), (50, Expand)],
        army: &[(K::Kestrel, 6), (K::Pike, 5), (K::Lance, 1), (K::Fieldhand, 1)],
    },
    Plan {
        name: "PATIENCE", people: People::Anvil, push: 800, about: "THREE BASES, WALLS, AND THEN TITANS WITH FIELDHANDS AT THEIR HEELS. UNSTOPPABLE IF NOBODY STOPS IT EARLY.",
        steps: &[(14, Put(K::Hab)), (16, Put(K::Muster)), (17, Put(K::Smelter)), (19, Expand), (20, Have(K::Pike, 3)), (22, Put(K::Hab)), (24, Put(K::Shop)), (26, Put(K::Sentry)), (28, Put(K::Armory)), (30, Put(K::Smelter)), (34, Have(K::Howitzer, 2)), (38, Expand), (42, Put(K::Gantry)), (46, Learn(Study::Arms)), (50, Put(K::Smelter)), (52, Put(K::Shop)), (58, Have(K::Titan, 1)), (64, Learn(Study::Tending))],
        army: &[(K::Titan, 4), (K::Longbore, 3), (K::Fieldhand, 2), (K::Bulwark, 2), (K::Pike, 3), (K::Pennant, 1), (K::Wrecker, 1)],
    },
    // ---- Bloom ------------------------------------------------------------------------------
    Plan {
        name: "DEEP ROOTS", people: People::Bloom, push: 470, about: "A SECOND HIVE BEFORE ANYTHING ELSE, NURSES TO GUARD IT, THEN SPITTERS AND BARBS IN ONE GREAT WAVE. THIN IN THE FIRST THREE MINUTES.",
        steps: &[(13, Put(K::Sporecap)), (17, Expand), (18, Put(K::Den)), (18, Put(K::Siphon)), (19, Put(K::Sporecap)), (20, Have(K::Nurse, 2)), (24, Have(K::Skitter, 4)), (30, Learn(Study::Quicksilver)), (32, Put(K::Pit)), (34, Put(K::Sporecap)), (38, Put(K::Vat)), (40, Put(K::Siphon)), (44, Put(K::Thicket)), (48, Expand), (50, Learn(Study::Arms)), (56, Learn(Study::Glands))],
        army: &[(K::Spitter, 6), (K::Barb, 5), (K::Skitter, 3)],
    },
    Plan {
        name: "BEFORE BREAKFAST", people: People::Bloom, push: 135, about: "A DEN AT TWELVE AND SKITTERS AT THEIR DOOR BEFORE THE FIRST GUN IS OUT. ALL OR NOTHING. A BULWARK IN THE DOOR ENDS IT.",
        steps: &[(12, Put(K::Den)), (13, Put(K::Sporecap)), (14, Have(K::Skitter, 8)), (18, Have(K::Skitter, 12)), (22, Expand), (24, Put(K::Siphon)), (26, Learn(Study::Quicksilver)), (30, Put(K::Pit)), (38, Put(K::Thicket))],
        army: &[(K::Skitter, 7), (K::Spitter, 3), (K::Barb, 2)],
    },
    Plan {
        name: "HAPPY THINGS", people: People::Bloom, push: 300, about: "FAST SKITTERS AND POPPERS THAT RUN INTO EVERYTHING LIGHT AT ONCE. MELTS PIKES AND WORKERS. ARMOR DOES NOT NOTICE IT.",
        steps: &[(13, Put(K::Sporecap)), (17, Expand), (17, Put(K::Den)), (17, Put(K::Siphon)), (19, Put(K::Sporecap)), (20, Learn(Study::Quicksilver)), (21, Have(K::Nurse, 1)), (22, Put(K::Vat)), (26, Have(K::Skitter, 12)), (30, Have(K::Popper, 5)), (34, Put(K::Sporecap)), (38, Put(K::Pit)), (42, Put(K::Thicket)), (46, Expand), (50, Learn(Study::Arms))],
        army: &[(K::Skitter, 7), (K::Popper, 3), (K::Spitter, 2), (K::Barb, 3)],
    },
    Plan {
        name: "THE STONE MOVES", people: People::Bloom, push: 400, about: "MANTIDS THAT WAIT IN THE GROUND AND LEAP INTO THE GUNS BEHIND THE LINE. EATS HOWITZERS, LONGBORES AND PRISMS. BULWARKS AND FLIERS LAUGH AT IT.",
        steps: &[(13, Put(K::Sporecap)), (17, Expand), (18, Put(K::Den)), (18, Put(K::Siphon)), (20, Put(K::Sporecap)), (20, Have(K::Nurse, 2)), (22, Have(K::Skitter, 6)), (24, Put(K::Vat)), (26, Put(K::Spine)), (27, Put(K::Siphon)), (28, Put(K::Mantle)), (32, Put(K::Sporecap)), (34, Have(K::Mantid, 4)), (38, Learn(Study::Burrow)), (40, Put(K::Pit)), (48, Put(K::Thicket)), (52, Expand)],
        army: &[(K::Mantid, 5), (K::Spitter, 4), (K::Skitter, 3), (K::Barb, 3), (K::Glutton, 1)],
    },
    Plan {
        name: "ALL THOSE WINGS", people: People::Bloom, push: 480, about: "GNATS IN AND OUT OF EVERY MINERAL LINE UNTIL THEY STOP LEAVING HOME. THEN THE GROUND IS YOURS. PIKES IN NUMBERS ARE THE CURE.",
        steps: &[(13, Put(K::Sporecap)), (17, Expand), (18, Put(K::Den)), (18, Put(K::Siphon)), (20, Put(K::Sporecap)), (20, Have(K::Nurse, 2)), (22, Have(K::Skitter, 4)), (24, Put(K::Vat)), (26, Put(K::Siphon)), (29, Put(K::Aerie)), (32, Put(K::Sporecap)), (34, Put(K::Pit)), (38, Have(K::Gnat, 5)), (44, Put(K::Siphon)), (48, Expand), (54, Put(K::Thicket))],
        army: &[(K::Gnat, 2), (K::Spitter, 5), (K::Barb, 4), (K::Skitter, 5), (K::Lamprey, 1), (K::Puffer, 1)],
    },
    Plan {
        name: "HARROW HILL", people: People::Bloom, push: 760, about: "FOUR HIVES, THORNBACKS IN THE PATHS, AND BEHEMOTHS WHEN THE SKY TURNS RED. SLOW. DO NOT LET IT HAPPEN.",
        steps: &[(13, Put(K::Sporecap)), (17, Expand), (18, Put(K::Den)), (18, Put(K::Siphon)), (20, Put(K::Sporecap)), (20, Have(K::Nurse, 2)), (26, Put(K::Pit)), (28, Put(K::Spine)), (32, Have(K::Spitter, 4)), (34, Expand), (36, Put(K::Vat)), (37, Put(K::Siphon)), (38, Put(K::Sporecap)), (42, Put(K::Thicket)), (44, Put(K::Root)), (46, Put(K::Siphon)), (48, Learn(Study::Plate)), (54, Have(K::Thornback, 2)), (62, Have(K::Behemoth, 1)), (66, Learn(Study::Fever)), (70, Expand)],
        army: &[(K::Behemoth, 4), (K::Barb, 4), (K::Thornback, 2), (K::Matriarch, 1), (K::Spitter, 3)],
    },
    // ---- Lattice ----------------------------------------------------------------------------
    Plan {
        name: "FOUR CORNERS", people: People::Lattice, push: 375, about: "FOUR GATES, ONE NODE NEAR THEIR BASE, AND EVERYTHING PROJECTED STRAIGHT INTO THE FIGHT. FIND THE NODE AND IT IS OVER.",
        steps: &[(14, Put(K::Node)), (15, Put(K::Gate)), (16, Put(K::Tap)), (19, Put(K::Focus)), (20, Put(K::Node)), (21, Put(K::Gate)), (22, Put(K::Gate)), (23, Have(K::Sentinel, 2)), (28, Have(K::Prism, 3)), (29, Put(K::Gate)), (30, Put(K::Node)), (44, Expand)],
        army: &[(K::Sentinel, 6), (K::Prism, 3), (K::Glint, 1), (K::Warden, 1)],
    },
    Plan {
        name: "THE LONG COUNT", people: People::Lattice, push: 470, about: "TWO BASES, THEN SENTINELS, MAULS AND ARCS WITH A WARDEN BEHIND THEM. THE STRONGEST WALK ACROSS THE MAP THERE IS. IT HAS TO WALK, THOUGH.",
        steps: &[(14, Put(K::Node)), (16, Put(K::Gate)), (17, Put(K::Tap)), (20, Expand), (20, Put(K::Focus)), (21, Put(K::Node)), (22, Put(K::Tap)), (23, Have(K::Warden, 1)), (26, Put(K::Loom)), (28, Put(K::Gate)), (30, Put(K::Node)), (32, Have(K::Maul, 1)), (36, Put(K::Archive)), (38, Learn(Study::Arms)), (40, Put(K::Crucible)), (44, Put(K::Gate)), (46, Learn(Study::Stride)), (52, Have(K::Arc, 1)), (56, Expand)],
        army: &[(K::Sentinel, 6), (K::Maul, 3), (K::Arc, 2), (K::Prism, 3), (K::Warden, 1), (K::Pendulum, 1), (K::Parallax, 1)],
    },
    Plan {
        name: "SOMEWHERE ELSE", people: People::Lattice, push: 390, about: "PRISMS WITH BLINK: UP A CLIFF, KILL ONE THING, GONE AGAIN. NEEDS HANDS. SPITTERS AND LONGBORES IN NUMBERS HOLD IT.",
        steps: &[(14, Put(K::Node)), (16, Put(K::Gate)), (16, Put(K::Tap)), (19, Put(K::Focus)), (20, Expand), (21, Put(K::Tap)), (22, Put(K::Node)), (23, Have(K::Prism, 2)), (26, Learn(Study::Blink)), (28, Put(K::Gate)), (30, Put(K::Gate)), (34, Put(K::Node)), (38, Have(K::Prism, 8)), (44, Put(K::Loom)), (46, Have(K::Lens, 1)), (52, Expand)],
        army: &[(K::Prism, 7), (K::Sentinel, 3), (K::Maul, 1), (K::Lens, 1), (K::Facet, 2)],
    },
    Plan {
        name: "NOBODY THERE", people: People::Lattice, push: 360, about: "SHADES. IF THEY HAVE NO WASP, SPINE OR BEAMER AT HOME, THE GAME IS OVER. IF THEY DO, YOU HAVE A LATE BASE AND A GOOD STORY.",
        steps: &[(14, Put(K::Node)), (16, Put(K::Gate)), (16, Put(K::Tap)), (19, Put(K::Focus)), (20, Put(K::Tap)), (21, Put(K::Node)), (22, Have(K::Glint, 1)), (23, Put(K::Veil)), (24, Put(K::Gate)), (26, Expand), (30, Have(K::Shade, 3)), (36, Put(K::Node)), (40, Put(K::Archive)), (44, Put(K::Gate)), (48, Learn(Study::Stride)), (54, Learn(Study::Discord))],
        army: &[(K::Shade, 3), (K::Sentinel, 5), (K::Prism, 3), (K::Chorus, 2)],
    },
    Plan {
        name: "SAINTS", people: People::Lattice, push: 500, about: "HALOS FROM TWO SPIRES, BURNING THROUGH ARMOR AND BASES. PIKES AND BARBS IN NUMBERS BRING THEM DOWN, SO BRING SENTINELS.",
        steps: &[(14, Put(K::Node)), (16, Put(K::Gate)), (16, Put(K::Tap)), (18, Have(K::Sentinel, 1)), (19, Put(K::Focus)), (21, Expand), (21, Put(K::Tap)), (22, Put(K::Node)), (23, Have(K::Prism, 2)), (24, Put(K::Gate)), (25, Have(K::Sentinel, 3)), (26, Put(K::Spire)), (28, Put(K::Beamer)), (30, Have(K::Halo, 1)), (32, Put(K::Tap)), (34, Put(K::Gate)), (36, Have(K::Prism, 5)), (38, Put(K::Archive)), (40, Put(K::Spire)), (44, Have(K::Halo, 3)), (52, Expand)],
        army: &[(K::Halo, 2), (K::Sentinel, 5), (K::Prism, 6), (K::Pendulum, 1)],
    },
    Plan {
        name: "GLASS VALLEY", people: People::Lattice, push: 520, about: "FAST SENTINELS IN FRONT, THE CHORUS BEHIND, DISCORD OVER ALL OF IT. SWARMS DIE BY THE DOZEN. SPREAD OUT AND SNIPE THE CHORUS.",
        steps: &[(14, Put(K::Node)), (16, Put(K::Gate)), (17, Put(K::Tap)), (20, Expand), (20, Put(K::Focus)), (22, Put(K::Node)), (22, Put(K::Tap)), (24, Have(K::Glint, 2)), (26, Put(K::Gate)), (28, Put(K::Gate)), (30, Learn(Study::Stride)), (32, Have(K::Sentinel, 4)), (34, Put(K::Archive)), (36, Put(K::Veil)), (38, Put(K::Tap)), (40, Put(K::Node)), (44, Learn(Study::Discord)), (50, Have(K::Chorus, 2)), (54, Expand)],
        army: &[(K::Sentinel, 8), (K::Chorus, 2), (K::Arc, 2), (K::Prism, 4)],
    },
    Plan {
        name: "NO BELL IN IT", people: People::Lattice, push: 600, about: "BEAMERS AND PATIENCE UNTIL THE FIRST CATHEDRAL RISES. THEN THREE. LANCES AND LAMPREYS ARE THE ONLY GOOD ANSWER.",
        steps: &[(14, Put(K::Node)), (16, Put(K::Gate)), (17, Put(K::Tap)), (20, Expand), (20, Put(K::Focus)), (21, Put(K::Node)), (22, Put(K::Tap)), (23, Have(K::Warden, 1)), (26, Put(K::Loom)), (28, Put(K::Gate)), (30, Put(K::Node)), (32, Have(K::Maul, 1)), (34, Put(K::Beamer)), (38, Put(K::Gate)), (42, Put(K::Spire)), (46, Have(K::Halo, 1)), (50, Put(K::Obelisk)), (54, Expand), (56, Put(K::Tap)), (60, Have(K::Cathedral, 1)), (64, Put(K::Spire)), (66, Put(K::Archive)), (70, Learn(Study::Arms))],
        army: &[(K::Cathedral, 3), (K::Halo, 2), (K::Sentinel, 6), (K::Prism, 4), (K::Maul, 2), (K::Warden, 1)],
    },
    // ---- Toll -------------------------------------------------------------------------------
    Plan {
        name: "THE NIGHT WATCH", people: People::Toll, push: 430, about: "WATCHMEN IN FRONT, LINESMEN BEHIND, A LAMPBEARER AMONG THEM. EVERY FIGHT IS FOUGHT TWICE. SPLASH AND FIRE PUT THE CINDERS OUT.",
        steps: &[(14, Put(K::Lantern)), (16, Put(K::Crypt)), (16, Put(K::Well)), (19, Have(K::Watchman, 2)), (20, Expand), (21, Put(K::Lantern)), (22, Put(K::Register)), (24, Put(K::Crypt)), (26, Have(K::Linesman, 3)), (30, Put(K::Chapel)), (32, Learn(Study::Vigil)), (34, Put(K::Well)), (36, Put(K::Crypt)), (38, Have(K::Lampbearer, 1)), (42, Learn(Study::Fuse)), (48, Expand)],
        army: &[(K::Watchman, 6), (K::Linesman, 7), (K::Lampbearer, 1), (K::Bellringer, 1), (K::Gallows, 1)],
    },
    Plan {
        name: "LET THEM OUT", people: People::Toll, push: 200, about: "TWO CRYPTS AND HOUNDS AT THEIR WORKERS WHILE THE KETTLE IS STILL COLD. A WALL AND TWO GUNS SEND THEM HOME.",
        steps: &[(14, Put(K::Lantern)), (15, Put(K::Crypt)), (17, Put(K::Crypt)), (18, Have(K::Hound, 3)), (20, Put(K::Lantern)), (24, Have(K::Hound, 5)), (26, Have(K::Watchman, 3)), (28, Expand), (29, Put(K::Well)), (32, Put(K::Lantern)), (36, Put(K::Register)), (40, Put(K::Chapel))],
        army: &[(K::Hound, 4), (K::Watchman, 5), (K::Linesman, 5), (K::Revenant, 2)],
    },
    Plan {
        name: "FIVE RIDERS", people: People::Toll, push: 400, about: "REVENANTS THAT LIVE ON WHAT THEY CUT. AROUND THE FRONT, THROUGH THE GUNS, HOME AGAIN. ROPES, THREADS AND WALLS STOP A HORSE.",
        steps: &[(14, Put(K::Lantern)), (16, Put(K::Crypt)), (16, Put(K::Well)), (19, Have(K::Watchman, 2)), (20, Expand), (21, Put(K::Stable)), (22, Put(K::Lantern)), (25, Have(K::Revenant, 2)), (28, Put(K::Well)), (30, Put(K::Register)), (32, Put(K::Stable)), (34, Put(K::Lantern)), (36, Have(K::Revenant, 5)), (40, Put(K::Chapel)), (44, Learn(Study::Hunger)), (50, Expand)],
        army: &[(K::Revenant, 5), (K::Watchman, 3), (K::Linesman, 6), (K::Gallows, 1), (K::Lampbearer, 1)],
    },
    Plan {
        name: "THE WARM NIGHT", people: People::Toll, push: 520, about: "PYRES BEHIND A LINE THAT GETS UP AGAIN. WHAT STANDS STILL BURNS. WHAT FLIES, OR COMES ROUND THE BACK, WINS.",
        steps: &[(14, Put(K::Lantern)), (16, Put(K::Crypt)), (16, Put(K::Well)), (19, Have(K::Watchman, 2)), (20, Expand), (22, Put(K::Lantern)), (22, Put(K::Stable)), (24, Put(K::Chapel)), (26, Put(K::Well)), (28, Have(K::Gallows, 1)), (30, Have(K::Pyre, 2)), (34, Put(K::Lantern)), (36, Put(K::Crypt)), (38, Put(K::Register)), (42, Learn(Study::Fuse)), (46, Put(K::Watchfire)), (50, Expand)],
        army: &[(K::Pyre, 4), (K::Watchman, 6), (K::Linesman, 4), (K::Gallows, 2), (K::Lampbearer, 1)],
    },
    Plan {
        name: "SMALL LIGHTS", people: People::Toll, push: 450, about: "MOTHS IN EVERY MINERAL LINE, THEN CENSERS OVER THE ARMY THAT COMES TO COMPLAIN. NOTHING OF IT LIKES MUSKETS OR LONG BOLTS.",
        steps: &[(14, Put(K::Lantern)), (16, Put(K::Crypt)), (16, Put(K::Well)), (19, Have(K::Linesman, 2)), (20, Expand), (22, Put(K::Lantern)), (23, Put(K::Well)), (24, Put(K::Dovecote)), (25, Have(K::Watchman, 3)), (28, Have(K::Moth, 3)), (31, Put(K::Crypt)), (34, Put(K::Lantern)), (35, Have(K::Linesman, 5)), (36, Put(K::Register)), (38, Put(K::Dovecote)), (42, Have(K::Censer, 2)), (48, Learn(Study::Vigil)), (52, Expand)],
        army: &[(K::Moth, 3), (K::Censer, 2), (K::Linesman, 7), (K::Watchman, 4), (K::Gallows, 1)],
    },
    Plan {
        name: "LONG LIVE THE KING", people: People::Toll, push: 740, about: "WATCHFIRES AND PATIENCE UNTIL THE THRONE STANDS. THEN HE WALKS OUT IN FRONT AND EVERYONE HE MEETS JOINS HIM.",
        steps: &[(14, Put(K::Lantern)), (16, Put(K::Crypt)), (17, Put(K::Well)), (19, Expand), (20, Have(K::Watchman, 3)), (22, Put(K::Lantern)), (24, Put(K::Stable)), (26, Put(K::Watchfire)), (28, Put(K::Chapel)), (30, Put(K::Well)), (34, Have(K::Gallows, 2)), (36, Put(K::Register)), (38, Expand), (42, Put(K::Throne)), (46, Learn(Study::Vigil)), (50, Put(K::Well)), (54, Have(K::Catafalque, 1)), (62, Have(K::King, 1)), (68, Learn(Study::Arms))],
        army: &[(K::King, 2), (K::Catafalque, 3), (K::Watchman, 4), (K::Linesman, 4), (K::Lampbearer, 1), (K::Bellringer, 1)],
    },
    // ---- Gale -------------------------------------------------------------------------------
    Plan {
        name: "GOOD SAILING WEATHER", people: People::Gale, push: 390, about: "SKIFFS THAT NEVER STAND STILL, ROPES FOR WHOEVER CHASES THEM. NEEDS OPEN GROUND. IN A NARROW DOOR IT IS ONLY EXPENSIVE WOOD.",
        steps: &[(14, Put(K::Mast)), (16, Put(K::Deck)), (16, Put(K::Bellows)), (19, Have(K::Skiff, 2)), (20, Expand), (21, Put(K::Mast)), (22, Put(K::Loft)), (24, Put(K::Deck)), (26, Have(K::Skiff, 5)), (30, Learn(Study::Sails)), (32, Put(K::Charthouse)), (34, Put(K::Bellows)), (36, Put(K::Deck)), (38, Have(K::Bola, 3)), (42, Learn(Study::Tailwind)), (48, Expand)],
        army: &[(K::Skiff, 7), (K::Bola, 4), (K::Tusker, 2), (K::Piper, 1), (K::Whaler, 1)],
    },
    Plan {
        name: "PIGS IN THE PARLOR", people: People::Gale, push: 235, about: "THREE DECKS OF TUSKERS AND ONE LONG RUN AT THE FRONT DOOR. THE FIRST BLOW DECIDES IT. SPREAD OUT, OR BE SOMEWHERE ELSE.",
        steps: &[(14, Put(K::Mast)), (15, Put(K::Deck)), (17, Put(K::Deck)), (19, Have(K::Tusker, 1)), (20, Put(K::Mast)), (23, Put(K::Deck)), (26, Have(K::Tusker, 4)), (30, Put(K::Mast)), (32, Expand), (33, Put(K::Bellows)), (35, Put(K::Loft)), (38, Have(K::Skiff, 6)), (42, Put(K::Charthouse))],
        army: &[(K::Tusker, 5), (K::Skiff, 6), (K::Bola, 2), (K::Whaler, 1)],
    },
    Plan {
        name: "WEDDING DAY", people: People::Gale, push: 480, about: "CRACKER CARTS AND WHALERS BEHIND TUSKERS: ROCKETS FOR THE MANY, HARPOONS FOR THE LARGE. SLOW TO TURN AROUND, SO TURN IT AROUND.",
        steps: &[(14, Put(K::Mast)), (16, Put(K::Deck)), (16, Put(K::Bellows)), (19, Have(K::Skiff, 2)), (20, Expand), (22, Put(K::Mast)), (22, Put(K::Powder)), (25, Put(K::Bellows)), (27, Have(K::Cracker, 2)), (30, Put(K::Loft)), (32, Put(K::Powder)), (34, Put(K::Mast)), (36, Have(K::Whaler, 2)), (40, Put(K::Charthouse)), (44, Put(K::Deck)), (48, Learn(Study::Tailwind)), (52, Expand)],
        army: &[(K::Cracker, 3), (K::Whaler, 2), (K::Tusker, 5), (K::Skiff, 4), (K::Piper, 1)],
    },
    Plan {
        name: "BLACK WINGS", people: People::Gale, push: 440, about: "STORMCROWS PICK THE WORKERS OFF WHILE THE TOWN GROWS, AND THE STORM COMES AFTER THEM. ANYTHING THAT SHOOTS UP IN NUMBERS ENDS IT.",
        steps: &[(14, Put(K::Mast)), (16, Put(K::Deck)), (16, Put(K::Bellows)), (19, Have(K::Skiff, 2)), (20, Expand), (22, Put(K::Bellows)), (22, Put(K::Nest)), (24, Put(K::Mast)), (28, Have(K::Stormcrow, 3)), (32, Put(K::Loft)), (34, Put(K::Nest)), (36, Put(K::Mast)), (38, Put(K::Deck)), (42, Put(K::Weatherhouse)), (48, Have(K::Thunderhead, 1)), (54, Expand)],
        army: &[(K::Stormcrow, 2), (K::Thunderhead, 2), (K::Whaler, 1), (K::Skiff, 5), (K::Bola, 4), (K::Tusker, 3)],
    },
    Plan {
        name: "THE THIRD DOOR", people: People::Gale, push: 540, about: "A FOGHORN, A PIPER AND THE LIGHTNING. THEIR GUNS CANNOT SEE, THEIR BLADES ARE THROWN BACK, AND THE SKY COMES DOWN ON THEM. NEEDS HANDS.",
        steps: &[(14, Put(K::Mast)), (16, Put(K::Deck)), (16, Put(K::Bellows)), (19, Have(K::Skiff, 2)), (20, Expand), (22, Put(K::Loft)), (23, Put(K::Mast)), (25, Put(K::Bellows)), (27, Have(K::Bola, 3)), (30, Put(K::Deck)), (32, Put(K::Weatherhouse)), (34, Have(K::Piper, 1)), (36, Put(K::Nest)), (38, Put(K::Mast)), (42, Have(K::Foghorn, 1)), (46, Put(K::Charthouse)), (50, Have(K::Thunderhead, 1)), (54, Learn(Study::Conductor)), (58, Expand)],
        army: &[(K::Bola, 4), (K::Tusker, 3), (K::Skiff, 5), (K::Whaler, 1), (K::Foghorn, 1), (K::Piper, 1), (K::Thunderhead, 2)],
    },
    Plan {
        name: "ALL ABOARD", people: People::Gale, push: 760, about: "BOLTMASTS AROUND THE MASTS, A THIRD TOWN, AND THEN MILLSTONES BELOW AND CLIPPERS ABOVE. DO NOT LET THE BAND START PLAYING.",
        steps: &[(14, Put(K::Mast)), (16, Put(K::Deck)), (17, Put(K::Bellows)), (19, Have(K::Skiff, 2)), (20, Expand), (22, Put(K::Mast)), (23, Have(K::Skiff, 4)), (24, Put(K::Loft)), (25, Put(K::Boltmast)), (26, Put(K::Deck)), (28, Have(K::Bola, 2)), (30, Put(K::Powder)), (30, Put(K::Bellows)), (34, Have(K::Whaler, 2)), (36, Put(K::Weatherhouse)), (38, Expand), (42, Put(K::Nest)), (46, Put(K::Charthouse)), (50, Have(K::Millstone, 1)), (52, Put(K::Bellows)), (60, Have(K::Clipper, 1)), (66, Learn(Study::Arms))],
        army: &[(K::Millstone, 3), (K::Clipper, 3), (K::Whaler, 2), (K::Bola, 3), (K::Skiff, 3), (K::Tusker, 2)],
    },
];

/// Those of one people.
pub fn of(p: People) -> impl Iterator<Item = &'static Plan> {
    PLANS.iter().filter(move |x| x.people == p)
}

impl Step {
    pub fn name(self) -> String {
        match self {
            Step::Put(k) => k.def().name.into(),
            Step::Have(k, n) => format!("{n} {}{}", k.def().name, if n > 1 { "S" } else { "" }),
            Step::Learn(s) => format!("LEARN {}", s.def().name),
            Step::Expand => "A NEW BASE".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each plan can be followed: what it asks for has been made possible by an earlier step.
    #[test]
    fn plans_make_sense() {
        for p in PLANS {
            let mut there = vec![p.people.hq()];
            let mut last = 0;
            for (at, s) in p.steps {
                assert!(*at >= last, "{}: {} goes back", p.name, s.name());
                last = *at;
                let needs = |there: &[K], k: K| k.def().needs.iter().all(|n| there.contains(n));
                match s {
                    Step::Put(k) => {
                        assert!(k.def().people == p.people && needs(&there, *k), "{}: {} too soon", p.name, s.name());
                        there.push(*k);
                    }
                    Step::Have(k, _) => {
                        let maker = crate::data::made_by(*k).unwrap();
                        assert!(needs(&there, *k) && (there.contains(&maker) || maker.is_unit()), "{}: {} too soon", p.name, s.name());
                    }
                    Step::Learn(study) => assert!(there.iter().any(|b| b.def().studies.contains(study)) && study.def().needs.is_none_or(|n| there.contains(&n)), "{}: {} too soon", p.name, s.name()),
                    Step::Expand => {}
                }
            }
        }
        assert!(People::ALL.iter().all(|p| of(*p).count() >= 6));
    }
}
