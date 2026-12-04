use healer_duty_core::{
    AreaTargetShape, CombatEvent, CombatOutcome, CombatRequest, ContentPack, DiagnosticCommand,
    EntityId, Faction, FieldActorIdentity, FieldActorKind, Health, InternalEffectEvent,
    LineOfSight, LineOfSightResults, Mana, NpcAssignment, NpcRole, PartyOrder, Simulation,
    TrainingCommand, WorldPosition,
};

fn clear_los(ids: &[EntityId]) -> LineOfSightResults {
    let mut los = LineOfSightResults::new();
    for source in ids {
        for target in ids {
            if source != target {
                los.set(*source, *target, LineOfSight::Clear);
            }
        }
    }
    los
}

#[test]
fn circle_cast_uses_shared_snapshot_los_shield_threat_and_report_path() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let spawn = |simulation: &mut Simulation, faction, health, position| {
        simulation
            .spawn_entity_with_state(health, Mana::default(), faction, position)
            .unwrap()
    };
    let shielded_edge = spawn(
        &mut simulation,
        Faction::Ally,
        Health::new(100, 100),
        WorldPosition::try_new(3.0, 0.0, 4.0).unwrap(),
    );
    let visible_inside = spawn(
        &mut simulation,
        Faction::Ally,
        Health::new(100, 100),
        WorldPosition::try_new(3.0, 0.0, 3.0).unwrap(),
    );
    let blocked_inside = spawn(
        &mut simulation,
        Faction::Ally,
        Health::new(100, 100),
        WorldPosition::try_new(-3.0, 0.0, 3.0).unwrap(),
    );
    let outside = spawn(
        &mut simulation,
        Faction::Ally,
        Health::new(100, 100),
        WorldPosition::try_new(5.1, 0.0, 0.0).unwrap(),
    );
    let evading_player = spawn(
        &mut simulation,
        Faction::Ally,
        Health::new(100, 100),
        WorldPosition::try_new(0.0, 0.0, 4.0).unwrap(),
    );
    let boss = simulation
        .spawn_entity_with_state(
            Health::new(600, 600),
            Mana::new(80, 80),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    let allies = [
        shielded_edge,
        visible_inside,
        blocked_inside,
        outside,
        evading_player,
    ];
    let ids = [
        shielded_edge,
        visible_inside,
        blocked_inside,
        outside,
        evading_player,
        boss,
    ];
    let mut los = clear_los(&ids);
    simulation.start_combat_session(&allies, &[boss]).unwrap();

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[CombatRequest::use_skill(
                boss,
                shielded_edge,
                "guardian_quake",
            )],
            &[],
            &[TrainingCommand::ApplyStatus {
                source: shielded_edge,
                target: shielded_edge,
                status_id: "barrier".to_owned(),
            }],
            &los,
        )
        .unwrap();
    let warning = simulation.telegraph_visuals();
    assert_eq!(warning.len(), 1);
    assert_eq!(warning[0].center(), WorldPosition::ZERO);
    assert_eq!(warning[0].shape(), AreaTargetShape::Circle { radius_m: 5 });
    let perceived = simulation
        .perceived_telegraphs(shielded_edge, &content)
        .unwrap();
    assert_eq!(perceived.len(), 1);
    assert_eq!(
        perceived[0].visual().shape(),
        AreaTargetShape::Circle { radius_m: 5 }
    );
    assert_eq!(perceived[0].remaining_ticks(), None);
    assert_eq!(perceived[0].impact_tick(), None);
    assert_eq!(perceived[0].skill_name(), None);
    assert_eq!(perceived[0].base_damage(), None);

    simulation
        .commit_space_positions(&[(
            evading_player,
            WorldPosition::try_new(0.0, 0.0, 5.1).unwrap(),
        )])
        .unwrap();

    for _ in 0..39 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    los.block(boss, blocked_inside);
    let impact = simulation.advance_combat_tick(&content, &[], &los).unwrap();

    assert!(impact.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCompleted { actor, skill_id, .. }
            if *actor == boss && skill_id == "guardian_quake"
    )));
    assert!(impact.internal_effects().iter().any(|event| matches!(
        event,
        InternalEffectEvent::ShieldAbsorbed { target, amount: 28, .. }
            if *target == shielded_edge
    )));
    assert_eq!(
        simulation
            .world()
            .entity(shielded_edge)
            .unwrap()
            .current_hp(),
        100
    );
    assert_eq!(
        simulation
            .world()
            .entity(visible_inside)
            .unwrap()
            .current_hp(),
        72
    );
    assert_eq!(
        simulation
            .world()
            .entity(blocked_inside)
            .unwrap()
            .current_hp(),
        100
    );
    assert_eq!(
        simulation.world().entity(outside).unwrap().current_hp(),
        100
    );
    assert_eq!(
        simulation
            .world()
            .entity(evading_player)
            .unwrap()
            .current_hp(),
        100
    );
    assert!(simulation.threat_for_internal(boss, visible_inside) > 0);
    assert_eq!(simulation.combat_status(boss).unwrap().current_mp(), 64);
    assert_eq!(
        simulation
            .combat_status(boss)
            .unwrap()
            .cooldown_remaining_ticks("guardian_quake"),
        100
    );
    assert!(simulation.telegraph_visuals().is_empty());

    assert!(simulation.request_combat_retreat());
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    let report = simulation.combat_report().unwrap();
    assert_eq!(report.outcome(), CombatOutcome::Retreat);
    assert_eq!(report.actor_report(boss).unwrap().damage_dealt(), 28);
    assert_eq!(
        report
            .actor_report(shielded_edge)
            .unwrap()
            .shield_absorbed(),
        28
    );
}

fn configured_guardian() -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    LineOfSightResults,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .configure_boss_encounter(&content, "forest_guardian")
        .unwrap();
    simulation
        .set_boss_spawn_candidates(&content, "forest_guardian", &[0])
        .unwrap();
    simulation
        .set_boss_summon_candidates(&content, "forest_guardian", &[0, 1])
        .unwrap();
    let guardian = simulation.boss_actor("forest_guardian").unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    let ids = [player, guardian];
    let los = clear_los(&ids);
    simulation
        .start_combat_session(&[player], &[guardian])
        .unwrap();
    (content, simulation, player, guardian, los)
}

#[test]
fn summon_candidates_are_requested_before_same_tick_phase_entry() {
    let (content, mut simulation, player, guardian, los) = configured_guardian();
    assert!(simulation.boss_summon_candidates_due(&content, "forest_guardian"));

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 300,
            }],
            &los,
        )
        .unwrap();

    assert_eq!(simulation.boss_summon_actors("forest_guardian").len(), 2);
    assert!(!simulation.boss_summon_candidates_due(&content, "forest_guardian"));
}

#[test]
fn guardian_phase_thresholds_are_inclusive_monotonic_and_emit_ordered_entries() {
    let (content, mut simulation, player, guardian, los) = configured_guardian();
    let crossed_half = simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 300,
            }],
            &los,
        )
        .unwrap();
    assert_eq!(simulation.boss_phase_index("forest_guardian"), Some(1));
    assert!(crossed_half.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::BossPhaseChanged { actor, phase_name, .. }
            if *actor == guardian && phase_name == "毒気"
    )));
    let perceived = simulation
        .project_combat_feedback(player, &crossed_half, &content)
        .unwrap();
    let phase_feedback = perceived
        .iter()
        .find(|event| event.kind().as_str() == "boss_phase_changed")
        .unwrap();
    assert_eq!(phase_feedback.phase_name(), Some("毒気"));
    assert_eq!(phase_feedback.amount(), None);

    let crossed_twenty = simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 180,
            }],
            &los,
        )
        .unwrap();
    assert_eq!(simulation.boss_phase_index("forest_guardian"), Some(2));
    assert!(crossed_twenty.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::BossPhaseChanged { actor, phase_name, .. }
            if *actor == guardian && phase_name == "激昂"
    )));
    assert_eq!(
        simulation.world().entity(guardian).unwrap().current_hp(),
        120
    );

    let no_reverse = simulation
        .advance_combat_tick_with_diagnostics(
            &content,
            &[],
            &[DiagnosticCommand::Heal {
                target: guardian,
                amount: 100,
            }],
            &los,
        )
        .unwrap();
    assert_eq!(simulation.boss_phase_index("forest_guardian"), Some(2));
    assert!(!no_reverse.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::BossPhaseChanged { actor, .. } if *actor == guardian
    )));
}

#[test]
fn guardian_crossing_both_thresholds_enters_each_phase_once_in_order() {
    let (content, mut simulation, player, guardian, los) = configured_guardian();
    let crossed = simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 480,
            }],
            &los,
        )
        .unwrap();
    let entries = crossed
        .combat_events()
        .iter()
        .filter_map(|event| match event {
            CombatEvent::BossPhaseChanged { phase_name, .. } => Some(phase_name.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(entries, ["毒気", "激昂"]);
    assert_eq!(simulation.boss_phase_index("forest_guardian"), Some(2));
    assert_eq!(simulation.boss_summon_actors("forest_guardian").len(), 2);
}

#[test]
fn victory_rechallenge_waits_until_the_boss_corpse_has_retired() {
    let (content, mut simulation, player, guardian, los) = configured_guardian();
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 600,
            }],
            &los,
        )
        .unwrap();
    assert_eq!(
        simulation.combat_report().unwrap().outcome(),
        healer_duty_core::CombatOutcome::Victory
    );
    assert!(!simulation.can_rechallenge_boss(&content, "forest_guardian"));
    assert!(matches!(
        simulation.rechallenge_boss(&content, "forest_guardian"),
        Err(healer_duty_core::BossEncounterError::BossAlive)
    ));

    for _ in 0..40 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    assert!(simulation.can_rechallenge_boss(&content, "forest_guardian"));
    simulation
        .set_boss_spawn_candidates(&content, "forest_guardian", &[0])
        .unwrap();
    let rechallenged = simulation
        .rechallenge_boss(&content, "forest_guardian")
        .unwrap();
    assert_ne!(rechallenged, guardian);
}

#[test]
fn normally_retired_summons_keep_the_encounter_victory_report_intact() {
    let (content, mut simulation, player, guardian, los) = configured_guardian();
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 300,
            }],
            &los,
        )
        .unwrap();
    let summons = simulation.boss_summon_actors("forest_guardian");
    assert_eq!(summons.len(), 2);
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &summons
                .iter()
                .map(|target| TrainingCommand::Damage {
                    source: player,
                    target: *target,
                    amount: 120,
                })
                .collect::<Vec<_>>(),
            &los,
        )
        .unwrap();
    assert!(simulation.combat_report().is_none());
    for _ in 0..40 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    assert!(
        summons
            .iter()
            .all(|actor| simulation.world().entity(*actor).is_none())
    );
    assert_eq!(simulation.boss_summon_actors("forest_guardian").len(), 0);

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 600,
            }],
            &los,
        )
        .unwrap();
    let report = simulation.combat_report().unwrap();
    assert_eq!(report.outcome(), CombatOutcome::Victory);
    for actor in summons {
        assert_eq!(
            report.actor_report(actor).unwrap().faction(),
            Faction::Enemy
        );
    }
}

#[test]
fn unexpected_summon_despawn_interrupts_instead_of_counting_as_retirement() {
    let (content, mut simulation, player, guardian, los) = configured_guardian();
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 300,
            }],
            &los,
        )
        .unwrap();
    let unexpected = simulation.boss_summon_actors("forest_guardian")[0];
    assert!(simulation.despawn_entity(unexpected));
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    assert_eq!(
        simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Interrupted
    );
    assert!(simulation.boss_summon_actors("forest_guardian").is_empty());
}

#[test]
fn retreat_cleans_boss_runtime_and_rechallenge_spawns_a_fresh_idle_actor() {
    let (content, mut simulation, _player, old_boss, los) = configured_guardian();
    assert!(simulation.request_combat_retreat());
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    assert_eq!(
        simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Retreat
    );
    assert_eq!(simulation.boss_phase_index("forest_guardian"), Some(0));
    assert!(simulation.world().entity(old_boss).is_none());
    simulation
        .set_boss_spawn_candidates(&content, "forest_guardian", &[0])
        .unwrap();

    let replay = simulation
        .rechallenge_boss(&content, "forest_guardian")
        .unwrap();
    assert_ne!(replay, old_boss);
    assert_eq!(simulation.world().entity(replay).unwrap().current_hp(), 600);
    assert_eq!(simulation.combat_status(replay).unwrap().current_mp(), 80);
    assert_eq!(simulation.boss_phase_index("forest_guardian"), Some(0));
    assert!(simulation.combat_session_summary().is_none());
}

#[test]
fn guardian_skips_phase_and_summons_when_one_tick_damage_knocks_it_out() {
    let (content, mut simulation, player, guardian, los) = configured_guardian();
    let knockout = simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 600,
            }],
            &los,
        )
        .unwrap();
    assert_eq!(simulation.boss_phase_index("forest_guardian"), Some(0));
    assert!(!knockout.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::BossPhaseChanged { actor, .. } if *actor == guardian
    )));
    assert!(simulation.boss_summon_actors("forest_guardian").is_empty());
    assert_eq!(
        simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Victory
    );
}

#[test]
fn unavailable_summon_points_retry_until_the_bounded_window_then_skip_once() {
    let (content, mut simulation, player, guardian, los) = configured_guardian();
    simulation
        .set_boss_summon_candidates(&content, "forest_guardian", &[])
        .unwrap();
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 300,
            }],
            &los,
        )
        .unwrap();
    let mut skipped_events = 0;
    for _ in 0..40 {
        let tick = simulation.advance_combat_tick(&content, &[], &los).unwrap();
        skipped_events += tick
            .combat_events()
            .iter()
            .filter(|event| matches!(event, CombatEvent::BossSummonSkipped { .. }))
            .count();
    }
    assert_eq!(simulation.boss_skipped_summons("forest_guardian"), Some(2));
    assert_eq!(skipped_events, 2);
    assert!(simulation.boss_summon_actors("forest_guardian").is_empty());
}

#[test]
fn late_adapter_candidate_succeeds_before_the_summon_retry_window_expires() {
    let (content, mut simulation, player, guardian, los) = configured_guardian();
    simulation
        .set_boss_summon_candidates(&content, "forest_guardian", &[])
        .unwrap();
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 300,
            }],
            &los,
        )
        .unwrap();
    for _ in 0..4 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    simulation
        .set_boss_summon_candidates(&content, "forest_guardian", &[0, 1])
        .unwrap();
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    assert_eq!(simulation.boss_summon_actors("forest_guardian").len(), 2);
    assert_eq!(simulation.boss_skipped_summons("forest_guardian"), Some(0));
}

#[test]
fn guardian_waits_for_explicit_attack_instead_of_starting_a_natural_pull() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-4.0, 0.0, -24.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-3.0, 0.0, -24.0).unwrap(),
        )
        .unwrap();
    let assignment = NpcAssignment::new(tank, NpcRole::Tank, Some(player));
    simulation
        .register_field_actor(
            &content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
            Some(assignment.clone()),
        )
        .unwrap();
    simulation
        .configure_npc_roster(&content, &[assignment])
        .unwrap();
    simulation
        .configure_boss_encounter(&content, "forest_guardian")
        .unwrap();
    simulation
        .set_boss_spawn_candidates(&content, "forest_guardian", &[0])
        .unwrap();
    let guardian = simulation.boss_actor("forest_guardian").unwrap();
    let ids = [player, tank, guardian];
    let los = clear_los(&ids);
    simulation
        .advance_autonomous_combat_tick(&content, &[], &los)
        .unwrap();
    assert!(simulation.combat_session_summary().is_none());

    simulation
        .set_party_order(&content, PartyOrder::Attack(guardian))
        .unwrap();
    assert!(simulation.combat_session_summary().is_some());
}

#[test]
fn natural_field_session_keeps_ko_party_member_for_revive_and_report_attribution() {
    let raw = include_str!("../content/demo.json")
        .replace("\"maximum_count\": 12,", "\"maximum_count\": 1,")
        .replace(
            "\"initial_monsters\": [\"slime\", \"slime\", \"forest_wolf\", \"forest_wolf\", \"poison_spider\", \"poison_spider\", \"forest_caster\", \"forest_caster\"],",
            "\"initial_monsters\": [\"forest_wolf\"],",
        )
        .replace(
            "\"monster_cycle\": [\"slime\", \"forest_wolf\", \"poison_spider\", \"forest_caster\"],",
            "\"monster_cycle\": [\"forest_wolf\"],",
        );
    let content = ContentPack::load_json("phase6ef-party-ko.json", &raw).unwrap();
    assert_eq!(
        content.spawn_region("forest").unwrap().initial_monsters(),
        ["forest_wolf"]
    );
    // This combat fixture explicitly uses practice access for resurrection.
    let mut simulation = Simulation::new_practice();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(150, 150),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-26.0, 0.0, -17.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    let mut assignments = Vec::new();
    let mut tank_id = None;
    for (role, health, position, definition, name) in [
        (
            NpcRole::Tank,
            Health::new(0, 180),
            WorldPosition::try_new(-28.0, 0.0, -12.0).unwrap(),
            "tank",
            "Tank",
        ),
        (
            NpcRole::Melee,
            Health::new(150, 150),
            WorldPosition::try_new(-24.0, 0.0, -12.0).unwrap(),
            "melee",
            "近接DPS",
        ),
        (
            NpcRole::Mage,
            Health::new(145, 145),
            WorldPosition::try_new(-26.0, 0.0, -18.0).unwrap(),
            "mage",
            "魔法DPS",
        ),
    ] {
        let actor = simulation
            .spawn_entity_with_state(health, Mana::new(100, 100), Faction::Ally, position)
            .unwrap();
        if role == NpcRole::Tank {
            tank_id = Some(actor);
        }
        let assignment = NpcAssignment::new(actor, role, Some(player));
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::PartyMember, definition, name),
                Some(assignment.clone()),
            )
            .unwrap();
        assignments.push(assignment);
    }
    simulation
        .configure_npc_roster(&content, &assignments)
        .unwrap();
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    simulation
        .set_field_spawn_candidates("forest", &[0])
        .unwrap();

    let los = clear_los(
        &simulation
            .world()
            .entities()
            .iter()
            .map(|entity| entity.id())
            .collect::<Vec<_>>(),
    );
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    let spawned = simulation.take_field_lifecycle_events();
    assert!(spawned.iter().any(|event| matches!(
        event,
        healer_duty_core::FieldLifecycleEvent::Spawned { monster_id, .. }
            if monster_id == "forest_wolf"
    )));
    let world_ids = simulation
        .world()
        .entities()
        .iter()
        .map(|entity| entity.id())
        .collect::<Vec<_>>();
    let los = clear_los(&world_ids);
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    assert!(simulation.combat_session_summary().is_some());
    let tank = tank_id.unwrap();
    assert!(!simulation.world().entity(tank).unwrap().is_alive());

    for attempt in 0..62 {
        let ids = simulation
            .world()
            .entities()
            .iter()
            .map(|entity| entity.id())
            .collect::<Vec<_>>();
        let los = clear_los(&ids);
        let requests = if attempt == 0 {
            vec![CombatRequest::use_skill(player, tank, "resurrection")]
        } else {
            Vec::new()
        };
        simulation
            .advance_combat_tick(&content, &requests, &los)
            .unwrap();
        if simulation.world().entity(tank).unwrap().is_alive() {
            break;
        }
    }
    assert!(simulation.world().entity(tank).unwrap().is_alive());
    assert!(simulation.request_combat_retreat());
    let ids = simulation
        .world()
        .entities()
        .iter()
        .map(|entity| entity.id())
        .collect::<Vec<_>>();
    simulation
        .advance_combat_tick(&content, &[], &clear_los(&ids))
        .unwrap();
    let report = simulation.combat_report().unwrap();
    assert_eq!(report.outcome(), CombatOutcome::Retreat);
    assert!(report.actor_report(tank).is_some());
    assert_eq!(report.actor_report(player).unwrap().revives(), 1);
    assert_eq!(
        report.reward_summary().unwrap().failure(),
        Some(healer_duty_core::RewardFailure::SessionNotVictory)
    );
}

fn unrelated_monster_session_with_configured_guardian() -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    EntityId,
    LineOfSightResults,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .configure_boss_encounter(&content, "forest_guardian")
        .unwrap();
    simulation
        .set_boss_spawn_candidates(&content, "forest_guardian", &[0])
        .unwrap();
    let guardian = simulation.boss_actor("forest_guardian").unwrap();
    let monster = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(20.0, 0.0, 20.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            monster,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "Slime"),
            Some(NpcAssignment::new(monster, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_combat_session(&[player], &[monster])
        .unwrap();
    let los = clear_los(&[player, guardian, monster]);
    (content, simulation, player, guardian, monster, los)
}

#[test]
fn unrelated_field_session_outcomes_leave_the_dormant_guardian_untouched() {
    let (content, mut victory, player, guardian, monster, los) =
        unrelated_monster_session_with_configured_guardian();
    victory
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: monster,
                amount: 100,
            }],
            &los,
        )
        .unwrap();
    assert_eq!(
        victory.combat_report().unwrap().outcome(),
        CombatOutcome::Victory
    );
    assert!(
        victory
            .world()
            .entity(guardian)
            .is_some_and(|entity| entity.is_alive())
    );
    assert_eq!(victory.boss_actor("forest_guardian"), Some(guardian));
    assert_eq!(victory.boss_phase_index("forest_guardian"), Some(0));

    let (content, mut retreat, _player, guardian, _monster, los) =
        unrelated_monster_session_with_configured_guardian();
    assert!(retreat.request_combat_retreat());
    retreat.advance_combat_tick(&content, &[], &los).unwrap();
    assert_eq!(
        retreat.combat_report().unwrap().outcome(),
        CombatOutcome::Retreat
    );
    assert!(
        retreat
            .world()
            .entity(guardian)
            .is_some_and(|entity| entity.is_alive())
    );
    assert_eq!(retreat.boss_actor("forest_guardian"), Some(guardian));
    assert_eq!(retreat.boss_phase_index("forest_guardian"), Some(0));
}
