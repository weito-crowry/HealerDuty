//! Godot-independent health and fixed-tick state for HealerDuty.

mod health;
mod simulation;
mod world;

pub use health::Health;
pub use simulation::{
    Command, RejectedCommand, RejectionReason, Simulation, SimulationError, SimulationEvent,
    SimulationSnapshot, TickResult,
};
pub use world::{EntityId, EntityIdOverflow, EntitySnapshot, WorldState};
