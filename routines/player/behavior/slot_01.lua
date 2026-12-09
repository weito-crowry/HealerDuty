local function health_priority(entity)
	local health = entity.health or {}
	if health.kind == "exact" and type(health.ratio) == "number" then
		return health.ratio
	end
	if health.kind == "percentage" and type(health.rounded_percent) == "number" then
		return health.rounded_percent / 100
	end
	if health.kind == "qualitative" then
		if health.condition == "critical" then return 0.25 end
		if health.condition == "wounded" then return 0.65 end
		if health.condition == "healthy" then return 1.0 end
	end
	return nil
end

return {
	decide = function(ctx, state)
		state = state or {}
		local heal = nil
		for _, skill in ipairs(ctx.skills) do
			if skill.id == "basic_heal" and skill.ready then heal = skill; break end
		end
		local best_id = nil
		local best_priority = 0.85
		if heal ~= nil then
			for _, target_id in ipairs(ctx.party_target_ids) do
				for _, entity in ipairs(ctx.entities) do
					if entity.id == target_id and entity.alive then
						local priority = health_priority(entity)
						if priority ~= nil and priority < best_priority then
							best_id = target_id
							best_priority = priority
						end
					end
				end
			end
		end
		state.decisions = (state.decisions or 0) + 1
		if best_id ~= nil then
			return { decision = { reason = "回復優先", combat = { kind = "use_skill", skill_id = "basic_heal", target_id = best_id } }, state = state }
		end
		return { decision = { reason = "回復対象なし" }, state = state }
	end
}
