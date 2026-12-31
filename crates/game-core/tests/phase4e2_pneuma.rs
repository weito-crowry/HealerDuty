use healer_duty_core::{
    AttackRangeClass, CombatEvent, CombatFeedbackKind, CombatOutcome, CombatRejectionReason,
    CombatRequest, ContentPack, Faction, FieldActorIdentity, FieldActorKind, Health,
    InternalEffectEvent, LineOfSight, LineOfSightResults, Mana, NpcAssignment, NpcRole, SaveError,
    SenseLevel, Simulation, TargetRule, TrainingCommand, WorldPosition,
};
use serde_json::{Value, json};

const DEMO: &str = include_str!("../content/demo.json");

fn content_with_attack_ranges(entries: &[(&str, &str)]) -> ContentPack {
    let mut data: Value = serde_json::from_str(DEMO).unwrap();
    for (skill_id, class) in entries {
        let skill = data["skills"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|skill| skill["id"] == *skill_id)
            .unwrap_or_else(|| panic!("missing skill {skill_id}"));
        skill["attack_range_class"] = json!(class);
    }
    ContentPack::load_json("phase4e2-pneuma.json", &data.to_string()).unwrap()
}

fn content_with_long_staff() -> ContentPack {
    let mut data: Value = serde_json::from_str(DEMO).unwrap();
    let staff = data["items"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|item| item["id"] == "healing_staff")
        .unwrap();
    staff["equipment"]["attack_range_class"] = json!("long");
    let shop_item = data["shops"][0]["items"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|item| item["item_id"] == "healing_staff")
        .unwrap();
    shop_item["buy_price"] = json!(1);
    shop_item["sell_price"] = json!(1);
    let slime = data["monsters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|monster| monster["id"] == "slime")
        .unwrap();
    slime["max_hp"] = json!(1);
    slime["reward"]["currency"] = json!(1);
    ContentPack::load_json("phase4e2-long-staff.json", &data.to_string()).unwrap()
}

fn content_with_initial_pneuma() -> ContentPack {
    let mut data: Value = serde_json::from_str(DEMO).unwrap();
    let tree = data["skill_trees"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|tree| tree["class_id"] == "healer")
        .unwrap();
    let node = tree["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|node| node["id"] == "acolyte_al_pneuma_rank_1")
        .unwrap();
    node["point_cost"] = json!(0);
    node["initial"] = json!(true);
    node["required_job_level"] = json!(1);
    node["prerequisites"] = json!([]);
    node["skill_prerequisites"] = json!([]);
    ContentPack::load_json("phase4e2-save.json", &data.to_string()).unwrap()
}

fn position(x: f32, y: f32, z: f32) -> WorldPosition {
    WorldPosition::try_new(x, y, z).unwrap()
}

fn spawn(
    simulation: &mut Simulation,
    faction: Faction,
    hp: u32,
    mp: u32,
    position: WorldPosition,
) -> healer_duty_core::EntityId {
    simulation
        .spawn_entity_with_state(Health::new(hp, hp), Mana::new(mp, mp), faction, position)
        .unwrap()
}

fn ground_facts(
    actor: healer_duty_core::EntityId,
    position: WorldPosition,
    valid: bool,
    los: LineOfSight,
) -> LineOfSightResults {
    let mut facts = LineOfSightResults::new();
    facts.set_ground_position(actor, position, valid, los);
    facts
}

fn place(
    simulation: &mut Simulation,
    content: &ContentPack,
    owner: healer_duty_core::EntityId,
    position: WorldPosition,
) -> healer_duty_core::TickResult {
    simulation
        .advance_combat_tick(
            content,
            &[CombatRequest::use_skill_at_ground(
                owner,
                position,
                "al_pneuma",
            )],
            &ground_facts(owner, position, true, LineOfSight::Clear),
        )
        .unwrap()
}

#[test]
fn pneuma_definition_and_ground_placement_match_pre_renewal_values() {
    let content = ContentPack::embedded_demo().unwrap();
    let skill = content.skill("al_pneuma").unwrap();
    assert_eq!(skill.target(), TargetRule::GroundPosition);
    assert_eq!(skill.range_m(), 9);
    let rank = skill.rank_parameters(1).unwrap();
    assert_eq!(rank.mana_cost(), 10);
    assert_eq!(rank.cast_ticks(), 0);
    assert_eq!(rank.cooldown_ticks(), 0);
    assert_eq!(rank.gcd_ticks(), 0);
    assert_eq!(rank.recovery_ticks(), 0);
    assert_eq!(rank.range_m(), 9);
    let ground = skill.ground_unit().unwrap();
    assert_eq!(ground.layout(), 1);
    assert_eq!(ground.duration_ticks(), 200);
    assert!(ground.no_damage());
    assert!(ground.no_enemy());
    assert!(ground.no_reiteration());
    assert!(ground.ranged_single_unit());
    for conflict in [
        "al_pneuma",
        "mg_safetywall",
        "mh_steinwand",
        "sc_maelstrom",
        "sa_landprotector",
    ] {
        assert!(ground.conflict_skill_ids().iter().any(|id| id == conflict));
    }
    assert!(
        !ground
            .conflict_skill_ids()
            .iter()
            .any(|id| id == "pr_sanctuary" || id == "al_warp")
    );

    let mut simulation = Simulation::new_practice();
    let owner = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        WorldPosition::ZERO,
    );
    let center = position(9.0, 0.0, 0.0);
    let result = place(&mut simulation, &content, owner, center);
    assert!(result.combat_rejections().is_empty());
    assert!(result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::GroundUnitPlaced { actor, ground_unit_id, skill_id }
            if *actor == owner && ground_unit_id.as_u64() == 1 && skill_id == "al_pneuma"
    )));
    assert_eq!(simulation.combat_status(owner).unwrap().current_mp(), 90);
    let placed = &simulation.ground_unit_projections()[0];
    assert_eq!(placed.id().as_u64(), 1);
    assert_eq!(placed.owner(), owner);
    assert_eq!(placed.position(), center);
    assert_eq!(placed.layout(), 1);
    assert_eq!(placed.expires_at_tick(), 201);

    let overlap = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_ground(
                owner,
                position(8.0, 0.0, 1.0),
                "al_pneuma",
            )],
            &ground_facts(owner, position(8.0, 0.0, 1.0), true, LineOfSight::Clear),
        )
        .unwrap();
    assert_eq!(
        overlap.combat_rejections()[0].reason(),
        CombatRejectionReason::GroundUnitOverlap
    );
    assert_eq!(simulation.combat_status(owner).unwrap().current_mp(), 90);

    let enemy_owner = spawn(&mut simulation, Faction::Enemy, 100, 100, center);
    let cross_owner_overlap = place(&mut simulation, &content, enemy_owner, center);
    assert_eq!(
        cross_owner_overlap.combat_rejections()[0].reason(),
        CombatRejectionReason::GroundUnitOverlap
    );
    assert_eq!(
        simulation.combat_status(enemy_owner).unwrap().current_mp(),
        100
    );
    assert_eq!(simulation.ground_unit_projections().len(), 1);

    while simulation.snapshot().tick() < 200 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    assert_eq!(simulation.ground_unit_projections().len(), 1);
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert!(simulation.ground_unit_projections().is_empty());

    let map_position = position(-3.0, 0.0, 0.0);
    place(&mut simulation, &content, owner, map_position);
    assert_eq!(simulation.ground_unit_projections().len(), 1);

    for (ground_valid, los, expected) in [
        (
            false,
            LineOfSight::Clear,
            CombatRejectionReason::InvalidGround,
        ),
        (
            true,
            LineOfSight::Blocked,
            CombatRejectionReason::LineOfSightBlocked,
        ),
        (
            true,
            LineOfSight::NotQueried,
            CombatRejectionReason::LineOfSightUnavailable,
        ),
    ] {
        let candidate = position(4.0, 0.0, 4.0);
        let result = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_ground(
                    owner,
                    candidate,
                    "al_pneuma",
                )],
                &ground_facts(owner, candidate, ground_valid, los),
            )
            .unwrap();
        assert_eq!(result.combat_rejections()[0].reason(), expected);
        assert_eq!(simulation.combat_status(owner).unwrap().current_mp(), 80);
    }

    let out_of_range = position(9.1, 0.0, 0.0);
    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_ground(
                owner,
                out_of_range,
                "al_pneuma",
            )],
            &ground_facts(owner, out_of_range, true, LineOfSight::Clear),
        )
        .unwrap();
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::OutOfRange
    );
    assert_eq!(simulation.combat_status(owner).unwrap().current_mp(), 80);

    let unavailable = position(-5.0, 0.0, -4.0);
    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_ground(
                owner,
                unavailable,
                "al_pneuma",
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::GroundPositionUnavailable
    );
    assert_eq!(simulation.combat_status(owner).unwrap().current_mp(), 80);

    let attacker = spawn(
        &mut simulation,
        Faction::Enemy,
        100,
        100,
        position(-1.0, 0.0, 0.0),
    );
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: attacker,
                target: owner,
                amount: 100,
            }],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert!(!simulation.world().entity(owner).unwrap().is_alive());
    assert_eq!(simulation.ground_unit_projections().len(), 1);
    let mut compatibility: Value = serde_json::to_value(&simulation).unwrap();
    let state = compatibility.as_object_mut().unwrap();
    state.remove("ground_units");
    state.remove("next_ground_unit_id");
    let restored: Simulation = serde_json::from_value(compatibility).unwrap();
    assert!(restored.ground_unit_projections().is_empty());
    simulation.clear_ground_units_for_map_change();
    assert!(simulation.ground_unit_projections().is_empty());

    let mut poor = Simulation::new_practice();
    let poor_owner = spawn(&mut poor, Faction::Ally, 100, 5, WorldPosition::ZERO);
    let poor_position = position(2.0, 0.0, 0.0);
    let result = poor
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_ground(
                poor_owner,
                poor_position,
                "al_pneuma",
            )],
            &ground_facts(poor_owner, poor_position, true, LineOfSight::Clear),
        )
        .unwrap();
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::NotEnoughMana
    );
    assert_eq!(poor.combat_status(poor_owner).unwrap().current_mp(), 5);
    assert!(poor.ground_unit_projections().is_empty());
}

#[test]
fn long_physical_is_blocked_but_short_magic_and_dot_use_their_own_paths() {
    let content = content_with_attack_ranges(&[("practice_strike", "long")]);
    let mut simulation = Simulation::new_practice();
    let owner = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        position(3.0, 0.0, 0.0),
    );
    let protected = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        WorldPosition::ZERO,
    );
    let attacker = spawn(
        &mut simulation,
        Faction::Enemy,
        100,
        100,
        position(-2.0, 0.0, 0.0),
    );
    simulation
        .set_sense_level(protected, SenseLevel::Precise)
        .unwrap();
    place(&mut simulation, &content, owner, WorldPosition::ZERO);
    simulation
        .start_combat_session(&[owner, protected], &[attacker])
        .unwrap();

    let mut los = LineOfSightResults::new();
    los.clear(attacker, protected);
    let blocked = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(
                attacker,
                protected,
                "practice_strike",
            )],
            &los,
        )
        .unwrap();
    assert_eq!(
        simulation.world().entity(protected).unwrap().current_hp(),
        100
    );
    assert!(blocked.events().is_empty());
    assert!(
        !blocked
            .internal_effects()
            .iter()
            .any(|event| matches!(event, InternalEffectEvent::Damage { .. }))
    );
    assert_eq!(simulation.threat_for_internal(protected, attacker), 0);
    assert!(blocked.internal_effects().iter().any(|event| matches!(
        event,
        InternalEffectEvent::AttackBlocked { source, target, skill_id, ground_skill_id }
            if *source == attacker && *target == protected
                && skill_id.as_deref() == Some("practice_strike")
                && ground_skill_id == "al_pneuma"
    )));
    let feedback = simulation
        .project_combat_feedback(protected, &blocked, &content)
        .unwrap();
    assert!(
        feedback
            .iter()
            .any(|event| event.kind() == CombatFeedbackKind::AttackBlocked)
    );

    for _ in 0..19 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    let short = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(
                attacker,
                protected,
                "enemy_strike",
            )],
            &los,
        )
        .unwrap();
    assert!(simulation.world().entity(protected).unwrap().current_hp() < 100);
    assert!(
        short
            .internal_effects()
            .iter()
            .any(|event| matches!(event, InternalEffectEvent::Damage { .. }))
    );

    let mut magic_simulation = Simulation::new_practice();
    let attacker = spawn(
        &mut magic_simulation,
        Faction::Ally,
        100,
        100,
        position(-3.0, 0.0, 0.0),
    );
    let owner = spawn(
        &mut magic_simulation,
        Faction::Enemy,
        100,
        100,
        WorldPosition::ZERO,
    );
    let target = spawn(
        &mut magic_simulation,
        Faction::Enemy,
        100,
        100,
        position(0.5, 0.0, 0.0),
    );
    place(
        &mut magic_simulation,
        &content,
        owner,
        position(0.5, 0.0, 0.0),
    );
    let mut magic_los = LineOfSightResults::new();
    magic_los.clear(attacker, target);
    magic_simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(attacker, target, "magic_bolt")],
            &magic_los,
        )
        .unwrap();
    let mut magic_impact = None;
    for _ in 0..20 {
        let tick = magic_simulation
            .advance_combat_tick(&content, &[], &magic_los)
            .unwrap();
        if tick
            .internal_effects()
            .iter()
            .any(|event| matches!(event, InternalEffectEvent::Damage { skill_id: Some(id), .. } if id == "magic_bolt"))
        {
            magic_impact = Some(tick);
            break;
        }
    }
    assert!(magic_impact.is_some());
    assert!(
        magic_simulation
            .world()
            .entity(target)
            .unwrap()
            .current_hp()
            < 100
    );

    let mut dot_simulation = Simulation::new_practice();
    let attacker = spawn(
        &mut dot_simulation,
        Faction::Enemy,
        100,
        100,
        position(-3.0, 0.0, 0.0),
    );
    let owner = spawn(
        &mut dot_simulation,
        Faction::Ally,
        100,
        100,
        position(3.0, 0.0, 0.0),
    );
    let target = spawn(
        &mut dot_simulation,
        Faction::Ally,
        100,
        100,
        WorldPosition::ZERO,
    );
    place(&mut dot_simulation, &content, owner, WorldPosition::ZERO);
    let mut dot_los = LineOfSightResults::new();
    dot_los.clear(attacker, target);
    dot_simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(attacker, target, "spider_venom")],
            &dot_los,
        )
        .unwrap();
    let mut poison_damage_seen = false;
    for _ in 0..40 {
        let tick = dot_simulation
            .advance_combat_tick(&content, &[], &dot_los)
            .unwrap();
        poison_damage_seen |= tick.internal_effects().iter().any(|event| {
            matches!(
                event,
                InternalEffectEvent::Damage { target: damaged, status_id: Some(status), .. }
                    if *damaged == target && status == "poison"
            )
        });
        if poison_damage_seen {
            break;
        }
    }
    assert!(poison_damage_seen);
    assert!(dot_simulation.world().entity(target).unwrap().current_hp() < 100);

    let mut recovery_simulation = Simulation::new_practice();
    let owner = spawn(
        &mut recovery_simulation,
        Faction::Ally,
        100,
        100,
        position(3.0, 0.0, 0.0),
    );
    let healer = spawn(
        &mut recovery_simulation,
        Faction::Ally,
        100,
        100,
        position(-2.0, 0.0, 0.0),
    );
    let patient = recovery_simulation
        .spawn_entity_with_state(
            Health::new(40, 100),
            Mana::new(20, 20),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let enemy = spawn(
        &mut recovery_simulation,
        Faction::Enemy,
        100,
        100,
        position(4.0, 0.0, 0.0),
    );
    place(
        &mut recovery_simulation,
        &content,
        owner,
        WorldPosition::ZERO,
    );
    recovery_simulation
        .start_combat_session(&[owner, healer, patient], &[enemy])
        .unwrap();
    let mut recovery_los = LineOfSightResults::new();
    recovery_los.clear(healer, patient);
    let recovery = recovery_simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(healer, patient, "quick_heal")],
            &recovery_los,
        )
        .unwrap();
    assert!(recovery.combat_rejections().is_empty());
    assert!(
        recovery_simulation
            .world()
            .entity(patient)
            .unwrap()
            .current_hp()
            > 40
    );
}

#[test]
fn normal_attack_uses_explicit_skill_range_metadata_and_ground_unit_lifecycle() {
    let content = content_with_attack_ranges(&[("slime_slam", "long")]);
    assert_eq!(
        content.skill("slime_slam").unwrap().attack_range_class(),
        Some(AttackRangeClass::Long)
    );
    assert_eq!(
        content.skill("enemy_strike").unwrap().attack_range_class(),
        Some(AttackRangeClass::Short)
    );
    let mut simulation = Simulation::new_practice();
    let owner = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        position(3.0, 0.0, 0.0),
    );
    let target = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        WorldPosition::ZERO,
    );
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        100,
        100,
        position(-1.0, 0.0, 0.0),
    );
    simulation
        .register_field_actor(
            &content,
            enemy,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(enemy, NpcRole::Enemy, None)),
        )
        .unwrap();
    place(&mut simulation, &content, owner, WorldPosition::ZERO);
    simulation
        .start_combat_session(&[owner, target], &[enemy])
        .unwrap();
    let mut los = LineOfSightResults::new();
    los.clear(enemy, target);

    let mut blocked = None;
    for _ in 0..45 {
        let tick = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::normal_attack(enemy, target)],
                &los,
            )
            .unwrap();
        if tick.combat_events().iter().any(|event| matches!(
            event,
            CombatEvent::NormalAttackResolved { actor, target: attacked, effective_damage: None, .. }
                if *actor == enemy && *attacked == target
        )) {
            blocked = Some(tick);
            break;
        }
    }
    let blocked = blocked.expect("long NPC normal attack should hit the Pneuma gate");
    assert_eq!(simulation.world().entity(target).unwrap().current_hp(), 100);
    assert!(
        blocked
            .internal_effects()
            .iter()
            .any(|event| matches!(event, InternalEffectEvent::AttackBlocked { .. }))
    );
    assert_eq!(simulation.threat_for_internal(target, enemy), 0);
    assert!(simulation.request_combat_retreat());
    simulation.advance_combat_tick(&content, &[], &los).unwrap();
    assert_eq!(simulation.ground_unit_projections().len(), 1);
    assert_eq!(
        simulation
            .combat_report()
            .unwrap()
            .actor_report(enemy)
            .unwrap()
            .damage_dealt(),
        0
    );

    let mut compatibility: Value = serde_json::to_value(&simulation).unwrap();
    let state = compatibility.as_object_mut().unwrap();
    state.remove("ground_units");
    state.remove("next_ground_unit_id");
    let restored: Simulation = serde_json::from_value(compatibility).unwrap();
    assert!(restored.ground_unit_projections().is_empty());

    simulation.clear_ground_units_for_map_change();
    assert!(simulation.ground_unit_projections().is_empty());
}

#[test]
fn long_physical_area_uses_the_same_pneuma_blocking_pipeline() {
    let content = content_with_attack_ranges(&[("enemy_sweep", "long")]);
    let mut simulation = Simulation::new_practice();
    let owner = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        position(3.0, 0.0, 0.0),
    );
    let target = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        position(0.5, 0.0, 0.0),
    );
    let caster = spawn(
        &mut simulation,
        Faction::Enemy,
        100,
        100,
        position(-2.0, 0.0, 0.0),
    );
    place(&mut simulation, &content, owner, WorldPosition::ZERO);
    simulation
        .start_combat_session(&[owner, target], &[caster])
        .unwrap();
    let mut los = LineOfSightResults::new();
    los.clear(caster, target);

    let started = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(caster, target, "enemy_sweep")],
            &los,
        )
        .unwrap();
    assert!(started.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastStarted { skill_id, .. } if skill_id == "enemy_sweep"
    )));
    let mut impact = None;
    for _ in 0..20 {
        let tick = simulation.advance_combat_tick(&content, &[], &los).unwrap();
        if tick.internal_effects().iter().any(|event| {
            matches!(
                event,
                InternalEffectEvent::AttackBlocked { skill_id: Some(id), .. } if id == "enemy_sweep"
            )
        }) {
            impact = Some(tick);
            break;
        }
    }
    let impact = impact.expect("ranged physical AoE should use Pneuma");
    assert_eq!(simulation.world().entity(target).unwrap().current_hp(), 100);
    assert!(
        !impact
            .internal_effects()
            .iter()
            .any(|event| matches!(event, InternalEffectEvent::Damage { .. }))
    );
}

#[test]
fn equipped_weapon_metadata_classifies_player_normal_attack_without_distance_guessing() {
    let content = content_with_long_staff();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        WorldPosition::ZERO,
    );
    let slime = spawn(&mut simulation, Faction::Enemy, 1, 0, WorldPosition::ZERO);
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
            slime,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(slime, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_combat_session_with_content(&content, &[player], &[slime])
        .unwrap();
    let mut initial_los = LineOfSightResults::new();
    initial_los.clear(player, slime);
    let mut victory = false;
    for _ in 0..45 {
        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::normal_attack(player, slime)],
                &initial_los,
            )
            .unwrap();
        if let Some(report) = simulation.combat_report() {
            victory = report.outcome() == CombatOutcome::Victory;
            break;
        }
    }
    assert!(victory, "shop fixture must fund one weapon purchase");
    assert_eq!(
        simulation.progression_character(player).unwrap().wallet(),
        1
    );
    let instance = simulation
        .buy_item(&content, player, "safe_camp", "healing_staff", 1)
        .unwrap()[0];
    simulation.equip_item(&content, player, instance).unwrap();
    let owner = spawn(
        &mut simulation,
        Faction::Enemy,
        100,
        100,
        position(0.5, 0.0, 0.0),
    );
    let target = spawn(
        &mut simulation,
        Faction::Enemy,
        100,
        100,
        position(0.5, 0.0, 0.0),
    );
    place(&mut simulation, &content, owner, position(0.5, 0.0, 0.0));
    simulation
        .start_combat_session(&[player], &[owner, target])
        .unwrap();
    let mut los = LineOfSightResults::new();
    los.clear(player, target);

    let mut blocked = None;
    for _ in 0..45 {
        let tick = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::normal_attack(player, target)],
                &los,
            )
            .unwrap();
        if tick.combat_events().iter().any(|event| matches!(
            event,
            CombatEvent::NormalAttackResolved { actor, target: attacked, effective_damage: None, .. }
                if *actor == player && *attacked == target
        )) {
            blocked = Some(tick);
            break;
        }
    }
    let blocked = blocked.expect("long equipped weapon attack should hit Pneuma");
    assert_eq!(simulation.world().entity(target).unwrap().current_hp(), 100);
    assert!(
        blocked
            .internal_effects()
            .iter()
            .any(|event| matches!(event, InternalEffectEvent::AttackBlocked { .. }))
    );
}

#[test]
fn ordinary_save_schema_round_trips_ground_units_and_accepts_pre_feature_schema_six() {
    let content = content_with_initial_pneuma();
    let mut simulation = Simulation::new();
    let roles = [
        ("player", "プレイヤー", None, 100, 100),
        ("tank", "タンク", Some(NpcRole::Tank), 180, 100),
        ("melee_dps", "近接", Some(NpcRole::Melee), 110, 0),
        ("magic_dps", "魔法", Some(NpcRole::Mage), 120, 100),
    ];
    let mut actors = Vec::new();
    for (index, (definition_id, display_name, role, maximum_hp, maximum_mp)) in
        roles.into_iter().enumerate()
    {
        let actor_position = position(1000.0 + index as f32, 0.0, 1000.0);
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(maximum_hp, maximum_hp),
                Mana::new(maximum_mp, maximum_mp),
                Faction::Ally,
                actor_position,
            )
            .unwrap();
        let identity = if role.is_some() {
            FieldActorIdentity::new(FieldActorKind::PartyMember, definition_id, display_name)
        } else {
            FieldActorIdentity::new(FieldActorKind::Player, definition_id, display_name)
        };
        let assignment = role.map(|role| NpcAssignment::new(actor, role, actors.first().copied()));
        simulation
            .register_field_actor(&content, actor, identity, assignment)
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
        .configure_npc_roster(&content, &assignments)
        .unwrap();
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    let ground_position = simulation.world().entity(actors[0]).unwrap().position();
    place(&mut simulation, &content, actors[0], ground_position);

    let saved = simulation.save_json(&content, "forest").unwrap();
    let envelope: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(envelope["schema_version"], json!(7));
    let restored = Simulation::from_save_json(&content, "forest", &saved).unwrap();
    assert_eq!(restored.ground_unit_projections().len(), 1);
    assert_eq!(
        restored.ground_unit_projections()[0].position(),
        ground_position
    );
    assert_eq!(restored.ground_unit_projections()[0].owner(), actors[0]);

    let mut previous_schema_six = envelope;
    previous_schema_six["schema_version"] = json!(6);
    let saved_simulation = previous_schema_six["simulation"].as_object_mut().unwrap();
    saved_simulation.remove("ground_units");
    saved_simulation.remove("next_ground_unit_id");
    saved_simulation.remove("world_transfer");
    let restored_legacy =
        Simulation::from_save_json(&content, "forest", &previous_schema_six.to_string()).unwrap();
    assert!(restored_legacy.ground_unit_projections().is_empty());
    assert_eq!(
        Simulation::from_save_json(&content, "different-map", &saved),
        Err(SaveError::MapMismatch)
    );
}
