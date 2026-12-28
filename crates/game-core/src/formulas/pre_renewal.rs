//! 固定rAthena Pre-Renewal revisionと照合したstandalone/experimental式。
//!
//! 関数が返すのは明記した基礎成分だけで、完全なキャラクターステータスや
//! 戦闘結果を計算するものではない。

mod attributes;
mod combat;
mod defense;
mod healing;
mod stats;
mod timing;

pub use attributes::{
    CLASSIC_BASE_LEVEL_MAX, CLASSIC_BASE_LEVEL_MIN, CLASSIC_INITIAL_STAT_POINTS, CLASSIC_STAT_MAX,
    CLASSIC_STAT_MIN, base_level_stat_points_to_gain, stat_point_cost_to_raise,
    total_base_stat_points_at_level,
};
pub use combat::{
    DEFAULT_MAX_HIT_RATE_PERCENT, DEFAULT_MIN_HIT_RATE_PERCENT, base_flee, base_hit,
    default_normal_attack_hit_rate_percent,
};
pub use defense::{
    CombatantKind, DefenseComponents, DefenseDamageStages, DefenseRollBounds, PhysicalDefenseRange,
    apply_magic_defense, apply_physical_defense, magic_defense_components,
    physical_defense_components, physical_defense_range, physical_defense_roll_bounds,
};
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
pub use timing::{MAX_REFERENCE_ASPD, MIN_REFERENCE_ASPD, classic_aspd_interval_milliseconds};
