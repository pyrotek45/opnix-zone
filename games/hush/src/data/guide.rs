//! What the guide says in its own voice: the magazine that lies in the start menu, and the same
//! one printed (`games/hush/guide`). Whatever is a name or a number in the game itself is taken
//! from the other tables, and is not written here. Written as one would print it; the game's own
//! letters are capitals.

use super::{arms::Weapon, foes::Omen, gear::{Held, What}, lords::Feat, suits::Suit};

/// Something said, and what it is about.
pub type Said = (&'static str, &'static str);

/// A way to play a calling, from head to foot.
pub struct Build {
    /// Which of [`super::people::CALLINGS`].
    pub calling: &'static str,
    pub name: &'static str,
    pub hand: Weapon,
    /// What the other hand holds, if the first leaves it free.
    pub other: Option<What>,
    pub suit: Suit,
    /// In the order they can be learnt.
    pub skills: &'static [&'static str],
    pub play: &'static str,
    pub care: &'static str,
}

const SHIELD: Option<What> = Some(What::Worn(super::gear::Slot::Shield));
const BUCKLER: Option<What> = Some(What::Held(Held::Buckler));

pub static BUILDS: [Build; 12] = [
    Build {
        calling: "BULWARK", name: "The shut door", hand: Weapon::Mace, other: SHIELD, suit: Suit::Gravewarden, skills: &["SHOULDER FIRST", "GET OFF ME", "RETURN TO SENDER", "GET UP", "CLAPPER", "PERFECT PITCH"],
        play: "Arrive at a run: Shoulder First puts the front row on the floor. Then do not move. Raise the shield just before a mark shuts, and all of them are thrown back, rung and shaken at once. One heavy blow with the mace sets off the toll in every one of them. Gravewarden pays you a ward for each that falls, so a crowd is a meal.",
        care: "Red diamonds go through shields. The one dodge you must learn is that one.",
    },
    Build {
        calling: "KNAVE", name: "Nobody there", hand: Weapon::Dagger, other: Some(What::Arm(Weapon::Shortsword)), suit: Suit::Crowfather, skills: &["PAPER CUT", "UNNOTICED", "LAST WORD", "LONG SECOND", "GLASS HEART"],
        play: "Dodge through them, not away: Paper Cut opens each on the way. Late dodges slow the world, and Long Second gives you a room to walk about in while it is slow. Anything that reels with little life left is simply over. The whole Crowfather gives you the two skills you did not take.",
        care: "Glass Heart doubles what you give and what you get. Take it last, on the day you notice that nothing has hit you for a while.",
    },
    Build {
        calling: "MAGUS", name: "Said twice", hand: Weapon::Staff, other: None, suit: Suit::Mourner, skills: &["THIRD TIME", "HOT BLADE", "SOUL SHOT", "WILDFIRE", "BLOOD INK"],
        play: "Blood Ink and Twice Told shut each other out. The Mourner, worn whole, makes spells fly in pairs all the same, so you have both. Count your spells: every third is free and twice as strong, so make it the large one. Between them strike with the staff. Three blows go off with what you said last, and the spirit comes back.",
        care: "With Blood Ink an empty bar is paid in life. That is a tool with a full belt of tonics, and a funeral without one.",
    },
    Build {
        calling: "RINGER", name: "The last note", hand: Weapon::Handbell, other: SHIELD, suit: Suit::Bellfounder, skills: &["CLAPPER", "PERFECT PITCH", "NINTH STROKE", "TENOR BELL", "SHOULDER FIRST"],
        play: "Everything you do fills them with toll, and the Bellfounder makes them ring each other. Let it gather. Then one heavy blow, and Clapper lets all of it go at once. Your art staggers the whole room, so use it when the room is full, not when you are afraid.",
        care: "It is a slow way to fell anything alone. Carry a second set with a sword in it, and change as they reel.",
    },
    Build {
        calling: "SEXTON", name: "Harvest", hand: Weapon::Scythe, other: None, suit: Suit::Ossuary, skills: &["RUN RED", "OPEN WIDE", "LEFTOVERS", "HANG THEM UP", "PAPER CUT"],
        play: "Open them with the string, then drag them in with a heavy blow: Open Wide tears every wound at once. What is left over goes into the next one, and each that falls makes you faster. Ossuary gives life for every hit and a ward for every kill. The more there are, the safer you are, and nobody will believe you when you explain it.",
        care: "Guardians are one, not many. Save the art and your tonics for them.",
    },
    Build {
        calling: "LAMPLIGHTER", name: "The whole street", hand: Weapon::Lantern, other: BUCKLER, suit: Suit::Kilnborn, skills: &["LOOK HERE", "HOT HEELS", "SHOWER OF SPARKS", "BLAZE", "GRAND FINALE"],
        play: "Come in with the lamp out. Put it on in their faces, and they reel. Dodge round them and the fire you leave does the rest: Kilnborn makes the burning go up and take the next with it, so you need only light one. Your art goes off twice, and a doorway is a fine place for both.",
        care: "Little in the Kilns or the tower minds fire. Down there, let the second set be something cold.",
    },
    Build {
        calling: "BUTCHER", name: "One good swing", hand: Weapon::Maul, other: None, suit: Suit::Butcher, skills: &["SHOULDER FIRST", "FROM ABOVE", "GROUNDBREAKER", "GHOST BLOW", "RUN RED", "OPEN WIDE"],
        play: "You have four ways to begin a swing and only one of them is standing still. Run in, dodge in, or let it go by itself: Ghost Blow walks on through all of them after you have stopped. The suit makes them bleed, and drinks. Open Wide sends the bill.",
        care: "The maul eats a quarter of your breath. Never swing with less than a dodge left over.",
    },
    Build {
        calling: "PENITENT", name: "Under a third", hand: Weapon::Flail, other: Some(What::Held(Held::Relic)), suit: Suit::Redhand, skills: &["RUN RED", "SPITE", "OPEN WIDE", "THIRST", "LEFTOVERS"],
        play: "Your art takes a fifth of your life. Good. Redhand, worn whole, hits harder the less of you there is, and gives a sixth of you back for finishing what reels. So stay low, let them hurt you once, and answer for four seconds. Thirst keeps you where you want to be.",
        care: "From the seventh floor there is a second ring behind the first. It is meant for you.",
    },
    Build {
        calling: "MIDWIFE", name: "Nobody dies tonight", hand: Weapon::Shortsword, other: BUCKLER, suit: Suit::Watch, skills: &["NOT ALONE", "ALL RISE", "PASS IT ROUND", "GOOD COMPANY", "CHORUS"],
        play: "For a party, and nothing else comes close. Stand in the middle. Everyone near you hits harder, takes less, drinks when you drink, and mends when you kill. When somebody is down, go to them at once: getting them up knocks over everything that stood round them.",
        care: "Alone, half of this does nothing. Not Alone does: somebody in old armour walks with you. Take that one, and then Steel.",
    },
    Build {
        calling: "WARRENER", name: "Red snow", hand: Weapon::Axe, other: Some(What::Arm(Weapon::Crossbow)), suit: Suit::Stag, skills: &["PAPER CUT", "UNNOTICED", "LAST WORD", "RUN RED", "OPEN WIDE", "THIRST"],
        play: "Walk. What has not seen you takes two and a half times the harm, from a bolt as well. Open the wound with that, close with the axe, tear it with a heavy blow, and be somewhere else. The Stag gives life for hunting well, and you are fast enough to choose every fight.",
        care: "Do not run. Running is heard. Walk, and let them have their backs to you.",
    },
    Build {
        calling: "TOLLMAN", name: "Rude and rich", hand: Weapon::Rapier, other: Some(What::Arm(Weapon::Dagger)), suit: Suit::Crowfather, skills: &["SHOULDER FIRST", "FROM ABOVE", "THE OTHER HAND", "LOOK HERE", "HOT HEELS", "LUCKY PENNY"],
        play: "Everything is the answer after the dodge, and The Other Hand gives you two of them: riposte, switch, and the second blade comes round already swinging. Lucky Penny fills your art with every coin you pick up, and nobody picks up more of them. The art is a coin toss with five good sides. Toss it often.",
        care: "You have less life than anybody. Until the fourth floor wear Scrap, of all things: seven rusted pieces make ripostes hit 40% harder.",
    },
    Build {
        calling: "BEEKEEPER", name: "Let them hit it", hand: Weapon::Halberd, other: None, suit: Suit::Kilnborn, skills: &["SHOULDER FIRST", "GET OFF ME", "RETURN TO SENDER", "GET UP", "CLAPPER", "PERFECT PITCH"],
        play: "A perfect block gives the blow back to whoever sent it, and yours adds up: calling, four pieces of Kilnborn, and the Thorned trait on armour. Get Off Me throws the rest of them back while it does. Big slow things kill themselves on you.",
        care: "What throws from afar does not care. Return to Sender is in here for a reason: take it third.",
    },
];

/// The first things to know.
pub static START: [Said; 6] = [
    ("Learn one foe", "Every foe does the same things in the same order, every time. Not nearly. Exactly. Stand still, watch it go round once with your shield up, and the fight is half over."),
    ("Look at the mark, not the arm", "The arms lie. The mark over the head closes as the blow comes, and lands when it shuts. A second ring behind the first means a second blow."),
    ("Breath is the real bar", "Life is what you lose. Breath is why. Blows, dodges, blocks and running share it. Stop at one dodge's worth, always."),
    ("Dodge late", "Early is safe and dull. Late, as the mark shuts, slows the world and makes the next blow a great one. The straw man in the square will let you practise all night."),
    ("Switch after you hit", "Change weapons just as a blow lands and the other comes round swinging. A mace to crack them, a sword to finish: that is one motion, once you have it."),
    ("Go home", "The pause menu takes the party up to town and keeps your place. Sell, sleep, and come back to the very same spot. Pride is not worth half your gold."),
];

/// The four marks, and what each asks of you.
pub static MARKS: [(Omen, &str, &str); 4] = [
    (Omen::Ring, "White ring", "A plain blow. A shield stops it, and a shield raised at the last moment breaks the one who dealt it."),
    (Omen::Diamond, "Red diamond", "A grab or a thrust. It goes through any shield. Dodge."),
    (Omen::Triangle, "Orange triangle", "It hits all round. Dodge through it, or be somewhere else."),
    (Omen::Dart, "Blue dart", "Something will fly. A shield stops it. A perfect block can send it back, with the right skill."),
];

/// How to know where to go, and what lies about there.
pub static WAYS: [Said; 6] = [
    ("Two maps, one truth", "The small map in the corner shows everything the large one does: doors, stairs, keys, chests, hands and friends. Hold the pack button for the large one."),
    ("Mark a place", "On the large map, mark any spot. It stands there as a light, shows on the compass at the top, and your friends see it too. Mark it again to take it away."),
    ("The compass", "The bar at the top says which way you face, and where the way on, your errand, your mark and your friends are. When you are lost, turn until something is in the middle, and walk."),
    ("Bright edges", "Whatever can be taken, opened or pulled has a bright line round it. A key stands in a light of its own, and can be seen across a hall."),
    ("Three pages, no more", "The book has three parts: what you have, what you can do, and what you know. The bumpers turn between them. In each, the list at the left is all there is."),
    ("Tidy up", "Let the figure's page put on the best of everything you have. Then Tidy Up marks all that is worse as junk, and Bram takes it in one go. What you mark as kept, nobody touches."),
];

/// How a place builds up to whoever keeps it.
pub static NEARER: [Said; 7] = [
    ("It knows that you are coming", "On every floor it sends some of its own after you, and says so first. More often, and more of them, the nearer you are. You need not go looking for a fight."),
    ("The stair is barred", "Before the way on opens you stand your ground there: wave after wave, each larger, and one of the old ones leads the last. A breath of life comes back between them. See it through, and there is gold, something to wear, and nearly half your life."),
    ("Its own door", "On the third floor of each place they stand before its hall instead, and there are three waves. Use the wait to drink, not to loot."),
    ("The entrance", "It shows itself once, properly. Watch: how it moves then is how it will fight. When you have seen it before, the use button gets it to the point."),
    ("It changes twice", "At two thirds of its life, and at one third. It gets larger, it learns a new string of blows, and it learns a new thing to do to the whole room."),
    ("The last of it", "In the end light rains on everybody, over and over, while it goes on fighting. Keep moving, and keep apart."),
    ("Then it is spent", "After each of the great things it does, it stands open for about two seconds. That is where the fight is won. Have breath left for it."),
];

/// What a guardian does before the whole room: what is seen, and what to do about it. None of
/// them can be blocked.
pub static FEATS: [(Feat, &str, &str, &str); 6] = [
    (Feat::Fall, "The fall", "It goes up, out of sight. A circle of light follows somebody, and then stops.", "When it stops, leave. Be back beside it as it lands."),
    (Feat::Rain, "The rain", "It hangs in the air with its arms up, and circles open wherever anybody stands.", "Walk in one long curve. Do not stop, and do not turn back into your own circles."),
    (Feat::Rings, "The rings", "It strikes the floor, again and again, and a ring runs out from each.", "Dodge through the ring as it reaches you, one dodge for each. A pillar stops them too."),
    (Feat::Spokes, "The spokes", "Lines of light walk out from its feet to the walls.", "Stand between two of them. The nearer the wall, the wider the gap."),
    (Feat::Slices, "The slices", "The floor is a cake, and every other slice is lit. Then those between.", "Stand at an edge. When the first lot has gone off, step across into it."),
    (Feat::Beams, "The turning light", "Walls of light turn about it, faster than they look.", "Walk round with them, or dodge through as they come. Close to it you have less far to go."),
];

/// Of the three doors at the foot of a stair.
pub static AT_THE_DOORS: [Said; 5] = [
    ("Three doors", "From the third floor on, and in every camp of a vigil, the way down may have three doors. Each says what is behind it and what it pays. Take one. Nobody has to take the worst."),
    ("When it pays", "When most of what lives behind it is dead, wherever you happen to be. Some ask for something besides, and say so on the door."),
    ("The one to begin with", "The Thin Door. Everything behind it breaks easily, and if you dodge at all it is the cheapest gold on the stair."),
    ("The one for four", "The Proud Door only opens for friends, and pays only if none of you goes down. Send in whoever talks the most."),
    ("Not today", "The Closing Door counts the seconds from the first that falls, not from when you walk in. Find them all before you touch one."),
];

/// Of gold laid on the next descent.
pub static WAGER: Said = ("A wager", "At the doors you can lay gold on nobody going down before the next stair. It comes back doubled, or it does not come back. A round for everybody costs a little more the deeper you are, and makes all of you hit harder until then.");

/// Of fighting one after another.
pub static STREAK: Said = ("The streak", "Fell one soon after another and you are on a streak, all of you together. It pays gold for each, and more the longer it gets. Every tenth rings out and staggers whatever is near. A real wound cuts it short.");

pub static VIGIL: [Said; 9] = [
    ("What it is", "A stair with no bottom. You go down it fighting, level after level, until all of you have fallen. Then you are told how deep you got, and you start again, because it was one level less than you wanted."),
    ("Everyone begins with nothing", "Your story, your gold and your things wait upstairs, and nothing that happens here touches them. Only your calling comes along. So a friend on their first night is worth as much as you are."),
    ("Come together", "Friends come in at the first camp. When you all start down it is shut behind you, and nobody else can join. Only somebody whose line went dead can come back, as they were."),
    ("Waves", "A level is over when every wave of it is dead. The last few are shown to you. Then the way down opens, and those who fell get up."),
    ("Camps", "Under each level there is a fire, and somebody to sell you things. Spend. Gold is worth nothing at all when the run ends. Mend, learn, take one thing from the hand, and choose a door."),
    ("Every fifth level", "A guardian. Clear what stands outside its hall and the door opens. Go in with full tonics and your art ready: that is what the camp above it was for."),
    ("What to buy", "Tonics first, always. Then an edge on the weapon you already like. Then armour. The run is lost by the one who saved up."),
    ("What to take", "Early, whatever keeps you alive. From about the seventh level, whatever ends a crowd: there will be one."),
    ("What stays", "How deep you got, and whatever you won by a goal. A thing with a name goes home into your story, too, and is in your pack at the start of every vigil after that."),
];

pub static TIPS: [&str; 32] = [
    "A foe that has not seen you takes a great blow. So does one with its back to you. Put the lamp out, and walk.",
    "The thin amber bar is stance. Empty it and what you hit reels, and takes nearly twice the harm.",
    "Throw bursting things at the floor. A Crucible between three foes hits three foes.",
    "Clean dodges and perfect blocks fill the art faster than anything else. So does being hurt, if you must.",
    "Nothing can touch you while you draw your art. It is also the best dodge you own.",
    "Take the gift on every floor. They last until you start down from the town afresh, so a long run is a strong run.",
    "Going up by the pause menu keeps your place and your gifts. Taking another way down does not.",
    "Lock on to flying things. Everything you loose then goes to their middle.",
    "The best hiding place for a wall that is not a wall is the second floor of a place. Listen for a very small bell.",
    "Running costs almost nothing. Running dry costs everything: you walk until some is back.",
    "Nothing dead can stand on salt. A bag of it in a doorway is a door.",
    "Tin whistles are for calling things to a place where you are not.",
    "Heavy blows crack shells. Shellguards and the Bellfounder are slow lessons in that.",
    "What a foe hates hits it far harder. Bring fire to the crypt, the wood and the snow, and frost to the Kilns.",
    "A mirrored foe swings what you swing. Change weapons and it stumbles.",
    "Two may strike at once from the fourth floor and three from the thirteenth. Fight in doorways.",
    "From the seventh floor, wait for the second ring before you answer.",
    "Bram can make the traits of a thing over. A good base with bad traits is not a bad thing.",
    "Weight counts all nine places together. Two heavy pieces will not make you slow. Six will.",
    "Wear one thing and show another: the look of any piece you have owned can go over any other.",
    "The rack keeps whole outfits. One for walking, one for guardians, one for your friends to laugh at.",
    "No skill is a number. Each is a new thing to do, so choose the one you will remember to use.",
    "At the tip of every branch hang two that shut each other out. You can unlearn them all in town for a little gold, and try the other.",
    "If a door in your head says turn back, count your tonics. Under two, it is right.",
    "A bargain in red is worth taking when you cannot feel the price. Magus: take the one that costs tonics. Penitent: do not.",
    "When the stair is barred, stand with a wall behind you before the first wave comes, not after the second.",
    "A streak is worth more than what they carry. Leave the chest until the room is quiet.",
    "Mark the hand on the map before you go for the key. You will want to find it again.",
    "Whoever is not being looked at by a guardian should be behind it. Change over when it turns.",
    "A guardian's circle fills before it goes off. You have longer than you think, and then no time at all.",
    "Lay the wager before the easy door, not the hard one. It pays the same.",
    "Levels come slowly now. The stand at the stair and the door you chose teach more than ten rooms of moths.",
];

pub static FRIENDS: [Said; 9] = [
    ("Getting together", "One of you takes Play With Friends on the front page, opens the door and reads out the code. The others type it. There is no account and no shop. Free public services help the games find each other; after that they talk straight to each other."),
    ("Whose story", "The story is the host's. Everyone brings their own delver, and takes home everything they found and learnt."),
    ("Falling", "You do not die at once. You lie there, and a friend can get you up. Clear the ground first: two of you down is much worse than one."),
    ("More of you, more of them", "Each friend brings more of them, and makes all of them tougher. It is not free help. It pays when you do things together: one draws, one breaks, one finishes."),
    ("One streak, one door", "The streak belongs to all of you, and so does what the door pays. At the end of a floor everybody hears who did most of what, and there is a purse in it."),
    ("Give and take", "Drop a thing and anyone can have it. Stand close and trade for the rest. Point at things with the point button, and everyone sees where."),
    ("The way home", "A Scroll of the Open Door from Merrin opens a way up that all of you can use, and back again, even in the middle of trouble."),
    ("Wear the Watch", "Two in Town Watch are worth three. Seven pieces give the wearer more harm with a friend near, and everybody near takes less."),
    ("Nothing to do tonight?", "The endless vigil. Everybody begins with nothing, so nobody is behind."),
];

pub static STRANGE: [Said; 11] = [
    ("The Tenth Bell", "You hear it from two rooms off. It walks. The crack is at its back, so get behind it."),
    ("The Collector", "It carries heads on its belt and comes in high, always. It is carrying a very good weapon as well."),
    ("The lamps go out", "All of them, for thirty-eight seconds. Backs to a wall. Do not swing at sounds; one of them is your friend."),
    ("The toll", "Somebody rings for them three times. Each time, they come. Find a doorway before the second."),
    ("The Red Hour", "Seventy-five seconds in which everything is angry, you included. Fell eight before it ends."),
    ("The one with the sack", "It runs. It will not fight. It has what it took from everyone before you."),
    ("The bearers", "Four of them, carrying a fifth. They would like it dark. Put your lamp out and let them by."),
    ("A feud", "Two foes want the same chest. Wait. Then fight the one that is left, which will be tired."),
    ("The stampede", "They are not running at you. They are running from something. Stand by a wall."),
    ("The kneeling", "A bell a long way down, and all of them kneel to it for eleven seconds. You may walk past. You may do worse."),
    ("Someone beside you", "Old armour, no face. It keeps a few steps off and goes for what goes for you. It never raises a hand to you, and it does not want anything."),
];

/// Who is in the town: a name, what they are, and what they are good for.
pub static TOWN: [(&str, &str, &str); 12] = [
    ("Bram", "smith and lender", "Buys, sells, and puts a better edge on anything. He can also cast its traits over. Do the edge last."),
    ("Merrin", "ropemaker", "Oil, salt, bellcord, whistles and the scroll that opens a door home. She sews pockets, too."),
    ("Olla", "of the inn", "A bed: sleep, and you wake whole. For gold she will make your tonics stronger, for good."),
    ("Ness", "the baker", "Bread. It is slower than a tonic and cheaper, and it is still warm."),
    ("Sister Pell", "at the chapel", "Lights a candle for you. Each is four more life, always. Nobody has ever regretted it."),
    ("Vale", "who fights", "Keeps the lists of bounties, and for a great deal of gold will show you something again."),
    ("Tavi", "who is small", "Asks questions. Do her errands: they pay more than you would think."),
    ("Hesk", "the warden", "Sent you down. Speak to them after every guardian."),
    ("The Widow Arden", "by the bridge", "Has lost something. So has everyone. Hers can be found."),
    ("Joss", "who fishes", "Pays for torn leaves of books. Do not ask what is in the river."),
    ("Old Tam", "who digs", "Has dug ten graves and filled nine."),
    ("The man on the barrel", "no one hired him", "Knows about the straw. Says a hundred. Will not say what comes after."),
];

/// How each of [`super::deeds::DEEDS`] is done, in the same order.
pub static DEEDS: [&str; 18] = [
    "Fell any guardian without being touched. Go back to the Choirless when you are strong: a foe you have outgrown still counts.",
    "Fell the Tenth Bell. From the fifth floor it hunts now and then. Get behind it: the front is shell.",
    "Fell the Collector. It copies your weapon, so change it, and it stumbles.",
    "Be on your feet when the lamps come back, thirty-eight seconds after they go out. A corner and a raised shield are enough.",
    "Still be standing after the third toll. Use a doorway, and keep your art for the third.",
    "Eight in seventy-five seconds, in the Red Hour. Do not clear a floor early if you are after this one.",
    "Catch the one with the sack. A bow, a bolt, Frost, or a Grave Step to get in front of it.",
    "When the bearers come, put out your lamp and leave them alone until they have passed.",
    "Fell a guardian with your lamp out. The Choirless keeps an even beat, so he can be done by ear.",
    "Land the last blow on a guardian with under 12% of your life left.",
    "Six perfect blocks on one guardian, with a shield. The Hourwarden and the Choirless give you the most rings.",
    "A hundred blows on the straw man in the square open the hatch by the barn. Go on to three hundred.",
    "Fall ten times and be carried home ten times. You will manage.",
    "Below the third floor, reach the way down with nothing on that floor felled. Lamp out, walk, and use Someone Else.",
    "Give away twelve life or more for good, in bargains with hands, boxes and strangers.",
    "Fell what waits at the end of all four side stairs: floors 4, 10, 16 and 22.",
    "Ring a chapel bell. Then ring it again, and again. Everything on the floor will hear the third.",
    "Read thirty of the stones. There are three in every place.",
];

/// Where what is hidden is.
pub static HIDDEN: [Said; 6] = [
    ("The nine bells", "One in each of the nine places on the main stair, on the second floor of each: 2, 5, 8, 11, 14, 17, 20, 23 and 26. Each hangs in a small chapel behind a wall that is not a wall. Stand still and listen for it, or learn Lucky Penny, which shows a crack of light. Last Candle shows them too."),
    ("The one in the water", "On the fifth floor, behind a hidden wall, there is a wide black pool with an island in it. It is not an island. Miremaw: fire, and stay out of the waves. The long wave comes first, and the short one hard behind it."),
    ("The hatch", "A hundred blows on the straw man in the square. Then look behind the barn. The Straw King does everything Hesk ever taught, all at once, and burns very well."),
    ("The fifth delver", "On the eighteenth floor, behind a hidden wall, and only if you have fallen at least once. It has your boots on. It fights with what you fight with. Change weapons and it does not know what to do with its hands."),
    ("The four stairs aside", "Floors 4, 10, 16 and 22 have a second stair: Winterglass, the Throat, the Stacks and the Last Fair. They are no harder than the floors beside them, and they have suits, foes and guardians of their own."),
    ("Below the bottom", "When it is over the stair stays open. From the twenty-eighth floor it does not end, and nothing there has any patience at all."),
];

/// How a box that is held shut by hands is opened.
pub static BOXES: [Said; 3] = [
    ("Three bells", "The verse says the order: who wakes her, who calls her down, who sends her back to bed. A wrong note wakes the floor."),
    ("Three candles", "Each burns forty-two seconds. Find all three first, plan the walk, and light the far one first."),
    ("Three figures", "Turn each until it looks at the box."),
];

/// What was done, for the sealed pages; and how the last of the endings is had.
pub static DONE: &str = "Bells do not give dreams. They take them out of somebody, and share them round. Forty years ago Lowmarch chose a child for it, wrote it down, signed it, and forgot. Her name is Wren. She is Hesk's daughter. She is six.";
pub static CARRIED: &str = "So Mae cut the tongues out of the bells, and the dreams stopped, and a child stopped crying. And every time you fell on that stair, and woke at home with half your gold, somebody had carried you up. You were asked it in a riddle, once: who carries you up?";
pub static THIRD: &str = "For the third, somebody has to know the whole tune. Find and free Rook (floor 5), Vex (floor 11) and Orin (floor 17). When Mae is beaten, let her live. And ring all nine of the hidden bells. Miss one, and the line is there, but you cannot say it.";

/// The seal before the last pages.
pub static STOP: [&str; 2] = [
    "After this page is everything else: where the secret places are, what the mouths want to hear, how each deed is done, who keeps the deepest places, and how it ends.",
    "It is a sad story and a good one, and you can only be told it once. Go and find out. We will still be here.",
];

/// What stands on a page nobody had anything for.
pub static NOTICES: [Said; 9] = [
    ("Bram buys", "Swords. Boots. The other boot. No questions, and please do not offer any answers."),
    ("Bread", "Ness bakes at four. If you smell it below the third floor, that is not Ness."),
    ("Lost", "One husband, tall, went down in the spring with a lantern. The lantern may be kept. Ask by the bridge."),
    ("Rope", "Measured, tarred and tested once. Merrin, by the well. Pay on the way down."),
    ("A bed", "Clean. Dry. You will not dream in it, but that is not the bed. Olla, at the inn."),
    ("Wanted", "Somebody to stand in the square and be hit. Must be patient. Straw preferred."),
    ("Teeth", "Bought. Whole ones, and in pairs. Leave them on the wall and do not wait."),
    ("Quiet, please", "Those who hear a small bell from inside a wall are asked to say so to nobody."),
    ("For the deep", "A lamp, a second lamp, and somebody to hold the first one. Ask your friends."),
];

/// How a string of blows goes, in signs the game's own letters have.
pub fn arrow(path: super::arms::Path) -> &'static str {
    use super::arms::Path;
    match path {
        Path::Right => ">", Path::Left => "<", Path::Thrust => "^", Path::Over => "V", Path::Up => "/", Path::Spin => "O", Path::Slam => "_", Path::Shot => "*",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{deeds, people::CALLINGS, skills::{Branch, SKILLS}};

    #[test]
    fn every_build_can_be_had_as_it_is_written() {
        for b in &BUILDS {
            assert!(CALLINGS.iter().any(|c| c.name == b.calling), "{}", b.calling);
            assert_eq!(b.other.is_none(), b.hand.facts().two_hands, "{}: what of the other hand?", b.name);
            let mut had: Vec<(Branch, u8)> = Vec::new();
            for name in b.skills {
                let skill = SKILLS.iter().find(|s| s.name == *name).unwrap_or_else(|| panic!("no skill is called {name}"));
                let place = SKILLS.iter().filter(|s| s.branch == skill.branch).position(|s| s.name == *name).expect("it was just found") as u8;
                assert!(skill.needs.is_empty() || skill.needs.iter().any(|n| had.contains(&(skill.branch, *n))), "{}: {name} comes too soon", b.name);
                assert!(skill.bars.is_none_or(|n| !had.contains(&(skill.branch, n))), "{}: {name} is shut", b.name);
                had.push((skill.branch, place));
            }
        }
        for c in &CALLINGS {
            assert_eq!(BUILDS.iter().filter(|b| b.calling == c.name).count(), 1, "{}", c.name);
        }
    }

    #[test]
    fn every_deed_and_every_feat_is_explained() {
        assert_eq!(DEEDS.len(), deeds::DEEDS.len());
        assert!(Feat::ALL.iter().all(|f| FEATS.iter().any(|(told, ..)| told == f)));
    }
}
