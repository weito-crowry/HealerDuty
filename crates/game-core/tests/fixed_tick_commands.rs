use healer_duty_core::{Command, EntityId, Health, RejectionReason, Simulation, SimulationEvent};

#[test]
fn fixed_tick_applies_commands_in_input_order_and_reports_changes_and_rejections() {
    let mut simulation = Simulation::new();
    let first = simulation
        .spawn_entity(Health::new(10, 100))
        .expect("first entity should be created");
    let second = simulation
        .spawn_entity(Health::new(20, 30))
        .expect("second entity should be created");

    let result = simulation
        .advance_fixed_tick(&[
            Command::Damage {
                target: first,
                amount: u32::MAX,
            },
            Command::Heal {
                target: second,
                amount: 20,
            },
            Command::Damage {
                target: EntityId::from_raw(99),
                amount: 5,
            },
            Command::Heal {
                target: first,
                amount: 0,
            },
            Command::Heal {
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
                amount: 10,
            },
            SimulationEvent::Healed {
                target: second,
                amount: 10,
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
fn same_target_commands_follow_the_supplied_order() {
    fn final_hp(commands: [Command; 2]) -> u32 {
        let mut simulation = Simulation::new();
        let target = simulation
            .spawn_entity(Health::new(10, 100))
            .expect("target should be created");
        let commands = commands.map(|command| match command {
            Command::Damage { amount, .. } => Command::Damage { target, amount },
            Command::Heal { amount, .. } => Command::Heal { target, amount },
        });
        simulation
            .advance_fixed_tick(&commands)
            .unwrap()
            .snapshot()
            .entities()[0]
            .current_hp()
    }

    assert_eq!(
        final_hp([
            Command::Damage {
                target: EntityId::from_raw(0),
                amount: 20,
            },
            Command::Heal {
                target: EntityId::from_raw(0),
                amount: 15,
            },
        ]),
        15
    );
    assert_eq!(
        final_hp([
            Command::Heal {
                target: EntityId::from_raw(0),
                amount: 15,
            },
            Command::Damage {
                target: EntityId::from_raw(0),
                amount: 20,
            },
        ]),
        5
    );
}

#[test]
fn commands_for_deleted_entities_are_rejected_without_blocking_later_commands() {
    let mut simulation = Simulation::new();
    let removed = simulation
        .spawn_entity(Health::new(40, 100))
        .expect("removed entity should be created");
    let active = simulation
        .spawn_entity(Health::new(20, 100))
        .expect("active entity should be created");
    assert!(simulation.despawn_entity(removed));

    let result = simulation
        .advance_fixed_tick(&[
            Command::Damage {
                target: removed,
                amount: 10,
            },
            Command::Heal {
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
            amount: 5,
        }]
    );
}

#[test]
fn empty_tick_advances_and_repeated_command_sequences_are_deterministic() {
    fn run() -> Vec<healer_duty_core::TickResult> {
        let mut simulation = Simulation::new();
        let first = simulation
            .spawn_entity(Health::new(70, 100))
            .expect("first entity should be created");
        let second = simulation
            .spawn_entity(Health::new(40, 60))
            .expect("second entity should be created");

        vec![
            simulation.advance_fixed_tick(&[]).unwrap(),
            simulation
                .advance_fixed_tick(&[
                    Command::Damage {
                        target: first,
                        amount: 15,
                    },
                    Command::Heal {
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
