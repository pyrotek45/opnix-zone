//! Mathematics for what is asked a million times a second: sound above all.
//!
//! On ordinary processors `floor`, `round`, `fract`, `exp` and `log` are not instructions but calls
//! to a library, twenty to fifty times as slow as an addition, and the compiler cannot work on
//! four of them at once. These are a handful of additions each. Programs are built for every
//! processor there is, so this holds on a new machine as well as on an old one.

/// `x.floor()` of anything below two thousand million.
#[inline]
pub fn floor(x: f32) -> f32 {
    let whole = x as i32 as f32;
    if whole > x { whole - 1.0 } else { whole }
}

/// Two to the power of `x`, right to a few parts in ten million.
#[inline]
pub fn exp2(x: f32) -> f32 {
    let x = x.clamp(-126.0, 126.0);
    let whole = floor(x + 0.5);
    let f = x - whole;
    let part = 1.0 + f * (std::f32::consts::LN_2 + f * (0.240_226_5 + f * (0.055_504_11 + f * (0.009_618_13 + f * (0.001_333_36 + f * 0.000_154_04)))));
    part * f32::from_bits(((whole as i32 + 127) as u32) << 23)
}

/// The logarithm to base two of something above nought, right to a few hundred-thousandths.
#[inline]
pub fn log2(x: f32) -> f32 {
    let bits = x.max(f32::MIN_POSITIVE).to_bits();
    let whole = (bits >> 23) as i32 - 127;
    let part = f32::from_bits(bits & 0x7f_ffff | 0x3f80_0000);
    let t = (part - 1.0) / (part + 1.0);
    let q = t * t;
    whole as f32 + t * (2.885_390_1 + q * (0.961_796_7 + q * (0.577_078 + q * 0.434)))
}

/// `1 - e^-x` of something not negative: how much of the way anything that fades goes.
#[inline]
pub fn gone(x: f32) -> f32 {
    if x < 0.01 { x * (1.0 - x * (0.5 - x * 0.166_666_67)) } else { 1.0 - exp2(-x * std::f32::consts::LOG2_E) }
}

/// The tangent, for anything up to nearly a quarter turn, right to a hundred-thousandth.
#[inline]
pub fn tan(x: f32) -> f32 {
    let q = x * x;
    x * (945.0 - q * (105.0 - q)) / (945.0 - q * (420.0 - q * 15.0))
}

/// The same, to be written where the slow ones would be.
pub trait Quick: Sized {
    /// `floor`.
    fn down(self) -> Self;
    /// `fract`.
    fn part(self) -> Self;
    /// `round`.
    fn near(self) -> Self;
}
impl Quick for f32 {
    #[inline]
    fn down(self) -> f32 {
        floor(self)
    }
    #[inline]
    fn part(self) -> f32 {
        self - self as i32 as f32
    }
    #[inline]
    fn near(self) -> f32 {
        // (The largest number below a half: a half itself would round up what lies just under one.)
        (self + 0.499_999_97_f32.copysign(self)) as i32 as f32
    }
}
impl Quick for f64 {
    #[inline]
    fn down(self) -> f64 {
        let whole = self as i64 as f64;
        if whole > self { whole - 1.0 } else { whole }
    }
    #[inline]
    fn part(self) -> f64 {
        self - self as i64 as f64
    }
    #[inline]
    fn near(self) -> f64 {
        (self + 0.499_999_999_999_999_94_f64.copysign(self)) as i64 as f64
    }
}

/// Powers, where a sound is made of them.
pub trait Power {
    /// Two to the power of it.
    fn two(self) -> Self;
    /// `e` to the power of it.
    fn fade(self) -> Self;
}
impl Power for f32 {
    #[inline]
    fn two(self) -> f32 {
        exp2(self)
    }
    #[inline]
    fn fade(self) -> f32 {
        exp2(self * std::f32::consts::LOG2_E)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_right() {
        for n in -4000..4000 {
            let x = n as f32 * 0.0021;
            assert_eq!(floor(x), x.floor());
            assert_eq!(x.part(), x.fract());
            assert!((exp2(x) / x.exp2() - 1.0).abs() < 2e-6, "2^{x}");
            let y = x.abs();
            assert!((gone(y) - (1.0 - (-(y as f64)).exp()) as f32).abs() < 1e-6 * (1.0 + y), "gone {y}");
            let t = y * 0.17;
            assert!(t > 1.42 || (tan(t) - t.tan()).abs() <= 2e-4 * t.tan(), "tan {t}");
            assert!(y == 0.0 || (log2(y) - y.log2()).abs() < 4e-5, "log {y}: {} {}", log2(y), y.log2());
            assert!((log2(y * 1e-5 + 1e-9) - (y * 1e-5 + 1e-9).log2()).abs() < 6e-5);
        }
        for x in [0.0f32, 0.499_999_97, 0.5, 1.5, 2.5, -0.5, -0.499_999_97, -1.5, 7.49, 8_388_607.0, 0.25, -3.75] {
            assert_eq!(x.near(), x.round(), "{x}");
            assert_eq!((x as f64).near(), (x as f64).round(), "{x}");
            assert_eq!((x as f64).down(), (x as f64).floor(), "{x}");
            assert_eq!((x as f64).part(), (x as f64).fract(), "{x}");
        }
    }
}
