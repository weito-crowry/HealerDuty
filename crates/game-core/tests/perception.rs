use healer_duty_core::{
    DiagnosticCommand, Faction, Health, HealthCondition, HealthObservation, Mana,
    PerceivedEventKind, PerceptionError, SenseLevel, Simulation, SimulationEvent,
};

fn create_world() -> (
    Simulation,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
) {
    let mut simulation = Simulation::new();
    let first_observer = simulation.spawn_entity(Health::new(90, 100)).unwrap();
    let second_observer = simulation.spawn_entity(Health::new(40, 80)).unwrap();
    let target = simulation.spawn_entity(Health::new(1, 3)).unwrap();
    (simulation, first_observer, second_observer, target)
}

#[test]
fn observers_receive_only_their_own_unlocked_hp_detail() {
    let (mut simulation, first, second, target) = create_world();
    simulation
        .set_sense_level(first, SenseLevel::LifeSense)
        .unwrap();

    let first_view = simulation.perception_view(first).unwrap();
    let second_view = simulation.perception_view(second).unwrap();

    assert_eq!(first_view.sense_level(), SenseLevel::LifeSense);
    assert_eq!(
        first_view.entity(target).unwrap().health(),
        HealthObservation::Percentage {
            rounded_percent: 33
        }
    );
    assert_eq!(
        second_view.entity(target).unwrap().health(),
        HealthObservation::Qualitative(HealthCondition::Critical)
    );
    assert_eq!(
        second_view.entity(first).unwrap().health(),
        HealthObservation::Qualitative(HealthCondition::Healthy)
    );
}

#[test]
fn self_hp_is_exact_at_every_level_and_life_sense_rounds_to_nearest_percent() {
    let (mut simulation, observer, _, target) = create_world();
    let untrained = simulation.perception_view(observer).unwrap();
    assert_eq!(
        untrained.entity(observer).unwrap().health(),
        HealthObservation::Exact {
            current_hp: 90,
            maximum_hp: 100
        }
    );

    simulation
        .set_sense_level(observer, SenseLevel::LifeSense)
        .unwrap();
    assert_eq!(
        simulation
            .perception_view(observer)
            .unwrap()
            .entity(target)
            .unwrap()
            .health(),
        HealthObservation::Percentage {
            rounded_percent: 33
        }
    );
}

#[test]
fn sense_progression_stops_at_precise() {
    let (mut simulation, observer, _, _) = create_world();

    assert_eq!(
        simulation.advance_sense_level(observer).unwrap(),
        SenseLevel::LifeSense
    );
    assert_eq!(
        simulation.advance_sense_level(observer).unwrap(),
        SenseLevel::Precise
    );
    assert_eq!(
        simulation.advance_sense_level(observer).unwrap(),
        SenseLevel::Precise
    );
}

#[test]
fn unknown_observers_and_targets_are_returned_as_explicit_errors() {
    let (mut simulation, observer, _, target) = create_world();
    let unknown = healer_duty_core::EntityId::from_raw(999);

    assert_eq!(
        simulation.perception_view(unknown),
        Err(PerceptionError::UnknownObserver(unknown))
    );
    assert_eq!(
        simulation.set_sense_level(unknown, SenseLevel::Precise),
        Err(PerceptionError::UnknownObserver(unknown))
    );
    assert_eq!(
        simulation.perceive_entity(observer, unknown),
        Err(PerceptionError::UnknownTarget(unknown))
    );
    assert_eq!(
        simulation.project_events(
            observer,
            &[SimulationEvent::Healed {
                target: unknown,
                hp_before: 1,
                hp_after: 6,
                requested: 5,
                effective: 5,
                overheal: 0,
            }]
        ),
        Err(PerceptionError::UnknownTarget(unknown))
    );
    assert!(simulation.world().entity(target).is_some());
}

#[test]
fn zero_maximum_hp_has_defined_qualitative_and_percentage_observations() {
    let mut simulation = Simulation::new();
    let observer = simulation.spawn_entity(Health::new(10, 100)).unwrap();
    let target = simulation.spawn_entity(Health::new(1, 0)).unwrap();

    assert_eq!(
        simulation
            .perception_view(observer)
            .unwrap()
            .entity(target)
            .unwrap()
            .health(),
        HealthObservation::Qualitative(HealthCondition::Critical)
    );
    simulation
        .set_sense_level(observer, SenseLevel::LifeSense)
        .unwrap();
    assert_eq!(
        simulation
            .perception_view(observer)
            .unwrap()
            .entity(target)
            .unwrap()
            .health(),
        HealthObservation::Percentage { rounded_percent: 0 }
    );
}

#[test]
fn despawn_removes_observer_state_and_deleted_entities_from_views() {
    let (mut simulation, observer, second, target) = create_world();
    simulation
        .set_sense_level(observer, SenseLevel::Precise)
        .unwrap();

    assert!(simulation.despawn_entity(observer));
    assert_eq!(
        simulation.sense_level(observer),
        Err(PerceptionError::UnknownObserver(observer))
    );
    let view = simulation.perception_view(second).unwrap();
    assert!(view.entity(observer).is_none());

    assert!(simulation.despawn_entity(target));
    assert!(
        simulation
            .perception_view(second)
            .unwrap()
            .entity(target)
            .is_none()
    );
}

#[test]
fn projected_events_hide_other_entities_amounts_until_precision_is_unlocked() {
    let (mut simulation, observer, _, target) = create_world();
    let events = [
        SimulationEvent::Damaged {
            target,
            requested: 15,
            effective: 12,
        },
        SimulationEvent::Healed {
            target: observer,
            hp_before: 90,
            hp_after: 97,
            requested: 7,
            effective: 7,
            overheal: 0,
        },
    ];

    let untrained = simulation.project_events(observer, &events).unwrap();
    assert_eq!(untrained[0].amount(), None);
    assert_eq!(untrained[1].amount(), Some(7));
    assert_eq!(untrained[0].kind(), PerceivedEventKind::Damaged);

    simulation
        .set_sense_level(observer, SenseLevel::LifeSense)
        .unwrap();
    assert_eq!(
        simulation.project_events(observer, &events).unwrap()[0].amount(),
        None
    );

    simulation
        .set_sense_level(observer, SenseLevel::Precise)
        .unwrap();
    assert_eq!(
        simulation.project_events(observer, &events).unwrap()[0].amount(),
        Some(12)
    );
}

#[test]
fn precise_view_returns_current_and_maximum_hp() {
    let (mut simulation, observer, _, target) = create_world();
    simulation
        .set_sense_level(observer, SenseLevel::Precise)
        .unwrap();
    assert_eq!(
        simulation
            .perception_view(observer)
            .unwrap()
            .entity(target)
            .unwrap()
            .health(),
        HealthObservation::Exact {
            current_hp: 1,
            maximum_hp: 3
        }
    );
}

#[test]
fn content_commands_can_be_applied_without_unlocking_perception() {
    let mut simulation = Simulation::new();
    let observer = simulation.spawn_entity(Health::new(50, 100)).unwrap();
    let target = simulation.spawn_entity(Health::new(50, 100)).unwrap();
    let content = healer_duty_core::ContentPack::embedded_demo().unwrap();
    let heal = content
        .diagnostic_command_for("practice_heal", target)
        .unwrap();
    assert_eq!(heal, DiagnosticCommand::Heal { target, amount: 25 });
    simulation.advance_diagnostic_tick(&[heal]).unwrap();
    assert_eq!(
        simulation
            .perception_view(observer)
            .unwrap()
            .entity(target)
            .unwrap()
            .health(),
        HealthObservation::Qualitative(HealthCondition::Healthy)
    );
}

#[test]
fn own_mp_is_exact_but_other_mp_is_not_projected_and_alive_is_visible() {
    let mut simulation = Simulation::new();
    let self_id = simulation
        .spawn_entity_with_state(
            Health::new(50, 100),
            Mana::new(37, 100),
            Faction::Ally,
            healer_duty_core::WorldPosition::ZERO,
        )
        .unwrap();
    let ally = simulation
        .spawn_entity_with_state(
            Health::new(0, 100),
            Mana::new(4, 20),
            Faction::Ally,
            healer_duty_core::WorldPosition::ZERO,
        )
        .unwrap();
    let view = simulation.perception_view(self_id).unwrap();
    assert_eq!(
        view.entity(self_id).unwrap().mana().unwrap().current_mp(),
        37
    );
    assert_eq!(view.entity(ally).unwrap().mana(), None);
    assert!(!view.entity(ally).unwrap().is_alive());
}
