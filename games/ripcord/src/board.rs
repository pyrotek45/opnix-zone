//! Words, numbers and bars over the picture: in the town, and at a dish.

use crate::{
    battle::{Battle, Kind, Stage, Who},
    city::{self, CITY, Shop},
    below, chart,
    doings::{self, Catch},
    folk::{self, HOMES},
    pages::{self, DISTRICT_NAMES, GREEN_NAMES},
    party,
    parts::Slot,
    purse::{self, Found, PACKS},
    scene::{self, head, side_color},
    story,
    town::{BAG, LEAVES, DASH, Event, GUARD, MAP, NEAR, PARTY, POINT, Near, POWER, SLAM, TRICK, Town, name, stand},
};
use bevy::math::Vec3Swizzles;
use oz_arcade::{controls::Menu, prelude::*};

const GOLD: Vec3 = Vec3::new(1.0, 0.8, 0.3);
const RED: Vec3 = Vec3::new(1.0, 0.25, 0.18);
const GREY: Vec3 = Vec3::splat(0.7);
const LILAC: Vec3 = Vec3::new(0.78, 0.62, 1.0);
const GREEN: Vec3 = Vec3::new(0.4, 1.0, 0.5);
const SPRING: Vec3 = scene::SPRING;
const BLUE: Vec3 = Vec3::new(0.4, 0.75, 1.0);

#[derive(Default)]
pub struct Memo {
    quarter: Option<u8>,
    sign: f32,
    /// Spin as the bar shows it: it follows, so a loss is seen.
    spin: Vec<f32>,
    /// How hard this player was just hit, and how long the last row of blows is still told of.
    hurt: f32,
    row: (u8, f32),
}

#[allow(clippy::too_many_arguments)]
pub fn show(mut hud: ResMut<Hud>, r: Res<Town>, room: Res<Room>, shell: Res<Shell>, easel: Res<Easel>, profile: Res<Profile>, settings: Res<Settings>, menu: Res<Menu>, time: Res<Time>, scene: Res<scene::Scene>, mut m: Local<Memo>) {
    if !room.playing() {
        *m = Memo::default();
        return;
    }
    news(&mut hud, &r, &room);
    let hud = &mut *hud;
    if shell.page() == Some(Page::Game(pages::MAP)) && scene.film.is_empty() {
        chart::large(hud, &r, &room, &profile, party::places(&profile).get(shell.cursor()).copied());
    }
    if shell.busy() || !scene.film.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    let ask = |d: Do| menu.prompt(&settings, d);
    let mine = r.mine(room.me);
    let seen = mine.map(|(b, i)| (b, Some(i))).or_else(|| r.watch.and_then(|s| r.at(s)).map(|b| (b, None)));
    if let Some((b, i)) = seen {
        let b = &r.all.battles[b].1;
        battle(hud, &profile, &easel, b, i, &room, &r, &ask, settings.on("show_tips"), &mut m, dt);
        return;
    }
    town(hud, &easel, &r, &room, &profile, &settings, &ask, &mut m, dt);
}

fn news(hud: &mut Hud, r: &Town, room: &Room) {
    for e in &r.events {
        match e {
            Event::Found(Found::Coins(n)) => hud.toast(format!("{n} COINS IN THE CRATE"), GOLD),
            Event::Found(Found::Part(id, new)) => hud.toast(format!("IN THE CRATE: {}{}", id.part().name, if *new { ", NEW" } else { "" }), id.part().rare.color()),
            Event::Found(Found::Pack(k)) => hud.toast(format!("A {} IN THE CRATE! OPEN IT AT {}", PACKS[*k].name, Shop::Packs.name()), GOLD),
            Event::Busy => hud.toast("NOT NOW: THEY ARE PLAYING, OR NO DISH IS FREE", GREY),
            Event::No(id) => hud.toast(format!("{} SAYS NO", room.name(*id)), room.color(*id)),
            Event::Gave(id, part) => hud.toast(format!("{} GIVES YOU {}", room.name(*id), part.part().name), part.part().rare.color()),
            Event::Watched(n) => hud.toast(format!("+{n} COINS FOR CHEERING"), GOLD),
            Event::Won(who) => hud.toast(format!("{who} WINS"), Vec3::ONE),
            Event::Begins | Event::Hello => {}
            Event::Quit(0) => hud.toast("YOU GAVE UP. NO HARM DONE", GREY),
            Event::Quit(n) => hud.toast(format!("YOU GAVE UP. THAT COST {n} COINS"), RED),
            Event::Court(k) => hud.toast(format!("YOU FOUND {}. IT IS ON NO MAP BUT YOURS", folk::COURTS[*k]), GREEN),
            Event::Paid(what) => hud.toast(format!("CHAPTER DONE: {what}"), GOLD),
            Event::Spring(n, pack) => {
                hud.toast(format!("A SPRING! {n} OF {}", city::SPRINGS), SPRING);
                if let Some(k) = pack {
                    hud.toast(format!("{n} SPRINGS: A {} WAITS FOR YOU", PACKS[*k].name), GOLD);
                }
            }
            Event::Parcel => if let Some(job) = &r.job { hud.toast(format!("{}, FOR {}. RUN!", job.what, folk::person(job.who).name), BLUE) },
            Event::Brought(n) => hud.toast(format!("IN TIME! +{n} COINS"), GOLD),
            Event::Cold => hud.toast("TOO LATE. NOBODY WANTS IT NOW", RED),
            Event::Landed(what) => match what {
                Catch::Junk(what, n) => hud.toast(format!("{what}: +{n} COINS"), GREY),
                Catch::Scrap(n) => hud.toast(format!("RUSTY, BUT GOOD: +{n} SCRAP"), BLUE),
                Catch::Part(id, new) => hud.toast(format!("SOMEBODY LOST THIS: {}{}", id.part().name, if *new { ", NEW" } else { "" }), id.part().rare.color()),
                Catch::Pack(k) => hud.toast(format!("A {}, STILL DRY INSIDE!", PACKS[*k].name), GOLD),
            },
            Event::Slipped => hud.toast("IT SLIPPED OFF", GREY),
            Event::Shut => hud.toast("THE LIFT DOES NOT MOVE. SOMEBODY HAS TO UNLOCK IT FIRST", GREY),
            Event::Duet(n) => hud.toast(format!("A DUET: {}", crate::extras::DUETS[*n].wakes.name), LILAC),
            Event::Promised => hud.toast("PROMISED. IT IS IN YOUR BAG UNDER FAVOURS", LILAC),
            Event::Thanked(n) => hud.toast(format!("THANKS! +{} COINS, AND A BETTER NAME", story::FAVOURS[*n].coins), GOLD),
            Event::Marked(id) => if *id != room.me && let Some(m) = r.marks.iter().find(|m| m.from == *id) { hud.toast(format!("{}: {}", room.name(*id), if m.what == party::Point::Here { "LOOK HERE".into() } else { m.told() }), room.color(*id)) },
            Event::Cast | Event::Bites | Event::Pull(_) | Event::Lift | Event::Struck => {}
            Event::Rank(k) => hud.toast(format!("NOW THEY CALL YOU {}", purse::RANKS[*k].0), LILAC),
        }
    }
}

// ---- In the town ----------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn town(hud: &mut Hud, easel: &Easel, r: &Town, room: &Room, p: &Profile, settings: &Settings, ask: &dyn Fn(Do) -> String, m: &mut Memo, dt: f32) {
    let me = r.me.at.xz();
    let (level, xp) = purse::level(p);
    // (A shade behind it all: the evening sky is as bright as the words.)
    hud.plate(At::TopLeft, Vec2::new(14.0, 14.0), Vec2::new(216.0, 138.0), Vec3::new(0.0, 0.004, 0.012), 0.5, 10.0);
    hud.loud(At::TopLeft, Vec2::new(28.0, 34.0), 26.0, Vec3::ONE, format!("LEVEL {level}"));
    hud.bar(At::TopLeft, Vec2::new(28.0, 54.0), Vec2::new(170.0, 6.0), if level < purse::TOP_LEVEL { xp as f32 / purse::step(level) as f32 } else { 1.0 }, GOLD);
    hud.word(At::TopLeft, Vec2::new(28.0, 76.0), 17.0, GOLD, format!("{} COINS", purse::coins(p)));
    for d in 0..if p.get("below") > 0 { folk::PEOPLES } else { folk::DISTRICTS } {
        let have = purse::has_badge(p, d);
        hud.diamond(At::TopLeft, Vec2::new(36.0 + d as f32 * 24.0, 102.0), if have { 9.0 } else { 6.0 }, if have { HOMES[d].color() } else { Vec3::splat(0.25) }, 0.95);
    }
    // What people call one, and how far it is to the next word.
    let (rank, rep) = (purse::rank(p), purse::rep(p));
    hud.word(At::TopLeft, Vec2::new(28.0, 128.0), 17.0, LILAC, purse::RANKS[rank].0);
    if let Some(next) = purse::RANKS.get(rank + 1) {
        let from = purse::RANKS[rank].1;
        hud.bar(At::TopLeft, Vec2::new(28.0, 141.0), Vec2::new(120.0, 4.0), (rep - from) as f32 / (next.1 - from) as f32, LILAC);
    }
    // The story, in one line.
    let c = story::trail(p, me);
    let todo = if c.need > 1 { format!("{}  ({} OF {})", c.todo, c.have, c.need) } else { c.todo.into() };
    hud.plate(At::TopLeft, Vec2::new(14.0, 158.0), Vec2::new(28.0 + todo.len() as f32 * 8.3, 46.0), Vec3::new(0.0, 0.004, 0.012), 0.5, 10.0);
    hud.word(At::TopLeft, Vec2::new(28.0, 172.0), 13.0, GREY, c.title);
    hud.word(At::TopLeft, Vec2::new(28.0, 191.0), 15.0, Vec3::ONE, todo);
    let packs: i64 = (0..PACKS.len()).map(|k| purse::free_packs(p, k)).sum();
    if packs > 0 {
        hud.word(At::TopLeft, Vec2::new(28.0, 218.0), 15.0, GREEN, format!("{packs} PACK{} WAIT{} AT {}", if packs > 1 { "S" } else { "" }, if packs > 1 { "" } else { "S" }, Shop::Packs.name()));
    }
    if purse::points_left(p) > 0 {
        hud.word(At::TopLeft, Vec2::new(28.0, 238.0), 15.0, GREEN, format!("A TALENT TO LEARN: {}", ask(BAG)));
    }
    chart::small(hud, r, room, p, settings.on("map_turns"));
    friends(hud, r, room);
    if settings.on("signs") {
        chart::in_street(hud, &easel.eye, easel.fov, r, room, p);
    }
    // Where one is, when it changes.
    let place = place_of(me);
    if m.quarter != Some(place) {
        (m.quarter, m.sign) = (Some(place), 3.5);
    }
    if m.sign > 0.0 {
        m.sign -= dt;
        let a = m.sign.min(1.0);
        let (title, about, hue) = match place as usize {
            0 => ("THE PLAZA".to_string(), "SHOPS, AND THE GREAT DISH".to_string(), GOLD),
            below::GROTTO => ("THE GROTTO".to_string(), "WHAT GROWS PLAYS HERE. CHAMPION: MOTHER BLOOM".to_string(), folk::HOMES[6].color().lerp(Vec3::ONE, 0.3)),
            below::BELFRY => ("THE BELFRY".to_string(), "WHAT TICKS PLAYS HERE. CHAMPION: GRANDFATHER HOUR".to_string(), folk::HOMES[7].color().lerp(Vec3::ONE, 0.3)),
            below::WELL => ("THE WELL".to_string(), "FROM HERE IT GOES ON DOWN, FLOOR AFTER FLOOR".to_string(), GREEN),
            UNDERTOWN => ("THE UNDERTOWN".to_string(), "IT WAS HERE FIRST. SO WAS THE THING IN THE MIDDLE".to_string(), GREEN),
            k if k >= city::HIDDEN => (folk::COURTS[k - city::HIDDEN].to_string(), "ON NO MAP. THEY PLAY FOR A NAME HERE, AND FOR COINS".to_string(), GREEN),
            city::TOWER_SITE => ("THE GLASS TOWER".to_string(), "OVERWIND. THEY ONLY SEE PEOPLE WITH A NAME, AND PAY WELL".to_string(), Vec3::new(0.4, 0.85, 1.0)),
            k if k >= 7 => (GREEN_NAMES[k - 7].to_string(), "THEY PLAY FOR CUPS HERE".to_string(), GREEN),
            k => {
                let d = k - 1;
                (DISTRICT_NAMES[d].to_string(), format!("{} PLAY HERE. CHAMPION: {}", HOMES[d].name(), folk::person(folk::chief(d)).name), HOMES[d].color().lerp(Vec3::ONE, 0.3))
            }
        };
        hud.write(At::Top, Vec2::new(0.0, 90.0), 38.0, Vec3::ONE, a, title, true);
        hud.write(At::Top, Vec2::new(0.0, 124.0), 17.0, hue, a, about, false);
    }
    // Names over heads.
    for (n, f) in r.folk.iter().enumerate() {
        let far = f.at.distance(me);
        if far < 13.0 {
            let n = n as u8;
            let beaten = purse::beaten(p, n);
            let hue = if folk::champion(n) { GOLD } else if beaten > 0 { GREY } else { Vec3::ONE };
            if let Some(q) = hud.find(&easel.eye, easel.fov, head(f.at.extend(0.0).xzy())) {
                let a = ((13.0 - far) * 0.4).min(1.0);
                hud.write(At::Share(q), Vec2::ZERO, 15.0, hue, a, folk::person(n).name, false);
                let need = purse::asks_for(n);
                let (ink, about) = if purse::rank(p) < need { (GREY, format!("LEVEL {}  ASKS FOR {}", folk::level(n, beaten), purse::RANKS[need].0)) } else { (folk::tribe(n).color().lerp(Vec3::ONE, 0.3), format!("LEVEL {}{}", folk::level(n, beaten), if beaten > 0 { "  BEATEN" } else { "" })) };
                hud.write(At::Share(q), Vec2::new(0.0, 17.0), 12.0, ink, a, about, false);
            }
        }
    }
    // Whoever itches for a battle can be told from afar.
    for (n, f) in r.folk.iter().enumerate() {
        let far = f.at.distance(me);
        if far < 34.0 && folk::eager(n as u8, r.t) && f.does.is_none() && purse::refusal(p, n as u8).is_none() && let Some(q) = hud.find(&easel.eye, easel.fov, head(f.at.extend(0.35).xzy())) {
            hud.disc(At::Share(q), Vec2::new(0.0, -14.0), 11.0, GOLD, ((34.0 - far) * 0.2).min(0.95), 0.0);
            hud.write(At::Share(q), Vec2::new(0.0, -14.0), 17.0, Vec3::splat(0.03), ((34.0 - far) * 0.2).min(1.0), "!", true);
        }
    }
    // So can whoever has something on their heart, or waits to hear that it is done.
    for f in &story::FAVOURS {
        let at = r.folk[f.who as usize].at;
        let far = at.distance(me);
        let Some((_, how)) = story::favour_of(p, f.who).filter(|_| far < 30.0) else { continue };
        let (sign, ink) = match how { story::Stands::Open => ("?", LILAC), story::Stands::Kept => ("!", GREEN), _ => continue };
        if let Some(q) = hud.find(&easel.eye, easel.fov, head(at.extend(0.35).xzy())) {
            let a = ((30.0 - far) * 0.2).min(0.95);
            hud.disc(At::Share(q), Vec2::new(22.0, -14.0), 11.0, ink, a, 0.0);
            hud.write(At::Share(q), Vec2::new(22.0, -14.0), 17.0, Vec3::splat(0.03), a, sign, true);
        }
    }
    // What one hears in passing.
    let mut said = 0;
    for n in 0..folk::PASSERS {
        let told = r.word.filter(|w| w.0 == n).map(|w| w.1);
        if told.is_none() && said > 2 {
            continue;
        }
        let Some(words) = told.or_else(|| folk::chat(n, r.t)) else { continue };
        let at = folk::passer(n, r.t).at;
        let far = at.distance(me);
        if far < 11.0 && let Some(q) = hud.find(&easel.eye, easel.fov, head(at.extend(0.1).xzy())) {
            said += 1;
            bubble(hud, q, 0.0, words, ((11.0 - far) * 0.5).min(1.0));
        }
    }
    if settings.on("show_names") {
        for (id, o) in &r.others {
            if let Some(q) = hud.find(&easel.eye, easel.fov, head(o.at)) {
                let far = o.at.distance(r.me.at);
                hud.write(At::Share(q), Vec2::ZERO, 15.0, room.color(*id), 0.95, if far > 20.0 { format!("{}  {far:.0} M", room.name(*id)) } else { room.name(*id) }, false);
            }
        }
    }
    // What friends just said, over their heads.
    if settings.on("show_talk") {
        for (id, o) in &r.others {
            let name = room.name(*id);
            let Some((_, words, ago)) = room.talk.iter().rev().find(|t| t.0 == name).filter(|t| t.2 < BUBBLE_STAYS) else { continue };
            if o.at.distance(r.me.at) < 26.0 && let Some(q) = hud.find(&easel.eye, easel.fov, head(o.at)) {
                bubble(hud, q, 22.0, words, (BUBBLE_STAYS - ago).min(1.0));
            }
        }
    }
    if let Some(line) = &r.line {
        fishing(hud, line, ask);
    }
    if let Some(job) = &r.job {
        let left = job.left / job.time;
        let ink = if left < 0.25 { RED } else { BLUE };
        let beat = if left < 0.25 { (job.left * 9.0).sin() * 2.0 } else { 0.0 };
        hud.word(At::Top, Vec2::new(0.0, 34.0), 17.0, ink, format!("{} FOR {}", job.what, folk::person(job.who).name));
        hud.bar(At::Top, Vec2::new(-150.0, 50.0), Vec2::new(300.0, 9.0), left, ink);
        hud.word(At::Top, Vec2::new(0.0, 78.0), 22.0 + beat, Vec3::ONE, format!("{:.0} S     {:.0} M", job.left.max(0.0).ceil(), job.to.distance(me)));
    }
    // What stands before one.
    if let Some(near) = r.near {
        let use_ = ask(SLAM);
        let words = match near {
            Near::Folk(n) => format!("{use_}  TALK TO {}", folk::person(n).name),
            Near::Friend(id) => format!("{use_}  TALK TO {}", room.name(id)),
            Near::Shop(s) => format!("{use_}  {}", s.name()),
            Near::Passer(_) => format!("{use_}  SAY HELLO"),
            Near::Crate(_) => format!("{use_}  OPEN THE CRATE"),
            Near::Lift => format!("{use_}  {}", if below::is(me) { "UP TO WHIRL CITY" } else { "DOWN TO THE UNDERTOWN" }),
            Near::Water => format!("{use_}  THROW THE MAGNET IN"),
            Near::Dish(site) => {
                if r.at(site).is_some() {
                    format!("{use_}  WATCH FROM ABOVE")
                } else if let Some(q) = r.queue(site) {
                    if q.who.contains(&room.me) { format!("WAITING FOR OTHERS: {:.0}", q.left.max(0.0)) } else { format!("{use_}  JOIN IN: {:.0}", q.left.max(0.0)) }
                } else if site == 0 {
                    if r.all.sleep > 0.0 { format!("THE BIG ONE SLEEPS FOR {:.0} S", r.all.sleep) } else { format!("{use_}  WAKE THE BIG ONE  (ALL TOGETHER)") }
                } else if site as usize == below::WELL {
                    format!("{use_}  DOWN INTO THE DEEP")
                } else if doings::cups_at(site as usize).next().is_some() {
                    format!("{use_}  PLAY FOR A CUP")
                } else {
                    format!("{use_}  FREE FOR ALL: FOUR TOPS, ONE WINNER")
                }
            }
        };
        hud.plate(At::Bottom, Vec2::new(-230.0, -122.0), Vec2::new(460.0, 40.0), Vec3::new(0.0, 0.004, 0.012), 0.6, 9.0);
        hud.word(At::Bottom, Vec2::new(0.0, -102.0), 20.0, Vec3::ONE, words);
    }
    if let Some((from, foe, left)) = r.asks.last() {
        let what = foe.map_or("WANTS TO PLAY YOU".into(), |f| format!("WANTS YOU AT THEIR SIDE AGAINST {}", folk::person(f).name));
        hud.word(At::Middle, Vec2::new(0.0, -120.0), 24.0, room.color(*from), format!("{} {what}", room.name(*from)));
        hud.word(At::Middle, Vec2::new(0.0, -90.0), 18.0, Vec3::ONE, format!("{}  LET US PLAY     {}  NOT NOW     ({left:.0})", ask(TRICK), ask(POWER)));
    }
    if settings.on("show_tips") && r.near.is_none() {
        let tip = if p.get("fights") == 0 && purse::level(p).0 == 1 { "WALK UP TO SOMEBODY AND PLAY. THE NEAREST BEGINNERS ARE IN THE YARD".into() } else if p.get("fights") == 1 { format!("{} OPENS THE MAP. WHERE YOU HAVE BEEN ONCE THE TRAM TAKES YOU", ask(MAP)) } else if room.online() && r.t < 25.0 { format!("{} FRIENDS   {} POINT AT SOMETHING   {} MAP", ask(PARTY), ask(POINT), ask(MAP)) } else if p.get("fights") < 4 { format!("{} OPENS YOUR BAG: CHANGE PARTS, SEE TASKS", ask(BAG)) } else if r.t < 40.0 { format!("{} RUN   {} JUMP   {} BAG", ask(GUARD), ask(DASH), ask(BAG)) } else { String::new() };
        hud.word(At::Bottom, Vec2::new(0.0, -46.0), 17.0, GREY, tip);
    }
}

/// How long words hang over a friend's head, in seconds.
const BUBBLE_STAYS: f32 = 5.0;

/// Somebody's words over their head, so high above it.
fn bubble(hud: &mut Hud, over: Vec2, high: f32, words: &str, alpha: f32) {
    let wide = words.len() as f32 * 7.6 + 20.0;
    // (Whole, also at the side of the screen; not at all for somebody beyond it.)
    if !(0.0..=1.0).contains(&over.x) {
        return;
    }
    let room = (wide * 0.5 + 8.0) / hud.area.x.max(1.0);
    let over = Vec2::new(over.x.clamp(room, (1.0 - room).max(room)), over.y);
    hud.plate(At::Share(over), Vec2::new(-wide * 0.5, -24.0 - high), Vec2::new(wide, 24.0), Vec3::new(0.86, 0.84, 0.80), alpha * 0.92, 9.0);
    hud.write(At::Share(over), Vec2::new(0.0, -12.0 - high), 13.0, Vec3::splat(0.04), alpha, words, false);
}

/// Who else is in town, how good they are and what they do, under the map.
fn friends(hud: &mut Hud, r: &Town, room: &Room) {
    const FIRST: f32 = 28.0 + chart::SMALL * 2.0 + 44.0;
    const EACH: f32 = 38.0;
    for (k, s) in room.seats().iter().filter(|s| s.id != room.me).enumerate() {
        let y = FIRST + k as f32 * EACH;
        let level = r.others.iter().find(|o| o.0 == s.id).map_or(1, |o| o.1.level);
        let does = if s.here { party::doing(r, room, s.id) } else { "LINE BROKEN".into() };
        let wide = (does.len() as f32 * 6.8).max((s.name.len() + 8) as f32 * 8.4) + 44.0;
        hud.plate(At::TopRight, Vec2::new(-20.0 - wide, y - 13.0), Vec2::new(wide, EACH - 2.0), Vec3::new(0.0, 0.004, 0.012), 0.5, 8.0);
        hud.disc(At::TopRight, Vec2::new(-34.0, y), 6.0, room.color(s.id), if s.here { 1.0 } else { 0.35 }, 0.0);
        hud.word(At::TopRight, Vec2::new(-48.0, y), 15.0, if s.here { Vec3::ONE } else { GREY }, format!("{}   LV {level}", s.name));
        hud.word(At::TopRight, Vec2::new(-48.0, y + 16.0), 12.0, GREY, does);
    }
}

/// All of the town below that is not a dish.
const UNDERTOWN: usize = 200;

/// The square one is at, by its number; or the quarter one walks through.
fn place_of(me: Vec2) -> u8 {
    let square = (0..city::SITES).find(|k| CITY.dishes[*k].distance(me) < city::room(*k) + 1.0);
    square.unwrap_or(if below::is(me) { UNDERTOWN } else if me.length() < party::PLAZA_REACH { 0 } else { city::quarter(me) as usize + 1 }) as u8
}

/// The scale of the magnet: pull while the needle is on the bright part.
fn fishing(hud: &mut Hud, line: &doings::Line, ask: &dyn Fn(Do) -> String) {
    const LONG: f32 = 360.0;
    let at = At::Bottom;
    let y = -150.0;
    hud.plate(at, Vec2::new(-LONG * 0.5 - 24.0, y - 48.0), Vec2::new(LONG + 48.0, 112.0), Vec3::new(0.0, 0.004, 0.012), 0.7, 12.0);
    if !line.bites {
        hud.word(at, Vec2::new(0.0, y + 4.0), 20.0, GREY, "WAIT FOR IT...");
        return;
    }
    hud.word(at, Vec2::new(0.0, y - 26.0), 19.0, Vec3::ONE, format!("{}  PULL ON THE BRIGHT PART", ask(SLAM)));
    let left = -LONG * 0.5;
    hud.plate(at, Vec2::new(left, y - 6.0), Vec2::new(LONG, 18.0), Vec3::splat(0.12), 0.95, 6.0);
    let on = (line.needle() - line.zone).abs() < line.wide();
    hud.plate(at, Vec2::new(left + (line.zone - line.wide()) * LONG, y - 6.0), Vec2::new(line.wide() * 2.0 * LONG, 18.0), if on { Vec3::new(0.6, 1.0, 0.7) } else { GREEN * 0.7 }, 0.95, 6.0);
    hud.plate(at, Vec2::new(left + line.needle() * LONG - 2.5, y - 14.0), Vec2::new(5.0, 34.0), Vec3::ONE, 1.0, 2.0);
    for k in 0..doings::PULLS {
        hud.disc(at, Vec2::new(-20.0 + k as f32 * 20.0, y + 42.0), 6.0, if k < line.good { GREEN } else { Vec3::splat(0.25) }, 1.0, 0.0);
    }
    for k in 0..line.bad {
        hud.disc(at, Vec2::new(LONG * 0.5 - k as f32 * 18.0, y + 42.0), 5.0, RED, 1.0, 0.0);
    }
}

// ---- At a dish --------------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn battle(hud: &mut Hud, p: &Profile, easel: &Easel, b: &Battle, me: Option<usize>, room: &Room, r: &Town, ask: &dyn Fn(Do) -> String, tips: bool, m: &mut Memo, dt: f32) {
    m.spin.resize(b.tops.len(), 1.0);
    m.hurt = (m.hurt - dt * 2.2).max(0.0);
    m.row.1 -= dt;
    if let Some(i) = me {
        use crate::battle::What;
        for (n, fx) in &r.fx {
            if r.at(b.site) != Some(*n) {
                continue;
            }
            match fx.what {
                What::Smash | What::Slam | What::Boom | What::Nova | What::Bolt if fx.who as usize != i => {
                    let hit = (m.spin[i] - b.tops[i].share(b.kit(i))).clamp(0.0, 0.4);
                    if hit > 0.01 { m.hurt = (0.35 + hit * 2.5).min(1.0) }
                }
                What::Parry if fx.who as usize == i => hud.flash(Vec3::new(0.5, 0.8, 1.0), 0.14),
                What::Power => hud.flash(b.tops.get(fx.who as usize).map_or(Vec3::ONE, |t| t.card.build.main_tribe().color()), 0.20),
                What::Burst | What::Out => hud.flash(Vec3::ONE, 0.30),
                What::Combo if fx.who as usize == i => m.row = (fx.k as u8, 1.6),
                _ => {}
            }
        }
        if m.hurt > 0.0 {
            // Red from the sides: it hurts, but the middle stays clear.
            for k in 0..5 {
                let wide = 26.0 + k as f32 * 22.0;
                hud.plate(At::Share(Vec2::ZERO), Vec2::ZERO, Vec2::new(wide, 4000.0), RED, m.hurt * 0.11, 0.0);
                hud.plate(At::Share(Vec2::X), Vec2::new(-wide, 0.0), Vec2::new(wide, 4000.0), RED, m.hurt * 0.11, 0.0);
            }
        }
        if m.row.1 > 0.0 {
            let n = m.row.0 as f32;
            let k = (m.row.1 * 2.0).min(1.0);
            let pop = ((m.row.1 - 1.4) * 5.0).clamp(0.0, 1.0);
            let hue = GOLD.lerp(Vec3::new(1.0, 0.25, 0.6), ((n - 2.0) / 5.0).clamp(0.0, 1.0));
            hud.write(At::Right, Vec2::new(-120.0, -40.0), 54.0 + n.min(8.0) * 5.0 + pop * 40.0, hue, k, format!("X{}", m.row.0), true);
            hud.write(At::Right, Vec2::new(-120.0, 6.0), 17.0, Vec3::ONE, k, "IN A ROW", true);
        }
    }
    // ---- The score -----------------------------------------------------------------------------
    let mut teams: Vec<u8> = b.tops.iter().map(|t| t.team).collect();
    teams.dedup();
    teams.sort_unstable();
    teams.dedup();
    if let Some(i) = me {
        teams.sort_by_key(|t| *t != b.tops[i].team);
    }
    let wide = if teams.len() > 2 { 230.0 } else { 330.0 };
    for (k, team) in teams.iter().enumerate() {
        let x = (k as f32 - (teams.len() - 1) as f32 * 0.5) * wide;
        let lead = b.tops.iter().position(|t| t.team == *team).unwrap_or(0);
        let hue = side_color(b, lead, me);
        let names: Vec<String> = b.tops.iter().filter(|t| t.team == *team).map(|t| name(t.who, b.kind, room)).collect();
        hud.plate(At::Top, Vec2::new(x - wide * 0.5 + 6.0, 16.0), Vec2::new(wide - 12.0, 58.0), Vec3::new(0.0, 0.004, 0.012), 0.55, 9.0);
        hud.word(At::Top, Vec2::new(x, 34.0), if names.len() > 2 { 12.0 } else { 17.0 }, hue, names.join(" + "));
        for n in 0..b.need() {
            let on = n < b.score[*team as usize % 4];
            hud.diamond(At::Top, Vec2::new(x + (n as f32 - (b.need() - 1) as f32 * 0.5) * 24.0, 57.0), if on { 9.0 } else { 6.0 }, if on { GOLD } else { Vec3::splat(0.3) }, 1.0);
        }
    }
    hud.word(At::Top, Vec2::new(0.0, 88.0), 13.0, GREY, b.arena().name);
    // How far down one is, and how often one may still lose; or how far one has come in a cup.
    let way = match b.kind {
        Kind::Deep(doings::FIRST_FLOOR) => "IT WAS HERE BEFORE THE TOWN".to_string(),
        Kind::Deep(n) => format!("FLOOR {n}     {} TO LOSE", doings::lives(p)),
        Kind::Practice => "IT NEVER TIRES. TRY THINGS".to_string(),
        Kind::Cup(n, round) => format!("{}     ROUND {} OF {}", doings::TROPHIES[n as usize % doings::TROPHIES.len()].name, round + 1, doings::ROUNDS),
        _ => String::new(),
    };
    if !way.is_empty() {
        hud.word(At::Top, Vec2::new(0.0, 108.0), 16.0, GREEN, way);
    }
    // ---- Over every top: how it does --------------------------------------------------------------
    let ground = scene::ground(b);
    for (i, t) in b.tops.iter().enumerate() {
        let share = t.share(b.kit(i));
        m.spin[i] += (share - m.spin[i]) * (1.0 - (-dt * 5.0).exp());
        if !t.up() || b.stage == Stage::Rip {
            continue;
        }
        let at = ground.transform_point(Vec3::new(t.pos.x, b.arena().floor(t.pos.length()) + t.y + 0.55 * b.radius(i) / crate::kit::RADIUS, t.pos.y));
        let Some(q) = hud.find(&easel.eye, easel.fov, at) else { continue };
        let hue = side_color(b, i, me);
        let w = if t.who == Who::Giant { 150.0 } else { 74.0 };
        let at = At::Share(q);
        hud.plate(at, Vec2::new(-w * 0.5 - 2.0, -8.0), Vec2::new(w + 4.0, 15.0), Vec3::ZERO, 0.55, 3.0);
        hud.plate(at, Vec2::new(-w * 0.5, -6.0), Vec2::new(w * m.spin[i].max(0.0), 6.0), Vec3::ONE, 0.8, 0.0);
        hud.plate(at, Vec2::new(-w * 0.5, -6.0), Vec2::new(w * share, 6.0), hue, 1.0, 0.0);
        let lock = (t.lock / 100.0).clamp(0.0, 1.0);
        hud.plate(at, Vec2::new(-w * 0.5, 2.0), Vec2::new(w * lock, 3.0), if lock > 0.7 { RED } else { Vec3::new(1.0, 0.55, 0.2) }, 1.0, 0.0);
    }
    if let Some(i) = me {
        own(hud, b, i, ask, m);
        if r.leaving > 0.12 {
            hud.word(At::Middle, Vec2::new(0.0, 178.0), 18.0, RED, "HOLD TO GIVE UP");
            hud.bar(At::Middle, Vec2::new(-90.0, 194.0), Vec2::new(180.0, 8.0), r.leaving / LEAVES, RED);
        } else if b.clock < 6.0 && b.round == 0 && b.stage == Stage::Fight {
            hud.word(At::BottomRight, Vec2::new(-32.0, -212.0), 13.0, GREY, format!("{}: HOLD {}", if b.kind == Kind::Practice { "ENOUGH" } else { "GIVE UP" }, ask(BAG)));
        }
    } else {
        hud.word(At::Bottom, Vec2::new(0.0, -46.0), 17.0, GREY, "YOU ARE WATCHING. WALK TO LEAVE");
    }
    // ---- What is going on ---------------------------------------------------------------------------
    match b.stage {
        Stage::Rip => {
            hud.loud(At::Middle, Vec2::new(0.0, -190.0), 40.0, Vec3::ONE, if b.kind == Kind::Open || b.need() == 1 { "GET READY".to_string() } else { format!("ROUND {}", b.round + 1) });
            if let Some(i) = me {
                needle(hud, b, i, ask);
            }
        }
        Stage::Fight if b.t < 0.7 => hud.write(At::Middle, Vec2::new(0.0, -150.0), 70.0, GOLD, (0.7 - b.t) * 2.0, "LET IT RIP", true),
        Stage::Fight if b.clock > crate::battle::LATE => hud.word(At::Top, Vec2::new(0.0, 112.0), 16.0, RED, "THE DISH WEARS THEM DOWN"),
        Stage::Fall(team, points) => {
            if team == 255 {
                hud.loud(At::Middle, Vec2::new(0.0, -170.0), 44.0, Vec3::ONE, "BOTH DOWN. AGAIN");
            } else {
                let lead = b.tops.iter().position(|t| t.team == team).unwrap_or(0);
                hud.loud(At::Middle, Vec2::new(0.0, -180.0), 44.0, side_color(b, lead, me), format!("{}  +{points}", name(b.tops[lead].who, b.kind, room)));
                // What ended it, large for a moment.
                let how = b.tops.iter().filter(|t| t.team != team).filter_map(|t| t.end.map(|e| (e, t.ended))).max_by(|x, y| x.1.total_cmp(&y.1)).map_or("", |e| e.0.told());
                let k = (1.0 - b.t * 1.6).max(0.0);
                hud.write(At::Middle, Vec2::new(0.0, -120.0), 26.0 + k * 60.0, GOLD, (b.t * 8.0).min(1.0), how, true);
            }
        }
        Stage::Over(team) => {
            let lead = b.tops.iter().position(|t| t.team == team).unwrap_or(0);
            let words = match me {
                Some(i) if b.tops[i].team == team => "YOU WIN".to_string(),
                Some(_) => "YOU LOSE".to_string(),
                None => format!("{} WINS", name(b.tops[lead].who, b.kind, room)),
            };
            hud.loud(At::Middle, Vec2::new(0.0, -170.0), 64.0, side_color(b, lead, me), words);
        }
        _ => {}
    }
    if tips && let Some(i) = me && b.stage == Stage::Fight {
        let t = &b.tops[i];
        let foe = b.nearest(i).map(|f| &b.tops[f]);
        let tip = if t.charge >= b.kit(i).full - 0.01 {
            format!("{}: YOUR SPECIAL IS READY", ask(POWER))
        } else if foe.is_some_and(|f| f.guard > 0.3) {
            format!("THEY GUARD: {} JUMPS ON THEM", ask(SLAM))
        } else if t.wind < 20.0 {
            "OUT OF WIND. KEEP AWAY UNTIL IT IS BACK".into()
        } else if foe.is_some_and(|f| f.stun > 0.1) {
            format!("THEY ARE DAZED: {}", ask(DASH))
        } else if b.round == 0 && b.clock < 9.0 {
            format!("{} JUST BEFORE THEY HIT YOU TURNS A DASH BACK", ask(GUARD))
        } else {
            String::new()
        };
        hud.word(At::Bottom, Vec2::new(0.0, -34.0), 17.0, Vec3::ONE, tip);
    }
    let watchers = r.folk.iter().filter(|f| f.at.distance(CITY.dishes[b.site as usize]) < NEAR).count() + r.others.iter().filter(|o| o.1.at.xz().distance(CITY.dishes[b.site as usize]) < NEAR).count();
    if watchers > b.tops.len() {
        hud.word(At::TopRight, Vec2::new(-28.0, 30.0), 14.0, GREY, format!("{} WATCHING", watchers - b.tops.iter().filter(|t| !matches!(t.who, Who::Player(p) if p == room.me)).count().min(watchers)));
    }
    if let Some(i) = me && settings_names(b) {
        // Who is who, over the players themselves.
        for (n, t) in b.tops.iter().enumerate().filter(|(n, _)| *n != i) {
            let at = stand(b, n);
            if let Some(q) = hud.find(&easel.eye, easel.fov, head(at.extend(0.0).xzy())) {
                hud.write(At::Share(q), Vec2::ZERO, 14.0, side_color(b, n, me), 0.9, name(t.who, b.kind, room), false);
            }
        }
    }
}

fn settings_names(b: &Battle) -> bool {
    b.stage != Stage::Rip
}

fn gauge(hud: &mut Hud, y: f32, title: &str, k: f32, hue: Vec3, note: String) {
    hud.word(At::BottomLeft, Vec2::new(28.0, y), 13.0, GREY, title);
    hud.bar(At::BottomLeft, Vec2::new(98.0, y - 6.0), Vec2::new(210.0, 12.0), k, hue);
    hud.word(At::BottomLeft, Vec2::new(318.0, y), 14.0, hue, note);
}

fn own(hud: &mut Hud, b: &Battle, i: usize, ask: &dyn Fn(Do) -> String, m: &Memo) {
    let (t, kit) = (&b.tops[i], b.kit(i));
    let share = t.share(kit);
    hud.plate(At::BottomLeft, Vec2::new(16.0, -150.0), Vec2::new(366.0, 134.0), Vec3::new(0.0, 0.004, 0.012), 0.55, 10.0);
    gauge(hud, -130.0, "SPIN", share.max(m.spin[i] * 0.0), if share < crate::rules::LOW { RED } else { GREEN }, format!("{:.0}", t.spin.max(0.0)));
    let lock = (t.lock / 100.0).clamp(0.0, 1.0);
    gauge(hud, -102.0, "LOCK", 1.0 - lock, if lock > 0.7 { RED } else { Vec3::new(1.0, 0.6, 0.25) }, if lock > 0.7 { "LOOSE!".into() } else { String::new() });
    gauge(hud, -74.0, "WIND", t.wind / 100.0, if t.wind < 30.0 { RED } else { BLUE }, String::new());
    let full = t.charge >= kit.full - 0.01;
    gauge(hud, -46.0, "CHARGE", t.charge / kit.full, GOLD, if full { "READY".into() } else { String::new() });
    // What the buttons do, dim when they cannot.
    let trick = t.card.trick();
    let rows = [
        (ask(DASH), "DASH".to_string(), t.wind >= 30.0 && !t.aloft()),
        (ask(GUARD), "GUARD, PARRY".to_string(), t.wind > 1.0),
        (ask(SLAM), "SLAM".to_string(), t.wind >= 34.0 && !t.aloft()),
        (ask(POWER), t.card.build.part(Slot::Core).part().name.to_string(), full),
        (ask(TRICK), trick.name.to_string(), t.charge >= trick.cost),
    ];
    hud.plate(At::BottomRight, Vec2::new(-316.0, -196.0), Vec2::new(300.0, 150.0), Vec3::new(0.0, 0.004, 0.012), 0.55, 10.0);
    for (k, (button, what, can)) in rows.into_iter().enumerate() {
        let y = -177.0 + k as f32 * 28.0;
        let hue = if !can { Vec3::splat(0.35) } else if k == 3 { GOLD } else { Vec3::ONE };
        hud.word(At::BottomRight, Vec2::new(-32.0, y), 15.0, hue, format!("{what}   {button}"));
    }
}

/// The cord's needle: it goes up and down, and near the top it is golden.
fn needle(hud: &mut Hud, b: &Battle, i: usize, ask: &dyn Fn(Do) -> String) {
    let t = &b.tops[i];
    if t.ripped {
        hud.word(At::Middle, Vec2::new(0.0, 150.0), 20.0, GREY, if t.might > 0.0 { "PERFECT" } else { "IT IS OUT" });
        return;
    }
    let (tall, at) = (230.0, Vec2::new(-190.0, -80.0));
    hud.plate(At::Middle, at - 5.0, Vec2::new(36.0, tall + 10.0), Vec3::ZERO, 0.75, 6.0);
    hud.plate(At::Middle, at, Vec2::new(26.0, tall), Vec3::new(0.20, 0.10, 0.06), 0.95, 3.0);
    let golden = b.kit(i).golden;
    hud.plate(At::Middle, at + Vec2::new(0.0, tall * 0.12), Vec2::new(26.0, tall * 0.28), Vec3::new(0.5, 0.35, 0.08), 0.9, 0.0);
    hud.plate(At::Middle, at, Vec2::new(26.0, tall * golden.max(0.03)), GOLD, 1.0, 2.0);
    let k = b.needle();
    let hot = k >= 1.0 - golden;
    hud.plate(At::Middle, at + Vec2::new(-14.0, tall * (1.0 - k) - 3.0), Vec2::new(54.0, 6.0), if hot { Vec3::ONE } else { Vec3::new(1.0, 0.45, 0.2) }, 1.0, 2.0);
    hud.word(At::Middle, Vec2::new(0.0, 232.0), 22.0, Vec3::ONE, format!("{}  PULL THE CORD AT THE GOLD", ask(DASH)));
    hud.word(At::Middle, Vec2::new(0.0, 258.0), 14.0, GREY, "STEER TO AIM THE LAUNCH");
}
