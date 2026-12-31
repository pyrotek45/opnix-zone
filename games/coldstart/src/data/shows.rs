//! What is on: the programmes on a television, the stations of a radio, the songs of a jukebox, and what is
//! said on a telephone that rang. All of it goes by the clock of the world, so that everybody sees and hears the same.

use super::cues::Cue;

/// A programme on the television.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Show { Weather, Quiz, Shop, Moth, Live, Snow }

impl Show {
    pub const ALL: [Self; 6] = [Self::Weather, Self::Quiz, Self::Shop, Self::Moth, Self::Live, Self::Snow];
    /// Which is on that channel.
    pub fn on(channel: u8) -> Self { Self::ALL[usize::from(channel) % Self::ALL.len()] }
    /// What is said in it, one line after another.
    pub fn lines(self) -> &'static [&'static str] {
        match self {
            Self::Weather => &["AND NOW THE WEATHER: DARK.", "IN THE NORTH, DARK. TOWARD EVENING, DARK.", "A SMALL PATCH OF LIGHT OVER THE COAST. NO. THAT WAS A LAMP.", "TAKE AN UMBRELLA. YOU WILL NOT SEE WHAT FALLS.", "BACK TO YOU, ALMA. ALMA?"],
            Self::Quiz => &["WHAT RISES IN THE EAST?", "...", "NOBODY? WE HAVE ALL NIGHT.", "THE PRIZE HAS DOUBLED AGAIN. IT IS TWO CARS NOW.", "SO CLOSE. IT WAS NOT BREAD."],
            Self::Shop => &["THIS LAMP. LOOK AT IT. IT IS ON.", "NINE TOKENS. EIGHT. MAKE ME AN OFFER.", "I HAVE SOLD ONE IN NINE YEARS. SHE CALLED BACK TO SAY THANK YOU.", "ORDER NOW. OR LATER. I WILL BE HERE."],
            Self::Moth => &["TODAY: THE MOTH AND THE LAMP, PART 3112", "THE MOTH LOVES THE LAMP. THE LAMP IS BUSY.", "BONK.", "TO BE CONTINUED. IT ALWAYS IS."],
            Self::Live => &["LIVE, FROM A ROOM LIKE THIS ONE", "ONE OF THEM IS LOOKING AT THE SCREEN. HELLO.", "DO NOT TURN ROUND. IT IS FINE. IT LEFT.", "WE NOW GO OVER TO YOUR FRONT DOOR."],
            Self::Snow => &["", "...HEAR ME? WE ARE STILL ON THE...", "", "", "...NINE FORTY. PLATFORM TWO. IT IS STILL COM..."],
        }
    }
    /// How high its voice is, and what is heard behind it now and then.
    pub fn voice(self) -> (f32, Option<Cue>) {
        match self { Self::Weather => (1.0, None), Self::Quiz => (1.2, Some(Cue::Laugh)), Self::Shop => (0.84, None), Self::Moth => (1.45, Some(Cue::Laugh)), Self::Live => (0.7, Some(Cue::Static)), Self::Snow => (0.92, Some(Cue::Static)) }
    }
}

/// How many channels, stations or songs it has.
pub fn channels(what: super::touch::Touchy) -> u8 {
    use super::touch::Touchy as T;
    match what { T::Television => Show::ALL.len() as u8, T::Radio => Station::ALL.len() as u8, T::Jukebox => SONGS.len() as u8, _ => 1 }
}

/// Seconds a line of a programme lasts.
pub const LINE: f64 = 6.0;

/// A song: how long a beat is, how much higher it is played, and its notes in half tones; [`REST`] is none.
pub struct Song { pub beat: f64, pub up: f32, pub notes: &'static [i8] }
pub const REST: i8 = i8::MIN;
const R: i8 = REST;

/// What a jukebox has. All of it is played on whatever is left of an orchestra.
#[rustfmt::skip]
pub const SONGS: [Song; 4] = [
    // A slow dance, for two.
    Song { beat: 0.34, up: 1.0, notes: &[0, R, 4, 7, R, 4, 9, R, 7, R, 4, R, 5, R, 9, 12, R, 9, 7, R, R, 4, R, R, 2, R, 5, 9, R, 5, 7, R, 4, R, 2, R, 0, R, R, R, -5, R, R, R] },
    // One to stamp to.
    Song { beat: 0.21, up: 1.0, notes: &[0, 0, R, 3, 5, R, 3, 5, 7, R, 7, 5, 3, R, 0, R, -2, -2, R, 0, 3, R, 0, 3, 5, R, 3, 0, -2, R, -5, R, 0, 0, R, 3, 5, R, 7, 10, 12, R, 10, 7, 5, 3, 0, R] },
    // What was on at the end of every evening.
    Song { beat: 0.42, up: 0.75, notes: &[7, R, 5, 4, 2, R, 4, R, 0, R, R, -3, -5, R, R, R, 0, R, 2, 4, 5, R, 9, R, 7, R, R, R, 4, R, R, R] },
    // Somebody was in love.
    Song { beat: 0.27, up: 1.5, notes: &[0, 4, 7, 11, 9, R, 7, R, 5, 9, 12, R, 11, R, 7, R, 4, 7, 11, R, 9, 7, 5, R, 2, 5, 7, R, 0, R, R, R] },
];
/// What the small music box has, and what the band at the bottom of the radio plays.
pub const LULLABY: Song = Song { beat: 0.3, up: 2.0, notes: &[4, R, 7, 4, R, 7, 4, 7, 12, 11, R, 9, 9, R, 7, R, 2, 4, 5, 2, R, 4, 5, R, 2, 5, 11, 9, 7, R, 11, R, 12, R, R, R] };

/// What is on the radio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Station { Dance, Voices, Evening, Numbers }
impl Station {
    pub const ALL: [Self; 4] = [Self::Dance, Self::Voices, Self::Evening, Self::Numbers];
    pub fn on(turn: u8) -> Self { Self::ALL[usize::from(turn) % Self::ALL.len()] }
    pub fn song(self) -> Option<&'static Song> { match self { Self::Dance => Some(&SONGS[1]), Self::Evening => Some(&SONGS[2]), _ => None } }
    pub fn lines(self) -> &'static [&'static str] {
        match self {
            Self::Voices => &["IF YOU CAN HEAR THIS, PUT A LAMP IN YOUR WINDOW. ONLY ONE.", "THE ROADS: OPEN. ALL OF THEM. NOBODY IS ON THEM.", "A CALLER ASKS IF WE ARE A RECORDING. WE ARE LOOKING INTO IT.", "THIS NEXT ONE GOES OUT TO WHOEVER TOOK MY BICYCLE"],
            Self::Numbers => &["SEVEN. NINE. FORTY.", "SEVEN. NINE. FORTY. SOMEBODY COUGHS.", "ONE. ONE. ONE. IT IS NOT A NUMBER ANY MORE."],
            _ => &[],
        }
    }
}

/// Who is on the line when a telephone rang and was lifted: what they say, one thing after another.
pub const CALLS: [[&str; 3]; 7] = [
    ["HELLO? OH. YOU ARE NOT HER.", "NO, STAY. IT IS NICE THAT SOMEBODY LIFTED IT.", "I WILL TRY AGAIN TOMORROW. SAME TIME."],
    ["IS THIS THE PIZZA PLACE?", "NOT AGAIN. NINE YEARS.", "DO YOU WANT HALF OF THIS? I ORDERED TOO MUCH."],
    ["DO NOT HANG UP. LISTEN.", "THAT IS YOUR HOUSE. I CAN SEE THE LAMP.", "IT IS A NICE LAMP. PUT IT OUT."],
    ["CONGRATULATIONS! YOU HAVE WON A HOLIDAY!", "SEVEN NIGHTS. ALL OF THEM NIGHTS.", "PLEASE HAVE YOUR SUN CREAM READY"],
    ["(BREATHING)", "(BREATHING, BUT POLITE)", "SORRY. I RAN TO THE PHONE."],
    ["GRANDMA? IT IS ME.", "I AM ALL RIGHT. I FOUND SHOES.", "I KNOW IT IS NOT YOU. CAN I STILL TELL YOU ABOUT IT?"],
    ["THIS IS THE LAST STATION. DO YOU SEE A LIGHT?", "IF YOU DO, DRIVE TOWARD IT. TAKE THE OTHERS.", "WE KEEP ONE ON FOR YOU"],
];
/// Seconds between two things said on the telephone.
pub const SAYS: f32 = 3.4;
/// Seconds between two rings.
pub const RINGS: f64 = 2.4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_is_said_can_be_written() {
        let all = Show::ALL.iter().flat_map(|s| s.lines()).chain(Station::ALL.iter().flat_map(|s| s.lines())).chain(CALLS.iter().flatten());
        for w in all { assert!(!w.chars().any(char::is_lowercase) && w.len() < 70, "{w}") }
        for s in SONGS.iter().chain([&LULLABY]) { assert!(s.notes.iter().any(|n| *n != REST) && s.beat > 0.1 && s.notes.iter().all(|n| *n == REST || n.abs() < 25)) }
        for s in Station::ALL { assert!(s.song().is_some() != !s.lines().is_empty(), "{s:?} has nothing on, or two things at once") }
    }
}
