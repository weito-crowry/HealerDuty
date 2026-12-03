use std::collections::{BTreeMap, BTreeSet};

use crate::ai::{
    NpcAiState, NpcAssignment, NpcMovementKind, NpcRuntime, action_with_destination, empty_action,
    idle_or_follow_action,
};
use crate::party::{PartyHuntingMode, PartyOrder, PartyOrderError, PartyState};
use crate::{
    ContentPack, EntityId, Faction, FieldActorIdentity, FieldActorKind, NpcRole, WorldPosition,
};

use super::{FieldActorRegistration, Simulation};

impl Simulation {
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
                if self.combat_session.rosters().is_some() && !self.request_combat_retreat() {
                    return Err(PartyOrderError::NoConfiguredRoster);
                }
            }
            _ => self.party_state.set_order(order),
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
                && self
                    .world
                    .entity(follow_target)
                    .is_some_and(|entity| entity.is_alive())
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
