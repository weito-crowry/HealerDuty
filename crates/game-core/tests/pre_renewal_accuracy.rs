use healer_duty_core::formulas::pre_renewal::{
    CombatantKind, DEFAULT_AGI_PENALTY_COUNT, DEFAULT_AGI_PENALTY_PERCENT_PER_STEP,
    DEFAULT_ENABLE_CRITICAL_MASK, DEFAULT_ENABLE_PERFECT_FLEE_MASK, DEFAULT_MAX_HIT_RATE_PERCENT,
    DEFAULT_MIN_HIT_RATE_PERCENT, EffectiveCombatStats, PERCENT_ROLL_EXCLUSIVE_MAX,
    THOUSANDTH_ROLL_EXCLUSIVE_MAX, base_flee, base_hit, critical_hits_from_roll,
    critical_rate_per_thousand, default_critical_rate_per_thousand,
    default_normal_attack_hit_rate_percent, default_perfect_dodge_rate_per_thousand,
    default_target_flee_after_agi_penalty, effective_base_flee, effective_base_hit,
    normal_attack_hit_rate_percent, normal_attack_hits_from_roll, perfect_dodge_from_roll,
};

#[test]
fn base_hit_and_flee_preserve_phase_one_api_and_effective_stat_values_over_99() {
    let effective = EffectiveCombatStats::new(1, 1, 109, 1, 109, 30);

    assert_eq!(base_hit(50, 30), Some(80));
    assert_eq!(base_flee(50, 40), Some(90));
    assert_eq!(effective_base_hit(50, effective), Some(159));
    assert_eq!(effective_base_flee(50, effective), Some(159));
    assert_eq!(effective_base_hit(0, effective), None);
    assert_eq!(effective_base_flee(100, effective), None);

    let above_status_cap = EffectiveCombatStats::new(1, 1, u32::MAX, 1, u32::MAX, 1);
    assert_eq!(
        effective_base_hit(99, above_status_cap),
        Some(i16::MAX as u16)
    );
    assert_eq!(
        effective_base_flee(99, above_status_cap),
        Some(i16::MAX as u16)
    );
}

#[test]
fn default_player_flee_penalty_precedes_normal_hit_rate_clamp() {
    assert_eq!(DEFAULT_AGI_PENALTY_COUNT, 3);
    assert_eq!(DEFAULT_AGI_PENALTY_PERCENT_PER_STEP, 10);
    assert_eq!(
        default_target_flee_after_agi_penalty(CombatantKind::Player, 90, 2),
        90
    );
    assert_eq!(
        default_target_flee_after_agi_penalty(CombatantKind::Player, 90, 3),
        81
    );
    assert_eq!(
        default_target_flee_after_agi_penalty(CombatantKind::Player, 90, 4),
        72
    );
    assert_eq!(
        default_target_flee_after_agi_penalty(CombatantKind::NonPlayer, 90, 4),
        90
    );
    assert_eq!(
        default_target_flee_after_agi_penalty(CombatantKind::Player, 90, 12),
        1
    );
    assert_eq!(
        default_target_flee_after_agi_penalty(CombatantKind::Player, 90, u8::MAX),
        1
    );

    assert_eq!(
        normal_attack_hit_rate_percent(80, 90, CombatantKind::Player, 3),
        79
    );
    assert_eq!(
        normal_attack_hit_rate_percent(80, 90, CombatantKind::NonPlayer, 3),
        70
    );
}

#[test]
fn normal_attack_hit_rate_clamps_and_uses_exclusive_percent_roll() {
    assert_eq!(default_normal_attack_hit_rate_percent(80, 90), 70);
    assert_eq!(default_normal_attack_hit_rate_percent(0, 1_000), 5);
    assert_eq!(default_normal_attack_hit_rate_percent(1_000, 0), 100);
    assert_eq!(DEFAULT_MIN_HIT_RATE_PERCENT, 5);
    assert_eq!(DEFAULT_MAX_HIT_RATE_PERCENT, 100);
    assert_eq!(PERCENT_ROLL_EXCLUSIVE_MAX, 100);

    assert_eq!(normal_attack_hits_from_roll(5, 4), Some(true));
    assert_eq!(normal_attack_hits_from_roll(5, 5), Some(false));
    assert_eq!(normal_attack_hits_from_roll(70, 69), Some(true));
    assert_eq!(normal_attack_hits_from_roll(70, 70), Some(false));
    assert_eq!(normal_attack_hits_from_roll(100, 99), Some(true));
    assert_eq!(normal_attack_hits_from_roll(100, 100), None);
    assert_eq!(normal_attack_hits_from_roll(4, 0), None);
    assert_eq!(normal_attack_hits_from_roll(101, 0), None);
}

#[test]
fn player_critical_rate_uses_integer_tenths_and_default_non_player_is_disabled() {
    assert_eq!(DEFAULT_ENABLE_CRITICAL_MASK, 17);
    assert_eq!(DEFAULT_ENABLE_PERFECT_FLEE_MASK, 1);
    assert_eq!(
        default_critical_rate_per_thousand(CombatantKind::Player, 0),
        10
    );
    assert_eq!(
        default_critical_rate_per_thousand(CombatantKind::Player, 1),
        13
    );
    assert_eq!(
        default_critical_rate_per_thousand(CombatantKind::Player, 30),
        110
    );
    assert_eq!(
        default_critical_rate_per_thousand(CombatantKind::Player, 99),
        340
    );
    assert_eq!(
        default_critical_rate_per_thousand(CombatantKind::Player, 109),
        373
    );
    assert_eq!(
        default_critical_rate_per_thousand(CombatantKind::NonPlayer, 99),
        0
    );
}

#[test]
fn critical_target_luk_shield_and_pc_critical_defense_keep_source_order() {
    let player_vs_player =
        critical_rate_per_thousand(CombatantKind::Player, 340, CombatantKind::Player, 30, 25);
    assert_eq!(player_vs_player, 210); // (340 - 30*2) * (100-25) / 100

    let monster_vs_player =
        critical_rate_per_thousand(CombatantKind::NonPlayer, 340, CombatantKind::Player, 30, 25);
    assert_eq!(monster_vs_player, 187); // (340 - 30*3) * 75 / 100, truncated

    let player_vs_non_player =
        critical_rate_per_thousand(CombatantKind::Player, 340, CombatantKind::NonPlayer, 30, 25);
    assert_eq!(player_vs_non_player, 280); // target non-PC ignores PC critical defense

    assert_eq!(
        critical_rate_per_thousand(CombatantKind::Player, 340, CombatantKind::Player, 30, 150,),
        -140
    );
}

#[test]
fn critical_roll_is_thousandth_scaled_exclusive_and_guarantees_rates_over_100_percent() {
    assert_eq!(THOUSANDTH_ROLL_EXCLUSIVE_MAX, 1_000);
    assert_eq!(critical_hits_from_roll(210, 209), Some(true));
    assert_eq!(critical_hits_from_roll(210, 210), Some(false));
    assert_eq!(critical_hits_from_roll(1_000, 999), Some(true));
    assert_eq!(critical_hits_from_roll(-1, 0), Some(false));
    assert_eq!(critical_hits_from_roll(210, 1_000), None);
}

#[test]
fn default_perfect_dodge_is_pc_only_luk_plus_ten_and_rolls_exclusive() {
    assert_eq!(
        default_perfect_dodge_rate_per_thousand(CombatantKind::Player, 30, 0),
        40
    );
    assert_eq!(
        default_perfect_dodge_rate_per_thousand(CombatantKind::Player, 30, 15),
        55
    );
    assert_eq!(
        default_perfect_dodge_rate_per_thousand(CombatantKind::NonPlayer, 99, 15),
        0
    );
    assert_eq!(perfect_dodge_from_roll(40, 39), Some(true));
    assert_eq!(perfect_dodge_from_roll(40, 40), Some(false));
    assert_eq!(perfect_dodge_from_roll(40, 1_000), None);
    assert_eq!(perfect_dodge_from_roll(u16::MAX, 0), None);
}
