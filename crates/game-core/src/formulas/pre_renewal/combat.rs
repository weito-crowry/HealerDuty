use super::defense::CombatantKind;
use super::stats::EffectiveCombatStats;
use super::{CLASSIC_BASE_LEVEL_MAX, CLASSIC_BASE_LEVEL_MIN, CLASSIC_STAT_MAX, CLASSIC_STAT_MIN};

/// `conf/battle/battle.conf`にある通常攻撃hit rateのdefault clamp。
pub const DEFAULT_MIN_HIT_RATE_PERCENT: u8 = 5;
pub const DEFAULT_MAX_HIT_RATE_PERCENT: u8 = 100;
/// `battle.conf`のagi_penalty_count default。targeting actor数がこの値以上でpenaltyが始まる。
pub const DEFAULT_AGI_PENALTY_COUNT: u8 = 3;
/// defaultのPC FLEE penalty。thresholdを越える各count stepで10%を減らす。
pub const DEFAULT_AGI_PENALTY_PERCENT_PER_STEP: u8 = 10;
/// `battle.conf` enable_critical bit field default (PC | Mercenary)。
pub const DEFAULT_ENABLE_CRITICAL_MASK: u16 = 17;
/// `battle.conf` enable_perfect_flee bit field default (PC)。
pub const DEFAULT_ENABLE_PERFECT_FLEE_MASK: u16 = 1;
/// Critical/perfect-flee random range is `rnd() % 1000`, so 10 means 1%.
pub const THOUSANDTH_ROLL_EXCLUSIVE_MAX: u16 = 1_000;
/// Normal hit random range is `rnd() % 100`, so one point means 1%.
pub const PERCENT_ROLL_EXCLUSIVE_MAX: u8 = 100;
const MAX_STATUS_VALUE: u16 = i16::MAX as u16;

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

/// `BaseLevel + effective DEX`からPre-RE status HITを作る。
///
/// `EffectiveCombatStats`は装備等で99を越えたstatを保持する。rAthenaのstatus fieldと同じく
/// 結果は1..=i16::MAXへ収める。status/equipment bonus自体はこの関数へ重ねない。
pub fn effective_base_hit(base_level: u8, stats: EffectiveCombatStats) -> Option<u16> {
    if !is_classic_base_level(base_level) {
        return None;
    }
    Some(cap_status_value(
        u64::from(base_level) + u64::from(stats.dexterity()),
    ))
}

/// `BaseLevel + effective AGI`からPre-RE status FLEEを作る。
pub fn effective_base_flee(base_level: u8, stats: EffectiveCombatStats) -> Option<u16> {
    if !is_classic_base_level(base_level) {
        return None;
    }
    Some(cap_status_value(
        u64::from(base_level) + u64::from(stats.agility()),
    ))
}

/// defaultのtarget-count penaltyをFLEEへ適用する。
///
/// `attacker_count`は`unit_counttargeted(target)`が返すu8相当の人数。defaultではPlayer target
/// のみ対象。countが3なら1 stepとしてFLEE×90/100を整数切捨てし、以後1人ごとに10 point増える。
/// penalty適用後のFLEEは1以上。countが3未満またはtargetがNonPlayerなら変更しない。
pub fn default_target_flee_after_agi_penalty(
    target_kind: CombatantKind,
    target_flee: u16,
    attacker_count: u8,
) -> u16 {
    if target_kind != CombatantKind::Player || attacker_count < DEFAULT_AGI_PENALTY_COUNT {
        return target_flee;
    }

    let steps = i64::from(attacker_count) - i64::from(DEFAULT_AGI_PENALTY_COUNT) + 1;
    let remaining_percent = 100 - steps * i64::from(DEFAULT_AGI_PENALTY_PERCENT_PER_STEP);
    let adjusted = i64::from(target_flee) * remaining_percent / 100;
    adjusted.clamp(1, i64::from(u16::MAX)) as u16
}

/// Normal attack baseline hit rate after default PC-only crowd FLEE penalty and hitrate clamp.
pub fn normal_attack_hit_rate_percent(
    attacker_hit: u16,
    target_flee: u16,
    target_kind: CombatantKind,
    attacker_count: u8,
) -> u8 {
    let target_flee =
        default_target_flee_after_agi_penalty(target_kind, target_flee, attacker_count);
    default_normal_attack_hit_rate_percent(attacker_hit, target_flee)
}

/// rAthena's `rnd() % 100 < hitrate` test with an already-clamped hitrate.
///
/// `roll` must be in `0..100` and `hitrate` in the battle.conf default range `5..=100`.
pub fn normal_attack_hits_from_roll(hitrate_percent: u8, roll: u8) -> Option<bool> {
    if !(DEFAULT_MIN_HIT_RATE_PERCENT..=DEFAULT_MAX_HIT_RATE_PERCENT).contains(&hitrate_percent)
        || roll >= PERCENT_ROLL_EXCLUSIVE_MAX
    {
        return None;
    }
    Some(roll < hitrate_percent)
}

/// Default Pre-RE status CRI in thousandths for ordinary HealerDuty combatants.
///
/// Player CRI is `10 + floor(LUK * 10 / 3)`; ordinary non-player monsters have CRI disabled by
/// `enable_critical: 17` (PC|Mercenary). A caller supplying a nonzero non-player CRI must therefore
/// represent an explicitly enabled non-default actor type/configuration.
pub fn default_critical_rate_per_thousand(
    attacker_kind: CombatantKind,
    effective_luck: u32,
) -> u16 {
    if attacker_kind == CombatantKind::NonPlayer {
        return 0;
    }

    cap_status_value(10 + u64::from(effective_luck) * 10 / 3)
}

/// Calculates the normal-attack critical threshold after target LUK and PC critical defense.
///
/// `attacker_critical_per_thousand` is the attacker's already assembled status CRI (e.g. the
/// default helper above), before target-side shields. A non-PC attacker against a PC subtracts
/// `3 * target LUK`; all other PC/non-PC combinations subtract `2 * target LUK`. Then a PC target's
/// numeric `critical_defense_percent` is applied as `cri * (100 - defense) / 100`, with integer
/// division truncating toward zero. Non-PC targets ignore that PC-only field.
pub fn critical_rate_per_thousand(
    attacker_kind: CombatantKind,
    attacker_critical_per_thousand: u16,
    target_kind: CombatantKind,
    target_luck: u32,
    critical_defense_percent: u16,
) -> i64 {
    let target_luck_multiplier =
        if attacker_kind == CombatantKind::NonPlayer && target_kind == CombatantKind::Player {
            3
        } else {
            2
        };
    let mut critical =
        i64::from(attacker_critical_per_thousand) - i64::from(target_luck) * target_luck_multiplier;

    if target_kind == CombatantKind::Player {
        critical = critical * (100 - i64::from(critical_defense_percent)) / 100;
    }
    critical
}

/// rAthena's `rnd() % 1000 < cri` test. `rate` may be negative or exceed 1000 as in source.
pub fn critical_hits_from_roll(rate_per_thousand: i64, roll: u16) -> Option<bool> {
    if roll >= THOUSANDTH_ROLL_EXCLUSIVE_MAX {
        return None;
    }
    Some(i64::from(roll) < rate_per_thousand)
}

/// Default perfect-flee threshold (`flee2`) in thousandths.
///
/// PC `flee2` starts with its supplied pre-existing bonus, then adds effective LUK + 10. The
/// default `enable_perfect_flee: 1` enables this for PC targets only. The status field caps at
/// `i16::MAX`.
pub fn default_perfect_dodge_rate_per_thousand(
    target_kind: CombatantKind,
    effective_luck: u32,
    prior_flee2_per_thousand: u16,
) -> u16 {
    if target_kind == CombatantKind::NonPlayer {
        return 0;
    }

    cap_status_value(u64::from(prior_flee2_per_thousand) + u64::from(effective_luck) + 10)
}

/// rAthena's lucky-dodge test with an already assembled thousandth-rate.
pub fn perfect_dodge_from_roll(rate_per_thousand: u16, roll: u16) -> Option<bool> {
    if rate_per_thousand > MAX_STATUS_VALUE || roll >= THOUSANDTH_ROLL_EXCLUSIVE_MAX {
        return None;
    }
    Some(roll < rate_per_thousand)
}

/// Pre-RE通常攻撃の無修正hit rate `80 + HIT - FLEE`をdefault 5..=100%へclampする。
///
/// target-count penaltyを含まない既存公開APIとして保持する。defaultのPC-only target-count
/// FLEE penaltyを含む新APIは`normal_attack_hit_rate_percent`。skill、weapon、status modifierは
/// どちらにも含めない。
pub fn default_normal_attack_hit_rate_percent(attacker_hit: u16, target_flee: u16) -> u8 {
    (80 + i32::from(attacker_hit) - i32::from(target_flee)).clamp(
        i32::from(DEFAULT_MIN_HIT_RATE_PERCENT),
        i32::from(DEFAULT_MAX_HIT_RATE_PERCENT),
    ) as u8
}

fn cap_status_value(value: u64) -> u16 {
    value.clamp(1, u64::from(MAX_STATUS_VALUE)) as u16
}

fn is_classic_stat(stat: u8) -> bool {
    (CLASSIC_STAT_MIN..=CLASSIC_STAT_MAX).contains(&stat)
}

fn is_classic_base_level(level: u8) -> bool {
    (CLASSIC_BASE_LEVEL_MIN..=CLASSIC_BASE_LEVEL_MAX).contains(&level)
}
