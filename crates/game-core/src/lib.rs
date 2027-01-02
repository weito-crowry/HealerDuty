//! Godot-independent health and fixed-tick state for HealerDuty.

mod ai;
mod content;
pub mod formulas;
mod health;
mod party;
mod perception;
mod position;
mod progression;
mod routine;
mod simulation;
mod space;
mod world;

pub use ai::{
    AutonomousSessionError, NPC_DECISION_INTERVAL_TICKS, NpcAction, NpcAiState, NpcAssignment,
    NpcAvoidanceKind, NpcMovementIntent, NpcMovementKind,
};
pub use content::{
    AreaTargetShape, AreaTargeting, AttackRangeClass, BossEncounterDefinition, BossPhaseDefinition,
    BossSummonDefinition, ContentError, ContentPack, DEFAULT_UNDEAD_DETECTION, Element,
    EquipmentSlot, GroundUnitDefinition, ItemDefinition, ItemEffect, ItemKind, LootEntry,
    LootTable, MonsterAggroPolicy, MonsterBehavior, MonsterCombatLoadout, MonsterDefinition,
    MonsterReward, MonsterSecondaryCondition, MonsterSecondarySkill, NpcPersonalityOverrides,
    NpcPersonalityProfile, NpcRole, NpcRoleDefinition, Race, ShopDefinition, ShopListing,
    SkillActivationKind, SkillCatalogEffect, SkillCraftingEffect, SkillDamageFormula,
    SkillDefinition, SkillEffect, SkillEffectScope, SkillExecutionState, SkillHealingFormula,
    SkillItemCost, SkillRankEffectParameters, SkillRankParameters, SkillRankPrerequisite,
    SkillSuccessFormula, SkillTreeAcquisition, SkillTreeBranch, SkillTreeDefinition,
    SkillTreeGrant, SkillTreeNode, SkillTreeNodeDomain, SkillWorldTransfer, SpawnPoint,
    SpawnRegion, StatusClassification, StatusDefinition, StatusModifier, StatusStacking,
    TargetRule, ThreatMode, UndeadDetectionType, WeaponDefinition, WeaponType, is_undead,
    is_undead_or_demon,
};
pub use health::{HealingOutcome, Health, Mana};
pub use party::{
    AutonomousHuntingState, CampRecoveryError, CampRecoverySummary, PartyHuntingMode, PartyOrder,
    PartyOrderError,
};
pub use perception::{
    HealthCondition, HealthObservation, ManaObservation, ObservationTier, PerceivedEntity,
    PerceivedEvent, PerceivedEventKind, PerceivedStatus, PerceptionAxis, PerceptionError,
    PerceptionSettings, PerceptionView, SenseLevel, ThreatRank,
};
pub use position::{CoordinateAxis, PositionCommitError, WorldPosition, WorldPositionError};
pub use progression::{
    ACOLYTE_TO_PRIEST_MIN_JOB_LEVEL, BaseStat, BaseStats, CharacterJob, CharacterProgression,
    EquipmentInstance, InventoryError, ProgressionClass, ProgressionError, ProgressionGain,
    ProgressionRole, ProgressionRules, SkillPointHistory, StatAllocationQuote,
};
pub use routine::{
    BehaviorCharacterIdentity, BehaviorCombatRequest, BehaviorContext, BehaviorDecision,
    BehaviorGroundUnit, BehaviorMonsterLoadout, BehaviorMovementCandidate, BehaviorMovementRequest,
    BehaviorRolePositioning, BehaviorRoleSkills, BehaviorSecondaryCondition, BehaviorSkill,
    BehaviorSpatialTarget, BehaviorTelegraph, BuiltinRoutineProvider, GrowthContext,
    GrowthDecision, GrowthDomain, GrowthEvaluationError, GrowthNode, GrowthNodeBlockReason,
    PartyContext, PartyDecision, PartyDecisionPhase, PartyMemberHealth, PartyRecoveryContext,
    PartyTankVitals, PartyTargetCandidate, PlayerBehaviorContext, PlayerBehaviorResult,
    RoutineCandidateId, RoutineDomain, RoutineFailure, RoutineFailureKind, RoutineMovementKind,
    RoutinePerceptionView, RoutineProvider, RoutineProviderError, RoutineTickResult,
};
pub use simulation::{
    ActorCombatReport, BossEncounterError, CAST_MOVEMENT_INTERRUPT_DISTANCE_M, COMBAT_TICK_HZ,
    COMBAT_TICK_MILLISECONDS, CastCancelReason, CastProgress, CharacterIdError, CombatEvent,
    CombatFeedbackKind, CombatOutcome, CombatRejectionReason, CombatReport, CombatRequest,
    CombatRewardSummary, CombatSessionError, CombatSessionSummary, CombatStatus, DiagnosticCommand,
    FieldActorIdentity, FieldActorKind, FieldActorRegistration, FieldActorRegistrationError,
    FieldLifecycleEvent, FieldSpawnError, GroundUnitId, GroundUnitProjection, InternalEffectEvent,
    MAX_SAVE_BYTES, MapDestination, MapFlags, PerceivedCombatEvent, PerceivedTelegraph,
    RejectedCombatRequest, RejectedCommand, RejectionReason, RewardFailure, RewardRecipientSummary,
    RewardedMonster, SaveError, SaveValidationError, Simulation, SimulationError, SimulationEvent,
    SimulationSnapshot, StatusObservation, TelegraphId, TelegraphVisual, TeleportDestination,
    TeleportPlacement, TickResult, TrainingCommand, WarpPortalDestination, WarpPortalProjection,
    WorldTransfer,
};
pub use space::{
    GroundPositionQuery, LineOfSight, LineOfSightResults, NpcSpatialCandidate, NpcSpatialQuery,
    NpcSpatialSnapshot, SpaceQuery, SpatialQueryError, SpatialQueryResult, TerrainAttributes,
    TerrainAttributesQuery,
};
pub use world::{
    CampaignId, CharacterId, EntityId, EntityIdOverflow, EntitySnapshot, Faction, WorldState,
};
