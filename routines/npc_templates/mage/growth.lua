local priority = { "int", "mnd", "vit" }

return {
	decide_growth = function(context, state)
		if context.domain ~= "stats" or not context.can_apply_now or context.knocked_out or context.unspent_stat_points == 0 then
			return { decision = { kind = "wait" }, state = state }
		end
		for _, stat in ipairs(priority) do
			if context.base_stats[stat] < context.maximum_base_stat then
				return { decision = { kind = "allocate_stat", stat = stat, count = 1 }, state = state }
			end
		end
		return { decision = { kind = "wait" }, state = state }
	end
}
