use healer_duty_core::Health;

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
