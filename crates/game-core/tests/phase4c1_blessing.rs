use healer_duty_core::{
    CombatRejectionReason, CombatRequest, ContentPack, Faction, FieldActorIdentity, FieldActorKind,
    Health, InternalEffectEvent, LineOfSight, LineOfSightResults, Mana, NpcAssignment, NpcRole,
    Simulation, TrainingCommand, WorldPosition,
};
use serde_json::Value;

const DEMO: &str = include_str!("../content/demo.json");

struct Fixture {
    simulation: Simulation,
    player: healer_duty_core::EntityId,
    tank: healer_duty_core::EntityId,
    enemy: healer_duty_core::EntityId,
    los: LineOfSightResults,
}

fn content_with_blessing_ranks(initial_ranks: &[u8], with_curse_and_stone: bool) -> ContentPack {
    let mut data: Value = serde_json::from_str(DEMO).unwrap();
    let trees = data["skill_trees"].as_array_mut().unwrap();
    let mut updated = 0;
    for tree in trees {
        for node in tree["nodes"].as_array_mut().unwrap() {
            if node["grant"]["skill_id"] == "al_blessing"
                && node["grant"]["rank"] == 1
                && initial_ranks.contains(&1)
            {
                node["initial"] = Value::Bool(true);
                node["point_cost"] = Value::from(0);
                node["prerequisites"] = Value::Array(Vec::new());
                node["skill_prerequisites"] = Value::Array(Vec::new());
                updated += 1;
            }
        }
    }
    assert_eq!(updated, if initial_ranks.contains(&1) { 1 } else { 0 });
    if with_curse_and_stone {
        for id in ["curse", "stone"] {
            data["statuses"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!({
                    "id": id,
                    "short_name": id,
                    "classification": "harmful",
                    "duration_ticks": 300,
                    "dispellable": false,
                    "stacking": "refresh",
                    "modifiers": [{"kind": "damage_reduction", "basis_points": 0}]
                }));
        }
    }
    ContentPack::load_json("phase4c1-blessing.json", &data.to_string()).unwrap()
}

fn setup(content: &ContentPack, player_mp: u32, tank_x: f32, start_session: bool) -> Fixture {
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(player_mp, player_mp.max(100)),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(tank_x, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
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
            enemy,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(enemy, NpcRole::Enemy, None)),
        )
        .unwrap();
    if start_session {
        simulation
            .start_combat_session_with_content(content, &[player, tank], &[enemy])
            .unwrap();
    }
    let mut los = LineOfSightResults::new();
    for source in [player, tank, enemy] {
        for target in [player, tank, enemy] {
            if source != target {
                los.set(source, target, LineOfSight::Clear);
            }
        }
    }
    Fixture {
        simulation,
        player,
        tank,
        enemy,
        los,
    }
}

fn setup_saveable_field(content: &ContentPack) -> (Simulation, healer_duty_core::EntityId) {
    let mut simulation = Simulation::new();
    let members = [
        ("player", "プレイヤー", None, 100, 100),
        ("tank", "タンク", Some(NpcRole::Tank), 180, 100),
        ("melee_dps", "近接", Some(NpcRole::Melee), 110, 0),
        ("magic_dps", "魔法", Some(NpcRole::Mage), 120, 100),
    ];
    let mut actors = Vec::new();
    for (index, (definition_id, display_name, role, hp, mp)) in members.into_iter().enumerate() {
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(hp, hp),
                Mana::new(mp, mp),
                Faction::Ally,
                WorldPosition::try_new(1_000.0 + index as f32, 0.0, 1_000.0).unwrap(),
            )
            .unwrap();
        let identity = if role.is_some() {
            FieldActorIdentity::new(FieldActorKind::PartyMember, definition_id, display_name)
        } else {
            FieldActorIdentity::new(FieldActorKind::Player, definition_id, display_name)
        };
        let assignment = role.map(|role| NpcAssignment::new(actor, role, actors.first().copied()));
        simulation
            .register_field_actor(content, actor, identity, assignment)
            .unwrap();
        simulation.allocate_character_id(actor).unwrap();
        actors.push(actor);
    }
    let assignments = [
        (actors[1], NpcRole::Tank),
        (actors[2], NpcRole::Melee),
        (actors[3], NpcRole::Mage),
    ]
    .into_iter()
    .map(|(actor, role)| NpcAssignment::new(actor, role, Some(actors[0])))
    .collect::<Vec<_>>();
    simulation
        .configure_npc_roster(content, &assignments)
        .unwrap();
    simulation
        .configure_field_spawns(content, "forest")
        .unwrap();
    (simulation, actors[0])
}

#[test]
fn blessing_content_has_the_rank_contract_and_keeps_legacy_damage_blessing_separate() {
    let content = ContentPack::load_json("demo.json", DEMO).unwrap();
    let skill = content.skill("al_blessing").unwrap();
    assert_eq!(skill.max_rank(), 10);
    assert_eq!(skill.range_m(), 9);
    assert!(skill.requires_line_of_sight());
    assert_eq!(
        skill.target(),
        healer_duty_core::TargetRule::FriendlyOrDemonOrUndeadHostile
    );
    for rank in 1_u8..=10 {
        let parameters = skill.rank_parameters(rank).unwrap();
        assert_eq!(parameters.mana_cost(), 24 + 4 * u32::from(rank));
        assert_eq!(parameters.cast_ticks(), 0);
        assert_eq!(parameters.cooldown_ticks(), 0);
        assert_eq!(parameters.gcd_ticks(), 0);
        assert_eq!(parameters.recovery_ticks(), 0);
        assert_eq!(parameters.range_m(), 9);
        assert_eq!(
            parameters.effect().duration_ticks(),
            (40 + 20 * u32::from(rank)) * 20
        );
    }
    assert_eq!(skill.effect_ids(), &["apply_al_blessing"]);
    assert!(content.skill("custom_damage_blessing").is_some());
}

#[test]
fn blessing_recasts_replace_rank_and_duration_and_apply_to_party_npcs() {
    let content = content_with_blessing_ranks(&[1], false);
    let mut fixture = setup(&content, 500, 1.0, true);
    let player = fixture.player;

    let first = fixture
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_blessing",
                1,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert!(first.combat_rejections().is_empty());
    let player_entity = fixture.simulation.world().entity(player).unwrap();
    assert_eq!(player_entity.mana().current_mp(), 472);
    assert_eq!(player_entity.mana().maximum_mp(), 508);
    let first_view = fixture.simulation.perception_view(player).unwrap();
    let first_statuses = first_view.self_statuses();
    assert_eq!(first_statuses.len(), 1);
    assert_eq!(first_statuses[0].id(), "al_blessing");
    assert_eq!(first_statuses[0].remaining_ticks(), 1_200);
    fixture.simulation.set_practice_access(true, &content);

    let second = fixture
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_blessing",
                3,
            )],
            &fixture.los,
        )
        .unwrap();
    assert!(second.combat_rejections().is_empty());
    assert!(second.internal_effects().iter().any(|effect| matches!(
        effect,
        InternalEffectEvent::StatusRemoved { target, status_id, .. }
            if *target == player && status_id == "al_blessing"
    )));
    assert!(second.internal_effects().iter().any(|effect| matches!(
        effect,
        InternalEffectEvent::StatusApplied { target, status_id, .. }
            if *target == player && status_id == "al_blessing"
    )));
    let player_entity = fixture.simulation.world().entity(player).unwrap();
    assert_eq!(player_entity.mana().current_mp(), 436);
    assert_eq!(player_entity.mana().maximum_mp(), 524);
    let second_view = fixture.simulation.perception_view(player).unwrap();
    let statuses = second_view.self_statuses();
    assert_eq!(statuses.len(), 1);
    assert_eq!(statuses[0].remaining_ticks(), 2_000);
    let combat_status = fixture.simulation.combat_status(player).unwrap();
    assert_eq!(combat_status.cast(), None);
    assert_eq!(combat_status.cooldown_remaining_ticks("al_blessing"), 0);
    assert_eq!(combat_status.global_cooldown_remaining_ticks(), 0);
    assert_eq!(combat_status.recovery_remaining_ticks(), 0);

    let npc = fixture
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                fixture.tank,
                "al_blessing",
                3,
            )],
            &fixture.los,
        )
        .unwrap();
    assert!(npc.combat_rejections().is_empty());
    assert_eq!(
        fixture
            .simulation
            .world()
            .entity(fixture.tank)
            .unwrap()
            .mana()
            .maximum_mp(),
        124
    );
    assert_eq!(
        fixture
            .simulation
            .perception_view(fixture.tank)
            .unwrap()
            .self_statuses()
            .iter()
            .filter(|status| status.id() == "al_blessing")
            .count(),
        1
    );
}

#[test]
fn blessing_int_is_used_once_by_the_pre_renewal_heal_formula() {
    let content = content_with_blessing_ranks(&[1], false);
    let mut fixture = setup(&content, 500, 1.0, true);
    fixture.simulation.set_practice_access(true, &content);
    let player = fixture.player;
    fixture
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_blessing",
                3,
            )],
            &fixture.los,
        )
        .unwrap();
    let progression = fixture.simulation.progression_character(player).unwrap();
    let effective_intelligence = progression
        .base_stats()
        .intelligence()
        .saturating_add(progression.equipment_stat_bonuses().intelligence())
        .saturating_add(3);
    let expected = healer_duty_core::formulas::pre_renewal::al_heal(
        progression.base_level(),
        effective_intelligence,
        1,
    )
    .unwrap()
    .amount;
    let healed = fixture
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player, player, "al_heal", 1,
            )],
            &fixture.los,
        )
        .unwrap();
    assert!(healed.combat_rejections().is_empty());
    assert!(healed.internal_effects().iter().any(|effect| matches!(
        effect,
        InternalEffectEvent::Heal {
            source,
            target,
            skill_id: Some(skill_id),
            requested,
            ..
        } if *source == player && *target == player && skill_id == "al_heal" && *requested == expected
    )));
}

#[test]
fn blessing_rejects_insufficient_mp_wrong_target_blocked_los_and_out_of_range() {
    let content = content_with_blessing_ranks(&[1], false);
    let mut poor = setup(&content, 27, 1.0, true);
    let insufficient = poor
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                poor.player,
                poor.player,
                "al_blessing",
                1,
            )],
            &poor.los,
        )
        .unwrap();
    assert_eq!(
        insufficient.combat_rejections()[0].reason(),
        CombatRejectionReason::NotEnoughMana
    );
    assert_eq!(
        poor.simulation
            .world()
            .entity(poor.player)
            .unwrap()
            .mana()
            .current_mp(),
        27
    );
    assert!(
        poor.simulation
            .perception_view(poor.player)
            .unwrap()
            .self_statuses()
            .is_empty()
    );

    let mut blocked = setup(&content, 100, 1.0, true);
    blocked
        .los
        .set(blocked.player, blocked.tank, LineOfSight::Blocked);
    let result = blocked
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                blocked.player,
                blocked.tank,
                "al_blessing",
                1,
            )],
            &blocked.los,
        )
        .unwrap();
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::LineOfSightBlocked
    );

    let mut wrong_target = setup(&content, 100, 1.0, true);
    let result = wrong_target
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                wrong_target.player,
                wrong_target.enemy,
                "al_blessing",
                1,
            )],
            &wrong_target.los,
        )
        .unwrap();
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::InvalidTarget
    );

    let mut distant = setup(&content, 100, 10.0, true);
    let result = distant
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                distant.player,
                distant.tank,
                "al_blessing",
                1,
            )],
            &distant.los,
        )
        .unwrap();
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::OutOfRange
    );
}

#[test]
fn player_blessing_clears_curse_then_stone_without_applying_the_buff() {
    let content = content_with_blessing_ranks(&[1], true);
    let mut fixture = setup(&content, 500, 1.0, true);
    fixture.simulation.set_practice_access(true, &content);
    let player = fixture.player;
    fixture
        .simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[
                TrainingCommand::ApplyStatus {
                    source: fixture.enemy,
                    target: player,
                    status_id: "curse".to_owned(),
                },
                TrainingCommand::ApplyStatus {
                    source: fixture.enemy,
                    target: player,
                    status_id: "stone".to_owned(),
                },
            ],
            &fixture.los,
        )
        .unwrap();
    let first = fixture
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_blessing",
                1,
            )],
            &fixture.los,
        )
        .unwrap();
    assert!(first.combat_rejections().is_empty());
    let after_curse = fixture.simulation.perception_view(player).unwrap();
    assert_eq!(
        after_curse
            .self_statuses()
            .iter()
            .map(|status| status.id())
            .collect::<Vec<_>>(),
        vec!["stone"]
    );

    let second = fixture
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_blessing",
                1,
            )],
            &fixture.los,
        )
        .unwrap();
    assert!(second.combat_rejections().is_empty());
    assert!(
        fixture
            .simulation
            .perception_view(player)
            .unwrap()
            .self_statuses()
            .is_empty()
    );

    let third = fixture
        .simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_blessing",
                1,
            )],
            &fixture.los,
        )
        .unwrap();
    assert!(third.combat_rejections().is_empty());
    assert_eq!(
        fixture
            .simulation
            .perception_view(player)
            .unwrap()
            .self_statuses()[0]
            .id(),
        "al_blessing"
    );
}

#[test]
fn blessing_expires_and_legacy_saved_statuses_default_to_rank_one() {
    let content = content_with_blessing_ranks(&[1], false);
    let (mut simulation, player) = setup_saveable_field(&content);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_blessing",
                1,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .maximum_mp(),
        108
    );
    let current_mp = simulation
        .world()
        .entity(player)
        .unwrap()
        .mana()
        .current_mp();
    simulation
        .allocate_base_stat(
            &content,
            player,
            healer_duty_core::BaseStat::Intelligence,
            1,
        )
        .unwrap();
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .maximum_mp(),
        116
    );
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        current_mp
    );
    let saved = simulation.save_json(&content, "forest").unwrap();
    let mut legacy: Value = serde_json::from_str(&saved).unwrap();
    fn remove_rank_fields(value: &mut Value) {
        match value {
            Value::Object(object) => {
                object.remove("effect_rank");
                object.remove("stat_bonus_per_rank");
                for child in object.values_mut() {
                    remove_rank_fields(child);
                }
            }
            Value::Array(values) => values.iter_mut().for_each(remove_rank_fields),
            _ => {}
        }
    }
    remove_rank_fields(&mut legacy);
    let mut restored = Simulation::from_save_json(&content, "forest", &legacy.to_string()).unwrap();
    assert_eq!(
        restored.world().entity(player).unwrap().mana().maximum_mp(),
        116
    );
    assert_eq!(
        restored.perception_view(player).unwrap().self_statuses()[0].remaining_ticks(),
        1_200
    );
    for _ in 0..1_199 {
        restored
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    assert_eq!(
        restored.perception_view(player).unwrap().self_statuses()[0].remaining_ticks(),
        1
    );
    restored
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert_eq!(
        restored.perception_view(player).unwrap().self_statuses()[0].remaining_ticks(),
        0
    );
    restored
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert!(
        restored
            .perception_view(player)
            .unwrap()
            .self_statuses()
            .is_empty()
    );
    assert_eq!(
        restored.world().entity(player).unwrap().mana().maximum_mp(),
        108
    );
}
