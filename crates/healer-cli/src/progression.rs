use std::{fmt::Write as _, fs, path::PathBuf, process::Command};

use healer_duty_core::{
    BaseStat, CombatEvent, CombatOutcome, CombatRequest, CombatRewardSummary, ContentPack,
    EntityId, EquipmentSlot, Faction, FieldActorIdentity, FieldActorKind, FieldLifecycleEvent,
    Health, LineOfSight, LineOfSightResults, Mana, NpcAssignment, NpcRole, ObservationTier,
    PerceptionAxis, Simulation, SimulationEvent, WorldPosition,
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
    barrier_effects: u64,
    potion_healing: u64,
    wallet_after_transactions: u64,
    hp_tier_after_learning: ObservationTier,
    hp_tier_after_charm: ObservationTier,
    hp_tier_after_charm_removal: ObservationTier,
    late_field_reports: Vec<CombatRewardSummary>,
    save_roundtrip: SaveRoundtrip,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SaveRoundtrip {
    saved_tick: u64,
    restored_tick: u64,
    previous_reward_session_id: u64,
    continued_reward_session_id: u64,
    cross_process_read: bool,
    status_entries: usize,
    actors_with_remaining_cooldown: usize,
    active_field_monsters: usize,
    pending_respawns: usize,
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
    if first.player_base_level != 5
        || first.player_job_level != 5
        || first.player_stat_points != 9
        || first.player_skill_points != 1
        || first.player_base_xp != 290
        || first.player_job_xp != 190
        || first.tank_base_xp != first.player_base_xp
        || first.maximum_mp_after_allocation != 124
        || first.barrier_effects == 0
        || first.potion_healing == 0
        || first.wallet_after_transactions == 0
        || first.hp_tier_after_learning != ObservationTier::Precise
        || first.hp_tier_after_charm != ObservationTier::Basic
        || first.hp_tier_after_charm_removal != ObservationTier::Precise
        || first.late_field_reports.len() != 5
    {
        return Err(format!(
            "field progression mismatch: Base/Job={}/{}, XP={}/{}, points={}/{}, Tank XP={}, MP after allocation={}/{}, barrier={}, potion heal={}, wallet={}, HP tiers={:?}/{:?}/{:?}, late reports={}",
            first.player_base_level,
            first.player_job_level,
            first.player_base_xp,
            first.player_job_xp,
            first.player_stat_points,
            first.player_skill_points,
            first.tank_base_xp,
            first.current_mp_after_allocation,
            first.maximum_mp_after_allocation,
            first.barrier_effects,
            first.potion_healing,
            first.wallet_after_transactions,
            first.hp_tier_after_learning,
            first.hp_tier_after_charm,
            first.hp_tier_after_charm_removal,
            first.late_field_reports.len()
        ));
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
        "Phase 7C/D progression scenario (core 20Hz; ordinary field rewards and CombatRequest only)"
    )
    .unwrap();
    writeln!(
        output,
        "forest field: 2 slimes, 2 wolves, 2 spiders, 2 casters; first healer effective heal={} / damage={} (support-only first victory); recipients=4 per victory",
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
        "skill learning: barrier used in the next ordinary fight (player support effects={})",
        first.barrier_effects
    )
    .unwrap();
    writeln!(
        output,
        "perception: hp none→basic→precise; removing sensing_charm retained the learned Precise tier"
    )
    .unwrap();
    writeln!(
        output,
        "shop: healing_staff equipped; post-transaction wallet={}; staff maximum MP={} (current MP preserved)",
        first.wallet_after_transactions,
        first.maximum_mp_after_allocation.saturating_add(16)
    )
    .unwrap();
    writeln!(
        output,
        "consumable: minor_healing_potion restored HP in combat (effective heal={})",
        first.potion_healing
    )
    .unwrap();
    writeln!(
        output,
        "identical field reports across repeat: PASS; guardian report: only forest_guardian reward candidate (summons excluded), recipients=4"
    )
    .unwrap();
    writeln!(
        output,
        "save: noncombat tick {}→{}; status entries {}; actors with remaining cooldown {}; field active/pending respawn {}/{}; report session {} did not regrant; resumed victory session {}; new-process read={}",
        first.save_roundtrip.saved_tick,
        first.save_roundtrip.restored_tick,
        first.save_roundtrip.status_entries,
        first.save_roundtrip.actors_with_remaining_cooldown,
        first.save_roundtrip.active_field_monsters,
        first.save_roundtrip.pending_respawns,
        first.save_roundtrip.previous_reward_session_id,
        first.save_roundtrip.continued_reward_session_id,
        if first.save_roundtrip.cross_process_read { "PASS" } else { "NOT_RUN" }
    )
    .unwrap();
    Ok(output)
}

pub fn run_save_scenario() -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let result = run_field_cycle(&content)?;
    if !result.save_roundtrip.cross_process_read {
        return Err(
            "save scenario requires the CLI executable to verify a new-process read".to_owned(),
        );
    }
    let save = result.save_roundtrip;
    let mut output = String::new();
    writeln!(
        output,
        "Phase 7E/F save and progression scenario (normal CombatRequest rewards)"
    )
    .unwrap();
    writeln!(output, "field cycle: 8 initial monsters, XP/reward→stat allocation→Barrier/HP sensing→shop/equipment/potion/material sale→continued fight").unwrap();
    writeln!(output, "snapshot: tick={} schema v1/content demo-v1/map forest; CharacterId 1..4; world/progression/items/report restored at same tick; statuses={}, cooldown actors={}, active/pending respawn={}/{}", save.saved_tick, save.status_entries, save.actors_with_remaining_cooldown, save.active_field_monsters, save.pending_respawns).unwrap();
    writeln!(output, "reward idempotence: previous report session {} unchanged on load; next victory granted as session {}", save.previous_reward_session_id, save.continued_reward_session_id).unwrap();
    writeln!(output, "new-process JSON read smoke: PASS").unwrap();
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
    let mut monsters_by_kind = ["slime", "forest_wolf", "poison_spider", "forest_caster"]
        .into_iter()
        .map(|kind| {
            let mut actors = spawned
                .iter()
                .filter_map(|(actor, monster_id)| (monster_id == kind).then_some(*actor))
                .collect::<Vec<_>>();
            actors.sort_unstable();
            (kind, actors)
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    for (kind, actors) in &monsters_by_kind {
        if actors.len() != 2 {
            return Err(format!(
                "forest initial spawn did not include two {kind} actors"
            ));
        }
    }
    let slimes = monsters_by_kind.remove("slime").unwrap();
    let wolves = monsters_by_kind.remove("forest_wolf").unwrap();
    let spiders = monsters_by_kind.remove("poison_spider").unwrap();
    let casters = monsters_by_kind.remove("forest_caster").unwrap();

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
            opening_player_skill: None,
            player_item: None,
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
            enemy_skill: Some(("slime_slam", player)),
            open_with_heal: true,
            followup_player_skill: Some("magic_bolt"),
            opening_player_skill: None,
            player_item: None,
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
    simulation
        .learn_skill_node(content, player, "barrier")
        .map_err(|error| format!("earned Job skill point could not learn barrier: {error}"))?;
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
            enemy: wolves[0],
            enemy_skill: None,
            open_with_heal: true,
            followup_player_skill: Some("magic_bolt"),
            opening_player_skill: Some(("barrier", tank)),
            player_item: None,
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
    let barrier_effects = next.player_beneficial_statuses;
    if barrier_effects == 0 {
        return Err(
            "learned barrier was not applied through the next ordinary CombatRequest".to_owned(),
        );
    }

    let mut late_field_reports = Vec::new();
    for wolf in &wolves[1..] {
        wait_out_cooldowns(content, &mut simulation, &party)?;
        let result = fight_field_enemy(
            content,
            &mut simulation,
            &party,
            FieldFightPlan {
                enemy: *wolf,
                enemy_skill: None,
                open_with_heal: true,
                followup_player_skill: Some("magic_bolt"),
                opening_player_skill: None,
                player_item: None,
                allied_strikes: true,
            },
        )?;
        ensure_field_victory(&result, "second forest wolf")?;
        late_field_reports.push(result.summary);
    }

    wait_out_cooldowns(content, &mut simulation, &party)?;
    let first_spider = fight_field_enemy(
        content,
        &mut simulation,
        &party,
        FieldFightPlan {
            enemy: spiders[0],
            enemy_skill: Some(("spider_bite", player)),
            open_with_heal: true,
            followup_player_skill: Some("magic_bolt"),
            opening_player_skill: None,
            player_item: None,
            allied_strikes: true,
        },
    )?;
    ensure_field_victory(&first_spider, "first poison spider")?;
    late_field_reports.push(first_spider.summary);

    simulation
        .commit_space_positions(&[(player, WorldPosition::ZERO)])
        .map_err(|error| error.to_string())?;
    simulation
        .shop_available(content, player, "safe_camp")
        .map_err(|error| format!("player could not reach the safe-camp shop: {error}"))?;
    let staff_instance = simulation
        .buy_item(content, player, "safe_camp", "healing_staff", 1)
        .map_err(|error| format!("safe-camp staff purchase failed: {error}"))?
        .into_iter()
        .next()
        .ok_or_else(|| {
            "safe-camp staff purchase did not create an equipment instance".to_owned()
        })?;
    simulation
        .buy_item(content, player, "safe_camp", "minor_healing_potion", 1)
        .map_err(|error| format!("safe-camp potion purchase failed: {error}"))?;
    let before_staff = simulation
        .world()
        .entity(player)
        .ok_or_else(|| "player disappeared before equipping healing_staff".to_owned())?;
    simulation
        .equip_item(content, player, staff_instance)
        .map_err(|error| format!("healing_staff could not be equipped: {error}"))?;
    let after_staff = simulation.world().entity(player).unwrap();
    if after_staff.mana().maximum_mp() != before_staff.mana().maximum_mp().saturating_add(16)
        || after_staff.mana().current_mp() != before_staff.mana().current_mp()
    {
        return Err(
            "healing_staff did not add MND-derived maximum MP while preserving current MP"
                .to_owned(),
        );
    }

    wait_out_cooldowns(content, &mut simulation, &party)?;
    let second_spider = fight_field_enemy(
        content,
        &mut simulation,
        &party,
        FieldFightPlan {
            enemy: spiders[1],
            enemy_skill: Some(("spider_bite", player)),
            open_with_heal: false,
            followup_player_skill: Some("magic_bolt"),
            opening_player_skill: None,
            player_item: Some("minor_healing_potion"),
            allied_strikes: true,
        },
    )?;
    ensure_field_victory(&second_spider, "second poison spider")?;
    if !second_spider.player_item_consumed || second_spider.player_healing_effective == 0 {
        return Err(
            "ordinary in-combat potion request did not consume the item and heal the player"
                .to_owned(),
        );
    }
    let potion_healing = second_spider.player_healing_effective;
    late_field_reports.push(second_spider.summary);

    for caster in &casters {
        wait_out_cooldowns(content, &mut simulation, &party)?;
        let result = fight_field_enemy(
            content,
            &mut simulation,
            &party,
            FieldFightPlan {
                enemy: *caster,
                enemy_skill: None,
                open_with_heal: true,
                followup_player_skill: Some("magic_bolt"),
                opening_player_skill: None,
                player_item: None,
                allied_strikes: true,
            },
        )?;
        ensure_field_victory(&result, "forest caster")?;
        late_field_reports.push(result.summary);
    }

    let wallet_before_charm = simulation
        .progression_character(player)
        .ok_or_else(|| {
            "player progression record disappeared before the charm purchase".to_owned()
        })?
        .wallet();
    simulation
        .commit_space_positions(&[(player, WorldPosition::ZERO)])
        .map_err(|error| error.to_string())?;
    simulation
        .shop_available(content, player, "safe_camp")
        .map_err(|error| format!("player could not return to the safe-camp shop: {error}"))?;
    simulation
        .buy_item(content, player, "safe_camp", "sensing_charm", 1)
        .map_err(|error| {
            format!(
                "safe-camp sensing charm purchase failed: {error}; wallet={wallet_before_charm}"
            )
        })?;
    let charm_instance = simulation
        .progression_character(player)
        .and_then(|character| {
            character
                .equipment_instances()
                .find(|instance| instance.item_id() == "sensing_charm")
        })
        .map(|instance| instance.instance_id())
        .ok_or_else(|| "sensing_charm purchase did not create an equipment instance".to_owned())?;
    if simulation.observation_tier(player, PerceptionAxis::Hp) != Ok(ObservationTier::None) {
        return Err(
            "HP perception should be untrained before learning or equipping the charm".to_owned(),
        );
    }
    simulation
        .equip_item(content, player, charm_instance)
        .map_err(|error| format!("sensing_charm could not be equipped: {error}"))?;
    let hp_tier_after_charm = simulation
        .observation_tier(player, PerceptionAxis::Hp)
        .map_err(|error| error.to_string())?;
    if hp_tier_after_charm != ObservationTier::Basic {
        return Err("sensing_charm did not grant its independent HP Basic tier".to_owned());
    }
    simulation
        .learn_skill_node(content, player, "hp_basic")
        .map_err(|error| format!("earned Job points could not learn hp_basic: {error}"))?;
    simulation
        .learn_skill_node(content, player, "hp_precise")
        .map_err(|error| format!("earned Job points could not learn hp_precise: {error}"))?;
    let hp_tier_after_learning = simulation
        .observation_tier(player, PerceptionAxis::Hp)
        .map_err(|error| error.to_string())?;
    simulation
        .unequip_item(content, player, EquipmentSlot::Accessory)
        .map_err(|error| format!("sensing_charm could not be removed: {error}"))?;
    let hp_tier_after_charm_removal = simulation
        .observation_tier(player, PerceptionAxis::Hp)
        .map_err(|error| error.to_string())?;
    let material_count = simulation
        .progression_character(player)
        .and_then(|growth| growth.inventory().get("forest_fiber"))
        .copied()
        .unwrap_or(0);
    if material_count == 0 {
        return Err("forest field cycle did not produce a forest_fiber to sell".to_owned());
    }
    simulation
        .sell_stack_item(content, player, "safe_camp", "forest_fiber", 1)
        .map_err(|error| format!("material sale failed: {error}"))?;
    let wallet_after_transactions = simulation.progression_character(player).unwrap().wallet();

    let save_roundtrip = verify_save_roundtrip(content, &simulation, &party)?;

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
        barrier_effects,
        potion_healing,
        wallet_after_transactions,
        hp_tier_after_learning,
        hp_tier_after_charm,
        hp_tier_after_charm_removal,
        late_field_reports,
        save_roundtrip,
    })
}

fn verify_save_roundtrip(
    content: &ContentPack,
    source: &Simulation,
    party: &[EntityId],
) -> Result<SaveRoundtrip, String> {
    let saved_tick = source.tick();
    let saved_world = source.world().clone();
    let saved_report = source
        .combat_report()
        .cloned()
        .ok_or_else(|| "save scenario requires the latest completed report".to_owned())?;
    let previous_reward_session_id = saved_report
        .reward_summary()
        .ok_or_else(|| "latest report omitted its finalized reward summary".to_owned())?
        .session_id();
    let saved_growth = party
        .iter()
        .map(|actor| {
            source
                .progression_character(*actor)
                .cloned()
                .ok_or_else(|| format!("progression missing for actor {}", actor.as_u64()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let saved_status = party
        .iter()
        .map(|actor| source.combat_status(*actor))
        .collect::<Vec<_>>();
    let json = source
        .save_json(content, "forest")
        .map_err(|error| error.to_string())?;
    let snapshot_value: serde_json::Value =
        serde_json::from_str(&json).map_err(|error| error.to_string())?;
    let status_entries = snapshot_value["simulation"]["statuses"]["entries"]
        .as_array()
        .map_or(0, Vec::len);
    let field_runtime = &snapshot_value["simulation"]["field_spawns"]["forest"];
    let active_field_monsters = field_runtime["active"]
        .as_object()
        .map_or(0, |active| active.len());
    let pending_respawns = field_runtime["pending_respawns"]
        .as_array()
        .map_or(0, Vec::len);
    let actors_with_remaining_cooldown = saved_status
        .iter()
        .flatten()
        .filter(|status| {
            status.global_cooldown_remaining_ticks() > 0
                || status.recovery_remaining_ticks() > 0
                || status.cooldowns().values().any(|remaining| *remaining > 0)
        })
        .count();

    let mut source_probe = source.clone();
    let mut next_id_probe =
        Simulation::from_save_json(content, "forest", &json).map_err(|error| error.to_string())?;
    let source_next_id = source_probe
        .spawn_entity(Health::new(1, 1))
        .map_err(|error| error.to_string())?;
    let restored_next_id = next_id_probe
        .spawn_entity(Health::new(1, 1))
        .map_err(|error| error.to_string())?;
    if source_next_id != restored_next_id {
        return Err("world EntityId sequence changed after save/load".to_owned());
    }

    let file_path = std::env::temp_dir().join(format!(
        "healerduty-phase7ef-save-{}-{}.json",
        std::process::id(),
        source.tick()
    ));
    let _cleanup = TemporarySave(file_path.clone());
    fs::write(&file_path, json.as_bytes()).map_err(|error| error.to_string())?;
    let cross_process_read = if is_cli_executable()? {
        let child = Command::new(std::env::current_exe().map_err(|error| error.to_string())?)
            .arg("--read-save-smoke")
            .arg(&file_path)
            .output()
            .map_err(|error| format!("new-process save read failed to start: {error}"))?;
        if !child.status.success()
            || !String::from_utf8_lossy(&child.stdout).contains("SAVE_READ_OK")
        {
            return Err(format!(
                "new-process save read failed: {}",
                String::from_utf8_lossy(&child.stderr)
            ));
        }
        true
    } else {
        false
    };

    let read_back = fs::read_to_string(&file_path).map_err(|error| error.to_string())?;
    let mut restored = Simulation::from_save_json(content, "forest", &read_back)
        .map_err(|error| error.to_string())?;
    let same_tick = restored.tick() == saved_tick;
    let same_world = restored.world() == &saved_world;
    let same_report = restored.combat_report() == Some(&saved_report);
    let same_json = restored
        .save_json(content, "forest")
        .map_err(|error| error.to_string())?
        == json;
    let same_characters = !party.iter().enumerate().any(|(index, actor)| {
        restored.character_id(*actor).map(|id| id.as_u64()) != Some((index + 1) as u64)
            || restored.progression_character(*actor) != Some(&saved_growth[index])
            || restored.combat_status(*actor) != saved_status[index]
    });
    let same_party_order = restored.party_order() == source.party_order();
    let same_hunting_mode = restored.party_hunting_mode() == source.party_hunting_mode();
    let same_hunting_enabled =
        restored.autonomous_hunting_enabled() == source.autonomous_hunting_enabled();
    let same_hunting_state =
        restored.autonomous_hunting_state() == source.autonomous_hunting_state();
    let same_boss_phase =
        restored.boss_phase_index("forest_guardian") == source.boss_phase_index("forest_guardian");
    let same_boss_rechallenge = restored.can_rechallenge_boss(content, "forest_guardian")
        == source.can_rechallenge_boss(content, "forest_guardian");
    if !(same_tick
        && same_world
        && same_report
        && same_json
        && same_characters
        && same_party_order
        && same_hunting_mode
        && same_hunting_enabled
        && same_hunting_state
        && same_boss_phase
        && same_boss_rechallenge)
    {
        return Err(format!(
            "save roundtrip mismatch: tick={same_tick}, world={same_world}, report={same_report}, json={same_json}, characters={same_characters}, order={same_party_order}, hunting_mode={same_hunting_mode}, hunting_enabled={same_hunting_enabled}, hunting_state={same_hunting_state}, boss_phase={same_boss_phase}, boss_rechallenge={same_boss_rechallenge}"
        ));
    }

    let region = content
        .spawn_region("forest")
        .ok_or_else(|| "forest field spawn region is missing".to_owned())?;
    let candidates = (0..region.spawn_points().len()).collect::<Vec<_>>();
    let player_xp_before = restored
        .progression_character(party[0])
        .ok_or_else(|| "player progression is missing after load".to_owned())?
        .base_xp();
    let mut resumed_enemy = None;
    for _ in 0..240 {
        restored
            .set_field_spawn_candidates("forest", &candidates)
            .map_err(|error| error.to_string())?;
        restored
            .advance_combat_tick(content, &[], &LineOfSightResults::new())
            .map_err(|error| error.to_string())?;
        resumed_enemy = first_live_field_monster(&restored);
        if resumed_enemy.is_some() {
            break;
        }
    }
    let enemy =
        resumed_enemy.ok_or_else(|| "no live monster was available after loading".to_owned())?;
    wait_out_cooldowns(content, &mut restored, party)?;
    let continued = fight_field_enemy(
        content,
        &mut restored,
        party,
        FieldFightPlan {
            enemy,
            enemy_skill: None,
            open_with_heal: false,
            followup_player_skill: Some("magic_bolt"),
            opening_player_skill: Some(("barrier", party[1])),
            player_item: None,
            allied_strikes: true,
        },
    )?;
    ensure_field_victory(&continued, "post-load forest fight")?;
    let continued_reward_session_id = continued.summary.session_id();
    let player_xp_after = restored
        .progression_character(party[0])
        .ok_or_else(|| "player progression is missing after resumed fight".to_owned())?
        .base_xp();
    if continued_reward_session_id <= previous_reward_session_id
        || player_xp_after <= player_xp_before
        || continued.summary.recipients().len() != party.len()
    {
        return Err("post-load fight did not grant exactly one new party reward".to_owned());
    }

    Ok(SaveRoundtrip {
        saved_tick,
        restored_tick: saved_tick,
        previous_reward_session_id,
        continued_reward_session_id,
        cross_process_read,
        status_entries,
        actors_with_remaining_cooldown,
        active_field_monsters,
        pending_respawns,
    })
}

fn first_live_field_monster(simulation: &Simulation) -> Option<EntityId> {
    simulation
        .field_actor_registrations()
        .filter_map(|(actor, registration)| {
            (registration.identity().kind() == FieldActorKind::Monster
                && simulation
                    .world()
                    .entity(actor)
                    .is_some_and(|entity| entity.is_alive()))
            .then_some(actor)
        })
        .min()
}

fn is_cli_executable() -> Result<bool, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    Ok(executable
        .file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| stem == "healer-duty-cli"))
}

struct TemporarySave(PathBuf);

impl Drop for TemporarySave {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn read_save_smoke(path: &str) -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let json = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let simulation =
        Simulation::from_save_json(&content, "forest", &json).map_err(|error| error.to_string())?;
    if simulation.persistent_characters().len() != 4 || simulation.tick() == 0 {
        return Err("saved state is missing the initial party or tick".to_owned());
    }
    Ok(format!("SAVE_READ_OK tick={} party=4\n", simulation.tick()))
}

#[derive(Clone, Debug)]
struct FieldFightResult {
    outcome: CombatOutcome,
    summary: CombatRewardSummary,
    player_damage_request: Option<u32>,
    player_healing_effective: u64,
    player_beneficial_statuses: u64,
    player_item_consumed: bool,
}

struct FieldFightPlan<'a> {
    enemy: EntityId,
    enemy_skill: Option<(&'a str, EntityId)>,
    open_with_heal: bool,
    followup_player_skill: Option<&'a str>,
    opening_player_skill: Option<(&'a str, EntityId)>,
    player_item: Option<&'a str>,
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
        opening_player_skill,
        player_item,
        allied_strikes,
    } = plan;
    position_party_for_enemy(simulation, party, enemy)?;
    simulation
        .start_combat_session_with_content(content, party, &[enemy])
        .map_err(|error| error.to_string())?;
    let mut actors = party.to_vec();
    actors.push(enemy);
    let line_of_sight = clear_los(&actors);
    let player = party[0];
    let mut player_damage_request = None;
    let item_count_before = player_item.map(|item_id| {
        simulation
            .progression_character(player)
            .and_then(|character| character.inventory().get(item_id).copied())
            .unwrap_or(0)
    });
    let mut player_item_consumed = false;
    for tick in 0..MAX_FIELD_FIGHT_TICKS {
        let mut requests = Vec::new();
        if let Some((skill, target)) = enemy_skill {
            requests.push(CombatRequest::use_skill(enemy, target, skill));
        }
        if tick == 0
            && let Some(item_id) = player_item
        {
            requests.push(CombatRequest::use_item(player, item_id));
        } else if tick == 0
            && let Some((skill, target)) = opening_player_skill
        {
            requests.push(CombatRequest::use_skill(player, target, skill));
        } else if open_with_heal && tick < 20 {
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
        if let (Some(item_id), Some(before)) = (player_item, item_count_before) {
            let after = simulation
                .progression_character(player)
                .and_then(|character| character.inventory().get(item_id).copied())
                .unwrap_or(0);
            player_item_consumed |= after < before;
        }
        if let Some(report) = simulation.combat_report() {
            let actor_report = report.actor_report(player);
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
                player_healing_effective: actor_report.map_or(0, |actor| actor.healing_effective()),
                player_beneficial_statuses: actor_report
                    .map_or(0, |actor| actor.beneficial_status_applications()),
                player_item_consumed,
            });
        }
    }
    Err(format!(
        "forest fight against EntityId {} exceeded {MAX_FIELD_FIGHT_TICKS} ticks",
        enemy.as_u64()
    ))
}

fn position_party_for_enemy(
    simulation: &mut Simulation,
    party: &[EntityId],
    enemy: EntityId,
) -> Result<(), String> {
    let center = simulation
        .world()
        .entity(enemy)
        .ok_or_else(|| format!("forest enemy EntityId {} is missing", enemy.as_u64()))?
        .position();
    let offsets = [0.0_f32, 1.0, 2.0, 3.0];
    let positions = party
        .iter()
        .zip(offsets)
        .map(|(&actor, offset)| {
            WorldPosition::try_new(center.x() + offset, center.y(), center.z())
                .map(|position| (actor, position))
                .map_err(|error| error.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    simulation
        .commit_space_positions(&positions)
        .map_err(|error| error.to_string())
}

fn ensure_field_victory(result: &FieldFightResult, label: &str) -> Result<(), String> {
    if result.outcome != CombatOutcome::Victory
        || result.summary.recipients().len() != 4
        || result
            .summary
            .recipients()
            .iter()
            .any(|recipient| !recipient.granted())
    {
        return Err(format!(
            "{label} did not produce an ordinary four-actor victory reward"
        ));
    }
    Ok(())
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
    let (mut simulation, party, assignments) = create_party(content, origin)?;
    simulation
        .configure_npc_roster(content, &assignments)
        .map_err(|error| error.to_string())?;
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
            let saved_boss_actor = simulation.boss_actor("forest_guardian");
            let saved_phase = simulation.boss_phase_index("forest_guardian");
            let saved_rechallenge = simulation.can_rechallenge_boss(content, "forest_guardian");
            let snapshot = simulation
                .save_json(content, "forest")
                .map_err(|error| format!("completed guardian state could not be saved: {error}"))?;
            let restored = Simulation::from_save_json(content, "forest", &snapshot)
                .map_err(|error| format!("guardian state could not be loaded: {error}"))?;
            if restored.combat_report() != simulation.combat_report()
                || restored.boss_actor("forest_guardian") != saved_boss_actor
                || restored.boss_phase_index("forest_guardian") != saved_phase
                || restored.can_rechallenge_boss(content, "forest_guardian") != saved_rechallenge
                || restored
                    .save_json(content, "forest")
                    .map_err(|error| error.to_string())?
                    != snapshot
            {
                return Err("guardian phase, retirement, rechallenge state, or report changed across save/load".to_owned());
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
    for actor in &party {
        simulation
            .allocate_character_id(*actor)
            .map_err(|error| error.to_string())?;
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

#[cfg(test)]
mod tests {
    use super::run_scenario;

    #[test]
    fn progression_scenario_covers_skill_learning_inventory_and_shop() {
        let output = run_scenario().unwrap();

        assert!(output.contains("skill learning: barrier used in the next ordinary fight"));
        assert!(output.contains("perception: hp none→basic→precise"));
        assert!(output.contains("shop: healing_staff equipped"));
        assert!(output.contains("consumable: minor_healing_potion restored HP in combat"));
    }
}
