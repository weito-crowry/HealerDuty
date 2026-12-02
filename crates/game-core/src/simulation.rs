use std::collections::BTreeMap;

use crate::space::evaluate_target_space;
use crate::{
    EntityId, EntityIdOverflow, EntitySnapshot, Health, LineOfSight, PerceivedEntity,
    PerceivedEvent, PerceivedEventKind, PerceptionError, PerceptionView, PositionCommitError,
    SenseLevel, SpaceQuery, SpatialQueryError, SpatialQueryResult, WorldPosition, WorldState,
};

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
    sense_levels: BTreeMap<EntityId, SenseLevel>,
}

impl Simulation {
    pub fn new() -> Self {
        Self {
            world: WorldState::new(),
            tick: 0,
            sense_levels: BTreeMap::new(),
        }
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn world(&self) -> &WorldState {
        &self.world
    }

    pub fn spawn_entity(&mut self, health: Health) -> Result<EntityId, EntityIdOverflow> {
        self.spawn_entity_at(health, WorldPosition::ZERO)
    }

    pub fn spawn_entity_at(
        &mut self,
        health: Health,
        position: WorldPosition,
    ) -> Result<EntityId, EntityIdOverflow> {
        let id = self.world.spawn(health, position)?;
        self.sense_levels.insert(id, SenseLevel::Untrained);
        Ok(id)
    }

    /// Commits collision-resolved positions from an external space adapter.
    /// The whole batch is validated before any entity position is changed.
    pub fn commit_space_positions(
        &mut self,
        updates: &[(EntityId, WorldPosition)],
    ) -> Result<(), PositionCommitError> {
        let mut ordered = BTreeMap::new();
        for &(id, position) in updates {
            if self.world.entity(id).is_none() {
                return Err(PositionCommitError::UnknownEntity(id));
            }
            if ordered.insert(id, position).is_some() {
                return Err(PositionCommitError::DuplicateEntity(id));
            }
        }

        for (id, position) in ordered {
            self.world.set_position(id, position);
        }
        Ok(())
    }

    pub fn evaluate_target_space<Q: SpaceQuery>(
        &self,
        source: EntityId,
        target: EntityId,
        max_distance_m: f64,
        query: &Q,
    ) -> Result<SpatialQueryResult, SpatialQueryError> {
        if !max_distance_m.is_finite() || max_distance_m < 0.0 {
            return Err(SpatialQueryError::InvalidRange);
        }
        let source_position = self
            .world
            .entity(source)
            .ok_or(SpatialQueryError::UnknownEntity(source))?
            .position();
        let target_position = self
            .world
            .entity(target)
            .ok_or(SpatialQueryError::UnknownEntity(target))?
            .position();
        let result = evaluate_target_space(source_position, target_position, max_distance_m, query);
        if result.line_of_sight() == LineOfSight::NotQueried {
            debug_assert!(!result.within_range());
        }
        Ok(result)
    }

    pub fn despawn_entity(&mut self, id: EntityId) -> bool {
        if self.world.despawn(id) {
            self.sense_levels.remove(&id);
            true
        } else {
            false
        }
    }

    pub fn sense_level(&self, observer: EntityId) -> Result<SenseLevel, PerceptionError> {
        self.sense_levels
            .get(&observer)
            .copied()
            .ok_or(PerceptionError::UnknownObserver(observer))
    }

    pub fn set_sense_level(
        &mut self,
        observer: EntityId,
        sense_level: SenseLevel,
    ) -> Result<(), PerceptionError> {
        let Some(current) = self.sense_levels.get_mut(&observer) else {
            return Err(PerceptionError::UnknownObserver(observer));
        };
        *current = sense_level;
        Ok(())
    }

    pub fn advance_sense_level(
        &mut self,
        observer: EntityId,
    ) -> Result<SenseLevel, PerceptionError> {
        let next = self.sense_level(observer)?.next();
        self.set_sense_level(observer, next)?;
        Ok(next)
    }

    pub fn perception_view(&self, observer: EntityId) -> Result<PerceptionView, PerceptionError> {
        let sense_level = self.sense_level(observer)?;
        Ok(PerceptionView::from_world(
            observer,
            sense_level,
            &self.world,
        ))
    }

    /// Returns one target's observation or an explicit missing-observer/target error.
    pub fn perceive_entity(
        &self,
        observer: EntityId,
        target: EntityId,
    ) -> Result<PerceivedEntity, PerceptionError> {
        let sense_level = self.sense_level(observer)?;
        let entity = self
            .world
            .entity(target)
            .ok_or(PerceptionError::UnknownTarget(target))?;
        Ok(PerceivedEntity::from_snapshot(
            observer,
            sense_level,
            entity,
        ))
    }

    pub fn project_events(
        &self,
        observer: EntityId,
        events: &[SimulationEvent],
    ) -> Result<Vec<PerceivedEvent>, PerceptionError> {
        let sense_level = self.sense_level(observer)?;
        let mut projected = Vec::with_capacity(events.len());
        for event in events {
            let (target, kind, amount) = match *event {
                SimulationEvent::Damaged { target, amount } => {
                    (target, PerceivedEventKind::Damaged, amount)
                }
                SimulationEvent::Healed { target, amount } => {
                    (target, PerceivedEventKind::Healed, amount)
                }
            };
            if self.world.entity(target).is_none() {
                return Err(PerceptionError::UnknownTarget(target));
            }
            let amount =
                (sense_level == SenseLevel::Precise || target == observer).then_some(amount);
            projected.push(PerceivedEvent {
                target,
                kind,
                amount,
            });
        }
        Ok(projected)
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
