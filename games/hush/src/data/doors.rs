//! The doors at the foot of a stair ([`crate::sim::doors`]): each says what is behind it and
//! what it pays. Harder is always a choice, and always worth something.

/// What is odd about the place behind a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Odd {
    /// Every light goes out.
    Dark,
    /// They are worth twice as much, and twice as angry.
    Red,
    /// A bell calls more of them until it is stopped.
    Bell,
}

/// What has to be so, besides those behind it being dead, for a door to pay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum If {
    Always,
    /// Nobody has gone down.
    NobodyFalls,
    /// It took no longer than there was.
    InTime,
    /// The streak got to so many.
    Streak(u32),
}

pub struct Door {
    pub name: &'static str,
    pub about: &'static str,
    /// How many of them there are, the life they have and the harm they do, as shares of the usual.
    pub many: f32,
    pub life: f32,
    pub harm: f32,
    /// So many more of the old ones.
    pub greats: usize,
    pub odd: Option<Odd>,
    pub pays_if: If,
    /// Gold, as a share of what the plain door pays.
    pub gold: f32,
    /// Something to wear or wield for each, found with so much luck; and tonics.
    pub find: Option<u32>,
    pub tonics: u8,
    /// Only where there is more than one of you.
    pub friends: bool,
}

const PLAIN: Door = Door { name: "THE PLAIN DOOR", about: "NOTHING BEHIND IT BUT WHAT IS ALWAYS THERE.", many: 1.0, life: 1.0, harm: 1.0, greats: 0, odd: None, pays_if: If::Always, gold: 1.0, find: None, tonics: 0, friends: false };

/// All the doors there are. The first is always one of the three.
pub static DOORS: [Door; 11] = [
    PLAIN,
    Door { name: "THE CROWDED DOOR", about: "YOU CAN HEAR THEM. HALF AS MANY AGAIN.", many: 1.5, gold: 2.0, ..PLAIN },
    Door { name: "THE OLD DOOR", about: "TWO OF THE OLD ONES HAVE BEEN WAITING BEHIND IT.", greats: 2, find: Some(5), gold: 1.2, ..PLAIN },
    Door { name: "THE DARK DOOR", about: "NO LIGHT WILL STAY LIT IN THERE.", odd: Some(Odd::Dark), gold: 1.8, find: Some(3), ..PLAIN },
    Door { name: "THE RED DOOR", about: "THE HOUR IN THERE IS RED. THEY ARE QUICK AND ANGRY, AND CARRY TWICE THE GOLD.", odd: Some(Odd::Red), gold: 1.8, ..PLAIN },
    Door { name: "THE LOUD DOOR", about: "SOMETHING RINGS FOR MORE OF THEM, UNTIL SOMEBODY STOPS IT.", odd: Some(Odd::Bell), gold: 1.6, find: Some(4), ..PLAIN },
    Door { name: "THE THIN DOOR", about: "EVERYTHING BEHIND IT BREAKS EASILY. SO DO YOU.", life: 0.6, harm: 1.7, gold: 1.8, tonics: 1, ..PLAIN },
    Door { name: "THE HEAVY DOOR", about: "FEW OF THEM, AND EACH IS WORTH THREE.", many: 0.5, life: 2.2, harm: 1.3, greats: 1, gold: 1.6, find: Some(4), ..PLAIN },
    Door { name: "THE CLOSING DOOR", about: "IT IS SWINGING SHUT. BE DONE BEFORE IT IS.", pays_if: If::InTime, gold: 2.6, tonics: 1, ..PLAIN },
    Door { name: "THE PROUD DOOR", about: "IT PAYS THOSE WHO STAY ON THEIR FEET, AND NOBODY ELSE.", harm: 1.15, pays_if: If::NobodyFalls, gold: 2.6, find: Some(3), friends: true, ..PLAIN },
    Door { name: "THE HUNGRY DOOR", about: "IT WANTS TO SEE THEM FALL ONE AFTER ANOTHER, WITH NO REST BETWEEN.", many: 1.3, pays_if: If::Streak(12), gold: 2.4, find: Some(4), ..PLAIN },
];

/// How many are held open at once.
pub const HELD_OPEN: usize = 3;

/// That door, or the plain one.
pub fn door(n: u8) -> &'static Door {
    DOORS.get(usize::from(n)).unwrap_or(&DOORS[0])
}

impl Door {
    /// What it asks for, if it asks for anything.
    pub fn asks(&self) -> Option<String> {
        match self.pays_if {
            If::Always => None,
            If::NobodyFalls => Some("ONLY IF NOBODY GOES DOWN".into()),
            If::InTime => Some("ONLY IF YOU ARE DONE IN TIME".into()),
            If::Streak(n) => Some(format!("ONLY IF YOUR STREAK GETS TO {n}")),
        }
    }

    /// How much it pays, in a few signs.
    pub fn worth(&self) -> &'static str {
        match self.gold + if self.find.is_some() { 0.6 } else { 0.0 } {
            w if w < 1.5 => "PAYS A LITTLE",
            w if w < 2.3 => "PAYS WELL",
            _ => "PAYS A LOT",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harder_doors_pay_more_than_the_plain_one() {
        for d in &DOORS[1..] {
            let harder = d.many > 1.0 || d.harm > 1.0 || d.greats > 0 || d.odd.is_some() || d.pays_if != If::Always;
            assert!(harder && d.gold > DOORS[0].gold, "{}", d.name);
        }
        assert!(DOORS.iter().filter(|d| !d.friends).count() > HELD_OPEN);
    }
}
