use healer_duty_core::{
    CombatEvent, CombatRequest, ContentPack, Faction, Health, InternalEffectEvent,
    LineOfSightResults, Mana, ObservationTier, PerceptionAxis, Simulation, WorldPosition,
};

const EFFECTS: &str = r#"[
  {"id":"apply_hot","kind":"apply_status","status_id":"regeneration"},
  {"id":"apply_dot","kind":"apply_status","status_id":"poison"},
  {"id":"apply_stack","kind":"apply_status","status_id":"stacking_poison"},
  {"id":"apply_a_shell","kind":"apply_status","status_id":"a_shell"},
  {"id":"apply_b_shell","kind":"apply_status","status_id":"b_shell"},
  {"id":"apply_guard","kind":"apply_status","status_id":"guard"},
  {"id":"apply_blessing","kind":"apply_status","status_id":"blessing"},
  {"id":"apply_wound","kind":"apply_status","status_id":"wound"},
  {"id":"apply_harm_a","kind":"apply_status","status_id":"harm_a"},
  {"id":"apply_harm_b","kind":"apply_status","status_id":"harm_b"},
  {"id":"apply_locked","kind":"apply_status","status_id":"locked_harm"},
  {"id":"apply_aid","kind":"apply_status","status_id":"aid"},
  {"id":"apply_kill_dot","kind":"apply_status","status_id":"kill_dot"},
  {"id":"cleanse_one","kind":"cleanse","maximum_count":1},
  {"id":"remove_aid","kind":"remove_status","status_id":"aid"},
  {"id":"restore_mana","kind":"restore_resource","resource":"mp","amount":30},
  {"id":"restore_large","kind":"restore_resource","resource":"mp","amount":1000},
  {"id":"heal_fifty","kind":"heal","amount":50},
  {"id":"damage_forty","kind":"damage","amount":40},
  {"id":"fatal_damage","kind":"damage","amount":100},
  {"id":"slow_heal_effect","kind":"heal","amount":10}
]"#;

const STATUSES: &str = r#"[
  {"id":"regeneration","classification":"beneficial","duration_ticks":3,"period_ticks":2,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"hot","amount":5}]},
  {"id":"poison","classification":"harmful","duration_ticks":3,"period_ticks":2,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"dot","amount":6}]},
  {"id":"stacking_poison","classification":"harmful","duration_ticks":5,"period_ticks":1,"dispellable":true,"stacking":"stack","maximum_stacks":2,"modifiers":[{"kind":"dot","amount":4}]},
  {"id":"a_shell","classification":"beneficial","duration_ticks":10,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"shield","amount":20}]},
  {"id":"b_shell","classification":"beneficial","duration_ticks":10,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"shield","amount":50}]},
  {"id":"guard","classification":"beneficial","duration_ticks":10,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"damage_reduction","basis_points":2500}]},
  {"id":"blessing","classification":"beneficial","duration_ticks":10,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"damage_bonus","basis_points":5000}]},
  {"id":"wound","classification":"harmful","duration_ticks":10,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"healing_received_reduction","basis_points":5000}]},
  {"id":"harm_a","classification":"harmful","duration_ticks":10,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"damage_reduction","basis_points":100}]},
  {"id":"harm_b","classification":"harmful","duration_ticks":10,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"damage_reduction","basis_points":200}]},
  {"id":"locked_harm","classification":"harmful","duration_ticks":10,"dispellable":false,"stacking":"refresh","modifiers":[{"kind":"damage_reduction","basis_points":300}]},
  {"id":"aid","classification":"beneficial","duration_ticks":10,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"shield","amount":10}]},
  {"id":"kill_dot","classification":"harmful","duration_ticks":10,"period_ticks":1,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"dot","amount":200}]}
]"#;

fn skill(id: &str, effect: &str, target: &str, cast_ticks: u32) -> String {
    format!(
        r#"{{"id":"{id}","effect_id":"{effect}","target":"{target}","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":{cast_ticks},"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false}}"#
    )
}

fn content() -> ContentPack {
    let skills = [
        skill("hot", "apply_hot", "friendly", 0),
        skill("dot", "apply_dot", "hostile", 0),
        skill("stack", "apply_stack", "hostile", 0),
        skill("a_shell", "apply_a_shell", "friendly", 0),
        skill("b_shell", "apply_b_shell", "friendly", 0),
        skill("guard", "apply_guard", "friendly", 0),
        skill("blessing", "apply_blessing", "friendly", 0),
        skill("wound", "apply_wound", "hostile", 0),
        skill("harm_a", "apply_harm_a", "hostile", 0),
        skill("harm_b", "apply_harm_b", "hostile", 0),
        skill("locked", "apply_locked", "hostile", 0),
        skill("aid", "apply_aid", "friendly", 0),
        skill("kill_dot", "apply_kill_dot", "hostile", 0),
        skill("cleanse", "cleanse_one", "friendly", 0),
        skill("remove_aid", "remove_aid", "friendly", 0),
        skill("restore", "restore_mana", "self_only", 0),
        skill("restore_large", "restore_large", "self_only", 0),
        skill("heal", "heal_fifty", "friendly", 0),
        skill("damage", "damage_forty", "hostile", 0),
        skill("fatal", "fatal_damage", "hostile", 0),
        skill("slow_heal", "slow_heal_effect", "friendly", 4),
    ]
    .join(",");
    ContentPack::load_json(
        "status-tests.json",
        &format!(r#"{{"effects":{EFFECTS},"statuses":{STATUSES},"skills":[{skills}]}}"#),
    )
    .unwrap()
}

fn spawn(
    simulation: &mut Simulation,
    faction: Faction,
    hp: u32,
    mp: u32,
) -> healer_duty_core::EntityId {
    simulation
        .spawn_entity_with_state(
            Health::new(hp, 100),
            Mana::new(mp, 100),
            faction,
            WorldPosition::ZERO,
        )
        .unwrap()
}

fn advance(
    simulation: &mut Simulation,
    content: &ContentPack,
    requests: &[CombatRequest],
) -> healer_duty_core::TickResult {
    simulation
        .advance_combat_tick(content, requests, &LineOfSightResults::new())
        .unwrap()
}

fn hp(simulation: &Simulation, entity: healer_duty_core::EntityId) -> u32 {
    simulation.world().entity(entity).unwrap().current_hp()
}

#[test]
fn hot_and_dot_start_on_next_period_and_stop_at_expiry() {
    let content = content();
    let mut simulation = Simulation::new();
    let caster = spawn(&mut simulation, Faction::Ally, 100, 100);
    let ally = spawn(&mut simulation, Faction::Ally, 20, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100);

    advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(caster, ally, "hot"),
            CombatRequest::use_skill(caster, enemy, "dot"),
        ],
    );
    advance(&mut simulation, &content, &[]);
    assert_eq!(hp(&simulation, ally), 20);
    assert_eq!(hp(&simulation, enemy), 100);

    let pulse = advance(&mut simulation, &content, &[]);
    assert_eq!(hp(&simulation, ally), 25);
    assert_eq!(hp(&simulation, enemy), 94);
    assert!(pulse.internal_effects().iter().any(|event| matches!(
        event,
        InternalEffectEvent::Heal { source, target, status_id: Some(id), effective: 5, .. }
            if *source == caster && *target == ally && id == "regeneration"
    )));
    assert!(pulse.internal_effects().iter().any(|event| matches!(
        event,
        InternalEffectEvent::Damage { source, target, status_id: Some(id), requested: 6, effective: 6, .. }
            if *source == caster && *target == enemy && id == "poison"
    )));

    advance(&mut simulation, &content, &[]);
    assert_eq!(hp(&simulation, ally), 25);
    assert_eq!(hp(&simulation, enemy), 94);
    advance(&mut simulation, &content, &[]);
    assert_eq!(
        simulation
            .perception_view(ally)
            .unwrap()
            .self_statuses()
            .len(),
        0
    );
}

#[test]
fn basic_status_projection_merges_same_id_from_multiple_sources_and_precise_restores_details() {
    let content = content();
    let mut simulation = Simulation::new_practice();
    let observer = spawn(&mut simulation, Faction::Ally, 100, 100);
    let first_source = spawn(&mut simulation, Faction::Ally, 100, 100);
    let second_source = spawn(&mut simulation, Faction::Ally, 100, 100);
    let target = spawn(&mut simulation, Faction::Ally, 100, 100);
    advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(first_source, target, "hot"),
            CombatRequest::use_skill(second_source, target, "hot"),
        ],
    );

    simulation
        .set_observation_tier(observer, PerceptionAxis::Statuses, ObservationTier::Basic)
        .unwrap();
    let basic = simulation.perception_view(observer).unwrap();
    let statuses = basic.entity(target).unwrap().statuses();
    assert!(basic.entity(target).unwrap().has_statuses());
    assert_eq!(statuses.len(), 1);
    assert_eq!(statuses[0].id(), "regeneration");
    assert_eq!(statuses[0].display_name(), "regeneration");
    assert_eq!(statuses[0].remaining_ticks(), None);
    assert_eq!(statuses[0].stacks(), None);
    assert_eq!(statuses[0].remaining_shield(), None);

    simulation
        .set_observation_tier(observer, PerceptionAxis::Statuses, ObservationTier::Precise)
        .unwrap();
    let precise = simulation.perception_view(observer).unwrap();
    let statuses = precise.entity(target).unwrap().statuses();
    assert_eq!(statuses.len(), 2);
    assert!(
        statuses
            .iter()
            .all(|status| status.remaining_ticks() == Some(3))
    );
}

#[test]
fn refresh_resets_the_period_schedule_without_adding_a_second_pulse() {
    let content = content();
    let mut simulation = Simulation::new();
    let caster = spawn(&mut simulation, Faction::Ally, 100, 100);
    let target = spawn(&mut simulation, Faction::Ally, 20, 100);

    advance(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(caster, target, "hot")],
    );
    advance(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(caster, target, "hot")],
    );
    advance(&mut simulation, &content, &[]);
    assert_eq!(hp(&simulation, target), 20);
    advance(&mut simulation, &content, &[]);
    assert_eq!(hp(&simulation, target), 25);
}

#[test]
fn stacking_caps_at_definition_limit_and_scales_periodic_amount() {
    let content = content();
    let mut simulation = Simulation::new();
    let caster = spawn(&mut simulation, Faction::Ally, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100);

    advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(caster, enemy, "stack"),
            CombatRequest::use_skill(caster, enemy, "stack"),
            CombatRequest::use_skill(caster, enemy, "stack"),
        ],
    );
    let view = simulation.perception_view(enemy).unwrap();
    assert_eq!(view.self_statuses()[0].stacks(), 2);
    advance(&mut simulation, &content, &[]);
    assert_eq!(hp(&simulation, enemy), 92);
}

#[test]
fn damage_bonus_reduction_and_stable_shield_absorption_precede_hp_damage() {
    let content = content();
    let mut simulation = Simulation::new();
    let attacker = spawn(&mut simulation, Faction::Ally, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100);
    let enemy_support = spawn(&mut simulation, Faction::Enemy, 100, 100);

    advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(attacker, attacker, "blessing"),
            CombatRequest::use_skill(enemy, enemy, "guard"),
            CombatRequest::use_skill(enemy_support, enemy, "b_shell"),
            CombatRequest::use_skill(enemy_support, enemy, "a_shell"),
        ],
    );
    let result = advance(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(attacker, enemy, "damage")],
    );

    assert_eq!(hp(&simulation, enemy), 100);
    let damage = result
        .internal_effects()
        .iter()
        .find_map(|event| match event {
            InternalEffectEvent::Damage {
                source,
                target,
                requested,
                modified,
                absorbed,
                effective,
                ..
            } if *source == attacker && *target == enemy => {
                Some((*requested, *modified, *absorbed, *effective))
            }
            _ => None,
        });
    assert_eq!(damage, Some((40, 45, 45, 0)));
    let view = simulation.perception_view(enemy).unwrap();
    let shield = view
        .self_statuses()
        .iter()
        .find(|status| status.id() == "b_shell")
        .unwrap();
    assert_eq!(shield.remaining_shield(), Some(25));
}

#[test]
fn healing_reduction_and_overheal_report_distinct_amounts() {
    let content = content();
    let mut simulation = Simulation::new();
    let healer = spawn(&mut simulation, Faction::Ally, 100, 100);
    let ally = spawn(&mut simulation, Faction::Ally, 80, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100);

    advance(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(enemy, ally, "wound")],
    );
    let result = advance(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(healer, ally, "heal")],
    );

    assert_eq!(hp(&simulation, ally), 100);
    assert!(result.internal_effects().iter().any(|event| matches!(
        event,
        InternalEffectEvent::Heal { source, target, requested: 50, modified: 25, effective: 20, overheal: 5, .. }
            if *source == healer && *target == ally
    )));
}

#[test]
fn cleanse_removes_one_harmful_dispellable_status_in_id_order() {
    let content = content();
    let mut simulation = Simulation::new();
    let healer = spawn(&mut simulation, Faction::Ally, 100, 100);
    let ally = spawn(&mut simulation, Faction::Ally, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100);

    advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(enemy, ally, "harm_b"),
            CombatRequest::use_skill(enemy, ally, "locked"),
            CombatRequest::use_skill(enemy, ally, "harm_a"),
            CombatRequest::use_skill(healer, ally, "aid"),
        ],
    );
    advance(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(healer, ally, "cleanse")],
    );

    let view = simulation.perception_view(ally).unwrap();
    let ids: Vec<_> = view
        .self_statuses()
        .iter()
        .map(|status| status.id())
        .collect();
    assert!(!ids.contains(&"harm_a"));
    assert!(ids.contains(&"harm_b"));
    assert!(ids.contains(&"locked_harm"));
    assert!(ids.contains(&"aid"));
}

#[test]
fn mana_restoration_clamps_to_maximum_and_records_effective_amount() {
    let content = content();
    let mut simulation = Simulation::new();
    let actor = spawn(&mut simulation, Faction::Ally, 100, 90);

    let result = advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(actor, actor, "restore"),
            CombatRequest::use_skill(actor, actor, "restore_large"),
        ],
    );

    let view = simulation.perception_view(actor).unwrap();
    assert_eq!(
        view.entity(actor).unwrap().mana().unwrap().current_mp(),
        100
    );
    assert!(result.internal_effects().iter().any(|event| matches!(
        event,
        InternalEffectEvent::ManaRestored { source, target, requested: 30, effective: 10, .. }
            if *source == actor && *target == actor
    )));
    assert!(result.internal_effects().iter().any(|event| matches!(
        event,
        InternalEffectEvent::ManaRestored {
            requested: 1000,
            effective: 0,
            ..
        }
    )));
}

#[test]
fn ko_removes_statuses_owned_by_or_sourced_from_the_dead_actor() {
    let content = content();
    let mut simulation = Simulation::new();
    let actor = spawn(&mut simulation, Faction::Ally, 100, 100);
    let ally = spawn(&mut simulation, Faction::Ally, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100);

    advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(enemy, actor, "dot"),
            CombatRequest::use_skill(actor, ally, "hot"),
        ],
    );
    simulation
        .advance_combat_tick_with_diagnostics(
            &content,
            &[],
            &[healer_duty_core::DiagnosticCommand::Damage {
                target: actor,
                amount: 100,
            }],
            &LineOfSightResults::new(),
        )
        .unwrap();

    assert!(
        simulation
            .perception_view(actor)
            .unwrap()
            .self_statuses()
            .is_empty()
    );
    assert!(
        simulation
            .perception_view(ally)
            .unwrap()
            .self_statuses()
            .is_empty()
    );
}

#[test]
fn a_status_tick_ko_cancels_an_actor_cast_during_the_same_tick() {
    let content = content();
    let mut simulation = Simulation::new();
    let actor = spawn(&mut simulation, Faction::Ally, 100, 100);
    let ally = spawn(&mut simulation, Faction::Ally, 50, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100);

    advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(actor, ally, "slow_heal"),
            CombatRequest::use_skill(enemy, actor, "kill_dot"),
        ],
    );
    let result = advance(&mut simulation, &content, &[]);

    assert_eq!(hp(&simulation, actor), 0);
    assert!(result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled { actor: cancelled, reason: healer_duty_core::CastCancelReason::ActorDead, .. }
            if *cancelled == actor
    )));
    assert!(simulation.combat_status(actor).unwrap().cast().is_none());
}

#[test]
fn a_same_tick_damage_effect_ko_cancels_an_in_progress_cast_by_tick_end() {
    let content = content();
    let mut simulation = Simulation::new();
    let actor = spawn(&mut simulation, Faction::Ally, 100, 100);
    let ally = spawn(&mut simulation, Faction::Ally, 50, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100);

    let result = advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(actor, ally, "slow_heal"),
            CombatRequest::use_skill(enemy, actor, "fatal"),
        ],
    );

    assert_eq!(hp(&simulation, actor), 0);
    assert!(result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled { actor: cancelled, reason: healer_duty_core::CastCancelReason::ActorDead, .. }
            if *cancelled == actor
    )));
    assert!(simulation.combat_status(actor).unwrap().cast().is_none());
}

#[test]
fn remove_status_removes_the_named_dispellable_status_for_all_sources() {
    let content = content();
    let mut simulation = Simulation::new();
    let healer = spawn(&mut simulation, Faction::Ally, 100, 100);
    let ally = spawn(&mut simulation, Faction::Ally, 100, 100);

    advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(healer, ally, "aid"),
            CombatRequest::use_skill(healer, ally, "aid"),
        ],
    );
    advance(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(healer, ally, "remove_aid")],
    );

    assert!(
        simulation
            .perception_view(ally)
            .unwrap()
            .self_statuses()
            .is_empty()
    );
}

#[test]
fn direct_status_effects_apply_in_the_same_tick() {
    let content = content();
    let mut simulation = Simulation::new();
    let buffer = spawn(&mut simulation, Faction::Ally, 100, 100);
    let attacker = spawn(&mut simulation, Faction::Ally, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100);

    let result = advance(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(buffer, attacker, "blessing"),
            CombatRequest::use_skill(buffer, attacker, "a_shell"),
            CombatRequest::use_skill(buffer, attacker, "guard"),
            CombatRequest::use_skill(attacker, enemy, "damage"),
            CombatRequest::use_skill(enemy, attacker, "damage"),
        ],
    );

    assert!(result.internal_effects().iter().any(|event| matches!(
        event,
        InternalEffectEvent::Damage {
            source,
            target,
            requested: 40,
            modified: 60,
            effective: 60,
            ..
        } if *source == attacker && *target == enemy
    )));
    assert!(result.internal_effects().iter().any(|event| matches!(
        event,
        InternalEffectEvent::Damage {
            source,
            target,
            requested: 40,
            modified: 30,
            absorbed: 20,
            effective: 10,
            ..
        } if *source == enemy && *target == attacker
    )));
}
