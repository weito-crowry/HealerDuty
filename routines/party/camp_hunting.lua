return {
	decide_party = function(context, state)
		return context.common["common.party_hunting"].decide(context, state, "camp")
	end
}
