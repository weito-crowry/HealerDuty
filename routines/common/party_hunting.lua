local M = {}

local function health_below_entry(health, threshold, caution)
	if health == nil then return false end
	if health.kind == "exact" then
		return health.current_hp * 10000 < health.maximum_hp * threshold
	end
	if health.kind == "percentage" then
		return health.rounded_percent * 100 < threshold
	end
	if health.kind == "qualitative" then
		if health.condition == "critical" then return true end
		if health.condition == "wounded" then return caution >= 65 end
		return false
	end
	return false
end

local function health_meets_exit(health, threshold)
	if health == nil then return false end
	if health.kind == "exact" then
		return health.current_hp * 10000 >= health.maximum_hp * threshold
	end
	if health.kind == "percentage" then
		return health.rounded_percent * 100 >= threshold
	end
	return health.kind == "qualitative" and health.condition == "healthy"
end

local function needs_recovery(context, entering)
	local recovery = context.recovery
	local caution = recovery.caution
	local resource = recovery.resource_management
	local hp_threshold = entering and (3500 + caution * 20) or (8500 + caution * 5)
	local mp_threshold = entering and (3000 + resource * 30) or (8000 + resource * 10)
	local tank = recovery.tank
	if tank.hp_current * 10000 < tank.hp_maximum * hp_threshold then return true end
	if tank.mp_maximum > 0 and tank.mp_current * 10000 < tank.mp_maximum * mp_threshold then return true end
	for _, member in ipairs(recovery.members) do
		if entering then
			if health_below_entry(member.health, hp_threshold, caution) then return true end
		elseif not health_meets_exit(member.health, hp_threshold) then
			return true
		end
	end
	return false
end

local function entity_id_less(left, right)
	if #left ~= #right then return #left < #right end
	return left < right
end

local function safer_candidate(context)
	local best = nil
	for _, candidate in ipairs(context.candidates) do
		if best == nil
			or candidate.nearby_danger_count < best.nearby_danger_count
			or (candidate.nearby_danger_count == best.nearby_danger_count
				and candidate.distance_m < best.distance_m)
			or (candidate.nearby_danger_count == best.nearby_danger_count
				and candidate.distance_m == best.distance_m
				and entity_id_less(candidate.target_id, best.target_id)) then
			best = candidate
		end
	end
	return best
end

function M.decide(context, state, required_mode)
	state = state or {}
	if context.mode ~= required_mode then
		return { decision = { kind = "wait" }, state = state }
	end
	if context.phase == "victory" then
		if needs_recovery(context, true) then
			return { decision = { kind = "rest" }, state = state }
		end
		return { decision = { kind = "resume_search" }, state = state }
	end
	if context.phase == "recovery" then
		if needs_recovery(context, false) then
			return { decision = { kind = "wait" }, state = state }
		end
		return { decision = { kind = "resume_search" }, state = state }
	end
	if context.phase == "search" or context.phase == "recovery_check" then
		if needs_recovery(context, true) then
			return { decision = { kind = "rest" }, state = state }
		end
		if context.phase == "search" then
			local candidate = safer_candidate(context)
			if candidate ~= nil then
				return {
					decision = { kind = "start_encounter", candidate_id = candidate.candidate_id },
					state = state
				}
			end
		end
	end
	return { decision = { kind = "wait" }, state = state }
end

return M
