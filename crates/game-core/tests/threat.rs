use healer_duty_core::{
    CombatRequest, ContentPack, EntityId, Faction, Health, InternalEffectEvent, LineOfSightResults,
    Mana, ObservationTier, PerceptionAxis, Simulation, TrainingCommand, WorldPosition,
};

const CONTENT_JSON: &str = r#"
{
  "effects": [
    {"id":"hit_effect", "kind":"damage", "amount":99},
    {"id":"heal_effect", "kind":"heal", "amount":218},
    {"id":"heal_two_effect", "kind":"heal", "amount":2},
    {"id":"small_heal_effect", "kind":"heal", "amount":50},
    {"id":"taunt_effect", "kind":"modify_threat", "mode":"taunt", "margin":50},
    {"id":"fade_effect", "kind":"modify_threat", "mode":"fade", "basis_points":5000},
    {"id":"hot_effect", "kind":"apply_status", "status_id":"regeneration"},
    {"id":"dot_effect", "kind":"apply_status", "status_id":"poison"}
  ],
  "statuses": [
    {"id":"regeneration", "classification":"beneficial", "duration_ticks":3, "period_ticks":1, "dispellable":true, "stacking":"refresh", "modifiers":[{"kind":"hot", "amount":10}]},
    {"id":"poison", "classification":"harmful", "duration_ticks":3, "period_ticks":1, "dispellable":true, "stacking":"refresh", "modifiers":[{"kind":"dot", "amount":7}]}
  ],
  "skills": [
    {"id":"hit", "effect_id":"hit_effect", "target":"hostile", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
    {"id":"heal", "effect_id":"heal_effect", "target":"friendly", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
    {"id":"heal_two", "effect_id":"heal_two_effect", "target":"friendly", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
    {"id":"small_heal", "effect_id":"small_heal_effect", "target":"friendly", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
    {"id":"taunt", "effect_id":"taunt_effect", "target":"hostile", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
    {"id":"fade", "effect_id":"fade_effect", "target":"self_only", "range_m":1, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
    {"id":"hot", "effect_id":"hot_effect", "target":"friendly", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
    {"id":"dot", "effect_id":"dot_effect", "target":"hostile", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false}
  ]
}
"#;

struct Fixture {
    simulation: Simulation,
    content: ContentPack,
    tank: EntityId,
    healer: EntityId,
    other: EntityId,
    enemy_one: EntityId,
    enemy_two: EntityId,
}

fn fixture(tank_hp: u32, tank_max: u32) -> Fixture {
    let mut simulation = Simulation::new_practice();
    let spawn = |simulation: &mut Simulation, faction, hp, max| {
        simulation
            .spawn_entity_with_state(
                Health::new(hp, max),
                Mana::default(),
                faction,
                WorldPosition::ZERO,
            )
            .unwrap()
    };
    let tank = spawn(&mut simulation, Faction::Ally, tank_hp, tank_max);
    let healer = spawn(&mut simulation, Faction::Ally, 500, 500);
    let other = spawn(&mut simulation, Faction::Ally, 100, 200);
    let enemy_one = spawn(&mut simulation, Faction::Enemy, 500, 500);
    let enemy_two = spawn(&mut simulation, Faction::Enemy, 500, 500);
    Fixture {
        simulation,
        content: ContentPack::load_json("threat-test.json", CONTENT_JSON).unwrap(),
        tank,
        healer,
        other,
        enemy_one,
        enemy_two,
    }
}

macro_rules! tick {
    ($fixture:ident, $requests:expr) => {{
        let requests = $requests;
        advance(&mut $fixture, requests)
    }};
}
fn advance(f: &mut Fixture, requests: &[CombatRequest]) -> Vec<InternalEffectEvent> {
    let result = f
        .simulation
        .advance_combat_tick(&f.content, requests, &LineOfSightResults::new())
        .unwrap();
    result.internal_effects().to_vec()
}

#[test]
fn enemy_tables_are_independent_healing_joins_only_relevant_engagements_and_overheal_adds_zero() {
    let mut f = fixture(150, 200);
    tick!(
        f,
        &[
            CombatRequest::use_skill(f.enemy_one, f.tank, "hit"),
            CombatRequest::use_skill(f.enemy_two, f.other, "hit"),
        ]
    );

    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.tank), 1);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_two, f.other), 1);
    assert_eq!(f.simulation.threat_for_internal(f.tank, f.enemy_one), 100);
    assert_eq!(f.simulation.threat_for_internal(f.other, f.enemy_two), 100);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.other), 0);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_two, f.tank), 0);

    tick!(
        f,
        &[CombatRequest::use_skill(f.healer, f.tank, "small_heal")]
    );
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 25);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_two, f.healer), 0);
    assert_eq!(f.simulation.threat_target(f.enemy_one), Some(f.healer));

    // Fill the tank and confirm a subsequent overheal does not add threat.
    tick!(f, &[CombatRequest::use_skill(f.healer, f.tank, "heal")]);
    let before = f.simulation.threat_for_internal(f.enemy_one, f.healer);
    let result = tick!(f, &[CombatRequest::use_skill(f.healer, f.tank, "heal")]);
    assert!(result.iter().any(|event| matches!(event,
        InternalEffectEvent::Heal { target, effective: 0, overheal: 218, .. } if *target == f.tank
    )));
    assert_eq!(
        f.simulation.threat_for_internal(f.enemy_one, f.healer),
        before
    );
    assert_eq!(f.simulation.threat_for_internal(f.enemy_two, f.healer), 0);
}

#[test]
fn target_switch_uses_integer_110_percent_boundary_and_ties_choose_low_entity_id() {
    let mut f = fixture(100, 500);
    tick!(
        f,
        &[
            CombatRequest::use_skill(f.enemy_one, f.tank, "hit"),
            CombatRequest::use_skill(f.tank, f.enemy_one, "hit"),
        ]
    );
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.tank), 100);

    tick!(f, &[CombatRequest::use_skill(f.healer, f.tank, "heal")]);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 109);
    assert_eq!(f.simulation.threat_target(f.enemy_one), Some(f.tank));

    tick!(f, &[CombatRequest::use_skill(f.healer, f.tank, "heal_two")]);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 110);
    assert_eq!(f.simulation.threat_target(f.enemy_one), Some(f.healer));

    // Make the tank and the lower-ID healer equally threatening; stable ID wins.
    f.simulation.clear_engagement(f.enemy_one);
    // Establish equal threat through damage from both allies in request order.
    let equal_content = ContentPack::load_json(
        "tie.json",
        r#"{"effects":[{"id":"hit","kind":"damage","amount":50}],"skills":[{"id":"hit","effect_id":"hit","target":"hostile","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false}]}"#,
    )
    .unwrap();
    f.simulation
        .advance_combat_tick(
            &equal_content,
            &[
                CombatRequest::use_skill(f.healer, f.enemy_one, "hit"),
                CombatRequest::use_skill(f.tank, f.enemy_one, "hit"),
            ],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(f.simulation.threat_target(f.enemy_one), Some(f.tank));
}

#[test]
fn threat_projection_keeps_current_target_distinct_from_basic_rank_and_hides_values() {
    let mut f = fixture(100, 500);
    tick!(
        f,
        &[
            CombatRequest::use_skill(f.enemy_one, f.tank, "hit"),
            CombatRequest::use_skill(f.tank, f.enemy_one, "hit"),
        ]
    );
    tick!(f, &[CombatRequest::use_skill(f.healer, f.tank, "heal")]);
    assert_eq!(f.simulation.threat_target(f.enemy_one), Some(f.tank));
    let untrained = f.simulation.perception_view(f.healer).unwrap();
    assert_eq!(
        untrained.entity(f.enemy_one).unwrap().attention_target(),
        Some(f.tank)
    );
    assert!(
        untrained
            .entity(f.enemy_one)
            .unwrap()
            .threat_ranks()
            .is_empty()
    );
    f.simulation
        .set_observation_tier(f.healer, PerceptionAxis::Threat, ObservationTier::Basic)
        .unwrap();

    let basic = f.simulation.perception_view(f.healer).unwrap();
    let enemy = basic.entity(f.enemy_one).unwrap();
    assert_eq!(enemy.attention_target(), Some(f.tank));
    assert_eq!(enemy.threat_ranks()[0].target(), f.healer);
    assert_eq!(enemy.threat_ranks()[0].threat(), None);
    assert_eq!(enemy.threat_ranks()[1].target(), f.tank);

    f.simulation
        .set_observation_tier(f.healer, PerceptionAxis::Threat, ObservationTier::Precise)
        .unwrap();
    let precise = f.simulation.perception_view(f.healer).unwrap();
    let enemy = precise.entity(f.enemy_one).unwrap();
    assert_eq!(enemy.attention_target(), Some(f.tank));
    assert_eq!(enemy.threat_ranks()[0].threat(), Some(109));
    assert_eq!(enemy.threat_ranks()[1].threat(), Some(100));

    f.simulation
        .advance_diagnostic_tick(&[healer_duty_core::DiagnosticCommand::Damage {
            target: f.healer,
            amount: 1_000,
        }])
        .unwrap();
    let after_ko = f.simulation.perception_view(f.healer).unwrap();
    assert!(!after_ko.entity(f.healer).unwrap().is_alive());
    assert!(
        after_ko
            .entity(f.enemy_one)
            .unwrap()
            .threat_ranks()
            .iter()
            .all(|rank| rank.target() != f.healer)
    );
}

#[test]
fn taunt_fade_clear_death_and_despawn_keep_tables_consistent() {
    let mut f = fixture(100, 100);
    tick!(
        f,
        &[
            CombatRequest::use_skill(f.enemy_one, f.tank, "hit"),
            CombatRequest::use_skill(f.tank, f.enemy_one, "hit"),
            CombatRequest::use_skill(f.healer, f.tank, "small_heal"),
        ]
    );
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 25);
    tick!(f, &[CombatRequest::use_skill(f.tank, f.enemy_one, "taunt")]);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.tank), 150);
    assert_eq!(f.simulation.threat_target(f.enemy_one), Some(f.tank));

    tick!(f, &[CombatRequest::use_skill(f.healer, f.healer, "fade")]);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 13);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_two, f.healer), 0);

    assert!(f.simulation.clear_engagement_pair(f.enemy_one, f.tank));
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.tank), 0);
    assert_eq!(f.simulation.threat_for_internal(f.tank, f.enemy_one), 0);
    assert!(f.simulation.clear_engagement(f.enemy_one));
    assert!(f.simulation.threat_table_internal(f.enemy_one).is_empty());

    tick!(f, &[CombatRequest::use_skill(f.enemy_two, f.tank, "hit")]);
    assert!(f.simulation.despawn_entity(f.enemy_two));
    assert!(f.simulation.threat_table_internal(f.tank).is_empty());
    assert_eq!(f.simulation.threat_target(f.tank), None);
}

#[test]
fn fade_to_zero_keeps_engagement_open_for_healing_until_explicit_clear() {
    let mut f = fixture(100, 200);
    let zero_fade_content = ContentPack::load_json(
        "threat-zero-fade.json",
        &CONTENT_JSON.replace("\"basis_points\":5000", "\"basis_points\":10000"),
    )
    .unwrap();
    tick!(f, &[CombatRequest::use_skill(f.enemy_one, f.tank, "hit")]);
    let fade = f
        .simulation
        .advance_combat_tick(
            &zero_fade_content,
            &[CombatRequest::use_skill(f.tank, f.tank, "fade")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(
        fade.internal_effects()
            .iter()
            .find_map(|event| match event {
                InternalEffectEvent::ThreatModified {
                    target, current, ..
                } if *target == f.enemy_one => Some(*current),
                _ => None,
            }),
        Some(0)
    );
    assert_eq!(f.simulation.threat_target(f.enemy_one), None);

    tick!(
        f,
        &[CombatRequest::use_skill(f.healer, f.tank, "small_heal")]
    );
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 25);
    assert_eq!(f.simulation.threat_target(f.enemy_one), Some(f.healer));

    assert!(f.simulation.clear_engagement_pair(f.enemy_one, f.tank));
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 25);
}

#[test]
fn one_point_heal_records_zero_threat_participation_in_existing_engagement() {
    let mut f = fixture(100, 200);
    let one_point_heal = ContentPack::load_json(
        "one-point-heal.json",
        r#"{"effects":[{"id":"heal_one","kind":"heal","amount":1}],"skills":[{"id":"heal_one","effect_id":"heal_one","target":"friendly","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false}]}"#,
    )
    .unwrap();
    tick!(f, &[CombatRequest::use_skill(f.enemy_one, f.tank, "hit")]);
    let result = f
        .simulation
        .advance_combat_tick(
            &one_point_heal,
            &[CombatRequest::use_skill(f.healer, f.tank, "heal_one")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert!(result.internal_effects().iter().any(|event| matches!(event,
        InternalEffectEvent::Heal { source, target, effective: 1, .. }
            if *source == f.healer && *target == f.tank
    )));
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 0);
    assert!(f.simulation.clear_engagement_pair(f.enemy_one, f.healer));
}

#[test]
fn periodic_effects_keep_original_actor_attribution_for_threat() {
    let mut f = fixture(100, 200);
    tick!(
        f,
        &[
            CombatRequest::use_skill(f.enemy_one, f.tank, "hit"),
            CombatRequest::use_skill(f.healer, f.tank, "hot"),
        ]
    );

    let hot = tick!(f, &[]);
    assert!(hot.iter().any(|event| matches!(event,
        InternalEffectEvent::Heal { source, status_id: Some(id), target, effective: 10, .. }
            if *source == f.healer && id == "regeneration" && *target == f.tank
    )));
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 5);

    tick!(f, &[CombatRequest::use_skill(f.healer, f.enemy_one, "dot")]);
    let dot = tick!(f, &[]);
    assert!(dot.iter().any(|event| matches!(event,
        InternalEffectEvent::Damage { source, status_id: Some(id), target, effective: 7, .. }
            if *source == f.healer && id == "poison" && *target == f.enemy_one
    )));
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 22);
}

#[test]
fn target_candidates_disappear_immediately_after_ko_and_runs_are_deterministic() {
    fn scenario() -> (
        Vec<InternalEffectEvent>,
        Vec<(EntityId, u64)>,
        Option<EntityId>,
    ) {
        let mut f = fixture(100, 100);
        let events = tick!(f, &[CombatRequest::use_skill(f.enemy_one, f.tank, "hit")]);
        // A lethal training operation exercises the same damage/threat cleanup path.
        let lethal_content = ContentPack::load_json(
            "lethal.json",
            r#"{"effects":[{"id":"hit","kind":"damage","amount":99}],"skills":[{"id":"hit","effect_id":"hit","target":"hostile","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false}]}"#,
        )
        .unwrap();
        let result = f
            .simulation
            .advance_combat_tick(
                &lethal_content,
                &[CombatRequest::use_skill(f.enemy_one, f.tank, "hit")],
                &LineOfSightResults::new(),
            )
            .unwrap();
        let all_events = events
            .into_iter()
            .chain(result.internal_effects().iter().cloned())
            .collect();
        (
            all_events,
            f.simulation.threat_table_internal(f.enemy_one),
            f.simulation.threat_target(f.enemy_one),
        )
    }

    let first = scenario();
    let second = scenario();
    assert_eq!(first, second);
    assert!(first.1.is_empty());
    assert_eq!(first.2, None);
}

#[test]
fn taunt_on_an_empty_engagement_starts_at_its_configured_margin() {
    let mut f = fixture(100, 100);
    // Threat modification is routed through validated effects; an empty table uses a zero maximum.
    tick!(f, &[CombatRequest::use_skill(f.tank, f.enemy_one, "taunt")]);
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.tank), 50);
}

#[test]
fn taunt_success_forces_selected_target_even_below_hysteresis_threshold() {
    let content = ContentPack::load_json("threat-test.json", CONTENT_JSON).unwrap();
    let mut simulation = Simulation::new();
    let spawn = |simulation: &mut Simulation, faction| {
        simulation
            .spawn_entity_with_state(
                Health::new(u32::MAX, u32::MAX),
                Mana::default(),
                faction,
                WorldPosition::ZERO,
            )
            .unwrap()
    };
    let current = spawn(&mut simulation, Faction::Ally);
    let challenger = spawn(&mut simulation, Faction::Ally);
    let taunter = spawn(&mut simulation, Faction::Ally);
    let enemy = spawn(&mut simulation, Faction::Enemy);
    let los = LineOfSightResults::new();
    let train_damage = |simulation: &mut Simulation, source, amount| {
        simulation
            .advance_combat_tick_with_training(
                &content,
                &[],
                &[],
                &[TrainingCommand::Damage {
                    source,
                    target: enemy,
                    amount,
                }],
                &los,
            )
            .unwrap();
    };

    train_damage(&mut simulation, current, 1_000);
    assert_eq!(simulation.threat_target(enemy), Some(current));
    train_damage(&mut simulation, challenger, 1_040);
    assert_eq!(
        simulation.threat_target(enemy),
        Some(current),
        "1041 threat remains below the current target's 110% switch threshold"
    );

    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(taunter, enemy, "taunt")],
            &los,
        )
        .unwrap();

    assert_eq!(simulation.threat_for_internal(enemy, taunter), 1_091);
    assert_eq!(
        simulation.threat_target(enemy),
        Some(taunter),
        "a successful taunt must force one immediate target change"
    );
}

#[test]
fn malformed_entity_handles_are_not_candidates() {
    let f = fixture(100, 100);
    assert_eq!(f.simulation.threat_target(EntityId::from_raw(999)), None);
}

#[test]
fn debug_status_command_uses_the_same_periodic_effect_and_threat_path() {
    let mut f = fixture(100, 200);
    f.simulation
        .advance_combat_tick_with_training(
            &f.content,
            &[CombatRequest::use_skill(f.enemy_one, f.tank, "hit")],
            &[],
            &[TrainingCommand::ApplyStatus {
                source: f.healer,
                target: f.tank,
                status_id: "regeneration".to_owned(),
            }],
            &LineOfSightResults::new(),
        )
        .unwrap();
    let pulse = advance(&mut f, &[]);
    assert!(pulse.iter().any(|event| matches!(event,
        InternalEffectEvent::Heal { source, status_id: Some(id), target, .. }
            if *source == f.healer && id == "regeneration" && *target == f.tank
    )));
    assert_eq!(f.simulation.threat_for_internal(f.enemy_one, f.healer), 5);
}

#[test]
fn fully_absorbed_damage_starts_engagement_but_adds_no_hp_damage_threat() {
    let content = ContentPack::load_json(
        "shield-threat.json",
        r#"
        {
          "effects": [
            {"id":"ward_effect", "kind":"apply_status", "status_id":"ward"},
            {"id":"hit_effect", "kind":"damage", "amount":99}
          ],
          "statuses": [
            {"id":"ward", "classification":"beneficial", "duration_ticks":100, "dispellable":true, "stacking":"refresh", "modifiers":[{"kind":"shield", "amount":200}]}
          ],
          "skills": [
            {"id":"ward", "effect_id":"ward_effect", "target":"self_only", "range_m":1, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
            {"id":"hit", "effect_id":"hit_effect", "target":"hostile", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false}
          ]
        }
        "#,
    )
    .unwrap();
    let mut simulation = Simulation::new();
    let attacker = simulation
        .spawn_entity_with_state(
            Health::default(),
            Mana::default(),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::default(),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::ZERO,
        )
        .unwrap();

    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(enemy, enemy, "ward")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert_eq!(simulation.threat_for_internal(enemy, attacker), 0);

    let result = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(attacker, enemy, "hit")],
            &LineOfSightResults::new(),
        )
        .unwrap();
    assert!(result.internal_effects().iter().any(|event| matches!(event,
        InternalEffectEvent::Damage { source, target, absorbed: 99, effective: 0, .. }
            if *source == attacker && *target == enemy
    )));
    assert_eq!(simulation.threat_for_internal(enemy, attacker), 1);
}
