use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::{EntityId, WorldPosition};

use super::{
    CombatEvent, CombatRejectionReason, CombatRequest, Faction, InternalEffectEvent,
    LineOfSightResults, Simulation,
    ground::{GroundUnit, GroundUnitId, ground_unit_contains},
};

/// Map metadata supplied by the active scene adapter. Flags are deliberately not saved.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct MapFlags {
    no_teleport: bool,
    no_return: bool,
    no_warp: bool,
    no_warp_to: bool,
    no_save: bool,
    no_memo: bool,
}

impl MapFlags {
    pub const fn new(
        no_teleport: bool,
        no_return: bool,
        no_warp: bool,
        no_warp_to: bool,
        no_save: bool,
        no_memo: bool,
    ) -> Self {
        Self {
            no_teleport,
            no_return,
            no_warp,
            no_warp_to,
            no_save,
            no_memo,
        }
    }

    pub const fn no_teleport(self) -> bool {
        self.no_teleport
    }
    pub const fn no_return(self) -> bool {
        self.no_return
    }
    pub const fn no_warp(self) -> bool {
        self.no_warp
    }
    pub const fn no_warp_to(self) -> bool {
        self.no_warp_to
    }
    pub const fn no_save(self) -> bool {
        self.no_save
    }
    pub const fn no_memo(self) -> bool {
        self.no_memo
    }
}

/// AL_TELEPORT's fixed-source option menu. Memo points are intentionally absent.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TeleportDestination {
    Random,
    SavePoint,
}

/// AL_WARP's destination selection is resolved by core before the portal begins casting.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WarpPortalDestination {
    SavePoint,
    Memo { slot: u8 },
}

/// Adapter-confirmed candidate positions and map identity for one typed request.
/// Random candidates have already passed navmesh and collision placement checks.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct TeleportPlacement {
    map_id: String,
    random_candidates: Vec<WorldPosition>,
    save_point_clear: bool,
}

impl TeleportPlacement {
    pub fn new(
        map_id: impl Into<String>,
        random_candidates: Vec<WorldPosition>,
        save_point_clear: bool,
    ) -> Self {
        Self {
            map_id: map_id.into(),
            random_candidates,
            save_point_clear,
        }
    }

    pub fn map_id(&self) -> &str {
        &self.map_id
    }
    pub fn random_candidates(&self) -> &[WorldPosition] {
        &self.random_candidates
    }
    pub const fn save_point_clear(&self) -> bool {
        self.save_point_clear
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MapDestination {
    map_id: String,
    position: WorldPosition,
}

impl MapDestination {
    pub fn new(map_id: impl Into<String>, position: WorldPosition) -> Self {
        Self {
            map_id: map_id.into(),
            position,
        }
    }

    pub fn map_id(&self) -> &str {
        &self.map_id
    }
    pub const fn position(&self) -> WorldPosition {
        self.position
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WorldTransfer {
    actor: EntityId,
    from: WorldPosition,
    to: MapDestination,
    #[serde(default)]
    ground_unit_id: Option<GroundUnitId>,
}

impl WorldTransfer {
    pub(crate) const fn new(actor: EntityId, from: WorldPosition, to: MapDestination) -> Self {
        Self {
            actor,
            from,
            to,
            ground_unit_id: None,
        }
    }

    pub(crate) const fn from_warp_portal(
        actor: EntityId,
        from: WorldPosition,
        to: MapDestination,
        ground_unit_id: GroundUnitId,
    ) -> Self {
        Self {
            actor,
            from,
            to,
            ground_unit_id: Some(ground_unit_id),
        }
    }
    pub const fn actor(&self) -> EntityId {
        self.actor
    }
    pub const fn from(&self) -> WorldPosition {
        self.from
    }
    pub fn to(&self) -> &MapDestination {
        &self.to
    }
    pub const fn ground_unit_id(&self) -> Option<GroundUnitId> {
        self.ground_unit_id
    }
}

/// Serialized map identity and save point plus scene-owned, nonserialized map flags.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WorldTransferState {
    #[serde(default)]
    current_map_id: Option<String>,
    #[serde(skip)]
    map_flags: MapFlags,
    #[serde(default)]
    save_point: Option<MapDestination>,
    #[serde(default)]
    warp_memo_points: BTreeMap<EntityId, Vec<MapDestination>>,
}

impl WorldTransferState {
    pub(crate) fn configure_map(&mut self, map_id: String, flags: MapFlags) -> bool {
        let changed = self.current_map_id.as_deref() != Some(map_id.as_str());
        if changed {
            self.save_point = None;
            self.current_map_id = Some(map_id.clone());
        }
        self.map_flags = flags;
        changed
    }

    pub(crate) fn set_save_point(&mut self, destination: MapDestination) {
        self.save_point = Some(destination);
    }

    pub(crate) fn current_map_id(&self) -> Option<&str> {
        self.current_map_id.as_deref()
    }
    pub(crate) const fn map_flags(&self) -> MapFlags {
        self.map_flags
    }
    pub(crate) fn save_point(&self) -> Option<MapDestination> {
        self.save_point.clone()
    }
    pub(crate) fn destination_matches_map(&self, destination: &MapDestination) -> bool {
        self.current_map_id()
            .is_some_and(|id| id == destination.map_id())
    }

    pub(crate) fn warp_memo_points(&self, actor: EntityId) -> &[MapDestination] {
        self.warp_memo_points.get(&actor).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn register_warp_memo(
        &mut self,
        actor: EntityId,
        destination: MapDestination,
        capacity: usize,
    ) -> u8 {
        let points = self.warp_memo_points.entry(actor).or_default();
        if let Some(index) = points
            .iter()
            .position(|point| point.map_id() == destination.map_id())
        {
            points.remove(index);
        }
        points.insert(0, destination);
        points.truncate(capacity.min(3));
        0
    }

    pub(crate) fn resolve_warp_destination(
        &self,
        actor: EntityId,
        skill_rank: u8,
        choice: WarpPortalDestination,
    ) -> Option<MapDestination> {
        if !(1..=4).contains(&skill_rank) {
            return None;
        }
        match choice {
            WarpPortalDestination::SavePoint if skill_rank >= 1 => self.save_point(),
            WarpPortalDestination::Memo { slot } if slot < skill_rank.saturating_sub(1) => {
                self.warp_memo_points(actor).get(usize::from(slot)).cloned()
            }
            _ => None,
        }
    }

    pub(crate) fn warp_memos(&self) -> &BTreeMap<EntityId, Vec<MapDestination>> {
        &self.warp_memo_points
    }

    pub(crate) fn migrate_legacy_map(&mut self, map_id: String, save_point: WorldPosition) {
        if self.current_map_id.is_none() {
            self.current_map_id = Some(map_id.clone());
            self.save_point = Some(MapDestination::new(map_id, save_point));
        }
    }
}

impl CombatRequest {
    /// Queues a typed AL_TELEPORT option plus adapter-confirmed placement results.
    pub fn teleport(
        actor: EntityId,
        destination: TeleportDestination,
        skill_rank: u8,
        placement: TeleportPlacement,
    ) -> Self {
        Self::Teleport {
            actor,
            destination,
            skill_rank,
            placement,
        }
    }
}

impl Simulation {
    /// Sets the current scene identity and map flags. A map change clears map-bound ground units.
    pub fn configure_world_map(
        &mut self,
        map_id: impl Into<String>,
        flags: MapFlags,
    ) -> Result<bool, &'static str> {
        let map_id = map_id.into();
        if map_id.is_empty()
            || map_id.len() > 64
            || !map_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
        {
            return Err("map identity is invalid");
        }
        if self.combat_session.rosters().is_some()
            || self.combatants.values().any(|state| state.cast.is_some())
        {
            return Err("map cannot change during combat or cast");
        }
        let changed = self.world_transfer.configure_map(map_id, flags);
        if changed {
            self.ground_units.clear();
        }
        Ok(changed)
    }

    pub fn set_world_save_point(
        &mut self,
        map_id: impl Into<String>,
        position: WorldPosition,
    ) -> bool {
        let destination = MapDestination::new(map_id, position);
        if self.world_transfer.map_flags().no_save()
            || !self.world_transfer.destination_matches_map(&destination)
        {
            return false;
        }
        self.world_transfer.set_save_point(destination);
        true
    }

    pub fn ensure_world_save_point(
        &mut self,
        map_id: impl Into<String>,
        position: WorldPosition,
    ) -> bool {
        let map_id = map_id.into();
        if self.world_transfer.current_map_id() != Some(map_id.as_str())
            || self.world_transfer.map_flags().no_save()
        {
            return false;
        }
        if self.world_transfer.save_point().is_none() {
            self.world_transfer
                .set_save_point(MapDestination::new(map_id, position));
        }
        true
    }

    pub fn world_map_id(&self) -> Option<&str> {
        self.world_transfer.current_map_id()
    }

    pub fn world_map_flags(&self) -> MapFlags {
        self.world_transfer.map_flags()
    }

    pub fn world_save_point(&self) -> Option<MapDestination> {
        self.world_transfer.save_point()
    }

    pub(super) fn apply_register_warp_memo(
        &mut self,
        actor: EntityId,
    ) -> Result<u8, CombatRejectionReason> {
        use super::FieldActorKind;

        let entity = self
            .world
            .entity(actor)
            .ok_or(CombatRejectionReason::UnknownActor)?;
        if !entity.is_alive() {
            return Err(CombatRejectionReason::ActorDead);
        }
        if !self.field_actors.get(&actor).is_some_and(|registration| {
            matches!(
                registration.identity().kind(),
                FieldActorKind::Player | FieldActorKind::PartyMember
            )
        }) {
            return Err(CombatRejectionReason::WarpMemoRegistrationForbidden);
        }
        let character = self
            .progression_character(actor)
            .ok_or(CombatRejectionReason::SkillNotLearned)?;
        let learned_rank = character.learned_skill_rank("al_warp");
        if !character.knows_skill("al_warp") {
            return Err(CombatRejectionReason::SkillNotLearned);
        }
        if !(2..=4).contains(&learned_rank) {
            return Err(CombatRejectionReason::SkillRankNotLearned);
        }
        if self.world_transfer.map_flags().no_memo() || self.world_transfer.map_flags().no_warp_to()
        {
            return Err(CombatRejectionReason::WarpMemoRegistrationForbidden);
        }
        let map_id = self
            .world_transfer
            .current_map_id()
            .ok_or(CombatRejectionReason::WarpMemoRegistrationForbidden)?
            .to_owned();
        let capacity = usize::from(learned_rank.saturating_sub(1)).min(3);
        Ok(self.world_transfer.register_warp_memo(
            actor,
            MapDestination::new(map_id, entity.position()),
            capacity,
        ))
    }

    pub(super) fn start_warp_portal_cast(
        &mut self,
        actor: EntityId,
        destination_choice: WarpPortalDestination,
        skill_rank: u8,
        position: WorldPosition,
        content: &crate::ContentPack,
        line_of_sight: &LineOfSightResults,
        combat_events: &mut Vec<CombatEvent>,
        internal_effects: &mut Vec<InternalEffectEvent>,
    ) -> Result<(), CombatRejectionReason> {
        let rank = self.validate_ground_skill_request(
            actor,
            position,
            "al_warp",
            Some(skill_rank),
            content,
            line_of_sight,
        )?;
        let skill = content
            .skill("al_warp")
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        if skill.world_transfer() != Some(crate::SkillWorldTransfer::WarpPortal) {
            return Err(CombatRejectionReason::InvalidTarget);
        }
        if self.world_transfer.map_flags().no_warp() {
            return Err(CombatRejectionReason::WarpPortalForbidden);
        }
        let map_id = self
            .world_transfer
            .current_map_id()
            .ok_or(CombatRejectionReason::WarpPortalDestinationUnavailable)?;
        let destination = self
            .world_transfer
            .resolve_warp_destination(actor, rank, destination_choice)
            .ok_or(CombatRejectionReason::WarpPortalDestinationUnavailable)?;
        if destination.map_id() != map_id {
            return Err(CombatRejectionReason::WarpPortalDestinationUnavailable);
        }
        self.validate_warp_portal_placement(actor, position, &destination, content)?;
        self.validate_warp_portal_resources(actor, rank, content)?;

        let rank_parameters = skill
            .rank_parameters(rank)
            .ok_or(CombatRejectionReason::SkillRankNotLearned)?;
        let cast_ticks = if skill.dex_cast_reduction() {
            crate::formulas::pre_renewal::dex_scaled_cast_ticks(
                rank_parameters.cast_ticks(),
                self.actor_effective_stats(content, actor).dexterity(),
            )
        } else {
            rank_parameters.cast_ticks()
        };
        let completes_at_tick = self.tick.saturating_add(u64::from(cast_ticks));
        combat_events.push(CombatEvent::CastStarted {
            actor,
            target: actor,
            skill_id: "al_warp".to_owned(),
            skill_rank: rank,
            completes_at_tick,
        });
        self.combatants
            .get_mut(&actor)
            .ok_or(CombatRejectionReason::UnknownActor)?
            .gcd_until_tick = self
            .tick
            .saturating_add(u64::from(rank_parameters.gcd_ticks()));
        if cast_ticks == 0 {
            match self.complete_warp_portal_cast(
                actor,
                rank,
                position,
                destination,
                content,
                line_of_sight,
                internal_effects,
                combat_events,
            ) {
                Ok(()) => combat_events.push(CombatEvent::CastCompleted {
                    actor,
                    target: actor,
                    skill_id: "al_warp".to_owned(),
                    skill_rank: rank,
                }),
                Err(reason) => {
                    combat_events.push(CombatEvent::CastCancelled {
                        actor,
                        target: actor,
                        skill_id: "al_warp".to_owned(),
                        reason: super::CastCancelReason::InvalidAtCompletion(reason),
                    });
                    return Err(reason);
                }
            }
        } else {
            let actor_position = self
                .world
                .entity(actor)
                .expect("warp actor was validated")
                .position();
            self.combatants
                .get_mut(&actor)
                .expect("warp actor has combat state")
                .cast = Some(super::ActiveCast {
                skill_id: "al_warp".to_owned(),
                skill_rank: rank,
                target_rule: crate::TargetRule::GroundPosition,
                target: actor,
                start_position: actor_position,
                started_at_tick: self.tick,
                completes_at_tick,
                interrupt_on_movement: skill.interrupt_on_movement(),
                area: None,
                ground_position: Some(position),
                warp_destination: Some(destination),
            });
        }
        Ok(())
    }

    pub(super) fn complete_warp_portal_cast(
        &mut self,
        actor: EntityId,
        skill_rank: u8,
        position: WorldPosition,
        destination: MapDestination,
        content: &crate::ContentPack,
        line_of_sight: &LineOfSightResults,
        internal_effects: &mut Vec<InternalEffectEvent>,
        combat_events: &mut Vec<CombatEvent>,
    ) -> Result<(), CombatRejectionReason> {
        let rank = self.validate_ground_skill_request(
            actor,
            position,
            "al_warp",
            Some(skill_rank),
            content,
            line_of_sight,
        )?;
        if self.world_transfer.map_flags().no_warp() {
            return Err(CombatRejectionReason::WarpPortalForbidden);
        }
        if self.world_transfer.current_map_id() != Some(destination.map_id()) {
            return Err(CombatRejectionReason::WarpPortalDestinationUnavailable);
        }
        self.validate_warp_portal_placement(actor, position, &destination, content)?;
        self.validate_warp_portal_resources(actor, rank, content)?;

        let skill = content
            .skill("al_warp")
            .expect("AL_WARP was validated above");
        let rank_parameters = skill
            .rank_parameters(rank)
            .expect("AL_WARP rank was validated above");
        let id_raw = self
            .next_ground_unit_id
            .ok_or(CombatRejectionReason::GroundUnitIdExhausted)?;
        if id_raw == 0 {
            return Err(CombatRejectionReason::GroundUnitIdExhausted);
        }
        let owner_faction = self
            .world
            .entity(actor)
            .expect("AL_WARP caster is alive")
            .faction();
        let mut updated_character = self
            .progression
            .get(&actor)
            .cloned()
            .ok_or(CombatRejectionReason::BlueGemstoneNotOwned)?;
        if !updated_character.consume_inventory_item("blue_gemstone") {
            return Err(CombatRejectionReason::BlueGemstoneNotOwned);
        }
        if !self
            .world
            .mana_mut(actor)
            .expect("AL_WARP caster is alive")
            .consume(rank_parameters.mana_cost())
        {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        self.progression.insert(actor, updated_character);
        internal_effects.push(InternalEffectEvent::ManaSpent {
            actor,
            amount: rank_parameters.mana_cost(),
        });

        let open_tick = self.tick.saturating_add(40);
        let duration = rank_parameters.effect().duration_ticks();
        let expires_at_tick = open_tick.saturating_add(u64::from(duration));
        let id = GroundUnitId::from_raw(id_raw);
        self.next_ground_unit_id = id_raw.checked_add(1);
        self.ground_units.insert(
            id,
            GroundUnit::new_warp_portal(
                id,
                actor,
                owner_faction,
                position,
                expires_at_tick,
                rank,
                destination,
                open_tick,
            ),
        );
        let state = self
            .combatants
            .get_mut(&actor)
            .expect("AL_WARP caster has combat state");
        state.gcd_until_tick = self
            .tick
            .saturating_add(u64::from(rank_parameters.gcd_ticks()));
        state.recovery_until_tick = self
            .tick
            .saturating_add(u64::from(rank_parameters.recovery_ticks()));
        state.cooldowns.insert(
            "al_warp".to_owned(),
            self.tick
                .saturating_add(u64::from(rank_parameters.cooldown_ticks())),
        );
        combat_events.push(CombatEvent::GroundUnitPlaced {
            actor,
            ground_unit_id: id,
            skill_id: "al_warp".to_owned(),
        });
        Ok(())
    }

    fn validate_warp_portal_resources(
        &self,
        actor: EntityId,
        skill_rank: u8,
        content: &crate::ContentPack,
    ) -> Result<(), CombatRejectionReason> {
        let rank = content
            .skill("al_warp")
            .and_then(|skill| skill.rank_parameters(skill_rank))
            .ok_or(CombatRejectionReason::SkillRankNotLearned)?;
        if self
            .progression_character(actor)
            .and_then(|character| character.inventory().get("blue_gemstone"))
            .copied()
            .unwrap_or(0)
            == 0
        {
            return Err(CombatRejectionReason::BlueGemstoneNotOwned);
        }
        if self
            .world
            .entity(actor)
            .is_none_or(|entity| entity.mana().current_mp() < rank.mana_cost())
        {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        Ok(())
    }

    fn validate_warp_portal_placement(
        &self,
        actor: EntityId,
        position: WorldPosition,
        destination: &MapDestination,
        content: &crate::ContentPack,
    ) -> Result<(), CombatRejectionReason> {
        let skill = content
            .skill("al_warp")
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        let definition = skill
            .ground_unit()
            .ok_or(CombatRejectionReason::InvalidTarget)?;
        if !position.is_finite() || !destination.position().is_finite() {
            return Err(CombatRejectionReason::InvalidGround);
        }
        if definition.no_foot_set()
            && self.world.entities().iter().any(|snapshot| {
                self.world.entity(snapshot.id()).is_some_and(|entity| {
                    entity.is_alive()
                        && ground_unit_contains(
                            position,
                            definition.layout(),
                            Some(entity.position()),
                        )
                })
            })
        {
            return Err(CombatRejectionReason::InvalidGround);
        }
        if definition.active_instance_limit().is_some_and(|limit| {
            self.ground_units
                .values()
                .filter(|unit| unit.owner() == actor && unit.skill_id() == "al_warp")
                .count()
                >= usize::from(limit)
        }) {
            return Err(CombatRejectionReason::GroundUnitCapacityReached);
        }
        Ok(())
    }

    pub(super) fn process_warp_portal_entries(&mut self, transfers: &mut Vec<WorldTransfer>) {
        use super::FieldActorKind;

        let portal_ids: Vec<_> = self.ground_units.keys().copied().collect();
        let mut transferred = BTreeSet::new();
        for portal_id in portal_ids {
            let Some(portal) = self.ground_units.get(&portal_id) else {
                continue;
            };
            let Some(runtime) = portal.warp_portal() else {
                continue;
            };
            if self.tick < runtime.opens_at_tick()
                || runtime.remaining_entries() == 0
                || runtime.entry_disabled()
            {
                continue;
            }
            let position = portal.position();
            let destination = runtime.destination().clone();
            let layout = portal.layout();
            let previous = runtime.entered_actors().clone();
            let mut remaining_entries = runtime.remaining_entries();
            let mut entry_disabled = runtime.entry_disabled();
            let inside: BTreeMap<_, _> = self
                .field_actors
                .iter()
                .filter_map(|(&actor, registration)| {
                    let eligible = matches!(
                        registration.identity().kind(),
                        FieldActorKind::Player | FieldActorKind::PartyMember
                    ) && self.world.entity(actor).is_some_and(|entity| {
                        entity.is_alive() && entity.faction() == Faction::Ally
                    });
                    let point = self.world.entity(actor)?.position();
                    (eligible && ground_unit_contains(position, layout, Some(point)))
                        .then_some((actor, point))
                })
                .collect();
            for (&actor, &from) in &inside {
                if previous.contains(&actor) || transferred.contains(&actor) {
                    continue;
                }
                if self.world_transfer.current_map_id() != Some(destination.map_id()) {
                    continue;
                }
                if from == destination.position() {
                    remaining_entries = remaining_entries.saturating_sub(1);
                    entry_disabled = true;
                    break;
                }
                if self.world.entity(actor).is_some() {
                    self.world.set_position(actor, destination.position());
                    transfers.push(WorldTransfer::from_warp_portal(
                        actor,
                        from,
                        destination.clone(),
                        portal_id,
                    ));
                    transferred.insert(actor);
                    remaining_entries = remaining_entries.saturating_sub(1);
                    if remaining_entries == 0 {
                        break;
                    }
                }
            }
            let still_inside: BTreeSet<_> = inside
                .keys()
                .copied()
                .filter(|actor| {
                    self.world.entity(*actor).is_some_and(|entity| {
                        entity.is_alive()
                            && ground_unit_contains(position, layout, Some(entity.position()))
                    })
                })
                .collect();
            if let Some(runtime) = self
                .ground_units
                .get_mut(&portal_id)
                .and_then(GroundUnit::warp_portal_mut)
            {
                runtime.set_entered_actors(still_inside);
                runtime.set_entry_state(remaining_entries, entry_disabled);
            }
            if remaining_entries == 0 {
                self.ground_units.remove(&portal_id);
            }
        }
    }

    pub(super) fn apply_teleport(
        &mut self,
        content: &crate::ContentPack,
        actor: EntityId,
        destination: TeleportDestination,
        skill_rank: u8,
        placement: &TeleportPlacement,
        internal_effects: &mut Vec<super::InternalEffectEvent>,
    ) -> Result<WorldTransfer, super::CombatRejectionReason> {
        use super::{CombatEvent, CombatRejectionReason, SkillRequestValidation};

        let rank = self.validate_skill_request(
            SkillRequestValidation {
                actor,
                target: actor,
                skill_id: "al_teleport",
                requested_rank: Some(skill_rank),
                check_readiness: true,
            },
            content,
            &crate::LineOfSightResults::new(),
        )?;
        let skill = content
            .skill("al_teleport")
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        if skill.world_transfer() != Some(crate::SkillWorldTransfer::Teleport) {
            return Err(CombatRejectionReason::InvalidTarget);
        }
        if self.world_transfer.map_flags().no_teleport() {
            return Err(CombatRejectionReason::TeleportForbidden);
        }
        let map_id = self
            .world_transfer
            .current_map_id()
            .ok_or(CombatRejectionReason::TeleportDestinationUnavailable)?;
        if placement.map_id() != map_id {
            return Err(CombatRejectionReason::TeleportDestinationUnavailable);
        }
        let destination = match (rank, destination) {
            (1, TeleportDestination::Random) | (2, TeleportDestination::Random) => {
                let mut candidates = placement.random_candidates().to_vec();
                candidates.retain(|position| position.is_finite());
                candidates.sort_by(|left, right| {
                    left.x()
                        .total_cmp(&right.x())
                        .then_with(|| left.y().total_cmp(&right.y()))
                        .then_with(|| left.z().total_cmp(&right.z()))
                });
                candidates.dedup();
                if candidates.is_empty() {
                    return Err(CombatRejectionReason::TeleportDestinationUnavailable);
                }
                let mut entropy = self.tick ^ actor.as_u64().rotate_left(17);
                for byte in map_id.bytes() {
                    entropy = entropy
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(u64::from(byte) + 1);
                }
                let index = (entropy % candidates.len() as u64) as usize;
                super::world_transfer::MapDestination::new(map_id, candidates[index])
            }
            (2, TeleportDestination::SavePoint) => {
                let point = self
                    .world_transfer
                    .save_point()
                    .ok_or(CombatRejectionReason::TeleportDestinationUnavailable)?;
                if !self.world_transfer.destination_matches_map(&point)
                    || !placement.save_point_clear()
                {
                    return Err(CombatRejectionReason::TeleportDestinationUnavailable);
                }
                point
            }
            _ => return Err(CombatRejectionReason::TeleportDestinationUnavailable),
        };

        let actor_entity = self
            .world
            .entity(actor)
            .ok_or(CombatRejectionReason::UnknownActor)?;
        let from = actor_entity.position();
        let rank_parameters = skill
            .rank_parameters(rank)
            .ok_or(CombatRejectionReason::SkillRankNotLearned)?;
        if !self
            .world
            .mana_mut(actor)
            .is_some_and(|mana| mana.consume(rank_parameters.mana_cost()))
        {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        internal_effects.push(super::InternalEffectEvent::ManaSpent {
            actor,
            amount: rank_parameters.mana_cost(),
        });
        let state = self
            .combatants
            .get_mut(&actor)
            .ok_or(CombatRejectionReason::UnknownActor)?;
        state.gcd_until_tick = self
            .tick
            .saturating_add(u64::from(rank_parameters.gcd_ticks()));
        state.recovery_until_tick = self
            .tick
            .saturating_add(u64::from(rank_parameters.recovery_ticks()));
        state.cooldowns.insert(
            "al_teleport".to_owned(),
            self.tick
                .saturating_add(u64::from(rank_parameters.cooldown_ticks())),
        );
        self.world.set_position(actor, destination.position());
        let transfer = WorldTransfer::new(actor, from, destination);
        self.pending_combat_events.push(CombatEvent::CastStarted {
            actor,
            target: actor,
            skill_id: "al_teleport".to_owned(),
            skill_rank: rank,
            completes_at_tick: self.tick,
        });
        self.pending_combat_events.push(CombatEvent::CastCompleted {
            actor,
            target: actor,
            skill_id: "al_teleport".to_owned(),
            skill_rank: rank,
        });
        Ok(transfer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BaseStat, CombatRejectionReason, ContentPack, Faction, FieldActorIdentity, FieldActorKind,
        Health, LineOfSight, LineOfSightResults, Mana, NpcAssignment, NpcRole,
    };

    fn fixture() -> (ContentPack, Simulation, EntityId) {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new_practice();
        let player = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        simulation
            .configure_world_map("forest", MapFlags::default())
            .unwrap();
        simulation.set_world_save_point("forest", WorldPosition::try_new(42.0, 0.0, 3.0).unwrap());
        (content, simulation, player)
    }

    fn warp_fixture(rank: u8, gems: u32, mana: u32) -> (ContentPack, Simulation, EntityId) {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let player = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(mana, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                player,
                FieldActorIdentity::new(FieldActorKind::Player, "player", "試験player"),
                None,
            )
            .unwrap();
        simulation.allocate_character_id(player).unwrap();
        let rules = content.progression().unwrap();
        simulation.progression.get_mut(&player).unwrap().apply_xp(
            rules,
            0,
            *rules.job_xp_thresholds().last().unwrap(),
        );
        for node_id in [
            "acolyte_al_ruwach_rank_1",
            "acolyte_al_teleport_rank_1",
            "acolyte_al_teleport_rank_2",
        ] {
            simulation
                .learn_skill_node(&content, player, node_id)
                .unwrap();
        }
        for skill_rank in 1..=rank {
            simulation
                .learn_skill_node(
                    &content,
                    player,
                    &format!("acolyte_al_warp_rank_{skill_rank}"),
                )
                .unwrap();
        }
        for (index, role, definition_id, hp, mp) in [
            (0_u8, NpcRole::Tank, "tank", 180_u32, 100_u32),
            (1_u8, NpcRole::Melee, "melee", 110, 0),
            (2_u8, NpcRole::Mage, "mage", 120, 100),
        ] {
            let member = simulation
                .spawn_entity_with_state(
                    Health::new(hp, hp),
                    Mana::new(mp, mp),
                    Faction::Ally,
                    WorldPosition::try_new(20.0 + f32::from(index) * 2.0, 0.0, 20.0).unwrap(),
                )
                .unwrap();
            simulation
                .register_field_actor(
                    &content,
                    member,
                    FieldActorIdentity::new(
                        FieldActorKind::PartyMember,
                        definition_id,
                        definition_id,
                    ),
                    Some(NpcAssignment::new(member, role, Some(player))),
                )
                .unwrap();
            simulation.allocate_character_id(member).unwrap();
            simulation.party_roster.insert(member);
        }
        simulation
            .configure_world_map("forest", MapFlags::default())
            .unwrap();
        simulation.set_world_save_point("forest", WorldPosition::try_new(6.0, 0.0, 6.0).unwrap());
        if gems > 0 {
            simulation
                .progression
                .get_mut(&player)
                .unwrap()
                .credit_wallet(u64::from(gems) * 2, rules.wallet_cap())
                .unwrap();
            simulation
                .buy_item(&content, player, "safe_camp", "blue_gemstone", gems)
                .unwrap();
        }
        (content, simulation, player)
    }

    fn warp_space(actor: EntityId, position: WorldPosition) -> LineOfSightResults {
        let mut space = LineOfSightResults::new();
        space.set_ground_position(actor, position, true, LineOfSight::Clear);
        space
    }

    fn complete_warp_cast(
        content: &ContentPack,
        simulation: &mut Simulation,
        actor: EntityId,
        rank: u8,
        destination: WarpPortalDestination,
        position: WorldPosition,
    ) -> GroundUnitId {
        let before_mp = mp(simulation, actor);
        let before_gems = simulation
            .progression
            .get(&actor)
            .unwrap()
            .inventory()
            .get("blue_gemstone")
            .copied()
            .unwrap_or(0);
        let start = simulation
            .advance_combat_tick(
                content,
                &[CombatRequest::warp_portal(
                    actor,
                    destination,
                    rank,
                    position,
                )],
                &warp_space(actor, position),
            )
            .unwrap();
        assert!(
            start.combat_rejections().is_empty(),
            "{:?}",
            start.combat_rejections()
        );
        let completes_at = start
            .combat_events()
            .iter()
            .find_map(|event| match event {
                CombatEvent::CastStarted {
                    actor: caster,
                    skill_id,
                    completes_at_tick,
                    ..
                } if *caster == actor && skill_id == "al_warp" => Some(*completes_at_tick),
                _ => None,
            })
            .unwrap();
        assert_eq!(mp(simulation, actor), before_mp);
        assert_eq!(
            simulation
                .progression
                .get(&actor)
                .unwrap()
                .inventory()
                .get("blue_gemstone")
                .copied()
                .unwrap_or(0),
            before_gems
        );
        while simulation.tick() < completes_at {
            simulation
                .advance_combat_tick(content, &[], &warp_space(actor, position))
                .unwrap();
        }
        simulation
            .ground_unit_projections()
            .into_iter()
            .find(|projection| projection.skill_id() == "al_warp")
            .unwrap()
            .id()
    }

    fn teleport(
        actor: EntityId,
        rank: u8,
        destination: TeleportDestination,
        candidates: Vec<WorldPosition>,
        save_point_clear: bool,
        map_id: &str,
    ) -> CombatRequest {
        CombatRequest::teleport(
            actor,
            destination,
            rank,
            TeleportPlacement::new(map_id, candidates, save_point_clear),
        )
    }

    fn mp(simulation: &Simulation, actor: EntityId) -> u32 {
        simulation.world.entity(actor).unwrap().mana().current_mp()
    }

    #[test]
    fn al_warp_content_matches_pre_renewal_rank_values_and_skill_tree() {
        let content = ContentPack::embedded_demo().unwrap();
        let skill = content.skill("al_warp").unwrap();
        assert_eq!(skill.max_rank(), 4);
        assert_eq!(
            skill.world_transfer(),
            Some(crate::SkillWorldTransfer::WarpPortal)
        );
        for (rank, mana_cost, duration_ticks) in [
            (1_u8, 35_u32, 100_u32),
            (2, 32, 200),
            (3, 29, 300),
            (4, 26, 400),
        ] {
            let parameters = skill.rank_parameters(rank).unwrap();
            assert_eq!(parameters.mana_cost(), mana_cost);
            assert_eq!(parameters.cast_ticks(), 20);
            assert_eq!(parameters.cooldown_ticks(), 0);
            assert_eq!(parameters.gcd_ticks(), 0);
            assert_eq!(parameters.effect().duration_ticks(), duration_ticks);
            assert_eq!(parameters.range_m(), 9);
        }
        let ground = skill.ground_unit().unwrap();
        assert!(ground.no_overlap());
        assert!(ground.no_foot_set());
        assert_eq!(ground.active_instance_limit(), Some(3));
        let tree = content.skill_tree("healer").unwrap();
        assert!(
            tree.node("acolyte_al_warp_rank_1")
                .unwrap()
                .skill_prerequisites()
                .iter()
                .any(|prerequisite| prerequisite.skill_id() == "al_teleport"
                    && prerequisite.rank() == 2)
        );
        for rank in 2..=4 {
            assert!(
                tree.node(&format!("acolyte_al_warp_rank_{rank}"))
                    .unwrap()
                    .skill_prerequisites()
                    .iter()
                    .any(|prerequisite| prerequisite.skill_id() == "al_warp"
                        && prerequisite.rank() == rank - 1)
            );
        }
    }

    #[test]
    fn al_warp_cast_uses_pre_renewal_dexterity_reduction() {
        let (content, mut simulation, actor) = warp_fixture(1, 1, 100);
        simulation
            .allocate_base_stat(&content, actor, BaseStat::Dexterity, 7)
            .unwrap();
        assert_eq!(
            simulation
                .actor_effective_stats(&content, actor)
                .dexterity(),
            8
        );
        let started_tick = simulation.tick().saturating_add(1);
        let result = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::warp_portal(
                    actor,
                    WarpPortalDestination::SavePoint,
                    1,
                    WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
                )],
                &warp_space(actor, WorldPosition::try_new(2.0, 0.0, 0.0).unwrap()),
            )
            .unwrap();
        let completes_at = result
            .combat_events()
            .iter()
            .find_map(|event| match event {
                CombatEvent::CastStarted {
                    actor: caster,
                    skill_id,
                    completes_at_tick,
                    ..
                } if *caster == actor && skill_id == "al_warp" => Some(*completes_at_tick),
                _ => None,
            })
            .unwrap();
        assert_eq!(completes_at, started_tick + 19);
        assert!(simulation.ground_unit_projections().is_empty());
        assert_eq!(mp(&simulation, actor), 100);
        assert_eq!(
            simulation
                .progression
                .get(&actor)
                .unwrap()
                .inventory()
                .get("blue_gemstone"),
            Some(&1)
        );
    }

    #[test]
    fn al_warp_ranks_cast_then_consume_sp_and_gem_and_expire_after_open_duration() {
        for (rank, mana_cost, duration_ticks) in [
            (1_u8, 35_u32, 100_u32),
            (2, 32, 200),
            (3, 29, 300),
            (4, 26, 400),
        ] {
            let (content, mut simulation, actor) = warp_fixture(rank, 1, 100);
            let position = WorldPosition::try_new(2.0, 0.0, 0.0).unwrap();
            let unit_id = complete_warp_cast(
                &content,
                &mut simulation,
                actor,
                rank,
                WarpPortalDestination::SavePoint,
                position,
            );
            assert_eq!(mp(&simulation, actor), 100 - mana_cost);
            assert_eq!(
                simulation
                    .progression
                    .get(&actor)
                    .unwrap()
                    .inventory()
                    .get("blue_gemstone"),
                None
            );
            let portal = simulation
                .ground_unit_projections()
                .into_iter()
                .find(|portal| portal.id() == unit_id)
                .unwrap()
                .warp_portal()
                .unwrap()
                .clone();
            assert_eq!(portal.remaining_entries(), rank + 6);
            assert!(!portal.active());
            assert_eq!(
                portal.expires_at_tick() - portal.opens_at_tick(),
                u64::from(duration_ticks)
            );
            for (candidate, record) in &simulation.progression {
                assert!(
                    record.save_state_is_valid(&content),
                    "invalid progression for {candidate:?}: {:?}",
                    record.class_id()
                );
            }
            let snapshot = simulation.save_json(&content, "forest").unwrap();
            assert!(snapshot.contains("\"schema_version\":7"));
            let loaded = Simulation::from_save_json(&content, "forest", &snapshot).unwrap();
            let loaded_ground_units = loaded.ground_unit_projections();
            let restored = loaded_ground_units
                .into_iter()
                .find(|projected| projected.id() == unit_id)
                .unwrap()
                .warp_portal()
                .unwrap()
                .clone();
            assert_eq!(restored.destination_map_id(), "forest");
            assert_eq!(restored.opens_at_tick(), portal.opens_at_tick());
            assert_eq!(restored.expires_at_tick(), portal.expires_at_tick());
            while simulation.tick() < portal.opens_at_tick() {
                simulation
                    .advance_combat_tick(&content, &[], &warp_space(actor, position))
                    .unwrap();
            }
            assert!(
                simulation
                    .ground_unit_projections()
                    .into_iter()
                    .find(|projected| projected.id() == unit_id)
                    .unwrap()
                    .warp_portal()
                    .unwrap()
                    .active()
            );
            while simulation.tick() < portal.expires_at_tick() {
                simulation
                    .advance_combat_tick(&content, &[], &warp_space(actor, position))
                    .unwrap();
            }
            assert!(
                simulation
                    .ground_unit_projections()
                    .iter()
                    .all(|projected| projected.id() != unit_id)
            );
        }
    }

    #[test]
    fn al_warp_rejection_and_cast_interruptions_leave_sp_and_gem_unchanged() {
        let position = WorldPosition::try_new(2.0, 0.0, 0.0).unwrap();
        let (content, mut no_gem, actor) = warp_fixture(1, 0, 100);
        let rejected = no_gem
            .advance_combat_tick(
                &content,
                &[CombatRequest::warp_portal(
                    actor,
                    WarpPortalDestination::SavePoint,
                    1,
                    position,
                )],
                &warp_space(actor, position),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::BlueGemstoneNotOwned
        );
        assert_eq!(mp(&no_gem, actor), 100);

        let (content, mut low_mp, actor) = warp_fixture(1, 1, 20);
        let rejected = low_mp
            .advance_combat_tick(
                &content,
                &[CombatRequest::warp_portal(
                    actor,
                    WarpPortalDestination::SavePoint,
                    1,
                    position,
                )],
                &warp_space(actor, position),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::NotEnoughMana
        );
        assert_eq!(mp(&low_mp, actor), 20);
        assert_eq!(
            low_mp
                .progression
                .get(&actor)
                .unwrap()
                .inventory()
                .get("blue_gemstone"),
            Some(&1)
        );

        let (content, mut forbidden, actor) = warp_fixture(1, 1, 100);
        forbidden
            .configure_world_map(
                "forest",
                MapFlags::new(false, false, true, false, false, false),
            )
            .unwrap();
        let rejected = forbidden
            .advance_combat_tick(
                &content,
                &[CombatRequest::warp_portal(
                    actor,
                    WarpPortalDestination::SavePoint,
                    1,
                    position,
                )],
                &warp_space(actor, position),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::WarpPortalForbidden
        );
        assert_eq!(mp(&forbidden, actor), 100);
        assert_eq!(
            forbidden
                .progression
                .get(&actor)
                .unwrap()
                .inventory()
                .get("blue_gemstone"),
            Some(&1)
        );

        let (content, mut bad_ground, actor) = warp_fixture(1, 1, 100);
        let outside_range = WorldPosition::try_new(10.0, 0.0, 0.0).unwrap();
        let rejected = bad_ground
            .advance_combat_tick(
                &content,
                &[CombatRequest::warp_portal(
                    actor,
                    WarpPortalDestination::SavePoint,
                    1,
                    outside_range,
                )],
                &warp_space(actor, outside_range),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::OutOfRange
        );
        assert_eq!(mp(&bad_ground, actor), 100);
        assert_eq!(
            bad_ground
                .progression
                .get(&actor)
                .unwrap()
                .inventory()
                .get("blue_gemstone"),
            Some(&1)
        );

        for (rank, reason) in [(1, "cancel"), (1, "move")] {
            let (content, mut interrupted, actor) = warp_fixture(rank, 1, 100);
            let _ = interrupted
                .advance_combat_tick(
                    &content,
                    &[CombatRequest::warp_portal(
                        actor,
                        WarpPortalDestination::SavePoint,
                        rank,
                        position,
                    )],
                    &warp_space(actor, position),
                )
                .unwrap();
            if reason == "move" {
                interrupted
                    .world
                    .set_position(actor, WorldPosition::try_new(0.3, 0.0, 0.0).unwrap());
            }
            let requests = if reason == "cancel" {
                vec![CombatRequest::cancel_cast(actor)]
            } else {
                Vec::new()
            };
            let result = interrupted
                .advance_combat_tick(&content, &requests, &warp_space(actor, position))
                .unwrap();
            assert!(result.world_transfers().is_empty());
            assert!(interrupted.ground_unit_projections().is_empty());
            assert_eq!(mp(&interrupted, actor), 100);
            assert_eq!(
                interrupted
                    .progression
                    .get(&actor)
                    .unwrap()
                    .inventory()
                    .get("blue_gemstone"),
                Some(&1)
            );
        }
    }

    #[test]
    fn al_warp_memo_flags_capacity_and_map_loader_boundary_are_core_owned() {
        let (content, mut simulation, actor) = warp_fixture(4, 1, 100);
        for (map_id, x) in [("forest", 1.0), ("cave", 2.0), ("hill", 3.0)] {
            simulation
                .configure_world_map(map_id, MapFlags::default())
                .unwrap();
            simulation
                .world
                .set_position(actor, WorldPosition::try_new(x, 0.0, 0.0).unwrap());
            let result = simulation
                .advance_combat_tick(
                    &content,
                    &[CombatRequest::register_warp_memo(actor)],
                    &LineOfSightResults::new(),
                )
                .unwrap();
            assert!(result.combat_rejections().is_empty());
        }
        assert_eq!(simulation.warp_memo_points(actor).len(), 3);
        assert_eq!(simulation.warp_memo_points(actor)[0].map_id(), "hill");
        let snapshot = simulation.save_json(&content, "hill").unwrap();
        let loaded = Simulation::from_save_json(&content, "hill", &snapshot).unwrap();
        assert_eq!(
            loaded.warp_memo_points(actor),
            simulation.warp_memo_points(actor)
        );
        for rank in 1..=4 {
            for slot in 0..3 {
                assert_eq!(
                    simulation.world_transfer.resolve_warp_destination(
                        actor,
                        rank,
                        WarpPortalDestination::Memo { slot },
                    ).is_some(),
                    slot < rank - 1,
                );
            }
        }
        simulation
            .configure_world_map("forest", MapFlags::default())
            .unwrap();
        let position = WorldPosition::try_new(5.0, 0.0, 0.0).unwrap();
        let rejected = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::warp_portal(
                    actor,
                    WarpPortalDestination::Memo { slot: 0 },
                    4,
                    position,
                )],
                &warp_space(actor, position),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::WarpPortalDestinationUnavailable
        );
        assert_eq!(mp(&simulation, actor), 100);
        assert_eq!(
            simulation
                .progression
                .get(&actor)
                .unwrap()
                .inventory()
                .get("blue_gemstone"),
            Some(&1)
        );

        assert!(
            simulation
                .set_world_save_point("forest", WorldPosition::try_new(6.0, 0.0, 6.0).unwrap(),)
        );
        for flags in [
            MapFlags::new(false, false, false, false, false, true),
            MapFlags::new(false, false, false, true, false, false),
        ] {
            simulation.configure_world_map("forest", flags).unwrap();
            let rejected = simulation
                .advance_combat_tick(
                    &content,
                    &[CombatRequest::register_warp_memo(actor)],
                    &LineOfSightResults::new(),
                )
                .unwrap();
            assert_eq!(
                rejected.combat_rejections()[0].reason(),
                CombatRejectionReason::WarpMemoRegistrationForbidden
            );
        }
        simulation
            .configure_world_map(
                "forest",
                MapFlags::new(false, false, false, true, false, true),
            )
            .unwrap();
        let portal = complete_warp_cast(
            &content,
            &mut simulation,
            actor,
            1,
            WarpPortalDestination::SavePoint,
            position,
        );
        assert!(
            simulation
                .ground_unit_projections()
                .iter()
                .any(|unit| unit.id() == portal)
        );

        let (content, mut capacity, actor) = warp_fixture(4, 4, 100);
        let mut last_mp = 100;
        for x in [2.0, 4.0, 6.0] {
            complete_warp_cast(
                &content,
                &mut capacity,
                actor,
                4,
                WarpPortalDestination::SavePoint,
                WorldPosition::try_new(x, 0.0, 0.0).unwrap(),
            );
            capacity.world.mana_mut(actor).unwrap().restore(100);
            last_mp = mp(&capacity, actor);
        }
        let fourth = WorldPosition::try_new(8.0, 0.0, 0.0).unwrap();
        let rejected = capacity
            .advance_combat_tick(
                &content,
                &[CombatRequest::warp_portal(
                    actor,
                    WarpPortalDestination::SavePoint,
                    4,
                    fourth,
                )],
                &warp_space(actor, fourth),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::GroundUnitCapacityReached
        );
        assert_eq!(mp(&capacity, actor), last_mp);
        assert_eq!(
            capacity
                .progression
                .get(&actor)
                .unwrap()
                .inventory()
                .get("blue_gemstone"),
            Some(&1)
        );

        let (_content, mut no_save, _) = warp_fixture(1, 0, 100);
        no_save
            .configure_world_map(
                "no_save_test",
                MapFlags::new(false, false, false, false, true, false),
            )
            .unwrap();
        let save_position = WorldPosition::try_new(1.0, 0.0, 1.0).unwrap();
        assert!(!no_save.set_world_save_point("no_save_test", save_position));
        assert!(!no_save.ensure_world_save_point("no_save_test", save_position));
        assert!(no_save.world_save_point().is_none());
    }

    #[test]
    fn active_warp_portal_transfers_party_members_once_and_allows_recross() {
        let (content, mut simulation, player) = warp_fixture(2, 1, 100);
        let entrance = WorldPosition::try_new(2.0, 0.0, 0.0).unwrap();
        let unit_id = complete_warp_cast(
            &content,
            &mut simulation,
            player,
            2,
            WarpPortalDestination::SavePoint,
            entrance,
        );
        let member = *simulation.party_roster.iter().next().unwrap();
        let portal = simulation
            .ground_unit_projections()
            .into_iter()
            .find(|portal| portal.id() == unit_id)
            .unwrap()
            .warp_portal()
            .unwrap()
            .clone();
        simulation.world.set_position(player, entrance);
        simulation.world.set_position(member, entrance);
        while simulation.tick().saturating_add(1) < portal.opens_at_tick() {
            let result = simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
            assert!(result.world_transfers().is_empty());
        }
        let entered = simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(entered.world_transfers().len(), 2);
        assert!(
            entered
                .world_transfers()
                .iter()
                .all(|transfer| transfer.ground_unit_id() == Some(unit_id))
        );
        assert_eq!(
            simulation.world().entity(player).unwrap().position(),
            WorldPosition::try_new(6.0, 0.0, 6.0).unwrap()
        );
        assert_eq!(
            simulation.world().entity(member).unwrap().position(),
            WorldPosition::try_new(6.0, 0.0, 6.0).unwrap()
        );
        let remaining = simulation
            .ground_unit_projections()
            .into_iter()
            .find(|projected| projected.id() == unit_id)
            .unwrap()
            .warp_portal()
            .unwrap()
            .remaining_entries();
        assert_eq!(remaining, 6);
        let stayed = simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        assert!(stayed.world_transfers().is_empty());
        simulation.world.set_position(player, WorldPosition::ZERO);
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        simulation.world.set_position(player, entrance);
        let recrossed = simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(recrossed.world_transfers().len(), 1);
        assert_eq!(recrossed.world_transfers()[0].actor(), player);
        let remaining = simulation
            .ground_unit_projections()
            .into_iter()
            .find(|projected| projected.id() == unit_id)
            .unwrap()
            .warp_portal()
            .unwrap()
            .remaining_entries();
        assert_eq!(remaining, 5);
    }

    #[test]
    fn warp_memo_rank_capacity_evicts_old_maps_and_refreshes_existing_map() {
        for (rank, capacity) in [(2_u8, 1_usize), (3, 2), (4, 3)] {
            let (content, mut simulation, actor) = warp_fixture(rank, 1, 100);
            for index in 0..capacity + 2 {
                let map_id = format!("memo_map_{index}");
                let position = WorldPosition::try_new(index as f32 + 1.0, 0.0, 0.0).unwrap();
                simulation
                    .configure_world_map(&map_id, MapFlags::default())
                    .unwrap();
                simulation.world.set_position(actor, position);
                let result = simulation
                    .advance_combat_tick(
                        &content,
                        &[CombatRequest::register_warp_memo(actor)],
                        &LineOfSightResults::new(),
                    )
                    .unwrap();
                assert!(result.combat_rejections().is_empty());
                assert_eq!(
                    simulation.warp_memo_points(actor).len(),
                    (index + 1).min(capacity)
                );
            }

            let last_map = format!("memo_map_{}", capacity + 1);
            let updated_position = WorldPosition::try_new(77.0, 0.0, -3.0).unwrap();
            simulation.world.set_position(actor, updated_position);
            let updated = simulation
                .advance_combat_tick(
                    &content,
                    &[CombatRequest::register_warp_memo(actor)],
                    &LineOfSightResults::new(),
                )
                .unwrap();
            assert!(updated.combat_rejections().is_empty());
            let memos = simulation.warp_memo_points(actor);
            assert_eq!(memos.len(), capacity);
            assert_eq!(memos[0].map_id(), last_map);
            assert_eq!(memos[0].position(), updated_position);
            assert_eq!(
                memos
                    .iter()
                    .filter(|memo| memo.map_id() == last_map)
                    .count(),
                1
            );
        }

        let (content, mut rank_one, actor) = warp_fixture(1, 1, 100);
        let rejected = rank_one
            .advance_combat_tick(
                &content,
                &[CombatRequest::register_warp_memo(actor)],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::SkillRankNotLearned
        );
        assert!(rank_one.warp_memo_points(actor).is_empty());
    }

    #[test]
    fn warp_portal_entry_preserves_active_session_party_threat_perception_and_ground_state() {
        let (content, mut simulation, player) = warp_fixture(2, 1, 100);
        let entrance = WorldPosition::try_new(2.0, 0.0, 0.0).unwrap();
        let unit_id = complete_warp_cast(
            &content,
            &mut simulation,
            player,
            2,
            WarpPortalDestination::SavePoint,
            entrance,
        );
        let portal = simulation
            .ground_unit_projections()
            .into_iter()
            .find(|portal| portal.id() == unit_id)
            .unwrap()
            .warp_portal()
            .unwrap()
            .clone();
        while simulation.tick() < portal.opens_at_tick() {
            simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }

        let enemy = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(0, 0),
                Faction::Enemy,
                WorldPosition::try_new(30.0, 0.0, 30.0).unwrap(),
            )
            .unwrap();
        simulation
            .start_combat_session(&[player], &[enemy])
            .unwrap();
        assert!(
            simulation
                .threats
                .establish_engagement(&simulation.world, player, enemy)
        );
        let perception_before = simulation.perception_settings(player).unwrap();
        let party_before = simulation.party_roster.clone();
        let report_before = simulation.combat_report().cloned();
        simulation.world.set_position(player, entrance);
        let result = simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();

        assert_eq!(result.world_transfers().len(), 1);
        assert_eq!(result.world_transfers()[0].ground_unit_id(), Some(unit_id));
        assert!(simulation.combat_active());
        assert_eq!(
            simulation.combat_session.rosters(),
            Some((&[player][..], &[enemy][..]))
        );
        assert_eq!(simulation.party_roster, party_before);
        assert_eq!(simulation.threat_target(player), Some(enemy));
        assert_eq!(
            simulation.perception_settings(player),
            Ok(perception_before)
        );
        assert_eq!(simulation.combat_report().cloned(), report_before);
        assert_eq!(
            simulation.world().entity(player).unwrap().position(),
            WorldPosition::try_new(6.0, 0.0, 6.0).unwrap()
        );
        let remaining = simulation
            .ground_unit_projections()
            .into_iter()
            .find(|projected| projected.id() == unit_id)
            .unwrap()
            .warp_portal()
            .unwrap()
            .remaining_entries();
        assert_eq!(remaining, 7);
    }

    #[test]
    fn warp_portal_uses_rank_plus_six_entries_then_retires() {
        let (content, mut simulation, player) = warp_fixture(1, 1, 100);
        let entrance = WorldPosition::try_new(2.0, 0.0, 0.0).unwrap();
        let unit_id = complete_warp_cast(
            &content,
            &mut simulation,
            player,
            1,
            WarpPortalDestination::SavePoint,
            entrance,
        );
        let portal = simulation
            .ground_unit_projections()
            .into_iter()
            .find(|portal| portal.id() == unit_id)
            .unwrap()
            .warp_portal()
            .unwrap()
            .clone();
        while simulation.tick().saturating_add(1) < portal.opens_at_tick() {
            simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        for entry in 0..7 {
            simulation.world.set_position(player, entrance);
            let result = simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
            assert_eq!(result.world_transfers().len(), 1, "entry {entry}");
            if entry < 6 {
                assert!(simulation.ground_units.contains_key(&unit_id));
                simulation.world.set_position(player, WorldPosition::ZERO);
                simulation
                    .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                    .unwrap();
            }
        }
        assert!(!simulation.ground_units.contains_key(&unit_id));
    }

    #[test]
    fn portal_entry_occupancy_survives_save_and_suppresses_same_footprint_repeat() {
        let (content, mut simulation, player) = warp_fixture(1, 1, 100);
        let entrance = WorldPosition::try_new(2.0, 0.0, 0.0).unwrap();
        let destination = WorldPosition::try_new(2.2, 0.0, 0.0).unwrap();
        assert!(simulation.set_world_save_point("forest", destination));
        let unit_id = complete_warp_cast(
            &content,
            &mut simulation,
            player,
            1,
            WarpPortalDestination::SavePoint,
            entrance,
        );
        let portal = simulation
            .ground_unit_projections()
            .into_iter()
            .find(|portal| portal.id() == unit_id)
            .unwrap()
            .warp_portal()
            .unwrap()
            .clone();
        while simulation.tick().saturating_add(1) < portal.opens_at_tick() {
            simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        simulation.world.set_position(player, entrance);
        let first_entry = simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(first_entry.world_transfers().len(), 1);
        assert_eq!(
            simulation.world().entity(player).unwrap().position(),
            destination
        );

        let snapshot = simulation.save_json(&content, "forest").unwrap();
        let mut loaded = Simulation::from_save_json(&content, "forest", &snapshot).unwrap();
        let stayed = loaded
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        assert!(stayed.world_transfers().is_empty());
        loaded.world.set_position(player, WorldPosition::ZERO);
        loaded
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        loaded.world.set_position(player, entrance);
        let recrossed = loaded
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(recrossed.world_transfers().len(), 1);
    }

    #[test]
    fn teleport_content_matches_pre_renewal_rank_cost_and_instant_timing() {
        let content = ContentPack::embedded_demo().unwrap();
        let skill = content.skill("al_teleport").unwrap();
        assert_eq!(skill.max_rank(), 2);
        assert_eq!(
            skill.world_transfer(),
            Some(crate::SkillWorldTransfer::Teleport)
        );
        for (rank, mana_cost) in [(1, 10), (2, 9)] {
            let parameters = skill.rank_parameters(rank).unwrap();
            assert_eq!(parameters.mana_cost(), mana_cost);
            assert_eq!(parameters.cast_ticks(), 0);
            assert_eq!(parameters.cooldown_ticks(), 0);
            assert_eq!(parameters.gcd_ticks(), 0);
            assert_eq!(parameters.recovery_ticks(), 0);
            assert!(parameters.effect_ids().is_empty());
        }
        let tree = content.skill_tree("healer").unwrap();
        let teleport_one = tree.node("acolyte_al_teleport_rank_1").unwrap();
        assert!(
            teleport_one
                .skill_prerequisites()
                .iter()
                .any(|prerequisite| {
                    prerequisite.skill_id() == "al_ruwach" && prerequisite.rank() == 1
                })
        );
        let teleport_two = tree.node("acolyte_al_teleport_rank_2").unwrap();
        assert!(
            teleport_two
                .skill_prerequisites()
                .iter()
                .any(|prerequisite| {
                    prerequisite.skill_id() == "al_teleport" && prerequisite.rank() == 1
                })
        );
    }

    #[test]
    fn teleport_random_selection_is_deterministic_and_spends_rank_cost() {
        let (content, first, player) = fixture();
        let mut second = first.clone();
        let candidates = vec![
            WorldPosition::try_new(20.0, 0.0, 10.0).unwrap(),
            WorldPosition::try_new(10.0, 0.0, 8.0).unwrap(),
            WorldPosition::try_new(10.0, 0.0, 8.0).unwrap(),
        ];
        let request = teleport(
            player,
            1,
            TeleportDestination::Random,
            candidates.clone(),
            false,
            "forest",
        );
        let mut first = first;
        let first_result = first
            .advance_combat_tick(
                &content,
                std::slice::from_ref(&request),
                &LineOfSightResults::new(),
            )
            .unwrap();
        let second_result = second
            .advance_combat_tick(&content, &[request], &LineOfSightResults::new())
            .unwrap();
        assert!(first_result.combat_rejections().is_empty());
        assert_eq!(
            first_result.world_transfers(),
            second_result.world_transfers()
        );
        assert_eq!(mp(&first, player), 90);
        assert_eq!(
            first.world().entity(player).unwrap().position(),
            first_result.world_transfers()[0].to().position()
        );
        assert!(candidates.contains(&first_result.world_transfers()[0].to().position()));
        assert!(first_result.combat_events().iter().any(|event| matches!(
            event,
            super::super::CombatEvent::CastCompleted { actor, skill_id, skill_rank: 1, .. }
                if *actor == player && skill_id == "al_teleport"
        )));

        let (_, mut rank_two, player_two) = fixture();
        let rank_two_result = rank_two
            .advance_combat_tick(
                &content,
                &[teleport(
                    player_two,
                    2,
                    TeleportDestination::Random,
                    candidates,
                    false,
                    "forest",
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(rank_two_result.combat_rejections().is_empty());
        assert_eq!(mp(&rank_two, player_two), 91);
        assert_eq!(rank_two_result.world_transfers().len(), 1);
    }

    #[test]
    fn teleport_rank_two_save_point_works_and_rank_one_save_point_rejects_atomically() {
        let (content, mut simulation, player) = fixture();
        let before = mp(&simulation, player);
        let rank_one = teleport(
            player,
            1,
            TeleportDestination::SavePoint,
            Vec::new(),
            true,
            "forest",
        );
        let rejected = simulation
            .advance_combat_tick(&content, &[rank_one], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::TeleportDestinationUnavailable
        );
        assert_eq!(mp(&simulation, player), before);

        let rank_two = teleport(
            player,
            2,
            TeleportDestination::SavePoint,
            Vec::new(),
            true,
            "forest",
        );
        let accepted = simulation
            .advance_combat_tick(&content, &[rank_two], &LineOfSightResults::new())
            .unwrap();
        assert!(accepted.combat_rejections().is_empty());
        assert_eq!(mp(&simulation, player), before - 9);
        assert_eq!(
            simulation.world().entity(player).unwrap().position(),
            WorldPosition::try_new(42.0, 0.0, 3.0).unwrap()
        );
    }

    #[test]
    fn teleport_flags_identity_and_placement_reject_before_sp_but_no_return_does_not_block_it() {
        let (content, mut simulation, player) = fixture();
        let safe_candidate = WorldPosition::try_new(8.0, 0.0, 8.0).unwrap();
        let before = mp(&simulation, player);

        let no_candidates = teleport(
            player,
            1,
            TeleportDestination::Random,
            Vec::new(),
            false,
            "forest",
        );
        let rejected = simulation
            .advance_combat_tick(&content, &[no_candidates], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::TeleportDestinationUnavailable
        );
        assert_eq!(mp(&simulation, player), before);

        let blocked_save_point = teleport(
            player,
            2,
            TeleportDestination::SavePoint,
            Vec::new(),
            false,
            "forest",
        );
        let rejected = simulation
            .advance_combat_tick(&content, &[blocked_save_point], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::TeleportDestinationUnavailable
        );
        assert_eq!(mp(&simulation, player), before);

        let mismatched_map = teleport(
            player,
            1,
            TeleportDestination::Random,
            vec![safe_candidate],
            false,
            "another_map",
        );
        let rejected = simulation
            .advance_combat_tick(&content, &[mismatched_map], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::TeleportDestinationUnavailable
        );
        assert_eq!(mp(&simulation, player), before);

        simulation
            .configure_world_map(
                "forest",
                MapFlags::new(true, true, false, true, false, true),
            )
            .unwrap();
        let forbidden = teleport(
            player,
            1,
            TeleportDestination::Random,
            vec![safe_candidate],
            false,
            "forest",
        );
        let rejected = simulation
            .advance_combat_tick(&content, &[forbidden], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::TeleportForbidden
        );
        assert_eq!(mp(&simulation, player), before);

        simulation
            .configure_world_map(
                "forest",
                MapFlags::new(false, true, false, true, false, true),
            )
            .unwrap();
        let allowed = teleport(
            player,
            1,
            TeleportDestination::Random,
            vec![safe_candidate],
            false,
            "forest",
        );
        let accepted = simulation
            .advance_combat_tick(&content, &[allowed], &LineOfSightResults::new())
            .unwrap();
        assert!(accepted.combat_rejections().is_empty());
        assert_eq!(mp(&simulation, player), before - 10);
    }

    #[test]
    fn active_combat_teleport_preserves_session_party_target_and_ground_state() {
        let (content, mut simulation, player) = fixture();
        let enemy = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(0, 0),
                Faction::Enemy,
                WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        simulation
            .start_combat_session(&[player], &[enemy])
            .unwrap();
        let perception_before = simulation.perception_settings(player).unwrap();
        let report_before = simulation.combat_report().cloned();
        assert!(
            simulation
                .threats
                .establish_engagement(&simulation.world, player, enemy)
        );
        simulation.ground_units.insert(
            super::super::GroundUnitId::from_raw(90),
            super::super::GroundUnit::new(
                super::super::GroundUnitId::from_raw(90),
                player,
                Faction::Ally,
                "al_pneuma".to_owned(),
                WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
                1,
                u64::MAX,
            ),
        );
        let transfer_to = WorldPosition::try_new(9.0, 0.0, 9.0).unwrap();
        let result = simulation
            .advance_combat_tick(
                &content,
                &[teleport(
                    player,
                    1,
                    TeleportDestination::Random,
                    vec![transfer_to],
                    false,
                    "forest",
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(result.combat_rejections().is_empty());
        assert!(simulation.combat_active());
        let (allies, enemies) = simulation.combat_session.rosters().unwrap();
        assert_eq!(allies, &[player]);
        assert_eq!(enemies, &[enemy]);
        assert_eq!(simulation.threat_target(player), Some(enemy));
        assert_eq!(simulation.ground_unit_projections().len(), 1);
        assert_eq!(
            simulation.perception_settings(player),
            Ok(perception_before)
        );
        assert_eq!(simulation.combat_report().cloned(), report_before);
        assert_eq!(
            simulation.world().entity(player).unwrap().position(),
            transfer_to
        );
    }

    #[test]
    fn teleport_rejects_while_another_skill_is_casting_and_plain_skill_request_has_no_destination()
    {
        let (content, mut simulation, player) = fixture();
        let plain = CombatRequest::use_skill(player, player, "al_teleport");
        let before_plain = mp(&simulation, player);
        let rejected = simulation
            .advance_combat_tick(&content, &[plain], &LineOfSightResults::new())
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::TeleportDestinationUnavailable
        );
        assert_eq!(mp(&simulation, player), before_plain);

        let cast = simulation
            .advance_combat_tick(
                &content,
                &[CombatRequest::use_skill_at_rank(
                    player,
                    player,
                    "al_angelus",
                    1,
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(cast.combat_rejections().is_empty());
        assert!(simulation.combat_status(player).unwrap().cast().is_some());
        let before_teleport = mp(&simulation, player);
        let rejected = simulation
            .advance_combat_tick(
                &content,
                &[teleport(
                    player,
                    1,
                    TeleportDestination::Random,
                    vec![WorldPosition::try_new(7.0, 0.0, 7.0).unwrap()],
                    false,
                    "forest",
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert_eq!(
            rejected.combat_rejections()[0].reason(),
            CombatRejectionReason::AlreadyCasting
        );
        assert_eq!(mp(&simulation, player), before_teleport);
    }

    #[test]
    fn active_combat_save_remains_blocked_by_the_existing_save_boundary() {
        let content = ContentPack::embedded_demo().unwrap();
        let mut simulation = Simulation::new();
        let ally = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        let enemy = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(0, 0),
                Faction::Enemy,
                WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        simulation.start_combat_session(&[ally], &[enemy]).unwrap();
        assert_eq!(
            simulation.save_json(&content, "forest").unwrap_err(),
            crate::SaveError::ActiveCombat
        );
    }

    #[test]
    fn map_change_clears_only_map_local_ground_units_and_requires_new_identity() {
        let (_content, mut simulation, player) = fixture();
        simulation.ground_units.insert(
            super::super::GroundUnitId::from_raw(91),
            super::super::GroundUnit::new(
                super::super::GroundUnitId::from_raw(91),
                player,
                Faction::Ally,
                "al_pneuma".to_owned(),
                WorldPosition::ZERO,
                1,
                u64::MAX,
            ),
        );
        assert_eq!(simulation.ground_unit_projections().len(), 1);
        assert!(
            simulation
                .configure_world_map("cave", MapFlags::default())
                .unwrap()
        );
        assert_eq!(simulation.world_map_id(), Some("cave"));
        assert!(simulation.ground_unit_projections().is_empty());
        assert!(simulation.world_save_point().is_none());
        assert!(simulation.ensure_world_save_point("cave", WorldPosition::ZERO));
        assert_eq!(simulation.world_save_point().unwrap().map_id(), "cave");
    }

    #[test]
    fn no_save_blocks_save_point_registration_but_does_not_block_teleport_to_existing_point() {
        let (content, mut simulation, player) = fixture();
        let existing = simulation.world_save_point().unwrap();
        simulation
            .configure_world_map(
                "forest",
                MapFlags::new(false, false, false, false, true, false),
            )
            .unwrap();
        assert!(
            !simulation
                .set_world_save_point("forest", WorldPosition::try_new(5.0, 0.0, 6.0).unwrap())
        );
        assert!(!simulation.ensure_world_save_point("forest", WorldPosition::ZERO));
        assert_eq!(simulation.world_save_point(), Some(existing.clone()));

        let result = simulation
            .advance_combat_tick(
                &content,
                &[teleport(
                    player,
                    2,
                    TeleportDestination::SavePoint,
                    Vec::new(),
                    true,
                    "forest",
                )],
                &LineOfSightResults::new(),
            )
            .unwrap();
        assert!(result.combat_rejections().is_empty());
        assert_eq!(
            simulation.world().entity(player).unwrap().position(),
            existing.position()
        );
    }
}
