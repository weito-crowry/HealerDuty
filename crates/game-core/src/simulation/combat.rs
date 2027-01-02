use crate::content::{
    AttackRangeClass, EffectDefinition, SkillActivationKind, SkillCraftingEffect,
    SkillDamageFormula, SkillEffectScope, SkillHealingFormula, SkillRankEffectParameters,
    SkillSuccessFormula, ThreatMode,
};
use crate::{
    CastCancelReason, CombatEvent, CombatRejectionReason, ContentPack, Element, EntityId,
    GroundUnitId, InternalEffectEvent, LineOfSight, LineOfSightResults, SimulationEvent,
    TargetRule, WorldPosition,
};

use super::{
    CAST_MOVEMENT_INTERRUPT_DISTANCE_M, Simulation, ground::ground_unit_contains,
    magic::deterministic_matk_offset, magic::magic_attack_components_for_stats,
    magic::resolve_pre_renewal_magic_damage as resolve_pre_renewal_magic_formula,
    status::ShieldAbsorption,
};
use crate::formulas::pre_renewal::{
    CombatantKind, al_decagi_rate_basis_points, apply_physical_defense, magic_defense_components,
    physical_defense_roll_bounds,
};

#[derive(Clone, Copy)]
pub(super) struct EffectAttribution<'a> {
    pub source: EntityId,
    pub skill_id: Option<&'a str>,
    pub status_id: Option<&'a str>,
}

#[derive(Clone, Copy)]
pub(super) struct SkillRequestValidation<'a> {
    pub actor: EntityId,
    pub target: EntityId,
    pub skill_id: &'a str,
    pub requested_rank: Option<u8>,
    pub check_readiness: bool,
}

impl Simulation {
    pub(super) fn validate_ground_skill_request(
        &self,
        actor: EntityId,
        position: WorldPosition,
        skill_id: &str,
        requested_rank: Option<u8>,
        content: &ContentPack,
        space: &LineOfSightResults,
    ) -> Result<u8, CombatRejectionReason> {
        let actor_entity = self
            .world
            .entity(actor)
            .ok_or(CombatRejectionReason::UnknownActor)?;
        if !actor_entity.is_alive() {
            return Err(CombatRejectionReason::ActorDead);
        }
        let skill = content
            .skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        if skill.target() != TargetRule::GroundPosition {
            return Err(CombatRejectionReason::InvalidTarget);
        }
        if !self.practice_access
            && self
                .progression_character(actor)
                .is_some_and(|character| !character.knows_skill(skill_id))
        {
            return Err(CombatRejectionReason::SkillNotLearned);
        }
        let learned_rank = self
            .progression_character(actor)
            .map_or(1, |character| character.learned_skill_rank(skill_id));
        let skill_rank = requested_rank.unwrap_or_else(|| {
            self.progression_character(actor)
                .map_or(1, |character| character.selected_skill_rank(skill_id))
        });
        if skill_rank == 0
            || skill_rank > learned_rank && !self.practice_access
            || skill.rank_parameters(skill_rank).is_none()
        {
            return Err(CombatRejectionReason::SkillRankNotLearned);
        }
        let rank = skill
            .rank_parameters(skill_rank)
            .expect("rank was validated above");
        if !rank.execution_state().is_usable() {
            return Err(CombatRejectionReason::SkillEffectNotImplemented);
        }
        let ground = skill
            .ground_unit()
            .ok_or(CombatRejectionReason::InvalidTarget)?;
        if self.combat_session.rosters().is_some() && !self.actor_in_active_session(actor) {
            return Err(CombatRejectionReason::OutsideActiveSession);
        }

        let dx = f64::from(position.x() - actor_entity.position().x());
        let dz = f64::from(position.z() - actor_entity.position().z());
        if dx.hypot(dz) > f64::from(rank.range_m()) {
            return Err(CombatRejectionReason::OutOfRange);
        }
        let query = space
            .ground_position(actor, position)
            .ok_or(CombatRejectionReason::GroundPositionUnavailable)?;
        if !query.valid_ground() {
            return Err(CombatRejectionReason::InvalidGround);
        }
        match query.line_of_sight() {
            LineOfSight::Clear => {}
            LineOfSight::Blocked => return Err(CombatRejectionReason::LineOfSightBlocked),
            LineOfSight::NotQueried => {
                return Err(CombatRejectionReason::LineOfSightUnavailable);
            }
        }
        if ground.no_foot_set()
            && self.world.entities().iter().any(|snapshot| {
                self.world.entity(snapshot.id()).is_some_and(|entity| {
                    entity.is_alive()
                        && ground_unit_contains(position, ground.layout(), Some(entity.position()))
                })
            })
        {
            return Err(CombatRejectionReason::InvalidGround);
        }
        if self.ground_unit_overlaps(content, skill_id, position, ground.layout()) {
            return Err(CombatRejectionReason::GroundUnitOverlap);
        }
        if self.next_ground_unit_id.is_none_or(|id| id == 0) {
            return Err(CombatRejectionReason::GroundUnitIdExhausted);
        }
        if actor_entity.mana().current_mp() < rank.mana_cost() {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        if rank.hp_cost() > 0 && actor_entity.current_hp() <= rank.hp_cost() {
            return Err(CombatRejectionReason::NotEnoughHealth);
        }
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
        Ok(skill_rank)
    }

    pub(super) fn place_ground_skill(
        &mut self,
        actor: EntityId,
        position: WorldPosition,
        skill_id: &str,
        skill_rank: u8,
        content: &ContentPack,
        internal_effects: &mut Vec<InternalEffectEvent>,
        combat_events: &mut Vec<CombatEvent>,
    ) -> Result<GroundUnitId, CombatRejectionReason> {
        let skill = content
            .skill(skill_id)
            .expect("validated ground skill exists");
        let definition = skill
            .ground_unit()
            .expect("validated ground skill has unit metadata");
        let rank = skill
            .rank_parameters(skill_rank)
            .expect("validated ground skill rank exists");
        let id_raw = self
            .next_ground_unit_id
            .ok_or(CombatRejectionReason::GroundUnitIdExhausted)?;
        if id_raw == 0 {
            return Err(CombatRejectionReason::GroundUnitIdExhausted);
        }
        let owner_faction = self
            .world
            .entity(actor)
            .expect("validated ground unit owner exists")
            .faction();
        if !self
            .world
            .mana_mut(actor)
            .expect("validated ground unit owner has mana")
            .consume(rank.mana_cost())
        {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        internal_effects.push(InternalEffectEvent::ManaSpent {
            actor,
            amount: rank.mana_cost(),
        });
        let id = GroundUnitId::from_raw(id_raw);
        self.next_ground_unit_id = id_raw.checked_add(1);
        self.ground_units.insert(
            id,
            super::ground::GroundUnit::new(
                id,
                actor,
                owner_faction,
                skill_id.to_owned(),
                position,
                definition.layout(),
                self.tick
                    .saturating_add(u64::from(definition.duration_ticks())),
            ),
        );
        let state = self
            .combatants
            .get_mut(&actor)
            .expect("validated ground unit owner has combat state");
        state.gcd_until_tick = self.tick.saturating_add(u64::from(rank.gcd_ticks()));
        state.recovery_until_tick = self.tick.saturating_add(u64::from(rank.recovery_ticks()));
        state.cooldowns.insert(
            skill_id.to_owned(),
            self.tick.saturating_add(u64::from(rank.cooldown_ticks())),
        );
        combat_events.push(CombatEvent::GroundUnitPlaced {
            actor,
            ground_unit_id: id,
            skill_id: skill_id.to_owned(),
        });
        Ok(id)
    }

    fn ground_unit_overlaps(
        &self,
        content: &ContentPack,
        skill_id: &str,
        position: WorldPosition,
        layout: u8,
    ) -> bool {
        let Some(skill) = content.skill(skill_id) else {
            return true;
        };
        let Some(definition) = skill.ground_unit() else {
            return true;
        };
        self.ground_units.values().any(|existing| {
            let old_definition = content
                .skill(existing.skill_id())
                .and_then(|old| old.ground_unit());
            let conflict = definition.no_overlap()
                || old_definition.is_some_and(|old| old.no_overlap())
                || definition
                    .conflict_skill_ids()
                    .iter()
                    .any(|candidate| candidate == existing.skill_id())
                || (definition.no_reiteration() && existing.skill_id() == skill_id)
                || old_definition.is_some_and(|old| {
                    old.conflict_skill_ids()
                        .iter()
                        .any(|candidate| candidate == skill_id)
                });
            if !conflict {
                return false;
            }
            let half_width = f64::from(layout.saturating_mul(2).saturating_add(1)) * 0.5;
            let old_half_width =
                f64::from(existing.layout().saturating_mul(2).saturating_add(1)) * 0.5;
            let dx = f64::from(position.x() - existing.position().x()).abs();
            let dz = f64::from(position.z() - existing.position().z()).abs();
            dx < half_width + old_half_width && dz < half_width + old_half_width
        })
    }

    pub(super) fn apply_pre_scaled_attack_damage_effect(
        &mut self,
        attribution: EffectAttribution<'_>,
        target: EntityId,
        requested: u32,
        attack_range_class: AttackRangeClass,
        content: &ContentPack,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> Option<u32> {
        if attack_range_class == AttackRangeClass::Long
            && self.emit_pneuma_blocked_feedback(attribution, target, content, internal_effects)
        {
            return None;
        }
        Some(self.apply_pre_scaled_damage_effect(
            attribution,
            target,
            requested,
            content,
            events,
            internal_effects,
        ))
    }

    pub(super) fn apply_attack_damage_effect(
        &mut self,
        attribution: EffectAttribution<'_>,
        target: EntityId,
        requested: u32,
        attack_range_class: AttackRangeClass,
        content: &ContentPack,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> Option<u32> {
        if attack_range_class == AttackRangeClass::Long
            && self.emit_pneuma_blocked_feedback(attribution, target, content, internal_effects)
        {
            return None;
        }
        Some(self.apply_damage_effect(
            attribution,
            target,
            requested,
            content,
            events,
            internal_effects,
        ))
    }

    fn emit_pneuma_blocked_feedback(
        &self,
        attribution: EffectAttribution<'_>,
        target: EntityId,
        content: &ContentPack,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> bool {
        let Some(unit) = self.ground_units.values().find(|unit| {
            unit.skill_id() == "al_pneuma"
                && content
                    .skill(unit.skill_id())
                    .and_then(|skill| skill.ground_unit())
                    .is_some_and(|definition| {
                        definition.no_enemy()
                            && self.world.entity(target).is_some_and(|victim| {
                                !unit.owner_faction().is_hostile_to(victim.faction())
                            })
                    })
                && ground_unit_contains(
                    unit.position(),
                    unit.layout(),
                    self.world.entity(target).map(|entity| entity.position()),
                )
        }) else {
            return false;
        };
        internal_effects.push(InternalEffectEvent::AttackBlocked {
            source: attribution.source,
            target,
            skill_id: attribution.skill_id.map(str::to_owned),
            ground_skill_id: unit.skill_id().to_owned(),
        });
        true
    }

    pub(super) fn resolve_pre_renewal_magic_damage(
        &self,
        content: &ContentPack,
        actor: EntityId,
        target: EntityId,
        skill_id: &str,
        skill_rank: u8,
        effect_amount: u32,
        rank_effect: SkillRankEffectParameters,
        damage_element: Option<Element>,
    ) -> Result<u32, CombatRejectionReason> {
        let attacker_stats = self.actor_effective_stats(content, actor);
        let target_stats = self.actor_effective_stats(content, target);
        let status_magic_attack = self.statuses.magic_attack_bonus(actor, content);
        let attack = magic_attack_components_for_stats(attacker_stats, 0, status_magic_attack)
            .map_err(CombatRejectionReason::from)?;
        let offset = deterministic_matk_offset(
            self.tick,
            actor,
            target,
            skill_id,
            skill_rank,
            attack.total_range,
        )
        .map_err(CombatRejectionReason::from)?;
        let magic_damage = resolve_pre_renewal_magic_formula(
            attack,
            magic_defense_components(target_stats, 0),
            effect_amount,
            rank_effect.power_basis_points(),
            rank_effect.flat_amount(),
            offset,
        )
        .map_err(CombatRejectionReason::from)?;
        if damage_element != Some(Element::Holy) {
            return Ok(magic_damage);
        }
        let (_, defense_element, defense_level) = self.actor_race_element(content, target);
        crate::formulas::pre_renewal::holy_attribute_damage(
            magic_damage,
            defense_element,
            defense_level,
        )
        .ok_or(CombatRejectionReason::UnknownSkill)
    }

    pub(super) fn validate_skill_request(
        &self,
        request: SkillRequestValidation<'_>,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
    ) -> Result<u8, CombatRejectionReason> {
        let SkillRequestValidation {
            actor,
            target,
            skill_id,
            requested_rank,
            check_readiness,
        } = request;
        let actor_entity = self
            .world
            .entity(actor)
            .ok_or(CombatRejectionReason::UnknownActor)?;
        if !actor_entity.is_alive() {
            return Err(CombatRejectionReason::ActorDead);
        }
        let skill = content
            .skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        if !self.practice_access
            && self
                .progression_character(actor)
                .is_some_and(|character| !character.knows_skill(skill_id))
        {
            return Err(CombatRejectionReason::SkillNotLearned);
        }
        let learned_rank = self
            .progression_character(actor)
            .map_or(1, |character| character.learned_skill_rank(skill_id));
        if skill.activation() == SkillActivationKind::Passive {
            return Err(CombatRejectionReason::PassiveSkillCannotBeActivated);
        }
        let skill_rank = requested_rank.unwrap_or_else(|| {
            self.progression_character(actor)
                .map_or(1, |character| character.selected_skill_rank(skill_id))
        });
        if skill_rank == 0
            || skill.rank_parameters(skill_rank).is_none()
            || (!self.practice_access && skill_rank > learned_rank)
        {
            return Err(CombatRejectionReason::SkillRankNotLearned);
        }
        let rank_parameters = skill
            .rank_parameters(skill_rank)
            .expect("rank was validated above");
        if !rank_parameters.execution_state().is_usable() {
            return Err(CombatRejectionReason::SkillEffectNotImplemented);
        }
        let target_entity = self
            .world
            .entity(target)
            .ok_or(CombatRejectionReason::UnknownTarget)?;
        if self.combat_session.rosters().is_some()
            && (!self.actor_in_active_session(actor) || !self.actor_in_active_session(target))
        {
            return Err(CombatRejectionReason::OutsideActiveSession);
        }
        if matches!(skill.target(), TargetRule::FriendlyKnockedOut) {
            if target_entity.is_alive() {
                return Err(CombatRejectionReason::TargetNotKnockedOut);
            }
            if target == actor
                || !actor_entity
                    .faction()
                    .is_friendly_to(target_entity.faction())
            {
                return Err(CombatRejectionReason::InvalidTarget);
            }
            if target_entity.maximum_hp() == 0 {
                return Err(CombatRejectionReason::TargetCannotBeRevived);
            }
        } else if !target_entity.is_alive() {
            return Err(CombatRejectionReason::TargetDead);
        }
        let target_is_valid = match skill.target() {
            TargetRule::SelfOnly => actor == target,
            TargetRule::Friendly => actor_entity
                .faction()
                .is_friendly_to(target_entity.faction()),
            TargetRule::FriendlyOrUndeadHostile => {
                let friendly = actor_entity
                    .faction()
                    .is_friendly_to(target_entity.faction());
                let hostile = actor_entity
                    .faction()
                    .is_hostile_to(target_entity.faction());
                if self.actor_is_player(actor) {
                    let undead =
                        self.actor_is_undead(content, target, crate::DEFAULT_UNDEAD_DETECTION);
                    (friendly && !undead) || (hostile && undead)
                } else {
                    friendly
                }
            }
            TargetRule::FriendlyOrDemonOrUndeadHostile => {
                let friendly = actor_entity
                    .faction()
                    .is_friendly_to(target_entity.faction());
                let hostile = actor_entity
                    .faction()
                    .is_hostile_to(target_entity.faction());
                let (race, element, _) = self.actor_race_element(content, target);
                let demon_or_undead =
                    crate::is_undead_or_demon(race, element, crate::DEFAULT_UNDEAD_DETECTION);
                friendly || (hostile && demon_or_undead)
            }
            TargetRule::FriendlyKnockedOut => {
                actor != target
                    && !target_entity.is_alive()
                    && actor_entity
                        .faction()
                        .is_friendly_to(target_entity.faction())
            }
            TargetRule::Hostile => actor_entity
                .faction()
                .is_hostile_to(target_entity.faction()),
            TargetRule::GroundPosition => false,
        };
        if !target_is_valid {
            return Err(CombatRejectionReason::InvalidTarget);
        }
        if skill.crafting_effect() == Some(SkillCraftingEffect::AquaBenedicta) {
            let position = actor_entity.position();
            let terrain = line_of_sight
                .terrain_attributes(actor, position)
                .ok_or(CombatRejectionReason::TerrainQueryUnavailable)?;
            if !terrain.water() {
                return Err(CombatRejectionReason::WaterRequired);
            }
            let character = self
                .progression_character(actor)
                .ok_or(CombatRejectionReason::EmptyBottleNotOwned)?;
            if character
                .inventory()
                .get("empty_bottle")
                .copied()
                .unwrap_or(0)
                == 0
            {
                return Err(CombatRejectionReason::EmptyBottleNotOwned);
            }
            let product_stack_cap = content
                .item("holy_water")
                .and_then(|item| item.stack_cap())
                .ok_or(CombatRejectionReason::SkillEffectNotImplemented)?;
            if character
                .inventory()
                .get("holy_water")
                .copied()
                .unwrap_or(0)
                >= product_stack_cap
            {
                return Err(CombatRejectionReason::InventoryCapacityExceeded);
            }
        }
        if actor_entity
            .position()
            .distance_to(target_entity.position())
            > f64::from(rank_parameters.range_m())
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
        if actor_entity.mana().current_mp() < rank_parameters.mana_cost() {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        if rank_parameters.hp_cost() > 0 && actor_entity.current_hp() <= rank_parameters.hp_cost() {
            return Err(CombatRejectionReason::NotEnoughHealth);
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
        Ok(skill_rank)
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
                _ => {
                    let target_is_unavailable = cast.area.is_none()
                        && self.world.entity(cast.target).is_none_or(|target| {
                            match cast.target_rule {
                                TargetRule::FriendlyKnockedOut => target.is_alive(),
                                _ => !target.is_alive(),
                            }
                        });
                    if target_is_unavailable {
                        Some(CastCancelReason::TargetUnavailable)
                    } else {
                        match self.world.entity(actor) {
                            Some(entity)
                                if cast.interrupt_on_movement
                                    && entity.position().distance_to(cast.start_position)
                                        >= CAST_MOVEMENT_INTERRUPT_DISTANCE_M =>
                            {
                                Some(CastCancelReason::Movement)
                            }
                            _ => None,
                        }
                    }
                }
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
            let result = if let (Some(position), Some(destination)) =
                (cast.ground_position, cast.warp_destination.clone())
            {
                self.complete_warp_portal_cast(
                    actor,
                    cast.skill_rank,
                    position,
                    destination,
                    content,
                    line_of_sight,
                    internal_effects,
                    combat_events,
                )
            } else if let Some(area) = cast.area {
                self.resolve_area_cast(
                    actor,
                    &cast.skill_id,
                    cast.skill_rank,
                    area,
                    content,
                    line_of_sight,
                )
                .map(|(area_events, area_internal_effects)| {
                    events.extend(area_events);
                    internal_effects.extend(area_internal_effects);
                })
            } else {
                self.resolve_skill(
                    actor,
                    cast.target,
                    &cast.skill_id,
                    cast.skill_rank,
                    content,
                    line_of_sight,
                    events,
                    internal_effects,
                )
            };
            match result {
                Ok(()) => combat_events.push(CombatEvent::CastCompleted {
                    actor,
                    target: cast.target,
                    skill_id: cast.skill_id,
                    skill_rank: cast.skill_rank,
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
        skill_rank: u8,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> Result<(), CombatRejectionReason> {
        self.validate_skill_request(
            SkillRequestValidation {
                actor,
                target,
                skill_id,
                requested_rank: Some(skill_rank),
                check_readiness: false,
            },
            content,
            line_of_sight,
        )?;
        let skill = content
            .skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        let rank_parameters = skill
            .rank_parameters(skill_rank)
            .ok_or(CombatRejectionReason::SkillRankNotLearned)?;
        if skill.crafting_effect() == Some(SkillCraftingEffect::AquaBenedicta) {
            return self.resolve_aqua_benedicta(actor, rank_parameters, content, internal_effects);
        }
        let effects = content
            .effects_for_skill_rank(skill_id, skill_rank)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        let pre_renewal_al_heal = if skill.healing_formula()
            == Some(SkillHealingFormula::PreRenewalAlHeal)
        {
            let (base_level, effective_intelligence) =
                self.progression_character(actor).map_or_else(
                    || {
                        (
                            1,
                            self.actor_effective_stats(content, actor)
                                .intelligence()
                                .min(u32::from(u16::MAX)) as u16,
                        )
                    },
                    |character| {
                        (
                            character.base_level(),
                            self.actor_effective_stats(content, actor)
                                .intelligence()
                                .min(u32::from(u16::MAX)) as u16,
                        )
                    },
                );
            Some(
                crate::formulas::pre_renewal::al_heal(
                    base_level,
                    effective_intelligence,
                    skill_rank,
                )
                .expect("validated AL_HEAL rank and progression stats are in formula range")
                .amount,
            )
        } else {
            None
        };
        let pre_renewal_magic_damage =
            if skill.damage_formula() == Some(SkillDamageFormula::PreRenewalMagic) {
                let Some(EffectDefinition::Damage { amount }) = effects.first() else {
                    return Err(CombatRejectionReason::UnknownSkill);
                };
                Some(self.resolve_pre_renewal_magic_damage(
                    content,
                    actor,
                    target,
                    skill_id,
                    skill_rank,
                    *amount,
                    rank_parameters.effect(),
                    skill.damage_element(),
                )?)
            } else {
                None
            };
        let pre_renewal_physical_damage =
            if skill.damage_formula() == Some(SkillDamageFormula::PreRenewalPhysical) {
                let Some(EffectDefinition::Damage { amount }) = effects.first() else {
                    return Err(CombatRejectionReason::UnknownSkill);
                };
                Some(self.resolve_pre_renewal_physical_damage(
                    actor,
                    target,
                    skill_rank,
                    *amount,
                    rank_parameters.effect(),
                    content,
                )?)
            } else {
                None
            };
        if rank_parameters.hp_cost() > 0
            && self
                .world
                .entity(actor)
                .is_none_or(|entity| entity.current_hp() <= rank_parameters.hp_cost())
        {
            return Err(CombatRejectionReason::NotEnoughHealth);
        }
        if !self
            .world
            .mana_mut(actor)
            .expect("live actor has mana")
            .consume(rank_parameters.mana_cost())
        {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        internal_effects.push(InternalEffectEvent::ManaSpent {
            actor,
            amount: rank_parameters.mana_cost(),
        });
        if rank_parameters.hp_cost() > 0 {
            let health = self.world.health_mut(actor).expect("live actor has health");
            let spent = health.apply_damage(rank_parameters.hp_cost());
            debug_assert_eq!(spent, rank_parameters.hp_cost());
        }

        if skill.effect_scope() == SkillEffectScope::SingleTarget {
            for effect in effects {
                if !matches!(effect, EffectDefinition::Revive { .. })
                    && self
                        .world
                        .entity(target)
                        .is_none_or(|entity| !entity.is_alive())
                {
                    continue;
                }
                match effect {
                    EffectDefinition::Damage { amount } => {
                        let attribution = EffectAttribution {
                            source: actor,
                            skill_id: Some(skill_id),
                            status_id: None,
                        };
                        if let Some(damage) = pre_renewal_magic_damage {
                            self.apply_pre_scaled_damage_effect(
                                attribution,
                                target,
                                damage,
                                content,
                                events,
                                internal_effects,
                            );
                        } else if let Some(damage) = pre_renewal_physical_damage {
                            self.apply_pre_scaled_attack_damage_effect(
                                attribution,
                                target,
                                damage,
                                skill
                                    .attack_range_class()
                                    .unwrap_or(AttackRangeClass::Short),
                                content,
                                events,
                                internal_effects,
                            );
                        } else if let Some(attack_range_class) = skill.attack_range_class() {
                            self.apply_attack_damage_effect(
                                attribution,
                                target,
                                amount,
                                attack_range_class,
                                content,
                                events,
                                internal_effects,
                            );
                        } else {
                            self.apply_damage_effect(
                                attribution,
                                target,
                                amount,
                                content,
                                events,
                                internal_effects,
                            );
                        }
                    }
                    EffectDefinition::Heal { amount } => {
                        let attribution = EffectAttribution {
                            source: actor,
                            skill_id: Some(skill_id),
                            status_id: None,
                        };
                        if let Some(formula_amount) = pre_renewal_al_heal {
                            if skill.target() == TargetRule::FriendlyOrUndeadHostile
                                && self.actor_is_player(actor)
                                && self
                                    .world
                                    .entity(actor)
                                    .zip(self.world.entity(target))
                                    .is_some_and(|(source, victim)| {
                                        source.faction().is_hostile_to(victim.faction())
                                    })
                            {
                                let (_, element, element_level) =
                                    self.actor_race_element(content, target);
                                let damage = crate::formulas::pre_renewal::holy_attribute_damage(
                                    formula_amount,
                                    element,
                                    element_level,
                                )
                                .expect("monster element level is validated by content");
                                self.apply_pre_scaled_damage_effect(
                                    attribution,
                                    target,
                                    damage,
                                    content,
                                    events,
                                    internal_effects,
                                );
                            } else {
                                self.apply_pre_scaled_heal_effect(
                                    attribution,
                                    target,
                                    formula_amount,
                                    content,
                                    events,
                                    internal_effects,
                                );
                            }
                        } else {
                            self.apply_heal_effect(
                                attribution,
                                target,
                                amount,
                                content,
                                events,
                                internal_effects,
                            );
                        }
                    }
                    EffectDefinition::Revive {
                        hp_percent,
                        mp_percent,
                    } => self.apply_revive_effect(
                        actor,
                        target,
                        skill_id,
                        hp_percent,
                        mp_percent,
                        internal_effects,
                    )?,
                    EffectDefinition::ApplyStatus { status_id } => {
                        if !self.status_application_succeeds(
                            content,
                            skill.success_formula(),
                            actor,
                            target,
                            skill_rank,
                        ) {
                            continue;
                        }
                        let cleared_player_status = if status_id == "al_blessing"
                            && self.actor_is_player(target)
                            && self.statuses.has(target, "curse")
                        {
                            self.remove_status_by_id(
                                content,
                                actor,
                                target,
                                "curse",
                                Some(skill_id),
                                internal_effects,
                            )
                        } else if status_id == "al_blessing"
                            && self.actor_is_player(target)
                            && self.statuses.has(target, "stone")
                        {
                            self.remove_status_by_id(
                                content,
                                actor,
                                target,
                                "stone",
                                Some(skill_id),
                                internal_effects,
                            )
                        } else {
                            false
                        };
                        if !cleared_player_status {
                            let mut duration = rank_parameters.effect().duration_ticks();
                            if status_id == "decrease_agi" && self.actor_is_player(target) {
                                duration /= 2;
                            }
                            self.apply_status_by_id_with_rank(
                                content,
                                actor,
                                target,
                                &status_id,
                                Some(skill_id),
                                skill_rank,
                                (duration > 0).then_some(duration),
                                internal_effects,
                            );
                        }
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
                    EffectDefinition::PassiveSpRecovery { .. }
                    | EffectDefinition::MaceWeaponAttack { .. } => {
                        return Err(CombatRejectionReason::PassiveSkillCannotBeActivated);
                    }
                }
            }
        } else {
            let Some(EffectDefinition::ApplyStatus { status_id }) = effects.first() else {
                return Err(CombatRejectionReason::UnknownSkill);
            };
            for effect_target in self.skill_area_targets(
                actor,
                skill.effect_scope(),
                rank_parameters.range_m(),
                skill.requires_line_of_sight(),
                content,
                line_of_sight,
            ) {
                if !self.status_application_succeeds(
                    content,
                    skill.success_formula(),
                    actor,
                    effect_target,
                    skill_rank,
                ) {
                    continue;
                }
                self.apply_status_by_id_with_rank(
                    content,
                    actor,
                    effect_target,
                    status_id,
                    Some(skill_id),
                    skill_rank,
                    (rank_parameters.effect().duration_ticks() > 0)
                        .then_some(rank_parameters.effect().duration_ticks()),
                    internal_effects,
                );
            }
        }

        let state = self
            .combatants
            .get_mut(&actor)
            .expect("live actor has combat state");
        state.cooldowns.insert(
            skill_id.to_owned(),
            self.tick
                .saturating_add(u64::from(rank_parameters.cooldown_ticks())),
        );
        state.recovery_until_tick = self
            .tick
            .saturating_add(u64::from(rank_parameters.recovery_ticks()));
        Ok(())
    }

    fn resolve_aqua_benedicta(
        &mut self,
        actor: EntityId,
        rank_parameters: &crate::SkillRankParameters,
        content: &ContentPack,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> Result<(), CombatRejectionReason> {
        let stack_cap = content
            .item("holy_water")
            .and_then(|item| item.stack_cap())
            .ok_or(CombatRejectionReason::SkillEffectNotImplemented)?;
        let mut updated = self
            .progression_character(actor)
            .cloned()
            .ok_or(CombatRejectionReason::EmptyBottleNotOwned)?;
        if !updated.consume_inventory_item("empty_bottle") {
            return Err(CombatRejectionReason::EmptyBottleNotOwned);
        }
        updated
            .add_inventory_stack("holy_water", 1, stack_cap)
            .map_err(|_| CombatRejectionReason::InventoryCapacityExceeded)?;
        if !self
            .world
            .mana_mut(actor)
            .expect("live actor has mana")
            .consume(rank_parameters.mana_cost())
        {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        self.progression.insert(actor, updated);
        internal_effects.push(InternalEffectEvent::ManaSpent {
            actor,
            amount: rank_parameters.mana_cost(),
        });
        let state = self
            .combatants
            .get_mut(&actor)
            .expect("live actor has combat state");
        state.cooldowns.insert(
            "al_holywater".to_owned(),
            self.tick
                .saturating_add(u64::from(rank_parameters.cooldown_ticks())),
        );
        state.recovery_until_tick = self
            .tick
            .saturating_add(u64::from(rank_parameters.recovery_ticks()));
        Ok(())
    }

    fn status_application_succeeds(
        &self,
        content: &ContentPack,
        formula: Option<SkillSuccessFormula>,
        actor: EntityId,
        target: EntityId,
        rank: u8,
    ) -> bool {
        match formula {
            None => true,
            Some(SkillSuccessFormula::PreRenewalDecreaseAgi) => {
                let caster_base_level = self
                    .progression_character(actor)
                    .map_or(1, |caster| caster.base_level());
                let target_mdef =
                    magic_defense_components(self.actor_effective_stats(content, target), 0)
                        .hard
                        .min(u64::from(u32::MAX)) as u32;
                let Some(rate) = al_decagi_rate_basis_points(
                    rank,
                    u16::from(caster_base_level),
                    self.actor_effective_stats(content, actor).intelligence(),
                    target_mdef,
                ) else {
                    return false;
                };
                rate >= 10_000 || deterministic_status_roll(self.tick, actor, target, rank) < rate
            }
            Some(SkillSuccessFormula::PreRenewalSignumCrucis) => {
                if self.actor_is_player(target)
                    || !self.actor_qualifies_as_demon_or_undead(content, target)
                {
                    return false;
                }
                let rate = crate::formulas::pre_renewal::signum_crucis_rate_basis_points(
                    self.actor_base_level(content, actor),
                    self.actor_base_level(content, target),
                    rank,
                );
                rate >= 10_000 || deterministic_status_roll(self.tick, actor, target, rank) < rate
            }
        }
    }

    pub(super) fn resolve_pre_renewal_physical_damage(
        &self,
        actor: EntityId,
        target: EntityId,
        skill_rank: u8,
        amount: u32,
        rank_effect: crate::SkillRankEffectParameters,
        content: &ContentPack,
    ) -> Result<u32, CombatRejectionReason> {
        let progressed = self.scale_progression_effect(actor, amount, content, false);
        let ranked = (u128::from(progressed)
            .saturating_mul(u128::from(rank_effect.power_basis_points()))
            / 10_000)
            .saturating_add(u128::from(rank_effect.flat_amount()))
            .min(u128::from(u32::MAX)) as u32;
        let raw_damage = ranked.saturating_add(
            self.demon_bane_bonus(content, actor, target)
                .min(u64::from(u32::MAX)) as u32,
        );
        let target_stats = self.actor_effective_stats(content, target);
        let target_kind = if self.actor_is_player(target) {
            CombatantKind::Player
        } else {
            CombatantKind::NonPlayer
        };
        let bounds = physical_defense_roll_bounds(target_kind, target_stats.vitality());
        let roll_domain = bounds.maximum_roll + u64::from(bounds.maximum_is_inclusive);
        let roll = if roll_domain == 0 {
            0
        } else {
            u64::from(deterministic_status_roll(
                self.tick, actor, target, skill_rank,
            )) % roll_domain
        };
        let defense = self
            .physical_defense_for_attack(content, actor, target, 0, roll)
            .ok_or(CombatRejectionReason::CombatFormulaOutOfRange)?;
        let stages = apply_physical_defense(u64::from(raw_damage), defense);
        let result = stages.after_soft.max(1).min(i128::from(u32::MAX)) as u32;
        Ok(result)
    }

    fn skill_area_targets(
        &self,
        actor: EntityId,
        scope: SkillEffectScope,
        radius_m: u16,
        requires_line_of_sight: bool,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
    ) -> Vec<EntityId> {
        let Some(caster) = self.world.entity(actor) else {
            return Vec::new();
        };
        let mut candidates = match scope {
            SkillEffectScope::SingleTarget => vec![actor],
            SkillEffectScope::PartyArea => self
                .party_roster
                .iter()
                .copied()
                .chain(std::iter::once(actor))
                .collect(),
            SkillEffectScope::HostileArea => self
                .world
                .entities()
                .into_iter()
                .map(|entity| entity.id())
                .collect(),
        };
        candidates.sort_unstable();
        candidates.dedup();
        candidates
            .into_iter()
            .filter(|candidate| {
                let Some(target) = self.world.entity(*candidate) else {
                    return false;
                };
                if !target.is_alive()
                    || (radius_m != 0 || scope != SkillEffectScope::PartyArea)
                        && caster.position().distance_to(target.position()) > f64::from(radius_m)
                {
                    return false;
                }
                if requires_line_of_sight
                    && *candidate != actor
                    && line_of_sight.get(actor, *candidate) != Some(LineOfSight::Clear)
                {
                    return false;
                }
                match scope {
                    SkillEffectScope::SingleTarget => true,
                    SkillEffectScope::PartyArea => {
                        caster.faction().is_friendly_to(target.faction())
                    }
                    SkillEffectScope::HostileArea => {
                        caster.faction().is_hostile_to(target.faction())
                            && !self.actor_is_player(*candidate)
                            && {
                                let (race, element, _) =
                                    self.actor_race_element(content, *candidate);
                                crate::is_undead_or_demon(
                                    race,
                                    element,
                                    crate::DEFAULT_UNDEAD_DETECTION,
                                )
                            }
                    }
                }
            })
            .collect()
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
        self.apply_damage_effect_inner(
            attribution,
            target,
            requested,
            content,
            events,
            internal_effects,
            true,
        )
    }

    /// Applies an amount already produced by a combat formula, then uses the common status,
    /// shield, threat, HP-transition, event and report path without scaling its source stat twice.
    pub(super) fn apply_pre_scaled_damage_effect(
        &mut self,
        attribution: EffectAttribution<'_>,
        target: EntityId,
        requested: u32,
        content: &ContentPack,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> u32 {
        self.apply_damage_effect_inner(
            attribution,
            target,
            requested,
            content,
            events,
            internal_effects,
            false,
        )
    }

    fn apply_damage_effect_inner(
        &mut self,
        attribution: EffectAttribution<'_>,
        target: EntityId,
        requested: u32,
        content: &ContentPack,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
        scale_source_progression: bool,
    ) -> u32 {
        if self
            .world
            .entity(target)
            .is_none_or(|entity| !entity.is_alive())
        {
            return 0;
        }
        let requested = if scale_source_progression {
            self.scale_progression_effect(attribution.source, requested, content, false)
        } else {
            requested
        };
        let bonus = self
            .statuses
            .damage_bonus_basis_points(attribution.source, content);
        let boosted = scale_up(requested, bonus);
        let reduction = self
            .statuses
            .damage_reduction_basis_points(target, content)
            .min(10_000);
        let modified = scale_down(boosted, reduction);
        let ShieldAbsorption {
            total_absorbed: absorbed,
            by_source: absorbed_by_source,
            depleted,
        } = self.statuses.absorb_shields(target, modified);
        let hp_damage = modified.saturating_sub(absorbed);
        let (hp_before, effective, hp_after) = {
            let health = self
                .world
                .health_mut(target)
                .expect("live target has health");
            let hp_before = health.current_hp();
            let effective = health.apply_damage(hp_damage);
            (hp_before, effective, health.current_hp())
        };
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
        for (shield_source, status_id, amount) in absorbed_by_source {
            internal_effects.push(InternalEffectEvent::ShieldAbsorbed {
                source: shield_source,
                target,
                status_id,
                amount,
            });
        }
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
        self.record_health_transition(target, hp_before, hp_after, None, true, internal_effects);
        effective
    }

    fn apply_revive_effect(
        &mut self,
        source: EntityId,
        target: EntityId,
        skill_id: &str,
        hp_percent: u8,
        mp_percent: u8,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> Result<(), CombatRejectionReason> {
        let target_entity = self
            .world
            .entity(target)
            .ok_or(CombatRejectionReason::UnknownTarget)?;
        if target_entity.is_alive() {
            // A previous Revive effect in this ordered list already completed.
            return Ok(());
        }
        let maximum_hp = target_entity.maximum_hp();
        if maximum_hp == 0 {
            return Err(CombatRejectionReason::TargetCannotBeRevived);
        }
        let maximum_mp = target_entity.mana().maximum_mp();
        let hp_after = ((u64::from(maximum_hp) * u64::from(hp_percent)) / 100)
            .max(1)
            .min(u64::from(maximum_hp)) as u32;
        let mp_after = ((u64::from(maximum_mp) * u64::from(mp_percent)) / 100) as u32;
        if !self
            .world
            .health_mut(target)
            .expect("validated revive target has health")
            .revive(hp_after)
        {
            return Ok(());
        }
        let mp_restored = self
            .world
            .mana_mut(target)
            .expect("validated revive target has mana")
            .set_for_revive(mp_after);
        self.record_health_transition(target, 0, hp_after, Some(source), true, internal_effects);
        internal_effects.push(InternalEffectEvent::ManaRestored {
            source,
            target,
            skill_id: Some(skill_id.to_owned()),
            requested: mp_after,
            effective: mp_restored,
        });
        internal_effects.push(InternalEffectEvent::ReviveApplied {
            source,
            target,
            skill_id: skill_id.to_owned(),
            hp_restored: hp_after,
            mp_restored,
        });
        Ok(())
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
        self.apply_heal_effect_inner(
            attribution,
            target,
            requested,
            content,
            events,
            internal_effects,
            true,
        )
    }

    /// Applies a formula result through the common healing status, threat, report and feedback
    /// path without applying the separate progression healing-power multiplier a second time.
    pub(super) fn apply_pre_scaled_heal_effect(
        &mut self,
        attribution: EffectAttribution<'_>,
        target: EntityId,
        requested: u32,
        content: &ContentPack,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> u32 {
        self.apply_heal_effect_inner(
            attribution,
            target,
            requested,
            content,
            events,
            internal_effects,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_heal_effect_inner(
        &mut self,
        attribution: EffectAttribution<'_>,
        target: EntityId,
        requested: u32,
        content: &ContentPack,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
        scale_progression: bool,
    ) -> u32 {
        if self
            .world
            .entity(target)
            .is_none_or(|entity| !entity.is_alive())
        {
            return 0;
        }
        let requested = if scale_progression {
            self.scale_progression_effect(attribution.source, requested, content, true)
        } else {
            requested
        };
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
                    self.threat_targets.insert(target, source);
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

fn deterministic_status_roll(tick: u64, actor: EntityId, target: EntityId, rank: u8) -> u32 {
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

fn scale_up(amount: u32, bonus_basis_points: u128) -> u32 {
    let multiplier = 10_000_u128.saturating_add(bonus_basis_points);
    ((u128::from(amount).saturating_mul(multiplier)) / 10_000).min(u128::from(u32::MAX)) as u32
}

fn scale_down(amount: u32, reduction_basis_points: u128) -> u32 {
    let remaining = 10_000_u128.saturating_sub(reduction_basis_points.min(10_000));
    ((u128::from(amount).saturating_mul(remaining)) / 10_000).min(u128::from(u32::MAX)) as u32
}
