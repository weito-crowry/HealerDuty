use std::collections::BTreeMap;

use crate::{Health, WorldPosition};

/// An entity handle unique within one simulation run.
///
/// Entity IDs are monotonic handles, not persistent identifiers. They begin at
/// one and are never reused after an entity is removed.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct EntityId(u64);

impl EntityId {
    /// Reconstructs a handle value. The value only refers to an entity if that
    /// ID was created in the same simulation and has not been removed.
    pub const fn from_raw(value: u64) -> Self {
        Self(value)
    }

    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EntitySnapshot {
    id: EntityId,
    current_hp: u32,
    maximum_hp: u32,
    position: WorldPosition,
}

impl EntitySnapshot {
    pub const fn id(self) -> EntityId {
        self.id
    }

    pub const fn current_hp(self) -> u32 {
        self.current_hp
    }

    pub const fn maximum_hp(self) -> u32 {
        self.maximum_hp
    }

    pub const fn position(self) -> WorldPosition {
        self.position
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EntityIdOverflow;

impl std::fmt::Display for EntityIdOverflow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("entity ID space is exhausted")
    }
}

impl std::error::Error for EntityIdOverflow {}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Entity {
    health: Health,
    position: WorldPosition,
}

/// The canonical, engine-independent collection of live entities.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorldState {
    entities: BTreeMap<EntityId, Entity>,
    next_entity_id: u64,
    ids_exhausted: bool,
}

impl WorldState {
    pub fn new() -> Self {
        Self {
            entities: BTreeMap::new(),
            next_entity_id: 1,
            ids_exhausted: false,
        }
    }

    /// Returns a value snapshot for a live entity, or `None` for an unknown or
    /// removed ID.
    pub fn entity(&self, id: EntityId) -> Option<EntitySnapshot> {
        self.entities.get(&id).map(|entity| EntitySnapshot {
            id,
            current_hp: entity.health.current_hp(),
            maximum_hp: entity.health.maximum_hp(),
            position: entity.position,
        })
    }

    /// Returns live entities in ascending ID order.
    pub fn entities(&self) -> Vec<EntitySnapshot> {
        self.entities
            .iter()
            .map(|(&id, entity)| EntitySnapshot {
                id,
                current_hp: entity.health.current_hp(),
                maximum_hp: entity.health.maximum_hp(),
                position: entity.position,
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    pub(crate) fn spawn(
        &mut self,
        health: Health,
        position: WorldPosition,
    ) -> Result<EntityId, EntityIdOverflow> {
        if self.ids_exhausted {
            return Err(EntityIdOverflow);
        }

        let id = EntityId(self.next_entity_id);
        if let Some(next_id) = self.next_entity_id.checked_add(1) {
            self.next_entity_id = next_id;
        } else {
            self.ids_exhausted = true;
        }
        self.entities.insert(id, Entity { health, position });
        Ok(id)
    }

    pub(crate) fn despawn(&mut self, id: EntityId) -> bool {
        self.entities.remove(&id).is_some()
    }

    pub(crate) fn health_mut(&mut self, id: EntityId) -> Option<&mut Health> {
        self.entities.get_mut(&id).map(|entity| &mut entity.health)
    }

    pub(crate) fn set_position(&mut self, id: EntityId, position: WorldPosition) {
        self.entities
            .get_mut(&id)
            .expect("position updates are validated before application")
            .position = position;
    }
}

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maximum_id_can_be_allocated_once_then_overflow_is_reported() {
        let mut world = WorldState::new();
        world.next_entity_id = u64::MAX;

        assert_eq!(
            world.spawn(Health::new(1, 1), WorldPosition::ZERO).unwrap(),
            EntityId::from_raw(u64::MAX)
        );
        assert_eq!(
            world.spawn(Health::new(1, 1), WorldPosition::ZERO),
            Err(EntityIdOverflow)
        );
        assert_eq!(world.len(), 1);
    }
}
