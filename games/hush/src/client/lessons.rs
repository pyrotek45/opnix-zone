//! Said once, when it would help: one thing at a time, until it has been done.

use super::options::{Options, Set};
use crate::{
    data::gear::{Slot, Use, What},
    sim::{game::Game, hero::Do, menu::Tab},
};

struct Lesson {
    title: &'static str,
    /// Buttons are named as in [`crate::data::help`].
    text: &'static str,
    when: fn(&Game, &Seen) -> bool,
    done: fn(&Game, &Seen) -> bool,
}

/// What has been noticed since this one was put up, and a little from before.
#[derive(Default)]
struct Seen {
    from: f32,
    ran: f32,
    book: Option<Tab>,
    used: bool,
    pinged: bool,
    pitch: f32,
    turned: f32,
    struck: u32,
}

/// The nearest that has noticed one.
fn hunter(g: &Game) -> Option<f32> {
    g.foes.iter().filter(|f| f.awake() && f.shows()).map(|f| f.at.distance(g.body.at)).min_by(f32::total_cmp)
}
fn fight(g: &Game, within: f32) -> bool {
    !g.in_town() && hunter(g).is_some_and(|d| d < within)
}
fn coming(g: &Game) -> bool {
    g.foes.iter().any(|f| matches!(f.state, crate::sim::foe::State::Wind { .. }) && f.at.distance(g.body.at) < 5.0)
}
fn opens(tab: Tab) -> impl Fn(&Seen) -> bool {
    move |s| s.book == Some(tab)
}

const LESSONS: [Lesson; 24] = [
    Lesson { title: "WALK", text: "{walk} TO WALK, {look} TO LOOK.", when: |_, _| true, done: |g, s| g.body.walked > s.from + 5.0 && s.turned > 0.4 },
    Lesson { title: "GET SOMEBODY UP", text: "STAND BY THEM AND HOLD {act}.", when: |g, _| g.others.iter().any(|o| o.down.is_some()), done: |g, _| g.others.iter().all(|o| o.down.is_none()) },
    Lesson { title: "DODGE", text: "THE MARK OVER ITS HEAD CLOSES AS THE BLOW COMES. {dodge} JUST BEFORE IT SHUTS.", when: |g, _| coming(g), done: |g, _| matches!(g.body.now, Do::Dodge { .. }) },
    Lesson { title: "STRIKE", text: "{light} TO STRIKE. KEEP GOING FOR A STRING; THE LAST ONE IS THE BEST.", when: |g, _| fight(g, 6.0) && g.save.arm().is_none_or(|a| !shoots(a)), done: |_, s| s.struck >= 3 },
    Lesson { title: "SHOOT", text: "WHAT YOU LOOSE GOES WHERE THE MARK IS. LOOK DOWN AT WHAT IS LOW. {light} TO SHOOT.", when: |g, _| fight(g, 18.0) && g.save.arm().is_some_and(shoots), done: |_, s| s.struck >= 3 },
    Lesson { title: "DRINK", text: "{item} DRINKS A TONIC. {item_next} CHANGES WHAT IS READY.", when: |g, _| g.body.life < g.body.max_life * 0.55 && g.save.count(Use::Tonic) > 0, done: |g, _| matches!(g.body.now, Do::Drink { .. }) },
    Lesson { title: "BREATH", text: "THE WHITE BAR IS BREATH. BLOWS, DODGES AND RUNNING SHARE IT. HOLD STILL A MOMENT AND IT COMES BACK.", when: |g, _| g.body.breath < g.body.max_breath * 0.2, done: |g, _| g.body.breath > g.body.max_breath * 0.8 },
    Lesson { title: "BLOCK", text: "HOLD {block} TO BLOCK. RAISE IT JUST BEFORE THE BLOW AND IT COSTS YOU NOTHING.", when: |g, _| fight(g, 7.0) && g.save.other_hand() == Some(What::Worn(Slot::Shield)), done: |g, _| g.body.blocking },
    Lesson { title: "CAST", text: "{cast} CASTS. {spell_back} {spell_next} CHOOSES THE SPELL. THE BLUE BAR PAYS FOR IT.", when: |g, _| fight(g, 14.0) && g.save.ready_spell().is_some_and(|s| g.spell_cost(s) <= g.body.spirit), done: |g, _| matches!(g.body.now, Do::Cast { .. }) },
    Lesson { title: "A HEAVY BLOW", text: "{heavy} IS SLOW AND BREAKS STANCES. WHAT REELS TAKES NEARLY TWICE THE HARM.", when: |g, _| fight(g, 5.0), done: |g, _| matches!(g.body.now, Do::Strike { heavy: true, .. }) },
    Lesson { title: "LOCK ON", text: "{lock} KEEPS YOUR EYES ON ONE OF THEM. AGAIN TO LET GO.", when: |g, _| fight(g, 12.0), done: |g, _| g.body.lock.is_some() },
    Lesson { title: "THE OTHER WEAPON", text: "{swap} CHANGES HANDS. RIGHT AFTER A BLOW LANDS, IT COMES ROUND SWINGING.", when: |g, _| fight(g, 6.0) && g.save.hands[usize::from(g.save.hand ^ 1) % 2].is_some(), done: |g, _| g.body.swapped < 0.3 },
    Lesson { title: "USE THINGS", text: "{act} OPENS, SPEAKS, PULLS AND PICKS UP.", when: |g, _| g.prompt().is_some_and(|(_, w)| !w.is_empty()), done: |_, s| s.used },
    Lesson { title: "RUN", text: "{sprint} TO RUN. DOWN BELOW IT COSTS A LITTLE BREATH.", when: |g, _| g.body.walked > 14.0 && !fight(g, 12.0), done: |_, s| s.ran > 0.8 },
    Lesson { title: "WHERE TO GO", text: "THE LINE AT THE TOP LEFT SAYS WHAT IS NEXT. {map} SHOWS THE MAP.", when: |g, _| g.body.walked > 40.0 && !fight(g, 15.0), done: |_, s| opens(Tab::Map)(s) },
    Lesson { title: "SOMETHING NEW", text: "{pack} OPENS YOUR PACK. THE FIGURE THERE WEARS WHAT YOU PUT ON.", when: |g, _| g.save.pack.iter().any(|t| t.fresh) && !fight(g, 15.0), done: |_, s| s.book.is_some() },
    Lesson { title: "A POINT TO SPEND", text: "{pack}, THEN THE PAGE OF SKILLS. LEARN SOMETHING.", when: |g, _| g.save.points > 0 && g.save.level > 1 && !fight(g, 15.0), done: |_, s| opens(Tab::Skills)(s) },
    Lesson { title: "THE LAMP", text: "LAMP OIL FILLS IT: {item_next} TO FIND IT, {item} TO POUR. {lamp} PUTS THE LAMP OUT AND SAVES WHAT IS LEFT.", when: |g, _| !g.in_town() && g.save.oil < 0.25 && !fight(g, 15.0), done: |g, _| g.save.oil > 0.4 },
    Lesson { title: "TOO MUCH TO CARRY", text: "{pause}, UP TO THE TOWN: SELL WHAT YOU HAVE. YOUR PLACE HERE IS KEPT FOR ALL OF YOU.", when: |g, _| g.vigil.is_none() && !g.in_town() && g.save.pack.len() + 3 >= g.save.room() && !fight(g, 15.0), done: |g, _| g.in_town() },
    Lesson { title: "POINT", text: "{ping} POINTS AT WHAT YOU ARE LOOKING AT, FOR ALL OF YOU. {say} SAYS SOMETHING. GIVE AND TRADE FROM {pause}, FRIENDS.", when: |g, _| !g.others.is_empty() && !fight(g, 15.0), done: |_, s| s.pinged },
    Lesson { title: "YOUR ART", text: "IT IS FULL. {art}: THE ONE GREAT THING YOUR CALLING CAN DO.", when: |g, _| g.art_ready() && fight(g, 9.0), done: |g, _| matches!(g.body.now, Do::Art { .. }) },
    Lesson { title: "FORGOT SOMETHING?", text: "{pause}, HOW TO PLAY. EVERYTHING IS WRITTEN DOWN THERE.", when: |g, _| g.body.walked > 160.0 && !fight(g, 15.0), done: |g, _| g.paused() },
    Lesson { title: "A HAND, HOLDING THINGS", text: "NEAR WHERE YOU COME IN, ONE COMES UP OUT OF THE STONE. TAKE ONE OF THE THREE: IT LASTS UNTIL YOU GO DOWN AFRESH.", when: |g, _| hand(g), done: |g, _| g.has_been_given() },
    Lesson { title: "IT SHOWS YOU WHERE", text: "STEP OUT OF WHAT IS LIT ON THE FLOOR BEFORE IT FILLS. {dodge} THROUGH A RING AS IT REACHES YOU, OR STAND BEHIND A PILLAR. A SHIELD IS NO USE.", when: |g, _| !g.perils.is_empty(), done: |g, _| g.perils.is_empty() && !g.foes.iter().any(|f| matches!(f.state, crate::sim::foe::State::Feat { .. })) },
];

fn hand(g: &Game) -> bool {
    !g.has_been_given() && !fight(g, 12.0) && g.floor.props.iter().any(|p| p.prop == crate::sim::map::Prop::Hand && p.at.distance(g.body.at) < 9.0)
}

fn shoots(arm: &crate::data::gear::Thing) -> bool {
    matches!(arm.what, What::Arm(w) if w.facts().shot > 0.0)
}

#[derive(Default)]
pub struct Lessons {
    now: Option<usize>,
    age: f32,
    /// Since it was done.
    well: Option<f32>,
    quiet: f32,
    seen: Seen,
    look: (f32, f32),
    blow: bool,
}

/// How long one stays if nobody does what it says.
const STAYS: f32 = 16.0;
const FIRST: f32 = 2.5;

impl Lessons {
    /// Once a picture. Says whether something was learned, and is to be written down.
    pub fn step(&mut self, game: &Game, o: &mut Options, used: bool, pinged: bool, dt: f32) -> bool {
        if !o.on(Set::Teach) {
            // Turned off and on again, they are all told again.
            let had = o.taught != 0;
            (o.taught, self.now) = (0, None);
            return had;
        }
        let b = &game.body;
        let s = &mut self.seen;
        s.book = if game.paused() { game.book() } else { None };
        s.used |= used;
        s.pinged |= pinged;
        s.turned += (b.yaw - self.look.0).abs().min(0.2) + (b.pitch - self.look.1).abs().min(0.2);
        s.pitch = b.pitch;
        self.look = (b.yaw, b.pitch);
        let blow = matches!(b.now, Do::Strike { landed: true, .. });
        s.struck += u32::from(blow && !self.blow);
        self.blow = blow;
        if b.pace.length() > crate::sim::hero::WALK * 1.2 && !matches!(b.now, Do::Dodge { .. }) {
            s.ran += dt;
        }
        let busy = game.dying.is_some() || game.down.is_some();
        if let Some(i) = self.now {
            self.age += if game.paused() { 0.0 } else { dt };
            if self.well.is_none() && ((LESSONS[i].done)(game, &self.seen) || self.age > STAYS) {
                self.well = Some(if self.age > STAYS { 0.9 } else { 0.0 });
                o.taught |= 1 << i;
                return true;
            }
            if let Some(t) = &mut self.well {
                *t += dt;
                if *t > 1.3 {
                    (self.now, self.well, self.quiet) = (None, None, 0.0);
                }
            }
            return false;
        }
        self.quiet += dt;
        if busy || game.paused() || self.quiet < FIRST {
            return false;
        }
        let next = LESSONS.iter().enumerate().position(|(i, l)| o.taught & (1 << i) == 0 && (l.when)(game, &self.seen));
        if let Some(i) = next {
            (self.now, self.age, self.well) = (Some(i), 0.0, None);
            self.seen = Seen { from: b.walked, ..Seen::default() };
        }
        false
    }

    /// Its name, what it says, how much of it is there to see, and whether it was done.
    pub fn shown(&self) -> Option<(&'static str, &'static str, f32, bool)> {
        let l = &LESSONS[self.now?];
        let gone = self.well.map_or(1.0, |t| ((1.3 - t) * 2.5).clamp(0.0, 1.0));
        Some((l.title, l.text, (self.age * 4.0).min(1.0) * gone, self.well.is_some() && self.age <= STAYS))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::options::name_buttons;
    use oz_input::hands::Devices;

    #[test]
    fn every_button_that_is_named_is_a_button() {
        let (o, d) = (Options::default(), Devices::default());
        let help = crate::data::help::HELP.iter().flat_map(|t| t.lines.iter().map(|l| l.0));
        for text in LESSONS.iter().map(|l| l.text).chain(help) {
            let said = name_buttons(text, &o, &d);
            assert!(!said.contains(['{', '}']), "{said}");
        }
    }
}
