use healer_duty_core::{
    BaseStat, CombatRejectionReason, CombatRequest, ContentPack, Faction, FieldActorIdentity,
    FieldActorKind, Health, InventoryError, LineOfSight, LineOfSightResults, Mana, NpcAssignment,
    NpcRole, ObservationTier, PerceptionAxis, Simulation, WorldPosition,
    formulas::pre_renewal::al_heal,
};

const DEMO: &str = include_str!("../content/demo.json");

type FundedShopSession = (
    ContentPack,
    Simulation,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
    healer_duty_core::EntityId,
    LineOfSightResults,
);

fn funded_shop_session() -> FundedShopSession {
    let mut data: serde_json::Value = serde_json::from_str(DEMO).unwrap();
    let slime = data["monsters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|monster| monster["id"] == "slime")
        .unwrap();
    slime["max_hp"] = serde_json::json!(1);
    slime["reward"]["base_xp"] = serde_json::json!(500);
    slime["reward"]["job_xp"] = serde_json::json!(400);
    slime["reward"]["currency"] = serde_json::json!(1000);
    for entry in data["loot_tables"][0]["entries"].as_array_mut().unwrap() {
        entry["chance_basis_points"] = serde_json::json!(10000);
    }
    let content = ContentPack::load_json("phase7cd-shop-fixture.json", &data.to_string()).unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(45, 100),
            Mana::new(20, 100),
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
            Health::new(1, 1),
            Mana::default(),
            Faction::Enemy,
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
            slime,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(slime, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_combat_session_with_content(&content, &[player, tank], &[slime])
        .unwrap();
    let mut los = LineOfSightResults::new();
    los.set(tank, slime, LineOfSight::Clear);
    (content, simulation, player, tank, slime, los)
}

fn wait_ticks(simulation: &mut Simulation, content: &ContentPack, count: usize) {
    for _ in 0..count {
        simulation
            .advance_combat_tick(content, &[], &LineOfSightResults::new())
            .unwrap();
    }
}

#[test]
fn ordinary_field_player_cannot_use_unlearned_skill_through_core_request() {
    let content = ContentPack::embedded_demo().unwrap();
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

    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, player, "barrier")],
            &LineOfSightResults::new(),
        )
        .unwrap();

    assert_eq!(result.combat_rejections().len(), 1);
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::SkillNotLearned
    );
}

#[test]
fn real_victory_funds_shop_inventory_consumables_and_equipment() {
    let (content, mut simulation, player, tank, slime, los) = funded_shop_session();
    assert_eq!(
        simulation.buy_item(&content, player, "safe_camp", "minor_healing_potion", 1),
        Err(InventoryError::ShopUnavailable)
    );
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(tank, slime, "tank_strike")],
            &los,
        )
        .unwrap();
    let progression = simulation.progression_character(player).unwrap();
    assert_eq!(progression.wallet(), 1000);
    assert_eq!(progression.job_level(), 6);
    assert_eq!(progression.unspent_skill_points(), 5);

    let before_full_stack = progression.clone();
    assert_eq!(
        simulation.buy_item(&content, player, "safe_camp", "minor_healing_potion", 100),
        Err(InventoryError::CapacityExceeded)
    );
    assert_eq!(
        simulation.progression_character(player).unwrap(),
        &before_full_stack
    );

    simulation
        .buy_item(&content, player, "safe_camp", "minor_healing_potion", 2)
        .unwrap();
    simulation
        .buy_item(&content, player, "safe_camp", "minor_mana_potion", 2)
        .unwrap();
    let staff = simulation
        .buy_item(&content, player, "safe_camp", "healing_staff", 1)
        .unwrap()[0];
    let armor = simulation
        .buy_item(&content, player, "safe_camp", "cloth_armor", 1)
        .unwrap()[0];
    let charm = simulation
        .buy_item(&content, player, "safe_camp", "sensing_charm", 1)
        .unwrap()[0];
    assert_ne!(staff, armor);
    assert_ne!(staff, charm);
    assert_eq!(
        simulation
            .progression_character(player)
            .unwrap()
            .inventory()["minor_healing_potion"],
        3
    );
    simulation
        .sell_stack_item(&content, player, "safe_camp", "forest_fiber", 1)
        .unwrap();
    assert!(
        !simulation
            .progression_character(player)
            .unwrap()
            .inventory()
            .contains_key("forest_fiber")
    );

    // Equipment perception is a separate source and disappears when the item leaves its slot.
    simulation.equip_item(&content, player, charm).unwrap();
    assert_eq!(
        simulation.observation_tier(player, PerceptionAxis::Hp),
        Ok(ObservationTier::Basic)
    );
    simulation
        .unequip_item(&content, player, healer_duty_core::EquipmentSlot::Accessory)
        .unwrap();
    assert_eq!(
        simulation.observation_tier(player, PerceptionAxis::Hp),
        Ok(ObservationTier::None)
    );
    simulation
        .learn_skill_node(&content, player, "hp_basic")
        .unwrap();
    simulation.equip_item(&content, player, charm).unwrap();
    simulation
        .unequip_item(&content, player, healer_duty_core::EquipmentSlot::Accessory)
        .unwrap();
    assert_eq!(
        simulation.observation_tier(player, PerceptionAxis::Hp),
        Ok(ObservationTier::Basic)
    );
    simulation
        .learn_skill_node(&content, player, "hp_precise")
        .unwrap();
    assert_eq!(
        simulation.observation_tier(player, PerceptionAxis::Hp),
        Ok(ObservationTier::Precise)
    );
    simulation.equip_item(&content, player, charm).unwrap();
    simulation
        .unequip_item(&content, player, healer_duty_core::EquipmentSlot::Accessory)
        .unwrap();
    assert_eq!(
        simulation.observation_tier(player, PerceptionAxis::Hp),
        Ok(ObservationTier::Precise)
    );
    assert_eq!(
        simulation.set_sense_level(player, healer_duty_core::SenseLevel::Precise),
        Err(healer_duty_core::PerceptionError::TrainingAccessDisabled)
    );

    simulation.equip_item(&content, player, staff).unwrap();
    simulation.equip_item(&content, player, armor).unwrap();
    let entity = simulation.world().entity(player).unwrap();
    assert_eq!(entity.maximum_hp(), 112);
    assert_eq!(entity.current_hp(), 45);
    assert_eq!(entity.mana().maximum_mp(), 116);
    assert_eq!(entity.mana().current_mp(), 20);

    simulation
        .allocate_base_stat(&content, player, BaseStat::Intelligence, 7)
        .unwrap();
    let progression = simulation.progression_character(player).unwrap();
    let heal_formula = al_heal(
        progression.base_level(),
        progression
            .base_stats()
            .intelligence()
            .saturating_add(progression.equipment_stat_bonuses().intelligence()),
        1,
    )
    .unwrap();
    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill_at_rank(
                player, player, "al_heal", 1,
            )],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert!(result.events().iter().any(|event| matches!(
        event,
        healer_duty_core::SimulationEvent::Healed { target, requested, .. }
            if *target == player && *requested == heal_formula.amount && *requested > 0
    )));
    wait_ticks(&mut simulation, &content, 20);
    wait_ticks(&mut simulation, &content, 5);

    let hp_before_potion = simulation.world().entity(player).unwrap().current_hp();
    let hp_use = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_item(player, "minor_healing_potion")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert!(hp_use.combat_rejections().is_empty());
    assert!(simulation.world().entity(player).unwrap().current_hp() > hp_before_potion);
    let cross_item_gcd = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_item(player, "minor_mana_potion")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        cross_item_gcd.combat_rejections()[0].reason(),
        CombatRejectionReason::GlobalCooldown
    );
    assert_eq!(
        simulation
            .progression_character(player)
            .unwrap()
            .inventory()["minor_mana_potion"],
        2
    );

    wait_ticks(&mut simulation, &content, 19);
    let mp_use = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_item(player, "minor_mana_potion")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert!(mp_use.combat_rejections().is_empty());
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        37
    );
    let global_cd = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_item(player, "minor_mana_potion")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        global_cd.combat_rejections()[0].reason(),
        CombatRejectionReason::GlobalCooldown
    );
    wait_ticks(&mut simulation, &content, 18);
    let item_cd = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_item(player, "minor_mana_potion")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        item_cd.combat_rejections()[0].reason(),
        CombatRejectionReason::Cooldown
    );
    wait_ticks(&mut simulation, &content, 19);
    let second_mp_use = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_item(player, "minor_mana_potion")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert!(second_mp_use.combat_rejections().is_empty());
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        67
    );
    wait_ticks(&mut simulation, &content, 19);
    let full_hp_use = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_item(player, "minor_healing_potion")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        full_hp_use.combat_rejections()[0].reason(),
        CombatRejectionReason::NoConsumableEffect
    );
    assert_eq!(
        simulation
            .progression_character(player)
            .unwrap()
            .inventory()["minor_healing_potion"],
        2
    );

    let staff_slot = healer_duty_core::EquipmentSlot::Weapon;
    assert_eq!(
        simulation
            .progression_character(player)
            .unwrap()
            .equipped_instance_id(staff_slot),
        Some(staff)
    );
    assert_eq!(
        simulation.sell_equipment_instance(&content, player, "safe_camp", "healing_staff", staff),
        Err(InventoryError::ItemEquipped)
    );
    simulation
        .unequip_item(&content, player, healer_duty_core::EquipmentSlot::Armor)
        .unwrap();
    assert_eq!(simulation.world().entity(player).unwrap().maximum_hp(), 100);
    assert_eq!(simulation.world().entity(player).unwrap().current_hp(), 100);
    simulation
        .unequip_item(&content, player, staff_slot)
        .unwrap();
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .maximum_mp(),
        156
    );
    assert_eq!(
        simulation
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        67
    );
    simulation
        .sell_equipment_instance(&content, player, "safe_camp", "healing_staff", staff)
        .unwrap();
    assert!(
        simulation
            .progression_character(player)
            .unwrap()
            .equipment_instance(staff)
            .is_none()
    );
}

#[test]
fn shop_rejects_out_of_range_and_dead_players_without_changing_wallet() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let outside = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(10.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            outside,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
            None,
        )
        .unwrap();
    assert_eq!(
        simulation.shop_available(&content, outside, "safe_camp"),
        Err(InventoryError::OutsideShopRange)
    );
    let player = simulation
        .spawn_entity_with_state(
            Health::new(0, 100),
            Mana::new(0, 100),
            Faction::Ally,
            WorldPosition::try_new(10.0, 0.0, 0.0).unwrap(),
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
    assert_eq!(
        simulation.shop_available(&content, player, "safe_camp"),
        Err(InventoryError::ActorDead)
    );
    assert_eq!(
        simulation.progression_character(player).unwrap().wallet(),
        0
    );
}
