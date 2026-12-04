use std::time::{Duration, Instant};

use healer_duty_core::{
    CombatEvent, CombatOutcome, CombatRequest, ContentPack, EntityId, Faction, FieldActorIdentity,
    FieldActorKind, Health, InternalEffectEvent, LineOfSightResults, Mana, NpcAssignment,
    NpcMovementKind, NpcRole, ObservationTier, PerceptionAxis, Simulation, WorldPosition,
};

#[derive(Clone, Debug, Eq, PartialEq)]
struct Trial {
    outcome: CombatOutcome,
    ticks: u64,
    phases: Vec<String>,
    summons: u8,
    poison_applications: u64,
    cleanses: u64,
    boss_cone_casts: u64,
    boss_circle_casts: u64,
    boss_cone_damage_hits: u64,
    boss_circle_damage_hits: u64,
    player_cone_evades: u64,
    player_circle_evades: u64,
    npc_evade_ticks: u64,
    retired_summons: u8,
    boss_threat_actors: u8,
    shield_absorbed: u64,
    healing: u64,
    player_mana_spent: u64,
    knockouts: u64,
    boss_hp_remaining: u32,
    living_session_enemies_at_report: u8,
}

pub fn run_scenario() -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let (unassisted, unassisted_time) = run_trial(&content, false)?;
    let (repeated_unassisted, _) = run_trial(&content, false)?;
    let (supported, supported_time) = run_trial(&content, true)?;
    let (repeated_supported, _) = run_trial(&content, true)?;
    if unassisted != repeated_unassisted || supported != repeated_supported {
        return Err("identical supported or unassisted boss fixtures diverged".to_owned());
    }
    if supported.phases != ["毒気", "激昂"] {
        return Err(format!(
            "supported fight missed a phase: {:?}",
            supported.phases
        ));
    }
    if supported.summons != 2 {
        return Err(format!(
            "supported fight created {} summons, expected 2",
            supported.summons
        ));
    }
    if supported.outcome != CombatOutcome::Victory {
        return Err(format!(
            "supported fight did not win: {:?}",
            supported.outcome
        ));
    }
    if unassisted.outcome != CombatOutcome::Defeat {
        return Err(format!(
            "unsupported fight was expected to be difficult, got {:?}",
            unassisted.outcome
        ));
    }
    if supported.boss_circle_casts == 0 || supported.boss_cone_casts == 0 {
        return Err(format!(
            "supported fight did not use both boss area skills: cone={}, circle={}",
            supported.boss_cone_casts, supported.boss_circle_casts
        ));
    }
    if supported.player_cone_evades == 0 || supported.player_circle_evades == 0 {
        return Err(format!(
            "supported player did not evade both area shapes: cone={}, circle={}",
            supported.player_cone_evades, supported.player_circle_evades
        ));
    }
    if supported.retired_summons != 2 {
        return Err(format!(
            "supported victory did not normally retire both summons: {}",
            supported.retired_summons
        ));
    }
    if supported.player_mana_spent == 0 || supported.healing == 0 {
        return Err("manual support fixture did not use MP and healing".to_owned());
    }
    if supported.boss_cone_damage_hits + supported.boss_circle_damage_hits == 0 {
        return Err("boss area skills did not produce an observed hit".to_owned());
    }
    if supported.boss_threat_actors == 0 {
        return Err("supported boss encounter did not retain party threat".to_owned());
    }

    let mut output = String::new();
    use std::fmt::Write as _;
    writeln!(
        output,
        "Phase 6E/F boss scenario (core 20Hz; scripted player requests use normal skills)"
    )
    .unwrap();
    format_trial(
        &mut output,
        "manual support OFF",
        &unassisted,
        unassisted_time,
    );
    format_trial(&mut output, "manual support ON", &supported, supported_time);
    writeln!(output, "deterministic replay OFF/ON: PASS").unwrap();
    writeln!(
        output,
        "comparison: supported={}, unassisted={}",
        outcome_name(supported.outcome),
        outcome_name(unassisted.outcome)
    )
    .unwrap();
    Ok(output)
}

fn run_trial(content: &ContentPack, manual_support: bool) -> Result<(Trial, Duration), String> {
    let mut simulation = Simulation::new_practice();
    let player = spawn(&mut simulation, Faction::Ally, [0.0, 0.0, -21.5], 150, 100)?;
    simulation
        .register_field_actor(
            content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
            None,
        )
        .map_err(|error| error.to_string())?;
    let mut party = Vec::new();
    let mut assignments = Vec::new();
    for (role, position, hp, mp) in [
        (NpcRole::Tank, [0.0, 0.0, -21.8], 180, 100),
        (NpcRole::Melee, [1.2, 0.0, -21.8], 150, 0),
        (NpcRole::Mage, [-1.5, 0.0, -21.8], 145, 100),
    ] {
        let actor = spawn(&mut simulation, Faction::Ally, position, hp, mp)?;
        let assignment = NpcAssignment::new(actor, role, Some(player));
        let (definition_id, display_name) = match role {
            NpcRole::Tank => ("tank", "Tank"),
            NpcRole::Melee => ("melee", "近接DPS"),
            NpcRole::Mage => ("mage", "魔法DPS"),
            NpcRole::Enemy => return Err("enemy role is invalid in party roster".to_owned()),
        };
        simulation
            .register_field_actor(
                content,
                actor,
                FieldActorIdentity::new(FieldActorKind::PartyMember, definition_id, display_name),
                Some(assignment.clone()),
            )
            .map_err(|error| error.to_string())?;
        party.push(actor);
        assignments.push(assignment);
    }
    simulation
        .configure_npc_roster(content, &assignments)
        .map_err(|error| error.to_string())?;
    simulation
        .set_observation_tier(player, PerceptionAxis::Statuses, ObservationTier::Precise)
        .map_err(|error| error.to_string())?;
    simulation
        .configure_boss_encounter(content, "forest_guardian")
        .map_err(|error| error.to_string())?;
    simulation
        .set_boss_spawn_candidates(content, "forest_guardian", &[0])
        .map_err(|error| error.to_string())?;
    simulation
        .set_boss_summon_candidates(content, "forest_guardian", &[0, 1])
        .map_err(|error| error.to_string())?;
    let boss = simulation
        .boss_actor("forest_guardian")
        .ok_or_else(|| "confirmed boss point did not create an actor".to_owned())?;
    simulation.take_field_lifecycle_events();
    let mut session_assignments = assignments;
    session_assignments.push(
        NpcAssignment::new(boss, NpcRole::Enemy, None)
            .with_personality_profile_id("steadfast_veteran"),
    );
    let mut allies = vec![player];
    allies.extend(party.iter().copied());
    simulation
        .start_autonomous_combat_session(content, &allies, &[boss], &session_assignments)
        .map_err(|error| error.to_string())?;

    let start = Instant::now();
    let mut phases = Vec::new();
    let mut summon_ids = std::collections::BTreeSet::new();
    let mut poison_applications = 0u64;
    let mut cleanses = 0u64;
    let mut cone_casts = 0u64;
    let mut circle_casts = 0u64;
    let mut cone_damage_hits = 0u64;
    let mut circle_damage_hits = 0u64;
    let mut player_cone_evades = 0u64;
    let mut player_circle_evades = 0u64;
    let mut npc_evade_ticks = 0u64;
    let mut retired_summon_ids = std::collections::BTreeSet::new();
    let mut player_evaded_area = false;
    let mut boss_threat_actors = 0usize;
    let mut shield_absorbed = 0u64;
    let mut healing = 0u64;
    let mut player_mana_spent = 0u64;
    let mut knockouts = 0u64;
    let mut ticks = 0u64;
    let max_ticks = 4000;
    let mut outcome = None;
    while ticks < max_ticks {
        let requests = if manual_support {
            player_support_requests(&simulation, player, boss, &party)
        } else {
            Vec::new()
        };
        let mut los = LineOfSightResults::new();
        let entities = simulation.world().entities();
        for source in &entities {
            for target in &entities {
                if source.id() != target.id() {
                    los.clear(source.id(), target.id());
                }
            }
        }
        let tick = simulation
            .advance_autonomous_combat_tick(content, &requests, &los)
            .map_err(|error| error.to_string())?;
        ticks += 1;
        let mut completed_area_skills = std::collections::BTreeSet::new();
        let mut player_hit_by_cone = false;
        let mut player_hit_by_circle = false;
        for event in tick.combat_events() {
            match event {
                CombatEvent::BossPhaseChanged { phase_name, .. } => phases.push(phase_name.clone()),
                CombatEvent::CastStarted {
                    actor, skill_id, ..
                } if *actor == boss => {
                    if skill_id == "guardian_crush" {
                        cone_casts += 1;
                    }
                    if skill_id == "guardian_quake" {
                        circle_casts += 1;
                    }
                }
                CombatEvent::CastCompleted {
                    actor, skill_id, ..
                } if *actor == boss => {
                    if skill_id == "guardian_crush" || skill_id == "guardian_quake" {
                        completed_area_skills.insert(skill_id.clone());
                    }
                }
                CombatEvent::KnockedOut { .. } => knockouts += 1,
                _ => {}
            }
        }
        for effect in tick.internal_effects() {
            match effect {
                InternalEffectEvent::Damage {
                    source,
                    target,
                    skill_id: Some(skill_id),
                    ..
                } if *source == boss && skill_id == "guardian_crush" => {
                    cone_damage_hits += 1;
                    player_hit_by_cone |= *target == player;
                }
                InternalEffectEvent::Damage {
                    source,
                    target,
                    skill_id: Some(skill_id),
                    ..
                } if *source == boss && skill_id == "guardian_quake" => {
                    circle_damage_hits += 1;
                    player_hit_by_circle |= *target == player;
                }
                InternalEffectEvent::StatusApplied { status_id, .. } if status_id == "poison" => {
                    poison_applications += 1
                }
                InternalEffectEvent::Cleansed { .. } => cleanses += 1,
                InternalEffectEvent::ShieldAbsorbed { amount, .. } => {
                    shield_absorbed += u64::from(*amount)
                }
                InternalEffectEvent::Heal { effective, .. } => healing += u64::from(*effective),
                InternalEffectEvent::ManaSpent { actor, amount } if *actor == player => {
                    player_mana_spent += u64::from(*amount)
                }
                _ => {}
            }
        }
        if completed_area_skills.contains("guardian_crush") && !player_hit_by_cone {
            player_cone_evades += 1;
        }
        if completed_area_skills.contains("guardian_quake") && !player_hit_by_circle {
            player_circle_evades += 1;
        }
        if simulation
            .npc_actions()
            .iter()
            .any(|action| action.movement().kind() == NpcMovementKind::Evade)
        {
            npc_evade_ticks += 1;
        }
        boss_threat_actors = boss_threat_actors.max(
            party
                .iter()
                .copied()
                .chain(std::iter::once(player))
                .filter(|actor| simulation.threat_for_internal(boss, *actor) > 0)
                .count(),
        );
        if manual_support && !player_evaded_area && !simulation.telegraph_visuals().is_empty() {
            let Some(position) = WorldPosition::try_new(7.5, 0.0, -21.5).ok() else {
                return Err("could not construct player dodge position".to_owned());
            };
            simulation
                .commit_space_positions(&[(player, position)])
                .map_err(|error| error.to_string())?;
            player_evaded_area = true;
        }
        for event in simulation.take_field_lifecycle_events() {
            match event {
                healer_duty_core::FieldLifecycleEvent::Spawned {
                    region_id,
                    actor,
                    monster_id,
                } if region_id == "boss:forest_guardian" && monster_id == "poison_spider" => {
                    summon_ids.insert(actor);
                }
                healer_duty_core::FieldLifecycleEvent::Despawned {
                    region_id,
                    actor,
                    monster_id,
                } if region_id == "boss:forest_guardian"
                    && monster_id == "poison_spider"
                    && (simulation.combat_session_summary().is_some()
                        || simulation
                            .combat_report()
                            .is_some_and(|report| report.outcome() == CombatOutcome::Victory)) =>
                {
                    retired_summon_ids.insert(actor);
                }
                _ => {}
            }
        }
        step_npcs(&mut simulation);
        if let Some(report) = simulation.combat_report() {
            outcome = Some(report.outcome());
            break;
        }
    }
    if outcome.is_none() {
        simulation.request_combat_retreat();
        let mut los = LineOfSightResults::new();
        let entities = simulation.world().entities();
        for source in &entities {
            for target in &entities {
                if source.id() != target.id() {
                    los.clear(source.id(), target.id());
                }
            }
        }
        simulation
            .advance_autonomous_combat_tick(content, &[], &los)
            .map_err(|error| error.to_string())?;
        outcome = simulation.combat_report().map(|report| report.outcome());
    }
    let outcome =
        outcome.ok_or_else(|| "boss scenario never produced a frozen report".to_owned())?;
    let frozen_ended_at = simulation
        .combat_report()
        .ok_or_else(|| "boss scenario report disappeared before freeze check".to_owned())?
        .ended_at_tick();
    if outcome == CombatOutcome::Victory {
        for _ in 0..42 {
            let ids = simulation
                .world()
                .entities()
                .iter()
                .map(|entity| entity.id())
                .collect::<Vec<_>>();
            let mut los = LineOfSightResults::new();
            for source in &ids {
                for target in &ids {
                    if source != target {
                        los.clear(*source, *target);
                    }
                }
            }
            simulation
                .advance_autonomous_combat_tick(content, &[], &los)
                .map_err(|error| error.to_string())?;
            step_npcs(&mut simulation);
            for event in simulation.take_field_lifecycle_events() {
                if let healer_duty_core::FieldLifecycleEvent::Despawned {
                    region_id,
                    actor,
                    monster_id,
                } = event
                    && region_id == "boss:forest_guardian"
                    && monster_id == "poison_spider"
                {
                    retired_summon_ids.insert(actor);
                }
            }
        }
    }
    let frozen_report = simulation
        .combat_report()
        .ok_or_else(|| "boss scenario report disappeared during post-fight ticks".to_owned())?;
    if frozen_report.ended_at_tick() != frozen_ended_at || frozen_report.outcome() != outcome {
        return Err("boss report changed during post-outcome world ticks".to_owned());
    }
    let living_session_enemies_at_report = frozen_report
        .actor_reports()
        .filter(|actor| {
            actor.faction() == Faction::Enemy
                && simulation
                    .world()
                    .entity(actor.actor())
                    .is_some_and(|entity| entity.is_alive())
        })
        .count();
    let boss_hp_remaining = simulation
        .world()
        .entity(boss)
        .map_or(0, |entity| entity.current_hp());
    let report = simulation
        .combat_report()
        .ok_or_else(|| "boss scenario report disappeared".to_owned())?;
    let player_mana_spent = report
        .actor_report(player)
        .map_or(player_mana_spent, |actor| actor.mana_spent());
    let trial = Trial {
        outcome,
        ticks,
        phases,
        summons: u8::try_from(summon_ids.len()).unwrap_or(u8::MAX),
        poison_applications,
        cleanses,
        boss_cone_casts: cone_casts,
        boss_circle_casts: circle_casts,
        boss_cone_damage_hits: cone_damage_hits,
        boss_circle_damage_hits: circle_damage_hits,
        player_cone_evades,
        player_circle_evades,
        npc_evade_ticks,
        retired_summons: u8::try_from(retired_summon_ids.len()).unwrap_or(u8::MAX),
        boss_threat_actors: u8::try_from(boss_threat_actors).unwrap_or(u8::MAX),
        shield_absorbed,
        healing,
        player_mana_spent,
        knockouts,
        boss_hp_remaining,
        living_session_enemies_at_report: u8::try_from(living_session_enemies_at_report)
            .unwrap_or(u8::MAX),
    };
    Ok((trial, start.elapsed()))
}

fn player_support_requests(
    simulation: &Simulation,
    player: EntityId,
    boss: EntityId,
    party: &[EntityId],
) -> Vec<CombatRequest> {
    let Some(status) = simulation.combat_status(player) else {
        return Vec::new();
    };
    if status.cast().is_some()
        || status.global_cooldown_remaining_ticks() > 0
        || status.recovery_remaining_ticks() > 0
    {
        return Vec::new();
    }
    let ready = |skill: &str, cost: u32| {
        status.current_mp() >= cost && status.cooldown_remaining_ticks(skill) == 0
    };
    let alive = party
        .iter()
        .filter_map(|actor| {
            simulation
                .world()
                .entity(*actor)
                .filter(|entity| entity.is_alive())
                .map(|_| *actor)
        })
        .collect::<Vec<_>>();
    if let Some(poisoned) = alive.iter().copied().find(|actor| {
        simulation
            .perceive_entity(player, *actor)
            .is_ok_and(|entity| entity.statuses().iter().any(|value| value.id() == "poison"))
    }) && ready("cleanse", 8)
    {
        return vec![CombatRequest::use_skill(player, poisoned, "cleanse")];
    }
    if let Some(target) = party.iter().copied().find(|actor| {
        simulation
            .world()
            .entity(*actor)
            .is_some_and(|entity| !entity.is_alive())
    }) && ready("resurrection", 30)
    {
        return vec![CombatRequest::use_skill(player, target, "resurrection")];
    }
    let lowest = alive
        .iter()
        .filter_map(|actor| {
            let entity = simulation.world().entity(*actor)?;
            Some((
                entity.current_hp() as f64 / entity.maximum_hp().max(1) as f64,
                *actor,
            ))
        })
        .min_by(|left, right| left.0.total_cmp(&right.0))
        .map(|(_, actor)| actor);
    if let Some(target) = lowest
        && simulation.world().entity(target).is_some_and(|entity| {
            u64::from(entity.current_hp()) * 100 <= u64::from(entity.maximum_hp()) * 85
        })
        && ready("quick_heal", 12)
    {
        return vec![CombatRequest::use_skill(player, target, "quick_heal")];
    }
    let tank = party[0];
    let tank_alive = simulation
        .world()
        .entity(tank)
        .is_some_and(|entity| entity.is_alive());
    let tank_statuses = simulation
        .perceive_entity(player, tank)
        .map(|entity| {
            entity
                .statuses()
                .iter()
                .map(|status| status.id().to_owned())
                .collect::<std::collections::BTreeSet<_>>()
        })
        .unwrap_or_default();
    if tank_alive && !tank_statuses.contains("protection") && ready("protection", 12) {
        return vec![CombatRequest::use_skill(player, tank, "protection")];
    }
    if tank_alive && !tank_statuses.contains("barrier") && ready("barrier", 14) {
        return vec![CombatRequest::use_skill(player, tank, "barrier")];
    }
    if status.current_mp() < 12 && ready("meditation", 0) {
        return vec![CombatRequest::use_skill(player, player, "meditation")];
    }
    if ready("magic_bolt", 5) {
        return vec![CombatRequest::use_skill(player, boss, "magic_bolt")];
    }
    Vec::new()
}

fn step_npcs(simulation: &mut Simulation) {
    let mut updates = Vec::new();
    for action in simulation.npc_actions() {
        let Some(destination) = action.movement().destination() else {
            continue;
        };
        let Some(entity) = simulation.world().entity(action.actor()) else {
            continue;
        };
        let current = entity.position();
        let dx = destination.x() - current.x();
        let dz = destination.z() - current.z();
        let distance = (dx * dx + dz * dz).sqrt();
        if distance <= 0.001 {
            continue;
        }
        let step = 0.18f32.min(distance);
        let ratio = step / distance;
        if let Ok(position) = WorldPosition::try_new(
            current.x() + dx * ratio,
            current.y(),
            current.z() + dz * ratio,
        ) {
            updates.push((action.actor(), position));
        }
    }
    let _ = simulation.commit_space_positions(&updates);
}

fn spawn(
    simulation: &mut Simulation,
    faction: Faction,
    position: [f32; 3],
    hp: u32,
    mp: u32,
) -> Result<EntityId, String> {
    let position = WorldPosition::try_new(position[0], position[1], position[2])
        .map_err(|error| error.to_string())?;
    simulation
        .spawn_entity_with_state(Health::new(hp, hp), Mana::new(mp, mp), faction, position)
        .map_err(|error| error.to_string())
}

fn format_trial(output: &mut String, label: &str, trial: &Trial, elapsed: Duration) {
    use std::fmt::Write as _;
    writeln!(
        output,
        "{label}: outcome={}, ticks={}, phases={:?}, summons={}",
        outcome_name(trial.outcome),
        trial.ticks,
        trial.phases,
        trial.summons
    )
    .unwrap();
    writeln!(output, "  poison={}, cleanse={}, cone_casts={}, circle_casts={}, cone_hits={}, circle_hits={}, player_evades={}/{}, npc_evade_ticks={}, summons_retired={}, threat_actors={}, living_session_enemies_at_report={}, shield_absorbed={}, healing={}, player_MP_spent={}, KO={}, boss_HP_remaining={}", trial.poison_applications, trial.cleanses, trial.boss_cone_casts, trial.boss_circle_casts, trial.boss_cone_damage_hits, trial.boss_circle_damage_hits, trial.player_cone_evades, trial.player_circle_evades, trial.npc_evade_ticks, trial.retired_summons, trial.boss_threat_actors, trial.living_session_enemies_at_report, trial.shield_absorbed, trial.healing, trial.player_mana_spent, trial.knockouts, trial.boss_hp_remaining).unwrap();
    writeln!(output, "  elapsed={:.3}s", elapsed.as_secs_f64()).unwrap();
}

fn outcome_name(outcome: CombatOutcome) -> &'static str {
    match outcome {
        CombatOutcome::Victory => "Victory",
        CombatOutcome::Defeat => "Defeat",
        CombatOutcome::Retreat => "Retreat",
        CombatOutcome::Interrupted => "Interrupted",
    }
}
