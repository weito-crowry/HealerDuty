use crate::EntityId;
use serde::{Deserialize, Serialize};

/// Coordinates in metres, with Godot's X-right/Y-up/-Z-forward axes and a
/// character-foot origin.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct WorldPosition {
    x: f32,
    y: f32,
    z: f32,
}

// Values can only be created through `try_new` or the finite ZERO constant.
// Thus the IEEE NaN case that would violate Eq cannot enter this type.
impl Eq for WorldPosition {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoordinateAxis {
    X,
    Y,
    Z,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorldPositionError {
    NonFiniteCoordinate(CoordinateAxis),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PositionCommitError {
    UnknownEntity(EntityId),
    DuplicateEntity(EntityId),
}

impl std::fmt::Display for PositionCommitError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownEntity(id) => {
                write!(formatter, "entity {} is not live", id.as_u64())
            }
            Self::DuplicateEntity(id) => {
                write!(
                    formatter,
                    "entity {} appears more than once in a position commit",
                    id.as_u64()
                )
            }
        }
    }
}

impl std::error::Error for PositionCommitError {}

impl std::fmt::Display for WorldPositionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFiniteCoordinate(axis) => {
                write!(
                    formatter,
                    "world position {axis:?} coordinate must be finite"
                )
            }
        }
    }
}

impl std::error::Error for WorldPositionError {}

impl WorldPosition {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub(crate) fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn try_new(x: f32, y: f32, z: f32) -> Result<Self, WorldPositionError> {
        for (axis, value) in [
            (CoordinateAxis::X, x),
            (CoordinateAxis::Y, y),
            (CoordinateAxis::Z, z),
        ] {
            if !value.is_finite() {
                return Err(WorldPositionError::NonFiniteCoordinate(axis));
            }
        }
        Ok(Self { x, y, z })
    }

    pub const fn x(self) -> f32 {
        self.x
    }

    pub const fn y(self) -> f32 {
        self.y
    }

    pub const fn z(self) -> f32 {
        self.z
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = f64::from(self.x) - f64::from(other.x);
        let dy = f64::from(self.y) - f64::from(other.y);
        let dz = f64::from(self.z) - f64::from(other.z);
        dx.hypot(dy).hypot(dz)
    }
}
