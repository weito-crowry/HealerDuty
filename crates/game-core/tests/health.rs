use healer_duty_core::{Health, Simulation, TickInput};

#[test]
fn initial_hp_is_clamped_to_maximum() {
    let health = Health::new(140, 100);

    assert_eq!(health.current_hp(), 100);
    assert_eq!(health.maximum_hp(), 100);
}

#[test]
fn damage_cannot_reduce_hp_below_zero() {
    let mut health = Health::new(35, 100);

    assert_eq!(health.apply_damage(50), 35);
    assert_eq!(health.current_hp(), 0);
    assert_eq!(health.apply_damage(10), 0);
}

#[test]
fn healing_cannot_exceed_maximum_hp() {
    let mut health = Health::new(90, 100);

    assert_eq!(health.heal(25), 10);
    assert_eq!(health.current_hp(), 100);
    assert_eq!(health.heal(1), 0);
}

#[test]
fn fixed_tick_inputs_are_deterministic_and_apply_damage_before_healing() {
    let actions = [
        TickInput::new(15, 5),
        TickInput::idle(),
        TickInput::new(0, 120),
    ];
    let mut first = Simulation::new(Health::new(70, 100));
    let mut second = Simulation::new(Health::new(70, 100));

    let first_snapshots: Vec<_> = actions
        .into_iter()
        .map(|action| first.advance_fixed_tick(action))
        .collect();
    let second_snapshots: Vec<_> = actions
        .into_iter()
        .map(|action| second.advance_fixed_tick(action))
        .collect();

    assert_eq!(first_snapshots, second_snapshots);
    assert_eq!(first_snapshots[0].tick(), 1);
    assert_eq!(first_snapshots[0].current_hp(), 60);
    assert_eq!(first_snapshots[1].tick(), 2);
    assert_eq!(first_snapshots[1].current_hp(), 60);
    assert_eq!(first_snapshots[2].tick(), 3);
    assert_eq!(first_snapshots[2].current_hp(), 100);
}
