use std::collections::{BTreeMap, BTreeSet};

use crate::ai::{
    AutonomousSessionError, NPC_DECISION_INTERVAL_TICKS, NpcAction, NpcAiState, NpcAssignment,
    NpcDecisionInput, NpcMovementIntent, NpcMovementKind, NpcRuntime, action, decide_npc_action,
    empty_action, idle_or_follow_action,
};

mod combat;
mod hazards;
mod report;
mod status;
mod threat;

use combat::EffectAttribution;
pub use hazards::{TelegraphId, TelegraphVisual};
use report::CombatSessionState;
pub use report::{
    ActorCombatReport, CombatOutcome, CombatReport, CombatSessionError, CombatSessionSummary,
};
pub use status::StatusObservation;
use status::StatusStore;
use threat::ThreatStore;

use crate::content::{TargetRule, ThreatMode};
use crate::space::evaluate_target_space;
use crate::{
    ContentPack, EntityId, EntityIdOverflow, EntitySnapshot, Faction, Health, LineOfSight,
    LineOfSightResults, Mana, NpcRole, PerceivedEntity, PerceivedEvent, PerceivedEventKind,
    PerceptionError, PerceptionView, PositionCommitError, SenseLevel, SpaceQuery,
    SpatialQueryError, SpatialQueryResult, StatusClassification, WorldPosition, WorldState,
};

pub const COMBAT_TICK_HZ: u32 = 20;
pub const COMBAT_TICK_MILLISECONDS: u32 = 1000 / COMBAT_TICK_HZ;
pub const CAST_MOVEMENT_INTERRUPT_DISTANCE_M: f64 = 0.1;

/// Raw HP mutation reserved for diagnostics and the historical Phase 1 CLI.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticCommand {
    Damage { target: EntityId, amount: u32 },
    Heal { target: EntityId, amount: u32 },
}

/// Debug-only training commands that bypass skill gates but use core effect processing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TrainingCommand {
    Damage {
        source: EntityId,
        target: EntityId,
        amount: u32,
    },
    ApplyStatus {
        source: EntityId,
        target: EntityId,
        status_id: String,
    },
}

impl DiagnosticCommand {
    const fn target(self) -> EntityId {
        match self {
            Self::Damage { target, .. } | Self::Heal { target, .. } => target,
        }
    }

    const fn amount(self) -> u32 {
        match self {
            Self::Damage { amount, .. } | Self::Heal { amount, .. } => amount,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CombatRequest {
    UseSkill {
        actor: EntityId,
        target: EntityId,
        skill_id: String,
    },
    CancelCast {
        actor: EntityId,
    },
}

impl CombatRequest {
    pub fn use_skill(actor: EntityId, target: EntityId, skill_id: impl Into<String>) -> Self {
        Self::UseSkill {
            actor,
            target,
            skill_id: skill_id.into(),
        }
    }

    pub const fn cancel_cast(actor: EntityId) -> Self {
        Self::CancelCast { actor }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CombatRejectionReason {
    UnknownActor,
    UnknownTarget,
    ActorDead,
    TargetDead,
    TargetNotKnockedOut,
    TargetCannotBeRevived,
    UnknownSkill,
    InvalidTarget,
    OutOfRange,
    LineOfSightUnavailable,
    LineOfSightBlocked,
    NotEnoughMana,
    AlreadyCasting,
    GlobalCooldown,
    Recovery,
    Cooldown,
    NoCastToCancel,
}

impl std::fmt::Display for CombatRejectionReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::UnknownActor => "unknown_actor",
            Self::UnknownTarget => "unknown_target",
            Self::ActorDead => "actor_dead",
            Self::TargetDead => "target_dead",
            Self::TargetNotKnockedOut => "target_not_knocked_out",
            Self::TargetCannotBeRevived => "target_cannot_be_revived",
            Self::UnknownSkill => "unknown_skill",
            Self::InvalidTarget => "invalid_target",
            Self::OutOfRange => "out_of_range",
            Self::LineOfSightUnavailable => "line_of_sight_unavailable",
            Self::LineOfSightBlocked => "line_of_sight_blocked",
            Self::NotEnoughMana => "not_enough_mana",
            Self::AlreadyCasting => "already_casting",
            Self::GlobalCooldown => "global_cooldown",
            Self::Recovery => "recovery",
            Self::Cooldown => "cooldown",
            Self::NoCastToCancel => "no_cast_to_cancel",
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CastCancelReason {
    Manual,
    Movement,
    ActorDead,
    TargetUnavailable,
    SessionEnded,
    InvalidAtCompletion(CombatRejectionReason),
}

impl std::fmt::Display for CastCancelReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Manual => formatter.write_str("manual"),
            Self::Movement => formatter.write_str("movement"),
            Self::ActorDead => formatter.write_str("actor_dead"),
            Self::TargetUnavailable => formatter.write_str("target_unavailable"),
            Self::SessionEnded => formatter.write_str("session_ended"),
            Self::InvalidAtCompletion(reason) => write!(formatter, "{reason}"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CombatEvent {
    KnockedOut {
        actor: EntityId,
    },
    Revived {
        source: EntityId,
        target: EntityId,
    },
    CastStarted {
        actor: EntityId,
        target: EntityId,
        skill_id: String,
        completes_at_tick: u64,
    },
    CastCompleted {
        actor: EntityId,
        target: EntityId,
        skill_id: String,
    },
    CastCancelled {
        actor: EntityId,
        target: EntityId,
        skill_id: String,
        reason: CastCancelReason,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RejectedCombatRequest {
    request_index: usize,
    actor: EntityId,
    target: Option<EntityId>,
    skill_id: Option<String>,
    reason: CombatRejectionReason,
}

impl RejectedCombatRequest {
    pub const fn request_index(&self) -> usize {
        self.request_index
    }
    pub const fn actor(&self) -> EntityId {
        self.actor
    }
    pub const fn target(&self) -> Option<EntityId> {
        self.target
    }
    pub fn skill_id(&self) -> Option<&str> {
        self.skill_id.as_deref()
    }
    pub const fn reason(&self) -> CombatRejectionReason {
        self.reason
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimulationEvent {
    Damaged {
        target: EntityId,
        requested: u32,
        effective: u32,
    },
    Healed {
        target: EntityId,
        hp_before: u32,
        hp_after: u32,
        requested: u32,
        effective: u32,
        overheal: u32,
    },
}

/// Exact effect result retained inside the core for diagnostics and tests.
/// Adapters must use `PerceivedEvent`; this type is never observer-projected.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InternalEffectEvent {
    Damage {
        source: EntityId,
        target: EntityId,
        skill_id: Option<String>,
        status_id: Option<String>,
        requested: u32,
        modified: u32,
        absorbed: u32,
        effective: u32,
    },
    Heal {
        source: EntityId,
        target: EntityId,
        skill_id: Option<String>,
        status_id: Option<String>,
        requested: u32,
        modified: u32,
        effective: u32,
        overheal: u32,
    },
    StatusApplied {
        source: EntityId,
        target: EntityId,
        skill_id: Option<String>,
        status_id: String,
        classification: StatusClassification,
        stacks: u8,
    },
    StatusRemoved {
        source: EntityId,
        status_source: Option<EntityId>,
        target: EntityId,
        skill_id: Option<String>,
        status_id: String,
    },
    ManaRestored {
        source: EntityId,
        target: EntityId,
        skill_id: Option<String>,
        requested: u32,
        effective: u32,
    },
    ManaSpent {
        actor: EntityId,
        amount: u32,
    },
    ShieldAbsorbed {
        source: EntityId,
        target: EntityId,
        status_id: String,
        amount: u32,
    },
    Cleansed {
        source: EntityId,
        target: EntityId,
        status_source: EntityId,
        status_id: String,
    },
    ThreatModified {
        source: EntityId,
        target: EntityId,
        previous: u64,
        current: u64,
        mode: ThreatMode,
    },
    ReviveApplied {
        source: EntityId,
        target: EntityId,
        skill_id: String,
        hp_restored: u32,
        mp_restored: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RejectionReason {
    UnknownEntity,
    ZeroAmount,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RejectedCommand {
    command_index: usize,
    target: EntityId,
    reason: RejectionReason,
}

impl RejectedCommand {
    pub const fn command_index(self) -> usize {
        self.command_index
    }
    pub const fn target(self) -> EntityId {
        self.target
    }
    pub const fn reason(self) -> RejectionReason {
        self.reason
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CastProgress {
    skill_id: String,
    target: EntityId,
    started_at_tick: u64,
    completes_at_tick: u64,
}

impl CastProgress {
    pub fn skill_id(&self) -> &str {
        &self.skill_id
    }
    pub const fn target(&self) -> EntityId {
        self.target
    }
    pub const fn started_at_tick(&self) -> u64 {
        self.started_at_tick
    }
    pub const fn completes_at_tick(&self) -> u64 {
        self.completes_at_tick
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CombatStatus {
    current_mp: u32,
    maximum_mp: u32,
    cast: Option<CastProgress>,
    global_cooldown_remaining_ticks: u32,
    recovery_remaining_ticks: u32,
    cooldowns: BTreeMap<String, u32>,
}

impl CombatStatus {
    pub const fn current_mp(&self) -> u32 {
        self.current_mp
    }
    pub const fn maximum_mp(&self) -> u32 {
        self.maximum_mp
    }
    pub fn cast(&self) -> Option<&CastProgress> {
        self.cast.as_ref()
    }
    pub const fn global_cooldown_remaining_ticks(&self) -> u32 {
        self.global_cooldown_remaining_ticks
    }
    pub const fn recovery_remaining_ticks(&self) -> u32 {
        self.recovery_remaining_ticks
    }
    pub fn cooldowns(&self) -> &BTreeMap<String, u32> {
        &self.cooldowns
    }
    pub fn cooldown_remaining_ticks(&self, skill_id: &str) -> u32 {
        self.cooldowns.get(skill_id).copied().unwrap_or(0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ActiveCast {
    skill_id: String,
    target_rule: TargetRule,
    target: EntityId,
    start_position: WorldPosition,
    started_at_tick: u64,
    completes_at_tick: u64,
    interrupt_on_movement: bool,
    area: Option<hazards::AreaCastSnapshot>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct CombatantState {
    cast: Option<ActiveCast>,
    gcd_until_tick: u64,
    recovery_until_tick: u64,
    cooldowns: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SimulationSnapshot {
    tick: u64,
    entities: Vec<EntitySnapshot>,
}

impl SimulationSnapshot {
    pub const fn tick(&self) -> u64 {
        self.tick
    }
    pub fn entities(&self) -> &[EntitySnapshot] {
        &self.entities
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TickResult {
    snapshot: SimulationSnapshot,
    events: Vec<SimulationEvent>,
    rejections: Vec<RejectedCommand>,
    combat_events: Vec<CombatEvent>,
    combat_rejections: Vec<RejectedCombatRequest>,
    internal_effects: Vec<InternalEffectEvent>,
}

impl TickResult {
    pub const fn snapshot(&self) -> &SimulationSnapshot {
        &self.snapshot
    }
    pub fn events(&self) -> &[SimulationEvent] {
        &self.events
    }
    pub fn rejections(&self) -> &[RejectedCommand] {
        &self.rejections
    }
    pub fn combat_events(&self) -> &[CombatEvent] {
        &self.combat_events
    }
    pub fn combat_rejections(&self) -> &[RejectedCombatRequest] {
        &self.combat_rejections
    }
    pub fn internal_effects(&self) -> &[InternalEffectEvent] {
        &self.internal_effects
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SimulationError {
    TickOverflow,
}

impl std::fmt::Display for SimulationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TickOverflow => formatter.write_str("simulation tick is exhausted"),
        }
    }
}

impl std::error::Error for SimulationError {}

/// Owns canonical game state and advances it only at explicit logical ticks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Simulation {
    world: WorldState,
    tick: u64,
    sense_levels: BTreeMap<EntityId, SenseLevel>,
    combatants: BTreeMap<EntityId, CombatantState>,
    pending_combat_events: Vec<CombatEvent>,
    statuses: StatusStore,
    threats: ThreatStore,
    threat_targets: BTreeMap<EntityId, EntityId>,
    combat_session: CombatSessionState,
    npc_actors: BTreeMap<EntityId, NpcRuntime>,
}

impl Simulation {
    pub fn new() -> Self {
        Self {
            world: WorldState::new(),
            tick: 0,
            sense_levels: BTreeMap::new(),
            combatants: BTreeMap::new(),
            pending_combat_events: Vec::new(),
            statuses: StatusStore::default(),
            threats: ThreatStore::default(),
            threat_targets: BTreeMap::new(),
            combat_session: CombatSessionState::default(),
            npc_actors: BTreeMap::new(),
        }
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn world(&self) -> &WorldState {
        &self.world
    }

    pub fn spawn_entity(&mut self, health: Health) -> Result<EntityId, EntityIdOverflow> {
        self.spawn_entity_with_state(health, Mana::default(), Faction::Ally, WorldPosition::ZERO)
    }

    pub fn spawn_entity_at(
        &mut self,
        health: Health,
        position: WorldPosition,
    ) -> Result<EntityId, EntityIdOverflow> {
        self.spawn_entity_with_state(health, Mana::default(), Faction::Ally, position)
    }

    pub fn spawn_entity_with_state(
        &mut self,
        health: Health,
        mana: Mana,
        faction: Faction,
        position: WorldPosition,
    ) -> Result<EntityId, EntityIdOverflow> {
        let id = self.world.spawn(health, mana, faction, position)?;
        self.sense_levels.insert(id, SenseLevel::Untrained);
        self.combatants.insert(id, CombatantState::default());
        Ok(id)
    }

    /// Commits collision-resolved positions from an external space adapter.
    pub fn commit_space_positions(
        &mut self,
        updates: &[(EntityId, WorldPosition)],
    ) -> Result<(), PositionCommitError> {
        let mut ordered = BTreeMap::new();
        for &(id, position) in updates {
            if self.world.entity(id).is_none() {
                return Err(PositionCommitError::UnknownEntity(id));
            }
            if ordered.insert(id, position).is_some() {
                return Err(PositionCommitError::DuplicateEntity(id));
            }
        }
        for (id, position) in ordered {
            self.world.set_position(id, position);
        }
        Ok(())
    }

    pub fn evaluate_target_space<Q: SpaceQuery>(
        &self,
        source: EntityId,
        target: EntityId,
        max_distance_m: f64,
        query: &Q,
    ) -> Result<SpatialQueryResult, SpatialQueryError> {
        if !max_distance_m.is_finite() || max_distance_m < 0.0 {
            return Err(SpatialQueryError::InvalidRange);
        }
        let source_position = self
            .world
            .entity(source)
            .ok_or(SpatialQueryError::UnknownEntity(source))?
            .position();
        let target_position = self
            .world
            .entity(target)
            .ok_or(SpatialQueryError::UnknownEntity(target))?
            .position();
        let result = evaluate_target_space(source_position, target_position, max_distance_m, query);
        if result.line_of_sight() == LineOfSight::NotQueried {
            debug_assert!(!result.within_range());
        }
        Ok(result)
    }

    pub fn despawn_entity(&mut self, id: EntityId) -> bool {
        if !self.world.despawn(id) {
            return false;
        }
        self.sense_levels.remove(&id);
        self.combatants.remove(&id);
        self.statuses.clear_actor(id);
        self.threats.clear_actor(id);
        for (&actor, state) in &mut self.combatants {
            if state.cast.as_ref().is_some_and(|cast| cast.target == id)
                && let Some(cast) = state.cast.take()
            {
                self.pending_combat_events.push(CombatEvent::CastCancelled {
                    actor,
                    target: id,
                    skill_id: cast.skill_id,
                    reason: CastCancelReason::TargetUnavailable,
                });
            }
        }
        self.refresh_threat_targets();
        self.npc_actors.remove(&id);
        self.refresh_npc_actor_states();
        true
    }

    pub fn sense_level(&self, observer: EntityId) -> Result<SenseLevel, PerceptionError> {
        self.sense_levels
            .get(&observer)
            .copied()
            .ok_or(PerceptionError::UnknownObserver(observer))
    }

    pub fn set_sense_level(
        &mut self,
        observer: EntityId,
        sense_level: SenseLevel,
    ) -> Result<(), PerceptionError> {
        let Some(current) = self.sense_levels.get_mut(&observer) else {
            return Err(PerceptionError::UnknownObserver(observer));
        };
        *current = sense_level;
        Ok(())
    }

    pub fn advance_sense_level(
        &mut self,
        observer: EntityId,
    ) -> Result<SenseLevel, PerceptionError> {
        let next = self.sense_level(observer)?.next();
        self.set_sense_level(observer, next)?;
        Ok(next)
    }

    pub fn perception_view(&self, observer: EntityId) -> Result<PerceptionView, PerceptionError> {
        let sense_level = self.sense_level(observer)?;
        let status_bearers = self
            .world
            .entities()
            .into_iter()
            .filter(|entity| self.statuses.has_status(entity.id()))
            .map(|entity| entity.id())
            .collect::<BTreeSet<_>>();
        Ok(PerceptionView::from_world(
            observer,
            sense_level,
            &self.world,
            &status_bearers,
            self.statuses.observations(observer, self.tick),
        ))
    }

    pub fn perceive_entity(
        &self,
        observer: EntityId,
        target: EntityId,
    ) -> Result<PerceivedEntity, PerceptionError> {
        let sense_level = self.sense_level(observer)?;
        let entity = self
            .world
            .entity(target)
            .ok_or(PerceptionError::UnknownTarget(target))?;
        Ok(PerceivedEntity::from_snapshot(
            observer,
            sense_level,
            entity,
            self.statuses.has_status(target),
        ))
    }

    pub fn project_events(
        &self,
        observer: EntityId,
        events: &[SimulationEvent],
    ) -> Result<Vec<PerceivedEvent>, PerceptionError> {
        let sense_level = self.sense_level(observer)?;
        let mut projected = Vec::with_capacity(events.len());
        for event in events {
            let (target, kind, requested, effective, overheal) = match *event {
                SimulationEvent::Damaged {
                    target,
                    requested,
                    effective,
                } => (
                    target,
                    PerceivedEventKind::Damaged,
                    requested,
                    effective,
                    None,
                ),
                SimulationEvent::Healed {
                    target,
                    requested,
                    effective,
                    overheal,
                    ..
                } => (
                    target,
                    PerceivedEventKind::Healed,
                    requested,
                    effective,
                    Some(overheal),
                ),
            };
            if self.world.entity(target).is_none() {
                return Err(PerceptionError::UnknownTarget(target));
            }
            let visible = sense_level == SenseLevel::Precise || target == observer;
            projected.push(PerceivedEvent {
                target,
                kind,
                requested: visible.then_some(requested),
                effective: visible.then_some(effective),
                overheal: visible.then_some(overheal).flatten(),
            });
        }
        Ok(projected)
    }

    pub fn snapshot(&self) -> SimulationSnapshot {
        SimulationSnapshot {
            tick: self.tick,
            entities: self.world.entities(),
        }
    }

    pub fn start_combat_session(
        &mut self,
        allies: &[EntityId],
        enemies: &[EntityId],
    ) -> Result<(), CombatSessionError> {
        self.combat_session
            .start(&self.world, self.tick, allies, enemies)?;
        self.npc_actors.clear();
        Ok(())
    }

    pub fn start_autonomous_combat_session(
        &mut self,
        content: &ContentPack,
        allies: &[EntityId],
        enemies: &[EntityId],
        assignments: &[NpcAssignment],
    ) -> Result<(), AutonomousSessionError> {
        let ally_set = allies.iter().copied().collect::<BTreeSet<_>>();
        let enemy_set = enemies.iter().copied().collect::<BTreeSet<_>>();
        let roster = ally_set.union(&enemy_set).copied().collect::<BTreeSet<_>>();
        let mut assigned = BTreeSet::new();
        for assignment in assignments {
            let actor = assignment.actor();
            if !assigned.insert(actor) {
                return Err(AutonomousSessionError::DuplicateNpc(actor));
            }
            if !roster.contains(&actor) {
                return Err(AutonomousSessionError::NpcNotInSession(actor));
            }
            if content.npc_role(assignment.role()).is_none() {
                return Err(AutonomousSessionError::UnknownRole(assignment.role()));
            }
            let expected_faction = if assignment.role() == NpcRole::Enemy {
                Faction::Enemy
            } else {
                Faction::Ally
            };
            let faction_matches = self
                .world
                .entity(actor)
                .is_some_and(|entity| entity.faction() == expected_faction);
            if !faction_matches
                || (assignment.role() == NpcRole::Enemy && !enemy_set.contains(&actor))
                || (assignment.role() != NpcRole::Enemy && !ally_set.contains(&actor))
            {
                return Err(AutonomousSessionError::RoleFactionMismatch(actor));
            }
            if let Some(follow_target) = assignment.follow_target()
                && (actor == follow_target
                    || !ally_set.contains(&follow_target)
                    || self
                        .world
                        .entity(follow_target)
                        .is_none_or(|entity| !entity.is_alive()))
            {
                return Err(AutonomousSessionError::InvalidFollowTarget(actor));
            }
        }

        self.combat_session
            .start(&self.world, self.tick, allies, enemies)
            .map_err(AutonomousSessionError::Session)?;
        self.npc_actors.clear();
        for assignment in assignments {
            let role = assignment.role();
            let preferred_range_m = content
                .npc_role(role)
                .expect("NPC role was validated")
                .preferred_range_m();
            let action = if role == NpcRole::Enemy {
                empty_action(*assignment, NpcAiState::Idle, "戦闘開始時の脅威対象を待機")
            } else {
                idle_or_follow_action(*assignment, true)
            };
            self.npc_actors.insert(
                assignment.actor(),
                NpcRuntime {
                    assignment: *assignment,
                    next_decision_tick: self.tick.saturating_add(1),
                    focus_target: None,
                    opening_taunt_pending: role == NpcRole::Tank,
                    preferred_range_m,
                    action,
                },
            );
        }
        if let Some(tank) = assignments
            .iter()
            .filter(|assignment| assignment.role() == NpcRole::Tank)
            .map(|assignment| assignment.actor())
            .min()
        {
            for &enemy in enemies {
                self.threats.establish_engagement(&self.world, tank, enemy);
            }
            self.refresh_threat_targets();
        }
        Ok(())
    }

    pub fn npc_actions(&self) -> Vec<NpcAction> {
        self.npc_actors
            .values()
            .map(|runtime| runtime.action.clone())
            .collect()
    }

    pub fn npc_movement_intents(&self) -> Vec<NpcMovementIntent> {
        self.npc_actors
            .values()
            .map(|runtime| runtime.action.movement())
            .collect()
    }

    pub fn combat_session_summary(&self) -> Option<CombatSessionSummary> {
        self.combat_session.summary(self.tick)
    }

    /// Detailed actor statistics become available only after the session ends.
    pub fn combat_report(&self) -> Option<&CombatReport> {
        self.combat_session.report()
    }

    pub fn request_combat_retreat(&mut self) -> bool {
        let accepted = self.combat_session.request_retreat();
        if accepted {
            let mut events = Vec::new();
            self.cancel_session_casts(&mut events);
            self.pending_combat_events.extend(events);
            self.restore_npc_following();
        }
        accepted
    }

    /// Applies Phase 1 raw effects through the explicit diagnostic path.
    pub fn advance_diagnostic_tick(
        &mut self,
        commands: &[DiagnosticCommand],
    ) -> Result<TickResult, SimulationError> {
        self.advance_tick_number()?;
        let mut internal_effects = Vec::new();
        let mut combat_events = std::mem::take(&mut self.pending_combat_events);
        let (events, rejections) = self.apply_diagnostic_commands(commands, &mut internal_effects);
        combat_events.extend(std::mem::take(&mut self.pending_combat_events));
        self.refresh_threat_targets();
        if self
            .combat_session
            .finish_tick(&self.world, self.tick, &internal_effects)
        {
            self.cleanup_finished_session(&mut combat_events);
        }
        self.refresh_npc_actor_states();
        Ok(self.result(
            events,
            rejections,
            combat_events,
            Vec::new(),
            internal_effects,
        ))
    }

    /// Advances one 20Hz combat tick, completing casts before ordered new requests.
    pub fn advance_combat_tick(
        &mut self,
        content: &ContentPack,
        requests: &[CombatRequest],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        self.advance_combat_tick_with_diagnostics(content, requests, &[], line_of_sight)
    }

    /// Core combat tick with an explicitly separate debug/diagnostic effect list.
    pub fn advance_combat_tick_with_diagnostics(
        &mut self,
        content: &ContentPack,
        requests: &[CombatRequest],
        diagnostics: &[DiagnosticCommand],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        self.advance_combat_tick_with_training(content, requests, diagnostics, &[], line_of_sight)
    }

    /// Combat tick with explicit debug-only training commands in addition to raw diagnostics.
    pub fn advance_combat_tick_with_training(
        &mut self,
        content: &ContentPack,
        requests: &[CombatRequest],
        diagnostics: &[DiagnosticCommand],
        training_commands: &[TrainingCommand],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        self.advance_combat_tick_inner(
            content,
            requests,
            diagnostics,
            training_commands,
            line_of_sight,
            false,
        )
    }

    /// Advances NPC decisions and ordinary player requests through the same core tick.
    pub fn advance_autonomous_combat_tick(
        &mut self,
        content: &ContentPack,
        player_requests: &[CombatRequest],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        self.advance_autonomous_combat_tick_with_training(
            content,
            player_requests,
            &[],
            &[],
            line_of_sight,
        )
    }

    pub fn advance_autonomous_combat_tick_with_training(
        &mut self,
        content: &ContentPack,
        player_requests: &[CombatRequest],
        diagnostics: &[DiagnosticCommand],
        training_commands: &[TrainingCommand],
        line_of_sight: &LineOfSightResults,
    ) -> Result<TickResult, SimulationError> {
        self.advance_combat_tick_inner(
            content,
            player_requests,
            diagnostics,
            training_commands,
            line_of_sight,
            true,
        )
    }

    fn advance_combat_tick_inner(
        &mut self,
        content: &ContentPack,
        requests: &[CombatRequest],
        diagnostics: &[DiagnosticCommand],
        training_commands: &[TrainingCommand],
        line_of_sight: &LineOfSightResults,
        run_npc_ai: bool,
    ) -> Result<TickResult, SimulationError> {
        self.advance_tick_number()?;
        let mut events = Vec::new();
        let mut internal_effects = Vec::new();
        let mut combat_events = std::mem::take(&mut self.pending_combat_events);
        let mut combat_rejections = Vec::new();

        self.advance_status_effects(content, &mut events, &mut internal_effects);
        let retreat_pending = self.combat_session.retreat_requested();
        if retreat_pending {
            self.cancel_session_casts(&mut combat_events);
        } else {
            self.cancel_invalid_or_moved_casts(&mut combat_events);
            self.complete_due_casts(
                content,
                line_of_sight,
                &mut events,
                &mut internal_effects,
                &mut combat_events,
            );
        }
        let npc_requests = if run_npc_ai && !retreat_pending {
            self.decide_npc_actions(content, line_of_sight)
        } else {
            Vec::new()
        };
        let (diagnostic_events, rejections) =
            self.apply_diagnostic_commands(diagnostics, &mut internal_effects);
        events.extend(diagnostic_events);
        for command in training_commands {
            match command {
                TrainingCommand::Damage {
                    source,
                    target,
                    amount,
                } => {
                    if self
                        .world
                        .entity(*source)
                        .is_some_and(|entity| entity.is_alive())
                        && self
                            .world
                            .entity(*target)
                            .is_some_and(|entity| entity.is_alive())
                    {
                        self.apply_damage_effect(
                            EffectAttribution {
                                source: *source,
                                skill_id: None,
                                status_id: None,
                            },
                            *target,
                            *amount,
                            content,
                            &mut events,
                            &mut internal_effects,
                        );
                    }
                }
                TrainingCommand::ApplyStatus {
                    source,
                    target,
                    status_id,
                } => {
                    self.apply_status_by_id(
                        content,
                        *source,
                        *target,
                        status_id,
                        None,
                        &mut internal_effects,
                    );
                }
            }
        }

        let session_requests: &[CombatRequest] = if retreat_pending { &[] } else { requests };
        for (request_index, request) in session_requests.iter().chain(&npc_requests).enumerate() {
            match request {
                CombatRequest::CancelCast { actor } => {
                    if self.world.entity(*actor).is_none() {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            None,
                            CombatRejectionReason::UnknownActor,
                        ));
                    } else if self
                        .world
                        .entity(*actor)
                        .is_some_and(|entity| !entity.is_alive())
                    {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            None,
                            CombatRejectionReason::ActorDead,
                        ));
                    } else if let Some(cast) = self
                        .combatants
                        .get_mut(actor)
                        .and_then(|state| state.cast.take())
                    {
                        combat_events.push(CombatEvent::CastCancelled {
                            actor: *actor,
                            target: cast.target,
                            skill_id: cast.skill_id,
                            reason: CastCancelReason::Manual,
                        });
                    } else {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            None,
                            None,
                            CombatRejectionReason::NoCastToCancel,
                        ));
                    }
                }
                CombatRequest::UseSkill {
                    actor,
                    target,
                    skill_id,
                } => {
                    if let Err(reason) = self.validate_skill_request(
                        *actor,
                        *target,
                        skill_id,
                        content,
                        line_of_sight,
                        true,
                    ) {
                        combat_rejections.push(rejected(
                            request_index,
                            *actor,
                            Some(*target),
                            Some(skill_id.clone()),
                            reason,
                        ));
                        continue;
                    }
                    let skill = content
                        .skill(skill_id)
                        .expect("skill was validated")
                        .clone();
                    let completes_at_tick = self.tick.saturating_add(u64::from(skill.cast_ticks()));
                    let actor_position = self
                        .world
                        .entity(*actor)
                        .expect("actor was validated")
                        .position();
                    self.combatants
                        .get_mut(actor)
                        .expect("live actors have combat state")
                        .gcd_until_tick = self.tick.saturating_add(u64::from(skill.gcd_ticks()));
                    combat_events.push(CombatEvent::CastStarted {
                        actor: *actor,
                        target: *target,
                        skill_id: skill_id.clone(),
                        completes_at_tick,
                    });
                    if skill.cast_ticks() == 0 {
                        if let Err(reason) = self.resolve_skill(
                            *actor,
                            *target,
                            skill_id,
                            content,
                            line_of_sight,
                            &mut events,
                            &mut internal_effects,
                        ) {
                            combat_events.push(CombatEvent::CastCancelled {
                                actor: *actor,
                                target: *target,
                                skill_id: skill_id.clone(),
                                reason: CastCancelReason::InvalidAtCompletion(reason),
                            });
                        } else {
                            combat_events.push(CombatEvent::CastCompleted {
                                actor: *actor,
                                target: *target,
                                skill_id: skill_id.clone(),
                            });
                        }
                    } else {
                        let area = skill.area_targeting().map(|targeting| {
                            self.snapshot_area_cast(*actor, *target, targeting, completes_at_tick)
                                .expect("validated live area caster and target have positions")
                        });
                        self.combatants
                            .get_mut(actor)
                            .expect("live actors have combat state")
                            .cast = Some(ActiveCast {
                            skill_id: skill_id.clone(),
                            target_rule: skill.target(),
                            target: *target,
                            start_position: actor_position,
                            started_at_tick: self.tick,
                            completes_at_tick,
                            interrupt_on_movement: skill.interrupt_on_movement(),
                            area,
                        });
                    }
                }
            }
        }

        self.cancel_invalid_or_moved_casts(&mut combat_events);
        combat_events.extend(std::mem::take(&mut self.pending_combat_events));
        self.refresh_threat_targets();
        if self
            .combat_session
            .finish_tick(&self.world, self.tick, &internal_effects)
        {
            self.cleanup_finished_session(&mut combat_events);
        }
        self.refresh_npc_actor_states();
        Ok(self.result(
            events,
            rejections,
            combat_events,
            combat_rejections,
            internal_effects,
        ))
    }

    pub fn combat_status(&self, actor: EntityId) -> Option<CombatStatus> {
        let entity = self.world.entity(actor)?;
        let state = self.combatants.get(&actor)?;
        let remaining =
            |until: u64| until.saturating_sub(self.tick).min(u64::from(u32::MAX)) as u32;
        Some(CombatStatus {
            current_mp: entity.mana().current_mp(),
            maximum_mp: entity.mana().maximum_mp(),
            cast: state.cast.as_ref().map(|cast| CastProgress {
                skill_id: cast.skill_id.clone(),
                target: cast.target,
                started_at_tick: cast.started_at_tick,
                completes_at_tick: cast.completes_at_tick,
            }),
            global_cooldown_remaining_ticks: remaining(state.gcd_until_tick),
            recovery_remaining_ticks: remaining(state.recovery_until_tick),
            cooldowns: state
                .cooldowns
                .iter()
                .map(|(skill, until)| (skill.clone(), remaining(*until)))
                .collect(),
        })
    }

    /// Returns the core-owned current threat target for this actor.
    pub fn threat_target(&self, actor: EntityId) -> Option<EntityId> {
        self.threat_targets.get(&actor).copied()
    }

    /// Explicit internal diagnostic accessor; adapters should expose only target selection.
    pub fn threat_for_internal(&self, actor: EntityId, target: EntityId) -> u64 {
        self.threats.threat_for(actor, target)
    }

    /// Explicit internal diagnostic snapshot in EntityId order.
    pub fn threat_table_internal(&self, actor: EntityId) -> Vec<(EntityId, u64)> {
        self.threats.table(actor)
    }

    /// Ends this actor's engagement and removes its rows from every other table.
    pub fn clear_engagement(&mut self, actor: EntityId) -> bool {
        let changed = self.threats.clear_actor(actor);
        self.refresh_threat_targets();
        changed
    }

    /// Ends only the relationship between two actors, retaining their other engagements.
    pub fn clear_engagement_pair(&mut self, left: EntityId, right: EntityId) -> bool {
        let changed = self.threats.clear_engagement_pair(left, right);
        self.refresh_threat_targets();
        changed
    }

    /// Explicit demo-only reset for repeated resource-use practice.
    pub fn reset_training_state(&mut self) {
        for entity in self.world.entities() {
            if let Some(health) = self.world.health_mut(entity.id()) {
                health.reset_to_max();
            }
            if let Some(mana) = self.world.mana_mut(entity.id()) {
                mana.reset();
            }
            if let Some(state) = self.combatants.get_mut(&entity.id()) {
                *state = CombatantState::default();
            }
        }
        self.statuses = StatusStore::default();
        self.threats = ThreatStore::default();
        self.threat_targets.clear();
        self.pending_combat_events.clear();
        self.combat_session.reset();
        self.npc_actors.clear();
    }

    fn refresh_threat_targets(&mut self) {
        let mut owners = self.threats.owners();
        owners.extend(self.threat_targets.keys().copied());
        owners.sort_unstable();
        owners.dedup();
        for owner in owners {
            let current = self.threat_targets.get(&owner).copied();
            match self.threats.select_target(&self.world, owner, current) {
                Some(target) => {
                    self.threat_targets.insert(owner, target);
                }
                None => {
                    self.threat_targets.remove(&owner);
                }
            }
        }
    }

    fn decide_npc_actions(
        &mut self,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
    ) -> Vec<CombatRequest> {
        let Some((allies, enemies)) = self.combat_session.rosters() else {
            self.restore_npc_following();
            return Vec::new();
        };
        let allies = allies.to_vec();
        let enemies = enemies.to_vec();
        let mut actor_ids = self.npc_actors.keys().copied().collect::<Vec<_>>();
        actor_ids.sort_by_key(|actor| {
            let role = self
                .npc_actors
                .get(actor)
                .map(|runtime| runtime.assignment.role())
                .unwrap_or(NpcRole::Enemy);
            (npc_role_order(role), *actor)
        });
        let mut requests = Vec::new();

        for actor in actor_ids {
            let Some(mut runtime) = self.npc_actors.get(&actor).cloned() else {
                continue;
            };
            let Some(entity) = self.world.entity(actor) else {
                self.npc_actors.remove(&actor);
                continue;
            };
            if !entity.is_alive() {
                runtime.action = empty_action(
                    runtime.assignment,
                    NpcAiState::KnockedOut,
                    "戦闘不能のため行動停止",
                );
                self.npc_actors.insert(actor, runtime);
                continue;
            }
            let role = runtime.assignment.role();
            let candidates = if role == NpcRole::Enemy {
                &allies
            } else {
                &enemies
            };
            let old_target = runtime.action.target();
            let target_lost = old_target.is_some_and(|target| {
                candidates.contains(&target)
                    && self
                        .world
                        .entity(target)
                        .is_none_or(|entity| !entity.is_alive())
            });
            let current_enemy_target = if role == NpcRole::Enemy {
                if self.threat_target(actor).is_none() {
                    let actor_position = entity.position();
                    let next_target = allies
                        .iter()
                        .filter_map(|target| {
                            let candidate = self.world.entity(*target)?;
                            candidate.is_alive().then_some((
                                actor_position.distance_to(candidate.position()),
                                *target,
                            ))
                        })
                        .min_by(|(left_distance, left_id), (right_distance, right_id)| {
                            left_distance
                                .total_cmp(right_distance)
                                .then_with(|| left_id.cmp(right_id))
                        })
                        .map(|(_, target)| target);
                    if let Some(target) = next_target {
                        self.threats
                            .establish_engagement(&self.world, actor, target);
                        self.refresh_threat_targets();
                    }
                }
                self.threat_target(actor)
            } else {
                None
            };
            let enemy_target_changed = role == NpcRole::Enemy && current_enemy_target != old_target;
            let tank_target = if role == NpcRole::Tank {
                runtime.focus_target
            } else {
                self.npc_actors
                    .values()
                    .filter(|candidate| candidate.assignment.role() == NpcRole::Tank)
                    .filter_map(|candidate| candidate.focus_target)
                    .find(|target| {
                        enemies.contains(target)
                            && self
                                .world
                                .entity(*target)
                                .is_some_and(|target| target.is_alive())
                    })
            };
            let urgent = target_lost || enemy_target_changed;
            if self.tick < runtime.next_decision_tick && !urgent {
                continue;
            }
            let Ok(perception) = self.perception_view(actor) else {
                runtime.action =
                    empty_action(runtime.assignment, NpcAiState::Wait, "自己の感知情報を待機");
                runtime.next_decision_tick = self.tick.saturating_add(NPC_DECISION_INTERVAL_TICKS);
                self.npc_actors.insert(actor, runtime);
                continue;
            };
            let Some(combat_status) = self.combat_status(actor) else {
                runtime.action =
                    empty_action(runtime.assignment, NpcAiState::Wait, "自己の戦闘状態を待機");
                self.npc_actors.insert(actor, runtime);
                continue;
            };
            let profile = content
                .npc_role(role)
                .expect("NPC assignment role is validated at session start");
            let positions = self
                .world
                .entities()
                .into_iter()
                .map(|entity| (entity.id(), entity.position()))
                .collect::<BTreeMap<_, _>>();
            let taunt_required = role == NpcRole::Tank
                && runtime
                    .focus_target
                    .is_some_and(|enemy| self.threat_target(enemy) != Some(actor));
            let defense_status_active = profile.defense_status().is_some_and(|status_id| {
                perception
                    .self_statuses()
                    .iter()
                    .any(|status| status.id() == status_id)
            });
            let decision = decide_npc_action(
                NpcDecisionInput {
                    actor,
                    role,
                    active_session: true,
                    perception: &perception,
                    combat_status: &combat_status,
                    content,
                    positions: &positions,
                    target_candidates: candidates,
                    follow_target: runtime.assignment.follow_target(),
                    tank_target,
                    enemy_threat_target: current_enemy_target,
                    opening_taunt_pending: runtime.opening_taunt_pending,
                    taunt_required,
                    defense_status_active,
                    line_of_sight,
                },
                profile,
            );
            if role == NpcRole::Tank {
                runtime.focus_target = decision.target().filter(|target| enemies.contains(target));
            }
            if let (Some(taunt_skill), Some(CombatRequest::UseSkill { skill_id, .. })) =
                (profile.taunt_skill(), decision.request())
                && taunt_skill == skill_id
            {
                runtime.opening_taunt_pending = false;
            }
            if let Some(request) = decision.request() {
                requests.push(request.clone());
            }
            runtime.action = decision;
            runtime.next_decision_tick = self.tick.saturating_add(NPC_DECISION_INTERVAL_TICKS);
            self.npc_actors.insert(actor, runtime);
        }
        requests
    }

    fn refresh_npc_actor_states(&mut self) {
        let Some((allies, enemies)) = self.combat_session.rosters() else {
            self.restore_npc_following();
            return;
        };
        let allies = allies.to_vec();
        let enemies = enemies.to_vec();
        let selected_targets = self
            .npc_actors
            .keys()
            .copied()
            .map(|actor| (actor, self.threat_target(actor)))
            .collect::<BTreeMap<_, _>>();
        for runtime in self.npc_actors.values_mut() {
            let actor = runtime.assignment.actor();
            if self
                .world
                .entity(actor)
                .is_none_or(|entity| !entity.is_alive())
            {
                runtime.action = empty_action(
                    runtime.assignment,
                    NpcAiState::KnockedOut,
                    "戦闘不能のため行動停止",
                );
                continue;
            }
            if runtime.assignment.role() == NpcRole::Enemy {
                let target = selected_targets
                    .get(&actor)
                    .copied()
                    .flatten()
                    .filter(|target| {
                        allies.contains(target)
                            && self
                                .world
                                .entity(*target)
                                .is_some_and(|entity| entity.is_alive())
                    });
                if target != runtime.action.target() {
                    runtime.action = if let Some(target) = target {
                        action(
                            runtime.assignment,
                            NpcAiState::Approach,
                            Some(target),
                            None,
                            NpcMovementKind::Approach,
                            Some(target),
                            runtime.preferred_range_m,
                            "coreの新しい脅威対象へ移動",
                        )
                    } else {
                        empty_action(
                            runtime.assignment,
                            NpcAiState::Idle,
                            "脅威対象がいないため停止",
                        )
                    };
                    runtime.next_decision_tick = self.tick;
                }
            } else if let Some(target) = runtime.focus_target
                && (!enemies.contains(&target)
                    || self
                        .world
                        .entity(target)
                        .is_none_or(|entity| !entity.is_alive()))
            {
                runtime.focus_target = None;
                runtime.action = empty_action(
                    runtime.assignment,
                    NpcAiState::Wait,
                    "対象のKO/消失を確認し停止",
                );
                runtime.next_decision_tick = self.tick.saturating_add(1);
            }
        }
    }

    fn cancel_session_casts(&mut self, combat_events: &mut Vec<CombatEvent>) {
        let actors = if let Some((allies, enemies)) = self.combat_session.rosters() {
            allies.iter().chain(enemies).copied().collect::<Vec<_>>()
        } else {
            self.combat_session
                .report()
                .map(|report| {
                    report
                        .actor_reports()
                        .map(|actor| actor.actor())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        };
        for actor in actors {
            if let Some(cast) = self
                .combatants
                .get_mut(&actor)
                .and_then(|state| state.cast.take())
            {
                combat_events.push(CombatEvent::CastCancelled {
                    actor,
                    target: cast.target,
                    skill_id: cast.skill_id,
                    reason: CastCancelReason::SessionEnded,
                });
            }
        }
    }

    fn cleanup_finished_session(&mut self, combat_events: &mut Vec<CombatEvent>) {
        let actors = self
            .combat_session
            .report()
            .map(|report| {
                report
                    .actor_reports()
                    .map(|actor| actor.actor())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        self.cancel_session_casts(combat_events);
        for actor in actors {
            self.threats.clear_actor(actor);
        }
        self.refresh_threat_targets();
        self.restore_npc_following();
    }

    fn restore_npc_following(&mut self) {
        for runtime in self.npc_actors.values_mut() {
            runtime.focus_target = None;
            runtime.opening_taunt_pending = false;
            let actor_alive = self
                .world
                .entity(runtime.assignment.actor())
                .is_some_and(|entity| entity.is_alive());
            runtime.action = if !actor_alive {
                empty_action(
                    runtime.assignment,
                    NpcAiState::KnockedOut,
                    "戦闘不能のため行動停止",
                )
            } else {
                let target_alive = runtime
                    .assignment
                    .follow_target()
                    .and_then(|target| self.world.entity(target))
                    .is_some_and(|target| target.is_alive());
                idle_or_follow_action(runtime.assignment, target_alive)
            };
            runtime.next_decision_tick = self.tick.saturating_add(NPC_DECISION_INTERVAL_TICKS);
        }
    }

    fn record_health_transition(
        &mut self,
        actor: EntityId,
        hp_before: u32,
        hp_after: u32,
        reviver: Option<EntityId>,
        reportable: bool,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) {
        match (hp_before > 0, hp_after > 0) {
            (true, false) => {
                if reportable {
                    self.combat_session.record_knockout(actor);
                }
                self.cleanup_actor_state(actor, internal_effects);
                self.interrupt_casts_for_knockout(actor);
                self.pending_combat_events
                    .push(CombatEvent::KnockedOut { actor });
            }
            (false, true) => {
                if let Some(source) = reviver {
                    self.pending_combat_events.push(CombatEvent::Revived {
                        source,
                        target: actor,
                    });
                }
            }
            _ => {}
        }
    }

    fn interrupt_casts_for_knockout(&mut self, actor: EntityId) {
        let mut cancelled = Vec::new();
        if let Some(cast) = self
            .combatants
            .get_mut(&actor)
            .and_then(|state| state.cast.take())
        {
            cancelled.push(CombatEvent::CastCancelled {
                actor,
                target: cast.target,
                skill_id: cast.skill_id,
                reason: CastCancelReason::ActorDead,
            });
        }

        for (&caster, state) in &mut self.combatants {
            if caster == actor
                || !state.cast.as_ref().is_some_and(|cast| {
                    cast.target == actor
                        && cast.area.is_none()
                        && cast.target_rule != TargetRule::FriendlyKnockedOut
                })
            {
                continue;
            }
            if let Some(cast) = state.cast.take() {
                cancelled.push(CombatEvent::CastCancelled {
                    actor: caster,
                    target: actor,
                    skill_id: cast.skill_id,
                    reason: CastCancelReason::TargetUnavailable,
                });
            }
        }
        self.pending_combat_events.extend(cancelled);
    }

    fn advance_tick_number(&mut self) -> Result<(), SimulationError> {
        self.tick = self
            .tick
            .checked_add(1)
            .ok_or(SimulationError::TickOverflow)?;
        Ok(())
    }

    fn apply_diagnostic_commands(
        &mut self,
        commands: &[DiagnosticCommand],
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> (Vec<SimulationEvent>, Vec<RejectedCommand>) {
        let mut events = Vec::new();
        let mut rejections = Vec::new();
        for (command_index, command) in commands.iter().copied().enumerate() {
            let target = command.target();
            if command.amount() == 0 {
                rejections.push(RejectedCommand {
                    command_index,
                    target,
                    reason: RejectionReason::ZeroAmount,
                });
                continue;
            }
            if self.world.health_mut(target).is_none() {
                rejections.push(RejectedCommand {
                    command_index,
                    target,
                    reason: RejectionReason::UnknownEntity,
                });
                continue;
            }
            match command {
                DiagnosticCommand::Damage { amount, .. } => {
                    let (hp_before, effective, hp_after) = {
                        let health = self
                            .world
                            .health_mut(target)
                            .expect("target existence was checked");
                        let hp_before = health.current_hp();
                        let effective = health.apply_damage(amount);
                        (hp_before, effective, health.current_hp())
                    };
                    if effective > 0 {
                        events.push(SimulationEvent::Damaged {
                            target,
                            requested: amount,
                            effective,
                        });
                    }
                    self.record_health_transition(
                        target,
                        hp_before,
                        hp_after,
                        None,
                        false,
                        internal_effects,
                    );
                }
                DiagnosticCommand::Heal { amount, .. } => {
                    let outcome = self
                        .world
                        .health_mut(target)
                        .expect("target existence was checked")
                        .apply_healing(amount);
                    if outcome.effective() > 0 {
                        events.push(SimulationEvent::Healed {
                            target,
                            hp_before: outcome.hp_before(),
                            hp_after: outcome.hp_after(),
                            requested: amount,
                            effective: outcome.effective(),
                            overheal: outcome.overheal(),
                        });
                    }
                }
            }
        }
        (events, rejections)
    }

    fn result(
        &self,
        events: Vec<SimulationEvent>,
        rejections: Vec<RejectedCommand>,
        combat_events: Vec<CombatEvent>,
        combat_rejections: Vec<RejectedCombatRequest>,
        internal_effects: Vec<InternalEffectEvent>,
    ) -> TickResult {
        TickResult {
            snapshot: self.snapshot(),
            events,
            rejections,
            combat_events,
            combat_rejections,
            internal_effects,
        }
    }
}

fn rejected(
    request_index: usize,
    actor: EntityId,
    target: Option<EntityId>,
    skill_id: Option<String>,
    reason: CombatRejectionReason,
) -> RejectedCombatRequest {
    RejectedCombatRequest {
        request_index,
        actor,
        target,
        skill_id,
        reason,
    }
}

const fn npc_role_order(role: NpcRole) -> u8 {
    match role {
        NpcRole::Tank => 0,
        NpcRole::Melee => 1,
        NpcRole::Mage => 2,
        NpcRole::Enemy => 3,
    }
}

impl Default for Simulation {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clear_los(source: EntityId, target: EntityId) -> LineOfSightResults {
        let mut line_of_sight = LineOfSightResults::new();
        line_of_sight.clear(source, target);
        line_of_sight
    }

    #[test]
    fn tick_overflow_rejects_the_whole_tick_without_applying_diagnostic_commands() {
        let mut simulation = Simulation::new();
        let target = simulation.spawn_entity(Health::new(50, 100)).unwrap();
        simulation.tick = u64::MAX;
        let before = simulation.snapshot();

        assert_eq!(
            simulation.advance_diagnostic_tick(&[DiagnosticCommand::Damage { target, amount: 10 }]),
            Err(SimulationError::TickOverflow)
        );
        assert_eq!(simulation.snapshot(), before);
    }

    #[test]
    fn cast_rechecks_mana_at_completion_without_spending_cooldown_or_recovery() {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        let target = simulation
            .spawn_entity_with_state(
                Health::new(50, 100),
                Mana::default(),
                Faction::Ally,
                WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        let line_of_sight = clear_los(actor, target);

        simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(actor, target, "basic_heal")],
                &line_of_sight,
            )
            .unwrap();
        for _ in 0..19 {
            simulation
                .advance_combat_tick(&content, &[], &line_of_sight)
                .unwrap();
        }
        simulation
            .world
            .mana_mut(actor)
            .expect("actor remains in world")
            .set_current(0);

        let result = simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();

        assert_eq!(simulation.tick(), 21);
        assert_eq!(simulation.world.entity(target).unwrap().current_hp(), 50);
        assert_eq!(simulation.combat_status(actor).unwrap().current_mp(), 0);
        assert_eq!(
            simulation
                .combat_status(actor)
                .unwrap()
                .cooldown_remaining_ticks("basic_heal"),
            0
        );
        assert_eq!(
            simulation
                .combat_status(actor)
                .unwrap()
                .recovery_remaining_ticks(),
            0
        );
        assert!(
            result
                .combat_events()
                .contains(&CombatEvent::CastCancelled {
                    actor,
                    target,
                    skill_id: "basic_heal".into(),
                    reason: CastCancelReason::InvalidAtCompletion(
                        CombatRejectionReason::NotEnoughMana
                    ),
                })
        );
    }

    #[test]
    fn revive_rechecks_mana_at_completion_without_spending_cooldown() {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        let target = simulation
            .spawn_entity_with_state(
                Health::new(0, 100),
                Mana::new(0, 100),
                Faction::Ally,
                WorldPosition::try_new(3.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        let line_of_sight = clear_los(actor, target);

        let start = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill(actor, target, "resurrection")],
                &line_of_sight,
            )
            .unwrap();
        assert!(start.combat_events().contains(&CombatEvent::CastStarted {
            actor,
            target,
            skill_id: "resurrection".into(),
            completes_at_tick: 61,
        }));
        for _ in 0..59 {
            simulation
                .advance_combat_tick(&content, &[], &line_of_sight)
                .unwrap();
        }
        simulation
            .world
            .mana_mut(actor)
            .expect("actor remains in world")
            .set_current(0);

        let result = simulation
            .advance_combat_tick(&content, &[], &line_of_sight)
            .unwrap();

        assert_eq!(simulation.world.entity(target).unwrap().current_hp(), 0);
        assert_eq!(simulation.combat_status(actor).unwrap().current_mp(), 0);
        assert_eq!(
            simulation
                .combat_status(actor)
                .unwrap()
                .cooldown_remaining_ticks("resurrection"),
            0
        );
        assert!(
            result
                .combat_events()
                .contains(&CombatEvent::CastCancelled {
                    actor,
                    target,
                    skill_id: "resurrection".into(),
                    reason: CastCancelReason::InvalidAtCompletion(
                        CombatRejectionReason::NotEnoughMana,
                    ),
                })
        );
    }
}
