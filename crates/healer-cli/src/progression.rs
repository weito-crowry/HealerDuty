use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::PathBuf,
    process::Command,
};

use healer_duty_core::{
    AreaTargetShape, AutonomousHuntingState, BaseStat, CombatEvent, CombatOutcome,
    CombatRejectionReason, CombatRequest, CombatRewardSummary, ContentPack, EntityId,
    EquipmentSlot, Faction, FieldActorIdentity, FieldActorKind, FieldLifecycleEvent, Health,
    HealthCondition, HealthObservation, InternalEffectEvent, LineOfSight, LineOfSightResults, Mana,
    NpcAssignment, NpcRole, NpcSpatialCandidate, NpcSpatialSnapshot, ObservationTier,
    PartyHuntingMode, PartyOrder, PerceptionAxis, Simulation, SimulationEvent, TelegraphId,
    TelegraphVisual, WorldPosition,
};

const MAX_FIELD_FIGHT_TICKS: usize = 400;
const MAX_BOSS_FIGHT_TICKS: usize = 1_600;

#[derive(Clone, Debug, Eq, PartialEq)]
struct FieldRun {
    initial_wave_ticks: u64,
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
    party: Vec<EntityId>,
    progression_snapshot: String,
    rest_mp_before: u32,
    restored_mp: u32,
    rest_hp_before: u32,
    restored_hp: u32,
    autonomous_hunt: Option<AutonomousHuntProbe>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct AutonomousHuntProbe {
    outcome: CombatOutcome,
    ticks: u64,
    target: u64,
    granted_reward_recipients: usize,
    returned_after_retreat: bool,
    resumed_search: bool,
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
    verify_agi_skills(&content)?;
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
    if first.baseline_bolt != 20 || first.improved_bolt != 23 {
        return Err(format!(
            "allocated INT changed magic damage unexpectedly: before={}, after={}",
            first.baseline_bolt, first.improved_bolt
        ));
    }
    if first.player_base_level != 7
        || first.player_job_level != 4
        || first.player_stat_points != 62
        || first.player_skill_points != 0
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
    let job_40_xp = content.progression().unwrap().job_xp_thresholds()[39];
    let waves = job_40_xp.div_ceil(first.player_job_xp);
    writeln!(
        output,
        "Job40 reference: initial 8-enemy wave={} job XP in {} ticks (20Hz); constant-wave estimate={} waves / {:.1} hours, excluding travel, rest and respawn waits",
        first.player_job_xp,
        first.initial_wave_ticks,
        waves,
        (u128::from(waves) * u128::from(first.initial_wave_ticks)) as f64 / 72_000.0,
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
        "AGI skills: all ranks, HP 15/16 boundary, fixed DEC chance, core speed and normal CombatRequest path PASS"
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

fn verify_agi_skills(content: &ContentPack) -> Result<(), String> {
    let increase = content
        .skill("al_incagi")
        .ok_or_else(|| "AL_INCAGI content is missing".to_owned())?;
    let decrease = content
        .skill("al_decagi")
        .ok_or_else(|| "AL_DECAGI content is missing".to_owned())?;
    if increase.max_rank() != 10
        || decrease.max_rank() != 10
        || !increase.dex_cast_reduction()
        || !decrease.dex_cast_reduction()
        || content
            .skill("magic_bolt")
            .is_none_or(|skill| skill.dex_cast_reduction())
    {
        return Err("AL_INCAGI/AL_DECAGI rank or DEX opt-in contract is invalid".to_owned());
    }
    for rank in 1..=10 {
        let inc = increase
            .rank_parameters(rank)
            .ok_or_else(|| format!("AL_INCAGI rank {rank} is missing"))?;
        let dec = decrease
            .rank_parameters(rank)
            .ok_or_else(|| format!("AL_DECAGI rank {rank} is missing"))?;
        if inc.hp_cost() != 15
            || inc.mana_cost() != 15 + 3 * u32::from(rank)
            || inc.effect().duration_ticks() != 20 * (40 + 20 * u32::from(rank))
            || inc.cast_ticks() != 20
            || inc.recovery_ticks() != 20
            || inc.range_m() != 9
            || dec.hp_cost() != 0
            || dec.mana_cost() != 13 + 2 * u32::from(rank)
            || dec.effect().duration_ticks() != 20 * (30 + 10 * u32::from(rank))
            || dec.cast_ticks() != 20
            || dec.recovery_ticks() != 20
            || dec.range_m() != 9
        {
            return Err(format!("Pre-RE rank values differ at AGI rank {rank}"));
        }
    }

    let mut accepted = Simulation::new_practice();
    let player = accepted
        .spawn_entity_with_state(
            Health::new(16, 16),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .map_err(|error| error.to_string())?;
    accepted
        .register_field_actor(
            content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "AGI probe"),
            None,
        )
        .map_err(|error| error.to_string())?;
    let empty_los = LineOfSightResults::new();
    accepted
        .advance_combat_tick(
            content,
            &[CombatRequest::use_skill_at_rank(
                player,
                player,
                "al_incagi",
                1,
            )],
            &empty_los,
        )
        .map_err(|error| error.to_string())?;
    for _ in 0..20 {
        accepted
            .advance_combat_tick(content, &[], &empty_los)
            .map_err(|error| error.to_string())?;
    }
    let player_state = accepted
        .world()
        .entity(player)
        .ok_or_else(|| "player disappeared during Increase AGI probe".to_owned())?;
    if player_state.current_hp() != 1
        || player_state.mana().current_mp() != 82
        || accepted
            .perception_view(player)
            .map_err(|error| error.to_string())?
            .self_statuses()
            .iter()
            .all(|status| status.id() != "increase_agi")
        || accepted.actor_movement_speed_milli_mps(content, player) != Some(8_000)
    {
        return Err(
            "Increase AGI rank 1 did not preserve 1 HP and apply its movement status".to_owned(),
        );
    }

    let mut rejected = Simulation::new_practice();
    let low_hp_player = rejected
        .spawn_entity_with_state(
            Health::new(15, 15),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .map_err(|error| error.to_string())?;
    rejected
        .register_field_actor(
            content,
            low_hp_player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "AGI low HP probe"),
            None,
        )
        .map_err(|error| error.to_string())?;
    let rejected_tick = rejected
        .advance_combat_tick(
            content,
            &[CombatRequest::use_skill_at_rank(
                low_hp_player,
                low_hp_player,
                "al_incagi",
                1,
            )],
            &empty_los,
        )
        .map_err(|error| error.to_string())?;
    if !rejected_tick
        .combat_rejections()
        .iter()
        .any(|request| request.reason() == CombatRejectionReason::NotEnoughHealth)
        || rejected
            .world()
            .entity(low_hp_player)
            .is_none_or(|entity| entity.mana().current_mp() != 100)
    {
        return Err("Increase AGI HP 15 boundary did not reject atomically".to_owned());
    }

    let mut decagi = Simulation::new_practice();
    let caster = decagi
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .map_err(|error| error.to_string())?;
    let target = decagi
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(1.0, 0.0, 0.0).unwrap(),
        )
        .map_err(|error| error.to_string())?;
    for _ in 0..2 {
        decagi
            .advance_combat_tick(content, &[], &empty_los)
            .map_err(|error| error.to_string())?;
    }
    let mut los = LineOfSightResults::new();
    los.clear(caster, target);
    decagi
        .advance_combat_tick(
            content,
            &[CombatRequest::use_skill_at_rank(
                caster,
                target,
                "al_decagi",
                1,
            )],
            &los,
        )
        .map_err(|error| error.to_string())?;
    for _ in 0..20 {
        decagi
            .advance_combat_tick(content, &[], &los)
            .map_err(|error| error.to_string())?;
    }
    if decagi
        .perception_view(target)
        .map_err(|error| error.to_string())?
        .self_statuses()
        .iter()
        .all(|status| status.id() != "decrease_agi")
    {
        return Err("fixed-tick DEC AGI chance probe did not apply its status".to_owned());
    }
    Ok(())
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
    writeln!(output, "snapshot: tick={} schema v7/content demo-v6/map forest; CharacterId 1..4; world/progression/items/report restored at same tick; statuses={}, cooldown actors={}, active/pending respawn={}/{}", save.saved_tick, save.status_entries, save.actors_with_remaining_cooldown, save.active_field_monsters, save.pending_respawns).unwrap();
    writeln!(output, "reward idempotence: previous report session {} unchanged on load; next victory granted as session {}", save.previous_reward_session_id, save.continued_reward_session_id).unwrap();
    writeln!(output, "new-process JSON read smoke: PASS").unwrap();
    Ok(output)
}

pub fn run_balance_scenario() -> Result<String, String> {
    let content = ContentPack::embedded_demo().map_err(|error| error.to_string())?;
    let matrix = run_fresh_encounter_matrix(&content)?;
    let repeated_matrix = run_fresh_encounter_matrix(&content)?;
    if matrix != repeated_matrix {
        return Err("fixed fresh-field fixtures did not replay deterministically".to_owned());
    }

    let first = run_field_cycle_with_balance_path(&content, true)?;
    let replay = run_field_cycle_with_balance_path(&content, true)?;
    if first != replay {
        return Err("normal reward progression did not replay deterministically".to_owned());
    }
    let progressed_spider_solo = run_progressed_spider_solo(&content, &first)?;
    let progressed_spider_solo_replay = run_progressed_spider_solo(&content, &first)?;
    if progressed_spider_solo != progressed_spider_solo_replay {
        return Err("normal progressed spider-solo replay was not deterministic".to_owned());
    }
    let boss = run_progressed_guardian(&content, &first)?;
    if boss.outcome != CombatOutcome::Victory
        || boss.phases != ["毒気", "激昂"]
        || boss.summons != 2
        || boss.retired_summons != 2
    {
        return Err(format!(
            "normal progressed guardian did not reach the expected victory closeout: outcome={:?}, phases={:?}, summons={}/{}",
            boss.outcome, boss.phases, boss.summons, boss.retired_summons
        ));
    }

    let mut output = String::new();
    writeln!(
        output,
        "Phase 8C balance scenario (core 20Hz; normal Simulation, content, field rewards and CombatRequest only)"
    )
    .unwrap();
    writeln!(
        output,
        "fresh start: practice_access=false; Base/Job=1/1; five initial healer skills; no perception, items or equipment; content reward_seed=70401 and ascending forest spawn candidates"
    )
    .unwrap();
    writeln!(
        output,
        "fresh field comparison (same fixture replayed twice for determinism; these are not independent samples or win rates):"
    )
    .unwrap();
    for trial in &matrix {
        writeln!(
            output,
            "  {} x{} / {}: {:?}, ticks={}, party_HP_deficit_at_end={}, healer_MP_spent={}, heal/overheal/shield/cleanse={}/{}/{}/{}, KO/revive={}/{}, reward_XP/jobXP/currency={}/{}/{}, player_skills={:?}",
            trial.monster_id,
            trial.enemy_count,
            trial.support.as_str(),
            trial.outcome,
            trial.ticks,
            trial.party_hp_deficit,
            trial.player_mana_spent,
            trial.healing,
            trial.overheal,
            trial.shield_absorbed,
            trial.cleanses,
            trial.knockouts,
            trial.revives,
            trial.base_xp,
            trial.job_xp,
            trial.currency,
            trial.player_skills
        )
        .unwrap();
    }
    writeln!(
        output,
        "progressed-support comparison: poison_spider x1 after ordinary 8-enemy field rewards, earned Barrier/Basic perception, purchased/equipped healing_staff, and natural respawn: {:?}, ticks={}, party_HP_deficit_at_end={}, healer_MP_spent={}, heal/overheal/shield/cleanse={}/{}/{}/{}, KO/revive={}/{}, reward_XP/jobXP/currency={}/{}/{}, player_skills={:?}; same scenario replay=PASS",
        progressed_spider_solo.outcome,
        progressed_spider_solo.ticks,
        progressed_spider_solo.party_hp_deficit,
        progressed_spider_solo.player_mana_spent,
        progressed_spider_solo.healing,
        progressed_spider_solo.overheal,
        progressed_spider_solo.shield_absorbed,
        progressed_spider_solo.cleanses,
        progressed_spider_solo.knockouts,
        progressed_spider_solo.revives,
        progressed_spider_solo.base_xp,
        progressed_spider_solo.job_xp,
        progressed_spider_solo.currency,
        progressed_spider_solo.player_skills
    )
    .unwrap();
    writeln!(
        output,
        "normal progression: 8/8 initial field enemies defeated by ordinary requests; healer Base/Job={}/{}, XP={}/{}, learned barrier+HP/status/telegraph Basic; weapon/potion/charm bought, staff equipped, potion ordinary-request effective heal={}, fiber sold; wallet={}, stat/skill points={}/{}, Rest HP={}->{}, MP={}->{}, order=Follow/Rest/Camp",
        first.player_base_level,
        first.player_job_level,
        first.player_base_xp,
        first.player_job_xp,
        first.potion_healing,
        first.wallet_after_transactions,
        first.player_stat_points,
        first.player_skill_points,
        first.rest_hp_before,
        first.restored_hp,
        first.rest_mp_before,
        first.restored_mp,
    )
    .unwrap();
    if let Some(hunt) = &first.autonomous_hunt {
        writeln!(
            output,
            "normal autonomous hunt: {:?}, ticks={}, target EntityId={}, granted_reward_recipients={}, retreat_return={}, rest_and_search_resume={}, practice_access=false, Training/Diagnostic=unused; Camp/MoveWithPlayer and normal space adapter exercised",
            hunt.outcome,
            hunt.ticks,
            hunt.target,
            hunt.granted_reward_recipients,
            hunt.returned_after_retreat,
            hunt.resumed_search
        )
        .unwrap();
    }
    writeln!(
        output,
        "normal progression guardian: {:?}, ticks={}, phases={:?}, summons={}/{} retired, area casts cone/circle={}/{}, player dodges cone/circle={}/{}, party HP deficit at end/healer MP spent={}/{}, heal/overheal/shield/cleanse={}/{}/{}/{}, KO/revive={}/{}, reward recipients={}, boss reward XP/jobXP/currency={}/{}/{}, final Base/Job={}/{}, wallet={}, gear=healing_staff, potion requests={}, save schema v7 roundtrip=PASS",
        boss.outcome,
        boss.ticks,
        boss.phases,
        boss.summons,
        boss.retired_summons,
        boss.boss_cone_casts,
        boss.boss_circle_casts,
        boss.player_cone_evades,
        boss.player_circle_evades,
        boss.party_hp_deficit,
        boss.player_mana_spent,
        boss.healing,
        boss.overheal,
        boss.shield_absorbed,
        boss.cleanses,
        boss.knockouts,
        boss.revives,
        boss.reward_recipients,
        boss.player_base_xp,
        boss.player_job_xp,
        boss.player_currency,
        boss.player_base_level,
        boss.player_job_level,
        boss.wallet,
        boss.potions_used,
    )
    .unwrap();
    writeln!(
        output,
        "same fixture replay: PASS; GUI/OS mouse/render FPS: NOT_RUN (headless simulation only)"
    )
    .unwrap();
    Ok(output)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SupportLevel {
    None,
    Basic,
    Progressed,
}

impl SupportLevel {
    const fn as_str(self) -> &'static str {
        match self {
            Self::None => "no-support",
            Self::Basic => "initial-basic-support",
            Self::Progressed => "normally-progressed-support",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct NormalTrial {
    monster_id: String,
    enemy_count: usize,
    support: SupportLevel,
    outcome: CombatOutcome,
    ticks: u64,
    party_hp_deficit: u64,
    player_mana_spent: u64,
    healing: u64,
    overheal: u64,
    shield_absorbed: u64,
    cleanses: u64,
    knockouts: u64,
    revives: u64,
    base_xp: u64,
    job_xp: u64,
    currency: u64,
    player_skills: BTreeSet<String>,
}

fn run_fresh_encounter_matrix(content: &ContentPack) -> Result<Vec<NormalTrial>, String> {
    let mut trials = Vec::new();
    for monster_id in ["slime", "forest_wolf", "poison_spider", "forest_caster"] {
        for enemy_count in [1, 2] {
            for support in [SupportLevel::None, SupportLevel::Basic] {
                trials.push(run_fresh_encounter_trial(
                    content,
                    monster_id,
                    enemy_count,
                    support,
                )?);
            }
        }
    }
    Ok(trials)
}

fn run_fresh_encounter_trial(
    content: &ContentPack,
    monster_id: &str,
    enemy_count: usize,
    support: SupportLevel,
) -> Result<NormalTrial, String> {
    let near_spawn =
        WorldPosition::try_new(-26.0, 0.0, -24.0).map_err(|error| error.to_string())?;
    let (mut simulation, party, mut assignments) = create_party(content, near_spawn)?;
    simulation
        .configure_npc_roster(content, &assignments)
        .map_err(|error| error.to_string())?;
    simulation
        .configure_field_spawns(content, "forest")
        .map_err(|error| error.to_string())?;
    let region = content
        .spawn_region("forest")
        .ok_or_else(|| "forest spawn region is missing".to_owned())?;
    let candidates = (0..region.spawn_points().len()).collect::<Vec<_>>();
    simulation
        .set_field_spawn_candidates("forest", &candidates)
        .map_err(|error| error.to_string())?;
    simulation
        .advance_combat_tick(content, &[], &LineOfSightResults::new())
        .map_err(|error| error.to_string())?;
    simulation.take_field_lifecycle_events();
    if simulation.practice_access() {
        return Err("fresh comparison unexpectedly enabled practice access".to_owned());
    }
    let mut candidates = simulation
        .field_actor_registrations()
        .filter_map(|(actor, registration)| {
            (registration.identity().definition_id() == monster_id
                && simulation
                    .world()
                    .entity(actor)
                    .is_some_and(|entity| entity.is_alive()))
            .then_some(actor)
        })
        .collect::<Vec<_>>();
    candidates.sort_unstable();
    if candidates.len() < enemy_count {
        return Err(format!(
            "fresh forest fixture spawned {} {monster_id} actors, expected at least {enemy_count}",
            candidates.len()
        ));
    }
    let enemies = candidates.into_iter().take(enemy_count).collect::<Vec<_>>();
    for enemy in &enemies {
        let assignment = simulation
            .field_actor_registrations()
            .find(|(actor, _)| actor == enemy)
            .and_then(|(_, registration)| registration.assignment())
            .cloned()
            .ok_or_else(|| {
                format!(
                    "field actor {} has no normal NPC assignment",
                    enemy.as_u64()
                )
            })?;
        assignments.push(assignment);
    }
    position_party_for_enemy(&mut simulation, &party, enemies[0])?;
    simulation
        .start_autonomous_combat_session(content, &party, &enemies, &assignments)
        .map_err(|error| error.to_string())?;
    let started_at = simulation.tick();
    let player = party[0];
    let mut player_skills = BTreeSet::new();
    let mut ticks = 0_u64;
    let max_ticks = 1_200;
    while ticks < max_ticks && simulation.combat_report().is_none() {
        let requests = if support == SupportLevel::Basic {
            basic_healer_request(&simulation, content, player, &party, &enemies)
                .into_iter()
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
        let result = simulation
            .advance_autonomous_combat_tick_with_spatial(
                content,
                &requests,
                &line_of_sight,
                &spatial,
            )
            .map_err(|error| error.to_string())?;
        for event in result.combat_events() {
            if let CombatEvent::CastCompleted {
                actor, skill_id, ..
            } = event
                && *actor == player
            {
                player_skills.insert(skill_id.clone());
            }
        }
        step_cli_npc_movement_excluding(&mut simulation, &enemies)?;
        ticks += 1;
    }
    if simulation.combat_report().is_none() {
        simulation.request_combat_retreat();
        let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
        simulation
            .advance_autonomous_combat_tick_with_spatial(content, &[], &line_of_sight, &spatial)
            .map_err(|error| error.to_string())?;
    }
    let report = simulation
        .combat_report()
        .ok_or_else(|| format!("fresh {monster_id} fixture did not freeze a combat report"))?;
    let actors = report.actor_reports().collect::<Vec<_>>();
    let party_hp_deficit = party
        .iter()
        .filter_map(|actor| simulation.world().entity(*actor))
        .map(|entity| u64::from(entity.maximum_hp().saturating_sub(entity.current_hp())))
        .sum();
    let player_report = report.actor_report(player);
    let rewards = report.reward_summary();
    let reward = rewards.and_then(|summary| {
        summary
            .recipients()
            .iter()
            .find(|recipient| recipient.actor() == player)
    });
    let _elapsed_ticks = simulation.tick().saturating_sub(started_at);
    Ok(NormalTrial {
        monster_id: monster_id.to_owned(),
        enemy_count,
        support,
        outcome: report.outcome(),
        ticks,
        party_hp_deficit,
        player_mana_spent: player_report.map_or(0, |actor| actor.mana_spent()),
        healing: actors.iter().map(|actor| actor.healing_effective()).sum(),
        overheal: actors.iter().map(|actor| actor.overheal()).sum(),
        shield_absorbed: actors.iter().map(|actor| actor.shield_absorbed()).sum(),
        cleanses: actors
            .iter()
            .map(|actor| actor.cleansed_status_count())
            .sum(),
        knockouts: actors.iter().map(|actor| actor.knockouts()).sum(),
        revives: actors.iter().map(|actor| actor.revives()).sum(),
        base_xp: reward.map_or(0, |recipient| recipient.base_xp()),
        job_xp: reward.map_or(0, |recipient| recipient.job_xp()),
        currency: reward.map_or(0, |recipient| recipient.currency()),
        player_skills,
    })
}

fn run_progressed_spider_solo(
    content: &ContentPack,
    field: &FieldRun,
) -> Result<NormalTrial, String> {
    let mut simulation = Simulation::from_save_json(content, "forest", &field.progression_snapshot)
        .map_err(|error| format!("progressed field snapshot could not be restored: {error}"))?;
    let party = field.party.clone();
    let player = *party
        .first()
        .ok_or_else(|| "progressed field party has no player".to_owned())?;
    if simulation.practice_access()
        || simulation
            .progression_character(player)
            .is_none_or(|character| character.base_level() < 2 || character.job_level() < 2)
        || simulation
            .progression_character(player)
            .is_none_or(|character| !character.knows_skill("barrier"))
        || simulation
            .progression_character(player)
            .is_none_or(|character| {
                !character.equipment_instances().any(|item| {
                    item.item_id() == "healing_staff"
                        && character.equipped_instance_id(EquipmentSlot::Weapon)
                            == Some(item.instance_id())
                })
            })
    {
        return Err(
            "progressed spider trial did not load normally earned skills/equipment".to_owned(),
        );
    }
    simulation
        .set_autonomous_hunting_enabled(false)
        .map_err(|error| error.to_string())?;
    simulation
        .set_party_order(content, PartyOrder::Rest)
        .map_err(|error| error.to_string())?;

    let mut spiders = Vec::new();
    for _ in 0..1_000 {
        spiders = simulation
            .field_actor_registrations()
            .filter_map(|(actor, registration)| {
                (registration.identity().definition_id() == "poison_spider"
                    && simulation
                        .world()
                        .entity(actor)
                        .is_some_and(|entity| entity.is_alive()))
                .then_some(actor)
            })
            .collect();
        spiders.sort_unstable();
        spiders.dedup();
        if spiders.len() >= 2 {
            break;
        }
        simulation
            .advance_combat_tick(content, &[], &LineOfSightResults::new())
            .map_err(|error| format!("natural field respawn tick failed: {error}"))?;
    }
    if spiders.len() < 2 {
        return Err(format!(
            "natural forest respawn produced only {} living spiders in 1,000 ticks",
            spiders.len()
        ));
    }
    // Fight one respawned spider to compare ordinary fresh one-enemy pulls
    // against earned support without manufacturing an enemy or changing HP.
    spiders.truncate(1);
    simulation
        .set_party_order(content, PartyOrder::Follow)
        .map_err(|error| error.to_string())?;
    if simulation.observation_tier(player, PerceptionAxis::Statuses) != Ok(ObservationTier::Basic) {
        return Err("progressed spider trial did not learn status perception".to_owned());
    }

    position_party_for_enemy(&mut simulation, &party, spiders[0])?;
    let mut assignments = vec![
        NpcAssignment::new(party[1], NpcRole::Tank, Some(player)),
        NpcAssignment::new(party[2], NpcRole::Melee, Some(player)),
        NpcAssignment::new(party[3], NpcRole::Mage, Some(player)),
    ];
    for spider in &spiders {
        let assignment = simulation
            .field_actor_registrations()
            .find(|(actor, _)| actor == spider)
            .and_then(|(_, registration)| registration.assignment())
            .cloned()
            .ok_or_else(|| format!("respawned spider {} has no assignment", spider.as_u64()))?;
        assignments.push(assignment);
    }
    assignments.sort_by_key(|assignment| assignment.actor());
    simulation
        .start_autonomous_combat_session(content, &party, &spiders, &assignments)
        .map_err(|error| error.to_string())?;

    let mut player_skills = BTreeSet::new();
    let mut ticks = 0_u64;
    while ticks < 1_200 && simulation.combat_report().is_none() {
        let requests = healer_request(&simulation, content, player, &party, &spiders, true)
            .into_iter()
            .collect::<Vec<_>>();
        let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
        let result = simulation
            .advance_autonomous_combat_tick_with_spatial(
                content,
                &requests,
                &line_of_sight,
                &spatial,
            )
            .map_err(|error| error.to_string())?;
        for event in result.combat_events() {
            if let CombatEvent::CastCompleted {
                actor, skill_id, ..
            } = event
                && *actor == player
            {
                player_skills.insert(skill_id.clone());
            }
        }
        step_cli_npc_movement_excluding(&mut simulation, &spiders)?;
        ticks += 1;
    }
    if simulation.combat_report().is_none() {
        simulation.request_combat_retreat();
        let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
        simulation
            .advance_autonomous_combat_tick_with_spatial(content, &[], &line_of_sight, &spatial)
            .map_err(|error| error.to_string())?;
    }
    let report = simulation
        .combat_report()
        .ok_or_else(|| "progressed spider pair did not freeze a report".to_owned())?;
    let actor_reports = report.actor_reports().collect::<Vec<_>>();
    let player_report = report.actor_report(player);
    let reward = report.reward_summary().and_then(|summary| {
        summary
            .recipients()
            .iter()
            .find(|recipient| recipient.actor() == player)
    });
    let party_hp_deficit = party
        .iter()
        .filter_map(|actor| simulation.world().entity(*actor))
        .map(|entity| u64::from(entity.maximum_hp().saturating_sub(entity.current_hp())))
        .sum();
    Ok(NormalTrial {
        monster_id: "poison_spider".to_owned(),
        enemy_count: spiders.len(),
        support: SupportLevel::Progressed,
        outcome: report.outcome(),
        ticks,
        party_hp_deficit,
        player_mana_spent: player_report.map_or(0, |actor| actor.mana_spent()),
        healing: actor_reports
            .iter()
            .map(|actor| actor.healing_effective())
            .sum(),
        overheal: actor_reports.iter().map(|actor| actor.overheal()).sum(),
        shield_absorbed: actor_reports
            .iter()
            .map(|actor| actor.shield_absorbed())
            .sum(),
        cleanses: actor_reports
            .iter()
            .map(|actor| actor.cleansed_status_count())
            .sum(),
        knockouts: actor_reports.iter().map(|actor| actor.knockouts()).sum(),
        revives: actor_reports.iter().map(|actor| actor.revives()).sum(),
        base_xp: reward.map_or(0, |recipient| recipient.base_xp()),
        job_xp: reward.map_or(0, |recipient| recipient.job_xp()),
        currency: reward.map_or(0, |recipient| recipient.currency()),
        player_skills,
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ProgressedBossTrial {
    outcome: CombatOutcome,
    ticks: u64,
    phases: Vec<String>,
    summons: usize,
    retired_summons: usize,
    boss_cone_casts: u64,
    boss_circle_casts: u64,
    player_cone_evades: u64,
    player_circle_evades: u64,
    player_mana_spent: u64,
    party_hp_deficit: u64,
    healing: u64,
    overheal: u64,
    shield_absorbed: u64,
    cleanses: u64,
    knockouts: u64,
    revives: u64,
    reward_recipients: usize,
    player_base_xp: u64,
    player_job_xp: u64,
    player_currency: u64,
    player_base_level: u8,
    player_job_level: u8,
    wallet: u64,
    potions_used: u64,
}

fn run_progressed_guardian(
    content: &ContentPack,
    field: &FieldRun,
) -> Result<ProgressedBossTrial, String> {
    let mut simulation = Simulation::from_save_json(content, "forest", &field.progression_snapshot)
        .map_err(|error| format!("progressed field snapshot could not be restored: {error}"))?;
    let party = field.party.clone();
    let player = party[0];
    if simulation.practice_access()
        || simulation
            .progression_character(player)
            .is_none_or(|character| character.base_level() < 2 || character.job_level() < 2)
    {
        return Err("guardian trial did not load normally-earned progression".to_owned());
    }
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
        .ok_or_else(|| "normal guardian encounter did not spawn its configured actor".to_owned())?;
    simulation.take_field_lifecycle_events();
    position_party_for_enemy(&mut simulation, &party, boss)?;
    let mut assignments = vec![
        NpcAssignment::new(party[1], NpcRole::Tank, Some(player)),
        NpcAssignment::new(party[2], NpcRole::Melee, Some(player)),
        NpcAssignment::new(party[3], NpcRole::Mage, Some(player)),
        NpcAssignment::new(boss, NpcRole::Enemy, None)
            .with_personality_profile_id("steadfast_veteran"),
    ];
    assignments.sort_by_key(|assignment| assignment.actor());
    simulation
        .start_autonomous_combat_session(content, &party, &[boss], &assignments)
        .map_err(|error| error.to_string())?;

    let mut phases = Vec::new();
    let mut summon_ids = BTreeSet::new();
    let mut retired_summons = BTreeSet::new();
    let mut player_cone_evades = 0_u64;
    let mut player_circle_evades = 0_u64;
    let mut boss_cone_casts = 0_u64;
    let mut boss_circle_casts = 0_u64;
    let mut pending_player_shapes = BTreeMap::<TelegraphId, TelegraphVisual>::new();
    let mut knockouts = 0_u64;
    let mut ticks = 0_u64;
    let mut player_dodging = false;
    while ticks < 3_000 && simulation.combat_report().is_none() {
        let requests = if player_dodging {
            Vec::new()
        } else {
            progressed_healer_request(&simulation, content, player, &party, boss)
        };
        let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
        let tick = simulation
            .advance_autonomous_combat_tick_with_spatial(
                content,
                &requests,
                &line_of_sight,
                &spatial,
            )
            .map_err(|error| error.to_string())?;
        let player_position = simulation.world().entity(player).unwrap().position();
        for perceived in simulation
            .perceived_telegraphs(player, content)
            .map_err(|error| error.to_string())?
        {
            let visual = perceived.visual();
            if visual.caster() == boss
                && inside_public_shape(
                    player_position,
                    visual.center(),
                    visual.direction(),
                    visual.shape(),
                )
            {
                pending_player_shapes.insert(visual.id(), visual);
            }
        }
        let mut area_completed = BTreeSet::new();
        let mut player_hit_cone = false;
        let mut player_hit_circle = false;
        for event in tick.combat_events() {
            match event {
                CombatEvent::BossPhaseChanged { phase_name, .. } => phases.push(phase_name.clone()),
                CombatEvent::CastStarted {
                    actor, skill_id, ..
                } if *actor == boss => {
                    if skill_id == "guardian_crush" {
                        boss_cone_casts = boss_cone_casts.saturating_add(1);
                    } else if skill_id == "guardian_quake" {
                        boss_circle_casts = boss_circle_casts.saturating_add(1);
                    }
                }
                CombatEvent::CastCompleted {
                    actor, skill_id, ..
                } if *actor == boss => {
                    if skill_id == "guardian_crush" || skill_id == "guardian_quake" {
                        area_completed.insert(skill_id.clone());
                    }
                }
                CombatEvent::KnockedOut { .. } => knockouts = knockouts.saturating_add(1),
                _ => {}
            }
        }
        for effect in tick.internal_effects() {
            if let InternalEffectEvent::Damage {
                target,
                skill_id: Some(skill_id),
                ..
            } = effect
                && *target == player
            {
                player_hit_cone |= skill_id == "guardian_crush";
                player_hit_circle |= skill_id == "guardian_quake";
            }
        }
        for skill_id in &area_completed {
            let is_cone = skill_id == "guardian_crush";
            let pending = pending_player_shapes
                .iter()
                .find(|(_, visual)| {
                    matches!(
                        (is_cone, visual.shape()),
                        (true, AreaTargetShape::Cone { .. })
                            | (false, AreaTargetShape::Circle { .. })
                    )
                })
                .map(|(id, visual)| (*id, *visual));
            let Some((id, visual)) = pending else {
                continue;
            };
            pending_player_shapes.remove(&id);
            let outside_at_impact = simulation.world().entity(player).is_none_or(|entity| {
                !inside_public_shape(
                    entity.position(),
                    visual.center(),
                    visual.direction(),
                    visual.shape(),
                )
            });
            let player_hit = if is_cone {
                player_hit_cone
            } else {
                player_hit_circle
            };
            if outside_at_impact && !player_hit {
                if is_cone {
                    player_cone_evades = player_cone_evades.saturating_add(1);
                } else {
                    player_circle_evades = player_circle_evades.saturating_add(1);
                }
            }
        }
        for event in simulation.take_field_lifecycle_events() {
            match event {
                FieldLifecycleEvent::Spawned {
                    region_id,
                    actor,
                    monster_id,
                } if region_id == "boss:forest_guardian" && monster_id == "poison_spider" => {
                    summon_ids.insert(actor);
                }
                FieldLifecycleEvent::Despawned {
                    region_id,
                    actor,
                    monster_id,
                } if region_id == "boss:forest_guardian" && monster_id == "poison_spider" => {
                    retired_summons.insert(actor);
                }
                _ => {}
            }
        }
        player_dodging = move_healer_for_public_telegraphs(&mut simulation, content, player)?;
        step_cli_npc_movement(&mut simulation)?;
        ticks = ticks.saturating_add(1);
    }
    if simulation.combat_report().is_none() {
        simulation.request_combat_retreat();
        let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
        simulation
            .advance_autonomous_combat_tick_with_spatial(content, &[], &line_of_sight, &spatial)
            .map_err(|error| error.to_string())?;
    }
    let frozen_ended_at = simulation
        .combat_report()
        .ok_or_else(|| "normal guardian trial did not finalize its report".to_owned())?
        .ended_at_tick();
    let outcome = simulation.combat_report().unwrap().outcome();
    if outcome != CombatOutcome::Victory {
        let boss_vitals = simulation
            .world()
            .entity(boss)
            .map(|entity| (entity.current_hp(), entity.maximum_hp()));
        let party_vitals = party
            .iter()
            .filter_map(|actor| {
                simulation.world().entity(*actor).map(|entity| {
                    (
                        actor.as_u64(),
                        entity.current_hp(),
                        entity.maximum_hp(),
                        entity.mana().current_mp(),
                        entity.mana().maximum_mp(),
                    )
                })
            })
            .collect::<Vec<_>>();
        return Err(format!(
            "normal guardian did not reach Victory: tick={ticks}, boss_hp={boss_vitals:?}, party_hp_mp={party_vitals:?}, healer_cast={:?}",
            simulation
                .combat_status(player)
                .and_then(|status| status.cast().map(|cast| cast.skill_id().to_owned()))
        ));
    }
    if outcome == CombatOutcome::Victory {
        for _ in 0..42 {
            let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
            simulation
                .advance_autonomous_combat_tick_with_spatial(content, &[], &line_of_sight, &spatial)
                .map_err(|error| error.to_string())?;
            step_cli_npc_movement(&mut simulation)?;
            for event in simulation.take_field_lifecycle_events() {
                if let FieldLifecycleEvent::Despawned {
                    region_id,
                    actor,
                    monster_id,
                } = event
                    && region_id == "boss:forest_guardian"
                    && monster_id == "poison_spider"
                {
                    retired_summons.insert(actor);
                }
            }
        }
    }
    let report = simulation
        .combat_report()
        .ok_or_else(|| "normal guardian report disappeared after cleanup ticks".to_owned())?;
    if report.ended_at_tick() != frozen_ended_at || report.outcome() != outcome {
        return Err("normal guardian report changed after the noncombat cleanup window".to_owned());
    }
    let actor_reports = report.actor_reports().collect::<Vec<_>>();
    let player_report = report.actor_report(player);
    let reward = report.reward_summary();
    let player_reward = reward.and_then(|summary| {
        summary
            .recipients()
            .iter()
            .find(|recipient| recipient.actor() == player)
    });
    let growth = simulation
        .progression_character(player)
        .ok_or_else(|| "progression disappeared after normal guardian".to_owned())?;
    let party_hp_deficit = party
        .iter()
        .filter_map(|actor| simulation.world().entity(*actor))
        .map(|entity| u64::from(entity.maximum_hp().saturating_sub(entity.current_hp())))
        .sum();
    let potion_before = 1_u32;
    let potion_after = growth
        .inventory()
        .get("minor_healing_potion")
        .copied()
        .unwrap_or(0);
    Ok(ProgressedBossTrial {
        outcome: report.outcome(),
        ticks,
        phases,
        summons: summon_ids.len(),
        retired_summons: retired_summons.len(),
        boss_cone_casts,
        boss_circle_casts,
        player_cone_evades,
        player_circle_evades,
        player_mana_spent: player_report.map_or(0, |actor| actor.mana_spent()),
        party_hp_deficit,
        healing: actor_reports
            .iter()
            .map(|actor| actor.healing_effective())
            .sum(),
        overheal: actor_reports.iter().map(|actor| actor.overheal()).sum(),
        shield_absorbed: actor_reports
            .iter()
            .map(|actor| actor.shield_absorbed())
            .sum(),
        cleanses: actor_reports
            .iter()
            .map(|actor| actor.cleansed_status_count())
            .sum(),
        knockouts: actor_reports
            .iter()
            .map(|actor| actor.knockouts())
            .sum::<u64>()
            .max(knockouts),
        revives: actor_reports.iter().map(|actor| actor.revives()).sum(),
        reward_recipients: reward.map_or(0, |summary| summary.recipients().len()),
        player_base_xp: player_reward.map_or(0, |recipient| recipient.base_xp()),
        player_job_xp: player_reward.map_or(0, |recipient| recipient.job_xp()),
        player_currency: player_reward.map_or(0, |recipient| recipient.currency()),
        player_base_level: growth.base_level(),
        player_job_level: growth.job_level(),
        wallet: growth.wallet(),
        potions_used: u64::from(potion_before.saturating_sub(potion_after)),
    })
}

fn basic_healer_request(
    simulation: &Simulation,
    content: &ContentPack,
    player: EntityId,
    party: &[EntityId],
    enemies: &[EntityId],
) -> Option<CombatRequest> {
    healer_request(simulation, content, player, party, enemies, false)
}

fn progressed_healer_request(
    simulation: &Simulation,
    content: &ContentPack,
    player: EntityId,
    party: &[EntityId],
    boss: EntityId,
) -> Vec<CombatRequest> {
    let mut enemies = vec![boss];
    enemies.extend(simulation.boss_summon_actors("forest_guardian"));
    healer_request(simulation, content, player, party, &enemies, true)
        .into_iter()
        .collect()
}

fn healer_request(
    simulation: &Simulation,
    content: &ContentPack,
    player: EntityId,
    party: &[EntityId],
    enemies: &[EntityId],
    progressed: bool,
) -> Option<CombatRequest> {
    let status = simulation.combat_status(player)?;
    if status.cast().is_some()
        || status.global_cooldown_remaining_ticks() > 0
        || status.recovery_remaining_ticks() > 0
    {
        return None;
    }
    let view = simulation.perception_view(player).ok()?;
    let progression = simulation.progression_character(player)?;
    let ready = |skill_id: &str| {
        progression.knows_skill(skill_id)
            && content
                .skill(skill_id)
                .and_then(|skill| skill.rank_parameters(1))
                .is_some_and(|rank| status.current_mp() >= rank.mana_cost())
            && status.cooldown_remaining_ticks(skill_id) == 0
    };
    if progressed
        && let Some(target) = party.iter().copied().find(|actor| {
            view.entity(*actor).is_some_and(|entity| {
                entity.is_alive()
                    && entity
                        .statuses()
                        .iter()
                        .any(|status| status.id() == "poison")
            })
        })
        && ready("cleanse")
    {
        return Some(CombatRequest::use_skill(player, target, "cleanse"));
    }
    if progressed
        && let Some(target) = party.iter().copied().find(|actor| {
            view.entity(*actor).is_some_and(|entity| {
                entity.is_alive()
                    && !entity
                        .statuses()
                        .iter()
                        .any(|status| status.id() == "barrier")
            })
        })
        && ready("barrier")
    {
        return Some(CombatRequest::use_skill(player, target, "barrier"));
    }
    let lowest = party
        .iter()
        .filter_map(|actor| {
            view.entity(*actor)
                .map(|entity| (*actor, entity.health(), entity.is_alive()))
        })
        .filter(|(_, _, alive)| *alive)
        .filter_map(|(actor, health, _)| {
            let below_quick_heal_threshold = match health {
                HealthObservation::Qualitative(HealthCondition::Critical) => true,
                HealthObservation::Qualitative(HealthCondition::Wounded) => false,
                HealthObservation::Qualitative(HealthCondition::Healthy) => false,
                HealthObservation::Percentage { rounded_percent } => rounded_percent <= 65,
                HealthObservation::Exact {
                    current_hp,
                    maximum_hp,
                } => u64::from(current_hp) * 100 <= u64::from(maximum_hp.max(1)) * 65,
            };
            below_quick_heal_threshold.then_some((actor, health_rank(health)))
        })
        .min_by_key(|(_, rank)| *rank)
        .map(|(actor, _)| actor);
    if let Some(target) = lowest {
        if ready("quick_heal") {
            return Some(CombatRequest::use_skill(player, target, "quick_heal"));
        }
        if ready("al_heal") {
            return Some(CombatRequest::use_skill_at_rank(
                player, target, "al_heal", 1,
            ));
        }
    }
    if status.current_mp() <= status.maximum_mp() / 4 && ready("meditation") {
        return Some(CombatRequest::use_skill(player, player, "meditation"));
    }
    let target = enemies
        .iter()
        .filter_map(|actor| view.entity(*actor))
        .filter(|entity| entity.is_alive() && entity.faction() == Faction::Enemy)
        .min_by_key(|entity| health_rank(entity.health()))
        .map(|entity| entity.id());
    if let Some(target) = target
        && ready("magic_bolt")
    {
        return Some(CombatRequest::use_skill(player, target, "magic_bolt"));
    }
    None
}

fn health_rank(health: HealthObservation) -> u8 {
    match health {
        HealthObservation::Qualitative(HealthCondition::Critical) => 0,
        HealthObservation::Qualitative(HealthCondition::Wounded) => 30,
        HealthObservation::Qualitative(HealthCondition::Healthy) => 100,
        HealthObservation::Percentage { rounded_percent } => rounded_percent,
        HealthObservation::Exact {
            current_hp,
            maximum_hp,
        } => u8::try_from(u64::from(current_hp) * 100 / u64::from(maximum_hp.max(1)))
            .unwrap_or(u8::MAX),
    }
}

fn cli_adapter_inputs(
    simulation: &Simulation,
    content: &ContentPack,
) -> (LineOfSightResults, NpcSpatialSnapshot) {
    let queries = simulation.npc_spatial_queries(content);
    let mut line_of_sight = LineOfSightResults::new();
    let mut spatial = NpcSpatialSnapshot::new();
    let actors = simulation
        .world()
        .entities()
        .into_iter()
        .map(|entity| entity.id())
        .collect::<Vec<_>>();
    for source in &actors {
        for target in &actors {
            if source != target {
                line_of_sight.clear(*source, *target);
            }
        }
    }
    for query in queries {
        if !query.candidates().is_empty()
            && let Some(actor) = simulation.world().entity(query.actor())
        {
            let position = actor.position();
            spatial.set_candidates(
                query.actor(),
                query.target(),
                query
                    .candidates()
                    .iter()
                    .copied()
                    .map(|candidate| {
                        NpcSpatialCandidate::new(
                            candidate,
                            true,
                            position.distance_to(candidate),
                            LineOfSight::Clear,
                        )
                    })
                    .collect(),
            );
        }
    }
    (line_of_sight, spatial)
}

fn step_cli_npc_movement(simulation: &mut Simulation) -> Result<(), String> {
    step_cli_npc_movement_excluding(simulation, &[])
}

fn step_cli_npc_movement_excluding(
    simulation: &mut Simulation,
    excluded: &[EntityId],
) -> Result<(), String> {
    let mut updates = Vec::new();
    for intent in simulation.npc_movement_intents() {
        if excluded.contains(&intent.actor()) {
            continue;
        }
        let Some(destination) = intent.destination() else {
            continue;
        };
        let Some(entity) = simulation.world().entity(intent.actor()) else {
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

fn move_healer_for_public_telegraphs(
    simulation: &mut Simulation,
    content: &ContentPack,
    player: EntityId,
) -> Result<bool, String> {
    let perceived = simulation
        .perceived_telegraphs(player, content)
        .map_err(|error| error.to_string())?;
    let Some(current) = simulation
        .world()
        .entity(player)
        .map(|entity| entity.position())
    else {
        return Ok(false);
    };
    for telegraph in perceived {
        let visual = telegraph.visual();
        if !inside_public_shape(current, visual.center(), visual.direction(), visual.shape()) {
            continue;
        }
        let target = match visual.shape() {
            AreaTargetShape::Circle { radius_m } => {
                let mut dx = current.x() - visual.center().x();
                let mut dz = current.z() - visual.center().z();
                let length = (dx * dx + dz * dz).sqrt();
                if length <= 0.001 {
                    dx = 1.0;
                    dz = 0.0;
                }
                let length = length.max(0.001);
                WorldPosition::try_new(
                    visual.center().x() + dx / length * (f32::from(radius_m) + 1.0),
                    current.y(),
                    visual.center().z() + dz / length * (f32::from(radius_m) + 1.0),
                )
            }
            AreaTargetShape::Cone {
                range_m,
                half_angle_degrees,
            } => {
                let dx = current.x() - visual.center().x();
                let dz = current.z() - visual.center().z();
                let dir_x = visual.direction().x();
                let dir_z = visual.direction().z();
                let along = dx * dir_x + dz * dir_z;
                let side = dx * -dir_z + dz * dir_x;
                let sign = if side < 0.0 { -1.0 } else { 1.0 };
                let edge = along * f32::from(half_angle_degrees).to_radians().tan() + 1.0;
                let target_side = sign * side.abs().max(edge);
                WorldPosition::try_new(
                    visual.center().x() + dir_x * along + -dir_z * target_side,
                    current.y(),
                    visual.center().z() + dir_z * along + dir_x * target_side,
                )
                .or_else(|_| {
                    let radial = f32::from(range_m) + 1.0;
                    WorldPosition::try_new(
                        visual.center().x() + dir_x * radial,
                        current.y(),
                        visual.center().z() + dir_z * radial,
                    )
                })
            }
        }
        .map_err(|error| error.to_string())?;
        let distance = current.distance_to(target);
        let ratio = (0.22 / distance.max(0.001)).min(1.0) as f32;
        let next = WorldPosition::try_new(
            current.x() + (target.x() - current.x()) * ratio,
            current.y() + (target.y() - current.y()) * ratio,
            current.z() + (target.z() - current.z()) * ratio,
        )
        .map_err(|error| error.to_string())?;
        simulation
            .commit_space_positions(&[(player, next)])
            .map_err(|error| error.to_string())?;
        return Ok(true);
    }
    Ok(false)
}

fn inside_public_shape(
    point: WorldPosition,
    center: WorldPosition,
    direction: WorldPosition,
    shape: AreaTargetShape,
) -> bool {
    let dx = point.x() - center.x();
    let dz = point.z() - center.z();
    let distance = (dx * dx + dz * dz).sqrt();
    match shape {
        AreaTargetShape::Circle { radius_m } => distance <= f32::from(radius_m),
        AreaTargetShape::Cone {
            range_m,
            half_angle_degrees,
        } => {
            if distance <= 0.001 {
                return true;
            }
            if distance > f32::from(range_m) {
                return false;
            }
            let dir_length = (direction.x() * direction.x() + direction.z() * direction.z())
                .sqrt()
                .max(0.001);
            let dot =
                (dx * direction.x() + dz * direction.z()) / (distance.max(0.001) * dir_length);
            dot >= f32::from(half_angle_degrees).to_radians().cos()
        }
    }
}

fn run_field_cycle(content: &ContentPack) -> Result<FieldRun, String> {
    run_field_cycle_with_balance_path(content, false)
}

fn run_field_cycle_with_balance_path(
    content: &ContentPack,
    balance_path: bool,
) -> Result<FieldRun, String> {
    let near_spawn =
        WorldPosition::try_new(-26.0, 0.0, -24.0).map_err(|error| error.to_string())?;
    let (mut simulation, party, assignments) = create_party(content, near_spawn)?;
    let player = party[0];
    let initial_growth = simulation
        .progression_character(player)
        .ok_or_else(|| "fresh-start player progression record is missing".to_owned())?;
    if simulation.practice_access()
        || initial_growth.base_level() != 1
        || initial_growth.job_level() != 1
        || initial_growth.learned_skills().len() != 5
        || !initial_growth.inventory().is_empty()
        || initial_growth.equipment_instances().next().is_some()
        || simulation.observation_tier(player, PerceptionAxis::Hp) != Ok(ObservationTier::None)
    {
        return Err("balance field did not start from the normal fresh healer state".to_owned());
    }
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

    let tank = party[1];
    let first = fight_field_enemy(
        content,
        &mut simulation,
        &party,
        FieldFightPlan {
            enemy: slimes[0],
            enemy_skill: Some(("slime_slam", tank)),
            open_with_heal: false,
            followup_player_skill: None,
            opening_player_skill: None,
            player_skill_after_opening: Some(("quick_heal", tank)),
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
            open_with_heal: false,
            followup_player_skill: Some("magic_bolt"),
            opening_player_skill: None,
            player_skill_after_opening: Some(("quick_heal", player)),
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
    if growth.base_level() != 4 || growth.job_level() != 2 || growth.unspent_stat_points() != 57 {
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
            player_skill_after_opening: None,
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
                player_skill_after_opening: None,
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
            player_skill_after_opening: None,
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
            "healing_staff did not add INT-derived maximum MP while preserving current MP"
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
            player_skill_after_opening: None,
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
                player_skill_after_opening: None,
                player_item: None,
                allied_strikes: true,
            },
        )?;
        ensure_field_victory(&result, "forest caster")?;
        late_field_reports.push(result.summary);
    }
    let initial_wave_ticks = simulation.tick();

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
    if balance_path {
        simulation
            .learn_skill_node(content, player, "statuses_basic")
            .map_err(|error| {
                format!("earned Job points could not learn statuses_basic: {error}")
            })?;
        simulation
            .learn_skill_node(content, player, "telegraph_basic")
            .map_err(|error| {
                format!("earned Job points could not learn telegraph_basic: {error}")
            })?;
    } else {
        simulation
            .learn_skill_node(content, player, "hp_basic")
            .map_err(|error| format!("earned Job points could not learn hp_basic: {error}"))?;
        simulation
            .learn_skill_node(content, player, "hp_precise")
            .map_err(|error| format!("earned Job points could not learn hp_precise: {error}"))?;
    }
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

    let (rest_hp_before, restored_hp, rest_mp_before, restored_mp) = if balance_path {
        let entity = simulation
            .world()
            .entity(player)
            .ok_or_else(|| "player disappeared before Rest".to_owned())?;
        let hp_before = entity.current_hp();
        let mp_before = entity.mana().current_mp();
        simulation
            .set_party_order(content, PartyOrder::Rest)
            .map_err(|error| error.to_string())?;
        for _ in 0..200 {
            simulation
                .advance_combat_tick(content, &[], &LineOfSightResults::new())
                .map_err(|error| error.to_string())?;
        }
        let entity = simulation.world().entity(player).unwrap();
        let hp_after = entity.current_hp();
        let mp_after = entity.mana().current_mp();
        simulation
            .set_party_order(content, PartyOrder::Follow)
            .map_err(|error| error.to_string())?;
        simulation
            .set_party_hunting_mode(PartyHuntingMode::Camp)
            .map_err(|error| error.to_string())?;
        simulation
            .set_autonomous_hunting_enabled(true)
            .map_err(|error| error.to_string())?;
        if !simulation.autonomous_hunting_enabled()
            || simulation.autonomous_hunting_state() != AutonomousHuntingState::Search
        {
            return Err("normal autonomous hunting did not enter Search after enable".to_owned());
        }
        simulation
            .set_autonomous_hunting_enabled(false)
            .map_err(|error| error.to_string())?;
        let current = simulation.world().entity(player).unwrap().position();
        let moved = WorldPosition::try_new(current.x() + 1.0, current.y(), current.z())
            .map_err(|error| error.to_string())?;
        simulation
            .commit_space_positions(&[(player, moved)])
            .map_err(|error| error.to_string())?;
        simulation
            .commit_space_positions(&[(player, current)])
            .map_err(|error| error.to_string())?;
        (hp_before, hp_after, mp_before, mp_after)
    } else {
        let entity = simulation.world().entity(player).unwrap();
        (
            entity.current_hp(),
            entity.current_hp(),
            entity.mana().current_mp(),
            entity.mana().current_mp(),
        )
    };

    let save_roundtrip = verify_save_roundtrip(content, &simulation, &party)?;

    let tank_base_xp = simulation
        .progression_character(tank)
        .ok_or_else(|| "Tank progression record is missing".to_owned())?
        .base_xp();
    let growth = simulation.progression_character(player).unwrap();
    let progression_snapshot = simulation
        .save_json(content, "forest")
        .map_err(|error| format!("normal progression snapshot could not be saved: {error}"))?;
    let autonomous_hunt = if balance_path {
        Some(run_normal_autonomous_hunt(
            content,
            &progression_snapshot,
            &party,
        )?)
    } else {
        None
    };

    Ok(FieldRun {
        initial_wave_ticks,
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
        party,
        progression_snapshot,
        rest_mp_before,
        restored_mp,
        rest_hp_before,
        restored_hp,
        autonomous_hunt,
    })
}

fn run_normal_autonomous_hunt(
    content: &ContentPack,
    snapshot: &str,
    party: &[EntityId],
) -> Result<AutonomousHuntProbe, String> {
    let mut simulation = Simulation::from_save_json(content, "forest", snapshot)
        .map_err(|error| format!("normal autonomous hunt snapshot did not load: {error}"))?;
    let player = *party
        .first()
        .ok_or_else(|| "normal autonomous hunt has no player".to_owned())?;
    if simulation.practice_access() {
        return Err("normal autonomous hunt enabled practice access".to_owned());
    }

    simulation
        .set_party_order(content, PartyOrder::Follow)
        .map_err(|error| error.to_string())?;
    simulation
        .set_party_hunting_mode(PartyHuntingMode::Camp)
        .map_err(|error| error.to_string())?;
    simulation
        .set_autonomous_hunting_enabled(true)
        .map_err(|error| error.to_string())?;
    if simulation.autonomous_hunting_state() != AutonomousHuntingState::Search {
        return Err("normal Camp hunt did not enter Search".to_owned());
    }
    simulation
        .set_autonomous_hunting_enabled(false)
        .map_err(|error| error.to_string())?;
    simulation
        .set_party_order(content, PartyOrder::Rest)
        .map_err(|error| error.to_string())?;
    let camp_position = simulation.world().entity(player).unwrap().position();
    let formation = [(0.0, 0.0), (-2.0, 0.0), (-1.0, 2.0), (1.0, 2.0)];
    let updates = party
        .iter()
        .zip(formation)
        .map(|(actor, (offset_x, offset_z))| {
            WorldPosition::try_new(
                camp_position.x() + offset_x,
                camp_position.y(),
                camp_position.z() + offset_z,
            )
            .map(|position| (*actor, position))
            .map_err(|error| error.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    simulation
        .commit_space_positions(&updates)
        .map_err(|error| error.to_string())?;

    let destination =
        WorldPosition::try_new(-26.0, 0.0, -24.0).map_err(|error| error.to_string())?;
    for _ in 0..256 {
        let current = simulation
            .world()
            .entity(player)
            .ok_or_else(|| "player disappeared during field movement".to_owned())?
            .position();
        let dx = destination.x() - current.x();
        let dz = destination.z() - current.z();
        let distance = (dx * dx + dz * dz).sqrt();
        if distance <= 0.22 {
            break;
        }
        let ratio = 0.22 / distance;
        let updates = party
            .iter()
            .filter_map(|actor| {
                let entity = simulation.world().entity(*actor)?;
                let position = entity.position();
                Some((
                    *actor,
                    WorldPosition::try_new(
                        position.x() + dx * ratio,
                        position.y(),
                        position.z() + dz * ratio,
                    )
                    .ok()?,
                ))
            })
            .collect::<Vec<_>>();
        simulation
            .commit_space_positions(&updates)
            .map_err(|error| error.to_string())?;
        simulation
            .advance_combat_tick(content, &[], &LineOfSightResults::new())
            .map_err(|error| error.to_string())?;
    }
    simulation
        .set_party_order(content, PartyOrder::Follow)
        .map_err(|error| error.to_string())?;
    simulation
        .set_party_hunting_mode(PartyHuntingMode::MoveWithPlayer)
        .map_err(|error| error.to_string())?;
    simulation
        .set_party_hunting_mode(PartyHuntingMode::Camp)
        .map_err(|error| error.to_string())?;
    simulation
        .set_autonomous_hunting_enabled(true)
        .map_err(|error| error.to_string())?;
    let previous_report_tick = simulation
        .combat_report()
        .map_or(0, |report| report.ended_at_tick());
    let mut target_seen = None;
    for tick in 1..=1_500_u64 {
        let target = simulation.autonomous_hunting_target();
        target_seen = target_seen.or(target);
        let requests = target
            .and_then(|enemy| healer_request(&simulation, content, player, party, &[enemy], true))
            .into_iter()
            .collect::<Vec<_>>();
        let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
        simulation
            .advance_autonomous_combat_tick_with_spatial(
                content,
                &requests,
                &line_of_sight,
                &spatial,
            )
            .map_err(|error| error.to_string())?;
        step_cli_npc_movement(&mut simulation)?;
        let Some(report) = simulation
            .combat_report()
            .filter(|report| report.ended_at_tick() > previous_report_tick)
        else {
            continue;
        };
        let outcome = report.outcome();
        let report_end_tick = report.ended_at_tick();
        let granted_reward_recipients = report.reward_summary().map_or(0, |summary| {
            summary
                .recipients()
                .iter()
                .filter(|recipient| recipient.granted())
                .count()
        });
        let target = target_seen
            .ok_or_else(|| "normal autonomous hunt report had no selected target".to_owned())?;
        if outcome != CombatOutcome::Victory && granted_reward_recipients != 0 {
            return Err(format!(
                "normal autonomous hunt {:?} incorrectly granted rewards to {granted_reward_recipients} recipients",
                outcome
            ));
        }
        if outcome != CombatOutcome::Victory {
            let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
            simulation
                .advance_autonomous_combat_tick_with_spatial(content, &[], &line_of_sight, &spatial)
                .map_err(|error| error.to_string())?;
            step_cli_npc_movement(&mut simulation)?;
        }
        let mut returned_after_retreat = false;
        let mut resumed_search = false;
        match outcome {
            CombatOutcome::Victory => {}
            CombatOutcome::Retreat => {
                if simulation.autonomous_hunting_enabled() {
                    return Err("normal autonomous hunt kept running after Retreat".to_owned());
                }
                for _ in 0..200 {
                    let (line_of_sight, spatial) = cli_adapter_inputs(&simulation, content);
                    simulation
                        .advance_autonomous_combat_tick_with_spatial(
                            content,
                            &[],
                            &line_of_sight,
                            &spatial,
                        )
                        .map_err(|error| error.to_string())?;
                    step_cli_npc_movement(&mut simulation)?;
                }
                returned_after_retreat =
                    simulation.autonomous_hunting_state() != AutonomousHuntingState::Return;
                if !returned_after_retreat {
                    return Err(
                        "normal autonomous hunt did not finish its retreat return".to_owned()
                    );
                }
            }
            CombatOutcome::Defeat => {
                if simulation.autonomous_hunting_enabled()
                    || !simulation.can_return_party_to_camp(content)
                {
                    return Err(
                        "defeated normal autonomous hunt did not expose camp recovery".to_owned(),
                    );
                }
                simulation.return_party_to_camp(content).map_err(|error| {
                    format!("defeated normal hunt camp recovery failed: {error}")
                })?;
                returned_after_retreat = true;
            }
            CombatOutcome::Interrupted => {
                return Err("normal autonomous hunt was unexpectedly interrupted".to_owned());
            }
        }
        if outcome != CombatOutcome::Victory {
            for _ in 0..200 {
                simulation
                    .advance_combat_tick(content, &[], &LineOfSightResults::new())
                    .map_err(|error| error.to_string())?;
            }
            if simulation.combat_report().is_none_or(|report| {
                report.ended_at_tick() != report_end_tick || report.outcome() != outcome
            }) {
                return Err("normal hunt recovery changed its frozen combat report".to_owned());
            }
            simulation
                .set_party_order(content, PartyOrder::Follow)
                .map_err(|error| error.to_string())?;
            simulation
                .set_party_hunting_mode(PartyHuntingMode::Camp)
                .map_err(|error| error.to_string())?;
            simulation
                .set_autonomous_hunting_enabled(true)
                .map_err(|error| error.to_string())?;
            resumed_search =
                simulation.autonomous_hunting_state() == AutonomousHuntingState::Search;
            if !resumed_search {
                return Err(format!(
                    "normal hunt did not resume Search after recovery: {:?}",
                    simulation.autonomous_hunting_state()
                ));
            }
        }
        return Ok(AutonomousHuntProbe {
            outcome,
            ticks: tick,
            target: target.as_u64(),
            granted_reward_recipients,
            returned_after_retreat,
            resumed_search,
        });
    }
    Err(format!(
        "normal autonomous hunt did not finish within 1500 ticks: state={:?}, target={:?}, reason={}",
        simulation.autonomous_hunting_state(),
        simulation.autonomous_hunting_target(),
        simulation.autonomous_hunting_reason()
    ))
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
            player_skill_after_opening: None,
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
    player_skill_after_opening: Option<(&'a str, EntityId)>,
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
        player_skill_after_opening,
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
        } else if tick == 1
            && let Some((skill, target)) = player_skill_after_opening
        {
            requests.push(CombatRequest::use_skill(player, target, skill));
        } else if open_with_heal && tick < 20 {
            requests.push(CombatRequest::use_skill_at_rank(
                player, party[1], "al_heal", 1,
            ));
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
    use super::{run_balance_scenario, run_scenario};

    #[test]
    fn progression_scenario_covers_skill_learning_inventory_and_shop() {
        let output = run_scenario().unwrap();

        assert!(output.contains("skill learning: barrier used in the next ordinary fight"));
        assert!(output.contains("perception: hp none→basic→precise"));
        assert!(output.contains("shop: healing_staff equipped"));
        assert!(output.contains("consumable: minor_healing_potion restored HP in combat"));
    }

    #[test]
    fn balance_scenario_uses_normal_progression_to_reach_guardian() {
        let output = run_balance_scenario().unwrap();

        assert!(output.contains("practice_access=false"));
        assert!(output.contains("fresh field comparison"));
        assert!(output.contains("normal autonomous hunt: Retreat"));
        assert!(output.contains("retreat_return=true, rest_and_search_resume=true"));
        assert!(output.contains("progressed-support comparison: poison_spider x1"));
        assert!(output.contains("normal progression guardian: Victory"));
        assert!(output.contains("party HP deficit at end/healer MP spent=241/198"));
        assert!(output.contains("same fixture replay: PASS"));
    }
}
