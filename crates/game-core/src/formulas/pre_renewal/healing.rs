use super::{CLASSIC_BASE_LEVEL_MAX, CLASSIC_BASE_LEVEL_MIN, CLASSIC_STAT_MAX, CLASSIC_STAT_MIN};

/// 固定Pre-RE skill databaseにある各skillの最大rank。
pub const AL_HEAL_MAX_LEVEL: u8 = 10;
pub const HIGHNESS_HEAL_MAX_LEVEL: u8 = 5;

/// target、class、status modifier適用前の基礎回復量とSP費用。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HealCalculation {
    pub amount: u32,
    pub sp_cost: u16,
}

/// 使用rankを指定したPre-RE `AL_HEAL`の基礎計算。
///
/// 固定sourceで`AL_HEAL`が使うのはdefault skill formula。
/// 後段係数`(17 + 3 * level) / 10`は`AL_HEAL`でなく`AB_HIGHNESSHEAL`に属する。
pub fn al_heal(
    base_level: u8,
    effective_intelligence: u16,
    cast_level: u8,
) -> Option<HealCalculation> {
    if !is_classic_base_level(base_level)
        || effective_intelligence == 0
        || !(1..=AL_HEAL_MAX_LEVEL).contains(&cast_level)
    {
        return None;
    }

    let base = (u32::from(base_level) + u32::from(effective_intelligence)) / 8;
    let amount = base * (4 + 8 * u32::from(cast_level));
    Some(HealCalculation {
        amount,
        sp_cost: 10 + 3 * u16::from(cast_level),
    })
}

/// 習得済み`AL_HEAL` rankと、別途指定する`AB_HIGHNESSHEAL`の使用rankから
/// Pre-RE `AB_HIGHNESSHEAL`を計算する。
///
/// source同様、base formulaの後と使用rank係数の後にそれぞれ整数除算する。
/// `AL_HEAL`とは別skillの計算であり、そのformulaを置き換えない。
pub fn highness_heal(
    base_level: u8,
    intelligence: u8,
    learned_heal_level: u8,
    cast_level: u8,
) -> Option<HealCalculation> {
    if !is_classic_base_level(base_level)
        || !is_classic_stat(intelligence)
        || !(1..=AL_HEAL_MAX_LEVEL).contains(&learned_heal_level)
        || !(1..=HIGHNESS_HEAL_MAX_LEVEL).contains(&cast_level)
    {
        return None;
    }

    let base = (u32::from(base_level) + u32::from(intelligence)) / 8;
    let learned_heal_component = base * (4 + 8 * u32::from(learned_heal_level));
    let amount = learned_heal_component * (17 + 3 * u32::from(cast_level)) / 10;
    Some(HealCalculation {
        amount,
        sp_cost: 70 + 30 * (u16::from(cast_level) - 1),
    })
}

fn is_classic_stat(stat: u8) -> bool {
    (CLASSIC_STAT_MIN..=CLASSIC_STAT_MAX).contains(&stat)
}

fn is_classic_base_level(level: u8) -> bool {
    (CLASSIC_BASE_LEVEL_MIN..=CLASSIC_BASE_LEVEL_MAX).contains(&level)
}
