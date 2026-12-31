//! Pictures taken by script, for whoever works on the game. `HUSH_SHOW=<scene>` plays a
//! scene and `OPNIX_SHOT=<file>` is where its picture goes; the game then closes. With
//! `HUSH_PHOTO=1` there is nothing in it but what is there.

use super::Play;
use crate::{
    data::{arms::Weapon, foes::Kind, gear::{Slot, What}, story::Who, suits::{PLACES, Suit}},
    sim::{Game, foe::{Act, State}, map::{CELL, Prop, Tile, ahead, toward}, menu::{Page, Tab}, save::Save},
};
use bevy::prelude::*;
use oz_input::hands::{Bind, Devices};

fn scene() -> Option<String> {
    std::env::var("HUSH_SHOW").ok()
}

/// `HUSH_PHOTO=1`: a picture for the wall, or for the printed guide, and not of the game being played.
pub fn photo() -> bool {
    std::env::var_os("HUSH_PHOTO").is_some()
}

/// Someone who has been at it a while.
fn veteran(floor: u16) -> Save {
    let mut save = Save::new("ROWAN", 0, 0, 77);
    save.met = vec![Who::Hesk, Who::Bram, Who::Tavi];
    let deep = crate::data::regions::depth(floor);
    save.level = 1 + u32::from(deep);
    save.deepest = deep;
    save.gold = 412;
    save.points = 3;
    save.lesson = save.needed() * 3 / 5;
    for i in [0, 1, 2, 3, 4, 8, 9, 16, 24] {
        save.points += 1;
        save.learn_skill(i);
    }
    let mut rng = oz_core::rng::Rng::new(5);
    for _ in 0..20 {
        let (what, tier, traits, named) = save.roll(&mut rng, deep.max(8), 3);
        save.gain(what, tier, traits, named);
    }
    let shield = save.gain(What::Worn(Slot::Shield), 1, Vec::new(), None);
    save.wear(shield);
    save.uses = vec![4, 2, 1, 3, 1, 2, 1, 1];
    save.uses.resize(crate::data::gear::Use::ALL.len(), 1);
    save.spells = crate::data::magic::Spell::all().take(14).collect();
    save.tablets = vec![(0, 0), (0, 1), (1, 0)];
    save
}

#[derive(Default)]
pub struct Script {
    pilot: Pilot,
    t: f32,
    begun: bool,
    frames: u32,
    held: Vec<Bind>,
}

/// Somewhere on a vigil.
fn vigil(g: &mut Game, level: u16, camp: bool, what: &str) {
    use crate::data::regions;
    g.pages.clear();
    if what == "PARTY" || what == "SETOUT" {
        for (name, calling) in [("TOBIAS", 1), ("ILSE", 2)] {
            let mut save = veteran(4);
            (save.name, save.calling, save.best_vigil[1]) = (name.into(), calling, 7);
            if let Ok(save) = g.admits(save) {
                g.join(save);
            }
        }
    }
    if level > 0 {
        g.save.level = 1 + u32::from(level);
        g.save.gold = 640;
        g.tally();
        g.enter(regions::vigil_floor(level) + u16::from(camp));
    }
    match what {
        "SETOUT" => g.open(Page::SetOut),
        "TALLY" => g.open(Page::Tally { night: 2, level: 12, felled: 143, secs: 1724, before: 9, won: vec![5, 9] }),
        "DOORS" => g.open(Page::Doors { from: g.floor.number, three: [0, 7, 10] }),
        "NIGHTS" => g.open(Page::Nights),
        "GOALS" => {
            g.save.vows = vec![0, 1, 3, 9];
            g.open(Page::Goals);
        }
        "WON" => {
            g.pages.clear();
            g.meets(9);
        }
        "SHOP" => g.open(Page::Shop { who: Who::Bram, selling: false }),
        "TALK" => g.open(Page::Talk(Who::Bram)),
        "PAUSE" => g.open(Page::Pause),
        "CLEAR" => {
            if let Some(v) = &mut g.vigil {
                v.watch.clear = true;
            }
            for gate in crate::sim::build::raise_gates(&mut g.floor) {
                g.body.at = gate + (g.floor.start - gate).normalize_or_zero() * 5.0;
                g.body.yaw = toward(gate - g.body.at);
            }
        }
        "WAVE" => {
            for _ in 0..60 * 14 {
                g.body.life = g.body.max_life;
                g.step(&crate::sim::Input::default());
            }
            let near = g.foes.iter().min_by(|a, b| a.at.distance(g.body.at).total_cmp(&b.at.distance(g.body.at)));
            g.body.yaw = near.map_or(0.0, |f| toward(f.at - g.body.at));
        }
        _ => {}
    }
}

/// The frame in which `conjured` puts its chest there.
const CONJURED_AT: u32 = 60;

/// `name[:floor[:foe or weapon[:seconds]]]`
#[allow(clippy::needless_pass_by_value)]
pub fn drive(time: Res<Time>, mut d: ResMut<Devices>, mut play: ResMut<Play>, mut eye: ResMut<super::eye::Eye>, sheet: Res<super::screen::Sheet>, mut s: Local<Script>) {
    let Some(scene) = scene() else { return };
    let mut parts = scene.split(':');
    let name = parts.next().unwrap_or_default();
    let floor: u16 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let what = parts.next().unwrap_or_default().to_uppercase();
    s.frames += 1;
    if s.frames < 4 || name == "title" {
        return;
    }
    if name == "front" {
        // The pages before a game: `front:0:FRIENDS`.
        let f = &mut play.front;
        f.code = ['K', '7', 'Q', '4', 'M', 'Z'].map(Some);
        f.doors = vec![("ROWAN".into(), 2, String::new())];
        f.word = "KNOCKING...".into();
        f.page = match &*what {
            // `front:0:GUIDE/suits/3`: what it is opened at, and how many things further down.
            w if w.starts_with("GUIDE") => {
                if !play.guide.open {
                    let mut parts = scene.splitn(3, ':').nth(2).unwrap_or_default().split('/').skip(1);
                    play.guide.show_at(parts.next().unwrap_or("contents"), sheet.wide_and_tall(), parts.next().and_then(|n| n.parse().ok()).unwrap_or(0));
                }
                return;
            }
            "HELP" => super::FrontPage::Help,
            "FRIENDS" => super::FrontPage::Friends,
            "VIGIL" => super::FrontPage::Vigil,
            "DOOR" => super::FrontPage::Door,
            "KNOCK" => super::FrontPage::Knocking,
            "SHUT" => super::FrontPage::Shut,
            "SLOTS" => {
                f.slots[0] = Some(veteran(6));
                super::FrontPage::Slots
            }
            w if w.starts_with("LOOKS") => {
                // `front:0:LOOKS/PART/SEED`: a face made by chance, or the first of the four.
                let mut n = w.split('/').skip(1).filter_map(|n| n.parse::<u64>().ok());
                f.part = n.next().unwrap_or(0) as usize;
                f.looks = n.next().map_or(crate::data::looks::Looks::of_seat(0), |s| crate::data::looks::Looks::anybody(&mut oz_core::rng::Rng::new(s)));
                super::FrontPage::Looks
            }
            _ => super::FrontPage::Title,
        };
        return;
    }
    s.t += time.delta_secs();
    if name == "conjured" && s.frames == CONJURED_AT && let Some(g) = &mut play.game {
        // `conjured:7`: a chest that comes to a floor somebody has been standing on for a while.
        let at = g.body.at + ahead(g.body.yaw) * 3.2;
        g.foes.clear();
        g.floor.props.push(crate::sim::map::Placed { prop: Prop::Chest { rich: true }, at, yaw: g.body.yaw + std::f32::consts::PI, used: false });
    }
    if name == "sent" && s.frames == CONJURED_AT && let Some(g) = &mut play.game {
        // `sent:7`: one that is sent for while somebody stands there and looks.
        let (at, level) = (g.body.at + ahead(g.body.yaw) * 3.2, g.level());
        g.foes.clear();
        g.add_foe(Kind::Rattlebone, at, level);
    }
    if !s.begun {
        s.begun = true;
        let mut save = veteran(floor);
        if let Some(w) = Weapon::ALL.into_iter().find(|w| w.facts().name.replace(' ', "") == what) {
            let id = save.gain(What::Arm(w), 1, Vec::new(), None);
            save.wear(id);
        } else if name != "town" {
            let id = save.gain(What::Arm(Weapon::Sword), 1, Vec::new(), None);
            save.wear(id);
        }
        if let Some(w) = std::env::var("HUSH_ARM").ok().and_then(|n| Weapon::ALL.into_iter().find(|w| w.facts().name.replace(' ', "") == n)) {
            // `HUSH_ARM`: what is in the hand, where the scene is about something else.
            let id = save.gain(What::Arm(w), 2, Vec::new(), None);
            save.wear(id);
        }
        // `HUSH_OFF`: what the other hand holds: a weapon, a shield, or nothing.
        // `HUSH_ON=tier`: dressed in that from head to foot. `HUSH_DOES=trait`: what the weapon has on it.
        // `HUSH_SUIT=NAME[:how well made, 0 to 4[:places left bare]]`: a whole suit of armour.
        if let Ok(asked) = std::env::var("HUSH_SUIT") {
            let mut asked = asked.split(':');
            let name = asked.next().unwrap_or_default().to_uppercase();
            let made: usize = asked.next().and_then(|n| n.parse().ok()).unwrap_or(3);
            let bare = asked.next().unwrap_or_default().to_uppercase();
            if let Some(suit) = Suit::ALL.into_iter().find(|s| s.facts().name.replace(' ', "").contains(&name)) {
                for slot in PLACES.into_iter().filter(|s| !bare.split(',').any(|b| b == s.name())) {
                    let id = save.gain(What::Piece(suit, slot), 3, vec![crate::data::gear::Trait(12); made.min(3)], (made == 4).then_some(81));
                    save.wear(id);
                }
            }
        }
        if let Some(tier) = std::env::var("HUSH_ON").ok().and_then(|t| t.parse().ok()) {
            for slot in Slot::PLAIN {
                let id = save.gain(What::Worn(slot), tier, Vec::new(), None);
                save.wear(id);
            }
        }
        if let Some(t) = std::env::var("HUSH_DOES").ok().and_then(|t| t.parse().ok()) && let Some(id) = save.hands[usize::from(save.hand)] && let Some(arm) = save.pack.iter_mut().find(|t| t.id == id) {
            arm.traits = vec![crate::data::gear::Trait(t)];
        }
        if let Ok(off) = std::env::var("HUSH_OFF").map(|o| o.to_uppercase()) {
            let what = Weapon::ALL.into_iter().find(|w| w.facts().name.replace(' ', "") == off).map(What::Arm)
                .or_else(|| crate::data::gear::Held::ALL.into_iter().find(|h| h.name().replace(' ', "") == off).map(What::Held));
            save.off = [None; 2];
            if let Some(what) = what {
                let id = save.gain(what, 1, Vec::new(), None);
                save.hold(id, usize::from(save.hand), true);
            }
        }
        if name == "guest" {
            // `HUSH_SCENE=host:4` in one window and `guest` in another, on one machine.
            save.name = "TOBIAS".into();
            play.front.page = super::FrontPage::Knocking;
            play.knock(1, save, &std::env::var("HUSH_DOOR").unwrap_or_else(|_| "127.0.0.1:27650".into()));
            return;
        }
        if matches!(name, "vigil" | "camp") {
            // `camp:3`, `camp:0:SETOUT`, `camp:0:TALLY`, `camp:3:SHOP`, `camp:0:CLASS` with two friends;
            // `vigil:4`: the fourth level, a wave on its way in; `vigil:4:CLEAR`: when it is over.
            play.begin_vigil(0, save, 4242);
            play.later.clear();
            if let Some(g) = &mut play.game {
                vigil(g, floor, name == "camp", &what);
                play.later = std::mem::take(&mut g.fx);
            }
            return;
        }
        play.begin(0, save);
        play.front.with = super::Whose::Nobody;
        if name == "host" {
            play.open_door();
        }
        play.later.clear();
        let Some(g) = &mut play.game else { return };
        g.pages.clear();
        if floor > 0 {
            g.enter(floor);
        }
        pose(g, name, &what);
        if matches!(name, "friends") || std::env::var_os("HUSH_WITH").is_some() {
            // The three others, doing something each: `friends:4` or `friends:4:FIGHT`, `DOWN`, `WALK`.
            place(g);
            for (i, (who, w, suit)) in [("TOBIAS", Weapon::Greatblade, Suit::Redhand), ("ILSE", Weapon::Handbell, Suit::Crowfather), ("PERRIN", Weapon::Axe, Suit::Scrap)].into_iter().enumerate() {
                let mut save = veteran(floor);
                save.name = who.into();
                let id = save.gain(What::Arm(w), 1, Vec::new(), None);
                save.wear(id);
                for slot in PLACES {
                    let id = save.gain(What::Piece(suit, slot), 3, vec![crate::data::gear::Trait(12); 3], None);
                    save.wear(id);
                }
                let Some(seat) = g.join(save) else { continue };
                let (at, yaw) = (g.body.at, g.body.yaw);
                if let Some(o) = g.others.iter_mut().find(|o| o.id == seat) {
                    o.far = true;
                    let way = ahead(yaw + 0.42 * (1.0 - i as f32));
                    (o.body.at, o.body.yaw) = (at + way * 2.7, toward(-way) + [0.5, 0.0, 2.6][i]);
                    if what == "DOWN" && i == 1 {
                        o.down = Some(crate::sim::party::Down { t: 3.0, lift: 0.7 });
                    }
                }
            }
        }
        let mut look = None;
        if name == "at" {
            // at:FLOOR:X/Y/DEGREES, in cells.
            let n: Vec<f32> = what.split('/').filter_map(|n| n.parse().ok()).collect();
            if let [x, y, a] = n[..] {
                g.body.at = Vec2::new(x, y) * crate::sim::map::CELL;
                g.body.yaw = a.to_radians();
            }
            // at:0:HESK is face to face with them.
            if let Some(p) = g.floor.props.iter().find(|p| matches!(p.prop, Prop::Person(w) if format!("{w:?}").to_uppercase() == what)) {
                (g.body.at, g.body.yaw) = (p.at + ahead(p.yaw) * 1.15, toward(-ahead(p.yaw)));
            }
            look = Some((g.body.yaw, 0.0));
        }
        if name == "box" {
            look = Some((g.body.yaw, 0.0));
        }
        let fx = std::mem::take(&mut g.fx);
        play.later = fx;
        if let Some(look) = look {
            play.look = look;
            (eye.yaw, eye.pitch) = look;
        }
        play.black = 0.0;
        play.still = matches!(name, "row" | "ends");
    }
    if photo() && name == "row" && let Some(g) = &play.game && let Some(f) = g.foes.first() {
        // The whole of them in the picture, and not what hangs above their heads.
        let middle = f.kind.facts().tall * 0.52;
        play.look.1 = (middle - super::eye::HIGH).atan2(f.at.distance(g.body.at));
        eye.pitch = play.look.1;
    }
    if name == "stairs" {
        play.look.1 = if what == "UP" { 0.12 } else { -0.38 };
        eye.pitch = play.look.1;
    }
    if name == "box" {
        play.look.1 = match &*what { "BELL" => 0.0, "CANDLE" => -0.45, _ => -0.68 };
        eye.pitch = play.look.1;
    }
    if name == "gore" && let Some(g) = &play.game && let Some(f) = g.foes.iter().min_by(|a, b| a.at.distance(g.body.at).total_cmp(&b.at.distance(g.body.at))) {
        play.look = (toward(f.at - g.body.at), -0.25);
        (eye.yaw, eye.pitch) = play.look;
    }
    if matches!(name, "guest" | "host") && let Some(g) = &play.game && let Some(o) = g.others.first() {
        // They look at each other.
        let look = (toward(o.body.at - g.body.at), 0.0);
        if s.frames.is_multiple_of(60) {
            info!("{} sees {} at {:.2} m; {} foes", g.save.name, o.save.name, o.body.at.distance(g.body.at), g.foes.len());
        }
        play.look = look;
        (eye.yaw, eye.pitch) = look;
    }
    if name == "friends" && let Some(g) = &mut play.game {
        // `RUN`: across the view, one behind another, and round again.
        let (here, way) = (g.body.at, g.body.ahead());
        for (i, o) in g.others.iter_mut().enumerate().filter(|_| what == "RUN") {
            let side = way.perp() * -1.0;
            let long = (s.t * 6.7 + i as f32 * 2.25) % 6.75 - 3.4;
            o.body.at = here + way * 3.6 + side * long;
            (o.body.yaw, o.body.pace) = (crate::sim::map::toward(side), side * 6.7);
        }
        // Each at a different place in what they do.
        for (i, o) in g.others.iter_mut().enumerate().filter(|_| what == "FIGHT") {
            let t = (s.t * 0.6 + i as f32 * 0.33) % 1.2;
            (o.body.now, o.body.t) = (crate::sim::hero::Do::Strike { blow: i, heavy: false, landed: t > 0.2 }, t);
        }
    }
    if name == "friends" && s.t > 0.3 && s.t - time.delta_secs() <= 0.3 && let Some(g) = &mut play.game {
        // Spread about the floor for the map; pointing at things; or being given one.
        let far: Vec<Vec2> = g.floor.props.iter().map(|p| p.at).filter(|p| p.distance(g.body.at) > 12.0 && g.floor.tile_at(*p).walks()).step_by(9).collect();
        match &*what {
            "MAP" => {
                for (o, at) in g.others.iter_mut().zip(&far) {
                    o.body.at = *at;
                }
                g.seen.fill(true);
                g.open(Page::Book(Tab::Map));
            }
            "PING" => {
                let at = g.body.at + g.body.ahead() * 6.0;
                g.fx.push(crate::sim::game::Fx::Ping { who: 1, at, high: 0.4, word: "OPEN".into() });
                g.others[0].body.at = far[0];
                g.others[2].body.at = far[1];
            }
            "GIVE" => g.open(Page::Give(1)),
            "TRADE" => {
                let mine: Vec<u32> = g.save.pack.iter().filter(|t| !g.save.is_on(t.id)).map(|t| t.id).take(1).collect();
                let theirs = (0..3).map(|i| crate::data::gear::Thing { id: 900 + i, what: What::Charm(5 + i as u8), tier: 2, plus: 0, traits: Vec::new(), named: None, fresh: false, kept: false }).collect();
                let side = |who, agreed| crate::sim::trade::Side { who, here: true, agreed, ..default() };
                g.trades = vec![crate::sim::trade::Trade([side(0, false), crate::sim::trade::Side { things: theirs, gold: 150, ..side(1, true) }])];
                g.sitting = Some(crate::sim::trade::Sitting { me: 0, to: 1, set: true, things: mine, gold: 50, lines: 4 });
                g.open(Page::Trade(1));
            }
            _ => {}
        }
    }
    if (name == "play" || name == "lord" && what == "FIGHT") && let Some(g) = &mut play.game {
        let steer = s.pilot.steer(g, name == "play", time.delta_secs());
        play.look = steer.look;
        (eye.yaw, eye.pitch) = steer.look;
        for bind in steer.press {
            d.release(bind);
            d.press(bind);
            s.held.push(bind);
        }
        // What it still holds is let go of a frame later.
        s.pilot.after = std::mem::take(&mut s.held);
    }
    let press = |d: &mut Devices, held: &mut Vec<Bind>, bind: Bind| {
        d.press(bind);
        held.push(bind);
    };
    if s.pilot.after.is_empty() {
        for b in std::mem::take(&mut s.held) {
            d.release(b);
        }
    }
    let s = &mut *s;
    let every = |t: f32, gap: f32| (t / gap) as i32 != ((t - time.delta_secs()) / gap) as i32;
    match name {
        // `friends:4:SAY`: each says something else with their hands. `won:3:GHOUL`: nobody is left to stop them.
        "friends" if what == "SAY" && every(s.t, 1.6) => if let Some(g) = &mut play.game {
            use crate::data::words::WORDS;
            let round = (s.t / 1.6) as usize * 3;
            for i in 0..g.others.len() {
                let word = &WORDS[(round + i) % WORDS.len()];
                g.fx.push(crate::sim::game::Fx::Ping { who: g.others[i].id, at: g.body.at, high: 1.6, word: word.says.into() });
            }
        },
        "won" => if let Some(g) = &mut play.game {
            g.dying = Some(0.0);
        },
        "slide" => {
            press(&mut d, &mut s.held, Bind::Key(KeyCode::KeyW));
            press(&mut d, &mut s.held, Bind::Key(KeyCode::ShiftLeft));
            if every(s.t, 1.5) {
                press(&mut d, &mut s.held, Bind::Key(KeyCode::Space));
            }
        }
        "art" if every(s.t, 2.6) => {
            if let Some(g) = &mut play.game {
                g.body.art = 1.0;
            }
            press(&mut d, &mut s.held, Bind::Key(KeyCode::KeyT));
        }
        "swing" | "gore" if every(s.t, 0.42) => press(&mut d, &mut s.held, Bind::Mouse(MouseButton::Left)),
        "heavy" if every(s.t, 1.2) => press(&mut d, &mut s.held, Bind::Key(KeyCode::KeyR)),
        "cast" if every(s.t, 0.9) => press(&mut d, &mut s.held, Bind::Key(KeyCode::KeyQ)),
        "block" => press(&mut d, &mut s.held, Bind::Mouse(MouseButton::Right)),
        "walk" => press(&mut d, &mut s.held, Bind::Key(KeyCode::KeyW)),
        // Struck from the right and behind; or killed by whoever is there.
        "hurt" if every(s.t, 0.6) => if let Some(g) = &mut play.game {
            let from = g.body.at + (g.body.ahead().perp() - g.body.ahead() * 0.6) * 1.5;
            g.take_blow(None, 12.0, true, from, false);
        },
        "ends" if every(s.t, 1.0) && s.t < 1.5 => {
            play.still = false;
            if let Some(g) = &mut play.game {
                for i in 0..g.foes.len() {
                    g.foe_dies(i, true, false);
                }
                // It is the fall that is looked at, and not how the world holds its breath.
                (g.hitstop, g.crawl) = (0.0, 0.0);
            }
        }
        "die" if every(s.t, 0.3) => if let Some(g) = &mut play.game {
            g.body.life = 0.0;
        },
        _ => {}
    }
}

fn pose(g: &mut Game, name: &str, what: &str) {
    let tab = |t: Tab| Page::Book(t);
    if name == "dark" {
        // The lamp has gone out.
        g.save.oil = 0.0;
        g.body.unseen = 99.0;
    }
    match name {
        "worn" => g.open(tab(Tab::Worn)),
        "you" => {
            g.open(tab(Tab::You));
            let at = what.parse().unwrap_or(0);
            g.pages.last_mut().expect("it was just opened").at = at;
        }
        "rack" => {
            g.save.hang_up(0);
            g.open(Page::Rack);
        }
        "face" => {
            g.save.wardrobe.known = Suit::ALL.into_iter().flat_map(|s| PLACES.map(|p| (s, p))).collect();
            g.open(Page::Face(PLACES[what.parse().unwrap_or(0) % PLACES.len()]));
            g.pages.last_mut().expect("it was just opened").at = 9;
        }
        "fit" => g.open(Page::Fit(what.parse().unwrap_or(0))),
        "spells" => g.open(tab(Tab::Spells)),
        "writings" => {
            g.save.leaves = (0..13).collect();
            g.save.tablets = vec![(0, 0), (0, 1), (1, 0)];
            g.open(tab(Tab::Stones));
            g.pages.last_mut().expect("it was just opened").at = what.parse().unwrap_or(0);
        }
        "gifts" => {
            g.save.boons = (1..10).map(|n| (n, (n * 4) as u8)).collect();
            g.open(tab(Tab::Gifts));
        }
        "offer" => g.open(Page::Boon([2, 17, 33])),
        "asked" => g.open(Page::Riddle { riddle: 3, prop: 0, order: [2, 0, 3, 1] }),
        "art" => {
            place(g);
            g.body.art = 1.0;
        }
        "strange" => {
            // `strange:7:FEUD`: something that happens, happening now.
            use crate::sim::omen::Strange;
            place(g);
            if what != "KNEEL" {
                g.foes.clear();
            }
            g.befall(match what { "STAMPEDE" => Strange::Stampede, "KNEEL" => Strange::Kneel, "BESIDE" => Strange::Beside, "TOLL" => Strange::Toll, "BEARERS" => Strange::Bearers, _ => Strange::Feud });
            if let Some(at) = g.foes.first().map(|f| f.at) {
                let way = (0..16).map(|i| Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_8)).find(|w| g.floor.clear(at, at + *w * 5.0, 0.4)).unwrap_or(Vec2::Y);
                (g.body.at, g.body.yaw) = (at + way * 5.0, toward(-way));
            }
        }
        "supplies" => g.open(tab(Tab::Supplies)),
        "mirror" => g.open(Page::Mirror(what.parse().unwrap_or(0))),
        "left" => {
            // Things put down: `left:4`.
            place(g);
            g.foes.clear();
            let ids: Vec<u32> = g.save.pack.iter().filter(|t| !g.save.is_on(t.id)).map(|t| t.id).take(5).collect();
            let yaw = g.body.yaw;
            let at = g.body.at;
            for (i, id) in ids.into_iter().enumerate() {
                (g.body.at, g.body.yaw) = (at + ahead(yaw) * 1.3, yaw + (i as f32 - 2.0) * 0.5);
                g.put_down(id);
            }
            (g.body.at, g.body.yaw) = (at, yaw);
        }
        "stand" => {
            // `stand:3`: before the way on, when they come.
            if let Some(i) = g.floor.find(|p| p == Prop::Down) {
                let p = g.floor.props[i];
                let from = g.floor.distances(crate::sim::map::Floor::cell(g.floor.start), |t| t.opens());
                let mut at = g.floor.hall.map_or(p.at, |(_, gate)| crate::sim::map::Floor::middle(gate));
                let to = at;
                for _ in 0..2 {
                    at = g.floor.downhill(&from, at).unwrap_or(at);
                }
                (g.body.at, g.body.yaw) = (at, toward(to - at) + if what == "BACK" { std::f32::consts::PI } else { 0.0 });
                g.foes.retain(|f| f.kind.is_lord());
            }
        }
        "found" => {
            // Everything that can be had, across a room in the dark.
            g.foes.clear();
            let (at, way) = (g.body.at, ahead(g.body.yaw));
            let rows = [Prop::Lever, Prop::Chest { rich: false }, Prop::Key, Prop::Chest { rich: true }, Prop::Leaf(0)];
            for (i, prop) in rows.into_iter().enumerate() {
                g.floor.props.push(crate::sim::map::Placed { prop, at: at + way * 5.5 + way.perp() * (i as f32 - 2.0) * 1.3, yaw: g.body.yaw + std::f32::consts::PI, used: false });
            }
            for i in 0..4 {
                let was = g.body.at;
                g.body.at = at + way * 3.6 + way.perp() * (i as f32 - 1.5) * 1.2;
                let to = g.body.at;
                g.drop_find(to, i * 4);
                g.body.at = was;
            }
        }
        "door" => g.open_portal(),
        "stairs" => {
            // `stairs:4:UP`, `stairs:4:DOWN`, `stairs:4:SIDE`: looking at one from its foot.
            let want = |p: Prop| match &*what { "UP" => p == Prop::Up, "SIDE" => matches!(p, Prop::Aside(_)), _ => p == Prop::Down };
            if let Some(i) = g.floor.find(want) {
                let p = g.floor.props[i];
                (g.body.at, g.body.yaw) = (p.at + ahead(p.yaw) * 3.4, toward(-ahead(p.yaw)));
                g.foes.clear();
            }
        }
        "rope" => {
            g.body.yaw = 0.0;
            g.foes.clear();
            g.climb();
            g.open(Page::Rope);
        }
        "tree" => g.open(tab(Tab::Skills)),
        "foes" => g.open(tab(Tab::Foes)),
        "arms" => g.open(tab(Tab::Arms)),
        "charms" => g.open(tab(Tab::Charms)),
        "tidy" => g.open(tab(Tab::Tidy)),
        "map" => {
            g.seen.fill(true);
            if what == "MARK" {
                let at = g.floor.props.iter().find(|p| p.prop == crate::sim::map::Prop::Down).map(|p| p.at);
                g.set_flag(at);
            }
            g.open(tab(Tab::Map));
        }
        "quests" => g.open(tab(Tab::Quests)),
        "talk" => g.open(Page::Talk(Who::Hesk)),
        "shop" => g.open(Page::Shop { who: Who::Bram, selling: false }),
        "pause" => g.open(Page::Pause),
        "party" => {
            g.door = crate::sim::game::Door { open: true, code: Some("K7Q-4MZ".into()), invite: true, word: String::new(), pings: vec![(1, 34)] };
            let mut save = veteran(3);
            save.name = "TOBIAS".into();
            g.join(save);
            // `party:3:WHO` looks at a friend, `party:3:WORDS` says something, `party:3:HURT` has one who needs help.
            match what {
                "WORDS" => g.open(Page::Words),
                "HURT" => {
                    let (at, yaw) = (g.body.at, g.body.yaw);
                    g.foes.clear();
                    g.others[0].body.at = at + ahead(yaw) * 1.8;
                    g.others[0].body.life *= 0.2;
                    g.others[0].body.yaw = yaw + 2.6;
                    g.save.stock(crate::data::gear::Use::Tonic, 2);
                }
                _ => g.open(Page::Party),
            }
            if what == "WHO" && let Some(open) = g.pages.last_mut() {
                open.at = 6;
            }
        }
        "lord" => {
            // At the guardian's door, looking in.
            if let Some(i) = g.foes.iter().position(|f| f.kind.is_lord()) {
                let at = g.foes[i].at;
                let gap = 7.0;
                let way = (0..16).map(|i| Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_8)).find(|w| g.floor.clear(at, at + *w * gap, 0.6)).unwrap_or(Vec2::Y);
                g.body.at = at + way * gap;
                g.body.yaw = toward(-way);
                if what == "WAITS" {
                    g.body.at = at + way * 12.5;
                } else {
                    g.make_entrance(i);
                }
                // `HUSH_SHOW=lord:3:TURN`: past the entrance, and at something else.
                let feat = crate::data::lords::Feat::ALL.into_iter().find(|f| format!("{f:?}").to_uppercase() == what);
                if let Some(feat) = feat {
                    g.foes[i].part = 1;
                    g.show_feat(i, feat);
                }
                let act = match what {
                    "TURN" => Some((Act::Turn, crate::data::lords::TURN)),
                    "TAUNT" => Some((Act::Taunt, crate::data::lords::TAUNT)),
                    _ => None,
                };
                if let Some((act, long)) = act {
                    g.foes[i].state = State::Show { act, t: 0.0, long };
                }
                if what == "FIGHT" {
                    // Past the entrance, and in the second part of it.
                    g.foes[i].state = State::Hunt;
                    g.foes[i].part = 1;
                }
                if what == "DIES" {
                    g.foes[i].state = State::Dead { t: 0.0 };
                }
            }
        }
        "box" => {
            // Before a riddle's box, or one of its bells or candles.
            let want = |p: Prop| match what { "BELL" => matches!(p, Prop::Chime(_)), "CANDLE" => p == Prop::Taper, "WATCH" => p == Prop::Watcher, "HAND" => p == Prop::Hand, "MOUTH" => matches!(p, Prop::Mouth(_)), "LEAF" => matches!(p, Prop::Leaf(_)), _ => matches!(p, Prop::Casket(_)) };
            while g.floor.find(want).is_none() && g.floor.number < 26 {
                g.enter(g.floor.number + 1);
            }
            if let Some(i) = g.floor.find(want) {
                let p = g.floor.props[i];
                let way = std::iter::once(ahead(p.yaw)).chain((0..16).map(|i| Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_8))).find(|w| g.floor.clear(p.at, p.at + *w * 1.7, 0.4)).unwrap_or(Vec2::Y);
                (g.body.at, g.body.yaw) = (p.at + way * 1.7, toward(-way));
                g.foes.retain(|f| f.at.distance(p.at) > 14.0);
                if what == "CANDLE" {
                    g.floor.props[i].used = true;
                }
            }
        }
        "great" => {
            place(g);
            if let Some(mut f) = g.foes.iter().find(|f| f.great).cloned() {
                (f.at, f.yaw) = (g.body.at + ahead(g.body.yaw) * 3.8, g.body.yaw + std::f32::consts::PI);
                f.wake();
                g.foes = vec![f];
            }
        }
        "play" => place(g),
        "row" | "won" | "ends" => {
            // `ends:` is the same row, and a second later all of it is struck down.
            // Several, side by side and still: `row:floor:GHOUL+DROWNLING`.
            place(g);
            let kinds: Vec<Kind> = what.split('+').filter_map(|w| Kind::all().find(|k| k.facts().name.replace(' ', "") == w)).collect();
            let (at, yaw, level) = (g.body.at, g.body.yaw, g.level());
            g.foes.clear();
            // Close enough to fill the picture, if it is a portrait.
            let (near, back) = if photo() { (1.5, 1.05) } else { (2.6, 1.35) };
            let far = kinds.iter().fold(near, |f: f32, k| f.max(k.facts().tall * back + k.facts().wide));
            // Room for them to fall in.
            let far = if name == "ends" { far * 1.45 } else { far };
            let total: f32 = kinds.iter().map(|k| k.facts().wide * 2.0 + 0.55).sum();
            let mut x = -total / 2.0;
            for k in kinds {
                let half = k.facts().wide + 0.275;
                x += half;
                g.add_foe(k, at + ahead(yaw) * far + ahead(yaw).perp() * x, level);
                x += half;
                let f = g.foes.last_mut().expect("it was just added");
                f.yaw = toward(at - f.at);
                f.hidden = false;
                f.stone = false;
            }
        }
        _ => {
            if g.in_town() {
                return;
            }
            // The most open place there is, with something in it if asked.
            let kind = Kind::all().find(|k| k.facts().name.replace(' ', "") == what);
            if let Some(kind) = kind.or_else(|| (!matches!(name, "look" | "walk" | "eyes")).then_some(g.foes[0].kind)) {
                place(g);
                let (best, yaw) = (g.body.at, g.body.yaw);
                let level = g.level();
                g.foes.retain(|f| f.at.distance(best) > 9.0);
                let many = if name == "pack" { 3 } else { 1 };
                for i in 0..many {
                    let to = best + ahead(yaw + (i as f32 - 1.0) * if many > 1 { 0.45 } else { 0.0 }) * if many > 1 { 4.6 } else { 3.4 };
                    g.add_foe(kind, to, level);
                    let f = g.foes.last_mut().expect("it was just added");
                    f.yaw = toward(best - to);
                    f.wake();
                }
                if name == "gore" {
                    // And something that will not die of it.
                    for f in &mut g.foes {
                        (f.life, f.max) = (1.0e5, 1.0e5);
                    }
                }
                if matches!(name, "film" | "gore") {
                    // Someone who will stand there and take it.
                    (g.body.life, g.body.max_life) = (1.0e6, 1.0e6);
                }
            }
        }
    }
}

/// Somebody who plays for the camera: `play:4:GHOUL+RATTLEBONE` against more and more of those, and
/// `lord:12:FIGHT` against a guardian. Whoever is with them (`HUSH_WITH=1`) fights beside them. They
/// cannot die of it; everything else is as it is when anybody plays.
#[derive(Default)]
struct Pilot {
    t: f32,
    look: Option<(f32, f32)>,
    next: f32,
    more: f32,
    sent: usize,
    blows: u32,
    side: f32,
    /// What was pressed, to be let go of.
    after: Vec<Bind>,
}

struct Steer {
    look: (f32, f32),
    press: Vec<Bind>,
}

impl Pilot {
    /// How many come at once, and seconds between one and the next.
    const CROWD: usize = 5;
    const NEXT_IN: f32 = 0.7;

    fn steer(&mut self, g: &mut Game, more: bool, dt: f32) -> Steer {
        self.t += dt;
        self.next -= dt;
        self.more -= dt;
        g.body.life = g.body.max_life * 0.86;
        g.body.breath = g.body.max_breath;
        g.body.spirit = g.body.max_spirit;
        let (at, yaw) = (g.body.at, g.body.yaw);
        if more && self.more <= 0.0 && g.foes.iter().filter(|f| f.alive() && f.at.distance(at) < 14.0).count() < Self::CROWD {
            self.more = Self::NEXT_IN;
            let kinds: Vec<Kind> = scene().and_then(|s| s.split(':').nth(2).map(str::to_uppercase)).unwrap_or_default().split('+').filter_map(|w| Kind::all().find(|k| k.facts().name.replace(' ', "") == w)).collect();
            if let Some(kind) = kinds.get(self.sent % kinds.len().max(1)) {
                let turn = yaw + [0.0, 0.35, -0.35, 0.7, -0.7][self.sent % 5];
                let far = if self.sent < 4 { 4.6 } else { 7.5 };
                if let Some(to) = (0..6).map(|n| at + ahead(turn) * (far - n as f32 * 0.7)).find(|to| g.floor.clear(at, *to, 0.5)) {
                    let level = g.level();
                    g.add_foe(*kind, to, level);
                    let f = g.foes.last_mut().expect("it was just added");
                    f.yaw = toward(at - to);
                    f.hidden = false;
                    f.life = f.life.min(f.max * 0.55);
                    f.wake();
                }
            }
            self.sent += 1;
        }
        self.friends(g, dt);
        let mut press = Vec::new();
        let foe = g.foes.iter().filter(|f| f.alive() && !f.tame && g.floor.sees(at, f.at)).min_by(|a, b| {
            // The nearest, but rather one that is in front already.
            let cost = |f: &crate::sim::foe::Foe| f.at.distance(at) + crate::sim::map::turn(yaw, toward(f.at - at)).abs() * 1.4;
            cost(a).total_cmp(&cost(b))
        });
        let (mut to, mut pitch) = (yaw, -0.03);
        if let Some(f) = foe {
            to = toward(f.at - at);
            let gap = f.at.distance(at) - f.wide() - 0.42;
            pitch = ((f.tall() * 0.62 - super::eye::HIGH) / (gap + 1.0)).atan().clamp(-0.45, 0.30);
            let reach = g.weapon().facts().reach;
            let coming = g.foes.iter().filter(|f| f.at.distance(at) < 5.0).filter_map(|f| f.omen()).any(|(_, _, left)| left < 0.13 && left > 0.0) || g.perils.iter().filter_map(|p| p.strikes_in(at)).any(|left| left < 0.16);
            if coming && self.next < 0.25 {
                self.side = -self.side.signum();
                press.push(Bind::Key(if self.side > 0.0 { KeyCode::KeyA } else { KeyCode::KeyD }));
                press.push(Bind::Key(KeyCode::Space));
                self.next = 0.32;
            } else {
                if gap > reach * 0.6 {
                    press.push(Bind::Key(KeyCode::KeyW));
                    if gap > reach * 2.5 {
                        press.push(Bind::Key(KeyCode::ShiftLeft));
                    }
                }
                if self.next <= 0.0 && gap < 9.0 {
                    self.blows += 1;
                    let near = gap < reach;
                    let (bind, wait) = match self.blows % 11 {
                        7 if near => { g.body.art = 1.0; (Bind::Key(KeyCode::KeyT), 1.0) }
                        4 => (Bind::Key(KeyCode::KeyQ), 0.55),
                        9 if near => (Bind::Key(KeyCode::KeyR), 0.75),
                        _ if near => (Bind::Mouse(MouseButton::Left), 0.30),
                        _ => { self.blows -= 1; (Bind::Key(KeyCode::KeyW), 0.05) }
                    };
                    press.push(bind);
                    self.next = wait;
                }
            }
        } else {
            press.push(Bind::Key(KeyCode::KeyW));
        }
        // A head turns quickly, and not at once.
        let look = self.look.get_or_insert((yaw, pitch));
        let k = 1.0 - (-9.0 * dt).exp();
        look.0 += crate::sim::map::turn(look.0, to) * k;
        look.1 += (pitch - look.1) * k * 0.7;
        Steer { look: *look, press }
    }

    /// The others go for whoever is nearest to them, and take turns at it.
    fn friends(&mut self, g: &mut Game, dt: f32) {
        use crate::sim::hero::Do;
        const PACE: f32 = 4.2;
        const BLOW: f32 = 0.62;
        for i in 0..g.others.len() {
            let (at, id) = (g.others[i].body.at, i as f32);
            let Some(n) = (0..g.foes.len()).filter(|n| g.foes[*n].alive() && !g.foes[*n].tame).min_by(|a, b| {
                let side = g.body.at + ahead(g.body.yaw + 0.8 * (1.0 - id)) * 4.0;
                g.foes[*a].at.distance(side).total_cmp(&g.foes[*b].at.distance(side))
            }) else {
                g.others[i].body.now = Do::Stand;
                continue;
            };
            let to = g.foes[n].at - at;
            let gap = to.length() - g.foes[n].wide() - 1.1;
            if gap > 0.2 {
                let next = g.floor.slide(at + to.normalize_or_zero() * PACE * dt.min(gap), 0.4, false);
                // Not through whoever is looking.
                if next.distance(g.body.at) > 1.3 {
                    g.others[i].body.at = next;
                }
            }
            let (before, now) = (((self.t - dt) + id * 0.21).rem_euclid(BLOW), (self.t + id * 0.21).rem_euclid(BLOW));
            g.others[i].body.yaw = toward(to);
            let blow = ((self.t + id * 0.21) / BLOW) as usize % 3;
            (g.others[i].body.now, g.others[i].body.t) = (Do::Strike { blow, heavy: false, landed: now > 0.2 }, now);
            if gap < 0.8 && before < 0.2 && now >= 0.2 {
                let harm = g.foes[n].max * if g.foes[n].kind.is_lord() { 0.004 } else { 0.22 };
                g.harm_foe(n, crate::sim::hero::Hit { harm, shake: 1.0, element: crate::data::arms::Element::None, from: at, by_hand: false, heavy: false, last: false });
            }
        }
    }
}

/// The most open place there is.
fn place(g: &mut Game) {
    let (mut best, mut most) = (g.body.at, 0);
    let mut yaw = g.body.yaw;
    for y in 0..g.floor.h {
        for x in 0..g.floor.w {
            let at = (Vec2::new(x as f32, y as f32) + 0.5) * CELL;
            if g.floor.tile_at(at) != Tile::Floor || g.floor.props.iter().any(|p| p.at.distance(at) < 3.0) {
                continue;
            }
            for i in 0..8 {
                let turn = i as f32 * std::f32::consts::FRAC_PI_4;
                let open = (1..9).take_while(|n| g.floor.clear(at, at + ahead(turn) * *n as f32 * 1.5, 0.7)).count();
                if open > most {
                    (best, most, yaw) = (at, open, turn);
                }
            }
        }
    }
    (g.body.at, g.body.yaw) = (best, yaw);
}
