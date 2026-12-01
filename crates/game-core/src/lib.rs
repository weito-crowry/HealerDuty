//! Godot-independent health and fixed-tick state for HealerDuty.

mod health;
mod simulation;

pub use health::Health;
pub use simulation::{Simulation, SimulationSnapshot, TickInput};
