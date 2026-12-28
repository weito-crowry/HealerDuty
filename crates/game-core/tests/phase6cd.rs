use healer_duty_core::{
    AutonomousHuntingState, CombatEvent, CombatOutcome, CombatRequest, ContentPack, EntityId,
    Faction, FieldActorIdentity, FieldActorKind, FieldLifecycleEvent, Health, LineOfSight,
    LineOfSightResults, Mana, NpcAssignment, NpcRole, NpcSpatialCandidate, NpcSpatialQuery,
    NpcSpatialSnapshot, PartyHuntingMode, PartyOrder, Simulation, TrainingCommand, WorldPosition,
};

fn content(
    monsters: &[&str],
    points: &[[f64; 3]],
    respawn_ticks: u32,
    slime_hp: u32,
) -> ContentPack {
    let mut value: serde_json::Value =
        serde_json::from_str(include_str!("../content/demo.json")).unwrap();
    let region = &mut value["spawn_regions"][0];
    region["maximum_count"] = serde_json::json!(points.len());
    region["initial_monsters"] = serde_json::json!(monsters);
    region["monster_cycle"] = serde_json::json!(monsters);
    region["respawn_ticks"] = serde_json::json!(respawn_ticks);
    region["spawn_points"] = serde_json::json!(
        points
            .iter()
            .map(|point| serde_json::json!({"x": point[0], "y": point[1], "z": point[2]}))
            .collect::<Vec<_>>()
    );
    if let Some(slime) = value["monsters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|monster| monster["id"] == "slime")
    {
        slime["max_hp"] = serde_json::json!(slime_hp);
    }
    if let Some(effect) = value["effects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|effect| effect["id"] == "damage_slime_slam")
    {
        effect["amount"] = serde_json::json!(1);
    }
    ContentPack::load_json("phase6cd-test.json", &value.to_string()).unwrap()
}

fn spawn_at(
    simulation: &mut Simulation,
    faction: Faction,
    position: [f32; 3],
    hp: u32,
    mp: u32,
) -> EntityId {
    simulation
        .spawn_entity_with_state(
            Health::new(hp, hp),
            Mana::new(mp, mp),
            faction,
            WorldPosition::try_new(position[0], position[1], position[2]).unwrap(),
        )
        .unwrap()
}

fn setup_party(
    content: &ContentPack,
    positions: [[f32; 3]; 4],
) -> (Simulation, [EntityId; 4], Vec<NpcAssignment>) {
    let mut simulation = Simulation::new();
    let player = spawn_at(&mut simulation, Faction::Ally, positions[0], 100, 100);
    let tank = spawn_at(&mut simulation, Faction::Ally, positions[1], 100, 100);
    let melee = spawn_at(&mut simulation, Faction::Ally, positions[2], 100, 100);
    let mage = spawn_at(&mut simulation, Faction::Ally, positions[3], 100, 100);
    let assignments = vec![
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(tank)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(tank)),
    ];
    simulation
        .configure_npc_roster(content, &assignments)
        .unwrap();
    (simulation, [player, tank, melee, mage], assignments)
}

fn field_spawn(simulation: &mut Simulation, content: &ContentPack, count: usize) -> Vec<EntityId> {
    simulation
        .configure_field_spawns(content, "forest")
        .unwrap();
    simulation
        .set_field_spawn_candidates("forest", &(0..count).collect::<Vec<_>>())
        .unwrap();
    simulation
        .advance_combat_tick(content, &[], &LineOfSightResults::new())
        .unwrap();
    simulation
        .take_field_lifecycle_events()
        .into_iter()
        .filter_map(|event| match event {
            FieldLifecycleEvent::Spawned { actor, .. } => Some(actor),
            FieldLifecycleEvent::Despawned { .. } => None,
        })
        .collect()
}

fn adapter_inputs(
    simulation: &Simulation,
    content: &ContentPack,
    line_of_sight: LineOfSight,
) -> (LineOfSightResults, NpcSpatialSnapshot, Vec<NpcSpatialQuery>) {
    let queries = simulation.npc_spatial_queries(content);
    let mut los = LineOfSightResults::new();
    let mut spatial = NpcSpatialSnapshot::new();
    for query in &queries {
        if query.actor() != query.target() {
            los.set(query.actor(), query.target(), line_of_sight);
        }
        if !query.candidates().is_empty() {
            let actor_position = simulation.world().entity(query.actor()).unwrap().position();
            spatial.set_candidates(
                query.actor(),
                query.target(),
                query
                    .candidates()
                    .iter()
                    .copied()
                    .map(|position| {
                        NpcSpatialCandidate::new(
                            position,
                            true,
                            actor_position.distance_to(position),
                            LineOfSight::Clear,
                        )
                    })
                    .collect(),
            );
        }
    }
    (los, spatial, queries)
}

fn register_monster(
    simulation: &mut Simulation,
    content: &ContentPack,
    actor: EntityId,
    monster_id: &str,
) -> NpcAssignment {
    let monster = content.monster(monster_id).unwrap();
    let assignment = NpcAssignment::new(actor, NpcRole::Enemy, None)
        .with_personality_profile_id(monster.personality_profile_id());
    simulation
        .register_field_actor(
            content,
            actor,
            FieldActorIdentity::new(FieldActorKind::Monster, monster_id, monster.display_name()),
            Some(assignment.clone()),
        )
        .unwrap();
    assignment
}

fn start_manual_monster_session(
    simulation: &mut Simulation,
    content: &ContentPack,
    party: [EntityId; 4],
    party_assignments: &[NpcAssignment],
    enemy: EntityId,
    monster_id: &str,
) {
    let mut assignments = party_assignments.to_vec();
    assignments.push(register_monster(simulation, content, enemy, monster_id));
    simulation
        .configure_npc_roster(content, &assignments)
        .unwrap();
    simulation
        .start_autonomous_combat_session(content, &party, &[enemy], &assignments)
        .unwrap();
}

#[test]
fn passive_slime_does_not_aggro_and_wolf_requires_current_clear_los_then_joins_pack() {
    let passive_content = content(&["slime"], &[[5.0, 0.0, 0.0]], 1000, 100);
    let (mut passive, _, _) = setup_party(
        &passive_content,
        [
            [0.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let _ = field_spawn(&mut passive, &passive_content, 1);
    let (los, _, _) = adapter_inputs(&passive, &passive_content, LineOfSight::Clear);
    passive
        .advance_combat_tick(&passive_content, &[], &los)
        .unwrap();
    assert!(passive.combat_session_summary().is_none());

    let wolf_content = content(
        &["forest_wolf", "forest_wolf"],
        &[[6.0, 0.0, 0.0], [15.0, 0.0, 0.0]],
        1000,
        100,
    );
    let (mut wolves, party, _) = setup_party(
        &wolf_content,
        [
            [0.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let spawned = field_spawn(&mut wolves, &wolf_content, 2);
    assert_eq!(spawned.len(), 2);
    let (mut los, _, queries) = adapter_inputs(&wolves, &wolf_content, LineOfSight::Blocked);
    for query in &queries {
        if query.actor() == spawned[0] {
            los.block(query.actor(), query.target());
        }
    }
    wolves
        .advance_combat_tick(&wolf_content, &[], &los)
        .unwrap();
    assert!(wolves.combat_session_summary().is_none());

    let mut deterministic_copy = wolves.clone();
    let (los, _, _) = adapter_inputs(&wolves, &wolf_content, LineOfSight::Clear);
    wolves
        .advance_combat_tick(&wolf_content, &[], &los)
        .unwrap();
    deterministic_copy
        .advance_combat_tick(&wolf_content, &[], &los)
        .unwrap();
    assert_eq!(wolves, deterministic_copy);
    assert!(wolves.combat_session_summary().is_some());
    for enemy in &spawned {
        wolves
            .advance_combat_tick_with_training(
                &wolf_content,
                &[],
                &[],
                &[TrainingCommand::Damage {
                    source: party[0],
                    target: *enemy,
                    amount: 1000,
                }],
                &LineOfSightResults::new(),
            )
            .unwrap();
    }
    let report = wolves.combat_report().unwrap();
    assert_eq!(report.outcome(), CombatOutcome::Victory);
    for enemy in &spawned {
        let row = report.actor_report(*enemy).unwrap();
        assert_eq!(row.faction(), Faction::Enemy);
        assert_eq!(row.knockouts(), 1);
    }
}

#[test]
fn wait_and_rest_prevent_natural_proactive_field_pulls() {
    for order in [PartyOrder::Wait, PartyOrder::Rest] {
        let content = content(&["forest_wolf"], &[[6.0, 0.0, 0.0]], 1000, 100);
        let (mut simulation, _, _) = setup_party(
            &content,
            [
                [0.0, 0.0, 0.0],
                [-1.0, 0.0, 0.0],
                [-2.0, 0.0, 2.0],
                [-2.0, 0.0, -2.0],
            ],
        );
        let spawned = field_spawn(&mut simulation, &content, 1);
        assert_eq!(spawned.len(), 1);
        simulation.set_party_order(&content, order).unwrap();

        let (line_of_sight, _, _) = adapter_inputs(&simulation, &content, LineOfSight::Clear);
        simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();

        assert!(
            simulation.combat_session_summary().is_none(),
            "{order:?} must stop a proactive monster from starting a natural field encounter"
        );
        assert_eq!(simulation.party_order(), order);
    }
}

#[test]
fn spider_uses_poison_skill_and_player_cleanse_without_healing_reduction() {
    let content = ContentPack::embedded_demo().unwrap();
    let (mut simulation, party, assignments) = setup_party(
        &content,
        [
            [0.0, 0.0, 3.0],
            [0.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let spider = spawn_at(&mut simulation, Faction::Enemy, [0.0, 0.0, 1.0], 120, 20);
    start_manual_monster_session(
        &mut simulation,
        &content,
        party,
        &assignments,
        spider,
        "poison_spider",
    );
    let mut los = LineOfSightResults::new();
    for ally in party {
        los.clear(spider, ally);
        los.clear(party[0], ally);
    }
    let first = simulation
        .advance_autonomous_combat_tick(&content, &[], &los)
        .unwrap();
    assert!(first.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastStarted { actor, skill_id, .. }
            if *actor == spider && skill_id == "spider_venom"
    )));
    for _ in 0..10 {
        simulation
            .advance_autonomous_combat_tick(&content, &[], &los)
            .unwrap();
    }
    let poisoned = simulation.perception_view(party[1]).unwrap();
    assert!(
        poisoned
            .self_statuses()
            .iter()
            .any(|status| status.id() == "poison")
    );
    assert_eq!(
        content.status("poison").unwrap().modifiers().len(),
        1,
        "poison only carries its periodic damage modifier"
    );

    let cleanse = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(party[0], party[1], "cleanse")],
            &los,
        )
        .unwrap();
    assert!(cleanse.combat_rejections().is_empty());
    assert!(
        !simulation
            .perception_view(party[1])
            .unwrap()
            .self_statuses()
            .iter()
            .any(|status| status.id() == "poison")
    );
}

#[test]
fn caster_keeps_distance_casts_with_los_and_uses_staff_when_mp_is_below_cost() {
    let content = ContentPack::embedded_demo().unwrap();
    let (mut simulation, party, assignments) = setup_party(
        &content,
        [
            [0.0, 0.0, 3.0],
            [0.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let caster = spawn_at(&mut simulation, Faction::Enemy, [0.0, 0.0, 8.0], 100, 60);
    start_manual_monster_session(
        &mut simulation,
        &content,
        party,
        &assignments,
        caster,
        "forest_caster",
    );
    let mut los = LineOfSightResults::new();
    los.clear(caster, party[1]);
    let cast = simulation
        .advance_autonomous_combat_tick(&content, &[], &los)
        .unwrap();
    assert!(cast.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastStarted { actor, skill_id, .. }
            if *actor == caster && skill_id == "caster_bolt"
    )));

    let (mut blocked, blocked_party, blocked_assignments) = setup_party(
        &content,
        [
            [0.0, 0.0, 3.0],
            [0.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let blocked_caster = spawn_at(&mut blocked, Faction::Enemy, [0.0, 0.0, 8.0], 100, 60);
    start_manual_monster_session(
        &mut blocked,
        &content,
        blocked_party,
        &blocked_assignments,
        blocked_caster,
        "forest_caster",
    );
    let mut blocked_los = LineOfSightResults::new();
    blocked_los.block(blocked_caster, blocked_party[1]);
    blocked
        .advance_autonomous_combat_tick(&content, &[], &blocked_los)
        .unwrap();
    let blocked_action = blocked
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == blocked_caster)
        .unwrap();
    assert_eq!(
        blocked_action.movement().kind(),
        healer_duty_core::NpcMovementKind::Reposition
    );
    assert!(blocked_action.request().is_none());

    let low_mp_json = include_str!("../content/demo.json").replace(
        "\"id\": \"forest_caster\", \"display_name\": \"森の術師\", \"max_hp\": 100, \"max_mp\": 60",
        "\"id\": \"forest_caster\", \"display_name\": \"森の術師\", \"max_hp\": 100, \"max_mp\": 4",
    );
    let low_mp_content = ContentPack::load_json("low-mp-caster.json", &low_mp_json).unwrap();
    let (mut low_mp, low_mp_party, low_mp_assignments) = setup_party(
        &low_mp_content,
        [
            [0.0, 0.0, 3.0],
            [0.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let caster = spawn_at(&mut low_mp, Faction::Enemy, [0.0, 0.0, 1.5], 100, 4);
    start_manual_monster_session(
        &mut low_mp,
        &low_mp_content,
        low_mp_party,
        &low_mp_assignments,
        caster,
        "forest_caster",
    );
    let mut los = LineOfSightResults::new();
    los.clear(caster, low_mp_party[1]);
    let fallback = low_mp
        .advance_autonomous_combat_tick(&low_mp_content, &[], &los)
        .unwrap();
    assert!(fallback.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::NormalAttackResolved { actor, target, .. }
            if *actor == caster && *target == low_mp_party[1]
    )));
}

#[test]
fn autonomous_hunting_runs_two_fights_with_recovery_and_selects_a_new_enemy() {
    let content = content(
        &["slime", "slime"],
        &[[2.0, 0.0, 0.0], [4.5, 0.0, 0.0]],
        2000,
        20,
    );
    let (mut simulation, party, _) = setup_party(
        &content,
        [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let enemies = field_spawn(&mut simulation, &content, 2);
    assert_eq!(enemies.len(), 2);
    simulation
        .set_party_hunting_mode(PartyHuntingMode::Camp)
        .unwrap();
    simulation.set_autonomous_hunting_enabled(true).unwrap();
    let mut first_target = None;
    let mut saw_recovery = false;
    let mut second_target = None;

    for tick in 0..1500 {
        let (los, spatial, _) = adapter_inputs(&simulation, &content, LineOfSight::Clear);
        let training = if tick == 0 {
            vec![TrainingCommand::Damage {
                source: party[0],
                target: party[1],
                amount: 60,
            }]
        } else {
            Vec::new()
        };
        simulation
            .advance_autonomous_combat_tick_with_training_and_spatial(
                &content,
                &[],
                &[],
                &training,
                &los,
                &spatial,
            )
            .unwrap();

        match simulation.autonomous_hunting_state() {
            AutonomousHuntingState::Fight => {
                let target = simulation.autonomous_hunting_target();
                if first_target.is_none() {
                    first_target = target;
                } else if target != first_target {
                    second_target = target;
                }
            }
            AutonomousHuntingState::Recover => saw_recovery = true,
            _ => {}
        }
        let updates = simulation
            .npc_movement_intents()
            .into_iter()
            .filter_map(|intent| {
                let current = simulation.world().entity(intent.actor())?.position();
                let destination = intent.destination()?;
                let distance = current.distance_to(destination);
                if distance <= 0.15 {
                    return Some((intent.actor(), destination));
                }
                let ratio = (0.15 / distance) as f32;
                Some((
                    intent.actor(),
                    WorldPosition::try_new(
                        current.x() + (destination.x() - current.x()) * ratio,
                        current.y() + (destination.y() - current.y()) * ratio,
                        current.z() + (destination.z() - current.z()) * ratio,
                    )
                    .unwrap(),
                ))
            })
            .collect::<Vec<_>>();
        if !updates.is_empty() {
            simulation.commit_space_positions(&updates).unwrap();
        }
        if first_target.is_some()
            && second_target.is_some()
            && saw_recovery
            && simulation
                .combat_report()
                .is_some_and(|report| report.outcome() == CombatOutcome::Victory)
        {
            break;
        }
    }
    assert!(saw_recovery, "the damaged tank should trigger recovery");
    assert!(first_target.is_some());
    assert!(second_target.is_some());
    assert_ne!(first_target, second_target);
}

#[test]
fn move_with_player_search_uses_the_current_player_position_and_wait_stops_new_pulls() {
    let content = content(
        &["slime", "slime"],
        &[[20.0, 0.0, 0.0], [30.0, 0.0, 0.0]],
        2000,
        100,
    );
    let (mut simulation, party, _) = setup_party(
        &content,
        [
            [0.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let enemies = field_spawn(&mut simulation, &content, 2);
    simulation
        .commit_space_positions(
            &party
                .iter()
                .enumerate()
                .map(|(index, actor)| {
                    (
                        *actor,
                        WorldPosition::try_new(
                            20.0 - index as f32,
                            0.0,
                            if index == 0 { 0.0 } else { index as f32 },
                        )
                        .unwrap(),
                    )
                })
                .collect::<Vec<_>>(),
        )
        .unwrap();
    simulation
        .set_party_hunting_mode(PartyHuntingMode::MoveWithPlayer)
        .unwrap();
    simulation.set_autonomous_hunting_enabled(true).unwrap();
    let (los, spatial, _) = adapter_inputs(&simulation, &content, LineOfSight::Clear);
    simulation
        .advance_autonomous_combat_tick_with_spatial(&content, &[], &los, &spatial)
        .unwrap();
    assert_eq!(
        simulation.autonomous_hunting_state(),
        AutonomousHuntingState::Fight
    );
    assert_eq!(simulation.autonomous_hunting_target(), Some(enemies[0]));
    assert!(simulation.combat_session_summary().is_some());

    simulation
        .set_party_order(&content, PartyOrder::Wait)
        .unwrap();
    assert!(!simulation.autonomous_hunting_enabled());
    assert!(simulation.request_combat_retreat());
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert!(simulation.combat_session_summary().is_none());
    assert_eq!(
        simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Retreat
    );
}

#[test]
fn passive_monster_patrol_uses_only_reachable_candidates_near_its_home_anchor() {
    let content = content(&["slime"], &[[5.0, 0.0, 0.0]], 1000, 100);
    let (mut simulation, _, _) = setup_party(
        &content,
        [
            [0.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let spawned = field_spawn(&mut simulation, &content, 1);
    let [slime] = spawned.as_slice() else {
        panic!("expected one slime");
    };
    let home = simulation.world().entity(*slime).unwrap().position();
    for _ in 0..59 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    let (los, spatial, queries) = adapter_inputs(&simulation, &content, LineOfSight::Clear);
    assert!(queries.iter().any(|query| {
        query.actor() == *slime && query.target() == *slime && query.candidates().len() == 8
    }));
    simulation
        .advance_autonomous_combat_tick_with_spatial(&content, &[], &los, &spatial)
        .unwrap();
    let action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == *slime)
        .unwrap();
    let destination = action.movement().destination().unwrap();
    assert!(home.distance_to(destination) <= 2.01);
    assert_eq!(
        action.movement().kind(),
        healer_duty_core::NpcMovementKind::Reposition
    );
}

#[test]
fn retreat_requires_grace_and_a_clear_detection_window_before_natural_aggro_rearms() {
    let content = content(&["forest_wolf"], &[[6.0, 0.0, 0.0]], 1000, 100);
    let (mut simulation, party, party_assignments) = setup_party(
        &content,
        [
            [0.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [-2.0, 0.0, 2.0],
            [-2.0, 0.0, -2.0],
        ],
    );
    let spawned = field_spawn(&mut simulation, &content, 1);
    let [wolf] = spawned.as_slice() else {
        panic!("expected one wolf");
    };
    let enemy_assignment = simulation
        .field_actor_registration(*wolf)
        .unwrap()
        .assignment()
        .unwrap()
        .clone();
    let mut assignments = party_assignments;
    assignments.push(enemy_assignment);
    simulation
        .start_autonomous_combat_session(&content, &party, &[*wolf], &assignments)
        .unwrap();
    assert!(simulation.request_combat_retreat());
    let mut near_los = LineOfSightResults::new();
    for ally in party {
        near_los.clear(*wolf, ally);
    }
    simulation
        .advance_combat_tick(&content, &[], &near_los)
        .unwrap();
    assert_eq!(
        simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Retreat
    );
    assert!(simulation.combat_session_summary().is_none());

    simulation
        .commit_space_positions(
            &party
                .iter()
                .enumerate()
                .map(|(index, actor)| {
                    (
                        *actor,
                        WorldPosition::try_new(30.0 + index as f32, 0.0, 0.0).unwrap(),
                    )
                })
                .collect::<Vec<_>>(),
        )
        .unwrap();
    for _ in 0..80 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    assert!(simulation.combat_session_summary().is_none());

    simulation
        .commit_space_positions(
            &party
                .iter()
                .enumerate()
                .map(|(index, actor)| {
                    (
                        *actor,
                        WorldPosition::try_new(index as f32 * 0.5, 0.0, 0.0).unwrap(),
                    )
                })
                .collect::<Vec<_>>(),
        )
        .unwrap();
    let mut renewed_los = LineOfSightResults::new();
    for ally in party {
        renewed_los.clear(*wolf, ally);
    }
    simulation
        .advance_combat_tick(&content, &[], &renewed_los)
        .unwrap();
    assert!(simulation.combat_session_summary().is_some());
}
