//! Words, numbers and bars over the picture. Ask for them every frame; what stays the same
//! costs nothing. Laid out for 1280 by 720, and grows with the window.

use crate::{face::Faces, save::Settings, shell::Shell, sky::color, ui::Overlay};
use bevy::prelude::*;

/// Where a thing hangs; its offset goes right and down from there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum At {
    TopLeft,
    Top,
    TopRight,
    Left,
    Middle,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
    /// A share of the screen, 0..1 each way.
    Share(Vec2),
}

impl At {
    fn share(self) -> Vec2 {
        match self {
            At::TopLeft => Vec2::ZERO,
            At::Top => Vec2::new(0.5, 0.0),
            At::TopRight => Vec2::new(1.0, 0.0),
            At::Left => Vec2::new(0.0, 0.5),
            At::Middle => Vec2::splat(0.5),
            At::Right => Vec2::new(1.0, 0.5),
            At::BottomLeft => Vec2::new(0.0, 1.0),
            At::Bottom => Vec2::new(0.5, 1.0),
            At::BottomRight => Vec2::ONE,
            At::Share(v) => v,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
struct Word {
    at: Vec2,
    /// 0 grows right, 0.5 both ways, 1 left.
    lean: f32,
    text: String,
    size: f32,
    color: [f32; 4],
    loud: bool,
}

#[derive(Clone, PartialEq, Debug)]
struct Plate {
    at: Vec2,
    size: Vec2,
    color: [f32; 4],
    round: f32,
    turn: f32,
    ring: f32,
    image: Option<Handle<Image>>,
}

#[derive(Resource, Default)]
pub struct Hud {
    words: Vec<Word>,
    plates: Vec<Plate>,
    /// Size of the area in the units everything is given in.
    pub area: Vec2,
    grow: f32,
    clear: f32,
    /// What is drawn this frame belongs to the page that is open.
    over: bool,
    /// Fades by itself.
    flash: (Vec3, f32),
    toasts: Vec<(String, Vec3, f32)>,
}

impl Hud {
    fn place(&self, at: At, off: Vec2) -> Vec2 {
        at.share() * self.area + off * if matches!(at, At::Share(_)) { 1.0 } else { self.grow }
    }

    /// What follows this frame belongs to the page that is open: it is shown with it, and is not
    /// made larger or fainter by the settings for the numbers.
    pub fn on_page(&mut self) {
        (self.over, self.grow, self.clear) = (true, 1.0, 1.0);
    }

    pub fn word(&mut self, at: At, off: Vec2, size: f32, ink: Vec3, text: impl Into<String>) {
        self.write(at, off, size, ink, 1.0, text, false);
    }
    pub fn loud(&mut self, at: At, off: Vec2, size: f32, ink: Vec3, text: impl Into<String>) {
        self.write(at, off, size, ink, 1.0, text, true);
    }
    pub fn write(&mut self, at: At, off: Vec2, size: f32, ink: Vec3, alpha: f32, text: impl Into<String>, loud: bool) {
        let lean = match at {
            At::Share(_) => 0.5,
            _ => at.share().x,
        };
        self.words.push(Word { at: self.place(at, off), lean, text: text.into(), size: (size * self.grow).round(), color: [ink.x, ink.y, ink.z, (alpha * self.clear * 20.0).round() / 20.0], loud });
    }
    /// A filled shape by its top left corner.
    pub fn plate(&mut self, at: At, off: Vec2, size: Vec2, ink: Vec3, alpha: f32, round: f32) {
        self.plates.push(Plate { at: self.place(at, off), size: size * self.grow, color: [ink.x, ink.y, ink.z, alpha * self.clear], round: round * self.grow, turn: 0.0, ring: 0.0, image: None });
    }
    /// A circle by its middle: filled, or a ring this thick.
    pub fn disc(&mut self, at: At, off: Vec2, radius: f32, ink: Vec3, alpha: f32, ring: f32) {
        let r = radius * self.grow;
        self.plates.push(Plate { at: self.place(at, off) - r, size: Vec2::splat(r * 2.0), color: [ink.x, ink.y, ink.z, alpha * self.clear], round: r, turn: 0.0, ring: ring * self.grow, image: None });
    }
    /// A square standing on its corner, by its middle.
    pub fn diamond(&mut self, at: At, off: Vec2, radius: f32, ink: Vec3, alpha: f32) {
        self.tick(at, off, Vec2::splat(radius * 1.4), ink, alpha, std::f32::consts::FRAC_PI_4);
    }
    /// A bar by its middle, turned.
    pub fn tick(&mut self, at: At, off: Vec2, size: Vec2, ink: Vec3, alpha: f32, turn: f32) {
        let s = size * self.grow;
        self.plates.push(Plate { at: self.place(at, off) - s * 0.5, size: s, color: [ink.x, ink.y, ink.z, alpha * self.clear], round: 1.0, turn, ring: 0.0, image: None });
    }
    pub fn bar(&mut self, at: At, off: Vec2, size: Vec2, k: f32, ink: Vec3) {
        self.plate(at, off - 2.0, size + 4.0, Vec3::splat(0.01), 0.6, 5.0);
        let k = if k.is_finite() { k.clamp(0.0, 1.0) } else { 0.0 };
        self.plate(at, off, Vec2::new(size.x * k, size.y), ink, 0.95, 3.0);
    }
    /// A picture by its top left corner, its colors times `ink`.
    pub fn picture(&mut self, at: At, off: Vec2, size: Vec2, image: &Handle<Image>, ink: Vec3, alpha: f32) {
        self.plates.push(Plate { at: self.place(at, off), size: size * self.grow, color: [ink.x, ink.y, ink.z, alpha], round: 0.0, turn: 0.0, ring: 0.0, image: Some(image.clone()) });
    }
    /// An outline by its top left corner, this thick.
    pub fn frame(&mut self, at: At, off: Vec2, size: Vec2, ink: Vec3, alpha: f32, round: f32, thick: f32) {
        self.plates.push(Plate { at: self.place(at, off), size: size * self.grow, color: [ink.x, ink.y, ink.z, alpha * self.clear], round: round * self.grow, turn: 0.0, ring: thick * self.grow, image: None });
    }
    /// Where on the screen (in the units of [`Hud::area`]) a thing hung there begins, for the mouse.
    pub fn spot(&self, at: At, off: Vec2) -> Vec2 {
        self.place(at, off)
    }
    /// How much larger than written everything is drawn: the player's setting.
    pub fn grown(&self) -> f32 {
        self.grow
    }
    /// The whole screen lights up for a moment.
    pub fn flash(&mut self, ink: Vec3, strength: f32) {
        if strength > self.flash.1 {
            self.flash = (ink, strength);
        }
    }
    /// A line that stays a few seconds in the middle of the screen.
    pub fn toast(&mut self, text: impl Into<String>, ink: Vec3) {
        let text = text.into();
        self.toasts.retain(|t| t.0 != text);
        self.toasts.push((text, ink, 2.6));
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }
    pub fn hush(&mut self) {
        self.toasts.clear();
        self.flash.1 = 0.0;
    }
    /// Where a point of the world is on the screen, 0..1; none if it is behind.
    pub fn find(&self, eye: &Transform, fov: f32, p: Vec3) -> Option<Vec2> {
        let v = eye.compute_affine().inverse().transform_point3(p);
        if v.z > -0.05 {
            return None;
        }
        let t = (fov * 0.5).tan();
        let ratio = self.area.x / self.area.y.max(1.0);
        Some(Vec2::new(0.5 + v.x / -v.z / t / ratio * 0.5, 0.5 - v.y / -v.z / t * 0.5))
    }
    /// The same for something to walk to: where it is on the screen and true, or where at the rim
    /// one has to turn to and false.
    pub fn toward(&self, eye: &Transform, fov: f32, p: Vec3) -> (Vec2, bool) {
        // (Not in the corners and edges, where other things are written.)
        const RIM: Vec2 = Vec2::new(0.40, 0.32);
        const MIDDLE: Vec2 = Vec2::new(0.5, 0.48);
        if let Some(q) = self.find(eye, fov, p).filter(|q| ((*q - MIDDLE).abs() / RIM).max_element() < 1.0) {
            return (q, true);
        }
        let v = eye.compute_affine().inverse().transform_point3(p);
        // (What is behind is to the left or right, never straight above.)
        let way = if v.z > 0.0 { Vec2::new(if v.x < 0.0 { -1.0 } else { 1.0 }, 0.35) } else { Vec2::new(v.x, -v.y).normalize_or(Vec2::X) };
        (MIDDLE + way / (way.abs() / RIM).max_element().max(1e-3), false)
    }
}

#[derive(Component)]
struct Slot(usize);
#[derive(Component)]
struct Shade(usize);
#[derive(Component)]
struct Root;

/// Before anyone asks for anything.
fn wipe(mut hud: ResMut<Hud>, settings: Res<Settings>, windows: Query<&Window>, scale: Res<UiScale>) {
    hud.words.clear();
    hud.plates.clear();
    hud.over = false;
    if let Ok(w) = windows.single() {
        hud.area = Vec2::new(w.width(), w.height()) / scale.0;
    }
    hud.grow = settings.get("hud_size");
    hud.clear = settings.get("hud_clear");
}

fn show(
    mut commands: Commands,
    mut hud: ResMut<Hud>,
    faces: Res<Faces>,
    settings: Res<Settings>,
    shell: Res<Shell>,
    time: Res<Time<Real>>,
    overlay: Query<Entity, With<Overlay>>,
    root: Query<Entity, With<Root>>,
    mut slots: Query<(&Slot, &mut Node, &Children, &mut Visibility), Without<Shade>>,
    mut texts: Query<(&mut Text, &mut TextFont, &mut TextColor)>,
    mut shades: Query<(&Shade, &mut Node, &mut BackgroundColor, &mut BorderColor, &mut UiTransform, &mut Visibility, &mut ImageNode), Without<Slot>>,
    mut had: Local<(Vec<Word>, Vec<Plate>)>,
) {
    let dt = time.delta_secs();
    let h = &mut *hud;
    h.toasts.retain_mut(|t| {
        t.2 -= dt;
        t.2 > 0.0
    });
    if h.flash.1 > 0.0 {
        let (ink, k) = h.flash;
        h.flash.1 = (k - dt * 2.2).max(0.0);
        let area = h.area;
        h.plates.insert(0, Plate { at: Vec2::ZERO, size: area, color: [ink.x, ink.y, ink.z, (k * settings.get("flash")).min(0.8)], round: 0.0, turn: 0.0, ring: 0.0, image: None });
    }
    for (i, (text, ink, left)) in h.toasts.clone().into_iter().enumerate() {
        h.write(At::Top, Vec2::new(0.0, 150.0 + i as f32 * 42.0), 32.0, ink, left.min(1.0), text, true);
    }
    // Menus stand on their own.
    if shell.covers() && !h.over {
        h.words.clear();
        h.plates.clear();
    }
    let Ok(camera) = overlay.single() else { return };
    let Ok(root) = root.single() else {
        commands.spawn((Root, UiTargetCamera(camera), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, GlobalZIndex(-10)));
        return;
    };
    let ink = |c: [f32; 4]| color(Vec3::new(c[0], c[1], c[2])).with_alpha(c[3]);
    let (words, plates) = (&h.words, &h.plates);
    for i in shades.iter().count()..plates.len() {
        commands.spawn((Shade(i), ZIndex(i as i32), Node { position_type: PositionType::Absolute, ..default() }, BackgroundColor(Color::NONE), BorderColor::all(Color::NONE), ImageNode { color: Color::NONE, ..default() }, Visibility::Hidden, ChildOf(root)));
    }
    for i in slots.iter().count()..words.len() {
        commands.spawn((Slot(i), ZIndex(1000), Node { position_type: PositionType::Absolute, width: Val::Px(0.0), ..default() }, Visibility::Hidden, ChildOf(root))).with_child((Text::default(), TextFont::default(), TextColor::default(), TextShadow { offset: Vec2::splat(1.5), color: Color::BLACK.with_alpha(0.8) }, TextLayout::no_wrap(), Node { flex_shrink: 0.0, ..default() }));
    }
    for (slot, mut node, children, mut seen) in &mut slots {
        let Some(w) = words.get(slot.0) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Inherited);
        if had.0.get(slot.0) == Some(w) {
            continue;
        }
        (node.left, node.top) = (Val::Px(w.at.x), Val::Px(w.at.y - w.size * 0.6));
        node.justify_content = if w.lean < 0.25 { JustifyContent::FlexStart } else if w.lean > 0.75 { JustifyContent::FlexEnd } else { JustifyContent::Center };
        if let Some((mut text, mut font, mut tone)) = children.first().and_then(|c| texts.get_mut(*c).ok()) {
            if text.0 != w.text {
                text.0.clone_from(&w.text);
            }
            let face = if w.loud { &faces.loud } else { &faces.text };
            if font.font_size != FontSize::Px(w.size) || font.font != FontSource::Handle(face.clone()) {
                (font.font, font.font_size) = (face.clone().into(), FontSize::Px(w.size));
            }
            tone.0 = ink(w.color);
        }
    }
    for (shade, mut node, mut fill, mut edge, mut at, mut seen, mut picture) in &mut shades {
        let Some(p) = plates.get(shade.0) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Inherited);
        if had.1.get(shade.0) == Some(p) {
            continue;
        }
        (node.left, node.top, node.width, node.height) = (Val::Px(p.at.x), Val::Px(p.at.y), Val::Px(p.size.x.max(0.0)), Val::Px(p.size.y.max(0.0)));
        node.border = UiRect::all(Val::Px(p.ring));
        (fill.0, *edge) = if p.ring > 0.0 { (Color::NONE, BorderColor::all(ink(p.color))) } else { (ink(p.color), BorderColor::all(Color::NONE)) };
        match &p.image {
            Some(image) => {
                (picture.image, picture.color) = (image.clone(), ink(p.color));
                (fill.0, *edge) = (Color::NONE, BorderColor::all(Color::NONE));
            }
            None if picture.color != Color::NONE => picture.color = Color::NONE,
            None => {}
        }
        node.border_radius = BorderRadius::all(Val::Px(p.round));
        at.rotation = Rot2::radians(p.turn);
    }
    // (New ones appear a frame later: they must not count as shown.)
    let (n, m) = (slots.iter().count(), shades.iter().count());
    *had = (words.iter().take(n).cloned().collect(), plates.iter().take(m).cloned().collect());
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Hud>().add_systems(PreUpdate, wipe).add_systems(PostUpdate, show.before(bevy::ui::UiSystems::Prepare));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_out_of_sight_is_shown_at_the_rim_on_its_own_side() {
        let hud = Hud { area: Vec2::new(1280.0, 800.0), ..default() };
        let toward = |p: Vec3| hud.toward(&Transform::default(), 1.2, p);
        // (Looking along -Z.)
        let (q, seen) = toward(Vec3::new(0.0, 0.0, -20.0));
        assert!(seen && q.distance(Vec2::splat(0.5)) < 0.01);
        for (p, left) in [(Vec3::new(-30.0, 0.0, -4.0), true), (Vec3::new(30.0, 0.0, -4.0), false), (Vec3::new(-3.0, 0.0, 20.0), true), (Vec3::new(3.0, 0.0, 20.0), false)] {
            let (q, seen) = toward(p);
            assert!(!seen && (q.x < 0.5) == left && (0.05..0.95).contains(&q.x) && (0.1..0.9).contains(&q.y), "{p} is shown at {q}");
        }
    }
}
