use healer_duty_core::{
    CastCancelReason, CombatEvent, CombatRejectionReason, CombatRequest, ContentPack,
    DiagnosticCommand, EntityId, Faction, Health, LineOfSightResults, Mana, Simulation,
    SimulationEvent, WorldPosition,
};

struct Fixture {
    simulation: Simulation,
    content: ContentPack,
    player: EntityId,
    ally: EntityId,
    enemy: EntityId,
}

fn fixture(player_mp: u32, ally_hp: u32) -> Fixture {
    let mut simulation = Simulation::new();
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
fn cast_resolves_at_start_tick_plus_duration_and_applies_mp_only_on_success() {
    let mut f = fixture(100, 50);
    let los = clear_pairs(&f);
    let start = combat_tick!(
        f,
        &[CombatRequest::use_skill(f.player, f.ally, "basic_heal")],
        &los
    );
    assert_eq!(hp(&f, f.ally), 50);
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
    assert_eq!(hp(&f, f.ally), 50);
    let finish = combat_tick!(f, &[], &los);
    assert_eq!(f.simulation.tick(), 21);
    assert_eq!(hp(&f, f.ally), 75);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        92
    );
    assert!(finish.combat_events().iter().any(|event| matches!(event, CombatEvent::CastCompleted { skill_id, .. } if skill_id == "basic_heal")));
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
            CombatRequest::use_skill(f.player, f.enemy, "basic_heal"),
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
            CombatRequest::use_skill(f.player, f.ally, "basic_heal"),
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
            CombatRequest::use_skill(f.player, f.ally, "basic_heal"),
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
        &[CombatRequest::use_skill(f.player, f.ally, "basic_heal")],
        &clear
    );
    for _ in 0..19 {
        combat_tick!(f, &[], &clear);
    }
    let mut blocked = clear_pairs(&f);
    blocked.block(f.player, f.ally);
    let result = combat_tick!(f, &[], &blocked);
    assert_eq!(hp(&f, f.ally), 50);
    assert_eq!(
        f.simulation.combat_status(f.player).unwrap().current_mp(),
        100
    );
    assert!(
        result
            .combat_events()
            .contains(&CombatEvent::CastCancelled {
                actor: f.player,
                target: f.ally,
                skill_id: "basic_heal".into(),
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
        &[CombatRequest::use_skill(f.player, f.ally, "basic_heal")],
        &clear
    );
    f.simulation
        .commit_space_positions(&[(f.ally, WorldPosition::try_new(13.0, 0.0, 0.0).unwrap())])
        .unwrap();
    for _ in 0..20 {
        combat_tick!(f, &[], &clear);
    }
    assert_eq!(hp(&f, f.ally), 50);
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
        &[CombatRequest::use_skill(f.player, f.ally, "basic_heal")],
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
    assert_eq!(status.cooldown_remaining_ticks("basic_heal"), 0);

    let mut moved_fixture = fixture(100, 50);
    let moved_los = clear_pairs(&moved_fixture);
    let moved_player = moved_fixture.player;
    let moved_ally = moved_fixture.ally;
    combat_tick!(
        moved_fixture,
        &[CombatRequest::use_skill(
            moved_player,
            moved_ally,
            "basic_heal"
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
        &[CombatRequest::use_skill(f.player, f.ally, "basic_heal")],
        &los
    );
    for _ in 0..19 {
        combat_tick!(f, &[], &los);
    }
    let result = combat_tick!(f, &[CombatRequest::cancel_cast(f.player)], &los);
    assert_eq!(hp(&f, f.ally), 75);
    assert_eq!(
        result.combat_rejections()[0].reason(),
        CombatRejectionReason::NoCastToCancel
    );
    assert_eq!(
        f.simulation
            .combat_status(f.player)
            .unwrap()
            .cooldown_remaining_ticks("basic_heal"),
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
        &[CombatRequest::use_skill(f.player, f.ally, "basic_heal")],
        &los
    );
    assert!(f.simulation.despawn_entity(f.ally));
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
            &[CombatRequest::use_skill(f.player, f.ally, "basic_heal")],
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
