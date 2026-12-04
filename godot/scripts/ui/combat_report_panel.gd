extends PanelContainer

signal close_requested

@onready var report_title: Label = $Content/Header/ResultTitle
@onready var outcome_summary: Label = $Content/OutcomeSummary
@onready var report_scroll: ScrollContainer = $Content/ReportScroll
@onready var sections: VBoxContainer = $Content/ReportScroll/Sections

var _report_key := ""
var _self_healing_bars: Dictionary = {}
var _party_healing_bars: Dictionary = {}
var _self_metrics: Label
var _party_metrics: Label
var _actor_rows: VBoxContainer
var _reward_summary: Label
var _reward_rows: VBoxContainer


func _ready() -> void:
	focus_mode = Control.FOCUS_NONE
	report_scroll.mouse_filter = Control.MOUSE_FILTER_STOP
	$Content/Header/CloseReportButton.pressed.connect(func(): close_requested.emit())
	_build_sections()
	_set_content_mouse_filter(sections)


func _set_content_mouse_filter(node: Node) -> void:
	if node is Control:
		node.mouse_filter = Control.MOUSE_FILTER_IGNORE
	for child in node.get_children():
		_set_content_mouse_filter(child)


func apply_report(report: Dictionary) -> bool:
	if report.is_empty():
		var cleared := not _report_key.is_empty()
		_report_key = ""
		outcome_summary.text = ""
		_clear_report_rows()
		hide()
		return cleared
	var key := _key_for_report(report)
	if key == _report_key:
		return false
	_report_key = key
	_render_report(report)
	return true


func has_report() -> bool:
	return not _report_key.is_empty()


func report_key() -> String:
	return _report_key


func _build_sections() -> void:
	sections.add_child(_make_label("SelfTitle", "自分の概要", 13))
	var self_healing := _make_healing_comparison("SelfHealing")
	sections.add_child(self_healing.row)
	_self_healing_bars = self_healing
	_self_metrics = _make_label("SelfMetrics", "", 11)
	sections.add_child(_self_metrics)
	sections.add_child(HSeparator.new())
	sections.add_child(_make_label("PartyTitle", "味方全体", 13))
	var party_healing := _make_healing_comparison("PartyHealing")
	sections.add_child(party_healing.row)
	_party_healing_bars = party_healing
	_party_metrics = _make_label("PartyMetrics", "", 11)
	sections.add_child(_party_metrics)
	sections.add_child(HSeparator.new())
	sections.add_child(_make_label("RewardsTitle", "今回の報酬", 13))
	_reward_summary = _make_label("RewardSummary", "", 11)
	sections.add_child(_reward_summary)
	_reward_rows = VBoxContainer.new()
	_reward_rows.name = "RewardRows"
	_reward_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_reward_rows.add_theme_constant_override("separation", 3)
	sections.add_child(_reward_rows)
	sections.add_child(HSeparator.new())
	sections.add_child(_make_label("ActorsTitle", "actor別詳細", 13))
	_actor_rows = VBoxContainer.new()
	_actor_rows.name = "ActorRows"
	_actor_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_actor_rows.add_theme_constant_override("separation", 4)
	sections.add_child(_actor_rows)


func _make_healing_comparison(prefix: String) -> Dictionary:
	var row := HBoxContainer.new()
	row.name = prefix
	row.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_theme_constant_override("separation", 8)
	var effective := _make_healing_measure(prefix + "Effective", "有効回復", Color(0.22, 0.72, 0.43, 1.0))
	var overheal := _make_healing_measure(prefix + "Overheal", "過剰回復", Color(0.88, 0.63, 0.23, 1.0))
	row.add_child(effective.container)
	row.add_child(overheal.container)
	return {
		"row": row,
		"effective_bar": effective.bar,
		"effective_value": effective.value,
		"overheal_bar": overheal.bar,
		"overheal_value": overheal.value,
	}


func _make_healing_measure(node_prefix: String, caption: String, fill_color: Color) -> Dictionary:
	var container := VBoxContainer.new()
	container.name = node_prefix
	container.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	container.add_theme_constant_override("separation", 1)
	var title := _make_label(node_prefix + "Title", caption, 10)
	var bar := ProgressBar.new()
	bar.name = node_prefix + "Bar"
	bar.custom_minimum_size.y = 12.0
	bar.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	bar.show_percentage = false
	bar.focus_mode = Control.FOCUS_NONE
	var fill := StyleBoxFlat.new()
	fill.bg_color = fill_color
	bar.add_theme_stylebox_override("fill", fill)
	var background := StyleBoxFlat.new()
	background.bg_color = Color(0.12, 0.15, 0.18, 0.9)
	bar.add_theme_stylebox_override("background", background)
	var value := _make_label(node_prefix + "Value", "0", 10)
	container.add_child(title)
	container.add_child(bar)
	container.add_child(value)
	return {"container": container, "bar": bar, "value": value}


func _make_label(node_name: String, text_value: String, font_size: int) -> Label:
	var label := Label.new()
	label.name = node_name
	label.text = text_value
	label.add_theme_font_size_override("font_size", font_size)
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return label


func _render_report(report: Dictionary) -> void:
	report_title.text = "戦闘結果"
	outcome_summary.text = "%s　%.1f秒" % [
		_outcome_name(str(report.get("outcome", "interrupted"))),
		float(report.get("duration_seconds", 0.0)),
	]
	var allies: Array[Dictionary] = []
	var actors: Array[Dictionary] = []
	var self_actor: Dictionary = {}
	for actor in report.get("actors", []):
		if not actor is Dictionary:
			continue
		actors.append(actor)
		if str(actor.get("faction", "")) == "ally":
			allies.append(actor)
			if actor.get("is_player", false):
				self_actor = actor
	if self_actor.is_empty():
		_self_metrics.text = "自分の記録なし"
		_set_healing_comparison(_self_healing_bars, 0, 0)
	else:
		_set_healing_comparison(
			_self_healing_bars,
			_metric(self_actor, "healing_effective"),
			_metric(self_actor, "overheal")
		)
		_self_metrics.text = _actor_metrics(self_actor)
	var party_totals := _aggregate(allies)
	_set_healing_comparison(
		_party_healing_bars,
		party_totals["healing_effective"],
		party_totals["overheal"]
	)
	_party_metrics.text = "味方%d人　与ダメージ %d　%s\n盾吸収 %d　浄化 %d　蘇生 %d　強化付与 %d\nMP消費 %d　MP回復 %d　味方KO %d回" % [
		allies.size(),
		party_totals["damage_dealt"],
		_healing_efficiency(party_totals["healing_effective"], party_totals["overheal"]),
		party_totals["shield_absorbed"],
		party_totals["cleansed_status_count"],
		party_totals["revives"],
		party_totals["beneficial_status_applications"],
		party_totals["mana_spent"],
		party_totals["mana_restored"],
		party_totals["knockouts"],
	]
	_render_rewards(report.get("rewards", {}))
	_clear_actor_rows()
	for actor in actors:
		var heading := _make_label("ActorHeading", "%s　%s　#%d" % [
			"味方" if actor.get("faction", "") == "ally" else "敵",
			str(actor.get("display_name", "actor")),
			int(actor.get("actor_id", -1)),
		], 12)
		var details := _make_label("ActorMetrics", _actor_metrics(actor), 10)
		_actor_rows.add_child(heading)
		_actor_rows.add_child(details)
		_actor_rows.add_child(HSeparator.new())
	report_scroll.scroll_vertical = 0


func _render_rewards(rewards: Dictionary) -> void:
	for child in _reward_rows.get_children():
		_reward_rows.remove_child(child)
		child.queue_free()
	if rewards.is_empty():
		_reward_summary.text = "対象なし（練習または報酬未設定）"
		return
	var defeated: Array = rewards.get("defeated_monsters", [])
	_reward_summary.text = "報酬対象 %d体" % defeated.size()
	var failure := str(rewards.get("failure", ""))
	if not failure.is_empty():
		_reward_rows.add_child(_make_label("RewardFailure", failure, 10))
	for recipient in rewards.get("recipients", []):
		if not recipient is Dictionary:
			continue
		var name := str(recipient.get("display_name", "参加者"))
		if not bool(recipient.get("granted", false)):
			var reason := str(recipient.get("failure", "報酬を受け取れませんでした"))
			_reward_rows.add_child(_make_label("RewardRecipient", "%s: %s" % [name, reason], 10))
			continue
		var levels := PackedStringArray()
		if int(recipient.get("base_levels_gained", 0)) > 0:
			levels.append("Base +%d" % int(recipient["base_levels_gained"]))
		if int(recipient.get("job_levels_gained", 0)) > 0:
			levels.append("Job +%d" % int(recipient["job_levels_gained"]))
		var line := "%s: Base XP +%d / Job XP +%d / 通貨 +%d" % [
			name,
			int(recipient.get("base_xp", 0)),
			int(recipient.get("job_xp", 0)),
			int(recipient.get("currency", 0)),
		]
		if not levels.is_empty():
			line += "　Lv up " + " / ".join(levels)
		_reward_rows.add_child(_make_label("RewardRecipient", line, 10))
		var item_lines := PackedStringArray()
		for item in recipient.get("items", []):
			if item is Dictionary:
				item_lines.append("%s ×%d" % [str(item.get("display_name", item.get("id", "item"))), int(item.get("count", 0))])
		if not item_lines.is_empty():
			_reward_rows.add_child(_make_label("RewardItems", "　" + " / ".join(item_lines), 10))


func _aggregate(actors: Array[Dictionary]) -> Dictionary:
	# This is a display-only sum over the immutable ended core report rows.
	var totals := {
		"damage_dealt": 0,
		"healing_effective": 0,
		"overheal": 0,
		"shield_absorbed": 0,
		"mana_spent": 0,
		"mana_restored": 0,
		"knockouts": 0,
		"revives": 0,
		"cleansed_status_count": 0,
		"beneficial_status_applications": 0,
	}
	for actor in actors:
		for field in totals:
			totals[field] += _metric(actor, field)
	return totals


func _actor_metrics(actor: Dictionary) -> String:
	var effective := _metric(actor, "healing_effective")
	var overheal := _metric(actor, "overheal")
	return "与ダメージ %d　%s\n盾吸収 %d　MP消費/回復 %d/%d\n浄化 %d　蘇生 %d　強化付与 %d　KO %d回" % [
		_metric(actor, "damage_dealt"),
		_healing_efficiency(effective, overheal),
		_metric(actor, "shield_absorbed"),
		_metric(actor, "mana_spent"),
		_metric(actor, "mana_restored"),
		_metric(actor, "cleansed_status_count"),
		_metric(actor, "revives"),
		_metric(actor, "beneficial_status_applications"),
		_metric(actor, "knockouts"),
	]


func _set_healing_comparison(bars: Dictionary, effective: int, overheal: int) -> void:
	var scale := float(maxi(1, maxi(effective, overheal)))
	(bars["effective_bar"] as ProgressBar).max_value = scale
	(bars["effective_bar"] as ProgressBar).value = effective
	(bars["effective_value"] as Label).text = str(effective)
	(bars["overheal_bar"] as ProgressBar).max_value = scale
	(bars["overheal_bar"] as ProgressBar).value = overheal
	(bars["overheal_value"] as Label).text = str(overheal)


func _healing_efficiency(effective: int, overheal: int) -> String:
	var total := effective + overheal
	if total == 0:
		return "有効回復率 対象なし"
	return "有効回復率 %.0f%%" % (100.0 * float(effective) / float(total))


func _metric(actor: Dictionary, field: String) -> int:
	return maxi(0, int(actor.get(field, 0)))


func _clear_actor_rows() -> void:
	for child in _actor_rows.get_children():
		_actor_rows.remove_child(child)
		child.queue_free()


func _clear_report_rows() -> void:
	_self_metrics.text = ""
	_party_metrics.text = ""
	_reward_summary.text = ""
	_set_healing_comparison(_self_healing_bars, 0, 0)
	_set_healing_comparison(_party_healing_bars, 0, 0)
	_clear_actor_rows()
	for child in _reward_rows.get_children():
		_reward_rows.remove_child(child)
		child.queue_free()


func _key_for_report(report: Dictionary) -> String:
	return "%s:%s:%s" % [
		str(report.get("started_at_tick", "")),
		str(report.get("ended_at_tick", "")),
		str(report.get("outcome", "")),
	]


func _outcome_name(outcome: String) -> String:
	match outcome:
		"victory": return "勝利"
		"defeat": return "敗北"
		"retreat": return "撤退"
		"interrupted": return "中断"
		_: return "終了"
