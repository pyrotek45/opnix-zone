# bevy_winit, with two changes

This is `bevy_winit` 0.20.1 from [Bevy](https://github.com/bevyengine/bevy) (MIT or Apache-2.0,
licenses beside this file), used in place of the published one through `[patch.crates-io]` in
the top `Cargo.toml`.

**Why.** Bevy opens the window system once per process and closes the window with the app.
Opnix Zone shows its shelf and every game in *one* window that never closes. So an app that
calls `bevy_winit::follow_with(next)` before it exits leaves its window to the next app.

**What is changed.** `src/relay.rs` is new. Every other change is marked `Opnix Zone`: in
`lib.rs` (joining a running event loop), `state.rs` (swapping the apps) and `system.rs` (taking
over the window). An app that never calls `follow_with` behaves as in Bevy, but for one thing:
a key repeat whose first press the app never saw is ignored.

Also in `system.rs`: on Windows the screens' modes are not listed, for winit ends the program when
a virtual screen leaves out its refresh rate, and a rate of 0 or 1 hertz counts as not known.

**When Bevy is upgraded:** copy the new `bevy_winit` here, delete `Cargo.lock` and
`Cargo.toml.orig`, and carry over `relay.rs` and the marked places (`git log -p vendor` shows
them). If Bevy can do this by itself by then, delete this folder and the patch.
