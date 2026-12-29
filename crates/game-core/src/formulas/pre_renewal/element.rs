use crate::Element;

/// Holy attacker attribute multiplier from the pinned Pre-Renewal attribute table.
///
/// Negative Holy-vs-Holy ratios are clamped to zero because the pinned battle config has
/// `attribute_recover: no`. This intentionally implements only the Holy attacker row.
pub const fn holy_attribute_multiplier_basis_points(
    defense_element: Element,
    defense_level: u8,
) -> Option<u16> {
    let row = match defense_level {
        1 => [
            10_000, 10_000, 10_000, 10_000, 10_000, 10_000, 0, 12_500, 10_000, 15_000,
        ],
        2 => [
            10_000, 10_000, 10_000, 10_000, 10_000, 10_000, 0, 15_000, 10_000, 17_500,
        ],
        3 => [
            10_000, 10_000, 10_000, 10_000, 10_000, 12_500, 0, 17_500, 10_000, 20_000,
        ],
        4 => [
            10_000, 7_500, 7_500, 7_500, 7_500, 12_500, 0, 20_000, 10_000, 20_000,
        ],
        _ => return None,
    };
    Some(
        row[match defense_element {
            Element::Neutral => 0,
            Element::Water => 1,
            Element::Earth => 2,
            Element::Fire => 3,
            Element::Wind => 4,
            Element::Poison => 5,
            Element::Holy => 6,
            Element::Dark => 7,
            Element::Ghost => 8,
            Element::Undead => 9,
        }],
    )
}

/// Applies the pinned Holy attribute row to an already-calculated damage amount.
#[must_use]
pub fn holy_attribute_damage(
    amount: u32,
    defense_element: Element,
    defense_level: u8,
) -> Option<u32> {
    let multiplier = u64::from(holy_attribute_multiplier_basis_points(
        defense_element,
        defense_level,
    )?);
    Some((u64::from(amount) * multiplier / 10_000).min(u64::from(u32::MAX)) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holy_attribute_row_matches_pre_renewal_levels_and_clamps_negative_ratio() {
        let expected = [
            [100, 100, 100, 100, 100, 100, 0, 125, 100, 150],
            [100, 100, 100, 100, 100, 100, 0, 150, 100, 175],
            [100, 100, 100, 100, 100, 125, 0, 175, 100, 200],
            [100, 75, 75, 75, 75, 125, 0, 200, 100, 200],
        ];
        let elements = [
            Element::Neutral,
            Element::Water,
            Element::Earth,
            Element::Fire,
            Element::Wind,
            Element::Poison,
            Element::Holy,
            Element::Dark,
            Element::Ghost,
            Element::Undead,
        ];
        for (level_index, row) in expected.into_iter().enumerate() {
            for (element, percent) in elements.into_iter().zip(row) {
                assert_eq!(
                    holy_attribute_multiplier_basis_points(element, level_index as u8 + 1),
                    Some(percent * 100),
                    "level={}, element={element:?}",
                    level_index + 1,
                );
            }
        }
        assert_eq!(holy_attribute_damage(101, Element::Undead, 1), Some(151));
        assert_eq!(holy_attribute_damage(101, Element::Holy, 4), Some(0));
        assert_eq!(holy_attribute_damage(101, Element::Neutral, 0), None);
        assert_eq!(holy_attribute_damage(101, Element::Neutral, 5), None);
    }
}
