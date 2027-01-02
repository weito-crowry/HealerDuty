//! Typed, engine-independent routine contracts for behavior, growth, and party choices.
//!
//! The public contexts contain only observer projections and core-issued candidate tokens.
//! The builtin behavior provider also receives a private crate-only input so the existing Rust
//! policy can remain byte-for-byte behaviorally equivalent without exposing its world snapshot.

use std::collections::{BTreeMap, BTreeSet};

use crate::ai::{
    NpcAction, NpcAiState, NpcAssignment, NpcDecisionInput, NpcMovementKind, TelegraphAwareness,
    action, action_with_destination, candidate_is_in_telegraph_safety_margin, decide_npc_action,
    evasion_candidate_score, is_plain_damage_attack, point_inside_telegraph,
    telegraph_can_hit_actor,
};
use crate::party::{AutonomousHuntingState, PartyHuntingMode, PartyOrder};
use crate::{
    BaseStat, BaseStats, CampaignId, CharacterId, CharacterProgression, CombatRequest,
    CombatStatus, EntityId, GroundPositionQuery, HealthObservation, LineOfSight,
    MonsterCombatLoadout, MonsterSecondaryCondition, NpcPersonalityOverrides,
    NpcPersonalityProfile, NpcRole, PerceivedEntity, PerceptionSettings, PerceptionView,
    ProgressionRole, SenseLevel, SkillActivationKind, SkillEffectScope, SkillExecutionState,
    SkillTreeGrant, StatusObservation, TargetRule, TelegraphId, TelegraphVisual,
    WarpPortalDestination, WorldPosition,
};

/// Candidate token issued for one actor, target, decision tick, and adapter result row.
///
/// Fields intentionally stay private: providers can return tokens they received in a context,
/// but cannot manufacture a destination or reuse a token for another actor or tick.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct RoutineCandidateId {
    domain: RoutineCandidateDomain,
    actor: EntityId,
    tick: u64,
    target: EntityId,
    index: usize,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum RoutineCandidateDomain {
    BehaviorSpatial,
    PartyTarget,
}

impl RoutineCandidateId {
    const fn new(
        domain: RoutineCandidateDomain,
        actor: EntityId,
        tick: u64,
        target: EntityId,
        index: usize,
    ) -> Self {
        Self {
            domain,
            actor,
            tick,
            target,
            index,
        }
    }

    pub(crate) const fn actor(self) -> EntityId {
        self.actor
    }

    pub(crate) const fn tick(self) -> u64 {
        self.tick
    }

    pub(crate) const fn target(self) -> EntityId {
        self.target
    }

    pub(crate) const fn index(self) -> usize {
        self.index
    }

    const fn is_behavior_spatial(self) -> bool {
        matches!(self.domain, RoutineCandidateDomain::BehaviorSpatial)
    }

    pub(crate) const fn is_party_target(self) -> bool {
        matches!(self.domain, RoutineCandidateDomain::PartyTarget)
    }

    const fn party_target(actor: EntityId, tick: u64, target: EntityId, index: usize) -> Self {
        Self::new(
            RoutineCandidateDomain::PartyTarget,
            actor,
            tick,
            target,
            index,
        )
    }

    const fn behavior_spatial(actor: EntityId, tick: u64, target: EntityId, index: usize) -> Self {
        Self::new(
            RoutineCandidateDomain::BehaviorSpatial,
            actor,
            tick,
            target,
            index,
        )
    }
}

/// Skill presentation and request hints derived from the existing content pack.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BehaviorSkill {
    id: String,
    display_name: String,
    description: String,
    activation: SkillActivationKind,
    execution_state: SkillExecutionState,
    effect_scope: SkillEffectScope,
    effect_ids: Vec<String>,
    target: TargetRule,
    attack_range_class: Option<crate::AttackRangeClass>,
    ground_unit: Option<BehaviorGroundUnit>,
    world_transfer: Option<crate::SkillWorldTransfer>,
    crafting_effect: Option<crate::SkillCraftingEffect>,
    range_m: u16,
    requires_line_of_sight: bool,
    mana_cost: u32,
    cast_ticks: u32,
    cooldown_ticks: u32,
    gcd_ticks: u32,
    recovery_ticks: u32,
    cooldown_remaining_ticks: u32,
    learned_rank: u8,
    selected_rank: u8,
    rank_parameters: Vec<crate::SkillRankParameters>,
    ready: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BehaviorGroundUnit {
    layout: u8,
    duration_ticks: u32,
    no_damage: bool,
    no_enemy: bool,
    no_reiteration: bool,
    no_overlap: bool,
    no_foot_set: bool,
    active_instance_limit: Option<u8>,
    ranged_single_unit: bool,
}

impl BehaviorGroundUnit {
    pub const fn layout(&self) -> u8 {
        self.layout
    }
    pub const fn duration_ticks(&self) -> u32 {
        self.duration_ticks
    }
    pub const fn no_damage(&self) -> bool {
        self.no_damage
    }
    pub const fn no_enemy(&self) -> bool {
        self.no_enemy
    }
    pub const fn no_reiteration(&self) -> bool {
        self.no_reiteration
    }
    pub const fn no_overlap(&self) -> bool {
        self.no_overlap
    }
    pub const fn no_foot_set(&self) -> bool {
        self.no_foot_set
    }
    pub const fn active_instance_limit(&self) -> Option<u8> {
        self.active_instance_limit
    }
    pub const fn ranged_single_unit(&self) -> bool {
        self.ranged_single_unit
    }
}

impl BehaviorSkill {
    pub(crate) fn from_content(
        skill: &crate::SkillDefinition,
        id: String,
        combat_status: &CombatStatus,
        cooldown_remaining_ticks: u32,
    ) -> Self {
        Self::from_content_ranked(skill, id, combat_status, cooldown_remaining_ticks, 1, 1)
    }

    pub(crate) fn from_content_ranked(
        skill: &crate::SkillDefinition,
        id: String,
        combat_status: &CombatStatus,
        cooldown_remaining_ticks: u32,
        learned_rank: u8,
        selected_rank: u8,
    ) -> Self {
        let selected = skill
            .rank_parameters(selected_rank)
            .or_else(|| skill.rank_parameters(1));
        let (mana_cost, cast_ticks, cooldown_ticks, gcd_ticks, recovery_ticks, range_m) = selected
            .map_or(
                (
                    skill.mana_cost(),
                    skill.cast_ticks(),
                    skill.cooldown_ticks(),
                    skill.gcd_ticks(),
                    skill.recovery_ticks(),
                    skill.range_m(),
                ),
                |rank| {
                    (
                        rank.mana_cost(),
                        rank.cast_ticks(),
                        rank.cooldown_ticks(),
                        rank.gcd_ticks(),
                        rank.recovery_ticks(),
                        rank.range_m(),
                    )
                },
            );
        let execution_state = selected.map_or(SkillExecutionState::NotImplemented, |rank| {
            rank.execution_state()
        });
        let effect_ids = selected.map_or_else(Vec::new, |rank| rank.effect_ids().to_vec());
        Self {
            id,
            display_name: skill.display_name().to_owned(),
            description: skill.description().to_owned(),
            activation: skill.activation(),
            execution_state,
            effect_scope: skill.effect_scope(),
            effect_ids,
            target: skill.target(),
            attack_range_class: skill.attack_range_class(),
            ground_unit: skill.ground_unit().map(|ground| BehaviorGroundUnit {
                layout: ground.layout(),
                duration_ticks: ground.duration_ticks(),
                no_damage: ground.no_damage(),
                no_enemy: ground.no_enemy(),
                no_reiteration: ground.no_reiteration(),
                no_overlap: ground.no_overlap(),
                no_foot_set: ground.no_foot_set(),
                active_instance_limit: ground.active_instance_limit(),
                ranged_single_unit: ground.ranged_single_unit(),
            }),
            world_transfer: skill.world_transfer(),
            crafting_effect: skill.crafting_effect(),
            range_m,
            requires_line_of_sight: skill.requires_line_of_sight(),
            mana_cost,
            cast_ticks,
            cooldown_ticks,
            gcd_ticks,
            recovery_ticks,
            cooldown_remaining_ticks,
            learned_rank,
            selected_rank,
            rank_parameters: skill.rank_parameters_all().to_vec(),
            ready: execution_state.is_usable()
                && skill.activation() == SkillActivationKind::Active
                && combat_status.cast().is_none()
                && combat_status.current_mp() >= mana_cost
                && cooldown_remaining_ticks == 0
                && combat_status.global_cooldown_remaining_ticks() == 0
                && combat_status.recovery_remaining_ticks() == 0,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub const fn activation(&self) -> SkillActivationKind {
        self.activation
    }
    pub const fn execution_state(&self) -> SkillExecutionState {
        self.execution_state
    }
    pub const fn effect_scope(&self) -> SkillEffectScope {
        self.effect_scope
    }
    pub fn effect_ids(&self) -> &[String] {
        &self.effect_ids
    }
    pub const fn target(&self) -> TargetRule {
        self.target
    }
    pub const fn attack_range_class(&self) -> Option<crate::AttackRangeClass> {
        self.attack_range_class
    }
    pub fn ground_unit(&self) -> Option<&BehaviorGroundUnit> {
        self.ground_unit.as_ref()
    }
    pub const fn world_transfer(&self) -> Option<crate::SkillWorldTransfer> {
        self.world_transfer
    }
    pub const fn crafting_effect(&self) -> Option<crate::SkillCraftingEffect> {
        self.crafting_effect
    }
    pub const fn range_m(&self) -> u16 {
        self.range_m
    }
    pub const fn requires_line_of_sight(&self) -> bool {
        self.requires_line_of_sight
    }
    pub const fn mana_cost(&self) -> u32 {
        self.mana_cost
    }
    pub const fn cast_ticks(&self) -> u32 {
        self.cast_ticks
    }
    pub const fn cooldown_ticks(&self) -> u32 {
        self.cooldown_ticks
    }
    pub const fn gcd_ticks(&self) -> u32 {
        self.gcd_ticks
    }
    pub const fn recovery_ticks(&self) -> u32 {
        self.recovery_ticks
    }
    pub const fn cooldown_remaining_ticks(&self) -> u32 {
        self.cooldown_remaining_ticks
    }
    pub const fn learned_rank(&self) -> u8 {
        self.learned_rank
    }
    pub const fn selected_rank(&self) -> u8 {
        self.selected_rank
    }
    pub fn rank_parameters(&self) -> &[crate::SkillRankParameters] {
        &self.rank_parameters
    }
    /// Resource and timer readiness only; target/range/LOS are still core-validated.
    pub const fn ready(&self) -> bool {
        self.ready
    }
}

/// Perceived position and current adapter LOS for the actor or one living session target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BehaviorSpatialTarget {
    id: EntityId,
    position: WorldPosition,
    distance_m: f64,
    line_of_sight: LineOfSight,
    facing: Option<WorldPosition>,
}

impl BehaviorSpatialTarget {
    pub const fn id(self) -> EntityId {
        self.id
    }
    pub const fn position(self) -> WorldPosition {
        self.position
    }
    pub const fn distance_m(self) -> f64 {
        self.distance_m
    }
    pub const fn line_of_sight(self) -> LineOfSight {
        self.line_of_sight
    }
    pub const fn line_of_sight_clear(self) -> bool {
        matches!(self.line_of_sight, LineOfSight::Clear)
    }
    pub const fn facing(self) -> Option<WorldPosition> {
        self.facing
    }
}

/// Persistent NPC identity projected to that actor's own behavior routine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BehaviorCharacterIdentity {
    campaign_id: CampaignId,
    character_id: CharacterId,
    class_id: String,
    personality_profile_id: String,
}

impl BehaviorCharacterIdentity {
    pub(crate) fn new(
        campaign_id: CampaignId,
        character_id: CharacterId,
        class_id: String,
        personality_profile_id: String,
    ) -> Self {
        Self {
            campaign_id,
            character_id,
            class_id,
            personality_profile_id,
        }
    }

    pub const fn campaign_id(&self) -> &CampaignId {
        &self.campaign_id
    }
    pub const fn character_id(&self) -> CharacterId {
        self.character_id
    }
    pub fn class_id(&self) -> &str {
        &self.class_id
    }
    pub fn personality_profile_id(&self) -> &str {
        &self.personality_profile_id
    }
}

/// Content-derived legal range band for the current NPC role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BehaviorRolePositioning {
    minimum_range_m: u16,
    preferred_range_m: u16,
    maximum_range_m: u16,
}

impl BehaviorRolePositioning {
    pub const fn minimum_range_m(self) -> u16 {
        self.minimum_range_m
    }
    pub const fn preferred_range_m(self) -> u16 {
        self.preferred_range_m
    }
    pub const fn maximum_range_m(self) -> u16 {
        self.maximum_range_m
    }
}

/// Skill identities selected by the authoritative core role content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BehaviorRoleSkills {
    attack_skill_id: String,
    taunt_skill_id: Option<String>,
    defense_skill_id: Option<String>,
    mana_restore_skill_id: Option<String>,
    fade_skill_id: Option<String>,
    area_skill_id: Option<String>,
    defense_status_id: Option<String>,
}

impl BehaviorRoleSkills {
    pub fn attack_skill_id(&self) -> &str {
        &self.attack_skill_id
    }
    pub fn taunt_skill_id(&self) -> Option<&str> {
        self.taunt_skill_id.as_deref()
    }
    pub fn defense_skill_id(&self) -> Option<&str> {
        self.defense_skill_id.as_deref()
    }
    pub fn mana_restore_skill_id(&self) -> Option<&str> {
        self.mana_restore_skill_id.as_deref()
    }
    pub fn fade_skill_id(&self) -> Option<&str> {
        self.fade_skill_id.as_deref()
    }
    pub fn area_skill_id(&self) -> Option<&str> {
        self.area_skill_id.as_deref()
    }
    pub fn defense_status_id(&self) -> Option<&str> {
        self.defense_status_id.as_deref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BehaviorSecondaryCondition {
    Always,
    TargetMissingStatus { status_id: String },
    SelfManaBelowAttackCost,
}

/// Content-derived, currently active monster loadout. It cannot authorize a request by itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BehaviorMonsterLoadout {
    primary_skill_id: String,
    secondary_skill_id: Option<String>,
    secondary_priority: Option<u8>,
    secondary_condition: Option<BehaviorSecondaryCondition>,
    minimum_range_m: u16,
    preferred_range_m: u16,
    maximum_range_m: u16,
}

impl BehaviorMonsterLoadout {
    fn from_content(loadout: &MonsterCombatLoadout) -> Self {
        let secondary = loadout.secondary_skill();
        let secondary_condition = secondary.map(|secondary| match secondary.condition() {
            MonsterSecondaryCondition::Always => BehaviorSecondaryCondition::Always,
            MonsterSecondaryCondition::TargetMissingStatus { status_id } => {
                BehaviorSecondaryCondition::TargetMissingStatus {
                    status_id: status_id.clone(),
                }
            }
            MonsterSecondaryCondition::SelfManaBelowAttackCost => {
                BehaviorSecondaryCondition::SelfManaBelowAttackCost
            }
        });
        Self {
            primary_skill_id: loadout.attack_skill_id().to_owned(),
            secondary_skill_id: secondary.map(|secondary| secondary.skill_id().to_owned()),
            secondary_priority: secondary.map(|secondary| secondary.priority()),
            secondary_condition,
            minimum_range_m: loadout.minimum_range_m(),
            preferred_range_m: loadout.preferred_range_m(),
            maximum_range_m: loadout.maximum_range_m(),
        }
    }
    pub fn primary_skill_id(&self) -> &str {
        &self.primary_skill_id
    }
    pub fn secondary_skill_id(&self) -> Option<&str> {
        self.secondary_skill_id.as_deref()
    }
    pub const fn secondary_priority(&self) -> Option<u8> {
        self.secondary_priority
    }
    pub fn secondary_condition(&self) -> Option<&BehaviorSecondaryCondition> {
        self.secondary_condition.as_ref()
    }
    pub const fn minimum_range_m(&self) -> u16 {
        self.minimum_range_m
    }
    pub const fn preferred_range_m(&self) -> u16 {
        self.preferred_range_m
    }
    pub const fn maximum_range_m(&self) -> u16 {
        self.maximum_range_m
    }
}

/// Public, non-coordinate facts about one adapter-provided candidate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BehaviorMovementCandidate {
    id: RoutineCandidateId,
    reachable: bool,
    path_distance_m: f64,
    target_distance_m: f64,
    line_of_sight: LineOfSight,
    safe_from_telegraphs: bool,
    evasion_score: f64,
    role_position_score: Option<f64>,
}

/// An active area warning this actor has already recognized, with its existing reaction delay.
/// It contains geometry and awareness timing only; skill identity and damage forecasts remain
/// governed by the separate observer-facing telegraph projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BehaviorTelegraph {
    visual: TelegraphVisual,
    first_observed_tick: u64,
    reaction_delay_ticks: u64,
    reaction_ticks_remaining: u64,
    reaction_ready: bool,
    evade_requested: bool,
    escaped: bool,
    endangers_self: bool,
}

impl BehaviorTelegraph {
    pub const fn visual(self) -> TelegraphVisual {
        self.visual
    }
    pub const fn caster(self) -> EntityId {
        self.visual.caster()
    }
    pub const fn first_observed_tick(self) -> u64 {
        self.first_observed_tick
    }
    pub const fn reaction_delay_ticks(self) -> u64 {
        self.reaction_delay_ticks
    }
    pub const fn reaction_ticks_remaining(self) -> u64 {
        self.reaction_ticks_remaining
    }
    pub const fn reaction_ready(self) -> bool {
        self.reaction_ready
    }
    pub const fn evade_requested(self) -> bool {
        self.evade_requested
    }
    pub const fn escaped(self) -> bool {
        self.escaped
    }
    pub const fn endangers_self(self) -> bool {
        self.endangers_self
    }
}

impl BehaviorMovementCandidate {
    pub const fn id(self) -> RoutineCandidateId {
        self.id
    }
    pub const fn reachable(self) -> bool {
        self.reachable
    }
    pub const fn path_distance_m(self) -> f64 {
        self.path_distance_m
    }
    pub const fn target_distance_m(self) -> f64 {
        self.target_distance_m
    }
    pub const fn line_of_sight(self) -> LineOfSight {
        self.line_of_sight
    }
    pub const fn safe_from_telegraphs(self) -> bool {
        self.safe_from_telegraphs
    }
    pub const fn evasion_score(self) -> f64 {
        self.evasion_score
    }
    pub const fn role_position_score(self) -> Option<f64> {
        self.role_position_score
    }
}

/// Perception projection restricted to the current session and the actor itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoutinePerceptionView {
    observer: EntityId,
    settings: PerceptionSettings,
    entities: Vec<PerceivedEntity>,
    self_statuses: Vec<StatusObservation>,
}

impl RoutinePerceptionView {
    fn from_session(
        perception: &PerceptionView,
        actor: EntityId,
        session_targets: &[EntityId],
    ) -> Self {
        let mut authorized = session_targets.to_vec();
        authorized.push(actor);
        authorized.sort_unstable();
        authorized.dedup();
        Self {
            observer: actor,
            settings: perception.settings(),
            entities: authorized
                .into_iter()
                .filter_map(|target| perception.entity(target).cloned())
                .collect(),
            self_statuses: perception.self_statuses().to_vec(),
        }
    }

    fn from_player(perception: &PerceptionView, authorized_targets: &[EntityId]) -> Self {
        let mut authorized = authorized_targets.to_vec();
        authorized.push(perception.observer());
        authorized.sort_unstable();
        authorized.dedup();
        Self {
            observer: perception.observer(),
            settings: perception.settings(),
            entities: authorized
                .into_iter()
                .filter_map(|target| perception.entity(target).cloned())
                .collect(),
            self_statuses: perception.self_statuses().to_vec(),
        }
    }

    pub const fn observer(&self) -> EntityId {
        self.observer
    }
    pub const fn settings(&self) -> PerceptionSettings {
        self.settings
    }
    pub const fn sense_level(&self) -> SenseLevel {
        self.settings.sense_level()
    }
    pub fn entities(&self) -> &[PerceivedEntity] {
        &self.entities
    }
    pub fn entity(&self, id: EntityId) -> Option<&PerceivedEntity> {
        self.entities.iter().find(|entity| entity.id() == id)
    }
    pub fn self_statuses(&self) -> &[StatusObservation] {
        &self.self_statuses
    }
}

/// Player-only read projection for an explicitly enabled behavior slot. It contains learned
/// skills and permitted party/session targets; it never includes an NPC role or arbitrary actor
/// control capability.
pub struct PlayerBehaviorContext<'a> {
    actor: EntityId,
    tick: u64,
    perception: RoutinePerceptionView,
    combat_status: &'a CombatStatus,
    skills: Vec<BehaviorSkill>,
    ground_positions: Vec<GroundPositionQuery>,
    warp_destinations: Vec<BehaviorWarpDestination>,
    selected_target: Option<EntityId>,
    selected_target_distance_m: Option<f64>,
    selected_target_line_of_sight: LineOfSight,
    party_targets: Vec<EntityId>,
    hostile_session_targets: Vec<EntityId>,
}

/// Actor-owned savepoint or memo destination available to a player behavior slot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BehaviorWarpDestination {
    choice: WarpPortalDestination,
    map_id: String,
    position: WorldPosition,
}

impl BehaviorWarpDestination {
    pub(crate) fn new(
        choice: WarpPortalDestination,
        map_id: String,
        position: WorldPosition,
    ) -> Self {
        Self {
            choice,
            map_id,
            position,
        }
    }

    pub const fn choice(&self) -> WarpPortalDestination {
        self.choice
    }

    pub fn map_id(&self) -> &str {
        &self.map_id
    }

    pub const fn position(&self) -> WorldPosition {
        self.position
    }
}

impl<'a> PlayerBehaviorContext<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        actor: EntityId,
        tick: u64,
        perception: &PerceptionView,
        combat_status: &'a CombatStatus,
        skills: Vec<BehaviorSkill>,
        ground_positions: Vec<GroundPositionQuery>,
        warp_destinations: Vec<BehaviorWarpDestination>,
        selected_target: Option<EntityId>,
        selected_target_distance_m: Option<f64>,
        selected_target_line_of_sight: LineOfSight,
        party_targets: Vec<EntityId>,
        hostile_session_targets: Vec<EntityId>,
    ) -> Self {
        let mut authorized = party_targets.clone();
        authorized.extend(hostile_session_targets.iter().copied());
        authorized.extend(selected_target);
        Self {
            actor,
            tick,
            perception: RoutinePerceptionView::from_player(perception, &authorized),
            combat_status,
            skills,
            ground_positions,
            warp_destinations,
            selected_target,
            selected_target_distance_m: selected_target_distance_m
                .filter(|distance| distance.is_finite() && *distance >= 0.0),
            selected_target_line_of_sight,
            party_targets,
            hostile_session_targets,
        }
    }

    pub const fn actor(&self) -> EntityId {
        self.actor
    }
    pub const fn tick(&self) -> u64 {
        self.tick
    }
    pub fn perception(&self) -> &RoutinePerceptionView {
        &self.perception
    }
    pub fn combat_status(&self) -> &CombatStatus {
        self.combat_status
    }
    pub fn skills(&self) -> &[BehaviorSkill] {
        &self.skills
    }
    pub fn ground_positions(&self) -> &[GroundPositionQuery] {
        &self.ground_positions
    }
    pub fn warp_destinations(&self) -> &[BehaviorWarpDestination] {
        &self.warp_destinations
    }
    pub const fn selected_target(&self) -> Option<EntityId> {
        self.selected_target
    }
    pub const fn selected_target_distance_m(&self) -> Option<f64> {
        self.selected_target_distance_m
    }
    pub const fn selected_target_line_of_sight(&self) -> LineOfSight {
        self.selected_target_line_of_sight
    }
    pub fn party_targets(&self) -> &[EntityId] {
        &self.party_targets
    }
    pub fn hostile_session_targets(&self) -> &[EntityId] {
        &self.hostile_session_targets
    }
}

/// Core-checked result of one player slot call. Movement follows a currently eligible entity;
/// Lua cannot supply coordinates or speed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerBehaviorResult {
    request: Option<CombatRequest>,
    movement: Option<BehaviorMovementRequest>,
    reason: String,
}

impl PlayerBehaviorResult {
    pub fn request(&self) -> Option<&CombatRequest> {
        self.request.as_ref()
    }
    pub const fn movement(&self) -> Option<BehaviorMovementRequest> {
        self.movement
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

/// Observer-scoped view used for one behavior decision.
pub struct BehaviorContext<'a> {
    actor: EntityId,
    tick: u64,
    role: NpcRole,
    perception: RoutinePerceptionView,
    combat_status: &'a CombatStatus,
    personality: &'a NpcPersonalityProfile,
    party_order: PartyOrder,
    session_targets: Vec<EntityId>,
    skills: Vec<BehaviorSkill>,
    monster_definition_id: Option<String>,
    threat_target: Option<EntityId>,
    spatial_targets: Vec<BehaviorSpatialTarget>,
    monster_loadout: Option<BehaviorMonsterLoadout>,
    telegraphs: Vec<BehaviorTelegraph>,
    movement_candidates: BTreeMap<EntityId, Option<Vec<BehaviorMovementCandidate>>>,
    character_identity: Option<BehaviorCharacterIdentity>,
    tank_target: Option<EntityId>,
    enemy_focus_actor: bool,
    opening_taunt_pending: bool,
    taunt_required: bool,
    defense_status_active: bool,
    role_positioning: Option<BehaviorRolePositioning>,
    role_skills: Option<BehaviorRoleSkills>,
    follow_target: Option<EntityId>,
    builtin_input: Option<&'a NpcDecisionInput<'a>>,
}

impl<'a> BehaviorContext<'a> {
    pub(crate) fn from_npc_input(
        tick: u64,
        input: &'a NpcDecisionInput<'a>,
        session_targets: &[EntityId],
        telegraph_awareness: &BTreeMap<TelegraphId, TelegraphAwareness>,
        character_identity: Option<BehaviorCharacterIdentity>,
    ) -> Self {
        let mut skill_ids = BTreeSet::new();
        if let Some(loadout) = input.monster_loadout {
            skill_ids.insert(loadout.attack_skill_id().to_owned());
            if let Some(secondary) = loadout.secondary_skill() {
                skill_ids.insert(secondary.skill_id().to_owned());
            }
        } else if let Some(role) = input.content.npc_role(input.role) {
            skill_ids.extend(
                std::iter::once(role.attack_skill())
                    .chain(role.taunt_skill())
                    .chain(role.defense_skill())
                    .chain(role.mana_restore_skill())
                    .chain(role.area_skill())
                    .chain(role.fade_skill())
                    .map(str::to_owned),
            );
        }
        let skills = skill_ids
            .into_iter()
            .filter_map(|id| {
                let skill = input.content.skill(&id)?;
                let cooldown_remaining_ticks = input.combat_status.cooldown_remaining_ticks(&id);
                Some(BehaviorSkill::from_content(
                    skill,
                    id,
                    input.combat_status,
                    cooldown_remaining_ticks,
                ))
            })
            .collect();
        let actor_position = input.positions.get(&input.actor).copied();
        let mut spatial_target_ids = session_targets.iter().copied().collect::<BTreeSet<_>>();
        spatial_target_ids.insert(input.actor);
        let spatial_targets = actor_position.map_or_else(Vec::new, |origin| {
            spatial_target_ids
                .into_iter()
                .filter_map(|target| {
                    let entity = input.perception.entity(target)?;
                    if target != input.actor && !entity.is_alive() {
                        return None;
                    }
                    let position = *input.positions.get(&target)?;
                    Some(BehaviorSpatialTarget {
                        id: target,
                        position,
                        distance_m: origin.distance_to(position),
                        line_of_sight: if target == input.actor {
                            LineOfSight::Clear
                        } else {
                            input
                                .line_of_sight
                                .get(input.actor, target)
                                .unwrap_or(LineOfSight::NotQueried)
                        },
                        facing: input.facings.get(&target).copied(),
                    })
                })
                .collect()
        });
        let mut movement_candidates = BTreeMap::new();
        let actor_faction = input
            .perception
            .entity(input.actor)
            .map(PerceivedEntity::faction);
        for &target in session_targets {
            if !input
                .perception
                .entity(target)
                .is_some_and(PerceivedEntity::is_alive)
            {
                continue;
            }
            let candidates = input.spatial.contains(input.actor, target).then(|| {
                input
                    .spatial
                    .candidates(input.actor, target)
                    .iter()
                    .enumerate()
                    .map(|(index, candidate)| {
                        let target_position = input.positions.get(&target).copied();
                        let role_position_score = target_position.and_then(|target_position| {
                            input.facings.get(&target).and_then(|facing| {
                                behavior_facing_dot(target_position, candidate.position(), *facing)
                            })
                        });
                        BehaviorMovementCandidate {
                            id: RoutineCandidateId::behavior_spatial(
                                input.actor,
                                tick,
                                target,
                                index,
                            ),
                            reachable: candidate.reachable(),
                            path_distance_m: candidate.path_distance_m(),
                            target_distance_m: target_position.map_or(f64::INFINITY, |position| {
                                candidate.position().distance_to(position)
                            }),
                            line_of_sight: candidate.line_of_sight(),
                            safe_from_telegraphs: actor_faction.is_some_and(|faction| {
                                !candidate_is_in_telegraph_safety_margin(
                                    input,
                                    faction,
                                    candidate.position(),
                                )
                            }),
                            evasion_score: actor_faction.map_or(f64::INFINITY, |faction| {
                                evasion_candidate_score(input, faction, *candidate)
                            }),
                            role_position_score,
                        }
                    })
                    .collect()
            });
            movement_candidates.insert(target, candidates);
        }
        let perception =
            RoutinePerceptionView::from_session(input.perception, input.actor, session_targets);
        let telegraphs = input
            .telegraphs
            .iter()
            .filter_map(|visual| {
                if !session_targets.contains(&visual.caster())
                    || input.perception.entity(visual.caster()).is_none()
                {
                    return None;
                }
                let awareness = telegraph_awareness.get(&visual.id())?;
                Some(BehaviorTelegraph {
                    visual: *visual,
                    first_observed_tick: awareness.first_observed_tick,
                    reaction_delay_ticks: awareness.reaction_delay_ticks,
                    reaction_ticks_remaining: awareness
                        .first_observed_tick
                        .saturating_add(awareness.reaction_delay_ticks)
                        .saturating_sub(tick),
                    reaction_ready: input.ready_telegraphs.contains(&visual.id()),
                    evade_requested: awareness.evade_requested,
                    escaped: awareness.escaped,
                    endangers_self: actor_faction.is_some_and(|faction| {
                        telegraph_can_hit_actor(input, faction, *visual)
                            && input
                                .positions
                                .get(&input.actor)
                                .is_some_and(|position| point_inside_telegraph(*position, *visual))
                    }),
                })
            })
            .collect();
        Self {
            actor: input.actor,
            tick,
            role: input.role,
            perception,
            combat_status: input.combat_status,
            personality: input.personality,
            party_order: input.party_order,
            session_targets: session_targets.to_vec(),
            skills,
            monster_definition_id: input.monster_definition_id.map(str::to_owned),
            threat_target: input
                .monster_definition_id
                .and(input.enemy_threat_target)
                .filter(|target| {
                    session_targets.contains(target)
                        && input
                            .perception
                            .entity(*target)
                            .is_some_and(PerceivedEntity::is_alive)
                }),
            spatial_targets,
            monster_loadout: input
                .monster_loadout
                .map(BehaviorMonsterLoadout::from_content),
            telegraphs,
            movement_candidates,
            character_identity,
            tank_target: input.tank_target.filter(|target| {
                session_targets.contains(target)
                    && input.perception.entity(*target).is_some_and(|entity| {
                        entity.is_alive()
                            && actor_faction
                                .is_some_and(|faction| faction.is_hostile_to(entity.faction()))
                    })
                    && input.positions.contains_key(target)
            }),
            enemy_focus_actor: input.enemy_threat_target == Some(input.actor),
            opening_taunt_pending: input.opening_taunt_pending,
            taunt_required: input.taunt_required,
            defense_status_active: input.defense_status_active,
            role_positioning: input.content.npc_role(input.role).map(|role| {
                BehaviorRolePositioning {
                    minimum_range_m: role.minimum_range_m(),
                    preferred_range_m: role.preferred_range_m(),
                    maximum_range_m: role.maximum_range_m(),
                }
            }),
            role_skills: input
                .content
                .npc_role(input.role)
                .map(|role| BehaviorRoleSkills {
                    attack_skill_id: role.attack_skill().to_owned(),
                    taunt_skill_id: role.taunt_skill().map(str::to_owned),
                    defense_skill_id: role.defense_skill().map(str::to_owned),
                    mana_restore_skill_id: role.mana_restore_skill().map(str::to_owned),
                    fade_skill_id: role.fade_skill().map(str::to_owned),
                    area_skill_id: role.area_skill().map(str::to_owned),
                    defense_status_id: role.defense_status().map(str::to_owned),
                }),
            follow_target: input.follow_target.filter(|target| {
                session_targets.contains(target)
                    && input
                        .perception
                        .entity(*target)
                        .is_some_and(PerceivedEntity::is_alive)
                    && input.positions.contains_key(target)
            }),
            builtin_input: Some(input),
        }
    }

    pub const fn actor(&self) -> EntityId {
        self.actor
    }
    pub const fn tick(&self) -> u64 {
        self.tick
    }
    pub const fn role(&self) -> NpcRole {
        self.role
    }
    pub fn perception(&self) -> &RoutinePerceptionView {
        &self.perception
    }
    pub fn self_entity(&self) -> Option<&PerceivedEntity> {
        self.perception.entity(self.actor)
    }
    pub fn combat_status(&self) -> &CombatStatus {
        self.combat_status
    }
    pub fn personality(&self) -> &NpcPersonalityProfile {
        self.personality
    }
    pub const fn party_order(&self) -> PartyOrder {
        self.party_order
    }
    pub fn session_targets(&self) -> &[EntityId] {
        &self.session_targets
    }
    pub fn skills(&self) -> &[BehaviorSkill] {
        &self.skills
    }
    pub fn monster_definition_id(&self) -> Option<&str> {
        self.monster_definition_id.as_deref()
    }
    pub fn character_identity(&self) -> Option<&BehaviorCharacterIdentity> {
        self.character_identity.as_ref()
    }
    pub const fn tank_target(&self) -> Option<EntityId> {
        self.tank_target
    }
    pub const fn enemy_focus_actor(&self) -> bool {
        self.enemy_focus_actor
    }
    pub const fn opening_taunt_pending(&self) -> bool {
        self.opening_taunt_pending
    }
    pub const fn taunt_required(&self) -> bool {
        self.taunt_required
    }
    pub const fn defense_status_active(&self) -> bool {
        self.defense_status_active
    }
    pub const fn role_positioning(&self) -> Option<BehaviorRolePositioning> {
        self.role_positioning
    }
    pub fn role_skills(&self) -> Option<&BehaviorRoleSkills> {
        self.role_skills.as_ref()
    }
    pub const fn follow_target(&self) -> Option<EntityId> {
        self.follow_target
    }
    pub const fn threat_target(&self) -> Option<EntityId> {
        self.threat_target
    }
    pub fn spatial_targets(&self) -> &[BehaviorSpatialTarget] {
        &self.spatial_targets
    }
    pub fn monster_loadout(&self) -> Option<&BehaviorMonsterLoadout> {
        self.monster_loadout.as_ref()
    }
    pub fn telegraphs(&self) -> &[BehaviorTelegraph] {
        &self.telegraphs
    }

    /// `None` means the adapter did not query this actor-target pair; `Some(&[])` means it did
    /// query it and returned no candidates.
    pub fn movement_candidates(&self, target: EntityId) -> Option<&[BehaviorMovementCandidate]> {
        self.movement_candidates
            .get(&target)
            .and_then(Option::as_deref)
    }

    pub(crate) fn session_contains(&self, target: EntityId) -> bool {
        self.session_targets.contains(&target) || target == self.actor
    }

    pub(crate) fn builtin_input(&self) -> Option<&NpcDecisionInput<'a>> {
        self.builtin_input
    }
}

fn behavior_facing_dot(
    target_position: WorldPosition,
    actor_position: WorldPosition,
    facing: WorldPosition,
) -> Option<f64> {
    let dx = f64::from(actor_position.x() - target_position.x());
    let dz = f64::from(actor_position.z() - target_position.z());
    let facing_x = f64::from(facing.x());
    let facing_z = f64::from(facing.z());
    let position_length = dx.hypot(dz);
    let facing_length = facing_x.hypot(facing_z);
    (position_length > 0.0001 && facing_length > 0.0001).then(|| {
        ((dx * facing_x + dz * facing_z) / (position_length * facing_length)).clamp(-1.0, 1.0)
    })
}

/// Host-bound ordinary combat request; actor identity is always supplied by the core.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BehaviorCombatRequest {
    NormalAttack {
        target: EntityId,
    },
    StopNormalAttack,
    UseSkill {
        skill_id: String,
        target: EntityId,
    },
    UseSkillAtRank {
        skill_id: String,
        target: EntityId,
        rank: u8,
    },
    UseSkillAtGround {
        skill_id: String,
        position: WorldPosition,
        rank: Option<u8>,
    },
    WarpPortal {
        skill_rank: u8,
        destination: WarpPortalDestination,
        position: WorldPosition,
    },
    RegisterWarpMemo,
    CancelCast,
    UseItem {
        item_id: String,
    },
}

fn behavior_skill_request(request: &BehaviorCombatRequest) -> Option<(&str, EntityId, Option<u8>)> {
    match request {
        BehaviorCombatRequest::UseSkill { skill_id, target } => Some((skill_id, *target, None)),
        BehaviorCombatRequest::UseSkillAtRank {
            skill_id,
            target,
            rank,
        } => Some((skill_id, *target, Some(*rank))),
        BehaviorCombatRequest::NormalAttack { .. }
        | BehaviorCombatRequest::StopNormalAttack
        | BehaviorCombatRequest::CancelCast
        | BehaviorCombatRequest::UseItem { .. }
        | BehaviorCombatRequest::WarpPortal { .. }
        | BehaviorCombatRequest::RegisterWarpMemo => None,
        BehaviorCombatRequest::UseSkillAtGround { .. } => None,
    }
}

fn behavior_ground_skill_request(
    request: &BehaviorCombatRequest,
) -> Option<(&str, WorldPosition, Option<u8>)> {
    match request {
        BehaviorCombatRequest::UseSkillAtGround {
            skill_id,
            position,
            rank,
        } => Some((skill_id, *position, *rank)),
        _ => None,
    }
}

/// Movement modes accepted by an external behavior provider.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoutineMovementKind {
    Approach,
    Reposition,
    Evade,
}

/// Movement request uses a permitted target or opaque measured candidate, never coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BehaviorMovementRequest {
    Stop,
    Follow {
        target: EntityId,
    },
    SelectCandidate {
        candidate: RoutineCandidateId,
        kind: RoutineMovementKind,
    },
}

/// At most one combat request and one movement request for the host-bound actor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BehaviorDecision {
    target: Option<EntityId>,
    combat: Option<BehaviorCombatRequest>,
    movement: Option<BehaviorMovementRequest>,
    reason: String,
    builtin_action: Option<NpcAction>,
}

impl Default for BehaviorDecision {
    fn default() -> Self {
        Self {
            target: None,
            combat: None,
            movement: None,
            reason: "新規要求なし".to_owned(),
            builtin_action: None,
        }
    }
}

impl BehaviorDecision {
    pub fn with_target(mut self, target: EntityId) -> Self {
        self.target = Some(target);
        self
    }
    pub fn with_combat(mut self, combat: BehaviorCombatRequest) -> Self {
        self.combat = Some(combat);
        self
    }
    pub fn with_movement(mut self, movement: BehaviorMovementRequest) -> Self {
        self.movement = Some(movement);
        self
    }
    pub fn with_reason(mut self, reason: impl Into<String>) -> Self {
        self.reason = bounded_reason(reason.into());
        self
    }
    pub fn target(&self) -> Option<EntityId> {
        self.target
    }
    pub fn combat(&self) -> Option<&BehaviorCombatRequest> {
        self.combat.as_ref()
    }
    pub const fn movement(&self) -> Option<BehaviorMovementRequest> {
        self.movement
    }
    pub fn reason(&self) -> &str {
        &self.reason
    }
    pub(crate) fn builtin_action(&self) -> Option<&NpcAction> {
        self.builtin_action.as_ref()
    }
    pub(crate) fn from_builtin(action: NpcAction) -> Self {
        Self {
            target: action.target(),
            reason: action.reason().to_owned(),
            builtin_action: Some(action),
            ..Self::default()
        }
    }
}

/// Which independent growth pass is being evaluated.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GrowthDomain {
    Stats,
    Skills,
}

impl GrowthDomain {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stats => "stats",
            Self::Skills => "skills",
        }
    }
}

pub(crate) struct GrowthContextInput<'a> {
    pub actor: EntityId,
    pub tick: u64,
    pub domain: GrowthDomain,
    pub record: &'a CharacterProgression,
    pub content: &'a crate::ContentPack,
    pub character_identity: Option<BehaviorCharacterIdentity>,
    pub tree: Option<&'a crate::SkillTreeDefinition>,
    pub can_apply_now: bool,
    pub knocked_out: bool,
    pub skill_tree_available: bool,
    pub rules: Option<&'a crate::ProgressionRules>,
}

/// Growth context is a read-only snapshot for one explicitly selected growth pass.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GrowthContext {
    actor: EntityId,
    tick: u64,
    domain: GrowthDomain,
    knocked_out: bool,
    class_id: String,
    role: ProgressionRole,
    job: crate::CharacterJob,
    character_identity: Option<BehaviorCharacterIdentity>,
    base_level: u8,
    job_level: u8,
    unspent_stat_points: u32,
    unspent_skill_points: u32,
    skill_point_history: BTreeMap<crate::CharacterJob, crate::SkillPointHistory>,
    base_stats: BaseStats,
    maximum_base_stat: Option<u16>,
    stat_allocations: BTreeMap<BaseStat, crate::StatAllocationQuote>,
    learned_nodes: BTreeSet<String>,
    learned_skills: BTreeSet<String>,
    learned_skill_ranks: BTreeMap<String, u8>,
    selected_skill_ranks: BTreeMap<String, u8>,
    nodes: Vec<GrowthNode>,
    can_apply_now: bool,
    skill_tree_available: bool,
}

impl GrowthContext {
    pub(crate) fn from_progression(input: GrowthContextInput<'_>) -> Self {
        let GrowthContextInput {
            actor,
            tick,
            domain,
            record,
            content,
            character_identity,
            tree,
            can_apply_now,
            knocked_out,
            skill_tree_available,
            rules,
        } = input;
        let learned_nodes = record.learned_nodes().clone();
        let learned_skills = record.learned_skills().clone();
        let learned_skill_ranks = record.learned_skill_ranks().clone();
        let selected_skill_ranks = record.selected_skill_ranks().clone();
        let nodes = tree
            .into_iter()
            .flat_map(crate::SkillTreeDefinition::nodes)
            .filter(|_| domain == GrowthDomain::Skills)
            .map(|node| {
                let learned = learned_nodes.contains(node.id());
                let prerequisites_met = node
                    .prerequisites()
                    .iter()
                    .all(|prerequisite| learned_nodes.contains(prerequisite))
                    && node.skill_prerequisites().iter().all(|prerequisite| {
                        record.learned_skill_rank(prerequisite.skill_id()) >= prerequisite.rank()
                    });
                let (skill_rank, max_rank) = match node.grant() {
                    SkillTreeGrant::Skill { skill_id, rank } => (
                        Some(*rank),
                        content.skill(skill_id).map(|skill| skill.max_rank()),
                    ),
                    SkillTreeGrant::Perception { .. } => (None, None),
                };
                let blocking_reason = if learned {
                    Some(GrowthNodeBlockReason::AlreadyLearned)
                } else if !can_apply_now {
                    Some(GrowthNodeBlockReason::CombatActive)
                } else if record.role() != ProgressionRole::Player {
                    Some(GrowthNodeBlockReason::NotPlayerCharacter)
                } else if node.required_job_level() > record.job_level_for(node.job_id()) {
                    Some(GrowthNodeBlockReason::JobLevelTooLow)
                } else if let (SkillTreeGrant::Skill { skill_id, rank }, Some(max_rank)) =
                    (node.grant(), max_rank)
                    && (*rank > max_rank
                        || record.learned_skill_rank(skill_id).checked_add(1) != Some(*rank))
                {
                    Some(GrowthNodeBlockReason::SkillRankOutOfOrder)
                } else if !prerequisites_met {
                    Some(GrowthNodeBlockReason::PrerequisiteNotLearned)
                } else if u32::from(node.point_cost()) > record.unspent_skill_points() {
                    Some(GrowthNodeBlockReason::InsufficientSkillPoints)
                } else {
                    None
                };
                GrowthNode {
                    id: node.id().to_owned(),
                    branch_id: node.branch_id().to_owned(),
                    job_id: node.job_id(),
                    domain: node.domain(),
                    display_name: node.display_name().to_owned(),
                    description: node.description().to_owned(),
                    grant: node.grant().clone(),
                    skill_rank,
                    max_rank,
                    skill_prerequisites: node.skill_prerequisites().to_vec(),
                    point_cost: node.point_cost(),
                    required_job_level: node.required_job_level(),
                    prerequisites: node.prerequisites().to_vec(),
                    learned,
                    eligible: blocking_reason.is_none(),
                    blocking_reason,
                }
            })
            .collect();
        Self {
            actor,
            tick,
            domain,
            knocked_out,
            class_id: record.class_id().to_owned(),
            role: record.role(),
            job: record.job(),
            character_identity,
            base_level: record.base_level(),
            job_level: record.job_level(),
            unspent_stat_points: record.unspent_stat_points(),
            unspent_skill_points: record.unspent_skill_points(),
            skill_point_history: record.skill_point_history().clone(),
            base_stats: record.base_stats(),
            maximum_base_stat: rules.map(crate::ProgressionRules::maximum_base_stat),
            stat_allocations: rules
                .filter(|_| domain == GrowthDomain::Stats)
                .into_iter()
                .flat_map(|rules| {
                    BaseStat::ALL.map(|stat| (stat, record.stat_allocation_quote(rules, stat)))
                })
                .collect(),
            learned_nodes,
            learned_skills,
            learned_skill_ranks,
            selected_skill_ranks,
            nodes,
            can_apply_now,
            skill_tree_available,
        }
    }

    pub const fn actor(&self) -> EntityId {
        self.actor
    }
    pub const fn tick(&self) -> u64 {
        self.tick
    }
    pub const fn domain(&self) -> GrowthDomain {
        self.domain
    }
    pub const fn is_knocked_out(&self) -> bool {
        self.knocked_out
    }
    pub fn class_id(&self) -> &str {
        &self.class_id
    }
    pub const fn role(&self) -> ProgressionRole {
        self.role
    }
    pub const fn job(&self) -> crate::CharacterJob {
        self.job
    }
    pub fn character_identity(&self) -> Option<&BehaviorCharacterIdentity> {
        self.character_identity.as_ref()
    }
    pub const fn base_level(&self) -> u8 {
        self.base_level
    }
    pub const fn job_level(&self) -> u8 {
        self.job_level
    }
    pub const fn unspent_stat_points(&self) -> u32 {
        self.unspent_stat_points
    }
    pub const fn unspent_skill_points(&self) -> u32 {
        self.unspent_skill_points
    }
    pub fn skill_point_history(&self) -> &BTreeMap<crate::CharacterJob, crate::SkillPointHistory> {
        &self.skill_point_history
    }
    pub const fn base_stats(&self) -> BaseStats {
        self.base_stats
    }
    pub const fn maximum_base_stat(&self) -> Option<u16> {
        self.maximum_base_stat
    }
    pub fn stat_allocations(&self) -> &BTreeMap<BaseStat, crate::StatAllocationQuote> {
        &self.stat_allocations
    }
    pub fn learned_nodes(&self) -> &BTreeSet<String> {
        &self.learned_nodes
    }
    pub fn learned_skills(&self) -> &BTreeSet<String> {
        &self.learned_skills
    }
    pub fn learned_skill_ranks(&self) -> &BTreeMap<String, u8> {
        &self.learned_skill_ranks
    }
    pub fn selected_skill_ranks(&self) -> &BTreeMap<String, u8> {
        &self.selected_skill_ranks
    }
    pub fn nodes(&self) -> &[GrowthNode] {
        &self.nodes
    }
    pub const fn can_apply_now(&self) -> bool {
        self.can_apply_now
    }
    pub const fn skill_tree_available(&self) -> bool {
        self.skill_tree_available
    }
    pub const fn unconnected_combat_stats(&self) -> [BaseStat; 3] {
        [BaseStat::Agility, BaseStat::Dexterity, BaseStat::Luck]
    }
}

/// Existing content node data plus a read-only eligibility hint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GrowthNode {
    id: String,
    branch_id: String,
    job_id: crate::CharacterJob,
    domain: crate::SkillTreeNodeDomain,
    display_name: String,
    description: String,
    grant: SkillTreeGrant,
    skill_rank: Option<u8>,
    max_rank: Option<u8>,
    skill_prerequisites: Vec<crate::content::SkillRankPrerequisite>,
    point_cost: u16,
    required_job_level: u8,
    prerequisites: Vec<String>,
    learned: bool,
    eligible: bool,
    blocking_reason: Option<GrowthNodeBlockReason>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GrowthNodeBlockReason {
    AlreadyLearned,
    CombatActive,
    NotPlayerCharacter,
    JobLevelTooLow,
    PrerequisiteNotLearned,
    SkillRankOutOfOrder,
    InsufficientSkillPoints,
}

impl GrowthNode {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn branch_id(&self) -> &str {
        &self.branch_id
    }
    pub const fn job_id(&self) -> crate::CharacterJob {
        self.job_id
    }
    pub const fn domain(&self) -> crate::SkillTreeNodeDomain {
        self.domain
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub fn grant(&self) -> &SkillTreeGrant {
        &self.grant
    }
    pub const fn skill_rank(&self) -> Option<u8> {
        self.skill_rank
    }
    pub const fn max_rank(&self) -> Option<u8> {
        self.max_rank
    }
    pub fn skill_prerequisites(&self) -> &[crate::content::SkillRankPrerequisite] {
        &self.skill_prerequisites
    }
    pub const fn point_cost(&self) -> u16 {
        self.point_cost
    }
    pub const fn required_job_level(&self) -> u8 {
        self.required_job_level
    }
    pub fn prerequisites(&self) -> &[String] {
        &self.prerequisites
    }
    pub const fn learned(&self) -> bool {
        self.learned
    }
    pub const fn eligible(&self) -> bool {
        self.eligible
    }
    pub const fn blocking_reason(&self) -> Option<GrowthNodeBlockReason> {
        self.blocking_reason
    }
}

/// A single legal-contract proposal. The caller still applies it through existing core APIs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum GrowthDecision {
    #[default]
    Wait,
    AllocateStat {
        stat: BaseStat,
        count: u16,
    },
    LearnSkillNode {
        node_id: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GrowthEvaluationError {
    Provider(RoutineProviderError),
    InvalidDecision,
}

impl std::fmt::Display for GrowthEvaluationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Provider(error) => {
                write!(formatter, "growth provider failed: {}", error.message())
            }
            Self::InvalidDecision => formatter.write_str("growth decision is not currently legal"),
        }
    }
}

impl std::error::Error for GrowthEvaluationError {}

pub(crate) fn validate_growth_decision(
    content: &crate::ContentPack,
    record: &CharacterProgression,
    combat_active: bool,
    knocked_out: bool,
    domain: GrowthDomain,
    decision: &GrowthDecision,
) -> bool {
    match decision {
        GrowthDecision::Wait => true,
        GrowthDecision::AllocateStat { stat, count } => {
            if combat_active || knocked_out || domain != GrowthDomain::Stats {
                return false;
            }
            content.progression().is_some_and(|rules| {
                let mut candidate = record.clone();
                candidate.allocate_base_stat(rules, *stat, *count).is_ok()
            })
        }
        GrowthDecision::LearnSkillNode { node_id } => {
            if combat_active
                || knocked_out
                || domain != GrowthDomain::Skills
                || record.role() != ProgressionRole::Player
            {
                return false;
            }
            let Some(tree) = content.skill_tree_for_job(record.class_id(), record.job()) else {
                return false;
            };
            let Some(node) = tree.node(node_id) else {
                return false;
            };
            let mut candidate = record.clone();
            candidate.learn_node(node).is_ok()
        }
    }
}

/// The non-combat or combat boundary at which a party policy is consulted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartyDecisionPhase {
    Victory,
    Search,
    RecoveryCheck,
    Recovery,
    Combat,
}

impl PartyDecisionPhase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Victory => "victory",
            Self::Search => "search",
            Self::RecoveryCheck => "recovery_check",
            Self::Recovery => "recovery",
            Self::Combat => "combat",
        }
    }
}

/// Party policy can choose only among core-created legal target candidates and may inspect only
/// the tank's own exact resources plus its already-projected party HP observations.
pub struct PartyContext {
    actor: EntityId,
    tick: u64,
    policy: PartyPolicySnapshot,
    candidates: Vec<PartyTargetCandidate>,
}

pub(crate) struct PartyPolicySnapshot {
    state: AutonomousHuntingState,
    order: PartyOrder,
    mode: PartyHuntingMode,
    phase: PartyDecisionPhase,
    recovery: PartyRecoveryContext,
}

impl PartyPolicySnapshot {
    pub(crate) const fn new(
        state: AutonomousHuntingState,
        order: PartyOrder,
        mode: PartyHuntingMode,
        phase: PartyDecisionPhase,
        recovery: PartyRecoveryContext,
    ) -> Self {
        Self {
            state,
            order,
            mode,
            phase,
            recovery,
        }
    }
}

impl PartyContext {
    pub(crate) fn new(
        actor: EntityId,
        tick: u64,
        policy: PartyPolicySnapshot,
        candidates: Vec<PartyTargetCandidate>,
    ) -> Self {
        Self {
            actor,
            tick,
            policy,
            candidates,
        }
    }
    pub const fn actor(&self) -> EntityId {
        self.actor
    }
    pub const fn tick(&self) -> u64 {
        self.tick
    }
    pub const fn state(&self) -> AutonomousHuntingState {
        self.policy.state
    }
    pub const fn order(&self) -> PartyOrder {
        self.policy.order
    }
    pub const fn mode(&self) -> PartyHuntingMode {
        self.policy.mode
    }
    pub const fn phase(&self) -> PartyDecisionPhase {
        self.policy.phase
    }
    pub const fn recovery(&self) -> &PartyRecoveryContext {
        &self.policy.recovery
    }
    pub fn candidates(&self) -> &[PartyTargetCandidate] {
        &self.candidates
    }
}

/// One legal target and the core-computed, non-sensitive danger/distance hints used by policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartyTargetCandidate {
    id: RoutineCandidateId,
    distance_m: f64,
    nearby_danger_count: usize,
}

impl PartyTargetCandidate {
    pub(crate) const fn new(
        actor: EntityId,
        tick: u64,
        target: EntityId,
        index: usize,
        distance_m: f64,
        nearby_danger_count: usize,
    ) -> Self {
        Self {
            id: RoutineCandidateId::party_target(actor, tick, target, index),
            distance_m,
            nearby_danger_count,
        }
    }
    pub const fn id(self) -> RoutineCandidateId {
        self.id
    }
    pub const fn target(self) -> EntityId {
        self.id.target()
    }
    pub const fn distance_m(self) -> f64 {
        self.distance_m
    }
    pub const fn nearby_danger_count(self) -> usize {
        self.nearby_danger_count
    }
}

/// Exact values for the observing tank only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PartyTankVitals {
    hp_current: u32,
    hp_maximum: u32,
    mp_current: u32,
    mp_maximum: u32,
}

impl PartyTankVitals {
    pub(crate) const fn new(
        hp_current: u32,
        hp_maximum: u32,
        mp_current: u32,
        mp_maximum: u32,
    ) -> Self {
        Self {
            hp_current,
            hp_maximum,
            mp_current,
            mp_maximum,
        }
    }
    pub const fn hp_current(self) -> u32 {
        self.hp_current
    }
    pub const fn hp_maximum(self) -> u32 {
        self.hp_maximum
    }
    pub const fn mp_current(self) -> u32 {
        self.mp_current
    }
    pub const fn mp_maximum(self) -> u32 {
        self.mp_maximum
    }
}

/// A party member's HP as already allowed by the tank observer's perception view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PartyMemberHealth {
    actor: EntityId,
    health: Option<HealthObservation>,
}

impl PartyMemberHealth {
    pub(crate) const fn new(actor: EntityId, health: Option<HealthObservation>) -> Self {
        Self { actor, health }
    }
    pub const fn actor(self) -> EntityId {
        self.actor
    }
    pub const fn health(self) -> Option<HealthObservation> {
        self.health
    }
}

/// Inputs for the existing entry/exit recovery thresholds; values outside the observer's current
/// HP projection are omitted instead of reconstructed from world state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PartyRecoveryContext {
    tank: PartyTankVitals,
    members: Vec<PartyMemberHealth>,
    caution: u8,
    resource_management: u8,
}

impl PartyRecoveryContext {
    pub(crate) const fn new(
        tank: PartyTankVitals,
        members: Vec<PartyMemberHealth>,
        caution: u8,
        resource_management: u8,
    ) -> Self {
        Self {
            tank,
            members,
            caution,
            resource_management,
        }
    }
    pub const fn tank(&self) -> PartyTankVitals {
        self.tank
    }
    pub fn members(&self) -> &[PartyMemberHealth] {
        &self.members
    }
    pub const fn caution(&self) -> u8 {
        self.caution
    }
    pub const fn resource_management(&self) -> u8 {
        self.resource_management
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PartyDecision {
    StartEncounter {
        candidate: RoutineCandidateId,
    },
    Rest,
    ResumeSearch,
    Retreat,
    Follow,
    #[default]
    Wait,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoutineDomain {
    Behavior,
    Growth,
    Party,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoutineFailureKind {
    ProviderError,
    InvalidDecision,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RoutineFailure {
    actor: Option<EntityId>,
    tick: u64,
    domain: RoutineDomain,
    kind: RoutineFailureKind,
}

impl RoutineFailure {
    pub(crate) const fn new(
        actor: Option<EntityId>,
        tick: u64,
        domain: RoutineDomain,
        kind: RoutineFailureKind,
    ) -> Self {
        Self {
            actor,
            tick,
            domain,
            kind,
        }
    }
    pub const fn actor(self) -> Option<EntityId> {
        self.actor
    }
    pub const fn tick(self) -> u64 {
        self.tick
    }
    pub const fn domain(self) -> RoutineDomain {
        self.domain
    }
    pub const fn kind(self) -> RoutineFailureKind {
        self.kind
    }
}

/// Provider-supplied failure text is bounded and is not a game-world event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoutineProviderError {
    message: String,
}

impl RoutineProviderError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: bounded_reason(message.into()),
        }
    }
    pub fn message(&self) -> &str {
        &self.message
    }
}

/// Provider abstraction. Defaults make intentionally unused domains no-ops.
pub trait RoutineProvider {
    /// Optional validated per-character preferences from the host routine profile.
    /// Core still owns the referenced content profile and applies only these seven axes.
    fn npc_personality_overrides(&self, _actor: EntityId) -> Option<NpcPersonalityOverrides> {
        None
    }

    fn decide_behavior(
        &mut self,
        _context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        Ok(BehaviorDecision::default())
    }

    fn decide_player_behavior(
        &mut self,
        _context: &PlayerBehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        Ok(BehaviorDecision::default())
    }

    fn decide_growth(
        &mut self,
        _context: &GrowthContext,
    ) -> Result<GrowthDecision, RoutineProviderError> {
        Ok(GrowthDecision::Wait)
    }

    fn decide_party(
        &mut self,
        _context: &PartyContext,
    ) -> Result<PartyDecision, RoutineProviderError> {
        Ok(PartyDecision::Wait)
    }
}

pub(crate) fn resolve_player_behavior_decision(
    context: &PlayerBehaviorContext<'_>,
    decision: &BehaviorDecision,
    movement_allowed: bool,
) -> Result<PlayerBehaviorResult, ()> {
    let actor = context.actor();
    let authorized_target = |target: EntityId| context.perception().entity(target).is_some();
    if decision
        .target()
        .is_some_and(|target| !authorized_target(target))
    {
        return Err(());
    }

    let request = if let Some((skill_id, position, rank)) =
        decision.combat().and_then(behavior_ground_skill_request)
    {
        let Some(skill) = context.skills().iter().find(|skill| skill.id() == skill_id) else {
            return Err(());
        };
        if skill.activation() == SkillActivationKind::Passive
            || skill.target() != TargetRule::GroundPosition
            || skill.ground_unit().is_none()
            || !position.is_finite()
            || !context.ground_positions().iter().any(|candidate| {
                candidate.position() == position
                    && candidate.valid_ground()
                    && candidate.line_of_sight() == LineOfSight::Clear
            })
            || rank.is_some_and(|rank| rank == 0 || rank > skill.learned_rank())
        {
            return Err(());
        }
        Some(rank.map_or_else(
            || CombatRequest::use_skill_at_ground(actor, position, skill_id.to_owned()),
            |rank| {
                CombatRequest::use_skill_at_ground_rank(actor, position, skill_id.to_owned(), rank)
            },
        ))
    } else if let Some(BehaviorCombatRequest::WarpPortal {
        skill_rank,
        destination,
        position,
    }) = decision.combat()
    {
        let Some(skill) = context
            .skills()
            .iter()
            .find(|skill| skill.id() == "al_warp")
        else {
            return Err(());
        };
        if skill.activation() == SkillActivationKind::Passive
            || skill.target() != TargetRule::GroundPosition
            || skill.world_transfer() != Some(crate::SkillWorldTransfer::WarpPortal)
            || skill.ground_unit().is_none()
            || *skill_rank == 0
            || *skill_rank > skill.learned_rank()
            || !position.is_finite()
            || !context.ground_positions().iter().any(|candidate| {
                candidate.position() == *position
                    && candidate.valid_ground()
                    && candidate.line_of_sight() == LineOfSight::Clear
            })
            || !context
                .warp_destinations()
                .iter()
                .any(|candidate| candidate.choice() == *destination)
        {
            return Err(());
        }
        Some(CombatRequest::warp_portal(
            actor,
            *destination,
            *skill_rank,
            *position,
        ))
    } else if let Some(BehaviorCombatRequest::RegisterWarpMemo) = decision.combat() {
        if !context.skills().iter().any(|skill| {
            skill.id() == "al_warp"
                && skill.world_transfer() == Some(crate::SkillWorldTransfer::WarpPortal)
                && skill.learned_rank() >= 2
        }) {
            return Err(());
        }
        Some(CombatRequest::register_warp_memo(actor))
    } else if let Some((skill_id, target, rank)) =
        decision.combat().and_then(behavior_skill_request)
    {
        let Some(skill) = context.skills().iter().find(|skill| skill.id() == skill_id) else {
            return Err(());
        };
        if skill.activation() == SkillActivationKind::Passive
            || rank.is_some_and(|rank| rank == 0 || rank > skill.learned_rank())
            || !authorized_target(target)
        {
            return Err(());
        }
        let target_view = context.perception().entity(target).ok_or(())?;
        let actor_view = context.perception().entity(actor).ok_or(())?;
        let valid = match skill.target() {
            TargetRule::SelfOnly => target == actor,
            TargetRule::Friendly => {
                target_view.is_alive()
                    && context.party_targets().contains(&target)
                    && actor_view.faction().is_friendly_to(target_view.faction())
            }
            TargetRule::FriendlyOrUndeadHostile | TargetRule::FriendlyOrDemonOrUndeadHostile => {
                target_view.is_alive()
                    && ((context.party_targets().contains(&target)
                        && actor_view.faction().is_friendly_to(target_view.faction()))
                        || (context.hostile_session_targets().contains(&target)
                            && actor_view.faction().is_hostile_to(target_view.faction())))
            }
            TargetRule::FriendlyKnockedOut => {
                target != actor
                    && !target_view.is_alive()
                    && context.party_targets().contains(&target)
                    && actor_view.faction().is_friendly_to(target_view.faction())
            }
            TargetRule::Hostile => {
                target_view.is_alive()
                    && context.hostile_session_targets().contains(&target)
                    && actor_view.faction().is_hostile_to(target_view.faction())
            }
            TargetRule::GroundPosition => false,
        };
        if !valid {
            return Err(());
        }
        Some(rank.map_or_else(
            || CombatRequest::use_skill(actor, target, skill_id.to_owned()),
            |rank| CombatRequest::use_skill_at_rank(actor, target, skill_id.to_owned(), rank),
        ))
    } else {
        match decision.combat() {
            // Player routines never cancel a cast or spend items. Cast interruption remains a
            // deliberate manual action; item use stays on the existing manual request path.
            Some(
                BehaviorCombatRequest::NormalAttack { .. }
                | BehaviorCombatRequest::StopNormalAttack
                | BehaviorCombatRequest::CancelCast
                | BehaviorCombatRequest::UseItem { .. },
            ) => {
                return Err(());
            }
            Some(
                BehaviorCombatRequest::UseSkill { .. }
                | BehaviorCombatRequest::UseSkillAtRank { .. },
            ) => unreachable!("skill request was handled above"),
            Some(BehaviorCombatRequest::UseSkillAtGround { .. }) => {
                unreachable!("ground skill request was handled above")
            }
            Some(BehaviorCombatRequest::WarpPortal { .. })
            | Some(BehaviorCombatRequest::RegisterWarpMemo) => {
                unreachable!("warp portal request was handled above")
            }
            None => None,
        }
    };

    let movement = if !movement_allowed {
        None
    } else {
        match decision.movement() {
            None => None,
            Some(BehaviorMovementRequest::Stop) => Some(BehaviorMovementRequest::Stop),
            Some(BehaviorMovementRequest::Follow { target }) => {
                if context.selected_target() != Some(target)
                    || !context.hostile_session_targets().contains(&target)
                    || !authorized_target(target)
                    || !context
                        .perception()
                        .entity(target)
                        .is_some_and(|entity| entity.is_alive())
                {
                    return Err(());
                }
                Some(BehaviorMovementRequest::Follow { target })
            }
            Some(BehaviorMovementRequest::SelectCandidate { .. }) => return Err(()),
        }
    };
    if let (
        Some((skill_id, target, _)),
        Some(BehaviorMovementRequest::Follow {
            target: movement_target,
        }),
    ) = (decision.combat().and_then(behavior_skill_request), movement)
        && context
            .skills()
            .iter()
            .find(|skill| skill.id() == skill_id)
            .is_some_and(|skill| skill.target() == TargetRule::Hostile)
        && target != movement_target
    {
        return Err(());
    }
    Ok(PlayerBehaviorResult {
        request,
        movement,
        reason: decision.reason().to_owned(),
    })
}

fn npc_normal_attack_skill<'a>(input: &NpcDecisionInput<'a>) -> Option<&'a str> {
    if let Some(loadout) = input.monster_loadout {
        let primary = loadout.attack_skill_id();
        if is_plain_damage_attack(input.content, primary) {
            return Some(primary);
        }
        let primary_mana_cost = input.content.skill(primary)?.mana_cost();
        let fallback = loadout.secondary_skill()?;
        if matches!(
            fallback.condition(),
            MonsterSecondaryCondition::SelfManaBelowAttackCost
        ) && input.combat_status.current_mp() < primary_mana_cost
            && is_plain_damage_attack(input.content, fallback.skill_id())
        {
            return Some(fallback.skill_id());
        }
        return None;
    }
    input
        .content
        .npc_role(input.role)
        .map(|role| role.attack_skill())
        .filter(|skill_id| is_plain_damage_attack(input.content, skill_id))
}

/// Existing Rust NPC decisions and party target ranking, used by all legacy tick APIs.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuiltinRoutineProvider;

impl RoutineProvider for BuiltinRoutineProvider {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        let input = context
            .builtin_input()
            .ok_or_else(|| RoutineProviderError::new("builtin decision input unavailable"))?;
        let profile = input
            .content
            .npc_role(input.role)
            .ok_or_else(|| RoutineProviderError::new("validated NPC role disappeared"))?;
        Ok(BehaviorDecision::from_builtin(decide_npc_action(
            input, profile,
        )))
    }

    fn decide_party(
        &mut self,
        context: &PartyContext,
    ) -> Result<PartyDecision, RoutineProviderError> {
        let enter_recovery = matches!(
            context.phase(),
            PartyDecisionPhase::Victory
                | PartyDecisionPhase::Search
                | PartyDecisionPhase::RecoveryCheck
        );
        if enter_recovery && party_recovery_needed(context.recovery(), true) {
            return Ok(PartyDecision::Rest);
        }
        match context.phase() {
            PartyDecisionPhase::Victory => Ok(PartyDecision::ResumeSearch),
            PartyDecisionPhase::Search => Ok(context
                .candidates()
                .iter()
                .min_by(|left, right| {
                    left.nearby_danger_count
                        .cmp(&right.nearby_danger_count)
                        .then_with(|| left.distance_m.total_cmp(&right.distance_m))
                        .then_with(|| left.target().cmp(&right.target()))
                })
                .map_or(PartyDecision::Wait, |candidate| {
                    PartyDecision::StartEncounter {
                        candidate: candidate.id(),
                    }
                })),
            PartyDecisionPhase::RecoveryCheck | PartyDecisionPhase::Combat => {
                Ok(PartyDecision::Wait)
            }
            PartyDecisionPhase::Recovery => {
                Ok(if party_recovery_needed(context.recovery(), false) {
                    PartyDecision::Wait
                } else {
                    PartyDecision::ResumeSearch
                })
            }
        }
    }
}

fn party_recovery_needed(context: &PartyRecoveryContext, entering: bool) -> bool {
    let caution = u64::from(context.caution());
    let resource = u64::from(context.resource_management());
    let hp_threshold = if entering {
        3500 + caution * 20
    } else {
        8500 + caution * 5
    };
    let mp_threshold = if entering {
        3000 + resource * 30
    } else {
        8000 + resource * 10
    };
    let tank = context.tank();
    let tank_hp_ok =
        u64::from(tank.hp_current()) * 10_000 >= u64::from(tank.hp_maximum()) * hp_threshold;
    let tank_mp_ok = tank.mp_maximum() == 0
        || u64::from(tank.mp_current()) * 10_000 >= u64::from(tank.mp_maximum()) * mp_threshold;

    if !tank_hp_ok || !tank_mp_ok {
        return true;
    }

    let members_ok = context
        .members()
        .iter()
        .all(|member| match member.health() {
            Some(health) if entering => {
                !health_below_entry(health, hp_threshold, context.caution())
            }
            Some(health) => health_meets_exit(health, hp_threshold),
            None => entering,
        });
    !members_ok
}

#[cfg(test)]
mod party_policy_tests {
    use super::{
        BuiltinRoutineProvider, PartyContext, PartyDecision, PartyDecisionPhase, PartyMemberHealth,
        PartyPolicySnapshot, PartyRecoveryContext, PartyTankVitals, RoutineProvider,
        party_recovery_needed,
    };
    use crate::{AutonomousHuntingState, EntityId, PartyHuntingMode, PartyOrder};

    fn recovery_context(hp: u32, mp: u32) -> PartyRecoveryContext {
        PartyRecoveryContext::new(
            PartyTankVitals::new(hp, 10_000, mp, 10_000),
            Vec::<PartyMemberHealth>::new(),
            50,
            50,
        )
    }

    #[test]
    fn builtin_party_policy_keeps_resting_until_the_exit_threshold() {
        let recovery = recovery_context(8_749, 10_000);
        let context = PartyContext::new(
            EntityId::from_raw(1),
            4,
            PartyPolicySnapshot::new(
                AutonomousHuntingState::Recover,
                PartyOrder::Rest,
                PartyHuntingMode::Camp,
                PartyDecisionPhase::Recovery,
                recovery,
            ),
            Vec::new(),
        );

        assert!(party_recovery_needed(context.recovery(), false));
        assert_eq!(
            BuiltinRoutineProvider.decide_party(&context).unwrap(),
            PartyDecision::Wait
        );
    }

    #[test]
    fn party_recovery_thresholds_keep_the_existing_inclusive_boundaries() {
        assert!(party_recovery_needed(
            &recovery_context(4_499, 10_000),
            true
        ));
        assert!(!party_recovery_needed(
            &recovery_context(4_500, 10_000),
            true
        ));
        assert!(party_recovery_needed(
            &recovery_context(10_000, 4_499),
            true
        ));
        assert!(!party_recovery_needed(
            &recovery_context(10_000, 4_500),
            true
        ));
        assert!(party_recovery_needed(
            &recovery_context(8_749, 10_000),
            false
        ));
        assert!(!party_recovery_needed(
            &recovery_context(8_750, 10_000),
            false
        ));
        assert!(party_recovery_needed(
            &recovery_context(10_000, 8_499),
            false
        ));
        assert!(!party_recovery_needed(
            &recovery_context(10_000, 8_500),
            false
        ));
    }
}

fn health_below_entry(health: HealthObservation, threshold: u64, caution: u8) -> bool {
    match health {
        HealthObservation::Exact {
            current_hp,
            maximum_hp,
        } => u64::from(current_hp) * 10_000 < u64::from(maximum_hp) * threshold,
        HealthObservation::Percentage { rounded_percent } => {
            u64::from(rounded_percent) * 100 < threshold
        }
        HealthObservation::Qualitative(crate::HealthCondition::Critical) => true,
        HealthObservation::Qualitative(crate::HealthCondition::Wounded) => caution >= 65,
        HealthObservation::Qualitative(crate::HealthCondition::Healthy) => false,
    }
}

fn health_meets_exit(health: HealthObservation, threshold: u64) -> bool {
    match health {
        HealthObservation::Exact {
            current_hp,
            maximum_hp,
        } => u64::from(current_hp) * 10_000 >= u64::from(maximum_hp) * threshold,
        HealthObservation::Percentage { rounded_percent } => {
            u64::from(rounded_percent) * 100 >= threshold
        }
        HealthObservation::Qualitative(crate::HealthCondition::Healthy) => true,
        HealthObservation::Qualitative(
            crate::HealthCondition::Wounded | crate::HealthCondition::Critical,
        ) => false,
    }
}

/// One tick result plus bounded routine-provider failures and rejected decision markers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoutineTickResult {
    tick: crate::TickResult,
    failures: Vec<RoutineFailure>,
}

impl RoutineTickResult {
    pub(crate) fn new(tick: crate::TickResult, failures: Vec<RoutineFailure>) -> Self {
        Self { tick, failures }
    }
    pub fn tick_result(&self) -> &crate::TickResult {
        &self.tick
    }
    pub fn into_tick_result(self) -> crate::TickResult {
        self.tick
    }
    pub fn failures(&self) -> &[RoutineFailure] {
        &self.failures
    }
}

/// Resolves an external behavior decision into the existing core-owned action representation.
/// Invalid targets/candidates are rejected before an ordinary combat request is created.
pub(crate) fn resolve_behavior_decision(
    input: &NpcDecisionInput<'_>,
    context: &BehaviorContext<'_>,
    decision: &BehaviorDecision,
    previous: &NpcAction,
) -> Result<NpcAction, ()> {
    if let Some(builtin) = decision.builtin_action() {
        return Ok(builtin.clone());
    }

    let actor = context.actor();
    if let Some((skill_id, _, _)) = decision.combat().and_then(behavior_skill_request)
        && input.content.skill(skill_id).is_some()
        && !context.skills().iter().any(|skill| skill.id() == skill_id)
    {
        return Err(());
    }
    if let Some((skill_id, _, _)) = decision.combat().and_then(behavior_ground_skill_request)
        && input.content.skill(skill_id).is_some()
        && !context.skills().iter().any(|skill| skill.id() == skill_id)
    {
        return Err(());
    }

    let attack_order_target = designated_party_attack_target(input, context);
    let assignment = NpcAssignment::new(actor, context.role(), input.follow_target);
    let request = if let Some((skill_id, position, rank)) =
        decision.combat().and_then(behavior_ground_skill_request)
    {
        let Some(skill) = context.skills().iter().find(|skill| skill.id() == skill_id) else {
            return Err(());
        };
        if skill.target() != TargetRule::GroundPosition
            || skill.ground_unit().is_none()
            || !position.is_finite()
            || rank.is_some_and(|rank| rank == 0 || rank > skill.learned_rank())
        {
            return Err(());
        }
        Some(rank.map_or_else(
            || CombatRequest::use_skill_at_ground(actor, position, skill_id.to_owned()),
            |rank| {
                CombatRequest::use_skill_at_ground_rank(actor, position, skill_id.to_owned(), rank)
            },
        ))
    } else if let Some((skill_id, target, rank)) =
        decision.combat().and_then(behavior_skill_request)
    {
        if !live_session_target(input, context, target) {
            return Err(());
        }
        Some(
            if rank.is_none() && npc_normal_attack_skill(input) == Some(skill_id) {
                CombatRequest::normal_attack(actor, target)
            } else {
                rank.map_or_else(
                    || CombatRequest::use_skill(actor, target, skill_id.to_owned()),
                    |rank| {
                        CombatRequest::use_skill_at_rank(actor, target, skill_id.to_owned(), rank)
                    },
                )
            },
        )
    } else {
        match decision.combat() {
            Some(BehaviorCombatRequest::CancelCast) => Some(CombatRequest::cancel_cast(actor)),
            Some(BehaviorCombatRequest::NormalAttack { target }) => {
                if !live_session_target(input, context, *target) {
                    return Err(());
                }
                Some(CombatRequest::normal_attack(actor, *target))
            }
            Some(BehaviorCombatRequest::StopNormalAttack) => {
                Some(CombatRequest::stop_normal_attack(actor))
            }
            Some(BehaviorCombatRequest::UseItem { item_id }) => {
                Some(CombatRequest::use_item(actor, item_id.clone()))
            }
            Some(
                BehaviorCombatRequest::UseSkill { .. }
                | BehaviorCombatRequest::UseSkillAtRank { .. },
            ) => unreachable!("skill request was handled above"),
            Some(BehaviorCombatRequest::UseSkillAtGround { .. }) => {
                unreachable!("ground skill request was handled above")
            }
            Some(
                BehaviorCombatRequest::WarpPortal { .. } | BehaviorCombatRequest::RegisterWarpMemo,
            ) => return Err(()),
            None => None,
        }
    };
    let request_target = decision.combat().and_then(|request| {
        behavior_skill_request(request)
            .map(|(_, target, _)| target)
            .or_else(|| match request {
                BehaviorCombatRequest::NormalAttack { target } => Some(*target),
                _ => None,
            })
    });

    if let (
        Some(focus_target),
        Some(request_target),
        Some(BehaviorCombatRequest::UseSkill { .. } | BehaviorCombatRequest::UseSkillAtRank { .. }),
    ) = (decision.target(), request_target, decision.combat())
        && let Some((skill_id, _, _)) = decision.combat().and_then(behavior_skill_request)
        && input
            .content
            .skill(skill_id)
            .is_some_and(|skill| skill.target() == TargetRule::Hostile)
        && focus_target != request_target
    {
        return Err(());
    }

    let requested_target = decision.target().or(request_target);
    if requested_target.is_some_and(|target| !live_session_target(input, context, target)) {
        return Err(());
    }

    if let Some(order_target) = attack_order_target {
        let actor_faction = context
            .perception()
            .entity(actor)
            .map(PerceivedEntity::faction)
            .ok_or(())?;
        let focus_conflicts = decision.target().is_some_and(|target| {
            target != order_target
                && context
                    .perception()
                    .entity(target)
                    .is_some_and(|entity| actor_faction.is_hostile_to(entity.faction()))
        });
        let attack_conflicts = match decision.combat() {
            Some(BehaviorCombatRequest::UseSkill { skill_id, target })
            | Some(BehaviorCombatRequest::UseSkillAtRank {
                skill_id, target, ..
            }) => {
                *target != order_target
                    && input
                        .content
                        .skill(skill_id)
                        .is_some_and(|skill| skill.target() == TargetRule::Hostile)
            }
            _ => false,
        };
        let approach_conflicts = match decision.movement() {
            Some(BehaviorMovementRequest::SelectCandidate { candidate, kind })
                if kind != RoutineMovementKind::Evade =>
            {
                candidate.target() != order_target
                    && context
                        .perception()
                        .entity(candidate.target())
                        .is_some_and(|entity| actor_faction.is_hostile_to(entity.faction()))
            }
            _ => false,
        };
        if focus_conflicts || attack_conflicts || approach_conflicts {
            return Err(());
        }
    }

    let movement = decision.movement();
    let movement_target = match movement {
        Some(BehaviorMovementRequest::Follow { target }) => {
            if input.follow_target != Some(target) || !live_session_target(input, context, target) {
                return Err(());
            }
            Some(target)
        }
        Some(BehaviorMovementRequest::SelectCandidate { candidate, .. }) => {
            Some(candidate.target())
        }
        Some(BehaviorMovementRequest::Stop) | None => None,
    };
    if let (Some(combat_target), Some(move_target)) = (request_target, movement_target)
        && combat_target != actor
        && combat_target != move_target
    {
        return Err(());
    }
    let target = requested_target.or(movement_target).or(previous.target());

    match movement {
        None => Ok(previous.with_routine_update(target, request, decision.reason())),
        Some(BehaviorMovementRequest::Stop) => Ok(action(
            &assignment,
            if request.is_some() {
                NpcAiState::Act
            } else {
                NpcAiState::Wait
            },
            target,
            request,
            NpcMovementKind::Stop,
            None,
            0,
            decision.reason(),
        )),
        Some(BehaviorMovementRequest::Follow {
            target: follow_target,
        }) => Ok(action(
            &assignment,
            NpcAiState::Follow,
            target.or(Some(follow_target)),
            request,
            NpcMovementKind::Follow,
            Some(follow_target),
            0,
            decision.reason(),
        )),
        Some(BehaviorMovementRequest::SelectCandidate { candidate, kind }) => {
            if !candidate.is_behavior_spatial()
                || candidate.actor() != actor
                || candidate.tick() != context.tick()
            {
                return Err(());
            }
            let movement_target = candidate.target();
            if !live_session_target(input, context, movement_target)
                || !input.spatial.contains(actor, movement_target)
            {
                return Err(());
            }
            let Some(measured) = input
                .spatial
                .candidates(actor, movement_target)
                .get(candidate.index())
                .copied()
            else {
                return Err(());
            };
            if !measured.reachable()
                || !measured.path_distance_m().is_finite()
                || measured.path_distance_m() < 0.0
            {
                return Err(());
            }
            let Some(actor_position) = input.positions.get(&actor).copied() else {
                return Err(());
            };
            let self_faction = input
                .perception
                .entity(actor)
                .map(PerceivedEntity::faction)
                .ok_or(())?;
            if candidate_is_in_telegraph_safety_margin(input, self_faction, measured.position()) {
                return Err(());
            }
            if kind == RoutineMovementKind::Evade {
                let endangered = input.telegraphs.iter().copied().any(|telegraph| {
                    input.ready_telegraphs.contains(&telegraph.id())
                        && input
                            .perception
                            .entity(telegraph.caster())
                            .is_some_and(|caster| {
                                self_faction.is_hostile_to(caster.faction())
                                    && point_inside_telegraph(actor_position, telegraph)
                            })
                        && telegraph.caster() == movement_target
                });
                if !endangered {
                    return Err(());
                }
            }
            let (state, movement_kind) = match kind {
                RoutineMovementKind::Approach => (NpcAiState::Approach, NpcMovementKind::Approach),
                RoutineMovementKind::Reposition => {
                    (NpcAiState::Reposition, NpcMovementKind::Reposition)
                }
                RoutineMovementKind::Evade => (NpcAiState::Evade, NpcMovementKind::Evade),
            };
            let (minimum_range, preferred_range, maximum_range) = behavior_movement_ranges(input);
            let mut resolved = action_with_destination(
                &assignment,
                state,
                target,
                movement_kind,
                Some(movement_target),
                measured.position(),
                minimum_range,
                preferred_range,
                maximum_range,
                decision.reason(),
            )
            .with_routine_update(target, request, decision.reason());
            if kind == RoutineMovementKind::Evade {
                resolved = resolved.with_avoidance(crate::NpcAvoidanceKind::Telegraph);
            }
            Ok(resolved)
        }
    }
}

fn live_session_target(
    input: &NpcDecisionInput<'_>,
    context: &BehaviorContext<'_>,
    target: EntityId,
) -> bool {
    context.session_contains(target)
        && input
            .perception
            .entity(target)
            .is_some_and(PerceivedEntity::is_alive)
}

fn designated_party_attack_target(
    input: &NpcDecisionInput<'_>,
    context: &BehaviorContext<'_>,
) -> Option<EntityId> {
    if context.role() == NpcRole::Enemy {
        return None;
    }
    let PartyOrder::Attack(target) = context.party_order() else {
        return None;
    };
    let actor_faction = context.perception().entity(context.actor())?.faction();
    let target_entity = context.perception().entity(target)?;
    (context.session_contains(target)
        && target_entity.is_alive()
        && actor_faction.is_hostile_to(target_entity.faction())
        && input
            .perception
            .entity(target)
            .is_some_and(PerceivedEntity::is_alive))
    .then_some(target)
}

fn behavior_movement_ranges(input: &NpcDecisionInput<'_>) -> (u16, u16, u16) {
    let Some(role) = input.content.npc_role(input.role) else {
        return (0, 0, 0);
    };
    if let Some(loadout) = input.monster_loadout {
        if let Some(secondary) = loadout.secondary_skill()
            && matches!(
                secondary.condition(),
                MonsterSecondaryCondition::SelfManaBelowAttackCost
            )
            && input
                .content
                .skill(loadout.attack_skill_id())
                .is_some_and(|skill| input.combat_status.current_mp() < skill.mana_cost())
        {
            let fallback_range = input
                .content
                .skill(secondary.skill_id())
                .map_or(loadout.maximum_range_m(), |skill| skill.range_m());
            return (0, 1, fallback_range);
        }
        let maximum = loadout.maximum_range_m().min(
            input
                .content
                .skill(loadout.attack_skill_id())
                .map_or(loadout.maximum_range_m(), |skill| skill.range_m()),
        );
        return (
            loadout.minimum_range_m(),
            loadout.preferred_range_m(),
            maximum,
        );
    }
    let maximum = role.maximum_range_m().min(
        input
            .content
            .skill(role.attack_skill())
            .map_or(role.maximum_range_m(), |skill| skill.range_m()),
    );
    (role.minimum_range_m(), role.preferred_range_m(), maximum)
}

fn bounded_reason(mut value: String) -> String {
    const MAX_REASON_BYTES: usize = 160;
    if value.len() > MAX_REASON_BYTES {
        let mut boundary = MAX_REASON_BYTES;
        while !value.is_char_boundary(boundary) {
            boundary -= 1;
        }
        value.truncate(boundary);
    }
    value
}

#[cfg(test)]
mod player_behavior_tests {
    use super::{
        BehaviorCombatRequest, BehaviorDecision, BehaviorSkill, PlayerBehaviorContext,
        resolve_player_behavior_decision,
    };
    use crate::{
        ContentPack, Faction, FieldActorIdentity, FieldActorKind, Health, LineOfSight, Mana,
        NpcAssignment, NpcRole, Simulation, SkillActivationKind, SkillEffectScope,
        SkillExecutionState, WorldPosition,
    };

    #[test]
    fn learned_resurrection_can_target_only_a_knocked_out_party_member() {
        let content = ContentPack::embedded_demo().expect("demo content");
        let mut simulation = Simulation::new();
        let player = simulation
            .spawn_entity_with_state(
                Health::new(80, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .expect("player entity");
        let downed = simulation
            .spawn_entity_with_state(
                Health::new(0, 180),
                Mana::new(0, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .expect("knocked out party entity");
        simulation
            .register_field_actor(
                &content,
                player,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
                None,
            )
            .expect("register player");
        simulation
            .register_field_actor(
                &content,
                downed,
                FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
                Some(NpcAssignment::new(downed, NpcRole::Tank, Some(player))),
            )
            .expect("register party member");

        let skill = content.skill("resurrection").expect("resurrection skill");
        let player_status = simulation
            .combat_status(player)
            .expect("player combat status");
        let behavior_skill =
            BehaviorSkill::from_content(skill, "resurrection".to_owned(), &player_status, 0);
        let perception = simulation
            .perception_view(player)
            .expect("player perception");
        let context = PlayerBehaviorContext::new(
            player,
            simulation.tick(),
            &perception,
            &player_status,
            vec![behavior_skill],
            Vec::new(),
            Vec::new(),
            Some(downed),
            None,
            LineOfSight::Clear,
            vec![player, downed],
            Vec::new(),
        );
        let decision = BehaviorDecision::default().with_combat(BehaviorCombatRequest::UseSkill {
            skill_id: "resurrection".to_owned(),
            target: downed,
        });
        let result = resolve_player_behavior_decision(&context, &decision, false)
            .expect("valid learned resurrection target");
        assert!(matches!(
            result.request(),
            Some(crate::CombatRequest::UseSkill {
                actor,
                target,
                skill_id,
                ..
            })
                if *actor == player && *target == downed && skill_id == "resurrection"
        ));

        let living = simulation
            .spawn_entity_with_state(
                Health::new(30, 180),
                Mana::new(20, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .expect("living party entity");
        let mut invalid_targets = vec![player, downed, living];
        invalid_targets.sort_unstable();
        let invalid_perception = simulation
            .perception_view(player)
            .expect("updated perception");
        let invalid_context = PlayerBehaviorContext::new(
            player,
            simulation.tick(),
            &invalid_perception,
            &player_status,
            vec![BehaviorSkill::from_content(
                skill,
                "resurrection".to_owned(),
                &player_status,
                0,
            )],
            Vec::new(),
            Vec::new(),
            Some(living),
            None,
            LineOfSight::Clear,
            invalid_targets,
            Vec::new(),
        );
        let invalid = BehaviorDecision::default().with_combat(BehaviorCombatRequest::UseSkill {
            skill_id: "resurrection".to_owned(),
            target: living,
        });
        assert!(resolve_player_behavior_decision(&invalid_context, &invalid, false).is_err());
    }

    #[test]
    fn passive_skill_is_projected_but_cannot_be_ready_or_requested_by_player_behavior() {
        let content = ContentPack::embedded_demo().expect("demo content");
        let mut simulation = Simulation::new();
        let player = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .expect("player entity");
        simulation
            .register_field_actor(
                &content,
                player,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
                None,
            )
            .expect("register player");
        let passive_definition = content.skill("al_dp").expect("passive skill");
        let status = simulation.combat_status(player).expect("combat status");
        let passive = BehaviorSkill::from_content_ranked(
            passive_definition,
            "al_dp".to_owned(),
            &status,
            0,
            10,
            1,
        );
        assert_eq!(passive.activation(), SkillActivationKind::Passive);
        assert_eq!(passive.execution_state(), SkillExecutionState::Implemented);
        assert_eq!(passive.effect_scope(), SkillEffectScope::SingleTarget);
        assert_eq!(passive.learned_rank(), 10);
        assert_eq!(passive.selected_rank(), 1);
        assert!(!passive.ready());

        let perception = simulation
            .perception_view(player)
            .expect("player perception");
        let context = PlayerBehaviorContext::new(
            player,
            simulation.tick(),
            &perception,
            &status,
            vec![passive],
            Vec::new(),
            Vec::new(),
            Some(player),
            None,
            LineOfSight::NotQueried,
            vec![player],
            Vec::new(),
        );
        let decision = BehaviorDecision::default().with_combat(BehaviorCombatRequest::UseSkill {
            skill_id: "al_dp".to_owned(),
            target: player,
        });
        assert!(resolve_player_behavior_decision(&context, &decision, false).is_err());

        let unimplemented = content.skill("pr_suffragium").expect("unimplemented skill");
        let unimplemented_skill = BehaviorSkill::from_content_ranked(
            unimplemented,
            "pr_suffragium".to_owned(),
            &status,
            0,
            3,
            3,
        );
        assert_eq!(
            unimplemented_skill.execution_state(),
            SkillExecutionState::NotImplemented
        );
        assert!(!unimplemented_skill.ready());

        let party_aura = content.skill("pr_magnificat").expect("party aura");
        let party_aura_skill = BehaviorSkill::from_content_ranked(
            party_aura,
            "pr_magnificat".to_owned(),
            &status,
            0,
            3,
            3,
        );
        assert_eq!(
            party_aura_skill.execution_state(),
            SkillExecutionState::Implemented
        );
        assert_eq!(party_aura_skill.effect_scope(), SkillEffectScope::PartyArea);
        assert_eq!(party_aura_skill.effect_ids(), ["apply_magnificat"]);
    }
}
