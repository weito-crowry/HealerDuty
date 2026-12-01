use healer_duty_core::{Command, Health, Simulation, SimulationEvent, TickResult};

fn main() {
    println!("HealerDuty Phase 1B/C core診断（正式なPhase 1F CLIではありません）");
    for result in run_diagnostic_scenario() {
        let snapshot = result.snapshot();
        println!("tick={}", snapshot.tick());
        for entity in snapshot.entities() {
            println!(
                "  entity={} HP={}/{}",
                entity.id().as_u64(),
                entity.current_hp(),
                entity.maximum_hp()
            );
        }
        for event in result.events() {
            match event {
                SimulationEvent::Damaged { target, amount } => {
                    println!("  event=damage entity={} amount={amount}", target.as_u64())
                }
                SimulationEvent::Healed { target, amount } => {
                    println!("  event=heal entity={} amount={amount}", target.as_u64())
                }
            }
        }
        for rejection in result.rejections() {
            println!(
                "  拒否 command={} entity={} 理由={:?}",
                rejection.command_index(),
                rejection.target().as_u64(),
                rejection.reason()
            );
        }
    }
}

fn run_diagnostic_scenario() -> Vec<TickResult> {
    let mut simulation = Simulation::new();
    let tank = simulation
        .spawn_entity(Health::new(70, 100))
        .expect("the diagnostic entity ID range should be available");
    let ally = simulation
        .spawn_entity(Health::new(50, 80))
        .expect("the diagnostic entity ID range should be available");

    vec![
        simulation
            .advance_fixed_tick(&[Command::Damage {
                target: tank,
                amount: 22,
            }])
            .expect("the diagnostic tick counter should be available"),
        simulation
            .advance_fixed_tick(&[
                Command::Heal {
                    target: tank,
                    amount: 12,
                },
                Command::Damage {
                    target: ally,
                    amount: 15,
                },
            ])
            .expect("the diagnostic tick counter should be available"),
        simulation
            .advance_fixed_tick(&[Command::Heal {
                target: tank,
                amount: 80,
            }])
            .expect("the diagnostic tick counter should be available"),
        simulation
            .advance_fixed_tick(&[])
            .expect("the diagnostic tick counter should be available"),
    ]
}

#[cfg(test)]
mod tests {
    use super::run_diagnostic_scenario;
    use healer_duty_core::SimulationEvent;

    #[test]
    fn diagnostic_scenario_is_repeatable_and_updates_multiple_entities() {
        let first = run_diagnostic_scenario();
        let second = run_diagnostic_scenario();

        assert_eq!(first, second);
        assert_eq!(first.len(), 4);
        assert_eq!(first[0].snapshot().tick(), 1);
        assert_eq!(first[0].snapshot().entities()[0].current_hp(), 48);
        assert_eq!(first[1].snapshot().entities()[0].current_hp(), 60);
        assert_eq!(first[1].snapshot().entities()[1].current_hp(), 35);
        assert_eq!(first[2].snapshot().entities()[0].current_hp(), 100);
        assert_eq!(first[3].snapshot().tick(), 4);
        assert_eq!(
            first[1].events(),
            &[
                SimulationEvent::Healed {
                    target: first[1].snapshot().entities()[0].id(),
                    amount: 12,
                },
                SimulationEvent::Damaged {
                    target: first[1].snapshot().entities()[1].id(),
                    amount: 15,
                },
            ]
        );
    }
}
