use healer_duty_core::formulas::pre_renewal::{
    AttackCadence, CombatValueRange, CombatantKind, DEFAULT_MAX_PLAYER_ASPD, DefenseComponents,
    NormalAttackError, NormalAttackInput, NormalAttackKind, PhysicalAttackComponents,
    critical_rate_per_thousand, non_player_attack_timing, non_player_normal_weapon_attack_range,
    player_attack_timing, player_normal_weapon_attack_range, resolve_normal_attack,
};

fn attack_components(
    status_attack: u64,
    minimum: u64,
    maximum: u64,
    equipment_attack_bonus: u64,
) -> PhysicalAttackComponents {
    PhysicalAttackComponents {
        status_attack,
        supplied_attack: CombatValueRange::new(minimum, maximum).unwrap(),
        equipment_attack_bonus,
        total_range: CombatValueRange::new(
            status_attack + minimum + equipment_attack_bonus,
            status_attack + maximum + equipment_attack_bonus,
        )
        .unwrap(),
    }
}

fn normal_attack_input() -> NormalAttackInput {
    NormalAttackInput {
        attacker_kind: CombatantKind::Player,
        target_kind: CombatantKind::NonPlayer,
        attacker_hit: 120,
        target_flee: 40,
        target_attacker_count: 0,
        attacker_critical_per_thousand: 0,
        target_effective_luck: 0,
        target_critical_defense_percent: 0,
        target_perfect_dodge_per_thousand: 0,
        attack: attack_components(10, 5, 10, 2),
        defense: DefenseComponents { hard: 0, soft: 0 },
    }
}

#[test]
fn player_and_non_player_weapon_range_inputs_keep_distinct_boundaries() {
    assert_eq!(
        player_normal_weapon_attack_range(99, 180, Some(4)),
        CombatValueRange::new(158, 180).unwrap()
    );
    assert_eq!(
        player_normal_weapon_attack_range(99, 180, Some(1)),
        CombatValueRange::new(99, 180).unwrap()
    );
    assert_eq!(
        player_normal_weapon_attack_range(99, 180, None),
        CombatValueRange::new(99, 180).unwrap()
    );
    assert_eq!(
        player_normal_weapon_attack_range(u32::MAX, 40, Some(u8::MAX)),
        CombatValueRange::new(40, 40).unwrap()
    );
    assert_eq!(
        non_player_normal_weapon_attack_range(160, 100),
        CombatValueRange::new(100, 100).unwrap()
    );
    assert_eq!(
        non_player_normal_weapon_attack_range(80, 100),
        CombatValueRange::new(80, 100).unwrap()
    );
}

#[test]
fn perfect_dodge_precedes_critical_hit_and_consumes_no_later_rolls() {
    let mut input = normal_attack_input();
    input.target_perfect_dodge_per_thousand = 1_000;
    input.attacker_critical_per_thousand = 300;

    let result = resolve_normal_attack(input, &[999, 0, 0, 0]).unwrap();
    assert_eq!(result.kind, NormalAttackKind::PerfectDodge);
    assert_eq!(result.damage, None);
    assert_eq!(result.random_values_consumed, 1);
}

#[test]
fn critical_precedes_hit_and_uses_maximum_without_weapon_roll_or_defense() {
    let mut input = normal_attack_input();
    input.attacker_critical_per_thousand = 300;
    input.defense = DefenseComponents {
        hard: 100,
        soft: 1_000,
    };

    let result = resolve_normal_attack(input, &[0, 99]).unwrap();
    assert_eq!(result.kind, NormalAttackKind::CriticalHit);
    assert_eq!(result.weapon_attack_value, Some(10));
    assert_eq!(result.raw_damage, Some(22));
    assert_eq!(result.damage, Some(22));
    assert_eq!(result.defense_stages, None);
    assert_eq!(result.random_values_consumed, 1);
}

#[test]
fn noncritical_hit_uses_exclusive_weapon_max_then_applies_defense_and_minimum_damage() {
    let mut input = normal_attack_input();
    input.defense = DefenseComponents {
        hard: 25,
        soft: 100,
    };

    // 99%100 passes; 4%5 chooses 5+4, never the maximum 10.
    let result = resolve_normal_attack(input, &[99, 4]).unwrap();
    assert_eq!(result.kind, NormalAttackKind::Hit);
    assert_eq!(result.weapon_attack_value, Some(9));
    assert_eq!(result.raw_damage, Some(21));
    assert_eq!(result.defense_stages.unwrap().after_hard, 15);
    assert_eq!(result.defense_stages.unwrap().after_soft, -85);
    assert_eq!(result.damage, Some(1));
    assert_eq!(result.random_values_consumed, 2);
}

#[test]
fn misses_stop_before_weapon_damage_and_fixed_range_needs_no_damage_roll() {
    let mut input = normal_attack_input();
    input.attacker_hit = 0;
    input.target_flee = 95;

    let miss = resolve_normal_attack(input, &[5]).unwrap();
    assert_eq!(miss.hit_rate_percent, 5);
    assert_eq!(miss.kind, NormalAttackKind::Miss);
    assert_eq!(miss.weapon_attack_value, None);
    assert_eq!(miss.random_values_consumed, 1);

    let mut fixed = normal_attack_input();
    fixed.attack = attack_components(3, 7, 7, 0);
    let hit = resolve_normal_attack(fixed, &[0]).unwrap();
    assert_eq!(hit.kind, NormalAttackKind::Hit);
    assert_eq!(hit.weapon_attack_value, Some(7));
    assert_eq!(hit.damage, Some(10));
    assert_eq!(hit.random_values_consumed, 1);
}

#[test]
fn missing_roll_reports_the_exact_consumption_prefix() {
    let mut input = normal_attack_input();
    input.target_perfect_dodge_per_thousand = 1;
    input.attacker_critical_per_thousand = 1;

    assert_eq!(
        resolve_normal_attack(input, &[5]),
        Err(NormalAttackError::MissingRandomValue { consumed: 1 })
    );
}

#[test]
fn critical_defense_extremes_are_wide_and_non_player_targets_ignore_the_field() {
    let player_rate = critical_rate_per_thousand(
        CombatantKind::Player,
        i16::MAX as u16,
        CombatantKind::Player,
        u32::MAX,
        u16::MAX,
    );
    assert!(player_rate > i64::from(i32::MAX));
    let monster_rate = critical_rate_per_thousand(
        CombatantKind::Player,
        340,
        CombatantKind::NonPlayer,
        30,
        u16::MAX,
    );
    assert_eq!(monster_rate, 280);

    let mut input = normal_attack_input();
    input.target_kind = CombatantKind::Player;
    input.target_effective_luck = 0;
    input.target_critical_defense_percent = 100;
    input.attacker_critical_per_thousand = 100;
    input.attack = attack_components(10, 5, 5, 2);
    let result = resolve_normal_attack(input, &[0, 1]).unwrap();
    assert_eq!(result.critical_rate_per_thousand, 0);
    assert_eq!(result.kind, NormalAttackKind::Hit);
    assert_eq!(result.random_values_consumed, 2);
}

#[test]
fn non_player_attacker_uses_three_times_target_luck_against_player() {
    let mut input = normal_attack_input();
    input.attacker_kind = CombatantKind::NonPlayer;
    input.target_kind = CombatantKind::Player;
    input.attacker_critical_per_thousand = 340;
    input.target_effective_luck = 30;
    input.target_critical_defense_percent = 25;

    let result = resolve_normal_attack(input, &[186]).unwrap();
    assert_eq!(result.critical_rate_per_thousand, 187);
    assert_eq!(result.kind, NormalAttackKind::CriticalHit);
    assert_eq!(result.random_values_consumed, 1);
}

#[test]
fn perfect_dodge_input_respects_the_existing_status_field_boundary() {
    let mut input = normal_attack_input();
    input.target_perfect_dodge_per_thousand = i16::MAX as u16 + 1;
    assert_eq!(
        resolve_normal_attack(input, &[]),
        Err(NormalAttackError::InvalidPerfectDodgeRate {
            rate_per_thousand: i16::MAX as u16 + 1,
        })
    );
}

#[test]
fn maximum_byte_sized_target_count_is_processed_without_overflow() {
    let mut input = normal_attack_input();
    input.target_kind = CombatantKind::Player;
    input.target_flee = 99;
    input.target_attacker_count = u8::MAX;

    let result = resolve_normal_attack(input, &[0, 0]).unwrap();
    assert_eq!(result.hit_rate_percent, 100);
    assert_eq!(result.kind, NormalAttackKind::Hit);
}

#[test]
fn attack_components_must_match_their_total_range() {
    let mut input = normal_attack_input();
    input.attack = PhysicalAttackComponents {
        status_attack: 0,
        supplied_attack: CombatValueRange::new(5, 10).unwrap(),
        equipment_attack_bonus: 0,
        total_range: CombatValueRange::new(5, 11).unwrap(),
    };
    assert_eq!(
        resolve_normal_attack(input, &[0]),
        Err(NormalAttackError::InvalidAttackRange)
    );

    input.attack.total_range = CombatValueRange::new(5, 10).unwrap();
    let result = resolve_normal_attack(input, &[0, 4]).unwrap();
    assert_eq!(result.weapon_attack_value, Some(9));
}

#[test]
fn u32_random_range_covers_up_to_two_to_the_32_offsets_only() {
    let mut input = normal_attack_input();
    input.attack = PhysicalAttackComponents {
        status_attack: 0,
        supplied_attack: CombatValueRange::new(0, u64::from(u32::MAX) + 1).unwrap(),
        equipment_attack_bonus: 0,
        total_range: CombatValueRange::new(0, u64::from(u32::MAX) + 1).unwrap(),
    };
    let result = resolve_normal_attack(input, &[0, u32::MAX]).unwrap();
    assert_eq!(result.weapon_attack_value, Some(u64::from(u32::MAX)));

    input.attack.supplied_attack = CombatValueRange::new(0, u64::from(u32::MAX) + 2).unwrap();
    input.attack.total_range = input.attack.supplied_attack;
    assert_eq!(
        resolve_normal_attack(input, &[0, 1]),
        Err(NormalAttackError::RandomRangeExceedsU32 {
            width: u64::from(u32::MAX) + 2,
        })
    );
}

#[test]
fn checked_attack_component_addition_does_not_wrap() {
    let mut input = normal_attack_input();

    input.attack = PhysicalAttackComponents {
        status_attack: u64::MAX,
        supplied_attack: CombatValueRange::new(1, 1).unwrap(),
        equipment_attack_bonus: 1,
        total_range: CombatValueRange::new(0, u64::MAX).unwrap(),
    };
    assert_eq!(
        resolve_normal_attack(input, &[0]),
        Err(NormalAttackError::ArithmeticOverflow)
    );
}

#[test]
fn aspd_display_and_exact_pc_interval_are_separate_integer_results() {
    let timing = player_attack_timing(500, 20, 10);
    assert_eq!(timing.attack_motion_milliseconds, 455);
    assert_eq!(timing.attack_delay_milliseconds, 910);
    assert_eq!(timing.displayed_aspd, 154);
    assert_ne!(
        timing.attack_delay_milliseconds,
        (200 - i32::from(timing.displayed_aspd)) as u32 * 20
    );

    let maxed = player_attack_timing(500, 100, 100);
    assert_eq!(maxed.attack_motion_milliseconds, 250);
    assert_eq!(maxed.attack_delay_milliseconds, 500);
    assert_eq!(maxed.displayed_aspd, 175);

    let upper_cap = player_attack_timing(500, u32::MAX, u32::MAX);
    assert_eq!(upper_cap.displayed_aspd, DEFAULT_MAX_PLAYER_ASPD);
    assert_eq!(upper_cap.attack_motion_milliseconds, 95);
    assert_eq!(upper_cap.attack_delay_milliseconds, 190);

    let lower_cap = player_attack_timing(u32::MAX, 0, 0);
    assert_eq!(lower_cap.displayed_aspd, -200);
    assert_eq!(lower_cap.attack_motion_milliseconds, 4_000);
    assert_eq!(lower_cap.attack_delay_milliseconds, 8_000);
}

#[test]
fn non_player_motion_and_reattack_delay_are_independent_and_capped() {
    assert_eq!(
        non_player_attack_timing(120, 90),
        healer_duty_core::formulas::pre_renewal::NonPlayerAttackTiming {
            attack_motion_milliseconds: 120,
            attack_delay_milliseconds: 120,
        }
    );
    assert_eq!(
        non_player_attack_timing(400, 600),
        healer_duty_core::formulas::pre_renewal::NonPlayerAttackTiming {
            attack_motion_milliseconds: 400,
            attack_delay_milliseconds: 600,
        }
    );
    assert_eq!(
        non_player_attack_timing(9_000, 9_001),
        healer_duty_core::formulas::pre_renewal::NonPlayerAttackTiming {
            attack_motion_milliseconds: 8_000,
            attack_delay_milliseconds: 8_000,
        }
    );
}

#[test]
fn cadence_uses_absolute_time_and_keeps_phase_after_late_updates() {
    let mut cadence = AttackCadence::new(500).unwrap();
    assert_eq!(cadence.take_due_attacks(1_000), None);
    cadence.start_at(1_000);
    assert_eq!(cadence.take_due_attacks(999), Some(0));
    assert_eq!(cadence.take_due_attacks(2_100), Some(3));
    assert_eq!(cadence.next_attack_at_milliseconds(), Some(2_500));
    assert_eq!(cadence.take_due_attacks(2_500), Some(1));
    assert_eq!(cadence.next_attack_at_milliseconds(), Some(3_000));
    cadence.stop();
    assert_eq!(cadence.take_due_attacks(3_500), None);
    assert!(AttackCadence::new(0).is_none());
}

#[test]
fn cadence_overflow_does_not_mutate_the_next_event() {
    let mut cadence = AttackCadence::new(10).unwrap();
    cadence.start_at(u64::MAX - 5);
    assert_eq!(cadence.take_due_attacks(u64::MAX - 1), None);
    assert_eq!(cadence.next_attack_at_milliseconds(), Some(u64::MAX - 5));

    let mut unit_interval = AttackCadence::new(1).unwrap();
    unit_interval.start_at(0);
    assert_eq!(unit_interval.take_due_attacks(u64::MAX), None);
    assert_eq!(unit_interval.next_attack_at_milliseconds(), Some(0));
}
