use healer_duty_core::{
    CampaignId, CharacterId, CombatOutcome, CombatRequest, ContentPack, Faction,
    FieldActorIdentity, FieldActorKind, Health, LineOfSight, LineOfSightResults, Mana,
    NpcAssignment, NpcRole, Simulation, WorldPosition,
};

const DEMO: &str = include_str!("../content/demo.json");

fn ordinary_field() -> (ContentPack, Simulation, Vec<healer_duty_core::EntityId>) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let members = [
        ("player", "プレイヤー", None),
        ("tank", "タンク", Some(NpcRole::Tank)),
        ("melee_dps", "近接", Some(NpcRole::Melee)),
        ("magic_dps", "魔法", Some(NpcRole::Mage)),
    ];
    let mut actors = Vec::new();
    for (index, (definition_id, display_name, role)) in members.into_iter().enumerate() {
        let (maximum_hp, maximum_mp) =
            [(100_u32, 100_u32), (180, 100), (110, 0), (120, 100)][index];
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(maximum_hp - 20, maximum_hp),
                Mana::new(maximum_mp.saturating_sub(20), maximum_mp),
                Faction::Ally,
                WorldPosition::try_new(1000.0 + index as f32, 0.0, 1000.0).unwrap(),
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
        let character_id = simulation.allocate_character_id(actor).unwrap();
        assert_eq!(character_id.as_u64(), (index + 1) as u64);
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
    (content, simulation, actors)
}

fn legacy_demo_v3_skill_save(json: &str) -> serde_json::Value {
    let mut value: serde_json::Value = serde_json::from_str(json).unwrap();
    value["schema_version"] = serde_json::json!(6);
    value["content_version"] = serde_json::json!("demo-v3");
    value["simulation"]
        .as_object_mut()
        .unwrap()
        .remove("world_transfer");
    let records = value["simulation"]["progression"].as_object_mut().unwrap();
    for record in records.values_mut() {
        for field in ["learned_nodes", "previous_job_nodes"] {
            if let Some(nodes) = record[field].as_array_mut() {
                for node in nodes {
                    if node == "acolyte_al_heal_rank_1" {
                        *node = serde_json::json!("starter_basic_heal");
                    } else if node == "acolyte_al_heal_rank_2" {
                        *node = serde_json::json!("greater_heal");
                    } else if node == "custom_damage_blessing" {
                        *node = serde_json::json!("blessing");
                    }
                }
            }
        }
        if let Some(skills) = record["learned_skills"].as_array_mut() {
            for skill in skills {
                if skill == "al_heal" {
                    *skill = serde_json::json!("basic_heal");
                } else if skill == "custom_damage_blessing" {
                    *skill = serde_json::json!("blessing");
                }
            }
        }
        for field in ["learned_skill_ranks", "selected_skill_ranks"] {
            if let Some(ranks) = record[field].as_object_mut() {
                for (old, new) in [
                    ("al_heal", "basic_heal"),
                    ("custom_damage_blessing", "blessing"),
                ] {
                    if let Some(rank) = ranks.remove(old) {
                        ranks.insert(new.to_owned(), rank);
                    }
                }
            }
        }
    }
    value
}

fn add_paid_legacy_greater_heal(value: &mut serde_json::Value) {
    let player = &mut value["simulation"]["progression"]["1"];
    player["learned_nodes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("greater_heal"));
    player["learned_skills"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("greater_heal"));
    player["learned_skill_ranks"]["greater_heal"] = serde_json::json!(1);
    player["selected_skill_ranks"]["greater_heal"] = serde_json::json!(1);
    player["job_level"] = serde_json::json!(2);
    player["job_xp"] = serde_json::json!(30);
    player["unspent_skill_points"] = serde_json::json!(0);
    player["skill_point_history"]["acolyte"] = serde_json::json!({"earned":1,"spent":1});
}

fn spawn_slime(
    content: &ContentPack,
    simulation: &mut Simulation,
    maximum_hp: u32,
) -> healer_duty_core::EntityId {
    let slime = simulation
        .spawn_entity_with_state(
            Health::new(maximum_hp, maximum_hp),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(1.5, 0.0, 0.0).unwrap(),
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
    slime
}

fn legacy_mnd_snapshot(
    content: &ContentPack,
    simulation: &Simulation,
    schema_version: u32,
    player_mnd_allocation: u16,
    equip_legacy_healing_staff: bool,
) -> String {
    let mut value: serde_json::Value =
        serde_json::from_str(&simulation.save_json(content, "forest").unwrap()).unwrap();
    value["schema_version"] = serde_json::json!(schema_version);
    value["content_version"] = serde_json::json!("demo-v1");
    if schema_version == 1 {
        value["simulation"]
            .as_object_mut()
            .unwrap()
            .remove("campaign_id");
    }

    let records = value["simulation"]["progression"].as_object_mut().unwrap();
    let mut player_actor_key = None;
    for (actor_key, record) in records {
        let (str, vit, int) = match record["class_id"].as_str().unwrap() {
            "guardian" => (12, 16, 10),
            "striker" => (14, 12, 10),
            "mage" => (10, 10, 14),
            _ => (10, 10, 10),
        };
        let old_stats = serde_json::json!({
            "strength": str, "vitality": vit, "intelligence": int,
            "agility": 10, "dexterity": 10, "luck": 10,
        });
        record["baseline_stats"] = old_stats.clone();
        record["base_stats"] = old_stats;
        record["unspent_stat_points"] = serde_json::json!(0);
        let baseline = match record["class_id"].as_str().unwrap() {
            "healer" => 14_u16,
            "guardian" | "striker" => 10,
            "mage" => 12,
            other => panic!("unexpected legacy class {other}"),
        };
        let is_player = record["class_id"] == "healer";
        let allocated = if is_player {
            player_actor_key = Some(actor_key.clone());
            player_mnd_allocation
        } else {
            0
        };
        record["base_stats"]["mind"] = serde_json::json!(baseline + allocated);
        record["baseline_stats"]["mind"] = serde_json::json!(baseline);
        record["equipment_stat_bonuses"]["mind"] =
            serde_json::json!(if is_player && equip_legacy_healing_staff {
                2
            } else {
                0
            });
        if is_player && player_mnd_allocation > 0 {
            record["base_level"] = serde_json::json!(2);
            record["base_xp"] = serde_json::json!(40);
            record["unspent_stat_points"] =
                serde_json::json!(3_u32.saturating_sub(u32::from(player_mnd_allocation)));
        }
    }

    if equip_legacy_healing_staff {
        let player = player_actor_key.expect("legacy healer progression exists");
        let record = &mut value["simulation"]["progression"][&player];
        record["equipment_items"]["1"] = serde_json::json!({
            "instance_id": 1,
            "item_id": "healing_staff"
        });
        record["equipped_items"]["weapon"] = serde_json::json!(1);
        value["simulation"]["next_item_instance_id"] = serde_json::json!(2);
        let mana = &mut value["simulation"]["world"]["entities"][&player]["mana"];
        mana["current_mp"] = serde_json::json!(135);
        mana["maximum_mp"] = serde_json::json!(140);
    }

    value.to_string()
}

#[test]
fn ordinary_field_snapshot_restores_persistent_party_ids_and_spawn_queue() {
    let (content, simulation, actors) = ordinary_field();
    let json = simulation.save_json(&content, "forest").unwrap();

    let restored = Simulation::from_save_json(&content, "forest", &json).unwrap();
    assert_eq!(restored.tick(), simulation.tick());
    assert_eq!(restored.world(), simulation.world());
    for (index, actor) in actors.iter().copied().enumerate() {
        let character_id = restored.character_id(actor).unwrap();
        assert_eq!(character_id, CharacterId::from_raw((index + 1) as u64));
        assert_eq!(
            restored.progression_character(actor),
            simulation.progression_character(actor)
        );
    }
    assert!(simulation.field_spawn_candidates_due("forest"));
    assert!(restored.field_spawn_candidates_due("forest"));
    let candidates =
        (0..simulation.field_spawn_points("forest").unwrap().len()).collect::<Vec<_>>();
    let mut expected = simulation;
    let mut actual = restored;
    expected
        .set_field_spawn_candidates("forest", &candidates)
        .unwrap();
    actual
        .set_field_spawn_candidates("forest", &candidates)
        .unwrap();
    expected
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    actual
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert_eq!(actual.world(), expected.world());
    let active_monsters = actual
        .field_actor_registrations()
        .filter(|(_, registration)| registration.identity().kind() == FieldActorKind::Monster)
        .count();
    assert_eq!(active_monsters, 8);
    let after_spawn_snapshot = actual.save_json(&content, "forest").unwrap();
    let after_spawn_value: serde_json::Value = serde_json::from_str(&after_spawn_snapshot).unwrap();
    assert_eq!(
        after_spawn_value["simulation"]["field_spawns"]["forest"]["active"]
            .as_object()
            .unwrap()
            .len(),
        8
    );
    let after_spawn_restored =
        Simulation::from_save_json(&content, "forest", &after_spawn_snapshot).unwrap();
    let restored_field_value: serde_json::Value =
        serde_json::from_str(&after_spawn_restored.save_json(&content, "forest").unwrap()).unwrap();
    assert_eq!(after_spawn_restored.world(), actual.world());
    assert_eq!(
        restored_field_value["simulation"]["field_spawns"],
        after_spawn_value["simulation"]["field_spawns"]
    );

    let corpse_id = after_spawn_value["simulation"]["field_spawns"]["forest"]["active"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap()
        .clone();
    let saved_tick = after_spawn_value["saved_tick"].as_u64().unwrap();
    let mut corpse_snapshot = after_spawn_value.clone();
    corpse_snapshot["simulation"]["world"]["entities"][&corpse_id]["health"]["current_hp"] =
        serde_json::json!(0);
    corpse_snapshot["simulation"]["field_spawns"]["forest"]["active"][&corpse_id]["knocked_out_at"] =
        serde_json::json!(saved_tick);
    let corpse_restored =
        Simulation::from_save_json(&content, "forest", &corpse_snapshot.to_string()).unwrap();
    assert_eq!(
        corpse_restored
            .world()
            .entity(healer_duty_core::EntityId::from_raw(
                corpse_id.parse().unwrap()
            ))
            .unwrap()
            .current_hp(),
        0
    );
    let restored_corpse_value: serde_json::Value =
        serde_json::from_str(&corpse_restored.save_json(&content, "forest").unwrap()).unwrap();
    assert_eq!(
        restored_corpse_value["simulation"]["field_spawns"]["forest"]["active"][&corpse_id]["knocked_out_at"],
        serde_json::json!(saved_tick)
    );

    let original_monster_ids = actual
        .field_actor_registrations()
        .filter(|(_, registration)| registration.identity().kind() == FieldActorKind::Monster)
        .map(|(actor, _)| actor)
        .collect::<Vec<_>>();
    let retiring_actor = healer_duty_core::EntityId::from_raw(corpse_id.parse().unwrap());
    assert!(actual.despawn_entity(retiring_actor));
    let pending_snapshot = actual.save_json(&content, "forest").unwrap();
    let pending_value: serde_json::Value = serde_json::from_str(&pending_snapshot).unwrap();
    assert_eq!(
        pending_value["simulation"]["field_spawns"]["forest"]["pending_respawns"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let mut replay_source = actual;
    let mut replay_restored =
        Simulation::from_save_json(&content, "forest", &pending_snapshot).unwrap();
    let mut replacement_actor = None;
    for _ in 0..210 {
        for replay in [&mut replay_source, &mut replay_restored] {
            replay
                .set_field_spawn_candidates("forest", &candidates)
                .unwrap();
            replay
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        replacement_actor = replay_restored
            .field_actor_registrations()
            .filter(|(_, registration)| registration.identity().kind() == FieldActorKind::Monster)
            .map(|(actor, _)| actor)
            .find(|actor| {
                !original_monster_ids.contains(actor)
                    && replay_restored.world().entity(*actor).is_some()
            });
        if replacement_actor.is_some() {
            break;
        }
    }
    assert!(replacement_actor.is_some());
    assert!(replacement_actor.unwrap() > retiring_actor);
    assert_eq!(replay_source.world(), replay_restored.world());
}

#[test]
fn v4_xp_migration_preserves_levels_and_fraction_without_repeating() {
    let (content, simulation, actors) = ordinary_field();
    let mut old: serde_json::Value =
        serde_json::from_str(&simulation.save_json(&content, "forest").unwrap()).unwrap();
    old["schema_version"] = serde_json::json!(4);
    old["content_version"] = serde_json::json!("demo-v2");
    for record in old["simulation"]["progression"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        let object = record.as_object_mut().unwrap();
        object.remove("job");
        object.remove("previous_job_level");
        object.remove("previous_job_nodes");
    }
    let player = &mut old["simulation"]["progression"]["1"];
    player["base_level"] = serde_json::json!(5);
    player["base_xp"] = serde_json::json!(330);
    player["unspent_stat_points"] = serde_json::json!(60);
    player["job_level"] = serde_json::json!(20);
    player["job_xp"] = serde_json::json!(3265);
    player["unspent_skill_points"] = serde_json::json!(19);
    let migrated = Simulation::from_save_json(&content, "forest", &old.to_string()).unwrap();
    let record = migrated.progression_character(actors[0]).unwrap();
    let rules = content.progression().unwrap();
    let curve = rules.base_xp_thresholds();
    assert_eq!(record.base_level(), 5);
    assert_eq!(
        record.base_xp(),
        curve[4] + (50 * (curve[5] - curve[4]) / 120)
    );
    assert_eq!(record.job_level(), 20);
    assert_eq!(record.job_xp(), rules.job_xp_thresholds()[19]);
    let saved = migrated.save_json(&content, "forest").unwrap();
    let restored = Simulation::from_save_json(&content, "forest", &saved).unwrap();
    assert_eq!(restored.progression_character(actors[0]), Some(record));

    old["simulation"]["progression"]["1"]["job_xp"] = serde_json::json!(3264);
    assert!(Simulation::from_save_json(&content, "forest", &old.to_string()).is_err());
}

#[test]
fn legacy_v3_rebases_affordable_allocations_and_returns_the_full_budget_if_required() {
    let (content, simulation, actors) = ordinary_field();
    let fresh = simulation.progression_character(actors[0]).unwrap();
    let quote = fresh.stat_allocation_quote(
        content.progression().unwrap(),
        healer_duty_core::BaseStat::Intelligence,
    );
    assert_eq!(quote.next_cost, Some(2));
    assert_eq!(quote.affordable_costs.len(), 19);
    assert_eq!(quote.affordable_costs[9], 20);
    assert_eq!(quote.affordable_costs[10], 23);
    let mut legacy: serde_json::Value =
        serde_json::from_str(&legacy_mnd_snapshot(&content, &simulation, 2, 0, false)).unwrap();
    legacy["schema_version"] = serde_json::json!(3);
    legacy["content_version"] = serde_json::json!("demo-v2");
    for record in legacy["simulation"]["progression"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        for key in ["base_stats", "baseline_stats", "equipment_stat_bonuses"] {
            record[key].as_object_mut().unwrap().remove("mind");
        }
    }
    let player = &mut legacy["simulation"]["progression"]["1"];
    player["base_level"] = serde_json::json!(5);
    player["base_xp"] = serde_json::json!(280);
    player["base_stats"]["intelligence"] = serde_json::json!(21);
    player["unspent_stat_points"] = serde_json::json!(1);

    let migrated = Simulation::from_save_json(&content, "forest", &legacy.to_string()).unwrap();
    let record = migrated.progression_character(actors[0]).unwrap();
    assert_eq!(record.base_stats().intelligence(), 12);
    assert_eq!(record.unspent_stat_points(), 37); // 60 total - 23 spent.
    assert_eq!(
        migrated
            .world()
            .entity(actors[0])
            .unwrap()
            .mana()
            .maximum_mp(),
        188
    );
    assert_eq!(
        migrated
            .world()
            .entity(actors[0])
            .unwrap()
            .mana()
            .current_mp(),
        80
    );
    assert_eq!(migrated.campaign_id(), simulation.campaign_id());

    let player = &mut legacy["simulation"]["progression"]["1"];
    player["base_level"] = serde_json::json!(20);
    player["base_xp"] = serde_json::json!(4180);
    player["base_stats"]["intelligence"] = serde_json::json!(67);
    player["unspent_stat_points"] = serde_json::json!(0);

    let migrated = Simulation::from_save_json(&content, "forest", &legacy.to_string()).unwrap();
    let record = migrated.progression_character(actors[0]).unwrap();
    assert_eq!(record.base_level(), 20);
    assert_eq!(record.base_stats(), fresh.base_stats());
    assert_eq!(record.unspent_stat_points(), 135);
    let saved = migrated.save_json(&content, "forest").unwrap();
    assert_eq!(
        Simulation::from_save_json(&content, "forest", &saved)
            .unwrap()
            .progression_character(actors[0]),
        Some(record)
    );

    legacy["simulation"]["progression"]["1"]["unspent_stat_points"] = serde_json::json!(1);
    assert_eq!(
        Simulation::from_save_json(&content, "forest", &legacy.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidProgression
        ))
    );
}

#[test]
fn legacy_v1_load_migrates_to_stable_campaign_identity_on_explicit_save() {
    let (content, simulation, _) = ordinary_field();
    let legacy = legacy_mnd_snapshot(&content, &simulation, 1, 0, false);

    let first_load = Simulation::from_save_json(&content, "forest", &legacy).unwrap();
    let second_load = Simulation::from_save_json(&content, "forest", &legacy).unwrap();
    let alternate_legacy = format!("{legacy} ");
    let alternate_load = Simulation::from_save_json(&content, "forest", &alternate_legacy).unwrap();
    let first_saved: serde_json::Value =
        serde_json::from_str(&first_load.save_json(&content, "forest").unwrap()).unwrap();
    let second_saved: serde_json::Value =
        serde_json::from_str(&second_load.save_json(&content, "forest").unwrap()).unwrap();

    assert_eq!(first_saved["schema_version"], 7);
    assert_eq!(
        first_saved["simulation"]["campaign_id"],
        second_saved["simulation"]["campaign_id"]
    );
    assert_ne!(
        first_saved["simulation"]["campaign_id"],
        alternate_load.campaign_id().as_str(),
        "distinct exact legacy bytes must not share campaign-local routine data"
    );
    assert_eq!(
        first_saved["simulation"]["campaign_id"]
            .as_str()
            .unwrap()
            .len(),
        32
    );
    assert!(!legacy.contains("campaign_id"));
}

#[test]
fn legacy_v2_mnd_migration_refunds_only_allocated_points_and_clamps_resources_once() {
    let (content, simulation, actors) = ordinary_field();
    let legacy = legacy_mnd_snapshot(&content, &simulation, 2, 3, true);
    let migrated = Simulation::from_save_json(&content, "forest", &legacy).unwrap();
    let player = actors[0];
    let growth = migrated.progression_character(player).unwrap();
    let entity = migrated.world().entity(player).unwrap();

    assert_eq!(growth.unspent_stat_points(), 51);
    assert_eq!(growth.base_stats().intelligence(), 1);
    assert_eq!(growth.equipment_stat_bonuses().intelligence(), 2);
    assert_eq!(entity.maximum_hp(), 100);
    assert_eq!(entity.current_hp(), 80);
    assert_eq!(entity.mana().maximum_mp(), 116);
    assert_eq!(entity.mana().current_mp(), 116);
    assert_eq!(
        migrated
            .progression_character(actors[1])
            .unwrap()
            .unspent_stat_points(),
        48,
        "the tank's class baseline MND and equipment field do not grant allocation points"
    );

    let saved = migrated.save_json(&content, "forest").unwrap();
    let saved_value: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved_value["schema_version"], 7);
    assert_eq!(saved_value["content_version"], "demo-v4");
    assert!(
        saved_value["simulation"]["progression"]["1"]["base_stats"]
            .get("mind")
            .is_none()
    );
    let loaded_again = Simulation::from_save_json(&content, "forest", &saved).unwrap();
    assert_eq!(
        loaded_again
            .progression_character(player)
            .unwrap()
            .unspent_stat_points(),
        51,
        "schema v4 read must not refund the same legacy allocation again"
    );
    assert_eq!(
        loaded_again
            .world()
            .entity(player)
            .unwrap()
            .mana()
            .current_mp(),
        116
    );
}

#[test]
fn schema_v5_skill_points_and_legacy_ranks_migrate_without_repricing_nodes() {
    use healer_duty_core::CharacterJob;

    let (content, simulation, actors) = ordinary_field();
    let mut legacy = legacy_demo_v3_skill_save(&simulation.save_json(&content, "forest").unwrap());
    legacy["schema_version"] = serde_json::json!(5);
    let records = legacy["simulation"]["progression"].as_object_mut().unwrap();
    for record in records.values_mut() {
        record
            .as_object_mut()
            .unwrap()
            .remove("skill_point_history");
        record
            .as_object_mut()
            .unwrap()
            .remove("learned_skill_ranks");
        record
            .as_object_mut()
            .unwrap()
            .remove("selected_skill_ranks");
    }
    let player = &mut legacy["simulation"]["progression"]["1"];
    player["job"] = serde_json::json!("priest");
    player["previous_job_level"] = serde_json::json!(40);
    player["previous_job_nodes"] = serde_json::json!(["starter_basic_heal"]);
    player["job_level"] = serde_json::json!(2);
    player["job_xp"] = serde_json::json!(144);
    player["unspent_skill_points"] = serde_json::json!(1);

    let migrated = Simulation::from_save_json(&content, "forest", &legacy.to_string()).unwrap();
    let record = migrated.progression_character(actors[0]).unwrap();
    let history = record.skill_point_history();
    assert_eq!(history[&CharacterJob::Acolyte].earned(), 39);
    assert_eq!(history[&CharacterJob::Acolyte].spent(), 39);
    assert_eq!(history[&CharacterJob::Priest].earned(), 1);
    assert_eq!(history[&CharacterJob::Priest].spent(), 0);
    assert_eq!(record.unspent_skill_points(), 1);
    assert_eq!(record.learned_skill_rank("al_heal"), 1);
    assert_eq!(record.selected_skill_rank("al_heal"), 1);
    assert!(record.learned_nodes().contains("acolyte_al_heal_rank_1"));

    let saved: serde_json::Value =
        serde_json::from_str(&migrated.save_json(&content, "forest").unwrap()).unwrap();
    assert_eq!(saved["schema_version"], 7);
    let restored = Simulation::from_save_json(&content, "forest", &saved.to_string()).unwrap();
    assert_eq!(restored.progression_character(actors[0]), Some(record));
}

#[test]
fn schema_v4_legacy_heal_names_migrate_after_existing_progression_migration() {
    let (content, simulation, actors) = ordinary_field();
    let mut legacy = legacy_demo_v3_skill_save(&simulation.save_json(&content, "forest").unwrap());
    add_paid_legacy_greater_heal(&mut legacy);
    legacy["schema_version"] = serde_json::json!(4);
    for record in legacy["simulation"]["progression"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        let object = record.as_object_mut().unwrap();
        object.remove("job");
        object.remove("previous_job_level");
        object.remove("previous_job_nodes");
        object.remove("skill_point_history");
        object.remove("learned_skill_ranks");
        object.remove("selected_skill_ranks");
    }

    let restored = Simulation::from_save_json(&content, "forest", &legacy.to_string()).unwrap();
    let player = restored.progression_character(actors[0]).unwrap();
    assert_eq!(player.learned_skill_rank("al_heal"), 2);
    assert_eq!(player.selected_skill_rank("al_heal"), 2);
    assert!(player.learned_nodes().contains("acolyte_al_heal_rank_2"));
    assert_eq!(
        player.skill_point_history()[&healer_duty_core::CharacterJob::Acolyte].spent(),
        1
    );
}

#[test]
fn schema_v6_demo_v3_heal_migration_preserves_rank_selection_and_paid_points() {
    let (content, simulation, actors) = ordinary_field();
    let source = simulation.save_json(&content, "forest").unwrap();

    let old_basic = legacy_demo_v3_skill_save(&source);
    let restored = Simulation::from_save_json(&content, "forest", &old_basic.to_string()).unwrap();
    let basic = restored.progression_character(actors[0]).unwrap();
    assert_eq!(basic.learned_skill_rank("al_heal"), 1);
    assert_eq!(basic.selected_skill_rank("al_heal"), 1);
    assert!(basic.learned_nodes().contains("acolyte_al_heal_rank_1"));
    assert_eq!(basic.unspent_skill_points(), 0);
    assert_eq!(
        basic.skill_point_history()[&healer_duty_core::CharacterJob::Acolyte].spent(),
        0
    );

    let mut old_greater = legacy_demo_v3_skill_save(&source);
    add_paid_legacy_greater_heal(&mut old_greater);
    let restored =
        Simulation::from_save_json(&content, "forest", &old_greater.to_string()).unwrap();
    let greater = restored.progression_character(actors[0]).unwrap();
    assert_eq!(greater.learned_skill_rank("al_heal"), 2);
    assert_eq!(greater.selected_skill_rank("al_heal"), 2);
    assert!(greater.learned_nodes().contains("acolyte_al_heal_rank_2"));
    assert_eq!(greater.unspent_skill_points(), 0);
    assert_eq!(
        greater.skill_point_history()[&healer_duty_core::CharacterJob::Acolyte].spent(),
        1,
        "the old paid greater_heal node remains paid after becoming AL_HEAL rank 2"
    );

    let mut malformed_rank = legacy_demo_v3_skill_save(&source);
    add_paid_legacy_greater_heal(&mut malformed_rank);
    malformed_rank["simulation"]["progression"]["1"]["learned_skill_ranks"]
        .as_object_mut()
        .unwrap()
        .remove("greater_heal");
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &malformed_rank.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidProgression
        ))
    ));

    let mut malformed_selection = legacy_demo_v3_skill_save(&source);
    add_paid_legacy_greater_heal(&mut malformed_selection);
    malformed_selection["simulation"]["progression"]["1"]["selected_skill_ranks"]
        .as_object_mut()
        .unwrap()
        .remove("greater_heal");
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &malformed_selection.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidProgression
        ))
    ));

    let mut malformed_pair = legacy_demo_v3_skill_save(&source);
    malformed_pair["simulation"]["progression"]["1"]["learned_skills"]
        .as_array_mut()
        .unwrap()
        .retain(|skill| skill != "basic_heal");
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &malformed_pair.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidProgression
        ))
    ));
}

#[test]
fn schema_v6_demo_v3_keeps_quick_heal_and_custom_damage_blessing_distinct() {
    let (content, simulation, actors) = ordinary_field();
    let mut old = legacy_demo_v3_skill_save(&simulation.save_json(&content, "forest").unwrap());
    let player = &mut old["simulation"]["progression"]["1"];
    player["learned_nodes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("custom_damage_blessing"));
    player["learned_skills"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("custom_damage_blessing"));
    player["learned_skill_ranks"]["custom_damage_blessing"] = serde_json::json!(1);
    player["selected_skill_ranks"]["custom_damage_blessing"] = serde_json::json!(1);
    player["job_level"] = serde_json::json!(2);
    player["job_xp"] = serde_json::json!(30);
    player["unspent_skill_points"] = serde_json::json!(0);
    player["skill_point_history"]["acolyte"] = serde_json::json!({"earned":1,"spent":1});

    let restored = Simulation::from_save_json(&content, "forest", &old.to_string()).unwrap();
    let progression = restored.progression_character(actors[0]).unwrap();
    assert_eq!(progression.learned_skill_rank("quick_heal"), 1);
    assert_eq!(progression.learned_skill_rank("custom_damage_blessing"), 1);
    assert_eq!(progression.learned_skill_rank("al_blessing"), 0);
}

#[test]
fn schema_v6_demo_v3_priest_migration_maps_inherited_nodes_and_rejects_free_rank_two() {
    let (content, simulation, actors) = ordinary_field();
    let source = simulation.save_json(&content, "forest").unwrap();
    let mut old_priest = legacy_demo_v3_skill_save(&source);
    add_paid_legacy_greater_heal(&mut old_priest);
    let player = &mut old_priest["simulation"]["progression"]["1"];
    player["job"] = serde_json::json!("priest");
    player["previous_job_level"] = serde_json::json!(40);
    player["previous_job_nodes"] = serde_json::json!(["starter_basic_heal", "greater_heal"]);
    player["job_level"] = serde_json::json!(1);
    player["job_xp"] = serde_json::json!(0);
    player["unspent_skill_points"] = serde_json::json!(0);
    player["skill_point_history"] = serde_json::json!({
        "acolyte":{"earned":39,"spent":39},
        "priest":{"earned":0,"spent":0}
    });

    let restored = Simulation::from_save_json(&content, "forest", &old_priest.to_string()).unwrap();
    let record = restored.progression_character(actors[0]).unwrap();
    assert_eq!(record.learned_skill_rank("al_heal"), 2);
    assert_eq!(record.selected_skill_rank("al_heal"), 2);
    assert_eq!(
        record.skill_point_history()[&healer_duty_core::CharacterJob::Acolyte].spent(),
        39
    );
    let restored_json: serde_json::Value =
        serde_json::from_str(&restored.save_json(&content, "forest").unwrap()).unwrap();
    let previous_nodes = restored_json["simulation"]["progression"]["1"]["previous_job_nodes"]
        .as_array()
        .unwrap();
    assert!(previous_nodes.contains(&serde_json::json!("acolyte_al_heal_rank_1")));
    assert!(previous_nodes.contains(&serde_json::json!("acolyte_al_heal_rank_2")));

    let mut free_rank_two = legacy_demo_v3_skill_save(&source);
    add_paid_legacy_greater_heal(&mut free_rank_two);
    free_rank_two["simulation"]["progression"]["1"]["skill_point_history"]["acolyte"]["spent"] =
        serde_json::json!(0);
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &free_rank_two.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidProgression
        ))
    ));

    let mut v6_v2 = legacy_demo_v3_skill_save(&source);
    v6_v2["content_version"] = serde_json::json!("demo-v2");
    assert_eq!(
        Simulation::from_save_json(&content, "forest", &v6_v2.to_string()),
        Err(healer_duty_core::SaveError::ContentVersionMismatch)
    );
    let mut unknown_content = legacy_demo_v3_skill_save(&source);
    unknown_content["content_version"] = serde_json::json!("demo-v99");
    assert_eq!(
        Simulation::from_save_json(&content, "forest", &unknown_content.to_string()),
        Err(healer_duty_core::SaveError::ContentVersionMismatch)
    );
}

#[test]
fn legacy_mnd_migration_rejects_missing_baseline_without_guessing() {
    let (content, simulation, _) = ordinary_field();
    let mut legacy: serde_json::Value =
        serde_json::from_str(&legacy_mnd_snapshot(&content, &simulation, 1, 2, false)).unwrap();
    legacy["simulation"]["progression"]["1"]["baseline_stats"]
        .as_object_mut()
        .unwrap()
        .remove("mind");

    assert_eq!(
        Simulation::from_save_json(&content, "forest", &legacy.to_string()),
        Err(healer_duty_core::SaveError::LegacyProgressionBaselineUnavailable)
    );
}

#[test]
fn current_schema_rejects_legacy_mnd_fields() {
    let (content, simulation, _) = ordinary_field();
    let mut current: serde_json::Value =
        serde_json::from_str(&simulation.save_json(&content, "forest").unwrap()).unwrap();
    current["simulation"]["progression"]["1"]["base_stats"]["mind"] = serde_json::json!(14);

    assert_eq!(
        Simulation::from_save_json(&content, "forest", &current.to_string()),
        Err(healer_duty_core::SaveError::InvalidJson)
    );
}

#[test]
fn campaign_id_is_independent_of_entity_ids_and_v2_requires_a_valid_value() {
    let (content, first, actors) = ordinary_field();
    let mut second = Simulation::new();
    second.set_campaign_id(CampaignId::parse("0123456789abcdef0123456789abcdef").unwrap());
    assert_eq!(
        first.character_id(actors[1]),
        Some(CharacterId::from_raw(2))
    );
    assert_ne!(first.campaign_id(), second.campaign_id());

    let mut malformed: serde_json::Value =
        serde_json::from_str(&first.save_json(&content, "forest").unwrap()).unwrap();
    malformed["simulation"]["campaign_id"] = serde_json::json!("../../outside");
    assert_eq!(
        Simulation::from_save_json(&content, "forest", &malformed.to_string()),
        Err(healer_duty_core::SaveError::InvalidJson)
    );
    malformed["simulation"]
        .as_object_mut()
        .unwrap()
        .remove("campaign_id");
    assert_eq!(
        Simulation::from_save_json(&content, "forest", &malformed.to_string()),
        Err(healer_duty_core::SaveError::InvalidJson)
    );
}

#[test]
fn character_ids_are_not_reused_after_actor_retirement() {
    let (content, mut simulation, actors) = ordinary_field();
    assert!(simulation.despawn_entity(actors[0]));

    let replacement = simulation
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
            replacement,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "再加入プレイヤー"),
            None,
        )
        .unwrap();
    let replacement_character_id = simulation.allocate_character_id(replacement).unwrap();
    assert_eq!(replacement_character_id.as_u64(), 5);
    assert_ne!(replacement_character_id, CharacterId::from_raw(1));

    let snapshot = simulation.save_json(&content, "forest").unwrap();
    let restored = Simulation::from_save_json(&content, "forest", &snapshot).unwrap();
    assert_eq!(
        restored.character_id(replacement),
        Some(replacement_character_id)
    );
    assert_eq!(restored.persistent_characters().len(), 4);
}

#[test]
fn noncombat_snapshot_keeps_active_status_and_cooldown() {
    let (content, mut simulation, actors) = ordinary_field();
    let player = actors[0];
    let tank = actors[1];
    let nearby = actors
        .iter()
        .enumerate()
        .map(|(index, actor)| {
            (
                *actor,
                WorldPosition::try_new(index as f32, 0.0, 0.0).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    simulation.commit_space_positions(&nearby).unwrap();
    let mut los = LineOfSightResults::new();
    for victim in 0..2 {
        let slime = spawn_slime(&content, &mut simulation, 1);
        for actor in actors.iter().copied() {
            los.set(actor, slime, LineOfSight::Clear);
        }
        simulation
            .start_combat_session_with_content(&content, &actors, &[slime])
            .unwrap();
        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(tank, slime, "tank_strike")],
                &los,
            )
            .unwrap();
        for _ in 0..60 {
            if simulation.combat_report().is_some() {
                break;
            }
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
        assert_eq!(
            simulation
                .combat_report()
                .expect("the slime should be defeated within three ordinary-attack cadences")
                .outcome(),
            CombatOutcome::Victory,
            "slime victory {victim} should earn normal progression"
        );
        for _ in 0..25 {
            simulation.advance_combat_tick(&content, &[], &los).unwrap();
        }
    }
    simulation
        .learn_skill_node(&content, player, "barrier")
        .unwrap();

    let slime = spawn_slime(&content, &mut simulation, 1);
    los.set(player, tank, LineOfSight::Clear);
    for actor in actors.iter().copied() {
        los.set(actor, slime, LineOfSight::Clear);
    }
    simulation
        .start_combat_session_with_content(&content, &actors, &[slime])
        .unwrap();
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, tank, "barrier")],
            &los,
        )
        .unwrap();
    for _ in 0..110 {
        if simulation.combat_report().is_some() {
            break;
        }
        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(tank, slime, "tank_strike")],
                &los,
            )
            .unwrap();
    }
    assert_eq!(
        simulation.combat_report().unwrap().outcome(),
        CombatOutcome::Victory
    );
    assert!(
        simulation
            .combat_status(player)
            .unwrap()
            .cooldown_remaining_ticks("barrier")
            > 0
    );

    let snapshot = simulation.save_json(&content, "forest").unwrap();
    let snapshot_value = serde_json::from_str::<serde_json::Value>(&snapshot).unwrap();
    let status_entries = snapshot_value["simulation"]["statuses"]["entries"]
        .as_array()
        .unwrap()
        .len();
    assert!(
        status_entries > 0,
        "the barrier status must be in the snapshot"
    );
    let original_status = snapshot_value["simulation"]["statuses"]["entries"][0].clone();
    let mut duplicate_status = snapshot_value.clone();
    duplicate_status["simulation"]["statuses"]["entries"]
        .as_array_mut()
        .unwrap()
        .push(original_status.clone());
    assert_eq!(
        Simulation::from_save_json(&content, "forest", &duplicate_status.to_string()),
        Err(healer_duty_core::SaveError::InvalidJson)
    );

    let mut unknown_status: serde_json::Value = snapshot_value.clone();
    unknown_status["simulation"]["statuses"]["entries"][0]["key"]["status_id"] =
        serde_json::json!("unknown_status");
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &unknown_status.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidStatus
        ))
    ));
    let saved_world = simulation.world().clone();
    let saved_report = simulation.combat_report().cloned().unwrap();
    let saved_player_status = simulation.combat_status(player).unwrap();
    let restored = Simulation::from_save_json(&content, "forest", &snapshot).unwrap();
    let restored_value =
        serde_json::from_str::<serde_json::Value>(&restored.save_json(&content, "forest").unwrap())
            .unwrap();
    assert_eq!(restored.tick(), simulation.tick());
    assert_eq!(restored.world(), &saved_world);
    assert_eq!(restored.combat_report(), Some(&saved_report));
    assert_eq!(
        restored_value["simulation"]["statuses"],
        snapshot_value["simulation"]["statuses"]
    );
    assert_eq!(
        restored
            .combat_status(player)
            .unwrap()
            .cooldown_remaining_ticks("barrier"),
        saved_player_status.cooldown_remaining_ticks("barrier")
    );
}

#[test]
fn snapshot_rejects_unknown_schema_content_and_map_without_replacing_current_state() {
    let (content, source, _) = ordinary_field();
    let (_, mut current, _) = ordinary_field();
    let mut other_data: serde_json::Value = serde_json::from_str(DEMO).unwrap();
    other_data["content_version"] = serde_json::json!("different-demo-content-v1");
    let other_content =
        ContentPack::load_json("other-content.json", &other_data.to_string()).unwrap();
    let before = current.clone();
    let valid = source.save_json(&content, "forest").unwrap();

    let mut future: serde_json::Value = serde_json::from_str(&valid).unwrap();
    future["schema_version"] = serde_json::json!(8);
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &future.to_string()),
        Err(healer_duty_core::SaveError::UnsupportedSchemaVersion(8))
    ));
    assert_eq!(
        Simulation::from_save_json(&content, "other_map", &valid),
        Err(healer_duty_core::SaveError::MapMismatch)
    );
    assert_eq!(
        Simulation::from_save_json(&other_content, "forest", &valid),
        Err(healer_duty_core::SaveError::ContentVersionMismatch)
    );

    assert!(
        current
            .load_save_json(&content, "forest", "{broken")
            .is_err()
    );
    assert_eq!(current, before);
}

#[test]
fn practice_and_active_combat_snapshots_are_refused() {
    let (content, ordinary, actors) = ordinary_field();
    let valid_snapshot = ordinary.save_json(&content, "forest").unwrap();
    let mut practice = Simulation::new_practice();
    assert!(practice.save_json(&content, "forest").is_err());
    let practice_before = practice.clone();
    assert_eq!(
        practice.load_save_json(&content, "forest", &valid_snapshot),
        Err(healer_duty_core::SaveError::PracticeAccess)
    );
    assert_eq!(practice, practice_before);

    let mut simulation = ordinary;
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(50, 50),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            enemy,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "スライム"),
            Some(NpcAssignment::new(enemy, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation.start_combat_session(&actors, &[enemy]).unwrap();
    assert!(simulation.save_json(&content, "forest").is_err());
    let active_before = simulation.clone();
    assert_eq!(
        simulation.load_save_json(&content, "forest", &valid_snapshot),
        Err(healer_duty_core::SaveError::ActiveCombat)
    );
    assert_eq!(simulation, active_before);
}

#[test]
fn duplicate_json_keys_and_unknown_progression_content_are_rejected() {
    let (content, simulation, _) = ordinary_field();
    let valid = simulation.save_json(&content, "forest").unwrap();
    let duplicate_key = valid.replacen(
        "\"schema_version\":7",
        "\"schema_version\":7,\"schema_version\":7",
        1,
    );
    assert_eq!(
        Simulation::from_save_json(&content, "forest", &duplicate_key),
        Err(healer_duty_core::SaveError::DuplicateJsonKey)
    );

    let mut invalid_progression: serde_json::Value = serde_json::from_str(&valid).unwrap();
    invalid_progression["simulation"]["progression"]["1"]["class_id"] =
        serde_json::json!("unknown_character");
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &invalid_progression.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidProgression
        ))
    ));

    let progression_corruptions: [fn(&mut serde_json::Value); 4] = [
        |value: &mut serde_json::Value| {
            value["simulation"]["progression"]["1"]["unspent_stat_points"] = serde_json::json!(1);
        },
        |value: &mut serde_json::Value| {
            value["simulation"]["progression"]["1"]["learned_nodes"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!("unknown_node"));
        },
        |value: &mut serde_json::Value| {
            value["simulation"]["progression"]["1"]["inventory"]["unknown_item"] =
                serde_json::json!(1);
        },
        |value: &mut serde_json::Value| {
            value["simulation"]["progression"]["1"]["equipment_items"]["1"] =
                serde_json::json!({"instance_id":1,"item_id":"unknown_equipment"});
        },
    ];
    for mutate in progression_corruptions {
        let mut invalid: serde_json::Value = serde_json::from_str(&valid).unwrap();
        mutate(&mut invalid);
        assert!(matches!(
            Simulation::from_save_json(&content, "forest", &invalid.to_string()),
            Err(healer_duty_core::SaveError::InvalidSnapshot(
                healer_duty_core::SaveValidationError::InvalidProgression
            ))
        ));
    }
}

#[test]
fn duplicate_character_ids_actor_references_and_sequences_are_rejected() {
    let (content, simulation, _) = ordinary_field();
    let valid = simulation.save_json(&content, "forest").unwrap();

    let mut duplicate_character_id: serde_json::Value = serde_json::from_str(&valid).unwrap();
    duplicate_character_id["simulation"]["character_ids"]["2"] = serde_json::json!(1);
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &duplicate_character_id.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidCharacterIds
        ))
    ));

    let mut invalid_sequence: serde_json::Value = serde_json::from_str(&valid).unwrap();
    invalid_sequence["simulation"]["next_character_id"] = serde_json::json!(4);
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &invalid_sequence.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidSequence
        ))
    ));

    let mut unknown_actor_reference: serde_json::Value = serde_json::from_str(&valid).unwrap();
    unknown_actor_reference["simulation"]["field_actors"]["999"] =
        unknown_actor_reference["simulation"]["field_actors"]["1"].clone();
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &unknown_actor_reference.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidActor
        ))
    ));
}

#[test]
fn mvp_save_rejects_missing_or_duplicate_starter_party_roles() {
    let (content, simulation, _) = ordinary_field();
    let valid = simulation.save_json(&content, "forest").unwrap();

    let mut missing_member: serde_json::Value = serde_json::from_str(&valid).unwrap();
    missing_member["simulation"]["party_roster"] = serde_json::json!([]);
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &missing_member.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidParty
        ))
    ));

    let mut duplicate_role: serde_json::Value = serde_json::from_str(&valid).unwrap();
    let tank_assignment = duplicate_role["simulation"]["field_actors"]["2"]["assignment"].clone();
    let tank_record = duplicate_role["simulation"]["progression"]["2"].clone();
    let tank_npc = duplicate_role["simulation"]["npc_actors"]["2"].clone();
    duplicate_role["simulation"]["field_actors"]["3"]["assignment"] = tank_assignment.clone();
    duplicate_role["simulation"]["field_actors"]["3"]["assignment"]["actor"] = serde_json::json!(3);
    duplicate_role["simulation"]["progression"]["3"] = tank_record;
    duplicate_role["simulation"]["npc_actors"]["3"] = tank_npc;
    duplicate_role["simulation"]["npc_actors"]["3"]["assignment"]["actor"] = serde_json::json!(3);
    duplicate_role["simulation"]["npc_actors"]["3"]["runtime"]["assignment"]["actor"] =
        serde_json::json!(3);
    assert!(matches!(
        Simulation::from_save_json(&content, "forest", &duplicate_role.to_string()),
        Err(healer_duty_core::SaveError::InvalidSnapshot(
            healer_duty_core::SaveValidationError::InvalidParty
        ))
    ));
}

#[test]
fn unresolved_cast_is_refused_and_practice_access_cannot_be_injected() {
    let (content, simulation, _) = ordinary_field();
    let valid = simulation.save_json(&content, "forest").unwrap();
    let mut unresolved_cast: serde_json::Value = serde_json::from_str(&valid).unwrap();
    unresolved_cast["simulation"]["combatants"]["1"]["cast"] =
        serde_json::json!({"skill_id":"magic_bolt"});
    assert_eq!(
        Simulation::from_save_json(&content, "forest", &unresolved_cast.to_string()),
        Err(healer_duty_core::SaveError::UnresolvedCast)
    );

    let mut forged_practice: serde_json::Value = serde_json::from_str(&valid).unwrap();
    forged_practice["simulation"]["practice_access"] = serde_json::json!(true);
    let restored =
        Simulation::from_save_json(&content, "forest", &forged_practice.to_string()).unwrap();
    assert!(!restored.practice_access());
}
