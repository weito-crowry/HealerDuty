use super::{CLASSIC_BASE_LEVEL_MAX, CLASSIC_BASE_LEVEL_MIN, CLASSIC_STAT_MAX, CLASSIC_STAT_MIN};

/// playerのbase ATK成分に使うprimary stat curveを選ぶ。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatAttackKind {
    Melee,
    Ranged,
}

/// equipmentや他のbonusを適用する前の、stat由来MATK min/max。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MagicAttackRange {
    pub minimum: u16,
    pub maximum: u16,
}

/// `conf/battle/battle.conf`にある通常攻撃hit rateのdefault clamp。
pub const DEFAULT_MIN_HIT_RATE_PERCENT: u8 = 5;
pub const DEFAULT_MAX_HIT_RATE_PERCENT: u8 = 100;

/// playerのstat由来base ATK成分を計算する。
///
/// meleeはSTR、ranged weaponはDEXをprimary statにする。primary curveは
/// `primary + floor(primary / 10)^2`で、`floor(secondary / 5)`と
/// `floor(LUK / 5)`を足す。weapon ATK、refinement、variance、modifierは含めない。
pub fn stat_attack_component(
    kind: StatAttackKind,
    strength: u8,
    dexterity: u8,
    luck: u8,
) -> Option<u16> {
    if !is_classic_stat(strength) || !is_classic_stat(dexterity) || !is_classic_stat(luck) {
        return None;
    }

    let (primary, secondary) = match kind {
        StatAttackKind::Melee => (strength, dexterity),
        StatAttackKind::Ranged => (dexterity, strength),
    };
    let primary = u16::from(primary);
    let secondary = u16::from(secondary);
    let luck = u16::from(luck);
    let decade = primary / 10;

    Some(primary + decade * decade + secondary / 5 + luck / 5)
}

/// stat由来MATK min/max成分を計算する。
pub fn base_matk_range(intelligence: u8) -> Option<MagicAttackRange> {
    if !is_classic_stat(intelligence) {
        return None;
    }

    let intelligence = u16::from(intelligence);
    let minimum_step = intelligence / 7;
    let maximum_step = intelligence / 5;
    Some(MagicAttackRange {
        minimum: intelligence + minimum_step * minimum_step,
        maximum: intelligence + maximum_step * maximum_step,
    })
}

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
