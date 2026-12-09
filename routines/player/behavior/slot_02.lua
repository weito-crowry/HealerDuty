return {
	decide = function(ctx, state)
		state = state or {}
		local attack = nil
		for _, skill in ipairs(ctx.skills) do
			if skill.id == "magic_bolt" and skill.ready then attack = skill; break end
		end
		local target_id = ctx.selected_target_id
		local engaged = false
		for _, engaged_id in ipairs(ctx.hostile_session_target_ids) do
			if engaged_id == target_id then engaged = true; break end
		end
		state.decisions = (state.decisions or 0) + 1
		if attack ~= nil and engaged and ctx.selected_target_line_of_sight == "clear" then
			if type(ctx.selected_target_distance_m) == "number" and ctx.selected_target_distance_m <= attack.range_m then
				return { decision = { reason = "攻撃支援", combat = { kind = "use_skill", skill_id = "magic_bolt", target_id = target_id } }, state = state }
			end
			if type(ctx.selected_target_distance_m) == "number" then
				return { decision = { reason = "交戦対象へ接近", movement = { kind = "follow", target_id = target_id } }, state = state }
			end
		end
		return { decision = { reason = "交戦対象なし" }, state = state }
	end
}
