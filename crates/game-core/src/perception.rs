use crate::{EntityId, EntitySnapshot, WorldState};

/// Provisional awareness level retained independently for each live observer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SenseLevel {
    Untrained,
    LifeSense,
    Precise,
}

impl SenseLevel {
    pub const fn next(self) -> Self {
        match self {
            Self::Untrained => Self::LifeSense,
            Self::LifeSense | Self::Precise => Self::Precise,
        }
    }
}

/// Coarse condition hint available before exact HP is unlocked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HealthCondition {
    Healthy,
    Wounded,
    Critical,
}

/// The only HP detail included for one target in an observer's view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HealthObservation {
    Qualitative(HealthCondition),
    Percentage { rounded_percent: u8 },
    Exact { current_hp: u32, maximum_hp: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PerceivedEntity {
    id: EntityId,
    health: HealthObservation,
}

impl PerceivedEntity {
    pub const fn id(self) -> EntityId {
        self.id
    }

    pub const fn health(self) -> HealthObservation {
        self.health
    }

    pub(crate) fn from_snapshot(
        observer: EntityId,
        sense_level: SenseLevel,
        entity: EntitySnapshot,
    ) -> Self {
        Self {
            id: entity.id(),
            health: observe_health(observer, sense_level, entity),
        }
    }
}

/// HP-only observer-facing projection of the current live world.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerceptionView {
    observer: EntityId,
    sense_level: SenseLevel,
    entities: Vec<PerceivedEntity>,
}

impl PerceptionView {
    pub const fn observer(&self) -> EntityId {
        self.observer
    }

    pub const fn sense_level(&self) -> SenseLevel {
        self.sense_level
    }

    pub fn entities(&self) -> &[PerceivedEntity] {
        &self.entities
    }

    pub fn entity(&self, id: EntityId) -> Option<&PerceivedEntity> {
        self.entities.iter().find(|entity| entity.id == id)
    }

    pub(crate) fn from_world(
        observer: EntityId,
        sense_level: SenseLevel,
        world: &WorldState,
    ) -> Self {
        let entities = world
            .entities()
            .into_iter()
            .map(|entity| PerceivedEntity::from_snapshot(observer, sense_level, entity))
            .collect();
        Self {
            observer,
            sense_level,
            entities,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PerceivedEventKind {
    Damaged,
    Healed,
}

/// Observer-safe projection of one internal HP change event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PerceivedEvent {
    pub(crate) target: EntityId,
    pub(crate) kind: PerceivedEventKind,
    pub(crate) amount: Option<u32>,
}

impl PerceivedEvent {
    pub const fn target(self) -> EntityId {
        self.target
    }

    pub const fn kind(self) -> PerceivedEventKind {
        self.kind
    }

    /// The applied HP amount when allowed by this observer's information level.
    pub const fn amount(self) -> Option<u32> {
        self.amount
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PerceptionError {
    UnknownObserver(EntityId),
    UnknownTarget(EntityId),
}

impl std::fmt::Display for PerceptionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownObserver(id) => {
                write!(formatter, "observer entity {} is not live", id.as_u64())
            }
            Self::UnknownTarget(id) => {
                write!(formatter, "target entity {} is not live", id.as_u64())
            }
        }
    }
}

impl std::error::Error for PerceptionError {}

fn observe_health(
    observer: EntityId,
    sense_level: SenseLevel,
    entity: EntitySnapshot,
) -> HealthObservation {
    let current = entity.current_hp();
    let maximum = entity.maximum_hp();
    if entity.id() == observer || sense_level == SenseLevel::Precise {
        return HealthObservation::Exact {
            current_hp: current,
            maximum_hp: maximum,
        };
    }

    match sense_level {
        SenseLevel::Untrained => HealthObservation::Qualitative(health_condition(current, maximum)),
        SenseLevel::LifeSense => HealthObservation::Percentage {
            rounded_percent: rounded_percentage(current, maximum),
        },
        SenseLevel::Precise => unreachable!("precise observations returned above"),
    }
}

fn health_condition(current: u32, maximum: u32) -> HealthCondition {
    if maximum == 0 || u64::from(current) * 3 <= u64::from(maximum) {
        HealthCondition::Critical
    } else if u64::from(current) * 3 <= u64::from(maximum) * 2 {
        HealthCondition::Wounded
    } else {
        HealthCondition::Healthy
    }
}

fn rounded_percentage(current: u32, maximum: u32) -> u8 {
    if maximum == 0 {
        return 0;
    }
    let numerator = u64::from(current) * 100 + u64::from(maximum) / 2;
    (numerator / u64::from(maximum)).min(100) as u8
}
