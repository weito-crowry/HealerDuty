use healer_duty_core::{
    EntityId, Health, LineOfSight, Simulation, SpaceQuery, SpatialQueryError, WorldPosition,
};

#[test]
fn world_position_rejects_non_finite_components() {
    let position = WorldPosition::try_new(1.25, -2.0, 5.5).unwrap();
    assert_eq!(position.x(), 1.25);
    assert_eq!(position.y(), -2.0);
    assert_eq!(position.z(), 5.5);

    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(WorldPosition::try_new(invalid, 0.0, 0.0).is_err());
        assert!(WorldPosition::try_new(0.0, invalid, 0.0).is_err());
        assert!(WorldPosition::try_new(0.0, 0.0, invalid).is_err());
    }
}

#[test]
fn position_commit_rejects_invalid_batches_atomically() {
    let mut simulation = Simulation::new();
    let live = simulation.spawn_entity(Health::default()).unwrap();
    let removed = simulation.spawn_entity(Health::default()).unwrap();
    let before = simulation.snapshot();
    let first_position = WorldPosition::try_new(1.0, 0.0, 0.0).unwrap();
    let second_position = WorldPosition::try_new(2.0, 0.0, 0.0).unwrap();

    assert!(
        simulation
            .commit_space_positions(&[
                (live, first_position),
                (EntityId::from_raw(99), second_position),
            ])
            .is_err()
    );
    assert_eq!(simulation.snapshot(), before);

    assert!(simulation.despawn_entity(removed));
    let after_despawn = simulation.snapshot();
    assert!(
        simulation
            .commit_space_positions(&[(removed, second_position)])
            .is_err()
    );
    assert_eq!(simulation.snapshot(), after_despawn);

    assert!(
        simulation
            .commit_space_positions(&[(live, first_position), (live, second_position)])
            .is_err()
    );
    assert_eq!(simulation.snapshot(), after_despawn);

    simulation
        .commit_space_positions(&[(live, first_position)])
        .unwrap();
    assert_eq!(
        simulation.world().entity(live).unwrap().position(),
        first_position
    );
}

#[test]
fn target_space_uses_three_dimensional_inclusive_range() {
    let mut simulation = Simulation::new();
    let source = simulation
        .spawn_entity_at(Health::default(), WorldPosition::ZERO)
        .unwrap();
    let target = simulation
        .spawn_entity_at(
            Health::default(),
            WorldPosition::try_new(3.0, 4.0, 12.0).unwrap(),
        )
        .unwrap();
    let clear_space = FixtureSpace;

    let at_boundary = simulation
        .evaluate_target_space(source, target, 13.0, &clear_space)
        .unwrap();
    assert_eq!(at_boundary.distance_m(), 13.0);
    assert!(at_boundary.within_range());
    assert_eq!(at_boundary.line_of_sight(), LineOfSight::Clear);
    assert!(at_boundary.can_target());

    let outside = simulation
        .evaluate_target_space(source, target, 12.99, &clear_space)
        .unwrap();
    assert!(!outside.within_range());
    assert_eq!(outside.line_of_sight(), LineOfSight::NotQueried);
    assert!(!outside.can_target());

    let same_position = simulation
        .spawn_entity_at(Health::default(), WorldPosition::ZERO)
        .unwrap();
    let same_place = simulation
        .evaluate_target_space(source, same_position, 0.0, &clear_space)
        .unwrap();
    assert_eq!(same_place.distance_m(), 0.0);
    assert!(same_place.can_target());

    assert_eq!(
        simulation.evaluate_target_space(source, target, f64::INFINITY, &clear_space),
        Err(SpatialQueryError::InvalidRange)
    );
}

#[test]
fn fixture_space_query_distinguishes_clear_and_blocked_rays() {
    let mut simulation = Simulation::new();
    let source = simulation
        .spawn_entity_at(
            Health::default(),
            WorldPosition::try_new(0.0, 1.0, 0.0).unwrap(),
        )
        .unwrap();
    let target = simulation
        .spawn_entity_at(
            Health::default(),
            WorldPosition::try_new(2.0, 1.0, 0.0).unwrap(),
        )
        .unwrap();
    let blocker = BoxFixture {
        minimum: WorldPosition::try_new(0.9, 0.0, -0.5).unwrap(),
        maximum: WorldPosition::try_new(1.1, 2.0, 0.5).unwrap(),
    };

    let blocked = simulation
        .evaluate_target_space(source, target, 5.0, &blocker)
        .unwrap();
    assert_eq!(blocked.line_of_sight(), LineOfSight::Blocked);
    assert!(!blocked.can_target());

    let elevated_source = simulation
        .spawn_entity_at(
            Health::default(),
            WorldPosition::try_new(0.0, 3.0, 0.0).unwrap(),
        )
        .unwrap();
    let elevated_target = simulation
        .spawn_entity_at(
            Health::default(),
            WorldPosition::try_new(2.0, 3.0, 0.0).unwrap(),
        )
        .unwrap();
    let clear = simulation
        .evaluate_target_space(elevated_source, elevated_target, 5.0, &blocker)
        .unwrap();
    assert_eq!(clear.line_of_sight(), LineOfSight::Clear);
    assert!(clear.can_target());
}

#[test]
fn identical_position_commit_sequences_yield_equal_snapshots() {
    let mut first = Simulation::new();
    let mut second = Simulation::new();
    let first_a = first.spawn_entity(Health::default()).unwrap();
    let first_b = first.spawn_entity(Health::default()).unwrap();
    let second_a = second.spawn_entity(Health::default()).unwrap();
    let second_b = second.spawn_entity(Health::default()).unwrap();
    let position_a = WorldPosition::try_new(-4.0, 0.0, 2.0).unwrap();
    let position_b = WorldPosition::try_new(7.0, 0.5, -3.0).unwrap();

    first
        .commit_space_positions(&[(first_a, position_a), (first_b, position_b)])
        .unwrap();
    second
        .commit_space_positions(&[(second_b, position_b), (second_a, position_a)])
        .unwrap();

    assert_eq!(first.snapshot(), second.snapshot());
}

#[derive(Default)]
struct FixtureSpace;

impl SpaceQuery for FixtureSpace {
    fn line_of_sight(&self, _from: WorldPosition, _to: WorldPosition) -> bool {
        true
    }
}

struct BoxFixture {
    minimum: WorldPosition,
    maximum: WorldPosition,
}

impl SpaceQuery for BoxFixture {
    fn line_of_sight(&self, from: WorldPosition, to: WorldPosition) -> bool {
        !segment_intersects_box(from, to, self.minimum, self.maximum)
    }
}

fn segment_intersects_box(
    from: WorldPosition,
    to: WorldPosition,
    minimum: WorldPosition,
    maximum: WorldPosition,
) -> bool {
    let origin = [from.x(), from.y(), from.z()];
    let direction = [to.x() - from.x(), to.y() - from.y(), to.z() - from.z()];
    let lower = [minimum.x(), minimum.y(), minimum.z()];
    let upper = [maximum.x(), maximum.y(), maximum.z()];
    let mut entry = 0.0_f32;
    let mut exit = 1.0_f32;

    for axis in 0..3 {
        if direction[axis] == 0.0 {
            if origin[axis] < lower[axis] || origin[axis] > upper[axis] {
                return false;
            }
            continue;
        }

        let first = (lower[axis] - origin[axis]) / direction[axis];
        let second = (upper[axis] - origin[axis]) / direction[axis];
        entry = entry.max(first.min(second));
        exit = exit.min(first.max(second));
        if entry > exit {
            return false;
        }
    }

    true
}
