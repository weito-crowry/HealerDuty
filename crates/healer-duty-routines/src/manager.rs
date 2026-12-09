use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fmt,
    path::{Path, PathBuf},
};

use healer_duty_core::{
    BaseStat, BehaviorCombatRequest, BehaviorContext, BehaviorDecision, BehaviorMovementRequest,
    BuiltinRoutineProvider, EntityId, GrowthContext, GrowthDecision, PartyContext, PartyDecision,
    RoutineCandidateId, RoutineMovementKind, RoutineProvider, RoutineProviderError,
};
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::{
    lua_runtime::{
        Invocation, LuaProgram, optional_state, optional_string, output_object, required_string,
        sanitize_error, validate_state,
    },
    manifest::{LoadedRevision, LoadedRoutine, RoutineKind, load_revision},
    projection::{self, ProjectedContext},
};

pub(crate) const MAX_CALL_INSTRUCTIONS: usize = 50_000;
const MAX_TICK_INSTRUCTIONS: usize = 200_000;
pub(crate) const MAX_MEMORY_BYTES: usize = 4 * 1024 * 1024;
pub(crate) const MAX_STATE_BYTES: usize = 16 * 1024;
const MAX_RUNTIME_INSTANCES: usize = 24;
const MAX_DIAGNOSTICS: usize = 500;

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
    pub quarantined_actors: usize,
    pub calls: u64,
    pub instructions_last_tick: usize,
    pub peak_memory_limit_bytes_per_instance: usize,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RoutineMetrics {
    pub calls: u64,
    pub instructions: u64,
    pub last_tick_instructions: usize,
    pub peak_call_micros: u64,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct RuntimeKey {
    actor: EntityId,
    kind: RoutineKind,
}

struct RuntimeInstance {
    routine_id: String,
    routed_definition_id: Option<String>,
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
            program,
            state: JsonValue::Null,
            consecutive_errors: 0,
            quarantined: false,
        })
    }
}

/// Host-side owner for external routine files and actor-local Lua instances.
/// It contains no Simulation reference and is not serializable.
pub struct RoutineManager {
    root: PathBuf,
    active: Option<LoadedRevision>,
    instances: BTreeMap<RuntimeKey, RuntimeInstance>,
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

    /// Swaps the complete source revision only after all scripts/modules and currently assigned
    /// actor instances can be prepared. Failed reload leaves the active revision untouched.
    pub fn activate(&mut self) -> Result<RoutineValidation, ManagerError> {
        let candidate = self.load_candidate()?;
        validate_candidate(&candidate)?;
        let mut instances = BTreeMap::new();
        for (key, previous) in &self.instances {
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
            instances.insert(*key, instance);
        }
        let report = validation_from(&candidate);
        self.active = Some(candidate);
        self.instances = instances;
        self.reset_tick_budget();
        self.metrics = RoutineMetrics::default();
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
            quarantined_actors: quarantined,
            calls: self.metrics.calls,
            instructions_last_tick: self.metrics.last_tick_instructions,
            peak_memory_limit_bytes_per_instance: MAX_MEMORY_BYTES,
        })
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
        self.instances.remove(&RuntimeKey { actor, kind }).is_some()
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

    pub fn routed_monster_instance_count(&self) -> usize {
        self.instances
            .values()
            .filter(|instance| instance.routed_definition_id.is_some())
            .count()
    }

    pub fn diagnostics(&self) -> impl ExactSizeIterator<Item = &RoutineDiagnostic> {
        self.diagnostics.iter()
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
        }
        MAX_TICK_INSTRUCTIONS.saturating_sub(self.tick_instructions)
    }

    fn add_metrics(&mut self, instructions: usize, elapsed_micros: u64) {
        self.tick_instructions = self.tick_instructions.saturating_add(instructions);
        self.metrics.calls = self.metrics.calls.saturating_add(1);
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
        let revision = self.active.as_ref().map_or_else(
            || "unavailable".to_owned(),
            |active| active.revision.clone(),
        );
        let Some(instance) = self.instances.get_mut(&key) else {
            return RoutineProviderError::new("routine instance disappeared");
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
                self.add_metrics(invocation.instructions, invocation.elapsed_micros);
                Ok((invocation, state))
            }
            Err(failure) => {
                self.add_metrics(failure.instructions, failure.elapsed_micros);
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
        debug_assert_eq!(instance.routine_id, routine_id);
        self.instances.insert(key, instance);
        Ok(())
    }
}

impl RoutineProvider for RoutineManager {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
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
        let projected = projection::behavior(context).map_err(|message| {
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

    fn decide_growth(
        &mut self,
        context: &GrowthContext,
    ) -> Result<GrowthDecision, RoutineProviderError> {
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
        let projected = projection::growth(context).map_err(|message| {
            self.record_failure(key, None, RoutineDiagnosticKind::Decode, message, 0, 0)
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
                MAX_CALL_INSTRUCTIONS,
            )
            .map_err(|(kind, message, instructions, elapsed)| {
                self.record_failure(key, None, kind, message, instructions, elapsed)
            })?;
        let (decision, next_state) = decode_growth(invocation.output).map_err(|message| {
            self.record_failure(
                key,
                None,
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
        let projected = projection::party(context).map_err(|message| {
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
        "use_skill" => {
            exact_fields(&object, &["kind", "skill_id", "target_id"])?;
            let skill_id = bounded_identifier(required_string(&object, "skill_id")?)?;
            let target = parse_entity_id(required_string(&object, "target_id")?)?;
            Ok(BehaviorCombatRequest::UseSkill { skill_id, target })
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
                "mnd" => BaseStat::Mind,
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
        _ => Err("8N-B party routine supports only wait or start_encounter".to_owned()),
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
