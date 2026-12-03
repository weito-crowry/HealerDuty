use std::fmt::Write as _;
use std::time::Instant;

use healer_duty_core::{
    CombatOutcome, ContentPack, DiagnosticCommand, Faction, FieldActorIdentity, FieldActorKind,
    FieldLifecycleEvent, Health, LineOfSightResults, Mana, NpcAssignment, NpcRole, PartyOrder,
    Simulation, WorldPosition,
};

pub fn run_scenario() -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let region = content
        .spawn_region("forest")
        .ok_or_else(|| "embedded content has no forest spawn region".to_owned())?;
    let mut simulation = Simulation::new();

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
