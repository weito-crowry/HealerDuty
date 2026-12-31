use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::{EntityId, Faction, WorldPosition};

use super::world_transfer::MapDestination;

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
    #[serde(default)]
    warp_portal: Option<WarpPortalRuntime>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WarpPortalRuntime {
    skill_rank: u8,
    destination: MapDestination,
    opens_at_tick: u64,
    #[serde(default)]
    remaining_entries: u8,
    #[serde(default)]
    entry_disabled: bool,
    #[serde(default)]
    entered_actors: BTreeSet<EntityId>,
}

impl WarpPortalRuntime {
    pub(crate) const fn skill_rank(&self) -> u8 {
        self.skill_rank
    }

    pub(crate) fn destination(&self) -> &MapDestination {
        &self.destination
    }

    pub(crate) const fn opens_at_tick(&self) -> u64 {
        self.opens_at_tick
    }

    pub(crate) fn entered_actors(&self) -> &BTreeSet<EntityId> {
        &self.entered_actors
    }

    pub(crate) const fn remaining_entries(&self) -> u8 {
        self.remaining_entries
    }

    pub(crate) const fn entry_disabled(&self) -> bool {
        self.entry_disabled
    }

    pub(crate) fn set_entered_actors(&mut self, actors: BTreeSet<EntityId>) {
        self.entered_actors = actors;
    }

    pub(crate) fn set_entry_state(&mut self, remaining_entries: u8, entry_disabled: bool) {
        self.remaining_entries = remaining_entries;
        self.entry_disabled = entry_disabled;
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WarpPortalProjection {
    skill_rank: u8,
    destination_map_id: String,
    destination: WorldPosition,
    opens_at_tick: u64,
    expires_at_tick: u64,
    remaining_entries: u8,
    active: bool,
}

impl WarpPortalProjection {
    pub const fn skill_rank(&self) -> u8 {
        self.skill_rank
    }

    pub fn destination_map_id(&self) -> &str {
        &self.destination_map_id
    }

    pub const fn destination(&self) -> WorldPosition {
        self.destination
    }

    pub const fn opens_at_tick(&self) -> u64 {
        self.opens_at_tick
    }

    pub const fn expires_at_tick(&self) -> u64 {
        self.expires_at_tick
    }

    pub const fn remaining_entries(&self) -> u8 {
        self.remaining_entries
    }

    pub const fn active(&self) -> bool {
        self.active
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroundUnitProjection {
    id: GroundUnitId,
    owner: EntityId,
    skill_id: String,
    position: WorldPosition,
    layout: u8,
    expires_at_tick: u64,
    warp_portal: Option<WarpPortalProjection>,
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

    pub fn warp_portal(&self) -> Option<&WarpPortalProjection> {
        self.warp_portal.as_ref()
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
            warp_portal: None,
        }
    }

    pub(crate) fn new_warp_portal(
        id: GroundUnitId,
        owner: EntityId,
        owner_faction: Faction,
        position: WorldPosition,
        expires_at_tick: u64,
        skill_rank: u8,
        destination: MapDestination,
        opens_at_tick: u64,
    ) -> Self {
        Self {
            id,
            owner,
            owner_faction,
            skill_id: "al_warp".to_owned(),
            position,
            layout: 0,
            expires_at_tick,
            warp_portal: Some(WarpPortalRuntime {
                skill_rank,
                destination,
                opens_at_tick,
                remaining_entries: skill_rank.saturating_add(6),
                entry_disabled: false,
                entered_actors: BTreeSet::new(),
            }),
        }
    }

    pub(crate) fn project(&self, current_tick: u64) -> GroundUnitProjection {
        GroundUnitProjection {
            id: self.id,
            owner: self.owner,
            skill_id: self.skill_id.clone(),
            position: self.position,
            layout: self.layout,
            expires_at_tick: self.expires_at_tick,
            warp_portal: self
                .warp_portal
                .as_ref()
                .map(|portal| WarpPortalProjection {
                    skill_rank: portal.skill_rank,
                    destination_map_id: portal.destination.map_id().to_owned(),
                    destination: portal.destination.position(),
                    opens_at_tick: portal.opens_at_tick,
                    expires_at_tick: self.expires_at_tick,
                    remaining_entries: portal.remaining_entries,
                    active: current_tick >= portal.opens_at_tick,
                }),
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

    pub(crate) fn warp_portal(&self) -> Option<&WarpPortalRuntime> {
        self.warp_portal.as_ref()
    }

    pub(crate) fn warp_portal_mut(&mut self) -> Option<&mut WarpPortalRuntime> {
        self.warp_portal.as_mut()
    }
}

pub(crate) fn ground_unit_contains(
    center: WorldPosition,
    layout: u8,
    target: Option<WorldPosition>,
) -> bool {
    let Some(target) = target else {
        return false;
    };
    let half_width = f64::from(layout.saturating_mul(2).saturating_add(1)) * 0.5;
    let dx = f64::from(target.x() - center.x()).abs();
    let dz = f64::from(target.z() - center.z()).abs();
    dx < half_width && dz < half_width
}
