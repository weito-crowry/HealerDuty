use std::{
    collections::BTreeMap,
    num::{NonZeroU8, NonZeroU16, NonZeroU32, NonZeroU64},
};

use serde::{Deserialize, Serialize};

use crate::{
    BaseStat, BaseStats, CharacterJob, DiagnosticCommand, EntityId, ObservationTier,
    PerceptionAxis, ProgressionClass, ProgressionRole, ProgressionRules, WorldPosition,
};

/// Validated skill, effect, status and diagnostic definitions shared by all adapters.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentPack {
    content_version: String,
    skills: BTreeMap<String, SkillDefinition>,
    effects: BTreeMap<String, EffectDefinition>,
    statuses: BTreeMap<String, StatusDefinition>,
    diagnostics: BTreeMap<String, String>,
    npc_roles: BTreeMap<NpcRole, NpcRoleDefinition>,
    npc_personality_profiles: BTreeMap<String, NpcPersonalityProfile>,
    monsters: BTreeMap<String, MonsterDefinition>,
    spawn_regions: BTreeMap<String, SpawnRegion>,
    boss_encounters: BTreeMap<String, BossEncounterDefinition>,
    progression: Option<ProgressionRules>,
    items: BTreeMap<String, ItemDefinition>,
    loot_tables: BTreeMap<String, LootTable>,
    skill_trees: BTreeMap<(String, CharacterJob), SkillTreeDefinition>,
    shops: BTreeMap<String, ShopDefinition>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NpcRole {
    Tank,
    Melee,
    Mage,
    Enemy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NpcRoleDefinition {
    role: NpcRole,
    race: Race,
    element: Element,
    element_level: u8,
    attack_skill: String,
    taunt_skill: Option<String>,
    defense_skill: Option<String>,
    defense_status: Option<String>,
    mana_restore_skill: Option<String>,
    area_skill: Option<String>,
    fade_skill: Option<String>,
    personality_profile_id: String,
    minimum_range_m: u16,
    preferred_range_m: u16,
    maximum_range_m: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonsterDefinition {
    id: String,
    display_name: String,
    base_level: u8,
    max_hp: u32,
    max_mp: u32,
    race: Race,
    element: Element,
    element_level: u8,
    role: NpcRole,
    personality_profile_id: String,
    appearance_key: String,
    movement_speed_milli_mps: u16,
    combat_loadout: Option<MonsterCombatLoadout>,
    behavior: Option<MonsterBehavior>,
    reward: Option<MonsterReward>,
}

/// Monster race used by content and combat rules that distinguish races.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Race {
    Formless,
    Undead,
    Brute,
    Plant,
    Insect,
    Fish,
    Demon,
    DemiHuman,
    Angel,
    Dragon,
    Player,
}

/// Defensive element used by monster content and Pre-Renewal attribute rules.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Neutral,
    Water,
    Earth,
    Fire,
    Wind,
    Poison,
    Holy,
    Dark,
    Ghost,
    Undead,
}

/// `battle_check_undead` selection from the pinned Pre-Renewal configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UndeadDetectionType {
    ElementOnly,
    RaceOnly,
    RaceOrElement,
}

/// Returns whether the race or defensive element qualifies as undead.
pub const fn is_undead(race: Race, element: Element, detection: UndeadDetectionType) -> bool {
    match detection {
        UndeadDetectionType::ElementOnly => matches!(element, Element::Undead),
        UndeadDetectionType::RaceOnly => matches!(race, Race::Undead),
        UndeadDetectionType::RaceOrElement => {
            matches!(race, Race::Undead) || matches!(element, Element::Undead)
        }
    }
}

/// Returns whether a target is undead by the selected detection rule, or has Demon race.
///
/// This shared predicate is suitable for content-backed effects such as Demon Bane,
/// Signum Crucis, and Blessing's NPC exception.
pub const fn is_undead_or_demon(
    race: Race,
    element: Element,
    detection: UndeadDetectionType,
) -> bool {
    matches!(race, Race::Demon) || is_undead(race, element, detection)
}

pub const DEFAULT_UNDEAD_DETECTION: UndeadDetectionType = UndeadDetectionType::ElementOnly;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonsterReward {
    base_xp: u64,
    job_xp: u64,
    currency: u64,
    loot_table_id: Option<String>,
}

impl MonsterReward {
    pub const fn base_xp(&self) -> u64 {
        self.base_xp
    }

    pub const fn job_xp(&self) -> u64 {
        self.job_xp
    }

    pub const fn currency(&self) -> u64 {
        self.currency
    }

    pub fn loot_table_id(&self) -> Option<&str> {
        self.loot_table_id.as_deref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ItemDefinition {
    id: String,
    display_name: String,
    stack_cap: Option<u32>,
    kind: ItemKind,
}

impl ItemDefinition {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub const fn stack_cap(&self) -> Option<u32> {
        self.stack_cap
    }

    pub const fn kind(&self) -> &ItemKind {
        &self.kind
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ItemKind {
    Material,
    Consumable {
        effect: ItemEffect,
        cooldown_ticks: u32,
    },
    Equipment {
        slot: EquipmentSlot,
        stat_bonuses: BaseStats,
        perception_bonuses: BTreeMap<PerceptionAxis, ObservationTier>,
        weapon: Option<WeaponDefinition>,
    },
}

/// Weapon values used by the ordinary physical attack path. They deliberately omit refine,
/// element, size, race, ammunition and weapon-card modifiers.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponType {
    Fist,
    Dagger,
    OneHandSword,
    Staff,
    Mace,
    TwoHandMace,
}

/// Pre-RE attack flag used by ground defenses. It is content metadata, never inferred from the
/// current geometric distance between attacker and target.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttackRangeClass {
    #[default]
    Short,
    Long,
}

impl WeaponType {
    /// Source-backed default for the weapon types represented by the current content pack.
    pub const fn default_attack_range_class(self) -> AttackRangeClass {
        match self {
            Self::Fist
            | Self::Dagger
            | Self::OneHandSword
            | Self::Staff
            | Self::Mace
            | Self::TwoHandMace => AttackRangeClass::Short,
        }
    }
}

impl WeaponType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fist => "fist",
            Self::Dagger => "dagger",
            Self::OneHandSword => "one_hand_sword",
            Self::Staff => "staff",
            Self::Mace => "mace",
            Self::TwoHandMace => "two_hand_mace",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WeaponDefinition {
    weapon_type: WeaponType,
    attack: u16,
    weapon_level: u8,
    range_m: u16,
    attack_range_class: AttackRangeClass,
}

impl WeaponDefinition {
    pub const fn weapon_type(&self) -> WeaponType {
        self.weapon_type
    }

    pub const fn attack(&self) -> u16 {
        self.attack
    }

    pub const fn weapon_level(&self) -> u8 {
        self.weapon_level
    }

    pub const fn range_m(&self) -> u16 {
        self.range_m
    }

    pub const fn attack_range_class(&self) -> AttackRangeClass {
        self.attack_range_class
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipmentSlot {
    Weapon,
    Armor,
    Accessory,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemEffect {
    RestoreHp { amount: u32 },
    RestoreMp { amount: u32 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SkillTreeGrant {
    Skill {
        skill_id: String,
        rank: u8,
    },
    Perception {
        axis: PerceptionAxis,
        tier: ObservationTier,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillTreeBranch {
    id: String,
    display_name: String,
    description: String,
}

impl SkillTreeBranch {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillTreeNode {
    id: String,
    branch_id: String,
    job_id: CharacterJob,
    domain: SkillTreeNodeDomain,
    display_name: String,
    description: String,
    grant: SkillTreeGrant,
    skill_prerequisites: Vec<SkillRankPrerequisite>,
    point_cost: u16,
    required_job_level: u8,
    prerequisites: Vec<String>,
    initial: bool,
    acquisition: SkillTreeAcquisition,
}

impl SkillTreeNode {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn branch_id(&self) -> &str {
        &self.branch_id
    }
    pub const fn job_id(&self) -> CharacterJob {
        self.job_id
    }
    pub const fn domain(&self) -> SkillTreeNodeDomain {
        self.domain
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub const fn grant(&self) -> &SkillTreeGrant {
        &self.grant
    }
    pub fn skill_prerequisites(&self) -> &[SkillRankPrerequisite] {
        &self.skill_prerequisites
    }
    pub const fn point_cost(&self) -> u16 {
        self.point_cost
    }
    pub const fn required_job_level(&self) -> u8 {
        self.required_job_level
    }
    pub fn prerequisites(&self) -> &[String] {
        &self.prerequisites
    }
    pub const fn initial(&self) -> bool {
        self.initial
    }

    pub const fn acquisition(&self) -> SkillTreeAcquisition {
        self.acquisition
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillTreeAcquisition {
    #[default]
    SkillPoints,
    Quest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkillTreeNodeDomain {
    RoSkill,
    PerceptionExtension,
}

/// A minimum learned rank required before another skill rank can be learned.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillRankPrerequisite {
    skill_id: String,
    rank: u8,
}

impl SkillRankPrerequisite {
    pub fn skill_id(&self) -> &str {
        &self.skill_id
    }

    pub const fn rank(&self) -> u8 {
        self.rank
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillTreeDefinition {
    class_id: String,
    job_id: CharacterJob,
    inherits: Vec<CharacterJob>,
    display_name: String,
    branches: BTreeMap<String, SkillTreeBranch>,
    nodes: BTreeMap<String, SkillTreeNode>,
}

impl SkillTreeDefinition {
    pub fn class_id(&self) -> &str {
        &self.class_id
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    pub const fn job_id(&self) -> CharacterJob {
        self.job_id
    }
    pub fn inherits(&self) -> &[CharacterJob] {
        &self.inherits
    }
    pub fn branch(&self, id: &str) -> Option<&SkillTreeBranch> {
        self.branches.get(id)
    }
    pub fn branches(&self) -> impl Iterator<Item = &SkillTreeBranch> {
        self.branches.values()
    }
    pub fn node(&self, id: &str) -> Option<&SkillTreeNode> {
        self.nodes.get(id)
    }
    pub fn nodes(&self) -> impl Iterator<Item = &SkillTreeNode> {
        self.nodes.values()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShopListing {
    item_id: String,
    buy_price: Option<u64>,
    sell_price: Option<u64>,
}

impl ShopListing {
    pub fn item_id(&self) -> &str {
        &self.item_id
    }
    pub const fn buy_price(&self) -> Option<u64> {
        self.buy_price
    }
    pub const fn sell_price(&self) -> Option<u64> {
        self.sell_price
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShopDefinition {
    id: String,
    display_name: String,
    position: SpawnPoint,
    radius_m: u16,
    listings: BTreeMap<String, ShopListing>,
}

impl ShopDefinition {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }
    pub fn position(&self) -> WorldPosition {
        self.position.position()
    }
    pub const fn radius_m(&self) -> u16 {
        self.radius_m
    }
    pub fn listing(&self, item_id: &str) -> Option<&ShopListing> {
        self.listings.get(item_id)
    }
    pub fn listings(&self) -> impl Iterator<Item = &ShopListing> {
        self.listings.values()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LootEntry {
    item_id: String,
    count: u32,
    chance_basis_points: u16,
}

impl LootEntry {
    pub fn item_id(&self) -> &str {
        &self.item_id
    }

    pub const fn count(&self) -> u32 {
        self.count
    }

    pub const fn chance_basis_points(&self) -> u16 {
        self.chance_basis_points
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LootTable {
    id: String,
    entries: Vec<LootEntry>,
}

impl LootTable {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn entries(&self) -> &[LootEntry] {
        &self.entries
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonsterCombatLoadout {
    attack_skill_id: String,
    secondary_skill: Option<MonsterSecondarySkill>,
    minimum_range_m: u16,
    preferred_range_m: u16,
    maximum_range_m: u16,
}

impl MonsterCombatLoadout {
    pub fn attack_skill_id(&self) -> &str {
        &self.attack_skill_id
    }

    pub fn secondary_skill(&self) -> Option<&MonsterSecondarySkill> {
        self.secondary_skill.as_ref()
    }

    pub const fn minimum_range_m(&self) -> u16 {
        self.minimum_range_m
    }

    pub const fn preferred_range_m(&self) -> u16 {
        self.preferred_range_m
    }

    pub const fn maximum_range_m(&self) -> u16 {
        self.maximum_range_m
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonsterSecondarySkill {
    skill_id: String,
    priority: u8,
    condition: MonsterSecondaryCondition,
}

impl MonsterSecondarySkill {
    pub fn skill_id(&self) -> &str {
        &self.skill_id
    }

    pub const fn priority(&self) -> u8 {
        self.priority
    }

    pub const fn condition(&self) -> &MonsterSecondaryCondition {
        &self.condition
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MonsterSecondaryCondition {
    Always,
    TargetMissingStatus { status_id: String },
    SelfManaBelowAttackCost,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonsterAggroPolicy {
    Passive,
    Proactive,
    Social,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonsterBehavior {
    aggro_policy: MonsterAggroPolicy,
    sight_range_m: u16,
    social_link_range_m: u16,
    leash_range_m: u16,
    patrol_radius_m: u16,
    patrol_interval_ticks: u32,
}

impl MonsterBehavior {
    pub const fn aggro_policy(&self) -> MonsterAggroPolicy {
        self.aggro_policy
    }

    pub const fn sight_range_m(&self) -> u16 {
        self.sight_range_m
    }

    pub const fn social_link_range_m(&self) -> u16 {
        self.social_link_range_m
    }

    pub const fn leash_range_m(&self) -> u16 {
        self.leash_range_m
    }

    pub const fn patrol_radius_m(&self) -> u16 {
        self.patrol_radius_m
    }

    pub const fn patrol_interval_ticks(&self) -> u32 {
        self.patrol_interval_ticks
    }
}

impl MonsterDefinition {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub const fn base_level(&self) -> u8 {
        self.base_level
    }
    pub const fn max_hp(&self) -> u32 {
        self.max_hp
    }
    pub const fn max_mp(&self) -> u32 {
        self.max_mp
    }
    pub const fn race(&self) -> Race {
        self.race
    }
    pub const fn element(&self) -> Element {
        self.element
    }
    pub const fn element_level(&self) -> u8 {
        self.element_level
    }
    pub const fn role(&self) -> NpcRole {
        self.role
    }
    pub fn personality_profile_id(&self) -> &str {
        &self.personality_profile_id
    }
    pub fn appearance_key(&self) -> &str {
        &self.appearance_key
    }
    pub const fn movement_speed_milli_mps(&self) -> u16 {
        self.movement_speed_milli_mps
    }

    pub fn combat_loadout(&self) -> Option<&MonsterCombatLoadout> {
        self.combat_loadout.as_ref()
    }

    pub fn behavior(&self) -> Option<&MonsterBehavior> {
        self.behavior.as_ref()
    }

    pub fn reward(&self) -> Option<&MonsterReward> {
        self.reward.as_ref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpawnPoint {
    x_milli: i32,
    y_milli: i32,
    z_milli: i32,
}

impl SpawnPoint {
    pub fn position(&self) -> WorldPosition {
        WorldPosition::try_new(
            self.x_milli as f32 / 1000.0,
            self.y_milli as f32 / 1000.0,
            self.z_milli as f32 / 1000.0,
        )
        .expect("validated spawn coordinates are finite")
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SpawnRegion {
    id: String,
    maximum_count: u16,
    initial_monsters: Vec<String>,
    monster_cycle: Vec<String>,
    corpse_ticks: u32,
    respawn_ticks: u32,
    spawn_points: Vec<SpawnPoint>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BossEncounterDefinition {
    id: String,
    monster_id: String,
    spawn_point: SpawnPoint,
    corpse_ticks: u32,
    summon: Option<BossSummonDefinition>,
    phases: Vec<BossPhaseDefinition>,
}

impl BossEncounterDefinition {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn monster_id(&self) -> &str {
        &self.monster_id
    }

    pub fn spawn_point(&self) -> WorldPosition {
        self.spawn_point.position()
    }

    pub const fn corpse_ticks(&self) -> u32 {
        self.corpse_ticks
    }

    pub fn summon(&self) -> Option<&BossSummonDefinition> {
        self.summon.as_ref()
    }

    pub fn phases(&self) -> &[BossPhaseDefinition] {
        &self.phases
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BossSummonDefinition {
    monster_id: String,
    maximum_count: u8,
    retry_interval_ticks: u32,
    retry_window_ticks: u32,
    spawn_points: Vec<SpawnPoint>,
}

impl BossSummonDefinition {
    pub fn monster_id(&self) -> &str {
        &self.monster_id
    }

    pub const fn maximum_count(&self) -> u8 {
        self.maximum_count
    }

    pub const fn retry_interval_ticks(&self) -> u32 {
        self.retry_interval_ticks
    }

    pub const fn retry_window_ticks(&self) -> u32 {
        self.retry_window_ticks
    }

    pub fn spawn_points(&self) -> &[SpawnPoint] {
        &self.spawn_points
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BossPhaseDefinition {
    id: String,
    display_name: String,
    enter_at_hp_percent: Option<u8>,
    summon_count: u8,
    combat_loadout: MonsterCombatLoadout,
}

impl BossPhaseDefinition {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub const fn enter_at_hp_percent(&self) -> Option<u8> {
        self.enter_at_hp_percent
    }

    pub const fn summon_count(&self) -> u8 {
        self.summon_count
    }

    pub fn combat_loadout(&self) -> &MonsterCombatLoadout {
        &self.combat_loadout
    }
}

impl SpawnRegion {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub const fn maximum_count(&self) -> u16 {
        self.maximum_count
    }
    pub fn initial_monsters(&self) -> &[String] {
        &self.initial_monsters
    }
    pub fn monster_cycle(&self) -> &[String] {
        &self.monster_cycle
    }
    pub const fn corpse_ticks(&self) -> u32 {
        self.corpse_ticks
    }
    pub const fn respawn_ticks(&self) -> u32 {
        self.respawn_ticks
    }
    pub fn spawn_points(&self) -> &[SpawnPoint] {
        &self.spawn_points
    }
}

/// Deterministic actor-level decision preferences, independent from combat role.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NpcPersonalityProfile {
    id: String,
    mastery: u8,
    reaction_speed: u8,
    aggression: u8,
    caution: u8,
    coordination: u8,
    resource_management: u8,
    threat_management: u8,
}

impl NpcPersonalityProfile {
    fn compatibility_default() -> Self {
        Self {
            id: "default".to_owned(),
            mastery: 50,
            reaction_speed: 100,
            aggression: 50,
            caution: 50,
            coordination: 50,
            resource_management: 50,
            threat_management: 50,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub const fn mastery(&self) -> u8 {
        self.mastery
    }

    pub const fn reaction_speed(&self) -> u8 {
        self.reaction_speed
    }

    pub const fn aggression(&self) -> u8 {
        self.aggression
    }

    pub const fn caution(&self) -> u8 {
        self.caution
    }

    pub const fn coordination(&self) -> u8 {
        self.coordination
    }

    pub const fn resource_management(&self) -> u8 {
        self.resource_management
    }

    pub const fn threat_management(&self) -> u8 {
        self.threat_management
    }
}

/// Optional per-character replacements for the existing seven personality axes.
/// Overrides do not alter the content profile identity or any progression value.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NpcPersonalityOverrides {
    mastery: Option<u8>,
    reaction_speed: Option<u8>,
    aggression: Option<u8>,
    caution: Option<u8>,
    coordination: Option<u8>,
    resource_management: Option<u8>,
    threat_management: Option<u8>,
}

impl NpcPersonalityOverrides {
    #[allow(clippy::too_many_arguments)]
    pub fn try_new(
        mastery: Option<u8>,
        reaction_speed: Option<u8>,
        aggression: Option<u8>,
        caution: Option<u8>,
        coordination: Option<u8>,
        resource_management: Option<u8>,
        threat_management: Option<u8>,
    ) -> Option<Self> {
        [
            mastery,
            reaction_speed,
            aggression,
            caution,
            coordination,
            resource_management,
            threat_management,
        ]
        .into_iter()
        .flatten()
        .all(|value| value <= 100)
        .then_some(Self {
            mastery,
            reaction_speed,
            aggression,
            caution,
            coordination,
            resource_management,
            threat_management,
        })
    }

    pub fn apply(self, base: &NpcPersonalityProfile) -> NpcPersonalityProfile {
        NpcPersonalityProfile {
            id: base.id.clone(),
            mastery: self.mastery.unwrap_or(base.mastery),
            reaction_speed: self.reaction_speed.unwrap_or(base.reaction_speed),
            aggression: self.aggression.unwrap_or(base.aggression),
            caution: self.caution.unwrap_or(base.caution),
            coordination: self.coordination.unwrap_or(base.coordination),
            resource_management: self.resource_management.unwrap_or(base.resource_management),
            threat_management: self.threat_management.unwrap_or(base.threat_management),
        }
    }
}

impl NpcRoleDefinition {
    pub const fn role(&self) -> NpcRole {
        self.role
    }
    pub const fn race(&self) -> Race {
        self.race
    }
    pub const fn element(&self) -> Element {
        self.element
    }
    pub const fn element_level(&self) -> u8 {
        self.element_level
    }
    pub fn attack_skill(&self) -> &str {
        &self.attack_skill
    }
    pub fn taunt_skill(&self) -> Option<&str> {
        self.taunt_skill.as_deref()
    }
    pub fn defense_skill(&self) -> Option<&str> {
        self.defense_skill.as_deref()
    }
    pub fn defense_status(&self) -> Option<&str> {
        self.defense_status.as_deref()
    }
    pub fn mana_restore_skill(&self) -> Option<&str> {
        self.mana_restore_skill.as_deref()
    }
    pub fn area_skill(&self) -> Option<&str> {
        self.area_skill.as_deref()
    }
    pub fn fade_skill(&self) -> Option<&str> {
        self.fade_skill.as_deref()
    }
    pub fn personality_profile_id(&self) -> &str {
        &self.personality_profile_id
    }
    pub const fn preferred_range_m(&self) -> u16 {
        self.preferred_range_m
    }
    pub const fn minimum_range_m(&self) -> u16 {
        self.minimum_range_m
    }
    pub const fn maximum_range_m(&self) -> u16 {
        self.maximum_range_m
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetRule {
    SelfOnly,
    Friendly,
    FriendlyOrUndeadHostile,
    FriendlyOrDemonOrUndeadHostile,
    FriendlyKnockedOut,
    Hostile,
    GroundPosition,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillActivationKind {
    #[default]
    Active,
    Passive,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillEffectScope {
    #[default]
    SingleTarget,
    PartyArea,
    HostileArea,
}

/// Explicit skill-level damage formula selection. Unspecified skills keep their existing effect semantics.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillDamageFormula {
    PreRenewalMagic,
    PreRenewalPhysical,
}

/// Explicit skill-level healing formula selection.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillHealingFormula {
    PreRenewalAlHeal,
}

/// Typed non-combat result produced by a skill through the regular cast path.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillCraftingEffect {
    AquaBenedicta,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillDefinition {
    display_name: String,
    description: String,
    activation: SkillActivationKind,
    effect_scope: SkillEffectScope,
    job_id: Option<CharacterJob>,
    catalog_effect: Option<SkillCatalogEffect>,
    catalog_area_radius_m: Option<u16>,
    item_costs: Vec<SkillItemCost>,
    rank_parameters: Vec<SkillRankParameters>,
    effect_ids: Vec<String>,
    damage_formula: Option<SkillDamageFormula>,
    attack_range_class: Option<AttackRangeClass>,
    damage_element: Option<Element>,
    healing_formula: Option<SkillHealingFormula>,
    dex_cast_reduction: bool,
    success_formula: Option<SkillSuccessFormula>,
    target: TargetRule,
    range_m: u16,
    requires_line_of_sight: bool,
    mana_cost: u32,
    cast_ticks: u32,
    cooldown_ticks: u32,
    gcd_ticks: u32,
    recovery_ticks: u32,
    interrupt_on_movement: bool,
    area_targeting: Option<AreaTargeting>,
    ground_unit: Option<GroundUnitDefinition>,
    world_transfer: Option<SkillWorldTransfer>,
    crafting_effect: Option<SkillCraftingEffect>,
    player_classes: std::collections::BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillWorldTransfer {
    Teleport,
    WarpPortal,
}

/// Small content description for an authored ground field. The runtime stores only the placed
/// unit data; collision behavior is driven by these source-comparable fields.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroundUnitDefinition {
    layout: u8,
    duration_ticks: u32,
    no_damage: bool,
    no_enemy: bool,
    no_reiteration: bool,
    no_overlap: bool,
    no_foot_set: bool,
    ranged_single_unit: bool,
    active_instance_limit: Option<u8>,
    conflict_skill_ids: Vec<String>,
}

impl GroundUnitDefinition {
    pub const fn layout(&self) -> u8 {
        self.layout
    }
    pub const fn duration_ticks(&self) -> u32 {
        self.duration_ticks
    }
    pub const fn no_damage(&self) -> bool {
        self.no_damage
    }
    pub const fn no_enemy(&self) -> bool {
        self.no_enemy
    }
    pub const fn no_reiteration(&self) -> bool {
        self.no_reiteration
    }
    pub const fn no_overlap(&self) -> bool {
        self.no_overlap
    }
    pub const fn no_foot_set(&self) -> bool {
        self.no_foot_set
    }
    pub const fn ranged_single_unit(&self) -> bool {
        self.ranged_single_unit
    }
    pub const fn active_instance_limit(&self) -> Option<u8> {
        self.active_instance_limit
    }
    pub fn conflict_skill_ids(&self) -> &[String] {
        &self.conflict_skill_ids
    }
}

/// Rank-scoped resource, timing, reach and generic effect parameters.
/// Effect parameters are data only in Phase 2-C; individual skill effect execution is later work.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillRankParameters {
    rank: u8,
    display_name: Option<String>,
    mana_cost: u32,
    hp_cost: u32,
    cast_ticks: u32,
    cooldown_ticks: u32,
    gcd_ticks: u32,
    recovery_ticks: u32,
    range_m: u16,
    effect: SkillRankEffectParameters,
    execution_state: SkillExecutionState,
    effect_ids: Vec<String>,
}

impl SkillRankParameters {
    pub const fn rank(&self) -> u8 {
        self.rank
    }
    pub fn display_name(&self) -> Option<&str> {
        self.display_name.as_deref()
    }
    pub const fn mana_cost(&self) -> u32 {
        self.mana_cost
    }
    pub const fn hp_cost(&self) -> u32 {
        self.hp_cost
    }
    pub const fn cast_ticks(&self) -> u32 {
        self.cast_ticks
    }
    pub const fn cooldown_ticks(&self) -> u32 {
        self.cooldown_ticks
    }
    pub const fn gcd_ticks(&self) -> u32 {
        self.gcd_ticks
    }
    pub const fn recovery_ticks(&self) -> u32 {
        self.recovery_ticks
    }
    pub const fn range_m(&self) -> u16 {
        self.range_m
    }
    pub const fn effect(&self) -> SkillRankEffectParameters {
        self.effect
    }

    pub const fn execution_state(&self) -> SkillExecutionState {
        self.execution_state
    }

    pub fn effect_ids(&self) -> &[String] {
        &self.effect_ids
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillSuccessFormula {
    PreRenewalDecreaseAgi,
    PreRenewalSignumCrucis,
}

/// Fixed-source effect category retained for catalog display and acceptance only.
/// It is deliberately separate from `effect_ids`, which drive combat execution.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillCatalogEffect {
    PassiveSpRecovery,
    ShortRangePhysicalBlock,
    ResurrectionOrUndeadAttack,
    MaceWeaponAttack,
    WeaponAndMagicAttackIncrease,
    NextVariableCastReduction,
    HolyWeaponElement,
    HolyArmorArea,
    GroundHealing,
    SuppressPoisonRecoveryBlock,
    StatusRecovery,
    KyrieShield,
    DoubleSpRegeneration,
    IncreaseLuck,
    Silence,
    UndeadInstantKillOrHolyDamage,
    DoubleNextHit,
    HolyGroundAttack,
    RedemptioUnresolved,
}

impl SkillCatalogEffect {
    pub const fn key(self) -> &'static str {
        match self {
            Self::PassiveSpRecovery => "passive_sp_recovery",
            Self::ShortRangePhysicalBlock => "short_range_physical_block",
            Self::ResurrectionOrUndeadAttack => "resurrection_or_undead_attack",
            Self::MaceWeaponAttack => "mace_weapon_attack",
            Self::WeaponAndMagicAttackIncrease => "weapon_and_magic_attack_increase",
            Self::NextVariableCastReduction => "next_variable_cast_reduction",
            Self::HolyWeaponElement => "holy_weapon_element",
            Self::HolyArmorArea => "holy_armor_area",
            Self::GroundHealing => "ground_healing",
            Self::SuppressPoisonRecoveryBlock => "suppress_poison_recovery_block",
            Self::StatusRecovery => "status_recovery",
            Self::KyrieShield => "kyrie_shield",
            Self::DoubleSpRegeneration => "double_sp_regeneration",
            Self::IncreaseLuck => "increase_luck",
            Self::Silence => "silence",
            Self::UndeadInstantKillOrHolyDamage => "undead_instant_kill_or_holy_damage",
            Self::DoubleNextHit => "double_next_hit",
            Self::HolyGroundAttack => "holy_ground_attack",
            Self::RedemptioUnresolved => "redemptio_unresolved",
        }
    }
}

/// Catalog-only catalyst metadata. Combat requests do not consume these items.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillItemCost {
    item_id: String,
    amount: u32,
}

impl SkillItemCost {
    pub fn item_id(&self) -> &str {
        &self.item_id
    }

    pub const fn amount(&self) -> u32 {
        self.amount
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum SkillExecutionState {
    #[default]
    Implemented,
    LegacyCompatible,
    NotImplemented,
}

impl SkillExecutionState {
    pub const fn is_usable(self) -> bool {
        !matches!(self, Self::NotImplemented)
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Implemented => "implemented",
            Self::LegacyCompatible => "legacy_compatible",
            Self::NotImplemented => "not_implemented",
        }
    }
}

/// Generic values that later job phases can interpret without changing the rank contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SkillRankEffectParameters {
    power_basis_points: u32,
    flat_amount: u32,
    duration_ticks: u32,
}

impl SkillRankEffectParameters {
    pub const fn power_basis_points(self) -> u32 {
        self.power_basis_points
    }
    pub const fn flat_amount(self) -> u32 {
        self.flat_amount
    }
    pub const fn duration_ticks(self) -> u32 {
        self.duration_ticks
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AreaTargeting {
    shape: AreaTargetShape,
    telegraph_ticks: u32,
}

impl AreaTargeting {
    pub const fn shape(self) -> AreaTargetShape {
        self.shape
    }

    pub const fn telegraph_ticks(self) -> u32 {
        self.telegraph_ticks
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AreaTargetShape {
    Cone {
        range_m: u16,
        half_angle_degrees: u16,
    },
    Circle {
        radius_m: u16,
    },
}

impl SkillDefinition {
    pub const fn activation(&self) -> SkillActivationKind {
        self.activation
    }

    pub const fn effect_scope(&self) -> SkillEffectScope {
        self.effect_scope
    }

    pub const fn job_id(&self) -> Option<CharacterJob> {
        self.job_id
    }

    pub const fn catalog_effect(&self) -> Option<SkillCatalogEffect> {
        self.catalog_effect
    }

    pub const fn catalog_area_radius_m(&self) -> Option<u16> {
        self.catalog_area_radius_m
    }

    pub fn item_costs(&self) -> &[SkillItemCost] {
        &self.item_costs
    }

    pub fn max_rank(&self) -> u8 {
        self.rank_parameters
            .last()
            .map_or(1, SkillRankParameters::rank)
    }

    pub fn rank_parameters(&self, rank: u8) -> Option<&SkillRankParameters> {
        rank.checked_sub(1)
            .and_then(|index| self.rank_parameters.get(usize::from(index)))
            .filter(|parameters| parameters.rank() == rank)
    }

    pub fn rank_parameters_all(&self) -> &[SkillRankParameters] {
        &self.rank_parameters
    }

    pub fn player_classes(&self) -> impl Iterator<Item = &str> {
        self.player_classes.iter().map(String::as_str)
    }

    pub fn player_learnable_for(&self, class_id: &str) -> bool {
        self.player_classes.contains(class_id)
    }
    pub fn display_name(&self) -> &str {
        &self.display_name
    }

    pub fn description(&self) -> &str {
        &self.description
    }

    pub fn effect_ids(&self) -> &[String] {
        &self.effect_ids
    }
    pub const fn damage_formula(&self) -> Option<SkillDamageFormula> {
        self.damage_formula
    }

    pub const fn attack_range_class(&self) -> Option<AttackRangeClass> {
        self.attack_range_class
    }

    pub const fn damage_element(&self) -> Option<Element> {
        self.damage_element
    }

    pub const fn healing_formula(&self) -> Option<SkillHealingFormula> {
        self.healing_formula
    }
    pub const fn dex_cast_reduction(&self) -> bool {
        self.dex_cast_reduction
    }
    pub const fn success_formula(&self) -> Option<SkillSuccessFormula> {
        self.success_formula
    }
    pub const fn target(&self) -> TargetRule {
        self.target
    }
    pub const fn range_m(&self) -> u16 {
        self.range_m
    }
    pub const fn requires_line_of_sight(&self) -> bool {
        self.requires_line_of_sight
    }
    pub const fn mana_cost(&self) -> u32 {
        self.mana_cost
    }
    pub const fn cast_ticks(&self) -> u32 {
        self.cast_ticks
    }
    pub const fn cooldown_ticks(&self) -> u32 {
        self.cooldown_ticks
    }
    pub const fn gcd_ticks(&self) -> u32 {
        self.gcd_ticks
    }
    pub const fn recovery_ticks(&self) -> u32 {
        self.recovery_ticks
    }
    pub const fn interrupt_on_movement(&self) -> bool {
        self.interrupt_on_movement
    }
    pub const fn area_targeting(&self) -> Option<AreaTargeting> {
        self.area_targeting
    }

    pub fn ground_unit(&self) -> Option<&GroundUnitDefinition> {
        self.ground_unit.as_ref()
    }

    pub const fn world_transfer(&self) -> Option<SkillWorldTransfer> {
        self.world_transfer
    }

    pub const fn crafting_effect(&self) -> Option<SkillCraftingEffect> {
        self.crafting_effect
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum StatusClassification {
    Beneficial,
    Harmful,
}

impl StatusClassification {
    pub const fn is_harmful(self) -> bool {
        matches!(self, Self::Harmful)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum StatusStacking {
    Refresh,
    /// Keep one status instance per target, replacing the previous source as well as its value.
    Replace,
    Stack {
        maximum_stacks: u8,
    },
}

impl StatusStacking {
    pub const fn maximum_stacks(self) -> u8 {
        match self {
            Self::Refresh | Self::Replace => 1,
            Self::Stack { maximum_stacks } => maximum_stacks,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatusModifier {
    HealOverTime {
        amount: u32,
    },
    DamageOverTime {
        amount: u32,
    },
    Shield {
        amount: u32,
    },
    DamageBonus {
        basis_points: u32,
    },
    DamageReduction {
        basis_points: u32,
    },
    HealingReceivedReduction {
        basis_points: u32,
    },
    WeaponAttackBonusPerRank {
        amount: u32,
    },
    MagicAttackBonusPerRank {
        amount: u32,
    },
    ManaRecoveryRate {
        basis_points: u32,
    },
    StatBonus {
        stat: BaseStat,
        amount: i32,
    },
    StatBonusFlat {
        stat: BaseStat,
        amount: i32,
    },
    MovementSpeedRate {
        amount: i16,
    },
    PhysicalSoftDefensePercent {
        base_percent: i16,
        per_rank_percent: i16,
        before_random_roll: bool,
    },
    /// Typed marker for a status that Ruwach can reveal and remove.
    Concealment,
    /// A self-centered aura that scans its horizontal cell square every core tick.
    RuwachAura {
        radius_m: u16,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatusDefinition {
    id: String,
    short_name: String,
    description: Option<String>,
    classification: StatusClassification,
    duration_ticks: u32,
    permanent: bool,
    period_ticks: Option<u32>,
    dispellable: bool,
    stacking: StatusStacking,
    modifiers: Vec<StatusModifier>,
}

impl StatusDefinition {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn short_name(&self) -> &str {
        &self.short_name
    }
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub const fn classification(&self) -> StatusClassification {
        self.classification
    }
    pub const fn duration_ticks(&self) -> u32 {
        self.duration_ticks
    }
    pub const fn permanent(&self) -> bool {
        self.permanent
    }
    pub const fn period_ticks(&self) -> Option<u32> {
        self.period_ticks
    }
    pub const fn dispellable(&self) -> bool {
        self.dispellable
    }
    pub const fn stacking(&self) -> StatusStacking {
        self.stacking
    }
    pub fn modifiers(&self) -> &[StatusModifier] {
        &self.modifiers
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkillEffect {
    Damage { amount: u32 },
    Heal { amount: u32 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum EffectDefinition {
    Damage {
        amount: u32,
    },
    Heal {
        amount: u32,
    },
    Revive {
        hp_percent: u8,
        mp_percent: u8,
    },
    ApplyStatus {
        status_id: String,
    },
    RemoveStatus {
        status_id: String,
    },
    Cleanse {
        maximum_count: u16,
    },
    RestoreMana {
        amount: u32,
    },
    ModifyThreat {
        mode: ThreatMode,
    },
    PassiveSpRecovery {
        flat_per_rank: u32,
        maximum_mp_divisor: u32,
    },
    MaceWeaponAttack {
        amount_per_rank: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThreatMode {
    Taunt { margin: u64 },
    Fade { basis_points: u16 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentError {
    file: String,
    path: String,
    line: Option<usize>,
    column: Option<usize>,
    message: String,
}

impl ContentError {
    pub fn file(&self) -> &str {
        &self.file
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub const fn line(&self) -> Option<usize> {
        self.line
    }
    pub const fn column(&self) -> Option<usize> {
        self.column
    }
}

impl std::fmt::Display for ContentError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} at {}", self.file, self.path)?;
        if let (Some(line), Some(column)) = (self.line, self.column) {
            write!(formatter, " (line {line}, column {column})")?;
        }
        write!(formatter, ": {}", self.message)
    }
}

impl std::error::Error for ContentError {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawContentPack {
    #[serde(default)]
    content_version: Option<String>,
    effects: Vec<RawEffect>,
    skills: Vec<RawSkill>,
    #[serde(default)]
    statuses: Vec<RawStatus>,
    #[serde(default)]
    diagnostic_effects: Vec<RawDiagnosticEffect>,
    #[serde(default)]
    npc_roles: Vec<RawNpcRole>,
    #[serde(default)]
    npc_personality_profiles: Vec<RawNpcPersonalityProfile>,
    #[serde(default)]
    monsters: Vec<RawMonsterDefinition>,
    #[serde(default)]
    spawn_regions: Vec<RawSpawnRegion>,
    #[serde(default)]
    boss_encounters: Vec<RawBossEncounter>,
    #[serde(default)]
    progression: Option<RawProgressionRules>,
    #[serde(default)]
    items: Vec<RawItemDefinition>,
    #[serde(default)]
    loot_tables: Vec<RawLootTable>,
    #[serde(default)]
    skill_trees: Vec<RawSkillTree>,
    #[serde(default)]
    shops: Vec<RawShop>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProgressionRules {
    base_level_cap: NonZeroU8,
    job_level_cap: NonZeroU8,
    base_xp_thresholds: Vec<u64>,
    job_xp_thresholds: Vec<u64>,
    second_job_xp_thresholds: Vec<u64>,
    job_skill_points_per_level: NonZeroU16,
    maximum_base_stat: NonZeroU16,
    stat_coefficients: RawProgressionCoefficients,
    wallet_cap: NonZeroU64,
    inventory_stack_cap: NonZeroU32,
    reward_seed: u64,
    classes: Vec<RawProgressionClass>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProgressionCoefficients {
    hp_per_vitality: NonZeroU32,
    mp_per_intelligence: NonZeroU32,
    power_basis_points_per_point: NonZeroU32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProgressionClass {
    id: String,
    display_name: String,
    role: ProgressionRole,
    damage_stat: BaseStat,
    healing_stat: BaseStat,
    initial_max_hp: NonZeroU32,
    initial_max_mp: u32,
    initial_stats: RawBaseStats,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBaseStats {
    str: u16,
    vit: u16,
    agi: u16,
    int: u16,
    dex: u16,
    luk: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawItemDefinition {
    id: String,
    display_name: String,
    kind: RawItemKind,
    #[serde(default)]
    stack_cap: Option<NonZeroU32>,
    #[serde(default)]
    effect: Option<RawItemEffect>,
    #[serde(default)]
    cooldown_ticks: Option<NonZeroU32>,
    #[serde(default)]
    equipment: Option<RawEquipmentDefinition>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RawItemKind {
    Material,
    Consumable,
    Equipment,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum RawItemEffect {
    RestoreHp { amount: NonZeroU32 },
    RestoreMp { amount: NonZeroU32 },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEquipmentDefinition {
    slot: EquipmentSlot,
    #[serde(default)]
    weapon_type: Option<WeaponType>,
    #[serde(default)]
    attack: Option<u16>,
    #[serde(default)]
    weapon_level: Option<NonZeroU8>,
    #[serde(default)]
    range_m: Option<NonZeroU16>,
    #[serde(default)]
    attack_range_class: Option<AttackRangeClass>,
    #[serde(default)]
    stat_bonuses: Option<RawStatBonuses>,
    #[serde(default)]
    perception_bonuses: Vec<RawPerceptionBonus>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStatBonuses {
    #[serde(default)]
    str: u16,
    #[serde(default)]
    vit: u16,
    #[serde(default)]
    agi: u16,
    #[serde(default)]
    int: u16,
    #[serde(default)]
    dex: u16,
    #[serde(default)]
    luk: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPerceptionBonus {
    axis: PerceptionAxis,
    tier: ObservationTier,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkillTree {
    class_id: String,
    #[serde(default)]
    job_id: Option<CharacterJob>,
    #[serde(default)]
    inherits: Vec<CharacterJob>,
    display_name: String,
    branches: Vec<RawSkillTreeBranch>,
    nodes: Vec<RawSkillTreeNode>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkillTreeBranch {
    id: String,
    display_name: String,
    #[serde(default)]
    description: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkillTreeNode {
    id: String,
    branch: String,
    #[serde(default)]
    job_id: Option<CharacterJob>,
    display_name: String,
    description: String,
    grant: RawSkillTreeGrant,
    #[serde(default)]
    skill_prerequisites: Vec<RawSkillRankPrerequisite>,
    point_cost: u16,
    required_job_level: NonZeroU8,
    prerequisites: Vec<String>,
    #[serde(default)]
    initial: bool,
    #[serde(default)]
    acquisition: SkillTreeAcquisition,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum RawSkillTreeGrant {
    Skill {
        skill_id: String,
        #[serde(default = "default_skill_rank")]
        rank: u8,
    },
    Perception {
        axis: PerceptionAxis,
        tier: ObservationTier,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkillRankPrerequisite {
    skill_id: String,
    rank: NonZeroU8,
}

const fn default_skill_rank() -> u8 {
    1
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawShop {
    id: String,
    display_name: String,
    position: RawSpawnPoint,
    radius_m: NonZeroU16,
    items: Vec<RawShopListing>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawShopListing {
    item_id: String,
    #[serde(default)]
    buy_price: Option<NonZeroU64>,
    #[serde(default)]
    sell_price: Option<NonZeroU64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLootTable {
    id: String,
    entries: Vec<RawLootEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLootEntry {
    item_id: String,
    count: NonZeroU32,
    chance_basis_points: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNpcPersonalityProfile {
    id: String,
    mastery: u16,
    reaction_speed: u16,
    aggression: u16,
    caution: u16,
    coordination: u16,
    resource_management: u16,
    threat_management: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNpcRole {
    role: NpcRole,
    #[serde(default = "default_npc_race")]
    race: Race,
    #[serde(default = "default_npc_element")]
    element: Element,
    #[serde(default = "default_monster_element_level")]
    element_level: u8,
    attack_skill: String,
    #[serde(default)]
    taunt_skill: Option<String>,
    #[serde(default)]
    defense_skill: Option<String>,
    #[serde(default)]
    defense_status: Option<String>,
    #[serde(default)]
    mana_restore_skill: Option<String>,
    #[serde(default)]
    area_skill: Option<String>,
    #[serde(default)]
    fade_skill: Option<String>,
    #[serde(default)]
    personality_profile_id: Option<String>,
    #[serde(default)]
    minimum_range_m: Option<NonZeroU16>,
    preferred_range_m: NonZeroU16,
    #[serde(default)]
    maximum_range_m: Option<NonZeroU16>,
}

fn default_npc_race() -> Race {
    Race::DemiHuman
}

fn default_npc_element() -> Element {
    Element::Neutral
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMonsterDefinition {
    id: String,
    display_name: String,
    #[serde(default = "default_monster_base_level")]
    base_level: NonZeroU8,
    max_hp: NonZeroU32,
    max_mp: u32,
    #[serde(default = "default_monster_race")]
    race: Race,
    #[serde(default = "default_monster_element")]
    element: Element,
    #[serde(default = "default_monster_element_level")]
    element_level: u8,
    role: NpcRole,
    personality_profile_id: String,
    appearance_key: String,
    movement_speed_milli_mps: NonZeroU16,
    #[serde(default)]
    combat_loadout: Option<RawMonsterCombatLoadout>,
    #[serde(default)]
    behavior: Option<RawMonsterBehavior>,
    #[serde(default)]
    reward: Option<RawMonsterReward>,
}

fn default_monster_race() -> Race {
    Race::Formless
}

fn default_monster_base_level() -> NonZeroU8 {
    NonZeroU8::new(1).expect("one is non-zero")
}

fn default_monster_element() -> Element {
    Element::Neutral
}

fn default_monster_element_level() -> u8 {
    1
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMonsterReward {
    base_xp: u64,
    job_xp: u64,
    currency: u64,
    #[serde(default)]
    loot_table_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMonsterCombatLoadout {
    attack_skill_id: String,
    #[serde(default)]
    secondary_skill: Option<RawMonsterSecondarySkill>,
    minimum_range_m: u16,
    preferred_range_m: NonZeroU16,
    maximum_range_m: NonZeroU16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMonsterSecondarySkill {
    skill_id: String,
    priority: u16,
    condition: MonsterSecondaryCondition,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMonsterBehavior {
    aggro_policy: MonsterAggroPolicy,
    sight_range_m: NonZeroU16,
    #[serde(default)]
    social_link_range_m: u16,
    leash_range_m: NonZeroU16,
    #[serde(default)]
    patrol_radius_m: u16,
    patrol_interval_ticks: NonZeroU32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpawnRegion {
    id: String,
    maximum_count: NonZeroU16,
    initial_monsters: Vec<String>,
    monster_cycle: Vec<String>,
    corpse_ticks: NonZeroU32,
    respawn_ticks: NonZeroU32,
    spawn_points: Vec<RawSpawnPoint>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBossEncounter {
    id: String,
    monster_id: String,
    spawn_point: RawSpawnPoint,
    corpse_ticks: NonZeroU32,
    #[serde(default)]
    summon: Option<RawBossSummon>,
    phases: Vec<RawBossPhase>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBossSummon {
    monster_id: String,
    maximum_count: NonZeroU16,
    retry_interval_ticks: NonZeroU32,
    retry_window_ticks: NonZeroU32,
    spawn_points: Vec<RawSpawnPoint>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBossPhase {
    id: String,
    display_name: String,
    #[serde(default)]
    enter_at_hp_percent: Option<u8>,
    #[serde(default)]
    summon_count: u8,
    combat_loadout: RawMonsterCombatLoadout,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpawnPoint {
    x: f64,
    y: f64,
    z: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEffect {
    id: String,
    kind: String,
    #[serde(default)]
    amount: Option<u32>,
    #[serde(default)]
    status_id: Option<String>,
    #[serde(default)]
    maximum_count: Option<NonZeroU16>,
    #[serde(default)]
    resource: Option<String>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    margin: Option<u64>,
    #[serde(default)]
    basis_points: Option<u32>,
    #[serde(default)]
    hp_percent: Option<u8>,
    #[serde(default)]
    mp_percent: Option<u8>,
    #[serde(default)]
    maximum_mp_divisor: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkill {
    id: String,
    #[serde(default)]
    job_id: Option<CharacterJob>,
    #[serde(default)]
    catalog_effect: Option<SkillCatalogEffect>,
    #[serde(default)]
    catalog_area_radius_m: Option<NonZeroU16>,
    #[serde(default)]
    item_costs: Vec<RawSkillItemCost>,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    player_classes: Vec<String>,
    #[serde(default)]
    effect_id: Option<String>,
    #[serde(default)]
    effect_ids: Option<Vec<String>>,
    #[serde(default)]
    execution_state: SkillExecutionState,
    #[serde(default)]
    activation: SkillActivationKind,
    #[serde(default)]
    effect_scope: SkillEffectScope,
    #[serde(default)]
    damage_formula: Option<SkillDamageFormula>,
    #[serde(default)]
    attack_range_class: Option<AttackRangeClass>,
    #[serde(default)]
    damage_element: Option<Element>,
    #[serde(default)]
    healing_formula: Option<SkillHealingFormula>,
    #[serde(default)]
    dex_cast_reduction: bool,
    #[serde(default)]
    success_formula: Option<SkillSuccessFormula>,
    target: TargetRule,
    range_m: u16,
    requires_line_of_sight: bool,
    mana_cost: u32,
    cast_ticks: u32,
    cooldown_ticks: u32,
    gcd_ticks: u32,
    recovery_ticks: u32,
    interrupt_on_movement: bool,
    #[serde(default)]
    rank_parameters: Vec<RawSkillRankParameters>,
    #[serde(default)]
    area: Option<RawAreaTargeting>,
    #[serde(default)]
    ground_unit: Option<RawGroundUnitDefinition>,
    #[serde(default)]
    world_transfer: Option<SkillWorldTransfer>,
    #[serde(default)]
    crafting_effect: Option<SkillCraftingEffect>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGroundUnitDefinition {
    layout: u8,
    duration_ticks: NonZeroU32,
    #[serde(default)]
    no_damage: bool,
    #[serde(default)]
    no_enemy: bool,
    #[serde(default)]
    no_reiteration: bool,
    #[serde(default)]
    no_overlap: bool,
    #[serde(default)]
    no_foot_set: bool,
    #[serde(default)]
    ranged_single_unit: bool,
    #[serde(default)]
    active_instance_limit: Option<NonZeroU8>,
    #[serde(default)]
    conflict_skill_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkillRankParameters {
    rank: NonZeroU8,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    mana_cost: Option<u32>,
    #[serde(default)]
    hp_cost: Option<u32>,
    #[serde(default)]
    cast_ticks: Option<u32>,
    #[serde(default)]
    cooldown_ticks: Option<u32>,
    #[serde(default)]
    gcd_ticks: Option<u32>,
    #[serde(default)]
    recovery_ticks: Option<u32>,
    #[serde(default)]
    range_m: Option<u16>,
    #[serde(default)]
    effect: Option<RawSkillRankEffectParameters>,
    #[serde(default)]
    execution_state: Option<SkillExecutionState>,
    #[serde(default)]
    effect_ids: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkillItemCost {
    item_id: String,
    amount: NonZeroU32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkillRankEffectParameters {
    #[serde(default)]
    power_basis_points: Option<u32>,
    #[serde(default)]
    flat_amount: Option<u32>,
    #[serde(default)]
    duration_ticks: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAreaTargeting {
    kind: String,
    #[serde(default)]
    range_m: Option<NonZeroU16>,
    #[serde(default)]
    half_angle_degrees: Option<u16>,
    #[serde(default)]
    radius_m: Option<NonZeroU16>,
    telegraph_ticks: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStatus {
    id: String,
    #[serde(default)]
    short_name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    classification: String,
    duration_ticks: NonZeroU32,
    #[serde(default)]
    permanent: bool,
    #[serde(default)]
    identity_only: bool,
    #[serde(default)]
    period_ticks: Option<NonZeroU32>,
    dispellable: bool,
    stacking: String,
    #[serde(default)]
    maximum_stacks: Option<u8>,
    modifiers: Vec<RawStatusModifier>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStatusModifier {
    kind: String,
    #[serde(default)]
    amount: Option<i32>,
    #[serde(default)]
    basis_points: Option<u32>,
    #[serde(default)]
    stat: Option<BaseStat>,
    #[serde(default)]
    base_percent: Option<i16>,
    #[serde(default)]
    per_rank_percent: Option<i16>,
    #[serde(default)]
    before_random_roll: bool,
    #[serde(default)]
    radius_m: Option<NonZeroU16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDiagnosticEffect {
    id: String,
    effect_id: String,
}

fn validate_xp_curve(file: &str, path: &str, curve: &[u64], cap: u8) -> Result<(), ContentError> {
    if curve.len() != usize::from(cap) {
        return Err(ContentError::semantic(
            file,
            path.to_owned(),
            format!("XP curve must have exactly {cap} cumulative thresholds"),
        ));
    }
    if curve.first() != Some(&0) {
        return Err(ContentError::semantic(
            file,
            format!("{path}[0]"),
            "level 1 cumulative XP threshold must be 0".to_owned(),
        ));
    }
    for index in 1..curve.len() {
        if curve[index] <= curve[index - 1] {
            return Err(ContentError::semantic(
                file,
                format!("{path}[{index}]"),
                "cumulative XP thresholds must be strictly increasing".to_owned(),
            ));
        }
    }
    Ok(())
}

fn parse_progression_rules(
    file: &str,
    raw: RawProgressionRules,
) -> Result<ProgressionRules, ContentError> {
    let base_cap = raw.base_level_cap.get();
    let job_cap = raw.job_level_cap.get();
    use crate::formulas::pre_renewal::{CLASSIC_BASE_LEVEL_MAX, CLASSIC_STAT_MAX};
    for (path, value, maximum) in [
        (
            "$.progression.base_level_cap",
            u16::from(base_cap),
            u16::from(CLASSIC_BASE_LEVEL_MAX),
        ),
        (
            "$.progression.maximum_base_stat",
            raw.maximum_base_stat.get(),
            u16::from(CLASSIC_STAT_MAX),
        ),
    ] {
        if value > maximum {
            return Err(ContentError::semantic(
                file,
                path.to_owned(),
                format!("cap must be at most {maximum}"),
            ));
        }
    }
    validate_xp_curve(
        file,
        "$.progression.base_xp_thresholds",
        &raw.base_xp_thresholds,
        base_cap,
    )?;
    validate_xp_curve(
        file,
        "$.progression.job_xp_thresholds",
        &raw.job_xp_thresholds,
        job_cap,
    )?;
    let second_job_cap = u8::try_from(raw.second_job_xp_thresholds.len())
        .ok()
        .filter(|cap| (1..=CLASSIC_BASE_LEVEL_MAX).contains(cap))
        .ok_or_else(|| {
            ContentError::semantic(
                file,
                "$.progression.second_job_xp_thresholds".to_owned(),
                "second job curve must contain 1 to 99 thresholds".to_owned(),
            )
        })?;
    validate_xp_curve(
        file,
        "$.progression.second_job_xp_thresholds",
        &raw.second_job_xp_thresholds,
        second_job_cap,
    )?;

    let mut classes = BTreeMap::new();
    let mut class_ids = std::collections::BTreeSet::new();
    for (index, raw_class) in raw.classes.into_iter().enumerate() {
        let path = format!("$.progression.classes[{index}]");
        validate_id(file, &format!("{path}.id"), &raw_class.id)?;
        if raw_class.display_name.trim().is_empty() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.display_name"),
                "display name must not be blank".to_owned(),
            ));
        }
        if !class_ids.insert(raw_class.id.clone()) {
            return Err(ContentError::semantic(
                file,
                format!("{path}.id"),
                format!("duplicate progression class ID '{}'", raw_class.id),
            ));
        }
        if !raw_class.damage_stat.is_power_stat() || !raw_class.healing_stat.is_power_stat() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.damage_stat"),
                "damage_stat and healing_stat must be strength or intelligence".to_owned(),
            ));
        }
        let initial_stats = BaseStats::new(
            raw_class.initial_stats.str,
            raw_class.initial_stats.vit,
            raw_class.initial_stats.agi,
            raw_class.initial_stats.int,
            raw_class.initial_stats.dex,
            raw_class.initial_stats.luk,
        );
        for stat in [
            BaseStat::Strength,
            BaseStat::Vitality,
            BaseStat::Agility,
            BaseStat::Intelligence,
            BaseStat::Dexterity,
            BaseStat::Luck,
        ] {
            let value = initial_stats.get(stat);
            if value == 0 || value > raw.maximum_base_stat.get() {
                return Err(ContentError::semantic(
                    file,
                    format!("{path}.initial_stats.{}", stat.key()),
                    format!(
                        "initial stat must be between 1 and {}",
                        raw.maximum_base_stat.get()
                    ),
                ));
            }
        }
        let class = ProgressionClass::new(
            raw_class.id,
            raw_class.display_name,
            raw_class.role,
            raw_class.damage_stat,
            raw_class.healing_stat,
            (raw_class.initial_max_hp.get(), raw_class.initial_max_mp),
            initial_stats,
        );
        if classes.insert(class.role(), class).is_some() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.role"),
                format!("duplicate progression role '{:?}'", raw_class.role).to_lowercase(),
            ));
        }
    }
    for role in [
        ProgressionRole::Player,
        ProgressionRole::Tank,
        ProgressionRole::Melee,
        ProgressionRole::Mage,
    ] {
        if !classes.contains_key(&role) {
            return Err(ContentError::semantic(
                file,
                "$.progression.classes".to_owned(),
                format!("missing class definition for role '{role:?}'").to_lowercase(),
            ));
        }
    }

    Ok(ProgressionRules::new(
        base_cap,
        job_cap,
        raw.base_xp_thresholds,
        raw.job_xp_thresholds,
        raw.second_job_xp_thresholds,
        raw.job_skill_points_per_level.get(),
        raw.maximum_base_stat.get(),
        raw.stat_coefficients.hp_per_vitality.get(),
        raw.stat_coefficients.mp_per_intelligence.get(),
        raw.stat_coefficients.power_basis_points_per_point.get(),
        raw.wallet_cap.get(),
        raw.inventory_stack_cap.get(),
        raw.reward_seed,
        classes,
    ))
}

fn parse_items(
    file: &str,
    raw_items: Vec<RawItemDefinition>,
    global_stack_cap: u32,
) -> Result<BTreeMap<String, ItemDefinition>, ContentError> {
    let mut items = BTreeMap::new();
    for (index, raw) in raw_items.into_iter().enumerate() {
        let path = format!("$.items[{index}]");
        validate_id(file, &format!("{path}.id"), &raw.id)?;
        if raw
            .stack_cap
            .is_some_and(|cap| cap.get() > global_stack_cap)
        {
            return Err(ContentError::semantic(
                file,
                format!("{path}.stack_cap"),
                format!("item stack_cap must not exceed global cap {global_stack_cap}"),
            ));
        }
        if raw.display_name.trim().is_empty() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.display_name"),
                "display name must not be blank".to_owned(),
            ));
        }
        let path = format!("$.items[{index}]");
        let stack_cap = match raw.kind {
            RawItemKind::Equipment => {
                if raw.stack_cap.is_some() {
                    return Err(ContentError::semantic(
                        file,
                        format!("{path}.stack_cap"),
                        "equipment instances must not be stackable".to_owned(),
                    ));
                }
                None
            }
            RawItemKind::Material | RawItemKind::Consumable => {
                Some(raw.stack_cap.map_or(global_stack_cap, NonZeroU32::get))
            }
        };
        let kind = match raw.kind {
            RawItemKind::Material => {
                if raw.effect.is_some() || raw.cooldown_ticks.is_some() || raw.equipment.is_some() {
                    return Err(ContentError::semantic(
                        file,
                        format!("{path}.kind"),
                        "material accepts no effect, cooldown, or equipment fields".to_owned(),
                    ));
                }
                ItemKind::Material
            }
            RawItemKind::Consumable => {
                if raw.equipment.is_some() {
                    return Err(ContentError::semantic(
                        file,
                        format!("{path}.equipment"),
                        "consumable must not define equipment fields".to_owned(),
                    ));
                }
                let Some(effect) = raw.effect else {
                    return Err(ContentError::semantic(
                        file,
                        format!("{path}.effect"),
                        "consumable requires one HP or MP effect".to_owned(),
                    ));
                };
                let Some(cooldown_ticks) = raw.cooldown_ticks else {
                    return Err(ContentError::semantic(
                        file,
                        format!("{path}.cooldown_ticks"),
                        "consumable requires a positive cooldown".to_owned(),
                    ));
                };
                let effect = match effect {
                    RawItemEffect::RestoreHp { amount } => ItemEffect::RestoreHp {
                        amount: amount.get(),
                    },
                    RawItemEffect::RestoreMp { amount } => ItemEffect::RestoreMp {
                        amount: amount.get(),
                    },
                };
                ItemKind::Consumable {
                    effect,
                    cooldown_ticks: cooldown_ticks.get(),
                }
            }
            RawItemKind::Equipment => {
                if raw.effect.is_some() || raw.cooldown_ticks.is_some() {
                    return Err(ContentError::semantic(
                        file,
                        format!("{path}.kind"),
                        "equipment accepts no consumable effect or cooldown".to_owned(),
                    ));
                }
                let Some(equipment) = raw.equipment else {
                    return Err(ContentError::semantic(
                        file,
                        format!("{path}.equipment"),
                        "equipment item requires a slot and modifiers".to_owned(),
                    ));
                };
                let weapon = match (
                    equipment.slot,
                    equipment.weapon_type,
                    equipment.attack,
                    equipment.weapon_level,
                    equipment.range_m,
                    equipment.attack_range_class,
                ) {
                    (
                        EquipmentSlot::Weapon,
                        Some(weapon_type),
                        Some(attack),
                        Some(level),
                        Some(range_m),
                        attack_range_class,
                    ) => Some(WeaponDefinition {
                        weapon_type,
                        attack,
                        weapon_level: level.get(),
                        range_m: range_m.get(),
                        attack_range_class: attack_range_class
                            .unwrap_or_else(|| weapon_type.default_attack_range_class()),
                    }),
                    (EquipmentSlot::Weapon, None, None, None, None, None)
                    | (
                        EquipmentSlot::Armor | EquipmentSlot::Accessory,
                        None,
                        None,
                        None,
                        None,
                        None,
                    ) => None,
                    _ => {
                        return Err(ContentError::semantic(
                            file,
                            format!("{path}.equipment"),
                            "weapon slot requires weapon_type, attack, weapon_level, and range_m together; other slots reject weapon values".to_owned(),
                        ));
                    }
                };
                let raw_stats = equipment.stat_bonuses;
                let stat_bonuses = raw_stats.map_or(BaseStats::new(0, 0, 0, 0, 0, 0), |stats| {
                    BaseStats::new(
                        stats.str, stats.vit, stats.agi, stats.int, stats.dex, stats.luk,
                    )
                });
                let mut perception_bonuses = BTreeMap::new();
                for (bonus_index, bonus) in equipment.perception_bonuses.into_iter().enumerate() {
                    let bonus_path = format!("{path}.equipment.perception_bonuses[{bonus_index}]");
                    if bonus.tier == ObservationTier::None {
                        return Err(ContentError::semantic(
                            file,
                            format!("{bonus_path}.tier"),
                            "equipment perception bonus must be basic or precise".to_owned(),
                        ));
                    }
                    if perception_bonuses.insert(bonus.axis, bonus.tier).is_some() {
                        return Err(ContentError::semantic(
                            file,
                            format!("{bonus_path}.axis"),
                            "equipment may define one bonus per perception axis".to_owned(),
                        ));
                    }
                }
                let has_stat_bonus = [
                    stat_bonuses.strength(),
                    stat_bonuses.vitality(),
                    stat_bonuses.agility(),
                    stat_bonuses.intelligence(),
                    stat_bonuses.dexterity(),
                    stat_bonuses.luck(),
                ]
                .into_iter()
                .any(|value| value != 0);
                if !has_stat_bonus && perception_bonuses.is_empty() && weapon.is_none() {
                    return Err(ContentError::semantic(
                        file,
                        format!("{path}.equipment"),
                        "equipment requires at least one stat or perception bonus".to_owned(),
                    ));
                }
                ItemKind::Equipment {
                    slot: equipment.slot,
                    stat_bonuses,
                    perception_bonuses,
                    weapon,
                }
            }
        };
        let definition = ItemDefinition {
            id: raw.id.clone(),
            display_name: raw.display_name,
            stack_cap,
            kind,
        };
        if items.insert(definition.id.clone(), definition).is_some() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.id"),
                format!("duplicate item ID '{}'", raw.id),
            ));
        }
    }
    Ok(items)
}

fn parse_loot_tables(
    file: &str,
    raw_tables: Vec<RawLootTable>,
    items: &BTreeMap<String, ItemDefinition>,
) -> Result<BTreeMap<String, LootTable>, ContentError> {
    let mut tables = BTreeMap::new();
    for (index, raw) in raw_tables.into_iter().enumerate() {
        let path = format!("$.loot_tables[{index}]");
        validate_id(file, &format!("{path}.id"), &raw.id)?;
        let mut entries = Vec::with_capacity(raw.entries.len());
        let mut seen_items = std::collections::BTreeSet::new();
        for (entry_index, entry) in raw.entries.into_iter().enumerate() {
            let entry_path = format!("{path}.entries[{entry_index}]");
            let Some(item) = items.get(&entry.item_id) else {
                return Err(ContentError::semantic(
                    file,
                    format!("{entry_path}.item_id"),
                    format!("unknown item ID '{}'", entry.item_id),
                ));
            };
            if item.stack_cap().is_none() {
                return Err(ContentError::semantic(
                    file,
                    format!("{entry_path}.item_id"),
                    "loot tables can only grant stackable material or consumable items".to_owned(),
                ));
            }
            if entry.chance_basis_points > 10_000 {
                return Err(ContentError::semantic(
                    file,
                    format!("{entry_path}.chance_basis_points"),
                    "drop chance must be between 0 and 10000 basis points".to_owned(),
                ));
            }
            if !seen_items.insert(entry.item_id.clone()) {
                return Err(ContentError::semantic(
                    file,
                    format!("{entry_path}.item_id"),
                    format!("duplicate item '{}' in loot table", entry.item_id),
                ));
            }
            entries.push(LootEntry {
                item_id: entry.item_id,
                count: entry.count.get(),
                chance_basis_points: entry.chance_basis_points,
            });
        }
        let table = LootTable {
            id: raw.id.clone(),
            entries,
        };
        if tables.insert(table.id.clone(), table).is_some() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.id"),
                format!("duplicate loot table ID '{}'", raw.id),
            ));
        }
    }
    Ok(tables)
}

fn parse_skill_trees(
    file: &str,
    raw_trees: Vec<RawSkillTree>,
    progression: Option<&ProgressionRules>,
    skills: &BTreeMap<String, SkillDefinition>,
) -> Result<BTreeMap<(String, CharacterJob), SkillTreeDefinition>, ContentError> {
    let mut trees = BTreeMap::new();
    for (tree_index, raw_tree) in raw_trees.into_iter().enumerate() {
        let path = format!("$.skill_trees[{tree_index}]");
        validate_id(file, &format!("{path}.class_id"), &raw_tree.class_id)?;
        let Some(rules) = progression else {
            return Err(ContentError::semantic(
                file,
                format!("{path}.class_id"),
                "skill trees require progression class definitions".to_owned(),
            ));
        };
        let Some(class) = rules
            .classes()
            .find(|class| class.id() == raw_tree.class_id)
        else {
            return Err(ContentError::semantic(
                file,
                format!("{path}.class_id"),
                format!("unknown progression class '{}'", raw_tree.class_id),
            ));
        };
        if class.role() != ProgressionRole::Player {
            return Err(ContentError::semantic(
                file,
                format!("{path}.class_id"),
                "player skill trees may only target the player class".to_owned(),
            ));
        }
        let tree_job_id = raw_tree
            .job_id
            .unwrap_or_else(|| CharacterJob::initial_for_role(class.role()));
        if !matches!(tree_job_id, CharacterJob::Acolyte | CharacterJob::Priest) {
            return Err(ContentError::semantic(
                file,
                format!("{path}.job_id"),
                "the player skill tree supports Acolyte and Priest jobs".to_owned(),
            ));
        }
        if raw_tree.display_name.trim().is_empty() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.display_name"),
                "display name must not be blank".to_owned(),
            ));
        }
        let mut branches = BTreeMap::new();
        for (branch_index, raw_branch) in raw_tree.branches.into_iter().enumerate() {
            let branch_path = format!("{path}.branches[{branch_index}]");
            validate_id(file, &format!("{branch_path}.id"), &raw_branch.id)?;
            let branch = SkillTreeBranch {
                id: raw_branch.id.clone(),
                display_name: raw_branch.display_name.trim().to_owned(),
                description: raw_branch.description.unwrap_or_default().trim().to_owned(),
            };
            if branch.display_name.is_empty() {
                return Err(ContentError::semantic(
                    file,
                    format!("{branch_path}.display_name"),
                    "display name must not be blank".to_owned(),
                ));
            }
            if branches.insert(branch.id.clone(), branch).is_some() {
                return Err(ContentError::semantic(
                    file,
                    format!("{branch_path}.id"),
                    format!("duplicate skill tree branch ID '{}'", raw_branch.id),
                ));
            }
        }
        let mut nodes = BTreeMap::new();
        let mut grants = std::collections::BTreeSet::new();
        let mut initial_skills = 0_usize;
        for (node_index, raw_node) in raw_tree.nodes.into_iter().enumerate() {
            let node_path = format!("{path}.nodes[{node_index}]");
            let node_job_id = raw_node.job_id.unwrap_or(tree_job_id);
            if !matches!(node_job_id, CharacterJob::Acolyte | CharacterJob::Priest) {
                return Err(ContentError::semantic(
                    file,
                    format!("{node_path}.job_id"),
                    "skill node job must be Acolyte or Priest".to_owned(),
                ));
            }
            validate_id(file, &format!("{node_path}.id"), &raw_node.id)?;
            validate_id(file, &format!("{node_path}.branch"), &raw_node.branch)?;
            if !branches.contains_key(&raw_node.branch) {
                return Err(ContentError::semantic(
                    file,
                    format!("{node_path}.branch"),
                    format!("unknown branch '{}'", raw_node.branch),
                ));
            }
            if raw_node.display_name.trim().is_empty() || raw_node.description.trim().is_empty() {
                return Err(ContentError::semantic(
                    file,
                    format!("{node_path}.description"),
                    "node display name and description must not be blank".to_owned(),
                ));
            }
            let required_job_level = raw_node.required_job_level.get();
            if required_job_level > rules.job_level_cap_for(node_job_id) {
                return Err(ContentError::semantic(
                    file,
                    format!("{node_path}.required_job_level"),
                    format!(
                        "required job level exceeds cap {}",
                        rules.job_level_cap_for(node_job_id)
                    ),
                ));
            }
            if raw_node.initial {
                if raw_node.point_cost != 0
                    || raw_node.acquisition != SkillTreeAcquisition::SkillPoints
                    || required_job_level != 1
                    || node_job_id != tree_job_id
                    || !raw_node.prerequisites.is_empty()
                    || !raw_node.skill_prerequisites.is_empty()
                {
                    return Err(ContentError::semantic(
                        file,
                        format!("{node_path}.initial"),
                        "initial nodes must cost 0, require Job Lv.1, and have no prerequisites"
                            .to_owned(),
                    ));
                }
            } else if raw_node.acquisition == SkillTreeAcquisition::SkillPoints
                && raw_node.point_cost == 0
            {
                return Err(ContentError::semantic(
                    file,
                    format!("{node_path}.point_cost"),
                    "non-initial node cost must be positive".to_owned(),
                ));
            } else if raw_node.acquisition == SkillTreeAcquisition::Quest
                && raw_node.point_cost != 0
            {
                return Err(ContentError::semantic(
                    file,
                    format!("{node_path}.point_cost"),
                    "quest nodes cannot consume skill points".to_owned(),
                ));
            }
            let grant = match raw_node.grant {
                RawSkillTreeGrant::Skill { skill_id, rank } => {
                    validate_id(file, &format!("{node_path}.grant.skill_id"), &skill_id)?;
                    let Some(skill) = skills.get(&skill_id) else {
                        return Err(ContentError::semantic(
                            file,
                            format!("{node_path}.grant.skill_id"),
                            format!("unknown skill ID '{skill_id}'"),
                        ));
                    };
                    if !skill.player_learnable_for(&raw_tree.class_id) {
                        return Err(ContentError::semantic(
                            file,
                            format!("{node_path}.grant.skill_id"),
                            format!(
                                "skill '{skill_id}' is not learnable by class '{}'",
                                raw_tree.class_id
                            ),
                        ));
                    }
                    if rank == 0 || rank > skill.max_rank() {
                        return Err(ContentError::semantic(
                            file,
                            format!("{node_path}.grant.rank"),
                            format!("skill rank must be between 1 and {}", skill.max_rank()),
                        ));
                    }
                    if skill.job_id().is_some_and(|job_id| job_id != node_job_id) {
                        return Err(ContentError::semantic(
                            file,
                            format!("{node_path}.job_id"),
                            format!("skill '{skill_id}' belongs to a different job"),
                        ));
                    }
                    if raw_node.initial {
                        initial_skills += 1;
                    }
                    SkillTreeGrant::Skill { skill_id, rank }
                }
                RawSkillTreeGrant::Perception { axis, tier } => {
                    if raw_node.initial || tier == ObservationTier::None {
                        return Err(ContentError::semantic(
                            file,
                            format!("{node_path}.grant.tier"),
                            "perception grants must be Basic or Precise and cannot be initial nodes".to_owned(),
                        ));
                    }
                    SkillTreeGrant::Perception { axis, tier }
                }
            };
            let grant_key = match &grant {
                SkillTreeGrant::Skill { skill_id, rank } => format!("skill:{skill_id}:{rank}"),
                SkillTreeGrant::Perception { axis, tier } => {
                    format!("perception:{axis:?}:{tier:?}")
                }
            };
            if !grants.insert(grant_key) {
                return Err(ContentError::semantic(
                    file,
                    format!("{node_path}.grant"),
                    "the same skill or perception grant appears more than once".to_owned(),
                ));
            }
            let mut prerequisite_ids = std::collections::BTreeSet::new();
            for (prerequisite_index, prerequisite) in raw_node.prerequisites.iter().enumerate() {
                validate_id(
                    file,
                    &format!("{node_path}.prerequisites[{prerequisite_index}]"),
                    prerequisite,
                )?;
                if prerequisite == &raw_node.id {
                    return Err(ContentError::semantic(
                        file,
                        format!("{node_path}.prerequisites[{prerequisite_index}]"),
                        "node cannot require itself".to_owned(),
                    ));
                }
                if !prerequisite_ids.insert(prerequisite.clone()) {
                    return Err(ContentError::semantic(
                        file,
                        format!("{node_path}.prerequisites[{prerequisite_index}]"),
                        "duplicate prerequisite node".to_owned(),
                    ));
                }
            }
            let mut skill_prerequisites = Vec::new();
            let mut unique_skill_prerequisites = std::collections::BTreeSet::new();
            for (prerequisite_index, prerequisite) in
                raw_node.skill_prerequisites.into_iter().enumerate()
            {
                let prerequisite_path =
                    format!("{node_path}.skill_prerequisites[{prerequisite_index}]");
                validate_id(
                    file,
                    &format!("{prerequisite_path}.skill_id"),
                    &prerequisite.skill_id,
                )?;
                let Some(prerequisite_skill) = skills.get(&prerequisite.skill_id) else {
                    return Err(ContentError::semantic(
                        file,
                        format!("{prerequisite_path}.skill_id"),
                        format!("unknown skill ID '{}'", prerequisite.skill_id),
                    ));
                };
                if prerequisite.rank.get() > prerequisite_skill.max_rank() {
                    return Err(ContentError::semantic(
                        file,
                        format!("{prerequisite_path}.rank"),
                        format!(
                            "required rank exceeds skill maximum {}",
                            prerequisite_skill.max_rank()
                        ),
                    ));
                }
                if !unique_skill_prerequisites
                    .insert((prerequisite.skill_id.clone(), prerequisite.rank.get()))
                {
                    return Err(ContentError::semantic(
                        file,
                        format!("{prerequisite_path}.rank"),
                        "duplicate skill rank prerequisite".to_owned(),
                    ));
                }
                skill_prerequisites.push(SkillRankPrerequisite {
                    skill_id: prerequisite.skill_id,
                    rank: prerequisite.rank.get(),
                });
            }
            let node = SkillTreeNode {
                id: raw_node.id.clone(),
                branch_id: raw_node.branch,
                job_id: node_job_id,
                domain: if matches!(&grant, SkillTreeGrant::Perception { .. }) {
                    SkillTreeNodeDomain::PerceptionExtension
                } else {
                    SkillTreeNodeDomain::RoSkill
                },
                display_name: raw_node.display_name.trim().to_owned(),
                description: raw_node.description.trim().to_owned(),
                grant,
                skill_prerequisites,
                point_cost: raw_node.point_cost,
                required_job_level,
                prerequisites: raw_node.prerequisites,
                initial: raw_node.initial,
                acquisition: raw_node.acquisition,
            };
            if nodes.insert(node.id.clone(), node).is_some() {
                return Err(ContentError::semantic(
                    file,
                    format!("{node_path}.id"),
                    format!("duplicate skill tree node ID '{}'", raw_node.id),
                ));
            }
        }
        if tree_job_id == CharacterJob::initial_for_role(class.role()) && initial_skills == 0 {
            return Err(ContentError::semantic(
                file,
                format!("{path}.nodes"),
                "player skill tree requires at least one initial skill".to_owned(),
            ));
        }
        let tree = SkillTreeDefinition {
            class_id: raw_tree.class_id.clone(),
            job_id: tree_job_id,
            inherits: raw_tree.inherits.clone(),
            display_name: raw_tree.display_name.trim().to_owned(),
            branches,
            nodes,
        };
        let key = (tree.class_id.clone(), tree.job_id());
        if trees.insert(key, tree).is_some() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.job_id"),
                format!("duplicate skill tree for '{}' and job", raw_tree.class_id),
            ));
        }
    }
    resolve_skill_tree_inheritance(file, &mut trees)?;
    for tree in trees.values() {
        let path = format!(
            "$.skill_trees[class_id={}][job={:?}]",
            tree.class_id(),
            tree.job_id()
        );
        for node in tree.nodes() {
            for prerequisite_id in node.prerequisites() {
                if !tree
                    .nodes()
                    .any(|candidate| candidate.id() == prerequisite_id)
                {
                    return Err(ContentError::semantic(
                        file,
                        format!("{path}.nodes.{}.prerequisites", node.id()),
                        format!("unknown prerequisite node '{prerequisite_id}'"),
                    ));
                }
            }
            if let SkillTreeGrant::Skill { skill_id, rank } = node.grant()
                && *rank > 1
                && !node.skill_prerequisites().iter().any(|prerequisite| {
                    prerequisite.skill_id() == skill_id && prerequisite.rank() == rank - 1
                })
            {
                return Err(ContentError::semantic(
                    file,
                    format!("{path}.nodes.{}.skill_prerequisites", node.id()),
                    "each higher skill rank must require the preceding rank".to_owned(),
                ));
            }
            if let SkillTreeGrant::Perception {
                axis,
                tier: ObservationTier::Precise,
            } = node.grant()
                && !node.prerequisites().iter().any(|prerequisite_id| {
                    tree.node(prerequisite_id).is_some_and(|prerequisite| {
                        matches!(
                            prerequisite.grant(),
                            SkillTreeGrant::Perception {
                                axis: prerequisite_axis,
                                tier: ObservationTier::Basic
                            } if prerequisite_axis == axis
                        )
                    })
                })
            {
                return Err(ContentError::semantic(
                    file,
                    format!("{path}.nodes.{}.prerequisites", node.id()),
                    "Precise perception must directly require the same axis Basic node".to_owned(),
                ));
            }
        }
        validate_skill_tree_acyclic(file, &path, &tree.nodes)?;
    }
    Ok(trees)
}

fn resolve_skill_tree_inheritance(
    file: &str,
    trees: &mut BTreeMap<(String, CharacterJob), SkillTreeDefinition>,
) -> Result<(), ContentError> {
    fn resolve(
        file: &str,
        key: &(String, CharacterJob),
        source: &BTreeMap<(String, CharacterJob), SkillTreeDefinition>,
        visiting: &mut std::collections::BTreeSet<(String, CharacterJob)>,
        resolved: &mut BTreeMap<(String, CharacterJob), SkillTreeDefinition>,
    ) -> Result<SkillTreeDefinition, ContentError> {
        if let Some(tree) = resolved.get(key) {
            return Ok(tree.clone());
        }
        let Some(mut tree) = source.get(key).cloned() else {
            return Err(ContentError::semantic(
                file,
                "$.skill_trees".to_owned(),
                format!("skill tree inherits missing job {:?}", key.1),
            ));
        };
        if !visiting.insert(key.clone()) {
            return Err(ContentError::semantic(
                file,
                "$.skill_trees".to_owned(),
                "skill tree inheritance contains a cycle".to_owned(),
            ));
        }
        for inherited_job in tree.inherits.clone() {
            if inherited_job == tree.job_id {
                return Err(ContentError::semantic(
                    file,
                    "$.skill_trees.inherits".to_owned(),
                    "a skill tree cannot inherit itself".to_owned(),
                ));
            }
            let inherited_key = (tree.class_id.clone(), inherited_job);
            let inherited = resolve(file, &inherited_key, source, visiting, resolved)?;
            for (branch_id, branch) in inherited.branches {
                if let Some(existing) = tree.branches.get(&branch_id) {
                    if existing != &branch {
                        return Err(ContentError::semantic(
                            file,
                            "$.skill_trees.branches".to_owned(),
                            format!("inherited branch '{branch_id}' conflicts with the child tree"),
                        ));
                    }
                } else {
                    tree.branches.insert(branch_id, branch);
                }
            }
            for (node_id, node) in inherited.nodes {
                if let Some(existing) = tree.nodes.get(&node_id) {
                    if existing != &node {
                        return Err(ContentError::semantic(
                            file,
                            "$.skill_trees.nodes".to_owned(),
                            format!("inherited node '{node_id}' conflicts with the child tree"),
                        ));
                    }
                } else {
                    tree.nodes.insert(node_id, node);
                }
            }
        }
        visiting.remove(key);
        resolved.insert(key.clone(), tree.clone());
        Ok(tree)
    }

    let source = trees.clone();
    let mut resolved = BTreeMap::new();
    let mut visiting = std::collections::BTreeSet::new();
    for key in source.keys() {
        resolve(file, key, &source, &mut visiting, &mut resolved)?;
    }
    *trees = resolved;
    Ok(())
}

fn validate_skill_tree_acyclic(
    file: &str,
    path: &str,
    nodes: &BTreeMap<String, SkillTreeNode>,
) -> Result<(), ContentError> {
    fn visit(
        node_id: &str,
        nodes: &BTreeMap<String, SkillTreeNode>,
        states: &mut BTreeMap<String, u8>,
    ) -> bool {
        match states.get(node_id).copied().unwrap_or(0) {
            1 => return false,
            2 => return true,
            _ => {}
        }
        states.insert(node_id.to_owned(), 1);
        if let Some(node) = nodes.get(node_id) {
            for prerequisite in node.prerequisites() {
                if !visit(prerequisite, nodes, states) {
                    return false;
                }
            }
        }
        states.insert(node_id.to_owned(), 2);
        true
    }

    let mut states = BTreeMap::new();
    for node_id in nodes.keys() {
        if !visit(node_id, nodes, &mut states) {
            return Err(ContentError::semantic(
                file,
                format!("{path}.nodes.{node_id}.prerequisites"),
                "skill tree prerequisites contain a cycle".to_owned(),
            ));
        }
    }
    Ok(())
}

fn parse_shops(
    file: &str,
    raw_shops: Vec<RawShop>,
    items: &BTreeMap<String, ItemDefinition>,
) -> Result<BTreeMap<String, ShopDefinition>, ContentError> {
    let mut shops = BTreeMap::new();
    for (shop_index, raw_shop) in raw_shops.into_iter().enumerate() {
        let path = format!("$.shops[{shop_index}]");
        validate_id(file, &format!("{path}.id"), &raw_shop.id)?;
        if raw_shop.display_name.trim().is_empty() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.display_name"),
                "display name must not be blank".to_owned(),
            ));
        }
        let position = parse_spawn_point(file, format!("{path}.position"), raw_shop.position)?;
        if raw_shop.radius_m.get() > 20 {
            return Err(ContentError::semantic(
                file,
                format!("{path}.radius_m"),
                "shop radius must not exceed 20m".to_owned(),
            ));
        }
        let mut listings = BTreeMap::new();
        for (listing_index, raw_listing) in raw_shop.items.into_iter().enumerate() {
            let listing_path = format!("{path}.items[{listing_index}]");
            let Some(item) = items.get(&raw_listing.item_id) else {
                return Err(ContentError::semantic(
                    file,
                    format!("{listing_path}.item_id"),
                    format!("unknown item ID '{}'", raw_listing.item_id),
                ));
            };
            if raw_listing.buy_price.is_none() && raw_listing.sell_price.is_none() {
                return Err(ContentError::semantic(
                    file,
                    format!("{listing_path}.buy_price"),
                    "listing must allow buying or selling".to_owned(),
                ));
            }
            if let (Some(buy), Some(sell)) = (raw_listing.buy_price, raw_listing.sell_price)
                && buy.get() < sell.get()
            {
                return Err(ContentError::semantic(
                    file,
                    format!("{listing_path}.sell_price"),
                    "sell price must not exceed buy price".to_owned(),
                ));
            }
            if item.stack_cap().is_none() && !matches!(item.kind(), ItemKind::Equipment { .. }) {
                return Err(ContentError::semantic(
                    file,
                    format!("{listing_path}.item_id"),
                    "shop listing item kind is invalid".to_owned(),
                ));
            }
            let listing = ShopListing {
                item_id: raw_listing.item_id.clone(),
                buy_price: raw_listing.buy_price.map(NonZeroU64::get),
                sell_price: raw_listing.sell_price.map(NonZeroU64::get),
            };
            if listings.insert(listing.item_id.clone(), listing).is_some() {
                return Err(ContentError::semantic(
                    file,
                    format!("{listing_path}.item_id"),
                    format!("duplicate item '{}' in shop listing", raw_listing.item_id),
                ));
            }
        }
        if listings.is_empty() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.items"),
                "shop must contain at least one listing".to_owned(),
            ));
        }
        let shop = ShopDefinition {
            id: raw_shop.id.clone(),
            display_name: raw_shop.display_name.trim().to_owned(),
            position,
            radius_m: raw_shop.radius_m.get(),
            listings,
        };
        if shops.insert(shop.id.clone(), shop).is_some() {
            return Err(ContentError::semantic(
                file,
                format!("{path}.id"),
                format!("duplicate shop ID '{}'", raw_shop.id),
            ));
        }
    }
    Ok(shops)
}

impl ContentPack {
    /// Loads JSON and validates identifiers, references and bounded typed fields.
    pub fn load_json(file: impl Into<String>, source: &str) -> Result<Self, ContentError> {
        let file = file.into();
        let mut deserializer = serde_json::Deserializer::from_str(source);
        let raw: RawContentPack = serde_path_to_error::deserialize(&mut deserializer)
            .map_err(|error| from_path_error(&file, error))?;
        deserializer
            .end()
            .map_err(|error| from_json_error(&file, "$", error))?;

        let content_version = raw.content_version.unwrap_or_default();
        if !content_version.is_empty()
            && (content_version.len() > 64 || content_version.trim() != content_version)
        {
            return Err(ContentError::semantic(
                &file,
                "$.content_version".to_owned(),
                "content version must be at most 64 characters without surrounding whitespace"
                    .to_owned(),
            ));
        }

        let progression = raw
            .progression
            .map(|rules| parse_progression_rules(&file, rules))
            .transpose()?;
        let global_stack_cap = progression
            .as_ref()
            .map_or(u32::MAX, ProgressionRules::inventory_stack_cap);
        let items = parse_items(&file, raw.items, global_stack_cap)?;
        let loot_tables = parse_loot_tables(&file, raw.loot_tables, &items)?;

        let mut npc_personality_profiles = BTreeMap::new();
        for (index, raw_profile) in raw.npc_personality_profiles.into_iter().enumerate() {
            let path = format!("$.npc_personality_profiles[{index}]");
            validate_id(&file, &format!("{path}.id"), &raw_profile.id)?;
            for (field, value) in [
                ("mastery", raw_profile.mastery),
                ("reaction_speed", raw_profile.reaction_speed),
                ("aggression", raw_profile.aggression),
                ("caution", raw_profile.caution),
                ("coordination", raw_profile.coordination),
                ("resource_management", raw_profile.resource_management),
                ("threat_management", raw_profile.threat_management),
            ] {
                if value > 100 {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.{field}"),
                        "profile values must be between 0 and 100".to_owned(),
                    ));
                }
            }
            let profile = NpcPersonalityProfile {
                id: raw_profile.id.clone(),
                mastery: raw_profile.mastery as u8,
                reaction_speed: raw_profile.reaction_speed as u8,
                aggression: raw_profile.aggression as u8,
                caution: raw_profile.caution as u8,
                coordination: raw_profile.coordination as u8,
                resource_management: raw_profile.resource_management as u8,
                threat_management: raw_profile.threat_management as u8,
            };
            if npc_personality_profiles
                .insert(profile.id.clone(), profile)
                .is_some()
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.id"),
                    format!("duplicate NPC personality profile ID '{}'", raw_profile.id),
                ));
            }
        }
        npc_personality_profiles
            .entry("default".to_owned())
            .or_insert_with(NpcPersonalityProfile::compatibility_default);

        let mut statuses = BTreeMap::new();
        for (index, raw_status) in raw.statuses.into_iter().enumerate() {
            let status = parse_status(&file, index, raw_status)?;
            let id = status.id.clone();
            if statuses.insert(id.clone(), status).is_some() {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.statuses[{index}].id"),
                    format!("duplicate status ID '{id}'"),
                ));
            }
        }

        let mut effects = BTreeMap::new();
        for (index, raw_effect) in raw.effects.into_iter().enumerate() {
            let effect = parse_effect(&file, index, raw_effect, &statuses)?;
            let id = effect.0;
            if effects.insert(id.clone(), effect.1).is_some() {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.effects[{index}].id"),
                    format!("duplicate effect ID '{id}'"),
                ));
            }
        }

        let mut skills = BTreeMap::new();
        for (index, raw_skill) in raw.skills.into_iter().enumerate() {
            let path = format!("$.skills[{index}]");
            validate_id(&file, &format!("{path}.id"), &raw_skill.id)?;
            let passive_self_range_zero = raw_skill.activation == SkillActivationKind::Passive
                && raw_skill.target == TargetRule::SelfOnly;
            let party_aura_range_zero = raw_skill.activation == SkillActivationKind::Active
                && raw_skill.effect_scope == SkillEffectScope::PartyArea
                && raw_skill.target == TargetRule::SelfOnly;
            if raw_skill.execution_state.is_usable()
                && raw_skill.range_m == 0
                && !passive_self_range_zero
                && !party_aura_range_zero
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.range_m"),
                    "usable skill range must be greater than 0m".to_owned(),
                ));
            }
            let mut player_classes = std::collections::BTreeSet::new();
            for (class_index, class_id) in raw_skill.player_classes.iter().enumerate() {
                validate_id(
                    &file,
                    &format!("{path}.player_classes[{class_index}]"),
                    class_id,
                )?;
                let Some(class) = progression
                    .as_ref()
                    .and_then(|rules| rules.classes().find(|class| class.id() == class_id))
                else {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.player_classes[{class_index}]"),
                        format!("unknown player class '{class_id}'"),
                    ));
                };
                if class.role() != ProgressionRole::Player {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.player_classes[{class_index}]"),
                        "only the player progression class can learn player-facing skills"
                            .to_owned(),
                    ));
                }
                if !player_classes.insert(class_id.clone()) {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.player_classes[{class_index}]"),
                        format!("duplicate player class '{class_id}'"),
                    ));
                }
            }
            let mut item_costs = Vec::new();
            let mut seen_item_cost_ids = std::collections::BTreeSet::new();
            for (cost_index, raw_cost) in raw_skill.item_costs.into_iter().enumerate() {
                let cost_path = format!("{path}.item_costs[{cost_index}]");
                validate_id(&file, &format!("{cost_path}.item_id"), &raw_cost.item_id)?;
                if !items.contains_key(&raw_cost.item_id) {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{cost_path}.item_id"),
                        format!("unknown catalyst item ID '{}'", raw_cost.item_id),
                    ));
                }
                if !seen_item_cost_ids.insert(raw_cost.item_id.clone()) {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{cost_path}.item_id"),
                        format!("duplicate catalyst item ID '{}'", raw_cost.item_id),
                    ));
                }
                item_costs.push(SkillItemCost {
                    item_id: raw_cost.item_id,
                    amount: raw_cost.amount.get(),
                });
            }
            let uses_legacy_effect_id = raw_skill.effect_ids.is_none();
            let effect_ids = match (raw_skill.effect_id, raw_skill.effect_ids) {
                (Some(_), Some(_)) => {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.effect_id"),
                        "use either effect_id or effect_ids, not both".to_owned(),
                    ));
                }
                (Some(effect_id), None) => vec![effect_id],
                (None, Some(effect_ids)) if !effect_ids.is_empty() => effect_ids,
                (None, Some(_)) => {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.effect_ids"),
                        "effect_ids must not be empty".to_owned(),
                    ));
                }
                (None, None)
                    if raw_skill.execution_state == SkillExecutionState::NotImplemented
                        || raw_skill.activation == SkillActivationKind::Passive
                        || raw_skill.ground_unit.is_some()
                        || raw_skill.world_transfer.is_some()
                        || raw_skill.crafting_effect.is_some() =>
                {
                    Vec::new()
                }
                (None, None) => {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.effect_id"),
                        "missing effect_id or effect_ids".to_owned(),
                    ));
                }
            };
            for (effect_index, effect_id) in effect_ids.iter().enumerate() {
                if !effects.contains_key(effect_id) {
                    let reference_path = if effect_ids.len() == 1 && uses_legacy_effect_id {
                        format!("{path}.effect_id")
                    } else {
                        format!("{path}.effect_ids[{effect_index}]")
                    };
                    return Err(ContentError::semantic(
                        &file,
                        reference_path,
                        format!("unknown effect ID '{effect_id}'"),
                    ));
                }
            }

            let has_revive = effect_ids.iter().any(|effect_id| {
                matches!(
                    effects.get(effect_id),
                    Some(EffectDefinition::Revive { .. })
                )
            });
            if raw_skill.execution_state != SkillExecutionState::NotImplemented
                && has_revive != matches!(raw_skill.target, TargetRule::FriendlyKnockedOut)
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.target"),
                    "Revive effects require target friendly_knocked_out, and that target rule requires a Revive effect".to_owned(),
                ));
            }

            let area_targeting = if let Some(area) = raw_skill.area {
                let area_path = format!("{path}.area");
                let shape = match area.kind.as_str() {
                    "cone" => {
                        let Some(range_m) = area.range_m else {
                            return Err(ContentError::semantic(
                                &file,
                                format!("{area_path}.range_m"),
                                "cone requires range_m".to_owned(),
                            ));
                        };
                        let Some(half_angle_degrees) = area.half_angle_degrees else {
                            return Err(ContentError::semantic(
                                &file,
                                format!("{area_path}.half_angle_degrees"),
                                "cone requires half_angle_degrees".to_owned(),
                            ));
                        };
                        if area.radius_m.is_some() {
                            return Err(ContentError::semantic(
                                &file,
                                format!("{area_path}.radius_m"),
                                "cone does not accept radius_m".to_owned(),
                            ));
                        }
                        if !(1..=90).contains(&half_angle_degrees) {
                            return Err(ContentError::semantic(
                                &file,
                                format!("{area_path}.half_angle_degrees"),
                                "cone half angle must be between 1 and 90 degrees".to_owned(),
                            ));
                        }
                        AreaTargetShape::Cone {
                            range_m: range_m.get(),
                            half_angle_degrees,
                        }
                    }
                    "circle" => {
                        let Some(radius_m) = area.radius_m else {
                            return Err(ContentError::semantic(
                                &file,
                                format!("{area_path}.radius_m"),
                                "circle requires radius_m".to_owned(),
                            ));
                        };
                        if area.range_m.is_some() || area.half_angle_degrees.is_some() {
                            return Err(ContentError::semantic(
                                &file,
                                format!("{area_path}.kind"),
                                "circle accepts radius_m and no cone dimensions".to_owned(),
                            ));
                        }
                        AreaTargetShape::Circle {
                            radius_m: radius_m.get(),
                        }
                    }
                    _ => {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{area_path}.kind"),
                            format!("unsupported area shape '{}'", area.kind),
                        ));
                    }
                };
                if raw_skill.target != TargetRule::Hostile {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.target"),
                        "area damage skills require target hostile".to_owned(),
                    ));
                }
                if area.telegraph_ticks == 0 || area.telegraph_ticks != raw_skill.cast_ticks {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{area_path}.telegraph_ticks"),
                        "telegraph_ticks must be positive and equal cast_ticks".to_owned(),
                    ));
                }
                if effect_ids.iter().any(|effect_id| {
                    !matches!(
                        effects.get(effect_id),
                        Some(EffectDefinition::Damage { .. })
                    )
                }) {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.effect_ids"),
                        "area skills support damage effects only".to_owned(),
                    ));
                }
                Some(AreaTargeting {
                    shape,
                    telegraph_ticks: area.telegraph_ticks,
                })
            } else {
                None
            };

            let attack_range_class =
                if raw_skill.damage_formula == Some(SkillDamageFormula::PreRenewalPhysical) {
                    Some(raw_skill.attack_range_class.unwrap_or_default())
                } else if raw_skill.damage_formula == Some(SkillDamageFormula::PreRenewalMagic)
                    && raw_skill.attack_range_class.is_some()
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.attack_range_class"),
                        "magic skills do not use physical attack range classification".to_owned(),
                    ));
                } else {
                    raw_skill.attack_range_class
                };

            if raw_skill.damage_formula == Some(SkillDamageFormula::PreRenewalMagic)
                && (raw_skill.target != TargetRule::Hostile
                    || area_targeting.is_some()
                    || effect_ids.len() != 1
                    || !effect_ids.first().is_some_and(|effect_id| {
                        matches!(
                            effects.get(effect_id),
                            Some(EffectDefinition::Damage { .. })
                        )
                    }))
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.damage_formula"),
                    "pre_renewal_magic requires one direct hostile Damage effect and no area targeting".to_owned(),
                ));
            }

            let applies_ruwach_aura = effect_ids.iter().any(|effect_id| {
                let Some(EffectDefinition::ApplyStatus { status_id }) = effects.get(effect_id)
                else {
                    return false;
                };
                statuses.get(status_id).is_some_and(|status| {
                    status
                        .modifiers()
                        .iter()
                        .any(|modifier| matches!(modifier, StatusModifier::RuwachAura { .. }))
                })
            });
            if let Some(element) = raw_skill.damage_element
                && (element != Element::Holy
                    || (raw_skill.damage_formula != Some(SkillDamageFormula::PreRenewalMagic)
                        && !applies_ruwach_aura))
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.damage_element"),
                    "only Holy damage is currently supported, for direct Pre-Renewal magic or a Ruwach aura".to_owned(),
                ));
            }
            if raw_skill.damage_formula != Some(SkillDamageFormula::PreRenewalMagic)
                && effect_ids.iter().any(|effect_id| {
                    matches!(
                        effects.get(effect_id),
                        Some(EffectDefinition::Damage { amount: 0 })
                    )
                })
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.effect_ids"),
                    "zero-amount damage is reserved for Pre-Renewal magic formula skills"
                        .to_owned(),
                ));
            }

            let rank_parameters = if raw_skill.rank_parameters.is_empty() {
                vec![SkillRankParameters {
                    rank: 1,
                    display_name: None,
                    mana_cost: raw_skill.mana_cost,
                    hp_cost: 0,
                    cast_ticks: raw_skill.cast_ticks,
                    cooldown_ticks: raw_skill.cooldown_ticks,
                    gcd_ticks: raw_skill.gcd_ticks,
                    recovery_ticks: raw_skill.recovery_ticks,
                    range_m: raw_skill.range_m,
                    effect: SkillRankEffectParameters {
                        power_basis_points: 10_000,
                        flat_amount: 0,
                        duration_ticks: 0,
                    },
                    execution_state: raw_skill.execution_state,
                    effect_ids: effect_ids.clone(),
                }]
            } else {
                if raw_skill.rank_parameters.len() > 20 {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.rank_parameters"),
                        "skill rank count must be between 1 and 20".to_owned(),
                    ));
                }
                let mut rows = BTreeMap::new();
                for (rank_index, raw_rank) in raw_skill.rank_parameters.into_iter().enumerate() {
                    let rank_path = format!("{path}.rank_parameters[{rank_index}]");
                    if rows.contains_key(&raw_rank.rank.get()) {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{rank_path}.rank"),
                            "rank entries must be unique".to_owned(),
                        ));
                    }
                    let effect = raw_rank.effect.map_or(
                        SkillRankEffectParameters {
                            power_basis_points: 10_000,
                            flat_amount: 0,
                            duration_ticks: 0,
                        },
                        |effect| SkillRankEffectParameters {
                            power_basis_points: effect.power_basis_points.unwrap_or(10_000),
                            flat_amount: effect.flat_amount.unwrap_or(0),
                            duration_ticks: effect.duration_ticks.unwrap_or(0),
                        },
                    );
                    let display_name = raw_rank
                        .display_name
                        .map(|value| {
                            presentation_text(&file, &rank_path, "display_name", Some(value), None)
                        })
                        .transpose()?;
                    if effect.power_basis_points() > 100_000 {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{rank_path}.effect.power_basis_points"),
                            "effect power must not exceed 100000 basis points".to_owned(),
                        ));
                    }
                    let execution_state = raw_rank
                        .execution_state
                        .unwrap_or(raw_skill.execution_state);
                    if execution_state.is_usable()
                        && raw_rank.range_m.unwrap_or(raw_skill.range_m) == 0
                        && !passive_self_range_zero
                        && !party_aura_range_zero
                    {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{rank_path}.range_m"),
                            "usable skill rank range must be greater than 0m".to_owned(),
                        ));
                    }
                    let rank_effect_ids = raw_rank.effect_ids.unwrap_or_else(|| effect_ids.clone());
                    if execution_state.is_usable()
                        && rank_effect_ids.is_empty()
                        && raw_skill.activation != SkillActivationKind::Passive
                        && raw_skill.ground_unit.is_none()
                        && raw_skill.world_transfer.is_none()
                        && raw_skill.crafting_effect.is_none()
                    {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{rank_path}.effect_ids"),
                            "usable skill ranks require at least one effect".to_owned(),
                        ));
                    }
                    for (effect_index, effect_id) in rank_effect_ids.iter().enumerate() {
                        if !effects.contains_key(effect_id) {
                            return Err(ContentError::semantic(
                                &file,
                                format!("{rank_path}.effect_ids[{effect_index}]"),
                                format!("unknown effect ID '{effect_id}'"),
                            ));
                        }
                    }
                    rows.insert(
                        raw_rank.rank.get(),
                        SkillRankParameters {
                            rank: raw_rank.rank.get(),
                            display_name,
                            mana_cost: raw_rank.mana_cost.unwrap_or(raw_skill.mana_cost),
                            hp_cost: raw_rank.hp_cost.unwrap_or(0),
                            cast_ticks: raw_rank.cast_ticks.unwrap_or(raw_skill.cast_ticks),
                            cooldown_ticks: raw_rank
                                .cooldown_ticks
                                .unwrap_or(raw_skill.cooldown_ticks),
                            gcd_ticks: raw_rank.gcd_ticks.unwrap_or(raw_skill.gcd_ticks),
                            recovery_ticks: raw_rank
                                .recovery_ticks
                                .unwrap_or(raw_skill.recovery_ticks),
                            range_m: raw_rank.range_m.unwrap_or(raw_skill.range_m),
                            effect,
                            execution_state,
                            effect_ids: rank_effect_ids,
                        },
                    );
                }
                if rows.keys().copied().ne(1..=rows.len() as u8) {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.rank_parameters"),
                        "rank entries must be contiguous and start at rank 1".to_owned(),
                    ));
                }
                rows.into_values().collect()
            };

            let ground_unit = if let Some(ground) = raw_skill.ground_unit {
                if ground.layout > 32 {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.ground_unit.layout"),
                        "ground unit layout must be between 0 and 32".to_owned(),
                    ));
                }
                if ground
                    .conflict_skill_ids
                    .iter()
                    .any(|id| id.trim().is_empty())
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.ground_unit.conflict_skill_ids"),
                        "ground unit conflict skill IDs must not be blank".to_owned(),
                    ));
                }
                if raw_skill.target != TargetRule::GroundPosition
                    || !effect_ids.is_empty()
                    || area_targeting.is_some()
                    || raw_skill.damage_formula.is_some()
                    || raw_skill.healing_formula.is_some()
                    || raw_skill.success_formula.is_some()
                    || rank_parameters.iter().any(|rank| {
                        (rank.cast_ticks() != 0
                            && raw_skill.world_transfer != Some(SkillWorldTransfer::WarpPortal))
                            || !rank.effect_ids().is_empty()
                    })
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.ground_unit"),
                        "ground-unit skills must target ground_position and have no direct effects; cast time is supported only for world-transfer units".to_owned(),
                    ));
                }
                Some(GroundUnitDefinition {
                    layout: ground.layout,
                    duration_ticks: ground.duration_ticks.get(),
                    no_damage: ground.no_damage,
                    no_enemy: ground.no_enemy,
                    no_reiteration: ground.no_reiteration,
                    no_overlap: ground.no_overlap,
                    no_foot_set: ground.no_foot_set,
                    ranged_single_unit: ground.ranged_single_unit,
                    active_instance_limit: ground.active_instance_limit.map(NonZeroU8::get),
                    conflict_skill_ids: ground.conflict_skill_ids,
                })
            } else if raw_skill.target == TargetRule::GroundPosition
                && raw_skill.execution_state.is_usable()
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.ground_unit"),
                    "ground_position skills require a ground_unit definition".to_owned(),
                ));
            } else {
                None
            };

            if raw_skill.world_transfer == Some(SkillWorldTransfer::Teleport)
                && (raw_skill.activation != SkillActivationKind::Active
                    || raw_skill.effect_scope != SkillEffectScope::SingleTarget
                    || raw_skill.target != TargetRule::SelfOnly
                    || raw_skill.requires_line_of_sight
                    || raw_skill.dex_cast_reduction
                    || raw_skill.damage_formula.is_some()
                    || raw_skill.healing_formula.is_some()
                    || raw_skill.success_formula.is_some()
                    || area_targeting.is_some()
                    || ground_unit.is_some()
                    || !effect_ids.is_empty()
                    || rank_parameters.len() != 2
                    || rank_parameters.iter().enumerate().any(|(index, rank)| {
                        rank.execution_state() != SkillExecutionState::Implemented
                            || rank.mana_cost() != [10, 9][index]
                            || rank.hp_cost() != 0
                            || rank.cast_ticks() != 0
                            || rank.cooldown_ticks() != 0
                            || rank.gcd_ticks() != 0
                            || rank.recovery_ticks() != 0
                            || !rank.effect_ids().is_empty()
                    }))
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.world_transfer"),
                    "AL_TELEPORT must be an instant self-only two-rank skill costing 10/9 MP with no delay or direct effects".to_owned(),
                ));
            }

            if raw_skill.world_transfer == Some(SkillWorldTransfer::WarpPortal)
                && (raw_skill.id != "al_warp"
                    || raw_skill.activation != SkillActivationKind::Active
                    || raw_skill.effect_scope != SkillEffectScope::SingleTarget
                    || raw_skill.target != TargetRule::GroundPosition
                    || !raw_skill.requires_line_of_sight
                    || !raw_skill.dex_cast_reduction
                    || raw_skill.damage_formula.is_some()
                    || raw_skill.healing_formula.is_some()
                    || raw_skill.success_formula.is_some()
                    || area_targeting.is_some()
                    || ground_unit.as_ref().is_none_or(|ground| {
                        ground.layout() != 0
                            || !ground.no_reiteration()
                            || !ground.no_overlap()
                            || !ground.no_foot_set()
                            || ground.active_instance_limit() != Some(3)
                    })
                    || !effect_ids.is_empty()
                    || rank_parameters.len() != 4
                    || rank_parameters.iter().enumerate().any(|(index, rank)| {
                        rank.execution_state() != SkillExecutionState::Implemented
                            || rank.mana_cost() != [35, 32, 29, 26][index]
                            || rank.hp_cost() != 0
                            || rank.cast_ticks() != 20
                            || rank.cooldown_ticks() != 0
                            || rank.gcd_ticks() != 0
                            || rank.recovery_ticks() != 0
                            || rank.range_m() != 9
                            || rank.effect().duration_ticks() != [100, 200, 300, 400][index]
                            || !rank.effect_ids().is_empty()
                    }))
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.world_transfer"),
                    "AL_WARP must be a four-rank ground portal with 35/32/29/26 MP, 20-tick DEX-scaled cast, 9m range, zero delay, 5/10/15/20 second duration, no overlap/foot placement, and three active instances".to_owned(),
                ));
            }

            if raw_skill.crafting_effect == Some(SkillCraftingEffect::AquaBenedicta) {
                let ingredients_valid = items.get("empty_bottle").is_some_and(|item| {
                    matches!(item.kind(), ItemKind::Material) && item.stack_cap().is_some()
                });
                let product_valid = items.get("holy_water").is_some_and(|item| {
                    matches!(item.kind(), ItemKind::Material) && item.stack_cap().is_some()
                });
                if raw_skill.id != "al_holywater"
                    || raw_skill.activation != SkillActivationKind::Active
                    || raw_skill.effect_scope != SkillEffectScope::SingleTarget
                    || raw_skill.target != TargetRule::SelfOnly
                    || raw_skill.requires_line_of_sight
                    || !raw_skill.dex_cast_reduction
                    || !raw_skill.interrupt_on_movement
                    || raw_skill.damage_formula.is_some()
                    || raw_skill.healing_formula.is_some()
                    || raw_skill.success_formula.is_some()
                    || area_targeting.is_some()
                    || ground_unit.is_some()
                    || raw_skill.world_transfer.is_some()
                    || !effect_ids.is_empty()
                    || rank_parameters.len() != 1
                    || rank_parameters.first().is_none_or(|rank| {
                        rank.rank() != 1
                            || rank.execution_state() != SkillExecutionState::Implemented
                            || rank.mana_cost() != 10
                            || rank.hp_cost() != 0
                            || rank.cast_ticks() != 20
                            || rank.cooldown_ticks() != 0
                            || rank.gcd_ticks() != 0
                            || rank.recovery_ticks() != 10
                            || rank.range_m() != 1
                            || !rank.effect_ids().is_empty()
                    })
                    || !ingredients_valid
                    || !product_valid
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.crafting_effect"),
                        "Aqua Benedicta requires one self-only rank, 10 MP, a 20-tick DEX-scaled interruptible cast, 10-tick recovery, no combat effect, and stackable Empty Bottle/Holy Water material definitions".to_owned(),
                    ));
                }
            }

            if raw_skill.dex_cast_reduction
                && rank_parameters.iter().all(|rank| rank.cast_ticks() == 0)
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.dex_cast_reduction"),
                    "DEX cast reduction requires a positive base cast time on at least one rank"
                        .to_owned(),
                ));
            }
            if raw_skill.success_formula == Some(SkillSuccessFormula::PreRenewalDecreaseAgi)
                && (raw_skill.target != TargetRule::Hostile
                    || rank_parameters.iter().any(|rank| {
                        rank.effect_ids().len() != 1
                            || !rank.effect_ids().first().is_some_and(|effect_id| {
                                matches!(
                                    effects.get(effect_id),
                                    Some(EffectDefinition::ApplyStatus { status_id })
                                        if status_id == "decrease_agi"
                                )
                            })
                    }))
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.success_formula"),
                    "Pre-RE Decrease AGI success requires one hostile decrease_agi status effect on every rank".to_owned(),
                ));
            }

            if raw_skill.healing_formula == Some(SkillHealingFormula::PreRenewalAlHeal)
                && (raw_skill.target != TargetRule::FriendlyOrUndeadHostile
                    || area_targeting.is_some()
                    || rank_parameters.len() != 10
                    || rank_parameters.iter().any(|rank| {
                        rank.effect_ids().len() != 1
                            || !rank.effect_ids().first().is_some_and(|effect_id| {
                                matches!(
                                    effects.get(effect_id),
                                    Some(EffectDefinition::Heal { .. })
                                )
                            })
                    }))
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.healing_formula"),
                    "pre_renewal_al_heal requires ranks 1 through 10, one direct Heal effect on every rank, and friendly-or-undead-hostile targeting"
                        .to_owned(),
                ));
            }

            if raw_skill.damage_formula == Some(SkillDamageFormula::PreRenewalPhysical)
                && (raw_skill.target != TargetRule::Hostile
                    || rank_parameters.iter().any(|rank| {
                        rank.effect_ids().len() != 1
                            || !rank.effect_ids().first().is_some_and(|effect_id| {
                                matches!(
                                    effects.get(effect_id),
                                    Some(EffectDefinition::Damage { .. })
                                )
                            })
                    }))
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.damage_formula"),
                    "pre_renewal_physical requires one hostile Damage effect on every rank"
                        .to_owned(),
                ));
            }

            let is_passive_effect = |effect_id: &str| {
                matches!(
                    effects.get(effect_id),
                    Some(
                        EffectDefinition::PassiveSpRecovery { .. }
                            | EffectDefinition::MaceWeaponAttack { .. }
                    )
                )
            };
            if raw_skill.activation == SkillActivationKind::Passive
                && (raw_skill.target != TargetRule::SelfOnly
                    || raw_skill.effect_scope != SkillEffectScope::SingleTarget
                    || raw_skill.damage_formula.is_some()
                    || raw_skill.healing_formula.is_some()
                    || raw_skill.success_formula.is_some()
                    || area_targeting.is_some()
                    || effect_ids
                        .iter()
                        .any(|effect_id| !is_passive_effect(effect_id))
                    || rank_parameters.iter().any(|rank| {
                        rank.mana_cost() != 0
                            || rank.hp_cost() != 0
                            || rank.cast_ticks() != 0
                            || rank.cooldown_ticks() != 0
                            || rank.gcd_ticks() != 0
                            || rank.recovery_ticks() != 0
                            || rank
                                .effect_ids()
                                .iter()
                                .any(|effect_id| !is_passive_effect(effect_id))
                    }))
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.activation"),
                    "passive skills require self targeting and only passive effect definitions, with no area targeting or resource/timing costs"
                        .to_owned(),
                ));
            }

            if raw_skill.effect_scope != SkillEffectScope::SingleTarget {
                let allowed_effects = rank_parameters.iter().all(|rank| {
                    rank.effect_ids().len() == 1
                        && rank.effect_ids().first().is_some_and(|effect_id| {
                            matches!(
                                effects.get(effect_id),
                                Some(EffectDefinition::ApplyStatus { .. })
                            )
                        })
                });
                if raw_skill.target != TargetRule::SelfOnly
                    || !allowed_effects
                    || raw_skill.activation != SkillActivationKind::Active
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.effect_scope"),
                        "area status skills require an active self-only skill with one ApplyStatus effect per rank"
                            .to_owned(),
                    ));
                }
            }

            let id = raw_skill.id;
            let display_name = presentation_text(
                &file,
                &path,
                "display_name",
                raw_skill.display_name,
                Some(id.clone()),
            )?;
            let description =
                presentation_text(&file, &path, "description", raw_skill.description, None)?;
            let definition = SkillDefinition {
                display_name,
                description,
                activation: raw_skill.activation,
                effect_scope: raw_skill.effect_scope,
                job_id: raw_skill.job_id,
                catalog_effect: raw_skill.catalog_effect,
                catalog_area_radius_m: raw_skill.catalog_area_radius_m.map(NonZeroU16::get),
                item_costs,
                rank_parameters,
                effect_ids,
                damage_formula: raw_skill.damage_formula,
                attack_range_class,
                damage_element: raw_skill.damage_element,
                healing_formula: raw_skill.healing_formula,
                dex_cast_reduction: raw_skill.dex_cast_reduction,
                success_formula: raw_skill.success_formula,
                target: raw_skill.target,
                range_m: raw_skill.range_m,
                requires_line_of_sight: raw_skill.requires_line_of_sight,
                mana_cost: raw_skill.mana_cost,
                cast_ticks: raw_skill.cast_ticks,
                cooldown_ticks: raw_skill.cooldown_ticks,
                gcd_ticks: raw_skill.gcd_ticks,
                recovery_ticks: raw_skill.recovery_ticks,
                interrupt_on_movement: raw_skill.interrupt_on_movement,
                area_targeting,
                ground_unit,
                world_transfer: raw_skill.world_transfer,
                crafting_effect: raw_skill.crafting_effect,
                player_classes,
            };
            if skills.insert(id.clone(), definition).is_some() {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.id"),
                    format!("duplicate skill ID '{id}'"),
                ));
            }
        }

        for (effect_id, effect) in &effects {
            if matches!(effect, EffectDefinition::Damage { amount: 0 })
                && !skills.values().any(|skill| {
                    skill.damage_formula() == Some(SkillDamageFormula::PreRenewalMagic)
                        && skill
                            .effect_ids()
                            .iter()
                            .any(|candidate| candidate == effect_id)
                })
            {
                return Err(ContentError::semantic(
                    &file,
                    "$.effects".to_owned(),
                    format!(
                        "zero-amount damage effect '{effect_id}' must be used by a Pre-Renewal magic formula skill"
                    ),
                ));
            }
        }

        let mut diagnostics = BTreeMap::new();
        for (index, diagnostic) in raw.diagnostic_effects.into_iter().enumerate() {
            validate_id(
                &file,
                &format!("$.diagnostic_effects[{index}].id"),
                &diagnostic.id,
            )?;
            let Some(effect) = effects.get(&diagnostic.effect_id) else {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.diagnostic_effects[{index}].effect_id"),
                    format!("unknown effect ID '{}'", diagnostic.effect_id),
                ));
            };
            if !matches!(
                effect,
                EffectDefinition::Damage { .. } | EffectDefinition::Heal { .. }
            ) {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.diagnostic_effects[{index}].effect_id"),
                    "diagnostics support only raw damage and heal effects".to_owned(),
                ));
            }
            if diagnostics
                .insert(diagnostic.id.clone(), diagnostic.effect_id)
                .is_some()
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.diagnostic_effects[{index}].id"),
                    format!("duplicate diagnostic ID '{}'", diagnostic.id),
                ));
            }
        }

        let mut npc_roles = BTreeMap::new();
        for (index, raw_role) in raw.npc_roles.into_iter().enumerate() {
            let path = format!("$.npc_roles[{index}]");
            if !(1..=4).contains(&raw_role.element_level) {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.element_level"),
                    "NPC element level must be between 1 and 4".to_owned(),
                ));
            }
            let skill_reference = |field: &str,
                                   skill_id: &str,
                                   expected_target: Option<TargetRule>,
                                   expected_effect: fn(&EffectDefinition) -> bool|
             -> Result<(), ContentError> {
                let Some(skill) = skills.get(skill_id) else {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.{field}"),
                        format!("unknown skill ID '{skill_id}'"),
                    ));
                };
                if expected_target.is_some_and(|target| skill.target() != target) {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.{field}"),
                        format!("skill '{skill_id}' has an incompatible target rule"),
                    ));
                }
                if !skill
                    .effect_ids()
                    .iter()
                    .any(|effect_id| effects.get(effect_id).is_some_and(expected_effect))
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.{field}"),
                        format!("skill '{skill_id}' does not provide the required effect"),
                    ));
                }
                Ok(())
            };
            skill_reference(
                "attack_skill",
                &raw_role.attack_skill,
                Some(TargetRule::Hostile),
                |effect| matches!(effect, EffectDefinition::Damage { .. }),
            )?;
            let attack = skills
                .get(&raw_role.attack_skill)
                .expect("attack skill was validated");
            let preferred_range_m = raw_role.preferred_range_m.get();
            let minimum_range_m = raw_role.minimum_range_m.map_or(1, NonZeroU16::get);
            let maximum_range_m = raw_role
                .maximum_range_m
                .map_or(preferred_range_m, NonZeroU16::get);
            if minimum_range_m > preferred_range_m
                || preferred_range_m > maximum_range_m
                || maximum_range_m > 12
                || maximum_range_m > attack.range_m()
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.preferred_range_m"),
                    format!(
                        "range band {minimum_range_m}..={preferred_range_m}..={maximum_range_m}m must be ordered, at most 12m, and within attack skill range {}m",
                        attack.range_m(),
                    ),
                ));
            }
            if let Some(skill_id) = &raw_role.taunt_skill {
                skill_reference(
                    "taunt_skill",
                    skill_id,
                    Some(TargetRule::Hostile),
                    |effect| {
                        matches!(
                            effect,
                            EffectDefinition::ModifyThreat {
                                mode: ThreatMode::Taunt { .. }
                            }
                        )
                    },
                )?;
            }
            if let Some(skill_id) = &raw_role.defense_skill {
                let Some(skill) = skills.get(skill_id) else {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.defense_skill"),
                        format!("unknown skill ID '{skill_id}'"),
                    ));
                };
                if !matches!(skill.target(), TargetRule::SelfOnly | TargetRule::Friendly)
                    || !skill.effect_ids().iter().any(|effect_id| {
                        effects.get(effect_id).is_some_and(|effect| {
                            matches!(effect, EffectDefinition::ApplyStatus { .. })
                        })
                    })
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.defense_skill"),
                        format!("skill '{skill_id}' is not a friendly defensive status skill"),
                    ));
                }
            }
            if let Some(status_id) = &raw_role.defense_status
                && !statuses.contains_key(status_id)
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.defense_status"),
                    format!("unknown status ID '{status_id}'"),
                ));
            }
            if let Some(skill_id) = &raw_role.mana_restore_skill {
                skill_reference(
                    "mana_restore_skill",
                    skill_id,
                    Some(TargetRule::SelfOnly),
                    |effect| matches!(effect, EffectDefinition::RestoreMana { .. }),
                )?;
            }
            if let Some(skill_id) = &raw_role.area_skill {
                let Some(skill) = skills.get(skill_id) else {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.area_skill"),
                        format!("unknown skill ID '{skill_id}'"),
                    ));
                };
                if skill.target() != TargetRule::Hostile || skill.area_targeting().is_none() {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.area_skill"),
                        format!("skill '{skill_id}' is not a hostile area skill"),
                    ));
                }
            }
            if let Some(skill_id) = &raw_role.fade_skill {
                skill_reference(
                    "fade_skill",
                    skill_id,
                    Some(TargetRule::SelfOnly),
                    |effect| {
                        matches!(
                            effect,
                            EffectDefinition::ModifyThreat {
                                mode: ThreatMode::Fade { .. }
                            }
                        )
                    },
                )?;
            }
            let personality_profile_id = raw_role
                .personality_profile_id
                .unwrap_or_else(|| "default".to_owned());
            if !npc_personality_profiles.contains_key(&personality_profile_id) {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.personality_profile_id"),
                    format!("unknown NPC personality profile ID '{personality_profile_id}'"),
                ));
            }
            let definition = NpcRoleDefinition {
                role: raw_role.role,
                race: raw_role.race,
                element: raw_role.element,
                element_level: raw_role.element_level,
                attack_skill: raw_role.attack_skill,
                taunt_skill: raw_role.taunt_skill,
                defense_skill: raw_role.defense_skill,
                defense_status: raw_role.defense_status,
                mana_restore_skill: raw_role.mana_restore_skill,
                area_skill: raw_role.area_skill,
                fade_skill: raw_role.fade_skill,
                personality_profile_id,
                minimum_range_m,
                preferred_range_m,
                maximum_range_m,
            };
            if npc_roles.insert(definition.role, definition).is_some() {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.role"),
                    format!("duplicate NPC role '{:?}'", raw_role.role).to_lowercase(),
                ));
            }
        }

        let mut monsters = BTreeMap::new();
        for (index, raw_monster) in raw.monsters.into_iter().enumerate() {
            let path = format!("$.monsters[{index}]");
            validate_id(&file, &format!("{path}.id"), &raw_monster.id)?;
            validate_id(
                &file,
                &format!("{path}.appearance_key"),
                &raw_monster.appearance_key,
            )?;
            if raw_monster.display_name.trim().is_empty() {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.display_name"),
                    "display name must not be blank".to_owned(),
                ));
            }
            if !(1..=4).contains(&raw_monster.element_level) {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.element_level"),
                    "monster element level must be between 1 and 4".to_owned(),
                ));
            }
            if raw_monster.base_level.get() > 99 {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.base_level"),
                    "monster base level must not exceed 99".to_owned(),
                ));
            }
            if raw_monster.role != NpcRole::Enemy || !npc_roles.contains_key(&raw_monster.role) {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.role"),
                    "monster must reference the defined enemy role/loadout".to_owned(),
                ));
            }
            if raw_monster.movement_speed_milli_mps.get() > 20_000 {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.movement_speed_milli_mps"),
                    "monster movement speed must not exceed 20m/s".to_owned(),
                ));
            }
            if !npc_personality_profiles.contains_key(&raw_monster.personality_profile_id) {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.personality_profile_id"),
                    format!(
                        "unknown NPC personality profile ID '{}'",
                        raw_monster.personality_profile_id
                    ),
                ));
            }
            let combat_loadout = raw_monster
                .combat_loadout
                .map(|raw_loadout| {
                    validate_monster_combat_loadout(
                        &file,
                        format!("{path}.combat_loadout"),
                        raw_loadout,
                        raw_monster.max_mp,
                        &skills,
                        &effects,
                        &statuses,
                    )
                })
                .transpose()?;
            let behavior = if let Some(raw_behavior) = raw_monster.behavior {
                let behavior_path = format!("{path}.behavior");
                let sight_range_m = raw_behavior.sight_range_m.get();
                let social_link_range_m = raw_behavior.social_link_range_m;
                let leash_range_m = raw_behavior.leash_range_m.get();
                let patrol_radius_m = raw_behavior.patrol_radius_m;
                let combat_maximum_range_m = combat_loadout.as_ref().map_or_else(
                    || npc_roles[&NpcRole::Enemy].maximum_range_m(),
                    MonsterCombatLoadout::maximum_range_m,
                );
                let invalid_social_policy = match raw_behavior.aggro_policy {
                    MonsterAggroPolicy::Passive => social_link_range_m != 0,
                    MonsterAggroPolicy::Proactive => false,
                    MonsterAggroPolicy::Social => social_link_range_m == 0,
                };
                if sight_range_m > 64
                    || social_link_range_m > 64
                    || leash_range_m > 64
                    || patrol_radius_m > 16
                    || sight_range_m > leash_range_m
                    || combat_maximum_range_m > leash_range_m
                    || social_link_range_m > leash_range_m
                    || patrol_radius_m > leash_range_m
                    || invalid_social_policy
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{behavior_path}.leash_range_m"),
                        "field ranges must be bounded, fit inside the leash, and use a social link only with proactive or social aggro".to_owned(),
                    ));
                }
                Some(MonsterBehavior {
                    aggro_policy: raw_behavior.aggro_policy,
                    sight_range_m,
                    social_link_range_m,
                    leash_range_m,
                    patrol_radius_m,
                    patrol_interval_ticks: raw_behavior.patrol_interval_ticks.get(),
                })
            } else {
                None
            };
            let reward = match raw_monster.reward {
                Some(raw_reward) => {
                    if let Some(loot_table_id) = &raw_reward.loot_table_id
                        && !loot_tables.contains_key(loot_table_id)
                    {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{path}.reward.loot_table_id"),
                            format!("unknown loot table ID '{loot_table_id}'"),
                        ));
                    }
                    Some(MonsterReward {
                        base_xp: raw_reward.base_xp,
                        job_xp: raw_reward.job_xp,
                        currency: raw_reward.currency,
                        loot_table_id: raw_reward.loot_table_id,
                    })
                }
                None if progression.is_some() => {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.reward"),
                        "progression-enabled monster must define a reward".to_owned(),
                    ));
                }
                None => None,
            };
            let definition = MonsterDefinition {
                id: raw_monster.id.clone(),
                display_name: raw_monster.display_name,
                base_level: raw_monster.base_level.get(),
                max_hp: raw_monster.max_hp.get(),
                max_mp: raw_monster.max_mp,
                race: raw_monster.race,
                element: raw_monster.element,
                element_level: raw_monster.element_level,
                role: raw_monster.role,
                personality_profile_id: raw_monster.personality_profile_id,
                appearance_key: raw_monster.appearance_key,
                movement_speed_milli_mps: raw_monster.movement_speed_milli_mps.get(),
                combat_loadout,
                behavior,
                reward,
            };
            if monsters.insert(definition.id.clone(), definition).is_some() {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.id"),
                    format!("duplicate monster ID '{}'", raw_monster.id),
                ));
            }
        }

        let mut spawn_regions = BTreeMap::new();
        for (index, raw_region) in raw.spawn_regions.into_iter().enumerate() {
            let path = format!("$.spawn_regions[{index}]");
            validate_id(&file, &format!("{path}.id"), &raw_region.id)?;
            let maximum_count = raw_region.maximum_count.get();
            if maximum_count > 30 {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.maximum_count"),
                    "spawn region maximum_count must not exceed 30".to_owned(),
                ));
            }
            if raw_region.initial_monsters.is_empty()
                || raw_region.initial_monsters.len() > usize::from(maximum_count)
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.initial_monsters"),
                    "initial monster count must be between 1 and maximum_count".to_owned(),
                ));
            }
            if raw_region.monster_cycle.is_empty() {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.monster_cycle"),
                    "monster_cycle must contain at least one monster ID".to_owned(),
                ));
            }
            for (field, monster_ids) in [
                ("initial_monsters", &raw_region.initial_monsters),
                ("monster_cycle", &raw_region.monster_cycle),
            ] {
                for (monster_index, monster_id) in monster_ids.iter().enumerate() {
                    if !monsters.contains_key(monster_id) {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{path}.{field}[{monster_index}]"),
                            format!("unknown monster ID '{monster_id}'"),
                        ));
                    }
                }
            }
            if raw_region.spawn_points.is_empty()
                || raw_region.spawn_points.len() < raw_region.initial_monsters.len()
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.spawn_points"),
                    "spawn_points must cover every initial monster".to_owned(),
                ));
            }
            let mut spawn_points = Vec::with_capacity(raw_region.spawn_points.len());
            let mut unique_points = std::collections::BTreeSet::new();
            for (point_index, raw_point) in raw_region.spawn_points.into_iter().enumerate() {
                let coordinates = [raw_point.x, raw_point.y, raw_point.z];
                if coordinates.iter().any(|value| !value.is_finite())
                    || coordinates[0].abs() > 31.0
                    || coordinates[1].abs() > 31.0
                    || coordinates[2].abs() > 31.0
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.spawn_points[{point_index}]"),
                        "spawn point must be finite and within the 64m forest field".to_owned(),
                    ));
                }
                let point = SpawnPoint {
                    x_milli: (raw_point.x * 1000.0).round() as i32,
                    y_milli: (raw_point.y * 1000.0).round() as i32,
                    z_milli: (raw_point.z * 1000.0).round() as i32,
                };
                if !unique_points.insert((point.x_milli, point.y_milli, point.z_milli)) {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.spawn_points[{point_index}]"),
                        "duplicate spawn point".to_owned(),
                    ));
                }
                spawn_points.push(point);
            }
            let region = SpawnRegion {
                id: raw_region.id.clone(),
                maximum_count,
                initial_monsters: raw_region.initial_monsters,
                monster_cycle: raw_region.monster_cycle,
                corpse_ticks: raw_region.corpse_ticks.get(),
                respawn_ticks: raw_region.respawn_ticks.get(),
                spawn_points,
            };
            if spawn_regions.insert(region.id.clone(), region).is_some() {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.id"),
                    format!("duplicate spawn region ID '{}'", raw_region.id),
                ));
            }
        }

        let mut boss_encounters = BTreeMap::new();
        let mut boss_monster_ids = std::collections::BTreeSet::new();
        for (index, raw_boss) in raw.boss_encounters.into_iter().enumerate() {
            let path = format!("$.boss_encounters[{index}]");
            validate_id(&file, &format!("{path}.id"), &raw_boss.id)?;
            if boss_monster_ids.contains(&raw_boss.monster_id) {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.monster_id"),
                    format!(
                        "monster '{}' is already assigned to a boss encounter",
                        raw_boss.monster_id
                    ),
                ));
            }
            let Some(boss_monster) = monsters.get(&raw_boss.monster_id) else {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.monster_id"),
                    format!("unknown monster ID '{}'", raw_boss.monster_id),
                ));
            };
            if boss_monster
                .behavior()
                .is_some_and(|behavior| behavior.aggro_policy() != MonsterAggroPolicy::Passive)
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.monster_id"),
                    "boss monster behavior must be passive; encounter start is explicit".to_owned(),
                ));
            }
            if spawn_regions.values().any(|region| {
                region
                    .initial_monsters()
                    .iter()
                    .any(|id| id == &raw_boss.monster_id)
                    || region
                        .monster_cycle()
                        .iter()
                        .any(|id| id == &raw_boss.monster_id)
            }) {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.monster_id"),
                    "boss monster must not be part of a normal spawn region".to_owned(),
                ));
            }
            if raw_boss.phases.len() != 3 {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.phases"),
                    "a Phase 6 boss encounter must define exactly three phases".to_owned(),
                ));
            }
            let spawn_point =
                parse_spawn_point(&file, format!("{path}.spawn_point"), raw_boss.spawn_point)?;
            let summon = if let Some(raw_summon) = raw_boss.summon {
                validate_id(
                    &file,
                    &format!("{path}.summon.monster_id"),
                    &raw_summon.monster_id,
                )?;
                if !monsters.contains_key(&raw_summon.monster_id) {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.summon.monster_id"),
                        format!("unknown monster ID '{}'", raw_summon.monster_id),
                    ));
                }
                let maximum_count = raw_summon.maximum_count.get();
                let retry_interval_ticks = raw_summon.retry_interval_ticks.get();
                let retry_window_ticks = raw_summon.retry_window_ticks.get();
                if maximum_count > 3
                    || retry_interval_ticks > retry_window_ticks
                    || retry_window_ticks > 2_000
                    || raw_summon.spawn_points.len() < usize::from(maximum_count)
                    || raw_summon.spawn_points.len() > 16
                {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.summon"),
                        "summon cap must be at most 3 with enough bounded spawn points and a finite retry window".to_owned(),
                    ));
                }
                let mut summon_points = Vec::with_capacity(raw_summon.spawn_points.len());
                let mut unique_points = std::collections::BTreeSet::new();
                for (point_index, raw_point) in raw_summon.spawn_points.into_iter().enumerate() {
                    let point = parse_spawn_point(
                        &file,
                        format!("{path}.summon.spawn_points[{point_index}]"),
                        raw_point,
                    )?;
                    if !unique_points.insert((point.x_milli, point.y_milli, point.z_milli)) {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{path}.summon.spawn_points[{point_index}]"),
                            "duplicate spawn point".to_owned(),
                        ));
                    }
                    if point.position().distance_to(spawn_point.position()) < 2.0 {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{path}.summon.spawn_points[{point_index}]"),
                            "summon spawn point must be at least 2m from the boss point".to_owned(),
                        ));
                    }
                    summon_points.push(point);
                }
                Some(BossSummonDefinition {
                    monster_id: raw_summon.monster_id,
                    maximum_count: maximum_count as u8,
                    retry_interval_ticks,
                    retry_window_ticks,
                    spawn_points: summon_points,
                })
            } else {
                None
            };
            let mut phases = Vec::with_capacity(raw_boss.phases.len());
            let mut phase_ids = std::collections::BTreeSet::new();
            let mut previous_threshold = 101_u8;
            let mut total_summons = 0_u16;
            for (phase_index, raw_phase) in raw_boss.phases.into_iter().enumerate() {
                let phase_path = format!("{path}.phases[{phase_index}]");
                validate_id(&file, &format!("{phase_path}.id"), &raw_phase.id)?;
                if !phase_ids.insert(raw_phase.id.clone()) {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{phase_path}.id"),
                        format!("duplicate phase ID '{}'", raw_phase.id),
                    ));
                }
                if raw_phase.display_name.trim().is_empty() {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{phase_path}.display_name"),
                        "phase display_name must not be empty".to_owned(),
                    ));
                }
                if phase_index == 0 {
                    if raw_phase.enter_at_hp_percent.is_some() {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{phase_path}.enter_at_hp_percent"),
                            "the initial phase must not define an HP threshold".to_owned(),
                        ));
                    }
                } else {
                    let Some(threshold) = raw_phase.enter_at_hp_percent else {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{phase_path}.enter_at_hp_percent"),
                            "later phases require an HP threshold".to_owned(),
                        ));
                    };
                    if !(1..=99).contains(&threshold) || threshold >= previous_threshold {
                        return Err(ContentError::semantic(
                            &file,
                            format!("{phase_path}.enter_at_hp_percent"),
                            "phase HP thresholds must be 1..=99 and strictly descending".to_owned(),
                        ));
                    }
                    previous_threshold = threshold;
                }
                if raw_phase.summon_count > 3 {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{phase_path}.summon_count"),
                        "phase summon_count must not exceed 3".to_owned(),
                    ));
                }
                total_summons = total_summons.saturating_add(u16::from(raw_phase.summon_count));
                let combat_loadout = validate_monster_combat_loadout(
                    &file,
                    format!("{phase_path}.combat_loadout"),
                    raw_phase.combat_loadout,
                    boss_monster.max_mp(),
                    &skills,
                    &effects,
                    &statuses,
                )?;
                phases.push(BossPhaseDefinition {
                    id: raw_phase.id,
                    display_name: raw_phase.display_name,
                    enter_at_hp_percent: raw_phase.enter_at_hp_percent,
                    summon_count: raw_phase.summon_count,
                    combat_loadout,
                });
            }
            match &summon {
                Some(summon) if total_summons > u16::from(summon.maximum_count()) => {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.summon.maximum_count"),
                        "phase summon counts exceed the encounter summon cap".to_owned(),
                    ));
                }
                None if total_summons != 0 => {
                    return Err(ContentError::semantic(
                        &file,
                        format!("{path}.summon"),
                        "phase requests summons but no summon definition is configured".to_owned(),
                    ));
                }
                _ => {}
            }
            let definition = BossEncounterDefinition {
                id: raw_boss.id.clone(),
                monster_id: raw_boss.monster_id.clone(),
                spawn_point,
                corpse_ticks: raw_boss.corpse_ticks.get(),
                summon,
                phases,
            };
            boss_monster_ids.insert(raw_boss.monster_id);
            if boss_encounters
                .insert(definition.id.clone(), definition)
                .is_some()
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("{path}.id"),
                    format!("duplicate boss encounter ID '{}'", raw_boss.id),
                ));
            }
        }

        let skill_trees = parse_skill_trees(&file, raw.skill_trees, progression.as_ref(), &skills)?;
        let shops = parse_shops(&file, raw.shops, &items)?;

        Ok(Self {
            content_version,
            skills,
            effects,
            statuses,
            diagnostics,
            npc_roles,
            npc_personality_profiles,
            monsters,
            spawn_regions,
            boss_encounters,
            progression,
            items,
            loot_tables,
            skill_trees,
            shops,
        })
    }

    /// Parses the tracked JSON content embedded by both executable adapters.
    pub fn embedded_demo() -> Result<Self, ContentError> {
        Self::load_json(
            "crates/game-core/content/demo.json",
            include_str!("../content/demo.json"),
        )
    }

    /// Explicit compatibility identifier used by versioned save snapshots.
    pub fn content_version(&self) -> &str {
        &self.content_version
    }

    pub fn skill(&self, skill_id: &str) -> Option<&SkillDefinition> {
        self.skills.get(skill_id)
    }

    pub fn skills(&self) -> impl Iterator<Item = (&str, &SkillDefinition)> + '_ {
        self.skills
            .iter()
            .map(|(id, definition)| (id.as_str(), definition))
    }

    pub fn statuses(&self) -> impl Iterator<Item = (&str, &StatusDefinition)> + '_ {
        self.statuses
            .iter()
            .map(|(id, definition)| (id.as_str(), definition))
    }

    pub fn status(&self, status_id: &str) -> Option<&StatusDefinition> {
        self.statuses.get(status_id)
    }

    pub(crate) fn maximum_status_effect_rank(&self, status_id: &str) -> u8 {
        self.skills
            .values()
            .flat_map(SkillDefinition::rank_parameters_all)
            .filter(|rank| {
                rank.effect_ids().iter().any(|effect_id| {
                    matches!(
                        self.effects.get(effect_id),
                        Some(EffectDefinition::ApplyStatus { status_id: applied })
                            if applied == status_id
                    )
                })
            })
            .map(SkillRankParameters::rank)
            .max()
            .unwrap_or(1)
    }

    pub fn npc_role(&self, role: NpcRole) -> Option<&NpcRoleDefinition> {
        self.npc_roles.get(&role)
    }

    pub fn npc_personality_profile(&self, profile_id: &str) -> Option<&NpcPersonalityProfile> {
        self.npc_personality_profiles.get(profile_id)
    }

    pub fn monster(&self, monster_id: &str) -> Option<&MonsterDefinition> {
        self.monsters.get(monster_id)
    }

    pub fn monsters(&self) -> impl Iterator<Item = (&str, &MonsterDefinition)> + '_ {
        self.monsters
            .iter()
            .map(|(id, definition)| (id.as_str(), definition))
    }

    pub fn spawn_region(&self, region_id: &str) -> Option<&SpawnRegion> {
        self.spawn_regions.get(region_id)
    }

    pub fn boss_encounter(&self, encounter_id: &str) -> Option<&BossEncounterDefinition> {
        self.boss_encounters.get(encounter_id)
    }

    pub fn progression(&self) -> Option<&ProgressionRules> {
        self.progression.as_ref()
    }

    pub fn item(&self, item_id: &str) -> Option<&ItemDefinition> {
        self.items.get(item_id)
    }

    pub fn skill_tree(&self, class_id: &str) -> Option<&SkillTreeDefinition> {
        self.skill_tree_for_job(class_id, CharacterJob::Acolyte)
            .or_else(|| {
                self.skill_trees
                    .values()
                    .find(|tree| tree.class_id() == class_id)
            })
    }

    pub fn skill_tree_for_job(
        &self,
        class_id: &str,
        job_id: CharacterJob,
    ) -> Option<&SkillTreeDefinition> {
        self.skill_trees.get(&(class_id.to_owned(), job_id))
    }

    pub fn skill_trees_for_class(
        &self,
        class_id: &str,
    ) -> impl Iterator<Item = &SkillTreeDefinition> {
        self.skill_trees
            .values()
            .filter(move |tree| tree.class_id() == class_id)
    }

    pub fn skill_trees(&self) -> impl Iterator<Item = &SkillTreeDefinition> {
        self.skill_trees.values()
    }

    pub fn shop(&self, shop_id: &str) -> Option<&ShopDefinition> {
        self.shops.get(shop_id)
    }

    pub fn shops(&self) -> impl Iterator<Item = &ShopDefinition> {
        self.shops.values()
    }

    pub fn items(&self) -> impl Iterator<Item = (&str, &ItemDefinition)> + '_ {
        self.items
            .iter()
            .map(|(id, definition)| (id.as_str(), definition))
    }

    pub fn loot_table(&self, loot_table_id: &str) -> Option<&LootTable> {
        self.loot_tables.get(loot_table_id)
    }

    pub fn boss_encounters(&self) -> impl Iterator<Item = (&str, &BossEncounterDefinition)> + '_ {
        self.boss_encounters
            .iter()
            .map(|(id, definition)| (id.as_str(), definition))
    }

    pub(crate) fn effects_for_skill(&self, skill_id: &str) -> Option<Vec<EffectDefinition>> {
        let skill = self.skills.get(skill_id)?;
        Some(
            skill
                .effect_ids
                .iter()
                .map(|effect_id| {
                    self.effects
                        .get(effect_id)
                        .expect("validated skill effect reference")
                        .clone()
                })
                .collect(),
        )
    }

    pub(crate) fn effects_for_skill_rank(
        &self,
        skill_id: &str,
        rank: u8,
    ) -> Option<Vec<EffectDefinition>> {
        let skill = self.skills.get(skill_id)?;
        let parameters = skill.rank_parameters(rank)?;
        Some(
            parameters
                .effect_ids()
                .iter()
                .map(|effect_id| {
                    self.effects
                        .get(effect_id)
                        .expect("validated rank effect reference")
                        .clone()
                })
                .collect(),
        )
    }

    pub(crate) fn status_definition(&self, status_id: &str) -> Option<&StatusDefinition> {
        self.statuses.get(status_id)
    }

    /// Converts a diagnostic-only definition into a raw diagnostic command.
    pub fn diagnostic_command_for(
        &self,
        diagnostic_id: &str,
        target: EntityId,
    ) -> Result<DiagnosticCommand, ContentError> {
        let Some(effect_id) = self.diagnostics.get(diagnostic_id) else {
            return Err(ContentError::semantic(
                "content",
                format!("$.diagnostic_effects['{diagnostic_id}']"),
                format!("unknown diagnostic effect '{diagnostic_id}'"),
            ));
        };
        Ok(
            match self
                .effects
                .get(effect_id)
                .expect("validated diagnostic effect reference")
            {
                EffectDefinition::Damage { amount } => DiagnosticCommand::Damage {
                    target,
                    amount: *amount,
                },
                EffectDefinition::Heal { amount } => DiagnosticCommand::Heal {
                    target,
                    amount: *amount,
                },
                _ => unreachable!("diagnostic effects are validated as raw damage or heal"),
            },
        )
    }
}

fn parse_effect(
    file: &str,
    index: usize,
    raw: RawEffect,
    statuses: &BTreeMap<String, StatusDefinition>,
) -> Result<(String, EffectDefinition), ContentError> {
    let base = format!("$.effects[{index}]");
    validate_id(file, &format!("{base}.id"), &raw.id)?;
    let (
        allow_amount,
        allow_status,
        allow_count,
        allow_resource,
        allow_mode,
        allow_revive,
        allow_mp_divisor,
    ) = match raw.kind.as_str() {
        "damage" | "heal" | "mace_weapon_attack" => {
            (true, false, false, false, false, false, false)
        }
        "passive_sp_recovery" => (true, false, false, false, false, false, true),
        "apply_status" | "remove_status" => (false, true, false, false, false, false, false),
        "cleanse" => (false, false, true, false, false, false, false),
        "restore_resource" => (true, false, false, true, false, false, false),
        "modify_threat" => (false, false, false, false, true, false, false),
        "revive" => (false, false, false, false, false, true, false),
        _ => {
            return Err(ContentError::semantic(
                file,
                format!("{base}.kind"),
                format!("unknown effect kind '{}'", raw.kind),
            ));
        }
    };
    for (field, present, allowed) in [
        ("amount", raw.amount.is_some(), allow_amount),
        ("status_id", raw.status_id.is_some(), allow_status),
        ("maximum_count", raw.maximum_count.is_some(), allow_count),
        ("resource", raw.resource.is_some(), allow_resource),
        ("mode", raw.mode.is_some(), allow_mode),
        ("margin", raw.margin.is_some(), allow_mode),
        ("basis_points", raw.basis_points.is_some(), allow_mode),
        ("hp_percent", raw.hp_percent.is_some(), allow_revive),
        ("mp_percent", raw.mp_percent.is_some(), allow_revive),
        (
            "maximum_mp_divisor",
            raw.maximum_mp_divisor.is_some(),
            allow_mp_divisor,
        ),
    ] {
        if present && !allowed {
            return Err(ContentError::semantic(
                file,
                format!("{base}.{field}"),
                format!(
                    "field '{field}' is not valid for effect kind '{}'",
                    raw.kind
                ),
            ));
        }
    }
    let amount = || required_amount(file, &base, raw.amount);
    let effect = match raw.kind.as_str() {
        "damage" => EffectDefinition::Damage {
            amount: raw.amount.ok_or_else(|| {
                ContentError::semantic(
                    file,
                    format!("{base}.amount"),
                    "missing required amount".to_owned(),
                )
            })?,
        },
        "heal" => EffectDefinition::Heal { amount: amount()? },
        "mace_weapon_attack" => EffectDefinition::MaceWeaponAttack {
            amount_per_rank: amount()?,
        },
        "passive_sp_recovery" => {
            let maximum_mp_divisor = raw
                .maximum_mp_divisor
                .filter(|value| *value > 0)
                .ok_or_else(|| {
                    ContentError::semantic(
                        file,
                        format!("{base}.maximum_mp_divisor"),
                        "passive_sp_recovery requires a positive maximum_mp_divisor".to_owned(),
                    )
                })?;
            EffectDefinition::PassiveSpRecovery {
                flat_per_rank: amount()?,
                maximum_mp_divisor,
            }
        }
        "revive" => {
            let hp_percent = raw.hp_percent.ok_or_else(|| {
                ContentError::semantic(
                    file,
                    format!("{base}.hp_percent"),
                    "missing required hp_percent".to_owned(),
                )
            })?;
            if !(1..=100).contains(&hp_percent) {
                return Err(ContentError::semantic(
                    file,
                    format!("{base}.hp_percent"),
                    "hp_percent must be between 1 and 100".to_owned(),
                ));
            }
            let mp_percent = raw.mp_percent.ok_or_else(|| {
                ContentError::semantic(
                    file,
                    format!("{base}.mp_percent"),
                    "missing required mp_percent".to_owned(),
                )
            })?;
            if mp_percent > 100 {
                return Err(ContentError::semantic(
                    file,
                    format!("{base}.mp_percent"),
                    "mp_percent must not exceed 100".to_owned(),
                ));
            }
            EffectDefinition::Revive {
                hp_percent,
                mp_percent,
            }
        }
        "apply_status" => {
            let status_id = required_string(file, &base, "status_id", raw.status_id)?;
            if !statuses.contains_key(&status_id) {
                return Err(ContentError::semantic(
                    file,
                    format!("{base}.status_id"),
                    format!("unknown status ID '{status_id}'"),
                ));
            }
            EffectDefinition::ApplyStatus { status_id }
        }
        "remove_status" => {
            let status_id = required_string(file, &base, "status_id", raw.status_id)?;
            if !statuses.contains_key(&status_id) {
                return Err(ContentError::semantic(
                    file,
                    format!("{base}.status_id"),
                    format!("unknown status ID '{status_id}'"),
                ));
            }
            EffectDefinition::RemoveStatus { status_id }
        }
        "cleanse" => EffectDefinition::Cleanse {
            maximum_count: raw
                .maximum_count
                .ok_or_else(|| {
                    ContentError::semantic(
                        file,
                        format!("{base}.maximum_count"),
                        "missing required field".to_owned(),
                    )
                })?
                .get(),
        },
        "restore_resource" => {
            let resource = required_string(file, &base, "resource", raw.resource)?;
            if resource != "mp" {
                return Err(ContentError::semantic(
                    file,
                    format!("{base}.resource"),
                    format!("unsupported resource '{resource}'"),
                ));
            }
            EffectDefinition::RestoreMana { amount: amount()? }
        }
        "modify_threat" => {
            let mode = required_string(file, &base, "mode", raw.mode)?;
            let threat_mode = match mode.as_str() {
                "taunt" if raw.basis_points.is_none() => ThreatMode::Taunt {
                    margin: raw.margin.ok_or_else(|| {
                        ContentError::semantic(
                            file,
                            format!("{base}.margin"),
                            "taunt requires a margin".to_owned(),
                        )
                    })?,
                },
                "fade" if raw.margin.is_none() => {
                    let basis_points = raw.basis_points.ok_or_else(|| {
                        ContentError::semantic(
                            file,
                            format!("{base}.basis_points"),
                            "fade requires basis_points".to_owned(),
                        )
                    })?;
                    if basis_points > 10_000 {
                        return Err(ContentError::semantic(
                            file,
                            format!("{base}.basis_points"),
                            "fade basis_points must be between 0 and 10000".to_owned(),
                        ));
                    }
                    ThreatMode::Fade {
                        basis_points: basis_points as u16,
                    }
                }
                "taunt" | "fade" => {
                    return Err(ContentError::semantic(
                        file,
                        format!("{base}.mode"),
                        "threat mode has missing or conflicting fields".to_owned(),
                    ));
                }
                _ => {
                    return Err(ContentError::semantic(
                        file,
                        format!("{base}.mode"),
                        format!("unknown threat mode '{mode}'"),
                    ));
                }
            };
            EffectDefinition::ModifyThreat { mode: threat_mode }
        }
        _ => {
            return Err(ContentError::semantic(
                file,
                format!("{base}.kind"),
                format!("unknown effect kind '{}'", raw.kind),
            ));
        }
    };
    Ok((raw.id, effect))
}

fn parse_status(
    file: &str,
    index: usize,
    raw: RawStatus,
) -> Result<StatusDefinition, ContentError> {
    let base = format!("$.statuses[{index}]");
    validate_id(file, &format!("{base}.id"), &raw.id)?;
    let classification = match raw.classification.as_str() {
        "beneficial" => StatusClassification::Beneficial,
        "harmful" => StatusClassification::Harmful,
        _ => {
            return Err(ContentError::semantic(
                file,
                format!("{base}.classification"),
                format!("unknown status classification '{}'", raw.classification),
            ));
        }
    };
    let stacking = match raw.stacking.as_str() {
        "refresh" if raw.maximum_stacks.is_none() => StatusStacking::Refresh,
        "replace" if raw.maximum_stacks.is_none() => StatusStacking::Replace,
        "stack" => {
            let Some(maximum_stacks @ 1..=10) = raw.maximum_stacks else {
                return Err(ContentError::semantic(
                    file,
                    format!("{base}.maximum_stacks"),
                    "stack maximum_stacks must be between 1 and 10".to_owned(),
                ));
            };
            StatusStacking::Stack { maximum_stacks }
        }
        "refresh" => {
            return Err(ContentError::semantic(
                file,
                format!("{base}.maximum_stacks"),
                "refresh does not accept maximum_stacks".to_owned(),
            ));
        }
        "replace" => {
            return Err(ContentError::semantic(
                file,
                format!("{base}.maximum_stacks"),
                "replace does not accept maximum_stacks".to_owned(),
            ));
        }
        _ => {
            return Err(ContentError::semantic(
                file,
                format!("{base}.stacking"),
                format!("unknown stacking rule '{}'", raw.stacking),
            ));
        }
    };
    if raw.identity_only && !raw.modifiers.is_empty() {
        return Err(ContentError::semantic(
            file,
            format!("{base}.modifiers"),
            "identity-only status cannot have modifiers".to_owned(),
        ));
    }
    if raw.modifiers.is_empty() && !raw.identity_only {
        return Err(ContentError::semantic(
            file,
            format!("{base}.modifiers"),
            "status without modifiers must be marked identity_only".to_owned(),
        ));
    }

    let mut periodic = false;
    let mut modifiers = Vec::with_capacity(raw.modifiers.len());
    for (modifier_index, modifier) in raw.modifiers.into_iter().enumerate() {
        let modifier_path = format!("{base}.modifiers[{modifier_index}]");
        let (
            allow_positive_amount,
            allow_signed_amount,
            allow_basis_points,
            allow_stat,
            allow_soft_defense,
            allow_radius,
        ) = match modifier.kind.as_str() {
            "hot" | "dot" | "shield" => (true, false, false, false, false, false),
            "damage_bonus" | "damage_reduction" | "healing_received_reduction" => {
                (false, false, true, false, false, false)
            }
            "mana_recovery_rate" => (false, false, true, false, false, false),
            "weapon_attack_per_rank" | "magic_attack_per_rank" => {
                (true, false, false, false, false, false)
            }
            "stat_bonus" | "stat_bonus_flat" => (false, true, false, true, false, false),
            "movement_speed_rate" => (false, true, false, false, false, false),
            "physical_soft_defense_percent" => (false, false, false, false, true, false),
            "concealment" => (false, false, false, false, false, false),
            "ruwach_aura" => (false, false, false, false, false, true),
            _ => {
                return Err(ContentError::semantic(
                    file,
                    format!("{modifier_path}.kind"),
                    format!("unknown status modifier kind '{}'", modifier.kind),
                ));
            }
        };
        if modifier.amount.is_some() && !allow_positive_amount && !allow_signed_amount {
            return Err(ContentError::semantic(
                file,
                format!("{modifier_path}.amount"),
                "amount is not valid for this status modifier".to_owned(),
            ));
        }
        if modifier.basis_points.is_some() && !allow_basis_points {
            return Err(ContentError::semantic(
                file,
                format!("{modifier_path}.basis_points"),
                "basis_points is not valid for this status modifier".to_owned(),
            ));
        }
        if modifier.stat.is_some() && !allow_stat {
            return Err(ContentError::semantic(
                file,
                format!("{modifier_path}.stat"),
                "stat is only valid for a stat_bonus modifier".to_owned(),
            ));
        }
        if modifier.radius_m.is_some() && !allow_radius {
            return Err(ContentError::semantic(
                file,
                format!("{modifier_path}.radius_m"),
                "radius_m is only valid for a ruwach_aura modifier".to_owned(),
            ));
        }
        if allow_radius && modifier.radius_m.is_none() {
            return Err(ContentError::semantic(
                file,
                format!("{modifier_path}.radius_m"),
                "ruwach_aura requires a positive radius_m".to_owned(),
            ));
        }
        if ((modifier.base_percent.is_some() || modifier.per_rank_percent.is_some())
            || modifier.before_random_roll)
            && !allow_soft_defense
        {
            return Err(ContentError::semantic(
                file,
                format!("{modifier_path}.base_percent"),
                "soft-defense percentages are only valid for physical_soft_defense_percent"
                    .to_owned(),
            ));
        }
        if allow_stat && modifier.stat.is_none() {
            return Err(ContentError::semantic(
                file,
                format!("{modifier_path}.stat"),
                "stat_bonus requires a stat".to_owned(),
            ));
        }
        if allow_signed_amount && modifier.amount.is_none_or(|amount| amount == 0) {
            return Err(ContentError::semantic(
                file,
                format!("{modifier_path}.amount"),
                "signed modifier requires a nonzero amount".to_owned(),
            ));
        }
        if allow_positive_amount && modifier.amount.is_some_and(|amount| amount <= 0) {
            return Err(ContentError::semantic(
                file,
                format!("{modifier_path}.amount"),
                "amount must be positive".to_owned(),
            ));
        }
        let amount = || -> Result<u32, ContentError> {
            let Some(value) = modifier.amount.filter(|value| *value > 0) else {
                return Err(ContentError::semantic(
                    file,
                    format!("{modifier_path}.amount"),
                    "missing required positive amount".to_owned(),
                ));
            };
            u32::try_from(value).map_err(|_| {
                ContentError::semantic(
                    file,
                    format!("{modifier_path}.amount"),
                    "positive amount exceeds u32".to_owned(),
                )
            })
        };
        let signed_amount = || -> Result<i32, ContentError> {
            modifier.amount.filter(|value| *value != 0).ok_or_else(|| {
                ContentError::semantic(
                    file,
                    format!("{modifier_path}.amount"),
                    "missing required nonzero signed amount".to_owned(),
                )
            })
        };
        let basis_points = |maximum: u32| -> Result<u32, ContentError> {
            let value = modifier.basis_points.ok_or_else(|| {
                ContentError::semantic(
                    file,
                    format!("{modifier_path}.basis_points"),
                    "missing required basis_points".to_owned(),
                )
            })?;
            if value > maximum {
                return Err(ContentError::semantic(
                    file,
                    format!("{modifier_path}.basis_points"),
                    format!("basis_points must not exceed {maximum}"),
                ));
            }
            Ok(value)
        };
        modifiers.push(match modifier.kind.as_str() {
            "hot" => {
                periodic = true;
                StatusModifier::HealOverTime { amount: amount()? }
            }
            "dot" => {
                periodic = true;
                StatusModifier::DamageOverTime { amount: amount()? }
            }
            "shield" => StatusModifier::Shield { amount: amount()? },
            "damage_bonus" => StatusModifier::DamageBonus {
                basis_points: basis_points(100_000)?,
            },
            "damage_reduction" => StatusModifier::DamageReduction {
                basis_points: basis_points(100_000)?,
            },
            "healing_received_reduction" => StatusModifier::HealingReceivedReduction {
                basis_points: basis_points(100_000)?,
            },
            "weapon_attack_per_rank" => {
                StatusModifier::WeaponAttackBonusPerRank { amount: amount()? }
            }
            "magic_attack_per_rank" => {
                StatusModifier::MagicAttackBonusPerRank { amount: amount()? }
            }
            "mana_recovery_rate" => StatusModifier::ManaRecoveryRate {
                basis_points: basis_points(100_000)?,
            },
            "stat_bonus" => StatusModifier::StatBonus {
                stat: modifier.stat.expect("stat_bonus requires stat"),
                amount: signed_amount()?,
            },
            "stat_bonus_flat" => StatusModifier::StatBonusFlat {
                stat: modifier.stat.expect("stat_bonus_flat requires stat"),
                amount: signed_amount()?,
            },
            "movement_speed_rate" => StatusModifier::MovementSpeedRate {
                amount: i16::try_from(signed_amount()?).map_err(|_| {
                    ContentError::semantic(
                        file,
                        format!("{modifier_path}.amount"),
                        "movement speed rate adjustment must fit i16".to_owned(),
                    )
                })?,
            },
            "physical_soft_defense_percent" => {
                let Some(base_percent) = modifier.base_percent else {
                    return Err(ContentError::semantic(
                        file,
                        format!("{modifier_path}.base_percent"),
                        "physical_soft_defense_percent requires base_percent".to_owned(),
                    ));
                };
                let Some(per_rank_percent) = modifier.per_rank_percent else {
                    return Err(ContentError::semantic(
                        file,
                        format!("{modifier_path}.per_rank_percent"),
                        "physical_soft_defense_percent requires per_rank_percent".to_owned(),
                    ));
                };
                if !(-100..=100).contains(&base_percent)
                    || !(-100..=100).contains(&per_rank_percent)
                {
                    return Err(ContentError::semantic(
                        file,
                        format!("{modifier_path}.base_percent"),
                        "soft-defense percentages must be between -100 and 100".to_owned(),
                    ));
                }
                StatusModifier::PhysicalSoftDefensePercent {
                    base_percent,
                    per_rank_percent,
                    before_random_roll: modifier.before_random_roll,
                }
            }
            "concealment" => StatusModifier::Concealment,
            "ruwach_aura" => StatusModifier::RuwachAura {
                radius_m: modifier
                    .radius_m
                    .expect("ruwach_aura requires radius_m")
                    .get(),
            },
            _ => unreachable!("modifier kind validated above"),
        });
    }

    let period_ticks = raw.period_ticks.map(NonZeroU32::get);
    if raw.permanent && period_ticks.is_some() {
        return Err(ContentError::semantic(
            file,
            format!("{base}.period_ticks"),
            "permanent statuses cannot have periodic effects".to_owned(),
        ));
    }
    match (periodic, period_ticks) {
        (true, None) => {
            return Err(ContentError::semantic(
                file,
                format!("{base}.period_ticks"),
                "HoT/DoT requires period_ticks".to_owned(),
            ));
        }
        (false, Some(_)) => {
            return Err(ContentError::semantic(
                file,
                format!("{base}.period_ticks"),
                "period_ticks is only valid for HoT/DoT".to_owned(),
            ));
        }
        (true, Some(period)) if period > raw.duration_ticks.get() => {
            return Err(ContentError::semantic(
                file,
                format!("{base}.period_ticks"),
                "period_ticks must not exceed duration_ticks".to_owned(),
            ));
        }
        _ => {}
    }

    let short_name = raw
        .short_name
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| raw.id.clone());
    let description = raw.description.filter(|value| !value.trim().is_empty());
    Ok(StatusDefinition {
        id: raw.id,
        short_name,
        description,
        classification,
        duration_ticks: raw.duration_ticks.get(),
        permanent: raw.permanent,
        period_ticks,
        dispellable: raw.dispellable,
        stacking,
        modifiers,
    })
}

fn required_amount(file: &str, base: &str, amount: Option<u32>) -> Result<u32, ContentError> {
    amount.filter(|amount| *amount > 0).ok_or_else(|| {
        ContentError::semantic(
            file,
            format!("{base}.amount"),
            "missing required positive amount".to_owned(),
        )
    })
}

fn required_string(
    file: &str,
    base: &str,
    field: &str,
    value: Option<String>,
) -> Result<String, ContentError> {
    value.ok_or_else(|| {
        ContentError::semantic(
            file,
            format!("{base}.{field}"),
            "missing required field".to_owned(),
        )
    })
}

fn presentation_text(
    file: &str,
    base: &str,
    field: &str,
    value: Option<String>,
    fallback: Option<String>,
) -> Result<String, ContentError> {
    match value {
        Some(value) if value.trim().is_empty() => Err(ContentError::semantic(
            file,
            format!("{base}.{field}"),
            "presentation text must not be empty or whitespace".to_owned(),
        )),
        Some(value) => Ok(value.trim().to_owned()),
        None => Ok(fallback.unwrap_or_default()),
    }
}

fn parse_spawn_point(
    file: &str,
    path: String,
    raw_point: RawSpawnPoint,
) -> Result<SpawnPoint, ContentError> {
    let coordinates = [raw_point.x, raw_point.y, raw_point.z];
    if coordinates.iter().any(|value| !value.is_finite())
        || coordinates.iter().any(|value| value.abs() > 31.0)
    {
        return Err(ContentError::semantic(
            file,
            path,
            "spawn point must be finite and within the 64m forest field".to_owned(),
        ));
    }
    Ok(SpawnPoint {
        x_milli: (raw_point.x * 1000.0).round() as i32,
        y_milli: (raw_point.y * 1000.0).round() as i32,
        z_milli: (raw_point.z * 1000.0).round() as i32,
    })
}

fn validate_monster_combat_loadout(
    file: &str,
    loadout_path: String,
    raw_loadout: RawMonsterCombatLoadout,
    max_mp: u32,
    skills: &BTreeMap<String, SkillDefinition>,
    effects: &BTreeMap<String, EffectDefinition>,
    statuses: &BTreeMap<String, StatusDefinition>,
) -> Result<MonsterCombatLoadout, ContentError> {
    let Some(attack_skill) = skills.get(&raw_loadout.attack_skill_id) else {
        return Err(ContentError::semantic(
            file,
            format!("{loadout_path}.attack_skill_id"),
            format!("unknown skill ID '{}'", raw_loadout.attack_skill_id),
        ));
    };
    if attack_skill.target() != TargetRule::Hostile
        || !attack_skill.effect_ids().iter().any(|effect_id| {
            matches!(
                effects.get(effect_id),
                Some(EffectDefinition::Damage { .. })
            )
        })
    {
        return Err(ContentError::semantic(
            file,
            format!("{loadout_path}.attack_skill_id"),
            "primary monster attack must be a hostile damage skill".to_owned(),
        ));
    }
    let minimum_range_m = raw_loadout.minimum_range_m;
    let preferred_range_m = raw_loadout.preferred_range_m.get();
    let maximum_range_m = raw_loadout.maximum_range_m.get();
    if minimum_range_m > preferred_range_m
        || preferred_range_m > maximum_range_m
        || maximum_range_m > 32
        || maximum_range_m > attack_skill.range_m()
    {
        return Err(ContentError::semantic(
            file,
            format!("{loadout_path}.preferred_range_m"),
            format!(
                "range band {minimum_range_m}..={preferred_range_m}..={maximum_range_m}m must be ordered, at most 32m, and within attack skill range {}m",
                attack_skill.range_m(),
            ),
        ));
    }
    let secondary_skill = if let Some(secondary) = raw_loadout.secondary_skill {
        let secondary_path = format!("{loadout_path}.secondary_skill");
        if secondary.skill_id == raw_loadout.attack_skill_id {
            return Err(ContentError::semantic(
                file,
                format!("{secondary_path}.skill_id"),
                "secondary skill must differ from the primary attack".to_owned(),
            ));
        }
        let Some(skill) = skills.get(&secondary.skill_id) else {
            return Err(ContentError::semantic(
                file,
                format!("{secondary_path}.skill_id"),
                format!("unknown skill ID '{}'", secondary.skill_id),
            ));
        };
        if skill.target() != TargetRule::Hostile
            || !skill.effect_ids().iter().any(|effect_id| {
                matches!(
                    effects.get(effect_id),
                    Some(EffectDefinition::Damage { .. } | EffectDefinition::ApplyStatus { .. })
                )
            })
        {
            return Err(ContentError::semantic(
                file,
                format!("{secondary_path}.skill_id"),
                "secondary monster skill must be a hostile damage or status skill".to_owned(),
            ));
        }
        if !(1..=100).contains(&secondary.priority) {
            return Err(ContentError::semantic(
                file,
                format!("{secondary_path}.priority"),
                "secondary skill priority must be between 1 and 100".to_owned(),
            ));
        }
        if skill.mana_cost() > max_mp {
            return Err(ContentError::semantic(
                file,
                format!("{secondary_path}.skill_id"),
                format!(
                    "secondary skill costs {} MP, above monster max_mp {max_mp}",
                    skill.mana_cost()
                ),
            ));
        }
        match &secondary.condition {
            MonsterSecondaryCondition::Always => {}
            MonsterSecondaryCondition::TargetMissingStatus { status_id } => {
                if !statuses.contains_key(status_id) {
                    return Err(ContentError::semantic(
                        file,
                        format!("{secondary_path}.condition.status_id"),
                        format!("unknown status ID '{status_id}'"),
                    ));
                }
                if !skill.effect_ids().iter().any(|effect_id| {
                    matches!(
                        effects.get(effect_id),
                        Some(EffectDefinition::ApplyStatus { status_id: applied })
                            if applied == status_id
                    )
                }) {
                    return Err(ContentError::semantic(
                        file,
                        format!("{secondary_path}.condition.status_id"),
                        format!(
                            "skill '{}' does not apply status '{status_id}'",
                            secondary.skill_id
                        ),
                    ));
                }
            }
            MonsterSecondaryCondition::SelfManaBelowAttackCost => {
                if attack_skill.mana_cost() == 0 || skill.mana_cost() >= attack_skill.mana_cost() {
                    return Err(ContentError::semantic(
                        file,
                        format!("{secondary_path}.condition"),
                        "mana fallback requires a mana-costing primary and a cheaper secondary skill".to_owned(),
                    ));
                }
            }
        }
        Some(MonsterSecondarySkill {
            skill_id: secondary.skill_id,
            priority: secondary.priority as u8,
            condition: secondary.condition,
        })
    } else {
        None
    };
    let has_usable_mana_fallback = secondary_skill.as_ref().is_some_and(|secondary| {
        matches!(
            secondary.condition(),
            MonsterSecondaryCondition::SelfManaBelowAttackCost
        )
    });
    if attack_skill.mana_cost() > max_mp && !has_usable_mana_fallback {
        return Err(ContentError::semantic(
            file,
            format!("{loadout_path}.attack_skill_id"),
            format!(
                "primary attack costs {} MP above monster max_mp {max_mp} and has no usable mana fallback",
                attack_skill.mana_cost()
            ),
        ));
    }
    Ok(MonsterCombatLoadout {
        attack_skill_id: raw_loadout.attack_skill_id,
        secondary_skill,
        minimum_range_m,
        preferred_range_m,
        maximum_range_m,
    })
}

impl ContentError {
    fn semantic(file: &str, path: String, message: String) -> Self {
        Self {
            file: file.to_owned(),
            path,
            line: None,
            column: None,
            message,
        }
    }
}

fn validate_id(file: &str, path: &str, id: &str) -> Result<(), ContentError> {
    if id.trim().is_empty() {
        return Err(ContentError::semantic(
            file,
            path.to_owned(),
            "ID must not be empty or whitespace".to_owned(),
        ));
    }
    Ok(())
}

fn from_path_error(
    file: &str,
    error: serde_path_to_error::Error<serde_json::Error>,
) -> ContentError {
    let raw_path = error.path().to_string();
    let inner = error.inner();
    let message = serde_message(inner);
    let mut path = normalize_path(&raw_path);
    if let Some(field) = missing_field(&message) {
        if path != "$" {
            path.push('.');
        }
        path.push_str(field);
    } else if message.contains("unknown variant") && !path.ends_with(".target") {
        path.push_str(".target");
    }
    ContentError {
        file: file.to_owned(),
        path,
        line: nonzero_location(inner.line()),
        column: nonzero_location(inner.column()),
        message,
    }
}

fn from_json_error(file: &str, path: &str, error: serde_json::Error) -> ContentError {
    ContentError {
        file: file.to_owned(),
        path: path.to_owned(),
        line: nonzero_location(error.line()),
        column: nonzero_location(error.column()),
        message: serde_message(&error),
    }
}

fn serde_message(error: &serde_json::Error) -> String {
    let message = error.to_string();
    let location = format!(" at line {} column {}", error.line(), error.column());
    message
        .strip_suffix(&location)
        .unwrap_or(&message)
        .to_owned()
}

fn normalize_path(path: &str) -> String {
    if path.is_empty() {
        "$".to_owned()
    } else if path.starts_with('$') {
        path.to_owned()
    } else {
        format!("$.{path}")
    }
}

fn missing_field(message: &str) -> Option<&str> {
    let suffix = message.strip_prefix("missing field ")?;
    suffix
        .strip_prefix('`')
        .and_then(|value| value.split_once('`').map(|(field, _)| field))
        .or_else(|| {
            suffix
                .strip_prefix('\'')
                .and_then(|value| value.split_once('\'').map(|(field, _)| field))
        })
}

fn nonzero_location(value: usize) -> Option<usize> {
    (value > 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::{
        ContentPack, NpcPersonalityOverrides, SkillActivationKind, SkillExecutionState, TargetRule,
        validate_id,
    };
    use crate::{CharacterJob, SkillTreeAcquisition, SkillTreeGrant};

    #[test]
    fn identifiers_only_need_a_non_whitespace_value() {
        assert!(validate_id("pack", "$.id", "heal-2").is_ok());
        assert!(validate_id("pack", "$.id", "").is_err());
        assert!(validate_id("pack", "$.id", "   ").is_err());
    }

    #[test]
    fn individual_personality_overrides_keep_unset_axes_and_reject_values_above_100() {
        let content = ContentPack::embedded_demo().unwrap();
        let base = content
            .npc_personality_profile("steadfast_veteran")
            .unwrap();
        let overrides =
            NpcPersonalityOverrides::try_new(Some(78), None, Some(66), None, None, Some(42), None)
                .unwrap();
        let effective = overrides.apply(base);

        assert_eq!(effective.id(), base.id());
        assert_eq!(effective.mastery(), 78);
        assert_eq!(effective.reaction_speed(), base.reaction_speed());
        assert_eq!(effective.aggression(), 66);
        assert_eq!(effective.caution(), base.caution());
        assert_eq!(effective.coordination(), base.coordination());
        assert_eq!(effective.resource_management(), 42);
        assert_eq!(effective.threat_management(), base.threat_management());
        assert!(
            NpcPersonalityOverrides::try_new(Some(101), None, None, None, None, None, None,)
                .is_none()
        );
    }

    #[test]
    fn priest_catalog_keeps_every_fixed_rank_field_and_catalog_only_catalyst() {
        let content = ContentPack::embedded_demo().unwrap();
        assert_eq!(content.content_version(), "demo-v6");
        let cases = [
            (
                "mg_srecovery",
                vec![0; 10],
                vec![0; 10],
                vec![0; 10],
                vec![0; 10],
                0,
            ),
            (
                "mg_safetywall",
                vec![30, 30, 30, 35, 35, 35, 40, 40, 40, 40],
                vec![80, 70, 70, 50, 40, 30, 20, 20, 20, 20],
                vec![0; 10],
                vec![100, 200, 300, 400, 500, 600, 700, 800, 900, 1000],
                9,
            ),
            (
                "all_resurrection",
                vec![60; 4],
                vec![120, 80, 40, 0],
                vec![0, 20, 40, 60],
                vec![0; 4],
                9,
            ),
            (
                "pr_macemastery",
                vec![0; 10],
                vec![0; 10],
                vec![0; 10],
                vec![0; 10],
                0,
            ),
            (
                "pr_impositio",
                vec![13, 16, 19, 22, 25],
                vec![0; 5],
                vec![60; 5],
                vec![1200; 5],
                9,
            ),
            (
                "pr_suffragium",
                vec![8; 3],
                vec![0; 3],
                vec![40; 3],
                vec![600, 400, 200],
                9,
            ),
            (
                "pr_aspersio",
                vec![14, 18, 22, 26, 30],
                vec![0; 5],
                vec![40; 5],
                vec![1200, 1800, 2400, 3000, 3600],
                9,
            ),
            (
                "pr_benedictio",
                vec![20; 5],
                vec![0; 5],
                vec![0; 5],
                vec![800, 1600, 2400, 3200, 4000],
                9,
            ),
            (
                "pr_sanctuary",
                vec![15, 18, 21, 24, 27, 30, 33, 36, 39, 42],
                vec![100; 10],
                vec![0; 10],
                vec![78, 138, 198, 258, 318, 378, 438, 498, 558, 618],
                9,
            ),
            (
                "pr_slowpoison",
                vec![6, 8, 10, 12],
                vec![0; 4],
                vec![0; 4],
                vec![200, 400, 600, 800],
                9,
            ),
            ("pr_strecovery", vec![5], vec![0], vec![40], vec![600], 9),
            (
                "pr_kyrie",
                vec![20, 20, 20, 25, 25, 25, 30, 30, 30, 35],
                vec![40; 10],
                vec![40; 10],
                vec![2400; 10],
                9,
            ),
            (
                "pr_magnificat",
                vec![40; 5],
                vec![80; 5],
                vec![40; 5],
                vec![600, 900, 1200, 1500, 1800],
                0,
            ),
            (
                "pr_gloria",
                vec![20; 5],
                vec![0; 5],
                vec![40; 5],
                vec![200, 300, 400, 500, 600],
                0,
            ),
            (
                "pr_lexdivina",
                vec![20, 20, 20, 20, 20, 18, 16, 14, 12, 10],
                vec![0; 10],
                vec![60; 10],
                vec![600, 700, 800, 900, 1000, 1200, 1200, 1200, 1200, 1200],
                5,
            ),
            (
                "pr_turnundead",
                vec![20; 10],
                vec![20; 10],
                vec![60; 10],
                vec![0; 10],
                5,
            ),
            ("pr_lexaeterna", vec![10], vec![0], vec![60], vec![12000], 9),
            (
                "pr_magnus",
                vec![40, 42, 44, 46, 48, 50, 52, 54, 56, 58],
                vec![300; 10],
                vec![80; 10],
                vec![100, 120, 140, 160, 180, 200, 220, 240, 260, 280],
                9,
            ),
            ("pr_redemptio", vec![400], vec![80], vec![0], vec![0], 0),
        ];

        assert_eq!(cases.len(), 19);
        assert_eq!(
            cases
                .iter()
                .filter(|case| case.0 != "pr_redemptio")
                .map(|case| case.1.len())
                .sum::<usize>(),
            118
        );
        let implemented_ids = [
            "mg_srecovery",
            "pr_macemastery",
            "pr_impositio",
            "pr_magnificat",
            "pr_gloria",
        ];
        for (id, mana, cast, acd, duration, range) in cases {
            let skill = content
                .skill(id)
                .unwrap_or_else(|| panic!("missing skill {id}"));
            assert_eq!(skill.job_id(), Some(CharacterJob::Priest), "{id}");
            assert_eq!(skill.max_rank() as usize, mana.len(), "{id}");
            assert!(skill.catalog_effect().is_some(), "{id}");
            assert_eq!(skill.range_m(), range, "{id} catalog range");
            for rank in 1..=skill.max_rank() {
                let parameters = skill.rank_parameters(rank).unwrap();
                let index = usize::from(rank - 1);
                let implemented = implemented_ids.contains(&id);
                assert_eq!(
                    parameters.execution_state(),
                    if implemented {
                        SkillExecutionState::Implemented
                    } else {
                        SkillExecutionState::NotImplemented
                    },
                    "{id} rank {rank}"
                );
                if implemented {
                    assert_eq!(
                        parameters.effect_ids(),
                        skill.effect_ids(),
                        "{id} rank {rank}"
                    );
                } else {
                    assert!(parameters.effect_ids().is_empty(), "{id} rank {rank}");
                }
                assert_eq!(parameters.mana_cost(), mana[index], "{id} rank {rank} SP");
                assert_eq!(parameters.hp_cost(), 0, "{id} rank {rank} HP");
                assert_eq!(
                    parameters.cast_ticks(),
                    cast[index],
                    "{id} rank {rank} cast"
                );
                assert_eq!(
                    parameters.recovery_ticks(),
                    acd[index],
                    "{id} rank {rank} ACD"
                );
                assert_eq!(parameters.cooldown_ticks(), 0, "{id} rank {rank} cooldown");
                assert_eq!(parameters.gcd_ticks(), 0, "{id} rank {rank} GCD");
                assert_eq!(parameters.range_m(), range, "{id} rank {rank} range");
                assert_eq!(
                    parameters.effect().duration_ticks(),
                    duration[index],
                    "{id} rank {rank} duration"
                );
            }
        }

        for (id, activation, target, dex_cast_reduction) in [
            (
                "mg_srecovery",
                SkillActivationKind::Passive,
                TargetRule::SelfOnly,
                false,
            ),
            (
                "mg_safetywall",
                SkillActivationKind::Active,
                TargetRule::GroundPosition,
                true,
            ),
            (
                "all_resurrection",
                SkillActivationKind::Active,
                TargetRule::FriendlyKnockedOut,
                true,
            ),
            (
                "pr_macemastery",
                SkillActivationKind::Passive,
                TargetRule::SelfOnly,
                false,
            ),
            (
                "pr_impositio",
                SkillActivationKind::Active,
                TargetRule::Friendly,
                false,
            ),
            (
                "pr_suffragium",
                SkillActivationKind::Active,
                TargetRule::Friendly,
                false,
            ),
            (
                "pr_aspersio",
                SkillActivationKind::Active,
                TargetRule::FriendlyOrUndeadHostile,
                false,
            ),
            (
                "pr_benedictio",
                SkillActivationKind::Active,
                TargetRule::GroundPosition,
                false,
            ),
            (
                "pr_sanctuary",
                SkillActivationKind::Active,
                TargetRule::GroundPosition,
                true,
            ),
            (
                "pr_slowpoison",
                SkillActivationKind::Active,
                TargetRule::Friendly,
                false,
            ),
            (
                "pr_strecovery",
                SkillActivationKind::Active,
                TargetRule::Friendly,
                false,
            ),
            (
                "pr_kyrie",
                SkillActivationKind::Active,
                TargetRule::Friendly,
                true,
            ),
            (
                "pr_magnificat",
                SkillActivationKind::Active,
                TargetRule::SelfOnly,
                true,
            ),
            (
                "pr_gloria",
                SkillActivationKind::Active,
                TargetRule::SelfOnly,
                false,
            ),
            (
                "pr_lexdivina",
                SkillActivationKind::Active,
                TargetRule::Hostile,
                false,
            ),
            (
                "pr_turnundead",
                SkillActivationKind::Active,
                TargetRule::Hostile,
                true,
            ),
            (
                "pr_lexaeterna",
                SkillActivationKind::Active,
                TargetRule::Hostile,
                false,
            ),
            (
                "pr_magnus",
                SkillActivationKind::Active,
                TargetRule::GroundPosition,
                true,
            ),
            (
                "pr_redemptio",
                SkillActivationKind::Active,
                TargetRule::SelfOnly,
                false,
            ),
        ] {
            let skill = content.skill(id).unwrap();
            assert_eq!(skill.activation(), activation, "{id} activation");
            assert_eq!(skill.target(), target, "{id} source target");
            assert_eq!(
                skill.dex_cast_reduction(),
                dex_cast_reduction,
                "{id} source DEX cast flag"
            );
        }

        for (skill_id, catalyst) in [
            ("mg_safetywall", "blue_gemstone"),
            ("all_resurrection", "blue_gemstone"),
            ("pr_aspersio", "holy_water"),
            ("pr_sanctuary", "blue_gemstone"),
            ("pr_magnus", "blue_gemstone"),
        ] {
            let costs = content.skill(skill_id).unwrap().item_costs();
            assert_eq!(costs.len(), 1, "{skill_id}");
            assert_eq!(costs[0].item_id(), catalyst, "{skill_id}");
            assert_eq!(costs[0].amount(), 1, "{skill_id}");
        }
        assert!(
            content
                .skill("pr_redemptio")
                .unwrap()
                .item_costs()
                .is_empty()
        );
        assert_eq!(
            content
                .skill("pr_redemptio")
                .unwrap()
                .catalog_area_radius_m(),
            Some(14)
        );
    }

    #[test]
    fn priest_tree_inherits_stable_acolyte_and_novice_ids_and_gates_rank_unlocks() {
        let content = ContentPack::embedded_demo().unwrap();
        let acolyte = content
            .skill_tree_for_job("healer", CharacterJob::Acolyte)
            .unwrap();
        let priest = content
            .skill_tree_for_job("healer", CharacterJob::Priest)
            .unwrap();
        assert_eq!(priest.inherits(), &[CharacterJob::Acolyte]);
        for inherited_id in [
            "acolyte_al_heal_rank_1",
            "acolyte_al_holywater_rank_1",
            "acolyte_al_holylight_rank_1",
            "novice_nv_basic_rank_1",
            "novice_nv_firstaid_rank_1",
            "novice_we_callbaby_rank_1",
        ] {
            assert!(
                acolyte.node(inherited_id).is_some(),
                "Acolyte lost {inherited_id}"
            );
            assert!(
                priest.node(inherited_id).is_some(),
                "Priest did not inherit {inherited_id}"
            );
        }
        assert!(acolyte.node("novice_nv_trickdead_rank_1").is_none());
        assert!(priest.node("novice_nv_trickdead_rank_1").is_none());
        assert!(acolyte.node("priest_pr_impositio_rank_1").is_none());
        for skill_id in [
            "al_dp",
            "al_demonbane",
            "al_ruwach",
            "al_pneuma",
            "al_teleport",
            "al_warp",
            "al_heal",
            "al_incagi",
            "al_decagi",
            "al_holywater",
            "al_crucis",
            "al_angelus",
            "al_blessing",
            "al_cure",
            "al_holylight",
        ] {
            assert!(content.skill(skill_id).is_some(), "Acolyte lost {skill_id}");
            let node_id = format!("acolyte_{skill_id}_rank_1");
            assert!(acolyte.node(&node_id).is_some(), "Acolyte lost {node_id}");
            assert!(
                priest.node(&node_id).is_some(),
                "Priest lost inherited {node_id}"
            );
        }
        assert_eq!(content.skill("al_holywater").unwrap().max_rank(), 1);
        assert_eq!(content.skill("al_heal").unwrap().max_rank(), 10);

        let rank_one = priest.node("priest_pr_impositio_rank_1").unwrap();
        let rank_two = priest.node("priest_pr_impositio_rank_2").unwrap();
        let dependent = priest.node("priest_pr_suffragium_rank_1").unwrap();
        assert_eq!(rank_one.point_cost(), 1);
        assert_eq!(rank_two.point_cost(), 1);
        assert_eq!(rank_two.skill_prerequisites()[0].skill_id(), "pr_impositio");
        assert_eq!(rank_two.skill_prerequisites()[0].rank(), 1);
        assert_eq!(
            dependent.skill_prerequisites()[0].skill_id(),
            "pr_impositio"
        );
        assert_eq!(dependent.skill_prerequisites()[0].rank(), 2);

        let expected_rank_one_prerequisites = [
            ("mg_srecovery", vec![]),
            (
                "mg_safetywall",
                vec![("pr_aspersio", 4), ("pr_sanctuary", 3)],
            ),
            (
                "all_resurrection",
                vec![("pr_strecovery", 1), ("mg_srecovery", 4)],
            ),
            ("pr_macemastery", vec![]),
            ("pr_impositio", vec![]),
            ("pr_suffragium", vec![("pr_impositio", 2)]),
            (
                "pr_aspersio",
                vec![("al_holywater", 1), ("pr_impositio", 3)],
            ),
            ("pr_benedictio", vec![("pr_gloria", 3), ("pr_aspersio", 5)]),
            ("pr_sanctuary", vec![("al_heal", 1)]),
            ("pr_slowpoison", vec![]),
            ("pr_strecovery", vec![]),
            ("pr_kyrie", vec![("al_angelus", 2)]),
            ("pr_magnificat", vec![]),
            ("pr_gloria", vec![("pr_kyrie", 4), ("pr_magnificat", 3)]),
            ("pr_lexdivina", vec![("al_ruwach", 1)]),
            (
                "pr_turnundead",
                vec![("all_resurrection", 1), ("pr_lexdivina", 3)],
            ),
            ("pr_lexaeterna", vec![("pr_lexdivina", 5)]),
            (
                "pr_magnus",
                vec![
                    ("mg_safetywall", 1),
                    ("pr_lexaeterna", 1),
                    ("pr_turnundead", 3),
                ],
            ),
        ];
        for (skill_id, expected) in expected_rank_one_prerequisites {
            let node = priest.node(&format!("priest_{skill_id}_rank_1")).unwrap();
            let actual: Vec<_> = node
                .skill_prerequisites()
                .iter()
                .map(|prerequisite| (prerequisite.skill_id(), prerequisite.rank()))
                .collect();
            assert_eq!(actual, expected, "{skill_id} source prerequisites");
        }
        for node in priest
            .nodes()
            .filter(|node| node.id().starts_with("priest_"))
        {
            if let SkillTreeGrant::Skill { skill_id, rank } = node.grant()
                && *rank > 1
            {
                assert_eq!(
                    node.skill_prerequisites()
                        .iter()
                        .map(|prerequisite| (prerequisite.skill_id(), prerequisite.rank()))
                        .collect::<Vec<_>>(),
                    vec![(skill_id.as_str(), *rank - 1)],
                    "{} must link to exactly the preceding rank",
                    node.id()
                );
            }
        }

        let magnus = priest.node("priest_pr_magnus_rank_1").unwrap();
        let magnus_prereqs: Vec<_> = magnus
            .skill_prerequisites()
            .iter()
            .map(|prerequisite| (prerequisite.skill_id(), prerequisite.rank()))
            .collect();
        assert_eq!(
            magnus_prereqs,
            vec![
                ("mg_safetywall", 1),
                ("pr_lexaeterna", 1),
                ("pr_turnundead", 3)
            ]
        );
        let redemptio = priest.node("priest_pr_redemptio_rank_1").unwrap();
        assert_eq!(redemptio.acquisition(), SkillTreeAcquisition::Quest);
        assert_eq!(redemptio.point_cost(), 0);
        assert!(
            matches!(redemptio.grant(), SkillTreeGrant::Skill { skill_id, rank: 1 } if skill_id == "pr_redemptio")
        );
        assert!(redemptio.description().contains("award path未実装"));
        assert_eq!(
            content.skill("al_holywater").unwrap().max_rank(),
            1,
            "Acolyte rank definitions must remain unchanged",
        );
    }
}
