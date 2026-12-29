use healer_duty_core::formulas::pre_renewal::{
    CLASSIC_INITIAL_STAT_POINTS, DEFAULT_MAX_HIT_RATE_PERCENT, DEFAULT_MIN_HIT_RATE_PERCENT,
    MAX_REFERENCE_ASPD, MIN_REFERENCE_ASPD, MagicAttackRange, StatAttackKind, al_heal, base_flee,
    base_hit, base_level_stat_points_to_gain, base_matk_range, classic_aspd_interval_milliseconds,
    default_normal_attack_hit_rate_percent, highness_heal, stat_attack_component,
    stat_point_cost_to_raise, total_base_stat_points_at_level,
};

#[test]
fn status_point_cost_and_base_level_awards_match_pinned_vectors() {
    assert_eq!(stat_point_cost_to_raise(1, 2), Some(2));
    assert_eq!(stat_point_cost_to_raise(10, 11), Some(2));
    assert_eq!(stat_point_cost_to_raise(11, 12), Some(3));
    assert_eq!(stat_point_cost_to_raise(91, 99), Some(88));
    assert_eq!(stat_point_cost_to_raise(1, 99), Some(628));
    assert_eq!(stat_point_cost_to_raise(99, 99), Some(0));

    assert_eq!(CLASSIC_INITIAL_STAT_POINTS, 48);
    assert_eq!(base_level_stat_points_to_gain(1), Some(3));
    assert_eq!(base_level_stat_points_to_gain(5), Some(4));
    assert_eq!(base_level_stat_points_to_gain(98), Some(22));
    assert_eq!(total_base_stat_points_at_level(1), Some(48));
    assert_eq!(total_base_stat_points_at_level(99), Some(1273));
}

#[test]
fn stat_attack_and_matk_vectors_include_each_pre_re_component() {
    assert_eq!(
        stat_attack_component(StatAttackKind::Melee, 40, 15, 12),
        Some(61)
    );
    assert_eq!(
        stat_attack_component(StatAttackKind::Ranged, 15, 40, 12),
        Some(61)
    );
    assert_eq!(
        stat_attack_component(StatAttackKind::Melee, 99, 99, 99),
        Some(218)
    );
    assert_eq!(
        base_matk_range(35),
        Some(MagicAttackRange {
            minimum: 60,
            maximum: 84,
        })
    );
    assert_eq!(
        base_matk_range(99),
        Some(MagicAttackRange {
            minimum: 295,
            maximum: 460,
        })
    );
}

#[test]
fn hit_flee_and_default_hit_rate_vectors_match_pre_re_baseline() {
    assert_eq!(base_hit(50, 30), Some(80));
    assert_eq!(base_flee(50, 40), Some(90));
    assert_eq!(default_normal_attack_hit_rate_percent(80, 90), 70);
    assert_eq!(default_normal_attack_hit_rate_percent(1, 999), 5);
    assert_eq!(default_normal_attack_hit_rate_percent(999, 1), 100);
    assert_eq!(DEFAULT_MIN_HIT_RATE_PERCENT, 5);
    assert_eq!(DEFAULT_MAX_HIT_RATE_PERCENT, 100);
}

#[test]
fn heal_and_highness_heal_keep_skill_levels_and_integer_order_separate() {
    assert_eq!(
        al_heal(50, 22, 4),
        Some(healer_duty_core::formulas::pre_renewal::HealCalculation {
            amount: 324,
            sp_cost: 22,
        })
    );
    assert_eq!(
        al_heal(99, 99, 10),
        Some(healer_duty_core::formulas::pre_renewal::HealCalculation {
            amount: 2016,
            sp_cost: 40,
        })
    );
    assert_eq!(
        highness_heal(50, 22, 4, 2),
        Some(healer_duty_core::formulas::pre_renewal::HealCalculation {
            amount: 745,
            sp_cost: 100,
        })
    );
    assert_eq!(
        highness_heal(1, 1, 10, 5),
        Some(healer_duty_core::formulas::pre_renewal::HealCalculation {
            amount: 0,
            sp_cost: 190,
        })
    );
}

#[test]
fn al_heal_covers_all_ten_ranks_and_accepts_effective_intelligence_bonuses() {
    for rank in 1_u8..=10 {
        let result = al_heal(50, 22, rank).expect("all AL_HEAL ranks are in range");
        assert_eq!(result.amount, ((50 + 22) / 8) * (4 + 8 * u32::from(rank)));
        assert_eq!(result.sp_cost, 10 + 3 * u16::from(rank));
    }

    assert_eq!(al_heal(1, 6, 1).unwrap().amount, 0);
    assert_eq!(al_heal(1, 7, 1).unwrap().amount, 12);
    assert_eq!(al_heal(99, 101, 10).unwrap().amount, 2_100);
    assert_eq!(al_heal(99, 255, 10).unwrap().amount, 3_696);
    assert_eq!(al_heal(99, u16::MAX, 10).unwrap().amount, 689_136);
    assert_eq!(al_heal(1, 0, 1), None);
}

#[test]
fn classic_aspd_interval_conversion_uses_the_reference_bounds() {
    assert_eq!(
        classic_aspd_interval_milliseconds(MAX_REFERENCE_ASPD),
        Some(200)
    );
    assert_eq!(classic_aspd_interval_milliseconds(175), Some(500));
    assert_eq!(classic_aspd_interval_milliseconds(0), Some(4000));
    assert_eq!(
        classic_aspd_interval_milliseconds(MIN_REFERENCE_ASPD),
        Some(8000)
    );
    assert_eq!(
        classic_aspd_interval_milliseconds(MAX_REFERENCE_ASPD + 1),
        None
    );
    assert_eq!(
        classic_aspd_interval_milliseconds(MIN_REFERENCE_ASPD - 1),
        None
    );
}

#[test]
fn standalone_formulas_reject_values_outside_the_supported_classic_domain() {
    assert_eq!(stat_point_cost_to_raise(0, 2), None);
    assert_eq!(stat_point_cost_to_raise(1, 100), None);
    assert_eq!(base_level_stat_points_to_gain(99), None);
    assert_eq!(total_base_stat_points_at_level(0), None);
    assert_eq!(
        stat_attack_component(StatAttackKind::Melee, 100, 1, 1),
        None
    );
    assert_eq!(base_matk_range(0), None);
    assert_eq!(base_hit(100, 1), None);
    assert_eq!(base_flee(1, 0), None);
    assert_eq!(al_heal(1, 1, 0), None);
    assert_eq!(al_heal(1, 1, 11), None);
    assert_eq!(highness_heal(1, 1, 0, 1), None);
    assert_eq!(highness_heal(1, 1, 1, 6), None);
}
