use std::{
    collections::BTreeMap,
    num::{NonZeroU16, NonZeroU32},
};

use serde::Deserialize;

use crate::{DiagnosticCommand, EntityId};

/// Validated skill and diagnostic definitions shared by the CLI and Godot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentPack {
    skills: BTreeMap<String, SkillDefinition>,
    effects: BTreeMap<String, EffectDefinition>,
    diagnostics: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetRule {
    SelfOnly,
    Friendly,
    Hostile,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillDefinition {
    effect_id: String,
    target: TargetRule,
    range_m: u16,
    requires_line_of_sight: bool,
    mana_cost: u32,
    cast_ticks: u32,
    cooldown_ticks: u32,
    gcd_ticks: u32,
    recovery_ticks: u32,
    interrupt_on_movement: bool,
}

impl SkillDefinition {
    pub const fn target(&self) -> TargetRule {
        self.target
    }
    pub const fn range_m(&self) -> u16 {
        self.range_m
    }
    pub const fn requires_line_of_sight(&self) -> bool {
        self.requires_line_of_sight
    }
    pub const fn mana_cost(&self) -> u32 {
        self.mana_cost
    }
    pub const fn cast_ticks(&self) -> u32 {
        self.cast_ticks
    }
    pub const fn cooldown_ticks(&self) -> u32 {
        self.cooldown_ticks
    }
    pub const fn gcd_ticks(&self) -> u32 {
        self.gcd_ticks
    }
    pub const fn recovery_ticks(&self) -> u32 {
        self.recovery_ticks
    }
    pub const fn interrupt_on_movement(&self) -> bool {
        self.interrupt_on_movement
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkillEffect {
    Damage { amount: u32 },
    Heal { amount: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum EffectDefinition {
    Damage { amount: NonZeroU32 },
    Heal { amount: NonZeroU32 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentError {
    file: String,
    path: String,
    line: Option<usize>,
    column: Option<usize>,
    message: String,
}

impl ContentError {
    pub fn file(&self) -> &str {
        &self.file
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub const fn line(&self) -> Option<usize> {
        self.line
    }
    pub const fn column(&self) -> Option<usize> {
        self.column
    }
}

impl std::fmt::Display for ContentError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{} at {}", self.file, self.path)?;
        if let (Some(line), Some(column)) = (self.line, self.column) {
            write!(formatter, " (line {line}, column {column})")?;
        }
        write!(formatter, ": {}", self.message)
    }
}

impl std::error::Error for ContentError {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawContentPack {
    effects: Vec<RawEffect>,
    skills: Vec<RawSkill>,
    #[serde(default)]
    diagnostic_effects: Vec<RawDiagnosticEffect>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEffect {
    id: String,
    kind: String,
    amount: NonZeroU32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkill {
    id: String,
    effect_id: String,
    target: TargetRule,
    range_m: NonZeroU16,
    requires_line_of_sight: bool,
    mana_cost: u32,
    cast_ticks: u32,
    cooldown_ticks: u32,
    gcd_ticks: u32,
    recovery_ticks: u32,
    interrupt_on_movement: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDiagnosticEffect {
    id: String,
    effect_id: String,
}

impl ContentPack {
    /// Loads JSON and validates typed skill fields, identifiers and references.
    pub fn load_json(file: impl Into<String>, source: &str) -> Result<Self, ContentError> {
        let file = file.into();
        let mut deserializer = serde_json::Deserializer::from_str(source);
        let raw: RawContentPack = serde_path_to_error::deserialize(&mut deserializer)
            .map_err(|error| from_path_error(&file, error))?;
        deserializer
            .end()
            .map_err(|error| from_json_error(&file, "$", error))?;

        let mut effects = BTreeMap::new();
        for (index, raw_effect) in raw.effects.into_iter().enumerate() {
            let RawEffect { id, kind, amount } = raw_effect;
            let effect = match kind.as_str() {
                "damage" => EffectDefinition::Damage { amount },
                "heal" => EffectDefinition::Heal { amount },
                _ => {
                    return Err(ContentError::semantic(
                        &file,
                        format!("$.effects[{index}].kind"),
                        format!("unknown effect kind '{kind}'"),
                    ));
                }
            };
            validate_id(&file, &format!("$.effects[{index}].id"), &id)?;
            if effects.insert(id.clone(), effect).is_some() {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.effects[{index}].id"),
                    format!("duplicate effect ID '{id}'"),
                ));
            }
        }

        let mut skills = BTreeMap::new();
        for (index, raw_skill) in raw.skills.into_iter().enumerate() {
            validate_id(&file, &format!("$.skills[{index}].id"), &raw_skill.id)?;
            if !effects.contains_key(&raw_skill.effect_id) {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.skills[{index}].effect_id"),
                    format!("unknown effect ID '{}'", raw_skill.effect_id),
                ));
            }
            let id = raw_skill.id;
            let definition = SkillDefinition {
                effect_id: raw_skill.effect_id,
                target: raw_skill.target,
                range_m: raw_skill.range_m.get(),
                requires_line_of_sight: raw_skill.requires_line_of_sight,
                mana_cost: raw_skill.mana_cost,
                cast_ticks: raw_skill.cast_ticks,
                cooldown_ticks: raw_skill.cooldown_ticks,
                gcd_ticks: raw_skill.gcd_ticks,
                recovery_ticks: raw_skill.recovery_ticks,
                interrupt_on_movement: raw_skill.interrupt_on_movement,
            };
            if skills.insert(id.clone(), definition).is_some() {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.skills[{index}].id"),
                    format!("duplicate skill ID '{id}'"),
                ));
            }
        }

        let mut diagnostics = BTreeMap::new();
        for (index, diagnostic) in raw.diagnostic_effects.into_iter().enumerate() {
            validate_id(
                &file,
                &format!("$.diagnostic_effects[{index}].id"),
                &diagnostic.id,
            )?;
            if !effects.contains_key(&diagnostic.effect_id) {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.diagnostic_effects[{index}].effect_id"),
                    format!("unknown effect ID '{}'", diagnostic.effect_id),
                ));
            }
            if diagnostics
                .insert(diagnostic.id.clone(), diagnostic.effect_id)
                .is_some()
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.diagnostic_effects[{index}].id"),
                    format!("duplicate diagnostic ID '{}'", diagnostic.id),
                ));
            }
        }

        Ok(Self {
            skills,
            effects,
            diagnostics,
        })
    }

    /// Parses the tracked JSON content embedded by both executable adapters.
    pub fn embedded_demo() -> Result<Self, ContentError> {
        Self::load_json(
            "crates/game-core/content/demo.json",
            include_str!("../content/demo.json"),
        )
    }

    pub fn skill(&self, skill_id: &str) -> Option<&SkillDefinition> {
        self.skills.get(skill_id)
    }

    pub(crate) fn effect_for_skill(&self, skill_id: &str) -> Option<SkillEffect> {
        let skill = self.skills.get(skill_id)?;
        self.effect(&skill.effect_id)
    }

    fn effect(&self, effect_id: &str) -> Option<SkillEffect> {
        self.effects.get(effect_id).map(|effect| match effect {
            EffectDefinition::Damage { amount } => SkillEffect::Damage {
                amount: amount.get(),
            },
            EffectDefinition::Heal { amount } => SkillEffect::Heal {
                amount: amount.get(),
            },
        })
    }

    /// Converts a diagnostic-only definition into a raw diagnostic command.
    pub fn diagnostic_command_for(
        &self,
        diagnostic_id: &str,
        target: EntityId,
    ) -> Result<DiagnosticCommand, ContentError> {
        let Some(effect_id) = self.diagnostics.get(diagnostic_id) else {
            return Err(ContentError::semantic(
                "content",
                format!("$.diagnostic_effects['{diagnostic_id}']"),
                format!("unknown diagnostic effect '{diagnostic_id}'"),
            ));
        };
        Ok(
            match self.effect(effect_id).expect("validated effect reference") {
                SkillEffect::Damage { amount } => DiagnosticCommand::Damage { target, amount },
                SkillEffect::Heal { amount } => DiagnosticCommand::Heal { target, amount },
            },
        )
    }
}

impl ContentError {
    fn semantic(file: &str, path: String, message: String) -> Self {
        Self {
            file: file.to_owned(),
            path,
            line: None,
            column: None,
            message,
        }
    }
}

fn validate_id(file: &str, path: &str, id: &str) -> Result<(), ContentError> {
    if id.trim().is_empty() {
        return Err(ContentError::semantic(
            file,
            path.to_owned(),
            "ID must not be empty or whitespace".to_owned(),
        ));
    }
    Ok(())
}

fn from_path_error(
    file: &str,
    error: serde_path_to_error::Error<serde_json::Error>,
) -> ContentError {
    let raw_path = error.path().to_string();
    let inner = error.inner();
    let message = serde_message(inner);
    let mut path = normalize_path(&raw_path);
    if let Some(field) = missing_field(&message) {
        if path != "$" {
            path.push('.');
        }
        path.push_str(field);
    } else if message.contains("unknown variant") && !path.ends_with(".target") {
        path.push_str(".target");
    }
    ContentError {
        file: file.to_owned(),
        path,
        line: nonzero_location(inner.line()),
        column: nonzero_location(inner.column()),
        message,
    }
}

fn from_json_error(file: &str, path: &str, error: serde_json::Error) -> ContentError {
    ContentError {
        file: file.to_owned(),
        path: path.to_owned(),
        line: nonzero_location(error.line()),
        column: nonzero_location(error.column()),
        message: serde_message(&error),
    }
}

fn serde_message(error: &serde_json::Error) -> String {
    let message = error.to_string();
    let location = format!(" at line {} column {}", error.line(), error.column());
    message
        .strip_suffix(&location)
        .unwrap_or(&message)
        .to_owned()
}

fn normalize_path(path: &str) -> String {
    if path.is_empty() {
        "$".to_owned()
    } else if path.starts_with('$') {
        path.to_owned()
    } else {
        format!("$.{path}")
    }
}

fn missing_field(message: &str) -> Option<&str> {
    let suffix = message.strip_prefix("missing field ")?;
    suffix
        .strip_prefix('`')
        .and_then(|value| value.split_once('`').map(|(field, _)| field))
        .or_else(|| {
            suffix
                .strip_prefix('\'')
                .and_then(|value| value.split_once('\'').map(|(field, _)| field))
        })
}

fn nonzero_location(value: usize) -> Option<usize> {
    (value > 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::validate_id;

    #[test]
    fn identifiers_only_need_a_non_whitespace_value() {
        assert!(validate_id("pack", "$.id", "heal-2").is_ok());
        assert!(validate_id("pack", "$.id", "").is_err());
        assert!(validate_id("pack", "$.id", "   ").is_err());
    }
}
