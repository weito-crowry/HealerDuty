use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::ai::is_plain_damage_attack;
use crate::content::{
    AttackRangeClass, EffectDefinition, Element, EquipmentSlot, ItemKind, Race,
    SkillActivationKind, UndeadDetectionType, WeaponType, is_undead, is_undead_or_demon,
};
use crate::formulas::pre_renewal::demon_bane_attack_bonus;
use crate::formulas::pre_renewal::{
    CombatValueRange, CombatantKind, EffectiveCombatStats, NormalAttackInput, NormalAttackKind,
    PhysicalAttackSource, StatAttackKind, default_critical_rate_per_thousand,
    default_perfect_dodge_rate_per_thousand, effective_base_flee, effective_base_hit,
    non_player_attack_timing, physical_attack_components, physical_defense_components,
    physical_defense_roll_bounds, player_attack_timing, player_normal_weapon_attack_range,
    resolve_normal_attack,
};
use crate::progression::SignedStatModifiers;
use crate::{
    CharacterJob, CombatEvent, CombatRejectionReason, ContentPack, EntityId, FieldActorKind,
    LineOfSight, LineOfSightResults, NpcAiState, Simulation, SimulationEvent,
};

use super::{EffectAttribution, InternalEffectEvent, RejectedCombatRequest};

const MAX_RANDOM_VALUES_PER_ATTACK: usize = 8;
pub(super) const RNG_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const NORMAL_ATTACK_RANGE_METRES: f64 = 1.0;

/// Persisted timing and RNG state for one ordinary-attack order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NormalAttackSchedule {
    target: EntityId,
    #[serde(default)]
    automatic: bool,
    next_attack_tick: u64,
    interval_ticks: u64,
    rng_state: u64,
}

impl NormalAttackSchedule {
    fn new(
        actor: EntityId,
        target: EntityId,
        tick: u64,
        interval_ticks: u64,
        automatic: bool,
    ) -> Self {
        Self {
            target,
            automatic,
            next_attack_tick: tick,
            interval_ticks: interval_ticks.max(1),
            rng_state: mix64(
                tick.rotate_left(7)
                    ^ actor.as_u64().rotate_left(23)
                    ^ target.as_u64().rotate_left(41)
                    ^ 0xD1B5_4A32_D192_ED03,
            ),
        }
    }

    fn preview_random_values(self) -> ([u32; MAX_RANDOM_VALUES_PER_ATTACK], u64) {
        let mut state = self.rng_state;
        let mut values = [0; MAX_RANDOM_VALUES_PER_ATTACK];
        for value in &mut values {
            state = state.wrapping_add(RNG_GAMMA);
            *value = mix64(state) as u32;
        }
        (values, state)
    }

    fn advance_rng(&mut self, draws: usize) {
        self.rng_state = self
            .rng_state
            .wrapping_add(RNG_GAMMA.wrapping_mul(draws as u64));
    }
}

impl Simulation {
    pub(super) fn is_npc_normal_attack_skill(
        &self,
        content: &ContentPack,
        actor: EntityId,
        skill_id: &str,
    ) -> bool {
        self.npc_actors.contains_key(&actor)
            && self.normal_attack_skill_id(content, actor) == Some(skill_id)
    }

    pub(super) fn order_normal_attack(
        &mut self,
        actor: EntityId,
        target: EntityId,
        request_index: usize,
        rejections: &mut Vec<RejectedCombatRequest>,
        content: &ContentPack,
    ) {
        if self.world.entity(actor).is_none() {
            rejections.push(super::rejected(
                request_index,
                actor,
                Some(target),
                None,
                CombatRejectionReason::UnknownActor,
            ));
            return;
        }
        if self.world.entity(target).is_none() {
            rejections.push(super::rejected(
                request_index,
                actor,
                Some(target),
                None,
                CombatRejectionReason::UnknownTarget,
            ));
            return;
        }
        if self
            .world
            .entity(actor)
            .is_some_and(|entity| !entity.is_alive())
        {
            rejections.push(super::rejected(
                request_index,
                actor,
                Some(target),
                None,
                CombatRejectionReason::ActorDead,
            ));
            return;
        }
        if self
            .world
            .entity(target)
            .is_some_and(|entity| !entity.is_alive())
        {
            rejections.push(super::rejected(
                request_index,
                actor,
                Some(target),
                None,
                CombatRejectionReason::TargetDead,
            ));
            return;
        }
        let Some((allies, enemies)) = self.combat_session.rosters() else {
            rejections.push(super::rejected(
                request_index,
                actor,
                Some(target),
                None,
                CombatRejectionReason::OutsideActiveSession,
            ));
            return;
        };
        let in_roster = (allies.contains(&actor) && enemies.contains(&target))
            || (enemies.contains(&actor) && allies.contains(&target));
        let hostile = self
            .world
            .entity(actor)
            .zip(self.world.entity(target))
            .is_some_and(|(left, right)| left.faction().is_hostile_to(right.faction()));
        if actor == target || !in_roster || !hostile {
            rejections.push(super::rejected(
                request_index,
                actor,
                Some(target),
                None,
                if in_roster {
                    CombatRejectionReason::InvalidTarget
                } else {
                    CombatRejectionReason::OutsideActiveSession
                },
            ));
            return;
        }

        self.normal_attack_stopped_targets.remove(&actor);
        if self
            .normal_attack_schedules
            .get(&actor)
            .is_some_and(|schedule| schedule.target == target)
        {
            return;
        }
        let interval = self.normal_attack_interval_ticks(content, actor);
        self.normal_attack_schedules.insert(
            actor,
            NormalAttackSchedule::new(actor, target, self.tick, interval, false),
        );
    }

    pub(super) fn stop_normal_attack(&mut self, actor: EntityId) {
        self.normal_attack_schedules.remove(&actor);
        if let Some(target) = self
            .npc_actors
            .get(&actor)
            .and_then(|runtime| runtime.action.target())
        {
            self.normal_attack_stopped_targets.insert(actor, target);
        } else {
            self.normal_attack_stopped_targets.remove(&actor);
        }
    }

    pub(super) fn resolve_due_normal_attacks(
        &mut self,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        events: &mut Vec<SimulationEvent>,
        combat_events: &mut Vec<CombatEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) {
        let (allies, enemies) = match self.combat_session.rosters() {
            Some((allies, enemies)) => (allies.to_vec(), enemies.to_vec()),
            None => {
                self.normal_attack_schedules.clear();
                self.normal_attack_stopped_targets.clear();
                return;
            }
        };
        let resumed_orders = self
            .normal_attack_stopped_targets
            .iter()
            .filter_map(|(&actor, &target)| {
                let still_stopped = self
                    .npc_actors
                    .get(&actor)
                    .is_some_and(|runtime| runtime.action.target() == Some(target))
                    && self.normal_attack_pair_is_live(actor, target, &allies, &enemies);
                (!still_stopped).then_some(actor)
            })
            .collect::<Vec<_>>();
        for actor in resumed_orders {
            self.normal_attack_stopped_targets.remove(&actor);
        }
        let mut npc_schedules = BTreeSet::new();
        for (&actor, runtime) in &self.npc_actors {
            if matches!(runtime.action.state(), NpcAiState::Act | NpcAiState::Wait)
                && let Some(target) = runtime.action.target()
                && self.normal_attack_skill_id(content, actor).is_some()
                && self.normal_attack_pair_is_live(actor, target, &allies, &enemies)
                && self.normal_attack_stopped_targets.get(&actor) != Some(&target)
            {
                npc_schedules.insert(actor);
                if let Some(schedule) = self
                    .normal_attack_schedules
                    .get_mut(&actor)
                    .filter(|schedule| schedule.target == target)
                {
                    schedule.automatic = true;
                } else {
                    let interval = self.normal_attack_interval_ticks(content, actor);
                    self.normal_attack_schedules.insert(
                        actor,
                        NormalAttackSchedule::new(actor, target, self.tick, interval, true),
                    );
                }
            }
        }
        let stale = self
            .normal_attack_schedules
            .iter()
            .filter_map(|(&actor, schedule)| {
                (!self
                    .world
                    .entity(actor)
                    .is_some_and(|entity| entity.is_alive())
                    || !self
                        .world
                        .entity(schedule.target)
                        .is_some_and(|entity| entity.is_alive())
                    || !self.normal_attack_pair_is_live(actor, schedule.target, &allies, &enemies)
                    || (schedule.automatic
                        && self.npc_actors.contains_key(&actor)
                        && !npc_schedules.contains(&actor)))
                .then_some(actor)
            })
            .collect::<Vec<_>>();
        for actor in stale {
            self.normal_attack_schedules.remove(&actor);
        }

        let due_actors = self
            .normal_attack_schedules
            .iter()
            .filter_map(|(&actor, schedule)| {
                (schedule.next_attack_tick <= self.tick).then_some(actor)
            })
            .collect::<Vec<_>>();
        for actor in due_actors {
            let Some(mut schedule) = self.normal_attack_schedules.remove(&actor) else {
                continue;
            };
            let target = schedule.target;
            // A delayed host tick consumes only one attack and rebases the next due tick from now.
            schedule.next_attack_tick = self.tick.saturating_add(schedule.interval_ticks);
            if !self.normal_attack_pair_is_live(actor, target, &allies, &enemies) {
                continue;
            }
            let Some(actor_entity) = self.world.entity(actor) else {
                continue;
            };
            let Some(target_entity) = self.world.entity(target) else {
                continue;
            };
            if actor_entity
                .position()
                .distance_to(target_entity.position())
                > self.normal_attack_range_metres(content, actor)
                || line_of_sight.get(actor, target) != Some(LineOfSight::Clear)
            {
                self.normal_attack_schedules.insert(actor, schedule);
                continue;
            }
            let skill_completed_or_started_this_tick = combat_events.iter().any(|event| {
                matches!(
                    event,
                    CombatEvent::CastStarted { actor: event_actor, .. }
                        | CombatEvent::CastCompleted { actor: event_actor, .. }
                        if *event_actor == actor
                )
            });
            let is_npc = self.npc_actors.contains_key(&actor);
            if self.combatants.get(&actor).is_some_and(|state| {
                state.gcd_until_tick > self.tick
                    || state.recovery_until_tick > self.tick
                    || state.cast.is_some()
            }) || skill_completed_or_started_this_tick
            {
                // Keep one pending swing after cast/recovery/GCD occupancy. Retrying at most once
                // per tick avoids losing the whole cadence when skill and attack delays align.
                schedule.next_attack_tick = self.tick.saturating_add(1);
                self.normal_attack_schedules.insert(actor, schedule);
                continue;
            }

            let target_attacker_count = saturating_attacker_count(
                self.normal_attack_schedules
                    .values()
                    .filter(|other| other.target == target)
                    .count()
                    .saturating_add(1),
            );
            let Some(input) =
                self.normal_attack_input(content, actor, target, target_attacker_count)
            else {
                self.normal_attack_schedules.insert(actor, schedule);
                continue;
            };
            let (random_values, _) = schedule.preview_random_values();
            let Ok(provisional) = resolve_normal_attack(input, &random_values) else {
                self.normal_attack_schedules.insert(actor, schedule);
                continue;
            };
            let mut resolution = provisional;
            let mut consumed = provisional.random_values_consumed;
            if provisional.kind == NormalAttackKind::Hit {
                let target_stats = self.actor_effective_stats(content, target);
                let target_kind = self.normal_attack_kind(target);
                let bounds = physical_defense_roll_bounds(target_kind, target_stats.vitality());
                let needs_roll = bounds.maximum_roll > 0;
                let roll = if needs_roll {
                    u64::from(random_values[consumed])
                        % (bounds.maximum_roll + u64::from(bounds.maximum_is_inclusive))
                } else {
                    0
                };
                let Some(defense) = self.physical_defense_for_attack(
                    content,
                    actor,
                    target,
                    input.defense.hard,
                    roll,
                ) else {
                    self.normal_attack_schedules.insert(actor, schedule);
                    continue;
                };
                let mut resolved_input = input;
                resolved_input.defense = defense;
                let Ok(resolved) = resolve_normal_attack(resolved_input, &random_values) else {
                    self.normal_attack_schedules.insert(actor, schedule);
                    continue;
                };
                resolution = resolved;
                consumed = resolved.random_values_consumed + usize::from(needs_roll);
            }
            schedule.advance_rng(consumed);
            if !is_npc && let Some(state) = self.combatants.get_mut(&actor) {
                state.gcd_until_tick = self.tick.saturating_add(schedule.interval_ticks);
            }
            let effective_damage = if let Some(amount) = resolution.damage {
                let requested = amount.min(u64::from(u32::MAX)) as u32;
                self.apply_pre_scaled_attack_damage_effect(
                    EffectAttribution {
                        source: actor,
                        skill_id: None,
                        status_id: None,
                    },
                    target,
                    requested,
                    self.normal_attack_attack_range_class(content, actor),
                    content,
                    events,
                    internal_effects,
                )
            } else {
                None
            };
            combat_events.push(CombatEvent::NormalAttackResolved {
                actor,
                target,
                kind: resolution.kind,
                effective_damage,
            });
            // A lethal hit invalidates later attackers in this same ordered tick. The schedule is
            // retained only if its order still points at a live target after effect processing.
            if self
                .world
                .entity(target)
                .is_some_and(|entity| entity.is_alive())
            {
                self.normal_attack_schedules.insert(actor, schedule);
            }
        }
    }

    fn normal_attack_pair_is_live(
        &self,
        actor: EntityId,
        target: EntityId,
        allies: &[EntityId],
        enemies: &[EntityId],
    ) -> bool {
        let session_pair = (allies.contains(&actor) && enemies.contains(&target))
            || (enemies.contains(&actor) && allies.contains(&target));
        session_pair
            && self
                .world
                .entity(actor)
                .zip(self.world.entity(target))
                .is_some_and(|(left, right)| {
                    left.is_alive()
                        && right.is_alive()
                        && left.faction().is_hostile_to(right.faction())
                })
    }

    fn normal_attack_kind(&self, actor: EntityId) -> CombatantKind {
        if self
            .field_actors
            .get(&actor)
            .is_some_and(|registration| registration.identity().kind() == FieldActorKind::Player)
        {
            CombatantKind::Player
        } else {
            CombatantKind::NonPlayer
        }
    }

    pub(super) fn actor_effective_stats(
        &self,
        content: &ContentPack,
        actor: EntityId,
    ) -> EffectiveCombatStats {
        let bonuses = self.statuses.stat_bonuses(actor);
        let (race, element, _) = self.actor_race_element(content, actor);
        if !self.actor_is_player(actor)
            && self.statuses.has(actor, "al_blessing")
            && is_undead_or_demon(race, element, crate::DEFAULT_UNDEAD_DETECTION)
        {
            let without_blessing = self.statuses.stat_bonuses_excluding(actor, "al_blessing");
            let current = self.effective_stats_with_status(actor, without_blessing);
            let blessing_debuff = SignedStatModifiers::new(
                half_stat_penalty(current.strength()),
                0,
                0,
                half_stat_penalty(current.intelligence()),
                half_stat_penalty(current.dexterity()),
                0,
            );
            return self.effective_stats_with_status(
                actor,
                add_signed_modifiers(without_blessing, blessing_debuff),
            );
        }
        self.effective_stats_with_status(actor, bonuses)
    }

    fn effective_stats_with_status(
        &self,
        actor: EntityId,
        bonuses: SignedStatModifiers,
    ) -> EffectiveCombatStats {
        self.progression
            .get(&actor)
            .map(|progression| progression.effective_combat_stats_with_status(bonuses))
            .unwrap_or_else(|| {
                let effective = |stat| {
                    (1_i128 + i128::from(bonuses.get(stat))).clamp(0, i128::from(u16::MAX)) as u32
                };
                EffectiveCombatStats::new(
                    effective(crate::BaseStat::Strength),
                    effective(crate::BaseStat::Vitality),
                    effective(crate::BaseStat::Agility),
                    effective(crate::BaseStat::Intelligence),
                    effective(crate::BaseStat::Dexterity),
                    effective(crate::BaseStat::Luck),
                )
            })
    }

    pub(super) fn actor_race_element(
        &self,
        content: &ContentPack,
        actor: EntityId,
    ) -> (Race, Element, u8) {
        self.field_actors
            .get(&actor)
            .and_then(|registration| match registration.identity().kind() {
                FieldActorKind::Monster => content
                    .monster(registration.identity().definition_id())
                    .map(|monster| (monster.race(), monster.element(), monster.element_level())),
                FieldActorKind::PartyMember => registration
                    .assignment()
                    .and_then(|assignment| content.npc_role(assignment.role()))
                    .map(|role| (role.race(), role.element(), role.element_level())),
                FieldActorKind::Player | FieldActorKind::TrainingFixture => None,
            })
            .unwrap_or((Race::DemiHuman, Element::Neutral, 1))
    }

    pub(super) fn actor_is_undead(
        &self,
        content: &ContentPack,
        actor: EntityId,
        detection: UndeadDetectionType,
    ) -> bool {
        let (race, element, _) = self.actor_race_element(content, actor);
        is_undead(race, element, detection)
    }

    fn normal_attack_skill_id<'a>(
        &'a self,
        content: &'a ContentPack,
        actor: EntityId,
    ) -> Option<&'a str> {
        let runtime = self.npc_actors.get(&actor)?;
        if let Some(registration) = self.field_actors.get(&actor)
            && registration.identity().kind() == FieldActorKind::Monster
            && let Some(loadout) = content
                .monster(registration.identity().definition_id())
                .and_then(|monster| monster.combat_loadout())
        {
            let primary = loadout.attack_skill_id();
            if is_plain_damage_attack(content, primary) {
                return Some(primary);
            }
            let has_primary_mana = content.skill(primary).is_some_and(|skill| {
                self.world
                    .entity(actor)
                    .is_some_and(|entity| entity.mana().current_mp() < skill.mana_cost())
            });
            if !has_primary_mana {
                return None;
            }
            return loadout
                .secondary_skill()
                .map(|secondary| secondary.skill_id())
                .filter(|skill_id| is_plain_damage_attack(content, skill_id));
        }
        content
            .npc_role(runtime.assignment.role())
            .map(|role| role.attack_skill())
            .filter(|skill_id| is_plain_damage_attack(content, skill_id))
    }

    fn normal_attack_content_power(&self, content: &ContentPack, actor: EntityId) -> u64 {
        self.normal_attack_skill_id(content, actor)
            .and_then(|skill_id| content.effects_for_skill(skill_id))
            .into_iter()
            .flatten()
            .filter_map(|effect| match effect {
                EffectDefinition::Damage { amount } => Some(u64::from(amount)),
                _ => None,
            })
            .fold(0_u64, u64::saturating_add)
    }

    pub(super) fn normal_attack_weapon(
        &self,
        content: &ContentPack,
        actor: EntityId,
    ) -> (u64, u8, WeaponType, u16, AttackRangeClass) {
        let Some(progression) = self.progression.get(&actor) else {
            return (0, 0, WeaponType::Fist, 1, AttackRangeClass::Short);
        };
        let Some(instance_id) = progression.equipped_instance_id(EquipmentSlot::Weapon) else {
            return (0, 0, WeaponType::Fist, 1, AttackRangeClass::Short);
        };
        let Some(instance) = progression.equipment_instance(instance_id) else {
            return (0, 0, WeaponType::Fist, 1, AttackRangeClass::Short);
        };
        let Some(item) = content.item(instance.item_id()) else {
            return (0, 0, WeaponType::Fist, 1, AttackRangeClass::Short);
        };
        match item.kind() {
            ItemKind::Equipment {
                weapon: Some(weapon),
                ..
            } => (
                u64::from(weapon.attack()),
                weapon.weapon_level(),
                weapon.weapon_type(),
                weapon.range_m(),
                weapon.attack_range_class(),
            ),
            _ => (0, 0, WeaponType::Fist, 1, AttackRangeClass::Short),
        }
    }

    pub(super) fn mace_mastery_attack_bonus(
        &self,
        content: &ContentPack,
        actor: EntityId,
        weapon_type: WeaponType,
    ) -> u64 {
        if !matches!(weapon_type, WeaponType::Mace | WeaponType::TwoHandMace) {
            return 0;
        }
        let Some(character) = self.progression_character(actor) else {
            return 0;
        };
        character
            .learned_skill_ranks()
            .iter()
            .filter_map(|(skill_id, rank)| {
                let skill = content.skill(skill_id)?;
                if skill.activation() != SkillActivationKind::Passive {
                    return None;
                }
                Some(
                    content
                        .effects_for_skill_rank(skill_id, *rank)?
                        .into_iter()
                        .filter_map(|effect| match effect {
                            EffectDefinition::MaceWeaponAttack { amount_per_rank } => {
                                Some(u64::from(amount_per_rank).saturating_mul(u64::from(*rank)))
                            }
                            _ => None,
                        })
                        .fold(0_u64, u64::saturating_add),
                )
            })
            .fold(0_u64, u64::saturating_add)
    }

    fn normal_attack_attack_range_class(
        &self,
        content: &ContentPack,
        actor: EntityId,
    ) -> AttackRangeClass {
        if self.actor_is_player(actor) {
            return self.normal_attack_weapon(content, actor).4;
        }
        self.normal_attack_skill_id(content, actor)
            .and_then(|skill_id| content.skill(skill_id))
            .and_then(|skill| skill.attack_range_class())
            .unwrap_or(AttackRangeClass::Short)
    }

    fn normal_attack_range_metres(&self, content: &ContentPack, actor: EntityId) -> f64 {
        if self.actor_is_player(actor) {
            let (_, _, _, range_m, _) = self.normal_attack_weapon(content, actor);
            return f64::from(range_m.max(1));
        }
        self.normal_attack_skill_id(content, actor)
            .and_then(|skill_id| content.skill(skill_id))
            .map_or(NORMAL_ATTACK_RANGE_METRES, |skill| {
                f64::from(skill.range_m())
            })
    }

    fn normal_attack_interval_ticks(&self, content: &ContentPack, actor: EntityId) -> u64 {
        if self.actor_is_player(actor)
            && let Some(progression) = self.progression.get(&actor)
        {
            let stats = self.actor_effective_stats(content, actor);
            let (_, _, weapon_type, _, _) = self.normal_attack_weapon(content, actor);
            let base_motion = job_weapon_base_motion_milliseconds(progression.job(), weapon_type);
            let timing = player_attack_timing(base_motion, stats.agility(), stats.dexterity());
            return u64::from(
                timing
                    .attack_delay_milliseconds
                    .div_ceil(crate::COMBAT_TICK_MILLISECONDS),
            )
            .max(1);
        }
        let cooldown_ticks = self
            .normal_attack_skill_id(content, actor)
            .and_then(|id| content.skill(id))
            .map_or(20, |skill| skill.cooldown_ticks().max(1));
        let timing = non_player_attack_timing(
            100,
            cooldown_ticks.saturating_mul(crate::COMBAT_TICK_MILLISECONDS),
        );
        u64::from(
            timing
                .attack_delay_milliseconds
                .div_ceil(crate::COMBAT_TICK_MILLISECONDS),
        )
        .max(1)
    }

    pub(super) fn normal_attack_input(
        &self,
        content: &ContentPack,
        actor: EntityId,
        target: EntityId,
        target_attacker_count: u8,
    ) -> Option<NormalAttackInput> {
        let attacker_stats = self.actor_effective_stats(content, actor);
        let target_stats = self.actor_effective_stats(content, target);
        let attacker_kind = self.normal_attack_kind(actor);
        let target_kind = self.normal_attack_kind(target);
        let attacker_level = self.actor_base_level(content, actor);
        let target_level = self.actor_base_level(content, target);
        let attacker_hit = effective_base_hit(attacker_level, attacker_stats)?;
        let target_flee = effective_base_flee(target_level, target_stats)?;
        let attacker_critical =
            default_critical_rate_per_thousand(attacker_kind, attacker_stats.luck());
        let target_perfect_dodge =
            default_perfect_dodge_rate_per_thousand(target_kind, target_stats.luck(), 0);
        let (attack_source, hard_defense) = if self.actor_is_player(actor) {
            let (weapon_attack, weapon_level, _, _, _) = self.normal_attack_weapon(content, actor);
            let weapon_range = player_normal_weapon_attack_range(
                attacker_stats.dexterity(),
                weapon_attack,
                (weapon_level != 0).then_some(weapon_level),
            );
            (
                PhysicalAttackSource::PlayerWeapon {
                    stats: attacker_stats,
                    kind: StatAttackKind::Melee,
                    weapon_attack: weapon_range,
                },
                0,
            )
        } else {
            let amount = self.normal_attack_content_power(content, actor).max(1);
            (
                PhysicalAttackSource::NonPlayer {
                    content_attack: CombatValueRange {
                        minimum: amount,
                        maximum: amount,
                    },
                },
                0,
            )
        };
        let weapon_type = self.normal_attack_weapon(content, actor).2;
        let passive_mace_bonus = self.mace_mastery_attack_bonus(content, actor, weapon_type);
        let flat_attack_bonus = self
            .demon_bane_bonus(content, actor, target)
            .saturating_add(self.statuses.weapon_attack_bonus(actor, content))
            .saturating_add(passive_mace_bonus);
        let attack = physical_attack_components(attack_source, flat_attack_bonus)?;
        let defense = physical_defense_components(target_kind, target_stats, hard_defense, 0)?;
        Some(NormalAttackInput {
            attacker_kind,
            target_kind,
            attacker_hit,
            target_flee,
            target_attacker_count,
            attacker_critical_per_thousand: attacker_critical,
            target_effective_luck: target_stats.luck(),
            target_critical_defense_percent: 0,
            target_perfect_dodge_per_thousand: target_perfect_dodge,
            attack,
            defense,
        })
    }

    pub(super) fn actor_is_player(&self, actor: EntityId) -> bool {
        self.field_actors
            .get(&actor)
            .is_some_and(|registration| registration.identity().kind() == FieldActorKind::Player)
    }

    pub(super) fn physical_defense_for_attack(
        &self,
        content: &ContentPack,
        attacker: EntityId,
        defender: EntityId,
        hard_defense: u64,
        random_roll: u64,
    ) -> Option<crate::formulas::pre_renewal::DefenseComponents> {
        let stats = self.actor_effective_stats(content, defender);
        let kind = self.normal_attack_kind(defender);
        let unmodified = physical_defense_components(kind, stats, hard_defense, random_roll)?;
        let base = physical_defense_components(kind, stats, hard_defense, 0)?.soft;
        let random_part = unmodified.soft.saturating_sub(base);
        let angelus_base = self
            .statuses
            .adjust_physical_soft_defense_base(defender, base, content, true);
        let before_signum = angelus_base.saturating_add(random_part);
        let with_signum = self.statuses.adjust_physical_soft_defense_base(
            defender,
            before_signum,
            content,
            false,
        );
        let protection_rank = if self.actor_is_player(defender)
            && self.actor_qualifies_as_demon_or_undead(content, attacker)
        {
            self.progression
                .get(&defender)
                .map_or(0, |character| character.learned_skill_rank("al_dp"))
        } else {
            0
        };
        let base_level = self.actor_base_level(content, defender);
        let protection_bonus = crate::formulas::pre_renewal::divine_protection_soft_defense_bonus(
            base_level,
            protection_rank,
        );
        Some(crate::formulas::pre_renewal::DefenseComponents {
            hard: unmodified.hard,
            soft: with_signum.saturating_add(u64::from(protection_bonus)),
        })
    }

    pub(super) fn demon_bane_bonus(
        &self,
        content: &ContentPack,
        attacker: EntityId,
        defender: EntityId,
    ) -> u64 {
        if !self.actor_is_player(attacker)
            || self.actor_is_player(defender)
            || !self.actor_qualifies_as_demon_or_undead(content, defender)
        {
            return 0;
        }
        let Some(character) = self.progression.get(&attacker) else {
            return 0;
        };
        demon_bane_attack_bonus(
            character.base_level(),
            character.learned_skill_rank("al_demonbane"),
        ) as u64
    }

    pub(super) fn actor_qualifies_as_demon_or_undead(
        &self,
        content: &ContentPack,
        actor: EntityId,
    ) -> bool {
        let (race, element, _) = self.actor_race_element(content, actor);
        crate::is_undead_or_demon(race, element, crate::DEFAULT_UNDEAD_DETECTION)
    }

    pub(super) fn actor_base_level(&self, content: &ContentPack, actor: EntityId) -> u8 {
        if let Some(character) = self.progression.get(&actor) {
            return character.base_level();
        }
        self.field_actors
            .get(&actor)
            .filter(|registration| registration.identity().kind() == FieldActorKind::Monster)
            .and_then(|registration| content.monster(registration.identity().definition_id()))
            .map_or(1, |monster| monster.base_level())
    }
}

fn saturating_attacker_count(count: usize) -> u8 {
    count.min(usize::from(u8::MAX)) as u8
}

fn half_stat_penalty(value: u32) -> i32 {
    -((value / 2).min(i32::MAX as u32) as i32)
}

fn add_signed_modifiers(
    left: SignedStatModifiers,
    right: SignedStatModifiers,
) -> SignedStatModifiers {
    let add = |stat| {
        (i64::from(left.get(stat)) + i64::from(right.get(stat)))
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    };
    SignedStatModifiers::new(
        add(crate::BaseStat::Strength),
        add(crate::BaseStat::Vitality),
        add(crate::BaseStat::Agility),
        add(crate::BaseStat::Intelligence),
        add(crate::BaseStat::Dexterity),
        add(crate::BaseStat::Luck),
    )
}

fn job_weapon_base_motion_milliseconds(job: CharacterJob, weapon: WeaponType) -> u32 {
    if matches!(weapon, WeaponType::Mace | WeaponType::TwoHandMace) {
        // C1 adds the weapon classes but not a new motion table. Reuse the existing sword
        // bucket until a later source-backed weapon-speed pass defines mace-specific timing.
        return job_weapon_base_motion_milliseconds(job, WeaponType::OneHandSword);
    }
    match (job, weapon) {
        (CharacterJob::Acolyte | CharacterJob::Priest, WeaponType::Staff) => 600,
        (CharacterJob::Mage, WeaponType::Staff) => 700,
        (CharacterJob::Thief, WeaponType::Dagger) => 500,
        (CharacterJob::Swordman, WeaponType::OneHandSword) => 550,
        (CharacterJob::Acolyte | CharacterJob::Priest, WeaponType::Fist) => 400,
        (CharacterJob::Mage, WeaponType::Fist) => 500,
        (CharacterJob::Thief | CharacterJob::Swordman, WeaponType::Fist) => 400,
        (CharacterJob::Thief, WeaponType::OneHandSword) => 650,
        (CharacterJob::Swordman, WeaponType::Dagger) => 500,
        (CharacterJob::Mage, WeaponType::Dagger) => 600,
        (CharacterJob::Acolyte | CharacterJob::Priest, WeaponType::Dagger) => 600,
        (CharacterJob::Mage, WeaponType::OneHandSword) => 600,
        (CharacterJob::Acolyte | CharacterJob::Priest, WeaponType::OneHandSword) => 600,
        (CharacterJob::Swordman, WeaponType::Staff) => 600,
        (CharacterJob::Thief, WeaponType::Staff) => 600,
        (_, WeaponType::Mace | WeaponType::TwoHandMace) => {
            unreachable!("mace timing delegates to the existing one-hand sword bucket")
        }
    }
}

pub(super) fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use super::{NormalAttackSchedule, saturating_attacker_count};
    use crate::formulas::pre_renewal::NormalAttackKind;
    use crate::{
        CombatEvent, CombatFeedbackKind, CombatRequest, ContentPack, Element, EntityId, Faction,
        FieldActorIdentity, FieldActorKind, Health, LineOfSight, LineOfSightResults, Mana,
        NpcAssignment, NpcRole, Race, SaveError, Simulation, SimulationEvent, UndeadDetectionType,
        WorldPosition,
    };
    use serde_json::Value;

    fn combat_fixture(enemy_hp: u32) -> (ContentPack, Simulation, EntityId, EntityId, EntityId) {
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
                FieldActorIdentity::new(FieldActorKind::Player, "player", "healer"),
                None,
            )
            .unwrap();
        let second_ally = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::default(),
                Faction::Ally,
                WorldPosition::try_new(0.0, 0.0, 0.5).unwrap(),
            )
            .unwrap();
        let enemy = simulation
            .spawn_entity_with_state(
                Health::new(enemy_hp, enemy_hp),
                Mana::default(),
                Faction::Enemy,
                WorldPosition::try_new(0.5, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        let rules = content.progression().unwrap();
        let character = simulation.progression.get_mut(&player).unwrap();
        character.apply_xp(rules, *rules.base_xp_thresholds().last().unwrap(), 0);
        simulation
            .allocate_base_stat(&content, player, crate::BaseStat::Dexterity, 57)
            .unwrap();
        simulation
            .start_combat_session_with_content(&content, &[player, second_ally], &[enemy])
            .unwrap();
        (content, simulation, player, second_ally, enemy)
    }

    fn clear_los(pairs: &[(EntityId, EntityId)]) -> LineOfSightResults {
        let mut result = LineOfSightResults::new();
        for &(source, target) in pairs {
            result.clear(source, target);
        }
        result
    }

    #[test]
    fn attacker_count_saturates_at_the_source_byte_width() {
        assert_eq!(saturating_attacker_count(254), 254);
        assert_eq!(saturating_attacker_count(255), u8::MAX);
        assert_eq!(saturating_attacker_count(256), u8::MAX);
        assert_eq!(saturating_attacker_count(10_000), u8::MAX);
    }

    #[test]
    fn effective_stats_combine_base_equipment_and_ranked_status_once_for_all_six_stats() {
        let (content, mut simulation, player, _, _) = combat_fixture(1);
        let equipment = crate::BaseStats::new(2, 3, 4, 5, 6, 7);
        simulation
            .progression
            .get_mut(&player)
            .unwrap()
            .set_equipment_stat_bonuses(equipment);
        let blessing = content.status_definition("al_blessing").unwrap();
        simulation
            .statuses
            .apply(blessing, player, player, 0, 3, None);

        let base = simulation.progression.get(&player).unwrap().base_stats();
        let effective = simulation.actor_effective_stats(&content, player);
        assert_eq!(
            effective.strength(),
            u32::from(base.strength()) + u32::from(equipment.strength()) + 3
        );
        assert_eq!(
            effective.vitality(),
            u32::from(base.vitality()) + u32::from(equipment.vitality())
        );
        assert_eq!(
            effective.agility(),
            u32::from(base.agility()) + u32::from(equipment.agility())
        );
        assert_eq!(
            effective.intelligence(),
            u32::from(base.intelligence()) + u32::from(equipment.intelligence()) + 3
        );
        assert_eq!(
            effective.dexterity(),
            u32::from(base.dexterity()) + u32::from(equipment.dexterity()) + 3
        );
        assert_eq!(
            effective.luck(),
            u32::from(base.luck()) + u32::from(equipment.luck())
        );
    }

    fn blessing_monster_fixture(
        race: Race,
        element: Element,
        cast_through_combat_request: bool,
    ) -> (ContentPack, Simulation, EntityId, EntityId) {
        let mut data: Value =
            serde_json::from_str(include_str!("../../content/demo.json")).unwrap();
        let slime = data["monsters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|monster| monster["id"] == "slime")
            .unwrap();
        slime["race"] = serde_json::to_value(race).unwrap();
        slime["element"] = serde_json::to_value(element).unwrap();
        data["statuses"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "id": "test_intelligence",
                "short_name": "試験INT",
                "classification": "beneficial",
                "duration_ticks": 100,
                "dispellable": true,
                "stacking": "refresh",
                "modifiers": [{"kind":"stat_bonus", "stat":"intelligence", "amount":6}]
            }));
        let content = ContentPack::load_json("blessing-monster.json", &data.to_string()).unwrap();
        assert_eq!(
            content.skill("al_blessing").unwrap().target(),
            crate::TargetRule::FriendlyOrDemonOrUndeadHostile
        );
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
        let monster = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::default(),
                Faction::Enemy,
                WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                monster,
                FieldActorIdentity::new(FieldActorKind::Monster, "slime", "試験monster"),
                Some(NpcAssignment::new(monster, NpcRole::Enemy, None)),
            )
            .unwrap();
        assert_eq!(
            simulation.actor_race_element(&content, monster),
            (race, element, 1)
        );
        let intelligence = content.status_definition("test_intelligence").unwrap();
        simulation
            .statuses
            .apply(intelligence, player, monster, 0, 1, None);
        if cast_through_combat_request {
            simulation.set_practice_access(true, &content);
            let mut line_of_sight = LineOfSightResults::new();
            line_of_sight.set(player, monster, LineOfSight::Clear);
            let applied = simulation
                .advance_combat_tick(
                    &content,
                    &[CombatRequest::use_skill_at_rank(
                        player,
                        monster,
                        "al_blessing",
                        1,
                    )],
                    &line_of_sight,
                )
                .unwrap();
            assert!(applied.combat_rejections().is_empty());
            assert!(applied.internal_effects().iter().any(|effect| matches!(
                effect,
                crate::InternalEffectEvent::StatusApplied {
                    target,
                    skill_id: Some(skill_id),
                    status_id,
                    ..
                } if *target == monster && skill_id == "al_blessing" && status_id == "al_blessing"
            )));
        } else {
            let blessing = content.status_definition("al_blessing").unwrap();
            simulation
                .statuses
                .apply(blessing, player, monster, 0, 1, None);
        }
        (content, simulation, player, monster)
    }

    #[test]
    fn demon_blessing_uses_a_signed_half_stat_modifier_with_configured_undead_detection() {
        let (content, simulation, _player, demon) =
            blessing_monster_fixture(Race::Demon, Element::Water, true);
        assert_eq!(
            simulation
                .actor_effective_stats(&content, demon)
                .intelligence(),
            4
        );

        let (race_undead_content, race_undead_simulation, _, race_undead) =
            blessing_monster_fixture(Race::Undead, Element::Water, false);
        assert_eq!(
            race_undead_simulation
                .actor_effective_stats(&race_undead_content, race_undead)
                .intelligence(),
            8,
            "default undead detection is element-only, so Undead race with Water element gets the regular Blessing bonus"
        );

        let (element_undead_content, element_undead_simulation, _, element_undead) =
            blessing_monster_fixture(Race::Brute, Element::Undead, true);
        assert_eq!(
            element_undead_simulation
                .actor_effective_stats(&element_undead_content, element_undead)
                .intelligence(),
            4,
            "Element Undead receives the NPC Blessing half-stat effect"
        );
    }

    #[test]
    fn undead_or_demon_predicate_reuses_configured_undead_detection() {
        assert!(crate::is_undead_or_demon(
            Race::Demon,
            Element::Neutral,
            UndeadDetectionType::ElementOnly,
        ));
        assert!(crate::is_undead_or_demon(
            Race::Undead,
            Element::Water,
            UndeadDetectionType::RaceOnly,
        ));
        assert!(!crate::is_undead_or_demon(
            Race::Undead,
            Element::Water,
            UndeadDetectionType::ElementOnly,
        ));
    }

    #[test]
    fn schedule_rng_is_deterministic_and_serializes_its_resume_point() {
        let mut left =
            NormalAttackSchedule::new(EntityId::from_raw(3), EntityId::from_raw(8), 12, 5, false);
        let mut right = left;
        let first = left.preview_random_values().0;
        assert_eq!(first, right.preview_random_values().0);
        left.advance_rng(3);
        right.advance_rng(3);
        assert_eq!(
            left.preview_random_values().0,
            right.preview_random_values().0
        );
        assert_ne!(first, left.preview_random_values().0);
    }

    #[test]
    fn player_normal_attack_is_opt_in_and_flows_through_hp_feedback_and_session_boundary() {
        let (content, mut simulation, player, _, enemy) = combat_fixture(1);
        let los = clear_los(&[(player, enemy)]);

        let idle = simulation.advance_combat_tick(&content, &[], &los).unwrap();
        assert_eq!(simulation.world().entity(enemy).unwrap().current_hp(), 1);
        assert!(
            !idle
                .combat_events()
                .iter()
                .any(|event| { matches!(event, CombatEvent::NormalAttackResolved { .. }) })
        );
        assert!(matches!(
            simulation.save_json(&content, "forest"),
            Err(SaveError::ActiveCombat)
        ));

        let attacked = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::normal_attack(player, enemy)],
                &los,
            )
            .unwrap();
        assert_eq!(simulation.world().entity(enemy).unwrap().current_hp(), 0);
        assert!(attacked.events().iter().any(|event| matches!(
            event,
            SimulationEvent::Damaged { target, effective, .. }
                if *target == enemy && *effective > 0
        )));
        assert!(attacked.combat_events().iter().any(|event| matches!(
            event,
            CombatEvent::NormalAttackResolved {
                actor,
                target,
                kind: NormalAttackKind::Hit,
                effective_damage: Some(damage),
            } if *actor == player && *target == enemy && *damage > 0
        )));
        let feedback = simulation
            .project_combat_feedback(player, &attacked, &content)
            .unwrap();
        assert!(feedback.iter().any(|event| {
            event.kind() == CombatFeedbackKind::NormalAttack
                && event.attack_kind() == Some(NormalAttackKind::Hit)
        }));

        assert!(simulation.normal_attack_schedules.is_empty());
        assert!(!simulation.combat_active());
    }

    #[test]
    fn normal_attack_rechecks_los_range_target_liveness_and_stops_on_order() {
        let (content, mut simulation, player, _, enemy) = combat_fixture(100);
        let blocked = {
            let mut los = LineOfSightResults::new();
            los.block(player, enemy);
            los
        };
        let first = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::normal_attack(player, enemy)],
                &blocked,
            )
            .unwrap();
        assert!(
            !first
                .combat_events()
                .iter()
                .any(|event| { matches!(event, CombatEvent::NormalAttackResolved { .. }) })
        );
        assert_eq!(simulation.world().entity(enemy).unwrap().current_hp(), 100);

        let los = clear_los(&[(player, enemy)]);
        for _ in 0..15 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        assert_eq!(simulation.world().entity(enemy).unwrap().current_hp(), 100);
        let in_range = simulation.advance_combat_tick(&content, &[], &los).unwrap();
        assert!(
            in_range
                .combat_events()
                .iter()
                .any(|event| { matches!(event, CombatEvent::NormalAttackResolved { .. }) })
        );

        let stopped = simulation
            .advance_combat_tick(&content, &[CombatRequest::stop_normal_attack(player)], &los)
            .unwrap();
        assert!(
            !stopped
                .combat_events()
                .iter()
                .any(|event| { matches!(event, CombatEvent::NormalAttackResolved { .. }) })
        );
    }

    #[test]
    fn ordinary_attack_waits_outside_weapon_range_and_rechecks_at_the_next_cadence() {
        let (content, mut simulation, player, _, enemy) = combat_fixture(100);
        simulation
            .commit_space_positions(&[(enemy, WorldPosition::try_new(1.5, 0.0, 0.0).unwrap())])
            .unwrap();
        let los = clear_los(&[(player, enemy)]);
        let first = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::normal_attack(player, enemy)],
                &los,
            )
            .unwrap();
        assert!(
            !first
                .combat_events()
                .iter()
                .any(|event| matches!(event, CombatEvent::NormalAttackResolved { .. }))
        );

        simulation
            .commit_space_positions(&[(enemy, WorldPosition::try_new(0.5, 0.0, 0.0).unwrap())])
            .unwrap();
        for _ in 0..15 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        assert_eq!(simulation.world().entity(enemy).unwrap().current_hp(), 100);
        let due = simulation.advance_combat_tick(&content, &[], &los).unwrap();
        assert!(
            due.combat_events()
                .iter()
                .any(|event| matches!(event, CombatEvent::NormalAttackResolved { .. }))
        );
        assert!(simulation.world().entity(enemy).unwrap().current_hp() < 100);
    }

    #[test]
    fn same_tick_attacks_run_once_per_actor_and_skip_a_target_killed_earlier_in_id_order() {
        let (content, mut simulation, player, second_ally, enemy) = combat_fixture(1);
        let los = clear_los(&[(player, enemy), (second_ally, enemy)]);
        let result = simulation
            .advance_combat_tick(
                &content,
                &[
                    CombatRequest::normal_attack(player, enemy),
                    CombatRequest::normal_attack(player, enemy),
                    CombatRequest::normal_attack(second_ally, enemy),
                ],
                &los,
            )
            .unwrap();
        let attacks = result
            .combat_events()
            .iter()
            .filter(|event| matches!(event, CombatEvent::NormalAttackResolved { .. }))
            .count();
        assert_eq!(attacks, 1);
        assert_eq!(simulation.world().entity(enemy).unwrap().current_hp(), 0);
    }
}
