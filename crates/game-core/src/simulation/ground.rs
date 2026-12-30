use serde::{Deserialize, Serialize};

use crate::{EntityId, Faction, WorldPosition};

/// Stable simulation identity for one placed ground unit.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct GroundUnitId(u64);

impl GroundUnitId {
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    pub(crate) const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GroundUnit {
    id: GroundUnitId,
    owner: EntityId,
    owner_faction: Faction,
    skill_id: String,
    position: WorldPosition,
    layout: u8,
    expires_at_tick: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroundUnitProjection {
    id: GroundUnitId,
    owner: EntityId,
    skill_id: String,
    position: WorldPosition,
    layout: u8,
    expires_at_tick: u64,
}

impl GroundUnitProjection {
    pub const fn id(&self) -> GroundUnitId {
        self.id
    }

    pub const fn owner(&self) -> EntityId {
        self.owner
    }

    pub fn skill_id(&self) -> &str {
        &self.skill_id
    }

    pub const fn position(&self) -> WorldPosition {
        self.position
    }

    pub const fn layout(&self) -> u8 {
        self.layout
    }

    pub const fn expires_at_tick(&self) -> u64 {
        self.expires_at_tick
    }
}

impl GroundUnit {
    pub(crate) fn new(
        id: GroundUnitId,
        owner: EntityId,
        owner_faction: Faction,
        skill_id: String,
        position: WorldPosition,
        layout: u8,
        expires_at_tick: u64,
    ) -> Self {
        Self {
            id,
            owner,
            owner_faction,
            skill_id,
            position,
            layout,
            expires_at_tick,
        }
    }

    pub(crate) fn project(&self) -> GroundUnitProjection {
        GroundUnitProjection {
            id: self.id,
            owner: self.owner,
            skill_id: self.skill_id.clone(),
            position: self.position,
            layout: self.layout,
            expires_at_tick: self.expires_at_tick,
        }
    }

    pub(crate) const fn id(&self) -> GroundUnitId {
        self.id
    }

    pub(crate) const fn owner(&self) -> EntityId {
        self.owner
    }

    pub(crate) const fn owner_faction(&self) -> Faction {
        self.owner_faction
    }

    pub(crate) fn skill_id(&self) -> &str {
        &self.skill_id
    }

    pub(crate) const fn position(&self) -> WorldPosition {
        self.position
    }

    pub(crate) const fn layout(&self) -> u8 {
        self.layout
    }

    pub(crate) const fn expires_at_tick(&self) -> u64 {
        self.expires_at_tick
    }
}
