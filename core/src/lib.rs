//! Tow: tugs, ropes and one heavy load, seen from above.
//!
//! Units are metres, kilograms, seconds and newtons. The library draws nothing,
//! reads no clock and uses no random numbers: the same inputs give the same
//! bits on every machine (see `Game::hash`).

mod geom;
mod level;
mod rope;
mod world;

pub use geom::{overlap, v, Body, V};
pub use level::{level, Level, LEVELS};
pub use rope::{fraction_of_strength, Rope, NODES};
pub use world::*;
