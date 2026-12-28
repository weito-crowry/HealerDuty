use healer_duty_core::{
    BehaviorCombatRequest, BehaviorDecision, BehaviorMovementRequest, CombatRequest, ContentPack,
    Faction, FieldActorIdentity, FieldActorKind, Health, LineOfSight, LineOfSightResults, Mana,
    PlayerBehaviorContext, RoutineProvider, RoutineProviderError, Simulation, WorldPosition,
};

struct PlayerDecision {
    decision: BehaviorDecision,
    calls: usize,
    observed_skill_ids: Vec<String>,
    observed_selected_distance: Option<f64>,
    observed_selected_los: LineOfSight,
}

impl RoutineProvider for PlayerDecision {
    fn decide_player_behavior(
        &mut self,
        context: &PlayerBehaviorContext<'_>,
    ) -> Result<BehaviorDecision, RoutineProviderError> {
        self.calls += 1;
        self.observed_skill_ids = context
            .skills()
            .iter()
            .map(|skill| skill.id().to_owned())
            .collect();
        self.observed_selected_distance = context.selected_target_distance_m();
        self.observed_selected_los = context.selected_target_line_of_sight();
        Ok(self.decision.clone())
    }
}

fn player_fixture() -> (ContentPack, Simulation, healer_duty_core::EntityId) {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(70, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    (content, simulation, player)
}

#[test]
fn player_slot_runs_on_four_tick_cadence_and_manual_request_wins() {
    let (content, mut simulation, player) = player_fixture();
    let decision = BehaviorDecision::default().with_combat(BehaviorCombatRequest::UseSkill {
        skill_id: "basic_heal".to_owned(),
        target: player,
    });
    let mut provider = PlayerDecision {
        decision,
        calls: 0,
        observed_skill_ids: Vec::new(),
        observed_selected_distance: None,
        observed_selected_los: LineOfSight::NotQueried,
    };
    let los = LineOfSightResults::new();

    assert!(
        simulation
            .decide_player_behavior(&content, Some(player), &los, false, true, &mut provider)
            .unwrap()
            .is_none()
    );
    assert_eq!(provider.calls, 0);

    for _ in 0..3 {
        assert!(
            simulation
                .decide_player_behavior(&content, Some(player), &los, false, false, &mut provider)
                .unwrap()
                .is_none()
        );
        simulation.advance_combat_tick(&content, &[], &los).unwrap();
    }
    let result = simulation
        .decide_player_behavior(&content, Some(player), &los, false, false, &mut provider)
        .unwrap()
        .expect("fourth upcoming tick invokes the selected player provider");
    assert_eq!(provider.calls, 1);
    assert!(
        provider
            .observed_skill_ids
            .contains(&"basic_heal".to_owned())
    );
    assert!(provider.observed_skill_ids.iter().all(|skill| {
        simulation
            .progression_character(player)
            .unwrap()
            .knows_skill(skill)
    }));
    let Some(CombatRequest::UseSkill {
        actor,
        target,
        skill_id,
        ..
    }) = result.request().cloned()
    else {
        panic!("legal player skill should resolve to a normal CombatRequest");
    };
    assert_eq!(actor, player);
    assert_eq!(target, player);
    assert_eq!(skill_id, "basic_heal");
    simulation
        .advance_combat_tick(
            &content,
            &[CombatRequest::use_skill(player, player, "basic_heal")],
            &los,
        )
        .unwrap();
    assert_eq!(
        simulation
            .combat_status(player)
            .unwrap()
            .cast()
            .unwrap()
            .skill_id(),
        "basic_heal"
    );
}

#[test]
fn player_slot_cannot_request_unlearned_skill_or_attack_outside_session() {
    let (content, mut simulation, _player) = player_fixture();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let unlearned = BehaviorDecision::default().with_combat(BehaviorCombatRequest::UseSkill {
        skill_id: "poison".to_owned(),
        target: enemy,
    });
    let mut provider = PlayerDecision {
        decision: unlearned,
        calls: 0,
        observed_skill_ids: Vec::new(),
        observed_selected_distance: None,
        observed_selected_los: LineOfSight::NotQueried,
    };
    for _ in 0..3 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    assert!(
        simulation
            .decide_player_behavior(
                &content,
                Some(enemy),
                &LineOfSightResults::new(),
                false,
                false,
                &mut provider
            )
            .is_err()
    );
    assert!(!provider.observed_skill_ids.contains(&"poison".to_owned()));

    provider.decision = BehaviorDecision::default().with_combat(BehaviorCombatRequest::UseSkill {
        skill_id: "magic_bolt".to_owned(),
        target: enemy,
    });
    simulation
        .advance_combat_tick(&content, &[], &LineOfSightResults::new())
        .unwrap();
    for _ in 0..3 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    assert!(
        simulation
            .decide_player_behavior(
                &content,
                Some(enemy),
                &LineOfSightResults::new(),
                false,
                false,
                &mut provider
            )
            .is_err()
    );
}

#[test]
fn player_slot_does_not_run_for_knocked_out_player() {
    let content = ContentPack::embedded_demo().unwrap();
    let mut simulation = Simulation::new();
    let player = simulation
        .spawn_entity_with_state(
            Health::new(0, 100),
            Mana::new(100, 100),
            Faction::Ally,
            WorldPosition::ZERO,
        )
        .unwrap();
    simulation
        .register_field_actor(
            &content,
            player,
            FieldActorIdentity::new(FieldActorKind::Player, "player", "Player"),
            None,
        )
        .unwrap();
    let mut provider = PlayerDecision {
        decision: BehaviorDecision::default(),
        calls: 0,
        observed_skill_ids: Vec::new(),
        observed_selected_distance: None,
        observed_selected_los: LineOfSight::NotQueried,
    };
    for _ in 0..3 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }
    assert!(
        simulation
            .decide_player_behavior(
                &content,
                None,
                &LineOfSightResults::new(),
                false,
                false,
                &mut provider
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(provider.calls, 0);
}

#[test]
fn player_slot_does_not_receive_exact_distance_to_unengaged_hostile() {
    let (content, mut simulation, _player) = player_fixture();
    let enemy = simulation
        .spawn_entity_with_state(
            Health::new(100, 100),
            Mana::default(),
            Faction::Enemy,
            WorldPosition::try_new(2.0, 0.0, 0.0).unwrap(),
        )
        .unwrap();
    let mut provider = PlayerDecision {
        decision: BehaviorDecision::default(),
        calls: 0,
        observed_skill_ids: Vec::new(),
        observed_selected_distance: None,
        observed_selected_los: LineOfSight::NotQueried,
    };
    for _ in 0..3 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }

    simulation
        .decide_player_behavior(
            &content,
            Some(enemy),
            &LineOfSightResults::new(),
            false,
            false,
            &mut provider,
        )
        .unwrap();

    assert_eq!(provider.observed_selected_distance, None);
    assert_eq!(provider.observed_selected_los, LineOfSight::NotQueried);
}

#[test]
fn player_slot_ignores_movement_when_auto_movement_is_disabled() {
    let (content, mut simulation, player) = player_fixture();
    let mut provider = PlayerDecision {
        decision: BehaviorDecision::default().with_movement(BehaviorMovementRequest::Stop),
        calls: 0,
        observed_skill_ids: Vec::new(),
        observed_selected_distance: None,
        observed_selected_los: LineOfSight::NotQueried,
    };
    for _ in 0..3 {
        simulation
            .advance_combat_tick(&content, &[], &LineOfSightResults::new())
            .unwrap();
    }

    let result = simulation
        .decide_player_behavior(
            &content,
            Some(player),
            &LineOfSightResults::new(),
            false,
            false,
            &mut provider,
        )
        .unwrap()
        .expect("the selected slot should still run with movement disabled");

    assert_eq!(provider.calls, 1);
    assert_eq!(result.movement(), None);
}
