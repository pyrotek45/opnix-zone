//! Everything flat is drawn here, on one sheet of real pixels laid over the world: bars,
//! words, maps, marks. One size of pixel for all of it, whatever the window.

use bevy::prelude::*;
use std::sync::LazyLock;

pub type Ink = [u8; 4];

pub const BLACK: Ink = [8, 8, 12, 255];
pub const SHADE: Ink = [8, 8, 12, 205];
pub const DEEP: Ink = [18, 18, 26, 255];
pub const LINE: Ink = [66, 62, 70, 255];
pub const DIM: Ink = [138, 130, 128, 255];
pub const PALE: Ink = [226, 216, 196, 255];
pub const AMBER: Ink = [240, 172, 84, 255];
pub const RED: Ink = [158, 34, 32, 255];
pub const GREEN: Ink = [126, 150, 108, 255];
pub const BLUE: Ink = [96, 130, 158, 255];
pub const VIOLET: Ink = [172, 134, 212, 255];

pub fn fade(ink: Ink, share: f32) -> Ink {
    [ink[0], ink[1], ink[2], (f32::from(ink[3]) * share.clamp(0.0, 1.0)) as u8]
}
pub fn mix(a: Ink, b: Ink, t: f32) -> Ink {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t) as u8)
}

struct Letter {
    rows: [u8; 8],
    wide: i32,
}

static LETTERS: LazyLock<Vec<Letter>> = LazyLock::new(|| {
    (0..128u8).map(|c| {
        let mut letter = Letter { rows: [0; 8], wide: 3 };
        if let Some(rows) = crate::typeface::rows(c as char) {
            letter.wide = rows.iter().map(|r| r.len()).max().unwrap_or(3) as i32;
            for (y, row) in rows.iter().enumerate().take(8) {
                letter.rows[y] = row.bytes().enumerate().filter(|(_, b)| *b == b'#').fold(0, |bits, (x, _)| bits | 1 << x);
            }
        }
        letter
    }).collect()
});

fn letter(c: char) -> &'static Letter {
    &LETTERS[if c.is_ascii() { c as usize } else { b'?' as usize }]
}

/// How wide words are, in pixels, at a size of 1.
pub fn width(text: &str) -> i32 {
    text.chars().map(|c| letter(c).wide + 1).sum::<i32>() - 1
}

/// Breaks words into lines no wider than this.
pub fn wrap(text: &str, wide: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if width(&longer) > wide && !line.is_empty() {
            lines.push(std::mem::replace(&mut line, word.to_string()));
        } else {
            line = longer;
        }
    }
    lines.push(line);
    lines
}

/// How far a line reaches from its height: 7 of ink and 4 of air.
pub const LEAD: i32 = 11;

/// Lays ink over one pixel.
#[inline]
fn blend(under: &mut Ink, ink: Ink) {
    if ink[3] == 255 || under[3] == 0 {
        *under = ink;
        return;
    }
    let a = f32::from(ink[3]) / 255.0;
    let b = f32::from(under[3]) / 255.0;
    let out = a + b * (1.0 - a);
    for c in 0..3 {
        under[c] = ((f32::from(ink[c]) * a + f32::from(under[c]) * b * (1.0 - a)) / out) as u8;
    }
    under[3] = (out * 255.0) as u8;
}

#[derive(Default)]
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}

impl Canvas {
    pub fn fit(&mut self, w: i32, h: i32) {
        if (w, h) != (self.w, self.h) {
            (self.w, self.h) = (w, h);
            self.data = vec![0; (w * h * 4) as usize];
        } else {
            self.data.fill(0);
        }
    }

    /// Lays ink over what is there.
    pub fn dot(&mut self, x: i32, y: i32, ink: Ink) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || ink[3] == 0 {
            return;
        }
        let i = (y * self.w + x) as usize;
        blend(&mut self.data.as_chunks_mut().0[i], ink);
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink) {
        let (from, to) = (x.max(0), (x + w).min(self.w));
        if from >= to || ink[3] == 0 {
            return;
        }
        for j in y.max(0)..(y + h).min(self.h) {
            // Pages are made of these: whole rows at a time.
            let row = (j * self.w) as usize;
            let row = self.data[(row + from as usize) * 4..(row + to as usize) * 4].as_chunks_mut().0;
            if ink[3] < 255 { row.iter_mut().for_each(|under| blend(under, ink)) } else { row.fill(ink) }
        }
    }

    /// Lays another sheet over this one, with its corner there.
    pub fn lay(&mut self, other: &Canvas, (x, y): (i32, i32)) {
        for j in 0..other.h {
            for i in 0..other.w {
                let at = ((j * other.w + i) * 4) as usize;
                self.dot(x + i, y + j, [other.data[at], other.data[at + 1], other.data[at + 2], other.data[at + 3]]);
            }
        }
    }

    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink) {
        self.rect(x, y, w, 1, ink);
        self.rect(x, y + h - 1, w, 1, ink);
        self.rect(x, y + 1, 1, h - 2, ink);
        self.rect(x + w - 1, y + 1, 1, h - 2, ink);
    }

    /// A dark plate with a thin edge and its corners cut.
    pub fn plate(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink, edge: Ink) {
        self.rect(x + 1, y + 1, w - 2, h - 2, ink);
        self.rect(x + 2, y, w - 4, 1, edge);
        self.rect(x + 2, y + h - 1, w - 4, 1, edge);
        self.rect(x, y + 2, 1, h - 4, edge);
        self.rect(x + w - 1, y + 2, 1, h - 4, edge);
        for (i, j) in [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)] {
            self.dot(x + i, y + j, edge);
        }
    }

    pub fn line(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), ink: Ink) {
        let long = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=long {
            let t = i as f32 / long as f32;
            self.dot((x0 as f32 + (x1 - x0) as f32 * t).round() as i32, (y0 as f32 + (y1 - y0) as f32 * t).round() as i32, ink);
        }
    }

    /// The edge of a circle, so many pixels thick.
    pub fn ring(&mut self, x: f32, y: f32, radius: f32, thick: f32, ink: Ink) {
        let r = (radius + 1.0).ceil() as i32;
        for j in -r..=r {
            for i in -r..=r {
                let d = ((i * i + j * j) as f32).sqrt();
                if (d - radius).abs() <= thick / 2.0 {
                    self.dot(x as i32 + i, y as i32 + j, ink);
                }
            }
        }
    }

    pub fn disc(&mut self, x: i32, y: i32, radius: i32, ink: Ink) {
        for j in -radius..=radius {
            for i in -radius..=radius {
                if i * i + j * j <= radius * radius + radius / 2 {
                    self.dot(x + i, y + j, ink);
                }
            }
        }
    }

    /// Words, from their top left corner. Says where they end.
    pub fn text(&mut self, x: i32, y: i32, size: i32, ink: Ink, text: &str) -> i32 {
        let mut at = x;
        for c in text.chars() {
            let l = letter(c);
            for (row, bits) in l.rows.iter().enumerate() {
                // What lies side by side is laid in one go: words are most of what is written in a fight.
                let mut left = *bits;
                while left != 0 {
                    let from = left.trailing_zeros();
                    let many = (left >> from).trailing_ones();
                    self.rect(at + from as i32 * size, y + row as i32 * size, many as i32 * size, size, ink);
                    left &= !(((1_u16 << many) - 1) << from) as u8;
                }
            }
            at += (l.wide + 1) * size;
        }
        at
    }

    /// Words over the world: with a dark edge, so they read on anything.
    pub fn bold(&mut self, x: i32, y: i32, size: i32, ink: Ink, text: &str) {
        let edge = fade(BLACK, f32::from(ink[3]) / 255.0 * 0.85);
        for (i, j) in [(-1, 0), (1, 0), (0, -1), (0, 1), (1, 1)] {
            self.text(x + i * size, y + j * size, size, edge, text);
        }
        self.text(x, y, size, ink, text);
    }

    pub fn centred(&mut self, x: i32, y: i32, size: i32, ink: Ink, text: &str) {
        self.bold(x - width(text) * size / 2, y, size, ink, text);
    }

    pub fn right(&mut self, x: i32, y: i32, size: i32, ink: Ink, text: &str) {
        self.text(x - width(text) * size, y, size, ink, text);
    }

    /// Words on as many lines as they need. Says where the next line would be.
    pub fn block(&mut self, x: i32, y: i32, wide: i32, ink: Ink, text: &str) -> i32 {
        let mut y = y;
        for line in wrap(text, wide) {
            self.text(x, y, 1, ink, &line);
            y += LEAD;
        }
        y
    }

    /// A picture made of letters: each letter has an ink, a dot has none.
    pub fn sprite(&mut self, x: i32, y: i32, size: i32, rows: &[&str], ink: impl Fn(u8) -> Ink) {
        for (j, row) in rows.iter().enumerate() {
            for (i, b) in row.bytes().enumerate().filter(|(_, b)| *b != b'.') {
                self.rect(x + i as i32 * size, y + j as i32 * size, size, size, ink(b));
            }
        }
    }

    pub fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, share: f32, ink: Ink) {
        self.rect(x - 1, y - 1, w + 2, h + 2, SHADE);
        let full = (w as f32 * share.clamp(0.0, 1.0)).round() as i32;
        self.rect(x, y, full, h, ink);
        // The lit upper edge.
        self.rect(x, y, full, 1, mix(ink, PALE, 0.35));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_wrap_and_nothing_draws_off_the_sheet() {
        let lines = wrap("NOBODY IN LOWMARCH HAS DREAMED FOR A YEAR", 90);
        assert!(lines.len() > 2 && lines.iter().all(|l| width(l) <= 90));
        let mut c = Canvas::default();
        c.fit(40, 20);
        c.text(-5, -3, 3, PALE, "HUSH");
        c.ring(0.0, 0.0, 30.0, 2.0, RED);
        c.rect(-9, -9, 400, 400, fade(BLUE, 0.5));
        assert_eq!(c.data.len(), 40 * 20 * 4);
        assert!(c.data.chunks(4).all(|p| p[3] > 0));
    }

    #[test]
    fn letters_are_what_their_dots_are() {
        for size in [1, 2, 3] {
            let (mut c, mut dots) = (Canvas::default(), Canvas::default());
            c.fit(90, 30);
            dots.fit(90, 30);
            let ink = fade(RED, 0.5);
            c.text(-2, 3, size, ink, "WAX 8%?");
            let mut at = -2;
            for l in "WAX 8%?".chars().map(letter) {
                for y in 0..8 * size { for x in 0..l.wide * size { if l.rows[(y / size) as usize] >> (x / size) & 1 == 1 { dots.dot(at + x, 3 + y, ink) } } }
                at += (l.wide + 1) * size;
            }
            assert!(c.data == dots.data, "at size {size}");
        }
    }
}
