use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use super::COMBAT_TICK_HZ;
use crate::{EntityId, Faction, InternalEffectEvent, MonsterReward, ThreatMode, WorldState};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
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

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ActorCombatReport {
    actor: EntityId,
    faction: Faction,
    definition_id: Option<String>,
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

    pub fn definition_id(&self) -> Option<&str> {
        self.definition_id.as_deref()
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
            definition_id: None,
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

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CombatReport {
    outcome: CombatOutcome,
    started_at_tick: u64,
    ended_at_tick: u64,
    actors: BTreeMap<EntityId, ActorCombatReport>,
    reward_session_id: Option<u64>,
    #[serde(skip)]
    reward_candidates: BTreeMap<EntityId, MonsterRewardSnapshot>,
    #[serde(skip)]
    reward_allies: Vec<EntityId>,
    #[serde(skip)]
    contributing_allies: BTreeSet<EntityId>,
    #[serde(skip)]
    diagnostic_effects_used: bool,
    reward_summary: Option<CombatRewardSummary>,
    rewards_finalized: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RewardedMonster {
    pub(super) actor: EntityId,
    pub(super) definition_id: String,
}

impl RewardedMonster {
    pub const fn actor(&self) -> EntityId {
        self.actor
    }
    pub fn definition_id(&self) -> &str {
        &self.definition_id
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RewardRecipientSummary {
    pub(super) actor: EntityId,
    pub(super) granted: bool,
    pub(super) base_xp: u64,
    pub(super) job_xp: u64,
    pub(super) currency: u64,
    pub(super) items: BTreeMap<String, u32>,
    pub(super) base_levels_gained: u8,
    pub(super) job_levels_gained: u8,
    pub(super) failure: Option<RewardFailure>,
}

impl RewardRecipientSummary {
    pub const fn actor(&self) -> EntityId {
        self.actor
    }
    pub const fn granted(&self) -> bool {
        self.granted
    }
    pub const fn base_xp(&self) -> u64 {
        self.base_xp
    }
    pub const fn job_xp(&self) -> u64 {
        self.job_xp
    }
    pub const fn currency(&self) -> u64 {
        self.currency
    }
    pub fn items(&self) -> &BTreeMap<String, u32> {
        &self.items
    }
    pub const fn base_levels_gained(&self) -> u8 {
        self.base_levels_gained
    }
    pub const fn job_levels_gained(&self) -> u8 {
        self.job_levels_gained
    }
    pub const fn failure(&self) -> Option<RewardFailure> {
        self.failure
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum RewardFailure {
    NoEligibleContribution,
    DiagnosticEffectsUsed,
    PracticeFixture,
    CapacityExceeded,
    SessionNotVictory,
    ProgressionRecordMissing,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CombatRewardSummary {
    pub(super) session_id: u64,
    pub(super) defeated_monsters: Vec<RewardedMonster>,
    pub(super) recipients: Vec<RewardRecipientSummary>,
    pub(super) failure: Option<RewardFailure>,
}

impl CombatRewardSummary {
    pub const fn session_id(&self) -> u64 {
        self.session_id
    }
    pub fn defeated_monsters(&self) -> &[RewardedMonster] {
        &self.defeated_monsters
    }
    pub fn recipients(&self) -> &[RewardRecipientSummary] {
        &self.recipients
    }
    pub const fn failure(&self) -> Option<RewardFailure> {
        self.failure
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct MonsterRewardSnapshot {
    pub actor: EntityId,
    pub definition_id: String,
    pub reward: MonsterReward,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct CombatRewardContext {
    pub session_id: u64,
    pub allies: Vec<EntityId>,
    pub candidates: Vec<MonsterRewardSnapshot>,
    pub contributing_allies: BTreeSet<EntityId>,
    pub diagnostic_effects_used: bool,
}

impl CombatReport {
    pub(super) const fn rewards_finalized(&self) -> bool {
        self.rewards_finalized
    }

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

    pub fn reward_summary(&self) -> Option<&CombatRewardSummary> {
        self.reward_summary.as_ref()
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct CombatSessionState {
    #[serde(skip)]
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
    reward_session_id: Option<u64>,
    reward_candidates: BTreeMap<EntityId, MonsterRewardSnapshot>,
    reward_allies: Vec<EntityId>,
    contributing_allies: BTreeSet<EntityId>,
    diagnostic_effects_used: bool,
}

impl CombatSessionState {
    pub(super) fn save_state_is_valid(&self, tick: u64, next_session_id: Option<u64>) -> bool {
        if self.active.is_some() {
            return false;
        }
        let Some(report) = &self.completed else {
            return true;
        };
        !(report.started_at_tick > report.ended_at_tick
            || report.ended_at_tick > tick
            || report
                .actors
                .iter()
                .any(|(id, actor)| *id != actor.actor || id.as_u64() == 0)
            || report.reward_session_id.is_some_and(|id| {
                id == 0
                    || next_session_id.is_some_and(|next| next <= id)
                    || (next_session_id.is_none() && id != u64::MAX)
            })
            || (report.reward_session_id.is_some() && !report.rewards_finalized)
            || report.reward_summary.as_ref().is_some_and(|summary| {
                Some(summary.session_id) != report.reward_session_id
                    || summary
                        .recipients
                        .iter()
                        .any(|recipient| !report.actors.contains_key(&recipient.actor))
                    || summary
                        .defeated_monsters
                        .iter()
                        .any(|monster| !report.actors.contains_key(&monster.actor))
            }))
    }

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
            reward_session_id: None,
            reward_candidates: BTreeMap::new(),
            reward_allies: Vec::new(),
            contributing_allies: BTreeSet::new(),
            diagnostic_effects_used: false,
        });
        Ok(())
    }

    pub fn set_definition_id(&mut self, actor: EntityId, definition_id: &str) {
        if let Some(report) = self
            .active
            .as_mut()
            .and_then(|active| active.actors.get_mut(&actor))
        {
            report.definition_id = Some(definition_id.to_owned());
        }
    }

    pub fn set_reward_context(
        &mut self,
        session_id: u64,
        candidates: impl IntoIterator<Item = MonsterRewardSnapshot>,
    ) {
        if let Some(active) = self.active.as_mut() {
            active.reward_session_id = Some(session_id);
            active.reward_candidates = candidates
                .into_iter()
                .map(|snapshot| (snapshot.actor, snapshot))
                .collect();
            active.reward_allies = active.allies.clone();
        }
    }

    pub fn mark_diagnostic_effects_used(&mut self) {
        if let Some(active) = self.active.as_mut() {
            active.diagnostic_effects_used = true;
        }
    }

    pub fn reward_context(&self) -> Option<CombatRewardContext> {
        let report = self.completed.as_ref()?;
        let session_id = report.reward_session_id?;
        if report.rewards_finalized {
            return None;
        }
        Some(CombatRewardContext {
            session_id,
            allies: report.reward_allies.clone(),
            candidates: report.reward_candidates.values().cloned().collect(),
            contributing_allies: report.contributing_allies.clone(),
            diagnostic_effects_used: report.diagnostic_effects_used,
        })
    }

    pub fn finalize_rewards(&mut self, summary: CombatRewardSummary) {
        if let Some(report) = self.completed.as_mut()
            && !report.rewards_finalized
        {
            report.reward_summary = Some(summary);
            report.rewards_finalized = true;
            report.reward_candidates.clear();
            report.reward_allies.clear();
            report.contributing_allies.clear();
            report.diagnostic_effects_used = false;
        }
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

    pub fn join_enemy_with_reward(
        &mut self,
        world: &WorldState,
        actor: EntityId,
        definition_id: Option<&str>,
        reward: Option<MonsterRewardSnapshot>,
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
        if let Some(definition_id) = definition_id {
            active
                .actors
                .get_mut(&actor)
                .expect("joined actor report exists")
                .definition_id = Some(definition_id.to_owned());
        }
        if let Some(reward) = reward
            && active.reward_session_id.is_some()
        {
            active.reward_candidates.insert(actor, reward);
        }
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
        record_reward_contributions(active, events);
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
                | InternalEffectEvent::ThreatModified { .. }
                | InternalEffectEvent::AttackBlocked { .. } => {}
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
                reward_session_id: active.reward_session_id,
                reward_candidates: active.reward_candidates,
                reward_allies: active.reward_allies,
                contributing_allies: active.contributing_allies,
                diagnostic_effects_used: active.diagnostic_effects_used,
                reward_summary: None,
                rewards_finalized: false,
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

fn record_reward_contributions(active: &mut ActiveCombatSession, events: &[InternalEffectEvent]) {
    for event in events {
        let contributor = match event {
            InternalEffectEvent::Damage {
                source,
                target,
                effective,
                ..
            } if *effective > 0
                && active.allies.contains(source)
                && active.enemies.contains(target) =>
            {
                Some(*source)
            }
            InternalEffectEvent::Heal {
                source,
                target,
                effective,
                ..
            } if *effective > 0
                && source != target
                && active.allies.contains(source)
                && active.allies.contains(target) =>
            {
                Some(*source)
            }
            InternalEffectEvent::ShieldAbsorbed {
                source,
                target,
                amount,
                ..
            } if *amount > 0
                && active.allies.contains(source)
                && active.allies.contains(target) =>
            {
                Some(*source)
            }
            InternalEffectEvent::ReviveApplied { source, target, .. }
                if active.allies.contains(source) && active.allies.contains(target) =>
            {
                Some(*source)
            }
            InternalEffectEvent::Cleansed { source, target, .. }
                if active.allies.contains(source) && active.allies.contains(target) =>
            {
                Some(*source)
            }
            InternalEffectEvent::StatusApplied {
                source,
                target,
                classification,
                ..
            } if *classification == crate::StatusClassification::Beneficial
                && active.allies.contains(source)
                && active.allies.contains(target) =>
            {
                Some(*source)
            }
            InternalEffectEvent::ThreatModified {
                source,
                target,
                previous,
                current,
                mode: ThreatMode::Taunt { .. },
            } if current > previous
                && active.allies.contains(source)
                && active.enemies.contains(target) =>
            {
                Some(*source)
            }
            _ => None,
        };
        if let Some(contributor) = contributor {
            active.contributing_allies.insert(contributor);
        }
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
