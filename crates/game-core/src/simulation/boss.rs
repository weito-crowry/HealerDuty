use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

use crate::{
    BossEncounterDefinition, CombatSessionError, ContentPack, EntityId, EntityIdOverflow, Faction,
    FieldActorIdentity, FieldActorKind, FieldActorRegistrationError, FieldLifecycleEvent, Health,
    Mana, NpcAssignment, NpcRole, WorldPosition,
};

use super::{Simulation, report::CombatOutcome};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BossEncounterError {
    UnknownEncounter,
    AlreadyConfigured,
    NotConfigured,
    InvalidCandidate(usize),
    NoConfirmedSpawnPoint,
    EntityIdOverflow,
    Registration(FieldActorRegistrationError),
    CombatSession(CombatSessionError),
    CombatActive,
    BossAlive,
}

impl std::fmt::Display for BossEncounterError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownEncounter => formatter.write_str("unknown boss encounter"),
            Self::AlreadyConfigured => formatter.write_str("boss encounter is already configured"),
            Self::NotConfigured => formatter.write_str("boss encounter is not configured"),
            Self::InvalidCandidate(index) => {
                write!(formatter, "invalid boss spawn candidate {index}")
            }
            Self::NoConfirmedSpawnPoint => {
                formatter.write_str("boss spawn point is not adapter-confirmed")
            }
            Self::EntityIdOverflow => formatter.write_str("entity ID space is exhausted"),
            Self::Registration(error) => error.fmt(formatter),
            Self::CombatSession(error) => error.fmt(formatter),
            Self::CombatActive => formatter.write_str("boss encounter cannot change during combat"),
            Self::BossAlive => formatter.write_str("boss encounter actor is still alive"),
        }
    }
}

impl std::error::Error for BossEncounterError {}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct BossEncounterRuntime {
    boss_actor: Option<EntityId>,
    spawn_confirmed: bool,
    #[serde(skip)]
    summon_candidates: Vec<usize>,
    phase_index: usize,
    summoned_total: u8,
    skipped_summons: u8,
    summons: BTreeMap<EntityId, BossSummonActor>,
    pending_summons: VecDeque<PendingSummon>,
    boss_knocked_out_at: Option<u64>,
    completed: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct BossSummonActor {
    monster_id: String,
    knocked_out_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct PendingSummon {
    entered_at: u64,
    next_attempt_at: u64,
    expires_at: u64,
}

impl BossEncounterRuntime {
    fn new() -> Self {
        Self {
            boss_actor: None,
            spawn_confirmed: false,
            summon_candidates: Vec::new(),
            phase_index: 0,
            summoned_total: 0,
            skipped_summons: 0,
            summons: BTreeMap::new(),
            pending_summons: VecDeque::new(),
            boss_knocked_out_at: None,
            completed: false,
        }
    }

    fn reset_for_rechallenge(&mut self) {
        self.boss_actor = None;
        self.phase_index = 0;
        self.summoned_total = 0;
        self.skipped_summons = 0;
        self.summons.clear();
        self.pending_summons.clear();
        self.boss_knocked_out_at = None;
        self.completed = false;
    }

    pub(super) fn clear_adapter_candidates(&mut self) {
        self.summon_candidates.clear();
    }

    pub(super) fn save_state_is_valid(
        &self,
        definition: &BossEncounterDefinition,
        world: &crate::WorldState,
        actors: &BTreeMap<EntityId, crate::FieldActorRegistration>,
    ) -> bool {
        let maximum_summons = definition
            .summon()
            .map_or(0, |summon| usize::from(summon.maximum_count()));
        if self.phase_index > definition.phases().len()
            || usize::from(self.summoned_total) > maximum_summons
            || self.summons.len() > maximum_summons
            || self.summons.len() + usize::from(self.summoned_total) < self.summons.len()
            || self.summons.values().any(|summon| {
                definition
                    .summon()
                    .is_none_or(|config| config.monster_id() != summon.monster_id)
            })
            || self.pending_summons.iter().any(|pending| {
                pending.entered_at > pending.next_attempt_at
                    || pending.next_attempt_at > pending.expires_at
            })
        {
            return false;
        }
        if let Some(boss) = self.boss_actor {
            if let Some(entity) = world.entity(boss) {
                if entity.faction() != Faction::Enemy
                    || actors.get(&boss).is_none_or(|registration| {
                        registration.identity().kind() != FieldActorKind::Monster
                            || registration.identity().definition_id() != definition.monster_id()
                    })
                {
                    return false;
                }
            } else if !self.completed {
                return false;
            }
        }
        self.summons.keys().all(|actor| {
            world
                .entity(*actor)
                .is_some_and(|entity| entity.faction() == Faction::Enemy)
                && actors.get(actor).is_some_and(|registration| {
                    registration.identity().kind() == FieldActorKind::Monster
                        && definition.summon().is_some_and(|config| {
                            registration.identity().definition_id() == config.monster_id()
                        })
                })
        })
    }
}

impl Simulation {
    pub fn configure_boss_encounters(
        &mut self,
        content: &ContentPack,
    ) -> Result<(), BossEncounterError> {
        for (id, _) in content.boss_encounters() {
            self.configure_boss_encounter(content, id)?;
        }
        Ok(())
    }

    pub fn configure_boss_encounter(
        &mut self,
        content: &ContentPack,
        encounter_id: &str,
    ) -> Result<(), BossEncounterError> {
        if self.boss_encounters.contains_key(encounter_id) {
            return Err(BossEncounterError::AlreadyConfigured);
        }
        if content.boss_encounter(encounter_id).is_none() {
            return Err(BossEncounterError::UnknownEncounter);
        }
        self.boss_encounters
            .insert(encounter_id.to_owned(), BossEncounterRuntime::new());
        Ok(())
    }

    pub fn boss_spawn_points(
        &self,
        encounter_id: &str,
        content: &ContentPack,
    ) -> Option<Vec<WorldPosition>> {
        let definition = content.boss_encounter(encounter_id)?;
        self.boss_encounters
            .contains_key(encounter_id)
            .then(|| vec![definition.spawn_point()])
    }

    pub fn boss_spawn_candidates_due(&self, encounter_id: &str) -> bool {
        self.boss_encounters
            .get(encounter_id)
            .is_some_and(|runtime| runtime.boss_actor.is_none() && !runtime.completed)
    }

    pub fn boss_summon_candidates_due(&self, content: &ContentPack, encounter_id: &str) -> bool {
        let Some(definition) = content.boss_encounter(encounter_id) else {
            return false;
        };
        let Some(runtime) = self.boss_encounters.get(encounter_id) else {
            return false;
        };
        let retry_due = runtime
            .pending_summons
            .front()
            .is_some_and(|pending| pending.next_attempt_at <= self.tick.saturating_add(1));
        let phase_may_summon_this_tick = runtime.boss_actor.is_some_and(|boss| {
            self.combat_session
                .rosters()
                .is_some_and(|(_, enemies)| enemies.contains(&boss))
        }) && definition.summon().is_some_and(|summon| {
            u16::from(runtime.summoned_total)
                .saturating_add(u16::try_from(runtime.pending_summons.len()).unwrap_or(u16::MAX))
                < u16::from(summon.maximum_count())
                && definition
                    .phases()
                    .iter()
                    .skip(runtime.phase_index + 1)
                    .any(|phase| phase.summon_count() > 0)
        });
        retry_due || phase_may_summon_this_tick
    }

    pub fn set_boss_spawn_candidates(
        &mut self,
        content: &ContentPack,
        encounter_id: &str,
        candidates: &[usize],
    ) -> Result<(), BossEncounterError> {
        let definition = content
            .boss_encounter(encounter_id)
            .ok_or(BossEncounterError::UnknownEncounter)?;
        let runtime = self
            .boss_encounters
            .get_mut(encounter_id)
            .ok_or(BossEncounterError::NotConfigured)?;
        if let Some(index) = candidates.iter().copied().find(|index| *index != 0) {
            return Err(BossEncounterError::InvalidCandidate(index));
        }
        let should_spawn =
            runtime.boss_actor.is_none() && !runtime.completed && candidates.contains(&0);
        if should_spawn
            && self
                .world
                .entities()
                .iter()
                .any(|entity| entity.position().distance_to(definition.spawn_point()) < 2.0)
        {
            runtime.spawn_confirmed = false;
            return Err(BossEncounterError::NoConfirmedSpawnPoint);
        }
        runtime.spawn_confirmed = candidates.contains(&0);
        if should_spawn {
            let actor = self.spawn_boss_actor(content, definition)?;
            self.boss_encounters
                .get_mut(encounter_id)
                .expect("configured encounter remains present")
                .boss_actor = Some(actor);
        }
        Ok(())
    }

    pub fn boss_summon_spawn_points(
        &self,
        encounter_id: &str,
        content: &ContentPack,
    ) -> Option<Vec<WorldPosition>> {
        let definition = content.boss_encounter(encounter_id)?;
        self.boss_encounters.get(encounter_id)?;
        Some(
            definition
                .summon()?
                .spawn_points()
                .iter()
                .map(crate::SpawnPoint::position)
                .collect(),
        )
    }

    pub fn set_boss_summon_candidates(
        &mut self,
        content: &ContentPack,
        encounter_id: &str,
        candidates: &[usize],
    ) -> Result<(), BossEncounterError> {
        let definition = content
            .boss_encounter(encounter_id)
            .ok_or(BossEncounterError::UnknownEncounter)?;
        let points = definition
            .summon()
            .map_or(&[][..], |summon| summon.spawn_points());
        if let Some(index) = candidates
            .iter()
            .copied()
            .find(|index| *index >= points.len())
        {
            return Err(BossEncounterError::InvalidCandidate(index));
        }
        let runtime = self
            .boss_encounters
            .get_mut(encounter_id)
            .ok_or(BossEncounterError::NotConfigured)?;
        let mut available = candidates.to_vec();
        available.sort_unstable();
        available.dedup();
        runtime.summon_candidates = available;
        Ok(())
    }

    pub fn boss_actor(&self, encounter_id: &str) -> Option<EntityId> {
        self.boss_encounters.get(encounter_id)?.boss_actor
    }

    pub fn boss_summon_actors(&self, encounter_id: &str) -> Vec<EntityId> {
        self.boss_encounters
            .get(encounter_id)
            .map(|runtime| runtime.summons.keys().copied().collect())
            .unwrap_or_default()
    }

    pub fn boss_phase_index(&self, encounter_id: &str) -> Option<usize> {
        Some(self.boss_encounters.get(encounter_id)?.phase_index)
    }

    pub fn boss_skipped_summons(&self, encounter_id: &str) -> Option<u8> {
        Some(self.boss_encounters.get(encounter_id)?.skipped_summons)
    }

    pub fn can_rechallenge_boss(&self, content: &ContentPack, encounter_id: &str) -> bool {
        let Some(definition) = content.boss_encounter(encounter_id) else {
            return false;
        };
        let Some(runtime) = self.boss_encounters.get(encounter_id) else {
            return false;
        };
        runtime.completed
            && self.combat_session.rosters().is_none()
            && runtime.boss_actor.is_none()
            && runtime.summons.is_empty()
            && !self.world.entities().iter().any(|entity| {
                entity.position().distance_to(definition.spawn_point()) < 2.0
                    && runtime.boss_actor != Some(entity.id())
                    && !runtime.summons.contains_key(&entity.id())
            })
    }

    pub fn rechallenge_boss(
        &mut self,
        content: &ContentPack,
        encounter_id: &str,
    ) -> Result<EntityId, BossEncounterError> {
        if self.combat_session.rosters().is_some() {
            return Err(BossEncounterError::CombatActive);
        }
        let definition = content
            .boss_encounter(encounter_id)
            .ok_or(BossEncounterError::UnknownEncounter)?;
        let runtime = self
            .boss_encounters
            .get(encounter_id)
            .ok_or(BossEncounterError::NotConfigured)?;
        if !runtime.completed {
            return Err(BossEncounterError::NotConfigured);
        }
        if runtime.boss_actor.is_some() || !runtime.summons.is_empty() {
            return Err(BossEncounterError::BossAlive);
        }
        if !runtime.spawn_confirmed {
            return Err(BossEncounterError::NoConfirmedSpawnPoint);
        }
        let old_actors = std::iter::once(runtime.boss_actor)
            .flatten()
            .chain(runtime.summons.keys().copied())
            .collect::<Vec<_>>();
        if self.world.entities().iter().any(|entity| {
            !old_actors.contains(&entity.id())
                && entity.position().distance_to(definition.spawn_point()) < 2.0
        }) {
            return Err(BossEncounterError::NoConfirmedSpawnPoint);
        }
        for actor in old_actors {
            self.despawn_boss_actor(encounter_id, actor);
        }
        self.boss_encounters
            .get_mut(encounter_id)
            .expect("configured encounter remains present")
            .reset_for_rechallenge();
        let actor = self.spawn_boss_actor(content, definition)?;
        self.boss_encounters
            .get_mut(encounter_id)
            .expect("configured encounter remains present")
            .boss_actor = Some(actor);
        Ok(actor)
    }

    pub(super) fn is_boss_actor(&self, actor: EntityId) -> bool {
        self.boss_encounters.values().any(|runtime| {
            runtime.boss_actor == Some(actor) || runtime.summons.contains_key(&actor)
        })
    }

    pub(super) fn active_session_contains_boss(&self) -> bool {
        self.combat_session
            .rosters()
            .is_some_and(|(_, enemies)| enemies.iter().any(|actor| self.is_boss_actor(*actor)))
    }

    pub(super) fn loadout_for_monster<'a>(
        &self,
        content: &'a ContentPack,
        actor: EntityId,
    ) -> Option<&'a crate::MonsterCombatLoadout> {
        let registration = self.field_actors.get(&actor)?;
        let monster = content.monster(registration.identity().definition_id())?;
        let runtime = self
            .boss_encounters
            .values()
            .find(|runtime| runtime.boss_actor == Some(actor))?;
        let encounter = content.boss_encounters().find_map(|(_, definition)| {
            (definition.monster_id() == monster.id()).then_some(definition)
        })?;
        encounter
            .phases()
            .get(runtime.phase_index)
            .map(crate::BossPhaseDefinition::combat_loadout)
            .or_else(|| monster.combat_loadout())
    }

    pub(super) fn advance_boss_phases(
        &mut self,
        content: &ContentPack,
        combat_events: &mut Vec<super::CombatEvent>,
    ) {
        let ids = self.boss_encounters.keys().cloned().collect::<Vec<_>>();
        for id in &ids {
            let Some(definition) = content.boss_encounter(id) else {
                continue;
            };
            let Some(actor) = self
                .boss_encounters
                .get(id)
                .and_then(|runtime| runtime.boss_actor)
            else {
                continue;
            };
            if !self
                .combat_session
                .rosters()
                .is_some_and(|(_, enemies)| enemies.contains(&actor))
            {
                continue;
            }
            let Some(entity) = self.world.entity(actor) else {
                continue;
            };
            if !entity.is_alive() {
                continue;
            }
            let runtime = self
                .boss_encounters
                .get_mut(id)
                .expect("encounter id came from runtime");
            while let Some(next_phase) = definition.phases().get(runtime.phase_index + 1) {
                let Some(threshold) = next_phase.enter_at_hp_percent() else {
                    break;
                };
                if u64::from(entity.current_hp()) * 100
                    > u64::from(entity.maximum_hp()) * u64::from(threshold)
                {
                    break;
                }
                runtime.phase_index += 1;
                combat_events.push(super::CombatEvent::BossPhaseChanged {
                    actor,
                    phase_name: next_phase.display_name().to_owned(),
                });
                if next_phase.summon_count() > 0
                    && let Some(summon) = definition.summon()
                {
                    for _ in 0..next_phase.summon_count() {
                        if runtime.summoned_total as u16 + runtime.pending_summons.len() as u16
                            >= u16::from(summon.maximum_count())
                        {
                            break;
                        }
                        runtime.pending_summons.push_back(PendingSummon {
                            entered_at: self.tick,
                            next_attempt_at: self.tick,
                            expires_at: self
                                .tick
                                .saturating_add(u64::from(summon.retry_window_ticks())),
                        });
                    }
                }
            }
        }
        for id in ids {
            self.advance_pending_summons(content, &id, combat_events);
        }
    }

    fn advance_pending_summons(
        &mut self,
        content: &ContentPack,
        encounter_id: &str,
        combat_events: &mut Vec<super::CombatEvent>,
    ) {
        loop {
            let Some(definition) = content.boss_encounter(encounter_id) else {
                return;
            };
            let Some(summon) = definition.summon() else {
                return;
            };
            let Some(front) = self
                .boss_encounters
                .get(encounter_id)
                .and_then(|runtime| runtime.pending_summons.front().copied())
            else {
                return;
            };
            if front.next_attempt_at > self.tick {
                return;
            }
            let candidate = self.boss_encounters.get(encounter_id).and_then(|runtime| {
                runtime.summon_candidates.iter().find_map(|index| {
                    let point = summon.spawn_points().get(*index)?.position();
                    self.world
                        .entities()
                        .iter()
                        .all(|entity| entity.position().distance_to(point) >= 2.0)
                        .then_some(point)
                })
            });
            if let Some(position) = candidate
                && let Ok(actor) =
                    self.spawn_boss_summon(content, encounter_id, summon.monster_id(), position)
            {
                if let Some(runtime) = self.boss_encounters.get_mut(encounter_id) {
                    runtime.pending_summons.pop_front();
                    runtime.summoned_total = runtime.summoned_total.saturating_add(1);
                    runtime.summons.insert(
                        actor,
                        BossSummonActor {
                            monster_id: summon.monster_id().to_owned(),
                            knocked_out_at: None,
                        },
                    );
                }
                continue;
            }
            if self.tick >= front.expires_at {
                if let Some(runtime) = self.boss_encounters.get_mut(encounter_id) {
                    runtime.pending_summons.pop_front();
                    runtime.skipped_summons = runtime.skipped_summons.saturating_add(1);
                    if let Some(boss) = runtime.boss_actor {
                        combat_events.push(super::CombatEvent::BossSummonSkipped {
                            actor: boss,
                            monster_id: summon.monster_id().to_owned(),
                        });
                    }
                }
                continue;
            }
            if let Some(runtime) = self.boss_encounters.get_mut(encounter_id)
                && let Some(pending) = runtime.pending_summons.front_mut()
            {
                pending.next_attempt_at = self
                    .tick
                    .saturating_add(u64::from(summon.retry_interval_ticks()));
            }
            return;
        }
    }

    pub(super) fn advance_boss_retirement(&mut self, content: &ContentPack) {
        let ids = self.boss_encounters.keys().cloned().collect::<Vec<_>>();
        let mut retire = Vec::new();
        for id in &ids {
            let Some(definition) = content.boss_encounter(id) else {
                continue;
            };
            let Some(runtime) = self.boss_encounters.get_mut(id) else {
                continue;
            };
            if let Some(actor) = runtime.boss_actor
                && let Some(entity) = self.world.entity(actor)
                && !entity.is_alive()
            {
                let knocked_out_at = *runtime.boss_knocked_out_at.get_or_insert(self.tick);
                if self.tick.saturating_sub(knocked_out_at) >= u64::from(definition.corpse_ticks())
                {
                    retire.push((id.clone(), actor, definition.monster_id().to_owned()));
                    runtime.boss_actor = None;
                    runtime.completed = true;
                }
            }
            if let Some(summon) = definition.summon() {
                for (&actor, state) in &mut runtime.summons {
                    if self
                        .world
                        .entity(actor)
                        .is_some_and(|entity| !entity.is_alive())
                    {
                        let knocked_out_at = *state.knocked_out_at.get_or_insert(self.tick);
                        if self.tick.saturating_sub(knocked_out_at)
                            >= u64::from(definition.corpse_ticks())
                        {
                            retire.push((id.clone(), actor, state.monster_id.clone()));
                        }
                    }
                }
                let retiring = retire
                    .iter()
                    .filter(|(owner, _, _)| owner == id)
                    .map(|(_, actor, _)| *actor)
                    .collect::<Vec<_>>();
                for actor in retiring {
                    runtime.summons.remove(&actor);
                }
                let _ = summon;
            }
        }
        for (id, actor, monster_id) in retire {
            self.combat_session.record_normal_enemy_retirement(actor);
            self.push_boss_despawn(&id, actor, &monster_id);
            self.despawn_entity(actor);
        }
    }

    pub(super) fn cleanup_boss_encounters_for_outcome(&mut self, outcome: CombatOutcome) {
        let ids = self.boss_encounters.keys().cloned().collect::<Vec<_>>();
        for id in ids {
            let Some(runtime) = self.boss_encounters.get_mut(&id) else {
                continue;
            };
            runtime.pending_summons.clear();
            runtime.spawn_confirmed = false;
            if outcome == CombatOutcome::Victory {
                runtime.completed = true;
                continue;
            }
            let actors = std::iter::once(runtime.boss_actor)
                .flatten()
                .chain(runtime.summons.keys().copied())
                .collect::<Vec<_>>();
            runtime.reset_for_rechallenge();
            runtime.spawn_confirmed = false;
            runtime.completed = true;
            for actor in actors {
                self.despawn_boss_actor(&id, actor);
            }
        }
    }

    fn spawn_boss_actor(
        &mut self,
        content: &ContentPack,
        definition: &BossEncounterDefinition,
    ) -> Result<EntityId, BossEncounterError> {
        self.spawn_monster_field_actor(
            content,
            definition.monster_id(),
            definition.spawn_point(),
            definition.id(),
        )
    }

    fn spawn_boss_summon(
        &mut self,
        content: &ContentPack,
        encounter_id: &str,
        monster_id: &str,
        position: WorldPosition,
    ) -> Result<EntityId, BossEncounterError> {
        let actor = self.spawn_monster_field_actor(content, monster_id, position, encounter_id)?;
        let joined = match self.combat_session.join_enemy_with_reward(
            &self.world,
            actor,
            Some(monster_id),
            None,
        ) {
            Ok(joined) => joined,
            Err(error) => {
                self.despawn_boss_actor(encounter_id, actor);
                return Err(BossEncounterError::CombatSession(error));
            }
        };
        if !joined {
            self.despawn_boss_actor(encounter_id, actor);
            return Err(BossEncounterError::CombatActive);
        }
        self.active_npc_session_actors.insert(actor);
        if let Some((allies, _)) = self.combat_session.rosters() {
            let target = allies
                .iter()
                .filter_map(|ally| {
                    let entity = self.world.entity(*ally)?;
                    entity
                        .is_alive()
                        .then_some((entity.position().distance_to(position), *ally))
                })
                .min_by(|left, right| {
                    left.0
                        .total_cmp(&right.0)
                        .then_with(|| left.1.cmp(&right.1))
                })
                .map(|(_, actor)| actor);
            if let Some(target) = target {
                self.threats
                    .establish_engagement(&self.world, actor, target);
                self.refresh_threat_targets();
            }
        }
        Ok(actor)
    }

    fn spawn_monster_field_actor(
        &mut self,
        content: &ContentPack,
        monster_id: &str,
        position: WorldPosition,
        encounter_id: &str,
    ) -> Result<EntityId, BossEncounterError> {
        let monster = content
            .monster(monster_id)
            .ok_or(BossEncounterError::UnknownEncounter)?;
        let actor = self
            .spawn_entity_with_state(
                Health::new(monster.max_hp(), monster.max_hp()),
                Mana::new(monster.max_mp(), monster.max_mp()),
                Faction::Enemy,
                position,
            )
            .map_err(|EntityIdOverflow| BossEncounterError::EntityIdOverflow)?;
        let assignment = NpcAssignment::new(actor, NpcRole::Enemy, None)
            .with_personality_profile_id(monster.personality_profile_id());
        let identity = FieldActorIdentity::new(
            FieldActorKind::Monster,
            monster.id(),
            monster.display_name(),
        );
        if let Err(error) = self.register_field_actor(content, actor, identity, Some(assignment)) {
            self.despawn_entity(actor);
            return Err(BossEncounterError::Registration(error));
        }
        self.field_lifecycle_events
            .push(FieldLifecycleEvent::Spawned {
                region_id: format!("boss:{encounter_id}"),
                actor,
                monster_id: monster_id.to_owned(),
            });
        Ok(actor)
    }

    fn despawn_boss_actor(&mut self, encounter_id: &str, actor: EntityId) {
        let monster_id = self
            .field_actors
            .get(&actor)
            .map(|registration| registration.identity().definition_id().to_owned());
        if let Some(monster_id) = monster_id {
            self.push_boss_despawn(encounter_id, actor, &monster_id);
        }
        self.despawn_entity(actor);
    }

    fn push_boss_despawn(&mut self, encounter_id: &str, actor: EntityId, monster_id: &str) {
        if self.world.entity(actor).is_some() {
            self.field_lifecycle_events
                .push(FieldLifecycleEvent::Despawned {
                    region_id: format!("boss:{encounter_id}"),
                    actor,
                    monster_id: monster_id.to_owned(),
                });
        }
    }
}
