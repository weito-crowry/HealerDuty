/// Fixed-source passive and Signum Crucis formulas used by Phase 4-D.

pub fn divine_protection_soft_defense_bonus(base_level: u8, learned_rank: u8) -> u32 {
    if learned_rank == 0 {
        return 0;
    }
    let numerator = u64::from(base_level)
        .saturating_add(75)
        .saturating_mul(u64::from(learned_rank));
    ((numerator.saturating_add(12)) / 25).min(u64::from(u32::MAX)) as u32
}

pub fn demon_bane_attack_bonus(base_level: u8, learned_rank: u8) -> u32 {
    if learned_rank == 0 {
        return 0;
    }
    let numerator =
        u64::from(learned_rank).saturating_mul(u64::from(base_level).saturating_add(60));
    (numerator / 20).min(u64::from(u32::MAX)) as u32
}

pub fn signum_crucis_rate_basis_points(
    caster_base_level: u8,
    target_base_level: u8,
    skill_rank: u8,
) -> u32 {
    let percentage = 25_i32 + 4 * i32::from(skill_rank) + i32::from(caster_base_level)
        - i32::from(target_base_level);
    percentage.clamp(0, 100) as u32 * 100
}

#[cfg(test)]
mod tests {
    use super::{
        demon_bane_attack_bonus, divine_protection_soft_defense_bonus,
        signum_crucis_rate_basis_points,
    };

    #[test]
    fn divine_protection_uses_nearest_integer_after_multiplying_learned_rank() {
        assert_eq!(divine_protection_soft_defense_bonus(1, 1), 3);
        assert_eq!(divine_protection_soft_defense_bonus(99, 1), 7);
        assert_eq!(divine_protection_soft_defense_bonus(99, 10), 70);
        assert_eq!(divine_protection_soft_defense_bonus(99, 0), 0);
    }

    #[test]
    fn demon_bane_truncates_the_complete_positive_product() {
        assert_eq!(demon_bane_attack_bonus(1, 1), 3);
        assert_eq!(demon_bane_attack_bonus(99, 1), 7);
        assert_eq!(demon_bane_attack_bonus(99, 10), 79);
        assert_eq!(demon_bane_attack_bonus(99, 0), 0);
    }

    #[test]
    fn signum_rate_includes_level_difference_and_clamps_to_percentage_bounds() {
        assert_eq!(signum_crucis_rate_basis_points(1, 1, 1), 2_900);
        assert_eq!(signum_crucis_rate_basis_points(99, 1, 10), 10_000);
        assert_eq!(signum_crucis_rate_basis_points(1, 99, 1), 0);
    }
}
