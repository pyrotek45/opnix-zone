//! COLD START: the sun went out, the people are gone, and bots with borrowed memories live in what
//! is left. A co-op survival RPG for one to four, in a city and a country without an end.
//!
//! * [`data`] - what the game knows: guns, blades, creatures, skills, encounters, words.
//! * [`sim`] - the rules, without a screen: the world is made and lived in here.
//! * [`net`] - friends, by a code.
//! * [`sound`] - what everything sounds like.
//! * [`player`] - somebody who plays it from beginning to end, to see that it can be done.
//! * [`client`] - what is seen and pressed.

pub mod client;
pub mod data;
pub mod laws;
pub mod net;
pub mod player;
pub mod sim;
pub mod sound;
