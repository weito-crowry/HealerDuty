use godot::prelude::*;
use healer_duty_core::{Simulation, TickInput};

struct HealerDutyExtension;

#[gdextension]
unsafe impl ExtensionLibrary for HealerDutyExtension {}

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct HealerCore {
    simulation: Simulation,
}

#[godot_api]
impl HealerCore {
    #[func]
    fn current_hp(&self) -> i64 {
        i64::from(self.simulation.current_hp())
    }

    #[func]
    fn maximum_hp(&self) -> i64 {
        i64::from(self.simulation.maximum_hp())
    }

    #[func]
    fn current_tick(&self) -> i64 {
        i64::try_from(self.simulation.tick()).unwrap_or(i64::MAX)
    }

    #[func]
    fn apply_damage(&mut self, amount: i64) -> i64 {
        i64::from(self.simulation.apply_damage(to_hp_amount(amount)))
    }

    #[func]
    fn heal(&mut self, amount: i64) -> i64 {
        i64::from(self.simulation.heal(to_hp_amount(amount)))
    }

    #[func]
    fn advance_fixed_tick(&mut self) -> i64 {
        let state = self.simulation.advance_fixed_tick(TickInput::idle());
        i64::try_from(state.tick()).unwrap_or(i64::MAX)
    }

    #[func]
    fn status_text(&self) -> GString {
        let text = format!(
            "HP {}/{} | tick {}",
            self.simulation.current_hp(),
            self.simulation.maximum_hp(),
            self.simulation.tick()
        );
        GString::from(text.as_str())
    }
}

fn to_hp_amount(amount: i64) -> u32 {
    if amount <= 0 {
        0
    } else {
        amount.min(i64::from(u32::MAX)) as u32
    }
}
