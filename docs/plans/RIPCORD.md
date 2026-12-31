# RIPCORD

*Two tops go into a dish. What the last one spinning says is so.*

A town to walk through, alone or with up to seven friends, whose people settle everything with
spinning tops. The battles are the heart; everything else gives a reason for the next one.

## A battle

| You do | It beats | It loses to |
|---|---|---|
| **Dash** | whoever does nothing, and a slam in the air | a parry: guard raised just before it lands |
| **Guard** | takes the edge off a dash | a slam |
| **Slam** | a guard | stepping aside |
| **Special** | what the core does, when its charge is full: fighting well fills it | |
| **Trick** | a small move of one's own, for some charge | |

* Everything costs **wind**, which comes back by keeping away.
* Three ways to win: they **stop**, they fly **out** through a gate, or they **burst**, because every
  hard hit loosens their lock.
* The cord comes first: a needle, and a golden zone. A perfect pull is worth having, never the match.
* Eighteen dishes, each with one idea: ice, lava, bumpers, wind, a pit, doors, planets, a turning arm.
  Whoever asks for a battle lays out theirs.

The rules are in `battle.rs` and know nothing of screens. The host runs them; a guest's own top
answers at once and is put right softly.

## Parts

Crest, blade, disc, tip, core and cord: 510 in all, in six rarities and eight tribes. A part has numbers
and mostly a **rule** (`rules.rs`), which is data and not code, so a build is a sum of ideas: trails of
fire and a tip that never stands still, spin stolen by turning backwards, a burst that is survived
once. Three or five of a tribe wake its gifts, and 36 pairs are **duets** (`extras.rs`): put into one top
they wake something of their own. A part can be **stamped** with a small habit, and three spares
**forged** into one of the next rarity. Spares become scrap, and scrap makes parts better.

A test plays hundreds of battles between builds, so that no tribe wins too often and rarer is better
but not certain.

## The town

`city.rs` lays it out from splines: streets that wind, a canal, ten squares, five **hidden courts** at
the end of narrow gaps, houses along everything, seven shops. `build.rs` puts it up; `life.rs` fills it
with passers-by, people at café tables, trams, pigeons, cats. What moves there is worked out from the
room's clock, so every machine sees the same and nothing of it is sent.

| Who | Where | What it is good for |
|---|---|---|
| People of the six quarters | squares | parts; the last of each eight is a champion with a badge |
| People of the hidden courts | on no map until found, or heard of over tea | a name: twice as much; losing costs coins |
| OVERWIND's people | before the glass tower, and on the greens | money: five times as much; they want a name first |
| THE CORDMASTER | the plaza | the last cord |
| THE BLOOM and THE HOURS | the Undertown | two more tribes, two more badges |

* **A name** has seven steps, NOBODY to LEGEND. The better somebody is, the more of a name they ask
  for. A step once made is never lost.
* Some are **itching for a battle**, for a minute or so: a golden mark over them, and half as much again.
* **The Warm Cup** sells drinks that work for the next battles, and a rumour that puts a hidden court on
  the map.

**Getting about** (`chart.rs`, `party.rs`). `chart::signs` is the one list of what there is to walk to
(where the story or a followed favour goes on, a parcel, the way one marked, what friends point at); the
small map, the large one and the marks in the street all draw it. A place is remembered as `been{site}`
the first time somebody stands in it, and the tram goes only there: the town is walked once before it is
skipped. Nobody rides with a parcel.

**The Undertown** (`below.rs`) is a cavern of its own, far to the side of the town in the same world, reached
by the lift before the glass tower once the story has it moving. `below::is(p)` tells where somebody is;
the air, the song, the map and the crowd change by that.

## Together

`party.rs` holds what friends need. A mark goes to the host as `Say::Mark` and to all as `News::Mark`, with
what it points at rather than words. How a friend's battle ended is told as if they said it, from the same
`News::Over` everyone gets. Rare finds go out as plain chat (a setting turns that off). Going to a friend who
plays means watching them. Nothing one player does in a menu stops another.

`Kind::Practice` is a battle against a dummy: nobody holds its cord, it gets its spin back, `settle` never
sees it, and whoever tried something is put back where they stood. `fitter.rs` puts a top together by
exchanging one part at a time until nothing gets better, once from the top in hand and once from each tribe.

## More to do

All in `doings.rs`, without a screen:

| What | How it goes |
|---|---|
| **Cups** | nine, three on each green: three opponents in a row, lose one and it is over |
| **The Deep** | from the well downwards: beat a floor, choose one of three gifts that work only there, three lives, a guardian every tenth floor |
| **Lost springs** | sixty, some only for those who jump; every tenth brings a pack |
| **Parcels** | from the café to somebody across the town, against the clock |
| **The magnet** | into the canal: pull while the needle is on the bright part |
| **Favours** | twenty people with something on their heart (`story::FAVOURS`); a sign over them says so |

## The story

Five acts and 38 chapters (`story.rs`), each told by somebody of the town and each ending with something done:
a battle, a name, a badge, a court found, a floor reached. The last one asks something, and the town
remembers the answer. OVERWIND, in the only straight building in town, buys the
ground under the dishes. The six badges are more than badges. What sleeps under the plaza turns over.
Each player goes through it at their own pace, and battles won together count for both.

## Fair

Coins are only earned. Every pack shows its chances, and something epic or better comes within a
known number of packs. Parts are never lost by losing.

## Pictures and films

`OZ_SCRIPT` takes, besides the words every arcade game knows: `rich`, `gear tribe seed`, `bot skill`,
`go x z yaw`, `open page tab`, `duel who dish`, `brawl site dish seed level`, `titan seed`, `seed n`, and
`tale chapter`, `deep floor` (200 is the first top), `run`, `cast`, and `cam`, which is explained at `scene::filmed`.
