use healer_duty_core::{
    BehaviorCombatRequest, BehaviorContext, BehaviorDecision, BehaviorMovementRequest,
    BehaviorTelegraph, BuiltinRoutineProvider, ContentPack, EntityId, Faction, FieldActorIdentity,
    FieldActorKind, GrowthDecision, GrowthDomain, Health, HealthObservation, LineOfSightResults,
    Mana, NpcAssignment, NpcRole, NpcSpatialCandidate, NpcSpatialSnapshot, ObservationTier,
    PartyDecision, PartyOrder, PerceptionAxis, RoutineFailureKind, RoutineMovementKind,
    RoutineProvider, RoutineProviderError, SenseLevel, Simulation, TrainingCommand, WorldPosition,
};

struct Fixture {
    content: ContentPack,
    simulation: Simulation,
    tank: EntityId,
    enemy: EntityId,
    outsider: EntityId,
    los: LineOfSightResults,
}

fn fixture() -> Fixture {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, 4.0).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(0.5, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let outsider = simulation
        .spawn_entity_with_state(
            Health::new(50, 50),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(0.75, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[enemy],
            &[NpcAssignment::new(tank, NpcRole::Tank, Some(player))],
        )
        .unwrap();

    let mut los = LineOfSightResults::new();
    los.clear(tank, enemy);
    los.clear(enemy, tank);
    los.clear(player, enemy);
    los.clear(enemy, player);
    Fixture {
        content,
        simulation,
        tank,
        enemy,
        outsider,
        los,
    }
}

fn ordered_two_enemy_fixture() -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    EntityId,
    EntityId,
    LineOfSightResults,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(150, 150),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 1.0).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(2.0, 0.0, 0.5).unwrap(),
        )
        .unwrap();
    let first_enemy = simulation
        .spawn_entity_with_state(
            Health::new(150, 150),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(0.5, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let second_enemy = simulation
        .spawn_entity_with_state(
            Health::new(150, 150),
            Mana::new(100, 100),
            Faction::Enemy,
            WorldPosition::try_new(-0.5, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let tank_assignment = NpcAssignment::new(tank, NpcRole::Tank, Some(player));
    let caster_assignment = NpcAssignment::new(second_enemy, NpcRole::Enemy, None);
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[first_enemy, second_enemy],
            &[tank_assignment, caster_assignment],
        )
        .unwrap();
    simulation
        .set_party_order(&content, PartyOrder::Attack(first_enemy))
        .unwrap();

    let mut los = LineOfSightResults::new();
    for source in [player, tank, first_enemy, second_enemy] {
        for target in [player, tank, first_enemy, second_enemy] {
            if source != target {
                los.clear(source, target);
            }
        }
    }
    (
        content,
        simulation,
        player,
        tank,
        first_enemy,
        second_enemy,
        los,
    )
}

fn registered_monster_fixture(
    definition_id: &str,
    monster_mana: Mana,
) -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    EntityId,
    LineOfSightResults,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(150, 150),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, 0.5).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let slime = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            monster_mana,
            Faction::Enemy,
            WorldPosition::try_new(0.5, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            slime,
            FieldActorIdentity::new(FieldActorKind::Monster, definition_id, "試験モンスター"),
            Some(NpcAssignment::new(slime, NpcRole::Enemy, None)),
        )
        .unwrap();
    let tank_assignment = NpcAssignment::new(tank, NpcRole::Tank, Some(player));
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[slime],
            &[
                tank_assignment,
                NpcAssignment::new(slime, NpcRole::Enemy, None),
            ],
        )
        .unwrap();
    let mut los = LineOfSightResults::new();
    for (source, target) in [(player, tank), (player, slime), (tank, slime)] {
        los.clear(source, target);
        los.clear(target, source);
    }
    (content, simulation, player, tank, slime, los)
}

fn guardian_routine_fixture() -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    EntityId,
    LineOfSightResults,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    simulation
        .configure_boss_encounter(&content, "forest_guardian")
        .unwrap();
    simulation
        .set_boss_spawn_candidates(&content, "forest_guardian", &[0])
        .unwrap();
    let guardian = simulation.boss_actor("forest_guardian").unwrap();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, -22.0).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(500, 500),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, -23.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    let tank_assignment = NpcAssignment::new(tank, NpcRole::Tank, Some(player));
    simulation
        .register_field_actor(
            &content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
            Some(tank_assignment.clone()),
        )
        .unwrap();
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[guardian],
            &[
                tank_assignment,
                NpcAssignment::new(guardian, NpcRole::Enemy, None),
            ],
        )
        .unwrap();
    let mut los = LineOfSightResults::new();
    for source in [player, tank, guardian] {
        for target in [player, tank, guardian] {
            if source != target {
                los.clear(source, target);
            }
        }
    }
    (content, simulation, player, tank, guardian, los)
}

struct FixedActorDecision {
    actor: EntityId,
    decision: BehaviorDecision,
}

impl RoutineProvider for FixedActorDecision {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.actor() == self.actor {
            Ok(self.decision.clone())
        } else {
            Ok(BehaviorDecision::default())
        }
    }
}

struct ProbeMonsterSkills {
    actor: EntityId,
    target: EntityId,
    skill_id: &'static str,
    observed: Vec<String>,
}

impl RoutineProvider for ProbeMonsterSkills {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.actor() != self.actor {
            return Ok(BehaviorDecision::default());
        }
        self.observed = context
            .skills()
            .iter()
            .map(|skill| skill.id().to_owned())
            .collect();
        Ok(
            BehaviorDecision::default().with_combat(BehaviorCombatRequest::UseSkill {
                skill_id: self.skill_id.to_owned(),
                target: self.target,
            }),
        )
    }
}

struct ChooseApproachCandidate {
    actor: EntityId,
    focus_target: EntityId,
    movement_target: EntityId,
}

impl RoutineProvider for ChooseApproachCandidate {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.actor() != self.actor {
            return Ok(BehaviorDecision::default());
        }
        let candidate = context
            .movement_candidates(self.movement_target)
            .and_then(|candidates| candidates.first())
            .ok_or_else(|| RoutineProviderError::new("test movement candidate missing"))?;
        Ok(BehaviorDecision::default()
            .with_target(self.focus_target)
            .with_movement(BehaviorMovementRequest::SelectCandidate {
                candidate: candidate.id(),
                kind: RoutineMovementKind::Approach,
            }))
    }
}

struct EvadeUnorderedCaster {
    actor: EntityId,
    focus_target: EntityId,
    caster: EntityId,
    selected: bool,
}

impl RoutineProvider for EvadeUnorderedCaster {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.actor() != self.actor
            || !context.telegraphs().iter().any(|warning| {
                warning.caster() == self.caster
                    && warning.reaction_ready()
                    && warning.endangers_self()
            })
        {
            return Ok(BehaviorDecision::default());
        }
        let candidate = context
            .movement_candidates(self.caster)
            .and_then(|candidates| candidates.get(1))
            .ok_or_else(|| RoutineProviderError::new("test evade candidate missing"))?;
        self.selected = true;
        Ok(BehaviorDecision::default()
            .with_target(self.focus_target)
            .with_movement(BehaviorMovementRequest::SelectCandidate {
                candidate: candidate.id(),
                kind: RoutineMovementKind::Evade,
            }))
    }
}

fn area_telegraph_fixture() -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    LineOfSightResults,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let mut spawn = |faction, health, mana, position| {
        simulation
            .spawn_entity_with_state(health, mana, faction, position)
            .unwrap()
    };
    let player = spawn(
        Faction::Ally,
        Health::new(100, 100),
        Mana::new(100, 100),
        WorldPosition::ZERO,
    );
    let tank = spawn(
        Faction::Ally,
        Health::new(180, 180),
        Mana::new(100, 100),
        WorldPosition::try_new(0.1, 0.0, 0.0).unwrap(),
    );
    let melee = spawn(
        Faction::Ally,
        Health::new(110, 110),
        Mana::new(0, 0),
        WorldPosition::try_new(0.0, 0.0, 0.1).unwrap(),
    );
    let mage = spawn(
        Faction::Ally,
        Health::new(120, 120),
        Mana::new(100, 100),
        WorldPosition::try_new(0.1, 0.0, 0.1).unwrap(),
    );
    let enemy = spawn(
        Faction::Enemy,
        Health::new(750, 750),
        Mana::new(100, 100),
        WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
    );
    let allies = [player, tank, melee, mage];
    let enemies = [enemy];
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player))
            .with_personality_profile_id("slow_reactor"),
        NpcAssignment::new(melee, NpcRole::Melee, Some(player)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(player)),
        NpcAssignment::new(enemy, NpcRole::Enemy, None),
    ];
    simulation
        .start_autonomous_combat_session(&content, &allies, &enemies, &assignments)
        .unwrap();

    let mut los = LineOfSightResults::new();
    for source in allies.into_iter().chain(enemies) {
        for target in allies.into_iter().chain(enemies) {
            if source != target {
                los.clear(source, target);
            }
        }
    }
    (content, simulation, tank, enemy, los)
}

#[derive(Default)]
struct CaptureBehaviorTelegraphs {
    observer: Option<EntityId>,
    tick: Option<u64>,
    telegraphs: Vec<BehaviorTelegraph>,
}

impl RoutineProvider for CaptureBehaviorTelegraphs {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() == NpcRole::Tank {
            self.observer = Some(context.actor());
            self.tick = Some(context.tick());
            self.telegraphs = context.telegraphs().to_vec();
        }
        Ok(BehaviorDecision::default())
    }
}

#[test]
fn behavior_context_exposes_only_telegraphs_recognized_for_its_actor() {
    let (content, mut simulation, tank, enemy, los) = area_telegraph_fixture();
    let opening = simulation
        .advance_autonomous_combat_tick(&content, &[], &los)
        .unwrap();
    assert!(opening.combat_events().iter().any(|event| matches!(
        event,
        healer_duty_core::CombatEvent::CastStarted { actor, skill_id, .. }
            if *actor == enemy && skill_id == "enemy_sweep"
    )));

    let spatial = healer_duty_core::NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut capture = CaptureBehaviorTelegraphs::default();
    for _ in 0..12 {
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut capture,
            )
            .unwrap();
        assert!(result.failures().is_empty());
        if capture
            .telegraphs
            .iter()
            .any(|telegraph| telegraph.caster() == enemy)
        {
            break;
        }
    }
    assert_eq!(capture.observer, Some(tank));
    let tick = capture.tick.unwrap();
    let [telegraph] = capture.telegraphs.as_slice() else {
        panic!("the actor should receive only its recognized active warning");
    };
    assert_eq!(telegraph.caster(), enemy);
    assert!(telegraph.first_observed_tick() <= tick);
    assert!(telegraph.reaction_delay_ticks() > 0);
    assert_eq!(
        telegraph.reaction_ticks_remaining(),
        telegraph
            .first_observed_tick()
            .saturating_add(telegraph.reaction_delay_ticks())
            .saturating_sub(tick)
    );
}

#[derive(Default)]
struct CaptureBehaviorOrder {
    calls: Vec<(NpcRole, EntityId)>,
}

impl RoutineProvider for CaptureBehaviorOrder {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.calls.push((context.role(), context.actor()));
        Ok(BehaviorDecision::default())
    }
}

#[test]
fn behavior_provider_keeps_role_then_entity_id_order() {
    let (content, mut simulation, tank, enemy, los) = area_telegraph_fixture();
    let melee = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.role() == NpcRole::Melee)
        .unwrap()
        .actor();
    let mage = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.role() == NpcRole::Mage)
        .unwrap()
        .actor();
    let spatial = healer_duty_core::NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = CaptureBehaviorOrder::default();

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(result.failures().is_empty());
    assert_eq!(
        provider.calls,
        vec![
            (NpcRole::Tank, tank),
            (NpcRole::Melee, melee),
            (NpcRole::Mage, mage),
            (NpcRole::Enemy, enemy),
        ]
    );
}

struct LegalTankAttack(EntityId);

impl RoutineProvider for LegalTankAttack {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() != NpcRole::Tank {
            return Ok(BehaviorDecision::default());
        }
        assert!(
            context.perception().entity(self.0).is_none(),
            "an entity outside the active session is not in the provider projection"
        );
        let enemy = context
            .session_targets()
            .iter()
            .copied()
            .find(|target| {
                context
                    .perception()
                    .entity(*target)
                    .is_some_and(|entity| entity.faction() == Faction::Enemy)
            })
            .ok_or_else(|| RoutineProviderError::new("session target missing"))?;
        let skill = context
            .skills()
            .iter()
            .find(|skill| skill.id() == "taunt")
            .map(|skill| skill.id().to_owned())
            .ok_or_else(|| RoutineProviderError::new("taunt missing"))?;
        Ok(BehaviorDecision::default()
            .with_combat(BehaviorCombatRequest::UseSkill {
                skill_id: skill,
                target: enemy,
            })
            .with_movement(BehaviorMovementRequest::Stop))
    }
}

#[test]
fn injected_provider_uses_host_bound_actor_and_the_normal_combat_request_path() {
    let mut fixture = fixture();
    let spatial = fixture.simulation.npc_spatial_queries(&fixture.content);
    let snapshot = spatial.iter().fold(
        healer_duty_core::NpcSpatialSnapshot::new(),
        |mut snapshot, query| {
            snapshot.set_candidates(query.actor(), query.target(), Vec::new());
            snapshot
        },
    );
    let mut provider = LegalTankAttack(fixture.outsider);

    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &snapshot,
            &mut provider,
        )
        .unwrap();

    let action = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == fixture.tank)
        .unwrap();
    assert!(matches!(
        action.request(),
        Some(healer_duty_core::CombatRequest::UseSkill {
            actor,
            target,
            skill_id,
            ..
        })
            if *actor == fixture.tank && *target == fixture.enemy && skill_id == "taunt"
    ));
    assert!(result.failures().is_empty());
}

#[test]
fn external_monster_context_and_requests_are_limited_to_its_current_loadout() {
    let (content, mut simulation, player, _tank, slime, los) =
        registered_monster_fixture("slime", Mana::default());
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = ProbeMonsterSkills {
        actor: slime,
        target: player,
        skill_id: "enemy_strike",
        observed: Vec::new(),
    };

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert_eq!(provider.observed, ["slime_slam"]);
    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(slime) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
    assert!(
        !result
            .tick_result()
            .combat_rejections()
            .iter()
            .any(|rejection| {
                rejection.actor() == slime
                    && rejection.reason() == healer_duty_core::CombatRejectionReason::UnknownSkill
            })
    );
    let action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == slime)
        .unwrap();
    assert!(!matches!(
        action.request(),
        Some(healer_duty_core::CombatRequest::UseSkill { skill_id, .. })
            if skill_id == "enemy_strike"
    ));
}

struct CaptureMonsterContext {
    actor: EntityId,
    seen: bool,
}

impl RoutineProvider for CaptureMonsterContext {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.actor() != self.actor {
            return Ok(BehaviorDecision::default());
        }
        self.seen = context.monster_definition_id() == Some("poison_spider")
            && context.spatial_targets().iter().any(|target| {
                target.id() != self.actor
                    && target.line_of_sight_clear()
                    && target.distance_m().is_finite()
            })
            && context.monster_loadout().is_some_and(|loadout| {
                loadout.primary_skill_id() == "spider_bite"
                    && loadout.secondary_skill_id() == Some("spider_venom")
            })
            && context
                .skills()
                .iter()
                .any(|skill| skill.id() == "spider_bite" && skill.ready());
        Ok(BehaviorDecision::default())
    }
}

#[test]
fn monster_behavior_context_projects_species_current_loadout_and_perceived_spatial_targets() {
    let (content, mut simulation, _player, _tank, spider, los) =
        registered_monster_fixture("poison_spider", Mana::new(60, 60));
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = CaptureMonsterContext {
        actor: spider,
        seen: false,
    };

    simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(
        provider.seen,
        "external behavior DTO must contain only the active species loadout and legal spatial targets"
    );
}

#[test]
fn an_authorized_monster_skill_still_uses_the_normal_mana_rejection() {
    let (content, mut simulation, player, _tank, caster, los) =
        registered_monster_fixture("forest_caster", Mana::new(0, 60));
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = ProbeMonsterSkills {
        actor: caster,
        target: player,
        skill_id: "caster_bolt",
        observed: Vec::new(),
    };

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert_eq!(provider.observed, ["caster_bolt", "caster_staff"]);
    assert!(!result.failures().iter().any(|failure| {
        failure.actor() == Some(caster) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
    assert!(
        result
            .tick_result()
            .combat_rejections()
            .iter()
            .any(|rejection| {
                rejection.actor() == caster
                    && rejection.reason() == healer_duty_core::CombatRejectionReason::NotEnoughMana
            })
    );
}

#[test]
fn external_caster_mana_fallback_keeps_the_content_staff_range_band() {
    let (content, mut simulation, player, _tank, caster, mut los) =
        registered_monster_fixture("forest_caster", Mana::new(0, 60));
    let target = simulation.threat_target(caster).unwrap_or(player);
    simulation
        .commit_space_positions(&[
            (target, WorldPosition::try_new(7.0, 0.0, 0.0).unwrap()),
            (caster, WorldPosition::try_new(0.0, 0.0, 0.5).unwrap()),
        ])
        .unwrap();
    los.clear(caster, target);
    let spatial_position = WorldPosition::try_new(6.0, 0.0, 0.0).unwrap();
    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        caster,
        target,
        vec![NpcSpatialCandidate::new(
            spatial_position,
            true,
            1.0,
            healer_duty_core::LineOfSight::Clear,
        )],
    );
    let mut provider = ChooseApproachCandidate {
        actor: caster,
        focus_target: target,
        movement_target: target,
    };

    simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    let action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == caster)
        .unwrap();
    assert_eq!(action.movement().minimum_range_m(), 0);
    assert_eq!(action.movement().preferred_range_m(), 1);
    assert_eq!(action.movement().maximum_range_m(), 2);
}

#[test]
fn explicit_party_attack_rejects_an_external_hostile_request_for_another_enemy() {
    let (content, mut simulation, _player, tank, first_enemy, second_enemy, los) =
        ordered_two_enemy_fixture();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = FixedActorDecision {
        actor: tank,
        decision: BehaviorDecision::default()
            .with_target(second_enemy)
            .with_combat(BehaviorCombatRequest::UseSkill {
                skill_id: "taunt".to_owned(),
                target: second_enemy,
            }),
    };

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(tank) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
    assert_eq!(simulation.party_order(), PartyOrder::Attack(first_enemy));
    let action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == tank)
        .unwrap();
    assert!(!matches!(
        action.request(),
        Some(healer_duty_core::CombatRequest::UseSkill { target, .. })
            if *target == second_enemy
    ));
}

#[test]
fn explicit_party_attack_keeps_a_designated_hostile_request_legal() {
    let (content, mut simulation, _player, tank, first_enemy, _second_enemy, los) =
        ordered_two_enemy_fixture();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = FixedActorDecision {
        actor: tank,
        decision: BehaviorDecision::default()
            .with_target(first_enemy)
            .with_combat(BehaviorCombatRequest::UseSkill {
                skill_id: "taunt".to_owned(),
                target: first_enemy,
            }),
    };

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(!result.failures().iter().any(|failure| {
        failure.actor() == Some(tank) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
    let action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == tank)
        .unwrap();
    assert!(matches!(
        action.request(),
        Some(healer_duty_core::CombatRequest::UseSkill { target, skill_id, .. })
            if *target == first_enemy && skill_id == "taunt"
    ));
}

#[test]
fn hostile_focus_and_combat_targets_must_not_contradict_each_other() {
    let (content, mut simulation, _player, tank, first_enemy, second_enemy, los) =
        ordered_two_enemy_fixture();
    simulation
        .set_party_order(&content, PartyOrder::Wait)
        .unwrap();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = FixedActorDecision {
        actor: tank,
        decision: BehaviorDecision::default()
            .with_target(first_enemy)
            .with_combat(BehaviorCombatRequest::UseSkill {
                skill_id: "taunt".to_owned(),
                target: second_enemy,
            }),
    };

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(tank) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
}

#[test]
fn designated_hostile_focus_can_keep_a_friendly_self_support_request() {
    let (content, mut simulation, _player, tank, first_enemy, _second_enemy, los) =
        ordered_two_enemy_fixture();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = FixedActorDecision {
        actor: tank,
        decision: BehaviorDecision::default()
            .with_target(first_enemy)
            .with_combat(BehaviorCombatRequest::UseSkill {
                skill_id: "tank_guard".to_owned(),
                target: tank,
            }),
    };

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(!result.failures().iter().any(|failure| {
        failure.actor() == Some(tank) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
    let action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == tank)
        .unwrap();
    assert!(matches!(
        action.request(),
        Some(healer_duty_core::CombatRequest::UseSkill { target, skill_id, .. })
            if *target == tank && skill_id == "tank_guard"
    ));
}

#[test]
fn party_attack_order_does_not_bind_an_enemy_actor_to_the_party_target() {
    let (content, mut simulation, _player, tank, first_enemy, caster, los) =
        ordered_two_enemy_fixture();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = FixedActorDecision {
        actor: caster,
        decision: BehaviorDecision::default().with_target(tank).with_combat(
            BehaviorCombatRequest::UseSkill {
                skill_id: "enemy_sweep".to_owned(),
                target: tank,
            },
        ),
    };

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert_eq!(simulation.party_order(), PartyOrder::Attack(first_enemy));
    assert!(!result.failures().iter().any(|failure| {
        failure.actor() == Some(caster) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
    assert!(simulation.npc_actions().into_iter().any(|action| {
        action.actor() == caster
            && matches!(
                action.request(),
                Some(healer_duty_core::CombatRequest::UseSkill { target, skill_id, .. })
                    if *target == tank && skill_id == "enemy_sweep"
            )
    }));
}

#[test]
fn explicit_party_attack_rejects_an_approach_candidate_for_another_hostile() {
    let (content, mut simulation, _player, tank, first_enemy, second_enemy, los) =
        ordered_two_enemy_fixture();
    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        tank,
        second_enemy,
        vec![NpcSpatialCandidate::new(
            WorldPosition::try_new(0.0, 0.0, -2.0).unwrap(),
            true,
            1.0,
            healer_duty_core::LineOfSight::Clear,
        )],
    );
    let mut provider = ChooseApproachCandidate {
        actor: tank,
        focus_target: first_enemy,
        movement_target: second_enemy,
    };

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(tank) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
    let action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == tank)
        .unwrap();
    assert_ne!(
        action.movement().kind(),
        healer_duty_core::NpcMovementKind::Approach
    );
}

#[test]
fn a_dead_party_attack_target_keeps_the_existing_live_target_fallback() {
    let (content, mut simulation, _player, tank, first_enemy, second_enemy, los) =
        ordered_two_enemy_fixture();
    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: tank,
                target: first_enemy,
                amount: 150,
            }],
            &los,
        )
        .unwrap();
    assert!(!simulation.world().entity(first_enemy).unwrap().is_alive());
    assert_eq!(simulation.party_order(), PartyOrder::Attack(first_enemy));

    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = FixedActorDecision {
        actor: tank,
        decision: BehaviorDecision::default()
            .with_target(second_enemy)
            .with_combat(BehaviorCombatRequest::UseSkill {
                skill_id: "taunt".to_owned(),
                target: second_enemy,
            }),
    };
    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(!result.failures().iter().any(|failure| {
        failure.actor() == Some(tank) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
    assert!(simulation.npc_actions().into_iter().any(|action| {
        action.actor() == tank
            && matches!(
                action.request(),
                Some(healer_duty_core::CombatRequest::UseSkill { target, skill_id, .. })
                    if *target == second_enemy && skill_id == "taunt"
            )
    }));
}

#[test]
fn boss_behavior_skills_follow_the_active_phase_loadout() {
    let (content, mut simulation, player, _tank, guardian, los) = guardian_routine_fixture();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut before_phase = ProbeMonsterSkills {
        actor: guardian,
        target: player,
        skill_id: "guardian_venom",
        observed: Vec::new(),
    };
    let result = simulation
        .advance_autonomous_combat_tick_with_provider(
            &content,
            &[],
            &los,
            &spatial,
            &mut before_phase,
        )
        .unwrap();

    assert_eq!(before_phase.observed, ["guardian_crush", "guardian_strike"]);
    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(guardian) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));

    simulation
        .advance_combat_tick_with_training(
            &content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: player,
                target: guardian,
                amount: 300,
            }],
            &los,
        )
        .unwrap();
    assert_eq!(simulation.boss_phase_index("forest_guardian"), Some(1));

    let mut after_phase = ProbeMonsterSkills {
        actor: guardian,
        target: player,
        skill_id: "guardian_venom",
        observed: Vec::new(),
    };
    let mut phase_result = None;
    for _ in 0..8 {
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut after_phase,
            )
            .unwrap();
        if !after_phase.observed.is_empty() {
            phase_result = Some(result);
            break;
        }
    }
    assert_eq!(after_phase.observed, ["guardian_strike", "guardian_venom"]);
    assert!(!phase_result.unwrap().failures().iter().any(|failure| {
        failure.actor() == Some(guardian) && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
}

#[test]
fn an_external_provider_can_evade_a_non_ordered_caster() {
    let (content, mut simulation, _player, tank, first_enemy, caster, los) =
        ordered_two_enemy_fixture();
    let opening = simulation
        .advance_autonomous_combat_tick(&content, &[], &los)
        .unwrap();
    assert!(opening.combat_events().iter().any(|event| matches!(
        event,
        healer_duty_core::CombatEvent::CastStarted { actor, skill_id, .. }
            if *actor == caster && skill_id == "enemy_sweep"
    )));

    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        tank,
        caster,
        vec![
            NpcSpatialCandidate::new(
                WorldPosition::try_new(4.5, 0.0, 0.5).unwrap(),
                true,
                1.0,
                healer_duty_core::LineOfSight::Clear,
            ),
            NpcSpatialCandidate::new(
                WorldPosition::try_new(0.0, 0.0, 3.0).unwrap(),
                true,
                4.0,
                healer_duty_core::LineOfSight::Clear,
            ),
        ],
    );
    let mut provider = EvadeUnorderedCaster {
        actor: tank,
        focus_target: first_enemy,
        caster,
        selected: false,
    };
    let mut evaded = false;
    for _ in 0..20 {
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut provider,
            )
            .unwrap();
        if provider.selected {
            assert!(!result.failures().iter().any(|failure| {
                failure.actor() == Some(tank)
                    && failure.kind() == RoutineFailureKind::InvalidDecision
            }));
            evaded = simulation.npc_actions().into_iter().any(|action| {
                action.actor() == tank
                    && action.movement().kind() == healer_duty_core::NpcMovementKind::Evade
                    && action.movement().target() == Some(caster)
            });
            break;
        }
    }
    assert!(
        provider.selected,
        "the recognized warning should become actionable"
    );
    assert!(
        evaded,
        "an evade movement is allowed while another enemy is the focus"
    );
    assert_eq!(simulation.party_order(), PartyOrder::Attack(first_enemy));
}

struct InvalidTarget(EntityId);

impl RoutineProvider for InvalidTarget {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() == NpcRole::Tank {
            Ok(
                BehaviorDecision::default().with_combat(BehaviorCombatRequest::UseSkill {
                    skill_id: "taunt".to_owned(),
                    target: self.0,
                }),
            )
        } else {
            Ok(BehaviorDecision::default())
        }
    }
}

#[test]
fn injected_provider_cannot_target_an_entity_outside_the_active_session() {
    let mut fixture = fixture();
    let spatial = fixture.simulation.npc_spatial_queries(&fixture.content);
    let snapshot = spatial.iter().fold(
        healer_duty_core::NpcSpatialSnapshot::new(),
        |mut snapshot, query| {
            snapshot.set_candidates(query.actor(), query.target(), Vec::new());
            snapshot
        },
    );
    let mut provider = InvalidTarget(fixture.outsider);

    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &snapshot,
            &mut provider,
        )
        .unwrap();

    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(fixture.tank)
            && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
    let action = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == fixture.tank)
        .unwrap();
    assert!(!matches!(
        action.request(),
        Some(healer_duty_core::CombatRequest::UseSkill { target, .. })
            if *target == fixture.outsider
    ));
}

#[test]
fn legacy_tick_and_injected_builtin_provider_produce_the_same_initial_tick() {
    let mut legacy = fixture();
    let mut injected = fixture();
    let spatial = healer_duty_core::NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut builtin = BuiltinRoutineProvider;

    let legacy_result = legacy
        .simulation
        .advance_autonomous_combat_tick(&legacy.content, &[], &legacy.los)
        .unwrap();
    let injected_result = injected
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &injected.content,
            &[],
            &injected.los,
            &spatial,
            &mut builtin,
        )
        .unwrap();

    assert_eq!(
        legacy.simulation.npc_actions(),
        injected.simulation.npc_actions()
    );
    assert_eq!(legacy_result, injected_result.into_tick_result());
}

#[test]
fn builtin_provider_preserves_full_combat_actions_and_terminal_report() {
    let (content, mut legacy, _tank, _enemy, los) = area_telegraph_fixture();
    let mut injected = legacy.clone();
    let spatial = healer_duty_core::NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut builtin = BuiltinRoutineProvider;
    let mut ended = false;

    for _ in 0..800 {
        assert_eq!(
            legacy.npc_spatial_queries(&content),
            injected.npc_spatial_queries(&content),
            "the decision cadence must preserve the adapter query plan"
        );
        let expected = legacy
            .advance_autonomous_combat_tick_with_training_and_spatial(
                &content,
                &[],
                &[],
                &[],
                &los,
                &spatial,
            )
            .unwrap();
        let actual = injected
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut builtin,
            )
            .unwrap();

        assert!(actual.failures().is_empty());
        assert_eq!(&expected, actual.tick_result());
        assert_eq!(legacy.npc_actions(), injected.npc_actions());
        assert_eq!(
            legacy.npc_movement_intents(),
            injected.npc_movement_intents()
        );
        assert_eq!(legacy.snapshot(), injected.snapshot());
        assert_eq!(legacy.combat_report(), injected.combat_report());
        if legacy.combat_report().is_some() {
            ended = true;
            break;
        }
    }

    assert!(
        ended,
        "the parity run should reach its ordinary terminal report"
    );
    let expected = legacy.combat_report().unwrap();
    let actual = injected.combat_report().unwrap();
    assert_eq!(expected, actual);
    assert!(expected.actor_report(_enemy).is_some());
}

fn hunting_parity_fixture() -> (ContentPack, Simulation) {
    let mut source: serde_json::Value =
        serde_json::from_str(include_str!("../content/demo.json")).unwrap();
    let region = &mut source["spawn_regions"][0];
    region["maximum_count"] = serde_json::json!(1);
    region["initial_monsters"] = serde_json::json!(["slime"]);
    region["monster_cycle"] = serde_json::json!(["slime"]);
    region["respawn_ticks"] = serde_json::json!(2000);
    region["spawn_points"] = serde_json::json!([{"x": -16.0, "y": 0.0, "z": -24.0}]);
    for monster in source["monsters"].as_array_mut().unwrap() {
        if monster["id"] == "slime" {
            monster["max_hp"] = serde_json::json!(20);
        }
    }
    for effect in source["effects"].as_array_mut().unwrap() {
        if effect["id"] == "damage_slime_slam" {
            effect["amount"] = serde_json::json!(1);
        }
    }
    let content =
        ContentPack::load_json("phase8na-hunting-parity.json", &source.to_string()).unwrap();
    let mut simulation = Simulation::new();
    let mut spawn = |faction, health, mana, position| {
        simulation
            .spawn_entity_with_state(health, mana, faction, position)
            .unwrap()
    };
    let player = spawn(
        Faction::Ally,
        Health::new(100, 100),
        Mana::new(100, 100),
        WorldPosition::try_new(-24.0, 0.0, -24.0).unwrap(),
    );
    let tank = spawn(
        Faction::Ally,
        Health::new(180, 180),
        Mana::new(100, 100),
        WorldPosition::try_new(-24.0, 0.0, -24.0).unwrap(),
    );
    let melee = spawn(
        Faction::Ally,
        Health::new(110, 110),
        Mana::new(0, 0),
        WorldPosition::try_new(-24.5, 0.0, -24.5).unwrap(),
    );
    let mage = spawn(
        Faction::Ally,
        Health::new(120, 120),
        Mana::new(100, 100),
        WorldPosition::try_new(-23.5, 0.0, -24.5).unwrap(),
    );
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(tank)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(tank)),
    ];
    simulation
        .configure_npc_roster(&content, &assignments)
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            healer_duty_core::FieldActorIdentity::new(
                healer_duty_core::FieldActorKind::Player,
                "healer",
                "プレイヤー",
            ),
            None,
        )
        .unwrap();
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    simulation
        .set_field_spawn_candidates("forest", &[0])
        .unwrap();
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    assert!(
        simulation
            .take_field_lifecycle_events()
            .iter()
            .any(|event| matches!(event, healer_duty_core::FieldLifecycleEvent::Spawned { .. }))
    );
    simulation
        .set_party_hunting_mode(healer_duty_core::PartyHuntingMode::Camp)
        .unwrap();
    simulation.set_autonomous_hunting_enabled(true).unwrap();
    (content, simulation)
}

fn adapter_inputs_for(
    simulation: &Simulation,
    content: &ContentPack,
) -> (
    Vec<healer_duty_core::NpcSpatialQuery>,
    LineOfSightResults,
    healer_duty_core::NpcSpatialSnapshot,
) {
    let queries = simulation.npc_spatial_queries(content);
    let mut los = LineOfSightResults::new();
    let mut spatial = healer_duty_core::NpcSpatialSnapshot::new();
    for query in &queries {
        if query.actor() != query.target() {
            los.clear(query.actor(), query.target());
        }
        let Some(actor_position) = simulation
            .world()
            .entity(query.actor())
            .map(|entity| entity.position())
        else {
            continue;
        };
        spatial.set_candidates(
            query.actor(),
            query.target(),
            query
                .candidates()
                .iter()
                .copied()
                .map(|position| {
                    healer_duty_core::NpcSpatialCandidate::new(
                        position,
                        true,
                        actor_position.distance_to(position),
                        healer_duty_core::LineOfSight::Clear,
                    )
                })
                .collect(),
        );
    }
    (queries, los, spatial)
}

fn movement_step(simulation: &Simulation) -> Vec<(EntityId, WorldPosition)> {
    simulation
        .npc_movement_intents()
        .into_iter()
        .filter_map(|intent| {
            let current = simulation.world().entity(intent.actor())?.position();
            let destination = intent.destination()?;
            let distance = current.distance_to(destination);
            if distance <= 0.15 {
                return Some((intent.actor(), destination));
            }
            let ratio = (0.15 / distance) as f32;
            Some((
                intent.actor(),
                WorldPosition::try_new(
                    current.x() + (destination.x() - current.x()) * ratio,
                    current.y() + (destination.y() - current.y()) * ratio,
                    current.z() + (destination.z() - current.z()) * ratio,
                )
                .ok()?,
            ))
        })
        .collect()
}

#[test]
fn builtin_party_provider_preserves_hunting_result_and_rewards() {
    let (content, mut legacy) = hunting_parity_fixture();
    let mut injected = legacy.clone();
    let mut builtin = BuiltinRoutineProvider;
    let mut ended = false;

    for _ in 0..600 {
        let (legacy_queries, legacy_los, legacy_spatial) = adapter_inputs_for(&legacy, &content);
        let (injected_queries, injected_los, injected_spatial) =
            adapter_inputs_for(&injected, &content);
        assert_eq!(legacy_queries, injected_queries);
        assert_eq!(legacy_los, injected_los);
        assert_eq!(legacy_spatial, injected_spatial);

        let expected = legacy
            .advance_autonomous_combat_tick_with_training_and_spatial(
                &content,
                &[],
                &[],
                &[],
                &legacy_los,
                &legacy_spatial,
            )
            .unwrap();
        let actual = injected
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &injected_los,
                &injected_spatial,
                &mut builtin,
            )
            .unwrap();

        assert!(actual.failures().is_empty());
        assert_eq!(&expected, actual.tick_result());
        assert_eq!(legacy.npc_actions(), injected.npc_actions());
        assert_eq!(
            legacy.npc_movement_intents(),
            injected.npc_movement_intents()
        );
        assert_eq!(
            legacy.autonomous_hunting_state(),
            injected.autonomous_hunting_state()
        );
        assert_eq!(
            legacy.autonomous_hunting_target(),
            injected.autonomous_hunting_target()
        );
        assert_eq!(legacy.combat_report(), injected.combat_report());
        assert_eq!(legacy.snapshot(), injected.snapshot());
        let legacy_progression = legacy
            .progression_characters()
            .map(|(actor, record)| (actor, record.clone()))
            .collect::<Vec<_>>();
        let injected_progression = injected
            .progression_characters()
            .map(|(actor, record)| (actor, record.clone()))
            .collect::<Vec<_>>();
        assert_eq!(legacy_progression, injected_progression);

        let updates = movement_step(&legacy);
        assert_eq!(updates, movement_step(&injected));
        if !updates.is_empty() {
            legacy.commit_space_positions(&updates).unwrap();
            injected.commit_space_positions(&updates).unwrap();
        }
        if legacy
            .combat_report()
            .is_some_and(|report| report.outcome() == healer_duty_core::CombatOutcome::Victory)
        {
            ended = true;
            break;
        }
    }

    assert!(
        ended,
        "normal autonomous hunting should finish a rewarded field fight"
    );
    let expected = legacy.combat_report().unwrap();
    let actual = injected.combat_report().unwrap();
    assert_eq!(expected, actual);
    let rewards = expected
        .reward_summary()
        .expect("the real field victory should finalize its core reward summary");
    assert_eq!(rewards.failure(), None);
    assert_eq!(rewards.defeated_monsters().len(), 1);
    assert!(!rewards.recipients().is_empty());
}

struct UnknownSkill;

impl RoutineProvider for UnknownSkill {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() == NpcRole::Tank {
            let target = context
                .session_targets()
                .iter()
                .copied()
                .find(|target| {
                    context
                        .perception()
                        .entity(*target)
                        .is_some_and(|entity| entity.faction() == Faction::Enemy)
                })
                .unwrap();
            Ok(
                BehaviorDecision::default().with_combat(BehaviorCombatRequest::UseSkill {
                    skill_id: "not_learned_or_defined".to_owned(),
                    target,
                }),
            )
        } else {
            Ok(BehaviorDecision::default())
        }
    }
}

#[test]
fn unknown_skill_is_rejected_by_the_existing_combat_request_validator() {
    let mut fixture = fixture();
    let spatial = healer_duty_core::NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = UnknownSkill;

    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &spatial,
            &mut provider,
        )
        .unwrap();

    assert!(result.failures().is_empty());
    assert!(
        result
            .tick_result()
            .combat_rejections()
            .iter()
            .any(|rejection| rejection.actor() == fixture.tank
                && rejection.reason() == healer_duty_core::CombatRejectionReason::UnknownSkill)
    );
}

struct CancelWithoutCast;

impl RoutineProvider for CancelWithoutCast {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() == NpcRole::Tank {
            Ok(BehaviorDecision::default().with_combat(BehaviorCombatRequest::CancelCast))
        } else {
            Ok(BehaviorDecision::default())
        }
    }
}

#[test]
fn cast_cancellation_uses_the_existing_cast_state_validation() {
    let mut fixture = fixture();
    let spatial = healer_duty_core::NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = CancelWithoutCast;

    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &spatial,
            &mut provider,
        )
        .unwrap();

    assert!(result.failures().is_empty());
    assert!(
        result
            .tick_result()
            .combat_rejections()
            .iter()
            .any(|rejection| rejection.actor() == fixture.tank
                && rejection.reason() == healer_duty_core::CombatRejectionReason::NoCastToCancel)
    );
}

struct NoGrowth;

impl RoutineProvider for NoGrowth {
    fn decide_growth(
        &mut self,
        _context: &healer_duty_core::GrowthContext,
    ) -> Result<GrowthDecision, RoutineProviderError> {
        Ok(GrowthDecision::Wait)
    }
}

#[test]
fn growth_provider_receives_actor_projection_without_applying_a_decision() {
    let fixture = fixture();
    let before = fixture
        .simulation
        .progression_character(fixture.tank)
        .unwrap()
        .clone();
    let context = fixture
        .simulation
        .growth_context(&fixture.content, fixture.tank, GrowthDomain::Stats)
        .unwrap();
    assert_eq!(context.actor(), fixture.tank);
    assert!(!context.can_apply_now(), "combat is active");
    assert!(!context.skill_tree_available());
    assert!(
        context.nodes().is_empty(),
        "NPC skill tree is not implemented"
    );

    let decision = fixture
        .simulation
        .evaluate_growth_routine(
            &fixture.content,
            fixture.tank,
            GrowthDomain::Stats,
            &mut NoGrowth,
        )
        .unwrap();

    assert_eq!(decision, Some(GrowthDecision::Wait));
    assert_eq!(
        fixture.simulation.progression_character(fixture.tank),
        Some(&before),
        "8N-A evaluation is advisory and does not apply growth"
    );
}

struct SpendUnavailableStatPoint;

impl RoutineProvider for SpendUnavailableStatPoint {
    fn decide_growth(
        &mut self,
        _context: &healer_duty_core::GrowthContext,
    ) -> Result<GrowthDecision, RoutineProviderError> {
        Ok(GrowthDecision::AllocateStat {
            stat: healer_duty_core::BaseStat::Vitality,
            count: 1,
        })
    }
}

#[test]
fn growth_proposal_is_checked_with_existing_progression_rules_without_mutation() {
    let fixture = fixture();
    let before = fixture
        .simulation
        .progression_character(fixture.tank)
        .unwrap()
        .clone();
    let context = fixture
        .simulation
        .growth_context(&fixture.content, fixture.tank, GrowthDomain::Stats)
        .unwrap();
    assert_eq!(context.unspent_stat_points(), 48);
    assert!(context.maximum_base_stat().is_some());

    let result = fixture.simulation.evaluate_growth_routine(
        &fixture.content,
        fixture.tank,
        GrowthDomain::Stats,
        &mut SpendUnavailableStatPoint,
    );

    assert_eq!(
        result,
        Err(healer_duty_core::GrowthEvaluationError::InvalidDecision)
    );
    assert_eq!(
        fixture.simulation.progression_character(fixture.tank),
        Some(&before)
    );
}

#[derive(Default)]
struct CapturePerception {
    enemy_health: Option<HealthObservation>,
    enemy_mana: Option<healer_duty_core::ManaObservation>,
    enemy_mana_percentage: Option<u8>,
    self_health: Option<HealthObservation>,
}

impl RoutineProvider for CapturePerception {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() == NpcRole::Tank {
            let enemy = context
                .session_targets()
                .iter()
                .copied()
                .find(|target| {
                    context
                        .perception()
                        .entity(*target)
                        .is_some_and(|entity| entity.faction() == Faction::Enemy)
                })
                .unwrap();
            let enemy_view = context.perception().entity(enemy).unwrap();
            self.enemy_health = Some(enemy_view.health());
            self.enemy_mana = enemy_view.mana();
            self.enemy_mana_percentage = enemy_view.mana_percentage();
            self.self_health = context.self_entity().map(|entity| entity.health());
        }
        Ok(BehaviorDecision::default())
    }
}

#[test]
fn behavior_context_preserves_each_hp_and_mana_perception_tier() {
    let cases = [
        (
            SenseLevel::Untrained,
            ObservationTier::None,
            HealthObservation::Qualitative(healer_duty_core::HealthCondition::Healthy),
            false,
            None,
        ),
        (
            SenseLevel::LifeSense,
            ObservationTier::Basic,
            HealthObservation::Percentage {
                rounded_percent: 100,
            },
            false,
            Some(0),
        ),
        (
            SenseLevel::Precise,
            ObservationTier::Precise,
            HealthObservation::Exact {
                current_hp: 750,
                maximum_hp: 750,
            },
            true,
            None,
        ),
    ];
    for (sense, mana_tier, expected_health, has_exact_mana, expected_percent) in cases {
        let mut fixture = fixture();
        fixture
            .simulation
            .set_practice_access(true, &fixture.content);
        fixture
            .simulation
            .set_sense_level(fixture.tank, sense)
            .unwrap();
        fixture
            .simulation
            .set_observation_tier(fixture.tank, PerceptionAxis::Mana, mana_tier)
            .unwrap();
        let spatial = healer_duty_core::NpcSpatialSnapshot::with_generated_candidate_fallback();
        let mut provider = CapturePerception::default();

        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &spatial,
                &mut provider,
            )
            .unwrap();

        assert_eq!(provider.enemy_health, Some(expected_health));
        assert_eq!(provider.enemy_mana.is_some(), has_exact_mana);
        if has_exact_mana {
            let mana = provider.enemy_mana.unwrap();
            assert_eq!(mana.current_mp(), 0);
            assert_eq!(mana.maximum_mp(), 0);
        }
        assert_eq!(provider.enemy_mana_percentage, expected_percent);
        assert!(matches!(
            provider.self_health,
            Some(HealthObservation::Exact { .. })
        ));
    }
}

#[derive(Default)]
struct SelectLastPartyTarget {
    selected: Option<EntityId>,
}

impl RoutineProvider for SelectLastPartyTarget {
    fn decide_party(
        &mut self,
        context: &healer_duty_core::PartyContext,
    ) -> Result<PartyDecision, RoutineProviderError> {
        let Some(candidate) = context.candidates().last().copied() else {
            return Ok(PartyDecision::Wait);
        };
        self.selected = Some(candidate.target());
        Ok(PartyDecision::StartEncounter {
            candidate: candidate.id(),
        })
    }
}

#[test]
fn party_provider_can_select_only_a_core_ranked_hunt_candidate() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let mut spawn = |faction, position| {
        simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                faction,
                position,
            )
            .unwrap()
    };
    let player = spawn(
        Faction::Ally,
        WorldPosition::try_new(-24.0, 0.0, -24.0).unwrap(),
    );
    let tank = spawn(
        Faction::Ally,
        WorldPosition::try_new(-24.0, 0.0, -24.0).unwrap(),
    );
    let melee = spawn(
        Faction::Ally,
        WorldPosition::try_new(-26.0, 0.0, -22.0).unwrap(),
    );
    let mage = spawn(
        Faction::Ally,
        WorldPosition::try_new(-22.0, 0.0, -26.0).unwrap(),
    );
    let assignments = [
        NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
        NpcAssignment::new(melee, NpcRole::Melee, Some(tank)),
        NpcAssignment::new(mage, NpcRole::Mage, Some(tank)),
    ];
    simulation
        .configure_npc_roster(&content, &assignments)
        .unwrap();
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    let spawn_points = simulation.field_spawn_points("forest").unwrap();
    simulation
        .set_field_spawn_candidates("forest", &(0..spawn_points.len()).collect::<Vec<_>>())
        .unwrap();
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    let enemies = simulation
        .take_field_lifecycle_events()
        .into_iter()
        .filter_map(|event| match event {
            healer_duty_core::FieldLifecycleEvent::Spawned { actor, .. } => Some(actor),
            healer_duty_core::FieldLifecycleEvent::Despawned { .. } => None,
        })
        .collect::<Vec<_>>();
    assert!(enemies.len() >= 2);
    simulation
        .set_party_hunting_mode(healer_duty_core::PartyHuntingMode::MoveWithPlayer)
        .unwrap();
    simulation.set_autonomous_hunting_enabled(true).unwrap();

    let mut los = LineOfSightResults::new();
    let mut spatial = healer_duty_core::NpcSpatialSnapshot::new();
    for enemy in &enemies {
        los.clear(tank, *enemy);
        spatial.set_candidates(
            tank,
            *enemy,
            vec![healer_duty_core::NpcSpatialCandidate::new(
                simulation.world().entity(*enemy).unwrap().position(),
                true,
                1.0,
                healer_duty_core::LineOfSight::Clear,
            )],
        );
    }
    let mut provider = SelectLastPartyTarget::default();
    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(result.failures().is_empty());
    assert_eq!(simulation.autonomous_hunting_target(), provider.selected);
    assert!(
        provider
            .selected
            .is_some_and(|target| enemies.contains(&target))
    );
}

#[derive(Default)]
struct CountPartyCalls(usize);

impl RoutineProvider for CountPartyCalls {
    fn decide_party(
        &mut self,
        _context: &healer_duty_core::PartyContext,
    ) -> Result<PartyDecision, RoutineProviderError> {
        self.0 += 1;
        Ok(PartyDecision::Wait)
    }
}

#[test]
fn explicit_party_wait_prevents_provider_pull_decisions() {
    let (content, mut simulation) = hunting_parity_fixture();
    simulation
        .set_party_hunting_mode(healer_duty_core::PartyHuntingMode::Camp)
        .unwrap();
    simulation.set_autonomous_hunting_enabled(true).unwrap();
    simulation
        .set_party_order(&content, healer_duty_core::PartyOrder::Wait)
        .unwrap();
    simulation.set_autonomous_hunting_enabled(true).unwrap();
    let (_, los, spatial) = adapter_inputs_for(&simulation, &content);
    let mut provider = CountPartyCalls::default();

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut provider)
        .unwrap();

    assert!(result.failures().is_empty());
    assert_eq!(provider.0, 0);
    assert_eq!(simulation.party_order(), healer_duty_core::PartyOrder::Wait);
    assert_eq!(simulation.autonomous_hunting_target(), None);
}

struct ChooseSpatialCandidate;

impl RoutineProvider for ChooseSpatialCandidate {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() != NpcRole::Tank {
            return Ok(BehaviorDecision::default());
        }
        let target = context
            .session_targets()
            .iter()
            .copied()
            .find(|target| {
                context
                    .perception()
                    .entity(*target)
                    .is_some_and(|entity| entity.faction() == Faction::Enemy)
            })
            .unwrap();
        let candidate = context
            .movement_candidates(target)
            .and_then(|candidates| candidates.first())
            .expect("adapter candidate should be provided")
            .id();
        Ok(BehaviorDecision::default()
            .with_target(target)
            .with_movement(BehaviorMovementRequest::SelectCandidate {
                candidate,
                kind: RoutineMovementKind::Approach,
            }))
    }
}

#[test]
fn movement_request_resolves_an_opaque_candidate_inside_the_current_snapshot() {
    let mut fixture = fixture();
    let destination = WorldPosition::try_new(1.5, 0.0, 0.0).unwrap();
    let mut spatial = healer_duty_core::NpcSpatialSnapshot::new();
    spatial.set_candidates(
        fixture.tank,
        fixture.enemy,
        vec![healer_duty_core::NpcSpatialCandidate::new(
            destination,
            true,
            1.0,
            healer_duty_core::LineOfSight::Clear,
        )],
    );
    let mut provider = ChooseSpatialCandidate;

    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &spatial,
            &mut provider,
        )
        .unwrap();

    let action = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == fixture.tank)
        .unwrap();
    assert_eq!(
        action.movement().kind(),
        healer_duty_core::NpcMovementKind::Approach
    );
    assert_eq!(action.movement().destination(), Some(destination));
    assert!(result.failures().is_empty());
}

#[derive(Default)]
struct ReuseStaleCandidate {
    candidate: Option<healer_duty_core::RoutineCandidateId>,
}

impl RoutineProvider for ReuseStaleCandidate {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() != NpcRole::Tank {
            return Ok(BehaviorDecision::default());
        }
        let target = context
            .session_targets()
            .iter()
            .copied()
            .find(|target| {
                context
                    .perception()
                    .entity(*target)
                    .is_some_and(|entity| entity.faction() == Faction::Enemy)
            })
            .unwrap();
        let candidate = *self.candidate.get_or_insert_with(|| {
            context
                .movement_candidates(target)
                .and_then(|candidates| candidates.first())
                .expect("candidate on the first scheduled decision")
                .id()
        });
        Ok(
            BehaviorDecision::default().with_movement(BehaviorMovementRequest::SelectCandidate {
                candidate,
                kind: RoutineMovementKind::Approach,
            }),
        )
    }
}

#[test]
fn candidate_token_from_a_previous_decision_tick_is_rejected() {
    let mut fixture = fixture();
    let mut spatial = healer_duty_core::NpcSpatialSnapshot::new();
    spatial.set_candidates(
        fixture.tank,
        fixture.enemy,
        vec![healer_duty_core::NpcSpatialCandidate::new(
            WorldPosition::try_new(1.5, 0.0, 0.0).unwrap(),
            true,
            1.0,
            healer_duty_core::LineOfSight::Clear,
        )],
    );
    let mut provider = ReuseStaleCandidate::default();

    for _ in 0..4 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &spatial,
                &mut provider,
            )
            .unwrap();
    }
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &spatial,
            &mut provider,
        )
        .unwrap();

    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(fixture.tank)
            && failure.kind() == RoutineFailureKind::InvalidDecision
    }));
}

#[derive(Default)]
struct CaptureCandidateAvailability {
    candidate_count: Option<Option<usize>>,
}

impl RoutineProvider for CaptureCandidateAvailability {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() == NpcRole::Tank {
            let enemy = context
                .session_targets()
                .iter()
                .copied()
                .find(|target| {
                    context
                        .perception()
                        .entity(*target)
                        .is_some_and(|entity| entity.faction() == Faction::Enemy)
                })
                .unwrap();
            self.candidate_count = Some(
                context
                    .movement_candidates(enemy)
                    .map(|candidates| candidates.len()),
            );
        }
        Ok(BehaviorDecision::default())
    }
}

#[test]
fn behavior_context_distinguishes_unqueried_from_queried_empty_candidate_lists() {
    let mut unqueried = fixture();
    let mut provider = CaptureCandidateAvailability::default();
    unqueried
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &unqueried.content,
            &[],
            &unqueried.los,
            &healer_duty_core::NpcSpatialSnapshot::new(),
            &mut provider,
        )
        .unwrap();
    assert_eq!(provider.candidate_count, Some(None));

    let mut empty = fixture();
    let mut spatial = healer_duty_core::NpcSpatialSnapshot::new();
    spatial.set_candidates(empty.tank, empty.enemy, Vec::new());
    let mut provider = CaptureCandidateAvailability::default();
    empty
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &empty.content,
            &[],
            &empty.los,
            &spatial,
            &mut provider,
        )
        .unwrap();
    assert_eq!(provider.candidate_count, Some(Some(0)));
}

#[test]
fn injected_provider_tick_api_preserves_training_and_spatial_arguments() {
    let mut fixture = fixture();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let mut provider = FixedActorDecision {
        actor: fixture.tank,
        decision: BehaviorDecision::default().with_reason("provider-tick-api"),
    };

    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_training_and_spatial_and_provider(
            &fixture.content,
            &[],
            &[],
            &[],
            &fixture.los,
            &spatial,
            &mut provider,
        )
        .unwrap();

    assert!(result.failures().is_empty());
    assert!(
        fixture
            .simulation
            .npc_actions()
            .iter()
            .any(|action| action.actor() == fixture.tank && action.reason() == "provider-tick-api")
    );
}

#[derive(Default)]
struct FailingProvider {
    calls: usize,
}

impl RoutineProvider for FailingProvider {
    fn decide_behavior(
        &mut self,
        context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        if context.role() == NpcRole::Tank {
            self.calls += 1;
            Err(RoutineProviderError::new("expected test failure"))
        } else {
            Ok(BehaviorDecision::default())
        }
    }
}

#[test]
fn provider_error_is_distinct_and_falls_back_to_the_builtin_decision() {
    let mut legacy = fixture();
    let mut injected = fixture();
    let spatial = healer_duty_core::NpcSpatialSnapshot::with_generated_candidate_fallback();
    let legacy_result = legacy
        .simulation
        .advance_autonomous_combat_tick(&legacy.content, &[], &legacy.los)
        .unwrap();
    let mut provider = FailingProvider::default();
    let injected_result = injected
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &injected.content,
            &[],
            &injected.los,
            &spatial,
            &mut provider,
        )
        .unwrap();

    assert_eq!(provider.calls, 1);
    assert!(injected_result.failures().iter().any(|failure| {
        failure.actor() == Some(injected.tank)
            && failure.kind() == RoutineFailureKind::ProviderError
    }));
    assert_eq!(
        legacy.simulation.npc_actions(),
        injected.simulation.npc_actions()
    );
    assert_eq!(legacy_result, injected_result.into_tick_result());
}

#[derive(Default)]
struct CountBehaviorCalls {
    calls: usize,
}

impl RoutineProvider for CountBehaviorCalls {
    fn decide_behavior(
        &mut self,
        _context: &BehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.calls += 1;
        Ok(BehaviorDecision::default())
    }
}

#[test]
fn knocked_out_actor_does_not_receive_an_external_behavior_callback() {
    let mut fixture = fixture();
    fixture
        .simulation
        .advance_combat_tick_with_training(
            &fixture.content,
            &[],
            &[],
            &[TrainingCommand::Damage {
                source: fixture.enemy,
                target: fixture.tank,
                amount: 180,
            }],
            &fixture.los,
        )
        .unwrap();
    let mut provider = CountBehaviorCalls::default();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &healer_duty_core::NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut provider,
        )
        .unwrap();

    assert_eq!(provider.calls, 0);
    assert!(result.failures().is_empty());
    assert_eq!(
        fixture
            .simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == fixture.tank)
            .unwrap()
            .state(),
        healer_duty_core::NpcAiState::KnockedOut
    );
}
