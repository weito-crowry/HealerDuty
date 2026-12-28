use healer_duty_core::BaseStats;
use healer_duty_core::formulas::pre_renewal::{
    CombatValueRange, CombatantKind, DefenseComponents, EffectiveCombatStats, PhysicalAttackSource,
    StatAttackKind, apply_magic_defense, apply_physical_defense, effective_combat_stats,
    effective_matk_status_range, effective_stat_attack_component, magic_attack_components,
    magic_defense_components, matk_from_exclusive_offset, physical_attack_components,
    physical_defense_components, physical_defense_range, physical_defense_roll_bounds,
};

fn stats_with_weapon_bonus() -> EffectiveCombatStats {
    effective_combat_stats(
        BaseStats::new(99, 30, 20, 99, 20, 15),
        BaseStats::new(10, 0, 0, 5, 0, 0),
    )
    .expect("valid base stats")
}

#[test]
fn base_and_effective_stats_are_distinct_and_effective_stats_can_exceed_99() {
    let base = BaseStats::new(99, 30, 20, 99, 20, 15);
    let bonus = BaseStats::new(10, 0, 0, 5, 0, 0);
    let effective = effective_combat_stats(base, bonus).unwrap();

    assert_eq!(effective.strength(), 109);
    assert_eq!(effective.intelligence(), 104);
    assert_eq!(effective.vitality(), 30);

    assert!(effective_combat_stats(BaseStats::new(0, 1, 1, 1, 1, 1), bonus).is_none());
    assert!(effective_combat_stats(BaseStats::new(100, 1, 1, 1, 1, 1), bonus).is_none());
}

#[test]
fn effective_stat_attack_curve_handles_u32_extremes_in_wide_intermediates() {
    let stats = EffectiveCombatStats::new(u32::MAX, u32::MAX, 1, 1, u32::MAX, u32::MAX);
    let primary = u128::from(u32::MAX);
    let expected = primary + (primary / 10) * (primary / 10) + primary / 5 + primary / 5;
    assert_eq!(
        effective_stat_attack_component(StatAttackKind::Melee, stats),
        u64::try_from(expected).unwrap()
    );
}

#[test]
fn player_and_non_player_physical_attack_inputs_remain_distinct() {
    let weapon_attack = CombatValueRange::new(12, 18).unwrap();
    let melee = physical_attack_components(
        PhysicalAttackSource::PlayerWeapon {
            stats: stats_with_weapon_bonus(),
            kind: StatAttackKind::Melee,
            weapon_attack,
        },
        7,
    )
    .unwrap();
    // 109 + floor(109/10)^2 + floor(20/5) + floor(15/5) = 216.
    assert_eq!(melee.status_attack, 216);
    assert_eq!(melee.total_range, CombatValueRange::new(235, 241).unwrap());

    let ranged = physical_attack_components(
        PhysicalAttackSource::PlayerWeapon {
            stats: stats_with_weapon_bonus(),
            kind: StatAttackKind::Ranged,
            weapon_attack,
        },
        7,
    )
    .unwrap();
    // 20 + floor(20/10)^2 + floor(109/5) + floor(15/5) = 48.
    assert_eq!(ranged.status_attack, 48);
    assert_eq!(ranged.total_range, CombatValueRange::new(67, 73).unwrap());

    let non_player = physical_attack_components(
        PhysicalAttackSource::NonPlayer {
            content_attack: CombatValueRange::new(100, 140).unwrap(),
        },
        7,
    )
    .unwrap();
    assert_eq!(non_player.status_attack, 0);
    assert_eq!(
        non_player.total_range,
        CombatValueRange::new(107, 147).unwrap()
    );
}

#[test]
fn effective_matk_range_adds_numeric_inputs_after_integer_stat_curve() {
    let stats = stats_with_weapon_bonus();
    let status_range = effective_matk_status_range(stats);
    assert_eq!(status_range, CombatValueRange::new(300, 504).unwrap());

    let components = magic_attack_components(stats, 9, 3).unwrap();
    assert_eq!(components.status_range, status_range);
    assert_eq!(
        components.total_range,
        CombatValueRange::new(312, 516).unwrap()
    );

    assert_eq!(
        matk_from_exclusive_offset(components.total_range, 0),
        Some(312)
    );
    assert_eq!(
        matk_from_exclusive_offset(components.total_range, 203),
        Some(515)
    );
    assert_eq!(
        matk_from_exclusive_offset(components.total_range, 204),
        None
    );
    let fixed = CombatValueRange::new(7, 7).unwrap();
    assert_eq!(matk_from_exclusive_offset(fixed, 0), Some(7));
    assert_eq!(matk_from_exclusive_offset(fixed, 1), None);
    assert!(CombatValueRange::new(8, 7).is_none());
}

#[test]
fn player_and_non_player_vit_defense_use_their_own_random_boundaries() {
    let stats = EffectiveCombatStats::new(1, 99, 1, 104, 1, 1);
    let player_bounds = physical_defense_roll_bounds(CombatantKind::Player, 99);
    assert_eq!(player_bounds.maximum_roll, 35);
    assert!(player_bounds.maximum_is_inclusive);
    assert!(player_bounds.accepts(35));
    assert!(!player_bounds.accepts(36));

    let player_range = physical_defense_range(CombatantKind::Player, stats, 28);
    assert_eq!(player_range.soft_minimum, 78);
    assert_eq!(player_range.soft_maximum, 113);
    assert_eq!(
        physical_defense_components(CombatantKind::Player, stats, 28, 35)
            .unwrap()
            .soft,
        113
    );
    assert!(physical_defense_components(CombatantKind::Player, stats, 28, 36).is_none());

    let non_player_bounds = physical_defense_roll_bounds(CombatantKind::NonPlayer, 99);
    assert_eq!(non_player_bounds.maximum_roll, 16);
    assert!(!non_player_bounds.maximum_is_inclusive);
    assert!(non_player_bounds.accepts(15));
    assert!(!non_player_bounds.accepts(16));
    let non_player_range = physical_defense_range(CombatantKind::NonPlayer, stats, 28);
    assert_eq!(non_player_range.soft_minimum, 99);
    assert_eq!(non_player_range.soft_maximum, 114);
    assert_eq!(
        physical_defense_components(CombatantKind::NonPlayer, stats, 28, 15)
            .unwrap()
            .soft,
        114
    );
    assert!(physical_defense_components(CombatantKind::NonPlayer, stats, 28, 16).is_none());
}

#[test]
fn zero_width_non_player_defense_roll_is_a_deterministic_zero() {
    let bounds = physical_defense_roll_bounds(CombatantKind::NonPlayer, 19);
    assert_eq!(bounds.maximum_roll, 0);
    assert!(bounds.accepts(0));
    assert!(!bounds.accepts(1));

    let stats = EffectiveCombatStats::new(1, 19, 1, 10, 1, 1);
    let defense = physical_defense_components(CombatantKind::NonPlayer, stats, 0, 0).unwrap();
    assert_eq!(defense.soft, 19);
}

#[test]
fn magic_defense_keeps_hard_input_and_soft_stat_component_separate() {
    let stats = EffectiveCombatStats::new(109, 99, 20, 104, 20, 15);
    let defense = magic_defense_components(stats, 42);
    assert_eq!(defense.hard, 42);
    assert_eq!(defense.soft, 153);
}

#[test]
fn defense_application_truncates_hard_stage_before_subtracting_soft_stage() {
    let physical = apply_physical_defense(1_001, DefenseComponents { hard: 25, soft: 18 });
    assert_eq!(physical.after_hard, 750);
    assert_eq!(physical.after_soft, 732);

    let magic = apply_magic_defense(101, DefenseComponents { hard: 25, soft: 6 }).unwrap();
    assert_eq!(magic.after_hard, 75);
    assert_eq!(magic.after_soft, 69);

    let fully_blocked = apply_physical_defense(250, DefenseComponents { hard: 125, soft: 7 });
    assert_eq!(fully_blocked.after_hard, 0);
    assert_eq!(fully_blocked.after_soft, -7);
}

#[test]
fn base_attack_formula_remains_available_for_existing_phase_one_callers() {
    assert_eq!(
        effective_stat_attack_component(
            StatAttackKind::Melee,
            EffectiveCombatStats::new(40, 1, 1, 1, 15, 12),
        ),
        61
    );
}
