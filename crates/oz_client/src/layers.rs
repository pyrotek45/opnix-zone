//! What lies over what on the screen: every `GlobalZIndex` of the shooters, from the back to the
//! front. Something new goes by the name of what it belongs with, not by a number of its own.
//!
//! Below zero is what is seen while playing; menus and all that covers the play are above.

/// The world itself, when it is drawn smaller than the window.
pub const WORLD: i32 = -100;
/// The robots and guns behind the menus.
pub const SHOWROOM: i32 = -90;
/// The black round a scope: part of the view, so under all writing.
pub const SCOPE: i32 = -45;
/// Marks on places in the world: flags, hills, the bomb.
pub const PLACES: i32 = -43;
/// Names over heads.
pub const NAMES: i32 = -42;
/// Where a vehicle's gun really points.
pub const GUN_MARK: i32 = -41;
/// The crosshair, health, ammunition.
pub const HUD: i32 = -40;
/// What a mode adds to it.
pub const MODE: i32 = -39;
/// What asks for attention now: prompts, progress, warnings.
pub const PROMPTS: i32 = -38;
/// The first lessons.
pub const LESSONS: i32 = -35;
/// Who hit whom, talk, damage numbers.
pub const NEWS: i32 = -30;
/// The frame round what the crosshair is on, and its name.
pub const FOCUS_FRAME: i32 = -21;
pub const FOCUS_NAME: i32 = -20;
/// Menus.
pub const MENU: i32 = 10;
/// Tables of scores and the like, over menus.
pub const TABLE: i32 = 20;
/// The crosshair's answer to a hit.
pub const HIT_MARK: i32 = 25;
/// Big words: rounds, medals.
pub const BANNER: i32 = 30;
/// The words round a replayed kill.
pub const REPLAY: i32 = 35;
/// Where a strike that is being called in will land, and what to press for it.
pub const STRIKE: i32 = 37;
pub const STRIKE_WORDS: i32 = 38;
/// Red at the edges, and white after a flash.
pub const HURT: i32 = 40;
/// Black between two pictures, and the stars of who was stunned.
pub const CURTAIN: i32 = 41;
/// Numbers for whoever is mending the game.
pub const DEBUG: i32 = 90;
