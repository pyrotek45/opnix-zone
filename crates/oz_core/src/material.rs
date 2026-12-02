//! Surface properties shared by map collision and combat.

use crate::model::Paint;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Material {
    #[default]
    Masonry,
    Wood,
    Metal,
    Vegetation,
    Armored,
}

#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub resistance: f32,
    pub ignition_seconds: f32,
}

impl Material {
    pub const fn from_paint(paint: Paint) -> Self {
        match paint {
            Paint::Wood => Self::Wood,
            Paint::Leaf | Paint::LeafLight => Self::Vegetation,
            Paint::Metal | Paint::Steel | Paint::Iron | Paint::Rust | Paint::Copper => Self::Metal,
            _ => Self::Masonry,
        }
    }

    pub const fn surface(self) -> Surface {
        match self {
            Self::Masonry => Surface { resistance: 3.0, ignition_seconds: 0.0 },
            Self::Wood => Surface { resistance: 1.0, ignition_seconds: 7.0 },
            Self::Metal => Surface { resistance: 5.0, ignition_seconds: 0.0 },
            Self::Vegetation => Surface { resistance: 0.5, ignition_seconds: 4.0 },
            Self::Armored => Surface { resistance: f32::INFINITY, ignition_seconds: 0.0 },
        }
    }

    /// Damage retained after one successful penetration, based on the full path
    /// through the surface. A resistance cost of one exhausts a piercing round.
    pub fn pierce(self, thickness: f32) -> Option<f32> {
        let cost = 0.12 + thickness.max(0.005) * self.surface().resistance;
        (cost < 1.0).then_some(0.84 - 0.44 * cost)
    }
}

#[cfg(test)]
mod tests {
    use super::Material;

    #[test]
    fn thin_wood_is_easier_to_cross_than_masonry_or_metal() {
        let wooden_fence = Material::Wood.pierce(0.18).unwrap();
        assert!(Material::Masonry.pierce(0.18).unwrap() < wooden_fence);
        assert!(Material::Metal.pierce(0.18).is_none());
        assert!(Material::Metal.pierce(0.06).is_some());
        assert!(Material::Wood.pierce(1.0).is_none());
        assert!(Material::Armored.pierce(0.01).is_none());
    }
}
