use std::collections::BTreeMap;

use crate::{
    ContentPack, EntityId, EntityIdOverflow, Faction, FieldActorIdentity, FieldActorKind,
    FieldActorRegistrationError, Health, Mana, NpcAssignment, NpcRole, SpawnPoint, WorldPosition,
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct FieldSpawnRuntime {
    maximum_count: usize,
    corpse_ticks: u32,
    respawn_ticks: u32,
    spawn_points: Vec<SpawnPoint>,
    available_points: Vec<usize>,
    initial_monsters: Vec<String>,
    monster_cycle: Vec<String>,
    next_monster: usize,
    active: BTreeMap<EntityId, ActiveFieldMonster>,
    pending_respawns: Vec<PendingFieldRespawn>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ActiveFieldMonster {
    monster_id: String,
    knocked_out_at: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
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
            self.despawn_entity(actor);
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
