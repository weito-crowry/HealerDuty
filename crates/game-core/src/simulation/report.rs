use std::collections::{BTreeMap, BTreeSet};

use super::COMBAT_TICK_HZ;
use crate::{EntityId, Faction, InternalEffectEvent, WorldState};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CombatOutcome {
    Victory,
    Defeat,
    Retreat,
    Interrupted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CombatSessionError {
    AlreadyActive,
    EmptyRoster,
    DuplicateActor(EntityId),
    UnknownActor(EntityId),
    WrongFaction(EntityId),
}

impl std::fmt::Display for CombatSessionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyActive => formatter.write_str("a combat session is already active"),
            Self::EmptyRoster => formatter.write_str("both combat rosters must be non-empty"),
            Self::DuplicateActor(actor) => {
                write!(formatter, "duplicate combat actor {}", actor.as_u64())
            }
            Self::UnknownActor(actor) => {
                write!(formatter, "unknown combat actor {}", actor.as_u64())
            }
            Self::WrongFaction(actor) => write!(
                formatter,
                "combat actor {} is on the wrong side",
                actor.as_u64()
            ),
        }
    }
}

impl std::error::Error for CombatSessionError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CombatSessionSummary {
    started_at_tick: u64,
    elapsed_ticks: u64,
}

impl CombatSessionSummary {
    pub const fn started_at_tick(self) -> u64 {
        self.started_at_tick
    }

    pub const fn elapsed_ticks(self) -> u64 {
        self.elapsed_ticks
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActorCombatReport {
    actor: EntityId,
    faction: Faction,
    damage_dealt: u64,
    healing_effective: u64,
    overheal: u64,
    shield_absorbed: u64,
    mana_spent: u64,
    mana_restored: u64,
    knockouts: u64,
    revives: u64,
    cleansed_status_count: u64,
    beneficial_status_applications: u64,
}

impl ActorCombatReport {
    pub const fn actor(&self) -> EntityId {
        self.actor
    }

    pub const fn faction(&self) -> Faction {
        self.faction
    }

    pub const fn damage_dealt(&self) -> u64 {
        self.damage_dealt
    }

    pub const fn healing_effective(&self) -> u64 {
        self.healing_effective
    }

    pub const fn overheal(&self) -> u64 {
        self.overheal
    }

    pub const fn healing_efficiency(&self) -> f64 {
        let total = self.healing_effective.saturating_add(self.overheal);
        if total == 0 {
            0.0
        } else {
            self.healing_effective as f64 / total as f64
        }
    }

    pub const fn shield_absorbed(&self) -> u64 {
        self.shield_absorbed
    }

    pub const fn mana_spent(&self) -> u64 {
        self.mana_spent
    }

    pub const fn mana_restored(&self) -> u64 {
        self.mana_restored
    }

    pub const fn knockouts(&self) -> u64 {
        self.knockouts
    }

    pub const fn revives(&self) -> u64 {
        self.revives
    }

    pub const fn cleansed_status_count(&self) -> u64 {
        self.cleansed_status_count
    }

    pub const fn beneficial_status_applications(&self) -> u64 {
        self.beneficial_status_applications
    }

    fn add(&mut self, metric: fn(&mut Self) -> &mut u64, amount: u64) {
        let value = metric(self);
        *value = value.saturating_add(amount);
    }

    fn new(actor: EntityId, faction: Faction) -> Self {
        Self {
            actor,
            faction,
            damage_dealt: 0,
            healing_effective: 0,
            overheal: 0,
            shield_absorbed: 0,
            mana_spent: 0,
            mana_restored: 0,
            knockouts: 0,
            revives: 0,
            cleansed_status_count: 0,
            beneficial_status_applications: 0,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CombatReport {
    outcome: CombatOutcome,
    started_at_tick: u64,
    ended_at_tick: u64,
    actors: BTreeMap<EntityId, ActorCombatReport>,
}

impl CombatReport {
    pub const fn outcome(&self) -> CombatOutcome {
        self.outcome
    }

    pub const fn started_at_tick(&self) -> u64 {
        self.started_at_tick
    }

    pub const fn ended_at_tick(&self) -> u64 {
        self.ended_at_tick
    }

    pub const fn duration_ticks(&self) -> u64 {
        self.ended_at_tick.saturating_sub(self.started_at_tick)
    }

    pub fn duration_seconds(&self) -> f64 {
        self.duration_ticks() as f64 / f64::from(COMBAT_TICK_HZ)
    }

    pub fn actor_report(&self, actor: EntityId) -> Option<&ActorCombatReport> {
        self.actors.get(&actor)
    }

    pub fn actor_reports(&self) -> impl Iterator<Item = &ActorCombatReport> {
        self.actors.values()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct CombatSessionState {
    active: Option<ActiveCombatSession>,
    completed: Option<CombatReport>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ActiveCombatSession {
    started_at_tick: u64,
    allies: Vec<EntityId>,
    enemies: Vec<EntityId>,
    actors: BTreeMap<EntityId, ActorCombatReport>,
    retired_enemies: BTreeSet<EntityId>,
    retreat_requested: bool,
}

impl CombatSessionState {
    pub fn start(
        &mut self,
        world: &WorldState,
        tick: u64,
        allies: &[EntityId],
        enemies: &[EntityId],
    ) -> Result<(), CombatSessionError> {
        if self.active.is_some() {
            return Err(CombatSessionError::AlreadyActive);
        }
        if allies.is_empty() || enemies.is_empty() {
            return Err(CombatSessionError::EmptyRoster);
        }
        let mut unique = std::collections::BTreeSet::new();
        for (roster, expected_faction) in [(allies, Faction::Ally), (enemies, Faction::Enemy)] {
            for actor in roster {
                if !unique.insert(*actor) {
                    return Err(CombatSessionError::DuplicateActor(*actor));
                }
                let entity = world
                    .entity(*actor)
                    .ok_or(CombatSessionError::UnknownActor(*actor))?;
                if entity.faction() != expected_faction {
                    return Err(CombatSessionError::WrongFaction(*actor));
                }
            }
        }
        let actors = unique
            .iter()
            .copied()
            .map(|actor| {
                let faction = world
                    .entity(actor)
                    .expect("roster entities were validated")
                    .faction();
                (actor, ActorCombatReport::new(actor, faction))
            })
            .collect();
        self.completed = None;
        self.active = Some(ActiveCombatSession {
            started_at_tick: tick,
            allies: allies.to_vec(),
            enemies: enemies.to_vec(),
            actors,
            retired_enemies: BTreeSet::new(),
            retreat_requested: false,
        });
        Ok(())
    }

    pub fn summary(&self, tick: u64) -> Option<CombatSessionSummary> {
        self.active.as_ref().map(|active| CombatSessionSummary {
            started_at_tick: active.started_at_tick,
            elapsed_ticks: tick.saturating_sub(active.started_at_tick),
        })
    }

    pub fn report(&self) -> Option<&CombatReport> {
        self.completed.as_ref()
    }

    pub fn rosters(&self) -> Option<(&[EntityId], &[EntityId])> {
        self.active
            .as_ref()
            .map(|active| (active.allies.as_slice(), active.enemies.as_slice()))
    }

    pub fn retreat_requested(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|active| active.retreat_requested)
    }

    pub fn request_retreat(&mut self) -> bool {
        let Some(active) = self.active.as_mut() else {
            return false;
        };
        if active.retreat_requested {
            return false;
        }
        active.retreat_requested = true;
        true
    }

    pub fn reset(&mut self) {
        self.active = None;
        self.completed = None;
    }

    pub fn record_knockout(&mut self, actor: EntityId) {
        if let Some(report) = self
            .active
            .as_mut()
            .and_then(|active| active.actors.get_mut(&actor))
        {
            report.add(|value| &mut value.knockouts, 1);
        }
    }

    pub fn record_normal_enemy_retirement(&mut self, actor: EntityId) {
        if let Some(active) = self.active.as_mut()
            && active.enemies.contains(&actor)
        {
            active.retired_enemies.insert(actor);
        }
    }

    pub fn join_enemy(
        &mut self,
        world: &WorldState,
        actor: EntityId,
    ) -> Result<bool, CombatSessionError> {
        let active = self
            .active
            .as_mut()
            .ok_or(CombatSessionError::EmptyRoster)?;
        if active.enemies.contains(&actor) {
            return Ok(false);
        }
        let entity = world
            .entity(actor)
            .ok_or(CombatSessionError::UnknownActor(actor))?;
        if entity.faction() != Faction::Enemy {
            return Err(CombatSessionError::WrongFaction(actor));
        }
        active.enemies.push(actor);
        active.enemies.sort_unstable();
        active
            .actors
            .insert(actor, ActorCombatReport::new(actor, entity.faction()));
        Ok(true)
    }

    pub fn finish_tick(
        &mut self,
        world: &WorldState,
        tick: u64,
        events: &[InternalEffectEvent],
    ) -> bool {
        let Some(active) = self.active.as_mut() else {
            return false;
        };
        for event in events {
            match event {
                InternalEffectEvent::Damage {
                    source, effective, ..
                } => {
                    add_to_actor(
                        active,
                        *source,
                        |value| &mut value.damage_dealt,
                        u64::from(*effective),
                    );
                }
                InternalEffectEvent::Heal {
                    source,
                    effective,
                    overheal,
                    ..
                } => {
                    add_to_actor(
                        active,
                        *source,
                        |value| &mut value.healing_effective,
                        u64::from(*effective),
                    );
                    add_to_actor(
                        active,
                        *source,
                        |value| &mut value.overheal,
                        u64::from(*overheal),
                    );
                }
                InternalEffectEvent::ShieldAbsorbed { source, amount, .. } => {
                    add_to_actor(
                        active,
                        *source,
                        |value| &mut value.shield_absorbed,
                        u64::from(*amount),
                    );
                }
                InternalEffectEvent::ManaSpent { actor, amount } => {
                    add_to_actor(
                        active,
                        *actor,
                        |value| &mut value.mana_spent,
                        u64::from(*amount),
                    );
                }
                InternalEffectEvent::ManaRestored {
                    target, effective, ..
                } => {
                    add_to_actor(
                        active,
                        *target,
                        |value| &mut value.mana_restored,
                        u64::from(*effective),
                    );
                }
                InternalEffectEvent::ReviveApplied { source, .. } => {
                    add_to_actor(active, *source, |value| &mut value.revives, 1);
                }
                InternalEffectEvent::Cleansed { source, .. } => {
                    add_to_actor(active, *source, |value| &mut value.cleansed_status_count, 1);
                }
                InternalEffectEvent::StatusApplied {
                    source,
                    classification,
                    ..
                } if *classification == crate::StatusClassification::Beneficial => {
                    add_to_actor(
                        active,
                        *source,
                        |value| &mut value.beneficial_status_applications,
                        1,
                    );
                }
                InternalEffectEvent::StatusApplied { .. }
                | InternalEffectEvent::StatusRemoved { .. }
                | InternalEffectEvent::ThreatModified { .. } => {}
            }
        }

        let has_unexpected_missing_actor = active
            .all_actors()
            .any(|actor| world.entity(actor).is_none() && !active.retired_enemies.contains(&actor));
        let outcome = if has_unexpected_missing_actor {
            Some(CombatOutcome::Interrupted)
        } else if active.allies.iter().all(|actor| {
            world
                .entity(*actor)
                .is_some_and(|entity| !entity.is_alive())
        }) {
            Some(CombatOutcome::Defeat)
        } else if active.retreat_requested {
            Some(CombatOutcome::Retreat)
        } else if active.enemies.iter().all(|actor| {
            active.retired_enemies.contains(actor)
                || world
                    .entity(*actor)
                    .is_some_and(|entity| !entity.is_alive())
        }) {
            Some(CombatOutcome::Victory)
        } else {
            None
        };
        if let Some(outcome) = outcome {
            let active = self.active.take().expect("active session was just checked");
            self.completed = Some(CombatReport {
                outcome,
                started_at_tick: active.started_at_tick,
                ended_at_tick: tick,
                actors: active.actors,
            });
            true
        } else {
            false
        }
    }
}

impl ActiveCombatSession {
    fn all_actors(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.allies.iter().chain(&self.enemies).copied()
    }
}

fn add_to_actor(
    active: &mut ActiveCombatSession,
    actor: EntityId,
    metric: fn(&mut ActorCombatReport) -> &mut u64,
    amount: u64,
) {
    if let Some(report) = active.actors.get_mut(&actor) {
        report.add(metric, amount);
    }
}
