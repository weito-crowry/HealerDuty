use std::{fmt::Write as _, process};

use healer_duty_core::{
    BaseStat, CombatEvent, CombatOutcome, CombatRequest, ContentPack, EntityId, Faction,
    FieldActorIdentity, FieldActorKind, Health, HealthCondition, HealthObservation,
    LineOfSightResults, Mana, NpcAiState, NpcAssignment, NpcMovementKind, NpcRole,
    PartyHuntingMode, PartyOrder, PerceivedEvent, PerceivedEventKind, PerceptionView, SenseLevel,
    Simulation, SimulationEvent, TickResult, TrainingCommand, WorldPosition,
};
use healer_duty_routines::RoutineManager;

mod boss;
mod field;
mod phase3f;
mod phase4ef;
mod progression;
mod routines;

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if let [flag, root] = args.as_slice()
        && flag == "--routines-validate"
    {
        let manager = RoutineManager::new(root);
        match manager.validate() {
            Ok(report) => println!(
                "8N-B routines valid: revision={} routines={} modules={} source_bytes={}",
                report.source_revision,
                report.routine_count,
                report.common_module_count,
                report.source_bytes
            ),
            Err(error) => {
                eprintln!("routine validation error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if let [flag, root] = args.as_slice()
        && flag == "--monster-routines-scenario"
    {
        match routines::run_scenario(root) {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("8N-C monster routine scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if let [flag, root] = args.as_slice()
        && flag == "--party-routines-scenario"
    {
        match routines::run_party_scenario(root) {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("8N-F party routine scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if let [flag, path] = args.as_slice()
        && flag == "--read-save-smoke"
    {
        match progression::read_save_smoke(path) {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("save read smoke error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    let mode = match args.as_slice() {
        [] => "observer",
        [flag] if flag == "--internal" => "internal",
        [flag] if flag == "--combat" => "combat",
        [flag] if flag == "--combat-report" => "combat_report",
        [flag] if flag == "--autonomous-combat" => "autonomous_combat",
        [flag] if flag == "--field-scenario" => "field_scenario",
        [flag] if flag == "--hunting-scenario" => "hunting_scenario",
        [flag] if flag == "--boss-scenario" => "boss_scenario",
        [flag] if flag == "--progression-scenario" => "progression_scenario",
        [flag] if flag == "--balance-scenario" => "balance_scenario",
        [flag] if flag == "--save-scenario" => "save_scenario",
        [flag] if flag == "--phase3f-integration-scenario" => "phase3f_integration_scenario",
        [combat, internal] if combat == "--combat" && internal == "--internal" => "combat_internal",
        _ => {
            eprintln!(
                "使い方: healer-duty-cli [--internal|--combat [--internal]|--combat-report|--autonomous-combat|--field-scenario|--hunting-scenario|--boss-scenario|--progression-scenario|--balance-scenario|--save-scenario|--phase3f-integration-scenario|--routines-validate <root>|--monster-routines-scenario <root>|--party-routines-scenario <root>]"
            );
            process::exit(2);
        }
    };

    if mode == "combat_report" {
        match run_combat_report_scenario() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 3 combat report scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if mode == "autonomous_combat" {
        match run_autonomous_combat_scenario() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 4 autonomous combat scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if mode == "field_scenario" {
        match field::run_scenario() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 6A/B field scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if mode == "hunting_scenario" {
        match field::run_hunting_scenario() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 6C/D hunting scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if mode == "boss_scenario" {
        match boss::run_scenario() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 6E/F boss scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if mode == "progression_scenario" {
        match progression::run_scenario() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 7A/B progression scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if mode == "save_scenario" {
        match progression::run_save_scenario() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 7E/F save scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if mode == "phase3f_integration_scenario" {
        match phase3f::run_scenario() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 3-F integration scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if mode == "balance_scenario" {
        match progression::run_balance_scenario() {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 8C balance scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }
    if mode.starts_with("combat") {
        match run_combat_scenario_with_internal(mode == "combat_internal") {
            Ok(output) => print!("{output}"),
            Err(error) => {
                eprintln!("Phase 3 combat scenario error: {error}");
                process::exit(1);
            }
        }
        return;
    }

    let scenario = match run_fixed_scenario() {
        Ok(scenario) => scenario,
        Err(error) => {
            eprintln!("Phase 1F scenario error: {error}");
            process::exit(1);
        }
    };
    print!("{}", format_observation(&scenario));
    if mode == "internal" {
        print!("{}", format_internal_diagnostic(&scenario));
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Scenario {
    ticks: Vec<ScenarioTick>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ScenarioTick {
    result: TickResult,
    player_view: PerceptionView,
    ally_view: PerceptionView,
    player_events: Vec<PerceivedEvent>,
    ally_events: Vec<PerceivedEvent>,
}

fn run_fixed_scenario() -> Result<Scenario, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new_practice();
    let player = simulation
        .spawn_entity(Health::new(90, 100))
        .map_err(|error| error.to_string())?;
    let ally = simulation
        .spawn_entity(Health::new(40, 80))
        .map_err(|error| error.to_string())?;
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(75, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .map_err(|error| error.to_string())?;
    simulation
        .set_sense_level(ally, SenseLevel::LifeSense)
        .map_err(|error| error.to_string())?;

    let mut ticks = Vec::with_capacity(3);
    for index in 0..3 {
        let commands = [
            content
                .diagnostic_command_for("practice_heal", ally)
                .map_err(|error| error.to_string())?,
            content
                .diagnostic_command_for("practice_damage", enemy)
                .map_err(|error| error.to_string())?,
        ];
        let result = simulation
            .advance_diagnostic_tick(&commands)
            .map_err(|error| error.to_string())?;
        let player_view = simulation
            .perception_view(player)
            .map_err(|error| error.to_string())?;
        let ally_view = simulation
            .perception_view(ally)
            .map_err(|error| error.to_string())?;
        let player_events = simulation
            .project_events(player, result.events())
            .map_err(|error| error.to_string())?;
        let ally_events = simulation
            .project_events(ally, result.events())
            .map_err(|error| error.to_string())?;
        ticks.push(ScenarioTick {
            result,
            player_view,
            ally_view,
            player_events,
            ally_events,
        });

        if index == 0 {
            simulation
                .advance_sense_level(player)
                .map_err(|error| error.to_string())?;
        } else if index == 1 {
            simulation
                .advance_sense_level(player)
                .map_err(|error| error.to_string())?;
        }
    }

    Ok(Scenario { ticks })
}

fn run_combat_scenario_with_internal(internal: bool) -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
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
    simulation
        .allocate_base_stat(&content, player, BaseStat::Intelligence, 7)
        .map_err(|error| error.to_string())?;
    let ally = simulation
        .spawn_entity_with_state(
            Health::new(40, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let dps = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(4.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let enemy_one = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(6.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let enemy_two = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(7.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let mut los = LineOfSightResults::new();
    for source in [player, ally, dps, enemy_one, enemy_two] {
        for target in [player, ally, dps, enemy_one, enemy_two] {
            if source != target {
                los.clear(source, target);
            }
        }
    }

    let mut output = String::from("HealerDuty Phase 3C/D combat fixture (core 20Hz ticks)\n");
    let first = simulation
        .advance_combat_tick(
            &content,
            &[
                CombatRequest::use_skill_at_rank(player, ally, "al_heal", 1),
                CombatRequest::use_skill(enemy_one, ally, "practice_strike"),
                CombatRequest::use_skill(enemy_two, dps, "practice_strike"),
            ],
            &los,
        )
        .map_err(|error| error.to_string())?;
    format_combat_tick(&mut output, &first);
    for _ in 0..19 {
        let result = simulation
            .advance_combat_tick(&content, &[], &los)
            .map_err(|error| error.to_string())?;
        format_combat_tick(&mut output, &result);
    }
    let taunt = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(ally, enemy_one, "taunt")],
            &los,
        )
        .map_err(|error| error.to_string())?;
    format_combat_tick(&mut output, &taunt);
    let enemy_one_target = simulation.threat_target(enemy_one);
    let enemy_two_target = simulation.threat_target(enemy_two);
    let _ = writeln!(
        output,
        "enemy_target enemy={} target={:?}",
        enemy_one.as_u64(),
        enemy_one_target.map(EntityId::as_u64)
    );
    let _ = writeln!(
        output,
        "enemy_target enemy={} target={:?}",
        enemy_two.as_u64(),
        enemy_two_target.map(EntityId::as_u64)
    );
    for _ in 0..4 {
        let result = simulation
            .advance_combat_tick(&content, &[], &los)
            .map_err(|error| error.to_string())?;
        format_combat_tick(&mut output, &result);
    }
    let attack = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, enemy_one, "magic_bolt")],
            &los,
        )
        .map_err(|error| error.to_string())?;
    format_combat_tick(&mut output, &attack);
    for _ in 0..20 {
        let result = simulation
            .advance_combat_tick(&content, &[], &los)
            .map_err(|error| error.to_string())?;
        format_combat_tick(&mut output, &result);
    }
    let status = simulation
        .combat_status(player)
        .ok_or("player combat status disappeared")?;
    let target = simulation.world().entity(ally).ok_or("ally disappeared")?;
    let foe = simulation
        .world()
        .entity(enemy_one)
        .ok_or("enemy disappeared")?;
    let second_foe = simulation
        .world()
        .entity(enemy_two)
        .ok_or("second enemy disappeared")?;
    let _ = writeln!(
        output,
        "final tick={} player_mp={}/{} ally_hp={}/{} enemy_one_hp={}/{} enemy_two_hp={}/{}",
        simulation.tick(),
        status.current_mp(),
        status.maximum_mp(),
        target.current_hp(),
        target.maximum_hp(),
        foe.current_hp(),
        foe.maximum_hp(),
        second_foe.current_hp(),
        second_foe.maximum_hp()
    );
    if internal {
        for enemy in [enemy_one, enemy_two] {
            let table = simulation
                .threat_table_internal(enemy)
                .into_iter()
                .map(|(target, value)| format!("{}:{value}", target.as_u64()))
                .collect::<Vec<_>>()
                .join(",");
            let _ = writeln!(
                output,
                "internal_threat enemy={} table=[{table}]",
                enemy.as_u64()
            );
        }
    }
    Ok(output)
}

fn run_combat_report_scenario() -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let healer = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .map_err(|error| error.to_string())?;
    let fallen = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(0, 100),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let dps = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let enemy_one = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(4.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let enemy_two = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(5.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let mut los = LineOfSightResults::new();
    let roster = [healer, fallen, dps, enemy_one, enemy_two];
    for &source in &roster {
        for &target in &roster {
            if source != target {
                los.clear(source, target);
            }
        }
    }
    simulation
        .start_combat_session(&[healer, fallen, dps], &[enemy_one, enemy_two])
        .map_err(|error| error.to_string())?;

    let mut output = String::from("HealerDuty Phase 3E/F KO, revive, and combat report fixture\n");
    let summary = simulation
        .combat_session_summary()
        .ok_or("active combat summary is missing")?;
    if simulation.combat_report().is_some() {
        return Err("detailed report must remain hidden while combat is active".to_owned());
    }
    let _ = writeln!(
        output,
        "active elapsed_ticks={} details_available=false",
        summary.elapsed_ticks()
    );

    let ko = simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: enemy_one,
                target: fallen,
                amount: 100,
            }],
            &los,
        )
        .map_err(|error| error.to_string())?;
    format_combat_tick(&mut output, &ko);
    if simulation.combat_report().is_some() {
        return Err("KO alone must not publish a detailed combat report".to_owned());
    }

    let start = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(healer, fallen, "resurrection")],
            &los,
        )
        .map_err(|error| error.to_string())?;
    format_combat_tick(&mut output, &start);
    for _ in 0..60 {
        let result = simulation
            .advance_combat_tick(&content, &[], &los)
            .map_err(|error| error.to_string())?;
        if result
            .combat_events()
            .iter()
            .any(|event| matches!(event, CombatEvent::CastCompleted { skill_id, .. } if skill_id == "resurrection"))
        {
            format_combat_tick(&mut output, &result);
        }
    }
    if simulation
        .world()
        .entity(fallen)
        .is_none_or(|entity| !entity.is_alive())
    {
        return Err("resurrection should restore the KO ally".to_owned());
    }
    if simulation.combat_report().is_some() {
        return Err("detailed report must remain hidden until the outcome".to_owned());
    }
    if !simulation.request_combat_retreat() {
        return Err("active session should accept an explicit retreat".to_owned());
    }
    simulation
        .advance_combat_tick(&content, &[], &los)
        .map_err(|error| error.to_string())?;

    let report = simulation
        .combat_report()
        .ok_or("completed combat report is missing")?;
    if report.outcome() != CombatOutcome::Retreat {
        return Err(format!("expected Retreat, received {:?}", report.outcome()));
    }
    let _ = writeln!(
        output,
        "report outcome={:?} started_at={} ended_at={} duration_ticks={} duration_seconds={:.2}",
        report.outcome(),
        report.started_at_tick(),
        report.ended_at_tick(),
        report.duration_ticks(),
        report.duration_seconds()
    );
    for actor in report.actor_reports() {
        let _ = writeln!(
            output,
            "actor id={} damage={} healing={} overheal={} shield={} mp_spent={} mp_restored={} ko={} revived={} cleansed={} buffs={}",
            actor.actor().as_u64(),
            actor.damage_dealt(),
            actor.healing_effective(),
            actor.overheal(),
            actor.shield_absorbed(),
            actor.mana_spent(),
            actor.mana_restored(),
            actor.knockouts(),
            actor.revives(),
            actor.cleansed_status_count(),
            actor.beneficial_status_applications(),
        );
    }
    Ok(output)
}

#[derive(Clone, Copy)]
struct AutonomousBattleResult {
    outcome: CombatOutcome,
    elapsed_ticks: u64,
    healer_effective: u64,
    tank_knockouts: u64,
    enemy_hp: u32,
    normal_attack_events: u64,
    normal_attack_damage: u64,
}

fn run_autonomous_combat_scenario() -> Result<String, String> {
    let unsupported = run_autonomous_battle(false)?;
    let supported = run_autonomous_battle(true)?;
    if unsupported.outcome != CombatOutcome::Defeat {
        return Err(format!(
            "unsupported party expected Defeat, got {:?}",
            unsupported.outcome
        ));
    }
    if supported.outcome != CombatOutcome::Victory {
        return Err(format!(
            "supported party expected Victory, got {:?} at ticks={} tank_ko={} healer_effective={} enemy_hp={}",
            supported.outcome,
            supported.elapsed_ticks,
            supported.tank_knockouts,
            supported.healer_effective,
            supported.enemy_hp,
        ));
    }
    if supported.normal_attack_events == 0 || supported.normal_attack_damage == 0 {
        return Err(format!(
            "supported autonomous battle did not resolve a damaging normal attack: events={} damage={}",
            supported.normal_attack_events, supported.normal_attack_damage
        ));
    }
    let (healer_target_seen, tank_reclaimed, handoff_ticks) = run_threat_handoff()?;
    if !healer_target_seen || !tank_reclaimed {
        return Err(format!(
            "threat handoff missing: healer_target={healer_target_seen}, tank_reclaimed={tank_reclaimed}"
        ));
    }
    let (telegraph_seen, npc_evaded, player_hit) = run_area_hazard_fixture()?;
    if !telegraph_seen || !npc_evaded || !player_hit {
        return Err(format!(
            "area hazard fixture failed: telegraph={telegraph_seen}, npc_evaded={npc_evaded}, player_hit={player_hit}"
        ));
    }
    let (camp_anchor_held, mobile_followed, wait_stopped, hp_restored, mp_restored, retreat_closed) =
        run_party_order_fixture()?;
    let profile_comparison = phase4ef::run_profile_comparisons()?;
    if !camp_anchor_held
        || !mobile_followed
        || !wait_stopped
        || !hp_restored
        || !mp_restored
        || !retreat_closed
    {
        return Err(format!(
            "party order fixture failed: camp={camp_anchor_held}, mobile={mobile_followed}, wait={wait_stopped}, hp_rest={hp_restored}, mp_rest={mp_restored}, retreat={retreat_closed}"
        ));
    }

    let mut output = String::from(
        "HealerDuty Phase 4 autonomous combat (core 20Hz ticks; CLI movement adapter)\n",
    );
    let _ = writeln!(
        output,
        "battle support=none outcome={:?} ticks={} seconds={:.1} tank_ko={} enemy_hp={} normal_attacks={} normal_damage={}",
        unsupported.outcome,
        unsupported.elapsed_ticks,
        unsupported.elapsed_ticks as f64 / 20.0,
        unsupported.tank_knockouts,
        unsupported.enemy_hp,
        unsupported.normal_attack_events,
        unsupported.normal_attack_damage
    );
    let _ = writeln!(
        output,
        "battle support=healer outcome={:?} ticks={} seconds={:.1} tank_ko={} healer_effective={} enemy_hp={} normal_attacks={} normal_damage={}",
        supported.outcome,
        supported.elapsed_ticks,
        supported.elapsed_ticks as f64 / 20.0,
        supported.tank_knockouts,
        supported.healer_effective,
        supported.enemy_hp,
        supported.normal_attack_events,
        supported.normal_attack_damage
    );
    let _ = writeln!(
        output,
        "threat_handoff healer_target_seen={healer_target_seen} tank_reclaimed={tank_reclaimed} ticks={handoff_ticks} final=retreat"
    );
    let _ = writeln!(
        output,
        "area_hazard cone_warning={telegraph_seen} npc_evaded={npc_evaded} player_hit={player_hit}"
    );
    let _ = writeln!(
        output,
        "party_orders camp_anchor_held={camp_anchor_held} mobile_followed={mobile_followed} wait_stopped={wait_stopped} rest_hp={hp_restored} rest_mp={mp_restored} retreat_closed={retreat_closed}"
    );
    let _ = writeln!(output, "{profile_comparison}");
    output.push_str(
        "movement=0.22m/tick; LOS=clear fixture; area warnings=shape-only; Godot physics equivalence=not claimed\n",
    );
    Ok(output)
}

fn run_area_hazard_fixture() -> Result<(bool, bool, bool), String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, -1.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let melee = simulation
        .spawn_entity_with_state(
            Health::new(110, 110),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 1.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let mage = simulation
        .spawn_entity_with_state(
            Health::new(120, 120),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(4.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .map_err(|error| error.to_string())?;
    let allies = [player, tank, melee, mage];
    let enemies = [enemy];
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(player)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(player)),
        NpcAssignment::new(enemy, NpcRole::Enemy, None),
    ];
    simulation
        .start_autonomous_combat_session(&content, &allies, &enemies, &assignments)
        .map_err(|error| error.to_string())?;
    let mut evasion_seen = false;
    let mut player_hit = false;
    let first = simulation
        .advance_autonomous_combat_tick(
            &content,
            &[CombatRequest::use_skill(mage, enemy, "magic_bolt")],
            &cli_line_of_sight(&simulation),
        )
        .map_err(|error| error.to_string())?;
    let mut warning_seen = !simulation.telegraph_visuals().is_empty()
        && first.combat_events().iter().any(|event| {
            matches!(
                event,
                CombatEvent::CastStarted { actor, skill_id, .. }
                    if *actor == enemy && skill_id == "enemy_sweep"
            )
        });
    for _ in 0..24 {
        resolve_cli_movement(&mut simulation)?;
        let result = simulation
            .advance_autonomous_combat_tick(&content, &[], &cli_line_of_sight(&simulation))
            .map_err(|error| error.to_string())?;
        evasion_seen |= simulation
            .npc_actions()
            .iter()
            .any(|action| action.state() == NpcAiState::Evade);
        player_hit |= result.events().iter().any(|event| {
            matches!(
                event,
                SimulationEvent::Damaged { target, .. } if *target == player
            )
        });
        warning_seen |= simulation
            .telegraph_visuals()
            .iter()
            .any(|warning| warning.caster() == enemy);
    }
    Ok((warning_seen, evasion_seen, player_hit))
}

fn run_party_order_fixture() -> Result<(bool, bool, bool, bool, bool, bool), String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new_practice();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(80, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .map_err(|error| error.to_string())?;
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-2.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let melee = simulation
        .spawn_entity_with_state(
            Health::new(110, 110),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(-3.0, 0.0, 1.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let mage = simulation
        .spawn_entity_with_state(
            Health::new(120, 120),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-3.0, 0.0, -1.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::try_new(12.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(player)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(player)),
        NpcAssignment::new(enemy, NpcRole::Enemy, None),
    ];
    simulation
        .configure_npc_roster(&content, &assignments)
        .map_err(|error| error.to_string())?;
    simulation
        .set_party_hunting_mode(PartyHuntingMode::Camp)
        .map_err(|error| error.to_string())?;
    let camp_destination = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == tank)
        .and_then(|action| action.movement().destination())
        .ok_or("camp anchor action is missing")?;
    simulation
        .commit_space_positions(&[(player, WorldPosition::try_new(8.0, 0.0, 0.0).unwrap())])
        .map_err(|error| error.to_string())?;
    let camp_anchor_held = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == tank)
        .and_then(|action| action.movement().destination())
        == Some(camp_destination);
    simulation
        .set_party_hunting_mode(PartyHuntingMode::MoveWithPlayer)
        .map_err(|error| error.to_string())?;
    let mobile_destination = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == tank)
        .and_then(|action| action.movement().destination())
        .ok_or("mobile follow action is missing")?;
    let mobile_followed = mobile_destination.distance_to(camp_destination) > 1.0;
    simulation
        .set_party_order(&content, PartyOrder::Wait)
        .map_err(|error| error.to_string())?;
    let wait_stopped = simulation
        .npc_actions()
        .iter()
        .find(|action| action.actor() == tank)
        .is_some_and(|action| action.movement().kind() == NpcMovementKind::Stop);
    simulation
        .set_party_order(&content, PartyOrder::Rest)
        .map_err(|error| error.to_string())?;
    simulation
        .advance_diagnostic_tick(&[healer_duty_core::DiagnosticCommand::Damage {
            target: player,
            amount: 20,
        }])
        .map_err(|error| error.to_string())?;
    for _ in 0..20 {
        simulation
            .advance_diagnostic_tick(&[])
            .map_err(|error| error.to_string())?;
    }
    let player_state = simulation.world().entity(player).ok_or("player missing")?;
    let hp_restored = player_state.current_hp() == 83;
    let mp_restored = player_state.mana().current_mp() == 85;
    simulation
        .set_party_order(&content, PartyOrder::Attack(enemy))
        .map_err(|error| error.to_string())?;
    let retreat_requested = simulation.request_combat_retreat();
    simulation
        .advance_autonomous_combat_tick(&content, &[], &cli_line_of_sight(&simulation))
        .map_err(|error| error.to_string())?;
    let retreat_closed = retreat_requested
        && simulation.combat_report().map(|report| report.outcome())
            == Some(CombatOutcome::Retreat)
        && simulation.party_order() == PartyOrder::Retreat;
    Ok((
        camp_anchor_held,
        mobile_followed,
        wait_stopped,
        hp_restored,
        mp_restored,
        retreat_closed,
    ))
}

fn run_autonomous_battle(support: bool) -> Result<AutonomousBattleResult, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new_practice();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-4.0, 0.0, 2.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-4.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let melee = simulation
        .spawn_entity_with_state(
            Health::new(110, 110),
            Mana::new(0, 0),
            Faction::Ally,
            WorldPosition::try_new(-5.0, 0.0, 1.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let mage = simulation
        .spawn_entity_with_state(
            Health::new(120, 120),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-3.0, 0.0, 2.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(-4.0, 0.0, 10.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    simulation
        .set_sense_level(player, SenseLevel::Precise)
        .map_err(|error| error.to_string())?;
    let allies = [player, tank, melee, mage];
    let enemies = [enemy];
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(player)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(player)),
        NpcAssignment::new(enemy, NpcRole::Enemy, None),
    ];
    simulation
        .start_autonomous_combat_session(&content, &allies, &enemies, &assignments)
        .map_err(|error| error.to_string())?;

    let mut normal_attack_events = 0_u64;
    let mut normal_attack_damage = 0_u64;
    for _ in 0..1200 {
        resolve_cli_movement(&mut simulation)?;
        let line_of_sight = cli_line_of_sight(&simulation);
        let requests = if support {
            player_support_request(&simulation, &content, player, tank, true)
                .into_iter()
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let result = simulation
            .advance_autonomous_combat_tick(&content, &requests, &line_of_sight)
            .map_err(|error| error.to_string())?;
        for event in result.combat_events() {
            if let CombatEvent::NormalAttackResolved {
                effective_damage, ..
            } = event
            {
                normal_attack_events = normal_attack_events.saturating_add(1);
                normal_attack_damage =
                    normal_attack_damage.saturating_add(u64::from(effective_damage.unwrap_or(0)));
            }
        }
        if simulation.combat_session_summary().is_none() {
            break;
        }
    }
    let report = simulation.combat_report().ok_or_else(|| {
        let state = [player, tank, melee, mage, enemy]
            .iter()
            .filter_map(|actor| {
                simulation.world().entity(*actor).map(|entity| {
                    format!(
                        "{}={}/{}@({:.1},{:.1})",
                        actor.as_u64(),
                        entity.current_hp(),
                        entity.maximum_hp(),
                        entity.position().x(),
                        entity.position().z()
                    )
                })
            })
            .collect::<Vec<_>>()
            .join(" ");
        let actions = simulation
            .npc_actions()
            .iter()
            .map(|action| {
                format!(
                    "{:?}:{}->{:?}/{}",
                    action.role(),
                    action.state().as_str(),
                    action.target().map(EntityId::as_u64),
                    action.reason()
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "support={support} battle exceeded 1200 ticks at tick {}: {state}; {actions}",
            simulation.tick()
        )
    })?;
    let tank_report = report.actor_report(tank).ok_or("tank report is missing")?;
    let healer_effective = report
        .actor_report(player)
        .ok_or("healer report is missing")?
        .healing_effective();
    let enemy_hp = simulation
        .world()
        .entity(enemy)
        .ok_or("enemy disappeared")?
        .current_hp();
    Ok(AutonomousBattleResult {
        outcome: report.outcome(),
        elapsed_ticks: report.duration_ticks(),
        healer_effective,
        tank_knockouts: tank_report.knockouts(),
        enemy_hp,
        normal_attack_events,
        normal_attack_damage,
    })
}

fn run_threat_handoff() -> Result<(bool, bool, u64), String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new_practice();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(1000, 1000),
            Faction::Ally,
            WorldPosition::try_new(-1.5, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(1000, 1000),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .map_err(|error| error.to_string())?;
    let melee = simulation
        .spawn_entity_with_state(
            Health::new(110, 110),
            Mana::new(0, 0),
            Faction::Ally,
            WorldPosition::try_new(-2.0, 0.0, 1.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let mage = simulation
        .spawn_entity_with_state(
            Health::new(120, 120),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-2.0, 0.0, -1.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(10_000, 10_000),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(1.5, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    simulation
        .set_sense_level(player, SenseLevel::Precise)
        .map_err(|error| error.to_string())?;
    let allies = [player, tank, melee, mage];
    let enemies = [enemy];
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(enemy, NpcRole::Enemy, None),
    ];
    simulation
        .start_autonomous_combat_session(&content, &allies, &enemies, &assignments)
        .map_err(|error| error.to_string())?;

    let mut healer_target_seen = false;
    let mut tank_reclaimed = false;
    let mut handoff_ticks = 0;
    for _ in 0..1000 {
        resolve_cli_movement(&mut simulation)?;
        let line_of_sight = cli_line_of_sight(&simulation);
        let request = player_support_request(&simulation, &content, player, tank, false);
        simulation
            .advance_autonomous_combat_tick(
                &content,
                &request.into_iter().collect::<Vec<_>>(),
                &line_of_sight,
            )
            .map_err(|error| error.to_string())?;
        let selected = simulation.threat_target(enemy);
        if selected == Some(player) {
            healer_target_seen = true;
        } else if healer_target_seen && selected == Some(tank) {
            tank_reclaimed = true;
            handoff_ticks = simulation.tick();
            break;
        }
    }
    if !healer_target_seen || !tank_reclaimed {
        return Ok((healer_target_seen, tank_reclaimed, handoff_ticks));
    }
    if !simulation.request_combat_retreat() {
        return Err("threat handoff session could not retreat".to_owned());
    }
    let los = cli_line_of_sight(&simulation);
    simulation
        .advance_autonomous_combat_tick(&content, &[], &los)
        .map_err(|error| error.to_string())?;
    if simulation.combat_report().map(|report| report.outcome()) != Some(CombatOutcome::Retreat) {
        return Err("threat handoff did not close with a retreat report".to_owned());
    }
    Ok((healer_target_seen, tank_reclaimed, handoff_ticks))
}

fn player_support_request(
    simulation: &Simulation,
    content: &ContentPack,
    player: EntityId,
    tank: EntityId,
    use_defensive_cooldowns: bool,
) -> Option<CombatRequest> {
    let status = simulation.combat_status(player)?;
    if status.cast().is_some()
        || status.global_cooldown_remaining_ticks() > 0
        || status.recovery_remaining_ticks() > 0
    {
        return None;
    }
    let tank_hp = match simulation
        .perception_view(player)
        .ok()?
        .entity(tank)?
        .health()
    {
        HealthObservation::Exact {
            current_hp,
            maximum_hp,
        } if maximum_hp > 0 => current_hp.saturating_mul(100) / maximum_hp,
        _ => return None,
    };
    if tank_hp < 40 && cli_skill_ready(&status, content, "quick_heal") {
        return Some(CombatRequest::use_skill(player, tank, "quick_heal"));
    }
    if tank_hp < 85
        && simulation
            .progression_character(player)
            .is_some_and(|record| record.learned_skill_rank("al_heal") >= 2)
        && cli_skill_ready_at_rank(&status, content, "al_heal", 2)
    {
        return Some(CombatRequest::use_skill_at_rank(player, tank, "al_heal", 2));
    }
    if tank_hp < 96 && cli_skill_ready_at_rank(&status, content, "al_heal", 1) {
        return Some(CombatRequest::use_skill_at_rank(player, tank, "al_heal", 1));
    }
    if use_defensive_cooldowns {
        if cli_skill_ready(&status, content, "protection") {
            return Some(CombatRequest::use_skill(player, tank, "protection"));
        }
        if cli_skill_ready(&status, content, "barrier") {
            return Some(CombatRequest::use_skill(player, tank, "barrier"));
        }
        if cli_skill_ready(&status, content, "regen") {
            return Some(CombatRequest::use_skill(player, tank, "regen"));
        }
    }
    if status.current_mp() < 8 && cli_skill_ready(&status, content, "meditation") {
        return Some(CombatRequest::use_skill(player, player, "meditation"));
    }
    None
}

fn cli_skill_ready(
    status: &healer_duty_core::CombatStatus,
    content: &ContentPack,
    skill_id: &str,
) -> bool {
    cli_skill_ready_at_rank(status, content, skill_id, 1)
}

fn cli_skill_ready_at_rank(
    status: &healer_duty_core::CombatStatus,
    content: &ContentPack,
    skill_id: &str,
    rank: u8,
) -> bool {
    content
        .skill(skill_id)
        .and_then(|skill| skill.rank_parameters(rank))
        .is_some_and(|parameters| {
            status.current_mp() >= parameters.mana_cost()
                && status.cooldown_remaining_ticks(skill_id) == 0
        })
}

fn resolve_cli_movement(simulation: &mut Simulation) -> Result<(), String> {
    let mut updates = Vec::new();
    for intent in simulation.npc_movement_intents() {
        if intent.kind() == NpcMovementKind::Stop {
            continue;
        }
        let Some(actor_entity) = simulation.world().entity(intent.actor()) else {
            continue;
        };
        let actor_position = actor_entity.position();
        let target_position = if let Some(destination) = intent.destination() {
            destination
        } else if let Some(target) = intent.target() {
            let Some(target_entity) = simulation.world().entity(target) else {
                continue;
            };
            target_entity.position()
        } else {
            continue;
        };
        let dx = target_position.x() - actor_position.x();
        let dz = target_position.z() - actor_position.z();
        let distance = f64::from(dx).hypot(f64::from(dz));
        let preferred = if intent.destination().is_some() {
            0.0
        } else if intent.kind() == NpcMovementKind::Follow {
            2.5
        } else {
            f64::from(intent.preferred_range_m())
        };
        if distance <= preferred || distance <= f64::EPSILON {
            continue;
        }
        let step = (distance - preferred).clamp(0.0, 0.22);
        let ratio = (step / distance) as f32;
        let position = WorldPosition::try_new(
            actor_position.x() + dx * ratio,
            actor_position.y(),
            actor_position.z() + dz * ratio,
        )
        .map_err(|error| error.to_string())?;
        updates.push((intent.actor(), position));
    }
    simulation
        .commit_space_positions(&updates)
        .map_err(|error| error.to_string())
}

fn cli_line_of_sight(simulation: &Simulation) -> LineOfSightResults {
    let entities = simulation.world().entities();
    let mut results = LineOfSightResults::new();
    for source in &entities {
        for target in &entities {
            if source.id() != target.id() {
                results.clear(source.id(), target.id());
            }
        }
    }
    results
}

fn format_combat_tick(output: &mut String, result: &TickResult) {
    for event in result.combat_events() {
        match event {
            CombatEvent::NormalAttackResolved {
                actor,
                target,
                kind,
                effective_damage,
            } => {
                let _ = writeln!(
                    output,
                    "tick={} normal_attack actor={} target={} kind={} effective_damage={:?}",
                    result.snapshot().tick(),
                    actor.as_u64(),
                    target.as_u64(),
                    kind.as_str(),
                    effective_damage
                );
            }
            CombatEvent::KnockedOut { actor } => {
                let _ = writeln!(
                    output,
                    "tick={} knocked_out actor={}",
                    result.snapshot().tick(),
                    actor.as_u64()
                );
            }
            CombatEvent::Revived { source, target } => {
                let _ = writeln!(
                    output,
                    "tick={} revived source={} target={}",
                    result.snapshot().tick(),
                    source.as_u64(),
                    target.as_u64()
                );
            }
            CombatEvent::CastStarted {
                actor,
                target,
                skill_id,
                skill_rank,
                completes_at_tick,
            } => {
                let _ = writeln!(
                    output,
                    "tick={} cast_started actor={} target={} skill={} rank={} completes_at={completes_at_tick}",
                    result.snapshot().tick(),
                    actor.as_u64(),
                    target.as_u64(),
                    skill_id,
                    skill_rank
                );
            }
            CombatEvent::CastCompleted {
                actor,
                target,
                skill_id,
                skill_rank,
            } => {
                let _ = writeln!(
                    output,
                    "tick={} cast_completed actor={} target={} skill={} rank={}",
                    result.snapshot().tick(),
                    actor.as_u64(),
                    target.as_u64(),
                    skill_id,
                    skill_rank
                );
            }
            CombatEvent::CastCancelled {
                actor,
                target,
                skill_id,
                reason,
            } => {
                let _ = writeln!(
                    output,
                    "tick={} cast_cancelled actor={} target={} skill={} reason={reason}",
                    result.snapshot().tick(),
                    actor.as_u64(),
                    target.as_u64(),
                    skill_id
                );
            }
            CombatEvent::BossPhaseChanged { actor, phase_name } => {
                let _ = writeln!(
                    output,
                    "tick={} boss_phase actor={} phase={}",
                    result.snapshot().tick(),
                    actor.as_u64(),
                    phase_name
                );
            }
            CombatEvent::BossSummonSkipped { actor, .. } => {
                let _ = writeln!(
                    output,
                    "tick={} boss_summon_skipped actor={}",
                    result.snapshot().tick(),
                    actor.as_u64()
                );
            }
            CombatEvent::GroundUnitPlaced {
                actor,
                ground_unit_id,
                skill_id,
            } => {
                let _ = writeln!(
                    output,
                    "tick={} ground_unit_placed actor={} id={} skill={}",
                    result.snapshot().tick(),
                    actor.as_u64(),
                    ground_unit_id.as_u64(),
                    skill_id
                );
            }
            CombatEvent::WarpMemoRegistered { actor, slot } => {
                let _ = writeln!(
                    output,
                    "tick={} warp_memo_registered actor={} slot={}",
                    result.snapshot().tick(),
                    actor.as_u64(),
                    slot
                );
            }
        }
    }
    for rejected in result.combat_rejections() {
        let _ = writeln!(
            output,
            "tick={} rejected request={} actor={} target={:?} skill={:?} reason={}",
            result.snapshot().tick(),
            rejected.request_index(),
            rejected.actor().as_u64(),
            rejected.target().map(|target| target.as_u64()),
            rejected.skill_id(),
            rejected.reason()
        );
    }
    for event in result.events() {
        match event {
            SimulationEvent::Damaged {
                target,
                requested,
                effective,
            } => {
                let _ = writeln!(
                    output,
                    "tick={} effect=damage target={} requested={requested} effective={effective}",
                    result.snapshot().tick(),
                    target.as_u64()
                );
            }
            SimulationEvent::Healed {
                target,
                hp_before,
                hp_after,
                requested,
                effective,
                overheal,
            } => {
                let _ = writeln!(
                    output,
                    "tick={} effect=heal target={} hp={hp_before}->{hp_after} requested={requested} effective={effective} overheal={overheal}",
                    result.snapshot().tick(),
                    target.as_u64()
                );
            }
        }
    }
}

fn format_observation(scenario: &Scenario) -> String {
    let mut output = String::from(
        "HealerDuty Phase 1F fixed scenario (observer-facing output; --internal enables core diagnostics)\n",
    );
    for tick in &scenario.ticks {
        let _ = writeln!(output, "tick={}", tick.result.snapshot().tick());
        format_view(&mut output, "player", &tick.player_view);
        format_events(&mut output, "player", &tick.player_events);
        format_view(&mut output, "ally", &tick.ally_view);
        format_events(&mut output, "ally", &tick.ally_events);
    }
    output
}

fn format_view(output: &mut String, name: &str, view: &PerceptionView) {
    let _ = writeln!(
        output,
        "  observer={name} entity={} sense={}",
        view.observer().as_u64(),
        sense_level_name(view.sense_level())
    );
    for entity in view.entities() {
        let _ = write!(output, "    entity={} ", entity.id().as_u64());
        match entity.health() {
            HealthObservation::Qualitative(condition) => {
                let _ = writeln!(output, "condition={}", health_condition_name(condition));
            }
            HealthObservation::Percentage { rounded_percent } => {
                let _ = writeln!(output, "HP~{rounded_percent}%");
            }
            HealthObservation::Exact {
                current_hp,
                maximum_hp,
            } => {
                let _ = writeln!(output, "HP={current_hp}/{maximum_hp}");
            }
        }
    }
}

fn format_events(output: &mut String, name: &str, events: &[PerceivedEvent]) {
    for event in events {
        let kind = match event.kind() {
            PerceivedEventKind::Damaged => "damage",
            PerceivedEventKind::Healed => "heal",
        };
        match event.amount() {
            Some(amount) => {
                let _ = writeln!(
                    output,
                    "    observer_event={name} kind={kind} entity={} amount={amount}",
                    event.target().as_u64()
                );
            }
            None => {
                let _ = writeln!(
                    output,
                    "    observer_event={name} kind={kind} entity={} amount=非公開",
                    event.target().as_u64()
                );
            }
        }
    }
}

fn format_internal_diagnostic(scenario: &Scenario) -> String {
    let mut output =
        String::from("internal-diagnostic (raw WorldState/events; not player output)\n");
    for tick in &scenario.ticks {
        let snapshot = tick.result.snapshot();
        let _ = writeln!(output, "tick={}", snapshot.tick());
        for entity in snapshot.entities() {
            let _ = writeln!(
                output,
                "  entity={} HP={}/{}",
                entity.id().as_u64(),
                entity.current_hp(),
                entity.maximum_hp()
            );
        }
        for event in tick.result.events() {
            match event {
                SimulationEvent::Damaged {
                    target,
                    requested,
                    effective,
                } => {
                    let _ = writeln!(
                        output,
                        "  internal_event=damage entity={} requested={requested} effective={effective}",
                        target.as_u64(),
                    );
                }
                SimulationEvent::Healed {
                    target,
                    hp_before,
                    hp_after,
                    requested,
                    effective,
                    overheal,
                } => {
                    let _ = writeln!(
                        output,
                        "  internal_event=heal entity={} hp={hp_before}->{hp_after} requested={requested} effective={effective} overheal={overheal}",
                        target.as_u64(),
                    );
                }
            }
        }
    }
    output
}

const fn sense_level_name(level: SenseLevel) -> &'static str {
    match level {
        SenseLevel::Untrained => "untrained",
        SenseLevel::LifeSense => "life_sense",
        SenseLevel::Precise => "precise",
    }
}

const fn health_condition_name(condition: HealthCondition) -> &'static str {
    match condition {
        HealthCondition::Healthy => "healthy",
        HealthCondition::Wounded => "wounded",
        HealthCondition::Critical => "critical",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        format_observation, run_combat_report_scenario, run_combat_scenario_with_internal,
        run_fixed_scenario,
    };
    use healer_duty_core::{EntityId, HealthObservation, PerceivedEventKind, SenseLevel};

    #[test]
    fn fixed_scenario_and_player_output_are_repeatable() {
        let first = run_fixed_scenario().unwrap();
        let second = run_fixed_scenario().unwrap();

        assert_eq!(first, second);
        assert_eq!(first.ticks.len(), 3);
        assert_eq!(format_observation(&first), format_observation(&second));
        assert_eq!(
            first.ticks[0].player_view.sense_level(),
            SenseLevel::Untrained
        );
        assert_eq!(
            first.ticks[1].player_view.sense_level(),
            SenseLevel::LifeSense
        );
        assert_eq!(
            first.ticks[2].player_view.sense_level(),
            SenseLevel::Precise
        );
    }

    #[test]
    fn scenario_uses_embedded_content_and_per_observer_event_projection() {
        let scenario = run_fixed_scenario().unwrap();
        let ally = EntityId::from_raw(2);
        let enemy = EntityId::from_raw(3);

        assert_eq!(
            scenario.ticks[0].ally_view.entity(ally).unwrap().health(),
            HealthObservation::Exact {
                current_hp: 65,
                maximum_hp: 80
            }
        );
        assert_eq!(scenario.ticks[0].player_events[0].amount(), None);
        assert_eq!(scenario.ticks[0].ally_events[0].amount(), Some(25));
        assert_eq!(scenario.ticks[0].ally_events[1].amount(), None);
        assert_eq!(
            scenario.ticks[2].player_events[0].kind(),
            PerceivedEventKind::Damaged
        );
        assert_eq!(scenario.ticks[2].player_events[0].target(), enemy);
        assert_eq!(scenario.ticks[2].player_events[0].amount(), Some(15));

        let output = format_observation(&scenario);
        assert!(output.contains("amount=非公開"));
        assert!(output.contains("amount=15"));
    }

    #[test]
    fn combat_scenario_uses_core_cast_and_effect_ticks() {
        let first = run_combat_scenario_with_internal(false).unwrap();
        let second = run_combat_scenario_with_internal(false).unwrap();
        assert_eq!(first, second);
        assert!(
            first.contains(
                "tick=1 cast_started actor=1 target=2 skill=al_heal rank=1 completes_at=1"
            )
        );
        assert!(first.contains("tick=1 cast_completed actor=1 target=2 skill=al_heal rank=1"));
        assert!(
            first.contains("effect=heal target=2 hp=40->52 requested=12 effective=12 overheal=0")
        );
        assert!(first.contains("effect=damage target=4 requested=28 effective=28"));
        assert!(first.contains("enemy_target enemy=4 target=Some(2)"));
        assert!(first.contains("enemy_target enemy=5 target=Some(3)"));
        assert!(first.contains(
            "final tick=46 player_mp=82/156 ally_hp=47/100 enemy_one_hp=72/100 enemy_two_hp=100/100"
        ));
        assert!(!first.contains("internal_threat"));
    }

    #[test]
    fn combat_internal_adds_deterministic_per_enemy_threat_tables() {
        let first = run_combat_scenario_with_internal(true).unwrap();
        let second = run_combat_scenario_with_internal(true).unwrap();
        assert_eq!(first, second);
        assert!(first.contains("internal_threat enemy=4 table=[1:29,2:51]"));
        assert!(first.contains("internal_threat enemy=5 table=[3:1]"));
    }

    #[test]
    fn combat_report_fixture_is_deterministic_and_hides_active_details() {
        let first = run_combat_report_scenario().unwrap();
        let second = run_combat_report_scenario().unwrap();

        assert_eq!(first, second);
        assert!(first.contains("active elapsed_ticks=0 details_available=false"));
        assert!(!first.contains("active elapsed_ticks=0 details_available=false hp="));
        assert!(!first.contains("active elapsed_ticks=0 details_available=false mp="));
        assert!(first.contains("knocked_out actor=2"));
        assert!(first.contains("revived source=1 target=2"));
        assert!(first.contains("report outcome=Retreat"));
        assert!(first.contains("actor id=1 damage=0 healing=0 overheal=0 shield=0 mp_spent=30"));
        assert!(first.contains(
            "actor id=2 damage=0 healing=0 overheal=0 shield=0 mp_spent=0 mp_restored=10 ko=1"
        ));
        assert!(first.contains("actor id=5 "));
    }
}
