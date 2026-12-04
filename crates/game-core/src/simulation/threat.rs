use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{EntityId, WorldState};

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct ThreatStore {
    tables: BTreeMap<EntityId, BTreeMap<EntityId, u64>>,
}

impl ThreatStore {
    pub(super) fn save_state_is_valid(&self, world: &WorldState) -> bool {
        self.tables.iter().all(|(owner, table)| {
            world.entity(*owner).is_some()
                && table.iter().all(|(target, amount)| {
                    owner != target && *amount > 0 && world.entity(*target).is_some()
                })
        })
    }

    pub fn owners(&self) -> Vec<EntityId> {
        self.tables.keys().copied().collect()
    }

    pub fn threat_for(&self, owner: EntityId, target: EntityId) -> u64 {
        self.tables
            .get(&owner)
            .and_then(|table| table.get(&target))
            .copied()
            .unwrap_or(0)
    }

    pub fn table(&self, owner: EntityId) -> Vec<(EntityId, u64)> {
        self.tables
            .get(&owner)
            .map(|table| table.iter().map(|(&id, &value)| (id, value)).collect())
            .unwrap_or_default()
    }

    /// Creates the ordinary minimum threat relationship used by explicit combat starts.
    pub fn establish_engagement(
        &mut self,
        world: &WorldState,
        source: EntityId,
        target: EntityId,
    ) -> bool {
        let (Some(source_entity), Some(target_entity)) =
            (world.entity(source), world.entity(target))
        else {
            return false;
        };
        if !source_entity.is_alive()
            || !target_entity.is_alive()
            || !source_entity
                .faction()
                .is_hostile_to(target_entity.faction())
        {
            return false;
        }
        self.tables
            .entry(target)
            .or_default()
            .entry(source)
            .or_insert(1);
        self.tables
            .entry(source)
            .or_default()
            .entry(target)
            .or_insert(1);
        true
    }

    pub fn record_hostile_damage(
        &mut self,
        world: &WorldState,
        source: EntityId,
        target: EntityId,
        effective_hp_damage: u32,
    ) {
        let (Some(source_entity), Some(target_entity)) =
            (world.entity(source), world.entity(target))
        else {
            return;
        };
        if !source_entity.is_alive()
            || !source_entity
                .faction()
                .is_hostile_to(target_entity.faction())
        {
            return;
        }

        let target_entry = self
            .tables
            .entry(target)
            .or_default()
            .entry(source)
            .or_insert(1);
        *target_entry = target_entry.saturating_add(u64::from(effective_hp_damage));
        self.tables
            .entry(source)
            .or_default()
            .entry(target)
            .or_insert(1);
    }

    pub fn record_healing(
        &mut self,
        world: &WorldState,
        source: EntityId,
        target: EntityId,
        effective_healing: u32,
    ) {
        let Some(target_entity) = world.entity(target) else {
            return;
        };
        let Some(source_entity) = world.entity(source) else {
            return;
        };
        if !source_entity.is_alive() || !target_entity.is_alive() {
            return;
        }
        if effective_healing == 0 {
            return;
        }
        let added = u64::from(effective_healing / 2);

        let engaged_enemies: Vec<_> = self
            .tables
            .keys()
            .filter_map(|&owner| {
                let owner_entity = world.entity(owner)?;
                (owner_entity.is_alive()
                    && owner_entity
                        .faction()
                        .is_hostile_to(target_entity.faction())
                    && self.is_engaged(owner, target))
                .then_some(owner)
            })
            .collect();
        for enemy in engaged_enemies {
            let value = self
                .tables
                .entry(enemy)
                .or_default()
                .entry(source)
                .or_insert(0);
            *value = value.saturating_add(added);
            self.tables
                .entry(source)
                .or_default()
                .entry(enemy)
                .or_insert(1);
        }
    }

    pub fn taunt(
        &mut self,
        world: &WorldState,
        source: EntityId,
        target: EntityId,
        margin: u64,
    ) -> Option<(u64, u64)> {
        let (Some(source_entity), Some(target_entity)) =
            (world.entity(source), world.entity(target))
        else {
            return None;
        };
        if !source_entity.is_alive()
            || !target_entity.is_alive()
            || !source_entity
                .faction()
                .is_hostile_to(target_entity.faction())
        {
            return None;
        }

        let maximum = self
            .tables
            .get(&target)
            .and_then(|table| table.values().max().copied())
            .unwrap_or(0);
        let taunt_value = maximum.saturating_add(margin);
        let previous = self.threat_for(target, source);
        self.tables
            .entry(target)
            .or_default()
            .insert(source, taunt_value);
        self.tables
            .entry(source)
            .or_default()
            .entry(target)
            .or_insert(1);
        Some((previous, taunt_value))
    }

    pub fn fade(&mut self, source: EntityId, basis_points: u16) -> Vec<(EntityId, u64, u64)> {
        let mut changed = Vec::new();
        let owners: Vec<_> = self.tables.keys().copied().collect();
        for owner in owners {
            if owner == source {
                continue;
            }
            let Some(value) = self
                .tables
                .get_mut(&owner)
                .and_then(|table| table.get_mut(&source))
            else {
                continue;
            };
            let previous = *value;
            let reduction = (u128::from(*value) * u128::from(basis_points)) / 10_000;
            *value -= reduction.min(u128::from(*value)) as u64;
            changed.push((owner, previous, *value));
        }
        changed
    }

    pub fn select_target(
        &self,
        world: &WorldState,
        owner: EntityId,
        current: Option<EntityId>,
    ) -> Option<EntityId> {
        let owner_entity = world.entity(owner)?;
        if !owner_entity.is_alive() {
            return None;
        }
        let table = self.tables.get(&owner)?;
        let best = table
            .iter()
            .filter_map(|(&target, &threat)| {
                let entity = world.entity(target)?;
                (threat > 0
                    && entity.is_alive()
                    && owner_entity.faction().is_hostile_to(entity.faction()))
                .then_some((target, threat))
            })
            .max_by(|(left_id, left_threat), (right_id, right_threat)| {
                left_threat
                    .cmp(right_threat)
                    .then_with(|| right_id.cmp(left_id))
            });
        let (best_id, best_threat) = best?;
        let Some(current) = current else {
            return Some(best_id);
        };
        let Some(current_threat) = table.get(&current).copied().filter(|threat| *threat > 0) else {
            return Some(best_id);
        };
        let Some(current_entity) = world.entity(current) else {
            return Some(best_id);
        };
        if !current_entity.is_alive()
            || !owner_entity
                .faction()
                .is_hostile_to(current_entity.faction())
        {
            return Some(best_id);
        }
        if best_id == current {
            return Some(current);
        }
        if u128::from(best_threat) * 100 >= u128::from(current_threat) * 110 {
            Some(best_id)
        } else {
            Some(current)
        }
    }

    pub fn clear_actor(&mut self, actor: EntityId) -> bool {
        let mut changed = self.tables.remove(&actor).is_some();
        for table in self.tables.values_mut() {
            changed |= table.remove(&actor).is_some();
        }
        changed
    }

    pub fn clear_engagement_pair(&mut self, left: EntityId, right: EntityId) -> bool {
        let mut changed = self
            .tables
            .get_mut(&left)
            .is_some_and(|table| table.remove(&right).is_some());
        changed |= self
            .tables
            .get_mut(&right)
            .is_some_and(|table| table.remove(&left).is_some());
        if self.tables.get(&left).is_some_and(BTreeMap::is_empty) {
            self.tables.remove(&left);
        }
        if self.tables.get(&right).is_some_and(BTreeMap::is_empty) {
            self.tables.remove(&right);
        }
        changed
    }

    pub fn is_engaged(&self, owner: EntityId, target: EntityId) -> bool {
        self.tables
            .get(&owner)
            .is_some_and(|table| table.contains_key(&target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Faction, Health, Mana, Simulation, WorldPosition};

    fn spawn(simulation: &mut Simulation, faction: Faction) -> EntityId {
        simulation
            .spawn_entity_with_state(
                Health::default(),
                Mana::default(),
                faction,
                WorldPosition::ZERO,
            )
            .unwrap()
    }

    #[test]
    fn taunt_addition_saturates_at_u64_maximum() {
        let mut simulation = Simulation::new();
        let actor = spawn(&mut simulation, Faction::Ally);
        let enemy = spawn(&mut simulation, Faction::Enemy);
        let previous = spawn(&mut simulation, Faction::Ally);
        simulation
            .threats
            .tables
            .entry(enemy)
            .or_default()
            .insert(previous, u64::MAX);
        let world = simulation.world().clone();

        assert_eq!(
            simulation.threats.taunt(&world, actor, enemy, u64::MAX),
            Some((0, u64::MAX))
        );
        assert_eq!(simulation.threats.threat_for(enemy, actor), u64::MAX);
    }

    #[test]
    fn fade_uses_floored_reduction_and_saturating_integer_arithmetic() {
        let actor = EntityId::from_raw(1);
        let enemy = EntityId::from_raw(2);
        let mut store = ThreatStore::default();
        store
            .tables
            .entry(enemy)
            .or_default()
            .insert(actor, u64::MAX);

        assert_eq!(
            store.fade(actor, 5_000),
            vec![(enemy, u64::MAX, u64::MAX - (u64::MAX / 2))]
        );
        store.tables.entry(enemy).or_default().insert(actor, 25);
        assert_eq!(store.fade(actor, 5_000), vec![(enemy, 25, 13)]);
    }
}
