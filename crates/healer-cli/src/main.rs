use healer_duty_core::{Simulation, TickInput};

fn main() {
    let sample = [
        ("idle", TickInput::idle()),
        ("damage 22", TickInput::new(22, 0)),
        ("heal 12", TickInput::new(0, 12)),
        ("heal 80 (capped)", TickInput::new(0, 80)),
    ];
    let mut simulation = Simulation::default();

    println!("HealerDuty fixed-tick sample");
    for (label, input) in sample {
        let state = simulation.advance_fixed_tick(input);
        println!(
            "tick={} action={label} hp={}/{}",
            state.tick(),
            state.current_hp(),
            state.maximum_hp()
        );
    }
}
