use healer_duty_core::{
    CombatEvent, ContentPack, EntityId, Faction, Health, LineOfSight, LineOfSightResults, Mana,
    NpcAction, NpcAssignment, NpcMovementKind, NpcRole, NpcSpatialCandidate, NpcSpatialSnapshot,
    PartyOrder, Simulation, WorldPosition,
};

pub fn run_profile_comparisons() -> Result<String, String> {
    let novice_position = mastery_position("careful_novice")?;
    let veteran_position = mastery_position("focused_veteran")?;
    if novice_position.0 == veteran_position.0 {
        return Err("mastery profiles selected the same melee position".to_owned());
    }

    let fast = warning_reaction("fast_reactor")?;
    let fast_repeat = warning_reaction("fast_reactor")?;
    let slow = warning_reaction("slow_reactor")?;
    if fast != fast_repeat || fast != (Some(4), 110) || slow != (None, 86) {
        return Err(format!(
            "reaction comparison failed: fast={fast:?}, repeat={fast_repeat:?}, slow={slow:?}"
        ));
    }

    let low_attack = tank_first_skill("low_threat_manager", 60)?;
    let aggressive_attack = tank_first_skill("aggressive_low_threat", 60)?;
    let ordinary_caution = tank_first_skill("low_threat_manager", 70)?;
    let careful_caution = tank_first_skill("cautious_low_threat", 70)?;
    if low_attack != "tank_guard"
        || aggressive_attack != "normal_attack"
        || ordinary_caution != "normal_attack"
        || careful_caution != "tank_guard"
    {
        return Err(format!(
            "Tank personality comparison failed: aggression={low_attack}/{aggressive_attack}, caution={ordinary_caution}/{careful_caution}"
        ));
    }

    let default_mage = mage_first_skill("default")?;
    let saver_mage = mage_first_skill("resource_saver")?;
    if default_mage != "magic_bolt" || saver_mage != "meditation" {
        return Err(format!(
            "resource comparison failed: default={default_mage}, saver={saver_mage}"
        ));
    }

    let (coordinated, focus) = melee_target("default", false)?;
    let (independent, _) = melee_target("lone_hunter", false)?;
    let (ordered, _) = melee_target("lone_hunter", true)?;
    if coordinated != focus || independent == focus || ordered != focus {
        return Err(format!(
            "coordination comparison failed: focus={}, independent={}, ordered={}, expected={}",
            coordinated.as_u64(),
            independent.as_u64(),
            ordered.as_u64(),
            focus.as_u64()
        ));
    }

    let aware_taunt = tank_first_skill("threat_aware", 100)?;
    let low_taunt = tank_first_skill("low_threat_manager", 100)?;
    if aware_taunt != "taunt" || low_taunt != "normal_attack" {
        return Err(format!(
            "threat priority comparison failed: aware={aware_taunt}, low={low_taunt}"
        ));
    }
    let aware_fade = mage_uses_fade("threat_aware")?;
    let low_fade = mage_uses_fade("low_threat_manager")?;
    if !aware_fade || low_fade {
        return Err(format!(
            "threat fade comparison failed: aware={aware_fade}, low={low_fade}"
        ));
    }

    Ok(format!(
        "profiles mastery=careful_novice:{}/focused_veteran:{} reaction=fast_reactor:evade@{}-hp{}/slow_reactor:none-hp{} repeatable=true aggression=aggressive:normal_attack/neutral:tank_guard caution=careful:tank_guard/neutral:normal_attack resource=default:{}/saver:{} coordination=default:focus/lone_hunter:local/Attack:focus threat=aware:taunt+fade/low:attack",
        novice_position.0,
        veteran_position.0,
        fast.0.unwrap_or_default(),
        fast.1,
        slow.1,
        default_mage,
        saver_mage,
    ))
}

fn pos(x: f32, z: f32) -> WorldPosition {
    WorldPosition::try_new(x, 0.0, z).expect("fixture positions are finite")
}

fn spawn(
    simulation: &mut Simulation,
    faction: Faction,
    hp: u32,
    max_hp: u32,
    mp: u32,
    max_mp: u32,
    position: WorldPosition,
) -> Result<EntityId, String> {
    simulation
        .spawn_entity_with_state(
            Health::new(hp, max_hp),
            Mana::new(mp, max_mp),
            faction,
            position,
        )
        .map_err(|error| error.to_string())
}

fn clear_los(entities: &[EntityId]) -> LineOfSightResults {
    let mut los = LineOfSightResults::new();
    for source in entities {
        for target in entities {
            if source != target {
                los.clear(*source, *target);
            }
        }
    }
    los
}

fn action_for(simulation: &Simulation, actor: EntityId) -> Result<NpcAction, String> {
    simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == actor)
        .ok_or_else(|| format!("NPC action disappeared for actor {}", actor.as_u64()))
}

fn completed_skill(events: &[CombatEvent], actor: EntityId) -> Option<String> {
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

fn tank_first_skill(profile_id: &str, current_hp: u32) -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 3.0),
    )?;
    let tank = spawn(
        &mut simulation,
        Faction::Ally,
        current_hp,
        100,
        100,
        100,
        pos(0.0, 0.0),
    )?;
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 1.0),
    )?;
    let entities = [player, tank, enemy];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[enemy],
            &[NpcAssignment::new(tank, NpcRole::Tank, Some(player))
                .with_personality_profile_id(profile_id)],
        )
        .map_err(|error| error.to_string())?;
    let tick = simulation
        .advance_autonomous_combat_tick(&content, &[], &clear_los(&entities))
        .map_err(|error| error.to_string())?;
    completed_skill(tick.combat_events(), tank)
        .ok_or_else(|| format!("Tank {profile_id} produced no skill on its first tick"))
}

fn mage_first_skill(profile_id: &str) -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 9.0),
    )?;
    let mage = spawn(
        &mut simulation,
        Faction::Ally,
        120,
        120,
        6,
        100,
        pos(0.0, 7.0),
    )?;
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 0.0),
    )?;
    let entities = [player, mage, enemy];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, mage],
            &[enemy],
            &[NpcAssignment::new(mage, NpcRole::Mage, Some(player))
                .with_personality_profile_id(profile_id)],
        )
        .map_err(|error| error.to_string())?;
    let tick = simulation
        .advance_autonomous_combat_tick(&content, &[], &clear_los(&entities))
        .map_err(|error| error.to_string())?;
    completed_skill(tick.combat_events(), mage)
        .ok_or_else(|| format!("Mage {profile_id} produced no skill on its first tick"))
}

fn melee_target(profile_id: &str, explicit_attack: bool) -> Result<(EntityId, EntityId), String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(5.0, -1.0),
    )?;
    let tank = spawn(
        &mut simulation,
        Faction::Ally,
        180,
        180,
        100,
        100,
        pos(0.0, 0.0),
    )?;
    let melee = spawn(
        &mut simulation,
        Faction::Ally,
        110,
        110,
        0,
        0,
        pos(5.0, 0.0),
    )?;
    let focus = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 1.0),
    )?;
    let nearby = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(5.0, 1.0),
    )?;
    let entities = [player, tank, melee, focus, nearby];
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank, melee],
            &[focus, nearby],
            &[
                NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
                NpcAssignment::new(melee, NpcRole::Melee, Some(player))
                    .with_personality_profile_id(profile_id),
            ],
        )
        .map_err(|error| error.to_string())?;
    let order = if explicit_attack {
        PartyOrder::Attack(focus)
    } else {
        PartyOrder::Follow
    };
    simulation
        .set_party_order(&content, order)
        .map_err(|error| error.to_string())?;
    simulation
        .advance_autonomous_combat_tick(&content, &[], &clear_los(&entities))
        .map_err(|error| error.to_string())?;
    let target = action_for(&simulation, melee)?
        .target()
        .ok_or("melee did not select a hostile target")?;
    Ok((target, focus))
}

fn mastery_position(profile_id: &str) -> Result<(String, WorldPosition), String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 3.0),
    )?;
    let melee = spawn(
        &mut simulation,
        Faction::Ally,
        110,
        110,
        0,
        0,
        pos(0.0, 1.5),
    )?;
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, -1.0),
    )?;
    simulation
        .commit_space_positions(&[(enemy, pos(0.0, 0.0))])
        .map_err(|error| error.to_string())?;
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, melee],
            &[enemy],
            &[NpcAssignment::new(melee, NpcRole::Melee, Some(player))
                .with_personality_profile_id(profile_id)],
        )
        .map_err(|error| error.to_string())?;
    simulation
        .set_party_order(&content, PartyOrder::Follow)
        .map_err(|error| error.to_string())?;
    let mut spatial = NpcSpatialSnapshot::new();
    let front = pos(0.0, 1.5);
    let back = pos(0.0, -1.5);
    spatial.set_candidates(
        melee,
        enemy,
        vec![
            NpcSpatialCandidate::new(front, true, 1.0, LineOfSight::Clear),
            NpcSpatialCandidate::new(back, true, 7.5, LineOfSight::Clear),
        ],
    );
    let tick = simulation
        .advance_autonomous_combat_tick_with_training_and_spatial(
            &content,
            &[],
            &[],
            &[],
            &clear_los(&[player, melee, enemy]),
            &spatial,
        )
        .map_err(|error| error.to_string())?;
    let _ = tick;
    let destination = action_for(&simulation, melee)?
        .movement()
        .destination()
        .ok_or_else(|| format!("Melee {profile_id} did not select a position"))?;
    let label = if destination == front {
        "front"
    } else {
        "back"
    };
    Ok((label.to_owned(), destination))
}

fn warning_reaction(profile_id: &str) -> Result<(Option<u64>, u32), String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 1.0),
    )?;
    let melee = spawn(
        &mut simulation,
        Faction::Ally,
        110,
        110,
        0,
        0,
        pos(2.8, 4.1),
    )?;
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 0.0),
    )?;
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
        .map_err(|error| error.to_string())?;
    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        melee,
        enemy,
        vec![
            NpcSpatialCandidate::new(pos(0.0, 1.5), true, 0.2, LineOfSight::Clear),
            NpcSpatialCandidate::new(pos(1.5, 0.0), true, 4.3, LineOfSight::Clear),
            NpcSpatialCandidate::new(pos(4.5, 4.1), true, 2.5, LineOfSight::Clear),
        ],
    );
    let los = clear_los(&[player, melee, enemy]);
    let mut evade_tick = None;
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
            .map_err(|error| error.to_string())?;
        let action = action_for(&simulation, melee)?;
        if action.movement().kind() == NpcMovementKind::Evade && evade_tick.is_none() {
            evade_tick = Some(tick);
        }
        if action.movement().kind() == NpcMovementKind::Evade
            && let Some(destination) = action.movement().destination()
        {
            let current = simulation
                .world()
                .entity(melee)
                .ok_or("melee disappeared during evasion")?
                .position();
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
            simulation
                .commit_space_positions(&[(melee, next)])
                .map_err(|error| error.to_string())?;
        }
    }
    let hp = simulation
        .world()
        .entity(melee)
        .ok_or("melee disappeared after the warning")?
        .current_hp();
    Ok((evade_tick, hp))
}

fn mage_uses_fade(profile_id: &str) -> Result<bool, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let mut simulation = Simulation::new();
    let player = spawn(
        &mut simulation,
        Faction::Ally,
        100,
        100,
        100,
        100,
        pos(0.0, 1.0),
    )?;
    let mage = spawn(
        &mut simulation,
        Faction::Ally,
        120,
        120,
        100,
        100,
        pos(0.0, 7.0),
    )?;
    let enemy = spawn(
        &mut simulation,
        Faction::Enemy,
        750,
        750,
        100,
        100,
        pos(0.0, 0.0),
    )?;
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, mage],
            &[enemy],
            &[NpcAssignment::new(mage, NpcRole::Mage, Some(player))
                .with_personality_profile_id(profile_id)],
        )
        .map_err(|error| error.to_string())?;
    let los = clear_los(&[player, mage, enemy]);
    let mut used_fade = false;
    for _ in 0..32 {
        let tick = simulation
            .advance_autonomous_combat_tick(&content, &[], &los)
            .map_err(|error| error.to_string())?;
        used_fade |= tick.combat_events().iter().any(
            |event| matches!(event, CombatEvent::CastCompleted { actor, skill_id, .. } if *actor == mage && skill_id == "fade"),
        );
    }
    Ok(used_fade)
}
