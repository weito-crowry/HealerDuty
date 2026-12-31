use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fmt, fs,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

use healer_duty_core::{
    BaseStat, BehaviorCombatRequest, BehaviorContext, BehaviorDecision, BehaviorMovementRequest,
    BuiltinRoutineProvider, EntityId, GrowthContext, GrowthDecision, NpcPersonalityOverrides,
    NpcRole, PartyContext, PartyDecision, PlayerBehaviorContext, ProgressionRole,
    RoutineCandidateId, RoutineMovementKind, RoutineProvider, RoutineProviderError, WorldPosition,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map as JsonMap, Value as JsonValue};
use sha2::{Digest, Sha256};

use crate::{
    lua_runtime::{
        Invocation, LuaProgram, optional_state, optional_string, output_object, required_string,
        sanitize_error, validate_state,
    },
    manifest::{
        LoadedModule, LoadedRevision, LoadedRoutine, MAX_SOURCE_FILE_BYTES, RoutineKind,
        load_revision, read_bounded, read_utf8_source, resolve_file, validate_path_text,
    },
    projection::{self, ProjectedContext},
};

pub(crate) const MAX_CALL_INSTRUCTIONS: usize = 50_000;
const MAX_TICK_INSTRUCTIONS: usize = 200_000;
pub(crate) const MAX_MEMORY_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const MAX_STATE_BYTES: usize = 16 * 1024;
const MAX_RUNTIME_INSTANCES: usize = 24;
const MAX_DIAGNOSTICS: usize = 500;
const MAX_PERSONAL_PROFILE_BYTES: usize = 16 * 1024;
const MAX_PERSONAL_MODULES: usize = 16;
static NEXT_PERSONAL_STAGE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub enum ManagerError {
    InvalidRoot(String),
    UnsafePath(String),
    Manifest(String),
    Compile(String),
    NotReady,
    UnknownRoutine(String),
    WrongRoutineKind {
        expected: RoutineKind,
        actual: RoutineKind,
    },
    Capacity,
}

impl fmt::Display for ManagerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot(message) => write!(formatter, "invalid routine root: {message}"),
            Self::UnsafePath(message) => write!(formatter, "unsafe routine path: {message}"),
            Self::Manifest(message) => write!(formatter, "routine manifest error: {message}"),
            Self::Compile(message) => write!(formatter, "routine validation failed: {message}"),
            Self::NotReady => formatter.write_str("routine manager is not active"),
            Self::UnknownRoutine(id) => write!(formatter, "unknown routine id: {id}"),
            Self::WrongRoutineKind { expected, actual } => write!(
                formatter,
                "routine kind mismatch: expected {}, got {}",
                expected.as_str(),
                actual.as_str()
            ),
            Self::Capacity => formatter.write_str("routine instance capacity reached"),
        }
    }
}

impl std::error::Error for ManagerError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoutineDiagnosticKind {
    Execution,
    Decode,
    InstructionBudget,
    Quarantined,
}

impl RoutineDiagnosticKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Execution => "execution",
            Self::Decode => "decode",
            Self::InstructionBudget => "instruction_budget",
            Self::Quarantined => "quarantined",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoutineDiagnostic {
    pub routine_id: String,
    pub actor_id: Option<String>,
    pub revision: String,
    pub tick: Option<String>,
    pub kind: RoutineDiagnosticKind,
    pub error: String,
    pub instructions: usize,
    pub elapsed_micros: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoutineInfo {
    pub id: String,
    pub kind: RoutineKind,
    pub source_bytes: usize,
    pub common_module_ids: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerRoutineSlot {
    pub slot_id: String,
    pub display_name: String,
    pub routine_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerGrowthRoutineSlot {
    pub slot_id: String,
    pub display_name: String,
    pub routine_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoutineValidation {
    pub source_revision: String,
    pub routine_count: usize,
    pub common_module_count: usize,
    pub source_bytes: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ManagerStatus {
    pub root: PathBuf,
    pub source_revision: String,
    pub active_revision: Option<String>,
    pub routine_count: usize,
    pub assigned_instance_count: usize,
    pub routed_npc_instances: usize,
    pub quarantined_actors: usize,
    pub calls: u64,
    pub instructions_last_tick: usize,
    pub peak_memory_limit_bytes_per_instance: usize,
    pub tick_instruction_limit: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RoutineMetrics {
    pub calls: u64,
    pub last_tick_calls: u64,
    pub behavior_calls: u64,
    pub growth_calls: u64,
    pub party_calls: u64,
    pub party_candidate_rows: u64,
    pub last_tick_party_candidate_rows: u64,
    pub party_candidates: u64,
    pub last_tick_party_candidates: u64,
    pub instructions: u64,
    pub last_tick_instructions: usize,
    pub elapsed_micros: u64,
    pub last_tick_elapsed_micros: u64,
    pub projection_micros: u64,
    pub last_tick_projection_micros: u64,
    pub behavior_elapsed_micros: u64,
    pub growth_elapsed_micros: u64,
    pub party_elapsed_micros: u64,
    pub peak_call_micros: u64,
    pub peak_memory_bytes: usize,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct RuntimeKey {
    actor: EntityId,
    kind: RoutineKind,
}

struct RuntimeInstance {
    routine_id: String,
    routed_definition_id: Option<String>,
    routed_npc_identity: Option<IndividualNpcIdentity>,
    source_revision: String,
    program: LuaProgram,
    state: JsonValue,
    consecutive_errors: u8,
    quarantined: bool,
}

impl RuntimeInstance {
    fn new(routine: &LoadedRoutine) -> Result<Self, ManagerError> {
        let mut program = LuaProgram::compile(routine)?;
        program.validate_entrypoints()?;
        Ok(Self {
            routine_id: routine.id.clone(),
            routed_definition_id: None,
            routed_npc_identity: None,
            source_revision: String::new(),
            program,
            state: JsonValue::Null,
            consecutive_errors: 0,
            quarantined: false,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct IndividualNpcIdentity {
    campaign_id: String,
    character_id: String,
    class_id: String,
    personality_profile_id: String,
    template_role: &'static str,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PersonalProfile {
    schema_version: u32,
    #[serde(default)]
    campaign_id: Option<String>,
    #[serde(default)]
    character_id: Option<String>,
    class_id: String,
    personality_profile_id: String,
    behavior_path: String,
    growth_path: String,
    #[serde(default)]
    behavior_modules: Vec<String>,
    #[serde(default)]
    personality_override: Option<PersonalPersonalityOverride>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PersonalPersonalityOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mastery: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reaction_speed: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    aggression: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    caution: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    coordination: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resource_management: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    threat_management: Option<u8>,
}

impl PersonalPersonalityOverride {
    fn to_core(&self) -> Result<Option<NpcPersonalityOverrides>, ManagerError> {
        let override_values = NpcPersonalityOverrides::try_new(
            self.mastery,
            self.reaction_speed,
            self.aggression,
            self.caution,
            self.coordination,
            self.resource_management,
            self.threat_management,
        )
        .ok_or_else(|| {
            ManagerError::Manifest("personal personality axes must be between 0 and 100".to_owned())
        })?;
        Ok((self.mastery.is_some()
            || self.reaction_speed.is_some()
            || self.aggression.is_some()
            || self.caution.is_some()
            || self.coordination.is_some()
            || self.resource_management.is_some()
            || self.threat_management.is_some())
        .then_some(override_values))
    }
}

struct PreparedIndividual {
    instance: RuntimeInstance,
    growth_instance: Option<RuntimeInstance>,
    growth_error: Option<String>,
    personality_override: Option<NpcPersonalityOverrides>,
}

struct IndividualPrepareError {
    source_revision: Option<String>,
    message: String,
}

impl From<ManagerError> for IndividualPrepareError {
    fn from(error: ManagerError) -> Self {
        Self {
            source_revision: None,
            message: error.to_string(),
        }
    }
}

impl IndividualPrepareError {
    fn with_source_revision(source_revision: String, error: ManagerError) -> Self {
        Self {
            source_revision: Some(source_revision),
            message: error.to_string(),
        }
    }
}

#[derive(Serialize)]
struct StoredPersonalProfile<'a> {
    schema_version: u32,
    campaign_id: &'a str,
    character_id: &'a str,
    class_id: &'a str,
    personality_profile_id: &'a str,
    behavior_path: &'a str,
    growth_path: &'a str,
    behavior_modules: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    personality_override: Option<&'a PersonalPersonalityOverride>,
}

/// Host-side owner for external routine files and actor-local Lua instances.
/// It contains no Simulation reference and is not serializable.
pub struct RoutineManager {
    root: PathBuf,
    active: Option<LoadedRevision>,
    instances: BTreeMap<RuntimeKey, RuntimeInstance>,
    player_slot_assignments: BTreeMap<EntityId, String>,
    player_growth_slot_assignments: BTreeMap<EntityId, String>,
    individual_fallbacks: BTreeMap<RuntimeKey, IndividualNpcIdentity>,
    individual_growth_fallbacks: BTreeMap<RuntimeKey, IndividualNpcIdentity>,
    individual_personality_overrides: BTreeMap<EntityId, NpcPersonalityOverrides>,
    builtin: BuiltinRoutineProvider,
    diagnostics: VecDeque<RoutineDiagnostic>,
    tick_budget_tick: Option<u64>,
    tick_instructions: usize,
    metrics: RoutineMetrics,
}

impl RoutineManager {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let root = if root.is_absolute() {
            root
        } else {
            std::env::current_dir()
                .map(|directory| directory.join(&root))
                .unwrap_or(root)
        };
        Self {
            root,
            active: None,
            instances: BTreeMap::new(),
            player_slot_assignments: BTreeMap::new(),
            player_growth_slot_assignments: BTreeMap::new(),
            individual_fallbacks: BTreeMap::new(),
            individual_growth_fallbacks: BTreeMap::new(),
            individual_personality_overrides: BTreeMap::new(),
            builtin: BuiltinRoutineProvider,
            diagnostics: VecDeque::new(),
            tick_budget_tick: None,
            tick_instructions: 0,
            metrics: RoutineMetrics::default(),
        }
    }

    /// Resolves the conventional `routines` folder beside the application executable.
    pub fn resolve_default_root(executable: impl AsRef<Path>) -> Result<PathBuf, ManagerError> {
        executable
            .as_ref()
            .parent()
            .map(|parent| parent.join("routines"))
            .ok_or_else(|| ManagerError::InvalidRoot("executable path has no parent".to_owned()))
    }

    /// Parses files, validates paths/dependencies, and compiles every entrypoint without activation.
    pub fn validate(&self) -> Result<RoutineValidation, ManagerError> {
        let candidate = self.load_candidate()?;
        validate_candidate(&candidate)?;
        Ok(validation_from(&candidate))
    }

    /// Activates a fully validated source revision. Failed global validation leaves the complete
    /// active revision untouched; failed personal preparation preserves a matching actor's prior
    /// active instance and falls back only when that identity has no working instance.
    pub fn activate(&mut self) -> Result<RoutineValidation, ManagerError> {
        let candidate = self.load_candidate()?;
        validate_candidate(&candidate)?;
        let mut instances = BTreeMap::new();
        let mut individual_fallbacks = BTreeMap::new();
        let mut individual_growth_fallbacks = BTreeMap::new();
        let mut individual_personality_overrides = BTreeMap::new();
        let mut individual_diagnostics = Vec::new();
        let mut individual_routes = BTreeMap::new();
        for (key, instance) in &self.instances {
            if let Some(identity) = &instance.routed_npc_identity {
                individual_routes.insert(
                    RuntimeKey {
                        actor: key.actor,
                        kind: RoutineKind::Behavior,
                    },
                    identity.clone(),
                );
            }
        }
        individual_routes.extend(
            self.individual_fallbacks
                .iter()
                .map(|(key, identity)| (*key, identity.clone())),
        );
        individual_routes.extend(
            self.individual_growth_fallbacks
                .iter()
                .map(|(key, identity)| {
                    (
                        RuntimeKey {
                            actor: key.actor,
                            kind: RoutineKind::Behavior,
                        },
                        identity.clone(),
                    )
                }),
        );
        for (key, previous) in &self.instances {
            if key.kind == RoutineKind::Behavior
                && self.player_slot_assignments.contains_key(&key.actor)
            {
                continue;
            }
            if key.kind == RoutineKind::Growth
                && self.player_growth_slot_assignments.contains_key(&key.actor)
            {
                continue;
            }
            if previous.routed_npc_identity.is_some() {
                continue;
            }
            let (routine, routed_definition_id) = if let Some(definition_id) =
                previous.routed_definition_id.as_deref()
            {
                let Some(routine_id) = candidate.monster_routines_by_definition.get(definition_id)
                else {
                    continue;
                };
                let routine = candidate
                    .routines
                    .get(routine_id)
                    .ok_or_else(|| ManagerError::UnknownRoutine(routine_id.clone()))?;
                (routine, Some(definition_id.to_owned()))
            } else {
                let routine = candidate
                    .routines
                    .get(&previous.routine_id)
                    .ok_or_else(|| ManagerError::UnknownRoutine(previous.routine_id.clone()))?;
                (routine, None)
            };
            if routine.kind != key.kind {
                return Err(ManagerError::WrongRoutineKind {
                    expected: key.kind,
                    actual: routine.kind,
                });
            }
            let mut instance = RuntimeInstance::new(routine)?;
            instance.routed_definition_id = routed_definition_id;
            instance.source_revision = candidate.revision.clone();
            instances.insert(*key, instance);
        }
        for (key, identity) in individual_routes {
            let growth_key = RuntimeKey {
                actor: key.actor,
                kind: RoutineKind::Growth,
            };
            match prepare_individual(&self.root, &candidate, identity.clone()) {
                Ok(prepared) => {
                    let source_revision = prepared.instance.source_revision.clone();
                    if let Some(personality_override) = prepared.personality_override {
                        individual_personality_overrides.insert(key.actor, personality_override);
                    }
                    instances.insert(key, prepared.instance);
                    if let Some(growth_instance) = prepared.growth_instance {
                        instances.insert(growth_key, growth_instance);
                        self.individual_growth_fallbacks.remove(&growth_key);
                    } else if let Some(previous) = self
                        .instances
                        .remove(&growth_key)
                        .filter(|instance| instance.routed_npc_identity.as_ref() == Some(&identity))
                    {
                        let active_revision = previous.source_revision.clone();
                        instances.insert(growth_key, previous);
                        individual_growth_fallbacks.insert(growth_key, identity.clone());
                        individual_diagnostics.push((
                            growth_key,
                            source_revision.clone(),
                            format!(
                                "growth source failed; preserving active revision {active_revision}"
                            ),
                        ));
                    } else {
                        individual_growth_fallbacks.insert(growth_key, identity.clone());
                    }
                    if let Some(error) = prepared.growth_error {
                        individual_diagnostics.push((
                            growth_key,
                            source_revision.clone(),
                            format!("growth routine unavailable; behavior remains active: {error}"),
                        ));
                    }
                    self.individual_fallbacks.remove(&key);
                }
                Err(error) => {
                    let source_revision = error
                        .source_revision
                        .clone()
                        .unwrap_or_else(|| candidate.revision.clone());
                    let previous = self.instances.remove(&key).filter(|instance| {
                        instance.routed_npc_identity.as_ref() == Some(&identity)
                    });
                    if let Some(previous) = previous {
                        let active_revision = previous.source_revision.clone();
                        if let Some(personality_override) =
                            self.individual_personality_overrides.get(&key.actor)
                        {
                            individual_personality_overrides
                                .insert(key.actor, *personality_override);
                        }
                        instances.insert(key, previous);
                        individual_diagnostics.push((
                            key,
                            source_revision.clone(),
                            format!(
                                "source revision {source_revision} failed; preserving active revision {active_revision}: {}",
                                error.message
                            ),
                        ));
                    } else {
                        individual_fallbacks.insert(key, identity.clone());
                        individual_diagnostics.push((
                            key,
                            source_revision.clone(),
                            format!(
                                "source revision {source_revision} failed; individual behavior unavailable; builtin fallback: {}",
                                error.message
                            ),
                        ));
                    }
                    match prepare_individual_growth(&self.root, &candidate, identity.clone()) {
                        Ok(growth_instance) => {
                            instances.insert(growth_key, growth_instance);
                        }
                        Err(growth_error) => {
                            if let Some(previous) =
                                self.instances.remove(&growth_key).filter(|instance| {
                                    instance.routed_npc_identity.as_ref() == Some(&identity)
                                })
                            {
                                let active_revision = previous.source_revision.clone();
                                instances.insert(growth_key, previous);
                                individual_diagnostics.push((
                                    growth_key,
                                    candidate.revision.clone(),
                                    format!("growth source failed; preserving active revision {active_revision}: {growth_error}"),
                                ));
                                individual_growth_fallbacks.insert(growth_key, identity);
                            } else {
                                individual_growth_fallbacks.insert(growth_key, identity.clone());
                                individual_diagnostics.push((
                                    growth_key,
                                    candidate.revision.clone(),
                                    format!("growth routine unavailable; points retained: {growth_error}"),
                                ));
                            }
                        }
                    }
                }
            }
        }
        for (actor, slot_id) in &self.player_slot_assignments {
            let Some(slot) = candidate.player_slots.get(slot_id) else {
                continue;
            };
            let Some(routine) = candidate.routines.get(&slot.routine_id) else {
                continue;
            };
            let mut instance = RuntimeInstance::new(routine)?;
            instance.source_revision = candidate.revision.clone();
            instances.insert(
                RuntimeKey {
                    actor: *actor,
                    kind: RoutineKind::Behavior,
                },
                instance,
            );
        }
        for (actor, slot_id) in &self.player_growth_slot_assignments {
            let Some(slot) = candidate.player_growth_slots.get(slot_id) else {
                continue;
            };
            let Some(routine) = candidate.routines.get(&slot.routine_id) else {
                continue;
            };
            let mut instance = RuntimeInstance::new(routine)?;
            instance.source_revision = candidate.revision.clone();
            instances.insert(
                RuntimeKey {
                    actor: *actor,
                    kind: RoutineKind::Growth,
                },
                instance,
            );
        }
        let report = validation_from(&candidate);
        self.active = Some(candidate);
        self.instances = instances;
        self.individual_fallbacks = individual_fallbacks;
        self.individual_growth_fallbacks = individual_growth_fallbacks;
        self.individual_personality_overrides = individual_personality_overrides;
        self.reset_tick_budget();
        self.metrics = RoutineMetrics::default();
        for (key, source_revision, error) in individual_diagnostics {
            self.push_diagnostic(RoutineDiagnostic {
                routine_id: "npc.individual".to_owned(),
                actor_id: Some(key.actor.as_u64().to_string()),
                revision: source_revision,
                tick: None,
                kind: RoutineDiagnosticKind::Execution,
                error,
                instructions: 0,
                elapsed_micros: 0,
            });
        }
        Ok(report)
    }

    pub fn reload(&mut self) -> Result<RoutineValidation, ManagerError> {
        self.activate()
    }

    pub fn status(&self) -> Result<ManagerStatus, ManagerError> {
        let source = self.load_candidate()?;
        let active_revision = self
            .active
            .as_ref()
            .map(|revision| revision.revision.clone());
        let quarantined = self
            .instances
            .iter()
            .filter(|(_, instance)| instance.quarantined)
            .map(|(key, _)| key.actor)
            .collect::<BTreeSet<_>>()
            .len();
        Ok(ManagerStatus {
            root: self.root.clone(),
            source_revision: source.revision,
            active_revision,
            routine_count: source.routines.len(),
            assigned_instance_count: self.instances.len(),
            routed_npc_instances: self.routed_npc_instance_count(),
            quarantined_actors: quarantined,
            calls: self.metrics.calls,
            instructions_last_tick: self.metrics.last_tick_instructions,
            peak_memory_limit_bytes_per_instance: MAX_MEMORY_BYTES,
            tick_instruction_limit: MAX_TICK_INSTRUCTIONS,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn runtime_instance_count(&self, kind: RoutineKind) -> usize {
        self.instances.keys().filter(|key| key.kind == kind).count()
    }

    pub fn quarantined_instance_count(&self) -> usize {
        self.instances
            .values()
            .filter(|instance| instance.quarantined)
            .count()
    }

    pub fn used_memory_bytes(&self) -> usize {
        self.instances
            .values()
            .map(|instance| instance.program.used_memory_bytes())
            .sum()
    }

    pub fn list(&self) -> Vec<RoutineInfo> {
        self.active
            .as_ref()
            .map(|revision| {
                revision
                    .routines
                    .values()
                    .map(|routine| RoutineInfo {
                        id: routine.id.clone(),
                        kind: routine.kind,
                        source_bytes: routine.source.len(),
                        common_module_ids: routine
                            .modules
                            .iter()
                            .map(|module| module.id.clone())
                            .collect(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn player_slots(&self) -> Vec<PlayerRoutineSlot> {
        self.active
            .as_ref()
            .map(|revision| {
                revision
                    .player_slots
                    .values()
                    .map(|slot| PlayerRoutineSlot {
                        slot_id: slot.slot_id.clone(),
                        display_name: slot.display_name.clone(),
                        routine_id: slot.routine_id.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn player_growth_slots(&self) -> Vec<PlayerGrowthRoutineSlot> {
        self.active
            .as_ref()
            .map(|revision| {
                revision
                    .player_growth_slots
                    .values()
                    .map(|slot| PlayerGrowthRoutineSlot {
                        slot_id: slot.slot_id.clone(),
                        display_name: slot.display_name.clone(),
                        routine_id: slot.routine_id.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Assigns one manifest-declared player slot. Re-selecting the active slot preserves its
    /// actor-local state; changing the slot builds a fresh isolated Lua instance.
    pub fn select_player_slot(
        &mut self,
        actor: EntityId,
        slot_id: &str,
    ) -> Result<(), ManagerError> {
        let active = self.active.as_ref().ok_or(ManagerError::NotReady)?;
        let slot = active
            .player_slots
            .get(slot_id)
            .ok_or_else(|| ManagerError::UnknownRoutine(slot_id.to_owned()))?;
        if self
            .player_slot_assignments
            .get(&actor)
            .is_some_and(|current| current == slot_id)
            && self
                .instances
                .get(&RuntimeKey {
                    actor,
                    kind: RoutineKind::Behavior,
                })
                .is_some_and(|instance| instance.routine_id == slot.routine_id)
        {
            return Ok(());
        }
        let routine = active
            .routines
            .get(&slot.routine_id)
            .ok_or_else(|| ManagerError::UnknownRoutine(slot.routine_id.clone()))?;
        let key = RuntimeKey {
            actor,
            kind: RoutineKind::Behavior,
        };
        if !self.instances.contains_key(&key) && self.instances.len() >= MAX_RUNTIME_INSTANCES {
            return Err(ManagerError::Capacity);
        }
        let mut instance = RuntimeInstance::new(routine)?;
        instance.source_revision = active.revision.clone();
        self.instances.insert(key, instance);
        self.player_slot_assignments
            .insert(actor, slot_id.to_owned());
        Ok(())
    }

    pub fn player_slot_for(&self, actor: EntityId) -> Option<&str> {
        self.player_slot_assignments.get(&actor).map(String::as_str)
    }

    pub fn select_player_growth_slot(
        &mut self,
        actor: EntityId,
        slot_id: &str,
    ) -> Result<(), ManagerError> {
        let active = self.active.as_ref().ok_or(ManagerError::NotReady)?;
        let slot = active
            .player_growth_slots
            .get(slot_id)
            .ok_or_else(|| ManagerError::UnknownRoutine(slot_id.to_owned()))?;
        if self
            .player_growth_slot_assignments
            .get(&actor)
            .is_some_and(|current| current == slot_id)
            && self
                .instances
                .get(&RuntimeKey {
                    actor,
                    kind: RoutineKind::Growth,
                })
                .is_some_and(|instance| instance.routine_id == slot.routine_id)
        {
            return Ok(());
        }
        let routine = active
            .routines
            .get(&slot.routine_id)
            .ok_or_else(|| ManagerError::UnknownRoutine(slot.routine_id.clone()))?;
        let key = RuntimeKey {
            actor,
            kind: RoutineKind::Growth,
        };
        if !self.instances.contains_key(&key) && self.instances.len() >= MAX_RUNTIME_INSTANCES {
            return Err(ManagerError::Capacity);
        }
        let mut instance = RuntimeInstance::new(routine)?;
        instance.source_revision = active.revision.clone();
        self.instances.insert(key, instance);
        self.player_growth_slot_assignments
            .insert(actor, slot_id.to_owned());
        Ok(())
    }

    pub fn player_growth_slot_for(&self, actor: EntityId) -> Option<&str> {
        self.player_growth_slot_assignments
            .get(&actor)
            .map(String::as_str)
    }

    pub fn get_source(&self, routine_id: &str) -> Result<&str, ManagerError> {
        let revision = self.active.as_ref().ok_or(ManagerError::NotReady)?;
        revision
            .routines
            .get(routine_id)
            .map(|routine| routine.source.as_str())
            .ok_or_else(|| ManagerError::UnknownRoutine(routine_id.to_owned()))
    }

    pub fn list_modules(&self) -> Vec<(String, usize)> {
        self.active
            .as_ref()
            .map(|revision| {
                revision
                    .modules
                    .iter()
                    .map(|(id, source)| (id.clone(), source.len()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_module_source(&self, module_id: &str) -> Result<&str, ManagerError> {
        let revision = self.active.as_ref().ok_or(ManagerError::NotReady)?;
        revision
            .modules
            .get(module_id)
            .map(String::as_str)
            .ok_or_else(|| ManagerError::UnknownRoutine(module_id.to_owned()))
    }

    pub fn assign_behavior(
        &mut self,
        actor: EntityId,
        routine_id: &str,
    ) -> Result<(), ManagerError> {
        self.assign(actor, RoutineKind::Behavior, routine_id)
    }

    pub fn assign_growth(&mut self, actor: EntityId, routine_id: &str) -> Result<(), ManagerError> {
        self.assign(actor, RoutineKind::Growth, routine_id)
    }

    pub fn assign_party(&mut self, actor: EntityId, routine_id: &str) -> Result<(), ManagerError> {
        self.assign(actor, RoutineKind::Party, routine_id)
    }

    pub fn unassign(&mut self, actor: EntityId, kind: RoutineKind) -> bool {
        let key = RuntimeKey { actor, kind };
        if kind == RoutineKind::Behavior {
            self.player_slot_assignments.remove(&actor);
        } else if kind == RoutineKind::Growth {
            self.player_growth_slot_assignments.remove(&actor);
        }
        self.individual_fallbacks.remove(&key);
        self.individual_growth_fallbacks.remove(&key);
        self.instances.remove(&key).is_some()
    }

    /// Releases an automatically routed monster VM after its field actor retires.
    pub fn retire_monster_actor(&mut self, actor: EntityId) -> bool {
        let key = RuntimeKey {
            actor,
            kind: RoutineKind::Behavior,
        };
        if self
            .instances
            .get(&key)
            .is_some_and(|instance| instance.routed_definition_id.is_some())
        {
            self.instances.remove(&key);
            true
        } else {
            false
        }
    }

    /// Releases every actor-local routine and fallback marker at a simulation boundary.
    pub fn clear_instances(&mut self) {
        self.instances.clear();
        self.player_slot_assignments.clear();
        self.player_growth_slot_assignments.clear();
        self.individual_fallbacks.clear();
        self.individual_growth_fallbacks.clear();
        self.individual_personality_overrides.clear();
        self.diagnostics.clear();
        self.metrics = RoutineMetrics::default();
        self.reset_tick_budget();
    }

    /// Releases a retired actor's routed behavior runtime without affecting other actors.
    pub fn retire_actor(&mut self, actor: EntityId) -> bool {
        let keys = [
            RuntimeKey {
                actor,
                kind: RoutineKind::Behavior,
            },
            RuntimeKey {
                actor,
                kind: RoutineKind::Growth,
            },
            RuntimeKey {
                actor,
                kind: RoutineKind::Party,
            },
        ];
        let mut removed = false;
        for key in keys {
            self.individual_fallbacks.remove(&key);
            self.individual_growth_fallbacks.remove(&key);
            removed |= self.instances.remove(&key).is_some();
        }
        self.player_slot_assignments.remove(&actor);
        self.player_growth_slot_assignments.remove(&actor);
        self.individual_personality_overrides.remove(&actor);
        removed
    }

    pub fn routed_monster_instance_count(&self) -> usize {
        self.instances
            .values()
            .filter(|instance| instance.routed_definition_id.is_some())
            .count()
    }

    pub fn routed_npc_instance_count(&self) -> usize {
        self.instances
            .iter()
            .filter(|(key, instance)| {
                key.kind == RoutineKind::Behavior && instance.routed_npc_identity.is_some()
            })
            .count()
    }

    pub fn diagnostics(&self) -> impl ExactSizeIterator<Item = &RoutineDiagnostic> {
        self.diagnostics.iter()
    }

    pub fn individual_personality_override(
        &self,
        actor: EntityId,
    ) -> Option<NpcPersonalityOverrides> {
        self.individual_personality_overrides.get(&actor).copied()
    }

    pub const fn metrics(&self) -> RoutineMetrics {
        self.metrics
    }

    pub fn active_revision(&self) -> Option<&str> {
        self.active
            .as_ref()
            .map(|revision| revision.revision.as_str())
    }

    pub fn active_routine_count(&self) -> usize {
        self.active
            .as_ref()
            .map_or(0, |revision| revision.routines.len())
    }

    pub fn assigned_routine(&self, actor: EntityId, kind: RoutineKind) -> Option<&str> {
        self.instances
            .get(&RuntimeKey { actor, kind })
            .map(|instance| instance.routine_id.as_str())
    }

    pub fn active_growth_revision(&self, actor: EntityId) -> Option<&str> {
        self.instances
            .get(&RuntimeKey {
                actor,
                kind: RoutineKind::Growth,
            })
            .map(|instance| instance.source_revision.as_str())
    }

    fn assign(
        &mut self,
        actor: EntityId,
        kind: RoutineKind,
        routine_id: &str,
    ) -> Result<(), ManagerError> {
        let active = self.active.as_ref().ok_or(ManagerError::NotReady)?;
        let routine = active
            .routines
            .get(routine_id)
            .ok_or_else(|| ManagerError::UnknownRoutine(routine_id.to_owned()))?;
        if routine.kind != kind {
            return Err(ManagerError::WrongRoutineKind {
                expected: kind,
                actual: routine.kind,
            });
        }
        let key = RuntimeKey { actor, kind };
        if !self.instances.contains_key(&key) && self.instances.len() >= MAX_RUNTIME_INSTANCES {
            return Err(ManagerError::Capacity);
        }
        let candidate = RuntimeInstance::new(routine)?;
        let mut candidate = candidate;
        candidate.source_revision = active.revision.clone();
        self.instances.insert(key, candidate);
        Ok(())
    }

    fn load_candidate(&self) -> Result<LoadedRevision, ManagerError> {
        let metadata = std::fs::symlink_metadata(&self.root)
            .map_err(|_| ManagerError::InvalidRoot("routine root does not exist".to_owned()))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(ManagerError::InvalidRoot(
                "routine root must be a regular directory".to_owned(),
            ));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(ManagerError::InvalidRoot(
                    "routine root cannot be a reparse point".to_owned(),
                ));
            }
        }
        load_revision(&self.root)
    }

    fn begin_tick(&mut self, tick: u64) -> usize {
        if self.tick_budget_tick != Some(tick) {
            self.tick_budget_tick = Some(tick);
            self.tick_instructions = 0;
            self.metrics.last_tick_instructions = 0;
            self.metrics.last_tick_calls = 0;
            self.metrics.last_tick_elapsed_micros = 0;
            self.metrics.last_tick_projection_micros = 0;
            self.metrics.last_tick_party_candidate_rows = 0;
            self.metrics.last_tick_party_candidates = 0;
        }
        MAX_TICK_INSTRUCTIONS.saturating_sub(self.tick_instructions)
    }

    fn add_projection_metrics(&mut self, elapsed_micros: u64) {
        self.metrics.projection_micros = self
            .metrics
            .projection_micros
            .saturating_add(elapsed_micros);
        self.metrics.last_tick_projection_micros = self
            .metrics
            .last_tick_projection_micros
            .saturating_add(elapsed_micros);
    }

    fn add_metrics(&mut self, key: RuntimeKey, instructions: usize, elapsed_micros: u64) {
        self.tick_instructions = self.tick_instructions.saturating_add(instructions);
        self.metrics.calls = self.metrics.calls.saturating_add(1);
        self.metrics.last_tick_calls = self.metrics.last_tick_calls.saturating_add(1);
        self.metrics.elapsed_micros = self.metrics.elapsed_micros.saturating_add(elapsed_micros);
        self.metrics.last_tick_elapsed_micros = self
            .metrics
            .last_tick_elapsed_micros
            .saturating_add(elapsed_micros);
        let memory_bytes = self
            .instances
            .get(&key)
            .map_or(0, |instance| instance.program.used_memory_bytes());
        self.metrics.peak_memory_bytes = self.metrics.peak_memory_bytes.max(memory_bytes);
        match key.kind {
            RoutineKind::Behavior => {
                self.metrics.behavior_calls = self.metrics.behavior_calls.saturating_add(1);
                self.metrics.behavior_elapsed_micros = self
                    .metrics
                    .behavior_elapsed_micros
                    .saturating_add(elapsed_micros);
            }
            RoutineKind::Growth => {
                self.metrics.growth_calls = self.metrics.growth_calls.saturating_add(1);
                self.metrics.growth_elapsed_micros = self
                    .metrics
                    .growth_elapsed_micros
                    .saturating_add(elapsed_micros);
            }
            RoutineKind::Party => {
                self.metrics.party_elapsed_micros = self
                    .metrics
                    .party_elapsed_micros
                    .saturating_add(elapsed_micros);
            }
        }
        self.metrics.instructions = self
            .metrics
            .instructions
            .saturating_add(instructions as u64);
        self.metrics.last_tick_instructions = self.tick_instructions;
        self.metrics.peak_call_micros = self.metrics.peak_call_micros.max(elapsed_micros);
    }

    fn reset_tick_budget(&mut self) {
        self.tick_budget_tick = None;
        self.tick_instructions = 0;
    }

    fn record_failure(
        &mut self,
        key: RuntimeKey,
        tick: Option<u64>,
        kind: RoutineDiagnosticKind,
        message: String,
        instructions: usize,
        elapsed_micros: u64,
    ) -> RoutineProviderError {
        let active_revision = self.active.as_ref().map(|active| active.revision.clone());
        let Some(instance) = self.instances.get_mut(&key) else {
            return RoutineProviderError::new("routine instance disappeared");
        };
        let revision = if instance.source_revision.is_empty() {
            active_revision.unwrap_or_else(|| "unavailable".to_owned())
        } else {
            instance.source_revision.clone()
        };
        instance.consecutive_errors = instance.consecutive_errors.saturating_add(1);
        let became_quarantined = !instance.quarantined && instance.consecutive_errors >= 3;
        instance.quarantined |= became_quarantined;
        let routine_id = instance.routine_id.clone();
        let _ = instance;
        self.push_diagnostic(RoutineDiagnostic {
            routine_id: routine_id.clone(),
            actor_id: Some(key.actor.as_u64().to_string()),
            revision: revision.clone(),
            tick: tick.map(|value| value.to_string()),
            kind,
            error: sanitize_error(&message),
            instructions,
            elapsed_micros,
        });
        if became_quarantined {
            self.push_diagnostic(RoutineDiagnostic {
                routine_id,
                actor_id: Some(key.actor.as_u64().to_string()),
                revision,
                tick: tick.map(|value| value.to_string()),
                kind: RoutineDiagnosticKind::Quarantined,
                error: "three consecutive routine failures; builtin fallback active".to_owned(),
                instructions,
                elapsed_micros,
            });
        }
        RoutineProviderError::new(message)
    }

    fn push_diagnostic(&mut self, diagnostic: RoutineDiagnostic) {
        while self.diagnostics.len() >= MAX_DIAGNOSTICS {
            self.diagnostics.pop_front();
        }
        self.diagnostics.push_back(diagnostic);
    }

    fn invoked(
        &mut self,
        key: RuntimeKey,
        projection: &ProjectedContext,
        state: &JsonValue,
        call_limit: usize,
    ) -> Result<(Invocation, JsonValue), (RoutineDiagnosticKind, String, usize, u64)> {
        let invocation = {
            let Some(instance) = self.instances.get_mut(&key) else {
                return Err((
                    RoutineDiagnosticKind::Execution,
                    "routine instance disappeared".to_owned(),
                    0,
                    0,
                ));
            };
            if instance.quarantined {
                return Err((
                    RoutineDiagnosticKind::Quarantined,
                    "routine is quarantined".to_owned(),
                    0,
                    0,
                ));
            }
            instance
                .program
                .invoke(&projection.value, state, call_limit)
        };
        match invocation {
            Ok(invocation) => {
                let state = self
                    .instances
                    .get(&key)
                    .map_or(JsonValue::Null, |instance| instance.state.clone());
                self.add_metrics(key, invocation.instructions, invocation.elapsed_micros);
                Ok((invocation, state))
            }
            Err(failure) => {
                self.add_metrics(key, failure.instructions, failure.elapsed_micros);
                let kind = if failure.message.contains("instruction budget") {
                    RoutineDiagnosticKind::InstructionBudget
                } else {
                    RoutineDiagnosticKind::Execution
                };
                Err((
                    kind,
                    failure.message,
                    failure.instructions,
                    failure.elapsed_micros,
                ))
            }
        }
    }

    fn commit_state(&mut self, key: RuntimeKey, state: Option<JsonValue>) {
        if let Some(instance) = self.instances.get_mut(&key) {
            if let Some(state) = state {
                instance.state = state;
            }
            instance.consecutive_errors = 0;
        }
    }

    fn sync_monster_route(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<(), RoutineProviderError> {
        let key = RuntimeKey {
            actor: context.actor(),
            kind: RoutineKind::Behavior,
        };
        let Some(definition_id) = context.monster_definition_id() else {
            self.retire_monster_actor(context.actor());
            return Ok(());
        };
        if let Some(existing) = self.instances.get(&key)
            && (existing.routed_definition_id.is_none()
                || existing.routed_definition_id.as_deref() == Some(definition_id)
                    && self.active.as_ref().is_some_and(|active| {
                        active.monster_routines_by_definition.get(definition_id)
                            == Some(&existing.routine_id)
                    }))
        {
            return Ok(());
        }
        let Some((routine_id, routine)) = self.active.as_ref().and_then(|active| {
            let routine_id = active.monster_routines_by_definition.get(definition_id)?;
            let routine = active.routines.get(routine_id)?;
            Some((routine_id.clone(), routine))
        }) else {
            self.retire_monster_actor(context.actor());
            return Ok(());
        };
        if routine.kind != RoutineKind::Behavior {
            return Err(RoutineProviderError::new(
                "monster definition route did not resolve to behavior routine",
            ));
        }
        if !self.instances.contains_key(&key) && self.instances.len() >= MAX_RUNTIME_INSTANCES {
            return Ok(());
        }
        let mut instance = RuntimeInstance::new(routine)
            .map_err(|error| RoutineProviderError::new(error.to_string()))?;
        instance.routed_definition_id = Some(definition_id.to_owned());
        instance.source_revision = self
            .active
            .as_ref()
            .map_or_else(String::new, |revision| revision.revision.clone());
        debug_assert_eq!(instance.routine_id, routine_id);
        self.instances.insert(key, instance);
        Ok(())
    }

    fn sync_npc_route(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<(), RoutineProviderError> {
        let key = RuntimeKey {
            actor: context.actor(),
            kind: RoutineKind::Behavior,
        };
        let Some(route_identity) = individual_identity(context) else {
            if self
                .instances
                .get(&key)
                .is_some_and(|instance| instance.routed_npc_identity.is_some())
            {
                self.instances.remove(&key);
            }
            self.individual_fallbacks.remove(&key);
            self.individual_personality_overrides
                .remove(&context.actor());
            let growth_key = RuntimeKey {
                actor: context.actor(),
                kind: RoutineKind::Growth,
            };
            if self
                .instances
                .get(&growth_key)
                .is_some_and(|instance| instance.routed_npc_identity.is_some())
            {
                self.instances.remove(&growth_key);
            }
            self.individual_growth_fallbacks.remove(&growth_key);
            return Ok(());
        };
        let growth_key = RuntimeKey {
            actor: context.actor(),
            kind: RoutineKind::Growth,
        };
        let behavior_ready = self
            .instances
            .get(&key)
            .is_some_and(|instance| instance.routed_npc_identity.as_ref() == Some(&route_identity));
        if self
            .instances
            .get(&key)
            .is_some_and(|instance| instance.routed_npc_identity.is_none())
        {
            return Ok(());
        }
        let growth_ready =
            self.instances.get(&growth_key).is_some_and(|instance| {
                instance.routed_npc_identity.as_ref() == Some(&route_identity)
            }) || self.individual_growth_fallbacks.get(&growth_key) == Some(&route_identity);
        if behavior_ready && growth_ready {
            return Ok(());
        }
        if !behavior_ready && self.instances.contains_key(&key) {
            self.instances.remove(&key);
            self.individual_personality_overrides
                .remove(&context.actor());
        }
        if self
            .instances
            .get(&growth_key)
            .is_some_and(|instance| instance.routed_npc_identity.as_ref() != Some(&route_identity))
        {
            self.instances.remove(&growth_key);
        }
        if self.individual_growth_fallbacks.get(&growth_key) != Some(&route_identity) {
            self.individual_growth_fallbacks.remove(&growth_key);
        }
        if self.individual_fallbacks.get(&key) == Some(&route_identity) {
            return Ok(());
        }
        self.individual_fallbacks.remove(&key);
        let missing_instances = usize::from(!self.instances.contains_key(&key))
            + usize::from(!self.instances.contains_key(&growth_key));
        if self.instances.len().saturating_add(missing_instances) > MAX_RUNTIME_INSTANCES {
            return Ok(());
        }
        let Some(active) = self.active.as_ref() else {
            return Ok(());
        };
        let active_revision = active.revision.clone();
        match prepare_individual(&self.root, active, route_identity.clone()) {
            Ok(prepared) => {
                let PreparedIndividual {
                    instance,
                    growth_instance,
                    growth_error,
                    personality_override,
                } = prepared;
                let source_revision = instance.source_revision.clone();
                if !behavior_ready {
                    self.instances.insert(key, instance);
                    self.individual_fallbacks.remove(&key);
                    if let Some(personality_override) = personality_override {
                        self.individual_personality_overrides
                            .insert(context.actor(), personality_override);
                    } else {
                        self.individual_personality_overrides
                            .remove(&context.actor());
                    }
                }
                if let Some(growth_instance) = growth_instance {
                    self.instances.insert(growth_key, growth_instance);
                    self.individual_growth_fallbacks.remove(&growth_key);
                } else if self.instances.get(&growth_key).is_none_or(|active| {
                    active.routed_npc_identity.as_ref() != Some(&route_identity)
                }) {
                    self.individual_growth_fallbacks
                        .insert(growth_key, route_identity.clone());
                }
                if let Some(error) = growth_error {
                    self.push_diagnostic(RoutineDiagnostic {
                        routine_id: "npc.individual.growth".to_owned(),
                        actor_id: Some(context.actor().as_u64().to_string()),
                        revision: source_revision,
                        tick: Some(context.tick().to_string()),
                        kind: RoutineDiagnosticKind::Execution,
                        error: format!(
                            "growth routine unavailable; behavior remains active: {error}"
                        ),
                        instructions: 0,
                        elapsed_micros: 0,
                    });
                }
                Ok(())
            }
            Err(error) => {
                self.individual_fallbacks.insert(key, route_identity);
                if !behavior_ready {
                    self.individual_personality_overrides
                        .remove(&context.actor());
                }
                if !self.instances.contains_key(&growth_key) {
                    self.individual_growth_fallbacks
                        .insert(growth_key, self.individual_fallbacks[&key].clone());
                }
                let source_revision = error
                    .source_revision
                    .unwrap_or_else(|| active_revision.clone());
                self.push_diagnostic(RoutineDiagnostic {
                    routine_id: "npc.individual".to_owned(),
                    actor_id: Some(context.actor().as_u64().to_string()),
                    revision: source_revision.clone(),
                    tick: Some(context.tick().to_string()),
                    kind: RoutineDiagnosticKind::Execution,
                    error: format!(
                        "source revision {source_revision} failed; individual behavior unavailable; builtin fallback: {}",
                        error.message
                    ),
                    instructions: 0,
                    elapsed_micros: 0,
                });
                Ok(())
            }
        }
    }

    fn sync_npc_growth_route(
        &mut self,
        context: &GrowthContext,
    ) -> Result<(), RoutineProviderError> {
        let key = RuntimeKey {
            actor: context.actor(),
            kind: RoutineKind::Growth,
        };
        let Some(identity) = individual_growth_identity(context) else {
            return Ok(());
        };
        if self
            .instances
            .get(&key)
            .is_some_and(|instance| instance.routed_npc_identity.as_ref() == Some(&identity))
            || self.individual_growth_fallbacks.get(&key) == Some(&identity)
        {
            return Ok(());
        }
        if self.instances.get(&key).is_some_and(|instance| {
            instance.routed_npc_identity.is_some()
                && instance.routed_npc_identity.as_ref() != Some(&identity)
        }) {
            self.instances.remove(&key);
        }
        self.individual_growth_fallbacks.remove(&key);
        if self.instances.len() >= MAX_RUNTIME_INSTANCES {
            self.individual_growth_fallbacks.insert(key, identity);
            return Ok(());
        }
        let Some(active) = self.active.clone() else {
            return Ok(());
        };
        match prepare_individual_growth(&self.root, &active, identity.clone()) {
            Ok(instance) => {
                self.instances.insert(key, instance);
                self.individual_growth_fallbacks.remove(&key);
            }
            Err(error) => {
                self.individual_growth_fallbacks.insert(key, identity);
                self.push_diagnostic(RoutineDiagnostic {
                    routine_id: "npc.individual.growth".to_owned(),
                    actor_id: Some(context.actor().as_u64().to_string()),
                    revision: active.revision,
                    tick: Some(context.tick().to_string()),
                    kind: RoutineDiagnosticKind::Execution,
                    error: format!("individual growth unavailable; points retained: {error}"),
                    instructions: 0,
                    elapsed_micros: 0,
                });
            }
        }
        Ok(())
    }
}

fn individual_identity(context: &BehaviorContext<'_>) -> Option<IndividualNpcIdentity> {
    let identity = context.character_identity()?;
    let template_role = match (identity.class_id(), context.role()) {
        ("guardian", NpcRole::Tank) => "tank",
        ("striker", NpcRole::Melee) => "melee",
        ("mage", NpcRole::Mage) => "mage",
        _ => return None,
    };
    Some(IndividualNpcIdentity {
        campaign_id: identity.campaign_id().as_str().to_owned(),
        character_id: identity.character_id().as_u64().to_string(),
        class_id: identity.class_id().to_owned(),
        personality_profile_id: identity.personality_profile_id().to_owned(),
        template_role,
    })
}

fn individual_growth_identity(context: &GrowthContext) -> Option<IndividualNpcIdentity> {
    if context.role() == ProgressionRole::Player {
        return None;
    }
    let identity = context.character_identity()?;
    let template_role = match (identity.class_id(), context.role()) {
        ("guardian", ProgressionRole::Tank) => "tank",
        ("striker", ProgressionRole::Melee) => "melee",
        ("mage", ProgressionRole::Mage) => "mage",
        _ => return None,
    };
    Some(IndividualNpcIdentity {
        campaign_id: identity.campaign_id().as_str().to_owned(),
        character_id: identity.character_id().as_u64().to_string(),
        class_id: identity.class_id().to_owned(),
        personality_profile_id: identity.personality_profile_id().to_owned(),
        template_role,
    })
}

fn prepare_individual(
    root: &Path,
    revision: &LoadedRevision,
    identity: IndividualNpcIdentity,
) -> Result<PreparedIndividual, IndividualPrepareError> {
    let personal_root = ensure_individual_files(root, &identity)?;
    let profile_path = resolve_file(&personal_root, Path::new("profile.toml"))?;
    let profile_bytes = read_bounded(&profile_path, MAX_PERSONAL_PROFILE_BYTES)?;
    let profile_text = std::str::from_utf8(&profile_bytes)
        .map_err(|_| ManagerError::Manifest("personal profile must be UTF-8".to_owned()))?;
    let profile: PersonalProfile = toml::from_str(profile_text)
        .map_err(|error| ManagerError::Manifest(format!("personal profile: {error}")))?;
    if profile.schema_version != 1
        || profile.campaign_id.as_deref() != Some(identity.campaign_id.as_str())
        || profile.character_id.as_deref() != Some(identity.character_id.as_str())
        || profile.class_id != identity.class_id
        || profile.personality_profile_id != identity.personality_profile_id
        || profile.behavior_modules.len() > MAX_PERSONAL_MODULES
    {
        return Err(ManagerError::Manifest(
            "personal profile identity or schema does not match its core character".to_owned(),
        )
        .into());
    }
    let personality_override = profile
        .personality_override
        .as_ref()
        .map(PersonalPersonalityOverride::to_core)
        .transpose()?
        .flatten();
    validate_path_text(&profile.behavior_path)?;
    let mut seen_modules = BTreeSet::new();
    let mut modules = Vec::with_capacity(profile.behavior_modules.len());
    for module_id in &profile.behavior_modules {
        if !valid_routine_id(module_id) || !seen_modules.insert(module_id.as_str()) {
            return Err(ManagerError::Manifest(
                "personal profile has an invalid or duplicate common module".to_owned(),
            )
            .into());
        }
        let source = revision
            .modules
            .get(module_id)
            .ok_or_else(|| ManagerError::UnknownRoutine(module_id.clone()))?;
        modules.push(LoadedModule {
            id: module_id.clone(),
            source: source.clone(),
        });
    }
    let behavior_path = resolve_file(&personal_root, Path::new(&profile.behavior_path))?;
    let behavior_source = read_utf8_source(&behavior_path)?;
    let behavior = LoadedRoutine {
        id: format!(
            "npc.individual.{}.{}",
            identity.campaign_id, identity.character_id
        ),
        kind: RoutineKind::Behavior,
        source: behavior_source.clone(),
        modules: modules.clone(),
    };
    let mut hasher = Sha256::new();
    hasher.update(b"healer-duty-individual-routine-v1\0");
    hasher.update(revision.revision.as_bytes());
    hasher.update(identity.campaign_id.as_bytes());
    hasher.update(identity.character_id.as_bytes());
    hasher.update(&profile_bytes);
    hasher.update(behavior_source.as_bytes());
    for module in &modules {
        hasher.update(module.id.as_bytes());
        hasher.update(module.source.as_bytes());
    }
    let source_revision = format!("{:x}", hasher.finalize());
    let mut program = LuaProgram::compile(&behavior).map_err(|error| {
        IndividualPrepareError::with_source_revision(source_revision.clone(), error)
    })?;
    program.validate_entrypoints().map_err(|error| {
        IndividualPrepareError::with_source_revision(source_revision.clone(), error)
    })?;
    let (growth_instance, growth_error) = match prepare_individual_growth_from_profile(
        &personal_root,
        revision,
        &profile_bytes,
        &profile,
        identity.clone(),
    ) {
        Ok(instance) => (Some(instance), None),
        Err(error) => (None, Some(error.to_string())),
    };
    Ok(PreparedIndividual {
        instance: RuntimeInstance {
            routine_id: behavior.id,
            routed_definition_id: None,
            routed_npc_identity: Some(identity),
            source_revision,
            program,
            state: JsonValue::Null,
            consecutive_errors: 0,
            quarantined: false,
        },
        growth_instance,
        growth_error,
        personality_override,
    })
}

fn prepare_individual_growth(
    root: &Path,
    revision: &LoadedRevision,
    identity: IndividualNpcIdentity,
) -> Result<RuntimeInstance, ManagerError> {
    let personal_root = ensure_individual_files(root, &identity)?;
    let profile_path = resolve_file(&personal_root, Path::new("profile.toml"))?;
    let profile_bytes = read_bounded(&profile_path, MAX_PERSONAL_PROFILE_BYTES)?;
    let profile_text = std::str::from_utf8(&profile_bytes)
        .map_err(|_| ManagerError::Manifest("personal profile must be UTF-8".to_owned()))?;
    let profile: PersonalProfile = toml::from_str(profile_text)
        .map_err(|error| ManagerError::Manifest(format!("personal profile: {error}")))?;
    if profile.schema_version != 1
        || profile.campaign_id.as_deref() != Some(identity.campaign_id.as_str())
        || profile.character_id.as_deref() != Some(identity.character_id.as_str())
        || profile.class_id != identity.class_id
        || profile.personality_profile_id != identity.personality_profile_id
    {
        return Err(ManagerError::Manifest(
            "personal profile identity or schema does not match its core character".to_owned(),
        ));
    }
    prepare_individual_growth_from_profile(
        &personal_root,
        revision,
        &profile_bytes,
        &profile,
        identity,
    )
}

fn prepare_individual_growth_from_profile(
    personal_root: &Path,
    revision: &LoadedRevision,
    profile_bytes: &[u8],
    profile: &PersonalProfile,
    identity: IndividualNpcIdentity,
) -> Result<RuntimeInstance, ManagerError> {
    validate_path_text(&profile.growth_path)?;
    let growth_path = resolve_file(personal_root, Path::new(&profile.growth_path))?;
    let growth_source = read_utf8_source(&growth_path)?;
    let routine_id = format!(
        "npc.individual.{}.{}.growth",
        identity.campaign_id, identity.character_id
    );
    let growth = LoadedRoutine {
        id: routine_id,
        kind: RoutineKind::Growth,
        source: growth_source.clone(),
        modules: Vec::new(),
    };
    let mut instance = RuntimeInstance::new(&growth)?;
    let mut hasher = Sha256::new();
    hasher.update(b"healer-duty-individual-growth-v1\\0");
    hasher.update(revision.revision.as_bytes());
    hasher.update(identity.campaign_id.as_bytes());
    hasher.update(identity.character_id.as_bytes());
    hasher.update(profile_bytes);
    hasher.update(growth_source.as_bytes());
    instance.source_revision = format!("{:x}", hasher.finalize());
    instance.routed_npc_identity = Some(identity);
    Ok(instance)
}

fn ensure_individual_files(
    root: &Path,
    identity: &IndividualNpcIdentity,
) -> Result<PathBuf, ManagerError> {
    let personal_relative = PathBuf::from("npcs")
        .join(&identity.campaign_id)
        .join(&identity.character_id);
    validate_relative_path(&personal_relative)?;
    match resolve_directory(root, &personal_relative, false) {
        Ok(path) => return Ok(path),
        Err(ManagerError::UnsafePath(message)) if message == "directory is missing" => {}
        Err(error) => return Err(error),
    }

    let template_relative = PathBuf::from("npc_templates").join(identity.template_role);
    let template_root = resolve_directory(root, &template_relative, false)?;
    let template_profile_path = resolve_file(&template_root, Path::new("profile.toml"))?;
    let template_profile_bytes = read_bounded(&template_profile_path, MAX_PERSONAL_PROFILE_BYTES)?;
    let template_profile_text = std::str::from_utf8(&template_profile_bytes)
        .map_err(|_| ManagerError::Manifest("NPC template profile must be UTF-8".to_owned()))?;
    let template_profile: PersonalProfile = toml::from_str(template_profile_text)
        .map_err(|error| ManagerError::Manifest(format!("NPC template profile: {error}")))?;
    if template_profile.schema_version != 1
        || template_profile.campaign_id.is_some()
        || template_profile.character_id.is_some()
        || template_profile.class_id != identity.class_id
        || template_profile.personality_profile_id != identity.personality_profile_id
        || template_profile.behavior_modules.len() > MAX_PERSONAL_MODULES
    {
        return Err(ManagerError::Manifest(
            "NPC template does not match the core class/personality".to_owned(),
        ));
    }
    template_profile
        .personality_override
        .as_ref()
        .map(PersonalPersonalityOverride::to_core)
        .transpose()?;
    validate_path_text(&template_profile.behavior_path)?;
    validate_path_text(&template_profile.growth_path)?;
    let mut seen_modules = BTreeSet::new();
    for module_id in &template_profile.behavior_modules {
        if !valid_routine_id(module_id) || !seen_modules.insert(module_id.as_str()) {
            return Err(ManagerError::Manifest(
                "NPC template has an invalid or duplicate common module".to_owned(),
            ));
        }
    }
    let mut files = BTreeMap::new();
    for name in ["SOUL.md", "MEMORY.md"] {
        let source = resolve_file(&template_root, Path::new(name))?;
        files.insert(
            name.to_owned(),
            read_bounded(&source, MAX_SOURCE_FILE_BYTES)?,
        );
    }
    for path in [
        template_profile.behavior_path.as_str(),
        template_profile.growth_path.as_str(),
    ] {
        let source = resolve_file(&template_root, Path::new(path))?;
        files.insert(
            path.to_owned(),
            read_bounded(&source, MAX_SOURCE_FILE_BYTES)?,
        );
    }
    let stored_profile = StoredPersonalProfile {
        schema_version: 1,
        campaign_id: &identity.campaign_id,
        character_id: &identity.character_id,
        class_id: &identity.class_id,
        personality_profile_id: &identity.personality_profile_id,
        behavior_path: &template_profile.behavior_path,
        growth_path: &template_profile.growth_path,
        behavior_modules: &template_profile.behavior_modules,
        personality_override: template_profile.personality_override.as_ref(),
    };
    let profile_text = toml::to_string(&stored_profile)
        .map_err(|error| ManagerError::Manifest(format!("personal profile: {error}")))?;

    let personal_parent_relative = personal_relative.parent().ok_or_else(|| {
        ManagerError::UnsafePath("personal routine path has no parent".to_owned())
    })?;
    let personal_parent = resolve_directory(root, personal_parent_relative, true)?;
    let stage_id = NEXT_PERSONAL_STAGE.fetch_add(1, Ordering::Relaxed);
    let stage_name = format!(
        ".{}.stage-{}-{}",
        identity.character_id,
        std::process::id(),
        stage_id
    );
    let stage_dir = personal_parent.join(stage_name);
    fs::create_dir(&stage_dir).map_err(|_| {
        ManagerError::UnsafePath("cannot create personal routine staging".to_owned())
    })?;
    let populate = (|| {
        for (relative, bytes) in &files {
            let relative = Path::new(relative);
            validate_path_text(relative.to_str().unwrap_or_default())?;
            let parent = relative.parent().unwrap_or_else(|| Path::new(""));
            if !parent.as_os_str().is_empty() {
                resolve_directory(&stage_dir, parent, true)?;
            }
            let path = stage_dir.join(relative);
            fs::write(path, bytes).map_err(|_| {
                ManagerError::UnsafePath("cannot copy NPC template file".to_owned())
            })?;
        }
        fs::write(stage_dir.join("profile.toml"), profile_text.as_bytes())
            .map_err(|_| ManagerError::UnsafePath("cannot write personal profile".to_owned()))?;
        Ok::<(), ManagerError>(())
    })();
    if let Err(error) = populate {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(error);
    }
    let personal_path = resolve_directory(root, &personal_parent_relative.join(""), false)?
        .join(identity.character_id.as_str());
    match fs::rename(&stage_dir, &personal_path) {
        Ok(()) => {}
        Err(_) => {
            let _ = fs::remove_dir_all(&stage_dir);
            let existing = resolve_directory(root, &personal_relative, false)?;
            return Ok(existing);
        }
    }
    resolve_directory(root, &personal_relative, false)
}

fn resolve_directory(root: &Path, relative: &Path, create: bool) -> Result<PathBuf, ManagerError> {
    validate_relative_path(relative)?;
    let canonical_root = fs::canonicalize(root)
        .map_err(|_| ManagerError::InvalidRoot("routine root cannot be resolved".to_owned()))?;
    let mut current = canonical_root.clone();
    for component in relative.components() {
        let Component::Normal(part) = component else {
            return Err(ManagerError::UnsafePath(
                "non-normal directory component".to_owned(),
            ));
        };
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if is_reparse_or_symlink(&metadata) || !metadata.is_dir() {
                    return Err(ManagerError::UnsafePath(
                        "personal routine directory is not a regular directory".to_owned(),
                    ));
                }
            }
            Err(_) if create => fs::create_dir(&current).map_err(|_| {
                ManagerError::UnsafePath("cannot create personal routine directory".to_owned())
            })?,
            Err(_) => {
                return Err(ManagerError::UnsafePath("directory is missing".to_owned()));
            }
        }
    }
    let canonical = fs::canonicalize(&current)
        .map_err(|_| ManagerError::UnsafePath("directory cannot be resolved".to_owned()))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(ManagerError::UnsafePath(
            "directory is outside the routine root".to_owned(),
        ));
    }
    Ok(canonical)
}

fn validate_relative_path(path: &Path) -> Result<(), ManagerError> {
    let text = path
        .to_str()
        .ok_or_else(|| ManagerError::UnsafePath("path is not valid UTF-8".to_owned()))?;
    validate_path_text(text)
}

fn valid_routine_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn is_reparse_or_symlink(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

impl RoutineProvider for RoutineManager {
    fn npc_personality_overrides(&self, actor: EntityId) -> Option<NpcPersonalityOverrides> {
        self.individual_personality_override(actor)
    }

    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.sync_npc_route(context)?;
        self.sync_monster_route(context)?;
        let key = RuntimeKey {
            actor: context.actor(),
            kind: RoutineKind::Behavior,
        };
        let Some(instance) = self.instances.get(&key) else {
            return self.builtin.decide_behavior(context);
        };
        if instance.quarantined {
            return self.builtin.decide_behavior(context);
        }
        let tick = context.tick();
        let remaining = self.begin_tick(tick);
        if remaining == 0 {
            let error = self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::InstructionBudget,
                "per-tick Lua instruction budget exhausted".to_owned(),
                0,
                0,
            );
            return Err(error);
        }
        let projection_started = Instant::now();
        let projected_result = projection::behavior(context);
        self.add_projection_metrics(projection_started.elapsed().as_micros() as u64);
        let projected = projected_result.map_err(|message| {
            self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::Decode,
                message,
                0,
                0,
            )
        })?;
        let state = self
            .instances
            .get(&key)
            .map_or(JsonValue::Null, |instance| instance.state.clone());
        let call_limit = remaining.min(MAX_CALL_INSTRUCTIONS);
        let (invocation, _) = self.invoked(key, &projected, &state, call_limit).map_err(
            |(kind, message, instructions, elapsed)| {
                self.record_failure(key, Some(tick), kind, message, instructions, elapsed)
            },
        )?;
        let (decision, next_state) = decode_behavior(invocation.output, &projected.candidates)
            .map_err(|message| {
                self.record_failure(
                    key,
                    Some(tick),
                    RoutineDiagnosticKind::Decode,
                    message,
                    invocation.instructions,
                    invocation.elapsed_micros,
                )
            })?;
        if let Err(message) = validate_optional_state(&next_state) {
            let error = self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::Decode,
                message,
                invocation.instructions,
                invocation.elapsed_micros,
            );
            return Err(error);
        }
        self.commit_state(key, next_state);
        Ok(decision)
    }

    fn decide_player_behavior(
        &mut self,
        context: &PlayerBehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        let key = RuntimeKey {
            actor: context.actor(),
            kind: RoutineKind::Behavior,
        };
        if !self.player_slot_assignments.contains_key(&context.actor()) {
            return Ok(BehaviorDecision::default());
        }
        let Some(instance) = self.instances.get(&key) else {
            return Err(RoutineProviderError::new(
                "selected player slot is not active",
            ));
        };
        if instance.quarantined {
            return Err(RoutineProviderError::new(
                "selected player slot is quarantined",
            ));
        }
        let tick = context.tick();
        let remaining = self.begin_tick(tick);
        if remaining == 0 {
            return Err(self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::InstructionBudget,
                "per-tick Lua instruction budget exhausted".to_owned(),
                0,
                0,
            ));
        }
        let projection_started = Instant::now();
        let projected_result = projection::player_behavior(context);
        self.add_projection_metrics(projection_started.elapsed().as_micros() as u64);
        let projected = projected_result.map_err(|message| {
            self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::Decode,
                message,
                0,
                0,
            )
        })?;
        let state = self
            .instances
            .get(&key)
            .map_or(JsonValue::Null, |instance| instance.state.clone());
        let call_limit = remaining.min(MAX_CALL_INSTRUCTIONS);
        let (invocation, _) = self.invoked(key, &projected, &state, call_limit).map_err(
            |(kind, message, instructions, elapsed)| {
                self.record_failure(key, Some(tick), kind, message, instructions, elapsed)
            },
        )?;
        let (decision, next_state) = decode_behavior(invocation.output, &projected.candidates)
            .map_err(|message| {
                self.record_failure(
                    key,
                    Some(tick),
                    RoutineDiagnosticKind::Decode,
                    message,
                    invocation.instructions,
                    invocation.elapsed_micros,
                )
            })?;
        if let Err(message) = validate_optional_state(&next_state) {
            return Err(self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::Decode,
                message,
                invocation.instructions,
                invocation.elapsed_micros,
            ));
        }
        self.commit_state(key, next_state);
        Ok(decision)
    }

    fn decide_growth(
        &mut self,
        context: &GrowthContext,
    ) -> Result<GrowthDecision, RoutineProviderError> {
        self.sync_npc_growth_route(context)?;
        let key = RuntimeKey {
            actor: context.actor(),
            kind: RoutineKind::Growth,
        };
        let Some(instance) = self.instances.get(&key) else {
            return Ok(GrowthDecision::Wait);
        };
        if instance.quarantined {
            return Ok(GrowthDecision::Wait);
        }
        let tick = context.tick();
        let remaining = self.begin_tick(tick);
        if remaining == 0 {
            return Err(self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::InstructionBudget,
                "per-tick Lua instruction budget exhausted".to_owned(),
                0,
                0,
            ));
        }
        let projection_started = Instant::now();
        let projected_result = projection::growth(context);
        self.add_projection_metrics(projection_started.elapsed().as_micros() as u64);
        let projected = projected_result.map_err(|message| {
            self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::Decode,
                message,
                0,
                0,
            )
        })?;
        let state = self
            .instances
            .get(&key)
            .map_or(JsonValue::Null, |instance| instance.state.clone());
        let (invocation, _) = self
            .invoked(
                key,
                &ProjectedContext {
                    value: projected,
                    candidates: BTreeMap::new(),
                },
                &state,
                remaining.min(MAX_CALL_INSTRUCTIONS),
            )
            .map_err(|(kind, message, instructions, elapsed)| {
                self.record_failure(key, Some(tick), kind, message, instructions, elapsed)
            })?;
        let (decision, next_state) = decode_growth(invocation.output).map_err(|message| {
            self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::Decode,
                message,
                invocation.instructions,
                invocation.elapsed_micros,
            )
        })?;
        if let Err(message) = validate_optional_state(&next_state) {
            return Err(self.record_failure(
                key,
                None,
                RoutineDiagnosticKind::Decode,
                message,
                invocation.instructions,
                invocation.elapsed_micros,
            ));
        }
        self.commit_state(key, next_state);
        Ok(decision)
    }

    fn decide_party(
        &mut self,
        context: &PartyContext,
    ) -> Result<PartyDecision, RoutineProviderError> {
        let key = RuntimeKey {
            actor: context.actor(),
            kind: RoutineKind::Party,
        };
        let Some(instance) = self.instances.get(&key) else {
            return self.builtin.decide_party(context);
        };
        if instance.quarantined {
            return self.builtin.decide_party(context);
        }
        self.metrics.party_candidate_rows = self.metrics.party_candidate_rows.saturating_add(1);
        self.metrics.last_tick_party_candidate_rows = self
            .metrics
            .last_tick_party_candidate_rows
            .saturating_add(1);
        self.metrics.party_candidates = self
            .metrics
            .party_candidates
            .saturating_add(context.candidates().len() as u64);
        self.metrics.last_tick_party_candidates = self
            .metrics
            .last_tick_party_candidates
            .saturating_add(context.candidates().len() as u64);
        let tick = context.tick();
        let remaining = self.begin_tick(tick);
        if remaining == 0 {
            let error = self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::InstructionBudget,
                "per-tick Lua instruction budget exhausted".to_owned(),
                0,
                0,
            );
            return Err(error);
        }
        let projection_started = Instant::now();
        let projected_result = projection::party(context);
        self.add_projection_metrics(projection_started.elapsed().as_micros() as u64);
        let projected = projected_result.map_err(|message| {
            self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::Decode,
                message,
                0,
                0,
            )
        })?;
        let state = self
            .instances
            .get(&key)
            .map_or(JsonValue::Null, |instance| instance.state.clone());
        let (invocation, _) = self
            .invoked(
                key,
                &projected,
                &state,
                remaining.min(MAX_CALL_INSTRUCTIONS),
            )
            .map_err(|(kind, message, instructions, elapsed)| {
                self.record_failure(key, Some(tick), kind, message, instructions, elapsed)
            })?;
        let (decision, next_state) = decode_party(invocation.output, &projected.candidates)
            .map_err(|message| {
                self.record_failure(
                    key,
                    Some(tick),
                    RoutineDiagnosticKind::Decode,
                    message,
                    invocation.instructions,
                    invocation.elapsed_micros,
                )
            })?;
        if let Err(message) = validate_optional_state(&next_state) {
            return Err(self.record_failure(
                key,
                Some(tick),
                RoutineDiagnosticKind::Decode,
                message,
                invocation.instructions,
                invocation.elapsed_micros,
            ));
        }
        self.commit_state(key, next_state);
        self.metrics.party_calls = self.metrics.party_calls.saturating_add(1);
        Ok(decision)
    }
}

fn validate_candidate(candidate: &LoadedRevision) -> Result<(), ManagerError> {
    if !candidate.ordered_modules.is_empty() {
        let routine = LoadedRoutine {
            id: "module-validation".to_owned(),
            kind: RoutineKind::Behavior,
            source: "return { decide = function(ctx) return {} end }".to_owned(),
            modules: candidate.ordered_modules.clone(),
        };
        let mut program = LuaProgram::compile(&routine)?;
        program.validate_entrypoints()?;
    }
    for routine in candidate.routines.values() {
        let mut program = LuaProgram::compile(routine)?;
        program.validate_entrypoints()?;
    }
    Ok(())
}

fn validation_from(candidate: &LoadedRevision) -> RoutineValidation {
    RoutineValidation {
        source_revision: candidate.revision.clone(),
        routine_count: candidate.routines.len(),
        common_module_count: candidate.module_count,
        source_bytes: candidate.total_source_bytes,
    }
}

fn validate_optional_state(state: &Option<JsonValue>) -> Result<(), String> {
    if let Some(state) = state {
        validate_state(state)?;
    }
    Ok(())
}

fn decode_behavior(
    output: JsonValue,
    candidates: &BTreeMap<String, RoutineCandidateId>,
) -> Result<(BehaviorDecision, Option<JsonValue>), String> {
    let wrapper = output_object(output, &["decision", "state"])?;
    let next_state = optional_state(&wrapper)?;
    let decision = wrapper
        .get("decision")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    let mut object = expect_object(decision, &["target_id", "combat", "movement", "reason"])?;
    let mut result = BehaviorDecision::default();
    if let Some(target_id) = optional_string(&object, "target_id")? {
        result = result.with_target(parse_entity_id(target_id)?);
    }
    if let Some(combat) = object.remove("combat") {
        result = result.with_combat(decode_combat(combat)?);
    }
    if let Some(movement) = object.remove("movement") {
        result = result.with_movement(decode_movement(movement, candidates)?);
    }
    if let Some(reason) = optional_string(&object, "reason")? {
        if reason.len() > 160 {
            return Err("behavior reason exceeds 160 UTF-8 bytes".to_owned());
        }
        result = result.with_reason(reason);
    }
    Ok((result, next_state))
}

fn decode_combat(value: JsonValue) -> Result<BehaviorCombatRequest, String> {
    let object = into_object(value)?;
    let kind = required_string(&object, "kind")?;
    match kind {
        "normal_attack" => {
            exact_fields(&object, &["kind", "target_id"])?;
            let target = parse_entity_id(required_string(&object, "target_id")?)?;
            Ok(BehaviorCombatRequest::NormalAttack { target })
        }
        "stop_normal_attack" => {
            exact_fields(&object, &["kind"])?;
            Ok(BehaviorCombatRequest::StopNormalAttack)
        }
        "use_skill" => {
            if object
                .keys()
                .any(|key| !["kind", "skill_id", "target_id", "rank"].contains(&key.as_str()))
                || ["kind", "skill_id", "target_id"]
                    .iter()
                    .any(|field| !object.contains_key(*field))
            {
                return Err("decision fields do not match the declared request kind".to_owned());
            }
            let skill_id = bounded_identifier(required_string(&object, "skill_id")?)?;
            let target = parse_entity_id(required_string(&object, "target_id")?)?;
            match object.get("rank") {
                Some(value) => {
                    let rank = value
                        .as_u64()
                        .and_then(|value| u8::try_from(value).ok())
                        .filter(|rank| (1..=20).contains(rank))
                        .ok_or_else(|| "skill rank must be an integer from 1 to 20".to_owned())?;
                    Ok(BehaviorCombatRequest::UseSkillAtRank {
                        skill_id,
                        target,
                        rank,
                    })
                }
                None => Ok(BehaviorCombatRequest::UseSkill { skill_id, target }),
            }
        }
        "use_skill_at_ground" => {
            if object
                .keys()
                .any(|key| !["kind", "skill_id", "position", "rank"].contains(&key.as_str()))
                || !["kind", "skill_id", "position"]
                    .iter()
                    .all(|field| object.contains_key(*field))
            {
                return Err("decision fields do not match the declared request kind".to_owned());
            }
            let skill_id = bounded_identifier(required_string(&object, "skill_id")?)?;
            let position = into_object(
                object
                    .get("position")
                    .cloned()
                    .ok_or_else(|| "missing ground position".to_owned())?,
            )?;
            exact_fields(&position, &["x", "y", "z"])?;
            let coordinate = |axis: &str| {
                position
                    .get(axis)
                    .and_then(JsonValue::as_f64)
                    .map(|value| value as f32)
                    .ok_or_else(|| format!("ground position {axis} must be a finite number"))
            };
            let position =
                WorldPosition::try_new(coordinate("x")?, coordinate("y")?, coordinate("z")?)
                    .map_err(|_| "ground position coordinates must be finite".to_owned())?;
            let rank = object
                .get("rank")
                .map(|value| {
                    value
                        .as_u64()
                        .and_then(|value| u8::try_from(value).ok())
                        .filter(|rank| (1..=20).contains(rank))
                        .ok_or_else(|| "skill rank must be an integer from 1 to 20".to_owned())
                })
                .transpose()?;
            Ok(BehaviorCombatRequest::UseSkillAtGround {
                skill_id,
                position,
                rank,
            })
        }
        "warp_portal" => {
            exact_fields(&object, &["kind", "rank", "destination", "position"])?;
            let skill_rank = object
                .get("rank")
                .and_then(JsonValue::as_u64)
                .and_then(|rank| u8::try_from(rank).ok())
                .filter(|rank| (1..=4).contains(rank))
                .ok_or_else(|| "warp rank must be an integer from 1 to 4".to_owned())?;
            let destination = into_object(
                object
                    .get("destination")
                    .cloned()
                    .ok_or_else(|| "missing warp destination".to_owned())?,
            )?;
            let destination_kind = required_string(&destination, "kind")?;
            let destination = match destination_kind {
                "save_point" => {
                    exact_fields(&destination, &["kind"])?;
                    healer_duty_core::WarpPortalDestination::SavePoint
                }
                "memo" => {
                    exact_fields(&destination, &["kind", "slot"])?;
                    let slot = destination
                        .get("slot")
                        .and_then(JsonValue::as_u64)
                        .and_then(|slot| u8::try_from(slot).ok())
                        .filter(|slot| *slot <= 2)
                        .ok_or_else(|| {
                            "warp memo slot must be an integer from 0 to 2".to_owned()
                        })?;
                    healer_duty_core::WarpPortalDestination::Memo { slot }
                }
                _ => return Err("unknown warp destination kind".to_owned()),
            };
            let position = into_object(
                object
                    .get("position")
                    .cloned()
                    .ok_or_else(|| "missing ground position".to_owned())?,
            )?;
            exact_fields(&position, &["x", "y", "z"])?;
            let coordinate = |axis: &str| {
                position
                    .get(axis)
                    .and_then(JsonValue::as_f64)
                    .map(|value| value as f32)
                    .ok_or_else(|| format!("ground position {axis} must be a finite number"))
            };
            let position =
                WorldPosition::try_new(coordinate("x")?, coordinate("y")?, coordinate("z")?)
                    .map_err(|_| "ground position coordinates must be finite".to_owned())?;
            Ok(BehaviorCombatRequest::WarpPortal {
                skill_rank,
                destination,
                position,
            })
        }
        "register_warp_memo" => {
            exact_fields(&object, &["kind"])?;
            Ok(BehaviorCombatRequest::RegisterWarpMemo)
        }
        "cancel_cast" => {
            exact_fields(&object, &["kind"])?;
            Ok(BehaviorCombatRequest::CancelCast)
        }
        "use_item" => {
            exact_fields(&object, &["kind", "item_id"])?;
            let item_id = bounded_identifier(required_string(&object, "item_id")?)?;
            Ok(BehaviorCombatRequest::UseItem { item_id })
        }
        _ => Err("unknown combat request kind".to_owned()),
    }
}

fn decode_movement(
    value: JsonValue,
    candidates: &BTreeMap<String, RoutineCandidateId>,
) -> Result<BehaviorMovementRequest, String> {
    let object = into_object(value)?;
    match required_string(&object, "kind")? {
        "stop" => {
            exact_fields(&object, &["kind"])?;
            Ok(BehaviorMovementRequest::Stop)
        }
        "follow" => {
            exact_fields(&object, &["kind", "target_id"])?;
            Ok(BehaviorMovementRequest::Follow {
                target: parse_entity_id(required_string(&object, "target_id")?)?,
            })
        }
        "select_candidate" => {
            exact_fields(&object, &["kind", "candidate_id", "movement_kind"])?;
            let token = required_string(&object, "candidate_id")?;
            let candidate = *candidates.get(token).ok_or_else(|| {
                "movement candidate token is not from this decision snapshot".to_owned()
            })?;
            let kind = match required_string(&object, "movement_kind")? {
                "approach" => RoutineMovementKind::Approach,
                "reposition" => RoutineMovementKind::Reposition,
                "evade" => RoutineMovementKind::Evade,
                _ => return Err("unknown movement kind".to_owned()),
            };
            Ok(BehaviorMovementRequest::SelectCandidate { candidate, kind })
        }
        _ => Err("unknown movement request kind".to_owned()),
    }
}

fn decode_growth(output: JsonValue) -> Result<(GrowthDecision, Option<JsonValue>), String> {
    let wrapper = output_object(output, &["decision", "state"])?;
    let next_state = optional_state(&wrapper)?;
    let object = into_object(
        wrapper
            .get("decision")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({"kind":"wait"})),
    )?;
    match required_string(&object, "kind")? {
        "wait" => {
            exact_fields(&object, &["kind"])?;
            Ok((GrowthDecision::Wait, next_state))
        }
        "allocate_stat" => {
            exact_fields(&object, &["kind", "stat", "count"])?;
            let value = required_string(&object, "stat")?;
            let stat = match value {
                "str" => BaseStat::Strength,
                "vit" => BaseStat::Vitality,
                "agi" => BaseStat::Agility,
                "int" => BaseStat::Intelligence,
                "dex" => BaseStat::Dexterity,
                "luk" => BaseStat::Luck,
                _ => return Err("unknown base stat".to_owned()),
            };
            let count = object
                .get("count")
                .and_then(JsonValue::as_u64)
                .and_then(|value| u16::try_from(value).ok())
                .filter(|value| *value > 0)
                .ok_or_else(|| "stat count must be an integer from 1 to 65535".to_owned())?;
            Ok((GrowthDecision::AllocateStat { stat, count }, next_state))
        }
        "learn_skill_node" => {
            exact_fields(&object, &["kind", "node_id"])?;
            let node_id = bounded_identifier(required_string(&object, "node_id")?)?;
            Ok((GrowthDecision::LearnSkillNode { node_id }, next_state))
        }
        _ => Err("unknown growth decision kind".to_owned()),
    }
}

fn decode_party(
    output: JsonValue,
    candidates: &BTreeMap<String, RoutineCandidateId>,
) -> Result<(PartyDecision, Option<JsonValue>), String> {
    let wrapper = output_object(output, &["decision", "state"])?;
    let next_state = optional_state(&wrapper)?;
    let object = into_object(
        wrapper
            .get("decision")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({"kind":"wait"})),
    )?;
    match required_string(&object, "kind")? {
        "wait" => {
            exact_fields(&object, &["kind"])?;
            Ok((PartyDecision::Wait, next_state))
        }
        "start_encounter" => {
            exact_fields(&object, &["kind", "candidate_id"])?;
            let token = required_string(&object, "candidate_id")?;
            let candidate = *candidates.get(token).ok_or_else(|| {
                "party target candidate token is not from this decision snapshot".to_owned()
            })?;
            Ok((PartyDecision::StartEncounter { candidate }, next_state))
        }
        "rest" => {
            exact_fields(&object, &["kind"])?;
            Ok((PartyDecision::Rest, next_state))
        }
        "resume_search" => {
            exact_fields(&object, &["kind"])?;
            Ok((PartyDecision::ResumeSearch, next_state))
        }
        "retreat" => {
            exact_fields(&object, &["kind"])?;
            Ok((PartyDecision::Retreat, next_state))
        }
        "follow" => {
            exact_fields(&object, &["kind"])?;
            Ok((PartyDecision::Follow, next_state))
        }
        _ => Err("unknown party decision kind".to_owned()),
    }
}

fn into_object(value: JsonValue) -> Result<JsonMap<String, JsonValue>, String> {
    match value {
        JsonValue::Object(object) => Ok(object),
        _ => Err("decision must be an object".to_owned()),
    }
}

fn expect_object(value: JsonValue, allowed: &[&str]) -> Result<JsonMap<String, JsonValue>, String> {
    let object = into_object(value)?;
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err("decision contains an unknown field".to_owned());
    }
    Ok(object)
}

fn exact_fields(object: &JsonMap<String, JsonValue>, allowed: &[&str]) -> Result<(), String> {
    if object.keys().any(|key| !allowed.contains(&key.as_str()))
        || allowed
            .iter()
            .skip(1)
            .any(|field| !object.contains_key(*field))
    {
        return Err("decision fields do not match the declared request kind".to_owned());
    }
    Ok(())
}

fn parse_entity_id(value: &str) -> Result<EntityId, String> {
    if value.is_empty() || value.len() > 20 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("entity ids must be unsigned decimal strings".to_owned());
    }
    value
        .parse::<u64>()
        .map(EntityId::from_raw)
        .map_err(|_| "entity id is outside the unsigned 64-bit range".to_owned())
}

fn bounded_identifier(value: &str) -> Result<String, String> {
    if value.is_empty() || value.len() > 96 || value.chars().any(char::is_control) {
        Err("identifier must be 1-96 UTF-8 bytes without control characters".to_owned())
    } else {
        Ok(value.to_owned())
    }
}

#[cfg(test)]
mod skill_rank_request_tests {
    use super::decode_combat;
    use healer_duty_core::{BehaviorCombatRequest, EntityId, WarpPortalDestination, WorldPosition};

    #[test]
    fn lua_skill_rank_is_optional_bounded_and_preserved_as_typed_request() {
        let default = decode_combat(serde_json::json!({
            "kind":"use_skill",
            "skill_id":"basic_heal",
            "target_id":"7"
        }))
        .unwrap();
        assert_eq!(
            default,
            BehaviorCombatRequest::UseSkill {
                skill_id: "basic_heal".to_owned(),
                target: EntityId::from_raw(7)
            }
        );

        let selected = decode_combat(serde_json::json!({
            "kind":"use_skill",
            "skill_id":"basic_heal",
            "target_id":"7",
            "rank":2
        }))
        .unwrap();
        assert_eq!(
            selected,
            BehaviorCombatRequest::UseSkillAtRank {
                skill_id: "basic_heal".to_owned(),
                target: EntityId::from_raw(7),
                rank: 2
            }
        );
        for rank in [
            serde_json::json!(0),
            serde_json::json!(21),
            serde_json::json!(2.5),
        ] {
            assert!(
                decode_combat(serde_json::json!({
                    "kind":"use_skill",
                    "skill_id":"basic_heal",
                    "target_id":"7",
                    "rank":rank
                }))
                .is_err()
            );
        }
    }

    #[test]
    fn lua_normal_attack_and_stop_requests_decode_to_typed_requests() {
        assert_eq!(
            decode_combat(serde_json::json!({
                "kind":"normal_attack",
                "target_id":"7"
            }))
            .unwrap(),
            BehaviorCombatRequest::NormalAttack {
                target: EntityId::from_raw(7)
            }
        );
        assert_eq!(
            decode_combat(serde_json::json!({"kind":"stop_normal_attack"})).unwrap(),
            BehaviorCombatRequest::StopNormalAttack
        );
        assert!(
            decode_combat(serde_json::json!({
                "kind":"normal_attack",
                "target_id":"7",
                "skill_id":"unexpected"
            }))
            .is_err()
        );
    }

    #[test]
    fn lua_warp_portal_and_memo_requests_decode_to_typed_core_actions() {
        let position = WorldPosition::try_new(2.0, 0.0, -1.0).unwrap();
        assert_eq!(
            decode_combat(serde_json::json!({
                "kind":"warp_portal",
                "rank":2,
                "destination":{"kind":"memo", "slot":0},
                "position":{"x":2.0, "y":0.0, "z":-1.0}
            }))
            .unwrap(),
            BehaviorCombatRequest::WarpPortal {
                skill_rank: 2,
                destination: WarpPortalDestination::Memo { slot: 0 },
                position,
            }
        );
        assert_eq!(
            decode_combat(serde_json::json!({"kind":"register_warp_memo"})).unwrap(),
            BehaviorCombatRequest::RegisterWarpMemo
        );
        assert!(
            decode_combat(serde_json::json!({
                "kind":"warp_portal",
                "rank":5,
                "destination":{"kind":"save_point"},
                "position":{"x":2.0, "y":0.0, "z":-1.0}
            }))
            .is_err()
        );
    }
}
