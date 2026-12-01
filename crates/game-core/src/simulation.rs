use crate::Health;

/// Damage and healing applied during one fixed simulation tick.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TickInput {
    damage: u32,
    healing: u32,
}

impl TickInput {
    pub const fn new(damage: u32, healing: u32) -> Self {
        Self { damage, healing }
    }

    pub const fn idle() -> Self {
        Self::new(0, 0)
    }
}

/// The minimal combat state shared by the CLI and the Godot adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Simulation {
    health: Health,
    tick: u64,
}

impl Simulation {
    pub const fn new(health: Health) -> Self {
        Self { health, tick: 0 }
    }

    pub fn current_hp(&self) -> u32 {
        self.health.current_hp()
    }

    pub fn maximum_hp(&self) -> u32 {
        self.health.maximum_hp()
    }

    pub const fn tick(&self) -> u64 {
        self.tick
    }

    pub fn apply_damage(&mut self, amount: u32) -> u32 {
        self.health.apply_damage(amount)
    }

    pub fn heal(&mut self, amount: u32) -> u32 {
        self.health.heal(amount)
    }

    /// Advances one deterministic tick: increment, damage, then healing.
    pub fn advance_fixed_tick(&mut self, input: TickInput) -> SimulationSnapshot {
        self.tick = self.tick.saturating_add(1);
        self.health.apply_damage(input.damage);
        self.health.heal(input.healing);

        SimulationSnapshot {
            tick: self.tick,
            current_hp: self.current_hp(),
            maximum_hp: self.maximum_hp(),
        }
    }
}

impl Default for Simulation {
    fn default() -> Self {
        Self::new(Health::default())
    }
}

/// Immutable result after a fixed tick.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SimulationSnapshot {
    tick: u64,
    current_hp: u32,
    maximum_hp: u32,
}

impl SimulationSnapshot {
    pub const fn tick(self) -> u64 {
        self.tick
    }

    pub const fn current_hp(self) -> u32 {
        self.current_hp
    }

    pub const fn maximum_hp(self) -> u32 {
        self.maximum_hp
    }
}
