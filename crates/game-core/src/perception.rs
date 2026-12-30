use std::collections::BTreeSet;

use serde::Deserialize;

use crate::simulation::StatusObservation;
use crate::{EntityId, EntitySnapshot, Faction, Mana, StatusClassification};

/// Provisional awareness level retained independently for each live observer.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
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

/// Independent observer permission for non-HP perception axes.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservationTier {
    None,
    Basic,
    Precise,
}

impl ObservationTier {
    pub const fn next(self) -> Self {
        match self {
            Self::None => Self::Basic,
            Self::Basic | Self::Precise => Self::Precise,
        }
    }
}

/// A perception axis whose permission is independent of the legacy HP sense level.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerceptionAxis {
    Hp,
    Mana,
    Statuses,
    Threat,
    Telegraph,
}

/// Current settings for one observer. HP remains represented by the legacy `SenseLevel`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PerceptionSettings {
    sense_level: SenseLevel,
    mana: ObservationTier,
    statuses: ObservationTier,
    threat: ObservationTier,
    telegraph: ObservationTier,
}

impl PerceptionSettings {
    pub const fn sense_level(self) -> SenseLevel {
        self.sense_level
    }

    pub const fn tier(self, axis: PerceptionAxis) -> ObservationTier {
        match axis {
            PerceptionAxis::Hp => match self.sense_level {
                SenseLevel::Untrained => ObservationTier::None,
                SenseLevel::LifeSense => ObservationTier::Basic,
                SenseLevel::Precise => ObservationTier::Precise,
            },
            PerceptionAxis::Mana => self.mana,
            PerceptionAxis::Statuses => self.statuses,
            PerceptionAxis::Threat => self.threat,
            PerceptionAxis::Telegraph => self.telegraph,
        }
    }

    pub(crate) const fn with_sense_level(self, sense_level: SenseLevel) -> Self {
        Self {
            sense_level,
            ..self
        }
    }

    pub(crate) const fn with_tier(self, axis: PerceptionAxis, tier: ObservationTier) -> Self {
        match axis {
            PerceptionAxis::Hp => Self {
                sense_level: match tier {
                    ObservationTier::None => SenseLevel::Untrained,
                    ObservationTier::Basic => SenseLevel::LifeSense,
                    ObservationTier::Precise => SenseLevel::Precise,
                },
                ..self
            },
            PerceptionAxis::Mana => Self { mana: tier, ..self },
            PerceptionAxis::Statuses => Self {
                statuses: tier,
                ..self
            },
            PerceptionAxis::Threat => Self {
                threat: tier,
                ..self
            },
            PerceptionAxis::Telegraph => Self {
                telegraph: tier,
                ..self
            },
        }
    }
}

impl Default for PerceptionSettings {
    fn default() -> Self {
        Self {
            sense_level: SenseLevel::Untrained,
            mana: ObservationTier::None,
            statuses: ObservationTier::None,
            threat: ObservationTier::None,
            telegraph: ObservationTier::None,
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

/// Exact MP exposed to its owner or to an observer with precise mana perception.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ManaObservation {
    current_mp: u32,
    maximum_mp: u32,
}

impl ManaObservation {
    pub const fn current_mp(self) -> u32 {
        self.current_mp
    }

    pub const fn maximum_mp(self) -> u32 {
        self.maximum_mp
    }
}

/// One status row that already obeys this observer's status tier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerceivedStatus {
    id: String,
    display_name: String,
    description: Option<String>,
    classification: StatusClassification,
    remaining_ticks: Option<u64>,
    permanent: Option<bool>,
    stacks: Option<u8>,
    remaining_shield: Option<u64>,
}

impl PerceivedStatus {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub const fn classification(&self) -> StatusClassification {
        self.classification
    }

    pub const fn remaining_ticks(&self) -> Option<u64> {
        self.remaining_ticks
    }

    pub const fn permanent(&self) -> Option<bool> {
        self.permanent
    }

    pub const fn stacks(&self) -> Option<u8> {
        self.stacks
    }

    pub const fn remaining_shield(&self) -> Option<u64> {
        self.remaining_shield
    }

    fn from_observation(observation: &StatusObservation, precise: bool) -> Self {
        Self {
            id: observation.id().to_owned(),
            display_name: observation.display_name().to_owned(),
            description: precise
                .then(|| observation.description().map(str::to_owned))
                .flatten(),
            classification: observation.classification(),
            remaining_ticks: precise.then_some(observation.remaining_ticks()),
            permanent: precise.then_some(observation.permanent()),
            stacks: precise.then_some(observation.stacks()),
            remaining_shield: precise.then_some(observation.remaining_shield()).flatten(),
        }
    }
}

/// A target's rank among the live hostile candidates of an observed threat owner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ThreatRank {
    rank: usize,
    target: EntityId,
    threat: Option<u64>,
}

impl ThreatRank {
    pub const fn rank(self) -> usize {
        self.rank
    }

    pub const fn target(self) -> EntityId {
        self.target
    }

    /// Exact threat is present only for a precise threat observer.
    pub const fn threat(self) -> Option<u64> {
        self.threat
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerceivedEntity {
    id: EntityId,
    health: HealthObservation,
    faction: Faction,
    alive: bool,
    mana: Option<ManaObservation>,
    mana_percentage: Option<u8>,
    status_present: bool,
    statuses: Vec<PerceivedStatus>,
    attention_target: Option<EntityId>,
    threat_ranks: Vec<ThreatRank>,
}

impl PerceivedEntity {
    pub const fn id(&self) -> EntityId {
        self.id
    }

    pub const fn health(&self) -> HealthObservation {
        self.health
    }

    pub const fn faction(&self) -> Faction {
        self.faction
    }

    pub const fn is_alive(&self) -> bool {
        self.alive
    }

    pub const fn mana(&self) -> Option<ManaObservation> {
        self.mana
    }

    /// A rounded whole-percent bar available only at the basic MP tier.
    pub const fn mana_percentage(&self) -> Option<u8> {
        self.mana_percentage
    }

    pub const fn has_statuses(&self) -> bool {
        self.status_present
    }

    pub fn statuses(&self) -> &[PerceivedStatus] {
        &self.statuses
    }

    /// Current attention target stays visible as a qualitative combat signal at every tier.
    pub const fn attention_target(&self) -> Option<EntityId> {
        self.attention_target
    }

    pub fn threat_ranks(&self) -> &[ThreatRank] {
        &self.threat_ranks
    }

    pub(crate) fn from_snapshot(
        observer: EntityId,
        settings: PerceptionSettings,
        entity: EntitySnapshot,
        statuses: &[StatusObservation],
        attention_target: Option<EntityId>,
        threat_table: &[(EntityId, u64)],
    ) -> Self {
        let status_tier = settings.tier(PerceptionAxis::Statuses);
        let status_present = !statuses.is_empty();
        let mut perceived_statuses = Vec::new();
        let show_details = entity.id() == observer || status_tier == ObservationTier::Precise;
        if entity.id() == observer || status_tier != ObservationTier::None {
            let mut seen = BTreeSet::new();
            for status in statuses {
                if status_tier == ObservationTier::Basic
                    && entity.id() != observer
                    && !seen.insert(status.id())
                {
                    continue;
                }
                perceived_statuses.push(PerceivedStatus::from_observation(status, show_details));
            }
        }

        let mana: Mana = entity.mana();
        let own_entity = entity.id() == observer;
        let mana_tier = settings.tier(PerceptionAxis::Mana);
        let exact_mana = own_entity || mana_tier == ObservationTier::Precise;
        let mana_percentage = (!own_entity && mana_tier == ObservationTier::Basic)
            .then(|| rounded_percentage(mana.current_mp(), mana.maximum_mp()));
        let threat_tier = settings.tier(PerceptionAxis::Threat);
        let threat_ranks = if threat_tier == ObservationTier::None {
            Vec::new()
        } else {
            threat_table
                .iter()
                .enumerate()
                .map(|(index, (target, value))| ThreatRank {
                    rank: index + 1,
                    target: *target,
                    threat: (threat_tier == ObservationTier::Precise).then_some(*value),
                })
                .collect()
        };

        Self {
            id: entity.id(),
            health: observe_health(observer, settings.sense_level(), entity),
            faction: entity.faction(),
            alive: entity.is_alive(),
            mana: exact_mana.then(|| ManaObservation {
                current_mp: mana.current_mp(),
                maximum_mp: mana.maximum_mp(),
            }),
            mana_percentage,
            status_present,
            statuses: perceived_statuses,
            attention_target,
            threat_ranks,
        }
    }
}

/// Observer-facing projection of the current live world.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerceptionView {
    observer: EntityId,
    settings: PerceptionSettings,
    entities: Vec<PerceivedEntity>,
    self_statuses: Vec<StatusObservation>,
}

impl PerceptionView {
    pub const fn observer(&self) -> EntityId {
        self.observer
    }

    pub const fn sense_level(&self) -> SenseLevel {
        self.settings.sense_level()
    }

    pub const fn settings(&self) -> PerceptionSettings {
        self.settings
    }

    pub fn entities(&self) -> &[PerceivedEntity] {
        &self.entities
    }

    pub fn entity(&self, id: EntityId) -> Option<&PerceivedEntity> {
        self.entities.iter().find(|entity| entity.id == id)
    }

    pub fn self_statuses(&self) -> &[StatusObservation] {
        &self.self_statuses
    }

    pub(crate) fn new(
        observer: EntityId,
        settings: PerceptionSettings,
        entities: Vec<PerceivedEntity>,
        self_statuses: Vec<StatusObservation>,
    ) -> Self {
        Self {
            observer,
            settings,
            entities,
            self_statuses,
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
    pub(crate) requested: Option<u32>,
    pub(crate) effective: Option<u32>,
    pub(crate) overheal: Option<u32>,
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
        self.effective
    }

    pub const fn requested_amount(self) -> Option<u32> {
        self.requested
    }

    pub const fn effective_amount(self) -> Option<u32> {
        self.effective
    }

    pub const fn overheal(self) -> Option<u32> {
        self.overheal
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PerceptionError {
    UnknownObserver(EntityId),
    UnknownTarget(EntityId),
    TrainingAccessDisabled,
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
            Self::TrainingAccessDisabled => {
                formatter.write_str("free perception changes are only available in practice mode")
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
