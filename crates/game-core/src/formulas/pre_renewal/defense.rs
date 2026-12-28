use super::stats::EffectiveCombatStats;

/// Playerと通常non-playerのPre-RE soft DEF random経路を区別する。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CombatantKind {
    Player,
    NonPlayer,
}

/// 乱数入力を検証するための上限。`maximum_is_inclusive`がfalseなら上限はexclusive。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DefenseRollBounds {
    pub maximum_roll: u64,
    pub maximum_is_inclusive: bool,
}

impl DefenseRollBounds {
    pub const fn accepts(self, roll: u64) -> bool {
        if self.maximum_is_inclusive {
            roll <= self.maximum_roll
        } else if self.maximum_roll == 0 {
            // [VIT/20]^2が0ならsourceは乱数を引かず、soft DEFはVITのまま。
            roll == 0
        } else {
            roll < self.maximum_roll
        }
    }
}

/// hard/soft defense componentsを分けて保持する。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DefenseComponents {
    pub hard: u64,
    pub soft: u64,
}

/// hard defense適用後とsoft defense適用後の中間damage。
///
/// 後段のminimum damage、refine/mastery、属性、skill、critical補正は適用しない。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DefenseDamageStages {
    pub after_hard: i128,
    pub after_soft: i128,
}

/// soft DEFのroll範囲と取り得るsoft DEF値の端点。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PhysicalDefenseRange {
    pub hard_defense: u64,
    pub soft_minimum: u64,
    pub soft_maximum: u64,
    pub roll_bounds: DefenseRollBounds,
}

/// Pre-RE physical soft DEFで使うrandom inputの境界を返す。
pub fn physical_defense_roll_bounds(
    kind: CombatantKind,
    effective_vitality: u32,
) -> DefenseRollBounds {
    let vitality = u64::from(effective_vitality);
    match kind {
        CombatantKind::Player => {
            let base_tenths = (3 * vitality) / 10;
            let random_maximum = ((vitality * vitality) / 150).saturating_sub(base_tenths + 1);
            DefenseRollBounds {
                maximum_roll: random_maximum,
                maximum_is_inclusive: true,
            }
        }
        CombatantKind::NonPlayer => {
            let random_width = (vitality / 20) * (vitality / 20);
            DefenseRollBounds {
                maximum_roll: random_width,
                maximum_is_inclusive: false,
            }
        }
    }
}

/// Pre-RE physical hard/soft DEF rangeを計算する。
///
/// player soft DEFは`floor(0.3*VIT) + [0..=r] + floor(0.5*VIT)`、
/// non-player soft DEFは`VIT + [0..r)`。rAthena defaultのsoft-defense rollのみを
/// 表し、status効果、囲まれpenalty、最終damage軽減は含めない。
pub fn physical_defense_range(
    kind: CombatantKind,
    stats: EffectiveCombatStats,
    hard_defense: u64,
) -> PhysicalDefenseRange {
    let vitality = u64::from(stats.vitality());
    let roll_bounds = physical_defense_roll_bounds(kind, stats.vitality());
    let soft_base = match kind {
        CombatantKind::Player => (3 * vitality) / 10 + vitality / 2,
        CombatantKind::NonPlayer => vitality,
    };
    let maximum_random = if roll_bounds.maximum_is_inclusive {
        roll_bounds.maximum_roll
    } else {
        roll_bounds.maximum_roll.saturating_sub(1)
    };

    PhysicalDefenseRange {
        hard_defense,
        soft_minimum: soft_base,
        soft_maximum: soft_base + maximum_random,
        roll_bounds,
    }
}

/// explicit random rollでPre-RE physical DEF componentsを計算する。
///
/// player roll上限はinclusive、non-player roll上限はexclusive。範囲外rollは`None`。
pub fn physical_defense_components(
    kind: CombatantKind,
    stats: EffectiveCombatStats,
    hard_defense: u64,
    random_roll: u64,
) -> Option<DefenseComponents> {
    let range = physical_defense_range(kind, stats, hard_defense);
    if !range.roll_bounds.accepts(random_roll) {
        return None;
    }

    let vitality = u64::from(stats.vitality());
    let soft_base = match kind {
        CombatantKind::Player => (3 * vitality) / 10 + vitality / 2,
        CombatantKind::NonPlayer => vitality,
    };
    Some(DefenseComponents {
        hard: hard_defense,
        soft: soft_base + random_roll,
    })
}

/// Pre-RE magic hard/soft MDEF componentsを計算する。
///
/// 全通常actorでsoft MDEFは`effective INT + floor(effective VIT / 2)`。
/// hard MDEFはequipmentまたはcontentから渡す数値入力で、この関数内では選択しない。
pub fn magic_defense_components(
    stats: EffectiveCombatStats,
    hard_magic_defense: u64,
) -> DefenseComponents {
    DefenseComponents {
        hard: hard_magic_defense,
        soft: u64::from(stats.intelligence()) + u64::from(stats.vitality()) / 2,
    }
}

/// Pre-RE physical defenseをhard割合軽減→soft減算の順で適用する。
///
/// hard DEFはsource defaultに合わせ100で上限処理する。最終damageの1以上clampは行わない。
pub fn apply_physical_defense(attack: u64, defense: DefenseComponents) -> DefenseDamageStages {
    let hard_defense = defense.hard.min(100);
    let after_hard = (i128::from(attack) * i128::from(100 - hard_defense)) / 100;
    DefenseDamageStages {
        after_hard,
        after_soft: after_hard - i128::from(defense.soft),
    }
}

/// Pre-RE magic defenseをhard割合軽減→soft減算の順で適用する。
///
/// sourceの整数除算を保ち、final minimum damage clampは行わない。中間値がi128へ収まらない
/// 数値入力は`None`を返す。
pub fn apply_magic_defense(
    magic_attack: u64,
    defense: DefenseComponents,
) -> Option<DefenseDamageStages> {
    let hard_multiplier = 100_i128 - i128::from(defense.hard);
    let after_hard = i128::from(magic_attack).checked_mul(hard_multiplier)? / 100;
    Some(DefenseDamageStages {
        after_hard,
        after_soft: after_hard.checked_sub(i128::from(defense.soft))?,
    })
}
