use std::collections::{BTreeMap, BTreeSet};

use crate::content::{ContentPack, EquipmentSlot, ItemKind, SkillTreeGrant};
use crate::formulas::pre_renewal::{
    CLASSIC_INITIAL_STAT_POINTS, EffectiveCombatStats, base_level_stat_points_to_gain,
    stat_point_cost_to_raise, total_base_stat_points_at_level,
};
use serde::{Deserialize, Serialize};

/// The initial player/NPC classes whose progression is stored by the core.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressionRole {
    Player,
    Tank,
    Melee,
    Mage,
}

/// Job identity is independent of the combat role and the character's content class.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterJob {
    Acolyte,
    Priest,
    Swordman,
    Thief,
    Mage,
}

impl CharacterJob {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Acolyte => "アコライト",
            Self::Priest => "プリースト",
            Self::Swordman => "ソードマン",
            Self::Thief => "シーフ",
            Self::Mage => "マジシャン",
        }
    }

    pub const fn initial_for_role(role: ProgressionRole) -> Self {
        match role {
            ProgressionRole::Player => Self::Acolyte,
            ProgressionRole::Tank => Self::Swordman,
            ProgressionRole::Melee => Self::Thief,
            ProgressionRole::Mage => Self::Mage,
        }
    }
}

/// Minimum Acolyte job level accepted by the existing direct Priest transition.
pub const ACOLYTE_TO_PRIEST_MIN_JOB_LEVEL: u8 = 40;

/// The six allocatable base attributes used by current progression.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BaseStat {
    Strength,
    Vitality,
    Agility,
    Intelligence,
    Dexterity,
    Luck,
}

impl BaseStat {
    pub const ALL: [Self; 6] = [
        Self::Strength,
        Self::Vitality,
        Self::Agility,
        Self::Intelligence,
        Self::Dexterity,
        Self::Luck,
    ];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Strength => "str",
            Self::Vitality => "vit",
            Self::Agility => "agi",
            Self::Intelligence => "int",
            Self::Dexterity => "dex",
            Self::Luck => "luk",
        }
    }

    pub const fn is_power_stat(self) -> bool {
        matches!(self, Self::Strength | Self::Intelligence)
    }
}

/// Typed initial attributes shared by content parsing, runtime and views.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BaseStats {
    strength: u16,
    vitality: u16,
    agility: u16,
    intelligence: u16,
    dexterity: u16,
    luck: u16,
}

impl BaseStats {
    pub const fn new(
        strength: u16,
        vitality: u16,
        agility: u16,
        intelligence: u16,
        dexterity: u16,
        luck: u16,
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

    pub const fn get(self, stat: BaseStat) -> u16 {
        match stat {
            BaseStat::Strength => self.strength,
            BaseStat::Vitality => self.vitality,
            BaseStat::Agility => self.agility,
            BaseStat::Intelligence => self.intelligence,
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
            BaseStat::Dexterity => self.dexterity = value,
            BaseStat::Luck => self.luck = value,
        }
    }
}

/// Signed, temporary status modifiers. This shares one stat vector across buffs and debuffs.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignedStatModifiers {
    strength: i32,
    vitality: i32,
    agility: i32,
    intelligence: i32,
    dexterity: i32,
    luck: i32,
}

impl SignedStatModifiers {
    pub(crate) const fn new(
        strength: i32,
        vitality: i32,
        agility: i32,
        intelligence: i32,
        dexterity: i32,
        luck: i32,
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

    pub(crate) const fn get(self, stat: BaseStat) -> i32 {
        match stat {
            BaseStat::Strength => self.strength,
            BaseStat::Vitality => self.vitality,
            BaseStat::Agility => self.agility,
            BaseStat::Intelligence => self.intelligence,
            BaseStat::Dexterity => self.dexterity,
            BaseStat::Luck => self.luck,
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
    initial_max_hp: u32,
    initial_max_mp: u32,
    initial_stats: BaseStats,
}

impl ProgressionClass {
    pub(crate) fn new(
        id: String,
        display_name: String,
        role: ProgressionRole,
        damage_stat: BaseStat,
        healing_stat: BaseStat,
        initial_resources: (u32, u32),
        initial_stats: BaseStats,
    ) -> Self {
        let (initial_max_hp, initial_max_mp) = initial_resources;
        Self {
            id,
            display_name,
            role,
            damage_stat,
            healing_stat,
            initial_max_hp,
            initial_max_mp,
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

    pub const fn initial_max_hp(&self) -> u32 {
        self.initial_max_hp
    }

    pub const fn initial_max_mp(&self) -> u32 {
        self.initial_max_mp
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
    second_job_xp_thresholds: Vec<u64>,
    job_skill_points_per_level: u16,
    maximum_base_stat: u16,
    hp_per_vitality: u32,
    mp_per_intelligence: u32,
    power_basis_points_per_point: u32,
    wallet_cap: u64,
    inventory_stack_cap: u32,
    reward_seed: u64,
    classes: BTreeMap<ProgressionRole, ProgressionClass>,
}

/// One player or allied NPC's in-memory progression record.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CharacterProgression {
    class_id: String,
    role: ProgressionRole,
    job: CharacterJob,
    previous_job_level: Option<u8>,
    #[serde(default)]
    previous_job_nodes: BTreeSet<String>,
    base_level: u8,
    job_level: u8,
    base_xp: u64,
    job_xp: u64,
    unspent_stat_points: u32,
    unspent_skill_points: u32,
    #[serde(default)]
    skill_point_history: BTreeMap<CharacterJob, SkillPointHistory>,
    base_stats: BaseStats,
    baseline_stats: BaseStats,
    equipment_stat_bonuses: BaseStats,
    baseline_max_hp: u32,
    baseline_max_mp: u32,
    wallet: u64,
    inventory: BTreeMap<String, u32>,
    learned_nodes: BTreeSet<String>,
    learned_skills: BTreeSet<String>,
    #[serde(default)]
    learned_skill_ranks: BTreeMap<String, u8>,
    #[serde(default)]
    selected_skill_ranks: BTreeMap<String, u8>,
    equipment_items: BTreeMap<u64, EquipmentInstance>,
    equipped_items: BTreeMap<EquipmentSlot, u64>,
}

/// Durable point totals attributed to the job that awarded and spent them.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct SkillPointHistory {
    earned: u32,
    spent: u32,
}

impl SkillPointHistory {
    pub const fn earned(self) -> u32 {
        self.earned
    }

    pub const fn spent(self) -> u32 {
        self.spent
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EquipmentInstance {
    instance_id: u64,
    item_id: String,
}

impl EquipmentInstance {
    pub const fn instance_id(&self) -> u64 {
        self.instance_id
    }

    pub fn item_id(&self) -> &str {
        &self.item_id
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InventoryError {
    UnknownActor,
    NoProgressionRecord,
    ActorDead,
    CombatActive,
    NotPlayerCharacter,
    UnknownItem,
    UnknownShop,
    OutsideShopRange,
    ShopUnavailable,
    ItemNotBuyable,
    ItemNotSellable,
    ItemNotOwned,
    InstanceNotOwned,
    ItemEquipped,
    ItemIsNotEquipment,
    WrongEquipmentSlot,
    InvalidQuantity,
    InsufficientWallet,
    CapacityExceeded,
    InstanceIdExhausted,
}

impl std::fmt::Display for InventoryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::UnknownActor => "actor does not exist",
            Self::NoProgressionRecord => "actor has no inventory record",
            Self::ActorDead => "dead actors cannot change inventory",
            Self::CombatActive => "inventory changes are only available outside combat",
            Self::NotPlayerCharacter => "only the player can use inventory services",
            Self::UnknownItem => "item does not exist",
            Self::UnknownShop => "shop does not exist",
            Self::OutsideShopRange => "actor is outside shop range",
            Self::ShopUnavailable => "shop is only available outside combat",
            Self::ItemNotBuyable => "item is not available to buy here",
            Self::ItemNotSellable => "item is not available to sell here",
            Self::ItemNotOwned => "not enough items are owned",
            Self::InstanceNotOwned => "equipment instance is not owned",
            Self::ItemEquipped => "equipped items cannot be sold",
            Self::ItemIsNotEquipment => "item is not equipment",
            Self::WrongEquipmentSlot => "equipment slot does not match",
            Self::InvalidQuantity => "quantity must be greater than zero",
            Self::InsufficientWallet => "not enough currency",
            Self::CapacityExceeded => "inventory or wallet capacity would be exceeded",
            Self::InstanceIdExhausted => "equipment instance ID space is exhausted",
        })
    }
}

impl std::error::Error for InventoryError {}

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
    SkillTreeUnavailable,
    QuestSkillRequiresAward,
    UnknownSkill,
    UnknownSkillNode,
    SkillNodeAlreadyLearned,
    SkillRankOutOfOrder,
    SkillRankNotLearned,
    InsufficientSkillPoints,
    JobLevelTooLow,
    PrerequisiteNotLearned,
    NotPlayerCharacter,
    InvalidJobChange,
    UnspentJobPoints,
    CharacterUnavailable,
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
            Self::SkillTreeUnavailable => "actor has no skill tree",
            Self::QuestSkillRequiresAward => "quest skills cannot be learned with skill points",
            Self::UnknownSkill => "skill does not exist",
            Self::UnknownSkillNode => "skill tree node does not exist",
            Self::SkillNodeAlreadyLearned => "skill tree node is already learned",
            Self::SkillRankOutOfOrder => "skill ranks must be learned in order",
            Self::SkillRankNotLearned => "selected skill rank has not been learned",
            Self::InsufficientSkillPoints => "not enough unspent skill points",
            Self::JobLevelTooLow => "job level is too low for this node",
            Self::PrerequisiteNotLearned => "a prerequisite node has not been learned",
            Self::NotPlayerCharacter => {
                "skill tree learning is only available to player characters"
            }
            Self::InvalidJobChange => "job transition is not available",
            Self::UnspentJobPoints => "all first job skill points must be spent",
            Self::CharacterUnavailable => "character is unavailable for job change",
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
            job: CharacterJob::initial_for_role(class.role()),
            previous_job_level: None,
            previous_job_nodes: BTreeSet::new(),
            base_level: 1,
            job_level: 1,
            base_xp: 0,
            job_xp: 0,
            unspent_stat_points: u32::from(CLASSIC_INITIAL_STAT_POINTS),
            unspent_skill_points: 0,
            skill_point_history: BTreeMap::from([(
                CharacterJob::initial_for_role(class.role()),
                SkillPointHistory::default(),
            )]),
            base_stats: class.initial_stats(),
            baseline_stats: class.initial_stats(),
            equipment_stat_bonuses: BaseStats::new(0, 0, 0, 0, 0, 0),
            baseline_max_hp,
            baseline_max_mp,
            wallet: 0,
            inventory: BTreeMap::new(),
            learned_nodes: BTreeSet::new(),
            learned_skills: BTreeSet::new(),
            learned_skill_ranks: BTreeMap::new(),
            selected_skill_ranks: BTreeMap::new(),
            equipment_items: BTreeMap::new(),
            equipped_items: BTreeMap::new(),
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
    pub const fn job(&self) -> CharacterJob {
        self.job
    }
    pub const fn previous_job_level(&self) -> Option<u8> {
        self.previous_job_level
    }
    /// Compatibility projection for the active job; tree nodes should use job_level_for.
    pub fn skill_tree_job_level(&self) -> u8 {
        self.job_level
    }

    pub fn job_level_for(&self, job: CharacterJob) -> u8 {
        if job == self.job {
            self.job_level
        } else if self.job == CharacterJob::Priest
            && job == CharacterJob::Acolyte
            && self.previous_job_level.is_some()
        {
            self.previous_job_level.unwrap_or_default()
        } else {
            0
        }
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
    pub fn skill_point_history(&self) -> &BTreeMap<CharacterJob, SkillPointHistory> {
        &self.skill_point_history
    }
    pub fn learned_skill_ranks(&self) -> &BTreeMap<String, u8> {
        &self.learned_skill_ranks
    }
    pub fn selected_skill_ranks(&self) -> &BTreeMap<String, u8> {
        &self.selected_skill_ranks
    }
    pub fn learned_skill_rank(&self, skill_id: &str) -> u8 {
        self.learned_skill_ranks
            .get(skill_id)
            .copied()
            .unwrap_or_else(|| u8::from(self.learned_skills.contains(skill_id)))
    }
    pub fn selected_skill_rank(&self, skill_id: &str) -> u8 {
        self.selected_skill_ranks
            .get(skill_id)
            .copied()
            .unwrap_or(1)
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
    pub const fn equipment_stat_bonuses(&self) -> BaseStats {
        self.equipment_stat_bonuses
    }
    pub(crate) fn effective_combat_stats_with_status(
        &self,
        status_bonus: SignedStatModifiers,
    ) -> EffectiveCombatStats {
        let equipment = self.equipment_stat_bonuses;
        let effective = |stat: BaseStat| {
            (i128::from(self.base_stats.get(stat))
                + i128::from(equipment.get(stat))
                + i128::from(status_bonus.get(stat)))
            .clamp(0, i128::from(u16::MAX)) as u32
        };
        EffectiveCombatStats::new(
            effective(BaseStat::Strength),
            effective(BaseStat::Vitality),
            effective(BaseStat::Agility),
            effective(BaseStat::Intelligence),
            effective(BaseStat::Dexterity),
            effective(BaseStat::Luck),
        )
    }
    pub fn equipment_instances(&self) -> impl Iterator<Item = &EquipmentInstance> {
        self.equipment_items.values()
    }
    pub fn equipment_instance(&self, instance_id: u64) -> Option<&EquipmentInstance> {
        self.equipment_items.get(&instance_id)
    }
    pub fn equipped_instance_id(&self, slot: EquipmentSlot) -> Option<u64> {
        self.equipped_items.get(&slot).copied()
    }
    pub fn is_equipped(&self, instance_id: u64) -> bool {
        self.equipped_items
            .values()
            .any(|equipped| *equipped == instance_id)
    }

    pub(crate) fn add_equipment_instance(&mut self, instance_id: u64, item_id: String) {
        self.equipment_items.insert(
            instance_id,
            EquipmentInstance {
                instance_id,
                item_id,
            },
        );
    }

    pub(crate) fn remove_equipment_instance(
        &mut self,
        instance_id: u64,
    ) -> Option<EquipmentInstance> {
        self.equipment_items.remove(&instance_id)
    }

    pub(crate) fn set_equipped_item(&mut self, slot: EquipmentSlot, instance_id: u64) {
        self.equipped_items.insert(slot, instance_id);
    }

    pub(crate) fn clear_equipped_slot(&mut self, slot: EquipmentSlot) -> Option<u64> {
        self.equipped_items.remove(&slot)
    }

    pub(crate) fn equipped_items(&self) -> impl Iterator<Item = (EquipmentSlot, u64)> + '_ {
        self.equipped_items
            .iter()
            .map(|(slot, instance)| (*slot, *instance))
    }

    pub(crate) fn set_equipment_stat_bonuses(&mut self, bonuses: BaseStats) {
        self.equipment_stat_bonuses = bonuses;
    }

    pub(crate) fn consume_inventory_item(&mut self, item_id: &str) -> bool {
        let Some(count) = self.inventory.get_mut(item_id) else {
            return false;
        };
        if *count == 0 {
            return false;
        }
        *count -= 1;
        if *count == 0 {
            self.inventory.remove(item_id);
        }
        true
    }

    pub(crate) fn add_inventory_stack(
        &mut self,
        item_id: &str,
        quantity: u32,
        stack_cap: u32,
    ) -> Result<(), InventoryError> {
        let next_count = self
            .inventory
            .get(item_id)
            .copied()
            .unwrap_or(0)
            .checked_add(quantity)
            .filter(|count| *count <= stack_cap)
            .ok_or(InventoryError::CapacityExceeded)?;
        self.inventory.insert(item_id.to_owned(), next_count);
        Ok(())
    }

    pub(crate) fn buy_stack(
        &mut self,
        item_id: &str,
        quantity: u32,
        price: u64,
        stack_cap: u32,
    ) -> Result<(), InventoryError> {
        let cost = price
            .checked_mul(u64::from(quantity))
            .ok_or(InventoryError::CapacityExceeded)?;
        let next_wallet = self
            .wallet
            .checked_sub(cost)
            .ok_or(InventoryError::InsufficientWallet)?;
        let next_count = self
            .inventory
            .get(item_id)
            .copied()
            .unwrap_or(0)
            .checked_add(quantity)
            .filter(|count| *count <= stack_cap)
            .ok_or(InventoryError::CapacityExceeded)?;
        self.wallet = next_wallet;
        self.inventory.insert(item_id.to_owned(), next_count);
        Ok(())
    }

    pub(crate) fn sell_stack(
        &mut self,
        item_id: &str,
        quantity: u32,
        price: u64,
        wallet_cap: u64,
    ) -> Result<(), InventoryError> {
        let count = self
            .inventory
            .get(item_id)
            .copied()
            .ok_or(InventoryError::ItemNotOwned)?;
        if count < quantity {
            return Err(InventoryError::ItemNotOwned);
        }
        let earnings = price
            .checked_mul(u64::from(quantity))
            .ok_or(InventoryError::CapacityExceeded)?;
        let next_wallet = self
            .wallet
            .checked_add(earnings)
            .filter(|wallet| *wallet <= wallet_cap)
            .ok_or(InventoryError::CapacityExceeded)?;
        if count == quantity {
            self.inventory.remove(item_id);
        } else {
            self.inventory.insert(item_id.to_owned(), count - quantity);
        }
        self.wallet = next_wallet;
        Ok(())
    }

    pub(crate) fn spend_wallet(&mut self, amount: u64) -> Result<(), InventoryError> {
        self.wallet = self
            .wallet
            .checked_sub(amount)
            .ok_or(InventoryError::InsufficientWallet)?;
        Ok(())
    }

    pub(crate) fn credit_wallet(
        &mut self,
        amount: u64,
        wallet_cap: u64,
    ) -> Result<(), InventoryError> {
        self.wallet = self
            .wallet
            .checked_add(amount)
            .filter(|wallet| *wallet <= wallet_cap)
            .ok_or(InventoryError::CapacityExceeded)?;
        Ok(())
    }
    pub fn learned_nodes(&self) -> &BTreeSet<String> {
        &self.learned_nodes
    }
    pub fn learned_skills(&self) -> &BTreeSet<String> {
        &self.learned_skills
    }
    pub fn knows_skill(&self, skill_id: &str) -> bool {
        self.learned_skills.contains(skill_id)
    }

    // The v1/v2 MND refund has already been folded into the old unspent balance.
    pub(crate) fn migrate_classic_stat_budget(&mut self, rules: &ProgressionRules) -> Option<()> {
        let class = rules.class_for_role(self.role)?;
        let baseline = class.initial_stats();
        let mut rebased = baseline;
        let mut old_spent = 0;
        for stat in BaseStat::ALL {
            let old_initial = self.baseline_stats.get(stat);
            let old_value = self.base_stats.get(stat);
            stat_raise_cost(old_initial, old_value)?;
            let allocated = old_value - old_initial;
            old_spent += u32::from(allocated);
            rebased.set(stat, baseline.get(stat) + allocated);
        }
        let old_earned = 3 * u32::from(self.base_level.checked_sub(1)?);
        if old_earned.checked_sub(old_spent) != Some(self.unspent_stat_points) {
            return None;
        }

        let budget = u32::from(total_base_stat_points_at_level(self.base_level)?);
        let remaining = stat_allocation_cost(baseline, rebased, rules.maximum_base_stat())
            .and_then(|spent| budget.checked_sub(spent))
            .filter(|remaining| *remaining >= self.unspent_stat_points);
        (self.base_stats, self.unspent_stat_points) = match remaining {
            Some(remaining) => (rebased, remaining),
            None => (baseline, budget),
        };
        self.baseline_stats = baseline;
        Some(())
    }

    pub(crate) fn save_state_is_valid(&self, content: &ContentPack) -> bool {
        let Some(rules) = content.progression() else {
            return false;
        };
        let Some(class) = rules.class_for_role(self.role) else {
            return false;
        };
        if self.class_id != class.id()
            || self.baseline_stats != class.initial_stats()
            || self.baseline_max_hp != class.initial_max_hp()
            || self.baseline_max_mp != class.initial_max_mp()
            || self.base_level == 0
            || self.base_level > rules.base_level_cap()
            || self.job_level == 0
            || self.job_level > rules.job_level_cap_for(self.job)
            || !(self.job == CharacterJob::initial_for_role(self.role)
                && self.previous_job_level.is_none()
                && self.previous_job_nodes.is_empty()
                || self.role == ProgressionRole::Player
                    && self.job == CharacterJob::Priest
                    && self
                        .previous_job_level
                        .is_some_and(|level| (40..=rules.job_level_cap()).contains(&level)))
            || self.base_xp > *rules.base_xp_thresholds().last().unwrap_or(&0)
            || self.job_xp > *rules.job_xp_thresholds_for(self.job).last().unwrap_or(&0)
            || level_for_xp(rules.base_xp_thresholds(), self.base_xp) != self.base_level
            || level_for_xp(rules.job_xp_thresholds_for(self.job), self.job_xp) != self.job_level
            || self.wallet > rules.wallet_cap()
        {
            return false;
        }

        let Some(earned_stats) = total_base_stat_points_at_level(self.base_level).map(u32::from)
        else {
            return false;
        };
        let Some(spent_stats) = stat_allocation_cost(
            self.baseline_stats,
            self.base_stats,
            rules.maximum_base_stat(),
        ) else {
            return false;
        };
        if earned_stats.checked_sub(spent_stats) != Some(self.unspent_stat_points) {
            return false;
        }

        let mut expected_skills = BTreeSet::new();
        match self.role {
            ProgressionRole::Player => {
                let Some(tree) = content.skill_tree(&self.class_id) else {
                    return false;
                };
                if tree
                    .nodes()
                    .any(|node| node.initial() && !self.learned_nodes.contains(node.id()))
                {
                    return false;
                }
                for node_id in &self.learned_nodes {
                    let Some(node) = content
                        .skill_trees_for_class(&self.class_id)
                        .find_map(|candidate| candidate.node(node_id))
                    else {
                        return false;
                    };
                    if node.required_job_level() > self.job_level_for(node.job_id())
                        || node
                            .prerequisites()
                            .iter()
                            .any(|required| !self.learned_nodes.contains(required))
                        || node.skill_prerequisites().iter().any(|required| {
                            self.learned_skill_rank(required.skill_id()) < required.rank()
                        })
                    {
                        return false;
                    }
                    if let SkillTreeGrant::Skill { skill_id, rank } = node.grant() {
                        if self.learned_skill_rank(skill_id) < *rank {
                            return false;
                        }
                        expected_skills.insert(skill_id.clone());
                    }
                }
                if !expected_skills.is_subset(&self.learned_skills) {
                    return false;
                }
            }
            role => {
                if !self.learned_nodes.is_empty() {
                    return false;
                }
                let npc_role = match role {
                    ProgressionRole::Tank => crate::NpcRole::Tank,
                    ProgressionRole::Melee => crate::NpcRole::Melee,
                    ProgressionRole::Mage => crate::NpcRole::Mage,
                    ProgressionRole::Player => unreachable!(),
                };
                let Some(definition) = content.npc_role(npc_role) else {
                    return false;
                };
                for skill_id in std::iter::once(definition.attack_skill())
                    .chain(definition.taunt_skill())
                    .chain(definition.defense_skill())
                    .chain(definition.mana_restore_skill())
                    .chain(definition.area_skill())
                    .chain(definition.fade_skill())
                {
                    expected_skills.insert(skill_id.to_owned());
                }
                if expected_skills != self.learned_skills {
                    return false;
                }
            }
        }
        if self
            .learned_skills
            .iter()
            .any(|skill_id| content.skill(skill_id).is_none())
            || self.learned_skill_ranks.keys().collect::<BTreeSet<_>>()
                != self.learned_skills.iter().collect::<BTreeSet<_>>()
            || self.learned_skill_ranks.iter().any(|(skill_id, rank)| {
                *rank == 0
                    || content
                        .skill(skill_id)
                        .is_none_or(|skill| *rank > skill.max_rank())
            })
            || self
                .selected_skill_ranks
                .iter()
                .any(|(skill_id, rank)| *rank == 0 || *rank > self.learned_skill_rank(skill_id))
            || self
                .selected_skill_ranks
                .keys()
                .any(|skill_id| !self.learned_skills.contains(skill_id))
        {
            return false;
        }
        if !self.previous_job_nodes.is_subset(&self.learned_nodes) {
            return false;
        }
        let mut expected_history = BTreeMap::from([(
            self.job,
            u32::from(self.job_level - 1)
                .checked_mul(u32::from(rules.job_skill_points_per_level())),
        )]);
        if let Some(level) = self.previous_job_level {
            expected_history.insert(
                CharacterJob::Acolyte,
                u32::from(level - 1).checked_mul(u32::from(rules.job_skill_points_per_level())),
            );
        }
        if expected_history.len() != self.skill_point_history.len() {
            return false;
        }
        let mut earned_points = 0_u32;
        let mut spent_points = 0_u32;
        for (job, expected_earned) in expected_history {
            let Some(expected_earned) = expected_earned else {
                return false;
            };
            let Some(history) = self.skill_point_history.get(&job) else {
                return false;
            };
            if history.earned != expected_earned || history.spent > history.earned {
                return false;
            }
            if job == CharacterJob::Acolyte
                && self.previous_job_level.is_some()
                && history.spent != history.earned
            {
                return false;
            }
            let Some(next_earned) = earned_points.checked_add(history.earned) else {
                return false;
            };
            let Some(next_spent) = spent_points.checked_add(history.spent) else {
                return false;
            };
            earned_points = next_earned;
            spent_points = next_spent;
        }
        if earned_points.checked_sub(spent_points) != Some(self.unspent_skill_points) {
            return false;
        }

        if self.inventory.iter().any(|(item_id, count)| {
            let Some(item) = content.item(item_id) else {
                return true;
            };
            *count == 0
                || item.stack_cap().is_none_or(|cap| *count > cap)
                || matches!(item.kind(), ItemKind::Equipment { .. })
        }) || self.equipment_items.iter().any(|(instance_id, instance)| {
            *instance_id == 0
                || *instance_id != instance.instance_id
                || content
                    .item(instance.item_id())
                    .is_none_or(|item| !matches!(item.kind(), ItemKind::Equipment { .. }))
        }) || self.equipment_items.len() > rules.inventory_stack_cap() as usize
        {
            return false;
        }
        let mut equipped_instances = BTreeSet::new();
        for (&slot, &instance_id) in &self.equipped_items {
            let Some(instance) = self.equipment_items.get(&instance_id) else {
                return false;
            };
            let Some(item) = content.item(instance.item_id()) else {
                return false;
            };
            if !equipped_instances.insert(instance_id)
                || !matches!(item.kind(), ItemKind::Equipment { slot: item_slot, .. } if *item_slot == slot)
            {
                return false;
            }
        }
        self.computed_equipment_bonuses(content).is_some()
    }

    pub(crate) fn computed_equipment_bonuses(&self, content: &ContentPack) -> Option<BaseStats> {
        let mut values = [0_u32; 6];
        for &instance_id in self.equipped_items.values() {
            let instance = self.equipment_items.get(&instance_id)?;
            let item = content.item(instance.item_id())?;
            let ItemKind::Equipment { stat_bonuses, .. } = item.kind() else {
                return None;
            };
            for (index, stat) in [
                BaseStat::Strength,
                BaseStat::Vitality,
                BaseStat::Agility,
                BaseStat::Intelligence,
                BaseStat::Dexterity,
                BaseStat::Luck,
            ]
            .into_iter()
            .enumerate()
            {
                values[index] = values[index].saturating_add(u32::from(stat_bonuses.get(stat)));
            }
        }
        Some(BaseStats::new(
            values[0].min(u32::from(u16::MAX)) as u16,
            values[1].min(u32::from(u16::MAX)) as u16,
            values[2].min(u32::from(u16::MAX)) as u16,
            values[3].min(u32::from(u16::MAX)) as u16,
            values[4].min(u32::from(u16::MAX)) as u16,
            values[5].min(u32::from(u16::MAX)) as u16,
        ))
    }

    pub(crate) fn learn_initial_node(
        &mut self,
        node_id: &str,
        grant: &crate::content::SkillTreeGrant,
    ) {
        self.learned_nodes.insert(node_id.to_owned());
        if let crate::content::SkillTreeGrant::Skill { skill_id, rank } = grant {
            self.learned_skills.insert(skill_id.clone());
            self.learned_skill_ranks
                .entry(skill_id.clone())
                .and_modify(|learned| *learned = (*learned).max(*rank))
                .or_insert(*rank);
            self.selected_skill_ranks
                .entry(skill_id.clone())
                .or_insert(*rank);
        }
    }

    pub(crate) fn learn_npc_skill(&mut self, skill_id: &str) {
        self.learned_skills.insert(skill_id.to_owned());
        self.learned_skill_ranks
            .entry(skill_id.to_owned())
            .or_insert(1);
        self.selected_skill_ranks
            .entry(skill_id.to_owned())
            .or_insert(1);
    }

    pub(crate) fn learn_node(
        &mut self,
        node: &crate::content::SkillTreeNode,
    ) -> Result<(), ProgressionError> {
        if self.role != ProgressionRole::Player {
            return Err(ProgressionError::NotPlayerCharacter);
        }
        if self.learned_nodes.contains(node.id()) {
            return Err(ProgressionError::SkillNodeAlreadyLearned);
        }
        if node.acquisition() == crate::SkillTreeAcquisition::Quest {
            return Err(ProgressionError::QuestSkillRequiresAward);
        }
        if self.job_level_for(node.job_id()) < node.required_job_level() {
            return Err(ProgressionError::JobLevelTooLow);
        }
        if node
            .prerequisites()
            .iter()
            .any(|required| !self.learned_nodes.contains(required))
        {
            return Err(ProgressionError::PrerequisiteNotLearned);
        }
        if node
            .skill_prerequisites()
            .iter()
            .any(|required| self.learned_skill_rank(required.skill_id()) < required.rank())
        {
            return Err(ProgressionError::PrerequisiteNotLearned);
        }
        if let crate::content::SkillTreeGrant::Skill { skill_id, rank } = node.grant()
            && self.learned_skill_rank(skill_id).checked_add(1) != Some(*rank)
        {
            return Err(ProgressionError::SkillRankOutOfOrder);
        }
        if u32::from(node.point_cost()) > self.unspent_skill_points {
            return Err(ProgressionError::InsufficientSkillPoints);
        }
        let cost = u32::from(node.point_cost());
        let next_spent = self
            .skill_point_history
            .get(&self.job)
            .copied()
            .unwrap_or_default()
            .spent
            .checked_add(cost)
            .ok_or(ProgressionError::InsufficientSkillPoints)?;

        self.unspent_skill_points -= cost;
        self.skill_point_history.entry(self.job).or_default().spent = next_spent;
        self.learned_nodes.insert(node.id().to_owned());
        if let crate::content::SkillTreeGrant::Skill { skill_id, rank } = node.grant() {
            self.learned_skills.insert(skill_id.clone());
            self.learned_skill_ranks.insert(skill_id.clone(), *rank);
            self.selected_skill_ranks
                .entry(skill_id.clone())
                .or_insert(*rank);
        }
        Ok(())
    }

    pub(crate) fn select_skill_rank(
        &mut self,
        skill_id: &str,
        rank: u8,
    ) -> Result<(), ProgressionError> {
        if rank == 0 || rank > self.learned_skill_rank(skill_id) {
            return Err(ProgressionError::SkillRankNotLearned);
        }
        self.selected_skill_ranks.insert(skill_id.to_owned(), rank);
        Ok(())
    }

    pub(crate) fn validate_job_change(&self, target: CharacterJob) -> Result<(), ProgressionError> {
        if self.role != ProgressionRole::Player {
            return Err(ProgressionError::NotPlayerCharacter);
        }
        if self.job != CharacterJob::Acolyte || target != CharacterJob::Priest {
            return Err(ProgressionError::InvalidJobChange);
        }
        if self.job_level < ACOLYTE_TO_PRIEST_MIN_JOB_LEVEL {
            return Err(ProgressionError::JobLevelTooLow);
        }
        if self.unspent_skill_points != 0 {
            return Err(ProgressionError::UnspentJobPoints);
        }
        let Some(previous_history) = self.skill_point_history.get(&self.job) else {
            return Err(ProgressionError::UnspentJobPoints);
        };
        if previous_history.earned != previous_history.spent {
            return Err(ProgressionError::UnspentJobPoints);
        }
        Ok(())
    }

    /// Applies the validated direct job transition without resetting other progression state.
    pub(crate) fn change_job(&mut self, target: CharacterJob) -> Result<(), ProgressionError> {
        self.validate_job_change(target)?;
        self.previous_job_level = Some(self.job_level);
        self.previous_job_nodes = self.learned_nodes.clone();
        self.job = target;
        self.skill_point_history.entry(target).or_default();
        self.job_level = 1;
        self.job_xp = 0;
        Ok(())
    }

    pub fn base_xp_to_next_level(&self, rules: &ProgressionRules) -> Option<u64> {
        rules
            .base_xp_thresholds
            .get(usize::from(self.base_level))
            .map(|threshold| threshold.saturating_sub(self.base_xp))
    }

    pub fn job_xp_to_next_level(&self, rules: &ProgressionRules) -> Option<u64> {
        rules
            .job_xp_thresholds_for(self.job)
            .get(usize::from(self.job_level))
            .map(|threshold| threshold.saturating_sub(self.job_xp))
    }

    pub fn maximum_hp(&self, rules: &ProgressionRules) -> u32 {
        self.maximum_hp_with_status_bonus(rules, SignedStatModifiers::default())
    }

    pub(crate) fn maximum_hp_with_status_bonus(
        &self,
        rules: &ProgressionRules,
        status_bonus: SignedStatModifiers,
    ) -> u32 {
        let effective_vitality = self
            .effective_combat_stats_with_status(status_bonus)
            .vitality();
        let vitality_delta =
            i128::from(effective_vitality) - i128::from(self.baseline_stats.vitality());
        (i128::from(self.baseline_max_hp) + vitality_delta * i128::from(rules.hp_per_vitality))
            .clamp(1, i128::from(u32::MAX)) as u32
    }

    pub fn maximum_mp(&self, rules: &ProgressionRules) -> u32 {
        self.maximum_mp_with_status_bonus(rules, SignedStatModifiers::default())
    }

    pub(crate) fn maximum_mp_with_status_bonus(
        &self,
        rules: &ProgressionRules,
        status_bonus: SignedStatModifiers,
    ) -> u32 {
        let effective_intelligence = self
            .effective_combat_stats_with_status(status_bonus)
            .intelligence();
        let intelligence_delta =
            i128::from(effective_intelligence) - i128::from(self.baseline_stats.intelligence());
        (i128::from(self.baseline_max_mp)
            + intelligence_delta * i128::from(rules.mp_per_intelligence))
        .clamp(0, i128::from(u32::MAX)) as u32
    }

    pub(crate) fn power_multiplier_basis_points(
        &self,
        class: &ProgressionClass,
        rules: &ProgressionRules,
        healing: bool,
        status_bonus: SignedStatModifiers,
    ) -> u128 {
        let stat = if healing {
            class.healing_stat()
        } else {
            class.damage_stat()
        };
        let gain = i128::from(
            self.effective_combat_stats_with_status(status_bonus)
                .get(stat),
        ) - i128::from(self.baseline_stats.get(stat));
        (10_000_i128 + gain * i128::from(rules.power_basis_points_per_point)).max(0) as u128
    }

    pub fn stat_allocation_quote(
        &self,
        rules: &ProgressionRules,
        stat: BaseStat,
    ) -> StatAllocationQuote {
        let current = self.base_stats.get(stat);
        let mut costs = (current..rules.maximum_base_stat())
            .map(|value| stat_raise_cost(value, value + 1).expect("validated base stat range"))
            .peekable();
        let next_cost = costs.peek().copied();
        let affordable_costs = costs
            .scan(0, |total, cost| {
                *total += cost;
                (u32::from(*total) <= self.unspent_stat_points).then_some(*total)
            })
            .collect();
        StatAllocationQuote {
            next_cost,
            affordable_costs,
        }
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
        let current = self.base_stats.get(stat);
        let next = current
            .checked_add(count)
            .filter(|next| *next <= rules.maximum_base_stat())
            .ok_or(ProgressionError::StatCapExceeded)?;
        let cost =
            u32::from(stat_raise_cost(current, next).ok_or(ProgressionError::StatCapExceeded)?);
        if cost > self.unspent_stat_points {
            return Err(ProgressionError::InsufficientStatPoints);
        }
        self.base_stats.set(stat, next);
        self.unspent_stat_points -= cost;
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
        let job_curve = rules.job_xp_thresholds_for(self.job);
        let job_cap_xp = *job_curve.last().expect("validated non-empty job curve");
        self.base_xp = self.base_xp.saturating_add(base_amount).min(base_cap_xp);
        self.job_xp = self.job_xp.saturating_add(job_amount).min(job_cap_xp);
        let new_base_level = level_for_xp(&rules.base_xp_thresholds, self.base_xp);
        let new_job_level = level_for_xp(job_curve, self.job_xp);
        let base_levels_gained = new_base_level.saturating_sub(self.base_level);
        let job_levels_gained = new_job_level.saturating_sub(self.job_level);
        self.unspent_stat_points += (self.base_level..new_base_level)
            .map(|level| {
                u32::from(
                    base_level_stat_points_to_gain(level).expect("validated Base level range"),
                )
            })
            .sum::<u32>();
        self.base_level = new_base_level;
        self.job_level = new_job_level;
        let skill_points_gained = u32::from(job_levels_gained)
            .saturating_mul(u32::from(rules.job_skill_points_per_level));
        self.unspent_skill_points = self
            .unspent_skill_points
            .saturating_add(skill_points_gained);
        let history = self.skill_point_history.entry(self.job).or_default();
        history.earned = history.earned.saturating_add(skill_points_gained);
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

/// Cumulative prices for each affordable count, starting with one increase.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatAllocationQuote {
    pub next_cost: Option<u16>,
    pub affordable_costs: Vec<u16>,
}

fn stat_raise_cost(current: u16, target: u16) -> Option<u16> {
    stat_point_cost_to_raise(u8::try_from(current).ok()?, u8::try_from(target).ok()?)
}

pub(crate) fn stat_allocation_cost(
    baseline: BaseStats,
    target: BaseStats,
    cap: u16,
) -> Option<u32> {
    BaseStat::ALL.into_iter().try_fold(0, |total, stat| {
        let value = target.get(stat);
        if value > cap {
            return None;
        }
        Some(total + u32::from(stat_raise_cost(baseline.get(stat), value)?))
    })
}

pub(crate) fn level_for_xp(thresholds: &[u64], xp: u64) -> u8 {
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
        second_job_xp_thresholds: Vec<u64>,
        job_skill_points_per_level: u16,
        maximum_base_stat: u16,
        hp_per_vitality: u32,
        mp_per_intelligence: u32,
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
            second_job_xp_thresholds,
            job_skill_points_per_level,
            maximum_base_stat,
            hp_per_vitality,
            mp_per_intelligence,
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

    pub fn job_xp_thresholds_for(&self, job: CharacterJob) -> &[u64] {
        match job {
            CharacterJob::Priest => &self.second_job_xp_thresholds,
            _ => &self.job_xp_thresholds,
        }
    }

    pub fn job_level_cap_for(&self, job: CharacterJob) -> u8 {
        self.job_xp_thresholds_for(job).len() as u8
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
