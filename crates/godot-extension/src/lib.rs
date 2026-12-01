use godot::prelude::*;
use healer_duty_core::{
    Command, ContentPack, EntityId, Health, HealthCondition, HealthObservation, PerceivedEvent,
    PerceivedEventKind, SenseLevel, Simulation, SimulationError,
};

struct HealerDutyExtension;

#[gdextension]
unsafe impl ExtensionLibrary for HealerDutyExtension {}

#[derive(GodotClass)]
#[class(init, base = RefCounted)]
struct HealerCore {
    simulation: Simulation,
    player_id: Option<EntityId>,
    ally_id: Option<EntityId>,
    content: Option<ContentPack>,
    pending_commands: Vec<Command>,
    observed_events: Vec<PerceivedEvent>,
    last_error: Option<String>,
}

#[godot_api]
impl HealerCore {
    #[func]
    fn initialize_demo(&mut self) -> bool {
        if self.player_id.is_some() && self.ally_id.is_some() {
            return true;
        }
        let content = match ContentPack::embedded_demo() {
            Ok(content) => content,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        let player_id = match self.simulation.spawn_entity(Health::new(100, 100)) {
            Ok(id) => id,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        let ally_id = match self.simulation.spawn_entity(Health::default()) {
            Ok(id) => id,
            Err(error) => {
                self.simulation.despawn_entity(player_id);
                self.last_error = Some(error.to_string());
                return false;
            }
        };

        self.player_id = Some(player_id);
        self.ally_id = Some(ally_id);
        self.content = Some(content);
        self.last_error = None;
        true
    }

    #[func]
    fn perception_view(&self) -> VarDictionary {
        let mut view_dictionary = VarDictionary::new();
        let (Some(observer), Some(ally)) = (self.player_id, self.ally_id) else {
            return view_dictionary;
        };
        let Ok(view) = self.simulation.perception_view(observer) else {
            return view_dictionary;
        };

        view_dictionary.set("observer", godot_id(observer));
        view_dictionary.set("sense_level", sense_level_name(view.sense_level()));
        let mut entities = VarArray::new();
        for entity in view.entities() {
            let mut entity_dictionary = VarDictionary::new();
            entity_dictionary.set("id", godot_id(entity.id()));
            let role = if entity.id() == observer {
                "player"
            } else if entity.id() == ally {
                "ally"
            } else {
                "entity"
            };
            entity_dictionary.set("role", role);
            match entity.health() {
                HealthObservation::Qualitative(condition) => {
                    entity_dictionary.set("health_mode", "qualitative");
                    entity_dictionary.set("condition", health_condition_name(condition));
                }
                HealthObservation::Percentage { rounded_percent } => {
                    entity_dictionary.set("health_mode", "percentage");
                    entity_dictionary.set("rounded_percent", i64::from(rounded_percent));
                }
                HealthObservation::Exact {
                    current_hp,
                    maximum_hp,
                } => {
                    entity_dictionary.set("health_mode", "exact");
                    entity_dictionary.set("current_hp", i64::from(current_hp));
                    entity_dictionary.set("maximum_hp", i64::from(maximum_hp));
                }
            }
            entities.push(&entity_dictionary);
        }
        view_dictionary.set("entities", &entities);
        view_dictionary
    }

    #[func]
    fn observed_events(&self) -> VarArray {
        let mut events = VarArray::new();
        for event in &self.observed_events {
            let mut dictionary = VarDictionary::new();
            dictionary.set("target", godot_id(event.target()));
            let name = match event.kind() {
                PerceivedEventKind::Damaged => "damage",
                PerceivedEventKind::Healed => "heal",
            };
            dictionary.set("kind", name);
            if let Some(amount) = event.amount() {
                dictionary.set("amount", i64::from(amount));
            }
            events.push(&dictionary);
        }
        events
    }

    #[func]
    fn advance_sense_stage(&mut self) -> GString {
        let Some(observer) = self.player_id else {
            return GString::new();
        };
        let Ok(level) = self.simulation.advance_sense_level(observer) else {
            return GString::new();
        };
        GString::from(sense_level_name(level))
    }

    #[func]
    fn current_tick(&self) -> i64 {
        i64::try_from(self.simulation.tick()).unwrap_or(i64::MAX)
    }

    #[func]
    fn last_error(&self) -> GString {
        self.last_error
            .as_deref()
            .map_or_else(GString::new, GString::from)
    }

    #[func]
    fn queue_damage(&mut self) -> bool {
        self.queue_skill("practice_damage")
    }

    #[func]
    fn queue_heal(&mut self) -> bool {
        self.queue_skill("basic_heal")
    }

    #[func]
    fn advance_fixed_tick(&mut self) -> i64 {
        match self.simulation.advance_fixed_tick(&self.pending_commands) {
            Ok(result) => {
                self.pending_commands.clear();
                let Some(observer) = self.player_id else {
                    self.observed_events.clear();
                    self.last_error = Some("player observer is not initialized".to_owned());
                    return -2;
                };
                self.observed_events =
                    match self.simulation.project_events(observer, result.events()) {
                        Ok(events) => events,
                        Err(error) => {
                            self.observed_events.clear();
                            self.last_error = Some(error.to_string());
                            return -2;
                        }
                    };
                self.last_error = None;
                i64::try_from(result.snapshot().tick()).unwrap_or(i64::MAX)
            }
            Err(SimulationError::TickOverflow) => {
                self.last_error = Some(SimulationError::TickOverflow.to_string());
                -1
            }
        }
    }
}

impl HealerCore {
    fn queue_skill(&mut self, skill_id: &str) -> bool {
        let (Some(target), Some(content)) = (self.ally_id, self.content.as_ref()) else {
            return false;
        };
        if self.simulation.world().entity(target).is_none() {
            self.last_error = Some(format!("target entity {} is not live", target.as_u64()));
            return false;
        }
        let command = match content.command_for(skill_id, target) {
            Ok(command) => command,
            Err(error) => {
                self.last_error = Some(error.to_string());
                return false;
            }
        };
        self.pending_commands.push(command);
        self.last_error = None;
        true
    }
}

fn godot_id(id: EntityId) -> i64 {
    i64::try_from(id.as_u64()).unwrap_or(i64::MAX)
}

const fn sense_level_name(level: SenseLevel) -> &'static str {
    match level {
        SenseLevel::Untrained => "untrained",
        SenseLevel::LifeSense => "life_sense",
        SenseLevel::Precise => "precise",
    }
}

const fn health_condition_name(condition: HealthCondition) -> &'static str {
    match condition {
        HealthCondition::Healthy => "healthy",
        HealthCondition::Wounded => "wounded",
        HealthCondition::Critical => "critical",
    }
}
