use healer_duty_core::{EntityId, Health, Simulation};

#[test]
fn entity_ids_are_unique_stable_and_not_reused_after_despawn() {
    let mut simulation = Simulation::new();
    let first = simulation
        .spawn_entity(Health::new(20, 100))
        .expect("first entity should be created");
    let second = simulation
        .spawn_entity(Health::new(50, 80))
        .expect("second entity should be created");

    assert_ne!(first, second);
    assert_eq!(simulation.world().entity(first).unwrap().current_hp(), 20);
    assert_eq!(simulation.world().entity(second).unwrap().current_hp(), 50);
    assert_eq!(
        simulation
            .world()
            .entities()
            .iter()
            .map(|entity| entity.id())
            .collect::<Vec<_>>(),
        vec![first, second]
    );

    assert!(simulation.despawn_entity(first));
    assert!(simulation.world().entity(first).is_none());
    assert!(!simulation.despawn_entity(EntityId::from_raw(u64::MAX)));

    let third = simulation
        .spawn_entity(Health::new(10, 10))
        .expect("entity creation should continue after despawn");
    assert!(third.as_u64() > second.as_u64());
    assert!(simulation.world().entity(first).is_none());
}

#[test]
fn unknown_entity_id_has_no_entity_in_world() {
    let simulation = Simulation::new();
    let unknown = EntityId::from_raw(99);

    assert!(simulation.world().entity(unknown).is_none());
}
