use healer_duty_core::{
    BaseStat, CombatRejectionReason, CombatRequest, ContentPack, EquipmentSlot, Faction,
    FieldActorIdentity, FieldActorKind, Health, LineOfSight, LineOfSightResults, Mana,
    NpcAssignment, NpcRole, ProgressionError, ProgressionRole, Simulation, WorldPosition,
};

const DEMO: &str = include_str!("../content/demo.json");

#[test]
fn progression_classes_curves_items_and_monster_rewards_are_typed_from_content() {
    let content = ContentPack::load_json("demo.json", DEMO).unwrap();
    let progression = content.progression().expect("progression is configured");
    assert_eq!(progression.base_level_cap(), 99);
    assert_eq!(progression.maximum_base_stat(), 99);
    assert_eq!(&progression.base_xp_thresholds()[..4], &[0, 9, 25, 50]);
    assert_eq!(progression.job_level_cap(), 50);
    assert_eq!(progression.job_skill_points_per_level(), 1);
    assert_eq!(
        progression
            .class_for_role(ProgressionRole::Player)
            .unwrap()
            .id(),
        "healer"
    );
    assert!(content.item("minor_healing_potion").is_some());
    let reward = content
        .monster("slime")
        .unwrap()
        .reward()
        .expect("slime has an individual reward definition");
    assert!(reward.base_xp() > 0);
    assert!(reward.job_xp() > 0);
    assert!(reward.currency() > 0);
    assert_eq!(reward.loot_table_id(), Some("slime_drops"));
}

#[test]
fn progression_xp_curve_must_be_strictly_increasing_and_match_its_cap() {
    let invalid = DEMO.replace("0, 9, 25, 50", "0, 9, 9, 50");
    let error = ContentPack::load_json("bad-progression.json", &invalid).unwrap_err();
    assert_eq!(error.path(), "$.progression.base_xp_thresholds[2]");
}

#[test]
fn progression_content_rejects_invalid_drop_probability_role_and_reward_reference() {
    let invalid_probability = DEMO.replace(
        "\"chance_basis_points\":1800",
        "\"chance_basis_points\":10001",
    );
    let error = ContentPack::load_json("bad-drop.json", &invalid_probability).unwrap_err();
    assert!(error.path().ends_with("chance_basis_points"));

    let duplicate_role = DEMO.replace("\"role\":\"mage\"", "\"role\":\"player\"");
    let error = ContentPack::load_json("duplicate-role.json", &duplicate_role).unwrap_err();
    assert!(error.path().contains("progression.classes"));

    let unknown_loot_table = DEMO.replace(
        "\"loot_table_id\":\"slime_drops\"",
        "\"loot_table_id\":\"missing_drops\"",
    );
    let error = ContentPack::load_json("unknown-loot-table.json", &unknown_loot_table).unwrap_err();
    assert!(error.path().contains("loot_table_id"));
}

fn content_with_slime_reward(base_xp: u64, job_xp: u64) -> ContentPack {
    let source = DEMO
        .replace(
            "\"base_xp\":25,\"job_xp\":15,\"currency\":4",
            &format!("\"base_xp\":{base_xp},\"job_xp\":{job_xp},\"currency\":4"),
        )
        .replace(
            "\"chance_basis_points\":1800",
            "\"chance_basis_points\":10000",
        )
        .replace(
            "\"chance_basis_points\":4500",
            "\"chance_basis_points\":10000",
        );
    ContentPack::load_json("progression-fixture.json", &source).unwrap()
}

fn ranked_heal_content() -> ContentPack {
    let mut data: serde_json::Value = serde_json::from_str(DEMO).unwrap();
    let healer_class = data["progression"]["classes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|class| class["id"] == "healer")
        .unwrap();
    healer_class["initial_stats"]["int"] = serde_json::json!(15);
    data["monsters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|monster| monster["id"] == "slime")
        .unwrap()["reward"]["job_xp"] = serde_json::json!(503);
    ContentPack::load_json("ranked-heal-fixture.json", &data.to_string()).unwrap()
}

#[test]
fn rank_learning_selection_and_combat_use_keep_rank_parameters_in_core() {
    let content = ranked_heal_content();
    let heal = content.skill("al_heal").unwrap();
    assert_eq!(heal.job_id(), Some(healer_duty_core::CharacterJob::Acolyte));
    assert_eq!(heal.max_rank(), 10);
    assert_eq!(
        heal.healing_formula(),
        Some(healer_duty_core::SkillHealingFormula::PreRenewalAlHeal)
    );
    for rank in 1_u8..=10 {
        let parameters = heal.rank_parameters(rank).unwrap();
        assert_eq!(parameters.mana_cost(), 10_u32 + 3 * u32::from(rank));
        assert_eq!(parameters.cast_ticks(), 0);
        assert_eq!(parameters.cooldown_ticks(), 0);
        assert_eq!(parameters.gcd_ticks(), 0);
        assert_eq!(parameters.recovery_ticks(), 20);
        assert_eq!(parameters.range_m(), 9);
    }

    let (mut simulation, player, tank, slime, los) =
        setup_slime_battle(&content, Health::new(100, 100), 3);
    let before = simulation.progression_character(player).unwrap().clone();
    assert_eq!(
        simulation.select_skill_rank(&content, player, "al_heal", 2),
        Err(ProgressionError::SkillRankNotLearned)
    );
    assert_eq!(simulation.progression_character(player).unwrap(), &before);

    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, slime, "tank_strike")],
            &los,
        )
        .unwrap();
    assert!(
        simulation
            .progression_character(player)
            .unwrap()
            .unspent_skill_points()
            > 0
    );
    simulation
        .learn_skill_node(&content, player, "acolyte_al_heal_rank_2")
        .unwrap();
    let learned = simulation.progression_character(player).unwrap();
    assert_eq!(learned.learned_skill_rank("al_heal"), 2);
    assert_eq!(learned.selected_skill_rank("al_heal"), 1);
    simulation
        .select_skill_rank(&content, player, "al_heal", 2)
        .unwrap();

    let next_enemy = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            next_enemy,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(next_enemy, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_combat_session_with_content(&content, &[player, tank], &[next_enemy])
        .unwrap();
    let mut next_los = LineOfSightResults::new();
    for source in [player, tank, next_enemy] {
        for target in [player, tank, next_enemy] {
            if source != target {
                next_los.set(source, target, LineOfSight::Clear);
            }
        }
    }
    let mp_before = simulation.combat_status(player).unwrap().current_mp();
    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, tank, "al_heal")],
            &next_los,
        )
        .unwrap();
    assert!(
        result.combat_rejections().is_empty(),
        "ranked heal was rejected: {:?}",
        result.combat_rejections()
    );
    assert_eq!(
        simulation.combat_status(player).unwrap().current_mp(),
        mp_before - 16
    );
    let status = simulation.combat_status(player).unwrap();
    assert_eq!(status.cast(), None);
    assert_eq!(status.cooldown_remaining_ticks("al_heal"), 0);
    assert_eq!(status.global_cooldown_remaining_ticks(), 0);
    assert_eq!(status.recovery_remaining_ticks(), 20);
    assert!(result.internal_effects().iter().any(|effect| matches!(
        effect,
        healer_duty_core::InternalEffectEvent::Heal {
            source,
            skill_id: Some(skill_id),
            requested: 40,
            ..
        } if *source == player && skill_id == "al_heal"
    )));
}

#[test]
fn al_heal_all_ranks_use_the_pre_renewal_formula_and_common_combat_paths() {
    let content = ranked_heal_content();

    for rank in 1_u8..=10 {
        let (mut simulation, player, tank, slime, los) =
            setup_slime_battle(&content, Health::new(20, 100), 100);
        simulation.set_practice_access(true, &content);
        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(slime, player, "slime_slam")],
                &los,
            )
            .unwrap();
        let before_mp = simulation.combat_status(player).unwrap().current_mp();
        let expected_requested = ((1_u32 + 15) / 8) * (4 + 8 * u32::from(rank));
        let expected_effective = expected_requested.min(87);

        let result = simulation
            .advance_combat_tick(
                &content,
                &[
                    CombatRequest::use_skill_at_rank(player, player, "al_heal", rank),
                    CombatRequest::use_skill(player, player, "quick_heal"),
                ],
                &los,
            )
            .unwrap();

        assert_eq!(result.combat_rejections().len(), 1, "rank {rank}");
        assert_eq!(
            result.combat_rejections()[0].reason(),
            CombatRejectionReason::Recovery,
            "rank {rank} must apply actor-wide ACD"
        );
        assert!(
            result.internal_effects().iter().any(|effect| matches!(
                effect,
                healer_duty_core::InternalEffectEvent::Heal {
                    source,
                    skill_id: Some(skill_id),
                    requested,
                    effective,
                    ..
                } if *source == player && skill_id == "al_heal"
                    && *requested == expected_requested && *effective == expected_effective
            )),
            "rank {rank} should resolve through the common Heal effect path"
        );

        let status = simulation.combat_status(player).unwrap();
        assert_eq!(status.current_mp(), before_mp - (10 + 3 * u32::from(rank)));
        assert_eq!(status.cast(), None);
        assert_eq!(status.cooldown_remaining_ticks("al_heal"), 0);
        assert_eq!(status.cooldown_remaining_ticks("quick_heal"), 0);
        assert_eq!(status.global_cooldown_remaining_ticks(), 0);
        assert_eq!(status.recovery_remaining_ticks(), 20);
        assert_eq!(
            simulation.world().entity(player).unwrap().current_hp(),
            13 + expected_effective
        );
        assert!(simulation.threat_for_internal(slime, player) > 1);

        let feedback = simulation
            .project_combat_feedback(player, &result, &content)
            .unwrap()
            .into_iter()
            .find(|event| event.kind() == healer_duty_core::CombatFeedbackKind::Heal)
            .expect("AL_HEAL should use normal healing feedback");
        assert_eq!(feedback.effective_hp_amount(), Some(expected_effective));

        simulation
            .advance_combat_tick_with_training(
                &content,
                &[],
                &[],
                &[healer_duty_core::TrainingCommand::Damage {
                    source: tank,
                    target: slime,
                    amount: 100,
                }],
                &los,
            )
            .unwrap();
        let report = simulation.combat_report().unwrap();
        assert_eq!(
            report.actor_report(player).unwrap().healing_effective(),
            u64::from(expected_effective),
            "rank {rank} should contribute to the immutable report"
        );
    }
}

#[test]
fn al_heal_keeps_los_validation_and_quick_heal_timing_contract() {
    let content = ranked_heal_content();
    let quick_heal = content.skill("quick_heal").unwrap();
    let quick_heal_rank = quick_heal.rank_parameters(1).unwrap();
    assert_eq!(quick_heal_rank.mana_cost(), 12);
    assert_eq!(quick_heal_rank.cast_ticks(), 0);
    assert_eq!(quick_heal_rank.cooldown_ticks(), 40);
    assert_eq!(quick_heal_rank.gcd_ticks(), 20);
    assert_eq!(quick_heal_rank.recovery_ticks(), 5);

    let (mut simulation, player, tank, _slime, mut los) =
        setup_slime_battle(&content, Health::new(100, 100), 100);
    simulation.set_practice_access(true, &content);
    los.set(player, tank, LineOfSight::Blocked);
    let before_mp = simulation.combat_status(player).unwrap().current_mp();
    let before_hp = simulation.world().entity(tank).unwrap().current_hp();
    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(player, tank, "al_heal", 1)],
            &los,
        )
        .unwrap();

    assert_eq!(result.combat_rejections().len(), 1);
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::LineOfSightBlocked
    );
    let status = simulation.combat_status(player).unwrap();
    assert_eq!(status.current_mp(), before_mp);
    assert_eq!(status.recovery_remaining_ticks(), 0);
    assert_eq!(status.cooldown_remaining_ticks("al_heal"), 0);
    assert_eq!(
        simulation.world().entity(tank).unwrap().current_hp(),
        before_hp
    );
}

#[test]
fn a_catalogued_unimplemented_skill_is_rejected_before_resource_or_timing_changes() {
    let mut data: serde_json::Value = serde_json::from_str(DEMO).unwrap();
    let quick_heal = data["skills"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|skill| skill["id"] == "quick_heal")
        .unwrap();
    quick_heal["execution_state"] = serde_json::json!("not_implemented");
    let content =
        ContentPack::load_json("unimplemented-quick-heal.json", &data.to_string()).unwrap();
    let (mut simulation, player, tank, _slime, los) =
        setup_slime_battle(&content, Health::new(100, 100), 3);
    let before_mp = simulation.combat_status(player).unwrap().current_mp();
    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, tank, "quick_heal")],
            &los,
        )
        .unwrap();
    assert_eq!(result.combat_rejections().len(), 1);
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::SkillEffectNotImplemented
    );
    let status = simulation.combat_status(player).unwrap();
    assert_eq!(status.current_mp(), before_mp);
    assert_eq!(status.cooldown_remaining_ticks("quick_heal"), 0);
    assert_eq!(status.cast(), None);
    assert!(simulation.combat_active());
}

#[test]
fn ordinary_victory_skill_points_unlock_a_skill_for_the_next_combat_request() {
    let content = content_with_slime_reward(500, 503);
    let (mut simulation, player, tank, slime, mut los) =
        setup_slime_battle(&content, Health::new(100, 100), 1);

    let before = simulation.progression_character(player).unwrap().clone();
    assert!(before.knows_skill("al_heal"));
    assert!(before.knows_skill("magic_bolt"));
    assert!(!before.knows_skill("barrier"));
    let tank_loadout = simulation.progression_character(tank).unwrap();
    assert!(tank_loadout.knows_skill("tank_strike"));
    assert!(tank_loadout.knows_skill("tank_guard"));
    assert_eq!(
        simulation.learn_skill_node(&content, player, "barrier"),
        Err(ProgressionError::CombatActive)
    );
    assert_eq!(simulation.progression_character(player).unwrap(), &before);

    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, slime, "tank_strike")],
            &los,
        )
        .unwrap();
    assert_eq!(
        simulation
            .progression_character(player)
            .unwrap()
            .unspent_skill_points(),
        6
    );
    simulation
        .learn_skill_node(&content, player, "barrier")
        .unwrap();
    let learned = simulation.progression_character(player).unwrap();
    assert!(learned.knows_skill("barrier"));
    assert!(learned.learned_nodes().contains("barrier"));
    assert_eq!(learned.unspent_skill_points(), 5);
    simulation
        .learn_skill_node(&content, player, "hp_basic")
        .unwrap();
    simulation
        .learn_skill_node(&content, player, "hp_precise")
        .unwrap();
    simulation
        .learn_skill_node(&content, player, "mana_basic")
        .unwrap();
    simulation
        .learn_skill_node(&content, player, "statuses_basic")
        .unwrap();
    simulation
        .learn_skill_node(&content, player, "threat_basic")
        .unwrap();
    let settings = simulation.perception_settings(player).unwrap();
    assert_eq!(
        settings.tier(healer_duty_core::PerceptionAxis::Hp),
        healer_duty_core::ObservationTier::Precise
    );
    assert_eq!(
        settings.tier(healer_duty_core::PerceptionAxis::Mana),
        healer_duty_core::ObservationTier::Basic
    );
    assert_eq!(
        settings.tier(healer_duty_core::PerceptionAxis::Statuses),
        healer_duty_core::ObservationTier::Basic
    );
    assert_eq!(
        settings.tier(healer_duty_core::PerceptionAxis::Threat),
        healer_duty_core::ObservationTier::Basic
    );
    assert_eq!(
        settings.tier(healer_duty_core::PerceptionAxis::Telegraph),
        healer_duty_core::ObservationTier::None
    );
    assert_eq!(
        simulation.set_sense_level(player, healer_duty_core::SenseLevel::Precise),
        Err(healer_duty_core::PerceptionError::TrainingAccessDisabled)
    );

    let next_slime = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            next_slime,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(next_slime, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_combat_session_with_content(&content, &[player, tank], &[next_slime])
        .unwrap();
    los.set(player, next_slime, LineOfSight::Clear);
    los.set(tank, next_slime, LineOfSight::Clear);
    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, player, "barrier")],
            &los,
        )
        .unwrap();
    assert!(result.combat_rejections().is_empty());
}

#[test]
fn practice_victory_is_reported_without_progression_rewards() {
    let content = content_with_slime_reward(500, 400);
    let (mut simulation, _player, tank, slime, los) =
        setup_slime_battle(&content, Health::new(100, 100), 1);
    simulation.set_practice_access(true, &content);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, slime, "tank_strike")],
            &los,
        )
        .unwrap();
    let rewards = simulation
        .combat_report()
        .unwrap()
        .reward_summary()
        .unwrap();
    assert_eq!(
        rewards.failure(),
        Some(healer_duty_core::RewardFailure::PracticeFixture)
    );
    assert!(rewards.recipients().is_empty());
}

#[test]
fn explicit_practice_mode_keeps_free_skill_and_perception_fixture_access() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new_practice();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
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
    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, player, "barrier")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert!(result.combat_rejections().is_empty());
    simulation
        .set_observation_tier(
            player,
            healer_duty_core::PerceptionAxis::Mana,
            healer_duty_core::ObservationTier::Precise,
        )
        .unwrap();
    assert_eq!(
        simulation
            .observation_tier(player, healer_duty_core::PerceptionAxis::Mana)
            .unwrap(),
        healer_duty_core::ObservationTier::Precise
    );
}

fn setup_slime_battle(
    content: &ContentPack,
    player_hp: Health,
    slime_hp: u32,
) -> (
    Simulation,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
    LineOfSightResults,
) {
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            player_hp,
            Mana::new(60, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let slime = simulation
        .spawn_entity_with_state(
            Health::new(slime_hp, slime_hp),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
            None,
        )
        .unwrap();
    simulation
        .register_field_actor(
            content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
            Some(NpcAssignment::new(tank, NpcRole::Tank, Some(player))),
        )
        .unwrap();
    simulation
        .register_field_actor(
            content,
            slime,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(slime, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_combat_session_with_content(content, &[player, tank], &[slime])
        .unwrap();
    let mut los = LineOfSightResults::new();
    for source in [player, tank, slime] {
        for target in [player, tank, slime] {
            if source != target {
                los.set(source, target, LineOfSight::Clear);
            }
        }
    }
    (simulation, player, tank, slime, los)
}

#[test]
fn job_change_contract_preserves_first_job_history_and_uses_second_curve() {
    use healer_duty_core::CharacterJob;
    let mut data: serde_json::Value = serde_json::from_str(DEMO).unwrap();
    let threshold = data["progression"]["job_xp_thresholds"][39]
        .as_u64()
        .unwrap();
    let slime = data["monsters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["id"] == "slime")
        .unwrap();
    slime["reward"]["job_xp"] = serde_json::json!(threshold);
    slime["reward"]["currency"] = serde_json::json!(100);
    data["skills"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id":"priest_fixture_skill",
            "job_id":"priest",
            "player_classes":["healer"],
            "display_name":"プリースト検証技能",
            "description":"職業所属別JobLv判定のfixtureです。",
            "effect_id":"apply_blessing",
            "target":"friendly",
            "range_m":12,
            "requires_line_of_sight":true,
            "mana_cost":10,
            "cast_ticks":0,
            "cooldown_ticks":20,
            "gcd_ticks":20,
            "recovery_ticks":5,
            "interrupt_on_movement":false
        }));
    let priest_tree = data["skill_trees"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|tree| tree["job_id"] == "priest")
        .expect("embedded content has the Priest skill tree");
    priest_tree["branches"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"id":"priest_fixture","display_name":"検証"}));
    priest_tree["nodes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id":"priest_fixture_node",
            "job_id":"priest",
            "branch":"priest_fixture",
            "display_name":"プリースト技能",
            "description":"Priest Job Lv.2で習得します。",
            "grant":{"kind":"skill","skill_id":"priest_fixture_skill","rank":1},
            "point_cost":1,
            "required_job_level":2,
            "prerequisites":[]
        }));
    let node = data["skill_trees"][0]["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|node| node["id"] == "barrier")
        .unwrap();
    // Use one high-cost node plus the prerequisite and selected Acolyte rank nodes.
    node["point_cost"] = serde_json::json!(35);
    let content = ContentPack::load_json("job-change-fixture.json", &data.to_string()).unwrap();
    let (mut sim, player, tank, enemy, los) =
        setup_slime_battle(&content, Health::new(100, 100), 3);
    assert_eq!(
        sim.validate_character_job_change(player, CharacterJob::Priest),
        Err(ProgressionError::CombatActive)
    );
    assert_eq!(
        sim.change_character_job(&content, player, CharacterJob::Priest),
        Err(ProgressionError::CombatActive)
    );
    sim.advance_combat_tick(
        &content,
        &[CombatRequest::use_skill(tank, enemy, "tank_strike")],
        &los,
    )
    .unwrap();
    assert_eq!(sim.progression_character(player).unwrap().job_level(), 40);
    assert_eq!(
        sim.validate_character_job_change(player, CharacterJob::Priest),
        Err(ProgressionError::UnspentJobPoints)
    );
    let before = sim.progression_character(player).unwrap().clone();
    assert_eq!(
        sim.change_character_job(&content, player, CharacterJob::Priest),
        Err(ProgressionError::UnspentJobPoints)
    );
    assert_eq!(sim.progression_character(player).unwrap(), &before);
    let staff_instance = sim
        .buy_item(&content, player, "safe_camp", "healing_staff", 1)
        .unwrap()[0];
    sim.equip_item(&content, player, staff_instance).unwrap();
    sim.buy_item(&content, player, "safe_camp", "minor_healing_potion", 2)
        .unwrap();
    sim.learn_skill_node(&content, player, "barrier").unwrap();
    sim.learn_skill_node(&content, player, "acolyte_al_heal_rank_2")
        .unwrap();
    sim.learn_skill_node(&content, player, "acolyte_al_heal_rank_3")
        .unwrap();
    sim.learn_skill_node(&content, player, "acolyte_al_incagi_rank_1")
        .unwrap();
    sim.learn_skill_node(&content, player, "acolyte_al_incagi_rank_2")
        .unwrap();
    sim.select_skill_rank(&content, player, "al_incagi", 2)
        .unwrap();
    let player_character_id = sim.allocate_character_id(player).unwrap();
    let before_transition = sim.progression_character(player).unwrap().clone();
    assert_eq!(before_transition.inventory()["minor_healing_potion"], 2);
    assert_eq!(
        before_transition.equipped_instance_id(EquipmentSlot::Weapon),
        Some(staff_instance)
    );
    let before_entity = sim.world().entity(player).unwrap();
    let before_combat_status = sim.combat_status(player).unwrap();
    let before_equipment = before_transition
        .equipment_instances()
        .map(|item| (item.instance_id(), item.item_id().to_owned()))
        .collect::<Vec<_>>();
    sim.change_character_job(&content, player, CharacterJob::Priest)
        .unwrap();
    let changed = sim.progression_character(player).unwrap().clone();
    assert_eq!(
        (changed.job(), changed.job_level(), changed.job_xp()),
        (CharacterJob::Priest, 1, 0)
    );
    assert_eq!(changed.previous_job_level(), Some(40));
    assert!(changed.knows_skill("barrier"));
    assert_eq!(changed.base_level(), before_transition.base_level());
    assert_eq!(changed.base_xp(), before_transition.base_xp());
    assert_eq!(changed.base_stats(), before_transition.base_stats());
    assert_eq!(
        changed.equipment_stat_bonuses(),
        before_transition.equipment_stat_bonuses()
    );
    assert_eq!(
        changed.unspent_stat_points(),
        before_transition.unspent_stat_points()
    );
    assert_eq!(changed.wallet(), before_transition.wallet());
    assert_eq!(changed.inventory(), before_transition.inventory());
    assert_eq!(changed.learned_nodes(), before_transition.learned_nodes());
    assert_eq!(changed.learned_skills(), before_transition.learned_skills());
    assert_eq!(
        changed.learned_skill_ranks(),
        before_transition.learned_skill_ranks()
    );
    assert_eq!(
        changed.selected_skill_ranks(),
        before_transition.selected_skill_ranks()
    );
    assert_eq!(changed.selected_skill_rank("al_incagi"), 2);
    assert_eq!(
        changed
            .equipment_instances()
            .map(|item| (item.instance_id(), item.item_id().to_owned()))
            .collect::<Vec<_>>(),
        before_equipment
    );
    for slot in [
        EquipmentSlot::Weapon,
        EquipmentSlot::Armor,
        EquipmentSlot::Accessory,
    ] {
        assert_eq!(
            changed.equipped_instance_id(slot),
            before_transition.equipped_instance_id(slot)
        );
    }
    let after_entity = sim.world().entity(player).unwrap();
    let after_combat_status = sim.combat_status(player).unwrap();
    assert_eq!(after_entity.current_hp(), before_entity.current_hp());
    assert_eq!(after_entity.maximum_hp(), before_entity.maximum_hp());
    assert_eq!(after_entity.mana(), before_entity.mana());
    assert_eq!(
        after_combat_status.current_mp(),
        before_combat_status.current_mp()
    );
    assert_eq!(
        after_combat_status.maximum_mp(),
        before_combat_status.maximum_mp()
    );
    assert_eq!(sim.character_id(player), Some(player_character_id));
    assert_eq!(changed.unspent_skill_points(), 0);
    assert_eq!(
        changed.skill_point_history()[&CharacterJob::Acolyte].earned(),
        39
    );
    assert_eq!(
        changed.skill_point_history()[&CharacterJob::Acolyte].spent(),
        39
    );
    assert_eq!(
        changed.skill_point_history()[&CharacterJob::Priest].earned(),
        0
    );
    assert_eq!(
        sim.learn_skill_node(&content, player, "priest_fixture_node"),
        Err(ProgressionError::JobLevelTooLow)
    );
    assert_eq!(
        changed.job_xp_to_next_level(content.progression().unwrap()),
        Some(144)
    );
    assert_eq!(
        sim.change_character_job(&content, player, CharacterJob::Priest),
        Err(ProgressionError::InvalidJobChange)
    );
    let after_first_transition = sim.progression_character(player).unwrap().clone();
    assert_eq!(
        sim.validate_character_job_change(player, CharacterJob::Priest),
        Err(ProgressionError::InvalidJobChange)
    );
    assert_eq!(
        sim.progression_character(player).unwrap(),
        &after_first_transition
    );
    sim.allocate_character_id(tank).unwrap();
    let mut assignments = vec![NpcAssignment::new(tank, NpcRole::Tank, Some(player))];
    for (role, definition) in [(NpcRole::Melee, "melee_dps"), (NpcRole::Mage, "magic_dps")] {
        let (hp, mp) = if role == NpcRole::Melee {
            (110, 0)
        } else {
            (120, 100)
        };
        let actor = sim
            .spawn_entity_with_state(
                Health::new(hp, hp),
                Mana::new(mp, mp),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        let assignment = NpcAssignment::new(actor, role, Some(player));
        sim.register_field_actor(
            &content,
            actor,
            FieldActorIdentity::new(FieldActorKind::PartyMember, definition, definition),
            Some(assignment.clone()),
        )
        .unwrap();
        sim.allocate_character_id(actor).unwrap();
        assignments.push(assignment);
    }
    sim.configure_npc_roster(&content, &assignments).unwrap();
    let saved = sim.save_json(&content, "forest").unwrap();
    let envelope: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(envelope["schema_version"], 7);
    assert_eq!(envelope["content_version"], "demo-v5");
    let mut restored = Simulation::from_save_json(&content, "forest", &saved).unwrap();
    assert_eq!(
        restored.progression_character(player),
        sim.progression_character(player)
    );
    let next_enemy = restored
        .spawn_entity_with_state(
            Health::new(3, 3),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    restored
        .register_field_actor(
            &content,
            next_enemy,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(next_enemy, NpcRole::Enemy, None)),
        )
        .unwrap();
    restored
        .start_combat_session_with_content(&content, &[player, tank], &[next_enemy])
        .unwrap();
    let mut next_los = LineOfSightResults::new();
    next_los.set(tank, next_enemy, LineOfSight::Clear);
    for _ in 0..100 {
        restored
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(tank, next_enemy, "tank_strike")],
                &next_los,
            )
            .unwrap();
        if !restored.combat_active() {
            break;
        }
    }
    let priest = restored.progression_character(player).unwrap();
    assert_eq!(priest.job_level(), 29);
    assert_eq!(priest.unspent_skill_points(), 28);
    assert!(priest.knows_skill("barrier"));
    assert_eq!(priest.selected_skill_rank("al_incagi"), 2);
    assert!(priest.learned_nodes().contains("acolyte_al_heal_rank_3"));
}

#[test]
fn job_change_respects_level_39_and_50_boundaries() {
    use healer_duty_core::CharacterJob;
    for level in [39_u8, 40, 50] {
        let mut data: serde_json::Value = serde_json::from_str(DEMO).unwrap();
        let threshold = data["progression"]["job_xp_thresholds"][usize::from(level - 1)].clone();
        let slime = data["monsters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry["id"] == "slime")
            .unwrap();
        slime["reward"]["job_xp"] = threshold;
        let node = data["skill_trees"][0]["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|node| node["id"] == "barrier")
            .unwrap();
        node["point_cost"] = serde_json::json!(level - 1);
        let content =
            ContentPack::load_json("job-boundary-fixture.json", &data.to_string()).unwrap();
        let (mut sim, player, tank, enemy, los) =
            setup_slime_battle(&content, Health::new(100, 100), 3);
        sim.advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, enemy, "tank_strike")],
            &los,
        )
        .unwrap();
        assert_eq!(
            sim.progression_character(player).unwrap().job_level(),
            level
        );
        sim.learn_skill_node(&content, player, "barrier").unwrap();
        let allocated = sim.progression_character(player).unwrap();
        assert_eq!(
            allocated.skill_point_history()[&CharacterJob::Acolyte].earned(),
            u32::from(level - 1)
        );
        assert_eq!(
            allocated.skill_point_history()[&CharacterJob::Acolyte].spent(),
            u32::from(level - 1),
            "Job Lv.{level} can allocate the full earned point budget"
        );
        assert_eq!(allocated.unspent_skill_points(), 0);
        let before = sim.progression_character(player).unwrap().clone();
        let validation = sim.validate_character_job_change(player, CharacterJob::Priest);
        let result = sim.change_character_job(&content, player, CharacterJob::Priest);
        if level == 39 {
            assert_eq!(validation, Err(ProgressionError::JobLevelTooLow));
            assert_eq!(result, Err(ProgressionError::JobLevelTooLow));
            assert_eq!(sim.progression_character(player).unwrap(), &before);
        } else {
            assert_eq!(validation, Ok(()));
            result.unwrap();
            let changed = sim.progression_character(player).unwrap();
            assert_eq!(changed.job(), CharacterJob::Priest);
            assert_eq!(changed.job_level(), 1);
            assert_eq!(changed.job_xp(), 0);
            assert_eq!(changed.unspent_skill_points(), 0);
            assert_eq!(
                changed.skill_point_history()[&CharacterJob::Priest].earned(),
                0
            );
            assert_eq!(
                changed.skill_point_history()[&CharacterJob::Priest].spent(),
                0
            );
            assert_eq!(changed.previous_job_level(), Some(level));
            let after_change = changed.clone();
            assert_eq!(
                sim.change_character_job(&content, player, CharacterJob::Priest),
                Err(ProgressionError::InvalidJobChange)
            );
            assert_eq!(sim.progression_character(player).unwrap(), &after_change);
        }
    }
}

#[test]
fn acolyte_rank_tree_can_spend_all_job_points_at_levels_40_and_50() {
    use healer_duty_core::CharacterJob;

    for level in [40_u8, 50] {
        let mut data: serde_json::Value = serde_json::from_str(DEMO).unwrap();
        let threshold = data["progression"]["job_xp_thresholds"][usize::from(level - 1)].clone();
        data["monsters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry["id"] == "slime")
            .unwrap()["reward"]["job_xp"] = threshold;
        let content =
            ContentPack::load_json("acolyte-skill-point-budget.json", &data.to_string()).unwrap();
        let (mut simulation, player, tank, enemy, los) =
            setup_slime_battle(&content, Health::new(100, 100), 3);
        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(tank, enemy, "tank_strike")],
                &los,
            )
            .unwrap();

        let tree = content
            .skill_tree_for_job("healer", CharacterJob::Acolyte)
            .unwrap();
        loop {
            let record = simulation.progression_character(player).unwrap();
            if record.unspent_skill_points() == 0 {
                break;
            }

            let mut learned_node = false;
            for node in tree.nodes() {
                if node.point_cost() == 0
                    || !(node.id().starts_with("acolyte_") || node.id().starts_with("novice_"))
                    || simulation
                        .progression_character(player)
                        .unwrap()
                        .learned_nodes()
                        .contains(node.id())
                {
                    continue;
                }

                if simulation
                    .learn_skill_node(&content, player, node.id())
                    .is_ok()
                {
                    learned_node = true;
                    if simulation
                        .progression_character(player)
                        .unwrap()
                        .unspent_skill_points()
                        == 0
                    {
                        break;
                    }
                }
            }
            assert!(
                learned_node,
                "Job Lv.{level} has remaining skill points but no eligible Acolyte/Novice rank node"
            );
        }

        let record = simulation.progression_character(player).unwrap();
        let history = &record.skill_point_history()[&CharacterJob::Acolyte];
        assert_eq!(record.job_level(), level);
        assert_eq!(history.earned(), u32::from(level - 1));
        assert_eq!(history.spent(), history.earned());
        assert_eq!(record.unspent_skill_points(), 0);
    }
}

#[test]
fn quest_skill_nodes_are_catalogued_but_not_skill_point_learnable() {
    use healer_duty_core::SkillTreeAcquisition;

    let content = ContentPack::embedded_demo().unwrap();
    let tree = content
        .skill_tree_for_job("healer", healer_duty_core::CharacterJob::Acolyte)
        .unwrap();
    let first_aid = tree.node("novice_nv_firstaid_rank_1").unwrap();
    let family_skill = tree.node("novice_we_callbaby_rank_1").unwrap();
    let holy_light = tree.node("acolyte_al_holylight_rank_1").unwrap();
    assert_eq!(first_aid.acquisition(), SkillTreeAcquisition::Quest);
    assert_eq!(family_skill.acquisition(), SkillTreeAcquisition::Quest);
    assert_eq!(holy_light.acquisition(), SkillTreeAcquisition::Quest);
    assert_eq!(first_aid.point_cost(), 0);
    assert_eq!(family_skill.point_cost(), 0);
    assert_eq!(holy_light.point_cost(), 0);
    assert_eq!(content.skill("nv_firstaid").unwrap().max_rank(), 1);
    assert_eq!(content.skill("we_callbaby").unwrap().max_rank(), 1);
    assert!(content.skill("nv_trickdead").is_none());

    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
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
    let before = simulation.progression_character(player).unwrap().clone();
    for node in [first_aid, family_skill, holy_light] {
        assert_eq!(
            simulation.learn_skill_node(&content, player, node.id()),
            Err(ProgressionError::QuestSkillRequiresAward),
            "{} is quest-awarded rather than skill-point learned",
            node.id()
        );
    }
    assert_eq!(simulation.progression_character(player).unwrap(), &before);
}

#[test]
fn eligible_combatant_shares_victory_rewards_and_allocated_stats_change_common_skill_effects() {
    let content = content_with_slime_reward(500, 400);
    let (mut simulation, player, tank, slime, mut los) =
        setup_slime_battle(&content, Health::new(65, 100), 3);

    // The tank alone damages the enemy; the healer still shares the roster reward.
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, slime, "tank_strike")],
            &los,
        )
        .unwrap();
    let report = simulation.combat_report().unwrap();
    assert_eq!(report.outcome(), healer_duty_core::CombatOutcome::Victory);
    assert_eq!(
        report.actor_report(slime).unwrap().definition_id(),
        Some("slime")
    );
    let rewards = report
        .reward_summary()
        .expect("victory reward snapshot is finalized");
    assert_eq!(rewards.defeated_monsters().len(), 1);
    assert_eq!(rewards.defeated_monsters()[0].definition_id(), "slime");
    assert_eq!(rewards.recipients().len(), 2);
    for recipient in rewards.recipients() {
        assert!(recipient.granted());
        assert_eq!(recipient.base_xp(), 500);
        assert_eq!(recipient.job_xp(), 400);
        assert_eq!(recipient.currency(), 4);
        assert_eq!(recipient.items().get("minor_healing_potion"), Some(&1));
        assert_eq!(recipient.items().get("forest_fiber"), Some(&1));
        assert_eq!(recipient.base_levels_gained(), 7);
        assert_eq!(recipient.job_levels_gained(), 5);
    }
    assert_eq!(rewards.recipients()[0].actor(), player);
    assert_eq!(rewards.recipients()[1].actor(), tank);

    let player_growth = simulation.progression_character(player).unwrap();
    assert_eq!(player_growth.base_level(), 8);
    assert_eq!(player_growth.job_level(), 6);
    assert_eq!(player_growth.unspent_stat_points(), 72);
    assert_eq!(player_growth.unspent_skill_points(), 5);
    assert_eq!(player_growth.wallet(), 4);

    // Invalid allocations leave both points and stats untouched.
    let before = player_growth.clone();
    assert_eq!(
        simulation.allocate_base_stat(&content, player, BaseStat::Intelligence, 0),
        Err(ProgressionError::ZeroAllocation)
    );
    assert_eq!(
        simulation.allocate_base_stat(&content, player, BaseStat::Intelligence, 26),
        Err(ProgressionError::InsufficientStatPoints)
    );
    assert_eq!(simulation.progression_character(player).unwrap(), &before);

    simulation
        .learn_skill_node(&content, player, "regen")
        .unwrap();

    // One INT and one VIT are applied atomically. Current resources do not refill.
    simulation
        .allocate_base_stat(&content, player, BaseStat::Intelligence, 1)
        .unwrap();
    simulation
        .allocate_base_stat(&content, player, BaseStat::Vitality, 1)
        .unwrap();
    let player_entity = simulation.world().entity(player).unwrap();
    assert_eq!(player_entity.maximum_hp(), 112);
    assert_eq!(player_entity.current_hp(), 65);
    assert_eq!(player_entity.mana().maximum_mp(), 108);
    assert_eq!(player_entity.mana().current_mp(), 60);

    let patient = simulation
        .spawn_entity_with_state(
            Health::new(50, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    los.set(player, patient, LineOfSight::Clear);
    for tick in 0..=20 {
        let requests = if tick == 0 {
            vec![CombatRequest::use_skill(player, patient, "al_heal")]
        } else {
            Vec::new()
        };
        simulation
            .advance_combat_tick(&content, &requests, &los)
            .unwrap();
    }
    // AL_HEAL's formula already includes effective INT and does not receive the
    // separate progression healing-power multiplier a second time.
    assert_eq!(simulation.world().entity(patient).unwrap().current_hp(), 62);

    // HoT pulses use source power at pulse time, so an existing status benefits
    // from later allocation instead of freezing the earlier coefficient.
    for _ in 0..20 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, patient, "regen")],
            &los,
        )
        .unwrap();
    simulation
        .allocate_base_stat(&content, player, BaseStat::Intelligence, 10)
        .unwrap();
    for _ in 0..20 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    assert_eq!(
        simulation.world().entity(patient).unwrap().current_hp(),
        68,
        "the live HoT pulse should use the newly allocated INT power"
    );

    // Report reads do not apply the same immutable reward summary twice.
    assert_eq!(
        simulation.progression_character(player).unwrap().base_xp(),
        500
    );
    assert_eq!(
        simulation.progression_character(player).unwrap().wallet(),
        4
    );
    assert_eq!(
        simulation
            .combat_report()
            .unwrap()
            .reward_summary()
            .unwrap()
            .session_id(),
        1
    );

    let next_slime = simulation
        .spawn_entity_with_state(
            Health::new(3, 3),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            next_slime,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(next_slime, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_combat_session_with_content(&content, &[player, tank], &[next_slime])
        .unwrap();
    let mut next_los = LineOfSightResults::new();
    next_los.set(tank, next_slime, LineOfSight::Clear);
    simulation
        .advance_combat_tick(
            &content,
            &[
                CombatRequest::use_skill(player, player, "quick_heal"),
                CombatRequest::use_skill(tank, next_slime, "tank_strike"),
            ],
            &next_los,
        )
        .unwrap();
    let scaled_report = simulation.combat_report().unwrap();
    assert_eq!(
        scaled_report.outcome(),
        healer_duty_core::CombatOutcome::Victory
    );
    assert_eq!(
        scaled_report
            .actor_report(player)
            .unwrap()
            .healing_effective(),
        18,
        "the common skill pipeline should record INT-scaled healing in the frozen report"
    );
    assert_eq!(
        scaled_report.reward_summary().unwrap().recipients()[0].base_xp(),
        500,
        "a new victory should grant its configured slime XP"
    );

    let growth_before_training_reset = simulation.progression_character(player).unwrap().clone();
    simulation.set_practice_access(true, &content);
    simulation.reset_training_state();
    assert_eq!(
        simulation.progression_character(player).unwrap(),
        &growth_before_training_reset,
        "training reset must preserve level, allocated stats, wallet and item stacks"
    );
}

#[test]
fn stat_cap_rejection_is_atomic_after_other_allocations_succeed() {
    let source = DEMO
        .replace("\"maximum_base_stat\": 99", "\"maximum_base_stat\": 7")
        .replace(
            "\"base_xp\":25,\"job_xp\":15,\"currency\":4",
            "\"base_xp\":500,\"job_xp\":400,\"currency\":4",
        );
    let content = ContentPack::load_json("progression-stat-cap.json", &source).unwrap();
    let (mut simulation, player, tank, slime, los) =
        setup_slime_battle(&content, Health::new(100, 100), 3);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, slime, "tank_strike")],
            &los,
        )
        .unwrap();

    let before_invalid = simulation.progression_character(player).unwrap().clone();
    assert_eq!(
        simulation.allocate_base_stat(&content, player, BaseStat::Strength, 7),
        Err(ProgressionError::StatCapExceeded)
    );
    assert_eq!(
        simulation.progression_character(player).unwrap(),
        &before_invalid
    );
    simulation
        .allocate_base_stat(&content, player, BaseStat::Strength, 6)
        .unwrap();
    let before_at_cap = simulation.progression_character(player).unwrap().clone();
    assert_eq!(
        simulation.allocate_base_stat(&content, player, BaseStat::Strength, 1),
        Err(ProgressionError::StatCapExceeded)
    );
    assert_eq!(
        simulation.progression_character(player).unwrap(),
        &before_at_cap
    );
}

#[test]
fn damage_over_time_uses_source_power_at_each_pulse() {
    let source = DEMO
        .replace(
            "\"power_basis_points_per_point\": 200",
            "\"power_basis_points_per_point\": 2000",
        )
        .replace(
            "\"base_xp\":25,\"job_xp\":15,\"currency\":4",
            "\"base_xp\":500,\"job_xp\":400,\"currency\":4",
        );
    let content = ContentPack::load_json("progression-dot.json", &source).unwrap();
    let (mut simulation, player, tank, slime, mut los) =
        setup_slime_battle(&content, Health::new(100, 100), 3);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, slime, "tank_strike")],
            &los,
        )
        .unwrap();
    assert!(
        simulation
            .progression_character(player)
            .unwrap()
            .unspent_stat_points()
            > 0
    );
    simulation
        .learn_skill_node(&content, player, "poison")
        .unwrap();

    let target = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    los.set(player, target, LineOfSight::Clear);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, target, "poison")],
            &los,
        )
        .unwrap();
    for _ in 0..10 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    simulation
        .allocate_base_stat(&content, player, BaseStat::Intelligence, 1)
        .unwrap();
    for _ in 0..20 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    assert_eq!(
        simulation.world().entity(target).unwrap().current_hp(),
        95,
        "the live DoT pulse should use the newly allocated INT power"
    );
}

#[test]
fn retreat_debug_effects_and_training_fixtures_do_not_grant_progression_rewards() {
    let content = ContentPack::embedded_demo().unwrap();
    let (mut retreat, player, tank, _slime, los) =
        setup_slime_battle(&content, Health::new(100, 100), 100);
    assert!(retreat.request_combat_retreat());
    retreat.advance_combat_tick(&content, &[], &los).unwrap();
    assert_eq!(
        retreat.combat_report().unwrap().outcome(),
        healer_duty_core::CombatOutcome::Retreat
    );
    assert_eq!(
        retreat
            .combat_report()
            .unwrap()
            .reward_summary()
            .unwrap()
            .failure(),
        Some(healer_duty_core::RewardFailure::SessionNotVictory)
    );
    assert!(
        retreat
            .combat_report()
            .unwrap()
            .reward_summary()
            .unwrap()
            .defeated_monsters()
            .is_empty(),
        "a retreat report must not label reward candidates as defeated monsters"
    );
    assert_eq!(retreat.progression_character(player).unwrap().base_xp(), 0);
    assert_eq!(retreat.progression_character(tank).unwrap().wallet(), 0);

    let (mut diagnostic, player, _tank, slime, los) =
        setup_slime_battle(&content, Health::new(100, 100), 3);
    diagnostic
        .advance_combat_tick_with_diagnostics(
            &content,
            &[],
            &[healer_duty_core::DiagnosticCommand::Damage {
                target: slime,
                amount: 4,
            }],
            &los,
        )
        .unwrap();
    assert_eq!(
        diagnostic
            .combat_report()
            .unwrap()
            .reward_summary()
            .unwrap()
            .failure(),
        Some(healer_duty_core::RewardFailure::DiagnosticEffectsUsed)
    );
    assert_eq!(
        diagnostic.progression_character(player).unwrap().base_xp(),
        0
    );

    // A normal skill that defeats an explicitly registered training fixture still
    // does not create a monster reward candidate.
    let (mut training, player, tank, old_slime, mut los) =
        setup_slime_battle(&content, Health::new(100, 100), 3);
    training.set_practice_access(true, &content);
    training.reset_training_state();
    assert!(training.despawn_entity(old_slime));
    let fixture = training
        .spawn_entity_with_state(
            Health::new(3, 3),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    training
        .register_field_actor(
            &content,
            fixture,
            FieldActorIdentity::new(FieldActorKind::TrainingFixture, "slime", "練習用fixture"),
            Some(NpcAssignment::new(fixture, NpcRole::Enemy, None)),
        )
        .unwrap();
    training
        .start_combat_session_with_content(&content, &[player, tank], &[fixture])
        .unwrap();
    los.set(tank, fixture, LineOfSight::Clear);
    training
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, fixture, "tank_strike")],
            &los,
        )
        .unwrap();
    let report = training.combat_report().unwrap();
    assert_eq!(report.outcome(), healer_duty_core::CombatOutcome::Victory);
    assert!(report.reward_summary().is_none());
    assert_eq!(training.progression_character(player).unwrap().base_xp(), 0);
}

#[test]
fn support_contributor_receives_shared_reward_after_being_knocked_out() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(10, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let wolf = simulation
        .spawn_entity_with_state(
            Health::new(1, 150),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(165, 180),
            Mana::new(100, 100),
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
    simulation
        .register_field_actor(
            &content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
            Some(NpcAssignment::new(tank, NpcRole::Tank, Some(player))),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            wolf,
            FieldActorIdentity::new(FieldActorKind::Monster, "forest_wolf", "森林狼"),
            Some(NpcAssignment::new(wolf, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_combat_session_with_content(&content, &[player, tank], &[wolf])
        .unwrap();
    let mut los = LineOfSightResults::new();
    los.set(player, tank, LineOfSight::Clear);
    los.set(player, wolf, LineOfSight::Clear);
    los.set(tank, player, LineOfSight::Clear);
    los.set(tank, wolf, LineOfSight::Clear);
    los.set(wolf, player, LineOfSight::Clear);
    los.set(wolf, tank, LineOfSight::Clear);
    let combat_tick = simulation
        .advance_combat_tick(
            &content,
            &[
                CombatRequest::use_skill(player, tank, "quick_heal"),
                CombatRequest::normal_attack(wolf, player),
                CombatRequest::normal_attack(tank, wolf),
            ],
            &los,
        )
        .unwrap();
    assert!(
        combat_tick.combat_events().iter().any(|event| matches!(
            event,
            healer_duty_core::CombatEvent::NormalAttackResolved { actor, .. }
                if *actor == wolf
        )),
        "the wolf should resolve its ordinary attack before the tank kills it: {:?}",
        combat_tick.combat_events()
    );
    let report = simulation.combat_report().unwrap_or_else(|| {
        panic!(
            "expected ordered normal attacks to finish the fixture; events={:?}, player_hp={}, wolf_hp={}",
            combat_tick.combat_events(),
            simulation.world().entity(player).unwrap().current_hp(),
            simulation.world().entity(wolf).unwrap().current_hp()
        )
    });
    assert_eq!(report.outcome(), healer_duty_core::CombatOutcome::Victory);
    assert_eq!(report.actor_report(player).unwrap().healing_effective(), 15);
    assert_eq!(report.actor_report(player).unwrap().knockouts(), 1);
    let rewards = report.reward_summary().unwrap();
    assert_eq!(rewards.recipients().len(), 2);
    assert!(
        rewards
            .recipients()
            .iter()
            .all(|recipient| recipient.granted())
    );
    assert_eq!(
        simulation.world().entity(player).unwrap().current_hp(),
        0,
        "reward receipt must not revive a KO contributor"
    );
    assert!(simulation.progression_character(player).unwrap().base_xp() > 0);
    simulation
        .allocate_base_stat(&content, player, BaseStat::Vitality, 1)
        .unwrap();
    let knocked_out_player = simulation.world().entity(player).unwrap();
    assert_eq!(knocked_out_player.current_hp(), 0);
    assert_eq!(knocked_out_player.maximum_hp(), 112);
}

#[test]
fn capped_xp_and_reward_rolls_are_deterministic_without_regranting_level_points() {
    let content = content_with_slime_reward(u64::MAX, u64::MAX);
    let finish_once = |simulation: &mut Simulation,
                       player: healer_duty_core::EntityId,
                       tank: healer_duty_core::EntityId,
                       slime: healer_duty_core::EntityId,
                       los: &LineOfSightResults| {
        // The previous fight left the tank skill on cooldown; let its ordinary
        // cooldown elapse outside combat before opening the next encounter.
        for _ in 0..21 {
            simulation.advance_combat_tick(&content, &[], los).unwrap();
        }
        simulation
            .start_combat_session_with_content(&content, &[player, tank], &[slime])
            .unwrap();
        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(tank, slime, "tank_strike")],
                los,
            )
            .unwrap();
        simulation
            .combat_report()
            .unwrap()
            .reward_summary()
            .unwrap()
            .clone()
    };
    let mut first = setup_slime_battle(&content, Health::new(100, 100), 3);
    // setup_slime_battle already opens the first session; its next normal tick
    // grants a deterministic summary.
    first
        .0
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(first.2, first.3, "tank_strike")],
            &first.4,
        )
        .unwrap();
    let first_summary = first
        .0
        .combat_report()
        .unwrap()
        .reward_summary()
        .unwrap()
        .clone();
    let mut second = setup_slime_battle(&content, Health::new(100, 100), 3);
    second
        .0
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(second.2, second.3, "tank_strike")],
            &second.4,
        )
        .unwrap();
    assert_eq!(
        first_summary,
        *second.0.combat_report().unwrap().reward_summary().unwrap(),
        "same seed, session, entity and recipient order must produce identical drops"
    );
    assert_eq!(
        first.0.progression_character(first.1).unwrap().base_level(),
        99
    );
    assert_eq!(
        first.0.progression_character(first.1).unwrap().job_level(),
        50
    );
    assert_eq!(
        first
            .0
            .progression_character(first.1)
            .unwrap()
            .unspent_stat_points(),
        1273
    );
    assert_eq!(
        first
            .0
            .progression_character(first.1)
            .unwrap()
            .unspent_skill_points(),
        49
    );
    assert_eq!(first_summary.recipients()[0].base_xp(), 405_234_427);
    assert_eq!(first_summary.recipients()[0].job_xp(), 3_753_621);

    let record = first.0.progression_character(first.1).unwrap();
    assert_eq!(
        record.base_xp_to_next_level(content.progression().unwrap()),
        None
    );
    let quote = record.stat_allocation_quote(content.progression().unwrap(), BaseStat::Strength);
    assert_eq!(quote.affordable_costs.len(), 98);
    assert_eq!(quote.affordable_costs.last(), Some(&628));
    let mut at_cap = first.0.clone();
    at_cap
        .allocate_base_stat(&content, first.1, BaseStat::Strength, 98)
        .unwrap();
    let record = at_cap.progression_character(first.1).unwrap();
    assert_eq!(record.base_stats().strength(), 99);
    assert_eq!(record.unspent_stat_points(), 645);
    assert_eq!(
        record
            .stat_allocation_quote(content.progression().unwrap(), BaseStat::Strength)
            .next_cost,
        None
    );
    assert_eq!(
        at_cap.allocate_base_stat(&content, first.1, BaseStat::Strength, 1),
        Err(ProgressionError::StatCapExceeded)
    );

    let next_slime = first
        .0
        .spawn_entity_with_state(
            Health::new(3, 3),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    first
        .0
        .register_field_actor(
            &content,
            next_slime,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(next_slime, NpcRole::Enemy, None)),
        )
        .unwrap();
    let mut next_los = first.4.clone();
    next_los.set(first.2, next_slime, LineOfSight::Clear);
    next_los.set(first.1, next_slime, LineOfSight::Clear);
    let next_summary = finish_once(&mut first.0, first.1, first.2, next_slime, &next_los);
    assert_eq!(next_summary.session_id(), 2);
    assert_eq!(next_summary.recipients()[0].base_xp(), 0);
    assert_eq!(next_summary.recipients()[0].job_xp(), 0);
    assert_eq!(next_summary.recipients()[0].base_levels_gained(), 0);
    assert_eq!(
        first
            .0
            .progression_character(first.1)
            .unwrap()
            .unspent_stat_points(),
        1273
    );
}

#[test]
fn successful_victory_without_party_contribution_has_no_reward() {
    let content = ContentPack::embedded_demo().unwrap();
    let (mut simulation, player, tank, _slime, los) =
        setup_slime_battle(&content, Health::new(100, 100), 0);
    // Starting a session around a KO monster exercises a victory with no combat
    // contribution event; the roster alone cannot mint rewards.
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    let summary = simulation
        .combat_report()
        .unwrap()
        .reward_summary()
        .unwrap();
    assert_eq!(
        summary.failure(),
        Some(healer_duty_core::RewardFailure::NoEligibleContribution)
    );
    assert!(summary.recipients().is_empty());
    assert_eq!(
        simulation.progression_character(player).unwrap().base_xp(),
        0
    );
    assert_eq!(simulation.progression_character(tank).unwrap().wallet(), 0);
}

#[test]
fn item_stack_capacity_failure_rejects_the_whole_recipient_reward() {
    let source = DEMO
        .replace(
            "\"chance_basis_points\":1800",
            "\"chance_basis_points\":10000",
        )
        .replace(
            "\"chance_basis_points\":4500",
            "\"chance_basis_points\":10000",
        )
        .replace(
            "\"id\":\"forest_fiber\", \"display_name\":\"森の繊維\"",
            "\"id\":\"forest_fiber\", \"display_name\":\"森の繊維\",\"stack_cap\":1",
        );
    let content = ContentPack::load_json("stack-cap-progression.json", &source).unwrap();
    let (mut simulation, player, tank, slime, mut los) =
        setup_slime_battle(&content, Health::new(100, 100), 3);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, slime, "tank_strike")],
            &los,
        )
        .unwrap();
    let first = simulation
        .combat_report()
        .unwrap()
        .reward_summary()
        .unwrap();
    assert!(first.recipients()[0].granted());
    assert_eq!(
        simulation
            .progression_character(player)
            .unwrap()
            .inventory()
            .get("forest_fiber"),
        Some(&1)
    );

    for _ in 0..21 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    let second_slime = simulation
        .spawn_entity_with_state(
            Health::new(3, 3),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            second_slime,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(second_slime, NpcRole::Enemy, None)),
        )
        .unwrap();
    los.set(player, second_slime, LineOfSight::Clear);
    los.set(tank, second_slime, LineOfSight::Clear);
    simulation
        .start_combat_session_with_content(&content, &[player, tank], &[second_slime])
        .unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, second_slime, "tank_strike")],
            &los,
        )
        .unwrap();
    let second = simulation
        .combat_report()
        .unwrap()
        .reward_summary()
        .unwrap();
    assert_eq!(
        second.failure(),
        Some(healer_duty_core::RewardFailure::CapacityExceeded)
    );
    assert!(
        second
            .recipients()
            .iter()
            .all(|recipient| !recipient.granted())
    );
    let growth = simulation.progression_character(player).unwrap();
    assert_eq!(
        growth.base_xp(),
        25,
        "XP must be atomic with currency and drops"
    );
    assert_eq!(growth.wallet(), 4);
    assert_eq!(growth.inventory().get("forest_fiber"), Some(&1));
    assert_eq!(growth.inventory().get("minor_healing_potion"), Some(&1));
}
