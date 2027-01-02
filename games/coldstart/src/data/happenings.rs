//! What can happen on the way from one place to another. A happening is a setting, what is said, and
//! one of several turns it can take: nobody can tell from outside which. Settings times turns times
//! what is at stake makes some hundreds of them.

use super::{cues::Cue, foes::Kind, stuff::{Heap, Stuff::*, heap}};
use serde::{Deserialize, Serialize};

/// What stands there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Prop {
    /// Somebody, standing.
    Stranger,
    /// Somebody under something heavy.
    Pinned,
    /// Somebody by a fire.
    Camper,
    /// A child's size.
    Small,
    /// Lying down, and not getting up.
    Body,
    Phone, Crate, Parachute, Gramophone, Vending, Grave, Piano, Cage, Television, Suitcase, Pram, Well, Statue, Carousel,
    Balloon, Feast, Nest, Engine, Jukebox, ScrapMan,
    /// A few of them, and all look up.
    Choir,
    Radio, Door, Lift, Mirror, Poster, Drum, Bike, IceCream, Spilt, GasBottle, Rockets, BusStop, Burning,
}

impl Prop {
    #[rustfmt::skip]
    pub const ALL: [Prop; 39] = [
        Prop::Stranger, Prop::Pinned, Prop::Camper, Prop::Small, Prop::Body, Prop::Phone, Prop::Crate, Prop::Parachute, Prop::Gramophone, Prop::Vending, Prop::Grave, Prop::Piano, Prop::Cage, Prop::Television,
        Prop::Suitcase, Prop::Pram, Prop::Well, Prop::Statue, Prop::Carousel, Prop::Balloon, Prop::Feast, Prop::Nest, Prop::Engine, Prop::Jukebox, Prop::ScrapMan, Prop::Bike, Prop::Radio, Prop::Door,
        Prop::Choir, Prop::Lift, Prop::Mirror, Prop::Poster, Prop::Drum, Prop::IceCream, Prop::Spilt, Prop::GasBottle, Prop::Rockets, Prop::BusStop, Prop::Burning,
    ];
    /// There is a lamp, a candle or a fire on it, and so light about it.
    pub fn is_lit(self) -> bool {
        matches!(self, Prop::Camper | Prop::Phone | Prop::Vending | Prop::Grave | Prop::Piano | Prop::Television | Prop::Balloon | Prop::Feast | Prop::Nest | Prop::Engine | Prop::Jukebox | Prop::ScrapMan | Prop::Carousel | Prop::Radio | Prop::Door | Prop::Lift | Prop::IceCream | Prop::Burning)
    }
    /// Somebody is there who can say something, if only from the other end of a wire.
    pub fn speaks(self) -> bool {
        matches!(self, Prop::Stranger | Prop::Pinned | Prop::Camper | Prop::Small | Prop::Phone | Prop::Vending | Prop::Television | Prop::Radio | Prop::Well | Prop::ScrapMan | Prop::Cage | Prop::Balloon | Prop::Feast | Prop::Choir | Prop::BusStop)
    }
}

/// What it comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[rustfmt::skip]
pub enum Turn {
    /// It is what it looks like, and it pays.
    Honest,
    /// People were waiting behind it.
    Ambush,
    /// It was never a person.
    Mimic,
    /// It knows where something is.
    Tip,
    /// It has something to say about before.
    Memory,
    /// It goes off.
    Bang,
    /// It makes a noise, and does not stop.
    Alarm,
    /// Hold out until it is done.
    Siege,
    /// It wants to see how good you are.
    Duel,
    /// Something good, for whoever is there in time.
    Race,
    /// It comes along.
    Follows,
    /// Toss a coin.
    Gamble,
    /// Nobody is there any more, but their things are.
    Empty,
    /// It comes down from above, one after the other.
    Rain,
    /// A thief had it first. After them!
    Thief,
    /// A lot of them walk by, and mind nobody, as long as nobody minds them.
    Parade,
    /// Everybody near is as good as new.
    Feast,
    /// The ground lets go a little.
    Float,
    /// There is a price on something large, and it is near.
    Bounty,
    /// Something to drive, with the keys in it.
    Wheels,
    /// Their house is full, and not of guests: an errand, close by.
    Vermin,
    /// What they had is strewn along the way: an errand.
    Strewn,
    /// Something has to be stood by until it is done, a little way off: an errand.
    Guard,
    /// Something is to be taken to people who wait for it: an errand.
    Carries,
}

/// One setting.
pub struct Happening {
    pub name: &'static str,
    pub prop: Prop,
    /// Heard from a distance, before anything can be seen. One of them.
    pub calls: &'static [&'static str],
    /// What the button does.
    pub verb: &'static str,
    /// What it asks for first.
    pub asks: Option<Heap>,
    pub turns: &'static [Turn],
    pub weight: f32,
    /// Only on a road.
    pub road: bool,
    /// Only while the curfew lasts.
    pub night: bool,
    /// What it sounds like, if not like others of its kind.
    pub sounds: Option<Cue>,
}

impl Happening {
    const fn at_night(self) -> Self { Self { night: true, ..self } }
    const fn heard(self, cue: Cue) -> Self { Self { sounds: Some(cue), ..self } }

    /// How it makes itself heard while nobody has come yet.
    pub fn cue(&self) -> Cue {
        self.sounds.unwrap_or(match self.prop {
            Prop::Phone => Cue::Phone,
            Prop::Pinned => Cue::Scream,
            Prop::Stranger | Prop::Balloon | Prop::BusStop | Prop::Choir => Cue::Whistle,
            Prop::Camper => Cue::Sizzle,
            Prop::Crate | Prop::Parachute => Cue::Beep,
            Prop::Gramophone | Prop::Piano | Prop::Jukebox => Cue::Pluck,
            Prop::Vending | Prop::Nest | Prop::Spilt => Cue::Coin,
            Prop::Television | Prop::Radio => Cue::Flash,
            Prop::Cage => Cue::Bark,
            Prop::Grave => Cue::Dig,
            Prop::Well => Cue::Splash,
            Prop::Body => Cue::Caw,
            Prop::Statue | Prop::ScrapMan | Prop::Mirror => Cue::Ring,
            Prop::Engine => Cue::Servo,
            Prop::Pram | Prop::Suitcase => Cue::Click,
            Prop::Bike => Cue::Stall,
            Prop::Feast | Prop::Lift => Cue::Ding,
            Prop::Door => Cue::Knock,
            Prop::Small | Prop::Carousel | Prop::IceCream => Cue::Bell,
            Prop::Drum => Cue::Thud,
            Prop::Poster => Cue::Hammer,
            Prop::GasBottle | Prop::Rockets => Cue::Hot,
            Prop::Burning => Cue::Burn,
        })
    }
}

use Turn::*;

const fn h(name: &'static str, prop: Prop, verb: &'static str, asks: Option<Heap>, weight: f32, road: bool, turns: &'static [Turn], calls: &'static [&'static str]) -> Happening {
    Happening { name, prop, calls, verb, asks, turns, weight, road, night: false, sounds: None }
}

/// All of them.
pub static HAPPENINGS: [Happening; 82] = [
    h("SOMEBODY IS SCREAMING", Prop::Pinned, "LIFT IT OFF", None, 3.0, false, &[Honest, Ambush, Mimic, Tip, Follows, Bang], &["HELP! PLEASE! I CAN'T FEEL MY LEGS!", "IS SOMEBODY THERE? I CAN HEAR YOU! PLEASE!", "OVER HERE! IT'S COMING BACK! HURRY!", "DON'T GO! DON'T GO! DON'T GO!"]),
    h("A HAND FROM THE RUBBLE", Prop::Pinned, "PULL", None, 1.5, false, &[Honest, Memory, Mimic, Empty, Tip], &["...KNOCK. KNOCK. KNOCK...", "I'VE BEEN COUNTING. NINE YEARS. IS THAT RIGHT?", "TAKE MY HAND. JUST TAKE MY HAND."]).heard(Cue::Knock),
    h("STRANGER AT A FIRE", Prop::Camper, "SIT DOWN", None, 2.5, false, &[Honest, Memory, Ambush, Tip, Gamble, Follows], &["ROOM FOR ONE MORE. MIND THE POT.", "YOU LOOK COLD. EVERYBODY LOOKS COLD.", "EVENING. IS IT EVENING?"]),
    h("BROKEN DOWN", Prop::Stranger, "GIVE THEM PARTS", Some(heap(Parts, 1)), 2.0, true, &[Honest, Ambush, Tip, Follows, Honest], &["HEY! HEY, STOP! DO YOU HAVE A BELT? A HOSE? ANYTHING?", "IT WAS RUNNING A MINUTE AGO. IT WAS SINGING."]),
    h("OUT OF FUEL", Prop::Stranger, "GIVE A LITRE", Some(heap(Fuel, 1)), 1.5, true, &[Honest, Ambush, Tip, Race], &["ONE LITRE! I'M ONE LITRE FROM HOME!", "YOU WOULDN'T LEAVE A BUS DRIVER, WOULD YOU?"]),
    h("ONE HUNGRY TRAVELLER", Prop::Stranger, "SHARE CANNED FOOD", Some(heap(Tin, 1)), 2.0, false, &[Honest, Memory, Tip, Follows, Mimic], &["I DON'T NEED TO EAT. I JUST MISS IT.", "DO YOU SMELL SOUP? TELL ME YOU SMELL SOUP."]),
    h("TOLL", Prop::Stranger, "PAY", Some(heap(Token, 25)), 1.6, true, &[Ambush, Honest, Duel, Ambush], &["ROAD'S PRIVATE. ALWAYS WAS.", "TWENTY-FIVE, OR WE TALK ABOUT IT."]),
    h("A PHONE IS RINGING", Prop::Phone, "ANSWER IT", None, 2.4, false, &[Tip, Memory, Alarm, Honest, Siege, Mimic], &["RRRING. RRRING.", "RRRING. IT HAS BEEN DISCONNECTED FOR YEARS. RRRING."]),
    h("A CALL FOR YOU", Prop::Phone, "ANSWER IT", None, 0.8, false, &[Memory, Mimic, Race], &["RRRING. THE SCREEN SAYS IT IS YOU CALLING."]),
    h("SUPPLY DROP", Prop::Parachute, "CUT IT OPEN", None, 2.0, false, &[Siege, Honest, Race, Ambush, Alarm], &["AN ENGINE GOES OVER. SOMETHING OPENS UP THERE, AND COMES DOWN SLOWLY.", "A RED LIGHT, FALLING."]),
    h("LOCKED CRATE", Prop::Crate, "FORCE IT", None, 1.6, false, &[Honest, Alarm, Bang, Siege, Empty], &["SOMETHING IN THERE TICKS.", "PROPERTY OF THE CURFEW OFFICE. DO NOT. DO NOT."]),
    h("MUSIC IN THE FOG", Prop::Gramophone, "LIFT THE NEEDLE", None, 1.8, false, &[Memory, Siege, Mimic, Honest], &["A WALTZ. SOMEBODY KEEPS WINDING IT UP.", "OUR SONG. IS IT OUR SONG?"]),
    h("THE LAST DANCE", Prop::Gramophone, "ASK FOR A DANCE", None, 0.7, false, &[Honest, Duel, Memory, Follows], &["TAKE YOUR PARTNERS, PLEASE."]),
    h("TALKING MACHINE", Prop::Vending, "PUT IN TOKENS", Some(heap(Token, 15)), 2.0, false, &[Gamble, Honest, Gamble, Memory, Bang], &["ICE COLD! ICE COLD! ICE COLD! IT IS ALL ICE COLD!", "PSST. YES, YOU. BEST PRICES IN THE DARK."]),
    h("FRESH GRAVE", Prop::Grave, "DIG", None, 1.5, false, &[Empty, Mimic, Memory, Honest, Alarm], &["THE EARTH IS STILL SOFT.", "SOMEBODY LEFT A LAMP HERE, AND IT IS LIT."]),
    h("A PIANO IN THE ROAD", Prop::Piano, "PLAY SOMETHING", None, 1.2, true, &[Memory, Alarm, Honest, Follows, Siege], &["ONE KEY, AGAIN AND AGAIN. IT IS THE WIND. IT MUST BE."]),
    h("SOMETHING IN A CAGE", Prop::Cage, "OPEN IT", None, 1.4, false, &[Follows, Follows, Ambush, Duel, Honest], &["WHIMPERING. IT WAGS ITS WHOLE SELF WHEN IT SEES YOU.", "PLEASE DON'T READ THE SIGN."]),
    h("A TELEVISION IS ON", Prop::Television, "WATCH", None, 1.3, false, &[Memory, Mimic, Tip, Alarm], &["AND NOW THE WEATHER. IT WILL BE DARK. IT WILL BE DARK. IT WILL BE", "THE STUDIO AUDIENCE LAUGHS."]),
    h("SOMEBODY'S SUITCASE", Prop::Suitcase, "OPEN IT", None, 1.8, true, &[Honest, Bang, Memory, Empty, Alarm], &["PACKED FOR TWO WEEKS BY THE SEA."]),
    h("A PRAM, ROLLING", Prop::Pram, "LOOK INSIDE", None, 0.9, true, &[Mimic, Bang, Memory, Honest], &["SQUEAK. SQUEAK. SQUEAK. IT IS COMING UPHILL."]),
    h("A VOICE IN THE WELL", Prop::Well, "LET DOWN A WIRE", Some(heap(Wire, 1)), 1.2, false, &[Honest, Mimic, Tip, Memory, Follows], &["HELLO UP THERE! WHAT DAY IS IT?", "IT IS NICE DOWN HERE. YOU SHOULD COME DOWN HERE."]),
    h("LOST CHILD", Prop::Small, "TAKE THEIR HAND", None, 1.6, false, &[Honest, Ambush, Mimic, Memory, Follows], &["HAVE YOU SEEN MY MUM? SHE HAS A RED COAT.", "I'M NOT SUPPOSED TO TALK TO STRANGERS. ARE YOU A STRANGER?"]),
    h("SHE IS SELLING MATCHES", Prop::Small, "BUY SOME", Some(heap(Token, 10)), 1.0, false, &[Honest, Memory, Bang, Tip], &["MATCHES? THEY'RE VERY BRIGHT. THEY'RE THE BRIGHTEST THING LEFT."]),
    h("CHALLENGER", Prop::Stranger, "ACCEPT", None, 1.4, false, &[Duel, Duel, Duel, Ambush], &["THEY SAY YOU'RE GOOD. I SAY SHOW ME.", "I WAS A FENCING INSTRUCTOR. WELL. SOMEBODY WAS."]),
    h("COURIER", Prop::Stranger, "TAKE THE PARCEL", None, 1.8, true, &[Race, Race, Tip, Bang], &["YOU HAVE LEGS! GOOD ONES! LISTEN, I'M LATE, I'M SO LATE", "HALF A MINUTE. IF IT'S NOT THERE IN HALF A MINUTE THEY WON'T PAY."]),
    h("A MAN WITH A MAP", Prop::Stranger, "BUY IT", Some(heap(Token, 20)), 1.6, false, &[Tip, Tip, Ambush, Gamble], &["GENUINE MAP! ONLY SLIGHTLY EATEN!"]),
    h("DEAD COURIER", Prop::Body, "GO THROUGH THE BAG", None, 1.8, true, &[Empty, Tip, Ambush, Memory, Alarm], &["A WHEEL, STILL TURNING."]),
    h("A SOLDIER, SITTING", Prop::Body, "TAKE THE TAGS", None, 1.5, false, &[Empty, Mimic, Memory, Bang], &["ITS EYES ARE ON. THEN THEY ARE NOT."]),
    h("CURFEW CHECK", Prop::Stranger, "SHOW PAPERS", None, 1.2, true, &[Duel, Honest, Alarm, Memory], &["HALT. PAPERS. IT IS PAST THE HOUR.", "CITIZEN. CITIZEN. CITIZEN."]).at_night(),
    h("PILGRIMS", Prop::Stranger, "WALK WITH THEM", None, 1.2, true, &[Memory, Tip, Siege, Follows], &["WE'RE GOING TO WHERE IT WENT DOWN. IT HAS TO BE SOMEWHERE.", "BLESS THE EMBER. BLESS WHAT IS LEFT."]),
    h("A STATUE NOBODY PUT UP", Prop::Statue, "TOUCH IT", None, 1.2, false, &[Mimic, Honest, Siege, Memory], &["IT WAS FACING THE OTHER WAY."]),
    h("THE FAIR IS OPEN", Prop::Carousel, "TAKE A TURN", Some(heap(Token, 5)), 0.9, false, &[Honest, Memory, Mimic, Gamble, Siege], &["ROLL UP! ROLL UP! THE LIGHTS COME ON ONE BY ONE."]),
    h("DOCTOR ON THE ROAD", Prop::Stranger, "GIVE THEM CLOTH", Some(heap(Cloth, 2)), 1.4, true, &[Honest, Honest, Ambush, Tip], &["BANDAGES! I NEED BANDAGES! IT IS NOT FOR ME!"]),
    h("A RADIO, STILL ON", Prop::Radio, "ANSWER", None, 1.4, false, &[Tip, Siege, Memory, Race], &["ANYBODY ON THIS CHANNEL? ANYBODY? WE'RE ON THE ROOF. THEY'RE ON THE STAIRS."]),
    h("CHOIR PRACTICE", Prop::Choir, "SING ALONG", None, 0.7, false, &[Alarm, Memory, Mimic, Honest], &["THEY HOLD ONE NOTE. THEY ARE ALL LOOKING UP."]),
    h("THE LAST ICE CREAM", Prop::IceCream, "ONE, PLEASE", Some(heap(Token, 5)), 1.0, true, &[Honest, Memory, Alarm, Gamble], &["A CHIME, FAR OFF, COMING NEARER. THE SAME EIGHT NOTES."]),
    h("A DOOR, STANDING", Prop::Door, "KNOCK", None, 0.6, false, &[Mimic, Honest, Memory, Siege], &["NO HOUSE. ONLY THE DOOR. THERE IS LIGHT UNDER IT."]),
    h("BETTING ON HOUNDS", Prop::Stranger, "PLACE A BET", Some(heap(Token, 20)), 1.0, false, &[Gamble, Gamble, Gamble, Ambush], &["BLUE COLLAR OR RED COLLAR? COME ON, THEY WON'T RUN FOR EVER."]),
    h("BURNING CRATE", Prop::Burning, "KICK IT OPEN", None, 1.2, false, &[Race, Honest, Bang, Ambush], &["SOMEBODY SET FIRE TO THAT, AND RAN."]).heard(Cue::Burn),
    h("NEST OF ONE", Prop::Cage, "CUT THE LOCK", None, 1.0, false, &[Follows, Honest, Ambush, Memory], &["LET ME OUT AND I'LL TELL YOU WHAT THEY'RE BUILDING."]),
    h("STAR GAZER", Prop::Camper, "LOOK UP", None, 1.2, false, &[Memory, Honest, Tip, Follows], &["THAT ONE. THERE. IT MOVED. I'VE WATCHED IT FOR A YEAR."]),
    h("THE SAME MAN", Prop::Stranger, "SAY HELLO", None, 0.9, true, &[Memory, Tip, Duel, Mimic, Honest], &["WE'VE MET. NO? THEN WE'RE ABOUT TO HAVE.", "YOU AGAIN. FIRST TIME FOR YOU, IS IT?"]),
    h("A TOY SOLDIER", Prop::Small, "WIND IT UP", None, 1.0, false, &[Follows, Alarm, Honest, Bang], &["TIN DRUM. LEFT, LEFT, LEFT."]),
    h("NIGHT FISHING", Prop::Camper, "ASK IF THEY BITE", None, 1.0, false, &[Honest, Memory, Tip, Gamble], &["SHH. YOU'LL WAKE THE ICE."]).at_night(),
    h("A BALLOON COMES DOWN", Prop::Balloon, "CUT IT LOOSE", None, 1.8, false, &[Rain, Float, Rain, Honest, Alarm], &["SOMETHING ENORMOUS SIGHS, AND SETTLES.", "HELLO DOWN THERE! CATCH!"]),
    h("THE TABLE IS LAID", Prop::Feast, "SIT DOWN", None, 1.8, false, &[Feast, Feast, Ambush, Mimic, Memory], &["CANDLES. A WHITE CLOTH. NOBODY.", "DO COME IN. WE HAVE BEEN EXPECTING YOU SINCE THURSDAY."]),
    h("SOMETHING GLITTERS", Prop::Nest, "PUT YOUR HAND IN", None, 1.8, false, &[Thief, Thief, Honest, Mimic, Bang], &["CLINK. CLINK. CLINK. SOMEBODY IS COUNTING.", "UP THERE. IT WINKED."]),
    h("THE MACHINE NOBODY FINISHED", Prop::Engine, "PULL THE LEVER", None, 1.7, false, &[Float, Rain, Bang, Alarm, Float], &["IT HUMS. YOUR TEETH HUM.", "DO NOT PULL THE LEVER. DO NOT PULL THE LEVER. DO NOT"]),
    h("ONE MORE SONG", Prop::Jukebox, "PICK A SONG", Some(heap(Token, 2)), 1.6, false, &[Parade, Feast, Memory, Siege, Honest], &["A SLOW ONE. IT SKIPS WHERE IT ALWAYS SKIPPED.", "TWO TOKENS A SONG. NO REFUNDS. NO REQUESTS."]),
    h("A MAN MADE OF SCRAP", Prop::ScrapMan, "SHAKE HIS HAND", None, 1.4, false, &[Mimic, Honest, Follows, Memory, Bounty], &["SOMEBODY BUILT HIM. SOMEBODY GAVE HIM A HAT.", "HE WAS SMILING THE OTHER WAY."]),
    h("WANTED", Prop::Poster, "READ THE POSTER", None, 2.0, true, &[Bounty, Bounty, Bounty, Duel], &["A HAMMER. FOUR NAILS. A NEW POSTER, AND NOBODY.", "REWARD. REWARD. REWARD."]).heard(Cue::Hammer),
    h("A HUNTER, OUT OF BREATH", Prop::Stranger, "HEAR THEM OUT", None, 1.8, false, &[Bounty, Bounty, Ambush, Tip], &["IT'S BIG. IT'S SO BIG. DO YOU HAVE A BIG GUN?", "I HAD TWELVE SHELLS. IT HAD NONE. IT WON."]),
    h("THE KEYS ARE IN IT", Prop::Body, "TAKE THE KEYS", None, 1.6, true, &[Wheels, Wheels, Alarm, Ambush], &["AN ENGINE TICKS AS IT COOLS.", "HE GOT THIS FAR. HE GOT IT THIS FAR."]),
    h("A SALESMAN, STILL SMILING", Prop::Stranger, "TAKE A TEST DRIVE", Some(heap(Token, 30)), 1.4, true, &[Wheels, Wheels, Gamble, Bang], &["WHAT WILL IT TAKE TO GET YOU BEHIND THIS WHEEL TODAY?", "ONE CAREFUL OWNER! VERY CAREFUL! HE NEVER WENT OUT!"]),
    h("A MARCHING BAND", Prop::Drum, "FALL IN", None, 1.5, false, &[Parade, Parade, Follows, Memory], &["DRUMS. A LONG WAY OFF, AND NOT ONE FOOT OUT OF STEP."]),
    h("THEY ALL LOOK UP", Prop::Choir, "LOOK UP", None, 1.4, false, &[Rain, Parade, Float, Mimic], &["DO YOU HEAR THAT? NO. HIGHER."]),
    h("SOMEBODY LEFT THE GAS ON", Prop::GasBottle, "TURN IT OFF", None, 1.0, false, &[Bang, Honest, Float, Empty], &["HISSSSS."]).heard(Cue::Hot),
    h("A BIRTHDAY", Prop::Feast, "BLOW OUT THE CANDLES", None, 1.2, false, &[Feast, Honest, Bang, Parade, Rain], &["HAPPY BIRTHDAY TO YOU. HAPPY BIRTHDAY TO YOU. HAPPY BIRTHDAY DEAR", "ELEVEN CANDLES. THE CAKE IS CONCRETE."]),
    h("A PICKPOCKET", Prop::Small, "CHECK YOUR POCKETS", None, 1.4, false, &[Thief, Thief, Honest, Follows], &["SORRY! SORRY, DIDN'T SEE YOU THERE! SORRY!"]),
    h("BANK HOLIDAY", Prop::Spilt, "TAKE A HANDFUL", None, 1.3, true, &[Thief, Ambush, Alarm, Honest, Rain], &["TOKENS, ALL OVER THE ROAD. A WHOLE VAN OF THEM."]),
    h("WISHING WELL", Prop::Well, "THROW ONE IN", Some(heap(Token, 1)), 1.4, false, &[Rain, Feast, Gamble, Mimic, Float], &["ONE TOKEN, ONE WISH. THE SIGN IS NEW."]),
    h("THE LAST ELEVATOR", Prop::Lift, "PRESS UP", None, 1.0, false, &[Float, Mimic, Memory, Float], &["GOING UP. GOING UP. GOING UP."]).heard(Cue::Ding),
    h("A NEST OF WIRES", Prop::Nest, "PULL ONE", None, 1.2, false, &[Alarm, Bang, Honest, Bounty], &["SOMETHING IN THERE IS BREATHING THROUGH A FAN."]),
    h("LAST BUS HOME", Prop::BusStop, "WAIT WITH THEM", None, 1.2, true, &[Parade, Memory, Wheels, Mimic], &["IT WILL COME. IT IS ONLY NINE YEARS LATE."]),
    h("A SMALL BRAVE KNIGHT", Prop::Small, "KNEEL", None, 1.0, false, &[Bounty, Follows, Honest, Duel], &["HALT! I GUARD THIS BRIDGE! ...IT IS A PRETEND BRIDGE."]),
    h("RADIO BINGO", Prop::Television, "CHECK YOUR CARD", None, 1.2, false, &[Rain, Gamble, Memory, Alarm], &["LEGS ELEVEN. TWO FAT LADIES. ALL THE SIXES. THE SUN."]),
    h("THE COOK WHO WOULD NOT STOP", Prop::Camper, "TASTE IT", None, 1.6, false, &[Feast, Feast, Mimic, Tip], &["SOUP! SOUP! ORDER UP! WHERE IS EVERYBODY? SOUP!"]),
    h("SHE LOST HER RING", Prop::Stranger, "HELP LOOK", None, 1.3, false, &[Thief, Honest, Race, Memory], &["A BIRD! A METAL BIRD! IT TOOK IT RIGHT OFF MY FINGER!"]),
    h("A PIANO, FALLING", Prop::Piano, "STEP CLOSER", None, 0.7, false, &[Rain, Bang, Memory, Float], &["LOOK OUT BELOW!"]),
    h("THE RECRUITER", Prop::Stranger, "SIGN HERE", None, 1.1, true, &[Parade, Follows, Duel, Bounty], &["WE NEED PEOPLE LIKE YOU! WE NEED PEOPLE! WE NEED"]),
    h("A DIRT BIKE IN THE DITCH", Prop::Bike, "PULL IT OUT", None, 1.3, true, &[Wheels, Wheels, Empty, Alarm], &["ONE WHEEL OVER THE GRASS. SOMEBODY WENT HOME WITHOUT IT."]),
    h("THE TOWN CRIER", Prop::Stranger, "ASK WHAT IS NEW", None, 1.3, false, &[Bounty, Tip, Parade, Race], &["HEAR YE! NOTHING! AND ALL IS NOT WELL!"]),
    h("A MIRROR IN THE STREET", Prop::Mirror, "LOOK INTO IT", None, 0.9, false, &[Mimic, Duel, Feast, Memory], &["YOU WAVE. IT TAKES ITS TIME."]),
    h("FIREWORKS", Prop::Rockets, "LIGHT THE FUSE", None, 1.3, false, &[Rain, Rain, Bang, Alarm], &["THIS WAY UP. LIGHT HERE. STAND BACK. FURTHER."]),
    h("LOCKED OUT OF HIS OWN HOUSE", Prop::Stranger, "TAKE THE KEY", None, 2.2, false, &[Vermin, Vermin, Ambush, Mimic], &["THEY CHANGED THE LOCKS! THEY DO NOT EVEN HAVE HANDS!", "I ONLY WENT OUT FOR MILK. NINE YEARS AGO. NOW LISTEN TO THEM IN THERE."]),
    h("PEST CONTROL", Prop::Stranger, "TAKE THE JOB", None, 2.0, true, &[Vermin, Vermin, Bounty, Ambush], &["NO PEST TOO LARGE! SOME PESTS TOO LARGE! ASK FOR DETAILS!", "MY PARTNER WENT IN FIRST. WE SHARE EVERYTHING. I WOULD LIKE TO STOP."]),
    h("THE UNDERTAKER LOST SOME", Prop::Stranger, "OFFER TO HELP", None, 2.2, true, &[Strewn, Strewn, Mimic, Honest], &["FOUR BOXES FELL OFF MY CART. IF ONE OF THEM IS OPEN, DO NOT WAVE BACK.", "THEY WERE ALL LABELLED. THEY WERE ALL VERY QUIET."]),
    h("A HEAD, STILL TALKING", Prop::Radio, "PROMISE TO LOOK", None, 1.8, false, &[Strewn, Strewn, Memory, Mimic], &["DOWN HERE. NO. LOWER. HELLO. I HAD ARMS THIS MORNING.", "IF YOU FIND A LEFT LEG, THE LEFT ONE IS MINE."]),
    h("SHE HAS A BIG RED BUTTON", Prop::Stranger, "VOLUNTEER", None, 2.0, false, &[Guard, Guard, Bang, Siege], &["I NEED SOMEBODY TO STAND NEXT TO IT! NOT ME! SOMEBODY!", "IT IS PERFECTLY SAFE. THE LAST ONE SAID SO TOO, FOR A WHILE."]),
    h("THE CHURCH OF THE FUSE", Prop::Choir, "ASK WHAT IT DOES", None, 1.6, false, &[Guard, Guard, Parade, Alarm], &["IT WILL HUM THE WORLD AWAKE. IT NEEDS SOME TIME, AND A BELIEVER WITH A GUN."]),
    h("THE DEAD LETTER", Prop::Body, "TAKE THE LETTER", None, 1.8, true, &[Carries, Carries, Empty, Ambush], &["IT HOLDS AN ENVELOPE. IT HOLDS ON QUITE HARD.", "URGENT, IT SAYS. THE INK HAS GONE BROWN. YOU HOPE IT IS INK."]),
    h("A DEAD MAN CALLS", Prop::Phone, "ANSWER IT", None, 1.8, false, &[Carries, Vermin, Strewn, Memory], &["RRRING. THIS IS A RECORDING. I AM DEAD. I NEED A SMALL FAVOUR.", "RRRING. PRESS ONE IF YOU ARE STILL ALIVE."]),
];

/// What is said when it turns out that way: one of them.
pub fn turned(turn: Turn, prop: Prop) -> &'static [&'static str] {
    match turn {
        // Nobody there to thank anybody.
        Honest if !prop.speaks() => &["THERE IS SOMETHING IN IT.", "SOMEBODY LEFT THIS FOR WHOEVER CAME.", "IT WAS WORTH STOPPING FOR."],
        Tip if !prop.speaks() => &["THERE IS A MAP IN IT. ONE PLACE HAS A RING ROUND IT.", "SOMEBODY WROTE DOWN WHERE THE REST IS."],
        Memory if !prop.speaks() => &["SOMEBODY WROTE IT DOWN.", "YOU REMEMBER THIS. YOU WERE NEVER THERE."],
        Honest => &["BLESS YOU. HERE. NO, TAKE IT.", "I HAD GIVEN UP ON PEOPLE. HERE.", "FAIR IS FAIR. THIS IS YOURS.", "YOU STOPPED. NOBODY STOPS."],
        Ambush => &["SORRY. REALLY. IT'S NOTHING PERSONAL.", "NOW!", "TOLD YOU SOMEBODY WOULD STOP.", "HANDS WHERE THE LIGHT IS."],
        Mimic => &["HELP ME HELP ME HELP ME HELP ME HE", "THANK YOU. THANK YOU. HOLD STILL.", "ITS MOUTH DOES NOT MOVE.", "IT HAS YOUR VOICE NOW."],
        Tip => &["LISTEN. THERE IS A PLACE. LET ME MARK IT.", "YOU DID NOT HEAR THIS FROM ME.", "I CAN'T GET IN THERE. MAYBE YOU CAN."],
        Memory => &["LET ME TELL YOU SOMETHING BEFORE I LOSE IT.", "DO YOU REMEMBER THIS TOO?", "THIS ONE ISN'T MINE. I THINK IT'S YOURS."],
        Bang => &["TICK.", "OH NO.", "HA HA HA HA HA"],
        Alarm => &["IT WILL NOT STOP. EVERYTHING HEARD THAT.", "ATTENTION. ATTENTION. ATTENTION."],
        Siege => &["THEY ARE COMING. HOLD ON TO IT!", "NOT YET! IT NEEDS A MINUTE!"],
        Duel => &["ON THREE. ONE.", "SHOW ME, THEN.", "NO GUNS? HA. SUIT YOURSELF."],
        Race => &["THERE, WHERE THE LIGHT IS. GO! GO!", "THE CLOCK IS RUNNING!"],
        Follows => &["CAN I WALK WITH YOU A WHILE?", "I'LL WATCH YOUR BACK. YOU WATCH MINE."],
        Gamble => &["ROUND AND ROUND IT GOES.", "LET US SEE. LET US SEE."],
        Rain => &["LOOK UP!", "HERE IT COMES. MIND YOUR HEAD!", "IT IS RAINING. IT IS RAINING THINGS."],
        Thief => &["HEY! AFTER IT!", "IT HAS IT! IT HAS ALL OF IT!", "THERE! SHOOT IT DOWN!"],
        Parade => &["LET THEM PASS. DO NOT TOUCH THEM.", "HERE THEY COME. STAND STILL."],
        Feast => &["EAT. EAT! THERE IS ENOUGH.", "LIKE IT USED TO BE. FOR A MINUTE."],
        Float => &["OH. OH, THAT IS NEW. JUMP!", "THE GROUND LETS GO OF YOU."],
        Bounty => &["YOU WILL KNOW IT WHEN YOU SEE IT.", "BRING FRIENDS. BRING EVERYTHING."],
        Wheels => &["SHE'S YOURS. BE GOOD TO HER.", "FULL TANK. HALF A MIRROR. GO ON!"],
        Vermin if !prop.speaks() => &["THERE IS A KEY, AN ADDRESS, AND A DRAWING OF TEETH."],
        Strewn if !prop.speaks() => &["THERE IS A LIST. NONE OF IT IS HERE."],
        Guard if !prop.speaks() => &["IT SAYS: DO NOT LEAVE UNATTENDED."],
        Carries if !prop.speaks() => &["THERE IS AN ADDRESS ON IT. SOMEBODY IS STILL WAITING THERE."],
        Vermin => &["GO IN, MAKE A NOISE, COME OUT. IN THAT ORDER.", "MIND THE CARPET. IT WAS MY MOTHER'S. I THINK SHE IS STILL IN THERE."],
        Strewn => &["EACH ONE LIES WHERE THE LAST ONE POINTS.", "IF IT MOVES, IT IS MINE. IF IT BITES, IT IS NOT."],
        Guard => &["STAND CLOSE. CLOSER. NOW DO NOT LET THEM TOUCH IT.", "IT IS LOUD. THEY WILL COME. BE RUDE TO THEM."],
        Carries => &["DO NOT OPEN IT. DO NOT SHAKE IT. DO NOT LISTEN TO IT.", "TELL THEM IT WAS QUICK. IT WAS NOT, BUT TELL THEM."],
        Empty => &["NOBODY. NOT FOR A LONG TIME.", "THEY WON'T BE NEEDING IT."],
    }
}

/// Who comes when it is not people.
pub fn not_people(level: u8, chance: f32) -> Kind {
    const WHO: [Kind; 9] = [Kind::Husk, Kind::Mannequin, Kind::Usher, Kind::Hound, Kind::Lineman, Kind::Nurse, Kind::Doorman, Kind::Photographer, Kind::Collector];
    let can: Vec<Kind> = WHO.into_iter().filter(|k| k.facts().from_level <= level).collect();
    can[((chance.clamp(0.0, 0.999)) * can.len() as f32) as usize]
}

/// Something large enough to put a price on, for how far out one is.
pub fn wanted(level: u8, chance: f32) -> Kind {
    const WHO: [Kind; 8] = [Kind::Hauler, Kind::Plough, Kind::Warden, Kind::Strider, Kind::Matron, Kind::Champion, Kind::Collector, Kind::Choir];
    // The first of them are for anybody; the rest wait until one is out where they live.
    let can = WHO.into_iter().enumerate().filter(|(i, k)| *i < 2 || k.facts().from_level.max(3) <= level).count().max(2);
    WHO[(chance.clamp(0.0, 0.999) * can as f32) as usize]
}

/// Picks one for a chance from 0 to 1.
pub fn pick(road: bool, chance: f32) -> usize {
    let all: f32 = HAPPENINGS.iter().filter(|h| road || !h.road).map(|h| h.weight).sum();
    let mut left = chance.clamp(0.0, 0.9999) * all;
    for (i, h) in HAPPENINGS.iter().enumerate() {
        if road || !h.road {
            left -= h.weight;
            if left < 0.0 {
                return i;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_hundreds() {
        let many: usize = HAPPENINGS.iter().map(|h| h.calls.len() * { let mut t = h.turns.to_vec(); t.sort_by_key(|t| *t as u8); t.dedup(); t.len() }).sum();
        assert!(many > 450, "{many}");
        assert!(HAPPENINGS.iter().all(|h| !h.calls.is_empty() && h.turns.len() >= 3));
        assert!((0..100).all(|i| !HAPPENINGS[pick(false, i as f32 / 100.0)].road));
    }
}
