use std::collections::BTreeMap;

use crate::{
    CombatRequest, CombatSessionError, CombatStatus, ContentPack, EntityId, Faction,
    HealthObservation, LineOfSight, LineOfSightResults, NpcRole, NpcRoleDefinition, PerceptionView,
    WorldPosition,
};

pub const NPC_DECISION_INTERVAL_TICKS: u64 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutonomousSessionError {
    Session(CombatSessionError),
    UnknownRole(NpcRole),
    DuplicateNpc(EntityId),
    NpcNotInSession(EntityId),
    RoleFactionMismatch(EntityId),
    InvalidFollowTarget(EntityId),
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
        }
    }
}

impl std::error::Error for AutonomousSessionError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NpcAiState {
    Follow,
    Idle,
    Approach,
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
            Self::Act => "act",
            Self::Wait => "wait",
            Self::KnockedOut => "knocked_out",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NpcMovementKind {
    Follow,
    Approach,
    Stop,
}

impl NpcMovementKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Follow => "follow",
            Self::Approach => "approach",
            Self::Stop => "stop",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NpcAssignment {
    actor: EntityId,
    role: NpcRole,
    follow_target: Option<EntityId>,
}

impl NpcAssignment {
    pub const fn new(actor: EntityId, role: NpcRole, follow_target: Option<EntityId>) -> Self {
        Self {
            actor,
            role,
            follow_target,
        }
    }

    pub const fn actor(self) -> EntityId {
        self.actor
    }

    pub const fn role(self) -> NpcRole {
        self.role
    }

    pub const fn follow_target(self) -> Option<EntityId> {
        self.follow_target
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NpcMovementIntent {
    actor: EntityId,
    role: NpcRole,
    kind: NpcMovementKind,
    target: Option<EntityId>,
    preferred_range_m: u16,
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
}

#[derive(Clone, Debug, Eq, PartialEq)]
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
}

pub(crate) struct NpcDecisionInput<'a> {
    pub actor: EntityId,
    pub role: NpcRole,
    pub active_session: bool,
    pub perception: &'a PerceptionView,
    pub combat_status: &'a CombatStatus,
    pub content: &'a ContentPack,
    pub positions: &'a BTreeMap<EntityId, WorldPosition>,
    pub target_candidates: &'a [EntityId],
    pub follow_target: Option<EntityId>,
    pub tank_target: Option<EntityId>,
    pub enemy_threat_target: Option<EntityId>,
    pub opening_taunt_pending: bool,
    pub taunt_required: bool,
    pub defense_status_active: bool,
    pub line_of_sight: &'a LineOfSightResults,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NpcRuntime {
    pub assignment: NpcAssignment,
    pub next_decision_tick: u64,
    pub focus_target: Option<EntityId>,
    pub opening_taunt_pending: bool,
    pub preferred_range_m: u16,
    pub action: NpcAction,
}

pub(crate) fn decide_npc_action(
    input: NpcDecisionInput<'_>,
    profile: &NpcRoleDefinition,
) -> NpcAction {
    let assignment = NpcAssignment::new(input.actor, input.role, input.follow_target);
    let Some(self_view) = input.perception.entity(input.actor) else {
        return empty_action(assignment, NpcAiState::Idle, "自己の観測が取得できない");
    };
    if !self_view.is_alive() {
        return empty_action(assignment, NpcAiState::KnockedOut, "戦闘不能");
    }
    if !input.active_session {
        return follow_or_idle(input, assignment, "戦闘開始待ち");
    }

    let target = match input.role {
        NpcRole::Tank => input
            .tank_target
            .filter(|target| valid_hostile_target(&input, self_view.faction(), *target))
            .or_else(|| nearest_hostile_target(&input, self_view.faction())),
        NpcRole::Melee | NpcRole::Mage => input
            .tank_target
            .filter(|target| valid_hostile_target(&input, self_view.faction(), *target)),
        NpcRole::Enemy => input
            .enemy_threat_target
            .filter(|target| valid_hostile_target(&input, self_view.faction(), *target)),
    };
    let Some(target) = target else {
        return follow_or_idle(input, assignment, "tankの攻撃対象を待機");
    };
    let (Some(actor_position), Some(target_position)) = (
        input.positions.get(&input.actor),
        input.positions.get(&target),
    ) else {
        return action(
            assignment,
            NpcAiState::Wait,
            Some(target),
            None,
            NpcMovementKind::Stop,
            None,
            0,
            "位置情報を待機",
        );
    };

    if input.combat_status.cast().is_some() {
        return action(
            assignment,
            NpcAiState::Wait,
            Some(target),
            None,
            NpcMovementKind::Stop,
            None,
            0,
            "詠唱中は停止",
        );
    }
    if input.combat_status.global_cooldown_remaining_ticks() > 0
        || input.combat_status.recovery_remaining_ticks() > 0
    {
        return action(
            assignment,
            NpcAiState::Wait,
            Some(target),
            None,
            NpcMovementKind::Stop,
            None,
            0,
            "GCDまたは硬直の終了待ち",
        );
    }

    let distance = actor_position.distance_to(*target_position);
    let attack = input
        .content
        .skill(profile.attack_skill())
        .expect("role skill references are validated by ContentPack");
    let target_los = input.line_of_sight.get(input.actor, target);
    let los_ready = !attack.requires_line_of_sight() || target_los == Some(LineOfSight::Clear);
    let los_blocked = attack.requires_line_of_sight() && target_los == Some(LineOfSight::Blocked);
    let preferred_range = if los_blocked && input.role == NpcRole::Mage {
        1
    } else {
        profile.preferred_range_m()
    };
    let needs_approach = distance > f64::from(preferred_range)
        || distance > f64::from(attack.range_m())
        || los_blocked;

    let self_hp = match self_view.health() {
        HealthObservation::Exact {
            current_hp,
            maximum_hp,
        } if maximum_hp > 0 => Some((current_hp, maximum_hp)),
        _ => None,
    };
    let mut candidates = Vec::new();

    if input.role == NpcRole::Tank
        && self_hp.is_some_and(|(current, maximum)| {
            u64::from(current) * 10_000 <= u64::from(maximum) * 6_500
        })
        && !input.defense_status_active
        && let Some(skill_id) = profile.defense_skill()
        && skill_ready(&input, skill_id)
    {
        candidates.push(ScoredAction {
            utility: 100,
            tie_break: 0,
            action: action(
                assignment,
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
        && input.combat_status.current_mp() < attack.mana_cost()
        && let Some(skill_id) = profile.mana_restore_skill()
        && skill_ready(&input, skill_id)
    {
        candidates.push(ScoredAction {
            utility: 85,
            tie_break: 1,
            action: action(
                assignment,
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

    let can_act_at_target = !needs_approach && distance <= f64::from(attack.range_m());
    if can_act_at_target && los_ready {
        if input.role == NpcRole::Tank
            && (input.opening_taunt_pending || input.taunt_required)
            && let Some(skill_id) = profile.taunt_skill()
            && skill_ready(&input, skill_id)
        {
            candidates.push(ScoredAction {
                utility: 90,
                tie_break: 2,
                action: action(
                    assignment,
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
        if skill_ready(&input, profile.attack_skill()) {
            candidates.push(ScoredAction {
                utility: 70,
                tie_break: 3,
                action: action(
                    assignment,
                    NpcAiState::Act,
                    Some(target),
                    Some(CombatRequest::use_skill(
                        input.actor,
                        target,
                        profile.attack_skill(),
                    )),
                    NpcMovementKind::Stop,
                    None,
                    0,
                    "対象へ通常skill攻撃",
                ),
            });
        }
    }

    if needs_approach {
        candidates.push(ScoredAction {
            utility: 50,
            tie_break: 4,
            action: action(
                assignment,
                NpcAiState::Approach,
                Some(target),
                None,
                NpcMovementKind::Approach,
                Some(target),
                preferred_range,
                if los_blocked {
                    "射線が遮られたため接近して再取得"
                } else {
                    "skillの希望距離まで接近"
                },
            ),
        });
    }

    if candidates.is_empty() {
        return action(
            assignment,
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

struct ScoredAction {
    utility: i32,
    tie_break: u8,
    action: NpcAction,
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

fn follow_or_idle(
    input: NpcDecisionInput<'_>,
    assignment: NpcAssignment,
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

#[allow(clippy::too_many_arguments)]
pub(crate) fn action(
    assignment: NpcAssignment,
    state: NpcAiState,
    target: Option<EntityId>,
    request: Option<CombatRequest>,
    movement_kind: NpcMovementKind,
    movement_target: Option<EntityId>,
    preferred_range_m: u16,
    reason: &str,
) -> NpcAction {
    NpcAction {
        actor: assignment.actor,
        role: assignment.role,
        state,
        target,
        request,
        movement: NpcMovementIntent {
            actor: assignment.actor,
            role: assignment.role,
            kind: movement_kind,
            target: movement_target,
            preferred_range_m,
        },
        reason: reason.to_owned(),
    }
}

pub(crate) fn empty_action(
    assignment: NpcAssignment,
    state: NpcAiState,
    reason: &str,
) -> NpcAction {
    NpcAction {
        actor: assignment.actor,
        role: assignment.role,
        state,
        target: None,
        request: None,
        movement: NpcMovementIntent {
            actor: assignment.actor,
            role: assignment.role,
            kind: NpcMovementKind::Stop,
            target: None,
            preferred_range_m: 0,
        },
        reason: reason.to_owned(),
    }
}

pub(crate) fn idle_or_follow_action(
    assignment: NpcAssignment,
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
        let mut los = LineOfSightResults::new();
        los.clear(tank, enemy);
        let candidates = [enemy];
        let input = NpcDecisionInput {
            actor: tank,
            role: NpcRole::Tank,
            active_session: true,
            perception: &perception,
            combat_status: &status,
            content: &content,
            positions: &positions,
            target_candidates: &candidates,
            follow_target: None,
            tank_target: None,
            enemy_threat_target: None,
            opening_taunt_pending: true,
            taunt_required: true,
            defense_status_active: false,
            line_of_sight: &los,
        };

        let action = decide_npc_action(input, content.npc_role(NpcRole::Tank).unwrap());

        assert!(matches!(
            action.request(),
            Some(CombatRequest::UseSkill { target, skill_id, .. })
                if *target == enemy && skill_id == "taunt"
        ));
        assert_eq!(action.state(), NpcAiState::Act);
    }
}
