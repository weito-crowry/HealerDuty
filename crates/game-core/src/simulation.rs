use std::collections::BTreeMap;

use crate::space::evaluate_target_space;
use crate::{
    ContentPack, EntityId, EntityIdOverflow, EntitySnapshot, Faction, Health, LineOfSight,
    LineOfSightResults, Mana, PerceivedEntity, PerceivedEvent, PerceivedEventKind, PerceptionError,
    PerceptionView, PositionCommitError, SenseLevel, SkillEffect, SpaceQuery, SpatialQueryError,
    SpatialQueryResult, TargetRule, WorldPosition, WorldState,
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
    InvalidAtCompletion(CombatRejectionReason),
}

impl std::fmt::Display for CastCancelReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Manual => formatter.write_str("manual"),
            Self::Movement => formatter.write_str("movement"),
            Self::ActorDead => formatter.write_str("actor_dead"),
            Self::TargetUnavailable => formatter.write_str("target_unavailable"),
            Self::InvalidAtCompletion(reason) => write!(formatter, "{reason}"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CombatEvent {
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
    target: EntityId,
    start_position: WorldPosition,
    started_at_tick: u64,
    completes_at_tick: u64,
    interrupt_on_movement: bool,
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
}

impl Simulation {
    pub fn new() -> Self {
        Self {
            world: WorldState::new(),
            tick: 0,
            sense_levels: BTreeMap::new(),
            combatants: BTreeMap::new(),
            pending_combat_events: Vec::new(),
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
        Ok(PerceptionView::from_world(
            observer,
            sense_level,
            &self.world,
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

    /// Applies Phase 1 raw effects through the explicit diagnostic path.
    pub fn advance_diagnostic_tick(
        &mut self,
        commands: &[DiagnosticCommand],
    ) -> Result<TickResult, SimulationError> {
        self.advance_tick_number()?;
        let (events, rejections) = self.apply_diagnostic_commands(commands);
        Ok(self.result(events, rejections, Vec::new(), Vec::new()))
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
        self.advance_tick_number()?;
        let mut events = Vec::new();
        let mut combat_events = std::mem::take(&mut self.pending_combat_events);
        let mut combat_rejections = Vec::new();

        self.cancel_invalid_or_moved_casts(&mut combat_events);
        self.complete_due_casts(content, line_of_sight, &mut events, &mut combat_events);
        let (diagnostic_events, rejections) = self.apply_diagnostic_commands(diagnostics);
        events.extend(diagnostic_events);

        for (request_index, request) in requests.iter().enumerate() {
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
                        self.combatants
                            .get_mut(actor)
                            .expect("live actors have combat state")
                            .cast = Some(ActiveCast {
                            skill_id: skill_id.clone(),
                            target: *target,
                            start_position: actor_position,
                            started_at_tick: self.tick,
                            completes_at_tick,
                            interrupt_on_movement: skill.interrupt_on_movement(),
                        });
                    }
                }
            }
        }

        Ok(self.result(events, rejections, combat_events, combat_rejections))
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
        self.pending_combat_events.clear();
    }

    fn validate_skill_request(
        &self,
        actor: EntityId,
        target: EntityId,
        skill_id: &str,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        check_readiness: bool,
    ) -> Result<(), CombatRejectionReason> {
        let actor_entity = self
            .world
            .entity(actor)
            .ok_or(CombatRejectionReason::UnknownActor)?;
        if !actor_entity.is_alive() {
            return Err(CombatRejectionReason::ActorDead);
        }
        let target_entity = self
            .world
            .entity(target)
            .ok_or(CombatRejectionReason::UnknownTarget)?;
        if !target_entity.is_alive() {
            return Err(CombatRejectionReason::TargetDead);
        }
        let skill = content
            .skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        let target_is_valid = match skill.target() {
            TargetRule::SelfOnly => actor == target,
            TargetRule::Friendly => actor_entity
                .faction()
                .is_friendly_to(target_entity.faction()),
            TargetRule::Hostile => actor_entity
                .faction()
                .is_hostile_to(target_entity.faction()),
        };
        if !target_is_valid {
            return Err(CombatRejectionReason::InvalidTarget);
        }
        if actor_entity
            .position()
            .distance_to(target_entity.position())
            > f64::from(skill.range_m())
        {
            return Err(CombatRejectionReason::OutOfRange);
        }
        if skill.requires_line_of_sight() && actor != target {
            match line_of_sight.get(actor, target) {
                None => return Err(CombatRejectionReason::LineOfSightUnavailable),
                Some(LineOfSight::Blocked) => {
                    return Err(CombatRejectionReason::LineOfSightBlocked);
                }
                Some(LineOfSight::Clear) => {}
                Some(LineOfSight::NotQueried) => {
                    return Err(CombatRejectionReason::LineOfSightUnavailable);
                }
            }
        }
        if actor_entity.mana().current_mp() < skill.mana_cost() {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        if check_readiness {
            let state = self
                .combatants
                .get(&actor)
                .ok_or(CombatRejectionReason::UnknownActor)?;
            if state.cast.is_some() {
                return Err(CombatRejectionReason::AlreadyCasting);
            }
            if self.tick < state.gcd_until_tick {
                return Err(CombatRejectionReason::GlobalCooldown);
            }
            if self.tick < state.recovery_until_tick {
                return Err(CombatRejectionReason::Recovery);
            }
            if state
                .cooldowns
                .get(skill_id)
                .is_some_and(|until| self.tick < *until)
            {
                return Err(CombatRejectionReason::Cooldown);
            }
        }
        Ok(())
    }

    fn cancel_invalid_or_moved_casts(&mut self, events: &mut Vec<CombatEvent>) {
        let actors: Vec<_> = self.combatants.keys().copied().collect();
        for actor in actors {
            let Some(cast) = self
                .combatants
                .get(&actor)
                .and_then(|state| state.cast.as_ref())
                .cloned()
            else {
                continue;
            };
            let reason = match self.world.entity(actor) {
                None => Some(CastCancelReason::ActorDead),
                Some(entity) if !entity.is_alive() => Some(CastCancelReason::ActorDead),
                _ if self
                    .world
                    .entity(cast.target)
                    .is_none_or(|target| !target.is_alive()) =>
                {
                    Some(CastCancelReason::TargetUnavailable)
                }
                Some(entity)
                    if cast.interrupt_on_movement
                        && entity.position().distance_to(cast.start_position)
                            >= CAST_MOVEMENT_INTERRUPT_DISTANCE_M =>
                {
                    Some(CastCancelReason::Movement)
                }
                _ => None,
            };
            if let Some(reason) = reason
                && let Some(active) = self
                    .combatants
                    .get_mut(&actor)
                    .and_then(|state| state.cast.take())
            {
                events.push(CombatEvent::CastCancelled {
                    actor,
                    target: active.target,
                    skill_id: active.skill_id,
                    reason,
                });
            }
        }
    }

    fn complete_due_casts(
        &mut self,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        events: &mut Vec<SimulationEvent>,
        combat_events: &mut Vec<CombatEvent>,
    ) {
        let actors: Vec<_> = self.combatants.keys().copied().collect();
        for actor in actors {
            let due = self
                .combatants
                .get(&actor)
                .and_then(|state| state.cast.as_ref())
                .is_some_and(|cast| cast.completes_at_tick <= self.tick);
            if !due {
                continue;
            }
            let Some(cast) = self
                .combatants
                .get_mut(&actor)
                .and_then(|state| state.cast.take())
            else {
                continue;
            };
            match self.resolve_skill(
                actor,
                cast.target,
                &cast.skill_id,
                content,
                line_of_sight,
                events,
            ) {
                Ok(()) => combat_events.push(CombatEvent::CastCompleted {
                    actor,
                    target: cast.target,
                    skill_id: cast.skill_id,
                }),
                Err(reason) => combat_events.push(CombatEvent::CastCancelled {
                    actor,
                    target: cast.target,
                    skill_id: cast.skill_id,
                    reason: CastCancelReason::InvalidAtCompletion(reason),
                }),
            }
        }
    }

    fn resolve_skill(
        &mut self,
        actor: EntityId,
        target: EntityId,
        skill_id: &str,
        content: &ContentPack,
        line_of_sight: &LineOfSightResults,
        events: &mut Vec<SimulationEvent>,
    ) -> Result<(), CombatRejectionReason> {
        self.validate_skill_request(actor, target, skill_id, content, line_of_sight, false)?;
        let skill = content
            .skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        let effect = content
            .effect_for_skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        if !self
            .world
            .mana_mut(actor)
            .expect("live actor has mana")
            .consume(skill.mana_cost())
        {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        match effect {
            SkillEffect::Damage { amount } => {
                let effective = self
                    .world
                    .health_mut(target)
                    .expect("live target has health")
                    .apply_damage(amount);
                events.push(SimulationEvent::Damaged {
                    target,
                    requested: amount,
                    effective,
                });
            }
            SkillEffect::Heal { amount } => {
                let outcome = self
                    .world
                    .health_mut(target)
                    .expect("live target has health")
                    .apply_healing(amount);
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
        let state = self
            .combatants
            .get_mut(&actor)
            .expect("live actor has combat state");
        state.cooldowns.insert(
            skill_id.to_owned(),
            self.tick.saturating_add(u64::from(skill.cooldown_ticks())),
        );
        state.recovery_until_tick = self.tick.saturating_add(u64::from(skill.recovery_ticks()));
        Ok(())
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
            let Some(health) = self.world.health_mut(target) else {
                rejections.push(RejectedCommand {
                    command_index,
                    target,
                    reason: RejectionReason::UnknownEntity,
                });
                continue;
            };
            match command {
                DiagnosticCommand::Damage { amount, .. } => {
                    let effective = health.apply_damage(amount);
                    if effective > 0 {
                        events.push(SimulationEvent::Damaged {
                            target,
                            requested: amount,
                            effective,
                        });
                    }
                }
                DiagnosticCommand::Heal { amount, .. } => {
                    let outcome = health.apply_healing(amount);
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
    ) -> TickResult {
        TickResult {
            snapshot: self.snapshot(),
            events,
            rejections,
            combat_events,
            combat_rejections,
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
}
