use std::collections::{BTreeMap, BTreeSet};

use crate::ai::{
    NpcAiState, NpcAssignment, NpcMovementKind, NpcRuntime, action_with_destination, empty_action,
    idle_or_follow_action,
};
use crate::party::{
    AutonomousHuntingState, CampRecoveryError, CampRecoverySummary, PartyHuntingMode, PartyOrder,
    PartyOrderError, PartyState,
};
use crate::routine::{
    BuiltinRoutineProvider, PartyContext, PartyDecision, PartyTargetCandidate, RoutineDomain,
    RoutineFailure, RoutineFailureKind, RoutineProvider,
};
use crate::{
    ContentPack, EntityId, Faction, FieldActorIdentity, FieldActorKind, HealthObservation,
    LineOfSight, LineOfSightResults, NpcRole, NpcSpatialSnapshot, WorldPosition,
};

use super::{FieldActorRegistration, Simulation};

impl Simulation {
    pub fn can_return_party_to_camp(&self, content: &ContentPack) -> bool {
        self.camp_recovery_blocking_error(content).is_none()
    }

    pub fn camp_recovery_blocking_error(&self, content: &ContentPack) -> Option<CampRecoveryError> {
        if self.practice_access {
            return Some(CampRecoveryError::PracticeAccess);
        }
        if self.combat_session.rosters().is_some() {
            return Some(CampRecoveryError::ActiveCombat);
        }
        if self.combatants.values().any(|state| state.cast.is_some()) {
            return Some(CampRecoveryError::UnresolvedCast);
        }
        if self.party_roster.is_empty() {
            return Some(CampRecoveryError::NoConfiguredRoster);
        }
        if content.shop("safe_camp").is_none() {
            return Some(CampRecoveryError::MissingSafeCamp);
        }
        let members = self.camp_recovery_member_ids();
        if members.is_empty() {
            return Some(CampRecoveryError::NoConfiguredRoster);
        }
        if !members.iter().any(|actor| {
            self.world
                .entity(*actor)
                .is_some_and(|entity| !entity.is_alive())
        }) {
            return Some(CampRecoveryError::NoKnockedOutMember);
        }
        None
    }

    /// Moves a defeated party to safe camp. KO actors return at 1 HP and 0 MP;
    /// living actors keep their HP/MP. Harmful dispellable statuses are cleared,
    /// and the party rests with autonomous hunting disabled.
    pub fn return_party_to_camp(
        &mut self,
        content: &ContentPack,
    ) -> Result<CampRecoverySummary, CampRecoveryError> {
        if let Some(error) = self.camp_recovery_blocking_error(content) {
            return Err(error);
        }
        let camp = content
            .shop("safe_camp")
            .map(crate::ShopDefinition::position)
            .expect("safe-camp presence was validated");
        let members = self.camp_recovery_member_ids();

        let mut revived_members = 0_u8;
        let mut cleansed_statuses = 0_u16;
        let count = members.len();
        for (index, actor) in members.iter().copied().enumerate() {
            let Some(entity) = self.world.entity(actor) else {
                continue;
            };
            if !entity.is_alive()
                && self
                    .world
                    .health_mut(actor)
                    .is_some_and(|health| health.revive(1))
            {
                if let Some(mana) = self.world.mana_mut(actor) {
                    mana.set_for_revive(0);
                }
                revived_members = revived_members.saturating_add(1);
            }
            let mut internal_effects = Vec::new();
            self.cleanse_statuses(content, actor, actor, u16::MAX, None, &mut internal_effects);
            cleansed_statuses = cleansed_statuses.saturating_add(
                u16::try_from(
                    internal_effects
                        .iter()
                        .filter(|event| {
                            matches!(event, crate::InternalEffectEvent::Cleansed { .. })
                        })
                        .count(),
                )
                .unwrap_or(u16::MAX),
            );
            let column = (index % 3) as f32;
            let row = (index / 3) as f32;
            let x = camp.x() + (column - ((count.min(3) as f32 - 1.0) / 2.0)) * 0.9;
            let z = camp.z() + 1.0 + row * 0.9;
            let position = WorldPosition::try_new(x, camp.y(), z)
                .expect("validated safe-camp position remains finite");
            self.world.set_position(actor, position);
        }
        self.party_state.set_order(PartyOrder::Rest);
        self.party_state
            .set_hunting_mode(PartyHuntingMode::Camp, Some(camp));
        self.party_state.set_autonomous_hunting(
            false,
            AutonomousHuntingState::Idle,
            "camp救援後はRest。明示的な再開指示を待機",
            self.tick,
        );
        self.field_aggro_grace_until_tick = self.tick.saturating_add(80);
        self.field_aggro_requires_clear = true;
        self.refresh_noncombat_party_actions();
        Ok(CampRecoverySummary {
            moved_members: u8::try_from(members.len()).unwrap_or(u8::MAX),
            revived_members,
            cleansed_statuses,
        })
    }

    fn camp_recovery_member_ids(&self) -> BTreeSet<EntityId> {
        let mut members = self.party_roster.clone();
        for actor in &self.party_roster {
            if let Some(target) = self
                .npc_actors
                .get(actor)
                .and_then(|runtime| runtime.assignment.follow_target())
            {
                members.insert(target);
            }
        }
        members
    }

    pub fn configure_npc_roster(
        &mut self,
        content: &ContentPack,
        assignments: &[NpcAssignment],
    ) -> Result<(), PartyOrderError> {
        if self.combat_session.rosters().is_some() {
            return Err(PartyOrderError::RosterDuringCombat);
        }
        if assignments.is_empty() {
            return Err(PartyOrderError::NoConfiguredRoster);
        }
        let mut assigned = BTreeSet::new();
        for assignment in assignments {
            let actor = assignment.actor();
            if !assigned.insert(actor) || self.world.entity(actor).is_none() {
                return Err(PartyOrderError::NoConfiguredRoster);
            }
            if content.npc_role(assignment.role()).is_none() {
                return Err(PartyOrderError::NoConfiguredRoster);
            }
            let role_profile = content
                .npc_role(assignment.role())
                .expect("NPC role was just validated");
            let personality_profile_id = assignment
                .personality_profile_id()
                .unwrap_or(role_profile.personality_profile_id());
            if content
                .npc_personality_profile(personality_profile_id)
                .is_none()
            {
                return Err(PartyOrderError::UnknownPersonalityProfile(actor));
            }
            let expected_faction = if assignment.role() == NpcRole::Enemy {
                Faction::Enemy
            } else {
                Faction::Ally
            };
            if self
                .world
                .entity(actor)
                .is_none_or(|entity| entity.faction() != expected_faction)
            {
                return Err(PartyOrderError::NoConfiguredRoster);
            }
            if let Some(follow_target) = assignment.follow_target()
                && (actor == follow_target
                    || self.world.entity(follow_target).is_none_or(|entity| {
                        !entity.is_alive() || entity.faction() != Faction::Ally
                    }))
            {
                return Err(PartyOrderError::NoConfiguredRoster);
            }
        }

        self.party_roster = assignments
            .iter()
            .filter(|assignment| assignment.role() != NpcRole::Enemy)
            .map(NpcAssignment::actor)
            .collect();
        for assignment in assignments {
            let role = assignment.role();
            let profile = content.npc_role(role).expect("roster role was validated");
            let personality_profile_id = assignment
                .personality_profile_id()
                .unwrap_or(profile.personality_profile_id());
            let alive = self
                .world
                .entity(assignment.actor())
                .is_some_and(|entity| entity.is_alive());
            let registration = self
                .field_actors
                .entry(assignment.actor())
                .or_insert_with(|| FieldActorRegistration {
                    identity: FieldActorIdentity::new(
                        if role == NpcRole::Enemy {
                            FieldActorKind::TrainingFixture
                        } else {
                            FieldActorKind::PartyMember
                        },
                        role_id(role),
                        role_display_name(role),
                    ),
                    assignment: None,
                });
            registration.assignment = Some(assignment.clone());
            self.npc_actors.insert(
                assignment.actor(),
                NpcRuntime {
                    assignment: assignment.clone(),
                    personality: content
                        .npc_personality_profile(personality_profile_id)
                        .expect("personality profile was validated")
                        .clone(),
                    telegraph_awareness: BTreeMap::new(),
                    next_decision_tick: self.tick,
                    last_target_los_target: None,
                    last_target_los: None,
                    focus_target: None,
                    opening_taunt_pending: false,
                    preferred_range_m: profile.preferred_range_m(),
                    action: if !alive {
                        empty_action(assignment, NpcAiState::KnockedOut, "戦闘不能")
                    } else if role == NpcRole::Enemy {
                        empty_action(assignment, NpcAiState::Idle, "戦闘外は待機")
                    } else {
                        idle_or_follow_action(assignment, alive)
                    },
                },
            );
        }
        self.party_state = PartyState::default();
        self.refresh_noncombat_party_actions();
        Ok(())
    }

    pub fn set_party_order(
        &mut self,
        content: &ContentPack,
        order: PartyOrder,
    ) -> Result<(), PartyOrderError> {
        if self.party_roster.is_empty() {
            return Err(PartyOrderError::NoConfiguredRoster);
        }
        if order == PartyOrder::Rest && self.combat_session.rosters().is_some() {
            return Err(PartyOrderError::RestDuringCombat);
        }
        match order {
            PartyOrder::Attack(target) => self.order_attack(content, target)?,
            PartyOrder::Retreat => {
                self.party_state.set_order(PartyOrder::Retreat);
                self.field_aggro_grace_until_tick = self.tick.saturating_add(80);
                self.field_aggro_requires_clear = true;
                self.party_state.set_autonomous_hunting(
                    false,
                    AutonomousHuntingState::Return,
                    "撤退中は新規pullを停止",
                    self.tick,
                );
                if self.combat_session.rosters().is_some() && !self.request_combat_retreat() {
                    return Err(PartyOrderError::NoConfiguredRoster);
                }
            }
            _ => {
                self.party_state.set_order(order);
                if matches!(order, PartyOrder::Wait | PartyOrder::Rest) {
                    self.party_state.set_autonomous_hunting(
                        false,
                        AutonomousHuntingState::Idle,
                        "明示的な待機/休憩中は新規pullを停止",
                        self.tick,
                    );
                } else if self.party_state.autonomous_hunting_enabled() {
                    self.party_state.set_hunting_progress(
                        AutonomousHuntingState::Search,
                        None,
                        "指示後に次の狩り対象を検索",
                        self.tick,
                    );
                }
            }
        }
        if let PartyOrder::Attack(target) = order
            && self.party_state.autonomous_hunting_enabled()
        {
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Fight,
                Some(target),
                "明示Attackの戦闘中",
                self.tick,
            );
        }
        if self.combat_session.rosters().is_none() {
            self.refresh_noncombat_party_actions();
        }
        Ok(())
    }

    fn order_attack(
        &mut self,
        content: &ContentPack,
        target: EntityId,
    ) -> Result<(), PartyOrderError> {
        let target_is_enemy = self
            .world
            .entity(target)
            .is_some_and(|entity| entity.is_alive() && entity.faction() == Faction::Enemy);
        if !target_is_enemy {
            return Err(PartyOrderError::InvalidTarget(target));
        }
        if let Some((allies, enemies)) = self.combat_session.rosters() {
            if !enemies.contains(&target) {
                return Err(PartyOrderError::TargetNotInActiveCombat(target));
            }
            let allies = allies.to_vec();
            for runtime in self.npc_actors.values_mut() {
                if runtime.assignment.role() != NpcRole::Enemy
                    && allies.contains(&runtime.assignment.actor())
                {
                    runtime.focus_target = Some(target);
                    runtime.next_decision_tick = self.tick;
                }
            }
            self.party_state.set_order(PartyOrder::Attack(target));
            return Ok(());
        }

        let Some(enemy_assignment) = self
            .field_actors
            .get(&target)
            .and_then(|registration| registration.assignment.as_ref())
            .filter(|assignment| assignment.role() == NpcRole::Enemy)
            .cloned()
        else {
            return Err(PartyOrderError::InvalidTarget(target));
        };

        let mut allies = BTreeSet::new();
        let mut assignments = Vec::new();
        for actor in &self.party_roster {
            let Some(assignment) = self
                .field_actors
                .get(actor)
                .and_then(|registration| registration.assignment.as_ref())
            else {
                continue;
            };
            allies.insert(assignment.actor());
            if let Some(follow_target) = assignment.follow_target()
                && self.world.entity(follow_target).is_some()
            {
                allies.insert(follow_target);
            }
            assignments.push(assignment.clone());
        }
        assignments.push(enemy_assignment);
        if allies.is_empty() {
            return Err(PartyOrderError::NoConfiguredRoster);
        }
        let allies = allies.into_iter().collect::<Vec<_>>();
        self.start_autonomous_combat_session(content, &allies, &[target], &assignments)
            .map_err(PartyOrderError::CombatStart)?;
        self.party_state.set_order(PartyOrder::Attack(target));
        Ok(())
    }

    pub fn set_party_hunting_mode(
        &mut self,
        mode: PartyHuntingMode,
    ) -> Result<(), PartyOrderError> {
        let anchor = if mode == PartyHuntingMode::Camp {
            let player = self
                .party_roster
                .iter()
                .filter_map(|actor| self.npc_actors.get(actor))
                .filter_map(|runtime| runtime.assignment.follow_target())
                .min()
                .ok_or(PartyOrderError::NoPlayer)?;
            Some(
                self.world
                    .entity(player)
                    .filter(|entity| entity.is_alive())
                    .ok_or(PartyOrderError::NoPlayer)?
                    .position(),
            )
        } else {
            None
        };
        self.party_state.set_hunting_mode(mode, anchor);
        self.refresh_noncombat_party_actions();
        Ok(())
    }

    pub const fn party_order(&self) -> PartyOrder {
        self.party_state.order()
    }

    pub const fn party_hunting_mode(&self) -> PartyHuntingMode {
        self.party_state.hunting_mode()
    }

    pub fn set_autonomous_hunting_enabled(&mut self, enabled: bool) -> Result<(), PartyOrderError> {
        if self.party_roster.is_empty() {
            return Err(PartyOrderError::NoConfiguredRoster);
        }
        if enabled && self.combat_session.rosters().is_some() {
            self.party_state.set_autonomous_hunting(
                true,
                AutonomousHuntingState::Fight,
                "現在の戦闘終了後に狩りを継続",
                self.tick,
            );
        } else if enabled {
            if matches!(
                self.party_state.order(),
                PartyOrder::Wait | PartyOrder::Rest | PartyOrder::Retreat
            ) {
                self.party_state.set_autonomous_hunting(
                    true,
                    AutonomousHuntingState::Idle,
                    "明示的な待機/休憩/撤退中は開始待ち",
                    self.tick,
                );
            } else {
                self.party_state.set_autonomous_hunting(
                    true,
                    AutonomousHuntingState::Search,
                    "近くの到達可能な敵を検索",
                    self.tick,
                );
            }
        } else {
            if self.party_state.autonomous_hunting_state() == AutonomousHuntingState::Recover {
                self.party_state.set_order(PartyOrder::Follow);
            }
            self.party_state.set_autonomous_hunting(
                false,
                AutonomousHuntingState::Idle,
                "自律狩り停止中",
                self.tick,
            );
        }
        self.refresh_noncombat_party_actions();
        Ok(())
    }

    pub const fn autonomous_hunting_enabled(&self) -> bool {
        self.party_state.autonomous_hunting_enabled()
    }

    pub const fn autonomous_hunting_state(&self) -> AutonomousHuntingState {
        self.party_state.autonomous_hunting_state()
    }

    pub const fn autonomous_hunting_target(&self) -> Option<EntityId> {
        self.party_state.autonomous_hunting_target()
    }

    pub fn autonomous_hunting_reason(&self) -> &str {
        self.party_state.autonomous_hunting_reason()
    }

    pub(super) fn advance_autonomous_hunting(
        &mut self,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        spatial: &NpcSpatialSnapshot,
        provider: &mut dyn RoutineProvider,
        routine_failures: &mut Vec<RoutineFailure>,
    ) {
        if self.combat_session.rosters().is_some() {
            if self.party_state.autonomous_hunting_enabled() {
                let target = match self.party_state.order() {
                    PartyOrder::Attack(target) => Some(target),
                    _ => self
                        .combat_session
                        .rosters()
                        .and_then(|(_, enemies)| enemies.first().copied()),
                };
                self.party_state.set_hunting_progress(
                    AutonomousHuntingState::Fight,
                    target,
                    "戦闘中は既存NPC AIと明示指示を継続",
                    self.tick,
                );
            }
            return;
        }

        if let Some(report) = self.combat_session.report()
            && report.ended_at_tick() > self.party_state.last_hunt_report_end_tick()
        {
            let ended_at = report.ended_at_tick();
            let outcome = report.outcome();
            self.party_state.note_hunt_report(ended_at);
            if self.party_state.autonomous_hunting_enabled() {
                match outcome {
                    crate::CombatOutcome::Victory => {
                        if self.party_has_knocked_out_member() {
                            self.party_state.set_hunting_progress(
                                AutonomousHuntingState::Idle,
                                None,
                                "戦闘不能の味方がいるため待機。playerの蘇生を待機",
                                self.tick.saturating_add(20),
                            );
                        } else if self.hunting_needs_recovery(true) {
                            self.party_state.set_order(PartyOrder::Rest);
                            self.party_state.set_hunting_progress(
                                AutonomousHuntingState::Recover,
                                None,
                                "HP/MP低下を確認。戦闘外の休憩回復を開始",
                                self.tick,
                            );
                        } else {
                            self.party_state.set_order(PartyOrder::Follow);
                            self.party_state.set_hunting_progress(
                                AutonomousHuntingState::Search,
                                None,
                                "勝利。次の到達可能な敵を検索",
                                self.tick.saturating_add(10),
                            );
                        }
                    }
                    crate::CombatOutcome::Defeat => {
                        self.party_state.set_autonomous_hunting(
                            false,
                            AutonomousHuntingState::Idle,
                            "敗北したため自律狩りを停止",
                            self.tick,
                        );
                    }
                    crate::CombatOutcome::Retreat | crate::CombatOutcome::Interrupted => {
                        self.party_state.set_autonomous_hunting(
                            false,
                            AutonomousHuntingState::Return,
                            if outcome == crate::CombatOutcome::Retreat {
                                "撤退後は敵の帰還と再索敵条件を待機"
                            } else {
                                "戦闘中断のため自律狩りを停止"
                            },
                            self.tick,
                        );
                    }
                }
            }
        }

        if self.party_state.autonomous_hunting_state() == AutonomousHuntingState::Return {
            let returning = self
                .field_spawns
                .values()
                .any(|spawn| spawn.active.values().any(|active| active.returning_home));
            if !returning && self.tick >= self.field_aggro_grace_until_tick {
                self.party_state.set_hunting_progress(
                    AutonomousHuntingState::Idle,
                    None,
                    "撤退後の帰還を完了",
                    self.tick,
                );
            }
            return;
        }
        if !self.party_state.autonomous_hunting_enabled() {
            return;
        }

        if self.party_has_knocked_out_member() {
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Idle,
                None,
                "戦闘不能の味方がいるため新規pullを停止。playerの蘇生を待機",
                self.tick.saturating_add(20),
            );
            return;
        }

        if self.party_state.autonomous_hunting_state() == AutonomousHuntingState::Recover {
            if self.hunting_recovery_complete() {
                self.party_state.set_order(PartyOrder::Follow);
                self.party_state.set_hunting_progress(
                    AutonomousHuntingState::Search,
                    None,
                    "休憩完了。次の敵を検索",
                    self.tick.saturating_add(10),
                );
            }
            return;
        }

        if matches!(
            self.party_state.order(),
            PartyOrder::Wait | PartyOrder::Rest | PartyOrder::Retreat
        ) {
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Idle,
                None,
                "明示的な待機/休憩/撤退中は新規pullを停止",
                self.tick.saturating_add(20),
            );
            return;
        }

        if self.party_state.autonomous_hunting_state() == AutonomousHuntingState::Idle {
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Search,
                None,
                "狩りを再開できる状態。近くの敵を検索",
                self.tick.saturating_add(1),
            );
            return;
        }

        if self.hunting_needs_recovery(true) {
            self.party_state.set_order(PartyOrder::Rest);
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Recover,
                None,
                "回復閾値に到達。戦闘外の休憩回復を開始",
                self.tick,
            );
            return;
        }
        if self.tick < self.party_state.next_hunt_search_tick() {
            return;
        }

        let tank = self
            .party_roster
            .iter()
            .find(|actor| {
                self.npc_actors.get(actor).is_some_and(|runtime| {
                    runtime.assignment.role() == NpcRole::Tank
                        && self
                            .world
                            .entity(**actor)
                            .is_some_and(|entity| entity.is_alive())
                })
            })
            .copied()
            .or_else(|| {
                self.party_roster.iter().copied().find(|actor| {
                    self.world
                        .entity(*actor)
                        .is_some_and(|entity| entity.is_alive())
                })
            });
        let Some(tank) = tank else {
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Idle,
                None,
                "tankを含む生存party actorがいないため待機",
                self.tick.saturating_add(20),
            );
            return;
        };
        let player = self
            .npc_actors
            .get(&tank)
            .and_then(|runtime| runtime.assignment.follow_target());
        let player_position = player.and_then(|player| {
            self.world
                .entity(player)
                .filter(|entity| entity.is_alive())
                .map(|entity| entity.position())
        });
        let anchor = if self.party_state.hunting_mode() == PartyHuntingMode::Camp {
            self.party_state.camp_anchor().or(player_position)
        } else {
            player_position
        };
        let Some(anchor) = anchor else {
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Idle,
                None,
                "狩りの基準位置を確認できないため待機",
                self.tick.saturating_add(20),
            );
            return;
        };
        let search_radius = if self.party_state.hunting_mode() == PartyHuntingMode::Camp {
            12.0
        } else {
            16.0
        };
        let mut candidates = Vec::new();
        for spawn in self.field_spawns.values() {
            for (&enemy, active) in &spawn.active {
                let Some(monster) = content.monster(&active.monster_id) else {
                    continue;
                };
                let Some(behavior) = monster.behavior() else {
                    continue;
                };
                let Some(entity) = self.world.entity(enemy).filter(|entity| entity.is_alive())
                else {
                    continue;
                };
                let distance = entity.position().distance_to(anchor);
                if distance > search_radius
                    || line_of_sight.get(tank, enemy) != Some(LineOfSight::Clear)
                    || !spatial.contains(tank, enemy)
                    || !spatial.candidates(tank, enemy).iter().any(|candidate| {
                        candidate.reachable() && candidate.line_of_sight() == LineOfSight::Clear
                    })
                {
                    continue;
                }
                let nearby_danger = spawn
                    .active
                    .iter()
                    .filter(|(other, other_active)| {
                        if **other == enemy || other_active.knocked_out_at.is_some() {
                            return false;
                        }
                        self.world.entity(**other).is_some_and(|other_entity| {
                            other_entity.is_alive()
                                && other_entity.position().distance_to(entity.position()) <= 4.0
                        })
                    })
                    .count();
                let _ = behavior;
                candidates.push((nearby_danger, distance, enemy));
            }
        }
        candidates.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| left.1.total_cmp(&right.1))
                .then_with(|| left.2.cmp(&right.2))
        });
        if candidates.is_empty() {
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Search,
                None,
                "索敵範囲に到達可能な敵がいないため待機",
                self.tick.saturating_add(20),
            );
            return;
        }

        let context = PartyContext::new(
            tank,
            self.tick,
            self.party_state.autonomous_hunting_state(),
            self.party_state.order(),
            self.party_state.hunting_mode(),
            candidates
                .iter()
                .enumerate()
                .map(|(index, (_, distance, target))| {
                    PartyTargetCandidate::new(tank, self.tick, *target, index, *distance)
                })
                .collect(),
        );
        let provider_decision = match provider.decide_party(&context) {
            Ok(decision) => decision,
            Err(_) => {
                routine_failures.push(RoutineFailure::new(
                    Some(tank),
                    self.tick,
                    RoutineDomain::Party,
                    RoutineFailureKind::ProviderError,
                ));
                let mut builtin = BuiltinRoutineProvider;
                builtin
                    .decide_party(&context)
                    .expect("builtin party selection is infallible")
            }
        };
        let target = match provider_decision {
            PartyDecision::StartEncounter { candidate } => context
                .candidates()
                .iter()
                .find(|option| {
                    option.id() == candidate
                        && candidate.is_party_target()
                        && candidate.actor() == tank
                        && candidate.tick() == self.tick
                        && candidate.target() == option.target()
                })
                .map(|candidate| candidate.target())
                .or_else(|| {
                    routine_failures.push(RoutineFailure::new(
                        Some(tank),
                        self.tick,
                        RoutineDomain::Party,
                        RoutineFailureKind::InvalidDecision,
                    ));
                    context
                        .candidates()
                        .first()
                        .map(|candidate| candidate.target())
                }),
            PartyDecision::Wait => None,
            PartyDecision::Rest
            | PartyDecision::ResumeSearch
            | PartyDecision::Retreat
            | PartyDecision::Follow => {
                routine_failures.push(RoutineFailure::new(
                    Some(tank),
                    self.tick,
                    RoutineDomain::Party,
                    RoutineFailureKind::InvalidDecision,
                ));
                context
                    .candidates()
                    .first()
                    .map(|candidate| candidate.target())
            }
        };
        if let Some(target) = target {
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Pull,
                Some(target),
                "tankが近距離・LOS・到達可能性から対象を選択",
                self.tick.saturating_add(20),
            );
            if self.start_field_encounter(content, target) {
                self.party_state.set_hunting_progress(
                    AutonomousHuntingState::Fight,
                    Some(target),
                    "tank主導でpull。player操作と既存NPC戦闘AIを継続",
                    self.tick,
                );
            } else {
                self.party_state.set_hunting_progress(
                    AutonomousHuntingState::Search,
                    None,
                    "pull開始に失敗。短い再試行待ち",
                    self.tick.saturating_add(20),
                );
            }
        } else {
            self.party_state.set_hunting_progress(
                AutonomousHuntingState::Search,
                None,
                "party providerが次のpullを保留",
                self.tick.saturating_add(20),
            );
        }
    }

    fn party_has_knocked_out_member(&self) -> bool {
        self.party_members().iter().any(|actor| {
            self.world
                .entity(*actor)
                .is_none_or(|entity| !entity.is_alive())
        })
    }

    fn party_members(&self) -> BTreeSet<EntityId> {
        let mut members = self.party_roster.clone();
        for actor in &self.party_roster {
            if let Some(target) = self
                .npc_actors
                .get(actor)
                .and_then(|runtime| runtime.assignment.follow_target())
            {
                members.insert(target);
            }
        }
        members
    }

    fn tank_for_hunting(&self) -> Option<EntityId> {
        self.party_roster
            .iter()
            .find(|actor| {
                self.npc_actors
                    .get(actor)
                    .is_some_and(|runtime| runtime.assignment.role() == NpcRole::Tank)
            })
            .copied()
            .or_else(|| self.party_roster.iter().copied().next())
    }

    fn hunting_needs_recovery(&self, enter: bool) -> bool {
        let Some(tank) = self.tank_for_hunting() else {
            return false;
        };
        let caution = self
            .npc_actors
            .get(&tank)
            .map_or(50, |runtime| runtime.personality.caution());
        let resource = self
            .npc_actors
            .get(&tank)
            .map_or(50, |runtime| runtime.personality.resource_management());
        let hp_threshold = if enter {
            3500 + u64::from(caution) * 20
        } else {
            8500 + u64::from(caution) * 5
        };
        let mp_threshold = if enter {
            3000 + u64::from(resource) * 30
        } else {
            8000 + u64::from(resource) * 10
        };
        let Some(tank_entity) = self.world.entity(tank) else {
            return true;
        };
        let tank_hp_low = u64::from(tank_entity.current_hp()) * 10_000
            < u64::from(tank_entity.maximum_hp()) * hp_threshold;
        let tank_mp_low = tank_entity.mana().maximum_mp() > 0
            && u64::from(tank_entity.mana().current_mp()) * 10_000
                < u64::from(tank_entity.mana().maximum_mp()) * mp_threshold;
        if tank_hp_low || tank_mp_low {
            return true;
        }
        let Ok(view) = self.perception_view(tank) else {
            return false;
        };
        self.party_members().iter().any(|actor| {
            if *actor == tank {
                return false;
            }
            view.entity(*actor)
                .is_some_and(|entity| match entity.health() {
                    HealthObservation::Exact {
                        current_hp,
                        maximum_hp,
                    } => u64::from(current_hp) * 10_000 < u64::from(maximum_hp) * hp_threshold,
                    HealthObservation::Percentage { rounded_percent } => {
                        u64::from(rounded_percent) * 100 < hp_threshold
                    }
                    HealthObservation::Qualitative(crate::HealthCondition::Critical) => true,
                    HealthObservation::Qualitative(crate::HealthCondition::Wounded) => {
                        caution >= 65
                    }
                    HealthObservation::Qualitative(crate::HealthCondition::Healthy) => false,
                })
        })
    }

    fn hunting_recovery_complete(&self) -> bool {
        let Some(tank) = self.tank_for_hunting() else {
            return false;
        };
        let Some(tank_entity) = self.world.entity(tank) else {
            return false;
        };
        let caution = self
            .npc_actors
            .get(&tank)
            .map_or(50, |runtime| runtime.personality.caution());
        let resource = self
            .npc_actors
            .get(&tank)
            .map_or(50, |runtime| runtime.personality.resource_management());
        let hp_threshold = 8500 + u64::from(caution) * 5;
        let mp_threshold = 8000 + u64::from(resource) * 10;
        if u64::from(tank_entity.current_hp()) * 10_000
            < u64::from(tank_entity.maximum_hp()) * hp_threshold
            || (tank_entity.mana().maximum_mp() > 0
                && u64::from(tank_entity.mana().current_mp()) * 10_000
                    < u64::from(tank_entity.mana().maximum_mp()) * mp_threshold)
        {
            return false;
        }
        let Ok(view) = self.perception_view(tank) else {
            return false;
        };
        self.party_members().iter().all(|actor| {
            if *actor == tank {
                return true;
            }
            view.entity(*actor)
                .is_some_and(|entity| match entity.health() {
                    HealthObservation::Exact {
                        current_hp,
                        maximum_hp,
                    } => u64::from(current_hp) * 10_000 >= u64::from(maximum_hp) * hp_threshold,
                    HealthObservation::Percentage { rounded_percent } => {
                        u64::from(rounded_percent) * 100 >= hp_threshold
                    }
                    HealthObservation::Qualitative(crate::HealthCondition::Healthy) => true,
                    HealthObservation::Qualitative(
                        crate::HealthCondition::Wounded | crate::HealthCondition::Critical,
                    ) => false,
                })
        })
    }

    pub(super) fn process_party_rest_tick(&mut self) {
        if self.party_state.order() != PartyOrder::Rest || self.combat_session.rosters().is_some() {
            return;
        }
        let mut members = BTreeSet::new();
        for actor in &self.party_roster {
            members.insert(*actor);
            let Some(runtime) = self.npc_actors.get(actor) else {
                continue;
            };
            if let Some(target) = runtime.assignment.follow_target() {
                members.insert(target);
            }
        }
        for actor in members {
            let Some(entity) = self.world.entity(actor) else {
                continue;
            };
            if !entity.is_alive() {
                self.party_state.discard_rest_remainders(actor);
                continue;
            }
            let (hp_amount, mp_amount) =
                self.party_state
                    .rest_tick(actor, entity.maximum_hp(), entity.mana().maximum_mp());
            if let Some(health) = self.world.health_mut(actor) {
                health.heal(hp_amount);
            }
            if let Some(mana) = self.world.mana_mut(actor) {
                mana.restore(mp_amount);
            }
        }
    }

    pub(super) fn refresh_noncombat_party_actions(&mut self) {
        if self.combat_session.rosters().is_none() {
            self.refresh_party_order_actions();
        }
    }

    fn refresh_party_order_actions(&mut self) {
        let order = self.party_state.order();
        let hunting_mode = self.party_state.hunting_mode();
        let camp_anchor = self.party_state.camp_anchor();
        let player = self
            .party_roster
            .iter()
            .filter_map(|actor| self.npc_actors.get(actor))
            .filter_map(|runtime| runtime.assignment.follow_target())
            .min();
        let player_position =
            player.and_then(|player| self.world.entity(player).map(|e| e.position()));
        let actors = self.party_roster.iter().copied().collect::<Vec<_>>();
        for actor in actors {
            let Some(mut runtime) = self.npc_actors.get(&actor).cloned() else {
                continue;
            };
            let alive = self
                .world
                .entity(actor)
                .is_some_and(|entity| entity.is_alive());
            if !alive {
                runtime.action = empty_action(
                    &runtime.assignment,
                    NpcAiState::KnockedOut,
                    "戦闘不能のため行動停止",
                );
                self.npc_actors.insert(actor, runtime);
                continue;
            }
            if runtime.assignment.role() == NpcRole::Enemy {
                runtime.action =
                    empty_action(&runtime.assignment, NpcAiState::Idle, "戦闘外は待機");
                self.npc_actors.insert(actor, runtime);
                continue;
            }
            runtime.action = match order {
                PartyOrder::Wait => empty_action(
                    &runtime.assignment,
                    NpcAiState::Wait,
                    "現在位置の近辺で待機",
                ),
                PartyOrder::Rest => empty_action(
                    &runtime.assignment,
                    NpcAiState::Wait,
                    "戦闘外で休憩しHP/MPを回復",
                ),
                PartyOrder::Gather => {
                    if let (Some(player), Some(anchor)) = (player, player_position) {
                        let (offset_x, offset_z) = formation_offset(runtime.assignment.role());
                        let destination = offset_position(anchor, offset_x, offset_z);
                        action_with_destination(
                            &runtime.assignment,
                            NpcAiState::Approach,
                            Some(player),
                            NpcMovementKind::Reposition,
                            Some(player),
                            destination,
                            0,
                            0,
                            0,
                            "player近辺へ集合",
                        )
                    } else {
                        empty_action(
                            &runtime.assignment,
                            NpcAiState::Wait,
                            "集合先のplayerを待機",
                        )
                    }
                }
                PartyOrder::Follow | PartyOrder::Retreat | PartyOrder::Attack(_) => {
                    if hunting_mode == PartyHuntingMode::Camp
                        && let (Some(player), Some(anchor)) = (player, camp_anchor)
                    {
                        let (offset_x, offset_z) = formation_offset(runtime.assignment.role());
                        action_with_destination(
                            &runtime.assignment,
                            NpcAiState::Follow,
                            Some(player),
                            NpcMovementKind::Follow,
                            Some(player),
                            offset_position(anchor, offset_x, offset_z),
                            0,
                            0,
                            0,
                            "camp anchorへ戻る",
                        )
                    } else {
                        if let (Some(player), Some(anchor)) =
                            (runtime.assignment.follow_target(), player_position)
                            && self
                                .world
                                .entity(player)
                                .is_some_and(|target| target.is_alive())
                        {
                            let (offset_x, offset_z) = formation_offset(runtime.assignment.role());
                            action_with_destination(
                                &runtime.assignment,
                                NpcAiState::Follow,
                                Some(player),
                                NpcMovementKind::Follow,
                                Some(player),
                                offset_position(anchor, offset_x, offset_z),
                                0,
                                0,
                                0,
                                "partyへ追従",
                            )
                        } else {
                            idle_or_follow_action(
                                &runtime.assignment,
                                runtime
                                    .assignment
                                    .follow_target()
                                    .and_then(|target| self.world.entity(target))
                                    .is_some_and(|target| target.is_alive()),
                            )
                        }
                    }
                }
            };
            runtime.next_decision_tick = self.tick;
            self.npc_actors.insert(actor, runtime);
        }
    }
}

fn formation_offset(role: NpcRole) -> (f32, f32) {
    match role {
        NpcRole::Tank => (-2.0, 0.0),
        NpcRole::Melee => (-1.0, 2.0),
        NpcRole::Mage => (1.0, 2.0),
        NpcRole::Enemy => (0.0, 0.0),
    }
}

fn role_id(role: NpcRole) -> &'static str {
    match role {
        NpcRole::Tank => "tank",
        NpcRole::Melee => "melee",
        NpcRole::Mage => "mage",
        NpcRole::Enemy => "enemy",
    }
}

fn role_display_name(role: NpcRole) -> &'static str {
    match role {
        NpcRole::Tank => "Tank",
        NpcRole::Melee => "近接DPS",
        NpcRole::Mage => "魔法DPS",
        NpcRole::Enemy => "敵",
    }
}

fn offset_position(anchor: WorldPosition, offset_x: f32, offset_z: f32) -> WorldPosition {
    WorldPosition::try_new(anchor.x() + offset_x, anchor.y(), anchor.z() + offset_z)
        .expect("bounded party formation offset is finite")
}
