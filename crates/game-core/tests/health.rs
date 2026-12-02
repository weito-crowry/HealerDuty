use healer_duty_core::Health;

#[test]
fn ordinary_healing_does_not_revive_zero_hp() {
    let mut health = Health::new(0, 100);

    assert_eq!(health.heal(25), 0);
    assert_eq!(health.current_hp(), 0);
}
