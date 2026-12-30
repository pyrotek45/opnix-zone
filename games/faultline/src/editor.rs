//! Where maps are made: ground, ore, starts, things and creatures put down by hand, rules for
//! what happens, and other numbers for units. It runs as a round without a battle, so everything
//! that works in a round (the view, the pointer, the pause page) works here.
//!
//! A map is one file in the game's folder. Friends need no copy: the host sends it.

use crate::{
    actors,
    data::{Kind, People, buildings, units},
    desk::{self, ACT, ALARM, ARMY, BASE, CANCEL, CHARGE, CHOOSE, Desk, GROUPS, NEXT, PING, QUEUE, Told, WORKER, slot},
    land::{LARGEST, LEVELS, Land, Lay, MOST, Mood, ORE, Placed, Prop, Region, Rule, SMALLEST, Spot, Then, Tweak, When, gap as apart, heart, middle},
    maps,
    pages::Shown,
    panel::{self, CARD, HIGH, MAP, PLACE, RIM, board, place_at},
    stage::{self, Stage},
    table::{Table, mode_of},
};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use oz_arcade::{controls::Menu, prelude::*, shell::Field, ui::{Shape, image}};
use std::{path::PathBuf, sync::Arc};

pub const SHELF: u8 = 10;
const MENU: u8 = 11;
const RULES: u8 = 12;
const RULE: u8 = 13;
const TWEAKS: u8 = 14;
const TWEAK: u8 = 15;
const KINDS: u8 = 16;

/// What the editor's pages do begins at this number.
pub const ACTS: u16 = 200;
pub const GO_ON: u16 = ACTS;
const NEW: u16 = ACTS + 1;
const NAME: u16 = ACTS + 2;
const ABOUT: u16 = ACTS + 3;
const MOOD: u16 = ACTS + 4;
const WIDE: u16 = ACTS + 5;
const TALL: u16 = ACTS + 6;
const TRY: u16 = ACTS + 7;
const SAVE: u16 = ACTS + 8;
const TO_RULES: u16 = ACTS + 9;
const TO_TWEAKS: u16 = ACTS + 10;
const TO_KINDS: u16 = ACTS + 11;
const ADD_RULE: u16 = ACTS + 12;
const DROP_RULE: u16 = ACTS + 13;
const ADD_THEN: u16 = ACTS + 14;
const DROP_THEN: u16 = ACTS + 15;
const DROP_MAP: u16 = ACTS + 16;
const LEAVE: u16 = ACTS + 17;
const CLOSE: u16 = ACTS + 18;
const COPY: u16 = 1000;
const OPEN: u16 = 1100;
const PICK_RULE: u16 = 1400;
const KNOB: u16 = 1500;
const PICK_TWEAK: u16 = 1600;
const TWEAKED: u16 = 1700;
const PICK_KIND: u16 = 1800;

/// What is being typed.
const TYPE_NAME: u8 = 1;
const TYPE_ABOUT: u8 = 2;
const TYPE_WORDS: u8 = 3;

const GOLD: Vec3 = Vec3::new(1.0, 0.82, 0.35);
const DIM: Vec3 = Vec3::new(0.6, 0.64, 0.7);
const BAD: Vec3 = Vec3::new(1.0, 0.45, 0.3);
/// Steps that can be taken back.
const BACKS: usize = 40;
const WILD: u8 = 6;
const RULES_MOST: usize = 40;

/// What the hand holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool {
    Fault,
    Low,
    #[default]
    Middle,
    High,
    Ramp,
    Ground,
    Base,
    Start,
    Ore,
    Vent,
    Prop,
    Unit,
    Region,
    Erase,
    Mirror,
}

impl Tool {
    const ALL: [Tool; 15] = [Tool::Fault, Tool::Low, Tool::Middle, Tool::High, Tool::Ramp, Tool::Ground, Tool::Base, Tool::Start, Tool::Ore, Tool::Vent, Tool::Prop, Tool::Unit, Tool::Region, Tool::Erase, Tool::Mirror];
    fn name(self) -> &'static str {
        ["FAULT", "LOW", "MIDDLE", "HIGH", "RAMP", "GROUND", "BASE", "START", "ORE", "FLUX", "THINGS", "UNITS", "REGION", "ERASE", "MIRROR"][self as usize]
    }
    fn about(self) -> &'static str {
        match self {
            Tool::Fault => "OPENS THE GROUND. NOTHING WALKS HERE, FLYERS CROSS IT.",
            Tool::Low | Tool::Middle | Tool::High => "MAKES THE GROUND THIS HIGH. WHERE HEIGHTS MEET THERE IS A CLIFF.",
            Tool::Ramp => "A WAY UP: PAINT ACROSS A CLIFF, A FEW TILES TO EACH SIDE.",
            Tool::Ground => "ANOTHER COLOR OF GROUND. ONLY FOR THE EYE.",
            Tool::Base => "ORE AND FLUX AROUND A PLACE FOR A HEADQUARTERS.",
            Tool::Start => "A PLAYER BEGINS HERE, WITH ORE AND FLUX AROUND.",
            Tool::Ore => "ONE ROCK OF ORE. DRAG FOR MORE.",
            Tool::Vent => "ONE VENT OF FLUX.",
            Tool::Prop => "THINGS THAT STAND IN THE WAY.",
            Tool::Unit => "THERE FROM THE BEGINNING, FOR ONE PLAYER OR WILD.",
            Tool::Region => "A NUMBERED PLACE FOR RULES TO SPEAK OF.",
            Tool::Erase => "TAKES AWAY WHAT STANDS HERE, AND RAMPS.",
            Tool::Mirror => "EVERYTHING ALSO HAPPENS ON THE OTHER SIDE.",
        }
    }
    /// Painted with a brush, as opposed to put down one at a time.
    fn brush(self) -> bool {
        (self as usize) <= Tool::Ground as usize || self == Tool::Erase
    }
}

/// Where everything happens a second time.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Mirror {
    None,
    #[default]
    Turned,
    Across,
    Down,
}

impl Mirror {
    const ALL: [Mirror; 4] = [Mirror::None, Mirror::Turned, Mirror::Across, Mirror::Down];
    fn name(self) -> &'static str {
        ["OFF", "HALF A TURN", "LEFT AND RIGHT", "UP AND DOWN"][self as usize]
    }
    fn of(self, land: &Land, (x, y): (i32, i32)) -> Option<(i32, i32)> {
        let (w, h) = (land.wide as i32 - 1, land.tall as i32 - 1);
        match self {
            Mirror::None => None,
            Mirror::Turned => Some((w - x, h - y)),
            Mirror::Across => Some((w - x, y)),
            Mirror::Down => Some((x, h - y)),
        }
    }
    /// Which way a base opens on the other side.
    fn turn(self, t: u8) -> u8 {
        match self {
            Mirror::None => t,
            Mirror::Turned => (t + 2) % 4,
            Mirror::Across => [1, 0, 3, 2][t as usize % 4],
            Mirror::Down => [3, 2, 1, 0][t as usize % 4],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum State {
    #[default]
    Away,
    /// Asked for; the round has not begun yet.
    Coming,
    Here,
}

#[derive(Resource, Default)]
pub struct Editor {
    state: State,
    land: Land,
    lay: Lay,
    /// The file it is kept in, without its ending.
    file: String,
    fresh: bool,
    changed: bool,
    tool: Tool,
    size: i32,
    mirror: Mirror,
    /// Which of each: ground, turn of a base, thing, unit, whose.
    skin: u8,
    turn: u8,
    prop: usize,
    kind: Option<Kind>,
    owner: u8,
    undo: Vec<Land>,
    redo: Vec<Land>,
    /// Being painted right now, and which tiles have been.
    stroke: Option<Vec<usize>>,
    last: Option<(i32, i32)>,
    rule: usize,
    then: usize,
    tweak: Option<Kind>,
    map: Option<Handle<Image>>,
    shapes: bool,
    drawn: Option<Arc<Land>>,
}

impl Editor {
    /// A round that goes on now is a map being made.
    pub fn open(&self) -> bool {
        self.state != State::Away
    }
    fn has(&self) -> bool {
        !self.land.level.is_empty() && !self.file.is_empty()
    }
    fn take(&mut self, land: Land, file: String) {
        *self = Editor { state: self.state, size: 3, turn: 0, owner: WILD, map: self.map.take(), shapes: self.shapes, fresh: true, mirror: Mirror::Turned, tool: Tool::Middle, file, ..default() };
        self.lay = Lay::of(&land);
        self.land = land;
    }
    fn remember(&mut self) {
        self.undo.push(self.land.clone());
        if self.undo.len() > BACKS {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.changed = true;
    }
    fn unit(&self) -> Kind {
        self.kind.unwrap_or_else(|| units(People::Wild).next().unwrap_or(Kind::Ore))
    }
    /// The tiles a stroke here is about.
    fn under(&self, at: (i32, i32)) -> Vec<(i32, i32)> {
        let r = self.size as f32 * 0.5;
        let n = self.size / 2 + 1;
        let near = (self.size + 1) % 2;
        let mut out = Vec::new();
        for y in -n..=n {
            for x in -n..=n {
                let far = Vec2::new(x as f32 + near as f32 * 0.5, y as f32 + near as f32 * 0.5).length();
                if far < r + 0.1 {
                    out.push((at.0 + x, at.1 + y));
                }
            }
        }
        let twice: Vec<_> = out.iter().filter_map(|p| self.mirror.of(&self.land, *p)).collect();
        out.extend(twice);
        out.retain(|p| self.land.index(p.0, p.1).is_some());
        out
    }

    fn brush(&mut self, at: (i32, i32)) {
        for (x, y) in self.under(at) {
            let Some(i) = self.land.index(x, y) else { continue };
            match self.tool {
                Tool::Fault | Tool::Low | Tool::Middle | Tool::High => (self.land.level[i], self.land.ramp[i]) = (self.tool as u8, false),
                Tool::Ramp => (self.land.level[i], self.land.ramp[i], self.land.skin[i]) = (self.land.level[i].max(1), true, 3),
                Tool::Ground => self.land.skin[i] = self.skin,
                Tool::Erase => {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    self.wipe(p, 0.8);
                    self.land.ramp[i] = false;
                }
                _ => {}
            }
            if let Some(s) = &mut self.stroke {
                s.push(i);
            }
        }
    }

    /// Takes away whatever stands within this far.
    fn wipe(&mut self, p: Vec2, r: f32) -> bool {
        let l = &mut self.land;
        let count = |l: &Land| l.starts.len() + l.ores.len() + l.vents.len() + l.props.len() + l.placed.len() + l.regions.len();
        let before = count(l);
        let near = |s: Spot, size: f32| middle(s).distance(p) < r + size;
        l.starts.retain(|s| !near(*s, 1.0));
        l.ores.retain(|o| !near(o.0, 0.3));
        l.vents.retain(|s| !near(*s, 1.0));
        l.props.retain(|(k, s)| !near(*s, if k.size() == 2 { 1.0 } else { 0.3 }));
        l.placed.retain(|b| heart(b.at, b.kind.def().size.max(1)).distance(p) >= r + b.kind.def().size as f32 * 0.4);
        while let Some(n) = l.regions.iter().position(|x| near(x.at, 0.3)) {
            l.drop_region(n);
        }
        count(l) != before
    }

    /// Whether what is held can be put here, once.
    fn fits(&self, (x, y): (i32, i32)) -> Result<(), &'static str> {
        const TAKEN: &str = "SOMETHING IS IN THE WAY";
        let Some(i) = self.land.index(x, y) else { return Err("NOT ON THE MAP") };
        let at = (x as u16, y as u16);
        let clear = |size: u8| {
            let from = crate::land::corner(at, size);
            self.land.ores.iter().all(|o| apart(from, size, o.0, 1) >= 0) && self.land.vents.iter().all(|v| apart(from, size, *v, 3) >= 0)
        };
        let flat = |size: i32| (0..size * size).all(|n| self.land.index(x - size / 2 + n % size, y - size / 2 + n / size).is_some_and(|i| self.lay.flat[i]));
        match self.tool {
            Tool::Start if self.land.starts.len() + (self.mirror != Mirror::None) as usize >= MOST => Err("SIX PLAYERS AT MOST"),
            Tool::Start | Tool::Base if !self.lay.room(&self.land, at, 5) => Err("IT NEEDS FLAT, FREE GROUND"),
            Tool::Start | Tool::Base if self.land.starts.iter().any(|s| apart(crate::land::corner(at, 5), 5, *s, 5) < 2) => Err(TAKEN),
            Tool::Ore if !clear(1) => Err(TAKEN),
            Tool::Ore | Tool::Prop if !self.lay.flat[i] => Err("IT NEEDS FLAT, FREE GROUND"),
            Tool::Vent if !clear(3) => Err(TAKEN),
            Tool::Vent if !flat(3) => Err("IT NEEDS FLAT, FREE GROUND"),
            Tool::Unit => {
                let d = self.unit().def();
                if d.size > 0 && !flat(d.size as i32) { Err("IT NEEDS FLAT, FREE GROUND") } else if d.size == 0 && !d.flies() && self.lay.hard[i] { Err("NOBODY CAN STAND HERE") } else if self.land.placed.len() >= 300 { Err("THERE ARE ENOUGH") } else { Ok(()) }
            }
            Tool::Region if self.land.regions.len() >= 30 => Err("THERE ARE ENOUGH"),
            _ => Ok(()),
        }
    }

    fn put(&mut self, at: (i32, i32)) -> Result<(), &'static str> {
        self.fits(at)?;
        let other = self.mirror.of(&self.land, at).filter(|o| *o != at);
        for (n, p) in [Some(at), other].into_iter().enumerate() {
            let Some((x, y)) = p else { continue };
            // (The other side may be another land by now.)
            if n == 1 && self.fits((x, y)).is_err() {
                continue;
            }
            let spot = (x as u16, y as u16);
            let turn = if n == 1 { self.mirror.turn(self.turn) } else { self.turn };
            match self.tool {
                Tool::Base => self.land.base(spot, turn, 1.0),
                Tool::Start => {
                    self.land.base(spot, turn, 1.0);
                    self.land.starts.push(spot);
                }
                Tool::Ore => self.land.ores.push((spot, ORE)),
                Tool::Vent => self.land.vents.push(spot),
                Tool::Prop => self.land.props.push((Prop::ALL[self.prop % Prop::ALL.len()], spot)),
                Tool::Unit => {
                    let owner = if n == 1 && self.owner < WILD { self.owner ^ 1 } else { self.owner };
                    let kind = self.unit();
                    self.land.placed.push(Placed { kind, owner, at: spot });
                }
                Tool::Region => self.land.regions.push(Region { at: spot, reach: self.size.max(2) as u16 }),
                _ => {}
            }
        }
        Ok(())
    }

    /// Another one of what is held.
    fn other(&mut self, by: i32) {
        let turn = |v: usize, of: usize| (v as i32 + by).rem_euclid(of as i32) as usize;
        match self.tool {
            Tool::Fault | Tool::Low | Tool::Middle | Tool::High => self.tool = Tool::ALL[turn(self.tool as usize, LEVELS as usize)],
            Tool::Ground => self.skin = turn(self.skin as usize, 4) as u8,
            Tool::Base | Tool::Start => self.turn = turn(self.turn as usize, 4) as u8,
            Tool::Prop => self.prop = turn(self.prop, Prop::ALL.len()),
            Tool::Unit => {
                let all = every();
                let now = all.iter().position(|k| *k == self.unit()).unwrap_or(0);
                self.kind = Some(all[turn(now, all.len())]);
            }
            _ => self.mirror = Mirror::ALL[turn(self.mirror as usize, 4)],
        }
    }
    fn which(&self) -> String {
        match self.tool {
            Tool::Ground => format!("GROUND {}", self.skin + 1),
            Tool::Base | Tool::Start => ["ORE ABOVE LEFT", "ORE ABOVE RIGHT", "ORE BELOW RIGHT", "ORE BELOW LEFT"][self.turn as usize % 4].into(),
            Tool::Prop => Prop::ALL[self.prop % Prop::ALL.len()].name().into(),
            Tool::Unit => format!("{}, {}", self.unit().def().name, whose(self.owner)),
            _ => String::new(),
        }
    }
}

/// All that can be put down or changed.
fn every() -> Vec<Kind> {
    let mut all: Vec<Kind> = units(People::Wild).collect();
    for p in People::ALL {
        all.extend(units(p));
        all.extend(buildings(p));
    }
    all
}
fn whose(owner: u8) -> String {
    if owner >= WILD { "WILD".into() } else { format!("PLAYER {}", owner + 1) }
}
fn color(owner: u8) -> Vec3 {
    if owner >= WILD { Vec3::splat(0.75) } else { crate::GAME.colors[owner as usize % crate::GAME.colors.len()] }
}

// ---- Files ----------------------------------------------------------------------------------------

const ENDING: &str = "flmap";

fn folder() -> Option<PathBuf> {
    Some(crate::folder()?.join("maps"))
}
/// All that are kept on this machine: files and what is in them.
fn files() -> Vec<(String, Land)> {
    let Some(dir) = folder().and_then(|d| std::fs::read_dir(d).ok()) else { return Vec::new() };
    let mut all: Vec<(String, Land)> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == ENDING))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), Land::read(&std::fs::read(&p).ok()?)?)))
        .collect();
    all.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    all
}
/// All that are kept here and can be played.
pub fn shelf() -> Vec<Arc<Land>> {
    files().into_iter().filter(|f| f.1.trouble().is_none()).map(|f| Arc::new(f.1)).collect()
}
/// A name no file has yet.
fn free(name: &str) -> String {
    let plain: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).take(24).collect();
    let plain = if plain.chars().all(|c| c == '-') { "map".to_string() } else { plain };
    let taken = |n: &str| folder().is_some_and(|d| d.join(format!("{n}.{ENDING}")).exists());
    std::iter::once(plain.clone()).chain((2..).map(|i| format!("{plain}-{i}"))).find(|n| !taken(n)).unwrap_or(plain)
}

impl Editor {
    fn save(&mut self) -> bool {
        let Some(dir) = folder() else { return false };
        // (Written beside it first: half a map is worse than the old one.)
        let (path, half) = (dir.join(format!("{}.{ENDING}", self.file)), dir.join(format!("{}.new", self.file)));
        let done = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&half, self.land.write())).and_then(|_| std::fs::rename(&half, &path)).is_ok();
        self.changed &= !done;
        done
    }
}

// ---- Pages ----------------------------------------------------------------------------------------

fn sizes() -> impl Iterator<Item = u16> {
    (SMALLEST..=LARGEST).step_by(8)
}

pub fn page(world: &World, n: u8) -> View<Act> {
    let e = world.resource::<Editor>();
    let own = |label: &str, n: u16| Item::new(label, Act::Own(n));
    let accent = crate::GAME.accent;
    match n {
        SHELF => {
            let mut v = View::new("MAP MAKER", accent);
            if e.has() {
                v.items.push(own("GO ON", GO_ON).value(e.land.name.clone()));
            }
            v.items.push(own("A NEW MAP", NEW));
            for (i, (_, l)) in files().iter().enumerate().take(200) {
                v.items.push(own(&l.name, OPEN + i as u16).value(format!("{} X {}", l.wide, l.tall)));
            }
            for (i, m) in maps::all().iter().enumerate() {
                v.items.push(own(&m.land.name, COPY + i as u16).value("COPY"));
            }
            v.side = vec![
                big("MAKE A PLACE TO FIGHT FOR", 20.0, accent),
                line("PAINT THE GROUND, PUT DOWN ORE AND STARTS, TRY IT AT ONCE.").size(15.0),
                gap(),
                line("RULES CAN MAKE IT A STORY: WHEN SOMEBODY COMES HERE, WHEN THIS FALLS, AFTER TWO MINUTES. UNITS CAN BE GIVEN OTHER NUMBERS.").size(15.0),
                gap(),
                line("FRIENDS NEED NO COPY. WHOEVER HOSTS SENDS THE MAP.").size(15.0).color(GOLD),
                line("COPY: BEGIN WITH A MAP THAT CAME WITH THE GAME.").size(14.0).color(DIM),
            ];
            v
        }
        MENU => {
            let mut v = View::new(e.land.name.clone(), accent);
            v.items = vec![
                own("GO ON", CLOSE),
                own("TRY IT", TRY),
                own("NAME", NAME).value(e.land.name.clone()),
                own("WHAT IT IS LIKE", ABOUT).value(if e.land.about.is_empty() { "NOTHING YET" } else { "CHANGE" }),
                own("LIGHT", MOOD).turns(e.land.mood.name()),
                own("WIDE", WIDE).turns(e.land.wide.to_string()),
                own("TALL", TALL).turns(e.land.tall.to_string()),
                own("RULES", TO_RULES).value(e.land.rules.len().to_string()),
                own("UNITS WITH OTHER NUMBERS", TO_TWEAKS).value(e.land.tweaks.len().to_string()),
                own("WHICH UNIT TO PUT DOWN", TO_KINDS).value(e.unit().def().name),
                Item::new("SETTINGS", Act::Go(Page::Settings(0))),
                own("SAVE", SAVE).value(if e.changed { "NOT SAVED" } else { "SAVED" }),
                own("DELETE THIS MAP", DROP_MAP),
                own("LEAVE", LEAVE),
            ];
            if let Some(h) = &e.map {
                v.side.push(image(h.clone(), 230.0));
            }
            let l = &e.land;
            v.side.extend([pair("STARTS", l.starts.len().to_string()), pair("ORE", l.ores.len().to_string()), pair("FLUX", l.vents.len().to_string()), pair("UNITS FROM THE BEGINNING", l.placed.len().to_string()), pair("REGIONS", l.regions.len().to_string())]);
            let what = match mode_of(l) { crate::rules::Mode::Battle => "A BATTLE: THE LAST TEAM STANDING WINS", crate::rules::Mode::Holdout => "HOLDING OUT: WAVES COME OUT OF THE FAULT", crate::rules::Mode::Story => "A STORY: ITS OWN RULES DECIDE" };
            v.side.push(line(what).size(14.0).color(GOLD));
            if let Some(t) = l.trouble() {
                v.side.push(line(t).size(15.0).color(BAD));
            }
            v
        }
        RULES => {
            let mut v = View::new("RULES", accent);
            for (i, r) in e.land.rules.iter().enumerate() {
                let shown = knobs(&e.land, &mut r.clone(), None);
                let label = shown.iter().take_while(|k| k.0 != "THEN").map(|k| k.1.clone()).collect::<Vec<_>>().join(" ");
                v.items.push(Item::new(format!("{}  {label}", i + 1), Act::Own(PICK_RULE + i as u16)).value(r.then.first().map_or("NOTHING", what)));
            }
            v.items.push(own("ANOTHER RULE", ADD_RULE).lock(e.land.rules.len() >= RULES_MOST));
            v.side = vec![
                line("WHEN SOMETHING HAPPENS, SOMETHING ELSE DOES.").size(15.0),
                gap(),
                line("A MAP WITH A RULE THAT WINS IS A STORY: ONLY ITS RULES END IT. OTHERWISE THE LAST TEAM STANDING WINS.").size(15.0),
                gap(),
                line("PUT DOWN REGIONS FIRST, FOR RULES TO SPEAK OF.").size(15.0).color(GOLD),
            ];
            v
        }
        RULE => {
            let mut v = View::new(format!("RULE {}", e.rule + 1), accent);
            let Some(rule) = e.land.rules.get(e.rule) else { return v };
            let mut n = 0;
            for (i, (label, value, typed)) in knobs(&e.land, &mut rule.clone(), None).into_iter().enumerate() {
                if label == "THEN" {
                    n += 1;
                }
                let item = Item::new(if label == "THEN" && n > 1 { "AND THEN" } else { label }, Act::Own(KNOB + i as u16));
                v.items.push(if typed { item.value(value.chars().take(24).collect::<String>()) } else { item.turns(value) });
            }
            v.items.push(own("AND THEN SOMETHING MORE", ADD_THEN).lock(rule.then.len() >= 6));
            if rule.then.len() > 1 {
                v.items.push(own("TAKE THE LAST PART AWAY", DROP_THEN));
            }
            v.items.push(own("TAKE THIS RULE AWAY", DROP_RULE));
            v.side = rule.then.iter().filter_map(|t| if let Then::Say(s) = t && !s.is_empty() { Some(line(format!("\"{s}\"")).size(16.0).color(GOLD)) } else { None }).collect();
            v
        }
        TWEAKS | KINDS => {
            let mut v = View::new(if n == TWEAKS { "UNITS WITH OTHER NUMBERS" } else { "WHICH UNIT TO PUT DOWN" }, accent);
            let tab = world.resource::<Shown>().people % (People::ALL.len() + 1);
            v.tabs = ["ANVIL COMPACT", "THE BLOOM", "THE LATTICE", "THE FAULT"].iter().enumerate().map(|(i, n)| (n.to_string(), i == tab)).collect();
            v.turners = world.resource::<Menu>().turners();
            v.shape = Shape::Cards(4);
            for (i, k) in of_tab(tab).into_iter().enumerate() {
                let t = e.land.tweaks.iter().find(|t| t.kind == k);
                let value = if n == KINDS { if e.unit() == k { "IN HAND" } else { "" }.into() } else { t.map_or("AS EVER".into(), |_| "CHANGED".to_string()) };
                v.items.push(Item::new(k.def().name, Act::Own(if n == TWEAKS { PICK_TWEAK } else { PICK_KIND } + i as u16)).value(value));
            }
            v
        }
        _ => {
            let Some(k) = e.tweak else { return View::new("", accent) };
            let mut v = View::new(k.def().name, accent);
            let t = e.land.tweaks.iter().find(|t| t.kind == k).cloned().unwrap_or(Tweak { kind: k, health: 0, damage: 0, speed: 0, cost: 0 });
            for (i, (name, v2)) in [("HEALTH", t.health), ("DAMAGE", t.damage), ("SPEED", t.speed), ("COST", t.cost)].into_iter().enumerate() {
                v.items.push(Item::new(name, Act::Own(TWEAKED + i as u16)).turns(if v2 == 0 { "AS EVER".into() } else { format!("{} %", 100 + v2 as i32 * 10) }));
            }
            v.items.push(Item::new("AS IT WAS", Act::Own(TWEAKED + 4)));
            v.side = vec![big(k.def().name, 22.0, accent), line(k.def().about).size(15.0), gap(), line("ONLY ON THIS MAP.").size(14.0).color(GOLD)];
            v
        }
    }
}

fn of_tab(tab: usize) -> Vec<Kind> {
    match People::ALL.get(tab) {
        Some(p) => units(*p).chain(buildings(*p).iter().copied()).collect(),
        None => units(People::Wild).collect(),
    }
}

// ---- Rules ----------------------------------------------------------------------------------------

fn what(t: &Then) -> &'static str {
    match t {
        Then::Say(_) => "SAY",
        Then::Spawn { .. } => "UNITS COME",
        Then::Give { .. } => "GIVE",
        Then::Show(_) => "SHOW A REGION",
        Then::Win => "WIN",
        Then::Lose => "LOSE",
    }
}

/// Every wheel of a rule: what it is called and where it stands. One can be turned.
struct Knobs {
    turn: Option<(usize, i32)>,
    out: Vec<(&'static str, String, bool)>,
}

impl Knobs {
    /// A number between two others, in steps; it goes round at the ends.
    fn number(&mut self, name: &'static str, v: i32, (low, high, step): (i32, i32, i32), show: impl Fn(i32) -> String) -> i32 {
        let v = match self.turn {
            Some((n, by)) if n == self.out.len() => {
                let new = v + by * step;
                if new > high { low } else if new < low { high } else { new }
            }
            _ => v,
        };
        self.out.push((name, show(v), false));
        v
    }
    fn who(&mut self, name: &'static str, v: u8, most: u8) -> u8 {
        self.number(name, v as i32, (0, most as i32, 1), |p| if p == 7 { "ANYONE".into() } else { whose(p as u8) }) as u8
    }
    fn region(&mut self, land: &Land, v: u8) -> u8 {
        self.number("REGION", v as i32, (0, land.regions.len().max(1) as i32 - 1, 1), |r| (r + 1).to_string()) as u8
    }
    fn kind(&mut self, v: Kind) -> Kind {
        let all = every();
        let now = all.iter().position(|k| *k == v).unwrap_or(0) as i32;
        all[self.number("WHAT", now, (0, all.len() as i32 - 1, 1), |i| all[i as usize].def().name.into()) as usize]
    }
}

fn knobs(land: &Land, rule: &mut Rule, turn: Option<(usize, i32)>) -> Vec<(&'static str, String, bool)> {
    let mut k = Knobs { turn, out: Vec::new() };
    let first = every()[0];
    let whens = |n: i32| match n {
        0 => When::At(60),
        1 => When::Every(60),
        2 => When::Enters(0, 0),
        3 => When::Has(0, first, 5),
        4 => When::Lost(0, first),
        5 => When::Gathered(0, 10),
        _ => When::After(0),
    };
    let now = match rule.when { When::At(_) => 0, When::Every(_) => 1, When::Enters(..) => 2, When::Has(..) => 3, When::Lost(..) => 4, When::Gathered(..) => 5, When::After(_) => 6 };
    let new = k.number("WHEN", now, (0, 6, 1), |n| ["AFTER A TIME", "AGAIN AND AGAIN", "SOMEBODY ENTERS", "SOMEBODY HAS", "SOMEBODY LOST ALL", "SOMEBODY GATHERED", "AFTER A RULE"][n as usize].into());
    if new != now {
        rule.when = whens(new);
    }
    let time = |s: i32| panel::clock(s as f32);
    match &mut rule.when {
        When::At(s) | When::Every(s) => *s = k.number("TIME", *s as i32, (5, 1800, 5), time) as u16,
        When::Enters(p, r) => (*p, *r) = (k.who("WHO", *p, 7), k.region(land, *r)),
        When::Has(p, kind, n) => (*p, *kind, *n) = (k.who("WHO", *p, 7), k.kind(*kind), k.number("HOW MANY", *n as i32, (1, 100, 1), |n| n.to_string()) as u8),
        When::Lost(p, kind) => (*p, *kind) = (k.who("WHO", *p, 7), k.kind(*kind)),
        When::Gathered(p, n) => (*p, *n) = (k.who("WHO", *p, 5), k.number("ORE", *n as i32, (1, 500, 1), |n| (n * 100).to_string()) as u16),
        When::After(r) => *r = k.number("RULE", *r as i32, (0, land.rules.len().max(1) as i32 - 1, 1), |r| (r + 1).to_string()) as u8,
    }
    for t in &mut rule.then {
        let now = match t { Then::Say(_) => 0, Then::Spawn { .. } => 1, Then::Give { .. } => 2, Then::Show(_) => 3, Then::Win => 4, Then::Lose => 5 };
        let make = |n: i32| match n {
            0 => Then::Say(String::new()),
            1 => Then::Spawn { kind: first, count: 4, owner: WILD, region: 0, angry: true },
            2 => Then::Give { player: 0, ore: 20, flux: 0 },
            3 => Then::Show(0),
            4 => Then::Win,
            _ => Then::Lose,
        };
        let new = k.number("THEN", now, (0, 5, 1), |n| what(&make(n)).into());
        if new != now {
            *t = make(new);
        }
        match t {
            Then::Say(s) => k.out.push(("WORDS", if s.is_empty() { "WRITE THEM".into() } else { s.clone() }, true)),
            Then::Spawn { kind, count, owner, region, angry } => {
                (*kind, *count, *owner, *region) = (k.kind(*kind), k.number("HOW MANY", *count as i32, (1, 50, 1), |n| n.to_string()) as u8, k.who("WHOSE", *owner, WILD), k.region(land, *region));
                *angry = k.number("THEY", *angry as i32, (0, 1, 1), |n| ["STAY THERE", "ATTACK"][n as usize].into()) == 1;
            }
            Then::Give { player, ore, flux } => (*player, *ore, *flux) = (k.who("TO", *player, 5), k.number("ORE", *ore as i32, (0, 500, 5), |n| (n * 10).to_string()) as u16, k.number("FLUX", *flux as i32, (0, 500, 5), |n| (n * 10).to_string()) as u16),
            Then::Show(r) => *r = k.region(land, *r),
            Then::Win | Then::Lose => {}
        }
    }
    k.out
}

// ---- What pressing does -------------------------------------------------------------------------

pub fn act(world: &mut World, n: u16, by: i32) {
    let by = if by == 0 { 1 } else { by.signum() };
    world.resource_scope(|world, mut e: Mut<Editor>| act_on(world, &mut e, n, by));
}

fn ask(world: &mut World, what: &str, n: u8) {
    let mut shell = world.resource_mut::<Shell>();
    shell.asks = what.into();
    shell.go(Page::Typing(Field::Own(n)));
}

fn act_on(world: &mut World, e: &mut Editor, n: u16, by: i32) {
    let go = |world: &mut World, p: u8| world.resource_mut::<Shell>().go(Page::Game(p));
    match n {
        GO_ON => enter(world, e),
        NEW => {
            let mut land = Land::blank(96, 96);
            land.level.fill(1);
            land.name = format!("MAP {}", files().len() + 1);
            let file = free(&land.name);
            e.take(land, file);
            enter(world, e);
        }
        COPY..OPEN => {
            if let Some(m) = maps::all().get((n - COPY) as usize) {
                let mut land = (*m.land).clone();
                land.name = format!("{} 2", land.name);
                let file = free(&land.name);
                e.take(land, file);
                enter(world, e);
            }
        }
        OPEN..PICK_RULE => {
            if let Some((file, land)) = files().into_iter().nth((n - OPEN) as usize) {
                e.take(land, file);
                enter(world, e);
            }
        }
        NAME => ask(world, "NAME OF THE MAP", TYPE_NAME),
        ABOUT => ask(world, "WHAT IT IS LIKE", TYPE_ABOUT),
        MOOD => {
            e.remember();
            let i = Mood::ALL.iter().position(|m| *m == e.land.mood).unwrap_or(0) as i32 + by;
            e.land.mood = Mood::ALL[i.rem_euclid(4) as usize];
        }
        WIDE | TALL => {
            e.remember();
            let all: Vec<u16> = sizes().collect();
            let now = if n == WIDE { e.land.wide } else { e.land.tall };
            let i = all.iter().position(|s| *s >= now).unwrap_or(0) as i32 + by;
            let new = all[i.rem_euclid(all.len() as i32) as usize];
            e.land = if n == WIDE { e.land.resized(new, e.land.tall) } else { e.land.resized(e.land.wide, new) };
            e.lay = Lay::of(&e.land);
        }
        TRY => {
            if let Some(t) = e.land.trouble() {
                world.resource_mut::<Shell>().say(t);
                return;
            }
            e.save();
            e.state = State::Away;
            world.resource_scope(|world, mut t: Mut<Table>| {
                t.trying = Some(Arc::new(e.land.clone()));
                t.tape = None;
                world.resource_scope(|world, mut room: Mut<Room>| {
                    t.fill(&room);
                    room.alone(world.resource::<Settings>());
                    room.start(0.5);
                });
            });
        }
        SAVE => {
            let ok = e.save();
            world.resource_mut::<Shell>().say(if ok { "SAVED" } else { "IT COULD NOT BE WRITTEN" });
            world.resource_mut::<Table>().own = shelf();
        }
        DROP_MAP => {
            // (Twice, because it cannot be taken back.)
            if e.then != usize::MAX {
                e.then = usize::MAX;
                world.resource_mut::<Shell>().say("PRESS AGAIN TO DELETE IT FOR GOOD");
                return;
            }
            if let Some(d) = folder() {
                let _ = std::fs::remove_file(d.join(format!("{}.{ENDING}", e.file)));
            }
            e.changed = false;
            e.file.clear();
            leave(world, e);
        }
        LEAVE => leave(world, e),
        CLOSE => world.resource_mut::<Shell>().close(),
        TO_RULES => go(world, RULES),
        TO_TWEAKS => go(world, TWEAKS),
        TO_KINDS => go(world, KINDS),
        ADD_RULE => {
            e.remember();
            e.rule = e.land.rules.len();
            e.land.rules.push(Rule { when: When::At(60), then: vec![Then::Say(String::new())] });
            go(world, RULE);
        }
        DROP_RULE => {
            if e.rule < e.land.rules.len() {
                e.remember();
                let gone = e.rule;
                e.land.rules.remove(gone);
                for r in &mut e.land.rules {
                    if let When::After(n) = &mut r.when && *n as usize > gone {
                        *n -= 1;
                    }
                }
            }
            world.resource_mut::<Shell>().back();
        }
        ADD_THEN => {
            e.remember();
            if let Some(r) = e.land.rules.get_mut(e.rule) {
                r.then.push(Then::Say(String::new()));
            }
        }
        DROP_THEN => {
            e.remember();
            if let Some(r) = e.land.rules.get_mut(e.rule).filter(|r| r.then.len() > 1) {
                r.then.pop();
            }
        }
        PICK_RULE..KNOB => {
            e.rule = (n - PICK_RULE) as usize;
            go(world, RULE);
        }
        KNOB..PICK_TWEAK => {
            let i = (n - KNOB) as usize;
            let Some(mut rule) = e.land.rules.get(e.rule).cloned() else { return };
            let shown = knobs(&e.land, &mut rule, None);
            if shown.get(i).is_some_and(|k| k.2) {
                // (Which of its parts: as many as have begun by here.)
                e.then = shown[..i].iter().filter(|k| k.0 == "THEN").count().saturating_sub(1);
                return ask(world, "WHAT IS SAID", TYPE_WORDS);
            }
            knobs(&e.land, &mut rule, Some((i, by)));
            e.remember();
            let at = e.rule;
            e.land.rules[at] = rule;
        }
        PICK_TWEAK..TWEAKED => {
            e.tweak = of_tab(world.resource::<Shown>().people % (People::ALL.len() + 1)).get((n - PICK_TWEAK) as usize).copied();
            go(world, TWEAK);
        }
        TWEAKED..PICK_KIND => {
            let Some(k) = e.tweak else { return };
            e.remember();
            let l = &mut e.land.tweaks;
            let mut t = l.iter().position(|t| t.kind == k).map(|i| l.remove(i)).unwrap_or(Tweak { kind: k, health: 0, damage: 0, speed: 0, cost: 0 });
            let one = |v: &mut i8| *v = (*v + by as i8).clamp(crate::land::TWEAK_LEAST, crate::land::TWEAK_MOST);
            match n - TWEAKED {
                0 => one(&mut t.health),
                1 => one(&mut t.damage),
                2 => one(&mut t.speed),
                3 => one(&mut t.cost),
                _ => (t.health, t.damage, t.speed, t.cost) = (0, 0, 0, 0),
            }
            if (t.health, t.damage, t.speed, t.cost) != (0, 0, 0, 0) {
                l.push(t);
            }
        }
        PICK_KIND.. => {
            e.kind = of_tab(world.resource::<Shown>().people % (People::ALL.len() + 1)).get((n - PICK_KIND) as usize).copied();
            e.tool = Tool::Unit;
            let people = world.resource::<Shown>().people % (People::ALL.len() + 1);
            if e.owner >= WILD && people < People::ALL.len() {
                e.owner = 0;
            }
            world.resource_mut::<Shell>().close();
        }
        _ => {}
    }
}

fn enter(world: &mut World, e: &mut Editor) {
    e.state = State::Coming;
    e.fresh = true;
    world.resource_mut::<Table>().tape = None;
    world.resource_scope(|world, mut room: Mut<Room>| {
        room.alone(world.resource::<Settings>());
        room.start(0.3);
    });
}

fn leave(world: &mut World, e: &mut Editor) {
    if e.changed {
        e.save();
    }
    e.state = State::Away;
    world.resource_mut::<Table>().own = shelf();
    world.resource_mut::<Room>().leave();
    world.resource_mut::<Shell>().show(&[Page::Title, Page::Game(SHELF)]);
}

// ---- The hand -------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn run(
    mut editor: ResMut<Editor>,
    mut desk: ResMut<Desk>,
    mut stage: ResMut<Stage>,
    (mut easel, mut sparks, mut hud, mut shell, mut table): (ResMut<Easel>, ResMut<Sparks>, ResMut<Hud>, ResMut<Shell>, ResMut<Table>),
    (play, menu, settings, room): (Res<Play>, Res<Menu>, Res<Settings>, Res<Room>),
    mouse: (Res<AccumulatedMouseMotion>, Res<AccumulatedMouseScroll>, Res<ButtonInput<MouseButton>>),
    windows: Query<&Window>,
    mut images: ResMut<Assets<Image>>,
    time: Res<Time>,
) {
    let (e, d) = (&mut *editor, &mut *desk);
    if let Some((n, text)) = shell.written.take_if(|w| (TYPE_NAME..=TYPE_WORDS).contains(&w.0)) {
        e.remember();
        let text: String = text.trim().to_uppercase().chars().take(90).collect();
        match n {
            TYPE_NAME if !text.is_empty() => e.land.name = text.chars().take(24).collect(),
            TYPE_ABOUT => e.land.about = text,
            _ => {
                let part = e.then;
                if let Some(Then::Say(s)) = e.land.rules.get_mut(e.rule).and_then(|r| r.then.get_mut(part)) {
                    *s = text;
                }
            }
        }
    }
    if !room.playing() {
        if e.state == State::Here {
            // (Left by the pause page: nothing is lost.)
            if e.changed {
                e.save();
            }
            e.state = State::Away;
            table.own = shelf();
        }
        if shell.page() == Some(Page::Title) && table.trying.is_some() {
            table.trying = None;
        }
        return;
    }
    // (There is no battle to pause: here that button shows what can be done with the map.)
    if e.open() && shell.page() == Some(Page::Pause) {
        shell.show(&[Page::Game(MENU)]);
    }
    if e.state == State::Away {
        return;
    }
    e.state = State::Here;
    if !e.shapes {
        e.shapes = true;
        let mut s = Sculpt::new();
        s.plain().block(Vec3::ZERO, Vec3::new(0.92, 0.03, 0.92), Vec3::ONE);
        easel.shape("tile", s);
    }
    d.told.clear();
    let dt = time.delta_secs().min(0.1);
    if e.fresh {
        e.fresh = false;
        d.look_at(Vec2::new(e.land.wide as f32, e.land.tall as f32) * 0.5);
        d.far_from(46.0);
        e.drawn = None;
    }
    let busy = shell.busy();
    (d.over, d.under, d.boxed, d.aim) = (None, None, None, None);
    desk::look(d, &mut easel, &stage, &hud, &play, &menu, &settings, &mouse, &windows, busy, dt);
    let (eye, way) = desk::ray(&easel, hud.area, d.pointer);
    let ground = stage.hit(eye, way);
    d.on_ground = ground;
    let tile = (ground.x.floor() as i32, ground.y.floor() as i32);

    // What is pressed on, if not the land.
    let scale = hud.grown().max(0.1);
    let at = d.pointer * hud.area;
    let inside = |hud: &Hud, place: At, off: Vec2, size: Vec2| {
        let from = hud.spot(place, off);
        at.cmpge(from).all() && at.cmplt(from + size * scale).all()
    };
    let over = (0..Tool::ALL.len()).find(|i| inside(&hud, At::BottomRight, place_at(*i), Vec2::splat(PLACE - 4.0)));
    let map_from = Vec2::new(RIM, -RIM - MAP);
    let on_map = inside(&hud, At::BottomLeft, map_from, Vec2::splat(MAP));
    let blocked = over.is_some() || on_map || inside(&hud, At::BottomRight, Vec2::new(-CARD, -HIGH - RIM), Vec2::new(CARD, HIGH + RIM)) || inside(&hud, At::Bottom, Vec2::new(-WIDTH * 0.5, -TALL_PANEL), Vec2::new(WIDTH, TALL_PANEL));
    if !busy {
        hands(e, d, &play, &menu, &mut hud, &mut shell, tile, over, blocked);
        if on_map && play.held(CHOOSE) {
            let k = (at - hud.spot(At::BottomLeft, map_from)) / (MAP * scale);
            let side = e.land.wide.max(e.land.tall) as f32;
            let to = k * side - (Vec2::splat(side) - Vec2::new(e.land.wide as f32, e.land.tall as f32)) * 0.5;
            d.go_to(to);
        }
    }

    // The ground is only built again when a stroke is done: it takes a moment.
    if e.stroke.is_none() && e.drawn.as_ref().is_none_or(|l| **l != e.land) {
        let new = Arc::new(e.land.clone());
        let same = e.drawn.as_ref().is_some_and(|l| (l.wide, l.tall, l.mood) == (new.wide, new.tall, new.mood) && l.level == new.level && l.ramp == new.ramp && l.skin == new.skin);
        if same { stage.things(new.clone()) } else { stage.land = Some(new.clone()) }
        e.lay = Lay::of(&new);
        let picture = panel::picture(&new);
        match &e.map {
            Some(h) => { let _ = images.insert(h, picture); }
            None => e.map = Some(images.add(picture)),
        }
        e.drawn = Some(new);
    }
    let reach = d.reach() * 1.2;
    stage.clear_up(settings.pick("quality"));
    stage::dress(&mut stage, &mut easel, &mut sparks, None, d.focus, reach, dt);
    show(e, d, &stage, &mut easel, &mut hud, &menu, &settings, tile, blocked || busy, busy);
}

const WIDTH: f32 = 560.0;
const TALL_PANEL: f32 = 114.0;

#[allow(clippy::too_many_arguments)]
fn hands(e: &mut Editor, d: &mut Desk, play: &Play, menu: &Menu, hud: &mut Hud, shell: &mut Shell, tile: (i32, i32), over: Option<usize>, blocked: bool) {
    let pad = menu.device.is_pad();
    // With the group key held, Z and Y are what they are everywhere.
    let ctrl = !pad && play.held(GROUPS);
    for i in 0..Tool::ALL.len() {
        let chosen = play.hit(slot(i as u8)) || over == Some(i) && play.hit(CHOOSE);
        if !chosen {
            continue;
        }
        if ctrl && i == 10 {
            back(e, d);
        } else if Tool::ALL[i] == Tool::Mirror {
            e.mirror = Mirror::ALL[(e.mirror as usize + 1) % 4];
            d.told.push(Told::Press);
        } else if e.tool == Tool::ALL[i] {
            // Again: another one of it.
            e.other(1);
            d.told.push(Told::Press);
        } else {
            e.tool = Tool::ALL[i];
            d.told.push(Told::Press);
        }
    }
    if pad {
        let by = play.hit(CHARGE) as i32 - play.hit(QUEUE) as i32;
        if by != 0 {
            e.tool = Tool::ALL[(e.tool as i32 + by).rem_euclid(Tool::ALL.len() as i32 - 1) as usize];
            d.told.push(Told::Press);
        }
    }
    let by = play.hit(NEXT) as i32 - play.hit(WORKER) as i32;
    if by != 0 {
        e.other(by);
        d.told.push(Told::Press);
    }
    if play.hit(ARMY) {
        if e.tool == Tool::Unit {
            e.owner = (e.owner + 1) % (WILD + 1);
        } else {
            e.size = match e.size { 1 => 2, 2 => 3, 3 => 5, 5 => 8, 8 => 13, _ => 1 };
        }
        d.told.push(Told::Press);
    }
    if play.hit(PING) {
        e.mirror = Mirror::ALL[(e.mirror as usize + 1) % 4];
        d.told.push(Told::Press);
    }
    if play.hit(BASE) {
        back(e, d);
    }
    if play.hit(ALARM) {
        match e.redo.pop() {
            Some(l) => {
                e.undo.push(std::mem::replace(&mut e.land, l));
                e.changed = true;
                d.told.push(Told::Press);
            }
            None => d.told.push(Told::No),
        }
    }
    if play.hit(CANCEL) {
        e.then = 0;
        shell.go(Page::Game(MENU));
        return;
    }
    if play.hit(CHOOSE) && !blocked {
        if e.tool.brush() {
            e.remember();
            e.stroke = Some(Vec::new());
            e.last = Some(tile);
            e.brush(tile);
            d.told.push(Told::Placed);
        } else {
            let before = e.land.clone();
            match e.put(tile) {
                Ok(()) => {
                    e.undo.push(before);
                    e.redo.clear();
                    e.changed = true;
                    e.last = Some(tile);
                    d.told.push(Told::Placed);
                }
                Err(why) => {
                    hud.toast(why, BAD);
                    d.told.push(Told::No);
                }
            }
        }
    } else if play.held(CHOOSE) && let Some(from) = e.last && from != tile {
        if e.stroke.is_some() {
            // Every tile between here and where the hand was a moment ago.
            let steps = (tile.0 - from.0).abs().max((tile.1 - from.1).abs());
            for i in 1..=steps {
                e.brush((from.0 + (tile.0 - from.0) * i / steps, from.1 + (tile.1 - from.1) * i / steps));
            }
            e.last = Some(tile);
        } else if e.tool == Tool::Ore && !blocked && e.put(tile).is_ok() {
            e.last = Some(tile);
        }
    }
    if !play.held(CHOOSE) {
        (e.stroke, e.last) = (None, None);
    }
    if play.hit(ACT) && !blocked {
        // Takes away what stands there; on bare ground it takes the height into the hand.
        let before = e.land.clone();
        let p = Vec2::new(tile.0 as f32 + 0.5, tile.1 as f32 + 0.5);
        if e.wipe(p, 0.7) {
            if let Some((x, y)) = e.mirror.of(&e.land, tile) {
                e.wipe(Vec2::new(x as f32 + 0.5, y as f32 + 0.5), 0.7);
            }
            e.undo.push(before);
            e.redo.clear();
            e.changed = true;
            d.told.push(Told::Placed);
        } else if let Some(i) = e.land.index(tile.0, tile.1) {
            e.tool = if e.land.ramp[i] { Tool::Ramp } else { Tool::ALL[e.land.level[i] as usize % LEVELS as usize] };
            d.told.push(Told::Press);
        }
    }
}

fn back(e: &mut Editor, d: &mut Desk) {
    match e.undo.pop() {
        Some(l) => {
            e.redo.push(std::mem::replace(&mut e.land, l));
            e.changed = true;
            d.told.push(Told::Press);
        }
        None => d.told.push(Told::No),
    }
}

#[allow(clippy::too_many_arguments)]
fn show(e: &Editor, d: &Desk, stage: &Stage, easel: &mut Easel, hud: &mut Hud, menu: &Menu, settings: &Settings, tile: (i32, i32), away: bool, busy: bool) {
    let l = &e.land;
    let near = |p: Vec2| p.distance(d.focus) < d.reach() * 1.25;
    for (s, _) in l.ores.iter().filter(|o| near(middle(o.0))) {
        actors::stand(easel, Kind::Ore, stage.at(middle(*s)), Vec3::ONE, (s.0 * 7 + s.1) as f32);
    }
    for s in l.vents.iter().filter(|s| near(middle(**s))) {
        actors::stand(easel, Kind::Vent, stage.at(middle(*s)), Vec3::ONE, 0.0);
    }
    for b in l.placed.iter().filter(|b| near(middle(b.at))) {
        let p = if b.kind.def().size > 0 { heart(b.at, b.kind.def().size) } else { middle(b.at) };
        let up = if b.kind.def().flies() { stage::FLIGHT } else { 0.0 };
        actors::stand(easel, b.kind, stage.at(p) + Vec3::Y * up, color(b.owner), if b.kind.is_building() { actors::HOUSE_TURN } else { 0.0 });
    }
    let mut names: Vec<(Vec3, String, Vec3)> = Vec::new();
    for (i, s) in l.starts.iter().enumerate().filter(|s| near(middle(*s.1))) {
        let p = stage.at(middle(*s));
        actors::ghost(easel, Kind::Foundry, p, Paint::Haze(color(i as u8) * 0.5));
        easel.put_light("mark", Transform::from_translation(p + Vec3::Y * 0.1).with_scale(Vec3::new(3.6, 1.0, 3.6)), Paint::Light(color(i as u8)));
        names.push((p + Vec3::Y * 3.0, format!("START {}", i + 1), color(i as u8)));
    }
    for (i, r) in l.regions.iter().enumerate().filter(|r| near(middle(r.1.at))) {
        let p = stage.at(middle(r.at));
        easel.put_light("mark", Transform::from_translation(p + Vec3::Y * 0.12).with_scale(Vec3::new(r.reach as f32, 1.0, r.reach as f32)), Paint::Light(GOLD));
        names.push((p, format!("REGION {}", i + 1), GOLD));
    }
    // What the hand would do.
    let tint = match e.tool {
        Tool::Fault => Vec3::new(1.0, 0.25, 0.05),
        Tool::Low => Vec3::new(0.35, 0.5, 0.8),
        Tool::Middle => Vec3::new(0.45, 0.8, 0.45),
        Tool::High => Vec3::new(0.95, 0.9, 0.6),
        Tool::Ramp => Vec3::new(0.9, 0.55, 0.9),
        Tool::Erase => Vec3::new(1.0, 0.2, 0.2),
        _ => Vec3::splat(0.8),
    };
    let tile_at = |easel: &mut Easel, x: i32, y: i32, c: Vec3| easel.put_light("tile", Transform::from_translation(stage.at(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)).max(Vec3::new(0.0, 0.1, 0.0)) + Vec3::Y * 0.14), Paint::Haze(c * 0.4));
    if let Some(done) = &e.stroke {
        let mut seen = std::collections::HashSet::new();
        for i in done.iter().filter(|i| seen.insert(**i)) {
            tile_at(easel, (*i % l.wide as usize) as i32, (*i / l.wide as usize) as i32, tint);
        }
    }
    if !away {
        if e.tool.brush() {
            for (x, y) in e.under(tile) {
                tile_at(easel, x, y, tint);
            }
        } else {
            let fits = e.fits(tile).is_ok();
            let c = if fits { Vec3::new(0.3, 1.0, 0.5) } else { BAD };
            for (n, p) in [Some(tile), e.mirror.of(l, tile)].into_iter().enumerate() {
                let Some((x, y)) = p.filter(|p| l.index(p.0, p.1).is_some()) else { continue };
                let spot = (x as u16, y as u16);
                let ghost = |easel: &mut Easel, k: Kind, p: Vec2| actors::ghost(easel, k, stage.at(p), Paint::Haze(c * 0.45));
                match e.tool {
                    Tool::Base | Tool::Start => {
                        let mut of = Land::blank(l.wide, l.tall);
                        of.base(spot, if n == 1 { e.mirror.turn(e.turn) } else { e.turn }, 1.0);
                        of.ores.iter().for_each(|o| ghost(easel, Kind::Ore, middle(o.0)));
                        of.vents.iter().for_each(|v| ghost(easel, Kind::Vent, middle(*v)));
                        if e.tool == Tool::Start {
                            ghost(easel, Kind::Foundry, middle(spot));
                        }
                    }
                    Tool::Ore => ghost(easel, Kind::Ore, middle(spot)),
                    Tool::Vent => ghost(easel, Kind::Vent, middle(spot)),
                    Tool::Unit => ghost(easel, e.unit(), if e.unit().def().size > 0 { heart(spot, e.unit().def().size) } else { middle(spot) }),
                    Tool::Prop => easel.put_light(&format!("{}{}", Prop::ALL[e.prop % Prop::ALL.len()].name(), l.mood as u8), Transform::from_translation(stage.at(middle(spot))), Paint::Haze(c * 0.45)),
                    Tool::Region => {
                        let r = e.size.max(2) as f32;
                        easel.put_light("mark", Transform::from_translation(stage.at(middle(spot)) + Vec3::Y * 0.12).with_scale(Vec3::new(r, 1.0, r)), Paint::Light(c));
                    }
                    _ => {}
                }
            }
        }
    }
    if busy {
        return;
    }
    let (ink, soft) = (Vec3::new(0.92, 0.95, 1.0), Vec3::new(0.7, 0.75, 0.82));
    for (p, text, c) in names {
        if let Some(at) = hud.find(&easel.eye, easel.fov, p) {
            hud.word(At::Share(at), Vec2::ZERO, 15.0, c, text);
        }
    }
    let prompt = |a| menu.prompt(settings, a);
    // The map.
    board(hud, At::BottomLeft, Vec2::new(0.0, -MAP - RIM * 2.0), Vec2::splat(MAP + RIM * 2.0));
    if let Some(h) = &e.map {
        hud.picture(At::BottomLeft, Vec2::new(RIM, -RIM - MAP), Vec2::splat(MAP), h, Vec3::ONE, 1.0);
    }
    // What is in the hand.
    board(hud, At::Bottom, Vec2::new(-WIDTH * 0.5, -TALL_PANEL), Vec2::new(WIDTH, TALL_PANEL));
    hud.loud(At::Bottom, Vec2::new(0.0, -TALL_PANEL + 20.0), 21.0, GOLD, if e.which().is_empty() { e.tool.name().to_string() } else { format!("{}: {}", e.tool.name(), e.which()) });
    hud.word(At::Bottom, Vec2::new(0.0, -TALL_PANEL + 45.0), 14.0, ink, e.tool.about());
    let mut hints = vec![format!("{}: PUT", prompt(CHOOSE)), format!("{}: TAKE AWAY", prompt(ACT))];
    if e.tool == Tool::Unit {
        hints.push(format!("{}: WHOSE", prompt(ARMY)));
    } else {
        hints.push(format!("{}: SIZE {}", prompt(ARMY), e.size));
    }
    hints.push(format!("{} {}: ANOTHER", prompt(WORKER), prompt(NEXT)));
    hud.word(At::Bottom, Vec2::new(0.0, -TALL_PANEL + 66.0), 13.0, soft, hints.join("    "));
    hud.word(At::Bottom, Vec2::new(0.0, -TALL_PANEL + 84.0), 13.0, soft, format!("{}: UNDO    {}: REDO", prompt(BASE), prompt(ALARM)));
    hud.word(At::Bottom, Vec2::new(0.0, -TALL_PANEL + 102.0), 13.0, soft, format!("{}: MIRROR {}    {}: MAP, RULES, TRY IT", prompt(PING), e.mirror.name(), prompt(CANCEL)));
    // Everything the hand can take.
    board(hud, At::BottomRight, Vec2::new(-CARD, -HIGH - RIM), Vec2::new(CARD, HIGH + RIM));
    let pad = menu.device.is_pad();
    for (i, t) in Tool::ALL.into_iter().enumerate() {
        let (at, size) = (place_at(i), PLACE - 4.0);
        let on = t == e.tool || t == Tool::Mirror && e.mirror != Mirror::None;
        hud.plate(At::BottomRight, at, Vec2::splat(size), if on { Vec3::new(0.30, 0.24, 0.10) } else { Vec3::new(0.16, 0.19, 0.24) }, 0.95, 5.0);
        if t == e.tool {
            hud.frame(At::BottomRight, at, Vec2::splat(size), GOLD, 1.0, 5.0, 2.0);
        }
        hud.word(At::BottomRight, at + Vec2::new(size - 4.0, size - 12.0), 11.5, if on { GOLD } else { ink }, t.name());
        if !pad {
            hud.word(At::BottomRight, at + Vec2::new(16.0, 11.0), 13.0, soft, prompt(slot(i as u8)));
        }
    }
    if pad {
        hud.word(At::BottomRight, Vec2::new(-RIM, -HIGH - RIM - 14.0), 14.0, soft, format!("{} {}: ANOTHER TOOL", prompt(QUEUE), prompt(CHARGE)));
    }
    hud.word(At::TopLeft, Vec2::new(16.0, 18.0), 17.0, ink, format!("{}{}", l.name, if e.changed { " *" } else { "" }));
    if let Some(t) = l.trouble() {
        hud.word(At::Top, Vec2::new(0.0, 18.0), 15.0, Vec3::new(1.0, 0.75, 0.4), t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> Editor {
        let mut e = Editor::default();
        let mut land = Land::blank(64, 64);
        land.level.fill(1);
        e.take(land, "x".into());
        e
    }

    #[test]
    fn what_is_done_here_is_done_there() {
        let mut e = editor();
        e.tool = Tool::High;
        e.brush((10, 12));
        assert_eq!((e.land.level[12 * 64 + 10], e.land.level[51 * 64 + 53]), (3, 3));
        e.lay = Lay::of(&e.land);
        e.tool = Tool::Start;
        assert!(e.put((20, 34)).is_ok());
        assert_eq!(e.land.starts, [(20, 34), (43, 29)]);
        assert_eq!((e.land.ores.len(), e.land.trouble()), (16, None));
        assert!(e.put((21, 34)).is_err());
    }

    #[test]
    fn every_wheel_of_a_rule_can_be_turned() {
        let mut land = Land::blank(64, 64);
        land.regions.push(Region { at: (30, 30), reach: 4 });
        let mut rule = Rule { when: When::At(60), then: vec![Then::Say("A".into()), Then::Win] };
        for round in 0..200 {
            let n = knobs(&land, &mut rule, None).len();
            knobs(&land, &mut rule, Some((round * 7 % n, if round % 3 == 0 { -1 } else { 1 })));
            land.rules = vec![rule.clone()];
            assert_eq!(Land::read(&land.write()).as_ref(), Some(&land));
        }
    }

    #[test]
    fn regions_are_taken_away_and_rules_still_mean_the_others() {
        let mut land = Land::blank(64, 64);
        for x in [10, 20, 30] {
            land.regions.push(Region { at: (x, 9), reach: 4 });
        }
        land.rules.push(Rule { when: When::Enters(0, 2), then: vec![Then::Show(0)] });
        land.drop_region(1);
        assert_eq!(land.rules[0], Rule { when: When::Enters(0, 1), then: vec![Then::Show(0)] });
    }
}
