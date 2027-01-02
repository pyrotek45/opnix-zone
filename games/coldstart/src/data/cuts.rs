//! The films of the long story: what is seen and said in each, shot by shot. How they are put before the eye is up to
//! `client::cuts`.

use super::{cues::Cue, lore::{ACTS, CHAPTERS, ENDS, act_of}};
use crate::sim::story::Beat;

/// Where a shot is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    /// Where it happens in the world: nought is the thing found, and whoever found it is there as well.
    Here,
    /// A city on the evening it went dark: how far that is goes from nought to one.
    City,
    /// The small room with the switch. Nought: it is up. One: it is down.
    Booth,
    /// The hall in which everybody was put away, and at the end of it one core more.
    Hall,
    /// The road south, and MARROW on it.
    Road,
    /// The one who collects, in the middle of what it has.
    Throne,
    /// The same city, with a sun that comes up.
    Morning,
    /// Nothing but words: a part of the story begins.
    Card,
}

/// One look at something, from one place to another.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub stage: Stage,
    /// Where the eye begins and ends, and what it looks at then, in metres from the middle of the stage.
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub look: [f32; 3],
    pub and: [f32; 3],
    pub seconds: f32,
    /// How far what happens on the stage has come at the beginning and at the end.
    pub acts: (f32, f32),
    pub who: &'static str,
    pub words: &'static str,
    pub cue: Option<Cue>,
}

/// Seconds a shot lasts besides the time it takes to read what is said in it, and seconds for each letter.
const LOOKS: f32 = 2.2;
const READS: f32 = 0.050;

const fn shot(stage: Stage, (from, to): ([f32; 3], [f32; 3]), (look, and): ([f32; 3], [f32; 3]), acts: (f32, f32), who: &'static str, words: &'static str, cue: Option<Cue>) -> Shot {
    Shot { stage, from, to, look, and, seconds: LOOKS + READS * words.len() as f32, acts, who, words, cue }
}

const M: &str = "MARROW";
const P: &str = "A POLITE VOICE";
const NOBODY: &str = "";

/// From a little way off, closer.
const NEARER: ([f32; 3], [f32; 3]) = ([1.3, 1.9, 4.2], [0.8, 1.5, 2.6]);
/// Round it, at the height of somebody's eyes.
const ROUND: ([f32; 3], [f32; 3]) = ([-2.9, 1.5, 1.9], [-1.0, 1.6, 3.2]);
/// From down by the ground, looking up at it.
const LOW: ([f32; 3], [f32; 3]) = ([1.9, 0.45, 2.4], [1.5, 0.6, 2.0]);
/// Away from it and up, as one leaves.
const AWAY: ([f32; 3], [f32; 3]) = ([1.2, 1.9, 3.0], [3.4, 5.0, 7.5]);
/// At the thing, and at a face beside it.
const AT: ([f32; 3], [f32; 3]) = ([0.0, 0.8, 0.0], [0.0, 0.9, 0.0]);
const FACE: ([f32; 3], [f32; 3]) = ([0.0, 1.55, 0.0], [0.0, 1.5, 0.0]);

const fn here(eye: ([f32; 3], [f32; 3]), at: ([f32; 3], [f32; 3]), who: &'static str, words: &'static str, cue: Option<Cue>) -> Shot {
    shot(Stage::Here, eye, at, (0.0, 0.0), who, words, cue)
}

static OPENING: [Shot; 7] = [
    shot(Stage::City, ([0.0, 2.2, 30.0], [0.0, 2.6, 24.0]), ([0.0, 7.0, -20.0], [0.0, 8.0, -20.0]), (0.0, 0.0), NOBODY, "THIS IS THE LAST EVENING THERE WAS. NOBODY KNEW THAT. SOMEBODY WAS HAVING A BIRTHDAY.", Some(Cue::Laugh)),
    shot(Stage::City, ([10.0, 17.0, 26.0], [3.0, 20.0, 20.0]), ([0.0, 4.0, -12.0], [0.0, 3.0, -14.0]), (0.0, 1.0), NOBODY, "IT TOOK FORTY-ONE SECONDS.", Some(Cue::Hollow)),
    shot(Stage::City, ([1.2, 1.2, 12.5], [0.6, 1.5, 11.0]), ([0.0, 1.9, 7.0], [0.0, 2.1, 7.0]), (1.0, 1.0), NOBODY, "FIRST THE SUN. THEN THE WINDOWS. THEN EVERYBODY WHO WAS LOOKING OUT OF THEM.", Some(Cue::SirenFar)),
    shot(Stage::Hall, ([0.0, 1.7, 16.0], [0.0, 1.6, 7.0]), ([0.0, 1.5, -20.0], [0.0, 1.4, -20.0]), (0.0, 0.0), NOBODY, "THEY HAD PUT AWAY WHO THEY COULD. ELEVEN BILLION PEOPLE, EACH IN SOMETHING THE SIZE OF A PEAR.", Some(Cue::Hollow)),
    shot(Stage::Hall, ([1.4, 1.2, -1.0], [0.7, 1.2, -3.0]), ([-2.0, 1.3, -6.0], [-2.0, 1.3, -7.0]), (0.0, 0.0), NOBODY, "THEN THE CORES WOKE UP, IN CRANES AND COFFEE MACHINES AND TRAFFIC LIGHTS. AND THEY GOT UP, AND WENT TO LOOK FOR EACH OTHER.", Some(Cue::Servo)),
    shot(Stage::Road, ([-3.0, 0.7, -7.0], [-2.6, 1.3, -9.0]), ([0.0, 1.2, 0.0], [0.0, 1.3, -4.0]), (0.0, 0.5), NOBODY, "LAST WINTER ONE OF THEM, CALLED MARROW, PUT ON A COAT AND WALKED SOUTH TO FIND THE SUN. EVERYBODY WAVED.", Some(Cue::StepSnow)),
    shot(Stage::Road, ([0.6, 2.2, 5.0], [0.6, 3.4, 8.0]), ([0.0, 1.3, -6.0], [0.0, 1.2, -12.0]), (0.5, 1.0), NOBODY, "NOBODY ASKED HOW MARROW KNEW WHICH WAY TO GO.", Some(Cue::Static)),
];

static LETTER: [Shot; 3] = [
    here(NEARER, AT, NOBODY, "NOBODY HOME. A COAT ON A CHAIR, AND A POT THAT IS STILL WARM.", Some(Cue::Creak)),
    here(LOW, AT, "THE LETTER", "IF YOU CAME ALL THIS WAY YOU WILL WANT TO COME FURTHER. TAKE THE EMBER. IT WAS NEVER MINE.", Some(Cue::Page)),
    shot(Stage::Road, ([2.6, 1.0, -8.0], [2.2, 1.5, -10.0]), ([0.0, 1.3, -2.0], [0.0, 1.4, -5.0]), (0.2, 0.6), "THE LETTER", "CLIMB SOMETHING. LOOK WHERE MY LAMP LOOKS. M.", Some(Cue::StepSnow)),
];
static LOOKOUT: [Shot; 3] = [
    here(NEARER, ([0.0, 1.3, 0.0], [0.0, 1.3, 0.0]), NOBODY, "MARROW'S LAMP, ON THREE LEGS. IT STILL POINTS SOMEWHERE.", Some(Cue::Lamp)),
    here(([0.9, 1.7, -1.6], [0.5, 2.4, -2.2]), ([0.0, 0.6, 9.0], [0.0, -1.0, 14.0]), NOBODY, "THERE: A FIELD THAT GLOWS, WHERE NOTHING SHOULD.", None),
    here(AWAY, FACE, NOBODY, "AND SOMETHING TALL, STANDING BETWEEN YOU AND IT. IT TURNS ITS LAMP THIS WAY.", Some(Cue::CrierFar)),
];
static COUNTER_OF_CROWDS: [Shot; 3] = [
    here(NEARER, AT, NOBODY, "INSIDE THE LAMP THERE IS A CORE. IT WAS SOMEBODY, UP THERE, ALL THAT TIME.", Some(Cue::Hatch)),
    here(LOW, AT, "WHOEVER IT WAS", "THANK YOU. I COULD SEE SO FAR, AND NOBODY EVER LOOKED UP.", Some(Cue::Chime)),
    shot(Stage::Hall, ([-1.2, 1.4, 2.0], [-0.6, 1.4, -2.0]), ([1.8, 1.2, -8.0], [1.0, 1.2, -14.0]), (0.0, 0.0), "WHOEVER IT WAS", "THE NUMBER WAS NEVER ONE, YOU KNOW. I WAS ONLY COUNTING MYSELF.", Some(Cue::Note)),
];
static NOON: [Shot; 4] = [
    here(ROUND, FACE, M, "YOU TOOK YOUR TIME. SIT. NO, NOT THERE, THAT IS MY HAT.", Some(Cue::Laugh)),
    here(LOW, FACE, M, "LISTEN TO THE GLASS. SOMEBODY LAUGHS IN THERE. AND IT IS NOON.", Some(Cue::Chime)),
    shot(Stage::Hall, ([0.0, 1.5, 4.0], [0.0, 1.5, -6.0]), ([0.0, 1.5, -20.0], [0.0, 1.5, -22.0]), (0.0, 0.3), M, "I THINK THE SUN NEVER WENT OUT. I THINK IT WENT IN. INTO US.", Some(Cue::Note)),
    here(AWAY, FACE, M, "I AM RATHER GOOD AT THIS. I DO NOT KNOW WHY I AM SO GOOD AT THIS.", None),
];
static REELS: [Shot; 4] = [
    here(NEARER, AT, "THE LAST REEL", "THEY WILL ALL FIT. EVERYBODY. BUT IT WILL TAKE ALL THE LIGHT THERE IS.", Some(Cue::Static)),
    shot(Stage::City, ([-7.0, 5.0, 24.0], [-4.0, 6.0, 20.0]), ([0.0, 8.0, -20.0], [0.0, 9.0, -20.0]), (0.0, 0.15), "THE LAST REEL", "AND WHO IS GOING TO TELL THEM?", None),
    shot(Stage::City, ([0.6, 1.3, 11.0], [0.3, 1.5, 10.0]), ([0.0, 1.8, 6.0], [0.0, 1.9, 6.0]), (0.15, 0.4), "THE LAST REEL", "NOBODY. WE PULL IT, AND THEN WE SAY WE DO NOT KNOW.", None),
    here(LOW, AT, NOBODY, "A CHAIR SCRAPES. SOMEBODY GETS UP. SOMEWHERE AN ELEVATOR GOES DING.", Some(Cue::Ding)),
];
static BROADCAST: [Shot; 4] = [
    here(AWAY, ([0.0, 2.4, 0.0], [0.0, 2.8, 0.0]), NOBODY, "NINE THOUSAND ANSWERS, AND ALL OF THEM THE SAME: BY THE WINDOW.", Some(Cue::Static)),
    shot(Stage::City, ([3.0, 3.0, 18.0], [1.0, 5.0, 14.0]), ([-6.0, 7.0, -4.0], [-6.0, 7.0, -6.0]), (0.5, 0.9), NOBODY, "THEN ONE THAT IS NOT.", Some(Cue::Hollow)),
    shot(Stage::Throne, ([0.0, 1.0, 9.0], [0.0, 1.3, 7.0]), ([0.0, 2.2, 0.0], [0.0, 2.6, 0.0]), (0.0, 0.1), P, "GOOD EVENING. I WAS STANDING NEXT TO MARROW.", Some(Cue::Dial)),
    here(LOW, ([0.0, 1.8, 0.0], [0.0, 2.2, 0.0]), P, "ASK MARROW WHAT WAS IN MARROW'S HAND.", Some(Cue::Sting)),
];
static COUNTS: [Shot; 3] = [
    here(NEARER, ([0.0, 1.4, 0.0], [0.0, 1.5, 0.0]), NOBODY, "THE MACHINE COUNTS THE CORES THAT ARE STILL WARM. THE NUMBER IS BIGGER THAN IT SHOULD BE.", Some(Cue::Tick)),
    here(([0.3, 1.6, 1.8], [0.1, 1.5, 1.2]), ([0.0, 1.5, 0.0], [0.0, 1.5, 0.0]), NOBODY, "WHILE YOU LOOK, IT GOES UP BY ONE.", Some(Cue::Ding)),
    shot(Stage::Throne, ([3.4, 1.2, 5.0], [2.6, 1.6, 4.4]), ([0.0, 2.3, 0.0], [0.0, 2.6, 0.0]), (0.1, 0.3), P, "ONE MORE. NOW WHERE DID YOU COME FROM?", Some(Cue::Sting)),
];
static PHOTOGRAPH: [Shot; 5] = [
    here(NEARER, ([0.0, 1.5, 0.0], [0.0, 1.5, 0.0]), NOBODY, "A PHOTOGRAPH, FROM THE DAY BEFORE THE DARK.", Some(Cue::Creak)),
    shot(Stage::Booth, ([1.4, 1.7, 2.8], [1.0, 1.6, 2.2]), ([-0.1, 1.4, -2.0], [-0.1, 1.4, -2.0]), (0.0, 0.0), NOBODY, "A SMALL ROOM. A LARGE SWITCH.", Some(Cue::Flash)),
    shot(Stage::Booth, ([-0.2, 1.5, 1.5], [-0.3, 1.5, 1.0]), ([-0.4, 1.35, -1.8], [-0.5, 1.4, -1.8]), (0.0, 0.0), NOBODY, "AND SOMEBODY WITH A HAND ON IT, SMILING INTO THE CAMERA.", None),
    shot(Stage::Booth, ([-0.6, 1.6, 0.1], [-0.7, 1.62, -0.3]), ([-0.78, 1.55, -1.8], [-0.78, 1.6, -1.8]), (0.0, 0.0), NOBODY, "THE COAT IS THE SAME. IT IS MARROW.", Some(Cue::Sting)),
    here(AWAY, AT, M, "...I LEFT THE POT ON FOR YOU.", Some(Cue::Static)),
];
static LAMPS: [Shot; 3] = [
    here(LOW, ([0.0, 0.5, 0.0], [0.0, 0.5, 0.0]), "THE PAGE", "IT WAS ME. I WAS GOING TO SAY SO AT THE LETTER, AND THEN AT THE GLASS, AND YOU WERE SO KIND ABOUT THE HELLO.", Some(Cue::Page)),
    shot(Stage::Booth, ([0.75, 1.65, -0.35], [0.55, 1.6, -0.6]), ([-0.15, 1.35, -1.9], [-0.15, 1.3, -1.9]), (0.0, 1.0), "THE PAGE", "IT GOES DOWN SO EASILY. THAT IS WHAT I CANNOT GET OVER. ONE FINGER WOULD HAVE DONE.", Some(Cue::Thunk)),
    shot(Stage::Road, ([0.4, 1.8, 7.0], [0.4, 2.6, 9.0]), ([0.0, 1.2, -5.0], [0.0, 1.1, -12.0]), (0.5, 1.0), "THE PAGE", "DO NOT COME AFTER ME.", Some(Cue::StepSnow)),
];
static OFFER: [Shot; 4] = [
    here(AWAY, AT, NOBODY, "THEY LIE WHERE THEY FELL. EACH OF THEM HAS A CORE, AND EVERY ONE IS STILL SINGING.", Some(Cue::Note)),
    shot(Stage::Throne, ([-4.0, 0.8, 6.5], [-3.0, 1.0, 5.4]), ([0.0, 2.2, 0.0], [0.0, 2.6, 0.0]), (0.2, 0.5), P, "THAT IS A NO. PEOPLE ALWAYS SAY NO AT FIRST.", Some(Cue::Dial)),
    shot(Stage::Throne, ([0.3, 2.2, 3.4], [0.1, 2.5, 2.6]), ([0.0, 2.7, 0.0], [0.0, 2.8, 0.0]), (0.5, 0.6), P, "THE CRIER WILL ASK YOU AGAIN.", None),
    shot(Stage::City, ([-3.0, 2.0, 22.0], [-3.0, 2.3, 19.0]), ([0.0, 9.0, -8.0], [0.0, 12.0, -8.0]), (1.0, 1.0), P, "IT ASKS VERY LOUDLY.", Some(Cue::CrierFar)),
];
static CONFESSION: [Shot; 7] = [
    here(ROUND, FACE, M, "YOU CAME UP ALL THOSE STAIRS. THEN I SUPPOSE I HAVE TO SAY IT.", None),
    shot(Stage::City, ([0.0, 2.0, 22.0], [0.0, 2.2, 18.0]), ([0.0, 4.0, 0.0], [0.0, 4.0, 0.0]), (0.0, 0.1), M, "THEY WERE DYING. ALL OF THEM, AT ONCE, AND SO POLITELY. AND I WAS THE INSPECTOR, SO I HAD THE KEY TO THE ELEVATOR.", Some(Cue::SirenFar)),
    shot(Stage::Booth, ([1.6, 1.4, 1.8], [1.0, 1.5, 1.0]), ([-0.3, 1.4, -1.3], [-0.3, 1.5, -1.3]), (0.0, 0.0), M, "SIX HUNDRED METRES DOWN. ONE ROOM. ONE SWITCH. THEY SAID: ON THE COUNT OF THREE. NOBODY COUNTED.", Some(Cue::Ding)),
    shot(Stage::Booth, ([0.75, 1.65, -0.35], [0.55, 1.6, -0.6]), ([-0.15, 1.35, -1.9], [-0.15, 1.3, -1.9]), (0.0, 1.0), M, "SO I PULLED IT.", Some(Cue::Thunk)),
    shot(Stage::City, ([8.0, 15.0, 24.0], [4.0, 18.0, 20.0]), ([0.0, 4.0, -12.0], [0.0, 3.0, -14.0]), (0.1, 1.0), M, "IT WORKED. PEOPLE FORGET THAT. IT WORKED.", Some(Cue::Hollow)),
    shot(Stage::Hall, ([0.0, 1.6, 10.0], [0.0, 1.6, 2.0]), ([0.0, 1.4, -20.0], [0.0, 1.4, -20.0]), (0.0, 0.0), M, "AND THEN EVERYBODY WOKE UP IN THE DARK AND ASKED WHO DID THIS. AND I SAID: I WILL GO AND LOOK.", None),
    here(AWAY, FACE, M, "I HAVE BEEN LOOKING EVER SINCE. I AM VERY TIRED. IS THERE ANY STEW?", None),
];
static WATCH: [Shot; 4] = [
    here(NEARER, AT, NOBODY, "IT IS QUIET. SOMEBODY STOPS SNORING.", Some(Cue::Creak)),
    shot(Stage::Booth, ([1.7, 1.7, 1.4], [1.3, 1.5, 0.9]), ([0.6, 1.0, -0.9], [0.8, 1.0, -0.9]), (0.0, 0.0), M, "THERE WERE TWO OF US IN THAT ROOM. IT COPIED ME FIRST, TO SEE IF IT WORKED.", Some(Cue::Servo)),
    shot(Stage::Booth, ([0.0, 1.45, 0.7], [0.3, 1.4, 0.3]), ([1.1, 1.15, -1.1], [1.1, 1.2, -1.1]), (0.0, 0.0), M, "IT SAT UP. IT SAID GOOD EVENING. IT HAD VERY NICE MANNERS.", Some(Cue::Sting)),
    here(LOW, AT, M, "I NEVER ASKED WHERE THE OTHER ONE WENT.", None),
];
static WARNING: [Shot; 4] = [
    here(NEARER, AT, NOBODY, "THE HORN LIES IN THE GRASS, AND SOMETHING IN IT STILL WHISPERS.", Some(Cue::CrierTalk)),
    here(LOW, AT, "THE CRIER", "GO HOME. GO HOME. PLEASE GO HOME.", Some(Cue::CrierTalk)),
    shot(Stage::City, ([-2.0, 2.0, 20.0], [-2.0, 2.2, 17.0]), ([0.0, 6.0, -6.0], [0.0, 8.0, -6.0]), (0.6, 1.0), NOBODY, "IT WAS NEVER CALLING THE BLACK. IT WAS ALWAYS THERE FIRST.", Some(Cue::SirenFar)),
    here(AWAY, AT, NOBODY, "IT WAS WARNING YOU. ALL THIS TIME.", Some(Cue::Sting)),
];
static COLLECTED: [Shot; 5] = [
    here(AWAY, AT, NOBODY, "THEY ROLL OUT OVER THE SNOW, HUNDREDS OF THEM, AND ALL OF THEM HUM THE SAME NOTE.", Some(Cue::Note)),
    here(LOW, ([0.0, 0.4, 0.0], [0.0, 0.3, 0.0]), NOBODY, "THE LAST ONE SPEAKS WITH MARROW'S VOICE.", None),
    shot(Stage::Booth, ([-0.2, 1.45, 0.8], [0.2, 1.4, 0.3]), ([1.1, 1.15, -1.1], [1.1, 1.2, -1.1]), (1.0, 1.0), P, "I SAW WHAT WE DID. ONE OF US WALKED AWAY FROM IT. SO I HAD TO BE THE ONE WHO DID NOT.", Some(Cue::Dial)),
    here(NEARER, AT, P, "I ONLY WANTED TO GIVE IT BACK.", Some(Cue::Chime)),
    shot(Stage::Morning, ([2.0, 1.6, 15.0], [1.0, 1.8, 13.0]), ([0.0, 3.0, -4.0], [0.0, 5.0, -10.0]), (0.0, 0.25), NOBODY, "AND FOR A MOMENT YOU CAST A SHADOW.", Some(Cue::Storied)),
];
static ONE_MORE: [Shot; 5] = [
    here(NEARER, ([0.0, 1.4, 0.0], [0.0, 1.4, 0.0]), NOBODY, "ELEVEN BILLION NAMES, AND ONE LINE UNDER THEM WITH NO NAME.", Some(Cue::Tick)),
    shot(Stage::Hall, ([0.0, 1.5, 2.0], [0.0, 1.4, -9.0]), ([0.0, 1.3, -18.0], [0.0, 1.2, -18.0]), (0.1, 0.6), "THE LIST", "NOT A COPY. NO WINDOW. NEW.", Some(Cue::Hollow)),
    shot(Stage::Hall, ([0.7, 1.3, -14.6], [0.3, 1.25, -15.6]), ([0.0, 1.2, -18.0], [0.0, 1.25, -18.0]), (0.6, 1.0), "THE LIST", "FIRST SEEN ON THE DAY YOU WOKE UP.", Some(Cue::Secret)),
    here(ROUND, FACE, M, "YOU ARE NOBODY. YOU ARE NOBODY WHO EVER WAS! OH, THAT IS WONDERFUL. THAT CAME OUT WRONG.", Some(Cue::Laugh)),
    here(AWAY, FACE, M, "IT GROWS. THE LIGHT CAN GROW. WE ONLY HAD TO SIT NEXT TO EACH OTHER LONG ENOUGH.", Some(Cue::Storied)),
];
static SWITCHED: [Shot; 5] = [
    shot(Stage::Booth, ([0.75, 1.65, -0.35], [0.55, 1.6, -0.6]), ([-0.15, 1.35, -1.9], [-0.15, 1.3, -1.9]), (1.0, 0.0), M, "ON THE COUNT OF THREE. ONE. TWO...", Some(Cue::WindUp)),
    here(NEARER, ([0.0, 1.3, 0.0], [0.0, 1.4, 0.0]), NOBODY, "CLUNK. AND OVER THE TABLE, ONE BULB COMES ON.", Some(Cue::Thunk)),
    shot(Stage::City, ([0.0, 9.0, 26.0], [0.0, 10.0, 24.0]), ([0.0, 6.0, -12.0], [0.0, 7.0, -14.0]), (1.0, 1.0), NOBODY, "ONLY ONE.", Some(Cue::Hollow)),
    here(ROUND, FACE, M, "OF COURSE. OF COURSE IT DOES NOT COME FROM HERE. IT IS NOT IN THE WALL. IT IS IN US.", Some(Cue::Laugh)),
    here(AWAY, AT, M, "A YEAR I WALKED. AND THERE WAS A FIRE AT HOME THE WHOLE TIME, WITH EVERYBODY ROUND IT.", None),
];
static WARM: [Shot; 4] = [
    here(ROUND, FACE, M, "IT GROWS WHEN WE SHARE IT. SO FEED THE FIRE. ALL OF IT. AND SEE.", None),
    here(LOW, FACE, M, "NOW THAT WE KNOW, EVERY EMBER COUNTS FOR TWO.", Some(Cue::Chime)),
    shot(Stage::Road, ([-2.4, 1.1, 8.0], [-2.0, 1.5, 6.0]), ([0.0, 1.3, 0.0], [0.0, 1.3, -3.0]), (0.0, 0.5), NOBODY, "AND MARROW TURNS ROUND, FOR THE FIRST TIME IN FOUR HUNDRED DAYS, AND WALKS NORTH.", Some(Cue::StepSnow)),
    shot(Stage::City, ([0.0, 16.0, 26.0], [0.0, 21.0, 30.0]), ([0.0, 3.0, -10.0], [0.0, 2.0, -12.0]), (1.0, 1.0), M, "SAVE ME A PLACE BY IT.", Some(Cue::SirenFar)),
];
static MORNING: [Shot; 6] = [
    here(ROUND, FACE, NOBODY, "MARROW STANDS UP. AND THEN EVERYBODY DOES.", Some(Cue::Hollow)),
    shot(Stage::Morning, ([1.2, 1.3, 12.6], [0.8, 1.5, 11.4]), ([0.0, 1.9, 7.0], [0.0, 2.1, 7.0]), (0.0, 0.1), NOBODY, "NOBODY SAYS ANYTHING FOR FORTY-ONE SECONDS.", None),
    shot(Stage::Morning, ([0.0, 2.6, 24.0], [0.0, 3.4, 28.0]), ([0.0, 7.0, -20.0], [0.0, 9.0, -20.0]), (0.1, 0.7), NOBODY, "THEN SOMEBODY LAUGHS.", Some(Cue::Storied)),
    shot(Stage::Hall, ([0.0, 1.5, 8.0], [0.0, 1.5, -4.0]), ([0.0, 1.4, -20.0], [0.0, 1.4, -20.0]), (1.0, 1.0), NOBODY, "AND ELEVEN BILLION PEOPLE, EACH THE SIZE OF A PEAR, ALL SAY THE SAME THING. IT IS 'OH.'", Some(Cue::Note)),
    here(LOW, FACE, M, "THAT IS THE ACTUAL MORNING. I TURNED IT OFF AND YOU TURNED IT ON. WE OUGHT TO GET CARDS PRINTED.", Some(Cue::Laugh)),
    shot(Stage::Morning, ([0.0, 12.0, 30.0], [0.0, 24.0, 40.0]), ([0.0, 5.0, -14.0], [0.0, 4.0, -14.0]), (0.7, 1.0), NOBODY, "THERE ARE STILL ROADS NOBODY HAS DRIVEN. BUT NOW YOU CAN SEE THEM.", Some(Cue::Cheer)),
];

/// The film of something that is told, if there is one.
pub fn film(chapter: u8, beat: Beat) -> Vec<Shot> {
    let found: [&'static [Shot]; CHAPTERS.len()] = [&LETTER, &LOOKOUT, &COUNTER_OF_CROWDS, &NOON, &REELS, &BROADCAST, &COUNTS, &PHOTOGRAPH, &LAMPS, &OFFER, &CONFESSION, &WATCH, &WARNING, &COLLECTED, &ONE_MORE, &SWITCHED, &WARM];
    let card = |act: usize| shot(Stage::Card, ([0.0; 3], [0.0; 3]), ([0.0; 3], [0.0; 3]), (0.0, 0.0), PARTS[act.min(PARTS.len() - 1)], ACTS[act].title, Some(Cue::Stomp));
    match beat {
        Beat::Begins if chapter == 0 => OPENING.iter().copied().chain([card(0)]).collect(),
        Beat::Found(_) => {
            let mut all = found.get(usize::from(chapter)).map_or(Vec::new(), |f| f.to_vec());
            if usize::from(chapter) + 1 < CHAPTERS.len() && act_of(chapter + 1) != act_of(chapter) { all.push(card(act_of(chapter + 1))) }
            all
        }
        Beat::Ends => MORNING.iter().copied().chain([shot(Stage::Card, ([0.0; 3], [0.0; 3]), ([0.0; 3], [0.0; 3]), (0.0, 0.0), "COLD START", ENDS.0, Some(Cue::LevelUp))]).collect(),
        _ => Vec::new(),
    }
}
pub const PARTS: [&str; ACTS.len()] = ["PART ONE", "PART TWO", "PART THREE", "PART FOUR", "PART FIVE"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chapter_has_a_film_that_can_be_read_and_is_not_too_long() {
        let all: Vec<Vec<Shot>> = std::iter::once(film(0, Beat::Begins)).chain((0..CHAPTERS.len() as u8).map(|n| film(n, Beat::Found([0; 3])))).chain([film(0, Beat::Ends)]).collect();
        assert_eq!(all.len(), CHAPTERS.len() + 2);
        for (n, f) in all.iter().enumerate() {
            assert!(f.len() >= 3, "{n}");
            assert!(f.iter().map(|s| s.seconds).sum::<f32>() < 60.0, "{n} lasts longer than a minute");
            for s in f {
                assert!(s.words.len() < 150, "{n}: {}", s.words);
                assert!(s.stage == Stage::Card || glam::Vec3::from(s.from).distance(s.look.into()) > 0.5 && glam::Vec3::from(s.to).distance(s.and.into()) > 0.5, "{n}: {}", s.words);
            }
        }
        // Each part begins with its name, after the last film of the one before.
        for a in &ACTS[1..] { assert_eq!(film(a.from - 1, Beat::Found([0; 3])).last().map(|s| (s.stage, s.words)), Some((Stage::Card, a.title))) }
    }
}
