//! Every screen. A [`Page`] is turned into a [`View`] from what is true right now, and drawn
//! again when that changes; what its items do is an [`Act`].

use crate::race::Handling;
use crate::{
    campaign::{self, LEVELS_PER_WORLD, Medal, WORLDS},
    clipboard,
    controls::{Do, Hold, Inputs, Menu},
    editor::{Edit, Editor, Order, STAMPS},
    face::Faces,
    level::{Kind, Laws, Level},
    look::look,
    marbles::{DESIGNS, TRAILS, Tailor, Wardrobe, Whirl},
    music,
    online::{After, CUPS, Club, LIMITS, PHRASES, Part},
    options::{self, SETTINGS},
    physics::clock,
    race::{BAD, GOLD, GOOD, Launch, Phase, Racer, Racing, Run, Scene, Source, medal_color},
    save::{self, Profile, Settings},
    sound::{Fx, Speaker},
    stage::{Kit, MAX_SEATS, Stage},
    ui::{self, Choice, Press, DIM, INK, Item, Line, Shape, Sheet, View, bar, big, gap, line, pair},
};
use bevy::{
    ecs::system::SystemParam,
    input::{ButtonState, keyboard::{Key, KeyboardInput}},
    prelude::*,
    camera::visibility::RenderLayers,
};
use oz_input::{actions::Action, bind::{Bind, KEYS}};
use oz_net::meet::Progress;

/// What a level is being chosen for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Aim {
    Solo,
    Versus,
    Room,
    /// To take apart in the editor.
    Copy,
    /// To take apart together with the room.
    Build,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Field {
    Name,
    Code,
    Share,
    /// Something to say in the room.
    Chat,
    /// Of the level being edited.
    Title,
    Hint,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Page {
    Title,
    Worlds(Aim),
    Levels(Aim, usize),
    Endless(Aim),
    /// The maps you earn.
    Bonus(Aim),
    /// The open ones.
    Parks(Aim),
    Results,
    Pause,
    /// Whose, and trails instead of marbles.
    Garage(usize, bool),
    Settings(usize),
    /// The controller's buttons instead of the keyboard's.
    Binds(bool),
    /// The editor's controls instead of the marble's.
    HowTo(bool),
    Workshop(Aim),
    Mine(String),
    Tools,
    Rules,
    Stamps,
    Versus,
    Online,
    Room,
    /// What the room builds together.
    Site,
    Standings,
    /// Getting friends in, and how the room is played (the host's).
    Invite,
    House,
    /// Things to say, one press each.
    Quick,
    Type(Field),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Nothing,
    Go(Page),
    Back,
    Quit,
    Continue,
    Level(Aim, usize),
    Extra(Aim, usize),
    /// A run as set, or the last one once more.
    Run(bool),
    /// An endless run with nothing behind you and as many falls as you like.
    Fun,
    /// The same two for everyone in the room.
    Together(bool),
    Limit,
    /// Into the level the room builds; a new one; and racing it.
    Build,
    NewSite,
    RaceSite,
    /// Marble powers in this room.
    Powers,
    Own(Aim, String),
    Marathon(usize),
    Again,
    Next,
    Leave,
    Set(usize),
    ResetTab(usize),
    Wear(usize),
    Trail(usize),
    Bind(Do),
    ResetBinds,
    /// The editor's first steps again.
    Lesson,
    New,
    Surprise,
    Paste,
    EditOwn(String),
    CopyOwn(String),
    Duplicate(String),
    Delete(String),
    Order(Order),
    World,
    Law(usize),
    Key(char),
    Erase,
    Done,
    Start,
    Rounds,
    Host,
    Around,
    Found(usize),
    PasteJoin,
    CopyReply,
    Ready,
    Say(usize),
    After,
    Cup,
    AnyMap,
    NewCode,
    Rejoin,
    Kick(u32),
    EndRace,
    Open,
    Go4,
    CopyRoom,
    CopyInvite,
    PasteReply,
    LeaveRoom,
    SitOut,
}

#[derive(Resource, Default)]
pub struct Pages {
    stack: Vec<(Page, usize)>,
    /// Just opened: whatever was pressed to get here is not meant for it.
    fresh: bool,
    /// A direction held from before (a marble was being rolled) does not move the cursor.
    still: bool,
    typed: String,
    pub crew: Vec<Hold>,
    capture: Option<Do>,
    note: Option<(String, f32)>,
    /// The first row of a long list on show, and that the mouse put it there.
    scroll: (usize, bool),
    /// The slider the mouse has hold of.
    held: Option<usize>,
    /// Pressed once already: do it the second time.
    sure: Option<Act>,
    /// Where the marble in the garage stands.
    spot: Option<Vec3>,
    news: Vec<String>,
}

impl Pages {
    /// For scripts: what is open.
    pub fn told(&self) -> String {
        format!("{:?} scroll {:?}", self.stack.last(), self.scroll)
    }
    pub fn open(&self) -> bool {
        !self.stack.is_empty()
    }
    pub fn halts(&self) -> bool {
        self.open()
    }
    pub fn pause(&mut self) {
        self.push(Page::Pause);
    }
    pub fn push(&mut self, page: Page) {
        self.fresh = true;
        self.still = self.stack.is_empty();
        self.sure = None;
        let cursor = match &page {
            Page::Garage(..) => usize::MAX,
            _ => 0,
        };
        self.stack.push((page, cursor));
    }
    pub fn close(&mut self) {
        self.stack.clear();
        self.sure = None;
    }
    pub fn home(&mut self, page: Page) {
        self.close();
        self.push(page);
    }
    /// Somewhere among the pages that are open.
    pub fn at(&self, page: &Page) -> bool {
        self.stack.iter().any(|p| p.0 == *page)
    }
    pub fn top(&self) -> Option<&Page> {
        self.stack.last().map(|p| &p.0)
    }
    /// Swaps the page on top (another tab of it).
    fn swap(&mut self, page: Page) {
        self.stack.pop();
        self.push(page);
        self.fresh = false;
    }
    fn say(&mut self, text: impl Into<String>) {
        self.note = Some((text.into(), 3.5));
    }
    /// The camera, when a page wants it.
    pub fn showcase(&self) -> Option<Transform> {
        self.spot.map(|at| Transform::from_translation(at + Vec3::new(-1.15, 0.45, 3.0)).with_rotation(Quat::from_rotation_x(-0.25)))
    }
}

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        let mut pages = Pages::default();
        // (Scripts that take pictures begin wherever they like.)
        if std::env::var_os("SLIPSTONE_NO_TITLE").is_none() {
            pages.home(Page::Title);
        }
        app.insert_resource(pages)
            .init_resource::<Club>()
            .add_systems(Update, (crate::online::listen, crate::online::follow, crate::online::weigh_up).chain().before(Racing))
            .add_systems(Update, crate::online::tags.after(Racing))
            .add_systems(Update, hold_mouse.after(crate::editor::Editing))
            .add_systems(Update, (after_race, lost, talk, act, demo, stand, song, draw, ui::slide).chain().after(crate::editor::Editing));
    }
}

/// Everything a page may look at or change.
#[derive(SystemParam)]
struct Desk<'w> {
    pages: ResMut<'w, Pages>,
    settings: ResMut<'w, Settings>,
    profile: ResMut<'w, Profile>,
    club: ResMut<'w, Club>,
    run: ResMut<'w, Run>,
    trek: Res<'w, crate::endless::Trek>,
    scene: ResMut<'w, Scene>,
    editor: ResMut<'w, Editor>,
    menu: Res<'w, Menu>,
    speaker: ResMut<'w, Speaker>,
    launch: MessageWriter<'w, Launch>,
    edit: MessageWriter<'w, Edit>,
    exit: MessageWriter<'w, oz_shell::Leave>,
}

// ---- What pages say ------------------------------------------------------------------------

/// Where PLAY goes: the first open level without a medal, then those worth another try.
fn next_level(profile: &Profile) -> usize {
    let open: Vec<usize> = (0..campaign::all().len()).filter(|i| profile.level_open(*i)).collect();
    let short = |want: Option<Medal>| open.iter().copied().find(|i| profile.medal(*i) < want);
    short(Some(Medal::Bronze)).or_else(|| short(Some(Medal::Gold))).or_else(|| short(Some(Medal::Platinum))).unwrap_or(0)
}

/// How marbles roll, right where a level is picked.
fn handling(settings: &Settings) -> Item<Act> {
    let n = SETTINGS.iter().position(|s| s.id == "handling").unwrap_or(0);
    Item::new("HANDLING", Act::Set(n)).turns(SETTINGS[n].shown(settings)).color(GOLD)
}

/// The unlock closest to being won.
fn next_prize(profile: &Profile) -> Option<(String, String, f32)> {
    let marbles = DESIGNS.iter().map(|d| (d.name, d.need, "MARBLE"));
    let trails = TRAILS.iter().map(|t| (t.name, t.need, "TRAIL"));
    let maps = campaign::BONUS.iter().zip(campaign::bonus()).map(|(b, e)| (e.level.name.as_str(), b.1, "MAP"));
    marbles
        .chain(trails)
        .chain(maps)
        .filter(|p| !p.1.met(profile))
        .map(|(name, need, what)| {
            let (have, want) = need.progress(profile);
            (format!("{name} {what}"), need.text(), have as f32 / want.max(1) as f32)
        })
        // (The first of equals: they are listed easiest first.)
        .fold(None, |best: Option<(String, String, f32)>, p| if best.as_ref().is_some_and(|b| b.2 >= p.2) { best } else { Some(p) })
}

fn level_name(index: usize) -> String {
    format!("{}-{}  {}", index / LEVELS_PER_WORLD + 1, index % LEVELS_PER_WORLD + 1, campaign::all()[index].level.name)
}

/// (button, what, more about it)
fn lessons(menu: &Menu, settings: &Settings, editor: bool) -> Vec<(String, String, String)> {
    let pad = menu.device.is_pad();
    let say = |keys: &str, sticks: &str| if pad { sticks.to_string() } else { keys.to_string() };
    let on = |a: Do| menu.prompt(settings, a);
    let l = |button: String, what: &str, more: &str| (button, what.to_string(), more.to_string());
    let roll = [Do::Forward, Do::Left, Do::Back, Do::Right].map(on).join(" ");
    if editor && !pad {
        // As in Godot, down to the keys.
        return vec![
            l("HOLD RIGHT".into(), "LOOK AND FLY", "WITH W A S D Q E, SHIFT IS FASTER, THE WHEEL SETS THE SPEED. SHIFT F: WITHOUT HOLDING"),
            l("HOLD MIDDLE".into(), "TURN THE VIEW", "SHIFT SLIDES IT, CTRL ZOOMS, AND SO DOES THE WHEEL. 1 3 7 ON THE NUMBER PAD: FRONT, SIDE, TOP"),
            l("CLICK".into(), "PLACE OR CHOOSE", "PARTS CLICK ON TO THE ENDS OF OTHERS. A RIGHT CLICK PUTS THE ONE IN HAND AWAY"),
            l("W E R".into(), "MOVE, TURN, SIZE", "HANDLES ON THE CHOSEN PART. X Y Z WHILE DRAGGING: ONLY THAT WAY"),
            l(on(Do::Focus), "LOOK AT IT", "BRINGS THE CHOSEN PART TO THE MIDDLE"),
            l("SHIFT WHEEL".into(), "HEIGHT", "OF THE PART IN HAND OR CHOSEN. OR PAGE UP AND DOWN"),
            l("ARROWS".into(), "KNOBS", "OR DRAG A KNOB LEFT AND RIGHT. WITH SHIFT THEY MOVE THE CURSOR"),
            l("CTRL".into(), "D C V X Z S", "ANOTHER, COPY, PASTE, CUT, UNDO (SHIFT: REDO), SAVE"),
            l(format!("B  Y  {}", on(Do::Shelf)), "BUILD, SNAP, SHELF", "BUILD WITH THE PART IN HAND, FINE STEPS, THE NEXT SHELF"),
            l("F5  F6".into(), "PLAY", "FROM THE START, OR FROM THE CURSOR"),
            l("ESC".into(), "LET GO, THEN MENU", "READY-MADE STRETCHES, AREAS, RULES, SHARING"),
        ];
    }
    if editor {
        return vec![
            l("LEFT STICK".into(), "MOVE", "THE CURSOR ON THE GRID"),
            l(format!("{} {}", on(Do::Lower), on(Do::Raise)), "DOWN AND UP", "THE HEIGHT PARTS ARE PLACED AT"),
            l(on(Do::Place), "PLACE", "THE PART IN HAND. WITH CHAIN ON, THE NEXT ONE JOINS UP BY ITSELF"),
            l(on(Do::Turn), "TURN", "A QUARTER AT A TIME"),
            l(format!("{} {}", on(Do::LastPiece), on(Do::NextPiece)), "OTHER PARTS", "ONE BY ONE"),
            l(on(Do::Shelf), "NEXT SHELF", "TRACK, CURVES, RIDES, TROUBLE AND MORE"),
            l("D-PAD".into(), "KNOBS", "UP AND DOWN PICK ONE, LEFT AND RIGHT TURN IT"),
            l(format!("{} {}", on(Do::Grab), on(Do::Delete)), "CHOOSE, DELETE", "WHAT THE CURSOR IS ON. A CHOSEN PART MOVES WITH THE LEFT STICK"),
            l("RIGHT STICK".into(), "LOOK AROUND", ""),
            l(format!("HOLD {}", on(Do::Shelf)), "MORE BUTTONS", "WITH THE OTHERS: PLAY, SELECT, GRID, CHAIN, NEARER AND FURTHER, REDO"),
            l(on(Do::Tools), "TOOLS", "TEST DRIVE, READY-MADE STRETCHES, AREAS, RULES, SHARING"),
        ];
    }
    vec![
        l(say(&roll, "LEFT STICK"), "ROLL", "YOU PUSH, THE MARBLE SPINS UP. PUSH AGAINST IT TO BRAKE"),
        l(say("MOUSE", "RIGHT STICK"), "LOOK", "FORWARD IS ALWAYS AWAY FROM THE CAMERA"),
        l(format!("{} {}", on(Do::TurnLeft), on(Do::TurnRight)), "TURN THE CAMERA", "SPEED, DIRECTION AND MORE ARE UNDER SETTINGS, CAMERA"),
        l(on(Do::Center), "CAMERA BEHIND YOU", "AT ONCE, THE WAY YOU ROLL"),
        l(on(Do::Jump), "JUMP", "HOLD IT TO JUMP THE MOMENT YOU LAND"),
        l(on(Do::Power), "USE A POWER", "THE ONE YOU ROLLED THROUGH LAST"),
        l(on(Do::Checkpoint), "LAST CHECKPOINT", "THE CLOCK KEEPS RUNNING"),
        l(on(Do::Restart), "START OVER", "AT ONCE. THE CLOCK WAITS FOR YOUR FIRST PUSH"),
        l(on(Do::LookBack), "LOOK BEHIND", ""),
        l(on(Do::Pause), "PAUSE", ""),
    ]
}

fn level_side(profile: &Profile, level: &Level, campaign: bool, accent: Vec3) -> Vec<Line> {
    let r = profile.record(&save::key(level, campaign));
    let mut out = vec![big(level.name.clone(), 26.0, INK)];
    if !level.hint.is_empty() {
        out.push(line(level.hint.clone()).size(14.0).color(accent.lerp(INK, 0.4)));
    }
    out.push(gap());
    if level.par > 0 {
        for medal in Medal::ALL.into_iter().rev() {
            let won = r.best > 0 && r.best <= medal.time(level.par);
            out.push(pair(format!("{}{}", medal.title(), if won { "  WON" } else { "" }), clock(medal.time(level.par))).color(if won { medal_color(medal) } else { DIM }));
        }
        out.push(gap());
    }
    out.push(pair("YOUR BEST", if r.best > 0 { clock(r.best) } else { "-".into() }).color(GOLD));
    let with = profile.record(&save::powered(&save::key(level, campaign))).best;
    if with > 0 {
        out.push(pair("WITH MARBLE POWERS", clock(with)).color(accent.lerp(INK, 0.3)));
    }
    let mine = profile.record(&save::felt(&save::key(level, campaign))).best;
    if mine > 0 {
        out.push(pair("WITH MY OWN HANDLING", clock(mine)).color(accent.lerp(INK, 0.3)));
    }
    for (i, ms) in r.top.iter().enumerate().skip(1) {
        out.push(pair(format!("  {}.", i + 1), clock(*ms)).size(14.0).color(DIM.lerp(INK, 0.4)));
    }
    if level.has(Kind::Relic) {
        out.push(gap());
        out.push(if r.relic { line("RELIC FOUND").color(GOOD) } else { line("A RELIC IS HIDDEN HERE").color(DIM.lerp(INK, 0.3)) });
    }
    out
}

fn view(page: &Page, cursor: usize, desk: &Desk, racers: &[(String, Vec3, Option<u32>, Option<usize>)]) -> View<Act> {
    let Desk { pages, settings, profile, club, run, scene, editor, menu, .. } = desk;
    let accent = look(if **scene == Scene::Edit { editor.level.world } else { run.level.world }).ui;
    let i = |label: &str, act: Act| Item::new(label, act);
    let mut v = View::new("", accent);
    let choose = (menu.accept(), "CHOOSE".to_string());
    let back = (menu.back(), "BACK".to_string());
    v.foot = vec![choose, back];
    match page {
        Page::Title => {
            (v.title, v.logo) = ("SLIPSTONE".into(), true);
            v.sub = "ROLL FAST. FALL LESS. BEAT YOURSELF".into();
            let next = next_level(profile);
            v.items = vec![
                i("PLAY", Act::Continue).value(level_name(next)),
                i("WORLDS", Act::Go(Page::Worlds(Aim::Solo))),
                i("ENDLESS", Act::Go(Page::Endless(Aim::Solo))).value("HOW FAR?"),
                i("TOGETHER ON THIS SCREEN", Act::Go(Page::Versus)).value("2 TO 4"),
                i("PLAY ONLINE", Act::Go(Page::Online)).value(if club.on() { "IN A ROOM" } else { "" }),
                i("LEVEL EDITOR", Act::Go(Page::Workshop(Aim::Solo))),
                i("MARBLES", Act::Go(Page::Garage(0, false))),
                i("SETTINGS", Act::Go(Page::Settings(0))),
                i("HOW TO PLAY", Act::Go(Page::HowTo(false))),
                i(oz_shell::quit_label(), Act::Quit),
            ];
            let t = profile.tally();
            let all = campaign::all().len() as u32;
            v.side = vec![pair("MEDAL POINTS", format!("{} / {}", t.medals, all * 4)), bar(t.medals as f32 / (all * 4) as f32, GOLD), pair("RELICS", format!("{} / {all}", t.relics)), bar(t.relics as f32 / all as f32, Vec3::new(0.5, 1.0, 0.8))];
            if let Some((name, how, k)) = next_prize(profile) {
                v.side.extend([gap(), line("NEXT PRIZE").size(13.0).color(DIM.lerp(INK, 0.3)), big(name, 22.0, accent.lerp(INK, 0.4)), line(how).size(14.0), bar(k, accent)]);
            }
            v.foot.pop();
        }
        Page::Worlds(aim) => {
            v.title = match aim { Aim::Solo => "WORLDS", Aim::Copy => "COPY WHICH LEVEL?", Aim::Build => "START FROM WHICH?", _ => "CHOOSE A MAP" }.into();
            let t = profile.tally();
            v.items = WORLDS.iter().enumerate().map(|(w, info)| {
                let open = profile.world_open(w) || matches!(aim, Aim::Versus | Aim::Room | Aim::Build);
                let value = if open { format!("{} / {LEVELS_PER_WORLD}", t.worlds[w]) } else { format!("{} MEDAL POINTS", info.medals) };
                i(info.name, if open { Act::Go(Page::Levels(*aim, w)) } else { Act::Nothing }).value(value).lock(!open).color(look(w as u8).ui)
            }).collect();
            v.items.push(i("PLAYGROUNDS", Act::Go(Page::Parks(*aim))).value("OPEN MAPS").color(GOOD));
            let earned = campaign::BONUS[..campaign::PARKS].iter().filter(|b| b.1.met(profile)).count();
            v.items.push(i("BONUS MAPS", Act::Go(Page::Bonus(*aim))).value(format!("{earned} / {} EARNED", campaign::PARKS)).color(GOLD));
            if !matches!(aim, Aim::Copy | Aim::Build) {
                v.items.push(i("YOUR OWN LEVELS", Act::Go(Page::Workshop(*aim))));
            }
            if *aim == Aim::Room {
                v.items.push(i("ENDLESS", Act::Go(Page::Endless(Aim::Room))).value("WHO GETS FARTHEST?").color(GOLD));
                v.items.push(i("ANY MAP", Act::AnyMap).value("SURPRISE US"));
            }
            if cursor == WORLDS.len() {
                v.accent = GOOD;
                v.side = vec![big("PLAYGROUNDS", 30.0, INK), line("SKATEPARKS, BIG FLOORS, TOWERS AND FORESTS OF PILLARS. NO SET WAY ROUND: FIND YOUR OWN").color(GOOD.lerp(INK, 0.4))];
            }
            if let Some(info) = WORLDS.get(cursor) {
                v.accent = look(cursor as u8).ui;
                v.side = vec![big(info.name, 30.0, INK), line(info.blurb).color(v.accent.lerp(INK, 0.4)), gap(), pair("YOUR MEDAL POINTS", t.medals.to_string()), pair("NEEDED TO ENTER", info.medals.to_string())];
                if profile.marathons[cursor] > 0 {
                    v.side.push(pair("BEST MARATHON", clock(profile.marathons[cursor])).color(GOLD));
                }
            }
        }
        Page::Levels(aim, w) => {
            v.title = WORLDS[*w].name.into();
            v.sub = WORLDS[*w].blurb.into();
            v.accent = look(*w as u8).ui;
            v.tabs = WORLDS.iter().enumerate().map(|(n, world)| (world.name.to_string(), n == *w)).collect();
            v.foot.push((menu.tabs(), "OTHER WORLDS".into()));
            v.shape = Shape::Cards(2);
            v.items = (w * LEVELS_PER_WORLD..(w + 1) * LEVELS_PER_WORLD).map(|n| {
                let open = profile.level_open(n) || matches!(aim, Aim::Versus | Aim::Room | Aim::Build);
                let medal = profile.medal(n);
                let best = profile.record(&save::key(&campaign::all()[n].level, true)).best;
                let item = i(&level_name(n), if open { Act::Level(*aim, n) } else { Act::Nothing }).value(if !open { "LOCKED".into() } else if best > 0 { clock(best) } else { "NEW".into() }).lock(!open);
                if let Some(m) = medal { item.color(medal_color(m)) } else { item }
            }).collect();
            if *aim == Aim::Solo {
                let open = profile.tally().worlds[*w] as usize == LEVELS_PER_WORLD || std::env::var_os("SLIPSTONE_UNLOCK").is_some();
                v.items.push(i("MARATHON", if open { Act::Marathon(*w) } else { Act::Nothing }).value(if open { "ALL IN A ROW" } else { "FINISH THEM ALL FIRST" }).lock(!open));
            }
            if matches!(aim, Aim::Solo | Aim::Versus) {
                v.items.push(handling(settings));
            }
            v.side = if cursor < LEVELS_PER_WORLD {
                level_side(profile, &campaign::all()[w * LEVELS_PER_WORLD + cursor].level, true, v.accent)
            } else {
                vec![big("MARATHON", 26.0, INK), line("EVERY LEVEL OF THIS WORLD, ONE AFTER ANOTHER, ON ONE CLOCK. ALWAYS STANDARD HANDLING"), gap(), pair("YOUR BEST", if profile.marathons[*w] > 0 { clock(profile.marathons[*w]) } else { "-".into() }).color(GOLD)]
            };
        }
        Page::Endless(aim) => {
            let room = *aim == Aim::Room;
            v.title = "ENDLESS".into();
            v.sub = if room { "THE SAME COURSE FOR EVERYONE. WHOEVER GETS FARTHEST WINS" } else { "MADE UP AS YOU GO. NOBODY HAS ROLLED IT BEFORE" }.into();
            let plan = crate::endless::Plan::new(settings);
            v.items = vec![i("GO", Act::Run(false)).color(GOOD), i("JUST FOR FUN", Act::Fun).value("NO DARK, NO LIMIT").color(GOLD)];
            if room {
                v.items = vec![i("ROLL THIS TOGETHER", Act::Together(false)).color(GOOD), i("JUST FOR FUN", Act::Together(true)).value("NO DARK, FALL ALL YOU LIKE").color(GOLD)];
            }
            v.items.extend(SETTINGS.iter().enumerate().filter(|s| s.1.tab == options::ENDLESS && (!room || s.1.id != "run_seed")).map(|(n, s)| i(s.title, Act::Set(n)).turns(s.shown(settings)).along(s.along(settings))));
            if !room {
                v.items.push(handling(settings));
            }
            let best = profile.far(&plan.key(crate::race::handling_of(settings)));
            v.side = vec![pair("YOUR BEST THIS WAY", if best > 0 { format!("{best} M") } else { "-".into() }).size(20.0).color(GOLD), line("EVERY MIX OF STYLE, DIFFICULTY, FALLS, CHASE AND RULES HAS ITS OWN").size(13.0).color(DIM.lerp(INK, 0.4)), gap()];
            if let Some(Act::Set(n)) = v.items.get(cursor).map(|i| i.act.clone()) {
                v.side.extend([big(SETTINGS[n].title, 22.0, accent.lerp(INK, 0.4)), line(SETTINGS[n].about)]);
            }
            let mut top: Vec<_> = profile.runs.iter().collect();
            top.sort_by_key(|r| std::cmp::Reverse(*r.1));
            if !top.is_empty() {
                v.side.extend([gap(), line("YOUR LONGEST").size(13.0).color(DIM.lerp(INK, 0.3))]);
            }
            for (key, metres) in top.into_iter().take(4) {
                let n: Vec<usize> = key.split('-').filter_map(|w| w.parse().ok()).collect();
                let name = |list: &[&str], at: usize| n.get(at).and_then(|n| list.get(*n)).map_or(String::new(), ToString::to_string);
                v.side.push(pair(format!("{}, {}", name(&crate::endless::STYLES, 0), name(&crate::endless::GRADES, 1)), format!("{metres} M")));
            }
        }
        Page::Bonus(aim) | Page::Parks(aim) => {
            let parks = matches!(page, Page::Parks(_));
            let maps = if parks { campaign::PARKS..campaign::BONUS.len() } else { 0..campaign::PARKS };
            v.title = if parks { "PLAYGROUNDS" } else { "BONUS MAPS" }.into();
            v.sub = if parks { "WIDE OPEN. FIND YOUR OWN WAY ROUND" } else { "STRANGE RULES, JUST FOR FUN. EARN THEM ALL" }.into();
            v.accent = if parks { GOOD } else { GOLD };
            v.shape = Shape::Cards(2);
            v.items = campaign::bonus().iter().zip(campaign::BONUS).enumerate().skip(maps.start).take(maps.len()).map(|(n, (entry, (_, need)))| {
                let open = need.met(profile) || std::env::var_os("SLIPSTONE_UNLOCK").is_some() || matches!(aim, Aim::Versus | Aim::Room | Aim::Build);
                let best = profile.record(&save::key(&entry.level, true)).best;
                let item = i(&entry.level.name, if open { Act::Extra(*aim, n) } else { Act::Nothing }).lock(!open);
                let item = item.value(if !open { "LOCKED".into() } else if best > 0 { clock(best) } else { "NEW".into() });
                if let Some(m) = profile.medal_of(&entry.level) { item.color(medal_color(m)) } else { item.color(look(entry.level.world).ui) }
            }).collect();
            if matches!(aim, Aim::Solo | Aim::Versus) {
                v.items.push(handling(settings));
            }
            if let Some((entry, (_, need))) = campaign::bonus().iter().zip(campaign::BONUS).take(maps.end).nth(maps.start + cursor) {
                v.side = level_side(profile, &entry.level, true, look(entry.level.world).ui);
                if !need.met(profile) {
                    let (have, want) = need.progress(profile);
                    v.side.extend([gap(), line(need.text()).color(GOLD), bar(have as f32 / want.max(1) as f32, GOLD), pair("", format!("{have} / {want}"))]);
                }
            }
        }
        Page::Results => {
            results(&mut v, desk, racers);
            if !matches!(run.source, Source::Marathon { .. }) {
                v.foot.push((menu.other(), "AGAIN".into()));
            }
        }
        Page::Pause => {
            v.title = if club.on() { "MENU" } else { "PAUSED" }.into();
            v.sub = run.level.name.clone();
            v.items = vec![i("CARRY ON", Act::Back)];
            if run.source == Source::Online {
                v.items.push(i("CHAT", Act::Go(Page::Quick)));
                if !club.done() {
                    v.items.push(i("SIT THIS ONE OUT", Act::SitOut));
                }
                if club.hosting {
                    v.items.push(i("END THIS RACE NOW", Act::EndRace));
                }
            } else {
                v.items.push(i("START OVER", Act::Again));
            }
            v.items.extend([i("HOW TO PLAY", Act::Go(Page::HowTo(false))), i("SETTINGS", Act::Go(Page::Settings(0)))]);
            v.items.push(if run.source == Source::Online { i(match (pages.sure == Some(Act::LeaveRoom), club.hosting && club.room.members.len() > 1) { (true, true) => "REALLY? IT CLOSES THE ROOM FOR ALL", (true, false) => "REALLY LEAVE", _ => "LEAVE THE ROOM" }, Act::LeaveRoom) } else { i("LEAVE", Act::Leave) });
            // (A room is left first, so nobody closes one for the others by accident.)
            if oz_shell::launched() && run.source != Source::Online {
                v.items.push(i(oz_shell::quit_label(), Act::Quit));
            }
            v.side = level_side(profile, &run.level, run.official(), accent);
        }
        Page::Garage(seat, trails) => {
            v.title = if *trails { "TRAILS" } else { "MARBLES" }.into();
            v.sub = format!("FOR PLAYER {}", seat + 1);
            v.tabs = vec![("MARBLES".into(), !trails), ("TRAILS".into(), *trails)];
            v.clear = true;
            v.low = true;
            v.foot.push((menu.tabs(), "MARBLES / TRAILS".into()));
            v.foot.push((menu.extra(), "NEXT PLAYER".into()));
            let need = if *trails {
                v.shape = Shape::Cards(2);
                v.items = TRAILS.iter().enumerate().map(|(n, t)| {
                    let open = t.need.met(profile);
                    i(t.name, if open { Act::Trail(n) } else { Act::Nothing }).value(if open { if settings.trails[*seat] as usize == n { "ON" } else { "YOURS" } } else { "LOCKED" }).lock(!open).mark(settings.trails[*seat] as usize == n)
                }).collect();
                TRAILS.get(cursor).map(|t| (t.name, t.need))
            } else {
                v.shape = Shape::Swatches(7);
                v.items = DESIGNS.iter().enumerate().map(|(n, d)| {
                    let open = d.need.met(profile);
                    i(d.name, if open { Act::Wear(n) } else { Act::Nothing }).lock(!open).color(d.color).mark(settings.marbles[*seat] as usize == n)
                }).collect();
                DESIGNS.get(cursor).map(|d| (d.name, d.need))
            };
            if let Some((name, need)) = need {
                let (have, want) = need.progress(profile);
                v.side = vec![big(name, 32.0, INK), line(need.text()).color(if need.met(profile) { GOOD } else { GOLD })];
                if !need.met(profile) {
                    v.side.extend([bar(have as f32 / want.max(1) as f32, accent), pair("", format!("{have} / {want}"))]);
                }
                if !*trails {
                    // What it is like to roll.
                    let nature = crate::natures::nature(cursor.min(DESIGNS.len() - 1) as u8);
                    v.side.extend([gap(), big(nature.role, 20.0, accent.lerp(INK, 0.4)), line(nature.about)]);
                    if let Some((power, wait)) = nature.own {
                        v.side.push(pair(format!("OWN POWER: {}", power.title()), format!("EVERY {wait:.0} SEC")).color(GOLD));
                    }
                    for two in nature.traits().chunks(2) {
                        v.side.push(pair(two[0].clone(), two.get(1).cloned().unwrap_or_default()).size(14.0).color(DESIGNS[cursor.min(DESIGNS.len() - 1)].color.lerp(INK, 0.5)));
                    }
                    if settings.handling() != Handling::Powers {
                        v.side.push(line("COUNTS WHEN HANDLING IS SET TO MARBLE POWERS").size(13.0).color(GOLD));
                    }
                }
            }
        }
        Page::Settings(tab) => {
            v.title = "SETTINGS".into();
            v.tabs = options::TABS.iter().enumerate().map(|(n, t)| (t.to_string(), n == *tab)).collect();
            v.foot = vec![("< >".into(), "CHANGE".into()), (menu.tabs(), "OTHER SETTINGS".into()), (menu.back(), "BACK".into())];
            if *tab == 0 {
                v.items.push(i("YOUR NAME", Act::Go(Page::Type(Field::Name))).value(settings.name.clone()));
            }
            if *tab == 5 {
                v.items.push(i("CHANGE BUTTONS", Act::Go(Page::Binds(true))));
            }
            if *tab == 6 {
                v.items.push(i("CHANGE KEYS", Act::Go(Page::Binds(false))));
            }
            v.items.extend(SETTINGS.iter().enumerate().filter(|s| s.1.tab == *tab).map(|(n, s)| i(s.title, Act::Set(n)).turns(s.shown(settings)).along(s.along(settings))));
            v.items.push(i("PUT THESE BACK AS THEY CAME", Act::ResetTab(*tab)));
            v.side = match v.items.get(cursor).map(|i| &i.act) {
                Some(Act::Set(n)) => {
                    let s = &SETTINGS[*n];
                    let mut side = vec![big(s.title, 24.0, INK), line(s.about), gap(), big(s.shown(settings), 34.0, accent.lerp(INK, 0.3))];
                    side.extend(s.along(settings).map(|k| bar(k, accent)));
                    side
                }
                _ => vec![line("CHANGES COUNT AT ONCE AND ARE KEPT")],
            };
        }
        Page::Binds(pad) => {
            v.title = "BUTTONS".into();
            v.tabs = vec![("KEYBOARD AND MOUSE".into(), !pad), ("CONTROLLER".into(), *pad)];
            v.foot.push((menu.tabs(), "KEYBOARD / CONTROLLER".into()));
            v.items = Do::ALL.iter().filter(|a| !pad || settings.controls.pad(**a).is_some()).map(|a| {
                let shown = if pages.capture == Some(*a) {
                    "PRESS...".into()
                } else if *pad {
                    settings.controls.pad(*a).map_or(String::new(), |b| menu.family.label(b).into())
                } else {
                    (0..2).filter_map(|n| settings.controls.key(*a, n)).map(Bind::name).collect::<Vec<_>>().join("  OR  ")
                };
                i(a.title(), Act::Bind(*a)).value(shown)
            }).collect();
            v.items.push(i("PUT THEM ALL BACK", Act::ResetBinds));
            v.side = vec![line("CHOOSE ONE, THEN PRESS WHAT SHOULD DO IT."), line("IF SOMETHING ELSE USED THAT BUTTON, THE TWO SWAP.").color(DIM.lerp(INK, 0.4))];
            if pages.capture.is_some() {
                v.side.push(big("NOW PRESS IT", 28.0, GOLD));
            }
        }
        Page::HowTo(for_editor) => {
            v.title = if *for_editor { "BUILDING" } else { "HOW TO PLAY" }.into();
            v.tabs = vec![("ROLLING".into(), !for_editor), ("BUILDING".into(), *for_editor)];
            v.sub = if *for_editor { "PLACE A START, A ROAD AND A GOAL. THEN FINISH IT YOURSELF TO SET ITS TIME" } else { "REACH THE GOAL. TAKE EVERY GEM ON THE WAY. BE QUICK" }.into();
            v.caps = lessons(menu, settings, *for_editor);
            v.foot = vec![(menu.accept(), if pages.stack.len() == 1 { "GO" } else { "GOT IT" }.into()), (menu.tabs(), "ROLLING / BUILDING".into())];
        }
        Page::Workshop(aim) => {
            v.title = if *aim == Aim::Solo { "LEVEL EDITOR" } else { "YOUR OWN LEVELS" }.into();
            if *aim == Aim::Solo {
                v.items = vec![
                    i("START A NEW LEVEL", Act::New),
                    i("SURPRISE ME", Act::Surprise).value("MADE UP ON THE SPOT"),
                    i("TAKE A CAMPAIGN LEVEL APART", Act::Go(Page::Worlds(Aim::Copy))),
                    i("PASTE A SHARE CODE", Act::Paste),
                    i("HOW BUILDING WORKS", Act::Go(Page::HowTo(true))),
                ];
            }
            let own = save::own_levels();
            for (file, level) in &own {
                let act = if *aim == Aim::Solo { Act::Go(Page::Mine(file.clone())) } else { Act::Own(*aim, file.clone()) };
                v.items.push(i(&level.name, act).value(format!("{} PARTS", level.pieces.len())).color(look(level.world).ui));
            }
            if own.is_empty() {
                v.side = vec![line("THE LEVELS YOU MAKE SHOW UP HERE"), line("SHARE ONE AS A LINE OF TEXT, OR PLAY IT WITH FRIENDS ONLINE").color(DIM.lerp(INK, 0.4))];
                if *aim != Aim::Solo {
                    v.items.push(i("NONE YET", Act::Back));
                }
            } else if let Some((_, level)) = cursor.checked_sub(v.items.len() - own.len()).and_then(|n| own.get(n)) {
                v.side = level_side(profile, level, false, look(level.world).ui);
                v.side.push(if level.par > 0 { pair("AUTHOR TIME", clock(level.par)) } else { line("NOT FINISHED BY ITS AUTHOR YET").color(GOLD) });
            }
        }
        Page::Mine(file) => {
            let level = save::own_levels().into_iter().find(|l| l.0 == *file).map(|l| l.1).unwrap_or_default();
            v.title = level.name.clone();
            v.items = vec![
                i("EDIT", Act::EditOwn(file.clone())),
                i("PLAY", Act::Own(Aim::Solo, file.clone())),
                i("COPY SHARE CODE", Act::CopyOwn(file.clone())),
                i("MAKE A COPY", Act::Duplicate(file.clone())),
                i(if pages.sure == Some(Act::Delete(file.clone())) { "REALLY DELETE IT" } else { "DELETE" }, Act::Delete(file.clone())),
            ];
            v.side = level_side(profile, &level, false, look(level.world).ui);
        }
        Page::Tools => {
            v.title = "TOOLS".into();
            v.sub = format!("{}  {}", editor.level.name, editor.missing().unwrap_or("READY TO SHARE"));
            let together = club.building;
            let o = |label: &str, order: Order| i(label, Act::Order(order));
            v.items = vec![
                o("TEST DRIVE", Order::Test).value(if menu.device.is_pad() { format!("{} + {}", menu.prompt(settings, Do::Shelf), menu.prompt(settings, Do::Place)) } else { menu.prompt(settings, Do::Test) }),
                o("TEST FROM THE CURSOR", Order::TestHere),
                i("READY-MADE STRETCHES", Act::Go(Page::Stamps)),
                o("COPY OR MOVE AN AREA", Order::SelectArea),
                o("MIRROR WHAT IS IN HAND", Order::Mirror),
                o("REDO", Order::Redo),
                i("WORLD AND RULES", Act::Go(Page::Rules)),
                i("NAME", Act::Go(Page::Type(Field::Title))).value(editor.level.name.clone()),
                o("COPY SHARE CODE", Order::Copy),
                i("BUTTONS", Act::Go(Page::HowTo(true))),
                i("BUTTON GUIDE ON SCREEN", Act::Set(SETTINGS.iter().position(|s| s.id == "edit_guide").unwrap())).turns(SETTINGS.iter().find(|s| s.id == "edit_guide").unwrap().shown(settings)),
                i("FIRST STEPS, FROM THE START", Act::Lesson),
                i("SETTINGS", Act::Go(Page::Settings(4))),
                o("SAVE AND LEAVE", Order::Exit),
            ];
            if together {
                v.sub = format!("{}  WITH {}", editor.level.name, club.room.members.iter().filter(|m| m.building && m.id != club.me).map(|m| m.name.as_str()).collect::<Vec<_>>().join(", "));
                let last = v.items.pop();
                v.items.insert(2, i("RACE IT, EVERYONE", Act::RaceSite).color(GOLD));
                v.items.insert(3, i("CHAT", Act::Go(Page::Quick)));
                v.items.extend(last.map(|_| o("BACK TO THE ROOM", Order::Exit)));
            }
        }
        Page::Rules => {
            v.title = "WORLD AND RULES".into();
            let laws = editor.level.laws;
            v.items = vec![i("LOOKS LIKE", Act::World).turns(WORLDS[editor.level.world as usize % 5].name)];
            v.items.extend(Laws::NAMES.iter().enumerate().map(|(n, (name, ..))| i(name, Act::Law(n)).turns(format!("{}%", laws.get(n)))));
            v.items.push(i("HINT AT THE START", Act::Go(Page::Type(Field::Hint))).value(editor.level.hint.chars().take(18).collect::<String>()));
            v.side = vec![line("LOW GRAVITY AND A BIG JUMP MAKE A MOON. NO JUMP AND ICE MAKE A PUZZLE.")];
            v.foot = vec![("< >".into(), "CHANGE".into()), (menu.back(), "BACK".into())];
        }
        Page::Stamps => {
            v.title = "READY-MADE STRETCHES".into();
            v.items = STAMPS.iter().enumerate().map(|(n, s)| i(s, Act::Order(Order::Stamp(n)))).collect();
            v.side = vec![line("TAKES IT IN HAND. PLACE IT AS OFTEN AS YOU LIKE, THEN CHANGE ITS PARTS ONE BY ONE")];
        }
        Page::Versus => {
            v.title = "TOGETHER ON THIS SCREEN".into();
            v.sub = "FIRST TO THE GOAL TAKES THE ROUND".into();
            let ready = pages.crew.len() > 1;
            v.items = vec![
                i("CHOOSE A MAP AND GO", if ready { Act::Go(Page::Worlds(Aim::Versus)) } else { Act::Nothing }).lock(!ready).value(if ready { "" } else { "TWO PLAYERS NEEDED" }),
                i("ROUNDS TO WIN", Act::Rounds).turns(run.rounds.to_string()),
                i("MARBLES", Act::Go(Page::Garage(0, false))),
            ];
            v.side = vec![big("WHO PLAYS?", 26.0, INK), line("CONTROLLER: PRESS ITS BOTTOM BUTTON"), line("WASD: PRESS SPACE"), line("ARROWS: PRESS ENTER"), gap()];
            for seat in 0..MAX_SEATS {
                let design = &DESIGNS[settings.worn()[seat] as usize % DESIGNS.len()];
                v.side.push(match pages.crew.get(seat) {
                    Some(hold) => pair(format!("PLAYER {}", seat + 1), match hold { Hold::LeftKeys => "WASD", Hold::RightKeys => "ARROWS", _ => "CONTROLLER" }).color(design.color.lerp(INK, 0.3)),
                    None => pair(format!("PLAYER {}", seat + 1), "-").color(DIM),
                });
            }
        }
        Page::Online => {
            v.title = "PLAY ONLINE".into();
            v.sub = "STRAIGHT FROM COMPUTER TO COMPUTER. NO SERVER, NO ACCOUNT, NO COST".into();
            if club.trying() {
                v.items = vec![i("GIVE UP", Act::LeaveRoom)];
                if club.tries > 0 {
                    v.title = "GETTING BACK IN".into();
                    v.sub = "THE LINE WENT DEAD. YOUR POINTS ARE KEPT".into();
                }
                if club.reply.is_some() {
                    v.items.push(i("COPY REPLY FOR THE HOST", Act::CopyReply));
                }
                v.side = vec![big(match club.progress { Progress::LookingUp => "LOOKING THE ROOM UP", Progress::Connecting => "GETTING THROUGH", _ => "ALMOST THERE" }, 26.0, GOLD), line("THIS CAN TAKE HALF A MINUTE THE FIRST TIME")];
                if club.reply.is_some() {
                    v.side.push(line("NOT THROUGH AFTER TEN SECONDS? SEND THE HOST YOUR REPLY. THEY PICK \"PASTE A REPLY\" IN THE ROOM").color(DIM.lerp(INK, 0.5)));
                }
            } else {
                v.items = vec![
                    i("OPEN A ROOM", Act::Host),
                ];
                if !settings.last_room.is_empty() {
                    v.items.push(i("BACK TO THE LAST ROOM", Act::Rejoin).value(if settings.last_room.len() > 21 { "INVITE".into() } else { oz_net::rendezvous::pretty_code(&settings.last_room) }));
                }
                v.items.extend([
                    i("JOIN WITH A CODE", Act::Go(Page::Type(Field::Code))),
                    i("PASTE A CODE OR INVITE", Act::PasteJoin),
                    i("LOOK AGAIN ON THIS NETWORK", Act::Around),
                    i("YOUR NAME", Act::Go(Page::Type(Field::Name))).value(settings.name.clone()),
                ]);
                v.items.extend(club.near.iter().enumerate().map(|(n, f)| i(&f.name, Act::Found(n)).value(format!("{}  {} IN", f.mode, f.players)).color(GOOD)));
                v.side = vec![line("OPEN A ROOM AND TELL FRIENDS ITS CODE. EVERYONE STAYS IN THE ROOM FROM RACE TO RACE."), gap(), line("YOUR ROOM KEEPS ITS CODE, SO FRIENDS CAN COME BACK ANOTHER DAY."), gap(), line("ROOMS ON YOUR OWN NETWORK SHOW UP BY THEMSELVES.").color(DIM.lerp(INK, 0.4))];
                if let Some(why) = &club.trouble {
                    v.side.extend([gap(), line(why.clone()).color(BAD)]);
                }
            }
        }
        Page::Room => {
            let room = &club.room;
            let me = club.mine();
            v.title = room.level.clone();
            v.accent = look(room.world).ui;
            v.sub = room.number_text();
            let ready = me.is_some_and(|m| m.ready);
            let alone = room.members.len() < 2;
            let away = room.part != Part::Gathering;
            v.items = vec![i(if ready { "READY! WAITING FOR THE OTHERS" } else { "READY" }, Act::Ready).color(if ready { GOOD } else { DIM })];
            if club.may_pick() {
                v.items.push(i("CHANGE MAP", Act::Go(Page::Worlds(Aim::Room))));
            }
            if club.hosting && !away {
                v.items.push(i(if alone { "PRACTISE WHILE YOU WAIT" } else { "START NOW" }, Act::Go4));
            }
            let builders: Vec<&str> = room.members.iter().filter(|m| m.building).map(|m| m.name.as_str()).collect();
            v.items.push(i("BUILD A LEVEL TOGETHER", Act::Go(Page::Site)).value(if builders.is_empty() { String::new() } else { format!("{} IN THERE", builders.len()) }).color(Vec3::new(1.0, 0.82, 0.35)));
            v.items.extend([i("CHAT", Act::Go(Page::Quick)).value(if menu.device.is_pad() { String::new() } else { menu.prompt(settings, Do::Talk) }), i("MARBLES", Act::Go(Page::Garage(0, false))), i("INVITE FRIENDS", Act::Go(Page::Invite))]);
            if club.hosting {
                v.items.push(i("RULES AND PLAYERS", Act::Go(Page::House)));
                if away {
                    v.items.push(i("END THIS RACE NOW", Act::EndRace));
                }
            }
            v.items.extend([i("SETTINGS", Act::Go(Page::Settings(0))), i(if pages.sure == Some(Act::LeaveRoom) { if club.hosting && !alone { "REALLY? IT CLOSES THE ROOM FOR ALL" } else { "REALLY LEAVE" } } else { "LEAVE THE ROOM" }, Act::LeaveRoom)]);
            if !room.code.is_empty() {
                v.side = vec![line("ROOM CODE").size(13.0).color(DIM.lerp(INK, 0.4)), big(oz_net::rendezvous::pretty_code(&room.code), 36.0, v.accent.lerp(INK, 0.4))];
            }
            // What everyone is waiting for.
            let idle = room.members.iter().filter(|m| !m.building).count();
            let lazy: Vec<&str> = room.members.iter().filter(|m| !m.ready && !m.building).map(|m| if m.id == club.me { "YOU" } else { m.name.as_str() }).collect();
            v.side.push(match room.starts {
                _ if away => line("A RACE IS ON. YOU ARE IN THE NEXT ONE").color(GOLD),
                Some(left) => big(format!("STARTS IN {:.0}", left.ceil()), 24.0, GOLD),
                None if alone => line("NOBODY ELSE HERE YET. SEND FRIENDS THE CODE").color(GOLD),
                None if idle < 2 => line("THE OTHERS ARE BUILDING. GO AND HELP, OR ASK THEM TO RACE").color(GOLD),
                None if lazy.len() <= 3 => line(format!("WAITING FOR {}", lazy.join(", "))).color(GOLD),
                None => line("STARTS WHEN EVERYONE IS READY").color(GOLD),
            });
            let mut rules = Vec::new();
            if room.cup > 0 {
                rules.push(match &room.champion { Some(name) => format!("{name} WON THE CUP"), None => format!("CUP: RACE {} OF {}", room.raced + 1, room.cup) });
            }
            if room.powers {
                rules.push("MARBLE POWERS".into());
            }
            if !rules.is_empty() {
                v.side.push(line(rules.join("    ")).size(15.0).color(v.accent.lerp(INK, 0.4)));
            }
            v.side.push(gap());
            v.side.push(pair("PLAYER", "POINTS   WINS   PING").size(12.0).color(DIM.lerp(INK, 0.4)));
            for m in &room.members {
                let state = if m.racing && away { if m.time.is_some() { "HOME" } else { "RACING" } } else if m.building { "BUILDING" } else if m.ready { "READY" } else { "" };
                let ping = if m.id == 0 { "HOST".into() } else if m.ping > 160 { format!("{} MS SLOW", m.ping) } else { format!("{} MS", m.ping) };
                let me = if m.id == club.me { "> " } else { "" };
                v.side.push(pair(format!("{me}{}  {state}", m.name), format!("{}   {}   {ping}", m.points, m.wins)).color(if m.ready { GOOD } else { DESIGNS[m.design as usize % DESIGNS.len()].color.lerp(INK, 0.35) }));
            }
            v.side.push(gap());
            v.side.extend(room.talk.iter().map(|t| line(t.clone()).size(14.0).color(DIM.lerp(INK, 0.6))));
            v.foot.pop();
        }
        Page::Site => {
            let room = &club.room;
            v.title = "BUILD TOGETHER".into();
            v.sub = "ONE LEVEL, EVERYONE AT WORK ON IT AT ONCE".into();
            v.accent = look(room.world).ui;
            if let Some((_, name)) = &room.site {
                let names: Vec<&str> = room.members.iter().filter(|m| m.building).map(|m| m.name.as_str()).collect();
                v.items.push(i(if names.is_empty() { "GO ON WITH" } else { "JOIN IN" }, Act::Build).value(name.clone()).color(GOOD));
                if club.may_pick() {
                    v.items.push(i("RACE IT, EVERYONE", Act::RaceSite).color(GOLD));
                }
                v.side.push(line(if names.is_empty() { "NOBODY IS IN THERE NOW".into() } else { format!("IN THERE: {}", names.join(", ")) }).color(GOLD));
                v.side.push(gap());
            }
            let free = club.site_free();
            let go = |act: Act| if free { act } else { Act::Nothing };
            v.items.push(i("START A NEW LEVEL", go(Act::NewSite)).lock(!free));
            v.items.push(i("START FROM ONE OF YOUR OWN", go(Act::Go(Page::Workshop(Aim::Build)))).lock(!free));
            v.items.push(i("START FROM ANY MAP", go(Act::Go(Page::Worlds(Aim::Build)))).lock(!free));
            v.side.extend([line("EVERYONE SEES WHAT THE OTHERS DO AS THEY DO IT. UNDO TAKES BACK ONLY WHAT YOU DID"), line("WHEN YOU LEAVE, YOU KEEP A COPY AMONG YOUR OWN LEVELS")]);
            if !free {
                v.side.push(line(if club.room.members.iter().any(|m| m.building) { "ANOTHER ONE CAN BE STARTED WHEN NOBODY IS BUILDING" } else { "THE HOST CHOOSES HERE" }).color(DIM.lerp(INK, 0.5)));
            }
        }
        Page::Invite => {
            v.title = "INVITE FRIENDS".into();
            v.accent = look(club.room.world).ui;
            v.items = vec![i("COPY CODE", Act::CopyRoom)];
            v.side = vec![big(oz_net::rendezvous::pretty_code(&club.room.code), 40.0, v.accent.lerp(INK, 0.4)), gap(), line("1.  SEND YOUR FRIENDS THIS CODE"), line("2.  THEY OPEN PLAY ONLINE AND PICK JOIN WITH A CODE"), line("3.  THAT IS ALL. IT CAN TAKE HALF A MINUTE THE FIRST TIME")];
            if club.hosting {
                if club.invite.is_some() {
                    v.items.extend([i("COPY DIRECT INVITE", Act::CopyInvite), i("PASTE A REPLY", Act::PasteReply)]);
                    v.side.extend([gap(), line("CODE DOES NOT WORK FOR SOMEONE? COPY THE DIRECT INVITE AND SEND THEM THAT. THEY PICK PASTE A CODE OR INVITE. STILL STUCK? THEY SEND YOU A REPLY TO PASTE HERE").size(14.0).color(DIM.lerp(INK, 0.5))]);
                }
                v.items.push(i(if pages.sure == Some(Act::NewCode) { "REALLY? THE OLD CODE STOPS WORKING" } else { "GET A NEW CODE" }, Act::NewCode));
                v.side.push(line("THE CODE STAYS THE SAME EVERY TIME YOU OPEN A ROOM").size(14.0).color(DIM.lerp(INK, 0.5)));
            }
        }
        Page::House => {
            let room = &club.room;
            v.title = "RULES AND PLAYERS".into();
            v.accent = look(room.world).ui;
            v.items = vec![
                i("AFTER EACH RACE", Act::After).turns(room.after.title()),
                i("CUP", Act::Cup).turns(if room.cup == 0 { "OFF".into() } else { format!("{} RACES", room.cup) }),
                i("WHO PICKS THE MAP", Act::Open).turns(if room.open { "ANYONE" } else { "ONLY YOU" }),
                i("ENDLESS RUNS LAST", Act::Limit).turns(if room.limit == 0 { "UNTIL ALL ARE OUT".into() } else { format!("{} MINUTES", room.limit) }),
                i("MARBLE POWERS", Act::Powers).turns(if room.powers { "ON" } else { "OFF" }),
            ];
            v.items.extend(room.members.iter().filter(|m| m.id != 0).map(|m| i(&if pages.sure == Some(Act::Kick(m.id)) { format!("REALLY TAKE {} OUT", m.name) } else { format!("TAKE {} OUT", m.name) }, Act::Kick(m.id)).color(DESIGNS[m.design as usize % DESIGNS.len()].color)));
            v.side = vec![line(match v.items.get(cursor).map(|i| &i.act) {
                Some(Act::After) => "CHOOSE AGAIN GOES BACK TO THE ROOM. THE OTHERS GO STRAIGHT ON TO ANOTHER RACE",
                Some(Act::Cup) => "THE MOST POINTS AFTER THIS MANY RACES WINS. CHANGING IT STARTS THE POINTS AGAIN. FIRST GETS 10, THEN 7, 5, 4, 3, 2, 1, 1",
                Some(Act::Limit) => "THEN IT IS OVER, AND WHOEVER GOT FARTHEST HAS WON",
                Some(Act::Open) => "WHO MAY CHOOSE WHAT IS RACED NEXT",
                Some(Act::Powers) => "ON: EVERY MARBLE ROLLS ITS OWN WAY. OFF: ALL ALIKE",
                _ => "THEY CANNOT COME BACK UNTIL YOU OPEN THE ROOM AGAIN",
            })];
        }
        Page::Quick => {
            v.title = "SAY SOMETHING".into();
            v.shape = Shape::Cards(3);
            v.items = vec![i("TYPE IT", Act::Go(Page::Type(Field::Chat)))];
            v.items.extend(PHRASES.iter().enumerate().map(|(n, p)| i(p, Act::Say(n))));
        }
        Page::Standings => {
            let room = &club.room;
            v.clear = true;
            let over = room.part != Part::Racing;
            v.title = if over { "RESULT" } else { "WAITING FOR THE OTHERS" }.into();
            v.sub = room.level.clone();
            if club.may_pick() {
                v.items.push(i("PICK THE NEXT MAP", Act::Go(Page::Worlds(Aim::Room))));
            }
            v.items.push(i("CHAT", Act::Go(Page::Quick)));
            if club.hosting {
                v.items.push(if over { i("RACE AGAIN NOW", Act::Go4) } else { i("END THIS RACE NOW", Act::EndRace) });
            }
            v.items.push(i(if pages.sure == Some(Act::LeaveRoom) { "REALLY LEAVE" } else { "LEAVE THE ROOM" }, Act::LeaveRoom));
            if let Some(name) = room.champion.as_ref().filter(|_| over) {
                v.title = format!("{name} WINS THE CUP");
            }
            let first = room.members.iter().filter_map(|m| m.time.filter(|t| *t > 0)).min().unwrap_or(0);
            for (place, n) in room.standings().into_iter().enumerate() {
                let m = &room.members[n];
                let time = match m.time { _ if room.endless.is_some() => format!("{}{} M", if m.time.is_none() && !over { "ROLLING   " } else { "" }, m.far), None => "STILL ROLLING".into(), Some(0) => "OUT".into(), Some(ms) if ms > first => format!("+{:.2}   {}", (ms - first) as f32 / 1000.0, clock(ms)), Some(ms) => clock(ms) };
                v.side.push(pair(format!("{}.  {}", place + 1, m.name), time).size(20.0).color(if place == 0 && (m.time.is_some_and(|t| t > 0) || room.endless.is_some()) { GOLD } else { DESIGNS[m.design as usize % DESIGNS.len()].color.lerp(INK, 0.4) }));
            }
            v.side.push(gap());
            let mut order: Vec<_> = room.members.iter().collect();
            order.sort_by_key(|m| std::cmp::Reverse(m.points));
            if over {
                let left = (room.result() - room.time).max(0.0).ceil();
                let next = match room.after { After::Room => "BACK TO THE ROOM", _ if room.champion.is_some() => "BACK TO THE ROOM", After::AnyMap => "ANOTHER MAP", After::NextLevel => "NEXT LEVEL", After::SameAgain => "AGAIN" };
                v.side.extend([line(format!("{next} IN {left:.0}")).color(GOLD), gap()]);
            } else if let Some(left) = room.last {
                v.side.extend([line(format!("{:.0} SECONDS LEFT", left.ceil())).color(GOLD), gap()]);
            }
            v.side.push(line(if room.cup > 0 { format!("CUP AFTER {} OF {} RACES", room.raced, room.cup) } else { "POINTS SO FAR".into() }).size(13.0).color(DIM.lerp(INK, 0.4)));
            v.side.extend(order.iter().map(|m| pair(m.name.clone(), m.points.to_string()).size(15.0)));
            v.side.push(gap());
            v.side.extend(room.talk.iter().rev().take(3).rev().map(|t| line(t.clone()).size(14.0).color(DIM.lerp(INK, 0.5))));
        }
        Page::Type(field) => {
            v.title = match field { Field::Name => "YOUR NAME", Field::Code => "ROOM CODE", Field::Share => "SHARE CODE", Field::Chat => "SAY SOMETHING", Field::Title => "NAME OF THE LEVEL", Field::Hint => "HINT AT THE START" }.into();
            v.shape = Shape::Keys(10);
            v.sub = format!("{}_", pages.typed);
            v.big_sub = true;
            v.items = "1234567890QWERTYUIOPASDFGHJKL-ZXCVBNM!?.".chars().map(|c| i(&c.to_string(), Act::Key(c))).collect();
            v.items.extend([i("SPACE", Act::Key(' ')), i("DEL", Act::Erase), i("DONE", Act::Done)]);
            if !menu.device.is_pad() {
                // (Enter is for being done; the keys on the screen are for the mouse.)
                v.foot.remove(0);
            }
            v.foot.extend([(menu.extra(), "DELETE".into()), (if menu.device.is_pad() { menu.other() } else { "ENTER".into() }, "DONE".into())]);
        }
    }
    if let Some((note, _)) = &pages.note {
        v.foot.push((String::new(), note.clone()));
    }
    v
}

fn results(v: &mut View<Act>, desk: &Desk, racers: &[(String, Vec3, Option<u32>, Option<usize>)]) {
    let Desk { pages, profile, run, .. } = desk;
    let i = |label: &str, act: Act| Item::new(label, act);
    v.clear = true;
    v.sub = run.level.name.clone();
    if run.source == Source::Versus {
        let best = run.scores.iter().max().copied().unwrap_or(0);
        let over = best >= run.rounds;
        let mut order: Vec<_> = racers.iter().collect();
        order.sort_by_key(|r| r.2.unwrap_or(u32::MAX));
        v.title = match order.first() {
            Some(r) if over => format!("{} WINS THE MATCH", racers.iter().find(|r| r.3.is_some_and(|s| run.scores[s] == best)).map_or(r.0.as_str(), |r| r.0.as_str())),
            Some(r) => format!("{} WINS THE ROUND", r.0),
            None => "ROUND OVER".into(),
        };
        v.items = vec![i(if over { "NEW MATCH" } else { "NEXT ROUND" }, Act::Again), i("ANOTHER MAP", Act::Go(Page::Worlds(Aim::Versus))), i("LEAVE", Act::Leave)];
        for r in order {
            v.side.push(pair(r.0.clone(), r.2.map_or("OUT".into(), clock)).size(20.0).color(r.1.lerp(INK, 0.35)));
        }
        v.side.extend([gap(), line(format!("FIRST TO {}", run.rounds)).size(13.0).color(DIM.lerp(INK, 0.4))]);
        v.side.extend(racers.iter().filter_map(|r| Some(pair(r.0.clone(), format!("{} WON", run.scores[r.3?])))));
        return;
    }
    if let Source::Endless(plan) = run.source {
        let Some(o) = &desk.trek.over else {
            v.title = "RUN OVER".into();
            v.items = vec![i("AGAIN", Act::Again), i("LEAVE", Act::Leave)];
            return;
        };
        v.title = if o.best { "NEW BEST" } else if o.caught { "THE DARK HAS YOU" } else { "RUN OVER" }.into();
        v.items = vec![i("ANOTHER COURSE", Act::Run(false)), i("THE SAME ONE AGAIN", Act::Run(true)), i("CHANGE THE RUN", Act::Go(Page::Endless(Aim::Solo))), i("LEAVE", Act::Leave)];
        let name = |list: &[&str], n: u8| list.get(n as usize).map_or(String::new(), ToString::to_string);
        v.side = vec![
            big(format!("{:.0} M", o.metres), 60.0, if o.best { GOLD } else { INK }),
            pair("YOUR BEST THIS WAY", format!("{} M", profile.far(&plan.key(run.handling)))).size(20.0),
            pair("STRETCHES", o.stretches.to_string()),
            pair("TIME", clock(racers.first().and_then(|r| r.2).unwrap_or(0))),
            gap(),
            pair("STYLE", name(&crate::endless::STYLES, plan.style)),
            pair("DIFFICULTY", name(&crate::endless::GRADES, plan.grade)),
        ];
        return;
    }
    let Some(o) = &run.outcome else {
        v.title = "FINISHED".into();
        v.items = vec![i("AGAIN", Act::Again), i("LEAVE", Act::Leave)];
        return;
    };
    if let Source::Marathon { world, sum, .. } = run.source {
        v.title = "MARATHON FINISHED".into();
        v.items = vec![i("AGAIN", Act::Marathon(world)), i("LEAVE", Act::Leave)];
        v.side = vec![big(clock(sum + o.ms), 44.0, GOLD), pair("YOUR BEST", clock(profile.marathons[world]))];
    } else {
        v.title = o.medal.map_or("FINISHED".into(), |m| format!("{} MEDAL", m.title()));
        if let Some(m) = o.medal {
            v.accent = medal_color(m);
        }
        if let Source::Campaign(n) = run.source {
            let next = n + 1;
            if next < campaign::all().len() && profile.level_open(next) {
                v.items.push(i("NEXT LEVEL", Act::Next).value(campaign::all()[next].level.name.clone()));
            }
        }
        v.items.extend([i("AGAIN", Act::Again), i("LEAVE", Act::Leave)]);
        v.side = vec![big(clock(o.ms), 44.0, if o.best { GOLD } else { INK })];
        if o.best && o.before > 0 {
            v.side.push(line(format!("NEW BEST, {} FASTER", clock(o.before - o.ms))).color(GOOD));
        } else if o.best {
            v.side.push(line("YOUR FIRST TIME HERE").color(GOOD));
        } else if o.before > 0 {
            v.side.push(line(format!("{} BEHIND YOUR BEST", clock(o.ms.saturating_sub(o.before)))).color(DIM.lerp(INK, 0.5)));
        }
        if run.handling != Handling::Standard {
            v.side.push(line(if run.handling == Handling::Powers { "WITH MARBLE POWERS. PLATINUM NEEDS STANDARD HANDLING" } else { "WITH YOUR OWN HANDLING. MEDALS NEED THE STANDARD" }).size(13.0).color(DIM.lerp(INK, 0.4)));
        }
        if let Some(next) = Medal::ALL.into_iter().find(|m| m.time(run.level.par) < o.ms && Medal::with(m.time(run.level.par), run.level.par, run.handling) == Some(*m)) {
            v.side.push(pair(format!("{} AT {}", next.title(), clock(next.time(run.level.par))), format!("-{}", clock(o.ms - next.time(run.level.par)))).color(medal_color(next)));
        }
        if o.relic {
            v.side.push(line("RELIC FOUND").color(GOLD));
        }
        // Where the time went, checkpoint by checkpoint.
        let was = &run.record.splits;
        let mine = profile.record(&run.key).splits;
        if o.best && !was.is_empty() && was.len() == mine.len() {
            v.side.push(gap());
            for (n, (a, b)) in mine.iter().zip(was).enumerate() {
                let d = *a as i64 - *b as i64;
                v.side.push(pair(format!("CHECKPOINT {}   {}", n + 1, clock(*a)), format!("{}{:.2}", if d < 0 { "-" } else { "+" }, d.unsigned_abs() as f32 / 1000.0)).size(14.0).color(if d <= 0 { GOOD } else { BAD }));
            }
        }
    }
    if !pages.news.is_empty() {
        v.side.extend([gap(), line("UNLOCKED").size(13.0).color(DIM.lerp(INK, 0.4))]);
        v.side.extend(pages.news.iter().map(|n| big(n.clone(), 22.0, GOLD)));
    }
}

// ---- What pages do -------------------------------------------------------------------------

/// Looked away, or the controller went flat: the race waits. (Not online, where others are rolling.)
fn lost(mut desk: Desk, mut looks: MessageReader<bevy::window::WindowFocused>, mut pads: MessageReader<bevy::input::gamepad::GamepadConnectionEvent>, racers: Query<&Racer>, script: Option<Res<crate::shots::Script>>) {
    let away = looks.read().filter(|f| !f.focused).count() > 0;
    let device = desk.menu.device;
    let gone = pads.read().filter(|p| p.disconnected() && (racers.iter().any(|r| r.hold == Hold::Pad(p.gamepad)) || device == oz_input::device::Device::Pad(p.gamepad))).count() > 0;
    if (away || gone) && script.is_none() && *desk.scene == Scene::Race && desk.run.source != Source::Online && matches!(desk.run.phase, Phase::Going | Phase::Count(_)) && !desk.pages.open() {
        desk.pages.pause();
    }
}

/// The chat button, while racing and in the room.
fn talk(mut desk: Desk, inputs: Inputs) {
    let free = match desk.pages.top() {
        None => *desk.scene == Scene::Race && desk.run.source == Source::Online,
        Some(page) => matches!(page, Page::Room | Page::Standings),
    };
    if free && desk.club.inside() && inputs.with(Hold::Anything, |h| {
        // (In a menu the pad's button moves the cursor.)
        let h = if desk.pages.open() { oz_input::actions::Hands { pads: &[], ..h } } else { h };
        desk.settings.controls.just_pressed(Do::Talk, h)
    }) {
        if desk.menu.device.is_pad() {
            desk.pages.push(Page::Quick);
        } else {
            desk.pages.typed.clear();
            desk.pages.push(Page::Type(Field::Chat));
        }
        desk.speaker.play(Fx::Move);
    }
}

/// The page for a race that is over comes up by itself; a marathon rolls on.
fn after_race(mut desk: Desk) {
    let Phase::Done(t) = desk.run.phase else { return };
    if *desk.scene != Scene::Race || desk.pages.open() || matches!(desk.run.source, Source::Test | Source::Online | Source::Demo) {
        return;
    }
    if t < if matches!(desk.run.source, Source::Marathon { .. }) { 1.6 } else { 2.0 } {
        return;
    }
    if let Source::Marathon { world, at, sum } = desk.run.source {
        let ms = desk.run.outcome.as_ref().map_or(0, |o| o.ms);
        if at + 1 < LEVELS_PER_WORLD {
            let source = Source::Marathon { world, at: at + 1, sum: sum + ms };
            desk.launch.write(Launch { source, level: campaign::all()[world * LEVELS_PER_WORLD + at + 1].level.clone(), players: vec![Hold::Anything], from: None, again: false });
            return;
        }
        let best = &mut desk.profile.marathons[world];
        if *best == 0 || sum + ms < *best {
            *best = sum + ms;
        }
    }
    // Anything new to show off?
    let mut news = Vec::new();
    let profile = &mut *desk.profile;
    let marbles = DESIGNS.iter().enumerate().map(|(n, d)| (format!("m{n}"), d.need, format!("{} MARBLE", d.name)));
    let trails = TRAILS.iter().enumerate().map(|(n, t)| (format!("t{n}"), t.need, format!("{} TRAIL", t.name)));
    let maps = campaign::BONUS.iter().zip(campaign::bonus()).enumerate().map(|(n, (b, e))| (format!("b{n}"), b.1, format!("{} MAP", e.level.name)));
    for (id, need, name) in marbles.chain(trails).chain(maps).collect::<Vec<_>>() {
        if need.met(profile) && !profile.seen.contains(&id) {
            profile.seen.push(id);
            if need != crate::marbles::Need::Free {
                news.push(name);
            }
        }
    }
    profile.save();
    if !news.is_empty() {
        desk.speaker.play(Fx::Relic);
    }
    news.truncate(4);
    desk.pages.news = news;
    desk.pages.home(Page::Results);
}

fn open_level(desk: &mut Desk, aim: Aim, level: Level, number: Option<usize>, file: Option<String>) {
    match aim {
        Aim::Room => {
            desk.club.pick(&level, number);
            let room = if desk.club.room.part == Part::Results { Page::Standings } else { Page::Room };
            desk.pages.home(room);
        }
        Aim::Build => {
            // (One of our own stays the same file; of any other we start a copy.)
            let level = if file.is_some() { level } else { Level { name: format!("{} 2", level.name), author: desk.settings.name.clone(), par: 0, ..level } };
            desk.club.open_site(&level, file);
        }
        Aim::Copy => {
            let level = Level { name: format!("{} 2", level.name), author: desk.settings.name.clone(), par: 0, ..level };
            desk.edit.write(Edit { file: save::new_file(), level });
        }
        Aim::Solo | Aim::Versus => {
            let source = match (aim, number, file) {
                (Aim::Versus, ..) => Source::Versus,
                (_, Some(n), _) => Source::Campaign(n),
                (_, _, file) => Source::Own(file.unwrap_or_default()),
            };
            let players = if aim == Aim::Versus { desk.pages.crew.clone() } else { vec![Hold::Anything] };
            desk.launch.write(Launch { source, level, players, from: None, again: false });
            desk.pages.close();
        }
    }
}

fn leave(desk: &mut Desk) {
    let source = desk.run.source.clone();
    *desk.scene = Scene::Menu;
    desk.run.source = Source::Demo;
    desk.pages.home(Page::Title);
    match source {
        Source::Campaign(n) => {
            desk.pages.push(Page::Worlds(Aim::Solo));
            desk.pages.stack.last_mut().unwrap().1 = n / LEVELS_PER_WORLD;
            desk.pages.push(Page::Levels(Aim::Solo, n / LEVELS_PER_WORLD));
            desk.pages.stack.last_mut().unwrap().1 = n % LEVELS_PER_WORLD;
        }
        Source::Bonus(n) => {
            desk.pages.push(Page::Worlds(Aim::Solo));
            let parks = n >= campaign::PARKS;
            desk.pages.stack.last_mut().unwrap().1 = WORLDS.len() + !parks as usize;
            desk.pages.push(if parks { Page::Parks(Aim::Solo) } else { Page::Bonus(Aim::Solo) });
            desk.pages.stack.last_mut().unwrap().1 = n % campaign::PARKS;
        }
        Source::Own(file) => {
            desk.pages.push(Page::Workshop(Aim::Solo));
            desk.pages.push(Page::Mine(file));
        }
        Source::Versus => desk.pages.push(Page::Versus),
        Source::Endless(_) => desk.pages.push(Page::Endless(Aim::Solo)),
        _ => {}
    }
}

/// Everything an item can do. `by`: left or right was pressed on it rather than accept.
fn obey(desk: &mut Desk, act: Act, by: i32) {
    let own = |file: &str| save::own_levels().into_iter().find(|l| l.0 == file).map(|l| l.1);
    let turn = if by == 0 { 1 } else { by };
    if by != 0 && !matches!(act, Act::Set(_) | Act::World | Act::Law(_) | Act::Rounds | Act::Cup | Act::After | Act::Open | Act::Powers | Act::Limit) {
        return;
    }
    if !matches!(act, Act::Nothing) {
        desk.speaker.play(if by != 0 { Fx::Knob } else { Fx::Accept });
    }
    if matches!(act, Act::Quit | Act::Host | Act::Found(_) | Act::PasteJoin | Act::Rejoin) && crate::shots::MASHING.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    // Things that ask twice.
    let twice = matches!(act, Act::Delete(_) | Act::Kick(_) | Act::NewCode) || act == Act::LeaveRoom && desk.club.inside();
    if twice && desk.pages.sure.as_ref() != Some(&act) {
        desk.pages.sure = Some(act);
        return;
    }
    desk.pages.sure = None;
    match act {
        Act::Nothing => desk.speaker.play(Fx::Deny),
        Act::Go(page) => {
            if let Page::Type(field) = &page {
                desk.pages.typed = match field {
                    Field::Name => desk.settings.name.clone(),
                    Field::Title => desk.editor.level.name.clone(),
                    Field::Hint => desk.editor.level.hint.clone(),
                    _ => String::new(),
                };
            }
            if page == Page::Online {
                if desk.club.on() && !desk.club.trying() {
                    desk.pages.home(Page::Room);
                    return;
                }
                desk.club.look_around();
            }
            if page == Page::Versus {
                desk.pages.crew.clear();
            }
            desk.pages.push(page);
        }
        Act::Back => {
            desk.pages.stack.pop();
        }
        Act::Quit => {
            desk.club.leave();
            desk.exit.write(oz_shell::Leave::Home);
        }
        Act::Continue => {
            let n = next_level(&desk.profile);
            let first = desk.profile.records.is_empty();
            open_level(desk, Aim::Solo, campaign::all()[n].level.clone(), Some(n), None);
            if first {
                desk.pages.home(Page::HowTo(false));
            }
        }
        Act::Extra(Aim::Solo, n) => {
            desk.launch.write(Launch { source: Source::Bonus(n), level: campaign::bonus()[n].level.clone(), players: vec![Hold::Anything], from: None, again: false });
            desk.pages.close();
        }
        Act::Extra(aim, n) => open_level(desk, aim, campaign::bonus()[n].level.clone(), None, None),
        Act::Powers => {
            let powers = !desk.club.room.powers;
            desk.club.set_powers(powers);
        }
        Act::Level(aim, n) => open_level(desk, aim, campaign::all()[n].level.clone(), Some(n), None),
        Act::Own(aim, file) => {
            if let Some(level) = own(&file) {
                if aim == Aim::Build || level.has(Kind::Start) && level.has(Kind::Goal) {
                    open_level(desk, aim, level, None, Some(file));
                } else {
                    desk.pages.say("IT NEEDS A START AND A GOAL FIRST");
                }
            }
        }
        Act::Marathon(world) => {
            desk.launch.write(Launch { source: Source::Marathon { world, at: 0, sum: 0 }, level: campaign::all()[world * LEVELS_PER_WORLD].level.clone(), players: vec![Hold::Anything], from: None, again: false });
            desk.pages.close();
        }
        Act::Again if matches!(desk.run.source, Source::Endless(_)) => obey(desk, Act::Run(true), 0),
        Act::Again => {
            let versus = desk.run.source == Source::Versus;
            let over = desk.run.scores.iter().any(|s| *s >= desk.run.rounds);
            let players = if versus && desk.pages.crew.len() > 1 { desk.pages.crew.clone() } else { vec![Hold::Anything; if versus { 2 } else { 1 }] };
            let (source, level) = (desk.run.source.clone(), desk.run.level.clone());
            let from = desk.run.from;
            desk.launch.write(Launch { source, level, players, from, again: versus && !over });
            desk.pages.close();
        }
        Act::Next => {
            if let Source::Campaign(n) = desk.run.source {
                open_level(desk, Aim::Solo, campaign::all()[n + 1].level.clone(), Some(n + 1), None);
            }
        }
        Act::Fun => {
            (desk.settings.run_chase, desk.settings.run_falls) = (0, crate::endless::FALLS.len() as u8 - 1);
            obey(desk, Act::Run(false), 0)
        }
        Act::Together(fun) => {
            if fun {
                (desk.settings.run_chase, desk.settings.run_falls) = (0, crate::endless::FALLS.len() as u8 - 1);
            }
            desk.settings.save();
            desk.club.pick_endless(crate::endless::Plan::new(&desk.settings));
            let room = if desk.club.room.part == Part::Results { Page::Standings } else { Page::Room };
            desk.pages.home(room);
        }
        Act::Limit => {
            let at = LIMITS.iter().position(|c| *c == desk.club.room.limit).unwrap_or(0) as i32;
            desk.club.set_limit(LIMITS[(at + turn).rem_euclid(LIMITS.len() as i32) as usize]);
        }
        Act::Build => desk.club.build(),
        Act::NewSite => {
            let level = Level { author: desk.settings.name.clone(), name: format!("LEVEL {}", save::own_levels().len() + 1), ..default() };
            desk.club.open_site(&level, None);
        }
        Act::RaceSite => {
            let level = &desk.editor.level;
            if desk.club.building && !(level.has(Kind::Start) && level.has(Kind::Goal)) {
                desk.pages.say("IT NEEDS A START AND A GOAL FIRST");
            } else {
                desk.club.tell(crate::online::Up::RaceSite);
            }
        }
        Act::Run(same) => {
            let plan = match &desk.run.source {
                Source::Endless(plan) if same => Some(*plan),
                _ => None,
            };
            let order = crate::endless::launch(&desk.settings, plan);
            desk.launch.write(order);
            desk.pages.close();
        }
        Act::Leave => leave(desk),
        Act::Set(n) => {
            SETTINGS[n].step(&mut desk.settings, turn);
            desk.settings.save();
        }
        Act::ResetTab(tab) => {
            SETTINGS.iter().filter(|s| s.tab == tab).for_each(|s| s.reset(&mut desk.settings));
            desk.settings.save();
            desk.pages.say("BACK TO NORMAL");
        }
        Act::Wear(n) | Act::Trail(n) => {
            let Some(Page::Garage(seat, _)) = desk.pages.top().cloned() else { return };
            if matches!(act, Act::Wear(_)) { desk.settings.marbles[seat] = n as u8 } else { desk.settings.trails[seat] = n as u8 }
            desk.settings.save();
            if seat == 0 {
                let (design, trail) = (desk.settings.marbles[0], desk.settings.trails[0]);
                desk.club.look(design, trail);
            }
        }
        Act::Bind(action) => desk.pages.capture = Some(action),
        Act::Lesson => {
            desk.profile.seen.retain(|s| !s.starts_with("ed-"));
            desk.settings.show_tips = true;
            desk.pages.close();
        }
        Act::ResetBinds => {
            desk.settings.controls = default();
            desk.settings.save();
            desk.pages.say("BACK TO NORMAL");
        }
        Act::New => {
            let level = Level { author: desk.settings.name.clone(), name: format!("LEVEL {}", save::own_levels().len() + 1), ..default() };
            desk.edit.write(Edit { file: save::new_file(), level });
        }
        Act::Surprise => {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
            let level = campaign::surprise(seed);
            let file = save::new_file();
            save::save_level(&file, &level);
            open_level(desk, Aim::Solo, level, None, Some(file));
        }
        Act::Paste => match clipboard::paste().as_deref().and_then(Level::from_share) {
            Some(level) => {
                let file = save::new_file();
                save::save_level(&file, &level);
                desk.pages.push(Page::Mine(file));
            }
            None => desk.pages.say("NO SHARE CODE ON THE CLIPBOARD"),
        },
        Act::EditOwn(file) => {
            if let Some(level) = own(&file) {
                desk.edit.write(Edit { file, level });
            }
        }
        Act::CopyOwn(file) => {
            let done = own(&file).is_some_and(|l| clipboard::copy(&l.to_share()));
            desk.pages.say(if done { "COPIED. PASTE IT TO A FRIEND" } else { "NO CLIPBOARD HERE" });
        }
        Act::Duplicate(file) => {
            if let Some(level) = own(&file) {
                save::save_level(&save::new_file(), &Level { name: format!("{} 2", level.name), ..level });
                desk.pages.stack.pop();
                desk.pages.say("COPIED");
            }
        }
        Act::Delete(file) => {
            save::delete_level(&file);
            desk.pages.stack.pop();
            desk.pages.say("DELETED");
        }
        Act::Order(order) => {
            desk.editor.orders.push(order);
            if order == Order::Redo {
                desk.pages.close();
            }
        }
        Act::World => {
            desk.editor.mark();
            desk.editor.level.world = (desk.editor.level.world as i32 + turn).rem_euclid(5) as u8;
        }
        Act::Law(n) => {
            desk.editor.mark();
            let (_, lo, hi) = Laws::NAMES[n];
            let v = (desk.editor.level.laws.get(n) + turn as i16 * 10).clamp(lo, hi);
            desk.editor.level.laws.set(n, v);
        }
        Act::Key(c) => {
            let most = match desk.pages.top() { Some(Page::Type(Field::Name)) => 12, Some(Page::Type(Field::Hint | Field::Chat)) => 60, Some(Page::Type(Field::Title)) => 24, _ => 400 };
            if desk.pages.typed.chars().count() < most {
                desk.pages.typed.push(c);
            }
        }
        Act::Erase => {
            desk.pages.typed.pop();
        }
        Act::Done => {
            let Some(Page::Type(field)) = desk.pages.top().cloned() else { return };
            let text = desk.pages.typed.trim().to_string();
            desk.pages.stack.pop();
            desk.pages.fresh = true;
            match field {
                _ if text.is_empty() => {}
                Field::Name => {
                    desk.settings.name = text;
                    desk.settings.save();
                }
                Field::Code if crate::shots::MASHING.load(std::sync::atomic::Ordering::Relaxed) => {}
                Field::Code => desk.club.join(&text),
                Field::Title => desk.editor.level.name = text,
                Field::Hint => desk.editor.level.hint = text,
                Field::Share => {}
                Field::Chat => {
                    desk.club.chat(&text);
                    if desk.pages.top() == Some(&Page::Quick) {
                        desk.pages.stack.pop();
                    }
                }
            }
        }
        Act::Start => {}
        Act::Rounds => desk.run.rounds = (desk.run.rounds as i32 + turn).clamp(1, 9) as u32,
        Act::Host => {
            desk.club.host(&desk.settings);
            if desk.club.hosting {
                desk.pages.home(Page::Room);
            }
        }
        Act::Around => desk.club.look_around(),
        Act::Found(n) => {
            if let Some(found) = desk.club.near.get(n) {
                let address = found.address.to_string();
                desk.club.join(&address);
            }
        }
        Act::PasteJoin => match clipboard::paste() {
            Some(text) => desk.club.join(&text),
            None => desk.pages.say("THE CLIPBOARD IS EMPTY"),
        },
        Act::CopyReply => {
            let done = desk.club.reply.as_deref().is_some_and(clipboard::copy);
            desk.pages.say(if done { "COPIED. SEND IT TO THE HOST" } else { "NO CLIPBOARD HERE" });
        }
        Act::Ready => desk.club.ready(),
        Act::Say(n) => {
            desk.club.say(n);
            desk.pages.stack.pop();
        }
        Act::Cup => {
            let at = CUPS.iter().position(|c| *c == desk.club.room.cup).unwrap_or(0) as i32;
            desk.club.set_cup(CUPS[(at + turn).rem_euclid(CUPS.len() as i32) as usize]);
        }
        Act::AnyMap => {
            desk.club.pick_any();
            let room = if desk.club.room.part == Part::Results { Page::Standings } else { Page::Room };
            desk.pages.home(room);
        }
        Act::NewCode => {
            desk.settings.room_code.clear();
            if desk.club.room.members.len() < 2 {
                desk.club.host(&desk.settings);
                desk.pages.home(Page::Room);
                desk.pages.push(Page::Invite);
            } else {
                // (Nobody is thrown out for it.)
                desk.settings.save();
                desk.pages.say("THE NEXT ROOM YOU OPEN HAS A NEW CODE");
            }
        }
        Act::Rejoin => {
            let target = desk.settings.last_room.clone();
            desk.club.join(&target);
        }
        Act::Kick(id) => desk.club.remove(id),
        Act::EndRace => {
            desk.club.end();
            if desk.pages.top() == Some(&Page::Pause) {
                desk.pages.close();
            }
        }
        Act::After => {
            let next = [After::Room, After::NextLevel, After::SameAgain, After::AnyMap][(desk.club.room.after as i32 + turn).rem_euclid(4) as usize];
            desk.club.set_after(next);
        }
        Act::Open => {
            let open = !desk.club.room.open;
            desk.club.set_open(open);
        }
        Act::Go4 => desk.club.start(),
        Act::CopyRoom => {
            let done = !desk.club.room.code.is_empty() && clipboard::copy(&oz_net::rendezvous::pretty_code(&desk.club.room.code));
            desk.pages.say(if done { "CODE COPIED" } else { "NO CLIPBOARD HERE" });
        }
        Act::CopyInvite => {
            let done = desk.club.invite.as_deref().is_some_and(clipboard::copy);
            desk.pages.say(if done { "INVITE COPIED. IT WORKS WITHOUT LOOKING ANYTHING UP" } else { "NO CLIPBOARD HERE" });
        }
        Act::PasteReply => {
            let done = clipboard::paste().is_some_and(|t| desk.club.accept_reply(&t));
            desk.pages.say(if done { "LETTING THEM IN" } else { "NO REPLY ON THE CLIPBOARD" });
        }
        Act::LeaveRoom => {
            desk.club.leave();
            leave(desk);
            desk.pages.push(Page::Online);
            desk.club.look_around();
        }
        Act::SitOut => {
            desk.club.sit_out();
            desk.pages.home(Page::Standings);
        }
    }
}

type Row = (String, Vec3, Option<u32>, Option<usize>);

fn rows(racers: &Query<&Racer>) -> Vec<Row> {
    racers.iter().map(|r| (r.name.clone(), r.color(), r.run.finished, r.seat)).collect()
}

fn act(mut desk: Desk, inputs: Inputs, mut typed: MessageReader<KeyboardInput>, choices: Query<(&Interaction, &Choice), Changed<Interaction>>, presses: Query<(&Interaction, &Press, Option<&bevy::ui::RelativeCursorPosition>)>, racers: Query<&Racer>, time: Res<Time<Real>>) {
    let words: Vec<KeyboardInput> = typed.read().filter(|k| k.state == ButtonState::Pressed).cloned().collect();
    if let Some((_, left)) = &mut desk.pages.note {
        *left -= time.delta_secs();
        if *left <= 0.0 {
            desk.pages.note = None;
        }
    }
    if std::mem::take(&mut desk.pages.fresh) {
        return;
    }
    let Some((page, cursor)) = desk.pages.stack.last().cloned() else { return };
    let mut nav = desk.menu.nav;
    if desk.pages.still {
        desk.pages.still = desk.menu.pushing;
        (nav.up, nav.down, nav.left, nav.right) = (false, false, false, false);
    }

    // ---- Waiting for a button to bind.
    if let Some(action) = desk.pages.capture {
        let pad = page == Page::Binds(true);
        if inputs.keys.just_pressed(KeyCode::Escape) {
            desk.pages.capture = None;
        } else if pad {
            let hit = inputs.pads.iter().find_map(|(_, p, _)| p.get_just_pressed().next().copied());
            if let Some(button) = hit {
                desk.settings.controls.set_pad(action, button);
                desk.pages.capture = None;
            }
        } else {
            let key = inputs.keys.get_just_pressed().find(|k| KEYS.iter().any(|(known, _)| known == *k)).map(|k| Bind::Key(*k));
            let hit = key.or_else(|| inputs.mouse.get_just_pressed().next().map(|b| Bind::Mouse(*b)));
            if let Some(bind) = hit {
                desk.settings.controls.set_key(action, 0, bind);
                desk.pages.capture = None;
            }
        }
        if desk.pages.capture.is_none() {
            desk.settings.save();
            desk.speaker.play(Fx::Took);
        }
        return;
    }

    // ---- Typing on a real keyboard.
    if let Page::Type(_) = page {
        let mut hit = false;
        for k in &words {
            match &k.logical_key {
                Key::Character(c) if !inputs.keys.any_pressed([KeyCode::ControlLeft, KeyCode::SuperLeft]) => {
                    for c in c.chars().filter(|c| c.is_ascii_graphic()) {
                        obey(&mut desk, Act::Key(c.to_ascii_uppercase()), 0);
                    }
                    hit = true;
                }
                Key::Space => {
                    obey(&mut desk, Act::Key(' '), 0);
                    hit = true;
                }
                Key::Backspace => {
                    obey(&mut desk, Act::Erase, 0);
                    hit = true;
                }
                Key::Enter => {
                    obey(&mut desk, Act::Done, 0);
                    return;
                }
                _ => {}
            }
        }
        if inputs.keys.pressed(KeyCode::ControlLeft) && inputs.keys.just_pressed(KeyCode::KeyV)
            && let Some(text) = clipboard::paste()
        {
            desk.pages.typed = text.trim().chars().take(400).collect();
            return;
        }
        let letters = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD];
        if hit || inputs.keys.any_pressed(letters) {
            return;
        }
        if desk.menu.extra {
            obey(&mut desk, Act::Erase, 0);
            return;
        }
        if desk.menu.other {
            obey(&mut desk, Act::Done, 0);
            return;
        }
    }

    // ---- Players joining.
    if page == Page::Versus
        && let Some(hold) = desk.menu.from
        && !desk.pages.crew.contains(&hold)
        && desk.pages.crew.len() < MAX_SEATS
    {
        desk.pages.crew.push(hold);
        desk.speaker.play(Fx::Took);
        return;
    }

    let shown = view(&page, cursor, &desk, &rows(&racers));
    let count = shown.items.len();
    let mut at = cursor;
    if at == usize::MAX {
        // The garage opens on the marble you wear.
        at = shown.items.iter().position(|i| i.marked).unwrap_or(0);
    }
    at = at.min(count.saturating_sub(1));

    // ---- The mouse.
    let mut click = false;
    let mut by = 0;
    let mut tab = None;
    let (mut extra, mut other) = (desk.menu.extra, desk.menu.other);
    let pointed = inputs.motion.delta != Vec2::ZERO;
    for (state, Choice(n)) in &choices {
        match state {
            Interaction::Hovered if pointed => (at, desk.pages.scroll.1) = (*n, true),
            Interaction::Pressed => {
                at = *n;
                // (A slider's row is for pointing at; its bar and arrows change it.)
                click = shown.items.get(at).is_none_or(|i| i.along.is_none());
                desk.pages.scroll.1 = true;
            }
            _ => {}
        }
    }
    let fresh = inputs.mouse.just_pressed(MouseButton::Left);
    let mut hit = click;
    for (state, press, _) in presses.iter().filter(|p| *p.0 != Interaction::None) {
        let down = fresh && *state == Interaction::Pressed;
        hit |= down;
        match *press {
            Press::Step(n, _) | Press::Slide(n) if down || pointed && desk.pages.held.is_none() => (at, desk.pages.scroll.1) = (n, true),
            _ => {}
        }
        if !down {
            continue;
        }
        match *press {
            Press::Step(_, way) => by = way,
            Press::Slide(n) => desk.pages.held = Some(n),
            Press::Tab(n) => tab = Some(n),
            Press::Turn(way) => (nav.tab_prev, nav.tab_next) = (way < 0, way > 0),
            Press::More(way) => desk.pages.scroll = ((desk.pages.scroll.0 as i32 + way * 5).max(0) as usize, true),
            Press::Foot(n) => {
                let button = shown.foot.get(n).map_or("", |f| f.0.as_str());
                let menu = &desk.menu;
                if button == menu.back() {
                    nav.back = true;
                } else if button == menu.accept() {
                    nav.accept = true;
                } else if button == menu.tabs() {
                    nav.tab_next = true;
                } else if button == menu.extra() {
                    extra = true;
                } else if button == menu.other() {
                    other = true;
                }
            }
        }
    }
    // The other button goes back, wherever it is pressed.
    if inputs.mouse.any_just_pressed([MouseButton::Right, MouseButton::Back]) {
        nav.back = true;
    }
    if let Some(n) = desk.pages.held {
        if let (Some(Act::Set(set)), true) = (shown.items.get(n).map(|i| i.act.clone()), inputs.mouse.pressed(MouseButton::Left)) {
            at = n;
            let k = presses.iter().find(|p| *p.1 == Press::Slide(n)).and_then(|p| p.2?.normalized).map(|k| k + 0.5);
            if let Some(k) = k {
                let was = SETTINGS[set].shown(&desk.settings);
                SETTINGS[set].slide_to(&mut desk.settings, k.x);
                if was != SETTINGS[set].shown(&desk.settings) {
                    desk.speaker.play(Fx::Move);
                }
            }
        } else {
            desk.pages.held = None;
            desk.settings.save();
        }
    }
    // The wheel moves a long list, and through a short one.
    let wheel = inputs.scroll.delta.y;
    if wheel != 0.0 && count > 0 {
        let step = -wheel.signum() as i32;
        if matches!(shown.shape, Shape::List) && count > ui::SHOWN {
            let to = (desk.pages.scroll.0 as i32 + step).clamp(0, (count - ui::SHOWN) as i32) as usize;
            desk.pages.scroll = (to, true);
            at = at.clamp(to, to + ui::SHOWN - 1);
        } else {
            at = (at as i32 + step).clamp(0, count as i32 - 1) as usize;
        }
    }

    // ---- Buttons.
    let turns = shown.items.get(at).is_some_and(|i| i.turns);
    let (x, y) = (nav.right as i32 - nav.left as i32, nav.down as i32 - nav.up as i32);
    if (x, y) != (0, 0) {
        desk.pages.scroll.1 = false;
        if x != 0 && turns {
            by = x;
        } else if x != 0 && !shown.tabs.is_empty() && matches!(shown.shape, Shape::List) {
            // Nothing here to change: left and right go through the pages.
            (nav.tab_prev, nav.tab_next) = (x < 0, x > 0);
        } else {
            let to = ui::walk(shown.shape, count, at, x, y);
            if to != at {
                desk.speaker.play(Fx::Move);
            }
            at = to;
        }
    }
    if at != cursor {
        if let Some(top) = desk.pages.stack.last_mut() {
            top.1 = at;
        }
        if cursor != usize::MAX {
            desk.pages.sure = None;
        }
    }
    let shown_tab = shown.tabs.iter().position(|t| t.1).unwrap_or(0) as i32;
    if nav.tab_prev || nav.tab_next || tab.is_some_and(|t| t as i32 != shown_tab) {
        let step = tab.map_or(if nav.tab_next { 1 } else { -1 }, |t| t as i32 - shown_tab);
        let to = match page.clone() {
            Page::Settings(tab) => Some(Page::Settings((tab as i32 + step).rem_euclid(options::TABS.len() as i32) as usize)),
            Page::Garage(seat, trails) => Some(Page::Garage(seat, !trails)),
            Page::Binds(pad) => Some(Page::Binds(!pad)),
            Page::HowTo(editor) => Some(Page::HowTo(!editor)),
            Page::Levels(aim, w) => {
                let to = (w as i32 + step).rem_euclid(5) as usize;
                let open = desk.profile.world_open(to) || matches!(aim, Aim::Versus | Aim::Room | Aim::Build);
                if !open {
                    desk.pages.say(format!("{} OPENS WITH {} MEDAL POINTS", WORLDS[to].name, WORLDS[to].medals));
                }
                open.then_some(Page::Levels(aim, to))
            }
            _ => None,
        };
        if let Some(to) = to {
            desk.pages.swap(to);
            desk.speaker.play(Fx::Move);
            return;
        }
    }
    // The button that starts over in a race does here too.
    if page == Page::Results && other && !matches!(desk.run.source, Source::Marathon { .. }) {
        obey(&mut desk, Act::Again, 0);
        return;
    }
    if extra && let Page::Garage(seat, trails) = page {
        desk.pages.swap(Page::Garage((seat + 1) % MAX_SEATS, trails));
        desk.speaker.play(Fx::Move);
        return;
    }
    if matches!(page, Page::HowTo(_)) && (nav.accept || fresh && !hit) {
        nav.back = true;
    }
    if nav.back || desk.menu.start && page == Page::Pause {
        let base = desk.pages.stack.len() == 1;
        desk.speaker.play(Fx::Back);
        desk.pages.sure = None;
        match page {
            // Nowhere further back from here.
            Page::Title | Page::Room | Page::Standings => {
                if let Some(top) = desk.pages.stack.last_mut() {
                    top.1 = count.saturating_sub(1);
                }
            }
            Page::Results if base => leave(&mut desk),
            _ => {
                if page == Page::Online && desk.club.trying() {
                    desk.club.leave();
                }
                desk.pages.stack.pop();
            }
        }
        return;
    }
    if let Some(item) = shown.items.get(at) {
        let item = item.act.clone();
        if by != 0 {
            obey(&mut desk, item, by);
        } else if nav.accept || click {
            obey(&mut desk, item, 0);
        }
    }
}

/// A level rolls by behind the menus: the one being looked at, if there is one.
fn demo(mut desk: Desk, time: Res<Time<Real>>, mut since: Local<f32>, mut last: Local<Option<usize>>, racers: Query<&Racer>) {
    if *desk.scene != Scene::Menu {
        *since = 0.0;
        *last = None;
        return;
    }
    *since += time.delta_secs();
    let wanted = match desk.pages.stack.last() {
        Some((Page::Levels(_, w), n)) => Some(w * LEVELS_PER_WORLD + n.min(&(LEVELS_PER_WORLD - 1))),
        Some((Page::Worlds(_), w)) if *w < WORLDS.len() => Some(w * LEVELS_PER_WORLD + 1),
        Some((Page::Room, _)) => desk.club.room.number.map(usize::from),
        _ => None,
    };
    // (Not what is left of the race just played.)
    let running = desk.run.source == Source::Demo && racers.iter().any(|r| r.pilot.is_some());
    let go = if !running {
        Some(wanted.unwrap_or_else(|| next_level(&desk.profile)))
    } else if let Some(n) = wanted {
        // (Not for every level the cursor only passes over.)
        if *last == Some(n) { *since = 0.0; }
        (*last != Some(n) && *since > 0.9).then_some(n)
    } else {
        let open: Vec<usize> = (0..campaign::all().len()).filter(|i| desk.profile.world_open(i / LEVELS_PER_WORLD)).collect();
        (*since > 50.0).then(|| open[(last.unwrap_or(0) * 7 + 3) % open.len()])
    };
    if let Some(n) = go {
        *since = 0.0;
        *last = Some(n);
        desk.launch.write(Launch { source: Source::Demo, level: campaign::all()[n].level.clone(), players: vec![Hold::Anything], from: None, again: false });
    }
}

#[derive(Component)]
struct OnShow(u8);

/// The marble being chosen, large.
fn stand(
    mut commands: Commands,
    mut pages: ResMut<Pages>,
    scene: Res<Scene>,
    stage: Res<Stage>,
    mut wardrobe: ResMut<Wardrobe>,
    mut kit: ResMut<Kit>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    shown: Query<(Entity, &OnShow)>,
) {
    let want = match pages.stack.last() {
        Some((Page::Garage(_, false), n)) if *scene == Scene::Menu => Some((*n).min(DESIGNS.len() - 1) as u8),
        _ => None,
    };
    let spot = want.map(|_| stage.course.level.start().0 + Vec3::new(0.0, 46.0, 0.0));
    if pages.spot != spot {
        pages.spot = spot;
    }
    let mut there = false;
    for (e, had) in &shown {
        if Some(had.0) == want { there = true } else { commands.entity(e).despawn() }
    }
    if let (Some(design), Some(spot), false) = (want, spot, there) {
        let mut tailor = Tailor { commands: &mut commands, wardrobe: &mut wardrobe, kit: &mut kit, materials: &mut materials, images: &mut images };
        // (Whirling goes round the parent, so the marble hangs from something that stands still.)
        let stand = tailor.commands.spawn((OnShow(design), Transform::from_translation(spot), Visibility::default())).id();
        let body = tailor.commands.spawn((Whirl(Vec3::new(0.25, 1.0, 0.0).normalize(), 0.7), Transform::default(), Visibility::default(), ChildOf(stand))).id();
        tailor.dress(body, design as usize, &RenderLayers::from_layers(&[0]));
    }
}

/// Keeps the mouse out of sight and inside the window while it turns a view.
fn hold_mouse(mut windows: Query<(&mut Window, &mut bevy::window::CursorOptions), With<bevy::window::PrimaryWindow>>, scene: Res<Scene>, run: Res<Run>, pages: Res<Pages>, editor: Res<Editor>, script: Option<Res<crate::shots::Script>>, mut from: Local<Option<Vec2>>) {
    use bevy::window::CursorGrabMode as Grab;
    let Ok((mut window, mut cursor)) = windows.single_mut() else { return };
    let want = window.focused && script.is_none() && !pages.open() && match *scene {
        Scene::Race => run.source != Source::Demo,
        Scene::Edit => editor.looking(),
        Scene::Menu => false,
    };
    if want == (cursor.grab_mode != Grab::None) {
        return;
    }
    if want {
        *from = window.cursor_position();
        (cursor.grab_mode, cursor.visible) = (Grab::Locked, false);
    } else {
        (cursor.grab_mode, cursor.visible) = (Grab::None, true);
        // Back to where it was taken, if it could only be kept inside.
        if let Some(at) = from.take().filter(|at| window.focused && window.cursor_position().is_some_and(|now| now.distance(*at) > 2.0)) {
            window.set_cursor_position(Some(at));
        }
    }
}

/// Which song plays, and how loud.
fn song(mut speaker: ResMut<Speaker>, scene: Res<Scene>, run: Res<Run>, editor: Res<Editor>, pages: Res<Pages>, club: Res<Club>, settings: Res<Settings>, windows: Query<&Window>, time: Res<Time<Real>>, mut deal: Local<(usize, usize)>) {
    let turn = |level: &Level| level.name.bytes().fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
    let place = |level: &Level| level.world % 5 + 1;
    let song = match (*scene, &run.source) {
        (Scene::Menu, _) if club.on() => music::of(club.room.world % 5 + 1, club.room.round as usize),
        (Scene::Menu, _) => 0,
        // The levels of a world take turns.
        (Scene::Race, Source::Campaign(n)) => music::of(place(&run.level), n % LEVELS_PER_WORLD),
        (Scene::Race, Source::Marathon { at, .. }) => music::of(place(&run.level), at / 3),
        (Scene::Race, Source::Endless(plan)) => music::of(6, plan.seed as usize),
        (Scene::Race, _) => music::of(place(&run.level), turn(&run.level)),
        (Scene::Edit, _) => music::of(place(&editor.level), 1),
    };
    // Shuffled: another one for every other place, and after a few minutes.
    let song = match settings.song {
        0 => song,
        1 => {
            if deal.1 != song || speaker.since > 240.0 {
                *deal = ((deal.0 + 5 + (time.elapsed_secs() * 60.0) as usize % (music::COUNT - 6)) % music::COUNT, song);
            }
            deal.0
        }
        n => (n as usize - 2).min(music::COUNT - 1),
    };
    speaker.since += time.delta_secs();
    let hush = *scene == Scene::Edit || (*scene == Scene::Race && pages.open());
    let away = settings.quiet_away && windows.iter().all(|w| !w.focused);
    if speaker.song != song {
        speaker.since = 0.0;
    }
    if (speaker.song, speaker.hush, speaker.away) != (song, hush, away) {
        (speaker.song, speaker.hush, speaker.away) = (song, hush, away);
    }
}

fn draw(mut commands: Commands, mut desk: Desk, faces: Res<Faces>, old: Query<Entity, With<Sheet>>, overlay: Query<Entity, With<ui::Overlay>>, racers: Query<&Racer>, mut last: Local<String>, mut place: Local<Option<Page>>, slides: Query<&ui::Slide>) {
    let Some((page, cursor)) = desk.pages.stack.last().cloned() else {
        if !last.is_empty() {
            last.clear();
            *place = None;
            old.iter().for_each(|e| commands.entity(e).despawn());
        }
        return;
    };
    let mut shown = view(&page, cursor, &desk, &rows(&racers));
    shown.turners = desk.menu.turners();
    let cursor = if cursor == usize::MAX { shown.items.iter().position(|i| i.marked).unwrap_or(0) } else { cursor.min(shown.items.len().saturating_sub(1)) };
    let first = ui::first(desk.pages.scroll.0, cursor, shown.items.len(), desk.pages.scroll.1);
    if desk.pages.scroll.0 != first {
        desk.pages.scroll.0 = first;
    }
    let key = format!("{cursor} {first} {shown:?}");
    if *last == key {
        return;
    }
    let Some(camera) = overlay.iter().next() else { return };
    *last = key;
    old.iter().for_each(|e| commands.entity(e).despawn());
    // Moving about on a page keeps it where it is; another page slides in.
    let new = if place.as_ref() == Some(&page) { slides.iter().next().map_or(0.0, |s| s.0) } else { desk.settings.juice.min(1.0) };
    *place = Some(page);
    ui::draw(&mut commands, &faces, &shown, cursor, first, camera, new);
}
