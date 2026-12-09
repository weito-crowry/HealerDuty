use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

use healer_duty_core::EntityId;
use healer_duty_routines::{ManagerError, RoutineKind, RoutineManager};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct TempRoot(PathBuf);

impl TempRoot {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "HealerDuty-routine-manager-{label}-{}-日本語-{}",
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

fn write_routine(root: &TempRoot, path: &str, source: &str) {
    root.write(
        "manifest.toml",
        &format!(
            "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath=\"{path}\"\n"
        ),
    );
    root.write(path, source);
}

#[test]
fn source_and_active_revisions_are_separate_and_failed_activation_keeps_active() {
    let root = TempRoot::new("revision");
    write_routine(
        &root,
        "behavior.lua",
        "return { decide = function(ctx) return { decision = { reason = 'ok' } } end }",
    );
    let mut manager = RoutineManager::new(root.path());
    let report = manager.validate().unwrap();
    assert_eq!(manager.status().unwrap().active_revision, None);
    let active = manager.activate().unwrap();
    assert_eq!(active.source_revision, report.source_revision);
    assert_eq!(
        manager.status().unwrap().active_revision.as_deref(),
        Some(report.source_revision.as_str())
    );

    write_routine(
        &root,
        "behavior.lua",
        "return { decide = function(ctx) this is invalid end }",
    );
    let changed = manager.status().unwrap();
    assert_ne!(changed.source_revision, report.source_revision);
    assert_eq!(
        changed.active_revision.as_deref(),
        Some(report.source_revision.as_str())
    );
    assert!(manager.activate().is_err());
    assert_eq!(
        manager.status().unwrap().active_revision.as_deref(),
        Some(report.source_revision.as_str())
    );
}

#[test]
fn invalid_common_module_reload_keeps_active_revision_then_valid_reload_switches_it() {
    let root = TempRoot::new("module-reload");
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[modules]]\nid=\"common.value\"\npath=\"common.lua\"\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath=\"behavior.lua\"\nmodules=[\"common.value\"]\n",
    );
    root.write("common.lua", "return { value = 'v1' }");
    root.write(
        "behavior.lua",
        "return { decide = function(ctx) return { decision = { reason = ctx.common['common.value'].value } } end }",
    );
    let mut manager = RoutineManager::new(root.path());
    let initial = manager.activate().unwrap();
    assert_eq!(
        manager.get_module_source("common.value").unwrap(),
        "return { value = 'v1' }"
    );

    root.write("common.lua", "return { value = this is not valid Lua }");
    assert!(manager.validate().is_err());
    assert!(manager.reload().is_err());
    assert_eq!(
        manager.get_module_source("common.value").unwrap(),
        "return { value = 'v1' }"
    );

    root.write("common.lua", "return { value = 'v2' }");
    let updated = manager.reload().unwrap();
    assert_ne!(initial.source_revision, updated.source_revision);
    assert_eq!(
        manager.get_module_source("common.value").unwrap(),
        "return { value = 'v2' }"
    );
}

#[test]
fn routines_and_common_modules_are_listed_after_activation() {
    let root = TempRoot::new("modules");
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[modules]]\nid=\"common.base\"\npath=\"common/base.lua\"\n\n[[modules]]\nid=\"common.derived\"\npath=\"common/derived.lua\"\nrequires=[\"common.base\"]\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath=\"behavior.lua\"\nmodules=[\"common.derived\"]\n",
    );
    root.write("common/base.lua", "return { marker = 'shared' }");
    root.write(
        "common/derived.lua",
        "local common = ...; return { marker = common['common.base'].marker }",
    );
    root.write(
        "behavior.lua",
        "return { decide = function(ctx) return { decision = { reason = ctx.common['common.derived'].marker } } end }",
    );
    let mut manager = RoutineManager::new(root.path());
    let report = manager.activate().unwrap();
    assert_eq!(report.common_module_count, 2);
    assert_eq!(manager.list().len(), 1);
    assert_eq!(manager.list_modules().len(), 2);
    assert!(
        manager
            .get_source("test.behavior")
            .unwrap()
            .contains("ctx.common")
    );
    assert!(
        manager
            .get_module_source("common.derived")
            .unwrap()
            .contains("common.base")
    );
}

#[test]
fn manifest_player_slots_resolve_behavior_sources_and_switch_actor_state() {
    let root = TempRoot::new("player-slots");
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"player.heal\"\nkind=\"behavior\"\npath=\"heal.lua\"\n\n[[routines]]\nid=\"player.attack\"\nkind=\"behavior\"\npath=\"attack.lua\"\n\n[[player_slots]]\nslot_id=\"heal-first\"\ndisplay_name=\"回復優先\"\nroutine_id=\"player.heal\"\n\n[[player_slots]]\nslot_id=\"attack-support\"\ndisplay_name=\"攻撃支援\"\nroutine_id=\"player.attack\"\n",
    );
    root.write("heal.lua", "return { decide = function(ctx, state) return { decision = { reason = 'heal' }, state = { count = (state.count or 0) + 1 } } end }");
    root.write(
        "attack.lua",
        "return { decide = function(ctx) return { decision = { reason = 'attack' } } end }",
    );

    let mut manager = RoutineManager::new(root.path());
    manager.activate().unwrap();
    let slots = manager.player_slots();
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0].slot_id, "attack-support");
    assert_eq!(slots[1].slot_id, "heal-first");
    assert!(
        manager
            .select_player_slot(EntityId::from_raw(1), "heal-first")
            .is_ok()
    );
    assert_eq!(
        manager.player_slot_for(EntityId::from_raw(1)),
        Some("heal-first")
    );
    assert!(
        manager
            .select_player_slot(EntityId::from_raw(1), "attack-support")
            .is_ok()
    );
    assert_eq!(
        manager.player_slot_for(EntityId::from_raw(1)),
        Some("attack-support")
    );
    assert!(
        manager
            .select_player_slot(EntityId::from_raw(2), "missing")
            .is_err()
    );
}

#[test]
fn manifest_player_growth_slots_resolve_only_growth_sources() {
    let root = TempRoot::new("player-growth-slots");
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"player.growth_balanced\"\nkind=\"growth\"\npath=\"growth.lua\"\n\n[[player_growth_slots]]\nslot_id=\"balanced\"\ndisplay_name=\"堅実な育成\"\nroutine_id=\"player.growth_balanced\"\n",
    );
    root.write(
        "growth.lua",
        "return { decide_growth = function(ctx, state) return { decision = { kind = 'wait' }, state = state } end }",
    );

    let mut manager = RoutineManager::new(root.path());
    manager.validate().unwrap();
    manager.activate().unwrap();
    let slots = manager.player_growth_slots();
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].slot_id, "balanced");
    assert!(
        manager
            .select_player_growth_slot(EntityId::from_raw(1), "balanced")
            .is_ok()
    );
    assert_eq!(
        manager.player_growth_slot_for(EntityId::from_raw(1)),
        Some("balanced")
    );
    assert_eq!(
        manager.assigned_routine(EntityId::from_raw(1), RoutineKind::Growth),
        Some("player.growth_balanced")
    );
}

#[test]
fn traversal_absolute_paths_and_module_cycles_are_rejected() {
    let traversal = TempRoot::new("traversal");
    traversal.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath=\"../outside.lua\"\n",
    );
    assert!(matches!(
        RoutineManager::new(traversal.path()).validate(),
        Err(ManagerError::UnsafePath(_))
    ));

    let absolute = TempRoot::new("absolute");
    absolute.write(
        "manifest.toml",
        &format!(
            "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath={:?}\n",
            absolute.path().join("outside.lua").to_string_lossy()
        ),
    );
    assert!(matches!(
        RoutineManager::new(absolute.path()).validate(),
        Err(ManagerError::UnsafePath(_))
    ));

    let cycle = TempRoot::new("cycle");
    cycle.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[modules]]\nid=\"a\"\npath=\"a.lua\"\nrequires=[\"b\"]\n\n[[modules]]\nid=\"b\"\npath=\"b.lua\"\nrequires=[\"a\"]\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath=\"behavior.lua\"\n",
    );
    cycle.write("a.lua", "return {}");
    cycle.write("b.lua", "return {}");
    cycle.write(
        "behavior.lua",
        "return { decide = function(ctx) return {} end }",
    );
    assert!(matches!(
        RoutineManager::new(cycle.path()).validate(),
        Err(ManagerError::Manifest(message)) if message.contains("cycle")
    ));

    let alternate_stream = TempRoot::new("alternate-stream");
    alternate_stream.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath=\"behavior.lua:stream\"\n",
    );
    assert!(matches!(
        RoutineManager::new(alternate_stream.path()).validate(),
        Err(ManagerError::UnsafePath(_))
    ));
}

#[test]
fn reparse_point_module_escape_is_rejected() {
    let root = TempRoot::new("junction-root");
    let outside = TempRoot::new("junction-target");
    outside.write(
        "escape.lua",
        "return { decide = function(ctx) return {} end }",
    );
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath=\"linked/escape.lua\"\n",
    );
    let junction = root.path().join("linked");
    let command = format!(
        "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
        junction.display(),
        outside.path().display()
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &command])
        .status()
        .unwrap();
    assert!(status.success(), "failed to create test junction: {status}");
    let result = RoutineManager::new(root.path()).validate();
    fs::remove_dir(&junction).unwrap();
    assert!(matches!(result, Err(ManagerError::UnsafePath(_))));

    let linked_root = std::env::temp_dir().join(format!(
        "HealerDuty-routine-linked-root-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let command = format!(
        "New-Item -ItemType Junction -Path '{}' -Target '{}' | Out-Null",
        linked_root.display(),
        outside.path().display()
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &command])
        .status()
        .unwrap();
    assert!(
        status.success(),
        "failed to create root test junction: {status}"
    );
    let root_result = RoutineManager::new(&linked_root).validate();
    fs::remove_dir(&linked_root).unwrap();
    assert!(matches!(root_result, Err(ManagerError::InvalidRoot(_))));
}

#[test]
fn explicit_relative_root_is_bound_to_the_current_directory_at_construction() {
    let current = std::env::current_dir().unwrap();
    let absolute = current.join(format!(
        "target/routine-manager-relative-{}-日本語",
        std::process::id()
    ));
    fs::create_dir_all(&absolute).unwrap();
    let relative = absolute.strip_prefix(&current).unwrap().to_path_buf();
    let root = TempRoot(absolute.clone());
    write_routine(
        &root,
        "behavior.lua",
        "return { decide = function(ctx) return { decision = { reason = 'ok' } } end }",
    );
    let manager = RoutineManager::new(relative);
    assert_eq!(manager.status().unwrap().root, absolute);
}

#[test]
fn unsupported_manifest_versions_and_unknown_fields_are_rejected() {
    for (label, versions) in [
        ("unsupported-schema", "schema_version=2\napi_version=1"),
        ("unsupported-api", "schema_version=1\napi_version=2"),
    ] {
        let unsupported = TempRoot::new(label);
        unsupported.write(
            "manifest.toml",
            &format!(
                "{versions}\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath=\"behavior.lua\"\n"
            ),
        );
        unsupported.write(
            "behavior.lua",
            "return { decide = function(ctx) return {} end }",
        );
        assert!(matches!(
            RoutineManager::new(unsupported.path()).validate(),
            Err(ManagerError::Manifest(message)) if message.contains("unsupported manifest schema/api")
        ));
    }

    let unknown = TempRoot::new("unknown-manifest-field");
    unknown.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\nunreviewed_option=true\n\n[[routines]]\nid=\"test.behavior\"\nkind=\"behavior\"\npath=\"behavior.lua\"\n",
    );
    unknown.write(
        "behavior.lua",
        "return { decide = function(ctx) return {} end }",
    );
    assert!(RoutineManager::new(unknown.path()).validate().is_err());
}

#[test]
fn manifest_routes_definition_ids_only_to_unique_behavior_routines() {
    let root = TempRoot::new("monster-definition-routing");
    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"monster.slime\"\nkind=\"behavior\"\npath=\"slime.lua\"\ndefinition_id=\"slime\"\n\n[[routines]]\nid=\"monster.wolf\"\nkind=\"behavior\"\npath=\"wolf.lua\"\ndefinition_id=\"forest_wolf\"\n",
    );
    let script = "return { decide = function(ctx) return { decision = {} } end }";
    root.write("slime.lua", script);
    root.write("wolf.lua", script);
    assert_eq!(
        RoutineManager::new(root.path())
            .validate()
            .unwrap()
            .routine_count,
        2
    );

    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"monster.slime\"\nkind=\"behavior\"\npath=\"slime.lua\"\ndefinition_id=\"slime\"\n\n[[routines]]\nid=\"monster.other-slime\"\nkind=\"behavior\"\npath=\"other.lua\"\ndefinition_id=\"slime\"\n",
    );
    root.write("other.lua", script);
    assert!(matches!(
        RoutineManager::new(root.path()).validate(),
        Err(ManagerError::Manifest(message)) if message.contains("duplicate monster definition")
    ));

    root.write(
        "manifest.toml",
        "schema_version=1\napi_version=1\n\n[[routines]]\nid=\"growth.slime\"\nkind=\"growth\"\npath=\"slime.lua\"\ndefinition_id=\"slime\"\n",
    );
    assert!(matches!(
        RoutineManager::new(root.path()).validate(),
        Err(ManagerError::Manifest(message)) if message.contains("behavior routines")
    ));
}
