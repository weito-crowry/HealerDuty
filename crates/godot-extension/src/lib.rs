use godot::prelude::*;
use healer_duty_core::{Command, EntityId, Health, Simulation, SimulationError};

struct HealerDutyExtension;

#[gdextension]
unsafe impl ExtensionLibrary for HealerDutyExtension {}

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct HealerCore {
    simulation: Simulation,
    ally_id: Option<EntityId>,
    pending_commands: Vec<Command>,
}

#[godot_api]
impl HealerCore {
    #[func]
    fn initialize_demo(&mut self) -> bool {
        if self.ally_id.is_some() {
            return true;
        }

        match self.simulation.spawn_entity(Health::default()) {
            Ok(id) => {
                self.ally_id = Some(id);
                true
            }
            Err(_) => false,
        }
    }

    #[func]
    fn current_hp(&self) -> i64 {
        self.ally_entity()
            .map_or(0, |entity| i64::from(entity.current_hp()))
    }

    #[func]
    fn maximum_hp(&self) -> i64 {
        self.ally_entity()
            .map_or(0, |entity| i64::from(entity.maximum_hp()))
    }

    #[func]
    fn current_tick(&self) -> i64 {
        i64::try_from(self.simulation.tick()).unwrap_or(i64::MAX)
    }

    #[func]
    fn queue_damage(&mut self, amount: i64) -> bool {
        self.queue_command(amount, true)
    }

    #[func]
    fn queue_heal(&mut self, amount: i64) -> bool {
        self.queue_command(amount, false)
    }

    #[func]
    fn advance_fixed_tick(&mut self) -> i64 {
        match self.simulation.advance_fixed_tick(&self.pending_commands) {
            Ok(result) => {
                self.pending_commands.clear();
                i64::try_from(result.snapshot().tick()).unwrap_or(i64::MAX)
            }
            Err(SimulationError::TickOverflow) => -1,
        }
    }

    #[func]
    fn status_text(&self) -> GString {
        let text = format!(
            "HP {}/{} | tick {}",
            self.current_hp(),
            self.maximum_hp(),
            self.simulation.tick()
        );
        GString::from(text.as_str())
    }
}

impl HealerCore {
    fn ally_entity(&self) -> Option<healer_duty_core::EntitySnapshot> {
        self.ally_id
            .and_then(|id| self.simulation.world().entity(id))
    }

    fn queue_command(&mut self, amount: i64, is_damage: bool) -> bool {
        let Some(target) = self.ally_id else {
            return false;
        };
        let Ok(amount) = u32::try_from(amount) else {
            return false;
        };
        if amount == 0 || self.simulation.world().entity(target).is_none() {
            return false;
        }

        let command = if is_damage {
            Command::Damage { target, amount }
        } else {
            Command::Heal { target, amount }
        };
        self.pending_commands.push(command);
        true
    }
}
