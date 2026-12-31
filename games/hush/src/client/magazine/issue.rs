//! Everything the guide has in it, chapter by chapter: the tables the game is played by, and
//! what [`crate::data::guide`] has to say about them.

use super::press::{Blows, Face, Ink, Item, Plate, Press, Shows, Sign, Size, said};
use crate::{
    data::{
        arms::{Element, Weapon},
        boons::BOONS,
        charms::CHARMS,
        deeds::DEEDS,
        depths::MENACES,
        doors::DOORS,
        events::{Cost, EVENTS, Gift},
        foes::{Kind, Move, Omen},
        gear::{Held, NAMED, STUFF, Slot, TRAITS, Thing, Use, What},
        guide::{self, Said},
        help::{HELP, How},
        leaves::BOOKS,
        lords::entrance,
        magic::Spell,
        people::{CALLINGS, PEOPLES},
        perks::Perks,
        quests::{Goal, Pay, Quest},
        regions::{self, REGIONS},
        riddles::RIDDLES,
        skills::{Branch, SKILLS},
        story,
        suits::{Burden, PLACES, Suit},
        told,
        vows::{GOALS, NIGHTS, Prize},
        words::WORDS,
    },
    sim::{hero, menu::{Icon, icon_of}, save::FAVOURS, wardrobe::DYES},
};

/// Those whose names are for the sealed pages.
pub const SEALED: [Kind; 6] = [Kind::Miremaw, Kind::StrawKing, Kind::FifthDelver, Kind::OtherHesk, Kind::Mae, Kind::FirstSleeper];
const SEALED_WHERE: [&str; 6] = ["FLOOR 5, BEHIND A WALL", "UNDER THE BARN", "FLOOR 18, BEHIND A WALL", "FLOOR 18", "FLOOR 24", "FLOOR 27"];
/// The errands that are the story itself.
const TOLD_LATER: [Quest; 2] = [Quest::Stair, Quest::Four];
/// Those that walk where they like, and keep nothing.
const WALKING_LORDS: [Kind; 2] = [Kind::TenthBell, Kind::Collector];
/// How well a thing is kept, worst to best, and what is said of it.
const STATES: [Said; 5] = [
    ("Wretched", "Rusted, muddy, torn. It is something."), ("Worn", "Used, and looked after now and then."), ("Fine", "As it was made to be. No rust."),
    ("Dread", "Something has got into it. It is not dirt that glows."), ("Named", "There is one. It is gilt, and it has a story."),
];
/// How well a suit is made that is only there to be looked at.
const SHOWN: usize = 3;

/// All of it, on pages of this size. `buttons` puts in what the buttons in hand are called.
pub fn print(size: Size, buttons: &dyn Fn(&str) -> String) -> Press {
    let mut p = Press::new(size);
    p.face(Face::Cover);
    contents(&mut p);
    first_night(&mut p, buttons);
    further_down(&mut p);
    people(&mut p);
    builds(&mut p);
    skills(&mut p);
    arms(&mut p);
    suits(&mut p);
    named(&mut p);
    said_out_loud(&mut p);
    way_down(&mut p);
    walks(&mut p);
    doors(&mut p);
    vigil(&mut p);
    asks(&mut p);
    town(&mut p);
    together(&mut p);
    well(&mut p);
    // Before what is sealed: nobody who looks for a word should have the end of it beside them.
    index(&mut p);
    sealed(&mut p);
    p.finish();
    p
}

/// What the contents have: a chapter's name, what it is found by, and what is in it.
const CONTENTS: [(&str, &str, &str); 19] = [
    ("First night", "start", "The marks, your hands, and not dying"),
    ("Further down", "deeper", "How it gets worse, and what to do"),
    ("Who you are", "people", "Peoples, callings, and their arts"),
    ("Twelve ways", "builds", "One build for every calling"),
    ("The seven branches", "skills", "Every skill, as it grows"),
    ("In the hand", "arms", "Every weapon, and the other hand"),
    ("Dress for the dark", "suits", "Every suit, and what it does whole"),
    ("Things with names", "named", "What there is only one of"),
    ("Said out loud", "spells", "Spells, charms and gifts"),
    ("The way down", "down", "Every place, foe and guardian"),
    ("What walks", "strangers", "Wanderers, and strange nights"),
    ("Three doors", "doors", "Doors, streaks and wagers"),
    ("The endless vigil", "vigil", "Nights, camps, goals, rewards"),
    ("Somebody asks", "choices", "Every meeting, and what it costs"),
    ("Lowmarch", "town", "People, prices and errands"),
    ("Together", "friends", "Two to four of you"),
    ("Said at the well", "tips", "Advice from those who came back"),
    ("Finding things", "index", "Everything, by its name"),
    ("The sealed pages", "sealed", "Secrets, answers, endings"),
];

fn contents(p: &mut Press) {
    p.chapter("What is in it", false);
    let head = p.item().large("What is in it", 3).found("contents".into(), "");
    p.put(head);
    for (name, id, what) in CONTENTS {
        let item = p.item().lead(name, id, Ink::Blood).dim(what).leads(id.into());
        p.put(item);
    }
    let how = p.item().plain("Everything up to the red page is safe to read before you play. After it nothing is.");
    p.put(how);
}

/// The top of a chapter.
fn opening(p: &mut Press, name: &str, lead: &str, id: &str) {
    let item = p.item().large(name, 3).gap(2).plain(lead).gap(2).found(id.into(), "");
    p.put(item);
}
fn heading(p: &mut Press, name: &str) {
    let item = p.item().large(name, 2);
    p.put(item);
}
fn pairs(p: &mut Press, all: &[Said]) {
    for (name, what) in all {
        let item = p.item().name(name).plain(what);
        p.put(item);
    }
}
fn does(mut item: Item, perks: Perks) -> Item {
    for (perk, amount) in perks {
        item = item.plain(&perk.text(*amount));
    }
    item
}
/// One after another in a line, but for what is nothing yet.
fn listed(perks: &[(crate::data::perks::Perk, i32)]) -> String {
    let all: Vec<String> = perks.iter().filter(|(_, n)| *n != 0).map(|(perk, n)| perk.text(*n)).collect();
    if all.is_empty() { "NOTHING YET".into() } else { all.join(", ") }
}
fn kind(k: Kind) -> String {
    format!("foe:{k:?}")
}
fn suit(s: Suit) -> String {
    format!("suit:{s:?}")
}
fn branch(b: Branch) -> String {
    format!("branch:{b:?}")
}
fn arm(w: Weapon) -> String {
    format!("arm:{w:?}")
}

fn first_night(p: &mut Press, buttons: &dyn Fn(&str) -> String) {
    p.chapter("First night", false);
    opening(p, "First night", "It is a game about timing, light and breath, in that order. Here is all of it that you need before you go down.", "start");
    pairs(p, &guide::START);
    p.section(None, 1);
    let head = p.item().large("Reading the marks", 2).plain("Every blow in the game is told by a mark over the head of whatever is about to deal it. It closes as the blow comes. When it shuts, it lands.");
    p.put(head);
    for (omen, name, what) in guide::MARKS {
        let item = p.item().sign(Sign::Mark(omen)).name(name).plain(what);
        p.put(item);
    }
    let two = vec![vec![(Omen::Ring, 0.75), (Omen::Ring, 0.75)], vec![(Omen::Triangle, 1.1)]];
    let score = p.item().rule().name("Reading a score").plain("In these pages what a foe does is written like music. Each upright line begins one move. The marks follow in order, and the number under each is the seconds you wait for it.").gap(3).score(two).plain("So: block, block, breathe, get out of the way.");
    p.put(score);
    let secs = |n: f32| format!("{n:.2} S");
    let mut times = p.item().rule().name("How long you have");
    for (what, n) in [("A dodge lasts", hero::DODGE), ("Nothing touches you for the first", hero::SAFE), ("A clean dodge: begin it within", hero::CLEAN), ("A perfect block: raise it within", hero::PERFECT), ("The answer after either stays ready", hero::ANSWER)] {
        times = times.ends(what, &secs(n), Ink::Plain, Ink::Blood);
    }
    let times = times.dim("Too quick? Settings, the fight, time to answer. It changes nothing else, and nobody is told.");
    p.put(times);
    p.section(None, 1);
    heading(p, "Finding your way");
    pairs(p, &guide::WAYS);
    p.section(None, 1);
    heading(p, "The rest of it, plainly");
    for topic in &HELP {
        let mut item = p.item().name(topic.name);
        for (line, how) in topic.lines {
            item = item.say(&buttons(line), 1, match how { How::Good => Ink::Moss, How::Bad => Ink::Rust, How::Dim => Ink::Dim, How::Plain | How::Do => Ink::Plain });
        }
        p.put(item);
    }
}

fn percent(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}

fn further_down(p: &mut Press) {
    p.chapter("Further down", true);
    opening(p, "It gets worse", "Everything has more life and more bite on every floor. That is only arithmetic. Every three floors it also learns something, and that is what kills people.", "deeper");
    for m in &MENACES {
        let again = if m.once_more > 0.0 { format!("A SECOND BLOW {} OF THE TIME", percent(m.once_more)) } else { "NEVER A SECOND BLOW".into() };
        let item = p.item().name(&format!("From floor {}", m.from)).plain(if m.warning.is_empty() { "One at a time, and polite about it." } else { m.warning })
            .dim(&format!("{} AT ONCE. {again}. OPEN FOR {} AS LONG. MARKS TAKE {} OF THE TIME.", m.at_once, percent(m.open), percent(m.wind)));
        p.put(item);
    }
    p.section(None, 1);
    let head = p.item().large("Nearer and nearer", 2).plain("Each place has somebody who keeps it. This is how one gets to them.");
    p.put(head);
    pairs(p, &guide::NEARER);
    p.section(Some(Plate::Figure(Shows::Entrance(Kind::Choirless))), 1);
    let head = p.item().large("Before the whole room", 2).plain("What a guardian does when it wants everybody to see. What lights up on the floor is about to be struck. A shield stops none of it.");
    p.put(head);
    for (feat, name, seen, answer) in guide::FEATS {
        // By one of those whom everybody meets.
        let by = [Kind::Choirless, Kind::Ferrywife, Kind::Hourwarden, Kind::LanternStag, Kind::Bellfounder].into_iter().find(|k| entrance(*k).is_some_and(|e| e.feats[0] == feat));
        let item = p.item().sign(Sign::Feat(feat)).name(name).plain(seen).say(answer, 1, Ink::Moss).shows(Shows::Feat(by.unwrap_or(Kind::Choirless), feat));
        p.put(item);
    }
}

fn people(p: &mut Press) {
    p.chapter("Who you are", false);
    opening(p, "Who you are", "A people is a small kindness that lasts. A calling is how you mean to fight, and one great thing you can do.", "people");
    p.columns(2);
    for one in &PEOPLES {
        let item = does(p.item().name(one.name).dim(one.about), one.perks).found(format!("people:{}", one.name), one.name);
        p.put(item);
    }
    p.section(Some(Plate::Figure(Shows::Calling(0))), 1);
    let head = p.item().large("The callings", 2).plain("The bar marked ART fills as you fight, by clean dodges and perfect blocks the fastest. Nothing can touch you while you draw it.");
    p.put(head);
    for (i, c) in CALLINGS.iter().enumerate() {
        let works: Vec<String> = c.art.works.iter().map(told::work).collect();
        let item = does(p.item().large(c.name, 2).plain(c.about), c.perks)
            .say(&format!("{}: {}.", c.art.name, works.join(". ")), 1, Ink::Rust)
            .dim(&format!("Begins with {} and {}, {}, and {}. Grows along {}.", c.arms[0].facts().name, c.arms[1].facts().name, thing(c.off), c.spells.iter().map(|s| s.facts().name).collect::<Vec<_>>().join(" and "), c.branch.name()))
            .found(format!("calling:{}", c.name), c.name).shows(Shows::Calling(i)).leads(format!("build:{}", c.name));
        p.put(item);
    }
}

/// What a thing is called when nothing else is known of it.
fn thing(w: What) -> String {
    match w {
        What::Arm(w) => w.facts().name.into(),
        What::Worn(s) => format!("A {}", s.name()),
        What::Held(h) => h.name().into(),
        What::Charm(_) => "A CHARM".into(),
        What::Piece(suit, slot) => format!("{}, {}", suit.facts().name, slot.name()),
    }
}

fn builds(p: &mut Press) {
    p.chapter("Twelve ways", false);
    p.section(Some(Plate::Figure(Shows::Build(0))), 1);
    opening(p, "Twelve ways", "One for each calling. They are places to begin, not laws. The best build is the one whose mistakes you can live with.", "builds");
    for (i, b) in guide::BUILDS.iter().enumerate() {
        let hands = b.other.map_or_else(|| format!("{}, IN BOTH HANDS", b.hand.facts().name), |o| format!("{} AND {}", b.hand.facts().name, thing(o)));
        let item = p.item().large(b.name, 2).say(b.calling, 1, Ink::Rust).dim(&format!("{hands}. ALL SEVEN OF {}.", b.suit.facts().name)).say(&b.skills.join(", "), 1, Ink::Moss).plain(b.play).dim(b.care)
            .found(format!("build:{}", b.calling), "").shows(Shows::Build(i)).leads(suit(b.suit));
        p.put(item);
    }
}

fn skills(p: &mut Press) {
    p.chapter("The seven branches", true);
    for (i, b) in Branch::ALL.into_iter().enumerate() {
        p.section(Some(Plate::Tree(b)), 1);
        if i == 0 {
            opening(p, "Seven branches", "Not one of these is a number. Each is a new thing to do. One comes with your calling, and every level is a point for another. The two at the tip shut each other out.", "skills");
        }
        for (n, s) in SKILLS.iter().filter(|s| s.branch == b).enumerate() {
            let mut item = does(p.item().name(s.name), s.perks).found(format!("skill:{}", s.name), s.name);
            if n == 0 {
                item.id = Some(branch(b));
                p.listed.push((said(b.name()), branch(b)));
            }
            item.live = true;
            p.put(item);
        }
    }
}

fn arms(p: &mut Press) {
    p.chapter("In the hand", false);
    p.section(Some(Plate::Figure(Shows::Arm(Weapon::Sword))), 1);
    opening(p, "In the hand", "Two hands, two sets. Each weapon has a string with a last blow of its own, and a heavy blow that does something else. The string: > and < across, ^ a thrust, V from above, / from below, O all the way round, _ into the ground, * let fly.", "arms");
    for w in Weapon::ALL {
        let f = w.facts();
        // As the pack reckons it: a whole string, over the time a string takes.
        let harm: f32 = f.string.iter().map(|b| b.harm).sum::<f32>() * f.harm;
        let secs: f32 = f.string.iter().map(|b| f.wind * b.wind + f.rest * b.rest * 0.55).sum();
        let string: Vec<&str> = f.string.iter().map(|b| guide::arrow(b.path)).collect();
        let last = f.string.last().map_or("", |b| told::special(b.special));
        let heavy = told::special(f.heavy.special);
        let item = p.item().sign(Sign::Icon(Icon::Arm(w))).ends(f.name, &string.join(" "), Ink::Blood, Ink::Rust).plain(f.about)
            .dim(&format!("{:.0} HARM A SECOND, {:.0} BREATH A BLOW, {:.1} M, {}.", harm / secs, f.breath, f.reach, if f.two_hands { "BOTH HANDS" } else { "ONE HAND" }))
            .say(&format!("{}HEAVY: {}.", if last.is_empty() { String::new() } else { format!("THE LAST {last}. ") }, if heavy.is_empty() { "HITS HARD" } else { heavy }), 1, Ink::Moss)
            .found(arm(w), f.name).shows(Shows::Arm(w));
        p.put(item);
    }
    p.section(None, 1);
    heading(p, "The other hand");
    for h in Held::ALL {
        let best = STUFF.len() as i32 - 1;
        let item = p.item().sign(Sign::Icon(Icon::Held(h))).name(h.name()).plain(h.about()).dim(&format!("AT ITS BEST: {}.", listed(&h.worth(best)))).found(format!("held:{h:?}"), h.name());
        p.put(item);
    }
    let stuff = p.item().rule().name("What it is made of").plain(&format!("The word before a thing's name says how deep it comes from. Worst to best: {}.", STUFF.join(", ")));
    p.put(stuff);
    p.section(None, 1);
    let head = p.item().large("What is written on things", 2);
    p.put(head);
    p.columns(2);
    for t in &TRAITS {
        let item = does(p.item().ends(t.name, match (t.on_arms, t.on_worn) { (true, true) => "BOTH", (true, false) => "ARMS", _ => "ARMOUR" }, Ink::Blood, Ink::Dim), t.perks);
        p.put(item);
    }
}

/// The name of the place that stands so many places down.
fn place(tier: u8) -> &'static str {
    REGIONS.get(usize::from(tier).saturating_sub(1)).map_or("DEEP", |r| r.name)
}

fn suits(p: &mut Press) {
    p.chapter("Dress for the dark", false);
    p.section(Some(Plate::Figure(Shows::Suit(Suit::Gravewarden, 0))), 1);
    opening(p, "Dress for the dark", "Nine places to put armour. Two, four and seven pieces of the same suit do something together, so wear one whole, or parts of two or three. How well a thing is kept changes what it is worth, and how it looks.", "suits");
    for (made, (name, what)) in STATES.into_iter().enumerate() {
        let item = p.item().name(name).plain(what).shows(Shows::Suit(Suit::Gravewarden, made));
        p.put(item);
    }
    p.section(None, 1);
    let mut weight = p.item().large("Weight", 2).plain("Every piece is light, middling or heavy. Added up over all nine places, they make you one of three things.").gap(3);
    for b in Burden::ALL {
        weight = does(weight.name(b.name()), b.perks());
    }
    p.put(weight);
    let mut each = p.item().rule().large("What each place does", 2).dim("At the top of the stair, and at the bottom of it.");
    for s in Slot::ALL.into_iter().filter(|s| *s != Slot::Shield) {
        each = each.name(s.name()).plain(&format!("{}. THEN {}.", listed(&s.worth(0)), listed(&s.worth(STUFF.len() as i32 - 1))));
    }
    p.put(each);
    let dyes: Vec<&str> = DYES.iter().skip(1).take(usize::from(crate::data::vows::FIRST_DYE) - 1).map(|d| d.0).collect();
    let rack = p.item().rule().name("The rack and the dyes").plain(&format!("The rack keeps whole outfits and changes all nine pieces at once. It dyes cloth: {}. More are won on the vigil. And any piece you have owned can lend its look to another, so nobody has to go down in a sack because the sack is better.", dyes.join(", ")));
    p.put(rack);
    p.section(Some(Plate::Figure(Shows::Suit(Suit::Watch, SHOWN))), 1);
    for s in Suit::ALL {
        let f = s.facts();
        let until = if usize::from(f.until) <= regions::COUNT { format!(", GONE AFTER THE {}", place(f.until)) } else { String::new() };
        let mut item = p.item().large(f.name, 2).plain(f.about).dim(&format!("{}. FROM THE {}{until}.", f.weight.name(), place(f.from)));
        for t in f.together {
            let all: Vec<String> = t.perks.iter().map(|(perk, n)| perk.text(*n)).collect();
            item = item.say(&format!("{} PIECES: {}.", t.pieces, all.join(". ")), 1, if t.pieces >= 7 { Ink::Rust } else { Ink::Moss });
        }
        let pieces: Vec<&str> = PLACES.iter().zip(f.pieces).map(|(_, name)| name).collect();
        let item = item.dim(&format!("{}.", pieces.join(", "))).found(suit(s), f.name).shows(Shows::Suit(s, SHOWN));
        p.put(item);
    }
}

fn quest_paying(pays: Pay) -> Option<&'static str> {
    Quest::ALL.iter().find(|q| q.facts().pay.contains(&pays)).map(|q| q.facts().name)
}

fn named(p: &mut Press) {
    p.chapter("Things with names", false);
    opening(p, "Things with names", "There is one of each. Most lie somewhere below, and the dark decides which. Some are given for errands, some only for deeds, and some only on the endless vigil.", "named");
    for (i, n) in NAMED.iter().enumerate() {
        let picture = icon_of(&Thing { id: 0, what: n.what, tier: 0, plus: 0, traits: Vec::new(), named: None, fresh: false, kept: false });
        let what = match n.what {
            What::Piece(suit, _) => suit.facts().name.into(),
            w => thing(w),
        };
        let mut item = does(p.item().sign(Sign::Icon(picture)).ends(n.name, what.strip_prefix("A ").unwrap_or(&what), Ink::Blood, Ink::Dim), n.perks).dim(n.tale);
        if let Some(quest) = quest_paying(Pay::Named(i as u8)) {
            item = item.say(&format!("From the errand {quest}."), 1, Ink::Moss);
        } else if let Some(deed) = DEEDS.iter().find(|d| usize::from(d.gives) == i) {
            item = item.say(deed.hint, 1, Ink::Rust);
        } else if let Some(goal) = GOALS.iter().find(|g| g.gives == Prize::Thing(i as u8)) {
            item = item.say(&format!("On the vigil: {}", goal.text()), 1, Ink::Rust);
        }
        p.put(item.found(format!("named:{i}"), n.name));
    }
}

fn said_out_loud(p: &mut Press) {
    p.chapter("Said out loud", true);
    opening(p, "Said out loud", "Spells are for the moment you do not have breath left. They cost spirit, and striking brings it back.", "spells");
    for s in Spell::all() {
        let f = s.facts();
        let touch = if f.element == Element::None { String::new() } else { format!(", {}", f.element.name()) };
        let item = p.item().sign(Sign::Icon(Icon::Spell(s))).ends(f.name, &format!("{:.0} SPIRIT", f.cost), Ink::Blood, Ink::Dim).plain(&format!("{}{touch}", told::work(&f.work))).dim(f.about).found(format!("spell:{}", f.name), f.name);
        p.put(item);
    }
    p.section(None, 1);
    let head = p.item().large("Charms", 2).plain("A charm changes the rules rather than the numbers. Wear the ones that make your worst habit into a plan.");
    p.put(head);
    for (i, c) in CHARMS.iter().enumerate() {
        let mut item = does(p.item().sign(Sign::Icon(Icon::Charm(i as u8))).name(c.name), c.perks).dim(c.about);
        if let Some(quest) = quest_paying(Pay::Charm(i as u8)) {
            item = item.say(&format!("From the errand {quest}."), 1, Ink::Moss);
        }
        p.put(item.found(format!("charm:{i}"), c.name));
    }
    p.section(None, 1);
    let head = p.item().large("The gifts of the dark", 2).plain("On every floor a hand holds out three. Take one. It lasts until you start down from the town afresh. Those with a price are bargains.");
    p.put(head);
    p.columns(2);
    for b in &BOONS {
        let item = does(p.item().say(b.name, 1, if b.bargain { Ink::Rust } else { Ink::Blood }), b.perks);
        p.put(item);
    }
}

fn blows(m: &Move) -> Blows {
    std::iter::once((m.omen, m.wind)).chain(m.then.iter().copied()).collect()
}
fn score(k: Kind, part: usize) -> Vec<Blows> {
    k.moves(part).iter().map(blows).collect()
}
fn hates(k: Kind) -> String {
    let weak = k.facts().weak;
    if weak == Element::None { "HATES NOTHING MUCH".into() } else { format!("HATES {}", weak.name()) }
}
fn can(k: Kind) -> Option<String> {
    let all: Vec<String> = k.facts().able.iter().map(|a| told::able(*a)).collect();
    (!all.is_empty()).then(|| format!("IT {}.", all.join(", ")))
}
fn worth(k: Kind) -> String {
    let f = k.facts();
    format!("TAKES {:.0} GOOD HITS. BITES FOR {:.0}% OF A LIFE. {}.", f.hits, f.bite, hates(k))
}

fn foe(p: &mut Press, k: Kind) {
    let f = k.facts();
    let mut item = p.item().large(f.name, 2).plain(f.beaten).dim(&worth(k));
    if let Some(able) = can(k) {
        item = item.say(&able, 1, Ink::Rust);
    }
    let item = item.gap(2).score(score(k, 0)).found(kind(k), f.name).shows(Shows::Foe(k, 0));
    p.put(item);
}

/// The feats a guardian has in this part of its fight, the last of them learnt in it.
fn feats_of(k: Kind, part: usize) -> Vec<&'static str> {
    entrance(k).map_or(Vec::new(), |e| e.feats[..[1, 2, 4][part.min(2)]].iter().filter_map(|f| guide::FEATS.iter().find(|(told, ..)| told == f)).map(|f| f.1).collect())
}

fn lord(p: &mut Press, k: Kind, lives: &str) {
    let f = k.facts();
    p.section(Some(Plate::Figure(Shows::Entrance(k))), 1);
    let mut head = p.item().large(f.name, 3);
    if let Some(e) = entrance(k) {
        head = head.dim(e.title).plain(e.says);
    }
    let head = head.say(lives, 1, Ink::Moss).found(kind(k), f.name).shows(Shows::Entrance(k));
    p.put(head);
    let mut how = p.item().name("How it is done").plain(f.beaten).dim(&worth(k));
    if let Some(able) = can(k) {
        how = how.say(&able, 1, Ink::Rust);
    }
    p.put(how);
    for (part, name) in ["At first", "At two thirds of its life", "At one third"].into_iter().enumerate() {
        if part > 0 && f.moves[part].is_empty() {
            continue;
        }
        let item = p.item().ends(name, &feats_of(k, part).join(", ").replace("THE ", ""), Ink::Blood, Ink::Rust).gap(2).score(score(k, part)).shows(Shows::Foe(k, part));
        p.put(item);
    }
}

fn way_down(p: &mut Press) {
    p.chapter("The way down", true);
    opening(p, "The way down", "Nine places on the main stair, one under the other, and four that lie to the side. Who lives in each, what they hate, and every blow they have.", "down");
    for (i, r) in REGIONS.iter().enumerate() {
        let floors = where_is(i);
        let id = format!("place:{i}");
        let item = p.item().lead(r.name, &id, Ink::Blood).dim(&floors).leads(id);
        p.put(item);
    }
    let mut seen: Vec<Kind> = Vec::new();
    for (i, r) in REGIONS.iter().enumerate() {
        let new: Vec<Kind> = r.foes.into_iter().filter(|k| !seen.contains(k)).collect();
        let again: Vec<Kind> = r.foes.into_iter().filter(|k| seen.contains(k)).collect();
        seen.extend(&new);
        p.section(Some(Plate::Figure(Shows::Foe(*new.first().unwrap_or(&r.foes[0]), 0))), 1);
        let mut head = p.item().large(r.name, 3).plain(if r.about.is_empty() { "There is no sign over this one." } else { r.about }).say(&where_is(i), 1, Ink::Moss);
        if !again.is_empty() {
            head = head.dim(&format!("{} AGAIN, TOO.", again.iter().map(|k| k.facts().name).collect::<Vec<_>>().join(" AND ")));
        }
        let hidden = SEALED.contains(&r.lord);
        head = if hidden { head.say("Who keeps it is told in the sealed pages.", 1, Ink::Rust) } else { head.say(&format!("KEPT BY {}.", r.lord.facts().name), 1, Ink::Rust) };
        p.put(head.found(format!("place:{i}"), r.name));
        for k in new {
            foe(p, k);
        }
        if !hidden {
            lord(p, r.lord, &format!("THE {}. {}.", r.name.strip_prefix("THE ").unwrap_or(r.name), if i < regions::COUNT { format!("FLOOR {}", regions::lords_floor(i)) } else { "AT THE END OF IT".into() }));
        }
    }
}

fn where_is(region: usize) -> String {
    match region.checked_sub(regions::COUNT) {
        Some(aside) => format!("BY THE SECOND STAIR ON FLOOR {}.", regions::WAYS_ASIDE[aside]),
        None => {
            let first = region as u16 * regions::FLOORS + 1;
            format!("FLOORS {first} TO {}.", first + regions::FLOORS - 1)
        }
    }
}

fn walks(p: &mut Press) {
    p.chapter("What walks", true);
    p.section(Some(Plate::Figure(Shows::Foe(regions::WANDERERS[0], 0))), 1);
    opening(p, "What walks", "These have no home. You may meet them anywhere, and always at a bad time.", "strangers");
    for k in regions::WANDERERS {
        foe(p, k);
    }
    for k in WALKING_LORDS {
        lord(p, k, "ANY FLOOR, FROM THE FIFTH.");
    }
    p.section(None, 1);
    let head = p.item().large("Strange nights", 2).plain("Some floors have something wrong with them. Each of these owes you something if you live.");
    p.put(head);
    pairs(p, &guide::STRANGE);
}

fn doors(p: &mut Press) {
    p.chapter("Three doors", false);
    opening(p, "Three doors", "Harder is always a choice, and always worth something.", "doors");
    pairs(p, &guide::AT_THE_DOORS);
    p.section(None, 1);
    heading(p, "All of the doors");
    for d in &DOORS {
        let mut gets = format!("{} OF THE USUAL GOLD", percent(d.gold));
        if d.find.is_some() {
            gets.push_str(", SOMETHING GOOD FOR EACH");
        }
        if d.tonics > 0 {
            gets.push_str(", A TONIC FOR EACH");
        }
        let mut item = p.item().ends(d.name, d.worth(), Ink::Blood, Ink::Moss).plain(d.about).dim(&format!("{gets}."));
        if let Some(asks) = d.asks() {
            item = item.say(&format!("{asks}."), 1, Ink::Rust);
        }
        if d.friends {
            item = item.dim("Only where there is more than one of you.");
        }
        p.put(item.found(format!("door:{}", d.name), d.name));
    }
    p.section(None, 1);
    heading(p, "Gold on it");
    let mut streak = p.item().name(guide::STREAK.0).plain(guide::STREAK.1).gap(3);
    for (n, name) in crate::sim::glory::NAMES {
        streak = streak.ends(&format!("From {n} on"), name, Ink::Plain, Ink::Rust);
    }
    p.put(streak);
    let stakes: Vec<String> = crate::sim::doors::WAGERS[1..].iter().map(u32::to_string).collect();
    let wager = p.item().rule().name(guide::WAGER.0).plain(guide::WAGER.1).dim(&format!("YOU CAN LAY {} GOLD.", stakes.join(", ")));
    p.put(wager);
}

fn vigil(p: &mut Press) {
    p.chapter("The endless vigil", true);
    opening(p, "The endless vigil", "How deep can you get?", "vigil");
    pairs(p, &guide::VIGIL);
    p.section(None, 1);
    let head = p.item().large("Four nights", 2).plain("At the first stair the host chooses how hard. How deep you got is kept for each of them.");
    p.put(head);
    for n in &NIGHTS {
        let item = p.item().ends(n.name, n.hard, Ink::Blood, Ink::Rust).plain(n.about).dim(&format!("HARM {}, LIFE {}, HOW MANY {}, GOLD {}.", percent(n.harm), percent(n.life), percent(n.many), percent(n.pay)));
        p.put(item);
    }
    p.section(None, 1);
    let head = p.item().large("Goals and rewards", 2).plain("All of it in one run. What is won is won for good, and most of it can be had no other way.");
    p.put(head);
    for g in &GOALS {
        let mut item = p.item().name(&g.name()).plain(&g.text());
        if let Prize::Thing(n) = g.gives {
            item = item.leads(format!("named:{n}"));
        }
        p.put(item);
    }
}

fn asks(p: &mut Press) {
    p.chapter("Somebody asks", false);
    opening(p, "Somebody asks", "Every meeting on the stair asks for something. This is what each answer costs, and brings.", "choices");
    for e in &EVENTS {
        let mut item = p.item().name(e.name).dim(e.scene);
        for pick in e.picks.iter().filter(|k| k.gift != Gift::Nothing || k.other.is_some() || k.cost != Cost::Nothing) {
            let cost = if pick.cost == Cost::Nothing { String::new() } else { format!("{}: ", told::cost(pick.cost)) };
            let or = pick.other.map_or(String::new(), |(g, _)| format!(", OR {}", told::gift(g)));
            item = item.ends(pick.name, &format!("{cost}{}{or}", told::gift(pick.gift)), Ink::Plain, if pick.cost == Cost::Nothing { Ink::Moss } else { Ink::Rust });
        }
        p.put(item.found(format!("event:{}", e.name), e.name));
    }
}

fn town(p: &mut Press) {
    p.chapter("Lowmarch", false);
    opening(p, "Lowmarch", "It is a small town with a large well. Everyone in it is kind to you. Think about that later.", "town");
    for (name, what, good) in guide::TOWN {
        let item = p.item().ends(name, what, Ink::Blood, Ink::Dim).plain(good);
        p.put(item);
    }
    let mut good = p.item().rule().name("For good");
    for (_, _, does, most, first) in FAVOURS {
        good = good.ends(does, &format!("FROM {first}, X{most}"), Ink::Plain, Ink::Dim);
    }
    p.put(good);
    p.section(None, 1);
    heading(p, "What is on the belt");
    for u in Use::ALL {
        let (name, does, price, most) = u.facts();
        let item = p.item().sign(Sign::Icon(Icon::Use(u))).ends(name, &format!("{price} GOLD, CARRY {most}"), Ink::Blood, Ink::Dim).plain(does).found(format!("use:{name}"), name);
        p.put(item);
    }
    p.section(None, 1);
    let head = p.item().large("Errands", 2).plain("People have troubles, and they pay. The main road is told in the sealed pages; these are safe.");
    p.put(head);
    for q in Quest::ALL.iter().filter(|q| !TOLD_LATER.contains(q)) {
        let f = q.facts();
        let from = if f.from > 0 { format!("FROM FLOOR {}", f.from) } else { String::new() };
        let mut item = p.item().ends(f.name, &from, Ink::Blood, Ink::Dim).dim(f.giver.name()).plain(f.ask);
        for (i, s) in f.steps.iter().enumerate() {
            item = item.say(&format!("{}. {}{}", i + 1, s.ask, at_floor(&s.goal)), 1, Ink::Rust);
        }
        if !f.pay.is_empty() {
            item = item.say(&format!("PAYS {}.", f.pay.iter().map(told::pay).collect::<Vec<_>>().join(", ")), 1, Ink::Moss);
        }
        p.put(item.found(format!("errand:{}", f.name), f.name));
    }
}

fn at_floor(g: &Goal) -> String {
    match *g {
        Goal::Meet(_, n) | Goal::Find(n) | Goal::Reach(n) if regions::is_aside(n).is_some() => " (BY A SECOND STAIR)".into(),
        Goal::Meet(_, n) | Goal::Find(n) | Goal::Reach(n) => format!(" (FLOOR {n})"),
        _ => String::new(),
    }
}

fn together(p: &mut Press) {
    p.chapter("Together", false);
    opening(p, "Together", "Two to four of you. It is not easier. It is a great deal better.", "friends");
    pairs(p, &guide::FRIENDS);
    let words: Vec<&str> = WORDS.iter().map(|w| w.says).collect();
    let say = p.item().rule().name("Things to say").plain(&words.join("  "));
    p.put(say);
}

fn well(p: &mut Press) {
    p.chapter("Said at the well", false);
    opening(p, "Said at the well", "Written down as it was told, by people still wringing out their coats.", "tips");
    for tip in guide::TIPS {
        let item = p.item().plain(tip);
        p.put(item);
    }
}

fn sealed(p: &mut Press) {
    p.chapter("The sealed pages", false);
    p.seal();
    p.face(Face::Stop);
    if p.size.two && p.pages.len().is_multiple_of(2) {
        // What comes after is not to be seen before the page is turned.
        p.face(Face::Stop);
    }
    p.found.insert("sealed".into(), (p.pages.len() - 1, 0));
    p.section(None, 1);
    heading(p, "Where the secrets are");
    pairs(p, &guide::HIDDEN);
    let mut boxes = p.item().rule().name("Boxes held shut by hands");
    for (name, how) in guide::BOXES {
        boxes = boxes.say(name, 1, Ink::Rust).plain(how);
    }
    p.put(boxes);
    p.section(None, 1);
    let head = p.item().large("What the mouths want", 2).plain("A wrong answer bites.");
    p.put(head);
    for r in &RIDDLES {
        let item = p.item().dim(r.asks).name(r.answers[0]);
        p.put(item);
    }
    p.section(None, 1);
    let head = p.item().large("Every deed, and how", 2).plain("Each gives a thing that can be had no other way.");
    p.put(head);
    for (d, how) in DEEDS.iter().zip(guide::DEEDS) {
        let item = p.item().name(d.name()).plain(how).leads(format!("named:{}", d.gives));
        p.put(item);
    }
    for (k, lives) in SEALED.into_iter().zip(SEALED_WHERE) {
        lord(p, k, lives);
    }
    p.section(None, 1);
    let head = p.item().large("Torn books", 2).plain("Five leaves each, lying off the way. A whole one is a skill point. Together they say what was done.");
    p.put(head);
    for b in &BOOKS {
        let mut item = p.item().name(b.name).dim(b.by);
        for leaf in b.leaves {
            item = item.plain(leaf).gap(3);
        }
        p.put(item);
    }
    p.section(None, 1);
    heading(p, "What the stones say");
    for r in &REGIONS {
        let mut item = p.item().name(r.name);
        for t in r.tablets {
            item = item.plain(t).gap(3);
        }
        p.put(item);
    }
    p.at_night(true);
    p.section(None, 1);
    let head = p.item().large("What was done", 2).plain(guide::DONE);
    p.put(head);
    lines(p, "The small room", story::SMALL_ROOM);
    lines(p, "Mae, at the top of the tower", story::MAE_BEFORE);
    let carried = p.item().rule().plain(guide::CARRIED);
    p.put(carried);
    p.section(None, 1);
    heading(p, "Three endings");
    for (name, said) in ["Ring it", "Cut the rope", "Hum the tune"].into_iter().zip(story::ENDINGS) {
        lines(p, name, said);
    }
    let third = p.item().rule().say(guide::THIRD, 1, Ink::Rust);
    p.put(third);
}

fn lines(p: &mut Press, name: &str, said: &[&str]) {
    let mut item = p.item().name(name);
    for line in said {
        item = item.plain(line).gap(2);
    }
    p.put(item);
}

fn index(p: &mut Press) {
    p.chapter("Finding things", false);
    opening(p, "Finding things", "Everything, by its name. The sealed pages are not in here.", "index");
    p.columns(2);
    let mut all = p.listed.clone();
    all.sort();
    all.dedup();
    // Close together: there are many of them.
    for some in all {
        let item = p.item().lead(&some.0, &some.1, Ink::Plain).leads(some.1.clone());
        p.close(item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::press::{FOOT, Strip};
    use oz_engine::canvas::width;

    /// The sheets there are: a usual window, a tall one, a small one, and one with large letters.
    const SHEETS: [(i32, i32); 5] = [(640, 360), (640, 400), (512, 384), (427, 240), (380, 270)];

    #[test]
    fn nothing_hangs_over_the_edge_of_a_page() {
        for (w, h) in SHEETS {
            let p = print(Size::of(w, h), &|t| t.into());
            for (i, page) in p.pages.iter().enumerate() {
                for put in &page.put {
                    assert!(put.y + put.item.tall() <= p.size.tall - FOOT, "{w}x{h}, page {i}: {:?}", put.item.strips);
                    for s in &put.item.strips {
                        let wide = match s {
                            Strip::Line { x, size, text, .. } => x + width(text) * size,
                            Strip::Ends { x, left, right, .. } => x + width(left) + width(right),
                            _ => 0,
                        };
                        assert!(put.x + wide <= p.size.wide - 4, "{w}x{h}, page {i}: {s:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn everything_that_leads_somewhere_leads_there() {
        for (w, h) in SHEETS {
            let p = print(Size::of(w, h), &|t| t.into());
            for item in p.pages.iter().flat_map(|g| &g.put).map(|q| &q.item) {
                if let Some(to) = &item.to {
                    let (page, _) = p.found.get(to).unwrap_or_else(|| panic!("nothing is at {to}"));
                    assert!(*page < p.pages.len(), "{to} was begun, and has no page");
                }
            }
        }
    }

    #[test]
    fn everything_there_is_is_in_it() {
        let p = print(Size::of(640, 360), &|t| t.into());
        let shown: Vec<Shows> = p.pages.iter().flat_map(|g| &g.put).filter_map(|q| q.item.shows).collect();
        for k in Kind::all().filter(|k| *k != Kind::Straw) {
            assert!(shown.contains(&Shows::Foe(k, 0)), "{k:?} is missing");
        }
        assert!(Suit::ALL.into_iter().all(|s| p.found.contains_key(&suit(s))));
        assert!(Weapon::ALL.into_iter().all(|w| p.found.contains_key(&arm(w))));
        assert!((0..NAMED.len()).all(|i| p.found.contains_key(&format!("named:{i}"))));
        assert_eq!(p.chapters.len(), CONTENTS.len() + 1);
    }

    #[test]
    fn what_is_sealed_is_nowhere_before_the_seal() {
        let p = print(Size::of(640, 360), &|t| t.into());
        let (stop, _) = p.found["sealed"];
        assert!(stop.is_multiple_of(2) && p.pages[stop].face == Face::Stop, "secrets lie across from the warning");
        let words = |g: &super::super::press::Page| g.put.iter().flat_map(|q| &q.item.strips).filter_map(|s| match s { Strip::Line { text, .. } | Strip::Leads { text, .. } => Some(text.clone()), Strip::Ends { left, right, .. } => Some(format!("{left} {right}")), _ => None }).collect::<Vec<_>>().join(" ");
        for (i, page) in p.pages.iter().enumerate().take(stop + 1) {
            assert!(page.put.iter().all(|q| !matches!(q.item.shows, Some(Shows::Foe(k, _) | Shows::Entrance(k) | Shows::Feat(k, _)) if SEALED.contains(&k))), "page {i}");
            for k in SEALED {
                assert!(!words(page).contains(k.facts().name), "page {i} tells of {}", k.facts().name);
            }
        }
    }
}
