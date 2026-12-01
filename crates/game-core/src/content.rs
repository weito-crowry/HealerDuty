use std::{collections::BTreeMap, num::NonZeroU32};

use serde::Deserialize;

use crate::{Command, EntityId};

/// Validated, small JSON content used by the core, CLI, and Godot demo.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContentPack {
    skills: BTreeMap<String, SkillDefinition>,
    effects: BTreeMap<String, EffectDefinition>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SkillDefinition {
    effect_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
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
}

impl ContentPack {
    /// Loads JSON and validates the definition types, identifiers, and references.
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
            if skills
                .insert(
                    id.clone(),
                    SkillDefinition {
                        effect_id: raw_skill.effect_id,
                    },
                )
                .is_some()
            {
                return Err(ContentError::semantic(
                    &file,
                    format!("$.skills[{index}].id"),
                    format!("duplicate skill ID '{id}'"),
                ));
            }
        }

        Ok(Self { skills, effects })
    }

    /// Parses the same tracked JSON content embedded in both executable adapters.
    pub fn embedded_demo() -> Result<Self, ContentError> {
        Self::load_json(
            "crates/game-core/content/demo.json",
            include_str!("../content/demo.json"),
        )
    }

    /// Converts a skill's one supported effect into an existing core command.
    pub fn command_for(&self, skill_id: &str, target: EntityId) -> Result<Command, ContentError> {
        let Some(skill) = self.skills.get(skill_id) else {
            return Err(ContentError::semantic(
                "content",
                format!("$.skills['{skill_id}']"),
                format!("unknown skill ID '{skill_id}'"),
            ));
        };
        let Some(effect) = self.effects.get(&skill.effect_id) else {
            return Err(ContentError::semantic(
                "content",
                format!("$.skills['{skill_id}'].effect_id"),
                format!("unknown effect ID '{}'", skill.effect_id),
            ));
        };

        Ok(match effect {
            EffectDefinition::Damage { amount } => Command::Damage {
                target,
                amount: amount.get(),
            },
            EffectDefinition::Heal { amount } => Command::Heal {
                target,
                amount: amount.get(),
            },
        })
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
    } else if message.contains("unknown variant") && !path.ends_with(".kind") {
        path.push_str(".kind");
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
