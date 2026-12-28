use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::content::EffectDefinition;
use crate::{
    CombatRequest, CombatSessionError, CombatStatus, ContentPack, EntityId, Faction,
    HealthObservation, LineOfSight, LineOfSightResults, MonsterCombatLoadout,
    MonsterSecondaryCondition, NpcPersonalityProfile, NpcRole, NpcRoleDefinition,
    NpcSpatialCandidate, NpcSpatialSnapshot, PerceptionView, TelegraphVisual, WorldPosition,
};

use crate::party::PartyOrder;
use crate::simulation::{area_shape_contains, distance_to_telegraph_boundary, telegraph_contains};

const POSITION_RANGE_TOLERANCE_M: f64 = 0.55;

pub const NPC_DECISION_INTERVAL_TICKS: u64 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousSessionError {
    Session(CombatSessionError),
    UnknownRole(NpcRole),
    DuplicateNpc(EntityId),
    NpcNotInSession(EntityId),
    RoleFactionMismatch(EntityId),
    InvalidFollowTarget(EntityId),
    UnknownPersonalityProfile(EntityId),
}

impl std::fmt::Display for AutonomousSessionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Session(error) => error.fmt(formatter),
            Self::UnknownRole(role) => {
                write!(formatter, "NPC role {role:?} is not defined in content")
            }
            Self::DuplicateNpc(actor) => write!(
                formatter,
                "NPC {} has more than one role assignment",
                actor.as_u64()
            ),
            Self::NpcNotInSession(actor) => write!(
                formatter,
                "NPC {} is not in the combat session roster",
                actor.as_u64()
            ),
            Self::RoleFactionMismatch(actor) => write!(
                formatter,
                "NPC {} role does not match its faction",
                actor.as_u64()
            ),
            Self::InvalidFollowTarget(actor) => write!(
                formatter,
                "NPC {} has an invalid follow target",
                actor.as_u64()
            ),
            Self::UnknownPersonalityProfile(actor) => write!(
                formatter,
                "NPC {} references an unknown personality profile",
                actor.as_u64()
            ),
        }
    }
}

impl std::error::Error for AutonomousSessionError {}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum NpcAiState {
    Follow,
    Idle,
    Approach,
    Reposition,
    Evade,
    Act,
    Wait,
    KnockedOut,
}

impl NpcAiState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Follow => "follow",
            Self::Idle => "idle",
            Self::Approach => "approach",
            Self::Reposition => "reposition",
            Self::Evade => "evade",
            Self::Act => "act",
            Self::Wait => "wait",
            Self::KnockedOut => "knocked_out",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum NpcMovementKind {
    Follow,
    Approach,
    Reposition,
    Evade,
    Stop,
}

impl NpcMovementKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Follow => "follow",
            Self::Approach => "approach",
            Self::Reposition => "reposition",
            Self::Evade => "evade",
            Self::Stop => "stop",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum NpcAvoidanceKind {
    None,
    Telegraph,
}

impl NpcAvoidanceKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Telegraph => "telegraph",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NpcAssignment {
    actor: EntityId,
    role: NpcRole,
    follow_target: Option<EntityId>,
    personality_profile_id: Option<String>,
}

impl NpcAssignment {
    pub const fn new(actor: EntityId, role: NpcRole, follow_target: Option<EntityId>) -> Self {
        Self {
            actor,
            role,
            follow_target,
            personality_profile_id: None,
        }
    }

    pub fn with_personality_profile_id(mut self, profile_id: impl Into<String>) -> Self {
        self.personality_profile_id = Some(profile_id.into());
        self
    }

    pub fn with_follow_target(mut self, follow_target: Option<EntityId>) -> Self {
        self.follow_target = follow_target;
        self
    }

    pub const fn actor(&self) -> EntityId {
        self.actor
    }

    pub const fn role(&self) -> NpcRole {
        self.role
    }

    pub const fn follow_target(&self) -> Option<EntityId> {
        self.follow_target
    }

    pub fn personality_profile_id(&self) -> Option<&str> {
        self.personality_profile_id.as_deref()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NpcMovementIntent {
    actor: EntityId,
    role: NpcRole,
    kind: NpcMovementKind,
    target: Option<EntityId>,
    preferred_range_m: u16,
    minimum_range_m: u16,
    maximum_range_m: u16,
    destination: Option<WorldPosition>,
    avoidance: NpcAvoidanceKind,
}

impl NpcMovementIntent {
    pub const fn actor(self) -> EntityId {
        self.actor
    }

    pub const fn role(self) -> NpcRole {
        self.role
    }

    pub const fn kind(self) -> NpcMovementKind {
        self.kind
    }

    pub const fn target(self) -> Option<EntityId> {
        self.target
    }

    pub const fn preferred_range_m(self) -> u16 {
        self.preferred_range_m
    }

    pub const fn minimum_range_m(self) -> u16 {
        self.minimum_range_m
    }

    pub const fn maximum_range_m(self) -> u16 {
        self.maximum_range_m
    }

    pub const fn destination(self) -> Option<WorldPosition> {
        self.destination
    }

    pub const fn avoidance(self) -> NpcAvoidanceKind {
        self.avoidance
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NpcAction {
    actor: EntityId,
    role: NpcRole,
    state: NpcAiState,
    target: Option<EntityId>,
    request: Option<CombatRequest>,
    movement: NpcMovementIntent,
    reason: String,
}

impl NpcAction {
    pub const fn actor(&self) -> EntityId {
        self.actor
    }

    pub const fn role(&self) -> NpcRole {
        self.role
    }

    pub const fn state(&self) -> NpcAiState {
        self.state
    }

    pub const fn target(&self) -> Option<EntityId> {
        self.target
    }

    pub fn request(&self) -> Option<&CombatRequest> {
        self.request.as_ref()
    }

    pub const fn movement(&self) -> NpcMovementIntent {
        self.movement
    }

    pub fn reason(&self) -> &str {
        &self.reason
    }

    pub(crate) fn with_routine_update(
        &self,
        target: Option<EntityId>,
        request: Option<CombatRequest>,
        reason: &str,
    ) -> Self {
        let mut updated = self.clone();
        if let Some(target) = target {
            updated.target = Some(target);
        }
        updated.request = request;
        updated.reason = reason.to_owned();
        updated
    }

    pub(crate) fn with_avoidance(mut self, avoidance: NpcAvoidanceKind) -> Self {
        self.movement.avoidance = avoidance;
        self
    }
}

pub(crate) struct NpcDecisionInput<'a> {
    pub actor: EntityId,
    pub role: NpcRole,
    pub monster_definition_id: Option<&'a str>,
    pub active_session: bool,
    pub perception: &'a PerceptionView,
    pub combat_status: &'a CombatStatus,
    pub content: &'a ContentPack,
    pub monster_loadout: Option<&'a MonsterCombatLoadout>,
    pub positions: &'a BTreeMap<EntityId, WorldPosition>,
    pub facings: &'a BTreeMap<EntityId, WorldPosition>,
    pub spatial: &'a NpcSpatialSnapshot,
    pub telegraphs: &'a [TelegraphVisual],
    pub ready_telegraphs: &'a BTreeSet<crate::TelegraphId>,
    pub target_candidates: &'a [EntityId],
    pub follow_target: Option<EntityId>,
    pub tank_target: Option<EntityId>,
    pub enemy_threat_target: Option<EntityId>,
    pub opening_taunt_pending: bool,
    pub taunt_required: bool,
    pub defense_status_active: bool,
    pub line_of_sight: &'a LineOfSightResults,
    pub personality: &'a NpcPersonalityProfile,
    pub party_order: PartyOrder,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct NpcRuntime {
    pub assignment: NpcAssignment,
    pub personality: NpcPersonalityProfile,
    #[serde(skip)]
    pub telegraph_awareness: BTreeMap<crate::TelegraphId, TelegraphAwareness>,
    pub next_decision_tick: u64,
    #[serde(skip)]
    pub last_target_los_target: Option<EntityId>,
    #[serde(skip)]
    pub last_target_los: Option<LineOfSight>,
    pub focus_target: Option<EntityId>,
    pub opening_taunt_pending: bool,
    pub preferred_range_m: u16,
    #[serde(skip, default = "default_loaded_npc_action")]
    pub action: NpcAction,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct TelegraphAwareness {
    pub first_observed_tick: u64,
    pub reaction_delay_ticks: u64,
    pub evade_requested: bool,
    pub escaped: bool,
}

fn default_loaded_npc_action() -> NpcAction {
    let assignment = NpcAssignment::new(EntityId::from_raw(0), NpcRole::Enemy, None);
    empty_action(&assignment, NpcAiState::Idle, "ロード後に判断待ち")
}

pub(crate) fn decide_npc_action(
    input: &NpcDecisionInput<'_>,
    profile: &NpcRoleDefinition,
) -> NpcAction {
    let assignment = NpcAssignment::new(input.actor, input.role, input.follow_target);
    let Some(self_view) = input.perception.entity(input.actor) else {
        return empty_action(&assignment, NpcAiState::Idle, "自己の観測が取得できない");
    };
    if !self_view.is_alive() {
        return empty_action(&assignment, NpcAiState::KnockedOut, "戦闘不能");
    }
    if !input.active_session {
        return follow_or_idle(input, &assignment, "戦闘開始待ち");
    }

    let target = match input.role {
        NpcRole::Tank => input
            .tank_target
            .filter(|target| valid_hostile_target(input, self_view.faction(), *target))
            .or_else(|| nearest_hostile_target(input, self_view.faction())),
        NpcRole::Melee | NpcRole::Mage => coordinated_hostile_target(input, self_view.faction()),
        NpcRole::Enemy => input
            .enemy_threat_target
            .filter(|target| valid_hostile_target(input, self_view.faction(), *target)),
    };
    let Some(target) = target else {
        return follow_or_idle(input, &assignment, "tankの攻撃対象を待機");
    };
    let (Some(actor_position), Some(target_position)) = (
        input.positions.get(&input.actor),
        input.positions.get(&target),
    ) else {
        return action(
            &assignment,
            NpcAiState::Wait,
            Some(target),
            None,
            NpcMovementKind::Stop,
            None,
            0,
            "位置情報を待機",
        );
    };

    let active_danger = input
        .telegraphs
        .iter()
        .copied()
        .filter(|telegraph| {
            input.ready_telegraphs.contains(&telegraph.id())
                && telegraph_can_hit_actor(input, self_view.faction(), *telegraph)
        })
        .find(|telegraph| point_inside_telegraph(*actor_position, *telegraph));
    if let Some(telegraph) = active_danger {
        let mut evasion = match select_evasion_destination(input, *actor_position, telegraph) {
            SpatialDestination::Selected(destination) => action_with_destination(
                &assignment,
                NpcAiState::Evade,
                Some(target),
                NpcMovementKind::Evade,
                None,
                destination,
                0,
                0,
                0,
                "予兆範囲を離れるため回避",
            ),
            SpatialDestination::NoUsableCandidate => action(
                &assignment,
                NpcAiState::Wait,
                Some(target),
                None,
                NpcMovementKind::Stop,
                None,
                0,
                "危険範囲外の到達可能候補がなく待機",
            ),
            SpatialDestination::QueryUnavailable => action(
                &assignment,
                NpcAiState::Wait,
                Some(target),
                None,
                NpcMovementKind::Stop,
                None,
                0,
                "危険回避候補が未提供のため待機",
            ),
        };
        evasion.movement.avoidance = NpcAvoidanceKind::Telegraph;
        if input.combat_status.cast().is_some() {
            evasion.request = Some(CombatRequest::cancel_cast(input.actor));
        }
        return evasion;
    }

    if input.combat_status.cast().is_some() {
        return action(
            &assignment,
            NpcAiState::Wait,
            Some(target),
            None,
            NpcMovementKind::Stop,
            None,
            0,
            "詠唱中は停止",
        );
    }
    let can_use_skill = input.combat_status.global_cooldown_remaining_ticks() == 0
        && input.combat_status.recovery_remaining_ticks() == 0;

    let distance = actor_position.distance_to(*target_position);
    let primary_skill_id = input.monster_loadout.map_or_else(
        || profile.attack_skill(),
        |loadout| loadout.attack_skill_id(),
    );
    let primary_attack = input
        .content
        .skill(primary_skill_id)
        .expect("role and monster attack skills are validated by ContentPack");
    let secondary = input
        .monster_loadout
        .and_then(MonsterCombatLoadout::secondary_skill);
    let mana_fallback = secondary.is_some_and(|secondary| {
        matches!(
            secondary.condition(),
            MonsterSecondaryCondition::SelfManaBelowAttackCost
        ) && input.combat_status.current_mp() < primary_attack.mana_cost()
    });
    let attack_skill_id = if mana_fallback {
        secondary
            .expect("mana fallback requires a secondary skill")
            .skill_id()
    } else {
        primary_skill_id
    };
    let attack = input
        .content
        .skill(attack_skill_id)
        .expect("secondary monster skill references are validated by ContentPack");
    let target_los = input.line_of_sight.get(input.actor, target);
    let los_ready = !attack.requires_line_of_sight() || target_los == Some(LineOfSight::Clear);
    let los_blocked = attack.requires_line_of_sight() && target_los == Some(LineOfSight::Blocked);
    let (minimum_range, preferred_range, maximum_range) = if mana_fallback {
        (0, 1, attack.range_m())
    } else if let Some(loadout) = input.monster_loadout {
        (
            loadout.minimum_range_m(),
            loadout.preferred_range_m(),
            loadout.maximum_range_m().min(attack.range_m()),
        )
    } else {
        (
            profile.minimum_range_m(),
            profile.preferred_range_m(),
            profile.maximum_range_m().min(attack.range_m()),
        )
    };
    let in_range_band = distance + POSITION_RANGE_TOLERANCE_M >= f64::from(minimum_range)
        && distance <= f64::from(maximum_range) + POSITION_RANGE_TOLERANCE_M
        && distance <= f64::from(attack.range_m());
    let enemy_is_focusing_actor = input.enemy_threat_target == Some(input.actor);
    let mage_is_enemy_focus = input.role == NpcRole::Mage && enemy_is_focusing_actor;
    let target_facing = input.facings.get(&target).copied();
    let current_facing_score =
        target_facing.and_then(|facing| facing_dot(*target_position, *actor_position, facing));
    let wants_role_position = match input.role {
        NpcRole::Tank => current_facing_score.is_some_and(|score| score < 0.35),
        NpcRole::Melee => {
            !enemy_is_focusing_actor && current_facing_score.is_some_and(|score| score > 0.45)
        }
        NpcRole::Mage | NpcRole::Enemy => false,
    };
    let below_preferred_minimum =
        distance + POSITION_RANGE_TOLERANCE_M < f64::from(minimum_range) && !mage_is_enemy_focus;
    let above_preferred_maximum = distance > f64::from(maximum_range) + POSITION_RANGE_TOLERANCE_M;
    let needs_reposition = below_preferred_minimum
        || above_preferred_maximum
        || distance > f64::from(attack.range_m())
        || los_blocked
        || wants_role_position;

    let self_hp = match self_view.health() {
        HealthObservation::Exact {
            current_hp,
            maximum_hp,
        } if maximum_hp > 0 => Some((current_hp, maximum_hp)),
        _ => None,
    };
    let mut candidates = Vec::new();

    if input.role != NpcRole::Tank
        && input.role != NpcRole::Enemy
        && enemy_is_focusing_actor
        && input.personality.threat_management() >= 70
        && can_use_skill
        && let Some(skill_id) = profile.fade_skill()
        && skill_ready(input, skill_id)
    {
        candidates.push(ScoredAction {
            utility: 65 + i32::from(input.personality.threat_management()) / 2,
            tie_break: 0,
            action: action(
                &assignment,
                NpcAiState::Act,
                Some(target),
                Some(CombatRequest::use_skill(input.actor, input.actor, skill_id)),
                NpcMovementKind::Stop,
                None,
                0,
                "敵の注意を受けたためfadeを使用",
            ),
        });
    }

    if input.role == NpcRole::Tank
        && can_use_skill
        && self_hp.is_some_and(|(current, maximum)| {
            u64::from(current) * 10_000
                <= u64::from(maximum) * tank_defense_threshold_basis_points(input.personality)
        })
        && !input.defense_status_active
        && let Some(skill_id) = profile.defense_skill()
        && skill_ready(input, skill_id)
    {
        candidates.push(ScoredAction {
            utility: 100 - (i32::from(input.personality.aggression()) - 50) / 2,
            tie_break: 0,
            action: action(
                &assignment,
                NpcAiState::Act,
                Some(target),
                Some(CombatRequest::use_skill(input.actor, input.actor, skill_id)),
                NpcMovementKind::Stop,
                None,
                0,
                "自身HP低下に応じて防御",
            ),
        });
    }

    if input.role == NpcRole::Mage
        && can_use_skill
        && input.combat_status.current_mp()
            < mana_conservation_threshold(input.personality, attack.mana_cost())
        && let Some(skill_id) = profile.mana_restore_skill()
        && skill_ready(input, skill_id)
    {
        candidates.push(ScoredAction {
            utility: 85 + (i32::from(input.personality.resource_management()) - 50) / 5,
            tie_break: 1,
            action: action(
                &assignment,
                NpcAiState::Act,
                Some(target),
                Some(CombatRequest::use_skill(input.actor, input.actor, skill_id)),
                NpcMovementKind::Stop,
                None,
                0,
                "MP不足を瞑想で補う",
            ),
        });
    }

    if input.role == NpcRole::Enemy
        && input.monster_loadout.is_none()
        && can_use_skill
        && let Some(skill_id) = profile.area_skill()
        && skill_ready(input, skill_id)
        && input
            .content
            .skill(skill_id)
            .is_some_and(|skill| distance <= f64::from(skill.range_m()))
        && input.line_of_sight.get(input.actor, target) == Some(LineOfSight::Clear)
        && area_skill_expected_hits(input, skill_id, target) >= 2
    {
        candidates.push(ScoredAction {
            utility: 76 + (i32::from(input.personality.aggression()) - 50) / 5,
            tie_break: 2,
            action: action(
                &assignment,
                NpcAiState::Act,
                Some(target),
                Some(CombatRequest::use_skill(input.actor, target, skill_id)),
                NpcMovementKind::Stop,
                None,
                0,
                "複数対象を捉える扇形skillを使用",
            ),
        });
    }

    let can_act_at_target =
        can_use_skill && !needs_reposition && distance <= f64::from(attack.range_m());
    if !mana_fallback
        && can_use_skill
        && let Some(secondary) = secondary
        && secondary_condition_met(
            input,
            secondary.condition(),
            target,
            primary_attack.mana_cost(),
        )
        && let Some(skill) = input.content.skill(secondary.skill_id())
        && skill_ready(input, secondary.skill_id())
        && distance <= f64::from(skill.range_m())
        && (!skill.requires_line_of_sight() || target_los == Some(LineOfSight::Clear))
    {
        candidates.push(ScoredAction {
            utility: 50 + i32::from(secondary.priority()),
            tie_break: 1,
            action: action(
                &assignment,
                NpcAiState::Act,
                Some(target),
                Some(
                    if matches!(
                        secondary.condition(),
                        MonsterSecondaryCondition::SelfManaBelowAttackCost
                    ) {
                        ordinary_attack_request(input, target, secondary.skill_id())
                    } else {
                        CombatRequest::use_skill(input.actor, target, secondary.skill_id())
                    },
                ),
                NpcMovementKind::Stop,
                None,
                0,
                "敵種loadoutの条件付きskillを使用",
            ),
        });
    }
    if can_act_at_target && los_ready {
        if input.role == NpcRole::Tank
            && (input.opening_taunt_pending || input.taunt_required)
            && let Some(skill_id) = profile.taunt_skill()
            && skill_ready(input, skill_id)
        {
            candidates.push(ScoredAction {
                utility: taunt_utility(input.personality),
                tie_break: 2,
                action: action(
                    &assignment,
                    NpcAiState::Act,
                    Some(target),
                    Some(CombatRequest::use_skill(input.actor, target, skill_id)),
                    NpcMovementKind::Stop,
                    None,
                    0,
                    if input.opening_taunt_pending {
                        "戦闘開始時に挑発"
                    } else {
                        "敵の注意対象をtankへ戻す"
                    },
                ),
            });
        }
        if skill_ready(input, attack_skill_id) {
            candidates.push(ScoredAction {
                utility: attack_utility(input.personality),
                tie_break: 3,
                action: action(
                    &assignment,
                    NpcAiState::Act,
                    Some(target),
                    Some(ordinary_attack_request(input, target, attack_skill_id)),
                    NpcMovementKind::Stop,
                    None,
                    0,
                    if mage_is_enemy_focus && distance < f64::from(minimum_range) {
                        "敵から狙われているため射程内攻撃を優先"
                    } else {
                        "対象へ通常skill攻撃"
                    },
                ),
            });
        }
    }

    if needs_reposition {
        let destination = select_spatial_destination(
            input,
            input.role,
            *actor_position,
            *target_position,
            target,
            minimum_range,
            preferred_range,
            maximum_range,
            attack.requires_line_of_sight(),
            target_facing,
        );
        if let SpatialDestination::Selected(destination) = destination {
            let movement_kind = if los_blocked || in_range_band {
                NpcMovementKind::Reposition
            } else {
                NpcMovementKind::Approach
            };
            let movement_state = if movement_kind == NpcMovementKind::Reposition {
                NpcAiState::Reposition
            } else {
                NpcAiState::Approach
            };
            candidates.push(ScoredAction {
                utility: approach_utility(input.personality),
                tie_break: 4,
                action: action_with_destination(
                    &assignment,
                    movement_state,
                    Some(target),
                    movement_kind,
                    Some(target),
                    destination,
                    minimum_range,
                    preferred_range,
                    maximum_range,
                    if los_blocked {
                        "射線が遮られたため到達可能な射線候補へ移動"
                    } else if wants_role_position {
                        "敵の向きに合わせた役割位置へ移動"
                    } else {
                        "skillの距離帯へ移動"
                    },
                ),
            });
        } else {
            let reason = match destination {
                SpatialDestination::NoUsableCandidate
                    if input.telegraphs.iter().any(|telegraph| {
                        telegraph_is_hostile(input, self_view.faction(), *telegraph)
                    }) =>
                {
                    "安全な到達可能位置候補がないため待機"
                }
                SpatialDestination::NoUsableCandidate => {
                    "到達可能で条件を満たす位置候補がないため待機"
                }
                SpatialDestination::QueryUnavailable => "位置候補が未提供のため待機",
                SpatialDestination::Selected(_) => unreachable!(),
            };
            candidates.push(ScoredAction {
                utility: 30,
                tie_break: 5,
                action: action(
                    &assignment,
                    NpcAiState::Wait,
                    Some(target),
                    None,
                    NpcMovementKind::Stop,
                    None,
                    0,
                    reason,
                ),
            });
        }
    }

    if candidates.is_empty() {
        return action(
            &assignment,
            NpcAiState::Wait,
            Some(target),
            None,
            NpcMovementKind::Stop,
            None,
            0,
            if attack.requires_line_of_sight() && target_los.is_none() {
                "当tickの射線情報を待機"
            } else {
                "有効skillの冷却またはMPを待機"
            },
        );
    }

    candidates
        .into_iter()
        .min_by_key(|candidate| (std::cmp::Reverse(candidate.utility), candidate.tie_break))
        .expect("a candidate was added")
        .action
}

fn secondary_condition_met(
    input: &NpcDecisionInput<'_>,
    condition: &MonsterSecondaryCondition,
    target: EntityId,
    primary_mana_cost: u32,
) -> bool {
    match condition {
        MonsterSecondaryCondition::Always => true,
        MonsterSecondaryCondition::TargetMissingStatus { status_id } => {
            input.perception.entity(target).is_some_and(|entity| {
                entity
                    .statuses()
                    .iter()
                    .all(|status| status.id() != status_id)
            })
        }
        MonsterSecondaryCondition::SelfManaBelowAttackCost => {
            input.combat_status.current_mp() < primary_mana_cost
        }
    }
}

struct ScoredAction {
    utility: i32,
    tie_break: u8,
    action: NpcAction,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum SpatialDestination {
    Selected(WorldPosition),
    NoUsableCandidate,
    QueryUnavailable,
}

#[allow(clippy::too_many_arguments)]
fn select_spatial_destination(
    input: &NpcDecisionInput<'_>,
    role: NpcRole,
    actor_position: WorldPosition,
    target_position: WorldPosition,
    target: EntityId,
    minimum_range_m: u16,
    preferred_range_m: u16,
    maximum_range_m: u16,
    requires_line_of_sight: bool,
    target_facing: Option<WorldPosition>,
) -> SpatialDestination {
    let generated;
    let candidates = if input.spatial.contains(input.actor, target) {
        input.spatial.candidates(input.actor, target)
    } else if input.spatial.allows_generated_candidate_fallback() {
        generated = generated_candidates(
            actor_position,
            target_position,
            minimum_range_m,
            preferred_range_m,
            maximum_range_m,
        );
        &generated
    } else {
        return SpatialDestination::QueryUnavailable;
    };
    let selected = candidates
        .iter()
        .copied()
        .filter(|candidate| {
            candidate.reachable()
                && candidate.path_distance_m().is_finite()
                && candidate.path_distance_m() >= 0.0
                && (!requires_line_of_sight || candidate.line_of_sight() == LineOfSight::Clear)
                && !candidate_is_in_telegraph_safety_margin(
                    input,
                    actor_faction(input),
                    candidate.position(),
                )
                && {
                    let distance = candidate.position().distance_to(target_position);
                    distance + POSITION_RANGE_TOLERANCE_M >= f64::from(minimum_range_m)
                        && distance <= f64::from(maximum_range_m) + POSITION_RANGE_TOLERANCE_M
                }
        })
        .min_by(|left, right| {
            candidate_score(
                *left,
                role,
                target_position,
                preferred_range_m,
                target_facing,
                input.personality.mastery(),
            )
            .total_cmp(&candidate_score(
                *right,
                role,
                target_position,
                preferred_range_m,
                target_facing,
                input.personality.mastery(),
            ))
        })
        .map(NpcSpatialCandidate::position);
    selected.map_or(
        SpatialDestination::NoUsableCandidate,
        SpatialDestination::Selected,
    )
}

fn select_evasion_destination(
    input: &NpcDecisionInput<'_>,
    actor_position: WorldPosition,
    active_danger: TelegraphVisual,
) -> SpatialDestination {
    let generated;
    let candidates = if input.spatial.contains(input.actor, active_danger.caster()) {
        input
            .spatial
            .candidates(input.actor, active_danger.caster())
    } else if input.spatial.allows_generated_candidate_fallback() {
        generated = generated_candidates(actor_position, actor_position, 1, 2, 3);
        &generated
    } else {
        return SpatialDestination::QueryUnavailable;
    };
    let self_faction = actor_faction(input);
    let selected = candidates
        .iter()
        .copied()
        .filter(|candidate| {
            candidate.reachable()
                && candidate.path_distance_m().is_finite()
                && candidate.path_distance_m() >= 0.0
                && !candidate_is_in_telegraph_safety_margin(
                    input,
                    self_faction,
                    candidate.position(),
                )
        })
        .min_by(|left, right| {
            evasion_candidate_score(input, self_faction, *left)
                .total_cmp(&evasion_candidate_score(input, self_faction, *right))
                .then_with(|| {
                    point_inside_telegraph(left.position(), active_danger)
                        .cmp(&point_inside_telegraph(right.position(), active_danger))
                })
        })
        .map(NpcSpatialCandidate::position);
    selected.map_or(
        SpatialDestination::NoUsableCandidate,
        SpatialDestination::Selected,
    )
}

pub(crate) fn point_inside_telegraph(point: WorldPosition, telegraph: TelegraphVisual) -> bool {
    telegraph_contains(telegraph, point)
}

fn actor_faction(input: &NpcDecisionInput<'_>) -> Faction {
    input
        .perception
        .entity(input.actor)
        .expect("NPC decision always includes its own public faction")
        .faction()
}

fn telegraph_is_hostile(
    input: &NpcDecisionInput<'_>,
    actor_faction: Faction,
    telegraph: TelegraphVisual,
) -> bool {
    input
        .perception
        .entity(telegraph.caster())
        .is_some_and(|caster| actor_faction.is_hostile_to(caster.faction()))
}

pub(crate) fn telegraph_can_hit_actor(
    input: &NpcDecisionInput<'_>,
    actor_faction: Faction,
    telegraph: TelegraphVisual,
) -> bool {
    telegraph_is_hostile(input, actor_faction, telegraph)
        && input.line_of_sight.get(telegraph.caster(), input.actor) == Some(LineOfSight::Clear)
}

pub(crate) fn candidate_is_in_telegraph_safety_margin(
    input: &NpcDecisionInput<'_>,
    actor_faction: Faction,
    candidate: WorldPosition,
) -> bool {
    let margin_m = f64::from(input.personality.caution()) / 100.0;
    input.telegraphs.iter().copied().any(|telegraph| {
        telegraph_is_hostile(input, actor_faction, telegraph)
            && (point_inside_telegraph(candidate, telegraph)
                || distance_to_telegraph_boundary(telegraph, candidate) <= margin_m)
    })
}

pub(crate) fn evasion_candidate_score(
    input: &NpcDecisionInput<'_>,
    actor_faction: Faction,
    candidate: NpcSpatialCandidate,
) -> f64 {
    let safety_margin = f64::from(input.personality.caution()) / 100.0;
    let clearance = input
        .telegraphs
        .iter()
        .copied()
        .filter(|telegraph| telegraph_is_hostile(input, actor_faction, *telegraph))
        .map(|telegraph| distance_to_telegraph_boundary(telegraph, candidate.position()))
        .fold(f64::INFINITY, f64::min)
        .min(2.0);
    candidate.path_distance_m() - clearance * safety_margin * 0.25
}

fn generated_candidates(
    actor_position: WorldPosition,
    target_position: WorldPosition,
    minimum_range_m: u16,
    preferred_range_m: u16,
    maximum_range_m: u16,
) -> Vec<NpcSpatialCandidate> {
    let mut radii = vec![minimum_range_m, preferred_range_m, maximum_range_m];
    radii.sort_unstable();
    radii.dedup();
    let mut candidates = Vec::with_capacity(radii.len() * 8);
    for radius in radii {
        for index in 0..8 {
            let angle = f64::from(index) * std::f64::consts::TAU / 8.0;
            let position = WorldPosition::try_new(
                target_position.x() + angle.sin() as f32 * f32::from(radius),
                target_position.y(),
                target_position.z() + angle.cos() as f32 * f32::from(radius),
            )
            .expect("bounded spatial samples remain finite");
            candidates.push(NpcSpatialCandidate::new(
                position,
                true,
                actor_position.distance_to(position),
                LineOfSight::Clear,
            ));
        }
    }
    candidates
}

fn candidate_score(
    candidate: NpcSpatialCandidate,
    role: NpcRole,
    target_position: WorldPosition,
    preferred_range_m: u16,
    target_facing: Option<WorldPosition>,
    mastery: u8,
) -> f64 {
    let position = candidate.position();
    let distance = position.distance_to(target_position);
    let mut score =
        candidate.path_distance_m() * 0.5 + (distance - f64::from(preferred_range_m)).abs() * 1.5;
    if let Some(facing_score) =
        target_facing.and_then(|facing| facing_dot(target_position, position, facing))
    {
        score += (match role {
            NpcRole::Tank => (1.0 - facing_score) * 2.5,
            NpcRole::Melee => (facing_score + 0.15).max(0.0) * 2.5,
            NpcRole::Mage | NpcRole::Enemy => 0.0,
        }) * (0.5 + f64::from(mastery) / 100.0);
    }
    score
}

fn area_skill_expected_hits(
    input: &NpcDecisionInput<'_>,
    skill_id: &str,
    target: EntityId,
) -> usize {
    let Some(skill) = input.content.skill(skill_id) else {
        return 0;
    };
    let Some(targeting) = skill.area_targeting() else {
        return 0;
    };
    let (Some(origin), Some(target_position)) = (
        input.positions.get(&input.actor).copied(),
        input.positions.get(&target).copied(),
    ) else {
        return 0;
    };
    let Some(direction) = horizontal_direction(origin, target_position)
        .or_else(|| input.facings.get(&input.actor).copied())
    else {
        return 0;
    };
    let shape = targeting.shape();
    input
        .target_candidates
        .iter()
        .copied()
        .filter(|candidate| {
            input
                .perception
                .entity(*candidate)
                .is_some_and(|entity| entity.is_alive())
                && input.line_of_sight.get(input.actor, *candidate) == Some(LineOfSight::Clear)
                && input.positions.get(candidate).is_some_and(|position| {
                    area_shape_contains(origin, direction, shape, *position)
                })
        })
        .count()
}

fn horizontal_direction(from: WorldPosition, to: WorldPosition) -> Option<WorldPosition> {
    let dx = to.x() - from.x();
    let dz = to.z() - from.z();
    let length = dx.hypot(dz);
    (length > 0.0001).then(|| {
        WorldPosition::try_new(dx / length, 0.0, dz / length)
            .expect("normalized finite horizontal direction")
    })
}

fn facing_dot(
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

fn valid_hostile_target(
    input: &NpcDecisionInput<'_>,
    self_faction: Faction,
    target: EntityId,
) -> bool {
    input.target_candidates.contains(&target)
        && input
            .perception
            .entity(target)
            .is_some_and(|entity| entity.is_alive() && self_faction.is_hostile_to(entity.faction()))
        && input.positions.contains_key(&target)
}

fn nearest_hostile_target(input: &NpcDecisionInput<'_>, self_faction: Faction) -> Option<EntityId> {
    let actor_position = input.positions.get(&input.actor)?;
    input
        .target_candidates
        .iter()
        .copied()
        .filter(|target| valid_hostile_target(input, self_faction, *target))
        .min_by(|left, right| {
            actor_position
                .distance_to(input.positions[left])
                .total_cmp(&actor_position.distance_to(input.positions[right]))
                .then_with(|| left.cmp(right))
        })
}

fn coordinated_hostile_target(
    input: &NpcDecisionInput<'_>,
    self_faction: Faction,
) -> Option<EntityId> {
    if let PartyOrder::Attack(target) = input.party_order
        && valid_hostile_target(input, self_faction, target)
    {
        return Some(target);
    }
    let preferred = input
        .tank_target
        .filter(|target| valid_hostile_target(input, self_faction, *target));
    let nearest = nearest_hostile_target(input, self_faction);
    let Some(preferred) = preferred else {
        return nearest;
    };
    if input.personality.coordination() >= 50 {
        return Some(preferred);
    }
    let Some(nearest) = nearest else {
        return Some(preferred);
    };
    if nearest == preferred {
        return Some(preferred);
    }
    let Some(actor_position) = input.positions.get(&input.actor) else {
        return Some(preferred);
    };
    let preferred_distance = actor_position.distance_to(input.positions[&preferred]);
    let nearest_distance = actor_position.distance_to(input.positions[&nearest]);
    let coordination_gap_m = f64::from(50 - input.personality.coordination()) * 0.05;
    if nearest_distance + coordination_gap_m < preferred_distance {
        Some(nearest)
    } else {
        Some(preferred)
    }
}

pub(crate) const fn personality_decision_interval_ticks(profile: &NpcPersonalityProfile) -> u64 {
    let inverse_mastery = 100_u64 - profile.mastery() as u64;
    2 + (inverse_mastery * 4 + 50) / 100
}

const fn tank_defense_threshold_basis_points(profile: &NpcPersonalityProfile) -> u64 {
    5000 + profile.caution() as u64 * 30
}

const fn mana_conservation_threshold(profile: &NpcPersonalityProfile, skill_cost: u32) -> u32 {
    let multiplier_percent = 50 + profile.resource_management() as u32;
    (skill_cost * multiplier_percent).div_ceil(100)
}

const fn attack_utility(profile: &NpcPersonalityProfile) -> i32 {
    70 + (profile.aggression() as i32 - 50) / 5
}

const fn approach_utility(profile: &NpcPersonalityProfile) -> i32 {
    50 + (profile.aggression() as i32 - 50) / 10
}

const fn taunt_utility(profile: &NpcPersonalityProfile) -> i32 {
    65 + profile.threat_management() as i32 / 2
}

fn follow_or_idle(
    input: &NpcDecisionInput<'_>,
    assignment: &NpcAssignment,
    reason: &str,
) -> NpcAction {
    if input.role != NpcRole::Enemy
        && let Some(target) = input.follow_target
        && input
            .perception
            .entity(target)
            .is_some_and(|entity| entity.is_alive())
        && input.positions.contains_key(&target)
    {
        action(
            assignment,
            NpcAiState::Follow,
            Some(target),
            None,
            NpcMovementKind::Follow,
            Some(target),
            0,
            reason,
        )
    } else {
        let idle_reason = if input.role == NpcRole::Enemy {
            "戦闘開始または脅威対象を待機"
        } else {
            reason
        };
        empty_action(assignment, NpcAiState::Idle, idle_reason)
    }
}

fn skill_ready(input: &NpcDecisionInput<'_>, skill_id: &str) -> bool {
    input.content.skill(skill_id).is_some_and(|skill| {
        input.combat_status.current_mp() >= skill.mana_cost()
            && input.combat_status.cooldown_remaining_ticks(skill_id) == 0
    })
}

fn ordinary_attack_request(
    input: &NpcDecisionInput<'_>,
    target: EntityId,
    skill_id: &str,
) -> CombatRequest {
    if is_plain_damage_attack(input.content, skill_id) {
        CombatRequest::normal_attack(input.actor, target)
    } else {
        CombatRequest::use_skill(input.actor, target, skill_id)
    }
}

pub(crate) fn is_plain_damage_attack(content: &ContentPack, skill_id: &str) -> bool {
    content.skill(skill_id).is_some_and(|skill| {
        skill.cast_ticks() == 0
            && skill.mana_cost() == 0
            && content.effects_for_skill(skill_id).is_some_and(|effects| {
                !effects.is_empty()
                    && effects
                        .iter()
                        .all(|effect| matches!(effect, EffectDefinition::Damage { .. }))
            })
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn action(
    assignment: &NpcAssignment,
    state: NpcAiState,
    target: Option<EntityId>,
    request: Option<CombatRequest>,
    movement_kind: NpcMovementKind,
    movement_target: Option<EntityId>,
    preferred_range_m: u16,
    reason: &str,
) -> NpcAction {
    let mut action = NpcAction {
        actor: assignment.actor(),
        role: assignment.role(),
        state,
        target,
        request,
        movement: NpcMovementIntent {
            actor: assignment.actor(),
            role: assignment.role(),
            kind: movement_kind,
            target: movement_target,
            preferred_range_m,
            minimum_range_m: 0,
            maximum_range_m: preferred_range_m,
            destination: None,
            avoidance: NpcAvoidanceKind::None,
        },
        reason: reason.to_owned(),
    };
    if movement_kind == NpcMovementKind::Stop {
        action.movement.maximum_range_m = 0;
    }
    action
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn action_with_destination(
    assignment: &NpcAssignment,
    state: NpcAiState,
    target: Option<EntityId>,
    movement_kind: NpcMovementKind,
    movement_target: Option<EntityId>,
    destination: WorldPosition,
    minimum_range_m: u16,
    preferred_range_m: u16,
    maximum_range_m: u16,
    reason: &str,
) -> NpcAction {
    let mut result = action(
        assignment,
        state,
        target,
        None,
        movement_kind,
        movement_target,
        preferred_range_m,
        reason,
    );
    result.movement.minimum_range_m = minimum_range_m;
    result.movement.maximum_range_m = maximum_range_m;
    result.movement.destination = Some(destination);
    result
}

pub(crate) fn empty_action(
    assignment: &NpcAssignment,
    state: NpcAiState,
    reason: &str,
) -> NpcAction {
    NpcAction {
        actor: assignment.actor(),
        role: assignment.role(),
        state,
        target: None,
        request: None,
        movement: NpcMovementIntent {
            actor: assignment.actor(),
            role: assignment.role(),
            kind: NpcMovementKind::Stop,
            target: None,
            preferred_range_m: 0,
            minimum_range_m: 0,
            maximum_range_m: 0,
            destination: None,
            avoidance: NpcAvoidanceKind::None,
        },
        reason: reason.to_owned(),
    }
}

pub(crate) fn idle_or_follow_action(
    assignment: &NpcAssignment,
    follow_target_alive: bool,
) -> NpcAction {
    if assignment.role() != NpcRole::Enemy
        && follow_target_alive
        && let Some(target) = assignment.follow_target()
    {
        action(
            assignment,
            NpcAiState::Follow,
            Some(target),
            None,
            NpcMovementKind::Follow,
            Some(target),
            0,
            "戦闘外はpartyへ追従",
        )
    } else {
        empty_action(
            assignment,
            NpcAiState::Idle,
            if assignment.role() == NpcRole::Enemy {
                "戦闘外は待機"
            } else {
                "追従対象なし"
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Faction, Health, Mana, NpcRole, Simulation};

    #[test]
    fn tank_uses_its_configured_opening_taunt_when_in_position() {
        let content = crate::ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let tank = simulation
            .spawn_entity_with_state(
                Health::new(180, 180),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        let enemy = simulation
            .spawn_entity_with_state(
                Health::new(750, 750),
                Mana::new(0, 0),
                Faction::Enemy,
                WorldPosition::try_new(0.5, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        let perception = simulation.perception_view(tank).unwrap();
        let status = simulation.combat_status(tank).unwrap();
        let positions = simulation
            .world()
            .entities()
            .into_iter()
            .map(|entity| (entity.id(), entity.position()))
            .collect();
        let facings = BTreeMap::new();
        let spatial = NpcSpatialSnapshot::new();
        let telegraphs = Vec::new();
        let ready_telegraphs = BTreeSet::new();
        let mut los = LineOfSightResults::new();
        los.clear(tank, enemy);
        let candidates = [enemy];
        let input = NpcDecisionInput {
            actor: tank,
            role: NpcRole::Tank,
            active_session: true,
            monster_definition_id: None,
            perception: &perception,
            combat_status: &status,
            monster_loadout: None,
            content: &content,
            positions: &positions,
            facings: &facings,
            spatial: &spatial,
            telegraphs: &telegraphs,
            ready_telegraphs: &ready_telegraphs,
            target_candidates: &candidates,
            follow_target: None,
            tank_target: None,
            enemy_threat_target: None,
            opening_taunt_pending: true,
            taunt_required: true,
            defense_status_active: false,
            line_of_sight: &los,
            personality: content.npc_personality_profile("default").unwrap(),
            party_order: PartyOrder::Follow,
        };

        let action = decide_npc_action(&input, content.npc_role(NpcRole::Tank).unwrap());

        assert!(matches!(
            action.request(),
            Some(CombatRequest::UseSkill { target, skill_id, .. })
                if *target == enemy && skill_id == "taunt"
        ));
        assert_eq!(action.state(), NpcAiState::Act);
    }

    #[test]
    fn mastery_changes_position_candidate_choice_and_decision_cadence() {
        let content = crate::ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(0, 0),
                Faction::Ally,
                WorldPosition::try_new(0.0, 0.0, 2.0).unwrap(),
            )
            .unwrap();
        let enemy = simulation
            .spawn_entity_with_state(
                Health::new(750, 750),
                Mana::new(0, 0),
                Faction::Enemy,
                WorldPosition::ZERO,
            )
            .unwrap();
        let perception = simulation.perception_view(actor).unwrap();
        let status = simulation.combat_status(actor).unwrap();
        let positions = simulation
            .world()
            .entities()
            .into_iter()
            .map(|entity| (entity.id(), entity.position()))
            .collect();
        let mut facings = BTreeMap::new();
        facings.insert(enemy, WorldPosition::try_new(0.0, 0.0, 1.0).unwrap());
        let mut spatial = NpcSpatialSnapshot::new();
        let front = WorldPosition::try_new(0.0, 0.0, 1.0).unwrap();
        let back = WorldPosition::try_new(0.0, 0.0, -1.0).unwrap();
        spatial.set_candidates(
            actor,
            enemy,
            vec![
                NpcSpatialCandidate::new(front, true, 1.0, LineOfSight::Clear),
                NpcSpatialCandidate::new(back, true, 7.5, LineOfSight::Clear),
            ],
        );
        let telegraphs = Vec::new();
        let ready_telegraphs = BTreeSet::new();
        let candidates = [enemy];
        let mut los = LineOfSightResults::new();
        los.clear(actor, enemy);
        let role = content.npc_role(NpcRole::Melee).unwrap();

        let choose_position = |personality: &NpcPersonalityProfile| {
            let input = NpcDecisionInput {
                actor,
                role: NpcRole::Melee,
                active_session: true,
                monster_definition_id: None,
                perception: &perception,
                combat_status: &status,
                monster_loadout: None,
                content: &content,
                positions: &positions,
                facings: &facings,
                spatial: &spatial,
                telegraphs: &telegraphs,
                ready_telegraphs: &ready_telegraphs,
                target_candidates: &candidates,
                follow_target: None,
                tank_target: None,
                enemy_threat_target: None,
                opening_taunt_pending: false,
                taunt_required: false,
                defense_status_active: false,
                line_of_sight: &los,
                personality,
                party_order: PartyOrder::Follow,
            };
            decide_npc_action(&input, role)
        };
        let novice = content.npc_personality_profile("careful_novice").unwrap();
        let veteran = content.npc_personality_profile("focused_veteran").unwrap();
        let novice_action = choose_position(novice);
        let veteran_action = choose_position(veteran);
        assert_eq!(
            novice_action.movement().destination(),
            Some(front),
            "novice action: {novice_action:?}"
        );
        assert_eq!(
            veteran_action.movement().destination(),
            Some(back),
            "veteran action: {veteran_action:?}"
        );
        assert_eq!(personality_decision_interval_ticks(novice), 5);
        assert_eq!(personality_decision_interval_ticks(veteran), 2);
    }
}
