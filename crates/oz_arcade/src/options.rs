//! Every setting there is, in one table: the settings screen, saving and loading all read it.

use crate::{game::game, save::Settings};

#[derive(Clone, Copy)]
pub enum Shape {
    /// Lowest, highest, step.
    Slide(f32, f32, f32),
    Switch,
    Pick(&'static [&'static str]),
}

pub struct Opt {
    /// Its name in the settings file and in the code.
    pub id: &'static str,
    pub tab: usize,
    pub title: &'static str,
    pub about: &'static str,
    pub shape: Shape,
    pub usual: f32,
}

pub const TABS: [&str; 7] = ["PLAY", "PICTURE", "SCREEN", "SOUND", "VIEW", "CONTROLLER", "MOUSE"];

pub const fn slide(id: &'static str, tab: usize, title: &'static str, range: (f32, f32, f32), usual: f32, about: &'static str) -> Opt {
    Opt { id, tab, title, about, shape: Shape::Slide(range.0, range.1, range.2), usual }
}
pub const fn switch(id: &'static str, tab: usize, title: &'static str, usual: bool, about: &'static str) -> Opt {
    Opt { id, tab, title, about, shape: Shape::Switch, usual: usual as u8 as f32 }
}

static SHARED: [Opt; 38] = [
    Opt { id: "quality", tab: 1, title: "QUALITY", about: "LOWEST: NO SHADOWS OR GLOW, FOR OLD COMPUTERS", shape: Shape::Pick(&["LOWEST", "LOW", "MEDIUM", "HIGH"]), usual: 3.0 },
    slide("sharpness", 1, "SHARPNESS", (0.4, 1.0, 0.1), 1.0, "LOWER DRAWS THE 3D PICTURE SMALLER: THE BIGGEST HELP FOR A WEAK GRAPHICS CHIP. TEXT STAYS SHARP"),
    switch("smooth", 1, "KEEP IT SMOOTH", true, "FEWER PIXELS WHILE THE COMPUTER CANNOT KEEP UP. EVERYTHING ELSE STAYS AS YOU SET IT"),
    switch("shadows", 1, "SHADOWS", true, "TURN OFF ON SLOW COMPUTERS"),
    slide("bloom", 1, "GLOW", (0.0, 2.0, 0.1), 1.0, "HOW MUCH BRIGHT THINGS SHINE"),
    slide("particles", 1, "SPARKS", (0.0, 1.0, 0.25), 1.0, "SPARKS, SMOKE AND DUST. FEWER IS FASTER"),
    slide("brightness", 1, "BRIGHTNESS", (0.5, 2.0, 0.1), 1.0, "FOR DARK ROOMS AND BRIGHT ONES"),
    slide("color", 1, "COLOR", (0.0, 1.6, 0.1), 1.0, "FROM GREY TO VIVID"),
    switch("fullscreen", 2, "FULLSCREEN", false, "FILL THE WHOLE SCREEN"),
    switch("vsync", 2, "WAIT FOR SCREEN", true, "NO TEARING. OFF: A LITTLE QUICKER TO ANSWER"),
    slide("hud_size", 2, "SIZE OF NUMBERS", (0.7, 1.6, 0.1), 1.0, "EVERYTHING SHOWN OVER THE PICTURE WHILE PLAYING"),
    slide("hud_clear", 2, "NUMBERS SHOW", (0.2, 1.0, 0.1), 1.0, "LOWER: MORE SEE-THROUGH"),
    switch("show_names", 2, "NAMES OVER FRIENDS", true, "WHO IS WHO WHEN PLAYING TOGETHER"),
    switch("show_talk", 2, "CHAT WHILE PLAYING", true, "WHAT THE OTHERS SAY, FOR A FEW SECONDS"),
    switch("show_tips", 2, "TIPS WHILE PLAYING", true, "WHICH BUTTON DOES WHAT, WHEN IT MATTERS"),
    switch("show_fps", 2, "FRAME RATE AND PING", false, "IN THE CORNER"),
    switch("pause_away", 2, "PAUSE WHEN AWAY", true, "ALONE, THE GAME WAITS WHILE ANOTHER WINDOW IS IN FRONT"),
    slide("volume", 3, "VOLUME", (0.0, 1.0, 0.1), 0.8, "OVER EVERYTHING, AND THE SAME IN EVERY GAME"),
    slide("sound", 3, "SOUND EFFECTS", (0.0, 1.0, 0.05), 0.8, "EVERYTHING THAT HAPPENS"),
    slide("music", 3, "MUSIC", (0.0, 1.0, 0.05), 0.6, "THE DRUMS COME IN WHEN IT GETS HOT"),
    slide("ambience", 3, "SURROUNDINGS", (0.0, 1.0, 0.05), 0.7, "WIND, ENGINES AND THE ROOM ITSELF"),
    switch("show_song", 3, "NAME OF THE SONG", true, "SHOWN FOR A MOMENT WHEN A NEW ONE STARTS"),
    switch("quiet_away", 3, "QUIET WHEN AWAY", true, "SILENT WHILE ANOTHER WINDOW IS IN FRONT"),
    slide("fov", 4, "FIELD OF VIEW", (60.0, 110.0, 5.0), 85.0, "WIDER FEELS FASTER AND SHOWS MORE AT THE SIDES"),
    slide("motion", 4, "MOVEMENT OF THE VIEW", (0.0, 1.0, 0.1), 0.8, "LEANING, BOBBING AND WIDENING. ZERO KEEPS IT STILL: BETTER IF YOU GET DIZZY"),
    slide("shake", 4, "SCREEN SHAKE", (0.0, 1.0, 0.1), 0.7, "ZERO TURNS IT OFF"),
    slide("flash", 4, "FLASHES", (0.0, 1.0, 0.1), 0.8, "HOW BRIGHT THE SCREEN FLASHES. ZERO: NEVER"),
    slide("look_x", 5, "LOOK LEFT AND RIGHT SPEED", (0.2, 3.0, 0.1), 1.0, "HOW FAST THE STICK TURNS YOU"),
    slide("look_y", 5, "LOOK UP AND DOWN SPEED", (0.2, 3.0, 0.1), 0.8, "HOW FAST THE STICK TILTS YOU"),
    switch("look_flip", 5, "SWAP UP AND DOWN", false, "OFF: PUSH UP, LOOK UP. ON: PUSH UP, LOOK DOWN"),
    slide("look_curve", 5, "GENTLE MIDDLE", (0.0, 1.0, 0.1), 0.5, "HIGHER: SMALL PUSHES TURN SLOWLY, FULL PUSHES STILL TURN FAST"),
    slide("look_deadzone", 5, "LOOK STICK DEAD ZONE", (0.0, 0.4, 0.02), 0.12, "RAISE IT IF THE VIEW DRIFTS BY ITSELF"),
    slide("move_deadzone", 5, "MOVE STICK DEAD ZONE", (0.0, 0.4, 0.02), 0.14, "RAISE IT IF YOU MOVE WITH NOBODY TOUCHING THE STICK"),
    switch("swap_sticks", 5, "SWAP THE STICKS", false, "MOVE WITH THE RIGHT ONE, LOOK WITH THE LEFT ONE"),
    slide("rumble", 5, "RUMBLE", (0.0, 1.0, 0.1), 0.8, "THE CONTROLLER SHAKES WITH HITS"),
    slide("aim_help", 5, "AIM HELP", (0.0, 1.0, 0.1), 0.6, "HOW MUCH AIM BENDS TO WHAT YOU MEAN, WITH A CONTROLLER"),
    slide("mouse_speed", 6, "MOUSE SPEED", (0.1, 3.0, 0.05), 1.0, "HOW FAR THE VIEW TURNS FOR A MOVE OF THE MOUSE"),
    switch("mouse_flip", 6, "SWAP UP AND DOWN", false, "ON: PUSH AWAY, LOOK DOWN"),
];

pub fn all() -> impl Iterator<Item = &'static Opt> {
    game().options.iter().chain(&SHARED)
}

pub fn find(id: &str) -> Option<&'static Opt> {
    all().find(|o| o.id == id)
}

impl Opt {
    pub fn shown(&self, s: &Settings) -> String {
        let v = s.get(self.id);
        match self.shape {
            Shape::Switch => if v > 0.5 { "ON" } else { "OFF" }.into(),
            Shape::Pick(names) => names[(v as usize).min(names.len() - 1)].into(),
            Shape::Slide(_, hi, _) if hi > 10.0 => format!("{v:.0}"),
            Shape::Slide(..) => format!("{:.0}%", v * 100.0),
        }
    }

    /// 0..1 along its range, for a bar.
    pub fn along(&self, s: &Settings) -> Option<f32> {
        match self.shape {
            Shape::Slide(lo, hi, _) => Some((s.get(self.id) - lo) / (hi - lo)),
            _ => None,
        }
    }

    pub fn slide_to(&self, s: &mut Settings, k: f32) {
        if let Shape::Slide(lo, hi, step) = self.shape {
            s.set(self.id, (k.clamp(0.0, 1.0) * (hi - lo) / step).round().mul_add(step, lo).clamp(lo, hi));
        }
    }

    /// One step up or down; switches and picks go round.
    pub fn step(&self, s: &mut Settings, by: i32) {
        let v = s.get(self.id);
        s.set(
            self.id,
            match self.shape {
                Shape::Switch => 1.0 - v,
                Shape::Pick(names) => (v as i32 + by).rem_euclid(names.len() as i32) as f32,
                Shape::Slide(lo, hi, step) => (((v - lo) / step).round() + by as f32).mul_add(step, lo).clamp(lo, hi),
            },
        );
    }

    pub fn fit(&self, v: f32) -> f32 {
        let (lo, hi) = match self.shape {
            Shape::Switch => (0.0, 1.0),
            Shape::Pick(names) => (0.0, names.len() as f32 - 1.0),
            Shape::Slide(lo, hi, _) => (lo, hi),
        };
        if v.is_finite() { v.clamp(lo, hi) } else { self.usual }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_moves_saves_and_comes_back() {
        let mut seen = std::collections::HashSet::new();
        for o in all() {
            assert!(seen.insert(o.id), "{} twice", o.id);
            assert!(o.tab < TABS.len() && o.fit(o.usual) == o.usual, "{}", o.id);
            let mut s = Settings::fresh();
            o.step(&mut s, -1);
            if s.get(o.id) == o.usual {
                o.step(&mut s, 1);
            }
            assert_ne!(s.get(o.id), o.usual, "{} does nothing", o.id);
            let back = Settings::read(&s.write());
            assert!((back.get(o.id) - s.get(o.id)).abs() < 1e-4, "{}", o.id);
        }
    }
}
