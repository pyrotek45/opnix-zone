//! What is hidden, and what is told to whoever finds it. Every one of them has a hint that hangs, stands
//! or speaks somewhere near it; how each is solved is in [`crate::sim::secrets`].

use super::stuff::Rare;

/// One of the things nobody points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[rustfmt::skip]
pub enum Secret {
    HollowWall, RedBook, NumbersOnAir, StepsToNowhere, KeyUnderMat, ThirdGnome, StillDelivers, DoorAtDusk, FourSisters, YourGrave, LostSong, DuckTrail, FourBells, Thirteen,
    Scarecrow, OwesYou, KnockTwice, FortyOne, ShyMirror, WallAnswers, OneCupADay, HighScore, OneSalute, FiveCandles, GreenMan, GlassSong, LonelySeat, NineForty,
}

/// What is in it for those who found it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prize {
    /// Something to carry off, no worse than this.
    Thing(Rare),
    /// Tokens and rounds, as from a chest.
    Chest,
    /// Something warm, for everybody near.
    Feast,
    /// Lightness, for a while.
    Floats,
    /// A good laugh keeps one warm.
    Laugh,
}

/// All there is to know of one.
#[derive(Clone, Copy, Debug)]
pub struct Tale {
    pub what: Secret,
    pub name: &'static str,
    /// What is read or heard near it. `#` stands for a number that differs from place to place.
    pub hint: &'static str,
    /// What is told once it is found.
    pub story: &'static str,
    /// What whoever found it may call themselves.
    pub title: &'static str,
    pub prize: Prize,
}

const fn t(what: Secret, name: &'static str, hint: &'static str, story: &'static str, title: &'static str, prize: Prize) -> Tale {
    Tale { what, name, hint, story, title, prize }
}

/// All of them, in the order of [`Secret`].
#[rustfmt::skip]
pub static TALES: [Tale; 28] = {
    use {Prize as P, Secret as S};
    [
        t(S::HollowWall, "THE THIN WALL", "KNOCK ON THE WALLS. ONE OF THEM IS LYING. THEN KNOCK HARDER.", "BEHIND THE PAPER: A SHELF, A LAMP, A TIN CUP. SOMEBODY LIVED BETWEEN TWO ROOMS FOR A YEAR AND HEARD EVERY BIRTHDAY.", "THE ONE WHO KNOCKS", P::Thing(Rare::Fine)),
        t(S::RedBook, "MARROW'S PLACE", "MARROW ALWAYS KEPT A PLACE WITH THE ONLY RED BOOK. NOBODY ELSE MAY TOUCH IT. SO NOBODY HAS.", "IT IS NOT A BOOK. INSIDE THE COVER: A MAP OF THE RAILS, AND ALONG THE EDGE, IN PENCIL, THE SUN WITH A QUESTION MARK.", "THE READER", P::Thing(Rare::Fine)),
        t(S::NumbersOnAir, "THE LADY WHO READS NUMBERS", "#. THREE STREETS EAST. #. THREE STREETS EAST.", "SHE READ THE SAME THREE NUMBERS FOR NINE YEARS, FOR ONE MAN. HE NEVER CAME. YOU WILL DO, SHE SAYS, AND THE RADIO SIGHS AND IS A RADIO.", "THE LISTENER", P::Chest),
        t(S::StepsToNowhere, "THE LAST STEP", "THE STEPS GO ONE WAY. THE LAST ONE IS DEEPER.", "HE HAD NOT GONE ANYWHERE. HE HAD STOOD AND LOOKED UP UNTIL HE WAS TIRED, AND THEN HE HAD BURIED WHAT HE NO LONGER NEEDED.", "THE TRACKER", P::Chest),
        t(S::KeyUnderMat, "WHERE IT ALWAYS IS", "KEY IS WHERE IT ALWAYS IS. WIPE YOUR FEET. THE BOX IS INSIDE. LOVE, MUM", "FOUR SETS OF GLOVES, FOUR SIZES, AND A NOTE: WHOEVER COMES HOME LAST, LOCK UP. NOBODY LOCKED UP.", "THE CHILD WHO CAME HOME", P::Thing(Rare::Fine)),
        t(S::ThirdGnome, "THE THIRD GNOME", "WE ARE THREE, SAYS ITS FACE. YOU SEE TWO.", "HE SAYS NOTHING. HE HAS THE LOOK OF SOMEBODY WHO KNOWS WHO TURNED IT OFF, AND HAS DECIDED THAT YOU ARE NOT READY.", "THE THIRD GNOME", P::Floats),
        t(S::StillDelivers, "WE STILL DELIVER", "LATE PIZZA. WE STILL DELIVER. LIFT ANY PHONE AND DIAL #", "FORTY MINUTES OR IT IS FREE, SAID THE VOICE. IT HAS BEEN NINE YEARS. IT IS FREE. IT IS, SOMEHOW, WARM.", "THE REGULAR", P::Feast),
        t(S::DoorAtDusk, "OPEN AT THE SIREN", "OPEN FROM THE SIREN UNTIL THE DARK. NOT A MINUTE MORE.", "FOR ONE MINUTE A DAY THE PAINT IS A DOOR. A SMALL ROOM, SET FOR FIVE, AND WARM. THEY LOOK UP. THEN IT IS PAINT, AND YOUR HAND IS FULL.", "THE GUEST", P::Thing(Rare::Great)),
        t(S::FourSisters, "THE FOUR SISTERS", "FOUR SISTERS, FOUR LAMPS, LEFT TO RIGHT: #", "EVERY EVENING THEY LIT THEM LIKE THAT, FOR A BROTHER WHO COULD NOT READ BUT KNEW HIS OWN FOUR WINDOWS. HE WOULD KNOW THEM NOW.", "THE BROTHER", P::Chest),
        t(S::YourGrave, "NOT YET", "THERE IS ROOM ON IT. LAY A STONE ON IT, SOMEBODY SCRATCHED, AND IT WILL WAIT.", "THE NAME IS YOURS. THE YEAR IS NOT FILLED IN. SOMEBODY TOOK THE TROUBLE TO LEAVE A SPACE. A GENEROUS ONE.", "THE LATE", P::Laugh),
        t(S::LostSong, "WHAT THE ORGAN KEEPS", "ON THE STAND: #. SLOWLY, FOR L.", "AT THE LAST NOTE A PIPE COUGHS UP WHAT WAS PUT INTO IT: A RING IN A RAG, AND: I PLAYED IT EVERY NIGHT. YOU KNEW WHERE I WAS.", "THE ORGANIST", P::Thing(Rare::Fine)),
        t(S::DuckTrail, "FIVE DUCKS IN A ROW", "FOLLOW US, SAYS THE DUCK'S FOOT, IN PEN. SQUEEZE EVERY ONE. THE LAST ONE HAS IT.", "THE FIFTH DUCK QUACKS TWICE. UNDER IT, A CHILD'S WHOLE FORTUNE, AND A LIST: DUCKS, IN ORDER OF BRAVERY.", "THE SIXTH DUCK", P::Chest),
        t(S::FourBells, "FOUR BELLS, ONE BREATH", "LOW TO HIGH IN ONE BREATH, AND NO HAND TWICE RUNNING. IT WAS WRITTEN FOR FRIENDS.", "THE FAIR ENDED ITS EVENINGS LIKE THAT. THE LAST TIME ONLY THREE BELLS RANG. SOMEBODY HAS WAITED NINE YEARS FOR THE FOURTH.", "THE FOURTH BELL", P::Thing(Rare::Great)),
        t(S::Thirteen, "THE FLOOR THAT IS NOT ON THE PLAN", "UNDER THE PLAN OF THE HOUSE SOMEBODY SCRATCHED: PRESS 13. THEY COUNTED IT. THEY JUST DID NOT SAY SO.", "A CHAIR, A TELEVISION, AND A WINDOW PAINTED ON THE WALL WITH THE SUN IN IT. THE CARETAKER WORKED HERE FOR THIRTY YEARS. NOBODY EVER ASKED WHERE HE SLEPT.", "THE CARETAKER", P::Thing(Rare::Great)),
        t(S::Scarecrow, "WHAT THE SCARECROW WANTS", "TURN ME TO THE HOUSE. I LIKE TO WATCH THEM EAT.", "ITS HEAD IS NOT STRAW. IT NEVER WAS. IT WAS THE GRANDFATHER, AND HE WANTED TO BE OF USE, AND TO SEE THE KITCHEN WINDOW.", "THE FARMHAND", P::Chest),
        t(S::OwesYou, "THE MACHINE THAT OWED", "OUT OF ORDER. DO NOT SHAKE THREE TIMES. WE MEAN IT THIS TIME.", "IT FALLS ON YOU, AND GIVES BACK EVERYTHING IT EVER KEPT. BEING CRUSHED BY SNACKS IS THE NICEST THING THAT HAS HAPPENED ALL WEEK.", "THE CUSTOMER", P::Chest),
        t(S::KnockTwice, "KNOCK TWICE", "THE BELL WAKES THE BABY. KNOCK TWICE, THEN WAIT.", "THE LETTERBOX OPENS A FINGER WIDE. SOMETHING IS PUSHED OUT. THANK YOU, WHISPERS SOMEBODY, FOR NOT RINGING. THERE IS NO BABY. THERE IS NOBODY.", "THE WELL-MANNERED", P::Thing(Rare::Fine)),
        t(S::FortyOne, "FORTY-ONE SECONDS", "SIT FOR FORTY-ONE SECONDS. THAT IS ALL IT TOOK.", "YOU SAT AS LONG AS IT TOOK THE SUN TO GO OUT. IT IS LONGER THAN ONE THINKS. SOMEBODY LEFT SOMETHING UNDER THE BENCH FOR WHOEVER WOULD.", "THE PATIENT", P::Thing(Rare::Fine)),
        t(S::ShyMirror, "THE SHY MIRROR", "IT IS SHY. TURN YOUR LAMP OFF AND LOOK AGAIN.", "IN THE DARK IT IS NOT YOU IN THERE. SHE LIFTS A HAND, AS ONE DOES TO SOMEBODY ON A TRAIN. SHE LOOKS WELL. SHE LOOKS LIKE YOU BEFORE.", "THE OTHER ONE", P::Laugh),
        t(S::WallAnswers, "THE WALL THAT ANSWERS", "WRITE TO ME. I ANSWER, BUT I SLEEP ON IT FIRST.", "UNDER YOUR WORDS, IN A HAND NOBODY KNOWS: ME TOO. AND BELOW THAT, SMALLER: COME BACK SOMETIME.", "THE PEN FRIEND", P::Chest),
        t(S::OneCupADay, "ONE CUP A DAY", "ONE CUP A DAY. THREE DAYS. THEN SHE SHOWS YOU.", "SHE OPENS. NOTHING HAS BEEN THAT YELLOW SINCE. YOU STAND THERE LIKE A FOOL, AND TURN YOUR FACE TO IT, AND SHUT YOUR EYES.", "THE GARDENER", P::Feast),
        t(S::HighScore, "ALMA'S RECORD", "BEST SO FAR: ALMA. SHE SAYS NOBODY WILL. THE COIN SLOT IS GLUED SHUT WITH PRIDE.", "SHE PLAYED IT THE WHOLE LAST WEEK, SHE SAYS, BECAUSE IT WAS BRIGHT. WELL DONE. DO NOT TELL ANYBODY.", "THE CHAMPION", P::Thing(Rare::Fine)),
        t(S::OneSalute, "ONE SALUTE", "HE WAITED HIS WHOLE LIFE FOR ONE SALUTE.", "HE WAS THE NIGHT WATCHMAN. HE SWITCHED ON THE EMERGENCY LAMPS, ALL NINE HUNDRED, BY HAND. THE STATUE DOES NOT MOVE. IT SEEMS TALLER.", "THE NIGHT WATCH", P::Thing(Rare::Fine)),
        t(S::FiveCandles, "ALL FIVE AT ONCE", "ALL FIVE AT ONCE, SHE SAID. THEN I CAN SLEEP.", "FIVE SMALL LIGHTS. THE WIND STOPS TO LOOK. SOMEWHERE BELOW SOMEBODY TURNS OVER, AND PULLS UP THE BLANKET, AND DOES.", "THE LAMPLIGHTER", P::Chest),
        t(S::GreenMan, "THE GREEN MAN", "WAIT FOR THE GREEN MAN. NOBODY ELSE DOES.", "NO CAR HAS COME BY FOR NINE YEARS. YOU WAITED. THE GREEN MAN BOWS, WHICH THEY DO NOT DO, AND THE BUTTON DROPS OPEN LIKE A DRAWER.", "THE LAST CITIZEN", P::Laugh),
        t(S::GlassSong, "IT REMEMBERS", "FROM THE SMALLEST TO THE TALLEST. IT REMEMBERS.", "THE GLASS PLAYS IT BACK, LOWER, AND THEN GOES ON WITH A PART YOU DID NOT PLAY. IT IS THE SOUND A CITY MAKES ON A WARM EVENING.", "THE TUNER", P::Floats),
        t(S::LonelySeat, "THE LONELY SEAT", "FLUSH THREE TIMES. WE WILL KNOW.", "ONCE FOR WHAT WAS. ONCE FOR WHAT IS. ONCE BECAUSE IT WORKS, OUT HERE, WITH NO PIPES. APPLAUSE COMES FROM NOWHERE. IT IS SINCERE.", "THE ENTHRONED", P::Laugh),
        t(S::NineForty, "THE TIME IS NINE FORTY", "THE CLOCKS SAY IT. THE PHONES SAY IT. NOBODY EVER DIALS IT: 0940", "PLATFORM TWO, SAYS A TIRED MAN. IT IS NOT LATE, SIR. IT IS ONLY FAR. MARROW? HE GOT ON. HE LEFT SOMETHING FOR WHOEVER WOULD ASK.", "THE PASSENGER", P::Thing(Rare::Great)),
    ]
};

impl Secret {
    pub const MANY: usize = TALES.len();
    /// All that is told of it.
    pub fn tale(self) -> &'static Tale { &TALES[self as usize] }
    /// The one of that number, if there is one.
    pub fn nth(n: u8) -> Option<Self> { TALES.get(usize::from(n)).map(|t| t.what) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_where_its_number_says_and_has_a_hint_and_a_story() {
        for (n, t) in TALES.iter().enumerate() {
            assert_eq!(t.what as usize, n, "{:?}", t.what);
            assert!(t.hint.len() > 10 && t.story.len() > 60 && t.story.len() < 260 && t.hint.len() < 130, "{:?}", t.what);
            assert!([t.name, t.hint, t.story, t.title].iter().all(|s| *s == s.to_uppercase()));
        }
        assert!(TALES.len() >= 25);
    }
}
