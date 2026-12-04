use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{AutonomousSessionError, EntityId, WorldPosition};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum PartyOrder {
    Follow,
    Wait,
    Gather,
    Attack(EntityId),
    Retreat,
    Rest,
}

impl PartyOrder {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Follow => "follow",
            Self::Wait => "wait",
            Self::Gather => "gather",
            Self::Attack(_) => "attack",
            Self::Retreat => "retreat",
            Self::Rest => "rest",
        }
    }

    pub const fn target(self) -> Option<EntityId> {
        match self {
            Self::Attack(target) => Some(target),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum PartyHuntingMode {
    Camp,
    MoveWithPlayer,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum AutonomousHuntingState {
    Idle,
    Search,
    Pull,
    Fight,
    Recover,
    Return,
}

impl AutonomousHuntingState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Search => "search",
            Self::Pull => "pull",
            Self::Fight => "fight",
            Self::Recover => "recover",
            Self::Return => "return",
        }
    }
}

impl PartyHuntingMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Camp => "camp",
            Self::MoveWithPlayer => "move_with_player",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartyOrderError {
    NoConfiguredRoster,
    NoPlayer,
    RosterDuringCombat,
    InvalidTarget(EntityId),
    TargetNotInActiveCombat(EntityId),
    RestDuringCombat,
    UnknownPersonalityProfile(EntityId),
    CombatStart(AutonomousSessionError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CampRecoveryError {
    PracticeAccess,
    ActiveCombat,
    UnresolvedCast,
    NoConfiguredRoster,
    MissingSafeCamp,
    NoKnockedOutMember,
}

impl std::fmt::Display for CampRecoveryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PracticeAccess => formatter.write_str("練習fixtureではcamp救援を使えません"),
            Self::ActiveCombat => formatter.write_str("戦闘中はcamp救援を使えません"),
            Self::UnresolvedCast => formatter.write_str("未解決cast中はcamp救援を使えません"),
            Self::NoConfiguredRoster => formatter.write_str("party rosterが設定されていません"),
            Self::MissingSafeCamp => formatter.write_str("safe_campの位置が見つかりません"),
            Self::NoKnockedOutMember => {
                formatter.write_str("救援対象の戦闘不能party memberがいません")
            }
        }
    }
}

impl std::error::Error for CampRecoveryError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CampRecoverySummary {
    pub(crate) moved_members: u8,
    pub(crate) revived_members: u8,
    pub(crate) cleansed_statuses: u16,
}

impl CampRecoverySummary {
    pub const fn moved_members(self) -> u8 {
        self.moved_members
    }

    pub const fn revived_members(self) -> u8 {
        self.revived_members
    }

    pub const fn cleansed_statuses(self) -> u16 {
        self.cleansed_statuses
    }
}

impl std::fmt::Display for PartyOrderError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoConfiguredRoster => formatter.write_str("party rosterが設定されていません"),
            Self::NoPlayer => formatter.write_str("playerの位置を取得できません"),
            Self::RosterDuringCombat => formatter.write_str("戦闘中はparty rosterを変更できません"),
            Self::InvalidTarget(target) => write!(
                formatter,
                "攻撃対象 {} は生存中の敵ではありません",
                target.as_u64()
            ),
            Self::TargetNotInActiveCombat(target) => write!(
                formatter,
                "攻撃対象 {} は現在の戦闘sessionにいません",
                target.as_u64()
            ),
            Self::RestDuringCombat => formatter.write_str("戦闘中は休憩できません"),
            Self::UnknownPersonalityProfile(actor) => write!(
                formatter,
                "NPC {} が不明な個性profileを参照しています",
                actor.as_u64()
            ),
            Self::CombatStart(error) => write!(formatter, "攻撃指示を開始できません: {error}"),
        }
    }
}

impl std::error::Error for PartyOrderError {}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct PartyState {
    order: PartyOrder,
    hunting_mode: PartyHuntingMode,
    camp_anchor: Option<WorldPosition>,
    hp_remainders: BTreeMap<EntityId, u32>,
    mp_remainders: BTreeMap<EntityId, u32>,
    autonomous_hunting_enabled: bool,
    autonomous_hunting_state: AutonomousHuntingState,
    autonomous_hunting_target: Option<EntityId>,
    autonomous_hunting_reason: String,
    next_hunt_search_tick: u64,
    last_hunt_report_end_tick: u64,
}

impl Default for PartyState {
    fn default() -> Self {
        Self {
            order: PartyOrder::Follow,
            hunting_mode: PartyHuntingMode::MoveWithPlayer,
            camp_anchor: None,
            hp_remainders: BTreeMap::new(),
            mp_remainders: BTreeMap::new(),
            autonomous_hunting_enabled: false,
            autonomous_hunting_state: AutonomousHuntingState::Idle,
            autonomous_hunting_target: None,
            autonomous_hunting_reason: "自律狩り停止中".to_owned(),
            next_hunt_search_tick: 0,
            last_hunt_report_end_tick: 0,
        }
    }
}

impl PartyState {
    pub const fn order(&self) -> PartyOrder {
        self.order
    }

    pub const fn hunting_mode(&self) -> PartyHuntingMode {
        self.hunting_mode
    }

    pub const fn camp_anchor(&self) -> Option<WorldPosition> {
        self.camp_anchor
    }

    pub const fn autonomous_hunting_enabled(&self) -> bool {
        self.autonomous_hunting_enabled
    }

    pub const fn autonomous_hunting_state(&self) -> AutonomousHuntingState {
        self.autonomous_hunting_state
    }

    pub const fn autonomous_hunting_target(&self) -> Option<EntityId> {
        self.autonomous_hunting_target
    }

    pub fn autonomous_hunting_reason(&self) -> &str {
        &self.autonomous_hunting_reason
    }

    pub const fn next_hunt_search_tick(&self) -> u64 {
        self.next_hunt_search_tick
    }

    pub const fn last_hunt_report_end_tick(&self) -> u64 {
        self.last_hunt_report_end_tick
    }

    pub fn set_autonomous_hunting(
        &mut self,
        enabled: bool,
        state: AutonomousHuntingState,
        reason: &str,
        next_search_tick: u64,
    ) {
        self.autonomous_hunting_enabled = enabled;
        self.autonomous_hunting_state = state;
        self.autonomous_hunting_reason = reason.to_owned();
        self.autonomous_hunting_target = None;
        self.next_hunt_search_tick = next_search_tick;
    }

    pub fn set_hunting_progress(
        &mut self,
        state: AutonomousHuntingState,
        target: Option<EntityId>,
        reason: &str,
        next_search_tick: u64,
    ) {
        self.autonomous_hunting_state = state;
        self.autonomous_hunting_target = target;
        self.autonomous_hunting_reason = reason.to_owned();
        self.next_hunt_search_tick = next_search_tick;
    }

    pub fn note_hunt_report(&mut self, ended_at_tick: u64) {
        self.last_hunt_report_end_tick = ended_at_tick;
    }

    pub fn set_order(&mut self, order: PartyOrder) {
        self.order = order;
        if order != PartyOrder::Rest {
            self.hp_remainders.clear();
            self.mp_remainders.clear();
        }
    }

    pub fn set_hunting_mode(&mut self, mode: PartyHuntingMode, camp_anchor: Option<WorldPosition>) {
        self.hunting_mode = mode;
        self.camp_anchor = if mode == PartyHuntingMode::Camp {
            camp_anchor
        } else {
            None
        };
    }

    pub fn rest_tick(&mut self, actor: EntityId, maximum_hp: u32, maximum_mp: u32) -> (u32, u32) {
        let hp_numerator = self
            .hp_remainders
            .entry(actor)
            .or_default()
            .saturating_add(maximum_hp.saturating_mul(3));
        let mp_numerator = self
            .mp_remainders
            .entry(actor)
            .or_default()
            .saturating_add(maximum_mp.saturating_mul(5));
        let hp_amount = hp_numerator / 2000;
        let mp_amount = mp_numerator / 2000;
        self.hp_remainders.insert(actor, hp_numerator % 2000);
        self.mp_remainders.insert(actor, mp_numerator % 2000);
        (hp_amount, mp_amount)
    }

    pub fn discard_rest_remainders(&mut self, actor: EntityId) {
        self.hp_remainders.remove(&actor);
        self.mp_remainders.remove(&actor);
    }
}
