use std::path::PathBuf;

use godot::prelude::*;
use healer_duty_routines::RoutineManager;

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
pub struct HealerRoutineManager {
    manager: Option<RoutineManager>,
    last_error: GString,
}

#[godot_api]
impl HealerRoutineManager {
    /// Uses an explicit external routine root. Lua only reads sources below this directory.
    #[func]
    fn configure_root(&mut self, root: GString) -> bool {
        let path = PathBuf::from(root.to_string());
        self.manager = Some(RoutineManager::new(path));
        self.last_error = GString::new();
        true
    }

    /// Resolves the conventional routines directory beside the current executable.
    #[func]
    fn configure_default_root(&mut self) -> bool {
        let result = std::env::current_exe()
            .map_err(|error| error.to_string())
            .and_then(|path| {
                RoutineManager::resolve_default_root(path).map_err(|error| error.to_string())
            });
        match result {
            Ok(root) => {
                self.manager = Some(RoutineManager::new(root));
                self.last_error = GString::new();
                true
            }
            Err(error) => {
                self.last_error = GString::from(error.as_str());
                false
            }
        }
    }

    #[func]
    fn validate_sources(&mut self) -> bool {
        let Some(manager) = self.manager.as_ref() else {
            self.last_error = GString::from("routine root is not configured");
            return false;
        };
        match manager.validate() {
            Ok(_) => {
                self.last_error = GString::new();
                true
            }
            Err(error) => {
                let error = error.to_string();
                self.last_error = GString::from(error.as_str());
                false
            }
        }
    }

    #[func]
    fn activate_sources(&mut self) -> bool {
        let Some(manager) = self.manager.as_mut() else {
            self.last_error = GString::from("routine root is not configured");
            return false;
        };
        match manager.activate() {
            Ok(_) => {
                self.last_error = GString::new();
                true
            }
            Err(error) => {
                let error = error.to_string();
                self.last_error = GString::from(error.as_str());
                false
            }
        }
    }

    #[func]
    fn reload_sources(&mut self) -> bool {
        let Some(manager) = self.manager.as_mut() else {
            self.last_error = GString::from("routine root is not configured");
            return false;
        };
        match manager.reload() {
            Ok(_) => {
                self.last_error = GString::new();
                true
            }
            Err(error) => {
                let error = error.to_string();
                self.last_error = GString::from(error.as_str());
                false
            }
        }
    }

    #[func]
    fn get_status(&self) -> VarDictionary {
        let mut result = VarDictionary::new();
        result.set("configured", self.manager.is_some());
        result.set("last_error", &self.last_error);
        if let Some(manager) = self.manager.as_ref() {
            match manager.status() {
                Ok(status) => {
                    result.set("root", status.root.to_string_lossy().as_ref());
                    result.set("source_revision", status.source_revision);
                    result.set(
                        "active_revision",
                        status.active_revision.unwrap_or_default(),
                    );
                    result.set("routine_count", status.routine_count as i64);
                    result.set(
                        "assigned_instance_count",
                        status.assigned_instance_count as i64,
                    );
                    result.set("quarantined_actors", status.quarantined_actors as i64);
                    result.set("calls", status.calls as i64);
                    result.set(
                        "instructions_last_tick",
                        status.instructions_last_tick as i64,
                    );
                    result.set(
                        "memory_limit_bytes_per_instance",
                        status.peak_memory_limit_bytes_per_instance as i64,
                    );
                }
                Err(error) => result.set("source_error", error.to_string()),
            }
            let mut routines = VarArray::new();
            for routine in manager.list() {
                let mut item = VarDictionary::new();
                item.set("id", routine.id);
                item.set("kind", routine.kind.as_str());
                item.set("source_bytes", routine.source_bytes as i64);
                routines.push(&item);
            }
            result.set("routines", &routines);
            let mut modules = VarArray::new();
            for (id, source_bytes) in manager.list_modules() {
                let mut item = VarDictionary::new();
                item.set("id", id);
                item.set("source_bytes", source_bytes as i64);
                modules.push(&item);
            }
            result.set("modules", &modules);
        }
        result
    }

    #[func]
    fn get_diagnostics(&self) -> Array<VarDictionary> {
        let mut result = Array::new();
        if let Some(manager) = self.manager.as_ref() {
            for diagnostic in manager.diagnostics() {
                let mut item = VarDictionary::new();
                item.set("routine_id", diagnostic.routine_id.as_str());
                item.set(
                    "actor_id",
                    diagnostic.actor_id.as_deref().unwrap_or_default(),
                );
                item.set("revision", diagnostic.revision.as_str());
                item.set("tick", diagnostic.tick.as_deref().unwrap_or_default());
                item.set("kind", diagnostic.kind.as_str());
                item.set("error", diagnostic.error.as_str());
                item.set("instructions", diagnostic.instructions as i64);
                item.set("elapsed_micros", diagnostic.elapsed_micros as i64);
                result.push(&item);
            }
        }
        result
    }
}
