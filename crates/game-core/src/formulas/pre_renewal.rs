//! 固定rAthena Pre-Renewal revisionと照合したstandalone/experimental式。
//!
//! 関数が返すのは明記した基礎成分だけで、完全なキャラクターステータスや
//! 戦闘結果を計算するものではない。

mod acolyte;
mod agi;
mod attack;
mod attributes;
mod combat;
mod defense;
mod element;
mod healing;
mod stats;
mod timing;

pub use acolyte::{
    demon_bane_attack_bonus, divine_protection_soft_defense_bonus, signum_crucis_rate_basis_points,
};
pub use agi::{
    al_agi_status_delta, al_decagi_rate_basis_points, dex_scaled_cast_ticks,
    movement_speed_milli_mps,
};
pub use attack::{
    NormalAttackError, NormalAttackInput, NormalAttackKind, NormalAttackResolution,
    non_player_normal_weapon_attack_range, player_normal_weapon_attack_range,
    resolve_normal_attack,
};
pub use attributes::{
    CLASSIC_BASE_LEVEL_MAX, CLASSIC_BASE_LEVEL_MIN, CLASSIC_INITIAL_STAT_POINTS, CLASSIC_STAT_MAX,
    CLASSIC_STAT_MIN, base_level_stat_points_to_gain, stat_point_cost_to_raise,
    total_base_stat_points_at_level,
};
pub use combat::{
    DEFAULT_AGI_PENALTY_COUNT, DEFAULT_AGI_PENALTY_PERCENT_PER_STEP, DEFAULT_ENABLE_CRITICAL_MASK,
    DEFAULT_ENABLE_PERFECT_FLEE_MASK, DEFAULT_MAX_HIT_RATE_PERCENT, DEFAULT_MIN_HIT_RATE_PERCENT,
    PERCENT_ROLL_EXCLUSIVE_MAX, THOUSANDTH_ROLL_EXCLUSIVE_MAX, base_flee, base_hit,
    critical_hits_from_roll, critical_rate_per_thousand, default_critical_rate_per_thousand,
    default_normal_attack_hit_rate_percent, default_perfect_dodge_rate_per_thousand,
    default_target_flee_after_agi_penalty, effective_base_flee, effective_base_hit,
    normal_attack_hit_rate_percent, normal_attack_hits_from_roll, perfect_dodge_from_roll,
};
pub use defense::{
    CombatantKind, DefenseComponents, DefenseDamageStages, DefenseRollBounds, PhysicalDefenseRange,
    apply_magic_defense, apply_physical_defense, magic_defense_components,
    physical_defense_components, physical_defense_range, physical_defense_roll_bounds,
};
pub use element::{holy_attribute_damage, holy_attribute_multiplier_basis_points};
pub use healing::{
    AL_HEAL_MAX_LEVEL, HIGHNESS_HEAL_MAX_LEVEL, HealCalculation, al_heal, highness_heal,
};
pub use stats::{
    CombatValueRange, EffectiveCombatStats, MagicAttackComponents, MagicAttackRange,
    PhysicalAttackComponents, PhysicalAttackSource, StatAttackKind, base_matk_range,
    effective_combat_stats, effective_matk_status_range, effective_stat_attack_component,
    magic_attack_components, matk_from_exclusive_offset, physical_attack_components,
    stat_attack_component,
};
pub use timing::{
    AttackCadence, DEFAULT_MAX_PLAYER_ASPD, MAX_ATTACK_DELAY_MILLISECONDS, MAX_REFERENCE_ASPD,
    MIN_NON_PLAYER_ATTACK_DELAY_MILLISECONDS, MIN_REFERENCE_ASPD, NonPlayerAttackTiming,
    PlayerAttackTiming, classic_aspd_interval_milliseconds, non_player_attack_timing,
    player_attack_timing,
};
