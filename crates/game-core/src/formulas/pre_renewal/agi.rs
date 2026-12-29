/// `AL_INCAGI` / `AL_DECAGI` AGI change per the fixed Pre-RE status handler.
pub fn al_agi_status_delta(rank: u8, increase: bool) -> Option<i32> {
    if !(1..=10).contains(&rank) {
        return None;
    }
    let amount = i32::from(rank) + 2;
    Some(if increase { amount } else { -amount })
}

/// DEC AGI chance after the fixed-source natural hard-MDEF resistance and 0.1% rounding.
///
/// Values above 10000 are preserved: the source compares a 0..9999 roll against the
/// post-resistance rate, so a rate at or above 10000 is guaranteed while MDEF can still
/// reduce a base chance above 100% before the comparison.
pub fn al_decagi_rate_basis_points(
    rank: u8,
    caster_base_level: u16,
    caster_effective_intelligence: u32,
    target_hard_mdef: u32,
) -> Option<u32> {
    if !(1..=10).contains(&rank) || caster_base_level == 0 {
        return None;
    }
    let base_percent = 50_u64
        + 3 * u64::from(rank)
        + (u64::from(caster_base_level) + u64::from(caster_effective_intelligence)) / 5;
    let raw_basis_points = base_percent.saturating_mul(100);
    // rAthena's default pc_max_status_def / mob_max_status_def is 100%;
    // Decrease AGI's fixed MDEF resistance is capped with the same natural-resist cap.
    let mdef_resistance = u64::from(target_hard_mdef.min(100)).saturating_mul(100);
    let rate = raw_basis_points.saturating_sub(mdef_resistance);
    let rounded = if rate == 0 {
        0
    } else {
        rate.div_ceil(10).saturating_mul(10)
    };
    Some(rounded.min(u64::from(u32::MAX)) as u32)
}

/// Pre-RE DEX cast reduction, quantized upward to the core's fixed tick grid.
pub fn dex_scaled_cast_ticks(base_ticks: u32, effective_dexterity: u32) -> u32 {
    if base_ticks == 0 || effective_dexterity >= 150 {
        return 0;
    }
    let base_milliseconds = u128::from(base_ticks) * 50;
    let source_milliseconds = base_milliseconds * u128::from(150 - effective_dexterity) / 150;
    source_milliseconds.div_ceil(50).min(u128::from(u32::MAX)) as u32
}

/// Converts the source's movement delay-rate adjustment into this project's m/s unit.
pub fn movement_speed_milli_mps(base_milli_mps: u32, speed_rate: i64) -> u32 {
    let speed_rate = speed_rate.clamp(40, i64::from(u16::MAX)) as u64;
    (u64::from(base_milli_mps) * 100 / speed_rate).min(u64::from(u32::MAX)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agi_delta_and_decagi_rate_match_rank_boundaries_and_mdef_rounding() {
        assert_eq!(al_agi_status_delta(1, true), Some(3));
        assert_eq!(al_agi_status_delta(10, false), Some(-12));
        assert_eq!(al_agi_status_delta(0, true), None);
        assert_eq!(al_agi_status_delta(11, false), None);
        assert_eq!(al_decagi_rate_basis_points(1, 1, 1, 0), Some(5_300));
        assert_eq!(al_decagi_rate_basis_points(10, 99, 100, 20), Some(9_900));
        assert_eq!(
            al_decagi_rate_basis_points(10, 99, 65_535, 0),
            Some(1_320_600)
        );
        assert_eq!(al_decagi_rate_basis_points(10, 99, 100, 100), Some(1_900));
        assert_eq!(al_decagi_rate_basis_points(10, 99, 100, 200), Some(1_900));
        assert_eq!(al_decagi_rate_basis_points(10, 99, 1, 100), Some(0));
    }

    #[test]
    fn dex_cast_quantization_and_move_rate_conversion_preserve_source_direction() {
        assert_eq!(dex_scaled_cast_ticks(20, 0), 20);
        assert_eq!(dex_scaled_cast_ticks(20, 75), 10);
        assert_eq!(dex_scaled_cast_ticks(20, 149), 1);
        assert_eq!(dex_scaled_cast_ticks(20, 150), 0);
        assert_eq!(movement_speed_milli_mps(6_000, 75), 8_000);
        assert_eq!(movement_speed_milli_mps(6_000, 125), 4_800);
        assert_eq!(movement_speed_milli_mps(u32::MAX, 0), u32::MAX);
    }

    #[test]
    fn demo_agi_skills_keep_all_ten_pre_renewal_ranks_and_opt_in_dex_only() {
        let content = crate::ContentPack::embedded_demo().unwrap();
        let increase = content.skill("al_incagi").unwrap();
        let decrease = content.skill("al_decagi").unwrap();
        assert_eq!(increase.max_rank(), 10);
        assert_eq!(decrease.max_rank(), 10);
        assert!(increase.dex_cast_reduction());
        assert!(decrease.dex_cast_reduction());
        assert_eq!(
            decrease.success_formula(),
            Some(crate::SkillSuccessFormula::PreRenewalDecreaseAgi)
        );
        assert!(!content.skill("al_heal").unwrap().dex_cast_reduction());
        assert!(
            !content
                .skill("custom_damage_blessing")
                .unwrap()
                .dex_cast_reduction()
        );
        for rank in 1..=10 {
            let increased = increase.rank_parameters(rank).unwrap();
            let decreased = decrease.rank_parameters(rank).unwrap();
            assert_eq!(increased.mana_cost(), 15 + 3 * u32::from(rank));
            assert_eq!(increased.hp_cost(), 15);
            assert_eq!(increased.cast_ticks(), 20);
            assert_eq!(increased.recovery_ticks(), 20);
            assert_eq!(increased.range_m(), 9);
            assert_eq!(
                increased.effect().duration_ticks(),
                20 * (40 + 20 * u32::from(rank))
            );
            assert_eq!(decreased.mana_cost(), 13 + 2 * u32::from(rank));
            assert_eq!(decreased.hp_cost(), 0);
            assert_eq!(decreased.cast_ticks(), 20);
            assert_eq!(decreased.recovery_ticks(), 20);
            assert_eq!(decreased.range_m(), 9);
            assert_eq!(
                decreased.effect().duration_ticks(),
                20 * (30 + 10 * u32::from(rank))
            );
        }
    }
}
