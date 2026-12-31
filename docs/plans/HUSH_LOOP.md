# HUSH: the loop

What the people who play it say: *we go down the well and look for fights, because that is the
fun part. There is no reason to spend money, the story does not pull, and it is a bit too easy.*

So **the fight is the heart of the game**, and everything else is there to make the next fight
better. This page is the whiteboard: what is wrong, what the loop should be, and what does it.

## What was wrong

| Felt | Because |
|------|---------|
| The same thing all evening | One floor is like the next: walk, find four of them, walk. Nobody ever chooses anything. |
| Gold is worth nothing | It buys what is lying about anyway, and never changes the next fight. |
| Too easy | Four people who hit well stun everything, and nothing asks for more. |
| Friends are beside each other, not together | Nothing anybody does is better because somebody else did something first. |
| The story is in the way | It asks one to stop fighting. |

## The loop

```
      a fight  ->  the streak climbs, gold and glory with it
         ^                         |
         |                         v
   a door is chosen:        a camp: honours are read out, gold is spent
   what comes next, and     on something that changes the next fight
   what it is worth                |
         ^-------------------------|
```

* **Every ten seconds**: a foe goes down. The *streak* climbs for the whole party, pays more the
  higher it is, and falls when somebody is hurt or nobody strikes. Playing well is louder,
  brighter and richer than playing safe.
* **Every ten seconds, together**: two of you on one foe within a moment is a *joint blow*. It
  hits harder and breaks stances. One sets up, the other finishes.
* **Every three minutes**: a level is won. *Honours* are read out, each with a purse: who felled
  most, who was hit least, who got whom up. Friends have something to boast about.
* **Every three minutes, a choice**: three doors, each saying what is behind it and what it pays.
  More danger, more reward, and it is the party that argues about it.
* **Every camp**: gold turns into the next fight. A round for everybody, a wager on the next
  level, a box nobody knows the inside of.
* **Every evening**: a goal met, something won that is kept, one level deeper than last time.

## The rules it follows

1. Nothing that is not a fight takes longer than a fight.
2. A choice always says what it costs and what it gives, in one line.
3. What one of you does should make the others look up.
4. Harder is always optional and always pays.
5. The story stays for those who want it, and is never between anybody and the next fight.

## Where it is

| Part | Code |
|------|------|
| The endless vigil, waves, camps | `sim/vigil.rs`, `sim/build/arena.rs` |
| How hard, goals and what they win | `data/vows.rs` |
| Streaks, joint blows, honours | `sim/glory.rs` |
| Being hunted, and the stand at every stair | `sim/dread.rs`, `data/heralds.rs` |
| What a door does, wagers, rounds | `sim/doors.rs` |
| Skills that are moves | `data/skills.rs`, `sim/tricks.rs` |
| The three doors, wagers | `data/doors.rs`, `sim/vigil.rs` |
