local stat_priority = { "vit", "mnd", "int", "str" }
local skill_priority = {
	"greater_heal", "barrier", "regen", "blessing", "protection",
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
				if context.base_stats[key] < context.maximum_base_stat then
					local stat = ({ str = "str", vit = "vit", int = "int", mnd = "mnd" })[key]
					return { decision = { kind = "allocate_stat", stat = stat, count = 1 }, state = state }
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
