use super::{CLASSIC_BASE_LEVEL_MAX, CLASSIC_BASE_LEVEL_MIN, CLASSIC_STAT_MAX, CLASSIC_STAT_MIN};

/// `conf/battle/battle.conf`にある通常攻撃hit rateのdefault clamp。
pub const DEFAULT_MIN_HIT_RATE_PERCENT: u8 = 5;
pub const DEFAULT_MAX_HIT_RATE_PERCENT: u8 = 100;

/// status bonus適用前のBase Lv + DEXによるbase HITを計算する。
pub fn base_hit(base_level: u8, dexterity: u8) -> Option<u16> {
    if !is_classic_base_level(base_level) || !is_classic_stat(dexterity) {
        return None;
    }
    Some(u16::from(base_level) + u16::from(dexterity))
}

/// status bonus適用前のBase Lv + AGIによるbase FLEEを計算する。
pub fn base_flee(base_level: u8, agility: u8) -> Option<u16> {
    if !is_classic_base_level(base_level) || !is_classic_stat(agility) {
        return None;
    }
    Some(u16::from(base_level) + u16::from(agility))
}

/// Pre-RE通常攻撃の無修正hit rate `80 + HIT - FLEE`をdefault 5..=100%へclampする。
///
/// これはstandaloneの基準値だけを返す。server側はdefaultのtarget-count FLEE penaltyと
/// 条件付きskill、weapon、status modifierを適用してから最後にclampする。
pub fn default_normal_attack_hit_rate_percent(attacker_hit: u16, target_flee: u16) -> u8 {
    (80 + i32::from(attacker_hit) - i32::from(target_flee)).clamp(
        i32::from(DEFAULT_MIN_HIT_RATE_PERCENT),
        i32::from(DEFAULT_MAX_HIT_RATE_PERCENT),
    ) as u8
}

fn is_classic_stat(stat: u8) -> bool {
    (CLASSIC_STAT_MIN..=CLASSIC_STAT_MAX).contains(&stat)
}

fn is_classic_base_level(level: u8) -> bool {
    (CLASSIC_BASE_LEVEL_MIN..=CLASSIC_BASE_LEVEL_MAX).contains(&level)
}
