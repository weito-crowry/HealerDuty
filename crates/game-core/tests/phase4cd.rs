use healer_duty_core::{
    AreaTargetShape, CastCancelReason, CombatEvent, CombatOutcome, CombatRequest, ContentPack,
    DiagnosticCommand, EntityId, Faction, Health, LineOfSight, LineOfSightResults, Mana, NpcAction,
    NpcAiState, NpcAssignment, NpcMovementKind, NpcRole, NpcSpatialCandidate, NpcSpatialSnapshot,
    ObservationTier, PartyHuntingMode, PartyOrder, PartyOrderError, PerceptionAxis, Simulation,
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
    let mut simulation = Simulation::new_practice();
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

fn autonomous_party(
    positions: [WorldPosition; 5],
) -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    EntityId,
    EntityId,
    EntityId,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let mut spawn = |faction, health, mana, position| {
        simulation
            .spawn_entity_with_state(health, mana, faction, position)
            .unwrap()
    };
    let player = spawn(
        Faction::Ally,
        Health::new(100, 100),
        Mana::new(100, 100),
        positions[0],
    );
    let tank = spawn(
        Faction::Ally,
        Health::new(180, 180),
        Mana::new(100, 100),
        positions[1],
    );
    let melee = spawn(
        Faction::Ally,
        Health::new(110, 110),
        Mana::default(),
        positions[2],
    );
    let mage = spawn(
        Faction::Ally,
        Health::new(120, 120),
        Mana::new(100, 100),
        positions[3],
    );
    let enemy = spawn(
        Faction::Enemy,
        Health::new(750, 750),
        Mana::new(100, 100),
        positions[4],
    );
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
        .unwrap();
    (content, simulation, player, tank, melee, mage, enemy)
}

fn configured_party() -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    EntityId,
    EntityId,
    EntityId,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let melee = simulation
        .spawn_entity_with_state(
            Health::new(110, 110),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let mage = simulation
        .spawn_entity_with_state(
            Health::new(120, 120),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(4.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::try_new(12.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(player)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(player)),
        NpcAssignment::new(enemy, NpcRole::Enemy, None),
    ];
    simulation
        .configure_npc_roster(&content, &assignments)
        .unwrap();
    (content, simulation, player, tank, melee, mage, enemy)
}

fn action_for(simulation: &Simulation, actor: EntityId) -> NpcAction {
    simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == actor)
        .unwrap()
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
fn cone_includes_angle_and_range_edges_and_excludes_outside_targets() {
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
    let angle_edge = 40.0_f32.to_radians();
    let boundary = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(4.9 * angle_edge.cos(), 0.0, 4.9 * angle_edge.sin()).unwrap(),
        )
        .unwrap();
    let outside_angle = 40.3_f32.to_radians();
    let beyond_angle = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(4.9 * outside_angle.cos(), 0.0, 4.9 * outside_angle.sin())
                .unwrap(),
        )
        .unwrap();
    let beyond_range = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(5.1, 0.0, 0.0).unwrap(),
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
    let allies = [target, boundary, beyond_angle, beyond_range];
    let everyone = [target, boundary, beyond_angle, beyond_range, enemy];
    let los = clear_los(&everyone);
    simulation.start_combat_session(&allies, &[enemy]).unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(enemy, target, "enemy_sweep")],
            &los,
        )
        .unwrap();
    let mut impact = None;
    for _ in 0..20 {
        impact = Some(simulation.advance_combat_tick(&content, &[], &los).unwrap());
    }
    let impact = impact.unwrap();
    assert!(impact.events().iter().any(|event| matches!(
        event,
        SimulationEvent::Damaged { target: id, .. } if *id == boundary
    )));
    assert_eq!(simulation.world().entity(target).unwrap().current_hp(), 76);
    assert_eq!(
        simulation.world().entity(boundary).unwrap().current_hp(),
        76
    );
    assert_eq!(
        simulation
            .world()
            .entity(beyond_angle)
            .unwrap()
            .current_hp(),
        100
    );
    assert_eq!(
        simulation
            .world()
            .entity(beyond_range)
            .unwrap()
            .current_hp(),
        100
    );
}

#[test]
fn zero_distance_cone_direction_uses_core_facing_from_horizontal_motion() {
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
            WorldPosition::try_new(-1.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .commit_space_positions(&[(target, WorldPosition::ZERO), (enemy, WorldPosition::ZERO)])
        .unwrap();
    simulation
        .start_combat_session(&[target], &[enemy])
        .unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(enemy, target, "enemy_sweep")],
            &clear_los(&[target, enemy]),
        )
        .unwrap();
    let direction = simulation.telegraph_visuals()[0].direction();
    assert!(direction.x() > 0.99);
    assert!(direction.z().abs() < 0.01);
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
    let mut simulation = Simulation::new_practice();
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
fn telegraph_projection_always_keeps_shape_and_adds_timing_or_base_damage_by_tier() {
    let (content, mut simulation, target, enemy, los) = active_area_cast();
    let none = simulation.perceived_telegraphs(target, &content).unwrap();
    assert_eq!(none.len(), 1);
    assert_eq!(none[0].visual().id().caster(), enemy);
    assert_eq!(none[0].remaining_ticks(), None);
    assert_eq!(none[0].impact_tick(), None);
    assert_eq!(none[0].skill_name(), None);
    assert_eq!(none[0].base_damage(), None);

    simulation
        .set_observation_tier(target, PerceptionAxis::Telegraph, ObservationTier::Basic)
        .unwrap();
    let basic = simulation.perceived_telegraphs(target, &content).unwrap();
    let stable_id = basic[0].visual().id();
    assert_eq!(basic[0].remaining_ticks(), Some(20));
    assert_eq!(basic[0].impact_tick(), Some(21));
    assert_eq!(basic[0].skill_name(), None);
    assert_eq!(basic[0].base_damage(), None);

    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    let next = simulation.perceived_telegraphs(target, &content).unwrap();
    assert_eq!(next[0].visual().id(), stable_id);
    assert_eq!(next[0].remaining_ticks(), Some(19));

    simulation
        .set_observation_tier(target, PerceptionAxis::Telegraph, ObservationTier::Precise)
        .unwrap();
    let precise = simulation.perceived_telegraphs(target, &content).unwrap();
    assert_eq!(precise[0].skill_name(), Some("enemy_sweep"));
    assert_eq!(precise[0].base_damage(), Some(24));

    simulation
        .advance_combat_tick(&content, &[CombatRequest::cancel_cast(enemy)], &los)
        .unwrap();
    assert!(
        simulation
            .perceived_telegraphs(target, &content)
            .unwrap()
            .is_empty()
    );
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

#[test]
fn melee_and_mage_fall_back_to_a_live_enemy_when_tank_is_ko_before_first_decision() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let mut spawn = |faction, health, mana, position| {
        simulation
            .spawn_entity_with_state(health, mana, faction, position)
            .unwrap()
    };
    let player = spawn(
        Faction::Ally,
        Health::new(100, 100),
        Mana::new(100, 100),
        WorldPosition::ZERO,
    );
    let tank = spawn(
        Faction::Ally,
        Health::new(180, 180),
        Mana::new(100, 100),
        WorldPosition::ZERO,
    );
    let melee = spawn(
        Faction::Ally,
        Health::new(110, 110),
        Mana::default(),
        WorldPosition::ZERO,
    );
    let mage = spawn(
        Faction::Ally,
        Health::new(120, 120),
        Mana::new(100, 100),
        WorldPosition::ZERO,
    );
    let enemy = spawn(
        Faction::Enemy,
        Health::new(750, 750),
        Mana::new(100, 100),
        WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
    );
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
        .unwrap();
    simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: tank,
            amount: 180,
        }])
        .unwrap();
    let los = clear_los(&[player, tank, melee, mage, enemy]);

    simulation
        .advance_autonomous_combat_tick(&content, &[], &los)
        .unwrap();
    let actions = simulation.npc_actions();
    assert_eq!(
        actions
            .iter()
            .find(|action| action.actor() == melee)
            .unwrap()
            .target(),
        Some(enemy)
    );
    assert_eq!(
        actions
            .iter()
            .find(|action| action.actor() == mage)
            .unwrap()
            .target(),
        Some(enemy)
    );
}

#[test]
fn a_mage_inside_attack_range_repositions_when_its_los_is_blocked() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let mut spawn = |faction, health, mana, position| {
        simulation
            .spawn_entity_with_state(health, mana, faction, position)
            .unwrap()
    };
    let player = spawn(
        Faction::Ally,
        Health::new(100, 100),
        Mana::new(100, 100),
        WorldPosition::ZERO,
    );
    let tank = spawn(
        Faction::Ally,
        Health::new(180, 180),
        Mana::new(100, 100),
        WorldPosition::ZERO,
    );
    let melee = spawn(
        Faction::Ally,
        Health::new(110, 110),
        Mana::default(),
        WorldPosition::ZERO,
    );
    let mage = spawn(
        Faction::Ally,
        Health::new(120, 120),
        Mana::new(100, 100),
        WorldPosition::ZERO,
    );
    let enemy = spawn(
        Faction::Enemy,
        Health::new(750, 750),
        Mana::new(100, 100),
        WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
    );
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
        .unwrap();
    let mut los = clear_los(&[player, tank, melee, mage, enemy]);
    los.block(mage, enemy);
    let destination = WorldPosition::try_new(1.0, 0.0, -8.0).unwrap();
    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        mage,
        enemy,
        vec![NpcSpatialCandidate::new(
            destination,
            true,
            8.0,
            LineOfSight::Clear,
        )],
    );

    simulation
        .advance_autonomous_combat_tick_with_spatial(&content, &[], &los, &spatial)
        .unwrap();
    let mage_action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == mage)
        .unwrap();
    assert_eq!(mage_action.movement().kind(), NpcMovementKind::Reposition);
    assert_eq!(mage_action.movement().destination(), Some(destination));
}

#[test]
fn role_positions_use_enemy_facing_and_mage_distance_band() {
    let (content, mut simulation, player, tank, melee, mage, enemy) = autonomous_party([
        WorldPosition::try_new(0.0, 0.0, 3.0).unwrap(),
        WorldPosition::try_new(0.0, 0.0, 5.0).unwrap(),
        WorldPosition::try_new(0.0, 0.0, 2.0).unwrap(),
        WorldPosition::try_new(0.0, 0.0, 1.0).unwrap(),
        WorldPosition::ZERO,
    ]);
    let los = clear_los(&[player, tank, melee, mage, enemy]);
    simulation
        .advance_autonomous_combat_tick(&content, &[], &los)
        .unwrap();
    let actions = simulation.npc_actions();
    let movement_for = |actor| {
        actions
            .iter()
            .find(|action| action.actor() == actor)
            .unwrap()
            .movement()
    };
    let tank_destination = movement_for(tank).destination().unwrap();
    let tank_distance = tank_destination.distance_to(WorldPosition::ZERO);
    let tank_forward_dot = tank_destination.z() as f64 / tank_distance;
    assert!(
        tank_distance <= 1.1,
        "tank destination {tank_destination:?}"
    );
    assert!(
        tank_forward_dot > 0.8,
        "tank should hold the enemy-facing front"
    );

    let melee_destination = movement_for(melee).destination().unwrap();
    let melee_distance = melee_destination.distance_to(WorldPosition::ZERO);
    let melee_forward_dot = melee_destination.z() as f64 / melee_distance;
    assert!(
        melee_distance <= 1.1,
        "melee destination {melee_destination:?}"
    );
    assert!(
        melee_forward_dot <= 0.1,
        "melee should use a side or rear lane"
    );

    let mage_destination = movement_for(mage).destination().unwrap();
    let mage_distance = mage_destination.distance_to(WorldPosition::ZERO);
    assert!((6.0..=10.0).contains(&mage_distance));
}

#[test]
fn an_enemy_focused_mage_attacks_inside_its_preferred_minimum_instead_of_kiting() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-8.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let mage = simulation
        .spawn_entity_with_state(
            Health::new(120, 120),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, mage],
            &[enemy],
            &[
                NpcAssignment::new(mage, NpcRole::Mage, Some(player)),
                NpcAssignment::new(enemy, NpcRole::Enemy, None),
            ],
        )
        .unwrap();
    let los = clear_los(&[player, mage, enemy]);
    let first = simulation
        .advance_autonomous_combat_tick(
            &content,
            &[CombatRequest::use_skill(mage, enemy, "magic_bolt")],
            &los,
        )
        .unwrap();
    assert!(first.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastStarted { actor, skill_id, .. }
            if *actor == mage && skill_id == "magic_bolt"
    )));
    for _ in 0..24 {
        simulation
            .advance_autonomous_combat_tick(&content, &[], &los)
            .unwrap();
    }
    assert_eq!(simulation.threat_target(enemy), Some(mage));
    let action = action_for(&simulation, mage);
    assert_eq!(action.target(), Some(enemy));
    assert_ne!(action.movement().kind(), NpcMovementKind::Reposition);
    assert_ne!(action.movement().kind(), NpcMovementKind::Approach);
}

#[test]
fn blocked_mage_with_no_reachable_candidate_waits_without_false_arrival() {
    let (content, mut simulation, player, tank, melee, mage, enemy) = autonomous_party([
        WorldPosition::ZERO,
        WorldPosition::ZERO,
        WorldPosition::ZERO,
        WorldPosition::ZERO,
        WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
    ]);
    let mut los = clear_los(&[player, tank, melee, mage, enemy]);
    los.block(mage, enemy);
    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        mage,
        enemy,
        vec![NpcSpatialCandidate::new(
            WorldPosition::try_new(1.0, 0.0, -8.0).unwrap(),
            false,
            0.0,
            LineOfSight::Clear,
        )],
    );
    simulation
        .advance_autonomous_combat_tick_with_spatial(&content, &[], &los, &spatial)
        .unwrap();
    let mage_action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == mage)
        .unwrap();
    assert_eq!(mage_action.state(), NpcAiState::Wait);
    assert_eq!(mage_action.movement().kind(), NpcMovementKind::Stop);
    assert!(mage_action.reason().contains("到達可能"));
}

#[test]
fn enemy_uses_cone_warning_npc_evades_cancels_cast_and_resumes_attack() {
    let (content, mut simulation, player, tank, melee, mage, enemy) = autonomous_party([
        WorldPosition::try_new(3.0, 0.0, -1.0).unwrap(),
        WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        WorldPosition::try_new(3.0, 0.0, 1.0).unwrap(),
        WorldPosition::try_new(4.0, 0.0, 0.0).unwrap(),
        WorldPosition::ZERO,
    ]);
    let los = clear_los(&[player, tank, melee, mage, enemy]);
    let first_tick = simulation
        .advance_autonomous_combat_tick(
            &content,
            &[CombatRequest::use_skill(mage, enemy, "magic_bolt")],
            &los,
        )
        .unwrap();
    assert!(first_tick.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastStarted { actor, skill_id, .. }
            if *actor == enemy && skill_id == "enemy_sweep"
    )));
    assert_eq!(simulation.telegraph_visuals().len(), 1);
    let warning = simulation.telegraph_visuals()[0];
    assert!(warning.direction().x() > 0.99);

    let unsafe_position = WorldPosition::try_new(4.5, 0.0, 0.0).unwrap();
    let escape_position = WorldPosition::try_new(0.0, 0.0, 3.0).unwrap();
    let attack_position = WorldPosition::try_new(0.0, 0.0, 8.0).unwrap();
    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        mage,
        enemy,
        vec![
            NpcSpatialCandidate::new(unsafe_position, true, 1.0, LineOfSight::Clear),
            NpcSpatialCandidate::new(escape_position, true, 4.0, LineOfSight::Clear),
            NpcSpatialCandidate::new(attack_position, true, 9.0, LineOfSight::Clear),
        ],
    );
    let evade_tick = simulation
        .advance_autonomous_combat_tick_with_spatial(&content, &[], &los, &spatial)
        .unwrap();
    let mage_action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == mage)
        .unwrap();
    assert_eq!(mage_action.state(), NpcAiState::Evade);
    assert_eq!(mage_action.movement().kind(), NpcMovementKind::Evade);
    assert_eq!(mage_action.movement().destination(), Some(escape_position));
    assert_eq!(mage_action.movement().avoidance().as_str(), "telegraph");
    assert!(mage_action.request().is_some_and(|request| matches!(
        request,
        CombatRequest::CancelCast { actor } if *actor == mage
    )));
    assert!(evade_tick.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled { actor, reason: CastCancelReason::Manual, .. }
            if *actor == mage
    )));

    simulation
        .commit_space_positions(&[(mage, escape_position)])
        .unwrap();
    for _ in 0..4 {
        simulation
            .advance_autonomous_combat_tick_with_spatial(&content, &[], &los, &spatial)
            .unwrap();
    }
    let approach = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == mage)
        .unwrap();
    assert_eq!(approach.movement().destination(), Some(attack_position));
    simulation
        .commit_space_positions(&[(mage, attack_position)])
        .unwrap();
    let mut resumed = None;
    for _ in 0..16 {
        resumed = Some(
            simulation
                .advance_autonomous_combat_tick_with_spatial(&content, &[], &los, &spatial)
                .unwrap(),
        );
    }
    assert!(
        resumed
            .unwrap()
            .combat_events()
            .iter()
            .any(|event| matches!(
                event,
                CombatEvent::CastStarted { actor, skill_id, .. }
                    if *actor == mage && skill_id == "magic_bolt"
            ))
    );
}

#[test]
fn party_follow_gather_wait_and_camp_use_core_destinations() {
    let (content, mut simulation, player, tank, _melee, _mage, _enemy) = configured_party();
    assert_eq!(simulation.party_order(), PartyOrder::Follow);
    assert_eq!(
        simulation.party_hunting_mode(),
        PartyHuntingMode::MoveWithPlayer
    );
    assert!(
        action_for(&simulation, tank)
            .movement()
            .destination()
            .is_some()
    );

    simulation
        .commit_space_positions(&[(player, WorldPosition::try_new(10.0, 0.0, 0.0).unwrap())])
        .unwrap();
    let moving_destination = action_for(&simulation, tank)
        .movement()
        .destination()
        .unwrap();
    assert!((moving_destination.x() - 8.0).abs() < 0.01);

    simulation
        .set_party_order(&content, PartyOrder::Wait)
        .unwrap();
    assert_eq!(
        action_for(&simulation, tank).movement().kind(),
        NpcMovementKind::Stop
    );
    assert_eq!(action_for(&simulation, tank).state(), NpcAiState::Wait);

    simulation
        .set_party_order(&content, PartyOrder::Gather)
        .unwrap();
    let gather = action_for(&simulation, tank).movement();
    assert_eq!(gather.kind(), NpcMovementKind::Reposition);
    assert!(
        gather
            .destination()
            .unwrap()
            .distance_to(WorldPosition::try_new(10.0, 0.0, 0.0).unwrap())
            < 3.0
    );

    simulation
        .set_party_hunting_mode(PartyHuntingMode::Camp)
        .unwrap();
    simulation
        .set_party_order(&content, PartyOrder::Follow)
        .unwrap();
    let camp_destination = action_for(&simulation, tank)
        .movement()
        .destination()
        .unwrap();
    simulation
        .commit_space_positions(&[(player, WorldPosition::try_new(20.0, 0.0, 0.0).unwrap())])
        .unwrap();
    assert_eq!(
        action_for(&simulation, tank).movement().destination(),
        Some(camp_destination)
    );

    simulation
        .set_party_hunting_mode(PartyHuntingMode::MoveWithPlayer)
        .unwrap();
    let mobile_destination = action_for(&simulation, tank)
        .movement()
        .destination()
        .unwrap();
    assert!((mobile_destination.x() - 18.0).abs() < 0.01);
}

#[test]
fn party_attack_focus_retreat_and_combat_order_rules_are_explicit() {
    let (content, mut simulation, player, tank, melee, mage, enemy) = configured_party();
    assert_eq!(
        simulation.set_party_order(&content, PartyOrder::Attack(player)),
        Err(PartyOrderError::InvalidTarget(player))
    );
    let second_enemy = simulation
        .spawn_entity_with_state(
            Health::new(400, 400),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::try_new(14.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .configure_npc_roster(
            &content,
            &[
                NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
                NpcAssignment::new(melee, NpcRole::Melee, Some(player)),
                NpcAssignment::new(mage, NpcRole::Mage, Some(player)),
                NpcAssignment::new(enemy, NpcRole::Enemy, None),
                NpcAssignment::new(second_enemy, NpcRole::Enemy, None),
            ],
        )
        .unwrap();
    simulation
        .set_party_order(&content, PartyOrder::Attack(enemy))
        .unwrap();
    assert_eq!(simulation.party_order(), PartyOrder::Attack(enemy));
    assert!(simulation.combat_session_summary().is_some());
    assert_eq!(
        simulation.set_party_order(&content, PartyOrder::Attack(second_enemy)),
        Err(PartyOrderError::TargetNotInActiveCombat(second_enemy))
    );
    assert_eq!(
        simulation.set_party_order(&content, PartyOrder::Rest),
        Err(PartyOrderError::RestDuringCombat)
    );
    simulation
        .set_party_order(&content, PartyOrder::Follow)
        .unwrap();
    assert!(simulation.combat_session_summary().is_some());
    simulation
        .set_party_order(&content, PartyOrder::Retreat)
        .unwrap();
    assert_eq!(simulation.party_order(), PartyOrder::Retreat);
    simulation
        .advance_autonomous_combat_tick(
            &content,
            &[],
            &clear_los(&[player, tank, melee, mage, enemy]),
        )
        .unwrap();
    assert!(simulation.combat_session_summary().is_none());
    assert_eq!(simulation.party_order(), PartyOrder::Retreat);
    assert!(
        simulation
            .npc_actions()
            .iter()
            .filter(|action| action.role() != NpcRole::Enemy)
            .all(|action| action.movement().kind() == NpcMovementKind::Follow)
    );
}

#[test]
fn rest_regenerates_at_fixed_tick_rates_stops_on_order_change_and_does_not_revive() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(50, 100),
            Mana::new(0, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(0, 180),
            Mana::new(0, 100),
            Faction::Ally,
            WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let melee = simulation
        .spawn_entity_with_state(
            Health::new(80, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let mage = simulation
        .spawn_entity_with_state(
            Health::new(90, 100),
            Mana::new(0, 100),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::try_new(12.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .configure_npc_roster(
            &content,
            &[
                NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
                NpcAssignment::new(melee, NpcRole::Melee, Some(player)),
                NpcAssignment::new(mage, NpcRole::Mage, Some(player)),
                NpcAssignment::new(enemy, NpcRole::Enemy, None),
            ],
        )
        .unwrap();
    simulation
        .set_party_order(&content, PartyOrder::Rest)
        .unwrap();
    for _ in 0..20 {
        simulation.advance_diagnostic_tick(&[]).unwrap();
    }
    let player_state = simulation.world().entity(player).unwrap();
    assert_eq!(player_state.current_hp(), 53);
    assert_eq!(player_state.mana().current_mp(), 5);
    assert_eq!(simulation.world().entity(tank).unwrap().current_hp(), 0);
    assert_eq!(
        simulation.world().entity(tank).unwrap().mana().current_mp(),
        0,
        "Rest must not restore MP to a KO party member"
    );

    simulation
        .set_party_order(&content, PartyOrder::Wait)
        .unwrap();
    for _ in 0..20 {
        simulation.advance_diagnostic_tick(&[]).unwrap();
    }
    assert_eq!(simulation.world().entity(player).unwrap().current_hp(), 53);
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        5
    );
    assert_eq!(simulation.world().entity(tank).unwrap().current_hp(), 0);
    assert_eq!(
        simulation.world().entity(tank).unwrap().mana().current_mp(),
        0,
        "KO Rest must leave both HP and MP unchanged"
    );
}
