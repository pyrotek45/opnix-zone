//! Tests that press everything, everywhere, in any order and with silly numbers. Whatever a
//! player's hands (or a cat) do, the game must neither crash nor spoil a machine or a level.

use crate::{
    bench::{Bench, Tool},
    game::{Act, Dev, Field, Game, Screen, Slide},
    maker::{Make, Maker},
    save::{self, Settings},
};
use bevy::math::{IVec3, Vec3, vec3};
use oz_brick::{build::Build, control::{Ctl, Pad}, level::Sport, levels::custom::{Kind, Plan}, part::{Family, Material}};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The same luck every time, so that what goes wrong can be looked at again.
pub struct Luck(pub u64);

impl Luck {
    pub fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n.max(1)
    }
    pub fn of<T: Clone>(&mut self, all: &[T]) -> T { all[self.roll(all.len())].clone() }
    /// Mostly something small, now and then something absurd.
    pub fn number(&mut self) -> usize {
        match self.roll(12) { 0 => usize::MAX, 1 => 255, 2 => 1000, 3 => 65_535, _ => self.roll(9) }
    }
    pub fn signed(&mut self) -> i32 {
        match self.roll(14) { 0 => 1000, 1 => -1000, _ => self.roll(7) as i32 - 3 }
    }
}

const SCREENS: [Screen; 28] = {
    use Screen::*;
    [Title, Slots, Story, Levels, Bench, Drive, Pause, Results, Garage, Settings, Controller, Handbook, Online, Room, Confirm, Typing, NewParts, Credits, Makers, Maker, Games, Standings, Puzzles, Pieces, Bench, Drive, Bench, Maker]
};

fn some_make(l: &mut Luck) -> Make {
    let (n, i) = (l.number(), l.signed());
    match l.roll(30) {
        0 => Make::New, 1 => Make::Open(n), 2 => Make::Play(n), 3 => Make::Erase(n), 4 => Make::Share(n), 5 => Make::Save, 6 | 7 => Make::Take(Some(l.of(&Kind::ALL))), 8 => Make::Take(None), 9 => Make::Undo, 10 => Make::Redo,
        11 => Make::Delete, 12 => Make::Duplicate, 13 => Make::Size(n, i), 14 => Make::Move(n, i), 15 => Make::Turn(i), 16 => Make::Dial(i), 17 => Make::Colour(i as u32), 18 => Make::Drop, 19 => Make::Place(i), 20 => Make::Gravity(i),
        21 => Make::Parts(i), 22 => Make::Time(i), 23 => Make::Stop, 24 => Make::Test, 25 => Make::TestHere, 26 => Make::Push(i), 27 => Make::Extend, 28 => Make::Hard(i), _ => Make::Visit(n),
    }
}

/// Everything there is a button for, except what goes out onto the internet.
fn some_act(l: &mut Luck) -> Act {
    let (n, i) = (l.number(), l.signed());
    let jobs: Vec<_> = crate::controls::Job::all().collect();
    match l.roll(113) {
        0 | 1 => Act::Go(l.of(&SCREENS)), 2 => Act::Back, 3 => Act::Yes, 4 => Act::Slot(n % 3), 5 => Act::EraseSlot(n % 3), 6 => Act::Creative, 7 => Act::Level(n % 256), 8 => Act::Begin,
        9 => Act::Tool(l.of(&Tool::ALL)), 10 => Act::Drawer(l.of(&Family::ALL)), 11 => Act::Part((n % oz_brick::catalog::all().len()) as u16), 12 => Act::Colour([n as u8; 3]), 13 => Act::Brush, 14 => Act::Material(Some(Material::Steel)), 15 => Act::Picture(n as u8 % oz_brick::build::STICKERS),
        16 => Act::Turn(n % 3, i), 17 => Act::Mirror, 18 => Act::MirrorEnds, 19 => Act::MoveMiddle(i), 20 => Act::MiddleHere, 21 => Act::Fill, 22 => Act::Again, 23 => Act::Flipped(if n % 2 == 0 { 0 } else { 2 }), 24 => Act::Shove(IVec3::new(i, l.signed(), l.signed())),
        25 => Act::Resize(i), 26 => Act::See(n as u8), 27 => Act::Piece(n), 28 => Act::OwnPiece(n), 29 => Act::ErasePiece(n), 30 => Act::Undo, 31 => Act::Redo, 32 => Act::History, 33 => Act::Travel(n as u64), 34 => Act::RemoveHere,
        35 => Act::Copy, 36 => Act::Paste, 37 => Act::Duplicate, 38 => Act::Lift, 39 => Act::Delete, 40 => Act::SelectAll, 41 => Act::SelectJoined, 42 => Act::Select(n as u32), 43 => Act::Centre, 44 => Act::Clear, 45 => Act::Colours, 46 => Act::Focus, 47 => Act::Help,
        48 => Act::Channel(n as u8 % 8), 49 => Act::Reverse(n), 50 => Act::Unwire(n), 51 => Act::Listen(n as u8 % 8, i > 0), 52 => Act::Assign(l.of(&Ctl::ALL)), 53 => Act::ChannelMode(n as u8), 54 => Act::ChannelClear(n as u8), 55 => Act::ChannelSwap(n as u8),
        56..=58 => Act::Test, 59 => Act::Retry, 60 => Act::Afresh, 61 => Act::ToBench, 62 => Act::Next, 63 => Act::Camera, 64 => Act::Watch, 65 => Act::TakeWinner, 66 | 67 => Act::Starter,
        68 => Act::Save, 69 => Act::Load(n), 70 => Act::Erase(n), 71 => Act::Share(n), 72 => Act::Attach(n), 73 => Act::Send(n), 74 => Act::ShareThis, 75 => Act::SharePiece(n), 76 => Act::KeepGift(n),
        77 => Act::Tab(n), 78 => Act::Flip(n), 79 => Act::Cycle(n, i), 80 => Act::Slide(l.of(&[Slide::Gain(n), Slide::Slack(n), Slide::Snap(n as u8 % 8), Slide::Row(n % save::rows().len())]), l.of(&[0.0, 0.5, 1.0, f32::NAN, -9.0, f32::INFINITY])),
        81 => Act::BindKey(l.of(&Ctl::ALL)), 82 => Act::BindJob(l.of(&jobs), n % 3), 83 => Act::ClearJob(l.of(&jobs)), 84 => Act::ResetJob(l.of(&jobs)), 85 => Act::KeyPage(n), 86 => Act::Defaults,
        87 => Act::Type(l.of(&[Field::BuildName, Field::SaveAs, Field::PlayerName, Field::ChannelName(n as u8 % 8), Field::FindPart, Field::LevelName, Field::Chat, Field::PieceName])), 88 | 89 => Act::Letter(l.of(&['a', ' ', 'é', '日', '.', '/', '{'])), 90 => Act::Rub, 91 => Act::Shift, 92 => Act::Enter,
        93 => Act::Page(n), 94 => Act::Example(n), 95 => Act::SkipLesson, 96 => Act::Lesson, 97 => Act::Ready, 98 => Act::Cheer(n as u8), 99 => Act::Leave,
        100 => Act::Sport(l.of(&[Sport::Laps, Sport::Battle, Sport::Gold, Sport::Hill, Sport::Sumo, Sport::Football])), 101 => Act::Ride(i), 102 => Act::Rivals(i), 103 => Act::Skill(i), 104 => Act::Laps(i), 105 => Act::Quick, 106 => Act::BuildForIt, 107 => Act::Racer(n), 108 => Act::Fighter(n),
        109 => Act::Dev(l.of(&[Dev::Panel, Dev::Unlock, Dev::WinLevel, Dev::Pause, Dev::Step, Dev::Hop, Dev::Skip, Dev::Autopilot, Dev::LoadWinner(n as u8), Dev::Stars])),
        _ => Act::Make(some_make(l)),
    }
}

/// A look from somewhere above towards somewhere on the mat.
fn some_ray(l: &mut Luck, wide: f32) -> (Vec3, Vec3) {
    let mut f = |w: f32| (l.roll(1000) as f32 / 500.0 - 1.0) * w;
    let to = vec3(f(wide), f(3.0), f(wide * 0.4));
    let from = to + vec3(f(20.0), 25.0, f(20.0));
    (from, to - from)
}

/// The mouse does something on the bench.
fn some_click(b: &mut Bench, l: &mut Luck) {
    let (from, to) = some_ray(l, 12.0);
    b.point(b.cast(from, to));
    if l.roll(3) > 0 { b.click(l.roll(4) == 0, l.roll(12) == 0); }
}

fn whole(b: &Build) -> Result<(), String> {
    if !save::sound(b) {
        let mut t = b.clone();
        let loads = t.tidy();
        let part = b.parts.iter().zip(&t.parts).find(|(p, q)| p != q).map(|(p, q)| format!("{} {p:?} became {q:?}", p.def().id));
        return Err(format!("not the same when loaded again ({loads}): {part:?}, wires {} {}, belts {} {}, ropes {} {}, cuts {} {}, next {} {}, channels {}", b.wires.len(), t.wires.len(), b.belts.len(), t.belts.len(), b.ropes.len(), t.ropes.len(), b.cuts.len(), t.cuts.len(), b.next, t.next, b.channels == t.channels));
    }
    let mut again = b.clone();
    again.cuts.sort_unstable();
    again.cuts.dedup();
    if again.cuts.len() != b.cuts.len() { return Err("a pair is cut twice".into()) }
    let mut wires: Vec<_> = b.wires.iter().map(|w| format!("{:?}>{}", w.from, w.to)).collect();
    wires.sort_unstable();
    let n = wires.len();
    wires.dedup();
    if wires.len() != n { return Err("the same wire twice".into()) }
    Ok(())
}

/// Runs many of these, says which seeds went wrong and after what.
fn tries(name: &str, default: u64, run: impl Fn(u64, &mut Vec<String>) -> Result<(), String> + Sync) {
    let most: u64 = std::env::var("MONKEYS").ok().and_then(|s| s.parse().ok()).unwrap_or(default);
    let next = std::sync::atomic::AtomicU64::new(1);
    let bad = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| for _ in 0..4 {
        s.spawn(|| loop {
            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if seed > most { break }
            let mut did = Vec::new();
            let end = catch_unwind(AssertUnwindSafe(|| run(seed, &mut did)));
            let why = match end { Ok(Ok(())) => continue, Ok(Err(e)) => e, Err(p) => p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default() };
            let last = did.split_off(did.len().saturating_sub(4));
            bad.lock().unwrap().push(format!("{name} {seed}: {why}\n     after {last:?}"));
        });
    });
    let bad = bad.into_inner().unwrap();
    for b in bad.iter().take(12) { println!("  {b}") }
    assert!(bad.is_empty(), "{} of {most} went wrong", bad.len());
}

#[test]
fn any_button_on_any_screen() {
    tries("game", 24, |seed, did| {
        let mut l = Luck(seed * 7919);
        let mut g = Game::new(Settings { public_lobby: false, ..Settings::default() });
        g.act(if seed % 3 == 0 { Act::Slot(0) } else { Act::Creative });
        for k in 0..500 {
            if g.quit { break }
            if l.roll(3) == 0 && g.building() {
                did.push(format!("click with {:?}", g.bench.tool));
                some_click(&mut g.bench, &mut l);
            } else {
                let act = some_act(&mut l);
                did.push(format!("{:?} on {:?}", act, g.screen()));
                g.act(act);
            }
            if g.driving() || k % 9 == 0 {
                let pad = l.of(&[Pad::default(), Pad::default().with(Ctl::LUp, 1.0), Pad([1.0; 20])]);
                for _ in 0..l.roll(12) { g.tick(l.of(&[1.0 / 60.0, 0.0, 0.5, 3.0]), pad) }
            }
            if g.screens.is_empty() { return Err("no screen left".into()) }
            whole(&g.bench.build)?;
        }
        Ok(())
    });
}

#[test]
fn any_hand_on_the_bench() {
    tries("bench", 60, |seed, did| {
        let mut l = Luck(seed * 104_729);
        let mut b = Bench::default();
        b.owned = u8::MAX;
        if seed % 2 == 0 { b.load(crate::tutor::starter()) }
        for _ in 0..350 {
            let (n, i) = (l.number(), l.roll(3) as i32 - 1);
            let what = l.roll(40);
            did.push(format!("{what} ({n}, {i}) with {:?}", b.tool));
            match what {
                0 => b.pick((n % oz_brick::catalog::all().len()) as u16), 1 => b.use_tool(l.of(&Tool::ALL)), 2 => { b.undo(); } 3 => { b.redo(); }
                4 => { let rows = b.past.rows(); let r = l.of(&rows); b.go_back_to(r.number); }
                5 => { b.copy(); } 6 => { b.paste(); } 7 => { b.duplicate(); } 8 => { b.lift(); } 9 => { b.delete(); } 10 => { b.remove_here(); } 11 => { b.again(); } 12 => { b.fill(); }
                13 => b.mirror_sides(), 14 => b.mirror_ends(), 15 => { b.move_middle(i); } 16 => { b.middle_here(); } 17 => b.turn(n % 3, i), 18 => { b.flip(if n % 2 == 0 { 0 } else { 2 }); }
                19 => { b.shove(IVec3::new(i, l.roll(3) as i32 - 1, l.roll(3) as i32 - 1)); } 20 => { b.resize(i); } 21 => b.select_all(), 22 => b.select_joined(), 23 => { b.cancel(); } 24 => b.centre(),
                25 => if l.roll(9) == 0 { b.clear() }, 26 => { b.take(&crate::tutor::starter()); }
                _ => some_click(&mut b, &mut l),
            }
            let had = b.build.clone();
            whole(&had)?;
            for r in b.past.rows() { let (now, was) = b.past.look(&b.build, r.number).ok_or("a step that is not there")?; crate::bench::told(was, now); }
            if l.roll(25) == 0 {
                if save::unshare(&save::share(&had)).is_none() { return Err("its code does not work".into()) }
                had.skeleton();
                had.problems();
            }
        }
        // All the way back and forth again leads to the same machine.
        b.cancel();
        let end = b.build.clone();
        let mut steps = 0;
        while b.undo() { steps += 1 }
        for _ in 0..steps { b.redo(); }
        if b.build != end { return Err("undo and redo lead somewhere else".into()) }
        Ok(())
    });
}

#[test]
fn any_hand_on_a_level() {
    tries("level", 60, |seed, did| {
        let mut l = Luck(seed * 15_485_863);
        let mut m = Maker::default();
        for _ in 0..300 {
            let (n, i) = (l.number(), l.signed());
            let what = l.roll(26);
            did.push(format!("{what} ({n}, {i})"));
            let ray = (l.roll(9) > 0).then(|| { let (from, dir) = some_ray(&mut l, 60.0); (from + Vec3::X * 25.0, dir) });
            match what {
                0..=3 => m.take(Some(l.of(&Kind::ALL))), 4..=8 => { m.point(ray, false); let _ = m.press(ray, i > 0); } 9..=11 => m.point(ray, true), 12 => m.point(ray, false),
                13 => { let _ = m.delete(); } 14 => { let _ = m.remove_here(); } 15 => { let _ = m.duplicate(); } 16 => { m.undo(); } 17 => { m.redo(); } 18 => { m.cancel(); } 19 => { m.push(i as f32); } 20 => { m.extend(); }
                21 => if l.roll(6) == 0 { m.invent(n) }, 22 => { m.drop(); } 23 => { m.edit(|p| { p.size[n % 3] += i as f32; p.dial += i as f32; p.turn = p.turn.wrapping_add(i as _) }); }
                24 => { let r = l.of(&m.past.rows()); m.go_back_to(r.number); } _ => { m.edit(|p| p.at[n % 3] = l.of(&[f32::NAN, 1e30, -1e30, i as f32])); }
            }
            m.shown().level();
            m.stops();
            m.behind();
            m.plan.problem();
            let mut tidy = m.plan.clone();
            tidy.tidy();
            if tidy != m.plan { return Err("the level changes when it is loaded again".into()) }
            if l.roll(20) == 0 && save::unshare_plan(&save::share_plan(&m.plan)) != Some(m.plan.clone()) { return Err("its code does not work".into()) }
        }
        let _: Plan = m.plan.clone();
        Ok(())
    });
}
