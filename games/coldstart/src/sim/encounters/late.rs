//! Those that are not over when they are over: bargains, promises, and people who come back days later.

use super::{Act, Deal, Encounter, Handle};
use crate::{
    data::{cues::Cue, encounters::{Later, Meeting}, foes::Kind, stuff::{Heap, Rare, Stuff}},
    sim::{foe::Mood, game::{Game, Tell, Who}},
};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// What MR PENNY gives, and what he wants back two days later.
const LENT: [(u16, u16); 2] = [(60, 85), (150, 215)];
const LENT_FOR: u32 = 2;
/// What is added when he has to come again, in hundredths.
const INTEREST: u16 = 40;
/// Who still owes after so many visits is visited by others.
const PATIENCE: u8 = 1;
/// Bids at an auction: the first, and by how much they grow.
const FIRST_BID: u16 = 15;
const BID_MORE: u16 = 10;
/// How often a rival is beaten before they have had enough of it.
const BEATEN_ENOUGH: u8 = 3;
/// How much of them is left when a rival gives up.
const GIVES_UP: f32 = 0.35;
/// The most that is kept of what is still to come.
const PROMISES: usize = 12;

/// Somebody who will call again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Owed {
    pub why: Later,
    /// The day from which on they may come.
    pub day: u32,
    /// Tokens, or which way it will go.
    pub many: u16,
    /// How often it has come to this before.
    pub times: u8,
    pub name: String,
}

const WHYS: [Later; 10] = [Later::Loan, Later::ParcelKept, Later::ParcelOpened, Later::Grateful, Later::Robber, Later::GiantFriend, Later::GiantBrother, Later::Rival, Later::Guest, Later::Hunters];

/// Why somebody who has come back did.
pub fn why(e: &Encounter) -> Later {
    WHYS[e.n[0].unsigned_abs() as usize % WHYS.len()]
}

/// What has to be bid now.
pub(super) fn next_bid(e: &Encounter) -> u16 {
    if e.n[0] <= 0 { FIRST_BID } else { e.n[0] as u16 + BID_MORE }
}

impl Game {
    /// It is written down that somebody comes again, in so many days.
    pub(super) fn will_hear(&mut self, why: Later, days: u32, many: u16, name: String) {
        self.is_owed(Owed { why, day: self.day() + days, many, times: 0, name });
    }
    pub(super) fn is_owed(&mut self, o: Owed) {
        if self.owed.len() >= PROMISES { self.owed.remove(0); }
        self.owed.push(o);
    }
    /// Whoever was on the way when the world was left, or whom nobody waited for, comes another day.
    pub(super) fn unmet(&self, e: &Encounter) -> Option<Owed> {
        if e.over() || e.act == Act::Ends { return None }
        let name = e.name.clone();
        let day = self.day() + 1;
        match e.what {
            Meeting::CallsAgain => Some(Owed { why: why(e), day, many: e.n[1].unsigned_abs(), times: e.n[2].unsigned_abs() as u8, name }),
            Meeting::Rival if e.n[2] > 0 => Some(Owed { why: Later::Rival, day, many: 0, times: e.n[2].unsigned_abs() as u8, name }),
            _ => None,
        }
    }
    /// All that is still to come, for keeping.
    pub(in crate::sim) fn all_owed(&self) -> Vec<Owed> {
        self.owed.iter().cloned().chain(self.encounters.iter().filter_map(|e| self.unmet(e))).take(PROMISES).collect()
    }
    /// Whoever is due comes to whoever plays here, without waiting for a quiet moment. True when they do.
    pub fn somebody_calls_again(&mut self) -> bool {
        self.calls_again_near(self.hero.at, self.hero.vel)
    }
    /// Somebody who is due comes, if there is a way for them to come. True when they do.
    pub(in crate::sim) fn calls_again_near(&mut self, at: Vec3, vel: Vec3) -> bool {
        let day = self.day();
        let Some(k) = self.owed.iter().position(|o| o.day <= day) else { return false };
        let what = if self.owed[k].why == Later::Rival { Meeting::Rival } else { Meeting::CallsAgain };
        if self.encounters.iter().any(|e| e.what == what) || !self.meet_near(what, at, vel) { return false }
        let o = self.owed.remove(k);
        if let Some(e) = self.encounters.last_mut() {
            e.name = o.name;
            e.n = [WHYS.iter().position(|w| *w == o.why).unwrap_or(0) as i16, o.many.min(i16::MAX as u16) as i16, i16::from(o.times), 0];
        }
        true
    }

    /// Tokens now, a visit in two days.
    pub(super) fn lender(&mut self, e: &mut Encounter, d: Deal) {
        let (Deal::Used(who, n), Act::Waits) = (d, e.act) else { return };
        let (gives, wants) = LENT[usize::from(n) % LENT.len()];
        self.tell_one(who, Tell::Paid { tokens: gives, learned: 0.0, words: "A LOAN".into() });
        self.sounds(Cue::Coin, e.at);
        self.is_owed(Owed { why: Later::Loan, day: self.day() + LENT_FOR, many: wants, times: 0, name: "MR PENNY".into() });
        self.closes(e, &format!("{wants} BACK, IN TWO DAYS. NO NEED TO LOOK FOR ME. I WILL FIND YOU. I ALWAYS FIND YOU."));
    }

    /// Kept shut it is worth more tomorrow; open it is worth something now, and somebody minds.
    pub(super) fn parcel(&mut self, e: &mut Encounter, d: Deal) {
        let (Deal::Used(_, n), Act::Waits) = (d, e.act) else { return };
        let name = e.name.clone();
        if n == 0 {
            self.will_hear(Later::ParcelKept, 1, u16::from(e.fate), name);
            self.thank(e.at, 30.0);
            self.closes(e, "GOOD. I COME FOR IT TOMORROW. IF IT HUMS, HUM BACK. IF IT STOPS, RUN.");
        } else {
            self.pays(e.at, 1, Rare::Fine, 40.0);
            self.will_hear(Later::ParcelOpened, 1, u16::from(e.fate), name);
            self.closes(e, "OH. YOU OPENED IT. RIGHT HERE. IN FRONT OF ME. WELL. SOMEBODY WILL HEAR OF THIS.");
        }
    }

    /// `n[0]`: the last bid. `n[1]`: how far the others go. `who`: whose it is, nobody's when it is one of
    /// theirs. Fate 0 is worth it, 1 bites, 2 is a chair, 3 has been waiting for somebody like you.
    pub(super) fn auction(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 10.0;
        const OTHERS_AFTER: f32 = 2.6;
        const GOING: f32 = 5.5;
        const BORED: f32 = 22.0;
        const OTHERS: [&str; 5] = ["THE LADY WITH NO ARMS NODS.", "THE GENTLEMAN IN THE BUCKET!", "A BID FROM THE LAMP POST!", "THE TWINS! BOTH OF THEM!", "SOMEBODY SNEEZED. THAT COUNTS!"];
        match (d, e.act) {
            (Deal::Step(_), Act::Waits) => if self.nearest(e.at).1 < FROM { e.n[1] = 35 + e.odd(4, 90) as i16; self.says(e, format!("{FIRST_BID} FOR WHAT IS UNDER THE CLOTH! IT IS WARM! IT MAY BE BREATHING! WHO BIDS?")); self.goes_to(e, Act::Begun) },
            (Deal::Used(who, _), Act::Begun) => {
                let bid = next_bid(e);
                // Whoever bids against themselves would keep the hammer up for ever.
                if e.who == Some(who) { self.tell_one(who, Tell::Refund(vec![Heap { what: Stuff::Token, many: bid }])); self.says(e, "IT IS YOURS ALREADY. NOBODY BIDS AGAINST THEMSELVES."); return }
                self.bid_back(e);
                (e.who, e.n[0], e.t, e.n[3]) = (Some(who), bid as i16, 0.0, 0);
                self.sounds(Cue::Ding, e.at);
                self.says(e, format!("{bid} FROM {}! DO I HEAR MORE?", self.name_of(who)));
            }
            (Deal::Step(_), Act::Begun) => {
                let more = next_bid(e) as i16;
                if e.t > OTHERS_AFTER && e.who.is_some() && more <= e.n[1] {
                    self.bid_back(e);
                    (e.n[0], e.t, e.n[3]) = (more, 0.0, 0);
                    let words = OTHERS[e.odd(50 + more as u32, OTHERS.len() as u32) as usize];
                    self.sounds(Cue::Ding, e.at);
                    self.says(e, format!("{more}! {words}"));
                    self.meets_changed = true;
                    return;
                }
                if e.n[3] == 0 && e.t > GOING * 0.55 && e.n[0] > 0 { e.n[3] = 1; self.says(e, "GOING... GOING...") }
                let Some(who) = e.who else {
                    if e.t > if e.n[0] > 0 { GOING * 1.7 } else { BORED } { self.sounds(Cue::Hammer, e.at); self.closes(e, "SOLD! NOT TO YOU! IT WAS A LOVELY ONE. YOU WOULD HAVE LOVED IT.") }
                    return;
                };
                if e.t < GOING { return }
                self.sounds(Cue::Hammer, e.at);
                let at = e.spot(0);
                match e.fate {
                    0 => { self.pays(at, 1, Rare::Great, 90.0); self.pays(at, 1, Rare::Fine, 0.0); self.closes(e, "SOLD! AND WORTH EVERY ONE OF THEM! THE LADY IS FURIOUS.") }
                    1 => { let kind = self.no_person(at); self.lets_out(e, kind, 1, at, who); self.pays(at, 1, Rare::Fine, 70.0); self.closes(e, "SOLD! NO RETURNS! STAND BACK FROM THE CLOTH!") }
                    2 => { self.spills(at, Stuff::Wood, 6); self.spills(at, Stuff::Token, (e.n[0] / 2) as u16); self.closes(e, "SOLD! IT'S... A CHAIR. IT'S A GOOD CHAIR. HALF YOUR MONEY BACK. IT'S A CHAIR.") }
                    _ => { self.closes(e, "SOLD! TO THE ONLY ONE WHO DIDN'T LAUGH."); self.thanks(at) }
                }
            }
            _ => {}
        }
    }

    /// `n[2]`: how often they have been beaten.
    pub(super) fn rival(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 15.0;
        const LOST: f32 = 90.0;
        const STRONGER: f32 = 0.45;
        const GREETS: [&str; 3] = ["THERE IS A LIST. YOU ARE NOT ON IT YET. SHALL WE?", "YOU! I HAVE PRACTISED. ON A FENCE. THE FENCE IS GONE.", "LAST TIME. I MEAN IT. I HAVE A NEW ARM, LOOK."];
        let Deal::Step(_) = d else { return };
        let times = e.n[2].unsigned_abs() as u8;
        match e.act {
            Act::Waits => {
                let (one, near) = self.nearest(e.at);
                if near > FROM { return }
                self.says(e, format!("{}: {}", e.name, GREETS[usize::from(times).min(2)]));
                let at = e.at;
                let name = e.name.clone();
                let f = self.lets_out(e, if times == 0 { Kind::Rustler } else { Kind::Usher }, times, at, one.who);
                f.name = Some(name);
                f.most *= 1.9 + STRONGER * f32::from(times);
                f.health = f.most;
                self.goes_to(e, Act::Begun);
            }
            Act::Begun => {
                let Some(id) = e.foes.first().copied() else { return };
                let Some(f) = self.foes.iter_mut().find(|f| f.id == id && f.alive()) else {
                    self.pays(e.at, 2, Rare::Fine, 110.0);
                    self.closes(e, "THE NOTEBOOK LIES THERE. THE LAST PAGE HAS YOUR NAME ON IT, AND A QUESTION MARK.");
                    return;
                };
                e.at = f.at;
                if f.health > f.most * GIVES_UP { if self.anybody(e.at) > LOST { self.foes.retain(|f| f.id != id); let mut o = Owed { why: Later::Rival, day: self.day() + 1, many: 0, times, name: e.name.clone() }; o.times = o.times.max(1); self.is_owed(o); self.goes_to(e, Act::Over) } return }
                let at = f.at;
                if times + 1 >= BEATEN_ENOUGH {
                    self.foes.retain(|f| f.id != id);
                    self.pays(at, 2, Rare::Great, 180.0);
                    self.closes(e, "ENOUGH. ENOUGH! YOU'RE ON THE LIST. YOU'RE THE WHOLE LIST. TAKE THIS, AND GO HOME.");
                    self.thanks(at);
                    return;
                }
                (f.mind.flees, f.mood, f.mind.target) = (true, Mood::Walk, None);
                self.pays(at, 1, Rare::Fine, 90.0);
                self.is_owed(Owed { why: Later::Rival, day: self.day() + 2, many: 0, times: times + 1, name: e.name.clone() });
                self.closes(e, "ALL RIGHT! THIS TIME! I'LL WRITE THAT DOWN! I'LL BE BACK, AND I'LL BE BETTER!");
            }
            _ => {}
        }
    }

    /// Somebody one has met before walks up. `n[0]`: why, `n[1]`: how many or which way, `n[2]`: how often.
    pub(super) fn calls_again(&mut self, e: &mut Encounter, d: Deal) {
        const PACE: f32 = 5.6;
        const THERE: f32 = 2.8;
        const WAITS: f32 = 30.0;
        const BROTHER: f32 = 32.0;
        let why = why(e);
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits) => {
                let (one, near) = self.nearest(e.at);
                let at = e.at;
                // Two sorts do not come to talk.
                if matches!(why, Later::GiantBrother | Later::Hunters) {
                    if near > BROTHER { self.walks_to(e, one.at, PACE, dt); return }
                    e.vel = Vec3::ZERO;
                    if why == Later::GiantBrother { self.lets_out(e, Kind::Hauler, 1, at, one.who); self.sounds(Cue::Growl, at); self.closes(e, "SOMETHING HAS COME A LONG WAY TO FIND OUT WHO DID IT.") } else { self.comes_running(Kind::Rustler, 2 + self.players(), at, one.who); self.closes(e, "THAT'S THE ONE! LOOK, IT'S SIGNED! THAT'S THE SAME HAND!") }
                    return;
                }
                if near > THERE { self.walks_to(e, one.at, PACE, dt); return }
                e.vel = Vec3::ZERO;
                e.who = Some(one.who);
                let words = match why {
                    Later::Loan if e.n[2] == 0 => format!("GOOD DAY. IT IS TWO DAYS LATER. {} TOKENS, PLEASE.", e.n[1]),
                    Later::Loan => format!("GOOD DAY. IT HAS GROWN. THEY DO THAT. {} NOW.", e.n[1]),
                    Later::ParcelKept => "GOOD MORNING. YOU HAVE SOMETHING OF MINE. DID IT HUM?".into(),
                    Later::ParcelOpened => "GOOD MORNING. I HEARD ABOUT THE PARCEL. DO YOU WANT TO SAY SOMETHING?".into(),
                    Later::Grateful => format!("IT'S YOU! {}! YOU LIFTED A BEAM OFF ME! LOOK! I CAN WALK!", e.name),
                    Later::Robber => "REMEMBER ME? YOU PULLED ME OUT. THERE'S SOMETHING I DIDN'T TELL YOU.".into(),
                    Later::GiantFriend => "THE GROUND SHAKES, GENTLY. IT HOLDS OUT A HAND THE SIZE OF A DOOR.".into(),
                    Later::Guest => format!("{}! FROM BEFORE THE SIREN! I SAID I'D FIND YOU!", e.name),
                    Later::Rival | Later::GiantBrother | Later::Hunters => String::new(),
                };
                self.sounds(Cue::Quest, at);
                self.says(e, words);
                self.goes_to(e, Act::Turns);
            }
            (Deal::Step(dt), Act::Turns) => {
                let (one, near) = self.nearest(e.at);
                if near > THERE * 2.0 && near < 40.0 { self.walks_to(e, one.at, PACE, dt); } else if e.vel != Vec3::ZERO { e.vel = Vec3::ZERO; self.meets_changed = true }
                if e.t > WAITS { let who = self.led_by(e); self.answers_again(e, who, 1) }
            }
            (Deal::Used(who, n), Act::Turns) => self.answers_again(e, who, n),
            _ => {}
        }
    }
    pub(super) fn answers_again(&mut self, e: &mut Encounter, who: Who, n: u8) {
        let at = e.at;
        e.vel = Vec3::ZERO;
        match (why(e), n) {
            (Later::Loan, 0) => { self.sounds(Cue::Coin, at); self.pays(at, 1, Rare::Good, 90.0); self.closes(e, "TO THE LAST ONE. HOW RARE. HERE, A LITTLE SOMETHING. AND IF YOU ARE EVER SHORT AGAIN...") }
            (Later::Loan, _) => {
                let times = e.n[2].unsigned_abs() as u8;
                if times >= PATIENCE { for i in 0..2 + self.players() { let p = super::round(at, i as f32 * 1.9, 2.4); let f = self.lets_out(e, if i == 0 { Kind::Collector } else { Kind::Rustler }, 1, p, who); f.mood = Mood::Hunt; } self.closes(e, "THEN I SHALL HAVE TO INTRODUCE MY COLLEAGUES. AFTER THAT WE ARE EVEN."); return }
                let many = (e.n[1].unsigned_abs() * (100 + INTEREST) / 100).min(super::ASKS_MOST);
                self.is_owed(Owed { why: Later::Loan, day: self.day() + 1, many, times: times + 1, name: e.name.clone() });
                self.closes(e, &format!("NOT TODAY. TOMORROW THEN. {many}. TOMORROW I WILL NOT COME ALONE."));
            }
            (Later::ParcelKept, 0) => if e.n[1] == 0 { self.pays(at, 2, Rare::Great, 130.0); self.closes(e, "STILL SHUT. IT IS MY SISTER'S VOICE, ON A REEL. IT IS ALL THERE IS OF HER. THANK YOU.") } else { self.pays(at, 1, Rare::Fine, 90.0); self.spills(at, Stuff::Token, 60); self.closes(e, "STILL SHUT! GOOD! IT WAS EMPTY. I WANTED TO KNOW WHETHER THERE WAS STILL ONE.") },
            (Later::ParcelOpened, 0) => { self.remembers(e); self.closes(e, "YOU SAID IT. MOST DON'T. IT WAS MY SISTER'S VOICE. IT PLAYED ONCE, FOR YOU. WHAT DID SHE SAY?") }
            (Later::ParcelKept | Later::ParcelOpened, _) => { self.comes_running(Kind::Rustler, 1 + self.players(), at, who); self.closes(e, "\"WHAT PARCEL.\" I SEE. BOYS? IT'S THIS ONE.") }
            (Later::Grateful, _) => { self.pays(at, 2, Rare::Fine, 90.0); self.closes(e, "I FOUND THIS, AND I THOUGHT: I KNOW WHOSE THAT IS. GO ON. TAKE IT.") }
            (Later::Robber, _) => if e.odd(6, 2) == 0 { self.pays(at, 1, Rare::Great, 90.0); self.closes(e, "I WAS THE ONE WHO PUSHED THE OTHER ONE. I'VE CARRIED THIS ROUND EVER SINCE. YOU HAVE IT.") } else { let f = self.lets_out(e, Kind::Rustler, 1, at, who); f.most *= 1.6; f.health = f.most; self.comes_running(Kind::Rustler, 1, at, who); self.closes(e, "I TOLD MY FRIENDS HOW KIND YOU ARE. THEY WANTED TO SEE IT.") },
            (Later::GiantFriend, _) => { self.pays(at, 1, Rare::Fine, 80.0); self.closes(e, "IT PATS YOU ON THE HEAD WITH ONE FINGER, AND GOES HOME. IT WALKS CAREFULLY."); self.thanks(at) }
            (Later::Guest, _) => if e.n[1] == 0 { self.pays(at, 2, Rare::Fine, 100.0); self.remembers(e); self.closes(e, "I SLEPT! ALL NIGHT! I MENDED THIS FOR YOU. I DIDN'T ASK WHOSE IT WAS.") } else { self.comes_running(Kind::Rustler, 1 + self.players(), at, who); self.closes(e, "THEY GAVE ME SOUP. ALL I HAD TO DO WAS SAY WHERE YOU WALK. IT WAS GOOD SOUP. I'M SORRY.") },
            (Later::Rival | Later::GiantBrother | Later::Hunters, _) => self.closes(e, ""),
        }
    }
    /// What can be said to somebody who has come back.
    pub(super) fn again_handles(&self, e: &Encounter) -> Vec<Handle> {
        let h = |n: u8, up: f32, verb: &str| Handle { n, at: e.at + Vec3::Y * up, verb: verb.into(), asks: None };
        match why(e) {
            Later::Loan => { let many = e.n[1].unsigned_abs().min(super::ASKS_MOST); vec![Handle { asks: Some(Heap { what: Stuff::Token, many }), ..h(0, 1.5, &format!("PAY {many} TOKENS")) }, h(1, 0.7, "NOT TODAY")] }
            Later::ParcelKept => vec![h(0, 1.5, "GIVE IT BACK"), h(1, 0.7, "WHAT PARCEL?")],
            Later::ParcelOpened => vec![h(0, 1.5, "SAY SORRY"), h(1, 0.7, "WHAT PARCEL?")],
            Later::Robber => vec![h(0, 1.2, "LET THEM TALK")],
            _ => vec![h(0, 1.2, "TAKE THE HAND")],
        }
    }
}
