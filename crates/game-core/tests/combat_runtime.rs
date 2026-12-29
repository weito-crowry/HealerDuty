use healer_duty_core::{
    CastCancelReason, CombatEvent, CombatRejectionReason, CombatRequest, ContentPack,
    DiagnosticCommand, EntityId, Faction, FieldActorIdentity, FieldActorKind, Health, LineOfSight,
    LineOfSightResults, Mana, Simulation, SimulationEvent, WorldPosition,
    formulas::pre_renewal::{effective_combat_stats, effective_matk_status_range},
};

struct Fixture {
    simulation: Simulation,
    content: ContentPack,
    player: EntityId,
    ally: EntityId,
    enemy: EntityId,
}

fn fixture(player_mp: u32, ally_hp: u32) -> Fixture {
    let mut simulation = Simulation::new_practice();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(player_mp, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let ally = simulation
        .spawn_entity_with_state(
            Health::new(ally_hp, 100),
            Mana::new(20, 50),
            Faction::Ally,
            WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(50, 50),
            Faction::Enemy,
            WorldPosition::try_new(6.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    Fixture {
        simulation,
        content: ContentPack::embedded_demo().unwrap(),
        player,
        ally,
        enemy,
    }
}

fn clear_pairs(fixture: &Fixture) -> LineOfSightResults {
    let entities = fixture.simulation.world().entities();
    let mut results = LineOfSightResults::new();
    for source in &entities {
        for target in &entities {
            if source.id() != target.id() {
                results.clear(source.id(), target.id());
            }
        }
    }
    results
}

macro_rules! combat_tick {
    ($fixture:ident, $requests:expr, $los:expr) => {{
        let requests = $requests;
        $fixture
            .simulation
            .advance_combat_tick(&$fixture.content, requests, $los)
            .unwrap()
    }};
}

fn hp(fixture: &Fixture, id: EntityId) -> u32 {
    fixture.simulation.world().entity(id).unwrap().current_hp()
}

#[test]
fn combat_uses_twenty_hz_and_quick_heal_resolves_on_the_request_tick() {
    assert_eq!(healer_duty_core::COMBAT_TICK_HZ, 20);
    assert_eq!(healer_duty_core::COMBAT_TICK_MILLISECONDS, 50);
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);
    let result = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "quick_heal")],
        &los
    );

    assert_eq!(result.snapshot().tick(), 1);
    assert_eq!(hp(&f, f.ally), 65);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        88
    );
    assert!(result.combat_events().iter().any(|event| matches!(event, CombatEvent::CastCompleted { skill_id, .. } if skill_id == "quick_heal")));
}

#[test]
fn delayed_magic_bolt_resolves_at_start_tick_plus_duration_and_spends_mp_only_on_success() {
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);
    let start = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.enemy, "magic_bolt")],
        &los
    );
    assert_eq!(hp(&f, f.enemy), 100);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        100
    );
    assert_eq!(
        f.simulation
            .combat_status(f.player)
            .unwrap()
            .cast()
            .unwrap()
            .completes_at_tick(),
        21
    );
    assert!(start.combat_rejections().is_empty());

    for _ in 0..19 {
        combat_tick!(f, &[], &los);
    }
    assert_eq!(f.simulation.tick(), 20);
    assert_eq!(hp(&f, f.enemy), 100);
    let finish = combat_tick!(f, &[], &los);
    assert_eq!(f.simulation.tick(), 21);
    assert!(hp(&f, f.enemy) < 100);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        95
    );
    assert!(finish.combat_events().iter().any(|event| matches!(event, CombatEvent::CastCompleted { skill_id, .. } if skill_id == "magic_bolt")));
}

#[test]
fn resurrection_can_start_only_on_a_friendly_knocked_out_target() {
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);

    let alive_target = f
        .simulation
        .advance_combat_tick(
            &f.content,
            &[CombatRequest::use_skill(f.player, f.ally, "resurrection")],
            &los,
        )
        .unwrap();
    assert_eq!(
        format!("{:?}", alive_target.combat_rejections()[0].reason()),
        "TargetNotKnockedOut"
    );
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        100
    );
    assert!(
        f.simulation
            .combat_status(f.player)
            .unwrap()
            .cast()
            .is_none()
    );

    f.simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: f.ally,
            amount: 100,
        }])
        .unwrap();
    let started = f
        .simulation
        .advance_combat_tick(
            &f.content,
            &[CombatRequest::use_skill(f.player, f.ally, "resurrection")],
            &los,
        )
        .unwrap();
    assert!(started.combat_rejections().is_empty());
    assert_eq!(
        f.simulation
            .combat_status(f.player)
            .unwrap()
            .cast()
            .unwrap()
            .completes_at_tick(),
        f.simulation.tick() + 60
    );
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        100
    );
}

#[test]
fn resurrection_rejects_hostile_ko_targets_and_ko_casters() {
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);
    f.simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: f.enemy,
            amount: 100,
        }])
        .unwrap();

    let hostile = f
        .simulation
        .advance_combat_tick(
            &f.content,
            &[CombatRequest::use_skill(f.player, f.enemy, "resurrection")],
            &los,
        )
        .unwrap();
    assert_eq!(
        hostile.combat_rejections()[0].reason(),
        CombatRejectionReason::InvalidTarget
    );

    f.simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: f.player,
            amount: 100,
        }])
        .unwrap();
    let self_revive = f
        .simulation
        .advance_combat_tick(
            &f.content,
            &[CombatRequest::use_skill(f.player, f.player, "resurrection")],
            &los,
        )
        .unwrap();
    assert_eq!(
        self_revive.combat_rejections()[0].reason(),
        CombatRejectionReason::ActorDead
    );
}

#[test]
fn ordinary_healing_cannot_revive_a_knocked_out_entity() {
    let mut f = fixture(100, 50);
    f.simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: f.ally,
            amount: 100,
        }])
        .unwrap();

    let result = f
        .simulation
        .advance_combat_tick(
            &f.content,
            &[CombatRequest::use_skill(f.player, f.ally, "quick_heal")],
            &clear_pairs(&f),
        )
        .unwrap();

    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::TargetDead
    );
    assert_eq!(hp(&f, f.ally), 0);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        100
    );
}

#[test]
fn resurrection_completes_with_floored_hp_and_mp_percentages() {
    let mut f = fixture(100, 0);
    let los = clear_pairs(&f);
    let started = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "resurrection")],
        &los
    );
    assert!(started.combat_rejections().is_empty());

    for _ in 0..60 {
        combat_tick!(f, &[], &los);
    }

    assert_eq!(hp(&f, f.ally), 30);
    assert_eq!(
        f.simulation
            .world()
            .entity(f.ally)
            .unwrap()
            .mana()
            .current_mp(),
        5
    );
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        70
    );
}

#[test]
fn resurrection_refuses_an_entity_with_zero_maximum_hp() {
    let mut f = fixture(100, 50);
    let no_health = f
        .simulation
        .spawn_entity_with_state(
            Health::new(0, 0),
            Mana::new(0, 0),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let result = f
        .simulation
        .advance_combat_tick(
            &f.content,
            &[CombatRequest::use_skill(
                f.player,
                no_health,
                "resurrection",
            )],
            &clear_pairs(&f),
        )
        .unwrap();

    assert_eq!(
        format!("{:?}", result.combat_rejections()[0].reason()),
        "TargetCannotBeRevived"
    );
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        100
    );
}

#[test]
fn competing_resurrection_casts_charge_only_the_first_success_and_keep_old_cooldowns() {
    let mut f = fixture(100, 0);
    let second_caster = f
        .simulation
        .spawn_entity_with_state(
            Health::default(),
            Mana::default(),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let los = clear_pairs(&f);
    let started = f
        .simulation
        .advance_combat_tick(
            &f.content,
            &[
                CombatRequest::use_skill(f.player, f.ally, "resurrection"),
                CombatRequest::use_skill(second_caster, f.ally, "resurrection"),
            ],
            &los,
        )
        .unwrap();
    assert!(started.combat_rejections().is_empty());

    let mut completion = started;
    for _ in 0..60 {
        completion = f
            .simulation
            .advance_combat_tick(&f.content, &[], &los)
            .unwrap();
    }
    assert_eq!(hp(&f, f.ally), 30);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        70
    );
    assert_eq!(
        f.simulation
            .combat_status(second_caster)
            .unwrap()
            .current_mp(),
        100
    );
    assert!(completion.combat_rejections().is_empty());
    assert!(completion.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            actor,
            reason: CastCancelReason::InvalidAtCompletion(CombatRejectionReason::TargetNotKnockedOut),
            ..
        } if *actor == second_caster
    )));
    assert!(
        f.simulation
            .combat_status(f.player)
            .unwrap()
            .cooldown_remaining_ticks("resurrection")
            > 0
    );
    assert_eq!(
        f.simulation
            .combat_status(second_caster)
            .unwrap()
            .cooldown_remaining_ticks("resurrection"),
        0
    );

    f.simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: f.player,
            amount: 100,
        }])
        .unwrap();
    let revived_player = f
        .simulation
        .advance_combat_tick(
            &f.content,
            &[CombatRequest::use_skill(
                second_caster,
                f.player,
                "resurrection",
            )],
            &los,
        )
        .unwrap();
    assert!(revived_player.combat_rejections().is_empty());
    for _ in 0..60 {
        f.simulation
            .advance_combat_tick(&f.content, &[], &los)
            .unwrap();
    }
    assert_eq!(hp(&f, f.player), 30);
    assert!(
        f.simulation
            .combat_status(f.player)
            .unwrap()
            .cooldown_remaining_ticks("resurrection")
            > 0
    );
}

#[test]
fn knockout_then_same_tick_revive_cleans_old_status_threat_and_cast_once() {
    use healer_duty_core::InternalEffectEvent;

    let content = ContentPack::load_json(
        "same-tick-revive.json",
        r#"
        {
          "effects": [
            {"id":"fatal_damage", "kind":"damage", "amount":100},
            {"id":"revive", "kind":"revive", "hp_percent":30, "mp_percent":10},
            {"id":"small_heal", "kind":"heal", "amount":10},
            {"id":"poison_apply", "kind":"apply_status", "status_id":"poison"},
            {"id":"apply_ward", "kind":"apply_status", "status_id":"ward"},
            {"id":"small_hit", "kind":"damage", "amount":1}
          ],
          "statuses": [
            {"id":"poison", "classification":"harmful", "duration_ticks":20, "period_ticks":1, "dispellable":true, "stacking":"refresh", "modifiers":[{"kind":"dot", "amount":7}]}
            ,{"id":"ward", "classification":"beneficial", "duration_ticks":20, "dispellable":true, "stacking":"refresh", "modifiers":[{"kind":"shield", "amount":10}]}
          ],
          "skills": [
            {"id":"fatal", "effect_id":"fatal_damage", "target":"hostile", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
            {"id":"revive", "effect_ids":["small_heal", "revive", "apply_ward"], "target":"friendly_knocked_out", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
            {"id":"slow_heal", "effect_id":"small_heal", "target":"friendly", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":5, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":true},
            {"id":"apply_poison", "effect_id":"poison_apply", "target":"friendly", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false},
            {"id":"small_hit", "effect_id":"small_hit", "target":"hostile", "range_m":12, "requires_line_of_sight":false, "mana_cost":0, "cast_ticks":0, "cooldown_ticks":0, "gcd_ticks":0, "recovery_ticks":0, "interrupt_on_movement":false}
          ]
        }
        "#,
    ).unwrap();
    let mut simulation = Simulation::new();
    let healer = simulation
        .spawn_entity_with_state(
            Health::default(),
            Mana::default(),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let target = simulation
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
    let los = LineOfSightResults::new();
    let started_cast = simulation
        .advance_combat_tick(
            &content,
            &[
                CombatRequest::use_skill(target, enemy, "small_hit"),
                CombatRequest::use_skill(target, healer, "slow_heal"),
                CombatRequest::use_skill(healer, target, "apply_poison"),
            ],
            &los,
        )
        .unwrap();
    assert!(
        started_cast.combat_events().iter().any(
            |event| matches!(event, CombatEvent::CastStarted { actor, .. } if *actor == target)
        )
    );
    assert!(simulation.threat_for_internal(target, enemy) > 0);
    assert_eq!(
        simulation
            .perception_view(target)
            .unwrap()
            .self_statuses()
            .len(),
        1
    );

    let same_tick = simulation
        .advance_combat_tick(
            &content,
            &[
                CombatRequest::use_skill(enemy, target, "fatal"),
                CombatRequest::use_skill(healer, target, "revive"),
            ],
            &los,
        )
        .unwrap();

    assert_eq!(simulation.world().entity(target).unwrap().current_hp(), 30);
    assert!(simulation.combat_status(target).unwrap().cast().is_none());
    let revived_view = simulation.perception_view(target).unwrap();
    let revived_statuses = revived_view.self_statuses();
    assert_eq!(revived_statuses.len(), 1);
    assert_eq!(revived_statuses[0].id(), "ward");
    assert!(simulation.threat_table_internal(target).is_empty());
    assert_eq!(simulation.threat_for_internal(enemy, target), 0);
    assert_eq!(
        same_tick
            .combat_events()
            .iter()
            .filter(|event| matches!(event, CombatEvent::KnockedOut { actor } if *actor == target))
            .count(),
        1
    );
    assert_eq!(same_tick.combat_events().iter().filter(|event| matches!(event, CombatEvent::Revived { source, target: revived } if *source == healer && *revived == target)).count(), 1);
    assert!(same_tick.combat_events().iter().any(|event| matches!(event, CombatEvent::CastCancelled { actor, reason: CastCancelReason::ActorDead, .. } if *actor == target)));
    assert!(same_tick.internal_effects().iter().any(|event| matches!(event, InternalEffectEvent::StatusRemoved { target: removed, status_id, .. } if *removed == target && status_id == "poison")));

    let next_tick = simulation.advance_combat_tick(&content, &[], &los).unwrap();
    assert_eq!(simulation.world().entity(target).unwrap().current_hp(), 30);
    assert!(!next_tick.internal_effects().iter().any(|event| matches!(event, InternalEffectEvent::Damage { status_id: Some(id), .. } if id == "poison")));
}

#[test]
fn resurrection_rechecks_target_range_and_los_at_completion() {
    let mut out_of_range = fixture(100, 0);
    let clear = clear_pairs(&out_of_range);
    combat_tick!(
        out_of_range,
        &[CombatRequest::use_skill(
            out_of_range.player,
            out_of_range.ally,
            "resurrection",
        )],
        &clear
    );
    out_of_range
        .simulation
        .commit_space_positions(&[(
            out_of_range.ally,
            WorldPosition::try_new(20.0, 0.0, 0.0).unwrap(),
        )])
        .unwrap();
    for _ in 0..59 {
        out_of_range
            .simulation
            .advance_combat_tick(&out_of_range.content, &[], &clear)
            .unwrap();
    }
    let out_of_range_result = out_of_range
        .simulation
        .advance_combat_tick(&out_of_range.content, &[], &clear)
        .unwrap();
    assert!(out_of_range_result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            actor,
            reason: CastCancelReason::InvalidAtCompletion(CombatRejectionReason::OutOfRange),
            ..
        } if *actor == out_of_range.player
    )));
    assert_eq!(
        out_of_range
            .simulation
            .combat_status(out_of_range.player)
            .unwrap()
            .current_mp(),
        100
    );
    assert_eq!(hp(&out_of_range, out_of_range.ally), 0);

    let mut blocked = fixture(100, 0);
    let clear = clear_pairs(&blocked);
    combat_tick!(
        blocked,
        &[CombatRequest::use_skill(
            blocked.player,
            blocked.ally,
            "resurrection"
        )],
        &clear
    );
    for _ in 0..59 {
        blocked
            .simulation
            .advance_combat_tick(&blocked.content, &[], &clear)
            .unwrap();
    }
    let mut blocked_los = clear.clone();
    blocked_los.set(blocked.player, blocked.ally, LineOfSight::Blocked);
    let blocked_result = blocked
        .simulation
        .advance_combat_tick(&blocked.content, &[], &blocked_los)
        .unwrap();
    assert!(blocked_result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            actor,
            reason: CastCancelReason::InvalidAtCompletion(CombatRejectionReason::LineOfSightBlocked),
            ..
        } if *actor == blocked.player
    )));
    assert_eq!(
        blocked
            .simulation
            .combat_status(blocked.player)
            .unwrap()
            .current_mp(),
        100
    );
    assert_eq!(hp(&blocked, blocked.ally), 0);
}

#[test]
fn resurrection_cast_is_cancelled_when_the_caster_moves() {
    let mut f = fixture(100, 0);
    let los = clear_pairs(&f);
    combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "resurrection")],
        &los
    );
    f.simulation
        .commit_space_positions(&[(f.player, WorldPosition::try_new(1.0, 0.0, 0.0).unwrap())])
        .unwrap();

    let result = f
        .simulation
        .advance_combat_tick(&f.content, &[], &los)
        .unwrap();

    assert!(result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            actor,
            reason: CastCancelReason::Movement,
            ..
        } if *actor == f.player
    )));
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        100
    );
    assert_eq!(hp(&f, f.ally), 0);
}

#[test]
fn raw_diagnostic_knockout_transition_is_emitted_only_once() {
    let mut f = fixture(100, 50);
    let knocked_out = f
        .simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: f.ally,
            amount: 100,
        }])
        .unwrap();
    let repeated = f
        .simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: f.ally,
            amount: 100,
        }])
        .unwrap();

    assert_eq!(
        knocked_out
            .combat_events()
            .iter()
            .filter(|event| matches!(event, CombatEvent::KnockedOut { actor } if *actor == f.ally))
            .count(),
        1
    );
    assert!(
        !repeated
            .combat_events()
            .iter()
            .any(|event| matches!(event, CombatEvent::KnockedOut { actor } if *actor == f.ally))
    );
    assert_eq!(hp(&f, f.ally), 0);
}

#[test]
fn invalid_request_does_not_block_later_actor_or_same_actor_request() {
    let mut f = fixture(100, 50);
    let second_player = f
        .simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let los = clear_pairs(&f);
    let result = combat_tick!(
        f,
        &[
            CombatRequest::use_skill(f.player, f.enemy, "al_heal"),
            CombatRequest::use_skill(f.player, f.ally, "quick_heal"),
            CombatRequest::use_skill(second_player, f.ally, "quick_heal"),
        ],
        &los
    );

    assert_eq!(result.combat_rejections().len(), 1);
    assert_eq!(result.combat_rejections()[0].request_index(), 0);
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::InvalidTarget
    );
    assert_eq!(hp(&f, f.ally), 80);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        88
    );
    assert_eq!(
        f.simulation
            .combat_status(second_player)
            .unwrap()
            .current_mp(),
        88
    );
}

#[test]
fn one_actor_cannot_start_two_skills_during_the_same_tick_gcd() {
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);
    let result = combat_tick!(
        f,
        &[
            CombatRequest::use_skill(f.player, f.ally, "quick_heal"),
            CombatRequest::use_skill(f.player, f.ally, "al_heal"),
        ],
        &los
    );
    assert_eq!(hp(&f, f.ally), 65);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        88
    );
    assert_eq!(result.combat_rejections().len(), 1);
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::GlobalCooldown
    );
}

#[test]
fn mp_exhaustion_and_target_side_are_checked_before_skill_start() {
    let mut f = fixture(7, 50);
    let los = clear_pairs(&f);
    let result = combat_tick!(
        f,
        &[
            CombatRequest::use_skill(f.player, f.ally, "al_heal"),
            CombatRequest::use_skill(f.player, f.enemy, "magic_bolt"),
        ],
        &los
    );
    assert_eq!(result.combat_rejections().len(), 1);
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::NotEnoughMana
    );
    assert!(
        f.simulation
            .combat_status(f.player)
            .unwrap()
            .cast()
            .is_some()
    );
    assert_eq!(hp(&f, f.enemy), 100);
}

#[test]
fn hostile_skill_requires_an_enemy_and_resolves_damage_after_cast() {
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);
    let rejected = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "magic_bolt")],
        &los
    );
    assert_eq!(
        rejected.combat_rejections()[0].reason(),
        CombatRejectionReason::InvalidTarget
    );
    combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.enemy, "magic_bolt")],
        &los
    );
    for _ in 0..19 {
        combat_tick!(f, &[], &los);
    }
    let result = combat_tick!(f, &[], &los);
    assert_eq!(hp(&f, f.enemy), 80);
    assert!(result.events().contains(&SimulationEvent::Damaged {
        target: f.enemy,
        requested: 20,
        effective: 20
    }));
}

#[test]
fn explicitly_tagged_magic_uses_effective_matk_and_keeps_the_common_damage_report_path() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new_practice();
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
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Healer"),
            None,
        )
        .unwrap();
    let player_progression = simulation.progression_character(player).unwrap();
    let player_stats = effective_combat_stats(
        player_progression.base_stats(),
        player_progression.equipment_stat_bonuses(),
    )
    .unwrap();
    let matk = effective_matk_status_range(player_stats);
    let expected = u32::try_from(matk.minimum() + 20 - 1).unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(expected, expected),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(6.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .start_combat_session(&[player], &[enemy])
        .unwrap();
    let mut los = LineOfSightResults::new();
    los.clear(player, enemy);

    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, enemy, "magic_bolt")],
            &los,
        )
        .unwrap();
    for _ in 0..19 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    let completed = simulation.advance_combat_tick(&content, &[], &los).unwrap();

    assert!(completed.events().contains(&SimulationEvent::Damaged {
        target: enemy,
        requested: expected,
        effective: expected,
    }));
    let report = simulation.combat_report().unwrap();
    assert_eq!(
        report.actor_report(player).unwrap().damage_dealt(),
        u64::from(expected)
    );
    assert_eq!(report.outcome(), healer_duty_core::CombatOutcome::Victory);
}

#[test]
fn out_of_range_magic_formula_cancels_at_cast_completion_without_partial_effects() {
    let mut raw: serde_json::Value =
        serde_json::from_str(include_str!("../content/demo.json")).unwrap();
    let damage = raw["effects"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|effect| effect["id"] == "damage_magic")
        .unwrap();
    damage["amount"] = serde_json::json!(u32::MAX);
    let skill = raw["skills"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|skill| skill["id"] == "magic_bolt")
        .unwrap();
    skill["rank_parameters"] = serde_json::json!([{
        "rank": 1,
        "mana_cost": 5,
        "cast_ticks": 20,
        "cooldown_ticks": 20,
        "gcd_ticks": 20,
        "recovery_ticks": 5,
        "range_m": 12,
        "effect": { "power_basis_points": 100_000 }
    }]);
    let content = ContentPack::load_json("magic-overflow.json", &raw.to_string()).unwrap();
    let mut simulation = Simulation::new_practice();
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
            Health::new(100, 100),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(6.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .start_combat_session(&[player], &[enemy])
        .unwrap();
    let mut los = LineOfSightResults::new();
    los.clear(player, enemy);

    let started = simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, enemy, "magic_bolt")],
            &los,
        )
        .unwrap();
    assert!(started.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastStarted { actor, skill_id, .. }
            if *actor == player && skill_id == "magic_bolt"
    )));
    for _ in 0..19 {
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    let completed = simulation.advance_combat_tick(&content, &[], &los).unwrap();

    assert!(completed.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            actor,
            reason: CastCancelReason::InvalidAtCompletion(
                CombatRejectionReason::CombatFormulaOutOfRange
            ),
            ..
        } if *actor == player
    )));
    assert_eq!(simulation.combat_status(player).unwrap().current_mp(), 100);
    assert_eq!(simulation.world().entity(enemy).unwrap().current_hp(), 100);
    assert!(!completed.events().iter().any(|event| matches!(
        event,
        SimulationEvent::Damaged { target, .. } if *target == enemy
    )));
}

#[test]
fn range_and_each_los_state_are_checked_without_a_default_clear() {
    let mut f = fixture(100, 50);
    let missing = LineOfSightResults::new();
    let result = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "quick_heal")],
        &missing
    );
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::LineOfSightUnavailable
    );

    let mut blocked = clear_pairs(&f);
    blocked.block(f.player, f.ally);
    let result = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "quick_heal")],
        &blocked
    );
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::LineOfSightBlocked
    );

    f.simulation
        .commit_space_positions(&[(f.ally, WorldPosition::try_new(12.01, 0.0, 0.0).unwrap())])
        .unwrap();
    let los = clear_pairs(&f);
    let result = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "quick_heal")],
        &los
    );
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::OutOfRange
    );
}

#[test]
fn successful_heal_tracks_hp_before_after_request_effect_and_overheal() {
    let mut f = fixture(100, 90);
    let los = clear_pairs(&f);
    f.simulation
        .set_sense_level(f.player, healer_duty_core::SenseLevel::Precise)
        .unwrap();
    let result = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "quick_heal")],
        &los
    );
    assert_eq!(hp(&f, f.ally), 100);
    assert!(result.events().contains(&SimulationEvent::Healed {
        target: f.ally,
        hp_before: 90,
        hp_after: 100,
        requested: 15,
        effective: 10,
        overheal: 5,
    }));
    let visible = f
        .simulation
        .project_events(f.player, result.events())
        .unwrap();
    assert_eq!(visible[0].requested_amount(), Some(15));
    assert_eq!(visible[0].effective_amount(), Some(10));
    assert_eq!(visible[0].overheal(), Some(5));
}

#[test]
fn dead_actor_cannot_act_and_normal_heal_does_not_revive_a_dead_target() {
    let mut f = fixture(100, 0);
    let los = clear_pairs(&f);
    let result = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "quick_heal")],
        &los
    );
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::TargetDead
    );
    assert_eq!(hp(&f, f.ally), 0);
    f.simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: f.player,
            amount: 100,
        }])
        .unwrap();
    let result = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.enemy, "magic_bolt")],
        &los
    );
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::ActorDead
    );
}

#[test]
fn cast_rechecks_blocked_los_at_completion_and_spends_no_mp() {
    let mut f = fixture(100, 50);
    let clear = clear_pairs(&f);
    combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.enemy, "magic_bolt")],
        &clear
    );
    for _ in 0..19 {
        combat_tick!(f, &[], &clear);
    }
    let mut blocked = clear_pairs(&f);
    blocked.block(f.player, f.enemy);
    let result = combat_tick!(f, &[], &blocked);
    assert_eq!(hp(&f, f.enemy), 100);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        100
    );
    assert!(
        result
            .combat_events()
            .contains(&CombatEvent::CastCancelled {
                actor: f.player,
                target: f.enemy,
                skill_id: "magic_bolt".into(),
                reason: CastCancelReason::InvalidAtCompletion(
                    CombatRejectionReason::LineOfSightBlocked
                ),
            })
    );
}

#[test]
fn cast_rechecks_range_at_completion() {
    let mut f = fixture(100, 50);
    let clear = clear_pairs(&f);
    combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.enemy, "magic_bolt")],
        &clear
    );
    f.simulation
        .commit_space_positions(&[(f.enemy, WorldPosition::try_new(13.0, 0.0, 0.0).unwrap())])
        .unwrap();
    for _ in 0..20 {
        combat_tick!(f, &[], &clear);
    }
    assert_eq!(hp(&f, f.enemy), 100);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        100
    );
}

#[test]
fn manual_cancel_and_player_movement_keep_gcd_but_do_not_spend_mp_or_cooldown() {
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);
    combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.enemy, "magic_bolt")],
        &los
    );
    let cancelled = combat_tick!(f, &[CombatRequest::cancel_cast(f.player)], &los);
    assert!(cancelled.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            reason: CastCancelReason::Manual,
            ..
        }
    )));
    let status = f.simulation.combat_status(f.player).unwrap();
    assert!(status.cast().is_none());
    assert_eq!(status.current_mp(), 100);
    assert_eq!(status.global_cooldown_remaining_ticks(), 19);
    assert_eq!(status.cooldown_remaining_ticks("magic_bolt"), 0);

    let mut moved_fixture = fixture(100, 50);
    let moved_los = clear_pairs(&moved_fixture);
    let moved_player = moved_fixture.player;
    let moved_enemy = moved_fixture.enemy;
    combat_tick!(
        moved_fixture,
        &[CombatRequest::use_skill(
            moved_player,
            moved_enemy,
            "magic_bolt"
        )],
        &moved_los
    );
    moved_fixture
        .simulation
        .commit_space_positions(&[(
            moved_player,
            WorldPosition::try_new(0.11, 0.0, 0.0).unwrap(),
        )])
        .unwrap();
    let moved = combat_tick!(moved_fixture, &[], &moved_los);
    assert!(moved.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            reason: CastCancelReason::Movement,
            ..
        }
    )));
    assert_eq!(
        moved_fixture
            .simulation
            .combat_status(moved_player)
            .unwrap()
            .current_mp(),
        100
    );
}

#[test]
fn completion_precedes_same_tick_cancel_and_success_starts_recovery_and_cooldown() {
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);
    combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.enemy, "magic_bolt")],
        &los
    );
    for _ in 0..19 {
        combat_tick!(f, &[], &los);
    }
    let result = combat_tick!(f, &[CombatRequest::cancel_cast(f.player)], &los);
    assert!(hp(&f, f.enemy) < 100);
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::NoCastToCancel
    );
    assert_eq!(
        f.simulation
            .combat_status(f.player)
            .unwrap()
            .cooldown_remaining_ticks("magic_bolt"),
        20
    );
    let result = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "quick_heal")],
        &los
    );
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::Recovery
    );
}

#[test]
fn despawning_a_cast_target_cleans_the_actor_cast_state() {
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);
    combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.enemy, "magic_bolt")],
        &los
    );
    assert!(f.simulation.despawn_entity(f.enemy));
    assert!(
        f.simulation
            .combat_status(f.player)
            .unwrap()
            .cast()
            .is_none()
    );
    let result = combat_tick!(f, &[], &LineOfSightResults::new());
    assert!(result.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::CastCancelled {
            reason: CastCancelReason::TargetUnavailable,
            ..
        }
    )));
}

#[test]
fn identical_combat_inputs_produce_identical_results() {
    fn run() -> Vec<healer_duty_core::TickResult> {
        let mut f = fixture(100, 50);
        let los = clear_pairs(&f);
        let mut results = vec![combat_tick!(
            f,
            &[CombatRequest::use_skill(f.player, f.ally, "al_heal")],
            &los
        )];
        for _ in 0..20 {
            results.push(combat_tick!(f, &[], &los));
        }
        results
    }
    assert_eq!(run(), run());
}

#[test]
fn reset_training_restores_resources_and_clears_action_timers() {
    let mut f = fixture(8, 50);
    let los = clear_pairs(&f);
    combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "quick_heal")],
        &los
    );
    f.simulation.reset_training_state();
    let status = f.simulation.combat_status(f.player).unwrap();
    assert_eq!(status.current_mp(), 100);
    assert_eq!(status.global_cooldown_remaining_ticks(), 0);
    assert_eq!(status.cooldown_remaining_ticks("quick_heal"), 0);
}
