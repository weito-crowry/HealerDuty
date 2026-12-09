use std::{collections::BTreeSet, fmt::Write as _, path::Path, time::Instant};

use healer_duty_core::{
    CombatEvent, CombatRequest, ContentPack, EntityId, Faction, FieldActorIdentity, FieldActorKind,
    FieldLifecycleEvent, Health, LineOfSightResults, Mana, NpcAssignment, NpcRole,
    NpcSpatialSnapshot, Simulation, SimulationEvent, WorldPosition,
};
use healer_duty_routines::RoutineManager;

const RUNS: usize = 3;
const MAX_FIELD_TICKS: usize = 480;
const MAX_BOSS_TICKS: usize = 4_000;

#[derive(Clone, Debug, Eq, PartialEq)]
struct BehaviorSignature {
    skills_requested: Vec<String>,
    skills_started: Vec<String>,
    rejected_requests: usize,
    target_hp_after: u32,
    tracked_actor_hp_after: u32,
    boss_phase: Option<usize>,
    boss_summons: usize,
    calls: u64,
    peak_routed_instances: usize,
    candidate_rows: usize,
    candidate_positions: usize,
    provider_failures: usize,
    support_requests: usize,
    support_healing: u64,
    support_rejections: usize,
    tick_samples: Vec<u64>,
    actor_reason: String,
}

struct TrialConfiguration<'a> {
    boss_encounter: Option<&'a str>,
    max_ticks: usize,
    manual_support: Option<(EntityId, Vec<EntityId>)>,
}

impl BehaviorSignature {
    fn same_behavior(&self, other: &Self) -> bool {
        self.skills_requested == other.skills_requested
            && self.skills_started == other.skills_started
            && self.rejected_requests == other.rejected_requests
            && self.target_hp_after == other.target_hp_after
            && self.tracked_actor_hp_after == other.tracked_actor_hp_after
            && self.boss_phase == other.boss_phase
            && self.boss_summons == other.boss_summons
            && self.calls == other.calls
            && self.peak_routed_instances == other.peak_routed_instances
            && self.candidate_rows == other.candidate_rows
            && self.candidate_positions == other.candidate_positions
            && self.provider_failures == other.provider_failures
            && self.support_requests == other.support_requests
            && self.support_healing == other.support_healing
            && self.support_rejections == other.support_rejections
            && self.actor_reason == other.actor_reason
    }
}

pub fn run_scenario(root: &str) -> Result<String, String> {
    let root = Path::new(root);
    let validation_manager = RoutineManager::new(root);
    let validation = validation_manager
        .validate()
        .map_err(|error| format!("routine validation failed: {error}"))?;
    let mut output = format!(
        "Phase 8N-C monster routine scenario: root={} revision={} definitions=slime,forest_wolf,poison_spider,forest_caster,forest_guardian\n",
        root.display(),
        validation.source_revision
    );

    for definition_id in ["slime", "forest_wolf", "poison_spider", "forest_caster"] {
        let builtin_runs = repeated_field_runs(root, definition_id, false)?;
        let lua_runs = repeated_field_runs(root, definition_id, true)?;
        let builtin = aggregate_runs(&builtin_runs);
        let lua = aggregate_runs(&lua_runs);
        let equivalent = builtin_runs
            .iter()
            .all(|run| run.same_behavior(&builtin_runs[0]))
            && lua_runs.iter().all(|run| run.same_behavior(&lua_runs[0]));
        if !equivalent {
            return Err(format!(
                "repeated {definition_id} field fixture changed its deterministic behavior signature"
            ));
        }
        if lua.calls == 0 || lua.peak_routed_instances == 0 {
            return Err(format!(
                "{definition_id} did not execute its routed Lua routine"
            ));
        }
        if lua.provider_failures != 0 || lua.rejected_requests != 0 {
            return Err(format!(
                "{definition_id} Lua decisions had provider failures={} or core rejections={}",
                lua.provider_failures, lua.rejected_requests
            ));
        }
        if lua.skills_requested.is_empty() {
            return Err(format!(
                "{definition_id} Lua routine did not request an in-range skill"
            ));
        }
        write_comparison(&mut output, "field", definition_id, &builtin, &lua);
    }

    let builtin_boss_runs = repeated_boss_runs(root, false)?;
    let lua_boss_runs = repeated_boss_runs(root, true)?;
    let builtin_boss = aggregate_runs(&builtin_boss_runs);
    let lua_boss = aggregate_runs(&lua_boss_runs);
    if !builtin_boss_runs
        .iter()
        .all(|run| run.same_behavior(&builtin_boss_runs[0]))
        || !lua_boss_runs
            .iter()
            .all(|run| run.same_behavior(&lua_boss_runs[0]))
    {
        return Err(
            "repeated guardian fixture changed its deterministic behavior signature".to_owned(),
        );
    }
    if lua_boss.calls == 0
        || lua_boss.peak_routed_instances == 0
        || lua_boss.provider_failures != 0
        || lua_boss.rejected_requests != 0
        || lua_boss.skills_requested.is_empty()
    {
        return Err("guardian Lua route did not produce a legal normal combat request".to_owned());
    }
    write_comparison(
        &mut output,
        "boss",
        "forest_guardian",
        &builtin_boss,
        &lua_boss,
    );
    writeln!(
        output,
        "measurement=3 deterministic repetitions per provider; core tick timings are headless callback timings, not renderer FPS; practice_fixture=false; training_access=false"
    )
    .unwrap();
    Ok(output)
}

fn repeated_field_runs(
    root: &Path,
    definition_id: &str,
    use_lua: bool,
) -> Result<Vec<BehaviorSignature>, String> {
    (0..RUNS)
        .map(|_| run_field_trial(root, definition_id, use_lua))
        .collect()
}

fn aggregate_runs(runs: &[BehaviorSignature]) -> BehaviorSignature {
    let mut aggregate = runs[0].clone();
    aggregate.tick_samples = runs
        .iter()
        .flat_map(|run| run.tick_samples.iter().copied())
        .collect();
    aggregate
}

fn run_field_trial(
    root: &Path,
    definition_id: &str,
    use_lua: bool,
) -> Result<BehaviorSignature, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let region = content
        .spawn_region("forest")
        .ok_or_else(|| "embedded forest spawn region is missing".to_owned())?;
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-26.0, 0.0, -24.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
            None,
        )
        .map_err(|error| error.to_string())?;
    let mut party = Vec::new();
    let mut assignments = Vec::new();
    for (role, definition_id, display_name, position) in [
        (NpcRole::Tank, "tank", "Tank", [-26.0, 0.0, -23.0]),
        (NpcRole::Melee, "melee", "近接DPS", [-25.0, 0.0, -24.0]),
        (NpcRole::Mage, "mage", "魔法DPS", [-27.0, 0.0, -24.0]),
    ] {
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(500, 500),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::try_new(position[0], position[1], position[2]).unwrap(),
            )
            .map_err(|error| error.to_string())?;
        let assignment = NpcAssignment::new(actor, role, Some(player));
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::PartyMember, definition_id, display_name),
                Some(assignment.clone()),
            )
            .map_err(|error| error.to_string())?;
        party.push(actor);
        assignments.push(assignment);
    }
    simulation
        .configure_npc_roster(&content, &assignments)
        .map_err(|error| error.to_string())?;
    simulation
        .configure_field_spawns(&content, "forest")
        .map_err(|error| error.to_string())?;
    simulation
        .set_field_spawn_candidates(
            "forest",
            &(0..region.spawn_points().len()).collect::<Vec<_>>(),
        )
        .map_err(|error| error.to_string())?;
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .map_err(|error| error.to_string())?;
    let initial = simulation.take_field_lifecycle_events();
    let target = initial.iter().find_map(|event| match event {
        FieldLifecycleEvent::Spawned {
            actor, monster_id, ..
        } if monster_id == definition_id => Some(*actor),
        FieldLifecycleEvent::Spawned { .. } | FieldLifecycleEvent::Despawned { .. } => None,
    });
    let target = target.ok_or_else(|| format!("normal forest did not spawn {definition_id}"))?;
    let target_position = simulation
        .world()
        .entity(target)
        .ok_or_else(|| "spawned field actor disappeared".to_owned())?
        .position();
    let target_distance = if definition_id == "forest_caster" {
        8.0
    } else {
        1.0
    };
    let party_center = WorldPosition::try_new(
        target_position.x(),
        target_position.y(),
        target_position.z() + target_distance,
    )
    .unwrap();
    let positions = [
        (
            player,
            WorldPosition::try_new(party_center.x() - 1.0, party_center.y(), party_center.z())
                .unwrap(),
        ),
        (party[0], party_center),
        (
            party[1],
            WorldPosition::try_new(party_center.x(), party_center.y(), party_center.z() + 1.0)
                .unwrap(),
        ),
        (
            party[2],
            WorldPosition::try_new(party_center.x() + 1.0, party_center.y(), party_center.z())
                .unwrap(),
        ),
    ];
    simulation
        .commit_space_positions(&positions)
        .map_err(|error| error.to_string())?;
    let enemy_assignment = simulation
        .field_actor_registration(target)
        .and_then(|registration| registration.assignment())
        .cloned()
        .ok_or_else(|| format!("spawned {definition_id} has no enemy assignment"))?;
    let mut session_assignments = assignments;
    session_assignments.push(enemy_assignment);
    let mut allies = vec![player];
    allies.extend(party);
    simulation
        .start_autonomous_combat_session(&content, &allies, &[target], &session_assignments)
        .map_err(|error| error.to_string())?;
    let los = clear_all_los(&simulation);
    let mut manager = use_lua.then(|| RoutineManager::new(root));
    if let Some(manager) = manager.as_mut() {
        manager.activate().map_err(|error| error.to_string())?;
    }
    sample_trial(
        &content,
        &mut simulation,
        target,
        &los,
        manager.as_mut(),
        TrialConfiguration {
            boss_encounter: None,
            max_ticks: MAX_FIELD_TICKS,
            manual_support: None,
        },
    )
}

fn repeated_boss_runs(root: &Path, use_lua: bool) -> Result<Vec<BehaviorSignature>, String> {
    (0..RUNS).map(|_| run_boss_trial(root, use_lua)).collect()
}

fn run_boss_trial(root: &Path, use_lua: bool) -> Result<BehaviorSignature, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player_position = WorldPosition::try_new(0.0, 0.0, -20.0).unwrap();
    let player = spawn_party_actor(
        &content,
        &mut simulation,
        player_position,
        FieldActorKind::Player,
        "player",
        "プレイヤー",
        None,
        Health::new(900, 900),
        Mana::new(1_000, 1_000),
    )?;
    let mut party = Vec::new();
    let mut assignments = Vec::new();
    for (role, definition_id, display_name, offset) in [
        (NpcRole::Tank, "tank", "Tank", [0.0, 0.0, -0.5]),
        (NpcRole::Melee, "melee", "近接DPS", [-0.8, 0.0, 0.0]),
        (NpcRole::Mage, "mage", "魔法DPS", [0.8, 0.0, 0.0]),
    ] {
        let actor_position = WorldPosition::try_new(
            player_position.x() + offset[0],
            player_position.y() + offset[1],
            player_position.z() + offset[2],
        )
        .unwrap();
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(900, 900),
                Mana::new(100, 100),
                Faction::Ally,
                actor_position,
            )
            .map_err(|error| error.to_string())?;
        let assignment = NpcAssignment::new(actor, role, Some(player));
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::PartyMember, definition_id, display_name),
                Some(assignment.clone()),
            )
            .map_err(|error| error.to_string())?;
        party.push(actor);
        assignments.push(assignment);
    }
    simulation
        .configure_npc_roster(&content, &assignments)
        .map_err(|error| error.to_string())?;
    simulation
        .configure_boss_encounter(&content, "forest_guardian")
        .map_err(|error| error.to_string())?;
    simulation
        .set_boss_spawn_candidates(&content, "forest_guardian", &[0])
        .map_err(|error| error.to_string())?;
    simulation
        .set_boss_summon_candidates(&content, "forest_guardian", &[0, 1])
        .map_err(|error| error.to_string())?;
    let boss = simulation
        .boss_actor("forest_guardian")
        .ok_or_else(|| "confirmed guardian spawn point is missing".to_owned())?;
    let boss_position = simulation
        .world()
        .entity(boss)
        .ok_or_else(|| "spawned guardian disappeared".to_owned())?
        .position();
    let tank = party[0];
    let boss_test_positions = [
        (
            player,
            WorldPosition::try_new(
                boss_position.x(),
                boss_position.y(),
                boss_position.z() + 3.0,
            )
            .unwrap(),
        ),
        (
            tank,
            WorldPosition::try_new(
                boss_position.x(),
                boss_position.y(),
                boss_position.z() + 1.0,
            )
            .unwrap(),
        ),
        (
            party[1],
            WorldPosition::try_new(
                boss_position.x() + 1.0,
                boss_position.y(),
                boss_position.z() + 1.0,
            )
            .unwrap(),
        ),
        (
            party[2],
            WorldPosition::try_new(
                boss_position.x() - 1.0,
                boss_position.y(),
                boss_position.z() + 1.0,
            )
            .unwrap(),
        ),
    ];
    simulation
        .commit_space_positions(&boss_test_positions)
        .map_err(|error| error.to_string())?;
    let mut session_assignments = assignments;
    session_assignments.push(NpcAssignment::new(boss, NpcRole::Enemy, None));
    let mut allies = vec![player];
    let healing_targets = party.clone();
    allies.extend(party);
    simulation
        .start_autonomous_combat_session(&content, &allies, &[boss], &session_assignments)
        .map_err(|error| error.to_string())?;
    let los = clear_all_los(&simulation);
    let mut manager = use_lua.then(|| RoutineManager::new(root));
    if let Some(manager) = manager.as_mut() {
        manager.activate().map_err(|error| error.to_string())?;
    }
    sample_trial(
        &content,
        &mut simulation,
        boss,
        &los,
        manager.as_mut(),
        TrialConfiguration {
            boss_encounter: Some("forest_guardian"),
            max_ticks: MAX_BOSS_TICKS,
            manual_support: Some((player, healing_targets)),
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn spawn_party_actor(
    content: &ContentPack,
    simulation: &mut Simulation,
    position: WorldPosition,
    kind: FieldActorKind,
    definition_id: &str,
    display_name: &str,
    assignment: Option<NpcAssignment>,
    health: Health,
    mana: Mana,
) -> Result<EntityId, String> {
    let actor = simulation
        .spawn_entity_with_state(health, mana, Faction::Ally, position)
        .map_err(|error| error.to_string())?;
    simulation
        .register_field_actor(
            content,
            actor,
            FieldActorIdentity::new(kind, definition_id, display_name),
            assignment,
        )
        .map_err(|error| error.to_string())?;
    Ok(actor)
}

fn clear_all_los(simulation: &Simulation) -> LineOfSightResults {
    let entities = simulation.world().entities();
    let mut los = LineOfSightResults::new();
    for source in &entities {
        for target in &entities {
            if source.id() != target.id() {
                los.clear(source.id(), target.id());
            }
        }
    }
    los
}

fn sample_trial(
    content: &ContentPack,
    simulation: &mut Simulation,
    tracked_actor: EntityId,
    los: &LineOfSightResults,
    manager: Option<&mut RoutineManager>,
    configuration: TrialConfiguration<'_>,
) -> Result<BehaviorSignature, String> {
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut manager = manager;
    let mut ticks = Vec::with_capacity(configuration.max_ticks);
    let mut requested = BTreeSet::new();
    let mut started = BTreeSet::new();
    let mut rejected_requests = 0;
    let mut provider_failures = 0;
    let mut support_requests = 0;
    let mut support_healing = 0_u64;
    let mut support_rejections = 0;
    let mut candidate_rows = 0;
    let mut candidate_positions = 0;
    let mut peak_routed_instances = 0;
    let mut actor_reason = String::new();
    let tracked_target = simulation.threat_target(tracked_actor).or_else(|| {
        simulation
            .world()
            .entities()
            .iter()
            .find(|entity| entity.faction() == Faction::Ally && entity.id() != tracked_actor)
            .map(|entity| entity.id())
    });
    let target_hp_before = tracked_target
        .and_then(|target| simulation.world().entity(target))
        .map_or(0, |entity| entity.current_hp());

    for _ in 0..configuration.max_ticks {
        let queries = simulation.npc_spatial_queries_with_los(content, los);
        candidate_rows += queries.len();
        candidate_positions += queries
            .iter()
            .map(|query| query.candidates().len())
            .sum::<usize>();
        let player_requests = configuration
            .manual_support
            .as_ref()
            .and_then(|(player, targets)| {
                choose_boss_fixture_heal(simulation, *player, targets)
                    .map(|target| (*player, target))
            })
            .map(|(player, target)| vec![CombatRequest::use_skill(player, target, "basic_heal")])
            .unwrap_or_default();
        let started_at = Instant::now();
        support_requests += player_requests.len();
        let result = if let Some(manager) = manager.as_deref_mut() {
            let result = simulation
                .advance_autonomous_combat_tick_with_training_and_spatial_and_provider(
                    content,
                    &player_requests,
                    &[],
                    &[],
                    los,
                    &spatial,
                    manager,
                )
                .map_err(|error| error.to_string())?;
            provider_failures += result.failures().len();
            peak_routed_instances =
                peak_routed_instances.max(manager.routed_monster_instance_count());
            result.into_tick_result()
        } else {
            simulation
                .advance_autonomous_combat_tick_with_training_and_spatial(
                    content,
                    &player_requests,
                    &[],
                    &[],
                    los,
                    &spatial,
                )
                .map_err(|error| error.to_string())?
        };
        ticks.push(started_at.elapsed().as_micros().min(u128::from(u64::MAX)) as u64);
        rejected_requests += result
            .combat_rejections()
            .iter()
            .filter(|rejection| rejection.actor() == tracked_actor)
            .count();
        if let Some((player, _)) = configuration.manual_support.as_ref() {
            support_rejections += result
                .combat_rejections()
                .iter()
                .filter(|rejection| rejection.actor() == *player)
                .count();
            support_healing += result
                .events()
                .iter()
                .fold(0_u64, |sum, event| match event {
                    SimulationEvent::Healed { effective, .. } => {
                        sum.saturating_add(u64::from(*effective))
                    }
                    SimulationEvent::Damaged { .. } => sum,
                });
        }
        for event in result.combat_events() {
            match event {
                CombatEvent::CastStarted {
                    actor, skill_id, ..
                }
                | CombatEvent::CastCompleted {
                    actor, skill_id, ..
                } if *actor == tracked_actor => {
                    started.insert(skill_id.clone());
                }
                CombatEvent::KnockedOut { .. }
                | CombatEvent::Revived { .. }
                | CombatEvent::CastStarted { .. }
                | CombatEvent::CastCompleted { .. }
                | CombatEvent::CastCancelled { .. }
                | CombatEvent::BossPhaseChanged { .. }
                | CombatEvent::BossSummonSkipped { .. } => {}
            }
        }
        if let Some(action) = simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == tracked_actor)
        {
            actor_reason = action.reason().to_owned();
            if let Some(CombatRequest::UseSkill {
                actor, skill_id, ..
            }) = action.request()
                && *actor == tracked_actor
            {
                requested.insert(skill_id.clone());
            }
        }
        if simulation.combat_report().is_some() {
            break;
        }
    }
    let target_hp_after = tracked_target
        .and_then(|target| simulation.world().entity(target))
        .map_or(target_hp_before, |entity| entity.current_hp());
    let tracked_actor_hp_after = simulation
        .world()
        .entity(tracked_actor)
        .map_or(0, |entity| entity.current_hp());
    let calls = manager
        .as_deref()
        .map_or(0, |manager| manager.metrics().calls);
    Ok(BehaviorSignature {
        skills_requested: requested.into_iter().collect(),
        skills_started: started.into_iter().collect(),
        rejected_requests,
        target_hp_after,
        tracked_actor_hp_after,
        boss_phase: configuration
            .boss_encounter
            .and_then(|id| simulation.boss_phase_index(id)),
        boss_summons: configuration
            .boss_encounter
            .map_or(0, |id| simulation.boss_summon_actors(id).len()),
        calls,
        peak_routed_instances,
        candidate_rows,
        candidate_positions,
        provider_failures,
        support_requests,
        support_healing,
        support_rejections,
        tick_samples: ticks,
        actor_reason,
    })
}

fn choose_boss_fixture_heal(
    simulation: &Simulation,
    player: EntityId,
    targets: &[EntityId],
) -> Option<EntityId> {
    let target = targets
        .iter()
        .filter_map(|target| {
            let entity = simulation.world().entity(*target)?;
            (entity.is_alive()
                && entity.current_hp().saturating_mul(4) <= entity.maximum_hp().saturating_mul(3))
            .then_some((*target, entity.current_hp(), entity.maximum_hp()))
        })
        .min_by_key(|(_, current, maximum)| {
            u64::from(*current) * 1_000 / u64::from((*maximum).max(1))
        })
        .map(|(target, _, _)| target)?;
    simulation
        .combat_status(player)
        .is_some_and(|status| {
            status.current_mp() >= 8
                && status.global_cooldown_remaining_ticks() == 0
                && status.recovery_remaining_ticks() == 0
                && status.cast().is_none()
                && status.cooldown_remaining_ticks("basic_heal") == 0
        })
        .then_some(target)
}

fn write_comparison(
    output: &mut String,
    fixture: &str,
    definition_id: &str,
    builtin: &BehaviorSignature,
    lua: &BehaviorSignature,
) {
    let builtin_ticks = percentiles(&builtin.tick_samples);
    let lua_ticks = percentiles(&lua.tick_samples);
    let _ = writeln!(
        output,
        "fixture={fixture} definition={definition_id} lua_calls={} routed_instances_peak={} builtin_skills={:?} lua_skills={:?} lua_skill_events={:?} target_hp_after_builtin/lua={}/{} actor_hp_after_builtin/lua={}/{} boss_phase_builtin/lua={:?}/{:?} boss_summons_builtin/lua={}/{} fixture_support_requests/healing/rejections={}/{}/{} core_rejections_builtin/lua={}/{} lua_reason={} builtin_candidates_per_run_rows/positions={}/{} lua_candidates_per_run_rows/positions={}/{} core_tick_p50/p95/p99/max_ms={:.3}/{:.3}/{:.3}/{:.3} lua={:.3}/{:.3}/{:.3}/{:.3}",
        lua.calls,
        lua.peak_routed_instances,
        builtin.skills_requested,
        lua.skills_requested,
        lua.skills_started,
        builtin.target_hp_after,
        lua.target_hp_after,
        builtin.tracked_actor_hp_after,
        lua.tracked_actor_hp_after,
        builtin.boss_phase,
        lua.boss_phase,
        builtin.boss_summons,
        lua.boss_summons,
        lua.support_requests,
        lua.support_healing,
        lua.support_rejections,
        builtin.rejected_requests,
        lua.rejected_requests,
        lua.actor_reason,
        builtin.candidate_rows,
        builtin.candidate_positions,
        lua.candidate_rows,
        lua.candidate_positions,
        builtin_ticks.0,
        builtin_ticks.1,
        builtin_ticks.2,
        builtin_ticks.3,
        lua_ticks.0,
        lua_ticks.1,
        lua_ticks.2,
        lua_ticks.3,
    );
}

fn percentiles(samples: &[u64]) -> (f64, f64, f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    let at = |percentile: f64| {
        let index = ((sorted.len() as f64 * percentile).ceil() as usize)
            .saturating_sub(1)
            .min(sorted.len() - 1);
        sorted[index] as f64 / 1000.0
    };
    (
        at(0.50),
        at(0.95),
        at(0.99),
        sorted.last().copied().unwrap_or_default() as f64 / 1000.0,
    )
}
