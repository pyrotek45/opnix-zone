//! Messages that say much in few bytes, for what is sent many times a second.
//!
//! Most of what is told of a thing is nothing: no name, no wound, no shield, a number that could be large and is three.
//! Written plainly each nothing takes as much room as something. Here numbers take as many bytes as they need, and of
//! eight bytes only those are sent that are not nought, with one before them that says which.
//!
//! A message with half the bytes also comes through more often: what is sent as the newest only is lost if any of the
//! packets it was cut into is.

use bincode::Options;
use serde::{Serialize, de::DeserializeOwned};

/// How many bytes one byte says something about.
const GROUP: usize = 8;
/// More than this nobody unpacks, whatever a stranger sends.
const MOST: u64 = 4 << 20;

fn plain() -> impl Options {
    bincode::DefaultOptions::new().with_limit(MOST)
}

/// Writes something down in as few bytes as that goes without looking at it for long. Nothing, if it cannot be written.
pub fn pack<T: Serialize>(what: &T) -> Option<Vec<u8>> {
    let all = plain().serialize(what).ok()?;
    let mut out = Vec::with_capacity(all.len());
    for group in all.chunks(GROUP) {
        let which = out.len();
        out.push(0);
        for (n, b) in group.iter().enumerate().filter(|(_, b)| **b != 0) {
            out[which] |= 1 << n;
            out.push(*b);
        }
    }
    Some(out)
}

/// Reads what [`pack`] wrote. Nothing, if that is not what it is.
pub fn unpack<T: DeserializeOwned>(from: &[u8]) -> Option<T> {
    let mut all = Vec::with_capacity(from.len() * 2);
    let mut left = from.iter().copied();
    while let Some(which) = left.next() {
        for n in 0..GROUP { all.push(if which >> n & 1 == 1 { left.next()? } else { 0 }) }
        if all.len() as u64 > MOST { return None }
    }
    // The last group is filled up with nothing.
    plain().allow_trailing_bytes().deserialize(&all).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_comes_out_as_it_was_and_is_small() {
        type Thing = (u32, Option<String>, [f32; 3], [f32; 5], u64, Vec<(u8, bool)>);
        let some: Vec<Thing> = (0..25).map(|n| (n, (n == 3).then(|| "THE GARDENER".into()), [n as f32 * 1.7, 0.0, -3.25], [0.0; 5], 9, vec![(n as u8, true); (n % 3) as usize])).collect();
        let small = pack(&some).unwrap();
        assert_eq!(unpack::<Vec<Thing>>(&small).unwrap(), some);
        let plain = bincode::serialize(&some).unwrap().len();
        assert!(small.len() * 5 < plain * 2, "{} of {plain}", small.len());
        // All numbers full: never much more than it was.
        let full = vec![0xDEAD_BEEF_u32; 1000];
        assert!(pack(&full).unwrap().len() < 5700);
        assert_eq!(unpack::<Vec<u32>>(&pack(&full).unwrap()).unwrap(), full);
        assert_eq!(unpack::<()>(&pack(&()).unwrap()), Some(()));
    }

    #[test]
    fn rubbish_is_not_read() {
        let mut noise = 77_u32;
        for long in 0..400 {
            let junk: Vec<u8> = (0..long).map(|_| { noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (noise >> 24) as u8 }).collect();
            let _ = unpack::<Vec<Vec<String>>>(&junk);
        }
        let whole = pack(&vec![7_u64; 50]).unwrap();
        for cut in 0..whole.len() { assert!(unpack::<Vec<u64>>(&whole[..cut]).is_none(), "{cut}"); }
    }
}
