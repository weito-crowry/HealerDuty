use serde::{Deserialize, Serialize};

/// A bounded HP value. The current value is always at most the maximum value.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Health {
    current_hp: u32,
    maximum_hp: u32,
}

/// Internal details of one ordinary healing attempt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HealingOutcome {
    hp_before: u32,
    hp_after: u32,
    requested: u32,
    effective: u32,
    overheal: u32,
}

impl HealingOutcome {
    pub const fn hp_before(self) -> u32 {
        self.hp_before
    }

    pub const fn hp_after(self) -> u32 {
        self.hp_after
    }

    pub const fn requested(self) -> u32 {
        self.requested
    }

    pub const fn effective(self) -> u32 {
        self.effective
    }

    pub const fn overheal(self) -> u32 {
        self.overheal
    }
}

/// A bounded MP value. The current value is always at most its maximum.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Mana {
    current_mp: u32,
    maximum_mp: u32,
}

impl Mana {
    pub fn new(current_mp: u32, maximum_mp: u32) -> Self {
        Self {
            current_mp: current_mp.min(maximum_mp),
            maximum_mp,
        }
    }

    pub const fn current_mp(self) -> u32 {
        self.current_mp
    }

    pub const fn maximum_mp(self) -> u32 {
        self.maximum_mp
    }

    pub(crate) const fn is_valid(self) -> bool {
        self.current_mp <= self.maximum_mp
    }

    pub fn consume(&mut self, amount: u32) -> bool {
        if self.current_mp < amount {
            return false;
        }
        self.current_mp -= amount;
        true
    }

    pub fn restore(&mut self, amount: u32) -> u32 {
        let before = self.current_mp;
        self.current_mp = self.current_mp.saturating_add(amount).min(self.maximum_mp);
        self.current_mp - before
    }

    pub(crate) fn set_for_revive(&mut self, current_mp: u32) -> u32 {
        let previous = self.current_mp;
        self.current_mp = current_mp.min(self.maximum_mp);
        self.current_mp.saturating_sub(previous)
    }

    #[cfg(test)]
    pub(crate) fn set_current(&mut self, current_mp: u32) {
        self.current_mp = current_mp.min(self.maximum_mp);
    }

    pub(crate) fn reset(&mut self) {
        self.current_mp = self.maximum_mp;
    }

    pub(crate) fn set_maximum(&mut self, maximum_mp: u32) {
        self.maximum_mp = maximum_mp;
        self.current_mp = self.current_mp.min(maximum_mp);
    }
}

impl Default for Mana {
    fn default() -> Self {
        Self::new(100, 100)
    }
}

impl Health {
    /// Creates a health value, clamping the current HP to the maximum.
    pub fn new(current_hp: u32, maximum_hp: u32) -> Self {
        Self {
            current_hp: current_hp.min(maximum_hp),
            maximum_hp,
        }
    }

    pub fn current_hp(self) -> u32 {
        self.current_hp
    }

    pub fn maximum_hp(self) -> u32 {
        self.maximum_hp
    }

    pub(crate) const fn is_valid(self) -> bool {
        self.current_hp <= self.maximum_hp
    }

    /// Applies damage and returns the amount of HP actually lost.
    pub fn apply_damage(&mut self, amount: u32) -> u32 {
        let previous_hp = self.current_hp;
        self.current_hp = self.current_hp.saturating_sub(amount);
        previous_hp - self.current_hp
    }

    /// Restores HP and returns the amount actually restored.
    pub fn heal(&mut self, amount: u32) -> u32 {
        self.apply_healing(amount).effective()
    }

    /// Applies an ordinary heal without reviving an entity at zero HP.
    pub fn apply_healing(&mut self, requested: u32) -> HealingOutcome {
        let hp_before = self.current_hp;
        if hp_before == 0 {
            return HealingOutcome {
                hp_before,
                hp_after: hp_before,
                requested,
                effective: 0,
                overheal: 0,
            };
        }
        self.current_hp = self
            .current_hp
            .saturating_add(requested)
            .min(self.maximum_hp);
        let effective = self.current_hp - hp_before;
        HealingOutcome {
            hp_before,
            hp_after: self.current_hp,
            requested,
            effective,
            overheal: requested - effective,
        }
    }

    pub(crate) fn reset_to_max(&mut self) {
        self.current_hp = self.maximum_hp;
    }

    pub(crate) fn revive(&mut self, current_hp: u32) -> bool {
        if self.current_hp != 0 || self.maximum_hp == 0 {
            return false;
        }
        self.current_hp = current_hp.clamp(1, self.maximum_hp);
        true
    }

    pub(crate) fn set_maximum(&mut self, maximum_hp: u32) {
        self.maximum_hp = maximum_hp;
        self.current_hp = self.current_hp.min(maximum_hp);
    }
}

impl Default for Health {
    fn default() -> Self {
        Self::new(70, 100)
    }
}

#[cfg(test)]
mod tests {
    use super::Mana;

    #[test]
    fn mana_is_bounded_and_consumes_or_restores_only_available_amount() {
        let mut mana = Mana::new(120, 100);
        assert_eq!(mana.current_mp(), 100);
        assert!(!mana.consume(101));
        assert_eq!(mana.current_mp(), 100);
        assert!(mana.consume(30));
        assert_eq!(mana.current_mp(), 70);
        assert_eq!(mana.restore(50), 30);
        assert_eq!(mana.current_mp(), 100);
        assert_eq!(mana.restore(u32::MAX), 0);
        mana.set_current(150);
        assert_eq!(mana.current_mp(), 100);
        mana.set_current(0);
        assert_eq!(mana.current_mp(), 0);
    }
}
