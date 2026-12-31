//! Teaching: the first machine, step by step on the player's own bench, and the handbook with
//! a page (and a machine to take apart) for every idea.

use crate::{bench::Tool, game::{Act, Game, Screen}};
use oz_brick::{
    build::{Build, Part, RopeKind, Source},
    catalog::kind,
    designs::{AUX, DRIVE, Design, Rover, STEER, along_z, chassis, driven_axle, facing},
    grid::Orient,
    part::{Device, Family},
};
use bevy::math::IVec3;

pub struct Step {
    pub title: &'static str,
    pub text: &'static str,
    /// The button to light up.
    pub show: Option<Act>,
    pub done: fn(&Game) -> bool,
}

fn count(g: &Game, test: fn(&Part) -> bool) -> usize {
    g.bench.build.parts.iter().filter(|p| test(p)).count()
}
fn motors(p: &Part) -> bool {
    matches!(p.def().device, Some(Device::Motor { .. }))
}
fn wheels(p: &Part) -> bool {
    p.def().family == Family::Wheels
}
fn wired(g: &Game) -> usize {
    let b = &g.bench.build;
    b.parts.iter().filter(|p| motors(p) && b.wires.iter().any(|w| w.to == p.id)).count()
}
/// Wheels that turn with the shaft of a part passing `test`.
fn wheels_on(g: &Game, test: fn(&Part) -> bool) -> usize {
    let b = &g.bench.build;
    let s = b.skeleton();
    let shafts: Vec<usize> = b.parts.iter().enumerate().filter(|(_, p)| test(p)).flat_map(|(i, _)| s.body[i].iter().skip(1).copied()).collect();
    b.parts.iter().enumerate().filter(|(i, p)| wheels(p) && shafts.contains(&s.body[*i][0])).count()
}
fn hubs(p: &Part) -> bool {
    p.def().id == "hub"
}
/// The drive channel's motors push the same way.
fn agree(g: &Game) -> bool {
    let b = &g.bench.build;
    let pushes: Vec<f32> = b.wires.iter().filter_map(|w| {
        let p = b.get(w.to).filter(|p| motors(p))?;
        Some(w.gain * p.orient().apply(IVec3::X).z as f32)
    }).collect();
    pushes.len() >= 2 && pushes.windows(2).all(|w| w[0] * w[1] > 0.0)
}

pub fn first_machine() -> Vec<Step> {
    let s = |title, text, show, done| Step { title, text, show, done };
    vec![
        s("Look around", "This is your workbench. Hold {Look} and drag to look around it, wheel to zoom.\nController: right stick, and triggers to zoom.", None, |g| g.looked > 1.2),
        s("A spine", "Pick the Beam 8 and click the middle of the mat.\nThe arrow on the mat shows which way is forward. {Turn} turns a part. {RemoveHere} on a part removes it, {Undo} brings it back.", Some(Act::Part(kind("beam8"))), |g| count(g, |p| p.def().family == Family::Beams && p.cells().count() >= 6) > 0),
        s("Mirror", "Machines have two sides. Turn Mirror on ({Mirror}) and whatever you build on one side appears on the other.\nThe yellow line is the middle of your machine. Forgot it? Fill side ({Fill}) makes up for it.", Some(Act::Mirror), |g| g.bench.mirror || count(g, motors) >= 2),
        s("Motors", "Open Motors. Click the side of the beam near the back, to put a Motor there.\nIts shaft, the grey stub, points outwards.", Some(Act::Drawer(Family::Motors)), |g| count(g, motors) >= 2),
        s("Driven wheels", "Open Wheels. Click the end of a motor's shaft to fit a wheel on it.", Some(Act::Drawer(Family::Wheels)), |g| wheels_on(g, motors) >= 2),
        s("Free wheels", "The front needs wheels too. Put an Axle Hub from Wheels on the side of the beam, then a wheel on its stub.\nHubs roll freely. Motors work there as well.", Some(Act::Drawer(Family::Wheels)), |g| wheels_on(g, hubs) >= 2 || wheels_on(g, motors) >= 4),
        s("The brain", "Open Control and put a Receiver on top. It listens to your controller, and it is the part that has to reach the flag.\nTurn Mirror off first if you like.", Some(Act::Drawer(Family::Control)), |g| g.bench.build.receiver().is_some()),
        s("Wires", "Nothing is connected yet. Take the Wire tool, pick channel 1, and click each motor.\nWith Mirror on, one click wires both, each the right way round.", Some(Act::Tool(Tool::Wire)), |g| wired(g) >= 2),
        s("Which way round?", "Motors on opposite sides face opposite ways, so one would push backwards.\nClick one motor with the Select tool and press Reverse on its wire.", Some(Act::Tool(Tool::Select)), agree),
        s("Your controller", "Channel 1 has motors now, but no button. In the Wire panel press Forward? on channel 1, then push what you want to use. Do the same for Back?.", Some(Act::Go(Screen::Controller)), |g| g.bench.build.channels[0].plus.len() + g.bench.build.channels[0].minus.len() >= 2),
        s("Test it", "Press Test ({Test}) and drive it over the gap!\nIf it goes backwards, press Swap in the Wire panel, or reverse both wires.", Some(Act::Test), |g| g.play.is_some()),
        s("Over the gap", "Reach the flag. If it tips in, come back and change something: longer, more weight at the back, wheels further apart.\nThere are a thousand ways across.", None, |g| g.slot().is_some_and(|s| s.record(1).stars > 0)),
    ]
}

pub struct Page {
    pub title: &'static str,
    /// Level after which it is worth reading.
    pub from: u8,
    pub text: &'static str,
    pub example: Option<fn() -> Build>,
}

fn rover(len: i32, axles: Vec<(i32, &'static str, Option<&'static str>)>) -> Build {
    Rover { len, axles, receiver: len / 2 - 1, weights: vec![], batteries: 0 }.build(41)
}

pub fn pages() -> Vec<Page> {
    let p = |title, from, text, example| Page { title, from, text, example };
    vec![
        p("How parts join", 0, "Faces that touch lock together by themselves. No glue, no pins.\n\nSome parts have two halves: a motor is a case and a shaft. What touches the shaft turns with it; what touches the case stays still.\n\nWhen a new part touches two things at once it locks to the one you clicked, and stays loose from the other if locking would jam it. Change your mind with the Loosen tool.", Some(|| rover(8, vec![(1, "wheel_m", Some("motor")), (6, "wheel_m", None)]))),
        p("Building fast", 0, "Ready pieces ({Pieces}): axles, arms and whole frames with their wires. Keep parts of your own there too.\n\nMirror sides ({Mirror}), mirror ends ({MirrorEnds}): build a quarter, get all of it. Fill side ({Fill}) adds what is missing.\nThe yellow line is the middle. It finds your machine by itself; Left and Right move it, {MiddleHere} puts it through the part you point at.\n\nAgain ({Again}) puts down another one, as far on as the last. {Smaller} and {Bigger} make a part shorter or longer. {Flip} flips it.\n\nWith Select, drag a part to move it, or draw a box round many. Arrow keys move them by one stud.\n\n{RemoveHere} on a part removes it. {Sample} takes the same part in hand. {SeeFront}, {SeeSide} and {SeeTop} look from the front, the side and above.", None),
        p("Undo and branches", 0, "{Undo} goes back a step, {Redo} forward again.\n\nNothing you built is ever lost: go back and do something else, and the old way stays as a branch. History ({History}) shows them all. Click any step to go there, and try both ideas.\n\nEvery key, mouse button and controller button can be changed in Settings, under Keys.", None),
        p("Blueprints", 0, "Every machine you save is a blueprint. Open it again, or build it onto another machine.\n\nCopy code puts the whole machine on the clipboard as a short text: paint, wires and buttons too. Paste it into any chat. Whoever copies it presses Paste a code.\n\nIn an online room, To the room shows it to everybody at once, and they can keep it.\n\nPieces you kept have codes as well.", None),
        p("Puzzles", 0, "Twelve levels where an ordinary car will not do. Some have a rule: no wheels, no motors, at most six parts. Banned parts are grey on the bench.\n\nRed switches turn green when held. Some sit on walls, some have to be shot, and some want two pressed at once.\n\nEvery part is yours from the start. Each puzzle has two proven answers and far more besides. If you give up, it shows you one.", None),
        p("Wires and channels", 0, "The receiver has eight channels. A channel is one idea: drive, steer, lift.\n\nWire a channel to every motor that belongs to it. Every wire has its own strength and direction, so one stick can spin the left side forwards and the right side back.\n\nThen give the channel its buttons in the Wire panel. A motor can listen to several channels at once: drive on one, steer on another. That is how a machine without a steering wheel turns.", Some(|| rover(10, vec![(2, "wheel_m", Some("motor")), (7, "wheel_m", Some("motor"))]))),
        p("Making it nice to drive", 1, "Smoothing makes a channel answer gently: good for tall machines, bad for quick turns.\n\nToggle turns a button into a switch. Stay moves while you hold and keeps still when you let go: perfect for arms and cranes.\n\nA steering wire at half strength is much easier to drive than one at full.", None),
        p("Gaps and balance", 1, "The green mark under your machine is its balance point. While the front hangs over a gap, that point must stay behind the last wheels on the table.\n\nLonger is safer. Weight at the back helps the nose reach; once the front lands, the back can follow.", Some(|| Rover { len: 16, axles: vec![(1, "wheel_m", Some("motor")), (8, "wheel_m", Some("motor")), (14, "wheel_m", Some("motor"))], receiver: 2, weights: vec![0], batteries: 1 }.build(41))),
        p("Wheels and grip", 2, "A wheel can climb a step up to about half its height, if the wheels behind it push.\n\nGrip needs weight: a driven wheel with nothing on top just spins. Rubber grips, glide slips, spikes bite into anything but hard floors.\n\nBig wheels go faster but ask more from the motor.", Some(|| rover(12, vec![(2, "wheel_l", Some("motor")), (9, "wheel_l", Some("motor"))]))),
        p("Materials", 2, "Beams, bricks and plates can be plastic, wood, steel, rubber, foam or glide. Pick one in the Paint tool.\n\nSteel is four times as heavy as plastic. Foam weighs almost nothing and floats. Magnets only care about steel.\n\nMixed materials are the easiest way to move the balance point.", None),
        p("Gears", 5, "Gears mesh when they sit side by side in the same plane. A small gear driving a big one trades speed for strength: 8 teeth to 24 is three times stronger and three times slower.\n\nPut a small gear on the same axle as the big one, let that drive the next big one, and so on: three times three times three. There is no limit. Turn it round, big driving small, and the last axle races.\n\nMeshed gears turn opposite ways. Hold every axle: with an Axle Hub or Axle Block, or through a beam, with a piece of axle on each side of it. The worm gearbox is the extreme: eight times stronger, and nothing can push it back.", Some(|| Design::Geared { len: 12, wheel: "wheel_l" }.build(41))),
        p("Belts", 6, "A belt joins two pulleys that face the same way, however far apart. They turn the same way, unlike gears.\n\nA belt slips when it is overloaded, which can save a motor from stalling.", Some(belt_car)),
        p("Servos and steering", 4, "A servo does not spin: it goes to an angle and holds it. Hang the front wheels on two of them and you have steering like a car.\n\nThe servo hinge folds. Use it for ramps, scoops, legs and noses that lift.", Some(steered_car)),
        p("Springs", 15, "A shock lets a wheel move up and down while the machine stays level, so all wheels keep touching the ground. More weight needs a harder spring.", Some(sprung_car)),
        p("Tracks", 12, "A track grips along its whole length. It does not care about gaps shorter than itself, or about pipes and rubble.\n\nTwo tracks on two motors' worth of wires turn on the spot.", Some(|| Design::Crawler { long: true, weights: 1 }.build(41))),
        p("Ropes and winches", 12, "Ropes tie to rope eyes and winches. A rope only pulls. A bungee stretches and pulls back.\n\nA winch reels its rope in. Tied to an arm it is a crane; tied to a wall by a grapple it hauls you up cliffs.", Some(crane)),
        p("Grapples and magnets", 14, "A grapple fires a hook at whatever is in front. Keep holding to reel in. Push the other way to let go.\n\nMagnets pull towards steel and metal surfaces nearby. Sticky pads hold on to anything they touch.", Some(|| Design::Hooker { len: 12, wheel: "wheel_l" }.build(41))),
        p("Water", 22, "Things float when they weigh less than the water they push aside. Foam and floats help the most. Keep the heavy bits low and in the middle.\n\nWheels paddle a bit. Propellers push hard, but only under water.", Some(|| Design::Boat { len: 12, wheel: "wheel_l", propellers: 2, foam: true }.build(41))),
        p("Sensors and logic", 16, "Bumpers, distance eyes, tilt sensors and timers send signals, just like a channel does. Wire them with the Wire tool: sensor first, then what it powers.\n\nAnd, Or and Not gates combine signals. An eye looking down at the front, through a Not gate, stops the motors before the edge.", Some(careful_car)),
        p("Races and games", 0, "Race, battle, football... on the title screen has six games against robots. Every one can be played with friends too.\n\nRacetracks: laps, against robots or alone on time. Blue arrows push you. Your best lap is kept.\nGold rush: most studs when time runs out.\nKing of the hill: stay on top the longest.\nSumo: push the others off the table.\nFootball: two teams, five goals win.\n\nTake a ready-made machine or your own. For the track: big wheels close together turn best, a low machine stays on its wheels, and two batteries keep the motors strong.", None),
        p("Battles", 0, "In a battle machines break each other. Every part can take so much; then it comes off, with whatever only it held on.\n\nYou are out when your receiver breaks, when you leave the arena, or when you do not move for twelve seconds.\n\nSaws and drums go on a fast motor. Hammers and flippers go on a button. Spikes and rams only need speed. Hide the receiver, put armour round the wheels, and keep it low: what lies on its back has lost.\n\nReady-made robots are in the Garage.", None),
        p("Power", 8, "The receiver feeds about four ordinary motors. With more than that everything slows down together.\n\nA battery feeds the rest, and what it has to spare makes every motor, servo and piston stronger and faster: up to half as strong again. Use it to climb, to push, to lift, or just to go.\n\nThe panel on the right says how strong your machine is. Batteries are heavy: put them where you need weight anyway.", None),
    ]
}

fn belt_car() -> Build {
    let mut b = chassis("Belt Car", 10, 41);
    for side in [1, -1] {
        let rot = along_z(side > 0);
        let m = b.add("motor", [2, 0, side * 2], rot);
        let front = b.add("pulley_s", [2, 0, side * 3], rot);
        b.add("wheel_m", [2, 0, side * 4], rot);
        b.add("hub", [8, 0, side], rot);
        b.add("rod1", [8, 0, side * 2], rot);
        let back = b.add("pulley_s", [8, 0, side * 3], rot);
        b.add("wheel_m", [8, 0, side * 4], rot);
        b.toggle_belt(front, back).expect("pulleys line up");
        b.wire(DRIVE, m, -side as f32);
        b.wire(STEER, m, 1.0);
    }
    b.add("receiver", [4, 1, 0], Orient(0));
    b
}

fn steered_car() -> Build {
    let mut b = chassis("Steered Car", 12, 41);
    driven_axle(&mut b, 2, 0, "motor", "wheel_m");
    b.wires.retain(|w| w.from != Source::Channel(STEER));
    for z in [0, 1, -1] {
        b.add("beam1", [9, 1, z], Orient(0));
    }
    for side in [1, -1] {
        // The servo hangs from the end of the cross beam, its output pointing down.
        let s = b.add("servo", [9, 1, side * 2], facing(IVec3::NEG_Y));
        b.add("beam1", [9, 0, side * 2], Orient(0));
        b.add("hub", [9, 0, side * 3], along_z(side > 0));
        b.add("wheel_m", [9, 0, side * 4], along_z(side > 0));
        b.wire(STEER, s, 1.0);
    }
    b.add("receiver", [4, 1, 0], Orient(0));
    b
}

fn sprung_car() -> Build {
    let mut b = chassis("Springy", 12, 41);
    for x in [2, 9] {
        for side in [1, -1] {
            // Frame, spring down to a motor, wheel.
            b.add("beam1", [x, 0, side], Orient(0));
            b.add("beam1", [x, 0, side * 2], Orient(0));
            b.add("shock", [x, -1, side * 2], facing(IVec3::NEG_Y));
            let m = b.add("motor", [x, -3, side * 3], along_z(side > 0));
            b.add("wheel_l", [x, -3, side * 4], along_z(side > 0));
            b.wire(DRIVE, m, -side as f32);
            b.wire(STEER, m, 1.0);
        }
    }
    b.add("receiver", [5, 1, 0], Orient(0));
    b
}

fn crane() -> Build {
    let mut b = chassis("Crane", 12, 41);
    driven_axle(&mut b, 1, 0, "motor", "wheel_m");
    driven_axle(&mut b, 8, 0, "motor", "wheel_m");
    b.add("receiver", [1, 1, 0], Orient(0));
    b.add("weight", [3, 1, 0], Orient(0));
    b.add("pillar", [5, 1, 0], Orient(0));
    let top = b.bounds().map_or(4, |(_, hi)| hi.y);
    let winch = b.add("winch", [5, top + 1, 0], Orient(0));
    let weight = b.add("eye", [11, 1, 0], Orient(0));
    b.toggle_rope(winch, weight, RopeKind::Rope);
    b.wire(AUX, winch, 1.0);
    b
}

fn careful_car() -> Build {
    let mut b = rover(12, vec![(2, "wheel_m", Some("motor")), (9, "wheel_m", Some("motor"))]);
    b.name = "Careful Car".into();
    let eye = b.add("sensor", [12, 0, 0], facing(IVec3::NEG_Y));
    let not = b.add("gate_not", [7, 1, 0], Orient(0));
    let light = b.add("beacon", [8, 1, 0], Orient(0));
    if let Some(p) = b.get_mut(eye) { p.tune = 5.0 }
    b.toggle_wire(Source::Part(eye), not);
    b.toggle_wire(Source::Part(not), light);
    b
}

/// The machine a player gets when they ask for help on the first level: whole, but not wired.
pub fn starter() -> Build {
    let mut b = rover(10, vec![(2, "wheel_m", Some("motor")), (7, "wheel_m", None)]);
    b.name = "Starter".into();
    b.wires.clear();
    b.channels = oz_brick::control::blank_channels();
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use oz_brick::{control::{Ctl, Pad}, levels};

    #[test]
    fn every_example_in_the_handbook_works() {
        for page in pages() {
            let text = crate::controls::Controls::of(&crate::save::Settings::default()).fill(page.text, None);
            assert!(!text.is_empty() && text.len() < 700, "{}", page.title);
            let Some(make) = page.example else { continue };
            let b = make();
            let serious: Vec<_> = b.problems().into_iter().filter(|p| p.serious || p.text.contains("attached")).collect();
            assert!(serious.is_empty(), "{}: {serious:?}", page.title);
            assert!(crate::save::sound(&b), "{}", page.title);
            let start = levels::yard().start.x;
            let mut sim = oz_brick::sim::Sim::new(levels::yard().clone());
            let m = sim.add_machine(b, 0.0);
            sim.machines[m].pad = Pad::default().with(Ctl::LUp, 1.0);
            sim.run(3.0);
            assert!(sim.is_finite());
            let went = sim.receiver_at(m).unwrap().x - start;
            assert!(went > 4.0, "{} only went {went:.1} studs", page.title);
        }
    }

    #[test]
    fn the_starter_only_lacks_its_wiring() {
        let b = starter();
        assert!(b.wires.is_empty() && b.receiver().is_some());
        assert!(b.parts.iter().all(|p| p.def().unlock == 0), "the starter uses parts from day one");
    }
}
