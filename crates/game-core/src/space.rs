use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{EntityId, WorldPosition};

/// Result of the engine-owned line-of-sight query for a pair of positions.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum LineOfSight {
    Clear,
    Blocked,
    NotQueried,
}

/// Pair-specific raycast results freshly collected for one combat tick.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GroundPositionQuery {
    actor: EntityId,
    position: WorldPosition,
    valid_ground: bool,
    line_of_sight: LineOfSight,
}

/// Terrain facts sampled by the engine for an actor's current position.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TerrainAttributes {
    water: bool,
}

impl TerrainAttributes {
    pub const fn new(water: bool) -> Self {
        Self { water }
    }

    pub const fn water(self) -> bool {
        self.water
    }
}

/// A fresh terrain-attribute sample tied to one actor and position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TerrainAttributesQuery {
    actor: EntityId,
    position: WorldPosition,
    attributes: TerrainAttributes,
}

impl TerrainAttributesQuery {
    pub const fn new(
        actor: EntityId,
        position: WorldPosition,
        attributes: TerrainAttributes,
    ) -> Self {
        Self {
            actor,
            position,
            attributes,
        }
    }

    pub const fn actor(self) -> EntityId {
        self.actor
    }

    pub const fn position(self) -> WorldPosition {
        self.position
    }

    pub const fn attributes(self) -> TerrainAttributes {
        self.attributes
    }
}

impl GroundPositionQuery {
    pub const fn new(
        actor: EntityId,
        position: WorldPosition,
        valid_ground: bool,
        line_of_sight: LineOfSight,
    ) -> Self {
        Self {
            actor,
            position,
            valid_ground,
            line_of_sight,
        }
    }

    pub const fn actor(self) -> EntityId {
        self.actor
    }
    pub const fn position(self) -> WorldPosition {
        self.position
    }
    pub const fn valid_ground(self) -> bool {
        self.valid_ground
    }
    pub const fn line_of_sight(self) -> LineOfSight {
        self.line_of_sight
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LineOfSightResults {
    pairs: BTreeMap<(EntityId, EntityId), LineOfSight>,
    ground_positions: Vec<GroundPositionQuery>,
    terrain_attributes: Vec<TerrainAttributesQuery>,
}

/// Generic candidate destinations requested from a navigation adapter.
#[derive(Clone, Debug, PartialEq)]
pub struct NpcSpatialQuery {
    actor: EntityId,
    target: EntityId,
    candidates: Vec<WorldPosition>,
    requires_candidates: bool,
}

impl NpcSpatialQuery {
    pub(crate) fn new(
        actor: EntityId,
        target: EntityId,
        candidates: Vec<WorldPosition>,
        requires_candidates: bool,
    ) -> Self {
        Self {
            actor,
            target,
            candidates,
            requires_candidates,
        }
    }

    pub const fn actor(&self) -> EntityId {
        self.actor
    }

    pub const fn target(&self) -> EntityId {
        self.target
    }

    pub fn candidates(&self) -> &[WorldPosition] {
        &self.candidates
    }

    pub const fn requires_candidates(&self) -> bool {
        self.requires_candidates
    }
}

/// Navigation and candidate-to-target LOS facts for one proposed destination.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcSpatialCandidate {
    position: WorldPosition,
    reachable: bool,
    path_distance_m: f64,
    line_of_sight: LineOfSight,
}

impl NpcSpatialCandidate {
    pub const fn new(
        position: WorldPosition,
        reachable: bool,
        path_distance_m: f64,
        line_of_sight: LineOfSight,
    ) -> Self {
        Self {
            position,
            reachable,
            path_distance_m,
            line_of_sight,
        }
    }

    pub const fn position(self) -> WorldPosition {
        self.position
    }

    pub const fn reachable(self) -> bool {
        self.reachable
    }

    pub const fn path_distance_m(self) -> f64 {
        self.path_distance_m
    }

    pub const fn line_of_sight(self) -> LineOfSight {
        self.line_of_sight
    }
}

/// Per-tick spatial facts indexed by NPC and hostile target.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NpcSpatialSnapshot {
    candidates: BTreeMap<(EntityId, EntityId), Vec<NpcSpatialCandidate>>,
    allow_generated_candidate_fallback: bool,
}

impl NpcSpatialSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    /// Enables synthetic clear-LOS candidates for an explicitly simplified adapter.
    pub fn with_generated_candidate_fallback() -> Self {
        Self {
            allow_generated_candidate_fallback: true,
            ..Self::default()
        }
    }

    pub fn set_candidates(
        &mut self,
        actor: EntityId,
        target: EntityId,
        candidates: Vec<NpcSpatialCandidate>,
    ) {
        self.candidates.insert((actor, target), candidates);
    }

    pub fn candidates(&self, actor: EntityId, target: EntityId) -> &[NpcSpatialCandidate] {
        self.candidates
            .get(&(actor, target))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn contains(&self, actor: EntityId, target: EntityId) -> bool {
        self.candidates.contains_key(&(actor, target))
    }

    pub const fn allows_generated_candidate_fallback(&self) -> bool {
        self.allow_generated_candidate_fallback
    }
}

pub(crate) fn sample_npc_destinations(
    target_position: WorldPosition,
    minimum_range_m: u16,
    preferred_range_m: u16,
    maximum_range_m: u16,
) -> Vec<WorldPosition> {
    let mut radii = vec![minimum_range_m, preferred_range_m, maximum_range_m];
    radii.sort_unstable();
    radii.dedup();
    let mut candidates = Vec::with_capacity(radii.len() * 8);
    for radius in radii {
        for index in 0..8 {
            let angle = f64::from(index) * std::f64::consts::TAU / 8.0;
            candidates.push(
                WorldPosition::try_new(
                    target_position.x() + angle.sin() as f32 * f32::from(radius),
                    target_position.y(),
                    target_position.z() + angle.cos() as f32 * f32::from(radius),
                )
                .expect("bounded spatial samples remain finite"),
            );
        }
    }
    candidates
}

impl LineOfSightResults {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, source: EntityId, target: EntityId, result: LineOfSight) {
        if result == LineOfSight::NotQueried {
            self.pairs.remove(&(source, target));
        } else {
            self.pairs.insert((source, target), result);
        }
    }

    pub fn clear(&mut self, source: EntityId, target: EntityId) {
        self.set(source, target, LineOfSight::Clear);
    }

    pub fn block(&mut self, source: EntityId, target: EntityId) {
        self.set(source, target, LineOfSight::Blocked);
    }

    pub fn get(&self, source: EntityId, target: EntityId) -> Option<LineOfSight> {
        self.pairs.get(&(source, target)).copied()
    }

    /// Records current engine facts for one typed ground-position request. The adapter must
    /// refresh this fact for the same fixed tick that consumes the request.
    pub fn set_ground_position(
        &mut self,
        actor: EntityId,
        position: WorldPosition,
        valid_ground: bool,
        line_of_sight: LineOfSight,
    ) {
        self.ground_positions
            .retain(|entry| entry.actor != actor || entry.position != position);
        self.ground_positions.push(GroundPositionQuery::new(
            actor,
            position,
            valid_ground,
            line_of_sight,
        ));
    }

    pub fn ground_position(
        &self,
        actor: EntityId,
        position: WorldPosition,
    ) -> Option<GroundPositionQuery> {
        self.ground_positions
            .iter()
            .copied()
            .find(|entry| entry.actor == actor && entry.position == position)
    }

    pub fn ground_positions_for(&self, actor: EntityId) -> Vec<GroundPositionQuery> {
        self.ground_positions
            .iter()
            .copied()
            .filter(|entry| entry.actor == actor)
            .collect()
    }

    /// Records a terrain sample for this tick. The sample is consumed only for its exact actor
    /// position, so an absent or stale adapter result cannot satisfy a terrain requirement.
    pub fn set_terrain_attributes(
        &mut self,
        actor: EntityId,
        position: WorldPosition,
        attributes: TerrainAttributes,
    ) {
        self.terrain_attributes
            .retain(|entry| entry.actor != actor || entry.position != position);
        self.terrain_attributes
            .push(TerrainAttributesQuery::new(actor, position, attributes));
    }

    pub fn terrain_attributes(
        &self,
        actor: EntityId,
        position: WorldPosition,
    ) -> Option<TerrainAttributes> {
        self.terrain_attributes
            .iter()
            .find(|entry| entry.actor == actor && entry.position == position)
            .map(|entry| entry.attributes)
    }
}

/// Engine-independent boundary implemented by a physics or test adapter.
pub trait SpaceQuery {
    fn line_of_sight(&self, from: WorldPosition, to: WorldPosition) -> bool;
}

/// Spatial facts needed by later target-selection rules.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialQueryResult {
    distance_m: f64,
    within_range: bool,
    line_of_sight: LineOfSight,
}

impl SpatialQueryResult {
    pub const fn distance_m(self) -> f64 {
        self.distance_m
    }

    pub const fn within_range(self) -> bool {
        self.within_range
    }

    pub const fn line_of_sight(self) -> LineOfSight {
        self.line_of_sight
    }

    pub const fn can_target(self) -> bool {
        self.within_range && matches!(self.line_of_sight, LineOfSight::Clear)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpatialQueryError {
    UnknownEntity(EntityId),
    InvalidRange,
}

impl std::fmt::Display for SpatialQueryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownEntity(id) => {
                write!(formatter, "entity {} is not live", id.as_u64())
            }
            Self::InvalidRange => {
                formatter.write_str("spatial query range must be finite and non-negative")
            }
        }
    }
}

impl std::error::Error for SpatialQueryError {}

pub(crate) fn evaluate_target_space<Q: SpaceQuery>(
    from: WorldPosition,
    to: WorldPosition,
    max_distance_m: f64,
    query: &Q,
) -> SpatialQueryResult {
    let distance_m = from.distance_to(to);
    let within_range = distance_m <= max_distance_m;
    let line_of_sight = if !within_range {
        LineOfSight::NotQueried
    } else if query.line_of_sight(from, to) {
        LineOfSight::Clear
    } else {
        LineOfSight::Blocked
    };
    SpatialQueryResult {
        distance_m,
        within_range,
        line_of_sight,
    }
}
