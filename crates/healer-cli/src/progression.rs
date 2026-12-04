use std::fmt::Write as _;

use healer_duty_core::{
    BaseStat, CombatEvent, CombatOutcome, CombatRequest, CombatRewardSummary, ContentPack,
    EntityId, Faction, FieldActorIdentity, FieldActorKind, FieldLifecycleEvent, Health,
    LineOfSight, LineOfSightResults, Mana, NpcAssignment, NpcRole, Simulation, SimulationEvent,
    WorldPosition,
};

const MAX_FIELD_FIGHT_TICKS: usize = 400;
const MAX_BOSS_FIGHT_TICKS: usize = 1_600;

#[derive(Clone, Debug, Eq, PartialEq)]
struct FieldRun {
    first_slime: CombatRewardSummary,
    second_slime: CombatRewardSummary,
    next_wolf: CombatRewardSummary,
    first_heal_effective: u64,
    first_player_damage: u64,
    baseline_bolt: u32,
    improved_bolt: u32,
    player_base_xp: u64,
    player_job_xp: u64,
    tank_base_xp: u64,
    player_base_level: u8,
    player_job_level: u8,
    player_stat_points: u32,
    player_skill_points: u32,
    current_mp_after_allocation: u32,
    maximum_mp_after_allocation: u32,
}

pub fn run_scenario() -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let first = run_field_cycle(&content)?;
    let repeat = run_field_cycle(&content)?;
    if first != repeat {
        return Err(
            "same field seed/session/entity order produced different progression output".to_owned(),
        );
    }
    if first.first_player_damage != 0 || first.first_heal_effective == 0 {
        return Err("the healer did not qualify through an effective support action".to_owned());
    }
    if first.baseline_bolt != 20 || first.improved_bolt != 21 {
        return Err(format!(
            "allocated INT did not change normal magic damage: before={}, after={}",
            first.baseline_bolt, first.improved_bolt
        ));
    }
    if first.player_base_level < 2
        || first.player_job_level < 2
        || first.player_stat_points != 0
        || first.player_skill_points != 1
        || first.player_base_xp != 90
        || first.player_job_xp != 55
        || first.tank_base_xp != first.player_base_xp
        || first.maximum_mp_after_allocation != 124
    {
        return Err("field reward, party progression, allocation or derived maximum did not match the expected result".to_owned());
    }

    let boss_first = run_guardian_reward(&content)?;
    let boss_repeat = run_guardian_reward(&content)?;
    if boss_first != boss_repeat {
        return Err("same guardian session produced a different reward summary".to_owned());
    }
    if boss_first.defeated_monsters().len() != 1
        || boss_first.defeated_monsters()[0].definition_id() != "forest_guardian"
        || boss_first.recipients().len() != 4
        || boss_first
            .recipients()
            .iter()
            .any(|recipient| !recipient.granted())
    {
        return Err(
            "guardian reward included an ineligible actor or omitted a party recipient".to_owned(),
        );
    }

    let mut output = String::new();
    writeln!(
        output,
        "Phase 7A/B progression scenario (core 20Hz; ordinary CombatRequest only)"
    )
    .unwrap();
    writeln!(
        output,
        "forest field: slime ×2 then wolf ×1; first healer effective heal={} / damage={} (support-only first victory); recipients=4 per victory",
        first.first_heal_effective,
        first.first_player_damage
    )
    .unwrap();
    writeln!(
        output,
        "growth: Base Lv.{} / Job Lv.{}; XP={}/{}; points after INT allocation=stat {} / skill {}; NPC Tank Base XP={}",
        first.player_base_level,
        first.player_job_level,
        first.player_base_xp,
        first.player_job_xp,
        first.player_stat_points,
        first.player_skill_points,
        first.tank_base_xp
    )
    .unwrap();
    writeln!(
        output,
        "typed allocation: INT+3 raised maximum MP to {} while current MP stayed {}; magic_bolt requested damage {}→{}",
        first.maximum_mp_after_allocation,
        first.current_mp_after_allocation,
        first.baseline_bolt,
        first.improved_bolt
    )
    .unwrap();
    writeln!(
        output,
        "identical field reports across repeat: PASS; guardian report: only forest_guardian reward candidate (summons excluded), recipients=4"
    )
    .unwrap();
    Ok(output)
}

fn run_field_cycle(content: &ContentPack) -> Result<FieldRun, String> {
    let near_spawn =
        WorldPosition::try_new(-26.0, 0.0, -24.0).map_err(|error| error.to_string())?;
    let (mut simulation, party, assignments) = create_party(content, near_spawn)?;
    simulation
        .configure_npc_roster(content, &assignments)
        .map_err(|error| error.to_string())?;
    let region = content
        .spawn_region("forest")
        .ok_or_else(|| "forest field spawn region is missing".to_owned())?;
    let candidates = (0..region.spawn_points().len()).collect::<Vec<_>>();
    simulation
        .configure_field_spawns(content, "forest")
        .map_err(|error| error.to_string())?;
    simulation
        .set_field_spawn_candidates("forest", &candidates)
        .map_err(|error| error.to_string())?;
    simulation
        .advance_combat_tick(content, &[], &LineOfSightResults::new())
        .map_err(|error| error.to_string())?;
    let spawned = simulation
        .take_field_lifecycle_events()
        .into_iter()
        .filter_map(|event| match event {
            FieldLifecycleEvent::Spawned {
                actor, monster_id, ..
            } => Some((actor, monster_id)),
            FieldLifecycleEvent::Despawned { .. } => None,
        })
        .collect::<Vec<_>>();
    let mut slimes = spawned
        .iter()
        .filter_map(|(actor, monster_id)| (monster_id == "slime").then_some(*actor))
        .collect::<Vec<_>>();
    let wolf = spawned
        .iter()
        .find_map(|(actor, monster_id)| (monster_id == "forest_wolf").then_some(*actor))
        .ok_or_else(|| "forest initial spawn did not include a wolf".to_owned())?;
    if slimes.len() < 2 {
        return Err("forest initial spawn did not include two slimes".to_owned());
    }
    slimes.sort_unstable();

    let player = party[0];
    let tank = party[1];
    let first = fight_field_enemy(
        content,
        &mut simulation,
        &party,
        FieldFightPlan {
            enemy: slimes[0],
            enemy_skill: Some(("slime_slam", tank)),
            open_with_heal: true,
            followup_player_skill: None,
            allied_strikes: true,
        },
    )?;
    if first.outcome != CombatOutcome::Victory || first.summary.recipients().len() != 4 {
        return Err(
            "first ordinary forest hunt did not grant a four-actor victory reward".to_owned(),
        );
    }
    let first_player = simulation
        .combat_report()
        .and_then(|report| report.actor_report(player));
    if first_player.is_none() {
        return Err("first field report omitted the healer actor".to_owned());
    }
    let first_heal_effective = first_player.unwrap().healing_effective();
    let first_player_damage = first_player.unwrap().damage_dealt();

    wait_out_cooldowns(content, &mut simulation, &party)?;
    let second = fight_field_enemy(
        content,
        &mut simulation,
        &party,
        FieldFightPlan {
            enemy: slimes[1],
            enemy_skill: Some(("slime_slam", tank)),
            open_with_heal: true,
            followup_player_skill: Some("magic_bolt"),
            allied_strikes: false,
        },
    )?;
    if second.outcome != CombatOutcome::Victory || second.summary.recipients().len() != 4 {
        return Err(
            "second ordinary forest hunt did not grant a four-actor victory reward".to_owned(),
        );
    }
    let growth = simulation
        .progression_character(player)
        .ok_or_else(|| "healer progression record is missing".to_owned())?;
    if growth.base_level() != 2 || growth.job_level() != 2 || growth.unspent_stat_points() != 3 {
        return Err(
            "two slime victories did not produce the expected first level and points".to_owned(),
        );
    }
    let before_mp = simulation.world().entity(player).unwrap().mana();
    simulation
        .allocate_base_stat(content, player, BaseStat::Intelligence, 3)
        .map_err(|error| error.to_string())?;
    let after_allocation = simulation.world().entity(player).unwrap().mana();
    if after_allocation.current_mp() != before_mp.current_mp()
        || after_allocation.maximum_mp() != before_mp.maximum_mp().saturating_add(24)
    {
        return Err("INT allocation did not preserve current MP and update maximum MP by content coefficients".to_owned());
    }
    let current_mp_after_allocation = after_allocation.current_mp();
    let maximum_mp_after_allocation = after_allocation.maximum_mp();

    // Use the existing MP recovery skill after allocation; capacity growth does
    // not silently refill current MP.
    simulation
        .advance_combat_tick(
            content,
            &[CombatRequest::use_skill(player, player, "meditation")],
            &clear_los(&party),
        )
        .map_err(|error| error.to_string())?;
    wait_out_cooldowns(content, &mut simulation, &party)?;
    let next = fight_field_enemy(
        content,
        &mut simulation,
        &party,
        FieldFightPlan {
            enemy: wolf,
            enemy_skill: None,
            open_with_heal: false,
            followup_player_skill: Some("magic_bolt"),
            allied_strikes: false,
        },
    )?;
    if next.outcome != CombatOutcome::Victory || next.summary.recipients().len() != 4 {
        return Err(
            "post-allocation forest hunt did not produce a party victory reward".to_owned(),
        );
    }
    let improved_bolt = next
        .player_damage_request
        .ok_or_else(|| "post-allocation magic bolt damage was not observed".to_owned())?;
    let tank_base_xp = simulation
        .progression_character(tank)
        .ok_or_else(|| "Tank progression record is missing".to_owned())?
        .base_xp();
    let growth = simulation.progression_character(player).unwrap();

    Ok(FieldRun {
        first_slime: first.summary,
        second_slime: second.summary,
        next_wolf: next.summary,
        first_heal_effective,
        first_player_damage,
        baseline_bolt: second.player_damage_request.ok_or_else(|| {
            "pre-allocation magic bolt damage was not observed in the second hunt".to_owned()
        })?,
        improved_bolt,
        player_base_xp: growth.base_xp(),
        player_job_xp: growth.job_xp(),
        tank_base_xp,
        player_base_level: growth.base_level(),
        player_job_level: growth.job_level(),
        player_stat_points: growth.unspent_stat_points(),
        player_skill_points: growth.unspent_skill_points(),
        current_mp_after_allocation,
        maximum_mp_after_allocation,
    })
}

#[derive(Clone, Debug)]
struct FieldFightResult {
    outcome: CombatOutcome,
    summary: CombatRewardSummary,
    player_damage_request: Option<u32>,
}

struct FieldFightPlan<'a> {
    enemy: EntityId,
    enemy_skill: Option<(&'a str, EntityId)>,
    open_with_heal: bool,
    followup_player_skill: Option<&'a str>,
    allied_strikes: bool,
}

fn fight_field_enemy(
    content: &ContentPack,
    simulation: &mut Simulation,
    party: &[EntityId],
    plan: FieldFightPlan<'_>,
) -> Result<FieldFightResult, String> {
    let FieldFightPlan {
        enemy,
        enemy_skill,
        open_with_heal,
        followup_player_skill,
        allied_strikes,
    } = plan;
    simulation
        .start_combat_session_with_content(content, party, &[enemy])
        .map_err(|error| error.to_string())?;
    let mut actors = party.to_vec();
    actors.push(enemy);
    let line_of_sight = clear_los(&actors);
    let player = party[0];
    let mut player_damage_request = None;
    for tick in 0..MAX_FIELD_FIGHT_TICKS {
        let mut requests = Vec::new();
        if let Some((skill, target)) = enemy_skill {
            requests.push(CombatRequest::use_skill(enemy, target, skill));
        }
        if open_with_heal && tick < 20 {
            requests.push(CombatRequest::use_skill(player, party[1], "basic_heal"));
        } else if let Some(skill) = followup_player_skill {
            requests.push(CombatRequest::use_skill(player, enemy, skill));
        }
        if allied_strikes {
            // A short melee action stream keeps the healer-only contribution
            // visible in the report while using ordinary party CombatRequests.
            requests.push(CombatRequest::use_skill(party[1], enemy, "tank_strike"));
            requests.push(CombatRequest::use_skill(party[2], enemy, "melee_strike"));
        }
        let result = simulation
            .advance_combat_tick(content, &requests, &line_of_sight)
            .map_err(|error| error.to_string())?;
        for event in result.events() {
            if let SimulationEvent::Damaged {
                target, requested, ..
            } = event
                && *target == enemy
            {
                player_damage_request = Some(*requested);
            }
        }
        if let Some(report) = simulation.combat_report() {
            let summary = report
                .reward_summary()
                .ok_or_else(|| {
                    "completed field report omitted its immutable reward summary".to_owned()
                })?
                .clone();
            return Ok(FieldFightResult {
                outcome: report.outcome(),
                summary,
                player_damage_request,
            });
        }
    }
    Err(format!(
        "forest fight against EntityId {} exceeded {MAX_FIELD_FIGHT_TICKS} ticks",
        enemy.as_u64()
    ))
}

fn wait_out_cooldowns(
    content: &ContentPack,
    simulation: &mut Simulation,
    party: &[EntityId],
) -> Result<(), String> {
    for _ in 0..21 {
        simulation
            .advance_combat_tick(content, &[], &LineOfSightResults::new())
            .map_err(|error| error.to_string())?;
    }
    if party
        .iter()
        .any(|actor| simulation.world().entity(*actor).is_none())
    {
        return Err("party actor despawned while waiting between forest fights".to_owned());
    }
    Ok(())
}

fn run_guardian_reward(content: &ContentPack) -> Result<CombatRewardSummary, String> {
    let origin = WorldPosition::ZERO;
    let (mut simulation, party, _assignments) = create_party(content, origin)?;
    simulation
        .configure_boss_encounter(content, "forest_guardian")
        .map_err(|error| error.to_string())?;
    simulation
        .set_boss_spawn_candidates(content, "forest_guardian", &[0])
        .map_err(|error| error.to_string())?;
    let boss = simulation
        .boss_actor("forest_guardian")
        .ok_or_else(|| "forest guardian was not spawned by its configured encounter".to_owned())?;
    let boss_position = simulation.world().entity(boss).unwrap().position();
    simulation
        .commit_space_positions(
            &party
                .iter()
                .copied()
                .map(|actor| (actor, boss_position))
                .collect::<Vec<_>>(),
        )
        .map_err(|error| error.to_string())?;
    simulation
        .set_boss_summon_candidates(content, "forest_guardian", &[0, 1])
        .map_err(|error| error.to_string())?;
    simulation
        .start_combat_session_with_content(content, &party, &[boss])
        .map_err(|error| error.to_string())?;
    let mut observed_phases = std::collections::BTreeSet::new();
    let mut observed_summons = std::collections::BTreeSet::new();

    for _ in 0..MAX_BOSS_FIGHT_TICKS {
        let mut actors = simulation
            .world()
            .entities()
            .iter()
            .map(|entity| entity.id())
            .collect::<Vec<_>>();
        actors.sort_unstable();
        let line_of_sight = clear_los(&actors);
        let target = simulation
            .boss_summon_actors("forest_guardian")
            .into_iter()
            .find(|actor| {
                simulation
                    .world()
                    .entity(*actor)
                    .is_some_and(|entity| entity.is_alive())
            })
            .filter(|_| {
                simulation
                    .world()
                    .entity(boss)
                    .is_some_and(|entity| entity.is_alive())
            })
            .unwrap_or(boss);
        let requests = [
            CombatRequest::use_skill(party[0], target, "magic_bolt"),
            CombatRequest::use_skill(party[1], target, "tank_strike"),
            CombatRequest::use_skill(party[2], target, "melee_strike"),
            CombatRequest::use_skill(party[3], target, "magic_bolt"),
        ];
        let result = simulation
            .advance_combat_tick(content, &requests, &line_of_sight)
            .map_err(|error| error.to_string())?;
        for event in result.combat_events() {
            if let CombatEvent::BossPhaseChanged { phase_name, .. } = event {
                observed_phases.insert(phase_name.clone());
            }
        }
        observed_summons.extend(simulation.boss_summon_actors("forest_guardian"));
        if let Some(report) = simulation.combat_report() {
            if report.outcome() != CombatOutcome::Victory {
                return Err("guardian progression scenario did not end in Victory".to_owned());
            }
            if observed_summons.len() != 2
                || !observed_phases.contains("毒気")
                || !observed_phases.contains("激昂")
            {
                return Err(format!(
                    "guardian scenario missed phase/summon coverage: phases={observed_phases:?}, summons={}",
                    observed_summons.len()
                ));
            }
            let summary = report
                .reward_summary()
                .cloned()
                .ok_or_else(|| "guardian Victory report omitted reward summary".to_owned())?;
            if summary.recipients().iter().any(|recipient| {
                recipient.items().get("guardian_core") != Some(&1)
                    || recipient.base_xp() != 500
                    || recipient.job_xp() != 400
            }) {
                return Err("guardian report did not grant the configured boss rewards".to_owned());
            }
            return Ok(summary);
        }
    }
    Err(format!(
        "guardian progression scenario exceeded {MAX_BOSS_FIGHT_TICKS} ticks"
    ))
}

fn create_party(
    content: &ContentPack,
    position: WorldPosition,
) -> Result<(Simulation, Vec<EntityId>, Vec<NpcAssignment>), String> {
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            position,
        )
        .map_err(|error| error.to_string())?;
    simulation
        .register_field_actor(
            content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "プレイヤー"),
            None,
        )
        .map_err(|error| error.to_string())?;

    let mut party = vec![player];
    let mut assignments = Vec::new();
    for (role, hp, mp, definition_id, display_name) in [
        (NpcRole::Tank, 180, 100, "tank", "Tank"),
        (NpcRole::Melee, 110, 0, "melee", "近接DPS"),
        (NpcRole::Mage, 120, 100, "mage", "魔法DPS"),
    ] {
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(hp, hp),
                Mana::new(mp, mp),
                Faction::Ally,
                position,
            )
            .map_err(|error| error.to_string())?;
        let assignment = NpcAssignment::new(actor, role, Some(player));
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
    Ok((simulation, party, assignments))
}

fn clear_los(actors: &[EntityId]) -> LineOfSightResults {
    let mut results = LineOfSightResults::new();
    for &source in actors {
        for &target in actors {
            if source != target {
                results.set(source, target, LineOfSight::Clear);
            }
        }
    }
    results
}
