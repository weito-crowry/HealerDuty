use healer_duty_core::{
    CastCancelReason, CombatEvent, CombatRejectionReason, CombatRequest, ContentPack,
    DiagnosticCommand, Element, Faction, FieldActorIdentity, FieldActorKind, Health,
    InternalEffectEvent, LineOfSightResults, Mana, NpcAssignment, NpcRole, Simulation,
    TrainingCommand, WorldPosition,
};
use serde_json::{Value, json};

const DEMO: &str = include_str!("../content/demo.json");

fn content_with_slime_element(
    element: Element,
    light_power: u32,
    light_element: bool,
) -> ContentPack {
    let mut data: Value = serde_json::from_str(DEMO).unwrap();
    let healer = data["progression"]["classes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|class| class["id"] == "healer")
        .unwrap();
    healer["initial_stats"]["int"] = json!(40);
    let slime = data["monsters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|monster| monster["id"] == "slime")
        .unwrap();
    slime["element"] = serde_json::to_value(element).unwrap();
    let holylight = data["skills"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|skill| skill["id"] == "al_holylight")
        .unwrap();
    holylight["rank_parameters"][0]["effect"]["power_basis_points"] = json!(light_power);
    if !light_element {
        holylight.as_object_mut().unwrap().remove("damage_element");
    }
    ContentPack::load_json("phase4e1-holy-light.json", &data.to_string()).unwrap()
}

fn player_and_enemy(
    content: &ContentPack,
    enemy_position: WorldPosition,
) -> (
    Simulation,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
) {
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(10_000, 10_000),
            Mana::default(),
            Faction::Enemy,
            enemy_position,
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
            enemy,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(enemy, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation.set_practice_access(true, content);
    (simulation, player, enemy)
}

fn status_remaining(
    simulation: &Simulation,
    actor: healer_duty_core::EntityId,
    id: &str,
) -> Option<u64> {
    simulation
        .perception_view(actor)
        .unwrap()
        .self_statuses()
        .iter()
        .find(|status| status.id() == id)
        .map(|status| status.remaining_ticks())
}

fn clear_los(
    source: healer_duty_core::EntityId,
    target: healer_duty_core::EntityId,
) -> LineOfSightResults {
    let mut results = LineOfSightResults::new();
    results.clear(source, target);
    results
}

fn holy_light_requested(element: Element, power: u32, has_holy_element: bool) -> (u32, u32) {
    let content = content_with_slime_element(element, power, has_holy_element);
    let (mut simulation, player, enemy) =
        player_and_enemy(&content, WorldPosition::try_new(2.0, 0.0, 0.0).unwrap());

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
    let mp_before_holy = simulation
        .world()
        .entity(player)
        .unwrap()
        .mana()
        .current_mp();
    let cast = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                enemy,
                "al_holylight",
                1,
            )],
            &clear_los(player, enemy),
        )
        .unwrap();
    assert!(cast.combat_rejections().is_empty());
    let combat_status = simulation.combat_status(player).unwrap();
    let cast = combat_status.cast().unwrap();
    assert_eq!(cast.completes_at_tick() - cast.started_at_tick(), 38);
    for _ in 0..37 {
        simulation
            .advance_combat_tick(&content, &[], &clear_los(player, enemy))
            .unwrap();
    }
    assert!(simulation.combat_status(player).unwrap().cast().is_some());
    let completed = simulation
        .advance_combat_tick(&content, &[], &clear_los(player, enemy))
        .unwrap();
    assert!(simulation.combat_status(player).unwrap().cast().is_none());
    assert!(completed.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCompleted { actor, skill_id, skill_rank: 1, .. }
            if *actor == player && skill_id == "al_holylight"
    )));
    let requested = completed
        .internal_effects()
        .iter()
        .find_map(|effect| match effect {
            InternalEffectEvent::Damage {
                source,
                target,
                skill_id: Some(skill_id),
                requested,
                ..
            } if *source == player && *target == enemy && skill_id == "al_holylight" => {
                Some(*requested)
            }
            _ => None,
        })
        .expect("Holy Light uses the common damage path at cast completion");
    (
        requested,
        mp_before_holy
            - simulation
                .world()
                .entity(player)
                .unwrap()
                .mana()
                .current_mp(),
    )
}

#[test]
fn holy_light_requires_fresh_clear_los_at_cast_completion() {
    let content = ContentPack::embedded_demo().unwrap();
    let (mut simulation, player, enemy) =
        player_and_enemy(&content, WorldPosition::try_new(2.0, 0.0, 0.0).unwrap());
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                enemy,
                "al_holylight",
                1,
            )],
            &clear_los(player, enemy),
        )
        .unwrap();
    for _ in 0..39 {
        simulation
            .advance_combat_tick(&content, &[], &clear_los(player, enemy))
            .unwrap();
    }
    let mut blocked = LineOfSightResults::new();
    blocked.block(player, enemy);
    let completed = simulation
        .advance_combat_tick(&content, &[], &blocked)
        .unwrap();
    assert!(completed.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            actor,
            skill_id,
            reason: CastCancelReason::InvalidAtCompletion(
                CombatRejectionReason::LineOfSightBlocked
            ),
            ..
        } if *actor == player && skill_id == "al_holylight"
    )));
    assert!(!completed.internal_effects().iter().any(|effect| matches!(
        effect,
        InternalEffectEvent::Damage {
            skill_id: Some(skill_id),
            ..
        } if skill_id == "al_holylight"
    )));
}

#[test]
fn holy_light_uses_dex_cast_matk_mdef_and_holy_attribute_path() {
    let (neutral_holy, holy_light_spent) = holy_light_requested(Element::Neutral, 12_500, true);
    let (neutral_magic, _) = holy_light_requested(Element::Neutral, 10_000, false);
    let (dark, _) = holy_light_requested(Element::Dark, 12_500, true);
    let (undead, _) = holy_light_requested(Element::Undead, 12_500, true);
    let (holy, _) = holy_light_requested(Element::Holy, 12_500, true);

    assert!(
        neutral_holy > neutral_magic,
        "125% power should affect the MATK result"
    );
    assert_eq!(dark, neutral_holy * 125 / 100);
    assert_eq!(undead, neutral_holy * 150 / 100);
    assert_eq!(holy, 0, "Holy versus Holy level 1 is clamped to zero");
    assert_eq!(holy_light_spent, 15, "Holy Light spends its rank-1 SP cost");
}

#[test]
fn ruwach_clears_all_nearby_concealment_once_without_damage_to_visible_or_friendly_units() {
    let content = content_with_slime_element(Element::Neutral, 12_500, true);
    let (mut simulation, player, enemy) =
        player_and_enemy(&content, WorldPosition::try_new(1.9, 0.0, 1.9).unwrap());
    let visible_enemy = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let hidden_friend = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::default(),
            Faction::Ally,
            WorldPosition::try_new(-1.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let hidden_far = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(2.01, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_ruwach",
                1,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        status_remaining(&simulation, player, "al_ruwach"),
        Some(200)
    );
    for _ in 0..10 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_ruwach",
                1,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        status_remaining(&simulation, player, "al_ruwach"),
        Some(200)
    );
    assert_eq!(
        simulation
            .perception_view(player)
            .unwrap()
            .self_statuses()
            .iter()
            .find(|status| status.id() == "al_ruwach")
            .unwrap()
            .stacks(),
        1
    );

    let markers = [
        "hiding",
        "cloaking",
        "camouflage",
        "new_moon",
        "cloaking_exceed",
    ];
    let mut training = Vec::new();
    for status_id in markers {
        training.push(TrainingCommand::ApplyStatus {
            source: player,
            target: enemy,
            status_id: status_id.to_owned(),
        });
    }
    training.push(TrainingCommand::ApplyStatus {
        source: player,
        target: hidden_friend,
        status_id: "hiding".to_owned(),
    });
    training.push(TrainingCommand::ApplyStatus {
        source: player,
        target: hidden_far,
        status_id: "hiding".to_owned(),
    });
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &training,
            &LineOfSightResults::new(),
        )
        .unwrap();

    let revealed = simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    let removed = revealed
        .internal_effects()
        .iter()
        .filter(|effect| {
            matches!(
                effect,
                InternalEffectEvent::StatusRemoved {
                    target,
                    skill_id: Some(skill_id),
                    ..
                } if *target == enemy && skill_id == "al_ruwach"
            )
        })
        .count();
    assert_eq!(
        removed, 5,
        "all native hidden status variants are cleared together"
    );
    let damage = revealed
        .internal_effects()
        .iter()
        .filter(|effect| {
            matches!(
                effect,
                InternalEffectEvent::Damage {
                    target,
                    skill_id: Some(skill_id),
                    ..
                } if *target == enemy && skill_id == "al_ruwach"
            )
        })
        .count();
    assert_eq!(damage, 1, "multiple concealment statuses produce one hit");
    assert!(!revealed.internal_effects().iter().any(|effect| matches!(
        effect,
        InternalEffectEvent::Damage { target, skill_id: Some(skill_id), .. }
            if (*target == visible_enemy || *target == hidden_friend || *target == hidden_far)
                && skill_id == "al_ruwach"
    )));
    assert_eq!(status_remaining(&simulation, hidden_friend, "hiding"), None);
    assert_eq!(
        status_remaining(&simulation, hidden_far, "hiding"),
        Some(1199)
    );
    assert_eq!(
        simulation
            .world()
            .entity(visible_enemy)
            .unwrap()
            .current_hp(),
        500
    );
    assert_eq!(
        simulation
            .world()
            .entity(hidden_friend)
            .unwrap()
            .current_hp(),
        500
    );
}

#[test]
fn ruwach_save_expiry_and_ko_cleanup_keep_core_status_lifecycle() {
    let content = ContentPack::embedded_demo().unwrap();
    let (mut simulation, player, _enemy) =
        player_and_enemy(&content, WorldPosition::try_new(1.0, 0.0, 0.0).unwrap());
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_ruwach",
                1,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    simulation.allocate_character_id(player).unwrap();
    let mut assignments = Vec::new();
    for (role, definition_id, display_name, maximum_hp, maximum_mp) in [
        (NpcRole::Tank, "tank", "タンク", 180, 100),
        (NpcRole::Melee, "melee_dps", "近接", 110, 0),
        (NpcRole::Mage, "magic_dps", "魔術師", 120, 100),
    ] {
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(maximum_hp, maximum_hp),
                Mana::new(maximum_mp, maximum_mp),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        let assignment = NpcAssignment::new(actor, role, Some(player));
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::PartyMember, definition_id, display_name),
                Some(assignment.clone()),
            )
            .unwrap();
        simulation.allocate_character_id(actor).unwrap();
        assignments.push(assignment);
    }
    simulation
        .configure_npc_roster(&content, &assignments)
        .unwrap();
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    simulation.set_practice_access(false, &content);
    let saved = simulation.save_json(&content, "forest").unwrap();
    let mut restored = Simulation::from_save_json(&content, "forest", &saved).unwrap();
    assert_eq!(status_remaining(&restored, player, "al_ruwach"), Some(200));
    for _ in 0..199 {
        restored
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    assert_eq!(status_remaining(&restored, player, "al_ruwach"), Some(1));
    restored
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert_eq!(status_remaining(&restored, player, "al_ruwach"), Some(0));
    restored
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert_eq!(status_remaining(&restored, player, "al_ruwach"), None);

    simulation.set_practice_access(true, &content);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_ruwach",
                1,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: player,
            amount: 1000,
        }])
        .unwrap();
    assert_eq!(simulation.world().entity(player).unwrap().current_hp(), 0);
    assert_eq!(status_remaining(&simulation, player, "al_ruwach"), None);
}
