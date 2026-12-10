use std::cell::Cell;
use std::cmp::Ordering as CmpOrdering;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Instant;

use mlua::{
    Function, HookTriggers, IntoLuaMulti, Lua, LuaOptions, LuaString, MultiValue, StdLib, Table,
    Value, Variadic, VmState,
};
use serde_json::{Map as JsonMap, Number, Value as JsonValue};

use crate::{
    manager::{MAX_CALL_INSTRUCTIONS, MAX_MEMORY_BYTES, MAX_STATE_BYTES, ManagerError},
    manifest::{LoadedRoutine, MAX_DEPENDENCY_DEPTH},
};

const HOOK_INTERVAL: usize = 100;
const MAX_LUA_TABLE_NODES: usize = 4096;
const MAX_JSON_DEPTH: usize = 8;
const MAX_C_LIBRARY_SEQUENCE_ITEMS: usize = 1024;
const MAX_C_LIBRARY_STRING_BYTES: usize = 64 * 1024;
const MAX_DETERMINISTIC_PAIRS_ENTRIES: usize = 1024;
const MAX_DETERMINISTIC_PAIRS_KEY_BYTES: usize = 64 * 1024;

pub(crate) struct LuaProgram {
    lua: Lua,
    routine_id: String,
    entrypoint: String,
    chunk: Function,
    modules: Vec<(String, Function)>,
}

pub(crate) struct Invocation {
    pub output: JsonValue,
    pub instructions: usize,
    pub elapsed_micros: u64,
}

#[derive(Debug)]
pub(crate) struct LuaFailure {
    pub message: String,
    pub instructions: usize,
    pub elapsed_micros: u64,
}

impl LuaProgram {
    pub fn compile(routine: &LoadedRoutine) -> Result<Self, ManagerError> {
        let lua = Lua::new_with(
            StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::UTF8,
            LuaOptions::default(),
        )
        .map_err(|error| ManagerError::Compile(sanitize_error(&error.to_string())))?;
        lua.set_memory_limit(MAX_MEMORY_BYTES)
            .map_err(|error| ManagerError::Compile(sanitize_error(&error.to_string())))?;
        let environment = safe_environment(&lua)
            .map_err(|error| ManagerError::Compile(sanitize_error(&error.to_string())))?;
        let chunk = lua
            .load(&routine.source)
            .set_name(format!("routine:{}", routine.id))
            .set_environment(environment.clone())
            .into_function()
            .map_err(|error| ManagerError::Compile(sanitize_error(&error.to_string())))?;
        let mut modules = Vec::with_capacity(routine.modules.len());
        if routine.modules.len() > MAX_DEPENDENCY_DEPTH * 8 {
            return Err(ManagerError::Manifest(
                "too many common modules for one routine".to_owned(),
            ));
        }
        for module in &routine.modules {
            let function = lua
                .load(&module.source)
                .set_name(format!("module:{}", module.id))
                .set_environment(environment.clone())
                .into_function()
                .map_err(|error| ManagerError::Compile(sanitize_error(&error.to_string())))?;
            modules.push((module.id.clone(), function));
        }
        Ok(Self {
            lua,
            routine_id: routine.id.clone(),
            entrypoint: routine.kind.entrypoint().to_owned(),
            chunk,
            modules,
        })
    }

    pub fn validate_entrypoints(&mut self) -> Result<(), ManagerError> {
        let mut remaining = 100_000;
        let started = Instant::now();
        let common = self
            .lua
            .create_table()
            .map_err(|error| ManagerError::Compile(sanitize_error(&error.to_string())))?;
        for (module_id, module) in &self.modules {
            let (value, used) =
                self.run_value(module, common.clone(), remaining)
                    .map_err(|failure| {
                        ManagerError::Compile(format!("module {module_id}: {}", failure.message))
                    })?;
            remaining = remaining.saturating_sub(used);
            let Value::Table(value) = value else {
                return Err(ManagerError::Compile(format!(
                    "module {module_id} must return a table"
                )));
            };
            common
                .set(module_id.as_str(), value)
                .map_err(|error| ManagerError::Compile(sanitize_error(&error.to_string())))?;
        }
        let (value, _) = self
            .run_value(&self.chunk, (), remaining)
            .map_err(|failure| ManagerError::Compile(failure.message))?;
        let table = match value {
            Value::Table(table) => table,
            _ => {
                return Err(ManagerError::Compile(
                    "routine entry must return a table".to_owned(),
                ));
            }
        };
        let entry: Value = table
            .get(self.entrypoint.as_str())
            .map_err(|error| ManagerError::Compile(sanitize_error(&error.to_string())))?;
        if !matches!(entry, Value::Function(_)) {
            return Err(ManagerError::Compile(format!(
                "routine {} must return function {}",
                self.routine_id, self.entrypoint
            )));
        }
        let _ = started.elapsed();
        Ok(())
    }

    pub fn used_memory_bytes(&self) -> usize {
        self.lua.used_memory()
    }

    pub fn invoke(
        &mut self,
        context: &JsonValue,
        state: &JsonValue,
        instruction_limit: usize,
    ) -> Result<Invocation, LuaFailure> {
        let started = Instant::now();
        let used = Arc::new(AtomicUsize::new(0));
        let hook_count = used.clone();
        let limit = instruction_limit.min(MAX_CALL_INSTRUCTIONS);
        let hook = self.lua.set_hook(
            HookTriggers::new().every_nth_instruction(HOOK_INTERVAL as u32),
            move |_lua, _debug| {
                let previous = hook_count.fetch_add(HOOK_INTERVAL, Ordering::Relaxed);
                if previous >= limit {
                    return Err(mlua::Error::RuntimeError(
                        "instruction budget exhausted".to_owned(),
                    ));
                }
                Ok(VmState::Continue)
            },
        );
        if let Err(error) = hook {
            return Err(LuaFailure {
                message: sanitize_error(&error.to_string()),
                instructions: 0,
                elapsed_micros: started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64,
            });
        }

        let result = self.invoke_inner(context, state);
        self.lua.remove_hook();
        let instructions = used
            .load(Ordering::Relaxed)
            .min(limit.saturating_add(HOOK_INTERVAL));
        let elapsed_micros = started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
        match result {
            Ok(output) => Ok(Invocation {
                output,
                instructions,
                elapsed_micros,
            }),
            Err(error) => Err(LuaFailure {
                message: sanitize_error(&error.to_string()),
                instructions,
                elapsed_micros,
            }),
        }
    }

    fn invoke_inner(&self, context: &JsonValue, state: &JsonValue) -> mlua::Result<JsonValue> {
        let common = self.lua.create_table()?;
        for (id, chunk) in &self.modules {
            let value: Value = chunk.call(common.clone())?;
            let Value::Table(module) = value else {
                return Err(mlua::Error::RuntimeError(format!(
                    "module {id} must return a table"
                )));
            };
            common.set(id.as_str(), module)?;
        }

        let module: Value = self.chunk.call(())?;
        let Value::Table(module) = module else {
            return Err(mlua::Error::RuntimeError(
                "routine entry must return a table".to_owned(),
            ));
        };
        let entry: Function = module.get(self.entrypoint.as_str())?;
        let mut context = json_to_lua(&self.lua, context, 0)?;
        let Value::Table(context_table) = &mut context else {
            return Err(mlua::Error::RuntimeError(
                "host context must be a table".to_owned(),
            ));
        };
        context_table.set("common", common)?;
        let state = json_to_lua(&self.lua, state, 0)?;
        let output: Value = entry.call((context, state))?;
        lua_to_json(output, MAX_JSON_DEPTH + 4, MAX_LUA_TABLE_NODES)
    }

    fn run_value<A>(
        &self,
        function: &Function,
        arguments: A,
        instruction_limit: usize,
    ) -> Result<(Value, usize), LuaFailure>
    where
        A: IntoLuaMulti,
    {
        let started = Instant::now();
        let used = Arc::new(AtomicUsize::new(0));
        let hook_count = used.clone();
        let limit = instruction_limit.min(MAX_CALL_INSTRUCTIONS);
        self.lua
            .set_hook(
                HookTriggers::new().every_nth_instruction(HOOK_INTERVAL as u32),
                move |_lua, _debug| {
                    let previous = hook_count.fetch_add(HOOK_INTERVAL, Ordering::Relaxed);
                    if previous >= limit {
                        return Err(mlua::Error::RuntimeError(
                            "instruction budget exhausted".to_owned(),
                        ));
                    }
                    Ok(VmState::Continue)
                },
            )
            .map_err(|error| LuaFailure {
                message: sanitize_error(&error.to_string()),
                instructions: 0,
                elapsed_micros: 0,
            })?;
        let result: mlua::Result<Value> = function.call(arguments);
        self.lua.remove_hook();
        let count = used
            .load(Ordering::Relaxed)
            .min(limit.saturating_add(HOOK_INTERVAL));
        let elapsed_micros = started.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
        result
            .map(|value| (value, count))
            .map_err(|error| LuaFailure {
                message: sanitize_error(&error.to_string()),
                instructions: count,
                elapsed_micros,
            })
    }
}

pub(crate) fn output_object(
    value: JsonValue,
    allowed: &[&str],
) -> Result<JsonMap<String, JsonValue>, String> {
    let JsonValue::Object(object) = value else {
        return Err("routine result must be an object".to_owned());
    };
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err("routine result contains an unknown field".to_owned());
    }
    Ok(object)
}

pub(crate) fn required_string<'a>(
    object: &'a JsonMap<String, JsonValue>,
    field: &str,
) -> Result<&'a str, String> {
    object
        .get(field)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("field {field} must be a string"))
}

pub(crate) fn optional_string<'a>(
    object: &'a JsonMap<String, JsonValue>,
    field: &str,
) -> Result<Option<&'a str>, String> {
    match object.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(value)) => Ok(Some(value)),
        _ => Err(format!("field {field} must be a string or null")),
    }
}

pub(crate) fn optional_state(
    object: &JsonMap<String, JsonValue>,
) -> Result<Option<JsonValue>, String> {
    let Some(state) = object.get("state") else {
        return Ok(None);
    };
    validate_state(state)?;
    Ok(Some(state.clone()))
}

pub(crate) fn validate_state(state: &JsonValue) -> Result<(), String> {
    if serde_json::to_vec(state).map_or(true, |bytes| bytes.len() > MAX_STATE_BYTES) {
        return Err("routine state exceeds 16 KiB".to_owned());
    }
    validate_json_depth(state, 0)
}

fn validate_json_depth(value: &JsonValue, depth: usize) -> Result<(), String> {
    if depth > MAX_JSON_DEPTH {
        return Err("routine state nesting exceeds depth 8".to_owned());
    }
    match value {
        JsonValue::Array(values) => {
            for value in values {
                validate_json_depth(value, depth + 1)?;
            }
        }
        JsonValue::Object(values) => {
            for value in values.values() {
                validate_json_depth(value, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn safe_environment(lua: &Lua) -> mlua::Result<Table> {
    let globals = lua.globals();
    let environment = lua.create_table()?;
    let backing = lua.create_table()?;
    for name in [
        "assert", "error", "ipairs", "select", "tonumber", "tostring", "type",
    ] {
        let value: Value = globals.get(name)?;
        if !matches!(value, Value::Function(_)) {
            return Err(mlua::Error::RuntimeError(format!(
                "required Lua base function {name} missing"
            )));
        }
        backing.set(name, value)?;
    }
    backing.set("_VERSION", "Lua 5.4")?;
    backing.set("pairs", deterministic_pairs(lua)?)?;
    let mut string_proxy = None;
    for (library, members) in [
        ("math", &b"abs ceil floor max min sqrt fmod"[..]),
        ("string", &b"len lower sub upper rep"[..]),
        ("table", &b"concat insert remove"[..]),
        ("utf8", &b"len offset"[..]),
    ] {
        let source: Table = globals.get(library)?;
        let proxy = readonly_library(lua, library, &source, members)?;
        if library == "string" {
            string_proxy = Some(proxy.clone());
        }
        backing.set(library, proxy)?;
    }
    let string_metatable = lua
        .type_metatable::<LuaString>()
        .unwrap_or(lua.create_table()?);
    string_metatable.set(
        "__index",
        string_proxy.ok_or_else(|| mlua::Error::RuntimeError("string proxy missing".to_owned()))?,
    )?;
    string_metatable.set("__metatable", "locked")?;
    lua.set_type_metatable::<LuaString>(Some(string_metatable));

    let metatable = lua.create_table()?;
    metatable.set("__index", backing)?;
    metatable.set(
        "__newindex",
        lua.create_function(|_, (_table, _key, _value): (Table, Value, Value)| {
            Err::<(), _>(mlua::Error::RuntimeError(
                "global assignment is disabled".to_owned(),
            ))
        })?,
    )?;
    metatable.set("__metatable", "locked")?;
    environment.set_metatable(Some(metatable))?;
    Ok(environment)
}

fn readonly_library(
    lua: &Lua,
    library: &str,
    source: &Table,
    members: &[u8],
) -> mlua::Result<Table> {
    let backing = lua.create_table()?;
    for name in members
        .split(|byte| *byte == b' ')
        .filter(|part| !part.is_empty())
    {
        let name = std::str::from_utf8(name)
            .map_err(|_| mlua::Error::RuntimeError("invalid allowlist".to_owned()))?;
        let value: Value = source.get(name)?;
        if !matches!(value, Value::Function(_)) {
            continue;
        }
        let function = match (library, name) {
            ("math", "max" | "min") => bounded_variadic_function(lua, source, name)?,
            ("string", "rep") => bounded_string_repeat(lua, source)?,
            ("table", "concat" | "insert" | "remove") => bounded_table_function(lua, source, name)?,
            _ => value.as_function().expect("function checked above").clone(),
        };
        backing.set(name, function)?;
    }
    let proxy = lua.create_table()?;
    let metatable = lua.create_table()?;
    metatable.set("__index", backing)?;
    metatable.set(
        "__newindex",
        lua.create_function(|_, (_table, _key, _value): (Table, Value, Value)| {
            Err::<(), _>(mlua::Error::RuntimeError(
                "standard library is read-only".to_owned(),
            ))
        })?,
    )?;
    metatable.set("__metatable", "locked")?;
    proxy.set_metatable(Some(metatable))?;
    Ok(proxy)
}

#[derive(Debug)]
enum StablePairsKey {
    Boolean(bool),
    Integer(i64),
    Number(f64),
    String(Vec<u8>),
}

impl StablePairsKey {
    fn from_value(value: &Value, total_string_bytes: &mut usize) -> mlua::Result<Self> {
        match value {
            Value::Boolean(value) => Ok(Self::Boolean(*value)),
            Value::Integer(value) => Ok(Self::Integer(*value)),
            Value::Number(value) if value.is_finite() => Ok(Self::Number(*value)),
            Value::Number(_) => Err(mlua::Error::RuntimeError(
                "pairs non-finite numeric keys are unsupported".to_owned(),
            )),
            Value::String(value) => {
                *total_string_bytes = total_string_bytes.saturating_add(value.as_bytes().len());
                if *total_string_bytes > MAX_DETERMINISTIC_PAIRS_KEY_BYTES {
                    return Err(mlua::Error::RuntimeError(format!(
                        "pairs string keys exceed {MAX_DETERMINISTIC_PAIRS_KEY_BYTES} bytes"
                    )));
                }
                Ok(Self::String(value.as_bytes().to_vec()))
            }
            value => Err(mlua::Error::RuntimeError(format!(
                "pairs key type {} is unsupported",
                value.type_name()
            ))),
        }
    }

    fn cmp(&self, other: &Self) -> CmpOrdering {
        match (self, other) {
            (Self::Boolean(left), Self::Boolean(right)) => left.cmp(right),
            (Self::Boolean(_), _) => CmpOrdering::Less,
            (_, Self::Boolean(_)) => CmpOrdering::Greater,
            (Self::Integer(left), Self::Integer(right)) => left.cmp(right),
            (Self::Integer(left), Self::Number(right)) => compare_integer_to_float(*left, *right),
            (Self::Number(left), Self::Integer(right)) => {
                compare_integer_to_float(*right, *left).reverse()
            }
            (Self::Number(left), Self::Number(right)) => left.total_cmp(right),
            (Self::Integer(_) | Self::Number(_), Self::String(_)) => CmpOrdering::Less,
            (Self::String(_), Self::Integer(_) | Self::Number(_)) => CmpOrdering::Greater,
            (Self::String(left), Self::String(right)) => left.cmp(right),
        }
    }
}

fn compare_integer_to_float(integer: i64, number: f64) -> CmpOrdering {
    let lower_bound = i64::MIN as f64;
    let upper_bound = -lower_bound;
    if number < lower_bound {
        return CmpOrdering::Greater;
    }
    if number >= upper_bound {
        return CmpOrdering::Less;
    }
    let truncated = number.trunc() as i64;
    match integer.cmp(&truncated) {
        CmpOrdering::Equal if number > truncated as f64 => CmpOrdering::Less,
        CmpOrdering::Equal if number < truncated as f64 => CmpOrdering::Greater,
        ordering => ordering,
    }
}

fn deterministic_pairs(lua: &Lua) -> mlua::Result<Function> {
    lua.create_function(|lua, value: Value| {
        let Value::Table(table) = value else {
            return Err(mlua::Error::RuntimeError(
                "pairs expects a table".to_owned(),
            ));
        };
        let mut entries = Vec::new();
        let mut total_string_bytes = 0usize;
        for pair in table.clone().pairs::<Value, Value>() {
            if entries.len() >= MAX_DETERMINISTIC_PAIRS_ENTRIES {
                return Err(mlua::Error::RuntimeError(format!(
                    "pairs table exceeds {MAX_DETERMINISTIC_PAIRS_ENTRIES} entries"
                )));
            }
            let (key, item) = pair?;
            let order = StablePairsKey::from_value(&key, &mut total_string_bytes)?;
            entries.push((order, key, item));
        }
        entries.sort_by(|left, right| left.0.cmp(&right.0));
        let entries = Rc::new(
            entries
                .into_iter()
                .map(|(_, key, value)| (key, value))
                .collect::<Vec<_>>(),
        );
        let cursor = Rc::new(Cell::new(0usize));
        let iterator_entries = entries.clone();
        let iterator_cursor = cursor.clone();
        let iterator = lua.create_function(move |_lua, (_state, _control): (Value, Value)| {
            let index = iterator_cursor.get();
            let Some((key, value)) = iterator_entries.get(index) else {
                return Ok((Value::Nil, Value::Nil));
            };
            iterator_cursor.set(index + 1);
            Ok((key.clone(), value.clone()))
        })?;
        Ok((iterator, table, Value::Nil))
    })
}

fn bounded_variadic_function(lua: &Lua, source: &Table, name: &str) -> mlua::Result<Function> {
    let original: Function = source.get(name)?;
    let name = name.to_owned();
    lua.create_function(move |_lua, arguments: Variadic<Value>| {
        if arguments.len() > MAX_C_LIBRARY_SEQUENCE_ITEMS {
            return Err(mlua::Error::RuntimeError(format!(
                "C library {name} argument count exceeds {MAX_C_LIBRARY_SEQUENCE_ITEMS}"
            )));
        }
        original.call::<Value>(arguments)
    })
}

fn bounded_string_repeat(lua: &Lua, source: &Table) -> mlua::Result<Function> {
    let original: Function = source.get("rep")?;
    lua.create_function(move |_lua, arguments: Variadic<Value>| {
        if arguments.len() > 3 {
            return Err(mlua::Error::RuntimeError(
                "C library string.rep accepts at most three arguments".to_owned(),
            ));
        }
        if let (Some(Value::String(value)), Some(repetitions)) =
            (arguments.first(), arguments.get(1))
        {
            let count = repetitions
                .as_integer()
                .map(|value| value as f64)
                .or_else(|| repetitions.as_number().filter(|value| value.is_finite()));
            if let Some(count) = count.filter(|value| value.fract() == 0.0 && *value >= 0.0) {
                if count > MAX_C_LIBRARY_SEQUENCE_ITEMS as f64 {
                    return Err(mlua::Error::RuntimeError(format!(
                        "C library string.rep count exceeds {MAX_C_LIBRARY_SEQUENCE_ITEMS}"
                    )));
                }
                let count = count as usize;
                let separator_bytes = match arguments.get(2) {
                    Some(Value::String(separator)) => separator.as_bytes().len(),
                    Some(Value::Nil) | None => 0,
                    Some(_) => return original.call::<Value>(arguments),
                };
                let value_bytes = value.as_bytes().len();
                let result_bytes = value_bytes
                    .saturating_mul(count)
                    .saturating_add(separator_bytes.saturating_mul(count.saturating_sub(1)));
                if result_bytes > MAX_C_LIBRARY_STRING_BYTES {
                    return Err(mlua::Error::RuntimeError(format!(
                        "C library string.rep output exceeds {MAX_C_LIBRARY_STRING_BYTES} bytes"
                    )));
                }
            }
        }
        original.call::<Value>(arguments)
    })
}

fn bounded_table_function(lua: &Lua, source: &Table, name: &str) -> mlua::Result<Function> {
    let original: Function = source.get(name)?;
    let operation = name.to_owned();
    lua.create_function(move |_lua, arguments: Variadic<Value>| {
        if arguments.len() > 4 {
            return Err(mlua::Error::RuntimeError(format!(
                "C library table.{operation} has too many arguments"
            )));
        }
        if let Some(Value::Table(table)) = arguments.first() {
            if table.raw_len() > MAX_C_LIBRARY_SEQUENCE_ITEMS {
                return Err(mlua::Error::RuntimeError(format!(
                    "C library table.{operation} input exceeds {MAX_C_LIBRARY_SEQUENCE_ITEMS} items"
                )));
            }
            if operation == "concat" {
                check_concat_output(table, &arguments)?;
            }
        }
        original.call::<MultiValue>(MultiValue::from_vec(arguments.into()))
    })
}

fn check_concat_output(table: &Table, arguments: &[Value]) -> mlua::Result<()> {
    let separator_bytes = match arguments.get(1) {
        Some(Value::String(separator)) => separator.as_bytes().len(),
        Some(Value::Nil) | None => 0,
        Some(_) => return Ok(()),
    };
    let first = match arguments.get(2) {
        Some(value) => match value.as_integer() {
            Some(value) => value,
            None => return Ok(()),
        },
        None => 1,
    };
    let last = match arguments.get(3) {
        Some(value) => match value.as_integer() {
            Some(value) => value,
            None => return Ok(()),
        },
        None => table.raw_len() as i64,
    };
    if first < 1
        || last > MAX_C_LIBRARY_SEQUENCE_ITEMS as i64
        || first > MAX_C_LIBRARY_SEQUENCE_ITEMS as i64
    {
        return Err(mlua::Error::RuntimeError(format!(
            "C library table.concat range exceeds {MAX_C_LIBRARY_SEQUENCE_ITEMS} items"
        )));
    }
    if last < first {
        return Ok(());
    }
    let count = usize::try_from(last - first + 1).unwrap_or(usize::MAX);
    let mut output_bytes = separator_bytes.saturating_mul(count.saturating_sub(1));
    for index in first..=last {
        let value: Value = table.raw_get(index)?;
        let item_bytes = match value {
            Value::String(value) => value.as_bytes().len(),
            Value::Integer(value) => value.to_string().len(),
            Value::Number(_) => 64,
            _ => return Ok(()),
        };
        output_bytes = output_bytes.saturating_add(item_bytes);
        if output_bytes > MAX_C_LIBRARY_STRING_BYTES {
            return Err(mlua::Error::RuntimeError(format!(
                "C library table.concat output exceeds {MAX_C_LIBRARY_STRING_BYTES} bytes"
            )));
        }
    }
    Ok(())
}

fn json_to_lua(lua: &Lua, value: &JsonValue, depth: usize) -> mlua::Result<Value> {
    if depth > MAX_JSON_DEPTH {
        return Err(mlua::Error::RuntimeError(
            "host DTO nesting limit exceeded".to_owned(),
        ));
    }
    match value {
        JsonValue::Null => Ok(Value::Nil),
        JsonValue::Bool(value) => Ok(Value::Boolean(*value)),
        JsonValue::Number(value) => {
            if let Some(integer) = value.as_i64() {
                Ok(Value::Integer(integer))
            } else if let Some(unsigned) = value.as_u64() {
                if let Ok(integer) = i64::try_from(unsigned) {
                    Ok(Value::Integer(integer))
                } else {
                    Ok(Value::String(lua.create_string(unsigned.to_string())?))
                }
            } else if let Some(number) = value.as_f64().filter(|number| number.is_finite()) {
                Ok(Value::Number(number))
            } else {
                Err(mlua::Error::RuntimeError(
                    "host DTO contains non-finite number".to_owned(),
                ))
            }
        }
        JsonValue::String(value) => Ok(Value::String(lua.create_string(value)?)),
        JsonValue::Array(values) => {
            if values.len() > MAX_LUA_TABLE_NODES {
                return Err(mlua::Error::RuntimeError(
                    "host DTO array exceeds limit".to_owned(),
                ));
            }
            let table = lua.create_table_with_capacity(values.len(), 0)?;
            for (index, value) in values.iter().enumerate() {
                table.raw_set(index + 1, json_to_lua(lua, value, depth + 1)?)?;
            }
            Ok(Value::Table(table))
        }
        JsonValue::Object(values) => {
            if values.len() > MAX_LUA_TABLE_NODES {
                return Err(mlua::Error::RuntimeError(
                    "host DTO object exceeds limit".to_owned(),
                ));
            }
            let table = lua.create_table_with_capacity(0, values.len())?;
            for (key, value) in values {
                table.raw_set(key.as_str(), json_to_lua(lua, value, depth + 1)?)?;
            }
            Ok(Value::Table(table))
        }
    }
}

fn lua_to_json(value: Value, max_depth: usize, max_nodes: usize) -> mlua::Result<JsonValue> {
    let mut active = HashSet::new();
    let mut nodes = 0;
    lua_to_json_inner(value, 0, max_depth, max_nodes, &mut active, &mut nodes)
}

fn lua_to_json_inner(
    value: Value,
    depth: usize,
    max_depth: usize,
    max_nodes: usize,
    active: &mut HashSet<usize>,
    nodes: &mut usize,
) -> mlua::Result<JsonValue> {
    *nodes += 1;
    if *nodes > max_nodes || depth > max_depth {
        return Err(mlua::Error::RuntimeError(
            "routine output exceeds shape limits".to_owned(),
        ));
    }
    match value {
        Value::Nil => Ok(JsonValue::Null),
        Value::Boolean(value) => Ok(JsonValue::Bool(value)),
        Value::Integer(value) => Ok(JsonValue::Number(Number::from(value))),
        Value::Number(value) if value.is_finite() => Number::from_f64(value)
            .map(JsonValue::Number)
            .ok_or_else(|| {
                mlua::Error::RuntimeError("routine returned non-finite number".to_owned())
            }),
        Value::Number(_) => Err(mlua::Error::RuntimeError(
            "routine returned non-finite number".to_owned(),
        )),
        Value::String(value) => {
            let value = value.to_str().map_err(|_| {
                mlua::Error::RuntimeError("routine returned invalid UTF-8".to_owned())
            })?;
            if value.len() > MAX_STATE_BYTES {
                return Err(mlua::Error::RuntimeError(
                    "routine returned an oversized string".to_owned(),
                ));
            }
            Ok(JsonValue::String(value.to_owned()))
        }
        Value::Table(table) => {
            let pointer = table.to_pointer() as usize;
            if !active.insert(pointer) {
                return Err(mlua::Error::RuntimeError(
                    "routine returned a cyclic table".to_owned(),
                ));
            }
            let result = table_to_json(table, depth, max_depth, max_nodes, active, nodes);
            active.remove(&pointer);
            result
        }
        _ => Err(mlua::Error::RuntimeError(
            "routine returned a non-JSON value".to_owned(),
        )),
    }
}

fn table_to_json(
    table: Table,
    depth: usize,
    max_depth: usize,
    max_nodes: usize,
    active: &mut HashSet<usize>,
    nodes: &mut usize,
) -> mlua::Result<JsonValue> {
    let mut strings = JsonMap::new();
    let mut integers = BTreeMap::new();
    for pair in table.pairs::<Value, Value>() {
        let (key, value) = pair?;
        let value = lua_to_json_inner(value, depth + 1, max_depth, max_nodes, active, nodes)?;
        match key {
            Value::String(key) => {
                let key = key.to_str().map_err(|_| {
                    mlua::Error::RuntimeError("routine table key is invalid UTF-8".to_owned())
                })?;
                if key.len() > 256 || strings.insert(key.to_owned(), value).is_some() {
                    return Err(mlua::Error::RuntimeError(
                        "routine table has an invalid or repeated key".to_owned(),
                    ));
                }
            }
            Value::Integer(key) if key > 0 => {
                if integers.insert(key, value).is_some() {
                    return Err(mlua::Error::RuntimeError(
                        "routine array has a repeated key".to_owned(),
                    ));
                }
            }
            _ => {
                return Err(mlua::Error::RuntimeError(
                    "routine table keys must be strings or positive integers".to_owned(),
                ));
            }
        }
        if strings.len() + integers.len() > max_nodes {
            return Err(mlua::Error::RuntimeError(
                "routine table exceeds the node limit".to_owned(),
            ));
        }
    }
    if !strings.is_empty() && !integers.is_empty() {
        return Err(mlua::Error::RuntimeError(
            "routine table cannot mix map and array keys".to_owned(),
        ));
    }
    if !integers.is_empty() {
        let mut array = Vec::with_capacity(integers.len());
        for (expected, (actual, value)) in integers.into_iter().enumerate() {
            if actual != expected as i64 + 1 {
                return Err(mlua::Error::RuntimeError(
                    "routine array keys must be contiguous from one".to_owned(),
                ));
            }
            array.push(value);
        }
        Ok(JsonValue::Array(array))
    } else {
        Ok(JsonValue::Object(strings))
    }
}

pub(crate) fn sanitize_error(message: &str) -> String {
    let message = message.replace(['\r', '\n', '\0'], " ");
    let mut bounded = String::new();
    for character in message.chars() {
        if bounded.len() + character.len_utf8() > 160 {
            break;
        }
        bounded.push(character);
    }
    bounded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lua_heap_limit_rejects_a_large_native_string_allocation() {
        let lua = Lua::new();
        lua.set_memory_limit(MAX_MEMORY_BYTES).unwrap();
        let result = lua
            .load("return string.rep('x', 8 * 1024 * 1024)")
            .eval::<mlua::LuaString>();
        assert!(
            result.is_err(),
            "8 MiB Lua allocation must exceed the 4 MiB heap limit"
        );
    }
}
