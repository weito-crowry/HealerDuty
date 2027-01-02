use std::collections::{BTreeMap, BTreeSet};

use healer_duty_core::{
    AreaTargetShape, BehaviorContext, BehaviorMovementCandidate, BehaviorSecondaryCondition,
    EntityId, Faction, GrowthContext, HealthCondition, HealthObservation, LineOfSight,
    ObservationTier, PartyContext, PartyOrder, PerceivedEntity, PerceptionAxis,
    PlayerBehaviorContext, RoutineCandidateId, SkillEffectScope, TargetRule,
};
use serde_json::{Value, json};

pub(crate) const MAX_CONTEXT_BYTES: usize = 64 * 1024;
pub(crate) const MAX_CONTEXT_ENTITIES: usize = 96;
pub(crate) const MAX_CONTEXT_SKILLS: usize = 64;
pub(crate) const MAX_CONTEXT_CANDIDATES: usize = 96;

pub(crate) struct ProjectedContext {
    pub value: Value,
    pub candidates: BTreeMap<String, RoutineCandidateId>,
}

pub(crate) fn behavior(context: &BehaviorContext<'_>) -> Result<ProjectedContext, String> {
    if context.perception().entities().len() > MAX_CONTEXT_ENTITIES
        || context.skills().len() > MAX_CONTEXT_SKILLS
    {
        return Err("behavior context exceeds entity or skill limits".to_owned());
    }
    let entities = context
        .perception()
        .entities()
        .iter()
        .map(project_entity)
        .collect::<Vec<_>>();
    let session_targets = context
        .session_targets()
        .iter()
        .map(|target| target.as_u64().to_string())
        .collect::<Vec<_>>();
    let skills = context
        .skills()
        .iter()
        .map(|skill| {
            json!({
                "id": skill.id(),
                "display_name": skill.display_name(),
                "description": skill.description(),
                "activation_kind": match skill.activation() {
                    healer_duty_core::SkillActivationKind::Active => "active",
                    healer_duty_core::SkillActivationKind::Passive => "passive"
                },
                "execution_state": skill.execution_state().key(),
                "effect_scope": skill_effect_scope(skill.effect_scope()),
                "effect_ids": skill.effect_ids(),
                "target": target_rule(skill.target()),
                "attack_range_class": attack_range_class(skill.attack_range_class()),
                "ground_unit": skill.ground_unit().map(|ground| json!({
                    "layout": ground.layout(),
                    "duration_ticks": ground.duration_ticks(),
                    "no_damage": ground.no_damage(),
                    "no_enemy": ground.no_enemy(),
                    "no_reiteration": ground.no_reiteration(),
                    "ranged_single_unit": ground.ranged_single_unit()
                })),
                "world_transfer": world_transfer(skill.world_transfer()),
                "crafting_effect": crafting_effect(skill.crafting_effect()),
                "range_m": skill.range_m(),
                "requires_line_of_sight": skill.requires_line_of_sight(),
                "mana_cost": skill.mana_cost(),
                "cast_ticks": skill.cast_ticks(),
                "cooldown_ticks": skill.cooldown_ticks(),
                "gcd_ticks": skill.gcd_ticks(),
                "recovery_ticks": skill.recovery_ticks(),
                "cooldown_remaining_ticks": skill.cooldown_remaining_ticks(),
                "ready": skill.ready(),
                "learned_rank": skill.learned_rank(),
                "selected_rank": skill.selected_rank(),
                "max_rank": skill.rank_parameters().last().map_or(1, |rank| rank.rank()),
                "rank_parameters": skill.rank_parameters().iter().map(|rank| json!({
                    "rank": rank.rank(),
                    "display_name": rank.display_name(),
                    "execution_state": rank.execution_state().key(),
                    "effect_ids": rank.effect_ids(),
                    "mana_cost": rank.mana_cost(),
                    "cast_ticks": rank.cast_ticks(),
                    "cooldown_ticks": rank.cooldown_ticks(),
                    "gcd_ticks": rank.gcd_ticks(),
                    "recovery_ticks": rank.recovery_ticks(),
                    "range_m": rank.range_m(),
                    "effect": {
                        "power_basis_points": rank.effect().power_basis_points(),
                        "flat_amount": rank.effect().flat_amount(),
                        "duration_ticks": rank.effect().duration_ticks()
                    }
                })).collect::<Vec<_>>()
            })
        })
        .collect::<Vec<_>>();
    let spatial_targets = context
        .spatial_targets()
        .iter()
        .map(|target| {
            let position = target.position();
            let facing = target
                .facing()
                .map(|facing| json!({"x": facing.x(), "y": facing.y(), "z": facing.z()}));
            json!({
                "id": target.id().as_u64().to_string(),
                "position": {"x": position.x(), "y": position.y(), "z": position.z()},
                "distance_m": finite(target.distance_m()),
                "line_of_sight": match target.line_of_sight() {
                    LineOfSight::Clear => "clear",
                    LineOfSight::Blocked => "blocked",
                    LineOfSight::NotQueried => "not_queried"
                },
                "facing": facing
            })
        })
        .collect::<Vec<_>>();
    let character = context.character_identity().map(|identity| {
        json!({
            "campaign_id": identity.campaign_id().as_str(),
            "character_id": identity.character_id().as_u64().to_string(),
            "class_id": identity.class_id(),
            "personality_profile_id": identity.personality_profile_id()
        })
    });
    let npc_policy = json!({
        "tank_target_id": context.tank_target().map(|id| id.as_u64().to_string()),
        "enemy_focus_actor": context.enemy_focus_actor(),
        "opening_taunt_pending": context.opening_taunt_pending(),
        "taunt_required": context.taunt_required(),
        "defense_status_active": context.defense_status_active()
    });
    let role_positioning = context.role_positioning().map(|positioning| {
        json!({
            "minimum_range_m": positioning.minimum_range_m(),
            "preferred_range_m": positioning.preferred_range_m(),
            "maximum_range_m": positioning.maximum_range_m()
        })
    });
    let role_skills = context.role_skills().map(|skills| {
        json!({
            "attack_skill_id": skills.attack_skill_id(),
            "taunt_skill_id": skills.taunt_skill_id(),
            "defense_skill_id": skills.defense_skill_id(),
            "mana_restore_skill_id": skills.mana_restore_skill_id(),
            "fade_skill_id": skills.fade_skill_id(),
            "area_skill_id": skills.area_skill_id(),
            "defense_status_id": skills.defense_status_id()
        })
    });
    let monster_loadout = context.monster_loadout().map(|loadout| {
        let secondary_condition = loadout
            .secondary_condition()
            .map(|condition| match condition {
                BehaviorSecondaryCondition::Always => json!({"kind":"always"}),
                BehaviorSecondaryCondition::TargetMissingStatus { status_id } => {
                    json!({"kind":"target_missing_status", "status_id":status_id})
                }
                BehaviorSecondaryCondition::SelfManaBelowAttackCost => {
                    json!({"kind":"self_mana_below_attack_cost"})
                }
            });
        json!({
            "primary_skill_id": loadout.primary_skill_id(),
            "secondary_skill_id": loadout.secondary_skill_id(),
            "secondary_priority": loadout.secondary_priority(),
            "secondary_condition": secondary_condition,
            "minimum_range_m": loadout.minimum_range_m(),
            "preferred_range_m": loadout.preferred_range_m(),
            "maximum_range_m": loadout.maximum_range_m()
        })
    });
    let candidate_targets = behavior_candidate_targets(context);
    let mut candidates = BTreeMap::new();
    let mut candidate_json = Vec::new();
    for target in &candidate_targets {
        let Some(target_view) = context.perception().entity(*target) else {
            continue;
        };
        if !target_view.is_alive() {
            continue;
        }
        let Some(target_candidates) = context.movement_candidates(*target) else {
            continue;
        };
        for candidate in target_candidates {
            if candidates.len() >= MAX_CONTEXT_CANDIDATES {
                return Err("behavior movement candidate limit exceeded".to_owned());
            }
            let token = format!(
                "b:{}:{}:{}:{}",
                context.actor().as_u64(),
                context.tick(),
                target.as_u64(),
                candidates.len()
            );
            candidates.insert(token.clone(), candidate.id());
            candidate_json.push(project_behavior_candidate(candidate, target, &token));
        }
    }
    let candidate_queries = candidate_targets
        .iter()
        .map(|target| {
            json!({
                "target_id": target.as_u64().to_string(),
                "provided": context.movement_candidates(*target).is_some()
            })
        })
        .collect::<Vec<_>>();
    let telegraphs = context
        .telegraphs()
        .iter()
        .map(|warning| {
            let visual = warning.visual();
            let position = visual.center();
            let direction = visual.direction();
            let shape = match visual.shape() {
                AreaTargetShape::Cone {
                    range_m,
                    half_angle_degrees,
                } => json!({
                    "kind": "cone",
                    "range_m": range_m,
                    "half_angle_degrees": half_angle_degrees
                }),
                AreaTargetShape::Circle { radius_m } => json!({
                    "kind": "circle",
                    "radius_m": radius_m
                }),
            };
            json!({
                "caster_id": warning.caster().as_u64().to_string(),
                "center": {"x": position.x(), "y": position.y(), "z": position.z()},
                "direction": {"x": direction.x(), "y": direction.y(), "z": direction.z()},
                "shape": shape,
                "first_observed_tick": warning.first_observed_tick(),
                "reaction_delay_ticks": warning.reaction_delay_ticks(),
                "reaction_ticks_remaining": warning.reaction_ticks_remaining(),
                "reaction_ready": warning.reaction_ready(),
                "evade_requested": warning.evade_requested(),
                "escaped": warning.escaped(),
                "endangers_self": warning.endangers_self()
            })
        })
        .collect::<Vec<_>>();
    let perception = context.perception();
    let settings = perception.settings();
    let order = context.party_order();
    let order_target = order.target().map(|id| id.as_u64().to_string());
    let cast = context.combat_status().cast().map(|cast| {
        json!({
            "skill_id": cast.skill_id(),
            "skill_rank": cast.skill_rank(),
            "target_id": cast.target().as_u64().to_string(),
            "started_at_tick": cast.started_at_tick(),
            "completes_at_tick": cast.completes_at_tick()
        })
    });
    let value = json!({
        "api_version": 1,
        "actor_id": context.actor().as_u64().to_string(),
        "tick": context.tick(),
        "monster_definition_id": context.monster_definition_id(),
        "character": character,
        "npc_policy": npc_policy,
        "role_positioning": role_positioning,
        "role_skills": role_skills,
        "follow_target_id": context.follow_target().map(|id| id.as_u64().to_string()),
        "threat_target_id": context.threat_target().map(|id| id.as_u64().to_string()),
        "spatial_targets": spatial_targets,
        "monster_loadout": monster_loadout,
        "role": match context.role() { healer_duty_core::NpcRole::Tank => "tank", healer_duty_core::NpcRole::Melee => "melee", healer_duty_core::NpcRole::Mage => "mage", healer_duty_core::NpcRole::Enemy => "enemy" },
        "party_order": order.as_str(),
        "party_order_target_id": order_target,
        "session_targets": session_targets,
        "self": {
            "id": context.actor().as_u64().to_string(),
            "combat_status": {
                "current_mp": context.combat_status().current_mp(),
                "maximum_mp": context.combat_status().maximum_mp(),
                "cast": cast,
                "global_cooldown_remaining_ticks": context.combat_status().global_cooldown_remaining_ticks(),
                "recovery_remaining_ticks": context.combat_status().recovery_remaining_ticks(),
                "cooldowns": context.combat_status().cooldowns()
            },
            "statuses": perception.self_statuses().iter().map(project_status_observation).collect::<Vec<_>>()
        },
        "personality": {
            "id": context.personality().id(),
            "mastery": context.personality().mastery(),
            "reaction_speed": context.personality().reaction_speed(),
            "aggression": context.personality().aggression(),
            "caution": context.personality().caution(),
            "coordination": context.personality().coordination(),
            "resource_management": context.personality().resource_management(),
            "threat_management": context.personality().threat_management()
        },
        "perception": {
            "observer_id": perception.observer().as_u64().to_string(),
            "sense_level": match perception.sense_level() { healer_duty_core::SenseLevel::Untrained => "untrained", healer_duty_core::SenseLevel::LifeSense => "life_sense", healer_duty_core::SenseLevel::Precise => "precise" },
            "mana_tier": observation_tier(settings.tier(PerceptionAxis::Mana)),
            "statuses_tier": observation_tier(settings.tier(PerceptionAxis::Statuses)),
            "threat_tier": observation_tier(settings.tier(PerceptionAxis::Threat)),
            "telegraph_tier": observation_tier(settings.tier(PerceptionAxis::Telegraph))
        },
        "entities": entities,
        "skills": skills,
        "telegraphs": telegraphs,
        "movement_candidates": candidate_json,
        "movement_candidate_queries": candidate_queries
    });
    ensure_context_size(&value)?;
    Ok(ProjectedContext { value, candidates })
}

pub(crate) fn player_behavior(
    context: &PlayerBehaviorContext<'_>,
) -> Result<ProjectedContext, String> {
    if context.perception().entities().len() > MAX_CONTEXT_ENTITIES
        || context.skills().len() > MAX_CONTEXT_SKILLS
    {
        return Err("player behavior context exceeds entity or skill limits".to_owned());
    }
    let skills = context
        .skills()
        .iter()
        .map(|skill| {
            json!({
                "id": skill.id(),
                "display_name": skill.display_name(),
                "description": skill.description(),
                "activation_kind": match skill.activation() {
                    healer_duty_core::SkillActivationKind::Active => "active",
                    healer_duty_core::SkillActivationKind::Passive => "passive"
                },
                "execution_state": skill.execution_state().key(),
                "effect_scope": skill_effect_scope(skill.effect_scope()),
                "effect_ids": skill.effect_ids(),
                "target": target_rule(skill.target()),
                "attack_range_class": attack_range_class(skill.attack_range_class()),
                "ground_unit": skill.ground_unit().map(|ground| json!({
                    "layout": ground.layout(),
                    "duration_ticks": ground.duration_ticks(),
                    "no_damage": ground.no_damage(),
                    "no_enemy": ground.no_enemy(),
                    "no_reiteration": ground.no_reiteration(),
                    "no_overlap": ground.no_overlap(),
                    "no_foot_set": ground.no_foot_set(),
                    "active_instance_limit": ground.active_instance_limit(),
                    "ranged_single_unit": ground.ranged_single_unit()
                })),
                "world_transfer": world_transfer(skill.world_transfer()),
                "crafting_effect": crafting_effect(skill.crafting_effect()),
                "range_m": skill.range_m(),
                "requires_line_of_sight": skill.requires_line_of_sight(),
                "mana_cost": skill.mana_cost(),
                "cast_ticks": skill.cast_ticks(),
                "cooldown_ticks": skill.cooldown_ticks(),
                "gcd_ticks": skill.gcd_ticks(),
                "recovery_ticks": skill.recovery_ticks(),
                "cooldown_remaining_ticks": skill.cooldown_remaining_ticks(),
                "ready": skill.ready(),
                "learned_rank": skill.learned_rank(),
                "selected_rank": skill.selected_rank(),
                "max_rank": skill.rank_parameters().last().map_or(1, |rank| rank.rank()),
                "rank_parameters": skill.rank_parameters().iter().map(|rank| json!({
                    "rank": rank.rank(),
                    "display_name": rank.display_name(),
                    "execution_state": rank.execution_state().key(),
                    "effect_ids": rank.effect_ids(),
                    "mana_cost": rank.mana_cost(),
                    "cast_ticks": rank.cast_ticks(),
                    "cooldown_ticks": rank.cooldown_ticks(),
                    "gcd_ticks": rank.gcd_ticks(),
                    "recovery_ticks": rank.recovery_ticks(),
                    "range_m": rank.range_m(),
                    "effect": {
                        "power_basis_points": rank.effect().power_basis_points(),
                        "flat_amount": rank.effect().flat_amount(),
                        "duration_ticks": rank.effect().duration_ticks()
                    }
                })).collect::<Vec<_>>()
            })
        })
        .collect::<Vec<_>>();
    let perception = context.perception();
    let status = context.combat_status();
    let ground_positions = context
        .ground_positions()
        .iter()
        .map(|query| {
            let position = query.position();
            json!({
                "position": {"x": position.x(), "y": position.y(), "z": position.z()},
                "valid_ground": query.valid_ground(),
                "line_of_sight": match query.line_of_sight() {
                    LineOfSight::Clear => "clear",
                    LineOfSight::Blocked => "blocked",
                    LineOfSight::NotQueried => "not_queried"
                }
            })
        })
        .collect::<Vec<_>>();
    let warp_destinations = context
        .warp_destinations()
        .iter()
        .map(|destination| {
            let choice = match destination.choice() {
                healer_duty_core::WarpPortalDestination::SavePoint => json!({"kind":"save_point"}),
                healer_duty_core::WarpPortalDestination::Memo { slot } => {
                    json!({"kind":"memo", "slot":slot})
                }
            };
            json!({
                "choice": choice,
                "map_id": destination.map_id(),
                "position": {
                    "x": destination.position().x(),
                    "y": destination.position().y(),
                    "z": destination.position().z()
                }
            })
        })
        .collect::<Vec<_>>();
    let cast = status.cast().map(|cast| {
        json!({
            "skill_id": cast.skill_id(),
            "skill_rank": cast.skill_rank(),
            "target_id": cast.target().as_u64().to_string(),
            "started_at_tick": cast.started_at_tick(),
            "completes_at_tick": cast.completes_at_tick()
        })
    });
    let value = json!({
        "api_version": 1,
        "actor_id": context.actor().as_u64().to_string(),
        "tick": context.tick(),
        "selected_target_id": context.selected_target().map(|id| id.as_u64().to_string()),
        "selected_target_distance_m": context.selected_target_distance_m().map(finite),
        "selected_target_line_of_sight": match context.selected_target_line_of_sight() { LineOfSight::Clear => "clear", LineOfSight::Blocked => "blocked", LineOfSight::NotQueried => "not_queried" },
        "party_target_ids": context.party_targets().iter().map(|id| id.as_u64().to_string()).collect::<Vec<_>>(),
        "hostile_session_target_ids": context.hostile_session_targets().iter().map(|id| id.as_u64().to_string()).collect::<Vec<_>>(),
        "ground_positions": ground_positions,
        "warp_destinations": warp_destinations,
        "self": {
            "id": context.actor().as_u64().to_string(),
            "combat_status": {
                "current_mp": status.current_mp(),
                "maximum_mp": status.maximum_mp(),
                "cast": cast,
                "global_cooldown_remaining_ticks": status.global_cooldown_remaining_ticks(),
                "recovery_remaining_ticks": status.recovery_remaining_ticks(),
                "cooldowns": status.cooldowns()
            },
            "statuses": perception.self_statuses().iter().map(project_status_observation).collect::<Vec<_>>()
        },
        "perception": {
            "observer_id": perception.observer().as_u64().to_string(),
            "sense_level": match perception.sense_level() { healer_duty_core::SenseLevel::Untrained => "untrained", healer_duty_core::SenseLevel::LifeSense => "life_sense", healer_duty_core::SenseLevel::Precise => "precise" },
            "mana_tier": observation_tier(perception.settings().tier(PerceptionAxis::Mana)),
            "statuses_tier": observation_tier(perception.settings().tier(PerceptionAxis::Statuses)),
            "threat_tier": observation_tier(perception.settings().tier(PerceptionAxis::Threat)),
            "telegraph_tier": observation_tier(perception.settings().tier(PerceptionAxis::Telegraph))
        },
        "entities": perception.entities().iter().map(project_entity).collect::<Vec<_>>(),
        "skills": skills
    });
    ensure_context_size(&value)?;
    Ok(ProjectedContext {
        value,
        candidates: BTreeMap::new(),
    })
}

fn behavior_candidate_targets(context: &BehaviorContext<'_>) -> BTreeSet<EntityId> {
    let mut targets = BTreeSet::new();
    if context.monster_definition_id().is_some() {
        targets.extend(context.threat_target());
    } else if let PartyOrder::Attack(target) = context.party_order()
        && is_live_hostile(context, target)
    {
        targets.insert(target);
    } else {
        targets.extend(context.tank_target());
        let mut nearest_hostile = None;
        for target in context.spatial_targets() {
            if !is_live_hostile(context, target.id()) {
                continue;
            }
            if nearest_hostile.is_none_or(|(_, best_distance)| target.distance_m() < best_distance)
            {
                nearest_hostile = Some((target.id(), target.distance_m()));
            }
        }
        targets.extend(nearest_hostile.map(|(target, _)| target));
    }
    targets.extend(context.telegraphs().iter().map(|warning| warning.caster()));
    targets.retain(|target| {
        context
            .perception()
            .entity(*target)
            .is_some_and(|entity| entity.is_alive())
    });
    targets
}

fn is_live_hostile(context: &BehaviorContext<'_>, target: EntityId) -> bool {
    target != context.actor()
        && context.session_targets().contains(&target)
        && context
            .perception()
            .entity(target)
            .is_some_and(|entity| entity.is_alive() && entity.faction() == Faction::Enemy)
}

pub(crate) fn growth(context: &GrowthContext) -> Result<Value, String> {
    let character_identity = context.character_identity().map(|identity| {
        json!({
            "campaign_id": identity.campaign_id().as_str(),
            "character_id": identity.character_id().as_u64().to_string(),
            "class_id": identity.class_id(),
            "personality_profile_id": identity.personality_profile_id()
        })
    });
    let nodes = context
        .nodes()
        .iter()
        .map(|node| {
            let grant = match node.grant() {
                healer_duty_core::SkillTreeGrant::Skill { skill_id, rank } => {
                    json!({"kind": "skill", "skill_id": skill_id, "rank": rank})
                }
                healer_duty_core::SkillTreeGrant::Perception { axis, tier } => {
                    json!({"kind": "perception", "axis": format!("{axis:?}").to_ascii_lowercase(), "tier": format!("{tier:?}").to_ascii_lowercase()})
                }
            };
            json!({
                "id": node.id(),
                "branch_id": node.branch_id(),
                "job_id": format!("{:?}", node.job_id()).to_ascii_lowercase(),
                "domain": match node.domain() {
                    healer_duty_core::SkillTreeNodeDomain::RoSkill => "ro_skill",
                    healer_duty_core::SkillTreeNodeDomain::PerceptionExtension => "perception_extension"
                },
                "display_name": node.display_name(),
                "description": node.description(),
                "grant": grant,
                "point_cost": node.point_cost(),
                "required_job_level": node.required_job_level(),
                "prerequisites": node.prerequisites(),
                "skill_prerequisites": node.skill_prerequisites().iter().map(|prerequisite| json!({
                    "skill_id": prerequisite.skill_id(),
                    "rank": prerequisite.rank()
                })).collect::<Vec<_>>(),
                "skill_rank": node.skill_rank(),
                "max_rank": node.max_rank(),
                "learned": node.learned(),
                "eligible": node.eligible(),
                "blocking_reason": node.blocking_reason().map(|reason| format!("{reason:?}").to_ascii_lowercase())
            })
        })
        .collect::<Vec<_>>();
    let stat_allocations = context
        .stat_allocations()
        .iter()
        .map(|(stat, quote)| {
            (
                stat.key(),
                json!({
                    "next_cost": quote.next_cost,
                    "affordable_count": quote.affordable_costs.len(),
                    "affordable_costs": quote.affordable_costs,
                }),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let skill_point_history = context
        .skill_point_history()
        .iter()
        .map(|(job, history)| {
            (
                format!("{:?}", job).to_ascii_lowercase(),
                json!({"earned": history.earned(), "spent": history.spent()}),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let value = json!({
        "api_version": 1,
        "actor_id": context.actor().as_u64().to_string(),
        "tick": context.tick(),
        "domain": context.domain().as_str(),
        "knocked_out": context.is_knocked_out(),
        "character_identity": character_identity,
        "class_id": context.class_id(),
        "job_id": format!("{:?}", context.job()).to_ascii_lowercase(),
        "role": format!("{:?}", context.role()).to_ascii_lowercase(),
        "base_level": context.base_level(),
        "job_level": context.job_level(),
        "unspent_stat_points": context.unspent_stat_points(),
        "unspent_skill_points": context.unspent_skill_points(),
        "skill_point_history": skill_point_history,
        "base_stats": {
            "str": context.base_stats().strength(),
            "vit": context.base_stats().vitality(),
            "agi": context.base_stats().agility(),
            "int": context.base_stats().intelligence(),
            "dex": context.base_stats().dexterity(),
            "luk": context.base_stats().luck()
        },
        "maximum_base_stat": context.maximum_base_stat(),
        "stat_allocations": stat_allocations,
        "unconnected_combat_stats": context.unconnected_combat_stats().iter().map(|stat| stat.key()).collect::<Vec<_>>(),
        "learned_nodes": context.learned_nodes(),
        "learned_skills": context.learned_skills(),
        "learned_skill_ranks": context.learned_skill_ranks(),
        "selected_skill_ranks": context.selected_skill_ranks(),
        "nodes": nodes,
        "can_apply_now": context.can_apply_now(),
        "skill_tree_available": context.skill_tree_available()
    });
    ensure_context_size(&value)?;
    Ok(value)
}

pub(crate) fn party(context: &PartyContext) -> Result<ProjectedContext, String> {
    if context.candidates().len() > MAX_CONTEXT_CANDIDATES {
        return Err("party target candidate limit exceeded".to_owned());
    }
    let mut candidates = BTreeMap::new();
    let projected = context
        .candidates()
        .iter()
        .enumerate()
        .map(|(index, candidate)| {
            let token = format!(
                "p:{}:{}:{}:{}",
                context.actor().as_u64(),
                context.tick(),
                candidate.target().as_u64(),
                index
            );
            candidates.insert(token.clone(), candidate.id());
            json!({
                "candidate_id": token,
                "target_id": candidate.target().as_u64().to_string(),
                "distance_m": candidate.distance_m(),
                "nearby_danger_count": candidate.nearby_danger_count()
            })
        })
        .collect::<Vec<_>>();
    let recovery = context.recovery();
    let tank = recovery.tank();
    let members = recovery
        .members()
        .iter()
        .map(|member| {
            json!({
                "id": member.actor().as_u64().to_string(),
                "health": member.health().map(project_health_observation)
            })
        })
        .collect::<Vec<_>>();
    let value = json!({
        "api_version": 1,
        "actor_id": context.actor().as_u64().to_string(),
        "tick": context.tick(),
        "state": context.state().as_str(),
        "order": context.order().as_str(),
        "mode": context.mode().as_str(),
        "phase": context.phase().as_str(),
        "recovery": {
            "caution": recovery.caution(),
            "resource_management": recovery.resource_management(),
            "tank": {
                "hp_current": tank.hp_current(),
                "hp_maximum": tank.hp_maximum(),
                "mp_current": tank.mp_current(),
                "mp_maximum": tank.mp_maximum()
            },
            "members": members
        },
        "candidates": projected
    });
    ensure_context_size(&value)?;
    Ok(ProjectedContext { value, candidates })
}

fn project_health_observation(health: healer_duty_core::HealthObservation) -> Value {
    match health {
        healer_duty_core::HealthObservation::Qualitative(condition) => json!({
            "kind": "qualitative",
            "condition": match condition {
                healer_duty_core::HealthCondition::Healthy => "healthy",
                healer_duty_core::HealthCondition::Wounded => "wounded",
                healer_duty_core::HealthCondition::Critical => "critical"
            }
        }),
        healer_duty_core::HealthObservation::Percentage { rounded_percent } => json!({
            "kind": "percentage",
            "rounded_percent": rounded_percent
        }),
        healer_duty_core::HealthObservation::Exact {
            current_hp,
            maximum_hp,
        } => json!({
            "kind": "exact",
            "current_hp": current_hp,
            "maximum_hp": maximum_hp
        }),
    }
}

fn project_entity(entity: &PerceivedEntity) -> Value {
    let health = match entity.health() {
        HealthObservation::Qualitative(condition) => json!({
            "kind": "qualitative",
            "condition": match condition { HealthCondition::Healthy => "healthy", HealthCondition::Wounded => "wounded", HealthCondition::Critical => "critical" }
        }),
        HealthObservation::Percentage { rounded_percent } => json!({
            "kind": "percentage",
            "rounded_percent": rounded_percent
        }),
        HealthObservation::Exact {
            current_hp,
            maximum_hp,
        } => json!({
            "kind": "exact",
            "current_hp": current_hp,
            "maximum_hp": maximum_hp,
            "ratio": if maximum_hp == 0 { 0.0 } else { f64::from(current_hp) / f64::from(maximum_hp) }
        }),
    };
    let mana = entity.mana().map(|observation| {
        json!({
            "kind": "exact",
            "current_mp": observation.current_mp(),
            "maximum_mp": observation.maximum_mp()
        })
    });
    let statuses = entity.statuses().iter().map(|status| {
        json!({
            "id": status.id(),
            "display_name": status.display_name(),
            "description": status.description(),
            "classification": if status.classification().is_harmful() { "harmful" } else { "beneficial" },
            "remaining_ticks": status.remaining_ticks().map(u64_json),
            "stacks": status.stacks(),
            "remaining_shield": status.remaining_shield().map(u64_json)
        })
    }).collect::<Vec<_>>();
    let threat_ranks = entity
        .threat_ranks()
        .iter()
        .map(|rank| {
            json!({
                "rank": rank.rank(),
                "target_id": rank.target().as_u64().to_string(),
                "threat": rank.threat().map(u64_json)
            })
        })
        .collect::<Vec<_>>();
    json!({
        "id": entity.id().as_u64().to_string(),
        "faction": if entity.faction() == healer_duty_core::Faction::Ally { "ally" } else { "enemy" },
        "alive": entity.is_alive(),
        "health": health,
        "mana": mana.or_else(|| entity.mana_percentage().map(|percent| json!({"kind":"percentage", "rounded_percent":percent}))),
        "has_statuses": entity.has_statuses(),
        "statuses": statuses,
        "attention_target_id": entity.attention_target().map(|id| id.as_u64().to_string()),
        "threat_ranks": threat_ranks
    })
}

fn project_status_observation(status: &healer_duty_core::StatusObservation) -> Value {
    json!({
        "id": status.id(),
        "display_name": status.display_name(),
        "description": status.description(),
        "classification": if status.classification().is_harmful() { "harmful" } else { "beneficial" },
        "remaining_ticks": u64_json(status.remaining_ticks()),
        "stacks": status.stacks(),
        "remaining_shield": status.remaining_shield().map(u64_json)
    })
}

fn project_behavior_candidate(
    candidate: &BehaviorMovementCandidate,
    target: &healer_duty_core::EntityId,
    token: &str,
) -> Value {
    json!({
        "candidate_id": token,
        "target_id": target.as_u64().to_string(),
        "reachable": candidate.reachable(),
        "path_distance_m": finite(candidate.path_distance_m()),
        "target_distance_m": finite(candidate.target_distance_m()),
        "line_of_sight": match candidate.line_of_sight() { LineOfSight::Clear => "clear", LineOfSight::Blocked => "blocked", LineOfSight::NotQueried => "not_queried" },
        "safe_from_telegraphs": candidate.safe_from_telegraphs(),
        "evasion_score": finite(candidate.evasion_score())
        ,"role_position_score": candidate.role_position_score().map(finite)
    })
}

fn skill_effect_scope(scope: SkillEffectScope) -> &'static str {
    match scope {
        SkillEffectScope::SingleTarget => "single_target",
        SkillEffectScope::PartyArea => "party_area",
        SkillEffectScope::HostileArea => "hostile_area",
    }
}

fn target_rule(target: TargetRule) -> &'static str {
    match target {
        TargetRule::SelfOnly => "self",
        TargetRule::Friendly => "friendly",
        TargetRule::FriendlyOrUndeadHostile => "friendly_or_undead_hostile",
        TargetRule::FriendlyOrDemonOrUndeadHostile => "friendly_or_demon_or_undead_hostile",
        TargetRule::FriendlyKnockedOut => "friendly_knocked_out",
        TargetRule::Hostile => "hostile",
        TargetRule::GroundPosition => "ground_position",
    }
}

fn world_transfer(transfer: Option<healer_duty_core::SkillWorldTransfer>) -> Value {
    match transfer {
        Some(healer_duty_core::SkillWorldTransfer::Teleport) => json!({
            "kind": "teleport",
            "destination_by_rank": {
                "1": ["random"],
                "2": ["random", "save_point"]
            },
            "request_kind": "teleport_destination"
        }),
        Some(healer_duty_core::SkillWorldTransfer::WarpPortal) => json!({
            "kind": "warp_portal",
            "destination_by_rank": {
                "1": ["save_point"],
                "2": ["save_point", "memo_0"],
                "3": ["save_point", "memo_0", "memo_1"],
                "4": ["save_point", "memo_0", "memo_1", "memo_2"]
            },
            "request_kind": "warp_portal"
        }),
        None => Value::Null,
    }
}

fn crafting_effect(effect: Option<healer_duty_core::SkillCraftingEffect>) -> Value {
    match effect {
        Some(healer_duty_core::SkillCraftingEffect::AquaBenedicta) => json!({
            "kind": "aqua_benedicta",
            "terrain_requirement": "water",
            "ingredient_item_id": "empty_bottle",
            "ingredient_quantity": 1,
            "product_item_id": "holy_water",
            "product_quantity": 1,
            "request_kind": "use_skill"
        }),
        None => Value::Null,
    }
}

fn attack_range_class(class: Option<healer_duty_core::AttackRangeClass>) -> Option<&'static str> {
    match class {
        Some(healer_duty_core::AttackRangeClass::Short) => Some("short"),
        Some(healer_duty_core::AttackRangeClass::Long) => Some("long"),
        None => None,
    }
}

fn observation_tier(tier: ObservationTier) -> &'static str {
    match tier {
        ObservationTier::None => "none",
        ObservationTier::Basic => "basic",
        ObservationTier::Precise => "precise",
    }
}

fn finite(value: f64) -> Value {
    if value.is_finite() {
        json!(value)
    } else {
        Value::Null
    }
}

fn u64_json(value: u64) -> Value {
    if let Ok(value) = i64::try_from(value) {
        json!(value)
    } else {
        json!(value.to_string())
    }
}

fn ensure_context_size(value: &Value) -> Result<(), String> {
    if serde_json::to_vec(value).map_or(true, |bytes| bytes.len() > MAX_CONTEXT_BYTES) {
        Err("projected context exceeds 64 KiB".to_owned())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{crafting_effect, skill_effect_scope, target_rule, world_transfer};
    use healer_duty_core::{SkillCraftingEffect, SkillEffectScope, SkillWorldTransfer, TargetRule};
    use serde_json::json;

    #[test]
    fn lua_projection_names_blessing_hostile_special_target_rule() {
        assert_eq!(
            target_rule(TargetRule::FriendlyOrDemonOrUndeadHostile),
            "friendly_or_demon_or_undead_hostile"
        );
    }

    #[test]
    fn lua_projection_names_party_effect_scope() {
        assert_eq!(
            skill_effect_scope(SkillEffectScope::PartyArea),
            "party_area"
        );
    }

    #[test]
    fn lua_projection_preserves_typed_teleport_destinations_by_rank() {
        let transfer = world_transfer(Some(SkillWorldTransfer::Teleport));
        assert_eq!(transfer["kind"], "teleport");
        assert_eq!(transfer["request_kind"], "teleport_destination");
        assert_eq!(transfer["destination_by_rank"]["1"][0], "random");
        assert_eq!(transfer["destination_by_rank"]["2"][0], "random");
        assert_eq!(transfer["destination_by_rank"]["2"][1], "save_point");
    }

    #[test]
    fn lua_projection_preserves_warp_portal_destination_choices_by_rank() {
        let transfer = world_transfer(Some(SkillWorldTransfer::WarpPortal));
        assert_eq!(transfer["kind"], "warp_portal");
        assert_eq!(transfer["request_kind"], "warp_portal");
        assert_eq!(transfer["destination_by_rank"]["1"], json!(["save_point"]));
        assert_eq!(
            transfer["destination_by_rank"]["2"],
            json!(["save_point", "memo_0"])
        );
        assert_eq!(
            transfer["destination_by_rank"]["4"],
            json!(["save_point", "memo_0", "memo_1", "memo_2"])
        );
    }

    #[test]
    fn lua_projection_preserves_typed_aqua_benedicta_request_and_materials() {
        let effect = crafting_effect(Some(SkillCraftingEffect::AquaBenedicta));
        assert_eq!(effect["kind"], "aqua_benedicta");
        assert_eq!(effect["terrain_requirement"], "water");
        assert_eq!(effect["ingredient_item_id"], "empty_bottle");
        assert_eq!(effect["ingredient_quantity"], 1);
        assert_eq!(effect["product_item_id"], "holy_water");
        assert_eq!(effect["product_quantity"], 1);
        assert_eq!(effect["request_kind"], "use_skill");
    }
}
