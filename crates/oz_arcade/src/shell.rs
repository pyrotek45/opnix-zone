//! The screens around a game: title, rooms, settings, controls, pause. Each is a [`View`] made
//! anew every frame from what is true, and drawn again only when it came out different.

use crate::{
    clipboard,
    controls::{COMMON, Do, Menu},
    face::Faces,
    game::game,
    options::{self, TABS},
    room::Room,
    save::{Profile, Settings, clean_name},
    speaker::Speaker,
    ui::{self, Choice, DIM, INK, Item, Overlay, Press, Shape, Sheet, View, big, gap, line, pair},
};
use bevy::{
    input::{ButtonState, gamepad::{GamepadConnection, GamepadConnectionEvent}, keyboard::{Key, KeyboardInput}, mouse::AccumulatedMouseScroll},
    prelude::*,
    ui::RelativeCursorPosition,
    window::WindowFocused,
};
use oz_input::{actions::Action, bind::{Bind, KEYS}, pad};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Title,
    /// What will be played, and with whom.
    Setup,
    Online,
    Typing(Field),
    /// By tab; the last two are the keys and the buttons.
    Settings(usize),
    HowTo,
    Pause,
    /// Asks once more before something that cannot be taken back: see [`Shell::sure`].
    Sure,
    /// One of the game's own.
    Game(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Code,
    Chat,
    /// Something the game asked for; it finds what was typed in [`Shell::written`].
    Own(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    None,
    Go(Page),
    Back,
    /// Alone, choosing what to play.
    Alone,
    Open,
    Rejoin,
    Found(usize),
    LookAround,
    Copy,
    Begin,
    Ready,
    Leave,
    Color,
    Restart,
    EndRound,
    Opt(usize),
    Reset(usize),
    Bind(u8, bool),
    Key(char),
    Erase,
    Done,
    Quit,
    /// What the page before asked about: yes.
    Yes,
    /// One of the game's own, handed to [`crate::game::Game::act`].
    Own(u16),
}

const KEYS_TAB: usize = TABS.len();
const PAD_TAB: usize = TABS.len() + 1;

#[derive(Resource)]
pub struct Shell {
    /// A page of the game's own that comes up when this round is over.
    pub results: Option<u8>,
    pages: Vec<Page>,
    cursors: Vec<usize>,
    first: usize,
    loose: bool,
    typed: String,
    /// What was typed for the game: which field, and the words. For it to take.
    pub written: Option<(u8, String)>,
    /// What a field of the game's own is called.
    pub asks: String,
    /// The action waiting for a new key (second slot?) or button.
    waiting: Option<(u8, bool, bool)>,
    note: Option<(String, f32)>,
    /// What is asked once more, more words on it, and what yes does.
    doubt: Option<(String, String, Act)>,
    drawn: Option<(View<Act>, usize, usize)>,
    page_drawn: Option<Page>,
    mouse: Vec2,
    /// How many are in the room, and whether somebody came just now.
    here: usize,
    came: bool,
    round: u32,
    playing: bool,
    joining: bool,
    pub accent: Vec3,
    /// A desk with buttons of its own is open: the pointer stays free, and no page comes up here.
    pub desk: bool,
    /// While playing there is something to click on.
    pub free: bool,
    /// BACK and the letters of the keyboard are the game's own just now; START still pauses.
    pub claims: bool,
}

impl Default for Shell {
    fn default() -> Self {
        Self { results: None, pages: vec![Page::Title], cursors: vec![0], first: 0, loose: false, typed: String::new(), written: None, asks: String::new(), waiting: None, note: None, doubt: None, drawn: None, page_drawn: None, mouse: Vec2::ZERO, here: 0, came: false, round: 0, playing: false, joining: false, accent: game().accent, desk: false, free: false, claims: false }
    }
}

impl Shell {
    /// Something is open: hands are for the menu.
    pub fn busy(&self) -> bool {
        !self.pages.is_empty()
    }
    pub fn covers(&self) -> bool {
        self.busy()
    }
    pub fn page(&self) -> Option<Page> {
        self.pages.last().copied()
    }
    pub fn go(&mut self, page: Page) {
        self.pages.push(page);
        self.cursors.push(0);
        self.first = 0;
    }
    pub fn close(&mut self) {
        self.pages.clear();
        self.cursors.clear();
    }
    /// These, one behind the other.
    pub fn show(&mut self, pages: &[Page]) {
        self.close();
        pages.iter().for_each(|p| self.go(*p));
    }
    pub fn back(&mut self) {
        self.pages.pop();
        self.cursors.pop();
        self.first = 0;
        self.waiting = None;
    }
    pub fn say(&mut self, note: impl Into<String>) {
        // (Long enough to be read, however long it is.)
        const LETTERS_A_SECOND: f32 = 8.0;
        let note = note.into();
        let seconds = (note.chars().count() as f32 / LETTERS_A_SECOND).max(6.0);
        self.note = Some((note, seconds));
    }
    /// Asks before it does something that cannot be taken back: `act` is done after a yes.
    pub fn sure(&mut self, question: impl Into<String>, about: impl Into<String>, act: Act) {
        self.doubt = Some((question.into(), about.into(), act));
        self.go(Page::Sure);
    }
    /// Which thing on the page is under the cursor, so a page can say more about it.
    pub fn cursor(&self) -> usize {
        self.cursors.last().copied().unwrap_or(0)
    }
    /// Which choice of the page is marked: for pages that tell more about it.
    pub fn at(&self) -> usize {
        self.cursor()
    }
    fn put(&mut self, cursor: usize) {
        if let Some(c) = self.cursors.last_mut() {
            *c = cursor;
        }
    }
    /// For scripts: where we are and what is on it.
    pub fn told(&self) -> String {
        let on = self.drawn.as_ref().and_then(|(v, c, _)| v.items.get(*c)).map_or("", |i| &i.label);
        format!("{:?} at {} {on:?}", self.pages, self.cursor())
    }
}

// ---- The screens ----------------------------------------------------------------------------

fn compose(world: &World, page: Page) -> View<Act> {
    let (settings, room, menu, shell) = (world.resource::<Settings>(), world.resource::<Room>(), world.resource::<Menu>(), world.resource::<Shell>());
    let g = game();
    let mut v = View::new("", shell.accent);
    let mut foot = vec![(menu.accept(), "CHOOSE".to_string()), (menu.back(), "BACK".to_string())];
    let it = |s: &str, a: Act| Item::new(s, a);
    match page {
        Page::Title => {
            (v.title, v.sub, v.logo, v.clear) = (g.title.into(), g.tagline.into(), true, true);
            v.items = vec![it("PLAY", Act::Alone), it("PLAY WITH FRIENDS", Act::Go(Page::Online))];
            v.items.extend(g.extras.iter().map(|(s, a)| it(s, *a)));
            v.items.extend([it("HOW TO PLAY", Act::Go(Page::HowTo)), it("SETTINGS", Act::Go(Page::Settings(0))), it(oz_shell::quit_label(), Act::Quit)]);
            foot.pop();
        }
        Page::Online => {
            v.title = "WITH FRIENDS".into();
            v.sub = room.progress().unwrap_or("ONE OPENS A ROOM, THE OTHERS TYPE ITS CODE").into();
            v.items.push(it("YOUR NAME", Act::Go(Page::Typing(Field::Name))).value(settings.shown_name()));
            v.items.push(it("YOUR COLOR", Act::Color).turns(format!("{}", settings.color + 1)).color(g.colors[settings.color as usize % g.colors.len().max(1)]));
            v.items.push(it("OPEN A ROOM", Act::Open));
            v.items.push(it("JOIN WITH A CODE", Act::Go(Page::Typing(Field::Code))));
            if !settings.last_room.is_empty() {
                v.items.push(it("BACK TO THE LAST ROOM", Act::Rejoin).value(settings.last_room.clone()));
            }
            for (i, f) in room.found.iter().enumerate() {
                v.items.push(it(&format!("JOIN {}", f.name), Act::Found(i)).value(format!("{} HERE", f.players)));
            }
            v.items.push(it("LOOK ON THIS NETWORK", Act::LookAround));
            v.side = vec![big("HOW IT WORKS", 22.0, v.accent), line("OPEN A ROOM AND SEND ITS CODE TO YOUR FRIENDS. THEY JOIN FROM ANYWHERE: NOTHING TO SET UP ON THE ROUTER."), gap(), line("IN THE SAME HOUSE, ROOMS SHOW UP HERE BY THEMSELVES WHEN YOU LOOK."), gap(), line(format!("UP TO {} CAN PLAY.", g.most)).color(DIM.lerp(INK, 0.4))];
        }
        Page::Setup => {
            v.title = if room.online() { "THE ROOM" } else { "PLAY" }.into();
            let mine = room.hosting();
            let board = (g.board)(world);
            let teams = !board.is_empty();
            if let Some(code) = room.code() {
                v.sub = format!("CODE  {code}");
                v.big_sub = teams;
                foot.push((menu.extra(), "COPY THE CODE".into()));
            } else if room.online() {
                v.sub = room.port().map_or("GETTING A CODE...".into(), |p| format!("GETTING A CODE... (ON THIS NETWORK: PORT {p})"));
            }
            if mine {
                let late: Vec<&str> = room.seats().iter().filter(|s| s.here && s.id != room.me && !s.ready).map(|s| s.name.as_str()).collect();
                let why = match late[..] { [] => String::new(), [one] => format!("{one} IS NOT READY"), _ => format!("{} ARE NOT READY", late.len()) };
                v.items.push(it(if late.is_empty() { "START" } else { "START ANYWAY" }, Act::Begin).value(why));
            } else {
                v.items.push(it(if room.am_ready() { "READY!" } else { "I AM READY" }, Act::Ready).mark(room.am_ready()).value(if room.playing() { "THEY ARE PLAYING" } else { "" }));
            }
            // (With teams to look at, what only the host may change stands in words beside them.)
            v.items.extend((g.setup)(world).into_iter().filter(|_| mine || !teams).map(|i| if mine { i } else { Item { turns: false, locked: true, act: Act::None, ..i } }));
            v.items.extend((g.own)(world));
            if room.online() {
                if !teams {
                    v.items.push(it("YOUR COLOR", Act::Color).turns(format!("{}", settings.color + 1)).color(room.color(room.me)));
                }
                v.items.push(it("SAY SOMETHING", Act::Go(Page::Typing(Field::Chat))));
                v.items.push(it("LEAVE THE ROOM", Act::Leave));
            }
            v.side = (g.brief)(world);
            if room.online() {
                if !teams {
                v.side.extend([gap(), big(format!("HERE: {} OF {}", room.seats().len(), g.most), 20.0, v.accent)]);
                for s in room.seats() {
                    let state = if !s.here { "LINE BROKEN".into() } else if s.id == 0 { "HOST".into() } else if s.ready { "READY".into() } else { format!("{} MS", s.ping) };
                    v.side.push(pair(s.name.clone(), state).color(room.color(s.id)));
                }
                }
                v.side.push(gap());
                let from = room.talk.len().saturating_sub(5);
                v.side.extend(room.talk[from..].iter().map(|(who, what, _)| line(format!("{who}: {what}")).size(14.0)));
            }
            for (column, cards) in board {
                v.board.push(ui::Column { cards: cards.len(), ..column });
                v.items.extend(cards);
            }
            if teams {
                foot.push((menu.turners().1, "TO THE TEAMS".into()));
            }
        }
        Page::Typing(field) => {
            (v.title, v.big_sub) = (match field { Field::Name => "YOUR NAME", Field::Code => "CODE OR ADDRESS OF THE ROOM", Field::Chat => "SAY SOMETHING", Field::Own(_) => &shell.asks }.into(), true);
            v.sub = format!("{}_", shell.typed);
            v.shape = Shape::Keys(10);
            v.items = "1234567890QWERTYUIOPASDFGHJKL-ZXCVBNM.:!".chars().map(|c| it(&c.to_string(), Act::Key(c))).collect();
            v.items.extend([it("SPACE", Act::Key(' ')), it("ERASE", Act::Erase), it("DONE", Act::Done)]);
            foot = vec![(menu.accept(), if menu.device.is_pad() { "TYPE" } else { "DONE" }.into()), (menu.back(), "BACK".into())];
            if menu.device.is_pad() {
                foot.extend([(menu.extra(), "ERASE".into()), (menu.other(), "DONE".into())]);
            } else if field == Field::Code {
                foot.push(("CTRL V".into(), "PASTE".into()));
            }
        }
        Page::Settings(tab) => {
            v.title = "SETTINGS".into();
            v.tabs = TABS.iter().copied().chain(["KEYS", "BUTTONS"]).enumerate().map(|(i, t)| (t.to_string(), i == tab)).collect();
            v.turners = menu.turners();
            if tab < TABS.len() {
                let mut on = None;
                for (i, o) in options::all().enumerate().filter(|(_, o)| o.tab == tab) {
                    if v.items.len() == shell.cursor() {
                        on = Some(o);
                    }
                    v.items.push(it(o.title, Act::Opt(i)).turns(o.shown(settings)).along(o.along(settings)));
                }
                if let Some(o) = on {
                    v.side = vec![big(o.title, 22.0, v.accent), line(o.about)];
                }
                if v.items.is_empty() {
                    v.items.push(it("NOTHING HERE FOR THIS GAME", Act::None).lock(true));
                }
            } else {
                let on_pad = tab == PAD_TAB;
                for i in 0..COMMON.len() + g.deeds.len() {
                    let action = Do(i as u8);
                    if on_pad && i < 4 {
                        continue;
                    }
                    let waiting = shell.waiting.is_some_and(|(a, ..)| a as usize == i);
                    let value = if waiting {
                        "PRESS SOMETHING...".into()
                    } else if on_pad {
                        settings.controls.pad(action).map_or("-".into(), |b| menu.family.label(b).to_string())
                    } else {
                        let names: Vec<String> = (0..2).filter_map(|s| settings.controls.key(action, s)).map(Bind::name).collect();
                        if names.is_empty() { "-".into() } else { names.join("  OR  ") }
                    };
                    v.items.push(it(action.title(), Act::Bind(i as u8, false)).value(value));
                }
                v.side = vec![big("CONTROLS", 22.0, v.accent), line("CHOOSE ONE, THEN PRESS WHAT IT SHOULD BE. WHATEVER HAD THAT BEFORE GETS THE OLD ONE."), gap(), line(if on_pad { "MOVE AND LOOK WITH THE STICKS." } else { "LOOK WITH THE MOUSE." })];
                if !on_pad {
                    foot.push((menu.extra(), "SECOND KEY".into()));
                }
            }
            foot.push((menu.other(), "RESET THIS TAB".into()));
        }
        Page::HowTo => {
            v.title = "HOW TO PLAY".into();
            v.sub = g.tagline.into();
            let walk = if menu.device.is_pad() { "LEFT STICK".into() } else { [Do::FORWARD, Do::LEFT, Do::BACK, Do::RIGHT].map(|d| menu.prompt(settings, d)).join(" ") };
            if !g.pointer {
                v.caps.push((walk, "MOVE".into(), "".into()));
                v.caps.push((if menu.device.is_pad() { "RIGHT STICK" } else { "MOUSE" }.into(), "LOOK".into(), "".into()));
            }
            v.caps.extend(g.deeds.iter().enumerate().filter(|(_, d)| !d.about.is_empty()).map(|(i, d)| (menu.prompt(settings, Do::first(i as u8)), d.title.to_string(), d.about.to_string())));
            foot.remove(0);
        }
        Page::Pause => {
            v.title = if room.online() { "THE GAME GOES ON" } else { "PAUSED" }.into();
            v.items = vec![it("GO ON", Act::Back), it("HOW TO PLAY", Act::Go(Page::HowTo)), it("SETTINGS", Act::Go(Page::Settings(0)))];
            if let Some(code) = room.code() {
                v.items.push(it("COPY THE CODE FOR FRIENDS", Act::Copy).value(code));
            }
            if room.online() {
                v.items.push(it("SAY SOMETHING", Act::Go(Page::Typing(Field::Chat))));
            }
            if room.hosting() && !g.endless {
                v.items.extend([it("START AGAIN", Act::Restart), it("END THIS ROUND", Act::EndRound)]);
            }
            v.items.push(it(if room.online() { "LEAVE THE ROOM" } else { "TO THE TITLE" }, Act::Leave));
            // (A room is left first, so nobody closes one for the others by accident.)
            if oz_shell::launched() && !room.online() {
                v.items.push(it(oz_shell::quit_label(), Act::Quit));
            }
            v.side = (g.brief)(world);
        }
        Page::Sure => {
            let (question, about, _) = shell.doubt.clone().unwrap_or((String::new(), String::new(), Act::None));
            (v.title, v.sub) = (question, about);
            // (The harmless one first: whoever presses twice too fast loses nothing.)
            v.items = vec![it("NO, GO BACK", Act::Back), it("YES", Act::Yes)];
        }
        Page::Game(n) => {
            v = (g.page)(world, n);
            if v.foot.is_empty() {
                v.foot = foot;
            }
            foot = std::mem::take(&mut v.foot);
        }
    }
    v.foot = foot;
    if let Some((note, _)) = &shell.note {
        v.foot.push((String::new(), note.clone()));
    }
    v
}

// ---- What pressing does -----------------------------------------------------------------------

fn act(world: &mut World, what: Act, by: i32) {
    let asked = world.resource::<Shell>().page() == Some(Page::Sure);
    let what = match what {
        Act::Yes => {
            let mut shell = world.resource_mut::<Shell>();
            shell.back();
            shell.doubt.take().map_or(Act::None, |d| d.2)
        }
        // (Whoever holds the room closes it for all.)
        Act::Leave if by == 0 && !asked && world.resource::<Room>().hosting() && world.resource::<Room>().seats().len() > 1 => {
            world.resource_mut::<Shell>().sure("CLOSE THE ROOM?", "YOU HOLD IT: IT ENDS FOR EVERYONE IN IT", Act::Leave);
            return;
        }
        other => other,
    };
    let once = by == 0;
    world.resource_scope(|world, mut shell: Mut<Shell>| {
        world.resource_scope(|world, mut settings: Mut<Settings>| {
            world.resource_scope(|world, mut room: Mut<Room>| {
                let (shell, settings, room) = (&mut *shell, &mut *settings, &mut *room);
                match what {
                    Act::Go(page) if once => {
                        shell.go(page);
                        if let Page::Typing(field) = page {
                            shell.typed = if field == Field::Name { settings.name.clone() } else { String::new() };
                        }
                        if page == Page::Online {
                            room.look_around();
                        }
                    }
                    Act::Back if once => shell.back(),
                    Act::Alone if once => {
                        room.alone(settings);
                        shell.show(&[Page::Title, Page::Setup]);
                    }
                    Act::Open if once => {
                        if room.open(settings, false) {
                            shell.show(&[Page::Title, Page::Setup]);
                        }
                    }
                    Act::Rejoin if once => room.join(&settings.last_room.clone(), settings),
                    Act::Found(i) if once => {
                        if let Some(f) = room.found.get(i) {
                            room.join(&f.address.to_string(), settings);
                        }
                    }
                    Act::LookAround if once => room.look_around(),
                    Act::Copy => {
                        if let Some(code) = room.code().map(String::from) {
                            shell.say(if clipboard::copy(&code) { "COPIED. SEND IT TO A FRIEND" } else { "COULD NOT COPY IT HERE" });
                        }
                    }
                    Act::Begin if once => room.start(START_IN),
                    Act::Ready if once => room.ready(!room.am_ready()),
                    Act::Leave if once => {
                        room.leave();
                        shell.show(&[Page::Title]);
                    }
                    Act::Color => {
                        let n = game().colors.len().max(1) as i32;
                        settings.color = (settings.color as i32 + if once { 1 } else { by }).rem_euclid(n) as u8;
                        room.dress(settings);
                    }
                    Act::Restart if once => {
                        shell.close();
                        room.start(START_IN);
                    }
                    Act::EndRound if once => room.finish(),
                    Act::Opt(i) => {
                        if let Some(o) = options::all().nth(i) {
                            o.step(settings, if once { 1 } else { by });
                        }
                    }
                    Act::Reset(tab) => {
                        if tab < TABS.len() { settings.reset(tab) } else { settings.controls = default() }
                        shell.say("BACK TO HOW IT CAME");
                    }
                    Act::Bind(action, second) if once => shell.waiting = Some((action, second, shell.page() == Some(Page::Settings(PAD_TAB)))),
                    Act::Key(c) if once => type_char(shell, c),
                    Act::Erase => {
                        shell.typed.pop();
                    }
                    Act::Done if once => {
                        let Some(Page::Typing(field)) = shell.page() else { return };
                        shell.back();
                        let text = std::mem::take(&mut shell.typed);
                        match field {
                            Field::Name => {
                                settings.name = clean_name(&text);
                                room.dress(settings);
                            }
                            Field::Code if !text.trim().is_empty() => room.join(&text, settings),
                            Field::Code => {}
                            Field::Chat => room.chat(&text),
                            Field::Own(n) => shell.written = Some((n, text)),
                        }
                    }
                    Act::Quit if once => {
                        world.write_message(oz_shell::Leave::Home);
                    }
                    _ => {}
                }
            });
        });
    });
    if let Act::Own(n) = what {
        (game().act)(world, n, by);
    }
}

/// Everyone gets this long to look around before a round begins.
pub const START_IN: f64 = 2.5;

fn type_char(shell: &mut Shell, c: char) {
    let most = match shell.page() {
        Some(Page::Typing(Field::Name)) => 12,
        Some(Page::Typing(Field::Code)) => 48,
        _ => 90,
    };
    if shell.typed.chars().count() < most && !c.is_control() {
        shell.typed.push(c.to_ascii_uppercase());
    }
}

/// A key or button for the action that waits for one; true while it does.
fn rebind(world: &mut World) -> bool {
    let Some((action, second, on_pad)) = world.resource::<Shell>().waiting else { return false };
    let mut key = None;
    let keys = world.resource::<ButtonInput<KeyCode>>();
    if keys.just_pressed(KeyCode::Escape) {
        world.resource_mut::<Shell>().waiting = None;
        return true;
    }
    if !on_pad {
        key = KEYS.iter().find(|(k, _)| keys.just_pressed(*k)).map(|(k, _)| Bind::Key(*k));
        key = key.or_else(|| world.resource::<ButtonInput<MouseButton>>().get_just_pressed().next().map(|b| Bind::Mouse(*b)));
    }
    let mut pads = world.query::<&Gamepad>();
    let button = pads.iter(world).find_map(|p| pad::BUTTONS.iter().find(|(b, _)| p.just_pressed(*b)).map(|(b, _)| *b));
    let mut settings = world.resource_mut::<Settings>();
    match (key, button) {
        (Some(k), _) => settings.controls.set_key(Do(action), second as usize, k),
        (_, Some(b)) if on_pad => settings.controls.set_pad(Do(action), b),
        (_, Some(_)) => {}
        _ => return true,
    }
    world.resource_mut::<Shell>().waiting = None;
    true
}

fn click(world: &mut World, n: usize) {
    let sound = game().clicks[n];
    world.resource_mut::<Speaker>().play_as(sound, 0.6, 1.0);
}

/// What the room did since the last frame.
fn follow(world: &mut World) {
    world.resource_scope(|world, mut shell: Mut<Shell>| {
        let mut unpack = None;
        world.resource_scope(|world, mut room: Mut<Room>| {
            if room.hosting() {
                let now = (game().pack)(world);
                if !room.playing() {
                    room.set_up(now);
                }
            } else if room.online() && !room.joining() {
                unpack = Some(room.setup().to_vec());
            }
            let here = room.seats().iter().filter(|s| s.here).count();
            shell.came = !room.playing() && room.online() && shell.here > 0 && here > shell.here;
            shell.here = here;
            let arrived = shell.joining && !room.joining() && room.online();
            shell.joining = room.joining();
            if let Some(note) = room.note.take() {
                shell.say(note);
                if !room.online() && shell.playing {
                    shell.show(&[Page::Title]);
                }
            }
            if room.playing() && (!shell.playing || room.round() != shell.round) {
                shell.close();
            } else if !room.playing() && (shell.playing && !room.seats().is_empty() || arrived) {
                shell.show(&[Page::Title, Page::Setup]);
                if let (true, Some(page)) = (shell.playing, shell.results.take()) {
                    shell.go(Page::Game(page));
                }
            }
            (shell.playing, shell.round) = (room.playing(), room.round());
            room.paused = shell.busy() && room.playing();
        });
        if std::mem::take(&mut shell.came) {
            // (Whoever waits for friends may be looking elsewhere.)
            click(world, 1);
        }
        if let Some(bytes) = unpack {
            (game().unpack)(world, &bytes);
        }
    });
}

/// Why a game that is played alone should wait, though nobody pressed anything.
fn called_away(alone: bool, open: bool, waits: bool, window_left: bool, pad_lost: bool) -> Option<&'static str> {
    if !alone || open {
        None
    } else if pad_lost {
        Some("THE CONTROLLER IS GONE. PLUG IT IN, OR GO ON WITH THE KEYBOARD")
    } else {
        (waits && window_left).then_some("WAITED FOR YOU")
    }
}

/// Nobody loses a game because a message came up or a battery ran out: alone, it pauses.
/// (With others it cannot: there the line goes on and so does the game.)
pub fn away(mut focus: MessageReader<WindowFocused>, mut pads: MessageReader<GamepadConnectionEvent>, menu: Res<Menu>, room: Res<Room>, settings: Res<Settings>, mut shell: ResMut<Shell>) {
    let window_left = focus.read().any(|e| !e.focused);
    let pad_lost = pads.read().any(|e| matches!(e.connection, GamepadConnection::Disconnected)) && menu.device.is_pad();
    if let Some(why) = called_away(room.playing() && !room.online(), shell.busy(), settings.on("pause_away"), window_left, pad_lost) {
        shell.go(Page::Pause);
        shell.say(why);
    }
}

/// All of it, once a frame.
pub fn run(world: &mut World) {
    follow(world);
    let dt = world.resource::<Time<Real>>().delta_secs();
    {
        let mut shell = world.resource_mut::<Shell>();
        if let Some((_, left)) = &mut shell.bypass_change_detection().note {
            *left -= dt;
            if *left <= 0.0 {
                shell.note = None;
            }
        }
    }
    let typed = world.resource_scope(|world, mut heard: Mut<Heard>| heard.0.read(world.resource::<Messages<KeyboardInput>>()).cloned().collect::<Vec<_>>());
    let page = world.resource::<Shell>().page();
    match page {
        None => {
            let play = world.resource::<crate::controls::Play>();
            let (pause, talk) = if world.resource::<Shell>().claims { (world.resource::<Menu>().start, false) } else { (play.hit(Do::PAUSE), play.hit(Do::TALK) && world.resource::<Room>().online()) };
            if world.resource::<Room>().playing() && (pause || talk) && !world.resource::<Shell>().desk {
                act(world, Act::Go(if pause { Page::Pause } else { Page::Typing(Field::Chat) }), 0);
                click(world, 1);
            }
        }
        Some(page) => {
            if !rebind(world) {
                steer(world, page, &typed);
            }
        }
    }
    show(world);
}

/// How far text events have been read.
#[derive(Resource, Default)]
pub struct Heard(bevy::ecs::message::MessageCursor<KeyboardInput>);

fn steer(world: &mut World, page: Page, typed: &[KeyboardInput]) {
    let view = compose(world, page);
    let menu = world.resource::<Menu>();
    let (mut nav, mut extra, mut other, on_pad) = (menu.nav, menu.extra, menu.other, menu.device.is_pad());
    let start = menu.start;
    let mut todo: Vec<(Act, i32)> = Vec::new();
    if let Page::Typing(field) = page
        && !on_pad
    {
        let keys = world.resource::<ButtonInput<KeyCode>>();
        let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft]);
        nav = default();
        nav.back = keys.just_pressed(KeyCode::Escape);
        (extra, other) = (false, false);
        let paste = ctrl && keys.just_pressed(KeyCode::KeyV);
        for e in typed.iter().filter(|e| e.state == ButtonState::Pressed) {
            match &e.logical_key {
                Key::Enter => todo.push((Act::Done, 0)),
                Key::Backspace => todo.push((Act::Erase, 0)),
                Key::Space => todo.push((Act::Key(' '), 0)),
                Key::Character(s) if !ctrl => todo.extend(s.chars().map(|c| (Act::Key(c), 0))),
                _ => {}
            }
        }
        if paste && let Some(text) = clipboard::paste() {
            todo.extend(text.trim().chars().take(if field == Field::Code { 48 } else { 90 }).map(|c| (Act::Key(c), 0)));
        }
    }
    let count = view.items.len();
    let mut shell = world.resource_mut::<Shell>();
    let was = shell.cursor().min(count.saturating_sub(1));
    let mut cursor = was;
    let (x, y) = (nav.right as i32 - nav.left as i32, nav.down as i32 - nav.up as i32);
    let turned = view.items.get(cursor).filter(|i| i.turns && x != 0).map(|i| i.act);
    if y != 0 || (x != 0 && turned.is_none()) {
        cursor = view.walk(cursor, x, y);
        shell.loose = false;
    }
    shell.put(cursor);
    if let Some(a) = turned {
        todo.push((a, x));
    }
    if nav.accept && let Some(i) = view.items.get(cursor) && !i.locked {
        todo.push((i.act, 0));
    }
    // The mouse.
    let left = world.resource::<ButtonInput<MouseButton>>().just_pressed(MouseButton::Left);
    let scroll = world.resource::<AccumulatedMouseScroll>().delta.y;
    let at = world.query::<&Window>().iter(world).next().and_then(Window::cursor_position);
    let moved = at.is_some_and(|p| p.distance(world.resource::<Shell>().mouse) > 0.5);
    let mut presses: Vec<Press> = Vec::new();
    if !on_pad {
        let mut choices = world.query::<(&Choice, &Interaction)>();
        let over = choices.iter(world).find(|(_, i)| **i != Interaction::None).map(|(c, _)| c.0);
        if let Some(n) = over.filter(|n| *n < count) && (moved || left) {
            cursor = n;
            let mut shell = world.resource_mut::<Shell>();
            shell.put(n);
            shell.loose = true;
        }
        if left {
            let mut others = world.query::<(&Press, &Interaction, Option<&RelativeCursorPosition>)>();
            let hit: Vec<(Press, f32)> = others.iter(world).filter(|(_, i, _)| **i != Interaction::None).map(|(p, _, r)| (*p, r.and_then(|r| r.normalized).map_or(0.0, |v| v.x))).collect();
            // (A row lies under its own arrows.)
            if hit.is_empty()
                && let Some(i) = over.and_then(|n| view.items.get(n)).filter(|i| !i.locked && !i.turns) {
                    todo.push((i.act, 0));
                }
            for (press, k) in hit {
                presses.push(press);
                match press {
                    Press::Step(n, by) => todo.extend(view.items.get(n).map(|i| (i.act, by))),
                    Press::Slide(n) => {
                        if let Some(Act::Opt(i)) = view.items.get(n).map(|i| i.act) && let Some(o) = options::all().nth(i) {
                            o.slide_to(&mut world.resource_mut::<Settings>(), k);
                        }
                    }
                    Press::Turn(by) => (nav.tab_prev, nav.tab_next) = (by < 0, by > 0),
                    Press::Tab(n) => {
                        if let Page::Settings(_) = page {
                            open_tab(world, n);
                        } else {
                            todo.push((Act::Own(TAB_ACT), n as i32 + 1));
                        }
                    }
                    Press::Foot(n) => if let Some((b, _)) = view.foot.get(n) {
                        let menu = world.resource::<Menu>();
                        if *b == menu.back() { nav.back = true } else if *b == menu.extra() { extra = true } else if *b == menu.other() { other = true } else if *b == menu.turners().1 { nav.tab_next = true } else if *b == menu.accept() && let Some(i) = view.items.get(cursor) { todo.push((i.act, 0)) }
                    },
                    Press::More(by) => {
                        let mut shell = world.resource_mut::<Shell>();
                        shell.loose = true;
                        shell.first = shell.first.saturating_add_signed(by as isize * 3);
                    }
                }
            }
        }
        if scroll != 0.0 {
            let mut shell = world.resource_mut::<Shell>();
            shell.loose = true;
            shell.first = shell.first.saturating_add_signed(if scroll > 0.0 { -1 } else { 1 });
        }
    }
    world.resource_mut::<Shell>().mouse = at.unwrap_or_default();
    // The other buttons.
    match page {
        Page::Settings(tab) => {
            let tabs = PAD_TAB + 1;
            if nav.tab_next || nav.tab_prev {
                open_tab(world, (tab + if nav.tab_next { 1 } else { tabs - 1 }) % tabs);
                click(world, 0);
            }
            if other {
                todo.push((Act::Reset(tab), 0));
            }
            if extra && tab == KEYS_TAB && let Some(Act::Bind(a, _)) = view.items.get(cursor).map(|i| i.act) {
                todo.push((Act::Bind(a, true), 0));
            }
        }
        // From the list to the teams and back.
        Page::Setup if !view.board.is_empty() && (nav.tab_next || nav.tab_prev) => {
            cursor = if cursor < view.listed() { view.mine() } else { 0 };
            let mut shell = world.resource_mut::<Shell>();
            shell.put(cursor);
            shell.loose = false;
        }
        Page::Setup if extra => todo.push((Act::Copy, 0)),
        Page::Typing(_) => {
            if extra {
                todo.push((Act::Erase, 0));
            }
            if other || (start && on_pad) {
                todo.push((Act::Done, 0));
            }
        }
        Page::Game(_) if nav.tab_next || nav.tab_prev => todo.push((Act::Own(TAB_ACT), if nav.tab_next { 101 } else { -101 })),
        // (Only where the page says that these do something.)
        Page::Game(_) if (extra || other) => {
            let menu = world.resource::<Menu>();
            let has = |button: String| view.foot.iter().any(|f| f.0 == button);
            if extra && has(menu.extra()) {
                todo.push((Act::Own(EXTRA_ACT), cursor as i32));
            }
            if other && has(menu.other()) {
                todo.push((Act::Own(OTHER_ACT), cursor as i32));
            }
        }
        Page::Pause if start => nav.back = true,
        _ => {}
    }
    if cursor != was {
        click(world, 0);
    }
    let before = world.resource::<Settings>().clone();
    let quiet = todo.is_empty();
    for (a, by) in todo {
        act(world, a, by);
    }
    if nav.back && page != Page::Title {
        click(world, 2);
        if page == Page::Setup && world.resource::<Room>().online() {
            act(world, Act::Leave, 0);
        } else {
            world.resource_mut::<Shell>().back();
        }
        world.resource_mut::<Shell>().typed.clear();
    } else if !quiet {
        click(world, 1);
    }
    let after = world.resource::<Settings>();
    if *after != before || (page != world.resource::<Shell>().page().unwrap_or(page)) {
        after.save();
        world.resource::<Profile>().save();
    }
}

/// A game's page with tabs hears of them as its act 65535: `by` is ±101 for the next or last, or
/// the tab's number plus one.
pub const TAB_ACT: u16 = u16::MAX;
/// A game's page whose `foot` names [`Menu::extra`] or [`Menu::other`] hears of those buttons as
/// these acts; `by` is which thing is under the cursor.
pub const EXTRA_ACT: u16 = u16::MAX - 1;
pub const OTHER_ACT: u16 = u16::MAX - 2;

fn open_tab(world: &mut World, tab: usize) {
    let mut shell = world.resource_mut::<Shell>();
    if let Some(p) = shell.pages.last_mut() {
        *p = Page::Settings(tab);
    }
    shell.put(0);
    (shell.first, shell.waiting) = (0, None);
}

fn show(world: &mut World) {
    let page = world.resource::<Shell>().page();
    let view = page.map(|p| compose(world, p));
    world.resource_scope(|world, mut shell: Mut<Shell>| {
        let want = view.map(|v| {
            let n = v.items.len();
            let cursor = shell.cursor().min(n.saturating_sub(1));
            shell.put(cursor);
            let listed = v.listed();
            shell.first = ui::first(shell.first, cursor.min(listed.saturating_sub(1)), listed, shell.loose);
            (v, cursor, shell.first)
        });
        if want == shell.drawn {
            return;
        }
        let Ok(camera) = world.query_filtered::<Entity, With<Overlay>>().single(world) else { return };
        let old: Vec<Entity> = world.query_filtered::<Entity, With<Sheet>>().iter(world).collect();
        for e in old {
            world.despawn(e);
        }
        if let Some((v, cursor, first)) = &want {
            let faces = world.resource::<Faces>().clone();
            let new = if shell.page_drawn.as_ref().map(std::mem::discriminant) == page.as_ref().map(std::mem::discriminant) { 0.0 } else { 1.0 };
            ui::draw(&mut world.commands(), &faces, v, *cursor, *first, camera, new);
            world.flush();
        }
        shell.page_drawn = page;
        shell.drawn = want;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_waits_only_for_who_plays_alone() {
        assert!(called_away(true, false, true, true, false).is_some());
        assert!(called_away(true, false, false, true, false).is_none(), "turned off");
        assert!(called_away(true, false, false, false, true).is_some(), "without its pad always");
        assert!(called_away(true, true, true, true, true).is_none(), "something is open already");
        assert!(called_away(false, false, true, true, true).is_none(), "others are playing");
    }
}
