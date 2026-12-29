local stat_priority = { "vit", "int", "str" }
local skill_priority = {
	"al_heal", "barrier", "regen", "custom_damage_blessing", "protection",
	"hp_basic", "mana_basic", "statuses_basic", "resurrection"
}

local function wait(state)
	return { decision = { kind = "wait" }, state = state }
end

return {
	decide_growth = function(context, state)
		if not context.can_apply_now or context.knocked_out then return wait(state) end
		if context.domain == "stats" and context.unspent_stat_points > 0 then
			for _, key in ipairs(stat_priority) do
				if context.stat_allocations[key].affordable_count > 0 then
					return { decision = { kind = "allocate_stat", stat = key, count = 1 }, state = state }
				end
			end
		elseif context.domain == "skills" and context.unspent_skill_points > 0 then
			for _, wanted in ipairs(skill_priority) do
				for _, node in ipairs(context.nodes) do
					if node.id == wanted and node.eligible then
						return { decision = { kind = "learn_skill_node", node_id = wanted }, state = state }
					end
				end
			end
		end
		return wait(state)
	end
}
