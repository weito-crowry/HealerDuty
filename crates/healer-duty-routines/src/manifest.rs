use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::manager::ManagerError;

pub(crate) const MAX_MANIFEST_BYTES: usize = 64 * 1024;
pub(crate) const MAX_SOURCE_FILE_BYTES: usize = 128 * 1024;
pub(crate) const MAX_REVISION_BYTES: usize = 512 * 1024;
pub(crate) const MAX_MODULES: usize = 128;
pub(crate) const MAX_ROUTINES: usize = 128;
pub(crate) const MAX_PLAYER_SLOTS: usize = 32;
pub(crate) const MAX_PLAYER_GROWTH_SLOTS: usize = 32;
pub(crate) const MAX_DEPENDENCY_DEPTH: usize = 16;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub enum RoutineKind {
    Behavior,
    Growth,
    Party,
}

impl RoutineKind {
    pub(crate) const fn entrypoint(self) -> &'static str {
        match self {
            Self::Behavior => "decide",
            Self::Growth => "decide_growth",
            Self::Party => "decide_party",
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Behavior => "behavior",
            Self::Growth => "growth",
            Self::Party => "party",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawManifest {
    schema_version: u32,
    api_version: u32,
    #[serde(default)]
    modules: Vec<RawModule>,
    routines: Vec<RawRoutine>,
    #[serde(default)]
    player_slots: Vec<RawPlayerSlot>,
    #[serde(default)]
    player_growth_slots: Vec<RawPlayerGrowthSlot>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlayerSlot {
    slot_id: String,
    display_name: String,
    routine_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlayerGrowthSlot {
    slot_id: String,
    display_name: String,
    routine_id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawModule {
    id: String,
    path: String,
    #[serde(default)]
    requires: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRoutine {
    id: String,
    kind: RoutineKind,
    path: String,
    #[serde(default)]
    modules: Vec<String>,
    #[serde(default)]
    definition_id: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct LoadedModule {
    pub id: String,
    pub source: String,
}

#[derive(Clone, Debug)]
pub(crate) struct LoadedRoutine {
    pub id: String,
    pub kind: RoutineKind,
    pub source: String,
    pub modules: Vec<LoadedModule>,
}

#[derive(Clone, Debug)]
pub(crate) struct LoadedPlayerSlot {
    pub slot_id: String,
    pub display_name: String,
    pub routine_id: String,
}

#[derive(Clone, Debug)]
pub(crate) struct LoadedPlayerGrowthSlot {
    pub slot_id: String,
    pub display_name: String,
    pub routine_id: String,
}

#[derive(Clone, Debug)]
pub(crate) struct LoadedRevision {
    pub revision: String,
    pub routines: BTreeMap<String, LoadedRoutine>,
    pub monster_routines_by_definition: BTreeMap<String, String>,
    pub player_slots: BTreeMap<String, LoadedPlayerSlot>,
    pub player_growth_slots: BTreeMap<String, LoadedPlayerGrowthSlot>,
    pub modules: BTreeMap<String, String>,
    pub ordered_modules: Vec<LoadedModule>,
    pub module_count: usize,
    pub total_source_bytes: usize,
}

pub(crate) fn load_revision(root: &Path) -> Result<LoadedRevision, ManagerError> {
    let manifest_path = resolve_file(root, Path::new("manifest.toml"))?;
    let manifest_bytes = read_bounded(&manifest_path, MAX_MANIFEST_BYTES)?;
    let manifest_text = std::str::from_utf8(&manifest_bytes)
        .map_err(|_| ManagerError::Manifest("manifest.toml must be UTF-8".to_owned()))?;
    let manifest: RawManifest = toml::from_str(manifest_text)
        .map_err(|error| ManagerError::Manifest(format!("manifest.toml: {error}")))?;
    if manifest.schema_version != 1 || manifest.api_version != 1 {
        return Err(ManagerError::Manifest(format!(
            "unsupported manifest schema/api version {}/{}",
            manifest.schema_version, manifest.api_version
        )));
    }
    if manifest.modules.len() > MAX_MODULES
        || manifest.routines.is_empty()
        || manifest.routines.len() > MAX_ROUTINES
        || manifest.player_slots.len() > MAX_PLAYER_SLOTS
        || manifest.player_growth_slots.len() > MAX_PLAYER_GROWTH_SLOTS
    {
        return Err(ManagerError::Manifest(
            "manifest item count is outside the supported range".to_owned(),
        ));
    }

    let mut module_defs = BTreeMap::new();
    for module in manifest.modules {
        validate_id(&module.id)?;
        validate_path_text(&module.path)?;
        if module_defs.insert(module.id.clone(), module).is_some() {
            return Err(ManagerError::Manifest(
                "duplicate common module id".to_owned(),
            ));
        }
    }

    let mut routine_defs = BTreeMap::new();
    let mut monster_routines_by_definition = BTreeMap::new();
    for routine in manifest.routines {
        validate_id(&routine.id)?;
        validate_path_text(&routine.path)?;
        if let Some(definition_id) = &routine.definition_id {
            validate_id(definition_id)?;
            if routine.kind != RoutineKind::Behavior {
                return Err(ManagerError::Manifest(
                    "definition_id is supported only for behavior routines".to_owned(),
                ));
            }
            if monster_routines_by_definition
                .insert(definition_id.clone(), routine.id.clone())
                .is_some()
            {
                return Err(ManagerError::Manifest(
                    "duplicate monster definition route".to_owned(),
                ));
            }
        }
        if routine_defs.insert(routine.id.clone(), routine).is_some() {
            return Err(ManagerError::Manifest("duplicate routine id".to_owned()));
        }
    }

    let mut player_slots = BTreeMap::new();
    for slot in manifest.player_slots {
        validate_id(&slot.slot_id)?;
        validate_id(&slot.routine_id)?;
        if slot.display_name.trim().is_empty()
            || slot.display_name.chars().count() > 64
            || slot.display_name.chars().any(char::is_control)
        {
            return Err(ManagerError::Manifest(
                "player slot display_name must contain 1-64 visible characters".to_owned(),
            ));
        }
        let Some(routine) = routine_defs.get(&slot.routine_id) else {
            return Err(ManagerError::Manifest(format!(
                "player slot references unknown routine: {}",
                slot.routine_id
            )));
        };
        if routine.kind != RoutineKind::Behavior || routine.definition_id.is_some() {
            return Err(ManagerError::Manifest(
                "player slots require an un-routed behavior routine".to_owned(),
            ));
        }
        let loaded = LoadedPlayerSlot {
            slot_id: slot.slot_id.clone(),
            display_name: slot.display_name,
            routine_id: slot.routine_id,
        };
        if player_slots.insert(slot.slot_id, loaded).is_some() {
            return Err(ManagerError::Manifest(
                "duplicate player slot id".to_owned(),
            ));
        }
    }

    let mut player_growth_slots = BTreeMap::new();
    for slot in manifest.player_growth_slots {
        validate_id(&slot.slot_id)?;
        validate_id(&slot.routine_id)?;
        if slot.display_name.trim().is_empty()
            || slot.display_name.chars().count() > 64
            || slot.display_name.chars().any(char::is_control)
        {
            return Err(ManagerError::Manifest(
                "player growth slot display_name must contain 1-64 visible characters".to_owned(),
            ));
        }
        let Some(routine) = routine_defs.get(&slot.routine_id) else {
            return Err(ManagerError::Manifest(format!(
                "player growth slot references unknown routine: {}",
                slot.routine_id
            )));
        };
        if routine.kind != RoutineKind::Growth || routine.definition_id.is_some() {
            return Err(ManagerError::Manifest(
                "player growth slots require an un-routed growth routine".to_owned(),
            ));
        }
        let loaded = LoadedPlayerGrowthSlot {
            slot_id: slot.slot_id.clone(),
            display_name: slot.display_name,
            routine_id: slot.routine_id,
        };
        if player_growth_slots.insert(slot.slot_id, loaded).is_some() {
            return Err(ManagerError::Manifest(
                "duplicate player growth slot id".to_owned(),
            ));
        }
    }

    let mut sources = BTreeMap::<String, String>::new();
    sources.insert("manifest.toml".to_owned(), manifest_text.to_owned());
    let mut total_source_bytes = manifest_bytes.len();
    for definition in module_defs.values() {
        let path = resolve_file(root, Path::new(&definition.path))?;
        let source = read_utf8_source(&path)?;
        total_source_bytes = total_source_bytes.saturating_add(source.len());
        sources.insert(definition.path.clone(), source);
    }
    for definition in routine_defs.values() {
        let path = resolve_file(root, Path::new(&definition.path))?;
        let source = read_utf8_source(&path)?;
        total_source_bytes = total_source_bytes.saturating_add(source.len());
        sources.insert(definition.path.clone(), source);
    }
    if total_source_bytes > MAX_REVISION_BYTES {
        return Err(ManagerError::Manifest(
            "revision source exceeds the total size limit".to_owned(),
        ));
    }

    let mut all_module_marks = BTreeMap::<String, u8>::new();
    let mut _all_module_order = Vec::with_capacity(module_defs.len());
    for id in module_defs.keys() {
        visit_module(
            id,
            &module_defs,
            &mut all_module_marks,
            &mut _all_module_order,
            0,
        )?;
    }

    let mut routines = BTreeMap::new();
    for (id, definition) in routine_defs {
        let mut ordered = Vec::new();
        let mut module_marks = BTreeMap::<String, u8>::new();
        for module_id in &definition.modules {
            visit_module(module_id, &module_defs, &mut module_marks, &mut ordered, 0)?;
        }
        let modules = ordered
            .iter()
            .map(|module_id| LoadedModule {
                id: module_id.clone(),
                source: sources[&module_defs[module_id].path].clone(),
            })
            .collect();
        let source = sources[&definition.path].clone();
        routines.insert(
            id.clone(),
            LoadedRoutine {
                id,
                kind: definition.kind,
                source,
                modules,
            },
        );
    }

    let mut hasher = Sha256::new();
    hasher.update(b"healer-duty-routines-revision-v1\0");
    for (path, source) in &sources {
        hasher.update((path.len() as u64).to_le_bytes());
        hasher.update(path.as_bytes());
        hasher.update((source.len() as u64).to_le_bytes());
        hasher.update(source.as_bytes());
    }
    let revision = format!("{:x}", hasher.finalize());
    Ok(LoadedRevision {
        revision,
        routines,
        monster_routines_by_definition,
        player_slots,
        player_growth_slots,
        modules: module_defs
            .iter()
            .map(|(id, definition)| (id.clone(), sources[&definition.path].clone()))
            .collect(),
        ordered_modules: _all_module_order
            .iter()
            .map(|id| LoadedModule {
                id: id.clone(),
                source: sources[&module_defs[id].path].clone(),
            })
            .collect(),
        module_count: module_defs.len(),
        total_source_bytes,
    })
}

fn visit_module(
    id: &str,
    definitions: &BTreeMap<String, RawModule>,
    marks: &mut BTreeMap<String, u8>,
    order: &mut Vec<String>,
    depth: usize,
) -> Result<(), ManagerError> {
    if depth > MAX_DEPENDENCY_DEPTH {
        return Err(ManagerError::Manifest(
            "common module dependency depth exceeded".to_owned(),
        ));
    }
    let Some(definition) = definitions.get(id) else {
        return Err(ManagerError::Manifest(format!(
            "unknown common module id: {id}"
        )));
    };
    match marks.get(id) {
        Some(1) => {
            return Err(ManagerError::Manifest(
                "common module dependency cycle".to_owned(),
            ));
        }
        Some(2) => return Ok(()),
        _ => {}
    }
    marks.insert(id.to_owned(), 1);
    for dependency in &definition.requires {
        visit_module(dependency, definitions, marks, order, depth + 1)?;
    }
    marks.insert(id.to_owned(), 2);
    if !order.iter().any(|existing| existing == id) {
        order.push(id.to_owned());
    }
    Ok(())
}

fn validate_id(id: &str) -> Result<(), ManagerError> {
    let valid = !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    if valid {
        Ok(())
    } else {
        Err(ManagerError::Manifest(
            "IDs must be 1-64 ASCII letters, digits, '.', '_' or '-'".to_owned(),
        ))
    }
}

pub(crate) fn validate_path_text(path: &str) -> Result<(), ManagerError> {
    if path.is_empty() || path.len() > 512 || path.contains('\0') || path.contains(':') {
        return Err(ManagerError::UnsafePath(
            "empty, oversized, or Windows alternate-stream path".to_owned(),
        ));
    }
    let parsed = Path::new(path);
    if parsed.is_absolute()
        || parsed.components().any(|component| {
            matches!(
                component,
                Component::Prefix(_)
                    | Component::RootDir
                    | Component::ParentDir
                    | Component::CurDir
            )
        })
    {
        return Err(ManagerError::UnsafePath(
            "paths must stay relative to the selected root".to_owned(),
        ));
    }
    Ok(())
}

pub(crate) fn resolve_file(root: &Path, relative: &Path) -> Result<PathBuf, ManagerError> {
    let mut path = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(part) = component else {
            return Err(ManagerError::UnsafePath(
                "non-normal path component".to_owned(),
            ));
        };
        path.push(part);
        let metadata = fs::symlink_metadata(&path)
            .map_err(|_| ManagerError::UnsafePath("manifest file is missing".to_owned()))?;
        if is_reparse_or_symlink(&metadata) {
            return Err(ManagerError::UnsafePath(
                "reparse point or symlink is not allowed".to_owned(),
            ));
        }
    }
    let canonical = fs::canonicalize(&path)
        .map_err(|_| ManagerError::UnsafePath("manifest file cannot be resolved".to_owned()))?;
    let canonical_root = fs::canonicalize(root)
        .map_err(|_| ManagerError::InvalidRoot("routine root cannot be resolved".to_owned()))?;
    if !canonical.starts_with(canonical_root) || !canonical.is_file() {
        return Err(ManagerError::UnsafePath(
            "manifest source is outside the selected root".to_owned(),
        ));
    }
    Ok(canonical)
}

fn is_reparse_or_symlink(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub(crate) fn read_utf8_source(path: &Path) -> Result<String, ManagerError> {
    let bytes = read_bounded(path, MAX_SOURCE_FILE_BYTES)?;
    String::from_utf8(bytes)
        .map_err(|_| ManagerError::Manifest("routine sources must be UTF-8".to_owned()))
}

pub(crate) fn read_bounded(path: &Path, maximum: usize) -> Result<Vec<u8>, ManagerError> {
    let file = fs::File::open(path)
        .map_err(|_| ManagerError::UnsafePath("manifest source cannot be read".to_owned()))?;
    let metadata = file
        .metadata()
        .map_err(|_| ManagerError::UnsafePath("manifest source cannot be read".to_owned()))?;
    if metadata.len() > maximum as u64 {
        return Err(ManagerError::Manifest(
            "manifest source file exceeds the size limit".to_owned(),
        ));
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(maximum.saturating_add(1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ManagerError::UnsafePath("manifest source cannot be read".to_owned()))?;
    if bytes.len() > maximum {
        return Err(ManagerError::Manifest(
            "manifest source file exceeds the size limit".to_owned(),
        ));
    }
    Ok(bytes)
}
