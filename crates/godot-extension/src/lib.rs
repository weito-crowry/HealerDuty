use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use godot::prelude::*;
use healer_duty_routines::{RoutineKind, RoutineManager};
mod routine_bridge;
mod save_storage;
use healer_duty_core::{
    ACOLYTE_TO_PRIEST_MIN_JOB_LEVEL, AreaTargetShape, BaseStat, BehaviorMovementRequest,
    CampaignId, CharacterJob, CombatEvent, CombatOutcome, CombatRequest, ContentPack, EntityId,
    EquipmentSlot, Faction, FieldActorIdentity, FieldActorKind, FieldLifecycleEvent,
    GroundPositionQuery, GrowthDecision, GrowthDomain, Health, HealthCondition, HealthObservation,
    InventoryError, ItemEffect, ItemKind, LineOfSight, LineOfSightResults, Mana, MapFlags,
    NpcAction, NpcAssignment, NpcRole, NpcSpatialCandidate, NpcSpatialQuery, NpcSpatialSnapshot,
    ObservationTier, PartyHuntingMode, PartyOrder, PerceivedCombatEvent, PerceivedEvent,
    PerceivedEventKind, PerceptionAxis, PerceptionSettings, ProgressionError,
    RejectedCombatRequest, RewardFailure, RoutineDomain, RoutineFailure, RoutineFailureKind,
    SenseLevel, Simulation, SimulationError, SkillActivationKind, SkillEffectScope,
    SkillTreeAcquisition, SkillTreeGrant, SkillTreeNodeDomain, SpaceQuery, StatusClassification,
    TargetRule, TelegraphId, TeleportDestination, TeleportPlacement, TerrainAttributes,
    TerrainAttributesQuery, TrainingCommand, WarpPortalDestination, WorldPosition, WorldTransfer,
};

struct HealerDutyExtension;

#[gdextension]
unsafe impl ExtensionLibrary for HealerDutyExtension {}

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct HealerCore {
    simulation: Simulation,
    player_id: Option<EntityId>,
    party: Vec<PartyEntity>,
    training_enemy: Option<PartyEntity>,
    field_mode: bool,
    practice_fixture_mode: bool,
    content: Option<ContentPack>,
    loaded_save_path: Option<PathBuf>,
    loaded_save_snapshot: Option<Vec<u8>>,
    pending_requests: Vec<CombatRequest>,
    pending_ground_positions: Vec<GroundPositionQuery>,
    pending_terrain_attributes: Vec<TerrainAttributesQuery>,
    pending_training_commands: Vec<TrainingCommand>,
    observed_events: Vec<PerceivedEvent>,
    combat_feedback: Vec<PerceivedCombatEvent>,
    telegraph_ids: BTreeMap<TelegraphId, i64>,
    next_telegraph_id: i64,
    report_actor_metadata: BTreeMap<EntityId, ReportActorMetadata>,
    combat_events: Vec<CombatEvent>,
    combat_rejections: Vec<RejectedCombatRequest>,
    world_transfers: Vec<WorldTransfer>,
    routine_manager: Option<RoutineManager>,
    party_routine_assignment: Option<(EntityId, String)>,
    party_routine_error: Option<String>,
    routine_last_error: Option<String>,
    routine_failures: Vec<RoutineFailure>,
    player_routine_slot: Option<String>,
    player_routine_error: Option<String>,
    player_routine_movement_target: Option<EntityId>,
    player_growth_slot: Option<String>,
    player_growth_stats_enabled: bool,
    player_growth_skills_enabled: bool,
    player_growth_error: Option<String>,
    growth_last_attempts: BTreeMap<(EntityId, GrowthDomain), String>,
    growth_actor_errors: BTreeMap<(EntityId, GrowthDomain), String>,
    growth_manual_suppression: BTreeSet<(EntityId, GrowthDomain)>,
    last_error: Option<String>,
}

#[derive(Clone, Copy)]
struct PartyEntity {
    role: &'static str,
    id: EntityId,
}

#[derive(Clone)]
struct ReportActorMetadata {
    display_name: String,
    is_player: bool,
}

struct GodotRayQuery {
    line_of_sight_clear: bool,
}

fn growth_attempt_fingerprint(
    simulation: &Simulation,
    actor: EntityId,
    domain: GrowthDomain,
    selected_slot: &str,
    enabled: bool,
    active_revision: &str,
) -> Option<String> {
    let character_id = simulation.character_id(actor)?;
    let record = simulation.progression_character(actor)?;
    let stats = record.base_stats();
    let learned_nodes = if domain == GrowthDomain::Skills {
        record
            .learned_nodes()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(",")
    } else {
        String::new()
    };
    let knocked_out = simulation
        .world()
        .entity(actor)
        .is_none_or(|entity| !entity.is_alive());
    Some(format!(
        "{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
        simulation.campaign_id().as_str(),
        character_id.as_u64(),
        actor.as_u64(),
        record.class_id(),
        format_args!("{:?}", record.role()),
        domain.as_str(),
        record.base_level(),
        record.job_level(),
        record.unspent_stat_points(),
        record.unspent_skill_points(),
        stats.strength(),
        stats.vitality(),
        stats.agility(),
        stats.intelligence(),
        stats.dexterity(),
        stats.luck(),
        learned_nodes,
        knocked_out,
        selected_slot,
        enabled,
        active_revision,
        simulation.combat_active(),
        record.learned_skills().len(),
    ))
}

fn growth_attempt_is_new(
    last_attempts: &mut BTreeMap<(EntityId, GrowthDomain), String>,
    key: (EntityId, GrowthDomain),
    signature: &str,
) -> bool {
    if last_attempts
        .get(&key)
        .is_some_and(|previous| previous == signature)
    {
        return false;
    }
    last_attempts.insert(key, signature.to_owned());
    true
}

impl SpaceQuery for GodotRayQuery {
    fn line_of_sight(&self, _from: WorldPosition, _to: WorldPosition) -> bool {
        self.line_of_sight_clear
    }
}

fn spatial_queries_to_array(queries: Vec<NpcSpatialQuery>) -> VarArray {
    let mut result = VarArray::new();
    for query in queries {
        let mut dictionary = VarDictionary::new();
        dictionary.set("actor_id", godot_id(query.actor()));
        dictionary.set("target_id", godot_id(query.target()));
        dictionary.set("requires_spatial", query.requires_candidates());
        let mut candidates = PackedVector3Array::new();
        for position in query.candidates() {
            candidates.push(Vector3::new(position.x(), position.y(), position.z()));
        }
        dictionary.set("candidates", &candidates);
        result.push(&dictionary);
    }
    result
}

#[godot_api]
impl HealerCore {
    #[func]
    fn set_campaign_id(&mut self, campaign_id: GString) -> bool {
        if self.field_mode || !self.simulation.world().entities().is_empty() {
            self.last_error = Some("campaign IDはfield初期化前にのみ設定できます。".to_owned());
            return false;
        }
        let Some(campaign_id) = CampaignId::parse(campaign_id.to_string()) else {
            self.last_error = Some("campaign IDは小文字16進数32桁で指定してください。".to_owned());
            return false;
        };
        self.simulation.set_campaign_id(campaign_id);
        self.last_error = None;
        true
    }

    #[func]
    fn campaign_id(&self) -> GString {
        GString::from(self.simulation.campaign_id().as_str())
    }

    #[func]
    fn configure_world_map(
        &mut self,
        map_id: GString,
        no_teleport: bool,
        no_return: bool,
        no_warp: bool,
        no_warp_to: bool,
        no_save: bool,
        no_memo: bool,
    ) -> bool {
        match self.simulation.configure_world_map(
            map_id.to_string(),
            MapFlags::new(
                no_teleport,
                no_return,
                no_warp,
                no_warp_to,
                no_save,
                no_memo,
            ),
        ) {
            Ok(_) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_owned());
                false
            }
        }
    }

    #[func]
    fn world_transfer_state(&self) -> VarDictionary {
        let mut state = VarDictionary::new();
        if let Some(map_id) = self.simulation.world_map_id() {
            state.set("map_id", map_id);
        }
        let flags = self.simulation.world_map_flags();
        state.set("no_teleport", flags.no_teleport());
        state.set("no_return", flags.no_return());
        state.set("no_warp", flags.no_warp());
        state.set("no_warp_to", flags.no_warp_to());
        state.set("no_save", flags.no_save());
        state.set("no_memo", flags.no_memo());
        if let Some(point) = self.simulation.world_save_point() {
            let position = point.position();
            let mut destination = VarDictionary::new();
            destination.set("map_id", point.map_id());
            destination.set("x", f64::from(position.x()));
            destination.set("y", f64::from(position.y()));
            destination.set("z", f64::from(position.z()));
            state.set("save_point", &destination);
        } else {
            let empty = VarDictionary::new();
            state.set("save_point", &empty);
        }
        let mut memos = VarArray::new();
        if let Some(actor) = self.player_id {
            for (slot, point) in self.simulation.warp_memo_points(actor).iter().enumerate() {
                let position = point.position();
                let mut memo = VarDictionary::new();
                memo.set("slot", i64::try_from(slot).unwrap_or(i64::MAX));
                memo.set("map_id", point.map_id());
                memo.set("x", f64::from(position.x()));
                memo.set("y", f64::from(position.y()));
                memo.set("z", f64::from(position.z()));
                memos.push(&memo);
            }
        }
        state.set("memo_points", &memos);
        state
    }

    #[func]
    fn warp_memo_points(&self, actor_raw: i64) -> VarArray {
        let mut points = VarArray::new();
        let Ok(actor) = u64::try_from(actor_raw) else {
            return points;
        };
        for (slot, point) in self
            .simulation
            .warp_memo_points(EntityId::from_raw(actor))
            .iter()
            .enumerate()
        {
            let position = point.position();
            let mut memo = VarDictionary::new();
            memo.set("slot", i64::try_from(slot).unwrap_or(i64::MAX));
            memo.set("map_id", point.map_id());
            memo.set("x", f64::from(position.x()));
            memo.set("y", f64::from(position.y()));
            memo.set("z", f64::from(position.z()));
            points.push(&memo);
        }
        points
    }

    #[func]
    fn ensure_world_save_point(&mut self, map_id: GString, x: f64, y: f64, z: f64) -> bool {
        let position = match WorldPosition::try_new(x as f32, y as f32, z as f32) {
            Ok(position) => position,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        let result = self
            .simulation
            .ensure_world_save_point(map_id.to_string(), position);
        if result {
            self.last_error = None;
        } else {
            self.last_error = Some("現在mapでsavepointを設定できません。".to_owned());
        }
        result
    }

    #[func]
    fn initialize_demo(&mut self) -> bool {
        if self.party.len() == 4 && self.training_enemy.is_some() {
            return true;
        }
        let content = match ContentPack::embedded_demo() {
            Ok(content) => content,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        self.simulation.set_practice_access(true, &content);
        if let Err(error) = self
            .simulation
            .configure_world_map("practice", MapFlags::default())
        {
            self.last_error = Some(error.to_owned());
            return false;
        }
        let definitions = [
            ("player", Health::new(100, 100), Mana::new(100, 100)),
            ("tank", Health::new(180, 180), Mana::new(100, 100)),
            ("melee_dps", Health::new(110, 110), Mana::new(0, 0)),
            ("magic_dps", Health::new(120, 120), Mana::new(100, 100)),
        ];
        let mut party = Vec::with_capacity(definitions.len());
        for (role, health, mana) in definitions {
            match self.simulation.spawn_entity_with_state(
                health,
                mana,
                Faction::Ally,
                WorldPosition::ZERO,
            ) {
                Ok(id) => party.push(PartyEntity { role, id }),
                Err(error) => {
                    for member in &party {
                        self.simulation.despawn_entity(member.id);
                    }
                    self.last_error = Some(error.to_string());
                    return false;
                }
            }
        }
        let enemy = match self.simulation.spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::ZERO,
        ) {
            Ok(id) => PartyEntity {
                role: "training_enemy",
                id,
            },
            Err(error) => {
                for member in &party {
                    self.simulation.despawn_entity(member.id);
                }
                self.last_error = Some(error.to_string());
                return false;
            }
        };

        self.player_id = party.first().map(|member| member.id);
        self.loaded_save_path = None;
        self.loaded_save_snapshot = None;
        self.party = party;
        self.training_enemy = Some(enemy);
        self.content = Some(content);
        self.field_mode = false;
        self.practice_fixture_mode = true;
        self.sync_party_routine_assignment();
        if !self.configure_demo_npc_roster() {
            return false;
        }
        self.last_error = None;
        true
    }

    /// Initializes the normal field scene without the explicit training fixture.
    #[func]
    fn initialize_field(&mut self) -> bool {
        if self.field_mode && self.party.len() == 4 {
            return true;
        }
        let content = match ContentPack::embedded_demo() {
            Ok(content) => content,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        self.simulation.set_practice_access(false, &content);
        if let Err(error) = self
            .simulation
            .configure_world_map("forest", MapFlags::default())
        {
            self.last_error = Some(error.to_owned());
            return false;
        }
        let definitions = [
            ("player", Health::new(100, 100), Mana::new(100, 100)),
            ("tank", Health::new(180, 180), Mana::new(100, 100)),
            ("melee_dps", Health::new(110, 110), Mana::new(0, 0)),
            ("magic_dps", Health::new(120, 120), Mana::new(100, 100)),
        ];
        let mut party = Vec::with_capacity(definitions.len());
        for (role, health, mana) in definitions {
            match self.simulation.spawn_entity_with_state(
                health,
                mana,
                Faction::Ally,
                WorldPosition::ZERO,
            ) {
                Ok(id) => party.push(PartyEntity { role, id }),
                Err(error) => {
                    for member in &party {
                        self.simulation.despawn_entity(member.id);
                    }
                    self.last_error = Some(error.to_string());
                    return false;
                }
            }
        }
        let player = party[0].id;
        for member in &party {
            let registration = if member.role == "player" {
                self.simulation.register_field_actor(
                    &content,
                    member.id,
                    FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
                    None,
                )
            } else {
                let (kind, definition_id, display_name, role, profile) = match member.role {
                    "tank" => (
                        FieldActorKind::PartyMember,
                        "tank",
                        "Tank",
                        NpcRole::Tank,
                        "steadfast_veteran",
                    ),
                    "melee_dps" => (
                        FieldActorKind::PartyMember,
                        "melee",
                        "近接DPS",
                        NpcRole::Melee,
                        "aggressive_striker",
                    ),
                    "magic_dps" => (
                        FieldActorKind::PartyMember,
                        "mage",
                        "魔法DPS",
                        NpcRole::Mage,
                        "disciplined_mage",
                    ),
                    _ => unreachable!("fixed demo party role"),
                };
                let assignment = NpcAssignment::new(member.id, role, Some(player))
                    .with_personality_profile_id(profile);
                self.simulation.register_field_actor(
                    &content,
                    member.id,
                    FieldActorIdentity::new(kind, definition_id, display_name),
                    Some(assignment),
                )
            };
            if let Err(error) = registration {
                for spawned in &party {
                    self.simulation.despawn_entity(spawned.id);
                }
                self.last_error = Some(error.to_string());
                return false;
            }
        }
        for member in &party {
            if let Err(error) = self.simulation.allocate_character_id(member.id) {
                self.last_error = Some(error.to_string());
                return false;
            }
        }
        let assignments = [
            NpcAssignment::new(party[1].id, NpcRole::Tank, Some(player))
                .with_personality_profile_id("steadfast_veteran"),
            NpcAssignment::new(party[2].id, NpcRole::Melee, Some(player))
                .with_personality_profile_id("aggressive_striker"),
            NpcAssignment::new(party[3].id, NpcRole::Mage, Some(player))
                .with_personality_profile_id("disciplined_mage"),
        ];
        if let Err(error) = self.simulation.configure_npc_roster(&content, &assignments) {
            self.last_error = Some(error.to_string());
            return false;
        }
        if let Err(error) = self.simulation.configure_field_spawns(&content, "forest") {
            self.last_error = Some(error.to_string());
            return false;
        }
        if let Err(error) = self.simulation.configure_boss_encounters(&content) {
            self.last_error = Some(error.to_string());
            return false;
        }
        self.player_id = Some(player);
        self.loaded_save_path = None;
        self.loaded_save_snapshot = None;
        self.party = party;
        self.training_enemy = None;
        self.field_mode = true;
        self.practice_fixture_mode = false;
        self.content = Some(content);
        self.sync_party_routine_assignment();
        self.last_error = None;
        true
    }

    #[func]
    fn save_allowed(&self) -> bool {
        self.save_boundary_blocking_reason().is_none()
    }

    #[func]
    fn save_blocking_reason(&self) -> GString {
        let reason = match self.save_boundary_blocking_reason() {
            Some("未処理の戦闘requestを処理した後に救援帰還できます。") => {
                "未処理の戦闘requestを処理した後に保存できます。"
            }
            Some("練習操作の処理後に救援帰還できます。") => {
                "練習操作の処理後に保存できます。"
            }
            Some("戦闘終了後に救援帰還できます。") => "戦闘終了後に保存できます。",
            Some("詠唱の解決後に救援帰還できます。") => {
                "詠唱の解決後に保存できます。"
            }
            Some(reason) => reason,
            None => "",
        };
        GString::from(reason)
    }

    #[func]
    fn save_file_exists(&self, path: GString) -> bool {
        save_storage::save_exists(&PathBuf::from(path.to_string()))
    }

    #[func]
    fn save_backup_exists(&self, path: GString) -> bool {
        save_storage::backup_exists(&PathBuf::from(path.to_string()))
    }

    #[func]
    fn save_to_path(&mut self, path: GString, map_id: GString) -> bool {
        if !self.save_allowed() {
            self.last_error =
                Some("非戦闘のtick境界で、未処理requestがない場合に保存できます。".to_owned());
            return false;
        }
        let Some(content) = self.content.as_ref() else {
            self.last_error = Some("contentが読み込まれていません。".to_owned());
            return false;
        };
        let json = match self
            .simulation
            .save_json(content, map_id.to_string().as_str())
        {
            Ok(json) => json,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        let path = PathBuf::from(path.to_string());
        let content_version = content.content_version().to_owned();
        let map_id = map_id.to_string();
        let result = save_storage::write_save(&path, json.as_bytes(), |bytes| {
            std::str::from_utf8(bytes).is_ok_and(|candidate| {
                ContentPack::embedded_demo().is_ok_and(|content| {
                    content.content_version() == content_version
                        && Simulation::from_save_json(&content, &map_id, candidate).is_ok()
                })
            })
        });
        match result {
            Ok(()) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn load_from_path(&mut self, path: GString, map_id: GString, restore_backup: bool) -> bool {
        if !self.save_allowed() {
            self.last_error =
                Some("非戦闘のtick境界で、未処理requestがない場合にロードできます。".to_owned());
            return false;
        }
        let Some(content) = self.content.as_ref() else {
            self.last_error = Some("contentが読み込まれていません。".to_owned());
            return false;
        };
        let path = PathBuf::from(path.to_string());
        let map_id = map_id.to_string();
        let validate = |bytes: &[u8]| {
            std::str::from_utf8(bytes).is_ok_and(|candidate| {
                Simulation::from_save_json(content, &map_id, candidate).is_ok()
            })
        };
        if restore_backup && let Err(error) = save_storage::restore_backup(&path, validate) {
            self.last_error = Some(error.to_string());
            return false;
        }
        let bytes = match save_storage::read_save(&path, false) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        let json = match std::str::from_utf8(&bytes) {
            Ok(json) => json,
            Err(_) => {
                self.last_error = Some("セーブデータがUTF-8ではありません。".to_owned());
                return false;
            }
        };
        let candidate = match Simulation::from_save_json(content, &map_id, json) {
            Ok(candidate) => candidate,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        let Some((player, party)) = party_from_simulation(&candidate) else {
            self.last_error = Some("セーブのparty構成を現在のfieldへ復元できません。".to_owned());
            return false;
        };
        let metadata = report_metadata_from_simulation(&candidate);
        if let Some(manager) = self.routine_manager.as_mut() {
            manager.clear_instances();
        }
        self.player_growth_slot = None;
        self.player_growth_stats_enabled = false;
        self.player_growth_skills_enabled = false;
        self.player_growth_error = None;
        self.growth_last_attempts.clear();
        self.growth_actor_errors.clear();
        self.growth_manual_suppression.clear();
        self.party_routine_assignment = None;
        self.party_routine_error = None;
        self.player_routine_movement_target = None;
        self.player_routine_error = None;
        self.routine_last_error = None;
        self.routine_failures.clear();
        self.simulation = candidate;
        self.player_id = Some(player);
        self.party = party;
        self.training_enemy = None;
        self.field_mode = true;
        self.practice_fixture_mode = false;
        self.pending_requests.clear();
        self.pending_ground_positions.clear();
        self.pending_terrain_attributes.clear();
        self.pending_training_commands.clear();
        self.observed_events.clear();
        self.combat_feedback.clear();
        self.telegraph_ids.clear();
        self.next_telegraph_id = 1;
        self.report_actor_metadata = metadata;
        self.combat_events.clear();
        self.combat_rejections.clear();
        self.loaded_save_path = Some(path);
        self.loaded_save_snapshot = Some(bytes);
        self.last_error = None;
        true
    }

    #[func]
    fn restore_loaded_backup_snapshot_to_path(&mut self, path: GString, map_id: GString) -> bool {
        if !self.save_allowed() {
            self.last_error = Some(
                "非戦闘のtick境界で、未処理requestがない場合にbackupを復元できます。".to_owned(),
            );
            return false;
        }
        let Some(content) = self.content.as_ref() else {
            self.last_error = Some("contentが読み込まれていません。".to_owned());
            return false;
        };
        let path = PathBuf::from(path.to_string());
        let backup = save_storage::backup_path(&path);
        if self.loaded_save_path.as_ref() != Some(&backup) {
            self.last_error =
                Some("復元候補として読み込んだbackup snapshotがありません。".to_owned());
            return false;
        }
        let Some(snapshot) = self.loaded_save_snapshot.as_deref() else {
            self.last_error = Some("復元候補のsnapshot bytesがありません。".to_owned());
            return false;
        };
        let map_id = map_id.to_string();
        let validate = |bytes: &[u8]| {
            std::str::from_utf8(bytes).is_ok_and(|candidate| {
                Simulation::from_save_json(content, &map_id, candidate).is_ok()
            })
        };
        match save_storage::restore_snapshot(&path, snapshot, validate) {
            Ok(()) => {
                self.loaded_save_path = None;
                self.loaded_save_snapshot = None;
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn field_actor_projections(&self) -> VarArray {
        let mut actors = VarArray::new();
        for (actor, registration) in self.simulation.field_actor_registrations() {
            let Some(entity) = self.simulation.world().entity(actor) else {
                continue;
            };
            let position = entity.position();
            let mut dictionary = VarDictionary::new();
            dictionary.set("id", godot_id(actor));
            if let Some(character_id) = self.simulation.character_id(actor) {
                dictionary.set(
                    "character_id",
                    i64::try_from(character_id.as_u64()).unwrap_or(i64::MAX),
                );
            }
            dictionary.set(
                "kind",
                field_actor_kind_name(registration.identity().kind()),
            );
            dictionary.set("role", self.role_for(actor));
            dictionary.set("faction", faction_name(entity.faction()));
            dictionary.set("definition_id", registration.identity().definition_id());
            dictionary.set("display_name", registration.identity().display_name());
            dictionary.set(
                "position",
                Vector3::new(position.x(), position.y(), position.z()),
            );
            if let Some(content) = self.content.as_ref()
                && let Some(speed) = self
                    .simulation
                    .actor_movement_speed_milli_mps(content, actor)
            {
                dictionary.set("movement_speed", f64::from(speed) / 1000.0);
            }
            if registration.identity().kind() == FieldActorKind::Monster
                && let Some(monster) = self
                    .content
                    .as_ref()
                    .and_then(|content| content.monster(registration.identity().definition_id()))
            {
                dictionary.set("appearance_key", monster.appearance_key());
            }
            actors.push(&dictionary);
        }
        actors
    }

    /// Enables explicit verifier/training access on an initialized field fixture.
    /// This method is not wired to any normal gameplay control.
    #[func]
    fn enable_practice_fixture_access(&mut self) -> bool {
        if self.simulation.combat_session_summary().is_some() {
            self.last_error = Some("戦闘中はpractice fixtureへ切り替えられません。".to_owned());
            return false;
        }
        let Some(content) = self.content.as_ref() else {
            self.last_error = Some("フィールドfixtureが初期化されていません。".to_owned());
            return false;
        };
        self.simulation.set_practice_access(true, content);
        self.practice_fixture_mode = true;
        self.last_error = None;
        true
    }

    #[func]
    fn is_practice_fixture_mode(&self) -> bool {
        self.practice_fixture_mode
    }

    #[func]
    fn party_entities(&self) -> VarArray {
        self.entities_array(&self.party)
    }

    #[func]
    fn player_progression(&self) -> VarDictionary {
        let mut dictionary = VarDictionary::new();
        let (Some(player), Some(content)) = (self.player_id, self.content.as_ref()) else {
            return dictionary;
        };
        let (Some(character), Some(rules)) = (
            self.simulation.progression_character(player),
            content.progression(),
        ) else {
            return dictionary;
        };
        let class_name = rules
            .class_for_role(character.role())
            .map_or(character.class_id(), |class| class.display_name());
        dictionary.set("enabled", true);
        dictionary.set(
            "allocation_available",
            self.simulation.combat_session_summary().is_none(),
        );
        dictionary.set("class_id", character.class_id());
        dictionary.set("class_name", class_name);
        dictionary.set(
            "job_id",
            format!("{:?}", character.job()).to_ascii_lowercase(),
        );
        dictionary.set("job_name", character.job().name());
        dictionary.set(
            "job_level_cap",
            i64::from(rules.job_level_cap_for(character.job())),
        );
        dictionary.set("base_level", i64::from(character.base_level()));
        dictionary.set("job_level", i64::from(character.job_level()));
        dictionary.set(
            "base_xp",
            i64::try_from(character.base_xp()).unwrap_or(i64::MAX),
        );
        dictionary.set(
            "job_xp",
            i64::try_from(character.job_xp()).unwrap_or(i64::MAX),
        );
        dictionary.set(
            "base_xp_to_next",
            character
                .base_xp_to_next_level(rules)
                .map_or(-1, |value| i64::try_from(value).unwrap_or(i64::MAX)),
        );
        dictionary.set(
            "job_xp_to_next",
            character
                .job_xp_to_next_level(rules)
                .map_or(-1, |value| i64::try_from(value).unwrap_or(i64::MAX)),
        );
        let (base_progress, base_total) = progression_xp_progress(
            character.base_xp(),
            character.base_level(),
            rules.base_xp_thresholds(),
        );
        let (job_progress, job_total) = progression_xp_progress(
            character.job_xp(),
            character.job_level(),
            rules.job_xp_thresholds_for(character.job()),
        );
        dictionary.set(
            "base_xp_progress",
            i64::try_from(base_progress).unwrap_or(i64::MAX),
        );
        dictionary.set(
            "base_xp_level_total",
            i64::try_from(base_total).unwrap_or(i64::MAX),
        );
        dictionary.set(
            "job_xp_progress",
            i64::try_from(job_progress).unwrap_or(i64::MAX),
        );
        dictionary.set(
            "job_xp_level_total",
            i64::try_from(job_total).unwrap_or(i64::MAX),
        );
        dictionary.set(
            "unspent_stat_points",
            i64::from(character.unspent_stat_points()),
        );
        dictionary.set(
            "unspent_skill_points",
            i64::from(character.unspent_skill_points()),
        );
        dictionary.set(
            "wallet",
            i64::try_from(character.wallet()).unwrap_or(i64::MAX),
        );
        let base_stats = character.base_stats();
        let equipment = character.equipment_stat_bonuses();
        let mut stat_values = VarDictionary::new();
        let mut base_stat_values = VarDictionary::new();
        let mut equipment_stat_values = VarDictionary::new();
        let mut stat_allocations = VarDictionary::new();
        for stat in BaseStat::ALL {
            let base = i64::from(base_stats.get(stat));
            let bonus = i64::from(equipment.get(stat));
            stat_values.set(stat.key(), base.saturating_add(bonus));
            base_stat_values.set(stat.key(), base);
            equipment_stat_values.set(stat.key(), bonus);

            let quote = character.stat_allocation_quote(rules, stat);
            let mut entry = VarDictionary::new();
            entry.set("next_cost", quote.next_cost.map(i64::from).unwrap_or(-1));
            let mut costs = PackedInt32Array::new();
            for cost in quote.affordable_costs {
                costs.push(i32::from(cost));
            }
            entry.set("affordable_costs", &costs);
            stat_allocations.set(stat.key(), &entry);
        }
        dictionary.set("stat_allocations", &stat_allocations);
        dictionary.set("stats", &stat_values);
        dictionary.set("base_stats", &base_stat_values);
        dictionary.set("equipment_bonuses", &equipment_stat_values);
        let mut items = VarArray::new();
        for (item_id, count) in character.inventory() {
            let mut item = VarDictionary::new();
            item.set("id", item_id.as_str());
            item.set("count", i64::from(*count));
            if let Some(definition) = content.item(item_id) {
                item.set("display_name", definition.display_name());
                item.set("kind", item_kind_name(definition.kind()));
                item.set("stack_cap", i64::from(definition.stack_cap().unwrap_or(0)));
                match definition.kind() {
                    ItemKind::Consumable {
                        effect,
                        cooldown_ticks,
                    } => {
                        match effect {
                            ItemEffect::RestoreHp { amount } => {
                                item.set("effect", "restore_hp");
                                item.set("effect_amount", i64::from(*amount));
                            }
                            ItemEffect::RestoreMp { amount } => {
                                item.set("effect", "restore_mp");
                                item.set("effect_amount", i64::from(*amount));
                            }
                        }
                        item.set("cooldown_ticks", i64::from(*cooldown_ticks));
                    }
                    ItemKind::Equipment { slot, .. } => {
                        item.set("slot", equipment_slot_name(*slot));
                    }
                    ItemKind::Material => {}
                }
                if let Some(listing) = content.shops().find_map(|shop| shop.listing(item_id)) {
                    item.set(
                        "buy_price",
                        listing
                            .buy_price()
                            .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
                    );
                    item.set(
                        "sell_price",
                        listing
                            .sell_price()
                            .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
                    );
                }
            }
            items.push(&item);
        }
        dictionary.set("items", &items);
        let mut equipment_items = VarArray::new();
        for instance in character.equipment_instances() {
            let mut item = VarDictionary::new();
            item.set(
                "instance_id",
                i64::try_from(instance.instance_id()).unwrap_or(i64::MAX),
            );
            item.set("id", instance.item_id());
            item.set("equipped", character.is_equipped(instance.instance_id()));
            if let Some(definition) = content.item(instance.item_id()) {
                item.set("display_name", definition.display_name());
                if let Some(listing) = content
                    .shops()
                    .find_map(|shop| shop.listing(instance.item_id()))
                {
                    item.set(
                        "sell_price",
                        listing
                            .sell_price()
                            .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
                    );
                }
                if let ItemKind::Equipment {
                    slot,
                    stat_bonuses,
                    perception_bonuses,
                    weapon,
                } = definition.kind()
                {
                    item.set("slot", equipment_slot_name(*slot));
                    if let Some(weapon) = weapon {
                        item.set("weapon_type", weapon.weapon_type().as_str());
                        item.set("weapon_attack", i64::from(weapon.attack()));
                        item.set("weapon_level", i64::from(weapon.weapon_level()));
                        item.set("weapon_range_m", i64::from(weapon.range_m()));
                    }
                    let mut bonuses = VarDictionary::new();
                    for stat in [
                        BaseStat::Strength,
                        BaseStat::Vitality,
                        BaseStat::Agility,
                        BaseStat::Intelligence,
                        BaseStat::Dexterity,
                        BaseStat::Luck,
                    ] {
                        bonuses.set(stat.key(), i64::from(stat_bonuses.get(stat)));
                    }
                    item.set("stat_bonuses", &bonuses);
                    let mut senses = VarDictionary::new();
                    for (axis, tier) in perception_bonuses {
                        senses.set(perception_axis_name(*axis), observation_tier_name(*tier));
                    }
                    item.set("perception_bonuses", &senses);
                }
            }
            equipment_items.push(&item);
        }
        dictionary.set("equipment_instances", &equipment_items);
        let mut equipped_slots = VarDictionary::new();
        for slot in [
            EquipmentSlot::Weapon,
            EquipmentSlot::Armor,
            EquipmentSlot::Accessory,
        ] {
            if let Some(instance_id) = character.equipped_instance_id(slot) {
                equipped_slots.set(
                    equipment_slot_name(slot),
                    i64::try_from(instance_id).unwrap_or(i64::MAX),
                );
            }
        }
        dictionary.set("equipped_slots", &equipped_slots);
        dictionary
    }

    #[func]
    fn player_job_change_status(&self) -> VarDictionary {
        let mut status = VarDictionary::new();
        let (Some(player), Some(character)) = (
            self.player_id,
            self.player_id
                .and_then(|actor| self.simulation.progression_character(actor)),
        ) else {
            status.set("enabled", false);
            status.set("eligible", false);
            status.set("reason", "成長データを読み込めません。");
            return status;
        };
        let job_id = format!("{:?}", character.job()).to_ascii_lowercase();
        let validation = self
            .simulation
            .validate_character_job_change(player, CharacterJob::Priest);
        status.set("enabled", true);
        status.set("current_job_id", job_id);
        status.set("current_job_name", character.job().name());
        status.set("job_level", i64::from(character.job_level()));
        status.set(
            "unspent_skill_points",
            i64::from(character.unspent_skill_points()),
        );
        status.set(
            "required_job_level",
            i64::from(ACOLYTE_TO_PRIEST_MIN_JOB_LEVEL),
        );
        status.set("target_job_id", "priest");
        status.set("target_job_name", CharacterJob::Priest.name());
        status.set("eligible", validation.is_ok());
        status.set(
            "reason",
            validation.map_or_else(progression_error_japanese, |_| "転職できます。"),
        );
        status
    }

    #[func]
    fn change_player_job_to_priest(&mut self) -> bool {
        let (Some(player), Some(content)) = (self.player_id, self.content.as_ref()) else {
            self.last_error = Some("成長データを読み込めません。".to_owned());
            return false;
        };
        match self
            .simulation
            .change_character_job(content, player, CharacterJob::Priest)
        {
            Ok(()) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(progression_error_japanese(error).to_owned());
                false
            }
        }
    }

    #[func]
    fn allocate_progression_stat(&mut self, stat_name: GString, count: i64) -> bool {
        let (Some(player), Some(content)) = (self.player_id, self.content.as_ref()) else {
            self.last_error = Some("成長データを読み込めません。".to_owned());
            return false;
        };
        let stat_name = stat_name.to_string();
        let stat = match stat_name.as_str() {
            "str" | "力" => BaseStat::Strength,
            "vit" | "体力" => BaseStat::Vitality,
            "agi" | "敏捷" => BaseStat::Agility,
            "int" | "知力" => BaseStat::Intelligence,
            "dex" | "器用" => BaseStat::Dexterity,
            "luk" | "運" => BaseStat::Luck,
            _ => {
                self.last_error = Some("配分する能力を選択してください。".to_owned());
                return false;
            }
        };
        let Ok(count) = u16::try_from(count) else {
            self.last_error = Some("配分ポイント数が正しくありません。".to_owned());
            return false;
        };
        match self
            .simulation
            .allocate_base_stat(content, player, stat, count)
        {
            Ok(()) => {
                self.last_error = None;
                if self.player_growth_stats_enabled {
                    self.growth_manual_suppression
                        .insert((player, GrowthDomain::Stats));
                }
                true
            }
            Err(error) => {
                self.last_error = Some(progression_error_japanese(error).to_owned());
                false
            }
        }
    }

    #[func]
    fn player_skill_tree(&self) -> VarDictionary {
        let mut result = VarDictionary::new();
        let (Some(player), Some(content)) = (self.player_id, self.content.as_ref()) else {
            return result;
        };
        let Some(character) = self.simulation.progression_character(player) else {
            return result;
        };
        let Some(tree) = content.skill_tree_for_job(character.class_id(), character.job()) else {
            return result;
        };
        result.set("enabled", true);
        result.set("practice_fixture", self.practice_fixture_mode);
        result.set(
            "job_id",
            format!("{:?}", character.job()).to_ascii_lowercase(),
        );
        result.set("job_level", i64::from(character.job_level()));
        result.set("skill_points", i64::from(character.unspent_skill_points()));
        let mut point_history = VarArray::new();
        for (job, history) in character.skill_point_history() {
            let mut job_history = VarDictionary::new();
            job_history.set("job_id", format!("{:?}", job).to_ascii_lowercase());
            job_history.set("earned", i64::from(history.earned()));
            job_history.set("spent", i64::from(history.spent()));
            point_history.push(&job_history);
        }
        result.set("skill_point_history", &point_history);
        let mut inherits = VarArray::new();
        for job in tree.inherits() {
            inherits.push(format!("{:?}", job).to_ascii_lowercase());
        }
        result.set("inherits", &inherits);
        let mut branches = VarArray::new();
        for branch in tree.branches() {
            let mut branch_view = VarDictionary::new();
            branch_view.set("id", branch.id());
            branch_view.set("display_name", branch.display_name());
            branch_view.set("description", branch.description());
            let mut nodes = VarArray::new();
            for node in tree.nodes().filter(|node| node.branch_id() == branch.id()) {
                let learned = character.learned_nodes().contains(node.id());
                let prerequisites_met = node
                    .prerequisites()
                    .iter()
                    .all(|required| character.learned_nodes().contains(required))
                    && node.skill_prerequisites().iter().all(|required| {
                        character.learned_skill_rank(required.skill_id()) >= required.rank()
                    });
                let level_met = character.job_level_for(node.job_id()) >= node.required_job_level();
                let points_met = character.unspent_skill_points() >= u32::from(node.point_cost());
                let mut node_view = VarDictionary::new();
                node_view.set("id", node.id());
                node_view.set("job_id", format!("{:?}", node.job_id()).to_lowercase());
                node_view.set(
                    "domain",
                    match node.domain() {
                        SkillTreeNodeDomain::RoSkill => "ro_skill",
                        SkillTreeNodeDomain::PerceptionExtension => "perception_extension",
                    },
                );
                node_view.set("display_name", node.display_name());
                node_view.set("description", node.description());
                node_view.set("cost", i64::from(node.point_cost()));
                node_view.set("required_job_level", i64::from(node.required_job_level()));
                node_view.set(
                    "acquisition",
                    match node.acquisition() {
                        SkillTreeAcquisition::SkillPoints => "skill_points",
                        SkillTreeAcquisition::Quest => "quest",
                    },
                );
                let rank_order_met = match node.grant() {
                    SkillTreeGrant::Skill { skill_id, rank } => {
                        let current_rank = character.learned_skill_rank(skill_id);
                        node_view.set("rank", i64::from(*rank));
                        node_view.set("learned_rank", i64::from(current_rank));
                        node_view.set(
                            "max_rank",
                            i64::from(content.skill(skill_id).map_or(1, |skill| skill.max_rank())),
                        );
                        if let Some(execution_state) = content
                            .skill(skill_id)
                            .and_then(|skill| skill.rank_parameters(*rank))
                            .map(|parameters| parameters.execution_state())
                        {
                            node_view.set("execution_state", execution_state.key());
                        }
                        current_rank.checked_add(1) == Some(*rank)
                    }
                    SkillTreeGrant::Perception { .. } => {
                        node_view.set("rank", 0_i64);
                        node_view.set("learned_rank", 0_i64);
                        node_view.set("max_rank", 0_i64);
                        true
                    }
                };
                node_view.set("learned", learned);
                node_view.set("initial", node.initial());
                node_view.set(
                    "available",
                    !learned
                        && prerequisites_met
                        && rank_order_met
                        && level_met
                        && points_met
                        && node.acquisition() == SkillTreeAcquisition::SkillPoints
                        && self.field_mode
                        && !self.practice_fixture_mode
                        && self.simulation.combat_session_summary().is_none(),
                );
                node_view.set("prerequisites_met", prerequisites_met);
                node_view.set("rank_order_met", rank_order_met);
                node_view.set("level_met", level_met);
                node_view.set("points_met", points_met);
                let mut prerequisites = VarArray::new();
                for prerequisite in node.prerequisites() {
                    prerequisites.push(prerequisite.as_str());
                }
                node_view.set("prerequisites", &prerequisites);
                let mut skill_prerequisites = VarArray::new();
                for prerequisite in node.skill_prerequisites() {
                    let mut prerequisite_view = VarDictionary::new();
                    prerequisite_view.set("skill_id", prerequisite.skill_id());
                    prerequisite_view.set("rank", i64::from(prerequisite.rank()));
                    skill_prerequisites.push(&prerequisite_view);
                }
                node_view.set("skill_prerequisites", &skill_prerequisites);
                match node.grant() {
                    SkillTreeGrant::Skill { skill_id, rank } => {
                        node_view.set("grant_kind", "skill");
                        node_view.set("grant_id", skill_id.as_str());
                        node_view.set("grant_rank", i64::from(*rank));
                    }
                    SkillTreeGrant::Perception { axis, tier } => {
                        node_view.set("grant_kind", "perception");
                        node_view.set("grant_id", perception_axis_name(*axis));
                        node_view.set("tier", observation_tier_name(*tier));
                    }
                }
                nodes.push(&node_view);
            }
            branch_view.set("nodes", &nodes);
            branches.push(&branch_view);
        }
        result.set("branches", &branches);
        result
    }

    #[func]
    fn learn_skill_node(&mut self, node_id: GString) -> bool {
        let (Some(player), Some(content)) = (self.player_id, self.content.as_ref()) else {
            self.last_error = Some("成長データを読み込めません。".to_owned());
            return false;
        };
        match self
            .simulation
            .learn_skill_node(content, player, node_id.to_string().as_str())
        {
            Ok(()) => {
                self.last_error = None;
                if self.player_growth_skills_enabled {
                    self.growth_manual_suppression
                        .insert((player, GrowthDomain::Skills));
                }
                true
            }
            Err(error) => {
                self.last_error = Some(progression_error_japanese(error).to_owned());
                false
            }
        }
    }

    #[func]
    fn select_skill_rank(&mut self, skill_id: GString, rank: i64) -> bool {
        let (Some(player), Some(content)) = (self.player_id, self.content.as_ref()) else {
            self.last_error = Some("スキルデータを読み込めません。".to_owned());
            return false;
        };
        let Ok(rank) = u8::try_from(rank) else {
            self.last_error = Some("選択ランクが不正です。".to_owned());
            return false;
        };
        match self.simulation.select_skill_rank(
            content,
            player,
            skill_id.to_string().as_str(),
            rank,
        ) {
            Ok(()) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn shop_view(&self) -> VarArray {
        let mut shops = VarArray::new();
        let (Some(player), Some(content)) = (self.player_id, self.content.as_ref()) else {
            return shops;
        };
        for shop in content.shops() {
            let mut view = VarDictionary::new();
            view.set("id", shop.id());
            view.set("display_name", shop.display_name());
            view.set("radius_m", i64::from(shop.radius_m()));
            view.set(
                "available",
                self.simulation
                    .shop_available(content, player, shop.id())
                    .is_ok(),
            );
            let mut listings = VarArray::new();
            for listing in shop.listings() {
                let mut item = item_definition_view(content, listing.item_id());
                item.set(
                    "buy_price",
                    listing
                        .buy_price()
                        .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
                );
                item.set(
                    "sell_price",
                    listing
                        .sell_price()
                        .map_or(-1, |v| i64::try_from(v).unwrap_or(i64::MAX)),
                );
                listings.push(&item);
            }
            view.set("listings", &listings);
            shops.push(&view);
        }
        shops
    }

    #[func]
    fn buy_item(&mut self, shop_id: GString, item_id: GString, quantity: i64) -> bool {
        let (Some(player), Some(content), Ok(quantity)) = (
            self.player_id,
            self.content.as_ref(),
            u32::try_from(quantity),
        ) else {
            self.last_error = Some("購入数または成長データが不正です。".to_owned());
            return false;
        };
        match self.simulation.buy_item(
            content,
            player,
            shop_id.to_string().as_str(),
            item_id.to_string().as_str(),
            quantity,
        ) {
            Ok(_) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(inventory_error_japanese(error).to_owned());
                false
            }
        }
    }

    #[func]
    fn sell_stack_item(&mut self, shop_id: GString, item_id: GString, quantity: i64) -> bool {
        let (Some(player), Some(content), Ok(quantity)) = (
            self.player_id,
            self.content.as_ref(),
            u32::try_from(quantity),
        ) else {
            self.last_error = Some("売却数または成長データが不正です。".to_owned());
            return false;
        };
        match self.simulation.sell_stack_item(
            content,
            player,
            shop_id.to_string().as_str(),
            item_id.to_string().as_str(),
            quantity,
        ) {
            Ok(()) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(inventory_error_japanese(error).to_owned());
                false
            }
        }
    }

    #[func]
    fn sell_equipment_instance(
        &mut self,
        shop_id: GString,
        item_id: GString,
        instance_id: i64,
    ) -> bool {
        let (Some(player), Some(content), Ok(instance_id)) = (
            self.player_id,
            self.content.as_ref(),
            u64::try_from(instance_id),
        ) else {
            self.last_error = Some("装備IDまたは成長データが不正です。".to_owned());
            return false;
        };
        match self.simulation.sell_equipment_instance(
            content,
            player,
            shop_id.to_string().as_str(),
            item_id.to_string().as_str(),
            instance_id,
        ) {
            Ok(()) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(inventory_error_japanese(error).to_owned());
                false
            }
        }
    }

    #[func]
    fn equip_item(&mut self, instance_id: i64) -> bool {
        let (Some(player), Some(content), Ok(instance_id)) = (
            self.player_id,
            self.content.as_ref(),
            u64::try_from(instance_id),
        ) else {
            self.last_error = Some("装備IDまたは成長データが不正です。".to_owned());
            return false;
        };
        match self.simulation.equip_item(content, player, instance_id) {
            Ok(()) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(inventory_error_japanese(error).to_owned());
                false
            }
        }
    }

    #[func]
    fn unequip_item(&mut self, slot_name: GString) -> bool {
        let (Some(player), Some(content)) = (self.player_id, self.content.as_ref()) else {
            self.last_error = Some("成長データを読み込めません。".to_owned());
            return false;
        };
        let Some(slot) = parse_equipment_slot(slot_name.to_string().as_str()) else {
            self.last_error = Some("装備部位を選択してください。".to_owned());
            return false;
        };
        match self.simulation.unequip_item(content, player, slot) {
            Ok(_) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(inventory_error_japanese(error).to_owned());
                false
            }
        }
    }

    #[func]
    fn queue_item(&mut self, item_id: GString) -> bool {
        let Some(player) = self.player_id else {
            self.last_error = Some("プレイヤーが初期化されていません。".to_owned());
            return false;
        };
        self.pending_requests
            .push(CombatRequest::use_item(player, item_id.to_string()));
        self.last_error = None;
        true
    }

    #[func]
    fn demo_entities(&self) -> VarArray {
        let mut entities = self.party.clone();
        if let Some(enemy) = self.training_enemy {
            entities.push(enemy);
        }
        self.entities_array(&entities)
    }

    #[func]
    fn skill_presentations(&self) -> VarArray {
        let mut presentations = VarArray::new();
        let Some(content) = self.content.as_ref() else {
            return presentations;
        };
        let player_character = self
            .player_id
            .and_then(|player| self.simulation.progression_character(player));
        for (id, skill) in content.skills() {
            // Only skills with explicit player-facing presentation metadata belong in the HUD API.
            if skill.description().is_empty() {
                continue;
            }
            let Some(character) = player_character else {
                continue;
            };
            if !skill.player_learnable_for(character.class_id()) {
                continue;
            }
            let learned_rank = character.learned_skill_rank(id);
            let selected_rank = character.selected_skill_rank(id);
            let learned = self.practice_fixture_mode || character.knows_skill(id);
            let rank_parameters = skill
                .rank_parameters(selected_rank)
                .or_else(|| skill.rank_parameters(1))
                .expect("validated skills have rank 1 parameters");
            let mut dictionary = VarDictionary::new();
            dictionary.set("id", id);
            dictionary.set("display_name", skill.display_name());
            dictionary.set("description", skill.description());
            dictionary.set("target_rule", target_rule_name(skill.target()));
            if let Some(effect) = skill.catalog_effect() {
                dictionary.set("catalog_effect", effect.key());
            }
            if let Some(radius_m) = skill.catalog_area_radius_m() {
                dictionary.set("catalog_area_radius_m", i64::from(radius_m));
            }
            let mut catalog_item_costs = VarArray::new();
            for item_cost in skill.item_costs() {
                let mut item_cost_view = VarDictionary::new();
                item_cost_view.set("item_id", item_cost.item_id());
                item_cost_view.set("amount", i64::from(item_cost.amount()));
                catalog_item_costs.push(&item_cost_view);
            }
            dictionary.set("catalog_item_costs", &catalog_item_costs);
            if let Some(attack_range_class) = skill.attack_range_class() {
                dictionary.set(
                    "attack_range_class",
                    match attack_range_class {
                        healer_duty_core::AttackRangeClass::Short => "short",
                        healer_duty_core::AttackRangeClass::Long => "long",
                    },
                );
            }
            if let Some(ground) = skill.ground_unit() {
                let mut ground_view = VarDictionary::new();
                ground_view.set("layout", i64::from(ground.layout()));
                ground_view.set("duration_ticks", i64::from(ground.duration_ticks()));
                ground_view.set("no_damage", ground.no_damage());
                ground_view.set("no_enemy", ground.no_enemy());
                ground_view.set("no_reiteration", ground.no_reiteration());
                ground_view.set("no_overlap", ground.no_overlap());
                ground_view.set("no_foot_set", ground.no_foot_set());
                ground_view.set(
                    "active_instance_limit",
                    ground.active_instance_limit().map(i64::from).unwrap_or(0),
                );
                ground_view.set("ranged_single_unit", ground.ranged_single_unit());
                dictionary.set("ground_unit", &ground_view);
            }
            if let Some(world_transfer) = skill.world_transfer() {
                let mut transfer = VarDictionary::new();
                match world_transfer {
                    healer_duty_core::SkillWorldTransfer::Teleport => {
                        transfer.set("kind", "teleport");
                        let mut rank_one = PackedStringArray::new();
                        rank_one.push("random");
                        transfer.set("rank_1_destinations", &rank_one);
                        let mut rank_two = PackedStringArray::new();
                        rank_two.push("random");
                        rank_two.push("save_point");
                        transfer.set("rank_2_destinations", &rank_two);
                    }
                    healer_duty_core::SkillWorldTransfer::WarpPortal => {
                        transfer.set("kind", "warp_portal");
                        for rank in 1..=4 {
                            let mut choices = PackedStringArray::new();
                            choices.push("save_point");
                            for slot in 0..rank - 1 {
                                let choice = format!("memo_{slot}");
                                choices.push(&choice);
                            }
                            transfer.set(format!("rank_{rank}_destinations"), &choices);
                        }
                    }
                }
                dictionary.set("world_transfer", &transfer);
            }
            if let Some(crafting_effect) = skill.crafting_effect() {
                let mut crafting = VarDictionary::new();
                match crafting_effect {
                    healer_duty_core::SkillCraftingEffect::AquaBenedicta => {
                        crafting.set("kind", "aqua_benedicta");
                        crafting.set("terrain_requirement", "water");
                        crafting.set("ingredient_item_id", "empty_bottle");
                        crafting.set("ingredient_quantity", 1);
                        crafting.set("product_item_id", "holy_water");
                        crafting.set("product_quantity", 1);
                        crafting.set("request_kind", "use_skill");
                    }
                }
                dictionary.set("crafting_effect", &crafting);
            }
            dictionary.set(
                "activation_kind",
                match skill.activation() {
                    SkillActivationKind::Active => "active",
                    SkillActivationKind::Passive => "passive",
                },
            );
            dictionary.set(
                "effect_scope",
                match skill.effect_scope() {
                    SkillEffectScope::SingleTarget => "single_target",
                    SkillEffectScope::PartyArea => "party_area",
                    SkillEffectScope::HostileArea => "hostile_area",
                },
            );
            dictionary.set("max_rank", i64::from(skill.max_rank()));
            dictionary.set("learned_rank", i64::from(learned_rank));
            dictionary.set("selected_rank", i64::from(selected_rank));
            if skill.damage_element() == Some(healer_duty_core::Element::Holy) {
                dictionary.set("damage_element", "holy");
            }
            dictionary.set("execution_state", rank_parameters.execution_state().key());
            dictionary.set("dex_cast_reduction", skill.dex_cast_reduction());
            if rank_parameters.execution_state().is_usable() {
                dictionary.set("mana_cost", i64::from(rank_parameters.mana_cost()));
                dictionary.set("hp_cost", i64::from(rank_parameters.hp_cost()));
                dictionary.set("cast_ticks", i64::from(rank_parameters.cast_ticks()));
                dictionary.set(
                    "cooldown_ticks",
                    i64::from(rank_parameters.cooldown_ticks()),
                );
                dictionary.set("gcd_ticks", i64::from(rank_parameters.gcd_ticks()));
                dictionary.set(
                    "recovery_ticks",
                    i64::from(rank_parameters.recovery_ticks()),
                );
                dictionary.set("range_m", i64::from(rank_parameters.range_m()));
            }
            let mut ranks = VarArray::new();
            for rank in 1..=skill.max_rank() {
                let parameters = skill.rank_parameters(rank).expect("ranks are contiguous");
                let mut rank_view = VarDictionary::new();
                rank_view.set("rank", i64::from(rank));
                if let Some(display_name) = parameters.display_name() {
                    rank_view.set("display_name", display_name);
                }
                rank_view.set("execution_state", parameters.execution_state().key());
                if parameters.execution_state().is_usable() {
                    rank_view.set("mana_cost", i64::from(parameters.mana_cost()));
                    rank_view.set("hp_cost", i64::from(parameters.hp_cost()));
                    rank_view.set("cast_ticks", i64::from(parameters.cast_ticks()));
                    rank_view.set("cooldown_ticks", i64::from(parameters.cooldown_ticks()));
                    rank_view.set("gcd_ticks", i64::from(parameters.gcd_ticks()));
                    rank_view.set("recovery_ticks", i64::from(parameters.recovery_ticks()));
                    rank_view.set("range_m", i64::from(parameters.range_m()));
                    rank_view.set(
                        "effect_power_basis_points",
                        i64::from(parameters.effect().power_basis_points()),
                    );
                    rank_view.set(
                        "effect_flat_amount",
                        i64::from(parameters.effect().flat_amount()),
                    );
                    rank_view.set(
                        "effect_duration_ticks",
                        i64::from(parameters.effect().duration_ticks()),
                    );
                }
                ranks.push(&rank_view);
            }
            dictionary.set("rank_parameters", &ranks);
            dictionary.set("requires_line_of_sight", skill.requires_line_of_sight());
            dictionary.set("learned", learned);
            dictionary.set("locked", !learned);
            dictionary.set("practice_fixture", self.practice_fixture_mode);
            presentations.push(&dictionary);
        }
        presentations
    }

    #[func]
    fn commit_party_positions(&mut self, positions: PackedVector3Array) -> bool {
        self.commit_positions(&self.party.clone(), positions)
    }

    #[func]
    fn commit_demo_positions(&mut self, positions: PackedVector3Array) -> bool {
        let mut entities = self.party.clone();
        if let Some(enemy) = self.training_enemy {
            entities.push(enemy);
        }
        self.commit_positions(&entities, positions)
    }

    #[func]
    fn party_positions(&self) -> PackedVector3Array {
        self.positions(&self.party)
    }

    #[func]
    fn demo_positions(&self) -> PackedVector3Array {
        let mut entities = self.party.clone();
        if let Some(enemy) = self.training_enemy {
            entities.push(enemy);
        }
        self.positions(&entities)
    }

    #[func]
    fn field_spawn_points(&self) -> PackedVector3Array {
        self.simulation.field_spawn_points("forest").map_or_else(
            PackedVector3Array::new,
            |points| {
                points
                    .into_iter()
                    .map(|point| Vector3::new(point.x(), point.y(), point.z()))
                    .collect()
            },
        )
    }

    #[func]
    fn field_spawn_candidates_due(&self) -> bool {
        self.simulation.field_spawn_candidates_due("forest")
    }

    #[func]
    fn set_field_spawn_candidates(&mut self, indices: PackedInt64Array) -> bool {
        let indices = indices
            .as_slice()
            .iter()
            .filter_map(|index| usize::try_from(*index).ok())
            .collect::<Vec<_>>();
        match self
            .simulation
            .set_field_spawn_candidates("forest", &indices)
        {
            Ok(()) => true,
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn boss_spawn_points(&self, encounter_id: GString) -> PackedVector3Array {
        let Some(content) = self.content.as_ref() else {
            return PackedVector3Array::new();
        };
        self.simulation
            .boss_spawn_points(encounter_id.to_string().as_str(), content)
            .map_or_else(PackedVector3Array::new, |points| {
                points
                    .into_iter()
                    .map(|point| Vector3::new(point.x(), point.y(), point.z()))
                    .collect()
            })
    }

    #[func]
    fn boss_spawn_candidates_due(&self, encounter_id: GString) -> bool {
        self.simulation
            .boss_spawn_candidates_due(encounter_id.to_string().as_str())
    }

    #[func]
    fn set_boss_spawn_candidates(
        &mut self,
        encounter_id: GString,
        indices: PackedInt64Array,
    ) -> bool {
        let indices = indices
            .as_slice()
            .iter()
            .filter_map(|index| usize::try_from(*index).ok())
            .collect::<Vec<_>>();
        let Some(content) = self.content.as_ref() else {
            return false;
        };
        match self.simulation.set_boss_spawn_candidates(
            content,
            encounter_id.to_string().as_str(),
            &indices,
        ) {
            Ok(()) => true,
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn boss_summon_spawn_points(&self, encounter_id: GString) -> PackedVector3Array {
        self.content
            .as_ref()
            .and_then(|content| {
                self.simulation
                    .boss_summon_spawn_points(encounter_id.to_string().as_str(), content)
            })
            .map_or_else(PackedVector3Array::new, |points| {
                points
                    .into_iter()
                    .map(|point| Vector3::new(point.x(), point.y(), point.z()))
                    .collect()
            })
    }

    #[func]
    fn boss_summon_candidates_due(&self, encounter_id: GString) -> bool {
        let Some(content) = self.content.as_ref() else {
            return false;
        };
        self.simulation
            .boss_summon_candidates_due(content, encounter_id.to_string().as_str())
    }

    #[func]
    fn set_boss_summon_candidates(
        &mut self,
        encounter_id: GString,
        indices: PackedInt64Array,
    ) -> bool {
        let indices = indices
            .as_slice()
            .iter()
            .filter_map(|index| usize::try_from(*index).ok())
            .collect::<Vec<_>>();
        let Some(content) = self.content.as_ref() else {
            return false;
        };
        match self.simulation.set_boss_summon_candidates(
            content,
            encounter_id.to_string().as_str(),
            &indices,
        ) {
            Ok(()) => true,
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn rechallenge_boss(&mut self, encounter_id: GString) -> i64 {
        let Some(content) = self.content.as_ref() else {
            return -1;
        };
        let encounter_id = encounter_id.to_string();
        let previous_boss = self.simulation.boss_actor(&encounter_id);
        match self
            .simulation
            .rechallenge_boss(content, encounter_id.as_str())
        {
            Ok(actor) => {
                if let Some(previous_boss) = previous_boss
                    && let Some(manager) = self.routine_manager.as_mut()
                {
                    manager.retire_monster_actor(previous_boss);
                }
                i64::try_from(actor.as_u64()).unwrap_or(-1)
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                -1
            }
        }
    }

    #[func]
    fn can_rechallenge_boss(&self, encounter_id: GString) -> bool {
        self.content.as_ref().is_some_and(|content| {
            self.simulation
                .can_rechallenge_boss(content, encounter_id.to_string().as_str())
        })
    }

    fn sync_party_routine_assignment(&mut self) {
        let Some(manager) = self.routine_manager.as_mut() else {
            self.party_routine_assignment = None;
            return;
        };
        if !self.field_mode || self.practice_fixture_mode || manager.active_revision().is_none() {
            if let Some((actor, _)) = self.party_routine_assignment.take() {
                manager.unassign(actor, RoutineKind::Party);
            }
            self.party_routine_error = None;
            return;
        }

        let enabled = self.simulation.autonomous_hunting_enabled();
        let owner = self.simulation.party_hunting_owner();
        let mode = self.simulation.party_hunting_mode();
        if !enabled || owner.is_none() {
            if let Some((actor, _)) = self.party_routine_assignment.take() {
                manager.unassign(actor, RoutineKind::Party);
            }
            if !enabled {
                self.party_routine_error = None;
            }
            return;
        }
        let owner = owner.expect("checked above");
        let routine_id = match mode {
            PartyHuntingMode::Camp => "party.camp_hunting",
            PartyHuntingMode::MoveWithPlayer => "party.mobile_hunting",
        };
        if self
            .party_routine_assignment
            .as_ref()
            .is_some_and(|(actor, assigned)| *actor == owner && assigned == routine_id)
        {
            return;
        }
        if let Some((actor, _)) = self.party_routine_assignment.take() {
            manager.unassign(actor, RoutineKind::Party);
        }
        if self.party_routine_error.is_some() {
            return;
        }
        match manager.assign_party(owner, routine_id) {
            Ok(()) => {
                self.party_routine_assignment = Some((owner, routine_id.to_owned()));
                self.party_routine_error = None;
            }
            Err(error) => self.party_routine_error = Some(error.to_string()),
        }
    }

    /// Configures and activates the external routine root. Failure leaves ordinary field play
    /// available through the built-in provider.
    #[func]
    fn configure_monster_routines_root(&mut self, root: GString) -> bool {
        let mut candidate = RoutineManager::new(PathBuf::from(root.to_string()));
        match candidate.activate() {
            Ok(_) => {
                self.routine_manager = Some(candidate);
                self.player_growth_stats_enabled = false;
                self.player_growth_skills_enabled = false;
                self.player_growth_error = None;
                self.growth_last_attempts.clear();
                self.growth_actor_errors.clear();
                self.growth_manual_suppression.clear();
                self.party_routine_assignment = None;
                self.party_routine_error = None;
                self.routine_last_error = None;
                self.sync_party_routine_assignment();
                true
            }
            Err(error) => {
                if self.routine_manager.is_none() {
                    self.routine_manager = Some(candidate);
                }
                self.routine_last_error = Some(error.to_string());
                false
            }
        }
    }

    /// Generic name for the shared behavior/growth/party routine manager configuration.
    #[func]
    fn configure_routines_root(&mut self, root: GString) -> bool {
        self.configure_monster_routines_root(root)
    }

    #[func]
    fn validate_routines(&mut self) -> bool {
        let Some(manager) = self.routine_manager.as_ref() else {
            self.routine_last_error = Some("routine root is not configured".to_owned());
            return false;
        };
        match manager.validate() {
            Ok(_) => {
                self.routine_last_error = None;
                true
            }
            Err(error) => {
                self.routine_last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn reload_monster_routines(&mut self) -> bool {
        let Some(manager) = self.routine_manager.as_mut() else {
            self.routine_last_error = Some("monster routine root is not configured".to_owned());
            return false;
        };
        match manager.reload() {
            Ok(_) => {
                self.routine_last_error = None;
                self.growth_last_attempts.clear();
                self.growth_actor_errors.clear();
                self.growth_manual_suppression.clear();
                self.party_routine_assignment = None;
                self.party_routine_error = None;
                self.sync_party_routine_assignment();
                true
            }
            Err(error) => {
                self.routine_last_error = Some(error.to_string());
                false
            }
        }
    }

    /// Reloads all configured routine domains without resetting Simulation state.
    #[func]
    fn reload_routines(&mut self) -> bool {
        self.reload_monster_routines()
    }

    #[func]
    fn player_behavior_slots(&self) -> VarArray {
        let mut result = VarArray::new();
        if let Some(manager) = self.routine_manager.as_ref() {
            for slot in manager.player_slots() {
                let mut entry = VarDictionary::new();
                entry.set("slot_id", slot.slot_id.as_str());
                entry.set("display_name", slot.display_name.as_str());
                entry.set("routine_id", slot.routine_id.as_str());
                result.push(&entry);
            }
        }
        result
    }

    #[func]
    fn select_player_behavior_slot(&mut self, slot_id: GString) -> bool {
        let slot_id = slot_id.to_string();
        if slot_id.is_empty() {
            if let (Some(manager), Some(player)) = (self.routine_manager.as_mut(), self.player_id) {
                manager.unassign(player, healer_duty_routines::RoutineKind::Behavior);
            }
            self.player_routine_slot = None;
            self.player_routine_error = None;
            self.player_routine_movement_target = None;
            return true;
        }
        let (Some(manager), Some(player)) = (self.routine_manager.as_mut(), self.player_id) else {
            self.player_routine_error = Some("行動ルーチンの管理元が利用できません。".to_owned());
            return false;
        };
        match manager.select_player_slot(player, &slot_id) {
            Ok(()) => {
                self.player_routine_slot = Some(slot_id);
                self.player_routine_error = None;
                self.player_routine_movement_target = None;
                true
            }
            Err(error) => {
                self.player_routine_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn player_routine_status(&self) -> VarDictionary {
        let mut status = VarDictionary::new();
        status.set(
            "selected_slot_id",
            self.player_routine_slot.as_deref().unwrap_or(""),
        );
        status.set(
            "movement_target_id",
            self.player_routine_movement_target.map_or(-1, godot_id),
        );
        status.set("error", self.player_routine_error.as_deref().unwrap_or(""));
        status.set(
            "active_revision",
            self.routine_manager
                .as_ref()
                .and_then(RoutineManager::active_revision)
                .unwrap_or(""),
        );
        status
    }

    #[func]
    fn clear_player_routine_movement(&mut self) {
        self.player_routine_movement_target = None;
    }

    #[func]
    fn player_growth_slots(&self) -> VarArray {
        let mut result = VarArray::new();
        if let Some(manager) = self.routine_manager.as_ref() {
            for slot in manager.player_growth_slots() {
                let mut entry = VarDictionary::new();
                entry.set("slot_id", slot.slot_id.as_str());
                entry.set("display_name", slot.display_name.as_str());
                entry.set("routine_id", slot.routine_id.as_str());
                result.push(&entry);
            }
        }
        result
    }

    #[func]
    fn select_player_growth_slot(&mut self, slot_id: GString) -> bool {
        let slot_id = slot_id.to_string();
        if slot_id.is_empty() {
            if let (Some(manager), Some(player)) = (self.routine_manager.as_mut(), self.player_id) {
                manager.unassign(player, RoutineKind::Growth);
            }
            self.player_growth_slot = None;
            self.player_growth_error = None;
            self.growth_last_attempts.clear();
            self.growth_manual_suppression
                .retain(|(actor, _)| Some(*actor) != self.player_id);
            return true;
        }
        let (Some(manager), Some(player)) = (self.routine_manager.as_mut(), self.player_id) else {
            self.player_growth_error = Some("育成ルーチンの管理元が利用できません。".to_owned());
            return false;
        };
        match manager.select_player_growth_slot(player, &slot_id) {
            Ok(()) => {
                self.player_growth_slot = Some(slot_id);
                self.player_growth_error = None;
                self.growth_last_attempts.clear();
                self.growth_manual_suppression
                    .retain(|(actor, _)| Some(*actor) != self.player_id);
                true
            }
            Err(error) => {
                self.player_growth_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn set_player_growth_automation(&mut self, stats_enabled: bool, skills_enabled: bool) -> bool {
        if (stats_enabled || skills_enabled)
            && (!self.field_mode
                || self.practice_fixture_mode
                || self
                    .player_growth_slot
                    .as_deref()
                    .unwrap_or_default()
                    .is_empty())
        {
            self.player_growth_error = Some("通常fieldで育成slotを選択してください。".to_owned());
            self.player_growth_stats_enabled = false;
            self.player_growth_skills_enabled = false;
            return false;
        }
        self.player_growth_stats_enabled = stats_enabled;
        self.player_growth_skills_enabled = skills_enabled;
        self.player_growth_error = None;
        self.growth_last_attempts
            .retain(|(_, domain), _| match domain {
                GrowthDomain::Stats => stats_enabled,
                GrowthDomain::Skills => skills_enabled,
            });
        self.growth_manual_suppression
            .retain(|(_, domain)| match domain {
                GrowthDomain::Stats => stats_enabled,
                GrowthDomain::Skills => skills_enabled,
            });
        true
    }

    #[func]
    fn stop_player_growth_automation(&mut self) {
        self.player_growth_stats_enabled = false;
        self.player_growth_skills_enabled = false;
        self.player_growth_error = None;
        self.growth_manual_suppression
            .retain(|(actor, _)| Some(*actor) != self.player_id);
    }

    #[func]
    fn player_growth_status(&self) -> VarDictionary {
        let mut status = VarDictionary::new();
        status.set(
            "selected_slot_id",
            self.player_growth_slot.as_deref().unwrap_or_default(),
        );
        status.set("stats_enabled", self.player_growth_stats_enabled);
        status.set("skills_enabled", self.player_growth_skills_enabled);
        status.set(
            "error",
            self.player_growth_error.as_deref().unwrap_or_default(),
        );
        status.set("combat_active", self.simulation.combat_active());
        status.set(
            "active_revision",
            self.player_id
                .and_then(|actor| {
                    self.routine_manager
                        .as_ref()
                        .and_then(|manager| manager.active_growth_revision(actor))
                })
                .unwrap_or_default(),
        );
        status
    }

    /// Called by the scene adapter only after a successful, unpaused field tick.
    /// Actor selection stays host-owned; each actor/domain pass is attempted at most once for an
    /// unchanged progression, slot and active source revision.
    #[func]
    fn process_growth_routines(&mut self) -> VarArray {
        let mut results = VarArray::new();
        if !self.field_mode || self.practice_fixture_mode || self.simulation.combat_active() {
            return results;
        }
        let Some(content) = self.content.clone() else {
            return results;
        };
        let Some(manager) = self.routine_manager.as_mut() else {
            return results;
        };
        const MAX_GROWTH_ACTIONS_PER_TICK: usize = 8;
        let characters = self.simulation.persistent_characters();
        let mut actions = 0;
        for (_, actor) in characters {
            let Some((role, base_level, stat_points, skill_points)) = self
                .simulation
                .progression_character(actor)
                .map(|character| {
                    (
                        character.role(),
                        character.base_level(),
                        character.unspent_stat_points(),
                        character.unspent_skill_points(),
                    )
                })
            else {
                continue;
            };
            let is_player = self.player_id == Some(actor);
            let domains = [GrowthDomain::Stats, GrowthDomain::Skills];
            for domain in domains {
                if actions >= MAX_GROWTH_ACTIONS_PER_TICK {
                    return results;
                }
                let enabled = if is_player {
                    match domain {
                        GrowthDomain::Stats => self.player_growth_stats_enabled,
                        GrowthDomain::Skills => self.player_growth_skills_enabled,
                    }
                } else {
                    domain == GrowthDomain::Stats
                        && role != healer_duty_core::ProgressionRole::Player
                        // Keep the initial NPC build unallocated until its first Base level-up.
                        && base_level > 1
                };
                if !enabled || (is_player && self.player_growth_slot.is_none()) {
                    continue;
                }
                let key = (actor, domain);
                if self.growth_manual_suppression.remove(&key) {
                    continue;
                }
                let points_available = match domain {
                    GrowthDomain::Stats => stat_points > 0,
                    GrowthDomain::Skills => skill_points > 0,
                };
                if !points_available
                    || self
                        .simulation
                        .world()
                        .entity(actor)
                        .is_none_or(|entity| !entity.is_alive())
                {
                    continue;
                }
                let selected_slot = if is_player {
                    self.player_growth_slot.as_deref().unwrap_or_default()
                } else {
                    ""
                };
                let active_revision = manager
                    .active_growth_revision(actor)
                    .or_else(|| manager.active_revision())
                    .unwrap_or_default();
                let Some(signature) = growth_attempt_fingerprint(
                    &self.simulation,
                    actor,
                    domain,
                    selected_slot,
                    enabled,
                    active_revision,
                ) else {
                    continue;
                };
                if !growth_attempt_is_new(&mut self.growth_last_attempts, key, &signature) {
                    continue;
                }
                actions += 1;
                let result = self
                    .simulation
                    .apply_growth_routine(&content, actor, domain, manager);
                match result {
                    Ok(Some(GrowthDecision::Wait)) | Ok(None) => {
                        self.growth_actor_errors.remove(&key);
                    }
                    Ok(Some(decision)) => {
                        self.growth_actor_errors.remove(&key);
                        if is_player {
                            self.player_growth_error = None;
                        }
                        let mut entry = VarDictionary::new();
                        entry.set("actor_id", godot_id(actor));
                        entry.set("domain", domain.as_str());
                        match decision {
                            GrowthDecision::AllocateStat { stat, count } => {
                                entry.set("kind", "allocate_stat");
                                entry.set("stat", stat.key());
                                entry.set("count", i64::from(count));
                            }
                            GrowthDecision::LearnSkillNode { node_id } => {
                                entry.set("kind", "learn_skill_node");
                                entry.set("node_id", node_id.as_str());
                            }
                            GrowthDecision::Wait => unreachable!(),
                        }
                        results.push(&entry);
                    }
                    Err(error) => {
                        let message = error.to_string();
                        self.growth_actor_errors.insert(key, message.clone());
                        if is_player {
                            match domain {
                                GrowthDomain::Stats => self.player_growth_stats_enabled = false,
                                GrowthDomain::Skills => self.player_growth_skills_enabled = false,
                            }
                            self.player_growth_error = Some(message);
                        }
                    }
                }
            }
        }
        results
    }

    #[func]
    fn monster_routine_status(&self) -> VarDictionary {
        let mut status = VarDictionary::new();
        let Some(manager) = self.routine_manager.as_ref() else {
            status.set("configured", false);
            status.set("ready", false);
            status.set(
                "last_error",
                self.routine_last_error.as_deref().unwrap_or(""),
            );
            return status;
        };
        status.set("configured", true);
        status.set("ready", manager.active_revision().is_some());
        status.set("active_revision", manager.active_revision().unwrap_or(""));
        status.set(
            "active_routine_count",
            manager.active_routine_count() as i64,
        );
        status.set(
            "routed_monster_instances",
            manager.routed_monster_instance_count() as i64,
        );
        status.set(
            "routed_npc_instances",
            manager.routed_npc_instance_count() as i64,
        );
        status.set(
            "calls",
            i64::try_from(manager.metrics().calls).unwrap_or(i64::MAX),
        );
        status.set(
            "last_error",
            self.routine_last_error.as_deref().unwrap_or(""),
        );
        let mut failures = VarArray::new();
        for failure in &self.routine_failures {
            let mut entry = VarDictionary::new();
            if let Some(actor) = failure.actor() {
                entry.set("actor_id", godot_id(actor));
            }
            entry.set("tick", i64::try_from(failure.tick()).unwrap_or(i64::MAX));
            entry.set(
                "domain",
                match failure.domain() {
                    RoutineDomain::Behavior => "behavior",
                    RoutineDomain::Growth => "growth",
                    RoutineDomain::Party => "party",
                },
            );
            entry.set(
                "kind",
                match failure.kind() {
                    RoutineFailureKind::ProviderError => "provider_error",
                    RoutineFailureKind::InvalidDecision => "invalid_decision",
                },
            );
            failures.push(&entry);
        }
        status.set("last_tick_failures", &failures);
        if let Some(diagnostic) = manager.diagnostics().last() {
            status.set("last_diagnostic_routine", diagnostic.routine_id.as_str());
            status.set(
                "last_diagnostic_actor_id",
                diagnostic.actor_id.as_deref().unwrap_or(""),
            );
            status.set("last_diagnostic_kind", diagnostic.kind.as_str());
            status.set("last_diagnostic_error", diagnostic.error.as_str());
            status.set(
                "last_diagnostic_tick",
                diagnostic.tick.as_deref().unwrap_or(""),
            );
            status.set(
                "last_diagnostic_instructions",
                diagnostic.instructions as i64,
            );
            status.set(
                "last_diagnostic_elapsed_micros",
                diagnostic.elapsed_micros as i64,
            );
        }
        let metrics = manager.metrics();
        let behavior_instances = manager.runtime_instance_count(RoutineKind::Behavior);
        let growth_instances = manager.runtime_instance_count(RoutineKind::Growth);
        let party_instances = manager.runtime_instance_count(RoutineKind::Party);
        status.set("behavior_instances", behavior_instances as i64);
        status.set("growth_instances", growth_instances as i64);
        status.set("party_instances", party_instances as i64);
        status.set(
            "runtime_instances",
            (behavior_instances + growth_instances + party_instances) as i64,
        );
        status.set(
            "quarantined_instances",
            manager.quarantined_instance_count() as i64,
        );
        status.set("behavior_calls", metrics.behavior_calls as i64);
        status.set("growth_calls", metrics.growth_calls as i64);
        status.set("party_calls", metrics.party_calls as i64);
        status.set("instructions_total", metrics.instructions as i64);
        status.set("lua_elapsed_micros", metrics.elapsed_micros as i64);
        status.set("projection_micros", metrics.projection_micros as i64);
        status.set(
            "behavior_elapsed_micros",
            metrics.behavior_elapsed_micros as i64,
        );
        status.set(
            "growth_elapsed_micros",
            metrics.growth_elapsed_micros as i64,
        );
        status.set("party_elapsed_micros", metrics.party_elapsed_micros as i64);
        status.set("peak_call_micros", metrics.peak_call_micros as i64);
        status.set("memory_bytes", manager.used_memory_bytes() as i64);
        status.set("memory_peak_bytes", metrics.peak_memory_bytes as i64);
        match manager.status() {
            Ok(source) => {
                status.set("source_valid", true);
                status.set("root", source.root.to_string_lossy().as_ref());
                status.set("source_revision", source.source_revision.as_str());
                status.set("source_routine_count", source.routine_count as i64);
                status.set(
                    "instance_memory_limit_bytes",
                    source.peak_memory_limit_bytes_per_instance as i64,
                );
                status.set(
                    "tick_instruction_limit",
                    source.tick_instruction_limit as i64,
                );
            }
            Err(error) => {
                status.set("source_valid", false);
                status.set("source_error", error.to_string());
                status.set("root", manager.root().to_string_lossy().as_ref());
            }
        }
        status
    }

    #[func]
    fn routine_manager_status(&self) -> VarDictionary {
        let mut status = self.monster_routine_status();
        if let Some(manager) = self.routine_manager.as_ref() {
            match manager.validate() {
                Ok(_) => {
                    status.set("source_valid", true);
                    status.set("source_error", "");
                }
                Err(error) => {
                    status.set("source_valid", false);
                    status.set("source_error", error.to_string());
                }
            }
        }
        status
    }

    #[func]
    fn routine_manager_list(&self) -> VarArray {
        let mut result = VarArray::new();
        if let Some(manager) = self.routine_manager.as_ref() {
            for routine in manager.list() {
                let mut entry = VarDictionary::new();
                entry.set("id", routine.id);
                entry.set("kind", routine.kind.as_str());
                entry.set("source_bytes", routine.source_bytes as i64);
                result.push(&entry);
            }
        }
        result
    }

    #[func]
    fn routine_diagnostics(&self) -> VarArray {
        let mut result = VarArray::new();
        if let Some(manager) = self.routine_manager.as_ref() {
            for diagnostic in manager.diagnostics() {
                let mut entry = VarDictionary::new();
                entry.set("routine_id", diagnostic.routine_id.as_str());
                entry.set("actor_id", diagnostic.actor_id.as_deref().unwrap_or(""));
                entry.set("revision", diagnostic.revision.as_str());
                entry.set("tick", diagnostic.tick.as_deref().unwrap_or(""));
                entry.set("kind", diagnostic.kind.as_str());
                entry.set("error", diagnostic.error.as_str());
                entry.set("instructions", diagnostic.instructions as i64);
                entry.set("elapsed_micros", diagnostic.elapsed_micros as i64);
                result.push(&entry);
            }
        }
        result
    }

    /// Returns only the cached metrics from the most recent core tick; does not read files.
    #[func]
    fn routine_tick_metrics(&self) -> VarDictionary {
        let mut result = VarDictionary::new();
        if let Some(manager) = self.routine_manager.as_ref() {
            let metrics = manager.metrics();
            result.set("calls", metrics.last_tick_calls as i64);
            result.set(
                "lua_elapsed_micros",
                metrics.last_tick_elapsed_micros as i64,
            );
            result.set(
                "projection_micros",
                metrics.last_tick_projection_micros as i64,
            );
            result.set("instructions", metrics.last_tick_instructions as i64);
            result.set(
                "party_candidate_rows",
                metrics.last_tick_party_candidate_rows as i64,
            );
            result.set(
                "party_candidates",
                metrics.last_tick_party_candidates as i64,
            );
        }
        result
    }

    #[func]
    fn commit_actor_positions(
        &mut self,
        ids: PackedInt64Array,
        positions: PackedVector3Array,
    ) -> bool {
        if ids.len() != positions.len() {
            self.last_error = Some("actor ID and position counts differ".to_owned());
            return false;
        }
        let mut updates = Vec::with_capacity(ids.len());
        for index in 0..ids.len() {
            let (Some(raw_id), Some(position)) = (ids.get(index), positions.get(index)) else {
                self.last_error = Some(format!("actor position row {index} is incomplete"));
                return false;
            };
            let Ok(id) = u64::try_from(raw_id) else {
                self.last_error = Some(format!("actor ID at row {index} is negative"));
                return false;
            };
            let position = match WorldPosition::try_new(position.x, position.y, position.z) {
                Ok(position) => position,
                Err(error) => {
                    self.last_error = Some(error.to_string());
                    return false;
                }
            };
            updates.push((EntityId::from_raw(id), position));
        }
        match self.simulation.commit_space_positions(&updates) {
            Ok(()) => true,
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn take_field_lifecycle_events(&mut self) -> VarArray {
        let mut events = VarArray::new();
        for event in self.simulation.take_field_lifecycle_events() {
            let (kind, actor, region_id, monster_id) = match event {
                FieldLifecycleEvent::Spawned {
                    region_id,
                    actor,
                    monster_id,
                } => ("spawned", actor, region_id, monster_id),
                FieldLifecycleEvent::Despawned {
                    region_id,
                    actor,
                    monster_id,
                } => {
                    if let Some(manager) = self.routine_manager.as_mut() {
                        manager.retire_actor(actor);
                    }
                    ("despawned", actor, region_id, monster_id)
                }
            };
            let mut dictionary = VarDictionary::new();
            dictionary.set("kind", kind);
            dictionary.set("actor_id", godot_id(actor));
            dictionary.set("region_id", region_id.as_str());
            dictionary.set("monster_id", monster_id.as_str());
            if let Some(position) = self
                .simulation
                .world()
                .entity(actor)
                .map(|entity| entity.position())
            {
                dictionary.set(
                    "position",
                    Vector3::new(position.x(), position.y(), position.z()),
                );
            }
            if let Some(monster) = self
                .content
                .as_ref()
                .and_then(|content| content.monster(&monster_id))
            {
                dictionary.set("display_name", monster.display_name());
                dictionary.set("appearance_key", monster.appearance_key());
                dictionary.set("max_hp", i64::from(monster.max_hp()));
                dictionary.set("max_mp", i64::from(monster.max_mp()));
                if let Some(speed) = self.simulation.actor_movement_speed_milli_mps(
                    self.content.as_ref().expect("content exists"),
                    actor,
                ) {
                    dictionary.set("movement_speed", f64::from(speed) / 1000.0);
                }
            }
            events.push(&dictionary);
        }
        events
    }

    #[func]
    fn field_actor_kind(&self, actor_raw: i64) -> GString {
        let Ok(actor) = u64::try_from(actor_raw) else {
            return GString::new();
        };
        let Some(registration) = self
            .simulation
            .field_actor_registration(EntityId::from_raw(actor))
        else {
            return GString::new();
        };
        GString::from(match registration.identity().kind() {
            FieldActorKind::Player => "player",
            FieldActorKind::PartyMember => "party_member",
            FieldActorKind::Monster => "monster",
            FieldActorKind::TrainingFixture => "training_fixture",
        })
    }

    #[func]
    fn actor_movement_speed_milli_mps(&self, actor_raw: i64) -> i64 {
        let Ok(actor) = u64::try_from(actor_raw) else {
            return 0;
        };
        let Some(content) = self.content.as_ref() else {
            return 0;
        };
        self.simulation
            .actor_movement_speed_milli_mps(content, EntityId::from_raw(actor))
            .map_or(0, i64::from)
    }

    #[func]
    fn field_actor_display_name(&self, actor_raw: i64) -> GString {
        let Ok(actor) = u64::try_from(actor_raw) else {
            return GString::new();
        };
        self.simulation
            .field_actor_registration(EntityId::from_raw(actor))
            .map_or_else(GString::new, |registration| {
                GString::from(registration.identity().display_name())
            })
    }

    #[func]
    fn evaluate_target_space(
        &mut self,
        source_raw: i64,
        target_raw: i64,
        max_distance_m: f64,
        line_of_sight_clear: bool,
    ) -> VarDictionary {
        let mut dictionary = VarDictionary::new();
        let (Ok(source), Ok(target)) = (u64::try_from(source_raw), u64::try_from(target_raw))
        else {
            self.last_error = Some("entity ID must be non-negative".to_owned());
            return dictionary;
        };
        let query = GodotRayQuery {
            line_of_sight_clear,
        };
        match self.simulation.evaluate_target_space(
            EntityId::from_raw(source),
            EntityId::from_raw(target),
            max_distance_m,
            &query,
        ) {
            Ok(result) => {
                dictionary.set("distance_m", result.distance_m());
                dictionary.set("within_range", result.within_range());
                dictionary.set("line_of_sight", line_of_sight_name(result.line_of_sight()));
                dictionary.set(
                    "line_of_sight_clear",
                    result.line_of_sight() == LineOfSight::Clear,
                );
                dictionary.set("can_target", result.can_target());
                self.last_error = None;
            }
            Err(error) => self.last_error = Some(error.to_string()),
        }
        dictionary
    }

    #[func]
    fn queue_skill(&mut self, actor_raw: i64, target_raw: i64, skill_id: GString) -> bool {
        let (Ok(actor), Ok(target)) = (u64::try_from(actor_raw), u64::try_from(target_raw)) else {
            self.last_error = Some("actor and target IDs must be non-negative".to_owned());
            return false;
        };
        self.pending_requests.push(CombatRequest::use_skill(
            EntityId::from_raw(actor),
            EntityId::from_raw(target),
            skill_id.to_string(),
        ));
        self.last_error = None;
        true
    }

    #[func]
    fn queue_skill_at_rank(
        &mut self,
        actor_raw: i64,
        target_raw: i64,
        skill_id: GString,
        rank_raw: i64,
    ) -> bool {
        let (Ok(actor), Ok(target)) = (u64::try_from(actor_raw), u64::try_from(target_raw)) else {
            self.last_error = Some("actor and target IDs must be non-negative".to_owned());
            return false;
        };
        let Ok(rank) = u8::try_from(rank_raw) else {
            self.last_error = Some("skill rank must be between 1 and 255".to_owned());
            return false;
        };
        self.pending_requests.push(CombatRequest::use_skill_at_rank(
            EntityId::from_raw(actor),
            EntityId::from_raw(target),
            skill_id.to_string(),
            rank,
        ));
        self.last_error = None;
        true
    }

    #[func]
    fn queue_teleport(
        &mut self,
        actor_raw: i64,
        skill_rank_raw: i64,
        destination_name: GString,
        map_id: GString,
        random_candidates: PackedVector3Array,
        save_point_clear: bool,
    ) -> bool {
        let Ok(actor) = u64::try_from(actor_raw) else {
            self.last_error = Some("actor ID must be non-negative".to_owned());
            return false;
        };
        let Ok(skill_rank) = u8::try_from(skill_rank_raw) else {
            self.last_error = Some("Teleport rank must be 1 or 2".to_owned());
            return false;
        };
        let destination = match destination_name.to_string().as_str() {
            "random" => TeleportDestination::Random,
            "save_point" => TeleportDestination::SavePoint,
            _ => {
                self.last_error = Some("Teleport destination is invalid".to_owned());
                return false;
            }
        };
        let mut candidates = Vec::with_capacity(random_candidates.len() as usize);
        for vector in random_candidates.as_slice() {
            match WorldPosition::try_new(vector.x, vector.y, vector.z) {
                Ok(position) => candidates.push(position),
                Err(error) => {
                    self.last_error = Some(error.to_string());
                    return false;
                }
            }
        }
        self.pending_requests.push(CombatRequest::teleport(
            EntityId::from_raw(actor),
            destination,
            skill_rank,
            TeleportPlacement::new(map_id.to_string(), candidates, save_point_clear),
        ));
        self.last_error = None;
        true
    }

    #[func]
    fn queue_warp_portal(
        &mut self,
        actor_raw: i64,
        skill_rank_raw: i64,
        destination_name: GString,
        memo_slot_raw: i64,
        x: f64,
        y: f64,
        z: f64,
        ground_valid: bool,
        line_of_sight_raw: i64,
    ) -> bool {
        let Ok(actor) = u64::try_from(actor_raw) else {
            self.last_error = Some("actor ID must be non-negative".to_owned());
            return false;
        };
        let Ok(skill_rank) = u8::try_from(skill_rank_raw) else {
            self.last_error = Some("AL_WARP rank must be between 1 and 4".to_owned());
            return false;
        };
        let destination = match destination_name.to_string().as_str() {
            "save_point" => WarpPortalDestination::SavePoint,
            "memo" => match u8::try_from(memo_slot_raw) {
                Ok(slot) => WarpPortalDestination::Memo { slot },
                Err(_) => {
                    self.last_error =
                        Some("AL_WARP memo slot must be between 0 and 255".to_owned());
                    return false;
                }
            },
            _ => {
                self.last_error = Some("AL_WARP destination is invalid".to_owned());
                return false;
            }
        };
        let line_of_sight = match line_of_sight_raw {
            0 => LineOfSight::Clear,
            1 => LineOfSight::Blocked,
            2 => LineOfSight::NotQueried,
            _ => {
                self.last_error = Some("ground LOS must be 0, 1, or 2".to_owned());
                return false;
            }
        };
        let position = match WorldPosition::try_new(x as f32, y as f32, z as f32) {
            Ok(position) => position,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        let actor = EntityId::from_raw(actor);
        self.pending_requests.push(CombatRequest::warp_portal(
            actor,
            destination,
            skill_rank,
            position,
        ));
        self.pending_ground_positions.push(GroundPositionQuery::new(
            actor,
            position,
            ground_valid,
            line_of_sight,
        ));
        self.last_error = None;
        true
    }

    #[func]
    fn queue_register_warp_memo(&mut self, actor_raw: i64) -> bool {
        let Ok(actor) = u64::try_from(actor_raw) else {
            self.last_error = Some("actor ID must be non-negative".to_owned());
            return false;
        };
        self.pending_requests
            .push(CombatRequest::register_warp_memo(EntityId::from_raw(actor)));
        self.last_error = None;
        true
    }

    #[func]
    fn take_world_transfers(&mut self) -> VarArray {
        let mut transfers = VarArray::new();
        for transfer in std::mem::take(&mut self.world_transfers) {
            let destination = transfer.to();
            let position = destination.position();
            let mut item = VarDictionary::new();
            item.set("actor_id", godot_id(transfer.actor()));
            item.set("map_id", destination.map_id());
            item.set("from_x", f64::from(transfer.from().x()));
            item.set("from_y", f64::from(transfer.from().y()));
            item.set("from_z", f64::from(transfer.from().z()));
            item.set("x", f64::from(position.x()));
            item.set("y", f64::from(position.y()));
            item.set("z", f64::from(position.z()));
            if let Some(ground_unit_id) = transfer.ground_unit_id() {
                item.set(
                    "ground_unit_id",
                    i64::try_from(ground_unit_id.as_u64()).unwrap_or(i64::MAX),
                );
            }
            transfers.push(&item);
        }
        transfers
    }

    #[func]
    fn queue_skill_at_ground(
        &mut self,
        actor_raw: i64,
        skill_id: GString,
        x: f64,
        y: f64,
        z: f64,
        ground_valid: bool,
        line_of_sight_raw: i64,
    ) -> bool {
        self.queue_ground_skill(
            actor_raw,
            skill_id,
            x,
            y,
            z,
            ground_valid,
            line_of_sight_raw,
            None,
        )
    }

    #[func]
    fn queue_skill_at_ground_rank(
        &mut self,
        actor_raw: i64,
        skill_id: GString,
        rank_raw: i64,
        x: f64,
        y: f64,
        z: f64,
        ground_valid: bool,
        line_of_sight_raw: i64,
    ) -> bool {
        let Ok(rank) = u8::try_from(rank_raw) else {
            self.last_error = Some("skill rank must be between 1 and 255".to_owned());
            return false;
        };
        self.queue_ground_skill(
            actor_raw,
            skill_id,
            x,
            y,
            z,
            ground_valid,
            line_of_sight_raw,
            Some(rank),
        )
    }

    #[func]
    fn set_ground_position_result(
        &mut self,
        actor_raw: i64,
        x: f64,
        y: f64,
        z: f64,
        ground_valid: bool,
        line_of_sight_raw: i64,
    ) -> bool {
        let Ok(actor) = u64::try_from(actor_raw) else {
            self.last_error = Some("actor ID must be non-negative".to_owned());
            return false;
        };
        let line_of_sight = match line_of_sight_raw {
            0 => LineOfSight::Clear,
            1 => LineOfSight::Blocked,
            2 => LineOfSight::NotQueried,
            _ => {
                self.last_error = Some("ground LOS must be 0, 1, or 2".to_owned());
                return false;
            }
        };
        let position = match WorldPosition::try_new(x as f32, y as f32, z as f32) {
            Ok(position) => position,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        self.pending_ground_positions.push(GroundPositionQuery::new(
            EntityId::from_raw(actor),
            position,
            ground_valid,
            line_of_sight,
        ));
        self.last_error = None;
        true
    }

    #[func]
    fn set_terrain_attributes_result(
        &mut self,
        actor_raw: i64,
        x: f64,
        y: f64,
        z: f64,
        water: bool,
    ) -> bool {
        let Ok(actor) = u64::try_from(actor_raw) else {
            self.last_error = Some("actor ID must be non-negative".to_owned());
            return false;
        };
        let position = match WorldPosition::try_new(x as f32, y as f32, z as f32) {
            Ok(position) => position,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        self.pending_terrain_attributes
            .push(TerrainAttributesQuery::new(
                EntityId::from_raw(actor),
                position,
                TerrainAttributes::new(water),
            ));
        self.last_error = None;
        true
    }

    fn queue_ground_skill(
        &mut self,
        actor_raw: i64,
        skill_id: GString,
        x: f64,
        y: f64,
        z: f64,
        ground_valid: bool,
        line_of_sight_raw: i64,
        rank: Option<u8>,
    ) -> bool {
        let Ok(actor) = u64::try_from(actor_raw) else {
            self.last_error = Some("actor ID must be non-negative".to_owned());
            return false;
        };
        let line_of_sight = match line_of_sight_raw {
            0 => LineOfSight::Clear,
            1 => LineOfSight::Blocked,
            2 => LineOfSight::NotQueried,
            _ => {
                self.last_error = Some("ground LOS must be 0, 1, or 2".to_owned());
                return false;
            }
        };
        let position = match WorldPosition::try_new(x as f32, y as f32, z as f32) {
            Ok(position) => position,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        let actor = EntityId::from_raw(actor);
        self.pending_requests.push(match rank {
            Some(rank) => {
                CombatRequest::use_skill_at_ground_rank(actor, position, skill_id.to_string(), rank)
            }
            None => CombatRequest::use_skill_at_ground(actor, position, skill_id.to_string()),
        });
        self.pending_ground_positions.push(GroundPositionQuery::new(
            actor,
            position,
            ground_valid,
            line_of_sight,
        ));
        self.last_error = None;
        true
    }

    #[func]
    fn ground_unit_projections(&self) -> VarArray {
        let mut units = VarArray::new();
        for unit in self.simulation.ground_unit_projections() {
            let mut value = VarDictionary::new();
            value.set("id", i64::try_from(unit.id().as_u64()).unwrap_or(i64::MAX));
            value.set("owner_id", godot_id(unit.owner()));
            value.set("skill_id", unit.skill_id());
            value.set("x", f64::from(unit.position().x()));
            value.set("y", f64::from(unit.position().y()));
            value.set("z", f64::from(unit.position().z()));
            value.set("layout", i64::from(unit.layout()));
            value.set(
                "expires_at_tick",
                i64::try_from(unit.expires_at_tick()).unwrap_or(i64::MAX),
            );
            if let Some(portal) = unit.warp_portal() {
                let mut portal_view = VarDictionary::new();
                portal_view.set("skill_rank", i64::from(portal.skill_rank()));
                portal_view.set("destination_map_id", portal.destination_map_id());
                portal_view.set("destination_x", f64::from(portal.destination().x()));
                portal_view.set("destination_y", f64::from(portal.destination().y()));
                portal_view.set("destination_z", f64::from(portal.destination().z()));
                portal_view.set(
                    "opens_at_tick",
                    i64::try_from(portal.opens_at_tick()).unwrap_or(i64::MAX),
                );
                portal_view.set(
                    "expires_at_tick",
                    i64::try_from(portal.expires_at_tick()).unwrap_or(i64::MAX),
                );
                portal_view.set("remaining_entries", i64::from(portal.remaining_entries()));
                portal_view.set("active", portal.active());
                value.set("warp_portal", &portal_view);
            }
            units.push(&value);
        }
        units
    }

    #[func]
    fn queue_normal_attack(&mut self, actor_raw: i64, target_raw: i64) -> bool {
        let (Ok(actor), Ok(target)) = (u64::try_from(actor_raw), u64::try_from(target_raw)) else {
            self.last_error = Some("actor and target IDs must be non-negative".to_owned());
            return false;
        };
        self.pending_requests.push(CombatRequest::normal_attack(
            EntityId::from_raw(actor),
            EntityId::from_raw(target),
        ));
        self.last_error = None;
        true
    }

    #[func]
    fn queue_stop_normal_attack(&mut self, actor_raw: i64) -> bool {
        let Ok(actor) = u64::try_from(actor_raw) else {
            self.last_error = Some("actor ID must be non-negative".to_owned());
            return false;
        };
        self.pending_requests
            .push(CombatRequest::stop_normal_attack(EntityId::from_raw(actor)));
        self.last_error = None;
        true
    }

    #[func]
    fn queue_cancel_cast(&mut self, actor_raw: i64) -> bool {
        let Ok(actor) = u64::try_from(actor_raw) else {
            self.last_error = Some("actor ID must be non-negative".to_owned());
            return false;
        };
        self.pending_requests
            .push(CombatRequest::cancel_cast(EntityId::from_raw(actor)));
        self.last_error = None;
        true
    }

    #[func]
    fn queue_practice_damage(&mut self) -> bool {
        let (Some(source), Some(target)) = (
            self.training_enemy,
            self.party
                .iter()
                .find(|member| member.role == "tank")
                .copied(),
        ) else {
            self.last_error = Some("training tank is not initialized".to_owned());
            return false;
        };
        self.pending_training_commands
            .push(TrainingCommand::Damage {
                source: source.id,
                target: target.id,
                amount: 15,
            });
        self.last_error = None;
        true
    }

    #[func]
    fn queue_practice_poison(&mut self) -> bool {
        let (Some(source), Some(target)) = (
            self.training_enemy,
            self.party
                .iter()
                .find(|member| member.role == "tank")
                .copied(),
        ) else {
            self.last_error = Some("training tank is not initialized".to_owned());
            return false;
        };
        self.pending_training_commands
            .push(TrainingCommand::ApplyStatus {
                source: source.id,
                target: target.id,
                status_id: "poison".to_owned(),
            });
        self.last_error = None;
        true
    }

    #[func]
    fn reset_training(&mut self) -> bool {
        if self.field_mode {
            self.last_error = Some("通常フィールドは練習リセットの対象外です。".to_owned());
            return false;
        }
        self.simulation.reset_training_state();
        self.report_actor_metadata.clear();
        self.pending_requests.clear();
        self.pending_ground_positions.clear();
        self.pending_terrain_attributes.clear();
        self.pending_training_commands.clear();
        self.clear_observation_history();
        self.telegraph_ids.clear();
        self.next_telegraph_id = 0;
        self.last_error = None;
        let configured = self.configure_demo_npc_roster();
        if configured {
            self.last_error = None;
        }
        configured
    }

    #[func]
    fn start_combat_session(&mut self) -> bool {
        let Some(enemy) = self.training_enemy else {
            self.last_error = Some("training enemy is not initialized".to_owned());
            return false;
        };
        self.attack_selected_or_training(godot_id(enemy.id))
    }

    #[func]
    fn attack_selected_or_training(&mut self, selected_target_raw: i64) -> bool {
        let Some(enemy) = self.training_enemy else {
            self.last_error = Some("training enemy is not initialized".to_owned());
            return false;
        };
        let selected = u64::try_from(selected_target_raw)
            .ok()
            .map(EntityId::from_raw)
            .unwrap_or(enemy.id);
        self.set_party_order(GString::from("attack"), godot_id(selected))
    }

    #[func]
    fn attack_selected_enemy(&mut self, selected_target_raw: i64) -> bool {
        let Ok(raw) = u64::try_from(selected_target_raw) else {
            self.last_error = Some("敵を選択してください。".to_owned());
            return false;
        };
        let target = EntityId::from_raw(raw);
        let valid_kind = self
            .simulation
            .field_actor_registration(target)
            .is_some_and(|registration| {
                matches!(
                    registration.identity().kind(),
                    FieldActorKind::Monster | FieldActorKind::TrainingFixture
                )
            });
        let alive_enemy = self
            .simulation
            .world()
            .entity(target)
            .is_some_and(|entity| entity.faction() == Faction::Enemy && entity.is_alive());
        if !valid_kind || !alive_enemy {
            self.last_error = Some("選択したEntityIdは生存中の敵ではありません。".to_owned());
            return false;
        }
        self.set_party_order(GString::from("attack"), godot_id(target))
    }

    /// Explicit typed multi-enemy entry point used by the field integration acceptance.
    #[func]
    fn start_combat_session_with_enemies(&mut self, enemy_ids: PackedInt64Array) -> bool {
        if enemy_ids.is_empty() {
            self.last_error = Some("戦闘へ参加させる敵EntityIdがありません。".to_owned());
            return false;
        }
        if self.player_id.is_none() {
            self.last_error = Some("player actor is not initialized".to_owned());
            return false;
        }
        let Some(content) = self.content.as_ref() else {
            self.last_error = Some("content is not initialized".to_owned());
            return false;
        };
        let mut enemies = Vec::with_capacity(enemy_ids.len());
        for raw in enemy_ids.as_slice() {
            let Ok(raw) = u64::try_from(*raw) else {
                self.last_error = Some("enemy EntityId must be non-negative".to_owned());
                return false;
            };
            let enemy = EntityId::from_raw(raw);
            let valid_kind =
                self.simulation
                    .field_actor_registration(enemy)
                    .is_some_and(|registration| {
                        matches!(
                            registration.identity().kind(),
                            FieldActorKind::Monster | FieldActorKind::TrainingFixture
                        )
                    });
            if !valid_kind
                || !self
                    .simulation
                    .world()
                    .entity(enemy)
                    .is_some_and(|entity| entity.is_alive() && entity.faction() == Faction::Enemy)
                || enemies.contains(&enemy)
            {
                self.last_error = Some(format!(
                    "敵EntityId {} が無効、重複、または戦闘不能です",
                    enemy.as_u64()
                ));
                return false;
            }
            enemies.push(enemy);
        }
        let allies = self
            .party
            .iter()
            .map(|member| member.id)
            .collect::<Vec<_>>();
        let mut assignments = Vec::new();
        for actor in self
            .party
            .iter()
            .filter(|member| member.role != "player")
            .map(|member| member.id)
            .chain(enemies.iter().copied())
        {
            let Some(assignment) = self
                .simulation
                .field_actor_registration(actor)
                .and_then(|registration| registration.assignment())
                .cloned()
            else {
                self.last_error = Some(format!(
                    "EntityId {} にNPC assignmentがありません",
                    actor.as_u64()
                ));
                return false;
            };
            assignments.push(assignment);
        }
        if let Err(error) = self.simulation.start_autonomous_combat_session(
            content,
            &allies,
            &enemies,
            &assignments,
        ) {
            self.last_error = Some(error.to_string());
            return false;
        }
        if let Err(error) = self
            .simulation
            .set_party_order(content, PartyOrder::Attack(enemies[0]))
        {
            self.last_error = Some(error.to_string());
            return false;
        }
        self.capture_report_actor_metadata(Some(enemies[0]));
        self.last_error = None;
        true
    }

    #[func]
    fn set_party_order(&mut self, order_name: GString, target_raw: i64) -> bool {
        let order_name = order_name.to_string();
        let order = match order_name.as_str() {
            "follow" => PartyOrder::Follow,
            "wait" => PartyOrder::Wait,
            "gather" => PartyOrder::Gather,
            "retreat" => PartyOrder::Retreat,
            "rest" => PartyOrder::Rest,
            "attack" => match u64::try_from(target_raw) {
                Ok(target) => PartyOrder::Attack(EntityId::from_raw(target)),
                Err(_) => {
                    self.last_error = Some("attack orderには有効なtarget IDが必要です".to_owned());
                    return false;
                }
            },
            _ => {
                self.last_error = Some(format!("未対応のparty order: {order_name}"));
                return false;
            }
        };
        let Some(content) = self.content.as_ref() else {
            self.last_error = Some("demo content is not initialized".to_owned());
            return false;
        };
        let starts_session = matches!(order, PartyOrder::Attack(_))
            && self.simulation.combat_session_summary().is_none();
        let report_target = order.target();
        match self.simulation.set_party_order(content, order) {
            Ok(()) => {
                if starts_session {
                    self.capture_report_actor_metadata(report_target);
                }
                self.sync_party_routine_assignment();
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn set_party_hunting_mode(&mut self, mode_name: GString) -> bool {
        let mode = match mode_name.to_string().as_str() {
            "camp" => PartyHuntingMode::Camp,
            "move_with_player" => PartyHuntingMode::MoveWithPlayer,
            other => {
                self.last_error = Some(format!("未対応の狩りモード: {other}"));
                return false;
            }
        };
        match self.simulation.set_party_hunting_mode(mode) {
            Ok(()) => {
                self.party_routine_error = None;
                self.sync_party_routine_assignment();
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn camp_recovery_available(&self) -> bool {
        self.camp_recovery_blocking_reason().is_empty()
    }

    #[func]
    fn camp_recovery_reason(&self) -> GString {
        let reason = self.camp_recovery_blocking_reason();
        GString::from(reason.as_str())
    }

    #[func]
    fn return_party_to_camp(&mut self) -> VarDictionary {
        let blocking_reason = self.camp_recovery_blocking_reason();
        if !blocking_reason.is_empty() {
            self.last_error = Some(blocking_reason);
            return VarDictionary::new();
        }
        let Some(content) = self.content.clone() else {
            self.last_error = Some("demo content is not initialized".to_owned());
            return VarDictionary::new();
        };
        match self.simulation.return_party_to_camp(&content) {
            Ok(summary) => {
                if let Some(manager) = self.routine_manager.as_mut() {
                    manager.clear_instances();
                }
                self.reset_player_growth_after_camp_recovery();
                self.party_routine_assignment = None;
                self.party_routine_error = None;
                self.player_routine_movement_target = None;
                self.player_routine_error = None;
                self.routine_last_error = None;
                self.routine_failures.clear();
                let mut result = VarDictionary::new();
                result.set("moved_members", i64::from(summary.moved_members()));
                result.set("revived_members", i64::from(summary.revived_members()));
                result.set("cleansed_statuses", i64::from(summary.cleansed_statuses()));
                self.last_error = None;
                result
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                VarDictionary::new()
            }
        }
    }

    #[func]
    fn set_autonomous_hunting(&mut self, enabled: bool) -> bool {
        match self.simulation.set_autonomous_hunting_enabled(enabled) {
            Ok(()) => {
                self.party_routine_error = None;
                self.sync_party_routine_assignment();
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    #[func]
    fn party_state(&self) -> VarDictionary {
        let mut dictionary = VarDictionary::new();
        let order = self.simulation.party_order();
        dictionary.set("order", order.as_str());
        dictionary.set("target_id", order.target().map(godot_id).unwrap_or(-1));
        dictionary.set(
            "hunting_mode",
            self.simulation.party_hunting_mode().as_str(),
        );
        dictionary.set(
            "autonomous_hunting",
            self.simulation.autonomous_hunting_enabled(),
        );
        dictionary.set(
            "hunting_state",
            self.simulation.autonomous_hunting_state().as_str(),
        );
        dictionary.set(
            "hunting_target_id",
            self.simulation
                .autonomous_hunting_target()
                .map(godot_id)
                .unwrap_or(-1),
        );
        dictionary.set(
            "hunting_reason",
            self.simulation.autonomous_hunting_reason(),
        );
        dictionary
    }

    #[func]
    fn party_routine_status(&self) -> VarDictionary {
        let mut status = VarDictionary::new();
        let mode = self.simulation.party_hunting_mode();
        let routine_id = match mode {
            PartyHuntingMode::Camp => "party.camp_hunting",
            PartyHuntingMode::MoveWithPlayer => "party.mobile_hunting",
        };
        let owner = self.simulation.party_hunting_owner();
        status.set("enabled", self.simulation.autonomous_hunting_enabled());
        status.set("mode", mode.as_str());
        status.set("routine_id", routine_id);
        status.set("owner_id", owner.map(godot_id).unwrap_or(-1));
        status.set(
            "assigned",
            self.party_routine_assignment
                .as_ref()
                .is_some_and(|(actor, assigned)| Some(*actor) == owner && assigned == routine_id),
        );
        status.set(
            "last_error",
            self.party_routine_error.as_deref().unwrap_or(""),
        );
        status.set(
            "last_tick_failures",
            i64::try_from(
                self.routine_failures
                    .iter()
                    .filter(|failure| failure.domain() == RoutineDomain::Party)
                    .count(),
            )
            .unwrap_or(i64::MAX),
        );
        if let Some(manager) = self.routine_manager.as_ref() {
            status.set("configured", true);
            status.set("ready", manager.active_revision().is_some());
            status.set("active_revision", manager.active_revision().unwrap_or(""));
            status.set(
                "party_calls",
                i64::try_from(manager.metrics().party_calls).unwrap_or(i64::MAX),
            );
            status.set(
                "party_candidate_rows",
                i64::try_from(manager.metrics().party_candidate_rows).unwrap_or(i64::MAX),
            );
            status.set(
                "party_candidates",
                i64::try_from(manager.metrics().party_candidates).unwrap_or(i64::MAX),
            );
            status.set(
                "runtime_assigned",
                owner.and_then(|actor| manager.assigned_routine(actor, RoutineKind::Party))
                    == Some(routine_id),
            );
        } else {
            status.set("configured", false);
            status.set("ready", false);
            status.set("party_calls", 0);
            status.set("party_candidate_rows", 0);
            status.set("party_candidates", 0);
            status.set("runtime_assigned", false);
        }
        status
    }

    #[func]
    fn request_combat_retreat(&mut self) -> bool {
        let accepted = self.simulation.request_combat_retreat();
        if accepted {
            self.last_error = None;
        } else {
            self.last_error = Some("撤退できる戦闘sessionがありません".to_owned());
        }
        accepted
    }

    #[func]
    fn combat_session_summary(&self) -> VarDictionary {
        let mut dictionary = VarDictionary::new();
        let Some(summary) = self.simulation.combat_session_summary() else {
            return dictionary;
        };
        dictionary.set("active", true);
        dictionary.set(
            "started_at_tick",
            i64::try_from(summary.started_at_tick()).unwrap_or(i64::MAX),
        );
        dictionary.set(
            "elapsed_ticks",
            i64::try_from(summary.elapsed_ticks()).unwrap_or(i64::MAX),
        );
        dictionary
    }

    #[func]
    fn combat_report(&self) -> VarDictionary {
        let mut dictionary = VarDictionary::new();
        let Some(report) = self.simulation.combat_report() else {
            return dictionary;
        };
        dictionary.set("outcome", combat_outcome_name(report.outcome()));
        dictionary.set(
            "started_at_tick",
            i64::try_from(report.started_at_tick()).unwrap_or(i64::MAX),
        );
        dictionary.set(
            "ended_at_tick",
            i64::try_from(report.ended_at_tick()).unwrap_or(i64::MAX),
        );
        dictionary.set(
            "duration_ticks",
            i64::try_from(report.duration_ticks()).unwrap_or(i64::MAX),
        );
        dictionary.set("duration_seconds", report.duration_seconds());
        let mut actors = VarArray::new();
        for actor in report.actor_reports() {
            let mut details = VarDictionary::new();
            details.set("actor_id", godot_id(actor.actor()));
            details.set("faction", faction_name(actor.faction()));
            if let Some(definition_id) = actor.definition_id() {
                details.set("definition_id", definition_id);
            }
            let metadata = self.report_actor_metadata.get(&actor.actor());
            let display_name = metadata
                .map(|identity| identity.display_name.clone())
                .unwrap_or_else(|| report_actor_name(self.role_for(actor.actor()), actor.actor()));
            details.set("display_name", display_name);
            details.set(
                "is_player",
                metadata.is_some_and(|identity| identity.is_player),
            );
            details.set(
                "damage_dealt",
                i64::try_from(actor.damage_dealt()).unwrap_or(i64::MAX),
            );
            details.set(
                "healing_effective",
                i64::try_from(actor.healing_effective()).unwrap_or(i64::MAX),
            );
            details.set(
                "overheal",
                i64::try_from(actor.overheal()).unwrap_or(i64::MAX),
            );
            details.set("healing_efficiency", actor.healing_efficiency());
            details.set(
                "shield_absorbed",
                i64::try_from(actor.shield_absorbed()).unwrap_or(i64::MAX),
            );
            details.set(
                "mana_spent",
                i64::try_from(actor.mana_spent()).unwrap_or(i64::MAX),
            );
            details.set(
                "mana_restored",
                i64::try_from(actor.mana_restored()).unwrap_or(i64::MAX),
            );
            details.set(
                "knockouts",
                i64::try_from(actor.knockouts()).unwrap_or(i64::MAX),
            );
            details.set(
                "revives",
                i64::try_from(actor.revives()).unwrap_or(i64::MAX),
            );
            details.set(
                "cleansed_status_count",
                i64::try_from(actor.cleansed_status_count()).unwrap_or(i64::MAX),
            );
            details.set(
                "beneficial_status_applications",
                i64::try_from(actor.beneficial_status_applications()).unwrap_or(i64::MAX),
            );
            actors.push(&details);
        }
        dictionary.set("actors", &actors);
        if let Some(rewards) = report.reward_summary() {
            let mut reward_view = VarDictionary::new();
            reward_view.set(
                "session_id",
                i64::try_from(rewards.session_id()).unwrap_or(i64::MAX),
            );
            if let Some(failure) = rewards.failure() {
                reward_view.set("failure", reward_failure_name(failure));
            }
            let mut defeated = VarArray::new();
            for monster in rewards.defeated_monsters() {
                let mut entry = VarDictionary::new();
                entry.set("actor_id", godot_id(monster.actor()));
                entry.set("definition_id", monster.definition_id());
                defeated.push(&entry);
            }
            reward_view.set("defeated_monsters", &defeated);
            let mut recipients = VarArray::new();
            for recipient in rewards.recipients() {
                let mut entry = VarDictionary::new();
                entry.set("actor_id", godot_id(recipient.actor()));
                entry.set(
                    "display_name",
                    self.report_actor_metadata
                        .get(&recipient.actor())
                        .map_or_else(
                            || {
                                report_actor_name(
                                    self.role_for(recipient.actor()),
                                    recipient.actor(),
                                )
                            },
                            |identity| identity.display_name.clone(),
                        ),
                );
                entry.set("granted", recipient.granted());
                entry.set(
                    "base_xp",
                    i64::try_from(recipient.base_xp()).unwrap_or(i64::MAX),
                );
                entry.set(
                    "job_xp",
                    i64::try_from(recipient.job_xp()).unwrap_or(i64::MAX),
                );
                entry.set(
                    "currency",
                    i64::try_from(recipient.currency()).unwrap_or(i64::MAX),
                );
                entry.set(
                    "base_levels_gained",
                    i64::from(recipient.base_levels_gained()),
                );
                entry.set(
                    "job_levels_gained",
                    i64::from(recipient.job_levels_gained()),
                );
                if let Some(failure) = recipient.failure() {
                    entry.set("failure", reward_failure_name(failure));
                }
                let mut items = VarArray::new();
                for (item_id, count) in recipient.items() {
                    let mut item = VarDictionary::new();
                    item.set("id", item_id.as_str());
                    item.set("count", i64::from(*count));
                    if let Some(definition) = self
                        .content
                        .as_ref()
                        .and_then(|content| content.item(item_id))
                    {
                        item.set("display_name", definition.display_name());
                    }
                    items.push(&item);
                }
                entry.set("items", &items);
                recipients.push(&entry);
            }
            reward_view.set("recipients", &recipients);
            dictionary.set("rewards", &reward_view);
        }
        dictionary
    }

    #[func]
    fn advance_combat_tick(&mut self, packed_los: PackedInt64Array) -> i64 {
        self.advance_combat_tick_with_space(
            packed_los,
            PackedInt64Array::new(),
            PackedFloat64Array::new(),
        )
    }

    #[func]
    fn advance_combat_tick_with_space(
        &mut self,
        packed_los: PackedInt64Array,
        packed_spatial_ids: PackedInt64Array,
        packed_spatial_values: PackedFloat64Array,
    ) -> i64 {
        self.advance_combat_tick_with_player_options(
            packed_los,
            packed_spatial_ids,
            packed_spatial_values,
            None,
        )
    }

    #[func]
    fn advance_combat_tick_with_player_routine(
        &mut self,
        packed_los: PackedInt64Array,
        packed_spatial_ids: PackedInt64Array,
        packed_spatial_values: PackedFloat64Array,
        selected_target_id: i64,
        allow_movement: bool,
        manual_movement: bool,
    ) -> i64 {
        let selected_target = u64::try_from(selected_target_id)
            .ok()
            .map(EntityId::from_raw);
        self.advance_combat_tick_with_player_options(
            packed_los,
            packed_spatial_ids,
            packed_spatial_values,
            Some((selected_target, allow_movement, manual_movement)),
        )
    }

    fn advance_combat_tick_with_player_options(
        &mut self,
        packed_los: PackedInt64Array,
        packed_spatial_ids: PackedInt64Array,
        packed_spatial_values: PackedFloat64Array,
        player_options: Option<(Option<EntityId>, bool, bool)>,
    ) -> i64 {
        let mut line_of_sight = LineOfSightResults::new();
        if !packed_los.len().is_multiple_of(3) {
            self.last_error =
                Some("LOS input must contain source/target/result triples".to_owned());
            return -2;
        }
        for index in (0..packed_los.len()).step_by(3) {
            let (Some(source), Some(target), Some(result)) = (
                packed_los.get(index),
                packed_los.get(index + 1),
                packed_los.get(index + 2),
            ) else {
                self.last_error = Some("LOS input triple is incomplete".to_owned());
                return -2;
            };
            let (Ok(source), Ok(target)) = (u64::try_from(source), u64::try_from(target)) else {
                self.last_error = Some("LOS entity IDs must be non-negative".to_owned());
                return -2;
            };
            let result = match result {
                0 => LineOfSight::Clear,
                1 => LineOfSight::Blocked,
                _ => {
                    self.last_error =
                        Some("LOS result must be 0 (clear) or 1 (blocked)".to_owned());
                    return -2;
                }
            };
            line_of_sight.set(
                EntityId::from_raw(source),
                EntityId::from_raw(target),
                result,
            );
        }
        for query in std::mem::take(&mut self.pending_ground_positions) {
            line_of_sight.set_ground_position(
                query.actor(),
                query.position(),
                query.valid_ground(),
                query.line_of_sight(),
            );
        }
        for query in std::mem::take(&mut self.pending_terrain_attributes) {
            line_of_sight.set_terrain_attributes(
                query.actor(),
                query.position(),
                query.attributes(),
            );
        }
        if !packed_spatial_ids.len().is_multiple_of(4)
            || packed_spatial_values.len() != packed_spatial_ids.len()
        {
            self.last_error = Some(
                "spatial input must contain aligned actor/target/reachable/LOS and x/y/z/path rows"
                    .to_owned(),
            );
            return -2;
        }
        let mut grouped_spatial = BTreeMap::new();
        for index in (0..packed_spatial_ids.len()).step_by(4) {
            let (Some(actor), Some(target), Some(reachable), Some(los)) = (
                packed_spatial_ids.get(index),
                packed_spatial_ids.get(index + 1),
                packed_spatial_ids.get(index + 2),
                packed_spatial_ids.get(index + 3),
            ) else {
                self.last_error = Some("spatial input row is incomplete".to_owned());
                return -2;
            };
            let (Ok(actor), Ok(target)) = (u64::try_from(actor), u64::try_from(target)) else {
                self.last_error = Some("spatial entity IDs must be non-negative".to_owned());
                return -2;
            };
            if reachable == -1 && los == -1 {
                let values_are_zero = (index..index + 4)
                    .all(|value_index| packed_spatial_values.get(value_index) == Some(0.0));
                if !values_are_zero {
                    self.last_error =
                        Some("empty spatial query rows must have zero values".to_owned());
                    return -2;
                }
                grouped_spatial
                    .entry((EntityId::from_raw(actor), EntityId::from_raw(target)))
                    .or_insert_with(Vec::new);
                continue;
            }
            let reachable = match reachable {
                0 => false,
                1 => true,
                _ => {
                    self.last_error = Some("spatial reachable must be 0 or 1".to_owned());
                    return -2;
                }
            };
            let line_of_sight = match los {
                0 => LineOfSight::Clear,
                1 => LineOfSight::Blocked,
                _ => {
                    self.last_error =
                        Some("spatial LOS must be 0 (clear) or 1 (blocked)".to_owned());
                    return -2;
                }
            };
            let Some(x) = packed_spatial_values.get(index) else {
                self.last_error = Some("spatial position is incomplete".to_owned());
                return -2;
            };
            let Some(y) = packed_spatial_values.get(index + 1) else {
                self.last_error = Some("spatial position is incomplete".to_owned());
                return -2;
            };
            let Some(z) = packed_spatial_values.get(index + 2) else {
                self.last_error = Some("spatial position is incomplete".to_owned());
                return -2;
            };
            let Some(path_distance) = packed_spatial_values.get(index + 3) else {
                self.last_error = Some("spatial route length is incomplete".to_owned());
                return -2;
            };
            let position = match WorldPosition::try_new(x as f32, y as f32, z as f32) {
                Ok(position) => position,
                Err(error) => {
                    self.last_error = Some(error.to_string());
                    return -2;
                }
            };
            grouped_spatial
                .entry((EntityId::from_raw(actor), EntityId::from_raw(target)))
                .or_insert_with(Vec::new)
                .push(NpcSpatialCandidate::new(
                    position,
                    reachable,
                    path_distance,
                    line_of_sight,
                ));
        }
        let mut spatial = NpcSpatialSnapshot::new();
        for ((actor, target), candidates) in grouped_spatial {
            spatial.set_candidates(actor, target, candidates);
        }
        self.sync_party_routine_assignment();
        self.capture_missing_field_report_actor_metadata();
        let (Some(content), Some(observer)) = (self.content.as_ref(), self.player_id) else {
            self.last_error = Some("demo core is not initialized".to_owned());
            return -2;
        };
        if let Some((selected_target, allow_movement, manual_movement)) = player_options {
            if manual_movement
                || !allow_movement
                || self
                    .player_routine_movement_target
                    .is_some_and(|target| Some(target) != selected_target)
            {
                self.player_routine_movement_target = None;
            }
            self.player_routine_error = None;
            if self.field_mode
                && !self.practice_fixture_mode
                && self.player_routine_slot.is_some()
                && let Some(manager) = self.routine_manager.as_mut()
            {
                let slot_id = self.player_routine_slot.as_deref().unwrap_or_default();
                if manager.player_slot_for(observer) != Some(slot_id)
                    && let Err(error) = manager.select_player_slot(observer, slot_id)
                {
                    self.player_routine_error = Some(error.to_string());
                }
                if self.player_routine_error.is_none() {
                    let manual_request_pending =
                        self.pending_requests.iter().any(|request| match request {
                            CombatRequest::UseSkill { actor, .. }
                            | CombatRequest::UseSkillAtGround { actor, .. }
                            | CombatRequest::Teleport { actor, .. }
                            | CombatRequest::WarpPortal { actor, .. }
                            | CombatRequest::RegisterWarpMemo { actor }
                            | CombatRequest::CancelCast { actor }
                            | CombatRequest::UseItem { actor, .. }
                            | CombatRequest::NormalAttack { actor, .. }
                            | CombatRequest::StopNormalAttack { actor } => *actor == observer,
                        });
                    if manual_request_pending {
                        self.player_routine_movement_target = None;
                    }
                    match self.simulation.decide_player_behavior(
                        content,
                        selected_target,
                        &line_of_sight,
                        allow_movement && !manual_movement && !manual_request_pending,
                        manual_request_pending,
                        manager,
                    ) {
                        Ok(Some(decision)) => {
                            if let Some(request) = decision.request() {
                                self.pending_requests.push(request.clone());
                                self.player_routine_movement_target = None;
                            } else {
                                match decision.movement() {
                                    Some(BehaviorMovementRequest::Follow { target }) => {
                                        self.player_routine_movement_target = Some(target);
                                    }
                                    Some(BehaviorMovementRequest::Stop) => {
                                        self.player_routine_movement_target = None;
                                    }
                                    Some(BehaviorMovementRequest::SelectCandidate { .. })
                                    | None => {}
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(error) => self.player_routine_error = Some(error.message().to_owned()),
                    }
                }
            }
        }
        let result = match if self.field_mode
            && !self.practice_fixture_mode
            && let Some(manager) = self.routine_manager.as_mut()
        {
            self.simulation
                .advance_autonomous_combat_tick_with_training_and_spatial_and_provider(
                    content,
                    &self.pending_requests,
                    &[],
                    &self.pending_training_commands,
                    &line_of_sight,
                    &spatial,
                    manager,
                )
                .map(|result| {
                    self.routine_failures = result.failures().to_vec();
                    result.into_tick_result()
                })
        } else {
            self.routine_failures.clear();
            self.simulation
                .advance_autonomous_combat_tick_with_training_and_spatial(
                    content,
                    &self.pending_requests,
                    &[],
                    &self.pending_training_commands,
                    &line_of_sight,
                    &spatial,
                )
        } {
            Ok(result) => result,
            Err(SimulationError::TickOverflow) => {
                self.last_error = Some(SimulationError::TickOverflow.to_string());
                return -1;
            }
        };
        self.pending_requests.clear();
        self.pending_ground_positions.clear();
        self.pending_terrain_attributes.clear();
        self.pending_training_commands.clear();
        self.combat_events = result.combat_events().to_vec();
        self.combat_rejections = result.combat_rejections().to_vec();
        self.world_transfers = result.world_transfers().to_vec();
        self.combat_feedback = match self
            .simulation
            .project_combat_feedback(observer, &result, content)
        {
            Ok(events) => events,
            Err(error) => {
                self.combat_feedback.clear();
                self.last_error = Some(error.to_string());
                return -2;
            }
        };
        self.observed_events = match self.simulation.project_events(observer, result.events()) {
            Ok(events) => events,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return -2;
            }
        };
        self.last_error = None;
        i64::try_from(result.snapshot().tick()).unwrap_or(i64::MAX)
    }

    #[func]
    fn perception_view(&self) -> VarDictionary {
        let mut view_dictionary = VarDictionary::new();
        let Some(observer) = self.player_id else {
            return view_dictionary;
        };
        let Ok(view) = self.simulation.perception_view(observer) else {
            return view_dictionary;
        };
        view_dictionary.set("observer", godot_id(observer));
        view_dictionary.set("sense_level", sense_level_name(view.sense_level()));
        let settings = view.settings();
        view_dictionary.set("perception_tiers", &perception_tiers_dictionary(settings));
        let mut entities = VarArray::new();
        for entity in view.entities() {
            let mut dictionary = VarDictionary::new();
            dictionary.set("id", godot_id(entity.id()));
            dictionary.set("role", self.role_for(entity.id()));
            if let Some(growth) = self.simulation.progression_character(entity.id()) {
                dictionary.set("progression_class", growth.class_id());
                dictionary.set("base_level", i64::from(growth.base_level()));
                dictionary.set("job_level", i64::from(growth.job_level()));
            }
            if let Some(registration) = self.simulation.field_actor_registration(entity.id()) {
                let display_name = if registration.identity().kind()
                    == FieldActorKind::TrainingFixture
                    && self
                        .training_enemy
                        .is_some_and(|member| member.id == entity.id())
                {
                    "訓練敵"
                } else {
                    registration.identity().display_name()
                };
                dictionary.set("name", display_name);
                dictionary.set("definition_id", registration.identity().definition_id());
            }
            dictionary.set("alive", entity.is_alive());
            dictionary.set("faction", faction_name(entity.faction()));
            dictionary.set("status_present", entity.has_statuses());
            if let Some(target) = entity.attention_target() {
                dictionary.set("attention_target_role", self.role_for(target));
                // Retain the Phase 5A/B field used by existing target-ring code.
                dictionary.set("threat_target_role", self.role_for(target));
            }
            match entity.health() {
                HealthObservation::Qualitative(condition) => {
                    dictionary.set("health_mode", "qualitative");
                    dictionary.set("condition", health_condition_name(condition));
                }
                HealthObservation::Percentage { rounded_percent } => {
                    dictionary.set("health_mode", "percentage");
                    dictionary.set("rounded_percent", i64::from(rounded_percent));
                }
                HealthObservation::Exact {
                    current_hp,
                    maximum_hp,
                } => {
                    dictionary.set("health_mode", "exact");
                    dictionary.set("current_hp", i64::from(current_hp));
                    dictionary.set("maximum_hp", i64::from(maximum_hp));
                }
            }
            if let Some(mana) = entity.mana() {
                dictionary.set("current_mp", i64::from(mana.current_mp()));
                dictionary.set("maximum_mp", i64::from(mana.maximum_mp()));
            }
            if let Some(percentage) = entity.mana_percentage() {
                dictionary.set("mana_percentage", i64::from(percentage));
            }
            if entity.id() == observer
                || settings.tier(PerceptionAxis::Statuses) != ObservationTier::None
            {
                let mut statuses = VarArray::new();
                for status in entity.statuses() {
                    let mut status_dictionary = VarDictionary::new();
                    status_dictionary.set("id", status.id());
                    status_dictionary.set("display_name", status.display_name());
                    status_dictionary.set(
                        "classification",
                        status_classification_name(status.classification()),
                    );
                    if let Some(permanent) = status.permanent() {
                        status_dictionary.set("permanent", permanent);
                    }
                    if let Some(description) = status.description() {
                        status_dictionary.set("description", description);
                    }
                    if let Some(remaining_ticks) = status.remaining_ticks() {
                        status_dictionary.set(
                            "remaining_ticks",
                            i64::try_from(remaining_ticks).unwrap_or(i64::MAX),
                        );
                    }
                    if let Some(stacks) = status.stacks() {
                        status_dictionary.set("stacks", i64::from(stacks));
                    }
                    if let Some(remaining_shield) = status.remaining_shield() {
                        status_dictionary.set(
                            "remaining_shield",
                            i64::try_from(remaining_shield).unwrap_or(i64::MAX),
                        );
                    }
                    statuses.push(&status_dictionary);
                }
                dictionary.set("statuses", &statuses);
            }
            if !entity.threat_ranks().is_empty()
                || settings.tier(PerceptionAxis::Threat) != ObservationTier::None
            {
                let mut threat_ranks = VarArray::new();
                for rank in entity.threat_ranks() {
                    let mut rank_dictionary = VarDictionary::new();
                    rank_dictionary.set("rank", i64::try_from(rank.rank()).unwrap_or(i64::MAX));
                    rank_dictionary.set("target_id", godot_id(rank.target()));
                    rank_dictionary.set("target_role", self.role_for(rank.target()));
                    if let Some(threat) = rank.threat() {
                        rank_dictionary.set("threat", i64::try_from(threat).unwrap_or(i64::MAX));
                    }
                    threat_ranks.push(&rank_dictionary);
                }
                dictionary.set("threat_ranks", &threat_ranks);
            }
            entities.push(&dictionary);
        }
        view_dictionary.set("entities", &entities);
        let mut self_statuses = VarArray::new();
        for status in view.self_statuses() {
            let mut dictionary = VarDictionary::new();
            dictionary.set("id", status.id());
            dictionary.set("display_name", status.display_name());
            if let Some(description) = status.description() {
                dictionary.set("description", description);
            }
            dictionary.set(
                "classification",
                status_classification_name(status.classification()),
            );
            dictionary.set(
                "remaining_ticks",
                i64::try_from(status.remaining_ticks()).unwrap_or(i64::MAX),
            );
            dictionary.set("permanent", status.permanent());
            dictionary.set("stacks", i64::from(status.stacks()));
            if let Some(remaining_shield) = status.remaining_shield() {
                dictionary.set(
                    "remaining_shield",
                    i64::try_from(remaining_shield).unwrap_or(i64::MAX),
                );
            }
            self_statuses.push(&dictionary);
        }
        view_dictionary.set("self_statuses", &self_statuses);
        view_dictionary
    }

    #[func]
    fn perception_tiers(&self) -> VarDictionary {
        self.player_id
            .and_then(|observer| self.simulation.perception_settings(observer).ok())
            .map_or_else(VarDictionary::new, perception_tiers_dictionary)
    }

    #[func]
    fn set_perception_axis(&mut self, axis_name: GString, tier_name: GString) -> bool {
        let axis_name = axis_name.to_string();
        let tier_name = tier_name.to_string();
        let Some(observer) = self.player_id else {
            self.last_error = Some("demo observer is not initialized".to_owned());
            return false;
        };
        let Ok(current) = self.simulation.perception_settings(observer) else {
            self.last_error = Some("demo observer is not live".to_owned());
            return false;
        };
        let changed_to_lower_tier = if axis_name == "hp" {
            let Some(level) = parse_sense_level(&tier_name) else {
                self.last_error =
                    Some("HP tier must be untrained, life_sense, or precise".to_owned());
                return false;
            };
            if self.simulation.set_sense_level(observer, level).is_err() {
                self.last_error = Some("HP perception could not be updated".to_owned());
                return false;
            }
            sense_level_rank(level) < sense_level_rank(current.sense_level())
        } else {
            let Some(axis) = parse_perception_axis(&axis_name) else {
                self.last_error = Some(format!("unknown perception axis: {axis_name}"));
                return false;
            };
            let Some(tier) = parse_observation_tier(&tier_name) else {
                self.last_error = Some("tier must be none, basic, or precise".to_owned());
                return false;
            };
            if self
                .simulation
                .set_observation_tier(observer, axis, tier)
                .is_err()
            {
                self.last_error = Some("perception tier could not be updated".to_owned());
                return false;
            }
            observation_tier_rank(tier) < observation_tier_rank(current.tier(axis))
        };
        if changed_to_lower_tier {
            self.clear_observation_history();
        }
        self.last_error = None;
        true
    }

    #[func]
    fn advance_perception_axis(&mut self, axis_name: GString) -> GString {
        let axis_name = axis_name.to_string();
        if axis_name == "hp" {
            return self.advance_sense_stage();
        }
        let Some(observer) = self.player_id else {
            return GString::new();
        };
        let Some(axis) = parse_perception_axis(&axis_name) else {
            self.last_error = Some(format!("unknown perception axis: {axis_name}"));
            return GString::new();
        };
        let Ok(tier) = self.simulation.advance_observation_tier(observer, axis) else {
            self.last_error = Some("perception tier could not be advanced".to_owned());
            return GString::new();
        };
        self.last_error = None;
        GString::from(observation_tier_name(tier))
    }

    #[func]
    fn reset_perception_axis(&mut self, axis_name: GString) -> bool {
        let axis_name = axis_name.to_string();
        let baseline = if axis_name == "hp" {
            "untrained"
        } else {
            "none"
        };
        let reset =
            self.set_perception_axis(GString::from(axis_name.as_str()), GString::from(baseline));
        if reset {
            self.clear_observation_history();
        }
        reset
    }

    #[func]
    fn reset_perception(&mut self) -> bool {
        let Some(observer) = self.player_id else {
            self.last_error = Some("demo observer is not initialized".to_owned());
            return false;
        };
        if self.simulation.reset_perception(observer).is_err() {
            self.last_error = Some("perception settings could not be reset".to_owned());
            return false;
        }
        self.clear_observation_history();
        self.last_error = None;
        true
    }

    #[func]
    fn consume_combat_feedback(&mut self) -> VarArray {
        let mut events = VarArray::new();
        let feedback = std::mem::take(&mut self.combat_feedback);
        for event in feedback {
            events.push(&combat_feedback_dictionary(self, &event));
        }
        events
    }

    #[func]
    fn observed_events(&self) -> VarArray {
        let mut events = VarArray::new();
        for event in &self.observed_events {
            let mut dictionary = VarDictionary::new();
            dictionary.set("target", godot_id(event.target()));
            dictionary.set(
                "kind",
                match event.kind() {
                    PerceivedEventKind::Damaged => "damage",
                    PerceivedEventKind::Healed => "heal",
                },
            );
            if let Some(requested) = event.requested_amount() {
                dictionary.set("requested", i64::from(requested));
            }
            if let Some(effective) = event.effective_amount() {
                dictionary.set("effective", i64::from(effective));
            }
            if let Some(overheal) = event.overheal() {
                dictionary.set("overheal", i64::from(overheal));
            }
            events.push(&dictionary);
        }
        events
    }

    #[func]
    fn combat_events(&self) -> VarArray {
        let mut events = VarArray::new();
        let Some(player) = self.player_id else {
            return events;
        };
        for event in &self.combat_events {
            let mut dictionary = VarDictionary::new();
            match event {
                CombatEvent::NormalAttackResolved {
                    actor,
                    target,
                    kind,
                    ..
                } => {
                    dictionary.set("kind", "normal_attack");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set("target", godot_id(*target));
                    dictionary.set("attack_kind", kind.as_str());
                }
                CombatEvent::GroundUnitPlaced {
                    actor, skill_id, ..
                } => {
                    dictionary.set("kind", "ground_unit_placed");
                    dictionary.set("actor", godot_id(*actor));
                    if *actor == player {
                        dictionary.set("skill_id", skill_id.as_str());
                    }
                }
                CombatEvent::KnockedOut { actor } => {
                    dictionary.set("kind", "knocked_out");
                    dictionary.set("actor", godot_id(*actor));
                }
                CombatEvent::Revived { source, target } => {
                    dictionary.set("kind", "revived");
                    dictionary.set("source", godot_id(*source));
                    dictionary.set("target", godot_id(*target));
                }
                CombatEvent::CastStarted {
                    actor,
                    target,
                    skill_id,
                    ..
                } => {
                    dictionary.set("kind", "cast_started");
                    dictionary.set("actor", godot_id(*actor));
                    if *actor == player {
                        dictionary.set("target", godot_id(*target));
                        dictionary.set("skill_id", skill_id.as_str());
                    }
                }
                CombatEvent::CastCompleted {
                    actor,
                    target,
                    skill_id,
                    skill_rank,
                } => {
                    dictionary.set("kind", "cast_completed");
                    dictionary.set("actor", godot_id(*actor));
                    if *actor == player {
                        dictionary.set("target", godot_id(*target));
                        dictionary.set("skill_id", skill_id.as_str());
                        dictionary.set("skill_rank", i64::from(*skill_rank));
                    }
                }
                CombatEvent::CastCancelled {
                    actor,
                    target,
                    skill_id,
                    reason,
                } => {
                    dictionary.set("kind", "cast_cancelled");
                    dictionary.set("actor", godot_id(*actor));
                    if *actor == player {
                        dictionary.set("target", godot_id(*target));
                        dictionary.set("skill_id", skill_id.as_str());
                        dictionary.set("reason", reason.to_string());
                    }
                }
                CombatEvent::WarpMemoRegistered { actor, slot } => {
                    dictionary.set("kind", "warp_memo_registered");
                    dictionary.set("actor", godot_id(*actor));
                    if *actor == player {
                        dictionary.set("slot", i64::from(*slot));
                    }
                }
                CombatEvent::BossPhaseChanged { actor, phase_name } => {
                    dictionary.set("kind", "boss_phase_changed");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set("phase_name", phase_name.as_str());
                }
                CombatEvent::BossSummonSkipped { actor, .. } => {
                    dictionary.set("kind", "boss_summon_skipped");
                    dictionary.set("actor", godot_id(*actor));
                }
            }
            events.push(&dictionary);
        }
        events
    }

    #[func]
    fn combat_rejections(&self) -> VarArray {
        let mut rejections = VarArray::new();
        let Some(player) = self.player_id else {
            return rejections;
        };
        for rejected in &self.combat_rejections {
            if rejected.actor() != player {
                continue;
            }
            let mut dictionary = VarDictionary::new();
            dictionary.set("actor", godot_id(rejected.actor()));
            if let Some(target) = rejected.target() {
                dictionary.set("target", godot_id(target));
            }
            if let Some(skill_id) = rejected.skill_id() {
                dictionary.set("skill_id", skill_id);
            }
            dictionary.set("reason", rejected.reason().to_string());
            rejections.push(&dictionary);
        }
        rejections
    }

    #[func]
    fn diagnostic_combat_events(&self) -> VarArray {
        let mut events = VarArray::new();
        for event in &self.combat_events {
            let mut dictionary = VarDictionary::new();
            match event {
                CombatEvent::NormalAttackResolved {
                    actor,
                    target,
                    kind,
                    effective_damage,
                } => {
                    dictionary.set("kind", "normal_attack");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set("target", godot_id(*target));
                    dictionary.set("attack_kind", kind.as_str());
                    if let Some(damage) = effective_damage {
                        dictionary.set("effective_damage", i64::from(*damage));
                    }
                }
                CombatEvent::GroundUnitPlaced {
                    actor,
                    ground_unit_id,
                    skill_id,
                } => {
                    dictionary.set("kind", "ground_unit_placed");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set(
                        "ground_unit_id",
                        i64::try_from(ground_unit_id.as_u64()).unwrap_or(i64::MAX),
                    );
                    dictionary.set("skill_id", skill_id.as_str());
                }
                CombatEvent::KnockedOut { actor } => {
                    dictionary.set("kind", "knocked_out");
                    dictionary.set("actor", godot_id(*actor));
                }
                CombatEvent::Revived { source, target } => {
                    dictionary.set("kind", "revived");
                    dictionary.set("source", godot_id(*source));
                    dictionary.set("target", godot_id(*target));
                }
                CombatEvent::CastStarted {
                    actor,
                    target,
                    skill_id,
                    skill_rank,
                    completes_at_tick,
                } => {
                    dictionary.set("kind", "cast_started");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set("target", godot_id(*target));
                    dictionary.set("skill_id", skill_id.as_str());
                    dictionary.set("skill_rank", i64::from(*skill_rank));
                    dictionary.set(
                        "completes_at_tick",
                        i64::try_from(*completes_at_tick).unwrap_or(i64::MAX),
                    );
                }
                CombatEvent::CastCompleted {
                    actor,
                    target,
                    skill_id,
                    skill_rank,
                } => {
                    dictionary.set("kind", "cast_completed");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set("target", godot_id(*target));
                    dictionary.set("skill_id", skill_id.as_str());
                    dictionary.set("skill_rank", i64::from(*skill_rank));
                }
                CombatEvent::CastCancelled {
                    actor,
                    target,
                    skill_id,
                    reason,
                } => {
                    dictionary.set("kind", "cast_cancelled");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set("target", godot_id(*target));
                    dictionary.set("skill_id", skill_id.as_str());
                    dictionary.set("reason", reason.to_string());
                }
                CombatEvent::WarpMemoRegistered { actor, slot } => {
                    dictionary.set("kind", "warp_memo_registered");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set("slot", i64::from(*slot));
                }
                CombatEvent::BossPhaseChanged { actor, phase_name } => {
                    dictionary.set("kind", "boss_phase_changed");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set("phase_name", phase_name.as_str());
                }
                CombatEvent::BossSummonSkipped { actor, monster_id } => {
                    dictionary.set("kind", "boss_summon_skipped");
                    dictionary.set("actor", godot_id(*actor));
                    dictionary.set("monster_id", monster_id.as_str());
                }
            }
            events.push(&dictionary);
        }
        events
    }

    #[func]
    fn diagnostic_combat_rejections(&self) -> VarArray {
        let mut rejections = VarArray::new();
        for rejected in &self.combat_rejections {
            let mut dictionary = VarDictionary::new();
            dictionary.set(
                "request_index",
                i64::try_from(rejected.request_index()).unwrap_or(i64::MAX),
            );
            dictionary.set("actor", godot_id(rejected.actor()));
            if let Some(target) = rejected.target() {
                dictionary.set("target", godot_id(target));
            }
            if let Some(skill_id) = rejected.skill_id() {
                dictionary.set("skill_id", skill_id);
            }
            dictionary.set("reason", rejected.reason().to_string());
            rejections.push(&dictionary);
        }
        rejections
    }

    #[func]
    fn npc_actions(&self) -> VarArray {
        let mut actions = VarArray::new();
        for action in self.simulation.npc_actions() {
            actions.push(&npc_action_dictionary(self, &action));
        }
        actions
    }

    #[func]
    fn npc_personality_labels(&self) -> VarDictionary {
        let mut labels = VarDictionary::new();
        for (role, member) in [
            ("tank", self.role_id("tank")),
            ("melee_dps", self.role_id("melee_dps")),
            ("magic_dps", self.role_id("magic_dps")),
            ("training_enemy", self.training_enemy.map(|enemy| enemy.id)),
        ] {
            if let Some(profile_id) =
                member.and_then(|actor| self.simulation.npc_personality_profile_id(actor))
            {
                labels.set(role, profile_id);
            }
        }
        labels
    }

    #[func]
    fn npc_spatial_queries(&self) -> VarArray {
        let Some(content) = self.content.as_ref() else {
            return VarArray::new();
        };
        spatial_queries_to_array(self.simulation.npc_spatial_queries(content))
    }

    #[func]
    fn npc_spatial_queries_with_los(&mut self, packed_los: PackedInt64Array) -> VarArray {
        if !packed_los.len().is_multiple_of(3) {
            self.last_error = Some("line-of-sight results must contain triples".to_owned());
            return VarArray::new();
        }
        let mut line_of_sight = LineOfSightResults::new();
        for index in (0..packed_los.len()).step_by(3) {
            let actor = packed_los.get(index).unwrap_or(-1);
            let target = packed_los.get(index + 1).unwrap_or(-1);
            let state = packed_los.get(index + 2).unwrap_or(-1);
            if actor < 0 || target < 0 || actor == target {
                continue;
            }
            match state {
                0 => line_of_sight.clear(
                    EntityId::from_raw(actor as u64),
                    EntityId::from_raw(target as u64),
                ),
                1 => line_of_sight.block(
                    EntityId::from_raw(actor as u64),
                    EntityId::from_raw(target as u64),
                ),
                _ => {
                    self.last_error = Some("line-of-sight state must be 0 or 1".to_owned());
                    return VarArray::new();
                }
            }
        }
        let Some(content) = self.content.as_ref() else {
            return VarArray::new();
        };
        spatial_queries_to_array(
            self.simulation
                .npc_spatial_queries_with_los(content, &line_of_sight),
        )
    }

    #[func]
    fn telegraph_visuals(&self) -> VarArray {
        let mut warnings = VarArray::new();
        for warning in self.simulation.telegraph_visuals() {
            let mut dictionary = VarDictionary::new();
            dictionary.set("caster_id", godot_id(warning.caster()));
            let center = warning.center();
            dictionary.set("center", Vector3::new(center.x(), center.y(), center.z()));
            let direction = warning.direction();
            dictionary.set(
                "direction",
                Vector3::new(direction.x(), direction.y(), direction.z()),
            );
            match warning.shape() {
                AreaTargetShape::Cone {
                    range_m,
                    half_angle_degrees,
                } => {
                    dictionary.set("shape", "cone");
                    dictionary.set("range_m", i64::from(range_m));
                    dictionary.set("half_angle_degrees", i64::from(half_angle_degrees));
                }
                AreaTargetShape::Circle { radius_m } => {
                    dictionary.set("shape", "circle");
                    dictionary.set("radius_m", i64::from(radius_m));
                }
            }
            warnings.push(&dictionary);
        }
        warnings
    }

    #[func]
    fn perceived_telegraphs(&mut self) -> VarArray {
        let mut warnings = VarArray::new();
        let (Some(observer), Some(content)) = (self.player_id, self.content.as_ref()) else {
            self.telegraph_ids.clear();
            return warnings;
        };
        let Ok(perceived) = self.simulation.perceived_telegraphs(observer, content) else {
            self.telegraph_ids.clear();
            return warnings;
        };
        let mut active_ids = BTreeSet::new();
        for warning in perceived {
            let visual = warning.visual();
            let core_id = visual.id();
            active_ids.insert(core_id);
            let opaque_id = if let Some(id) = self.telegraph_ids.get(&core_id) {
                *id
            } else {
                self.next_telegraph_id = self.next_telegraph_id.saturating_add(1);
                self.telegraph_ids.insert(core_id, self.next_telegraph_id);
                self.next_telegraph_id
            };
            let mut dictionary = VarDictionary::new();
            dictionary.set("id", opaque_id);
            dictionary.set("caster_id", godot_id(visual.caster()));
            dictionary.set("caster_role", self.role_for(visual.caster()));
            let center = visual.center();
            dictionary.set("center", Vector3::new(center.x(), center.y(), center.z()));
            let direction = visual.direction();
            dictionary.set(
                "direction",
                Vector3::new(direction.x(), direction.y(), direction.z()),
            );
            match visual.shape() {
                AreaTargetShape::Cone {
                    range_m,
                    half_angle_degrees,
                } => {
                    dictionary.set("shape", "cone");
                    dictionary.set("range_m", i64::from(range_m));
                    dictionary.set("half_angle_degrees", i64::from(half_angle_degrees));
                }
                AreaTargetShape::Circle { radius_m } => {
                    dictionary.set("shape", "circle");
                    dictionary.set("radius_m", i64::from(radius_m));
                }
            }
            if let Some(remaining_ticks) = warning.remaining_ticks() {
                dictionary.set(
                    "remaining_ticks",
                    i64::try_from(remaining_ticks).unwrap_or(i64::MAX),
                );
            }
            if let Some(impact_tick) = warning.impact_tick() {
                dictionary.set(
                    "impact_tick",
                    i64::try_from(impact_tick).unwrap_or(i64::MAX),
                );
            }
            if let Some(skill_name) = warning.skill_name() {
                dictionary.set("skill_name", skill_name);
            }
            if let Some(base_damage) = warning.base_damage() {
                dictionary.set("base_damage", i64::from(base_damage));
            }
            warnings.push(&dictionary);
        }
        self.telegraph_ids.retain(|id, _| active_ids.contains(id));
        warnings
    }

    #[func]
    fn combat_status(&self, actor_raw: i64) -> VarDictionary {
        let mut dictionary = VarDictionary::new();
        let Ok(actor) = u64::try_from(actor_raw) else {
            return dictionary;
        };
        let actor = EntityId::from_raw(actor);
        if self.player_id != Some(actor) {
            return dictionary;
        }
        let Some(status) = self.simulation.combat_status(actor) else {
            return dictionary;
        };
        dictionary.set("current_mp", i64::from(status.current_mp()));
        dictionary.set("maximum_mp", i64::from(status.maximum_mp()));
        dictionary.set(
            "gcd_remaining_ticks",
            i64::from(status.global_cooldown_remaining_ticks()),
        );
        dictionary.set(
            "recovery_remaining_ticks",
            i64::from(status.recovery_remaining_ticks()),
        );
        if let Some(cast) = status.cast() {
            let mut cast_dictionary = VarDictionary::new();
            cast_dictionary.set("skill_id", cast.skill_id());
            cast_dictionary.set("skill_rank", i64::from(cast.skill_rank()));
            cast_dictionary.set("target", godot_id(cast.target()));
            cast_dictionary.set(
                "started_at_tick",
                i64::try_from(cast.started_at_tick()).unwrap_or(i64::MAX),
            );
            cast_dictionary.set(
                "completes_at_tick",
                i64::try_from(cast.completes_at_tick()).unwrap_or(i64::MAX),
            );
            dictionary.set("cast", &cast_dictionary);
        }
        let mut cooldowns = VarDictionary::new();
        for (skill_id, ticks) in status.cooldowns() {
            cooldowns.set(skill_id.as_str(), i64::from(*ticks));
        }
        dictionary.set("cooldowns", &cooldowns);
        dictionary
    }

    #[func]
    fn advance_sense_stage(&mut self) -> GString {
        let Some(observer) = self.player_id else {
            return GString::new();
        };
        let Ok(level) = self.simulation.advance_sense_level(observer) else {
            return GString::new();
        };
        GString::from(sense_level_name(level))
    }

    #[func]
    fn current_tick(&self) -> i64 {
        i64::try_from(self.simulation.tick()).unwrap_or(i64::MAX)
    }

    #[func]
    fn last_error(&self) -> GString {
        self.last_error
            .as_deref()
            .map_or_else(GString::new, GString::from)
    }
}

impl HealerCore {
    fn reset_player_growth_after_camp_recovery(&mut self) {
        if let (Some(manager), Some(player), Some(slot_id)) = (
            self.routine_manager.as_mut(),
            self.player_id,
            self.player_growth_slot.as_deref(),
        ) {
            let _ = manager.select_player_growth_slot(player, slot_id);
        }
        self.player_growth_stats_enabled = false;
        self.player_growth_skills_enabled = false;
        self.player_growth_error = None;
        self.growth_last_attempts.clear();
        self.growth_actor_errors.clear();
        self.growth_manual_suppression.clear();
    }

    fn save_boundary_blocking_reason(&self) -> Option<&'static str> {
        if !self.field_mode {
            return Some("通常フィールドが初期化されていません。");
        }
        if self.practice_fixture_mode {
            return Some("練習fixtureでは利用できません。");
        }
        if !self.pending_requests.is_empty() {
            return Some("未処理の戦闘requestを処理した後に救援帰還できます。");
        }
        if !self.pending_training_commands.is_empty() {
            return Some("練習操作の処理後に救援帰還できます。");
        }
        if self.simulation.combat_session_summary().is_some() {
            return Some("戦闘終了後に救援帰還できます。");
        }
        if self.simulation.world().entities().iter().any(|entity| {
            self.simulation
                .combat_status(entity.id())
                .is_some_and(|status| status.cast().is_some())
        }) {
            return Some("詠唱の解決後に救援帰還できます。");
        }
        None
    }

    fn camp_recovery_blocking_reason(&self) -> String {
        if let Some(reason) = self.save_boundary_blocking_reason() {
            return reason.to_owned();
        }
        let Some(content) = self.content.as_ref() else {
            return "field contentが初期化されていません。".to_owned();
        };
        self.simulation
            .camp_recovery_blocking_error(content)
            .map_or_else(String::new, |error| error.to_string())
    }

    fn clear_observation_history(&mut self) {
        self.observed_events.clear();
        self.combat_feedback.clear();
        self.combat_events.clear();
        self.combat_rejections.clear();
    }

    fn configure_demo_npc_roster(&mut self) -> bool {
        let Some(player) = self.player_id else {
            self.last_error = Some("player actor is not initialized".to_owned());
            return false;
        };
        let Some(enemy) = self.training_enemy else {
            self.last_error = Some("training enemy is not initialized".to_owned());
            return false;
        };
        let (Some(tank), Some(melee), Some(mage), Some(content)) = (
            self.role_id("tank"),
            self.role_id("melee_dps"),
            self.role_id("magic_dps"),
            self.content.as_ref(),
        ) else {
            self.last_error = Some("demo NPC role mapping is incomplete".to_owned());
            return false;
        };
        if self.simulation.field_actor_registration(player).is_none()
            && let Err(error) = self.simulation.register_field_actor(
                content,
                player,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
                None,
            )
        {
            self.last_error = Some(error.to_string());
            return false;
        }
        let assignments = [
            NpcAssignment::new(tank, NpcRole::Tank, Some(player))
                .with_personality_profile_id("steadfast_veteran"),
            NpcAssignment::new(melee, NpcRole::Melee, Some(player))
                .with_personality_profile_id("aggressive_striker"),
            NpcAssignment::new(mage, NpcRole::Mage, Some(player))
                .with_personality_profile_id("disciplined_mage"),
            NpcAssignment::new(enemy.id, NpcRole::Enemy, None),
        ];
        match self.simulation.configure_npc_roster(content, &assignments) {
            Ok(()) => true,
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    fn role_id(&self, role: &str) -> Option<EntityId> {
        self.party
            .iter()
            .find(|member| member.role == role)
            .map(|member| member.id)
    }

    fn capture_report_actor_metadata(&mut self, target: Option<EntityId>) {
        self.report_actor_metadata.clear();
        for member in &self.party {
            self.report_actor_metadata.insert(
                member.id,
                ReportActorMetadata {
                    display_name: report_actor_name(member.role, member.id),
                    is_player: member.role == "player",
                },
            );
        }
        if let Some(enemy) = self.training_enemy {
            self.report_actor_metadata.insert(
                enemy.id,
                ReportActorMetadata {
                    display_name: report_actor_name(enemy.role, enemy.id),
                    is_player: false,
                },
            );
        }
        self.capture_missing_field_report_actor_metadata();
        if let Some(target) = target {
            self.report_actor_metadata
                .entry(target)
                .or_insert_with(|| ReportActorMetadata {
                    display_name: format!("Actor {}", target.as_u64()),
                    is_player: false,
                });
        }
    }

    fn capture_missing_field_report_actor_metadata(&mut self) {
        let registrations = self
            .simulation
            .field_actor_registrations()
            .map(|(actor, registration)| {
                (
                    actor,
                    registration.identity().kind(),
                    registration.identity().display_name().to_owned(),
                )
            })
            .collect::<Vec<_>>();
        for (actor, kind, registered_name) in registrations {
            let is_training_enemy = self.training_enemy.is_some_and(|member| member.id == actor);
            let display_name = match kind {
                FieldActorKind::Player => "自分".to_owned(),
                FieldActorKind::Monster => {
                    format!("{} (#{})", registered_name, actor.as_u64())
                }
                FieldActorKind::TrainingFixture if is_training_enemy => {
                    report_actor_name("training_enemy", actor)
                }
                FieldActorKind::PartyMember | FieldActorKind::TrainingFixture => registered_name,
            };
            self.report_actor_metadata
                .entry(actor)
                .or_insert(ReportActorMetadata {
                    display_name,
                    is_player: kind == FieldActorKind::Player,
                });
        }
    }

    fn entities_array(&self, members: &[PartyEntity]) -> VarArray {
        let mut entities = VarArray::new();
        for member in members {
            let mut dictionary = VarDictionary::new();
            dictionary.set("role", member.role);
            dictionary.set("id", godot_id(member.id));
            if let Some(character_id) = self.simulation.character_id(member.id) {
                dictionary.set(
                    "character_id",
                    i64::try_from(character_id.as_u64()).unwrap_or(i64::MAX),
                );
            }
            if let Some(growth) = self.simulation.progression_character(member.id) {
                dictionary.set("progression_class", growth.class_id());
                dictionary.set("base_level", i64::from(growth.base_level()));
                dictionary.set("job_level", i64::from(growth.job_level()));
            }
            entities.push(&dictionary);
        }
        entities
    }

    fn positions(&self, members: &[PartyEntity]) -> PackedVector3Array {
        let mut positions = PackedVector3Array::new();
        for member in members {
            let Some(entity) = self.simulation.world().entity(member.id) else {
                return PackedVector3Array::new();
            };
            let position = entity.position();
            positions.push(Vector3::new(position.x(), position.y(), position.z()));
        }
        positions
    }

    fn commit_positions(&mut self, members: &[PartyEntity], positions: PackedVector3Array) -> bool {
        if positions.len() != members.len() {
            self.last_error = Some(format!(
                "expected {} entity positions, received {}",
                members.len(),
                positions.len()
            ));
            return false;
        }
        let mut updates = Vec::with_capacity(members.len());
        for (index, member) in members.iter().enumerate() {
            let Some(position) = positions.get(index) else {
                self.last_error = Some(format!("entity position index {index} is missing"));
                return false;
            };
            let position = match WorldPosition::try_new(position.x, position.y, position.z) {
                Ok(position) => position,
                Err(error) => {
                    self.last_error = Some(error.to_string());
                    return false;
                }
            };
            updates.push((member.id, position));
        }
        match self.simulation.commit_space_positions(&updates) {
            Ok(()) => {
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    fn role_for(&self, id: EntityId) -> &'static str {
        if let Some(member) = self.party.iter().find(|member| member.id == id) {
            member.role
        } else if self.training_enemy.is_some_and(|member| member.id == id) {
            "training_enemy"
        } else if self
            .simulation
            .field_actor_registration(id)
            .is_some_and(|registration| registration.identity().kind() == FieldActorKind::Monster)
        {
            "enemy"
        } else {
            "entity"
        }
    }
}

fn party_from_simulation(simulation: &Simulation) -> Option<(EntityId, Vec<PartyEntity>)> {
    let mut roles = BTreeMap::<&'static str, PartyEntity>::new();
    for (_, actor) in simulation.persistent_characters() {
        let registration = simulation.field_actor_registration(actor)?;
        let role = match registration.identity().kind() {
            FieldActorKind::Player => "player",
            FieldActorKind::PartyMember => match registration.assignment()?.role() {
                NpcRole::Tank => "tank",
                NpcRole::Melee => "melee_dps",
                NpcRole::Mage => "magic_dps",
                NpcRole::Enemy => return None,
            },
            FieldActorKind::Monster | FieldActorKind::TrainingFixture => return None,
        };
        if roles
            .insert(role, PartyEntity { role, id: actor })
            .is_some()
        {
            return None;
        }
    }
    let party = ["player", "tank", "melee_dps", "magic_dps"]
        .into_iter()
        .map(|role| roles.get(role).copied())
        .collect::<Option<Vec<_>>>()?;
    let player = party.first()?.id;
    Some((player, party))
}

fn report_metadata_from_simulation(
    simulation: &Simulation,
) -> BTreeMap<EntityId, ReportActorMetadata> {
    simulation
        .field_actor_registrations()
        .map(|(actor, registration)| {
            let kind = registration.identity().kind();
            let display_name = match kind {
                FieldActorKind::Player => "自分".to_owned(),
                FieldActorKind::Monster => format!(
                    "{} (#{})",
                    registration.identity().display_name(),
                    actor.as_u64()
                ),
                FieldActorKind::PartyMember => registration.identity().display_name().to_owned(),
                FieldActorKind::TrainingFixture => "訓練敵".to_owned(),
            };
            (
                actor,
                ReportActorMetadata {
                    display_name,
                    is_player: kind == FieldActorKind::Player,
                },
            )
        })
        .collect()
}

const fn field_actor_kind_name(kind: FieldActorKind) -> &'static str {
    match kind {
        FieldActorKind::Player => "player",
        FieldActorKind::PartyMember => "party_member",
        FieldActorKind::Monster => "monster",
        FieldActorKind::TrainingFixture => "training_fixture",
    }
}

fn godot_id(id: EntityId) -> i64 {
    i64::try_from(id.as_u64()).unwrap_or(i64::MAX)
}

fn progression_xp_progress(total_xp: u64, level: u8, thresholds: &[u64]) -> (u64, u64) {
    let Some(next_threshold) = thresholds.get(usize::from(level)) else {
        return (0, 0);
    };
    let current_threshold = thresholds
        .get(usize::from(level.saturating_sub(1)))
        .copied()
        .unwrap_or(0);
    (
        total_xp.saturating_sub(current_threshold),
        next_threshold.saturating_sub(current_threshold),
    )
}

const fn reward_failure_name(failure: RewardFailure) -> &'static str {
    match failure {
        RewardFailure::NoEligibleContribution => "実戦で有効な貢献がありません",
        RewardFailure::DiagnosticEffectsUsed => "診断または練習操作を含むため対象外です",
        RewardFailure::PracticeFixture => "練習戦は報酬対象外です",
        RewardFailure::CapacityExceeded => "所持上限を超えるため報酬を受け取れません",
        RewardFailure::SessionNotVictory => "勝利以外の戦闘は報酬対象外です",
        RewardFailure::ProgressionRecordMissing => "成長記録が見つからないため対象外です",
    }
}

fn perception_tiers_dictionary(settings: PerceptionSettings) -> VarDictionary {
    let mut tiers = VarDictionary::new();
    tiers.set("hp", sense_level_name(settings.sense_level()));
    tiers.set(
        "mana",
        observation_tier_name(settings.tier(PerceptionAxis::Mana)),
    );
    tiers.set(
        "statuses",
        observation_tier_name(settings.tier(PerceptionAxis::Statuses)),
    );
    tiers.set(
        "threat",
        observation_tier_name(settings.tier(PerceptionAxis::Threat)),
    );
    tiers.set(
        "telegraph",
        observation_tier_name(settings.tier(PerceptionAxis::Telegraph)),
    );
    tiers
}

fn combat_feedback_dictionary(core: &HealerCore, event: &PerceivedCombatEvent) -> VarDictionary {
    let mut dictionary = VarDictionary::new();
    dictionary.set("sequence", i64::from(event.sequence()));
    dictionary.set("kind", event.kind().as_str());
    if let Some(source) = event.source() {
        dictionary.set("source_id", godot_id(source));
        dictionary.set("source_role", core.role_for(source));
    }
    if let Some(target) = event.target() {
        dictionary.set("target_id", godot_id(target));
        dictionary.set("target_role", core.role_for(target));
    }
    if let Some(skill_id) = event.skill_id() {
        dictionary.set("skill_id", skill_id);
    }
    if let Some(skill_name) = event.skill_name() {
        dictionary.set("skill_name", skill_name);
    }
    if let Some(status_id) = event.status_id() {
        dictionary.set("status_id", status_id);
    }
    if let Some(status_name) = event.status_name() {
        dictionary.set("status_name", status_name);
    }
    if let Some(classification) = event.classification() {
        dictionary.set("classification", status_classification_name(classification));
    }
    if let Some(amount) = event.amount() {
        dictionary.set("amount", i64::from(amount));
    }
    if let Some(amount) = event.effective_hp_amount() {
        dictionary.set("effective_hp_amount", i64::from(amount));
    }
    if let Some(amount) = event.mana_amount() {
        dictionary.set("mana_amount", i64::from(amount));
    }
    if let Some(overheal) = event.overheal() {
        dictionary.set("overheal", i64::from(overheal));
    }
    if let Some(remaining_ticks) = event.remaining_ticks() {
        dictionary.set(
            "remaining_ticks",
            i64::try_from(remaining_ticks).unwrap_or(i64::MAX),
        );
    }
    if let Some(stacks) = event.stacks() {
        dictionary.set("stacks", i64::from(stacks));
    }
    if let Some(remaining_shield) = event.remaining_shield() {
        dictionary.set(
            "remaining_shield",
            i64::try_from(remaining_shield).unwrap_or(i64::MAX),
        );
    }
    if let Some(threat) = event.threat_previous() {
        dictionary.set("threat_previous", i64::try_from(threat).unwrap_or(i64::MAX));
    }
    if let Some(threat) = event.threat_current() {
        dictionary.set("threat_current", i64::try_from(threat).unwrap_or(i64::MAX));
    }
    if let Some(reason) = event.cancel_reason() {
        dictionary.set("cancel_reason", reason.to_string());
    }
    if let Some(reason) = event.rejection_reason() {
        dictionary.set("rejection_reason", reason.to_string());
    }
    if let Some(phase_name) = event.phase_name() {
        dictionary.set("phase_name", phase_name);
    }
    if let Some(kind) = event.attack_kind() {
        dictionary.set("attack_kind", kind.as_str());
    }
    dictionary
}

fn parse_perception_axis(name: &str) -> Option<PerceptionAxis> {
    match name {
        "mana" => Some(PerceptionAxis::Mana),
        "statuses" => Some(PerceptionAxis::Statuses),
        "threat" => Some(PerceptionAxis::Threat),
        "telegraph" => Some(PerceptionAxis::Telegraph),
        _ => None,
    }
}

fn perception_axis_name(axis: PerceptionAxis) -> &'static str {
    match axis {
        PerceptionAxis::Hp => "hp",
        PerceptionAxis::Mana => "mana",
        PerceptionAxis::Statuses => "statuses",
        PerceptionAxis::Threat => "threat",
        PerceptionAxis::Telegraph => "telegraph",
    }
}

fn equipment_slot_name(slot: EquipmentSlot) -> &'static str {
    match slot {
        EquipmentSlot::Weapon => "weapon",
        EquipmentSlot::Armor => "armor",
        EquipmentSlot::Accessory => "accessory",
    }
}

fn parse_equipment_slot(name: &str) -> Option<EquipmentSlot> {
    match name {
        "weapon" => Some(EquipmentSlot::Weapon),
        "armor" => Some(EquipmentSlot::Armor),
        "accessory" => Some(EquipmentSlot::Accessory),
        _ => None,
    }
}

fn item_kind_name(kind: &ItemKind) -> &'static str {
    match kind {
        ItemKind::Material => "material",
        ItemKind::Consumable { .. } => "consumable",
        ItemKind::Equipment { .. } => "equipment",
    }
}

fn progression_error_japanese(error: ProgressionError) -> &'static str {
    match error {
        ProgressionError::UnknownCharacter => "成長記録がありません。",
        ProgressionError::CombatActive => "戦闘終了後に変更できます。",
        ProgressionError::ZeroAllocation => "配分数を1以上にしてください。",
        ProgressionError::InsufficientStatPoints => "未使用の能力ポイントが足りません。",
        ProgressionError::StatCapExceeded => "能力値の上限を超えます。",
        ProgressionError::RewardCapacityExceeded => "所持上限のため報酬を受け取れません。",
        ProgressionError::SkillTreeUnavailable => "この職業のスキルツリーはありません。",
        ProgressionError::QuestSkillRequiresAward => {
            "クエスト取得技能はスキルpointでは習得できません。"
        }
        ProgressionError::UnknownSkill => "指定したスキルはありません。",
        ProgressionError::UnknownSkillNode => "指定した習得nodeはありません。",
        ProgressionError::SkillNodeAlreadyLearned => "このnodeは習得済みです。",
        ProgressionError::SkillRankOutOfOrder => "スキルランクは順番に習得してください。",
        ProgressionError::SkillRankNotLearned => "指定したスキルランクは未習得です。",
        ProgressionError::InsufficientSkillPoints => "未使用のスキルポイントが足りません。",
        ProgressionError::JobLevelTooLow => "必要Job Lv.に達していません。",
        ProgressionError::PrerequisiteNotLearned => "必要な前提nodeを先に習得してください。",
        ProgressionError::NotPlayerCharacter => "プレイヤーだけがスキルを習得できます。",
        ProgressionError::InvalidJobChange => "この転職は利用できません。",
        ProgressionError::UnspentJobPoints => "未使用のスキル点を配分してください。",
        ProgressionError::CharacterUnavailable => "現在は転職できません。",
    }
}

fn inventory_error_japanese(error: InventoryError) -> &'static str {
    match error {
        InventoryError::UnknownActor | InventoryError::NoProgressionRecord => {
            "所持品データを確認できません。"
        }
        InventoryError::ActorDead => "戦闘不能中は所持品を変更できません。",
        InventoryError::CombatActive | InventoryError::ShopUnavailable => {
            "戦闘中はshop・装備を利用できません。"
        }
        InventoryError::NotPlayerCharacter => "プレイヤーの所持品だけ操作できます。",
        InventoryError::UnknownItem => "指定したitemはありません。",
        InventoryError::UnknownShop => "指定したshopはありません。",
        InventoryError::OutsideShopRange => "中央campのshop利用範囲外です。",
        InventoryError::ItemNotBuyable => "このitemはshopで購入できません。",
        InventoryError::ItemNotSellable => "このitemはshopで売却できません。",
        InventoryError::ItemNotOwned | InventoryError::InstanceNotOwned => {
            "所持数または装備instanceを確認してください。"
        }
        InventoryError::ItemEquipped => "装備中のitemは売却できません。",
        InventoryError::ItemIsNotEquipment => "装備itemを選択してください。",
        InventoryError::WrongEquipmentSlot => "装備部位が一致しません。",
        InventoryError::InvalidQuantity => "数量は1以上にしてください。",
        InventoryError::InsufficientWallet => "所持金が足りません。",
        InventoryError::CapacityExceeded => "walletまたは所持上限を超えます。",
        InventoryError::InstanceIdExhausted => "装備instance IDの上限に達しました。",
    }
}

fn item_definition_view(content: &ContentPack, item_id: &str) -> VarDictionary {
    let mut item = VarDictionary::new();
    item.set("id", item_id);
    if let Some(definition) = content.item(item_id) {
        item.set("display_name", definition.display_name());
        item.set("kind", item_kind_name(definition.kind()));
        item.set("stack_cap", i64::from(definition.stack_cap().unwrap_or(0)));
        match definition.kind() {
            ItemKind::Material => {}
            ItemKind::Consumable {
                effect,
                cooldown_ticks,
            } => {
                match effect {
                    ItemEffect::RestoreHp { amount } => {
                        item.set("effect", "restore_hp");
                        item.set("effect_amount", i64::from(*amount));
                    }
                    ItemEffect::RestoreMp { amount } => {
                        item.set("effect", "restore_mp");
                        item.set("effect_amount", i64::from(*amount));
                    }
                }
                item.set("cooldown_ticks", i64::from(*cooldown_ticks));
            }
            ItemKind::Equipment {
                slot,
                stat_bonuses,
                perception_bonuses,
                weapon,
            } => {
                item.set("slot", equipment_slot_name(*slot));
                if let Some(weapon) = weapon {
                    item.set("weapon_type", weapon.weapon_type().as_str());
                    item.set("weapon_attack", i64::from(weapon.attack()));
                    item.set("weapon_level", i64::from(weapon.weapon_level()));
                    item.set("weapon_range_m", i64::from(weapon.range_m()));
                }
                let mut bonuses = VarDictionary::new();
                for stat in [
                    BaseStat::Strength,
                    BaseStat::Vitality,
                    BaseStat::Agility,
                    BaseStat::Intelligence,
                    BaseStat::Dexterity,
                    BaseStat::Luck,
                ] {
                    bonuses.set(stat.key(), i64::from(stat_bonuses.get(stat)));
                }
                item.set("stat_bonuses", &bonuses);
                let mut senses = VarDictionary::new();
                for (axis, tier) in perception_bonuses {
                    senses.set(perception_axis_name(*axis), observation_tier_name(*tier));
                }
                item.set("perception_bonuses", &senses);
            }
        }
    }
    item
}

fn parse_sense_level(name: &str) -> Option<SenseLevel> {
    match name {
        "untrained" => Some(SenseLevel::Untrained),
        "life_sense" => Some(SenseLevel::LifeSense),
        "precise" => Some(SenseLevel::Precise),
        _ => None,
    }
}

fn parse_observation_tier(name: &str) -> Option<ObservationTier> {
    match name {
        "none" => Some(ObservationTier::None),
        "basic" => Some(ObservationTier::Basic),
        "precise" => Some(ObservationTier::Precise),
        _ => None,
    }
}

const fn observation_tier_name(tier: ObservationTier) -> &'static str {
    match tier {
        ObservationTier::None => "none",
        ObservationTier::Basic => "basic",
        ObservationTier::Precise => "precise",
    }
}

const fn observation_tier_rank(tier: ObservationTier) -> u8 {
    match tier {
        ObservationTier::None => 0,
        ObservationTier::Basic => 1,
        ObservationTier::Precise => 2,
    }
}

const fn sense_level_rank(level: SenseLevel) -> u8 {
    match level {
        SenseLevel::Untrained => 0,
        SenseLevel::LifeSense => 1,
        SenseLevel::Precise => 2,
    }
}

fn npc_action_dictionary(core: &HealerCore, action: &NpcAction) -> VarDictionary {
    let mut dictionary = VarDictionary::new();
    dictionary.set("actor_id", godot_id(action.actor()));
    dictionary.set("role", npc_role_name(action.role()));
    dictionary.set("state", action.state().as_str());
    dictionary.set("target_id", action.target().map(godot_id).unwrap_or(-1));
    dictionary.set(
        "target_role",
        action.target().map_or("", |target| core.role_for(target)),
    );
    dictionary.set("reason", action.reason());
    let movement = action.movement();
    dictionary.set("movement_kind", movement.kind().as_str());
    dictionary.set(
        "movement_target_id",
        movement.target().map(godot_id).unwrap_or(-1),
    );
    dictionary.set(
        "movement_target_role",
        movement.target().map_or("", |target| core.role_for(target)),
    );
    dictionary.set("preferred_range_m", i64::from(movement.preferred_range_m()));
    dictionary.set("minimum_range_m", i64::from(movement.minimum_range_m()));
    dictionary.set("maximum_range_m", i64::from(movement.maximum_range_m()));
    dictionary.set("avoidance", movement.avoidance().as_str());
    if let Some(destination) = movement.destination() {
        dictionary.set(
            "destination",
            Vector3::new(destination.x(), destination.y(), destination.z()),
        );
    }
    dictionary
}

const fn sense_level_name(level: SenseLevel) -> &'static str {
    match level {
        SenseLevel::Untrained => "untrained",
        SenseLevel::LifeSense => "life_sense",
        SenseLevel::Precise => "precise",
    }
}

const fn health_condition_name(condition: HealthCondition) -> &'static str {
    match condition {
        HealthCondition::Healthy => "healthy",
        HealthCondition::Wounded => "wounded",
        HealthCondition::Critical => "critical",
    }
}

const fn faction_name(faction: Faction) -> &'static str {
    match faction {
        Faction::Ally => "ally",
        Faction::Enemy => "enemy",
    }
}

fn report_actor_name(role: &str, actor: EntityId) -> String {
    match role {
        "player" => "自分".to_owned(),
        "tank" => "Tank".to_owned(),
        "melee_dps" => "Melee".to_owned(),
        "magic_dps" => "Mage".to_owned(),
        "training_enemy" => "訓練敵".to_owned(),
        _ => format!("Actor {}", actor.as_u64()),
    }
}

const fn combat_outcome_name(outcome: CombatOutcome) -> &'static str {
    match outcome {
        CombatOutcome::Victory => "victory",
        CombatOutcome::Defeat => "defeat",
        CombatOutcome::Retreat => "retreat",
        CombatOutcome::Interrupted => "interrupted",
    }
}

const fn npc_role_name(role: NpcRole) -> &'static str {
    match role {
        NpcRole::Tank => "tank",
        NpcRole::Melee => "melee",
        NpcRole::Mage => "mage",
        NpcRole::Enemy => "enemy",
    }
}

const fn status_classification_name(classification: StatusClassification) -> &'static str {
    match classification {
        StatusClassification::Beneficial => "beneficial",
        StatusClassification::Harmful => "harmful",
    }
}

const fn target_rule_name(target: TargetRule) -> &'static str {
    match target {
        TargetRule::SelfOnly => "self_only",
        TargetRule::Friendly => "friendly",
        TargetRule::FriendlyOrUndeadHostile => "friendly_or_undead_hostile",
        TargetRule::FriendlyOrDemonOrUndeadHostile => "friendly_or_demon_or_undead_hostile",
        TargetRule::FriendlyKnockedOut => "friendly_knocked_out",
        TargetRule::Hostile => "hostile",
        TargetRule::GroundPosition => "ground_position",
    }
}

const fn line_of_sight_name(line_of_sight: LineOfSight) -> &'static str {
    match line_of_sight {
        LineOfSight::Clear => "clear",
        LineOfSight::Blocked => "blocked",
        LineOfSight::NotQueried => "not_queried",
    }
}

#[cfg(test)]
mod phase8cd_tests {
    use super::*;

    #[test]
    fn growth_routine_attempts_do_not_repeat_for_an_unchanged_fingerprint() {
        let actor = EntityId::from_raw(17);
        let stats_key = (actor, GrowthDomain::Stats);
        let skills_key = (actor, GrowthDomain::Skills);
        let mut last_attempts = BTreeMap::new();

        assert!(growth_attempt_is_new(
            &mut last_attempts,
            stats_key,
            "same-inputs-and-revision"
        ));
        assert!(!growth_attempt_is_new(
            &mut last_attempts,
            stats_key,
            "same-inputs-and-revision"
        ));
        assert!(growth_attempt_is_new(
            &mut last_attempts,
            stats_key,
            "changed-points-or-revision"
        ));
        assert!(growth_attempt_is_new(
            &mut last_attempts,
            skills_key,
            "same-inputs-and-revision"
        ));
    }

    #[test]
    fn camp_recovery_is_unavailable_while_a_combat_request_is_pending() {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let tank = simulation
            .spawn_entity_with_state(
                Health::new(0, 100),
                Mana::new(0, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        let assignment = NpcAssignment::new(tank, NpcRole::Tank, None);
        simulation
            .register_field_actor(
                &content,
                tank,
                FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
                Some(assignment.clone()),
            )
            .unwrap();
        simulation
            .configure_npc_roster(&content, &[assignment])
            .unwrap();
        let mut core = HealerCore {
            simulation,
            player_id: Some(tank),
            party: vec![PartyEntity {
                role: "tank",
                id: tank,
            }],
            training_enemy: None,
            field_mode: true,
            practice_fixture_mode: false,
            content: Some(content),
            loaded_save_path: None,
            loaded_save_snapshot: None,
            pending_requests: Vec::new(),
            pending_ground_positions: Vec::new(),
            pending_terrain_attributes: Vec::new(),
            pending_training_commands: Vec::new(),
            observed_events: Vec::new(),
            combat_feedback: Vec::new(),
            telegraph_ids: BTreeMap::new(),
            next_telegraph_id: 1,
            report_actor_metadata: BTreeMap::new(),
            combat_events: Vec::new(),
            combat_rejections: Vec::new(),
            world_transfers: Vec::new(),
            routine_manager: None,
            party_routine_assignment: None,
            party_routine_error: None,
            routine_last_error: None,
            routine_failures: Vec::new(),
            player_routine_slot: None,
            player_routine_error: None,
            player_routine_movement_target: None,
            player_growth_slot: None,
            player_growth_stats_enabled: false,
            player_growth_skills_enabled: false,
            player_growth_error: None,
            growth_last_attempts: BTreeMap::new(),
            growth_actor_errors: BTreeMap::new(),
            growth_manual_suppression: BTreeSet::new(),
            last_error: None,
        };

        assert!(core.camp_recovery_available());
        assert_eq!(core.camp_recovery_blocking_reason(), "");
        assert_eq!(core.save_boundary_blocking_reason(), None);
        core.pending_requests
            .push(CombatRequest::use_skill_at_rank(tank, tank, "al_heal", 1));
        assert!(!core.camp_recovery_available());
        assert_eq!(
            core.save_boundary_blocking_reason(),
            Some("未処理の戦闘requestを処理した後に救援帰還できます。")
        );
        assert_eq!(
            core.camp_recovery_blocking_reason(),
            "未処理の戦闘requestを処理した後に救援帰還できます。"
        );
        core.pending_requests.clear();
        core.player_growth_slot = Some("balanced".to_owned());
        core.player_growth_stats_enabled = true;
        core.player_growth_skills_enabled = true;
        core.simulation
            .return_party_to_camp(core.content.as_ref().unwrap())
            .unwrap();
        core.reset_player_growth_after_camp_recovery();
        assert_eq!(core.player_growth_slot.as_deref(), Some("balanced"));
        assert!(!core.player_growth_stats_enabled);
        assert!(!core.player_growth_skills_enabled);
    }
}
