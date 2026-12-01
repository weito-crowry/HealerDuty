//! Godot-independent health and fixed-tick state for HealerDuty.

mod content;
mod health;
mod perception;
mod simulation;
mod world;

pub use content::{ContentError, ContentPack};
pub use health::Health;
pub use perception::{
    HealthCondition, HealthObservation, PerceivedEntity, PerceivedEvent, PerceivedEventKind,
    PerceptionError, PerceptionView, SenseLevel,
};
pub use simulation::{
    Command, RejectedCommand, RejectionReason, Simulation, SimulationError, SimulationEvent,
    SimulationSnapshot, TickResult,
};
pub use world::{EntityId, EntityIdOverflow, EntitySnapshot, WorldState};
