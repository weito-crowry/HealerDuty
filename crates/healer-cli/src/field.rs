use std::fmt::Write as _;
use std::time::Instant;

use healer_duty_core::{
    AutonomousHuntingState, CombatOutcome, CombatRequest, ContentPack, DiagnosticCommand, Faction,
    FieldActorIdentity, FieldActorKind, FieldLifecycleEvent, Health, LineOfSight,
    LineOfSightResults, Mana, NpcAssignment, NpcRole, NpcSpatialCandidate, NpcSpatialSnapshot,
    PartyHuntingMode, PartyOrder, Simulation, TrainingCommand, WorldPosition,
};

pub fn run_scenario() -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let region = content
        .spawn_region("forest")
        .ok_or_else(|| "embedded content has no forest spawn region".to_owned())?;
    let mut simulation = Simulation::new_practice();

    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .map_err(|error| error.to_string())?;
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
            None,
        )
        .map_err(|error| error.to_string())?;

    let mut assignments = Vec::new();
    for (role, hp, mp) in [
        (NpcRole::Tank, 180, 100),
        (NpcRole::Melee, 110, 0),
        (NpcRole::Mage, 120, 100),
    ] {
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(hp, hp),
                Mana::new(mp, mp),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .map_err(|error| error.to_string())?;
        let assignment = NpcAssignment::new(actor, role, Some(player));
        let (definition_id, display_name) = match role {
            NpcRole::Tank => ("tank", "Tank"),
            NpcRole::Melee => ("melee", "近接DPS"),
            NpcRole::Mage => ("mage", "魔法DPS"),
            NpcRole::Enemy => return Err("party assignment cannot be an enemy".to_owned()),
        };
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::PartyMember, definition_id, display_name),
                Some(assignment.clone()),
            )
            .map_err(|error| error.to_string())?;
        assignments.push(assignment);
    }
    simulation
        .configure_npc_roster(&content, &assignments)
        .map_err(|error| error.to_string())?;

    simulation
        .configure_field_spawns(&content, "forest")
        .map_err(|error| error.to_string())?;
    let spawn_candidates = (0..region.spawn_points().len()).collect::<Vec<_>>();
    simulation
        .set_field_spawn_candidates("forest", &spawn_candidates)
        .map_err(|error| error.to_string())?;
    let tick_start = Instant::now();
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .map_err(|error| error.to_string())?;
    let initial_events = simulation.take_field_lifecycle_events();
    let spawned = initial_events
        .iter()
        .filter_map(|event| match event {
            FieldLifecycleEvent::Spawned {
                actor, monster_id, ..
            } => Some((*actor, monster_id.clone())),
            FieldLifecycleEvent::Despawned { .. } => None,
        })
        .collect::<Vec<_>>();
    if spawned.len() != region.initial_monsters().len() {
        return Err(format!(
            "forest spawned {} actors, expected {}",
            spawned.len(),
            region.initial_monsters().len()
        ));
    }
    let monster_kinds = spawned
        .iter()
        .map(|(_, monster)| monster.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    if monster_kinds.len() != 4 {
        return Err(format!(
            "expected four monster types, got {monster_kinds:?}"
        ));
    }

    let enemies = spawned.iter().map(|(actor, _)| *actor).collect::<Vec<_>>();
    let first_target = enemies[0];
    let second_target = enemies[1];
    let outsider = enemies[2];
    let outsider_before = simulation
        .world()
        .entity(outsider)
        .ok_or_else(|| "outsider monster missing before session".to_owned())?;
    let outsider_position = outsider_before.position();
    let outsider_hp = outsider_before.current_hp();
    let outsider_mp = outsider_before.mana().current_mp();
    let outsider_registration = simulation
        .field_actor_registration(outsider)
        .cloned()
        .ok_or_else(|| "outsider registration missing".to_owned())?;

    let selected_enemies = [first_target, second_target];
    let mut session_assignments = assignments.clone();
    for enemy in selected_enemies {
        let assignment = simulation
            .field_actor_registration(enemy)
            .and_then(|registration| registration.assignment())
            .cloned()
            .ok_or_else(|| format!("enemy {} has no persistent assignment", enemy.as_u64()))?;
        session_assignments.push(assignment);
    }
    let allies = assignments
        .iter()
        .map(NpcAssignment::actor)
        .chain([player])
        .collect::<Vec<_>>();
    simulation
        .start_autonomous_combat_session(&content, &allies, &selected_enemies, &session_assignments)
        .map_err(|error| error.to_string())?;

    simulation
        .advance_autonomous_combat_tick(&content, &[], &LineOfSightResults::new())
        .map_err(|error| error.to_string())?;
    simulation
        .advance_combat_tick_with_diagnostics(
            &content,
            &[],
            &[
                DiagnosticCommand::Damage {
                    target: first_target,
                    amount: 1_000,
                },
                DiagnosticCommand::Damage {
                    target: second_target,
                    amount: 1_000,
                },
            ],
            &LineOfSightResults::new(),
        )
        .map_err(|error| error.to_string())?;
    let first_report = simulation
        .combat_report()
        .ok_or_else(|| "multi-enemy session did not produce a report".to_owned())?;
    if first_report.outcome() != CombatOutcome::Victory
        || first_report.actor_report(first_target).is_none()
        || first_report.actor_report(second_target).is_none()
    {
        return Err("multi-enemy victory/report did not include both selected actors".to_owned());
    }
    let first_outcome = first_report.outcome();
    let outsider_after = simulation
        .world()
        .entity(outsider)
        .ok_or_else(|| "unjoined enemy disappeared during session".to_owned())?;
    if outsider_after.position() != outsider_position
        || outsider_after.current_hp() != outsider_hp
        || outsider_after.mana().current_mp() != outsider_mp
        || simulation.field_actor_registration(outsider) != Some(&outsider_registration)
    {
        return Err("unjoined enemy state changed during another session".to_owned());
    }

    simulation
        .set_party_order(&content, PartyOrder::Rest)
        .map_err(|error| error.to_string())?;
    for _ in 0..10 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .map_err(|error| error.to_string())?;
    }
    let other_target = enemies[3];
    simulation
        .set_party_order(&content, PartyOrder::Attack(other_target))
        .map_err(|error| error.to_string())?;
    if simulation.combat_session_summary().is_none() {
        return Err("attack after rest did not start a new session".to_owned());
    }
    simulation
        .advance_combat_tick_with_diagnostics(
            &content,
            &[],
            &[DiagnosticCommand::Damage {
                target: other_target,
                amount: 1_000,
            }],
            &LineOfSightResults::new(),
        )
        .map_err(|error| error.to_string())?;
    if simulation
        .combat_report()
        .is_none_or(|report| report.actor_report(other_target).is_none())
    {
        return Err("second session report did not include the different enemy".to_owned());
    }

    // The first two KO bodies remain counted against the cap until their 40-tick corpse view ends.
    for _ in 0..(region.corpse_ticks() + region.respawn_ticks()) {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .map_err(|error| error.to_string())?;
    }
    let lifecycle = simulation.take_field_lifecycle_events();
    let despawned = lifecycle
        .iter()
        .filter_map(|event| match event {
            FieldLifecycleEvent::Despawned { actor, .. } => Some(*actor),
            FieldLifecycleEvent::Spawned { .. } => None,
        })
        .collect::<std::collections::BTreeSet<_>>();
    let respawned = lifecycle
        .iter()
        .filter_map(|event| match event {
            FieldLifecycleEvent::Spawned { actor, .. } => Some(*actor),
            FieldLifecycleEvent::Despawned { .. } => None,
        })
        .collect::<Vec<_>>();
    if !despawned.contains(&first_target)
        || !despawned.contains(&second_target)
        || respawned.len() < 2
        || respawned.iter().any(|actor| *actor <= enemies[7])
    {
        return Err(format!(
            "KO/despawn/respawn lifecycle was incomplete: despawned={despawned:?}, respawned={respawned:?}"
        ));
    }

    let elapsed = tick_start.elapsed();
    let mut output = String::new();
    writeln!(output, "Phase 6A/B field scenario (fixed 20Hz core tick)").unwrap();
    writeln!(
        output,
        "forest initial actors: {} (4 definitions)",
        spawned.len()
    )
    .unwrap();
    writeln!(
        output,
        "spawned definition order: {}",
        spawned
            .iter()
            .map(|(_, id)| id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();
    writeln!(
        output,
        "multi-enemy session: {:?} for EntityId {},{}; outsider {} unchanged",
        first_outcome,
        first_target.as_u64(),
        second_target.as_u64(),
        outsider.as_u64()
    )
    .unwrap();
    writeln!(
        output,
        "rest -> different target {} -> second report: PASS",
        other_target.as_u64()
    )
    .unwrap();
    writeln!(
        output,
        "corpse/despawn/respawn: {} KO despawned, {} new EntityIds",
        despawned.len(),
        respawned.len()
    )
    .unwrap();
    writeln!(
        output,
        "initial spawn + sessions + lifecycle ticks: {} ms",
        elapsed.as_millis()
    )
    .unwrap();
    writeln!(
        output,
        "region cap: {}; adapter candidates: {}",
        region.maximum_count(),
        spawn_candidates.len()
    )
    .unwrap();
    Ok(output)
}

pub fn run_hunting_scenario() -> Result<String, String> {
    let raw = include_str!("../../game-core/content/demo.json")
        .replace("\r\n", "\n")
        .replace(
            "\"maximum_count\": 12,\n      \"initial_monsters\": [\"slime\", \"slime\", \"forest_wolf\", \"forest_wolf\", \"poison_spider\", \"poison_spider\", \"forest_caster\", \"forest_caster\"],\n      \"monster_cycle\": [\"slime\", \"forest_wolf\", \"poison_spider\", \"forest_caster\"],\n      \"corpse_ticks\": 40,\n      \"respawn_ticks\": 200,",
            "\"maximum_count\": 2,\n      \"initial_monsters\": [\"slime\", \"slime\"],\n      \"monster_cycle\": [\"slime\"],\n      \"corpse_ticks\": 40,\n      \"respawn_ticks\": 5000,",
        )
        .replace(
            "\"id\": \"slime\", \"display_name\": \"スライム\", \"max_hp\": 100",
            "\"id\": \"slime\", \"display_name\": \"スライム\", \"max_hp\": 20",
        )
        .replace(
            "\"id\": \"damage_slime_slam\", \"kind\": \"damage\", \"amount\": 7",
            "\"id\": \"damage_slime_slam\", \"kind\": \"damage\", \"amount\": 1",
        );
    let content = ContentPack::load_json("phase6cd-cli-hunt.json", &raw)
        .map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new_practice();
    let player = spawn_at(
        &mut simulation,
        Faction::Ally,
        [-26.0, 0.0, -22.0],
        100,
        100,
    )?;
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
            None,
        )
        .map_err(|error| error.to_string())?;

    let mut assignments = Vec::new();
    let mut party = vec![player];
    for (role, position, hp, mp, definition_id, name) in [
        (NpcRole::Tank, [-25.0, 0.0, -22.0], 100, 100, "tank", "Tank"),
        (
            NpcRole::Melee,
            [-26.0, 0.0, -21.0],
            100,
            0,
            "melee",
            "近接DPS",
        ),
        (
            NpcRole::Mage,
            [-25.0, 0.0, -21.0],
            100,
            100,
            "mage",
            "魔法DPS",
        ),
    ] {
        let actor = spawn_at(&mut simulation, Faction::Ally, position, hp, mp)?;
        let assignment = NpcAssignment::new(actor, role, Some(player));
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::PartyMember, definition_id, name),
                Some(assignment.clone()),
            )
            .map_err(|error| error.to_string())?;
        assignments.push(assignment);
        party.push(actor);
    }
    simulation
        .configure_npc_roster(&content, &assignments)
        .map_err(|error| error.to_string())?;
    simulation
        .configure_field_spawns(&content, "forest")
        .map_err(|error| error.to_string())?;
    simulation
        .set_field_spawn_candidates("forest", &[0, 1])
        .map_err(|error| error.to_string())?;
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .map_err(|error| error.to_string())?;
    let enemies = simulation
        .take_field_lifecycle_events()
        .into_iter()
        .filter_map(|event| match event {
            FieldLifecycleEvent::Spawned { actor, .. } => Some(actor),
            FieldLifecycleEvent::Despawned { .. } => None,
        })
        .collect::<Vec<_>>();
    if enemies.len() != 2 {
        return Err(format!(
            "hunting fixture spawned {} enemies, expected 2",
            enemies.len()
        ));
    }
    let tank = assignments
        .iter()
        .find(|assignment| assignment.role() == NpcRole::Tank)
        .map(NpcAssignment::actor)
        .ok_or_else(|| "hunting fixture has no tank".to_owned())?;
    simulation
        .set_party_hunting_mode(PartyHuntingMode::Camp)
        .map_err(|error| error.to_string())?;
    simulation
        .set_autonomous_hunting_enabled(true)
        .map_err(|error| error.to_string())?;

    let mut first_target = None;
    let mut second_target = None;
    let mut saw_recovery = false;
    let mut supported = false;
    let mut first_report_ok = false;
    let mut second_report_ok = false;
    let mut first_report_end_tick = None;
    let mut first_victory_tick = None;
    let mut second_victory_tick = None;
    let mut tick = 0_u64;
    let started = std::time::Instant::now();
    while tick < 1500 && second_victory_tick.is_none() {
        let (mut line_of_sight, spatial) = adapter_inputs(&simulation, &content);
        line_of_sight.clear(player, tank);
        let requests = if tick == 0 {
            vec![CombatRequest::use_skill(player, tank, "barrier")]
        } else {
            Vec::new()
        };
        let training = if tick == 0 {
            vec![TrainingCommand::Damage {
                source: player,
                target: tank,
                amount: 60,
            }]
        } else {
            Vec::new()
        };
        let result = simulation
            .advance_autonomous_combat_tick_with_training_and_spatial(
                &content,
                &requests,
                &[],
                &training,
                &line_of_sight,
                &spatial,
            )
            .map_err(|error| error.to_string())?;
        supported |= result.combat_events().iter().any(|event| {
            matches!(event, healer_duty_core::CombatEvent::CastCompleted { actor, skill_id, .. }
                if *actor == player && skill_id == "barrier")
        });
        match simulation.autonomous_hunting_state() {
            AutonomousHuntingState::Fight => {
                let target = simulation.autonomous_hunting_target();
                if first_target.is_none() {
                    first_target = target;
                } else if target != first_target {
                    second_target = target;
                }
            }
            AutonomousHuntingState::Recover => saw_recovery = true,
            _ => {}
        }
        if let Some(report) = simulation.combat_report()
            && report.outcome() == CombatOutcome::Victory
        {
            if first_victory_tick.is_none() {
                first_report_ok =
                    first_target.is_some_and(|target| report.actor_report(target).is_some());
                first_report_end_tick = Some(report.ended_at_tick());
                first_victory_tick = Some(tick);
            } else if report.ended_at_tick() > first_report_end_tick.unwrap_or_default()
                && second_target.is_some_and(|target| report.actor_report(target).is_some())
            {
                second_report_ok = true;
                second_victory_tick = Some(tick);
            }
        }
        commit_cli_movement(&mut simulation)?;
        tick = tick.saturating_add(1);
    }
    if !supported
        || !saw_recovery
        || !first_report_ok
        || !second_report_ok
        || first_victory_tick.is_none()
        || second_victory_tick.is_none()
        || first_target == second_target
    {
        return Err(format!(
            "hunting cycle incomplete: supported={supported}, recovery={saw_recovery}, first={first_target:?}/{first_victory_tick:?}, second={second_target:?}/{second_victory_tick:?}, state={:?}, reason={}",
            simulation.autonomous_hunting_state(),
            simulation.autonomous_hunting_reason()
        ));
    }
    let (mut line_of_sight, spatial) = adapter_inputs(&simulation, &content);
    line_of_sight.clear(player, tank);
    simulation
        .advance_autonomous_combat_tick_with_training_and_spatial(
            &content,
            &[],
            &[],
            &[],
            &line_of_sight,
            &spatial,
        )
        .map_err(|error| error.to_string())?;
    commit_cli_movement(&mut simulation)?;
    tick = tick.saturating_add(1);
    if simulation
        .combat_report()
        .is_none_or(|report| report.outcome() != CombatOutcome::Victory)
    {
        return Err("final hunting report omitted an enemy or was not Victory".to_owned());
    }
    let duration = started.elapsed();
    Ok(format!(
        "Phase 6C/D autonomous hunt (fixed 20Hz core tick)\nfirst enemy EntityId {} Victory at tick {}; Recover completed; different enemy EntityId {} Victory at tick {}\nexplicit player barrier support: PASS; each Victory report retained its enemy row\ncore ticks: {}; elapsed: {} ms; end state: {:?}\n",
        first_target.unwrap().as_u64(),
        first_victory_tick.unwrap(),
        second_target.unwrap().as_u64(),
        second_victory_tick.unwrap(),
        tick,
        duration.as_millis(),
        simulation.autonomous_hunting_state(),
    ))
}

fn spawn_at(
    simulation: &mut Simulation,
    faction: Faction,
    position: [f32; 3],
    hp: u32,
    mp: u32,
) -> Result<healer_duty_core::EntityId, String> {
    simulation
        .spawn_entity_with_state(
            Health::new(hp, hp),
            Mana::new(mp, mp),
            faction,
            WorldPosition::try_new(position[0], position[1], position[2])
                .map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())
}

fn adapter_inputs(
    simulation: &Simulation,
    content: &ContentPack,
) -> (LineOfSightResults, NpcSpatialSnapshot) {
    let queries = simulation.npc_spatial_queries(content);
    let mut line_of_sight = LineOfSightResults::new();
    let mut spatial = NpcSpatialSnapshot::new();
    for query in &queries {
        if query.actor() != query.target() {
            line_of_sight.clear(query.actor(), query.target());
        }
        if !query.candidates().is_empty() {
            let actor_position = simulation
                .world()
                .entity(query.actor())
                .expect("query actor exists")
                .position();
            spatial.set_candidates(
                query.actor(),
                query.target(),
                query
                    .candidates()
                    .iter()
                    .copied()
                    .map(|position| {
                        NpcSpatialCandidate::new(
                            position,
                            true,
                            actor_position.distance_to(position),
                            LineOfSight::Clear,
                        )
                    })
                    .collect(),
            );
        }
    }
    (line_of_sight, spatial)
}

fn commit_cli_movement(simulation: &mut Simulation) -> Result<(), String> {
    let mut updates = Vec::new();
    for intent in simulation.npc_movement_intents() {
        let Some(entity) = simulation.world().entity(intent.actor()) else {
            continue;
        };
        let Some(destination) = intent.destination() else {
            continue;
        };
        let current = entity.position();
        let distance = current.distance_to(destination);
        if distance <= 0.22 {
            updates.push((intent.actor(), destination));
            continue;
        }
        let ratio = (0.22 / distance) as f32;
        updates.push((
            intent.actor(),
            WorldPosition::try_new(
                current.x() + (destination.x() - current.x()) * ratio,
                current.y() + (destination.y() - current.y()) * ratio,
                current.z() + (destination.z() - current.z()) * ratio,
            )
            .map_err(|error| error.to_string())?,
        ));
    }
    if !updates.is_empty() {
        simulation
            .commit_space_positions(&updates)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}
