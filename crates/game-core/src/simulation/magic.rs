use crate::formulas::pre_renewal::{
    CombatValueRange, DefenseComponents, EffectiveCombatStats, MagicAttackComponents,
    apply_magic_defense, magic_attack_components, matk_from_exclusive_offset,
};
use crate::{CombatRejectionReason, EntityId};

use super::normal_attack::{RNG_GAMMA, mix64};

const MAX_U32_ROLL_WIDTH: u64 = 1_u64 << 32;
const MAGIC_ROLL_TAG: u64 = 0xA076_1D64_78BD_642F;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum MagicDamageError {
    InvalidMatkRange,
    MatkRangeTooWide,
    InvalidMatkOffset,
    SkillAmountOverflow,
    DefenseArithmeticOverflow,
    FinalDamageOutOfRange,
}

impl From<MagicDamageError> for CombatRejectionReason {
    fn from(_: MagicDamageError) -> Self {
        Self::CombatFormulaOutOfRange
    }
}

pub(super) fn magic_attack_components_for_stats(
    stats: EffectiveCombatStats,
    weapon_matk: u64,
    equipment_matk_bonus: u64,
) -> Result<MagicAttackComponents, MagicDamageError> {
    magic_attack_components(stats, weapon_matk, equipment_matk_bonus)
        .ok_or(MagicDamageError::SkillAmountOverflow)
}

pub(super) fn deterministic_matk_offset(
    tick: u64,
    actor: EntityId,
    target: EntityId,
    skill_id: &str,
    skill_rank: u8,
    range: CombatValueRange,
) -> Result<u64, MagicDamageError> {
    let width = range
        .maximum()
        .checked_sub(range.minimum())
        .ok_or(MagicDamageError::InvalidMatkRange)?;
    if width == 0 {
        return Ok(0);
    }
    if width > MAX_U32_ROLL_WIDTH {
        return Err(MagicDamageError::MatkRangeTooWide);
    }

    let skill_hash = skill_id
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3)
        });
    let seed = tick.rotate_left(7)
        ^ actor.as_u64().rotate_left(23)
        ^ target.as_u64().rotate_left(41)
        ^ skill_hash.rotate_left(13)
        ^ u64::from(skill_rank).rotate_left(53)
        ^ MAGIC_ROLL_TAG;
    let roll = mix64(seed.wrapping_add(RNG_GAMMA)) as u32;
    Ok(u64::from(roll) % width)
}

pub(super) fn resolve_pre_renewal_magic_damage(
    attack: MagicAttackComponents,
    defense: DefenseComponents,
    effect_amount: u32,
    power_basis_points: u32,
    flat_amount: u32,
    offset: u64,
) -> Result<u32, MagicDamageError> {
    let rolled_matk = matk_from_exclusive_offset(attack.total_range, offset)
        .ok_or(MagicDamageError::InvalidMatkOffset)?;
    let skill_amount = u128::from(rolled_matk)
        .checked_add(u128::from(effect_amount))
        .ok_or(MagicDamageError::SkillAmountOverflow)?;
    let scaled = skill_amount
        .checked_mul(u128::from(power_basis_points))
        .ok_or(MagicDamageError::SkillAmountOverflow)?
        / 10_000;
    let raw_damage = scaled
        .checked_add(u128::from(flat_amount))
        .ok_or(MagicDamageError::SkillAmountOverflow)?;
    let raw_damage =
        u64::try_from(raw_damage).map_err(|_| MagicDamageError::SkillAmountOverflow)?;
    let stages = apply_magic_defense(raw_damage, defense)
        .ok_or(MagicDamageError::DefenseArithmeticOverflow)?;
    let final_damage = stages.after_soft.max(1);
    u32::try_from(final_damage).map_err(|_| MagicDamageError::FinalDamageOutOfRange)
}

#[cfg(test)]
mod tests {
    use super::{
        MagicDamageError, deterministic_matk_offset, magic_attack_components_for_stats,
        resolve_pre_renewal_magic_damage,
    };
    use crate::formulas::pre_renewal::{
        CombatValueRange, DefenseComponents, EffectiveCombatStats, apply_magic_defense,
        magic_defense_components, matk_from_exclusive_offset,
    };
    use crate::{CombatRejectionReason, EntityId};

    fn stats(intelligence: u32, vitality: u32) -> EffectiveCombatStats {
        EffectiveCombatStats::new(1, vitality, 1, intelligence, 1, 1)
    }

    #[test]
    fn magic_damage_uses_exclusive_matk_range_then_soft_mdef_and_final_minimum() {
        let attacker = stats(104, 1);
        let target = stats(104, 99);
        let attack = magic_attack_components_for_stats(attacker, 0, 0).unwrap();
        assert_eq!(attack.total_range, CombatValueRange::new(300, 504).unwrap());
        assert_eq!(matk_from_exclusive_offset(attack.total_range, 0), Some(300));
        assert_eq!(
            matk_from_exclusive_offset(attack.total_range, 203),
            Some(503)
        );
        assert_eq!(matk_from_exclusive_offset(attack.total_range, 204), None);

        let damage = resolve_pre_renewal_magic_damage(
            attack,
            magic_defense_components(target, 25),
            20,
            10_000,
            0,
            0,
        )
        .unwrap();
        assert_eq!(damage, 87);
    }

    #[test]
    fn weapon_and_equipment_matk_are_added_to_both_exclusive_range_endpoints() {
        let attack = magic_attack_components_for_stats(stats(104, 1), 9, 3).unwrap();
        assert_eq!(
            attack.status_range,
            CombatValueRange::new(300, 504).unwrap()
        );
        assert_eq!(attack.total_range, CombatValueRange::new(312, 516).unwrap());
        assert_eq!(
            matk_from_exclusive_offset(attack.total_range, 203),
            Some(515)
        );
        assert_eq!(matk_from_exclusive_offset(attack.total_range, 204), None);
    }

    #[test]
    fn hard_mdef_above_one_hundred_keeps_negative_intermediate_before_minimum() {
        let attack = crate::formulas::pre_renewal::MagicAttackComponents {
            status_range: CombatValueRange::new(100, 100).unwrap(),
            weapon_matk: 0,
            equipment_matk_bonus: 0,
            total_range: CombatValueRange::new(100, 100).unwrap(),
        };
        let defense = DefenseComponents { hard: 101, soft: 0 };
        let stages = apply_magic_defense(100, defense).unwrap();
        assert_eq!(stages.after_hard, -1);
        assert_eq!(stages.after_soft, -1);
        assert_eq!(
            resolve_pre_renewal_magic_damage(attack, defense, 0, 10_000, 0, 0),
            Ok(1)
        );
        assert_eq!(
            apply_magic_defense(99, defense).unwrap().after_hard,
            0,
            "negative integer division truncates toward zero before the final minimum"
        );
    }

    #[test]
    fn mdef_overflow_and_component_overflow_return_a_mapped_combat_error() {
        assert!(magic_attack_components_for_stats(stats(104, 1), u64::MAX, 1).is_err());
        let huge_attack = crate::formulas::pre_renewal::MagicAttackComponents {
            status_range: CombatValueRange::new(0, 0).unwrap(),
            weapon_matk: u64::MAX,
            equipment_matk_bonus: 0,
            total_range: CombatValueRange::new(u64::MAX, u64::MAX).unwrap(),
        };
        assert_eq!(
            resolve_pre_renewal_magic_damage(
                huge_attack,
                DefenseComponents { hard: 0, soft: 0 },
                0,
                u32::MAX,
                0,
                0,
            ),
            Err(MagicDamageError::SkillAmountOverflow)
        );
        assert!(
            apply_magic_defense(
                u64::MAX,
                DefenseComponents {
                    hard: u64::MAX,
                    soft: 0,
                }
            )
            .is_none()
        );
        assert_eq!(
            CombatRejectionReason::from(MagicDamageError::DefenseArithmeticOverflow),
            CombatRejectionReason::CombatFormulaOutOfRange
        );
    }

    #[test]
    fn u32_roll_domain_accepts_width_two_to_the_32_and_rejects_the_next_value() {
        let actor = EntityId::from_raw(1);
        let target = EntityId::from_raw(2);
        let valid_range = CombatValueRange::new(0, 1_u64 << 32).unwrap();
        let first =
            deterministic_matk_offset(7, actor, target, "magic_bolt", 1, valid_range).unwrap();
        let repeated =
            deterministic_matk_offset(7, actor, target, "magic_bolt", 1, valid_range).unwrap();
        assert_eq!(first, repeated);
        assert!(first <= u64::from(u32::MAX));

        let too_wide = CombatValueRange::new(0, (1_u64 << 32) + 1).unwrap();
        assert_eq!(
            deterministic_matk_offset(7, actor, target, "magic_bolt", 1, too_wide),
            Err(MagicDamageError::MatkRangeTooWide)
        );
    }

    #[test]
    fn final_damage_must_fit_the_existing_u32_damage_path() {
        let too_large = u64::from(u32::MAX) + 1;
        let attack = crate::formulas::pre_renewal::MagicAttackComponents {
            status_range: CombatValueRange::new(too_large, too_large).unwrap(),
            weapon_matk: 0,
            equipment_matk_bonus: 0,
            total_range: CombatValueRange::new(too_large, too_large).unwrap(),
        };
        assert_eq!(
            resolve_pre_renewal_magic_damage(
                attack,
                DefenseComponents { hard: 0, soft: 0 },
                0,
                10_000,
                0,
                0,
            ),
            Err(MagicDamageError::FinalDamageOutOfRange)
        );
    }
}
