use std::{fmt::Write as _, process};

use healer_duty_core::{
    CombatEvent, CombatRequest, ContentPack, EntityId, Faction, Health, HealthCondition,
    HealthObservation, LineOfSightResults, Mana, PerceivedEvent, PerceivedEventKind,
    PerceptionView, SenseLevel, Simulation, SimulationEvent, TickResult, WorldPosition,
};

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let mode = match args.as_slice() {
        [] => "observer",
        [flag] if flag == "--internal" => "internal",
        [flag] if flag == "--combat" => "combat",
        [combat, internal] if combat == "--combat" && internal == "--internal" => "combat_internal",
        _ => {
            eprintln!("使い方: healer-duty-cli [--internal|--combat [--internal]]");
            process::exit(2);
        }
    };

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
    let mut simulation = Simulation::new();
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
                CombatRequest::use_skill(player, ally, "basic_heal"),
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
    let enemy_one_target = simulation.select_threat_target(enemy_one, Some(player));
    let enemy_two_target = simulation.select_threat_target(enemy_two, None);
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

fn format_combat_tick(output: &mut String, result: &TickResult) {
    for event in result.combat_events() {
        match event {
            CombatEvent::CastStarted {
                actor,
                target,
                skill_id,
                completes_at_tick,
            } => {
                let _ = writeln!(
                    output,
                    "tick={} cast_started actor={} target={} skill={} completes_at={completes_at_tick}",
                    result.snapshot().tick(),
                    actor.as_u64(),
                    target.as_u64(),
                    skill_id
                );
            }
            CombatEvent::CastCompleted {
                actor,
                target,
                skill_id,
            } => {
                let _ = writeln!(
                    output,
                    "tick={} cast_completed actor={} target={} skill={}",
                    result.snapshot().tick(),
                    actor.as_u64(),
                    target.as_u64(),
                    skill_id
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
    use super::{format_observation, run_combat_scenario_with_internal, run_fixed_scenario};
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
        assert!(first.contains("cast_started actor=1 target=2 skill=basic_heal completes_at=21"));
        assert!(first.contains("tick=21 cast_completed actor=1 target=2 skill=basic_heal"));
        assert!(
            first.contains("effect=heal target=2 hp=35->60 requested=25 effective=25 overheal=0")
        );
        assert!(first.contains("effect=damage target=4 requested=20 effective=20"));
        assert!(first.contains("enemy_target enemy=4 target=Some(2)"));
        assert!(first.contains("enemy_target enemy=5 target=Some(3)"));
        assert!(first.contains(
            "final tick=46 player_mp=87/100 ally_hp=60/100 enemy_one_hp=80/100 enemy_two_hp=100/100"
        ));
        assert!(!first.contains("internal_threat"));
    }

    #[test]
    fn combat_internal_adds_deterministic_per_enemy_threat_tables() {
        let first = run_combat_scenario_with_internal(true).unwrap();
        let second = run_combat_scenario_with_internal(true).unwrap();
        assert_eq!(first, second);
        assert!(first.contains("internal_threat enemy=4 table=[1:32,2:62]"));
        assert!(first.contains("internal_threat enemy=5 table=[3:1]"));
    }
}
