//! What things and people are called.

use super::{guns::{GunKind, Maker}, stuff::{Element, Rare}};
use oz_core::rng::Rng;

fn one<'a>(rng: &mut Rng, from: &[&'a str]) -> &'a str {
    from[rng.below(from.len())]
}

/// A gun's name, the way its maker names them.
pub fn gun(rng: &mut Rng, maker: Maker, kind: GunKind, element: Element, rare: Rare) -> String {
    let model = match maker {
        Maker::Hollis => one(rng, &["MARGARET", "OLD WINIFRED", "CONSTANCE", "THE ELDEST", "PRUDENCE", "BEATRIX", "NELL", "HARRIET", "AUGUSTA"]),
        Maker::Vanta => one(rng, &["NOBODY", "HUSHED", "UNSEEN", "LATE HOUR", "CLOSED DOOR", "SOFT STEP", "MOTH", "BLACK MILK"]),
        Maker::Oxbow => one(rng, &["GATEPOST", "HARROW", "COULTER", "BADGER", "LONG ACRE", "HEDGE", "DROVER", "BULLOCK", "THRESHER"]),
        Maker::Kestrel => one(rng, &["RATTLE", "HAIL", "K-40", "K-90", "STARLING", "SWIFT", "WINDHOVER", "CLATTER"]),
        Maker::Meridian => one(rng, &["NOON", "PRISM", "LUMEN", "ZENITH", "SOLSTICE", "ARC-3", "CORONA", "DAYBREAK"]),
        Maker::Brickworks => one(rng, &["FOREMAN", "LINTEL", "KEYSTONE", "HOD", "RUBBLE", "MORTAR", "GIRDER", "DEMOLITION"]),
        Maker::SaintRoche => one(rng, &["WARD SISTER", "TONIC", "SUTURE", "SECOND OPINION", "NIGHT NURSE", "REMEDY", "DOSAGE"]),
        Maker::Tallow => one(rng, &["WICK", "SNUFFER", "CHANDLER", "TAPER", "RUSHLIGHT", "BONFIRE", "GREASE"]),
        Maker::Parallax => one(rng, &["OBLIQUE", "ALREADY", "SIDEREAL", "ELSEWHERE", "SECOND SIGHT", "TANGENT", "ANSWER"]),
        Maker::Junction => one(rng, &["BITS", "NUMBER 12", "SPARE", "SIDING", "WHAT'S LEFT", "TUESDAY", "POINTS", "BRANCH LINE"]),
    };
    let before = match element {
        Element::Fire => one(rng, &["SCALDING ", "FEVERED ", "SMOKING "]),
        Element::Shock => one(rng, &["LIVE ", "STATIC ", "HUMMING "]),
        Element::Acid => one(rng, &["BITTER ", "PITTED ", "WEEPING "]),
        Element::Frost => one(rng, &["WINTERED ", "NUMB ", "STILL "]),
        Element::None if rare >= Rare::Good => one(rng, &["TRUE ", "PATIENT ", "HEAVY ", "STEADY ", "QUICK ", "KIND "]),
        Element::None => "",
    };
    format!("{before}{model} {}", kind.name())
}

/// One of the few that have a name of their own, and what is told of it.
pub fn storied(rng: &mut Rng) -> (&'static str, &'static str) {
    const ALL: [(&str, &str); 18] = [
        ("THE LAST GOOD MORNING", "ENGRAVED: 'FOR DAD, WHO GOT UP.'"),
        ("PLEASE HOLD", "A CALL CENTRE'S. IT PLAYED MUSIC TO ITSELF."),
        ("EXIT INTERVIEW", "HUMAN RESOURCES KEPT IT IN THE THIRD DRAWER."),
        ("NO REFUNDS", "TAPED UNDER A COUNTER FOR THIRTY YEARS."),
        ("HER SIDE OF THE STORY", "SHE NEVER TOLD IT TWICE THE SAME."),
        ("WHAT THE SUN SAID", "IT IS WARM ON ONE SIDE. NOBODY KNOWS WHY."),
        ("LOST PROPERTY", "PLATFORM 4, UNCLAIMED, WET THROUGH."),
        ("THE LANDLORD", "IT COMES ON THE FIRST OF THE MONTH."),
        ("SMALL HOURS", "FOUND BESIDE A COT IN AN EMPTY WARD."),
        ("ENCORE", "THE THEATRE BURNED. THE AUDIENCE STAYED."),
        ("FIFTH OF NOVEMBER", "SOMEBODY'S FAVOURITE NIGHT."),
        ("ALL CALLERS ARE EQUAL", "THE EXCHANGE STILL PUTS ONE THROUGH, SOME NIGHTS."),
        ("GRANDMOTHER'S OPINION", "NOT ASKED FOR."),
        ("THE 9:40", "IT IS ALWAYS ON TIME."),
        ("A QUIET WORD", "HE ONLY EVER HAD ONE."),
        ("STANDING ORDER", "PAID, EVERY MONTH, TO SOMEBODY WHO IS GONE."),
        ("BIRTHDAY CANDLE", "SEVEN SMALL NOTCHES. THEN NONE."),
        ("OUT OF OFFICE", "BACK MONDAY."),
    ];
    ALL[rng.below(ALL.len())]
}

/// Somebody: a first name they were given, and what the body they are in was made for.
pub fn someone(rng: &mut Rng) -> String {
    const FIRST: [&str; 48] = [
        "ALMA", "BRAM", "CECILY", "DESMOND", "EDIE", "FENNEL", "GUS", "HATTIE", "IVO", "JUNE", "KOFI", "LENKA", "MORWEN", "NADIA", "OTIS", "PEARL", "QUILL", "ROSA", "SAUL", "TILDA", "UMA", "VERNON", "WREN", "XENIA", "YUSUF", "ZELDA",
        "ARLO", "BIRDIE", "COLM", "DOT", "EZRA", "FLORA", "GRETA", "HESTER", "INEZ", "JONAH", "KIT", "LORNE", "MABEL", "NILS", "OPAL", "PIPER", "RHODES", "SUNNY", "TOVE", "VIOLET", "WALT", "ABRA",
    ];
    const WAS: [&str; 24] = [
        "THE POSTMAN", "OF PLATFORM 4", "THE NURSE", "TILL NUMBER 6", "THE LIFTMAN", "WHO SWEEPS", "THE LIBRARIAN", "THE BUS", "THE TUNER", "OF THE POOL", "THE BAKER", "NIGHT SHIFT", "THE USHER", "WHO WAITED", "THE CRANE", "OF THE FAIR", "THE WAITER",
        "THE GARDENER", "THE JANITOR", "MOTHER OF NONE", "THE WELDER", "ON LOAN", "THE SECOND", "THE TEACHER",
    ];
    format!("{} {}", one(rng, &FIRST), one(rng, &WAS))
}

/// A town, a camp or a stop on the road.
pub fn place(rng: &mut Rng) -> String {
    const A: [&str; 26] = ["LANTERN", "KETTLE", "SUNDAY", "COPPER", "HOLLOW", "TIN", "EMBER", "CANDLE", "WINTER", "MILK", "LATE", "PENNY", "HARBOUR", "THREAD", "SPARE", "LONG", "GOOD", "LAST", "PAPER", "WARM", "BARLEY", "SIGNAL", "FERRY", "BRAMBLE", "OLD", "QUIET"];
    const B: [&str; 22] = ["END", "CROSS", "MARKET", "HALT", "STEPS", "GATE", "FIELD", "HOPE", "ROW", "YARD", "WICK", "COMMON", "BRIDGE", "KITCHEN", "FOLD", "REACH", "PARADE", "HEARTH", "CORNER", "SIDING", "TERRACE", "FALLS"];
    format!("{} {}", one(rng, &A), one(rng, &B))
}

/// A building somebody would climb: what the sign still says. One either slept there or worked there.
pub fn tower(rng: &mut Rng, hotel: bool) -> String {
    const INNS: [&str; 10] = ["THE ALBION", "CONTINENTAL", "THE REGENT", "ASTORIA", "THE BELVEDERE", "HARBOUR VIEW", "THE MAJESTIC", "FIRST LIGHT", "ORPHEUM", "THE EVENING STAR"];
    const FIRMS: [&str; 10] = ["HARGREAVE", "MERIDIAN", "PALISADE", "NORTHERN MUTUAL", "GILT & SONS", "PROVIDENCE", "UNITED COLD", "CONTINENTAL", "LAST RESERVE", "WARD & WICK"];
    const B: [&str; 7] = ["TOWER", "HOUSE", "BUILDING", "PLAZA", "CENTRE", "HEIGHTS", "EXCHANGE"];
    if hotel { format!("{} HOTEL", one(rng, &INNS)) } else { format!("{} {}", one(rng, &FIRMS), one(rng, &B)) }
}

/// A blade's name.
pub fn blade(rng: &mut Rng, kind: &str, element: Element, rare: Rare) -> String {
    let before = match element {
        Element::Fire => "BLISTERING ",
        Element::Shock => "CRACKLING ",
        Element::Acid => "CORRODED ",
        Element::Frost => "RIMED ",
        Element::None => match rare {
            Rare::Plain => one(rng, &["BENT ", "TAPED ", "BLUNT ", "", ""]),
            Rare::Good => one(rng, &["HONEST ", "GROUND ", "BALANCED "]),
            _ => one(rng, &["PATIENT ", "HUNGRY ", "BELOVED ", "FAMOUS "]),
        },
    };
    let after = if rare >= Rare::Great { one(rng, &[" OF THE NIGHT SHIFT", " OF ROOM 9", " OF THE LONG ROAD", " THAT CAME BACK", " OF SOMEBODY'S FATHER"]) } else { "" };
    format!("{before}{kind}{after}")
}

/// What a business called itself: 0 sold things, 1 fed people, 2 saw to them, 3 saw to cars. `nth` counts
/// the lots of a town, so that no two next to each other have the same name.
pub fn business(nth: i32, sort: usize) -> String {
    const SHOPS: [&str; 37] = ["ODDS & SUNDRIES", "THE WARM LAMP CO", "HALF PRICE SUN", "BUTTONS", "PENNY & DAUGHTERS", "RADIO RENTALS", "SECOND FACES", "EVERYTHING MUST GO", "UMBRELLAS ETC", "THE CLOCK MENDER", "BLANKET WORLD", "FRESH TODAY", "TOYS", "HATS", "GOOD SHOES", "LIGHT & SONS", "PARTS FOR PEOPLE", "THE PAPER SHOP", "NIGHT CHEMIST", "OPEN LATE",
        "CANDLES BY WEIGHT", "THE KEY CUTTER", "BATTERIES", "WOOL", "FRAMES & GLASS", "TWICE LOVED", "THE CORNER SHOP", "PIANOS TUNED", "MAPS", "ALARM CLOCKS", "THE GLOVE BOX", "DRY GOODS", "LAMPSHADES", "BOOKS, MOSTLY", "THE TIN SHELF", "WINTER COATS", "SPARE EYES"];
    const DINERS: [&str; 19] = ["SUNNY SIDE UP", "THE LAST CUP", "EGGS ALL DAY", "PATTY'S", "BLUE PLATE", "THE KETTLE", "NOODLES", "PIE", "GOOD MORNING", "TABLE FOR TWO", "SOUP", "THE WARM SPOON", "PANCAKES", "SIT DOWN", "THE BISCUIT TIN", "SECOND HELPING", "COFFEE", "OPEN KITCHEN", "ONE MORE BITE"];
    const CLINICS: [&str; 13] = ["MEMORY CLINIC", "CARRY ON CENTRE", "SECOND SPRING", "TRANSFERS & CARE", "THE KIND HANDS", "NEW BODY NEW YOU", "THE WAITING ROOM", "STILL YOU", "GENTLE EXIT", "HEARTS & HINGES", "WAKE UP WARM", "THE QUIET WARD", "CORE & FAMILY"];
    const GARAGES: [&str; 13] = ["TYRES", "BEN'S GARAGE", "WE FIX ANYTHING", "OIL CHANGE", "THE PIT STOP", "MOTORS", "BRAKES", "NO JOB TOO SMALL", "PUSH START", "THE SPANNER", "DENTS OUT", "SPARE WHEEL", "RUNS LIKE NEW"];
    let all = match sort { 0 => &SHOPS[..], 1 => &DINERS[..], 2 => &CLINICS[..], _ => &GARAGES[..] };
    all[nth.rem_euclid(all.len() as i32) as usize].to_string()
}
