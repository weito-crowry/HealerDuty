use std::{collections::BTreeSet, fmt::Write as _, path::Path, time::Instant};

use healer_duty_core::{
    BehaviorContext, BehaviorDecision, BuiltinRoutineProvider, CombatEvent, CombatRequest,
    ContentPack, EntityId, Faction, FieldActorIdentity, FieldActorKind, FieldLifecycleEvent,
    GrowthContext, GrowthDecision, Health, LineOfSight, LineOfSightResults, Mana, NpcAssignment,
    NpcRole, NpcSpatialCandidate, NpcSpatialSnapshot, PartyContext, PartyDecision,
    PartyHuntingMode, PlayerBehaviorContext, RoutineProvider, RoutineProviderError, Simulation,
    SimulationEvent, WorldPosition,
};
use healer_duty_routines::{RoutineKind, RoutineManager};

const RUNS: usize = 3;
const MAX_FIELD_TICKS: usize = 480;
const MAX_BOSS_TICKS: usize = 4_000;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct BehaviorSignature {
    skills_requested: Vec<String>,
    skills_started: Vec<String>,
    normal_attack_resolutions: usize,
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
            && self.normal_attack_resolutions == other.normal_attack_resolutions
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

    fn has_combat_action(&self) -> bool {
        !self.skills_requested.is_empty() || self.normal_attack_resolutions > 0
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
        if !lua.has_combat_action() {
            return Err(format!(
                "{definition_id} Lua routine produced neither a skill request nor a normal attack (reason={})",
                lua.actor_reason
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
        || !lua_boss.has_combat_action()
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

pub fn run_party_scenario(root: &str) -> Result<String, String> {
    let root = Path::new(root);
    let mut source: serde_json::Value =
        serde_json::from_str(include_str!("../../game-core/content/demo.json"))
            .map_err(|error| error.to_string())?;
    let region = &mut source["spawn_regions"][0];
    region["maximum_count"] = serde_json::json!(1);
    region["initial_monsters"] = serde_json::json!(["slime"]);
    region["monster_cycle"] = serde_json::json!(["slime"]);
    region["respawn_ticks"] = serde_json::json!(2000);
    region["spawn_points"] = serde_json::json!([{"x": -16.0, "y": 0.0, "z": -24.0}]);
    let content = ContentPack::load_json("8nf-party-routine-cli.json", &source.to_string())
        .map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-24.0, 0.0, -24.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-24.0, 0.0, -24.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let melee = simulation
        .spawn_entity_with_state(
            Health::new(110, 110),
            Mana::new(0, 0),
            Faction::Ally,
            WorldPosition::try_new(-24.5, 0.0, -24.5).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let mage = simulation
        .spawn_entity_with_state(
            Health::new(120, 120),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-23.5, 0.0, -24.5).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(tank)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(tank)),
    ];
    simulation
        .configure_npc_roster(&content, &assignments)
        .map_err(|error| error.to_string())?;
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "healer", "プレイヤー"),
            None,
        )
        .map_err(|error| error.to_string())?;
    simulation
        .configure_field_spawns(&content, "forest")
        .map_err(|error| error.to_string())?;
    simulation
        .set_field_spawn_candidates("forest", &[0])
        .map_err(|error| error.to_string())?;
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .map_err(|error| error.to_string())?;
    let target = simulation
        .take_field_lifecycle_events()
        .into_iter()
        .find_map(|event| match event {
            FieldLifecycleEvent::Spawned { actor, .. } => Some(actor),
            FieldLifecycleEvent::Despawned { .. } => None,
        })
        .ok_or_else(|| "normal field routine fixture did not spawn its slime".to_owned())?;
    simulation
        .set_party_hunting_mode(PartyHuntingMode::Camp)
        .map_err(|error| error.to_string())?;
    simulation
        .set_autonomous_hunting_enabled(true)
        .map_err(|error| error.to_string())?;
    let owner = simulation
        .party_hunting_owner()
        .ok_or_else(|| "party routine owner is unavailable".to_owned())?;
    let mut manager = RoutineManager::new(root);
    let validation = manager.activate().map_err(|error| error.to_string())?;
    manager
        .assign_party(owner, "party.camp_hunting")
        .map_err(|error| error.to_string())?;
    let benchmark_initial = simulation.clone();
    let mut failures = 0;
    for _ in 0..8 {
        let mut line_of_sight = LineOfSightResults::new();
        for first in simulation.world().entities() {
            for second in simulation.world().entities() {
                if first.id() != second.id() {
                    line_of_sight.clear(first.id(), second.id());
                }
            }
        }
        let queries = simulation.npc_spatial_queries_with_los(&content, &line_of_sight);
        let mut spatial = NpcSpatialSnapshot::new();
        for query in queries {
            let Some(actor_position) = simulation
                .world()
                .entity(query.actor())
                .map(|entity| entity.position())
            else {
                continue;
            };
            spatial.set_candidates(
                query.actor(),
                query.target(),
                query
                    .candidates()
                    .iter()
                    .copied()
                    .map(|position| {
                        NpcSpatialCandidate::new(
                            position,
                            true,
                            actor_position.distance_to(position),
                            LineOfSight::Clear,
                        )
                    })
                    .collect(),
            );
        }
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &line_of_sight,
                &spatial,
                &mut manager,
            )
            .map_err(|error| error.to_string())?;
        failures += result.failures().len();
        if simulation.combat_session_summary().is_some() {
            break;
        }
    }
    if manager.metrics().party_calls == 0
        || failures != 0
        || simulation.autonomous_hunting_target() != Some(target)
    {
        return Err(format!(
            "Camp Lua party route failed: calls={} failures={} target={:?}",
            manager.metrics().party_calls,
            failures,
            simulation.autonomous_hunting_target()
        ));
    }
    simulation
        .set_party_hunting_mode(PartyHuntingMode::MoveWithPlayer)
        .map_err(|error| error.to_string())?;
    manager.unassign(owner, RoutineKind::Party);
    manager
        .assign_party(owner, "party.mobile_hunting")
        .map_err(|error| error.to_string())?;
    if manager.assigned_routine(owner, RoutineKind::Party) != Some("party.mobile_hunting") {
        return Err("MoveWithPlayer mode did not resolve its dedicated party route".to_owned());
    }
    let performance = party_performance_comparison(root, &content, &benchmark_initial, target)?;
    let mut output = format!(
        "Phase 8N-F party routine scenario: revision={} mode_routes=camp,mobile party_calls={} provider_failures={} selected_target={} status=PASS\n",
        validation.source_revision,
        manager.metrics().party_calls,
        failures,
        target.as_u64()
    );
    output.push_str(&performance);
    Ok(output)
}

const PARTY_PERFORMANCE_TICKS: usize = 120;

#[derive(Default)]
struct CountingBuiltinPartyProvider {
    builtin: BuiltinRoutineProvider,
    party_calls: u64,
    party_candidate_rows: u64,
    party_candidates: u64,
}

impl RoutineProvider for CountingBuiltinPartyProvider {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.builtin.decide_behavior(context)
    }

    fn decide_player_behavior(
        &mut self,
        context: &PlayerBehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.builtin.decide_player_behavior(context)
    }

    fn decide_growth(
        &mut self,
        context: &GrowthContext,
    ) -> Result<GrowthDecision, RoutineProviderError> {
        self.builtin.decide_growth(context)
    }

    fn decide_party(
        &mut self,
        context: &PartyContext,
    ) -> Result<PartyDecision, RoutineProviderError> {
        self.party_calls = self.party_calls.saturating_add(1);
        self.party_candidate_rows = self.party_candidate_rows.saturating_add(1);
        self.party_candidates = self
            .party_candidates
            .saturating_add(context.candidates().len() as u64);
        self.builtin.decide_party(context)
    }
}

/// Keeps the performance comparison focused on the party policy. The full manager
/// auto-routes NPC and monster behavior during behavior decisions, which would make
/// those unrelated Lua routines differ from the builtin baseline.
struct PartyOnlyLuaProvider {
    builtin: BuiltinRoutineProvider,
    party: RoutineManager,
}

impl RoutineProvider for PartyOnlyLuaProvider {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.builtin.decide_behavior(context)
    }

    fn decide_player_behavior(
        &mut self,
        context: &PlayerBehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.builtin.decide_player_behavior(context)
    }

    fn decide_growth(
        &mut self,
        context: &GrowthContext,
    ) -> Result<GrowthDecision, RoutineProviderError> {
        self.builtin.decide_growth(context)
    }

    fn decide_party(
        &mut self,
        context: &PartyContext,
    ) -> Result<PartyDecision, RoutineProviderError> {
        self.party.decide_party(context)
    }
}

fn party_adapter_inputs(
    simulation: &Simulation,
    content: &ContentPack,
) -> (LineOfSightResults, NpcSpatialSnapshot, usize, usize) {
    let line_of_sight = clear_all_los(simulation);
    let queries = simulation.npc_spatial_queries_with_los(content, &line_of_sight);
    let query_rows = queries.len();
    let candidate_positions = queries
        .iter()
        .map(|query| query.candidates().len())
        .sum::<usize>();
    let mut spatial = NpcSpatialSnapshot::new();
    for query in queries {
        let Some(actor_position) = simulation
            .world()
            .entity(query.actor())
            .map(|entity| entity.position())
        else {
            continue;
        };
        spatial.set_candidates(
            query.actor(),
            query.target(),
            query
                .candidates()
                .iter()
                .copied()
                .map(|position| {
                    NpcSpatialCandidate::new(
                        position,
                        true,
                        actor_position.distance_to(position),
                        LineOfSight::Clear,
                    )
                })
                .collect(),
        );
    }
    (line_of_sight, spatial, query_rows, candidate_positions)
}

fn party_performance_comparison(
    root: &Path,
    content: &ContentPack,
    initial: &Simulation,
    expected_target: EntityId,
) -> Result<String, String> {
    let mut output = String::new();
    writeln!(
        output,
        "party_perf=3 runs x {PARTY_PERFORMANCE_TICKS} ticks/provider; same initial core snapshot per pair; core_tick excludes adapter preparation; cli_los_nav_adapter includes clear LOS and candidate generation; headless only, not Godot physics/render FPS"
    )
    .unwrap();
    for run in 1..=RUNS {
        let mut builtin_simulation = initial.clone();
        let mut lua_simulation = initial.clone();
        let owner = initial
            .party_hunting_owner()
            .ok_or_else(|| "party performance fixture has no living owner".to_owned())?;
        let mut builtin = CountingBuiltinPartyProvider::default();
        let mut party_manager = RoutineManager::new(root);
        party_manager
            .activate()
            .map_err(|error| error.to_string())?;
        party_manager
            .assign_party(owner, "party.camp_hunting")
            .map_err(|error| error.to_string())?;
        let mut lua_party = PartyOnlyLuaProvider {
            builtin: BuiltinRoutineProvider,
            party: party_manager,
        };
        let mut builtin_ticks = Vec::with_capacity(PARTY_PERFORMANCE_TICKS);
        let mut lua_ticks = Vec::with_capacity(PARTY_PERFORMANCE_TICKS);
        let mut builtin_adapter = Vec::with_capacity(PARTY_PERFORMANCE_TICKS);
        let mut lua_adapter = Vec::with_capacity(PARTY_PERFORMANCE_TICKS);
        let mut query_rows = 0_usize;
        let mut candidate_positions = 0_usize;

        for tick_index in 0..PARTY_PERFORMANCE_TICKS {
            let started = Instant::now();
            let (builtin_los, builtin_spatial, builtin_rows, builtin_positions) =
                party_adapter_inputs(&builtin_simulation, content);
            builtin_adapter.push(started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64);
            let started = Instant::now();
            let (lua_los, lua_spatial, lua_rows, lua_positions) =
                party_adapter_inputs(&lua_simulation, content);
            lua_adapter.push(started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64);
            if builtin_los != lua_los
                || builtin_spatial != lua_spatial
                || builtin_rows != lua_rows
                || builtin_positions != lua_positions
            {
                return Err(format!(
                    "party performance run {run} adapters diverged before a tick"
                ));
            }
            query_rows = query_rows.saturating_add(builtin_rows);
            candidate_positions = candidate_positions.saturating_add(builtin_positions);

            let started = Instant::now();
            let builtin_result = builtin_simulation
                .advance_autonomous_combat_tick_with_provider(
                    content,
                    &[],
                    &builtin_los,
                    &builtin_spatial,
                    &mut builtin,
                )
                .map_err(|error| error.to_string())?;
            builtin_ticks.push(started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64);
            let started = Instant::now();
            let lua_result = lua_simulation
                .advance_autonomous_combat_tick_with_provider(
                    content,
                    &[],
                    &lua_los,
                    &lua_spatial,
                    &mut lua_party,
                )
                .map_err(|error| error.to_string())?;
            lua_ticks.push(started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64);
            let tick_result_match = builtin_result.tick_result() == lua_result.tick_result();
            let snapshot_match = builtin_simulation.snapshot() == lua_simulation.snapshot();
            let action_match = builtin_simulation.npc_actions() == lua_simulation.npc_actions();
            let state_match = builtin_simulation.autonomous_hunting_state()
                == lua_simulation.autonomous_hunting_state();
            let target_match = builtin_simulation.autonomous_hunting_target()
                == lua_simulation.autonomous_hunting_target();
            if !builtin_result.failures().is_empty()
                || !lua_result.failures().is_empty()
                || !tick_result_match
                || !snapshot_match
                || !action_match
                || !state_match
                || !target_match
            {
                return Err(format!(
                    "party performance run {run} tick {tick_index} diverged: failures={}/{} tick_result={tick_result_match} snapshot={snapshot_match} actions={action_match} hunting_state={state_match} hunting_target={target_match}",
                    builtin_result.failures().len(),
                    lua_result.failures().len()
                ));
            }
        }
        let builtin_percentiles = percentiles(&builtin_ticks);
        let lua_percentiles = percentiles(&lua_ticks);
        let builtin_adapter_percentiles = percentiles(&builtin_adapter);
        let lua_adapter_percentiles = percentiles(&lua_adapter);
        let builtin_over_50ms = builtin_ticks.iter().filter(|tick| **tick > 50_000).count();
        let lua_over_50ms = lua_ticks.iter().filter(|tick| **tick > 50_000).count();
        if builtin_simulation.combat_session_summary().is_none()
            || lua_simulation.combat_session_summary().is_none()
            || builtin_simulation.autonomous_hunting_target() != Some(expected_target)
            || lua_simulation.autonomous_hunting_target() != Some(expected_target)
            || lua_party.party.metrics().party_calls == 0
        {
            return Err(format!(
                "party performance run {run} did not exercise both providers"
            ));
        }
        writeln!(
            output,
            "party_perf_run={run} ticks={} builtin_core_p50/p95/p99/max_ms={:.3}/{:.3}/{:.3}/{:.3} over_50ms={} party_calls={} party_candidate_rows={} party_candidates={} lua_core_p50/p95/p99/max_ms={:.3}/{:.3}/{:.3}/{:.3} over_50ms={} party_calls={} party_candidate_rows={} party_candidates={} cli_los_nav_adapter_builtin_p50/p95/p99/max_ms={:.3}/{:.3}/{:.3}/{:.3} lua={:.3}/{:.3}/{:.3}/{:.3} query_rows={} nav_candidate_positions={}",
            builtin_ticks.len(),
            builtin_percentiles.0,
            builtin_percentiles.1,
            builtin_percentiles.2,
            builtin_percentiles.3,
            builtin_over_50ms,
            builtin.party_calls,
            builtin.party_candidate_rows,
            builtin.party_candidates,
            lua_percentiles.0,
            lua_percentiles.1,
            lua_percentiles.2,
            lua_percentiles.3,
            lua_over_50ms,
            lua_party.party.metrics().party_calls,
            lua_party.party.metrics().party_candidate_rows,
            lua_party.party.metrics().party_candidates,
            builtin_adapter_percentiles.0,
            builtin_adapter_percentiles.1,
            builtin_adapter_percentiles.2,
            builtin_adapter_percentiles.3,
            lua_adapter_percentiles.0,
            lua_adapter_percentiles.1,
            lua_adapter_percentiles.2,
            lua_adapter_percentiles.3,
            query_rows,
            candidate_positions,
        )
        .unwrap();
    }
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
    let mut normal_attack_resolutions = 0_usize;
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
            .map(|(player, target)| {
                vec![CombatRequest::use_skill_at_rank(
                    player, target, "al_heal", 1,
                )]
            })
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
                CombatEvent::NormalAttackResolved { actor, .. } if *actor == tracked_actor => {
                    normal_attack_resolutions = normal_attack_resolutions.saturating_add(1);
                }
                CombatEvent::KnockedOut { .. }
                | CombatEvent::NormalAttackResolved { .. }
                | CombatEvent::Revived { .. }
                | CombatEvent::CastStarted { .. }
                | CombatEvent::CastCompleted { .. }
                | CombatEvent::CastCancelled { .. }
                | CombatEvent::BossPhaseChanged { .. }
                | CombatEvent::GroundUnitPlaced { .. }
                | CombatEvent::WarpMemoRegistered { .. }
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
        normal_attack_resolutions,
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
                && status.cooldown_remaining_ticks("al_heal") == 0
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
        "fixture={fixture} definition={definition_id} lua_calls={} routed_instances_peak={} builtin_skills={:?} lua_skills={:?} lua_skill_events={:?} lua_normal_attacks={} target_hp_after_builtin/lua={}/{} actor_hp_after_builtin/lua={}/{} boss_phase_builtin/lua={:?}/{:?} boss_summons_builtin/lua={}/{} fixture_support_requests/healing/rejections={}/{}/{} core_rejections_builtin/lua={}/{} lua_reason={} builtin_candidates_per_run_rows/positions={}/{} lua_candidates_per_run_rows/positions={}/{} core_tick_p50/p95/p99/max_ms={:.3}/{:.3}/{:.3}/{:.3} lua={:.3}/{:.3}/{:.3}/{:.3}",
        lua.calls,
        lua.peak_routed_instances,
        builtin.skills_requested,
        lua.skills_requested,
        lua.skills_started,
        lua.normal_attack_resolutions,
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

#[cfg(test)]
mod tests {
    use super::BehaviorSignature;

    #[test]
    fn normal_attacks_count_as_monster_routine_combat_output() {
        let mut signature = BehaviorSignature::default();
        assert!(!signature.has_combat_action());

        signature.normal_attack_resolutions = 1;
        assert!(signature.has_combat_action());
    }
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
