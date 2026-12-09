use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

use healer_duty_core::{
    BehaviorContext, BehaviorDecision, BuiltinRoutineProvider, ContentPack, EntityId, Faction,
    FieldActorIdentity, FieldActorKind, Health, LineOfSight, LineOfSightResults, Mana,
    NpcAssignment, NpcRole, NpcSpatialCandidate, NpcSpatialSnapshot, RoutineProvider,
    RoutineProviderError, Simulation, WorldPosition,
};
use healer_duty_routines::RoutineManager;

static NEXT: AtomicU64 = AtomicU64::new(0);
const TICKS: usize = 120;
const RUNS: usize = 3;

struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "HealerDuty-routine-perf-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("manifest.toml"),
            "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"perf.behavior\"\nkind=\"behavior\"\npath=\"behavior.lua\"\n",
        )
        .unwrap();
        fs::write(
            path.join("behavior.lua"),
            r#"return { decide = function(ctx)
              local observed = #ctx.entities + #ctx.skills + #ctx.telegraphs + #ctx.movement_candidates
              for _ = 1, 128 do observed = observed + 1 end
              return { decision = { reason = tostring(observed) } }
            end }"#,
        )
        .unwrap();
        Self(path)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Fixture {
    content: ContentPack,
    simulation: Simulation,
    tank: EntityId,
    line_of_sight: LineOfSightResults,
    spatial: NpcSpatialSnapshot,
    candidate_count: usize,
}

fn field_fixture() -> Fixture {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, 4.0).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(0.5, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[enemy],
            &[NpcAssignment::new(tank, NpcRole::Tank, Some(player))],
        )
        .unwrap();
    fixture_with_adapter(content, simulation, tank)
}

fn boss_fixture() -> Fixture {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    simulation
        .configure_boss_encounter(&content, "forest_guardian")
        .unwrap();
    simulation
        .set_boss_spawn_candidates(&content, "forest_guardian", &[0])
        .unwrap();
    let boss = simulation.boss_actor("forest_guardian").unwrap();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, -22.0).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, -23.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    let tank_assignment = NpcAssignment::new(tank, NpcRole::Tank, Some(player));
    simulation
        .register_field_actor(
            &content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
            Some(tank_assignment.clone()),
        )
        .unwrap();
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[boss],
            &[
                tank_assignment,
                NpcAssignment::new(boss, NpcRole::Enemy, None),
            ],
        )
        .unwrap();
    fixture_with_adapter(content, simulation, tank)
}

fn fixture_with_adapter(content: ContentPack, simulation: Simulation, tank: EntityId) -> Fixture {
    let mut line_of_sight = LineOfSightResults::new();
    let mut spatial = NpcSpatialSnapshot::new();
    let mut candidate_count = 0;
    for query in simulation.npc_spatial_queries(&content) {
        line_of_sight.clear(query.actor(), query.target());
        let Some(actor_position) = simulation
            .world()
            .entity(query.actor())
            .map(|entity| entity.position())
        else {
            continue;
        };
        candidate_count += query.candidates().len();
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
    Fixture {
        content,
        simulation,
        tank,
        line_of_sight,
        spatial,
        candidate_count,
    }
}

struct CountingBuiltin {
    builtin: BuiltinRoutineProvider,
    decisions: usize,
}

impl RoutineProvider for CountingBuiltin {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.decisions += 1;
        self.builtin.decide_behavior(context)
    }
}

struct CountingLua {
    manager: RoutineManager,
    decisions: usize,
}

impl RoutineProvider for CountingLua {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.decisions += 1;
        self.manager.decide_behavior(context)
    }
}

#[derive(Debug)]
struct RunStats {
    callback_p50_us: u128,
    callback_p95_us: u128,
    callback_p99_us: u128,
    callback_max_us: u128,
    decisions: usize,
    lua_calls: u64,
    lua_instructions: u64,
    lua_peak_call_us: u64,
    candidate_positions_per_tick: usize,
}

fn measure(
    mut fixture: Fixture,
    mut provider: impl RoutineProvider + 'static,
    is_lua: bool,
) -> RunStats {
    let mut durations = Vec::with_capacity(TICKS);
    for _ in 0..TICKS {
        let started = Instant::now();
        let result = fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.line_of_sight,
                &fixture.spatial,
                &mut provider,
            )
            .unwrap();
        durations.push(started.elapsed().as_micros());
        assert!(result.failures().is_empty());
    }
    durations.sort_unstable();
    let (decisions, lua_calls, lua_instructions, lua_peak_call_us) = if is_lua {
        let provider = (&mut provider as &mut dyn std::any::Any)
            .downcast_mut::<CountingLua>()
            .unwrap();
        let metrics = provider.manager.metrics();
        (
            provider.decisions,
            metrics.calls,
            metrics.instructions,
            metrics.peak_call_micros,
        )
    } else {
        let provider = (&mut provider as &mut dyn std::any::Any)
            .downcast_mut::<CountingBuiltin>()
            .unwrap();
        (provider.decisions, 0, 0, 0)
    };
    RunStats {
        callback_p50_us: percentile(&durations, 50),
        callback_p95_us: percentile(&durations, 95),
        callback_p99_us: percentile(&durations, 99),
        callback_max_us: durations.last().copied().unwrap_or_default(),
        decisions,
        lua_calls,
        lua_instructions,
        lua_peak_call_us,
        candidate_positions_per_tick: fixture.candidate_count,
    }
}

fn percentile(values: &[u128], percentile: usize) -> u128 {
    let index = values
        .len()
        .saturating_mul(percentile)
        .div_ceil(100)
        .saturating_sub(1)
        .min(values.len().saturating_sub(1));
    values.get(index).copied().unwrap_or_default()
}

fn print_runs(label: &str, lua: bool, root: &TempRoot) {
    for run in 1..=RUNS {
        let fixture = if label == "field" {
            field_fixture()
        } else {
            boss_fixture()
        };
        let stats = if lua {
            let mut manager = RoutineManager::new(root.path());
            manager.activate().unwrap();
            manager
                .assign_behavior(fixture.tank, "perf.behavior")
                .unwrap();
            measure(
                fixture,
                CountingLua {
                    manager,
                    decisions: 0,
                },
                true,
            )
        } else {
            measure(
                fixture,
                CountingBuiltin {
                    builtin: BuiltinRoutineProvider,
                    decisions: 0,
                },
                false,
            )
        };
        println!(
            "8N-B-PERF {label} {} run {run}/{RUNS}: ticks={TICKS} callback_us[p50/p95/p99/max]={}/{}/{}/{} provider_decisions={} lua_calls={} lua_instructions={} lua_peak_call_us={} candidate_positions/tick={}",
            if lua { "lua" } else { "builtin" },
            stats.callback_p50_us,
            stats.callback_p95_us,
            stats.callback_p99_us,
            stats.callback_max_us,
            stats.decisions,
            stats.lua_calls,
            stats.lua_instructions,
            stats.lua_peak_call_us,
            stats.candidate_positions_per_tick,
        );
    }
}

#[test]
fn compares_builtin_and_lua_cost_in_field_and_boss_fixtures_over_three_runs() {
    let root = TempRoot::new();
    for label in ["field", "boss"] {
        print_runs(label, false, &root);
        print_runs(label, true, &root);
    }
}
