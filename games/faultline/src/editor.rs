//! Maps made by players.
use crate::land::Land;
use oz_arcade::prelude::*;
use std::sync::Arc;
/// All that are kept on this machine.
pub fn shelf() -> Vec<Arc<Land>> {
    Vec::new()
}
pub fn open(_world: &mut World) {}
