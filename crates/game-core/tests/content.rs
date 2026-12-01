use healer_duty_core::{Command, ContentPack, EntityId};

const VALID_CONTENT: &str = r#"
{
  "effects": [
    {"id": "heal_small", "kind": "heal", "amount": 25},
    {"id": "damage_small", "kind": "damage", "amount": 15}
  ],
  "skills": [
    {"id": "basic_heal", "effect_id": "heal_small"},
    {"id": "practice_damage", "effect_id": "damage_small"}
  ]
}
"#;

#[test]
fn valid_content_lowers_skills_to_core_commands() {
    let content = ContentPack::load_json("pack.json", VALID_CONTENT).unwrap();
    let target = EntityId::from_raw(7);

    assert_eq!(
        content.command_for("basic_heal", target).unwrap(),
        Command::Heal { target, amount: 25 }
    );
    assert_eq!(
        content.command_for("practice_damage", target).unwrap(),
        Command::Damage { target, amount: 15 }
    );
    assert!(ContentPack::embedded_demo().is_ok());
}

#[test]
fn duplicate_skill_ids_report_the_second_definition_path() {
    let input = VALID_CONTENT.replace(
        "{\"id\": \"practice_damage\", \"effect_id\": \"damage_small\"}",
        "{\"id\": \"basic_heal\", \"effect_id\": \"damage_small\"}",
    );

    let error = ContentPack::load_json("duplicate.json", &input).unwrap_err();
    let message = error.to_string();
    assert!(message.contains("duplicate.json"));
    assert!(message.contains("skills[1].id"));
    assert!(message.contains("duplicate"));
}

#[test]
fn duplicate_effect_ids_are_rejected() {
    let input = VALID_CONTENT.replace("damage_small", "heal_small");
    let error = ContentPack::load_json("duplicate.json", &input).unwrap_err();

    assert!(error.to_string().contains("effects[1].id"));
}

#[test]
fn missing_effect_references_are_rejected_at_the_skill_path() {
    let input = VALID_CONTENT.replace("damage_small\"}", "missing\"}");
    let error = ContentPack::load_json("reference.json", &input).unwrap_err();
    let message = error.to_string();

    assert!(message.contains("reference.json"));
    assert!(message.contains("skills[1].effect_id"));
    assert!(message.contains("missing"));
}

#[test]
fn unknown_effect_kinds_are_rejected_at_the_kind_path() {
    let input = VALID_CONTENT.replace("\"kind\": \"damage\"", "\"kind\": \"poison\"");
    let error = ContentPack::load_json("unknown-kind.json", &input).unwrap_err();
    let message = error.to_string();

    assert!(message.contains("unknown-kind.json"));
    assert!(message.contains("effects[1].kind"));
    assert!(message.contains("poison"));
}

#[test]
fn invalid_amount_type_zero_and_overflow_report_field_paths() {
    for (input, expected_path) in [
        (
            VALID_CONTENT.replace("\"amount\": 25", "\"amount\": \"large\""),
            "effects[0].amount",
        ),
        (
            VALID_CONTENT.replace("\"amount\": 25", "\"amount\": 0"),
            "effects[0].amount",
        ),
        (
            VALID_CONTENT.replace("\"amount\": 25", "\"amount\": 4294967296"),
            "effects[0].amount",
        ),
    ] {
        let error = ContentPack::load_json("amount.json", &input).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("amount.json"));
        assert!(message.contains(expected_path), "{message}");
    }
}

#[test]
fn missing_required_values_and_wrong_json_shapes_are_rejected_with_location() {
    let missing = VALID_CONTENT.replace(", \"effect_id\": \"heal_small\"", "");
    let error = ContentPack::load_json("missing.json", &missing).unwrap_err();
    assert!(error.to_string().contains("skills[0].effect_id"), "{error}");

    let wrong_type = r#"{"effects": [], "skills": "not-an-array"}"#;
    let error = ContentPack::load_json("shape.json", wrong_type).unwrap_err();
    assert!(error.to_string().contains("shape.json"));
    assert!(error.to_string().contains("skills"));
    assert!(error.to_string().contains("line"));
}

#[test]
fn unknown_skill_returns_a_content_error_instead_of_a_default_command() {
    let content = ContentPack::load_json("pack.json", VALID_CONTENT).unwrap();
    let error = content
        .command_for("not_defined", EntityId::from_raw(1))
        .unwrap_err();

    assert!(error.to_string().contains("not_defined"));
}
