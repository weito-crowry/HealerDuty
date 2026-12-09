local function find_skill(context, skill_id)
	for _, skill in ipairs(context.skills) do
		if skill.id == skill_id then
			return skill
		end
	end
	return nil
end

local function find_entity(context, entity_id)
	if entity_id == nil then
		return nil
	end
	for _, entity in ipairs(context.entities) do
		if entity.id == entity_id then
			return entity
		end
	end
	return nil
end

local function find_spatial(context, entity_id)
	for _, target in ipairs(context.spatial_targets) do
		if target.id == entity_id then
			return target
		end
	end
	return nil
end

local function is_live_hostile(context, entity_id)
	local entity = find_entity(context, entity_id)
	if entity == nil or not entity.alive or entity.faction ~= "enemy" then
		return false
	end
	for _, session_id in ipairs(context.session_targets) do
		if session_id == entity_id then
			return true
		end
	end
	return false
end

local function nearest_hostile(context)
	local best = nil
	local best_distance = nil
	for _, target in ipairs(context.spatial_targets) do
		if target.id ~= context.actor_id and is_live_hostile(context, target.id)
			and (best == nil or target.distance_m < best_distance) then
			best = target.id
			best_distance = target.distance_m
		end
	end
	return best
end

local function choose_target(context, role)
	local designated = context.party_order_target_id
	if role ~= "enemy" and context.party_order == "attack" and is_live_hostile(context, designated) then
		return designated
	end
	local nearest = nearest_hostile(context)
	if role == "tank" then
		local focus = context.npc_policy.tank_target_id
		if is_live_hostile(context, focus) then
			return focus
		end
		return nearest
	end
	if role == "enemy" then
		return is_live_hostile(context, context.threat_target_id) and context.threat_target_id or nil
	end
	local preferred = context.npc_policy.tank_target_id
	if not is_live_hostile(context, preferred) then
		return nearest
	end
	local coordination = context.personality.coordination
	if coordination >= 50 or nearest == nil or nearest == preferred then
		return preferred
	end
	local preferred_spatial = find_spatial(context, preferred)
	local nearest_spatial = find_spatial(context, nearest)
	if preferred_spatial == nil or nearest_spatial == nil then
		return preferred
	end
	local coordination_gap = (50 - coordination) * 0.05
	if nearest_spatial.distance_m + coordination_gap < preferred_spatial.distance_m then
		return nearest
	end
	return preferred
end

local function facing_score(context, target)
	local self_position = find_spatial(context, context.actor_id)
	if self_position == nil or target.facing == nil then
		return nil
	end
	local dx = self_position.position.x - target.position.x
	local dz = self_position.position.z - target.position.z
	local length = math.sqrt(dx * dx + dz * dz)
	local facing_length = math.sqrt(target.facing.x * target.facing.x + target.facing.z * target.facing.z)
	if length <= 0.0001 or facing_length <= 0.0001 then
		return nil
	end
	return (dx * target.facing.x + dz * target.facing.z) / (length * facing_length)
end

local function role_position_penalty(role, score, mastery)
	if score == nil then
		return 0
	end
	local role_cost = 0
	if role == "tank" then
		role_cost = (1 - score) * 2.5
	elseif role == "melee" then
		role_cost = math.max(score + 0.15, 0) * 2.5
	end
	return role_cost * (0.5 + mastery / 100)
end

local function select_movement(context, target_id, role, skill, minimum, preferred, maximum, distance, los_blocked, current_in_range)
	local best = nil
	local best_score = nil
	for _, candidate in ipairs(context.movement_candidates) do
		if candidate.target_id == target_id and candidate.reachable and candidate.safe_from_telegraphs
			and candidate.target_distance_m + 0.55 >= minimum
			and candidate.target_distance_m <= maximum + 0.55
			and candidate.target_distance_m <= skill.range_m
			and (not skill.requires_line_of_sight or candidate.line_of_sight == "clear") then
			local score = candidate.path_distance_m * 0.5
				+ math.abs(candidate.target_distance_m - preferred) * 1.5
				+ role_position_penalty(role, candidate.role_position_score, context.personality.mastery)
			if best == nil or score < best_score then
				best = candidate
				best_score = score
			end
		end
	end
	if best == nil then
		return { kind = "stop" }, los_blocked and "射線候補がないため待機" or "到達可能位置候補がないため待機", 30
	end
	return {
		kind = "select_candidate",
		candidate_id = best.candidate_id,
		movement_kind = (los_blocked or current_in_range) and "reposition" or "approach"
	}, los_blocked and "射線が遮られたため到達可能候補へ移動" or "skillの距離帯と役割位置へ移動", 50 + (context.personality.aggression - 50) / 10
end

local function evasion_decision(context, target_id)
	for _, warning in ipairs(context.telegraphs) do
		if warning.reaction_ready and warning.endangers_self then
			local best = nil
			for _, candidate in ipairs(context.movement_candidates) do
				if candidate.target_id == warning.caster_id and candidate.reachable and candidate.safe_from_telegraphs
					and (best == nil or candidate.evasion_score < best.evasion_score) then
					best = candidate
				end
			end
			local movement = { kind = "stop" }
			if best ~= nil then
				movement = {
					kind = "select_candidate",
					candidate_id = best.candidate_id,
					movement_kind = "evade"
				}
			end
			local combat = nil
			if context.self.combat_status.cast ~= nil then
				combat = { kind = "cancel_cast" }
			end
			return {
				decision = {
					target_id = target_id,
					combat = combat,
					movement = movement,
					reason = "予兆範囲を離れるため回避"
				}
			}
		end
	end
	return nil
end

local function decide(context, state, role)
	state = state or {}
	local self_entity = find_entity(context, context.actor_id)
	if self_entity == nil or not self_entity.alive then
		return { decision = { movement = { kind = "stop" }, reason = "戦闘不能" }, state = state }
	end
	local target_id = choose_target(context, role)
	if target_id == nil then
		if role ~= "enemy" and context.follow_target_id ~= nil then
			return {
				decision = { target_id = context.follow_target_id, movement = { kind = "follow", target_id = context.follow_target_id }, reason = "戦闘開始待ち" },
				state = state
			}
		end
		return { decision = { movement = { kind = "stop" }, reason = "tankの攻撃対象を待機" }, state = state }
	end
	local target = find_spatial(context, target_id)
	if target == nil then
		return { decision = { target_id = target_id, movement = { kind = "stop" }, reason = "位置情報を待機" }, state = state }
	end
	local evasion = evasion_decision(context, target_id)
	if evasion ~= nil then
		evasion.state = state
		return evasion
	end
	if context.self.combat_status.cast ~= nil then
		return {
			decision = {
				target_id = context.self.combat_status.cast.target_id,
				movement = { kind = "stop" },
				reason = "詠唱中は停止"
			},
			state = state
		}
	end

	local policy = context.role_skills
	local position = context.role_positioning
	local skill = policy and find_skill(context, policy.attack_skill_id) or nil
	if policy == nil or position == nil or skill == nil then
		return { decision = { target_id = target_id, movement = { kind = "stop" }, reason = "役割contentを待機" }, state = state }
	end
	local current_mp = context.self.combat_status.current_mp
	local can_use_skill = context.self.combat_status.global_cooldown_remaining_ticks == 0
		and context.self.combat_status.recovery_remaining_ticks == 0
	local distance = target.distance_m
	local minimum = position.minimum_range_m
	local preferred = position.preferred_range_m
	local maximum = math.min(position.maximum_range_m, skill.range_m)
	local los_blocked = skill.requires_line_of_sight and target.line_of_sight == "blocked"
	local los_ready = not skill.requires_line_of_sight or target.line_of_sight == "clear"
	local in_range_band = distance + 0.55 >= minimum and distance <= maximum + 0.55 and distance <= skill.range_m
	local enemy_focus = context.npc_policy.enemy_focus_actor
	local mage_is_focus = role == "mage" and enemy_focus
	local current_facing = facing_score(context, target)
	local wants_position = (role == "tank" and current_facing ~= nil and current_facing < 0.35)
		or (role == "melee" and not enemy_focus and current_facing ~= nil and current_facing > 0.45)
	local below_minimum = distance + 0.55 < minimum and not mage_is_focus
	local above_maximum = distance > maximum + 0.55
	local needs_movement = below_minimum or above_maximum or distance > skill.range_m or los_blocked or wants_position
	local can_act = can_use_skill and not needs_movement and distance <= skill.range_m
	local actions = {}
	local function add(utility, order, decision, reason)
		actions[#actions + 1] = { utility = utility, order = order, decision = decision, reason = reason }
	end

	local fade = policy.fade_skill_id and find_skill(context, policy.fade_skill_id) or nil
	if role ~= "tank" and enemy_focus and context.personality.threat_management >= 70
		and can_use_skill and fade ~= nil and fade.ready then
		add(65 + context.personality.threat_management / 2, 0,
			{ target_id = target_id, combat = { kind = "use_skill", skill_id = fade.id, target_id = context.actor_id }, movement = { kind = "stop" } },
			"敵の注意を受けたためfadeを使用")
	end

	local defense = policy.defense_skill_id and find_skill(context, policy.defense_skill_id) or nil
	if role == "tank" and can_use_skill and defense ~= nil and defense.ready
		and not context.npc_policy.defense_status_active
		and self_entity.health.kind == "exact" and self_entity.health.maximum_hp > 0 then
		local threshold = 5000 + context.personality.caution * 30
		if self_entity.health.current_hp * 10000 <= self_entity.health.maximum_hp * threshold then
			add(100 - (context.personality.aggression - 50) / 2, 0,
				{ target_id = target_id, combat = { kind = "use_skill", skill_id = defense.id, target_id = context.actor_id }, movement = { kind = "stop" } },
				"自身HP低下に応じて防御")
		end
	end

	local meditation = policy.mana_restore_skill_id and find_skill(context, policy.mana_restore_skill_id) or nil
	if role == "mage" and can_use_skill and meditation ~= nil and meditation.ready
		and current_mp < math.floor(skill.mana_cost * (150 + context.personality.resource_management) / 100 + 0.999) then
		add(85 + (context.personality.resource_management - 50) / 5, 1,
			{ target_id = target_id, combat = { kind = "use_skill", skill_id = meditation.id, target_id = context.actor_id }, movement = { kind = "stop" } },
			"MP不足を瞑想で補う")
	end

	if can_act and los_ready then
		local taunt = policy.taunt_skill_id and find_skill(context, policy.taunt_skill_id) or nil
		if role == "tank" and (context.npc_policy.opening_taunt_pending or context.npc_policy.taunt_required)
			and taunt ~= nil and taunt.ready and distance <= taunt.range_m
			and (not taunt.requires_line_of_sight or target.line_of_sight == "clear") then
			local reason = context.npc_policy.opening_taunt_pending and "戦闘開始時に挑発" or "敵の注意対象をtankへ戻す"
			add(65 + context.personality.threat_management / 2, 2,
				{ target_id = target_id, combat = { kind = "use_skill", skill_id = taunt.id, target_id = target_id }, movement = { kind = "stop" } }, reason)
		end
		if skill.ready then
			local reason = mage_is_focus and distance < minimum and "敵から狙われているため射程内攻撃を優先" or "対象へ通常skill攻撃"
			add(70 + (context.personality.aggression - 50) / 5, 3,
				{ target_id = target_id, combat = { kind = "use_skill", skill_id = skill.id, target_id = target_id }, movement = { kind = "stop" } }, reason)
		end
	end

	if needs_movement then
		local movement, reason, utility = select_movement(context, target_id, role, skill, minimum, preferred, maximum, distance, los_blocked, in_range_band)
		add(utility, 4, { target_id = target_id, movement = movement }, reason)
	end
	if #actions == 0 then
		local query_available = true
		for _, query in ipairs(context.movement_candidate_queries) do
			if query.target_id == target_id then
				query_available = query.provided
				break
			end
		end
		local reason = (skill.requires_line_of_sight and target.line_of_sight == "not_queried")
			and "当tickの射線情報を待機"
			or (needs_movement and not query_available and "位置候補が未提供のため待機" or "有効skillの冷却またはMPを待機")
		add(30, 5, { target_id = target_id, movement = { kind = "stop" } }, reason)
	end
	local selected = actions[1]
	for index = 2, #actions do
		local candidate = actions[index]
		if candidate.utility > selected.utility
			or (candidate.utility == selected.utility and candidate.order < selected.order) then
			selected = candidate
		end
	end
	selected.decision.reason = selected.reason
	return { decision = selected.decision, state = state }
end

return {
	decide_tank = function(context, state) return decide(context, state, "tank") end,
	decide_melee = function(context, state) return decide(context, state, "melee") end,
	decide_mage = function(context, state) return decide(context, state, "mage") end
}
