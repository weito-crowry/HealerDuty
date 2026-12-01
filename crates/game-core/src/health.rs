/// A bounded HP value. The current value is always at most the maximum value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Health {
    current_hp: u32,
    maximum_hp: u32,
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

    /// Applies damage and returns the amount of HP actually lost.
    pub fn apply_damage(&mut self, amount: u32) -> u32 {
        let previous_hp = self.current_hp;
        self.current_hp = self.current_hp.saturating_sub(amount);
        previous_hp - self.current_hp
    }

    /// Restores HP and returns the amount actually restored.
    pub fn heal(&mut self, amount: u32) -> u32 {
        let previous_hp = self.current_hp;
        self.current_hp = self.current_hp.saturating_add(amount).min(self.maximum_hp);
        self.current_hp - previous_hp
    }
}

impl Default for Health {
    fn default() -> Self {
        Self::new(70, 100)
    }
}
