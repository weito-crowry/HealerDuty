use std::fmt::Write as _;

use crate::progression;

pub fn run_scenario() -> Result<String, String> {
    let balance = progression::run_balance_scenario()?;
    for marker in [
        "progressed-support comparison:",
        "normal autonomous hunt:",
        "normal progression guardian: Victory",
        "same fixture replay: PASS",
        "save schema v7 roundtrip=PASS",
    ] {
        if !balance.contains(marker) {
            return Err(format!(
                "integrated balance fixture omitted its required result: {marker}"
            ));
        }
    }

    let save = progression::run_save_scenario()?;
    for marker in [
        "schema v7",
        "reward idempotence:",
        "new-process JSON read smoke: PASS",
    ] {
        if !save.contains(marker) {
            return Err(format!(
                "integrated save fixture omitted its required result: {marker}"
            ));
        }
    }

    let mut output = String::from("Phase 3-F Pre-Renewal integration scenario: PASS\n");
    output.push_str("--- Integrated field, support, hunting, progression and replay ---\n");
    output.push_str(&balance);
    output.push_str("--- Save, restore and resumed reward continuity ---\n");
    output.push_str(&save);
    writeln!(output, "Phase 3-F composite result: PASS").unwrap();
    Ok(output)
}
