use healer_duty_core::{
    CombatEvent, CombatOutcome, CombatRequest, ContentPack, DiagnosticCommand, EntityId, Faction,
    Health, LineOfSight, LineOfSightResults, Mana, NpcAction, NpcAiState, NpcAssignment,
    NpcMovementKind, NpcRole, Simulation, WorldPosition,
};

const VALID_ROLE_CONTENT: &str = r#"
{
  "effects": [{"id":"strike_effect","kind":"damage","amount":10}],
  "skills": [{"id":"tank_strike","effect_id":"strike_effect","target":"hostile","range_m":2,"requires_line_of_sight":true,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":20,"gcd_ticks":20,"recovery_ticks":5,"interrupt_on_movement":false}],
  "npc_roles": [{"role":"tank","attack_skill":"tank_strike","preferred_range_m":2}]
}
"#;

#[test]
fn npc_content_rejects_an_unknown_role_with_its_json_path() {
    let source = VALID_ROLE_CONTENT.replace("\"role\":\"tank\"", "\"role\":\"medic\"");
    let error = ContentPack::load_json("roles.json", &source).unwrap_err();

    assert!(error.to_string().contains("$.npc_roles[0].role"), "{error}");
    assert!(error.to_string().contains("medic"), "{error}");
}

#[test]
fn npc_content_rejects_a_missing_skill_reference() {
    let source = VALID_ROLE_CONTENT.replace(
        "\"attack_skill\":\"tank_strike\"",
        "\"attack_skill\":\"missing_strike\"",
    );
    let error = ContentPack::load_json("roles.json", &source).unwrap_err();

    assert!(
        error.to_string().contains("$.npc_roles[0].attack_skill"),
        "{error}"
    );
    assert!(error.to_string().contains("missing_strike"), "{error}");
}

#[test]
fn npc_content_rejects_a_zero_preferred_distance() {
    let source = VALID_ROLE_CONTENT.replace("\"preferred_range_m\":2", "\"preferred_range_m\":0");
    let error = ContentPack::load_json("roles.json", &source).unwrap_err();

    assert!(error.to_string().contains("preferred_range_m"), "{error}");
}

struct Fixture {
    content: ContentPack,
    simulation: Simulation,
    player: EntityId,
    tank: EntityId,
    melee: EntityId,
    mage: EntityId,
    enemy: EntityId,
}

fn fixture() -> Fixture {
    fixture_with_mage_mana(100)
}

fn fixture_with_mage_mana(mage_mp: u32) -> Fixture {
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
        WorldPosition::try_new(0.0, 0.0, 5.0).unwrap(),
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
        Mana::new(0, 0),
        WorldPosition::try_new(1.0, 0.0, 1.0).unwrap(),
    );
    let mage = spawn(
        Faction::Ally,
        Health::new(120, 120),
        Mana::new(mage_mp, 100),
        WorldPosition::try_new(7.0, 0.0, 0.0).unwrap(),
    );
    let enemy = spawn(
        Faction::Enemy,
        Health::new(750, 750),
        Mana::new(0, 0),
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
    Fixture {
        content,
        simulation,
        player,
        tank,
        melee,
        mage,
        enemy,
    }
}

fn clear_los(fixture: &Fixture) -> LineOfSightResults {
    let mut los = LineOfSightResults::new();
    let ids = [
        fixture.player,
        fixture.tank,
        fixture.melee,
        fixture.mage,
        fixture.enemy,
    ];
    for source in ids {
        for target in ids {
            if source != target {
                los.clear(source, target);
            }
        }
    }
    los
}

struct MultiEnemyFixture {
    content: ContentPack,
    simulation: Simulation,
    player: EntityId,
    melee: EntityId,
    first_enemy: EntityId,
    second_enemy: EntityId,
    actors: Vec<EntityId>,
}

fn multi_enemy_fixture() -> MultiEnemyFixture {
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
        Mana::new(0, 0),
        WorldPosition::try_new(1.0, 0.0, 1.0).unwrap(),
    );
    let mage = spawn(
        Faction::Ally,
        Health::new(120, 120),
        Mana::new(100, 100),
        WorldPosition::try_new(7.0, 0.0, 0.0).unwrap(),
    );
    let first_enemy = spawn(
        Faction::Enemy,
        Health::new(100, 100),
        Mana::new(100, 100),
        WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
    );
    let second_enemy = spawn(
        Faction::Enemy,
        Health::new(1_000, 1_000),
        Mana::new(100, 100),
        WorldPosition::try_new(1.5, 0.0, 0.5).unwrap(),
    );
    let actors = vec![player, tank, melee, mage, first_enemy, second_enemy];
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(player)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(player)),
        NpcAssignment::new(first_enemy, NpcRole::Enemy, None),
        NpcAssignment::new(second_enemy, NpcRole::Enemy, None),
    ];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank, melee, mage],
            &[first_enemy, second_enemy],
            &assignments,
        )
        .unwrap();
    MultiEnemyFixture {
        content,
        simulation,
        player,
        melee,
        first_enemy,
        second_enemy,
        actors,
    }
}

fn multi_enemy_normal_attack_trace() -> Vec<(u64, EntityId, EntityId, String)> {
    let mut fixture = multi_enemy_fixture();
    let mut los = LineOfSightResults::new();
    for source in &fixture.actors {
        for target in &fixture.actors {
            if source != target {
                los.clear(*source, *target);
            }
        }
    }
    let mut trace = Vec::new();

    let first = fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();
    assert!(!first.combat_events().iter().any(|event| {
        matches!(event, CombatEvent::NormalAttackResolved { actor, .. } if *actor == fixture.player)
    }));

    let duplicate_order = fixture
        .simulation
        .advance_autonomous_combat_tick(
            &fixture.content,
            &[
                CombatRequest::normal_attack(fixture.player, fixture.first_enemy),
                CombatRequest::normal_attack(fixture.player, fixture.first_enemy),
            ],
            &los,
        )
        .unwrap();
    let player_attempts = duplicate_order
        .combat_events()
        .iter()
        .filter(|event| {
            matches!(event, CombatEvent::NormalAttackResolved { actor, .. } if *actor == fixture.player)
        })
        .count();
    assert_eq!(
        player_attempts, 1,
        "same-tick duplicate order made multiple attempts"
    );

    for event in duplicate_order.combat_events() {
        if let CombatEvent::NormalAttackResolved {
            actor,
            target,
            kind,
            ..
        } = event
        {
            trace.push((
                fixture.simulation.tick(),
                *actor,
                *target,
                format!("{kind:?}"),
            ));
        }
    }

    let death_tick = fixture
        .simulation
        .advance_autonomous_combat_tick_with_training(
            &fixture.content,
            &[],
            &[DiagnosticCommand::Damage {
                target: fixture.first_enemy,
                amount: 1_000,
            }],
            &[],
            &los,
        )
        .unwrap();
    assert!(
        !fixture
            .simulation
            .world()
            .entity(fixture.first_enemy)
            .unwrap()
            .is_alive()
    );
    assert!(!death_tick.combat_events().iter().any(|event| {
        matches!(event, CombatEvent::NormalAttackResolved { target, .. } if *target == fixture.first_enemy)
    }));

    let mut second_enemy_attacks = Vec::new();
    let mut target_switched = false;
    for _ in 0..60 {
        let result = fixture
            .simulation
            .advance_autonomous_combat_tick(&fixture.content, &[], &los)
            .unwrap();
        let mut actors_this_tick = Vec::new();
        for event in result.combat_events() {
            if let CombatEvent::NormalAttackResolved {
                actor,
                target,
                kind,
                ..
            } = event
            {
                assert_ne!(
                    *target, fixture.first_enemy,
                    "a dead target received a later attack"
                );
                assert!(
                    !actors_this_tick.contains(actor),
                    "actor {} made more than one normal attack in tick {}",
                    actor.as_u64(),
                    fixture.simulation.tick()
                );
                actors_this_tick.push(*actor);
                trace.push((
                    fixture.simulation.tick(),
                    *actor,
                    *target,
                    format!("{kind:?}"),
                ));
                if *actor == fixture.melee && *target == fixture.second_enemy {
                    second_enemy_attacks.push(fixture.simulation.tick());
                }
            }
        }
        target_switched |= action_for(&fixture.simulation.npc_actions(), fixture.melee).target()
            == Some(fixture.second_enemy);
        if second_enemy_attacks.len() >= 2 {
            break;
        }
    }
    assert!(
        target_switched,
        "melee did not retarget the surviving enemy"
    );
    assert!(
        second_enemy_attacks.len() >= 2,
        "melee did not continue attacking the surviving enemy"
    );
    assert!(
        second_enemy_attacks
            .windows(2)
            .all(|ticks| ticks[1] - ticks[0] >= 20),
        "normal attacks exceeded the configured repeat cadence: {second_enemy_attacks:?}"
    );
    trace
}

fn action_for(actions: &[NpcAction], actor: EntityId) -> &NpcAction {
    actions
        .iter()
        .find(|action| action.actor() == actor)
        .unwrap()
}

#[test]
fn ai_roles_use_common_skill_requests_and_enemy_targets_tank() {
    let mut fixture = fixture();
    assert_eq!(
        fixture.simulation.threat_target(fixture.enemy),
        Some(fixture.tank)
    );

    let tick = fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &clear_los(&fixture))
        .unwrap();

    assert!(tick.combat_events().contains(&CombatEvent::CastCompleted {
        actor: fixture.tank,
        target: fixture.enemy,
        skill_id: "taunt".to_owned(),
        skill_rank: 1,
    }));
    assert!(tick.combat_events().iter().any(|event| {
        matches!(
            event,
            CombatEvent::NormalAttackResolved {
                actor,
                target,
                ..
            } if *actor == fixture.melee && *target == fixture.enemy
        )
    }));
    assert!(tick.combat_events().contains(&CombatEvent::CastStarted {
        actor: fixture.mage,
        target: fixture.enemy,
        skill_id: "magic_bolt".to_owned(),
        skill_rank: 1,
        completes_at_tick: 21,
    }));
    assert!(tick.combat_events().iter().any(|event| {
        matches!(
            event,
            CombatEvent::NormalAttackResolved {
                actor,
                target,
                ..
            } if *actor == fixture.enemy && *target == fixture.tank
        )
    }));
    assert_eq!(
        fixture.simulation.threat_target(fixture.enemy),
        Some(fixture.tank)
    );
    assert_eq!(
        action_for(&fixture.simulation.npc_actions(), fixture.mage).state(),
        NpcAiState::Act
    );
    assert!(
        !tick.combat_rejections().iter().any(
            |rejection| rejection.actor() == fixture.tank || rejection.actor() == fixture.melee
        )
    );
}

#[test]
fn npc_and_enemy_normal_attacks_run_in_the_session_damage_hp_and_emit_attack_kind() {
    let mut fixture = fixture();
    let starting_tank_hp = fixture
        .simulation
        .world()
        .entity(fixture.tank)
        .unwrap()
        .current_hp();
    let mut normal_attacks = Vec::new();
    let mut damaged_tank = false;

    for _ in 0..180 {
        let tick = fixture
            .simulation
            .advance_autonomous_combat_tick(&fixture.content, &[], &clear_los(&fixture))
            .unwrap();
        normal_attacks.extend(tick.combat_events().iter().filter_map(|event| match event {
            CombatEvent::NormalAttackResolved {
                actor,
                target,
                kind,
                effective_damage,
            } => Some((*actor, *target, *kind, *effective_damage)),
            _ => None,
        }));
        damaged_tank |= tick.events().iter().any(|event| {
            matches!(
                event,
                healer_duty_core::SimulationEvent::Damaged { target, effective, .. }
                    if *target == fixture.tank && *effective > 0
            )
        });
        if !fixture.simulation.combat_active() {
            break;
        }
    }

    assert!(
        normal_attacks
            .iter()
            .any(|(actor, _, _, _)| *actor == fixture.enemy),
        "the session enemy should use the normal attack resolver"
    );
    assert!(
        normal_attacks
            .iter()
            .any(|(actor, _, _, _)| *actor == fixture.melee || *actor == fixture.tank),
        "a party NPC should use the normal attack resolver"
    );
    assert!(
        damaged_tank,
        "normal enemy attacks should flow through HP damage"
    );
    assert!(
        normal_attacks.iter().any(|(actor, target, _, damage)| {
            *actor == fixture.enemy
                && *target == fixture.tank
                && damage.is_some_and(|amount| amount > 0)
        }),
        "the enemy normal attack event should report effective damage against the tank"
    );
    assert!(
        fixture
            .simulation
            .world()
            .entity(fixture.tank)
            .unwrap()
            .current_hp()
            < starting_tank_hp
    );
}

#[test]
fn multi_enemy_normal_attack_orders_retarget_and_replay_without_duplicate_attempts() {
    let first = multi_enemy_normal_attack_trace();
    let replay = multi_enemy_normal_attack_trace();

    assert_eq!(first, replay);
}

#[test]
fn stop_normal_attack_suppresses_enemy_auto_attack_until_its_target_changes() {
    let mut fixture = fixture();
    fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &clear_los(&fixture))
        .unwrap();
    let actions = fixture.simulation.npc_actions();
    let enemy_action = action_for(&actions, fixture.enemy);
    assert_eq!(enemy_action.target(), Some(fixture.tank));

    let stopped = fixture
        .simulation
        .advance_autonomous_combat_tick(
            &fixture.content,
            &[CombatRequest::stop_normal_attack(fixture.enemy)],
            &clear_los(&fixture),
        )
        .unwrap();
    assert!(!stopped
        .combat_events()
        .iter()
        .any(|event| matches!(event, CombatEvent::NormalAttackResolved { actor, .. } if *actor == fixture.enemy)));

    for _ in 0..40 {
        let tick = fixture
            .simulation
            .advance_autonomous_combat_tick(&fixture.content, &[], &clear_los(&fixture))
            .unwrap();
        assert!(!tick.combat_events().iter().any(|event| {
            matches!(event, CombatEvent::NormalAttackResolved { actor, .. } if *actor == fixture.enemy)
        }));
        if !fixture.simulation.combat_active() {
            break;
        }
    }
}

#[test]
fn tank_uses_its_configured_defense_skill_from_its_own_health_observation() {
    let mut fixture = fixture();
    fixture
        .simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: fixture.tank,
            amount: 70,
        }])
        .unwrap();

    let tick = fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &clear_los(&fixture))
        .unwrap();

    assert!(tick.combat_events().contains(&CombatEvent::CastCompleted {
        actor: fixture.tank,
        target: fixture.tank,
        skill_id: "tank_guard".to_owned(),
        skill_rank: 1,
    }));
    let actions = fixture.simulation.npc_actions();
    assert_eq!(
        action_for(&actions, fixture.tank).reason(),
        "自身HP低下に応じて防御"
    );
}

#[test]
fn retreat_stops_attacks_clears_threat_and_restores_following() {
    let mut fixture = fixture();
    let los = clear_los(&fixture);
    fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();
    assert_eq!(
        fixture
            .simulation
            .combat_status(fixture.mage)
            .unwrap()
            .cast()
            .unwrap()
            .skill_id(),
        "magic_bolt"
    );

    assert!(fixture.simulation.request_combat_retreat());
    assert!(
        fixture
            .simulation
            .npc_movement_intents()
            .iter()
            .filter(|intent| intent.role() != NpcRole::Enemy)
            .all(|intent| intent.kind() == NpcMovementKind::Follow)
    );
    let tank_hp_before_retreat_tick = fixture
        .simulation
        .world()
        .entity(fixture.tank)
        .unwrap()
        .current_hp();
    let player_mp_before_retreat_tick = fixture
        .simulation
        .combat_status(fixture.player)
        .unwrap()
        .current_mp();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick(
            &fixture.content,
            &[CombatRequest::use_skill(
                fixture.player,
                fixture.tank,
                "quick_heal",
            )],
            &los,
        )
        .unwrap();

    assert!(fixture.simulation.combat_session_summary().is_none());
    assert_eq!(
        fixture.simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Retreat
    );
    assert_eq!(
        fixture
            .simulation
            .world()
            .entity(fixture.tank)
            .unwrap()
            .current_hp(),
        tank_hp_before_retreat_tick
    );
    assert_eq!(
        fixture
            .simulation
            .combat_status(fixture.player)
            .unwrap()
            .current_mp(),
        player_mp_before_retreat_tick
    );
    assert!(!result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastStarted { actor, skill_id, .. }
            | CombatEvent::CastCompleted { actor, skill_id, .. }
            if *actor == fixture.player && skill_id == "quick_heal"
    )));
    assert_eq!(fixture.simulation.threat_target(fixture.enemy), None);
    assert!(result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled { actor, reason: healer_duty_core::CastCancelReason::SessionEnded, .. }
            if *actor == fixture.mage
    )));
    assert!(
        fixture
            .simulation
            .npc_movement_intents()
            .iter()
            .filter(|intent| intent.role() == NpcRole::Enemy)
            .all(|intent| intent.kind() == NpcMovementKind::Stop)
    );
}

#[test]
fn target_knockout_clears_its_movement_before_the_next_ai_decision() {
    let mut fixture = fixture();
    let los = clear_los(&fixture);
    fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();
    let result = fixture
        .simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: fixture.enemy,
            amount: 750,
        }])
        .unwrap();

    assert_eq!(result.snapshot().entities().len(), 5);
    assert!(fixture.simulation.combat_session_summary().is_none());
    assert_eq!(
        fixture.simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Victory
    );
    assert_eq!(fixture.simulation.threat_target(fixture.enemy), None);
    assert!(
        fixture
            .simulation
            .npc_movement_intents()
            .iter()
            .filter(|intent| intent.role() != NpcRole::Enemy)
            .all(|intent| intent.kind() == NpcMovementKind::Follow)
    );
}

#[test]
fn tank_knockout_keeps_dps_focus_and_enemy_acquires_an_unthreatened_survivor() {
    let mut fixture = fixture();
    let los = clear_los(&fixture);
    fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();
    fixture
        .simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: fixture.tank,
            amount: 180,
        }])
        .unwrap();

    fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();

    let actions = fixture.simulation.npc_actions();
    assert_eq!(
        action_for(&actions, fixture.tank).state(),
        NpcAiState::KnockedOut
    );
    assert_eq!(
        action_for(&actions, fixture.melee).target(),
        Some(fixture.enemy)
    );
    assert_eq!(
        action_for(&actions, fixture.mage).target(),
        Some(fixture.enemy)
    );

    fixture
        .simulation
        .advance_diagnostic_tick(&[
            DiagnosticCommand::Damage {
                target: fixture.melee,
                amount: 110,
            },
            DiagnosticCommand::Damage {
                target: fixture.mage,
                amount: 120,
            },
        ])
        .unwrap();
    fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();
    assert_eq!(
        fixture.simulation.threat_target(fixture.enemy),
        Some(fixture.player)
    );
}

#[test]
fn identical_inputs_and_actor_order_produce_identical_ai_actions() {
    let mut first = fixture();
    let mut second = fixture();
    let first_los = clear_los(&first);
    let second_los = clear_los(&second);

    for _ in 0..24 {
        first
            .simulation
            .advance_autonomous_combat_tick(&first.content, &[], &first_los)
            .unwrap();
        second
            .simulation
            .advance_autonomous_combat_tick(&second.content, &[], &second_los)
            .unwrap();
        assert_eq!(
            first.simulation.npc_actions(),
            second.simulation.npc_actions()
        );
    }
}

#[test]
fn mage_moves_to_reacquire_a_blocked_line_of_sight() {
    let mut fixture = fixture();
    let mut los = clear_los(&fixture);
    los.set(fixture.mage, fixture.enemy, LineOfSight::Blocked);

    let tick = fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();

    let actions = fixture.simulation.npc_actions();
    let mage_action = action_for(&actions, fixture.mage);
    assert_eq!(mage_action.state(), NpcAiState::Reposition);
    assert_eq!(mage_action.movement().kind(), NpcMovementKind::Reposition);
    assert_eq!(mage_action.movement().target(), Some(fixture.enemy));
    assert!(!tick.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastStarted { actor, skill_id, .. } if *actor == fixture.mage && skill_id == "magic_bolt"
    )));
}

#[test]
fn casting_npc_stops_and_mage_restores_mp_through_its_configured_skill() {
    let mut fixture = fixture();
    let los = clear_los(&fixture);
    let first = fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();
    assert!(first.combat_events().contains(&CombatEvent::CastStarted {
        actor: fixture.mage,
        target: fixture.enemy,
        skill_id: "magic_bolt".to_owned(),
        skill_rank: 1,
        completes_at_tick: 21,
    }));

    for _ in 0..4 {
        fixture
            .simulation
            .advance_autonomous_combat_tick(&fixture.content, &[], &los)
            .unwrap();
    }
    let actions = fixture.simulation.npc_actions();
    let mage_action = action_for(&actions, fixture.mage);
    assert_eq!(mage_action.state(), NpcAiState::Wait);
    assert_eq!(mage_action.movement().kind(), NpcMovementKind::Stop);
    assert_eq!(
        fixture
            .simulation
            .combat_status(fixture.mage)
            .unwrap()
            .cast()
            .unwrap()
            .skill_id(),
        "magic_bolt"
    );

    let mut empty_mana = fixture_with_mage_mana(0);
    let los = clear_los(&empty_mana);
    let meditation = empty_mana
        .simulation
        .advance_autonomous_combat_tick(&empty_mana.content, &[], &los)
        .unwrap();
    assert!(
        meditation
            .combat_events()
            .contains(&CombatEvent::CastCompleted {
                actor: empty_mana.mage,
                target: empty_mana.mage,
                skill_id: "meditation".to_owned(),
                skill_rank: 1,
            })
    );
    assert_eq!(
        empty_mana
            .simulation
            .combat_status(empty_mana.mage)
            .unwrap()
            .current_mp(),
        30
    );
}

#[test]
fn reset_clears_autonomous_runtime_and_allows_a_new_session() {
    let mut fixture = fixture();
    let los = clear_los(&fixture);
    fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();
    assert!(fixture.simulation.request_combat_retreat());
    fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();
    assert!(fixture.simulation.combat_report().is_some());

    fixture
        .simulation
        .set_practice_access(true, &fixture.content);
    fixture.simulation.reset_training_state();
    assert!(fixture.simulation.combat_report().is_none());
    assert!(fixture.simulation.combat_session_summary().is_none());
    assert!(fixture.simulation.npc_actions().is_empty());
    assert_eq!(fixture.simulation.threat_target(fixture.enemy), None);

    let allies = [fixture.player, fixture.tank, fixture.melee, fixture.mage];
    let enemies = [fixture.enemy];
    let assignments = [
        NpcAssignment::new(fixture.tank, NpcRole::Tank, Some(fixture.player)),
        NpcAssignment::new(fixture.melee, NpcRole::Melee, Some(fixture.player)),
        NpcAssignment::new(fixture.mage, NpcRole::Mage, Some(fixture.player)),
        NpcAssignment::new(fixture.enemy, NpcRole::Enemy, None),
    ];
    fixture
        .simulation
        .start_autonomous_combat_session(&fixture.content, &allies, &enemies, &assignments)
        .unwrap();
    fixture
        .simulation
        .advance_autonomous_combat_tick(&fixture.content, &[], &los)
        .unwrap();
    assert!(fixture.simulation.combat_session_summary().is_some());
    assert!(fixture.simulation.combat_report().is_none());
    assert_eq!(
        fixture.simulation.threat_target(fixture.enemy),
        Some(fixture.tank)
    );
}
