use serde::{Deserialize, Serialize};

use crate::{EntityId, WorldPosition};

use super::{CombatRequest, Simulation};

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
}

impl WorldTransfer {
    pub(crate) const fn new(actor: EntityId, from: WorldPosition, to: MapDestination) -> Self {
        Self { actor, from, to }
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
    use crate::{CombatRejectionReason, ContentPack, Faction, Health, LineOfSightResults, Mana};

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
