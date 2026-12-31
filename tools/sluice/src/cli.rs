//! The command line: the same rooms without a window, for servers, scripts and other shells.
//!
//! ```text
//! sluice                         the window
//! sluice FILE...                 the window, with a new room that has these in it
//! sluice join CODE               the window, on its way into a room
//! sluice send FILE...            shares until you stop it (Ctrl+C), and prints the code
//! sluice get CODE [FOLDER]       fetches everything there is and leaves
//! ```

use crate::{
    engine::{
        Engine,
        room::{Cmd, Event, Phase, Setup, State, Target},
    },
    plain,
};
use std::{
    io::{IsTerminal, Write},
    path::PathBuf,
    time::{Duration, Instant},
};

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    Window { files: Vec<PathBuf>, join: Option<Target> },
    Send(Vec<PathBuf>),
    Get(Target, Option<PathBuf>),
    Help,
    /// Something is wrong with it.
    Wrong(String),
}

pub const HELP: &str = "sluice                     open the window\n\
sluice FILE...             open a room with these files in it\n\
sluice join CODE           go into a friend's room\n\
sluice send FILE...        share without a window, until you press Ctrl+C\n\
sluice get CODE [FOLDER]   download everything in a room without a window";

pub fn read(args: impl Iterator<Item = String>) -> Order {
    // (Within Opnix Zone the first word is our own name.)
    let mut args: Vec<String> = args.collect();
    if args.first().is_some_and(|a| a.eq_ignore_ascii_case("sluice")) {
        args.remove(0);
    }
    let paths = |all: &[String]| -> Result<Vec<PathBuf>, Order> {
        let all: Vec<PathBuf> = all.iter().map(PathBuf::from).collect();
        match all.iter().find(|p| !p.exists()) {
            Some(missing) => Err(Order::Wrong(format!("There is no file or folder called \"{}\".", missing.display()))),
            None => Ok(all),
        }
    };
    let code = |text: Option<&String>| text.and_then(|t| Target::read(t)).ok_or_else(|| Order::Wrong("That is not a room's code. They look like K7Q-4MZ-P2XA.".into()));
    let result = match args.first().map(String::as_str) {
        None => Ok(Order::Window { files: Vec::new(), join: None }),
        Some("-h" | "--help" | "help") => Ok(Order::Help),
        Some("send") if args.len() < 2 => Err(Order::Wrong("Send what? Name a file or folder.".into())),
        Some("send") => paths(&args[1..]).map(Order::Send),
        Some("get") => code(args.get(1)).map(|c| Order::Get(c, args.get(2).map(PathBuf::from))),
        Some("join") => code(args.get(1)).map(|c| Order::Window { files: Vec::new(), join: Some(c) }),
        Some(_) => paths(&args).map(|files| Order::Window { files, join: None }),
    };
    result.unwrap_or_else(|wrong| wrong)
}

/// One line that keeps changing, on a terminal; nothing where that would only fill a log.
struct Ticker(bool, usize);

impl Ticker {
    fn show(&mut self, text: &str) {
        if self.0 {
            print!("\r{text:<width$}", width = self.1);
            self.1 = text.chars().count();
            let _ = std::io::stdout().flush();
        }
    }
    fn line(&mut self, text: &str) {
        self.show("");
        println!("{}{text}", if self.0 { "\r" } else { "" });
        self.1 = 0;
    }
}

/// How long after coming in a room can look empty although it is not.
const OFFERS_COME: Duration = Duration::from_secs(4);

/// Runs `send` and `get`. Returns the exit code.
pub fn run(order: Order, mut setup: Setup) -> i32 {
    let (files, join) = match order {
        Order::Send(files) => (files, None),
        Order::Get(target, folder) => {
            if let Some(folder) = folder {
                setup.downloads = folder;
            }
            (Vec::new(), Some(target))
        }
        Order::Help => {
            println!("{HELP}");
            return 0;
        }
        Order::Wrong(why) => {
            eprintln!("{why}\n\n{HELP}");
            return 2;
        }
        Order::Window { .. } => return 0,
    };
    let engine = match Engine::start(setup) {
        Ok(engine) => engine,
        Err(e) => {
            eprintln!("Could not start: {e}");
            return 1;
        }
    };
    let mut out = Ticker(std::io::stdout().is_terminal(), 0);
    let sending = join.is_none();
    match join {
        Some(target) => engine.tell(Cmd::Join(target)),
        None => engine.tell(Cmd::Open(None)),
    }
    let (mut shared, mut began, mut calm) = (false, None, Instant::now());
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let view = engine.view();
        for event in engine.events() {
            match event {
                Event::Joined(name) => out.line(&format!("{name} came in")),
                Event::Left(name) => out.line(&format!("{name} left")),
                Event::Done { place, .. } => out.line(&format!("saved {}", place.display())),
                Event::Trouble(why) => out.line(&why),
                Event::Said { by, text } => out.line(&format!("{by}: {text}")),
                _ => {}
            }
        }
        match &view.phase {
            Phase::Failed(why) => {
                out.line(why);
                return 1;
            }
            Phase::Looking(_) => out.show("looking for the room..."),
            Phase::Connecting(_) => out.show("connecting..."),
            Phase::In => {}
            Phase::Out | Phase::Knocking(_) => {}
        }
        if view.phase != Phase::In {
            // (The wait for the first offers starts when we are inside.)
            calm = Instant::now();
            continue;
        }
        if sending {
            if !shared {
                shared = true;
                engine.tell(Cmd::Share(files.clone(), None));
                let code = view.code.as_ref().map(|c| c.pretty()).unwrap_or_default();
                out.line(&format!("Room {code}\nFriends type this code in Sluice, or run:  sluice get {code}\nPress Ctrl+C to stop sharing."));
            }
            out.show(&format!("{} here, sending {}", plain::count(view.people.len() - 1, "friend", "friends"), plain::speed(view.up)));
            continue;
        }
        // Fetches whatever there is; done once nothing new has come for a moment.
        let wanted = view.cards.iter().filter(|c| matches!(c.state, State::New | State::Paused(_))).count();
        if wanted > 0 {
            engine.tell(Cmd::GetAll);
            began.get_or_insert_with(Instant::now);
        }
        let busy = view.cards.iter().any(|c| matches!(c.state, State::Getting(_) | State::Waiting(_)));
        if busy || wanted > 0 || view.cards.is_empty() && calm.elapsed() < OFFERS_COME && began.is_none() {
            if busy || wanted > 0 {
                calm = Instant::now();
            }
            let left = view.cards.iter().filter(|c| c.left.is_finite()).map(|c| c.left).fold(0.0, f32::max);
            out.show(&format!("{}  {} left", plain::speed(view.down), plain::time(left)));
        } else if calm.elapsed() > Duration::from_millis(1_500) {
            let failed = view.cards.iter().filter(|c| matches!(c.state, State::Failed(_))).count();
            let size: u64 = view.cards.iter().filter(|c| matches!(c.state, State::Done(_))).map(|c| c.offer.size).sum();
            let took = began.map_or(0.0, |b| (calm - b).as_secs_f32());
            out.line(&if view.cards.is_empty() { "The room is empty.".into() } else { format!("{} in {took:.1} s ({})", plain::size(size), plain::speed(size as f32 / took.max(0.05))) });
            return i32::from(failed > 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(line: &str) -> Order {
        read(line.split_whitespace().map(String::from))
    }

    #[test]
    fn every_way_in_is_understood() {
        let code = Target::read("K7Q-4MZ-P2XA").unwrap();
        assert_eq!(order(""), Order::Window { files: vec![], join: None });
        assert_eq!(order("sluice join k7q4mzp2xa"), Order::Window { files: vec![], join: Some(code.clone()) });
        assert_eq!(order("get K7Q-4MZ-P2XA /tmp/x"), Order::Get(code, Some("/tmp/x".into())));
        assert_eq!(order("send Cargo.toml"), Order::Send(vec!["Cargo.toml".into()]));
        assert_eq!(order("Cargo.toml src"), Order::Window { files: vec!["Cargo.toml".into(), "src".into()], join: None });
        for wrong in ["send", "send nothing-like-this", "get", "get XYZ", "nothing-like-this"] {
            assert!(matches!(order(wrong), Order::Wrong(_)), "{wrong}");
        }
    }
}
