//! Names in place of numbers: [`named_bytes!`](crate::named_bytes) makes an enum that is still a
//! single byte in saves and on the wire, so a bare `u8` can be given names without a new version.

use serde::{Deserialize, Deserializer};

/// For a settings file: a number nobody knows becomes the usual choice, where otherwise the whole
/// file would be refused. `#[serde(deserialize_with = "oz_core::named::forgiving")]`
pub fn forgiving<'de, D: Deserializer<'de>, T: TryFrom<u8> + Default>(from: D) -> Result<T, D::Error> {
    Ok(T::try_from(u8::deserialize(from)?).unwrap_or_default())
}

/// Declares an enum that is sent and saved as one byte: 0 for the first, 1 for the next.
/// New ones go to the end, and none is ever taken out or moved: old saves count on it.
///
/// It gets `ALL`, `step` (the next or the one before, round and round, for a setting), and the
/// way from and to `u8`. The crate that uses it needs `serde`. The first one is the default.
///
/// ```
/// oz_core::named_bytes! {
///     /// How a door stands.
///     pub enum Door {
///         /// Nobody gets through.
///         Shut,
///         Open,
///     }
/// }
/// assert_eq!((Door::Open as u8, Door::try_from(1), Door::Open.step(1)), (1, Ok(Door::Open), Door::Shut));
/// assert!(Door::try_from(2).is_err() && Door::ALL.len() == 2);
/// ```
#[macro_export]
macro_rules! named_bytes {
    ($(#[$about:meta])* $vis:vis enum $Name:ident { $(#[$first_about:meta])* $First:ident $(, $(#[$one_about:meta])* $One:ident)* $(,)? }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        #[serde(into = "u8", try_from = "u8")]
        #[repr(u8)]
        $vis enum $Name {
            $(#[$first_about])*
            #[default]
            $First,
            $($(#[$one_about])* $One,)*
        }

        impl $Name {
            /// Every one of them, in the order of their numbers.
            pub const ALL: &'static [$Name] = &[$Name::$First, $($Name::$One),*];

            /// The one `by` places further on, round and round.
            pub fn step(self, by: i32) -> Self {
                Self::ALL[(self as i32 + by).rem_euclid(Self::ALL.len() as i32) as usize]
            }
        }

        impl From<$Name> for u8 {
            fn from(one: $Name) -> u8 {
                one as u8
            }
        }

        impl TryFrom<u8> for $Name {
            type Error = String;

            fn try_from(number: u8) -> Result<Self, String> {
                Self::ALL.get(usize::from(number)).copied().ok_or_else(|| format!("{} has no number {number}", stringify!($Name)))
            }
        }
    };
}
