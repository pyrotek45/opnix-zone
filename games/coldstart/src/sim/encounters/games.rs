//! Those that are a game of some sort: something to catch, to find, to hit, to remember or to work out.

use super::{Act, Deal, Encounter, One, passes, round};
use crate::{
    data::{cues::Cue, foes::Kind, stuff::{Rare, Stuff}},
    sim::{body::xz, game::{Game, Shot, ShotKind, Tell, Whose}, world::level_at},
};
use crate::data::stuff::Element;
use glam::{Vec2, Vec3};

/// Seconds something on wheels rolls before it falls over by itself.
pub(super) const ROLLS_FOR: f32 = 24.0;
/// Seconds somebody small counts, how long one may look for them, and how long they look for you.
pub(super) const COUNTS_FOR: f32 = 7.0;
pub(super) const SEEKS_FOR: f32 = 50.0;
pub(super) const HIDES_FOR: f32 = 18.0;
/// Things to hide behind.
pub(super) const HIDEOUTS: usize = 5;
/// Seconds from the first look at it until it goes up.
pub(super) const FUSE: f32 = 32.0;
/// Rounds of the cups, and what one of them costs.
pub(super) const CUP_ROUNDS: i16 = 3;
pub(super) const CUP_STAKE: u16 = 20;
/// Seconds one swap of two cups takes, and how long the ball is shown before.
pub(super) const SWAP: f32 = 0.55;
pub(super) const SHOWN: f32 = 1.8;
/// Rounds of the chairs.
pub(super) const CHAIR_ROUNDS: i16 = 3;

/// Two cups that change places.
pub type Swap = (usize, usize);

/// How the cups are moved in this round: the ball begins under the first of the pair returned.
pub fn swaps(e: &Encounter) -> (usize, Vec<Swap>) {
    let salt = 40 + e.n[2].max(0) as u32 * 20;
    let many = 5 + e.n[2].max(0) as u32 * 2;
    let all = (0..many).map(|i| [(0, 1), (1, 2), (0, 2)][e.odd(salt + 1 + i, 3) as usize]).collect();
    (e.odd(salt, 3) as usize, all)
}
/// Where the ball lies in the end.
fn ball(e: &Encounter) -> usize {
    let (first, all) = swaps(e);
    all.iter().fold(first, |at, (a, b)| if at == *a { *b } else if at == *b { *a } else { at })
}

/// Which of the four bells is the so-many-th of the tune.
pub fn bell_of(e: &Encounter, n: i16) -> usize {
    e.odd(7 + n.max(0) as u32, 4) as usize
}
const BELLS: [Cue; 4] = [Cue::Bell, Cue::Ding, Cue::Ring, Cue::Pluck];
/// Seconds from one stroke of the tune to the next.
pub const STROKE: f32 = 0.75;

/// What the three heads say, and where it is: exactly one of them tells the truth.
const RIDDLES: [([&str; 3], u8); 4] = [
    (["IT IS BY ME.", "IT IS NOT BY ME.", "IT IS NOT BY THE LEFT ONE."], 1),
    (["IT IS IN THE MIDDLE.", "IT IS NOT BY ME.", "IT IS NOT BY ME."], 2),
    (["IT IS NOT BY ME.", "IT IS BY ME.", "IT IS BY THE MIDDLE ONE."], 2),
    (["IT IS NOT IN THE MIDDLE.", "IT IS BY THE RIGHT ONE.", "IT IS NOT BY ME."], 1),
];
/// What one of them says, and where it is buried.
pub fn liar_says(e: &Encounter, n: usize) -> (&'static str, u8) {
    let (says, at) = &RIDDLES[e.odd(3, RIDDLES.len() as u32) as usize];
    (says[n % 3], *at)
}

impl Game {
    /// It rolls away from whoever comes near, faster than one walks and slower than one runs.
    pub(super) fn runaway(&mut self, e: &mut Encounter, d: Deal) {
        const STARTS: f32 = 13.0;
        const PACE: f32 = 6.6;
        const TIRES: f32 = 0.09;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits | Act::Begun) => {
                let (one, near) = self.nearest(e.at);
                if e.act == Act::Waits {
                    if near < STARTS && one.pace() > 0.5 { self.says(e, "WHEEEEE"); self.goes_to(e, Act::Begun); e.who = Some(one.who) }
                    return;
                }
                let away = xz(e.at - one.at).normalize_or(Vec2::X);
                // It wants to go away, and it wobbles.
                let way = Vec2::from_angle((e.t * 1.7 + e.id as f32).sin() * 0.7).rotate(away);
                let pace = (PACE - TIRES * e.t).max(4.0) * if near > 16.0 { 0.55 } else { 1.0 };
                let to = e.at + Vec3::new(way.x, 0.0, way.y) * 4.0;
                self.walks_to(e, to, pace, dt);
                if e.t > ROLLS_FOR { self.spills(e.at, Stuff::Scrap, 6); self.closes(e, "IT HITS A STONE, AND FALLS OVER, AND THAT IS THAT.") }
            }
            (Deal::Used(who, _), _) => {
                let at = e.at;
                match e.fate {
                    0 => { self.pays(at, 1, Rare::Good, 60.0); self.closes(e, "FULL TO THE TOP. SOMEBODY WENT SHOPPING, ONCE.") }
                    1 => { for i in 0..4 { self.lets_out(e, Kind::Tick, 0, round(at, i as f32 * 1.6, 0.9), who); } self.closes(e, "IT WAS NOT CRYING. IT WAS HATCHING.") }
                    2 => { self.says(e, "TICK. TICK. OH. LET GO. LET GO!"); self.goes_to(e, Act::Ends); e.vel = Vec3::ZERO }
                    _ => { self.closes(e, "THERE IS SOMEBODY IN IT. THEY WERE HAVING THE TIME OF THEIR LIFE."); self.thanks(at) }
                }
            }
            (Deal::Step(_), Act::Ends) if e.t > 2.4 => { self.explode(e.at + Vec3::Y * 0.4, 5.0, 40.0 * crate::sim::foe::Foe::strength(level_at(xz(e.at)))); self.spills(e.at, Stuff::Token, 30); self.closes(e, "") }
            _ => {}
        }
    }

    /// Somebody is grateful. Nobody comes along who was not asked to: they leave something, and go home.
    pub(super) fn thanks(&mut self, at: Vec3) {
        self.pays(at, 1, Rare::Fine, 60.0);
    }

    /// `n`: which of the places it is, wrong looks, places looked at.
    pub(super) fn hide_and_seek(&mut self, e: &mut Encounter, d: Deal) {
        const WRONG_MOST: i16 = 3;
        const SEES: f32 = 16.0;
        const GIGGLES: f32 = 5.0;
        match (d, e.act) {
            (Deal::Used(who, _), Act::Waits) => {
                if e.spots.len() < 3 { self.pays(e.at, 1, Rare::Good, 40.0); self.closes(e, "THERE IS NOWHERE TO HIDE HERE. HAVE THIS."); return }
                (e.who, e.n[0]) = (Some(who), e.odd(1, e.spots.len() as u32) as i16);
                self.says(e, "CLOSE YOUR EYES AND COUNT! NO PEEKING! NO PEEKING!");
                self.goes_to(e, Act::Begun);
            }
            (Deal::Step(_), Act::Begun) if e.t > COUNTS_FOR => { let at = e.spot(e.n[0] as usize); self.says_at(at + Vec3::Y * 1.4, "READY! ...I MEAN, NOBODY IS HERE."); self.goes_to(e, Act::Turns) }
            (Deal::Step(dt), Act::Turns) => {
                if (e.t / GIGGLES).floor() > ((e.t - dt) / GIGGLES).floor() { let at = e.spot(e.n[0] as usize); self.says_at(at + Vec3::Y * 1.2, ["HI HI HI.", "COLD. SO COLD.", "TEE HEE."][e.odd(e.t as u32, 3) as usize]); self.sounds(Cue::Pluck, at) }
                if e.t > SEEKS_FOR { e.at = e.spot(e.n[0] as usize); self.spills(e.at, Stuff::Token, 6); self.closes(e, "HERE! HERE I WAS! YOU ARE NOT VERY GOOD AT THIS. HAVE A TOKEN.") }
            }
            (Deal::Used(who, n), Act::Turns) => {
                let k = usize::from(n.max(1)) - 1;
                e.n[2] |= 1 << k;
                if k as i16 != e.n[0] {
                    e.n[1] += 1;
                    self.sounds(Cue::Miss, e.spot(k));
                    let words = ["NOTHING. A SOCK.", "NOBODY. SOMEBODY LAUGHS.", "NOT HERE."][k % 3];
                    self.says_at(e.spot(k) + Vec3::Y * 1.6, words);
                    if e.n[1] >= WRONG_MOST { e.at = e.spot(e.n[0] as usize); self.spills(e.at, Stuff::Token, 10); self.closes(e, "THREE WRONG! I WIN! I ALWAYS WIN! HERE, FOR TRYING.") }
                    return;
                }
                e.at = e.spot(k);
                match e.fate {
                    0 => { self.pays(e.at, 2, Rare::Good, 90.0); self.closes(e, "FOUND! OH, FOUND! NOBODY EVER LOOKED BEFORE. THIS IS MY TREASURE. IT'S YOURS.") }
                    1 => { self.says(e, "FOUND! NOW YOU! NOW YOU HIDE! I COUNT!"); self.goes_to(e, Act::Ends) }
                    _ => { let kind = self.no_person(e.at); let at = e.at; self.lets_out(e, kind, 1, at, who); self.sounds(Cue::Shriek, at); self.closes(e, "THIS IS NOT WHERE THEY HID. THIS IS WHAT THEY HID FROM.") }
                }
            }
            (Deal::Step(_), Act::Ends) if e.t > HIDES_FOR => {
                let eye = e.at + Vec3::Y * 1.0;
                let seen = self.ones().iter().any(|o| !o.down && xz(o.at - e.at).length() < SEES && self.places.sees(eye, o.at + Vec3::Y * if o.crouch { 0.9 } else { 1.5 }));
                if seen { self.spills(e.at, Stuff::Token, 20); self.closes(e, "THERE! BEHIND NOTHING! YOU HAVE TO GO BEHIND SOMETHING!") } else { self.pays(e.at, 2, Rare::Fine, 130.0); self.closes(e, "WHERE... NO. NOWHERE. YOU'RE THE BEST THERE IS. TAKE IT ALL.") }
            }
            _ => {}
        }
    }

    /// `n[0]`: it is red. Whoever moves then pays for it.
    pub(super) fn red_light(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 24.0;
        const MOVES: f32 = 0.7;
        /// Seconds of grace after it turns.
        const GRACE: f32 = 0.55;
        const RED: f32 = 2.6;
        /// It is told to nobody for ever: after so many turns of the light she has had enough.
        const TURNS_MOST: i16 = 26;
        let green = 2.2 + e.odd(e.n[1] as u32 + 11, 20) as f32 * 0.1;
        match (d, e.act) {
            (Deal::Step(_), Act::Waits) => if self.nearest(e.at).1 < FROM { self.says(e, "GREEN!"); self.goes_to(e, Act::Begun) },
            (Deal::Step(dt), Act::Begun) => {
                let red = e.n[0] == 1;
                if e.t > if red { RED } else { green } {
                    e.t = 0.0;
                    (e.n[0], e.n[1]) = (i16::from(!red), e.n[1] + 1);
                    self.meets_changed = true;
                    let (words, cue) = if red { ("GREEN!", Cue::Ding) } else { ("RED!", Cue::Horn) };
                    self.says(e, words);
                    self.sounds(cue, e.at);
                }
                if red && e.t > GRACE && (e.t / 0.5).floor() > ((e.t - dt) / 0.5).floor() {
                    let moved: Vec<One> = self.ones().into_iter().filter(|o| !o.down && xz(o.at - e.at).length() < FROM && o.pace() > MOVES).collect();
                    for o in moved { self.zaps(o.at, 15.0); e.n[2] += 1 }
                }
                if self.nearest(e.at).1 > FROM * 1.8 || e.n[1] > TURNS_MOST { self.closes(e, "RED. GREEN. RED. NOBODY. IT STARTS AGAIN.") }
            }
            (Deal::Used(who, _), Act::Waits | Act::Begun) => match e.fate {
                0 => { self.pays(e.at, 2, if e.n[2] == 0 { Rare::Fine } else { Rare::Good }, 100.0); self.closes(e, "OH. YOU WON. NOBODY SAID WHAT HAPPENS THEN.") }
                1 => { let at = e.at; self.lets_out(e, Kind::Doll, 1, at, who); self.closes(e, "SHE TURNS ROUND. ALL THE WAY ROUND.") }
                _ => { for _ in 0..6 { self.spills(e.at, Stuff::Token, 9) } self.thank(e.at, 70.0); self.closes(e, "GREEN. GREEN. GREEN. GREEN. SHE IS SMILING.") }
            },
            _ => {}
        }
    }

    /// A bolt from above, for whoever stands there.
    pub(super) fn zaps(&mut self, at: Vec3, harm: f32) {
        const UP: f32 = 12.0;
        const FAST: f32 = 60.0;
        let level = level_at(xz(at)).max(1);
        let shot = Shot { id: self.new_shot_id(), whose: Whose::Foe(0), at: at + Vec3::Y * UP, vel: Vec3::NEG_Y * FAST, gravity: 0.0, kind: ShotKind::Bolt, harm: harm * crate::sim::foe::Foe::strength(level), reach: 2.2, element: Element::Shock, left: 1.0, level };
        self.tell(Tell::Shot(shot));
    }

    /// Two of the three spark, the third is the one: whatever is written on it. Fate 3 is an alarm clock.
    pub(super) fn wires(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 7.0;
        const SHORT: f32 = 3.0;
        match (d, e.act) {
            (Deal::Step(_), Act::Waits) => if self.nearest(e.at).1 < FROM {
                e.n[0] = e.odd(5, 3) as i16;
                // It has a voice, and half the time it lies.
                let says = if e.fate == 1 { (e.n[0] + 1) % 3 } else { e.n[0] } as usize;
                self.says(e, format!("HELLO. I AM A BOMB. CUT THE {} ONE. TRUST ME.", ["RED", "BLUE", "YELLOW"][says]));
                self.goes_to(e, Act::Begun);
            },
            (Deal::Step(dt), Act::Begun) => {
                let every = if e.t > FUSE - 8.0 { 0.4 } else { 1.0 };
                if (e.t / every).floor() > ((e.t - dt) / every).floor() { self.sounds(Cue::Beep, e.at) }
                if e.t > FUSE { self.goes_to(e, Act::Ends) }
            }
            (Deal::Used(_, n), Act::Waits | Act::Begun) => {
                let right = if e.act == Act::Waits { e.odd(5, 3) as i16 } else { e.n[0] };
                self.sounds(Cue::Click, e.at);
                if i16::from(n) == right { self.pays(e.at, 2, Rare::Fine, 120.0); self.closes(e, if e.fate == 1 { "HOW DID YOU KNOW? I LIED SO WELL." } else { "THANK YOU. I NEVER WANTED TO. TAKE WHAT IS INSIDE ME." }) } else { self.says(e, "WRONG ONE! WRONG ONE! RUN! I MEAN IT!"); self.goes_to(e, Act::Ends) }
            }
            (Deal::Step(_), Act::Ends) if e.t > SHORT => if e.fate == 3 {
                self.sounds(Cue::Phone, e.at);
                self.heard(e.at, 60.0);
                self.pays(e.at, 1, Rare::Good, 50.0);
                self.closes(e, "RRRING! SEVEN O'CLOCK! GOOD MORNING! ...IT WAS AN ALARM CLOCK.");
            } else {
                self.explode(e.at + Vec3::Y * 0.5, 6.5, 52.0 * crate::sim::foe::Foe::strength(level_at(xz(e.at))));
                self.spills(e.at, Stuff::Parts, 3);
                self.closes(e, "");
            },
            _ => {}
        }
    }

    /// `n[0]`, `n[1]`: tenths of a second each plate stays down yet; `n[2]`: tenths both have been.
    /// `n[3]`: two were on them at once.
    pub(super) fn two_plates(&mut self, e: &mut Encounter, d: Deal) {
        const ON: f32 = 1.5;
        /// Seconds a plate takes to come up: enough for somebody alone who runs.
        const STAYS: f32 = 3.4;
        const BOTH: f32 = 1.0;
        const TENTHS: f32 = 10.0;
        let Deal::Step(_) = d else { return };
        if !matches!(e.act, Act::Waits | Act::Begun) || !self.steps.is_multiple_of(6) { return }
        let ones = self.ones();
        let on = |g: &Self, at: Vec3| ones.iter().any(|o| !o.down && xz(o.at - at).length() < ON) || g.foes.iter().any(|f| f.alive() && xz(f.at - at).length() < ON) || g.cars.iter().any(|c| xz(c.at - at).length() < ON * 1.6);
        let mut held = [false; 2];
        for (k, h) in held.iter_mut().enumerate() {
            *h = on(self, e.spot(k));
            let was = e.n[k];
            e.n[k] = if *h { (STAYS * TENTHS) as i16 } else { (was - 1).max(0) };
            if (was == 0) != (e.n[k] == 0) { self.meets_changed = true; self.sounds(if *h { Cue::Click } else { Cue::Servo }, e.spot(k)) }
        }
        if held[0] && held[1] { e.n[3] = 1 }
        if e.act == Act::Waits && (held[0] || held[1]) { self.says(e, "SOMETHING HEAVY MOVES. ONE FINGER WIDE."); self.goes_to(e, Act::Begun) }
        e.n[2] = if e.n[0] > 0 && e.n[1] > 0 { e.n[2] + 1 } else { 0 };
        if f32::from(e.n[2]) < BOTH * TENTHS { return }
        let who = self.nearest(e.at).0.who;
        let least = if e.n[3] == 1 { Rare::Great } else { Rare::Fine };
        self.sounds(Cue::Vault, e.at);
        let at = e.at;
        match e.fate {
            0 => { self.pays(at, 2, least, 130.0); self.closes(e, "IT OPENS LIKE A HAND.") }
            1 => { self.lets_out(e, Kind::Warden, 1, at, who); self.pays(at, 1, least, 90.0); self.closes(e, "THE PLATES WERE NOT TO KEEP YOU OUT.") }
            _ => { self.tell(Tell::Feast { at }); self.pays(at, 1, least, 90.0); self.closes(e, "MUSIC. LIGHT. A LAID TABLE, UNDER THE GROUND. SOMEBODY WAS READY FOR IT.") }
        }
    }

    /// `n[0]`: far enough away. `n[1]`: tenths of a second until the bell.
    pub(super) fn ten_paces(&mut self, e: &mut Encounter, d: Deal) {
        const PACES: f32 = 8.5;
        const PATIENCE: f32 = 20.0;
        const HITS: f32 = 0.75;
        const PRIZE: f32 = 120.0;
        /// Metres from which he does not shoot after anybody any more.
        const LEFT: f32 = 42.0;
        // Whoever is down, gone or far away is no match for anybody.
        if let (Deal::Step(_), Act::Begun | Act::Turns) = (d, e.act) {
            let there = self.ones().into_iter().find(|o| Some(o.who) == e.who);
            if there.is_none_or(|o| o.down) { self.closes(e, "HE PUTS IT AWAY. \"NOT LIKE THIS,\" HE SAYS."); return }
            if there.is_some_and(|o| xz(o.at - e.at).length() > LEFT) { self.closes(e, "THAT IS MORE THAN TEN. HE COUNTS IT AS A NO."); return }
        }
        let quick = 1.5 - 0.06 * f32::from(level_at(xz(e.at)).min(10));
        match (d, e.act) {
            (Deal::Used(who, _), Act::Waits) => { e.who = Some(who); self.says(e, "GOOD. TURN ROUND. TEN PACES. WAIT FOR THE BELL."); self.goes_to(e, Act::Begun) }
            (Deal::Step(_), Act::Begun) => {
                let Some(who) = e.who else { return };
                let at = self.of(who);
                e.yaw = crate::sim::body::toward(xz(at - e.at));
                if e.n[0] == 0 {
                    if xz(at - e.at).length() > PACES { e.n = [1, 20 + e.odd(9, 40) as i16, 0, 0]; e.t = 0.0; self.says(e, "THAT WILL DO. STAND STILL."); self.meets_changed = true } else if e.t > PATIENCE { self.closes(e, "YOU ARE STILL HERE. I WILL PUT YOU DOWN AS A NO.") }
                    return;
                }
                // The third kind rings the bell for himself.
                let bell = f32::from(e.n[1]) / 10.0;
                if e.fate == 2 && e.t > bell - 0.5 && e.n[2] == 0 { e.n[2] = 1; self.says(e, "WHAT IS THAT BEHIND YOU?") }
                if e.t > bell { self.sounds(Cue::Bell, e.at); self.says(e, "DRAW!"); self.goes_to(e, Act::Turns) }
            }
            (Deal::Shot(who, ..), Act::Begun) if Some(who) == e.who => {
                self.closes(e, "BEFORE THE BELL! EVERYBODY SAW THAT! WELL. I SAW THAT!");
                let at = e.at;
                let f = self.lets_out(e, Kind::Rustler, 1, at, who);
                f.most *= 1.5;
                f.health = f.most;
            }
            (Deal::Shot(who, from, dir, far), Act::Turns) if Some(who) == e.who => {
                let (off, along) = passes(from, dir, far, e.at + Vec3::Y * 1.1);
                if off > HITS || along >= far - 0.05 && far < 6.0 { return }
                self.sounds(Cue::Clang, e.at);
                if e.fate == 1 { self.pays(e.at, 1, Rare::Fine, PRIZE); self.closes(e, "...IN THE HAT. ON PURPOSE? NO? IT WAS A GOOD HAT. TAKE THE GUN AS WELL.") } else { self.pays(e.at, 2, Rare::Fine, PRIZE); self.closes(e, "AH. THERE IT IS. FINALLY. THANK YOU.") }
            }
            (Deal::Step(_), Act::Turns) if e.t > if e.fate == 2 { quick * 0.75 } else { quick } => {
                let at = e.who.map_or(e.at, |w| self.of(w));
                self.sounds(Cue::Revolver, e.at);
                if e.fate == 1 { self.pays(e.at, 1, Rare::Good, 50.0); self.closes(e, "BANG. HE SHOT THE SKY. \"GO HOME,\" HE SAYS. \"YOU HAVE ONE.\"") } else { self.shoves(at, 1.0, 22.0, Vec3::ZERO); self.closes(e, "TOO SLOW. EVERYBODY IS, ONCE. COME BACK WHEN YOU ARE NOT.") }
            }
            _ => {}
        }
    }

    /// `n[0]`: which bell glows, or -1. `n[1]`: how many were given back. `n[2]`: how long the tune is.
    /// `n[3]`: how often it went wrong.
    pub(super) fn bells(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 6.0;
        const PATIENCE: f32 = 40.0;
        const LEAST: i16 = 3;
        match (d, e.act) {
            (Deal::Step(_), Act::Waits) => if self.nearest(e.at).1 < FROM {
                e.n = [-1, 0, LEAST + self.players() as i16 - 1 + e.odd(2, 2) as i16, 0];
                self.goes_to(e, Act::Begun);
            },
            (Deal::Step(dt), Act::Begun) => {
                let k = (e.t / STROKE).floor() as i16 - 1;
                if k >= e.n[2] { e.n[0] = -1; self.says(e, "NOW YOU."); self.goes_to(e, Act::Turns); return }
                if k >= 0 && k > ((e.t - dt) / STROKE).floor() as i16 - 1 { e.n[0] = bell_of(e, k) as i16; let n = e.n[0] as usize; self.sounds(BELLS[n], e.spot(n) + Vec3::Y); self.meets_changed = true }
            }
            (Deal::Used(who, n), Act::Turns) => {
                let k = usize::from(n) % 4;
                self.sounds(BELLS[k], e.spot(k) + Vec3::Y);
                e.n[0] = k as i16;
                if k == bell_of(e, e.n[1]) {
                    e.n[1] += 1;
                    if e.n[1] < e.n[2] { return }
                    match e.fate {
                        0 => { self.pays(e.at, 2, if e.n[2] > 4 { Rare::Great } else { Rare::Fine }, 110.0); self.closes(e, "IT RINGS BACK FROM UNDER THE GROUND. SOMETHING OPENS.") }
                        1 => { self.tell(Tell::Floats { at: e.at, seconds: 40.0 }); self.pays(e.at, 1, Rare::Good, 90.0); self.closes(e, "THE LAST NOTE DOES NOT COME DOWN. NEITHER DO YOU.") }
                        _ => { let many = e.n[2] as usize; for i in 0..many { let to = round(e.at, i as f32 * 1.7, 9.0); self.star(to) } self.thank(e.at, 90.0); self.closes(e, "SOMETHING UP THERE KNOWS THIS SONG. LOOK UP. STEP BACK.") }
                    }
                    return;
                }
                e.n[3] += 1;
                self.sounds(Cue::Miss, e.at);
                if e.n[3] >= 2 { self.heard(e.at, 70.0); self.comes_running(Kind::Husk, 2 + self.players(), e.at, who); self.closes(e, "WRONG AGAIN. THAT WAS THE OTHER TUNE. THAT ONE CALLS THEM.") } else { e.n[1] = 0; self.says(e, "NO. LISTEN. ONCE MORE."); self.goes_to(e, Act::Begun) }
            }
            (Deal::Step(_), Act::Turns) if e.t > PATIENCE => { e.n[0] = -1; self.closes(e, "THE BELLS HANG STILL. THEY HAVE TIME.") }
            _ => {}
        }
    }

    /// Fate 1 is a cheat, and the ball is up his sleeve; 2 pays double, for he has lost count himself.
    /// `n[0]`: who chose which; `n[2]`: rounds played.
    pub(super) fn cups(&mut self, e: &mut Encounter, d: Deal) {
        const PATIENCE: f32 = 20.0;
        match (d, e.act) {
            (Deal::Used(who, _), Act::Waits | Act::Ends) => { e.who = Some(who); self.says(e, "UNDER THIS ONE. YOU SEE IT? NOW YOU DON'T."); self.sounds(Cue::Coin, e.at); self.goes_to(e, Act::Begun) }
            (Deal::Step(dt), Act::Begun) => {
                let many = swaps(e).1.len() as f32;
                if e.t > SHOWN && ((e.t - SHOWN) / SWAP).floor() > ((e.t - dt - SHOWN) / SWAP).floor() { self.sounds(Cue::Whoosh, e.at) }
                if e.t > SHOWN + many * SWAP { self.says(e, "WELL? WHERE IS IT?"); self.goes_to(e, Act::Turns) }
            }
            (Deal::Used(who, n), Act::Turns) => {
                // Where it is now: after this the round is another, and so are its cups.
                let right = usize::from(n.max(1)) - 1 == ball(e);
                e.n[2] += 1;
                let again = |g: &mut Self, e: &mut Encounter, words: &str| if e.n[2] >= CUP_ROUNDS { g.closes(e, words) } else { g.says(e, words); g.goes_to(e, Act::Ends) };
                if n == 4 {
                    if e.fate == 1 { self.spills(e.at, Stuff::Token, 110); self.thank(e.at, 80.0); self.closes(e, "A BALL. AND ANOTHER BALL. AND AN ACE. ALL RIGHT! ALL RIGHT! TAKE IT!") } else { let at = e.spot(3); let f = self.lets_out(e, Kind::Magician, 0, at, who); f.health = f.most; self.closes(e, "THERE IS NOTHING UP MY SLEEVE. THERE WAS NEVER ANYTHING UP MY SLEEVE. OUTSIDE. NOW.") }
                    return;
                }
                match (e.fate, right) {
                    (1, _) => again(self, e, "NOT THERE EITHER? HOW STRANGE. THE HAND IS QUICKER THAN THE LENS."),
                    (0, true) => { self.spills(e.at, Stuff::Token, CUP_STAKE * 2 + 15); self.sounds(Cue::Good, e.at); again(self, e, "THERE IT IS! EVERY TIME, THERE IT IS!") }
                    (_, true) => { self.spills(e.at, Stuff::Token, CUP_STAKE * 4); self.sounds(Cue::Good, e.at); again(self, e, "IS IT? OH GOOD. I HAD NO IDEA. DOUBLE, THEN.") }
                    (_, false) => again(self, e, "AND THERE IT ISN'T. AGAIN? YOU WERE SO CLOSE."),
                }
            }
            (Deal::Step(_), Act::Turns | Act::Ends) if e.t > PATIENCE => self.closes(e, "NOBODY? THEN I PLAY AGAINST MYSELF. I ALWAYS LOSE."),
            _ => {}
        }
    }

    /// `n[0]`: the round. `n[1]`: which chairs are taken. `n[2]`: tenths of a second until it stops.
    /// `n[3]`: the players who sit, a bit for each.
    pub(super) fn chairs(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 9.0;
        /// Seconds after which each of the rivals has sat down.
        const RIVALS: f32 = 1.5;
        const AFTER: f32 = 0.45;
        let taken = |e: &Encounter| e.n[1].count_ones() as usize;
        let chairs = |e: &Encounter| e.spots.len();
        match (d, e.act) {
            (Deal::Used(who, _), Act::Waits) => { e.who = Some(who); self.says(e, "ROUND YOU GO! NOT TOO SLOW! WHEN IT STOPS, SIT!"); self.next_tune(e) }
            (Deal::Step(dt), Act::Begun) => {
                if (e.t / 0.8).floor() > ((e.t - dt) / 0.8).floor() { self.sounds(Cue::Pluck, e.at) }
                if e.t > f32::from(e.n[2]) / 10.0 { self.sounds(Cue::Reel, e.at); self.says(e, "..."); (e.n[1], e.n[3]) = (0, 0); self.goes_to(e, Act::Turns) }
            }
            (Deal::Used(who, n), Act::Turns) => {
                if e.n[3] & (1 << who) != 0 { return }
                (e.n[1], e.n[3]) = (e.n[1] | 1 << n, e.n[3] | 1 << who);
                self.sounds(Cue::Clap, e.spot(usize::from(n)));
            }
            (Deal::Step(_), Act::Turns) => {
                // One after another they sit, until no chair is left.
                let sit = (((e.t - RIVALS) / AFTER).floor() + 1.0).max(0.0) as usize;
                let want = (sit + e.n[3].count_ones() as usize).min(chairs(e));
                while taken(e) < want { let Some(free) = (0..chairs(e)).find(|n| e.n[1] & (1 << n) == 0) else { break }; e.n[1] |= 1 << free; self.sounds(Cue::WoodHit, e.spot(free)); self.meets_changed = true }
                if taken(e) < chairs(e) { return }
                let near = self.ones().iter().filter(|o| xz(o.at - e.at).length() < FROM * 1.5).count() as u32;
                if e.n[3] == 0 { self.spills(e.at, Stuff::Token, 8 + 12 * e.n[0] as u16); self.closes(e, "OUT! OUT! YOU'RE OUT! NEXT TIME BE A CHAIR SORT OF PERSON."); return }
                e.n[0] += 1;
                if e.n[0] < CHAIR_ROUNDS { e.spots.pop(); self.says(e, "ONE LESS! AND ROUND AGAIN!"); self.next_tune(e); return }
                let least = if near > 1 && e.n[3].count_ones() > 1 { Rare::Great } else { Rare::Fine };
                match e.fate {
                    0 => { self.pays(e.at, 2, least, 120.0); self.closes(e, "THE LAST CHAIR IS YOURS! AND THE PRIZE! AND THE CHAIR!") }
                    1 => { self.pays(e.at, 1, least, 90.0); for i in 0..3 { let at = round(e.at, i as f32 * 2.1, 3.4); let after = self.led_by(e); self.lets_out(e, Kind::Usher, 0, at, after); } self.closes(e, "THE OTHERS STAND UP. THEY DID NOT LIKE LOSING.") }
                    _ => { let at = e.at; self.tell(Tell::Feast { at }); self.pays(at, 1, least, 90.0); self.closes(e, "THEY CLAP. THEY CARRY YOU ROUND ONCE. SOMEBODY CUTS A CAKE.") }
                }
            }
            _ => {}
        }
    }
    fn next_tune(&mut self, e: &mut Encounter) {
        e.n[2] = 35 + e.odd(60 + e.n[0] as u32, 50) as i16;
        (e.n[1], e.n[3]) = (0, 0);
        self.goes_to(e, Act::Begun);
    }

    /// Three heads on sticks, each with something to say, and one spade.
    pub(super) fn liars(&mut self, e: &mut Encounter, d: Deal) {
        const FROM: f32 = 11.0;
        const ONE_AFTER_ANOTHER: f32 = 3.2;
        match (d, e.act) {
            (Deal::Step(dt), Act::Waits) => {
                if self.nearest(e.at).1 > FROM { if e.n[0] == 0 { e.t = 0.0 } return }
                if e.n[0] == 0 { (e.n[0], e.t) = (1, 0.0); self.says(e, "ONLY ONE OF US TELLS THE TRUTH. ONE SPADE. ONE HOLE."); return }
                let k = |t: f32| (t / ONE_AFTER_ANOTHER).floor() as usize;
                if k(e.t) > k(e.t - dt) { let n = (k(e.t) - 1) % 4; if n < 3 { let who = ["LEFT", "MIDDLE", "RIGHT"][n]; self.says_at(e.spot(n) + Vec3::Y * 1.9, format!("{who}: {}", liar_says(e, n).0)) } }
            }
            (Deal::Used(who, n), Act::Waits) => {
                self.sounds(Cue::Dig, e.spot(usize::from(n)));
                let at = e.spot(usize::from(n));
                if n == liar_says(e, 0).1 { self.pays(at, 2, Rare::Great, 130.0); self.closes(e, "TWO OF THEM SHOUT. ONE OF THEM SMILES.") } else { self.lets_out(e, Kind::Crawler, 1, at, who); self.spills(at, Stuff::Scrap, 5); self.closes(e, "THEY LAUGH SO HARD THAT ONE FALLS OFF ITS STICK.") }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exactly_one_head_tells_the_truth_and_only_in_one_place() {
        // What each says, as a question about where it is.
        let truths: [[fn(u8) -> bool; 3]; 4] = [
            [|k| k == 0, |k| k != 1, |k| k != 0],
            [|k| k == 1, |k| k != 1, |k| k != 2],
            [|k| k != 0, |k| k == 1, |k| k == 1],
            [|k| k != 1, |k| k == 2, |k| k != 2],
        ];
        for ((says, at), t) in RIDDLES.iter().zip(truths) {
            let ways: Vec<u8> = (0..3).filter(|k| t.iter().filter(|f| f(*k)).count() == 1).collect();
            assert_eq!(ways, [*at], "{says:?}");
        }
    }
}
