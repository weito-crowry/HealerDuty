use healer_duty_core::{
    CombatOutcome, CombatRejectionReason, CombatRequest, ContentPack, DiagnosticCommand, EntityId,
    Faction, FieldActorIdentity, FieldActorKind, FieldLifecycleEvent, Health, LineOfSight,
    LineOfSightResults, Mana, NpcAssignment, NpcRole, ObservationTier, PerceptionAxis, Simulation,
    WorldPosition,
};

const PHASE6_CONTENT: &str = r#"
{
  "effects": [{"id":"damage", "kind":"damage", "amount":10}],
  "skills": [{"id":"attack", "effect_id":"damage", "target":"hostile", "range_m":12, "requires_line_of_sight":true, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":20, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":false}],
  "npc_roles": [{"role":"enemy", "attack_skill":"attack", "preferred_range_m":2}],
  "monsters": [{"id":"slime", "display_name":"スライム", "max_hp":80, "max_mp":0, "role":"enemy", "personality_profile_id":"default", "appearance_key":"slime", "movement_speed_milli_mps":3000}],
  "spawn_regions": [{"id":"forest", "maximum_count":12, "initial_monsters":["slime"], "monster_cycle":["slime"], "corpse_ticks":40, "respawn_ticks":200, "spawn_points":[{"x":20.0,"y":0.0,"z":20.0}]}]
}
"#;

fn spawn(simulation: &mut Simulation, faction: Faction, x: f64) -> EntityId {
    simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(50, 50),
            faction,
            WorldPosition::try_new(x as f32, 0.0, 0.0).unwrap(),
        )
        .unwrap()
}

#[test]
fn starting_a_multi_enemy_session_preserves_unjoined_enemy_assignment() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(&mut simulation, Faction::Ally, 0.0);
    let tank = spawn(&mut simulation, Faction::Ally, 1.0);
    let melee = spawn(&mut simulation, Faction::Ally, 2.0);
    let mage = spawn(&mut simulation, Faction::Ally, 3.0);
    let first_enemy = spawn(&mut simulation, Faction::Enemy, 5.0);
    let second_enemy = spawn(&mut simulation, Faction::Enemy, 6.0);
    let unjoined_enemy = spawn(&mut simulation, Faction::Enemy, 20.0);
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(tank)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(tank)),
        NpcAssignment::new(first_enemy, NpcRole::Enemy, None),
        NpcAssignment::new(second_enemy, NpcRole::Enemy, None),
        NpcAssignment::new(unjoined_enemy, NpcRole::Enemy, None),
    ];
    simulation
        .configure_npc_roster(&content, &assignments)
        .unwrap();
    let unjoined_before = simulation.world().entity(unjoined_enemy).unwrap();
    let unjoined_action_before = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == unjoined_enemy)
        .unwrap();

    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank, melee, mage],
            &[first_enemy, second_enemy],
            &assignments[..5],
        )
        .unwrap();

    assert_eq!(
        simulation.npc_personality_profile_id(unjoined_enemy),
        Some("default"),
        "starting combat must not discard an unjoined field enemy's assignment/runtime"
    );
    assert_eq!(
        simulation
            .world()
            .entity(unjoined_enemy)
            .unwrap()
            .position(),
        unjoined_before.position()
    );

    let mut line_of_sight = LineOfSightResults::new();
    line_of_sight.set(player, first_enemy, LineOfSight::Clear);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, first_enemy, "taunt")],
            &line_of_sight,
        )
        .unwrap();
    assert_eq!(simulation.threat_target(first_enemy), Some(player));
    assert_eq!(simulation.threat_target(second_enemy), Some(tank));
    assert!(
        simulation
            .threat_table_internal(first_enemy)
            .iter()
            .any(|(actor, _)| *actor == player)
    );
    assert!(
        !simulation
            .threat_table_internal(second_enemy)
            .iter()
            .any(|(actor, _)| *actor == player)
    );
    simulation
        .advance_autonomous_combat_tick(&content, &[], &line_of_sight)
        .unwrap();
    let npc_actions = simulation.npc_actions();
    assert_eq!(
        npc_actions
            .iter()
            .find(|action| action.actor() == first_enemy)
            .and_then(|action| action.target()),
        Some(player),
        "each active enemy AI should follow its own EntityId-keyed threat target"
    );
    assert_eq!(
        npc_actions
            .iter()
            .find(|action| action.actor() == second_enemy)
            .and_then(|action| action.target()),
        Some(tank)
    );
    simulation.request_combat_retreat();
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    let unjoined_after = simulation.world().entity(unjoined_enemy).unwrap();
    assert_eq!(unjoined_after.current_hp(), unjoined_before.current_hp());
    assert_eq!(unjoined_after.mana(), unjoined_before.mana());
    assert_eq!(unjoined_after.position(), unjoined_before.position());
    assert_eq!(
        simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == unjoined_enemy)
            .unwrap(),
        unjoined_action_before
    );
    assert_eq!(
        simulation.npc_personality_profile_id(unjoined_enemy),
        Some("default")
    );
}

#[test]
fn an_unjoined_enemys_status_uses_world_time_without_out_of_session_damage() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new_practice();
    let player = spawn(&mut simulation, Faction::Ally, 0.0);
    let first_enemy = spawn(&mut simulation, Faction::Enemy, 5.0);
    let second_enemy = spawn(&mut simulation, Faction::Enemy, 6.0);
    let unjoined_enemy = spawn(&mut simulation, Faction::Enemy, 10.0);
    simulation
        .register_field_actor(
            &content,
            unjoined_enemy,
            FieldActorIdentity::new(FieldActorKind::Monster, "poison_spider", "毒蜘蛛"),
            Some(NpcAssignment::new(unjoined_enemy, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .set_observation_tier(player, PerceptionAxis::Statuses, ObservationTier::Precise)
        .unwrap();

    let mut line_of_sight = LineOfSightResults::new();
    line_of_sight.set(player, unjoined_enemy, LineOfSight::Clear);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, unjoined_enemy, "poison")],
            &line_of_sight,
        )
        .unwrap();
    for _ in 0..10 {
        simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();
    }
    let remaining_before = simulation
        .perceive_entity(player, unjoined_enemy)
        .unwrap()
        .statuses()
        .iter()
        .find(|status| status.id() == "poison")
        .and_then(|status| status.remaining_ticks())
        .expect("the unjoined enemy should have the preexisting poison");
    assert_eq!(
        simulation
            .world()
            .entity(unjoined_enemy)
            .unwrap()
            .current_hp(),
        100
    );

    simulation
        .start_combat_session(&[player], &[first_enemy, second_enemy])
        .unwrap();
    for _ in 0..20 {
        simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();
    }
    let remaining_during = simulation
        .perceive_entity(player, unjoined_enemy)
        .unwrap()
        .statuses()
        .iter()
        .find(|status| status.id() == "poison")
        .and_then(|status| status.remaining_ticks())
        .expect("the unjoined enemy's status should remain visible");
    assert_eq!(remaining_during, remaining_before - 20);
    assert_eq!(
        simulation
            .world()
            .entity(unjoined_enemy)
            .unwrap()
            .current_hp(),
        100,
        "a preexisting periodic effect must not damage an unjoined actor"
    );

    assert!(simulation.request_combat_retreat());
    simulation
        .advance_combat_tick(&content, &[], &line_of_sight)
        .unwrap();
    let remaining_after_session = remaining_during;
    for _ in 0..20 {
        simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();
    }
    let remaining_after_world_ticks = simulation
        .perceive_entity(player, unjoined_enemy)
        .unwrap()
        .statuses()
        .iter()
        .find(|status| status.id() == "poison")
        .and_then(|status| status.remaining_ticks())
        .expect("the poison should expire by world time");
    assert!(remaining_after_world_ticks < remaining_after_session);
    assert_eq!(
        simulation
            .world()
            .entity(unjoined_enemy)
            .unwrap()
            .current_hp(),
        100,
        "a hostile periodic effect must not pulse on an unjoined field enemy"
    );
}

#[test]
fn typed_monster_and_spawn_region_content_is_accepted() {
    let content = ContentPack::load_json("phase6.json", PHASE6_CONTENT).unwrap();
    let slime = content.monster("slime").unwrap();
    assert_eq!(slime.display_name(), "スライム");
    assert_eq!(slime.max_hp(), 80);
    assert_eq!(slime.max_mp(), 0);
    assert_eq!(slime.role(), NpcRole::Enemy);
    assert_eq!(slime.appearance_key(), "slime");
    assert_eq!(slime.movement_speed_milli_mps(), 3000);
    let region = content.spawn_region("forest").unwrap();
    assert_eq!(region.maximum_count(), 12);
    assert_eq!(region.initial_monsters(), ["slime"]);
    assert_eq!(region.monster_cycle(), ["slime"]);
    assert_eq!(region.corpse_ticks(), 40);
    assert_eq!(region.respawn_ticks(), 200);
    assert_eq!(region.spawn_points()[0].position().x(), 20.0);

    let demo = ContentPack::embedded_demo().unwrap();
    assert_eq!(demo.monsters().count(), 5);
    assert!(demo.monster("forest_guardian").is_some());
    let forest = demo.spawn_region("forest").unwrap();
    assert_eq!(forest.monster_cycle().len(), 4);
    assert!(
        forest
            .monster_cycle()
            .iter()
            .all(|monster_id| monster_id != "forest_guardian")
    );
    assert_eq!(forest.initial_monsters().len(), 8);
    assert_eq!(forest.maximum_count(), 12);
    assert_eq!(forest.spawn_points().len(), 12);
}

#[test]
fn spawn_region_rejects_unknown_monster_at_the_correct_field_path() {
    let input = PHASE6_CONTENT.replace(
        "\"initial_monsters\":[\"slime\"]",
        "\"initial_monsters\":[\"missing\"]",
    );
    let error = ContentPack::load_json("unknown-spawn-monster.json", &input).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("spawn_regions[0].initial_monsters[0]")
    );
    assert!(error.to_string().contains("missing"));
}

#[test]
fn monster_and_spawn_region_bounds_and_duplicate_ids_are_validated() {
    for (input, expected_path) in [
        (
            PHASE6_CONTENT.replace("\"max_hp\":80", "\"max_hp\":0"),
            "monsters[0].max_hp",
        ),
        (
            PHASE6_CONTENT.replace("\"maximum_count\":12", "\"maximum_count\":31"),
            "spawn_regions[0].maximum_count",
        ),
        (
            PHASE6_CONTENT.replace("\"x\":20.0", "\"x\":32.0"),
            "spawn_regions[0].spawn_points[0]",
        ),
        (
            PHASE6_CONTENT.replace(
                "\"monsters\": [{",
                "\"monsters\": [{\"id\":\"slime\",\"display_name\":\"複製\",\"max_hp\":1,\"max_mp\":0,\"role\":\"enemy\",\"personality_profile_id\":\"default\",\"appearance_key\":\"slime\",\"movement_speed_milli_mps\":1},{",
            ),
            "monsters[1].id",
        ),
    ] {
        let error = ContentPack::load_json("invalid-phase6.json", &input).unwrap_err();
        assert!(error.to_string().contains(expected_path), "{error}");
    }
}

#[test]
fn field_actor_identity_and_registration_are_entity_keyed() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let first = spawn(&mut simulation, Faction::Enemy, 10.0);
    let second = spawn(&mut simulation, Faction::Enemy, 12.0);
    let identity = || FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム");
    for actor in [first, second] {
        simulation
            .register_field_actor(
                &content,
                actor,
                identity(),
                Some(NpcAssignment::new(actor, NpcRole::Enemy, None)),
            )
            .unwrap();
    }

    assert_eq!(
        simulation
            .field_actor_registration(first)
            .unwrap()
            .identity()
            .display_name(),
        "スライム"
    );
    assert_eq!(
        simulation
            .field_actor_registration(first)
            .unwrap()
            .assignment()
            .unwrap()
            .actor(),
        first
    );
    assert_eq!(
        simulation
            .field_actor_registration(second)
            .unwrap()
            .assignment()
            .unwrap()
            .actor(),
        second
    );

    assert!(simulation.unregister_field_actor(first));
    assert!(simulation.field_actor_registration(first).is_none());
    assert!(simulation.world().entity(first).is_none());
    assert!(simulation.field_actor_registration(second).is_some());
}

#[test]
fn active_session_skills_cannot_hit_an_unjoined_field_enemy() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(&mut simulation, Faction::Ally, 0.0);
    let participating_enemy = spawn(&mut simulation, Faction::Enemy, 2.0);
    let unjoined_enemy = spawn(&mut simulation, Faction::Enemy, 3.0);
    simulation
        .start_combat_session(&[player], &[participating_enemy])
        .unwrap();

    let mut line_of_sight = LineOfSightResults::new();
    line_of_sight.set(player, unjoined_enemy, LineOfSight::Clear);
    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(
                player,
                unjoined_enemy,
                "magic_bolt",
            )],
            &line_of_sight,
        )
        .unwrap();

    assert!(
        !result.combat_rejections().is_empty(),
        "an active session must reject a skill target outside its roster"
    );
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::OutsideActiveSession
    );
    assert_eq!(
        simulation
            .world()
            .entity(unjoined_enemy)
            .unwrap()
            .current_hp(),
        100
    );
}

#[test]
fn active_session_area_damage_does_not_hit_an_unjoined_actor() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let participating_ally = spawn(&mut simulation, Faction::Ally, 3.0);
    let unjoined_ally = spawn(&mut simulation, Faction::Ally, 2.8);
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(50, 50),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .start_combat_session(&[participating_ally], &[enemy])
        .unwrap();

    let mut line_of_sight = LineOfSightResults::new();
    line_of_sight.set(enemy, participating_ally, LineOfSight::Clear);
    line_of_sight.set(enemy, unjoined_ally, LineOfSight::Clear);
    let first = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(
                enemy,
                participating_ally,
                "enemy_sweep",
            )],
            &line_of_sight,
        )
        .unwrap();
    assert!(first.combat_rejections().is_empty());
    for _ in 0..20 {
        simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();
    }

    assert!(
        simulation
            .world()
            .entity(participating_ally)
            .unwrap()
            .current_hp()
            < 100
    );
    assert_eq!(
        simulation
            .world()
            .entity(unjoined_ally)
            .unwrap()
            .current_hp(),
        100
    );
}

#[test]
fn active_session_cannot_apply_periodic_damage_to_an_unjoined_enemy() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(&mut simulation, Faction::Ally, 0.0);
    let participating_enemy = spawn(&mut simulation, Faction::Enemy, 2.0);
    let unjoined_enemy = spawn(&mut simulation, Faction::Enemy, 3.0);
    simulation
        .start_combat_session(&[player], &[participating_enemy])
        .unwrap();

    let mut line_of_sight = LineOfSightResults::new();
    line_of_sight.set(player, unjoined_enemy, LineOfSight::Clear);
    let first = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, unjoined_enemy, "poison")],
            &line_of_sight,
        )
        .unwrap();
    assert_eq!(
        first.combat_rejections()[0].reason(),
        CombatRejectionReason::OutsideActiveSession
    );
    for _ in 0..35 {
        simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();
    }

    assert_eq!(
        simulation
            .world()
            .entity(unjoined_enemy)
            .unwrap()
            .current_hp(),
        100
    );
}

#[test]
fn field_monster_respawn_uses_new_entity_and_keeps_completed_report() {
    let content = ContentPack::load_json("phase6.json", PHASE6_CONTENT).unwrap();
    let region = content.spawn_region("forest").unwrap();
    let candidates = (0..region.spawn_points().len()).collect::<Vec<_>>();
    let mut simulation = Simulation::new();
    let player = spawn(&mut simulation, Faction::Ally, 0.0);
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    simulation
        .set_field_spawn_candidates("forest", &candidates)
        .unwrap();
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    let first_spawn = simulation.take_field_lifecycle_events();
    let FieldLifecycleEvent::Spawned {
        actor: first_enemy,
        monster_id,
        ..
    } = &first_spawn[0]
    else {
        panic!("first lifecycle event should spawn a monster");
    };
    assert_eq!(monster_id, "slime");
    let first_enemy = *first_enemy;

    simulation
        .start_combat_session(&[player], &[first_enemy])
        .unwrap();
    simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: first_enemy,
            amount: 200,
        }])
        .unwrap();
    assert_eq!(
        simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Victory
    );
    assert!(
        simulation
            .combat_report()
            .unwrap()
            .actor_report(first_enemy)
            .is_some()
    );

    for _ in 0..region.corpse_ticks() {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    let despawn_events = simulation.take_field_lifecycle_events();
    assert!(matches!(
        despawn_events.as_slice(),
        [FieldLifecycleEvent::Despawned { actor, monster_id, .. }]
            if *actor == first_enemy && monster_id == "slime"
    ));
    assert!(simulation.world().entity(first_enemy).is_none());
    assert!(
        simulation
            .combat_report()
            .unwrap()
            .actor_report(first_enemy)
            .is_some()
    );

    for _ in 1..region.respawn_ticks() {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    assert!(simulation.take_field_lifecycle_events().is_empty());
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    let respawn_events = simulation.take_field_lifecycle_events();
    let FieldLifecycleEvent::Spawned {
        actor: next_enemy,
        monster_id,
        ..
    } = &respawn_events[0]
    else {
        panic!("respawn lifecycle event should spawn a monster");
    };
    assert_eq!(monster_id, "slime");
    assert!(*next_enemy > first_enemy);
    assert_eq!(
        simulation.world().entity(*next_enemy).unwrap().current_hp(),
        80
    );
    assert!(
        simulation
            .field_actor_registration(*next_enemy)
            .is_some_and(|registration| registration.identity().definition_id() == "slime")
    );
    assert!(
        simulation
            .combat_report()
            .unwrap()
            .actor_report(first_enemy)
            .is_some()
    );
}

#[test]
fn multi_enemy_session_victory_survives_a_ko_corpse_despawn() {
    let content_json = PHASE6_CONTENT
        .replace(
            "\"initial_monsters\":[\"slime\"],",
            "\"initial_monsters\":[\"slime\",\"slime\"],",
        )
        .replace(
            "\"spawn_points\":[{\"x\":20.0,\"y\":0.0,\"z\":20.0}]",
            "\"spawn_points\":[{\"x\":20.0,\"y\":0.0,\"z\":20.0},{\"x\":24.0,\"y\":0.0,\"z\":20.0}]",
        );
    let content = ContentPack::load_json("phase6-corpse-regression.json", &content_json).unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(&mut simulation, Faction::Ally, 0.0);
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    simulation
        .set_field_spawn_candidates("forest", &[0, 1])
        .unwrap();
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    let spawned = simulation.take_field_lifecycle_events();
    let enemies = spawned
        .iter()
        .filter_map(|event| match event {
            FieldLifecycleEvent::Spawned { actor, .. } => Some(*actor),
            FieldLifecycleEvent::Despawned { .. } => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(enemies.len(), 2);
    let [first_enemy, second_enemy] = enemies.as_slice() else {
        panic!("expected two field enemies");
    };

    simulation
        .start_combat_session(&[player], &enemies)
        .unwrap();
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[healer_duty_core::TrainingCommand::Damage {
                source: player,
                target: *first_enemy,
                amount: 200,
            }],
            &LineOfSightResults::new(),
        )
        .unwrap();
    for _ in 0..40 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }

    assert!(simulation.world().entity(*first_enemy).is_none());
    assert!(simulation.combat_session_summary().is_some());
    assert!(simulation.combat_report().is_none());

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[healer_duty_core::TrainingCommand::Damage {
                source: player,
                target: *second_enemy,
                amount: 200,
            }],
            &LineOfSightResults::new(),
        )
        .unwrap();

    let report = simulation.combat_report().unwrap();
    assert_eq!(report.outcome(), CombatOutcome::Victory);
    assert_eq!(report.actor_report(*first_enemy).unwrap().knockouts(), 1);
    assert_eq!(report.actor_report(*second_enemy).unwrap().knockouts(), 1);
    assert_eq!(report.actor_report(player).unwrap().damage_dealt(), 160);
    assert_eq!(
        report.actor_report(*first_enemy).unwrap().faction(),
        Faction::Enemy
    );
    assert_eq!(
        report.actor_report(*second_enemy).unwrap().faction(),
        Faction::Enemy
    );
    let retired_queries = simulation.npc_spatial_queries(&content);
    assert!(
        retired_queries
            .iter()
            .all(|query| query.actor() != *first_enemy && query.target() != *first_enemy)
    );
    assert!(
        simulation
            .npc_movement_intents()
            .iter()
            .all(|intent| intent.actor() != *first_enemy)
    );
    assert!(simulation.field_actor_registration(*first_enemy).is_none());
    assert!(simulation.threat_target(*first_enemy).is_none());
}

#[test]
fn missing_live_enemy_still_interrupts_a_multi_enemy_session() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(&mut simulation, Faction::Ally, 0.0);
    let missing_enemy = spawn(&mut simulation, Faction::Enemy, 5.0);
    let surviving_enemy = spawn(&mut simulation, Faction::Enemy, 6.0);
    simulation
        .start_combat_session(&[player], &[missing_enemy, surviving_enemy])
        .unwrap();

    assert!(simulation.despawn_entity(missing_enemy));
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();

    let report = simulation.combat_report().unwrap();
    assert_eq!(report.outcome(), CombatOutcome::Interrupted);
    assert_eq!(
        report.actor_report(missing_enemy).unwrap().faction(),
        Faction::Enemy
    );
    assert_eq!(
        report.actor_report(surviving_enemy).unwrap().faction(),
        Faction::Enemy
    );
}

#[test]
fn blocked_spawn_point_defers_initial_spawn_until_adapter_marks_it_clear() {
    let content = ContentPack::load_json("phase6.json", PHASE6_CONTENT).unwrap();
    let region = content.spawn_region("forest").unwrap();
    let point = region.spawn_points()[0].position();
    let mut simulation = Simulation::new();
    let blocker = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(50, 50),
            Faction::Ally,
            point,
        )
        .unwrap();
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    simulation
        .set_field_spawn_candidates("forest", &[0])
        .unwrap();
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert!(simulation.take_field_lifecycle_events().is_empty());

    simulation
        .commit_space_positions(&[(blocker, WorldPosition::try_new(0.0, 0.0, 0.0).unwrap())])
        .unwrap();
    simulation
        .set_field_spawn_candidates("forest", &[0])
        .unwrap();
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert!(matches!(
        simulation.take_field_lifecycle_events().as_slice(),
        [FieldLifecycleEvent::Spawned { monster_id, .. }] if monster_id == "slime"
    ));
}
