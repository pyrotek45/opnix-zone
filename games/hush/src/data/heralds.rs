//! How each guardian makes itself felt before it is seen: what it says on the two floors above its
//! own and at its door, who it sends, and what they are called.

use super::foes::Kind;

/// What a region hears of its guardian on the way down to it.
#[derive(Debug)]
pub struct Herald {
    pub of: Kind,
    /// When it first sends somebody, on each of its three floors.
    pub hunts: [&'static str; 3],
    /// When they come to the stair, twice, and then to its own door.
    pub stands: [&'static str; 3],
    /// Under the name of its stand, when the last of them is down.
    pub yields: [&'static str; 3],
}

static HERALDS: [Herald; 13] = [
    Herald {
        of: Kind::Choirless,
        hunts: ["SOMEBODY BELOW HAS COUNTED YOU. HE IS SENDING THE FIRST HOUR.", "HE HAS LOST COUNT, AND HE THINKS IT IS YOUR FAULT.", "YOU CAN HEAR HIM COUNTING THROUGH THE FLOOR. HE IS NEARLY THERE."],
        stands: ["ONE, SAYS SOMEBODY UNDER THE STAIR. AND THEY GET UP.", "TWO, HE SAYS. THERE ARE MORE OF THEM ON TWO.", "THREE. ALL THAT EVER RANG FOR HIM STAND BEFORE HIS DOOR."],
        yields: ["HE STARTS AGAIN FROM ONE.", "HE HAS STOPPED COUNTING. HE IS LISTENING.", "BEHIND THE DOOR SOMEBODY PUTS DOWN A ROPE."],
    },
    Herald {
        of: Kind::Ferrywife,
        hunts: ["AN OAR, SOMEWHERE. SHE KNOWS THAT YOU HAVE NOT PAID.", "THE WATER IS HIGHER THAN IT WAS. THERE ARE FACES IN IT.", "HER LANTERN GOES BY UNDER THE FLOOR."],
        stands: ["SHE HAS SENT FOR THE FARE.", "THEY COME UP OUT OF THE WATER, ALL OF THEM OWING.", "EVERYONE SHE EVER TOOK ACROSS IS STANDING IN YOUR WAY."],
        yields: ["THE WATER GOES BACK A LITTLE.", "AN OAR STOPS.", "HER BOAT TOUCHES THE OTHER SIDE OF THE DOOR."],
    },
    Herald {
        of: Kind::Hourwarden,
        hunts: ["A CLOCK STRIKES, AND THEY ALL TURN ROUND.", "IT IS LATER THAN IT WAS. THE HOUNDS ARE OUT.", "EVERY CLOCK HERE HAS STOPPED AT THE SAME TIME. IT IS THIS ONE."],
        stands: ["THE HOUR IS UP, SAYS THE WALL.", "THE STAIR IS LOCKED AT NIGHT. IT IS NIGHT.", "HE HAS WOUND ALL OF THEM AT ONCE."],
        yields: ["TICK.", "TOCK.", "BEHIND THE DOOR A SPRING LETS GO."],
    },
    Herald {
        of: Kind::LanternStag,
        hunts: ["A GREEN LIGHT BETWEEN THE TREES. IT LOOKED AT YOU.", "NOTHING IN THE WOOD IS MAKING A SOUND. THEN ALL OF IT DOES.", "THE TREES HAVE TURNED ROUND TO WATCH."],
        stands: ["THE WOOD DOES NOT WANT YOU TO GO ON.", "THEY COME OUT FROM UNDER THE ROOTS, FOR THE LIGHT.", "IT CALLS ONCE. EVERYTHING THAT IT FEEDS COMES RUNNING."],
        yields: ["THE LIGHT GOES ON AHEAD OF YOU.", "SOMETHING LARGE IS WALKING BESIDE YOU, NOT FAR OFF.", "THE BRANCHES OPEN. IT HAS BEEN STANDING THERE ALL THIS TIME."],
    },
    Herald {
        of: Kind::Bellfounder,
        hunts: ["A HAMMER, FAR DOWN. HE NEEDS MORE METAL.", "THE WALLS ARE WARM. HE HAS OPENED THE KILN.", "HE HAS STOPPED HAMMERING, TO HEAR YOU COME."],
        stands: ["HE HAS SENT HIS BOYS UP FOR YOU.", "THEY ARE GLOWING. THEY WERE NOT LET COOL.", "EVERYTHING HE EVER CAST AND CRACKED IS AT HIS DOOR."],
        yields: ["THE HAMMER STARTS AGAIN, FASTER.", "GOOD METAL, SAYS SOMEBODY BELOW.", "THE DOOR IS HOT TO THE HAND."],
    },
    Herald {
        of: Kind::OtherHesk,
        hunts: ["A LIGHT GOES ON IN A WINDOW. SOMEBODY YOU KNOW IS STANDING IN IT.", "HE HAS TOLD THEM HOW YOU FIGHT.", "YOUR OWN FOOTSTEPS COME BACK A LITTLE LATE."],
        stands: ["SHOW ME WHAT YOU REMEMBER, HE SAYS.", "AGAIN, HE SAYS. WITH MORE OF THEM.", "THE WHOLE STREET HAS COME OUT TO SEE HOW YOU WERE TAUGHT."],
        yields: ["BETTER, SAYS NOBODY.", "YOU DROP YOUR SHOULDER, HE SAYS. YOU ALWAYS DID.", "THE DOOR IS OPEN. IT WAS ALWAYS OPEN FOR YOU."],
    },
    Herald {
        of: Kind::Choirmother,
        hunts: ["SHE HUMS ONE NOTE. THEY ALL TURN TO FIND IT.", "THE SECOND VERSE IS ABOUT YOU.", "SHE IS SINGING SOFTLY, SO AS NOT TO WAKE YOU."],
        stands: ["THEY COME IN ON THE BEAT.", "THE WHOLE LEFT SIDE OF THE CHOIR STANDS UP.", "ALL RISE."],
        yields: ["A REST OF FOUR BARS.", "SHE TURNS THE PAGE.", "BEHIND THE DOOR SHE BREATHES IN."],
    },
    Herald {
        of: Kind::Mae,
        hunts: ["\"THEY DON'T LISTEN TO ME. RUN.\"", "SOMEBODY HAS CUT THE ROPES. THEY COME DOWN WITH THEM.", "SHE HAS BEEN HERE. EVERYTHING IS QUIET WHERE SHE HAS BEEN."],
        stands: ["\"I ASKED YOU TO GO HOME.\"", "\"PLEASE. THIS IS THE NICE WAY.\"", "\"IF THEY STOP YOU, THEN I DON'T HAVE TO.\""],
        yields: ["\"...ALL RIGHT.\"", "\"YOU GOT GOOD. WHEN DID YOU GET GOOD?\"", "SHE IS STANDING ON THE OTHER SIDE OF THE DOOR. YOU CAN HEAR HER NOT CRYING."],
    },
    Herald {
        of: Kind::FirstSleeper,
        hunts: ["SOMEBODY SMALL TURNS OVER IN HER SLEEP. THE FLOOR TURNS OVER TOO.", "SHE IS DREAMING OF YOU NOW.", "HUSH, SAYS EVERYTHING."],
        stands: ["SHE DREAMS THAT YOU ARE STOPPED.", "SHE DREAMS IT AGAIN, WITH TEETH.", "EVERYONE WHO EVER SANG TO HER IS STANDING ROUND THE BED."],
        yields: ["SHE SETTLES.", "ONE EYE OPENS. IT IS NOT IN A FACE.", "THE DOOR IS A SMALL ONE. YOU HAVE TO BEND."],
    },
    Herald {
        of: Kind::NightNurse,
        hunts: ["A LAMP GOES ALONG THE WARD, OUT IN THE SNOW.", "SHE IS DOING HER ROUNDS. YOU ARE ON THEM.", "SHE HAS WRITTEN YOUR NAME ON THE BOARD."],
        stands: ["YOU SHOULD BE IN BED.", "SHE HAS CALLED FOR HELP WITH YOU.", "ALL HER PATIENTS ARE UP."],
        yields: ["A PENCIL MAKES A NOTE.", "COLD HANDS, SAYS SOMEBODY.", "THE DOOR HAS A SMALL WINDOW IN IT. THERE IS AN EYE IN THE WINDOW."],
    },
    Herald {
        of: Kind::SwallowedWord,
        hunts: ["THE WALLS SWALLOW.", "SOMETHING BELOW HAS THE TASTE OF YOU NOW.", "YOU ARE BEING CHEWED OVER."],
        stands: ["IT BRINGS THEM UP.", "IT BRINGS UP MORE OF THEM.", "EVERYTHING THAT IT COULD NOT KEEP DOWN IS IN FRONT OF YOU."],
        yields: ["IT SWALLOWS AGAIN.", "A LONG WAY OFF SOMETHING BEGINS A WORD.", "THE DOOR IS WET, AND OPENS LIKE A MOUTH."],
    },
    Herald {
        of: Kind::KeeperOfNames,
        hunts: ["A PAGE IS TURNED. IT IS YOURS.", "SOMEBODY IS READING YOU OUT, AND THEY ARE LISTENING.", "IT HAS COME TO THE LAST LINE ABOUT YOU."],
        stands: ["YOU ARE OVERDUE.", "ALL THE FOOTNOTES GET UP.", "EVERYBODY WHO HAS BEEN CROSSED OUT HAS COME TO THE DESK."],
        yields: ["A NIB SCRATCHES.", "IT HAS SPELT YOU WRONG, AND BEGINS AGAIN.", "BEHIND THE DOOR A LARGE BOOK IS CLOSED."],
    },
    Herald {
        of: Kind::Ringmaster,
        hunts: ["LADIES AND GENTLEMEN, SAYS NOBODY.", "THE BAND STRIKES UP. THERE IS NO BAND.", "THE LAST ACT, HE SAYS. HE MEANS YOU."],
        stands: ["SEND IN THE CLOWNS.", "THE LIGHTS SWING ROUND TO YOU.", "THE WHOLE COMPANY, FOR ONE NIGHT ONLY."],
        yields: ["SOMEBODY CLAPS, TWICE.", "THEY WANT MORE.", "THE CURTAIN IS THE DOOR. IT GOES UP."],
    },
];

/// What is heard of a guardian before it is met. None for those that nothing leads up to.
pub fn herald(of: Kind) -> Option<&'static Herald> {
    HERALDS.iter().find(|h| h.of == of)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::regions::REGIONS;

    #[test]
    fn every_region_hears_of_its_own() {
        for r in &REGIONS {
            assert!(herald(r.lord).is_some(), "{}", r.name);
        }
    }
}
