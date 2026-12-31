//! The tree. Seven branches, each a small tree of its own: it forks, crosses over, and ends
//! in two things that change how a fight goes. Only one of the two can be taken. Nothing on it
//! is a number: each is something to do, or something that happens and can be seen to.

use super::perks::{Perk::*, Perks};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    Steel,
    Shadow,
    Lore,
    Bell,
    /// For those who do not go down alone.
    Kin,
    /// For those who are at their best when it is going badly.
    Red,
    /// Lamps, luck and the arts.
    Wick,
}

impl Branch {
    pub const ALL: [Branch; 7] = [Branch::Steel, Branch::Shadow, Branch::Lore, Branch::Bell, Branch::Kin, Branch::Red, Branch::Wick];
    pub fn name(self) -> &'static str {
        ["STEEL", "SHADOW", "LORE", "BELL", "KIN", "RED", "WICK"][self as usize]
    }
    pub fn about(self) -> &'static str {
        ["STAND YOUR GROUND.", "BE ELSEWHERE.", "READ ON.", "BE HEARD.", "BE THERE.", "BLEED WELL.", "BURN LONG."][self as usize]
    }
}

pub struct Skill {
    pub name: &'static str,
    pub about: &'static str,
    pub branch: Branch,
    /// Where it hangs: column 0..5, row 0 at the root.
    pub at: (u8, u8),
    /// Any one of these (by place in this branch) opens it.
    pub needs: &'static [u8],
    pub ranks: u8,
    pub perks: Perks,
    /// Taking it shuts this one (by place in this branch).
    pub bars: Option<u8>,
}

/// Skills in each branch.
pub const PER_BRANCH: usize = 8;

const fn skill(branch: Branch, name: &'static str, at: (u8, u8), needs: &'static [u8], ranks: u8, perks: Perks, about: &'static str) -> Skill {
    Skill { name, about, branch, at, needs, ranks, perks, bars: None }
}
const fn last(branch: Branch, name: &'static str, at: (u8, u8), needs: &'static [u8], bars: u8, perks: Perks, about: &'static str) -> Skill {
    Skill { name, about, branch, at, needs, ranks: 1, perks, bars: Some(bars) }
}

use Branch::{Bell as B, Kin as K, Lore as L, Red as R, Shadow as H, Steel as S, Wick as W};

pub static SKILLS: [Skill; PER_BRANCH * Branch::ALL.len()] = [
    skill(S, "SHOULDER FIRST", (2, 0), &[], 1, &[(Charge, 1)], "RUN AT IT. DO NOT STOP WHEN YOU GET THERE."),
    skill(S, "GET OFF ME", (1, 1), &[0], 1, &[(Bash, 1), (Unheld, 1)], "NOT ONE OF THEM WAS STANDING VERY WELL."),
    skill(S, "FROM ABOVE", (3, 1), &[0], 1, &[(Slam, 1)], "OUT OF THE WAY, AND THEN BACK INTO IT."),
    skill(S, "RETURN TO SENDER", (0, 2), &[1], 1, &[(Mirror, 1)], "IT CAME WITH YOUR NAME ON. NOW IT HAS THEIRS."),
    skill(S, "GROUNDBREAKER", (2, 2), &[1, 2], 1, &[(Quake, 1)], "THE FLOOR IS A WEAPON TOO."),
    skill(S, "THE OTHER HAND", (4, 2), &[2], 1, &[(Flow, 1)], "THEY WERE WATCHING THE WRONG ONE."),
    last(S, "GET UP", (1, 3), &[3, 4], 7, &[(SecondWind, 1)], "NO. NOT LIKE THIS."),
    last(S, "GHOST BLOW", (3, 3), &[4, 5], 6, &[(Ghostblow, 1)], "IT GOES ON AFTER YOU HAVE STOPPED."),

    skill(H, "PAPER CUT", (2, 0), &[], 1, &[(Razor, 1)], "THROUGH, NOT ROUND."),
    skill(H, "NOT THERE", (1, 1), &[0], 1, &[(Burst, 1)], "SOMETHING COLD WAS STANDING WHERE YOU WERE."),
    skill(H, "UNNOTICED", (3, 1), &[0], 1, &[(Softfoot, 1), (Ambush, 1)], "THEY WERE LOOKING RIGHT AT YOU."),
    skill(H, "UNDERTOW", (0, 2), &[1], 1, &[(Undertow, 1), (Chill, 2)], "COME ALONG."),
    skill(H, "LAST WORD", (2, 2), &[1, 2], 1, &[(Finish, 1)], "IT WAS GOING TO SAY SOMETHING."),
    skill(H, "LONG SECOND", (4, 2), &[2], 1, &[(Longshadow, 1)], "THERE IS A ROOM IN THERE, IF YOU ARE QUICK."),
    last(H, "NEVER TOUCHED", (1, 3), &[3, 4], 7, &[(Rhythm, 1)], "KEEP COUNT."),
    last(H, "GLASS HEART", (3, 3), &[4, 5], 6, &[(Glass, 1)], "ONE OF YOU IS GOING TO BREAK."),

    skill(L, "THIRD TIME", (2, 0), &[], 1, &[(Third, 1)], "ONCE TO TRY IT. ONCE TO BE SURE."),
    skill(L, "HOT BLADE", (1, 1), &[0], 1, &[(Spellblade, 1)], "SAY IT TO THE EDGE."),
    skill(L, "SOUL SHOT", (3, 1), &[0], 1, &[(Soulshot, 1)], "IT WAS FINISHED WITH IT."),
    skill(L, "HALO", (0, 2), &[1], 1, &[(Halo, 1)], "STAND CLOSER. GO ON."),
    skill(L, "WILDFIRE", (2, 2), &[1, 2], 1, &[(Wildfire, 1), (Burn, 2)], "IT DID NOT MEAN TO SPREAD."),
    skill(L, "COLD SNAP", (4, 2), &[2], 1, &[(Shatter, 1), (Chill, 2)], "MIND THE PIECES."),
    last(L, "BLOOD INK", (1, 3), &[3, 4], 7, &[(Bloodink, 1)], "WHEN THE INK RUNS OUT, THERE IS MORE."),
    last(L, "TWICE TOLD", (3, 3), &[4, 5], 6, &[(Twin, 1)], "ONCE FOR THEM. ONCE FOR WHOEVER IS BEHIND THEM."),

    skill(B, "CLAPPER", (2, 0), &[], 1, &[(Clapper, 1), (Toll, 2)], "LET IT GATHER. THEN HIT IT."),
    skill(B, "PERFECT PITCH", (1, 1), &[0], 1, &[(Chime, 1)], "THE SHIELD WAS CAST FROM SOMETHING."),
    skill(B, "REFRAIN", (3, 1), &[0], 1, &[(Echo, 1)], "AND AGAIN."),
    skill(B, "KNELLBORN", (0, 2), &[1], 1, &[(Knellborn, 1), (Toll, 1)], "WHAT ONE HEARS, ALL HEAR."),
    skill(B, "NINTH STROKE", (2, 2), &[1, 2], 1, &[(Ninth, 1)], "COUNT THEM. THEY ARE COUNTING."),
    skill(B, "FUNERAL PACE", (4, 2), &[2], 1, &[(Reaper, 1)], "WALK BEHIND THEM. NO HURRY."),
    last(B, "HELD BREATH", (1, 3), &[3, 4], 7, &[(Stillness, 1)], "THE SILENCE BEFORE IS HALF THE NOTE."),
    last(B, "TENOR BELL", (3, 3), &[4, 5], 6, &[(Tenor, 1)], "THE BIG ONE. RUNG ONCE A YEAR, IF THAT."),

    skill(K, "NOT ALONE", (2, 0), &[], 1, &[(Company, 1)], "IT DOES NOT SAY WHOSE ARMOUR IT IS."),
    skill(K, "ALL RISE", (1, 1), &[0], 1, &[(Shoulder, 1), (Uprising, 1)], "UP. COME ON. UP. NOT YOU LOT."),
    skill(K, "DUET", (3, 1), &[0], 1, &[(Duet, 1)], "YOU TAKE THE LOW PART."),
    skill(K, "PASS IT ROUND", (0, 2), &[1], 1, &[(Sharecup, 60)], "LEAVE SOME."),
    skill(K, "GOOD COMPANY", (2, 2), &[1, 2], 1, &[(Rally, 4)], "THAT ONE WAS FOR ALL OF US."),
    skill(K, "FOR THEM", (4, 2), &[2], 1, &[(Anger, 60)], "NOBODY TOUCHES THEM AGAIN."),
    last(K, "SOMEBODY PROMISED", (1, 3), &[3, 4], 7, &[(Unbroken, 1)], "THEY SAID THEY WOULD WAIT FOR YOU."),
    last(K, "CHORUS", (3, 3), &[4, 5], 6, &[(Chorus, 1)], "ALL OF YOU. LOUDER."),

    skill(R, "RUN RED", (2, 0), &[], 1, &[(Rampage, 1)], "DO NOT STOP NOW."),
    skill(R, "SPITE", (1, 1), &[0], 1, &[(Spite, 40)], "THAT WAS A MISTAKE. IT WAS THEIRS."),
    skill(R, "OPEN WIDE", (3, 1), &[0], 1, &[(Rupture, 1), (Bleed, 2)], "IT WAS ONLY A SCRATCH. TEN OF THEM."),
    skill(R, "CORNERED", (0, 2), &[1], 1, &[(Lastblood, 1)], "THE WALL IS BEHIND YOU. GOOD. LEAN ON IT."),
    skill(R, "LEFTOVERS", (2, 2), &[1, 2], 1, &[(Overkill, 1)], "THERE WAS SOME OVER."),
    skill(R, "THIRST", (4, 2), &[2], 1, &[(Thirst, 2), (Bleed, 1)], "IT IS WARM, AND THERE IS PLENTY."),
    last(R, "RED SUNDAY", (1, 3), &[3, 4], 7, &[(Wrath, 1)], "THE SHOP IS OPEN AFTER ALL."),
    last(R, "HANG THEM UP", (3, 3), &[4, 5], 6, &[(Encore, 1)], "WASTE NOT."),

    skill(W, "LOOK HERE", (2, 0), &[], 1, &[(Flash, 1)], "OUT. AND THEN ON, ALL AT ONCE."),
    skill(W, "HOT HEELS", (1, 1), &[0], 1, &[(Trail, 1)], "MIND WHERE YOU HAVE BEEN."),
    skill(W, "SHOWER OF SPARKS", (3, 1), &[0], 1, &[(Fireworks, 1)], "OOH, THEY WOULD HAVE SAID."),
    skill(W, "LUCKY PENNY", (0, 2), &[1], 1, &[(Magnet, 1), (Purse, 1), (Secrets, 1)], "FACE UP. IT WAS ALWAYS FACE UP."),
    skill(W, "BONFIRE", (2, 2), &[1, 2], 1, &[(Pyre, 1), (Burn, 2)], "ONE GOES UP. THEN THEY ALL WANT TO."),
    skill(W, "BLAZE", (4, 2), &[2], 1, &[(Blaze, 1)], "FILL IT TO THE TOP."),
    last(W, "NIGHT WATCH", (1, 3), &[3, 4], 7, &[(Lastlight, 1), (NightEye, 1), (Beacon, 20)], "TWELVE O'CLOCK, AND ALL IS NOT WELL."),
    last(W, "GRAND FINALE", (3, 3), &[4, 5], 6, &[(Finale, 1)], "AND FOR MY LAST."),
];

/// Where a branch's skills begin in [`SKILLS`].
pub fn first(branch: Branch) -> usize {
    branch as usize * PER_BRANCH
}

/// Whether `skill` could be learned with these ranks (as many as [`SKILLS`]).
pub fn open(ranks: &[u8], skill: usize) -> bool {
    let Some(facts) = SKILLS.get(skill) else { return false };
    let rank = |place: u8| ranks.get(first(facts.branch) + usize::from(place)).copied().unwrap_or(0);
    ranks.get(skill).copied().unwrap_or(0) < facts.ranks
        && (facts.needs.is_empty() || facts.needs.iter().any(|n| rank(*n) > 0))
        && facts.bars.is_none_or(|other| rank(other) == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skill_can_be_reached_and_the_last_two_shut_each_other() {
        for branch in Branch::ALL {
            let mut ranks = vec![0u8; SKILLS.len()];
            for _ in 0..200 {
                if let Some(i) = (first(branch)..first(branch) + PER_BRANCH).find(|i| open(&ranks, *i)) {
                    ranks[i] += 1;
                }
            }
            let taken = (0..PER_BRANCH).filter(|i| ranks[first(branch) + i] > 0).count();
            assert_eq!(taken, PER_BRANCH - 1, "{}", branch.name());
            for i in 0..PER_BRANCH {
                assert_eq!(SKILLS[first(branch) + i].branch, branch);
            }
        }
    }
}
