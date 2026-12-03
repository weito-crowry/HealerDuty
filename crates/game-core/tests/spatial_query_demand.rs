use healer_duty_core::{
    ContentPack, Faction, FieldActorIdentity, FieldActorKind, Health, LineOfSightResults, Mana,
    NpcAssignment, NpcRole, Simulation, WorldPosition,
};

fn content() -> ContentPack {
    ContentPack::load_json("demo.json", include_str!("../content/demo.json"))
        .expect("demo content is valid")
}

fn session() -> (ContentPack, Simulation, Vec<u64>) {
    let content = content();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-1.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(0.0, 0.0, 1.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "healer", "Healer"),
            None,
        )
        .unwrap();
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[enemy],
            &[
                NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
                NpcAssignment::new(enemy, NpcRole::Enemy, None),
            ],
        )
        .unwrap();
    (
        content,
        simulation,
        vec![player.as_u64(), tank.as_u64(), enemy.as_u64()],
    )
}

#[test]
fn spatial_destinations_are_requested_only_when_the_next_ai_decision_is_due() {
    let (content, mut simulation, ids) = session();
    let player = healer_duty_core::EntityId::from_raw(ids[0]);
    let tank = healer_duty_core::EntityId::from_raw(ids[1]);
    let enemy = healer_duty_core::EntityId::from_raw(ids[2]);

    let first_queries = simulation.npc_spatial_queries(&content);
    assert!(
        first_queries
            .iter()
            .any(|query| !query.candidates().is_empty())
    );

    let mut los = LineOfSightResults::new();
    for source in [player, tank, enemy] {
        for target in [player, tank, enemy] {
            if source != target {
                los.clear(source, target);
            }
        }
    }
    simulation
        .advance_autonomous_combat_tick(&content, &[], &los)
        .unwrap();

    let between_decisions = simulation.npc_spatial_queries(&content);
    assert!(
        !between_decisions.is_empty(),
        "LOS query pairs remain available"
    );
    assert!(
        between_decisions
            .iter()
            .all(|query| query.candidates().is_empty()),
        "non-decision ticks should avoid rebuilding navigation destinations"
    );

    while simulation.tick() < 4 {
        simulation
            .advance_autonomous_combat_tick(&content, &[], &los)
            .unwrap();
    }
    let next_decision = simulation.npc_spatial_queries(&content);
    assert!(
        next_decision
            .iter()
            .any(|query| !query.candidates().is_empty()),
        "destinations must be fresh on the scheduled decision tick"
    );
}

#[test]
fn target_los_change_requests_fresh_candidates_before_the_next_scheduled_decision() {
    let (content, mut simulation, ids) = session();
    let tank = healer_duty_core::EntityId::from_raw(ids[1]);
    let enemy = healer_duty_core::EntityId::from_raw(ids[2]);
    let mut clear_los = LineOfSightResults::new();
    for source in [healer_duty_core::EntityId::from_raw(ids[0]), tank, enemy] {
        for target in [healer_duty_core::EntityId::from_raw(ids[0]), tank, enemy] {
            if source != target {
                clear_los.clear(source, target);
            }
        }
    }
    simulation
        .advance_autonomous_combat_tick(&content, &[], &clear_los)
        .unwrap();

    let steady_state = simulation.npc_spatial_queries_with_los(&content, &clear_los);
    assert!(
        steady_state
            .iter()
            .all(|query| !query.requires_candidates())
    );

    let mut blocked_los = clear_los.clone();
    blocked_los.block(tank, enemy);
    let invalidated = simulation.npc_spatial_queries_with_los(&content, &blocked_los);
    assert!(
        invalidated.iter().any(|query| {
            query.actor() == tank
                && query.target() == enemy
                && query.requires_candidates()
                && !query.candidates().is_empty()
        }),
        "a current target LOS transition invalidates the cached positioning candidates"
    );
}

#[test]
fn field_spawn_navigation_is_due_for_initial_wave_then_stays_idle_at_capacity() {
    let content = content();
    let region = content
        .spawn_region("forest")
        .expect("forest is configured");
    let mut simulation = Simulation::new();
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    assert!(simulation.field_spawn_candidates_due("forest"));

    let candidates = (0..region.spawn_points().len()).collect::<Vec<_>>();
    simulation
        .set_field_spawn_candidates("forest", &candidates)
        .unwrap();
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();

    assert_eq!(simulation.take_field_lifecycle_events().len(), 8);
    assert!(!simulation.field_spawn_candidates_due("forest"));
}
