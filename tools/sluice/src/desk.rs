//! What the window knows: where the cursor is, what is being typed, which windows are open over
//! the room, and the newest picture of the room itself.

use crate::{
    act::{Act, question},
    browse::Browser,
    clip,
    engine::{
        Engine,
        room::{Cmd, Event, Phase, State, Target, View},
        thumb,
        trust::Code,
        words::{FileId, PeerId},
    },
    field::Field,
    options::Options,
    plain,
    sound::Fx,
};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use oz_input::{device::Device, pad::Family};
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldId {
    Join,
    Chat,
    Search,
    Name,
    Browse,
}

#[derive(Clone, Debug)]
pub struct Question {
    pub title: String,
    pub text: String,
    pub yes: String,
    pub then: Act,
}

/// A window over everything else.
#[derive(Clone, Debug)]
pub enum Over {
    Settings,
    Help,
    Browse(Browser),
    /// Letters to press, for whoever has no keyboard.
    Keys(FieldId),
    File(FileId),
    Person(PeerId),
    Ask(Question),
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub color: Color,
    /// Seconds it stays.
    pub left: f32,
    /// Several of a kind become one: what they have in common, and how many they are.
    many: Option<(String, usize)>,
}

#[derive(Resource)]
pub struct Desk {
    pub engine: Option<Engine>,
    pub view: Arc<View>,
    pub overs: Vec<Over>,
    /// Where the cursor was before each of them.
    was: Vec<Option<Act>>,
    pub focus: Option<Act>,
    pub hover: Option<Act>,
    /// The cursor is shown: someone moves it with keys or a controller.
    pub cursor: bool,
    pub device: Device,
    pub family: Family,
    pub typing: Option<FieldId>,
    fields: [Field; 4],
    /// Stands in where there is no field.
    spare: Field,
    pub toasts: Vec<Toast>,
    /// A code in the clipboard: the text it is in, and the code.
    pub copied: Option<(String, Code)>,
    /// The room we were in before and look for; opened anew if nobody is there.
    pub again: Option<Code>,
    /// To be shared once we are in.
    pub later: Vec<PathBuf>,
    pub share_with: Option<PeerId>,
    pub talk_to: Option<PeerId>,
    /// On a narrow window: the chat instead of the files.
    pub side: bool,
    /// What is done now was asked about already.
    pub sure: bool,
    pub exit: bool,
    pub shift: bool,
    pub symbols: bool,
    pub heard: Vec<Fx>,
    pub pictures: HashMap<FileId, Option<Handle<Image>>>,
    /// Speeds of the last minute: down and up.
    pub graph: VecDeque<(f32, f32)>,
    pub unread: usize,
    /// Files someone holds over the window.
    pub hovering: usize,
    /// How far everything on its way here is, and how many are.
    pub overall: Option<(f32, usize)>,
    /// Seconds, for what blinks and for ages.
    pub clock: f32,
    /// The window in our pixels.
    pub size: Vec2,
    /// Somebody wants to be seen: the window asks for attention.
    pub calls: bool,
    /// (Strength, seconds)
    pub rumble: Option<(f32, f32)>,
    typed: f32,
    next: u64,
}

const TOAST: f32 = 4.5;
const GRAPH: usize = 60;
/// Seconds to look for friends in a room from before, until we open it ourselves.
const AGAIN: u32 = 7;

impl Default for Desk {
    fn default() -> Self {
        Self {
            engine: None,
            view: Arc::default(),
            overs: Vec::new(),
            was: Vec::new(),
            focus: None,
            hover: None,
            cursor: false,
            device: Device::Keyboard,
            family: Family::default(),
            typing: None,
            fields: [Field::new(4_000, false), Field::new(20_000, true), Field::new(60, false), Field::new(16, false)],
            spare: Field::new(0, false),
            toasts: Vec::new(),
            copied: None,
            again: None,
            later: Vec::new(),
            share_with: None,
            talk_to: None,
            side: false,
            sure: false,
            exit: false,
            shift: false,
            symbols: false,
            heard: Vec::new(),
            pictures: HashMap::new(),
            graph: VecDeque::new(),
            unread: 0,
            hovering: 0,
            overall: None,
            clock: 0.0,
            size: Vec2::new(1280.0, 720.0),
            calls: false,
            rumble: None,
            typed: -99.0,
            next: 1,
        }
    }
}

impl Desk {
    pub fn field(&mut self, id: FieldId) -> &mut Field {
        match id {
            FieldId::Join => &mut self.fields[0],
            FieldId::Chat => &mut self.fields[1],
            FieldId::Search => &mut self.fields[2],
            FieldId::Name => &mut self.fields[3],
            FieldId::Browse => match self.overs.iter_mut().rev().find_map(|o| if let Over::Browse(b) = o { Some(&mut b.search) } else { None }) {
                Some(search) => search,
                None => &mut self.spare,
            },
        }
    }

    pub fn words(&self, id: FieldId) -> &Field {
        match id {
            FieldId::Join => &self.fields[0],
            FieldId::Chat => &self.fields[1],
            FieldId::Search => &self.fields[2],
            FieldId::Name => &self.fields[3],
            FieldId::Browse => self.overs.iter().rev().find_map(|o| if let Over::Browse(b) = o { Some(&b.search) } else { None }).unwrap_or(&self.spare),
        }
    }

    pub fn browser(&mut self) -> Option<&mut Browser> {
        if let Some(Over::Browse(b)) = self.overs.last_mut() { Some(b) } else { None }
    }

    /// The field the letters on the screen go to.
    pub fn keys_field(&self) -> Option<FieldId> {
        if let Some(Over::Keys(field)) = self.overs.last() { Some(*field) } else { None }
    }

    pub fn is_in(&self) -> bool {
        self.view.phase == Phase::In
    }

    /// Wide enough for files and chat side by side.
    pub fn is_wide(&self) -> bool {
        self.size.x >= 940.0
    }

    pub fn hear(&mut self, fx: Fx) {
        if !self.heard.contains(&fx) {
            self.heard.push(fx);
        }
    }

    pub fn over(&mut self, over: Over) {
        self.was.push(self.focus.take());
        if !matches!(over, Over::Keys(_)) {
            self.typing = None;
        }
        (self.shift, self.symbols) = (false, false);
        self.overs.push(over);
        self.hear(Fx::Press);
    }

    pub fn close(&mut self) {
        if self.overs.pop().is_some() {
            self.focus = self.was.pop().flatten();
            self.typing = None;
        }
    }

    pub fn close_details(&mut self, id: FileId) {
        if matches!(self.overs.last(), Some(Over::File(open)) if *open == id) {
            self.close();
        }
    }

    pub fn ask(&mut self, title: &str, text: impl Into<String>, yes: &str, then: Act) {
        self.over(Over::Ask(question(title, text, yes, then)));
    }

    pub fn toast(&mut self, fx: Fx, text: impl Into<String>) {
        let color = match fx {
            Fx::Deny | Fx::Trouble => crate::draw::hue::RED,
            Fx::Nudge | Fx::Knock => crate::draw::hue::AMBER,
            _ => crate::draw::hue::AQUA,
        };
        self.hear(fx);
        let text = text.into();
        // The same again only stays longer.
        if let Some(same) = self.toasts.iter_mut().find(|t| t.text == text) {
            same.left = TOAST;
            return;
        }
        self.next += 1;
        self.toasts.push(Toast { id: self.next, text, color, left: TOAST, many: None });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    /// Like [`Self::toast`], for what often comes many at a time: `first` for one of them, `rest`
    /// for all of them, with their number in place of `#`.
    fn toasts_for(&mut self, fx: Fx, first: String, rest: &str) {
        if let Some(t) = self.toasts.iter_mut().find(|t| t.many.as_ref().is_some_and(|m| m.0 == rest)) {
            let n = t.many.as_ref().map_or(1, |m| m.1) + 1;
            (t.text, t.many, t.left) = (rest.replace('#', &n.to_string()), Some((rest.into(), n)), TOAST);
            self.hear(fx);
            return;
        }
        self.toast(fx, first);
        if let Some(t) = self.toasts.last_mut() {
            t.many = Some((rest.into(), 1));
        }
    }

    pub fn copy(&mut self, text: &str, said: &str) {
        if clip::copy(text) {
            self.toast(Fx::Copied, said);
        } else {
            self.toast(Fx::Deny, "The clipboard cannot be reached.");
        }
    }

    pub fn name_of(&self, id: PeerId) -> String {
        self.view.people.iter().find(|p| p.id == id).map_or_else(|| "Someone".into(), |p| p.name.clone())
    }

    /// Downloads under way.
    pub fn busy(&self) -> usize {
        self.view.cards.iter().filter(|c| matches!(c.state, State::Getting(_) | State::Waiting(_))).count()
    }

    /// Something was typed there: friends see that we are writing.
    pub fn touched(&mut self, field: FieldId) {
        if field == FieldId::Chat && self.talk_to.is_none() && self.clock - self.typed > 1.5 {
            self.typed = self.clock;
            if let Some(engine) = &self.engine {
                engine.tell(Cmd::Typing);
            }
        }
    }

    /// Takes in what happened since the last frame.
    pub fn catch_up(&mut self, options: &mut Options, dt: f32) {
        self.clock += dt;
        self.toasts.retain_mut(|t| {
            t.left -= dt;
            t.left > 0.0
        });
        let Some(engine) = &self.engine else { return };
        let (view, events) = (engine.view(), engine.events());
        let before = std::mem::replace(&mut self.view, view);
        let was_busy = before.cards.iter().filter(|c| matches!(c.state, State::Getting(_) | State::Waiting(_))).count();
        for event in events {
            self.happened(event, options);
        }
        if before.phase != self.view.phase
            && let Phase::Failed(why) = &self.view.phase
        {
            let why = why.clone();
            self.toast(Fx::Trouble, why);
        }
        // A room from before that nobody is in any more is opened again.
        if let (Phase::Looking(seconds), Some(code)) = (&self.view.phase, &self.again)
            && *seconds >= AGAIN
        {
            let code = code.clone();
            self.again = None;
            if let Some(engine) = &self.engine {
                engine.tell(Cmd::Open(Some(code)));
            }
            self.toast(Fx::Enter, "Nobody was there, so you opened it again. The code is the same.");
        }
        if !self.is_in() && before.phase == Phase::In {
            (self.share_with, self.talk_to, self.unread, self.side) = (None, None, 0, false);
            self.graph.clear();
            self.pictures.clear();
            for field in [FieldId::Chat, FieldId::Search] {
                self.field(field).clear();
            }
        }
        // What windows are about may be gone.
        let gone = match self.overs.last() {
            Some(Over::File(id)) => !self.view.cards.iter().any(|c| c.offer.id == *id),
            Some(Over::Person(id)) => !self.view.people.iter().any(|p| p.id == *id),
            _ => false,
        };
        if gone {
            self.close();
        }
        for to in [&mut self.share_with, &mut self.talk_to] {
            if to.is_some_and(|id| !self.view.people.iter().any(|p| p.id == id)) {
                *to = None;
            }
        }
        if self.is_in() && !self.later.is_empty() {
            let files = std::mem::take(&mut self.later);
            crate::act::share(self, files);
        }
        let (mut sum, mut all, mut count) = (0.0, 0.0, 0);
        for card in &self.view.cards {
            if let State::Getting(done) | State::Waiting(done) = card.state {
                let size = card.offer.size.max(1) as f64;
                (sum, all, count) = (sum + size * done as f64, all + size, count + 1);
            }
        }
        self.overall = (count > 0).then(|| ((sum / all) as f32, count));
        if was_busy > 1 && count == 0 && self.view.cards.iter().any(|c| matches!(c.state, State::Done(_))) {
            self.toast(Fx::AllDone, "Everything has arrived.");
        }
    }

    fn happened(&mut self, event: Event, options: &mut Options) {
        match event {
            Event::Entered => {
                self.hear(Fx::Enter);
                self.again = None;
                self.field(FieldId::Join).clear();
                self.typing = None;
                self.focus = None;
                self.remember(options);
            }
            Event::Joined(name) => {
                self.toast(Fx::Joined, format!("{name} came in."));
                self.rumble = Some((0.4, 0.12));
                self.remember(options);
                self.calls = true;
            }
            Event::Left(name) => self.toast(Fx::Left, format!("{name} left.")),
            Event::Offered { name, by } => {
                self.toasts_for(Fx::Offered, format!("{by} shared {name}"), &format!("{by} shared # things"));
                self.calls = true;
            }
            Event::Shared(_) => {}
            Event::Done { name, .. } => {
                self.toasts_for(Fx::Done, format!("{name} is here."), "# downloads are here.");
                self.rumble = Some((0.6, 0.18));
                self.calls = true;
            }
            Event::Trouble(why) => self.toast(Fx::Trouble, why),
            Event::Said { by, text } => {
                self.hear(Fx::Said);
                self.calls = true;
                if !self.is_wide() && !self.side {
                    self.unread += 1;
                    let short: String = text.chars().take(60).collect();
                    self.toast(Fx::Said, format!("{by}: {short}"));
                }
            }
            Event::Nudged(by) => {
                self.toast(Fx::Nudge, format!("{by} nudged you."));
                self.rumble = Some((1.0, 0.35));
                self.calls = true;
            }
            Event::Knocked(name) => {
                self.hear(Fx::Knock);
                self.toast(Fx::Knock, format!("{name} is knocking."));
                self.rumble = Some((0.7, 0.25));
                self.calls = true;
            }
        }
    }

    fn remember(&self, options: &mut Options) {
        if let Some(code) = &self.view.code {
            let with: Vec<&str> = self.view.people.iter().skip(1).map(|p| p.name.as_str()).collect();
            options.visit(code, &with.join(", "));
        }
    }

    /// Twice a second: a point for the graph.
    pub fn plot(&mut self) {
        if self.is_in() {
            self.graph.push_back((self.view.down, self.view.up));
            if self.graph.len() > GRAPH {
                self.graph.pop_front();
            }
        }
    }

    /// Whether the clipboard has a code in it.
    pub fn look_at_clipboard(&mut self) {
        self.copied = clip::text().filter(|t| t.len() < 4_000).and_then(|t| {
            let code = Target::read(&t)?.code;
            Some((t, code))
        });
    }

    pub fn picture(&mut self, id: FileId, bytes: &[u8], images: &mut Assets<Image>) -> Option<Handle<Image>> {
        self.pictures
            .entry(id)
            .or_insert_with(|| {
                let (w, h, pixels) = thumb::open(bytes)?;
                Some(images.add(Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, pixels, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)))
            })
            .clone()
    }

    /// What the window is called now, so it can be watched from the taskbar.
    pub fn title(&self) -> String {
        match self.overall {
            Some((done, _)) => format!("{:.0}%  {}  Sluice", done * 100.0, plain::speed(self.view.down)),
            None => "Sluice".into(),
        }
    }
}
