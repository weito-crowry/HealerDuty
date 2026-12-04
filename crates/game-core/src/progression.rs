use std::collections::BTreeMap;

use serde::Deserialize;

/// The initial player/NPC classes whose progression is stored by the core.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressionRole {
    Player,
    Tank,
    Melee,
    Mage,
}

/// The seven allocatable base attributes in Phase 7A.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaseStat {
    Strength,
    Vitality,
    Agility,
    Intelligence,
    Mind,
    Dexterity,
    Luck,
}

impl BaseStat {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Strength => "str",
            Self::Vitality => "vit",
            Self::Agility => "agi",
            Self::Intelligence => "int",
            Self::Mind => "mnd",
            Self::Dexterity => "dex",
            Self::Luck => "luk",
        }
    }

    pub const fn is_power_stat(self) -> bool {
        matches!(self, Self::Strength | Self::Intelligence | Self::Mind)
    }
}

/// Typed initial attributes shared by content parsing, runtime and views.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BaseStats {
    strength: u16,
    vitality: u16,
    agility: u16,
    intelligence: u16,
    mind: u16,
    dexterity: u16,
    luck: u16,
}

impl BaseStats {
    pub const fn new(
        strength: u16,
        vitality: u16,
        agility: u16,
        intelligence: u16,
        mind: u16,
        dexterity: u16,
        luck: u16,
    ) -> Self {
        Self {
            strength,
            vitality,
            agility,
            intelligence,
            mind,
            dexterity,
            luck,
        }
    }

    pub const fn get(self, stat: BaseStat) -> u16 {
        match stat {
            BaseStat::Strength => self.strength,
            BaseStat::Vitality => self.vitality,
            BaseStat::Agility => self.agility,
            BaseStat::Intelligence => self.intelligence,
            BaseStat::Mind => self.mind,
            BaseStat::Dexterity => self.dexterity,
            BaseStat::Luck => self.luck,
        }
    }

    pub const fn strength(self) -> u16 {
        self.strength
    }

    pub const fn vitality(self) -> u16 {
        self.vitality
    }

    pub const fn agility(self) -> u16 {
        self.agility
    }

    pub const fn intelligence(self) -> u16 {
        self.intelligence
    }

    pub const fn mind(self) -> u16 {
        self.mind
    }

    pub const fn dexterity(self) -> u16 {
        self.dexterity
    }

    pub const fn luck(self) -> u16 {
        self.luck
    }

    pub(crate) fn set(&mut self, stat: BaseStat, value: u16) {
        match stat {
            BaseStat::Strength => self.strength = value,
            BaseStat::Vitality => self.vitality = value,
            BaseStat::Agility => self.agility = value,
            BaseStat::Intelligence => self.intelligence = value,
            BaseStat::Mind => self.mind = value,
            BaseStat::Dexterity => self.dexterity = value,
            BaseStat::Luck => self.luck = value,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProgressionClass {
    id: String,
    display_name: String,
    role: ProgressionRole,
    damage_stat: BaseStat,
    healing_stat: BaseStat,
    initial_stats: BaseStats,
}

impl ProgressionClass {
    pub(crate) fn new(
        id: String,
        display_name: String,
        role: ProgressionRole,
        damage_stat: BaseStat,
        healing_stat: BaseStat,
        initial_stats: BaseStats,
    ) -> Self {
        Self {
            id,
            display_name,
            role,
            damage_stat,
            healing_stat,
            initial_stats,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub const fn role(&self) -> ProgressionRole {
        self.role
    }

    pub const fn damage_stat(&self) -> BaseStat {
        self.damage_stat
    }

    pub const fn healing_stat(&self) -> BaseStat {
        self.healing_stat
    }

    pub const fn initial_stats(&self) -> BaseStats {
        self.initial_stats
    }
}

/// Validated level curves, stat coefficients and runtime bounds from content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProgressionRules {
    base_level_cap: u8,
    job_level_cap: u8,
    base_xp_thresholds: Vec<u64>,
    job_xp_thresholds: Vec<u64>,
    base_stat_points_per_level: u16,
    job_skill_points_per_level: u16,
    maximum_base_stat: u16,
    hp_per_vitality: u32,
    mp_per_intelligence: u32,
    mp_per_mind: u32,
    power_basis_points_per_point: u32,
    wallet_cap: u64,
    inventory_stack_cap: u32,
    reward_seed: u64,
    classes: BTreeMap<ProgressionRole, ProgressionClass>,
}

/// One player or allied NPC's in-memory progression record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CharacterProgression {
    class_id: String,
    role: ProgressionRole,
    base_level: u8,
    job_level: u8,
    base_xp: u64,
    job_xp: u64,
    unspent_stat_points: u32,
    unspent_skill_points: u32,
    base_stats: BaseStats,
    baseline_stats: BaseStats,
    baseline_max_hp: u32,
    baseline_max_mp: u32,
    wallet: u64,
    inventory: BTreeMap<String, u32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProgressionGain {
    base_xp: u64,
    job_xp: u64,
    base_levels_gained: u8,
    job_levels_gained: u8,
}

impl ProgressionGain {
    pub const fn base_xp(self) -> u64 {
        self.base_xp
    }

    pub const fn job_xp(self) -> u64 {
        self.job_xp
    }

    pub const fn base_levels_gained(self) -> u8 {
        self.base_levels_gained
    }

    pub const fn job_levels_gained(self) -> u8 {
        self.job_levels_gained
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProgressionError {
    UnknownCharacter,
    CombatActive,
    ZeroAllocation,
    InsufficientStatPoints,
    StatCapExceeded,
    RewardCapacityExceeded,
}

impl std::fmt::Display for ProgressionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::UnknownCharacter => "actor has no progression record",
            Self::CombatActive => "base stat allocation is only available outside combat",
            Self::ZeroAllocation => "allocation count must be greater than zero",
            Self::InsufficientStatPoints => "not enough unspent base stat points",
            Self::StatCapExceeded => "allocation would exceed the base stat cap",
            Self::RewardCapacityExceeded => "reward exceeds wallet or inventory capacity",
        })
    }
}

impl std::error::Error for ProgressionError {}

impl CharacterProgression {
    pub(crate) fn new(
        class: &ProgressionClass,
        baseline_max_hp: u32,
        baseline_max_mp: u32,
    ) -> Self {
        Self {
            class_id: class.id().to_owned(),
            role: class.role(),
            base_level: 1,
            job_level: 1,
            base_xp: 0,
            job_xp: 0,
            unspent_stat_points: 0,
            unspent_skill_points: 0,
            base_stats: class.initial_stats(),
            baseline_stats: class.initial_stats(),
            baseline_max_hp,
            baseline_max_mp,
            wallet: 0,
            inventory: BTreeMap::new(),
        }
    }

    pub fn class_id(&self) -> &str {
        &self.class_id
    }
    pub const fn role(&self) -> ProgressionRole {
        self.role
    }
    pub const fn base_level(&self) -> u8 {
        self.base_level
    }
    pub const fn job_level(&self) -> u8 {
        self.job_level
    }
    pub const fn base_xp(&self) -> u64 {
        self.base_xp
    }
    pub const fn job_xp(&self) -> u64 {
        self.job_xp
    }
    pub const fn unspent_stat_points(&self) -> u32 {
        self.unspent_stat_points
    }
    pub const fn unspent_skill_points(&self) -> u32 {
        self.unspent_skill_points
    }
    pub const fn base_stats(&self) -> BaseStats {
        self.base_stats
    }
    pub const fn wallet(&self) -> u64 {
        self.wallet
    }
    pub fn inventory(&self) -> &BTreeMap<String, u32> {
        &self.inventory
    }

    pub fn base_xp_to_next_level(&self, rules: &ProgressionRules) -> Option<u64> {
        rules
            .base_xp_thresholds
            .get(usize::from(self.base_level))
            .map(|threshold| threshold.saturating_sub(self.base_xp))
    }

    pub fn job_xp_to_next_level(&self, rules: &ProgressionRules) -> Option<u64> {
        rules
            .job_xp_thresholds
            .get(usize::from(self.job_level))
            .map(|threshold| threshold.saturating_sub(self.job_xp))
    }

    pub fn maximum_hp(&self, rules: &ProgressionRules) -> u32 {
        let vitality_gain = u64::from(
            self.base_stats
                .vitality()
                .saturating_sub(self.baseline_stats.vitality()),
        );
        (u64::from(self.baseline_max_hp)
            .saturating_add(vitality_gain.saturating_mul(u64::from(rules.hp_per_vitality))))
        .min(u64::from(u32::MAX)) as u32
    }

    pub fn maximum_mp(&self, rules: &ProgressionRules) -> u32 {
        let intelligence_gain = u64::from(
            self.base_stats
                .intelligence()
                .saturating_sub(self.baseline_stats.intelligence()),
        );
        let mind_gain = u64::from(
            self.base_stats
                .mind()
                .saturating_sub(self.baseline_stats.mind()),
        );
        let bonus = intelligence_gain
            .saturating_mul(u64::from(rules.mp_per_intelligence))
            .saturating_add(mind_gain.saturating_mul(u64::from(rules.mp_per_mind)));
        (u64::from(self.baseline_max_mp).saturating_add(bonus)).min(u64::from(u32::MAX)) as u32
    }

    pub(crate) fn power_multiplier_basis_points(
        &self,
        class: &ProgressionClass,
        rules: &ProgressionRules,
        healing: bool,
    ) -> u128 {
        let stat = if healing {
            class.healing_stat()
        } else {
            class.damage_stat()
        };
        let gain = self
            .base_stats
            .get(stat)
            .saturating_sub(self.baseline_stats.get(stat));
        10_000_u128.saturating_add(
            u128::from(gain).saturating_mul(u128::from(rules.power_basis_points_per_point)),
        )
    }

    pub(crate) fn allocate_base_stat(
        &mut self,
        rules: &ProgressionRules,
        stat: BaseStat,
        count: u16,
    ) -> Result<(), ProgressionError> {
        if count == 0 {
            return Err(ProgressionError::ZeroAllocation);
        }
        if u32::from(count) > self.unspent_stat_points {
            return Err(ProgressionError::InsufficientStatPoints);
        }
        let next = self
            .base_stats
            .get(stat)
            .checked_add(count)
            .ok_or(ProgressionError::StatCapExceeded)?;
        if next > rules.maximum_base_stat {
            return Err(ProgressionError::StatCapExceeded);
        }
        self.base_stats.set(stat, next);
        self.unspent_stat_points -= u32::from(count);
        Ok(())
    }

    pub(crate) fn apply_xp(
        &mut self,
        rules: &ProgressionRules,
        base_amount: u64,
        job_amount: u64,
    ) -> ProgressionGain {
        let base_previous = self.base_xp;
        let job_previous = self.job_xp;
        let base_cap_xp = *rules
            .base_xp_thresholds
            .last()
            .expect("validated non-empty base curve");
        let job_cap_xp = *rules
            .job_xp_thresholds
            .last()
            .expect("validated non-empty job curve");
        self.base_xp = self.base_xp.saturating_add(base_amount).min(base_cap_xp);
        self.job_xp = self.job_xp.saturating_add(job_amount).min(job_cap_xp);
        let new_base_level = level_for_xp(&rules.base_xp_thresholds, self.base_xp);
        let new_job_level = level_for_xp(&rules.job_xp_thresholds, self.job_xp);
        let base_levels_gained = new_base_level.saturating_sub(self.base_level);
        let job_levels_gained = new_job_level.saturating_sub(self.job_level);
        self.base_level = new_base_level;
        self.job_level = new_job_level;
        self.unspent_stat_points = self.unspent_stat_points.saturating_add(
            u32::from(base_levels_gained)
                .saturating_mul(u32::from(rules.base_stat_points_per_level)),
        );
        self.unspent_skill_points = self.unspent_skill_points.saturating_add(
            u32::from(job_levels_gained)
                .saturating_mul(u32::from(rules.job_skill_points_per_level)),
        );
        ProgressionGain {
            base_xp: self.base_xp.saturating_sub(base_previous),
            job_xp: self.job_xp.saturating_sub(job_previous),
            base_levels_gained,
            job_levels_gained,
        }
    }

    pub(crate) fn can_receive(
        &self,
        rules: &ProgressionRules,
        currency: u64,
        items: &BTreeMap<String, u32>,
        definitions: &BTreeMap<String, u32>,
    ) -> bool {
        self.wallet
            .checked_add(currency)
            .is_some_and(|value| value <= rules.wallet_cap)
            && items.iter().all(|(id, count)| {
                definitions.get(id).is_some_and(|cap| {
                    self.inventory
                        .get(id)
                        .copied()
                        .unwrap_or(0)
                        .checked_add(*count)
                        .is_some_and(|value| value <= *cap)
                })
            })
    }

    pub(crate) fn receive(&mut self, currency: u64, items: &BTreeMap<String, u32>) {
        self.wallet = self.wallet.saturating_add(currency);
        for (id, count) in items {
            let entry = self.inventory.entry(id.clone()).or_default();
            *entry = entry.saturating_add(*count);
        }
    }
}

fn level_for_xp(thresholds: &[u64], xp: u64) -> u8 {
    thresholds
        .partition_point(|threshold| *threshold <= xp)
        .clamp(1, thresholds.len()) as u8
}

impl ProgressionRules {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        base_level_cap: u8,
        job_level_cap: u8,
        base_xp_thresholds: Vec<u64>,
        job_xp_thresholds: Vec<u64>,
        base_stat_points_per_level: u16,
        job_skill_points_per_level: u16,
        maximum_base_stat: u16,
        hp_per_vitality: u32,
        mp_per_intelligence: u32,
        mp_per_mind: u32,
        power_basis_points_per_point: u32,
        wallet_cap: u64,
        inventory_stack_cap: u32,
        reward_seed: u64,
        classes: BTreeMap<ProgressionRole, ProgressionClass>,
    ) -> Self {
        Self {
            base_level_cap,
            job_level_cap,
            base_xp_thresholds,
            job_xp_thresholds,
            base_stat_points_per_level,
            job_skill_points_per_level,
            maximum_base_stat,
            hp_per_vitality,
            mp_per_intelligence,
            mp_per_mind,
            power_basis_points_per_point,
            wallet_cap,
            inventory_stack_cap,
            reward_seed,
            classes,
        }
    }

    pub const fn base_level_cap(&self) -> u8 {
        self.base_level_cap
    }

    pub const fn job_level_cap(&self) -> u8 {
        self.job_level_cap
    }

    pub fn base_xp_thresholds(&self) -> &[u64] {
        &self.base_xp_thresholds
    }

    pub fn job_xp_thresholds(&self) -> &[u64] {
        &self.job_xp_thresholds
    }

    pub const fn base_stat_points_per_level(&self) -> u16 {
        self.base_stat_points_per_level
    }

    pub const fn job_skill_points_per_level(&self) -> u16 {
        self.job_skill_points_per_level
    }

    pub const fn maximum_base_stat(&self) -> u16 {
        self.maximum_base_stat
    }

    pub const fn hp_per_vitality(&self) -> u32 {
        self.hp_per_vitality
    }

    pub const fn mp_per_intelligence(&self) -> u32 {
        self.mp_per_intelligence
    }

    pub const fn mp_per_mind(&self) -> u32 {
        self.mp_per_mind
    }

    pub const fn power_basis_points_per_point(&self) -> u32 {
        self.power_basis_points_per_point
    }

    pub const fn wallet_cap(&self) -> u64 {
        self.wallet_cap
    }

    pub const fn inventory_stack_cap(&self) -> u32 {
        self.inventory_stack_cap
    }

    pub const fn reward_seed(&self) -> u64 {
        self.reward_seed
    }

    pub fn class_for_role(&self, role: ProgressionRole) -> Option<&ProgressionClass> {
        self.classes.get(&role)
    }

    pub fn classes(&self) -> impl Iterator<Item = &ProgressionClass> {
        self.classes.values()
    }
}
