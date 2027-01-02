use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::ai::{NpcAssignment, NpcRuntime, empty_action};
use crate::routine::{
    BehaviorCharacterIdentity, BehaviorSkill, BehaviorWarpDestination, BuiltinRoutineProvider,
    GrowthContext, GrowthContextInput, GrowthDecision, GrowthDomain, GrowthEvaluationError,
    PlayerBehaviorContext, PlayerBehaviorResult, RoutineProvider, RoutineProviderError,
    RoutineTickResult, resolve_player_behavior_decision, validate_growth_decision,
};

mod world_transfer;
use world_transfer::WorldTransferState;
pub use world_transfer::{
    MapDestination, MapFlags, TeleportDestination, TeleportPlacement, WarpPortalDestination,
    WorldTransfer,
};

mod ai;
mod boss;
mod combat;
mod feedback;
mod field;
mod ground;
mod hazards;
mod inventory;
mod magic;
mod normal_attack;
mod party;
mod report;
mod save;
mod status;
mod threat;

pub use boss::BossEncounterError;
use boss::BossEncounterRuntime;
use combat::{EffectAttribution, SkillRequestValidation};
pub use feedback::{CombatFeedbackKind, PerceivedCombatEvent};
pub use field::{FieldLifecycleEvent, FieldSpawnError};
use field::{FieldSpawnRuntime, record_field_actor_despawn};
use ground::GroundUnit;
pub use ground::{GroundUnitId, GroundUnitProjection, WarpPortalProjection};
pub use hazards::{PerceivedTelegraph, TelegraphId, TelegraphVisual};
pub(crate) use hazards::{area_shape_contains, distance_to_telegraph_boundary, telegraph_contains};
use normal_attack::NormalAttackSchedule;
use report::CombatSessionState;
use report::MonsterRewardSnapshot;
pub use report::{
    ActorCombatReport, CombatOutcome, CombatReport, CombatRewardSummary, CombatSessionError,
    CombatSessionSummary, RewardFailure, RewardRecipientSummary, RewardedMonster,
};
pub use save::{CharacterIdError, MAX_SAVE_BYTES, SaveError, SaveValidationError};
pub use status::StatusObservation;
use status::StatusStore;
use threat::ThreatStore;

use crate::content::{TargetRule, ThreatMode};
use crate::party::{PartyOrder, PartyState};
use crate::space::evaluate_target_space;
use crate::{
    BaseStat, CampaignId, CharacterId, CharacterProgression, ContentPack, EntityId,
    EntityIdOverflow, EntitySnapshot, Faction, Health, ItemKind, LineOfSight, LineOfSightResults,
    Mana, NpcRole, NpcSpatialSnapshot, ObservationTier, PerceivedEntity, PerceivedEvent,
    PerceivedEventKind, PerceptionAxis, PerceptionError, PerceptionSettings, PerceptionView,
    PositionCommitError, ProgressionError, ProgressionRole, ProgressionRules, SenseLevel,
    SpaceQuery, SpatialQueryError, SpatialQueryResult, StatusClassification, WorldPosition,
    WorldState,
};

use crate::formulas::pre_renewal::movement_speed_milli_mps as apply_movement_speed_rate;

pub const COMBAT_TICK_HZ: u32 = 20;
pub const COMBAT_TICK_MILLISECONDS: u32 = 1000 / COMBAT_TICK_HZ;
pub const CAST_MOVEMENT_INTERRUPT_DISTANCE_M: f64 = 0.1;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum FieldActorKind {
    Player,
    PartyMember,
    Monster,
    TrainingFixture,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FieldActorIdentity {
    kind: FieldActorKind,
    definition_id: String,
    display_name: String,
}

impl FieldActorIdentity {
    pub fn new(
        kind: FieldActorKind,
        definition_id: impl Into<String>,
        display_name: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            definition_id: definition_id.into(),
            display_name: display_name.into(),
        }
    }

    pub const fn kind(&self) -> FieldActorKind {
        self.kind
    }
    pub fn definition_id(&self) -> &str {
        &self.definition_id
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FieldActorRegistration {
    identity: FieldActorIdentity,
    assignment: Option<NpcAssignment>,
}

impl FieldActorRegistration {
    pub const fn identity(&self) -> &FieldActorIdentity {
        &self.identity
    }
    pub const fn assignment(&self) -> Option<&NpcAssignment> {
        self.assignment.as_ref()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FieldActorRegistrationError {
    UnknownEntity(EntityId),
    AlreadyRegistered(EntityId),
    EmptyIdentity,
    AssignmentActorMismatch(EntityId),
    MissingAssignment(EntityId),
    UnknownRole(NpcRole),
    RoleFactionMismatch(EntityId),
    UnknownPersonalityProfile(EntityId),
    InvalidFollowTarget(EntityId),
}

impl std::fmt::Display for FieldActorRegistrationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownEntity(actor) => {
                write!(formatter, "unknown field actor {}", actor.as_u64())
            }
            Self::AlreadyRegistered(actor) => write!(
                formatter,
                "field actor {} is already registered",
                actor.as_u64()
            ),
            Self::EmptyIdentity => formatter.write_str("field actor identity is blank"),
            Self::AssignmentActorMismatch(actor) => write!(
                formatter,
                "field assignment does not belong to actor {}",
                actor.as_u64()
            ),
            Self::MissingAssignment(actor) => write!(
                formatter,
                "field actor {} requires an NPC assignment",
                actor.as_u64()
            ),
            Self::UnknownRole(role) => {
                write!(formatter, "NPC role {role:?} is not defined in content")
            }
            Self::RoleFactionMismatch(actor) => write!(
                formatter,
                "field actor {} role does not match its faction",
                actor.as_u64()
            ),
            Self::UnknownPersonalityProfile(actor) => write!(
                formatter,
                "field actor {} references an unknown personality profile",
                actor.as_u64()
            ),
            Self::InvalidFollowTarget(actor) => write!(
                formatter,
                "field actor {} has an invalid follow target",
                actor.as_u64()
            ),
        }
    }
}

impl std::error::Error for FieldActorRegistrationError {}

fn default_facing() -> WorldPosition {
    WorldPosition::try_new(0.0, 0.0, -1.0).expect("finite horizontal forward vector")
}

fn first_ground_unit_id() -> Option<u64> {
    Some(1)
}

fn facing_from_motion(from: WorldPosition, to: WorldPosition) -> Option<WorldPosition> {
    let dx = to.x() - from.x();
    let dz = to.z() - from.z();
    let length = dx.hypot(dz);
    (length > 0.001).then(|| {
        WorldPosition::try_new(dx / length, 0.0, dz / length)
            .expect("normalized finite horizontal movement")
    })
}

fn direction_between(from: WorldPosition, to: WorldPosition) -> Option<WorldPosition> {
    facing_from_motion(from, to)
}

fn progression_role_for_registration(
    registration: Option<&FieldActorRegistration>,
) -> Option<ProgressionRole> {
    let registration = registration?;
    match registration.identity.kind() {
        FieldActorKind::Player => Some(ProgressionRole::Player),
        FieldActorKind::PartyMember => match registration.assignment.as_ref()?.role() {
            NpcRole::Tank => Some(ProgressionRole::Tank),
            NpcRole::Melee => Some(ProgressionRole::Melee),
            NpcRole::Mage => Some(ProgressionRole::Mage),
            NpcRole::Enemy => None,
        },
        FieldActorKind::Monster | FieldActorKind::TrainingFixture => None,
    }
}

fn stable_reward_roll(
    seed: u64,
    session_id: u64,
    defeated_enemy: EntityId,
    recipient: EntityId,
    drop_index: u64,
) -> u64 {
    let mut value = seed
        ^ session_id.rotate_left(11)
        ^ defeated_enemy.as_u64().rotate_left(23)
        ^ recipient.as_u64().rotate_left(37)
        ^ drop_index.rotate_left(49);
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// Raw HP mutation reserved for diagnostics and the historical Phase 1 CLI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticCommand {
    Damage { target: EntityId, amount: u32 },
    Heal { target: EntityId, amount: u32 },
}

/// Debug-only training commands that bypass skill gates but use core effect processing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TrainingCommand {
    Damage {
        source: EntityId,
        target: EntityId,
        amount: u32,
    },
    ApplyStatus {
        source: EntityId,
        target: EntityId,
        status_id: String,
    },
}

struct CombatTickInputs<'a> {
    diagnostics: &'a [DiagnosticCommand],
    training_commands: &'a [TrainingCommand],
}

struct RoutineTickPolicy<'a> {
    enabled: bool,
    provider: &'a mut dyn RoutineProvider,
    failures: &'a mut Vec<crate::RoutineFailure>,
}

impl DiagnosticCommand {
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

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum CombatRequest {
    NormalAttack {
        actor: EntityId,
        target: EntityId,
    },
    StopNormalAttack {
        actor: EntityId,
    },
    UseSkill {
        actor: EntityId,
        target: EntityId,
        skill_id: String,
        skill_rank: Option<u8>,
    },
    CancelCast {
        actor: EntityId,
    },
    UseSkillAtGround {
        actor: EntityId,
        position: WorldPosition,
        skill_id: String,
        skill_rank: Option<u8>,
    },
    Teleport {
        actor: EntityId,
        destination: TeleportDestination,
        skill_rank: u8,
        placement: TeleportPlacement,
    },
    WarpPortal {
        actor: EntityId,
        destination: WarpPortalDestination,
        skill_rank: u8,
        position: WorldPosition,
    },
    RegisterWarpMemo {
        actor: EntityId,
    },
    UseItem {
        actor: EntityId,
        item_id: String,
    },
}

impl CombatRequest {
    pub const fn normal_attack(actor: EntityId, target: EntityId) -> Self {
        Self::NormalAttack { actor, target }
    }

    pub const fn stop_normal_attack(actor: EntityId) -> Self {
        Self::StopNormalAttack { actor }
    }

    pub fn use_skill(actor: EntityId, target: EntityId, skill_id: impl Into<String>) -> Self {
        Self::UseSkill {
            actor,
            target,
            skill_id: skill_id.into(),
            skill_rank: None,
        }
    }

    pub fn use_skill_at_rank(
        actor: EntityId,
        target: EntityId,
        skill_id: impl Into<String>,
        skill_rank: u8,
    ) -> Self {
        Self::UseSkill {
            actor,
            target,
            skill_id: skill_id.into(),
            skill_rank: Some(skill_rank),
        }
    }

    pub const fn cancel_cast(actor: EntityId) -> Self {
        Self::CancelCast { actor }
    }

    pub fn use_skill_at_ground(
        actor: EntityId,
        position: WorldPosition,
        skill_id: impl Into<String>,
    ) -> Self {
        Self::UseSkillAtGround {
            actor,
            position,
            skill_id: skill_id.into(),
            skill_rank: None,
        }
    }

    pub fn use_skill_at_ground_rank(
        actor: EntityId,
        position: WorldPosition,
        skill_id: impl Into<String>,
        skill_rank: u8,
    ) -> Self {
        Self::UseSkillAtGround {
            actor,
            position,
            skill_id: skill_id.into(),
            skill_rank: Some(skill_rank),
        }
    }

    pub fn use_item(actor: EntityId, item_id: impl Into<String>) -> Self {
        Self::UseItem {
            actor,
            item_id: item_id.into(),
        }
    }

    pub fn warp_portal(
        actor: EntityId,
        destination: WarpPortalDestination,
        skill_rank: u8,
        position: WorldPosition,
    ) -> Self {
        Self::WarpPortal {
            actor,
            destination,
            skill_rank,
            position,
        }
    }

    pub const fn register_warp_memo(actor: EntityId) -> Self {
        Self::RegisterWarpMemo { actor }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CombatRejectionReason {
    UnknownActor,
    UnknownTarget,
    ActorDead,
    TargetDead,
    TargetNotKnockedOut,
    TargetCannotBeRevived,
    UnknownSkill,
    SkillNotLearned,
    SkillRankNotLearned,
    SkillEffectNotImplemented,
    PassiveSkillCannotBeActivated,
    UnknownItem,
    NotConsumable,
    ItemNotOwned,
    NoConsumableEffect,
    InvalidTarget,
    OutsideActiveSession,
    OutOfRange,
    GroundPositionUnavailable,
    InvalidGround,
    GroundUnitOverlap,
    GroundUnitIdExhausted,
    GroundUnitCapacityReached,
    TeleportForbidden,
    TeleportDestinationUnavailable,
    WarpPortalForbidden,
    WarpPortalDestinationUnavailable,
    WarpMemoRegistrationForbidden,
    BlueGemstoneNotOwned,
    TerrainQueryUnavailable,
    WaterRequired,
    EmptyBottleNotOwned,
    InventoryCapacityExceeded,
    LineOfSightUnavailable,
    LineOfSightBlocked,
    NotEnoughMana,
    NotEnoughHealth,
    AlreadyCasting,
    GlobalCooldown,
    Recovery,
    Cooldown,
    NoCastToCancel,
    CombatFormulaOutOfRange,
}

impl std::fmt::Display for CombatRejectionReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::UnknownActor => "unknown_actor",
            Self::UnknownTarget => "unknown_target",
            Self::ActorDead => "actor_dead",
            Self::TargetDead => "target_dead",
            Self::TargetNotKnockedOut => "target_not_knocked_out",
            Self::TargetCannotBeRevived => "target_cannot_be_revived",
            Self::UnknownSkill => "unknown_skill",
            Self::SkillNotLearned => "skill_not_learned",
            Self::SkillRankNotLearned => "skill_rank_not_learned",
            Self::SkillEffectNotImplemented => "skill_effect_not_implemented",
            Self::PassiveSkillCannotBeActivated => "passive_skill_cannot_be_activated",
            Self::UnknownItem => "unknown_item",
            Self::NotConsumable => "not_consumable",
            Self::ItemNotOwned => "item_not_owned",
            Self::NoConsumableEffect => "no_consumable_effect",
            Self::InvalidTarget => "invalid_target",
            Self::OutsideActiveSession => "outside_active_session",
            Self::OutOfRange => "out_of_range",
            Self::GroundPositionUnavailable => "ground_position_unavailable",
            Self::InvalidGround => "invalid_ground",
            Self::GroundUnitOverlap => "ground_unit_overlap",
            Self::GroundUnitIdExhausted => "ground_unit_id_exhausted",
            Self::GroundUnitCapacityReached => "ground_unit_capacity_reached",
            Self::TeleportForbidden => "teleport_forbidden",
            Self::TeleportDestinationUnavailable => "teleport_destination_unavailable",
            Self::WarpPortalForbidden => "warp_portal_forbidden",
            Self::WarpPortalDestinationUnavailable => "warp_portal_destination_unavailable",
            Self::WarpMemoRegistrationForbidden => "warp_memo_registration_forbidden",
            Self::BlueGemstoneNotOwned => "blue_gemstone_not_owned",
            Self::TerrainQueryUnavailable => "terrain_query_unavailable",
            Self::WaterRequired => "water_required",
            Self::EmptyBottleNotOwned => "empty_bottle_not_owned",
            Self::InventoryCapacityExceeded => "inventory_capacity_exceeded",
            Self::LineOfSightUnavailable => "line_of_sight_unavailable",
            Self::LineOfSightBlocked => "line_of_sight_blocked",
            Self::NotEnoughMana => "not_enough_mana",
            Self::NotEnoughHealth => "not_enough_health",
            Self::AlreadyCasting => "already_casting",
            Self::GlobalCooldown => "global_cooldown",
            Self::Recovery => "recovery",
            Self::Cooldown => "cooldown",
            Self::NoCastToCancel => "no_cast_to_cancel",
            Self::CombatFormulaOutOfRange => "combat_formula_out_of_range",
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CastCancelReason {
    Manual,
    Movement,
    ActorDead,
    TargetUnavailable,
    SessionEnded,
    InvalidAtCompletion(CombatRejectionReason),
}

impl std::fmt::Display for CastCancelReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Manual => formatter.write_str("manual"),
            Self::Movement => formatter.write_str("movement"),
            Self::ActorDead => formatter.write_str("actor_dead"),
            Self::TargetUnavailable => formatter.write_str("target_unavailable"),
            Self::SessionEnded => formatter.write_str("session_ended"),
            Self::InvalidAtCompletion(reason) => write!(formatter, "{reason}"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CombatEvent {
    NormalAttackResolved {
        actor: EntityId,
        target: EntityId,
        kind: crate::formulas::pre_renewal::NormalAttackKind,
        effective_damage: Option<u32>,
    },
    GroundUnitPlaced {
        actor: EntityId,
        ground_unit_id: GroundUnitId,
        skill_id: String,
    },
    KnockedOut {
        actor: EntityId,
    },
    Revived {
        source: EntityId,
        target: EntityId,
    },
    CastStarted {
        actor: EntityId,
        target: EntityId,
        skill_id: String,
        skill_rank: u8,
        completes_at_tick: u64,
    },
    CastCompleted {
        actor: EntityId,
        target: EntityId,
        skill_id: String,
        skill_rank: u8,
    },
    CastCancelled {
        actor: EntityId,
        target: EntityId,
        skill_id: String,
        reason: CastCancelReason,
    },
    WarpMemoRegistered {
        actor: EntityId,
        slot: u8,
    },
    BossPhaseChanged {
        actor: EntityId,
        phase_name: String,
    },
    BossSummonSkipped {
        actor: EntityId,
        monster_id: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RejectedCombatRequest {
    request_index: usize,
    actor: EntityId,
    target: Option<EntityId>,
    skill_id: Option<String>,
    reason: CombatRejectionReason,
}

impl RejectedCombatRequest {
    pub const fn request_index(&self) -> usize {
        self.request_index
    }
    pub const fn actor(&self) -> EntityId {
        self.actor
    }
    pub const fn target(&self) -> Option<EntityId> {
        self.target
    }
    pub fn skill_id(&self) -> Option<&str> {
        self.skill_id.as_deref()
    }
    pub const fn reason(&self) -> CombatRejectionReason {
        self.reason
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimulationEvent {
    Damaged {
        target: EntityId,
        requested: u32,
        effective: u32,
    },
    Healed {
        target: EntityId,
        hp_before: u32,
        hp_after: u32,
        requested: u32,
        effective: u32,
        overheal: u32,
    },
}

/// Exact effect result retained inside the core for diagnostics and tests.
/// Adapters must use `PerceivedEvent`; this type is never observer-projected.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InternalEffectEvent {
    Damage {
        source: EntityId,
        target: EntityId,
        skill_id: Option<String>,
        status_id: Option<String>,
        requested: u32,
        modified: u32,
        absorbed: u32,
        effective: u32,
    },
    Heal {
        source: EntityId,
        target: EntityId,
        skill_id: Option<String>,
        status_id: Option<String>,
        requested: u32,
        modified: u32,
        effective: u32,
        overheal: u32,
    },
    StatusApplied {
        source: EntityId,
        target: EntityId,
        skill_id: Option<String>,
        status_id: String,
        classification: StatusClassification,
        stacks: u8,
    },
    StatusRemoved {
        source: EntityId,
        status_source: Option<EntityId>,
        target: EntityId,
        skill_id: Option<String>,
        status_id: String,
    },
    ManaRestored {
        source: EntityId,
        target: EntityId,
        skill_id: Option<String>,
        requested: u32,
        effective: u32,
    },
    ManaSpent {
        actor: EntityId,
        amount: u32,
    },
    ShieldAbsorbed {
        source: EntityId,
        target: EntityId,
        status_id: String,
        amount: u32,
    },
    Cleansed {
        source: EntityId,
        target: EntityId,
        status_source: EntityId,
        status_id: String,
    },
    ThreatModified {
        source: EntityId,
        target: EntityId,
        previous: u64,
        current: u64,
        mode: ThreatMode,
    },
    ReviveApplied {
        source: EntityId,
        target: EntityId,
        skill_id: String,
        hp_restored: u32,
        mp_restored: u32,
    },
    AttackBlocked {
        source: EntityId,
        target: EntityId,
        skill_id: Option<String>,
        ground_skill_id: String,
    },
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
pub struct CastProgress {
    skill_id: String,
    skill_rank: u8,
    target: EntityId,
    started_at_tick: u64,
    completes_at_tick: u64,
}

impl CastProgress {
    pub fn skill_id(&self) -> &str {
        &self.skill_id
    }
    pub const fn skill_rank(&self) -> u8 {
        self.skill_rank
    }
    pub const fn target(&self) -> EntityId {
        self.target
    }
    pub const fn started_at_tick(&self) -> u64 {
        self.started_at_tick
    }
    pub const fn completes_at_tick(&self) -> u64 {
        self.completes_at_tick
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CombatStatus {
    current_mp: u32,
    maximum_mp: u32,
    cast: Option<CastProgress>,
    global_cooldown_remaining_ticks: u32,
    recovery_remaining_ticks: u32,
    cooldowns: BTreeMap<String, u32>,
}

impl CombatStatus {
    pub const fn current_mp(&self) -> u32 {
        self.current_mp
    }
    pub const fn maximum_mp(&self) -> u32 {
        self.maximum_mp
    }
    pub fn cast(&self) -> Option<&CastProgress> {
        self.cast.as_ref()
    }
    pub const fn global_cooldown_remaining_ticks(&self) -> u32 {
        self.global_cooldown_remaining_ticks
    }
    pub const fn recovery_remaining_ticks(&self) -> u32 {
        self.recovery_remaining_ticks
    }
    pub fn cooldowns(&self) -> &BTreeMap<String, u32> {
        &self.cooldowns
    }
    pub fn cooldown_remaining_ticks(&self, skill_id: &str) -> u32 {
        self.cooldowns.get(skill_id).copied().unwrap_or(0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ActiveCast {
    skill_id: String,
    skill_rank: u8,
    target_rule: TargetRule,
    target: EntityId,
    start_position: WorldPosition,
    started_at_tick: u64,
    completes_at_tick: u64,
    interrupt_on_movement: bool,
    area: Option<hazards::AreaCastSnapshot>,
    ground_position: Option<WorldPosition>,
    warp_destination: Option<MapDestination>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct CombatantState {
    #[serde(skip)]
    cast: Option<ActiveCast>,
    gcd_until_tick: u64,
    recovery_until_tick: u64,
    cooldowns: BTreeMap<String, u64>,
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
    combat_events: Vec<CombatEvent>,
    combat_rejections: Vec<RejectedCombatRequest>,
    internal_effects: Vec<InternalEffectEvent>,
    observer_settings: BTreeMap<EntityId, PerceptionSettings>,
    world_transfers: Vec<WorldTransfer>,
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
    pub fn combat_events(&self) -> &[CombatEvent] {
        &self.combat_events
    }
    pub fn combat_rejections(&self) -> &[RejectedCombatRequest] {
        &self.combat_rejections
    }
    pub fn internal_effects(&self) -> &[InternalEffectEvent] {
        &self.internal_effects
    }
    pub fn world_transfers(&self) -> &[WorldTransfer] {
        &self.world_transfers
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

/// Owns canonical game state and advances it only at explicit logical ticks.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Simulation {
    world: WorldState,
    tick: u64,
    #[serde(skip)]
    perception_settings: BTreeMap<EntityId, PerceptionSettings>,
    combatants: BTreeMap<EntityId, CombatantState>,
    #[serde(default)]
    normal_attack_schedules: BTreeMap<EntityId, NormalAttackSchedule>,
    #[serde(default)]
    normal_attack_stopped_targets: BTreeMap<EntityId, EntityId>,
    #[serde(skip)]
    pending_combat_events: Vec<CombatEvent>,
    statuses: StatusStore,
    #[serde(default)]
    ground_units: BTreeMap<GroundUnitId, GroundUnit>,
    #[serde(default = "first_ground_unit_id")]
    next_ground_unit_id: Option<u64>,
    threats: ThreatStore,
    threat_targets: BTreeMap<EntityId, EntityId>,
    combat_session: CombatSessionState,
    next_reward_session_id: Option<u64>,
    npc_actors: BTreeMap<EntityId, NpcRuntime>,
    field_actors: BTreeMap<EntityId, FieldActorRegistration>,
    progression: BTreeMap<EntityId, CharacterProgression>,
    #[serde(skip)]
    progression_rules: Option<ProgressionRules>,
    active_npc_session_actors: BTreeSet<EntityId>,
    party_roster: BTreeSet<EntityId>,
    field_spawns: BTreeMap<String, FieldSpawnRuntime>,
    boss_encounters: BTreeMap<String, BossEncounterRuntime>,
    #[serde(skip)]
    field_lifecycle_events: Vec<FieldLifecycleEvent>,
    facings: BTreeMap<EntityId, WorldPosition>,
    party_state: PartyState,
    field_aggro_grace_until_tick: u64,
    field_aggro_requires_clear: bool,
    #[serde(skip)]
    practice_access: bool,
    next_item_instance_id: Option<u64>,
    character_ids: BTreeMap<EntityId, CharacterId>,
    next_character_id: Option<u64>,
    campaign_id: CampaignId,
    #[serde(default)]
    world_transfer: WorldTransferState,
}

impl Simulation {
    pub fn new() -> Self {
        Self {
            world: WorldState::new(),
            tick: 0,
            perception_settings: BTreeMap::new(),
            combatants: BTreeMap::new(),
            normal_attack_schedules: BTreeMap::new(),
            normal_attack_stopped_targets: BTreeMap::new(),
            pending_combat_events: Vec::new(),
            statuses: StatusStore::default(),
            ground_units: BTreeMap::new(),
            next_ground_unit_id: Some(1),
            threats: ThreatStore::default(),
            threat_targets: BTreeMap::new(),
            combat_session: CombatSessionState::default(),
            next_reward_session_id: Some(1),
            npc_actors: BTreeMap::new(),
            field_actors: BTreeMap::new(),
            progression: BTreeMap::new(),
            progression_rules: None,
            active_npc_session_actors: BTreeSet::new(),
            party_roster: BTreeSet::new(),
            field_spawns: BTreeMap::new(),
            boss_encounters: BTreeMap::new(),
            field_lifecycle_events: Vec::new(),
            facings: BTreeMap::new(),
            party_state: PartyState::default(),
            field_aggro_grace_until_tick: 0,
            field_aggro_requires_clear: false,
            practice_access: false,
            next_item_instance_id: Some(1),
            character_ids: BTreeMap::new(),
            next_character_id: Some(1),
            campaign_id: CampaignId::default(),
            world_transfer: WorldTransferState::default(),
        }
    }

    /// Creates a simulation with the explicit practice fixture bypasses enabled.
    pub fn new_practice() -> Self {
        Self {
            practice_access: true,
            ..Self::new()
        }
    }

    /// Sets fixture mode during scene/CLI setup. Runtime UI commands do not expose this switch.
    pub fn set_practice_access(&mut self, enabled: bool, content: &ContentPack) {
        self.practice_access = enabled;
        if !enabled {
            let actors: Vec<_> = self.progression.keys().copied().collect();
            for actor in actors {
                self.refresh_learned_perception(content, actor);
            }
        }
    }

    pub const fn practice_access(&self) -> bool {
        self.practice_access
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn ground_unit_projections(&self) -> Vec<GroundUnitProjection> {
        self.ground_units
            .values()
            .map(|unit| unit.project(self.tick))
            .collect()
    }

    pub fn warp_memo_points(&self, actor: EntityId) -> Vec<MapDestination> {
        self.world_transfer.warp_memo_points(actor).to_vec()
    }

    /// Clears map-bound fields when an adapter changes maps without replacing the Simulation.
    pub fn clear_ground_units_for_map_change(&mut self) {
        self.ground_units.clear();
    }
    pub fn combat_active(&self) -> bool {
        self.combat_session.rosters().is_some()
    }
    pub fn campaign_id(&self) -> &CampaignId {
        &self.campaign_id
    }

    /// Assigns a host-generated campaign identity without consuming gameplay RNG.
    pub fn set_campaign_id(&mut self, campaign_id: CampaignId) {
        self.campaign_id = campaign_id;
    }

    pub fn world(&self) -> &WorldState {
        &self.world
    }

    pub(super) fn actor_in_active_session(&self, actor: EntityId) -> bool {
        self.combat_session
            .rosters()
            .is_none_or(|(allies, enemies)| allies.contains(&actor) || enemies.contains(&actor))
    }

    pub fn register_field_actor(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        identity: FieldActorIdentity,
        assignment: Option<NpcAssignment>,
    ) -> Result<(), FieldActorRegistrationError> {
        self.progression_rules = content.progression().cloned();
        let entity = self
            .world
            .entity(actor)
            .ok_or(FieldActorRegistrationError::UnknownEntity(actor))?;
        if self.field_actors.contains_key(&actor) {
            return Err(FieldActorRegistrationError::AlreadyRegistered(actor));
        }
        if identity.definition_id.trim().is_empty() || identity.display_name.trim().is_empty() {
            return Err(FieldActorRegistrationError::EmptyIdentity);
        }
        match identity.kind {
            FieldActorKind::Player if entity.faction() == Faction::Ally && assignment.is_none() => {
            }
            FieldActorKind::PartyMember
                if entity.faction() == Faction::Ally
                    && assignment
                        .as_ref()
                        .is_some_and(|assignment| assignment.role() != NpcRole::Enemy) => {}
            FieldActorKind::Monster | FieldActorKind::TrainingFixture
                if entity.faction() == Faction::Enemy
                    && assignment
                        .as_ref()
                        .is_some_and(|assignment| assignment.role() == NpcRole::Enemy) => {}
            _ => return Err(FieldActorRegistrationError::RoleFactionMismatch(actor)),
        }
        if let Some(assignment) = assignment.as_ref() {
            if assignment.actor() != actor {
                return Err(FieldActorRegistrationError::AssignmentActorMismatch(actor));
            }
            let Some(role_profile) = content.npc_role(assignment.role()) else {
                return Err(FieldActorRegistrationError::UnknownRole(assignment.role()));
            };
            let profile_id = assignment
                .personality_profile_id()
                .unwrap_or(role_profile.personality_profile_id());
            if content.npc_personality_profile(profile_id).is_none() {
                return Err(FieldActorRegistrationError::UnknownPersonalityProfile(
                    actor,
                ));
            }
            if let Some(follow_target) = assignment.follow_target()
                && (actor == follow_target
                    || self.world.entity(follow_target).is_none_or(|target| {
                        !target.is_alive() || target.faction() != Faction::Ally
                    }))
            {
                return Err(FieldActorRegistrationError::InvalidFollowTarget(actor));
            }
        } else if identity.kind != FieldActorKind::Player {
            return Err(FieldActorRegistrationError::MissingAssignment(actor));
        }
        let monster_runtime = if identity.kind() == FieldActorKind::Monster {
            assignment.as_ref().map(|assignment| {
                let role_profile = content
                    .npc_role(assignment.role())
                    .expect("assignment role validated");
                let personality_id = assignment
                    .personality_profile_id()
                    .unwrap_or(role_profile.personality_profile_id());
                let personality = content
                    .npc_personality_profile(personality_id)
                    .expect("assignment personality validated")
                    .clone();
                NpcRuntime {
                    assignment: assignment.clone(),
                    personality,
                    telegraph_awareness: BTreeMap::new(),
                    next_decision_tick: self.tick,
                    last_target_los_target: None,
                    last_target_los: None,
                    focus_target: None,
                    opening_taunt_pending: false,
                    preferred_range_m: role_profile.preferred_range_m(),
                    action: empty_action(assignment, crate::NpcAiState::Idle, "fieldで待機"),
                }
            })
        } else {
            None
        };
        self.field_actors.insert(
            actor,
            FieldActorRegistration {
                identity,
                assignment,
            },
        );
        if let Some(runtime) = monster_runtime {
            self.npc_actors.insert(actor, runtime);
            let settings = self
                .perception_settings
                .get(&actor)
                .copied()
                .unwrap_or_default()
                .with_tier(PerceptionAxis::Statuses, ObservationTier::Precise);
            self.perception_settings.insert(actor, settings);
        }
        if let Some(role) = progression_role_for_registration(self.field_actors.get(&actor)) {
            self.initialize_progression_actor(content, actor, role);
        }
        Ok(())
    }

    pub fn field_actor_registration(&self, actor: EntityId) -> Option<&FieldActorRegistration> {
        self.field_actors.get(&actor)
    }

    pub fn field_actor_registrations(
        &self,
    ) -> impl Iterator<Item = (EntityId, &FieldActorRegistration)> + '_ {
        self.field_actors
            .iter()
            .map(|(&actor, registration)| (actor, registration))
    }

    /// Core-authoritative field movement speed after active status effects.
    pub fn actor_movement_speed_milli_mps(
        &self,
        content: &ContentPack,
        actor: EntityId,
    ) -> Option<u32> {
        let registration = self.field_actors.get(&actor)?;
        let base_milli_mps = match registration.identity().kind() {
            FieldActorKind::Player => 6_000,
            FieldActorKind::PartyMember => {
                if self.combat_active() {
                    5_500
                } else {
                    7_000
                }
            }
            FieldActorKind::TrainingFixture => 5_500,
            FieldActorKind::Monster => content
                .monster(registration.identity().definition_id())?
                .movement_speed_milli_mps() as u32,
        };
        let speed_rate =
            100_i64.saturating_add(self.statuses.movement_speed_rate_adjustment(actor, content));
        Some(apply_movement_speed_rate(base_milli_mps, speed_rate))
    }

    pub fn progression_character(&self, actor: EntityId) -> Option<&CharacterProgression> {
        self.progression.get(&actor)
    }

    pub fn progression_characters(
        &self,
    ) -> impl Iterator<Item = (EntityId, &CharacterProgression)> + '_ {
        self.progression
            .iter()
            .map(|(&actor, record)| (actor, record))
    }

    /// Runs the explicitly enabled player slot on its 4-tick cadence. Requests are returned as
    /// ordinary core CombatRequests and still pass through the regular tick validator.
    pub fn decide_player_behavior(
        &self,
        content: &ContentPack,
        selected_target: Option<EntityId>,
        line_of_sight: &LineOfSightResults,
        allow_movement: bool,
        manual_request_pending: bool,
        provider: &mut dyn RoutineProvider,
    ) -> Result<Option<PlayerBehaviorResult>, RoutineProviderError> {
        let decision_tick = self.tick.saturating_add(1);
        if !decision_tick.is_multiple_of(4) || manual_request_pending {
            return Ok(None);
        }
        let Some(actor) = self.progression.iter().find_map(|(actor, record)| {
            (record.role() == ProgressionRole::Player
                && self
                    .world
                    .entity(*actor)
                    .is_some_and(|entity| entity.is_alive()))
            .then_some(*actor)
        }) else {
            return Ok(None);
        };
        let Some(combat_status) = self.combat_status(actor) else {
            return Ok(None);
        };
        // Never let a slot cancel or replace an in-progress manual or automatic cast.
        if combat_status.cast().is_some() {
            return Ok(None);
        }
        let perception = self
            .perception_view(actor)
            .map_err(|error| RoutineProviderError::new(error.to_string()))?;
        let Some(progression) = self.progression_character(actor) else {
            return Ok(None);
        };
        let skills = progression
            .learned_skills()
            .iter()
            .filter_map(|skill_id| {
                let definition = content.skill(skill_id)?;
                let cooldown_remaining_ticks = combat_status.cooldown_remaining_ticks(skill_id);
                Some(BehaviorSkill::from_content_ranked(
                    definition,
                    skill_id.clone(),
                    &combat_status,
                    cooldown_remaining_ticks,
                    progression.learned_skill_rank(skill_id),
                    progression.selected_skill_rank(skill_id),
                ))
            })
            .collect::<Vec<_>>();
        let party_targets = self
            .field_actors
            .iter()
            .filter_map(|(target, registration)| {
                matches!(
                    registration.identity.kind(),
                    FieldActorKind::Player | FieldActorKind::PartyMember
                )
                .then_some(*target)
            })
            .filter(|target| {
                self.world
                    .entity(*target)
                    .is_some_and(|entity| entity.faction() == Faction::Ally)
                    && perception.entity(*target).is_some()
            })
            .collect::<Vec<_>>();
        let hostile_session_targets = self
            .combat_session
            .rosters()
            .map(|(_, enemies)| {
                enemies
                    .iter()
                    .copied()
                    .filter(|target| {
                        self.world
                            .entity(*target)
                            .is_some_and(|entity| entity.is_alive())
                            && perception.entity(*target).is_some()
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let selected_target = selected_target.filter(|target| perception.entity(*target).is_some());
        let selected_target_is_authorized = selected_target.is_some_and(|target| {
            party_targets.contains(&target) || hostile_session_targets.contains(&target)
        });
        let selected_target_line_of_sight = selected_target
            .filter(|_| selected_target_is_authorized)
            .and_then(|target| line_of_sight.get(actor, target))
            .unwrap_or(LineOfSight::NotQueried);
        let selected_target_distance_m = selected_target
            .filter(|_| selected_target_is_authorized)
            .and_then(|target| {
                self.world
                    .entity(actor)
                    .zip(self.world.entity(target))
                    .map(|(actor, target)| actor.position().distance_to(target.position()))
            });
        let mut warp_destinations = Vec::new();
        if let Some(save_point) = self.world_transfer.save_point() {
            warp_destinations.push(BehaviorWarpDestination::new(
                WarpPortalDestination::SavePoint,
                save_point.map_id().to_owned(),
                save_point.position(),
            ));
        }
        warp_destinations.extend(
            self.world_transfer
                .warp_memo_points(actor)
                .iter()
                .enumerate()
                .map(|(slot, destination)| {
                    BehaviorWarpDestination::new(
                        WarpPortalDestination::Memo { slot: slot as u8 },
                        destination.map_id().to_owned(),
                        destination.position(),
                    )
                }),
        );
        let context = PlayerBehaviorContext::new(
            actor,
            decision_tick,
            &perception,
            &combat_status,
            skills,
            line_of_sight.ground_positions_for(actor),
            warp_destinations,
            selected_target,
            selected_target_distance_m,
            selected_target_line_of_sight,
            party_targets,
            hostile_session_targets,
        );
        let decision = provider.decide_player_behavior(&context)?;
        resolve_player_behavior_decision(&context, &decision, allow_movement)
            .map(Some)
            .map_err(|()| RoutineProviderError::new("invalid player behavior decision"))
    }

    /// Returns the actor's typed, read-only projection for one independent growth pass.
    pub fn growth_context(
        &self,
        content: &ContentPack,
        actor: EntityId,
        domain: GrowthDomain,
    ) -> Option<GrowthContext> {
        let record = self.progression.get(&actor)?;
        let can_apply_now = self.combat_session.rosters().is_none();
        let tree = (record.role() == ProgressionRole::Player)
            .then(|| content.skill_tree_for_job(record.class_id(), record.job()))
            .flatten();
        let character_identity = self
            .character_id(actor)
            .zip(self.progression.get(&actor))
            .zip(self.npc_actors.get(&actor))
            .map(|((character_id, progression), runtime)| {
                BehaviorCharacterIdentity::new(
                    self.campaign_id.clone(),
                    character_id,
                    progression.class_id().to_owned(),
                    runtime.personality.id().to_owned(),
                )
            });
        let knocked_out = self
            .world
            .entity(actor)
            .is_none_or(|entity| !entity.is_alive());
        Some(GrowthContext::from_progression(GrowthContextInput {
            actor,
            tick: self.tick,
            domain,
            record,
            content,
            character_identity,
            tree,
            can_apply_now,
            knocked_out,
            skill_tree_available: tree.is_some(),
            rules: content.progression(),
        }))
    }

    /// Asks a provider for one actor-bound proposal without mutating the simulation.
    pub fn evaluate_growth_routine(
        &self,
        content: &ContentPack,
        actor: EntityId,
        domain: GrowthDomain,
        provider: &mut dyn RoutineProvider,
    ) -> Result<Option<GrowthDecision>, GrowthEvaluationError> {
        let Some(context) = self.growth_context(content, actor, domain) else {
            return Ok(None);
        };
        let decision = provider
            .decide_growth(&context)
            .map_err(GrowthEvaluationError::Provider)?;
        let record = self
            .progression
            .get(&actor)
            .expect("growth context is built from a progression record");
        if !validate_growth_decision(
            content,
            record,
            self.combat_session.rosters().is_some(),
            context.is_knocked_out(),
            domain,
            &decision,
        ) {
            return Err(GrowthEvaluationError::InvalidDecision);
        }
        Ok(Some(decision))
    }

    /// Evaluates one independent growth pass and applies at most its single proposal through the
    /// same core commands used by the manual progression UI.
    pub fn apply_growth_routine(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        domain: GrowthDomain,
        provider: &mut dyn RoutineProvider,
    ) -> Result<Option<GrowthDecision>, GrowthEvaluationError> {
        let Some(decision) = self.evaluate_growth_routine(content, actor, domain, provider)? else {
            return Ok(None);
        };
        let result = match &decision {
            GrowthDecision::Wait => return Ok(Some(decision)),
            GrowthDecision::AllocateStat { stat, count } => {
                self.allocate_base_stat(content, actor, *stat, *count)
            }
            GrowthDecision::LearnSkillNode { node_id } => {
                self.learn_skill_node(content, actor, node_id)
            }
        };
        result.map_err(|_| GrowthEvaluationError::InvalidDecision)?;
        Ok(Some(decision))
    }

    pub fn allocate_base_stat(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        stat: BaseStat,
        count: u16,
    ) -> Result<(), ProgressionError> {
        if self.combat_session.rosters().is_some() {
            return Err(ProgressionError::CombatActive);
        }
        let rules = content
            .progression()
            .ok_or(ProgressionError::UnknownCharacter)?;
        let record = self
            .progression
            .get_mut(&actor)
            .ok_or(ProgressionError::UnknownCharacter)?;
        record.allocate_base_stat(rules, stat, count)?;
        self.refresh_effective_resources(content, actor);
        Ok(())
    }

    fn initialize_progression_actor(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        role: ProgressionRole,
    ) {
        let Some(rules) = content.progression() else {
            return;
        };
        let Some(class) = rules.class_for_role(role) else {
            return;
        };
        let Some(entity) = self.world.entity(actor) else {
            return;
        };
        let character = self.progression.entry(actor).or_insert_with(|| {
            CharacterProgression::new(class, entity.maximum_hp(), entity.mana().maximum_mp())
        });
        if role == ProgressionRole::Player {
            if let Some(tree) = content.skill_tree_for_job(class.id(), character.job()) {
                for node in tree.nodes().filter(|node| node.initial()) {
                    character.learn_initial_node(node.id(), node.grant());
                }
            }
        } else if let Some(registration) = self.field_actors.get(&actor)
            && let Some(assignment) = registration.assignment()
            && let Some(role_definition) = content.npc_role(assignment.role())
        {
            for skill_id in std::iter::once(role_definition.attack_skill())
                .chain(role_definition.taunt_skill())
                .chain(role_definition.defense_skill())
                .chain(role_definition.mana_restore_skill())
                .chain(role_definition.area_skill())
                .chain(role_definition.fade_skill())
            {
                character.learn_npc_skill(skill_id);
            }
        }
        self.refresh_learned_perception(content, actor);
    }

    fn refresh_learned_perception(&mut self, content: &ContentPack, actor: EntityId) {
        let Some(character) = self.progression.get(&actor) else {
            return;
        };
        let mut settings = if self.practice_access {
            self.perception_settings
                .get(&actor)
                .copied()
                .unwrap_or_default()
        } else {
            PerceptionSettings::default()
        };
        for tree in content.skill_trees_for_class(character.class_id()) {
            for node in tree.nodes() {
                if !character.learned_nodes().contains(node.id()) {
                    continue;
                }
                if let crate::SkillTreeGrant::Perception { axis, tier } = node.grant()
                    && *tier > settings.tier(*axis)
                {
                    settings = settings.with_tier(*axis, *tier);
                }
            }
        }
        for (_, instance_id) in character.equipped_items() {
            let Some(instance) = character.equipment_instance(instance_id) else {
                continue;
            };
            let Some(item) = content.item(instance.item_id()) else {
                continue;
            };
            if let ItemKind::Equipment {
                perception_bonuses, ..
            } = item.kind()
            {
                for (axis, tier) in perception_bonuses {
                    settings = inventory::merge_perception_bonus(settings, *axis, *tier);
                }
            }
        }
        self.perception_settings.insert(actor, settings);
    }

    pub fn learn_skill_node(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        node_id: &str,
    ) -> Result<(), ProgressionError> {
        if self.combat_session.rosters().is_some() {
            return Err(ProgressionError::CombatActive);
        }
        let character = self
            .progression
            .get(&actor)
            .ok_or(ProgressionError::UnknownCharacter)?;
        if character.role() != ProgressionRole::Player {
            return Err(ProgressionError::NotPlayerCharacter);
        }
        let tree = content
            .skill_tree_for_job(character.class_id(), character.job())
            .ok_or(ProgressionError::SkillTreeUnavailable)?;
        let node = tree
            .node(node_id)
            .ok_or(ProgressionError::UnknownSkillNode)?;
        self.progression
            .get_mut(&actor)
            .expect("character existence was checked")
            .learn_node(node)?;
        self.refresh_learned_perception(content, actor);
        Ok(())
    }

    /// Selects a learned skill rank for later requests; the core revalidates it on every request.
    pub fn select_skill_rank(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        skill_id: &str,
        rank: u8,
    ) -> Result<(), ProgressionError> {
        let skill = content
            .skill(skill_id)
            .ok_or(ProgressionError::UnknownSkill)?;
        let character = self
            .progression
            .get_mut(&actor)
            .ok_or(ProgressionError::UnknownCharacter)?;
        if character.role() != ProgressionRole::Player {
            return Err(ProgressionError::NotPlayerCharacter);
        }
        if rank == 0 || rank > skill.max_rank() {
            return Err(ProgressionError::SkillRankNotLearned);
        }
        character.select_skill_rank(skill_id, rank)
    }

    /// Returns the same core-owned result that a job transition would use, without mutation.
    pub fn validate_character_job_change(
        &self,
        actor: EntityId,
        target: crate::CharacterJob,
    ) -> Result<(), ProgressionError> {
        if self.combat_session.rosters().is_some() {
            return Err(ProgressionError::CombatActive);
        }
        if self.practice_access
            || self
                .world
                .entity(actor)
                .is_none_or(|entity| !entity.is_alive())
            || self.combatants.values().any(|state| state.cast.is_some())
        {
            return Err(ProgressionError::CharacterUnavailable);
        }
        self.progression
            .get(&actor)
            .ok_or(ProgressionError::UnknownCharacter)?
            .validate_job_change(target)
    }

    /// Applies the direct job transition after validating the core-owned contract.
    pub fn change_character_job(
        &mut self,
        content: &ContentPack,
        actor: EntityId,
        target: crate::CharacterJob,
    ) -> Result<(), ProgressionError> {
        self.validate_character_job_change(actor, target)?;
        self.progression
            .get_mut(&actor)
            .ok_or(ProgressionError::UnknownCharacter)?
            .change_job(target)?;
        self.refresh_learned_perception(content, actor);
        Ok(())
    }

    pub(super) fn scale_progression_effect(
        &self,
        source: EntityId,
        amount: u32,
        content: &ContentPack,
        healing: bool,
    ) -> u32 {
        let (Some(character), Some(rules)) = (self.progression.get(&source), content.progression())
        else {
            return amount;
        };
        let Some(class) = rules.class_for_role(character.role()) else {
            return amount;
        };
        let status_bonus = self.statuses.stat_bonuses(source);
        let multiplier =
            character.power_multiplier_basis_points(class, rules, healing, status_bonus);
        (u128::from(amount)
            .saturating_mul(multiplier)
            .saturating_add(5_000)
            .checked_div(10_000)
            .unwrap_or(0))
        .min(u128::from(u32::MAX)) as u32
    }

    pub(super) fn attach_combat_content(
        &mut self,
        content: &ContentPack,
        allies: &[EntityId],
        enemies: &[EntityId],
    ) {
        for &actor in allies.iter().chain(enemies) {
            if let Some(registration) = self.field_actors.get(&actor) {
                self.combat_session
                    .set_definition_id(actor, registration.identity.definition_id());
            }
        }
        if content.progression().is_none() {
            return;
        }
        let candidates = enemies
            .iter()
            .filter_map(|actor| self.reward_snapshot_for_actor(content, *actor))
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            return;
        }
        let Some(session_id) = self.next_reward_session_id else {
            return;
        };
        self.next_reward_session_id = session_id.checked_add(1);
        self.combat_session
            .set_reward_context(session_id, candidates);
    }

    pub(in crate::simulation) fn reward_snapshot_for_actor(
        &self,
        content: &ContentPack,
        actor: EntityId,
    ) -> Option<MonsterRewardSnapshot> {
        let registration = self.field_actors.get(&actor)?;
        if registration.identity.kind() != FieldActorKind::Monster {
            return None;
        }
        let definition_id = registration.identity.definition_id();
        let reward = content.monster(definition_id)?.reward()?.clone();
        Some(MonsterRewardSnapshot {
            actor,
            definition_id: definition_id.to_owned(),
            reward,
        })
    }

    pub fn unregister_field_actor(&mut self, actor: EntityId) -> bool {
        self.despawn_entity(actor)
    }

    pub fn spawn_entity(&mut self, health: Health) -> Result<EntityId, EntityIdOverflow> {
        self.spawn_entity_with_state(health, Mana::default(), Faction::Ally, WorldPosition::ZERO)
    }

    pub fn spawn_entity_at(
        &mut self,
        health: Health,
        position: WorldPosition,
    ) -> Result<EntityId, EntityIdOverflow> {
        self.spawn_entity_with_state(health, Mana::default(), Faction::Ally, position)
    }

    pub fn spawn_entity_with_state(
        &mut self,
        health: Health,
        mana: Mana,
        faction: Faction,
        position: WorldPosition,
    ) -> Result<EntityId, EntityIdOverflow> {
        let id = self.world.spawn(health, mana, faction, position)?;
        self.perception_settings
            .insert(id, PerceptionSettings::default());
        self.combatants.insert(id, CombatantState::default());
        self.facings.insert(id, default_facing());
        Ok(id)
    }

    /// Commits collision-resolved positions from an external space adapter.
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
            let old_position = self
                .world
                .entity(id)
                .expect("entity was validated before mutation")
                .position();
            if let Some(facing) = facing_from_motion(old_position, position) {
                self.facings.insert(id, facing);
            }
            self.world.set_position(id, position);
        }
        self.refresh_noncombat_party_actions();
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
        if !self.world.despawn(id) {
            return false;
        }
        self.ground_units.retain(|_, unit| unit.owner() != id);
        self.character_ids.remove(&id);
        self.normal_attack_schedules.remove(&id);
        self.normal_attack_stopped_targets.remove(&id);
        self.normal_attack_stopped_targets
            .retain(|_, target| *target != id);
        record_field_actor_despawn(
            &mut self.field_spawns,
            &mut self.field_lifecycle_events,
            id,
            self.tick,
        );
        self.perception_settings.remove(&id);
        self.combatants.remove(&id);
        self.statuses.clear_actor(id);
        self.threats.clear_actor(id);
        for (&actor, state) in &mut self.combatants {
            if state.cast.as_ref().is_some_and(|cast| cast.target == id)
                && let Some(cast) = state.cast.take()
            {
                self.pending_combat_events.push(CombatEvent::CastCancelled {
                    actor,
                    target: id,
                    skill_id: cast.skill_id,
                    reason: CastCancelReason::TargetUnavailable,
                });
            }
        }
        self.refresh_threat_targets();
        self.npc_actors.remove(&id);
        self.field_actors.remove(&id);
        self.progression.remove(&id);
        self.active_npc_session_actors.remove(&id);
        self.party_roster.remove(&id);
        self.party_state.discard_rest_remainders(id);
        if self.party_state.order().target() == Some(id) {
            self.party_state.set_order(PartyOrder::Follow);
        }
        for registration in self.field_actors.values_mut() {
            if let Some(assignment) = registration.assignment.as_ref()
                && assignment.follow_target() == Some(id)
            {
                registration.assignment = Some(assignment.clone().with_follow_target(None));
            }
        }
        for runtime in self.npc_actors.values_mut() {
            let lost_follow = runtime.assignment.follow_target() == Some(id);
            let lost_focus = runtime.focus_target == Some(id);
            let lost_action_target = runtime.action.target() == Some(id);
            if lost_follow {
                runtime.assignment = runtime.assignment.clone().with_follow_target(None);
            }
            if lost_focus {
                runtime.focus_target = None;
            }
            if lost_follow || lost_focus || lost_action_target {
                runtime.action = crate::ai::empty_action(
                    &runtime.assignment,
                    crate::ai::NpcAiState::Idle,
                    "対象がfieldから退出したため停止",
                );
                runtime.telegraph_awareness.clear();
            }
        }
        self.facings.remove(&id);
        self.refresh_npc_actor_states();
        self.refresh_noncombat_party_actions();
        true
    }

    pub fn sense_level(&self, observer: EntityId) -> Result<SenseLevel, PerceptionError> {
        self.perception_settings
            .get(&observer)
            .map(|settings| settings.sense_level())
            .ok_or(PerceptionError::UnknownObserver(observer))
    }

    pub fn set_sense_level(
        &mut self,
        observer: EntityId,
        sense_level: SenseLevel,
    ) -> Result<(), PerceptionError> {
        if !self.practice_access {
            return Err(PerceptionError::TrainingAccessDisabled);
        }
        let Some(current) = self.perception_settings.get_mut(&observer) else {
            return Err(PerceptionError::UnknownObserver(observer));
        };
        *current = current.with_sense_level(sense_level);
        Ok(())
    }

    pub fn perception_settings(
        &self,
        observer: EntityId,
    ) -> Result<PerceptionSettings, PerceptionError> {
        self.perception_settings
            .get(&observer)
            .copied()
            .ok_or(PerceptionError::UnknownObserver(observer))
    }

    pub fn observation_tier(
        &self,
        observer: EntityId,
        axis: PerceptionAxis,
    ) -> Result<ObservationTier, PerceptionError> {
        Ok(self.perception_settings(observer)?.tier(axis))
    }

    pub fn set_observation_tier(
        &mut self,
        observer: EntityId,
        axis: PerceptionAxis,
        tier: ObservationTier,
    ) -> Result<(), PerceptionError> {
        if !self.practice_access {
            return Err(PerceptionError::TrainingAccessDisabled);
        }
        let Some(settings) = self.perception_settings.get_mut(&observer) else {
            return Err(PerceptionError::UnknownObserver(observer));
        };
        *settings = settings.with_tier(axis, tier);
        Ok(())
    }

    pub fn advance_observation_tier(
        &mut self,
        observer: EntityId,
        axis: PerceptionAxis,
    ) -> Result<ObservationTier, PerceptionError> {
        let next = self.observation_tier(observer, axis)?.next();
        self.set_observation_tier(observer, axis, next)?;
        Ok(next)
    }

    /// Resets only this observer's training permissions, including legacy HP sense.
    pub fn reset_perception(&mut self, observer: EntityId) -> Result<(), PerceptionError> {
        if !self.practice_access {
            return Err(PerceptionError::TrainingAccessDisabled);
        }
        let Some(settings) = self.perception_settings.get_mut(&observer) else {
            return Err(PerceptionError::UnknownObserver(observer));
        };
        *settings = PerceptionSettings::default();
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
        let settings = self.perception_settings(observer)?;
        let entities = self
            .world
            .entities()
            .into_iter()
            .map(|entity| self.perceived_entity(observer, settings, entity))
            .collect();
        Ok(PerceptionView::new(
            observer,
            settings,
            entities,
            self.statuses.observations(observer, self.tick),
        ))
    }

    pub fn perceive_entity(
        &self,
        observer: EntityId,
        target: EntityId,
    ) -> Result<PerceivedEntity, PerceptionError> {
        let settings = self.perception_settings(observer)?;
        let entity = self
            .world
            .entity(target)
            .ok_or(PerceptionError::UnknownTarget(target))?;
        Ok(self.perceived_entity(observer, settings, entity))
    }

    fn perceived_entity(
        &self,
        observer: EntityId,
        settings: PerceptionSettings,
        entity: EntitySnapshot,
    ) -> PerceivedEntity {
        let statuses = self.statuses.observations(entity.id(), self.tick);
        let threat_table =
            self.perceived_threat_table(entity.id(), settings.tier(PerceptionAxis::Threat));
        PerceivedEntity::from_snapshot(
            observer,
            settings,
            entity,
            &statuses,
            self.threat_target(entity.id()),
            &threat_table,
        )
    }

    fn perceived_threat_table(
        &self,
        owner: EntityId,
        tier: ObservationTier,
    ) -> Vec<(EntityId, u64)> {
        if tier == ObservationTier::None {
            return Vec::new();
        }
        let Some(owner_entity) = self.world.entity(owner) else {
            return Vec::new();
        };
        let mut candidates = self
            .threats
            .table(owner)
            .into_iter()
            .filter(|(target, threat)| {
                *threat > 0
                    && self.world.entity(*target).is_some_and(|entity| {
                        entity.is_alive() && owner_entity.faction().is_hostile_to(entity.faction())
                    })
            })
            .collect::<Vec<_>>();
        candidates.sort_by(|(left_id, left_threat), (right_id, right_threat)| {
            right_threat
                .cmp(left_threat)
                .then_with(|| left_id.cmp(right_id))
        });
        candidates
    }

    pub fn project_events(
        &self,
        observer: EntityId,
        events: &[SimulationEvent],
    ) -> Result<Vec<PerceivedEvent>, PerceptionError> {
        let sense_level = self.perception_settings(observer)?.sense_level();
        let mut projected = Vec::with_capacity(events.len());
        for event in events {
            let (target, kind, requested, effective, overheal) = match *event {
                SimulationEvent::Damaged {
                    target,
                    requested,
                    effective,
                } => (
                    target,
                    PerceivedEventKind::Damaged,
                    requested,
                    effective,
                    None,
                ),
                SimulationEvent::Healed {
                    target,
                    requested,
                    effective,
                    overheal,
                    ..
                } => (
                    target,
                    PerceivedEventKind::Healed,
                    requested,
                    effective,
                    Some(overheal),
                ),
            };
            if self.world.entity(target).is_none() {
                return Err(PerceptionError::UnknownTarget(target));
            }
            let visible = sense_level == SenseLevel::Precise || target == observer;
            projected.push(PerceivedEvent {
                target,
                kind,
                requested: visible.then_some(requested),
                effective: visible.then_some(effective),
                overheal: visible.then_some(overheal).flatten(),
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

    pub fn start_combat_session(
        &mut self,
        allies: &[EntityId],
        enemies: &[EntityId],
    ) -> Result<(), CombatSessionError> {
        self.combat_session
            .start(&self.world, self.tick, allies, enemies)?;
        self.normal_attack_schedules.clear();
        self.normal_attack_stopped_targets.clear();
        let roster = allies
            .iter()
            .chain(enemies)
            .copied()
            .collect::<BTreeSet<_>>();
        self.active_npc_session_actors = self
            .npc_actors
            .keys()
            .filter(|actor| roster.contains(actor))
            .copied()
            .collect();
        Ok(())
    }

    pub fn start_combat_session_with_content(
        &mut self,
        content: &ContentPack,
        allies: &[EntityId],
        enemies: &[EntityId],
    ) -> Result<(), CombatSessionError> {
        self.start_combat_session(allies, enemies)?;
        for &actor in allies {
            if let Some(role) = progression_role_for_registration(self.field_actors.get(&actor)) {
                self.initialize_progression_actor(content, actor, role);
            }
        }
        self.attach_combat_content(content, allies, enemies);
        Ok(())
    }

    /// Returns generic role-distance samples for the navigation adapter to inspect.
    pub fn combat_session_summary(&self) -> Option<CombatSessionSummary> {
        self.combat_session.summary(self.tick)
    }

    /// Detailed actor statistics become available only after the session ends.
    pub fn combat_report(&self) -> Option<&CombatReport> {
        self.combat_session.report()
    }

    fn finalize_finished_session_rewards(&mut self, content: &ContentPack) {
        let Some(context) = self.combat_session.reward_context() else {
            return;
        };
        let Some(report) = self.combat_session.report() else {
            return;
        };
        let defeated_monsters = if report.outcome() == CombatOutcome::Victory {
            context
                .candidates
                .iter()
                .map(|candidate| RewardedMonster {
                    actor: candidate.actor,
                    definition_id: candidate.definition_id.clone(),
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let mut summary = CombatRewardSummary {
            session_id: context.session_id,
            defeated_monsters,
            recipients: Vec::new(),
            failure: None,
        };
        let skipped = if report.outcome() != CombatOutcome::Victory {
            Some(RewardFailure::SessionNotVictory)
        } else if self.practice_access {
            Some(RewardFailure::PracticeFixture)
        } else if context.diagnostic_effects_used {
            Some(RewardFailure::DiagnosticEffectsUsed)
        } else if context.contributing_allies.is_empty() {
            Some(RewardFailure::NoEligibleContribution)
        } else {
            None
        };
        if let Some(failure) = skipped {
            summary.failure = Some(failure);
            self.combat_session.finalize_rewards(summary);
            return;
        }
        let Some(rules) = content.progression() else {
            summary.failure = Some(RewardFailure::ProgressionRecordMissing);
            self.combat_session.finalize_rewards(summary);
            return;
        };
        let mut allies = context.allies;
        allies.sort_unstable();
        if allies
            .iter()
            .any(|actor| !self.progression.contains_key(actor))
        {
            summary.failure = Some(RewardFailure::ProgressionRecordMissing);
            self.combat_session.finalize_rewards(summary);
            return;
        }
        let item_caps = content
            .items()
            .filter_map(|(id, definition)| {
                definition
                    .stack_cap()
                    .map(|stack_cap| (id.to_owned(), stack_cap))
            })
            .collect::<BTreeMap<_, _>>();
        let mut session_capacity_failure = false;
        for actor in allies {
            let mut base_xp = 0_u64;
            let mut job_xp = 0_u64;
            let mut currency = 0_u64;
            let mut items = BTreeMap::<String, u32>::new();
            let mut overflow = false;
            for candidate in &context.candidates {
                base_xp = base_xp.saturating_add(candidate.reward.base_xp());
                job_xp = job_xp.saturating_add(candidate.reward.job_xp());
                let Some(total_currency) = currency.checked_add(candidate.reward.currency()) else {
                    overflow = true;
                    break;
                };
                currency = total_currency;
                let Some(table_id) = candidate.reward.loot_table_id() else {
                    continue;
                };
                let Some(table) = content.loot_table(table_id) else {
                    overflow = true;
                    break;
                };
                for (drop_index, entry) in table.entries().iter().enumerate() {
                    if stable_reward_roll(
                        rules.reward_seed(),
                        context.session_id,
                        candidate.actor,
                        actor,
                        drop_index as u64,
                    ) % 10_000
                        >= u64::from(entry.chance_basis_points())
                    {
                        continue;
                    }
                    let count = items.entry(entry.item_id().to_owned()).or_default();
                    let Some(total_count) = count.checked_add(entry.count()) else {
                        overflow = true;
                        break;
                    };
                    *count = total_count;
                }
                if overflow {
                    break;
                }
            }
            let can_receive = !overflow
                && self
                    .progression
                    .get(&actor)
                    .is_some_and(|record| record.can_receive(rules, currency, &items, &item_caps));
            if !can_receive {
                session_capacity_failure = true;
                summary.recipients.push(RewardRecipientSummary {
                    actor,
                    granted: false,
                    base_xp: 0,
                    job_xp: 0,
                    currency: 0,
                    items: BTreeMap::new(),
                    base_levels_gained: 0,
                    job_levels_gained: 0,
                    failure: Some(RewardFailure::CapacityExceeded),
                });
                continue;
            }
            let record = self
                .progression
                .get_mut(&actor)
                .expect("all reward actors were validated");
            record.receive(currency, &items);
            let gain = record.apply_xp(rules, base_xp, job_xp);
            summary.recipients.push(RewardRecipientSummary {
                actor,
                granted: true,
                base_xp: gain.base_xp(),
                job_xp: gain.job_xp(),
                currency,
                items,
                base_levels_gained: gain.base_levels_gained(),
                job_levels_gained: gain.job_levels_gained(),
                failure: None,
            });
        }
        if session_capacity_failure {
            summary.failure = Some(RewardFailure::CapacityExceeded);
        }
        self.combat_session.finalize_rewards(summary);
    }

    pub fn request_combat_retreat(&mut self) -> bool {
        let accepted = self.combat_session.request_retreat();
        if accepted {
            self.party_state.set_order(PartyOrder::Retreat);
            self.party_state.set_autonomous_hunting(
                false,
                crate::AutonomousHuntingState::Return,
                "撤退中は新規pullを停止",
                self.tick,
            );
            self.field_aggro_grace_until_tick = self.tick.saturating_add(80);
            self.field_aggro_requires_clear = true;
            let mut events = Vec::new();
            self.cancel_session_casts(&mut events);
            self.pending_combat_events.extend(events);
            self.restore_npc_following();
        }
        accepted
    }

    /// Applies Phase 1 raw effects through the explicit diagnostic path.
    pub fn advance_diagnostic_tick(
        &mut self,
        commands: &[DiagnosticCommand],
    ) -> Result<TickResult, SimulationError> {
        self.advance_tick_number()?;
        let mut internal_effects = Vec::new();
        let mut combat_events = std::mem::take(&mut self.pending_combat_events);
        self.combat_session.mark_diagnostic_effects_used();
        let (events, rejections) = self.apply_diagnostic_commands(commands, &mut internal_effects);
        combat_events.extend(std::mem::take(&mut self.pending_combat_events));
        self.refresh_threat_targets();
        if self
            .combat_session
            .finish_tick(&self.world, self.tick, &internal_effects)
        {
            self.cleanup_finished_session(&mut combat_events);
        }
        self.advance_field_despawns();
        self.refresh_npc_actor_states();
        Ok(self.result(
            events,
            rejections,
            combat_events,
            Vec::new(),
            internal_effects,
            Vec::new(),
        ))
    }

    /// Advances one 20Hz combat tick, completing casts before ordered new requests.
    pub fn advance_combat_tick(
        &mut self,
        content: &ContentPack,
        requests: &[CombatRequest],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        self.advance_combat_tick_with_diagnostics(content, requests, &[], line_of_sight)
    }

    /// Core combat tick with an explicitly separate debug/diagnostic effect list.
    pub fn advance_combat_tick_with_diagnostics(
        &mut self,
        content: &ContentPack,
        requests: &[CombatRequest],
        diagnostics: &[DiagnosticCommand],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        self.advance_combat_tick_with_training(content, requests, diagnostics, &[], line_of_sight)
    }

    /// Combat tick with explicit debug-only training commands in addition to raw diagnostics.
    pub fn advance_combat_tick_with_training(
        &mut self,
        content: &ContentPack,
        requests: &[CombatRequest],
        diagnostics: &[DiagnosticCommand],
        training_commands: &[TrainingCommand],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        let spatial = NpcSpatialSnapshot::new();
        let mut provider = BuiltinRoutineProvider;
        let mut routine_failures = Vec::new();
        self.advance_combat_tick_inner(
            content,
            requests,
            CombatTickInputs {
                diagnostics,
                training_commands,
            },
            line_of_sight,
            &spatial,
            RoutineTickPolicy {
                enabled: false,
                provider: &mut provider,
                failures: &mut routine_failures,
            },
        )
    }

    /// Advances NPC decisions and ordinary player requests through the same core tick.
    pub fn advance_autonomous_combat_tick(
        &mut self,
        content: &ContentPack,
        player_requests: &[CombatRequest],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        self.advance_autonomous_combat_tick_with_training(
            content,
            player_requests,
            &[],
            &[],
            line_of_sight,
        )
    }

    pub fn advance_autonomous_combat_tick_with_training(
        &mut self,
        content: &ContentPack,
        player_requests: &[CombatRequest],
        diagnostics: &[DiagnosticCommand],
        training_commands: &[TrainingCommand],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        // This convenience path is the intentionally simplified CLI/test adapter.
        let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
        self.advance_autonomous_combat_tick_with_training_and_spatial(
            content,
            player_requests,
            diagnostics,
            training_commands,
            line_of_sight,
            &spatial,
        )
    }

    pub fn advance_autonomous_combat_tick_with_spatial(
        &mut self,
        content: &ContentPack,
        player_requests: &[CombatRequest],
        line_of_sight: &LineOfSightResults,
        spatial: &NpcSpatialSnapshot,
    ) -> Result<TickResult, SimulationError> {
        self.advance_autonomous_combat_tick_with_training_and_spatial(
            content,
            player_requests,
            &[],
            &[],
            line_of_sight,
            spatial,
        )
    }

    pub fn advance_autonomous_combat_tick_with_training_and_spatial(
        &mut self,
        content: &ContentPack,
        player_requests: &[CombatRequest],
        diagnostics: &[DiagnosticCommand],
        training_commands: &[TrainingCommand],
        line_of_sight: &LineOfSightResults,
        spatial: &NpcSpatialSnapshot,
    ) -> Result<TickResult, SimulationError> {
        let mut provider = BuiltinRoutineProvider;
        let mut routine_failures = Vec::new();
        self.advance_combat_tick_inner(
            content,
            player_requests,
            CombatTickInputs {
                diagnostics,
                training_commands,
            },
            line_of_sight,
            spatial,
            RoutineTickPolicy {
                enabled: true,
                provider: &mut provider,
                failures: &mut routine_failures,
            },
        )
    }

    /// Advances the ordinary core tick while injecting a typed routine provider. Combat
    /// requests still pass through the same validation and application path as legacy APIs.
    pub fn advance_autonomous_combat_tick_with_provider(
        &mut self,
        content: &ContentPack,
        player_requests: &[CombatRequest],
        line_of_sight: &LineOfSightResults,
        spatial: &NpcSpatialSnapshot,
        provider: &mut dyn RoutineProvider,
    ) -> Result<RoutineTickResult, SimulationError> {
        self.advance_autonomous_combat_tick_with_training_and_spatial_and_provider(
            content,
            player_requests,
            &[],
            &[],
            line_of_sight,
            spatial,
            provider,
        )
    }

    /// Advances the normal typed-provider tick while retaining the existing diagnostic,
    /// training, and spatial adapter inputs used by the ordinary GDExtension boundary.
    #[allow(clippy::too_many_arguments)]
    pub fn advance_autonomous_combat_tick_with_training_and_spatial_and_provider(
        &mut self,
        content: &ContentPack,
        player_requests: &[CombatRequest],
        diagnostics: &[DiagnosticCommand],
        training_commands: &[TrainingCommand],
        line_of_sight: &LineOfSightResults,
        spatial: &NpcSpatialSnapshot,
        provider: &mut dyn RoutineProvider,
    ) -> Result<RoutineTickResult, SimulationError> {
        let mut routine_failures = Vec::new();
        let tick = self.advance_combat_tick_inner(
            content,
            player_requests,
            CombatTickInputs {
                diagnostics,
                training_commands,
            },
            line_of_sight,
            spatial,
            RoutineTickPolicy {
                enabled: true,
                provider,
                failures: &mut routine_failures,
            },
        )?;
        Ok(RoutineTickResult::new(tick, routine_failures))
    }

    fn advance_combat_tick_inner(
        &mut self,
        content: &ContentPack,
        requests: &[CombatRequest],
        inputs: CombatTickInputs<'_>,
        line_of_sight: &LineOfSightResults,
        spatial: &NpcSpatialSnapshot,
        routine: RoutineTickPolicy<'_>,
    ) -> Result<TickResult, SimulationError> {
        self.advance_tick_number()?;
        self.ground_units
            .retain(|_, unit| unit.expires_at_tick() > self.tick);
        let mut events = Vec::new();
        let mut internal_effects = Vec::new();
        let mut combat_events = std::mem::take(&mut self.pending_combat_events);
        let mut combat_rejections = Vec::new();

        if !inputs.diagnostics.is_empty() || !inputs.training_commands.is_empty() {
            self.combat_session.mark_diagnostic_effects_used();
        }

        self.advance_status_effects(content, &mut events, &mut internal_effects);
        self.process_natural_mana_recovery(content);
        self.advance_autonomous_hunting(
            content,
            line_of_sight,
            spatial,
            &mut *routine.provider,
            &mut *routine.failures,
        );
        self.process_field_aggro(content, line_of_sight);
        self.request_field_leash_retreat(content);
        let retreat_pending = self.combat_session.retreat_requested();
        if retreat_pending {
            self.cancel_session_casts(&mut combat_events);
        } else {
            self.cancel_invalid_or_moved_casts(&mut combat_events);
            self.complete_due_casts(
                content,
                line_of_sight,
                &mut events,
                &mut internal_effects,
                &mut combat_events,
            );
        }
        let npc_requests = if routine.enabled && !retreat_pending {
            self.decide_npc_actions(
                content,
                line_of_sight,
                spatial,
                &mut *routine.provider,
                &mut *routine.failures,
            )
        } else {
            Vec::new()
        };
        let (diagnostic_events, rejections) =
            self.apply_diagnostic_commands(inputs.diagnostics, &mut internal_effects);
        events.extend(diagnostic_events);
        for command in inputs.training_commands {
            match command {
                TrainingCommand::Damage {
                    source,
                    target,
                    amount,
                } => {
                    if self
                        .world
                        .entity(*source)
                        .is_some_and(|entity| entity.is_alive())
                        && self
                            .world
                            .entity(*target)
                            .is_some_and(|entity| entity.is_alive())
                    {
                        self.apply_damage_effect(
                            EffectAttribution {
                                source: *source,
                                skill_id: None,
                                status_id: None,
                            },
                            *target,
                            *amount,
                            content,
                            &mut events,
                            &mut internal_effects,
                        );
                    }
                }
                TrainingCommand::ApplyStatus {
                    source,
                    target,
                    status_id,
                } => {
                    self.apply_status_by_id(
                        content,
                        *source,
                        *target,
                        status_id,
                        None,
                        &mut internal_effects,
                    );
                }
            }
        }

        let session_requests: &[CombatRequest] = if retreat_pending { &[] } else { requests };
        let npc_request_start = session_requests.len();
        let mut queued_teleports = Vec::new();
        for (request_index, request) in session_requests.iter().chain(&npc_requests).enumerate() {
            match request {
                CombatRequest::NormalAttack { actor, target } => {
                    if request_index >= npc_request_start
                        && self.normal_attack_stopped_targets.get(actor) == Some(target)
                    {
                        continue;
                    }
                    self.order_normal_attack(
                        *actor,
                        *target,
                        request_index,
                        &mut combat_rejections,
                        content,
                    );
                }
                CombatRequest::StopNormalAttack { actor } => {
                    self.stop_normal_attack(*actor);
                }
                CombatRequest::UseSkill {
                    actor,
                    target,
                    skill_id,
                    ..
                } if self.is_npc_normal_attack_skill(content, *actor, skill_id)
                    && !(request_index >= npc_request_start
                        && self.normal_attack_stopped_targets.get(actor) == Some(target)) =>
                {
                    self.order_normal_attack(
                        *actor,
                        *target,
                        request_index,
                        &mut combat_rejections,
                        content,
                    );
                }
                CombatRequest::CancelCast { actor } => {
                    if self.world.entity(*actor).is_none() {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            None,
                            CombatRejectionReason::UnknownActor,
                        ));
                    } else if self
                        .world
                        .entity(*actor)
                        .is_some_and(|entity| !entity.is_alive())
                    {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            None,
                            CombatRejectionReason::ActorDead,
                        ));
                    } else if let Some(cast) = self
                        .combatants
                        .get_mut(actor)
                        .and_then(|state| state.cast.take())
                    {
                        combat_events.push(CombatEvent::CastCancelled {
                            actor: *actor,
                            target: cast.target,
                            skill_id: cast.skill_id,
                            reason: CastCancelReason::Manual,
                        });
                    } else {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            None,
                            CombatRejectionReason::NoCastToCancel,
                        ));
                    }
                }
                CombatRequest::UseSkill {
                    actor,
                    target,
                    skill_id,
                    skill_rank,
                } => {
                    let skill_rank = match self.validate_skill_request(
                        SkillRequestValidation {
                            actor: *actor,
                            target: *target,
                            skill_id,
                            requested_rank: *skill_rank,
                            check_readiness: true,
                        },
                        content,
                        line_of_sight,
                    ) {
                        Ok(rank) => rank,
                        Err(reason) => {
                            combat_rejections.push(rejected(
                                request_index,
                                *actor,
                                Some(*target),
                                Some(skill_id.clone()),
                                reason,
                            ));
                            continue;
                        }
                    };
                    let skill = content
                        .skill(skill_id)
                        .expect("skill was validated")
                        .clone();
                    if let Some(transfer) = skill.world_transfer() {
                        let reason = match transfer {
                            crate::SkillWorldTransfer::Teleport => {
                                CombatRejectionReason::TeleportDestinationUnavailable
                            }
                            crate::SkillWorldTransfer::WarpPortal => {
                                CombatRejectionReason::WarpPortalDestinationUnavailable
                            }
                        };
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            Some(*target),
                            Some(skill_id.clone()),
                            reason,
                        ));
                        continue;
                    }
                    let rank_parameters = skill
                        .rank_parameters(skill_rank)
                        .expect("skill rank was validated");
                    let cast_ticks = if skill.dex_cast_reduction() {
                        crate::formulas::pre_renewal::dex_scaled_cast_ticks(
                            rank_parameters.cast_ticks(),
                            self.actor_effective_stats(content, *actor).dexterity(),
                        )
                    } else {
                        rank_parameters.cast_ticks()
                    };
                    let completes_at_tick = self.tick.saturating_add(u64::from(cast_ticks));
                    let actor_position = self
                        .world
                        .entity(*actor)
                        .expect("actor was validated")
                        .position();
                    self.combatants
                        .get_mut(actor)
                        .expect("live actors have combat state")
                        .gcd_until_tick = self
                        .tick
                        .saturating_add(u64::from(rank_parameters.gcd_ticks()));
                    combat_events.push(CombatEvent::CastStarted {
                        actor: *actor,
                        target: *target,
                        skill_id: skill_id.clone(),
                        skill_rank,
                        completes_at_tick,
                    });
                    if cast_ticks == 0 {
                        if let Err(reason) = self.resolve_skill(
                            *actor,
                            *target,
                            skill_id,
                            skill_rank,
                            content,
                            line_of_sight,
                            &mut events,
                            &mut internal_effects,
                        ) {
                            combat_events.push(CombatEvent::CastCancelled {
                                actor: *actor,
                                target: *target,
                                skill_id: skill_id.clone(),
                                reason: CastCancelReason::InvalidAtCompletion(reason),
                            });
                        } else {
                            combat_events.push(CombatEvent::CastCompleted {
                                actor: *actor,
                                target: *target,
                                skill_id: skill_id.clone(),
                                skill_rank,
                            });
                        }
                    } else {
                        let area = skill.area_targeting().map(|targeting| {
                            self.snapshot_area_cast(*actor, *target, targeting, completes_at_tick)
                                .expect("validated live area caster and target have positions")
                        });
                        self.combatants
                            .get_mut(actor)
                            .expect("live actors have combat state")
                            .cast = Some(ActiveCast {
                            skill_id: skill_id.clone(),
                            skill_rank,
                            target_rule: skill.target(),
                            target: *target,
                            start_position: actor_position,
                            started_at_tick: self.tick,
                            completes_at_tick,
                            interrupt_on_movement: skill.interrupt_on_movement(),
                            area,
                            ground_position: None,
                            warp_destination: None,
                        });
                    }
                }
                CombatRequest::UseSkillAtGround {
                    actor,
                    position,
                    skill_id,
                    skill_rank,
                } => {
                    if content.skill(skill_id).is_some_and(|skill| {
                        skill.world_transfer() == Some(crate::SkillWorldTransfer::WarpPortal)
                    }) {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            Some(skill_id.clone()),
                            CombatRejectionReason::WarpPortalDestinationUnavailable,
                        ));
                        continue;
                    }
                    let validated_rank = match self.validate_ground_skill_request(
                        *actor,
                        *position,
                        skill_id,
                        *skill_rank,
                        content,
                        line_of_sight,
                    ) {
                        Ok(rank) => rank,
                        Err(reason) => {
                            combat_rejections.push(rejected(
                                request_index,
                                *actor,
                                None,
                                Some(skill_id.clone()),
                                reason,
                            ));
                            continue;
                        }
                    };
                    if let Err(reason) = self.place_ground_skill(
                        *actor,
                        *position,
                        skill_id,
                        validated_rank,
                        content,
                        &mut internal_effects,
                        &mut combat_events,
                    ) {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            Some(skill_id.clone()),
                            reason,
                        ));
                    }
                }
                CombatRequest::Teleport {
                    actor,
                    destination,
                    skill_rank,
                    placement,
                } => queued_teleports.push((
                    request_index,
                    *actor,
                    *destination,
                    *skill_rank,
                    placement.clone(),
                )),
                CombatRequest::WarpPortal {
                    actor,
                    destination,
                    skill_rank,
                    position,
                } => {
                    if let Err(reason) = self.start_warp_portal_cast(
                        *actor,
                        *destination,
                        *skill_rank,
                        *position,
                        content,
                        line_of_sight,
                        &mut combat_events,
                        &mut internal_effects,
                    ) {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            Some(*actor),
                            Some("al_warp".to_owned()),
                            reason,
                        ));
                    }
                }
                CombatRequest::RegisterWarpMemo { actor } => {
                    match self.apply_register_warp_memo(*actor) {
                        Ok(slot) => combat_events.push(CombatEvent::WarpMemoRegistered {
                            actor: *actor,
                            slot,
                        }),
                        Err(reason) => combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            Some("al_warp".to_owned()),
                            reason,
                        )),
                    }
                }
                CombatRequest::UseItem { actor, item_id } => {
                    if let Err(reason) = self.apply_use_item_request(
                        content,
                        *actor,
                        item_id,
                        &mut events,
                        &mut internal_effects,
                    ) {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            Some(item_id.clone()),
                            reason,
                        ));
                    }
                }
            }
        }

        if !retreat_pending {
            self.resolve_due_normal_attacks(
                content,
                line_of_sight,
                &mut events,
                &mut combat_events,
                &mut internal_effects,
            );
        }

        let mut world_transfers = Vec::new();
        if !retreat_pending {
            for (request_index, actor, destination, skill_rank, placement) in queued_teleports {
                match self.apply_teleport(
                    content,
                    actor,
                    destination,
                    skill_rank,
                    &placement,
                    &mut internal_effects,
                ) {
                    Ok(transfer) => world_transfers.push(transfer),
                    Err(reason) => combat_rejections.push(rejected(
                        request_index,
                        actor,
                        Some(actor),
                        Some("al_teleport".to_owned()),
                        reason,
                    )),
                }
            }
        }

        if !retreat_pending {
            self.process_warp_portal_entries(&mut world_transfers);
        }

        self.cancel_invalid_or_moved_casts(&mut combat_events);
        combat_events.extend(std::mem::take(&mut self.pending_combat_events));
        self.refresh_threat_targets();
        self.advance_boss_phases(content, &mut combat_events);
        let session_finished =
            self.combat_session
                .finish_tick(&self.world, self.tick, &internal_effects);
        self.finalize_finished_session_rewards(content);
        if session_finished {
            self.cleanup_finished_session(&mut combat_events);
        }
        self.advance_field_lifecycle(content);
        self.advance_boss_retirement(content);
        self.refresh_npc_actor_states();
        if self.combat_session.rosters().is_none() {
            self.refresh_noncombat_party_actions();
        }
        self.update_field_monster_idle_actions(content, spatial);
        Ok(self.result(
            events,
            rejections,
            combat_events,
            combat_rejections,
            internal_effects,
            world_transfers,
        ))
    }

    pub fn combat_status(&self, actor: EntityId) -> Option<CombatStatus> {
        let entity = self.world.entity(actor)?;
        let state = self.combatants.get(&actor)?;
        let remaining =
            |until: u64| until.saturating_sub(self.tick).min(u64::from(u32::MAX)) as u32;
        Some(CombatStatus {
            current_mp: entity.mana().current_mp(),
            maximum_mp: entity.mana().maximum_mp(),
            cast: state.cast.as_ref().map(|cast| CastProgress {
                skill_id: cast.skill_id.clone(),
                skill_rank: cast.skill_rank,
                target: cast.target,
                started_at_tick: cast.started_at_tick,
                completes_at_tick: cast.completes_at_tick,
            }),
            global_cooldown_remaining_ticks: remaining(state.gcd_until_tick),
            recovery_remaining_ticks: remaining(state.recovery_until_tick),
            cooldowns: state
                .cooldowns
                .iter()
                .map(|(skill, until)| (skill.clone(), remaining(*until)))
                .collect(),
        })
    }

    /// Returns the core-owned current threat target for this actor.
    pub fn threat_target(&self, actor: EntityId) -> Option<EntityId> {
        self.threat_targets.get(&actor).copied()
    }

    /// Explicit internal diagnostic accessor; adapters should expose only target selection.
    pub fn threat_for_internal(&self, actor: EntityId, target: EntityId) -> u64 {
        self.threats.threat_for(actor, target)
    }

    /// Explicit internal diagnostic snapshot in EntityId order.
    pub fn threat_table_internal(&self, actor: EntityId) -> Vec<(EntityId, u64)> {
        self.threats.table(actor)
    }

    /// Ends this actor's engagement and removes its rows from every other table.
    pub fn clear_engagement(&mut self, actor: EntityId) -> bool {
        let changed = self.threats.clear_actor(actor);
        self.refresh_threat_targets();
        changed
    }

    /// Ends only the relationship between two actors, retaining their other engagements.
    pub fn clear_engagement_pair(&mut self, left: EntityId, right: EntityId) -> bool {
        let changed = self.threats.clear_engagement_pair(left, right);
        self.refresh_threat_targets();
        changed
    }

    /// Explicit demo-only reset for repeated resource-use practice.
    pub fn reset_training_state(&mut self) {
        if !self.practice_access {
            return;
        }
        for entity in self.world.entities() {
            self.perception_settings
                .insert(entity.id(), PerceptionSettings::default());
        }
        for entity in self.world.entities() {
            if let Some(health) = self.world.health_mut(entity.id()) {
                health.reset_to_max();
            }
            if let Some(mana) = self.world.mana_mut(entity.id()) {
                mana.reset();
            }
            if let Some(state) = self.combatants.get_mut(&entity.id()) {
                *state = CombatantState::default();
            }
        }
        self.statuses = StatusStore::default();
        self.ground_units.clear();
        self.threats = ThreatStore::default();
        self.threat_targets.clear();
        self.pending_combat_events.clear();
        self.normal_attack_schedules.clear();
        self.normal_attack_stopped_targets.clear();
        self.combat_session.reset();
        self.party_state = PartyState::default();
        self.npc_actors.clear();
        self.restore_npc_following();
        self.active_npc_session_actors.clear();
        self.facings.clear();
        for entity in self.world.entities() {
            self.facings.insert(entity.id(), default_facing());
        }
    }

    fn refresh_threat_targets(&mut self) {
        let mut owners = self.threats.owners();
        owners.extend(self.threat_targets.keys().copied());
        owners.sort_unstable();
        owners.dedup();
        for owner in owners {
            let current = self.threat_targets.get(&owner).copied();
            match self.threats.select_target(&self.world, owner, current) {
                Some(target) => {
                    self.threat_targets.insert(owner, target);
                }
                None => {
                    self.threat_targets.remove(&owner);
                }
            }
        }
    }

    fn cancel_session_casts(&mut self, combat_events: &mut Vec<CombatEvent>) {
        let actors = if let Some((allies, enemies)) = self.combat_session.rosters() {
            allies.iter().chain(enemies).copied().collect::<Vec<_>>()
        } else {
            self.combat_session
                .report()
                .map(|report| {
                    report
                        .actor_reports()
                        .map(|actor| actor.actor())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        for actor in actors {
            if let Some(cast) = self
                .combatants
                .get_mut(&actor)
                .and_then(|state| state.cast.take())
            {
                combat_events.push(CombatEvent::CastCancelled {
                    actor,
                    target: cast.target,
                    skill_id: cast.skill_id,
                    reason: CastCancelReason::SessionEnded,
                });
            }
        }
    }

    fn cleanup_finished_session(&mut self, combat_events: &mut Vec<CombatEvent>) {
        self.normal_attack_schedules.clear();
        self.normal_attack_stopped_targets.clear();
        let finished_boss_encounter = self.combat_session.report().is_some_and(|report| {
            report
                .actor_reports()
                .any(|actor| self.is_boss_actor(actor.actor()))
        });
        if finished_boss_encounter
            && let Some(outcome) = self.combat_session.report().map(|report| report.outcome())
        {
            self.cleanup_boss_encounters_for_outcome(outcome);
        }
        let ended_as_retreat = self
            .combat_session
            .report()
            .is_some_and(|report| report.outcome() == CombatOutcome::Retreat);
        if ended_as_retreat {
            self.field_aggro_grace_until_tick = self.tick.saturating_add(80);
            self.field_aggro_requires_clear = true;
            for runtime in self.field_spawns.values_mut() {
                for (actor, active) in &mut runtime.active {
                    if self.active_npc_session_actors.contains(actor) {
                        active.returning_home = true;
                    }
                }
            }
        }
        let actors = self
            .combat_session
            .report()
            .map(|report| {
                report
                    .actor_reports()
                    .map(|actor| actor.actor())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        self.cancel_session_casts(combat_events);
        for actor in actors {
            self.threats.clear_actor(actor);
        }
        self.refresh_threat_targets();
        self.restore_npc_following();
        self.active_npc_session_actors.clear();
    }

    fn record_health_transition(
        &mut self,
        actor: EntityId,
        hp_before: u32,
        hp_after: u32,
        reviver: Option<EntityId>,
        reportable: bool,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) {
        match (hp_before > 0, hp_after > 0) {
            (true, false) => {
                if reportable {
                    self.combat_session.record_knockout(actor);
                }
                self.cleanup_actor_state(actor, internal_effects);
                self.interrupt_casts_for_knockout(actor);
                self.pending_combat_events
                    .push(CombatEvent::KnockedOut { actor });
            }
            (false, true) => {
                if let Some(source) = reviver {
                    self.pending_combat_events.push(CombatEvent::Revived {
                        source,
                        target: actor,
                    });
                }
            }
            _ => {}
        }
    }

    fn interrupt_casts_for_knockout(&mut self, actor: EntityId) {
        let mut cancelled = Vec::new();
        if let Some(cast) = self
            .combatants
            .get_mut(&actor)
            .and_then(|state| state.cast.take())
        {
            cancelled.push(CombatEvent::CastCancelled {
                actor,
                target: cast.target,
                skill_id: cast.skill_id,
                reason: CastCancelReason::ActorDead,
            });
        }

        for (&caster, state) in &mut self.combatants {
            if caster == actor
                || !state.cast.as_ref().is_some_and(|cast| {
                    cast.target == actor
                        && cast.area.is_none()
                        && cast.target_rule != TargetRule::FriendlyKnockedOut
                })
            {
                continue;
            }
            if let Some(cast) = state.cast.take() {
                cancelled.push(CombatEvent::CastCancelled {
                    actor: caster,
                    target: actor,
                    skill_id: cast.skill_id,
                    reason: CastCancelReason::TargetUnavailable,
                });
            }
        }
        self.pending_combat_events.extend(cancelled);
    }

    fn advance_tick_number(&mut self) -> Result<(), SimulationError> {
        self.tick = self
            .tick
            .checked_add(1)
            .ok_or(SimulationError::TickOverflow)?;
        self.process_party_rest_tick();
        Ok(())
    }

    fn apply_diagnostic_commands(
        &mut self,
        commands: &[DiagnosticCommand],
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> (Vec<SimulationEvent>, Vec<RejectedCommand>) {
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
            if self.world.health_mut(target).is_none() {
                rejections.push(RejectedCommand {
                    command_index,
                    target,
                    reason: RejectionReason::UnknownEntity,
                });
                continue;
            }
            match command {
                DiagnosticCommand::Damage { amount, .. } => {
                    let (hp_before, effective, hp_after) = {
                        let health = self
                            .world
                            .health_mut(target)
                            .expect("target existence was checked");
                        let hp_before = health.current_hp();
                        let effective = health.apply_damage(amount);
                        (hp_before, effective, health.current_hp())
                    };
                    if effective > 0 {
                        events.push(SimulationEvent::Damaged {
                            target,
                            requested: amount,
                            effective,
                        });
                    }
                    self.record_health_transition(
                        target,
                        hp_before,
                        hp_after,
                        None,
                        false,
                        internal_effects,
                    );
                }
                DiagnosticCommand::Heal { amount, .. } => {
                    let outcome = self
                        .world
                        .health_mut(target)
                        .expect("target existence was checked")
                        .apply_healing(amount);
                    if outcome.effective() > 0 {
                        events.push(SimulationEvent::Healed {
                            target,
                            hp_before: outcome.hp_before(),
                            hp_after: outcome.hp_after(),
                            requested: amount,
                            effective: outcome.effective(),
                            overheal: outcome.overheal(),
                        });
                    }
                }
            }
        }
        (events, rejections)
    }

    fn result(
        &self,
        events: Vec<SimulationEvent>,
        rejections: Vec<RejectedCommand>,
        combat_events: Vec<CombatEvent>,
        combat_rejections: Vec<RejectedCombatRequest>,
        internal_effects: Vec<InternalEffectEvent>,
        world_transfers: Vec<WorldTransfer>,
    ) -> TickResult {
        TickResult {
            snapshot: self.snapshot(),
            events,
            rejections,
            combat_events,
            combat_rejections,
            internal_effects,
            observer_settings: self.perception_settings.clone(),
            world_transfers,
        }
    }
}

fn rejected(
    request_index: usize,
    actor: EntityId,
    target: Option<EntityId>,
    skill_id: Option<String>,
    reason: CombatRejectionReason,
) -> RejectedCombatRequest {
    RejectedCombatRequest {
        request_index,
        actor,
        target,
        skill_id,
        reason,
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

    fn phase4d_content() -> ContentPack {
        phase4d_content_with_player_luck(1)
    }

    fn phase4d_content_with_player_luck(player_luck: u8) -> ContentPack {
        let mut raw: serde_json::Value =
            serde_json::from_str(include_str!("../content/demo.json")).unwrap();
        let healer = raw["progression"]["classes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|class| class["id"] == "healer")
            .unwrap();
        healer["initial_stats"]["luk"] = serde_json::json!(player_luck);
        for monster in raw["monsters"].as_array_mut().unwrap() {
            match monster["id"].as_str().unwrap() {
                "slime" => {
                    monster["race"] = serde_json::json!("demon");
                    monster["base_level"] = serde_json::json!(1);
                }
                "forest_wolf" => {
                    monster["race"] = serde_json::json!("demon");
                    monster["base_level"] = serde_json::json!(99);
                }
                "forest_caster" => {
                    monster["race"] = serde_json::json!("undead");
                    monster["element"] = serde_json::json!("undead");
                    monster["base_level"] = serde_json::json!(1);
                }
                _ => {}
            }
        }
        ContentPack::load_json("phase4d-test.json", &raw.to_string()).unwrap()
    }

    fn phase4d_player(content: &ContentPack) -> (Simulation, EntityId) {
        let mut simulation = Simulation::new();
        let player = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(200, 200),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        simulation
            .register_field_actor(
                content,
                player,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "試験player"),
                None,
            )
            .unwrap();
        simulation.allocate_character_id(player).unwrap();
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&player).unwrap().apply_xp(
            rules,
            rules.base_xp_thresholds()[1],
            rules.job_xp_thresholds()[1],
        );
        (simulation, player)
    }

    fn phase4d_save_player() -> (ContentPack, Simulation, EntityId, EntityId) {
        let content = phase4d_content();
        let mut simulation = Simulation::new();
        let player = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                player,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "試験player"),
                None,
            )
            .unwrap();
        simulation.allocate_character_id(player).unwrap();
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&player).unwrap().apply_xp(
            rules,
            rules.base_xp_thresholds()[1],
            rules.job_xp_thresholds()[1],
        );
        phase4d_add_party(&content, &mut simulation, player);
        let enemy = phase4d_monster(
            &content,
            &mut simulation,
            "forest_wolf",
            WorldPosition::ZERO,
        );
        (content, simulation, player, enemy)
    }

    fn phase4d_learn_rank(
        content: &ContentPack,
        simulation: &mut Simulation,
        player: EntityId,
        skill_id: &str,
        rank: u8,
    ) {
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&player).unwrap().apply_xp(
            rules,
            0,
            *rules.job_xp_thresholds().last().unwrap(),
        );
        for node_rank in 1..=rank {
            phase4d_learn_node(
                content,
                simulation,
                player,
                &format!("acolyte_{skill_id}_rank_{node_rank}"),
            );
        }
    }

    fn phase4d_learn_node(
        content: &ContentPack,
        simulation: &mut Simulation,
        player: EntityId,
        node_id: &str,
    ) {
        let record = simulation.progression.get(&player).unwrap();
        let tree = content
            .skill_tree_for_job(record.class_id(), record.job())
            .unwrap();
        let node = tree.node(node_id).unwrap();
        let node_prerequisites = node.prerequisites().to_vec();
        let skill_prerequisites = node
            .skill_prerequisites()
            .iter()
            .map(|prerequisite| (prerequisite.skill_id().to_owned(), prerequisite.rank()))
            .collect::<Vec<_>>();
        for prerequisite_node in node_prerequisites {
            phase4d_learn_node(content, simulation, player, &prerequisite_node);
        }
        for (skill_id, required_rank) in skill_prerequisites {
            let current_rank = simulation
                .progression
                .get(&player)
                .unwrap()
                .learned_skill_rank(&skill_id);
            if current_rank < required_rank {
                let prerequisite_node = tree
                    .nodes()
                    .find(|candidate| {
                        matches!(
                            candidate.grant(),
                            crate::SkillTreeGrant::Skill {
                                skill_id: candidate_skill,
                                rank
                            } if candidate_skill == &skill_id && *rank == required_rank
                        )
                    })
                    .unwrap()
                    .id()
                    .to_owned();
                phase4d_learn_node(content, simulation, player, &prerequisite_node);
            }
        }
        if let crate::SkillTreeGrant::Skill { skill_id, rank } = node.grant() {
            if simulation
                .progression
                .get(&player)
                .unwrap()
                .learned_skill_rank(skill_id)
                >= *rank
            {
                return;
            }
        }
        simulation
            .learn_skill_node(content, player, node_id)
            .unwrap();
    }

    fn phase4d_monster(
        content: &ContentPack,
        simulation: &mut Simulation,
        definition_id: &str,
        position: WorldPosition,
    ) -> EntityId {
        let definition = content.monster(definition_id).unwrap();
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(definition.max_hp(), definition.max_hp()),
                Mana::new(definition.max_mp(), definition.max_mp()),
                Faction::Enemy,
                position,
            )
            .unwrap();
        simulation
            .register_field_actor(
                content,
                actor,
                FieldActorIdentity::new(
                    FieldActorKind::Monster,
                    definition_id,
                    definition.display_name(),
                ),
                Some(crate::NpcAssignment::new(
                    actor,
                    crate::NpcRole::Enemy,
                    None,
                )),
            )
            .unwrap();
        actor
    }

    fn phase4d_add_party(content: &ContentPack, simulation: &mut Simulation, player: EntityId) {
        for (role, definition_id, hp, mp) in [
            (crate::NpcRole::Tank, "tank", 180, 100),
            (crate::NpcRole::Melee, "melee", 110, 0),
            (crate::NpcRole::Mage, "mage", 120, 100),
        ] {
            let actor = simulation
                .spawn_entity_with_state(
                    Health::new(hp, hp),
                    Mana::new(mp, mp),
                    Faction::Ally,
                    WorldPosition::try_new(f32::from(role as u8 + 1), 0.0, 0.0).unwrap(),
                )
                .unwrap();
            simulation
                .register_field_actor(
                    content,
                    actor,
                    FieldActorIdentity::new(
                        FieldActorKind::PartyMember,
                        definition_id,
                        definition_id,
                    ),
                    Some(crate::NpcAssignment::new(actor, role, Some(player))),
                )
                .unwrap();
            simulation.allocate_character_id(actor).unwrap();
            simulation.party_roster.insert(actor);
        }
    }

    fn phase4d_normal_attack_damage(
        learned_rank: u8,
        selected_rank: u8,
        require_critical: bool,
    ) -> (
        u32,
        CombatRejectionReason,
        crate::formulas::pre_renewal::NormalAttackKind,
    ) {
        let content = phase4d_content_with_player_luck(if require_critical { 99 } else { 1 });
        let (mut simulation, player) = phase4d_player(&content);
        phase4d_learn_rank(
            &content,
            &mut simulation,
            player,
            "al_demonbane",
            learned_rank,
        );
        simulation
            .select_skill_rank(&content, player, "al_demonbane", selected_rank)
            .unwrap();
        let enemy = phase4d_monster(
            &content,
            &mut simulation,
            "slime",
            WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
        );
        simulation
            .start_combat_session(&[player], &[enemy])
            .unwrap();
        let mut los = LineOfSightResults::new();
        los.clear(player, enemy);
        let mut passive_rejection = None;
        for index in 0..300 {
            let requests = if index == 0 {
                vec![
                    CombatRequest::use_skill_at_rank(player, player, "al_demonbane", selected_rank),
                    CombatRequest::normal_attack(player, enemy),
                ]
            } else {
                Vec::new()
            };
            let result = simulation
                .advance_combat_tick(&content, &requests, &los)
                .unwrap();
            passive_rejection = passive_rejection.or_else(|| {
                result
                    .combat_rejections()
                    .iter()
                    .find(|rejection| rejection.skill_id() == Some("al_demonbane"))
                    .map(|rejection| rejection.reason())
            });
            if let Some(damage) = result.combat_events().iter().find_map(|event| match event {
                CombatEvent::NormalAttackResolved {
                    actor: source,
                    target,
                    kind,
                    effective_damage: Some(damage),
                    ..
                } if *source == player && *target == enemy => Some((*damage, *kind)),
                _ => None,
            }) {
                if !require_critical
                    || damage.1 == crate::formulas::pre_renewal::NormalAttackKind::CriticalHit
                {
                    return (
                        damage.0,
                        passive_rejection.expect("passive request is rejected before the attack"),
                        damage.1,
                    );
                }
            }
        }
        panic!("required normal attack did not land during the deterministic fixture")
    }

    fn phase4d_physical_skill_damage() -> u32 {
        let content = phase4d_content();
        let (mut simulation, player) = phase4d_player(&content);
        phase4d_learn_rank(&content, &mut simulation, player, "al_demonbane", 10);
        simulation.practice_access = true;
        let enemy = phase4d_monster(
            &content,
            &mut simulation,
            "slime",
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        );
        simulation
            .start_combat_session(&[player], &[enemy])
            .unwrap();
        let mut los = LineOfSightResults::new();
        los.clear(player, enemy);
        let result = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    enemy,
                    "tank_strike",
                    1,
                )],
                &los,
            )
            .unwrap();
        result
            .internal_effects()
            .iter()
            .find_map(|effect| match effect {
                InternalEffectEvent::Damage {
                    source,
                    target,
                    skill_id: Some(skill_id),
                    requested,
                    ..
                } if *source == player && *target == enemy && skill_id == "tank_strike" => {
                    Some(*requested)
                }
                _ => None,
            })
            .expect("physical CombatRequest resolves into the shared damage path")
    }

    fn phase4d_status_roll(tick: u64, actor: EntityId, target: EntityId, rank: u8) -> u32 {
        let mut value = tick
            ^ actor.as_u64().rotate_left(17)
            ^ target.as_u64().rotate_left(39)
            ^ u64::from(rank).rotate_left(53);
        value ^= value >> 30;
        value = value.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value ^= value >> 27;
        value = value.wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^= value >> 31;
        (value % 10_000) as u32
    }

    fn clear_los(source: EntityId, target: EntityId) -> LineOfSightResults {
        let mut line_of_sight = LineOfSightResults::new();
        line_of_sight.clear(source, target);
        line_of_sight
    }

    #[test]
    fn phase4d_passives_use_learned_rank_and_cannot_be_activated() {
        let content = phase4d_content();
        let (mut simulation, player) = phase4d_player(&content);
        let enemy = phase4d_monster(
            &content,
            &mut simulation,
            "slime",
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        );
        let undead_enemy = phase4d_monster(
            &content,
            &mut simulation,
            "forest_caster",
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        );
        let unlearned_passive = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(player, player, "al_dp")],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(
            unlearned_passive
                .combat_rejections()
                .iter()
                .any(|rejection| {
                    rejection.skill_id() == Some("al_dp")
                        && rejection.reason() == CombatRejectionReason::SkillNotLearned
                })
        );
        assert_eq!(simulation.demon_bane_bonus(&content, player, enemy), 0);
        phase4d_learn_rank(&content, &mut simulation, player, "al_dp", 10);
        phase4d_learn_rank(&content, &mut simulation, player, "al_demonbane", 10);
        let learned_base_level = simulation
            .progression_character(player)
            .unwrap()
            .base_level();
        assert_eq!(
            simulation.demon_bane_bonus(&content, player, enemy),
            crate::formulas::pre_renewal::demon_bane_attack_bonus(learned_base_level, 10) as u64
        );
        assert_eq!(
            simulation.demon_bane_bonus(&content, player, undead_enemy),
            crate::formulas::pre_renewal::demon_bane_attack_bonus(learned_base_level, 10) as u64
        );
        assert_eq!(
            simulation
                .physical_defense_for_attack(&content, undead_enemy, player, 0, 0)
                .unwrap()
                .soft,
            crate::formulas::pre_renewal::divine_protection_soft_defense_bonus(
                learned_base_level,
                10
            ) as u64
        );
        let selected_one = simulation
            .physical_defense_for_attack(&content, enemy, player, 0, 0)
            .unwrap()
            .soft;
        simulation
            .select_skill_rank(&content, player, "al_dp", 1)
            .unwrap();
        let selected_one_after_select = simulation
            .physical_defense_for_attack(&content, enemy, player, 0, 0)
            .unwrap()
            .soft;
        simulation
            .select_skill_rank(&content, player, "al_dp", 10)
            .unwrap();
        let selected_ten = simulation
            .physical_defense_for_attack(&content, enemy, player, 0, 0)
            .unwrap()
            .soft;
        assert_eq!(selected_one, selected_one_after_select);
        assert_eq!(selected_one, selected_ten);
        assert_eq!(
            selected_ten,
            crate::formulas::pre_renewal::divine_protection_soft_defense_bonus(
                learned_base_level,
                10
            ) as u64
        );
        phase4d_add_party(&content, &mut simulation, player);
        let npc_attacker = *simulation.party_roster.iter().next().unwrap();
        assert_eq!(
            simulation.demon_bane_bonus(&content, npc_attacker, enemy),
            0
        );
        assert_eq!(
            simulation
                .physical_defense_for_attack(&content, enemy, npc_attacker, 0, 0)
                .unwrap()
                .soft,
            1
        );

        let (rank_one_damage, rank_one_rejection, _) = phase4d_normal_attack_damage(1, 1, false);
        let (rank_ten_selected_one_damage, rank_ten_selected_one_rejection, _) =
            phase4d_normal_attack_damage(10, 1, false);
        let (rank_ten_selected_ten_damage, rank_ten_selected_ten_rejection, _) =
            phase4d_normal_attack_damage(10, 10, false);
        assert_eq!(
            rank_one_rejection,
            CombatRejectionReason::PassiveSkillCannotBeActivated
        );
        assert_eq!(rank_ten_selected_one_rejection, rank_one_rejection);
        assert_eq!(rank_ten_selected_ten_rejection, rank_one_rejection);
        assert!(rank_one_damage > 0);
        assert!(rank_ten_selected_one_damage > rank_one_damage);
        assert_eq!(rank_ten_selected_one_damage, rank_ten_selected_ten_damage);

        let (critical_rank_one_damage, _, critical_rank_one_kind) =
            phase4d_normal_attack_damage(1, 1, true);
        let (critical_rank_ten_selected_one_damage, _, critical_rank_ten_kind) =
            phase4d_normal_attack_damage(10, 1, true);
        let (critical_rank_ten_selected_ten_damage, _, _) =
            phase4d_normal_attack_damage(10, 10, true);
        assert_eq!(
            critical_rank_one_kind,
            crate::formulas::pre_renewal::NormalAttackKind::CriticalHit
        );
        assert_eq!(
            critical_rank_ten_kind,
            crate::formulas::pre_renewal::NormalAttackKind::CriticalHit
        );
        assert!(critical_rank_ten_selected_one_damage > critical_rank_one_damage);
        assert_eq!(
            critical_rank_ten_selected_one_damage,
            critical_rank_ten_selected_ten_damage
        );
        assert!(phase4d_physical_skill_damage() > 30);
    }

    #[test]
    fn phase4d_signum_zero_chance_fails_after_a_real_skill_cast() {
        let content = phase4d_content();
        let (mut simulation, player) = phase4d_player(&content);
        phase4d_learn_rank(&content, &mut simulation, player, "al_crucis", 1);
        let target = phase4d_monster(
            &content,
            &mut simulation,
            "forest_wolf",
            WorldPosition::try_new(4.0, 0.0, 0.0).unwrap(),
        );
        let caster_level = simulation
            .progression_character(player)
            .unwrap()
            .base_level();
        let target_level = content.monster("forest_wolf").unwrap().base_level();
        assert_eq!(
            crate::formulas::pre_renewal::signum_crucis_rate_basis_points(
                caster_level,
                target_level,
                1
            ),
            0
        );
        let mut los = LineOfSightResults::new();
        los.clear(player, target);
        let start = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "al_crucis",
                    1,
                )],
                &los,
            )
            .unwrap();
        assert!(start.combat_rejections().is_empty());
        let mut completion = None;
        for _ in 0..10 {
            completion = Some(simulation.advance_combat_tick(&content, &[], &los).unwrap());
        }
        assert!(completion.unwrap().combat_rejections().is_empty());
        assert!(!simulation.statuses.has(target, "signum_crucis"));
    }

    #[test]
    fn phase4d_angelus_signum_and_cure_use_combat_requests_and_keep_permanent_save_state() {
        let content = phase4d_content();
        let (mut solo_simulation, solo_player) = phase4d_player(&content);
        phase4d_learn_rank(&content, &mut solo_simulation, solo_player, "al_angelus", 1);
        solo_simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(
                    solo_player,
                    solo_player,
                    "al_angelus",
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        for _ in 0..10 {
            solo_simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        assert!(solo_simulation.party_roster.is_empty());
        assert!(solo_simulation.statuses.has(solo_player, "al_angelus"));

        let (mut simulation, player) = phase4d_player(&content);
        phase4d_learn_rank(&content, &mut simulation, player, "al_angelus", 10);
        phase4d_learn_rank(&content, &mut simulation, player, "al_crucis", 10);
        phase4d_learn_rank(&content, &mut simulation, player, "al_cure", 1);
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&player).unwrap().apply_xp(
            rules,
            *rules.base_xp_thresholds().last().unwrap(),
            0,
        );
        simulation
            .allocate_base_stat(&content, player, BaseStat::Vitality, 19)
            .unwrap();
        phase4d_add_party(&content, &mut simulation, player);
        let members = simulation.party_roster.iter().copied().collect::<Vec<_>>();
        assert_eq!(members.len(), 3);
        let near = members[0];
        let blocked = members[1];
        let far = members[2];
        simulation
            .commit_space_positions(&[(far, WorldPosition::try_new(20.0, 0.0, 0.0).unwrap())])
            .unwrap();
        let demon = phase4d_monster(
            &content,
            &mut simulation,
            "slime",
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        );
        let higher_level_demon = phase4d_monster(
            &content,
            &mut simulation,
            "forest_wolf",
            WorldPosition::try_new(4.0, 0.0, 0.0).unwrap(),
        );
        let undead_enemy = phase4d_monster(
            &content,
            &mut simulation,
            "forest_caster",
            WorldPosition::try_new(6.0, 0.0, 0.0).unwrap(),
        );
        let ordinary_enemy = phase4d_monster(
            &content,
            &mut simulation,
            "poison_spider",
            WorldPosition::try_new(8.0, 0.0, 0.0).unwrap(),
        );
        let blocked_demon = phase4d_monster(
            &content,
            &mut simulation,
            "slime",
            WorldPosition::try_new(10.0, 0.0, 0.0).unwrap(),
        );
        let far_demon = phase4d_monster(
            &content,
            &mut simulation,
            "slime",
            WorldPosition::try_new(16.0, 0.0, 0.0).unwrap(),
        );
        let mut los = LineOfSightResults::new();
        los.clear(player, near);
        los.block(player, blocked);
        los.clear(player, demon);
        los.clear(player, higher_level_demon);
        los.clear(player, undead_enemy);
        los.clear(player, ordinary_enemy);
        los.block(player, blocked_demon);
        los.clear(player, far_demon);

        let soft_before_angelus = simulation
            .physical_defense_for_attack(&content, demon, player, 0, 0)
            .unwrap()
            .soft;
        let soft_defense_base = crate::formulas::pre_renewal::physical_defense_components(
            crate::formulas::pre_renewal::CombatantKind::Player,
            simulation.actor_effective_stats(&content, player),
            0,
            0,
        )
        .unwrap()
        .soft;
        simulation
            .select_skill_rank(&content, player, "al_angelus", 1)
            .unwrap();
        let start = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(player, player, "al_angelus")],
                &los,
            )
            .unwrap();
        assert!(start.combat_rejections().is_empty());
        assert!(start.combat_events().iter().any(|event| matches!(
            event,
            CombatEvent::CastStarted {
                actor,
                skill_id,
                skill_rank: 1,
                completes_at_tick: 11,
                ..
            } if *actor == player && skill_id == "al_angelus"
        )));
        let mut angelus_rank_one_completion = None;
        for _ in 0..10 {
            angelus_rank_one_completion =
                Some(simulation.advance_combat_tick(&content, &[], &los).unwrap());
        }
        let angelus_rank_one_completion = angelus_rank_one_completion.unwrap();
        assert_eq!(
            angelus_rank_one_completion
                .internal_effects()
                .iter()
                .filter(|effect| matches!(effect, InternalEffectEvent::ManaSpent { actor, amount: 23 } if *actor == player))
                .count(),
            1
        );
        assert!(simulation.statuses.has(player, "al_angelus"));
        assert!(simulation.statuses.has(near, "al_angelus"));
        assert!(!simulation.statuses.has(blocked, "al_angelus"));
        assert!(!simulation.statuses.has(far, "al_angelus"));
        assert!(!simulation.statuses.has(demon, "al_angelus"));
        let soft_after_rank_one = simulation
            .physical_defense_for_attack(&content, demon, player, 0, 0)
            .unwrap()
            .soft;
        assert_eq!(
            soft_after_rank_one,
            soft_before_angelus + (soft_defense_base * 5 / 100)
        );
        let angelus_rank_one_view = simulation.perception_view(player).unwrap();
        assert_eq!(
            angelus_rank_one_view
                .self_statuses()
                .iter()
                .find(|status| status.id() == "al_angelus")
                .unwrap()
                .remaining_ticks(),
            600
        );
        assert_eq!(
            simulation
                .combat_status(player)
                .unwrap()
                .recovery_remaining_ticks(),
            70
        );

        for _ in 0..70 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        simulation
            .allocate_base_stat(&content, player, BaseStat::Dexterity, 19)
            .unwrap();
        simulation
            .select_skill_rank(&content, player, "al_angelus", 10)
            .unwrap();
        let start_tick = simulation.tick() + 1;
        let angelus_rank_ten_start = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "al_angelus",
                    10,
                )],
                &los,
            )
            .unwrap();
        assert!(angelus_rank_ten_start.combat_events().iter().any(|event| matches!(
            event,
            CombatEvent::CastStarted {
                actor,
                skill_id,
                skill_rank: 10,
                completes_at_tick,
                ..
            } if *actor == player && skill_id == "al_angelus" && *completes_at_tick < start_tick + 10
        )));
        let mut angelus_rank_ten_mana_spent = 0;
        for _ in 0..10 {
            let result = simulation.advance_combat_tick(&content, &[], &los).unwrap();
            angelus_rank_ten_mana_spent += result
                .internal_effects()
                .iter()
                .filter(|effect| matches!(effect, InternalEffectEvent::ManaSpent { actor, amount: 50 } if *actor == player))
                .count();
        }
        assert_eq!(simulation.tick(), start_tick + 10);
        assert_eq!(angelus_rank_ten_mana_spent, 1);
        let soft_after_rank_ten = simulation
            .physical_defense_for_attack(&content, demon, player, 0, 0)
            .unwrap()
            .soft;
        assert_eq!(
            soft_after_rank_ten,
            soft_before_angelus + (soft_defense_base * 50 / 100)
        );
        let angelus_rank_ten_view = simulation.perception_view(player).unwrap();
        assert_eq!(
            angelus_rank_ten_view
                .self_statuses()
                .iter()
                .find(|status| status.id() == "al_angelus")
                .unwrap()
                .remaining_ticks(),
            5_999
        );

        for _ in 0..70 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        let signum_start_tick = simulation.tick() + 1;
        let signum_rank_ten = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "al_crucis",
                    10,
                )],
                &los,
            )
            .unwrap();
        assert!(signum_rank_ten.combat_rejections().is_empty());
        assert!(signum_rank_ten.combat_events().iter().any(|event| matches!(
            event,
            CombatEvent::CastStarted {
                actor,
                skill_id,
                skill_rank: 10,
                completes_at_tick,
                ..
            } if *actor == player && skill_id == "al_crucis" && *completes_at_tick < signum_start_tick + 10
        )));
        let mut signum_complete_tick = None;
        let mut signum_mana_spent = 0;
        for _ in 0..10 {
            let result = simulation.advance_combat_tick(&content, &[], &los).unwrap();
            signum_mana_spent += result
                .internal_effects()
                .iter()
                .filter(|effect| matches!(effect, InternalEffectEvent::ManaSpent { actor, amount: 35 } if *actor == player))
                .count();
            if result.combat_events().iter().any(|event| {
                matches!(
                    event,
                    CombatEvent::CastCompleted { actor, skill_id, skill_rank: 10, .. }
                        if *actor == player && skill_id == "al_crucis"
                )
            }) {
                signum_complete_tick = Some(simulation.tick());
            }
        }
        let signum_complete_tick = signum_complete_tick.unwrap();
        assert_eq!(signum_mana_spent, 1);
        assert_eq!(
            simulation.statuses.has(demon, "signum_crucis"),
            phase4d_status_roll(signum_complete_tick, player, demon, 10) < 10_000
        );
        let level_rate = crate::formulas::pre_renewal::signum_crucis_rate_basis_points(
            simulation
                .progression_character(player)
                .unwrap()
                .base_level(),
            content.monster("forest_wolf").unwrap().base_level(),
            10,
        );
        assert_eq!(level_rate, 6_500);
        assert_eq!(
            simulation.statuses.has(higher_level_demon, "signum_crucis"),
            phase4d_status_roll(signum_complete_tick, player, higher_level_demon, 10) < level_rate
        );
        assert!(simulation.statuses.has(undead_enemy, "signum_crucis"));
        assert!(!simulation.statuses.has(ordinary_enemy, "signum_crucis"));
        assert!(!simulation.statuses.has(blocked_demon, "signum_crucis"));
        assert!(!simulation.statuses.has(far_demon, "signum_crucis"));
        assert!(!simulation.statuses.has(near, "signum_crucis"));
        assert!(!simulation.statuses.has(player, "signum_crucis"));
        let signum_definition = content.status_definition("signum_crucis").unwrap();
        simulation.statuses.apply(
            signum_definition,
            player,
            demon,
            simulation.tick(),
            10,
            None,
        );
        assert_eq!(
            simulation
                .statuses
                .adjust_physical_soft_defense_base(demon, 9, &content, false),
            5
        );
        simulation.statuses.remove_all(demon, "signum_crucis");

        for _ in 0..40 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        simulation.statuses.remove_all(demon, "signum_crucis");
        simulation
            .statuses
            .remove_all(higher_level_demon, "signum_crucis");
        let signum_rank_one_start_tick = simulation.tick() + 1;
        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "al_crucis",
                    1,
                )],
                &los,
            )
            .unwrap();
        let signum_rank_one_complete_tick = signum_rank_one_start_tick + 10;
        for _ in 0..10 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        let rank_one_rate = crate::formulas::pre_renewal::signum_crucis_rate_basis_points(
            simulation
                .progression_character(player)
                .unwrap()
                .base_level(),
            content.monster("forest_wolf").unwrap().base_level(),
            1,
        );
        assert_eq!(rank_one_rate, 2_900);
        assert_eq!(
            simulation.statuses.has(demon, "signum_crucis"),
            phase4d_status_roll(signum_rank_one_complete_tick, player, demon, 1) < 10_000
        );
        assert_eq!(
            simulation.statuses.has(higher_level_demon, "signum_crucis"),
            phase4d_status_roll(signum_rank_one_complete_tick, player, higher_level_demon, 1)
                < rank_one_rate
        );
        assert!(simulation.statuses.has(undead_enemy, "signum_crucis"));
        assert!(!simulation.statuses.has(ordinary_enemy, "signum_crucis"));
        assert!(!simulation.statuses.has(blocked_demon, "signum_crucis"));
        assert!(!simulation.statuses.has(far_demon, "signum_crucis"));
        let signum_definition = content.status_definition("signum_crucis").unwrap();
        simulation.statuses.apply(
            signum_definition,
            player,
            demon,
            simulation.tick(),
            10,
            None,
        );
        let mut death_events = Vec::new();
        let mut death_effects = Vec::new();
        simulation.apply_pre_scaled_damage_effect(
            EffectAttribution {
                source: player,
                skill_id: None,
                status_id: None,
            },
            demon,
            u32::MAX,
            &content,
            &mut death_events,
            &mut death_effects,
        );
        assert!(!simulation.world.entity(demon).unwrap().is_alive());
        assert!(!simulation.statuses.has(demon, "signum_crucis"));

        for _ in 0..40 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        for status_id in [
            "silence",
            "blind",
            "confusion",
            "bite_scar",
            "poison",
            "barrier",
        ] {
            simulation
                .advance_combat_tick_with_training(
                    &content,
                    &[],
                    &[],
                    &[TrainingCommand::ApplyStatus {
                        source: player,
                        target: near,
                        status_id: status_id.to_owned(),
                    }],
                    &los,
                )
                .unwrap();
        }
        let cure_result = simulation
            .advance_combat_tick_with_training(
                &content,
                &[CombatRequest::use_skill(player, near, "al_cure")],
                &[],
                &[TrainingCommand::ApplyStatus {
                    source: player,
                    target: player,
                    status_id: "signum_crucis".to_owned(),
                }],
                &los,
            )
            .unwrap();
        assert_eq!(
            cure_result
                .internal_effects()
                .iter()
                .filter(|effect| matches!(effect, InternalEffectEvent::ManaSpent { actor, amount: 15 } if *actor == player))
                .count(),
            1
        );
        assert_eq!(
            simulation
                .combat_status(player)
                .unwrap()
                .recovery_remaining_ticks(),
            20
        );
        for status_id in ["silence", "blind", "confusion", "bite_scar"] {
            assert!(!simulation.statuses.has(near, status_id));
        }
        assert!(simulation.statuses.has(near, "poison"));
        assert!(simulation.statuses.has(near, "barrier"));
        assert!(simulation.statuses.has(near, "al_angelus"));
        assert!(simulation.statuses.has(player, "signum_crucis"));
        let invalid_cure = simulation
            .advance_combat_tick(
                &content,
                &[
                    CombatRequest::use_skill(player, far, "al_cure"),
                    CombatRequest::use_skill(player, blocked, "al_cure"),
                ],
                &los,
            )
            .unwrap();
        assert!(invalid_cure.combat_rejections().iter().any(|rejection| {
            rejection.skill_id() == Some("al_cure")
                && rejection.reason() == CombatRejectionReason::OutOfRange
        }));
        assert!(invalid_cure.combat_rejections().iter().any(|rejection| {
            rejection.skill_id() == Some("al_cure")
                && rejection.reason() == CombatRejectionReason::LineOfSightBlocked
        }));
        simulation.despawn_entity(demon);
        simulation.despawn_entity(higher_level_demon);
        simulation.despawn_entity(undead_enemy);
        simulation.despawn_entity(ordinary_enemy);
        simulation.despawn_entity(blocked_demon);
        simulation.despawn_entity(far_demon);
        let self_view = simulation.perception_view(player).unwrap();
        let self_status = self_view
            .self_statuses()
            .iter()
            .find(|status| status.id() == "signum_crucis")
            .unwrap();
        assert!(self_status.permanent());
        let (save_content, mut save_simulation, save_player, save_enemy) = phase4d_save_player();
        save_simulation.statuses.apply(
            save_content.status_definition("signum_crucis").unwrap(),
            save_player,
            save_enemy,
            save_simulation.tick(),
            1,
            None,
        );
        let snapshot = save_simulation.save_json(&save_content, "forest").unwrap();
        assert!(snapshot.contains("\"expires_at_tick\":null"));
        let loaded = Simulation::from_save_json(&save_content, "forest", &snapshot).unwrap();
        assert!(loaded.statuses.has(save_enemy, "signum_crucis"));
        assert!(
            loaded
                .statuses
                .observations(save_enemy, loaded.tick())
                .iter()
                .any(|status| status.id() == "signum_crucis" && status.permanent())
        );
    }

    #[test]
    fn tick_overflow_rejects_the_whole_tick_without_applying_diagnostic_commands() {
        let mut simulation = Simulation::new();
        let target = simulation.spawn_entity(Health::new(50, 100)).unwrap();
        simulation.tick = u64::MAX;
        let before = simulation.snapshot();

        assert_eq!(
            simulation.advance_diagnostic_tick(&[DiagnosticCommand::Damage { target, amount: 10 }]),
            Err(SimulationError::TickOverflow)
        );
        assert_eq!(simulation.snapshot(), before);
    }

    #[test]
    fn cast_rechecks_mana_at_completion_without_spending_cooldown_or_recovery() {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        let target = simulation
            .spawn_entity_with_state(
                Health::new(50, 100),
                Mana::default(),
                Faction::Enemy,
                WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        let line_of_sight = clear_los(actor, target);

        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(actor, target, "magic_bolt")],
                &line_of_sight,
            )
            .unwrap();
        for _ in 0..19 {
            simulation
                .advance_combat_tick(&content, &[], &line_of_sight)
                .unwrap();
        }
        simulation
            .world
            .mana_mut(actor)
            .expect("actor remains in world")
            .set_current(0);

        let result = simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();

        assert_eq!(simulation.tick(), 21);
        assert_eq!(simulation.world.entity(target).unwrap().current_hp(), 50);
        assert_eq!(simulation.combat_status(actor).unwrap().current_mp(), 0);
        assert_eq!(
            simulation
                .combat_status(actor)
                .unwrap()
                .cooldown_remaining_ticks("magic_bolt"),
            0
        );
        assert_eq!(
            simulation
                .combat_status(actor)
                .unwrap()
                .recovery_remaining_ticks(),
            0
        );
        assert!(
            result
                .combat_events()
                .contains(&CombatEvent::CastCancelled {
                    actor,
                    target,
                    skill_id: "magic_bolt".into(),
                    reason: CastCancelReason::InvalidAtCompletion(
                        CombatRejectionReason::NotEnoughMana
                    ),
                })
        );
    }

    #[test]
    fn revive_rechecks_mana_at_completion_without_spending_cooldown() {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        let target = simulation
            .spawn_entity_with_state(
                Health::new(0, 100),
                Mana::new(0, 100),
                Faction::Ally,
                WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        let line_of_sight = clear_los(actor, target);

        let start = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(actor, target, "resurrection")],
                &line_of_sight,
            )
            .unwrap();
        assert!(start.combat_events().contains(&CombatEvent::CastStarted {
            actor,
            target,
            skill_id: "resurrection".into(),
            skill_rank: 1,
            completes_at_tick: 61,
        }));
        for _ in 0..59 {
            simulation
                .advance_combat_tick(&content, &[], &line_of_sight)
                .unwrap();
        }
        simulation
            .world
            .mana_mut(actor)
            .expect("actor remains in world")
            .set_current(0);

        let result = simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();

        assert_eq!(simulation.world.entity(target).unwrap().current_hp(), 0);
        assert_eq!(simulation.combat_status(actor).unwrap().current_mp(), 0);
        assert_eq!(
            simulation
                .combat_status(actor)
                .unwrap()
                .cooldown_remaining_ticks("resurrection"),
            0
        );
        assert!(
            result
                .combat_events()
                .contains(&CombatEvent::CastCancelled {
                    actor,
                    target,
                    skill_id: "resurrection".into(),
                    reason: CastCancelReason::InvalidAtCompletion(
                        CombatRejectionReason::NotEnoughMana,
                    ),
                })
        );
    }
}

#[cfg(test)]
mod growth_routine_tests {
    use super::*;
    use crate::routine::GrowthDomain;

    struct FixedGrowthDecision(GrowthDecision);

    impl RoutineProvider for FixedGrowthDecision {
        fn decide_growth(
            &mut self,
            _context: &GrowthContext,
        ) -> Result<GrowthDecision, RoutineProviderError> {
            Ok(self.0.clone())
        }
    }

    fn player_with_points(current_hp: u32) -> (ContentPack, Simulation, EntityId) {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(current_hp, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "試験player"),
                None,
            )
            .unwrap();
        simulation.allocate_character_id(actor).unwrap();
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&actor).unwrap().apply_xp(
            rules,
            rules.base_xp_thresholds()[1],
            rules.job_xp_thresholds()[1],
        );
        (content, simulation, actor)
    }

    fn add_save_party(content: &ContentPack, simulation: &mut Simulation, player: EntityId) {
        for (role, definition_id, hp, mp) in [
            (crate::NpcRole::Tank, "tank", 180, 100),
            (crate::NpcRole::Melee, "melee", 110, 0),
            (crate::NpcRole::Mage, "mage", 120, 100),
        ] {
            let actor = simulation
                .spawn_entity_with_state(
                    Health::new(hp, hp),
                    Mana::new(mp, mp),
                    Faction::Ally,
                    WorldPosition::try_new(f32::from(role as u8 + 1), 0.0, 0.0).unwrap(),
                )
                .unwrap();
            simulation
                .register_field_actor(
                    content,
                    actor,
                    FieldActorIdentity::new(
                        FieldActorKind::PartyMember,
                        definition_id,
                        definition_id,
                    ),
                    Some(crate::NpcAssignment::new(actor, role, Some(player))),
                )
                .unwrap();
            simulation.allocate_character_id(actor).unwrap();
            simulation.party_roster.insert(actor);
        }
    }

    fn promote_player_to_priest(
        content: &ContentPack,
        simulation: &mut Simulation,
        player: EntityId,
    ) {
        let rules = content.progression().unwrap();
        simulation
            .learn_skill_node(content, player, "acolyte_al_holywater_rank_1")
            .unwrap();
        let level_40_xp = rules.job_xp_thresholds_for(crate::CharacterJob::Acolyte)[39];
        let current_xp = simulation.progression_character(player).unwrap().job_xp();
        simulation.progression.get_mut(&player).unwrap().apply_xp(
            rules,
            0,
            level_40_xp - current_xp,
        );
        for node_id in [
            "acolyte_al_dp_rank_1",
            "acolyte_al_dp_rank_2",
            "acolyte_al_dp_rank_3",
            "acolyte_al_angelus_rank_1",
            "acolyte_al_angelus_rank_2",
        ] {
            simulation
                .learn_skill_node(content, player, node_id)
                .unwrap();
        }

        let tree = content
            .skill_tree_for_job("healer", crate::CharacterJob::Acolyte)
            .unwrap();
        for _ in 0..128 {
            let before = simulation
                .progression_character(player)
                .unwrap()
                .unspent_skill_points();
            if before == 0 {
                break;
            }
            for node in tree.nodes() {
                if simulation
                    .progression_character(player)
                    .unwrap()
                    .unspent_skill_points()
                    == 0
                {
                    break;
                }
                let _ = simulation.learn_skill_node(content, player, node.id());
            }
            assert_ne!(
                simulation
                    .progression_character(player)
                    .unwrap()
                    .unspent_skill_points(),
                before,
                "Acolyte tree should spend the complete Job Lv.40 point budget"
            );
        }
        let acolyte = simulation.progression_character(player).unwrap();
        assert_eq!(acolyte.skill_tree_job_level(), 40);
        assert_eq!(acolyte.unspent_skill_points(), 0);
        let acolyte_history = acolyte
            .skill_point_history()
            .get(&crate::CharacterJob::Acolyte)
            .unwrap();
        assert_eq!(acolyte_history.earned(), 39);
        assert_eq!(acolyte_history.spent(), 39);
        simulation
            .change_character_job(content, player, crate::CharacterJob::Priest)
            .unwrap();
    }

    fn priest_runtime_fixture(
        content: ContentPack,
        maximum_mp: u32,
    ) -> (ContentPack, Simulation, EntityId, EntityId, EntityId) {
        let mut simulation = Simulation::new();
        let player = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(0, maximum_mp),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                player,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "C1試験player"),
                None,
            )
            .unwrap();
        simulation.allocate_character_id(player).unwrap();
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&player).unwrap().apply_xp(
            rules,
            rules.base_xp_thresholds()[1],
            rules.job_xp_thresholds_for(crate::CharacterJob::Acolyte)[1],
        );
        add_save_party(&content, &mut simulation, player);
        promote_player_to_priest(&content, &mut simulation, player);
        let priest_level_28_xp = rules.job_xp_thresholds_for(crate::CharacterJob::Priest)[27];
        simulation
            .progression
            .get_mut(&player)
            .unwrap()
            .apply_xp(rules, 0, priest_level_28_xp);
        *simulation.world.mana_mut(player).unwrap() = Mana::new(0, maximum_mp);
        let tank = *simulation.party_roster.iter().next().unwrap();
        let enemy = simulation
            .spawn_entity_with_state(
                Health::new(20_000, 20_000),
                Mana::new(0, 100),
                Faction::Enemy,
                WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                enemy,
                FieldActorIdentity::new(FieldActorKind::Monster, "slime", "試験敵"),
                Some(NpcAssignment::new(enemy, NpcRole::Enemy, None)),
            )
            .unwrap();
        (content, simulation, player, tank, enemy)
    }

    fn c1_free_weapon_shop_content() -> ContentPack {
        let mut data: serde_json::Value =
            serde_json::from_str(include_str!("../content/demo.json")).unwrap();
        let shop = data["shops"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|shop| shop["id"] == "safe_camp")
            .unwrap();
        for item_id in ["practice_mace", "practice_two_hand_mace", "healing_staff"] {
            let listing = shop["items"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|item| item["item_id"] == item_id)
                .unwrap();
            listing["buy_price"] = serde_json::json!(1);
            listing["sell_price"] = serde_json::json!(1);
        }
        ContentPack::load_json("phase5c1-free-weapon-fixture.json", &data.to_string()).unwrap()
    }

    fn learn_priest_rank(
        content: &ContentPack,
        simulation: &mut Simulation,
        player: EntityId,
        skill_id: &str,
        rank: u8,
    ) {
        for learned_rank in 1..=rank {
            let node_id = format!("priest_{skill_id}_rank_{learned_rank}");
            if simulation
                .progression_character(player)
                .is_some_and(|character| character.learned_skill_rank(skill_id) >= learned_rank)
            {
                continue;
            }
            simulation
                .learn_skill_node(content, player, &node_id)
                .unwrap_or_else(|error| panic!("learning {node_id} failed: {error:?}"));
        }
    }

    fn learn_agi_rank_fixture(content: &ContentPack, simulation: &mut Simulation, actor: EntityId) {
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&actor).unwrap().apply_xp(
            rules,
            0,
            rules.job_xp_thresholds()[6],
        );
        for node_id in [
            "acolyte_al_heal_rank_2",
            "acolyte_al_heal_rank_3",
            "acolyte_al_incagi_rank_1",
            "acolyte_al_incagi_rank_2",
            "acolyte_al_incagi_rank_3",
            "acolyte_al_decagi_rank_1",
        ] {
            simulation
                .learn_skill_node(content, actor, node_id)
                .unwrap();
        }
    }

    #[test]
    fn learned_agi_rank_uses_normal_skill_path_and_roundtrips_active_status() {
        let (content, mut simulation, player) = player_with_points(100);
        learn_agi_rank_fixture(&content, &mut simulation, player);
        add_save_party(&content, &mut simulation, player);
        simulation
            .select_skill_rank(&content, player, "al_incagi", 3)
            .unwrap();
        let los = LineOfSightResults::new();
        let tick = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(player, player, "al_incagi")],
                &los,
            )
            .unwrap();
        assert!(tick.combat_rejections().is_empty());
        assert!(tick.combat_events().iter().any(|event| matches!(
            event,
            CombatEvent::CastStarted { skill_id, skill_rank: 3, completes_at_tick: 21, .. }
                if skill_id == "al_incagi"
        )));
        for _ in 0..20 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        assert_eq!(simulation.world().entity(player).unwrap().current_hp(), 85);
        assert_eq!(
            simulation
                .world()
                .entity(player)
                .unwrap()
                .mana()
                .current_mp(),
            76
        );
        assert!(simulation.statuses.has(player, "increase_agi"));
        assert_eq!(
            simulation.actor_effective_stats(&content, player).agility(),
            6
        );
        assert_eq!(
            simulation.actor_movement_speed_milli_mps(&content, player),
            Some(8_000)
        );

        let snapshot = simulation.save_json(&content, "forest").unwrap();
        let loaded = Simulation::from_save_json(&content, "forest", &snapshot).unwrap();
        assert!(loaded.statuses.has(player, "increase_agi"));
        assert_eq!(loaded.actor_effective_stats(&content, player).agility(), 6);
        assert_eq!(
            loaded.actor_movement_speed_milli_mps(&content, player),
            Some(8_000)
        );
    }

    #[test]
    fn dex_shortens_opted_in_agi_cast_on_core_tick_grid() {
        let (content, mut simulation, player) = player_with_points(100);
        learn_agi_rank_fixture(&content, &mut simulation, player);
        simulation
            .progression
            .get_mut(&player)
            .unwrap()
            .set_equipment_stat_bonuses(crate::BaseStats::new(0, 0, 0, 0, 74, 0));
        assert_eq!(
            simulation
                .actor_effective_stats(&content, player)
                .dexterity(),
            75
        );
        let tick = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "al_incagi",
                    1,
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(tick.combat_events().iter().any(|event| matches!(
            event,
            CombatEvent::CastStarted { skill_id, skill_rank: 1, completes_at_tick: 11, .. }
                if skill_id == "al_incagi"
        )));
    }

    #[test]
    fn incagi_rejects_hp_cost_boundary_without_spending_mp() {
        let (content, mut simulation, player) = player_with_points(15);
        learn_agi_rank_fixture(&content, &mut simulation, player);
        let mp_before = simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp();
        let tick = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "al_incagi",
                    1,
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(
            tick.combat_rejections()
                .iter()
                .any(|rejection| { rejection.reason() == CombatRejectionReason::NotEnoughHealth })
        );
        assert_eq!(simulation.world().entity(player).unwrap().current_hp(), 15);
        assert_eq!(
            simulation
                .world()
                .entity(player)
                .unwrap()
                .mana()
                .current_mp(),
            mp_before
        );

        let (content, mut simulation, player) = player_with_points(16);
        learn_agi_rank_fixture(&content, &mut simulation, player);
        let los = LineOfSightResults::new();
        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "al_incagi",
                    1,
                )],
                &los,
            )
            .unwrap();
        for _ in 0..20 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        assert!(simulation.statuses.has(player, "increase_agi"));
        assert_eq!(simulation.world().entity(player).unwrap().current_hp(), 1);
    }

    #[test]
    fn decagi_uses_fixed_success_formula_and_affects_unprogressed_enemy_stats() {
        let (content, mut simulation, player) = player_with_points(100);
        learn_agi_rank_fixture(&content, &mut simulation, player);
        let target = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::default(),
                Faction::Enemy,
                WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        simulation.tick = 2;
        let mut los = LineOfSightResults::new();
        los.clear(player, target);
        let first_tick = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    target,
                    "al_decagi",
                    1,
                )],
                &los,
            )
            .unwrap();
        assert!(first_tick.combat_rejections().is_empty());
        for _ in 0..20 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        assert!(simulation.statuses.has(target, "decrease_agi"));
        assert_eq!(
            simulation.actor_effective_stats(&content, target).agility(),
            0
        );
    }

    #[test]
    fn inc_dec_mutually_replace_and_keep_pc_and_npc_speed_core_authoritative() {
        let (content, mut simulation, player) = player_with_points(100);
        let npc = simulation
            .spawn_entity_with_state(
                Health::new(110, 110),
                Mana::default(),
                Faction::Ally,
                WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                npc,
                FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "試験tank"),
                Some(crate::NpcAssignment::new(
                    npc,
                    crate::NpcRole::Tank,
                    Some(player),
                )),
            )
            .unwrap();
        let mut effects = Vec::new();
        for target in [player, npc] {
            assert!(simulation.apply_status_by_id_with_rank(
                &content,
                player,
                target,
                "increase_agi",
                Some("al_incagi"),
                10,
                Some(1_000),
                &mut effects,
            ));
        }
        assert_eq!(
            simulation.actor_movement_speed_milli_mps(&content, player),
            Some(8_000)
        );
        assert_eq!(
            simulation.actor_movement_speed_milli_mps(&content, npc),
            Some(9_333)
        );
        assert_eq!(
            simulation.actor_effective_stats(&content, player).agility(),
            13
        );
        assert_eq!(
            simulation.actor_effective_stats(&content, npc).agility(),
            13
        );

        for target in [player, npc] {
            assert!(simulation.apply_status_by_id_with_rank(
                &content,
                player,
                target,
                "decrease_agi",
                Some("al_decagi"),
                10,
                Some(1_000),
                &mut effects,
            ));
            assert!(!simulation.statuses.has(target, "increase_agi"));
            assert!(simulation.statuses.has(target, "decrease_agi"));
        }
        assert_eq!(
            simulation.actor_movement_speed_milli_mps(&content, player),
            Some(4_800)
        );
        assert_eq!(
            simulation.actor_movement_speed_milli_mps(&content, npc),
            Some(5_600)
        );
        assert_eq!(
            simulation.actor_effective_stats(&content, player).agility(),
            0
        );
        assert_eq!(simulation.actor_effective_stats(&content, npc).agility(), 0);
        for target in [player, npc] {
            assert!(simulation.remove_status_by_id(
                &content,
                player,
                target,
                "decrease_agi",
                Some("al_decagi"),
                &mut effects,
            ));
        }
        assert_eq!(
            simulation.actor_movement_speed_milli_mps(&content, player),
            Some(6_000)
        );
        assert_eq!(
            simulation.actor_movement_speed_milli_mps(&content, npc),
            Some(7_000)
        );
    }

    #[test]
    fn decagi_halves_duration_only_for_player_targets() {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new_practice();
        let caster = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Enemy,
                WorldPosition::ZERO,
            )
            .unwrap();
        let player = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                player,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "試験player"),
                None,
            )
            .unwrap();
        simulation.tick = 1;
        let mut los = LineOfSightResults::new();
        los.clear(caster, player);
        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    caster,
                    player,
                    "al_decagi",
                    10,
                )],
                &los,
            )
            .unwrap();
        for _ in 0..20 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        let remaining = simulation
            .statuses
            .observations(player, simulation.tick())
            .into_iter()
            .find(|status| status.id() == "decrease_agi")
            .map(|status| status.remaining_ticks());
        assert_eq!(remaining, Some(1_300));
        assert_eq!(
            simulation.actor_movement_speed_milli_mps(&content, player),
            Some(4_800)
        );
    }

    #[test]
    fn temporary_blessing_and_stat_change_clamp_hp_mp_back_to_current_maximums() {
        let (content, mut simulation, player) = player_with_points(100);
        simulation
            .progression
            .get_mut(&player)
            .unwrap()
            .set_equipment_stat_bonuses(crate::BaseStats::new(0, 1, 0, 0, 0, 0));
        simulation.refresh_effective_resources(&content, player);
        assert_eq!(simulation.world().entity(player).unwrap().maximum_hp(), 112);
        let restored = simulation.world.health_mut(player).unwrap().heal(12);
        assert_eq!(restored, 12);

        let mut effects = Vec::new();
        assert!(simulation.apply_status_by_id_with_rank(
            &content,
            player,
            player,
            "al_blessing",
            Some("al_blessing"),
            10,
            Some(200),
            &mut effects,
        ));
        assert_eq!(
            simulation
                .world()
                .entity(player)
                .unwrap()
                .mana()
                .maximum_mp(),
            180
        );
        let restored_mp = simulation.world.mana_mut(player).unwrap().restore(80);
        assert_eq!(restored_mp, 80);

        assert!(simulation.remove_status_by_id(
            &content,
            player,
            player,
            "al_blessing",
            Some("al_blessing"),
            &mut effects,
        ));
        simulation
            .progression
            .get_mut(&player)
            .unwrap()
            .set_equipment_stat_bonuses(crate::BaseStats::new(0, 0, 0, 0, 0, 0));
        simulation.refresh_effective_resources(&content, player);
        let entity = simulation.world().entity(player).unwrap();
        assert_eq!(entity.maximum_hp(), 100);
        assert_eq!(entity.current_hp(), 100);
        assert_eq!(entity.mana().maximum_mp(), 100);
        assert_eq!(entity.mana().current_mp(), 100);
    }

    #[test]
    fn replace_status_save_rejects_rank_cache_mismatch_and_duplicate_sources() {
        let (content, mut simulation, player) = player_with_points(100);
        add_save_party(&content, &mut simulation, player);
        let other_source = *simulation.party_roster.iter().next().unwrap();
        let mut effects = Vec::new();
        assert!(simulation.apply_status_by_id_with_rank(
            &content,
            player,
            player,
            "increase_agi",
            Some("al_incagi"),
            3,
            Some(200),
            &mut effects,
        ));
        let snapshot = simulation.save_json(&content, "forest").unwrap();
        let mut invalid_rank: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
        invalid_rank["simulation"]["statuses"]["entries"][0]["instance"]["effect_rank"] =
            serde_json::Value::from(11);
        assert!(matches!(
            Simulation::from_save_json(&content, "forest", &invalid_rank.to_string()),
            Err(crate::SaveError::InvalidSnapshot(_))
        ));

        let mut invalid_cache: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
        invalid_cache["simulation"]["statuses"]["entries"][0]["instance"]["stat_bonus_flat"]["agility"] =
            serde_json::Value::from(3);
        assert!(matches!(
            Simulation::from_save_json(&content, "forest", &invalid_cache.to_string()),
            Err(crate::SaveError::InvalidSnapshot(_))
        ));

        let mut duplicate: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
        let entries = duplicate["simulation"]["statuses"]["entries"]
            .as_array_mut()
            .unwrap();
        let mut second_entry = entries[0].clone();
        second_entry["key"]["source"] = serde_json::to_value(other_source).unwrap();
        entries.push(second_entry);
        assert!(matches!(
            Simulation::from_save_json(&content, "forest", &duplicate.to_string()),
            Err(crate::SaveError::InvalidSnapshot(_))
        ));
    }

    #[test]
    fn save_v7_roundtrips_transfer_state_and_v6_migrates_map_identity_and_savepoint() {
        let (content, mut simulation, player) = player_with_points(100);
        add_save_party(&content, &mut simulation, player);
        let player_position = WorldPosition::try_new(3.0, 0.0, 7.0).unwrap();
        simulation
            .commit_space_positions(&[(player, player_position)])
            .unwrap();
        let current_snapshot = simulation.save_json(&content, "forest").unwrap();
        let current_value: serde_json::Value = serde_json::from_str(&current_snapshot).unwrap();
        assert_eq!(current_value["schema_version"], 7);
        let current = Simulation::from_save_json(&content, "forest", &current_snapshot).unwrap();
        assert_eq!(current.world_map_id(), Some("forest"));
        assert_eq!(
            current.world_save_point().unwrap().position(),
            player_position
        );

        let mut version_six = current_value;
        version_six["schema_version"] = serde_json::Value::from(6);
        version_six["simulation"]
            .as_object_mut()
            .unwrap()
            .remove("world_transfer");
        let migrated =
            Simulation::from_save_json(&content, "forest", &version_six.to_string()).unwrap();
        assert_eq!(migrated.world_map_id(), Some("forest"));
        assert_eq!(
            migrated.world_save_point().unwrap().position(),
            player_position
        );
        assert_eq!(
            migrated.world().entity(player).unwrap().position(),
            player_position
        );
    }

    #[test]
    fn priest_tree_unlocks_by_source_prerequisite_and_separate_job_point_ledger() {
        let (content, mut simulation, player) = player_with_points(100);
        promote_player_to_priest(&content, &mut simulation, player);
        let rules = content.progression().unwrap();
        let level_13_xp = rules.job_xp_thresholds_for(crate::CharacterJob::Priest)[12];
        simulation
            .progression
            .get_mut(&player)
            .unwrap()
            .apply_xp(rules, 0, level_13_xp);

        let priest = simulation.progression_character(player).unwrap();
        assert_eq!(priest.job(), crate::CharacterJob::Priest);
        assert_eq!(priest.skill_tree_job_level(), 13);
        assert_eq!(priest.job_level_for(crate::CharacterJob::Acolyte), 40);
        assert_eq!(priest.job_xp(), level_13_xp);
        assert_eq!(priest.unspent_skill_points(), 12);
        let priest_history = priest
            .skill_point_history()
            .get(&crate::CharacterJob::Priest)
            .unwrap();
        assert_eq!(priest_history.earned(), 12);
        assert_eq!(priest_history.spent(), 0);

        let before_rejection = priest.clone();
        assert_eq!(
            simulation.learn_skill_node(&content, player, "priest_pr_suffragium_rank_1"),
            Err(crate::ProgressionError::PrerequisiteNotLearned)
        );
        assert_eq!(
            simulation.progression_character(player).unwrap(),
            &before_rejection
        );
        assert_eq!(
            simulation.learn_skill_node(&content, player, "priest_pr_impositio_rank_2"),
            Err(crate::ProgressionError::PrerequisiteNotLearned)
        );

        for node_id in [
            "priest_pr_impositio_rank_1",
            "priest_pr_impositio_rank_2",
            "priest_pr_suffragium_rank_1",
            "priest_pr_impositio_rank_3",
            "priest_pr_aspersio_rank_1",
            "priest_pr_aspersio_rank_2",
            "priest_pr_aspersio_rank_3",
            "priest_pr_aspersio_rank_4",
            "priest_pr_sanctuary_rank_1",
            "priest_pr_sanctuary_rank_2",
            "priest_pr_sanctuary_rank_3",
            "priest_mg_safetywall_rank_1",
        ] {
            simulation
                .learn_skill_node(&content, player, node_id)
                .unwrap_or_else(|error| panic!("{node_id}: {error}"));
        }
        let before_quest = simulation.progression_character(player).unwrap().clone();
        assert_eq!(
            simulation.learn_skill_node(&content, player, "priest_pr_redemptio_rank_1"),
            Err(crate::ProgressionError::QuestSkillRequiresAward)
        );
        assert_eq!(
            simulation.progression_character(player).unwrap(),
            &before_quest
        );
        assert_eq!(before_quest.unspent_skill_points(), 0);
        assert_eq!(before_quest.learned_skill_rank("pr_impositio"), 3);
        assert_eq!(before_quest.learned_skill_rank("pr_aspersio"), 4);
        assert_eq!(before_quest.learned_skill_rank("pr_sanctuary"), 3);
        assert_eq!(before_quest.learned_skill_rank("mg_safetywall"), 1);
        assert_eq!(before_quest.learned_skill_rank("pr_suffragium"), 1);
        let priest_history = before_quest
            .skill_point_history()
            .get(&crate::CharacterJob::Priest)
            .unwrap();
        assert_eq!(priest_history.earned(), 12);
        assert_eq!(priest_history.spent(), 12);
        assert_eq!(
            before_quest
                .skill_point_history()
                .get(&crate::CharacterJob::Acolyte)
                .unwrap()
                .spent(),
            39
        );

        let initial_wallet = simulation.progression_character(player).unwrap().wallet();
        simulation
            .progression
            .get_mut(&player)
            .unwrap()
            .credit_wallet(100, rules.wallet_cap())
            .unwrap();
        simulation
            .buy_item(&content, player, "safe_camp", "blue_gemstone", 2)
            .unwrap();
        let inventory_before_request = simulation
            .progression_character(player)
            .unwrap()
            .inventory()
            .clone();
        let mana_before_request = simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp();
        let rejected = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_ground(
                    player,
                    WorldPosition::ZERO,
                    "mg_safetywall",
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::SkillEffectNotImplemented
        );
        assert!(rejected.combat_events().is_empty());
        assert_eq!(
            simulation
                .world()
                .entity(player)
                .unwrap()
                .mana()
                .current_mp(),
            mana_before_request
        );
        assert_eq!(
            simulation
                .progression_character(player)
                .unwrap()
                .inventory(),
            &inventory_before_request
        );
        assert!(simulation.combatants[&player].cast.is_none());
        assert_eq!(
            simulation.progression_character(player).unwrap().wallet(),
            initial_wallet + 100
                - content
                    .shop("safe_camp")
                    .unwrap()
                    .listing("blue_gemstone")
                    .unwrap()
                    .buy_price()
                    .unwrap()
                    * 2
        );

        add_save_party(&content, &mut simulation, player);
        let snapshot = simulation.save_json(&content, "forest").unwrap();
        let restored = Simulation::from_save_json(&content, "forest", &snapshot).unwrap();
        let roundtrip_snapshot = restored.save_json(&content, "forest").unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&snapshot).unwrap(),
            serde_json::from_str::<serde_json::Value>(&roundtrip_snapshot).unwrap()
        );
        assert_eq!(
            restored.progression_character(player).unwrap(),
            simulation.progression_character(player).unwrap()
        );
        assert_eq!(restored.progression_characters().count(), 4);
        assert!(restored.field_actor_registration(player).is_some());
    }

    #[test]
    fn save_v7_demo_v4_and_v3_content_versions_migrate_to_priest_catalog() {
        let (content, mut simulation, player) = player_with_points(100);
        add_save_party(&content, &mut simulation, player);
        let snapshot = simulation.save_json(&content, "forest").unwrap();
        let current: serde_json::Value = serde_json::from_str(&snapshot).unwrap();

        let mut version_four = current.clone();
        version_four["content_version"] = serde_json::Value::from("demo-v4");
        let restored_v4 =
            Simulation::from_save_json(&content, "forest", &version_four.to_string()).unwrap();
        assert_eq!(
            restored_v4.progression_character(player).unwrap(),
            simulation.progression_character(player).unwrap()
        );
        let v4_resaved: serde_json::Value =
            serde_json::from_str(&restored_v4.save_json(&content, "forest").unwrap()).unwrap();
        assert_eq!(v4_resaved["content_version"], "demo-v6");

        let mut version_five = current.clone();
        version_five["content_version"] = serde_json::Value::from("demo-v5");
        let restored_v5 =
            Simulation::from_save_json(&content, "forest", &version_five.to_string()).unwrap();
        assert_eq!(
            restored_v5.progression_character(player).unwrap(),
            simulation.progression_character(player).unwrap()
        );
        let v5_resaved: serde_json::Value =
            serde_json::from_str(&restored_v5.save_json(&content, "forest").unwrap()).unwrap();
        assert_eq!(v5_resaved["content_version"], "demo-v6");

        let mut version_three = current;
        version_three["content_version"] = serde_json::Value::from("demo-v3");
        let player_key = player.as_u64().to_string();
        let record = &mut version_three["simulation"]["progression"][player_key];
        for field in ["learned_nodes", "previous_job_nodes"] {
            if let Some(nodes) = record[field].as_array_mut() {
                for node in nodes {
                    if node == "acolyte_al_heal_rank_1" {
                        *node = serde_json::Value::from("starter_basic_heal");
                    }
                }
            }
        }
        for field in ["learned_skills"] {
            if let Some(skills) = record[field].as_array_mut() {
                for skill in skills {
                    if skill == "al_heal" {
                        *skill = serde_json::Value::from("basic_heal");
                    }
                }
            }
        }
        for field in ["learned_skill_ranks", "selected_skill_ranks"] {
            if let Some(ranks) = record[field].as_object_mut() {
                if let Some(rank) = ranks.remove("al_heal") {
                    ranks.insert("basic_heal".to_owned(), rank);
                }
            }
        }
        let restored_v3 =
            Simulation::from_save_json(&content, "forest", &version_three.to_string()).unwrap();
        let record_v3 = restored_v3.progression_character(player).unwrap();
        assert!(record_v3.learned_nodes().contains("acolyte_al_heal_rank_1"));
        assert!(record_v3.knows_skill("al_heal"));
        assert_eq!(record_v3.learned_skill_rank("al_heal"), 1);
        assert_eq!(
            record_v3.job_xp(),
            simulation.progression_character(player).unwrap().job_xp()
        );
        assert_eq!(
            record_v3.learned_nodes(),
            simulation
                .progression_character(player)
                .unwrap()
                .learned_nodes()
        );
    }

    #[test]
    fn growth_routines_apply_one_core_owned_action_in_the_requested_domain() {
        let (content, mut simulation, player) = player_with_points(60);
        let mut stat_provider = FixedGrowthDecision(GrowthDecision::AllocateStat {
            stat: BaseStat::Vitality,
            count: 1,
        });

        assert_eq!(
            simulation
                .apply_growth_routine(&content, player, GrowthDomain::Stats, &mut stat_provider)
                .unwrap(),
            Some(GrowthDecision::AllocateStat {
                stat: BaseStat::Vitality,
                count: 1,
            })
        );
        let record = simulation.progression_character(player).unwrap();
        assert_eq!(record.unspent_stat_points(), 49);
        assert_eq!(record.base_stats().vitality(), 2);
        assert_eq!(simulation.world().entity(player).unwrap().current_hp(), 60);
        assert_eq!(simulation.world().entity(player).unwrap().maximum_hp(), 112);

        let mut skill_provider = FixedGrowthDecision(GrowthDecision::LearnSkillNode {
            node_id: "acolyte_al_heal_rank_2".to_owned(),
        });
        assert_eq!(
            simulation
                .apply_growth_routine(&content, player, GrowthDomain::Skills, &mut skill_provider)
                .unwrap(),
            Some(GrowthDecision::LearnSkillNode {
                node_id: "acolyte_al_heal_rank_2".to_owned(),
            })
        );
        let record = simulation.progression_character(player).unwrap();
        assert_eq!(record.unspent_skill_points(), 0);
        assert!(record.knows_skill("al_heal"));
    }

    #[test]
    fn growth_routine_rejects_cross_domain_decisions_and_does_not_revive_ko() {
        let (content, mut simulation, player) = player_with_points(0);
        let before = simulation.progression_character(player).unwrap().clone();
        let mut provider = FixedGrowthDecision(GrowthDecision::AllocateStat {
            stat: BaseStat::Vitality,
            count: 1,
        });
        assert!(matches!(
            simulation.apply_growth_routine(&content, player, GrowthDomain::Stats, &mut provider),
            Err(GrowthEvaluationError::InvalidDecision)
        ));
        assert_eq!(simulation.world().entity(player).unwrap().current_hp(), 0);
        assert_eq!(simulation.progression_character(player).unwrap(), &before);

        let mut cross_domain = FixedGrowthDecision(GrowthDecision::LearnSkillNode {
            node_id: "acolyte_al_heal_rank_2".to_owned(),
        });
        assert!(matches!(
            simulation.apply_growth_routine(
                &content,
                player,
                GrowthDomain::Stats,
                &mut cross_domain
            ),
            Err(GrowthEvaluationError::InvalidDecision)
        ));
        assert_eq!(simulation.progression_character(player).unwrap(), &before);
    }

    #[test]
    fn npc_growth_keeps_skill_points_when_its_class_tree_is_undefined() {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        simulation.initialize_progression_actor(&content, actor, ProgressionRole::Tank);
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&actor).unwrap().apply_xp(
            rules,
            rules.base_xp_thresholds()[1],
            rules.job_xp_thresholds()[1],
        );

        let context = simulation
            .growth_context(&content, actor, GrowthDomain::Skills)
            .unwrap();
        assert!(!context.skill_tree_available());
        assert!(context.nodes().is_empty());
        let points_before = simulation
            .progression_character(actor)
            .unwrap()
            .unspent_skill_points();
        assert!(points_before > 0);

        let mut builtin = BuiltinRoutineProvider;
        assert_eq!(
            simulation
                .apply_growth_routine(&content, actor, GrowthDomain::Skills, &mut builtin)
                .unwrap(),
            Some(GrowthDecision::Wait)
        );
        assert_eq!(
            simulation
                .progression_character(actor)
                .unwrap()
                .unspent_skill_points(),
            points_before
        );
    }

    fn aqua_benedicta_fixture(empty_bottles: u32) -> (ContentPack, Simulation, EntityId) {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let player = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                player,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "試験player"),
                None,
            )
            .unwrap();
        simulation.allocate_character_id(player).unwrap();
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&player).unwrap().apply_xp(
            rules,
            rules.base_xp_thresholds()[1],
            rules.job_xp_thresholds()[1],
        );
        simulation
            .learn_skill_node(&content, player, "acolyte_al_holywater_rank_1")
            .unwrap();
        if empty_bottles > 0 {
            let rules = content.progression().unwrap();
            let character = simulation.progression.get_mut(&player).unwrap();
            character.credit_wallet(100, rules.wallet_cap()).unwrap();
            simulation
                .buy_item(&content, player, "safe_camp", "empty_bottle", empty_bottles)
                .unwrap();
        }
        (content, simulation, player)
    }

    fn aqua_benedicta_space(
        actor: EntityId,
        position: WorldPosition,
        water: bool,
    ) -> LineOfSightResults {
        let mut space = LineOfSightResults::new();
        space.set_terrain_attributes(actor, position, crate::TerrainAttributes::new(water));
        space
    }

    fn aqua_benedicta_request(actor: EntityId) -> CombatRequest {
        CombatRequest::use_skill(actor, actor, "al_holywater")
    }

    #[test]
    fn aqua_benedicta_requires_fresh_water_bottle_mana_and_product_capacity() {
        let (content, mut simulation, player) = aqua_benedicta_fixture(1);
        let position = simulation.world.entity(player).unwrap().position();
        let missing_query = simulation
            .advance_combat_tick(
                &content,
                &[aqua_benedicta_request(player)],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert_eq!(
            missing_query.combat_rejections()[0].reason(),
            CombatRejectionReason::TerrainQueryUnavailable
        );
        let dry_land = simulation
            .advance_combat_tick(
                &content,
                &[aqua_benedicta_request(player)],
                &aqua_benedicta_space(player, position, false),
            )
            .unwrap();
        assert_eq!(
            dry_land.combat_rejections()[0].reason(),
            CombatRejectionReason::WaterRequired
        );

        let (content, mut no_bottle, player) = aqua_benedicta_fixture(0);
        let position = no_bottle.world.entity(player).unwrap().position();
        let rejected = no_bottle
            .advance_combat_tick(
                &content,
                &[aqua_benedicta_request(player)],
                &aqua_benedicta_space(player, position, true),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::EmptyBottleNotOwned
        );

        let (content, mut low_mana, player) = aqua_benedicta_fixture(1);
        let position = low_mana.world.entity(player).unwrap().position();
        low_mana.world.mana_mut(player).unwrap().consume(95);
        let rejected = low_mana
            .advance_combat_tick(
                &content,
                &[aqua_benedicta_request(player)],
                &aqua_benedicta_space(player, position, true),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::NotEnoughMana
        );

        let (content, mut full_product, player) = aqua_benedicta_fixture(1);
        let position = full_product.world.entity(player).unwrap().position();
        full_product
            .progression
            .get_mut(&player)
            .unwrap()
            .add_inventory_stack("holy_water", 99, 99)
            .unwrap();
        let before_mp = full_product
            .world
            .entity(player)
            .unwrap()
            .mana()
            .current_mp();
        let rejected = full_product
            .advance_combat_tick(
                &content,
                &[aqua_benedicta_request(player)],
                &aqua_benedicta_space(player, position, true),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::InventoryCapacityExceeded
        );
        assert_eq!(
            full_product
                .world
                .entity(player)
                .unwrap()
                .mana()
                .current_mp(),
            before_mp
        );
        assert_eq!(
            full_product
                .progression_character(player)
                .unwrap()
                .inventory()["empty_bottle"],
            1
        );
    }

    #[test]
    fn aqua_benedicta_completes_atomically_with_dex_cast_and_v7_save_roundtrip() {
        let (content, mut simulation, player) = aqua_benedicta_fixture(2);
        assert!(
            simulation
                .progression_character(player)
                .unwrap()
                .save_state_is_valid(&content)
        );
        simulation
            .allocate_base_stat(&content, player, BaseStat::Dexterity, 19)
            .unwrap();
        assert!(
            simulation
                .progression_character(player)
                .unwrap()
                .save_state_is_valid(&content)
        );
        let position = simulation.world.entity(player).unwrap().position();
        let dexterity = simulation
            .actor_effective_stats(&content, player)
            .dexterity();
        let expected_cast_ticks =
            crate::formulas::pre_renewal::dex_scaled_cast_ticks(20, dexterity);
        let before_mp = simulation.world.entity(player).unwrap().mana().current_mp();
        let started = simulation
            .advance_combat_tick(
                &content,
                &[
                    aqua_benedicta_request(player),
                    aqua_benedicta_request(player),
                ],
                &aqua_benedicta_space(player, position, true),
            )
            .unwrap();
        assert!(started.combat_events().iter().any(|event| {
            matches!(event, CombatEvent::CastStarted { actor, skill_id, .. }
                if *actor == player && skill_id == "al_holywater")
        }));
        assert_eq!(
            started.combat_rejections()[0].reason(),
            CombatRejectionReason::AlreadyCasting
        );
        let completes_at = simulation
            .combat_status(player)
            .unwrap()
            .cast()
            .unwrap()
            .completes_at_tick();
        assert_eq!(
            completes_at - simulation.tick(),
            u64::from(expected_cast_ticks)
        );
        assert_eq!(
            simulation.world.entity(player).unwrap().mana().current_mp(),
            before_mp
        );
        assert_eq!(
            simulation
                .progression_character(player)
                .unwrap()
                .inventory()["empty_bottle"],
            2
        );

        let mut completed = None;
        while simulation.tick() < completes_at {
            let result = simulation
                .advance_combat_tick(&content, &[], &aqua_benedicta_space(player, position, true))
                .unwrap();
            if result.combat_events().iter().any(|event| {
                matches!(event, CombatEvent::CastCompleted { actor, skill_id, .. }
                    if *actor == player && skill_id == "al_holywater")
            }) {
                completed = Some(result);
            }
        }
        let completed = completed.expect("Aqua Benedicta completes at the DEX-scaled cast tick");
        assert_eq!(
            simulation.world.entity(player).unwrap().mana().current_mp(),
            before_mp - 10
        );
        assert_eq!(
            simulation
                .progression_character(player)
                .unwrap()
                .inventory()["empty_bottle"],
            1
        );
        assert_eq!(
            simulation
                .progression_character(player)
                .unwrap()
                .inventory()["holy_water"],
            1
        );
        assert!(completed.internal_effects().iter().any(|effect| {
            matches!(effect, InternalEffectEvent::ManaSpent { actor, amount: 10 }
                if *actor == player)
        }));
        assert_eq!(
            simulation
                .combat_status(player)
                .unwrap()
                .recovery_remaining_ticks(),
            10
        );
        let recovery_rejected = simulation
            .advance_combat_tick(
                &content,
                &[aqua_benedicta_request(player)],
                &aqua_benedicta_space(player, position, true),
            )
            .unwrap();
        assert_eq!(
            recovery_rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::Recovery
        );

        add_save_party(&content, &mut simulation, player);
        let snapshot = simulation.save_json(&content, "forest").unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&snapshot).unwrap()["schema_version"],
            7
        );
        let snapshot_value = serde_json::from_str::<serde_json::Value>(&snapshot).unwrap();
        for (actor, record) in snapshot_value["simulation"]["progression"]
            .as_object()
            .unwrap()
        {
            let record: crate::CharacterProgression =
                serde_json::from_value(record.clone()).unwrap();
            assert!(
                record.save_state_is_valid(&content),
                "serialized progression is invalid for actor {actor}"
            );
        }
        let loaded = Simulation::from_save_json(&content, "forest", &snapshot).unwrap();
        assert_eq!(
            loaded.progression_character(player).unwrap().inventory(),
            simulation
                .progression_character(player)
                .unwrap()
                .inventory()
        );
        assert_eq!(
            loaded.world.entity(player).unwrap().mana().current_mp(),
            before_mp - 10
        );
    }

    #[test]
    fn aqua_benedicta_cancels_on_cast_movement_death_and_water_loss_without_cost() {
        for cancel_case in ["movement", "death"] {
            let (content, mut simulation, player) = aqua_benedicta_fixture(1);
            let position = simulation.world.entity(player).unwrap().position();
            simulation
                .advance_combat_tick(
                    &content,
                    &[aqua_benedicta_request(player)],
                    &aqua_benedicta_space(player, position, true),
                )
                .unwrap();
            let next_position = if cancel_case == "movement" {
                WorldPosition::try_new(1.0, 0.0, 0.0).unwrap()
            } else {
                position
            };
            if cancel_case == "movement" {
                simulation
                    .commit_space_positions(&[(player, next_position)])
                    .unwrap();
            } else {
                simulation
                    .world
                    .health_mut(player)
                    .unwrap()
                    .apply_damage(100);
            }
            let cancelled = simulation
                .advance_combat_tick(
                    &content,
                    &[],
                    &aqua_benedicta_space(player, next_position, true),
                )
                .unwrap();
            let expected = if cancel_case == "movement" {
                CastCancelReason::Movement
            } else {
                CastCancelReason::ActorDead
            };
            assert!(cancelled.combat_events().iter().any(|event| {
                matches!(event, CombatEvent::CastCancelled { actor, skill_id, reason, .. }
                    if *actor == player && skill_id == "al_holywater" && *reason == expected)
            }));
            assert_eq!(
                simulation.world.entity(player).unwrap().mana().current_mp(),
                100
            );
            assert_eq!(
                simulation
                    .progression_character(player)
                    .unwrap()
                    .inventory()["empty_bottle"],
                1
            );
            assert!(
                !simulation
                    .progression_character(player)
                    .unwrap()
                    .inventory()
                    .contains_key("holy_water")
            );
        }

        for query_case in ["dry", "missing"] {
            let (content, mut simulation, player) = aqua_benedicta_fixture(1);
            let position = simulation.world.entity(player).unwrap().position();
            let started = simulation
                .advance_combat_tick(
                    &content,
                    &[aqua_benedicta_request(player)],
                    &aqua_benedicta_space(player, position, true),
                )
                .unwrap();
            let completes_at = started
                .combat_events()
                .iter()
                .find_map(|event| match event {
                    CombatEvent::CastStarted {
                        actor,
                        skill_id,
                        completes_at_tick,
                        ..
                    } if *actor == player && skill_id == "al_holywater" => Some(*completes_at_tick),
                    _ => None,
                })
                .unwrap();
            let expected = if query_case == "dry" {
                CombatRejectionReason::WaterRequired
            } else {
                CombatRejectionReason::TerrainQueryUnavailable
            };
            let mut cancelled_for_expected_reason = false;
            while simulation.tick() < completes_at {
                let space = if query_case == "dry" {
                    aqua_benedicta_space(player, position, false)
                } else {
                    LineOfSightResults::new()
                };
                let result = simulation
                    .advance_combat_tick(&content, &[], &space)
                    .unwrap();
                cancelled_for_expected_reason |= result.combat_events().iter().any(|event| {
                    matches!(event, CombatEvent::CastCancelled {
                        actor,
                        skill_id,
                        reason: CastCancelReason::InvalidAtCompletion(reason),
                        ..
                    } if *actor == player && skill_id == "al_holywater" && *reason == expected)
                });
            }
            assert!(
                cancelled_for_expected_reason,
                "{query_case} query did not cancel at completion"
            );
            assert_eq!(
                simulation.world.entity(player).unwrap().mana().current_mp(),
                100
            );
            assert_eq!(
                simulation
                    .progression_character(player)
                    .unwrap()
                    .inventory()["empty_bottle"],
                1
            );
            assert!(
                !simulation
                    .progression_character(player)
                    .unwrap()
                    .inventory()
                    .contains_key("holy_water")
            );
        }

        let (content, mut simulation, player) = aqua_benedicta_fixture(1);
        let position = simulation.world.entity(player).unwrap().position();
        simulation
            .advance_combat_tick(
                &content,
                &[aqua_benedicta_request(player)],
                &aqua_benedicta_space(player, position, true),
            )
            .unwrap();
        let stack_cap = content.item("holy_water").unwrap().stack_cap().unwrap();
        simulation
            .progression
            .get_mut(&player)
            .unwrap()
            .add_inventory_stack("holy_water", stack_cap, stack_cap)
            .unwrap();
        let mut capacity_rejected_at_completion = false;
        while simulation.combat_status(player).unwrap().cast().is_some() {
            let result = simulation
                .advance_combat_tick(&content, &[], &aqua_benedicta_space(player, position, true))
                .unwrap();
            capacity_rejected_at_completion |= result.combat_events().iter().any(|event| {
                matches!(event, CombatEvent::CastCancelled {
                    actor,
                    skill_id,
                    reason: CastCancelReason::InvalidAtCompletion(CombatRejectionReason::InventoryCapacityExceeded),
                    ..
                } if *actor == player && skill_id == "al_holywater")
            });
        }
        assert!(capacity_rejected_at_completion);
        assert_eq!(
            simulation.world.entity(player).unwrap().mana().current_mp(),
            100
        );
        let inventory = simulation
            .progression_character(player)
            .unwrap()
            .inventory();
        assert_eq!(inventory["empty_bottle"], 1);
        assert_eq!(inventory["holy_water"], stack_cap);
    }

    #[test]
    fn priest_sp_recovery_passive_uses_rank_formula_fixed_tick_and_max_mp_cap() {
        let content = ContentPack::embedded_demo().unwrap();
        for rank in [1, 10] {
            let (content, mut simulation, player, tank, _) =
                priest_runtime_fixture(content.clone(), 1_000);
            learn_priest_rank(&content, &mut simulation, player, "mg_srecovery", rank);
            let passive_request = simulation
                .advance_combat_tick(
                    &content,
                    &[CombatRequest::use_skill_at_rank(
                        player,
                        player,
                        "mg_srecovery",
                        rank,
                    )],
                    &LineOfSightResults::new(),
                )
                .unwrap();
            assert_eq!(
                passive_request.combat_rejections()[0].reason(),
                CombatRejectionReason::PassiveSkillCannotBeActivated
            );
            assert_eq!(simulation.combat_status(player).unwrap().current_mp(), 0);
            assert_eq!(
                simulation
                    .combat_status(player)
                    .unwrap()
                    .recovery_remaining_ticks(),
                0
            );

            let intelligence = simulation
                .actor_effective_stats(&content, player)
                .intelligence();
            let high_intelligence = if intelligence >= 120 {
                (intelligence - 120) / 2 + 4
            } else {
                0
            };
            let natural_base = 1 + intelligence / 6 + 1_000 / 100 + high_intelligence;
            let expected_passive = u32::from(rank) * (3 + 1_000 / 500);
            for _ in 1..159 {
                simulation
                    .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                    .unwrap();
            }
            assert_eq!(simulation.tick(), 159);
            assert_eq!(simulation.combat_status(player).unwrap().current_mp(), 0);
            simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
            assert_eq!(
                simulation.combat_status(player).unwrap().current_mp(),
                natural_base + expected_passive,
                "rank {rank} recovers on tick 160"
            );
            assert_eq!(simulation.combat_status(tank).unwrap().current_mp(), 100);
        }

        let (content, mut simulation, player, tank, _) =
            priest_runtime_fixture(ContentPack::embedded_demo().unwrap(), 1_000);
        learn_priest_rank(&content, &mut simulation, player, "mg_srecovery", 10);
        *simulation.world.mana_mut(player).unwrap() = Mana::new(995, 1_000);
        *simulation.world.health_mut(tank).unwrap() = Health::new(0, 180);
        *simulation.world.mana_mut(tank).unwrap() = Mana::new(0, 100);
        for _ in 0..160 {
            simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        assert_eq!(
            simulation.combat_status(player).unwrap().current_mp(),
            1_000
        );
        assert_eq!(simulation.combat_status(tank).unwrap().current_mp(), 0);
    }

    #[test]
    fn impositio_refreshes_ranked_atk_bonuses_saves_and_expires_through_status_runtime() {
        let (content, mut simulation, player, tank, enemy) =
            priest_runtime_fixture(ContentPack::embedded_demo().unwrap(), 100);
        learn_priest_rank(&content, &mut simulation, player, "pr_impositio", 5);
        *simulation.world.mana_mut(player).unwrap() = Mana::new(100, 100);
        let first = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    tank,
                    "pr_impositio",
                    1,
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(first.combat_rejections().is_empty());
        assert_eq!(simulation.statuses.weapon_attack_bonus(tank, &content), 5);
        assert_eq!(simulation.statuses.magic_attack_bonus(tank, &content), 5);
        assert!(!simulation.statuses.has(player, "impositio"));
        assert!(!simulation.statuses.has(enemy, "impositio"));

        for _ in 0..59 {
            simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        let refresh = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    tank,
                    "pr_impositio",
                    5,
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(refresh.combat_rejections().is_empty());
        assert_eq!(simulation.statuses.weapon_attack_bonus(tank, &content), 25);
        assert_eq!(simulation.statuses.magic_attack_bonus(tank, &content), 25);
        assert_eq!(
            simulation
                .combat_status(player)
                .unwrap()
                .recovery_remaining_ticks(),
            60
        );
        let status = simulation
            .statuses
            .observations(tank, simulation.tick())
            .into_iter()
            .find(|status| status.id() == "impositio")
            .unwrap();
        assert_eq!(status.stacks(), 1);
        assert!(status.remaining_ticks() >= 1_198);

        let snapshot = simulation.save_json(&content, "forest").unwrap();
        let mut restored = Simulation::from_save_json(&content, "forest", &snapshot).unwrap();
        assert_eq!(restored.statuses.weapon_attack_bonus(tank, &content), 25);
        assert_eq!(restored.statuses.magic_attack_bonus(tank, &content), 25);
        for _ in 0..1_200 {
            restored
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        assert!(restored.statuses.has(tank, "impositio"));
        restored
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        assert!(!restored.statuses.has(tank, "impositio"));

        *restored.world.mana_mut(player).unwrap() = Mana::new(0, 100);
        let insufficient = restored
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    tank,
                    "pr_impositio",
                    5,
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert_eq!(
            insufficient.combat_rejections()[0].reason(),
            CombatRejectionReason::NotEnoughMana
        );
        assert_eq!(restored.combat_status(player).unwrap().current_mp(), 0);
        assert_eq!(
            restored
                .combat_status(player)
                .unwrap()
                .recovery_remaining_ticks(),
            0
        );
        assert!(!restored.statuses.has(tank, "impositio"));
    }

    #[test]
    fn magnificat_and_gloria_apply_to_remote_party_roster_members_but_not_enemies() {
        let (content, mut simulation, player, tank, enemy) =
            priest_runtime_fixture(ContentPack::embedded_demo().unwrap(), 100);
        learn_priest_rank(&content, &mut simulation, player, "pr_kyrie", 4);
        learn_priest_rank(&content, &mut simulation, player, "pr_magnificat", 3);
        learn_priest_rank(&content, &mut simulation, player, "pr_gloria", 5);
        simulation
            .world
            .set_position(tank, WorldPosition::try_new(100.0, 0.0, 0.0).unwrap());
        *simulation.world.mana_mut(player).unwrap() = Mana::new(100, 100);
        *simulation.world.mana_mut(tank).unwrap() = Mana::new(0, 100);
        *simulation.world.mana_mut(enemy).unwrap() = Mana::new(0, 100);
        let started = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "pr_magnificat",
                    1,
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(started.combat_rejections().is_empty());
        assert!(started.combat_events().iter().any(|event| matches!(
            event,
            CombatEvent::CastStarted { actor, skill_id, .. }
                if *actor == player && skill_id == "pr_magnificat"
        )));
        for _ in 0..120 {
            if simulation.combat_status(player).unwrap().cast().is_none() {
                break;
            }
            simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        assert!(simulation.combat_status(player).unwrap().cast().is_none());
        assert_eq!(simulation.combat_status(player).unwrap().current_mp(), 60);
        for actor in [player, tank] {
            assert!(simulation.statuses.has(actor, "magnificat"));
            assert_eq!(
                simulation
                    .statuses
                    .mana_recovery_rate_basis_points(actor, &content),
                10_000
            );
        }
        assert!(!simulation.statuses.has(enemy, "magnificat"));
        assert_eq!(
            simulation
                .statuses
                .mana_recovery_rate_basis_points(enemy, &content),
            0
        );

        let natural_recovery = |simulation: &Simulation, actor| {
            let entity = simulation.world.entity(actor).unwrap();
            let intelligence = simulation
                .actor_effective_stats(&content, actor)
                .intelligence();
            1 + intelligence / 6
                + entity.mana().maximum_mp() / 100
                + if intelligence >= 120 {
                    (intelligence - 120) / 2 + 4
                } else {
                    0
                }
        };
        let expected_player_recovery = natural_recovery(&simulation, player);
        let expected_tank_recovery = natural_recovery(&simulation, tank);
        *simulation.world.mana_mut(player).unwrap() = Mana::new(0, 100);
        *simulation.world.mana_mut(tank).unwrap() = Mana::new(0, 100);
        *simulation.world.mana_mut(enemy).unwrap() = Mana::new(0, 100);
        while simulation.tick() < 160 {
            simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        assert_eq!(
            simulation.combat_status(player).unwrap().current_mp(),
            expected_player_recovery * 2
        );
        assert_eq!(
            simulation.combat_status(tank).unwrap().current_mp(),
            expected_tank_recovery * 2
        );
        assert_eq!(simulation.combat_status(enemy).unwrap().current_mp(), 0);

        *simulation.world.mana_mut(player).unwrap() = Mana::new(100, 100);
        let gloria = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "pr_gloria",
                    5,
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(gloria.combat_rejections().is_empty());
        for actor in [player, tank] {
            assert!(simulation.statuses.has(actor, "gloria"));
            assert_eq!(
                simulation.actor_effective_stats(&content, actor).luck(),
                simulation
                    .progression_character(actor)
                    .unwrap()
                    .base_stats()
                    .luck() as u32
                    + 30
            );
        }
        assert!(!simulation.statuses.has(enemy, "gloria"));
    }

    #[test]
    fn mace_mastery_recalculates_for_each_equipped_weapon_and_survives_save() {
        let content = c1_free_weapon_shop_content();
        let (rank_one_content, mut rank_one_simulation, rank_one_player, _, rank_one_enemy) =
            priest_runtime_fixture(content.clone(), 100);
        learn_priest_rank(
            &rank_one_content,
            &mut rank_one_simulation,
            rank_one_player,
            "pr_macemastery",
            1,
        );
        rank_one_simulation
            .progression
            .get_mut(&rank_one_player)
            .unwrap()
            .receive(3, &BTreeMap::new());
        let rank_one_mace = rank_one_simulation
            .buy_item(
                &rank_one_content,
                rank_one_player,
                "safe_camp",
                "practice_mace",
                1,
            )
            .unwrap()[0];
        rank_one_simulation
            .equip_item(&rank_one_content, rank_one_player, rank_one_mace)
            .unwrap();
        assert_eq!(
            rank_one_simulation
                .normal_attack_input(&rank_one_content, rank_one_player, rank_one_enemy, 1)
                .unwrap()
                .attack
                .equipment_attack_bonus,
            3
        );

        let (content, mut simulation, player, _, enemy) = priest_runtime_fixture(content, 100);
        learn_priest_rank(&content, &mut simulation, player, "pr_macemastery", 10);
        simulation
            .progression
            .get_mut(&player)
            .unwrap()
            .receive(3, &BTreeMap::new());
        let mace = simulation
            .buy_item(&content, player, "safe_camp", "practice_mace", 1)
            .unwrap()[0];
        let two_hand_mace = simulation
            .buy_item(&content, player, "safe_camp", "practice_two_hand_mace", 1)
            .unwrap()[0];
        let staff = simulation
            .buy_item(&content, player, "safe_camp", "healing_staff", 1)
            .unwrap()[0];

        simulation.equip_item(&content, player, mace).unwrap();
        let mace_input = simulation
            .normal_attack_input(&content, player, enemy, 1)
            .unwrap();
        assert_eq!(
            simulation.normal_attack_weapon(&content, player).2,
            crate::WeaponType::Mace
        );
        assert_eq!(mace_input.attack.equipment_attack_bonus, 30);

        simulation.equip_item(&content, player, staff).unwrap();
        let staff_input = simulation
            .normal_attack_input(&content, player, enemy, 1)
            .unwrap();
        assert_eq!(
            simulation.normal_attack_weapon(&content, player).2,
            crate::WeaponType::Staff
        );
        assert_eq!(staff_input.attack.equipment_attack_bonus, 0);

        simulation
            .equip_item(&content, player, two_hand_mace)
            .unwrap();
        let two_hand_input = simulation
            .normal_attack_input(&content, player, enemy, 1)
            .unwrap();
        assert_eq!(
            simulation.normal_attack_weapon(&content, player).2,
            crate::WeaponType::TwoHandMace
        );
        assert_eq!(two_hand_input.attack.equipment_attack_bonus, 30);
        let snapshot = simulation.save_json(&content, "forest").unwrap();
        let restored = Simulation::from_save_json(&content, "forest", &snapshot).unwrap();
        assert_eq!(
            restored
                .normal_attack_input(&content, player, enemy, 1)
                .unwrap()
                .attack
                .equipment_attack_bonus,
            30
        );
        assert_eq!(
            restored.normal_attack_weapon(&content, player).2,
            crate::WeaponType::TwoHandMace
        );
    }
}
