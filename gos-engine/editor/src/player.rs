//! A whole game out of a project: with the menus, settings, rooms and co-op every game here has.

use crate::{
    widgets::{Came, Touch},
    session::{Ask, Input, MOST_HERE, News, Session, Shelf, Workshop},
    shapes::mark,
};
use bevy::{ecs::system::SystemParam, input::keyboard::KeyboardInput};
use oz_arcade::{
    app,
    controls::{Beside, Menu, Shakes},
    prelude::*,
    song::{Beat, Lead, MINOR, Pad, PLAIN, Song},
};
use oz_input::{actions::Hands as Held, bind::Bind, pad::button_named};
use gos_core::{kinds::Kind, project::{MOST_ACTIONS, Project, clean}, value::{Value, light}};
use std::{collections::BTreeMap, path::PathBuf, sync::{Arc, Mutex}};

/// The network port of everything made with gos-engine.
pub const PORT: u16 = 27_675;
/// Goes up when old and new programs would not understand each other.
pub const VERSION: u16 = 5;
/// Under this name its settings are kept and rooms on the local network are found.
pub const ID: &str = "gos-engine";
/// What it was called before, and so its folder too.
const OLD_ID: &str = "lathe";
/// Brings what was made under the old name along: games, settings and programs. Done once, before
/// anything is read.
pub fn move_in() {
    if let Some(home) = oz_arcade::save::home() {
        move_folder(&home.with_file_name(OLD_ID), &home.with_file_name(ID));
    }
}
fn move_folder(old: &std::path::Path, new: &std::path::Path) {
    if old.is_dir() && !new.exists() && let Err(e) = std::fs::rename(old, new) {
        eprintln!("could not move {} to {}: {e}", old.display(), new.display());
    }
}
/// How long the words at the end stand before the page comes, in seconds.
const SAVOUR: f32 = 3.2;

/// The page after a game.
const RESULT: u8 = 0;
/// Its own choices, by number.
const LEVEL: u16 = 0;
const HERE: u16 = 1;
const NEXT_LEVEL: u16 = 2;
const DESK: u16 = 3;

/// What the menus sound like. Everything made with gos-engine has these; its own sounds come after.
pub const CLICKS: &[Noise] = &[
    Noise { seconds: 0.07, make: |m| m.strike(0.0, 0.32, &[(880.0, 1.0, 70.0), (1_760.0, 0.3, 90.0)]), wet: 0.05, tail: 0.1 },
    Noise { seconds: 0.35, make: |m| { m.bell(0.0, 660.0, 0.3, 13.0); m.bell(0.06, 990.0, 0.28, 11.0); }, wet: 0.2, tail: 0.4 },
    Noise { seconds: 0.25, make: |m| { m.bell(0.0, 590.0, 0.28, 15.0); m.bell(0.05, 440.0, 0.25, 14.0); }, wet: 0.15, tail: 0.3 },
    Noise { seconds: 0.2, make: |m| m.strike(0.0, 0.4, &[(180.0, 1.0, 24.0), (233.0, 0.7, 28.0)]), wet: 0.1, tail: 0.2 },
];
/// What plays while nothing of a project does.
pub const THEME: &[Song] = &[Song { name: "BENCH LIGHT", bpm: 92.0, key: 45, scale: MINOR, chords: [1, 1, 6, 6, 4, 4, 5, 5], tune: ["5---3-1-", "2-3-5---", "6---5-3-", "1-------", "4---6-a-", "b---a-6-", "5---4-2-", "5-------"], lead: Lead::Bell, arp: [0, 2, 1, 2, 3, 2, 1, 2], beat: Beat::Half, pad: Pad::Warm, grit: 0.15, swing: 0.3, seed: 12, ..PLAIN }];
/// Where a project's sounds and songs begin.
pub const SHELF: Shelf = Shelf { sounds: CLICKS.len(), songs: THEME.len() };
/// Colors players can wear, as light.
pub const COLORS: &[Vec3] = &[Vec3::new(0.10, 0.36, 0.95), Vec3::new(0.95, 0.16, 0.10), Vec3::new(0.14, 0.75, 0.22), Vec3::new(1.0, 0.62, 0.06), Vec3::new(0.62, 0.20, 0.95), Vec3::new(0.08, 0.75, 0.75), Vec3::new(1.0, 0.30, 0.52), Vec3::new(0.75, 0.75, 0.82)];

/// What to play, handed from whoever starts it to the program that runs it.
#[derive(Clone, Default)]
pub struct Ticket {
    /// The game.
    pub project: Arc<Project>,
    /// The project folder at the desk to go back to; none if it was not started there.
    pub desk: Option<PathBuf>,
    /// A room to go into at once.
    pub join: Option<String>,
}

static NEXT: Mutex<Option<Ticket>> = Mutex::new(None);

/// Seconds until a friend's game is asked for again.
const ASK_AGAIN: f32 = 8.0;

/// Says what [`run`] plays when it is called.
pub fn hand_over(ticket: Ticket) {
    *NEXT.lock().unwrap_or_else(|e| e.into_inner()) = Some(ticket);
}

/// Where to go to play that, for [`oz_shell::Leave::To`].
pub fn place_of(ticket: Ticket) -> oz_shell::Place {
    let a = light(ticket.project.about.accent);
    let place = oz_shell::Place { id: ID, title: stay(ticket.project.about.title.clone()), accent: a.to_array(), run };
    hand_over(ticket);
    place
}

/// Words for as long as the program runs. Only names of games come here, and those are few.
fn stay(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The arcade's idea of a game, from a project.
fn game(p: &Project) -> &'static Game {
    let deeds: Vec<Deed> = p.about.actions.iter().take(MOST_ACTIONS).map(|a| {
        let key = |i: usize| a.keys.get(i).and_then(|k| Bind::parse(k));
        Deed { id: stay(a.id.clone()), title: stay(a.title.to_uppercase()), about: stay(a.about.to_uppercase()), keys: [key(0), key(1)], pad: button_named(&a.pad) }
    }).collect();
    Box::leak(Box::new(Game {
        title: stay(p.about.title.to_uppercase()),
        id: ID,
        tagline: stay(p.about.tagline.to_uppercase()),
        port: PORT,
        version: VERSION,
        endless: false,
        most: p.about.most.clamp(1, 8) as usize,
        accent: light(p.about.accent),
        common: &oz_arcade::controls::COMMON,
        pointer: false,
        board: |_| Vec::new(),
        deeds: Box::leak(deeds.into_boxed_slice()),
        options: &[],
        songs: THEME,
        sounds: CLICKS,
        hums: &[],
        clicks: [0, 1, 2, 3],
        colors: COLORS,
        setup,
        own: |_| Vec::new(),
        brief,
        page,
        extras: &[],
        act,
        pack: |w| {
            let t = w.resource::<Table>();
            bincode::serialize(&(t.level, t.mark)).unwrap_or_default()
        },
        unpack: |w, bytes| {
            if let Ok((level, mark)) = bincode::deserialize::<(u16, u64)>(bytes) {
                let mut t = w.resource_mut::<Table>();
                (t.level, t.theirs) = (level, mark);
            }
        },
    }))
}

/// Everything around the game that is played.
#[derive(Resource)]
struct Table {
    ticket: Ticket,
    /// A number that stands for the project, and the one of whoever's room this is.
    mark: u64,
    theirs: u64,
    /// Seconds until theirs is asked for (again): the answer may have been lost.
    ask_in: f32,
    level: u16,
    /// Players at this machine.
    here: usize,
    /// Pads and what they did last, of those beside the first.
    others: Vec<(Entity, Play)>,
    /// It has begun by itself, or did not have to.
    begun: bool,
    round: u32,
    /// How the last game ended.
    last: Option<(bool, String)>,
    pointer: Vec2,
}

impl Table {
    fn about(&self) -> &gos_core::project::About {
        &self.ticket.project.about
    }
    fn scene(&self) -> String {
        let a = self.about();
        a.levels.get(self.level as usize).unwrap_or(&a.start).clone()
    }
    /// Whether several can play before one screen: only where nobody has an eye of their own.
    fn shared_screen(&self) -> bool {
        let p = &self.ticket.project;
        let has_eye = |scene: &str| p.scenes.get(scene).is_some_and(|s| s.nodes.iter().any(|n| n.kind == Kind::Camera));
        self.about().most > 1 && p.scenes.values().flat_map(|s| &s.nodes).filter(|n| n.kind == Kind::Start).all(|n| !has_eye(&n.text("scene")))
    }
}

/// The game that runs. (Luau stays on the thread it was made on.)
#[derive(Default)]
struct Running(Option<Session>);

/// What a game kept for later, in a file under its name.
fn save_file(p: &Project) -> Option<PathBuf> {
    oz_arcade::save::home().map(|h| h.join("saves").join(format!("{}.json", clean(&p.about.title))))
}
/// What was kept the last time.
pub fn load(p: &Project) -> BTreeMap<String, Value> {
    save_file(p).and_then(|f| std::fs::read_to_string(f).ok()).map(|t| kept(&t)).unwrap_or_default()
}
/// Reads that, one thing after another: a bad one does not take the others with it.
fn kept(text: &str) -> BTreeMap<String, Value> {
    let all: BTreeMap<String, serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
    all.into_iter().filter_map(|(name, v)| Some((name, serde_json::from_value(v).ok()?))).collect()
}
/// Keeps it. Written beside and then moved, so that there is always a whole one.
pub fn keep(p: &Project, what: &BTreeMap<String, Value>) {
    let Some(file) = save_file(p) else { return };
    let text = serde_json::to_string_pretty(what).unwrap_or_default();
    if file.parent().map(std::fs::create_dir_all).is_none_or(|r| r.is_err()) || std::fs::write(file.with_extension("part"), text).and_then(|()| std::fs::rename(file.with_extension("part"), &file)).is_err() {
        warn!("could not keep {}", file.display());
    }
}

/// A scene's name for people.
pub fn title(name: &str) -> String {
    name.replace('_', " ").to_uppercase()
}

// ---- Menus ------------------------------------------------------------------------------------

fn setup(world: &World) -> Vec<Item<Act>> {
    let t = world.resource::<Table>();
    let mut items = Vec::new();
    if t.about().levels.len() > 1 {
        items.push(Item::new("LEVEL", Act::Own(LEVEL)).turns(title(&t.scene())));
    }
    if t.shared_screen() {
        items.push(Item::new("PLAYERS AT THIS SCREEN", Act::Own(HERE)).turns(t.here.to_string()));
    }
    items
}

fn brief(world: &World) -> Vec<Line> {
    let t = world.resource::<Table>();
    let a = t.about();
    let mut out = vec![big(a.title.to_uppercase(), 26.0, light(a.accent)), line(a.tagline.to_uppercase()), gap()];
    out.push(pair("PLAYERS", if a.most > 1 { format!("1 TO {}", a.most) } else { "1".into() }));
    if t.shared_screen() && t.here > 1 {
        out.push(line("EVERYBODY NEEDS A CONTROLLER; ONE OF YOU CAN TAKE THE KEYBOARD.").size(14.0));
    }
    let taught = a.actions.iter().filter(|a| !a.about.is_empty()).take(6);
    out.push(gap());
    out.extend(taught.map(|a| line(format!("{}: {}", a.title.to_uppercase(), a.about.to_uppercase())).size(14.0).color(Vec3::splat(0.6))));
    out
}

fn page(world: &World, _: u8) -> View<Act> {
    let t = world.resource::<Table>();
    let room = world.resource::<Room>();
    let (won, words) = t.last.clone().unwrap_or((false, String::new()));
    let mut v = View::new(if !words.is_empty() { words } else if won { "YOU DID IT".into() } else { "NOT THIS TIME".into() }, light(t.about().accent));
    v.sub = t.about().title.to_uppercase();
    v.clear = true;
    v.low = true;
    if room.hosting() {
        v.items.push(Item::new("AGAIN", Act::Begin));
        if won && (t.level as usize + 1) < t.about().levels.len() {
            v.items.insert(0, Item::new("NEXT LEVEL", Act::Own(NEXT_LEVEL)));
        }
    }
    v.items.push(Item::new(if room.online() { "BACK TO THE ROOM" } else { "BACK" }, Act::Back));
    if t.ticket.desk.is_some() {
        v.items.push(Item::new("BACK TO THE DESK", Act::Own(DESK)));
    }
    v
}

fn act(world: &mut World, n: u16, by: i32) {
    let by = if by == 0 { 1 } else { by.signum() };
    let mut t = world.resource_mut::<Table>();
    match n {
        LEVEL => {
            let many = t.about().levels.len().max(1) as i32;
            t.level = (t.level as i32 + by).rem_euclid(many) as u16;
        }
        HERE => {
            let most = MOST_HERE.min(t.about().most as usize) as i32;
            t.here = ((t.here as i32 - 1 + by).rem_euclid(most) + 1) as usize;
        }
        NEXT_LEVEL => {
            t.level += 1;
            world.resource_mut::<Room>().start(oz_arcade::shell::START_IN);
        }
        DESK => {
            let desk = t.ticket.desk.clone();
            world.write_message(oz_shell::Leave::To(crate::desk_place(desk)));
        }
        _ => {}
    }
}

// ---- Every frame ------------------------------------------------------------------------------

#[derive(SystemParam)]
struct Kit<'w, 's> {
    easel: ResMut<'w, Easel>,
    sparks: ResMut<'w, Sparks>,
    hud: ResMut<'w, Hud>,
    speaker: ResMut<'w, Speaker>,
    shakes: ResMut<'w, Shakes>,
    settings: Res<'w, Settings>,
    menu: Res<'w, Menu>,
    play: Res<'w, Play>,
    beside: ResMut<'w, Beside>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    wheel: Res<'w, bevy::input::mouse::AccumulatedMouseScroll>,
    typed: MessageReader<'w, 's, KeyboardInput>,
    pads: Query<'w, 's, (Entity, &'static Gamepad)>,
    windows: Query<'w, 's, &'static Window>,
    scale: Res<'w, UiScale>,
}

#[allow(clippy::too_many_arguments)]
fn round(mut t: ResMut<Table>, mut running: NonSendMut<Running>, mut room: ResMut<Room>, mut shell: ResMut<Shell>, mut work: ResMut<Workshop>, time: Res<Time>, mut kit: Kit, mut leave: MessageWriter<oz_shell::Leave>) {
    let t = &mut *t;
    let session = &mut running.0;
    let dt = time.delta_secs().min(0.1);
    work.deliver(&mut kit.speaker);
    if let Some(code) = t.ticket.join.take() {
        let mut settings = kit.settings.clone();
        room.join(&code, &mut settings);
        shell.show(&[Page::Title]);
    }
    // In somebody's room with another game than theirs: theirs is fetched, and played instead.
    if !room.hosting() && room.online() && !room.joining() && t.theirs != 0 && t.theirs != t.mark {
        t.ask_in -= dt;
        if t.ask_in <= 0.0 {
            t.ask_in = ASK_AGAIN;
            room.say(&Ask::Project);
        }
        for news in room.news::<News>() {
            if let News::Project(bytes) = news
                && let Some(p) = Project::unpack(&bytes)
            {
                let join = room.code().map(String::from);
                room.leave();
                leave.write(oz_shell::Leave::To(place_of(Ticket { project: Arc::new(p), desk: t.ticket.desk.clone(), join })));
                return;
            }
        }
        kit.hud.word(At::Middle, Vec2::new(0.0, 60.0), 20.0, Vec3::ONE, "GETTING THE GAME FROM YOUR FRIEND...");
        return;
    }
    t.ask_in = 0.0;
    if !room.playing() {
        if room.hosting() {
            for (_, ask) in room.hear::<Ask>() {
                if matches!(ask, Ask::Project) {
                    room.tell(&News::Project(t.ticket.project.pack()));
                }
            }
            let _ = room.news::<News>();
        }
        if t.about().own_menu && t.ticket.join.is_none() && !t.begun && room.seats().is_empty() {
            room.alone(&kit.settings);
            room.start(AT_ONCE);
        }
        t.begun = true;
        t.others.clear();
        kit.beside.0.clear();
        (shell.free, shell.claims) = (false, false);
        back(t, session, &mut kit, dt);
        return;
    }
    if t.round != room.round() || session.is_none() {
        t.round = room.round();
        let seed = room.round() as u64 * 7_919 + t.mark % 1_000;
        *session = Some(Session::new(t.ticket.project.clone(), &t.scene(), seed, load(&t.ticket.project), room.me, !room.hosting()));
        t.last = None;
        kit.sparks.clear();
        kit.hud.hush();
        // Who holds what: the last pads belong to those beside, the first player has the rest.
        let mut pads: Vec<Entity> = kit.pads.iter().map(|p| p.0).collect();
        pads.sort();
        let beside = if t.shared_screen() { t.here - 1 } else { 0 };
        t.others = pads.iter().rev().take(beside).rev().map(|e| (*e, Play::default())).collect();
        kit.beside.0 = t.others.iter().map(|o| o.0).collect();
        if t.others.len() < beside {
            shell.say("NOT ENOUGH CONTROLLERS FOR EVERYBODY");
        }
    }
    let Some(s) = session else { return };
    let mut inputs = vec![Input::of(&kit.play)];
    for (pad, before) in &mut t.others {
        *before = kit.pads.get(*pad).ok().filter(|_| !shell.busy()).map(|(_, p)| Play::of(Held { keys: None, pads: &[p] }, &kit.settings, before, dt)).unwrap_or_default();
        inputs.push(Input::of(before));
    }
    if s.choosing {
        // What is pressed in a list is not pressed in the game.
        inputs.iter_mut().for_each(|i| (i.held, i.hit, i.step) = (0, 0, Vec2::ZERO));
    }
    s.paused = room.paused && !room.online() || room.time() < 0.0;
    s.advance(dt, &inputs, Some(&mut room));
    for said in std::mem::take(&mut s.log) {
        // Players are not told of mistakes in scripts; whoever looks into the log is.
        match (said.wrong, said.place) {
            (true, Some((script, line))) => error!("{script}:{line}: {}", said.text),
            (true, None) => error!("{}", said.text),
            _ => info!("{}", said.text),
        }
    }
    s.show(dt, SHELF, &mut kit.easel, &mut kit.sparks, &mut kit.hud, &mut kit.speaker, &mut kit.shakes, &kit.settings, &kit.menu);
    if !shell.busy() {
        let at = kit.windows.single().ok().and_then(Window::cursor_position).map(|p| p / kit.scale.0);
        let moved = at.is_some_and(|p| p.distance(t.pointer) > 0.5);
        t.pointer = at.unwrap_or(t.pointer);
        let typed: Vec<_> = kit.typed.read().cloned().collect();
        let touch = Touch { mouse: at, moved, clicked: kit.mouse.just_pressed(MouseButton::Left), down: kit.mouse.pressed(MouseButton::Left), away: kit.mouse.just_pressed(MouseButton::Right), wheel: kit.wheel.delta.y, typed: &typed };
        match s.choose(&kit.menu, touch, dt, &mut kit.hud, Some(&mut room)) {
            Came::Nothing => {}
            Came::Moved => kit.speaker.play_as(0, 0.7, 1.0),
            Came::Taken => {
                kit.speaker.play_as(1, 0.7, 1.0);
                kit.shakes.0.push((0.2, 0.05));
            }
        }
        (shell.free, shell.claims) = (s.pointing, s.claims);
    }
    if room.time() < 0.0 {
        let left = -room.time() as f32;
        let k = left.fract();
        if left < 3.0 {
            kit.hud.write(At::Middle, Vec2::new(0.0, -60.0), 70.0 + 50.0 * k, Vec3::ONE, (k * 2.0).min(1.0), format!("{:.0}", left.ceil()), true);
        }
    }
    if let Some(kept) = s.kept.take() {
        keep(&t.ticket.project, &kept);
    }
    if let Some((won, words, since)) = &s.over {
        if t.last.is_none() {
            // A script may have gone to another level since.
            let scene = s.engine.stage().scene.clone();
            if let Some(level) = t.about().levels.iter().position(|l| *l == scene) {
                t.level = level as u16;
            }
        }
        t.last = Some((*won, words.clone()));
        shell.results = Some(RESULT);
        if *since > SAVOUR && room.hosting() {
            room.finish();
        }
    }
}

/// Seconds until a game with a main menu of its own is seen.
const AT_ONCE: f64 = 0.1;

/// Behind the menus: the game's first scene, standing, seen from slowly around it.
fn back(t: &mut Table, session: &mut Option<Session>, kit: &mut Kit, dt: f32) {
    kit.speaker.song = if t.ticket.project.songs.contains_key(&t.about().song) { SHELF.songs + t.ticket.project.songs.keys().position(|s| *s == t.about().song).unwrap_or(0) } else { 0 };
    kit.speaker.drive = 0.15;
    if session.as_ref().is_none_or(|s| s.over.is_none() && t.round != 0) {
        let scene = t.scene();
        *session = Some(Session::new(t.ticket.project.clone(), &scene, 1, BTreeMap::new(), 0, false));
    }
    // (Whatever stands here is never the next round, whose number may be the same in another room.)
    t.round = 0;
    let Some(s) = session else { return };
    s.paused = true;
    let (song, drive) = (kit.speaker.song, kit.speaker.drive);
    s.still(dt, &mut kit.easel, &mut kit.sparks);
    (kit.speaker.song, kit.speaker.drive) = (song, drive);
}

/// Plays what was handed over. Without anything it is an empty game to join others with.
pub fn run() {
    move_in();
    let ticket = NEXT.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_else(|| Ticket { project: Arc::new(Project::fresh("GOS-ENGINE")), ..default() });
    let game = game(&ticket.project);
    app::run(game, move |app| {
        let mark = mark(&ticket.project.pack());
        let mut work = Workshop::default();
        work.follow(&ticket.project, SHELF, &mut app.world_mut().resource_mut::<Speaker>());
        app.insert_resource(work)
            .insert_resource(Table { ticket, mark, theirs: 0, ask_in: 0.0, level: 0, here: 1, others: Vec::new(), begun: false, round: u32::MAX, last: None, pointer: Vec2::ZERO })
            .init_non_send::<Running>()
            .add_systems(Update, round.in_set(GameSet));
        let mut words = oz_arcade::script::Words::default();
        // `level 2`: what is played.
        words.0.push(("level", |w, n| w.resource_mut::<Table>().level = n.first().map_or(0, |k| *k as u16)));
        // `stand x y z`: the first player is there.
        words.0.push(("stand", |w, n| {
            if let ([x, y, z, ..], Some(mut running)) = (n, w.get_non_send_mut::<Running>())
                && let Some(s) = &mut running.0
            {
                let mut stage = s.engine.stage_mut();
                let me = stage.me;
                if let Some(node) = stage.person(me).map(|p| p.node) {
                    stage.put(node, Some(Vec3::new(*x, *y, *z)), None);
                }
            }
        }));
        // `robot`: from now on scripts of the game move the first player, as they do bots.
        words.0.push(("robot", |w, _| {
            if let Some(mut running) = w.get_non_send_mut::<Running>()
                && let Some(s) = &mut running.0
            {
                let mut stage = s.engine.stage_mut();
                let me = stage.me;
                if let Some(p) = stage.person_mut(me) {
                    p.bot = true;
                }
            }
        }));
        app.insert_resource(words);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_made_under_the_old_name_comes_along() {
        let dir = std::env::temp_dir().join(format!("gos_engine_moves_{}", std::process::id()));
        let (old, new) = (dir.join(OLD_ID), dir.join(ID));
        std::fs::create_dir_all(old.join("projects/mine")).unwrap();
        move_folder(&old, &new);
        assert!(new.join("projects/mine").is_dir() && !old.exists());
        // (What is there already is never overwritten.)
        std::fs::create_dir_all(old.join("projects/other")).unwrap();
        move_folder(&old, &new);
        assert!(old.join("projects/other").is_dir() && !new.join("projects/other").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hands_are_small_on_the_line() {
        let sent = gos_core::net::Sent { step: 1, hands: vec![default(); 2] };
        assert!(bincode::serialize(&sent).unwrap().len() < 120);
    }

    #[test]
    fn the_menus_sound_right() {
        oz_arcade::speaker::check(game(&Project::fresh("TRY")));
    }

    #[test]
    fn one_bad_thing_in_a_save_does_not_take_the_others_with_it() {
        let good = BTreeMap::from([("gold".to_string(), Value::from(7.0)), ("name".to_string(), Value::from("ANN"))]);
        let text = serde_json::to_string(&good).unwrap();
        assert_eq!(kept(&text), good);
        assert_eq!(kept(&text.replacen('{', "{\"bad\": {\"Number\": null},", 1)), good);
        assert_eq!(kept("nothing"), BTreeMap::new());
    }
}
