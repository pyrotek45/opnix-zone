//! Sluice by itself. (It is on the shelf of `opnix_zone` as well.)
//!
//! `sluice --help` lists what can be done without the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use sluice::{
    cli::{self, Order},
    options::Options,
};

fn main() {
    match cli::read(std::env::args().skip(1)) {
        Order::Window { .. } => sluice::run(),
        order => {
            oz_shell::frame::console();
            std::process::exit(cli::run(order, Options::load().setup()));
        }
    }
}
