use healer_duty_core::{
    DiagnosticCommand, EntityId, Health, RejectionReason, Simulation, SimulationEvent,
};

#[test]
fn diagnostic_tick_keeps_order_and_records_requested_and_effective_amounts() {
    let mut simulation = Simulation::new();
    let first = simulation.spawn_entity(Health::new(10, 100)).unwrap();
    let second = simulation.spawn_entity(Health::new(20, 30)).unwrap();

    let result = simulation
        .advance_diagnostic_tick(&[
            DiagnosticCommand::Damage {
                target: first,
                amount: u32::MAX,
            },
            DiagnosticCommand::Heal {
                target: second,
                amount: 20,
            },
            DiagnosticCommand::Damage {
                target: EntityId::from_raw(99),
                amount: 5,
            },
            DiagnosticCommand::Heal {
                target: first,
                amount: 0,
            },
            DiagnosticCommand::Heal {
                target: second,
                amount: 10,
            },
        ])
        .unwrap();

    assert_eq!(result.snapshot().tick(), 1);
    assert_eq!(result.snapshot().entities()[0].current_hp(), 0);
    assert_eq!(result.snapshot().entities()[1].current_hp(), 30);
    assert_eq!(
        result.events(),
        &[
            SimulationEvent::Damaged {
                target: first,
                requested: u32::MAX,
                effective: 10
            },
            SimulationEvent::Healed {
                target: second,
                hp_before: 20,
                hp_after: 30,
                requested: 20,
                effective: 10,
                overheal: 10,
            },
        ]
    );
    assert_eq!(result.rejections().len(), 2);
    assert_eq!(result.rejections()[0].command_index(), 2);
    assert_eq!(
        result.rejections()[0].reason(),
        RejectionReason::UnknownEntity
    );
    assert_eq!(result.rejections()[1].command_index(), 3);
    assert_eq!(result.rejections()[1].reason(), RejectionReason::ZeroAmount);
}

#[test]
fn diagnostic_commands_preserve_input_order_and_ordinary_heal_does_not_revive() {
    fn final_hp(commands: [DiagnosticCommand; 2]) -> u32 {
        let mut simulation = Simulation::new();
        let target = simulation.spawn_entity(Health::new(10, 100)).unwrap();
        let commands = commands.map(|command| match command {
            DiagnosticCommand::Damage { amount, .. } => {
                DiagnosticCommand::Damage { target, amount }
            }
            DiagnosticCommand::Heal { amount, .. } => DiagnosticCommand::Heal { target, amount },
        });
        simulation
            .advance_diagnostic_tick(&commands)
            .unwrap()
            .snapshot()
            .entities()[0]
            .current_hp()
    }

    assert_eq!(
        final_hp([
            DiagnosticCommand::Damage {
                target: EntityId::from_raw(0),
                amount: 20
            },
            DiagnosticCommand::Heal {
                target: EntityId::from_raw(0),
                amount: 15
            },
        ]),
        0
    );
    assert_eq!(
        final_hp([
            DiagnosticCommand::Heal {
                target: EntityId::from_raw(0),
                amount: 15
            },
            DiagnosticCommand::Damage {
                target: EntityId::from_raw(0),
                amount: 20
            },
        ]),
        5
    );
}

#[test]
fn commands_for_deleted_entities_are_rejected_without_blocking_later_commands() {
    let mut simulation = Simulation::new();
    let removed = simulation.spawn_entity(Health::new(40, 100)).unwrap();
    let active = simulation.spawn_entity(Health::new(20, 100)).unwrap();
    assert!(simulation.despawn_entity(removed));

    let result = simulation
        .advance_diagnostic_tick(&[
            DiagnosticCommand::Damage {
                target: removed,
                amount: 10,
            },
            DiagnosticCommand::Heal {
                target: active,
                amount: 5,
            },
        ])
        .unwrap();

    assert_eq!(result.snapshot().entities().len(), 1);
    assert_eq!(result.snapshot().entities()[0].id(), active);
    assert_eq!(result.snapshot().entities()[0].current_hp(), 25);
    assert_eq!(result.rejections().len(), 1);
    assert_eq!(result.rejections()[0].command_index(), 0);
    assert_eq!(result.rejections()[0].target(), removed);
    assert_eq!(
        result.rejections()[0].reason(),
        RejectionReason::UnknownEntity
    );
    assert_eq!(
        result.events(),
        &[SimulationEvent::Healed {
            target: active,
            hp_before: 20,
            hp_after: 25,
            requested: 5,
            effective: 5,
            overheal: 0,
        }]
    );
}

#[test]
fn empty_tick_and_repeated_diagnostic_sequences_are_deterministic() {
    fn run() -> Vec<healer_duty_core::TickResult> {
        let mut simulation = Simulation::new();
        let first = simulation.spawn_entity(Health::new(70, 100)).unwrap();
        let second = simulation.spawn_entity(Health::new(40, 60)).unwrap();
        vec![
            simulation.advance_diagnostic_tick(&[]).unwrap(),
            simulation
                .advance_diagnostic_tick(&[
                    DiagnosticCommand::Damage {
                        target: first,
                        amount: 15,
                    },
                    DiagnosticCommand::Heal {
                        target: second,
                        amount: 10,
                    },
                ])
                .unwrap(),
        ]
    }

    let first = run();
    let second = run();
    assert_eq!(first, second);
    assert_eq!(first[0].snapshot().tick(), 1);
    assert!(first[0].events().is_empty());
    assert_eq!(first[1].snapshot().tick(), 2);
}
