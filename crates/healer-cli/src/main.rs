use std::{fmt::Write as _, process};

use healer_duty_core::{
    ContentPack, Health, HealthCondition, HealthObservation, PerceivedEvent, PerceivedEventKind,
    PerceptionView, SenseLevel, Simulation, SimulationEvent, TickResult,
};

fn main() {
    let internal = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => false,
        [flag] if flag == "--internal" => true,
        _ => {
            eprintln!("使い方: healer-duty-cli [--internal]");
            process::exit(2);
        }
    };

    let scenario = match run_fixed_scenario() {
        Ok(scenario) => scenario,
        Err(error) => {
            eprintln!("Phase 1F scenario error: {error}");
            process::exit(1);
        }
    };
    print!("{}", format_observation(&scenario));
    if internal {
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
        .spawn_entity(Health::new(75, 100))
        .map_err(|error| error.to_string())?;
    simulation
        .set_sense_level(ally, SenseLevel::LifeSense)
        .map_err(|error| error.to_string())?;

    let mut ticks = Vec::with_capacity(3);
    for index in 0..3 {
        let commands = [
            content
                .command_for("basic_heal", ally)
                .map_err(|error| error.to_string())?,
            content
                .command_for("practice_damage", enemy)
                .map_err(|error| error.to_string())?,
        ];
        let result = simulation
            .advance_fixed_tick(&commands)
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
                SimulationEvent::Damaged { target, amount } => {
                    let _ = writeln!(
                        output,
                        "  internal_event=damage entity={} amount={amount}",
                        target.as_u64()
                    );
                }
                SimulationEvent::Healed { target, amount } => {
                    let _ = writeln!(
                        output,
                        "  internal_event=heal entity={} amount={amount}",
                        target.as_u64()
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
    use super::{format_observation, run_fixed_scenario};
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
}
