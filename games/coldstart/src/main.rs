//! COLD START. Everything is in the library; this only opens the window.

// Release builds on Windows open no console window behind the game.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    coldstart::client::run();
}
