use crate::progression::{BaseStat, BaseStats};

const CLASSIC_STAT_MIN: u16 = 1;
const CLASSIC_STAT_MAX: u16 = 99;

/// playerのstatus ATKに使うprimary stat curveを選ぶ。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatAttackKind {
    Melee,
    Ranged,
}

/// status由来MATK min/max。既存Phase 1-A APIの型を維持する。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MagicAttackRange {
    pub minimum: u16,
    pub maximum: u16,
}

/// 装備値を加える前のstatus由来成分を含む数値区間。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CombatValueRange {
    pub minimum: u64,
    pub maximum: u64,
}

impl CombatValueRange {
    /// inclusiveな数値区間を作る。逆順の範囲は受け付けない。
    pub const fn new(minimum: u64, maximum: u64) -> Option<Self> {
        if minimum <= maximum {
            Some(Self { minimum, maximum })
        } else {
            None
        }
    }

    pub const fn minimum(self) -> u64 {
        self.minimum
    }

    pub const fn maximum(self) -> u64 {
        self.maximum
    }
}

/// 補正適用後の能力値。base statの上限99を適用しない。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectiveCombatStats {
    strength: u32,
    vitality: u32,
    agility: u32,
    intelligence: u32,
    dexterity: u32,
    luck: u32,
}

impl EffectiveCombatStats {
    /// すでに合成済みのeffective statを受け取る。99超の値も保持する。
    pub const fn new(
        strength: u32,
        vitality: u32,
        agility: u32,
        intelligence: u32,
        dexterity: u32,
        luck: u32,
    ) -> Self {
        Self {
            strength,
            vitality,
            agility,
            intelligence,
            dexterity,
            luck,
        }
    }

    pub const fn get(self, stat: BaseStat) -> u32 {
        match stat {
            BaseStat::Strength => self.strength,
            BaseStat::Vitality => self.vitality,
            BaseStat::Agility => self.agility,
            BaseStat::Intelligence => self.intelligence,
            BaseStat::Dexterity => self.dexterity,
            BaseStat::Luck => self.luck,
        }
    }

    pub const fn strength(self) -> u32 {
        self.strength
    }

    pub const fn vitality(self) -> u32 {
        self.vitality
    }

    pub const fn agility(self) -> u32 {
        self.agility
    }

    pub const fn intelligence(self) -> u32 {
        self.intelligence
    }

    pub const fn dexterity(self) -> u32 {
        self.dexterity
    }

    pub const fn luck(self) -> u32 {
        self.luck
    }
}

/// 1..=99のbase statsと非負bonusからeffective statsを合成する。
///
/// bonusは既存`BaseStats`と同じu16の数値入力契約を使う。effective statは加算後に
/// 99で切らず、装備・status補正で99を超えられる。
pub fn effective_combat_stats(base: BaseStats, bonus: BaseStats) -> Option<EffectiveCombatStats> {
    if BaseStat::ALL.into_iter().any(|stat| {
        let value = base.get(stat);
        !(CLASSIC_STAT_MIN..=CLASSIC_STAT_MAX).contains(&value)
    }) {
        return None;
    }

    let effective = |stat| u32::from(base.get(stat)) + u32::from(bonus.get(stat));
    Some(EffectiveCombatStats::new(
        effective(BaseStat::Strength),
        effective(BaseStat::Vitality),
        effective(BaseStat::Agility),
        effective(BaseStat::Intelligence),
        effective(BaseStat::Dexterity),
        effective(BaseStat::Luck),
    ))
}

/// base statだけを使うPhase 1-A API。
///
/// melee: `STR + floor(STR/10)^2 + floor(DEX/5) + floor(LUK/5)`。
/// rangedはSTRとDEXの主曲線を交換する。
pub fn stat_attack_component(
    kind: StatAttackKind,
    strength: u8,
    dexterity: u8,
    luck: u8,
) -> Option<u16> {
    if !is_classic_stat(strength) || !is_classic_stat(dexterity) || !is_classic_stat(luck) {
        return None;
    }

    Some(stat_attack_curve(
        kind,
        u32::from(strength),
        u32::from(dexterity),
        u32::from(luck),
    ) as u16)
}

/// 補正後status statからPre-REのstatus ATK componentを計算する。
pub fn effective_stat_attack_component(kind: StatAttackKind, stats: EffectiveCombatStats) -> u64 {
    stat_attack_curve(kind, stats.strength(), stats.dexterity(), stats.luck())
}

fn stat_attack_curve(kind: StatAttackKind, strength: u32, dexterity: u32, luck: u32) -> u64 {
    let (primary, secondary) = match kind {
        StatAttackKind::Melee => (strength, dexterity),
        StatAttackKind::Ranged => (dexterity, strength),
    };
    let primary = u128::from(primary);
    let total = primary
        + (primary / 10) * (primary / 10)
        + u128::from(secondary) / 5
        + u128::from(luck) / 5;
    u64::try_from(total).expect("u32 combat stats produce an attack component within u64")
}

/// base statだけを使うPhase 1-Aのstatus MATK range。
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

/// effective INTから補正を加える前のPre-RE status MATK rangeを計算する。
pub fn effective_matk_status_range(stats: EffectiveCombatStats) -> CombatValueRange {
    let intelligence = u64::from(stats.intelligence());
    CombatValueRange {
        minimum: intelligence + (intelligence / 7) * (intelligence / 7),
        maximum: intelligence + (intelligence / 5) * (intelligence / 5),
    }
}

/// player weaponと通常の非player content入力の差を明示する。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PhysicalAttackSource {
    /// status ATK curveと呼び出し元が解決したweapon ATK range。
    PlayerWeapon {
        stats: EffectiveCombatStats,
        kind: StatAttackKind,
        weapon_attack: CombatValueRange,
    },
    /// 通常monsterなど。status ATK curveを適用せず、content由来rangeを使う。
    NonPlayer { content_attack: CombatValueRange },
}

/// ATKのstatus/weapon-content/equipment componentsを保持する。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PhysicalAttackComponents {
    pub status_attack: u64,
    pub supplied_attack: CombatValueRange,
    pub equipment_attack_bonus: u64,
    pub total_range: CombatValueRange,
}

/// Pre-RE物理ATKの数値componentを組み立てる。
///
/// status成分は先に整数除算済み。各成分をstatus、weapon/content、flat equipmentの順で
/// 加算する。weapon variance、refine、属性/size/race、skill・rate modifierは適用しない。
pub fn physical_attack_components(
    source: PhysicalAttackSource,
    equipment_attack_bonus: u64,
) -> Option<PhysicalAttackComponents> {
    let (status_attack, supplied_attack) = match source {
        PhysicalAttackSource::PlayerWeapon {
            stats,
            kind,
            weapon_attack,
        } => (effective_stat_attack_component(kind, stats), weapon_attack),
        PhysicalAttackSource::NonPlayer { content_attack } => (0, content_attack),
    };

    let minimum = status_attack
        .checked_add(supplied_attack.minimum())?
        .checked_add(equipment_attack_bonus)?;
    let maximum = status_attack
        .checked_add(supplied_attack.maximum())?
        .checked_add(equipment_attack_bonus)?;

    Some(PhysicalAttackComponents {
        status_attack,
        supplied_attack,
        equipment_attack_bonus,
        total_range: CombatValueRange { minimum, maximum },
    })
}

/// MATKのstatus、weapon、flat equipment components。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MagicAttackComponents {
    pub status_range: CombatValueRange,
    pub weapon_matk: u64,
    pub equipment_matk_bonus: u64,
    pub total_range: CombatValueRange,
}

/// status MATK rangeへ数値入力として渡されたweapon/equipment MATKを加算する。
pub fn magic_attack_components(
    stats: EffectiveCombatStats,
    weapon_matk: u64,
    equipment_matk_bonus: u64,
) -> Option<MagicAttackComponents> {
    let status_range = effective_matk_status_range(stats);
    let minimum = status_range
        .minimum()
        .checked_add(weapon_matk)?
        .checked_add(equipment_matk_bonus)?;
    let maximum = status_range
        .maximum()
        .checked_add(weapon_matk)?
        .checked_add(equipment_matk_bonus)?;
    Some(MagicAttackComponents {
        status_range,
        weapon_matk,
        equipment_matk_bonus,
        total_range: CombatValueRange { minimum, maximum },
    })
}

/// Pre-RE MATKの`rnd() % (max - min)`と同じexclusive上限でroll offsetを適用する。
///
/// `maximum == minimum`のときは乱数幅がなく、offset 0だけを受け付ける。
pub fn matk_from_exclusive_offset(range: CombatValueRange, offset: u64) -> Option<u64> {
    let width = range.maximum().checked_sub(range.minimum())?;
    if (width == 0 && offset != 0) || (width > 0 && offset >= width) {
        return None;
    }
    range.minimum().checked_add(offset)
}

fn is_classic_stat(stat: u8) -> bool {
    (CLASSIC_STAT_MIN as u8..=CLASSIC_STAT_MAX as u8).contains(&stat)
}
