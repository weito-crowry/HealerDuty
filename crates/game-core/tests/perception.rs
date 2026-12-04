use healer_duty_core::{
    ContentPack, DiagnosticCommand, Faction, Health, HealthCondition, HealthObservation,
    LineOfSightResults, Mana, ObservationTier, PerceivedEventKind, PerceptionAxis, PerceptionError,
    SenseLevel, Simulation, SimulationEvent, StatusClassification, TrainingCommand, WorldPosition,
};

fn create_world() -> (
    Simulation,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
) {
    let mut simulation = Simulation::new_practice();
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
    let mut simulation = Simulation::new_practice();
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
fn mana_tier_is_independent_per_observer_and_distinguishes_zero_from_hidden() {
    let mut simulation = Simulation::new_practice();
    let first = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let second = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let empty_mana = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(0, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let partial_mana = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(41, 80),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();

    simulation
        .set_observation_tier(first, PerceptionAxis::Mana, ObservationTier::Basic)
        .unwrap();
    simulation
        .set_sense_level(first, SenseLevel::Precise)
        .unwrap();

    let first_view = simulation.perception_view(first).unwrap();
    let second_view = simulation.perception_view(second).unwrap();
    assert_eq!(
        first_view.entity(empty_mana).unwrap().mana_percentage(),
        Some(0)
    );
    assert_eq!(
        first_view.entity(partial_mana).unwrap().mana_percentage(),
        Some(51)
    );
    assert_eq!(first_view.entity(empty_mana).unwrap().mana(), None);
    assert_eq!(
        second_view.entity(empty_mana).unwrap().mana_percentage(),
        None
    );
    assert_eq!(
        second_view
            .entity(second)
            .unwrap()
            .mana()
            .unwrap()
            .current_mp(),
        100
    );
}

#[test]
fn observer_perception_reset_and_despawn_restore_only_that_observers_defaults() {
    let (mut simulation, first, second, _) = create_world();
    simulation
        .set_sense_level(first, SenseLevel::Precise)
        .unwrap();
    for axis in [
        PerceptionAxis::Mana,
        PerceptionAxis::Statuses,
        PerceptionAxis::Threat,
        PerceptionAxis::Telegraph,
    ] {
        simulation
            .set_observation_tier(first, axis, ObservationTier::Precise)
            .unwrap();
    }

    simulation.reset_perception(first).unwrap();
    assert_eq!(simulation.sense_level(first), Ok(SenseLevel::Untrained));
    for axis in [
        PerceptionAxis::Mana,
        PerceptionAxis::Statuses,
        PerceptionAxis::Threat,
        PerceptionAxis::Telegraph,
    ] {
        assert_eq!(
            simulation.observation_tier(first, axis),
            Ok(ObservationTier::None)
        );
        assert_eq!(
            simulation.observation_tier(second, axis),
            Ok(ObservationTier::None)
        );
    }

    simulation
        .set_observation_tier(first, PerceptionAxis::Mana, ObservationTier::Basic)
        .unwrap();
    assert!(simulation.despawn_entity(first));
    assert_eq!(
        simulation.observation_tier(first, PerceptionAxis::Mana),
        Err(PerceptionError::UnknownObserver(first))
    );
    assert_eq!(
        simulation.observation_tier(second, PerceptionAxis::Mana),
        Ok(ObservationTier::None)
    );
}

#[test]
fn every_non_hp_axis_advances_without_unlocking_another_axis() {
    let mut simulation = Simulation::new_practice();
    let observer = simulation.spawn_entity(Health::new(100, 100)).unwrap();
    let axes = [
        PerceptionAxis::Mana,
        PerceptionAxis::Statuses,
        PerceptionAxis::Threat,
        PerceptionAxis::Telegraph,
    ];

    for axis in axes {
        assert_eq!(
            simulation.advance_observation_tier(observer, axis),
            Ok(ObservationTier::Basic)
        );
        for other in axes.into_iter().filter(|other| *other != axis) {
            assert_eq!(
                simulation.observation_tier(observer, other),
                Ok(ObservationTier::None)
            );
        }
        assert_eq!(
            simulation.advance_observation_tier(observer, axis),
            Ok(ObservationTier::Precise)
        );
        assert_eq!(
            simulation.advance_observation_tier(observer, axis),
            Ok(ObservationTier::Precise)
        );
        simulation
            .set_observation_tier(observer, axis, ObservationTier::None)
            .unwrap();
    }
}

#[test]
fn content_commands_can_be_applied_without_unlocking_perception() {
    let mut simulation = Simulation::new_practice();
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
    let mut simulation = Simulation::new_practice();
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

#[test]
fn status_details_are_self_only_and_do_not_follow_hp_sense_tiers() {
    let mut simulation = Simulation::new_practice();
    let observer = simulation.spawn_entity(Health::new(90, 100)).unwrap();
    let source = simulation.spawn_entity(Health::new(100, 100)).unwrap();
    let target = simulation.spawn_entity(Health::new(40, 100)).unwrap();
    let content = ContentPack::embedded_demo().unwrap();
    let result = simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[
                TrainingCommand::ApplyStatus {
                    source,
                    target,
                    status_id: "poison".to_owned(),
                },
                TrainingCommand::ApplyStatus {
                    source,
                    target,
                    status_id: "barrier".to_owned(),
                },
            ],
            &LineOfSightResults::new(),
        )
        .unwrap();

    // Exact internal status/effect data stays separate from observer projection.
    assert_eq!(result.internal_effects().len(), 2);
    let untrained = simulation.perception_view(observer).unwrap();
    assert!(untrained.entity(target).unwrap().has_statuses());
    assert!(untrained.self_statuses().is_empty());
    assert_eq!(
        untrained.entity(target).unwrap().health(),
        HealthObservation::Qualitative(HealthCondition::Wounded)
    );

    let self_view = simulation.perception_view(target).unwrap();
    assert_eq!(self_view.self_statuses().len(), 2);
    assert_eq!(self_view.self_statuses()[0].id(), "barrier");
    assert_eq!(self_view.self_statuses()[0].remaining_shield(), Some(60));
    assert_eq!(
        self_view.self_statuses()[1].classification(),
        StatusClassification::Harmful
    );
    assert_eq!(self_view.self_statuses()[1].remaining_ticks(), 100);

    simulation
        .set_sense_level(observer, SenseLevel::Precise)
        .unwrap();
    let precise = simulation.perception_view(observer).unwrap();
    assert!(precise.entity(target).unwrap().has_statuses());
    assert!(precise.self_statuses().is_empty());
    assert_eq!(
        precise.entity(target).unwrap().health(),
        HealthObservation::Exact {
            current_hp: 40,
            maximum_hp: 100,
        }
    );
}
