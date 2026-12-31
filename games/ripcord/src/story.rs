//! The story: Whirl City decides everything with tops, OVERWIND is buying the dishes, and under it
//! all something sleeps that was here first. Five acts, each chapter told by somebody of the town
//! and ending with something done in it; and favours, which are smaller stories beside it.

use crate::{
    below, city::{self, CITY, Shop},
    doings,
    folk::{self, ALLEYS, CORPOS, DISTRICTS, FIRST_BELOW, LAST},
    purse::{self, PACKS},
    rules::Rare,
};
use bevy::prelude::*;
use oz_arcade::prelude::Profile;

/// What a chapter or a favour waits for. Those that say SINCE count from when it was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Battles won, since.
    Wins(i64),
    /// Drinks at the Warm Cup.
    Cups(i64),
    Rank(usize),
    Beat(u8),
    /// Hidden courts found.
    Courts(i64),
    /// Won in hidden courts, since.
    AlleyWins(i64),
    /// Of the six.
    Badges(usize),
    /// The BIG ONE beaten, since.
    Giants(i64),
    /// Lost springs found.
    Springs(i64),
    /// Parcels brought in time, since.
    Jobs(i64),
    /// Things landed from the canal, since.
    Catches(i64),
    /// Stamps struck, since.
    Stamps(i64),
    /// Parts forged of others, since.
    Forged(i64),
    /// Pairs of parts that were heard to sing.
    Duets(i64),
    /// Different cups won.
    Trophies(i64),
    /// Floors down.
    Depth(i64),
    /// Been in the town below.
    Below,
    /// People of one people beaten: which, and how many.
    Of(usize, i64),
    /// Have so many parts this rare.
    Have(Rare, i64),
    /// Parts pulled out of a dish of the same kind: smashes, parries and so on, since.
    Feat(Feat, i64),
    /// Say what is to become of the first top.
    Choose,
    /// Play the first top.
    First,
    Never,
}

/// What can be done in a battle that somebody might ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feat {
    Smashes,
    Parries,
    Bursts,
    Outs,
    Perfects,
    /// Blows in a row, the longest so far.
    Row,
}
impl Feat {
    pub const ALL: [Feat; 6] = [Feat::Smashes, Feat::Parries, Feat::Bursts, Feat::Outs, Feat::Perfects, Feat::Row];
    fn key(self) -> &'static str {
        ["did_smashes", "did_parries", "did_bursts", "did_outs", "did_perfects", "did_row"][self as usize]
    }
}
/// Notes what a battle had in it.
pub fn note(p: &mut Profile, t: &crate::battle::Tally) {
    for (f, n) in Feat::ALL.into_iter().zip([t.smashes, t.parries, t.bursts, t.outs, t.perfects]) {
        p.set(f.key(), p.get(f.key()) + n as i64);
    }
    p.set(Feat::Row.key(), p.get(Feat::Row.key()).max(t.combo as i64));
}

impl Goal {
    /// The number it counts from, if it counts from when it was asked.
    fn mark(self, p: &Profile) -> i64 {
        match self {
            Goal::Wins(_) => p.get("wins"),
            Goal::AlleyWins(_) => p.get("alleys"),
            Goal::Giants(_) => p.get("giants"),
            Goal::Jobs(_) => p.get("jobs"),
            Goal::Catches(_) => p.get("catches"),
            Goal::Stamps(_) => p.get("stamped"),
            Goal::Forged(_) => p.get("forged"),
            Goal::Feat(Feat::Row, _) => 0,
            Goal::Feat(f, _) => p.get(f.key()),
            _ => 0,
        }
    }
    /// Done, of how many.
    pub fn along(self, p: &Profile, mark: i64) -> (i64, i64) {
        let once = |b: bool| (b as i64, 1);
        match self {
            Goal::Wins(n) | Goal::AlleyWins(n) | Goal::Giants(n) | Goal::Jobs(n) | Goal::Catches(n) | Goal::Stamps(n) | Goal::Forged(n) => (self.mark(p) - mark, n),
            Goal::Feat(f, n) => (p.get(f.key()) - mark, n),
            Goal::Cups(n) => (p.get("cups"), n),
            Goal::Rank(n) => once(purse::rank(p) >= n),
            Goal::Beat(who) => once(purse::beaten(p, who) > 0),
            Goal::Courts(n) => ((0..ALLEYS).filter(|k| purse::court(p, *k)).count() as i64, n),
            Goal::Badges(n) => (purse::badges(p) as i64, n as i64),
            Goal::Springs(n) => (doings::springs(p), n),
            Goal::Duets(n) => (doings::duets(p), n),
            Goal::Trophies(n) => (doings::trophies(p), n),
            Goal::Depth(n) => (doings::deepest(p), n),
            Goal::Below => once(p.get("below") > 0),
            Goal::Of(d, n) => (purse::beaten_in(p, d) as i64, n),
            Goal::Have(rare, n) => (crate::parts::all().filter(|id| id.part().rare == rare && purse::has(p, *id) > 0).count() as i64, n),
            Goal::Choose => once(choice(p).is_some()),
            Goal::First => once(p.get("first") > 0),
            Goal::Never => (0, 1),
        }
    }
    /// Where to go for it, seen from there.
    pub fn place(self, p: &Profile, from: Vec2) -> Option<Vec2> {
        let shop = |kind: Shop| CITY.shops.iter().filter(|s| s.kind == kind).map(|s| s.door).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
        let here = match self {
            Goal::Wins(_) | Goal::Rank(_) => CITY.dishes[1],
            Goal::Cups(_) | Goal::Jobs(_) => shop(Shop::Cafe)?,
            Goal::Stamps(_) | Goal::Forged(_) | Goal::Duets(_) => shop(Shop::Bench)?,
            Goal::Have(..) => shop(Shop::Packs)?,
            Goal::Beat(who) => city::home(who),
            // (Which one is for the player to find out. The next they know of, or none.)
            Goal::Courts(_) | Goal::AlleyWins(_) => CITY.dishes[city::HIDDEN + (0..ALLEYS).find(|k| purse::court(p, *k))?],
            Goal::Badges(_) => CITY.dishes[(0..DISTRICTS).find(|d| !purse::has_badge(p, *d))? + 1],
            Goal::Of(d, _) => city::home(folk::one_of(d, 0)),
            Goal::Giants(_) => CITY.dishes[0],
            Goal::Catches(_) => CITY.canal.points.iter().copied().filter(|q| q.length() < city::EDGE - 10.0).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))?,
            Goal::Trophies(_) => CITY.dishes[doings::GREENS + (0..doings::TROPHIES.len()).find(|n| doings::won(p, *n) == 0).map_or(0, |n| doings::TROPHIES[n].green)],
            Goal::Depth(_) | Goal::First | Goal::Choose => CITY.dishes[below::WELL],
            Goal::Below => CITY.lift,
            Goal::Springs(_) | Goal::Feat(..) | Goal::Never => return None,
        };
        // From one town to the other it is the lift first.
        Some(match (below::is(from), below::is(here)) {
            (true, false) => below::LIFT,
            (false, true) => CITY.lift,
            _ => here,
        })
    }
}

/// What a player decided about the first top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    Wakes,
    Sleeps,
}
pub fn choice(p: &Profile) -> Option<Fate> {
    match p.get("fate") {
        1 => Some(Fate::Wakes),
        2 => Some(Fate::Sleeps),
        _ => None,
    }
}
pub fn choose(p: &mut Profile, fate: Fate) {
    p.set("fate", fate as i64 + 1);
}

pub struct Chapter {
    pub name: &'static str,
    /// Who tells it.
    pub who: u8,
    pub told: &'static [&'static str],
    /// Told instead if the first top is left asleep.
    pub asleep: &'static [&'static str],
    /// What to do, in a few words.
    pub todo: &'static str,
    pub goal: Goal,
    pub coins: i64,
    pub pack: Option<usize>,
}
impl Chapter {
    pub fn told(&self, p: &Profile) -> &'static [&'static str] {
        if choice(p) == Some(Fate::Sleeps) && !self.asleep.is_empty() { self.asleep } else { self.told }
    }
}
/// What each act is called, and the chapter it begins with.
pub const ACTS: [(&str, usize); 5] = [("ACT ONE: A NEW FACE", 0), ("ACT TWO: BEHIND THE HOUSES", 8), ("ACT THREE: WHAT SLEEPS", 16), ("ACT FOUR: THE GLASS TOWER", 25), ("ACT FIVE: THE LAST CORD", 33)];
pub fn act(n: usize) -> &'static str {
    ACTS.iter().rev().find(|a| a.1 <= n).map_or("", |a| a.0)
}
/// The chapter with which the lift begins to move.
pub const LIFT_OPENS: usize = 13;
pub fn lift_moves(p: &Profile) -> bool {
    now(p) >= LIFT_OPENS || p.get("below") > 0
}

const COGSWORTH: u8 = 0;
const OLD_DUTCH: u8 = 5;
const BRICKS: u8 = 6;
const GRETA: u8 = 7;
const HOLLOW: u8 = 44;
const MAMA_RATCHET: u8 = LAST + 2;
const WHISPER: u8 = LAST + 5;
const CHAIRWOMAN: u8 = (FIRST_BELOW - CORPOS) as u8 + 4;
const KLINE: u8 = CHAIRWOMAN + 1;
const COLLECTOR: u8 = CHAIRWOMAN + 2;

const INTERN: u8 = CHAIRWOMAN - 4;
const LEDGER: u8 = CHAIRWOMAN - 3;
const SYNERGY: u8 = CHAIRWOMAN - 2;
const HEAD_OF_SPIN: u8 = CHAIRWOMAN - 1;
const OPTIONS: u8 = CHAIRWOMAN + 3;
const NEDS: u8 = LAST + 4;
const PIP: u8 = 1;
const SPROUT: u8 = FIRST_BELOW as u8;
const MOSS: u8 = SPROUT + 1;
const HUMUS: u8 = SPROUT + 5;
const MOTHER_BLOOM: u8 = SPROUT + 7;
const PENDULA: u8 = SPROUT + 9;
const CARILLON: u8 = SPROUT + 12;
const UNWINDER: u8 = SPROUT + 14;
const GRANDFATHER: u8 = SPROUT + 15;
const BLOOM: usize = DISTRICTS;
const CHIME: usize = DISTRICTS + 1;

pub static CHAPTERS: [Chapter; 38] = [
    Chapter { name: "OFF THE LAST TRAM", who: COGSWORTH, told: &["THAT WAS THE LAST TRAM. THERE IS NO NEXT ONE, SO WELCOME.", "NOBODY SIGNS PAPERS IN WHIRL CITY. RENT, QUARRELS, WEDDINGS: TWO TOPS GO INTO A DISH, AND WHAT THE LAST ONE SPINNING SAYS IS SO.", "YOU HAVE A TOP. GOOD. WIN WITH IT ONCE, AND SOMEBODY WILL ASK YOUR NAME."], asleep: &[], todo: "WIN A BATTLE. THE YARD IS FULL OF BEGINNERS", goal: Goal::Wins(1), coins: 60, pack: Some(0) },
    Chapter { name: "WHERE THE TOWN TALKS", who: OLD_DUTCH, told: &["I SAW THAT. CLUMSY, BUT IT STOOD UP LAST, AND THAT IS ALL A DISH ASKS.", "GO AND DRINK SOMETHING AT THE WARM CUP. HOT HANDS PULL BETTER, AND EVERYTHING THAT HAPPENS HERE IS TOLD THERE FIRST."], asleep: &[], todo: "HAVE A DRINK AT THE WARM CUP", goal: Goal::Cups(1), coins: 60, pack: None },
    Chapter { name: "PIPS SPRINGS", who: PIP, told: &["I HAD A WHOLE BAG OF SPRINGS. THEN I SNEEZED.", "THEY ARE EVERYWHERE NOW! THEY GLOW, SO YOU CAN SEE THEM. SOME HANG IN THE AIR AND YOU HAVE TO JUMP.", "FIND A FEW? YOU CAN KEEP THEM. I JUST DO NOT WANT MUM TO STEP ON ONE."], asleep: &[], todo: "PICK UP 3 LOST SPRINGS", goal: Goal::Springs(3), coins: 80, pack: None },
    Chapter { name: "SOUP IS A SERIOUS THING", who: OLD_DUTCH, told: &["THE WARM CUP LOST ITS RUNNER. TOOK THE LAST TRAM, THE FOOL.", "TAKE A PARCEL ACROSS TOWN BEFORE IT GOES COLD. IT PAYS, AND YOU LEARN WHERE THE STREETS GO. NOT WHERE THEY SEEM TO GO. WHERE THEY GO."], asleep: &[], todo: "BRING A PARCEL FROM THE WARM CUP IN TIME", goal: Goal::Jobs(1), coins: 100, pack: None },
    Chapter { name: "A NAME", who: BRICKS, told: &["GRETA DOES NOT PLAY NOBODIES. SHE HAS NOTHING AGAINST THEM. SHE JUST CANNOT SEE THEM.", "PEOPLE LOOK AT WHO YOU BEAT. BEAT SOMEBODY, AND THE NEXT ONE UP LOOKS AT YOU. THAT IS ALL A NAME IS."], asleep: &[], todo: "BECOME A NEW FACE: WIN REPUTATION", goal: Goal::Rank(1), coins: 100, pack: Some(0) },
    Chapter { name: "THE YARD", who: GRETA, told: &["SO YOU ARE THE ONE FROM THE TRAM.", "SIX OF US HOLD A BADGE. SIX QUARTERS, SIX DISHES. PEOPLE THINK IT IS FOR SHOW.", "BEAT FOUR OF MINE, THEN COME AND PUSH. THE BADGE IS HEAVIER THAN IT LOOKS."], asleep: &[], todo: "BEAT GRANITE GRETA IN THE YARD", goal: Goal::Beat(GRETA), coins: 200, pack: Some(1) },
    Chapter { name: "THE TAPE MEASURE", who: GRETA, told: &["KEEP THE BADGE. THIS MORNING A LETTER CAME: OVERWIND BOUGHT THE GROUND UNDER MY DISH.", "BOUGHT! IN A TOWN WITH NO PAPERS! THE GLASS TOWER WENT UP LAST YEAR, AND NOW THEIR SURVEYOR WALKS ABOUT THE WEST GREEN WITH A TAPE.", "THEY PLAY TOO. THEY THINK IT MAKES IT LEGAL. SO GO AND MAKE IT ILLEGAL."], asleep: &[], todo: "BEAT SURVEYOR KLINE ON THE WEST GREEN", goal: Goal::Beat(KLINE), coins: 300, pack: None },
    Chapter { name: "A CUP ON THE GREEN", who: COGSWORTH, told: &["KLINE RAN OFF AND LEFT THE TAPE. WE CUT IT INTO BOOKMARKS.", "TO CELEBRATE, THE GREENS PLAY FOR CUPS AGAIN. THREE BATTLES IN A ROW, AND THE CUP IS YOURS. LOSE ONE, AND IT IS SOMEBODY ELSES.", "START WITH THE TIN ONE. IT DENTS, SO NOBODY MINDS WHO HAS IT."], asleep: &[], todo: "WIN A CUP AT ONE OF THE THREE GREENS", goal: Goal::Trophies(1), coins: 300, pack: Some(1) },
    Chapter { name: "NOT ON THEIR MAP", who: MAMA_RATCHET, told: &["CLOSE THE DOOR, CHILD. OH. THERE IS NO DOOR. THAT IS HOW YOU KNOW IT IS A GOOD PLACE.", "THEY CAN ONLY BUY WHAT IS ON A MAP. BEHIND THE HOUSES THERE ARE DISHES NOBODY EVER DREW. LOOK FOR THE NARROW GAPS AND THE GREEN LAMPS.", "WE PLAY ROUGH HERE. LOSE, AND IT COSTS YOU. WIN, AND THE WHOLE TOWN KNOWS BY MORNING."], asleep: &[], todo: "WIN 2 BATTLES IN HIDDEN COURTS", goal: Goal::AlleyWins(2), coins: 250, pack: Some(1) },
    Chapter { name: "WHAT THEY THREW AWAY", who: WHISPER, told: &["PSST. LAST NIGHT TWO PEOPLE IN TIES STOOD ON THE BRIDGE AND THREW SOMETHING IN THE CANAL. HEAVY. IT WENT PLOP, AND THEN IT WENT CLANG.", "TAKE A MAGNET AND A CORD. STAND AT THE WATER. PULL WHEN IT PULLS. SOMEWHERE DOWN THERE IS SOMETHING THEY DID NOT WANT FOUND."], asleep: &[], todo: "LAND 3 THINGS FROM THE CANAL", goal: Goal::Catches(3), coins: 250, pack: None },
    Chapter { name: "A DRAWING, WET", who: WHISPER, told: &["THERE. BETWEEN THE BOOTS. A DRAWING OF THEIR TOWER. SEE THE PART THAT GOES UP? SMALL. NOW SEE THE PART THAT GOES DOWN.", "I CANNOT READ THIS HAND. IT IS OLD. OLDER THAN THE TOWER. HUSH-HUSH CAN READ IT, BUT NOT FOR FREE, AND NOT FOR SOMEBODY WHO NEVER BEAT THEM."], asleep: &[], todo: "BEAT HUSH-HUSH IN THE UNDERSIDE", goal: Goal::Beat(40), coins: 350, pack: None },
    Chapter { name: "YOUR OWN MARK", who: OLD_DUTCH, told: &["HUSH-HUSH SAYS THE DRAWING IS OF A TOP. THEN HUSH-HUSH SAID NOTHING, FOR AN HOUR.", "WHILE WE WAIT: EVERY MAKER HAS A STAMP. STRIKE ONE INTO A PART AT THE WORKBENCH, AND IT DOES WHAT YOU WANT, NOT WHAT THE SHOP WANTED. SCRAP PAYS FOR IT."], asleep: &[], todo: "STRIKE A STAMP INTO A PART AT THE WORKBENCH", goal: Goal::Stamps(1), coins: 200, pack: Some(1) },
    Chapter { name: "WHAT THE BADGES HOLD", who: OLD_DUTCH, told: &["SIT. I AM OLD ENOUGH TO TELL THIS ONLY ONCE.", "BEFORE THE TOWN THERE WAS A TOP. ONE. BIGGER THAN A HOUSE. IT SPUN SO LONG THAT THE STREETS GREW ROUND IT, WHICH IS WHY NONE OF THEM IS STRAIGHT.", "THEN IT LAY DOWN AND SLEPT. THE SIX BADGES ARE THE PINS THAT KEEP IT ASLEEP. SOMEBODY SHOULD HOLD THEM WHO CANNOT BE BOUGHT."], asleep: &[], todo: "HOLD TWO BADGES", goal: Goal::Badges(2), coins: 400, pack: Some(2) },
    Chapter { name: "THE LIFT", who: INTERN, told: &["PLEASE DO NOT SHOUT. I ONLY WORK HERE. I THINK. THEY HAVE NOT PAID ME, SO IT IS HARD TO SAY.", "THE CAGE NEXT TO THE FORECOURT GOES DOWN. I PRESSED THE BUTTON ONCE. THERE IS A LIGHT DOWN THERE. AND SOMEBODY WAVED.", "I LEFT IT UNLOCKED. I ALWAYS LEAVE THINGS UNLOCKED. THAT IS WHY I AM STILL AN INTERN."], asleep: &[], todo: "TAKE THE LIFT BY THE GLASS TOWER DOWN", goal: Goal::Below, coins: 300, pack: None },
    Chapter { name: "PEOPLE WITHOUT A SKY", who: SPROUT, told: &["YOU CAME DOWN! NOBODY COMES DOWN! IS IT TRUE THAT UP THERE THE LAMP GOES OUT EVERY NIGHT, BY ITSELF?", "THIS IS THE UNDERTOWN. HALF OF US GROW THINGS. HALF OF US COUNT THINGS. AND THAT IN THE MIDDLE IS THE FIRST TOP. SSSH.", "PLAY US! PLAY ALL OF US! NOBODY NEW HAS PLAYED US SINCE I WAS A SEED."], asleep: &[], todo: "BEAT 2 OF THE BLOOM IN THE UNDERTOWN", goal: Goal::Of(BLOOM, 2), coins: 400, pack: Some(1) },
    Chapter { name: "A FEW FLOORS MORE", who: MOSS, told: &["I SAT DOWN HERE BEFORE THE HOUSES. I REMEMBER WHEN IT TURNED.", "WHERE IT FELL IT BROKE THE FLOOR. THE WELL GOES DOWN FROM THERE. ON EACH FLOOR SOMEBODY STANDS AT A DISH, AND ON EACH FLOOR LIES SOMETHING TO PICK UP.", "GO DOWN FIVE. COME BACK AND TELL ME WHETHER IT IS STILL WARM."], asleep: &[], todo: "GO 5 FLOORS DOWN THE WELL", goal: Goal::Depth(5), coins: 500, pack: Some(2) },
    Chapter { name: "IT IS STILL WARM", who: MOSS, told: &["WARM? HM. THEN IT DOES NOT SLEEP. IT WAITS.", "THE TALL ONES ON THE OTHER SIDE COUNT ITS BREATHS. GO AND ASK WHAT THEY HAVE COUNTED TO. THEY WILL NOT TELL YOU UNLESS YOU WIN. THEY ARE LIKE THAT."], asleep: &[], todo: "BEAT 3 OF THE CHIME IN THE UNDERTOWN", goal: Goal::Of(CHIME, 3), coins: 600, pack: None },
    Chapter { name: "NINETEEN", who: PENDULA, told: &["BACK AND FORTH. BACK AND FORTH. IT BREATHES. WE COUNT.", "FOR AN AGE IT WAS ONE BREATH IN A HUNDRED TICKS. THEN, NINETEEN YEARS AGO, FIFTY. NOW IT IS NINETEEN. SOMETHING UP THERE TICKLES IT.", "THERE IS A DRILL. WE HEAR IT AT NIGHT. FIND OUT WHO PAYS FOR IT."], asleep: &[], todo: "BEAT MR LEDGER BEFORE THE GLASS TOWER", goal: Goal::Beat(LEDGER), coins: 800, pack: Some(2) },
    Chapter { name: "THE COLLECTOR", who: WHISPER, told: &["PSST. LEDGER TALKED. THE DRILL IS NOT FOR WATER.", "AND OVERWIND SENDS THE COLLECTOR ROUND TO THE CHAMPIONS. MONEY FIRST. THEN THE OTHER THING. THEY WANT THE PINS.", "THEY WAIT ON THE SOUTH GREEN WITH A CASE FULL OF OTHER PEOPLES PARTS. BEATING THAT ONE PAYS LIKE A MONTH OF RENT."], asleep: &[], todo: "BEAT THE COLLECTOR ON THE SOUTH GREEN", goal: Goal::Beat(COLLECTOR), coins: 900, pack: None },
    Chapter { name: "TWO THAT SING", who: CARILLON, told: &["EVERY PART HAS A NOTE. MOST TOPS ARE NOISE. FORGIVE ME. IT IS SO.", "BUT SOME TWO, IN ONE TOP, SOUND TOGETHER, AND THEN SOMETHING WAKES THAT NEITHER OF THEM HAD. LOOK IN YOUR BAG. IT TELLS YOU WHICH TWO MIGHT.", "THE FIRST TOP IS MADE OF NOTHING ELSE. LEARN TO HEAR IT."], asleep: &[], todo: "FIND A DUET: TWO PARTS THAT SING TOGETHER", goal: Goal::Duets(1), coins: 500, pack: Some(1) },
    Chapter { name: "THE CASE", who: NEDS, told: &["THE COLLECTOR LEFT THE CASE. I OPENED IT. DO NOT ASK HOW. IT IS WHAT I DO.", "OLD PARTS. NOT BOUGHT ONES. DUG UP ONES. THEY WERE GOING TO PUT THEM IN SOMETHING. MELT THREE YOU DO NOT NEED INTO ONE YOU DO, AND YOU WILL SEE HOW THEY DID IT."], asleep: &[], todo: "FORGE A PART OF THREE SPARE ONES AT THE WORKBENCH", goal: Goal::Forged(1), coins: 500, pack: Some(2) },
    Chapter { name: "HALF THE PINS", who: GRETA, told: &["TWO OF US SOLD. I WILL NOT SAY WHO. ALL RIGHT: EVERYBODY WAS ASKED, AND SOME OF THEM ASKED HOW MUCH.", "HOLD FOUR. WHOEVER HOLDS MOST OF THEM IS ASKED LAST."], asleep: &[], todo: "HOLD FOUR BADGES", goal: Goal::Badges(4), coins: 1000, pack: Some(2) },
    Chapter { name: "IT TURNS OVER", who: HOLLOW, told: &["DID YOU FEEL THAT? THE CUPS WALKED OFF MY TABLE.", "THEIR TOWER HAS FORTY FLOORS UP AND SIXTY DOWN. THEY HIT IT. JUST THE SHELL. WHAT CAME UP ON THE PLAZA IS ONLY WHAT IT DREAMS OF, AND IT IS THE SIZE OF A TRAM.", "NOBODY CAN HOLD IT ALONE. TAKE FRIENDS, OR WHOEVER IS THERE, AND PUT IT BACK TO SLEEP."], asleep: &[], todo: "BEAT THE BIG ONE ON THE PLAZA", goal: Goal::Giants(1), coins: 1000, pack: Some(2) },
    Chapter { name: "MOTHER BLOOM", who: MOTHER_BLOOM, told: &["YOU PUT ITS DREAM TO BED. THAT WAS KIND. IT WILL HAVE ANOTHER.", "WE DO NOT HAVE BADGES HERE. WE HAVE ROOTS. MINE HOLD THE NORTH SIDE OF IT. IF THE DRILL COMES THROUGH, ROOTS ARE ALL THERE IS.", "I WILL TELL THEM TO HOLD FOR YOU. IF YOU ARE WORTH HOLDING FOR."], asleep: &[], todo: "BEAT MOTHER BLOOM IN THE GROTTO", goal: Goal::Beat(MOTHER_BLOOM), coins: 1500, pack: Some(3) },
    Chapter { name: "THE TENTH FLOOR", who: HUMUS, told: &["THE DRILL COMES DOWN BESIDE THE WELL. I HAVE MEASURED IT WITH A CARROT.", "ON THE TENTH FLOOR STANDS A GUARDIAN. NOT OURS. NOT THEIRS. IT IS OLDER. PAST IT YOU WILL SEE HOW FAR THE DRILL HAS COME."], asleep: &[], todo: "BEAT THE GUARDIAN ON THE TENTH FLOOR OF THE WELL", goal: Goal::Depth(10), coins: 1500, pack: Some(2) },
    Chapter { name: "A MEETING", who: SYNERGY, told: &["HELLO! WE HAVE NOTICED YOU NOTICING US. LET US TAKE THIS UPSTAIRS. FIGURATIVELY. YOU ARE NOT ALLOWED UPSTAIRS.", "OVERWIND BELIEVES IN LIGHT FOR EVERYBODY. A TOP THAT NEVER STOPS, ON A SHAFT, IN A CELLAR. FREE LIGHT. FOR A SMALL FEE.", "WE WOULD LOVE TO HAVE YOU ON THE TEAM. SHALL WE PLAY FOR IT?"], asleep: &[], todo: "BEAT MS SYNERGY BEFORE THE GLASS TOWER", goal: Goal::Beat(SYNERGY), coins: 1200, pack: None },
    Chapter { name: "SOMETHING FOR THE TEAM", who: PIP, told: &["DID YOU JOIN THEM? DID YOU? YOU DID NOT! I KNEW IT.", "THE LAMPS IN OUR STREET WENT DIM LAST NIGHT. MUM SAYS THE TOWER DRINKS IT. LULLABY SAYS SPRINGS HOLD LIGHT. LOTS OF SPRINGS, LOTS OF LIGHT."], asleep: &[], todo: "HAVE 25 LOST SPRINGS", goal: Goal::Springs(25), coins: 1200, pack: Some(2) },
    Chapter { name: "OUR OWN LIGHT", who: MAMA_RATCHET, told: &["LOOK AT THAT. A STREET FULL OF SPRINGS, AND NOT A COIN PAID FOR IT.", "BUT THEY SHUT THE SOUTH PIPES. HALF OF MY PEOPLE EAT COLD. TAKE WHAT THE WARM CUP COOKS AND RUN. FOUR TIMES. DO NOT SPILL."], asleep: &[], todo: "BRING 4 PARCELS IN TIME", goal: Goal::Jobs(4), coins: 1200, pack: Some(1) },
    Chapter { name: "HEAD OF SPIN", who: INTERN, told: &["I WAS IN THE ROOM WHEN THEY SAID IT. THEY THINK I AM A LAMP.", "WHEN THE DRILL IS THROUGH, THEY PULL ALL SIX PINS AT ONCE AND PUT THE SHAFT ON WHILE IT WAKES. HEAD OF SPIN BUILT THE SHAFT. WITHOUT HEAD OF SPIN NOBODY KNOWS WHICH WAY IS UP."], asleep: &[], todo: "BEAT THE HEAD OF SPIN BEFORE THE GLASS TOWER", goal: Goal::Beat(HEAD_OF_SPIN), coins: 1800, pack: Some(2) },
    Chapter { name: "GRANDFATHER HOUR", who: GRANDFATHER, told: &["THREE THOUSAND AND NINE YEARS, TWO MONTHS, AN AFTERNOON. THAT IS HOW LONG IT SPUN. I HAVE COUNTED EVERY TURN IT EVER MADE. IT HAS ONE LEFT.", "ONE! AND THEY WANT TO SPEND IT ON A LIGHT BULB.", "WHAT IT IS FOR I WILL ONLY TELL SOMEBODY WHO CAN LAST AS LONG AS I DO."], asleep: &[], todo: "BEAT GRANDFATHER HOUR IN THE BELFRY", goal: Goal::Beat(GRANDFATHER), coins: 2500, pack: Some(3) },
    Chapter { name: "TWO OPTIONS", who: OPTIONS, told: &["ONE: YOU SELL US YOUR PINS. TWO: WE BUY THE DISHES YOU PLAY IN, THE CAFE YOU DRINK IN, AND THE TRAM YOU CAME WITH.", "THE TRAM IS OURS ALREADY. DID YOU NEVER WONDER WHY IT WAS THE LAST?"], asleep: &[], todo: "BEAT THE VP OF OPTIONS ON THE NORTH-EAST GREEN", goal: Goal::Beat(OPTIONS), coins: 2500, pack: Some(2) },
    Chapter { name: "ALL SIX", who: GRETA, told: &["SO THEY STOPPED THE TRAM. SO THAT NOBODY COMES, AND NOBODY SEES. HA! THEY FORGOT YOU WERE ON IT.", "IT WILL NOT STAY DOWN WITH THE PINS IN THREE DIFFERENT POCKETS. GET THE REST. THEY WILL NOT GIVE THEM TO YOU. THEY ARE CHAMPIONS, AND SO SHOULD YOU BE."], asleep: &[], todo: "HOLD ALL SIX BADGES", goal: Goal::Badges(6), coins: 3000, pack: Some(3) },
    Chapter { name: "THE FORTIETH FLOOR", who: WHISPER, told: &["THE DOOR OF THE GLASS TOWER OPENED BY ITSELF. SHE IS STANDING BEFORE IT. THE CHAIRWOMAN.", "NOBODY HAS SEEN HER PLAY. NOBODY WHO SAW IT LIKES TO SAY SO.", "SHE OFFERS YOU THE WHOLE TOWN FOR THE SIX. HAVE A GOOD ANSWER READY. A SPINNING ONE."], asleep: &[], todo: "BEAT THE CHAIRWOMAN BEFORE HER TOWER", goal: Goal::Beat(CHAIRWOMAN), coins: 5000, pack: Some(3) },
    Chapter { name: "WHO SOLD THE FIRST ONE", who: CHAIRWOMAN, told: &["WELL PLAYED. THE BOARD WILL WANT ME TO JUMP. I WILL TAKE THE STAIRS.", "YOU THINK WE CAME AND TOOK. NOBODY TAKES A TOWN. SOMEBODY OPENS THE DOOR. NINETEEN YEARS AGO SOMEBODY SOLD US THE FIRST DISH, AND SHOWED US WHERE TO DIG.", "ASK THE ONE WITH THE LONGEST CORD. AND BE QUICK. THE DRILL DOES NOT KNOW THAT WE LOST."], asleep: &[], todo: "BEAT THE CORDMASTER ON THE PLAZA", goal: Goal::Beat(LAST), coins: 6000, pack: Some(4) },
    Chapter { name: "THE QUIET", who: LAST, told: &["SHE TOLD YOU. I CAN SEE IT IN YOUR FACE.", "IT WAS ME. NINETEEN YEARS NOBODY HAS BEATEN ME. DO YOU KNOW HOW QUIET THAT IS? I WANTED SOMETHING TO WAKE UP. ANYTHING.", "THE DRILL RUNS BY ITSELF NOW, AT THE FOOT OF THE WELL. FIFTEEN FLOORS. I WOULD GO MYSELF, BUT I JUST FOUND OUT I CAN LOSE."], asleep: &[], todo: "GO 15 FLOORS DOWN AND STOP THE DRILL", goal: Goal::Depth(15), coins: 5000, pack: Some(3) },
    Chapter { name: "ONE TURN LEFT", who: GRANDFATHER, told: &["THE DRILL STANDS STILL. LISTEN. NO. LISTEN. THAT IS WHAT IT SOUNDS LIKE WHEN NOBODY WANTS ANYTHING FROM IT.", "I PROMISED TO TELL YOU WHAT THE LAST TURN IS FOR. IT IS FOR WHOEVER HOLDS THE PINS. IT ALWAYS WAS.", "PULL THEM, AND IT WAKES, AND PLAYS ONCE MORE. LEAVE THEM, AND IT SLEEPS, AND KEEPS ITS TURN FOR EVER. I CANNOT TELL YOU WHICH IS KINDER. I ONLY COUNT."], asleep: &[], todo: "DECIDE AT THE WELL WHAT IS TO BECOME OF THE FIRST TOP", goal: Goal::Choose, coins: 1000, pack: None },
    Chapter { name: "THE FIRST TOP", who: MOTHER_BLOOM, told: &["YOU PULLED THEM. ALL SIX. THE ROOTS LET GO BY THEMSELVES. LOOK HOW IT SHAKES THE MOSS OFF!", "IT DOES NOT WANT THE TOWN. IT DOES NOT WANT LIGHT. IT WANTS WHAT EVERY TOP WANTS. SOMEBODY ON THE OTHER SIDE OF THE DISH.", "GO ON. IT HAS WAITED THREE THOUSAND YEARS FOR YOU TO PULL THAT CORD."], asleep: &["YOU LEFT THEM IN. GOOD. THE ROOTS HOLD. LET IT SLEEP.", "BUT IT DREAMS OF YOU NOW. THE DREAM STANDS AT THE WELL WITH A CORD IN ITS HAND, AND IT IS NOT ANGRY. IT IS CURIOUS.", "GO AND SHOW IT WHAT BECAME OF THE THING IT STARTED. THEN IT WILL SLEEP WELL."], todo: "PLAY THE FIRST TOP, AT THE WELL", goal: Goal::First, coins: 10000, pack: Some(4) },
    Chapter { name: "THE TOWN PLAYS ON", who: COGSWORTH, told: &["THERE IS A TRAM AGAIN, DID YOU HEAR? THE FIRST ONE BROUGHT ELEVEN PEOPLE. ALL OF THEM HAVE A TOP. ALL OF THEM ASKED FOR YOU.", "IT SPUN FOR ONE WHOLE NIGHT, AND THE STREETS HUMMED, AND EVERY LAMP IN TOWN BURNED WITH NOBODY PAYING. THEN IT LAY DOWN BY ITSELF. SPROUT SAYS IT SMILED. TOPS DO NOT SMILE. BUT STILL.", "THE GLASS TOWER IS A LAUNDRY NOW. EVERYBODY LEARNED FROM LOSING TO YOU. GO ROUND ONCE MORE. YOU WILL SEE."], asleep: &["THERE IS A TRAM AGAIN, DID YOU HEAR? THE FIRST ONE BROUGHT ELEVEN PEOPLE. ALL OF THEM HAVE A TOP. ALL OF THEM ASKED FOR YOU.", "UNDER THE PLAZA SOMETHING SNORES. GRANDFATHER HOUR COUNTS: ONE BREATH IN A HUNDRED TICKS, AS IT SHOULD BE. AND ONE TURN LEFT, FOR SOMEBODY, SOME DAY.", "THE GLASS TOWER IS A LAUNDRY NOW. EVERYBODY LEARNED FROM LOSING TO YOU. GO ROUND ONCE MORE. YOU WILL SEE."], todo: "THE TOWN IS YOURS. FIND EVERY PART THERE IS", goal: Goal::Never, coins: 0, pack: None },
];

/// A favour: somebody asks for something small, and thanks for it.
pub struct Favour {
    pub who: u8,
    pub name: &'static str,
    pub asks: &'static str,
    pub thanks: &'static str,
    pub todo: &'static str,
    /// The rank from which they would ask such a thing.
    pub rank: usize,
    pub goal: Goal,
    pub coins: i64,
    pub pack: Option<usize>,
}

pub static FAVOURS: [Favour; 20] = [
    Favour { who: 1, name: "BEFORE THE LAMPS COME ON", asks: "CAN YOU DO TEN SMASHES? REAL ONES? I WILL COUNT. I CAN COUNT TO TEN.", thanks: "TEN! OR ELEVEN. I LOST COUNT AT EIGHT. HERE IS MY POCKET MONEY.", todo: "LAND 10 SMASHES", rank: 0, goal: Goal::Feat(Feat::Smashes, 10), coins: 90, pack: Some(0) },
    Favour { who: 2, name: "THE GOOD DRAIN", asks: "MY LUCKY DRAIN IS BLOCKED. ALL THE GOOD THINGS GO IN THE CANAL NOW. PULL SOMETHING OUT FOR ME?", thanks: "IS THAT A BOOT? IT IS A GOOD BOOT.", todo: "LAND 2 THINGS FROM THE CANAL", rank: 0, goal: Goal::Catches(2), coins: 120, pack: None },
    Favour { who: 4, name: "A SCRATCH WITH A NAME", asks: "I WANT A SCRATCH NAMED AFTER SOMEBODY WHO BURSTS THINGS. BURST TWO TOPS AND IT IS YOU.", thanks: "LOOK, HERE. NO, THE SMALL ONE. THAT ONE IS YOU.", todo: "BURST 2 TOPS", rank: 1, goal: Goal::Feat(Feat::Bursts, 2), coins: 200, pack: Some(0) },
    Favour { who: 6, name: "THE GROUND REMEMBERS", asks: "THE GROUND SAYS THERE ARE COURTS I HAVE NEVER STOOD ON. FIND THREE. TELL IT I SAID HELLO.", thanks: "IT SAYS HELLO BACK.", todo: "FIND 3 HIDDEN COURTS", rank: 1, goal: Goal::Courts(3), coins: 300, pack: Some(1) },
    Favour { who: 11, name: "NOT ME, THE TOP", asks: "EVERYBODY WATCHES ME. SHOW THEM SOMETHING ELSE: FIVE PERFECT RIPS.", thanks: "THEY LOOKED AT YOUR HANDS! NOBODY LOOKED AT ME! HOW LOVELY. HOW AWFUL.", todo: "PULL 5 PERFECT RIPS", rank: 1, goal: Goal::Feat(Feat::Perfects, 5), coins: 220, pack: Some(0) },
    Favour { who: 12, name: "TOO SLOW", asks: "I BRING PARCELS TWICE AS FAST AS ANYBODY. PROVE THAT YOU ARE ANYBODY. THREE OF THEM.", thanks: "NOT BAD FOR ANYBODY.", todo: "BRING 3 PARCELS IN TIME", rank: 1, goal: Goal::Jobs(3), coins: 300, pack: Some(0) },
    Favour { who: 19, name: "A FLIPPER", asks: "I LOST A FLIPPER. IT IS NOT A COSTUME, SO IT IS NOT FUNNY. IT WENT IN THE CANAL.", thanks: "THAT IS NOT IT. THAT IS SOMEBODY ELSES. OH WELL. IT FITS.", todo: "LAND 5 THINGS FROM THE CANAL", rank: 2, goal: Goal::Catches(5), coins: 350, pack: Some(1) },
    Favour { who: 22, name: "ONLY WHEN LOSING", asks: "TURN EIGHT DASHES BACK. AT THE LAST MOMENT. IT IS THE ONLY MOMENT WORTH HAVING.", thanks: "WASN'T THAT BEAUTIFUL? I ALMOST LOOKED.", todo: "PARRY 8 DASHES", rank: 2, goal: Goal::Feat(Feat::Parries, 8), coins: 380, pack: Some(1) },
    Favour { who: 26, name: "SINCE TUESDAY", asks: "I CANNOT SLEEP. THE SPRINGS IN MY BED ARE GONE. DID SOMEBODY SNEEZE? BRING ME TO FIFTEEN.", thanks: "FIFTEEN! NOW I CAN... Z. Z. OH! TOO MANY! THEY BOUNCE!", todo: "HAVE 15 LOST SPRINGS", rank: 2, goal: Goal::Springs(15), coins: 400, pack: Some(1) },
    Favour { who: 33, name: "ONE DISH. ONE", asks: "THEY WILL NOT LET ME NEAR A CUP SINCE THE FIRE. WIN TWO DIFFERENT ONES AND LET ME HOLD THEM. JUST HOLD THEM.", thanks: "IT IS ONLY A LITTLE BLACK. ON ONE SIDE.", todo: "WIN 2 DIFFERENT CUPS", rank: 2, goal: Goal::Trophies(2), coins: 500, pack: Some(2) },
    Favour { who: 38, name: "MADE AND UNMADE", asks: "ANYBODY CAN MELT. MAKE SOMETHING. THREE TIMES. THEN WE CAN TALK LIKE SMITHS.", thanks: "GOOD. NOW YOU KNOW WHY I NEVER WEAR WHITE.", todo: "FORGE 3 PARTS", rank: 3, goal: Goal::Forged(3), coins: 600, pack: Some(2) },
    Favour { who: 41, name: "ECHO, ECHO", asks: "FIND THREE DUETS? DUETS? DUETS?", thanks: "THANK YOU. THANK YOU. THANK YOU.", todo: "FIND 3 DUETS", rank: 3, goal: Goal::Duets(3), coins: 700, pack: Some(2) },
    Favour { who: 46, name: "FOR THE LAMP", asks: "SHOW ME ONE LEGENDARY PART. I WILL NOT TAKE IT. I ONLY WANT TO FLY AROUND IT.", thanks: "SO BRIGHT. SO BRIGHT. THUMP. SO BRIGHT.", todo: "HAVE A LEGENDARY PART", rank: 3, goal: Goal::Have(Rare::Legendary, 1), coins: 800, pack: Some(1) },
    Favour { who: LAST + 8, name: "BE GENTLE", asks: "MY EYES ARE NOT WHAT THEY WERE, DEAR. HIT FIVE TIMES IN A ROW, SO THAT I HEAR IT.", thanks: "TAK, TAK, TAK, TAK, TAK. LIKE THE OLD DAYS. HAVE A BISCUIT.", todo: "LAND 5 BLOWS IN A ROW", rank: 2, goal: Goal::Feat(Feat::Row, 5), coins: 500, pack: Some(1) },
    Favour { who: LAST + 9, name: "IT ALL COMES DOWN", asks: "PUSH SIX OF THEM OUT. OUT OF THE DISH, DOWN THE STREET, INTO THE DRAIN. TO ME.", thanks: "THEY ARRIVED.", todo: "PUSH 6 OUT OF THE DISH", rank: 3, goal: Goal::Feat(Feat::Outs, 6), coins: 600, pack: Some(1) },
    Favour { who: INTERN, name: "A REFERENCE", asks: "I WANT TO QUIT. BUT I NEED A REFERENCE FROM SOMEBODY IMPORTANT. BECOME IMPORTANT?", thanks: "DEAR SIR OR MADAM, THIS INTERN LEFT EVERYTHING UNLOCKED. SIGNED, SOMEBODY RESPECTED. PERFECT.", todo: "BECOME RESPECTED", rank: 2, goal: Goal::Rank(4), coins: 1000, pack: Some(2) },
    Favour { who: SPROUT, name: "A PIECE OF SKY", asks: "WHAT DOES THE SKY LOOK LIKE? BRING ME SOMETHING FROM IT! SPRINGS HANG IN IT, DON'T THEY? FORTY WOULD BE A LOT OF SKY.", thanks: "IT IS BLUE? NO? IT IS ORANGE? UP THERE IT IS ORANGE?", todo: "HAVE 40 LOST SPRINGS", rank: 2, goal: Goal::Springs(40), coins: 1500, pack: Some(3) },
    Favour { who: SPROUT + 3, name: "NOT A HAT", asks: "BEHIND THE DOOR ON THE TWENTIETH FLOOR IS THE OTHER HALF OF MY HAT. WHICH IS NOT A HAT.", thanks: "IT IS A CHAIR. IT WAS A CHAIR ALL ALONG.", todo: "GO 20 FLOORS DOWN THE WELL", rank: 3, goal: Goal::Depth(20), coins: 2500, pack: Some(3) },
    Favour { who: SPROUT + 11, name: "HALF PAST", asks: "I USED TO BE HALF PAST. THEN I LOST A QUARTER ON A BET. WIN TEN TIMES AND I BELIEVE IN MYSELF AGAIN.", thanks: "TWENTY PAST! IT IS A START.", todo: "WIN 10 BATTLES", rank: 2, goal: Goal::Wins(10), coins: 900, pack: Some(2) },
    Favour { who: UNWINDER, name: "THREE. TWO. ONE", asks: "PUT THE BIG ONE TO SLEEP THREE TIMES. EACH TIME IT HAS A LITTLE LESS TO UNWIND. IT IS VERY SOOTHING.", thanks: "THREE. TWO. ONE. AAH.", todo: "BEAT THE BIG ONE 3 TIMES", rank: 4, goal: Goal::Giants(3), coins: 2500, pack: Some(3) },
];

pub fn now(p: &Profile) -> usize {
    (p.get("chapter").max(0) as usize).min(CHAPTERS.len() - 1)
}
/// How far its goal is: done, of how many.
pub fn along(p: &Profile) -> (i64, i64) {
    CHAPTERS[now(p)].goal.along(p, p.get("mark"))
}
/// Where to go for it.
pub fn place(p: &Profile, from: Vec2) -> Option<Vec2> {
    CHAPTERS[now(p)].goal.place(p, from)
}

/// What one follows just now: the story, or a favour one chose to do first.
pub struct Trail {
    pub title: &'static str,
    pub todo: &'static str,
    pub have: i64,
    pub need: i64,
    pub at: Option<Vec2>,
}

/// The favour that is followed instead of the story, as long as it is not thanked for.
pub fn followed(p: &Profile) -> Option<usize> {
    let n = usize::try_from(p.get("follow") - 1).ok().filter(|n| *n < FAVOURS.len())?;
    matches!(stands(p, n), Some(Stands::Promised(..) | Stands::Kept)).then_some(n)
}

/// Follows this favour, or the story again.
pub fn follow(p: &mut Profile, favour: Option<usize>) {
    p.set("follow", favour.map_or(0, |n| n as i64 + 1));
}

pub fn trail(p: &Profile, from: Vec2) -> Trail {
    match followed(p).map(|n| (&FAVOURS[n], stands(p, n))) {
        Some((f, Some(Stands::Promised(have, need)))) => Trail { title: f.name, todo: f.todo, have, need, at: f.goal.place(p, from) },
        Some((f, _)) => Trail { title: f.name, todo: "DONE. GO AND TELL THEM", have: 0, need: 0, at: Some(city::home(f.who)) },
        None => {
            let (c, (have, need)) = (&CHAPTERS[now(p)], along(p));
            Trail { title: c.name, todo: c.todo, have: have.clamp(0, need.max(0)), need, at: place(p, from) }
        }
    }
}

/// Turns the page if the goal is reached: whether there is something new to be told.
pub fn turn(p: &mut Profile) -> bool {
    if !purse::begun(p) {
        return false;
    }
    let n = now(p);
    if p.get("chapter_told") == 0 {
        return true;
    }
    let (have, need) = along(p);
    if have < need {
        return false;
    }
    let c = &CHAPTERS[n];
    purse::earn(p, c.coins);
    if let Some(k) = c.pack {
        p.set(&format!("pack{k}"), purse::free_packs(p, k) + 1);
    }
    p.set("chapter", n as i64 + 1);
    p.set("chapter_told", 0);
    let mark = CHAPTERS[now(p)].goal.mark(p);
    p.set("mark", mark);
    true
}

/// What the last chapter paid, in words.
pub fn paid(p: &Profile) -> Option<String> {
    let c = &CHAPTERS[now(p).checked_sub(1)?];
    Some(format!("{} COINS{}", c.coins, c.pack.map_or(String::new(), |k| format!(" AND A {}", PACKS[k].name))))
}

// ---- Favours ------------------------------------------------------------------------------------------

/// How somebody's favour stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// They would like to ask.
    Open,
    /// Promised: done, of how many.
    Promised(i64, i64),
    /// Done, and they do not know it yet.
    Kept,
    Thanked,
}
/// Whoever has something to ask: which favour it is and how it stands.
pub fn favour_of(p: &Profile, who: u8) -> Option<(usize, Stands)> {
    let n = FAVOURS.iter().position(|f| f.who == who)?;
    stands(p, n).map(|s| (n, s))
}
pub fn stands(p: &Profile, n: usize) -> Option<Stands> {
    let f = &FAVOURS[n];
    match p.get(&format!("favour{n}")) {
        0 => (purse::rank(p) >= f.rank).then_some(Stands::Open),
        1 => {
            let (have, need) = f.goal.along(p, p.get(&format!("favour_mark{n}")));
            Some(if have >= need { Stands::Kept } else { Stands::Promised(have.max(0), need) })
        }
        _ => Some(Stands::Thanked),
    }
}
pub fn promise(p: &mut Profile, n: usize) {
    if stands(p, n) == Some(Stands::Open) {
        p.set(&format!("favour{n}"), 1);
        p.set(&format!("favour_mark{n}"), FAVOURS[n].goal.mark(p));
    }
}
/// They hear of it: coins, a pack and a better name.
pub fn thank(p: &mut Profile, n: usize) -> bool {
    let ok = stands(p, n) == Some(Stands::Kept);
    if ok {
        let f = &FAVOURS[n];
        p.set(&format!("favour{n}"), 2);
        purse::earn(p, f.coins);
        p.set("rep", purse::rep(p) + 12);
        if let Some(k) = f.pack {
            p.set(&format!("pack{k}"), purse::free_packs(p, k) + 1);
        }
    }
    ok
}
pub fn thanked(p: &Profile) -> usize {
    (0..FAVOURS.len()).filter(|n| stands(p, *n) == Some(Stands::Thanked)).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folk::{Side, person, side};

    /// Does whatever is asked.
    fn fulfil(p: &mut Profile, goal: Goal) {
        let mut add = |key: &str, n: i64| p.set(key, p.get(key) + n);
        match goal {
            Goal::Wins(k) => add("wins", k),
            Goal::Cups(k) => add("cups", k),
            Goal::Rank(k) => p.set("rep", purse::rep(p).max(purse::RANKS[k].1)),
            Goal::Beat(k) => p.set(&format!("beat{k}"), 1),
            Goal::Courts(k) => (0..k).for_each(|k| p.set(&format!("court{k}"), 1)),
            Goal::AlleyWins(k) => add("alleys", k),
            Goal::Badges(k) => (0..k).for_each(|d| p.set(&format!("beat{}", folk::chief(d)), 1)),
            Goal::Giants(k) => add("giants", k),
            Goal::Springs(k) => p.set("springs", k),
            Goal::Jobs(k) => add("jobs", k),
            Goal::Catches(k) => add("catches", k),
            Goal::Stamps(k) => add("stamped", k),
            Goal::Forged(k) => add("forged", k),
            Goal::Duets(k) => (0..k).for_each(|k| p.set(&format!("duet{k}"), 1)),
            Goal::Trophies(k) => (0..k).for_each(|k| p.set(&format!("trophy{k}"), 1)),
            Goal::Depth(k) => p.set("deep_best", k),
            Goal::Below => p.set("below", 1),
            Goal::Of(d, k) => (0..k as usize).for_each(|k| p.set(&format!("beat{}", folk::one_of(d, k)), 1)),
            Goal::Have(rare, k) => crate::parts::all().filter(|id| id.part().rare == rare).take(k as usize).collect::<Vec<_>>().into_iter().for_each(|id| { purse::gain(p, id); }),
            Goal::Feat(Feat::Row, k) => p.set(Feat::Row.key(), k),
            Goal::Feat(f, k) => add(f.key(), k),
            Goal::Choose => choose(p, Fate::Wakes),
            Goal::First => p.set("first", 1),
            Goal::Never => {}
        }
    }

    #[test]
    fn it_can_be_told_to_its_end() {
        let named = |n: u8| person(n).name;
        assert_eq!([KLINE, COLLECTOR, CHAIRWOMAN, WHISPER, MAMA_RATCHET, NEDS].map(named), ["SURVEYOR KLINE", "THE COLLECTOR", "THE CHAIRWOMAN", "WHISPER", "MAMA RATCHET", "NO-NAME NED"]);
        assert_eq!([INTERN, LEDGER, SYNERGY, HEAD_OF_SPIN, OPTIONS].map(named), ["INTERN 44", "MR LEDGER", "MS SYNERGY", "HEAD OF SPIN", "VP OF OPTIONS"]);
        assert_eq!([MOSS, HUMUS, MOTHER_BLOOM, PENDULA, CARILLON, UNWINDER, GRANDFATHER, HOLLOW, 40].map(named), ["OLD MOSS", "DOCTOR HUMUS", "MOTHER BLOOM", "PENDULA", "SISTER CARILLON", "THE UNWINDER", "GRANDFATHER HOUR", "HOLLOW", "HUSH-HUSH"]);
        assert!(side(KLINE) == Side::Corpo && side(WHISPER) == Side::Alley);
        assert_eq!(CHAPTERS[LIFT_OPENS].goal, Goal::Below);
        // (They stand where their chapter says they do.)
        assert_eq!([KLINE, COLLECTOR, OPTIONS].map(city::site_of), [7, 8, 9]);
        let mut p = Profile::default();
        assert!(!turn(&mut p), "not before there is a top");
        purse::begin(&mut p, 0);
        for n in 0..CHAPTERS.len() {
            assert!(turn(&mut p));
            assert_eq!(now(&p), n);
            assert!(n < LIFT_OPENS || lift_moves(&p));
            p.set("chapter_told", 1);
            assert!(!turn(&mut p), "{} is over before it began", CHAPTERS[n].name);
            assert!(!CHAPTERS[n].told(&p).is_empty());
            let _ = place(&p, Vec2::ZERO);
            fulfil(&mut p, CHAPTERS[n].goal);
        }
        assert_eq!(now(&p), CHAPTERS.len() - 1);
        assert!(ACTS.iter().all(|a| a.1 < CHAPTERS.len()));
    }

    #[test]
    fn a_promise_is_kept_and_thanked() {
        let mut p = Profile::default();
        purse::begin(&mut p, 0);
        p.set("rep", 100);
        p.set("wins", 7);
        p.set("rep", 1000);
        for (n, f) in FAVOURS.iter().enumerate() {
            assert_eq!(favour_of(&p, f.who).map(|x| x.0), Some(n), "{} asks for one thing", person(f.who).name);
            promise(&mut p, n);
            let before = purse::coins(&p);
            fulfil(&mut p, f.goal);
            assert_eq!(stands(&p, n), Some(Stands::Kept), "{}", f.name);
            assert!(thank(&mut p, n) && !thank(&mut p, n) && purse::coins(&p) == before + f.coins);
        }
        assert_eq!(thanked(&p), FAVOURS.len());
    }
}
