//! Everything one can lay a hand on that is neither loot nor a bed: one table, one line for each. What the
//! button says, what is heard, what happens, for how long, and what a shot or a kick does to it. A new
//! prop is a line here, a shape in [`super::touch_shapes`] if nobody draws it yet, and a place in
//! [`crate::sim::furnish`].

use super::cues::Cue;

/// Red, green and blue, how strong and how many metres far.
pub type Glow = ([f32; 3], f32, f32);

/// Things to touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[rustfmt::skip]
pub enum Touchy {
    // What stood in the rooms already.
    Fridge, Wardrobe, Drawers, Cabinet, Counter, Table, Sofa, Television, Shelf, Tub, Box, Till, Plant, Hay, Basket,
    // What stands in them now as well.
    Toilet, Chair, Mirror, Curtain, Picture, Washer, Fan, Telephone, Clock, Typewriter, Globe, Candle, Fuses, Board, Darts, Pool, Jukebox, Arcade, MusicBox, Chandelier, Extinguisher, Cooler, Bottle, Duck, Doll,
    // At the front door.
    Doorbell, Mat, Letterbox, Gnome,
    // In the street.
    Vending, PhoneBox, Signals, Hydrant, Bench, Trolley, Tyre, Barrel, Ball, Can, DustBin, SeeSaw, Slide, Swing, Sign, Poster, GasBottle, Postbox, Valve, WriteWall, Neon,
    // What stood outside already.
    Wreck, LampPost, Statue, Container, Log, Grave, GraveLight, Scarecrow, WindPump, MotelSign, Plane, Shard, Tree, Stump, Crop, Frozen, Pram, Bear, Stall, Gong,
    // What grows.
    Flowers, Mushrooms,
    // What only a secret is made of.
    Hollow, RedBook, KeyBox, Combination, PaintedDoor, OldLamp, HandBell, Lift, LastStep, NumberRadio, Plaque, Organ, Niche,
    // The one thing to do at a place one comes across: `data/finds.rs` has the words of each.
    Handle,
    // One that plays, in kitchens and workshops.
    Radio,
}

/// What happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum Does {
    /// Nothing but the sound and the words.
    Speaks,
    /// It is on until it is put off, or until its time is over.
    Switches,
    /// What is on goes on to the next channel, station or song.
    Channel,
    /// It swings open, and shut again.
    Opens,
    /// It moves for a moment, and is still.
    Moves,
    /// One sits on it, until one gets up.
    Sits,
    /// It rolls away from whoever pushed it.
    Rolls,
    /// It goes to pieces, and somebody has put up another by and by.
    Breaks,
    /// It is picked, and grows again.
    Picks,
    /// There may be something small, once.
    Finds,
    /// Two tokens, and something falls out; or does not.
    Sells,
    /// It is shaken: sometimes for nothing, sometimes it falls on one.
    Shaken,
    /// A number is dialled.
    Dials,
    /// Three figures, and it opens.
    Cracks,
    /// Notes, one at a time.
    Keys,
    /// A small game of one button.
    Plays,
    /// Three darts.
    Throws,
    /// One stroke.
    Pots,
    /// All the lights of the house.
    Fuses,
    /// Something is written that others read.
    Writes,
    /// It sprays, and what burns near it does not burn any more.
    Sprays,
    /// Fuel, once.
    Siphons,
    /// It goes off.
    Bursts,
    /// It comes down.
    Falls,
    /// It is turned a quarter, and stays so for a while.
    Turns,
    /// What is under it can be seen.
    Lifts,
    /// Everybody near who plays along with it is the better for it.
    Music,
    /// It is told what stands there.
    Reads,
    /// Up, or to where there is no button for.
    Rides,
    /// Something is dug up.
    Digs,
}

/// Who draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// It stood there already.
    Already,
    /// It is part of the chunk.
    Still,
    /// It moves, and is drawn anew.
    Live,
}

/// How it moves while it is on, or has just been touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub enum Moves { Not, Shakes, Swings, Spins, Tips, Screen, Lights, Door, Runs, Burns }

/// One line of the table.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub what: Touchy,
    pub name: &'static str,
    /// What the button says, and what it says while it is on. Nothing: it is only for shots and kicks.
    pub tap: &'static str,
    pub again: &'static str,
    pub does: Does,
    /// What the second button says, and does.
    pub other: &'static str,
    pub others: Does,
    pub cue: Cue,
    /// What is heard when it goes off again.
    pub ends: Cue,
    /// What is heard of the second.
    pub other_cue: Cue,
    /// What comes of it in words: one of them, the same for all.
    pub says: &'static [&'static str],
    /// The same for the second.
    pub also: &'static [&'static str],
    /// Seconds until it is as it was.
    pub lasts: f32,
    /// Metres from which it is heard by what listens.
    pub noise: f32,
    /// Seconds of good cheer for those near.
    pub cheers: f32,
    pub glow: Option<Glow>,
    /// What a shot, a blow or a blast does to it.
    pub hit: Does,
    pub moves: Moves,
    pub drawn: Drawn,
    /// Metres over its foot, and before it, where it is looked at.
    pub high: f32,
    pub ahead: f32,
    /// Metres round that, in which a shot meets it.
    pub wide: f32,
    /// Half its width and depth and all its height, if one walks round it.
    pub hard: Option<[f32; 3]>,
}

/// Seconds something stays on that nobody puts off.
const A_WHILE: f32 = 240.0;
/// Seconds something moves that was only touched.
const A_MOMENT: f32 = 1.6;
/// Seconds until there is a new one of what was broken.
pub const MENDED: f32 = 600.0;
/// Metres.
const EARSHOT: f32 = 22.0;

const fn row(what: Touchy, name: &'static str, tap: &'static str, does: Does, cue: Cue, says: &'static [&'static str]) -> Row {
    Row { what, name, tap, again: "", does, other: "", others: Does::Speaks, cue, ends: Cue::Click, other_cue: Cue::Click, says, also: &[], lasts: A_MOMENT, noise: 0.0, cheers: 0.0, glow: None, hit: Does::Speaks, moves: Moves::Not, drawn: Drawn::Already, high: 0.8, ahead: 0.0, wide: 0.45, hard: None }
}
impl Row {
    const fn again(self, words: &'static str, ends: Cue) -> Self { Self { again: words, ends, lasts: A_WHILE, ..self } }
    const fn other(self, words: &'static str, others: Does, other_cue: Cue, also: &'static [&'static str]) -> Self { Self { other: words, others, other_cue, also, ..self } }
    const fn lasts(self, seconds: f32) -> Self { Self { lasts: seconds, ..self } }
    const fn noise(self, metres: f32) -> Self { Self { noise: metres, ..self } }
    const fn cheers(self, seconds: f32) -> Self { Self { cheers: seconds, ..self } }
    const fn glow(self, rgb: [f32; 3], power: f32, reach: f32) -> Self { Self { glow: Some((rgb, power, reach)), ..self } }
    const fn hit(self, does: Does) -> Self { Self { hit: does, ..self } }
    const fn moves(self, how: Moves) -> Self { Self { moves: how, ..self } }
    const fn still(self) -> Self { Self { drawn: Drawn::Still, ..self } }
    const fn live(self) -> Self { Self { drawn: Drawn::Live, ..self } }
    const fn at(self, high: f32, ahead: f32) -> Self { Self { high, ahead, ..self } }
    const fn wide(self, metres: f32) -> Self { Self { wide: metres, ..self } }
    const fn hard(self, half_wide: f32, half_deep: f32, tall: f32) -> Self { Self { hard: Some([half_wide, half_deep, tall]), ..self } }
}

const WARM: [f32; 3] = [1.0, 0.62, 0.28];
const COLD: [f32; 3] = [0.6, 0.85, 1.0];
const TUBE: [f32; 3] = [0.5, 0.75, 1.0];

/// All of them, in the order of [`Touchy`].
#[rustfmt::skip]
pub static TABLE: [Row; 102] = {
    use {Cue as C, Does as D, Moves as M, Touchy as T};
    [
        // ---- What stood in the rooms already: it is offered only once there is nothing left to take ----
        row(T::Fridge, "FRIDGE", "OPEN IT", D::Opens, C::DoorOpen, &["THE LIGHT STILL COMES ON. NOBODY KNOWS WHO PAYS FOR IT.", "ONE ONION. IT HAS PLANS.", "IT HUMS A LITTLE WHEN YOU LOOK AT IT."]).again("SHUT IT", C::DoorShut).glow(COLD, 0.5, 5.0).moves(M::Door).at(1.1, 0.36),
        row(T::Wardrobe, "WARDROBE", "KNOCK ON IT", D::Moves, C::Knock, &["NOTHING. GOOD.", "SOMETHING KNOCKS BACK. TWICE. POLITELY.", "HANGERS. ONLY HANGERS."]).at(1.2, 0.3),
        row(T::Drawers, "DRAWERS", "OPEN THE BOTTOM ONE", D::Opens, C::Creak, &["TAKEAWAY MENUS. SIX YEARS OF THEM.", "BATTERIES. DEAD. SOMEBODY KEPT THEM ANYWAY.", "A KEY TO SOMETHING. AREN'T WE ALL."]).again("SHUT IT", C::Creak).moves(M::Door).at(0.5, 0.26),
        row(T::Cabinet, "CABINET", "OPEN IT", D::Opens, C::DoorOpen, &["PLASTERS WITH DINOSAURS ON THEM", "TAKE ONE EVERY MORNING, IT SAYS. EVERY WHAT?"]).again("SHUT IT", C::DoorShut).moves(M::Door).at(1.2, 0.2),
        row(T::Counter, "COUNTER", "RING FOR SERVICE", D::Moves, C::Ding, &["NOBODY COMES. YOU ARE RELIEVED.", "SOMEWHERE A CHAIR IS PUSHED BACK. THEN IT IS QUIET.", "YOUR CALL IS IMPORTANT TO US"]).at(1.0, 0.1).noise(EARSHOT),
        row(T::Table, "TABLE", "KNOCK ON WOOD", D::Moves, C::Knock, &["IT CANNOT HURT", "THE TABLE DOES NOT ANSWER. THAT IS HOW YOU KNOW IT IS A TABLE."]).at(0.78, 0.2),
        row(T::Sofa, "SOFA", "SIT DOWN", D::Sits, C::Creak, &["IT REMEMBERS SOMEBODY HEAVIER"]).at(0.5, 0.2),
        row(T::Television, "TELEVISION", "TURN IT ON", D::Switches, C::Static, &[]).again("TURN IT OFF", C::Click).other("OTHER CHANNEL", D::Channel, C::Click, &[]).glow(TUBE, 0.7, 7.0).moves(M::Screen).at(0.75, 0.24).noise(12.0).hit(D::Breaks).cheers(60.0),
        row(T::Shelf, "BOOKSHELF", "TAKE A BOOK DOWN", D::Reads, C::Page, &["SUNBURN AND YOU. IT IS A THIN BOOK.", "HOW TO MAKE FRIENDS. SOMEBODY UNDERLINED ALL OF IT.", "THE LAST PAGE IS TORN OUT. SOMEBODY WROTE: THE BUTLER.", "A FIELD GUIDE TO BIRDS. ALL OF THEM CROSSED OUT BUT ONE.", "AN ATLAS. MOST OF IT IS BLUE. THAT WAS THE SEA."]).at(1.3, 0.2),
        row(T::Tub, "BATH", "SIT IN IT", D::Sits, C::Creak, &["DRY. DIGNIFIED. PRIVATE."]).at(0.5, 0.0).other("RUN THE WATER", D::Moves, C::Splash, &["BROWN, THEN RED, THEN A SPIDER WITH LUGGAGE", "COLD. ALWAYS HAS BEEN."]),
        row(T::Box, "BOX", "DRUM ON IT", D::Moves, C::WoodHit, &["TA-DA", "EMPTY THINGS SOUND BEST"]).at(0.8, 0.1).cheers(20.0),
        row(T::Till, "TILL", "RING IT UP", D::Moves, C::Ding, &["NO SALE", "TOTAL: EVERYTHING", "THE DRAWER SPRINGS OUT. A MOTH PAYS AND LEAVES."]).at(1.05, 0.2).noise(12.0),
        row(T::Plant, "PLANT", "TALK TO IT", D::Speaks, C::Creak, &["IT LISTENS. THAT IS MORE THAN MOST.", "YOU TELL IT ABOUT THE SUN. IT LEANS IN.", "A LEAF FALLS OFF. IT IS NOT A CRITICISM."]).other("WATER IT", D::Moves, C::Splash, &["IT DRINKS LIKE SOMEBODY WHO HAD GIVEN UP", "A LITTLE GREENER. OR IT IS THE LAMP."]).at(0.9, 0.0).cheers(40.0),
        row(T::Hay, "HAY", "LIE BACK IN IT", D::Sits, C::StepSoft, &["IT SMELLS OF AUGUST. YOU HAD FORGOTTEN AUGUST."]).at(0.8, 0.0).cheers(60.0),
        row(T::Basket, "BIN", "KICK IT", D::Moves, C::Clang, &["PAPER. LETTERS THAT BEGIN DEAR, AND STOP."]).at(0.6, 0.0).moves(M::Shakes).noise(EARSHOT).hit(D::Moves),
        // ---- What stands in them now as well ----
        row(T::Toilet, "TOILET", "SIT DOWN", D::Sits, C::Creak, &["THE LAST QUIET PLACE ON EARTH", "SOMEBODY LEFT A CROSSWORD. SEVEN DOWN: MORNING."]).at(0.55, 0.25).other("FLUSH", D::Moves, C::Flush, &["IT WORKS. NINE YEARS, AND IT WORKS.", "DOWN IT GOES. SOMEWHERE A PIPE SAYS THANK YOU."]).still().hard(0.22, 0.34, 0.8),
        row(T::Chair, "CHAIR", "SIT DOWN", D::Sits, C::Creak, &[]).at(0.55, 0.0).wide(0.35).still(),
        row(T::Mirror, "MIRROR", "LOOK AT YOURSELF", D::Reads, C::Creak, &["A MACHINE LOOKS BACK. IT LOOKS TIRED. IT LOOKS LIKE YOU.", "YOU WAVE. IT WAVES. A LITTLE LATE.", "STILL YOU. YOU CHECK AGAIN. STILL YOU."]).at(1.45, 0.05).live().hit(D::Breaks),
        row(T::Curtain, "CURTAIN", "OPEN IT", D::Opens, C::Whoosh, &["DARK OUT. IT SAVES ON CURTAINS.", "SOMEBODY STOOD THERE. NOW SOMEBODY DOES NOT."]).again("DRAW IT", C::Whoosh).at(1.5, 0.08).live().moves(M::Door),
        row(T::Picture, "PICTURE", "STRAIGHTEN IT", D::Turns, C::Creak, &["BETTER. NOW THE WALL IS CROOKED.", "A BEACH. FOUR PEOPLE, SQUINTING. LUCKY THEM.", "IT WAS HIDING A PALER SQUARE OF WALL. THAT WAS ALL."]).at(1.55, 0.04).lasts(420.0).live().hit(D::Falls).cheers(20.0),
        row(T::Washer, "WASHING MACHINE", "START IT", D::Switches, C::Click, &["IT EATS ONE SOCK AND BEGINS", "FORTY DEGREES. YOU PUT A HAND ON IT AND LEAVE IT THERE."]).again("STOP IT", C::Thunk).lasts(75.0).at(0.7, 0.32).live().moves(M::Shakes).hard(0.32, 0.32, 0.86).noise(16.0),
        row(T::Fan, "FAN", "TURN IT ON", D::Switches, C::Click, &["A BREEZE. AS IF IT WERE EVER TOO WARM.", "IT TURNS ITS HEAD. NO. NO. NO."]).again("TURN IT OFF", C::Click).at(1.1, 0.0).live().moves(M::Spins).hit(D::Breaks),
        row(T::Telephone, "TELEPHONE", "LIFT IT", D::Reads, C::Dial, &["A TONE. SOMEBODY STILL PAYS THE LINE.", "BREATHING. THEN: SORRY, WRONG NUMBER.", "THE TIME IS NINE FORTY. THE TIME IS NINE FORTY."]).at(0.95, 0.1).other("DIAL A NUMBER", D::Dials, C::Dial, &[]).still(),
        row(T::Clock, "CLOCK", "WIND IT", D::Moves, C::Tick, &["IT SAYS NINE FORTY. IT SAYS IT WITH CONFIDENCE.", "TICK. YOU HAD FORGOTTEN IT DOES THAT. TOCK."]).at(1.5, 0.1).lasts(20.0).live().moves(M::Swings).hit(D::Breaks),
        row(T::Typewriter, "TYPEWRITER", "TYPE SOMETHING", D::Moves, C::Tick, &["ALL WORK AND NO SUN MAKES", "DEAR SIR OR MADAM OR WHAT IS LEFT", "THE QUICK BROWN FOX JUMPS OVER. NOBODY SAW IT AGAIN."]).at(0.95, 0.1).still().noise(10.0),
        row(T::Globe, "GLOBE", "SPIN IT", D::Moves, C::Whoosh, &["YOUR FINGER LANDS ON THE SEA. AGAIN.", "HALF OF IT WAS ALWAYS DARK. THEN THE OTHER HALF TOO.", "SOMEBODY DREW A LITTLE HOUSE ON IT. HERE, IT SAYS."]).at(1.0, 0.0).lasts(6.0).live().moves(M::Spins).cheers(20.0),
        row(T::Candle, "CANDLE", "LIGHT IT", D::Switches, C::Sizzle, &["SMALL. STUBBORN. YOURS."]).again("BLOW IT OUT", C::Whoosh).glow(WARM, 0.45, 6.0).at(0.9, 0.0).live().moves(M::Burns).cheers(60.0).hit(D::Breaks).wide(0.2),
        row(T::Fuses, "FUSE BOX", "THROW THE BIG SWITCH", D::Fuses, C::Thunk, &["EVERY LAMP IN THE HOUSE THINKS ABOUT IT"]).at(1.4, 0.1).still().noise(12.0),
        row(T::Board, "BLACKBOARD", "READ IT", D::Reads, C::Page, &["THERE WILL BE A TEST ON MONDAY"]).at(1.3, 0.06).other("WRITE ON IT", D::Writes, C::Creak, &[]).still(),
        row(T::Darts, "DARTBOARD", "THROW THREE", D::Throws, C::Click, &[]).at(1.6, 0.06).still().hit(D::Speaks).wide(0.3),
        row(T::Pool, "POOL TABLE", "TAKE A SHOT", D::Pots, C::Ding, &[]).at(0.85, 0.0).still().hard(1.1, 0.62, 0.85),
        row(T::Jukebox, "JUKEBOX", "PLAY A SONG", D::Music, C::Thunk, &["B7. EVERYBODY ALWAYS CHOSE B7.", "THE NEEDLE FINDS THE SCRATCH AND FORGIVES IT"]).again("ENOUGH", C::Thunk).other("OTHER SONG", D::Channel, C::Thunk, &[]).lasts(90.0).glow([1.0, 0.45, 0.7], 0.8, 8.0).moves(M::Lights).at(1.1, 0.3).still().hard(0.4, 0.3, 1.5).noise(EARSHOT).cheers(240.0),
        row(T::Arcade, "ARCADE MACHINE", "PLAY", D::Plays, C::Accept, &[]).at(1.2, 0.3).still().moves(M::Screen).hard(0.36, 0.4, 1.8).glow([0.5, 1.0, 0.7], 0.5, 5.0).cheers(90.0),
        row(T::MusicBox, "MUSIC BOX", "WIND IT UP", D::Music, C::Tick, &["SOMETHING SMALL TURNS ON ONE LEG"]).again("SHUT IT", C::Click).lasts(16.0).at(0.92, 0.0).still().moves(M::Spins).cheers(120.0).wide(0.2),
        row(T::Chandelier, "CHANDELIER", "", D::Falls, C::Glass, &["THAT WAS SOMEBODY'S PRIDE"]).at(-0.4, 0.0).live().glow(WARM, 0.7, 10.0).hit(D::Falls).wide(0.5).noise(30.0),
        row(T::Extinguisher, "FIRE EXTINGUISHER", "SPRAY IT", D::Sprays, C::Spray, &["PULL. AIM. FEEL IMPORTANT."]).at(0.9, 0.12).lasts(4.0).still().hit(D::Sprays).noise(16.0),
        row(T::Cooler, "WATER COOLER", "HAVE A CUP", D::Moves, C::Splash, &["GLUG. IT IS THE ONLY COLLEAGUE LEFT.", "WARM. IT HAS HEARD EVERYTHING."]).at(1.0, 0.16).live().hard(0.18, 0.18, 1.25).cheers(20.0).hit(D::Breaks),
        row(T::Bottle, "BOTTLES", "BLOW ACROSS ONE", D::Moves, C::Whistle, &["A LOW NOTE. SOMETHING FAR OFF ANSWERS."]).at(0.98, 0.0).live().hit(D::Breaks).wide(0.24).noise(14.0),
        row(T::Duck, "DUCK", "SQUEEZE IT", D::Moves, C::Quack, &["QUACK", "IT HAS SEEN THINGS. QUACK."]).at(0.08, 0.0).wide(0.2).live().moves(M::Shakes).hit(D::Moves).cheers(30.0),
        row(T::Doll, "DOLL", "PICK IT UP", D::Moves, C::Creak, &["MAMA", "THE EYES OPEN. THEY SHUT AGAIN. IT HAS DECIDED.", "IT IS WARM. THAT IS NOT RIGHT."]).at(0.2, 0.0).wide(0.25).live().moves(M::Tips),
        // ---- At the front door ----
        row(T::Doorbell, "DOORBELL", "RING", D::Moves, C::Chime, &["DING DONG. THE HOUSE HOLDS ITS BREATH.", "WE ARE NOT AT HOME, SAYS A VOICE THAT IS", "NOBODY. NOBODY AGAIN. NOBODY, BUT CLOSER."]).at(1.3, 0.05).other("KNOCK", D::Moves, C::Knock, &["KNOCK KNOCK"]).still().noise(14.0),
        row(T::Mat, "DOORMAT", "LOOK UNDER IT", D::Lifts, C::Whoosh, &["WOODLICE. THEY WERE SLEEPING.", "NOTHING. BUT YOU HAD TO.", "THE SAME WORD, WRITTEN BACKWARDS: EMOCLEW"]).at(0.05, 0.0).lasts(20.0).live().moves(M::Tips).wide(0.4),
        row(T::Letterbox, "LETTERBOX", "LOOK IN", D::Opens, C::Clang, &["A BILL. FINAL NOTICE. IT IS THE FOURTH.", "A POSTCARD: WEATHER LOVELY. WISH YOU WERE HERE."]).again("SHUT IT", C::Click).lasts(30.0).at(1.0, 0.1).still().moves(M::Door),
        row(T::Gnome, "GNOME", "TURN IT", D::Turns, C::Creak, &["IT WAS LOOKING AT YOU. NOW IT IS LISTENING.", "HE KNOWS", "NOT ME, SAYS THE GNOME'S FACE"]).at(0.35, 0.0).lasts(300.0).live().hit(D::Breaks).wide(0.28),
        // ---- In the street ----
        row(T::Vending, "VENDING MACHINE", "BUY SOMETHING. 2 TOKENS", D::Sells, C::Coin, &["THUNK", "IT THINKS. THUNK."]).at(1.2, 0.36).live().hard(0.5, 0.38, 1.9).glow([0.75, 0.9, 1.0], 0.6, 7.0).moves(M::Shakes).other("SHAKE IT", D::Shaken, C::Clang, &["IT ROCKS. IT ROCKS BACK. IT REMEMBERS YOUR FACE."]).noise(EARSHOT).hit(D::Moves).wide(0.6),
        row(T::PhoneBox, "TELEPHONE", "LIFT IT", D::Reads, C::Dial, &["THE NUMBER YOU HAVE REACHED HAS NOT REACHED YOU", "SOMEBODY IS SINGING, VERY FAR AWAY FROM THE RECEIVER", "PLEASE HOLD. YOU ARE NUMBER ONE IN THE QUEUE."]).at(1.4, 0.0).other("DIAL A NUMBER", D::Dials, C::Dial, &[]).still().hard(0.46, 0.46, 2.3),
        row(T::Signals, "TRAFFIC LIGHT", "PRESS THE BUTTON", D::Switches, C::Click, &["WAIT", "THE MAN IS RED. HE HAS BEEN RED FOR NINE YEARS."]).again("PRESS IT AGAIN", C::Click).lasts(24.0).at(1.1, 0.1).live().moves(M::Lights).hit(D::Breaks).hard(0.1, 0.1, 3.0).glow([1.0, 0.15, 0.1], 0.5, 9.0).wide(0.35),
        row(T::Hydrant, "HYDRANT", "OPEN IT", D::Sprays, C::Splash, &["A FOUNTAIN. THE CHILDREN WOULD HAVE LOVED IT."]).at(0.6, 0.0).lasts(18.0).still().hit(D::Sprays).hard(0.16, 0.16, 0.7).noise(EARSHOT).cheers(60.0),
        row(T::Bench, "BENCH", "SIT DOWN", D::Sits, C::Creak, &["THE VIEW HAS CHANGED"]).at(0.6, 0.0).still().wide(0.6),
        row(T::Trolley, "TROLLEY", "PUSH IT", D::Rolls, C::Clang, &["ONE WHEEL HAS OTHER IDEAS"]).at(0.8, 0.0).live().hit(D::Rolls).noise(EARSHOT).cheers(20.0),
        row(T::Tyre, "TYRE", "ROLL IT", D::Rolls, C::Tyre, &["OFF IT GOES. FREE."]).at(0.4, 0.0).live().hit(D::Rolls),
        row(T::Barrel, "BARREL", "ROLL IT", D::Rolls, C::Clang, &["EMPTY. IT WILL TELL EVERYBODY."]).at(0.6, 0.0).live().hit(D::Rolls).noise(28.0),
        row(T::Ball, "BALL", "KICK IT", D::Rolls, C::Kick, &[]).at(0.2, 0.0).wide(0.25).live().hit(D::Rolls).cheers(40.0),
        row(T::Can, "CAN", "KICK IT", D::Rolls, C::Clang, &[]).at(0.08, 0.0).wide(0.2).live().hit(D::Rolls).noise(16.0),
        row(T::DustBin, "DUSTBIN", "KICK IT OVER", D::Falls, C::Clang, &["THE WHOLE STREET HEARD THAT. THE WHOLE STREET WAS EMPTY. YOU HOPE."]).at(0.8, 0.0).lasts(200.0).live().hit(D::Falls).noise(32.0),
        row(T::SeeSaw, "SEE-SAW", "SIT ON IT", D::Sits, C::Squeak, &["DOWN. IT TAKES TWO TO GO UP."]).at(0.55, 1.2).live().moves(M::Tips).cheers(60.0),
        row(T::Slide, "SLIDE", "GO DOWN IT", D::Sits, C::Whoosh, &["WHEEE, YOU SAY, QUIETLY"]).at(1.2, -0.9).still().cheers(120.0),
        row(T::Swing, "SWING", "SIT ON IT", D::Sits, C::Squeak, &["HIGHER. NOBODY IS WATCHING."]).at(0.7, 0.0).live().moves(M::Swings).cheers(120.0),
        row(T::Sign, "SIGN", "READ IT", D::Reads, C::Clang, &["ONE WAY. IT ALWAYS WAS.", "NO STOPPING. NO SUN. SOMEBODY ADDED THE SECOND PART.", "DEER. IT DOES NOT SAY WHAT KIND.", "SLOW. CHILDREN. SLOWER NOW."]).at(1.9, 0.05).still().hit(D::Moves).noise(18.0).wide(0.35).hard(0.06, 0.06, 2.2),
        row(T::Poster, "POSTER", "READ IT", D::Reads, C::Page, &["LOST: SUN. ANSWERS TO NOTHING. REWARD.", "TONIGHT ONLY. IT HAS BEEN TONIGHT EVER SINCE.", "KEEP CALM. THE REST IS TORN OFF.", "HAVE YOU SEEN THIS CAT? THE CAT HAS SEEN YOU."]).at(1.5, 0.04).still(),
        row(T::GasBottle, "GAS BOTTLE", "KNOCK ON IT", D::Moves, C::Ring, &["FULL. STEP AWAY FROM IT, THINKS YOUR HAND."]).at(0.5, 0.0).live().hit(D::Bursts).hard(0.2, 0.2, 0.75),
        row(T::Postbox, "POSTBOX", "LISTEN AT THE SLOT", D::Speaks, C::Creak, &["LETTERS, WAITING. THEY RUSTLE WHEN YOU LEAN IN.", "NEXT COLLECTION: TUESDAY"]).at(1.1, 0.24).still().hard(0.24, 0.24, 1.4),
        row(T::Valve, "VALVE", "TURN IT", D::Sprays, C::Creak, &["A HISS. SOMEWHERE A HOUSE GETS A LITTLE LESS WARM."]).at(0.8, 0.1).lasts(8.0).live().moves(M::Spins).noise(16.0).hit(D::Sprays),
        row(T::WriteWall, "WALL", "READ IT", D::Reads, C::Page, &["THERE IS CHALK. THERE IS ROOM."]).at(1.4, 0.06).other("WRITE ON IT", D::Writes, C::Creak, &[]).still().hard(1.1, 0.1, 2.1),
        row(T::Neon, "NEON SIGN", "", D::Switches, C::Buzz, &[]).at(0.0, 0.0).hit(D::Breaks).wide(0.6).lasts(90.0).noise(14.0),
        // ---- What stood outside already ----
        row(T::Wreck, "WRECK", "HONK", D::Moves, C::CarHorn, &["IT STILL HAS THAT IN IT", "SOMEBODY ELSE HONKS, STREETS AWAY. IT IS NOT A CAR."]).at(1.0, 0.3).noise(60.0).other("SIPHON WHAT IS LEFT", D::Siphons, C::Splash, &["A MOUTHFUL. YOU SPIT. NOTHING ELSE COMES."]).hit(D::Moves).wide(1.15),
        row(T::LampPost, "LAMP POST", "", D::Moves, C::Ring, &[]).at(5.2, 0.0).hit(D::Breaks).wide(0.4),
        row(T::Statue, "STATUE", "READ THE PLATE", D::Reads, C::Page, &["TO THE ONE WHO STAYED. THE NAME IS WORN OFF BY HANDS."]).at(1.3, 0.6).hit(D::Moves).wide(0.6),
        row(T::Container, "CONTAINER", "BANG ON IT", D::Moves, C::Blast, &["BOOM. IT GOES ON FOR A WHILE IN THERE.", "SOMETHING INSIDE TURNS OVER AND GOES BACK TO SLEEP"]).at(1.2, 0.1).noise(40.0).hit(D::Moves).wide(0.8),
        row(T::Log, "LOG", "SIT BY THE FIRE", D::Sits, C::StepWood, &[]).at(0.4, 0.0).cheers(60.0),
        row(T::Grave, "GRAVE", "READ IT", D::Reads, C::Page, &["HERE LIES SOMEBODY WHO WAS ALWAYS EARLY", "BELOVED. THE REST IS MOSS.", "I TOLD YOU IT WAS GETTING DARK", "GONE TO WHERE THE LIGHT WENT", "HE LEFT THE STOVE ON. NOW WE ARE GLAD."]).at(0.7, 0.1).other("LAY A STONE ON IT", D::Moves, C::Click, &["IT IS WHAT PEOPLE DO"]),
        row(T::GraveLight, "CANDLE", "LIGHT IT", D::Switches, C::Sizzle, &["SOMEBODY LIT IT LAST TIME TOO"]).again("BLOW IT OUT", C::Whoosh).glow(WARM, 0.45, 7.0).at(0.3, 0.0).lasts(90.0).moves(M::Burns).cheers(30.0).wide(0.2).still(),
        row(T::Scarecrow, "SCARECROW", "TURN IT ROUND", D::Turns, C::Creak, &["IT WILL TURN BACK. IT ALWAYS DOES.", "IT DOES NOT WEIGH WHAT STRAW WEIGHS"]).at(1.5, 0.15).lasts(400.0).live().hit(D::Moves).hard(0.12, 0.12, 2.0),
        row(T::WindPump, "WIND PUMP", "LET IT TURN", D::Switches, C::Creak, &["CREAK. CREAK. IT WAS ONLY WAITING TO BE ASKED."]).again("STOP IT", C::Creak).at(1.4, 0.7).live().moves(M::Spins).noise(16.0),
        row(T::MotelSign, "MOTEL SIGN", "", D::Switches, C::Buzz, &[]).at(6.0, 0.2).hit(D::Breaks).wide(1.2),
        row(T::Plane, "FLIGHT 41", "KNOCK", D::Moves, C::Ring, &["PLEASE REMAIN SEATED, SAYS SOMEBODY IN THERE. IT IS A RECORDING. YOU THINK.", "THE CAPTAIN HAS TURNED ON THE SIGN"]).at(1.4, 1.75).noise(20.0).hit(D::Moves).wide(1.6),
        row(T::Shard, "GLASS", "STRIKE IT", D::Moves, C::Note, &[]).at(1.3, 0.35).wide(0.6).hit(D::Moves).noise(12.0),
        row(T::Tree, "TREE", "", D::Moves, C::Creak, &[]).at(1.4, 0.0).wide(0.4).hit(D::Moves),
        row(T::Stump, "STUMP", "SIT DOWN", D::Sits, C::StepWood, &["COUNT THE RINGS. THE LAST NINE ARE VERY THIN."]).at(0.4, 0.0),
        row(T::Crop, "CROP", "PICK SOME", D::Picks, C::Pick, &["GREY, AND IT GREW IN THE DARK. RESPECT."]).at(0.5, 0.0).lasts(MENDED),
        row(T::Frozen, "SOMEBODY", "SAY SOMETHING", D::Speaks, C::Creak, &["THEY DO NOT ANSWER. THEY SEEM TO HAVE HEARD.", "YOU SAY YOUR NAME. IT HANGS THERE A WHILE.", "GOOD EVENING, YOU SAY. IT IS, IN A WAY.", "STILL WARM? NO. ONLY YOUR HAND."]).at(1.2, 0.0).cheers(30.0),
        row(T::Pram, "PRAM", "ROCK IT", D::Moves, C::Creak, &["IT IS EMPTY. YOU ROCK IT ANYWAY.", "SOMETHING IN IT YAWNS"]).at(0.9, 0.0),
        row(T::Bear, "BEAR", "HUG IT", D::Speaks, C::StepSoft, &["IT HAS ONE EYE AND NO COMPLAINTS", "YOU ARE HOLDING ON A LITTLE LONGER THAN PLANNED. SO IS IT."]).at(0.25, 0.0).cheers(90.0).wide(0.25),
        row(T::Stall, "STALL", "RING THE LITTLE BELL", D::Moves, C::Ding, &["ONE MOMENT, SAYS EVERYBODY AT ONCE"]).at(1.1, 0.4),
        row(T::Gong, "THING", "KNOCK ON IT", D::Moves, C::Clang, &["SOLID. WHOEVER MADE IT MEANT IT.", "IT RINGS FOR LONGER THAN IT SHOULD"]).at(1.2, 0.3).noise(18.0).hit(D::Moves),
        // ---- What grows ----
        row(T::Flowers, "FLOWERS", "PICK ONE", D::Picks, C::Pick, &["PALE, AND IT SMELLS OF NOTHING AT ALL. LOVELY.", "HE LOVES ME. THE SUN LOVES ME NOT."]).at(0.2, 0.0).lasts(MENDED).live().cheers(90.0).wide(0.3),
        row(T::Mushrooms, "MUSHROOMS", "PICK THEM", D::Picks, C::Pick, &["THE ONLY ONES WHO LIKE IT LIKE THIS"]).at(0.12, 0.0).lasts(MENDED).live().glow([0.4, 1.0, 0.75], 0.3, 4.0).wide(0.3),
        // ---- What only a secret is made of ----
        row(T::Hollow, "WALL", "KNOCK ON IT", D::Speaks, C::Hollow, &["HOLLOW. SOMEBODY PAPERED OVER SOMETHING."]).at(1.3, 0.05).live().hit(D::Breaks).wide(0.6).lasts(MENDED),
        row(T::RedBook, "RED BOOK", "PULL IT", D::Opens, C::Creak, &["IT IS NOT A BOOK"]).again("PUSH IT BACK", C::Creak).at(1.4, 0.1).live().moves(M::Tips).wide(0.2),
        row(T::KeyBox, "LOCKED BOX", "TRY THE LID", D::Speaks, C::Locked, &["LOCKED. A SMALL LOCK. A KEY FROM UNDER SOMETHING WOULD DO."]).at(0.35, 0.0).still().hard(0.3, 0.2, 0.4).hit(D::Speaks),
        row(T::Combination, "SAFE WITH A DIAL", "TURN THE DIAL", D::Cracks, C::Click, &[]).at(0.7, 0.36).still().hard(0.4, 0.36, 0.95).hit(D::Speaks),
        row(T::PaintedDoor, "PAINTED DOOR", "KNOCK", D::Speaks, C::Knock, &["IT IS PAINT. GOOD PAINT. NOT NOW, IT SEEMS TO SAY."]).at(1.2, 0.06).still(),
        row(T::OldLamp, "LAMP", "TURN IT ON", D::Switches, C::Click, &[]).again("TURN IT OFF", C::Click).glow(WARM, 0.55, 6.0).at(1.0, 0.0).still().moves(M::Burns).wide(0.25).hard(0.1, 0.1, 1.1),
        row(T::HandBell, "BELL", "RING IT", D::Moves, C::Bell, &[]).at(1.4, 0.0).live().moves(M::Swings).lasts(4.0).hard(0.1, 0.1, 2.0).noise(30.0).hit(D::Moves),
        row(T::Lift, "LIFT", "PRESS THE BUTTON", D::Speaks, C::Ding, &["THE DOORS THINK ABOUT IT. OUT OF ORDER, SAYS A SMALL SIGN, POLITELY.", "SOMEWHERE ABOVE, SOMETHING STOPS BETWEEN TWO FLOORS"]).at(1.2, 0.08).other("PRESS A NUMBER", D::Cracks, C::Click, &[]).still(),
        row(T::LastStep, "FOOTPRINT", "DIG", D::Digs, C::Dig, &["THE STEPS END HERE. THE GROUND DOES NOT."]).at(0.05, 0.0).wide(0.3).still(),
        row(T::NumberRadio, "RADIO", "LISTEN", D::Switches, C::Static, &[]).again("TURN IT OFF", C::Click).glow([1.0, 0.7, 0.3], 0.35, 4.0).at(0.95, 0.12).still().moves(M::Lights).lasts(60.0).noise(12.0),
        row(T::Plaque, "WRITING", "READ IT", D::Reads, C::Page, &[]).at(1.0, 0.05).still(),
        row(T::Organ, "OLD ORGAN", "PLAY NOTES", D::Keys, C::Note, &[]).at(1.0, 0.3).still().hard(0.75, 0.3, 1.5),
        row(T::Niche, "NICHE", "", D::Speaks, C::Creak, &[]).at(1.0, 0.0),
        row(T::Handle, "HANDLE", "USE IT", D::Speaks, C::Click, &[]).at(0.0, 0.0),
        row(T::Radio, "RADIO", "TURN IT ON", D::Switches, C::Click, &[]).again("TURN IT OFF", C::Click).other("OTHER STATION", D::Channel, C::Static, &[]).glow([1.0, 0.7, 0.3], 0.35, 4.0).at(0.95, 0.12).still().moves(M::Lights).noise(12.0).cheers(60.0),
    ]
};
const _: () = assert!(TABLE.len() == Touchy::Radio as usize + 1);

/// What a programme, a shop or a phone may say when nobody dials: the same for all.
pub const ANSWERS: [&str; 6] = ["IT RINGS. IT RINGS. SOMEBODY LIFTS IT, AND LISTENS, AND PUTS IT DOWN.", "NO SUCH NUMBER. NO SUCH STREET. NO SUCH TOWN.", "THANK YOU FOR CALLING THE SUN. ALL OUR RAYS ARE BUSY.", "HELLO? HELLO? NO, YOU HANG UP.", "THE TIME IS NINE FORTY", "A CHILD COUNTS TO FORTY-ONE, AND GIGGLES"];

impl Touchy {
    pub const MANY: usize = TABLE.len();

    /// Its line in the table.
    pub fn row(self) -> &'static Row { &TABLE[self as usize] }
}

/// What can be written on a wall or a board without a keyboard: a word from each, and it is a sentence.
pub const WORDS: [&[&str]; 3] = [
    &["WE WERE HERE", "GO NORTH", "DO NOT TRUST", "BEWARE OF", "THANK YOU FOR", "I MISS", "LOOK BEHIND", "MEET ME BY", "ALL HAIL", "WHO ATE", "NEVER WAKE", "BE KIND TO"],
    &["THE GNOME", "THE SOUP", "THE LAMP", "THE TRAIN", "THE SUN", "MARROW", "THE DUCKS", "EACH OTHER", "THE THIRD DOOR", "NOBODY", "THE FRIDGE", "MY FRIENDS"],
    &["", "AT NIGHT", "AT NINE FORTY", "AGAIN", "PLEASE", "FOR EVER", "AND RUN", "I MEAN IT", "HA HA HA", "UNTIL MORNING"],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_where_its_number_says_and_says_something() {
        for (n, r) in TABLE.iter().enumerate() {
            assert_eq!(r.what as usize, n, "{:?} is out of order", r.what);
            assert!(!r.name.is_empty() && r.lasts > 0.0 && r.wide > 0.0, "{:?}", r.what);
            assert!(!r.tap.is_empty() || r.hit != Does::Speaks || r.what == Touchy::Niche, "{:?} can neither be used nor hit", r.what);
            assert!(r.tap.len() <= 28 && r.other.len() <= 28, "{:?}: too long for a prompt", r.what);
            assert!(r.says.iter().chain(r.also).all(|s| s.len() <= 90 && *s == s.to_uppercase()), "{:?}", r.what);
            // What goes on and off says how it goes off.
            assert!(r.tap.is_empty() || matches!(r.does, Does::Switches | Does::Opens | Does::Music) == !r.again.is_empty(), "{:?}", r.what);
        }
    }

    #[test]
    fn nothing_stays_as_it_was_left_for_ever() {
        assert!(TABLE.iter().all(|r| r.lasts <= MENDED));
    }
}
