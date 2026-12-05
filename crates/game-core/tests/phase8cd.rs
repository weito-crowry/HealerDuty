use healer_duty_core::{
    CampRecoveryError, CombatOutcome, ContentPack, Faction, FieldActorIdentity, FieldActorKind,
    Health, LineOfSightResults, Mana, NpcAssignment, NpcRole, PartyHuntingMode, PartyOrder,
    Simulation, WorldPosition,
};

#[test]
fn defeat_camp_recovery_preserves_report_and_progression_then_rest_recovers() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(1, 100),
            Mana::new(0, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
            None,
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(1, 180),
            Mana::new(0, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let tank_assignment = NpcAssignment::new(tank, NpcRole::Tank, Some(player));
    simulation
        .register_field_actor(
            &content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
            Some(tank_assignment.clone()),
        )
        .unwrap();
    // Keep one rostered party member outside this encounter to verify living HP/MP retention.
    let survivor = simulation
        .spawn_entity_with_state(
            Health::new(71, 140),
            Mana::new(43, 80),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let survivor_assignment = NpcAssignment::new(survivor, NpcRole::Mage, Some(player));
    simulation
        .register_field_actor(
            &content,
            survivor,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "magic_dps", "Mage"),
            Some(survivor_assignment.clone()),
        )
        .unwrap();
    simulation
        .configure_npc_roster(&content, &[tank_assignment, survivor_assignment])
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            enemy,
            FieldActorIdentity::new(FieldActorKind::Monster, "forest_guardian", "森林の守護者"),
            Some(
                NpcAssignment::new(enemy, NpcRole::Enemy, None)
                    .with_personality_profile_id("steadfast_veteran"),
            ),
        )
        .unwrap();
    simulation
        .start_combat_session_with_content(&content, &[player, tank], &[enemy])
        .unwrap();
    assert!(!simulation.can_return_party_to_camp(&content));
    assert_eq!(
        simulation.camp_recovery_blocking_error(&content),
        Some(CampRecoveryError::ActiveCombat)
    );
    assert!(simulation.return_party_to_camp(&content).is_err());

    let mut line_of_sight = LineOfSightResults::new();
    line_of_sight.clear(enemy, player);
    line_of_sight.clear(enemy, tank);
    let first_hit = simulation
        .advance_combat_tick(
            &content,
            &[healer_duty_core::CombatRequest::use_skill(
                enemy,
                player,
                "guardian_frenzy_strike",
            )],
            &line_of_sight,
        )
        .unwrap();
    assert_eq!(simulation.world().entity(player).unwrap().current_hp(), 0);
    assert!(
        first_hit.combat_rejections().is_empty(),
        "{:?}",
        first_hit.combat_rejections()
    );
    for _ in 0..16 {
        simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();
    }
    let second_hit = simulation
        .advance_combat_tick(
            &content,
            &[healer_duty_core::CombatRequest::use_skill(
                enemy,
                tank,
                "guardian_frenzy_strike",
            )],
            &line_of_sight,
        )
        .unwrap();
    assert_eq!(simulation.world().entity(tank).unwrap().current_hp(), 0);
    assert!(
        second_hit.combat_rejections().is_empty(),
        "{:?}",
        second_hit.combat_rejections()
    );
    let defeat_report = simulation.combat_report().unwrap().clone();
    assert_eq!(defeat_report.outcome(), CombatOutcome::Defeat);
    assert_eq!(simulation.camp_recovery_blocking_error(&content), None);
    let defeat_rewards = defeat_report.reward_summary().unwrap();
    assert!(defeat_rewards.recipients().iter().all(|recipient| {
        !recipient.granted()
            && recipient.base_xp() == 0
            && recipient.job_xp() == 0
            && recipient.currency() == 0
    }));
    let progression_before = simulation.progression_character(player).unwrap().clone();
    let survivor_hp_before = simulation.world().entity(survivor).unwrap().current_hp();
    let survivor_mp_before = simulation
        .world()
        .entity(survivor)
        .unwrap()
        .mana()
        .current_mp();
    assert!(simulation.can_return_party_to_camp(&content));

    let recovery = simulation.return_party_to_camp(&content).unwrap();
    assert_eq!(recovery.moved_members(), 3);
    assert_eq!(recovery.revived_members(), 2);
    assert_eq!(simulation.combat_report(), Some(&defeat_report));
    assert_eq!(simulation.party_order(), PartyOrder::Rest);
    assert_eq!(simulation.party_hunting_mode(), PartyHuntingMode::Camp);
    assert!(!simulation.autonomous_hunting_enabled());
    for actor in [player, tank] {
        let entity = simulation.world().entity(actor).unwrap();
        assert_eq!(entity.current_hp(), 1);
        assert_eq!(entity.mana().current_mp(), 0);
        assert!(entity.position().distance_to(WorldPosition::ZERO) < 3.0);
    }
    assert_eq!(
        simulation.world().entity(survivor).unwrap().current_hp(),
        survivor_hp_before
    );
    assert_eq!(
        simulation
            .world()
            .entity(survivor)
            .unwrap()
            .mana()
            .current_mp(),
        survivor_mp_before
    );

    for _ in 0..200 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    assert!(simulation.world().entity(player).unwrap().current_hp() > 1);
    assert!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp()
            > 0
    );
    assert_eq!(
        simulation.progression_character(player).unwrap(),
        &progression_before
    );
    assert_eq!(simulation.combat_report(), Some(&defeat_report));
    assert!(!simulation.can_return_party_to_camp(&content));
    assert_eq!(
        simulation.camp_recovery_blocking_error(&content),
        Some(CampRecoveryError::NoKnockedOutMember)
    );
}
