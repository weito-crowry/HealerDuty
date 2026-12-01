use crate::{EntityId, EntityIdOverflow, EntitySnapshot, Health, WorldState};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    Damage { target: EntityId, amount: u32 },
    Heal { target: EntityId, amount: u32 },
}

impl Command {
    const fn target(self) -> EntityId {
        match self {
            Self::Damage { target, .. } | Self::Heal { target, .. } => target,
        }
    }

    const fn amount(self) -> u32 {
        match self {
            Self::Damage { amount, .. } | Self::Heal { amount, .. } => amount,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimulationEvent {
    Damaged { target: EntityId, amount: u32 },
    Healed { target: EntityId, amount: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RejectionReason {
    UnknownEntity,
    ZeroAmount,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RejectedCommand {
    command_index: usize,
    target: EntityId,
    reason: RejectionReason,
}

impl RejectedCommand {
    pub const fn command_index(self) -> usize {
        self.command_index
    }

    pub const fn target(self) -> EntityId {
        self.target
    }

    pub const fn reason(self) -> RejectionReason {
        self.reason
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SimulationSnapshot {
    tick: u64,
    entities: Vec<EntitySnapshot>,
}

impl SimulationSnapshot {
    pub const fn tick(&self) -> u64 {
        self.tick
    }

    pub fn entities(&self) -> &[EntitySnapshot] {
        &self.entities
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TickResult {
    snapshot: SimulationSnapshot,
    events: Vec<SimulationEvent>,
    rejections: Vec<RejectedCommand>,
}

impl TickResult {
    pub const fn snapshot(&self) -> &SimulationSnapshot {
        &self.snapshot
    }

    pub fn events(&self) -> &[SimulationEvent] {
        &self.events
    }

    pub fn rejections(&self) -> &[RejectedCommand] {
        &self.rejections
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimulationError {
    TickOverflow,
}

impl std::fmt::Display for SimulationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TickOverflow => formatter.write_str("simulation tick is exhausted"),
        }
    }
}

impl std::error::Error for SimulationError {}

/// Owns the canonical world and advances it only at explicit fixed-tick
/// boundaries.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Simulation {
    world: WorldState,
    tick: u64,
}

impl Simulation {
    pub fn new() -> Self {
        Self {
            world: WorldState::new(),
            tick: 0,
        }
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn world(&self) -> &WorldState {
        &self.world
    }

    pub fn spawn_entity(&mut self, health: Health) -> Result<EntityId, EntityIdOverflow> {
        self.world.spawn(health)
    }

    pub fn despawn_entity(&mut self, id: EntityId) -> bool {
        self.world.despawn(id)
    }

    pub fn snapshot(&self) -> SimulationSnapshot {
        SimulationSnapshot {
            tick: self.tick,
            entities: self.world.entities(),
        }
    }

    /// Advances one logical tick. Commands are considered in their slice order;
    /// a rejected command has no effect, and later commands are still processed.
    pub fn advance_fixed_tick(
        &mut self,
        commands: &[Command],
    ) -> Result<TickResult, SimulationError> {
        let next_tick = self
            .tick
            .checked_add(1)
            .ok_or(SimulationError::TickOverflow)?;
        self.tick = next_tick;

        let mut events = Vec::new();
        let mut rejections = Vec::new();
        for (command_index, command) in commands.iter().copied().enumerate() {
            let target = command.target();
            if command.amount() == 0 {
                rejections.push(RejectedCommand {
                    command_index,
                    target,
                    reason: RejectionReason::ZeroAmount,
                });
                continue;
            }

            let Some(health) = self.world.health_mut(target) else {
                rejections.push(RejectedCommand {
                    command_index,
                    target,
                    reason: RejectionReason::UnknownEntity,
                });
                continue;
            };

            let event = match command {
                Command::Damage { amount, .. } => {
                    let applied = health.apply_damage(amount);
                    (applied > 0).then_some(SimulationEvent::Damaged {
                        target,
                        amount: applied,
                    })
                }
                Command::Heal { amount, .. } => {
                    let applied = health.heal(amount);
                    (applied > 0).then_some(SimulationEvent::Healed {
                        target,
                        amount: applied,
                    })
                }
            };
            if let Some(event) = event {
                events.push(event);
            }
        }
        Ok(TickResult {
            snapshot: self.snapshot(),
            events,
            rejections,
        })
    }
}

impl Default for Simulation {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_overflow_rejects_the_whole_tick_without_applying_commands() {
        let mut simulation = Simulation::new();
        let target = simulation
            .spawn_entity(Health::new(50, 100))
            .expect("entity should be created");
        simulation.tick = u64::MAX;
        let before = simulation.snapshot();

        assert_eq!(
            simulation.advance_fixed_tick(&[Command::Damage { target, amount: 10 }]),
            Err(SimulationError::TickOverflow)
        );
        assert_eq!(simulation.snapshot(), before);
    }
}
