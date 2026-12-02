use std::collections::BTreeMap;

use crate::{EntityId, WorldPosition};

/// Result of the engine-owned line-of-sight query for a pair of positions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineOfSight {
    Clear,
    Blocked,
    NotQueried,
}

/// Pair-specific raycast results freshly collected for one combat tick.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LineOfSightResults {
    pairs: BTreeMap<(EntityId, EntityId), LineOfSight>,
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
