use healer_duty_core::{ContentPack, DiagnosticCommand, EntityId, TargetRule};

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
fn unknown_diagnostic_id_does_not_fall_back_to_a_game_skill() {
    let content = ContentPack::load_json("pack.json", VALID_CONTENT).unwrap();
    assert!(
        content
            .diagnostic_command_for("basic_heal", EntityId::from_raw(1))
            .is_err()
    );
}
