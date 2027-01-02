//! Trains as one rides them: in through a door, a seat on the way, out at the next halt, or off it in between.

use coldstart::{
    data::cues::Cue,
    sim::{Game, Input, body::Life, chunk::Station, game::News, train::{self, DOORS, FAST, FLOOR, HALTS, TRACK, WAITS}, world::{RAIL_AT, middle_of}},
};
use glam::{IVec2, Vec2, Vec3};
use std::f32::consts::FRAC_PI_2;

const ROW: i32 = -2;
/// Somebody at a halt with the southbound train just in.
fn waits() -> (Game, IVec2) {
    let mut g = Game::new(5, Life::new("TEST"));
    g.met = u128::MAX;
    let c = IVec2::new(RAIL_AT, ROW * HALTS);
    g.clock += f64::from(train::due(c, true, g.clock).unwrap_or(0.0)) + 1.0;
    g.move_to(train::platform(c, true) - Vec3::Z * 3.0 + Vec3::Z * DOORS[1]);
    (g, c)
}
fn goes(g: &mut Game, seconds: f32, i: &Input) -> f32 {
    let mut hurt = 0.0;
    let i = Input { yaw: g.hero.yaw, ..i.clone() };
    for _ in 0..(seconds * 60.0) as u32 {
        g.step(&i);
        g.foes.clear();
        for n in g.news.drain(..) { if let News::Hurt { amount, .. } = n { hurt += amount } }
    }
    hurt
}
/// In through the door, which is to the east of the platform.
fn boards(g: &mut Game) {
    g.hero.yaw = -FRAC_PI_2;
    let middle = middle_of(IVec2::new(RAIL_AT, 0)).x - TRACK;
    for _ in 0..120 { if g.hero.at.x > middle - 0.1 { break } goes(g, 1.0 / 30.0, &Input { go: Vec2::Y, ..Input::default() }); }
    assert!((g.hero.at.x - middle).abs() < 0.5, "not in: {} {middle}", g.hero.at);
    assert!((g.hero.at.y - FLOOR).abs() < 0.1 && g.rides_train().is_some(), "{}", g.hero.at);
}

#[test]
fn one_gets_in_rides_and_gets_out_at_the_next_halt() {
    let (mut g, c) = waits();
    assert!(g.places.chunk(c).stations.iter().filter(|s| s.0 == Station::Halt).count() == 2);
    boards(&mut g);
    let in_it = g.rides_train().unwrap().1;
    let mut hurt = goes(&mut g, WAITS + 20.0, &Input::default());
    // Under way one is still where one was in it, and walks about.
    let now = g.rides_train().expect("it left without them");
    assert!((now.1 - in_it).abs() < 0.3 && g.hero.borne.y > FAST - 1.0, "{in_it} {now:?} {}", g.hero.borne);
    g.hero.yaw = 0.0;
    hurt += goes(&mut g, 1.5, &Input { go: Vec2::Y, ..Input::default() });
    assert!(g.rides_train().expect("fell out").1 < now.1 - 2.0);
    let next = train::next_halt(c, true);
    let wait = train::due(next, true, g.clock).unwrap_or(0.0);
    hurt += goes(&mut g, wait + 1.0, &Input::default());
    assert_eq!(hurt, 0.0);
    assert!((g.hero.at.z - middle_of(next).y).abs() < 45.0 && g.hero.borne.length() < 0.1);
    // Out again at a door, onto the platform.
    let near = (-1..=1).flat_map(|w| DOORS.map(|d| middle_of(next).y + w as f32 * train::GAP + d)).min_by(|a, b| (a - g.hero.at.z).abs().total_cmp(&(b - g.hero.at.z).abs())).unwrap();
    for _ in 0..200 { if (g.hero.at.z - near).abs() < 0.2 { break } g.hero.yaw = if near < g.hero.at.z { 0.0 } else { std::f32::consts::PI }; goes(&mut g, 1.0 / 30.0, &Input { go: Vec2::Y, ..Input::default() }); }
    g.hero.yaw = FRAC_PI_2;
    goes(&mut g, 1.2, &Input { go: Vec2::Y, ..Input::default() });
    assert!(g.rides_train().is_none() && (g.hero.at.x - train::platform(next, true).x).abs() < 3.5 && g.hero.at.y > FLOOR - 0.1, "{}", g.hero.at);
}

#[test]
fn whoever_jumps_off_it_slides_and_is_hurt_but_lives() {
    let (mut g, _) = waits();
    boards(&mut g);
    goes(&mut g, WAITS + 20.0, &Input::default());
    // Out at the side away from the other track.
    g.hero.yaw = FRAC_PI_2;
    let had = g.hero.life.health;
    let from = g.hero.at;
    let hurt = goes(&mut g, 4.0, &Input { go: Vec2::Y, run: true, ..Input::default() });
    assert!(g.rides_train().is_none(), "still in it: {}", g.hero.at);
    assert!(hurt > 5.0 && g.hero.life.health > had * 0.2 && g.hero.down.is_none(), "{hurt} {had}");
    assert!(g.hero.at.z > from.z + 10.0);
}

#[test]
fn it_goes_through_nobody_who_waits_and_kills_who_stands_on_the_rails() {
    let (mut g, c) = waits();
    let p = train::platform(c, true);
    g.move_to(p);
    let hurt = goes(&mut g, 150.0, &Input::default());
    assert!(hurt == 0.0 && g.hero.at.distance(p) < 1.0, "{hurt} {}", g.hero.at);
    let (mut g, c) = waits();
    g.move_to(Vec3::new(middle_of(c).x - TRACK, 0.3, middle_of(c).y + 300.0));
    assert!(goes(&mut g, 40.0, &Input::default()) > 20.0);
}

#[test]
fn halts_are_apart_named_and_told_of() {
    let (mut g, c) = waits();
    let (name, rows) = g.timetable().expect("a board");
    assert!(name == train::halt_name(&g.places.world, c) && rows.len() == 2 && rows[0].contains("IS HERE"), "{rows:?}");
    assert_ne!(name, train::halt_name(&g.places.world, train::next_halt(c, true)));
    boards(&mut g);
    let mut blew = false;
    for _ in 0..60 * 20 { g.step(&Input::default()); g.foes.clear(); blew |= g.news.drain(..).any(|n| matches!(n, News::CueAt(Cue::TrainHorn, _))) }
    assert!(blew && g.timetable().is_some_and(|t| t.1.iter().any(|r| r.starts_with("NEXT"))));
    for row in -6..6 {
        let c = IVec2::new(RAIL_AT, row * HALTS);
        g.places.chunk(c);
        for s in [true, false] { let p = train::platform(c, s); let (b, h) = (g.places.blocked(p, 0.3, 1.8), g.places.support(p + Vec3::Y * 0.3, 0.3, 1.0)); assert!(b.is_none() && (h - FLOOR).abs() < 0.05, "{c} {s} {b:?} {h} {:?}", g.places.world.land(c)) }
    }
}

#[test]
fn one_sits_by_the_window_and_gets_up_again() {
    let (mut g, _) = waits();
    boards(&mut g);
    // To the middle of the wagon, where the benches are, and a look down at one.
    g.hero.yaw = 0.0;
    goes(&mut g, 0.9, &Input { go: Vec2::Y, ..Input::default() });
    (g.hero.yaw, g.hero.pitch) = (-FRAC_PI_2, -0.75);
    goes(&mut g, 0.1, &Input { pitch: -0.75, ..Input::default() });
    let p = g.prompt().expect("there is a bench");
    assert_eq!(p.tap, "SIT BY THE WINDOW");
    goes(&mut g, 1.0 / 60.0 + 0.001, &Input { tap: true, pitch: -0.75, ..Input::default() });
    assert!(g.hero.bench.is_some());
    goes(&mut g, 0.1, &Input::default());
    assert!(g.hero.eye().y < FLOOR + 1.3);
    let in_it = g.rides_train().unwrap().1;
    let hurt = goes(&mut g, WAITS + 20.0, &Input::default());
    assert!(hurt == 0.0 && g.hero.bench.is_some() && (g.rides_train().unwrap().1 - in_it).abs() < 0.01 && g.hero.borne.y > FAST - 1.0);
    // Out of the window one sees the land: nothing of the wagon is in the way.
    let (eye, out) = (g.hero.eye(), Vec3::new(-g.hero.yaw.sin(), 0.0, 0.0));
    assert!((-8..8).any(|k| g.line(eye + Vec3::Z * k as f32 * 0.1, out, 4.0).is_none()), "{eye} {out}");
    assert_eq!(g.prompt().map(|p| p.tap), Some("GET UP".into()));
    goes(&mut g, 0.3, &Input { go: Vec2::Y, ..Input::default() });
    assert!(g.hero.bench.is_none() && g.rides_train().is_some());
    assert!(goes(&mut g, 1.0, &Input::default()) == 0.0 && g.rides_train().is_some());
}
