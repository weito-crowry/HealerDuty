use std::collections::BTreeSet;
use std::fmt;

use serde::de::{Error as DeError, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

use crate::{CharacterId, ContentPack, EntityId, Faction, FieldActorKind, ProgressionRole};

use super::Simulation;
mod legacy_progression;

const SAVE_SCHEMA_VERSION: u32 = 7;
const PRE_WORLD_TRANSFER_SCHEMA_VERSION: u32 = 6;
const LEGACY_SAVE_SCHEMA_VERSION: u32 = 1;
const MND_SAVE_SCHEMA_VERSION: u32 = 2;
const SIX_STAT_SAVE_SCHEMA_VERSION: u32 = 3;
pub const MAX_SAVE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaveValidationError {
    InvalidWorld,
    InvalidActor,
    InvalidProgression,
    InvalidCharacterIds,
    InvalidFieldState,
    InvalidGroundState,
    InvalidBossState,
    InvalidStatus,
    InvalidThreat,
    InvalidParty,
    InvalidSequence,
    UnfinalizedReport,
}

impl fmt::Display for SaveValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidWorld => "worldの状態が整合しません",
            Self::InvalidActor => "actorが不正なentityを参照しています",
            Self::InvalidProgression => "キャラクター成長データが整合しません",
            Self::InvalidCharacterIds => "永続CharacterIdが整合しません",
            Self::InvalidFieldState => "field spawn状態が整合しません",
            Self::InvalidGroundState => "ground unit状態が整合しません",
            Self::InvalidBossState => "boss状態が整合しません",
            Self::InvalidStatus => "状態効果データが整合しません",
            Self::InvalidThreat => "敵意データが整合しません",
            Self::InvalidParty => "party状態が整合しません",
            Self::InvalidSequence => "次のID採番値が整合しません",
            Self::UnfinalizedReport => "戦闘報酬の確定処理が完了していません",
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SaveError {
    InvalidJson,
    DuplicateJsonKey,
    SnapshotTooLarge,
    UnsupportedSchemaVersion(u32),
    LegacyProgressionBaselineUnavailable,
    UnversionedContent,
    ContentVersionMismatch,
    MapMismatch,
    PracticeAccess,
    ActiveCombat,
    UnresolvedCast,
    InvalidMapId,
    SerializationFailure,
    InvalidSnapshot(SaveValidationError),
}

impl fmt::Display for SaveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJson => formatter.write_str("セーブデータを読み取れません"),
            Self::DuplicateJsonKey => formatter.write_str("セーブデータに重複キーがあります"),
            Self::SnapshotTooLarge => {
                formatter.write_str("セーブデータのサイズが上限を超えています")
            }
            Self::UnsupportedSchemaVersion(version) => {
                write!(formatter, "未対応のセーブ形式です (version {version})")
            }
            Self::LegacyProgressionBaselineUnavailable => {
                formatter.write_str("旧セーブの基準能力値を復元できず、MND配分分を返還できません")
            }
            Self::UnversionedContent => {
                formatter.write_str("現在のcontentに互換versionがありません")
            }
            Self::ContentVersionMismatch => {
                formatter.write_str("セーブデータと現在のcontent versionが一致しません")
            }
            Self::MapMismatch => {
                formatter.write_str("セーブデータのfieldが現在のfieldと異なります")
            }
            Self::PracticeAccess => formatter.write_str("practice状態は通常セーブへ保存できません"),
            Self::ActiveCombat => formatter.write_str("戦闘中はセーブ・ロードできません"),
            Self::UnresolvedCast => formatter.write_str("未解決のcastがあるため保存できません"),
            Self::InvalidMapId => formatter.write_str("field IDが不正です"),
            Self::SerializationFailure => formatter.write_str("セーブデータを作成できません"),
            Self::InvalidSnapshot(reason) => {
                write!(formatter, "セーブデータの状態が不正です: {reason}")
            }
        }
    }
}

impl std::error::Error for SaveError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CharacterIdError {
    UnknownActor,
    NotPersistentCharacter,
    AlreadyAssigned,
    Exhausted,
}

impl fmt::Display for CharacterIdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::UnknownActor => "actorが存在しません",
            Self::NotPersistentCharacter => {
                "playerまたは味方NPC以外にはCharacterIdを割り当てられません"
            }
            Self::AlreadyAssigned => "actorにはすでにCharacterIdがあります",
            Self::Exhausted => "CharacterIdを採番できません",
        })
    }
}

impl std::error::Error for CharacterIdError {}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SaveEnvelope {
    schema_version: u32,
    content_version: String,
    map_id: String,
    saved_tick: u64,
    simulation: Simulation,
}

impl Simulation {
    /// Assigns the next stable character ID to a registered player or party member.
    pub fn allocate_character_id(
        &mut self,
        actor: EntityId,
    ) -> Result<CharacterId, CharacterIdError> {
        let entity = self
            .world
            .entity(actor)
            .ok_or(CharacterIdError::UnknownActor)?;
        let kind = self
            .field_actors
            .get(&actor)
            .map(|registration| registration.identity().kind());
        if entity.faction() != Faction::Ally
            || !matches!(
                kind,
                Some(FieldActorKind::Player | FieldActorKind::PartyMember)
            )
            || !self.progression.contains_key(&actor)
        {
            return Err(CharacterIdError::NotPersistentCharacter);
        }
        if self.character_ids.contains_key(&actor) {
            return Err(CharacterIdError::AlreadyAssigned);
        }
        let raw_id = self.next_character_id.ok_or(CharacterIdError::Exhausted)?;
        if raw_id == 0 {
            return Err(CharacterIdError::Exhausted);
        }
        let next_id = raw_id.checked_add(1);
        let id = CharacterId::from_raw(raw_id);
        self.character_ids.insert(actor, id);
        self.next_character_id = next_id;
        Ok(id)
    }

    pub fn character_id(&self, actor: EntityId) -> Option<CharacterId> {
        self.character_ids.get(&actor).copied()
    }

    /// Returns stable player and party member IDs in CharacterId order.
    pub fn persistent_characters(&self) -> Vec<(CharacterId, EntityId)> {
        let mut characters: Vec<_> = self
            .character_ids
            .iter()
            .map(|(&actor, &character_id)| (character_id, actor))
            .collect();
        characters.sort_unstable_by_key(|(character_id, _)| *character_id);
        characters
    }

    pub fn save_json(&self, content: &ContentPack, map_id: &str) -> Result<String, SaveError> {
        if map_id.trim().is_empty() {
            return Err(SaveError::InvalidMapId);
        }
        if self.practice_access {
            return Err(SaveError::PracticeAccess);
        }
        if self.combat_session.rosters().is_some() {
            return Err(SaveError::ActiveCombat);
        }
        if self.combatants.values().any(|state| state.cast.is_some()) {
            return Err(SaveError::UnresolvedCast);
        }
        if content.content_version().is_empty() {
            return Err(SaveError::UnversionedContent);
        }
        let mut snapshot = self.clone();
        if snapshot.world_transfer.current_map_id().is_none() {
            let save_point = snapshot
                .field_actors
                .iter()
                .find(|(_, registration)| registration.identity().kind() == FieldActorKind::Player)
                .and_then(|(actor, _)| snapshot.world.entity(*actor))
                .map_or(crate::WorldPosition::ZERO, |player| player.position());
            snapshot
                .world_transfer
                .migrate_legacy_map(map_id.to_owned(), save_point);
        }
        if snapshot.world_transfer.current_map_id() != Some(map_id) {
            return Err(SaveError::MapMismatch);
        }
        snapshot.validate_save_state(content)?;
        let envelope = SaveEnvelope {
            schema_version: SAVE_SCHEMA_VERSION,
            content_version: content.content_version().to_owned(),
            map_id: map_id.to_owned(),
            saved_tick: self.tick,
            simulation: snapshot,
        };
        let json = serde_json::to_string(&envelope).map_err(|_| SaveError::SerializationFailure)?;
        if json.len() > MAX_SAVE_BYTES {
            return Err(SaveError::SnapshotTooLarge);
        }
        Ok(json)
    }

    pub fn from_save_json(
        content: &ContentPack,
        map_id: &str,
        json: &str,
    ) -> Result<Self, SaveError> {
        if json.len() > MAX_SAVE_BYTES {
            return Err(SaveError::SnapshotTooLarge);
        }
        if content.content_version().is_empty() {
            return Err(SaveError::UnversionedContent);
        }
        let mut value = serde_json::from_str::<UniqueJsonValue>(json)
            .map_err(|error| {
                if error.to_string().contains("duplicate JSON object key") {
                    SaveError::DuplicateJsonKey
                } else {
                    SaveError::InvalidJson
                }
            })?
            .0;
        let version = value
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or(SaveError::InvalidJson)?;
        let needs_mnd_migration = matches!(
            version,
            LEGACY_SAVE_SCHEMA_VERSION | MND_SAVE_SCHEMA_VERSION
        );
        let needs_stat_migration = needs_mnd_migration || version == SIX_STAT_SAVE_SCHEMA_VERSION;
        let needs_progression_migration = needs_stat_migration || version == 4;
        let needs_skill_migration = (1..PRE_WORLD_TRANSFER_SCHEMA_VERSION).contains(&version);
        let saved_content_version = value
            .get("content_version")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .ok_or(SaveError::InvalidJson)?;
        // Apply identity migration after each schema's own historical migrations. The mapper
        // leaves records already using current IDs untouched, which also keeps old regression
        // fixtures that were serialized from newer content valid.
        let needs_demo_v3_skill_id_migration = (content.content_version() == "demo-v4"
            && (version < PRE_WORLD_TRANSFER_SCHEMA_VERSION
                && matches!(
                    saved_content_version.as_str(),
                    "demo-v1" | "demo-v2" | "demo-v3"
                )
                || version == PRE_WORLD_TRANSFER_SCHEMA_VERSION
                    && saved_content_version == "demo-v3"))
            || (matches!(content.content_version(), "demo-v5" | "demo-v6")
                && saved_content_version == "demo-v3");
        if version == LEGACY_SAVE_SCHEMA_VERSION {
            let simulation = value
                .get_mut("simulation")
                .and_then(serde_json::Value::as_object_mut)
                .ok_or(SaveError::InvalidJson)?;
            simulation.insert(
                "campaign_id".to_owned(),
                serde_json::Value::String(legacy_campaign_id(json)),
            );
        } else if version != SAVE_SCHEMA_VERSION
            && version != PRE_WORLD_TRANSFER_SCHEMA_VERSION
            && !needs_progression_migration
            && !needs_skill_migration
        {
            return Err(SaveError::UnsupportedSchemaVersion(version));
        }
        if version < PRE_WORLD_TRANSFER_SCHEMA_VERSION {
            migrate_legacy_content_version(&mut value, content.content_version())?;
        } else if saved_content_version != content.content_version() {
            if (saved_content_version == "demo-v3" && content.content_version() == "demo-v4")
                || (matches!(saved_content_version.as_str(), "demo-v3" | "demo-v4")
                    && content.content_version() == "demo-v5")
                || (matches!(
                    saved_content_version.as_str(),
                    "demo-v3" | "demo-v4" | "demo-v5"
                ) && content.content_version() == "demo-v6")
            {
                migrate_legacy_content_version(&mut value, content.content_version())?;
            } else {
                return Err(SaveError::ContentVersionMismatch);
            }
        }
        if needs_mnd_migration {
            migrate_legacy_progression(&mut value)?;
        }
        if needs_progression_migration {
            migrate_legacy_content_version(&mut value, content.content_version())?;
            legacy_progression::migrate(&mut value, content)?;
        }
        if needs_skill_migration {
            migrate_legacy_skill_progression(&mut value, content)?;
        }
        if needs_demo_v3_skill_id_migration {
            migrate_legacy_demo_skill_ids(&mut value)?;
        }
        let simulation_value = value.get("simulation").ok_or(SaveError::InvalidJson)?;
        if simulation_value
            .get("combat_session")
            .and_then(|session| session.get("active"))
            .is_some_and(|active| !active.is_null())
        {
            return Err(SaveError::ActiveCombat);
        }
        if simulation_value
            .get("combatants")
            .and_then(serde_json::Value::as_object)
            .is_some_and(|combatants| {
                combatants
                    .values()
                    .any(|state| state.get("cast").is_some_and(|cast| !cast.is_null()))
            })
        {
            return Err(SaveError::UnresolvedCast);
        }
        let envelope: SaveEnvelope =
            serde_json::from_value(value).map_err(|_| SaveError::InvalidJson)?;
        if envelope.content_version != content.content_version() {
            return Err(SaveError::ContentVersionMismatch);
        }
        if envelope.map_id != map_id {
            return Err(SaveError::MapMismatch);
        }
        if envelope.simulation.tick != envelope.saved_tick {
            return Err(SaveError::InvalidSnapshot(
                SaveValidationError::InvalidWorld,
            ));
        }
        let mut simulation = envelope.simulation;
        if version < SAVE_SCHEMA_VERSION {
            let save_point = simulation
                .field_actors
                .iter()
                .find(|(_, registration)| registration.identity().kind() == FieldActorKind::Player)
                .and_then(|(actor, _)| simulation.world.entity(*actor))
                .map_or(crate::WorldPosition::ZERO, |player| player.position());
            simulation
                .world_transfer
                .migrate_legacy_map(envelope.map_id.clone(), save_point);
        } else if simulation.world_transfer.current_map_id() != Some(envelope.map_id.as_str()) {
            return Err(SaveError::MapMismatch);
        }
        if simulation.combat_session.rosters().is_some() {
            return Err(SaveError::ActiveCombat);
        }
        if simulation
            .combatants
            .values()
            .any(|state| state.cast.is_some())
        {
            return Err(SaveError::UnresolvedCast);
        }
        for (region_id, runtime) in &mut simulation.field_spawns {
            let Some(region) = content.spawn_region(region_id) else {
                return Err(SaveError::InvalidSnapshot(
                    SaveValidationError::InvalidFieldState,
                ));
            };
            if !runtime.restore_content_config(region) {
                return Err(SaveError::InvalidSnapshot(
                    SaveValidationError::InvalidFieldState,
                ));
            }
        }
        if needs_stat_migration {
            for record in simulation.progression.values_mut() {
                content
                    .progression()
                    .and_then(|rules| record.migrate_classic_stat_budget(rules))
                    .ok_or(SaveError::InvalidSnapshot(
                        SaveValidationError::InvalidProgression,
                    ))?;
            }
            simulation.rebuild_derived_state(content);
        }
        simulation.validate_save_state(content)?;
        if !needs_stat_migration {
            simulation.rebuild_derived_state(content);
        }
        Ok(simulation)
    }

    /// Replaces this simulation only after the entire candidate has decoded and validated.
    pub fn load_save_json(
        &mut self,
        content: &ContentPack,
        map_id: &str,
        json: &str,
    ) -> Result<(), SaveError> {
        if self.practice_access {
            return Err(SaveError::PracticeAccess);
        }
        if self.combat_session.rosters().is_some() {
            return Err(SaveError::ActiveCombat);
        }
        if self.combatants.values().any(|state| state.cast.is_some()) {
            return Err(SaveError::UnresolvedCast);
        }
        let candidate = Self::from_save_json(content, map_id, json)?;
        *self = candidate;
        Ok(())
    }

    fn validate_save_state(&self, content: &ContentPack) -> Result<(), SaveError> {
        let invalid = |reason| SaveError::InvalidSnapshot(reason);
        if !self.world.save_state_is_valid() {
            return Err(invalid(SaveValidationError::InvalidWorld));
        }
        if self
            .world_transfer
            .current_map_id()
            .is_none_or(str::is_empty)
            || self
                .world_transfer
                .save_point()
                .is_some_and(|point| !self.world_transfer.destination_matches_map(&point))
        {
            return Err(invalid(SaveValidationError::InvalidWorld));
        }
        if self
            .world_transfer
            .warp_memos()
            .iter()
            .any(|(actor, points)| {
                !self.character_ids.contains_key(actor)
                    || points.len() > 3
                    || points.iter().any(|point| {
                        point.map_id().is_empty()
                            || point.map_id().len() > 64
                            || !point.map_id().bytes().all(|byte| {
                                byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
                            })
                            || !point.position().is_finite()
                    })
                    || points.iter().enumerate().any(|(index, point)| {
                        points[..index]
                            .iter()
                            .any(|previous| previous.map_id() == point.map_id())
                    })
            })
        {
            return Err(invalid(SaveValidationError::InvalidWorld));
        }
        if self.practice_access {
            return Err(SaveError::PracticeAccess);
        }
        if self.combat_session.rosters().is_some() {
            return Err(SaveError::ActiveCombat);
        }
        if self
            .combatants
            .keys()
            .any(|actor| self.world.entity(*actor).is_none())
        {
            return Err(invalid(SaveValidationError::InvalidActor));
        }
        if self.field_actors.iter().any(|(actor, registration)| {
            let Some(entity) = self.world.entity(*actor) else {
                return true;
            };
            match registration.identity().kind() {
                FieldActorKind::Player | FieldActorKind::PartyMember => {
                    entity.faction() != Faction::Ally
                        || progression_role_for_kind(
                            registration.identity().kind(),
                            registration
                                .assignment()
                                .map(|assignment| assignment.role()),
                        )
                        .is_none_or(|role| {
                            !content
                                .progression()
                                .is_some_and(|rules| rules.class_for_role(role).is_some())
                        })
                }
                FieldActorKind::Monster | FieldActorKind::TrainingFixture => {
                    registration.identity().kind() == FieldActorKind::TrainingFixture
                        || entity.faction() != Faction::Enemy
                        || content
                            .monster(registration.identity().definition_id())
                            .is_none()
                }
            }
        }) {
            return Err(invalid(SaveValidationError::InvalidActor));
        }
        if self.progression.len() != self.character_ids.len()
            || self.progression.keys().any(|actor| {
                !self.character_ids.contains_key(actor)
                    || self.field_actors.get(actor).is_none_or(|registration| {
                        !matches!(
                            registration.identity().kind(),
                            FieldActorKind::Player | FieldActorKind::PartyMember
                        )
                    })
            })
        {
            return Err(invalid(SaveValidationError::InvalidCharacterIds));
        }
        let mut seen_character_ids = BTreeSet::new();
        let mut maximum_character_id = 0;
        for (&actor, &character_id) in &self.character_ids {
            let value = character_id.as_u64();
            if value == 0
                || self.world.entity(actor).is_none()
                || !self.progression.contains_key(&actor)
                || !seen_character_ids.insert(character_id)
            {
                return Err(invalid(SaveValidationError::InvalidCharacterIds));
            }
            maximum_character_id = maximum_character_id.max(value);
        }
        // Phase 8's current Godot scene has one fixed starter party. Optional recruited NPCs
        // belong to a later world/party model and must not make this adapter contract implicit.
        let mut starter_roles = [false; 4];
        let mut starter_party_members = BTreeSet::new();
        for actor in self.character_ids.keys() {
            let Some(registration) = self.field_actors.get(actor) else {
                return Err(invalid(SaveValidationError::InvalidParty));
            };
            let Some(role) = progression_role_for_kind(
                registration.identity().kind(),
                registration
                    .assignment()
                    .map(|assignment| assignment.role()),
            ) else {
                return Err(invalid(SaveValidationError::InvalidParty));
            };
            let role_index = match role {
                ProgressionRole::Player => 0,
                ProgressionRole::Tank => 1,
                ProgressionRole::Melee => 2,
                ProgressionRole::Mage => 3,
            };
            if starter_roles[role_index] {
                return Err(invalid(SaveValidationError::InvalidParty));
            }
            starter_roles[role_index] = true;
            if role != ProgressionRole::Player {
                starter_party_members.insert(*actor);
            }
        }
        if self.character_ids.len() != 4
            || starter_roles != [true; 4]
            || starter_party_members != self.party_roster
            || self.party_roster.len() != 3
        {
            return Err(invalid(SaveValidationError::InvalidParty));
        }
        if self
            .next_character_id
            .is_some_and(|next| next == 0 || next <= maximum_character_id)
            || (self.next_character_id.is_none() && maximum_character_id != u64::MAX)
        {
            return Err(invalid(SaveValidationError::InvalidSequence));
        }
        for (actor, record) in &self.progression {
            let Some(registration) = self.field_actors.get(actor) else {
                return Err(invalid(SaveValidationError::InvalidProgression));
            };
            let Some(role) = progression_role_for_kind(
                registration.identity().kind(),
                registration
                    .assignment()
                    .map(|assignment| assignment.role()),
            ) else {
                return Err(invalid(SaveValidationError::InvalidProgression));
            };
            if record.role() != role
                || !record.save_state_is_valid(content)
                || content
                    .progression()
                    .and_then(|rules| rules.class_for_role(role))
                    .is_none_or(|class| class.id() != record.class_id())
            {
                return Err(invalid(SaveValidationError::InvalidProgression));
            }
            let Some(bonuses) = record.computed_equipment_bonuses(content) else {
                return Err(invalid(SaveValidationError::InvalidProgression));
            };
            let mut derived = record.clone();
            derived.set_equipment_stat_bonuses(bonuses);
            let Some(entity) = self.world.entity(*actor) else {
                return Err(invalid(SaveValidationError::InvalidProgression));
            };
            let Some(rules) = content.progression() else {
                return Err(invalid(SaveValidationError::InvalidProgression));
            };
            let status_bonuses = self.statuses.stat_bonuses(*actor);
            if entity.current_hp() > derived.maximum_hp_with_status_bonus(rules, status_bonuses)
                || entity.mana().current_mp()
                    > derived.maximum_mp_with_status_bonus(rules, status_bonuses)
            {
                return Err(invalid(SaveValidationError::InvalidProgression));
            }
        }
        let mut field_monsters = BTreeSet::new();
        for (region_id, runtime) in &self.field_spawns {
            let Some(region) = content.spawn_region(region_id) else {
                return Err(invalid(SaveValidationError::InvalidFieldState));
            };
            if !runtime.save_state_matches_content(region)
                || runtime.active.len() > usize::from(region.maximum_count())
                || runtime.active.iter().any(|(actor, active)| {
                    !field_monsters.insert(*actor)
                        || active.knocked_out_at.is_some_and(|tick| tick > self.tick)
                        || self.world.entity(*actor).is_none_or(|entity| {
                            entity.faction() != Faction::Enemy
                                || (active.knocked_out_at.is_some() && entity.is_alive())
                        })
                        || self.field_actors.get(actor).is_none_or(|registration| {
                            registration.identity().kind() != FieldActorKind::Monster
                                || registration.identity().definition_id() != active.monster_id
                                || content.monster(&active.monster_id).is_none()
                        })
                })
            {
                return Err(invalid(SaveValidationError::InvalidFieldState));
            }
        }
        for (id, runtime) in &self.boss_encounters {
            let Some(definition) = content.boss_encounter(id) else {
                return Err(invalid(SaveValidationError::InvalidBossState));
            };
            if !runtime.save_state_is_valid(definition, &self.world, &self.field_actors) {
                return Err(invalid(SaveValidationError::InvalidBossState));
            }
        }
        if !self
            .statuses
            .save_state_is_valid(&self.world, self.tick, content)
        {
            return Err(invalid(SaveValidationError::InvalidStatus));
        }
        if self.ground_units.iter().any(|(id, unit)| {
            id != &unit.id()
                || !unit.position().is_finite()
                || unit.expires_at_tick() <= self.tick
                || self
                    .world
                    .entity(unit.owner())
                    .is_none_or(|owner| owner.faction() != unit.owner_faction())
                || content
                    .skill(unit.skill_id())
                    .and_then(|skill| skill.ground_unit())
                    .is_none_or(|definition| definition.layout() != unit.layout())
                || unit.warp_portal().is_some_and(|portal| {
                    unit.skill_id() != "al_warp"
                        || !(1..=4).contains(&portal.skill_rank())
                        || portal.destination().map_id()
                            != self.world_transfer.current_map_id().unwrap_or_default()
                        || portal.destination().map_id().is_empty()
                        || !portal.destination().position().is_finite()
                        || portal.opens_at_tick() >= unit.expires_at_tick()
                        || portal.remaining_entries() == 0
                        || portal.remaining_entries() > portal.skill_rank().saturating_add(6)
                        || portal.entered_actors().iter().any(|actor| {
                            !self.field_actors.get(actor).is_some_and(|registration| {
                                matches!(
                                    registration.identity().kind(),
                                    FieldActorKind::Player | FieldActorKind::PartyMember
                                )
                            })
                        })
                })
        }) {
            return Err(invalid(SaveValidationError::InvalidGroundState));
        }
        let maximum_ground_unit_id = self
            .ground_units
            .keys()
            .map(|id| id.as_u64())
            .max()
            .unwrap_or(0);
        if self
            .next_ground_unit_id
            .is_some_and(|next| next == 0 || next <= maximum_ground_unit_id)
            || (self.next_ground_unit_id.is_none() && maximum_ground_unit_id != u64::MAX)
        {
            return Err(invalid(SaveValidationError::InvalidSequence));
        }
        if !self.threats.save_state_is_valid(&self.world)
            || self.threat_targets.iter().any(|(actor, target)| {
                self.world.entity(*actor).is_none() || self.world.entity(*target).is_none()
            })
        {
            return Err(invalid(SaveValidationError::InvalidThreat));
        }
        if self.npc_actors.iter().any(|(actor, runtime)| {
            let Some(registration) = self.field_actors.get(actor) else {
                return true;
            };
            let Some(assignment) = registration.assignment() else {
                return true;
            };
            let Some(role) = content.npc_role(assignment.role()) else {
                return true;
            };
            let profile_id = assignment
                .personality_profile_id()
                .unwrap_or(role.personality_profile_id());
            self.world.entity(*actor).is_none()
                || runtime.assignment.actor() != *actor
                || &runtime.assignment != assignment
                || content.npc_personality_profile(profile_id) != Some(&runtime.personality)
                || runtime.preferred_range_m != role.preferred_range_m()
                || runtime
                    .focus_target
                    .is_some_and(|target| self.world.entity(target).is_none())
                || runtime
                    .assignment
                    .follow_target()
                    .is_some_and(|target| self.world.entity(target).is_none())
        }) || self.party_roster.iter().any(|actor| {
            self.world.entity(*actor).is_none()
                || self.field_actors.get(actor).is_none_or(|registration| {
                    registration.identity().kind() != FieldActorKind::PartyMember
                })
        }) || self.field_actors.iter().any(|(actor, registration)| {
            registration.assignment().is_some_and(|assignment| {
                assignment.actor() != *actor
                    || assignment
                        .follow_target()
                        .is_some_and(|target| self.world.entity(target).is_none())
            })
        }) || self
            .facings
            .iter()
            .any(|(actor, facing)| self.world.entity(*actor).is_none() || !facing.is_finite())
        {
            return Err(invalid(SaveValidationError::InvalidActor));
        }
        if self
            .party_state
            .autonomous_hunting_target()
            .is_some_and(|target| self.world.entity(target).is_none())
            || self
                .party_state
                .order()
                .target()
                .is_some_and(|target| self.world.entity(target).is_none())
            || self
                .party_state
                .camp_anchor()
                .is_some_and(|position| !position.is_finite())
        {
            return Err(invalid(SaveValidationError::InvalidParty));
        }
        let mut equipment_instance_ids = BTreeSet::new();
        if self.progression.values().any(|record| {
            record
                .equipment_instances()
                .any(|instance| !equipment_instance_ids.insert(instance.instance_id()))
        }) {
            return Err(invalid(SaveValidationError::InvalidProgression));
        }
        let maximum_instance_id = equipment_instance_ids.iter().copied().max().unwrap_or(0);
        if self
            .next_item_instance_id
            .is_some_and(|next| next == 0 || next <= maximum_instance_id)
            || (self.next_item_instance_id.is_none() && maximum_instance_id != u64::MAX)
        {
            return Err(invalid(SaveValidationError::InvalidSequence));
        }
        if self
            .combat_session
            .report()
            .is_some_and(|report| !report.rewards_finalized())
        {
            return Err(invalid(SaveValidationError::UnfinalizedReport));
        }
        if !self
            .combat_session
            .save_state_is_valid(self.tick, self.next_reward_session_id)
        {
            return Err(invalid(SaveValidationError::InvalidSequence));
        }
        Ok(())
    }

    fn rebuild_derived_state(&mut self, content: &ContentPack) {
        self.progression_rules = content.progression().cloned();
        self.statuses.restore_stat_bonus_cache(content);
        self.perception_settings.clear();
        for entity in self.world.entities() {
            let mut settings = crate::PerceptionSettings::default();
            if self
                .field_actors
                .get(&entity.id())
                .is_some_and(|registration| {
                    registration.identity().kind() == FieldActorKind::Monster
                })
            {
                settings = settings.with_tier(
                    crate::PerceptionAxis::Statuses,
                    crate::ObservationTier::Precise,
                );
            }
            self.perception_settings.insert(entity.id(), settings);
        }
        let actors: Vec<_> = self.progression.keys().copied().collect();
        for actor in actors {
            if let Some(record) = self.progression.get_mut(&actor)
                && let Some(bonuses) = record.computed_equipment_bonuses(content)
            {
                record.set_equipment_stat_bonuses(bonuses);
            }
            self.refresh_effective_resources(content, actor);
            self.refresh_learned_perception(content, actor);
        }
        for runtime in self.npc_actors.values_mut() {
            runtime.telegraph_awareness.clear();
            runtime.last_target_los_target = None;
            runtime.last_target_los = None;
            runtime.action = super::empty_action(
                &runtime.assignment,
                crate::NpcAiState::Idle,
                "ロード後にadapter情報を待機",
            );
        }
        for runtime in self.field_spawns.values_mut() {
            runtime.clear_adapter_candidates();
        }
        for runtime in self.boss_encounters.values_mut() {
            runtime.clear_adapter_candidates();
        }
        self.pending_combat_events.clear();
        self.field_lifecycle_events.clear();
    }
}

fn migrate_legacy_progression(value: &mut serde_json::Value) -> Result<(), SaveError> {
    let records = value
        .get_mut("simulation")
        .and_then(serde_json::Value::as_object_mut)
        .and_then(|simulation| simulation.get_mut("progression"))
        .and_then(serde_json::Value::as_object_mut)
        .ok_or(SaveError::InvalidJson)?;

    for record in records.values_mut() {
        let current_mind = record
            .get("base_stats")
            .and_then(|stats| stats.get("mind"))
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u16::try_from(value).ok())
            .ok_or(SaveError::InvalidJson)?;
        let baseline_mind = record
            .get("baseline_stats")
            .and_then(serde_json::Value::as_object)
            .and_then(|stats| stats.get("mind"))
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u16::try_from(value).ok())
            .ok_or(SaveError::LegacyProgressionBaselineUnavailable)?;
        let legacy_mind_allocation =
            current_mind
                .checked_sub(baseline_mind)
                .ok_or(SaveError::InvalidSnapshot(
                    SaveValidationError::InvalidProgression,
                ))?;
        let unspent = record
            .get("unspent_stat_points")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or(SaveError::InvalidJson)?;
        // In schema v1/v2, each allocated stat point cost exactly one point.
        let refunded = unspent
            .checked_add(u32::from(legacy_mind_allocation))
            .ok_or(SaveError::InvalidSnapshot(
                SaveValidationError::InvalidProgression,
            ))?;
        record
            .as_object_mut()
            .ok_or(SaveError::InvalidJson)?
            .insert(
                "unspent_stat_points".to_owned(),
                serde_json::Value::from(refunded),
            );

        for field in ["base_stats", "baseline_stats", "equipment_stat_bonuses"] {
            record
                .get_mut(field)
                .and_then(serde_json::Value::as_object_mut)
                .ok_or(SaveError::InvalidJson)?
                .remove("mind");
        }
    }
    Ok(())
}

fn migrate_legacy_content_version(
    value: &mut serde_json::Value,
    current_content_version: &str,
) -> Result<(), SaveError> {
    let envelope = value.as_object_mut().ok_or(SaveError::InvalidJson)?;
    let saved_content_version = envelope
        .get("content_version")
        .and_then(serde_json::Value::as_str)
        .ok_or(SaveError::InvalidJson)?;
    if saved_content_version == current_content_version {
        return Ok(());
    }
    if matches!(saved_content_version, "demo-v1" | "demo-v2")
        && current_content_version == "demo-v3"
        || matches!(saved_content_version, "demo-v1" | "demo-v2" | "demo-v3")
            && current_content_version == "demo-v4"
        || matches!(
            saved_content_version,
            "demo-v1" | "demo-v2" | "demo-v3" | "demo-v4"
        ) && current_content_version == "demo-v5"
        || matches!(
            saved_content_version,
            "demo-v1" | "demo-v2" | "demo-v3" | "demo-v4" | "demo-v5"
        ) && current_content_version == "demo-v6"
    {
        envelope.insert(
            "content_version".to_owned(),
            serde_json::Value::String(current_content_version.to_owned()),
        );
        return Ok(());
    }
    Err(SaveError::ContentVersionMismatch)
}

fn migrate_legacy_demo_skill_ids(value: &mut serde_json::Value) -> Result<(), SaveError> {
    use std::collections::BTreeSet;

    let invalid = || SaveError::InvalidSnapshot(SaveValidationError::InvalidProgression);
    let records = value
        .get_mut("simulation")
        .and_then(serde_json::Value::as_object_mut)
        .and_then(|simulation| simulation.get_mut("progression"))
        .and_then(serde_json::Value::as_object_mut)
        .ok_or(SaveError::InvalidJson)?;

    for record in records.values_mut() {
        let object = record.as_object_mut().ok_or(SaveError::InvalidJson)?;
        let contains_legacy_id = |value: Option<&serde_json::Value>, ids: &[&str]| {
            value.is_some_and(|value| match value {
                serde_json::Value::Array(items) => items
                    .iter()
                    .any(|item| item.as_str().is_some_and(|id| ids.contains(&id))),
                serde_json::Value::Object(items) => ids.iter().any(|id| items.contains_key(*id)),
                _ => false,
            })
        };
        let heal_ids = ["starter_basic_heal", "greater_heal", "basic_heal"];
        let blessing_ids = ["blessing"];
        let has_legacy_heal = ["learned_nodes", "previous_job_nodes", "learned_skills"]
            .iter()
            .any(|field| contains_legacy_id(object.get(*field), &heal_ids))
            || ["learned_skill_ranks", "selected_skill_ranks"]
                .iter()
                .any(|field| contains_legacy_id(object.get(*field), &heal_ids));
        let has_legacy_blessing = ["learned_nodes", "previous_job_nodes", "learned_skills"]
            .iter()
            .any(|field| contains_legacy_id(object.get(*field), &blessing_ids))
            || ["learned_skill_ranks", "selected_skill_ranks"]
                .iter()
                .any(|field| contains_legacy_id(object.get(*field), &blessing_ids));
        if !has_legacy_heal && !has_legacy_blessing {
            continue;
        }
        if let Some(nodes) = object.get_mut("learned_nodes") {
            rename_legacy_node_ids(nodes)?;
        } else if has_legacy_heal || has_legacy_blessing {
            return Err(SaveError::InvalidJson);
        }
        if let Some(nodes) = object.get_mut("previous_job_nodes") {
            rename_legacy_node_ids(nodes)?;
        }

        let old_skills = object
            .get("learned_skills")
            .and_then(serde_json::Value::as_array)
            .ok_or(SaveError::InvalidJson)?
            .iter()
            .map(|skill| {
                skill
                    .as_str()
                    .map(str::to_owned)
                    .ok_or(SaveError::InvalidJson)
            })
            .collect::<Result<BTreeSet<_>, _>>()?;
        let had_basic_skill = old_skills.contains("basic_heal");
        let had_greater_skill = old_skills.contains("greater_heal");
        let mut learned = BTreeSet::new();
        for id in old_skills {
            let mapped = match id.as_str() {
                "basic_heal" | "greater_heal" => "al_heal",
                "blessing" => "custom_damage_blessing",
                _ => id.as_str(),
            };
            if !learned.insert(mapped.to_owned()) && mapped != "al_heal" {
                return Err(invalid());
            }
        }
        object.insert(
            "learned_skills".to_owned(),
            serde_json::Value::Array(
                learned
                    .iter()
                    .cloned()
                    .map(serde_json::Value::String)
                    .collect(),
            ),
        );

        let learned_node_set = object["learned_nodes"]
            .as_array()
            .ok_or(SaveError::InvalidJson)?
            .iter()
            .map(|node| {
                node.as_str()
                    .map(str::to_owned)
                    .ok_or(SaveError::InvalidJson)
            })
            .collect::<Result<BTreeSet<_>, _>>()?;
        let has_heal_node = learned_node_set.contains("acolyte_al_heal_rank_1");
        let has_greater_node = learned_node_set.contains("acolyte_al_heal_rank_2");
        // Rank 2 is a paid promotion. It is only derivable from the old greater-heal node and
        // skill together with the old starter-heal pair and one or more points in its ledger.
        if has_legacy_heal
            && (has_heal_node != had_basic_skill
                || has_greater_node != had_greater_skill
                || has_greater_node && (!has_heal_node || !had_basic_skill))
        {
            return Err(invalid());
        }

        let mut ranks = object
            .get_mut("learned_skill_ranks")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or(SaveError::InvalidJson)?
            .clone();
        let old_basic_rank = ranks.remove("basic_heal");
        let old_greater_rank = ranks.remove("greater_heal");
        let greater_is_learned = has_greater_node && had_greater_skill;
        if has_legacy_heal
            && (old_basic_rank
                .as_ref()
                .is_some_and(|rank| rank.as_u64() != Some(1))
                || old_greater_rank
                    .as_ref()
                    .is_some_and(|rank| rank.as_u64() != Some(1))
                || old_basic_rank.is_some() != has_heal_node
                || old_greater_rank.is_some() != greater_is_learned
                || ranks.contains_key("al_heal"))
        {
            return Err(invalid());
        }
        if has_legacy_heal && has_heal_node {
            ranks.insert(
                "al_heal".to_owned(),
                serde_json::Value::from(if greater_is_learned { 2 } else { 1 }),
            );
        }
        if has_legacy_blessing && let Some(rank) = ranks.remove("blessing") {
            if ranks
                .insert("custom_damage_blessing".to_owned(), rank)
                .is_some()
            {
                return Err(invalid());
            }
        }
        object.insert(
            "learned_skill_ranks".to_owned(),
            serde_json::Value::Object(ranks),
        );

        let mut selected = object
            .get_mut("selected_skill_ranks")
            .and_then(serde_json::Value::as_object_mut)
            .ok_or(SaveError::InvalidJson)?
            .clone();
        let old_basic_selected = selected.remove("basic_heal");
        let old_greater_selected = selected.remove("greater_heal");
        if has_legacy_heal
            && (old_basic_selected
                .as_ref()
                .is_some_and(|rank| rank.as_u64() != Some(1))
                || old_greater_selected
                    .as_ref()
                    .is_some_and(|rank| rank.as_u64() != Some(1))
                || old_basic_selected.is_none() && has_heal_node
                || old_greater_selected.is_none() && greater_is_learned
                || old_basic_selected.is_some() && !has_heal_node
                || old_greater_selected.is_some() && !greater_is_learned
                || selected.contains_key("al_heal"))
        {
            return Err(invalid());
        }
        if has_legacy_heal && greater_is_learned && old_greater_selected.is_some() {
            selected.insert("al_heal".to_owned(), serde_json::Value::from(2));
        } else if has_legacy_heal && has_heal_node && old_basic_selected.is_some() {
            selected.insert("al_heal".to_owned(), serde_json::Value::from(1));
        }
        if has_legacy_blessing && let Some(rank) = selected.remove("blessing") {
            if selected
                .insert("custom_damage_blessing".to_owned(), rank)
                .is_some()
            {
                return Err(invalid());
            }
        }
        object.insert(
            "selected_skill_ranks".to_owned(),
            serde_json::Value::Object(selected),
        );

        if has_legacy_heal && greater_is_learned {
            let history = object
                .get("skill_point_history")
                .and_then(serde_json::Value::as_object)
                .ok_or(SaveError::InvalidJson)?;
            let acolyte_spent = history
                .get("acolyte")
                .and_then(|entry| entry.get("spent"))
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(invalid)?;
            if acolyte_spent == 0 {
                return Err(invalid());
            }
        }
    }
    Ok(())
}

fn rename_legacy_node_ids(value: &mut serde_json::Value) -> Result<(), SaveError> {
    use std::collections::BTreeSet;

    let invalid = || SaveError::InvalidSnapshot(SaveValidationError::InvalidProgression);
    let nodes = value.as_array_mut().ok_or(SaveError::InvalidJson)?;
    let mut seen = BTreeSet::new();
    for node in nodes {
        let id = node.as_str().ok_or(SaveError::InvalidJson)?;
        let mapped = match id {
            "starter_basic_heal" => "acolyte_al_heal_rank_1",
            "greater_heal" => "acolyte_al_heal_rank_2",
            "blessing" => "custom_damage_blessing",
            _ => id,
        };
        if !seen.insert(mapped.to_owned()) {
            return Err(invalid());
        }
        *node = serde_json::Value::String(mapped.to_owned());
    }
    Ok(())
}

fn migrate_legacy_skill_progression(
    value: &mut serde_json::Value,
    content: &ContentPack,
) -> Result<(), SaveError> {
    let points_per_level = u32::from(
        content
            .progression()
            .ok_or(SaveError::InvalidSnapshot(
                SaveValidationError::InvalidProgression,
            ))?
            .job_skill_points_per_level(),
    );
    let records = value
        .get_mut("simulation")
        .and_then(serde_json::Value::as_object_mut)
        .and_then(|simulation| simulation.get_mut("progression"))
        .and_then(serde_json::Value::as_object_mut)
        .ok_or(SaveError::InvalidJson)?;
    for record in records.values_mut() {
        let object = record.as_object_mut().ok_or(SaveError::InvalidJson)?;
        let job = object
            .get("job")
            .and_then(serde_json::Value::as_str)
            .ok_or(SaveError::InvalidJson)?;
        let job_level = object
            .get("job_level")
            .and_then(serde_json::Value::as_u64)
            .and_then(|level| u32::try_from(level).ok())
            .filter(|level| *level > 0)
            .ok_or(SaveError::InvalidJson)?;
        let unspent = object
            .get("unspent_skill_points")
            .and_then(serde_json::Value::as_u64)
            .and_then(|points| u32::try_from(points).ok())
            .ok_or(SaveError::InvalidJson)?;
        let current_earned = job_level
            .checked_sub(1)
            .and_then(|levels| levels.checked_mul(points_per_level))
            .ok_or(SaveError::InvalidSnapshot(
                SaveValidationError::InvalidProgression,
            ))?;
        let current_spent =
            current_earned
                .checked_sub(unspent)
                .ok_or(SaveError::InvalidSnapshot(
                    SaveValidationError::InvalidProgression,
                ))?;
        let mut history = serde_json::Map::new();
        history.insert(
            job.to_owned(),
            serde_json::json!({"earned": current_earned, "spent": current_spent}),
        );
        if let Some(previous_level) = object
            .get("previous_job_level")
            .and_then(serde_json::Value::as_u64)
        {
            let previous_earned = u32::try_from(previous_level)
                .ok()
                .and_then(|level| level.checked_sub(1))
                .and_then(|levels| levels.checked_mul(points_per_level))
                .ok_or(SaveError::InvalidSnapshot(
                    SaveValidationError::InvalidProgression,
                ))?;
            // Job changes were accepted only with zero remaining points. Store that historical
            // total directly instead of looking up old node IDs in today's content.
            history.insert(
                "acolyte".to_owned(),
                serde_json::json!({"earned": previous_earned, "spent": previous_earned}),
            );
        }
        let learned_skills = object
            .get("learned_skills")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut ranks = serde_json::Map::new();
        for skill_id in learned_skills {
            let skill_id = skill_id.as_str().ok_or(SaveError::InvalidJson)?;
            ranks.insert(skill_id.to_owned(), serde_json::Value::from(1));
        }
        object.insert(
            "skill_point_history".to_owned(),
            serde_json::Value::Object(history),
        );
        object.insert(
            "learned_skill_ranks".to_owned(),
            serde_json::Value::Object(ranks.clone()),
        );
        object.insert(
            "selected_skill_ranks".to_owned(),
            serde_json::Value::Object(ranks),
        );
    }
    Ok(())
}

fn legacy_campaign_id(json: &str) -> String {
    let digest = Sha256::digest(json.as_bytes());
    digest[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn progression_role_for_kind(
    kind: FieldActorKind,
    role: Option<crate::NpcRole>,
) -> Option<ProgressionRole> {
    match (kind, role) {
        (FieldActorKind::Player, None) => Some(ProgressionRole::Player),
        (FieldActorKind::PartyMember, Some(crate::NpcRole::Tank)) => Some(ProgressionRole::Tank),
        (FieldActorKind::PartyMember, Some(crate::NpcRole::Melee)) => Some(ProgressionRole::Melee),
        (FieldActorKind::PartyMember, Some(crate::NpcRole::Mage)) => Some(ProgressionRole::Mage),
        _ => None,
    }
}

struct UniqueJsonValue(serde_json::Value);

impl<'de> Deserialize<'de> for UniqueJsonValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct UniqueVisitor;

        impl<'de> Visitor<'de> for UniqueVisitor {
            type Value = serde_json::Value;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON value with unique object keys")
            }

            fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
                Ok(serde_json::Value::Bool(value))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
                Ok(serde_json::Value::Number(value.into()))
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
                Ok(serde_json::Value::Number(value.into()))
            }

            fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
            where
                E: DeError,
            {
                serde_json::Number::from_f64(value)
                    .map(serde_json::Value::Number)
                    .ok_or_else(|| E::custom("non-finite JSON number"))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
                Ok(serde_json::Value::String(value.to_owned()))
            }

            fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
                Ok(serde_json::Value::String(value))
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(serde_json::Value::Null)
            }

            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(serde_json::Value::Null)
            }

            fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut values = Vec::new();
                while let Some(value) = sequence.next_element::<UniqueJsonValue>()? {
                    values.push(value.0);
                }
                Ok(serde_json::Value::Array(values))
            }

            fn visit_map<A>(self, mut object: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut values = serde_json::Map::new();
                let mut keys = BTreeSet::new();
                while let Some(key) = object.next_key::<String>()? {
                    if !keys.insert(key.clone()) {
                        return Err(A::Error::custom("duplicate JSON object key"));
                    }
                    let value = object.next_value::<UniqueJsonValue>()?;
                    values.insert(key, value.0);
                }
                Ok(serde_json::Value::Object(values))
            }
        }

        deserializer.deserialize_any(UniqueVisitor).map(Self)
    }
}
