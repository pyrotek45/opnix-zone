//! What comes over the screen: settings, folders to look through, letters to press, questions.

use crate::{
    act::{Act, heart_of},
    browse::Browser,
    desk::{Desk, FieldId, Over},
    draw::{Area, Areas, El, bold, col, el, hue, icon, row, space, text},
    engine::{disk, room::State, words::FileId},
    face::{self, icon as sign},
    kit::{Tone, button, dialog, dot, face_of, field, hint, ring, stepper, switch},
    options::Options,
    plain,
    room::{kind, preview, tint, way_of},
};
use bevy::prelude::*;

pub fn over(desk: &Desk, what: &Over, options: &Options, areas: &Areas) -> El {
    match what {
        Over::Settings => settings(desk, options),
        Over::Help => help(desk),
        Over::Browse(b) => browse(desk, b, areas),
        Over::Keys(id) => keys(desk, *id),
        Over::File(id) => file(desk, *id),
        Over::Person(id) => person(desk, *id),
        Over::Ask(q) => dialog(
            &q.title,
            480.0,
            desk,
            col().full().gap(20.0).kid(text(q.text.clone(), 16.0, hue::SOFT).wraps()).kid(row().full().gap(10.0).kid(space()).kid(button(desk, None, "No", Act::Back, Tone::Plain).wide(96.0)).kid(button(desk, None, &q.yes, Act::Yes(Box::new(q.then.clone())), Tone::Main).node(|n| n.min_width = Val::Px(110.0)))),
        ),
    }
}

fn settings(desk: &Desk, o: &Options) -> El {
    let head = |t: &str| el().full().node(|n| n.margin.top = Val::Px(8.0)).kid(bold(t, 14.0, hue::AQUA));
    let line = |label: &str, more: &str, right: El| {
        let words = col().grow().kid(bold(label, 15.5, hue::INK)).maybe((!more.is_empty()).then(|| text(more, 13.0, hue::DIM).wraps()));
        row().full().gap(14.0).pad(14.0, 8.0).round(12.0).back(hue::PANEL).kid(words).kid(right).node(|n| n.min_height = Val::Px(50.0))
    };
    let tenth = |v: f32| if v <= 0.0 { "Off".into() } else { format!("{:.0} %", v * 100.0) };
    let colors = row().gap(7.0).kids((0..hue::PEOPLE.len() as u8).map(|n| {
        let act = Act::Color(n);
        let e = el().wide(27.0).high(27.0).round(14.0).back(hue::person(n)).centre().maybe((o.color == n).then(|| icon(sign::CHECK, 14.0, hue::DARK)));
        ring(e, desk, &act, if desk.lit(&act) { hue::INK } else { Color::NONE }).act(act)
    }));
    let auto = match o.auto {
        0 => "Off".to_string(),
        u64::MAX => "Everything".into(),
        most => format!("Up to {}", plain::size(most)),
    };
    let body = col()
        .full()
        .gap(7.0)
        .grow()
        .pad(3.0, 3.0)
        .scrolls(Area::Over)
        .node(|n| {
            n.flex_basis = Val::Auto;
            n.flex_grow = 0.0;
        })
        .kid(head("You"))
        .kid(line("Name", "What friends see.", field(desk, FieldId::Name, "Friend", 16.0, 240.0)))
        .kid(line("Color", "", colors))
        .kid(head("Files"))
        .kid(line("Download folder", &face::fit(&o.downloads.display().to_string(), 13.0, false, 330.0), button(desk, Some(sign::FOLDER), "Change", Act::ChooseFolder, Tone::Plain)))
        .kid(line("Download by itself", "Whatever friends share, up to this size.", stepper(desk, 0, &auto)))
        .kid(line("Upload at most", "Leaves room on the line for others at home.", stepper(desk, 1, &if o.upload == 0 { "As fast as it goes".into() } else { plain::speed(o.upload as f32) })))
        .kid(head("Finding each other"))
        .kid(line("Show my room on this network", "Friends here can knock without a code. You decide who comes in.", switch(desk, 2, o.nearby)))
        .kid(line("Find rooms over the internet", "Uses the open BitTorrent address book and free public servers. They see your address, never files. Without it, use invites.", switch(desk, 3, o.lookup)))
        .kid(head("Sound and picture"))
        .kid(line("Sounds", "", switch(desk, 4, o.sound)))
        .kid(line("Volume", "For all of Opnix Zone.", stepper(desk, 5, &tenth(o.shared.volume))))
        .kid(line("Vibration", "On controllers.", stepper(desk, 6, &tenth(o.rumble))))
        .kid(line("Size of everything", "", stepper(desk, 7, &format!("{} %", o.zoom))))
        .kid(line("Less motion", "Nothing slides or flows.", switch(desk, 8, o.calm)))
        .kid(line("Fullscreen", "F11", switch(desk, 9, o.shared.fullscreen)))
        .kid(line("Wait for the screen", "No torn pictures.", switch(desk, 10, o.shared.vsync)));
    dialog("Settings", 660.0, desk, body)
}

fn help(desk: &Desk) -> El {
    let part = |title: &str, words: &str| col().full().gap(3.0).kid(bold(title, 15.5, hue::AQUA)).kid(text(words, 14.5, hue::SOFT).wraps());
    let keys = [("Ctrl V", "Share copied files, pictures or long texts"), ("Ctrl O", "Pick files"), ("Ctrl D", "Get all"), ("Ctrl F", "Search"), ("Ctrl C", "Copy the code"), ("Ctrl I", "Copy an invite"), ("Shift Enter", "A new line in the chat"), ("F11", "Fullscreen")];
    let keys = el().full().node(|n| n.flex_wrap = FlexWrap::Wrap).gap(9.0).kids(keys.map(|(k, w)| el().wide(300.0).kid(hint(k, w))));
    let body = col()
        .full()
        .gap(13.0)
        .grow()
        .scrolls(Area::Over)
        .node(|n| {
            n.flex_basis = Val::Auto;
            n.flex_grow = 0.0;
        })
        .kid(part("How it works", "One of you opens a room and sends the code. Files go straight from computer to computer, encrypted, and never lie on a server. Whoever has downloaded something helps the others to get it, so more friends make it faster."))
        .kid(part("Coming and going", "A download that stops goes on where it was, even days later. The room lasts as long as someone is in it, and the same code opens it again."))
        .kid(part("It does not connect?", "Try the invite instead of the code: it has your address in it. Some routers and company networks let nobody through; a third friend in the room can then pass things on."))
        .kid(part("Safe?", "Only who has the code or is let in by you gets into a room. Lock it once everyone is there. As everywhere: open only files from people you trust. Programs are never started from here."))
        .kid(keys);
    dialog("Help", 680.0, desk, body)
}

fn browse(desk: &Desk, b: &Browser, areas: &Areas) -> El {
    /// Height of a row, with its gap.
    const ROW: f32 = 40.0;
    let shown = b.shown();
    let high = (desk.size.y - 270.0).clamp(160.0, 470.0);
    let at = areas.0.get(&Area::Over).map_or(0.0, |a| a.0);
    let first = ((at / ROW) as usize).saturating_sub(3).min(shown.len());
    let last = (first + (high / ROW) as usize + 8).min(shown.len());
    let side = desk.size.x > 720.0;
    let wide = 820.0f32.min(desk.size.x - 32.0) - 48.0 - if side { 176.0 } else { 0.0 };
    let rows = shown[first..last].iter().enumerate().map(|(k, e)| {
        let n = first + k;
        let act = Act::Entry(n);
        let marked = b.is_marked(&e.path);
        let which = kind(&e.name, e.folder);
        let tick = Act::Mark(n);
        // A folder can be gone into, and be shared as a whole.
        let mark = (!b.choosing).then(|| {
            let t = el().wide(24.0).high(24.0).round(7.0).back(if marked { hue::AQUA } else if desk.lit(&tick) { hue::LIFTED } else { hue::NIGHT.with_alpha(0.6) }).centre().maybe(marked.then(|| icon(sign::CHECK, 14.0, hue::DARK)));
            ring(t, desk, &tick, hue::EDGE).act(tick.clone())
        });
        let r = row()
            .grow()
            .high(ROW - 4.0)
            .pad(10.0, 0.0)
            .gap(10.0)
            .round(9.0)
            .back(if desk.lit(&act) { hue::LIFTED } else if marked { hue::AQUA.with_alpha(0.14) } else { hue::PANEL.with_alpha(0.5) })
            .kid(icon(which, 17.0, tint(which)))
            .kid(row().grow().clip().kid(text(face::fit(&e.name, 15.0, false, wide - 190.0), 15.0, hue::INK)))
            .kid(text(if e.folder { String::new() } else { plain::size(e.size) }, 13.0, hue::DIM));
        row().full().gap(8.0).high(ROW).key(n as u64 + 1).maybe(mark).kid(ring(r, desk, &act, Color::NONE).act(act))
    });
    let gap = |n: usize| el().full().high(n as f32 * ROW);
    let list = match (&b.trouble, shown.is_empty()) {
        (Some(why), _) => el().full().high(high).centre().kid(text(why.clone(), 15.0, hue::RED)),
        (None, true) => el().full().high(high).centre().kid(text(if b.choosing { "No folders in here." } else { "Nothing in here." }, 15.0, hue::DIM)),
        _ => col().full().high(high).scrolls(Area::Over).pad(2.0, 2.0).kid(gap(first)).kids(rows).kid(gap(shown.len() - last)),
    };
    let places = col().wide(162.0).high(high + 48.0).gap(4.0).pad(2.0, 2.0).scrolls(Area::Places).kids(b.places.iter().enumerate().map(|(n, (name, path))| {
        let act = Act::Place(path.clone());
        let here = b.here == *path;
        let e = row().full().high(34.0).pad(11.0, 0.0).round(9.0).key(n as u64 + 1).back(if desk.lit(&act) { hue::LIFTED } else if here { hue::RAISED } else { hue::RAISED.with_alpha(0.0) }).kid(text(face::fit(name, 14.5, false, 130.0), 14.5, if here { hue::AQUA } else { hue::INK }));
        ring(e, desk, &act, Color::NONE).act(act)
    }));
    let path = face::fit(&b.here.display().to_string(), 14.0, false, wide - 290.0);
    let top = row().full().gap(8.0).kid(dot(desk, sign::BACK, Act::Parent, Tone::Plain)).kid(row().grow().clip().kid(text(path, 14.0, hue::SOFT))).kid(field(desk, FieldId::Browse, "Search", 14.5, 170.0));
    let main = col().grow().gap(10.0).kid(top).kid(list);
    let both = row().full().gap(14.0).node(|n| n.align_items = AlignItems::FlexStart).maybe(side.then_some(places)).kid(main);
    let end = row().full().gap(10.0).kid(button(desk, None, if b.hidden { "Hide hidden ones" } else { "Show hidden ones" }, Act::Hidden, Tone::Quiet));
    let end = if b.choosing {
        end.kid(space()).kid(button(desk, Some(sign::CHECK), "Use this folder", Act::Use, Tone::Main))
    } else {
        let use_ = match b.marked.len() {
            0 => text("Mark files or folders to share", 14.5, hue::DIM),
            n => button(desk, Some(sign::UP), &format!("Share {}", plain::count(n, "thing", "things")), Act::Use, Tone::Main),
        };
        end.kid(button(desk, None, "Mark all", Act::MarkAll, Tone::Quiet)).kid(space()).kid(use_)
    };
    dialog(if b.choosing { "Where should downloads go?" } else { "Share files" }, 820.0, desk, col().full().gap(14.0).kid(both).kid(end))
}

const LETTERS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm,.?"];
const SYMBOLS: [&str; 4] = ["!@#$%&*()_", "+=/\\:;'\"<>", "[]{}|~^`€£", "äöüßéèçñå°"];

fn keys(desk: &Desk, id: FieldId) -> El {
    let title = match id {
        FieldId::Join => "Code",
        FieldId::Chat => "Write",
        FieldId::Name => "Name",
        FieldId::Search | FieldId::Browse => "Search",
    };
    let set = if desk.symbols { SYMBOLS } else { LETTERS };
    let rows = set.into_iter().map(|line| {
        row().gap(7.0).kids(line.chars().map(|c| {
            let act = Act::Key(c);
            let shown = if desk.shift || id == FieldId::Join { c.to_uppercase().to_string() } else { c.to_string() };
            let e = el().wide(56.0).high(46.0).round(10.0).back(if desk.lit(&act) { hue::LIFTED } else { hue::RAISED }).centre().kid(bold(shown, 19.0, hue::INK));
            ring(e, desk, &act, Color::NONE).act(act)
        }))
    });
    let word = |label: &str, act: Act, wide: f32, tone: Tone| button(desk, None, label, act, tone).wide(wide).high(46.0);
    let done = match id {
        FieldId::Chat => "Send",
        FieldId::Join => "Join",
        _ => "Done",
    };
    let last = row()
        .gap(7.0)
        .kid(word("Shift", Act::Shift, 82.0, if desk.shift { Tone::Main } else { Tone::Plain }))
        .kid(word(if desk.symbols { "abc" } else { "#+=" }, Act::Symbols, 70.0, Tone::Plain))
        .kid(word("Space", Act::Key(' '), 166.0, Tone::Plain))
        .kid(word("Paste", Act::PasteHere, 82.0, Tone::Plain))
        .kid(dot(desk, sign::ERASE, Act::Erase, Tone::Plain).wide(74.0).high(46.0))
        .kid(word(done, Act::KeysDone, 118.0, Tone::Main));
    let f = desk.words(id);
    let long = face::width(&f.text, 20.0, false) > 580.0;
    let line = row()
        .full()
        .high(50.0)
        .pad(14.0, 0.0)
        .round(11.0)
        .back(hue::NIGHT)
        .edge(hue::AQUA.with_alpha(0.7))
        .clip()
        .node(|n| n.justify_content = if long { JustifyContent::FlexEnd } else { JustifyContent::FlexStart })
        .kid(text(f.shown(true).replace('\n', " "), 20.0, hue::INK));
    dialog(title, 678.0, desk, col().full().gap(8.0).kid(line).kids(rows).kid(last))
}

fn file(desk: &Desk, id: FileId) -> El {
    let Some(card) = desk.view.cards.iter().find(|c| c.offer.id == id) else { return el() };
    let o = &card.offer;
    let mine = card.state == State::Mine;
    let picture = desk.pictures.get(&id).cloned().flatten();
    let fact = |name: &str, value: String| row().full().gap(10.0).kid(el().wide(92.0).kid(text(name, 14.5, hue::DIM))).kid(row().grow().clip().kid(text(value, 14.5, hue::INK)));
    let what = if o.folder { format!("{}, {}", plain::size(o.size), plain::count(o.files as usize, "file", "files")) } else { plain::size(o.size) };
    let facts = col()
        .grow()
        .gap(6.0)
        .kid(fact("Size", what))
        .kid(fact("From", if mine { "You".into() } else { o.by.clone() }))
        .kid(fact("When", plain::ago(o.at, disk::now())))
        .kid(fact("Can give it", plain::count(card.sources + usize::from(card.place.is_some()), "person", "people")))
        .maybe(o.private.then(|| fact("For", if mine { "One person only".into() } else { "You only".into() })))
        .maybe(card.place.as_ref().map(|p| fact("Where", face::fit(&p.display().to_string(), 14.5, false, 280.0))));
    let (_, loved) = desk.view.hearts.get(&heart_of(id)).copied().unwrap_or_default();
    let wide = |e: El| e.full().node(|n| n.justify_content = JustifyContent::FlexStart);
    let mut all: Vec<El> = Vec::new();
    match &card.state {
        State::New | State::Paused(_) | State::Failed(_) => all.push(button(desk, Some(sign::DOWN), if card.state == State::New { "Download" } else { "Go on" }, Act::Get(id), Tone::Main)),
        State::Getting(_) | State::Waiting(_) => all.push(button(desk, Some(sign::PAUSE), "Pause", Act::Pause(id), Tone::Main)),
        State::Done(_) => all.push(button(desk, Some(sign::OPEN), "Open", Act::Open(id), Tone::Main)),
        State::Mine => {}
    }
    if card.place.is_some() {
        all.push(button(desk, Some(sign::FOLDER), "Show in its folder", Act::Folder(id), Tone::Plain));
    }
    all.push(button(desk, Some(if loved { sign::LOVED } else { sign::HEART }), if loved { "Take the heart back" } else { "Give it a heart" }, Act::Heart(heart_of(id)), Tone::Plain));
    match &card.state {
        State::Mine => all.push(button(desk, Some(sign::CLOSE), "Take it back", Act::Unshare(id), Tone::Danger)),
        State::Getting(_) | State::Waiting(_) | State::Paused(_) | State::Failed(_) => all.push(button(desk, Some(sign::TRASH), "Stop, and throw away what has come", Act::Cancel(id), Tone::Danger)),
        State::New | State::Done(_) => all.push(button(desk, Some(sign::CLOSE), if card.place.is_some() { "Clear from the list" } else { "Hide" }, Act::Hide(id), Tone::Plain)),
    }
    let body = col().full().gap(18.0).kid(row().full().gap(18.0).node(|n| n.align_items = AlignItems::FlexStart).kid(preview(card, picture, 132.0)).kid(facts)).kid(col().full().gap(7.0).kids(all.into_iter().map(wide)));
    dialog(&face::fit(&o.name, 24.0, true, 420.0), 560.0, desk, body)
}

fn person(desk: &Desk, id: u64) -> El {
    let Some(p) = desk.view.people.iter().find(|p| p.id == id) else { return el() };
    let (way, color) = way_of(desk, p);
    let head = row().full().gap(14.0).kid(face_of(&p.name, p.color, 58.0)).kid(col().gap(3.0).kid(text(way, 15.0, color)).kid(text(format!("{} from them, {} to them", plain::speed(p.down), plain::speed(p.up)), 14.0, hue::SOFT)));
    let wide = |e: El| e.full().node(|n| n.justify_content = JustifyContent::FlexStart);
    let all = col()
        .full()
        .gap(7.0)
        .kid(wide(button(desk, Some(sign::UP), "Send files only to them", Act::ShareWith(Some(id)), Tone::Main)))
        .kid(wide(button(desk, Some(sign::CHAT), "Write only to them", Act::TalkTo(Some(id)), Tone::Plain)))
        .kid(wide(button(desk, Some(sign::BELL), "Nudge", Act::Nudge(id), Tone::Plain)));
    dialog(&p.name, 440.0, desk, col().full().gap(18.0).kid(head).kid(all))
}

/// Who knocks at the door. They stand over everything until someone answers.
pub fn door(desk: &Desk) -> Option<El> {
    let who = desk.view.door.first()?;
    let more = desk.view.door.len() - 1;
    let body = col()
        .gap(12.0)
        .pad(20.0, 16.0)
        .round(18.0)
        .back(hue::SOLID)
        .edge(hue::AMBER.with_alpha(0.7))
        .glow(hue::AMBER.with_alpha(0.25))
        .blocks()
        .rises()
        .key(who.id)
        .kid(row().gap(12.0).kid(icon(sign::BELL, 24.0, hue::AMBER)).kid(col().kid(bold(format!("{} is knocking", face::fit(&who.name, 18.0, true, 200.0)), 18.0, hue::INK)).kid(text(if more > 0 { format!("and {more} more after them") } else { "Let them in only if they see these digits:".into() }, 14.0, hue::SOFT))))
        .kid(row().gap(12.0).kid(bold(format!("{:04}", who.check), 34.0, hue::AMBER)).kid(space()).kid(button(desk, None, "No", Act::Door(who.id, false), Tone::Plain)).kid(button(desk, None, "Let them in", Act::Door(who.id, true), Tone::Main)));
    let mut place = el().full().at(Val::ZERO, Val::Px(80.0)).above(30);
    place.node.justify_content = JustifyContent::Center;
    Some(place.kid(body))
}

pub fn toasts(desk: &Desk) -> El {
    let all = desk.toasts.iter().map(|t| {
        let act = Act::Dismiss(t.id);
        let out = t.left < 0.35;
        let f = |c: Color, a: f32| c.with_alpha(if out { 0.0 } else { a });
        row()
            .gap(11.0)
            .pad(16.0, 10.0)
            .round(12.0)
            .back(f(hue::SOLID, 0.98))
            .edge(f(t.color, 0.55))
            .key(t.id)
            .rises()
            .node(|n| n.max_width = Val::Px(430.0))
            .kid(el().wide(9.0).high(9.0).round(5.0).back(f(t.color, 1.0)))
            .kid(text(t.text.clone(), 15.0, f(hue::INK, 1.0)).wraps())
            .act(act)
    });
    let mut e = col().gap(8.0).above(40).kids(all);
    e.node.position_type = PositionType::Absolute;
    // (Beside the chat, not over it.)
    let right = if desk.is_in() && desk.is_wide() { crate::room::CHAT + 42.0 } else { 18.0 };
    (e.node.right, e.node.bottom) = (Val::Px(right), Val::Px(if desk.is_in() { 104.0 } else { 70.0 }));
    e.node.align_items = AlignItems::FlexEnd;
    if !desk.overs.is_empty() {
        // (Windows have their buttons at the bottom right.)
        (e.node.left, e.node.right, e.node.bottom) = (Val::Px(18.0), Val::Auto, Val::Px(18.0));
        e.node.align_items = AlignItems::FlexStart;
    }
    e
}

/// Someone holds files over the window.
pub fn drop(desk: &Desk) -> Option<El> {
    if desk.hovering == 0 {
        return None;
    }
    let to = match (desk.is_in(), desk.share_with) {
        (true, Some(id)) => format!("Only {} can have them", desk.name_of(id)),
        (true, None) => "Everyone in the room can have them".into(),
        _ => "A new room opens with them in it".into(),
    };
    let inner = col().gap(14.0).node(|n| n.align_items = AlignItems::Center).rises().kid(icon(sign::DOWN, 92.0, hue::AQUA)).kid(bold(format!("Let go to share {}", plain::count(desk.hovering, "thing", "things")), 38.0, hue::INK)).kid(text(to, 18.0, hue::SOFT));
    let frame = el().full().tall().round(28.0).edge(hue::AQUA).back(Color::srgba(0.02, 0.10, 0.13, 0.965)).centre().kid(inner).node(|n| n.border = UiRect::all(Val::Px(3.0)));
    Some(el().full().tall().at(Val::ZERO, Val::ZERO).above(50).pad(22.0, 22.0).kid(frame))
}
