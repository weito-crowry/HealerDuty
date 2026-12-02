use crate::content::{EffectDefinition, ThreatMode};
use crate::{
    CastCancelReason, CombatEvent, CombatRejectionReason, ContentPack, EntityId,
    InternalEffectEvent, LineOfSight, LineOfSightResults, SimulationEvent, TargetRule,
};

use super::{CAST_MOVEMENT_INTERRUPT_DISTANCE_M, Simulation};

#[derive(Clone, Copy)]
pub(super) struct EffectAttribution<'a> {
    pub source: EntityId,
    pub skill_id: Option<&'a str>,
    pub status_id: Option<&'a str>,
}

impl Simulation {
    pub(super) fn validate_skill_request(
        &self,
        actor: EntityId,
        target: EntityId,
        skill_id: &str,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        check_readiness: bool,
    ) -> Result<(), CombatRejectionReason> {
        let actor_entity = self
            .world
            .entity(actor)
            .ok_or(CombatRejectionReason::UnknownActor)?;
        if !actor_entity.is_alive() {
            return Err(CombatRejectionReason::ActorDead);
        }
        let target_entity = self
            .world
            .entity(target)
            .ok_or(CombatRejectionReason::UnknownTarget)?;
        if !target_entity.is_alive() {
            return Err(CombatRejectionReason::TargetDead);
        }
        let skill = content
            .skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        let target_is_valid = match skill.target() {
            TargetRule::SelfOnly => actor == target,
            TargetRule::Friendly => actor_entity
                .faction()
                .is_friendly_to(target_entity.faction()),
            TargetRule::Hostile => actor_entity
                .faction()
                .is_hostile_to(target_entity.faction()),
        };
        if !target_is_valid {
            return Err(CombatRejectionReason::InvalidTarget);
        }
        if actor_entity
            .position()
            .distance_to(target_entity.position())
            > f64::from(skill.range_m())
        {
            return Err(CombatRejectionReason::OutOfRange);
        }
        if skill.requires_line_of_sight() && actor != target {
            match line_of_sight.get(actor, target) {
                None => return Err(CombatRejectionReason::LineOfSightUnavailable),
                Some(LineOfSight::Blocked) => {
                    return Err(CombatRejectionReason::LineOfSightBlocked);
                }
                Some(LineOfSight::Clear) => {}
                Some(LineOfSight::NotQueried) => {
                    return Err(CombatRejectionReason::LineOfSightUnavailable);
                }
            }
        }
        if actor_entity.mana().current_mp() < skill.mana_cost() {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        if check_readiness {
            let state = self
                .combatants
                .get(&actor)
                .ok_or(CombatRejectionReason::UnknownActor)?;
            if state.cast.is_some() {
                return Err(CombatRejectionReason::AlreadyCasting);
            }
            if self.tick < state.gcd_until_tick {
                return Err(CombatRejectionReason::GlobalCooldown);
            }
            if self.tick < state.recovery_until_tick {
                return Err(CombatRejectionReason::Recovery);
            }
            if state
                .cooldowns
                .get(skill_id)
                .is_some_and(|until| self.tick < *until)
            {
                return Err(CombatRejectionReason::Cooldown);
            }
        }
        Ok(())
    }

    pub(super) fn cancel_invalid_or_moved_casts(&mut self, events: &mut Vec<CombatEvent>) {
        let actors: Vec<_> = self.combatants.keys().copied().collect();
        for actor in actors {
            let Some(cast) = self
                .combatants
                .get(&actor)
                .and_then(|state| state.cast.as_ref())
                .cloned()
            else {
                continue;
            };
            let reason = match self.world.entity(actor) {
                None => Some(CastCancelReason::ActorDead),
                Some(entity) if !entity.is_alive() => Some(CastCancelReason::ActorDead),
                _ if self
                    .world
                    .entity(cast.target)
                    .is_none_or(|target| !target.is_alive()) =>
                {
                    Some(CastCancelReason::TargetUnavailable)
                }
                Some(entity)
                    if cast.interrupt_on_movement
                        && entity.position().distance_to(cast.start_position)
                            >= CAST_MOVEMENT_INTERRUPT_DISTANCE_M =>
                {
                    Some(CastCancelReason::Movement)
                }
                _ => None,
            };
            if let Some(reason) = reason
                && let Some(active) = self
                    .combatants
                    .get_mut(&actor)
                    .and_then(|state| state.cast.take())
            {
                events.push(CombatEvent::CastCancelled {
                    actor,
                    target: active.target,
                    skill_id: active.skill_id,
                    reason,
                });
            }
        }
    }

    pub(super) fn complete_due_casts(
        &mut self,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
        combat_events: &mut Vec<CombatEvent>,
    ) {
        let actors: Vec<_> = self.combatants.keys().copied().collect();
        for actor in actors {
            let due = self
                .combatants
                .get(&actor)
                .and_then(|state| state.cast.as_ref())
                .is_some_and(|cast| cast.completes_at_tick <= self.tick);
            if !due {
                continue;
            }
            let Some(cast) = self
                .combatants
                .get_mut(&actor)
                .and_then(|state| state.cast.take())
            else {
                continue;
            };
            match self.resolve_skill(
                actor,
                cast.target,
                &cast.skill_id,
                content,
                line_of_sight,
                events,
                internal_effects,
            ) {
                Ok(()) => combat_events.push(CombatEvent::CastCompleted {
                    actor,
                    target: cast.target,
                    skill_id: cast.skill_id,
                }),
                Err(reason) => combat_events.push(CombatEvent::CastCancelled {
                    actor,
                    target: cast.target,
                    skill_id: cast.skill_id,
                    reason: CastCancelReason::InvalidAtCompletion(reason),
                }),
            }
        }
    }

    // The shared executor needs the request, content, LOS snapshot, and both event streams.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn resolve_skill(
        &mut self,
        actor: EntityId,
        target: EntityId,
        skill_id: &str,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> Result<(), CombatRejectionReason> {
        self.validate_skill_request(actor, target, skill_id, content, line_of_sight, false)?;
        let skill = content
            .skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        let effects = content
            .effects_for_skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        if !self
            .world
            .mana_mut(actor)
            .expect("live actor has mana")
            .consume(skill.mana_cost())
        {
            return Err(CombatRejectionReason::NotEnoughMana);
        }

        for effect in effects {
            if self
                .world
                .entity(target)
                .is_none_or(|entity| !entity.is_alive())
            {
                break;
            }
            match effect {
                EffectDefinition::Damage { amount } => {
                    self.apply_damage_effect(
                        EffectAttribution {
                            source: actor,
                            skill_id: Some(skill_id),
                            status_id: None,
                        },
                        target,
                        amount,
                        content,
                        events,
                        internal_effects,
                    );
                }
                EffectDefinition::Heal { amount } => {
                    self.apply_heal_effect(
                        EffectAttribution {
                            source: actor,
                            skill_id: Some(skill_id),
                            status_id: None,
                        },
                        target,
                        amount,
                        content,
                        events,
                        internal_effects,
                    );
                }
                EffectDefinition::ApplyStatus { status_id } => {
                    self.apply_status_by_id(
                        content,
                        actor,
                        target,
                        &status_id,
                        Some(skill_id),
                        internal_effects,
                    );
                }
                EffectDefinition::RemoveStatus { status_id } => self.remove_status_effect(
                    content,
                    actor,
                    target,
                    &status_id,
                    Some(skill_id),
                    internal_effects,
                ),
                EffectDefinition::Cleanse { maximum_count } => self.cleanse_statuses(
                    content,
                    actor,
                    target,
                    maximum_count,
                    Some(skill_id),
                    internal_effects,
                ),
                EffectDefinition::RestoreMana { amount } => {
                    if let Some(mana) = self.world.mana_mut(target) {
                        let effective = mana.restore(amount);
                        internal_effects.push(InternalEffectEvent::ManaRestored {
                            source: actor,
                            target,
                            skill_id: Some(skill_id.to_owned()),
                            requested: amount,
                            effective,
                        });
                    }
                }
                EffectDefinition::ModifyThreat { mode } => {
                    self.apply_threat_effect(actor, target, mode, internal_effects)
                }
            }
        }

        let state = self
            .combatants
            .get_mut(&actor)
            .expect("live actor has combat state");
        state.cooldowns.insert(
            skill_id.to_owned(),
            self.tick.saturating_add(u64::from(skill.cooldown_ticks())),
        );
        state.recovery_until_tick = self.tick.saturating_add(u64::from(skill.recovery_ticks()));
        Ok(())
    }

    pub(super) fn apply_damage_effect(
        &mut self,
        attribution: EffectAttribution<'_>,
        target: EntityId,
        requested: u32,
        content: &ContentPack,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> u32 {
        if self
            .world
            .entity(target)
            .is_none_or(|entity| !entity.is_alive())
        {
            return 0;
        }
        let bonus = self
            .statuses
            .damage_bonus_basis_points(attribution.source, content);
        let boosted = scale_up(requested, bonus);
        let reduction = self
            .statuses
            .damage_reduction_basis_points(target, content)
            .min(10_000);
        let modified = scale_down(boosted, reduction);
        let (absorbed, depleted) = self.statuses.absorb_shields(target, modified);
        let hp_damage = modified.saturating_sub(absorbed);
        let effective = self
            .world
            .health_mut(target)
            .expect("live target has health")
            .apply_damage(hp_damage);
        events.push(SimulationEvent::Damaged {
            target,
            requested,
            effective,
        });
        internal_effects.push(InternalEffectEvent::Damage {
            source: attribution.source,
            target,
            skill_id: attribution.skill_id.map(str::to_owned),
            status_id: attribution.status_id.map(str::to_owned),
            requested,
            modified,
            absorbed,
            effective,
        });
        self.threats
            .record_hostile_damage(&self.world, attribution.source, target, effective);
        for (shield_source, depleted_status) in depleted {
            internal_effects.push(InternalEffectEvent::StatusRemoved {
                source: attribution.source,
                status_source: Some(shield_source),
                target,
                skill_id: attribution.skill_id.map(str::to_owned),
                status_id: depleted_status,
            });
        }
        if self
            .world
            .entity(target)
            .is_some_and(|entity| !entity.is_alive())
        {
            self.cleanup_actor_state(target, internal_effects);
        }
        effective
    }

    pub(super) fn apply_heal_effect(
        &mut self,
        attribution: EffectAttribution<'_>,
        target: EntityId,
        requested: u32,
        content: &ContentPack,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> u32 {
        if self
            .world
            .entity(target)
            .is_none_or(|entity| !entity.is_alive())
        {
            return 0;
        }
        let reduction = self
            .statuses
            .healing_reduction_basis_points(target, content)
            .min(10_000);
        let modified = scale_down(requested, reduction);
        let outcome = self
            .world
            .health_mut(target)
            .expect("live target has health")
            .apply_healing(modified);
        events.push(SimulationEvent::Healed {
            target,
            hp_before: outcome.hp_before(),
            hp_after: outcome.hp_after(),
            requested,
            effective: outcome.effective(),
            overheal: outcome.overheal(),
        });
        internal_effects.push(InternalEffectEvent::Heal {
            source: attribution.source,
            target,
            skill_id: attribution.skill_id.map(str::to_owned),
            status_id: attribution.status_id.map(str::to_owned),
            requested,
            modified,
            effective: outcome.effective(),
            overheal: outcome.overheal(),
        });
        self.threats
            .record_healing(&self.world, attribution.source, target, outcome.effective());
        outcome.effective()
    }

    fn apply_threat_effect(
        &mut self,
        source: EntityId,
        target: EntityId,
        mode: ThreatMode,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) {
        match mode {
            ThreatMode::Taunt { margin } => {
                if let Some((previous, current)) =
                    self.threats.taunt(&self.world, source, target, margin)
                {
                    internal_effects.push(InternalEffectEvent::ThreatModified {
                        source,
                        target,
                        previous,
                        current,
                        mode: ThreatMode::Taunt { margin },
                    });
                }
            }
            ThreatMode::Fade { basis_points } => {
                for (target, previous, current) in self.threats.fade(source, basis_points) {
                    internal_effects.push(InternalEffectEvent::ThreatModified {
                        source,
                        target,
                        previous,
                        current,
                        mode: ThreatMode::Fade { basis_points },
                    });
                }
            }
        }
    }
}

fn scale_up(amount: u32, bonus_basis_points: u128) -> u32 {
    let multiplier = 10_000_u128.saturating_add(bonus_basis_points);
    ((u128::from(amount).saturating_mul(multiplier)) / 10_000).min(u128::from(u32::MAX)) as u32
}

fn scale_down(amount: u32, reduction_basis_points: u128) -> u32 {
    let remaining = 10_000_u128.saturating_sub(reduction_basis_points.min(10_000));
    ((u128::from(amount).saturating_mul(remaining)) / 10_000).min(u128::from(u32::MAX)) as u32
}
