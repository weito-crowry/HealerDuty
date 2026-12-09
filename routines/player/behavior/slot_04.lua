local function critical_party_target(ctx)
	for _, target_id in ipairs(ctx.party_target_ids) do
		for _, entity in ipairs(ctx.entities) do
			if entity.id == target_id and entity.alive then
				local health = entity.health or {}
				if health.kind == "exact" and type(health.ratio) == "number" and health.ratio < 0.65 then return target_id end
				if health.kind == "percentage" and type(health.rounded_percent) == "number" and health.rounded_percent < 65 then return target_id end
				if health.kind == "qualitative" and health.condition == "critical" then return target_id end
			end
		end
	end
	return nil
end

return {
	decide = function(ctx, state)
		state = state or {}
		state.decisions = (state.decisions or 0) + 1
		local injured_id = critical_party_target(ctx)
		if injured_id ~= nil then
			for _, skill in ipairs(ctx.skills) do
				if skill.id == "quick_heal" and skill.ready then
					return { decision = { reason = "ボス向け救命", combat = { kind = "use_skill", skill_id = "quick_heal", target_id = injured_id } }, state = state }
				end
			end
		end
		local attack = nil
		for _, skill in ipairs(ctx.skills) do
			if skill.id == "magic_bolt" and skill.ready then attack = skill; break end
		end
		local target_id = ctx.selected_target_id
		local engaged = false
		for _, engaged_id in ipairs(ctx.hostile_session_target_ids) do
			if engaged_id == target_id then engaged = true; break end
		end
		if attack ~= nil and engaged and ctx.selected_target_line_of_sight == "clear" and type(ctx.selected_target_distance_m) == "number" then
			if ctx.selected_target_distance_m <= attack.range_m then
				return { decision = { reason = "ボス向け攻撃支援", combat = { kind = "use_skill", skill_id = "magic_bolt", target_id = target_id } }, state = state }
			end
			return { decision = { reason = "交戦対象へ移動", movement = { kind = "follow", target_id = target_id } }, state = state }
		end
		return { decision = { reason = "有効な交戦なし" }, state = state }
	end
}
