//! Finding each other as players do: with nothing but the code.

use coldstart::{
    net::{Door, Knock, Visit},
    sim::{Game, Input, body::Life},
};
use oz_net::{doorway::Reach, rendezvous::Boards};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(16);
/// Longer than anybody would wait at a door.
const PATIENCE: Duration = Duration::from_secs(40);
/// How long two who met have to see each other without a break.
const STAYS: Duration = Duration::from_secs(4);

/// One frame of whoever keeps the world.
fn keeps(door: &mut Door, host: &mut Game) {
    door.poll(host);
    door.step(host, &Input::default());
    door.flush();
}

/// Knocks until let in, with `meanwhile` done every frame; gives the world as the guest sees it, and
/// how long that took.
fn goes_in(visit: &mut Visit, mut meanwhile: impl FnMut()) -> (Game, Duration) {
    let began = Instant::now();
    let mut last = String::new();
    loop {
        meanwhile();
        let (knock, game) = visit.poll();
        visit.flush();
        let now = format!("{knock:?}");
        if now != last { println!("{:5.1} s  {now}", began.elapsed().as_secs_f32()); last = now }
        if let (Knock::In, Some(game)) = (&knock, game) { return (game, began.elapsed()) }
        assert!(began.elapsed() < PATIENCE && !matches!(knock, Knock::Shut(_)), "NOT THROUGH: {knock:?}");
        std::thread::sleep(FRAME);
    }
}

/// Stays for a while, and counts on seeing whoever keeps the world there all along.
fn stays(visit: &mut Visit, game: &mut Game, mut meanwhile: impl FnMut()) {
    let since = Instant::now();
    while since.elapsed() < STAYS {
        meanwhile();
        let (knock, _) = visit.poll();
        assert_eq!(knock, Knock::In);
        visit.step(game, &Input::default());
        visit.flush();
        std::thread::sleep(FRAME);
    }
    assert_eq!(game.mates.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["ADA"], "the friend is not to be seen");
}

#[test]
fn a_friend_gets_in_with_the_code() {
    let mut host = Game::new(44, Life::new("ADA"));
    let mut door = Door::open(Some(Boards::home())).expect("a door");
    let code = door.code().expect("a code");
    let mut visit = Visit::knock(&code, Life::new("BO"), Boards::home()).expect("a knock");
    let (mut game, _) = goes_in(&mut visit, || keeps(&mut door, &mut host));
    stays(&mut visit, &mut game, || keeps(&mut door, &mut host));
    assert!(door.reach() != Reach::Near, "a door with a code is meant for the world");
    assert_eq!(host.mates.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["BO"]);
}

/// One player of `tools/nat_test.sh game coldstart`, in a house of their own, with routers in between.
#[test]
#[ignore = "a part of tools/nat_test.sh"]
fn one_side_of_two_houses() {
    const CODE: &str = "K7Q4MZ";
    if std::env::var("OZ_SIDE").expect("which side") == "host" {
        let mut host = Game::new(44, Life::new("ADA"));
        let mut door = Door::open_as(Some(Boards::chosen()), Some(CODE)).expect("a door");
        let (began, mut said) = (Instant::now(), None);
        while began.elapsed() < PATIENCE {
            keeps(&mut door, &mut host);
            let now = Some((door.reach(), host.mates.len()));
            if now != said { println!("HOST: {:4.1} s  {now:?}", began.elapsed().as_secs_f32()); said = now }
            std::thread::sleep(FRAME);
        }
        return;
    }
    let mut visit = Visit::knock(CODE, Life::new("BO"), Boards::chosen()).expect("a knock");
    let (mut game, took) = goes_in(&mut visit, || {});
    stays(&mut visit, &mut game, || {});
    println!("GUEST: IN AFTER {:.1} s, AND STAYED", took.as_secs_f32());
}
