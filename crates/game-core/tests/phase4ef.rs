use healer_duty_core::{
    AutonomousSessionError, CombatEvent, CombatRequest, ContentPack, DiagnosticCommand, EntityId,
    Faction, Health, LineOfSightResults, Mana, NpcAction, NpcAiState, NpcAssignment,
    NpcMovementKind, NpcRole, NpcSpatialCandidate, NpcSpatialSnapshot, PartyOrder, PartyOrderError,
    Simulation, WorldPosition,
};

fn pos(x: f32, z: f32) -> WorldPosition {
    WorldPosition::try_new(x, 0.0, z).unwrap()
}

fn spawn(
    simulation: &mut Simulation,
    faction: Faction,
    hp: u32,
    max_hp: u32,
    mp: u32,
    max_mp: u32,
    position: WorldPosition,
) -> EntityId {
    simulation
        .spawn_entity_with_state(
            Health::new(hp, max_hp),
            Mana::new(mp, max_mp),
            faction,
            position,
        )
        .unwrap()
}

fn clear_los(entities: &[EntityId]) -> LineOfSightResults {
    let mut results = LineOfSightResults::new();
    for source in entities {
        for target in entities {
            if source != target {
                results.clear(*source, *target);
            }
        }
    }
    results
}

fn action_for(simulation: &Simulation, actor: EntityId) -> NpcAction {
    simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == actor)
        .unwrap()
}

fn cast_skill(events: &[CombatEvent], actor: EntityId) -> Option<String> {
    events.iter().find_map(|event| match event {
        CombatEvent::CastCompleted {
            actor: event_actor,
            skill_id,
            ..
        }
        | CombatEvent::CastStarted {
            actor: event_actor,
            skill_id,
            ..
        } if *event_actor == actor => Some(skill_id.clone()),
        CombatEvent::NormalAttackResolved {
            actor: event_actor, ..
        } if *event_actor == actor => Some("normal_attack".to_owned()),
        _ => None,
    })
}

#[test]
fn unknown_actor_personality_override_is_rejected_for_roster_and_combat_session() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 0.0),
    );
    let tank = spawn(
        &mut simulation,
        Faction::Ally,
        180,
        180,
        100,
        100,
        pos(1.0, 0.0),
    );
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 3.0),
    );
    let assignment = NpcAssignment::new(tank, NpcRole::Tank, Some(player))
        .with_personality_profile_id("missing_profile");

    assert_eq!(
        simulation.configure_npc_roster(&content, std::slice::from_ref(&assignment)),
        Err(PartyOrderError::UnknownPersonalityProfile(tank))
    );
    assert_eq!(
        simulation.start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[enemy],
            &[assignment],
        ),
        Err(AutonomousSessionError::UnknownPersonalityProfile(tank))
    );
}

fn tank_skill_at(profile_id: &str, current_hp: u32, decision_tick: u64) -> Option<String> {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 3.0),
    );
    let tank = spawn(
        &mut simulation,
        Faction::Ally,
        current_hp,
        100,
        100,
        100,
        pos(0.0, 0.0),
    );
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 1.0),
    );
    let entities = [player, tank, enemy];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[enemy],
            &[NpcAssignment::new(tank, NpcRole::Tank, Some(player))
                .with_personality_profile_id(profile_id)],
        )
        .unwrap();
    let los = clear_los(&entities);
    for tick in 1..=decision_tick {
        let result = simulation
            .advance_autonomous_combat_tick(&content, &[], &los)
            .unwrap();
        if tick == decision_tick {
            return cast_skill(result.combat_events(), tank);
        }
    }
    None
}

#[test]
fn threat_management_changes_opening_taunt_priority_without_ignoring_the_attack() {
    assert_eq!(
        tank_skill_at("threat_aware", 100, 1).as_deref(),
        Some("taunt")
    );
    assert_eq!(
        tank_skill_at("low_threat_manager", 100, 1).as_deref(),
        Some("normal_attack")
    );
}

#[test]
fn aggression_and_caution_change_tank_defense_choices_in_equal_sessions() {
    assert_eq!(
        tank_skill_at("low_threat_manager", 60, 1).as_deref(),
        Some("tank_guard")
    );
    assert_eq!(
        tank_skill_at("aggressive_low_threat", 60, 1).as_deref(),
        Some("normal_attack")
    );
    assert_eq!(
        tank_skill_at("low_threat_manager", 70, 1).as_deref(),
        Some("normal_attack")
    );
    assert_eq!(
        tank_skill_at("cautious_low_threat", 70, 1).as_deref(),
        Some("tank_guard")
    );
}

fn mage_first_skill(profile_id: &str) -> String {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 9.0),
    );
    let mage = spawn(
        &mut simulation,
        Faction::Ally,
        120,
        120,
        6,
        100,
        pos(0.0, 7.0),
    );
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 0.0),
    );
    let entities = [player, mage, enemy];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, mage],
            &[enemy],
            &[NpcAssignment::new(mage, NpcRole::Mage, Some(player))
                .with_personality_profile_id(profile_id)],
        )
        .unwrap();
    let first = simulation
        .advance_autonomous_combat_tick(&content, &[], &clear_los(&entities))
        .unwrap();
    cast_skill(first.combat_events(), mage).unwrap()
}

#[test]
fn resource_management_changes_meditation_threshold_instead_of_skill_rules() {
    assert_eq!(mage_first_skill("default"), "magic_bolt");
    assert_eq!(mage_first_skill("resource_saver"), "meditation");
}

fn coordinated_melee_target(profile_id: &str, explicit_attack: bool) -> (EntityId, EntityId) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(5.0, -1.0),
    );
    let tank = spawn(
        &mut simulation,
        Faction::Ally,
        180,
        180,
        100,
        100,
        pos(0.0, 0.0),
    );
    let melee = spawn(
        &mut simulation,
        Faction::Ally,
        110,
        110,
        0,
        0,
        pos(5.0, 0.0),
    );
    let focused_enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 1.0),
    );
    let nearby_enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(5.0, 1.0),
    );
    let entities = [player, tank, melee, focused_enemy, nearby_enemy];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank, melee],
            &[focused_enemy, nearby_enemy],
            &[
                NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
                NpcAssignment::new(melee, NpcRole::Melee, Some(player))
                    .with_personality_profile_id(profile_id),
            ],
        )
        .unwrap();
    if explicit_attack {
        simulation
            .set_party_order(&content, PartyOrder::Attack(focused_enemy))
            .unwrap();
    } else {
        simulation
            .set_party_order(&content, PartyOrder::Follow)
            .unwrap();
    }
    simulation
        .advance_autonomous_combat_tick(&content, &[], &clear_los(&entities))
        .unwrap();
    (
        action_for(&simulation, melee).target().unwrap(),
        focused_enemy,
    )
}

#[test]
fn coordination_shares_tank_focus_but_explicit_attack_order_remains_authoritative() {
    let (focused_target, enemy_a) = coordinated_melee_target("default", false);
    let (independent_target, _) = coordinated_melee_target("lone_hunter", false);
    let (ordered_target, _) = coordinated_melee_target("lone_hunter", true);
    assert_eq!(focused_target, enemy_a);
    assert_ne!(independent_target, enemy_a);
    assert_eq!(ordered_target, enemy_a);
}

fn mage_fade_result(profile_id: &str) -> (bool, EntityId) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 1.0),
    );
    let mage = spawn(
        &mut simulation,
        Faction::Ally,
        120,
        120,
        100,
        100,
        pos(0.0, 7.0),
    );
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 0.0),
    );
    let entities = [player, mage, enemy];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, mage],
            &[enemy],
            &[NpcAssignment::new(mage, NpcRole::Mage, Some(player))
                .with_personality_profile_id(profile_id)],
        )
        .unwrap();
    let los = clear_los(&entities);
    let mut used_fade = false;
    for _ in 0..32 {
        let tick = simulation
            .advance_autonomous_combat_tick(&content, &[], &los)
            .unwrap();
        used_fade |= tick
            .combat_events()
            .iter()
            .any(|event| matches!(event, CombatEvent::CastCompleted { actor, skill_id, .. } if *actor == mage && skill_id == "fade"));
    }
    (used_fade, enemy)
}

#[test]
fn threat_management_fade_uses_only_public_target_selection() {
    let (aware_used_fade, _) = mage_fade_result("threat_aware");
    let (low_used_fade, _) = mage_fade_result("low_threat_manager");
    assert!(aware_used_fade);
    assert!(!low_used_fade);
}

fn run_warning_reaction(profile_id: &str) -> (Option<u64>, u32, bool) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 1.0),
    );
    let melee = spawn(
        &mut simulation,
        Faction::Ally,
        110,
        110,
        0,
        0,
        pos(2.8, 4.1),
    );
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 0.0),
    );
    let entities = [player, melee, enemy];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, melee],
            &[enemy],
            &[
                NpcAssignment::new(melee, NpcRole::Melee, Some(player))
                    .with_personality_profile_id(profile_id),
                NpcAssignment::new(enemy, NpcRole::Enemy, None),
            ],
        )
        .unwrap();
    let los = clear_los(&entities);
    let unsafe_position = pos(0.0, 1.5);
    let safe_close_position = pos(1.5, 0.0);
    let safe_evasion_position = pos(4.5, 4.1);
    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        melee,
        enemy,
        vec![
            NpcSpatialCandidate::new(
                unsafe_position,
                true,
                0.2,
                healer_duty_core::LineOfSight::Clear,
            ),
            NpcSpatialCandidate::new(
                safe_close_position,
                true,
                3.9,
                healer_duty_core::LineOfSight::Clear,
            ),
            NpcSpatialCandidate::new(
                safe_evasion_position,
                true,
                2.5,
                healer_duty_core::LineOfSight::Clear,
            ),
        ],
    );
    let mut first_evade_tick = None;
    let mut normal_positioning_avoided_warning = false;
    let mut hp_after_impact = None;
    for tick in 1..=21 {
        simulation
            .advance_autonomous_combat_tick_with_training_and_spatial(
                &content,
                &[],
                &[],
                &[],
                &los,
                &spatial,
            )
            .unwrap();
        let action = action_for(&simulation, melee);
        if action.movement().kind() == NpcMovementKind::Evade && first_evade_tick.is_none() {
            first_evade_tick = Some(tick);
        }
        if tick == 5 {
            normal_positioning_avoided_warning =
                action.movement().destination() != Some(unsafe_position);
        }
        if action.movement().kind() == NpcMovementKind::Evade
            && let Some(destination) = action.movement().destination()
        {
            let current = simulation.world().entity(melee).unwrap().position();
            let dx = destination.x() - current.x();
            let dz = destination.z() - current.z();
            let distance = dx.hypot(dz);
            let step = 5.5 / 20.0;
            let next = if distance <= step {
                destination
            } else {
                pos(
                    current.x() + dx / distance * step,
                    current.z() + dz / distance * step,
                )
            };
            simulation.commit_space_positions(&[(melee, next)]).unwrap();
        }
        if tick == 21 {
            hp_after_impact = Some(simulation.world().entity(melee).unwrap().current_hp());
        }
    }
    (
        first_evade_tick,
        hp_after_impact.unwrap(),
        normal_positioning_avoided_warning,
    )
}

#[test]
fn reaction_speed_changes_real_warning_response_and_is_repeatable() {
    let fast_first = run_warning_reaction("fast_reactor");
    let fast_repeat = run_warning_reaction("fast_reactor");
    let slow = run_warning_reaction("slow_reactor");
    assert_eq!(fast_first, fast_repeat);
    assert_eq!(fast_first.0, Some(4));
    assert_eq!(fast_first.1, 110);
    assert!(fast_first.2);
    assert_eq!(slow.0, None);
    assert_eq!(slow.1, 86);
    assert!(slow.2);
}

fn warning_with_faction_and_los(caster_is_enemy: bool) -> (bool, u32, u32) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 1.0),
    );
    let melee = spawn(
        &mut simulation,
        Faction::Ally,
        110,
        110,
        0,
        0,
        pos(2.8, 4.1),
    );
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 0.0),
    );
    let entities = [player, melee, enemy];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, melee],
            &[enemy],
            &[NpcAssignment::new(melee, NpcRole::Melee, Some(player))],
        )
        .unwrap();
    let mut los = clear_los(&entities);
    if caster_is_enemy {
        los.block(enemy, melee);
    }
    let caster = if caster_is_enemy { enemy } else { player };
    let target = if caster_is_enemy { player } else { enemy };
    let before_melee = simulation.world().entity(melee).unwrap().current_hp();
    let before_target = simulation.world().entity(target).unwrap().current_hp();
    let mut evaded = false;
    for tick in 1..=21 {
        let requests = if tick == 1 {
            vec![CombatRequest::use_skill(caster, target, "enemy_sweep")]
        } else {
            Vec::new()
        };
        simulation
            .advance_autonomous_combat_tick(&content, &requests, &los)
            .unwrap();
        evaded |= action_for(&simulation, melee).state() == NpcAiState::Evade;
    }
    let after_melee = simulation.world().entity(melee).unwrap().current_hp();
    let after_target = simulation.world().entity(target).unwrap().current_hp();
    (
        evaded,
        before_melee - after_melee,
        before_target - after_target,
    )
}

#[test]
fn warnings_ignore_friendly_casters_and_hostile_targets_blocked_by_los() {
    let friendly = warning_with_faction_and_los(false);
    let blocked_hostile = warning_with_faction_and_los(true);
    assert!(!friendly.0);
    assert_eq!(friendly.1, 0);
    assert_eq!(friendly.2, 24);
    assert!(!blocked_hostile.0);
    assert_eq!(blocked_hostile.1, 0);
    assert_eq!(blocked_hostile.2, 24);
}

fn positioning_wait_reason(provide_empty_query: bool) -> String {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 8.0),
    );
    let mage = spawn(
        &mut simulation,
        Faction::Ally,
        120,
        120,
        100,
        100,
        pos(0.0, 10.0),
    );
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 0.0),
    );
    let entities = [player, mage, enemy];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, mage],
            &[enemy],
            &[NpcAssignment::new(mage, NpcRole::Mage, Some(player))],
        )
        .unwrap();
    let mut los = clear_los(&entities);
    los.block(mage, enemy);
    let mut spatial = NpcSpatialSnapshot::new();
    if provide_empty_query {
        spatial.set_candidates(mage, enemy, Vec::new());
    }
    simulation
        .advance_autonomous_combat_tick_with_training_and_spatial(
            &content,
            &[],
            &[],
            &[],
            &los,
            &spatial,
        )
        .unwrap();
    action_for(&simulation, mage).reason().to_owned()
}

#[test]
fn spatial_adapter_distinguishes_missing_queries_from_explicitly_empty_candidates() {
    assert!(positioning_wait_reason(false).contains("未提供"));
    assert!(positioning_wait_reason(true).contains("到達可能"));
}

#[test]
fn rest_neither_recovers_ko_resources_nor_carries_fractional_remainders_across_ko() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 0.0),
    );
    let tank = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        0,
        100,
        pos(1.0, 0.0),
    );
    simulation
        .configure_npc_roster(
            &content,
            &[NpcAssignment::new(tank, NpcRole::Tank, Some(player))],
        )
        .unwrap();
    simulation
        .set_party_order(&content, PartyOrder::Rest)
        .unwrap();
    simulation.advance_diagnostic_tick(&[]).unwrap();
    simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: tank,
            amount: 100,
        }])
        .unwrap();
    for _ in 0..20 {
        simulation.advance_diagnostic_tick(&[]).unwrap();
    }
    assert_eq!(simulation.world().entity(tank).unwrap().current_hp(), 0);
    assert_eq!(
        simulation.world().entity(tank).unwrap().mana().current_mp(),
        0
    );

    let mut los = LineOfSightResults::new();
    los.clear(player, tank);
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, tank, "resurrection")],
            &los,
        )
        .unwrap();
    let mut revived = false;
    for _ in 0..60 {
        let tick = simulation.advance_combat_tick(&content, &[], &los).unwrap();
        revived |= tick
            .combat_events()
            .iter()
            .any(|event| matches!(event, CombatEvent::CastCompleted { actor, skill_id, .. } if *actor == player && skill_id == "resurrection"));
    }
    assert!(revived);
    assert!(simulation.world().entity(tank).unwrap().current_hp() > 0);
    for _ in 0..6 {
        simulation.advance_diagnostic_tick(&[]).unwrap();
    }
    assert_eq!(simulation.world().entity(tank).unwrap().current_hp(), 30);
    assert_eq!(
        simulation.world().entity(tank).unwrap().mana().current_mp(),
        11
    );
}
