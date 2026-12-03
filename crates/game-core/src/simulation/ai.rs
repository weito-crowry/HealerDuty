use std::collections::{BTreeMap, BTreeSet};

use crate::ai::{
    AutonomousSessionError, NPC_DECISION_INTERVAL_TICKS, NpcAction, NpcAiState, NpcAssignment,
    NpcDecisionInput, NpcMovementIntent, NpcMovementKind, NpcRuntime, TelegraphAwareness, action,
    decide_npc_action, empty_action, idle_or_follow_action, personality_decision_interval_ticks,
    point_inside_telegraph,
};
use crate::party::PartyOrder;
use crate::{
    CombatRequest, ContentPack, EntityId, Faction, FieldActorIdentity, FieldActorKind,
    LineOfSightResults, NpcRole, NpcSpatialQuery, NpcSpatialSnapshot,
};

use super::{Simulation, direction_between};

impl Simulation {
    pub fn start_autonomous_combat_session(
        &mut self,
        content: &ContentPack,
        allies: &[EntityId],
        enemies: &[EntityId],
        assignments: &[NpcAssignment],
    ) -> Result<(), AutonomousSessionError> {
        let ally_set = allies.iter().copied().collect::<BTreeSet<_>>();
        let enemy_set = enemies.iter().copied().collect::<BTreeSet<_>>();
        let roster = ally_set.union(&enemy_set).copied().collect::<BTreeSet<_>>();
        let mut assigned = BTreeSet::new();
        for assignment in assignments {
            let actor = assignment.actor();
            if !assigned.insert(actor) {
                return Err(AutonomousSessionError::DuplicateNpc(actor));
            }
            if !roster.contains(&actor) {
                return Err(AutonomousSessionError::NpcNotInSession(actor));
            }
            let Some(role_profile) = content.npc_role(assignment.role()) else {
                return Err(AutonomousSessionError::UnknownRole(assignment.role()));
            };
            let personality_profile_id = assignment
                .personality_profile_id()
                .unwrap_or(role_profile.personality_profile_id());
            if content
                .npc_personality_profile(personality_profile_id)
                .is_none()
            {
                return Err(AutonomousSessionError::UnknownPersonalityProfile(actor));
            }
            let expected_faction = if assignment.role() == NpcRole::Enemy {
                Faction::Enemy
            } else {
                Faction::Ally
            };
            let faction_matches = self
                .world
                .entity(actor)
                .is_some_and(|entity| entity.faction() == expected_faction);
            if !faction_matches
                || (assignment.role() == NpcRole::Enemy && !enemy_set.contains(&actor))
                || (assignment.role() != NpcRole::Enemy && !ally_set.contains(&actor))
            {
                return Err(AutonomousSessionError::RoleFactionMismatch(actor));
            }
            if let Some(follow_target) = assignment.follow_target()
                && (actor == follow_target
                    || !ally_set.contains(&follow_target)
                    || self
                        .world
                        .entity(follow_target)
                        .is_none_or(|entity| !entity.is_alive()))
            {
                return Err(AutonomousSessionError::InvalidFollowTarget(actor));
            }
        }

        self.combat_session
            .start(&self.world, self.tick, allies, enemies)
            .map_err(AutonomousSessionError::Session)?;
        self.party_roster = assignments
            .iter()
            .filter(|assignment| assignment.role() != NpcRole::Enemy)
            .map(NpcAssignment::actor)
            .collect();
        self.active_npc_session_actors = assignments.iter().map(NpcAssignment::actor).collect();
        for assignment in assignments {
            let role = assignment.role();
            let identity = FieldActorIdentity::new(
                if role == NpcRole::Enemy {
                    FieldActorKind::TrainingFixture
                } else {
                    FieldActorKind::PartyMember
                },
                match role {
                    NpcRole::Tank => "tank",
                    NpcRole::Melee => "melee",
                    NpcRole::Mage => "mage",
                    NpcRole::Enemy => "enemy",
                },
                match role {
                    NpcRole::Tank => "Tank",
                    NpcRole::Melee => "近接DPS",
                    NpcRole::Mage => "魔法DPS",
                    NpcRole::Enemy => "敵",
                },
            );
            self.field_actors
                .entry(assignment.actor())
                .and_modify(|registration| {
                    registration.assignment = Some(assignment.clone());
                })
                .or_insert_with(|| super::FieldActorRegistration {
                    identity,
                    assignment: Some(assignment.clone()),
                });
            let preferred_range_m = content
                .npc_role(role)
                .expect("NPC role was validated")
                .preferred_range_m();
            let personality = content
                .npc_personality_profile(
                    assignment.personality_profile_id().unwrap_or(
                        content
                            .npc_role(role)
                            .expect("role was validated")
                            .personality_profile_id(),
                    ),
                )
                .expect("personality profile was validated")
                .clone();
            let action = if role == NpcRole::Enemy {
                empty_action(assignment, NpcAiState::Idle, "戦闘開始時の脅威対象を待機")
            } else {
                idle_or_follow_action(assignment, true)
            };
            self.npc_actors.insert(
                assignment.actor(),
                NpcRuntime {
                    assignment: assignment.clone(),
                    personality,
                    telegraph_awareness: BTreeMap::new(),
                    next_decision_tick: self.tick.saturating_add(1),
                    focus_target: None,
                    opening_taunt_pending: role == NpcRole::Tank,
                    preferred_range_m,
                    action,
                },
            );
        }
        if let Some(tank) = assignments
            .iter()
            .filter(|assignment| assignment.role() == NpcRole::Tank)
            .map(|assignment| assignment.actor())
            .min()
        {
            for &enemy in enemies {
                self.threats.establish_engagement(&self.world, tank, enemy);
            }
            self.refresh_threat_targets();
        }
        self.party_state.set_order(PartyOrder::Attack(
            enemies
                .iter()
                .copied()
                .min()
                .expect("combat session requires a non-empty enemy roster"),
        ));
        Ok(())
    }

    pub fn npc_actions(&self) -> Vec<NpcAction> {
        self.npc_actors
            .values()
            .map(|runtime| runtime.action.clone())
            .collect()
    }

    /// Returns only an NPC's short content profile ID for presentation and acceptance checks.
    pub fn npc_personality_profile_id(&self, actor: EntityId) -> Option<&str> {
        self.npc_actors
            .get(&actor)
            .map(|runtime| runtime.personality.id())
    }

    pub fn npc_movement_intents(&self) -> Vec<NpcMovementIntent> {
        self.npc_actors
            .values()
            .map(|runtime| runtime.action.movement())
            .collect()
    }

    pub fn npc_spatial_queries(&self, content: &ContentPack) -> Vec<NpcSpatialQuery> {
        let Some((allies, enemies)) = self.combat_session.rosters() else {
            return Vec::new();
        };
        let mut queries = Vec::new();
        for runtime in self.npc_actors.values().filter(|runtime| {
            self.active_npc_session_actors
                .contains(&runtime.assignment.actor())
        }) {
            let actor = runtime.assignment.actor();
            let Some(actor_snapshot) = self.world.entity(actor).filter(|entity| entity.is_alive())
            else {
                continue;
            };
            let Some(profile) = content.npc_role(runtime.assignment.role()) else {
                continue;
            };
            let targets = if runtime.assignment.role() == NpcRole::Enemy {
                allies
            } else {
                enemies
            };
            for &target in targets {
                let Some(target_snapshot) = self.world.entity(target).filter(|entity| {
                    entity.is_alive() && actor_snapshot.faction().is_hostile_to(entity.faction())
                }) else {
                    continue;
                };
                let mut candidates = crate::space::sample_npc_destinations(
                    target_snapshot.position(),
                    profile.minimum_range_m(),
                    profile.preferred_range_m(),
                    profile.maximum_range_m(),
                );
                candidates.extend(crate::space::sample_npc_destinations(
                    actor_snapshot.position(),
                    1,
                    2,
                    3,
                ));
                queries.push(NpcSpatialQuery::new(actor, target, candidates));
            }
        }
        queries
    }

    fn refresh_facing_to_threat_targets(&mut self) {
        let directions = self
            .threat_targets
            .iter()
            .filter_map(|(&actor, &target)| {
                let from = self.world.entity(actor)?.position();
                let to = self.world.entity(target)?.position();
                Some((actor, direction_between(from, to)?))
            })
            .collect::<Vec<_>>();
        for (actor, direction) in directions {
            self.facings.insert(actor, direction);
        }
    }

    pub(super) fn decide_npc_actions(
        &mut self,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        spatial: &NpcSpatialSnapshot,
    ) -> Vec<CombatRequest> {
        self.refresh_facing_to_threat_targets();
        let Some((allies, enemies)) = self.combat_session.rosters() else {
            self.restore_npc_following();
            return Vec::new();
        };
        let allies = allies.to_vec();
        let enemies = enemies.to_vec();
        let mut actor_ids = self
            .active_npc_session_actors
            .iter()
            .copied()
            .collect::<Vec<_>>();
        actor_ids.sort_by_key(|actor| {
            let role = self
                .npc_actors
                .get(actor)
                .map(|runtime| runtime.assignment.role())
                .unwrap_or(NpcRole::Enemy);
            (npc_role_order(role), *actor)
        });
        let mut requests = Vec::new();
        let telegraphs = self.telegraph_visuals();

        for actor in actor_ids {
            let Some(mut runtime) = self.npc_actors.get(&actor).cloned() else {
                continue;
            };
            let Some(entity) = self.world.entity(actor) else {
                self.npc_actors.remove(&actor);
                continue;
            };
            if !entity.is_alive() {
                runtime.telegraph_awareness.clear();
                runtime.action = empty_action(
                    &runtime.assignment,
                    NpcAiState::KnockedOut,
                    "戦闘不能のため行動停止",
                );
                self.npc_actors.insert(actor, runtime);
                continue;
            }
            let role = runtime.assignment.role();
            let candidates = if role == NpcRole::Enemy {
                &allies
            } else {
                &enemies
            };
            let old_target = runtime.action.target();
            let target_lost = old_target.is_some_and(|target| {
                candidates.contains(&target)
                    && self
                        .world
                        .entity(target)
                        .is_none_or(|entity| !entity.is_alive())
            });
            let current_enemy_target = if role == NpcRole::Enemy {
                if self.threat_target(actor).is_none() {
                    let actor_position = entity.position();
                    let next_target = allies
                        .iter()
                        .filter_map(|target| {
                            let candidate = self.world.entity(*target)?;
                            candidate.is_alive().then_some((
                                actor_position.distance_to(candidate.position()),
                                *target,
                            ))
                        })
                        .min_by(|(left_distance, left_id), (right_distance, right_id)| {
                            left_distance
                                .total_cmp(right_distance)
                                .then_with(|| left_id.cmp(right_id))
                        })
                        .map(|(_, target)| target);
                    if let Some(target) = next_target {
                        self.threats
                            .establish_engagement(&self.world, actor, target);
                        self.refresh_threat_targets();
                    }
                }
                self.threat_target(actor)
            } else {
                enemies.iter().find_map(|enemy| self.threat_target(*enemy))
            };
            let enemy_target_changed = role == NpcRole::Enemy && current_enemy_target != old_target;
            let tank_target = if role == NpcRole::Tank {
                runtime.focus_target
            } else {
                self.npc_actors
                    .values()
                    .filter(|candidate| candidate.assignment.role() == NpcRole::Tank)
                    .filter_map(|candidate| candidate.focus_target)
                    .find(|target| {
                        enemies.contains(target)
                            && self
                                .world
                                .entity(*target)
                                .is_some_and(|target| target.is_alive())
                    })
            };
            let hostile_telegraphs = telegraphs
                .iter()
                .copied()
                .filter(|telegraph| {
                    self.world
                        .entity(telegraph.caster())
                        .is_some_and(|caster| entity.faction().is_hostile_to(caster.faction()))
                        && line_of_sight.get(telegraph.caster(), actor)
                            == Some(crate::LineOfSight::Clear)
                })
                .collect::<Vec<_>>();
            let active_ids = hostile_telegraphs
                .iter()
                .map(|telegraph| telegraph.id())
                .collect::<BTreeSet<_>>();
            runtime
                .telegraph_awareness
                .retain(|telegraph_id, _| active_ids.contains(telegraph_id));
            for telegraph in &hostile_telegraphs {
                let reaction_delay_ticks =
                    telegraph_reaction_delay_ticks(runtime.personality.reaction_speed());
                let awareness = runtime.telegraph_awareness.entry(telegraph.id()).or_insert(
                    TelegraphAwareness {
                        first_observed_tick: self.tick,
                        reaction_delay_ticks,
                        evade_requested: false,
                        escaped: false,
                    },
                );
                if awareness.evade_requested
                    && !point_inside_telegraph(entity.position(), *telegraph)
                {
                    awareness.escaped = true;
                }
            }
            let ready_telegraphs = runtime
                .telegraph_awareness
                .iter()
                .filter_map(|(&telegraph_id, awareness)| {
                    (self.tick
                        >= awareness
                            .first_observed_tick
                            .saturating_add(awareness.reaction_delay_ticks)
                        || awareness.escaped)
                        .then_some(telegraph_id)
                })
                .collect::<BTreeSet<_>>();
            let endangered = hostile_telegraphs.iter().any(|telegraph| {
                ready_telegraphs.contains(&telegraph.id())
                    && point_inside_telegraph(entity.position(), *telegraph)
            });
            let active_danger_id = hostile_telegraphs
                .iter()
                .find(|telegraph| {
                    ready_telegraphs.contains(&telegraph.id())
                        && point_inside_telegraph(entity.position(), **telegraph)
                })
                .map(|telegraph| telegraph.id());
            let urgent = target_lost || enemy_target_changed || endangered;
            if self.tick < runtime.next_decision_tick && !urgent {
                self.npc_actors.insert(actor, runtime);
                continue;
            }
            let Ok(perception) = self.perception_view(actor) else {
                runtime.action = empty_action(
                    &runtime.assignment,
                    NpcAiState::Wait,
                    "自己の感知情報を待機",
                );
                runtime.next_decision_tick = self.tick.saturating_add(NPC_DECISION_INTERVAL_TICKS);
                self.npc_actors.insert(actor, runtime);
                continue;
            };
            let Some(combat_status) = self.combat_status(actor) else {
                runtime.action = empty_action(
                    &runtime.assignment,
                    NpcAiState::Wait,
                    "自己の戦闘状態を待機",
                );
                self.npc_actors.insert(actor, runtime);
                continue;
            };
            let profile = content
                .npc_role(role)
                .expect("NPC assignment role is validated at session start");
            let positions = self
                .world
                .entities()
                .into_iter()
                .map(|entity| (entity.id(), entity.position()))
                .collect::<BTreeMap<_, _>>();
            let facings = self.facings.clone();
            let taunt_required = role == NpcRole::Tank
                && runtime
                    .focus_target
                    .is_some_and(|enemy| self.threat_target(enemy) != Some(actor));
            let defense_status_active = profile.defense_status().is_some_and(|status_id| {
                perception
                    .self_statuses()
                    .iter()
                    .any(|status| status.id() == status_id)
            });
            let decision = decide_npc_action(
                NpcDecisionInput {
                    actor,
                    role,
                    active_session: true,
                    perception: &perception,
                    combat_status: &combat_status,
                    content,
                    positions: &positions,
                    facings: &facings,
                    spatial,
                    telegraphs: &telegraphs,
                    ready_telegraphs: &ready_telegraphs,
                    target_candidates: candidates,
                    follow_target: runtime.assignment.follow_target(),
                    tank_target,
                    enemy_threat_target: current_enemy_target,
                    opening_taunt_pending: runtime.opening_taunt_pending,
                    taunt_required,
                    defense_status_active,
                    line_of_sight,
                    personality: &runtime.personality,
                    party_order: self.party_state.order(),
                },
                profile,
            );
            if role == NpcRole::Tank {
                runtime.focus_target = decision.target().filter(|target| enemies.contains(target));
            }
            if let (Some(taunt_skill), Some(CombatRequest::UseSkill { skill_id, .. })) =
                (profile.taunt_skill(), decision.request())
                && taunt_skill == skill_id
            {
                runtime.opening_taunt_pending = false;
            }
            if let Some(request) = decision.request() {
                requests.push(request.clone());
            }
            if decision.movement().kind() == NpcMovementKind::Evade
                && let Some(telegraph_id) = active_danger_id
                && let Some(awareness) = runtime.telegraph_awareness.get_mut(&telegraph_id)
            {
                awareness.evade_requested = true;
            }
            runtime.action = decision;
            runtime.next_decision_tick = self
                .tick
                .saturating_add(personality_decision_interval_ticks(&runtime.personality));
            self.npc_actors.insert(actor, runtime);
        }
        requests
    }

    pub(super) fn refresh_npc_actor_states(&mut self) {
        let Some((allies, enemies)) = self.combat_session.rosters() else {
            self.restore_npc_following();
            return;
        };
        let allies = allies.to_vec();
        let enemies = enemies.to_vec();
        let selected_targets = self
            .npc_actors
            .keys()
            .copied()
            .map(|actor| (actor, self.threat_target(actor)))
            .collect::<BTreeMap<_, _>>();
        for runtime in self.npc_actors.values_mut().filter(|runtime| {
            self.active_npc_session_actors
                .contains(&runtime.assignment.actor())
        }) {
            let actor = runtime.assignment.actor();
            if self
                .world
                .entity(actor)
                .is_none_or(|entity| !entity.is_alive())
            {
                runtime.telegraph_awareness.clear();
                runtime.action = empty_action(
                    &runtime.assignment,
                    NpcAiState::KnockedOut,
                    "戦闘不能のため行動停止",
                );
                continue;
            }
            if runtime.assignment.role() == NpcRole::Enemy {
                let target = selected_targets
                    .get(&actor)
                    .copied()
                    .flatten()
                    .filter(|target| {
                        allies.contains(target)
                            && self
                                .world
                                .entity(*target)
                                .is_some_and(|entity| entity.is_alive())
                    });
                if target != runtime.action.target() {
                    runtime.action = if let Some(target) = target {
                        action(
                            &runtime.assignment,
                            NpcAiState::Approach,
                            Some(target),
                            None,
                            NpcMovementKind::Approach,
                            Some(target),
                            runtime.preferred_range_m,
                            "coreの新しい脅威対象へ移動",
                        )
                    } else {
                        empty_action(
                            &runtime.assignment,
                            NpcAiState::Idle,
                            "脅威対象がいないため停止",
                        )
                    };
                    runtime.next_decision_tick = self.tick;
                }
            } else if let Some(target) = runtime.focus_target
                && (!enemies.contains(&target)
                    || self
                        .world
                        .entity(target)
                        .is_none_or(|entity| !entity.is_alive()))
            {
                runtime.focus_target = None;
                runtime.action = empty_action(
                    &runtime.assignment,
                    NpcAiState::Wait,
                    "対象のKO/消失を確認し停止",
                );
                runtime.next_decision_tick = self.tick.saturating_add(1);
            }
        }
    }

    pub(super) fn restore_npc_following(&mut self) {
        if matches!(self.party_state.order(), PartyOrder::Attack(_)) {
            self.party_state.set_order(PartyOrder::Follow);
        }
        let actors = self
            .active_npc_session_actors
            .iter()
            .copied()
            .collect::<Vec<_>>();
        for actor in actors {
            let Some(runtime) = self.npc_actors.get_mut(&actor) else {
                continue;
            };
            runtime.focus_target = None;
            runtime.opening_taunt_pending = false;
            runtime.telegraph_awareness.clear();
            let actor_alive = self
                .world
                .entity(runtime.assignment.actor())
                .is_some_and(|entity| entity.is_alive());
            runtime.action = if !actor_alive {
                empty_action(
                    &runtime.assignment,
                    NpcAiState::KnockedOut,
                    "戦闘不能のため行動停止",
                )
            } else {
                let target_alive = runtime
                    .assignment
                    .follow_target()
                    .and_then(|target| self.world.entity(target))
                    .is_some_and(|target| target.is_alive());
                idle_or_follow_action(&runtime.assignment, target_alive)
            };
            runtime.next_decision_tick = self.tick.saturating_add(NPC_DECISION_INTERVAL_TICKS);
        }
    }
}

fn telegraph_reaction_delay_ticks(reaction_speed: u8) -> u64 {
    (u64::from(100 - reaction_speed) * 20).div_ceil(100)
}

const fn npc_role_order(role: NpcRole) -> u8 {
    match role {
        NpcRole::Tank => 0,
        NpcRole::Melee => 1,
        NpcRole::Mage => 2,
        NpcRole::Enemy => 3,
    }
}
