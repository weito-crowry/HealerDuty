use super::{SaveError, SaveValidationError};
use crate::progression::level_for_xp;
use crate::{CharacterJob, ContentPack};
use serde_json::Value;

// Schema v1–v4 used these fixed cumulative thresholds.
const OLD_BASE: &[u64] = &[
    0, 40, 100, 180, 280, 400, 540, 700, 880, 1080, 1300, 1540, 1800, 2080, 2380, 2700, 3040, 3400,
    3780, 4180, 4600, 5040, 5500, 5980, 6480, 7000, 7540, 8100, 8680, 9280, 9900, 10540, 11200,
    11880, 12580, 13300, 14040, 14800, 15580, 16380, 17200, 18040, 18900, 19780, 20680, 21600,
    22540, 23500, 24480, 25480, 26500, 27540, 28600, 29680, 30780, 31900, 33040, 34200, 35380,
    36580, 37800, 39040, 40300, 41580, 42880, 44200, 45540, 46900, 48280, 49680, 51100, 52540,
    54000, 55480, 56980, 58500, 60040, 61600, 63180, 64780, 66400, 68040, 69700, 71380, 73080,
    74800, 76540, 78300, 80080, 81880, 83700, 85540, 87400, 89280, 91180, 93100, 95040, 97000,
    98980,
];
const OLD_JOB: &[u64] = &[
    0, 25, 65, 120, 190, 275, 375, 490, 620, 765, 925, 1105, 1305, 1525, 1765, 2025, 2305, 2605,
    2925, 3265,
];

fn invalid() -> SaveError {
    SaveError::InvalidSnapshot(SaveValidationError::InvalidProgression)
}

fn rebase_xp(
    record: &mut Value,
    level_key: &str,
    xp_key: &str,
    old: &[u64],
    new: &[u64],
) -> Result<(), SaveError> {
    let level = record
        .get(level_key)
        .and_then(Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(invalid)?;
    let xp = record
        .get(xp_key)
        .and_then(Value::as_u64)
        .ok_or_else(invalid)?;
    if level == 0
        || usize::from(level) > old.len()
        || usize::from(level) > new.len()
        || xp > *old.last().ok_or_else(invalid)?
        || level_for_xp(old, xp) != level
    {
        return Err(invalid());
    }
    let index = usize::from(level - 1);
    let rebased = match (old.get(index + 1), new.get(index + 1)) {
        (Some(old_next), Some(new_next)) => {
            let progress = u128::from(xp - old[index]);
            let span = u128::from(old_next - old[index]);
            let new_span = u128::from(new_next - new[index]);
            new[index]
                .checked_add(u64::try_from(progress * new_span / span).map_err(|_| invalid())?)
                .ok_or_else(invalid)?
        }
        (None, _) | (_, None) => new[index],
    };
    record
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert(xp_key.to_owned(), Value::from(rebased));
    Ok(())
}

pub(super) fn migrate(value: &mut Value, content: &ContentPack) -> Result<(), SaveError> {
    let rules = content.progression().ok_or_else(invalid)?;
    let records = value
        .get_mut("simulation")
        .and_then(|s| s.get_mut("progression"))
        .and_then(Value::as_object_mut)
        .ok_or_else(invalid)?;
    for record in records.values_mut() {
        let job = match record.get("role").and_then(Value::as_str) {
            Some("player") => CharacterJob::Acolyte,
            Some("tank") => CharacterJob::Swordman,
            Some("melee") => CharacterJob::Thief,
            Some("mage") => CharacterJob::Mage,
            _ => return Err(invalid()),
        };
        rebase_xp(
            record,
            "base_level",
            "base_xp",
            OLD_BASE,
            rules.base_xp_thresholds(),
        )?;
        rebase_xp(
            record,
            "job_level",
            "job_xp",
            OLD_JOB,
            rules.job_xp_thresholds_for(job),
        )?;
        let object = record.as_object_mut().ok_or_else(invalid)?;
        object.insert(
            "job".into(),
            serde_json::to_value(job).map_err(|_| invalid())?,
        );
        object.insert("previous_job_level".into(), Value::Null);
        object.insert("previous_job_nodes".into(), Value::Array(Vec::new()));
    }
    Ok(())
}
