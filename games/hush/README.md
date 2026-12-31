# HUSH

The bells of Lowmarch have stopped. Something under the church keeps the hours now, and
people go down to ask it why. A first-person roguelike RPG for one to four players.

```bash
cargo run --release -p hush
```

* **Fights are about timing.** Blocks, clean dodges, broken guards, and changing between two
  sets of weapons. What you hold in each hand decides how you fight.
* **Doors, streaks and wagers.** At a stair you pick what is behind it and what it pays. Kills in
  a row pay more the longer they go on; gold can be bet on the next floor, or buys a round.
* **Skills are moves.** Fifty-six of them on seven branches and not one plain number: charges, a
  lamp that blinds, wisps out of the dead, a squire who roams near you.
* **A story that is kept.** The host's save drives it; friends bring their own delver, and
  what they find is theirs.
* **Dungeons under a town**, each region with its own creatures, lord, secrets and songs.
* **The way down is a fight.** The guardian below knows you are coming. It sends its own after you
  on every floor, and the stair, and then the door of its hall, have to be won: wave after wave,
  the last of them led by somebody with a name.
* **A map worth opening.** Mark a place on it and find it on the compass along the top and as a
  light in the dark; friends see your mark too. The small map shows all the large one does.
* **Nothing merely falls over.** Flesh goes limp and is thrown by the blow, bones and brass come
  apart and clatter, crawlers curl up on their backs, shadows go into themselves, and what is left
  goes to embers where it lies (`src/client/ends.rs`, on `oz_engine::skeleton::Fallen`).
* **Guardians** at the end of every region, each in a hall of its own that takes fire as they
  get up. They leap, call down light and send rings across the floor; what they are about to
  strike is lit first. They change twice before they fall.
* **The Endless Vigil** is fighting and nothing else: level after level of waves, each worse than
  the last, with a camp under each to spend gold in and a guardian every fifth. Everybody starts
  with nothing, the party has to be in before the first stair, and it ends when all have fallen.
  Four difficulties, and goals that win gear, dyes and a better start for good.
* **One book of three pages.** Gear is a plain list that says at once whether a thing is better
  than what is on; one button wears the best of everything, another clears out the junk.
* **The guide** is a magazine of everything in the game, in the start menu and the pause menu. Every
  foe, guardian, suit and weapon in it stands up from the page and moves, and a line runs along the
  score of its blows as it deals them. It is made from the tables the game is played by, so it is
  never out of date. What would spoil the story is behind a red page at the end.
* **Friends** opens a door with a code. No server, no account: see the main README.

Every key and button can be changed under **Settings**. **How to play** says what matters in short,
and **The guide** says all of it.
Settings and saves live in the user's config folder under `opnix-zone/hush`, or in `HUSH_HOME`.

## Where things are

| Folder | What is in it |
|--------|---------------|
| `src/data` | Everything the game knows: weapons, creatures, gear, spells, quests, regions, words. |
| `src/sim` | The rules. No Bevy, no pictures: a `Game` that is stepped, saved and sent. What guardians do before everybody is in `feat.rs`. |
| `src/sim/vigil.rs` | The endless vigil: waves, camps, who may join, how it ends. Its floors are dug in `sim/build/arena.rs`; difficulties and goals are in `data/vows.rs`. |
| `src/sim/tricks.rs` | What the skills do. `sim/doors.rs`: doors and wagers. `sim/glory.rs`: streaks and who did what. `sim/company.rs`: whoever fights for you; they can never hurt a delver. |
| `src/sound` | Which sound goes with what, and the songs. |
| `src/client` | Pictures, hands and pages. It asks the rules and never decides. |
| `src/net.rs` | Friends: a lobby with a code, and what is said through it. |
| `src/client/magazine.rs` | The guide as it is read in the game. `magazine/issue.rs` says what is on its pages, `magazine/press.rs` lays them out. Whatever is added to a table is in it by itself; advice is written in `src/data/guide.rs`. |
| `guide` | The same guide as a printed book of about 130 pages. Its README says how to print it. |

For whoever works on it: `HUSH_SHOW=<scene> OPNIX_SHOT=<file.png>` plays a scene, takes its
picture and closes (`src/client/dev.rs` lists the scenes; `sent:7` is somebody climbing out of the floor, `ends:12:GHOUL+DROWNLING` shows how they fall; `lord:3` is a guardian getting up,
`lord:3:RAIN` one of its feats, `vigil:4:WAVE` and `camp:3` the endless vigil, `front:0:GUIDE/foe:Ghoul/1` the guide open at the ghoul, one thing further down, and `OPNIX_FRAMES=60,90,120` takes several); `OPNIX_BENCH=60` times it instead.

### Edges

`cargo test -p hush --test edges` takes every weapon, piece, charm, named thing, belt item, spell,
prop, event and creature to its edges: with none and with too much, twice over, in the wrong place,
in a friend's hands, kept and read again. It walks the tables, so a new entry is tried by itself.
`HUSH_MONKEY=5000 HUSH_MONKEY_FROM=1000 cargo test -p hush --test monkey` plays that many games at
random. What a file or a guest says of a delver goes through `Save::made_sound` first.

### Guardian models

The six animated body parts are built in `src/client/beings.rs` and `beings/aside.rs`.
The Choirless and Ferrywife have custom hands and weapons in their builders.
`beings/regalia.rs` adds the other guardians’ equipment to the moving parts and
shares a grip that moves with the weapon. Keep each complete model below 110,000
triangles, including its glowing surfaces. Check with
`cargo test -p hush everything_has_a_body_that_stands_on_the_floor`.

### Player and weapon models

Players and the people of Lowmarch share the face builder in `src/client/heads.rs`.
The skull, facial features and hairline use one profile in millimetres. Check
the uncovered head and hood together when changing its proportions.
The four starting looks come from `Looks::of_seat`. The player’s hands follow
the items they hold in `beings::delver`. The first-person view uses the separate
`steel::sleeve` mesh, coloured and fitted with gloves in `garb::sleeve`.
The blade, guard and grip share a local origin in `steel::weapon`. A bow has a
vertical grip. Check both grip orientations when changing a hand.
