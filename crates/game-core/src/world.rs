use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{Health, Mana, WorldPosition};

/// A stable campaign identity independent of gameplay RNG and runtime entity handles.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Hash)]
#[serde(transparent)]
pub struct CampaignId(String);

impl CampaignId {
    pub const fn default_value() -> &'static str {
        "00000000000000000000000000000001"
    }

    pub fn parse(value: impl Into<String>) -> Option<Self> {
        let value = value.into();
        (value.len() == 32
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
        .then_some(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for CampaignId {
    fn default() -> Self {
        Self(Self::default_value().to_owned())
    }
}

impl<'de> Deserialize<'de> for CampaignId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).ok_or_else(|| serde::de::Error::custom("invalid campaign id"))
    }
}

/// An entity handle unique within one simulation run.
///
/// Entity IDs are monotonic handles, not persistent identifiers. They begin at
/// one and are never reused after an entity is removed.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize, Hash)]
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

/// A stable character identity that is independent of a simulation's EntityId.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize, Hash)]
pub struct CharacterId(u64);

impl CharacterId {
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
    mana: Mana,
    faction: Faction,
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

    pub const fn mana(self) -> Mana {
        self.mana
    }

    pub const fn faction(self) -> Faction {
        self.faction
    }

    pub const fn is_alive(self) -> bool {
        self.current_hp > 0
    }

    pub const fn position(self) -> WorldPosition {
        self.position
    }
}

/// The two combat sides used by the initial skill rules.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Faction {
    Ally,
    Enemy,
}

impl Faction {
    pub const fn is_friendly_to(self, other: Self) -> bool {
        matches!(
            (self, other),
            (Self::Ally, Self::Ally) | (Self::Enemy, Self::Enemy)
        )
    }

    pub const fn is_hostile_to(self, other: Self) -> bool {
        !self.is_friendly_to(other)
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

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct Entity {
    health: Health,
    mana: Mana,
    faction: Faction,
    position: WorldPosition,
}

/// The canonical, engine-independent collection of live entities.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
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
            mana: entity.mana,
            faction: entity.faction,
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
                mana: entity.mana,
                faction: entity.faction,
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

    pub(crate) fn save_state_is_valid(&self) -> bool {
        let Some(maximum_id) = self.entities.keys().map(|id| id.0).max() else {
            return if self.ids_exhausted {
                self.next_entity_id == u64::MAX
            } else {
                self.next_entity_id > 0
            };
        };
        if self.entities.iter().any(|(id, entity)| {
            id.0 == 0
                || !entity.health.is_valid()
                || !entity.mana.is_valid()
                || !entity.position.is_finite()
        }) {
            return false;
        }
        if self.ids_exhausted {
            self.next_entity_id == u64::MAX && maximum_id == u64::MAX
        } else {
            self.next_entity_id > maximum_id
        }
    }

    pub(crate) fn spawn(
        &mut self,
        health: Health,
        mana: Mana,
        faction: Faction,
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
        self.entities.insert(
            id,
            Entity {
                health,
                mana,
                faction,
                position,
            },
        );
        Ok(id)
    }

    pub(crate) fn despawn(&mut self, id: EntityId) -> bool {
        self.entities.remove(&id).is_some()
    }

    pub(crate) fn health_mut(&mut self, id: EntityId) -> Option<&mut Health> {
        self.entities.get_mut(&id).map(|entity| &mut entity.health)
    }

    pub(crate) fn mana_mut(&mut self, id: EntityId) -> Option<&mut Mana> {
        self.entities.get_mut(&id).map(|entity| &mut entity.mana)
    }

    pub(crate) fn set_maximum_resources(&mut self, id: EntityId, maximum_hp: u32, maximum_mp: u32) {
        if let Some(entity) = self.entities.get_mut(&id) {
            entity.health.set_maximum(maximum_hp);
            entity.mana.set_maximum(maximum_mp);
        }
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
            world
                .spawn(
                    Health::new(1, 1),
                    Mana::default(),
                    Faction::Ally,
                    WorldPosition::ZERO
                )
                .unwrap(),
            EntityId::from_raw(u64::MAX)
        );
        assert_eq!(
            world.spawn(
                Health::new(1, 1),
                Mana::default(),
                Faction::Ally,
                WorldPosition::ZERO
            ),
            Err(EntityIdOverflow)
        );
        assert_eq!(world.len(), 1);
    }
}
