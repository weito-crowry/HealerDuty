use healer_duty_core::{
    AreaTargetShape, ContentPack, DiagnosticCommand, Element, EntityId, SkillDamageFormula,
    TargetRule,
};

const DEMO_CONTENT: &str = include_str!("../content/demo.json");

const AREA_CONTENT: &str = r#"
{
  "effects": [{"id":"area_damage", "kind":"damage", "amount":24}],
  "skills": [{"id":"enemy_sweep", "effect_id":"area_damage", "target":"hostile", "range_m":12, "requires_line_of_sight":true, "mana_cost":4, "cast_ticks":20, "cooldown_ticks":60, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":true,
    "area":{"kind":"cone", "range_m":5, "half_angle_degrees":35, "telegraph_ticks":20}}
  ]
}
"#;

const AREA_ROLE_CONTENT: &str = r#"
{
  "effects": [{"id":"damage", "kind":"damage", "amount":10}],
  "skills": [{"id":"tank_strike", "effect_id":"damage", "target":"hostile", "range_m":2, "requires_line_of_sight":true, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":20, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":false}],
  "npc_roles": [{"role":"tank", "attack_skill":"tank_strike", "preferred_range_m":2}]
}
"#;

const VALID_CONTENT: &str = r#"
{
  "effects": [
    {"id": "heal_small", "kind": "heal", "amount": 25},
    {"id": "damage_small", "kind": "damage", "amount": 15}
  ],
  "skills": [
    {"id": "basic_heal", "effect_id": "heal_small", "target": "friendly", "range_m": 12, "requires_line_of_sight": true, "mana_cost": 8, "cast_ticks": 20, "cooldown_ticks": 20, "gcd_ticks": 20, "recovery_ticks": 5, "interrupt_on_movement": true}
  ],
  "diagnostic_effects": [
    {"id": "practice_damage", "effect_id": "damage_small"}
  ]
}
"#;

const PERSONALITY_CONTENT: &str = r#"
{
  "effects": [{"id":"damage", "kind":"damage", "amount":1}],
  "skills": [{"id":"attack", "effect_id":"damage", "target":"hostile", "range_m":2, "requires_line_of_sight":true, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":20, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":false}],
  "npc_personality_profiles": [{"id":"default", "mastery":50, "reaction_speed":100, "aggression":50, "caution":50, "coordination":50, "resource_management":50, "threat_management":50}],
  "npc_roles": [{"role":"tank", "attack_skill":"attack", "preferred_range_m":1}]
}
"#;

const MONSTER_AI_CONTENT: &str = r#"
{
  "effects": [
    {"id":"damage", "kind":"damage", "amount":8},
    {"id":"poison_apply", "kind":"apply_status", "status_id":"poison"}
  ],
  "statuses": [
    {"id":"poison", "classification":"harmful", "duration_ticks":100, "period_ticks":20, "dispellable":true, "stacking":"stack", "maximum_stacks":3, "modifiers":[{"kind":"dot", "amount":4}]}
  ],
  "skills": [
    {"id":"spider_bite", "effect_id":"damage", "target":"hostile", "range_m":2, "requires_line_of_sight":true, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":24, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":false},
    {"id":"spider_venom", "effect_id":"poison_apply", "target":"hostile", "range_m":3, "requires_line_of_sight":true, "mana_cost":2, "cast_ticks":10, "cooldown_ticks":100, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":true}
  ],
  "npc_personality_profiles": [{"id":"default", "mastery":50, "reaction_speed":100, "aggression":50, "caution":50, "coordination":50, "resource_management":50, "threat_management":50}],
  "npc_roles": [{"role":"enemy", "attack_skill":"spider_bite", "preferred_range_m":1}],
  "monsters": [{"id":"spider", "display_name":"毒蜘蛛", "max_hp":80, "max_mp":20, "role":"enemy", "personality_profile_id":"default", "appearance_key":"spider", "movement_speed_milli_mps":3200,
    "combat_loadout":{"attack_skill_id":"spider_bite", "secondary_skill":{"skill_id":"spider_venom", "priority":80, "condition":{"kind":"target_missing_status", "status_id":"poison"}}, "minimum_range_m":0, "preferred_range_m":1, "maximum_range_m":2},
    "behavior":{"aggro_policy":"proactive", "sight_range_m":8, "social_link_range_m":0, "leash_range_m":16, "patrol_radius_m":2, "patrol_interval_ticks":40}}
  ]
}
"#;

#[test]
fn typed_npc_personality_profile_content_is_accepted() {
    let content = ContentPack::load_json("personality.json", PERSONALITY_CONTENT).unwrap();
    let profile = content.npc_personality_profile("default").unwrap();
    assert_eq!(profile.mastery(), 50);
    assert_eq!(profile.reaction_speed(), 100);
    assert_eq!(profile.aggression(), 50);
    assert_eq!(profile.caution(), 50);
    assert_eq!(profile.coordination(), 50);
    assert_eq!(profile.resource_management(), 50);
    assert_eq!(profile.threat_management(), 50);
}

#[test]
fn monster_combat_and_field_behavior_are_typed_and_keep_legacy_fallback_optional() {
    let content = ContentPack::load_json("monster-ai.json", MONSTER_AI_CONTENT).unwrap();
    let spider = content.monster("spider").unwrap();
    let loadout = spider.combat_loadout().unwrap();
    let secondary = loadout.secondary_skill().unwrap();
    let behavior = spider.behavior().unwrap();

    assert_eq!(loadout.attack_skill_id(), "spider_bite");
    assert_eq!(loadout.minimum_range_m(), 0);
    assert_eq!(loadout.preferred_range_m(), 1);
    assert_eq!(loadout.maximum_range_m(), 2);
    assert_eq!(secondary.skill_id(), "spider_venom");
    assert_eq!(secondary.priority(), 80);
    assert_eq!(
        secondary.condition(),
        &healer_duty_core::MonsterSecondaryCondition::TargetMissingStatus {
            status_id: "poison".to_owned()
        }
    );
    assert_eq!(
        behavior.aggro_policy(),
        healer_duty_core::MonsterAggroPolicy::Proactive
    );
    assert_eq!(behavior.sight_range_m(), 8);
    assert_eq!(behavior.social_link_range_m(), 0);
    assert_eq!(behavior.leash_range_m(), 16);
    assert_eq!(behavior.patrol_radius_m(), 2);
    assert_eq!(behavior.patrol_interval_ticks(), 40);

    let mut legacy_value: serde_json::Value = serde_json::from_str(MONSTER_AI_CONTENT).unwrap();
    let legacy_monster = legacy_value["monsters"][0].as_object_mut().unwrap();
    legacy_monster.remove("combat_loadout");
    legacy_monster.remove("behavior");
    let legacy = ContentPack::load_json("legacy-monster.json", &legacy_value.to_string()).unwrap();
    let legacy_spider = legacy.monster("spider").unwrap();
    assert!(legacy_spider.combat_loadout().is_none());
    assert!(legacy_spider.behavior().is_none());
}

#[test]
fn monster_loadout_and_behavior_reject_invalid_skill_condition_and_range_combinations() {
    let out_of_skill_range =
        MONSTER_AI_CONTENT.replace("\"maximum_range_m\":2", "\"maximum_range_m\":4");
    let error = ContentPack::load_json("invalid-monster-range.json", &out_of_skill_range)
        .unwrap_err()
        .to_string();
    assert!(error.contains("combat_loadout"), "{error}");
    assert!(error.contains("attack skill range"), "{error}");

    let unknown_status = MONSTER_AI_CONTENT.replace(
        "\"status_id\":\"poison\"",
        "\"status_id\":\"unknown_status\"",
    );
    let error = ContentPack::load_json("invalid-monster-condition.json", &unknown_status)
        .unwrap_err()
        .to_string();
    assert!(error.contains("unknown_status"), "{error}");

    let sight_beyond_leash =
        MONSTER_AI_CONTENT.replace("\"sight_range_m\":8", "\"sight_range_m\":17");
    let error = ContentPack::load_json("invalid-monster-sight.json", &sight_beyond_leash)
        .unwrap_err()
        .to_string();
    assert!(error.contains("leash_range_m"), "{error}");
    assert!(error.contains("fit inside the leash"), "{error}");
}

#[test]
fn monster_loadout_rejects_duplicate_skills_unusable_mp_costs_and_excessive_speed() {
    let duplicate_skill = MONSTER_AI_CONTENT.replace(
        "\"skill_id\":\"spider_venom\"",
        "\"skill_id\":\"spider_bite\"",
    );
    let error = ContentPack::load_json("duplicate-monster-skill.json", &duplicate_skill)
        .unwrap_err()
        .to_string();
    assert!(error.contains("secondary skill must differ"), "{error}");

    let unusable_primary = MONSTER_AI_CONTENT
        .replace("\"max_mp\":20", "\"max_mp\":3")
        .replace(
            "\"mana_cost\":0, \"cast_ticks\":0, \"cooldown_ticks\":24",
            "\"mana_cost\":5, \"cast_ticks\":0, \"cooldown_ticks\":24",
        );
    let error = ContentPack::load_json("unusable-monster-mp.json", &unusable_primary)
        .unwrap_err()
        .to_string();
    assert!(error.contains("no usable mana fallback"), "{error}");

    let excessive_speed = MONSTER_AI_CONTENT.replace(
        "\"movement_speed_milli_mps\":3200",
        "\"movement_speed_milli_mps\":20001",
    );
    let error = ContentPack::load_json("excessive-monster-speed.json", &excessive_speed)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("movement speed must not exceed 20m/s"),
        "{error}"
    );
}

#[test]
fn typed_boss_encounter_schema_is_accepted() {
    let content = ContentPack::embedded_demo().unwrap();
    let boss = content.boss_encounter("forest_guardian").unwrap();
    assert_eq!(boss.monster_id(), "forest_guardian");
    assert_eq!(boss.spawn_point().z(), -24.0);
    assert_eq!(boss.phases().len(), 3);
    assert_eq!(boss.phases()[1].enter_at_hp_percent(), Some(50));
    assert_eq!(boss.phases()[2].enter_at_hp_percent(), Some(20));
    assert_eq!(boss.phases()[1].summon_count(), 2);
    assert_eq!(boss.summon().unwrap().maximum_count(), 2);

    let source = include_str!("../content/demo.json");
    let mut threshold_order: serde_json::Value = serde_json::from_str(source).unwrap();
    threshold_order["boss_encounters"][0]["phases"][2]["enter_at_hp_percent"] =
        serde_json::json!(60);
    let error =
        ContentPack::load_json("boss-phase-order.json", &threshold_order.to_string()).unwrap_err();
    assert!(error.to_string().contains("strictly descending"), "{error}");

    let mut duplicate_skill: serde_json::Value = serde_json::from_str(source).unwrap();
    duplicate_skill["boss_encounters"][0]["phases"][0]["combat_loadout"]["secondary_skill"]["skill_id"] =
        serde_json::json!("guardian_strike");
    let error = ContentPack::load_json("boss-duplicate-skill.json", &duplicate_skill.to_string())
        .unwrap_err();
    assert!(
        error.to_string().contains("secondary skill must differ"),
        "{error}"
    );

    let mut over_budget: serde_json::Value = serde_json::from_str(source).unwrap();
    over_budget["monsters"][4]["max_mp"] = serde_json::json!(3);
    let error =
        ContentPack::load_json("boss-over-budget.json", &over_budget.to_string()).unwrap_err();
    assert!(
        error.to_string().contains("above monster max_mp"),
        "{error}"
    );

    let mut over_summoned: serde_json::Value = serde_json::from_str(source).unwrap();
    over_summoned["boss_encounters"][0]["summon"]["maximum_count"] = serde_json::json!(4);
    let error =
        ContentPack::load_json("boss-summon-cap.json", &over_summoned.to_string()).unwrap_err();
    assert!(
        error.to_string().contains("summon cap must be at most 3"),
        "{error}"
    );
}

#[test]
fn legacy_content_resolves_an_explicit_compatibility_default_profile() {
    let content = ContentPack::load_json("legacy.json", AREA_ROLE_CONTENT).unwrap();
    let profile = content.npc_personality_profile("default").unwrap();
    assert_eq!(profile.id(), "default");
    assert_eq!(profile.mastery(), 50);
    assert_eq!(profile.reaction_speed(), 100);
    assert_eq!(profile.threat_management(), 50);
}

#[test]
fn duplicate_npc_personality_profile_ids_are_rejected() {
    let duplicate = r#"{"id":"default", "mastery":50, "reaction_speed":100, "aggression":50, "caution":50, "coordination":50, "resource_management":50, "threat_management":50}"#;
    let input = PERSONALITY_CONTENT.replace(
        "\"npc_personality_profiles\": [{",
        &format!("\"npc_personality_profiles\": [{duplicate}, {{"),
    );
    let error = ContentPack::load_json("duplicate-profile.json", &input).unwrap_err();
    assert!(error.to_string().contains("npc_personality_profiles[1].id"));
    assert!(error.to_string().contains("duplicate"));
}

#[test]
fn npc_personality_axes_are_bounded_to_zero_through_one_hundred() {
    for axis in [
        "mastery",
        "reaction_speed",
        "aggression",
        "caution",
        "coordination",
        "resource_management",
        "threat_management",
    ] {
        let old = if axis == "reaction_speed" { 100 } else { 50 };
        let input =
            PERSONALITY_CONTENT.replace(&format!("\"{axis}\":{old}"), &format!("\"{axis}\":101"));
        let error = ContentPack::load_json("range-profile.json", &input).unwrap_err();
        assert!(error.to_string().contains(axis), "{axis}: {error}");
        assert!(error.to_string().contains("0 and 100"), "{axis}: {error}");
    }
}

#[test]
fn unknown_role_personality_profile_reference_is_rejected() {
    let input = PERSONALITY_CONTENT.replace(
        "\"preferred_range_m\":1}",
        "\"preferred_range_m\":1, \"personality_profile_id\":\"missing\"}",
    );
    let error = ContentPack::load_json("unknown-profile.json", &input).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("npc_roles[0].personality_profile_id")
    );
    assert!(error.to_string().contains("missing"));
}

#[test]
fn typed_content_exposes_skill_timing_and_keeps_diagnostics_separate() {
    let content = ContentPack::load_json("pack.json", VALID_CONTENT).unwrap();
    let target = EntityId::from_raw(7);
    let skill = content.skill("basic_heal").unwrap();

    assert_eq!(skill.target(), TargetRule::Friendly);
    assert_eq!(skill.range_m(), 12);
    assert!(skill.requires_line_of_sight());
    assert_eq!(skill.mana_cost(), 8);
    assert_eq!(skill.cast_ticks(), 20);
    assert_eq!(skill.cooldown_ticks(), 20);
    assert_eq!(skill.gcd_ticks(), 20);
    assert_eq!(skill.recovery_ticks(), 5);
    assert!(skill.interrupt_on_movement());
    assert_eq!(
        content
            .diagnostic_command_for("practice_damage", target)
            .unwrap(),
        DiagnosticCommand::Damage { target, amount: 15 }
    );
    assert!(ContentPack::embedded_demo().is_ok());
}

#[test]
fn pre_renewal_magic_formula_is_explicit_and_rejects_non_direct_hostile_damage() {
    let content = ContentPack::embedded_demo().unwrap();
    assert_eq!(
        content.skill("magic_bolt").unwrap().damage_formula(),
        Some(SkillDamageFormula::PreRenewalMagic)
    );
    assert_eq!(
        content.skill("caster_bolt").unwrap().damage_formula(),
        Some(SkillDamageFormula::PreRenewalMagic)
    );
    for skill_id in ["al_heal", "barrier", "poison", "practice_strike"] {
        assert_eq!(
            content.skill(skill_id).unwrap().damage_formula(),
            None,
            "{skill_id} keeps its existing formula"
        );
    }
    for skill_id in ["caster_staff", "guardian_quake"] {
        assert_eq!(
            content.skill(skill_id).unwrap().damage_formula(),
            Some(SkillDamageFormula::PreRenewalPhysical),
            "{skill_id} uses the shared physical defense path"
        );
    }

    let mut friendly: serde_json::Value = serde_json::from_str(DEMO_CONTENT).unwrap();
    let skill = friendly["skills"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|skill| skill["id"] == "al_heal")
        .unwrap();
    skill["damage_formula"] = serde_json::json!("pre_renewal_magic");
    let error =
        ContentPack::load_json("invalid-magic-heal.json", &friendly.to_string()).unwrap_err();
    assert!(error.to_string().contains("damage_formula"), "{error}");

    let area = AREA_CONTENT.replace(
        "\"area\":{",
        "\"damage_formula\":\"pre_renewal_magic\", \"area\":{",
    );
    let error = ContentPack::load_json("invalid-magic-area.json", &area).unwrap_err();
    assert!(error.to_string().contains("damage_formula"), "{error}");
}

#[test]
fn holy_light_and_ruwach_are_typed_holy_skills_and_zero_damage_is_formula_only() {
    let content = ContentPack::embedded_demo().unwrap();
    let holy_light = content.skill("al_holylight").unwrap();
    assert_eq!(
        holy_light.damage_formula(),
        Some(SkillDamageFormula::PreRenewalMagic)
    );
    assert_eq!(holy_light.damage_element(), Some(Element::Holy));
    assert!(holy_light.dex_cast_reduction());
    assert_eq!(holy_light.cast_ticks(), 40);
    assert_eq!(holy_light.mana_cost(), 15);
    assert!(holy_light.requires_line_of_sight());
    assert_eq!(
        holy_light
            .rank_parameters(1)
            .unwrap()
            .effect()
            .power_basis_points(),
        12_500
    );

    let ruwach = content.skill("al_ruwach").unwrap();
    assert_eq!(ruwach.damage_element(), Some(Element::Holy));
    assert_eq!(ruwach.mana_cost(), 10);
    assert_eq!(ruwach.cast_ticks(), 0);
    assert_eq!(ruwach.gcd_ticks(), 0);
    assert_eq!(
        ruwach
            .rank_parameters(1)
            .unwrap()
            .effect()
            .power_basis_points(),
        14_500
    );
    assert_eq!(
        ruwach.rank_parameters(1).unwrap().effect().duration_ticks(),
        200
    );

    let mut data: serde_json::Value = serde_json::from_str(DEMO_CONTENT).unwrap();
    data["effects"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"id":"unused_zero_damage", "kind":"damage", "amount":0}));
    let error = ContentPack::load_json("unused-zero-damage.json", &data.to_string()).unwrap_err();
    assert!(
        error.to_string().contains("zero-amount damage effect"),
        "{error}"
    );
}

#[test]
fn localized_status_metadata_is_optional_and_defaults_to_the_status_id() {
    let localized = ContentPack::load_json(
        "status-metadata.json",
        r#"{
          "effects": [],
          "statuses": [
            {"id":"poison", "short_name":"毒", "description":"時間経過でHPを減らす", "classification":"harmful", "duration_ticks":20, "period_ticks":5, "dispellable":true, "stacking":"refresh", "modifiers":[{"kind":"dot", "amount":1}]},
            {"id":"guard", "classification":"beneficial", "duration_ticks":20, "dispellable":true, "stacking":"refresh", "modifiers":[{"kind":"shield", "amount":1}]}
          ],
          "skills": []
        }"#,
    )
    .unwrap();

    let poison = localized.status("poison").unwrap();
    assert_eq!(poison.short_name(), "毒");
    assert_eq!(poison.description(), Some("時間経過でHPを減らす"));
    let legacy = localized.status("guard").unwrap();
    assert_eq!(legacy.short_name(), "guard");
    assert_eq!(legacy.description(), None);
}

#[test]
fn skill_presentation_metadata_is_optional_and_typed() {
    let source = VALID_CONTENT.replace(
        "\"id\": \"basic_heal\"",
        "\"id\": \"basic_heal\", \"display_name\": \"基本回復\", \"description\": \"味方のHPを回復する\"",
    );
    let content = ContentPack::load_json("presentation.json", &source).unwrap();
    let skill = content.skill("basic_heal").unwrap();
    assert_eq!(skill.display_name(), "基本回復");
    assert_eq!(skill.description(), "味方のHPを回復する");
    assert_eq!(content.skills().count(), 1);

    let legacy = ContentPack::load_json("legacy-presentation.json", VALID_CONTENT).unwrap();
    let legacy_skill = legacy.skill("basic_heal").unwrap();
    assert_eq!(legacy_skill.display_name(), "basic_heal");
    assert!(legacy_skill.description().is_empty());
}

#[test]
fn skill_presentation_metadata_rejects_blank_values_at_the_field_path() {
    for (source, expected_path) in [
        (
            VALID_CONTENT.replace(
                "\"id\": \"basic_heal\"",
                "\"id\": \"basic_heal\", \"display_name\": \"  \"",
            ),
            "skills[0].display_name",
        ),
        (
            VALID_CONTENT.replace(
                "\"id\": \"basic_heal\"",
                "\"id\": \"basic_heal\", \"description\": \"  \"",
            ),
            "skills[0].description",
        ),
        (
            VALID_CONTENT.replace(
                "\"interrupt_on_movement\": true}",
                "\"interrupt_on_movement\": true, \"rank_parameters\":[{\"rank\":1,\"display_name\":\"  \"}]}",
            ),
            "skills[0].rank_parameters[0].display_name",
        ),
    ] {
        let error = ContentPack::load_json("invalid-presentation.json", &source).unwrap_err();
        assert!(error.to_string().contains(expected_path), "{error}");
    }
}

#[test]
fn demo_player_hotbar_skills_have_japanese_presentation_metadata() {
    let content = ContentPack::embedded_demo().unwrap();
    for skill_id in [
        "al_heal",
        "quick_heal",
        "magic_bolt",
        "regen",
        "barrier",
        "custom_damage_blessing",
        "protection",
        "poison",
        "cleanse",
        "resurrection",
        "meditation",
        "taunt",
        "fade",
    ] {
        let skill = content.skill(skill_id).unwrap();
        assert!(!skill.display_name().trim().is_empty(), "{skill_id}");
        assert!(!skill.description().trim().is_empty(), "{skill_id}");
    }
    let al_heal = content.skill("al_heal").unwrap();
    assert_eq!(
        al_heal.rank_parameters(1).unwrap().display_name(),
        Some("ヒール Lv.1")
    );
    assert_eq!(
        al_heal.rank_parameters(2).unwrap().display_name(),
        Some("ヒール Lv.2")
    );
}

#[test]
fn acolyte_and_eligible_novice_rank_catalog_has_costs_prerequisites_and_quest_boundary() {
    use healer_duty_core::{
        CharacterJob, SkillExecutionState, SkillTreeAcquisition, SkillTreeGrant,
    };

    let content = ContentPack::embedded_demo().unwrap();
    let tree = content
        .skill_tree_for_job("healer", CharacterJob::Acolyte)
        .unwrap();
    let expected = [
        ("al_heal", 10),
        ("al_dp", 10),
        ("al_demonbane", 10),
        ("al_ruwach", 1),
        ("al_pneuma", 1),
        ("al_teleport", 2),
        ("al_warp", 4),
        ("al_incagi", 10),
        ("al_decagi", 10),
        ("al_holywater", 1),
        ("al_crucis", 10),
        ("al_angelus", 10),
        ("al_blessing", 10),
        ("al_cure", 1),
        ("al_holylight", 1),
        ("nv_basic", 9),
        ("nv_firstaid", 1),
        ("we_callbaby", 1),
    ];
    for (skill_id, maximum_rank) in expected {
        let skill = content
            .skill(skill_id)
            .unwrap_or_else(|| panic!("missing {skill_id}"));
        assert_eq!(skill.max_rank(), maximum_rank, "{skill_id}");
        for rank in 1..=maximum_rank {
            let node_id = if skill_id.starts_with("nv_") || skill_id == "we_callbaby" {
                format!("novice_{skill_id}_rank_{rank}")
            } else {
                format!("acolyte_{skill_id}_rank_{rank}")
            };
            let node = tree
                .node(&node_id)
                .unwrap_or_else(|| panic!("missing {node_id}"));
            assert_eq!(
                node.grant(),
                &SkillTreeGrant::Skill {
                    skill_id: skill_id.to_owned(),
                    rank,
                }
            );
            if matches!(skill_id, "nv_firstaid" | "we_callbaby" | "al_holylight") {
                assert_eq!(node.acquisition(), SkillTreeAcquisition::Quest);
                assert_eq!(node.point_cost(), 0);
            } else {
                assert_eq!(node.acquisition(), SkillTreeAcquisition::SkillPoints);
                let expected_cost = if skill_id == "al_heal" && rank == 1 {
                    0
                } else {
                    1
                };
                assert_eq!(node.point_cost(), expected_cost, "{node_id}");
            }
            if rank > 1 {
                assert!(node.skill_prerequisites().iter().any(|prerequisite| {
                    prerequisite.skill_id() == skill_id && prerequisite.rank() == rank - 1
                }));
            }
            let parameters = skill.rank_parameters(rank).unwrap();
            assert_eq!(
                parameters.execution_state(),
                if matches!(
                    skill_id,
                    "al_heal"
                        | "al_blessing"
                        | "al_incagi"
                        | "al_decagi"
                        | "al_dp"
                        | "al_demonbane"
                        | "al_angelus"
                        | "al_crucis"
                        | "al_cure"
                        | "al_ruwach"
                        | "al_teleport"
                        | "al_warp"
                        | "al_holywater"
                        | "al_holylight"
                        | "al_pneuma"
                ) {
                    SkillExecutionState::Implemented
                } else {
                    SkillExecutionState::NotImplemented
                },
                "{skill_id} rank {rank} has the expected implementation state"
            );
        }
    }
    assert!(content.skill("nv_trickdead").is_none());
}

#[test]
fn duplicate_skill_ids_report_the_second_definition_path() {
    let duplicate = r#"{"id": "basic_heal", "effect_id": "heal_small", "target": "friendly", "range_m": 12, "requires_line_of_sight": true, "mana_cost": 8, "cast_ticks": 20, "cooldown_ticks": 20, "gcd_ticks": 20, "recovery_ticks": 5, "interrupt_on_movement": true}"#;
    let input = VALID_CONTENT.replace("\"skills\": [", &format!("\"skills\": [{duplicate}, "));
    let error = ContentPack::load_json("duplicate.json", &input).unwrap_err();
    assert!(error.to_string().contains("skills[1].id"));
    assert!(error.to_string().contains("duplicate"));
}

#[test]
fn duplicate_effect_ids_are_rejected() {
    let input = VALID_CONTENT.replace("damage_small", "heal_small");
    let error = ContentPack::load_json("duplicate.json", &input).unwrap_err();
    assert!(error.to_string().contains("effects[1].id"));
}

#[test]
fn missing_effect_references_are_rejected_at_skill_path() {
    let input = VALID_CONTENT.replace(
        "\"effect_id\": \"heal_small\"",
        "\"effect_id\": \"missing\"",
    );
    let error = ContentPack::load_json("reference.json", &input).unwrap_err();
    assert!(error.to_string().contains("skills[0].effect_id"));
    assert!(error.to_string().contains("missing"));
}

#[test]
fn unknown_effect_kind_and_target_rule_are_rejected() {
    let bad_effect = VALID_CONTENT.replace("\"kind\": \"damage\"", "\"kind\": \"poison\"");
    let error = ContentPack::load_json("unknown-kind.json", &bad_effect).unwrap_err();
    assert!(error.to_string().contains("effects[1].kind"));
    let bad_target = VALID_CONTENT.replace("\"target\": \"friendly\"", "\"target\": \"everyone\"");
    let error = ContentPack::load_json("unknown-target.json", &bad_target).unwrap_err();
    assert!(error.to_string().contains("skills[0].target"));
}

#[test]
fn invalid_amount_and_zero_range_report_field_paths() {
    for (input, expected) in [
        (
            VALID_CONTENT.replace("\"amount\": 25", "\"amount\": \"large\""),
            "effects[0].amount",
        ),
        (
            VALID_CONTENT.replace("\"amount\": 25", "\"amount\": 0"),
            "effects[0].amount",
        ),
        (
            VALID_CONTENT.replace("\"range_m\": 12", "\"range_m\": 0"),
            "skills[0].range_m",
        ),
    ] {
        let error = ContentPack::load_json("invalid.json", &input).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn required_values_and_unknown_fields_are_reported() {
    let missing = VALID_CONTENT.replace(", \"gcd_ticks\": 20", "");
    let error = ContentPack::load_json("missing.json", &missing).unwrap_err();
    assert!(error.to_string().contains("skills[0].gcd_ticks"), "{error}");

    let unknown = VALID_CONTENT.replace(
        "\"interrupt_on_movement\": true",
        "\"interrupt_on_movement\": true, \"unknown\": true",
    );
    assert!(
        ContentPack::load_json("unknown.json", &unknown)
            .unwrap_err()
            .to_string()
            .contains("unknown")
    );
}

#[test]
fn current_progression_content_rejects_legacy_mnd_fields() {
    let legacy_class_stat =
        DEMO_CONTENT.replacen("\"initial_stats\":{", "\"initial_stats\":{\"mnd\":14,", 1);
    assert!(ContentPack::load_json("legacy-class-mnd.json", &legacy_class_stat).is_err());

    let legacy_equipment_stat = DEMO_CONTENT.replace(
        "\"stat_bonuses\":{\"int\":2}",
        "\"stat_bonuses\":{\"mnd\":2}",
    );
    assert!(ContentPack::load_json("legacy-equipment-mnd.json", &legacy_equipment_stat).is_err());

    let legacy_mp_coefficient = DEMO_CONTENT.replace(
        "\"mp_per_intelligence\": 8,",
        "\"mp_per_intelligence\": 8, \"mp_per_mind\": 8,",
    );
    assert!(ContentPack::load_json("legacy-mnd-mp.json", &legacy_mp_coefficient).is_err());
}

#[test]
fn area_telegraph_cone_skill_is_accepted_with_existing_cast_fields() {
    let content = ContentPack::load_json("area.json", AREA_CONTENT).unwrap();
    let skill = content.skill("enemy_sweep").unwrap();
    let area = skill.area_targeting().unwrap();
    assert_eq!(
        area.shape(),
        AreaTargetShape::Cone {
            range_m: 5,
            half_angle_degrees: 35,
        }
    );
    assert_eq!(area.telegraph_ticks(), 20);
}

#[test]
fn area_telegraph_circle_shape_is_accepted() {
    let source = AREA_CONTENT.replace(
        "\"kind\":\"cone\", \"range_m\":5, \"half_angle_degrees\":35",
        "\"kind\":\"circle\", \"radius_m\":5",
    );
    let result = ContentPack::load_json("circle-area.json", &source);
    let content = result.unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        content
            .skill("enemy_sweep")
            .unwrap()
            .area_targeting()
            .unwrap()
            .shape(),
        AreaTargetShape::Circle { radius_m: 5 }
    );
}

#[test]
fn area_telegraph_rejects_a_zero_half_angle_at_its_field_path() {
    let source = AREA_CONTENT.replace("\"half_angle_degrees\":35", "\"half_angle_degrees\":0");
    let error = ContentPack::load_json("area.json", &source).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("skills[0].area.half_angle_degrees"),
        "{error}"
    );
}

#[test]
fn area_telegraph_rejects_invalid_activation_and_non_damage_effects() {
    let late_telegraph = AREA_CONTENT.replace("\"telegraph_ticks\":20", "\"telegraph_ticks\":21");
    let error = ContentPack::load_json("area.json", &late_telegraph).unwrap_err();
    assert!(
        error.to_string().contains("skills[0].area.telegraph_ticks"),
        "{error}"
    );

    let no_cast = AREA_CONTENT.replace("\"cast_ticks\":20", "\"cast_ticks\":0");
    let error = ContentPack::load_json("area.json", &no_cast).unwrap_err();
    assert!(
        error.to_string().contains("skills[0].area.telegraph_ticks"),
        "{error}"
    );

    let heal_effect = AREA_CONTENT.replace("\"kind\":\"damage\"", "\"kind\":\"heal\"");
    let error = ContentPack::load_json("area.json", &heal_effect).unwrap_err();
    assert!(
        error.to_string().contains("skills[0].effect_ids"),
        "{error}"
    );
}

#[test]
fn area_telegraph_duration_matches_the_cast_completion_tick() {
    let early_telegraph = AREA_CONTENT.replace("\"telegraph_ticks\":20", "\"telegraph_ticks\":19");
    let error = ContentPack::load_json("area.json", &early_telegraph).unwrap_err();
    assert!(
        error.to_string().contains("skills[0].area.telegraph_ticks"),
        "{error}"
    );
}

#[test]
fn area_telegraph_rejects_unsupported_shape_and_angle() {
    let unsupported = AREA_CONTENT.replace("\"kind\":\"cone\"", "\"kind\":\"rectangle\"");
    let error = ContentPack::load_json("area.json", &unsupported).unwrap_err();
    assert!(error.to_string().contains("skills[0].area.kind"), "{error}");

    let wide = AREA_CONTENT.replace("\"half_angle_degrees\":35", "\"half_angle_degrees\":91");
    let error = ContentPack::load_json("area.json", &wide).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("skills[0].area.half_angle_degrees"),
        "{error}"
    );
}

#[test]
fn npc_area_skill_must_reference_a_hostile_area_definition() {
    let missing = AREA_ROLE_CONTENT.replace(
        "\"preferred_range_m\":2}",
        "\"area_skill\":\"missing_sweep\", \"preferred_range_m\":2}",
    );
    let error = ContentPack::load_json("roles.json", &missing).unwrap_err();
    assert!(
        error.to_string().contains("npc_roles[0].area_skill"),
        "{error}"
    );

    let ordinary_skill = AREA_ROLE_CONTENT.replace(
        "\"preferred_range_m\":2}",
        "\"area_skill\":\"tank_strike\", \"preferred_range_m\":2}",
    );
    let error = ContentPack::load_json("roles.json", &ordinary_skill).unwrap_err();
    assert!(
        error.to_string().contains("npc_roles[0].area_skill"),
        "{error}"
    );
}

#[test]
fn unknown_diagnostic_id_does_not_fall_back_to_a_game_skill() {
    let content = ContentPack::load_json("pack.json", VALID_CONTENT).unwrap();
    assert!(
        content
            .diagnostic_command_for("basic_heal", EntityId::from_raw(1))
            .is_err()
    );
}

#[test]
fn legacy_and_ordered_multi_effect_skill_references_are_supported() {
    let input = r#"
    {
      "effects": [
        {"id":"heal", "kind":"heal", "amount":25},
        {"id":"restore", "kind":"restore_resource", "resource":"mp", "amount":7}
      ],
      "skills": [
        {"id":"legacy", "effect_id":"heal", "target":"friendly", "range_m":12, "requires_line_of_sight":true, "mana_cost":8, "cast_ticks":20, "cooldown_ticks":20, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":true},
        {"id":"combo", "effect_ids":["heal", "restore"], "target":"friendly", "range_m":12, "requires_line_of_sight":true, "mana_cost":8, "cast_ticks":20, "cooldown_ticks":20, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":true}
      ]
    }
    "#;
    let content = ContentPack::load_json("multi.json", input).unwrap();

    assert_eq!(
        content
            .skill("legacy")
            .unwrap()
            .effect_ids()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["heal"]
    );
    assert_eq!(
        content
            .skill("combo")
            .unwrap()
            .effect_ids()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["heal", "restore"]
    );
}

#[test]
fn typed_revive_content_accepts_a_friendly_knocked_out_target() {
    let input = r#"
    {
      "effects": [
        {"id":"revive_effect", "kind":"revive", "hp_percent":30, "mp_percent":10}
      ],
      "skills": [
        {"id":"resurrection", "effect_id":"revive_effect", "target":"friendly_knocked_out", "range_m":12, "requires_line_of_sight":true, "mana_cost":30, "cast_ticks":60, "cooldown_ticks":300, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":true}
      ]
    }
    "#;
    let content = ContentPack::load_json("revive.json", input).unwrap();
    let skill = content.skill("resurrection").unwrap();

    assert_eq!(format!("{:?}", skill.target()), "FriendlyKnockedOut");
    assert_eq!(skill.mana_cost(), 30);
    assert_eq!(skill.cast_ticks(), 60);
    assert_eq!(skill.cooldown_ticks(), 300);
    assert!(skill.interrupt_on_movement());
}

#[test]
fn demo_resurrection_uses_the_agreed_cost_cast_and_cooldown() {
    let content = ContentPack::embedded_demo().unwrap();
    let skill = content.skill("resurrection").unwrap();

    assert_eq!(format!("{:?}", skill.target()), "FriendlyKnockedOut");
    assert_eq!(skill.mana_cost(), 30);
    assert_eq!(skill.cast_ticks(), 60);
    assert_eq!(skill.cooldown_ticks(), 300);
    assert!(skill.requires_line_of_sight());
    assert!(skill.interrupt_on_movement());
}

#[test]
fn revive_content_rejects_invalid_percentages_and_incompatible_target_rules() {
    let valid = r#"
    {
      "effects": [{"id":"revive_effect", "kind":"revive", "hp_percent":30, "mp_percent":10}],
      "skills": [{"id":"resurrection", "effect_id":"revive_effect", "target":"friendly_knocked_out", "range_m":12, "requires_line_of_sight":true, "mana_cost":30, "cast_ticks":60, "cooldown_ticks":300, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":true}]
    }
    "#;

    for (input, path) in [
        (
            valid.replace("\"mp_percent\":10", "\"mp_percent\":101"),
            "effects[0].mp_percent",
        ),
        (
            valid.replace("\"hp_percent\":30", "\"hp_percent\":0"),
            "effects[0].hp_percent",
        ),
        (
            valid.replace(", \"mp_percent\":10", ""),
            "effects[0].mp_percent",
        ),
        (
            valid.replace("friendly_knocked_out", "friendly"),
            "skills[0].target",
        ),
    ] {
        let error = ContentPack::load_json("invalid-revive.json", &input).unwrap_err();
        assert!(error.to_string().contains(path), "{error}");
    }
}

#[test]
fn typed_status_effects_and_periodic_definition_load() {
    let input = r#"
    {
      "effects": [
        {"id":"apply", "kind":"apply_status", "status_id":"venom"},
        {"id":"cleanse", "kind":"cleanse", "maximum_count":2},
        {"id":"remove", "kind":"remove_status", "status_id":"venom"},
        {"id":"taunt", "kind":"modify_threat", "mode":"taunt", "margin":50},
        {"id":"fade", "kind":"modify_threat", "mode":"fade", "basis_points":5000}
      ],
      "statuses": [
        {"id":"venom", "classification":"harmful", "duration_ticks":100, "period_ticks":20, "dispellable":true, "stacking":"stack", "maximum_stacks":3, "modifiers":[{"kind":"dot", "amount":4}, {"kind":"healing_received_reduction", "basis_points":2000}]}
      ],
      "skills": [
        {"id":"combo", "effect_ids":["apply", "cleanse", "remove", "taunt", "fade"], "target":"friendly", "range_m":12, "requires_line_of_sight":true, "mana_cost":8, "cast_ticks":20, "cooldown_ticks":20, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":true}
      ]
    }
    "#;
    let content = ContentPack::load_json("typed.json", input).unwrap();

    assert_eq!(content.skill("combo").unwrap().effect_ids().len(), 5);
    assert_eq!(content.status("venom").unwrap().duration_ticks(), 100);
    assert_eq!(content.status("venom").unwrap().period_ticks(), Some(20));
}

#[test]
fn duplicate_status_ids_are_rejected_at_the_second_definition() {
    let status = r#"{"id":"venom", "classification":"harmful", "duration_ticks":100, "period_ticks":20, "dispellable":true, "stacking":"refresh", "modifiers":[{"kind":"dot", "amount":4}]}"#;
    let input = format!(
        r#"{{"effects":[{{"id":"apply","kind":"apply_status","status_id":"venom"}}],"statuses":[{status},{status}],"skills":[]}}"#
    );
    let error = ContentPack::load_json("duplicate-status.json", &input).unwrap_err();

    assert!(error.to_string().contains("statuses[1].id"), "{error}");
    assert!(error.to_string().contains("duplicate"), "{error}");
}

#[test]
fn status_references_and_period_multiplier_and_stack_limits_are_validated() {
    let valid = r#"
    {
      "effects": [{"id":"apply", "kind":"apply_status", "status_id":"venom"}],
      "statuses": [{"id":"venom", "classification":"harmful", "duration_ticks":100, "period_ticks":20, "dispellable":true, "stacking":"stack", "maximum_stacks":3, "modifiers":[{"kind":"dot", "amount":4}, {"kind":"healing_received_reduction", "basis_points":2000}]}],
      "skills": [{"id":"poison", "effect_id":"apply", "target":"hostile", "range_m":12, "requires_line_of_sight":true, "mana_cost":8, "cast_ticks":0, "cooldown_ticks":20, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":false}]
    }
    "#;

    for (input, expected_path) in [
        (
            valid.replace("\"period_ticks\":20", "\"period_ticks\":101"),
            "statuses[0].period_ticks",
        ),
        (
            valid.replace("\"basis_points\":2000", "\"basis_points\":100001"),
            "statuses[0].modifiers[1].basis_points",
        ),
        (
            valid.replace("\"maximum_stacks\":3", "\"maximum_stacks\":11"),
            "statuses[0].maximum_stacks",
        ),
        (
            valid.replace("\"status_id\":\"venom\"", "\"status_id\":\"missing\""),
            "effects[0].status_id",
        ),
    ] {
        let error = ContentPack::load_json("invalid-status.json", &input).unwrap_err();
        assert!(error.to_string().contains(expected_path), "{error}");
    }
}

#[test]
fn a_skill_cannot_mix_legacy_and_multi_effect_fields() {
    let input = r#"
    {
      "effects": [{"id":"heal", "kind":"heal", "amount":25}],
      "skills": [{"id":"bad", "effect_id":"heal", "effect_ids":["heal"], "target":"friendly", "range_m":12, "requires_line_of_sight":true, "mana_cost":8, "cast_ticks":20, "cooldown_ticks":20, "gcd_ticks":20, "recovery_ticks":5, "interrupt_on_movement":true}]
    }
    "#;

    let error = ContentPack::load_json("ambiguous-effects.json", input).unwrap_err();
    assert!(error.to_string().contains("effect_id"), "{error}");
}

#[test]
fn typed_effects_reject_fields_from_other_effect_kinds() {
    let input = r#"
    {
      "effects": [{"id":"cleanse", "kind":"cleanse", "maximum_count":2, "amount":10}],
      "skills": []
    }
    "#;

    let error = ContentPack::load_json("mixed-effect-fields.json", input).unwrap_err();
    assert!(error.to_string().contains("effects[0].amount"), "{error}");
}

#[test]
fn typed_status_modifiers_reject_irrelevant_fields() {
    let input = r#"
    {
      "effects": [],
      "statuses": [{"id":"ward", "classification":"beneficial", "duration_ticks":10, "dispellable":true, "stacking":"refresh", "modifiers":[{"kind":"shield", "amount":20, "basis_points":500}]}],
      "skills": []
    }
    "#;

    let error = ContentPack::load_json("mixed-status-fields.json", input).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("statuses[0].modifiers[0].basis_points"),
        "{error}"
    );
}

#[test]
fn a_zero_taunt_margin_is_valid_and_keeps_the_maximum_threat_value() {
    let input = r#"
    {
      "effects": [{"id":"taunt", "kind":"modify_threat", "mode":"taunt", "margin":0}],
      "skills": [{"id":"taunt", "effect_id":"taunt", "target":"hostile", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false}]
    }
    "#;
    let content = ContentPack::load_json("zero-taunt-margin.json", input).unwrap();

    assert!(content.skill("taunt").is_some());
}

fn phase7cd_content_fixture() -> String {
    let mut content: serde_json::Value =
        serde_json::from_str(include_str!("../content/demo.json")).unwrap();
    content["skills"] = serde_json::Value::Array(
        content["skills"]
            .as_array()
            .unwrap()
            .iter()
            .cloned()
            .map(|mut skill| {
                if skill["description"]
                    .as_str()
                    .is_some_and(|value| !value.is_empty())
                {
                    skill["player_classes"] = serde_json::json!(["healer"]);
                }
                skill
            })
            .collect(),
    );
    for item in content["items"].as_array_mut().unwrap() {
        match item["id"].as_str().unwrap() {
            "minor_healing_potion" => {
                item["kind"] = serde_json::json!("consumable");
                item["effect"] = serde_json::json!({"kind": "restore_hp", "amount": 60});
                item["cooldown_ticks"] = serde_json::json!(40);
            }
            "minor_mana_potion" => {
                item["kind"] = serde_json::json!("consumable");
                item["effect"] = serde_json::json!({"kind": "restore_mp", "amount": 30});
                item["cooldown_ticks"] = serde_json::json!(40);
            }
            "forest_fiber" | "guardian_core" => item["kind"] = serde_json::json!("material"),
            _ => {}
        }
    }
    content["skill_trees"] = serde_json::json!([{
        "class_id": "healer",
        "display_name": "癒しの系譜",
        "branches": [{"id": "recovery", "display_name": "回復"}, {"id": "perception", "display_name": "感知"}],
        "nodes": [
            {"id": "acolyte_al_heal_rank_1", "job_id":"acolyte", "branch": "recovery", "display_name": "ヒール Lv.1", "description": "味方を回復します。", "grant": {"kind": "skill", "skill_id": "al_heal", "rank":1}, "point_cost": 0, "required_job_level": 1, "prerequisites": [], "initial": true},
            {"id": "hp_basic", "branch": "perception", "display_name": "生命感知", "description": "HPを段階表示します。", "grant": {"kind": "perception", "axis": "hp", "tier": "basic"}, "point_cost": 1, "required_job_level": 2, "prerequisites": [], "initial": false},
            {"id": "hp_precise", "branch": "perception", "display_name": "精密生命感知", "description": "HPを数値表示します。", "grant": {"kind": "perception", "axis": "hp", "tier": "precise"}, "point_cost": 1, "required_job_level": 3, "prerequisites": ["hp_basic"], "initial": false}
        ]
    }]);
    content["shops"] = serde_json::json!([{
        "id": "safe_camp",
        "display_name": "キャンプ用品",
        "position": {"x": 0.0, "y": 0.0, "z": 0.0},
        "radius_m": 6,
        "items": [{"item_id": "minor_healing_potion", "buy_price": 6, "sell_price": 2}]
    }]);
    content.to_string()
}

#[test]
fn typed_skill_tree_items_and_safe_camp_shop_are_accepted() {
    let input = phase7cd_content_fixture();
    let parsed = ContentPack::load_json("phase7cd-valid.json", &input);
    assert!(parsed.is_ok(), "{}", parsed.unwrap_err());
}

#[test]
fn skill_rank_contract_and_job_tree_inheritance_keep_perception_separate() {
    let mut content: serde_json::Value = serde_json::from_str(&phase7cd_content_fixture()).unwrap();
    let heal = content["skills"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|skill| skill["id"] == "al_heal")
        .unwrap();
    heal["id"] = serde_json::json!("AL_HEAL");
    heal["job_id"] = serde_json::json!("acolyte");
    heal["rank_parameters"] = serde_json::Value::Array(
        (1_u8..=10)
            .map(|rank| {
                serde_json::json!({
                    "rank":rank,
                    "mana_cost":8 + rank,
                    "cast_ticks":20 + rank,
                    "cooldown_ticks":20,
                    "effect":{"power_basis_points":10_000 + u32::from(rank) * 250}
                })
            })
            .collect(),
    );
    content["skill_trees"][0]["nodes"][0]["grant"]["skill_id"] = serde_json::json!("AL_HEAL");
    content["skill_trees"][0]["nodes"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id":"basic_heal_rank_2",
            "job_id":"acolyte",
            "branch":"recovery",
            "display_name":"基本回復 II",
            "description":"ランクfixture",
            "grant":{"kind":"skill","skill_id":"AL_HEAL","rank":2},
            "skill_prerequisites":[{"skill_id":"AL_HEAL","rank":1}],
            "point_cost":1,
            "required_job_level":2,
            "prerequisites":[]
        }));
    content["skill_trees"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "class_id":"healer",
            "job_id":"priest",
            "inherits":["acolyte"],
            "display_name":"Priest fixture",
            "branches":[{"id":"priest_path","display_name":"Priest専用"}],
            "nodes":[{
                "id":"priest_after_inherited_heal",
                "branch":"priest_path",
                "display_name":"継承前提fixture",
                "description":"継承したAcolyte nodeを前提にします。",
                "grant":{"kind":"perception","axis":"statuses","tier":"basic"},
                "point_cost":1,
                "required_job_level":1,
                "prerequisites":["acolyte_al_heal_rank_1"]
            }]
        }));

    let parsed =
        ContentPack::load_json("skill-rank-inheritance.json", &content.to_string()).unwrap();
    let heal = parsed.skill("AL_HEAL").unwrap();
    assert_eq!(heal.max_rank(), 10);
    assert_eq!(heal.rank_parameters(2).unwrap().mana_cost(), 10);
    assert_eq!(
        heal.rank_parameters(2)
            .unwrap()
            .effect()
            .power_basis_points(),
        10_500
    );
    let priest = parsed
        .skill_tree_for_job("healer", healer_duty_core::CharacterJob::Priest)
        .unwrap();
    assert!(priest.node("acolyte_al_heal_rank_1").is_some());
    assert!(priest.node("basic_heal_rank_2").is_some());
    assert_eq!(
        priest
            .node("priest_after_inherited_heal")
            .unwrap()
            .prerequisites(),
        &["acolyte_al_heal_rank_1"]
    );
    assert_eq!(
        priest.node("hp_basic").unwrap().domain(),
        healer_duty_core::SkillTreeNodeDomain::PerceptionExtension
    );

    content["skills"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|skill| skill["id"] == "AL_HEAL")
        .unwrap()["rank_parameters"] = serde_json::json!([
        {"rank":2,"mana_cost":13}
    ]);
    let error =
        ContentPack::load_json("rank-without-rank-one.json", &content.to_string()).unwrap_err();
    assert!(error.to_string().contains("contiguous and start at rank 1"));
}

#[test]
fn skill_tree_and_item_shop_content_rejects_invalid_references_and_cycles() {
    let mut cyclic: serde_json::Value = serde_json::from_str(&phase7cd_content_fixture()).unwrap();
    cyclic["skill_trees"][0]["nodes"][1]["prerequisites"] = serde_json::json!(["hp_precise"]);
    let error = ContentPack::load_json("cyclic-tree.json", &cyclic.to_string()).unwrap_err();
    assert!(error.to_string().contains("cycle"), "{error}");

    let mut missing_basic: serde_json::Value =
        serde_json::from_str(&phase7cd_content_fixture()).unwrap();
    missing_basic["skill_trees"][0]["nodes"][2]["prerequisites"] = serde_json::json!([]);
    let error = ContentPack::load_json("precise-without-basic.json", &missing_basic.to_string())
        .unwrap_err();
    assert!(error.to_string().contains("same axis Basic"), "{error}");

    let mut npc_skill: serde_json::Value =
        serde_json::from_str(&phase7cd_content_fixture()).unwrap();
    npc_skill["skill_trees"][0]["nodes"][0]["grant"]["skill_id"] = serde_json::json!("tank_strike");
    let error = ContentPack::load_json("npc-skill-tree.json", &npc_skill.to_string()).unwrap_err();
    assert!(
        error.to_string().contains("not learnable by class"),
        "{error}"
    );

    let mut reversed_prices: serde_json::Value =
        serde_json::from_str(&phase7cd_content_fixture()).unwrap();
    reversed_prices["shops"][0]["items"][0]["buy_price"] = serde_json::json!(2);
    reversed_prices["shops"][0]["items"][0]["sell_price"] = serde_json::json!(6);
    let error = ContentPack::load_json("reversed-shop-prices.json", &reversed_prices.to_string())
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("sell price must not exceed buy price"),
        "{error}"
    );

    let mut stacked_equipment: serde_json::Value =
        serde_json::from_str(&phase7cd_content_fixture()).unwrap();
    stacked_equipment["items"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|item| item["id"] == "healing_staff")
        .unwrap()["stack_cap"] = serde_json::json!(2);
    let error = ContentPack::load_json("stacked-equipment.json", &stacked_equipment.to_string())
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("equipment instances must not be stackable"),
        "{error}"
    );
}
