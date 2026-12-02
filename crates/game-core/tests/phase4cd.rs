use healer_duty_core::{
    AreaTargetShape, CastCancelReason, CombatEvent, CombatOutcome, CombatRequest, ContentPack,
    DiagnosticCommand, EntityId, Faction, Health, LineOfSightResults, Mana, Simulation,
    SimulationEvent, TrainingCommand, WorldPosition,
};

fn clear_los(ids: &[EntityId]) -> LineOfSightResults {
    let mut result = LineOfSightResults::new();
    for source in ids {
        for target in ids {
            if source != target {
                result.clear(*source, *target);
            }
        }
    }
    result
}

fn active_area_cast() -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    LineOfSightResults,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let target = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(300, 300),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    let los = clear_los(&[target, enemy]);
    simulation
        .start_combat_session(&[target], &[enemy])
        .unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(enemy, target, "enemy_sweep")],
            &los,
        )
        .unwrap();
    (content, simulation, target, enemy, los)
}

#[test]
fn hazard_area_cast_survives_original_target_ko_and_hits_other_clear_targets_once() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let first = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let second = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(300, 300),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    let ids = [first, second, enemy];
    let los = clear_los(&ids);
    simulation
        .start_combat_session(&[first, second], &[enemy])
        .unwrap();

    let started = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(enemy, first, "enemy_sweep")],
            &los,
        )
        .unwrap();
    assert!(started.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastStarted { actor, skill_id, .. }
            if *actor == enemy && skill_id == "enemy_sweep"
    )));
    assert_eq!(simulation.combat_status(enemy).unwrap().current_mp(), 100);
    let warning = simulation.telegraph_visuals();
    assert_eq!(warning.len(), 1);
    assert_eq!(warning[0].id().caster(), enemy);
    assert_eq!(warning[0].id().started_at_tick(), 1);
    assert_eq!(warning[0].center(), WorldPosition::ZERO);
    assert_eq!(
        warning[0].direction(),
        WorldPosition::try_new(1.0, 0.0, 0.0).unwrap()
    );
    assert_eq!(
        warning[0].shape(),
        AreaTargetShape::Cone {
            range_m: 5,
            half_angle_degrees: 40,
        }
    );

    simulation
        .advance_combat_tick_with_diagnostics(
            &content,
            &[],
            &[DiagnosticCommand::Damage {
                target: first,
                amount: 100,
            }],
            &los,
        )
        .unwrap();
    let mut impact = None;
    for _ in 0..19 {
        impact = Some(simulation.advance_combat_tick(&content, &[], &los).unwrap());
    }
    let impact = impact.unwrap();

    assert!(impact.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCompleted { actor, skill_id, .. }
            if *actor == enemy && skill_id == "enemy_sweep"
    )));
    assert!(impact.events().iter().any(|event| matches!(
        event,
        SimulationEvent::Damaged { target, requested: 24, effective: 24 }
            if *target == second
    )));
    assert_eq!(simulation.world().entity(second).unwrap().current_hp(), 76);
    assert_eq!(simulation.combat_status(enemy).unwrap().current_mp(), 90);
    assert!(simulation.telegraph_visuals().is_empty());
    assert_eq!(
        simulation
            .combat_status(enemy)
            .unwrap()
            .cooldown_remaining_ticks("enemy_sweep"),
        80
    );
    assert_eq!(
        impact
            .internal_effects()
            .iter()
            .filter(|event| matches!(event, healer_duty_core::InternalEffectEvent::ManaSpent { actor, amount: 10 } if *actor == enemy))
            .count(),
        1
    );
    assert!(simulation.request_combat_retreat());
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    assert_eq!(
        simulation
            .combat_report()
            .unwrap()
            .actor_report(enemy)
            .unwrap()
            .damage_dealt(),
        24
    );
}

#[test]
fn hazard_area_cast_respects_impact_line_of_sight_for_each_target() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let visible = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let occluded = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let other_clear = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(4.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(300, 300),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .start_combat_session(&[visible, occluded, other_clear], &[enemy])
        .unwrap();
    let mut los = clear_los(&[visible, occluded, other_clear, enemy]);
    los.block(enemy, occluded);

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[CombatRequest::use_skill(enemy, visible, "enemy_sweep")],
            &[],
            &[TrainingCommand::ApplyStatus {
                source: visible,
                target: other_clear,
                status_id: "barrier".to_owned(),
            }],
            &los,
        )
        .unwrap();
    let mut impact = None;
    for _ in 1..21 {
        impact = Some(simulation.advance_combat_tick(&content, &[], &los).unwrap());
    }
    let impact = impact.unwrap();

    assert_eq!(simulation.world().entity(visible).unwrap().current_hp(), 76);
    assert_eq!(
        simulation.world().entity(occluded).unwrap().current_hp(),
        100
    );
    assert_eq!(
        simulation.world().entity(other_clear).unwrap().current_hp(),
        100
    );
    assert!(impact.events().iter().any(|event| matches!(
        event,
        SimulationEvent::Damaged { target, .. } if *target == visible
    )));
    assert!(!impact.events().iter().any(|event| matches!(
        event,
        SimulationEvent::Damaged { target, .. } if *target == occluded
    )));
    assert!(impact.events().iter().any(|event| matches!(
        event,
        SimulationEvent::Damaged { target, requested: 24, effective: 0 } if *target == other_clear
    )));
    assert!(impact.internal_effects().iter().any(|event| matches!(
        event,
        healer_duty_core::InternalEffectEvent::ShieldAbsorbed { target, amount: 24, .. }
            if *target == other_clear
    )));
    assert_eq!(simulation.threat_for_internal(visible, enemy), 25);

    assert!(simulation.request_combat_retreat());
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    let report = simulation.combat_report().unwrap();
    let enemy_report = report.actor_report(enemy).unwrap();
    assert_eq!(enemy_report.damage_dealt(), 24);
    assert_eq!(enemy_report.mana_spent(), 10);
}

#[test]
fn telegraph_keeps_cast_start_direction_when_original_target_moves_out() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let first = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let second = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(300, 300),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    let ids = [first, second, enemy];
    let los = clear_los(&ids);
    simulation
        .start_combat_session(&[first, second], &[enemy])
        .unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(enemy, first, "enemy_sweep")],
            &los,
        )
        .unwrap();

    simulation
        .commit_space_positions(&[(first, WorldPosition::try_new(0.0, 0.0, 2.0).unwrap())])
        .unwrap();
    assert_eq!(simulation.telegraph_visuals()[0].direction().x(), 1.0);
    let mut impact = None;
    for _ in 0..20 {
        impact = Some(simulation.advance_combat_tick(&content, &[], &los).unwrap());
    }
    let impact = impact.unwrap();
    assert!(impact.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCompleted { actor, skill_id, .. }
            if *actor == enemy && skill_id == "enemy_sweep"
    )));
    assert_eq!(simulation.world().entity(first).unwrap().current_hp(), 100);
    assert_eq!(simulation.world().entity(second).unwrap().current_hp(), 76);
    assert!(simulation.telegraph_visuals().is_empty());
}

#[test]
fn telegraph_disappears_when_manually_cancelled_and_reset_clears_state() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let target = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(300, 300),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    let ids = [target, enemy];
    let los = clear_los(&ids);
    simulation
        .start_combat_session(&[target], &[enemy])
        .unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(enemy, target, "enemy_sweep")],
            &los,
        )
        .unwrap();
    assert_eq!(simulation.telegraph_visuals().len(), 1);

    let cancelled = simulation
        .advance_combat_tick(&content, &[CombatRequest::cancel_cast(enemy)], &los)
        .unwrap();
    assert!(cancelled.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled { actor, skill_id, .. }
            if *actor == enemy && skill_id == "enemy_sweep"
    )));
    assert!(simulation.telegraph_visuals().is_empty());

    simulation.reset_training_state();
    simulation
        .start_combat_session(&[target], &[enemy])
        .unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(enemy, target, "enemy_sweep")],
            &los,
        )
        .unwrap();
    assert_eq!(simulation.telegraph_visuals().len(), 1);
    simulation.reset_training_state();
    assert!(simulation.telegraph_visuals().is_empty());
}

#[test]
fn telegraph_clears_when_caster_is_knocked_out_or_session_retreated() {
    let (content, mut knocked_out, _target, enemy, los) = active_area_cast();
    let result = knocked_out
        .advance_combat_tick_with_diagnostics(
            &content,
            &[],
            &[DiagnosticCommand::Damage {
                target: enemy,
                amount: 300,
            }],
            &los,
        )
        .unwrap();
    assert!(result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            actor,
            skill_id,
            reason: CastCancelReason::ActorDead,
            ..
        } if *actor == enemy && skill_id == "enemy_sweep"
    )));
    assert!(knocked_out.telegraph_visuals().is_empty());

    let (content, mut retreated, _target, _enemy, los) = active_area_cast();
    assert!(retreated.request_combat_retreat());
    assert!(retreated.telegraph_visuals().is_empty());
    retreated.advance_combat_tick(&content, &[], &los).unwrap();
    assert_eq!(
        retreated.combat_report().unwrap().outcome(),
        CombatOutcome::Retreat
    );
}
