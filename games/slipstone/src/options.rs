//! Every setting there is, in one table: the settings screen, saving and loading all read it.

use crate::{endless, save::Settings};

pub enum Shape {
    /// Lowest, highest, step.
    Slide(f32, f32, f32),
    Switch,
    Pick(&'static [&'static str]),
}

pub struct Setting {
    /// Its name in the settings file.
    pub id: &'static str,
    pub tab: usize,
    pub title: &'static str,
    pub about: &'static str,
    pub shape: Shape,
    pub get: fn(&Settings) -> f32,
    pub set: fn(&mut Settings, f32),
}

/// Settings with a page of their own.
pub const ENDLESS: usize = 90;

pub const TABS: [&str; 7] = ["PLAY", "PICTURE", "SCREEN", "SOUND", "CAMERA", "CONTROLLER", "MOUSE AND KEYS"];

macro_rules! slide {
    ($tab:expr, $title:expr, $field:ident, $lo:expr, $hi:expr, $step:expr, $about:expr) => {
        Setting { id: stringify!($field), tab: $tab, title: $title, about: $about, shape: Shape::Slide($lo, $hi, $step), get: |s| s.$field, set: |s, v| s.$field = v }
    };
}
macro_rules! switch {
    ($tab:expr, $title:expr, $field:ident, $about:expr) => {
        Setting { id: stringify!($field), tab: $tab, title: $title, about: $about, shape: Shape::Switch, get: |s| s.$field as u8 as f32, set: |s, v| s.$field = v > 0.5 }
    };
}
macro_rules! pick {
    ($tab:expr, $title:expr, $field:ident, $names:expr, $about:expr) => {
        Setting { id: stringify!($field), tab: $tab, title: $title, about: $about, shape: Shape::Pick($names), get: |s| s.$field as f32, set: |s, v| s.$field = v as u8 }
    };
}

pub static SETTINGS: &[Setting] = &[
    // ---- Play
    pick!(0, "HANDLING", handling, &["STANDARD", "MARBLE POWERS", "MY OWN"], "STANDARD: THE SAME FOR EVERYONE, FOR FAIR TIMES AND EVERY MEDAL. MARBLE POWERS: UP TO GOLD. MY OWN: THE SLIDERS BELOW, NO MEDALS"),
    slide!(0, "MY OWN: WEIGHT", feel_weight, 0.5, 1.6, 0.05, "LIGHTER FLOATS AND JUMPS HIGHER, HEAVIER STAYS DOWN. NEEDS HANDLING ON MY OWN"),
    slide!(0, "MY OWN: STEERING", feel_push, 0.5, 2.0, 0.1, "HOW QUICKLY IT SPEEDS UP, TURNS AND BRAKES. NEEDS HANDLING ON MY OWN"),
    slide!(0, "MY OWN: STOPPING", feel_stop, 0.0, 5.0, 0.25, "HOW QUICKLY IT STOPS WHEN YOU LET GO. NEEDS HANDLING ON MY OWN"),
    slide!(0, "MY OWN: STEERING IN THE AIR", feel_air, 0.0, 3.0, 0.1, "HOW FAR YOU CAN BEND A JUMP. NEEDS HANDLING ON MY OWN"),
    slide!(0, "MY OWN: GRIP", feel_grip, 0.3, 2.0, 0.1, "LESS SLIDES, MORE HOLDS THE ROAD. NEEDS HANDLING ON MY OWN"),
    switch!(0, "RACE YOUR GHOST", ghost, "YOUR BEST RUN ROLLS ALONG BESIDE YOU"),
    switch!(0, "RACE THE HOUSE", house_ghost, "A GHOST OF THE RUN THAT SET THE PLATINUM TIME"),
    switch!(0, "SPLITS", show_splits, "AT EACH CHECKPOINT, HOW FAR AHEAD OR BEHIND YOUR BEST YOU ARE"),
    switch!(0, "TIPS WHILE PLAYING", show_tips, "SHOWS WHICH BUTTON DOES WHAT UNTIL YOU HAVE USED IT"),
    switch!(0, "FALLING STARTS OVER", hardcore, "A FALL PUTS YOU BACK AT THE START, CLOCK AND ALL. FOR SPEEDRUNS"),
    pick!(0, "BUTTON GUIDE IN THE EDITOR", edit_guide, &["OFF", "SHORT", "EVERYTHING"], "SHOWS WHAT EVERY BUTTON DOES WHILE YOU BUILD"),
    // ---- Endless runs
    pick!(ENDLESS, "STYLE", run_style, &endless::STYLES, "WHAT THE WAY IS MADE OF"),
    pick!(ENDLESS, "DIFFICULTY", run_grade, &endless::GRADES, "HOW NARROW, HOW FAR APART, AND HOW SOON IT GETS WORSE"),
    pick!(ENDLESS, "FALLS ALLOWED", run_falls, &endless::FALLS, "THE RUN IS OVER WITH THE LAST ONE"),
    pick!(ENDLESS, "CHASED BY", run_chase, &endless::CHASES, "SOMETHING COMES UP BEHIND YOU. DO NOT STOP"),
    pick!(ENDLESS, "WORLD", run_look, &endless::LOOKS, "THE LOOK OF IT; A NEW ONE AFTER EVERY GATE, OR ALWAYS THE SAME"),
    pick!(ENDLESS, "RULES", run_rules, &endless::RULES, "HOW THINGS FALL AND ROLL"),
    pick!(ENDLESS, "THE COURSE", run_seed, &endless::SEEDS, "TODAY'S COURSE IS THE SAME FOR EVERYONE IN THE WORLD UNTIL MIDNIGHT, UTC"),
    // ---- Picture
    switch!(1, "KEEP IT SMOOTH", auto_detail, "FEWER PIXELS WHILE THE COMPUTER CANNOT KEEP UP. EVERYTHING ELSE STAYS AS YOU SET IT"),
    pick!(1, "QUALITY", quality, &["LOWEST", "LOW", "MEDIUM", "HIGH"], "LOWEST IS FOR VERY OLD COMPUTERS: NO SHADOWS, GLOW OR LAMPS"),
    slide!(1, "SHARPNESS", sharpness, 0.4, 1.0, 0.1, "LOWER DRAWS THE 3D PICTURE SMALLER: THE BIGGEST HELP FOR A WEAK GRAPHICS CHIP. TEXT STAYS SHARP"),
    slide!(1, "MARBLE OUTLINE", outline, 0.0, 1.0, 0.1, "A LINE ROUND THE MARBLE SO IT STANDS OUT. ZERO TURNS IT OFF"),
    switch!(1, "MARBLE LIGHT", marble_light, "THE MARBLE LIGHTS THE TRACK AROUND IT"),
    switch!(1, "LANDING RING", landing_ring, "IN THE AIR, A RING SHOWS WHERE YOU WILL COME DOWN"),
    switch!(1, "TRAILS", show_trails, "STREAKS BEHIND THE MARBLES"),
    slide!(1, "BRIGHTNESS", brightness, 0.5, 1.6, 0.1, "FOR DARK ROOMS AND BRIGHT ONES"),
    slide!(1, "GLOW", bloom, 0.0, 2.0, 0.1, "HOW MUCH BRIGHT THINGS SHINE"),
    slide!(1, "COLOR", color, 0.0, 1.6, 0.1, "FROM GREY TO VIVID"),
    slide!(1, "SPARKS", particles, 0.0, 1.0, 0.25, "SPARKS, DUST AND CONFETTI. FEWER IS FASTER"),
    switch!(1, "WEATHER", weather, "PETALS, RAIN, SNOW AND EMBERS IN THE AIR"),
    switch!(1, "SHADOWS", shadows, "TURN OFF ON SLOW COMPUTERS"),
    // ---- Screen
    switch!(2, "FULLSCREEN", fullscreen, "FILL THE WHOLE SCREEN"),
    switch!(2, "WAIT FOR SCREEN", vsync, "NO TEARING. OFF: A LITTLE QUICKER TO ANSWER"),
    slide!(2, "SIZE OF NUMBERS", hud_size, 0.6, 1.6, 0.1, "CLOCK, SPEED AND GEMS WHILE RACING"),
    switch!(2, "SHOW SPEED", show_speed, "THE SPEEDOMETER"),
    pick!(2, "SPEED IN", units, &["KM/H", "MPH", "M/S"], "WHAT THE SPEEDOMETER COUNTS"),
    switch!(2, "SHOW MEDAL TIMES", show_medals, "THE NEXT MEDAL STILL WITHIN REACH, UNDER THE CLOCK"),
    switch!(2, "SHOW FRAME RATE", show_fps, "FRAMES PER SECOND, IN THE CORNER"),
    switch!(2, "NAMES OVER MARBLES", show_names, "WHO IS WHO WHEN YOU RACE ONLINE"),
    switch!(2, "WHO IS AHEAD", show_board, "THE ORDER OF AN ONLINE RACE, WITH HOW FAR BEHIND EACH ONE IS"),
    switch!(2, "CHAT WHILE RACING", show_talk, "WHAT THE OTHERS IN THE ROOM SAY, FOR A FEW SECONDS"),
    // ---- Sound
    slide!(3, "VOLUME", volume, 0.0, 1.0, 0.1, "OVER EVERYTHING, AND THE SAME IN EVERY GAME"),
    slide!(3, "SOUND EFFECTS", sound, 0.0, 1.0, 0.1, "BUMPS, GEMS, SPRINGS AND THE REST"),
    slide!(3, "MUSIC", music, 0.0, 1.0, 0.1, "IT DRIVES HARDER THE FASTER YOU GO"),
    pick!(3, "SONG", song, &crate::music::NAMES, "EVERY WORLD HAS SONGS OF ITS OWN. OR PICK ONE TO HEAR ALWAYS, OR LET THEM COME IN ANY ORDER"),
    switch!(3, "NAME OF THE SONG", show_song, "SHOWN FOR A MOMENT WHEN A NEW ONE STARTS"),
    slide!(3, "ROLLING AND WIND", rolling, 0.0, 1.0, 0.1, "HEARING YOUR SPEED HELPS"),
    switch!(3, "QUIET WHEN AWAY", quiet_away, "SILENT WHILE ANOTHER WINDOW IS IN FRONT"),
    // ---- Camera
    slide!(4, "FOLLOWS BY ITSELF", camera_assist, 0.0, 1.0, 0.1, "HOW HARD THE CAMERA SWINGS IN BEHIND YOU. ZERO: YOU TURN IT, ALWAYS"),
    slide!(4, "WAITS BEFORE FOLLOWING", follow_after, 0.2, 5.0, 0.2, "AFTER YOU TURN THE CAMERA, HOW LONG IT STAYS WHERE YOU PUT IT"),
    switch!(4, "GOES BACK TO LEVEL", levels_out, "HEIGHT RETURNS TO NORMAL AFTER A WHILE. OFF: IT STAYS AS HIGH OR LOW AS YOU LEFT IT"),
    slide!(4, "DISTANCE", camera_distance, 0.6, 1.8, 0.1, "HOW FAR BEHIND THE MARBLE"),
    slide!(4, "HEIGHT", camera_height, 0.4, 1.8, 0.1, "LOW AND FAST, OR HIGH AND CLEAR"),
    slide!(4, "FIELD OF VIEW", fov, 50.0, 110.0, 5.0, "WIDER FEELS FASTER"),
    pick!(4, "CAMERA BUTTONS", swing, &["TURN WHILE HELD", "AN EIGHTH EACH", "A QUARTER EACH"], "THE SHOULDER BUTTONS (Z AND X ON A KEYBOARD) TURN THE CAMERA LEFT AND RIGHT"),
    slide!(4, "CAMERA BUTTON SPEED", swing_speed, 0.3, 2.5, 0.1, "HOW FAST THOSE BUTTONS TURN IT"),
    slide!(4, "JUICE", juice, 0.0, 1.5, 0.25, "THE VIEW LEANS, KICKS AND FLASHES, AIR RUSHES PAST, AND GREAT HITS HOLD THEIR BREATH. ZERO KEEPS IT ALL STILL"),
    slide!(4, "SCREEN SHAKE", shake, 0.0, 1.0, 0.1, "ZERO TURNS IT OFF"),
    // ---- Controller
    slide!(5, "CAMERA LEFT AND RIGHT SPEED", look_x, 0.1, 3.0, 0.1, "HOW FAST THE CAMERA STICK TURNS YOU SIDEWAYS"),
    slide!(5, "CAMERA UP AND DOWN SPEED", look_y, 0.0, 3.0, 0.1, "ZERO LOCKS THE HEIGHT, SO THE STICK ONLY TURNS"),
    switch!(5, "SWAP LEFT AND RIGHT", swap_x, "OFF: PUSH RIGHT, LOOK RIGHT. ON: PUSH RIGHT, LOOK LEFT"),
    switch!(5, "SWAP UP AND DOWN", swap_y, "OFF: PUSH UP, LOOK UP. ON: PUSH UP, LOOK DOWN"),
    slide!(5, "SOFT CAMERA", look_smooth, 0.0, 1.0, 0.1, "HIGHER: STARTS AND STOPS GENTLY. ZERO: AT ONCE"),
    slide!(5, "CAMERA STICK GENTLE MIDDLE", look_curve, 0.0, 1.0, 0.1, "HIGHER: SMALL PUSHES TURN SLOWLY, FULL PUSHES STILL TURN FAST"),
    slide!(5, "CAMERA STICK DEAD ZONE", look_deadzone, 0.0, 0.4, 0.02, "RAISE IT IF THE CAMERA DRIFTS BY ITSELF"),
    switch!(5, "SWAP THE STICKS", swap_sticks, "ROLL WITH THE RIGHT ONE, LOOK WITH THE LEFT ONE"),
    Setting { id: "curve", tab: 5, title: "ROLLING STICK GENTLE MIDDLE", about: "HIGHER: FINER CONTROL FOR SMALL PUSHES", shape: Shape::Slide(0.0, 1.0, 0.1), get: |s| s.tuning.curve, set: |s, v| s.tuning.curve = v },
    Setting { id: "deadzone", tab: 5, title: "ROLLING STICK DEAD ZONE", about: "RAISE IT IF THE MARBLE ROLLS WITH NOBODY TOUCHING THE STICK", shape: Shape::Slide(0.0, 0.4, 0.02), get: |s| s.tuning.deadzone, set: |s, v| s.tuning.deadzone = v },
    slide!(5, "RUMBLE", rumble, 0.0, 1.0, 0.1, "THE CONTROLLER SHAKES WITH HITS"),
    // ---- Mouse and keys
    slide!(6, "MOUSE SPEED", camera_speed, 0.2, 3.0, 0.1, "HOW FAR THE CAMERA TURNS FOR A MOVE OF THE MOUSE"),
    switch!(6, "SWAP LEFT AND RIGHT", mouse_swap_x, "ON: MOVE RIGHT, LOOK LEFT"),
    switch!(6, "SWAP UP AND DOWN", mouse_swap_y, "ON: PUSH AWAY, LOOK DOWN"),
    pick!(6, "EDITOR MOUSE", edit_mouse, &["LIKE GODOT", "LIKE UNITY"], "THE MIDDLE BUTTON. GODOT: TURNS THE VIEW, SLIDES IT WITH SHIFT. UNITY: SLIDES IT. HOLDING THE RIGHT ONE FLIES IN BOTH"),
];

impl Setting {
    pub fn shown(&self, s: &Settings) -> String {
        let v = (self.get)(s);
        match self.shape {
            Shape::Switch => if v > 0.5 { "ON" } else { "OFF" }.into(),
            Shape::Pick(names) => names[(v as usize).min(names.len() - 1)].into(),
            Shape::Slide(..) if self.id == "follow_after" => format!("{v:.1} SEC"),
            Shape::Slide(_, hi, _) if hi > 10.0 => format!("{v:.0}"),
            Shape::Slide(..) => format!("{:.0}%", v * 100.0),
        }
    }

    /// 0..1 along its range, for a bar.
    pub fn along(&self, s: &Settings) -> Option<f32> {
        match self.shape {
            Shape::Slide(lo, hi, _) => Some(((self.get)(s) - lo) / (hi - lo)),
            _ => None,
        }
    }

    /// A slider put somewhere along its way.
    pub fn slide_to(&self, s: &mut Settings, k: f32) {
        if let Shape::Slide(lo, hi, step) = self.shape {
            (self.set)(s, (k.clamp(0.0, 1.0) * (hi - lo) / step).round().mul_add(step, lo).clamp(lo, hi));
        }
    }

    /// One step up or down; switches and picks go round.
    pub fn step(&self, s: &mut Settings, by: i32) {
        let v = (self.get)(s);
        let v = match self.shape {
            Shape::Switch => 1.0 - v,
            Shape::Pick(names) => (v as i32 + by).rem_euclid(names.len() as i32) as f32,
            Shape::Slide(lo, hi, step) => (((v - lo) / step).round() + by as f32).mul_add(step, lo).clamp(lo, hi),
        };
        (self.set)(s, v);
    }

    pub fn load(&self, s: &mut Settings, text: &str) {
        let v = match text {
            "true" => 1.0,
            "false" => 0.0,
            _ => match text.parse::<f32>() {
                Ok(v) if v.is_finite() => v,
                _ => return,
            },
        };
        let (lo, hi) = match self.shape {
            Shape::Switch => (0.0, 1.0),
            Shape::Pick(names) => (0.0, names.len() as f32 - 1.0),
            Shape::Slide(lo, hi, _) => (lo, hi),
        };
        (self.set)(s, v.clamp(lo, hi));
    }

    /// Back to how it came.
    pub fn reset(&self, s: &mut Settings) {
        (self.set)(s, (self.get)(&Settings::default()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_moves_saves_and_comes_back() {
        let fresh = Settings::default();
        for (i, o) in SETTINGS.iter().enumerate() {
            assert!(SETTINGS[..i].iter().all(|p| p.id != o.id), "{} twice", o.id);
            let mut s = Settings::default();
            o.step(&mut s, -1);
            o.step(&mut s, -1);
            // (Two flips cancel out, and what starts lowest can only go up.)
            if (o.get)(&s) == (o.get)(&fresh) {
                o.step(&mut s, 1);
            }
            assert_ne!((o.get)(&s), (o.get)(&fresh), "{} does nothing", o.id);
            let mut back = Settings::default();
            o.load(&mut back, &(o.get)(&s).to_string());
            assert!(((o.get)(&back) - (o.get)(&s)).abs() < 1e-4, "{}", o.id);
            o.reset(&mut back);
            assert_eq!((o.get)(&back), (o.get)(&fresh));
        }
    }
}
