use super::combat::{
    critical_hits_from_roll, critical_rate_per_thousand, normal_attack_hit_rate_percent,
    normal_attack_hits_from_roll, perfect_dodge_from_roll,
};
use super::defense::{
    CombatantKind, DefenseComponents, DefenseDamageStages, apply_physical_defense,
};
use super::stats::{CombatValueRange, PhysicalAttackComponents};

/// 通常の単発攻撃で成立した分岐。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NormalAttackKind {
    PerfectDodge,
    Miss,
    Hit,
    CriticalHit,
}

impl NormalAttackKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PerfectDodge => "perfect_dodge",
            Self::Miss => "miss",
            Self::Hit => "hit",
            Self::CriticalHit => "critical_hit",
        }
    }
}

/// 呼び出し側でstatusを合成した後の、通常Pre-RE攻撃に必要な数値入力。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NormalAttackInput {
    pub attacker_kind: CombatantKind,
    pub target_kind: CombatantKind,
    /// 対象側の人数FLEE penalty適用前に合成したstatus HIT。
    pub attacker_hit: u16,
    /// 対象側の人数penalty適用前に合成したstatus FLEE。
    pub target_flee: u16,
    /// 対象を攻撃中の人数。rAthena側のbyte-sized counterに対応する。
    pub target_attacker_count: u8,
    /// 攻撃側status CRI。千分率で10が1%。
    pub attacker_critical_per_thousand: u16,
    pub target_effective_luck: u32,
    /// 対象PCの`critical_def`入力。non-PC対象では無視する。
    pub target_critical_defense_percent: u16,
    /// 合成済み対象FLEE2。非0なら最初にperfect dodgeを抽選する。
    pub target_perfect_dodge_per_thousand: u16,
    /// Phase 3-Aのstatus/content attackとequipment値。
    pub attack: PhysicalAttackComponents,
    /// Phase 3-Aの対象physical hard/soft DEF。
    pub defense: DefenseComponents,
}

/// 1回の攻撃判定結果。dodge/missではdamageを持たない。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NormalAttackResolution {
    pub kind: NormalAttackKind,
    pub damage: Option<u64>,
    /// 命中時のDEF適用前damage。
    pub raw_damage: Option<u64>,
    /// non-critical hit時のみ保持する。criticalはhard/soft両方のDEFを無視する。
    pub defense_stages: Option<DefenseDamageStages>,
    /// 選択したweapon/content ATK値。criticalは乱数なしで最大値を選ぶ。
    pub weapon_attack_value: Option<u64>,
    pub hit_rate_percent: u8,
    pub critical_rate_per_thousand: i64,
    /// 呼び出し側の乱数列から消費した値の個数。
    pub random_values_consumed: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NormalAttackError {
    MissingRandomValue { consumed: usize },
    InvalidPerfectDodgeRate { rate_per_thousand: u16 },
    InvalidAttackRange,
    RandomRangeExceedsU32 { width: u64 },
    ArithmeticOverflow,
}

/// effective DEXとweapon ATKからplayer通常攻撃（非arrow）のweapon rangeを作る。
///
/// `None`は裸手/weapon itemなしでDEXを使う。`Some(level)`は古典weapon level補正
/// `(80 + 20 * level) / 100`を適用し、Pre-REで有効なlevelは呼び出し側が渡す。最大値は入力境界
/// として保持し、通常damage抽選はsourceと同じ上限exclusiveの幅`min + roll % (max - min)`を使う。
/// criticalは最大値を選択する。
pub fn player_normal_weapon_attack_range(
    effective_dexterity: u32,
    maximum_weapon_attack: u64,
    weapon_level: Option<u8>,
) -> CombatValueRange {
    let minimum = match weapon_level {
        Some(level) => {
            let factor = 80 + u128::from(level) * 20;
            u128::from(effective_dexterity) * factor / 100
        }
        None => u128::from(effective_dexterity),
    }
    .min(u128::from(maximum_weapon_attack)) as u64;

    CombatValueRange {
        minimum,
        maximum: maximum_weapon_attack,
    }
}

/// Pre-RE基礎damage pathに合わせ、ordinary non-player content ATK端点を正規化する。
///
/// content最小値が最大値を越えると最大値で固定する。両端が同じ場合はdamage rangeの乱数を
/// 消費しない。
pub fn non_player_normal_weapon_attack_range(
    content_attack_minimum: u64,
    content_attack_maximum: u64,
) -> CombatValueRange {
    CombatValueRange {
        minimum: content_attack_minimum.min(content_attack_maximum),
        maximum: content_attack_maximum,
    }
}

/// 明示された乱数値列で通常攻撃を解決する。
///
/// 乱数消費順は固定参照に合わせ、FLEE2非0ならperfect dodge、攻撃側CRI非0ならcritical、
/// non-critical時にhit、non-criticalの命中後に幅がある場合だけweapon/content range rollとする。
/// 各乱数値をsourceと同じmodulo（1000または100）で縮約し、global RNG stateは持たない。
/// multi-attack skill選択とskill固有補正はこの関数の外に置く。
pub fn resolve_normal_attack(
    input: NormalAttackInput,
    random_values: &[u32],
) -> Result<NormalAttackResolution, NormalAttackError> {
    if input.attack.supplied_attack.minimum > input.attack.supplied_attack.maximum {
        return Err(NormalAttackError::InvalidAttackRange);
    }
    let expected_minimum = input
        .attack
        .status_attack
        .checked_add(input.attack.supplied_attack.minimum)
        .and_then(|value| value.checked_add(input.attack.equipment_attack_bonus))
        .ok_or(NormalAttackError::ArithmeticOverflow)?;
    let expected_maximum = input
        .attack
        .status_attack
        .checked_add(input.attack.supplied_attack.maximum)
        .and_then(|value| value.checked_add(input.attack.equipment_attack_bonus))
        .ok_or(NormalAttackError::ArithmeticOverflow)?;
    if input.attack.total_range.minimum != expected_minimum
        || input.attack.total_range.maximum != expected_maximum
    {
        return Err(NormalAttackError::InvalidAttackRange);
    }
    let range_width = input.attack.supplied_attack.maximum - input.attack.supplied_attack.minimum;
    // u32 rolls can reach every offset in widths through 2^32. Wider ranges would silently
    // make their upper portion unreachable in the modulo-based source-compatible resolver.
    if range_width > u64::from(u32::MAX) + 1 {
        return Err(NormalAttackError::RandomRangeExceedsU32 { width: range_width });
    }
    if input.target_perfect_dodge_per_thousand > i16::MAX as u16 {
        return Err(NormalAttackError::InvalidPerfectDodgeRate {
            rate_per_thousand: input.target_perfect_dodge_per_thousand,
        });
    }

    let hit_rate_percent = normal_attack_hit_rate_percent(
        input.attacker_hit,
        input.target_flee,
        input.target_kind,
        input.target_attacker_count,
    );
    let critical_rate_per_thousand = critical_rate_per_thousand(
        input.attacker_kind,
        input.attacker_critical_per_thousand,
        input.target_kind,
        input.target_effective_luck,
        input.target_critical_defense_percent,
    );
    let mut stream = RandomStream::new(random_values);

    if input.target_perfect_dodge_per_thousand != 0 {
        let roll = stream.next_modulo(1_000)? as u16;
        if perfect_dodge_from_roll(input.target_perfect_dodge_per_thousand, roll)
            .expect("validated perfect-dodge rate and modulo roll")
        {
            return Ok(resolution(
                NormalAttackKind::PerfectDodge,
                None,
                None,
                None,
                None,
                hit_rate_percent,
                critical_rate_per_thousand,
                stream.consumed(),
            ));
        }
    }

    let critical = if input.attacker_critical_per_thousand != 0 {
        let roll = stream.next_modulo(1_000)? as u16;
        critical_hits_from_roll(critical_rate_per_thousand, roll)
            .expect("modulo roll is inside the critical roll domain")
    } else {
        false
    };

    if critical {
        let weapon_attack_value = input.attack.supplied_attack.maximum;
        let raw_damage = compose_attack_value(input.attack, weapon_attack_value)?;
        return Ok(resolution(
            NormalAttackKind::CriticalHit,
            Some(raw_damage.max(1)),
            Some(raw_damage),
            None,
            Some(weapon_attack_value),
            hit_rate_percent,
            critical_rate_per_thousand,
            stream.consumed(),
        ));
    }

    let roll = stream.next_modulo(100)? as u8;
    if !normal_attack_hits_from_roll(hit_rate_percent, roll)
        .expect("clamped hit rate and modulo roll are valid")
    {
        return Ok(resolution(
            NormalAttackKind::Miss,
            None,
            None,
            None,
            None,
            hit_rate_percent,
            critical_rate_per_thousand,
            stream.consumed(),
        ));
    }

    let range = input.attack.supplied_attack;
    let width = range.maximum - range.minimum;
    let weapon_attack_value = if width == 0 {
        range.minimum
    } else {
        range.minimum + stream.next_modulo(width)?
    };
    let raw_damage = compose_attack_value(input.attack, weapon_attack_value)?;
    let defense_stages = apply_physical_defense(raw_damage, input.defense);
    let damage = positive_damage(defense_stages.after_soft);

    Ok(resolution(
        NormalAttackKind::Hit,
        Some(damage),
        Some(raw_damage),
        Some(defense_stages),
        Some(weapon_attack_value),
        hit_rate_percent,
        critical_rate_per_thousand,
        stream.consumed(),
    ))
}

fn compose_attack_value(
    attack: PhysicalAttackComponents,
    supplied_attack_value: u64,
) -> Result<u64, NormalAttackError> {
    attack
        .status_attack
        .checked_add(supplied_attack_value)
        .and_then(|value| value.checked_add(attack.equipment_attack_bonus))
        .ok_or(NormalAttackError::ArithmeticOverflow)
}

fn positive_damage(after_soft_defense: i128) -> u64 {
    if after_soft_defense <= 1 {
        1
    } else {
        after_soft_defense as u64
    }
}

fn resolution(
    kind: NormalAttackKind,
    damage: Option<u64>,
    raw_damage: Option<u64>,
    defense_stages: Option<DefenseDamageStages>,
    weapon_attack_value: Option<u64>,
    hit_rate_percent: u8,
    critical_rate_per_thousand: i64,
    random_values_consumed: usize,
) -> NormalAttackResolution {
    NormalAttackResolution {
        kind,
        damage,
        raw_damage,
        defense_stages,
        weapon_attack_value,
        hit_rate_percent,
        critical_rate_per_thousand,
        random_values_consumed,
    }
}

struct RandomStream<'a> {
    values: &'a [u32],
    consumed: usize,
}

impl<'a> RandomStream<'a> {
    const fn new(values: &'a [u32]) -> Self {
        Self {
            values,
            consumed: 0,
        }
    }

    fn next_modulo(&mut self, width: u64) -> Result<u64, NormalAttackError> {
        let value = self.values.get(self.consumed).copied().ok_or(
            NormalAttackError::MissingRandomValue {
                consumed: self.consumed,
            },
        )?;
        self.consumed += 1;
        Ok(u64::from(value) % width)
    }

    const fn consumed(&self) -> usize {
        self.consumed
    }
}
