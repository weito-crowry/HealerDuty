use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{
    ContentPack, EntityId, EntityIdOverflow, Faction, FieldActorIdentity, FieldActorKind,
    FieldActorRegistrationError, Health, LineOfSight, LineOfSightResults, Mana, MonsterAggroPolicy,
    NpcAiState, NpcAssignment, NpcMovementKind, NpcRole, NpcSpatialSnapshot, SpawnPoint,
    WorldPosition,
};

use super::Simulation;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FieldLifecycleEvent {
    Spawned {
        region_id: String,
        actor: EntityId,
        monster_id: String,
    },
    Despawned {
        region_id: String,
        actor: EntityId,
        monster_id: String,
    },
}

impl FieldLifecycleEvent {
    pub const fn actor(&self) -> EntityId {
        match self {
            Self::Spawned { actor, .. } | Self::Despawned { actor, .. } => *actor,
        }
    }

    pub fn region_id(&self) -> &str {
        match self {
            Self::Spawned { region_id, .. } | Self::Despawned { region_id, .. } => region_id,
        }
    }

    pub fn monster_id(&self) -> &str {
        match self {
            Self::Spawned { monster_id, .. } | Self::Despawned { monster_id, .. } => monster_id,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FieldSpawnError {
    UnknownRegion(String),
    AlreadyConfigured(String),
    NotConfigured(String),
    InvalidCandidate(usize),
    EntityIdOverflow,
    Registration(FieldActorRegistrationError),
}

impl std::fmt::Display for FieldSpawnError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownRegion(region) => write!(formatter, "unknown spawn region '{region}'"),
            Self::AlreadyConfigured(region) => {
                write!(formatter, "spawn region '{region}' is already configured")
            }
            Self::NotConfigured(region) => {
                write!(formatter, "spawn region '{region}' is not configured")
            }
            Self::InvalidCandidate(index) => {
                write!(formatter, "spawn point index {index} is out of range")
            }
            Self::EntityIdOverflow => formatter.write_str("entity ID space is exhausted"),
            Self::Registration(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for FieldSpawnError {}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct FieldSpawnRuntime {
    #[serde(skip)]
    maximum_count: usize,
    #[serde(skip)]
    corpse_ticks: u32,
    #[serde(skip)]
    respawn_ticks: u32,
    #[serde(skip)]
    spawn_points: Vec<SpawnPoint>,
    #[serde(skip)]
    available_points: Vec<usize>,
    initial_monsters: Vec<String>,
    #[serde(skip)]
    monster_cycle: Vec<String>,
    next_monster: usize,
    pub(super) active: BTreeMap<EntityId, ActiveFieldMonster>,
    pending_respawns: Vec<PendingFieldRespawn>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct ActiveFieldMonster {
    pub(super) monster_id: String,
    pub(super) knocked_out_at: Option<u64>,
    pub(super) home_position: WorldPosition,
    pub(super) next_patrol_tick: u64,
    pub(super) patrol_index: u8,
    pub(super) returning_home: bool,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct PendingFieldRespawn {
    due_tick: u64,
}

impl FieldSpawnRuntime {
    fn from_content(region: &crate::SpawnRegion) -> Self {
        let spawn_points = region.spawn_points().to_vec();
        Self {
            maximum_count: usize::from(region.maximum_count()),
            corpse_ticks: region.corpse_ticks(),
            respawn_ticks: region.respawn_ticks(),
            available_points: Vec::new(),
            spawn_points,
            initial_monsters: region.initial_monsters().to_vec(),
            monster_cycle: region.monster_cycle().to_vec(),
            next_monster: 0,
            active: BTreeMap::new(),
            pending_respawns: Vec::new(),
        }
    }

    pub(super) fn clear_adapter_candidates(&mut self) {
        self.available_points.clear();
    }

    pub(super) fn save_state_matches_content(&self, region: &crate::SpawnRegion) -> bool {
        self.maximum_count == usize::from(region.maximum_count())
            && self.corpse_ticks == region.corpse_ticks()
            && self.respawn_ticks == region.respawn_ticks()
            && self.spawn_points == region.spawn_points()
            && self.monster_cycle == region.monster_cycle()
            && self.initial_monsters.len() <= region.initial_monsters().len()
            && region.initial_monsters().ends_with(&self.initial_monsters)
            && self.active.len() <= self.maximum_count
            && self.active.values().all(|active| {
                active.home_position.is_finite()
                    && self
                        .spawn_points
                        .iter()
                        .any(|point| point.position() == active.home_position)
            })
    }

    pub(super) fn restore_content_config(&mut self, region: &crate::SpawnRegion) -> bool {
        if self.initial_monsters.len() > region.initial_monsters().len()
            || !region.initial_monsters().ends_with(&self.initial_monsters)
            || self.active.len() > usize::from(region.maximum_count())
            || self.active.values().any(|active| {
                !active.home_position.is_finite()
                    || !region
                        .spawn_points()
                        .iter()
                        .any(|point| point.position() == active.home_position)
            })
        {
            return false;
        }
        self.maximum_count = usize::from(region.maximum_count());
        self.corpse_ticks = region.corpse_ticks();
        self.respawn_ticks = region.respawn_ticks();
        self.spawn_points = region.spawn_points().to_vec();
        self.monster_cycle = region.monster_cycle().to_vec();
        self.available_points.clear();
        true
    }
}

impl Simulation {
    pub fn configure_field_spawns(
        &mut self,
        content: &ContentPack,
        region_id: &str,
    ) -> Result<(), FieldSpawnError> {
        if self.field_spawns.contains_key(region_id) {
            return Err(FieldSpawnError::AlreadyConfigured(region_id.to_owned()));
        }
        let region = content
            .spawn_region(region_id)
            .ok_or_else(|| FieldSpawnError::UnknownRegion(region_id.to_owned()))?;
        self.field_spawns.insert(
            region_id.to_owned(),
            FieldSpawnRuntime::from_content(region),
        );
        Ok(())
    }

    pub fn field_spawn_points(&self, region_id: &str) -> Option<Vec<WorldPosition>> {
        self.field_spawns.get(region_id).map(|runtime| {
            runtime
                .spawn_points
                .iter()
                .map(SpawnPoint::position)
                .collect()
        })
    }

    pub fn field_spawn_candidates_due(&self, region_id: &str) -> bool {
        self.field_spawns.get(region_id).is_some_and(|runtime| {
            !runtime.initial_monsters.is_empty()
                || runtime
                    .pending_respawns
                    .iter()
                    .any(|pending| pending.due_tick <= self.tick.saturating_add(1))
        })
    }

    /// Supplies point indices that the active space adapter has confirmed are
    /// reachable and clear for the next fixed-tick spawn attempt.
    pub fn set_field_spawn_candidates(
        &mut self,
        region_id: &str,
        candidates: &[usize],
    ) -> Result<(), FieldSpawnError> {
        let runtime = self
            .field_spawns
            .get_mut(region_id)
            .ok_or_else(|| FieldSpawnError::NotConfigured(region_id.to_owned()))?;
        if let Some(index) = candidates
            .iter()
            .copied()
            .find(|index| *index >= runtime.spawn_points.len())
        {
            return Err(FieldSpawnError::InvalidCandidate(index));
        }
        let mut available = candidates.to_vec();
        available.sort_unstable();
        available.dedup();
        runtime.available_points = available;
        Ok(())
    }

    pub fn take_field_lifecycle_events(&mut self) -> Vec<FieldLifecycleEvent> {
        std::mem::take(&mut self.field_lifecycle_events)
    }

    pub(super) fn advance_field_lifecycle(&mut self, content: &ContentPack) {
        self.advance_field_despawns();
        let region_ids = self.field_spawns.keys().cloned().collect::<Vec<_>>();
        for region_id in region_ids {
            loop {
                let next = {
                    let Some(runtime) = self.field_spawns.get(&region_id) else {
                        break;
                    };
                    if runtime.active.len() >= runtime.maximum_count {
                        break;
                    }
                    if let Some(monster_id) = runtime.initial_monsters.first() {
                        Some((monster_id.clone(), None))
                    } else if let Some(index) = runtime
                        .pending_respawns
                        .iter()
                        .enumerate()
                        .filter(|(_, pending)| pending.due_tick <= self.tick)
                        .min_by_key(|(_, pending)| pending.due_tick)
                        .map(|(index, _)| index)
                    {
                        let monster_id = runtime.monster_cycle
                            [runtime.next_monster % runtime.monster_cycle.len()]
                        .clone();
                        Some((monster_id, Some(index)))
                    } else {
                        None
                    }
                };
                let Some((monster_id, pending_index)) = next else {
                    break;
                };
                let candidate = self.field_spawns.get(&region_id).and_then(|runtime| {
                    runtime.available_points.iter().find_map(|index| {
                        let point = runtime.spawn_points[*index].position();
                        self.world
                            .entities()
                            .iter()
                            .all(|entity| entity.position().distance_to(point) >= 2.0)
                            .then_some(point)
                    })
                });
                let Some(position) = candidate else {
                    break;
                };
                let Some(monster) = content.monster(&monster_id) else {
                    break;
                };
                let monster = monster.clone();
                let actor = match self.spawn_entity_with_state(
                    Health::new(monster.max_hp(), monster.max_hp()),
                    Mana::new(monster.max_mp(), monster.max_mp()),
                    Faction::Enemy,
                    position,
                ) {
                    Ok(actor) => actor,
                    Err(EntityIdOverflow) => break,
                };
                let assignment = NpcAssignment::new(actor, NpcRole::Enemy, None)
                    .with_personality_profile_id(monster.personality_profile_id());
                let identity = FieldActorIdentity::new(
                    FieldActorKind::Monster,
                    monster.id(),
                    monster.display_name(),
                );
                if self
                    .register_field_actor(content, actor, identity, Some(assignment))
                    .is_err()
                {
                    self.despawn_entity(actor);
                    break;
                }
                let runtime = self
                    .field_spawns
                    .get_mut(&region_id)
                    .expect("configured spawn region remains present");
                if let Some(index) = pending_index {
                    runtime.pending_respawns.remove(index);
                    runtime.next_monster = runtime.next_monster.saturating_add(1);
                } else {
                    runtime.initial_monsters.remove(0);
                }
                runtime.active.insert(
                    actor,
                    ActiveFieldMonster {
                        monster_id: monster_id.clone(),
                        knocked_out_at: None,
                        home_position: position,
                        next_patrol_tick: self.tick.saturating_add(
                            monster
                                .behavior()
                                .map_or(40, |behavior| u64::from(behavior.patrol_interval_ticks())),
                        ),
                        patrol_index: 0,
                        returning_home: false,
                    },
                );
                self.field_lifecycle_events
                    .push(FieldLifecycleEvent::Spawned {
                        region_id: region_id.clone(),
                        actor,
                        monster_id,
                    });
            }
        }
    }

    pub(super) fn advance_field_despawns(&mut self) {
        let region_ids = self.field_spawns.keys().cloned().collect::<Vec<_>>();
        let mut due_despawns = Vec::new();
        for region_id in &region_ids {
            let Some(runtime) = self.field_spawns.get_mut(region_id) else {
                continue;
            };
            for (&actor, active) in &mut runtime.active {
                if self
                    .world
                    .entity(actor)
                    .is_some_and(|entity| !entity.is_alive())
                {
                    let knocked_out_at = *active.knocked_out_at.get_or_insert(self.tick);
                    if self.tick.saturating_sub(knocked_out_at) >= u64::from(runtime.corpse_ticks) {
                        due_despawns.push(actor);
                    }
                }
            }
        }
        for actor in due_despawns {
            self.combat_session.record_normal_enemy_retirement(actor);
            self.despawn_entity(actor);
        }
    }

    pub(super) fn process_field_aggro(
        &mut self,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
    ) {
        if self.active_session_contains_boss() {
            return;
        }
        if self.combat_session.rosters().is_none()
            && matches!(
                self.party_state.order(),
                crate::PartyOrder::Wait | crate::PartyOrder::Rest
            )
        {
            return;
        }
        let Some(mut allies) = self.living_party_actor_ids() else {
            return;
        };
        allies.sort_unstable();
        let detected = self.detecting_field_monsters(content, line_of_sight, &allies);
        if self.field_aggro_requires_clear {
            if !detected.is_empty() {
                return;
            }
            self.field_aggro_requires_clear = false;
        }
        if self.tick < self.field_aggro_grace_until_tick {
            return;
        }

        if self.combat_session.rosters().is_none() {
            let Some(first) = detected.first().copied() else {
                return;
            };
            if !self.start_field_encounter(content, first) {
                return;
            }
        }

        let Some((session_allies, session_enemies)) = self.combat_session.rosters() else {
            return;
        };
        let session_allies = session_allies.to_vec();
        let session_enemies = session_enemies.to_vec();
        let proactively_detected = self
            .detecting_field_monsters(content, line_of_sight, &session_allies)
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        let session_monsters = session_enemies
            .iter()
            .filter_map(|actor| {
                let registration = self.field_actors.get(actor)?;
                (registration.identity.kind() == FieldActorKind::Monster)
                    .then_some((*actor, registration.identity.definition_id().to_owned()))
            })
            .collect::<Vec<_>>();
        let mut candidates = self
            .field_spawns
            .values()
            .flat_map(|runtime| runtime.active.iter())
            .filter_map(|(&actor, active)| {
                let definition = content.monster(&active.monster_id)?;
                let behavior = definition.behavior()?;
                let alive = self
                    .world
                    .entity(actor)
                    .is_some_and(|entity| entity.is_alive());
                if !alive || session_enemies.contains(&actor) {
                    return None;
                }
                let should_join = match behavior.aggro_policy() {
                    MonsterAggroPolicy::Passive => false,
                    MonsterAggroPolicy::Proactive => {
                        proactively_detected.contains(&actor)
                            || (behavior.social_link_range_m() > 0
                                && self.has_social_link(
                                    actor,
                                    definition.id(),
                                    behavior.social_link_range_m(),
                                    &session_monsters,
                                    line_of_sight,
                                ))
                    }
                    MonsterAggroPolicy::Social if behavior.social_link_range_m() > 0 => self
                        .has_social_link(
                            actor,
                            definition.id(),
                            behavior.social_link_range_m(),
                            &session_monsters,
                            line_of_sight,
                        ),
                    MonsterAggroPolicy::Social => false,
                };
                should_join.then_some(actor)
            })
            .collect::<Vec<_>>();
        candidates.sort_unstable();
        for actor in candidates {
            self.join_field_enemy(content, actor, &session_allies);
        }
    }

    fn has_social_link(
        &self,
        actor: EntityId,
        candidate_definition_id: &str,
        link_range_m: u16,
        session_monsters: &[(EntityId, String)],
        line_of_sight: &LineOfSightResults,
    ) -> bool {
        let Some(candidate) = self.world.entity(actor) else {
            return false;
        };
        session_monsters.iter().any(|(engaged, definition_id)| {
            definition_id == candidate_definition_id
                && self.world.entity(*engaged).is_some_and(|source| {
                    source.is_alive()
                        && candidate.position().distance_to(source.position())
                            <= f64::from(link_range_m)
                        && line_of_sight.get(actor, *engaged) == Some(LineOfSight::Clear)
                })
        })
    }

    fn living_party_actor_ids(&self) -> Option<Vec<EntityId>> {
        let mut actors = Vec::new();
        for actor in &self.party_roster {
            if !self
                .world
                .entity(*actor)
                .is_some_and(|entity| entity.is_alive())
            {
                continue;
            }
            actors.push(*actor);
            if let Some(player) = self
                .npc_actors
                .get(actor)
                .and_then(|runtime| runtime.assignment.follow_target())
                && self
                    .world
                    .entity(player)
                    .is_some_and(|entity| entity.is_alive())
            {
                actors.push(player);
            }
        }
        actors.sort_unstable();
        actors.dedup();
        (!actors.is_empty()).then_some(actors)
    }

    fn detecting_field_monsters(
        &self,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        allies: &[EntityId],
    ) -> Vec<EntityId> {
        self.field_spawns
            .values()
            .flat_map(|runtime| runtime.active.iter())
            .filter_map(|(&actor, active)| {
                let behavior = content.monster(&active.monster_id)?.behavior()?;
                if behavior.aggro_policy() != MonsterAggroPolicy::Proactive
                    || !self
                        .world
                        .entity(actor)
                        .is_some_and(|entity| entity.is_alive())
                {
                    return None;
                }
                let monster = self.world.entity(actor)?;
                allies
                    .iter()
                    .any(|ally| {
                        self.world.entity(*ally).is_some_and(|target| {
                            target.is_alive()
                                && monster.position().distance_to(target.position())
                                    <= f64::from(behavior.sight_range_m())
                                && line_of_sight.get(actor, *ally) == Some(LineOfSight::Clear)
                        })
                    })
                    .then_some(actor)
            })
            .collect()
    }

    pub(super) fn start_field_encounter(&mut self, content: &ContentPack, enemy: EntityId) -> bool {
        let Some(enemy_assignment) = self
            .field_actors
            .get(&enemy)
            .and_then(|registration| registration.assignment.as_ref())
            .filter(|assignment| assignment.role() == crate::NpcRole::Enemy)
            .cloned()
        else {
            return false;
        };
        let mut allies = BTreeMap::new();
        let mut assignments = Vec::new();
        for actor in &self.party_roster {
            let Some(runtime) = self.npc_actors.get(actor) else {
                continue;
            };
            if runtime.assignment.role() == crate::NpcRole::Enemy
                || self.world.entity(*actor).is_none()
            {
                continue;
            }
            assignments.push(runtime.assignment.clone());
            allies.insert(*actor, ());
            if let Some(player) = runtime.assignment.follow_target()
                && self.world.entity(player).is_some()
            {
                allies.insert(player, ());
            }
        }
        if allies.is_empty() {
            return false;
        }
        assignments.push(enemy_assignment);
        let allies = allies.keys().copied().collect::<Vec<_>>();
        self.start_autonomous_combat_session(content, &allies, &[enemy], &assignments)
            .is_ok()
    }

    fn join_field_enemy(&mut self, content: &ContentPack, actor: EntityId, allies: &[EntityId]) {
        let definition_id = self
            .field_actors
            .get(&actor)
            .map(|registration| registration.identity.definition_id().to_owned());
        let reward = self.reward_snapshot_for_actor(content, actor);
        let Ok(true) = self.combat_session.join_enemy_with_reward(
            &self.world,
            actor,
            definition_id.as_deref(),
            reward,
        ) else {
            return;
        };
        self.active_npc_session_actors.insert(actor);
        let actor_position = self.world.entity(actor).map(|entity| entity.position());
        let target = actor_position.and_then(|position| {
            allies
                .iter()
                .filter_map(|ally| {
                    let entity = self.world.entity(*ally)?;
                    entity
                        .is_alive()
                        .then_some((position.distance_to(entity.position()), *ally))
                })
                .min_by(|(left_distance, left_id), (right_distance, right_id)| {
                    left_distance
                        .total_cmp(right_distance)
                        .then_with(|| left_id.cmp(right_id))
                })
                .map(|(_, ally)| ally)
        });
        if let Some(target) = target {
            self.threats
                .establish_engagement(&self.world, actor, target);
            self.refresh_threat_targets();
        }
        if let Some(runtime) = self.npc_actors.get_mut(&actor) {
            runtime.focus_target = None;
            runtime.next_decision_tick = self.tick;
            runtime.action = crate::ai::empty_action(
                &runtime.assignment,
                NpcAiState::Idle,
                "交戦中の同種/可視対象を確認",
            );
        }
    }

    pub(super) fn request_field_leash_retreat(&mut self, content: &ContentPack) {
        let Some((_, enemies)) = self.combat_session.rosters() else {
            return;
        };
        let leash_broken = enemies.iter().any(|actor| {
            let Some(registration) = self.field_actors.get(actor) else {
                return false;
            };
            if registration.identity.kind() != FieldActorKind::Monster {
                return false;
            }
            let Some(behavior) = content
                .monster(registration.identity.definition_id())
                .and_then(crate::MonsterDefinition::behavior)
            else {
                return false;
            };
            let Some(active) = self
                .field_spawns
                .values()
                .find_map(|runtime| runtime.active.get(actor))
            else {
                return false;
            };
            self.world.entity(*actor).is_some_and(|entity| {
                entity.is_alive()
                    && entity.position().distance_to(active.home_position)
                        > f64::from(behavior.leash_range_m())
            })
        });
        if leash_broken && self.combat_session.request_retreat() {
            self.field_aggro_grace_until_tick = self.tick.saturating_add(80);
            self.field_aggro_requires_clear = true;
            for runtime in self.field_spawns.values_mut() {
                for (actor, active) in &mut runtime.active {
                    if self.active_npc_session_actors.contains(actor) {
                        active.returning_home = true;
                    }
                }
            }
        }
    }

    pub(super) fn update_field_monster_idle_actions(
        &mut self,
        content: &ContentPack,
        spatial: &NpcSpatialSnapshot,
    ) {
        if self.combat_session.rosters().is_some() {
            return;
        }
        for runtime in self.field_spawns.values_mut() {
            for (&actor, active) in &mut runtime.active {
                let Some(entity) = self.world.entity(actor).filter(|entity| entity.is_alive())
                else {
                    continue;
                };
                let Some(monster) = content.monster(&active.monster_id) else {
                    continue;
                };
                let Some(behavior) = monster.behavior() else {
                    continue;
                };
                let Some(npc) = self.npc_actors.get_mut(&actor) else {
                    continue;
                };
                let distance_home = entity.position().distance_to(active.home_position);
                if active.returning_home || distance_home > f64::from(behavior.leash_range_m()) {
                    if distance_home <= 0.6 {
                        active.returning_home = false;
                        active.next_patrol_tick = self.tick.saturating_add(1);
                        npc.action = crate::ai::empty_action(
                            &npc.assignment,
                            NpcAiState::Idle,
                            "homeへ帰還",
                        );
                        continue;
                    }
                    if spatial.contains(actor, actor)
                        && let Some(candidate) = spatial
                            .candidates(actor, actor)
                            .iter()
                            .find(|candidate| candidate.reachable())
                    {
                        npc.action = crate::ai::action_with_destination(
                            &npc.assignment,
                            NpcAiState::Reposition,
                            None,
                            NpcMovementKind::Reposition,
                            None,
                            candidate.position(),
                            0,
                            0,
                            0,
                            "leash/home anchorへ帰還",
                        );
                    }
                    continue;
                }
                if behavior.patrol_radius_m() == 0 || self.tick < active.next_patrol_tick {
                    continue;
                }
                if spatial.contains(actor, actor)
                    && let Some(candidate) = spatial
                        .candidates(actor, actor)
                        .iter()
                        .filter(|candidate| candidate.reachable())
                        .nth(usize::from(active.patrol_index % 8))
                {
                    npc.action = crate::ai::action_with_destination(
                        &npc.assignment,
                        NpcAiState::Reposition,
                        None,
                        NpcMovementKind::Reposition,
                        None,
                        candidate.position(),
                        0,
                        0,
                        0,
                        "home anchor周辺を小さく巡回",
                    );
                    active.patrol_index = active.patrol_index.wrapping_add(1) % 8;
                    active.next_patrol_tick = self
                        .tick
                        .saturating_add(u64::from(behavior.patrol_interval_ticks()));
                } else {
                    active.next_patrol_tick = self
                        .tick
                        .saturating_add(u64::from(behavior.patrol_interval_ticks()));
                    npc.action = crate::ai::empty_action(
                        &npc.assignment,
                        NpcAiState::Idle,
                        "安全な巡回候補を待機",
                    );
                }
            }
        }
    }
}

pub(super) fn record_field_actor_despawn(
    field_spawns: &mut BTreeMap<String, FieldSpawnRuntime>,
    events: &mut Vec<FieldLifecycleEvent>,
    actor: EntityId,
    tick: u64,
) {
    let mut despawned = None;
    for (region_id, runtime) in field_spawns {
        if let Some(active) = runtime.active.remove(&actor) {
            runtime.pending_respawns.push(PendingFieldRespawn {
                due_tick: tick.saturating_add(u64::from(runtime.respawn_ticks)),
            });
            despawned = Some((region_id.clone(), active.monster_id));
            break;
        }
    }
    if let Some((region_id, monster_id)) = despawned {
        events.push(FieldLifecycleEvent::Despawned {
            region_id,
            actor,
            monster_id,
        });
    }
}
