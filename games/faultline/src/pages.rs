//! What is chosen before a game, the books of units and build orders, and the page after a game.

use crate::{
    data::{Kind, People, buildings, tag, units},
    mind::Level,
    odds,
    panel::{self, Portraits, clock},
    plans,
    round::{Last, Round, Tape},
    rules::Mode,
    table::{ANY, SPEEDS, Sort, Table, Who},
};
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use oz_arcade::{prelude::*, ui::image};

pub const RESULT: u8 = 0;
/// What can be done about one place at the table.
pub const PLACE: u8 = 1;
pub const UNITS: u8 = 2;
pub const ORDERS: u8 = 3;

const GAME_ACT: u16 = 0;
const MAP_ACT: u16 = 1;
const SPEED_ACT: u16 = 2;
const BOTS_ACT: u16 = 3;
const PEOPLE_ACT: u16 = 4;
const PLAN_ACT: u16 = 5;
const LOOK_ACT: u16 = 8;
const TEAM_ACT: u16 = 9;
const SHUFFLE_ACT: u16 = 10;
/// Acts about place 0, 1, ...: sit there, put a bot there, empty it, open its page.
const SIT_ACT: u16 = 130;
const BOT_ACT: u16 = 140;
const EMPTY_ACT: u16 = 150;
const OPEN_ACT: u16 = 160;
/// About the person with this number in the room.
const LOOK_ON_ACT: u16 = 170;
const AWAY_ACT: u16 = 180;
/// My people are to be these.
const THESE_ACT: u16 = 190;
/// I want to be on this team.
const SIDE_ACT: u16 = 124;
pub const WATCH_ACT: u16 = 6;
pub const EDIT_ACT: u16 = 7;
const PLACE_ACT: u16 = 100;
const DIM: Vec3 = Vec3::new(0.6, 0.64, 0.7);
const GOLD: Vec3 = Vec3::new(1.0, 0.82, 0.35);
const GOOD: Vec3 = Vec3::new(0.45, 0.95, 0.5);
const BAD: Vec3 = Vec3::new(1.0, 0.45, 0.3);

/// Pictures the pages show: maps, and the course of the last game. Which people a book is open at.
#[derive(Resource, Default)]
pub struct Shown {
    maps: Vec<(String, Handle<Image>)>,
    graph: Option<(u32, Handle<Image>)>,
    pub people: usize,
    /// The place whose page is open.
    place: usize,
}

fn accent() -> Vec3 {
    crate::GAME.accent
}
fn people_name(p: u8) -> &'static str {
    People::ALL.get(p as usize).map_or("ANY OF THEM", |p| p.name())
}
fn people_color(p: People) -> Vec3 {
    Vec3::from_array(p.color())
}
fn plan_name(people: u8, plan: u8) -> &'static str {
    if plan == ANY {
        return "NONE";
    }
    People::ALL.get(people as usize).and_then(|p| plans::of(*p).nth(plan as usize)).map_or("NONE", |p| p.name)
}

pub fn setup(world: &World) -> Vec<Item<Act>> {
    let (t, room) = (world.resource::<Table>(), world.resource::<Room>());
    let (land, _) = t.chosen();
    let map = t.theirs.as_ref().map_or(land.name.clone(), |s| s.0.clone());
    let mut out = vec![
        Item::new("GAME", Act::Own(GAME_ACT)).turns(if t.theirs.is_some() { "AS THE HOST CHOSE" } else { t.sort.name() }),
        Item::new("MAP", Act::Own(MAP_ACT)).turns(map),
    ];
    let mut levels: Vec<Level> = t.places.iter().filter_map(|p| if let Who::Bot(l) = p.who { Some(l) } else { None }).collect();
    levels.dedup();
    if t.battle() {
        out.push(Item::new("BOTS", Act::Own(BOTS_ACT)).turns(match levels[..] { [] => "NONE", [l] => l.name(), _ => "MIXED" }));
    }
    out.push(Item::new("SPEED", Act::Own(SPEED_ACT)).turns(SPEEDS[t.speed as usize % SPEEDS.len()].0));
    let _ = room;
    out
}

pub fn own(world: &World) -> Vec<Item<Act>> {
    let (t, room) = (world.resource::<Table>(), world.resource::<Room>());
    // (Whoever has no place sees on the board that they look on, and sits down there.)
    let Some(me) = t.mine(room) else { return Vec::new() };
    let p = &t.places[me];
    let color = People::ALL.get(p.people as usize).map(|p| people_color(*p));
    let mut yours = Item::new("YOUR PEOPLE", Act::Own(PEOPLE_ACT)).turns(people_name(p.people));
    if let Some(c) = color {
        yours = yours.color(c);
    }
    let mut out = Vec::new();
    if t.battle() && t.places_here() > 1 {
        out.push(Item::new("YOUR TEAM", Act::Own(TEAM_ACT)).turns(with_whom(t, room, me)));
    }
    out.push(yours);
    if room.hosting() && t.battle() && t.places_here() > 2 {
        out.push(Item::new("SHUFFLE THE TEAMS", Act::Own(SHUFFLE_ACT)));
    }
    if t.practice() {
        out.push(Item::new("BUILD ORDER", Act::Own(PLAN_ACT)).turns(plan_name(p.people, p.plan)));
    }
    if t.trying.is_some() {
        out.push(Item::new("BACK TO THE MAP", Act::Own(crate::editor::GO_ON)));
    }
    out
}

/// "TEAM A, WITH ANNA".
fn with_whom(t: &Table, room: &Room, me: usize) -> String {
    let team = t.places[me].team;
    let others: Vec<String> = t.places[..t.places_here()].iter().enumerate().filter(|(i, p)| *i != me && p.team == team).filter_map(|(_, p)| match p.who {
        Who::Person(id) => Some(room.name(id)),
        Who::Bot(_) => Some("A BOT".into()),
        Who::Nobody => None,
    }).collect();
    let letter = (b'A' + team) as char;
    match others.len() {
        0 => format!("{letter}, ALONE"),
        1 => format!("{letter}, WITH {}", others[0]),
        n => format!("{letter}, WITH {n} OTHERS"),
    }
}

/// "2 AGAINST 2".
fn sides(t: &Table) -> String {
    let mut n = [0; 6];
    for p in t.places.iter().filter(|p| p.who != Who::Nobody) {
        n[p.team as usize % 6] += 1;
    }
    let all: Vec<String> = n.iter().filter(|n| **n > 0).map(|n| n.to_string()).collect();
    if all.len() == 1 { format!("{} TOGETHER", all[0]) } else { all.join(" AGAINST ") }
}

pub fn brief(world: &World) -> Vec<Line> {
    let (t, room, shown) = (world.resource::<Table>(), world.resource::<Room>(), world.resource::<Shown>());
    let (land, mode) = t.chosen();
    let mut out = Vec::new();
    // A battle being watched again was dealt some time ago: it is not what is chosen now.
    if let Some(r) = world.get_resource::<Round>().filter(|r| r.watching.is_some())
        && let Some(deal) = &r.tape.deal
    {
        if let Some((_, h)) = shown.maps.iter().find(|m| m.0 == deal.map) {
            out.push(image(h.clone(), 190.0));
        }
        out.extend([big(deal.map.clone(), 22.0, accent()), line("THE LAST GAME, AS IT WAS PLAYED").size(14.0)]);
        out.extend(deal.places.iter().flatten().map(|p| pair(format!("{}  {}", (b'A' + p.team) as char, p.name), p.people.name()).size(15.0)));
        return out;
    }
    let name = t.theirs.as_ref().map_or(land.name.clone(), |s| s.0.clone());
    if let Some((_, h)) = shown.maps.iter().find(|m| m.0 == name) {
        out.push(image(h.clone(), 190.0));
    }
    out.push(big(name, 22.0, accent()));
    if t.theirs.is_none() {
        out.push(line(land.about.clone()).size(14.0));
        if mode == Mode::Holdout {
            out.push(line("FIFTEEN WAVES OUT OF THE FAULT. ALL OF YOU TOGETHER, OR NOBODY.").size(14.0).color(GOLD));
        }
    }
    if !room.playing() {
        let sort = if t.theirs.is_some() { String::new() } else { format!("{}, ", t.sort.name()) };
        let sort = if sort.starts_with(&sides(t)) { String::new() } else { sort };
        out.push(pair(format!("{sort}{}", sides(t)), SPEEDS[t.speed as usize % SPEEDS.len()].0).size(15.0).color(GOLD));
    }
    let standing = room.seats().iter().filter(|s| !t.places.iter().any(|p| p.who == Who::Person(s.id)) && !t.watchers.contains(&s.id)).count();
    if standing > 0 && room.hosting() {
        out.push(line(format!("NO PLACE FOR {standing} MORE ON THIS MAP: CHOOSE A LARGER GAME, OR THEY LOOK ON")).color(BAD));
    }
    if let Some(why) = t.trouble() {
        out.push(line(why).color(BAD));
    }
    if t.practice() {
        out.push(line("THE BUILD ORDER STANDS BESIDE THE PICTURE, STEP BY STEP. SET BOTS TO NONE TO HAVE THE FIELD TO YOURSELF.").size(14.0).color(GOLD));
    }
    if t.mine(room).is_none() {
        out.push(line("YOU LOOK ON: EVERYTHING, OR WHAT ONE OF THEM SEES. WITH NOBODY BUT BOTS IT IS A GAME BETWEEN THEM.").size(14.0).color(GOLD));
    }
    if let Some(p) = t.mine(room).map(|i| t.places[i]) {
        if let Some(people) = People::ALL.get(p.people as usize) {
            out.extend([gap(), big(people.name(), 19.0, people_color(*people)), line(people.how()).size(14.0)]);
        }
        if t.practice() && p.plan != ANY && let Some(plan) = People::ALL.get(p.people as usize).and_then(|q| plans::of(*q).nth(p.plan as usize)) {
            out.extend([gap(), big(plan.name, 17.0, GOLD), line(plan.about).size(14.0)]);
        }
    }
    out
}

pub fn page(world: &World, n: u8) -> View<Act> {
    match n {
        RESULT => result(world),
        PLACE => place(world),
        UNITS => book(world),
        ORDERS => orders(world),
        _ => crate::editor::page(world, n),
    }
}

const TEAMS: [Vec3; 6] = [Vec3::new(0.35, 0.65, 1.0), Vec3::new(1.0, 0.5, 0.25), Vec3::new(0.45, 0.9, 0.4), Vec3::new(0.9, 0.45, 0.95), Vec3::new(1.0, 0.85, 0.3), Vec3::new(0.35, 0.9, 0.9)];

/// Who plays with whom: a column for each team, and one for those who look on. Pressing a card sits
/// down there, or opens what else can be done about it.
pub fn board(world: &World) -> Vec<(Column, Vec<Item<Act>>)> {
    let (t, room) = (world.resource::<Table>(), world.resource::<Room>());
    if room.seats().is_empty() {
        return Vec::new();
    }
    let (n, host, battle) = (t.places_here(), room.hosting(), t.battle());
    let mine = t.mine(room);
    let mut teams: Vec<u8> = t.places[..n].iter().map(|p| p.team).chain(if battle && n > 1 { vec![0, 1] } else { Vec::new() }).collect();
    teams.sort_unstable();
    teams.dedup();
    let mut out = Vec::new();
    for team in teams {
        let mut cards = Vec::new();
        for (i, p) in t.places.iter().enumerate().take(n).filter(|(_, p)| p.team == team) {
            let (open, sit) = (Act::Own(OPEN_ACT + i as u16), Act::Own(SIT_ACT + i as u16));
            cards.push(match p.who {
                Who::Person(id) => {
                    let me = Some(i) == mine;
                    let tag = match room.seat(id) {
                        _ if me => "YOU".into(),
                        Some(s) if !s.here => "LINE BROKEN".into(),
                        _ if id == HOST => "HOST".into(),
                        Some(s) if s.ready => "READY".into(),
                        Some(s) => format!("{} MS", s.ping),
                        None => String::new(),
                    };
                    let card = Item::new(room.name(id), if me || host { open } else { Act::None }).value(people_name(p.people)).color(room.color(id));
                    card.tag(tag).mark(me)
                }
                Who::Bot(l) => Item::new(format!("{} BOT", l.name()), if host { open } else { sit }).value(if host { people_name(p.people) } else { "PRESS TO SIT HERE" }).tag(if host { "CHANGE" } else { "" }),
                Who::Nobody => Item::new("EMPTY", if host { open } else { sit }).value(if host { "SIT HERE, OR A BOT" } else { "PRESS TO SIT HERE" }),
            });
        }
        if cards.is_empty() {
            cards.push(Item::new("NOBODY YET", Act::Own(SIDE_ACT + team as u16)).value("PRESS TO BE THE FIRST"));
        }
        let ours = mine.is_some_and(|i| t.places[i].team == team);
        let title = if battle { format!("TEAM {}", (b'A' + team) as char) } else { "TOGETHER".into() };
        out.push((Column { title, note: if ours && battle { "YOUR TEAM" } else { "" }.into(), color: TEAMS[team as usize % TEAMS.len()], cards: 0 }, cards));
    }
    let mut cards: Vec<Item<Act>> = room.seats().iter().filter(|s| !t.places.iter().any(|p| p.who == Who::Person(s.id))).map(|s| {
        let me = s.id == room.me;
        Item::new(s.name.clone(), if me { Act::Own(LOOK_ACT) } else { Act::None }).value(if me { "PRESS TO PLAY" } else { "" }).color(room.color(s.id)).tag(if me { "YOU" } else { "" }).mark(me)
    }).collect();
    if mine.is_some() {
        cards.push(Item::new("LOOK ON", Act::Own(LOOK_ACT)).value("WATCH THE GAME"));
    }
    out.push((Column { title: "LOOKING ON".into(), note: String::new(), color: DIM, cards: 0 }, cards));
    out
}

/// The seat of whoever opened the room.
const HOST: u8 = 0;

/// What can be done about one place.
fn place(world: &World) -> View<Act> {
    let (t, room, shell) = (world.resource::<Table>(), world.resource::<Room>(), world.resource::<Shell>());
    let i = world.resource::<Shown>().place.min(5);
    let (p, host, n) = (t.places[i], room.hosting(), i as u16);
    let of = |what: u16| Act::Own(PLACE_ACT + n * 4 + what);
    let mut v = View::new("", accent());
    let team = |v: &mut View<Act>| {
        if t.battle() && t.places_here() > 1 {
            v.items.push(Item::new("TEAM", of(2)).turns(((b'A' + p.team) as char).to_string()));
        }
    };
    match p.who {
        Who::Person(id) if id == room.me => {
            (v.title, v.sub) = ("YOUR PEOPLE".into(), "WHOM YOU LEAD".into());
            v.items = (0..People::ALL.len() as u8).chain([ANY]).enumerate().map(|(k, q)| {
                let item = Item::new(people_name(q), Act::Own(THESE_ACT + k as u16)).value(if p.people == q { "CHOSEN" } else { "" }).mark(p.people == q);
                if let Some(q) = People::ALL.get(q as usize) { item.color(people_color(*q)) } else { item }
            }).collect();
            v.items.push(Item::new("YOUR COLOR", Act::Color).turns(format!("{}", world.resource::<Settings>().color + 1)).color(room.color(id)));
            v.side = match People::ALL.get(shell.at()) {
                Some(q) => vec![big(q.name(), 24.0, people_color(*q)), line(q.how())],
                None if shell.at() == People::ALL.len() => vec![line("LUCK DECIDES WHEN THE GAME BEGINS.")],
                None => vec![line("HOW YOUR FRIENDS KNOW YOUR PEOPLE ON THE FIELD.")],
            };
        }
        Who::Person(id) => {
            (v.title, v.sub) = (room.name(id), people_name(p.people).into());
            if host {
                team(&mut v);
                v.items.push(Item::new("LET THEM LOOK ON", Act::Own(LOOK_ON_ACT + id as u16)));
                v.items.push(Item::new("SEND THEM OUT", Act::Own(AWAY_ACT + id as u16)).value("THEY CAN COME BACK"));
            }
        }
        Who::Bot(l) => {
            (v.title, v.sub) = ("A BOT".into(), if l == Level::Unfair { "GATHERS 40% MORE THAN ANYBODY ELSE" } else { "PLAYS BY THE SAME RULES AS YOU" }.into());
            if host {
                v.items.push(Item::new("HOW GOOD", of(0)).turns(l.name()));
                v.items.push(Item::new("ITS PEOPLE", of(1)).turns(people_name(p.people)));
                v.items.push(Item::new("BUILD ORDER", of(3)).turns(if p.plan == ANY { "ANY" } else { plan_name(p.people, p.plan) }));
                team(&mut v);
                v.items.push(Item::new("SIT HERE MYSELF", Act::Own(SIT_ACT + n)).value("IT TAKES YOUR PLACE"));
                v.items.push(Item::new("TAKE IT AWAY", Act::Own(EMPTY_ACT + n)));
            }
        }
        Who::Nobody => {
            (v.title, v.sub) = ("AN EMPTY PLACE".into(), "A FRIEND WHO JOINS SITS DOWN IN IT BY THEMSELVES".into());
            if host {
                v.items.push(Item::new("PUT A BOT HERE", Act::Own(BOT_ACT + n)));
                v.items.push(Item::new("SIT HERE", Act::Own(SIT_ACT + n)));
                team(&mut v);
            }
        }
    }
    if v.items.is_empty() {
        // (The place changed while its page was open.)
        v.items.push(Item::new("BACK TO THE ROOM", Act::Back));
    }
    v
}

fn turners(v: &mut View<Act>, world: &World, names: &[&str]) {
    let now = world.resource::<Shown>().people;
    v.tabs = names.iter().enumerate().map(|(i, n)| (n.to_string(), i == now % names.len())).collect();
    v.turners = world.resource::<oz_arcade::controls::Menu>().turners();
}

/// Everyone and everything of a people, with their stories.
fn kinds(tab: usize) -> Vec<Kind> {
    match People::ALL.get(tab % TABS.len()) {
        Some(p) => units(*p).chain(buildings(*p).iter().copied()).collect(),
        None => units(People::Wild).collect(),
    }
}

const TABS: [&str; 6] = ["ANVIL COMPACT", "THE BLOOM", "THE LATTICE", "THE TOLL", "THE GALE", "THE FAULT"];

fn book(world: &World) -> View<Act> {
    let (shown, shell, pics) = (world.resource::<Shown>(), world.resource::<Shell>(), world.resource::<Portraits>());
    let mut v = View::new("UNITS AND STORIES", accent());
    turners(&mut v, world, &TABS);
    let all = kinds(shown.people);
    for k in &all {
        let d = k.def();
        let cost = if d.flux > 0 { format!("{} + {}", d.ore, d.flux) } else if d.ore > 0 { d.ore.to_string() } else { String::new() };
        v.items.push(Item::new(d.name, Act::None).value(cost));
    }
    let people = People::ALL.get(shown.people % TABS.len()).copied().unwrap_or(People::Wild);
    let Some(k) = all.get(shell.at()).copied() else { return v };
    let d = k.def();
    let c = panel::theirs(people);
    if let Some(h) = pics.seen(k, c) {
        v.side.push(image(h, 128.0));
    }
    v.side.extend([big(d.name, 25.0, people_color(people)), line(d.about).size(15.0), line(format!("\"{}\"", d.lore)).size(14.0).color(DIM.lerp(GOLD, 0.35))]);
    let tags: Vec<&str> = (0..7).map(|i| 1u8 << i).filter(|t| d.tags & t != 0 && *t != tag::BUILDING).map(tag::name).collect();
    let mut body = format!("{:.0} HULL", d.hp);
    if d.shield > 0.0 {
        body += &format!(", {:.0} SHIELD", d.shield);
    }
    if d.armor > 0.0 {
        body += &format!(", {:.0} ARMOR", d.armor);
    }
    v.side.push(pair(body, tags.join(", ")).size(14.0));
    if k.is_unit() {
        v.side.push(pair(format!("SPEED {:.1}", d.speed), format!("SEES {:.0}", d.sight)).size(14.0));
    }
    for a in d.arms {
        let more = if a.versus != 0 { format!(" ({:.0} TO {})", a.damage + a.bonus, tag::name(a.versus)) } else { String::new() };
        let at = match (a.ground, a.air) { (true, true) => "GROUND AND AIR", (false, _) => "AIR ONLY", _ => "GROUND" };
        v.side.push(pair(format!("{}: {:.0}{}{more}", a.name, a.damage, if a.hits > 1 { format!(" x{}", a.hits) } else { String::new() }), format!("REACH {:.1}, {at}", a.range.max(0.1))).size(14.0));
    }
    for s in d.skills {
        let q = s.def();
        v.side.push(line(format!("{}: {}", q.name, q.about)).size(13.0).color(Vec3::new(0.82, 0.68, 1.0)));
    }
    if k.is_army() && d.armed() {
        let (good, bad) = odds::likes(k);
        let names = |all: Vec<Kind>| all.iter().map(|k| k.def().name).collect::<Vec<_>>().join(", ");
        if !good.is_empty() {
            v.side.extend([line("GOOD AGAINST").size(12.0).color(GOOD), line(names(good)).size(14.0)]);
        }
        if !bad.is_empty() {
            v.side.extend([line("BEATEN BY").size(12.0).color(BAD), line(names(bad)).size(14.0)]);
        }
    }
    if !d.needs.is_empty() {
        v.side.push(line(format!("NEEDS {}", d.needs.iter().map(|n| n.def().name).collect::<Vec<_>>().join(" AND "))).size(13.0).color(DIM));
    }
    v
}

fn orders(world: &World) -> View<Act> {
    let (shown, shell) = (world.resource::<Shown>(), world.resource::<Shell>());
    let mut v = View::new("BUILD ORDERS", accent());
    turners(&mut v, world, &TABS[..People::ALL.len()]);
    let people = People::ALL[shown.people % People::ALL.len()];
    v.items = plans::of(people).map(|p| Item::new(p.name, Act::None).value(match p.push { 0..=280 => "EARLY", 281..=480 => "MIDDLE", _ => "LATE" })).collect();
    let Some(p) = plans::of(people).nth(shell.at()) else { return v };
    v.side.extend([big(p.name, 25.0, people_color(people)), line(p.about).size(15.0), gap()]);
    // (Two steps to a line: they are many.)
    for two in p.steps.chunks(2) {
        let s = |x: &(u8, plans::Step)| format!("{}  {}", x.0, x.1.name());
        v.side.push(pair(s(&two[0]), two.get(1).map_or(String::new(), s)).size(14.0));
    }
    v.side.extend([gap(), line("AND THEN").size(12.0).color(DIM), line(p.army.iter().map(|(k, _)| k.def().name).collect::<Vec<_>>().join(", ")).size(14.0), line(format!("FIRST ATTACK AROUND {}", clock(p.push as f32))).size(14.0).color(GOLD)]);
    v
}

fn result(world: &World) -> View<Act> {
    let room = world.resource::<Room>();
    let Some(last) = &world.resource::<Round>().last else { return View::new("IT IS OVER", accent()) };
    let title = match last.won {
        Some(true) if last.mode == Mode::Holdout => "THE FAULT IS QUIET",
        Some(true) => "VICTORY",
        Some(false) => "DEFEAT",
        None if last.winner == crate::rules::DRAW => "A DRAW",
        None => "IT IS OVER",
    };
    let mut v = View::new(title, if last.won == Some(false) { BAD } else { accent() });
    v.sub = format!("{}   {}{}", last.deal.map, clock(last.seconds), if last.mode == Mode::Holdout { format!("   WAVE {}", last.wave) } else { String::new() });
    v.clear = true;
    if room.hosting() {
        v.items.push(Item::new("AGAIN", Act::Begin));
    }
    v.items.push(Item::new(if room.online() { "BACK TO THE ROOM" } else { "CHANGE SOMETHING" }, Act::Back));
    if world.resource::<Table>().trying.is_some() {
        v.items.push(Item::new("BACK TO THE MAP", Act::Own(crate::editor::GO_ON)));
    }
    if !room.online() && Tape::there() {
        v.items.push(Item::new("WATCH IT AGAIN", Act::Own(WATCH_ACT)));
    }
    if let Some((_, h)) = world.resource::<Shown>().graph.as_ref() {
        v.side.extend([line("WORTH OF THE ARMIES, MINUTE BY MINUTE").size(13.0).color(DIM), image(h.clone(), GRAPH_SHOWN)]);
    }
    for (name, color, team, t) in &last.tales {
        v.side.push(big(format!("{name}{}", if *team == last.winner { "   WON" } else { "" }), 18.0, *color));
        v.side.push(pair(format!("GATHERED {}", t.mined + t.drawn), format!("LARGEST ARMY {}", t.best)).size(14.0));
        v.side.push(pair(format!("MADE {}, LOST {}", t.made, t.lost), format!("DESTROYED {}", t.broke)).size(14.0));
        if let Some((kind, worth)) = t.felled.iter().max_by_key(|f| (f.1, f.0 as usize)) {
            v.side.push(pair("BEST OF THEM", format!("{}, {worth}", kind.def().name)).size(14.0).color(*color));
        }
    }
    v
}

// ---- Pictures ------------------------------------------------------------------------------------

const GRAPH: usize = 360;
const GRAPH_SHOWN: f32 = 230.0;

/// Everyone's army over time, in their colors.
fn graph(last: &Last) -> Image {
    let n = GRAPH;
    let mut data = vec![0u8; n * n * 4];
    for px in data.chunks_mut(4) {
        px.copy_from_slice(&[8, 11, 16, 235]);
    }
    let long = last.tales.iter().map(|t| t.3.line.len()).max().unwrap_or(0).max(2);
    let high = last.tales.iter().flat_map(|t| t.3.line.iter().map(|l| l.0)).max().unwrap_or(0).max(500) as f32 * 1.08;
    let mut dot = |x: f32, y: f32, r: f32, c: Vec3, a: f32| {
        let k = r.ceil() as i32 + 1;
        for dy in -k..=k {
            for dx in -k..=k {
                let (px, py) = (x as i32 + dx, y as i32 + dy);
                if px < 0 || py < 0 || px >= n as i32 || py >= n as i32 {
                    continue;
                }
                let far = Vec2::new(px as f32 + 0.5 - x, py as f32 + 0.5 - y).length();
                let k = (r + 0.5 - far).clamp(0.0, 1.0) * a;
                let i = (py as usize * n + px as usize) * 4;
                for (j, v) in [c.x, c.y, c.z].into_iter().enumerate() {
                    data[i + j] = (data[i + j] as f32 * (1.0 - k) + v.min(1.0) * 255.0 * k) as u8;
                }
            }
        }
    };
    // A faint line for every five minutes, and for every quarter of the height.
    for i in 0..n {
        for q in 1..4 {
            dot(i as f32, (n * q / 4) as f32, 0.4, Vec3::splat(0.35), 0.35);
        }
        for m in (60..long).step_by(60) {
            dot(m as f32 / (long - 1) as f32 * n as f32, i as f32, 0.4, Vec3::splat(0.35), 0.35);
        }
    }
    for (_, color, _, t) in &last.tales {
        let at = |i: usize| Vec2::new(i as f32 / (long - 1) as f32 * (n - 6) as f32 + 3.0, (n - 4) as f32 - t.line[i].0 as f32 / high * (n - 8) as f32);
        for i in 1..t.line.len() {
            let (a, b) = (at(i - 1), at(i));
            let steps = (a.distance(b) * 1.5) as usize + 1;
            for s in 0..steps {
                let p = a.lerp(b, s as f32 / steps as f32);
                dot(p.x, p.y, 1.5, *color, 0.9);
            }
        }
    }
    Image::new(Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

/// Makes the pictures the open page needs.
pub fn pictures(mut shown: ResMut<Shown>, table: Res<Table>, round: Res<Round>, shell: Res<Shell>, mut pics: ResMut<Portraits>, mut images: ResMut<Assets<Image>>) {
    if !shell.busy() {
        return;
    }
    let mut want = vec![table.chosen().0];
    if let Some(name) = table.theirs.as_ref().map(|s| &s.0) {
        want = (0..table.maps()).map(|i| table.land(i).0).filter(|l| l.name == *name).take(1).collect();
    }
    for land in want {
        if !shown.maps.iter().any(|m| m.0 == land.name) || table.is_changed() && table.trying.is_some() {
            shown.maps.retain(|m| m.0 != land.name);
            let h = images.add(panel::picture(&land));
            shown.maps.push((land.name.clone(), h));
        }
    }
    if let Some(last) = &round.last && shown.graph.as_ref().is_none_or(|g| g.0 != last.no) {
        shown.graph = Some((last.no, images.add(graph(last))));
    }
    if shell.page() == Some(Page::Game(UNITS)) {
        let c = panel::theirs(People::ALL.get(shown.people % TABS.len()).copied().unwrap_or(People::Wild));
        if let Some(k) = kinds(shown.people).get(shell.at()) {
            pics.want(*k, c);
        }
    }
}

// ---- Choosing -------------------------------------------------------------------------------------

pub fn act(world: &mut World, n: u16, by: i32) {
    if n == oz_arcade::shell::TAB_ACT {
        let of = if world.resource::<Shell>().page() == Some(Page::Game(ORDERS)) { People::ALL.len() } else { TABS.len() } as i32;
        let mut s = world.resource_mut::<Shown>();
        // (Turned by one, or a tab was pressed: then it is its number and one more.)
        s.people = if by.abs() > 100 { (s.people as i32 % of + by.signum()).rem_euclid(of) as usize } else { (by - 1).clamp(0, of - 1) as usize };
        return;
    }
    if n >= crate::editor::ACTS {
        return crate::editor::act(world, n, by);
    }
    let once = by == 0;
    let by = if once { 1 } else { by.signum() };
    if n == WATCH_ACT {
        return watch(world);
    }
    if n == EDIT_ACT {
        world.resource_mut::<Shell>().go(Page::Game(crate::editor::SHELF));
        return;
    }
    let turn = |v: usize, of: usize| (v as i32 + by).rem_euclid(of.max(1) as i32) as usize;
    world.resource_scope(|world, mut t: Mut<Table>| {
        world.resource_scope(|world, mut room: Mut<Room>| {
            let host = room.hosting();
            match n {
                GAME_ACT if host => {
                    t.trying = None;
                    let all = Sort::ALL;
                    let mut i = turn(all.iter().position(|s| *s == t.sort).unwrap_or(0), all.len());
                    // (Maps of one's own, only if there are any.)
                    while t.fitting(all[i]).is_empty() {
                        i = turn(i, all.len());
                    }
                    t.sort = all[i];
                    world.resource_mut::<Profile>().set("sort", i as i64 + 1);
                    t.map = t.fitting(all[i])[0];
                    t.fill(&room);
                    if let Some(mine) = t.mine(&room).filter(|_| all[i] == Sort::Practice) {
                        // (It is what one came for.)
                        let p = &mut t.places[mine];
                        (p.people, p.plan) = (if p.people == ANY { 0 } else { p.people }, 0);
                    }
                }
                MAP_ACT if host => {
                    t.trying = None;
                    let fits = t.fitting(t.sort);
                    if !fits.is_empty() {
                        t.map = fits[turn(fits.iter().position(|m| *m == t.map).unwrap_or(0), fits.len())];
                    }
                    t.fill(&room);
                }
                SPEED_ACT if host => t.speed = turn(t.speed as usize, SPEEDS.len()) as u8,
                SHUFFLE_ACT if host => {
                    let luck = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
                    t.shuffle(luck);
                }
                SIT_ACT..BOT_ACT => {
                    let to = (n - SIT_ACT) as usize;
                    if host {
                        if t.mine(&room).is_none() {
                            // (Room is made first, for whoever only looked on.)
                            t.places[to].who = Who::Nobody;
                            t.watch(&room, false);
                        }
                        if let Some(i) = t.mine(&room) {
                            t.sit(i, to);
                        }
                    } else {
                        t.ask_for(to);
                    }
                    leave_place(world);
                }
                BOT_ACT..EMPTY_ACT if host => {
                    let (i, level) = ((n - BOT_ACT) as usize, t.level);
                    t.places[i] = crate::table::Place { who: Who::Bot(level), people: ANY, plan: ANY, team: t.places[i].team };
                }
                EMPTY_ACT..OPEN_ACT if host => {
                    t.places[(n - EMPTY_ACT) as usize].who = Who::Nobody;
                    leave_place(world);
                }
                OPEN_ACT..LOOK_ON_ACT => {
                    world.resource_mut::<Shown>().place = (n - OPEN_ACT) as usize;
                    world.resource_mut::<Shell>().go(Page::Game(PLACE));
                }
                LOOK_ON_ACT..AWAY_ACT if host => {
                    t.look_on((n - LOOK_ON_ACT) as u8, &room);
                    leave_place(world);
                }
                AWAY_ACT..THESE_ACT if host => {
                    room.send_away((n - AWAY_ACT) as u8);
                    leave_place(world);
                }
                SIDE_ACT..SIT_ACT => {
                    if let Some(i) = t.mine(&room) {
                        side_with(&mut t, &room, i, (n - SIDE_ACT) as u8);
                    }
                }
                THESE_ACT..crate::editor::ACTS => {
                    if let Some(i) = t.mine(&room) {
                        let k = (n - THESE_ACT) as usize;
                        lead(&mut t, i, if k < People::ALL.len() { k as u8 } else { ANY }, host);
                        world.resource_mut::<Profile>().set("people", t.wish.people as i64);
                    }
                    leave_place(world);
                }
                PEOPLE_ACT if once => {
                    if let Some(i) = t.mine(&room) {
                        world.resource_mut::<Shown>().place = i;
                        world.resource_mut::<Shell>().go(Page::Game(PLACE));
                    }
                }
                BOTS_ACT if host => {
                    // None, then one after the other.
                    let now = t.places.iter().find_map(|p| if let Who::Bot(l) = p.who { Level::ALL.iter().position(|x| *x == l) } else { None }).map_or(0, |i| i + 1);
                    let next = turn(now, Level::ALL.len() + 1);
                    t.bots(next.checked_sub(1).map(|i| Level::ALL[i]));
                }
                LOOK_ACT => {
                    let playing = t.mine(&room).is_some();
                    t.watch(&room, playing);
                    if let Some(free) = (0..t.places_here()).find(|i| !matches!(t.places[*i].who, Who::Person(_))).filter(|_| !playing && !host) {
                        t.ask_for(free);
                    }
                }
                TEAM_ACT => {
                    if let Some(i) = t.mine(&room) {
                        let team = t.next_team(i, by);
                        side_with(&mut t, &room, i, team);
                    }
                }
                PEOPLE_ACT | PLAN_ACT => {
                    if let Some(i) = t.mine(&room) {
                        choose(&mut t, &room, i, if n == PEOPLE_ACT { 1 } else { 3 }, by, host);
                        let people = t.places[i].people;
                        world.resource_mut::<Profile>().set("people", people as i64);
                    }
                }
                PLACE_ACT..SIDE_ACT => {
                    let (i, c) = (((n - PLACE_ACT) / 4) as usize % 6, (n - PLACE_ACT) % 4);
                    choose(&mut t, &room, i, c, by, host);
                }
                _ => {}
            }
        });
    });
}

/// One of the four things about a place: who, which people, which side, which build order.
fn choose(t: &mut Table, room: &Room, i: usize, what: u16, by: i32, host: bool) {
    let mine = t.places[i].who == Who::Person(room.me);
    let next = |v: u8, of: u8| {
        // `ANY` stands behind the last.
        let k = if v == ANY { of as i32 } else { v as i32 };
        let k = (k + by).rem_euclid(of as i32 + 1);
        if k == of as i32 { ANY } else { k as u8 }
    };
    let mut p = t.places[i];
    match what {
        0 if host => {
            p.who = match p.who {
                Who::Nobody => Who::Bot(Level::Easy),
                Who::Bot(l) => {
                    let k = Level::ALL.iter().position(|x| *x == l).unwrap_or(0) as i32 + by;
                    Who::Bot(Level::ALL[k.rem_euclid(Level::ALL.len() as i32) as usize])
                }
                who => who,
            };
            if p.who != t.places[i].who && t.places[i].who == Who::Nobody {
                (p.people, p.plan) = (ANY, ANY);
            }
        }
        1 if mine || host => {
            p.people = next(p.people, People::ALL.len() as u8);
            p.plan = if t.practice() && mine && p.people != ANY { 0 } else { ANY };
        }
        2 if mine || host => {
            let n = t.places_here();
            // (With more places, any of them may be a team of its own.)
            let team = if n == 2 { t.next_team(i, by) } else { (p.team as i32 + by).rem_euclid(n.clamp(2, 6) as i32) as u8 };
            if n == 2 {
                return side_with(t, room, i, team);
            }
            p.team = team;
        }
        3 if mine || host => p.plan = next(p.plan, People::ALL.get(p.people as usize).map_or(0, |q| plans::of(*q).count() as u8)),
        _ => return,
    }
    if mine {
        t.wish = crate::table::Wish { people: p.people, place: i as u8, team: p.team, plan: p.plan, watch: false };
    }
    if host {
        t.places[i] = p;
    }
}

/// Back from the page of a place to the room, if it was opened from there.
fn leave_place(world: &mut World) {
    let mut shell = world.resource_mut::<Shell>();
    if shell.page() == Some(Page::Game(PLACE)) {
        shell.back();
    }
}

/// These people for me.
fn lead(t: &mut Table, i: usize, people: u8, host: bool) {
    let plan = if t.practice() && people != ANY { 0 } else { ANY };
    t.wish = crate::table::Wish { people, place: i as u8, team: t.places[i].team, plan, watch: false };
    if host {
        (t.places[i].people, t.places[i].plan) = (people, plan);
    }
}

/// Goes over to a team; a guest asks the host for it.
fn side_with(t: &mut Table, room: &Room, i: usize, team: u8) {
    let p = t.places[i];
    if p.who == Who::Person(room.me) {
        t.wish = crate::table::Wish { people: p.people, place: i as u8, team, plan: p.plan, watch: false };
    }
    if room.hosting() {
        t.change_team(i, team);
    }
}

fn watch(world: &mut World) {
    let Some(tape) = Tape::read() else {
        world.resource_mut::<Shell>().say("NO GAME HAS BEEN KEPT YET");
        return;
    };
    world.resource_mut::<Table>().tape = Some(tape);
    world.resource_scope(|world, mut room: Mut<Room>| {
        let settings = world.resource::<Settings>();
        room.alone(settings);
        room.start(0.6);
    });
}

pub fn pack(world: &World) -> Vec<u8> {
    world.resource::<Table>().pack()
}
pub fn unpack(world: &mut World, bytes: &[u8]) {
    world.resource_mut::<Table>().bypass_change_detection().unpack(bytes);
}
