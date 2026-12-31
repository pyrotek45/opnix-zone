//! The desk games are made at: a tree of nodes, an inspector, the view with its handles, and a
//! workspace each for scripts, models, sprites, sounds, songs and tiles. Everything done here is
//! an [`Edit`]; that is all there is to undo, to a game that is changed while it runs, and to
//! building it with friends.

mod ahead;
mod code;
mod debug;
mod ears;
mod gallery;
mod game;
pub mod gizmo;
mod help;
mod home;
pub mod icons;
mod keys;
mod inspector;
mod model;
mod moves;
mod arrange;
mod board;
mod screen;
mod boxes;
mod build;
mod output;
mod parts;
mod pad;
mod seek;
mod ship;
mod song;
mod sound;
mod sprite;
mod text;
pub mod theme;
mod tabs;
mod tiles;
mod tree;
mod view;

use self::parts::Tip;
use crate::{
    widgets::{self, Came, Touch},
    draw::{Drawer, How},
    player,
    session::{Input, Session, Workshop},
};
use bevy::{
    camera::{CameraOutputMode, visibility::RenderLayers},
    ecs::system::{NonSendMarker, SystemParam},
    render::render_resource::BlendState,
};
use bevy_egui::{EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPreUpdateSet, EguiPrimaryContextPass, PrimaryEguiContext, egui};
use egui::{Key as K, Modifiers as M, RichText};
use icons::Icon;
use gizmo::{Gizmo, Lens, Orbit, WIDE};
use oz_arcade::{app, controls::{Menu, Shakes}, prelude::*};
use oz_input::{actions::Hands, bind::Bind, pad::button_named};
use gos_core::{
    doc::Shelf,
    edit::{Edit, History},
    project::{MOST_ACTIONS, Project, clean},
    scene::{Id, Node, Scene},
    script::Said,
    stage::Stage,
};
use std::{collections::BTreeMap, path::PathBuf, sync::{Arc, Mutex}};
use theme::{BAD, DIM, GO, HOT, Press};

/// What fills the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space {
    /// The scene, in 3D.
    #[default]
    Scene,
    /// Something on a shelf: a script, a model...
    Bench(Shelf),
    /// Name, buttons and levels of the game.
    Game,
    /// The manual.
    Help,
}

/// How long after the last change a project is saved by itself, in seconds.
const CALM: f32 = 1.2;
/// How long until it is tried again when that did not work, in seconds.
const AGAIN: f32 = 10.0;
/// How long a note stays, in seconds.
const NOTE: f32 = 4.0;

/// Everything that is open and chosen.
pub struct Desk {
    /// The game.
    pub project: Arc<Project>,
    /// Where it is kept; none while no project is open.
    pub folder: Option<PathBuf>,
    history: History,
    /// Goes up with every change, for all that keeps what it has worked out of the project.
    edition: u64,
    /// The edition whose sounds the speaker has.
    heard: Option<u64>,
    queue: Vec<Vec<Edit>>,
    /// Seconds since the last change that is not saved.
    unsaved: Option<f32>,
    /// What fills the middle.
    pub space: Space,
    /// The scene that is open.
    pub scene: String,
    /// The nodes that are chosen, the last one last.
    pub chosen: Vec<Id>,
    /// What was chosen before, in which scene, the latest last: an undo goes back to it when what
    /// was chosen is gone.
    trail: Vec<(String, Vec<Id>)>,
    /// What is open on each shelf.
    open: BTreeMap<Shelf, String>,
    /// The scene as the view has it.
    stage: Option<(Arc<Project>, String, Stage)>,
    /// What scripts have built in it already.
    ahead: ahead::Ahead,
    drawer: Drawer,
    orbit: Orbit,
    gizmo: Gizmo,
    /// The part of the window with the picture, in points.
    pane: egui::Rect,
    window: egui::Vec2,
    /// A box or a list is open over everything.
    boxed: bool,
    /// The game that runs in the view.
    session: Option<Session>,
    /// It is stopped for a look.
    halted: bool,
    /// The view has the mouse and the keys.
    held: bool,
    /// What a player at the pads did last.
    log: Vec<Said>,
    note: Option<(String, bool, f32)>,
    /// To be played by the speaker.
    hear: Vec<Hear>,
    /// Sounds and songs that are tried out.
    ears: ears::Ears,
    /// How loud everything is, what it is to be from now on, and whether that must be kept yet.
    loud: (f32, Option<f32>, bool),
    leave: Option<oz_shell::Leave>,
    clipboard: Vec<Node>,
    tree: tree::Tree,
    view: view::View,
    arrange: arrange::Arrange,
    screen: screen::Screen,
    /// The box that finds everything.
    seek: Option<seek::Seek>,
    ship: ship::Ship,
    cost: seek::Cost,
    parts: seek::Parts,
    tabs: tabs::Tabs,
    /// The sheet with all keys is open, with what is looked for in it.
    keys: Option<String>,
    /// The sheet with all controls, for looking at them.
    gallery: Option<gallery::Gallery>,
    /// The window is to fill the screen, or not any more.
    flip: bool,
    /// Words for the clipboard of the computer.
    words: Option<String>,
    /// What is asked for belongs to one pull of a brush.
    stroke: bool,
    code: code::Code,
    bug: debug::Bug,
    model: model::Bench,
    sprite: sprite::Bench,
    sound: sound::Bench,
    song: song::Bench,
    tiles: tiles::Bench,
    game: game::Bench,
    help: help::Help,
    home: home::Home,
    pad: pad::Pad,
    clock: f32,
    dressed: bool,
    /// The panel with what scripts said is open.
    output: bool,
}

/// A sound to try.
enum Hear {
    /// The program's own: a step, a yes, a no.
    Click(usize),
}

/// However it ends, what one had open and where the stops are is kept.
impl Drop for Desk {
    fn drop(&mut self) {
        self.bug_now();
    }
}

impl Desk {
    fn new() -> Self {
        Self {
            project: Arc::new(Project::fresh("My game")), folder: None, history: History::default(), edition: 0, heard: None, queue: Vec::new(), unsaved: None, space: Space::Scene, scene: "main".into(), chosen: Vec::new(), trail: Vec::new(), open: BTreeMap::new(), stage: None, ahead: Default::default(),
            drawer: Drawer::default(), orbit: Orbit::default(), gizmo: Gizmo { step: 0.5, ..Gizmo::default() }, pane: egui::Rect::NOTHING, window: egui::Vec2::ONE, boxed: false, session: None, halted: false, held: false, log: Vec::new(), note: None, hear: Vec::new(), ears: Default::default(), loud: (1.0, None, false),
            leave: None, clipboard: Vec::new(), tree: Default::default(), view: Default::default(), arrange: Default::default(), screen: Default::default(), seek: None, ship: Default::default(), cost: Default::default(), parts: Default::default(), tabs: Default::default(), keys: None, gallery: None, flip: false, words: None, stroke: false, code: Default::default(), bug: Default::default(), model: Default::default(), sprite: Default::default(), sound: Default::default(), song: Default::default(), tiles: Default::default(),
            game: Default::default(), help: Default::default(), home: Default::default(), pad: Default::default(), clock: 0.0, dressed: false, output: false,
        }
    }

    /// Opens a project folder.
    pub fn load(&mut self, folder: PathBuf) {
        match Project::load(&folder) {
            Ok((p, wrong)) => {
                let pad = std::mem::take(&mut self.pad);
                let clock = self.clock;
                let mut new = Desk::new();
                (new.project, new.folder, new.pad, new.clock, new.dressed, new.window) = (Arc::new(p), Some(folder), pad, clock, self.dressed, self.window);
                *self = new;
                self.log = wrong.into_iter().map(|w| Said { text: w, wrong: true, place: None, times: 1 }).collect();
                self.output = !self.log.is_empty();
                self.scene = self.project.about.start.clone();
                if !self.project.scenes.contains_key(&self.scene) {
                    self.scene = self.project.scenes.keys().next().cloned().unwrap_or_default();
                }
                for shelf in Shelf::ALL {
                    if let Some(first) = self.project.names(shelf).first() {
                        self.open.insert(shelf, first.clone());
                    }
                }
                self.look_at_start();
                self.recall();
            }
            Err(e) => self.say(format!("Could not open it: {e}"), true),
        }
    }
    /// Makes a project folder and opens it.
    pub fn found(&mut self, project: &Project) {
        let Some(home) = home::folder() else { return self.say("There is no folder to keep games in", true) };
        let name = clean(&project.about.title);
        let name = if name.is_empty() { "game".to_string() } else { name };
        let folder = (1..).map(|i| home.join(if i == 1 { name.clone() } else { format!("{name}_{i}") })).find(|f| !f.exists()).unwrap_or(home);
        match project.save(&folder) {
            Ok(()) => self.load(folder),
            Err(e) => self.say(format!("Could not make it: {e}"), true),
        }
    }
    /// Writes the project into its folder. False if that did not work; then it is said.
    pub fn save(&mut self) -> bool {
        let Some(folder) = &self.folder else { return true };
        match self.project.save(folder) {
            Ok(()) => self.unsaved = None,
            Err(e) => {
                self.unsaved = Some(CALM - AGAIN);
                self.say(format!("Could not save: {e}"), true);
                return false;
            }
        }
        true
    }
    /// The same, because somebody asked for it.
    fn save_now(&mut self) {
        self.settle(false);
        if self.save() {
            self.say("Saved", false);
        }
    }
    /// A note at the bottom for a moment.
    pub fn say(&mut self, words: impl Into<String>, wrong: bool) {
        self.hear.push(Hear::Click(if wrong { 3 } else { 1 }));
        self.note = Some((words.into(), wrong, NOTE));
    }

    // ---- Changing things ----

    /// Asks for a change. It is made at the end of this frame.
    pub fn edit(&mut self, edits: Vec<Edit>) {
        if !edits.is_empty() {
            self.queue.push(edits);
        }
    }
    /// A node of the open scene is now like this.
    pub fn put_node(&mut self, node: Node) {
        self.edit(vec![Edit::Node { scene: self.scene.clone(), node: Box::new(node), before: None }]);
    }
    /// Something on a shelf is now like this.
    pub fn put(&mut self, shelf: Shelf, name: &str, thing: &impl Serialize) {
        let text = serde_json::to_string_pretty(thing).unwrap_or_default();
        self.edit(vec![Edit::Thing { shelf, name: name.into(), text: Some(text) }]);
    }
    fn sheet(&self) -> Option<&Scene> {
        self.project.scenes.get(&self.scene)
    }
    /// The node that was chosen last.
    pub fn node(&self) -> Option<&Node> {
        self.sheet()?.node(*self.chosen.last()?)
    }
    fn choose(&mut self, id: Id, more: bool) {
        // (What lies flat is worked on where it lies.)
        if let Some(n) = self.sheet().and_then(|s| s.node(id)).filter(|_| !more) {
            self.screen.on = n.kind.flat();
        }
        if !more {
            self.chosen.clear();
        }
        if let Some(i) = self.chosen.iter().position(|c| *c == id) {
            self.chosen.remove(i);
        } else {
            self.chosen.push(id);
        }
    }
    /// Opens something from a shelf where it can be worked on.
    pub fn show(&mut self, shelf: Shelf, name: &str) {
        if shelf == Shelf::Scenes {
            self.turn_to(name);
            self.space = Space::Scene;
        } else {
            self.open.insert(shelf, name.into());
            self.space = Space::Bench(shelf);
        }
    }
    fn opened(&self, shelf: Shelf) -> Option<String> {
        let name = self.open.get(&shelf)?;
        self.project.names(shelf).contains(name).then(|| name.clone())
    }
    /// Those chosen that stand in none of the others.
    fn roots(&self) -> Vec<Id> {
        let Some(s) = self.sheet() else { return Vec::new() };
        self.chosen.iter().copied().filter(|c| s.node(*c).is_some() && !self.chosen.iter().any(|o| o != c && s.within(*c, *o))).collect()
    }
    fn remove_chosen(&mut self) {
        let top = self.sheet().and_then(Scene::top).map_or(0, |t| t.id);
        let edits: Vec<Edit> = self.roots().into_iter().filter(|r| *r != top).map(|id| Edit::Cut { scene: self.scene.clone(), id }).collect();
        if !edits.is_empty() {
            self.chosen.clear();
            self.edit(edits);
        }
    }
    fn copy(&mut self) {
        let Some(s) = self.sheet() else { return };
        self.clipboard = self.roots().iter().flat_map(|r| s.branch(*r)).filter_map(|id| s.node(id).cloned()).collect();
    }
    /// Puts copies of what was copied under a node.
    fn paste(&mut self, under: Id) {
        let nodes = self.clipboard.clone();
        self.plant(nodes, under);
    }
    /// Copies stand where the originals do, beside them.
    fn double(&mut self) {
        let Some(s) = self.sheet() else { return };
        let top = s.top().map_or(0, |t| t.id);
        let mut new = Vec::new();
        for r in self.roots().into_iter().filter(|r| *r != top) {
            let under = s.node(r).map_or(top, |n| n.parent);
            let nodes: Vec<Node> = s.branch(r).iter().filter_map(|id| s.node(*id).cloned()).collect();
            new.push((nodes, under));
        }
        self.plant_all(new);
    }
    /// New nodes under one of the open scene, with new numbers. The first of each branch is chosen.
    fn plant(&mut self, nodes: Vec<Node>, under: Id) {
        self.plant_all(vec![(nodes, under)]);
    }
    /// The same under several, all in one step.
    fn plant_all(&mut self, all: Vec<(Vec<Node>, Id)>) {
        let Some(s) = self.sheet() else { return };
        let mut s = s.clone();
        for edits in &self.queue {
            for e in edits {
                if let Edit::Node { scene, node, .. } = e && *scene == self.scene && s.node(node.id).is_none() {
                    s.nodes.push((**node).clone());
                }
            }
        }
        let mut edits = Vec::new();
        let mut roots = Vec::new();
        for (nodes, under) in all {
            let mut numbers = BTreeMap::new();
            for n in nodes {
                let was = n.id;
                let parent = numbers.get(&n.parent).copied().unwrap_or(under);
                let id = s.free();
                let node = Node { id, parent, name: s.free_name(parent, &n.name), ..n };
                if parent == under {
                    roots.push(id);
                }
                numbers.insert(was, id);
                s.nodes.push(node.clone());
                edits.push(Edit::Node { scene: self.scene.clone(), node: Box::new(node), before: None });
            }
        }
        if !edits.is_empty() {
            self.chosen = roots;
            self.edit(edits);
        }
    }

    fn undo(&mut self, again: bool) {
        let what = if again { self.history.names().1.next() } else { self.history.names().0.next() }.cloned();
        let Some(edits) = (if again { self.history.redo() } else { self.history.undo() }) else {
            self.hear.push(Hear::Click(3));
            return;
        };
        let there: std::collections::HashSet<Id> = self.sheet().map(|s| s.nodes.iter().map(|n| n.id).collect()).unwrap_or_default();
        let back = self.make(&edits);
        if again { self.history.redid(back) } else { self.history.undid(back) }
        self.changed(&edits);
        self.choose_after_undo(&there);
        self.hear.push(Hear::Click(2));
        if let Some(w) = what.filter(|w| !w.is_empty()) {
            self.note = Some((format!("{}: {w}", if again { "Again" } else { "Taken back" }), false, NOTE * 0.5));
        }
    }
    /// Remembers what is chosen.
    fn follow_choice(&mut self) {
        /// So many choices are remembered.
        const TRAIL: usize = 40;
        if !self.chosen.is_empty() && self.trail.last().is_none_or(|(s, c)| *s != self.scene || *c != self.chosen) {
            self.trail.push((self.scene.clone(), self.chosen.clone()));
            if self.trail.len() > TRAIL {
                self.trail.remove(0);
            }
        }
    }
    /// What came back is chosen; if what was chosen is gone, what was chosen before it. `there` are
    /// the nodes there were before the step.
    fn choose_after_undo(&mut self, there: &std::collections::HashSet<Id>) {
        let Some(sheet) = self.project.scenes.get(&self.scene) else { return };
        let came = |id: Id| !there.contains(&id);
        // (Only the topmost of them: what is in them moves along.)
        let fresh: Vec<Id> = sheet.nodes.iter().filter(|n| came(n.id) && !came(n.parent)).map(|n| n.id).collect();
        // (A whole scene that came back is not a choice.)
        if !fresh.is_empty() && !there.is_empty() {
            self.chosen = fresh;
        } else if self.chosen.is_empty() {
            self.chosen = self.trail.iter().rev().filter(|(s, _)| *s == self.scene)
                .map(|(_, c)| c.iter().copied().filter(|c| sheet.node(*c).is_some()).collect::<Vec<_>>()).find(|c| !c.is_empty()).unwrap_or_default();
        }
    }
    /// The steps so far, to go back to any of them with one click.
    fn steps(&mut self, ui: &mut egui::Ui) {
        /// So many are listed each way.
        const MANY: usize = 14;
        ui.set_max_width(parts::MENU + 40.0);
        let (done, undone) = self.history.names();
        let (done, mut undone): (Vec<String>, Vec<String>) = (done.take(MANY).cloned().collect(), undone.take(MANY).cloned().collect());
        undone.reverse();
        let word = |w: &str| if w.is_empty() { "A change".to_string() } else { w.to_string() };
        let mut to = None;
        ui.label(theme::dim("What was done, the newest on top"));
        for (i, w) in undone.iter().enumerate() {
            if parts::act(ui, word(w)).tip("Taken back. A click makes it again").clicked() {
                to = Some((true, undone.len() - i));
            }
        }
        if !undone.is_empty() && !done.is_empty() {
            parts::rule(ui);
        }
        for (i, w) in done.iter().enumerate() {
            if parts::Entry::new(i == 0, &word(w)).show(ui).tip("Back to how it was right after this").clicked() && i > 0 {
                to = Some((false, i));
                ui.close();
            }
        }
        if done.is_empty() && undone.is_empty() {
            ui.label(theme::dim("Nothing yet"));
        }
        if let Some((again, many)) = to {
            (0..many).for_each(|_| self.undo(again));
        }
    }
    /// Changes the project, and gives what takes it back. Nobody else holds it meanwhile, or all
    /// of it would have to be copied; and the view is told what is new instead of beginning anew.
    fn make(&mut self, edits: &[Edit]) -> Vec<Edit> {
        let fits = self.stage.as_ref().is_some_and(|s| Arc::ptr_eq(&s.0, &self.project));
        if let Some((held, _, stage)) = &mut self.stage {
            *held = Arc::default();
            stage.lend();
        }
        self.drawer.lend();
        let back = Arc::make_mut(&mut self.project).change_all(edits);
        self.edition += 1;
        let quiet = |s: &Shelf| matches!(s, Shelf::Scripts | Shelf::Sounds | Shelf::Songs);
        let things = edits.iter().any(|e| matches!(e, Edit::Thing { shelf, .. } if !quiet(shelf)));
        let mut anew = true;
        // (Another player stands at a start, or the player is not what they were.)
        let players = edits.iter().any(|e| matches!(e, Edit::Node { scene, node, .. } if *scene == self.scene && node.kind == gos_core::kinds::Kind::Start
            && self.stage.as_ref().is_some_and(|s| s.2.lives.values().any(|l| l.from.1 == node.id && *l.from.0 == **scene && l.node.get("scene") != node.get("scene")))));
        let fits = fits && !players;
        if let Some((held, _, stage)) = self.stage.as_mut().filter(|_| fits)
            && stage.follow(self.project.clone(), edits)
        {
            // (Or nothing would be found under the hand.)
            stage.solidify();
            stage.cues.clear();
            *held = self.project.clone();
            anew = false;
        }
        self.drawer.renew(&self.project, things, anew);
        back
    }
    /// The project has just been changed like this.
    fn changed(&mut self, edits: &[Edit]) {
        self.unsaved = Some(0.0);
        if let Some(s) = &mut self.session {
            s.engine.renew(self.project.clone(), edits);
            s.project = self.project.clone();
        }
        if let Some(s) = self.project.scenes.get(&self.scene) {
            self.chosen.retain(|c| s.node(*c).is_some());
        } else {
            self.scene = self.project.scenes.keys().next().cloned().unwrap_or_default();
            self.chosen.clear();
        }
    }
    /// Makes what was asked for. `more`: a slider is still held, so it is all one step.
    fn settle(&mut self, more: bool) {
        for edits in std::mem::take(&mut self.queue) {
            let back = self.make(&edits);
            if back.is_empty() {
                continue;
            }
            let words = told(&back, &self.project);
            if self.stroke { self.history.join(back, more) } else { self.history.keep(back, more) }
            self.history.name(|| words);
            self.changed(&edits);
        }
        if !more {
            self.history.close();
            self.stroke = false;
        }
    }

    // ---- Playing ----

    /// Plays in the view: from the start, or the scene that is open.
    fn play(&mut self, this_scene: bool) {
        self.settle(false);
        self.save();
        let scene = if this_scene { self.scene.clone() } else { self.project.about.levels.first().unwrap_or(&self.project.about.start).clone() };
        self.log.clear();
        self.stop();
        let mut s = Session::watched(self.project.clone(), &scene, self.clock.to_bits() as u64, player::load(&self.project), &self.bug.stops, self.bug.at_errors());
        s.seat(0, "YOU", player::COLORS[0]);
        self.session = Some(s);
        // Who writes a script stays with it: the game is beside it then.
        if self.space != Space::Bench(Shelf::Scripts) {
            self.space = Space::Scene;
        }
        (self.halted, self.held) = (false, true);
        self.bug.begin();
        self.ears.end();
        self.hear.push(Hear::Click(1));
    }
    fn stop(&mut self) {
        if self.session.take().is_some() {
            self.held = false;
            self.bug.begin();
            self.drawer.fresh();
            self.hear.push(Hear::Click(2));
        }
    }
    /// Plays it as whoever gets it will: with its menus, and with friends.
    fn play_whole(&mut self) {
        self.settle(false);
        if !self.save() {
            return;
        }
        self.stop();
        self.leave = Some(oz_shell::Leave::To(player::place_of(player::Ticket { project: self.project.clone(), desk: self.folder.clone(), join: None })));
    }
    /// The view stands before where players start.
    fn look_at_start(&mut self) {
        let start = self.sheet().and_then(|s| s.nodes.iter().find(|n| n.kind == gos_core::kinds::Kind::Start).map(|n| s.spot(n.id).at));
        let flat = self.sheet().is_some_and(|s| s.nodes.iter().any(|n| n.kind == gos_core::kinds::Kind::Sky && n.on("flat")));
        self.orbit = Orbit { at: start.unwrap_or(Vec3::Y), far: if start.is_some() { 16.0 } else { 5.0 }, ..Orbit::default() };
        if flat {
            (self.orbit.yaw, self.orbit.pitch, self.orbit.flat) = (0.0, 0.0, true);
        }
    }
    /// The open scene as something to be drawn and pointed at.
    fn staged(&mut self) {
        let same = self.stage.as_ref().is_some_and(|(p, s, _)| Arc::ptr_eq(p, &self.project) && *s == self.scene);
        if same || !self.project.scenes.contains_key(&self.scene) {
            return;
        }
        if self.stage.as_ref().is_none_or(|s| s.1 != self.scene) {
            self.drawer.fresh();
        }
        let mut stage = Stage::new(self.project.clone(), 1);
        stage.open(&self.scene);
        if let Some(made) = self.ahead.of(&self.scene) {
            stage.show(made);
        }
        stage.show_players();
        // (Or nothing would be found under the hand.)
        stage.solidify();
        stage.cues.clear();
        self.stage = Some((self.project.clone(), self.scene.clone(), stage));
    }
    /// Who in the stage is that node of the open scene?
    fn live(&self, id: Id) -> Option<&gos_core::stage::Live> {
        let (_, scene, stage) = self.stage.as_ref()?;
        stage.lives.values().find(|l| l.from.1 == id && *l.from.0 == **scene)
    }
    fn lens(&self) -> Lens {
        Lens::new(self.pane, &self.orbit.sight())
    }
}

/// The desk's own page of the arcade: it only has a name here.
const DESK: Game = Game {
    title: "GOS-ENGINE", id: player::ID, tagline: "Make a game", port: player::PORT, version: player::VERSION, most: 8, accent: Vec3::new(1.0, 0.25, 0.03), common: &oz_arcade::controls::COMMON, pointer: false, board: |_| Vec::new(), deeds: &[], options: &[], songs: player::THEME, sounds: player::CLICKS, hums: &[], clicks: [0, 1, 2, 3],
    endless: false, colors: player::COLORS, setup: |_| Vec::new(), own: |_| Vec::new(), brief: |_| Vec::new(), page: |_, _| oz_arcade::ui::View::new("", Vec3::ONE), extras: &[], act: |_, _, _| {}, pack: |_| Vec::new(), unpack: |_, _| {},
};

static OPEN: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Where to go for the desk with that project open, for [`oz_shell::Leave::To`].
pub fn place(project: Option<PathBuf>) -> oz_shell::Place {
    *OPEN.lock().unwrap_or_else(|e| e.into_inner()) = project;
    oz_shell::Place { id: player::ID, title: "GOS-ENGINE", accent: [1.0, 0.25, 0.03], run }
}

/// The desk.
pub fn run() {
    player::move_in();
    app::run(&DESK, |app| {
        app.add_plugins(EguiPlugin::default());
        app.world_mut().resource_mut::<EguiGlobalSettings>().auto_create_primary_context = false;
        app.world_mut().resource_mut::<Shell>().desk = true;
        app.world_mut().resource_mut::<Shell>().close();
        let mut desk = Desk::new();
        if let Some(folder) = OPEN.lock().unwrap_or_else(|e| e.into_inner()).take().filter(|f| !f.as_os_str().is_empty()) {
            // (Empty: a demo was played from the first page, and that is where one comes back to.)
            desk.load(folder);
        }
        app.insert_non_send(desk)
            .init_resource::<Workshop>()
            .add_systems(Startup, hang)
            .add_systems(PreUpdate, pad::steer.after(EguiPreUpdateSet::ProcessInput).before(EguiPreUpdateSet::BeginPass))
            .add_systems(Update, tend.in_set(GameSet))
            .add_systems(EguiPrimaryContextPass, face)
            .add_systems(Last, keep);
        let mut words = oz_arcade::script::Words::default();
        words.0.extend(home::WORDS);
        app.insert_resource(words);
    });
}

/// The window is closed: what was changed a moment ago is kept too.
fn keep(mut desk: NonSendMut<Desk>, mut ends: MessageReader<AppExit>) {
    if ends.read().next().is_some() {
        desk.settle(false);
        if desk.unsaved.is_some() {
            desk.save();
        }
    }
}

/// The sheet the desk is drawn on, over the picture and its words.
fn hang(mut commands: Commands) {
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        Camera {
            order: 40,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: CameraOutputMode::Write { blend_state: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), clear_color: ClearColorConfig::None },
            ..default()
        },
        RenderLayers::layer(31),
        Msaa::Off,
    ));
}

#[derive(SystemParam)]
struct Kit<'w, 's> {
    easel: ResMut<'w, Easel>,
    sparks: ResMut<'w, Sparks>,
    hud: ResMut<'w, Hud>,
    speaker: ResMut<'w, Speaker>,
    shakes: ResMut<'w, Shakes>,
    settings: ResMut<'w, Settings>,
    menu: Res<'w, Menu>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    wheel: Res<'w, bevy::input::mouse::AccumulatedMouseScroll>,
    typed: MessageReader<'w, 's, bevy::input::keyboard::KeyboardInput>,
    motion: Res<'w, bevy::input::mouse::AccumulatedMouseMotion>,
    pads: Query<'w, 's, &'static Gamepad>,
    windows: Query<'w, 's, &'static Window>,
    shell: ResMut<'w, Shell>,
    leave: MessageWriter<'w, oz_shell::Leave>,
}

/// What the hands do in the game that runs in the view. (The arcade's own table of buttons is
/// that of a finished game; here they may change at any moment.)
fn hands(project: &Project, kit: &Kit, dt: f32) -> Input {
    let pads: Vec<&Gamepad> = kit.pads.iter().collect();
    let play = Play::of(Hands { keys: Some((&kit.keys, &kit.mouse)), pads: &pads }, &kit.settings, &Play::default(), dt);
    let mut out = Input { step: play.step, look: play.look, ..default() };
    let turn = 0.0022 * kit.settings.get("mouse_speed");
    out.look += Vec2::new(kit.motion.delta.x, -kit.motion.delta.y * if kit.settings.on("mouse_flip") { -1.0 } else { 1.0 }) * turn;
    for (i, a) in project.about.actions.iter().take(MOST_ACTIONS).enumerate() {
        let button = button_named(&a.pad);
        let binds: Vec<Bind> = a.keys.iter().filter_map(|k| Bind::parse(k)).collect();
        let down = binds.iter().any(|b| b.pressed(&kit.keys, &kit.mouse)) || button.is_some_and(|b| pads.iter().any(|p| p.pressed(b)));
        let hit = binds.iter().any(|b| b.just_pressed(&kit.keys, &kit.mouse)) || button.is_some_and(|b| pads.iter().any(|p| p.just_pressed(b)));
        out.held |= (down as u16) << i;
        out.hit |= (hit as u16) << i;
    }
    out
}

/// The picture: the scene, a model, or the game that runs.
fn tend(mut desk: NonSendMut<Desk>, mut work: ResMut<Workshop>, mut kit: Kit, time: Res<Time>) {
    let d = &mut *desk;
    let dt = time.delta_secs().min(0.1);
    d.clock += dt;
    let began = std::time::Instant::now();
    if d.heard != Some(d.edition) {
        d.heard = Some(d.edition);
        work.follow(&d.project, player::SHELF, &mut kit.speaker);
    }
    d.parts.note("follow", began);
    work.deliver(&mut kit.speaker);
    if let Some(leave) = d.leave.take() {
        kit.leave.write(leave);
    }
    for hear in std::mem::take(&mut d.hear) {
        match hear {
            Hear::Click(n) => kit.speaker.play_as(n, 0.5, 1.0),
        }
    }
    // The picture is only where the view is.
    let whole = |v: f32, w: f32| (v / w.max(1.0)).clamp(0.0, 1.0);
    let lays = d.screen.on && d.space == Space::Scene && d.session.is_none();
    // (The screen is laid out in the form it will have.)
    let p = if lays && d.pane.is_positive() { screen::canvas(d.pane) } else { d.pane };
    let seen = p.is_positive() && d.folder.is_some() && (matches!(d.space, Space::Scene | Space::Bench(Shelf::Models)) || d.session.is_some() && d.space == Space::Bench(Shelf::Scripts));
    let frame = Rect { min: Vec2::new(whole(p.min.x, d.window.x), whole(p.min.y, d.window.y)), max: Vec2::new(whole(p.max.x, d.window.x), whole(p.max.y, d.window.y)) };
    kit.easel.frame = seen.then_some(frame);
    kit.hud.frame = seen.then_some(frame);
    kit.shell.desk = !d.held;
    kit.speaker.drive = 0.6;
    kit.speaker.song = crate::session::NO_SONG;
    if std::mem::take(&mut d.flip) {
        let on = kit.settings.on("fullscreen");
        kit.settings.set("fullscreen", if on { 0.0 } else { 1.0 });
        d.loud.2 = true;
    }
    match d.loud.1.take() {
        Some(v) => {
            kit.settings.set("volume", v);
            d.loud.2 = true;
        }
        None if d.loud.2 && !kit.mouse.pressed(MouseButton::Left) => {
            kit.settings.save();
            d.loud.2 = false;
        }
        None => {}
    }
    d.loud.0 = kit.settings.get("volume");
    d.ears.tend(&d.project, &mut kit.speaker);
    d.orbit.ease(dt);
    let wide = WIDE - kit.settings.get("fov");
    if d.space == Space::Bench(Shelf::Models) && d.folder.is_some() {
        d.model_scene(dt, &mut kit.easel);
        kit.easel.wider = wide;
        return;
    }
    if let Some(s) = &mut d.session {
        // (What is pressed in a menu is not pressed in the game.)
        let input = if d.held && !d.halted && !s.choosing { hands(&d.project, &kit, dt) } else { Input::default() };
        s.paused = d.halted;
        let began = std::time::Instant::now();
        s.advance(dt, &[input], None);
        let stepped = began.elapsed();
        s.show(dt, player::SHELF, &mut kit.easel, &mut kit.sparks, &mut kit.hud, &mut kit.speaker, &mut kit.shakes, &kit.settings, &kit.menu);
        d.cost.note(time.delta_secs(), stepped, began.elapsed() - stepped);
        kit.shell.free = s.pointing;
        let scale = kit.windows.single().map_or(1.0, |w| (w.width() / 1280.0).min(w.height() / 720.0).max(0.4));
        let mouse = kit.windows.single().ok().and_then(Window::cursor_position).map(|c| c / scale);
        let typed: Vec<_> = kit.typed.read().cloned().collect();
        let idle = Menu::default();
        let plays = d.held && !d.halted;
        let touch = if !plays { Touch::default() } else { Touch { mouse, moved: kit.motion.delta != Vec2::ZERO, clicked: kit.mouse.just_pressed(MouseButton::Left), down: kit.mouse.pressed(MouseButton::Left), away: kit.mouse.just_pressed(MouseButton::Right), wheel: kit.wheel.delta.y, typed: &typed } };
        match s.choose(if plays { &kit.menu } else { &idle }, touch, dt, &mut kit.hud, None) {
            Came::Nothing => {}
            Came::Moved => kit.speaker.play_as(0, 0.7, 1.0),
            Came::Taken => kit.speaker.play_as(1, 0.7, 1.0),
        }
        let new = std::mem::take(&mut s.log);
        if new.iter().any(|l| l.wrong) && s.engine.halted().is_none() {
            d.output = true;
        }
        d.log.extend(new);
        let extra = d.log.len().saturating_sub(400);
        d.log.drain(..extra);
        if let Some(kept) = s.kept.take() {
            player::keep(&d.project, &kept);
        }
        if s.over.as_ref().is_some_and(|o| o.2 > 3.0) {
            d.stop();
        }
        d.notice(dt);
        return;
    }
    kit.shell.free = false;
    if d.folder.is_none() || d.space != Space::Scene {
        // Something to look at behind the first page: one of the demos, slowly from all around.
        if d.folder.is_none() {
            d.home_scene(dt, &mut kit.easel, &mut kit.sparks);
        }
        return;
    }
    d.build_ahead(dt);
    let began = std::time::Instant::now();
    d.staged();
    d.parts.note("staged", began);
    let began = std::time::Instant::now();
    let chosen = d.chosen_there();
    let sight = d.orbit.sight();
    if let Some((_, _, stage)) = &mut d.stage {
        // (What moves by itself shows that it does.)
        for l in stage.lives.values_mut() {
            l.clock += dt;
        }
        d.drawer.draw(stage, &sight, How { k: 1.0, dt }, &mut kit.easel, &mut kit.sparks);
        // (A flat view stands far off, and is not to look through all that haze.)
        if d.orbit.flat && let Some(a) = &mut kit.easel.air {
            const CLEAR: f32 = 20_000.0;
            (a.fog_far, a.shadow_far) = (CLEAR, a.shadow_far + d.orbit.far + 60.0);
        }
        if lays {
            widgets::show(stage, widgets::Eyes::Maker(&chosen), None, &mut kit.hud, &screen::no_keys, |_| false);
            for id in &chosen {
                if let Some(n) = stage.lives.get(id).map(|l| &l.node).filter(|n| n.kind == gos_core::kinds::Kind::Choices) {
                    let items: Vec<String> = n.text("items").split('|').map(|s| s.trim().to_string()).collect();
                    crate::board::choices(stage, *id, &items, 0, None, &mut kit.hud);
                }
            }
        }
        kit.easel.wider = wide;
    }
    d.parts.note("scene", began);
}

/// The desk itself.
fn face(mut contexts: EguiContexts, mut desk: NonSendMut<Desk>, menu: Res<Menu>, time: Res<Time>, _here: NonSendMarker) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let ctx = ctx.clone();
    let d = &mut *desk;
    let began = std::time::Instant::now();
    if !d.dressed {
        d.dressed = true;
        theme::dress(&ctx);
        // (Letters are there from the next frame on.)
        return;
    }
    d.window = ctx.viewport_rect().size();
    // (Whoever shows the picture says where.)
    d.pane = egui::Rect::NOTHING;
    let mut ui = egui::Ui::new(ctx.clone(), "desk".into(), egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.viewport_rect()));
    let ui = &mut ui;
    if d.folder.is_none() {
        d.home_page(ui);
    } else {
        d.shortcuts(&ctx);
        d.follow_places();
        egui::Panel::top("bar").frame(egui::Frame::new().fill(theme::BASE).inner_margin(egui::Margin::symmetric(8, 7))).show(ui, |ui| d.bar(ui));
        egui::Panel::left("rail").exact_size(68.0).resizable(false).frame(egui::Frame::new().fill(theme::BASE).inner_margin(egui::Margin { left: 4, right: 4, top: 4, bottom: 6 })).show(ui, |ui| d.rail(ui));
        d.foot(ui, &menu);
        let sides = !d.tabs.wide;
        if sides && d.space != Space::Help && d.space != Space::Game {
            egui::Panel::left("left").default_size(236.0).size_range(170.0..=420.0).show(ui, |ui| d.left(ui));
        }
        // Fields belong to the thing they are about: what is typed into one, and what can be taken
        // back of it, never gets into another.
        let about = (d.folder.clone(), d.scene.clone(), d.chosen.last().copied(), if let Space::Bench(s) = d.space { d.opened(s) } else { None });
        ui.push_id(about, |ui| match d.space {
            Space::Scene => {
                if sides { egui::Panel::right("right").default_size(296.0).size_range(230.0..=520.0).show(ui, |ui| d.inspector(ui)); }
                d.view(ui);
            }
            Space::Bench(Shelf::Scripts) => d.code_space(ui),
            Space::Bench(Shelf::Models) => d.model_space(ui),
            Space::Bench(Shelf::Sprites) => d.sprite_space(ui),
            Space::Bench(Shelf::Sounds) => d.sound_space(ui),
            Space::Bench(Shelf::Songs) => d.song_space(ui),
            Space::Bench(_) => d.tiles_space(ui),
            Space::Game => d.game_space(ui),
            Space::Help => d.help_space(ui),
        });
    }
    d.seek_box(&ctx);
    d.ship_box(&ctx);
    d.gallery_sheet(&ctx);
    d.keys_sheet(&ctx);
    if let Some(words) = d.words.take() {
        ctx.copy_text(words);
    }
    d.boxed = d.tree.boxed() || d.keys.is_some() || d.seek.is_some() || egui::Popup::is_any_open(&ctx);
    d.adder(&ctx);
    d.namer(&ctx);
    let dt = time.delta_secs();
    if let Some((words, wrong, left)) = &mut d.note {
        *left -= dt;
        let c = if *wrong { BAD } else { GO };
        egui::Area::new("note".into()).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -40.0 + 26.0 * (1.0 - ctx.animate_bool_with_time("note is up".into(), *left > 0.15, 0.14))]).order(egui::Order::Tooltip).interactable(false).show(&ctx, |ui| {
            egui::Frame::new().fill(theme::BASE).stroke(egui::Stroke::new(1.5, c)).corner_radius(6).inner_margin(egui::Margin::symmetric(16, 9)).show(ui, |ui| ui.label(RichText::new(words.as_str()).font(theme::heavy(14.0)).color(c)));
        });
        if *left < 0.0 {
            d.note = None;
        }
    }
    d.pad.draw(&ctx, &menu);
    let more = ctx.input(|i| i.pointer.any_down()) || ctx.text_edit_focused();
    d.parts.note("face", began);
    let began = std::time::Instant::now();
    d.settle(more);
    d.follow_choice();
    d.parts.note("settle", began);
    if !more {
        d.remember();
    }
    if let Some(since) = &mut d.unsaved {
        *since += dt;
        if *since > CALM && !ctx.input(|i| i.pointer.any_down()) {
            let began = std::time::Instant::now();
            d.save();
            d.parts.note("save", began);
        }
    }
    d.parts.frame();
}

impl Desk {
    fn shortcuts(&mut self, ctx: &egui::Context) {
        self.debug_keys(ctx);
        // (Who plays has all keys but these.)
        if self.held {
            let hit = |k: K| ctx.input_mut(|i| i.consume_key(M::NONE, k));
            if hit(K::F5) {
                self.play(false);
            }
            if hit(K::F6) {
                self.play(true);
            }
            if hit(K::F7) {
                self.halted = !self.halted;
            }
            if hit(K::F8) {
                self.stop();
            }
            // Out of the game that runs, and back into it with a click.
            if hit(K::Escape) && !self.session.as_ref().is_some_and(|s| s.claims) {
                self.held = false;
            }
            return;
        }
        // (The two buttons at the thumb do what they do in a browser.)
        let (back, ahead) = ctx.input(|i| (i.pointer.button_pressed(egui::PointerButton::Extra1), i.pointer.button_pressed(egui::PointerButton::Extra2)));
        if back || ahead {
            self.walk_back(ahead);
        }
        if self.boxed || self.keys.is_some() {
            return;
        }
        self.act_by_key(ctx);
        if ctx.text_edit_focused() || self.space != Space::Scene {
            return;
        }
        // (Copying arrives as an event of its own.)
        let (copy, cut, paste) = ctx.input(|i| (i.events.contains(&egui::Event::Copy), i.events.contains(&egui::Event::Cut), i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))));
        if copy || cut {
            self.copy();
        }
        if cut {
            self.remove_chosen();
        }
        if paste {
            let under = self.node().map(|n| if n.parent == 0 { n.id } else { n.parent }).or(self.sheet().and_then(Scene::top).map(|t| t.id)).unwrap_or(0);
            self.paste(under);
        }
        self.arrange_keys(ctx);
    }

    /// The workspaces, one under the other at the left edge.
    fn rail(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 3.0;
        let mut show = |ui: &mut egui::Ui, i: usize, (space, name, about): &(Space, &str, &str)| {
            let icon = seek::space_icon(*space);
            if parts::rail(ui, self.space == *space, icon, name).tip(format!("{about} ({})", if *space == Space::Help { "F1".into() } else { keys::written((M::COMMAND, [K::F2, K::F3, K::F4, K::F5, K::F6, K::F7, K::F8, K::F9][i])) })).clicked() {
                self.space = *space;
                self.hear.push(Hear::Click(0));
            }
        };
        // (Help stands apart, at the foot.)
        let (help, others) = SPACES.split_last().expect("there are workspaces");
        others.iter().enumerate().for_each(|(i, s)| show(ui, i, s));
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| show(ui, others.len(), help));
    }

    fn bar(&mut self, ui: &mut egui::Ui) {
        /// How wide the field is that opens the box which finds everything.
        const FIND: f32 = 190.0;
        /// Room for whether it is saved: what stands behind it stays where it is.
        const SAVED: f32 = 46.0;
        ui.horizontal(|ui| {
            let r = theme::press(ui, None, "GOS-ENGINE", Press::Quiet);
            let r = {
                let g = ui.painter().layout_no_wrap("GOS-ENGINE".into(), theme::heavy(16.0), HOT);
                ui.painter().rect_filled(r.rect, theme::ROUND, if r.hovered() { theme::OVER } else { theme::BASE });
                ui.painter().galley(r.rect.center() - g.size() * 0.5, g, HOT);
                r.tip("Save, versions, and making a program of the game")
            };
            parts::popup(&r).gap(4.0).show(|ui| { ui.set_max_width(parts::MENU); self.file_menu(ui) });
            parts::rule(ui);
            ui.label(RichText::new(self.project.about.title.clone()).font(theme::heavy(14.0)).color(theme::INK));
            let saved = self.unsaved.is_none();
            ui.add_sized([SAVED, parts::TALL], egui::Label::new(RichText::new(if saved { "Saved" } else { "Saving..." }).size(12.0).color(if saved { theme::FAINT } else { DIM })));
            parts::rule(ui);
            let (behind, before) = self.tabs.ways();
            if ui.add_enabled_ui(behind, |ui| theme::press(ui, Icon::Left, "", Press::Quiet)).inner.tip("Back to where you were (Alt+Left)").clicked() {
                self.walk_back(false);
            }
            if ui.add_enabled_ui(before, |ui| theme::press(ui, Icon::Right, "", Press::Quiet)).inner.tip("Ahead again (Alt+Right)").clicked() {
                self.walk_back(true);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if self.session.is_some() {
                    if theme::press(ui, Icon::Stop, "Stop", Press::Bad).tip("Ends the game (F8)").clicked() {
                        self.stop();
                    }
                    if self.halt().is_some() {
                        if theme::press(ui, Icon::Play, "Go on", Press::Go).tip("Runs on from the line it stands on (F5)").clicked() {
                            self.go_on(gos_core::debug::Go::On);
                        }
                    } else {
                        let (icon, word) = if self.halted { (Icon::Play, "Go on") } else { (Icon::Halt, "Halt") };
                        if theme::press(ui, icon, word, Press::Plain).tip("Stops time, to look around in the tree (F7)").clicked() {
                            self.halted = !self.halted;
                        }
                    }
                } else {
                    let play = theme::press(ui, Icon::Play, "Play", Press::Go);
                    if play.tip("Plays it here in the view. Everything can be changed while it runs. (F5)").clicked() {
                        self.play(false);
                    }
                    if theme::press(ui, Icon::Shelf(Shelf::Scenes), "This scene", Press::Plain).tip("Plays the scene that is open (F6)").clicked() {
                        self.play(true);
                    }
                    if theme::press(ui, Icon::Whole, "Whole game", Press::Plain).tip("As those who get it will play it: with menus, settings and friends").clicked() {
                        self.play_whole();
                    }
                }
                parts::rule(ui);
                let r = theme::sign(ui, Icon::Down, "All steps, to go back to any of them");
                parts::popup(&r).show(|ui| self.steps(ui));
                let (back, again) = self.history.depth();
                if ui.add_enabled_ui(again > 0, |ui| theme::press(ui, Icon::Redo, "", Press::Quiet)).inner.tip("Does it again (Ctrl+Y)").clicked() {
                    self.undo(true);
                }
                if ui.add_enabled_ui(back > 0, |ui| theme::press(ui, Icon::Undo, "", Press::Quiet)).inner.tip("Takes the last change back (Ctrl+Z)").clicked() {
                    self.undo(false);
                }
                let room = ui.available_width();
                if room > 60.0 {
                    let (rect, r) = ui.allocate_exact_size(egui::vec2(FIND.min(room), parts::TALL), egui::Sense::click());
                    ui.painter().rect(rect, theme::ROUND, theme::WELL, egui::Stroke::new(1.0, if r.hovered() { theme::EDGE_OVER } else { theme::EDGE }), egui::StrokeKind::Inside);
                    icons::draw(ui.painter(), Icon::Find, rect.left_center() + egui::vec2(15.0, 0.0), 13.0, DIM);
                    if rect.width() > 150.0 {
                        ui.painter().text(rect.left_center() + egui::vec2(28.0, 0.0), egui::Align2::LEFT_CENTER, "Find anything", egui::FontId::proportional(14.0), DIM);
                        ui.painter().text(rect.right_center() - egui::vec2(9.0, 0.0), egui::Align2::RIGHT_CENTER, "Ctrl+Shift+P", egui::FontId::proportional(12.0), theme::FAINT);
                    }
                    if r.tip("Scenes, nodes, functions, what to do, words of the manual (Ctrl+Shift+P)").clicked() {
                        self.seek();
                    }
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| self.crumbs(ui));
            });
        });
    }

    fn file_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(190.0);
        ui.label(theme::dim(self.project.about.title.clone()));
        if parts::act(ui, "Save (Ctrl+S)").tip("It is also saved by itself a moment after every change").clicked() {
            self.save_now();
        }
        self.versions_menu(ui);
        if parts::act(ui, "Make a program of it").tip("One file that anybody can start, for Windows, Linux or this computer").clicked() {
            self.ship();
        }
        if parts::act(ui, "Open another game (Ctrl+Shift+Q)").clicked() {
            self.shut_game();
        }
        parts::rule(ui);
        if parts::act(ui, "All keys (Ctrl+/)").clicked() {
            self.keys = Some(String::new());
        }
        parts::rule(ui);
        if parts::act_key(ui, theme::nice(oz_shell::quit_label()), "Ctrl+Q").clicked() {
            self.quit();
        }
    }
    /// Back to the first page.
    fn shut_game(&mut self) {
        self.settle(false);
        if self.save() {
            self.bug_now();
            self.stop();
            self.folder = None;
            self.home = Default::default();
        }
    }
    fn quit(&mut self) {
        self.settle(false);
        if self.save() {
            self.bug_now();
            self.leave = Some(oz_shell::Leave::Home);
        }
    }

    /// The tree, and the shelves under it.
    fn left(&mut self, ui: &mut egui::Ui) {
        if self.space == Space::Scene {
            let half = ui.available_height() * 0.5;
            egui::Panel::bottom("shelves").resizable(true).default_size(half).size_range(90.0..=ui.available_height() - 120.0).frame(egui::Frame::new().inner_margin(egui::Margin { top: 4, ..Default::default() })).show(ui, |ui| self.shelves(ui));
            self.tree(ui);
        } else {
            self.shelves(ui);
        }
    }
}

/// A step in words, from what takes it back and the project as it is now.
fn told(back: &[Edit], now: &Project) -> String {
    let one = |e: &Edit| match e {
        Edit::Cut { scene, id } => format!("Added {}", now.scenes.get(scene).and_then(|s| s.node(*id)).map_or("a node", |n| &n.name)),
        Edit::Node { scene, node, .. } => match now.scenes.get(scene).and_then(|s| s.node(node.id)) {
            None => format!("Removed {}", node.name),
            Some(n) if n.name != node.name => format!("Renamed {} to {}", node.name, n.name),
            Some(n) if n.parent != node.parent => format!("Put {} elsewhere", n.name),
            Some(n) if n.place.at != node.place.at => format!("Moved {}", n.name),
            Some(n) if n.place.turn != node.place.turn => format!("Turned {}", n.name),
            Some(n) if n.place.size != node.place.size => format!("Sized {}", n.name),
            Some(n) if n.hidden != node.hidden => format!("{} {}", if n.hidden { "Hid" } else { "Showed" }, n.name),
            Some(n) if n.script != node.script => format!("Script of {}", n.name),
            Some(n) => match n.kind.props().find(|p| n.get(p.name) != node.get(p.name)) {
                Some(p) => format!("{} of {}", theme::nice(p.name), n.name),
                None => format!("Changed {}", n.name),
            },
        },
        Edit::Thing { shelf, name, text } => {
            let there = now.names(*shelf).contains(name);
            format!("{} {} {}", if text.is_none() { "Made" } else if there { "Changed" } else { "Removed" }, shelf.one(), theme::nice(name))
        }
        Edit::About(_) => "Changed the game".into(),
    };
    let Some(first) = back.last() else { return String::new() };
    if back.len() > 1 { format!("{} and {} more", one(first), back.len() - 1) } else { one(first) }
}

/// The workspaces, as they stand in the bar.
const SPACES: &[(Space, &str, &str)] = &[
    (Space::Scene, "Scene", "Put the world together"),
    (Space::Bench(Shelf::Scripts), "Script", "Say what happens"),
    (Space::Bench(Shelf::Models), "Model", "Build things and make them move"),
    (Space::Bench(Shelf::Sprites), "Sprite", "Draw with pixels"),
    (Space::Bench(Shelf::Tiles), "Tiles", "What grids are laid with"),
    (Space::Bench(Shelf::Sounds), "Sound", "Make noises"),
    (Space::Bench(Shelf::Songs), "Song", "Write music"),
    (Space::Game, "Game", "Its name, buttons, levels and players"),
    (Space::Help, "Help", "Everything there is, explained"),
];
fn empty(ui: &mut egui::Ui, icon: Icon, title: &str) {
    parts::nothing(ui, icon, title, "Choose one on the left, or make a new one there.");
}
