//! What stands about in the wasteland to be come across: what each is called, where it belongs, how much
//! room it takes and what it does when somebody lays a hand on it. How they look is in [`crate::sim::finds`].

use super::{cues::Cue, stuff::{Rare, Stuff}};
use crate::sim::world::Land::{self, *};

/// Something to come across.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[rustfmt::skip]
pub enum Find {
    // Large ones, seen from afar.
    Lighthouse, Lookout, Ship, Windmill, Chapel, Dish, Giant, DriveIn, Greenhouse, Stair, Carousel,
    // In the woods and the hills.
    Treehouse, ToyTea, Lanterns, Mailboxes, WoodPile, Cairn, Telescope, Gondola, Mine,
    // In the snow and the marsh.
    Snowmen, IceHut, Sledge, FirstHere, IceBlock, Pier, LastRoof, Bandstand,
    // On farms, in ash and between the glass.
    Parliament, Tractor, Beehives, Shadows, FireEngine, LastTree, Listening, GlassOrgan, NoonDome,
    // In town.
    Playground, GarageSale, Lemonade, Pool, Clock, FullBus, Televisions, Fountain, Heads, TimeClock,
    // Along the way.
    Billboard, TollGate, SpeedCamera, BearTruck, ShoeTree, Platform, Signal, SwapBox, GuestBook,
}

/// Where in the land one of them stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    /// Anywhere there is room.
    Open,
    /// The middle of a place of its own: it is large.
    Alone,
    /// By the road, the rails or a trail, with its face to it.
    Road,
    Rails,
    Trail,
    /// It takes a whole lot in town.
    Lot,
}

/// What one gets for touching one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives {
    /// A thing no worse than this, with a few tokens.
    Thing(Rare),
    /// So much of something.
    Heap(Stuff, u16),
    /// Everything round about is on the map.
    Places,
    /// Where something is buried is on the map.
    Treasure,
    /// Everybody near is glad of it for so many seconds.
    Cheer(f32),
    /// It is heard, and so many come.
    Company(usize),
    Firework,
    /// Whoever did it is better by so much.
    Mends(f32),
    /// Music, for everybody who hears it.
    Tune,
    /// It is down the rope.
    Rope,
}

/// What a hand can do with one.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    /// What the button says.
    pub verb: &'static str,
    /// What it costs, when it costs something.
    pub costs: Option<(Stuff, u16)>,
    pub cue: Cue,
    /// What is said, or what one sees.
    pub says: &'static str,
    /// The first time.
    pub gives: &'static [Gives],
    /// It can be done over and over, though nothing more comes of it.
    pub again: bool,
}

/// All there is to know of one.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub name: &'static str,
    pub lands: &'static [Land],
    pub place: Where,
    /// Metres from its middle that are its own.
    pub room: f32,
    pub touch: Option<Touch>,
}

const WILD: &[Land] = &[Woods, Hills, Farms, Marsh, Ash, Snow, Glass];
const TOWN: &[Land] = &[City, Homes, Works];
/// The room of what stands in the middle of a place of its own, and of what has a lot in town.
const LARGE: f32 = 15.0;
const LOT: f32 = 8.0;

const fn f(name: &'static str, lands: &'static [Land], place: Where, room: f32, touch: Touch) -> Facts {
    Facts { name, lands, place, room, touch: Some(touch) }
}
const fn t(verb: &'static str, cue: Cue, says: &'static str, gives: &'static [Gives]) -> Touch {
    Touch { verb, costs: None, cue, says, gives, again: false }
}
/// One that can be done again for the fun of it.
const fn again(t: Touch) -> Touch {
    Touch { again: true, ..t }
}
const fn costs(what: Stuff, many: u16, t: Touch) -> Touch {
    Touch { costs: Some((what, many)), ..t }
}

impl Find {
    #[rustfmt::skip]
    pub const ALL: [Self; 56] = {
        use Find::*;
        [
            Lighthouse, Lookout, Ship, Windmill, Chapel, Dish, Giant, DriveIn, Greenhouse, Stair, Carousel, Treehouse, ToyTea, Lanterns, Mailboxes, WoodPile, Cairn, Telescope, Gondola, Mine, Snowmen, IceHut, Sledge, FirstHere, IceBlock, Pier, LastRoof, Bandstand,
            Parliament, Tractor, Beehives, Shadows, FireEngine, LastTree, Listening, GlassOrgan, NoonDome, Playground, GarageSale, Lemonade, Pool, Clock, FullBus, Televisions, Fountain, Heads, TimeClock, Billboard, TollGate, SpeedCamera, BearTruck, ShoeTree, Platform, Signal, SwapBox, GuestBook,
        ]
    };

    /// It is seen from afar and has a name on the map.
    pub fn large(self) -> bool {
        self.facts().place == Where::Alone
    }

    /// It stands on ice as well as on the ground.
    pub fn on_ice(self) -> bool {
        matches!(self, Self::IceHut | Self::Pier | Self::Sledge | Self::Ship)
    }

    pub fn facts(self) -> Facts {
        use Find::*;
        use Gives::*;
        match self {
            Lighthouse => f("THE LIGHTHOUSE", &[Hills, Snow, Ash, Marsh], Where::Alone, LARGE, t("LIGHT THE LAMP", Cue::Lamp, "TURN BY TURN, EVERYTHING FOR A MILE SHOWS ITSELF", &[Places, Thing(Rare::Fine), Company(4)])),
            Lookout => f("FIRE LOOKOUT", &[Woods, Hills], Where::Alone, LARGE, again(t("TAKE THE ROPE DOWN", Cue::Reel, "", &[Rope]))),
            Ship => f("A SHIP, FAR FROM THE SEA", &[Snow, Ash, Marsh, Glass], Where::Alone, LARGE, again(t("BLOW THE HORN", Cue::TrainHorn, "FAR OFF, SOMETHING ANSWERS. TWICE.", &[Thing(Rare::Fine), Company(4)]))),
            Windmill => f("THE MILL", &[Farms, Hills], Where::Alone, LARGE, t("LET THE SAILS GO", Cue::Hammer, "IT GROANS. THEN IT REMEMBERS.", &[Heap(Stuff::Bread, 4), Heap(Stuff::Grain, 8), Cheer(300.0)])),
            Chapel => f("THE CHAPEL", &[Woods, Hills, Farms, Snow], Where::Alone, LARGE, again(t("RING THE BELL", Cue::Bell, "IN THE PEWS, ONE AFTER ANOTHER, THEY LIFT THEIR HEADS", &[Thing(Rare::Good), Cheer(300.0), Company(3)]))),
            Dish => f("THE GREAT EAR", &[Hills, Glass, Snow, Farms], Where::Alone, LARGE, t("LISTEN", Cue::Beep, "FORTY-ONE SECONDS OF NOTHING. THEN: IS ANYBODY HOME?", &[Places, Treasure, Thing(Rare::Good)])),
            Giant => f("THE ONE WHO LAY DOWN", &[Ash, Woods, Marsh, Hills, Glass], Where::Alone, LARGE, t("WIPE ITS EYE CLEAN", Cue::Servo, "OH. SMALL ONES. ARE YOU STILL HERE? GOOD. TAKE IT. I WAS ONLY KEEPING IT.", &[Thing(Rare::Fine), Heap(Stuff::Cell, 6), Cheer(300.0)])),
            DriveIn => f("THE DRIVE-IN", &[Farms, Ash, Glass], Where::Alone, LARGE, t("START THE FILM", Cue::Reel, "IT IS THE ONE WITH THE DOG. NOBODY LEAVES.", &[Cheer(600.0), Thing(Rare::Good), Heap(Stuff::Token, 20)])),
            Greenhouse => f("A GARDEN UNDER GLASS", &[Snow, Ash], Where::Alone, LARGE, t("PICK A TOMATO", Cue::Eat, "IT IS WARM. IT TASTES THE WAY IT SHOULD.", &[Mends(1.0), Heap(Stuff::Stew, 3), Heap(Stuff::Shroom, 6)])),
            Stair => f("THE STAIR TO NOTHING", &[Ash, Glass, Marsh], Where::Alone, LARGE, again(t("KNOCK", Cue::Knock, "SOMEBODY KNOCKS BACK. THERE IS ONLY AIR BEHIND IT.", &[Thing(Rare::Fine)]))),
            Carousel => f("THE ROUNDABOUT", &[Farms, Marsh, Woods], Where::Alone, LARGE, again(t("GIVE IT A PUSH", Cue::Rolls, "SLOWLY, AND THEN WITH LIGHTS", &[Cheer(400.0), Tune, Heap(Stuff::Token, 15)]))),

            Treehouse => f("TREEHOUSE", &[Woods, Homes], Where::Open, 3.8, t("LIGHT THE LANTERN", Cue::Lamp, "PASSWORD?", &[Cheer(180.0), Heap(Stuff::MusicBox, 1)])),
            ToyTea => f("TEA FOR FOUR", &[Woods, Homes, Marsh, Snow], Where::Open, 2.4, t("POUR THE TEA", Cue::Splash, "NOBODY DRINKS. THEY ARE WAITING FOR HER TO SIT DOWN FIRST.", &[Heap(Stuff::Cocoa, 2)])),
            Lanterns => f("LANTERNS", &[Woods, Marsh, Hills, Farms], Where::Open, 4.0, t("LIGHT THEM", Cue::Lamp, "ONE, AND THE NEXT ONE CATCHES", &[Cheer(240.0), Mends(0.3)])),
            Mailboxes => f("NINE MAILBOXES", &[Woods, Farms, Hills, Snow], Where::Trail, 3.0, t("LOOK INSIDE", Cue::Page, "ALL TO THE SAME NAME. NONE OPENED.", &[Heap(Stuff::Token, 9), Treasure])),
            WoodPile => f("ENOUGH FOR THE WINTER", &[Woods, Snow, Hills], Where::Open, 3.4, t("TAKE AN ARMFUL", Cue::WoodHit, "HE HAS CUT ENOUGH FOR FORTY WINTERS. HE DOES NOT KNOW HOW LONG THIS ONE IS.", &[Heap(Stuff::Wood, 14)])),
            Cairn => f("CAIRN", &[Hills, Snow, Ash, Glass], Where::Open, 2.4, t("PUT A STONE ON IT", Cue::StepHard, "SO MANY HAVE COME BY HERE. NOW YOU HAVE.", &[Cheer(240.0), Heap(Stuff::Token, 6)])),
            Telescope => f("VIEWPOINT", &[Hills, Snow, Glass, Farms], Where::Open, 2.4, costs(Stuff::Token, 1, t("LOOK THROUGH IT. 1 TOKEN", Cue::Coin, "THERE. SOMEBODY HAS BEEN DIGGING.", &[Treasure]))),
            Gondola => f("CABIN 12", &[Hills, Snow, Glass], Where::Open, 3.2, t("OPEN THE DOOR", Cue::CarDoor, "THEY HAD THE BEST VIEW OF ALL WHEN IT STOPPED", &[Thing(Rare::Good)])),
            Mine => f("THE MINE", &[Hills, Ash, Snow], Where::Open, 3.6, t("OPEN THE CAGE", Cue::Click, "IT SINGS ALL THE WAY UP. THE AIR IS GOOD, THEN.", &[Heap(Stuff::Scrap, 16), Heap(Stuff::Parts, 3)])),

            Snowmen => f("THE SNOW FAMILY", &[Snow], Where::Open, 3.2, t("BRUSH THE SNOW OFF", Cue::StepSnow, "FOUND ME. MY TURN TO COUNT. ...HOW LONG DID IT TAKE YOU?", &[Heap(Stuff::Cocoa, 3), Heap(Stuff::Battery, 2)])),
            IceHut => f("ICE HUT", &[Snow, Marsh], Where::Open, 2.6, t("PULL THE LINE IN", Cue::Splash, "HEAVY. AND IT IS NOT A FISH.", &[Thing(Rare::Good)])),
            Sledge => f("NINE DOGS", &[Snow], Where::Open, 4.2, t("LOOK UNDER THE SHEET", Cue::Chest, "MEDICINE FOR A TOWN THAT IS NOT ON ANY MAP", &[Heap(Stuff::Patch, 4), Heap(Stuff::Surge, 1), Heap(Stuff::Fuel, 5)])),
            FirstHere => f("TWO FLAGS", &[Snow, Hills, Ash], Where::Open, 3.2, t("TURN THE FLAG", Cue::Swap, "NOW YOU WERE FIRST", &[Cheer(200.0), Heap(Stuff::Tin, 4)])),
            IceBlock => f("UNDER THE ICE", &[Snow, Marsh], Where::Open, 2.2, t("KNOCK ON THE ICE", Cue::Knock, "...ONE KNOCK BACK. OR IT WAS THE ICE.", &[Heap(Stuff::Battery, 3), Heap(Stuff::Cell, 3)])),
            Pier => f("THE PIER", &[Marsh, Snow], Where::Open, 4.6, t("PULL THE ROPE UP", Cue::Reel, "SOMEBODY SANK THIS ON PURPOSE", &[Thing(Rare::Good), Heap(Stuff::Skewer, 2)])),
            LastRoof => f("THE LAST ROOF", &[Marsh], Where::Open, 3.8, t("FIRE THE FLARE", Cue::Rocket, "THE BOAT CAME ONCE. IT WAS FULL.", &[Firework, Thing(Rare::Good), Company(3)])),
            Bandstand => f("THE BAND", &[Marsh, Farms, Woods, Homes], Where::Open, 4.0, again(t("TAP THE STAND", Cue::Clap, "THEY KNOW ONLY ONE SONG. IT IS A GOOD ONE.", &[Tune, Cheer(400.0), Heap(Stuff::Token, 8)]))),

            Parliament => f("THE PARLIAMENT", &[Farms], Where::Open, 4.4, t("TAKE THE CHAIR", Cue::Hammer, "MOTION CARRIED. YOU MAY KEEP IT.", &[Thing(Rare::Good)])),
            Tractor => f("ROUND AND ROUND", &[Farms], Where::Open, 5.0, t("TELL IT TO STOP", Cue::Stall, "FIELD: 100 PERCENT. THANK YOU. I WAS NOT SURE.", &[Heap(Stuff::Fuel, 10), Heap(Stuff::Parts, 3)])),
            Beehives => f("THE HIVES", &[Farms, Woods], Where::Open, 3.0, t("LIFT THE LID", Cue::Servo, "SMALL MACHINES, GOLD ON THEIR LEGS. THEY NEVER STOPPED.", &[Heap(Stuff::Syrup, 5), Company(1)])),
            Shadows => f("THE WALL", &[Ash, Works, City], Where::Open, 3.4, t("STAND WITH THEM", Cue::Flash, "THERE WAS A PLACE LEFT FOR YOU", &[Heap(Stuff::Flare, 2), Cheer(120.0)])),
            FireEngine => f("ENGINE 9", &[Ash], Where::Road, 5.2, t("OPEN THE VALVE", Cue::Splash, "HE HAS POINTED IT AT THAT HOUSE FOR NINE YEARS. NOW THERE IS WATER.", &[Heap(Stuff::Fuel, 6), Thing(Rare::Good)])),
            LastTree => f("THIS ONE LIVED", &[Ash, Glass], Where::Open, 3.0, t("WATER IT", Cue::Splash, "TWO NEW LEAVES. YOU COUNTED.", &[Mends(0.5), Cheer(400.0)])),
            Listening => f("THE THREE EARS", &[Glass, Hills, Ash], Where::Open, 4.6, again(t("WHISPER INTO IT", Cue::Hush, "IT COMES BACK A LITTLE LATER, AND KINDER", &[Treasure]))),
            GlassOrgan => f("THE GLASS ORGAN", &[Glass], Where::Open, 3.8, again(t("STRIKE IT", Cue::Ring, "ALL OF THEM ANSWER, LOW TO HIGH", &[Tune, Heap(Stuff::Cell, 4)]))),
            NoonDome => f("NOON, UNDER GLASS", &[Glass, Snow], Where::Open, 3.4, t("SIT IN THE SUN", Cue::Heal, "IT IS A LAMP. IT IS CLOSE ENOUGH.", &[Mends(1.0), Cheer(500.0)])),

            Playground => f("PLAYGROUND", &[Homes, City], Where::Lot, LOT, again(t("PUSH THE SWING", Cue::Reel, "HIGHER", &[Cheer(240.0), Heap(Stuff::Token, 7)]))),
            GarageSale => f("EVERYTHING MUST GO", &[Homes], Where::Lot, LOT, costs(Stuff::Token, 5, t("PAY 5 TOKENS, TAKE ONE", Cue::Coin, "SHE HAS KEPT THE BOX WITH THE CHANGE TIDY ALL THIS TIME", &[Thing(Rare::Good)]))),
            Lemonade => f("LEMONADE", &[Homes, City], Where::Open, 2.2, costs(Stuff::Token, 1, t("BUY A CUP. 1 TOKEN", Cue::Coin, "MY FIRST ONE. OF ALL TIME!", &[Mends(0.4), Heap(Stuff::Syrup, 1), Cheer(200.0)]))),
            Pool => f("THE POOL", &[Homes, City], Where::Lot, LOT, t("BLOW THE WHISTLE", Cue::Whistle, "NO RUNNING. PLEASE. SOMEBODY RUN.", &[Heap(Stuff::Chems, 6), Cheer(150.0)])),
            Clock => f("NINE FORTY-ONE", &[City, Homes, Works], Where::Open, 1.6, t("WIND IT", Cue::Ding, "IT GOES. AND THE STREET IS A LITTLE LESS STILL.", &[Heap(Stuff::Parts, 3), Cheer(150.0)])),
            FullBus => f("LINE 41", &[City, Homes, Works], Where::Lot, LOT, t("PRESS STOP", Cue::Ding, "ALL OF THEM LOOK UP. NOBODY WANTS TO GET OFF.", &[Heap(Stuff::Token, 24), Heap(Stuff::Battery, 2)])),
            Televisions => f("TELEVISIONS", &[City, Works, Homes], Where::Open, 2.4, t("SWITCH THEM ON", Cue::Click, "THE SAME FACE ON ALL OF THEM. IT SAYS YOUR NAME WRONG.", &[Heap(Stuff::Wire, 6), Heap(Stuff::Battery, 1), Company(2)])),
            Fountain => f("THE FOUNTAIN", &[City], Where::Lot, LOT, costs(Stuff::Token, 1, t("THROW ONE IN. 1 TOKEN", Cue::Splash, "YOU KNOW WHAT YOU WISHED FOR", &[Cheer(300.0), Thing(Rare::Good)]))),
            Heads => f("SPARE HEADS", &[Works, City], Where::Open, 2.6, t("SCREW ONE IN", Cue::Servo, "IS IT MONDAY? PLEASE SAY IT IS NOT MONDAY.", &[Heap(Stuff::Parts, 4), Heap(Stuff::Wire, 4)])),
            TimeClock => f("END OF SHIFT", &[Works], Where::Open, 3.0, t("STAMP A CARD", Cue::Rack, "OVERTIME: 78 840 HOURS. PAID OUT.", &[Heap(Stuff::Token, 41)])),

            Billboard => f("BILLBOARD", WILD, Where::Road, 4.4, t("SWITCH ITS LIGHTS ON", Cue::Lamp, "IT CAN BE READ FOR A MILE, BY NOBODY", &[Heap(Stuff::Battery, 2), Heap(Stuff::Token, 10)])),
            TollGate => f("TOLL", WILD, Where::Road, 3.4, costs(Stuff::Token, 1, t("PAY. 1 TOKEN", Cue::Coin, "HAVE A NICE TRIP. YOU ARE NUMBER ONE. TODAY.", &[Heap(Stuff::Fuel, 4), Heap(Stuff::Token, 6)]))),
            SpeedCamera => f("SPEED CAMERA", WILD, Where::Road, 1.6, t("TAKE THE PICTURES", Cue::Flash, "FORTY OF THE EMPTY ROAD. ONE OF YOU. ONE OF WHAT IS BEHIND YOU.", &[Heap(Stuff::Battery, 1), Heap(Stuff::Wire, 4), Company(2)])),
            BearTruck => f("ONE THOUSAND BEARS", WILD, Where::Road, 5.0, t("PUT ONE BACK", Cue::StepSoft, "999 TO GO", &[Thing(Rare::Good), Heap(Stuff::Cloth, 8)])),
            ShoeTree => f("SHOE TREE", WILD, Where::Road, 2.8, t("SHAKE IT", Cue::WoodHit, "SOMETHING WAS IN THE LEFT ONE", &[Heap(Stuff::Token, 14), Heap(Stuff::Cloth, 3)])),
            Platform => f("PLATFORM 1", &[Woods, Hills, Farms, Marsh, Ash, Snow, Glass, City, Homes, Works], Where::Rails, 4.0, again(t("RING FOR THE 9:40", Cue::Bell, "HE PICKS UP HIS SUITCASE. HE PUTS IT DOWN AGAIN.", &[Heap(Stuff::Token, 9), Heap(Stuff::Tin, 3)]))),
            Signal => f("THE SIGNAL", &[Woods, Hills, Farms, Marsh, Ash, Snow, Glass, City, Homes, Works], Where::Rails, 2.4, t("PULL THE LEVER", Cue::Hammer, "GREEN. FOR SOMEBODY, SOMEWHERE.", &[Heap(Stuff::Parts, 3), Heap(Stuff::Scrap, 8)])),
            SwapBox => f("TAKE ONE, LEAVE ONE", WILD, Where::Trail, 1.6, costs(Stuff::Scrap, 5, t("LEAVE 5 SCRAP, TAKE WHAT IS IN IT", Cue::Chest, "WHOEVER LEFT THIS HOPED FOR YOU", &[Thing(Rare::Good)]))),
            GuestBook => f("GUEST BOOK", WILD, Where::Trail, 2.4, t("WRITE YOUR NAME", Cue::Page, "THE LAST ONE WAS HERE NINE YEARS AGO. IT WAS SOMEBODY CALLED MARROW.", &[Cheer(200.0), Treasure])),
        }
    }

    /// Those that may stand in a land, at a place of a sort.
    pub fn of(land: Land, place: Where) -> Vec<Self> {
        Self::ALL.into_iter().filter(|w| { let f = w.facts(); f.place == place && f.lands.contains(&land) }).collect()
    }
}

/// Every land where there are any.
pub fn lands() -> impl Iterator<Item = Land> {
    WILD.iter().chain(TOWN).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_land_has_its_own_and_enough_of_them() {
        for l in lands() {
            let many = [Where::Open, Where::Lot].map(|w| Find::of(l, w).len()).iter().sum::<usize>();
            assert!(many >= 5, "{l:?} has {many}");
        }
        for l in WILD { assert!(Find::of(*l, Where::Alone).len() >= 3, "{l:?}") }
    }

    #[test]
    fn what_they_say_is_short_and_loud() {
        for w in Find::ALL {
            let f = w.facts();
            let t = f.touch.expect("a hand can do something with every one");
            assert!(t.verb.len() < 36 && t.says.len() < 96 && !t.gives.is_empty(), "{w:?}");
            assert!([f.name, t.verb, t.says].iter().all(|s| s.chars().all(|c| !c.is_lowercase())), "{w:?}");
        }
    }
}
