use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use healer_duty_core::{
    BuiltinRoutineProvider, CombatRequest, ContentPack, EntityId, Faction, FieldActorIdentity,
    FieldActorKind, GrowthDecision, GrowthDomain, GrowthEvaluationError, Health, LineOfSight,
    LineOfSightResults, Mana, NpcAssignment, NpcRole, NpcSpatialCandidate, NpcSpatialSnapshot,
    ObservationTier, PartyHuntingMode, PerceptionAxis, RoutineProvider, SenseLevel, Simulation,
    WorldPosition,
};
use healer_duty_routines::RoutineManager;

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempRoot(PathBuf);

impl TempRoot {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "HealerDuty-routines-{}-日本語-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, relative: &str, content: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn write_manifest(root: &TempRoot, behavior_path: &str) {
    root.write(
        "manifest.toml",
        &format!(
            "schema_version = 1\napi_version = 1\n\n[[routines]]\nid = \"test.tank\"\nkind = \"behavior\"\npath = \"{behavior_path}\"\n"
        ),
    );
}

fn write_growth_manifest(root: &TempRoot, path: &str) {
    root.write(
        "manifest.toml",
        &format!(
            "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.growth\"\nkind=\"growth\"\npath=\"{path}\"\n"
        ),
    );
}

struct TickFixture {
    content: ContentPack,
    simulation: Simulation,
    tank: EntityId,
    enemy: EntityId,
    los: LineOfSightResults,
}

fn tick_fixture() -> TickFixture {
    tick_fixture_with_mana(Mana::new(100, 100))
}

fn tick_fixture_with_mana(tank_mana: Mana) -> TickFixture {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, 4.0).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            tank_mana,
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(750, 750),
            Mana::new(0, 0),
            Faction::Enemy,
            WorldPosition::try_new(0.5, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[enemy],
            &[NpcAssignment::new(tank, NpcRole::Tank, Some(player))],
        )
        .unwrap();
    let mut los = LineOfSightResults::new();
    los.clear(tank, enemy);
    los.clear(enemy, tank);
    los.clear(player, enemy);
    los.clear(enemy, player);
    TickFixture {
        content,
        simulation,
        tank,
        enemy,
        los,
    }
}

#[test]
fn player_slot_runs_real_lua_with_ruwach_projection_and_resets_on_switch() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"player.heal\"\nkind=\"behavior\"\npath=\"player/heal.lua\"\n\n[[routines]]\nid=\"player.support\"\nkind=\"behavior\"\npath=\"player/support.lua\"\n\n[[player_slots]]\nslot_id=\"heal-first\"\ndisplay_name=\"回復優先\"\nroutine_id=\"player.heal\"\n\n[[player_slots]]\nslot_id=\"attack-support\"\ndisplay_name=\"攻撃支援\"\nroutine_id=\"player.support\"\n",
    );
    root.write(
        "player/heal.lua",
        r#"return { decide = function(ctx, state)
            state = state or {}
            local found_heal, found_passive, found_ruwach = false, false, false
            for _, skill in ipairs(ctx.skills) do
                local rank1 = skill.rank_parameters[1]
                if skill.id == "al_heal" then found_heal = skill.activation_kind == "active" end
                if skill.id == "al_dp" then
                    found_passive = skill.activation_kind == "passive" and skill.learned_rank == 1 and skill.selected_rank == 1
                        and skill.execution_state == "implemented" and skill.effect_scope == "single_target"
                        and rank1.execution_state == "implemented" and not skill.ready
                end
                if skill.id == "al_ruwach" then
                    found_ruwach = skill.activation_kind == "active" and skill.learned_rank == 1 and skill.selected_rank == 1
                        and skill.execution_state == "implemented" and skill.effect_scope == "single_target"
                        and #skill.effect_ids > 0 and rank1.execution_state == "implemented" and #rank1.effect_ids > 0
                        and skill.mana_cost == 10 and skill.cast_ticks == 0 and skill.cooldown_ticks == 0
                        and skill.gcd_ticks == 0 and skill.recovery_ticks == 0 and skill.requires_line_of_sight == false
                        and rank1.effect.power_basis_points == 14500 and rank1.effect.duration_ticks == 200
                end
            end
            if not found_heal or not found_passive or not found_ruwach then error("active/passive/Ruwach skill projection mismatch") end
            local count = (state.count or 0) + 1
            return { decision = { reason = tostring(count), combat = { kind = "use_skill", skill_id = "al_heal", target_id = ctx.self.id } }, state = { count = count } }
        end }"#,
    );
    root.write(
        "player/support.lua",
        "return { decide = function(ctx, state) state = state or {}; local count = (state.count or 0) + 1; return { decision = { reason = 'support-' .. tostring(count) }, state = { count = count } } end }",
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();

    let mut raw: serde_json::Value =
        serde_json::from_str(include_str!("../../game-core/content/demo.json")).unwrap();
    let tree = raw["skill_trees"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|tree| tree["class_id"] == "healer")
        .unwrap();
    for node_id in ["acolyte_al_dp_rank_1", "acolyte_al_ruwach_rank_1"] {
        let node = tree["nodes"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|node| node["id"] == node_id)
            .unwrap();
        node["point_cost"] = serde_json::json!(0);
        node["initial"] = serde_json::json!(true);
    }
    let content = ContentPack::load_json("passive-routine-test.json", &raw.to_string()).unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(70, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    manager.select_player_slot(player, "heal-first").unwrap();

    for _ in 0..3 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    let first = simulation
        .decide_player_behavior(
            &content,
            Some(player),
            &LineOfSightResults::new(),
            false,
            false,
            &mut manager,
        )
        .unwrap()
        .unwrap();
    assert_eq!(first.reason(), "1");
    assert!(matches!(
        first.request(),
        Some(CombatRequest::UseSkill {
            actor,
            target,
            skill_id,
            ..
        })
            if *actor == player && *target == player && skill_id == "al_heal"
    ));
    assert_eq!(manager.metrics().calls, 1);

    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    manager
        .select_player_slot(player, "attack-support")
        .unwrap();
    for _ in 0..3 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    let switched = simulation
        .decide_player_behavior(
            &content,
            Some(player),
            &LineOfSightResults::new(),
            false,
            false,
            &mut manager,
        )
        .unwrap()
        .unwrap();
    assert_eq!(switched.reason(), "support-1");
}

#[test]
fn lua_player_slot_projects_typed_ground_metadata_and_returns_ground_request() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"player.ground\"\nkind=\"behavior\"\npath=\"ground.lua\"\n\n[[player_slots]]\nslot_id=\"ground\"\ndisplay_name=\"Ground\"\nroutine_id=\"player.ground\"\n",
    );
    root.write(
        "ground.lua",
        r#"return { decide = function(ctx)
          local skill_ok = false
          for _, skill in ipairs(ctx.skills) do
            if skill.id == "al_pneuma" then
              skill_ok = skill.target == "ground_position" and skill.range_m == 9 and
                skill.mana_cost == 10 and skill.cast_ticks == 0 and
                skill.ground_unit ~= nil and skill.ground_unit.layout == 1 and
                skill.ground_unit.duration_ticks == 200 and skill.ground_unit.no_enemy and
                skill.ground_unit.no_reiteration and skill.ground_unit.ranged_single_unit
            end
          end
          local position
          for _, ground in ipairs(ctx.ground_positions) do
            if ground.valid_ground and ground.line_of_sight == "clear" then position = ground.position end
          end
          if not skill_ok or position == nil then error("ground projection mismatch") end
          return { decision = { reason = "typed ground request", combat = {
            kind = "use_skill_at_ground", skill_id = "al_pneuma", rank = 1, position = position
          } } }
        end }"#,
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();

    let mut raw: serde_json::Value =
        serde_json::from_str(include_str!("../../game-core/content/demo.json")).unwrap();
    let tree = raw["skill_trees"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|tree| tree["class_id"] == "healer")
        .unwrap();
    let node = tree["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|node| node["id"] == "acolyte_al_pneuma_rank_1")
        .unwrap();
    node["point_cost"] = serde_json::json!(0);
    node["initial"] = serde_json::json!(true);
    node["required_job_level"] = serde_json::json!(1);
    node["prerequisites"] = serde_json::json!([]);
    node["skill_prerequisites"] = serde_json::json!([]);
    let content = ContentPack::load_json("lua-ground-position.json", &raw.to_string()).unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    manager.select_player_slot(player, "ground").unwrap();
    let position = WorldPosition::try_new(2.0, 0.0, -1.0).unwrap();
    let mut ground_facts = LineOfSightResults::new();
    ground_facts.set_ground_position(player, position, true, LineOfSight::Clear);
    for _ in 0..3 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    let decision = simulation
        .decide_player_behavior(&content, None, &ground_facts, false, false, &mut manager)
        .unwrap()
        .unwrap();
    assert_eq!(decision.reason(), "typed ground request");
    let request = decision.request().cloned().unwrap();
    assert!(matches!(
        &request,
        CombatRequest::UseSkillAtGround { actor, position: requested, skill_id, skill_rank: Some(1) }
            if *actor == player && *requested == position && skill_id == "al_pneuma"
    ));
    let result = simulation
        .advance_combat_tick(&content, &[request], &ground_facts)
        .unwrap();
    assert!(result.combat_rejections().is_empty());
    assert_eq!(simulation.ground_unit_projections()[0].position(), position);
}

#[test]
fn repository_player_slots_compile_and_run_through_the_core_projection() {
    let routines_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("routines");
    let mut manager = RoutineManager::new(routines_root);
    let validation = manager.activate().unwrap();
    assert_eq!(validation.routine_count, 15);
    assert_eq!(manager.player_slots().len(), 4);
    assert_eq!(manager.player_growth_slots().len(), 4);

    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(70, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    let mut observed_reasons = Vec::new();
    for slot in manager.player_slots() {
        manager.select_player_slot(player, &slot.slot_id).unwrap();
        while !(simulation.tick() + 1).is_multiple_of(4) {
            simulation
                .advance_combat_tick(&content, &[], &LineOfSightResults::new())
                .unwrap();
        }
        let result = simulation
            .decide_player_behavior(
                &content,
                None,
                &LineOfSightResults::new(),
                false,
                false,
                &mut manager,
            )
            .unwrap()
            .expect("each repository slot should execute on cadence");
        observed_reasons.push(result.reason().to_owned());
    }
    assert_eq!(observed_reasons.len(), 4);
    assert_eq!(manager.metrics().calls, 4);
}

struct IndividualNpcFixture {
    content: ContentPack,
    simulation: Simulation,
    tank_one: EntityId,
    tank_two: EntityId,
    los: LineOfSightResults,
    spatial: NpcSpatialSnapshot,
}

fn individual_npc_fixture() -> IndividualNpcFixture {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(150, 150),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, 4.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    assert_eq!(
        simulation.allocate_character_id(player).unwrap().as_u64(),
        1
    );

    let tank_one = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let tank_two = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, -0.5).unwrap(),
        )
        .unwrap();
    let tank_one_assignment = NpcAssignment::new(tank_one, NpcRole::Tank, Some(player))
        .with_personality_profile_id("steadfast_veteran");
    let tank_two_assignment = NpcAssignment::new(tank_two, NpcRole::Tank, Some(player))
        .with_personality_profile_id("steadfast_veteran");
    for (actor, assignment) in [
        (tank_one, tank_one_assignment.clone()),
        (tank_two, tank_two_assignment.clone()),
    ] {
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
                Some(assignment),
            )
            .unwrap();
        simulation.allocate_character_id(actor).unwrap();
    }
    simulation
        .configure_npc_roster(&content, &[tank_one_assignment, tank_two_assignment])
        .unwrap();

    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(250, 250),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(0.5, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            enemy,
            FieldActorIdentity::new(FieldActorKind::Monster, "slime", "Slime"),
            Some(NpcAssignment::new(enemy, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_combat_session_with_content(&content, &[player, tank_one, tank_two], &[enemy])
        .unwrap();

    let mut los = LineOfSightResults::new();
    for actor in [player, tank_one, tank_two, enemy] {
        for target in [player, tank_one, tank_two, enemy] {
            if actor != target {
                los.clear(actor, target);
            }
        }
    }
    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        tank_one,
        enemy,
        vec![NpcSpatialCandidate::new(
            WorldPosition::try_new(0.5, 0.0, -1.0).unwrap(),
            true,
            1.118,
            LineOfSight::Clear,
        )],
    );
    IndividualNpcFixture {
        content,
        simulation,
        tank_one,
        tank_two,
        los,
        spatial,
    }
}

fn write_individual_npc_templates(root: &TempRoot) {
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.empty\"\nkind=\"behavior\"\npath=\"empty.lua\"\n",
    );
    root.write(
        "empty.lua",
        "return { decide = function() return { decision = {} } end }\n",
    );
    root.write(
        "npc_templates/tank/SOUL.md",
        "# 人格設定\n\n前衛を維持し、仲間の安全を優先する。\n",
    );
    root.write(
        "npc_templates/tank/MEMORY.md",
        "# 記録\n\n## 経験\n\n## 関係\n\n## 教訓\n\n## 未解決\n",
    );
    root.write(
        "npc_templates/tank/profile.toml",
        "schema_version=1\nclass_id=\"guardian\"\npersonality_profile_id=\"steadfast_veteran\"\nbehavior_path=\"behavior.lua\"\ngrowth_path=\"growth.lua\"\n",
    );
    root.write(
        "npc_templates/tank/behavior.lua",
        "return { decide = function(context, state) state = state or {}; local calls = (state.calls or 0) + 1; return { decision = { movement = { kind = \"stop\" }, reason = \"npc-\" .. context.character.character_id .. \"-\" .. calls }, state = { calls = calls } } end }\n",
    );
    root.write(
        "npc_templates/tank/growth.lua",
        "return { decide_growth = function(_, state) return { decision = { kind = \"wait\" }, state = state } end }\n",
    );
}

fn write_repository_npc_routines(root: &TempRoot) {
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[modules]]\nid=\"common.npc_combat\"\npath=\"common/npc_combat.lua\"\n\n[[routines]]\nid=\"fixture.placeholder\"\nkind=\"behavior\"\npath=\"placeholder.lua\"\n",
    );
    root.write(
        "common/npc_combat.lua",
        include_str!("../../../routines/common/npc_combat.lua"),
    );
    root.write("placeholder.lua", "return { decide = function() return { decision = { movement = { kind = \"stop\" } } } end }\n");
    for role in ["tank", "melee", "mage"] {
        for file in [
            "SOUL.md",
            "MEMORY.md",
            "profile.toml",
            "behavior.lua",
            "growth.lua",
        ] {
            let relative = format!("npc_templates/{role}/{file}");
            let source = match (role, file) {
                ("tank", "SOUL.md") => include_str!("../../../routines/npc_templates/tank/SOUL.md"),
                ("tank", "MEMORY.md") => {
                    include_str!("../../../routines/npc_templates/tank/MEMORY.md")
                }
                ("tank", "profile.toml") => {
                    include_str!("../../../routines/npc_templates/tank/profile.toml")
                }
                ("tank", "behavior.lua") => {
                    include_str!("../../../routines/npc_templates/tank/behavior.lua")
                }
                ("tank", "growth.lua") => {
                    include_str!("../../../routines/npc_templates/tank/growth.lua")
                }
                ("melee", "SOUL.md") => {
                    include_str!("../../../routines/npc_templates/melee/SOUL.md")
                }
                ("melee", "MEMORY.md") => {
                    include_str!("../../../routines/npc_templates/melee/MEMORY.md")
                }
                ("melee", "profile.toml") => {
                    include_str!("../../../routines/npc_templates/melee/profile.toml")
                }
                ("melee", "behavior.lua") => {
                    include_str!("../../../routines/npc_templates/melee/behavior.lua")
                }
                ("melee", "growth.lua") => {
                    include_str!("../../../routines/npc_templates/melee/growth.lua")
                }
                ("mage", "SOUL.md") => include_str!("../../../routines/npc_templates/mage/SOUL.md"),
                ("mage", "MEMORY.md") => {
                    include_str!("../../../routines/npc_templates/mage/MEMORY.md")
                }
                ("mage", "profile.toml") => {
                    include_str!("../../../routines/npc_templates/mage/profile.toml")
                }
                ("mage", "behavior.lua") => {
                    include_str!("../../../routines/npc_templates/mage/behavior.lua")
                }
                ("mage", "growth.lua") => {
                    include_str!("../../../routines/npc_templates/mage/growth.lua")
                }
                _ => unreachable!(),
            };
            root.write(&relative, source);
        }
    }
}

#[test]
fn individual_npc_files_route_by_character_id_keep_state_separate_and_survive_reload() {
    let mut fixture = individual_npc_fixture();
    let root = TempRoot::new();
    write_individual_npc_templates(&root);
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();

    for _ in 0..4 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &fixture.spatial,
                &mut manager,
            )
            .unwrap();
    }
    let reasons = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .map(|action| (action.actor(), action.reason().to_owned()))
        .collect::<BTreeMap<_, _>>();
    assert!(
        reasons[&fixture.tank_one].starts_with("npc-2-"),
        "reasons={reasons:?}, diagnostics={:?}",
        manager.diagnostics().collect::<Vec<_>>()
    );
    assert!(
        reasons[&fixture.tank_two].starts_with("npc-3-"),
        "reasons={reasons:?}, diagnostics={:?}",
        manager.diagnostics().collect::<Vec<_>>()
    );
    assert!(reasons[&fixture.tank_one].ends_with("-2"));
    assert!(reasons[&fixture.tank_two].ends_with("-2"));

    let campaign_id = fixture.simulation.campaign_id().as_str();
    let soul_path = root
        .path()
        .join("npcs")
        .join(campaign_id)
        .join("3")
        .join("SOUL.md");
    fs::write(&soul_path, "# 個体編集\nreload後も維持\n").unwrap();
    let edited_path = root
        .path()
        .join("npcs")
        .join(campaign_id)
        .join("3")
        .join("behavior.lua");
    let edited_script = "return { decide = function(context, state) state = state or {}; local calls = (state.calls or 0) + 1; return { decision = { movement = { kind = \"stop\" }, reason = \"edited-\" .. context.character.character_id .. \"-\" .. calls }, state = { calls = calls } } end }\n";
    fs::write(&edited_path, edited_script).unwrap();

    let preserved_path = root
        .path()
        .join("npcs")
        .join(campaign_id)
        .join("2")
        .join("behavior.lua");
    fs::write(&preserved_path, "return { decide = function( ").unwrap();
    manager.reload().unwrap();

    for _ in 0..4 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &fixture.spatial,
                &mut manager,
            )
            .unwrap();
    }
    let reasons = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .map(|action| (action.actor(), action.reason().to_owned()))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(reasons[&fixture.tank_one], "npc-2-4");
    assert!(reasons[&fixture.tank_two].starts_with("edited-3-"));
    let reload_diagnostic = manager
        .diagnostics()
        .find(|diagnostic| diagnostic.actor_id.as_deref() == Some("2"))
        .expect("failed personal reload should be diagnosed");
    assert!(reload_diagnostic.error.contains("source revision"));
    assert!(
        reload_diagnostic
            .error
            .contains("preserving active revision")
    );

    let recovered_script = "return { decide = function(context, state) state = state or {}; local calls = (state.calls or 0) + 1; return { decision = { movement = { kind = \"stop\" }, reason = \"recovered-\" .. context.character.character_id .. \"-\" .. calls }, state = { calls = calls } } end }\n";
    fs::write(&preserved_path, recovered_script).unwrap();
    manager.reload().unwrap();
    for _ in 0..4 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &fixture.spatial,
                &mut manager,
            )
            .unwrap();
    }
    let reasons = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .map(|action| (action.actor(), action.reason().to_owned()))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(reasons[&fixture.tank_one], "recovered-2-2");
    assert_eq!(fs::read_to_string(edited_path).unwrap(), edited_script);
    assert_eq!(
        fs::read_to_string(soul_path).unwrap(),
        "# 個体編集\nreload後も維持\n"
    );
}

#[test]
fn individual_personality_profile_override_is_validated_and_applied_only_to_that_character() {
    let mut fixture = individual_npc_fixture();
    let root = TempRoot::new();
    write_individual_npc_templates(&root);
    let custom_behavior = "return { decide = function(context, state) return { decision = { reason = 'mastery-' .. context.personality.mastery }, state = state } end }\n";
    root.write("npc_templates/tank/behavior.lua", custom_behavior);
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();

    fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &fixture.spatial,
            &mut manager,
        )
        .unwrap();

    let personal_profile = root
        .path()
        .join("npcs")
        .join(fixture.simulation.campaign_id().as_str())
        .join("2")
        .join("profile.toml");
    let mut profile = fs::read_to_string(&personal_profile).unwrap();
    profile.push_str("\n[personality_override]\nmastery = 21\n");
    fs::write(personal_profile, profile).unwrap();
    manager.reload().unwrap();

    for _ in 0..5 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &fixture.spatial,
                &mut manager,
            )
            .unwrap();
    }
    let actions = fixture.simulation.npc_actions();
    let reason_for = |actor| {
        actions
            .iter()
            .find(|action| action.actor() == actor)
            .unwrap()
            .reason()
    };
    assert_eq!(reason_for(fixture.tank_one), "mastery-21");
    assert_eq!(reason_for(fixture.tank_two), "mastery-90");

    let profile_path = root
        .path()
        .join("npcs")
        .join(fixture.simulation.campaign_id().as_str())
        .join("2")
        .join("profile.toml");
    let invalid_profile = fs::read_to_string(&profile_path)
        .unwrap()
        .replace("mastery = 21", "mastery = 101");
    fs::write(profile_path, invalid_profile).unwrap();
    manager.reload().unwrap();
    for _ in 0..5 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &fixture.spatial,
                &mut manager,
            )
            .unwrap();
    }
    let actions = fixture.simulation.npc_actions();
    let reason_for = |actor| {
        actions
            .iter()
            .find(|action| action.actor() == actor)
            .unwrap()
            .reason()
    };
    assert_eq!(reason_for(fixture.tank_one), "mastery-21");
    assert_eq!(reason_for(fixture.tank_two), "mastery-90");
    assert!(manager.diagnostics().any(|diagnostic| {
        diagnostic.actor_id.as_deref() == Some("2")
            && diagnostic.error.contains("between 0 and 100")
            && diagnostic.error.contains("preserving active revision")
    }));
}

#[test]
fn npc_growth_source_reloads_independently_and_keeps_previous_growth_on_invalid_candidate() {
    let mut fixture = individual_npc_fixture();
    let root = TempRoot::new();
    write_individual_npc_templates(&root);
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    for _ in 0..4 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &fixture.spatial,
                &mut manager,
            )
            .unwrap();
    }

    let actor = fixture.tank_one;
    let campaign_id = fixture.simulation.campaign_id().as_str();
    let individual_root = root.path().join("npcs").join(campaign_id).join("2");
    let growth_path = individual_root.join("growth.lua");
    let behavior_path = individual_root.join("behavior.lua");
    let prior_growth_revision = manager.active_growth_revision(actor).unwrap().to_owned();

    let edited_behavior = "return { decide = function(context, state) state = state or {}; local calls = (state.calls or 0) + 1; return { decision = { movement = { kind = \"stop\" }, reason = \"growth-independent-\" .. context.character.character_id .. \"-\" .. calls }, state = { calls = calls } } end }\n";
    fs::write(&behavior_path, edited_behavior).unwrap();
    fs::write(&growth_path, "return { decide_growth = function( ").unwrap();
    manager.reload().unwrap();
    assert_eq!(
        manager.active_growth_revision(actor),
        Some(prior_growth_revision.as_str())
    );
    assert!(
        manager
            .active_growth_revision(fixture.tank_two)
            .is_some_and(|revision| !revision.is_empty())
    );

    for _ in 0..4 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &fixture.spatial,
                &mut manager,
            )
            .unwrap();
    }
    let reason = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == actor)
        .unwrap()
        .reason()
        .to_owned();
    assert!(reason.starts_with("growth-independent-2-"));
    assert_eq!(
        manager.active_growth_revision(actor),
        Some(prior_growth_revision.as_str())
    );

    let context = fixture
        .simulation
        .growth_context(
            &fixture.content,
            actor,
            healer_duty_core::GrowthDomain::Stats,
        )
        .unwrap();
    assert_eq!(
        manager.decide_growth(&context).unwrap(),
        GrowthDecision::Wait
    );

    fs::write(&behavior_path, "return { decide = function( ").unwrap();
    fs::write(
        &growth_path,
        "return { decide_growth = function(context, state) return { decision = { kind = \"wait\" }, state = state } end }\n",
    )
    .unwrap();
    manager.reload().unwrap();
    assert_ne!(
        manager.active_growth_revision(actor),
        Some(prior_growth_revision.as_str())
    );
    for _ in 0..4 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &fixture.spatial,
                &mut manager,
            )
            .unwrap();
    }
    let reason = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == actor)
        .unwrap()
        .reason()
        .to_owned();
    assert!(reason.starts_with("growth-independent-2-"));
    assert!(manager.diagnostics().any(|diagnostic| {
        diagnostic.actor_id.as_deref() == Some("2")
            && diagnostic.error.contains("preserving active revision")
    }));
}

#[test]
fn invalid_growth_template_does_not_fallback_npc_behavior() {
    let root = TempRoot::new();
    write_repository_npc_routines(&root);
    root.write(
        "npc_templates/tank/growth.lua",
        "return { decide_growth = function( ",
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = individual_npc_fixture();

    for _ in 0..4 {
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &fixture.spatial,
                &mut manager,
            )
            .unwrap();
    }

    let routed_actions = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .filter(|action| action.actor() == fixture.tank_one || action.actor() == fixture.tank_two)
        .collect::<Vec<_>>();
    assert_eq!(manager.routed_npc_instance_count(), 2);
    assert_eq!(routed_actions.len(), 2);
    let diagnostics = manager.diagnostics().collect::<Vec<_>>();
    assert_eq!(diagnostics.len(), 2, "diagnostics={diagnostics:?}");
    assert!(diagnostics.iter().all(|diagnostic| {
        diagnostic.error.contains("growth") && diagnostic.error.contains("behavior remains active")
    }));
    assert_eq!(
        fs::read_to_string(
            root.path()
                .join("npcs")
                .join(fixture.simulation.campaign_id().as_str())
                .join("2")
                .join("growth.lua")
        )
        .unwrap(),
        "return { decide_growth = function( "
    );
}

#[test]
fn invalid_personal_file_falls_back_only_for_that_character_and_campaigns_are_isolated() {
    let root = TempRoot::new();
    write_repository_npc_routines(&root);
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();

    let first = individual_npc_fixture();
    let mut first_simulation = first.simulation;
    first_simulation
        .advance_autonomous_combat_tick_with_provider(
            &first.content,
            &[],
            &first.los,
            &first.spatial,
            &mut manager,
        )
        .unwrap();
    let first_campaign = first_simulation.campaign_id().as_str().to_owned();
    let second = individual_npc_fixture();
    let mut second_simulation = second.simulation;
    second_simulation.set_campaign_id(
        healer_duty_core::CampaignId::parse("0123456789abcdef0123456789abcdef").unwrap(),
    );
    manager.clear_instances();
    second_simulation
        .advance_autonomous_combat_tick_with_provider(
            &second.content,
            &[],
            &second.los,
            &second.spatial,
            &mut manager,
        )
        .unwrap();
    let second_campaign = second_simulation.campaign_id().as_str().to_owned();
    assert_ne!(first_campaign, second_campaign);
    assert!(
        root.path()
            .join("npcs")
            .join(&first_campaign)
            .join("2")
            .exists()
    );
    assert!(
        root.path()
            .join("npcs")
            .join(&second_campaign)
            .join("2")
            .exists()
    );

    let invalid_path = root
        .path()
        .join("npcs")
        .join(&first_campaign)
        .join("2")
        .join("behavior.lua");
    fs::write(&invalid_path, "return { decide = function( ").unwrap();
    manager.clear_instances();
    manager.reload().unwrap();
    for _ in 0..10 {
        first_simulation
            .advance_autonomous_combat_tick_with_provider(
                &first.content,
                &[],
                &first.los,
                &first.spatial,
                &mut manager,
            )
            .unwrap();
    }
    assert_eq!(manager.routed_npc_instance_count(), 1);
    assert!(manager.metrics().calls > 0);
    let failures = manager.diagnostics().collect::<Vec<_>>();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].actor_id.as_deref(), Some("2"));
    manager.clear_instances();
    assert_eq!(manager.routed_npc_instance_count(), 0);
    assert_eq!(manager.status().unwrap().assigned_instance_count, 0);
    assert_eq!(manager.metrics().calls, 0);
    assert!(manager.diagnostics().next().is_none());
}

#[test]
fn repository_npc_templates_run_real_role_policy_through_core_tick() {
    let root = TempRoot::new();
    write_repository_npc_routines(&root);
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let fixture = individual_npc_fixture();
    let mut lua_simulation = fixture.simulation.clone();
    let mut builtin_simulation = fixture.simulation;
    let mut builtin = BuiltinRoutineProvider;

    lua_simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &fixture.spatial,
            &mut manager,
        )
        .unwrap();
    builtin_simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &fixture.spatial,
            &mut builtin,
        )
        .unwrap();

    let lua_actions = lua_simulation
        .npc_actions()
        .into_iter()
        .filter(|action| action.actor() == fixture.tank_one || action.actor() == fixture.tank_two)
        .collect::<Vec<_>>();
    let builtin_actions = builtin_simulation
        .npc_actions()
        .into_iter()
        .filter(|action| action.actor() == fixture.tank_one || action.actor() == fixture.tank_two)
        .collect::<Vec<_>>();
    assert_eq!(lua_actions.len(), 2);
    assert_eq!(manager.metrics().calls, 2);
    assert_eq!(manager.routed_npc_instance_count(), 2);
    assert!(manager.diagnostics().next().is_none());
    assert_eq!(
        lua_actions
            .iter()
            .map(|action| (
                action.actor(),
                action.request().cloned(),
                action.movement().kind(),
                action.target()
            ))
            .collect::<Vec<_>>(),
        builtin_actions
            .iter()
            .map(|action| (
                action.actor(),
                action.request().cloned(),
                action.movement().kind(),
                action.target()
            ))
            .collect::<Vec<_>>(),
        "Lua role policy should preserve core choice for same seed and input"
    );
}

#[test]
fn repository_npc_templates_route_all_three_roles_and_match_builtin_core_actions() {
    let root = TempRoot::new();
    write_repository_npc_routines(&root);
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();

    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, 5.5).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    simulation.allocate_character_id(player).unwrap();

    let npc_specs = [
        (
            "tank",
            NpcRole::Tank,
            WorldPosition::try_new(0.0, 0.0, 0.0).unwrap(),
            "steadfast_veteran",
        ),
        (
            "melee_dps",
            NpcRole::Melee,
            WorldPosition::try_new(-1.0, 0.0, 0.0).unwrap(),
            "aggressive_striker",
        ),
        (
            "magic_dps",
            NpcRole::Mage,
            WorldPosition::try_new(0.0, 0.0, 6.0).unwrap(),
            "disciplined_mage",
        ),
    ];
    let mut party = vec![player];
    let mut assignments = Vec::new();
    let mut npc_ids = Vec::new();
    for (role_id, role, position, personality) in npc_specs {
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(220, 220),
                Mana::new(140, 140),
                Faction::Ally,
                position,
            )
            .unwrap();
        let assignment =
            NpcAssignment::new(actor, role, Some(player)).with_personality_profile_id(personality);
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::PartyMember, role_id, role_id),
                Some(assignment.clone()),
            )
            .unwrap();
        simulation.allocate_character_id(actor).unwrap();
        party.push(actor);
        assignments.push(assignment);
        npc_ids.push(actor);
    }
    let mut enemies = Vec::new();
    for index in 0..8 {
        let enemy = simulation
            .spawn_entity_with_state(
                Health::new(1_000, 1_000),
                Mana::new(80, 80),
                Faction::Enemy,
                WorldPosition::try_new(6.0 + index as f32, 0.0, -2.0).unwrap(),
            )
            .unwrap();
        let enemy_assignment = NpcAssignment::new(enemy, NpcRole::Enemy, None);
        simulation
            .register_field_actor(
                &content,
                enemy,
                FieldActorIdentity::new(FieldActorKind::Monster, "slime", "Slime"),
                Some(enemy_assignment.clone()),
            )
            .unwrap();
        assignments.push(enemy_assignment);
        enemies.push(enemy);
    }
    simulation
        .start_autonomous_combat_session(&content, &party, &enemies, &assignments)
        .unwrap();

    let mut los = LineOfSightResults::new();
    let all_actors = party
        .iter()
        .copied()
        .chain(enemies.iter().copied())
        .collect::<Vec<_>>();
    for actor in all_actors.iter().copied() {
        for target in all_actors.iter().copied() {
            if actor != target {
                los.clear(actor, target);
            }
        }
    }
    let mut spatial = NpcSpatialSnapshot::new();
    for actor in &npc_ids {
        let actor_position = simulation.world().entity(*actor).unwrap().position();
        for (enemy_index, target) in enemies.iter().enumerate() {
            let target_position = simulation.world().entity(*target).unwrap().position();
            let candidates = (0..13)
                .map(|candidate_index| {
                    let offset = candidate_index as f32 * 0.04;
                    let position = WorldPosition::try_new(
                        target_position.x() + offset,
                        target_position.y(),
                        target_position.z() + enemy_index as f32 * 0.02,
                    )
                    .unwrap();
                    NpcSpatialCandidate::new(
                        position,
                        true,
                        actor_position.distance_to(position),
                        LineOfSight::Clear,
                    )
                })
                .collect();
            spatial.set_candidates(*actor, *target, candidates);
        }
    }

    let mut lua_simulation = simulation.clone();
    let mut builtin_simulation = simulation;
    let mut builtin = BuiltinRoutineProvider;
    let lua_result = lua_simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut manager)
        .unwrap();
    builtin_simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut builtin)
        .unwrap();

    let action_signature = |simulation: &Simulation| {
        simulation
            .npc_actions()
            .into_iter()
            .filter(|action| npc_ids.contains(&action.actor()))
            .map(|action| {
                (
                    action.actor(),
                    action.request().cloned(),
                    action.movement().kind(),
                    action.target(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        action_signature(&lua_simulation),
        action_signature(&builtin_simulation)
    );
    assert!(
        lua_result.failures().is_empty(),
        "ordinary NPC behavior projection should stay within the candidate budget for a multi-target session: {:?}",
        lua_result.failures()
    );
    assert_eq!(manager.metrics().calls, 3);
    assert_eq!(manager.routed_npc_instance_count(), 3);
    assert!(manager.diagnostics().next().is_none());
}

fn registered_monster_fixture(
    definition_id: &str,
) -> (
    ContentPack,
    Simulation,
    EntityId,
    EntityId,
    LineOfSightResults,
) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(150, 150),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, 0.5).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    let monster = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(60, 60),
            Faction::Enemy,
            WorldPosition::try_new(0.5, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
            Some(NpcAssignment::new(tank, NpcRole::Tank, Some(player))),
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            monster,
            FieldActorIdentity::new(FieldActorKind::Monster, definition_id, "試験モンスター"),
            Some(NpcAssignment::new(monster, NpcRole::Enemy, None)),
        )
        .unwrap();
    simulation
        .start_autonomous_combat_session(
            &content,
            &[player, tank],
            &[monster],
            &[
                NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
                NpcAssignment::new(monster, NpcRole::Enemy, None),
            ],
        )
        .unwrap();
    let mut los = LineOfSightResults::new();
    for (source, target) in [
        (player, monster),
        (tank, monster),
        (monster, player),
        (monster, tank),
    ] {
        los.clear(source, target);
    }
    (content, simulation, player, monster, los)
}

fn registered_monster_pack_fixture(
    definitions: &[&str],
) -> (ContentPack, Simulation, Vec<EntityId>, LineOfSightResults) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(150, 150),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(0.0, 0.0, 0.5).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            tank,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "Tank"),
            Some(NpcAssignment::new(tank, NpcRole::Tank, Some(player))),
        )
        .unwrap();
    let mut monsters = Vec::new();
    let mut assignments = vec![NpcAssignment::new(tank, NpcRole::Tank, Some(player))];
    for (index, definition_id) in definitions.iter().enumerate() {
        let x = 0.5 + index as f32 * 0.25;
        let monster = simulation
            .spawn_entity_with_state(
                Health::new(1_000, 1_000),
                Mana::new(100, 100),
                Faction::Enemy,
                WorldPosition::try_new(x, 0.0, 0.0).unwrap(),
            )
            .unwrap();
        let assignment = NpcAssignment::new(monster, NpcRole::Enemy, None);
        simulation
            .register_field_actor(
                &content,
                monster,
                FieldActorIdentity::new(FieldActorKind::Monster, *definition_id, *definition_id),
                Some(assignment.clone()),
            )
            .unwrap();
        monsters.push(monster);
        assignments.push(assignment);
    }
    simulation
        .start_autonomous_combat_session(&content, &[player, tank], &monsters, &assignments)
        .unwrap();
    let mut los = LineOfSightResults::new();
    for monster in &monsters {
        for target in [player, tank] {
            los.clear(*monster, target);
            los.clear(target, *monster);
        }
    }
    (content, simulation, monsters, los)
}

#[test]
fn manifest_definition_route_runs_lua_for_monster_without_manual_actor_assignment() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"monster.slime\"\nkind=\"behavior\"\npath=\"monsters/slime.lua\"\ndefinition_id=\"slime\"\n",
    );
    root.write(
        "monsters/slime.lua",
        r#"return { decide = function(ctx)
          return { decision = { target_id = ctx.threat_target_id, movement = { kind = "stop" }, reason = "lua-route:" .. ctx.monster_definition_id } }
        end }"#,
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let (content, mut simulation, _player, monster, los) = registered_monster_fixture("slime");
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();

    simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut manager)
        .unwrap();

    let action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == monster)
        .unwrap();
    assert_eq!(action.reason(), "lua-route:slime");
    assert!(manager.metrics().calls > 0);
    assert_eq!(manager.routed_monster_instance_count(), 1);
    assert!(manager.retire_monster_actor(monster));
    assert_eq!(manager.routed_monster_instance_count(), 0);
}

#[test]
fn missing_or_invalid_monster_root_keeps_core_behavior_on_builtin_provider() {
    for invalid_manifest in [false, true] {
        let root = TempRoot::new();
        let routine_root = if invalid_manifest {
            root.write("manifest.toml", "schema_version=1\napi_version=999\n");
            root.path().to_path_buf()
        } else {
            root.path().join("missing-root")
        };
        let mut manager = RoutineManager::new(&routine_root);
        assert!(
            manager.activate().is_err(),
            "invalid_manifest={invalid_manifest}"
        );

        let (content, mut simulation, _player, monster, los) = registered_monster_fixture("slime");
        let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        assert!(result.failures().is_empty(), "{invalid_manifest:?}");
        assert_eq!(manager.metrics().calls, 0);
        assert_eq!(manager.routed_monster_instance_count(), 0);
        let action = simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == monster)
            .unwrap();

        let (builtin_content, mut builtin_simulation, _, builtin_monster, builtin_los) =
            registered_monster_fixture("slime");
        let mut builtin = BuiltinRoutineProvider;
        builtin_simulation
            .advance_autonomous_combat_tick_with_provider(
                &builtin_content,
                &[],
                &builtin_los,
                &spatial,
                &mut builtin,
            )
            .unwrap();
        let builtin_action = builtin_simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == builtin_monster)
            .unwrap();
        assert_eq!(
            action, builtin_action,
            "invalid_manifest={invalid_manifest}"
        );
    }
}

#[test]
fn repository_default_manifest_compiles_five_species_routines_and_shared_module() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../routines");
    let mut manager = RoutineManager::new(root);
    let validation = manager.validate().unwrap();
    assert_eq!(validation.routine_count, 15);
    assert_eq!(validation.common_module_count, 3);
    manager.activate().unwrap();
}

#[test]
fn repository_default_species_routines_run_for_all_four_monsters_and_guardian() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../routines");
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    for definition_id in [
        "slime",
        "forest_wolf",
        "poison_spider",
        "forest_caster",
        "forest_guardian",
    ] {
        let mut manager = RoutineManager::new(&root);
        manager.activate().unwrap();
        let (content, mut simulation, _player, monster, los) =
            registered_monster_fixture(definition_id);
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        assert!(result.failures().is_empty(), "{definition_id}");
        assert_eq!(
            manager.routed_monster_instance_count(),
            1,
            "{definition_id}"
        );
        assert!(manager.metrics().calls > 0, "{definition_id}");
        let action = simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == monster)
            .unwrap();
        assert_eq!(
            action.reason(),
            format!("{definition_id}:lua_combat_policy"),
            "{definition_id}"
        );
    }
}

#[test]
fn repository_slime_routine_uses_reachable_candidates_to_approach_an_out_of_range_target() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../routines");
    let mut manager = RoutineManager::new(root);
    manager.activate().unwrap();
    let (content, mut simulation, _player, monster, mut los) = registered_monster_fixture("slime");
    let target = simulation.threat_target(monster).unwrap();
    let monster_position = WorldPosition::ZERO;
    let target_position = WorldPosition::try_new(0.0, 0.0, 8.0).unwrap();
    let candidate_position = WorldPosition::try_new(0.0, 0.0, 7.0).unwrap();
    simulation
        .commit_space_positions(&[(monster, monster_position), (target, target_position)])
        .unwrap();
    los.clear(monster, target);
    let mut spatial = NpcSpatialSnapshot::new();
    spatial.set_candidates(
        monster,
        target,
        vec![NpcSpatialCandidate::new(
            candidate_position,
            true,
            1.0,
            LineOfSight::Clear,
        )],
    );

    let result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut manager)
        .unwrap();

    assert!(result.failures().is_empty(), "{:?}", result.failures());
    let action = simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == monster)
        .unwrap();
    assert_eq!(action.reason(), "slime:lua_combat_policy");
    assert_eq!(
        action.movement().kind(),
        healer_duty_core::NpcMovementKind::Approach
    );
    assert_eq!(action.movement().target(), Some(target));
    assert_eq!(action.movement().destination(), Some(candidate_position));
    assert!(manager.diagnostics().next().is_none());
}

#[test]
fn routed_instances_are_released_across_respawn_cycles_without_exceeding_cap() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../routines");
    let mut manager = RoutineManager::new(root);
    manager.activate().unwrap();
    let definitions = vec!["slime"; 24];
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();

    for cycle in 0..3 {
        let (content, mut simulation, monsters, los) =
            registered_monster_pack_fixture(&definitions);
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        assert!(result.failures().is_empty(), "cycle {cycle}");
        assert_eq!(manager.routed_monster_instance_count(), 24, "cycle {cycle}");
        assert!(manager.routed_monster_instance_count() <= 24);

        for actor in monsters {
            assert!(
                simulation.despawn_entity(actor),
                "cycle {cycle}, actor {actor:?}"
            );
            assert!(
                manager.retire_monster_actor(actor),
                "cycle {cycle}, actor {actor:?}"
            );
        }
        assert_eq!(manager.routed_monster_instance_count(), 0, "cycle {cycle}");
    }
}

#[test]
fn routed_species_keep_actor_local_state_and_reload_only_changed_species() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"monster.slime\"\nkind=\"behavior\"\npath=\"monsters/slime.lua\"\ndefinition_id=\"slime\"\n\n[[routines]]\nid=\"monster.wolf\"\nkind=\"behavior\"\npath=\"monsters/wolf.lua\"\ndefinition_id=\"forest_wolf\"\n",
    );
    let scripted = |label: &str| {
        format!(
            r#"return {{ decide = function(ctx, state)
              local count = ((state and state.count) or 0) + 1
              return {{ state = {{ count = count }}, decision = {{ combat = {{ kind = "use_skill", skill_id = "{label}_" .. tostring(count), target_id = ctx.threat_target_id }}, movement = {{ kind = "stop" }}, reason = "{label}:" .. ctx.monster_definition_id .. ":" .. tostring(count) }} }}
            end }}"#
        )
    };
    root.write("monsters/slime.lua", &scripted("old"));
    root.write("monsters/wolf.lua", &scripted("wolf"));
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let (content, mut simulation, monsters, los) =
        registered_monster_pack_fixture(&["slime", "slime", "forest_wolf"]);
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let first_result = simulation
        .advance_autonomous_combat_tick_with_provider(&content, &[], &los, &spatial, &mut manager)
        .unwrap();
    assert_eq!(manager.routed_monster_instance_count(), 3);
    assert!(first_result.failures().is_empty());
    for (actor, expected) in monsters.iter().zip(["old_1", "old_1", "wolf_1"]) {
        assert!(
            first_result
                .tick_result()
                .combat_rejections()
                .iter()
                .any(|rejection| rejection.actor() == *actor
                    && rejection.skill_id() == Some(expected))
        );
    }

    root.write("monsters/slime.lua", &scripted("new"));
    manager.reload().unwrap();
    let mut reloaded_skill_ids = Vec::new();
    for _ in 0..8 {
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        reloaded_skill_ids.extend(result.tick_result().combat_rejections().iter().filter_map(
            |rejection| {
                let actor = rejection.actor();
                let skill = rejection.skill_id()?;
                monsters.contains(&actor).then(|| (actor, skill.to_owned()))
            },
        ));
    }
    assert!(
        reloaded_skill_ids
            .iter()
            .any(|(actor, skill)| *actor == monsters[0] && skill.starts_with("new_"))
    );
    assert!(
        reloaded_skill_ids
            .iter()
            .any(|(actor, skill)| *actor == monsters[1] && skill.starts_with("new_"))
    );
    assert!(
        reloaded_skill_ids
            .iter()
            .any(|(actor, skill)| *actor == monsters[2] && skill.starts_with("wolf_"))
    );
    assert!(
        !reloaded_skill_ids
            .iter()
            .any(|(actor, skill)| *actor == monsters[2] && skill.starts_with("new_"))
    );
    assert_eq!(manager.routed_monster_instance_count(), 3);
}

#[test]
fn active_lua_provider_returns_host_bound_combat_request_in_normal_core_tick() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[modules]]\nid=\"common.prefix\"\npath=\"common/prefix.lua\"\n\n[[modules]]\nid=\"common.reason\"\npath=\"common/reason.lua\"\nrequires=[\"common.prefix\"]\n\n[[routines]]\nid=\"test.tank\"\nkind=\"behavior\"\npath=\"npc/tank.lua\"\nmodules=[\"common.reason\"]\n",
    );
    root.write("common/prefix.lua", "return { value = 'lua ' }");
    root.write(
        "common/reason.lua",
        "local common = ...; return { message = common['common.prefix'].value .. 'provider' }",
    );
    root.write(
        "npc/tank.lua",
        r#"return {
          decide = function(ctx)
            local target = nil
            for _, entity in ipairs(ctx.entities) do
              if entity.faction == "enemy" and entity.alive then target = entity.id end
            end
            return { decision = {
              combat = { kind = "use_skill", skill_id = "taunt", target_id = target },
              movement = { kind = "stop" },
              reason = ctx.common["common.reason"].message
            } }
          end
        }"#,
    );

    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &spatial,
            &mut manager,
        )
        .unwrap();

    let action = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == fixture.tank)
        .unwrap();
    assert!(matches!(
        action.request(),
        Some(healer_duty_core::CombatRequest::UseSkill {
            actor,
            target,
            skill_id,
            ..
        })
            if *actor == fixture.tank && *target == fixture.enemy && skill_id == "taunt"
    ));
    assert_eq!(action.reason(), "lua provider");
    assert!(
        result.failures().is_empty(),
        "failures={:?}; diagnostics={:?}",
        result.failures(),
        manager.diagnostics().collect::<Vec<_>>()
    );
}

#[test]
fn identical_lua_provider_inputs_repeat_the_same_core_tick_decision() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        r#"return { decide = function(ctx)
          local target
          for _, entity in ipairs(ctx.entities) do
            if entity.faction == "enemy" and entity.alive then target = entity.id end
          end
          return { decision = {
            combat = { kind = "use_skill", skill_id = "taunt", target_id = target },
            movement = { kind = "stop" },
            reason = "tick=" .. tostring(ctx.tick) .. ";target=" .. tostring(target)
          } }
        end }"#,
    );

    let mut repeated = Vec::new();
    for _ in 0..3 {
        let mut manager = RoutineManager::new(root.path());
        manager.activate().unwrap();
        let mut fixture = tick_fixture();
        manager.assign_behavior(fixture.tank, "test.tank").unwrap();
        let result = fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &NpcSpatialSnapshot::with_generated_candidate_fallback(),
                &mut manager,
            )
            .unwrap();
        assert!(result.failures().is_empty());
        repeated.push(fixture.simulation.npc_actions());
    }
    assert!(repeated.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn failed_lua_runtime_falls_back_and_unassigned_actor_uses_builtin() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        "return { decide = function(ctx) while true do end end }",
    );

    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &spatial,
            &mut manager,
        )
        .unwrap();

    assert!(
        result.failures().iter().any(|failure| {
            failure.actor() == Some(fixture.tank)
                && failure.kind() == healer_duty_core::RoutineFailureKind::ProviderError
        }),
        "failures={:?}; diagnostics={:?}; actions={:?}",
        result.failures(),
        manager.diagnostics().collect::<Vec<_>>(),
        fixture.simulation.npc_actions()
    );
    assert_eq!(manager.status().unwrap().quarantined_actors, 0);
    assert!(manager.diagnostics().count() > 0);

    let mut builtin_fixture = tick_fixture();
    let mut builtin = BuiltinRoutineProvider;
    builtin_fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &builtin_fixture.content,
            &[],
            &builtin_fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut builtin,
        )
        .unwrap();
    assert_eq!(
        fixture.simulation.npc_actions(),
        builtin_fixture.simulation.npc_actions()
    );
}

#[test]
fn unassigned_routines_match_the_legacy_builtin_provider() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        "return { decide = function(ctx) return { decision = { reason = 'unused' } } end }",
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();

    let mut builtin_fixture = tick_fixture();
    let mut builtin = BuiltinRoutineProvider;
    builtin_fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &builtin_fixture.content,
            &[],
            &builtin_fixture.los,
            &spatial,
            &mut builtin,
        )
        .unwrap();
    let expected = builtin_fixture.simulation.npc_actions();

    let mut unassigned_fixture = tick_fixture();
    unassigned_fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &unassigned_fixture.content,
            &[],
            &unassigned_fixture.los,
            &spatial,
            &mut manager,
        )
        .unwrap();
    assert_eq!(unassigned_fixture.simulation.npc_actions(), expected);
    assert_eq!(manager.metrics().calls, 0);
}

#[test]
fn decoded_unknown_skill_is_a_normal_core_rejection_not_a_provider_error() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        r#"return { decide = function(ctx, state)
          local count = ((state and state.count) or 0) + 1
          local target
          for _, entity in ipairs(ctx.entities) do
            if entity.faction == "enemy" then target = entity.id end
          end
          return {
            state = { count = count },
            decision = {
              combat = { kind = "use_skill", skill_id = "not_a_real_skill", target_id = target },
              movement = { kind = "stop" },
              reason = tostring(count)
            }
          }
        end }"#,
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    assert!(result.failures().is_empty());
    assert!(
        result
            .tick_result()
            .combat_rejections()
            .iter()
            .any(|rejection| {
                rejection.actor() == fixture.tank
                    && rejection.reason() == healer_duty_core::CombatRejectionReason::UnknownSkill
            })
    );
    assert_eq!(
        fixture
            .simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == fixture.tank)
            .unwrap()
            .reason(),
        "1"
    );
    assert_eq!(manager.diagnostics().count(), 0);

    let mut second_fixture = tick_fixture();
    let second_result = second_fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &second_fixture.content,
            &[],
            &second_fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    assert!(second_result.failures().is_empty());
    assert!(
        second_result
            .tick_result()
            .combat_rejections()
            .iter()
            .any(|rejection| rejection.reason()
                == healer_duty_core::CombatRejectionReason::UnknownSkill)
    );
    assert_eq!(
        second_fixture
            .simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == second_fixture.tank)
            .unwrap()
            .reason(),
        "2"
    );
    assert_eq!(manager.diagnostics().count(), 0);
}

#[test]
fn combat_refusal_for_insufficient_mana_remains_core_owned() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        r#"return { decide = function(ctx)
          local target
          for _, entity in ipairs(ctx.entities) do
            if entity.faction == "enemy" then target = entity.id end
          end
          return { decision = {
            combat = { kind = "use_skill", skill_id = "taunt", target_id = target },
            movement = { kind = "stop" }
          } }
        end }"#,
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture_with_mana(Mana::new(0, 100));
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    assert!(result.failures().is_empty());
    assert!(
        result
            .tick_result()
            .combat_rejections()
            .iter()
            .any(|rejection| {
                rejection.actor() == fixture.tank
                    && rejection.reason() == healer_duty_core::CombatRejectionReason::NotEnoughMana
            }),
        "rejections={:?}; actions={:?}; status={:?}",
        result.tick_result().combat_rejections(),
        fixture.simulation.npc_actions(),
        fixture.simulation.combat_status(fixture.tank)
    );
    assert_eq!(manager.diagnostics().count(), 0);
}

#[test]
fn known_but_unavailable_skill_is_an_invalid_decision_not_a_runtime_failure() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        r#"return { decide = function(ctx)
          local target
          for _, entity in ipairs(ctx.entities) do
            if entity.faction == "enemy" then target = entity.id end
          end
          return { decision = {
            combat = { kind = "use_skill", skill_id = "quick_heal", target_id = target },
            movement = { kind = "stop" }
          } }
        end }"#,
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(fixture.tank)
            && failure.kind() == healer_duty_core::RoutineFailureKind::InvalidDecision
    }));
    assert!(result.tick_result().combat_rejections().is_empty());
    assert_eq!(manager.diagnostics().count(), 0);
}

#[test]
fn sandbox_hides_ambient_libraries_time_random_and_unprotected_globals() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        r#"return { decide = function(ctx)
          local names = { "os", "io", "debug", "package", "require", "load", "dofile",
            "loadfile", "coroutine", "pcall", "xpcall", "ffi", "_G" }
          local values = {}
          for _, name in ipairs(names) do values[#values + 1] = type(_ENV[name]) end
          values[#values + 1] = type(math.random)
          values[#values + 1] = type(string.dump)
          values[#values + 1] = type(string.byte)
          values[#values + 1] = type(string.char)
          values[#values + 1] = type(utf8.codepoint)
          values[#values + 1] = type(table.sort)
          values[#values + 1] = type(table.pack)
          values[#values + 1] = type(table.unpack)
          return { decision = { reason = table.concat(values, ":") } }
        end }"#,
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    let action = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == fixture.tank)
        .unwrap();
    assert_eq!(action.reason(), vec!["nil"; 21].join(":"));
    assert!(manager.diagnostics().next().is_none());
}

#[test]
fn string_methods_use_the_same_allowlist_and_c_library_bounds_as_the_library_table() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        r#"return { decide = function(ctx)
          return { decision = { reason =
            type(("x").dump) .. ":" .. type(("x").gsub) .. ":" ..
            type(("x").len) .. ":" .. tostring(("ab"):len() == 2) .. ":" ..
            tostring(("ab"):sub(2) == "b") .. ":" .. tostring(("x"):rep(2) == "xx")
          } }
        end }"#,
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    let action = fixture
        .simulation
        .npc_actions()
        .into_iter()
        .find(|action| action.actor() == fixture.tank)
        .unwrap();
    assert_eq!(action.reason(), "nil:nil:function:true:true:true");

    root.write(
        "npc/tank.lua",
        r#"return { decide = function(ctx)
          return { decision = { reason = ("x"):rep(1025) } }
        end }"#,
    );
    manager.reload().unwrap();
    fixture = tick_fixture();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(fixture.tank)
            && failure.kind() == healer_duty_core::RoutineFailureKind::ProviderError
    }));
    assert!(manager.diagnostics().any(|diagnostic| {
        diagnostic
            .error
            .contains("C library string.rep count exceeds 1024")
    }));
}

#[test]
fn deterministic_pairs_orders_mixed_scalar_keys_across_fresh_lua_states() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        r#"return { decide = function(ctx)
          local values = { z = 1, m = 2, a = 3, [10] = 4, [2] = 5, [1.5] = 8, [false] = 6, [true] = 7 }
          local keys = {}
          for key, _ in pairs(values) do
            keys[#keys + 1] = type(key) .. ":" .. tostring(key)
          end
          return { decision = { reason = table.concat(keys, ",") } }
        end }"#,
    );

    let expected =
        "boolean:false,boolean:true,number:1.5,number:2,number:10,string:a,string:m,string:z";
    for _ in 0..20 {
        let mut manager = RoutineManager::new(root.path());
        manager.activate().unwrap();
        let mut fixture = tick_fixture();
        manager.assign_behavior(fixture.tank, "test.tank").unwrap();
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &NpcSpatialSnapshot::with_generated_candidate_fallback(),
                &mut manager,
            )
            .unwrap();
        let action = fixture
            .simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == fixture.tank)
            .unwrap();
        assert_eq!(action.reason(), expected);
    }
}

#[test]
fn deterministic_pairs_rejects_unsupported_keys_and_oversized_tables() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    let scripts = [
        r#"return { decide = function(ctx)
          local values = {}; values[{}] = "unsupported"
          for _ in pairs(values) do end
          return { decision = {} }
        end }"#,
        r#"return { decide = function(ctx)
          local values = {}; for index = 1, 1025 do values["key" .. index] = index end
          for _ in pairs(values) do end
          return { decision = {} }
        end }"#,
    ];
    let mut manager = RoutineManager::new(root.path());
    for (index, script) in scripts.into_iter().enumerate() {
        root.write("npc/tank.lua", script);
        if index == 0 {
            manager.activate().unwrap();
        } else {
            manager.reload().unwrap();
        }
        let mut fixture = tick_fixture();
        manager.assign_behavior(fixture.tank, "test.tank").unwrap();
        let result = fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &NpcSpatialSnapshot::with_generated_candidate_fallback(),
                &mut manager,
            )
            .unwrap();
        assert!(result.failures().iter().any(|failure| {
            failure.actor() == Some(fixture.tank)
                && failure.kind() == healer_duty_core::RoutineFailureKind::ProviderError
        }));
    }
    let errors = manager
        .diagnostics()
        .map(|diagnostic| diagnostic.error.clone())
        .collect::<Vec<_>>();
    assert!(
        errors
            .iter()
            .any(|error| error.contains("pairs key type table is unsupported"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("pairs table exceeds 1024 entries"))
    );
}

#[test]
fn lua_global_writes_and_oversized_string_repeat_fail_closed() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        "return { decide = function(ctx) transient_global = true; return { decision = {} } end }",
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(fixture.tank)
            && failure.kind() == healer_duty_core::RoutineFailureKind::ProviderError
    }));
    assert!(
        manager
            .diagnostics()
            .any(|diagnostic| { diagnostic.error.contains("global assignment is disabled") })
    );

    root.write(
        "npc/tank.lua",
        "return { decide = function(ctx) return { decision = { reason = string.rep('x', 5000000) } } end }",
    );
    manager.reload().unwrap();
    fixture = tick_fixture();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    assert!(
        result.failures().iter().any(|failure| {
            failure.actor() == Some(fixture.tank)
                && failure.kind() == healer_duty_core::RoutineFailureKind::ProviderError
        }),
        "failures={:?}; diagnostics={:?}; actions={:?}",
        result.failures(),
        manager.diagnostics().collect::<Vec<_>>(),
        fixture.simulation.npc_actions()
    );
    assert!(manager.diagnostics().any(|diagnostic| {
        diagnostic
            .error
            .contains("C library string.rep count exceeds")
    }));
}

#[test]
fn instruction_budget_failure_is_bounded_by_the_100_instruction_hook_quantum() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        "return { decide = function(ctx) while true do end end }",
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    let result = fixture
        .simulation
        .advance_autonomous_combat_tick_with_provider(
            &fixture.content,
            &[],
            &fixture.los,
            &NpcSpatialSnapshot::with_generated_candidate_fallback(),
            &mut manager,
        )
        .unwrap();
    assert!(result.failures().iter().any(|failure| {
        failure.actor() == Some(fixture.tank)
            && failure.kind() == healer_duty_core::RoutineFailureKind::ProviderError
    }));
    let diagnostic = manager.diagnostics().next().unwrap();
    assert!(diagnostic.error.contains("instruction budget exhausted"));
    assert!((50_000..=50_100).contains(&diagnostic.instructions));
}

#[test]
fn library_proxies_reject_direct_and_table_api_mutation() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    let scripts = [
        "return { decide = function(ctx) math.injected = function() end; return { decision = {} } end }",
        "return { decide = function(ctx) table.insert(math, 'random'); return { decision = {} } end }",
    ];
    let mut manager = RoutineManager::new(root.path());
    for (index, script) in scripts.into_iter().enumerate() {
        root.write("npc/tank.lua", script);
        if index == 0 {
            manager.activate().unwrap();
        } else {
            manager.reload().unwrap();
        }
        let mut fixture = tick_fixture();
        manager.assign_behavior(fixture.tank, "test.tank").unwrap();
        let result = fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &NpcSpatialSnapshot::with_generated_candidate_fallback(),
                &mut manager,
            )
            .unwrap();
        assert!(result.failures().iter().any(|failure| {
            failure.actor() == Some(fixture.tank)
                && failure.kind() == healer_duty_core::RoutineFailureKind::ProviderError
        }));
    }
    assert_eq!(manager.diagnostics().count(), 2);
    assert!(
        manager
            .diagnostics()
            .all(|diagnostic| diagnostic.error.contains("standard library is read-only"))
    );
}

#[test]
fn c_library_string_and_table_inputs_are_bounded() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    let scripts = [
        "return { decide = function(ctx) return { decision = { reason = string.rep(string.rep('x', 65), 1024) } } end }",
        "return { decide = function(ctx) local values = {}; for i = 1, 1025 do values[i] = 'x' end; return { decision = { reason = table.concat(values, ',') } } end }",
    ];
    root.write("npc/tank.lua", scripts[0]);
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    for (index, script) in scripts.into_iter().enumerate() {
        if index > 0 {
            root.write("npc/tank.lua", script);
            manager.reload().unwrap();
            fixture = tick_fixture();
        }
        let result = fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &NpcSpatialSnapshot::with_generated_candidate_fallback(),
                &mut manager,
            )
            .unwrap();
        assert!(result.failures().iter().any(|failure| {
            failure.actor() == Some(fixture.tank)
                && failure.kind() == healer_duty_core::RoutineFailureKind::ProviderError
        }));
    }
    let errors = manager
        .diagnostics()
        .map(|diagnostic| diagnostic.error.as_str())
        .collect::<Vec<_>>();
    assert!(
        errors
            .iter()
            .any(|error| error.contains("string.rep output exceeds"))
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("table.concat input exceeds"))
    );
}

#[test]
fn unknown_output_nonfinite_values_cycles_and_stale_tokens_are_rejected() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    let scripts = [
        "return { decide = function(ctx) return { unauthorized = true } end }",
        "return { decide = function(ctx) return { decision = { kind = 'teleport', x = 1 } } end }",
        "return { decide = function(ctx) return { decision = { reason = 0 / 0 } } end }",
        "return { decide = function(ctx) local t = {}; t.self = t; return { state = t, decision = {} } end }",
        "return { decide = function(ctx) local v = string.rep('x', 1024); return { state = {a=v,b=v,c=v,d=v,e=v,f=v,g=v,h=v,i=v,j=v,k=v,l=v,m=v,n=v,o=v,p=v,q=v}, decision = {} } end }",
        "return { decide = function(ctx) local t = {}; local n = t; for i=1,10 do n.child = {}; n = n.child end; return { state = t, decision = {} } end }",
        "return { decide = function(ctx) return { decision = { movement = { kind = 'select_candidate', candidate_id = 'b:2:1:3:0', movement_kind = 'approach' } } } end }",
    ];
    root.write("npc/tank.lua", scripts[0]);
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager
        .assign_behavior(EntityId::from_raw(2), "test.tank")
        .unwrap();
    for script in scripts {
        root.write("npc/tank.lua", script);
        manager.reload().unwrap();
        let mut fixture = tick_fixture();
        let result = fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &NpcSpatialSnapshot::with_generated_candidate_fallback(),
                &mut manager,
            )
            .unwrap();
        assert!(result.failures().iter().any(|failure| {
            failure.actor() == Some(fixture.tank)
                && failure.kind() == healer_duty_core::RoutineFailureKind::ProviderError
        }));
    }
    assert_eq!(manager.diagnostics().count(), scripts.len());
}

#[test]
fn lua_projection_preserves_hp_and_mana_tier_boundaries() {
    let script = r#"return { decide = function(ctx)
      local target
      for _, entity in ipairs(ctx.entities) do
        if entity.faction == "enemy" then target = entity end
      end
      local hp = target.health
      local mp = target.mana
      return { decision = { reason =
        tostring(hp.current_hp ~= nil) .. ":" .. tostring(hp.rounded_percent ~= nil) .. ":" ..
        tostring(mp ~= nil and mp.current_mp ~= nil) .. ":" .. tostring(mp ~= nil and mp.rounded_percent ~= nil) .. ":" ..
        tostring(ctx.perception.entities == nil)
      } }
    end }"#;
    for (sense, mana, expected) in [
        (
            SenseLevel::Untrained,
            ObservationTier::None,
            "false:false:false:false:true",
        ),
        (
            SenseLevel::LifeSense,
            ObservationTier::Basic,
            "false:true:false:true:true",
        ),
        (
            SenseLevel::Precise,
            ObservationTier::Precise,
            "true:false:true:false:true",
        ),
    ] {
        let root = TempRoot::new();
        write_manifest(&root, "npc/tank.lua");
        root.write("npc/tank.lua", script);
        let mut manager = RoutineManager::new(root.path());
        manager.activate().unwrap();
        let mut fixture = tick_fixture();
        fixture
            .simulation
            .set_practice_access(true, &fixture.content);
        fixture
            .simulation
            .set_sense_level(fixture.tank, sense)
            .unwrap();
        fixture
            .simulation
            .set_observation_tier(fixture.tank, PerceptionAxis::Mana, mana)
            .unwrap();
        manager.assign_behavior(fixture.tank, "test.tank").unwrap();
        fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &NpcSpatialSnapshot::with_generated_candidate_fallback(),
                &mut manager,
            )
            .unwrap();
        let action = fixture
            .simulation
            .npc_actions()
            .into_iter()
            .find(|action| action.actor() == fixture.tank)
            .unwrap();
        assert_eq!(action.reason(), expected);
    }
}

#[test]
fn runtime_error_quarantines_after_three_failures_and_reload_releases_it() {
    let root = TempRoot::new();
    write_manifest(&root, "npc/tank.lua");
    root.write(
        "npc/tank.lua",
        "return { decide = function(ctx) while true do end end }",
    );
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let mut fixture = tick_fixture();
    manager.assign_behavior(fixture.tank, "test.tank").unwrap();
    let spatial = NpcSpatialSnapshot::with_generated_candidate_fallback();
    for _ in 0..100 {
        let _ = fixture
            .simulation
            .advance_autonomous_combat_tick_with_provider(
                &fixture.content,
                &[],
                &fixture.los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        if manager.status().unwrap().quarantined_actors > 0 {
            break;
        }
    }
    assert_eq!(manager.status().unwrap().quarantined_actors, 1);
    assert!(manager.diagnostics().any(|diagnostic| {
        diagnostic.kind == healer_duty_routines::RoutineDiagnosticKind::Quarantined
    }));

    let active = manager.status().unwrap().active_revision.unwrap();
    root.write(
        "npc/tank.lua",
        "return { decide = function(ctx) return { decision = { reason = 'reloaded' } } end }",
    );
    let report = manager.reload().unwrap();
    assert_ne!(report.source_revision, active);
    assert_eq!(manager.status().unwrap().quarantined_actors, 0);
}

#[test]
fn growth_state_is_actor_local_failed_results_do_not_commit_and_proposals_are_advisory() {
    let root = TempRoot::new();
    write_growth_manifest(&root, "growth.lua");
    root.write(
        "growth.lua",
        r#"return { decide_growth = function(ctx, state)
          if state == nil then
            return { decision = { kind = "wait" }, state = { calls = 1 } }
          end
          return { decision = { kind = "wait", unexpected = true }, state = { calls = 2 } }
        end }"#,
    );
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let actors = ["routine-player-a", "routine-player-b"].map(|definition_id| {
        let actor = simulation
            .spawn_entity_with_state(
                Health::new(100, 100),
                Mana::new(100, 100),
                Faction::Ally,
                WorldPosition::ZERO,
            )
            .unwrap();
        simulation
            .register_field_actor(
                &content,
                actor,
                FieldActorIdentity::new(FieldActorKind::Player, definition_id, "試験player"),
                None,
            )
            .unwrap();
        actor
    });
    let before = simulation
        .progression_character(actors[0])
        .unwrap()
        .base_stats();
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_growth(actors[0], "test.growth").unwrap();
    manager.assign_growth(actors[1], "test.growth").unwrap();

    assert_eq!(
        simulation
            .evaluate_growth_routine(&content, actors[0], GrowthDomain::Stats, &mut manager)
            .unwrap(),
        Some(GrowthDecision::Wait)
    );
    assert!(matches!(
        simulation.evaluate_growth_routine(&content, actors[0], GrowthDomain::Stats, &mut manager),
        Err(GrowthEvaluationError::Provider(_))
    ));
    assert_eq!(
        simulation
            .evaluate_growth_routine(&content, actors[1], GrowthDomain::Stats, &mut manager)
            .unwrap(),
        Some(GrowthDecision::Wait)
    );
    assert!(matches!(
        simulation.evaluate_growth_routine(&content, actors[0], GrowthDomain::Stats, &mut manager),
        Err(GrowthEvaluationError::Provider(_))
    ));
    assert_eq!(
        simulation
            .progression_character(actors[0])
            .unwrap()
            .base_stats(),
        before
    );
}

#[test]
fn lua_growth_quotes_cumulative_cost_and_waits_when_npc_cannot_afford_a_raise() {
    use healer_duty_core::BaseStat;

    let root = TempRoot::new();
    write_growth_manifest(&root, "growth.lua");
    root.write("growth.lua", r#"return { decide_growth = function(context, state)
        local quote = context.stat_allocations.vit
        if quote.next_cost ~= 2 or quote.affordable_count ~= 19 or quote.affordable_costs[19] ~= 47 then
            error("incorrect projected cumulative cost")
        end
        local count = quote.affordable_count + (state and 1 or 0)
        return { decision = { kind = "allocate_stat", stat = "vit", count = count }, state = { tested = true } }
    end }"#);
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let actor = simulation
        .spawn_entity_with_state(
            Health::new(180, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            actor,
            FieldActorIdentity::new(FieldActorKind::PartyMember, "tank", "試験NPC"),
            Some(NpcAssignment::new(actor, NpcRole::Tank, None)),
        )
        .unwrap();
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_growth(actor, "test.growth").unwrap();
    let before = simulation.progression_character(actor).unwrap().clone();
    assert_eq!(
        simulation
            .evaluate_growth_routine(&content, actor, GrowthDomain::Stats, &mut manager)
            .unwrap(),
        Some(GrowthDecision::AllocateStat {
            stat: BaseStat::Vitality,
            count: 19
        })
    );
    assert_eq!(
        simulation.apply_growth_routine(&content, actor, GrowthDomain::Stats, &mut manager),
        Err(GrowthEvaluationError::InvalidDecision)
    );
    assert_eq!(simulation.progression_character(actor), Some(&before));
    let mut fallback = simulation.clone();
    fallback
        .allocate_base_stat(&content, actor, BaseStat::Vitality, 10)
        .unwrap();
    fallback
        .allocate_base_stat(&content, actor, BaseStat::Agility, 12)
        .unwrap();
    simulation
        .allocate_base_stat(&content, actor, BaseStat::Vitality, 19)
        .unwrap();
    let depleted = simulation.progression_character(actor).unwrap().clone();
    assert_eq!(depleted.unspent_stat_points(), 1);
    root.write(
        "growth.lua",
        include_str!("../../../routines/npc_templates/tank/growth.lua"),
    );
    manager.reload().unwrap();
    assert_eq!(
        fallback
            .apply_growth_routine(&content, actor, GrowthDomain::Stats, &mut manager)
            .unwrap(),
        Some(GrowthDecision::AllocateStat {
            stat: BaseStat::Intelligence,
            count: 1,
        })
    );
    assert_eq!(
        simulation
            .apply_growth_routine(&content, actor, GrowthDomain::Stats, &mut manager)
            .unwrap(),
        Some(GrowthDecision::Wait)
    );
    assert_eq!(simulation.progression_character(actor), Some(&depleted));
}

#[test]
fn external_legacy_mnd_growth_lua_has_no_projection_key_and_its_proposal_is_rejected() {
    let root = TempRoot::new();
    write_growth_manifest(&root, "growth.lua");
    root.write(
        "growth.lua",
        r#"return { decide_growth = function(context, state)
          if context.base_stats.mnd == nil then
            return { decision = { kind = "allocate_stat", stat = "mnd", count = 1 }, state = state }
          end
          return { decision = { kind = "wait" }, state = state }
        end }"#,
    );
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let actor = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            actor,
            FieldActorIdentity::new(
                FieldActorKind::Player,
                "legacy-routine-player",
                "試験player",
            ),
            None,
        )
        .unwrap();
    let before = simulation.progression_character(actor).unwrap().clone();
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_growth(actor, "test.growth").unwrap();

    assert!(matches!(
        simulation.evaluate_growth_routine(&content, actor, GrowthDomain::Stats, &mut manager),
        Err(GrowthEvaluationError::Provider(_))
    ));
    assert_eq!(simulation.progression_character(actor).unwrap(), &before);
}

fn hunting_fixture() -> (ContentPack, Simulation, EntityId, EntityId) {
    let (content, simulation, tank, enemies) = hunting_fixture_with_monsters(&["slime"]);
    (content, simulation, tank, enemies[0])
}

fn hunting_fixture_with_monsters(
    monsters: &[&str],
) -> (ContentPack, Simulation, EntityId, Vec<EntityId>) {
    hunting_fixture_with_monsters_and_tank_hp(monsters, 180)
}

fn hunting_fixture_with_monsters_and_tank_hp(
    monsters: &[&str],
    tank_hp: u32,
) -> (ContentPack, Simulation, EntityId, Vec<EntityId>) {
    let mut source: serde_json::Value =
        serde_json::from_str(include_str!("../../game-core/content/demo.json")).unwrap();
    let region = &mut source["spawn_regions"][0];
    region["maximum_count"] = serde_json::json!(monsters.len());
    region["initial_monsters"] = serde_json::json!(monsters);
    region["monster_cycle"] = serde_json::json!(monsters);
    region["respawn_ticks"] = serde_json::json!(2000);
    let spawn_points = monsters
        .iter()
        .enumerate()
        .map(|(index, _)| {
            serde_json::json!({
                "x": -18.0 + index as f32 * 6.0,
                "y": 0.0,
                "z": -24.0
            })
        })
        .collect::<Vec<_>>();
    region["spawn_points"] = serde_json::json!(spawn_points);
    let content =
        ContentPack::load_json("8nb-lua-party-fixture.json", &source.to_string()).unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-24.0, 0.0, -24.0).unwrap(),
        )
        .unwrap();
    let tank = simulation
        .spawn_entity_with_state(
            Health::new(tank_hp, 180),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-24.0, 0.0, -24.0).unwrap(),
        )
        .unwrap();
    let melee = simulation
        .spawn_entity_with_state(
            Health::new(110, 110),
            Mana::new(0, 0),
            Faction::Ally,
            WorldPosition::try_new(-24.5, 0.0, -24.5).unwrap(),
        )
        .unwrap();
    let mage = simulation
        .spawn_entity_with_state(
            Health::new(120, 120),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::try_new(-23.5, 0.0, -24.5).unwrap(),
        )
        .unwrap();
    simulation
        .configure_npc_roster(
            &content,
            &[
                NpcAssignment::new(tank, NpcRole::Tank, Some(player)),
                NpcAssignment::new(melee, NpcRole::Melee, Some(tank)),
                NpcAssignment::new(mage, NpcRole::Mage, Some(tank)),
            ],
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "healer", "プレイヤー"),
            None,
        )
        .unwrap();
    simulation
        .configure_field_spawns(&content, "forest")
        .unwrap();
    simulation
        .set_field_spawn_candidates("forest", &(0..monsters.len()).collect::<Vec<_>>())
        .unwrap();
    let mut enemy_ids = Vec::new();
    for _ in 0..monsters.len().saturating_add(1) {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
        for event in simulation.take_field_lifecycle_events() {
            if let healer_duty_core::FieldLifecycleEvent::Spawned { actor, .. } = event {
                enemy_ids.push(actor);
            }
        }
        if enemy_ids.len() >= monsters.len() {
            break;
        }
    }
    enemy_ids.sort();
    assert_eq!(enemy_ids.len(), monsters.len());
    simulation
        .set_party_hunting_mode(PartyHuntingMode::Camp)
        .unwrap();
    simulation.set_autonomous_hunting_enabled(true).unwrap();
    (content, simulation, tank, enemy_ids)
}
fn hunting_adapter_inputs(
    simulation: &Simulation,
    content: &ContentPack,
) -> (LineOfSightResults, NpcSpatialSnapshot) {
    let mut los = LineOfSightResults::new();
    let mut spatial = NpcSpatialSnapshot::new();
    for query in simulation.npc_spatial_queries(content) {
        los.clear(query.actor(), query.target());
        let Some(actor_position) = simulation
            .world()
            .entity(query.actor())
            .map(|entity| entity.position())
        else {
            continue;
        };
        spatial.set_candidates(
            query.actor(),
            query.target(),
            query
                .candidates()
                .iter()
                .copied()
                .map(|position| {
                    NpcSpatialCandidate::new(
                        position,
                        true,
                        actor_position.distance_to(position),
                        LineOfSight::Clear,
                    )
                })
                .collect(),
        );
    }
    (los, spatial)
}

#[test]
fn lua_party_routine_chooses_only_a_core_supplied_normal_field_candidate() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.party\"\nkind=\"party\"\npath=\"party.lua\"\n",
    );
    root.write(
        "party.lua",
        r#"return { decide_party = function(ctx)
          local candidate = ctx.candidates[1]
          if candidate == nil then return { decision = { kind = "wait" } } end
          return { decision = { kind = "start_encounter", candidate_id = candidate.candidate_id } }
        end }"#,
    );
    let (content, mut simulation, tank, enemy) = hunting_fixture();
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_party(tank, "test.party").unwrap();
    let mut last_result = None;
    for _ in 0..4 {
        let (los, spatial) = hunting_adapter_inputs(&simulation, &content);
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        assert!(
            result.failures().is_empty(),
            "failures={:?}",
            result.failures()
        );
        last_result = Some(result);
        if simulation.combat_session_summary().is_some() {
            break;
        }
    }
    simulation
        .combat_session_summary()
        .expect("Lua should start a core session");
    assert_eq!(simulation.autonomous_hunting_target(), Some(enemy));
    assert_eq!(manager.metrics().calls, 1);
    assert!(last_result.unwrap().failures().is_empty());
}

#[test]
fn lua_party_wait_keeps_core_hunting_in_search_without_starting_encounter() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.party\"\nkind=\"party\"\npath=\"party.lua\"\n",
    );
    root.write(
        "party.lua",
        "return { decide_party = function(ctx) return { decision = { kind = 'wait' } } end }",
    );
    let (content, mut simulation, tank, _) = hunting_fixture();
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_party(tank, "test.party").unwrap();
    for _ in 0..4 {
        let (los, spatial) = hunting_adapter_inputs(&simulation, &content);
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        assert!(result.failures().is_empty());
        assert!(simulation.combat_session_summary().is_none());
        if manager.metrics().calls > 0 {
            break;
        }
    }
    assert_eq!(manager.metrics().calls, 1);
    assert_eq!(simulation.autonomous_hunting_target(), None);
}

#[test]
fn invalid_lua_party_candidate_falls_back_to_the_builtin_policy() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.party\"\nkind=\"party\"\npath=\"party.lua\"\n",
    );
    root.write(
        "party.lua",
        r#"return { decide_party = function(_context)
          return { decision = { kind = "start_encounter", candidate_id = "p:999:999:999:0" } }
        end }"#,
    );
    let (content, mut simulation, tank, enemy) = hunting_fixture();
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_party(tank, "test.party").unwrap();

    let mut last_failures = Vec::new();
    for _ in 0..4 {
        let (los, spatial) = hunting_adapter_inputs(&simulation, &content);
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        last_failures = result.failures().to_vec();
        if simulation.combat_session_summary().is_some() {
            break;
        }
    }

    assert!(simulation.combat_session_summary().is_some());
    assert_eq!(simulation.autonomous_hunting_target(), Some(enemy));
    assert_eq!(last_failures.len(), 1);
    assert_eq!(
        last_failures[0].kind(),
        healer_duty_core::RoutineFailureKind::ProviderError
    );
    assert_eq!(manager.metrics().party_calls, 0);
}

#[test]
fn lua_party_policy_can_request_core_managed_rest_before_a_pull() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.party\"\nkind=\"party\"\npath=\"party.lua\"\n",
    );
    root.write(
        "party.lua",
        r#"return { decide_party = function(ctx)
          assert(ctx.phase == "search")
          assert(ctx.recovery.tank.hp_current == 180)
          assert(ctx.recovery.tank.hp_maximum == 180)
          assert(ctx.recovery.tank.mp_current == 100)
          assert(ctx.recovery.tank.mp_maximum == 100)
          assert(#ctx.recovery.members == 4)
          for _, member in ipairs(ctx.recovery.members) do
            assert(member.mana == nil)
            if member.health ~= nil then
              assert(member.health.kind == "qualitative" or member.health.kind == "percentage" or member.health.kind == "exact")
              if member.health.kind == "qualitative" then
                assert(member.health.current_hp == nil and member.health.maximum_hp == nil)
              end
            end
          end
          if ctx.phase == "search" then
            return { decision = { kind = "rest" } }
          end
          return { decision = { kind = "wait" } }
        end }"#,
    );
    let (content, mut simulation, tank, _) = hunting_fixture();
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_party(tank, "test.party").unwrap();

    for _ in 0..4 {
        let (los, spatial) = hunting_adapter_inputs(&simulation, &content);
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        assert!(
            result.failures().is_empty(),
            "failures={:?}",
            result.failures()
        );
        if simulation.party_order() == healer_duty_core::PartyOrder::Rest {
            break;
        }
    }

    assert_eq!(simulation.party_order(), healer_duty_core::PartyOrder::Rest);
    assert_eq!(simulation.autonomous_hunting_state().as_str(), "recover");
    assert!(simulation.combat_session_summary().is_none());
    assert_eq!(manager.metrics().calls, 1);
}

#[test]
fn lua_party_policy_can_rank_legal_candidates_and_core_checks_the_selected_token() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.party\"\nkind=\"party\"\npath=\"party.lua\"\n",
    );
    root.write(
        "party.lua",
        r#"return { decide_party = function(ctx)
          assert(ctx.phase == "search")
          assert(#ctx.candidates == 2)
          local selected = nil
          for _, candidate in ipairs(ctx.candidates) do
            assert(type(candidate.nearby_danger_count) == "number")
            if selected == nil or candidate.distance_m > selected.distance_m then
              selected = candidate
            end
          end
          return { decision = { kind = "start_encounter", candidate_id = selected.candidate_id } }
        end }"#,
    );
    let (content, mut simulation, tank, enemies) =
        hunting_fixture_with_monsters(&["slime", "forest_wolf"]);
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_party(tank, "test.party").unwrap();

    for _ in 0..8 {
        let (los, spatial) = hunting_adapter_inputs(&simulation, &content);
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        assert!(
            result.failures().is_empty(),
            "failures={:?}",
            result.failures()
        );
        if simulation.combat_session_summary().is_some() {
            break;
        }
    }

    assert!(simulation.combat_session_summary().is_some());
    assert_eq!(
        simulation.autonomous_hunting_target(),
        enemies.last().copied()
    );
    assert_eq!(manager.metrics().party_calls, 1);
}

#[test]
fn lua_party_policy_can_resume_from_core_managed_rest() {
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.party\"\nkind=\"party\"\npath=\"party.lua\"\n",
    );
    root.write(
        "party.lua",
        r#"return { decide_party = function(ctx)
          if ctx.phase == "search" then return { decision = { kind = "rest" } } end
          if ctx.phase == "recovery" then return { decision = { kind = "resume_search" } } end
          return { decision = { kind = "wait" } }
        end }"#,
    );
    let (content, mut simulation, tank, _) = hunting_fixture();
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_party(tank, "test.party").unwrap();

    for _ in 0..12 {
        let (los, spatial) = hunting_adapter_inputs(&simulation, &content);
        let result = simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &los,
                &spatial,
                &mut manager,
            )
            .unwrap();
        assert!(
            result.failures().is_empty(),
            "failures={:?}",
            result.failures()
        );
        if manager.metrics().party_calls >= 2 {
            break;
        }
    }

    assert_eq!(manager.metrics().party_calls, 2);
    assert_eq!(
        simulation.party_order(),
        healer_duty_core::PartyOrder::Follow
    );
    assert_eq!(simulation.autonomous_hunting_state().as_str(), "search");
}

#[test]
fn shipped_lua_party_policy_matches_builtin_rest_recovery_and_candidate_choice() {
    let shipped_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../routines");
    let root = TempRoot::new();
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[modules]]\nid=\"common.party_hunting\"\npath=\"common/party_hunting.lua\"\n\n[[routines]]\nid=\"party.camp_hunting\"\nkind=\"party\"\npath=\"party/camp_hunting.lua\"\nmodules=[\"common.party_hunting\"]\n\n[[routines]]\nid=\"party.mobile_hunting\"\nkind=\"party\"\npath=\"party/mobile_hunting.lua\"\nmodules=[\"common.party_hunting\"]\n",
    );
    for relative in [
        "common/party_hunting.lua",
        "party/camp_hunting.lua",
        "party/mobile_hunting.lua",
    ] {
        root.write(
            relative,
            &fs::read_to_string(shipped_root.join(relative)).unwrap(),
        );
    }
    let (content, mut lua_simulation, tank, enemies) =
        hunting_fixture_with_monsters_and_tank_hp(&["slime"], 70);
    let mut builtin_simulation = lua_simulation.clone();
    let mut builtin = BuiltinRoutineProvider;
    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    manager.assign_party(tank, "party.camp_hunting").unwrap();

    let mut reached_post_recovery_pull = false;
    for _ in 0..900 {
        let (builtin_los, builtin_spatial) = hunting_adapter_inputs(&builtin_simulation, &content);
        let (lua_los, lua_spatial) = hunting_adapter_inputs(&lua_simulation, &content);
        assert_eq!(builtin_los, lua_los);
        assert_eq!(builtin_spatial, lua_spatial);

        let builtin_result = builtin_simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &builtin_los,
                &builtin_spatial,
                &mut builtin,
            )
            .unwrap();
        let lua_result = lua_simulation
            .advance_autonomous_combat_tick_with_provider(
                &content,
                &[],
                &lua_los,
                &lua_spatial,
                &mut manager,
            )
            .unwrap();
        assert!(builtin_result.failures().is_empty());
        assert!(
            lua_result.failures().is_empty(),
            "{:?}",
            lua_result.failures()
        );
        assert_eq!(builtin_result.tick_result(), lua_result.tick_result());
        assert_eq!(builtin_simulation.snapshot(), lua_simulation.snapshot());
        assert_eq!(
            builtin_simulation.npc_actions(),
            lua_simulation.npc_actions()
        );
        assert_eq!(
            builtin_simulation.npc_movement_intents(),
            lua_simulation.npc_movement_intents()
        );
        assert_eq!(
            builtin_simulation.autonomous_hunting_state(),
            lua_simulation.autonomous_hunting_state()
        );
        assert_eq!(
            builtin_simulation.autonomous_hunting_target(),
            lua_simulation.autonomous_hunting_target()
        );
        assert_eq!(
            builtin_simulation.combat_report(),
            lua_simulation.combat_report()
        );

        if builtin_simulation.combat_session_summary().is_some() {
            reached_post_recovery_pull = true;
            break;
        }
    }

    assert_eq!(
        builtin_simulation.party_order(),
        lua_simulation.party_order()
    );
    assert_eq!(
        builtin_simulation.autonomous_hunting_target(),
        Some(enemies[0])
    );
    assert_eq!(lua_simulation.autonomous_hunting_target(), Some(enemies[0]));
    assert!(
        reached_post_recovery_pull,
        "Lua and builtin should resume hunting after recovery"
    );
    assert!(manager.metrics().party_calls > 50);
}
