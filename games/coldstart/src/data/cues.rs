//! The names of everything that can be heard. What each of them sounds like is in [`crate::sound`].

/// A sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[rustfmt::skip]
pub enum Cue {
    // Hands and guns.
    Pistol, Revolver, Smg, Rifle, Long, Shotgun, Heavy, Launcher, Zap, Hush, Dry, MagOut, MagIn, Rack, Shell, Swap, Aim, Jam,
    // Blades.
    Whoosh, WhooshBig, Clang, Thud, Crunch, Ring, Block, Parry, Dodge,
    // Feet.
    StepHard, StepSoft, StepWood, StepMetal, StepSnow, Land, Jump,
    // Them.
    Groan, Growl, Shriek, Scream, FoeStep, Servo, WindUp, Break, Fall, Beep, Horn, Bark, Caw, Hot, Hatch, Lob, Flash, Crier, CrierFar, CrierTalk, MastHum, TubeRoar,
    // The world.
    Blast, Burn, Glass, WoodHit, WoodBreak, Hammer, DoorOpen, DoorShut, Chest, Locked, Click, Siren, SirenFar, Phone, Bell, Knock, TrainHorn, Splash, Shock, Acid, Frost,
    // One's own.
    Hurt, Down, Up, Heal, Eat, Pick, Coin, Rare, Storied, LevelUp, Perk, Skill, Quest, QuestDone, Page, Lamp, Ping, Craft, Good, Miss, Sleep, Sizzle,
    // Cars.
    Start, Stall, Crash, CarHorn, Tyre, CarDoor,
    // Menus.
    Move, Accept, Back, Deny,
    // The guitar.
    Pluck,
    // What is played.
    Whistle, Cheer, Ding, Kick, Clap, Rolls, Reel, Dig, Vault, Rocket,
    // What a hand is laid on.
    Telly, Laugh, Flush, Hollow, Buzz, Quack, Dial, Spray, Creak, Tick, Thunk, Note, Chime, Static, Secret, Squeak,
    // An engine that misses, the front of the black as it goes over, the foot of somebody as tall as a house, and a small scare.
    Cough, Arrives, Stomp, Sting,
    // The doors of an elevator, and what it plays.
    Slides, Muzak,
}
