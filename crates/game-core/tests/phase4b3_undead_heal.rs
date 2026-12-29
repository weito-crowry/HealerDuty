use healer_duty_core::{
    CombatFeedbackKind, CombatOutcome, CombatRejectionReason, CombatRequest, ContentPack, Element,
    Faction, FieldActorIdentity, FieldActorKind, Health, InternalEffectEvent, LineOfSight,
    LineOfSightResults, Mana, NpcAssignment, NpcRole, Race, SenseLevel, Simulation,
    UndeadDetectionType, WorldPosition, is_undead,
};
use serde_json::Value;

const DEMO: &str = include_str!("../content/demo.json");

fn content_with_slime(race: Race, element: Element, element_level: u8) -> ContentPack {
    let mut data: Value = serde_json::from_str(DEMO).unwrap();
    let slime = data["monsters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|monster| monster["id"] == "slime")
        .unwrap();
    slime["race"] = serde_json::to_value(race).unwrap();
    slime["element"] = serde_json::to_value(element).unwrap();
    slime["element_level"] = Value::from(element_level);
    ContentPack::load_json("phase4b3-undead.json", &data.to_string()).unwrap()
}

fn field_duel(
    content: &ContentPack,
    player_mp: u32,
) -> (
    Simulation,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
) {
    field_duel_with_enemy_hp(content, player_mp, 100)
}

fn field_duel_with_enemy_hp(
    content: &ContentPack,
    player_mp: u32,
    enemy_hp: u32,
) -> (
    Simulation,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
) {
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(10_000, 10_000),
            Mana::new(player_mp, player_mp),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let slime = simulation
        .spawn_entity_with_state(
            Health::new(enemy_hp, enemy_hp),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Healer"),
            None,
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
    simulation.set_practice_access(true, content);
    (simulation, player, slime)
}

fn clear_duel_los(
    player: healer_duty_core::EntityId,
    slime: healer_duty_core::EntityId,
) -> LineOfSightResults {
    let mut line_of_sight = LineOfSightResults::new();
    line_of_sight.set(player, slime, LineOfSight::Clear);
    line_of_sight.set(slime, player, LineOfSight::Clear);
    line_of_sight
}

#[test]
fn undead_detection_modes_match_battle_check_undead_defaults() {
    assert!(is_undead(
        Race::Brute,
        Element::Undead,
        UndeadDetectionType::ElementOnly
    ));
    assert!(!is_undead(
        Race::Undead,
        Element::Water,
        UndeadDetectionType::ElementOnly
    ));
    assert!(is_undead(
        Race::Undead,
        Element::Water,
        UndeadDetectionType::RaceOnly
    ));
    assert!(is_undead(
        Race::Undead,
        Element::Water,
        UndeadDetectionType::RaceOrElement
    ));
    assert!(is_undead(
        Race::Brute,
        Element::Undead,
        UndeadDetectionType::RaceOrElement
    ));
}

#[test]
fn old_monster_content_defaults_to_formless_neutral_level_one() {
    let mut data: Value = serde_json::from_str(DEMO).unwrap();
    let slime = data["monsters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|monster| monster["id"] == "slime")
        .unwrap();
    slime.as_object_mut().unwrap().remove("race");
    slime.as_object_mut().unwrap().remove("element");
    slime.as_object_mut().unwrap().remove("element_level");
    let tank_role = data["npc_roles"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|role| role["role"] == "tank")
        .unwrap();
    tank_role.as_object_mut().unwrap().remove("race");
    tank_role.as_object_mut().unwrap().remove("element");
    tank_role.as_object_mut().unwrap().remove("element_level");
    let content = ContentPack::load_json("phase4b3-old-content.json", &data.to_string()).unwrap();
    let slime = content.monster("slime").unwrap();
    assert_eq!(slime.race(), Race::Formless);
    assert_eq!(slime.element(), Element::Neutral);
    assert_eq!(slime.element_level(), 1);
    let tank_role = content.npc_role(NpcRole::Tank).unwrap();
    assert_eq!(tank_role.race(), Race::DemiHuman);
    assert_eq!(tank_role.element(), Element::Neutral);
    assert_eq!(tank_role.element_level(), 1);
}

#[test]
fn player_rejects_friendly_undead_but_npc_healer_can_heal_it() {
    let mut data: Value = serde_json::from_str(DEMO).unwrap();
    let tank = data["npc_roles"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|role| role["role"] == "tank")
        .unwrap();
    tank["race"] = serde_json::to_value(Race::Undead).unwrap();
    tank["element"] = serde_json::to_value(Element::Undead).unwrap();
    let content =
        ContentPack::load_json("phase4b3-friendly-undead.json", &data.to_string()).unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(200, 200),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let healer = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(500, 500),
            Faction::Ally,
            WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(50, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Healer"),
            None,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            healer,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "mage", "NPC healer"),
            Some(NpcAssignment::new(healer, NpcRole::Mage, None)),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Undead tank"),
            Some(NpcAssignment::new(tank, NpcRole::Tank, None)),
        )
        .unwrap();
    simulation.set_practice_access(true, &content);

    let rejected_player_heal = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player, tank, "al_heal", 10,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        rejected_player_heal.combat_rejections()[0].reason(),
        CombatRejectionReason::InvalidTarget
    );
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        200
    );

    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                healer,
                healer,
                "al_blessing",
                10,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    for _ in 0..25 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    let mut line_of_sight = LineOfSightResults::new();
    line_of_sight.set(healer, tank, LineOfSight::Clear);
    let healed = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                healer, tank, "al_heal", 10,
            )],
            &line_of_sight,
        )
        .unwrap();
    assert!(healed.combat_rejections().is_empty());
    assert_eq!(simulation.world().entity(tank).unwrap().current_hp(), 100);
}

#[test]
fn al_blessing_applies_through_combat_request_to_hostile_demon_and_element_undead() {
    for (race, element) in [
        (Race::Demon, Element::Water),
        (Race::Brute, Element::Undead),
    ] {
        let content = content_with_slime(race, element, 1);
        let (mut simulation, player, enemy) = field_duel(&content, 500);
        let los = clear_duel_los(player, enemy);
        let applied = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    enemy,
                    "al_blessing",
                    10,
                )],
                &los,
            )
            .unwrap();

        assert!(applied.combat_rejections().is_empty());
        assert!(applied.internal_effects().iter().any(|effect| matches!(
            effect,
            InternalEffectEvent::StatusApplied {
                source,
                target,
                skill_id: Some(skill_id),
                status_id,
                ..
            } if *source == player && *target == enemy && skill_id == "al_blessing" && status_id == "al_blessing"
        )));
        assert_eq!(simulation.world().entity(enemy).unwrap().current_hp(), 100);
        assert_eq!(
            simulation
                .world()
                .entity(player)
                .unwrap()
                .mana()
                .current_mp(),
            436
        );
        assert_eq!(
            simulation
                .combat_status(player)
                .unwrap()
                .recovery_remaining_ticks(),
            0
        );
        let feedback = simulation
            .project_combat_feedback(player, &applied, &content)
            .unwrap();
        assert!(feedback.iter().any(|event| {
            event.kind() == CombatFeedbackKind::StatusApplied && event.target() == Some(enemy)
        }));
    }
}

#[test]
fn al_blessing_keeps_friendly_party_targeting_and_rejects_rank_overflow() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(500, 500),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Healer"),
            None,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
            Some(NpcAssignment::new(tank, NpcRole::Tank, None)),
        )
        .unwrap();
    simulation.set_practice_access(true, &content);
    let mut los = LineOfSightResults::new();
    los.set(player, tank, LineOfSight::Clear);

    let invalid_rank = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                tank,
                "al_blessing",
                11,
            )],
            &los,
        )
        .unwrap();
    assert_eq!(
        invalid_rank.combat_rejections()[0].reason(),
        CombatRejectionReason::SkillRankNotLearned
    );
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        500
    );

    let applied = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                tank,
                "al_blessing",
                10,
            )],
            &los,
        )
        .unwrap();
    assert!(applied.combat_rejections().is_empty());
    assert!(applied.internal_effects().iter().any(|effect| matches!(
        effect,
        InternalEffectEvent::StatusApplied {
            source,
            target,
            skill_id: Some(skill_id),
            status_id,
            ..
        } if *source == player && *target == tank && skill_id == "al_blessing" && status_id == "al_blessing"
    )));
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        436
    );
    let feedback = simulation
        .project_combat_feedback(player, &applied, &content)
        .unwrap();
    assert!(feedback.iter().any(|event| {
        event.kind() == CombatFeedbackKind::StatusApplied && event.target() == Some(tank)
    }));
}

#[test]
fn al_blessing_rejects_other_hostiles_and_undetected_undead_race_without_spending_mp() {
    for (race, element) in [
        (Race::Formless, Element::Water),
        (Race::Undead, Element::Water),
    ] {
        let content = content_with_slime(race, element, 1);
        let (mut simulation, player, enemy) = field_duel(&content, 500);
        let los = clear_duel_los(player, enemy);
        let rejected = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    enemy,
                    "al_blessing",
                    10,
                )],
                &los,
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::InvalidTarget
        );
        assert_eq!(
            simulation
                .world()
                .entity(player)
                .unwrap()
                .mana()
                .current_mp(),
            500
        );
        assert!(!rejected.internal_effects().iter().any(|effect| matches!(
            effect,
            InternalEffectEvent::StatusApplied {
                target,
                status_id,
                ..
            } if *target == enemy && status_id == "al_blessing"
        )));
        let feedback = simulation
            .project_combat_feedback(player, &rejected, &content)
            .unwrap();
        assert!(feedback.iter().any(|event| {
            event.kind() == CombatFeedbackKind::RequestRejected
                && event.target() == Some(enemy)
                && event.rejection_reason() == Some(CombatRejectionReason::InvalidTarget)
        }));
    }
}

#[test]
fn al_blessing_special_hostile_request_keeps_range_and_los_checks() {
    let content = content_with_slime(Race::Demon, Element::Water, 1);
    let (mut out_of_range, player, enemy) = field_duel(&content, 500);
    out_of_range
        .commit_space_positions(&[(enemy, WorldPosition::try_new(10.0, 0.0, 0.0).unwrap())])
        .unwrap();
    let range_rejection = out_of_range
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                enemy,
                "al_blessing",
                10,
            )],
            &clear_duel_los(player, enemy),
        )
        .unwrap();
    assert_eq!(
        range_rejection.combat_rejections()[0].reason(),
        CombatRejectionReason::OutOfRange
    );
    assert_eq!(
        out_of_range
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        500
    );

    let (mut blocked, blocked_player, blocked_enemy) = field_duel(&content, 500);
    let mut blocked_los = clear_duel_los(blocked_player, blocked_enemy);
    blocked_los.set(blocked_player, blocked_enemy, LineOfSight::Blocked);
    let los_rejection = blocked
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                blocked_player,
                blocked_enemy,
                "al_blessing",
                10,
            )],
            &blocked_los,
        )
        .unwrap();
    assert_eq!(
        los_rejection.combat_rejections()[0].reason(),
        CombatRejectionReason::LineOfSightBlocked
    );
    assert_eq!(
        blocked
            .world()
            .entity(blocked_player)
            .unwrap()
            .mana()
            .current_mp(),
        500
    );
}

#[test]
fn al_heal_uses_common_damage_path_for_hostile_undead_and_keeps_holy_scaling() {
    let content = content_with_slime(Race::Brute, Element::Undead, 1);
    let (mut simulation, player, slime) = field_duel(&content, 500);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_blessing",
                10,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    simulation
        .set_sense_level(player, SenseLevel::Precise)
        .unwrap();
    simulation
        .start_combat_session_with_content(&content, &[player], &[slime])
        .unwrap();
    let line_of_sight = clear_duel_los(player, slime);

    let tick = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player, slime, "al_heal", 10,
            )],
            &line_of_sight,
        )
        .unwrap();

    assert!(tick.combat_rejections().is_empty());
    assert!(tick.internal_effects().iter().any(|effect| matches!(
        effect,
        InternalEffectEvent::Damage {
            source,
            target,
            skill_id: Some(skill_id),
            requested: 126,
            effective: 100,
            ..
        } if *source == player && *target == slime && skill_id == "al_heal"
    )));
    assert_eq!(simulation.world().entity(slime).unwrap().current_hp(), 0);
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        396
    );
    assert_eq!(
        simulation
            .combat_status(player)
            .unwrap()
            .recovery_remaining_ticks(),
        20
    );
    let feedback = simulation
        .project_combat_feedback(player, &tick, &content)
        .unwrap();
    assert!(feedback.iter().any(|event| {
        event.kind() == CombatFeedbackKind::Damage
            && event.target() == Some(slime)
            && event.skill_id() == Some("al_heal")
            && event.amount() == Some(100)
    }));
    let report = simulation.combat_report().unwrap();
    assert_eq!(report.outcome(), CombatOutcome::Victory);
    assert_eq!(report.actor_report(player).unwrap().damage_dealt(), 100);
    assert_eq!(report.actor_report(player).unwrap().mana_spent(), 40);
}

#[test]
fn undead_al_heal_damage_enters_the_existing_threat_table() {
    let content = content_with_slime(Race::Brute, Element::Undead, 1);
    let (mut simulation, player, enemy) = field_duel_with_enemy_hp(&content, 500, 500);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_blessing",
                10,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    for _ in 0..25 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    simulation
        .start_combat_session_with_content(&content, &[player], &[enemy])
        .unwrap();
    let los = clear_duel_los(player, enemy);
    let tick = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player, enemy, "al_heal", 10,
            )],
            &los,
        )
        .unwrap();
    assert!(tick.combat_rejections().is_empty());
    assert_eq!(simulation.world().entity(enemy).unwrap().current_hp(), 374);
    assert_eq!(simulation.threat_for_internal(enemy, player), 127);
    assert_eq!(simulation.threat_target(enemy), Some(player));
}

#[test]
fn al_heal_rejects_hostile_non_undead_and_blocked_undead_without_spending_mp() {
    let content = ContentPack::embedded_demo().unwrap();
    let (mut simulation, player, enemy) = field_duel(&content, 200);
    simulation
        .start_combat_session_with_content(&content, &[player], &[enemy])
        .unwrap();
    let mut los = clear_duel_los(player, enemy);
    let non_undead = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player, enemy, "al_heal", 1,
            )],
            &los,
        )
        .unwrap();
    assert_eq!(
        non_undead.combat_rejections()[0].reason(),
        CombatRejectionReason::InvalidTarget
    );
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        200
    );

    let undead_content = content_with_slime(Race::Brute, Element::Undead, 1);
    let (mut undead_simulation, undead_player, undead_enemy) = field_duel(&undead_content, 200);
    undead_simulation
        .start_combat_session_with_content(&undead_content, &[undead_player], &[undead_enemy])
        .unwrap();
    los = clear_duel_los(undead_player, undead_enemy);
    los.set(undead_player, undead_enemy, LineOfSight::Blocked);
    let blocked = undead_simulation
        .advance_combat_tick(
            &undead_content,
            &[CombatRequest::use_skill_at_rank(
                undead_player,
                undead_enemy,
                "al_heal",
                1,
            )],
            &los,
        )
        .unwrap();
    assert_eq!(
        blocked.combat_rejections()[0].reason(),
        CombatRejectionReason::LineOfSightBlocked
    );
    assert_eq!(
        undead_simulation
            .world()
            .entity(undead_player)
            .unwrap()
            .mana()
            .current_mp(),
        200
    );
}

#[test]
fn non_progression_npc_heal_uses_runtime_intelligence_instead_of_forcing_zero() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let healer = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let ally = simulation
        .spawn_entity_with_state(
            Health::new(50, 100),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation.set_practice_access(true, &content);

    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                healer,
                healer,
                "al_blessing",
                7,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    let mut line_of_sight = LineOfSightResults::new();
    line_of_sight.set(healer, ally, LineOfSight::Clear);
    let healed = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(healer, ally, "al_heal", 1)],
            &line_of_sight,
        )
        .unwrap();

    assert!(healed.combat_rejections().is_empty());
    assert!(healed.internal_effects().iter().any(|effect| matches!(
        effect,
        InternalEffectEvent::Heal {
            source,
            target,
            skill_id: Some(skill_id),
            requested: 12,
            effective: 12,
            ..
        } if *source == healer && *target == ally && skill_id == "al_heal"
    )));
    assert_eq!(simulation.world().entity(ally).unwrap().current_hp(), 62);
}

#[test]
fn al_heal_content_and_rank_bound_remain_explicit() {
    let content = ContentPack::embedded_demo().unwrap();
    let heal = content.skill("al_heal").unwrap();
    assert_eq!(heal.max_rank(), 10);
    assert_eq!(
        heal.target(),
        healer_duty_core::TargetRule::FriendlyOrUndeadHostile
    );
    assert!(healer_duty_core::formulas::pre_renewal::al_heal(1, 1, 11).is_none());

    let mut data: Value = serde_json::from_str(DEMO).unwrap();
    let skill = data["skills"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|skill| skill["id"] == "al_heal")
        .unwrap();
    skill["rank_parameters"].as_array_mut().unwrap().pop();
    assert!(ContentPack::load_json("phase4b3-rank-nine.json", &data.to_string()).is_err());
}
