use crate::content::{
    AreaTargetShape, AreaTargeting, AttackRangeClass, EffectDefinition, SkillDamageFormula,
};
use crate::{
    CombatRejectionReason, EntityId, InternalEffectEvent, LineOfSight, LineOfSightResults,
    ObservationTier, PerceptionAxis, PerceptionError, SimulationEvent, WorldPosition,
};

use super::{Simulation, combat::EffectAttribution};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct TelegraphId {
    caster: EntityId,
    started_at_tick: u64,
}

impl TelegraphId {
    pub const fn caster(self) -> EntityId {
        self.caster
    }

    pub const fn started_at_tick(self) -> u64 {
        self.started_at_tick
    }
}

/// Shape-only warning data for rendering. Damage and exact impact timing stay in core.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TelegraphVisual {
    id: TelegraphId,
    caster: EntityId,
    center: WorldPosition,
    direction: WorldPosition,
    shape: AreaTargetShape,
}

impl TelegraphVisual {
    pub const fn id(self) -> TelegraphId {
        self.id
    }

    pub const fn caster(self) -> EntityId {
        self.caster
    }

    pub const fn center(self) -> WorldPosition {
        self.center
    }

    pub const fn direction(self) -> WorldPosition {
        self.direction
    }

    pub const fn shape(self) -> AreaTargetShape {
        self.shape
    }
}

/// Telegraph geometry plus only the timing and attack details allowed for one observer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerceivedTelegraph {
    visual: TelegraphVisual,
    remaining_ticks: Option<u64>,
    impact_tick: Option<u64>,
    skill_name: Option<String>,
    base_damage: Option<u32>,
}

impl PerceivedTelegraph {
    pub const fn visual(&self) -> TelegraphVisual {
        self.visual
    }

    pub const fn remaining_ticks(&self) -> Option<u64> {
        self.remaining_ticks
    }

    pub const fn impact_tick(&self) -> Option<u64> {
        self.impact_tick
    }

    pub fn skill_name(&self) -> Option<&str> {
        self.skill_name.as_deref()
    }

    /// Base content damage per target; this is not a final damage forecast.
    pub const fn base_damage(&self) -> Option<u32> {
        self.base_damage
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct AreaCastSnapshot {
    pub visual: TelegraphVisual,
    pub impact_tick: u64,
}

impl Simulation {
    pub fn telegraph_visuals(&self) -> Vec<TelegraphVisual> {
        self.combatants
            .values()
            .filter_map(|state| state.cast.as_ref()?.area.map(|area| area.visual))
            .collect()
    }

    /// Projects active area casts using this observer's event-facing perception tier.
    pub fn perceived_telegraphs(
        &self,
        observer: EntityId,
        content: &crate::ContentPack,
    ) -> Result<Vec<PerceivedTelegraph>, PerceptionError> {
        let tier = self
            .perception_settings(observer)?
            .tier(PerceptionAxis::Telegraph);
        Ok(self
            .combatants
            .values()
            .filter_map(|state| {
                let cast = state.cast.as_ref()?;
                let area = cast.area?;
                let (remaining_ticks, impact_tick) = if tier == ObservationTier::None {
                    (None, None)
                } else {
                    (
                        Some(area.impact_tick.saturating_sub(self.tick)),
                        Some(area.impact_tick),
                    )
                };
                let skill = (tier == ObservationTier::Precise)
                    .then(|| content.skill(&cast.skill_id))
                    .flatten();
                let base_damage = if tier == ObservationTier::Precise {
                    content
                        .effects_for_skill(&cast.skill_id)
                        .and_then(|effects| {
                            let mut found_damage = false;
                            let amount = effects.into_iter().fold(0u32, |total, effect| {
                                if let EffectDefinition::Damage { amount } = effect {
                                    found_damage = true;
                                    total.saturating_add(amount)
                                } else {
                                    total
                                }
                            });
                            found_damage.then_some(amount)
                        })
                } else {
                    None
                };
                Some(PerceivedTelegraph {
                    visual: area.visual,
                    remaining_ticks,
                    impact_tick,
                    skill_name: skill.map(|definition| definition.display_name().to_owned()),
                    base_damage,
                })
            })
            .collect())
    }

    pub(super) fn snapshot_area_cast(
        &self,
        caster: EntityId,
        target: EntityId,
        targeting: AreaTargeting,
        impact_tick: u64,
    ) -> Option<AreaCastSnapshot> {
        let center = self.world.entity(caster)?.position();
        let target_position = self.world.entity(target)?.position();
        let direction = planar_direction(center, target_position)
            .or_else(|| self.facings.get(&caster).copied())
            .unwrap_or(WorldPosition::try_new(0.0, 0.0, -1.0).expect("finite forward direction"));
        let visual = TelegraphVisual {
            id: TelegraphId {
                caster,
                started_at_tick: self.tick,
            },
            caster,
            center,
            direction,
            shape: targeting.shape(),
        };
        Some(AreaCastSnapshot {
            visual,
            impact_tick,
        })
    }

    pub(super) fn resolve_area_cast(
        &mut self,
        caster: EntityId,
        skill_id: &str,
        skill_rank: u8,
        area: AreaCastSnapshot,
        content: &crate::ContentPack,
        line_of_sight: &LineOfSightResults,
    ) -> Result<(Vec<SimulationEvent>, Vec<InternalEffectEvent>), CombatRejectionReason> {
        if self.combat_session.rosters().is_some() && !self.actor_in_active_session(caster) {
            return Err(CombatRejectionReason::OutsideActiveSession);
        }
        let caster_entity = self
            .world
            .entity(caster)
            .filter(|entity| entity.is_alive())
            .ok_or(CombatRejectionReason::ActorDead)?;
        let skill = content
            .skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?;
        let rank_parameters = skill
            .rank_parameters(skill_rank)
            .ok_or(CombatRejectionReason::SkillRankNotLearned)?;
        debug_assert!(self.tick >= area.impact_tick);
        let mut events = Vec::new();
        let mut internal_effects = Vec::new();
        if !self
            .world
            .mana_mut(caster)
            .expect("live caster has mana")
            .consume(rank_parameters.mana_cost())
        {
            return Err(CombatRejectionReason::NotEnoughMana);
        }
        internal_effects.push(InternalEffectEvent::ManaSpent {
            actor: caster,
            amount: rank_parameters.mana_cost(),
        });

        let caster_faction = caster_entity.faction();
        let targets = self
            .world
            .entities()
            .into_iter()
            .filter(|entity| {
                entity.is_alive()
                    && caster_faction.is_hostile_to(entity.faction())
                    && self.actor_in_active_session(entity.id())
                    && inside_shape(area.visual, entity.position())
                    && line_of_sight.get(caster, entity.id()) == Some(LineOfSight::Clear)
            })
            .map(|entity| entity.id())
            .collect::<Vec<_>>();

        for effect in content
            .effects_for_skill(skill_id)
            .ok_or(CombatRejectionReason::UnknownSkill)?
        {
            match effect {
                EffectDefinition::Damage { amount } => {
                    for target in targets.iter().copied() {
                        let attribution = EffectAttribution {
                            source: caster,
                            skill_id: Some(skill_id),
                            status_id: None,
                        };
                        if skill.damage_formula() == Some(SkillDamageFormula::PreRenewalPhysical) {
                            let damage = self.resolve_pre_renewal_physical_damage(
                                caster,
                                target,
                                skill_rank,
                                amount,
                                rank_parameters.effect(),
                                content,
                            )?;
                            self.apply_pre_scaled_attack_damage_effect(
                                attribution,
                                target,
                                damage,
                                skill
                                    .attack_range_class()
                                    .unwrap_or(AttackRangeClass::Short),
                                content,
                                &mut events,
                                &mut internal_effects,
                            );
                        } else {
                            self.apply_damage_effect(
                                attribution,
                                target,
                                amount,
                                content,
                                &mut events,
                                &mut internal_effects,
                            );
                        }
                    }
                }
                _ => {
                    return Err(CombatRejectionReason::InvalidTarget);
                }
            }
        }

        let state = self
            .combatants
            .get_mut(&caster)
            .expect("live caster has combat state");
        state.cooldowns.insert(
            skill_id.to_owned(),
            self.tick
                .saturating_add(u64::from(rank_parameters.cooldown_ticks())),
        );
        state.recovery_until_tick = self
            .tick
            .saturating_add(u64::from(rank_parameters.recovery_ticks()));
        Ok((events, internal_effects))
    }
}

fn planar_direction(source: WorldPosition, target: WorldPosition) -> Option<WorldPosition> {
    let dx = target.x() - source.x();
    let dz = target.z() - source.z();
    let length = dx.hypot(dz);
    (length > 0.0001).then(|| {
        WorldPosition::try_new(dx / length, 0.0, dz / length).expect("normalized finite direction")
    })
}

pub(crate) fn telegraph_contains(visual: TelegraphVisual, target: WorldPosition) -> bool {
    area_shape_contains(visual.center(), visual.direction(), visual.shape(), target)
}

pub(crate) fn area_shape_contains(
    origin: WorldPosition,
    direction: WorldPosition,
    shape: AreaTargetShape,
    target: WorldPosition,
) -> bool {
    let dx = target.x() - origin.x();
    let dz = target.z() - origin.z();
    let distance = dx.hypot(dz);
    match shape {
        AreaTargetShape::Circle { radius_m } => distance <= f32::from(radius_m) + 0.0001,
        AreaTargetShape::Cone {
            range_m,
            half_angle_degrees,
        } => {
            if distance > f32::from(range_m) {
                return false;
            }
            if distance <= 0.0001 {
                return true;
            }
            let dot = (dx * direction.x() + dz * direction.z()) / distance;
            let minimum_dot = f32::from(half_angle_degrees).to_radians().cos();
            dot + 0.0001 >= minimum_dot
        }
    }
}

pub(crate) fn distance_to_telegraph_boundary(visual: TelegraphVisual, point: WorldPosition) -> f64 {
    let origin = visual.center();
    let dx = f64::from(point.x() - origin.x());
    let dz = f64::from(point.z() - origin.z());
    let distance = dx.hypot(dz);
    match visual.shape() {
        AreaTargetShape::Circle { radius_m } => (distance - f64::from(radius_m)).abs(),
        AreaTargetShape::Cone {
            range_m,
            half_angle_degrees,
        } => {
            let radius = f64::from(range_m);
            let half_angle = f64::from(half_angle_degrees).to_radians();
            let direction = visual.direction();
            let facing_angle = f64::from(direction.x()).atan2(f64::from(direction.z()));
            let point_angle = dx.atan2(dz);
            let angle_delta = normalize_angle(point_angle - facing_angle);
            let mut shortest = f64::INFINITY;
            for edge_angle in [-half_angle, half_angle] {
                let angle = facing_angle + edge_angle;
                let end_x = angle.sin() * radius;
                let end_z = angle.cos() * radius;
                shortest = shortest.min(point_segment_distance(dx, dz, 0.0, 0.0, end_x, end_z));
            }
            if angle_delta.abs() <= half_angle {
                shortest = shortest.min((distance - radius).abs());
            } else {
                for edge_angle in [-half_angle, half_angle] {
                    let angle = facing_angle + edge_angle;
                    let end_x = angle.sin() * radius;
                    let end_z = angle.cos() * radius;
                    shortest = shortest.min((dx - end_x).hypot(dz - end_z));
                }
            }
            shortest
        }
    }
}

fn normalize_angle(mut angle: f64) -> f64 {
    while angle > std::f64::consts::PI {
        angle -= std::f64::consts::TAU;
    }
    while angle < -std::f64::consts::PI {
        angle += std::f64::consts::TAU;
    }
    angle
}

fn point_segment_distance(
    point_x: f64,
    point_z: f64,
    start_x: f64,
    start_z: f64,
    end_x: f64,
    end_z: f64,
) -> f64 {
    let segment_x = end_x - start_x;
    let segment_z = end_z - start_z;
    let segment_length_squared = segment_x * segment_x + segment_z * segment_z;
    let projection = if segment_length_squared <= f64::EPSILON {
        0.0
    } else {
        ((point_x - start_x) * segment_x + (point_z - start_z) * segment_z) / segment_length_squared
    }
    .clamp(0.0, 1.0);
    (point_x - (start_x + projection * segment_x))
        .hypot(point_z - (start_z + projection * segment_z))
}

fn inside_shape(visual: TelegraphVisual, target: WorldPosition) -> bool {
    telegraph_contains(visual, target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(x: f32, y: f32, z: f32) -> WorldPosition {
        WorldPosition::try_new(x, y, z).unwrap()
    }

    fn circle_visual() -> TelegraphVisual {
        let caster = EntityId::from_raw(7);
        TelegraphVisual {
            id: TelegraphId {
                caster,
                started_at_tick: 1,
            },
            caster,
            center: position(0.0, 0.0, 0.0),
            direction: position(0.0, 0.0, -1.0),
            shape: AreaTargetShape::Circle { radius_m: 5 },
        }
    }

    #[test]
    fn circle_contains_horizontal_boundary_and_ignores_height() {
        let visual = circle_visual();
        assert!(telegraph_contains(visual, position(3.0, 100.0, 4.0)));
        assert!(!telegraph_contains(visual, position(3.01, 0.0, 4.0)));
        assert!(area_shape_contains(
            visual.center(),
            visual.direction(),
            visual.shape(),
            visual.center(),
        ));
    }

    #[test]
    fn circle_boundary_distance_supports_inside_and_outside_safety_checks() {
        let visual = circle_visual();
        assert!(
            (distance_to_telegraph_boundary(visual, position(0.0, 0.0, 2.0)) - 3.0).abs() < 0.0001
        );
        assert!(
            (distance_to_telegraph_boundary(visual, position(0.0, 0.0, 7.0)) - 2.0).abs() < 0.0001
        );
    }

    #[test]
    fn cone_keeps_its_directional_edge_after_circle_support() {
        let visual = TelegraphVisual {
            shape: AreaTargetShape::Cone {
                range_m: 5,
                half_angle_degrees: 35,
            },
            ..circle_visual()
        };
        assert!(telegraph_contains(visual, position(0.0, 0.0, -5.0)));
        assert!(!telegraph_contains(visual, position(3.0, 0.0, -4.0)));
        assert!(distance_to_telegraph_boundary(visual, position(0.0, 0.0, -5.0)).abs() < 0.0001);
    }
}
