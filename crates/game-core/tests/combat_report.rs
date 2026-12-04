use healer_duty_core::{
    CombatOutcome, CombatRequest, CombatSessionError, ContentPack, EntityId, Faction, Health,
    LineOfSightResults, Mana, Simulation, TrainingCommand, WorldPosition,
};

fn spawn(
    simulation: &mut Simulation,
    faction: Faction,
    hp: u32,
    max_hp: u32,
    mp: u32,
    max_mp: u32,
) -> healer_duty_core::EntityId {
    simulation
        .spawn_entity_with_state(
            Health::new(hp, max_hp),
            Mana::new(mp, max_mp),
            faction,
            WorldPosition::ZERO,
        )
        .unwrap()
}

fn los(pairs: &[(healer_duty_core::EntityId, healer_duty_core::EntityId)]) -> LineOfSightResults {
    let mut result = LineOfSightResults::new();
    for &(source, target) in pairs {
        result.clear(source, target);
    }
    result
}

#[test]
fn report_is_private_until_multi_enemy_victory_and_counts_training_once() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let striker = spawn(&mut simulation, Faction::Ally, 100, 100, 100, 100);
    let first = spawn(&mut simulation, Faction::Enemy, 100, 100, 100, 100);
    let second = spawn(&mut simulation, Faction::Enemy, 100, 100, 100, 100);
    simulation
        .start_combat_session(&[striker], &[first, second])
        .unwrap();

    assert!(simulation.combat_report().is_none());
    assert_eq!(
        simulation.combat_session_summary().unwrap().elapsed_ticks(),
        0
    );

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[healer_duty_core::DiagnosticCommand::Damage {
                target: first,
                amount: 7,
            }],
            &[
                TrainingCommand::Damage {
                    source: striker,
                    target: first,
                    amount: 100,
                },
                TrainingCommand::Damage {
                    source: striker,
                    target: second,
                    amount: 50,
                },
            ],
            &los(&[]),
        )
        .unwrap();
    assert!(simulation.combat_report().is_none());
    assert_eq!(
        simulation.combat_session_summary().unwrap().elapsed_ticks(),
        1
    );

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: striker,
                target: second,
                amount: 100,
            }],
            &los(&[]),
        )
        .unwrap();

    let report = simulation.combat_report().unwrap();
    assert_eq!(report.outcome(), CombatOutcome::Victory);
    assert_eq!(report.started_at_tick(), 0);
    assert_eq!(report.ended_at_tick(), 2);
    assert_eq!(report.duration_ticks(), 2);
    assert_eq!(report.duration_seconds(), 0.1);
    assert_eq!(report.actor_reports().count(), 3);
    assert_eq!(
        report.actor_report(striker).unwrap().faction(),
        Faction::Ally
    );
    assert_eq!(
        report.actor_report(first).unwrap().faction(),
        Faction::Enemy
    );
    assert_eq!(report.actor_report(striker).unwrap().damage_dealt(), 193);
    assert_eq!(
        report.actor_report(striker).unwrap().healing_efficiency(),
        0.0
    );
    assert!(simulation.combat_session_summary().is_none());

    let frozen = report.clone();
    let third = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: striker,
                target: third,
                amount: 20,
            }],
            &los(&[]),
        )
        .unwrap();
    assert_eq!(simulation.combat_report().unwrap(), &frozen);
}

#[test]
fn session_start_validates_rosters_and_allows_only_one_active_session() {
    let mut simulation = Simulation::new();
    let ally = spawn(&mut simulation, Faction::Ally, 100, 100, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);

    assert_eq!(
        simulation.start_combat_session(&[], &[enemy]),
        Err(CombatSessionError::EmptyRoster)
    );
    assert_eq!(
        simulation.start_combat_session(&[ally], &[EntityId::from_raw(999)]),
        Err(CombatSessionError::UnknownActor(EntityId::from_raw(999)))
    );
    assert_eq!(
        simulation.start_combat_session(&[ally], &[ally]),
        Err(CombatSessionError::DuplicateActor(ally))
    );
    assert_eq!(
        simulation.start_combat_session(&[enemy], &[ally]),
        Err(CombatSessionError::WrongFaction(enemy))
    );
    assert!(simulation.start_combat_session(&[ally], &[enemy]).is_ok());
    assert_eq!(
        simulation.start_combat_session(&[ally], &[enemy]),
        Err(CombatSessionError::AlreadyActive)
    );
}

#[test]
fn interrupted_cast_does_not_add_mana_spent_to_report() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let caster = spawn(&mut simulation, Faction::Ally, 100, 100, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);
    let spare_enemy = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);
    simulation
        .start_combat_session(&[caster], &[enemy, spare_enemy])
        .unwrap();
    let visibility = los(&[(caster, enemy)]);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(caster, enemy, "magic_bolt")],
            &visibility,
        )
        .unwrap();
    assert_eq!(simulation.combat_status(caster).unwrap().current_mp(), 100);
    simulation
        .commit_space_positions(&[(caster, WorldPosition::try_new(0.2, 0.0, 0.0).unwrap())])
        .unwrap();
    let interrupted = simulation
        .advance_combat_tick(&content, &[], &visibility)
        .unwrap();
    assert!(interrupted.combat_events().iter().any(|event| matches!(
        event,
        healer_duty_core::CombatEvent::CastCancelled {
            actor,
            skill_id,
            reason: healer_duty_core::CastCancelReason::Movement,
            ..
        } if *actor == caster && skill_id == "magic_bolt"
    )));
    assert_eq!(simulation.combat_status(caster).unwrap().current_mp(), 100);

    simulation.request_combat_retreat();
    simulation
        .advance_combat_tick(&content, &[], &visibility)
        .unwrap();
    let report = simulation.combat_report().unwrap();
    assert_eq!(report.actor_report(caster).unwrap().mana_spent(), 0);
    assert_eq!(report.actor_report(caster).unwrap().damage_dealt(), 0);
}

#[test]
fn outcome_priority_covers_simultaneous_ko_retreat_despawn_and_reset() {
    let content = ContentPack::embedded_demo().unwrap();

    let mut simultaneous = Simulation::new();
    let ally = spawn(&mut simultaneous, Faction::Ally, 10, 10, 0, 0);
    let enemy = spawn(&mut simultaneous, Faction::Enemy, 10, 10, 0, 0);
    simultaneous
        .start_combat_session(&[ally], &[enemy])
        .unwrap();
    assert!(simultaneous.request_combat_retreat());
    simultaneous
        .advance_diagnostic_tick(&[
            healer_duty_core::DiagnosticCommand::Damage {
                target: ally,
                amount: 10,
            },
            healer_duty_core::DiagnosticCommand::Damage {
                target: enemy,
                amount: 10,
            },
        ])
        .unwrap();
    assert_eq!(
        simultaneous.combat_report().unwrap().outcome(),
        CombatOutcome::Defeat
    );
    assert_eq!(
        simultaneous
            .combat_report()
            .unwrap()
            .actor_report(ally)
            .unwrap()
            .knockouts(),
        0
    );

    let mut retreat = Simulation::new();
    let ally = spawn(&mut retreat, Faction::Ally, 10, 10, 0, 0);
    let enemy = spawn(&mut retreat, Faction::Enemy, 10, 10, 0, 0);
    retreat.start_combat_session(&[ally], &[enemy]).unwrap();
    assert!(retreat.request_combat_retreat());
    retreat
        .advance_combat_tick(&content, &[], &los(&[]))
        .unwrap();
    assert_eq!(
        retreat.combat_report().unwrap().outcome(),
        CombatOutcome::Retreat
    );

    let mut interrupted = Simulation::new();
    let ally = spawn(&mut interrupted, Faction::Ally, 10, 10, 0, 0);
    let enemy = spawn(&mut interrupted, Faction::Enemy, 10, 10, 0, 0);
    interrupted.start_combat_session(&[ally], &[enemy]).unwrap();
    assert!(interrupted.despawn_entity(enemy));
    interrupted
        .advance_combat_tick(&content, &[], &los(&[]))
        .unwrap();
    assert_eq!(
        interrupted.combat_report().unwrap().outcome(),
        CombatOutcome::Interrupted
    );
    let replacement_enemy = spawn(&mut interrupted, Faction::Enemy, 10, 10, 0, 0);
    interrupted
        .start_combat_session(&[ally], &[replacement_enemy])
        .unwrap();
    assert!(interrupted.combat_report().is_none());
    interrupted.set_practice_access(true, &content);
    interrupted.reset_training_state();
    assert!(interrupted.combat_report().is_none());
}

#[test]
fn report_attributes_shields_healing_overheal_status_cleanse_and_mana() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let healer = spawn(&mut simulation, Faction::Ally, 100, 100, 20, 100);
    let cleanser = spawn(&mut simulation, Faction::Ally, 100, 100, 100, 100);
    let patient = spawn(&mut simulation, Faction::Ally, 95, 100, 0, 0);
    let shield_a = spawn(&mut simulation, Faction::Ally, 100, 100, 0, 0);
    let shield_b = spawn(&mut simulation, Faction::Ally, 100, 100, 0, 0);
    let enemy_a = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);
    let enemy_b = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);
    simulation
        .start_combat_session(
            &[healer, cleanser, patient, shield_a, shield_b],
            &[enemy_a, enemy_b],
        )
        .unwrap();
    let visibility = los(&[(healer, patient), (cleanser, patient), (healer, healer)]);

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[
                CombatRequest::use_skill(healer, patient, "quick_heal"),
                CombatRequest::use_skill(cleanser, patient, "cleanse"),
            ],
            &[],
            &[
                TrainingCommand::ApplyStatus {
                    source: shield_a,
                    target: patient,
                    status_id: "barrier".into(),
                },
                TrainingCommand::ApplyStatus {
                    source: shield_b,
                    target: patient,
                    status_id: "barrier".into(),
                },
                TrainingCommand::ApplyStatus {
                    source: healer,
                    target: patient,
                    status_id: "regeneration".into(),
                },
                TrainingCommand::ApplyStatus {
                    source: enemy_b,
                    target: patient,
                    status_id: "poison".into(),
                },
                TrainingCommand::Damage {
                    source: enemy_a,
                    target: patient,
                    amount: 80,
                },
            ],
            &visibility,
        )
        .unwrap();

    for _ in 0..20 {
        simulation
            .advance_combat_tick(&content, &[], &visibility)
            .unwrap();
    }
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(healer, healer, "meditation")],
            &visibility,
        )
        .unwrap();
    simulation.request_combat_retreat();
    simulation
        .advance_combat_tick(&content, &[], &visibility)
        .unwrap();

    let report = simulation.combat_report().unwrap();
    let healer_report = report.actor_report(healer).unwrap();
    assert_eq!(healer_report.healing_effective(), 5);
    assert_eq!(healer_report.overheal(), 15);
    assert!((healer_report.healing_efficiency() - 0.25).abs() < 1e-12);
    assert_eq!(healer_report.mana_spent(), 12);
    assert_eq!(healer_report.mana_restored(), 30);
    assert_eq!(healer_report.beneficial_status_applications(), 1);
    assert_eq!(
        report
            .actor_report(cleanser)
            .unwrap()
            .cleansed_status_count(),
        1
    );
    assert_eq!(report.actor_report(shield_a).unwrap().shield_absorbed(), 60);
    assert_eq!(report.actor_report(shield_b).unwrap().shield_absorbed(), 20);
    assert_eq!(report.actor_report(enemy_a).unwrap().damage_dealt(), 0);
    assert_eq!(
        report
            .actor_report(enemy_a)
            .unwrap()
            .beneficial_status_applications(),
        0
    );
    assert_eq!(report.outcome(), CombatOutcome::Retreat);
}

#[test]
fn revive_and_knockout_metrics_use_the_actor_who_caused_each_event() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let reviver = spawn(&mut simulation, Faction::Ally, 100, 100, 100, 100);
    let fallen = spawn(&mut simulation, Faction::Ally, 100, 100, 0, 100);
    let enemy_a = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);
    let enemy_b = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);
    simulation
        .start_combat_session(&[reviver, fallen], &[enemy_a, enemy_b])
        .unwrap();
    let visibility = los(&[(reviver, fallen)]);
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: enemy_a,
                target: fallen,
                amount: 100,
            }],
            &visibility,
        )
        .unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(reviver, fallen, "resurrection")],
            &visibility,
        )
        .unwrap();
    for _ in 0..60 {
        simulation
            .advance_combat_tick(&content, &[], &visibility)
            .unwrap();
    }
    assert_eq!(simulation.world().entity(fallen).unwrap().current_hp(), 30);
    simulation.request_combat_retreat();
    simulation
        .advance_combat_tick(&content, &[], &visibility)
        .unwrap();

    let report = simulation.combat_report().unwrap();
    assert_eq!(report.actor_report(reviver).unwrap().revives(), 1);
    assert_eq!(report.actor_report(reviver).unwrap().mana_spent(), 30);
    assert_eq!(report.actor_report(fallen).unwrap().knockouts(), 1);
    assert_eq!(report.actor_report(fallen).unwrap().mana_restored(), 10);
    assert_eq!(report.outcome(), CombatOutcome::Retreat);
}

#[test]
fn residual_hot_stays_in_world_and_is_counted_by_the_next_session() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let healer = spawn(&mut simulation, Faction::Ally, 100, 100, 100, 100);
    let patient = spawn(&mut simulation, Faction::Ally, 95, 100, 0, 0);
    let first_enemy = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);
    simulation
        .start_combat_session(&[healer, patient], &[first_enemy])
        .unwrap();

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[
                TrainingCommand::ApplyStatus {
                    source: healer,
                    target: patient,
                    status_id: "regeneration".into(),
                },
                TrainingCommand::Damage {
                    source: healer,
                    target: first_enemy,
                    amount: 100,
                },
            ],
            &los(&[]),
        )
        .unwrap();
    assert_eq!(
        simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Victory
    );

    let second_enemy = spawn(&mut simulation, Faction::Enemy, 100, 100, 0, 0);
    simulation
        .start_combat_session(&[healer, patient], &[second_enemy])
        .unwrap();
    for _ in 0..20 {
        simulation
            .advance_combat_tick(&content, &[], &los(&[]))
            .unwrap();
    }
    simulation.request_combat_retreat();
    simulation
        .advance_combat_tick(&content, &[], &los(&[]))
        .unwrap();

    let healer_report = simulation
        .combat_report()
        .unwrap()
        .actor_report(healer)
        .unwrap();
    assert_eq!(healer_report.beneficial_status_applications(), 0);
    assert_eq!(healer_report.healing_effective(), 5);
    assert_eq!(healer_report.overheal(), 0);
}
