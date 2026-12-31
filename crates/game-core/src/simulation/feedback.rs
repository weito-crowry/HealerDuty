use std::collections::BTreeSet;

use crate::content::StatusModifier;
use crate::formulas::pre_renewal::NormalAttackKind;
use crate::{
    CombatRejectionReason, ContentPack, EntityId, ObservationTier, PerceptionAxis, PerceptionError,
    PerceptionSettings, StatusClassification, StatusDefinition,
};

use super::{CastCancelReason, CombatEvent, InternalEffectEvent, Simulation, TickResult};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CombatFeedbackKind {
    Damage,
    Heal,
    ShieldAbsorbed,
    StatusApplied,
    StatusRemoved,
    Cleansed,
    ThreatChanged,
    KnockedOut,
    Revived,
    CastStarted,
    CastCompleted,
    CastCancelled,
    RequestRejected,
    ManaSpent,
    ManaRestored,
    BossPhaseChanged,
    NormalAttack,
    AttackBlocked,
    GroundUnitPlaced,
    WarpMemoRegistered,
}

impl CombatFeedbackKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Damage => "damage",
            Self::Heal => "heal",
            Self::ShieldAbsorbed => "shield_absorbed",
            Self::StatusApplied => "status_applied",
            Self::StatusRemoved => "status_removed",
            Self::Cleansed => "cleansed",
            Self::ThreatChanged => "threat_changed",
            Self::KnockedOut => "knocked_out",
            Self::Revived => "revived",
            Self::CastStarted => "cast_started",
            Self::CastCompleted => "cast_completed",
            Self::CastCancelled => "cast_cancelled",
            Self::RequestRejected => "request_rejected",
            Self::ManaSpent => "mana_spent",
            Self::ManaRestored => "mana_restored",
            Self::BossPhaseChanged => "boss_phase_changed",
            Self::NormalAttack => "normal_attack",
            Self::AttackBlocked => "attack_blocked",
            Self::GroundUnitPlaced => "ground_unit_placed",
            Self::WarpMemoRegistered => "warp_memo_registered",
        }
    }
}

/// Event-time projection for an observer. Optional fields are absent when not permitted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerceivedCombatEvent {
    sequence: u32,
    kind: CombatFeedbackKind,
    source: Option<EntityId>,
    target: Option<EntityId>,
    skill_id: Option<String>,
    skill_name: Option<String>,
    status_id: Option<String>,
    status_name: Option<String>,
    classification: Option<StatusClassification>,
    amount: Option<u32>,
    effective_hp_amount: Option<u32>,
    mana_amount: Option<u32>,
    overheal: Option<u32>,
    remaining_ticks: Option<u64>,
    stacks: Option<u8>,
    remaining_shield: Option<u64>,
    threat_previous: Option<u64>,
    threat_current: Option<u64>,
    cancel_reason: Option<CastCancelReason>,
    rejection_reason: Option<CombatRejectionReason>,
    phase_name: Option<String>,
    attack_kind: Option<NormalAttackKind>,
}

impl PerceivedCombatEvent {
    /// Stable order within one projected tick. The tick itself is not included in gameplay data.
    pub const fn sequence(&self) -> u32 {
        self.sequence
    }

    pub const fn kind(&self) -> CombatFeedbackKind {
        self.kind
    }

    pub const fn source(&self) -> Option<EntityId> {
        self.source
    }

    pub const fn target(&self) -> Option<EntityId> {
        self.target
    }

    pub fn skill_id(&self) -> Option<&str> {
        self.skill_id.as_deref()
    }

    pub fn skill_name(&self) -> Option<&str> {
        self.skill_name.as_deref()
    }

    pub fn status_id(&self) -> Option<&str> {
        self.status_id.as_deref()
    }

    pub fn status_name(&self) -> Option<&str> {
        self.status_name.as_deref()
    }

    pub const fn classification(&self) -> Option<StatusClassification> {
        self.classification
    }

    /// Applied HP damage/healing or another tier-authorized numeric effect.
    pub const fn amount(&self) -> Option<u32> {
        self.amount
    }

    /// Applied HP change for a target already present in this observer's combat feedback projection.
    /// The Godot presentation still applies actor, camera, viewport, and occlusion visibility checks.
    /// This is event feedback only; current HP, maximum HP, overheal, and HP projection remain tier-gated.
    pub const fn effective_hp_amount(&self) -> Option<u32> {
        self.effective_hp_amount
    }

    pub const fn mana_amount(&self) -> Option<u32> {
        self.mana_amount
    }

    pub const fn overheal(&self) -> Option<u32> {
        self.overheal
    }

    pub const fn remaining_ticks(&self) -> Option<u64> {
        self.remaining_ticks
    }

    pub const fn stacks(&self) -> Option<u8> {
        self.stacks
    }

    pub const fn remaining_shield(&self) -> Option<u64> {
        self.remaining_shield
    }

    pub const fn threat_previous(&self) -> Option<u64> {
        self.threat_previous
    }

    pub const fn threat_current(&self) -> Option<u64> {
        self.threat_current
    }

    pub const fn cancel_reason(&self) -> Option<CastCancelReason> {
        self.cancel_reason
    }

    pub const fn rejection_reason(&self) -> Option<CombatRejectionReason> {
        self.rejection_reason
    }

    pub fn phase_name(&self) -> Option<&str> {
        self.phase_name.as_deref()
    }

    pub const fn attack_kind(&self) -> Option<NormalAttackKind> {
        self.attack_kind
    }
}

struct FeedbackDraft {
    kind: CombatFeedbackKind,
    source: Option<EntityId>,
    target: Option<EntityId>,
    skill_id: Option<String>,
    skill_name: Option<String>,
    status_id: Option<String>,
    status_name: Option<String>,
    classification: Option<StatusClassification>,
    amount: Option<u32>,
    effective_hp_amount: Option<u32>,
    mana_amount: Option<u32>,
    overheal: Option<u32>,
    remaining_ticks: Option<u64>,
    stacks: Option<u8>,
    remaining_shield: Option<u64>,
    threat_previous: Option<u64>,
    threat_current: Option<u64>,
    cancel_reason: Option<CastCancelReason>,
    rejection_reason: Option<CombatRejectionReason>,
    phase_name: Option<String>,
    attack_kind: Option<NormalAttackKind>,
}

impl FeedbackDraft {
    fn new(kind: CombatFeedbackKind) -> Self {
        Self {
            kind,
            source: None,
            target: None,
            skill_id: None,
            skill_name: None,
            status_id: None,
            status_name: None,
            classification: None,
            amount: None,
            effective_hp_amount: None,
            mana_amount: None,
            overheal: None,
            remaining_ticks: None,
            stacks: None,
            remaining_shield: None,
            threat_previous: None,
            threat_current: None,
            cancel_reason: None,
            rejection_reason: None,
            phase_name: None,
            attack_kind: None,
        }
    }
}

impl Simulation {
    /// Projects one tick once for an observer using that result's saved tier settings.
    /// `SimulationEvent` is deliberately not used: it contains the same HP effects as
    /// `InternalEffectEvent` and also carries raw diagnostic HP changes.
    pub fn project_combat_feedback(
        &self,
        observer: EntityId,
        result: &TickResult,
        content: &ContentPack,
    ) -> Result<Vec<PerceivedCombatEvent>, PerceptionError> {
        let settings = result
            .observer_settings
            .get(&observer)
            .copied()
            .ok_or(PerceptionError::UnknownObserver(observer))?;
        let visible = result
            .snapshot
            .entities
            .iter()
            .map(|entity| entity.id())
            .collect::<BTreeSet<_>>();
        let mut events = Vec::new();
        let mut status_seen = BTreeSet::new();
        let cleansed_sources = result
            .internal_effects
            .iter()
            .filter_map(|event| match event {
                InternalEffectEvent::Cleansed {
                    target,
                    status_source,
                    status_id,
                    ..
                } => Some((*target, status_source, status_id.as_str())),
                _ => None,
            })
            .map(|(target, status_source, status_id)| {
                (target, *status_source, status_id.to_owned())
            })
            .collect::<BTreeSet<_>>();

        // Cast starts precede the effect list in this stable tick-local projection order.
        for event in &result.combat_events {
            match event {
                CombatEvent::CastStarted {
                    actor,
                    target,
                    skill_id,
                    ..
                } => {
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::CastStarted);
                    draft.source = visible_id(*actor, &visible);
                    draft.target = visible_id(*target, &visible);
                    add_known_skill(&mut draft, observer, *actor, skill_id, content);
                    push(&mut events, draft);
                }
                CombatEvent::GroundUnitPlaced {
                    actor, skill_id, ..
                } => {
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::GroundUnitPlaced);
                    draft.source = visible_id(*actor, &visible);
                    add_known_skill(&mut draft, observer, *actor, skill_id, content);
                    push(&mut events, draft);
                }
                CombatEvent::WarpMemoRegistered { actor, .. } if *actor == observer => {
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::WarpMemoRegistered);
                    draft.source = visible_id(*actor, &visible);
                    add_known_skill(&mut draft, observer, *actor, "al_warp", content);
                    push(&mut events, draft);
                }
                _ => {}
            }
        }

        for event in &result.internal_effects {
            match event {
                InternalEffectEvent::Damage {
                    source,
                    target,
                    skill_id,
                    status_id,
                    effective,
                    ..
                } => {
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::Damage);
                    draft.source = visible_id(*source, &visible);
                    draft.target = Some(target_id);
                    draft.effective_hp_amount = Some(*effective);
                    if can_observe_hp(observer, *target, settings) {
                        draft.amount = Some(*effective);
                    }
                    add_known_skill(
                        &mut draft,
                        observer,
                        *source,
                        skill_id.as_deref().unwrap_or(""),
                        content,
                    );
                    if let Some(status_id) = status_id
                        && can_observe_status(observer, *target, settings)
                    {
                        add_status_name(&mut draft, content.status(status_id), status_id);
                    }
                    push(&mut events, draft);
                }
                InternalEffectEvent::Heal {
                    source,
                    target,
                    skill_id,
                    effective,
                    overheal,
                    ..
                } => {
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::Heal);
                    draft.source = visible_id(*source, &visible);
                    draft.target = Some(target_id);
                    draft.effective_hp_amount = Some(*effective);
                    if can_observe_hp(observer, *target, settings) {
                        draft.amount = Some(*effective);
                        draft.overheal = Some(*overheal);
                    }
                    add_known_skill(
                        &mut draft,
                        observer,
                        *source,
                        skill_id.as_deref().unwrap_or(""),
                        content,
                    );
                    push(&mut events, draft);
                }
                InternalEffectEvent::StatusApplied {
                    source,
                    target,
                    skill_id,
                    status_id,
                    classification,
                    stacks,
                } => {
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    if !keep_status_event(
                        &mut status_seen,
                        CombatFeedbackKind::StatusApplied,
                        observer,
                        *target,
                        status_id,
                        settings,
                    ) {
                        continue;
                    }
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::StatusApplied);
                    draft.target = Some(target_id);
                    if can_observe_status(observer, *target, settings) {
                        draft.classification = Some(*classification);
                        add_status_name(&mut draft, content.status(status_id), status_id);
                    }
                    if observer == *target
                        || settings.tier(PerceptionAxis::Statuses) == ObservationTier::Precise
                    {
                        if let Some(definition) = content.status(status_id) {
                            draft.remaining_ticks = Some(u64::from(definition.duration_ticks()));
                            draft.remaining_shield = shield_at_application(definition, *stacks);
                        }
                        draft.stacks = Some(*stacks);
                    }
                    add_known_skill(
                        &mut draft,
                        observer,
                        *source,
                        skill_id.as_deref().unwrap_or(""),
                        content,
                    );
                    push(&mut events, draft);
                }
                InternalEffectEvent::StatusRemoved {
                    source,
                    status_source,
                    target,
                    skill_id,
                    status_id,
                } => {
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    if status_source.is_some_and(|status_source| {
                        cleansed_sources.contains(&(*target, status_source, status_id.clone()))
                    }) {
                        continue;
                    }
                    if !keep_status_event(
                        &mut status_seen,
                        CombatFeedbackKind::StatusRemoved,
                        observer,
                        *target,
                        status_id,
                        settings,
                    ) {
                        continue;
                    }
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::StatusRemoved);
                    draft.target = Some(target_id);
                    if can_observe_status(observer, *target, settings) {
                        add_status_name(&mut draft, content.status(status_id), status_id);
                    }
                    add_known_skill(
                        &mut draft,
                        observer,
                        *source,
                        skill_id.as_deref().unwrap_or(""),
                        content,
                    );
                    push(&mut events, draft);
                }
                InternalEffectEvent::ManaSpent { actor, amount } => {
                    if *actor != observer
                        && settings.tier(PerceptionAxis::Mana) != ObservationTier::Precise
                    {
                        continue;
                    }
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::ManaSpent);
                    draft.source = visible_id(*actor, &visible);
                    draft.amount = Some(*amount);
                    push(&mut events, draft);
                }
                InternalEffectEvent::ManaRestored {
                    source,
                    target,
                    skill_id,
                    effective,
                    ..
                } => {
                    if *target != observer
                        && settings.tier(PerceptionAxis::Mana) != ObservationTier::Precise
                    {
                        continue;
                    }
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::ManaRestored);
                    draft.source = visible_id(*source, &visible);
                    draft.target = Some(target_id);
                    draft.amount = Some(*effective);
                    add_known_skill(
                        &mut draft,
                        observer,
                        *source,
                        skill_id.as_deref().unwrap_or(""),
                        content,
                    );
                    push(&mut events, draft);
                }
                InternalEffectEvent::ShieldAbsorbed {
                    target,
                    status_id,
                    amount,
                    ..
                } => {
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::ShieldAbsorbed);
                    draft.target = Some(target_id);
                    if can_observe_status(observer, *target, settings) {
                        add_status_name(&mut draft, content.status(status_id), status_id);
                    }
                    if observer == *target
                        || settings.tier(PerceptionAxis::Statuses) == ObservationTier::Precise
                    {
                        draft.amount = Some(*amount);
                    }
                    push(&mut events, draft);
                }
                InternalEffectEvent::Cleansed {
                    source,
                    target,
                    status_id,
                    ..
                } => {
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    if !keep_status_event(
                        &mut status_seen,
                        CombatFeedbackKind::Cleansed,
                        observer,
                        *target,
                        status_id,
                        settings,
                    ) {
                        continue;
                    }
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::Cleansed);
                    draft.source = (*source == observer)
                        .then(|| visible_id(*source, &visible))
                        .flatten();
                    draft.target = Some(target_id);
                    if can_observe_status(observer, *target, settings) {
                        add_status_name(&mut draft, content.status(status_id), status_id);
                    }
                    push(&mut events, draft);
                }
                InternalEffectEvent::ThreatModified {
                    source,
                    target,
                    previous,
                    current,
                    ..
                } => {
                    let tier = settings.tier(PerceptionAxis::Threat);
                    if tier == ObservationTier::None {
                        continue;
                    }
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::ThreatChanged);
                    draft.source = (*source == observer)
                        .then(|| visible_id(*source, &visible))
                        .flatten();
                    draft.target = Some(target_id);
                    if tier == ObservationTier::Precise {
                        draft.threat_previous = Some(*previous);
                        draft.threat_current = Some(*current);
                    }
                    push(&mut events, draft);
                }
                InternalEffectEvent::AttackBlocked {
                    source,
                    target,
                    skill_id,
                    ground_skill_id,
                } => {
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::AttackBlocked);
                    draft.source = visible_id(*source, &visible);
                    draft.target = Some(target_id);
                    add_known_skill(
                        &mut draft,
                        observer,
                        *source,
                        skill_id.as_deref().unwrap_or(ground_skill_id),
                        content,
                    );
                    push(&mut events, draft);
                }
                InternalEffectEvent::ReviveApplied {
                    source,
                    target,
                    skill_id,
                    hp_restored,
                    mp_restored,
                } => {
                    let Some(target_id) = visible_id(*target, &visible) else {
                        continue;
                    };
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::Revived);
                    draft.source = visible_id(*source, &visible);
                    draft.target = Some(target_id);
                    draft.effective_hp_amount = Some(*hp_restored);
                    if can_observe_hp(observer, *target, settings) {
                        draft.amount = Some(*hp_restored);
                    }
                    if can_observe_mana(observer, *target, settings) {
                        draft.mana_amount = Some(*mp_restored);
                    }
                    add_known_skill(&mut draft, observer, *source, skill_id, content);
                    push(&mut events, draft);
                }
            }
        }

        // KO is public only when an ordinary core effect caused it. Raw diagnostic
        // SimulationEvent damage is excluded from feedback and has no InternalEffect Damage.
        for event in &result.combat_events {
            match event {
                CombatEvent::NormalAttackResolved {
                    actor,
                    target,
                    kind,
                    effective_damage,
                } => {
                    if let Some(target_id) = visible_id(*target, &visible) {
                        let mut draft = FeedbackDraft::new(CombatFeedbackKind::NormalAttack);
                        draft.source = visible_id(*actor, &visible);
                        draft.target = Some(target_id);
                        draft.attack_kind = Some(*kind);
                        draft.effective_hp_amount = *effective_damage;
                        if can_observe_hp(observer, *target, settings) {
                            draft.amount = *effective_damage;
                        }
                        push(&mut events, draft);
                    }
                }
                CombatEvent::KnockedOut { actor }
                    if result.internal_effects.iter().any(|effect| {
                        matches!(effect, InternalEffectEvent::Damage { target, effective, .. } if target == actor && *effective > 0)
                    }) =>
                {
                    if let Some(target) = visible_id(*actor, &visible) {
                        let mut draft = FeedbackDraft::new(CombatFeedbackKind::KnockedOut);
                        draft.target = Some(target);
                        push(&mut events, draft);
                    }
                }
                CombatEvent::Revived { source, target }
                    if !result.internal_effects.iter().any(|effect| {
                        matches!(effect, InternalEffectEvent::ReviveApplied { target: revived, .. } if revived == target)
                    }) =>
                {
                    if let Some(target_id) = visible_id(*target, &visible) {
                        let mut draft = FeedbackDraft::new(CombatFeedbackKind::Revived);
                        draft.source = visible_id(*source, &visible);
                        draft.target = Some(target_id);
                        push(&mut events, draft);
                    }
                }
                CombatEvent::CastCompleted {
                    actor,
                    target,
                    skill_id,
                    ..
                } => {
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::CastCompleted);
                    draft.source = visible_id(*actor, &visible);
                    draft.target = visible_id(*target, &visible);
                    add_known_skill(&mut draft, observer, *actor, skill_id, content);
                    push(&mut events, draft);
                }
                CombatEvent::CastCancelled {
                    actor,
                    target,
                    skill_id,
                    reason,
                } => {
                    let mut draft = FeedbackDraft::new(CombatFeedbackKind::CastCancelled);
                    draft.source = visible_id(*actor, &visible);
                    draft.target = visible_id(*target, &visible);
                    add_known_skill(&mut draft, observer, *actor, skill_id, content);
                    if *actor == observer {
                        draft.cancel_reason = Some(*reason);
                    }
            push(&mut events, draft);
                }
                CombatEvent::BossPhaseChanged { actor, phase_name } => {
                    if let Some(actor) = visible_id(*actor, &visible) {
                        let mut draft = FeedbackDraft::new(CombatFeedbackKind::BossPhaseChanged);
                        draft.source = Some(actor);
                        draft.phase_name = Some(phase_name.clone());
                        push(&mut events, draft);
                    }
                }
                CombatEvent::KnockedOut { .. }
                | CombatEvent::Revived { .. }
                | CombatEvent::CastStarted { .. }
                | CombatEvent::GroundUnitPlaced { .. }
                | CombatEvent::WarpMemoRegistered { .. }
                | CombatEvent::BossSummonSkipped { .. } => {}
            }
        }

        for rejected in &result.combat_rejections {
            if rejected.actor() != observer {
                continue;
            }
            let mut draft = FeedbackDraft::new(CombatFeedbackKind::RequestRejected);
            draft.source = visible_id(observer, &visible);
            draft.target = rejected.target().and_then(|id| visible_id(id, &visible));
            if let Some(skill_id) = rejected.skill_id() {
                draft.skill_id = Some(skill_id.to_owned());
                draft.skill_name = Some(
                    content
                        .skill(skill_id)
                        .map(|skill| skill.display_name().to_owned())
                        .unwrap_or_else(|| skill_id.to_owned()),
                );
            }
            draft.rejection_reason = Some(rejected.reason());
            push(&mut events, draft);
        }

        Ok(events)
    }
}

fn visible_id(id: EntityId, visible: &BTreeSet<EntityId>) -> Option<EntityId> {
    visible.contains(&id).then_some(id)
}

fn can_observe_hp(observer: EntityId, target: EntityId, settings: PerceptionSettings) -> bool {
    observer == target || settings.sense_level() == crate::SenseLevel::Precise
}

fn can_observe_mana(observer: EntityId, target: EntityId, settings: PerceptionSettings) -> bool {
    observer == target || settings.tier(PerceptionAxis::Mana) == ObservationTier::Precise
}

fn can_observe_status(observer: EntityId, target: EntityId, settings: PerceptionSettings) -> bool {
    observer == target || settings.tier(PerceptionAxis::Statuses) != ObservationTier::None
}

fn add_known_skill(
    draft: &mut FeedbackDraft,
    observer: EntityId,
    source: EntityId,
    skill_id: &str,
    content: &ContentPack,
) {
    if source != observer || skill_id.is_empty() {
        return;
    }
    draft.skill_id = Some(skill_id.to_owned());
    draft.skill_name = Some(
        content
            .skill(skill_id)
            .map(|skill| skill.display_name().to_owned())
            .unwrap_or_else(|| skill_id.to_owned()),
    );
}

fn add_status_name(
    draft: &mut FeedbackDraft,
    definition: Option<&StatusDefinition>,
    status_id: &str,
) {
    draft.status_id = Some(status_id.to_owned());
    draft.status_name = Some(
        definition
            .map(|status| status.short_name().to_owned())
            .unwrap_or_else(|| status_id.to_owned()),
    );
    if let Some(definition) = definition {
        draft.classification = Some(definition.classification());
    }
}

fn shield_at_application(definition: &StatusDefinition, stacks: u8) -> Option<u64> {
    let per_stack = definition
        .modifiers()
        .iter()
        .filter_map(|modifier| match modifier {
            StatusModifier::Shield { amount } => Some(u64::from(*amount)),
            _ => None,
        })
        .fold(0u64, u64::saturating_add);
    (per_stack > 0).then(|| per_stack.saturating_mul(u64::from(stacks)))
}

fn keep_status_event(
    seen: &mut BTreeSet<(CombatFeedbackKind, EntityId, String)>,
    kind: CombatFeedbackKind,
    observer: EntityId,
    target: EntityId,
    status_id: &str,
    settings: PerceptionSettings,
) -> bool {
    if observer == target || settings.tier(PerceptionAxis::Statuses) == ObservationTier::Precise {
        return true;
    }
    let key = if settings.tier(PerceptionAxis::Statuses) == ObservationTier::Basic {
        status_id.to_owned()
    } else {
        String::new()
    };
    seen.insert((kind, target, key))
}

fn push(events: &mut Vec<PerceivedCombatEvent>, draft: FeedbackDraft) {
    let sequence = u32::try_from(events.len()).unwrap_or(u32::MAX);
    events.push(PerceivedCombatEvent {
        sequence,
        kind: draft.kind,
        source: draft.source,
        target: draft.target,
        skill_id: draft.skill_id,
        skill_name: draft.skill_name,
        status_id: draft.status_id,
        status_name: draft.status_name,
        classification: draft.classification,
        amount: draft.amount,
        effective_hp_amount: draft.effective_hp_amount,
        mana_amount: draft.mana_amount,
        overheal: draft.overheal,
        remaining_ticks: draft.remaining_ticks,
        stacks: draft.stacks,
        remaining_shield: draft.remaining_shield,
        threat_previous: draft.threat_previous,
        threat_current: draft.threat_current,
        cancel_reason: draft.cancel_reason,
        rejection_reason: draft.rejection_reason,
        phase_name: draft.phase_name,
        attack_kind: draft.attack_kind,
    });
}
