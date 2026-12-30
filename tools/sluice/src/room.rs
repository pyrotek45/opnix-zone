//! The room: files on the left, talk on the right, people along the top.

use crate::{
    act::{Act, heart_of},
    desk::{Desk, FieldId},
    draw::{Area, Areas, El, bar, bold, col, el, hue, icon, row, space, text},
    engine::{
        disk,
        room::{Card, Person, State, Way},
        words::Line,
    },
    face::{self, icon as sign},
    kit::{Tone, big, button, called, dot, face_of, field, hint, ring},
    options::{Options, Order},
    plain,
};
use bevy::prelude::*;
use oz_net::doorway::Reach;

pub const CHAT: f32 = 350.0;
/// A row of the list with the gap below it.
const ROW: f32 = 74.0;
const GAP: f32 = 8.0;

pub fn screen(desk: &mut Desk, options: &Options, areas: &Areas, images: &mut Assets<Image>) -> El {
    let wide = desk.is_wide();
    let body = row().full().grow().gap(14.0).node(|n| n.align_items = AlignItems::Stretch);
    let body = if wide {
        let files = files(desk, options, areas, images);
        body.kid(files).kid(chat(desk).wide(CHAT))
    } else if desk.side {
        body.kid(chat(desk).grow())
    } else {
        let files = files(desk, options, areas, images);
        body.kid(files)
    };
    col().full().tall().pad(16.0, 14.0).gap(12.0).kid(top(desk)).maybe((!wide).then(|| tabs(desk))).kid(body).kid(foot(desk))
}

fn top(desk: &Desk) -> El {
    let act = Act::CopyCode;
    let code = desk.view.code.as_ref().map(|c| c.pretty()).unwrap_or_default();
    let lit = desk.lit(&act);
    let reach = match desk.view.reach {
        _ if desk.view.locked => ("Locked", hue::AMBER),
        Reach::Anywhere => ("Friends anywhere can join", hue::GREEN),
        Reach::Asking => ("Getting ready for friends", hue::SOFT),
        Reach::Strict => ("Strict router: some cannot join", hue::AMBER),
        Reach::Unanswered => ("Not findable: send an invite", hue::AMBER),
        Reach::Near => ("Friends on this network can join", hue::SOFT),
    };
    let plate = ring(
        row().gap(12.0).pad(16.0, 0.0).high(56.0).round(15.0).back(if lit { hue::LIFTED } else { hue::PANEL }).kid(
            col().kid(bold(code, 24.0, hue::INK)).kid(row().gap(6.0).kid(el().wide(7.0).high(7.0).round(4.0).back(reach.1)).kid(text(reach.0, 12.0, hue::SOFT))),
        ),
        desk,
        &act,
        hue::EDGE,
    )
    .kid(icon(sign::COPY, 19.0, if lit { hue::AQUA } else { hue::DIM }))
    .act(act);
    // Whoever does not fit is in the number at the end.
    let room = if desk.is_wide() { (desk.size.x - 640.0) / 128.0 } else { (desk.size.x - 460.0) / 50.0 }.max(1.0) as usize;
    let people = desk.view.people.iter().take(room).map(|p| person(desk, p));
    let more = desk.view.people.len().saturating_sub(room);
    row()
        .full()
        .gap(10.0)
        .kid(plate)
        .kid(dot(desk, sign::LINK, Act::CopyInvite, Tone::Plain))
        .kid(dot(desk, if desk.view.locked { sign::LOCK } else { sign::UNLOCK }, Act::Lock, Tone::Plain))
        .kid(row().grow().gap(8.0).pad(3.0, 3.0).clip().kids(people).maybe((more > 0).then(|| bold(format!("+{more}"), 15.0, hue::SOFT))))
        .kid(dot(desk, sign::TUNE, Act::Settings, Tone::Plain))
        .kid(button(desk, None, "Leave", Act::LeaveRoom, Tone::Plain))
}

pub fn way_of(desk: &Desk, p: &Person) -> (String, Color) {
    match p.way {
        Way::Me => ("you".into(), hue::DIM),
        Way::Near => ("same network".into(), hue::GREEN),
        Way::Far => (format!("{} ms", p.ping), if p.ping < 120 { hue::GREEN } else { hue::AMBER }),
        Way::Through(by) => (format!("through {}", face::fit(&desk.name_of(by), 11.5, false, 70.0)), hue::AMBER),
        Way::Lost => ("lost, looking".into(), hue::RED),
    }
}

fn person(desk: &Desk, p: &Person) -> El {
    let act = Act::Person(p.id);
    let (way, color) = way_of(desk, p);
    let status = if p.typing { ("typing...".to_string(), hue::AQUA) } else if p.up + p.down > 1_000.0 && p.way != Way::Me { (plain::speed(p.up + p.down), hue::AQUA) } else { (way, color) };
    let wide = desk.is_wide();
    let e = row()
        .gap(9.0)
        .pad(if wide { 8.0 } else { 6.0 }, 0.0)
        .high(44.0)
        .round(13.0)
        .key(p.id)
        .rises()
        .back(if desk.lit(&act) { hue::LIFTED } else { hue::PANEL })
        .kid(face_of(&p.name, p.color, 28.0))
        // (In a narrow window the face has to do; its edge says how they are doing.)
        .maybe(wide.then(|| col().kid(bold(face::fit(&p.name, 14.0, true, 92.0), 14.0, hue::INK)).kid(text(status.0, 11.5, status.1))))
        .node(|n| n.padding.right = Val::Px(if wide { 13.0 } else { 6.0 }));
    ring(e, desk, &act, if wide { hue::EDGE } else { status.1.with_alpha(0.6) }).act(act)
}

fn tabs(desk: &Desk) -> El {
    let tab = |label: String, chat: bool| {
        let act = Act::Side(chat);
        button(desk, Some(if chat { sign::CHAT } else { sign::FILE }), &label, act, if desk.side == chat { Tone::Main } else { Tone::Plain }).grow()
    };
    let new = if desk.unread > 0 { format!("Chat ({})", desk.unread) } else { "Chat".into() };
    row().full().gap(8.0).kid(tab(format!("Files ({})", desk.view.cards.len()), false)).kid(tab(new, true))
}

/// The files on show, in order.
pub fn sorted<'a>(desk: &'a Desk, options: &Options) -> Vec<&'a Card> {
    let words = desk.words(FieldId::Search).text.to_lowercase();
    let mut all: Vec<&Card> = desk.view.cards.iter().filter(|c| words.is_empty() || c.offer.name.to_lowercase().contains(&words) || c.offer.by.to_lowercase().contains(&words)).collect();
    match options.order {
        // (They come in the order they were shared.)
        Order::Newest => all.reverse(),
        Order::Name => all.sort_by_cached_key(|c| c.offer.name.to_lowercase()),
        Order::Largest => all.sort_by_key(|c| std::cmp::Reverse(c.offer.size)),
        Order::Kind => all.sort_by_cached_key(|c| (kind(&c.offer.name, c.offer.folder), c.offer.name.to_lowercase())),
    }
    all
}

fn files(desk: &mut Desk, options: &Options, areas: &Areas, images: &mut Assets<Image>) -> El {
    // Pictures first, since they need the desk to themselves.
    let (at, high) = areas.0.get(&Area::Files).map_or((0.0, 800.0), |a| (a.0, a.1));
    let shown: Vec<Card> = sorted(desk, options).into_iter().cloned().collect();
    let first = ((at / ROW).floor() as usize).saturating_sub(3).min(shown.len());
    let last = (first + (high / ROW).ceil() as usize + 7).min(shown.len());
    let wide = desk.size.x - 32.0 - if desk.is_wide() { CHAT + 14.0 } else { 0.0 };
    let now = disk::now();
    let mut rows = Vec::with_capacity(last - first);
    for card in &shown[first..last] {
        let picture = if card.offer.thumb.is_empty() { None } else { desk.picture(card.offer.id, &card.offer.thumb, images) };
        rows.push(file(desk, card, picture, wide, now));
    }
    let desk = &*desk;
    let count = |f: fn(&State) -> bool| desk.view.cards.iter().filter(|c| f(&c.state)).count();
    let new: u64 = desk.view.cards.iter().filter(|c| matches!(c.state, State::New | State::Paused(_) | State::Failed(_))).map(|c| c.offer.size).sum();
    let wanted = count(|s| matches!(s, State::New | State::Paused(_) | State::Failed(_)));
    let busy = desk.busy();
    let done = count(|s| matches!(s, State::Done(_)));
    let only = desk.share_with.map(|id| {
        row().gap(8.0).pad(12.0, 5.0).round(10.0).back(hue::AMBER.with_alpha(0.16)).kid(text(format!("What you add goes only to {}", desk.name_of(id)), 14.0, hue::AMBER)).kid(button(desk, None, "Share with everyone", Act::ShareWith(None), Tone::Plain).high(30.0))
    });
    let bar_ = row()
        .full()
        .gap(9.0)
        .kid(button(desk, Some(sign::PLUS), "Add files", Act::AddFiles, Tone::Main))
        .maybe((wanted > 0).then(|| button(desk, Some(sign::DOWN), &format!("Get all, {}", plain::size(new)), Act::GetAll, Tone::Plain)))
        .maybe((busy > 0).then(|| button(desk, Some(sign::PAUSE), if wide > 640.0 { "Pause all" } else { "" }, Act::PauseAll, Tone::Plain)))
        .maybe((done > 0 && busy == 0 && wanted == 0).then(|| button(desk, Some(sign::CHECK), "Clear done", Act::ClearDone, Tone::Plain)))
        .kid(space())
        .maybe((desk.view.cards.len() > 1).then(|| button(desk, Some(sign::SORT), if wide > 760.0 { options.order.name() } else { "" }, Act::Sort, Tone::Quiet)))
        .maybe((desk.view.cards.len() > 5 || !desk.words(FieldId::Search).is_empty()).then(|| field(desk, FieldId::Search, "Search", 15.0, 170.0)));
    let empty = desk.view.cards.is_empty();
    let list = if empty {
        nothing(desk)
    } else if shown.is_empty() {
        el().full().grow().centre().kid(text("Nothing here is called that.", 16.0, hue::DIM))
    } else {
        let gap = |rows: usize| el().full().high(rows as f32 * ROW);
        col().full().grow().scrolls(Area::Files).pad(3.0, 3.0).kid(gap(first)).kids(rows).kid(gap(shown.len() - last))
    };
    let preparing = (desk.view.preparing > 0).then(|| text(format!("Getting {} ready...", plain::count(desk.view.preparing, "file", "files")), 14.0, hue::SOFT));
    col().grow().gap(10.0).kid(bar_).maybe(only).maybe(preparing).kid(list).maybe(total(desk))
}

fn nothing(desk: &Desk) -> El {
    let alone = desk.view.people.len() < 2;
    let steps = if alone { "Send the code at the top to your friends. Everything you add is there for them when they come in." } else { "Everyone in the room can add files, and have everything that is here." };
    let inner = col()
        .gap(16.0)
        .node(|n| {
            n.align_items = AlignItems::Center;
            n.max_width = Val::Px(460.0);
        })
        .kid(icon(sign::DOWN, 56.0, hue::AQUA))
        .kid(bold(if desk.drops { "Drop files or folders here" } else { "Pick files, or paste them with Ctrl V" }, 26.0, hue::INK))
        .kid(text(steps, 16.0, hue::SOFT).wraps().centre())
        .kid(row().gap(10.0).kid(big(desk, sign::FOLDER, "Pick files", Act::AddFiles, Tone::Plain)).maybe(alone.then(|| big(desk, sign::COPY, "Copy the code", Act::CopyCode, Tone::Plain))));
    el().full().grow().round(20.0).back(hue::PANEL.with_alpha(0.55)).edge(hue::EDGE).centre().pad(20.0, 20.0).kid(inner)
}

/// How far everything is, and the last minute as a picture.
fn total(desk: &Desk) -> Option<El> {
    let moving = desk.view.down + desk.view.up > 2_000.0;
    if desk.overall.is_none() && !moving {
        return None;
    }
    let most = desk.graph.iter().fold(50_000.0f32, |m, (d, u)| m.max(*d).max(*u));
    let bars = row().gap(1.5).high(34.0).node(|n| n.align_items = AlignItems::FlexEnd).kids(desk.graph.iter().map(|(d, u)| {
        let one = |v: f32, c: Color| el().wide(1.7).high((v / most * 34.0).max(1.0)).back(c);
        row().node(|n| n.align_items = AlignItems::FlexEnd).kid(one(*d, hue::AQUA)).kid(one(*u, hue::BLUE))
    }));
    let speed = |which: char, v: f32, c: Color| row().gap(5.0).wide(112.0).kid(icon(which, 15.0, c)).kid(bold(plain::speed(v), 14.5, hue::INK));
    let left = desk.view.cards.iter().filter(|c| matches!(c.state, State::Getting(_))).map(|c| if c.left.is_finite() { c.left } else { 0.0 }).fold(0.0, f32::max);
    let progress = desk.overall.map(|(done, count)| {
        col().grow().gap(6.0).kid(row().full().kid(text(format!("{}, {:.0} %", plain::count(count, "file", "files"), done * 100.0), 13.5, hue::SOFT)).kid(space()).kid(text(if left > 0.0 { format!("{} left", plain::time(left)) } else { String::new() }, 13.5, hue::SOFT))).kid(bar(done, hue::AQUA, 7.0))
    });
    Some(row().full().gap(16.0).pad(16.0, 9.0).round(14.0).back(hue::PANEL).edge(hue::EDGE).kid(speed(sign::DOWN, desk.view.down, hue::AQUA)).kid(speed(sign::UP, desk.view.up, hue::BLUE)).kid(progress.unwrap_or_else(space)).maybe((desk.size.x > 1_100.0).then_some(bars)))
}

/// What sort of thing a name stands for, as a sign.
pub fn kind(name: &str, folder: bool) -> char {
    if folder {
        return sign::FOLDER;
    }
    let ending = name.rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase());
    let is = |all: &str| all.split(' ').any(|e| e == ending);
    if is("png jpg jpeg gif bmp webp svg tif tiff heic avif psd kra xcf raw") {
        sign::PICTURE
    } else if is("mp3 wav flac ogg opus m4a aac wma mid midi aiff") {
        sign::MUSIC
    } else if is("mp4 mkv webm mov avi m4v wmv mpg mpeg") {
        sign::FILM
    } else if is("zip rar 7z tar gz xz zst bz2 iso tgz cab") {
        sign::BOX
    } else if is("rs py js ts c h cpp hpp cs java go lua html css json toml yaml yml xml sql") {
        sign::CODE
    } else if is("exe msi appimage sh bat cmd deb rpm dmg jar apk com scr ps1") {
        sign::APP
    } else if is("txt md pdf doc docx odt rtf epub csv xls xlsx ods ppt pptx log") {
        sign::TEXT
    } else {
        sign::FILE
    }
}

pub fn tint(which: char) -> Color {
    match which {
        sign::FOLDER => hue::AMBER,
        sign::PICTURE => hue::PINK,
        sign::MUSIC => hue::GREEN,
        sign::FILM => Color::srgb(0.70, 0.55, 1.0),
        sign::BOX => Color::srgb(1.0, 0.62, 0.42),
        sign::CODE => hue::BLUE,
        sign::APP => hue::RED,
        _ => hue::SOFT,
    }
}

pub fn preview(card: &Card, picture: Option<Handle<Image>>, size: f32) -> El {
    let which = kind(&card.offer.name, card.offer.folder);
    let frame = el().wide(size).high(size).round(size * 0.22).back(tint(which).with_alpha(0.13)).centre().clip();
    match picture {
        Some(picture) => {
            let mut e = el().node(|n| {
                n.max_width = Val::Percent(100.0);
                n.max_height = Val::Percent(100.0);
                n.border_radius = BorderRadius::all(Val::Px(size * 0.12));
            });
            e.picture = Some(picture);
            frame.kid(e)
        }
        None => frame.kid(icon(which, size * 0.48, tint(which))),
    }
}

fn file(desk: &Desk, card: &Card, picture: Option<Handle<Image>>, wide: f32, now: u64) -> El {
    let (id, o) = (card.offer.id, &card.offer);
    let act = Act::File(id);
    let (loved, mine) = desk.view.hearts.get(&heart_of(id)).copied().unwrap_or_default();
    let about = {
        let mut parts = vec![plain::size(o.size)];
        if o.folder {
            parts.push(if o.files == 0 { "empty".into() } else { plain::count(o.files as usize, "file", "files") });
        }
        parts.push(if card.state == State::Mine { "yours".into() } else { format!("from {}", face::fit(&o.by, 13.0, false, 110.0)) });
        if o.private {
            parts.push(if card.state == State::Mine { "only for one".into() } else { "only for you".into() });
        }
        if card.sources > 1 {
            parts.push(format!("{} have it", card.sources));
        }
        parts.push(plain::ago(o.at, now));
        parts.join("  ·  ")
    };
    let running = |done: f32, say: String, color: Color| {
        col().full().gap(5.0).kid(row().full().kid(text(say, 13.0, color)).kid(space()).kid(text(format!("{:.0} %", (done * 100.0).floor()), 13.0, hue::SOFT))).kid(bar(done, color, 6.0))
    };
    let second = match &card.state {
        State::Getting(done) => {
            let left = if card.left.is_finite() { format!(", {} left", plain::time(card.left)) } else { String::new() };
            running(*done, if card.speed > 0.0 { format!("{}{left}", plain::speed(card.speed)) } else { "Starting...".into() }, hue::AQUA)
        }
        State::Waiting(done) => running(*done, "Waiting for someone who has it".into(), hue::AMBER),
        State::Paused(done) => running(*done, "Paused".into(), hue::DIM),
        State::Failed(why) => text(why.clone(), 13.0, hue::RED),
        State::Done(_) => row().gap(6.0).kid(icon(sign::CHECK, 13.0, hue::GREEN)).kid(text(about.clone(), 13.0, hue::SOFT)),
        State::Mine if card.sent > 0.005 => text(format!("{about}  ·  sent {}", match card.sent { s if s < 0.95 => format!("{:.0} %", s * 100.0), s if s < 1.05 => "once".into(), s => format!("{s:.1} times") }), 13.0, hue::SOFT),
        _ => text(about.clone(), 13.0, hue::SOFT),
    };
    let does = |which: char, act: Act, tone: Tone| dot(desk, which, act, tone);
    let ends = row().gap(4.0).kid(
        row()
            .gap(0.0)
            .kid(dot(desk, if mine { sign::LOVED } else { sign::HEART }, Act::Heart(heart_of(id)), Tone::Quiet))
            .maybe((loved > 0).then(|| el().wide(16.0).kid(bold(loved.to_string(), 13.0, hue::PINK)))),
    );
    let ends = match &card.state {
        State::Mine => ends.kid(does(sign::CLOSE, Act::Unshare(id), Tone::Quiet)),
        State::New => ends.kid(does(sign::DOWN, Act::Get(id), Tone::Main)),
        State::Getting(_) | State::Waiting(_) => ends.kid(does(sign::PAUSE, Act::Pause(id), Tone::Plain)).kid(does(sign::CLOSE, Act::Cancel(id), Tone::Quiet)),
        State::Paused(_) => ends.kid(does(sign::PLAY, Act::Get(id), Tone::Main)).kid(does(sign::CLOSE, Act::Cancel(id), Tone::Quiet)),
        State::Failed(_) => ends.kid(does(sign::AGAIN, Act::Get(id), Tone::Main)).kid(does(sign::CLOSE, Act::Cancel(id), Tone::Quiet)),
        State::Done(_) => ends.kid(does(sign::OPEN, Act::Open(id), Tone::Plain)).kid(does(sign::FOLDER, Act::Folder(id), Tone::Plain)),
    };
    let ends = ends.kid(does(sign::MORE, Act::Details(id), Tone::Quiet));
    let lit = desk.lit(&act);
    let key = u64::from_le_bytes(o.id.0[..8].try_into().unwrap_or_default());
    let e = row()
        .full()
        .high(ROW - GAP)
        .gap(13.0)
        .pad(11.0, 0.0)
        .round(14.0)
        .back(if lit { hue::LIFTED } else { hue::PANEL })
        .key(key)
        .rises()
        .node(|n| n.margin.bottom = Val::Px(GAP))
        .kid(preview(card, picture, 44.0))
        .kid(col().grow().gap(3.0).clip().kid(bold(face::fit(&o.name, 16.0, true, (wide - 310.0).max(90.0)), 16.0, hue::INK)).kid(second))
        .kid(ends);
    ring(e, desk, &act, hue::EDGE).act(act)
}

fn chat(desk: &Desk) -> El {
    let mut last: Option<(u64, u64)> = None;
    let lines = desk.view.chat.iter().skip(desk.view.chat.len().saturating_sub(120)).map(|line| {
        // Several in a row by the same one stand together.
        let goes_on = last.is_some_and(|(from, at)| from == line.from && line.at.saturating_sub(at) < 120_000);
        last = Some((line.from, line.at));
        said(desk, line, goes_on)
    });
    let lines: Vec<El> = lines.collect();
    let typing: Vec<&str> = desk.view.people.iter().filter(|p| p.typing).map(|p| p.name.as_str()).collect();
    let typing = match typing.as_slice() {
        [] => String::new(),
        [one] => format!("{one} is typing..."),
        [one, two] => format!("{one} and {two} are typing..."),
        _ => "Several are typing...".into(),
    };
    let list = if lines.is_empty() {
        el().full().grow().centre().pad(20.0, 0.0).kid(text("Say hello. What is written here stays between the people in the room.", 14.5, hue::DIM).wraps().centre())
    } else {
        col().full().grow().scrolls(Area::Chat).pad(4.0, 4.0).kid(space()).kids(lines)
    };
    let only = desk.talk_to.map(|id| {
        row().full().gap(8.0).pad(10.0, 4.0).round(9.0).back(hue::AMBER.with_alpha(0.16)).kid(row().grow().clip().kid(text(format!("Only {} sees this", face::fit(&desk.name_of(id), 13.5, false, 120.0)), 13.5, hue::AMBER))).kid(dot(desk, sign::CLOSE, Act::TalkTo(None), Tone::Quiet).wide(26.0).high(26.0))
    });
    let input = row().full().gap(8.0).kid(field(desk, FieldId::Chat, "Write something", 15.5, 0.0).node(|n| n.max_height = Val::Px(150.0))).kid(dot(desk, sign::SEND, Act::Send, if desk.words(FieldId::Chat).is_empty() { Tone::Plain } else { Tone::Main }).high(40.0).wide(42.0));
    col().round(18.0).pad(12.0, 12.0).gap(8.0).back(hue::PANEL).edge(hue::EDGE).kid(list).maybe((!typing.is_empty()).then(|| text(typing, 12.5, hue::AQUA))).maybe(only).kid(input)
}

fn said(desk: &Desk, line: &Line, goes_on: bool) -> El {
    let me = desk.view.people.first().is_some_and(|m| m.id == line.from);
    let act = Act::CopyLine(line.id);
    let heart = Act::Heart(line.id as u128);
    let (loved, mine) = desk.view.hearts.get(&(line.id as u128)).copied().unwrap_or_default();
    let color = hue::person(line.color);
    let head = (!goes_on).then(|| row().gap(7.0).kid(bold(line.by.clone(), 13.0, color)).kid(text(plain::ago(line.at / 1000, disk::now()), 11.5, hue::DIM)).maybe(line.private.then(|| text("only between you two", 11.5, hue::AMBER))));
    let near = desk.lit(&act) || desk.lit(&heart);
    let bubble = col()
        .pad(12.0, 7.0)
        .round(13.0)
        .back(if desk.lit(&act) { hue::LIFTED } else if me { Color::srgba(0.09, 0.27, 0.32, 0.95) } else { hue::RAISED })
        .node(|n| {
            n.flex_shrink = 1.0;
            n.min_width = Val::Px(0.0);
        })
        .kid(text(line.text.clone(), 15.0, hue::INK).wraps());
    let love = {
        let shown = loved > 0 || near;
        let ink = if !shown { hue::PINK.with_alpha(0.0) } else if mine || desk.lit(&heart) { hue::PINK } else { hue::DIM };
        let e = row().gap(3.0).high(26.0).pad(5.0, 0.0).round(8.0).kid(icon(if mine { sign::LOVED } else { sign::HEART }, 14.0, ink)).maybe((loved > 0).then(|| bold(loved.to_string(), 12.0, hue::PINK)));
        ring(e, desk, &heart, Color::NONE).act(heart)
    };
    let bubble = ring(bubble, desk, &act, Color::NONE).act(act);
    let both = row().full().gap(3.0).node(|n| n.justify_content = if me { JustifyContent::FlexEnd } else { JustifyContent::FlexStart });
    let both = if me { both.kid(love).kid(bubble) } else { both.kid(bubble).kid(love) };
    let links = plain::links(&line.text).into_iter().map(|link| {
        let host = link.split("://").nth(1).and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or_default().to_string();
        button(desk, Some(sign::LINK), &face::fit(&host, 15.0, true, 190.0), Act::Link(link), Tone::Plain).high(30.0)
    });
    col()
        .full()
        .gap(3.0)
        .key(line.id)
        .rises()
        .node(|n| {
            n.margin.top = Val::Px(if goes_on { 3.0 } else { 11.0 });
            n.align_items = if me { AlignItems::FlexEnd } else { AlignItems::FlexStart };
        })
        .maybe(head)
        .kid(both)
        .kids(links)
}

fn foot(desk: &Desk) -> El {
    use GamepadButton as B;
    // What is pointed at says what it does, first of all.
    let says = desk.hover.as_ref().or(desk.focus.as_ref().filter(|_| desk.cursor)).and_then(says);
    let hints = if desk.device.is_pad() {
        row().gap(15.0).kid(hint(called(desk, B::South, ""), "Choose")).kid(hint(called(desk, B::West, ""), "Add files")).kid(hint(called(desk, B::North, ""), "Write")).kid(hint(called(desk, B::RightTrigger, ""), "Files or chat")).kid(hint(called(desk, B::East, ""), "Leave"))
    } else {
        row().gap(15.0).kid(hint("Ctrl V", "Share what you copied")).kid(hint("Ctrl D", "Get all")).kid(hint("F1", "Help"))
    };
    let shows = says.is_none() || desk.size.x > 1_000.0;
    row().full().high(24.0).gap(14.0).pad(4.0, 0.0).kid(row().grow().clip().kid(text(says.unwrap_or_default(), 14.0, hue::SOFT))).maybe(shows.then_some(hints))
}

/// What pressing it does, for signs without words.
pub fn says(act: &Act) -> Option<&'static str> {
    Some(match act {
        Act::CopyCode => "Copy the code",
        Act::CopyInvite => "Copy an invite: the code and the way to you, so it works at once",
        Act::Lock => "Lock or unlock: who may still come in",
        Act::Settings => "Settings",
        Act::Heart(_) => "Give it a heart",
        Act::Get(_) => "Download",
        Act::GetAll => "Download everything that is not here yet",
        Act::Pause(_) | Act::PauseAll => "Pause. It goes on where it stopped",
        Act::Cancel(_) => "Stop, and throw away what has come so far",
        Act::Open(_) => "Open it",
        Act::Folder(_) => "Show it in its folder",
        Act::Unshare(_) => "Take it back: friends can no longer download it",
        Act::Details(_) => "More",
        Act::CopyLine(_) => "Copy what was said",
        Act::Person(_) => "Write to them, send them files, nudge them",
        Act::ClearDone => "Clear the list. The files stay in your download folder",
        Act::Sort => "Sort in another way",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tell_what_things_are() {
        assert_eq!(kind("a.JPG", false), sign::PICTURE);
        assert_eq!(kind("a.tar.gz", false), sign::BOX);
        assert_eq!(kind("README", false), sign::FILE);
        assert_eq!(kind("a.jpg", true), sign::FOLDER);
    }
}
