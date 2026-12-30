//! The maps that come with the game, each drawn by a recipe: one side is painted, the other
//! follows by turning it around, so that nobody is better off.

use crate::{
    data::Kind,
    land::{Land, Lay, Mood, Placed, Prop, Region, Rule, Spot, Then, When},
    rules::Mode,
};
use oz_core::rng::Rng;
use std::sync::{Arc, OnceLock};

/// A map in the list.
pub struct Built {
    pub land: Arc<Land>,
    pub mode: Mode,
}

/// A picture being painted, on both sides at once.
struct Draw {
    land: Land,
    /// Everything also happens half a turn around the middle.
    both: bool,
    rng: Rng,
}

impl Draw {
    fn new(name: &str, about: &str, wide: u16, tall: u16, mood: Mood, both: bool) -> Self {
        let mut land = Land::blank(wide, tall);
        land.level.fill(1);
        (land.name, land.about, land.mood) = (name.into(), about.into(), mood);
        let mut d = Self { land, both, rng: Rng::new(wide as u64 * 31 + tall as u64 + name.len() as u64 * 977) };
        // The land ends in the fault, raggedly.
        for i in 0..(wide + tall) as i32 * 2 {
            let (w, h) = (wide as i32, tall as i32);
            let (x, y) = if i < w { (i, 0) } else if i < w * 2 { (i - w, h - 1) } else if i < w * 2 + h { (0, i - w * 2) } else { (w - 1, i - w * 2 - h) };
            let deep = 1 + d.rng.below(3) as i32;
            for a in -deep..=deep {
                for b in -deep..=deep {
                    d.set(x + a, y + b, 0);
                }
            }
        }
        d
    }
    fn twice(&self, x: i32, y: i32) -> [Option<(i32, i32)>; 2] {
        [Some((x, y)), self.both.then_some((self.land.wide as i32 - 1 - x, self.land.tall as i32 - 1 - y))]
    }
    fn set(&mut self, x: i32, y: i32, level: u8) {
        for (x, y) in self.twice(x, y).into_iter().flatten() {
            if let Some(i) = self.land.index(x, y) {
                self.land.level[i] = level;
            }
        }
    }
    /// A rectangle with its corners cut.
    fn slab(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), level: u8) -> &mut Self {
        const CUT: i32 = 4;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (a, b) = ((x - x0).min(x1 - x), (y - y0).min(y1 - y));
                if a + b >= CUT || a.min(b) >= CUT {
                    self.set(x, y, level);
                }
            }
        }
        self
    }
    /// A round place with an uneven edge.
    fn blob(&mut self, (cx, cy): (i32, i32), r: f32, level: u8) -> &mut Self {
        let lobes = [self.rng.unit() * 6.3, self.rng.unit() * 6.3];
        let n = r as i32 + 3;
        for y in -n..=n {
            for x in -n..=n {
                let a = (y as f32).atan2(x as f32);
                let edge = r * (1.0 + 0.1 * (a * 3.0 + lobes[0]).sin() + 0.07 * (a * 5.0 + lobes[1]).sin());
                if ((x * x + y * y) as f32) < edge * edge {
                    self.set(cx + x, cy + y, level);
                }
            }
        }
        self
    }
    /// A crack from one place to another.
    fn crack(&mut self, a: (i32, i32), b: (i32, i32), wide: f32, level: u8) -> &mut Self {
        let far = (((b.0 - a.0).pow(2) + (b.1 - a.1).pow(2)) as f32).sqrt();
        let steps = (far / 2.0).max(1.0) as i32;
        for i in 0..=steps {
            let k = i as f32 / steps as f32;
            let p = (a.0 + ((b.0 - a.0) as f32 * k) as i32, a.1 + ((b.1 - a.1) as f32 * k) as i32);
            let r = wide * (0.85 + self.rng.unit() * 0.35);
            self.blob(p, r, level);
        }
        self
    }
    /// A way up or down: these tiles slope between what they touch.
    fn ramp(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) -> &mut Self {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for (x, y) in self.twice(x, y).into_iter().flatten() {
                    if let Some(i) = self.land.index(x, y) {
                        self.land.ramp[i] = true;
                        self.land.level[i] = self.land.level[i].max(1);
                    }
                }
            }
        }
        self
    }
    fn base(&mut self, at: (i32, i32), turn: u8, share: f32) -> &mut Self {
        for (n, (x, y)) in self.twice(at.0, at.1).into_iter().flatten().enumerate() {
            self.land.base((x as u16, y as u16), turn + n as u8 * 2, share);
        }
        self
    }
    fn start(&mut self, at: (i32, i32), turn: u8) -> &mut Self {
        self.base(at, turn, 1.0);
        for (x, y) in self.twice(at.0, at.1).into_iter().flatten() {
            self.land.starts.push((x as u16, y as u16));
        }
        self
    }
    fn prop(&mut self, p: Prop, at: (i32, i32)) {
        let s = p.size() as i32 - 1;
        for (n, (x, y)) in self.twice(at.0, at.1).into_iter().flatten().enumerate() {
            let (x, y) = if n == 1 { (x - s, y - s) } else { (x, y) };
            self.land.props.push((p, (x.max(0) as u16, y.max(0) as u16)));
        }
    }

    /// Grounds, and things that stand about where they are in nobody's way: along the cliffs.
    fn done(mut self) -> Arc<Land> {
        let (w, h) = (self.land.wide as i32, self.land.tall as i32);
        let seed = self.rng.below(9000) as f32;
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                // (The same on both sides, or they could be told apart.)
                let (a, b) = if self.both && (y > h / 2 || y == h / 2 && x > w / 2) { (w - 1 - x, h - 1 - y) } else { (x, y) };
                let n = wave(a as f32 * 0.09 + seed, b as f32 * 0.09) + 0.5 * wave(a as f32 * 0.21, b as f32 * 0.21 + seed);
                self.land.skin[i] = if n > 0.55 { 1 } else if n < -0.6 { 2 } else { 0 };
                if self.land.ramp[i] {
                    self.land.skin[i] = 3;
                }
            }
        }
        let lay = Lay::of(&self.land);
        let busy: Vec<(i32, i32)> = self.land.starts.iter().chain(self.land.regions.iter().map(|r| &r.at)).map(|s| (s.0 as i32, s.1 as i32)).collect();
        let ores: Vec<(i32, i32)> = self.land.ores.iter().map(|o| &o.0).chain(&self.land.vents).map(|s| (s.0 as i32, s.1 as i32)).collect();
        let apart = |all: &[(i32, i32)], x: i32, y: i32, r: i32| all.iter().all(|(a, b)| (a - x).pow(2) + (b - y).pow(2) > r * r);
        let tall_kind = match self.land.mood {
            Mood::Jungle => Prop::Tree,
            Mood::Frost => Prop::Spike,
            Mood::Ember => Prop::Spike,
            Mood::Dusk => Prop::Tree,
        };
        let mut put: Vec<(i32, i32)> = Vec::new();
        let last = if self.both { h / 2 } else { h - 4 };
        for y in 4..last {
            for x in 4..w - 4 {
                let at = |x: i32, y: i32| (y * w + x) as usize;
                if !lay.flat[at(x, y)] || !apart(&ores, x, y, 6) || !apart(&busy, x, y, 9) || !apart(&put, x, y, 2) {
                    continue;
                }
                let ramp = (-5..=5).any(|b| (-5..=5).any(|a| self.land.index(x + a, y + b).is_some_and(|i| self.land.ramp[i])));
                // One side against something that cannot be walked on, and much room on the other.
                let wall = [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().find(|(a, b)| lay.hard[at(x + a, y + b)]);
                let Some((a, b)) = wall.filter(|_| !ramp) else { continue };
                if (1..6).any(|n| self.land.index(x - a * n, y - b * n).is_none_or(|i| lay.hard[i])) {
                    continue;
                }
                let roll = self.rng.unit();
                let p = if roll < 0.05 { Prop::Rock } else if roll < 0.14 { tall_kind } else if roll < 0.16 { Prop::Lamp } else { continue };
                put.push((x, y));
                self.prop(p, (x, y));
            }
        }
        Arc::new(self.land)
    }
}

fn wave(x: f32, y: f32) -> f32 {
    (x * 1.7 + (y * 1.3).sin() * 1.4).sin() * (y * 1.9 + (x * 0.8).cos() * 1.2).cos()
}

/// All of them, made once.
pub fn all() -> &'static [Built] {
    static ALL: OnceLock<Vec<Built>> = OnceLock::new();
    ALL.get_or_init(|| {
        let b = |land, mode| Built { land, mode };
        vec![
            b(splitwater(), Mode::Battle),
            b(furnace(), Mode::Battle),
            b(stair(), Mode::Battle),
            b(hollows(), Mode::Battle),
            b(caravan(), Mode::Battle),
            b(great_fault(), Mode::Battle),
            b(last_light(), Mode::Holdout),
            b(first_night(), Mode::Story),
            b(ladder(), Mode::Story),
        ]
    })
}

fn splitwater() -> Arc<Land> {
    let mut d = Draw::new("SPLITWATER", "A SAFE SECOND BASE BELOW THE RAMP AND A HILL IN THE MIDDLE WORTH HOLDING.", 104, 104, Mood::Dusk, true);
    d.slab((4, 4), (36, 34), 2).ramp((27, 35), (33, 39)).start((17, 17), 0);
    d.base((17, 51), 0, 1.0).base((54, 15), 0, 1.0).base((15, 80), 3, 0.8);
    d.crack((36, 50), (33, 62), 3.2, 0).crack((40, 34), (46, 30), 2.6, 0);
    d.crack((30, 80), (44, 72), 3.0, 0);
    d.slab((43, 43), (60, 60), 2).ramp((38, 49), (42, 54));
    d.done()
}

fn furnace() -> Arc<Land> {
    let mut d = Draw::new("OLD FURNACE", "SHORT WAYS, TWO DOORS TO EVERY BASE. NOBODY GROWS OLD HERE.", 88, 88, Mood::Ember, true);
    d.slab((4, 4), (32, 32), 2).ramp((33, 20), (37, 26)).ramp((16, 33), (21, 37)).start((16, 16), 0);
    d.base((17, 53), 3, 1.0).base((56, 15), 1, 1.0);
    d.blob((44, 44), 6.5, 0);
    d.crack((30, 44), (33, 52), 2.4, 0);
    d.slab((58, 26), (68, 36), 2).ramp((53, 29), (57, 33));
    d.done()
}

fn stair() -> Arc<Land> {
    let mut d = Draw::new("THE LONG STAIR", "THREE STEPS FROM THE HIGH CAMPS DOWN TO THE ICE. WHOEVER STANDS ABOVE SEES FARTHER.", 124, 100, Mood::Frost, true);
    d.slab((4, 4), (60, 58), 2).slab((4, 4), (33, 32), 3);
    d.ramp((24, 33), (29, 37)).start((16, 16), 0);
    d.base((17, 47), 3, 1.0).base((48, 15), 0, 1.0);
    d.ramp((42, 59), (49, 63)).ramp((61, 26), (65, 33));
    d.base((17, 80), 3, 1.0).base((78, 15), 0, 0.8);
    d.crack((26, 66), (34, 72), 2.5, 0).crack((61, 48), (63, 51), 3.4, 0);
    d.done()
}

fn hollows() -> Arc<Land> {
    let mut d = Draw::new("TWIN HOLLOWS", "TWO AND TWO SHARE A CAMP WITH ONE DOOR. LIGHTS IN THE TREES. SOMETHING ELSE TOO.", 136, 120, Mood::Jungle, true);
    d.slab((4, 4), (40, 74), 2).start((17, 18), 0).start((17, 58), 3);
    d.ramp((41, 34), (46, 42));
    d.base((58, 18), 0, 1.0).base((52, 60), 3, 1.0).base((17, 98), 3, 1.0).base((92, 14), 0, 0.8);
    d.crack((62, 36), (66, 48), 3.6, 0).crack((40, 84), (54, 92), 3.0, 0);
    d.slab((60, 54), (75, 65), 2).ramp((65, 49), (70, 53));
    d.done()
}

fn caravan() -> Arc<Land> {
    let mut d = Draw::new("THE CARAVAN ROAD", "EACH ON A HILL OF THEIR OWN. HELP IS A LONG WALK AWAY, OR ONE NODE.", 144, 128, Mood::Dusk, true);
    d.slab((4, 4), (36, 34), 2).ramp((27, 35), (33, 39)).start((17, 17), 0);
    d.slab((4, 92), (36, 123), 2).ramp((37, 100), (41, 106)).start((17, 110), 3);
    d.base((17, 52), 0, 1.0).base((58, 112), 3, 1.0).base((58, 15), 0, 1.0).base((18, 78), 3, 0.8);
    d.crack((44, 40), (52, 52), 3.4, 0).crack((40, 84), (50, 78), 3.0, 0).crack((72, 24), (72, 36), 3.2, 0);
    d.slab((61, 56), (82, 71), 2).ramp((56, 61), (60, 67));
    d.done()
}

fn great_fault() -> Arc<Land> {
    let mut d = Draw::new("THE GREAT FAULT", "THREE AGAINST THREE ACROSS THE CRACK THAT STARTED IT ALL. THREE BRIDGES, AND NEVER ENOUGH EYES.", 168, 152, Mood::Ember, true);
    d.slab((4, 4), (38, 146), 2);
    d.start((18, 18), 0).start((18, 74), 3).start((18, 130), 3);
    d.ramp((39, 40), (44, 48)).ramp((39, 98), (44, 106));
    d.base((56, 20), 0, 1.0).base((58, 74), 3, 1.0).base((56, 132), 3, 1.0);
    d.crack((84, 12), (84, 26), 4.0, 0).crack((84, 44), (83, 63), 4.6, 0);
    d.slab((78, 70), (89, 81), 2).ramp((73, 73), (77, 78));
    d.crack((48, 54), (58, 58), 2.8, 0).crack((48, 92), (60, 90), 2.8, 0);
    d.done()
}

fn last_light() -> Arc<Land> {
    let mut d = Draw::new("LAST LIGHT", "EVERY LAMP FOR A HUNDRED MILES IS OUT BUT YOURS. FIFTEEN WAVES TOGETHER.", 120, 120, Mood::Ember, false);
    d.slab((28, 28), (91, 91), 2);
    for (a, b) in [((55, 92), (64, 97)), ((55, 22), (64, 27)), ((22, 55), (27, 64)), ((92, 55), (97, 64))] {
        d.ramp(a, b);
    }
    d.start((42, 42), 0).start((77, 77), 2).start((77, 42), 1).start((42, 77), 3);
    d.base((16, 16), 0, 1.3).base((103, 103), 2, 1.3).base((103, 16), 1, 1.3).base((16, 103), 3, 1.3);
    for at in [(60, 10), (60, 109), (10, 60), (109, 60)] {
        d.land.regions.push(Region { at, reach: 6 });
    }
    d.done()
}

fn first_night() -> Arc<Land> {
    let mut d = Draw::new("THE FIRST NIGHT", "ALONE OR WITH A FRIEND: KEEP THE LIGHTS ON FOR NINE MINUTES. THEN HELP COMES.", 88, 88, Mood::Dusk, false);
    d.slab((22, 22), (65, 58), 2).ramp((38, 59), (48, 64)).ramp((66, 34), (70, 41));
    d.start((36, 34), 0).start((54, 34), 1);
    d.base((18, 74), 3, 1.2);
    for at in [(44, 80), (80, 38), (80, 80)] {
        d.land.regions.push(Region { at, reach: 5 });
    }
    d.land.regions.push(Region { at: (44, 46), reach: 5 });
    let spawn = |kind, count, region| Then::Spawn { kind, count, owner: 6, region, angry: true };
    let say = |s: &str| Then::Say(s.into());
    let mut rule = |when, then: Vec<Then>| d.land.rules.push(Rule { when, then });
    rule(When::At(3), vec![say("THEY COME WHEN IT IS DARK. BUILD.")]);
    rule(When::At(100), vec![say("SOMETHING MOVES IN THE SOUTH"), Then::Show(0), spawn(Kind::Crawler, 6, 0)]);
    rule(When::At(170), vec![say("AND IN THE EAST"), Then::Show(1), spawn(Kind::Crawler, 8, 1)]);
    rule(When::At(240), vec![spawn(Kind::Crawler, 10, 0), spawn(Kind::Husk, 3, 0)]);
    rule(When::At(300), vec![say("THERE ARE WINGS IN THE DUST"), spawn(Kind::Broodling, 5, 2), spawn(Kind::Crawler, 8, 1)]);
    rule(When::At(370), vec![spawn(Kind::Crawler, 14, 0), spawn(Kind::Husk, 5, 1)]);
    rule(When::At(430), vec![say("THE GROUND SHAKES"), Then::Show(0), spawn(Kind::Colossus, 1, 0), spawn(Kind::Crawler, 10, 0)]);
    rule(When::At(490), vec![say("ONE MORE MINUTE"), spawn(Kind::Crawler, 16, 1), spawn(Kind::Husk, 6, 0), spawn(Kind::Broodling, 6, 2)]);
    rule(When::At(540), vec![say("ENGINES. ONES YOU KNOW."), Then::Spawn { kind: Kind::Titan, count: 2, owner: 0, region: 3, angry: false }]);
    rule(When::At(546), vec![Then::Win]);
    d.done()
}

fn ladder() -> Arc<Land> {
    let mut d = Draw::new("DOWN THE LADDER", "NINE MACHINES, NO BASE, AND ONE WAY THROUGH. BRING ANYONE YOU FIND.", 120, 72, Mood::Frost, false);
    d.slab((5, 5), (26, 30), 3).ramp((27, 14), (32, 20));
    d.slab((33, 5), (58, 40), 2).ramp((44, 41), (50, 45));
    d.crack((30, 30), (30, 62), 5.0, 0).crack((60, 8), (64, 40), 3.6, 0);
    d.crack((76, 66), (78, 40), 3.8, 0).slab((84, 22), (114, 48), 2).ramp((79, 28), (83, 34));
    d.crack((90, 54), (112, 56), 2.6, 0);
    let put = |d: &mut Draw, kind, owner, at: Spot| d.land.placed.push(Placed { kind, owner, at });
    for (i, k) in [Kind::Bulwark, Kind::Bulwark, Kind::Pike, Kind::Pike, Kind::Pike, Kind::Pike, Kind::Fieldhand, Kind::Longbore, Kind::Wasp].into_iter().enumerate() {
        put(&mut d, k, 0, (12 + (i % 3) as u16 * 2, 14 + (i / 3) as u16 * 2));
    }
    for (k, at) in [
        (Kind::Crawler, (40, 14)), (Kind::Crawler, (42, 16)), (Kind::Crawler, (44, 13)), (Kind::Husk, (50, 24)), (Kind::Crawler, (52, 26)), (Kind::Crawler, (48, 26)), (Kind::Husk, (46, 52)), (Kind::Husk, (50, 55)), (Kind::Crawler, (52, 52)), (Kind::Crawler, (54, 54)),
        (Kind::Crawler, (66, 58)), (Kind::Crawler, (68, 56)), (Kind::Broodling, (70, 30)), (Kind::Broodling, (72, 26)), (Kind::Husk, (72, 22)), (Kind::Husk, (70, 18)), (Kind::Crawler, (74, 24)), (Kind::Crawler, (76, 28)), (Kind::Colossus, (102, 36)),
    ] {
        put(&mut d, k, 6, at);
    }
    for (at, reach) in [((40, 58), 5), ((68, 50), 6), ((92, 30), 6), ((109, 42), 4), ((14, 16), 5)] {
        d.land.regions.push(Region { at, reach });
    }
    let say = |s: &str| Then::Say(s.into());
    let mut rule = |when, then: Vec<Then>| d.land.rules.push(Rule { when, then });
    rule(When::At(2), vec![say("THE LIFT IS GONE. THERE IS A LIGHT IN THE EAST. WALK.")]);
    rule(When::Enters(0, 0), vec![say("TWO HOWITZER CREWS, STILL WARM. THEY ARE YOURS."), Then::Spawn { kind: Kind::Howitzer, count: 2, owner: 0, region: 0, angry: false }]);
    rule(When::Enters(0, 1), vec![say("BEHIND YOU"), Then::Spawn { kind: Kind::Crawler, count: 10, owner: 6, region: 0, angry: false }, Then::Spawn { kind: Kind::Pike, count: 5, owner: 0, region: 1, angry: false }]);
    rule(When::Enters(0, 2), vec![say("IT HAS BEEN WAITING FOR THE LIGHT TO COME TO IT"), Then::Show(3), Then::Spawn { kind: Kind::Titan, count: 1, owner: 0, region: 2, angry: false }]);
    rule(When::Lost(6, Kind::Colossus), vec![say("NOW THE LAST STEPS")]);
    rule(When::Enters(0, 3), vec![say("NOBODY IS LEFT BELOW"), Then::Win]);
    let mut land = (*d.done()).clone();
    // (Nobody builds here: the first machines are all there is.)
    land.starts.clear();
    Arc::new(land)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{land::middle, path::Paths, world::World};

    /// Every map can be started, and every start and base can be reached from every other.
    #[test]
    fn maps_are_whole() {
        for m in all() {
            let land = &m.land;
            assert_eq!(land.trouble(), None, "{}", land.name);
            assert_eq!(Land::read(&land.write()).as_ref(), Some(&**land), "{}", land.name);
            let mut paths = Paths::new(&Lay::of(land));
            let w = World::new(land.clone(), &[], 1, m.mode);
            let from = land.starts.first().map_or(land.placed.first().map(|p| middle(p.at)), |s| Some(middle(*s))).unwrap();
            for s in land.starts.iter().chain(&w.sites).chain(land.regions.iter().map(|r| &r.at)) {
                assert!(paths.length(from, middle(*s)).is_some(), "{}: no way to {s:?}", land.name);
            }
            let fields = land.ores.len() / 8;
            assert_eq!(w.sites.len(), fields, "{}: places for headquarters", land.name);
            for s in &land.starts {
                assert!(w.sites.iter().any(|t| middle(*t).distance(middle(*s)) < 2.5), "{}: {s:?} is not the best place for its ore", land.name);
            }
        }
    }
}
