//! Light worked out beforehand, on a grid of boxes: how it is packed for the graphics card.
//!
//! Each box knows how much light, of which colour, falls on a surface that faces each of the six
//! ways, and [`crate::lean`] looks between the boxes. What it costs to draw is the same however
//! many lamps there are, so whatever does not move is better off in here. How the light is worked
//! out is each game's own affair.

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Light on what faces x, -x, y, -y, z and -z. In candela to the square metre, for something white.
pub type Six = [Vec3; 6];

/// Which way each of the six looks.
pub const SIDES: [Vec3; 6] = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];

/// Three colours and what they are all times, in four bytes.
pub fn squeeze(c: Vec3) -> u32 {
    let c = c.clamp(Vec3::ZERO, Vec3::splat(65408.0));
    let most = c.max_element();
    if most < 1e-5 {
        return 0;
    }
    let mut e = (most.log2().floor() as i32).max(-16) + 16;
    let mut k = 2f32.powi(e - 24);
    if (most / k + 0.5).floor() >= 512.0 {
        e += 1;
        k *= 2.0;
    }
    let part = |v: f32| ((v / k + 0.5) as u32).min(511);
    part(c.x) | part(c.y) << 9 | part(c.z) << 18 | (e as u32) << 27
}

/// A grid of `size` boxes (across, up, deep) as the renderer keeps it: six blocks, two high and
/// three deep. `light`: of the box with this number, x first and then y, which way.
pub fn picture(size: [usize; 3], light: impl Fn(usize, usize) -> Vec3) -> Vec<u8> {
    let [wide, tall, deep] = size;
    let mut out = vec![0u8; wide * tall * 2 * deep * 3 * 4];
    for i in 0..wide * tall * deep {
        let (x, y, z) = (i % wide, i / wide % tall, i / (wide * tall));
        for s in 0..6 {
            // The renderer keeps what faces *along* each way in the first half.
            let at = ((z + s / 2 * deep) * tall * 2 + y + s % 2 * tall) * wide + x;
            out[at * 4..at * 4 + 4].copy_from_slice(&squeeze(light(i, s)).to_le_bytes());
        }
    }
    out
}

/// The same as an image, for an `IrradianceVolume`.
pub fn image(size: [usize; 3], data: Vec<u8>) -> Image {
    let [wide, tall, deep] = size;
    let size = Extent3d { width: wide as u32, height: tall as u32 * 2, depth_or_array_layers: deep as u32 * 3 };
    let mut image = Image::new(size, TextureDimension::D3, data, TextureFormat::Rgb9e5Ufloat, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::linear();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_come_back_out() {
        for c in [Vec3::new(1.0, 0.5, 0.25), Vec3::new(13171.0, 200.0, 0.0), Vec3::splat(0.01)] {
            let v = squeeze(c);
            let k = 2f32.powi((v >> 27) as i32 - 24);
            let back = Vec3::new((v & 511) as f32, (v >> 9 & 511) as f32, (v >> 18 & 511) as f32) * k;
            assert!((back - c).abs().max_element() < c.max_element() * 0.004, "{c} came back {back}");
        }
        assert_eq!(squeeze(Vec3::ZERO), 0);
    }

    #[test]
    fn every_box_has_its_place() {
        let size = [3, 4, 5];
        let data = picture(size, |i, s| Vec3::splat((i * 6 + s) as f32));
        let mut seen: Vec<u32> = data.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
        seen.sort();
        let mut want: Vec<u32> = (0..360).map(|n| squeeze(Vec3::splat(n as f32))).collect();
        want.sort();
        assert_eq!(seen, want);
        // Up, the box in the corner: the second block of three deep, the first half of it.
        assert_eq!(u32::from_le_bytes(data[5 * 8 * 3 * 4..][..4].try_into().unwrap()), squeeze(Vec3::splat(2.0)));
    }
}
