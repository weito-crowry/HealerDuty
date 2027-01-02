use serde::de::Error as DeError;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet};

use super::combat::EffectAttribution;
use crate::progression::SignedStatModifiers;
use crate::{BaseStat, ContentPack, InternalEffectEvent, Simulation, SimulationEvent};
use crate::{EntityId, StatusClassification, StatusDefinition, StatusModifier, StatusStacking};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatusObservation {
    id: String,
    display_name: String,
    description: Option<String>,
    classification: StatusClassification,
    remaining_ticks: u64,
    permanent: bool,
    stacks: u8,
    remaining_shield: Option<u64>,
}

impl StatusObservation {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub const fn classification(&self) -> StatusClassification {
        self.classification
    }

    pub const fn remaining_ticks(&self) -> u64 {
        self.remaining_ticks
    }

    pub const fn permanent(&self) -> bool {
        self.permanent
    }

    pub const fn stacks(&self) -> u8 {
        self.stacks
    }

    pub const fn remaining_shield(&self) -> Option<u64> {
        self.remaining_shield
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
struct StatusKey {
    target: EntityId,
    status_id: String,
    source: EntityId,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct StatusInstance {
    display_name: String,
    description: Option<String>,
    classification: StatusClassification,
    expires_at_tick: Option<u64>,
    next_period_tick: Option<u64>,
    stacks: u8,
    remaining_shield: Option<u64>,
    #[serde(default = "default_status_rank")]
    effect_rank: u8,
    #[serde(default)]
    stat_bonus_per_rank: Option<SignedStatModifiers>,
    #[serde(default)]
    stat_bonus_flat: Option<SignedStatModifiers>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct StatusStore {
    entries: BTreeMap<StatusKey, StatusInstance>,
}

#[derive(Serialize)]
struct StatusEntryRef<'a> {
    key: &'a StatusKey,
    instance: &'a StatusInstance,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusEntryOwned {
    key: StatusKey,
    instance: StatusInstance,
}

#[derive(Serialize)]
struct StatusStoreRef<'a> {
    entries: Vec<StatusEntryRef<'a>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusStoreOwned {
    entries: Vec<StatusEntryOwned>,
}

impl Serialize for StatusStore {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        StatusStoreRef {
            entries: self
                .entries
                .iter()
                .map(|(key, instance)| StatusEntryRef { key, instance })
                .collect(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for StatusStore {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let snapshot = StatusStoreOwned::deserialize(deserializer)?;
        let mut entries = BTreeMap::new();
        for entry in snapshot.entries {
            if entries.insert(entry.key, entry.instance).is_some() {
                return Err(D::Error::custom("duplicate status entry"));
            }
        }
        Ok(Self { entries })
    }
}

pub(super) struct ShieldAbsorption {
    pub total_absorbed: u32,
    pub by_source: Vec<(EntityId, String, u32)>,
    pub depleted: Vec<(EntityId, String)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct StatusPulse {
    pub source: EntityId,
    pub target: EntityId,
    pub status_id: String,
    pub stacks: u8,
    pub classification: StatusClassification,
    pub modifiers: Vec<StatusModifier>,
}

impl StatusStore {
    pub(super) fn save_state_is_valid(
        &self,
        world: &crate::WorldState,
        tick: u64,
        content: &crate::ContentPack,
    ) -> bool {
        let mut unique_replace_statuses = BTreeSet::new();
        self.entries.iter().all(|(key, instance)| {
            let Some(definition) = content.status(key.status_id.as_str()) else {
                return false;
            };
            let expected_per_rank = stat_bonus_per_rank(definition.modifiers());
            let expected_flat = stat_bonus_flat(definition.modifiers());
            if world.entity(key.target).is_none()
                || world.entity(key.source).is_none()
                || instance.classification != definition.classification()
                || instance.display_name != definition.short_name()
                || instance.description.as_deref() != definition.description()
                || instance.stacks == 0
                || instance.stacks > definition.stacking().maximum_stacks()
                || instance.effect_rank == 0
                || instance.effect_rank > content.maximum_status_effect_rank(&key.status_id)
                || instance
                    .stat_bonus_per_rank
                    .is_some_and(|cached| cached != expected_per_rank)
                || instance
                    .stat_bonus_flat
                    .is_some_and(|cached| cached != expected_flat)
                || definition.permanent() != instance.expires_at_tick.is_none()
                || instance
                    .expires_at_tick
                    .is_some_and(|expires_at_tick| expires_at_tick <= tick)
            {
                return false;
            }
            if definition.stacking() == StatusStacking::Replace
                && !unique_replace_statuses.insert((key.target, key.status_id.as_str()))
            {
                return false;
            }
            match (definition.period_ticks(), instance.next_period_tick) {
                (Some(_), Some(next)) if next > tick => {}
                (None, None) => {}
                _ => return false,
            }
            let maximum_shield = definition
                .modifiers()
                .iter()
                .filter_map(|modifier| match modifier {
                    crate::StatusModifier::Shield { amount } => Some(u64::from(*amount)),
                    _ => None,
                })
                .fold(0_u64, u64::saturating_add)
                .saturating_mul(u64::from(instance.stacks));
            match instance.remaining_shield {
                Some(remaining) => maximum_shield > 0 && remaining <= maximum_shield,
                None => maximum_shield == 0,
            }
        })
    }

    pub fn apply(
        &mut self,
        definition: &StatusDefinition,
        source: EntityId,
        target: EntityId,
        tick: u64,
        effect_rank: u8,
        duration_ticks: Option<u32>,
    ) -> u8 {
        let status_id = definition.id();
        if definition.stacking() == StatusStacking::Replace {
            self.entries.retain(|existing_key, _| {
                existing_key.target != target
                    || existing_key.status_id != status_id
                    || existing_key.source == source
            });
        }
        let key = StatusKey {
            target,
            status_id: status_id.to_owned(),
            source,
        };
        let expires_at_tick = (!definition.permanent()).then(|| {
            expiration_tick(
                tick,
                duration_ticks.unwrap_or_else(|| definition.duration_ticks()),
            )
        });
        let next_period_tick = definition
            .period_ticks()
            .map(|period| tick.saturating_add(u64::from(period)));
        let shield = shield_amount_per_stack(definition.modifiers());
        let effect_rank = effect_rank.max(1);
        let stat_bonus_per_rank = Some(stat_bonus_per_rank(definition.modifiers()));
        let stat_bonus_flat = Some(stat_bonus_flat(definition.modifiers()));

        if let Some(existing) = self.entries.get_mut(&key) {
            existing.display_name = definition.short_name().to_owned();
            existing.description = definition.description().map(str::to_owned);
            existing.classification = definition.classification();
            match definition.stacking() {
                StatusStacking::Refresh => {
                    existing.stacks = 1;
                    existing.remaining_shield = shield;
                }
                StatusStacking::Replace => {
                    existing.stacks = 1;
                    existing.remaining_shield = shield;
                }
                StatusStacking::Stack { maximum_stacks } => {
                    if existing.stacks < maximum_stacks {
                        existing.stacks += 1;
                        if let (Some(current), Some(additional)) =
                            (existing.remaining_shield.as_mut(), shield)
                        {
                            *current = current.saturating_add(additional);
                        }
                    }
                }
            }
            existing.expires_at_tick = expires_at_tick;
            existing.next_period_tick = next_period_tick;
            existing.effect_rank = effect_rank;
            existing.stat_bonus_per_rank = stat_bonus_per_rank;
            existing.stat_bonus_flat = stat_bonus_flat;
            existing.stacks
        } else {
            self.entries.insert(
                key,
                StatusInstance {
                    display_name: definition.short_name().to_owned(),
                    description: definition.description().map(str::to_owned),
                    classification: definition.classification(),
                    expires_at_tick,
                    next_period_tick,
                    stacks: 1,
                    remaining_shield: shield,
                    effect_rank,
                    stat_bonus_per_rank,
                    stat_bonus_flat,
                },
            );
            1
        }
    }

    pub fn has(&self, target: EntityId, status_id: &str) -> bool {
        self.entries
            .keys()
            .any(|key| key.target == target && key.status_id == status_id)
    }

    pub fn remove_all(&mut self, target: EntityId, status_id: &str) -> Vec<(EntityId, String)> {
        let keys = self
            .entries
            .keys()
            .filter(|key| key.target == target && key.status_id == status_id)
            .cloned()
            .collect::<Vec<_>>();
        keys.into_iter()
            .filter_map(|key| {
                self.entries
                    .remove(&key)
                    .map(|_| (key.source, key.status_id))
            })
            .collect()
    }

    pub fn stat_bonuses(&self, target: EntityId) -> SignedStatModifiers {
        self.stat_bonuses_where(target, |_| true)
    }

    pub fn stat_bonuses_excluding(
        &self,
        target: EntityId,
        excluded_status_id: &str,
    ) -> SignedStatModifiers {
        self.stat_bonuses_where(target, |status_id| status_id != excluded_status_id)
    }

    fn stat_bonuses_where(
        &self,
        target: EntityId,
        include_status: impl Fn(&str) -> bool,
    ) -> SignedStatModifiers {
        let mut bonuses = [0_i128; 6];
        for instance in self
            .entries
            .iter()
            .filter(|(key, _)| key.target == target && include_status(&key.status_id))
            .map(|(_, instance)| instance)
        {
            let per_rank = instance.stat_bonus_per_rank.unwrap_or_default();
            let flat = instance.stat_bonus_flat.unwrap_or_default();
            let multiplier = i128::from(instance.effect_rank) * i128::from(instance.stacks);
            let flat_multiplier = i128::from(instance.stacks);
            for (index, stat) in crate::BaseStat::ALL.into_iter().enumerate() {
                bonuses[index] += i128::from(per_rank.get(stat)) * multiplier
                    + i128::from(flat.get(stat)) * flat_multiplier;
            }
        }
        let stat =
            |index: usize| bonuses[index].clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
        SignedStatModifiers::new(stat(0), stat(1), stat(2), stat(3), stat(4), stat(5))
    }

    pub fn movement_speed_rate_adjustment(&self, target: EntityId, content: &ContentPack) -> i64 {
        self.entries
            .iter()
            .filter(|(key, _)| key.target == target)
            .filter_map(|(key, instance)| {
                let definition = content.status_definition(&key.status_id)?;
                let adjustment = definition
                    .modifiers()
                    .iter()
                    .filter_map(|modifier| match modifier {
                        StatusModifier::MovementSpeedRate { amount } => Some(i64::from(*amount)),
                        _ => None,
                    })
                    .fold(0_i64, i64::saturating_add);
                Some(adjustment.saturating_mul(i64::from(instance.stacks)))
            })
            .fold(0_i64, i64::saturating_add)
    }

    pub fn weapon_attack_bonus(&self, target: EntityId, content: &ContentPack) -> u64 {
        self.scaled_modifier_amount(target, content, |modifier| match modifier {
            StatusModifier::WeaponAttackBonusPerRank { amount } => Some((*amount, true)),
            _ => None,
        })
    }

    pub fn magic_attack_bonus(&self, target: EntityId, content: &ContentPack) -> u64 {
        self.scaled_modifier_amount(target, content, |modifier| match modifier {
            StatusModifier::MagicAttackBonusPerRank { amount } => Some((*amount, true)),
            _ => None,
        })
    }

    pub fn mana_recovery_rate_basis_points(&self, target: EntityId, content: &ContentPack) -> u64 {
        self.scaled_modifier_amount(target, content, |modifier| match modifier {
            StatusModifier::ManaRecoveryRate { basis_points } => Some((*basis_points, false)),
            _ => None,
        })
    }

    fn scaled_modifier_amount(
        &self,
        target: EntityId,
        content: &ContentPack,
        select: impl Fn(&StatusModifier) -> Option<(u32, bool)>,
    ) -> u64 {
        self.entries
            .iter()
            .filter(|(key, _)| key.target == target)
            .filter_map(|(key, instance)| {
                let definition = content.status_definition(&key.status_id)?;
                Some(definition.modifiers().iter().fold(0_u128, |sum, modifier| {
                    let Some((amount, per_rank)) = select(modifier) else {
                        return sum;
                    };
                    let rank = if per_rank {
                        u128::from(instance.effect_rank)
                    } else {
                        1
                    };
                    sum.saturating_add(
                        u128::from(amount)
                            .saturating_mul(rank)
                            .saturating_mul(u128::from(instance.stacks)),
                    )
                }))
            })
            .fold(0_u128, u128::saturating_add)
            .min(u128::from(u64::MAX)) as u64
    }

    pub fn adjust_physical_soft_defense_base(
        &self,
        target: EntityId,
        base: u64,
        content: &ContentPack,
        before_random_roll: bool,
    ) -> u64 {
        let mut adjusted = u128::from(base);
        for (key, instance) in self.entries.iter().filter(|(key, _)| key.target == target) {
            let Some(definition) = content.status_definition(&key.status_id) else {
                continue;
            };
            for modifier in definition.modifiers() {
                let StatusModifier::PhysicalSoftDefensePercent {
                    base_percent,
                    per_rank_percent,
                    before_random_roll: modifier_stage,
                } = modifier
                else {
                    continue;
                };
                if *modifier_stage != before_random_roll {
                    continue;
                }
                let percent = i128::from(*base_percent)
                    + i128::from(*per_rank_percent) * i128::from(instance.effect_rank);
                let percent = percent * i128::from(instance.stacks);
                if percent >= 0 {
                    adjusted =
                        adjusted.saturating_add(adjusted.saturating_mul(percent as u128) / 100);
                } else {
                    let reduction_percent = percent.unsigned_abs() as u128;
                    adjusted =
                        adjusted.saturating_sub(adjusted.saturating_mul(reduction_percent) / 100);
                }
            }
        }
        adjusted.min(u128::from(u64::MAX)) as u64
    }

    pub fn restore_stat_bonus_cache(&mut self, content: &ContentPack) {
        for (key, instance) in &mut self.entries {
            let Some(definition) = content.status_definition(&key.status_id) else {
                continue;
            };
            if instance.stat_bonus_per_rank.is_none() {
                instance.stat_bonus_per_rank = Some(stat_bonus_per_rank(definition.modifiers()));
            }
            if instance.stat_bonus_flat.is_none() {
                instance.stat_bonus_flat = Some(stat_bonus_flat(definition.modifiers()));
            }
        }
    }

    pub fn expire(&mut self, tick: u64) -> Vec<(EntityId, EntityId, String)> {
        let expired: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, instance)| {
                instance
                    .expires_at_tick
                    .is_some_and(|expires_at_tick| expires_at_tick <= tick)
            })
            .map(|(key, _)| (key.target, key.source, key.status_id.clone()))
            .collect();
        self.entries.retain(|_, instance| {
            instance
                .expires_at_tick
                .is_none_or(|expires_at_tick| expires_at_tick > tick)
        });
        expired
    }

    pub fn take_due_pulses(&mut self, tick: u64, content: &crate::ContentPack) -> Vec<StatusPulse> {
        let mut pulses = Vec::new();
        for (key, instance) in &mut self.entries {
            let Some(next_period_tick) = instance.next_period_tick else {
                continue;
            };
            if next_period_tick > tick {
                continue;
            }
            let Some(definition) = content.status_definition(&key.status_id) else {
                continue;
            };
            let Some(period) = definition.period_ticks() else {
                continue;
            };
            instance.next_period_tick = Some(tick.saturating_add(u64::from(period)));
            pulses.push(StatusPulse {
                source: key.source,
                target: key.target,
                status_id: key.status_id.clone(),
                stacks: instance.stacks,
                classification: definition.classification(),
                modifiers: definition.modifiers().to_vec(),
            });
        }
        pulses
    }

    pub fn observations(&self, target: EntityId, tick: u64) -> Vec<StatusObservation> {
        self.entries
            .iter()
            .filter(|(key, _)| key.target == target)
            .map(|(key, instance)| StatusObservation {
                id: key.status_id.clone(),
                display_name: instance.display_name.clone(),
                description: instance.description.clone(),
                classification: instance.classification,
                remaining_ticks: instance
                    .expires_at_tick
                    .map_or(u64::MAX, |expires_at_tick| {
                        expires_at_tick.saturating_sub(tick.saturating_add(1))
                    }),
                permanent: instance.expires_at_tick.is_none(),
                stacks: instance.stacks,
                remaining_shield: instance.remaining_shield,
            })
            .collect()
    }

    pub fn damage_bonus_basis_points(
        &self,
        source: EntityId,
        content: &crate::ContentPack,
    ) -> u128 {
        self.modifier_basis_points(source, content, |modifier| match modifier {
            StatusModifier::DamageBonus { basis_points } => Some(*basis_points),
            _ => None,
        })
    }

    pub fn damage_reduction_basis_points(
        &self,
        target: EntityId,
        content: &crate::ContentPack,
    ) -> u128 {
        self.modifier_basis_points(target, content, |modifier| match modifier {
            StatusModifier::DamageReduction { basis_points } => Some(*basis_points),
            _ => None,
        })
        .min(10_000)
    }

    pub fn healing_reduction_basis_points(
        &self,
        target: EntityId,
        content: &crate::ContentPack,
    ) -> u128 {
        self.modifier_basis_points(target, content, |modifier| match modifier {
            StatusModifier::HealingReceivedReduction { basis_points } => Some(*basis_points),
            _ => None,
        })
        .min(10_000)
    }

    fn modifier_basis_points(
        &self,
        target: EntityId,
        content: &crate::ContentPack,
        select: impl Fn(&StatusModifier) -> Option<u32>,
    ) -> u128 {
        self.entries
            .iter()
            .filter(|(key, _)| key.target == target)
            .filter_map(|(key, instance)| {
                let definition = content.status_definition(&key.status_id)?;
                Some(
                    definition
                        .modifiers()
                        .iter()
                        .fold(0_u128, |total, modifier| {
                            total.saturating_add(
                                u128::from(select(modifier).unwrap_or_default())
                                    .saturating_mul(u128::from(instance.stacks)),
                            )
                        }),
                )
            })
            .fold(0_u128, u128::saturating_add)
    }

    pub fn absorb_shields(&mut self, target: EntityId, amount: u32) -> ShieldAbsorption {
        let mut remaining = u64::from(amount);
        let mut absorbed_by_source = Vec::new();
        let mut depleted = Vec::new();
        for (key, instance) in &mut self.entries {
            if key.target != target || remaining == 0 {
                continue;
            }
            let Some(shield) = instance.remaining_shield.as_mut() else {
                continue;
            };
            let absorbed = remaining.min(*shield);
            *shield -= absorbed;
            remaining -= absorbed;
            if absorbed > 0 {
                absorbed_by_source.push((key.source, key.status_id.clone(), absorbed as u32));
            }
            if *shield == 0 {
                depleted.push((key.source, key.status_id.clone()));
            }
        }
        for (source, status_id) in &depleted {
            self.entries.remove(&StatusKey {
                target,
                status_id: status_id.clone(),
                source: *source,
            });
        }
        ShieldAbsorption {
            total_absorbed: amount - remaining as u32,
            by_source: absorbed_by_source,
            depleted,
        }
    }

    pub fn remove_dispellable(
        &mut self,
        content: &crate::ContentPack,
        target: EntityId,
        status_id: &str,
    ) -> Vec<(EntityId, String)> {
        let keys: Vec<_> = self
            .entries
            .keys()
            .filter(|key| key.target == target && key.status_id == status_id)
            .filter(|key| {
                content
                    .status_definition(&key.status_id)
                    .is_some_and(StatusDefinition::dispellable)
            })
            .cloned()
            .collect();
        keys.into_iter()
            .filter_map(|key| {
                self.entries
                    .remove(&key)
                    .map(|_| (key.source, key.status_id))
            })
            .collect()
    }

    pub fn cleanse(
        &mut self,
        content: &crate::ContentPack,
        target: EntityId,
        maximum_count: u16,
    ) -> Vec<(EntityId, String)> {
        let keys: Vec<_> = self
            .entries
            .keys()
            .filter(|key| key.target == target)
            .filter(|key| {
                content
                    .status_definition(&key.status_id)
                    .is_some_and(|definition| {
                        definition.dispellable() && definition.classification().is_harmful()
                    })
            })
            .take(usize::from(maximum_count))
            .cloned()
            .collect();
        keys.into_iter()
            .filter_map(|key| {
                self.entries
                    .remove(&key)
                    .map(|_| (key.source, key.status_id))
            })
            .collect()
    }

    pub fn clear_actor(&mut self, actor: EntityId) -> Vec<(EntityId, EntityId, String)> {
        let keys: Vec<_> = self
            .entries
            .keys()
            .filter(|key| key.target == actor || key.source == actor)
            .cloned()
            .collect();
        keys.into_iter()
            .filter_map(|key| {
                self.entries
                    .remove(&key)
                    .map(|_| (key.target, key.source, key.status_id))
            })
            .collect()
    }
}

fn expiration_tick(current_tick: u64, duration_ticks: u32) -> u64 {
    current_tick
        .saturating_add(u64::from(duration_ticks))
        .saturating_add(1)
}

fn shield_amount_per_stack(modifiers: &[StatusModifier]) -> Option<u64> {
    let mut total = 0_u64;
    let mut found = false;
    for modifier in modifiers {
        if let StatusModifier::Shield { amount } = modifier {
            found = true;
            total = total.saturating_add(u64::from(*amount));
        }
    }
    found.then_some(total)
}

impl Simulation {
    pub(super) fn advance_status_effects(
        &mut self,
        content: &ContentPack,
        events: &mut Vec<SimulationEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) {
        let active_actors = self.combat_session.rosters().map(|(allies, enemies)| {
            allies
                .iter()
                .chain(enemies)
                .copied()
                .collect::<BTreeSet<_>>()
        });
        let expired = self.statuses.expire(self.tick);
        let expired_targets = expired
            .iter()
            .map(|(target, _, _)| *target)
            .collect::<BTreeSet<_>>();
        for (target, source, status_id) in expired {
            internal_effects.push(InternalEffectEvent::StatusRemoved {
                source,
                status_source: Some(source),
                target,
                skill_id: None,
                status_id,
            });
        }
        for target in expired_targets {
            self.refresh_effective_resources(content, target);
        }

        let pulses = self.statuses.take_due_pulses(self.tick, content);
        for pulse in pulses {
            let pulse_in_active_session = active_actors.as_ref().is_some_and(|actors| {
                actors.contains(&pulse.source) && actors.contains(&pulse.target)
            });
            let field_monster_effect = [pulse.source, pulse.target].into_iter().any(|actor| {
                self.field_actors.get(&actor).is_some_and(|registration| {
                    registration.identity.kind() == crate::FieldActorKind::Monster
                })
            });
            if (active_actors.is_some() && !pulse_in_active_session)
                || (active_actors.is_none()
                    && pulse.classification.is_harmful()
                    && field_monster_effect)
            {
                continue;
            }
            if self
                .world
                .entity(pulse.source)
                .is_none_or(|entity| !entity.is_alive())
                || self
                    .world
                    .entity(pulse.target)
                    .is_none_or(|entity| !entity.is_alive())
            {
                continue;
            }
            for modifier in pulse.modifiers {
                if self
                    .world
                    .entity(pulse.target)
                    .is_none_or(|entity| !entity.is_alive())
                {
                    break;
                }
                match modifier {
                    StatusModifier::HealOverTime { amount } => {
                        self.apply_heal_effect(
                            EffectAttribution {
                                source: pulse.source,
                                skill_id: None,
                                status_id: Some(&pulse.status_id),
                            },
                            pulse.target,
                            amount.saturating_mul(u32::from(pulse.stacks)),
                            content,
                            events,
                            internal_effects,
                        );
                    }
                    StatusModifier::DamageOverTime { amount } => {
                        self.apply_damage_effect(
                            EffectAttribution {
                                source: pulse.source,
                                skill_id: None,
                                status_id: Some(&pulse.status_id),
                            },
                            pulse.target,
                            amount.saturating_mul(u32::from(pulse.stacks)),
                            content,
                            events,
                            internal_effects,
                        );
                    }
                    StatusModifier::Shield { .. }
                    | StatusModifier::DamageBonus { .. }
                    | StatusModifier::DamageReduction { .. }
                    | StatusModifier::HealingReceivedReduction { .. }
                    | StatusModifier::WeaponAttackBonusPerRank { .. }
                    | StatusModifier::MagicAttackBonusPerRank { .. }
                    | StatusModifier::ManaRecoveryRate { .. }
                    | StatusModifier::StatBonus { .. }
                    | StatusModifier::StatBonusFlat { .. }
                    | StatusModifier::MovementSpeedRate { .. }
                    | StatusModifier::PhysicalSoftDefensePercent { .. }
                    | StatusModifier::Concealment
                    | StatusModifier::RuwachAura { .. } => {}
                }
            }
        }

        let concealment_ids = content
            .statuses()
            .filter(|(_, status)| {
                status
                    .modifiers()
                    .iter()
                    .any(|modifier| matches!(modifier, StatusModifier::Concealment))
            })
            .map(|(status_id, _)| status_id.to_owned())
            .collect::<BTreeSet<_>>();
        if concealment_ids.is_empty() {
            return;
        }
        let ruwach_auras = self
            .statuses
            .entries
            .iter()
            .filter_map(|(key, instance)| {
                if key.target != key.source {
                    return None;
                }
                let status = content.status(&key.status_id)?;
                let radius_m = status
                    .modifiers()
                    .iter()
                    .find_map(|modifier| match modifier {
                        StatusModifier::RuwachAura { radius_m } => Some(*radius_m),
                        _ => None,
                    })?;
                Some((key.source, radius_m, instance.effect_rank))
            })
            .collect::<Vec<_>>();

        for (aura_source, radius_m, aura_rank) in ruwach_auras {
            let Some((aura_position, aura_faction)) = self
                .world
                .entity(aura_source)
                .filter(|actor| actor.is_alive())
                .map(|actor| (actor.position(), actor.faction()))
            else {
                continue;
            };
            let radius = f32::from(radius_m);
            let targets = self.world.entities();
            for target in targets {
                if !target.is_alive()
                    || (target.position().x() - aura_position.x()).abs() > radius
                    || (target.position().z() - aura_position.z()).abs() > radius
                {
                    continue;
                }
                let hidden_statuses = concealment_ids
                    .iter()
                    .filter(|status_id| {
                        self.statuses
                            .entries
                            .keys()
                            .any(|key| key.target == target.id() && &key.status_id == *status_id)
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                if hidden_statuses.is_empty() {
                    continue;
                }
                for status_id in hidden_statuses {
                    self.remove_status_by_id(
                        content,
                        aura_source,
                        target.id(),
                        &status_id,
                        Some("al_ruwach"),
                        internal_effects,
                    );
                }
                if !aura_faction.is_hostile_to(target.faction())
                    || self
                        .world
                        .entity(target.id())
                        .is_none_or(|actor| !actor.is_alive())
                {
                    continue;
                }
                let Some(skill) = content.skill("al_ruwach") else {
                    continue;
                };
                let Some(rank_parameters) = skill.rank_parameters(aura_rank) else {
                    continue;
                };
                let Ok(damage) = self.resolve_pre_renewal_magic_damage(
                    content,
                    aura_source,
                    target.id(),
                    "al_ruwach",
                    aura_rank,
                    0,
                    rank_parameters.effect(),
                    skill.damage_element(),
                ) else {
                    continue;
                };
                self.apply_pre_scaled_damage_effect(
                    EffectAttribution {
                        source: aura_source,
                        skill_id: Some("al_ruwach"),
                        status_id: None,
                    },
                    target.id(),
                    damage,
                    content,
                    events,
                    internal_effects,
                );
            }
        }
    }

    pub(super) fn apply_status_by_id(
        &mut self,
        content: &ContentPack,
        source: EntityId,
        target: EntityId,
        status_id: &str,
        skill_id: Option<&str>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> bool {
        self.apply_status_by_id_with_rank(
            content,
            source,
            target,
            status_id,
            skill_id,
            1,
            None,
            internal_effects,
        )
    }

    pub(super) fn apply_status_by_id_with_rank(
        &mut self,
        content: &ContentPack,
        source: EntityId,
        target: EntityId,
        status_id: &str,
        skill_id: Option<&str>,
        effect_rank: u8,
        duration_ticks: Option<u32>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> bool {
        if self
            .world
            .entity(source)
            .is_none_or(|entity| !entity.is_alive())
            || self
                .world
                .entity(target)
                .is_none_or(|entity| !entity.is_alive())
        {
            return false;
        }
        let Some(definition) = content.status_definition(status_id) else {
            return false;
        };
        let opposite_status_id = match status_id {
            "increase_agi" => Some("decrease_agi"),
            "decrease_agi" => Some("increase_agi"),
            _ => None,
        };
        if let Some(opposite_status_id) = opposite_status_id {
            self.remove_status_by_id(
                content,
                source,
                target,
                opposite_status_id,
                skill_id,
                internal_effects,
            );
        }
        let replaced = if definition.stacking() == StatusStacking::Replace {
            self.statuses.remove_all(target, status_id)
        } else {
            Vec::new()
        };
        let stacks = self.statuses.apply(
            definition,
            source,
            target,
            self.tick,
            effect_rank,
            duration_ticks,
        );
        for (status_source, replaced_id) in replaced {
            internal_effects.push(InternalEffectEvent::StatusRemoved {
                source,
                status_source: Some(status_source),
                target,
                skill_id: skill_id.map(str::to_owned),
                status_id: replaced_id,
            });
        }
        internal_effects.push(InternalEffectEvent::StatusApplied {
            source,
            target,
            skill_id: skill_id.map(str::to_owned),
            status_id: status_id.to_owned(),
            classification: definition.classification(),
            stacks,
        });
        self.refresh_effective_resources(content, target);
        true
    }

    pub(super) fn remove_status_by_id(
        &mut self,
        content: &ContentPack,
        source: EntityId,
        target: EntityId,
        status_id: &str,
        skill_id: Option<&str>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> bool {
        let removed = self.statuses.remove_all(target, status_id);
        if removed.is_empty() {
            return false;
        }
        for (status_source, removed_id) in removed {
            internal_effects.push(InternalEffectEvent::StatusRemoved {
                source,
                status_source: Some(status_source),
                target,
                skill_id: skill_id.map(str::to_owned),
                status_id: removed_id,
            });
        }
        self.refresh_effective_resources(content, target);
        true
    }

    pub(super) fn refresh_effective_resources(&mut self, content: &ContentPack, actor: EntityId) {
        self.progression_rules = content.progression().cloned();
        self.refresh_effective_resources_from_cache(actor);
    }

    pub(super) fn refresh_effective_resources_from_cache(&mut self, actor: EntityId) {
        let (Some(character), Some(rules)) = (
            self.progression.get(&actor),
            self.progression_rules.as_ref(),
        ) else {
            return;
        };
        let status_bonuses = self.statuses.stat_bonuses(actor);
        self.world.set_maximum_resources(
            actor,
            character.maximum_hp_with_status_bonus(rules, status_bonuses),
            character.maximum_mp_with_status_bonus(rules, status_bonuses),
        );
    }

    pub(super) fn remove_status_effect(
        &mut self,
        content: &ContentPack,
        source: EntityId,
        target: EntityId,
        status_id: &str,
        skill_id: Option<&str>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) {
        for (status_source, status_id) in
            self.statuses.remove_dispellable(content, target, status_id)
        {
            internal_effects.push(InternalEffectEvent::StatusRemoved {
                source,
                status_source: Some(status_source),
                target,
                skill_id: skill_id.map(str::to_owned),
                status_id,
            });
        }
        self.refresh_effective_resources(content, target);
    }

    pub(super) fn cleanse_statuses(
        &mut self,
        content: &ContentPack,
        source: EntityId,
        target: EntityId,
        maximum_count: u16,
        skill_id: Option<&str>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) {
        for (status_source, status_id) in self.statuses.cleanse(content, target, maximum_count) {
            internal_effects.push(InternalEffectEvent::Cleansed {
                source,
                target,
                status_source,
                status_id: status_id.clone(),
            });
            internal_effects.push(InternalEffectEvent::StatusRemoved {
                source,
                status_source: Some(status_source),
                target,
                skill_id: skill_id.map(str::to_owned),
                status_id,
            });
        }
        self.refresh_effective_resources(content, target);
    }

    pub(super) fn cleanup_actor_state(
        &mut self,
        actor: EntityId,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) {
        let removed = self.statuses.clear_actor(actor);
        let affected_targets = removed
            .iter()
            .map(|(target, _, _)| *target)
            .collect::<BTreeSet<_>>();
        for (target, source, status_id) in removed {
            internal_effects.push(InternalEffectEvent::StatusRemoved {
                source: actor,
                status_source: Some(source),
                target,
                skill_id: None,
                status_id,
            });
        }
        for target in affected_targets {
            self.refresh_effective_resources_from_cache(target);
        }
        self.threats.clear_actor(actor);
    }
}

fn default_status_rank() -> u8 {
    1
}

fn stat_bonus_per_rank(modifiers: &[StatusModifier]) -> SignedStatModifiers {
    let mut bonuses = [0_i128; 6];
    for modifier in modifiers {
        let StatusModifier::StatBonus { stat, amount } = modifier else {
            continue;
        };
        bonuses[stat_index(*stat)] += i128::from(*amount);
    }
    signed_stats_from_array(bonuses)
}

fn stat_bonus_flat(modifiers: &[StatusModifier]) -> SignedStatModifiers {
    let mut bonuses = [0_i128; 6];
    for modifier in modifiers {
        let StatusModifier::StatBonusFlat { stat, amount } = modifier else {
            continue;
        };
        bonuses[stat_index(*stat)] += i128::from(*amount);
    }
    signed_stats_from_array(bonuses)
}

fn stat_index(stat: BaseStat) -> usize {
    match stat {
        BaseStat::Strength => 0,
        BaseStat::Vitality => 1,
        BaseStat::Agility => 2,
        BaseStat::Intelligence => 3,
        BaseStat::Dexterity => 4,
        BaseStat::Luck => 5,
    }
}

fn signed_stats_from_array(bonuses: [i128; 6]) -> SignedStatModifiers {
    let stat =
        |index: usize| bonuses[index].clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
    SignedStatModifiers::new(stat(0), stat(1), stat(2), stat(3), stat(4), stat(5))
}
