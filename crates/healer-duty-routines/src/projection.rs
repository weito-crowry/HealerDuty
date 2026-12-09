use std::collections::BTreeMap;

use healer_duty_core::{
    AreaTargetShape, BehaviorContext, BehaviorMovementCandidate, GrowthContext, HealthCondition,
    HealthObservation, LineOfSight, ObservationTier, PartyContext, PerceivedEntity, PerceptionAxis,
    RoutineCandidateId, TargetRule,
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
                "target": target_rule(skill.target()),
                "range_m": skill.range_m(),
                "requires_line_of_sight": skill.requires_line_of_sight(),
                "mana_cost": skill.mana_cost(),
                "cast_ticks": skill.cast_ticks(),
                "cooldown_ticks": skill.cooldown_ticks(),
                "gcd_ticks": skill.gcd_ticks(),
                "recovery_ticks": skill.recovery_ticks()
            })
        })
        .collect::<Vec<_>>();
    let mut candidates = BTreeMap::new();
    let mut candidate_json = Vec::new();
    for target in context.session_targets() {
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
                "escaped": warning.escaped()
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
            "target_id": cast.target().as_u64().to_string(),
            "started_at_tick": cast.started_at_tick(),
            "completes_at_tick": cast.completes_at_tick()
        })
    });
    let value = json!({
        "api_version": 1,
        "actor_id": context.actor().as_u64().to_string(),
        "tick": context.tick(),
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
        "movement_candidates": candidate_json
    });
    ensure_context_size(&value)?;
    Ok(ProjectedContext { value, candidates })
}

pub(crate) fn growth(context: &GrowthContext) -> Result<Value, String> {
    let nodes = context
        .nodes()
        .iter()
        .map(|node| {
            let grant = match node.grant() {
                healer_duty_core::SkillTreeGrant::Skill { skill_id } => {
                    json!({"kind": "skill", "skill_id": skill_id})
                }
                healer_duty_core::SkillTreeGrant::Perception { axis, tier } => {
                    json!({"kind": "perception", "axis": format!("{axis:?}").to_ascii_lowercase(), "tier": format!("{tier:?}").to_ascii_lowercase()})
                }
            };
            json!({
                "id": node.id(),
                "branch_id": node.branch_id(),
                "display_name": node.display_name(),
                "description": node.description(),
                "grant": grant,
                "point_cost": node.point_cost(),
                "required_job_level": node.required_job_level(),
                "prerequisites": node.prerequisites(),
                "learned": node.learned(),
                "eligible": node.eligible(),
                "blocking_reason": node.blocking_reason().map(|reason| format!("{reason:?}").to_ascii_lowercase())
            })
        })
        .collect::<Vec<_>>();
    let value = json!({
        "api_version": 1,
        "actor_id": context.actor().as_u64().to_string(),
        "class_id": context.class_id(),
        "role": format!("{:?}", context.role()).to_ascii_lowercase(),
        "base_level": context.base_level(),
        "job_level": context.job_level(),
        "unspent_stat_points": context.unspent_stat_points(),
        "unspent_skill_points": context.unspent_skill_points(),
        "base_stats": {
            "str": context.base_stats().strength(),
            "vit": context.base_stats().vitality(),
            "agi": context.base_stats().agility(),
            "int": context.base_stats().intelligence(),
            "mnd": context.base_stats().mind(),
            "dex": context.base_stats().dexterity(),
            "luk": context.base_stats().luck()
        },
        "maximum_base_stat": context.maximum_base_stat(),
        "unconnected_combat_stats": context.unconnected_combat_stats().iter().map(|stat| stat.key()).collect::<Vec<_>>(),
        "learned_nodes": context.learned_nodes(),
        "learned_skills": context.learned_skills(),
        "nodes": nodes,
        "can_apply_now": context.can_apply_now(),
        "npc_skill_tree_available": context.npc_skill_tree_available()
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
                "distance_m": candidate.distance_m()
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
        "candidates": projected
    });
    ensure_context_size(&value)?;
    Ok(ProjectedContext { value, candidates })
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
        "line_of_sight": match candidate.line_of_sight() { LineOfSight::Clear => "clear", LineOfSight::Blocked => "blocked", LineOfSight::NotQueried => "not_queried" }
    })
}

fn target_rule(target: TargetRule) -> &'static str {
    match target {
        TargetRule::SelfOnly => "self",
        TargetRule::Friendly => "friendly",
        TargetRule::FriendlyKnockedOut => "friendly_knocked_out",
        TargetRule::Hostile => "hostile",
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
