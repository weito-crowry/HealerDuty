local function skill_by_id(context, skill_id)
	for _, skill in ipairs(context.skills) do
		if skill.id == skill_id then
			return skill
		end
	end
	return nil
end

local function entity_by_id(context, entity_id)
	for _, entity in ipairs(context.entities) do
		if entity.id == entity_id then
			return entity
		end
	end
	return nil
end

local function spatial_by_id(context, entity_id)
	for _, target in ipairs(context.spatial_targets) do
		if target.id == entity_id then
			return target
		end
	end
	return nil
end

local function valid_threat_target(context)
	local target_id = context.threat_target_id
	if target_id == nil then
		return nil
	end
	local in_session = false
	for _, session_id in ipairs(context.session_targets) do
		if session_id == target_id then
			in_session = true
			break
		end
	end
	local target = entity_by_id(context, target_id)
	if in_session and target ~= nil and target.alive and target.faction == "ally" then
		return target_id
	end
	return nil
end

local function condition_met(context, condition, target_id, primary_skill)
	if condition == nil or condition.kind == "always" then
		return condition ~= nil
	end
	if condition.kind == "self_mana_below_attack_cost" then
		return context.self.combat_status.current_mp < primary_skill.mana_cost
	end
	if condition.kind == "target_missing_status" then
		local target = entity_by_id(context, target_id)
		if target == nil then
			return false
		end
		if target.has_statuses and context.perception.statuses_tier == "none" then
			return false
		end
		for _, status in ipairs(target.statuses) do
			if status.id == condition.status_id then
				return false
			end
		end
		return true
	end
	return false
end

local function in_range(distance, skill, minimum, maximum)
	return distance + 0.55 >= minimum
		and distance <= maximum + 0.55
		and distance <= skill.range_m
end

local function can_target(skill, spatial, distance, minimum, maximum)
	if not skill or not skill.ready or not spatial then
		return false
	end
	if not in_range(distance, skill, minimum, maximum) then
		return false
	end
	return not skill.requires_line_of_sight or spatial.line_of_sight == "clear"
end

local function choose_evasion(context, target_id)
	for _, warning in ipairs(context.telegraphs) do
		if warning.reaction_ready and warning.endangers_self then
			local best = nil
			for _, candidate in ipairs(context.movement_candidates) do
				if candidate.target_id == warning.caster_id
					and candidate.reachable
					and candidate.safe_from_telegraphs
					and (best == nil or candidate.evasion_score < best.evasion_score) then
					best = candidate
				end
			end
			local combat = nil
			if context.self.combat_status.cast ~= nil then
				combat = { kind = "cancel_cast" }
			end
			local movement = { kind = "stop" }
			if best ~= nil then
				movement = {
					kind = "select_candidate",
					candidate_id = best.candidate_id,
					movement_kind = "evade"
				}
			end
			return {
				target_id = target_id,
				combat = combat,
				movement = movement,
				reason = context.monster_definition_id .. ":telegraph_evasion"
			}
		end
	end
	return nil
end

local function choose_movement(context, target_id, skill, minimum, preferred, maximum, current_distance, current_los)
	local tolerance = 0.55
	local current_in_range = current_distance + tolerance >= minimum
		and current_distance <= maximum + tolerance
		and current_distance <= skill.range_m
	local los_blocked = skill.requires_line_of_sight and current_los == "blocked"
	local needs_movement = current_distance + tolerance < minimum
		or current_distance > maximum + tolerance
		or current_distance > skill.range_m
		or los_blocked
	if not needs_movement then
		return { kind = "stop" }
	end

	local best = nil
	local best_score = nil
	for _, candidate in ipairs(context.movement_candidates) do
		if candidate.target_id == target_id
			and candidate.reachable
			and candidate.safe_from_telegraphs
			and candidate.target_distance_m + tolerance >= minimum
			and candidate.target_distance_m <= maximum + tolerance
			and candidate.target_distance_m <= skill.range_m
			and (not skill.requires_line_of_sight or candidate.line_of_sight == "clear") then
			local score = candidate.path_distance_m * 0.5
				+ math.abs(candidate.target_distance_m - preferred) * 1.5
			if best == nil or score < best_score then
				best = candidate
				best_score = score
			end
		end
	end
	if best == nil then
		return { kind = "stop" }
	end
	return {
		kind = "select_candidate",
		candidate_id = best.candidate_id,
		movement_kind = (los_blocked or current_in_range) and "reposition" or "approach"
	}
end

local function decide(context, species_id)
	local loadout = context.monster_loadout
	if context.monster_definition_id ~= species_id or loadout == nil then
		return { decision = { movement = { kind = "stop" }, reason = "monster route context unavailable" } }
	end
	local target_id = valid_threat_target(context)
	if target_id == nil then
		return { decision = { movement = { kind = "stop" }, reason = species_id .. ":waiting_for_core_target" } }
	end
	local target_spatial = spatial_by_id(context, target_id)
	if target_spatial == nil then
		return { decision = { target_id = target_id, movement = { kind = "stop" }, reason = species_id .. ":waiting_for_spatial_view" } }
	end

	local evasion = choose_evasion(context, target_id)
	if evasion ~= nil then
		return { decision = evasion }
	end
	if context.self.combat_status.cast ~= nil then
		return { decision = { target_id = target_id, movement = { kind = "stop" }, reason = species_id .. ":casting" } }
	end

	local primary = skill_by_id(context, loadout.primary_skill_id)
	if primary == nil then
		return { decision = { target_id = target_id, movement = { kind = "stop" }, reason = species_id .. ":primary_skill_missing" } }
	end
	local secondary_id = loadout.secondary_skill_id
	local secondary = secondary_id and skill_by_id(context, secondary_id) or nil
	local selected_skill = primary
	local minimum = loadout.minimum_range_m
	local preferred = loadout.preferred_range_m
	local maximum = math.min(loadout.maximum_range_m, primary.range_m)
	local mana_fallback = secondary ~= nil
		and loadout.secondary_condition ~= nil
		and loadout.secondary_condition.kind == "self_mana_below_attack_cost"
		and context.self.combat_status.current_mp < primary.mana_cost
	if mana_fallback then
		selected_skill = secondary
		minimum = 0
		preferred = 1
		maximum = secondary.range_m
	end

	local combat = nil
	if mana_fallback then
		if can_target(selected_skill, target_spatial, target_spatial.distance_m, minimum, maximum) then
			combat = { kind = "use_skill", skill_id = selected_skill.id, target_id = target_id }
		end
	elseif secondary ~= nil
		and condition_met(context, loadout.secondary_condition, target_id, primary)
		and can_target(secondary, target_spatial, target_spatial.distance_m, 0, loadout.maximum_range_m) then
		local primary_utility = 70 + (context.personality.aggression - 50) / 5
		local secondary_utility = 50 + loadout.secondary_priority
		if secondary_utility >= primary_utility then
			combat = { kind = "use_skill", skill_id = secondary.id, target_id = target_id }
		end
	end

	if combat == nil and can_target(selected_skill, target_spatial, target_spatial.distance_m, minimum, maximum) then
		combat = { kind = "use_skill", skill_id = selected_skill.id, target_id = target_id }
	end
	local movement = choose_movement(
		context,
		target_id,
		selected_skill,
		minimum,
		preferred,
		maximum,
		target_spatial.distance_m,
		target_spatial.line_of_sight
	)
	return {
		decision = {
			target_id = target_id,
			combat = combat,
			movement = movement,
			reason = species_id .. ":lua_combat_policy"
		}
	}
end

return {
	decide = decide
}
