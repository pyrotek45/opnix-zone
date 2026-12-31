//! What is not a fight: things to open, ring, read and pick up, people to speak with,
//! errands, guardians falling, and falling oneself.

use super::{
    far::Want,
    build,
    game::{Field, Friend, Fx, Game, Loot, STEP, Snd, Target},
    hero::{Hit, Taken},
    map::{AROUND, Floor, Placed, Prop, Snare, Tile, toward},
    menu::{Page, Tab, Then},
    save::{LEAST_LIFE, usual_harm, usual_life},
};
use crate::data::{
    arms::Element,
    deeds,
    charms, gear,
    events::{Cost, EVENTS, Gift},
    foes::{Kind, Missile},
    gear::{Use, What},
    magic::Spell,
    perks::Perk,
    quests::{Goal, Pay, Quest},
    regions::{self, REGIONS},
    story::{self, Act, Ending, Who},
};
use glam::{IVec2, Vec2};

pub use regions::BARN;

/// Metres within which [`Perk::Halo`] burns.
const HALO: f32 = 3.0;

impl Prop {
    /// Nothing more to be done with it.
    pub fn quiet(self, used: bool) -> bool {
        match self {
            Prop::Watcher => used,
            Prop::Snare(_) | Prop::Lamp | Prop::Bones | Prop::Stall | Prop::Key | Prop::Barrel | Prop::Urn | Prop::Brazier => true,
            Prop::Tablet(..) | Prop::Person(_) | Prop::Grave | Prop::Bell(_) | Prop::Chime(_) => false,
            _ => used,
        }
    }

    /// How wide it is to whoever walks into it.
    pub fn bulk(self, used: bool) -> Option<f32> {
        Some(match self {
            Prop::Chest { .. } | Prop::Casket(_) => 0.45,
            Prop::Chime(_) => 0.22,
            Prop::Taper => 0.2,
            Prop::Urn | Prop::Barrel if used => return None,
            Prop::Urn => 0.25,
            Prop::Barrel => 0.38,
            Prop::Spring => 0.75,
            Prop::Well => 1.7,
            Prop::Down | Prop::Aside(_) | Prop::Up => 1.25,
            Prop::Tablet(..) | Prop::Grave | Prop::Board => 0.4,
            Prop::Person(_) => 0.4,
            Prop::Stall => 0.8,
            Prop::Bed | Prop::SmallBed => 0.6,
            Prop::Bell(_) | Prop::Heartbell | Prop::Event(_) => 0.6,
            Prop::Mouth(_) => 0.5,
            Prop::Watcher | Prop::Brazier => 0.35,
            Prop::Hand => 0.2,
            _ => return None,
        })
    }
}

impl Game {
    pub(super) fn prop_words(&self, i: usize) -> String {
        let p = self.floor.props[i];
        match p.prop {
            Prop::Chest { .. } => "OPEN".into(),
            Prop::Casket(_) => "A BOX, HELD SHUT".into(),
            Prop::Chime(n) => ["RING THE LOW BELL", "RING THE MIDDLE BELL", "RING THE HIGH BELL"][usize::from(n) % 3].into(),
            Prop::Taper => "LIGHT IT".into(),
            Prop::Lever => "PULL".into(),
            Prop::Bell(_) if p.used => "LISTEN".into(),
            Prop::Bell(_) => "RING".into(),
            Prop::Heartbell => "RING THE HEART-BELL".into(),
            Prop::Spring => "DRINK".into(),
            Prop::Tablet(..) | Prop::Grave => "READ".into(),
            Prop::Down if self.is_gathering() => "BEGIN THE VIGIL".into(),
            Prop::Down if self.in_camp() => format!("DOWN TO LEVEL {}", self.vigil_level().unwrap_or(0) + 1),
            Prop::Down if self.vigil.is_some() => "ON TO THE CAMP".into(),
            Prop::Down => if regions::is_aside(self.floor.number).is_some() && self.floor.hall.is_some() { "BACK TO THE STAIR".into() } else { "GO DOWN".into() },
            Prop::Aside(k) => format!("ANOTHER WAY DOWN: {}", REGIONS[(regions::COUNT + usize::from(k)) % REGIONS.len()].name),
            Prop::Up => "UP, AND HOME".into(),
            Prop::Portal => if self.in_town() { "STEP THROUGH, BACK DOWN" } else { "STEP THROUGH, TO THE TOWN" }.into(),
            Prop::Person(who) => format!("SPEAK WITH {}", who.name().split(',').next().unwrap_or("")),
            Prop::Event(e) => EVENTS[usize::from(e) % EVENTS.len()].name.into(),
            Prop::Bed => "SLEEP".into(),
            Prop::Quest(_) => "TAKE IT".into(),
            Prop::Left(n) => self.floor.left.get(usize::from(n)).map_or(String::new(), |l| format!("TAKE {}", l.name())),
            Prop::Well => "THE WELL".into(),
            Prop::Hatch => "LIFT THE HATCH".into(),
            Prop::Board => "THE BOARD".into(),
            Prop::SmallBed => "THE SMALL BED".into(),
            Prop::Hand => "SEE WHAT IT HOLDS OUT".into(),
            Prop::Mouth(_) => "HEAR WHAT IT ASKS".into(),
            Prop::Watcher => "TURN IT".into(),
            Prop::Leaf(_) => "PICK UP THE LEAF".into(),
            _ => String::new(),
        }
    }

    /// Uses whatever is ahead.
    pub(super) fn act(&mut self) {
        let Some((target, _)) = self.prompt() else { return };
        if self.away {
            // Only a page to read: nothing to ask for.
            let reads = |p: Prop| matches!(p, Prop::Board | Prop::Grave | Prop::SmallBed | Prop::Well | Prop::Event(_) | Prop::Bed | Prop::Hand | Prop::Mouth(_));
            match target {
                Target::Prop(i) if reads(self.floor.props[i].prop) => return self.act_prop(i),
                Target::Tile(cell) if self.floor.tile(cell) == Tile::Open && self.in_the_way(cell) => {}
                Target::Tile(cell) if matches!(self.floor.tile(cell), Tile::Door | Tile::Open) => self.wants.push(Want::Door(cell, self.floor.tile(cell) == Tile::Door)),
                Target::Tile(cell) if self.floor.tile(cell) == Tile::Hidden => {}
                _ => return self.wants.push(Want::Act(target)),
            }
        }
        self.act_on(target);
    }

    /// Does to it whatever is done to such a thing, from however far away.
    pub fn act_on(&mut self, target: Target) {
        match target {
            Target::Tile(cell) => self.act_tile(cell),
            Target::Prop(i) => self.act_prop(i),
        }
    }

    fn act_tile(&mut self, cell: IVec2) {
        let at = Floor::middle(cell);
        match self.floor.tile(cell) {
            Tile::Door => {
                self.floor.set(cell, Tile::Open);
                self.sound_at(Snd::Door, at);
            }
            // Nobody has a door shut on them: they would be thrown out of it.
            Tile::Open if self.in_the_way(cell) => return self.sound(Snd::Deny),
            Tile::Open => {
                self.floor.set(cell, Tile::Door);
                self.sound_at(Snd::Door, at);
            }
            Tile::Locked if self.keys > 0 => {
                self.keys -= 1;
                self.floor.set(cell, Tile::Open);
                self.sound_at(Snd::Chest, at);
            }
            Tile::Locked | Tile::Gate => self.sound(Snd::Locked),
            Tile::Hidden => self.open_hidden(cell),
            _ => return,
        }
        self.flow_from = IVec2::MIN;
        self.fx.push(Fx::Changed);
    }

    /// Whether someone is in a doorway, or about to be: friends are seen a little late, so
    /// they are given more room.
    fn in_the_way(&self, cell: IVec2) -> bool {
        let low = cell.as_vec2() * super::map::CELL;
        let gap = |at: Vec2| at.distance(at.clamp(low, low + super::map::CELL));
        gap(self.body.at) < 0.1 || self.others.iter().any(|o| gap(o.body.at) < 1.3) || self.foes.iter().any(|f| f.solid() && gap(f.at) < f.wide())
    }

    pub(super) fn open_hidden(&mut self, cell: IVec2) {
        self.floor.set(cell, Tile::Open);
        self.drafts.retain(|c| *c != cell);
        let at = Floor::middle(cell);
        self.sound_at(Snd::Secret, at);
        self.fx.push(Fx::Chips { at, high: 1.3, element: Element::None, many: 26, from: Vec2::ZERO });
        self.fx.push(Fx::Changed);
        if self.away {
            self.flow_from = IVec2::MIN;
            return self.wants.push(Want::Found(cell));
        }
        self.banner("", "THE WALL WAS NOT A WALL.");
        self.flow_from = IVec2::MIN;
        let lesson = 25.0 * self.level();
        self.teach(lesson);
    }

    fn use_up(&mut self, i: usize) {
        self.floor.props[i].used = true;
        self.fx.push(Fx::Changed);
    }

    fn act_prop(&mut self, i: usize) {
        let Placed { prop, at, .. } = self.floor.props[i];
        match prop {
            Prop::Casket(n) => {
                self.sound(Snd::Talk);
                self.say_text("A BOX", super::riddle::verse(n), Then::Nothing);
            }
            Prop::Chime(note) => self.ring_chime(i, note),
            Prop::Taper => self.light_taper(i),
            Prop::Watcher => self.turn_watcher(i),
            Prop::Hand => {
                self.sound(Snd::Talk);
                let three = self.held_out();
                self.open(Page::Boon(three));
            }
            Prop::Mouth(riddle) => {
                self.sound(Snd::Talk);
                let order = self.shuffled(riddle);
                self.open(Page::Riddle { riddle, prop: i, order });
            }
            Prop::Leaf(leaf) => {
                self.use_up(i);
                self.read_leaf(leaf);
            }
            Prop::Chest { rich } => {
                self.use_up(i);
                self.sound_at(Snd::Chest, at);
                self.fx.push(Fx::Chips { at, high: 0.7, element: Element::Light, many: if rich { 24 } else { 10 }, from: Vec2::ZERO });
                let level = self.level();
                let gold = (self.rng.range(14.0, 26.0) * (0.7 + level * 0.3) * if rich { 2.6 } else { 1.0 }) as u32;
                self.drop_loot(at, Loot::Gold(gold));
                if rich || self.rng.chance(0.62) {
                    self.drop_find(at, if rich { 4 } else { 1 });
                }
                if rich && self.rng.chance(0.4) {
                    self.drop_find(at, 2);
                }
                if self.rng.chance(if rich { 0.35 } else { 0.06 }) {
                    self.drop_book(at);
                }
                if self.rng.chance(0.4) {
                    let thing = Use::ALL[self.rng.below(Use::ALL.len())];
                    // (On a vigil there is nowhere to go home to.)
                    let thing = if self.vigil.is_some() && matches!(thing, Use::Bellcord | Use::Portal) { Use::Tonic } else { thing };
                    self.drop_loot(at, Loot::Use(thing));
                }
            }
            Prop::Lever => {
                self.use_up(i);
                self.sound_at(Snd::Lever, at);
                for gate in build::raise_gates(&mut self.floor) {
                    self.sound_at(Snd::Gate, gate);
                }
                self.fx.push(Fx::Shake(0.3));
                self.banner("", "SOMEWHERE A GATE GOES UP.");
                self.everyone(|g| g.flow_from = IVec2::MIN);
            }
            Prop::Bell(region) => {
                self.sound_at(Snd::Knell, at);
                self.fx.push(Fx::Wave { at, radius: 9.0, element: Element::Toll });
                if self.save.bells.contains(&region) {
                    self.night.rung += 1;
                    if self.night.rung == 3 {
                        self.deed(deeds::RUNG);
                    }
                    return;
                }
                self.save.bells.push(region);
                self.use_up(i);
                let n = self.save.bells.len();
                self.everyone(|g| {
                    g.save.points += 1;
                    if g.down.is_none() {
                        (g.body.life, g.body.spirit) = (g.body.max_life, g.body.max_spirit);
                    }
                });
                self.banner(format!("{n} OF NINE"), "A SMALL BELL. A SMALL NOTE. YOU FEEL YOU HAVE KNOWN IT ALL YOUR LIFE. ONE SKILL POINT.");
                self.check_errands();
            }
            Prop::Heartbell | Prop::Down if self.is_guarded() => {
                self.sound(Snd::Deny);
                self.note("NOT WHILE ITS GUARDIAN STANDS.");
            }
            Prop::Down if self.is_barred() => {
                self.sound(Snd::Deny);
                self.note("THEY ARE NOT DONE WITH YOU YET.");
            }
            Prop::Heartbell => {
                self.use_up(i);
                self.save.heartbell = true;
                self.sound(Snd::Knell);
                self.fx.push(Fx::Shake(1.0));
                self.fx.push(Fx::Wave { at, radius: 20.0, element: Element::Toll });
                self.tell("", story::HEARTBELL, Then::Nothing);
                self.check_errands();
            }
            Prop::Spring => {
                self.use_up(i);
                self.sound(Snd::Spring);
                self.everyone(|g| {
                    if g.down.is_none() {
                        g.heal(1.0);
                        g.body.spirit = g.body.max_spirit;
                        g.note("THE WATER IS COLD AND CLEAN. YOU ARE WHOLE.");
                    }
                });
            }
            Prop::Tablet(region, n) => {
                self.sound(Snd::Talk);
                if !self.save.tablets.contains(&(region, n)) {
                    self.save.tablets.push((region, n));
                    let lesson = 30.0 * self.level();
                    self.teach(lesson);
                    if self.save.tablets.len() >= 30 {
                        self.deed(deeds::STONES);
                    }
                }
                let text = REGIONS[usize::from(region) % REGIONS.len()].tablets[usize::from(n) % 3];
                self.say_text("CUT IN THE STONE", vec![text.into()], Then::Nothing);
            }
            Prop::Grave => {
                let small = self.in_town() && i % 9 == 4;
                let words = if small { "NO NAME. IT IS A SMALL ONE. SOMEBODY MOWS ROUND IT." } else {
                    ["RINGER, FATHER, RINGER.", "SHE KEPT THE THIRD HOUR FOR FIFTY YEARS.", "HE ASKED TOO OFTEN.", "ASLEEP. WE THINK.", "PUT HER WHERE SHE CAN HEAR THE RIVER.", "FORGIVEN. FOR WHAT, WE FORGOT."][i % 6]
                };
                self.say_text("A STONE", vec![words.into()], Then::Nothing);
            }
            Prop::Down if self.is_gathering() => self.ask_to_begin(),
            Prop::Down => {
                let next = regions::after(self.floor.number);
                if !self.gathered(at, next) {
                    return;
                }
                if let Some(next) = self.forks() {
                    return self.show_doors(next);
                }
                self.sound(Snd::Accept);
                self.fx.push(Fx::Saved);
                self.tell_shares();
                let softly = self.night.felled == 0 && self.depth() > 3 && self.floor.hall.is_none() && self.floor.foes.len() > 6;
                self.enter(next);
                if softly {
                    self.deed(deeds::SOFTLY);
                }
            }
            Prop::Aside(k) => {
                let next = regions::aside(usize::from(k));
                if !self.gathered(at, next) {
                    return;
                }
                // Found once, Merrin's rope goes to it.
                let known = 100 + k;
                self.everyone(|g| {
                    if !g.save.deeds.contains(&known) {
                        g.save.deeds.push(known);
                    }
                });
                self.sound(Snd::Accept);
                self.fx.push(Fx::Saved);
                self.enter(next);
            }
            Prop::Up => {
                if self.gathered(at, 0) {
                    self.sound(Snd::Accept);
                    self.go_home();
                }
            }
            Prop::Person(who) => self.meet(who),
            Prop::Left(_) => self.take_up(i),
            Prop::Portal => self.step_through(),
            Prop::Event(e) => {
                self.sound(Snd::Talk);
                self.open(Page::Event { event: e, prop: i });
            }
            Prop::Bed => self.open(Page::Sleep),
            Prop::Quest(quest) => {
                self.use_up(i);
                self.sound(Snd::Find);
                if let Some(step) = self.save.step_of(quest) {
                    self.tell(step.thing, &[step.said], Then::Nothing);
                }
                self.advance(quest);
            }
            Prop::Well => self.open(Page::Rope),
            Prop::Board => self.open(Page::Book(Tab::Quests)),
            Prop::Hatch => {
                if self.gathered(at, BARN) {
                    self.sound(Snd::Door);
                    self.enter_barn();
                }
            }
            Prop::SmallBed => self.say_text("", vec!["A SMALL BED, MADE UP WITH CLEAN SHEETS. THE LAMP BESIDE IT HAS BEEN LEFT ON FOR FORTY YEARS.".into()], Then::Nothing),
            _ => {}
        }
    }

    /// What was in a box nobody has got open before: always a charm or a thing with a name,
    /// if there is one they have not got.
    pub(super) fn open_casket(&mut self, i: usize) {
        self.use_up(i);
        let at = self.floor.props[i].at;
        self.sound_at(Snd::Chest, at);
        self.fx.push(Fx::Chips { at, high: 0.8, element: Element::Light, many: 34, from: Vec2::ZERO });
        let gold = (30.0 * (0.7 + self.level() * 0.3)) as u32;
        self.drop_loot(at, Loot::Gold(gold));
        self.drop_find(at, 12);
        self.drop_find(at, 5);
        self.drop_book(at);
    }

    pub fn break_urn(&mut self, i: usize) {
        let at = self.floor.props[i].at;
        self.use_up(i);
        self.sound_at(Snd::Urn, at);
        self.fx.push(Fx::Chips { at, high: 0.4, element: Element::None, many: 12, from: Vec2::ZERO });
        if self.away {
            return self.wants.push(Want::Broke(i));
        }
        let roll = self.rng.unit();
        let gold = (self.rng.range(2.0, 7.0) * (0.8 + self.level() * 0.25)) as u32 + 1;
        if roll < 0.45 {
            self.drop_loot(at, Loot::Gold(gold));
        } else if roll < 0.55 {
            let thing = [Use::Oil, Use::Tonic, Use::Firepot, Use::Bread][self.rng.below(4)];
            self.drop_loot(at, Loot::Use(thing));
        } else if roll < 0.57 {
            self.drop_find(at, 0);
        }
    }

    fn drop_book(&mut self, at: Vec2) {
        let region = regions::of(self.depth()) as u8 + 1;
        let new: Vec<Spell> = Spell::all().filter(|s| s.facts().from <= region && !self.save.spells.contains(s)).collect();
        if let Some(spell) = self.rng.pick(&new).copied() {
            self.drop_loot(at, Loot::Book(spell));
        }
    }

    /// The floor, for sums: the barn counts as the middle of the stair.
    pub fn depth(&self) -> u16 {
        regions::depth(self.floor.number)
    }

    pub fn learn_spell(&mut self, spell: Spell) {
        if !self.save.spells.contains(&spell) {
            self.save.spells.push(spell);
            if self.save.ready.len() < super::save::SPELLS_READY {
                self.save.ready.push(spell);
            }
            self.sound(Snd::Learn);
            self.fx.push(Fx::Banner(spell.facts().name.into(), spell.facts().about.into()));
        }
    }

    fn enter_barn(&mut self) {
        self.everyone(Self::keep_body);
        let (w, h) = (15, 17);
        let mut floor = Floor { number: BARN, region: 0, w, h, tiles: vec![Tile::Rock; (w * h) as usize], props: Vec::new(), foes: vec![(Kind::StrawKing, Floor::middle(IVec2::new(7, 5)))], start: Floor::middle(IVec2::new(7, 14)), start_yaw: 0.0, hall: None, left: Vec::new() };
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                floor.set(IVec2::new(x, y), Tile::Floor);
            }
        }
        for (x, y) in [(3, 3), (11, 3), (3, 9), (11, 9)] {
            floor.set(IVec2::new(x, y), Tile::Pillar);
            floor.props.push(Placed { prop: Prop::Lamp, at: Floor::middle(IVec2::new(x, y + 1)), yaw: 0.0, used: false });
        }
        floor.props.push(Placed { prop: Prop::Up, at: Floor::middle(IVec2::new(7, 15)), yaw: 0.0, used: false });
        // What was put down in the town stays there.
        self.stow();
        self.floor = floor;
        self.settle();
        self.banner("UNDER THE BARN", "WHERE THE OLD STRAW GOES.");
        self.fx.push(Fx::Enter);
    }

    /// The hatch comes unstuck while one stands there hitting straw.
    pub(super) fn enter_hatch(&mut self) {
        let at = Floor::middle(IVec2::new(12, 15));
        self.floor.props.push(Placed { prop: Prop::Hatch, at, yaw: 0.0, used: false });
        self.sound(Snd::Secret);
        self.fx.push(Fx::Changed);
    }

    pub fn go_home(&mut self) {
        self.keep_place();
        self.fx.push(Fx::Saved);
        self.enter(0);
        self.floor.start = Floor::middle(IVec2::new(31, 25));
    }

    pub fn sleep(&mut self) {
        self.save.nights += 1;
        self.everyone(|g| {
            (g.save.second_wind, g.save.oil) = (true, 1.0);
            (g.save.life, g.save.spirit) = (g.body.max_life, g.body.max_spirit);
            (g.body.life, g.body.spirit) = (g.body.max_life, g.body.max_spirit);
            g.sound(Snd::Sleep);
            g.save.stocked = 0;
            g.restock();
            // Nobody buys off a shelf that has been filled again under their hand.
            g.pages.retain(|p| !matches!(p.page, Page::Shop { .. }));
        });
        self.banner("", if self.kept.is_some() { "YOU SLEEP. THERE IS NOTHING IN IT. THE STAIR MOVES ABOUT, BUT NOT WHERE YOU LEFT A LAMP ON IT." } else { "YOU SLEEP. THERE IS NOTHING IN IT. UNDER YOU THE STAIR MOVES ABOUT." });
        self.fx.push(Fx::Saved);
    }

    // ---- falling -----------------------------------------------------------------------

    /// The delver's life is gone: a moment to see it, and then the stair.
    pub(super) fn fall(&mut self) {
        let long = self.dying.map_or(0.0, |t| t + STEP);
        if self.dying.is_none() {
            // Written down at once: leaving now changes nothing about it.
            self.fx.push(Fx::Saved);
            self.sound(Snd::Fall);
            self.fx.push(Fx::Rumble(1.0, 1.0, 0.5));
            self.keys = 0;
            if self.others.is_empty() && let Some(line) = self.undone_by() {
                self.fx.push(Fx::Banner(String::new(), line));
            }
        }
        self.dying = Some(long);
        if long < 2.6 {
            return;
        }
        if self.vigil.is_some() {
            return self.vigil_ends();
        }
        self.dying = None;
        // Before the floor it happened on is gone.
        let learned = self.undone_by().filter(|_| self.others.is_empty());
        self.save.falls += 1;
        self.save.nights += 1;
        let save = &self.save;
        let alone = save.beaten.contains(&24) && !save.mae_spared;
        let words = if alone {
            story::WOKEN_ALONE
        } else if save.mae_spared {
            story::WOKEN_MAE
        } else {
            story::WOKEN[(save.falls as usize - 1) % story::WOKEN.len()]
        };
        self.everyone(|g| {
            g.save.pay_for_a_fall(g.sum.has(Perk::Carried), alone);
            g.down = None;
            (g.body.life, g.body.spirit) = (g.body.max_life, g.body.max_spirit);
        });
        self.enter(0);
        self.everyone(Self::restock);
        if self.save.falls >= 10 {
            self.deed(deeds::CARRIED);
        }
        self.fx.push(Fx::Saved);
        self.tell("", &[&[words][..], learned.as_deref().as_slice()].concat(), Then::Nothing);
    }

    /// The delver as they are to be written down. Whoever leaves while they are falling has fallen.
    pub fn as_written(&self) -> super::save::Save {
        let mut save = self.save.clone();
        if self.dying.is_some() && self.vigil.is_none() {
            save.falls += 1;
            save.nights += 1;
            save.pay_for_a_fall(self.sum.has(Perk::Carried), save.beaten.contains(&24) && !save.mae_spared);
            (save.life, save.spirit) = (self.body.max_life, self.body.max_spirit);
        }
        save
    }

    pub fn teach(&mut self, lesson: f32) {
        self.everyone(|g| {
            let levels = g.save.learn(lesson * g.sum.more(Perk::Lesson));
            if levels > 0 {
                g.level_up(levels);
            }
        });
    }

    pub(super) fn level_up(&mut self, levels: u32) {
        self.tally();
        if self.down.is_none() {
            (self.body.life, self.body.spirit) = (self.body.max_life, self.body.max_spirit);
        }
        self.sound(Snd::Level);
        let points = if levels > 1 { format!("{levels} SKILL POINTS") } else { "A SKILL POINT".into() };
        self.fx.push(Fx::Banner(format!("LEVEL {}", self.save.level), format!("{points} TO SPEND. YOU ARE WHOLE AGAIN.")));
    }

    // ---- guardians ---------------------------------------------------------------------

    /// Two do not end with the last blow: they speak first.
    pub(super) fn lord_yields(&mut self, kind: Kind) {
        self.crawl = 0.0;
        self.hitstop = 0.3;
        self.fx.push(Fx::Shake(0.8));
        self.sound(Snd::LordPart);
        if kind == Kind::Mae {
            self.tell_host("MAE", story::MAE_BEATEN, Then::Open(Page::MaeChoice));
        } else {
            self.tell_host("WREN", story::WREN, Then::Open(Page::EndChoice));
        }
    }

    pub fn end_mae(&mut self, spared: bool) {
        let Some(i) = self.foes.iter().position(|f| f.kind == Kind::Mae && f.alive()) else { return };
        self.save.mae_spared = spared;
        {
            let at = self.foes[i].at;
            self.foes[i].state = super::foe::State::Dead { t: 0.0 };
            self.foes[i].life = 0.0;
            self.save.fell(Kind::Mae);
            let gain = self.foes[i].kind.facts().hits * 6.5 * (1.0 + 0.25 * (self.level() - 1.0));
            self.lord_falls(Kind::Mae, at);
            self.teach(gain);
        }
        if spared {
            self.tell("MAE", &[story::MAE_SPARED], Then::Nothing);
        } else {
            self.everyone(|g| g.give_named(gear::given::MAES_KNIFE));
            self.tell("", &[story::MAE_ENDED], Then::Nothing);
        }
        self.fx.push(Fx::Saved);
    }

    pub fn end_story(&mut self, ending: Ending) {
        self.save.ending = Some(ending);
        if !self.save.beaten.contains(&regions::BOTTOM) {
            self.save.beaten.push(regions::BOTTOM);
        }
        self.save.fell(Kind::FirstSleeper);
        self.check_errands();
        for errand in &mut self.save.errands {
            errand.done |= errand.quest == Quest::Stair;
        }
        self.lord = None;
        self.sound(if ending == Ending::Ring { Snd::Knell } else { Snd::Heal });
        self.enter(0);
        self.fx.push(Fx::Saved);
        self.everyone(|g| g.say("", story::ENDINGS[ending as usize], Then::Open(Page::Credits)));
    }

    pub(super) fn lord_falls(&mut self, kind: Kind, at: Vec2) {
        self.lord = None;
        self.everyone(|g| {
            g.body.lock = None;
            // It is over: whoever is on the floor gets off it.
            if g.down.is_some() {
                g.get_up(0.3);
            }
        });
        self.shots.retain(|s| !s.theirs);
        self.fields.retain(|f| !f.theirs);
        self.perils.clear();
        for foe in &mut self.foes {
            // What it raised goes with it.
            if foe.risen && !foe.kind.is_lord() && foe.at.distance(at) < 30.0 && foe.alive() {
                foe.state = super::foe::State::Dead { t: 0.3 };
            }
        }
        if let Some((_, gate)) = self.floor.hall {
            self.floor.set(gate, Tile::Open);
            self.flow_from = IVec2::MIN;
        }
        self.fx.push(Fx::Changed);
        self.fx.push(Fx::Shake(1.0));
        self.crawl = 1.6;
        self.how_it_fell();
        let name = kind.facts().name;
        let number = self.floor.number;
        let first = match kind {
            Kind::Miremaw => !std::mem::replace(&mut self.save.mire_beaten, true),
            Kind::FifthDelver => !std::mem::replace(&mut self.save.fifth_beaten, true),
            Kind::StrawKing | Kind::TenthBell | Kind::Collector => self.save.felled.iter().any(|(k, n)| *k == kind && *n == 1),
            _ if !self.save.beaten.contains(&number) => {
                self.save.beaten.push(number);
                true
            }
            _ => false,
        };
        let words = if first {
            self.everyone(|g| {
                g.save.points += 1;
                g.save.stock(Use::Tonic, 2);
            });
            self.all_corners();
            "GONE QUIET. ONE SKILL POINT, AND ITS THINGS ARE YOURS."
        } else {
            "GONE QUIET AGAIN."
        };
        self.banner(name, words);
        if kind == Kind::FifthDelver && first {
            self.everyone(|g| g.give_named(gear::given::WHAT_YOU_WERE));
        }
        self.drop_find(at, 10);
        self.drop_find(at, 4);
        let floor = self.depth();
        self.everyone(|g| {
            let (what, tier, traits, named) = g.save.roll_spoils(&mut g.rng, floor);
            g.drop_for(g.me, at, Loot::Thing(what, tier, traits, named, 0));
        });
        if kind == Kind::Miremaw {
            self.drop_find(at, 14);
        }
        self.drop_book(at);
        self.check_errands();
        self.fx.push(Fx::Saved);
    }

    pub fn give_named(&mut self, named: u8) {
        let what = super::save::Save::named(named).what;
        let tier = self.save.tier_of_gifts();
        self.save.gain(what, tier, Vec::new(), Some(named));
        self.sound(Snd::Find);
        self.note(format!("YOU HAVE: {}.", super::save::Save::named(named).name));
    }

    // ---- people and errands ------------------------------------------------------------

    fn meet(&mut self, who: Who) {
        self.sound(Snd::Talk);
        if self.vigil.is_some() {
            // Down here they are only there to trade.
            return self.open(Page::Talk(who));
        }
        // Those who wait below.
        if !self.in_town() {
            let words = match who {
                Who::Rook => story::ROOK,
                Who::Vex => story::VEX,
                _ => story::ORIN,
            };
            self.say(who.name(), words, Then::Open(Page::Free(who)));
            return;
        }
        if !super::town::people(&self.save).iter().any(|(w, awake)| *w == who && *awake) {
            self.say_text(who.name(), vec![story::SLEEPING.into()], Then::Nothing);
            return;
        }
        let new = !self.save.met.contains(&who);
        if new {
            self.save.met.push(who);
        }
        // Whatever they were waiting to hear comes first.
        // One at a time; the next is for the next time they talk.
        let waiting: Option<Quest> = self.save.errands.iter().filter(|e| !e.done).map(|e| e.quest).find(|q| self.save.step_of(*q).is_some_and(|s| s.goal == Goal::Talk(who)));
        if let Some(quest) = waiting {
            if quest == Quest::Stair {
                let first = self.save.errand(quest).is_some_and(|e| e.step < 5);
                self.advance(quest);
                if first {
                    self.say(who.name(), story::AFTER_BELL, Then::Nothing);
                } else {
                    self.save.knows = true;
                    self.say(who.name(), story::SMALL_ROOM, Then::Nothing);
                }
                self.fx.push(Fx::Saved);
            } else {
                self.advance(quest);
                self.finish(quest, who);
            }
            return;
        }
        let owed = self.save.errands.iter().find(|e| !e.done && e.quest.facts().giver == who && usize::from(e.step) >= e.quest.facts().steps.len()).map(|e| e.quest);
        if let Some(quest) = owed {
            self.finish(quest, who);
            return;
        }
        if new && who == Who::Hesk && self.save.act() == Act::Stair {
            self.say(who.name(), story::WELCOME, Then::Open(Page::Talk(who)));
            return;
        }
        self.open(Page::Talk(who));
    }

    /// Rook, Vex or Orin hears what they needed to.
    pub fn free(&mut self, who: Who) {
        if self.save.freed.contains(&who) {
            return;
        }
        self.save.freed.push(who);
        self.floor.props.retain(|p| p.prop != Prop::Person(who));
        self.fx.push(Fx::Changed);
        let words = match who {
            Who::Rook => story::ROOK_TOLD,
            Who::Vex => story::VEX_TOLD,
            _ => story::ORIN_TOLD,
        };
        match who {
            Who::Rook => {
                self.everyone(|g| g.save.points += 1);
                self.note("ROOK GOES HOME. ONE SKILL POINT.");
            }
            Who::Vex => {
                self.everyone(|g| {
                    g.save.gain(What::Charm(charms::given::CHECKMATE), 0, Vec::new(), None);
                });
                self.note("VEX GOES HOME, AND LEAVES YOU A CHARM.");
            }
            _ => self.everyone(|g| g.give_named(gear::given::ORINS_PEN)),
        }
        self.check_errands();
        self.fx.push(Fx::Saved);
        self.tell(who.name(), &[words], Then::Nothing);
    }

    /// What they ask for that has not been taken on yet.
    pub fn offers(&self, who: Who) -> Vec<Quest> {
        if self.vigil.is_some() {
            return Vec::new();
        }
        Quest::ALL.into_iter().filter(|q| q.facts().giver == who && q.facts().from <= self.save.deepest && self.save.errand(*q).is_none()).collect()
    }

    pub fn take_quest(&mut self, quest: Quest) {
        self.save.errands.push(super::save::Errand { quest, step: 0, count: 0, done: false });
        self.sound(Snd::Learn);
        self.banner("", format!("NEW: {}", quest.facts().name));
        self.check_errands();
    }

    /// The step is done: on to the next, and past any that are done already.
    pub fn advance(&mut self, quest: Quest) {
        if let Some(errand) = self.save.errands.iter_mut().find(|e| e.quest == quest && !e.done) {
            errand.step += 1;
            errand.count = 0;
            match self.save.step_of(quest) {
                Some(step) => self.note(step.ask),
                None if quest != Quest::Stair => self.note(format!("{}: GO BACK TO {}.", quest.facts().name, quest.facts().giver.name())),
                None => {}
            }
        }
        self.check_errands();
    }

    pub(super) fn check_errands(&mut self) {
        for quest in Quest::ALL {
            let Some(step) = self.save.step_of(quest) else { continue };
            let done = match step.goal {
                Goal::Meet(who, _) => self.save.freed.contains(&who),
                Goal::Ring(n) => self.save.bells.len() >= usize::from(n),
                Goal::Reach(n) => self.save.deepest >= n,
                Goal::Fell(Kind::Hourwarden) => self.save.heartbell,
                Goal::Fell(kind) => match REGIONS.iter().position(|r| r.lord == kind) {
                    Some(r) => self.save.beaten.contains(&regions::lords_floor(r)),
                    None => self.save.felled.iter().any(|(k, _)| *k == kind),
                },
                Goal::Answer(n) => self.save.answered >= u32::from(n),
                Goal::Mend(n) => self.save.whole_books() >= usize::from(n),
                Goal::Carry(n) => self.save.most_boons >= n,
                Goal::Talk(_) | Goal::Find(_) | Goal::Hunt(..) => false,
            };
            if done {
                self.advance(quest);
                return;
            }
        }
    }

    pub(super) fn felled(&mut self, kind: Kind) {
        self.vigil_felled();
        let mut full = Vec::new();
        for errand in self.save.errands.iter_mut().filter(|e| !e.done) {
            if let Some(step) = errand.quest.facts().steps.get(usize::from(errand.step))
                && let Goal::Hunt(what, many) = step.goal
                    && what == kind {
                        errand.count += 1;
                        if errand.count >= many {
                            full.push(errand.quest);
                        }
                    }
        }
        for quest in full {
            self.advance(quest);
        }
    }

    pub(super) fn reached(&mut self, _floor: u16) {
        self.check_errands();
    }

    fn finish(&mut self, quest: Quest, who: Who) {
        let facts = quest.facts();
        let Some(errand) = self.save.errands.iter_mut().find(|e| e.quest == quest && !e.done && usize::from(e.step) >= facts.steps.len()) else { return };
        errand.done = true;
        let mut got = Vec::new();
        for pay in facts.pay {
            match *pay {
                Pay::Nothing => {}
                Pay::Gold(gold) => {
                    self.everyone(|g| g.save.earn(gold));
                    got.push(format!("{gold} GOLD"));
                }
                Pay::Named(named) => {
                    self.everyone(|g| g.give_named(named));
                    got.push(super::save::Save::named(named).name.into());
                }
                Pay::Charm(charm) => {
                    self.everyone(|g| {
                        g.save.gain(What::Charm(charm), 0, Vec::new(), None);
                    });
                    got.push(charms::CHARMS[usize::from(charm)].name.into());
                }
                Pay::Point => {
                    self.everyone(|g| g.save.points += 1);
                    got.push("A SKILL POINT".into());
                }
                Pay::Bread(many) => {
                    self.everyone(|g| {
                        g.save.stock(Use::Bread, many);
                    });
                    got.push(format!("{many} LOAVES"));
                }
            }
        }
        self.sound(Snd::Level);
        self.banner(facts.name, format!("DONE. {}.", got.join(", ")));
        self.fx.push(Fx::Saved);
        self.say_text(who.name(), vec![facts.thanks.into()], Then::Nothing);
    }

    // ---- events ------------------------------------------------------------------------

    pub fn can_pay(&self, cost: Cost) -> bool {
        match cost {
            Cost::Nothing => true,
            // Whoever has next to none left has none to give.
            Cost::Forever(n) => self.body.max_life >= (LEAST_LIFE + n) as f32,
            Cost::Gold(g) => self.save.gold >= g * u32::from(self.depth()),
            Cost::Life(p) => self.body.life > self.body.max_life * p as f32 / 100.0,
            Cost::Spirit(p) => self.body.spirit >= self.body.max_spirit * p as f32 / 100.0,
            Cost::Oil(p) => self.save.oil >= p as f32 / 100.0,
            Cost::Tonic => self.save.count(Use::Tonic) > 0,
        }
    }

    pub fn pick_event(&mut self, event: u8, prop: usize, pick: usize) {
        let facts = &EVENTS[usize::from(event) % EVENTS.len()];
        let Some(pick) = facts.picks.get(pick) else { return };
        if self.floor.props.get(prop).is_some_and(|p| p.used) {
            self.pages.pop();
            self.sound(Snd::Deny);
            return self.note("SOMEBODY WAS THERE BEFORE YOU.");
        }
        if !self.can_pay(pick.cost) {
            self.sound(Snd::Deny);
            return;
        }
        match pick.cost {
            Cost::Nothing => {}
            Cost::Gold(g) => self.save.gold -= g * u32::from(self.depth()),
            Cost::Life(p) => {
                self.body.life -= self.body.max_life * p as f32 / 100.0;
                self.fx.push(Fx::Bleed(0.6));
            }
            Cost::Spirit(p) => self.body.spirit -= self.body.max_spirit * p as f32 / 100.0,
            Cost::Oil(p) => self.save.oil -= p as f32 / 100.0,
            Cost::Tonic => self.save.uses[Use::Tonic as usize] -= 1,
            Cost::Forever(n) => {
                self.save.given += n as i32;
                self.tally();
                if self.save.given >= 12 {
                    self.own_deed(deeds::GIVEN);
                }
            }
        }
        self.pages.pop();
        if pick.cost == Cost::Nothing && pick.gift == Gift::Nothing && pick.other.is_none() {
            // Walked on: it will still be here.
            return;
        }
        let (gift, said) = match pick.other {
            Some((gift, said)) if self.rng.chance(0.5) => (gift, said),
            _ => (pick.gift, pick.said),
        };
        if let Some(p) = self.floor.props.get_mut(prop) {
            p.used = true;
        }
        self.fx.push(Fx::Changed);
        let got = self.give(gift, self.floor.props.get(prop).map_or(self.body.at, |p| p.at));
        let mut lines = vec![said.to_string()];
        if !got.is_empty() {
            lines.push(got);
        }
        self.say_text(facts.name, lines, Then::Nothing);
    }

    fn give(&mut self, gift: Gift, at: Vec2) -> String {
        let level = self.level();
        match gift {
            Gift::Nothing => return String::new(),
            Gift::Gold(g) => {
                let gold = (g as f32 * (0.8 + level * 0.3)) as u32;
                self.save.earn(gold);
                self.sound(Snd::Gold);
                return format!("{gold} GOLD.");
            }
            Gift::Gear | Gift::Named | Gift::Charm => {
                let near = at.lerp(self.body.at, 0.5);
                let region = regions::of(self.depth()) as u8 + 1;
                let depth = self.depth();
                let new_named: Vec<u8> = (0..gear::NAMED.len() as u8).filter(|n| super::save::Save::named(*n).from.is_some_and(|r| r <= region + 1) && !self.save.named_found.contains(n)).collect();
                let new_charm: Vec<u8> = (0..charms::CHARMS.len() as u8).filter(|c| charms::CHARMS[usize::from(*c)].from.is_some_and(|r| r <= region + 1) && !self.save.pack.iter().any(|t| t.what == What::Charm(*c))).collect();
                let loot = match gift {
                    Gift::Named => self.rng.pick(&new_named).map(|n| Loot::Thing(super::save::Save::named(*n).what, (depth / 3).min(gear::MOST_TIER.into()) as u8, Vec::new(), Some(*n), 0)),
                    Gift::Charm => self.rng.pick(&new_charm).map(|c| Loot::Thing(What::Charm(*c), 0, Vec::new(), None, 0)),
                    _ => None,
                };
                match loot {
                    Some(loot) => self.drop_loot(near, loot),
                    None => self.drop_find(near, 6),
                }
                return "SOMETHING LIES ON THE FLOOR FOR YOU.".into();
            }
            Gift::Book => {
                self.drop_book(at.lerp(self.body.at, 0.5));
                return "A BOOK. IT IS OPEN AT THE PAGE.".into();
            }
            Gift::Lesson(n) => {
                self.teach(n as f32 * level.max(1.0) * 0.8 + 20.0);
                return "YOU ARE WISER FOR IT.".into();
            }
            Gift::Point => {
                self.save.points += 1;
                self.sound(Snd::Level);
                return "ONE SKILL POINT.".into();
            }
            Gift::Heal => self.heal(1.0),
            Gift::Spirit => {
                self.body.spirit = self.body.max_spirit;
                self.sound(Snd::Heal);
            }
            Gift::Oil => {
                self.save.oil = 1.0;
                self.sound(Snd::Lamp);
            }
            Gift::Tonics(n) => {
                let fitted = self.save.stock(Use::Tonic, n);
                self.sound(Snd::Find);
                return if fitted < n { format!("{fitted} TONICS. THERE IS ROOM FOR NO MORE.") } else { format!("{n} TONICS.") };
            }
            Gift::Map => {
                self.seen.iter_mut().for_each(|s| *s = true);
                return "YOU KNOW THIS WHOLE FLOOR NOW.".into();
            }
            Gift::Fight => {
                let foes = REGIONS[self.floor.region].foes;
                for (n, side) in [0.9f32, -0.9, 2.6].into_iter().enumerate() {
                    // As far as there is floor: in a narrow place they come close.
                    let to = self.floor.go(self.body.at, super::map::ahead(self.body.yaw + side) * 3.4, 0.4, false);
                    let id = self.add_foe(foes[n % 2], to, level);
                    if let Some(foe) = self.foes.iter_mut().find(|f| f.id == id) {
                        foe.wake();
                        foe.wait = 1.0;
                    }
                }
                self.sound(Snd::Wake);
            }
        }
        String::new()
    }

    // ---- what goes on by itself --------------------------------------------------------

    pub(super) fn shots_step(&mut self, dt: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|s| {
            let whose = if s.theirs { self.nearest_here(s.at) } else { s.whose };
            self.with(whose, |g| g.shot_step(s, dt))
        });
        shots.append(&mut self.shots);
        self.shots = shots;
    }

    /// Says whether it is still flying.
    fn shot_step(&mut self, s: &mut super::game::Shot, dt: f32) -> bool {
            if self.far && !s.theirs {
                // Only to be looked at: whoever loosed it knows what it hit.
                (s.left, s.at, s.high) = (s.left - dt, s.at + s.way * dt, s.high + s.rise * dt);
                return s.left > 0.0 && s.high > 0.04 && self.floor.tile_at(s.at).sees() && (s.pierce || !self.near(s.at, 0.3).iter().any(|i| s.high < self.foes[*i].tall() + 0.25));
            }
            s.left -= dt;
            let was = s.at;
            s.at += s.way * dt;
            s.high += s.rise * dt;
            let roof = if self.in_town() { 14.0 } else { regions::REGIONS[self.floor.region % REGIONS.len()].height.unwrap_or(7.0) };
            let tile = self.floor.tile_at(s.at);
            let wall = !tile.sees() || tile.round().is_some_and(|r| s.at.distance(Floor::middle(Floor::cell(s.at))) < r);
            if wall || s.left <= 0.0 || s.high < 0.04 || s.high > roof {
                self.shot_ends(s, was);
                if tile == Tile::Hidden && !s.theirs {
                    self.open_hidden(Floor::cell(s.at));
                }
                return false;
            }
            if s.theirs {
                if s.at.distance(self.body.at) > 0.62 {
                    return true;
                }
                let from = s.at - s.way * 0.1;
                let by = s.by.and_then(|id| self.foes.iter().position(|f| f.id == id));
                match self.take_blow(by, s.harm, false, from, true) {
                    // It goes past.
                    Taken::Dodged | Taken::Clean => {
                        s.at += s.way.normalize_or_zero() * 1.3;
                        return true;
                    }
                    Taken::Perfect if self.sum.has(Perk::Mirror) => {
                        if self.away {
                            self.wants.push(Want::Gone(s.id));
                            s.id = self.id();
                        }
                        (s.theirs, s.whose) = (false, self.me);
                        (s.way, s.rise) = (-s.way * 1.3, 0.0);
                        s.harm *= 2.5 * usual_harm(self.save.level as f32) / usual_life(self.save.level as f32) * 2.0;
                        s.left = 2.0;
                        return true;
                    }
                    _ => {}
                }
                self.shot_ends(s, was);
                if self.away {
                    self.wants.push(Want::Gone(s.id));
                }
                return false;
            }
            for i in self.near(s.at, 0.32) {
                if s.high > self.foes[i].tall() + 0.25 {
                    continue;
                }
                let id = self.foes[i].id;
                if s.hit.contains(&id) {
                    continue;
                }
                let hit = Hit { harm: s.harm, shake: s.shake, element: s.element, from: s.at - s.way * 0.1, by_hand: !s.spell, heavy: s.heavy, last: s.last };
                let before = self.body.landed;
                self.harm_foe(i, hit);
                if hit.by_hand {
                    self.blow_echoes(hit, &[i], before);
                }
                if s.blast > 0.0 {
                    self.shot_ends(s, s.at);
                    return false;
                }
                if !s.pierce {
                    self.fx.push(Fx::Chips { at: s.at, high: s.high, element: s.element, many: 6, from: Vec2::ZERO });
                    return false;
                }
                s.hit.rotate_right(1);
                s.hit[0] = id;
            }
            // Urns are fair game.
            let urn = self.floor.props.iter().position(|p| matches!(p.prop, Prop::Urn | Prop::Barrel) && !p.used && s.high < 1.5 && p.at.distance(s.at) < 0.5);
            if let Some(i) = urn.filter(|_| !self.in_town()) {
                self.break_urn(i);
            }
            true
    }

    fn shot_ends(&mut self, s: &super::game::Shot, at: Vec2) {
        self.fx.push(Fx::Chips { at, high: s.high.max(0.05), element: s.element, many: 6, from: -s.way.normalize_or_zero() });
        if s.blast > 0.0 && !s.theirs {
            self.fx.push(Fx::Wave { at, radius: s.blast, element: s.element });
            self.fx.push(Fx::Shake(0.3));
            self.sound_at(if s.element == Element::Toll { Snd::Knell } else { Snd::Fire }, at);
            for i in self.near_in_sight(at, s.blast) {
                self.harm_foe(i, Hit { harm: s.harm * 0.9, shake: s.shake + 1.0, element: s.element, from: at, by_hand: false, heavy: false, last: false });
            }
            if s.element == Element::Fire {
                self.fields.push(Field { id: 0, at, radius: s.blast * 0.7, harm: s.harm * 0.12, element: Element::Fire, left: 3.0, tick: 0.4, theirs: false, whose: self.me });
            }
        }
        if s.theirs && s.missile == Missile::Dust && !self.away {
            self.fields.push(Field { id: 0, at, radius: 1.7, harm: s.harm * 0.3, element: Element::Blood, left: 3.0, tick: 0.3, theirs: true, whose: self.me });
        }
    }

    pub(super) fn fields_step(&mut self, dt: f32) {
        for n in 0..self.fields.len() {
            self.fields[n].left -= dt;
            self.fields[n].tick -= dt;
            let f = self.fields[n];
            if f.tick > 0.0 {
                continue;
            }
            self.fields[n].tick = 0.5;
            if f.theirs {
                self.everyone(|g| {
                    let safe = g.body.safe(&g.sum, g.rules.window).0 || f.element == Element::Blood && g.sum.has(Perk::CleanAir);
                    if g.down.is_none() && g.body.at.distance(f.at) < f.radius && !safe {
                        g.wound(f.harm, g.body.at, false);
                    }
                });
                continue;
            }
            for i in self.near(f.at, f.radius) {
                self.with(f.whose, |g| if g.far { 0.0 } else { g.harm_foe(i, Hit { harm: f.harm, shake: 0.3, element: f.element, from: f.at, by_hand: false, heavy: false, last: false }) });
                match f.element {
                    Element::Frost => self.foes[i].chill += 1.5,
                    Element::Blood => self.foes[i].pace *= 0.3,
                    _ => {}
                }
            }
        }
        self.fields.retain(|f| f.left > 0.0);
    }

    pub(super) fn friend_step(&mut self, dt: f32) {
        let Some(mut friend) = self.friend else { return };
        friend.left -= dt;
        friend.wait -= dt;
        let to = self.body.at - self.body.ahead() * 0.6 + self.body.ahead().perp() * 1.1;
        friend.at += (to - friend.at) * (1.0 - (-3.0 * dt).exp());
        if friend.wait <= 0.0 {
            let next = self.near(friend.at, 11.0).into_iter().filter(|i| self.foes[*i].awake() && self.foes[*i].kind != Kind::Straw && self.floor.sees(friend.at, self.foes[*i].at))
                .min_by(|a, b| self.foes[*a].at.distance(friend.at).total_cmp(&self.foes[*b].at.distance(friend.at)));
            friend.wait = 0.4;
            if let Some(i) = next {
                friend.wait = 1.1;
                let (harm, way) = (self.spell_harm(8.0), self.foes[i].at - friend.at);
                self.throw(friend.at, way, false, Missile::Wisp, 18.0, harm, Element::Light).spell = true;
            }
        }
        self.friend = (friend.left > 0.0).then_some(Friend { ..friend });
    }

    pub(super) fn drops_step(&mut self, dt: f32) {
        let mut taken = Vec::new();
        let hero = self.body.at;
        let (far, me) = (self.sum.has(Perk::Magnet), self.me);
        self.drops.retain_mut(|d| {
            if d.whose != me {
                return true;
            }
            d.age += dt;
            let gap = d.at.distance(hero);
            let gold = matches!(d.loot, Loot::Gold(_));
            let pull = if far { 9.0 } else if gold { 3.6 } else { 2.0 };
            if d.age > 0.45 && gap < pull {
                d.at += (hero - d.at).normalize_or_zero() * (9.0 * dt).min(gap);
            }
            if d.age > 0.45 && gap < 0.85 {
                taken.push(d.loot.clone());
                return false;
            }
            true
        });
        for loot in taken {
            match loot {
                Loot::Gold(gold) => {
                    self.save.earn(gold);
                    self.sound(Snd::Gold);
                    self.gold_rings();
                }
                Loot::Use(thing) => {
                    let (name, _, price, _) = thing.facts();
                    if self.save.stock(thing, 1) == 0 {
                        self.save.earn(price / 3);
                        self.note(format!("{name}: NO ROOM. {} GOLD FOR IT.", price / 3));
                    } else {
                        self.note(name);
                    }
                    self.sound(Snd::Find);
                }
                Loot::Book(spell) => self.learn_spell(spell),
                Loot::Thing(what, tier, traits, named, plus) => {
                    let id = self.save.gain(what, tier, traits, named);
                    if let Some(new) = self.save.pack.iter_mut().find(|t| t.id == id) {
                        new.plus = plus;
                    }
                    self.thin_pack();
                    if let Some(thing) = self.save.thing(id) {
                        let name = thing.name();
                        if thing.rarity() >= 4 {
                            let about = thing.about().to_string();
                            self.fx.push(Fx::Banner(name, about));
                            self.sound(Snd::Secret);
                        } else {
                            self.note(name);
                            self.sound(Snd::Find);
                        }
                    }
                }
            }
        }
    }

    /// A pack that is full lets go of its poorest thing, for what it is worth.
    fn thin_pack(&mut self) {
        while self.save.pack.len() > self.save.room() {
            let poorest = self.save.pack.iter().filter(|t| !t.kept && t.rarity() < 4 && !self.save.is_on(t.id)).min_by_key(|t| t.price()).map(|t| (t.id, t.price() / 3, t.name()));
            let Some((id, price, name)) = poorest else { return };
            self.save.pack.retain(|t| t.id != id);
            self.save.earn(price);
            self.note(format!("PACK FULL: LET GO OF {name} FOR {price} GOLD."));
        }
    }

    pub(super) fn floor_step(&mut self, dt: f32) {
        // Nothing burns down where there is somebody to fill it.
        if self.in_town() || self.in_camp() {
            return;
        }
        if self.save.lamp && self.save.oil > 0.0 && self.sum.has(Perk::Halo) {
            for i in self.near_in_sight(self.body.at, HALO) {
                if self.foes[i].awake() && !self.foes[i].practice() {
                    self.foes[i].burn = self.foes[i].burn.max(0.5);
                }
            }
        }
        if self.save.lamp && self.save.oil > 0.0 && !self.keeps_light() {
            let before = self.save.oil;
            self.save.oil = (before - dt / (900.0 * self.sum.more(Perk::Oil))).max(0.0);
            if before > 0.12 && self.save.oil <= 0.12 {
                self.note("THE LAMP IS LOW.");
            }
            if self.save.oil <= 0.0 {
                self.sound(Snd::LampOut);
                self.note("THE LAMP IS OUT.");
            }
        }
        let hero = self.body.at;
        for i in 0..self.floor.props.len() {
            let p = self.floor.props[i];
            if p.used || p.at.distance_squared(hero) > 4.0 {
                continue;
            }
            match p.prop {
                Prop::Key if p.at.distance(hero) < 1.3 => {
                    self.use_up(i);
                    if self.away {
                        self.wants.push(Want::Key(i));
                        continue;
                    }
                    self.keys += 1;
                    self.sound(Snd::Find);
                    self.note("A KEY.");
                }
                Prop::Snare(snare) if p.at.distance(hero) < 1.05 && !self.body.safe(&self.sum, self.rules.window).0 => self.spring_snare(i, snare),
                _ => {}
            }
        }
        // A draft from a wall that is not a wall.
        let reach = if self.sum.has(Perk::Secrets) { 4 } else { 1 };
        let here = Floor::cell(hero);
        for y in -reach..=reach {
            for x in -reach..=reach {
                let c = here + IVec2::new(x, y);
                if self.floor.tile(c) == Tile::Hidden && !self.drafts.contains(&c) {
                    let near = AROUND.iter().any(|a| self.floor.tile(c + *a).walks() && self.floor.sees(hero, Floor::middle(c + *a)));
                    if near {
                        self.drafts.push(c);
                        self.sound_at(Snd::Draft, Floor::middle(c));
                        self.note("A DRAFT. FROM A WALL.");
                        self.fx.push(Fx::Changed);
                    }
                }
            }
        }
    }

    /// The guardian of this floor is still on its feet.
    pub(super) fn is_guarded(&self) -> bool {
        self.floor.hall.is_some() && self.foes.iter().any(|f| f.kind.is_lord() && f.alive())
    }

    /// In a guardian's hall some lamps do not go down.
    pub(super) fn keeps_light(&self) -> bool {
        self.lord.is_some() && self.sum.has(Perk::Lastlight)
    }

    /// Two of them ask what is to become of them. Whoever was reading that and was struck
    /// down is asked again.
    pub(super) fn ask_what_becomes(&mut self) {
        if self.me != 0 || self.down.is_some() || !self.pages.is_empty() || self.dying.is_some() {
            return;
        }
        match self.foes.iter().find(|f| f.yields()).map(|f| f.kind) {
            Some(Kind::Mae) => self.open(Page::MaeChoice),
            Some(_) => self.open(Page::EndChoice),
            None => {}
        }
    }

    pub fn drafts(&self) -> &[IVec2] {
        &self.drafts
    }

    pub(super) fn spring_snare(&mut self, i: usize, snare: Snare) {
        self.use_up(i);
        let at = self.floor.props[i].at;
        self.sound_at(Snd::Snare, at);
        if self.away {
            self.wants.push(Want::Sprung(i));
            if snare != Snare::Spikes {
                return;
            }
        }
        let harm = usual_life(self.level());
        match snare {
            Snare::Spikes => {
                self.wound(harm * 0.16, at, true);
                self.fx.push(Fx::Chips { at, high: 0.3, element: Element::None, many: 12, from: Vec2::ZERO });
            }
            Snare::Darts => {
                for way in AROUND {
                    let from = at + way.as_vec2() * 3.4;
                    if self.floor.sees(from, at) {
                        self.throw(from, -way.as_vec2(), true, Missile::Arrow, 11.0, harm * 0.10, Element::None);
                    }
                }
            }
            Snare::Flame => {
                self.sound_at(Snd::Fire, at);
                self.fields.push(Field { id: 0, at, radius: 2.2, harm: harm * 0.05, element: Element::Fire, left: 4.0, tick: 0.35, theirs: true, whose: self.me });
            }
            Snare::Gas => self.fields.push(Field { id: 0, at, radius: 3.0, harm: harm * 0.035, element: Element::Blood, left: 6.0, tick: 0.5, theirs: true, whose: self.me }),
            Snare::Alarm => {
                self.sound_at(Snd::Bell, at);
                self.note("SOMETHING RINGS. SOMETHING HEARS IT.");
                for foe in &mut self.foes {
                    if foe.at.distance(at) < 26.0 && !foe.kind.is_lord() && !foe.hidden {
                        foe.wake();
                    }
                }
            }
        }
    }

    /// Where the quest being followed wants one to go, on this floor.
    pub fn beacon(&self) -> Option<Vec2> {
        if let Some(call) = self.call.as_ref().filter(|c| c.by != self.me) {
            return Some(call.at);
        }
        if self.vigil.is_some() {
            return self.vigil_points();
        }
        if self.in_town() {
            let talk = self.save.errands.iter().filter(|e| !e.done).find_map(|e| match self.save.step_of(e.quest) {
                Some(step) => if let Goal::Talk(who) = step.goal { Some(who) } else { None },
                None => Some(e.quest.facts().giver),
            });
            let who = if self.save.met.is_empty() { Some(Who::Hesk) } else { talk };
            let at = |prop: Prop| self.floor.find(|p| p == prop).map(|i| self.floor.props[i].at);
            return who.and_then(|w| at(Prop::Person(w))).or_else(|| at(Prop::Well));
        }
        // While they come, there is nowhere else to be.
        let quest = self.floor.find(|p| matches!(p, Prop::Quest(_))).map(|i| self.floor.props[i]).filter(|p| !p.used && !self.stands());
        quest.map(|p| p.at).or_else(|| self.dread_points())
    }

    /// The way something lies from the delver, as a turn from where they look.
    pub fn bearing(&self, at: Vec2) -> f32 {
        super::map::turn(self.body.yaw, toward(at - self.body.at))
    }
}
