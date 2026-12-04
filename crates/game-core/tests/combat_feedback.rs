use healer_duty_core::{
    CombatFeedbackKind, CombatRequest, ContentPack, DiagnosticCommand, EntityId, Faction, Health,
    LineOfSightResults, Mana, ObservationTier, PerceptionAxis, SenseLevel, Simulation,
    StatusClassification, WorldPosition,
};

const CONTENT_JSON: &str = r#"
{
  "effects": [
    {"id":"heal_25","kind":"heal","amount":25},
    {"id":"hit_10","kind":"damage","amount":10},
    {"id":"apply_ward","kind":"apply_status","status_id":"ward"},
    {"id":"apply_poison","kind":"apply_status","status_id":"poison"},
    {"id":"cleanse_one","kind":"cleanse","maximum_count":1},
    {"id":"slow_hit","kind":"damage","amount":4},
    {"id":"restore_mana","kind":"restore_resource","resource":"mp","amount":30},
    {"id":"raise_threat","kind":"modify_threat","mode":"taunt","margin":50},
    {"id":"fatal_hit","kind":"damage","amount":200},
    {"id":"revive_effect","kind":"revive","hp_percent":30,"mp_percent":10}
  ],
  "statuses": [
    {"id":"ward","short_name":"守護","description":"盾で受ける","classification":"beneficial","duration_ticks":20,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"shield","amount":20}]},
    {"id":"poison","short_name":"毒","classification":"harmful","duration_ticks":50,"period_ticks":10,"dispellable":true,"stacking":"refresh","modifiers":[{"kind":"dot","amount":1}]}
  ],
  "skills": [
    {"id":"heal","display_name":"回復","effect_id":"heal_25","target":"friendly","range_m":12,"requires_line_of_sight":false,"mana_cost":5,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false},
    {"id":"ward","effect_id":"apply_ward","target":"friendly","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false},
    {"id":"poison","effect_id":"apply_poison","target":"hostile","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false},
    {"id":"cleanse","effect_id":"cleanse_one","target":"friendly","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false},
    {"id":"hit","effect_id":"hit_10","target":"hostile","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false},
    {"id":"slow_attack","display_name":"敵の隠し技","effect_id":"slow_hit","target":"hostile","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":2,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false},
    {"id":"fatal_attack","effect_id":"fatal_hit","target":"hostile","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false},
    {"id":"resurrect","effect_id":"revive_effect","target":"friendly_knocked_out","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false}
    ,{"id":"restore","effect_id":"restore_mana","target":"friendly","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false}
    ,{"id":"taunt","effect_id":"raise_threat","target":"hostile","range_m":12,"requires_line_of_sight":false,"mana_cost":0,"cast_ticks":0,"cooldown_ticks":0,"gcd_ticks":0,"recovery_ticks":0,"interrupt_on_movement":false}
  ]
}
"#;

fn content() -> ContentPack {
    ContentPack::load_json("feedback.json", CONTENT_JSON).unwrap()
}

fn spawn(
    simulation: &mut Simulation,
    faction: Faction,
    hp: u32,
    maximum_hp: u32,
    mp: u32,
) -> EntityId {
    simulation
        .spawn_entity_with_state(
            Health::new(hp, maximum_hp),
            Mana::new(mp, 100),
            faction,
            WorldPosition::ZERO,
        )
        .unwrap()
}

fn tick(
    simulation: &mut Simulation,
    content: &ContentPack,
    requests: &[CombatRequest],
) -> healer_duty_core::TickResult {
    simulation
        .advance_combat_tick(content, requests, &LineOfSightResults::new())
        .unwrap()
}

#[test]
fn feedback_hides_diagnostic_amounts_and_freezes_permissions_at_the_result_tick() {
    let content = content();
    let mut simulation = Simulation::new_practice();
    let observer = spawn(&mut simulation, Faction::Ally, 100, 100, 50);
    let ally = spawn(&mut simulation, Faction::Ally, 75, 100, 80);
    simulation
        .set_sense_level(observer, SenseLevel::LifeSense)
        .unwrap();
    simulation
        .set_observation_tier(observer, PerceptionAxis::Mana, ObservationTier::Basic)
        .unwrap();

    let healed = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(observer, ally, "heal")],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &healed, &content)
        .unwrap();
    let heal = feedback
        .iter()
        .find(|event| event.kind() == CombatFeedbackKind::Heal)
        .unwrap();
    assert_eq!(heal.amount(), None);
    assert_eq!(heal.overheal(), None);
    assert!(
        !feedback
            .iter()
            .any(|event| event.kind() == CombatFeedbackKind::Damage)
    );
    assert_eq!(
        feedback
            .iter()
            .find(|event| event.kind() == CombatFeedbackKind::ManaSpent)
            .unwrap()
            .amount(),
        Some(5)
    );
    assert!(
        feedback
            .windows(2)
            .all(|pair| pair[0].sequence() < pair[1].sequence())
    );

    let other_ally = spawn(&mut simulation, Faction::Ally, 100, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100, 100);
    simulation
        .set_observation_tier(observer, PerceptionAxis::Statuses, ObservationTier::Precise)
        .unwrap();
    let damaged = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(enemy, other_ally, "hit")],
    );
    let damage = simulation
        .project_combat_feedback(observer, &damaged, &content)
        .unwrap()
        .into_iter()
        .find(|event| event.kind() == CombatFeedbackKind::Damage)
        .unwrap();
    assert_eq!(damage.amount(), None);

    simulation
        .set_sense_level(observer, SenseLevel::Precise)
        .unwrap();
    assert_eq!(
        simulation
            .project_combat_feedback(observer, &healed, &content)
            .unwrap()
            .iter()
            .find(|event| event.kind() == CombatFeedbackKind::Heal)
            .unwrap()
            .amount(),
        None
    );

    let overheal = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(observer, ally, "heal")],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &overheal, &content)
        .unwrap();
    let heal = feedback
        .iter()
        .find(|event| event.kind() == CombatFeedbackKind::Heal)
        .unwrap();
    assert_eq!(heal.amount(), Some(0));
    assert_eq!(heal.overheal(), Some(25));

    let diagnostic = simulation
        .advance_diagnostic_tick(&[DiagnosticCommand::Damage {
            target: ally,
            amount: 1,
        }])
        .unwrap();
    assert!(
        simulation
            .project_combat_feedback(observer, &diagnostic, &content)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn basic_status_feedback_merges_sources_and_precise_status_feedback_adds_details() {
    let content = content();
    let mut simulation = Simulation::new_practice();
    let observer = spawn(&mut simulation, Faction::Ally, 100, 100, 100);
    let second_source = spawn(&mut simulation, Faction::Ally, 100, 100, 100);
    let target = spawn(&mut simulation, Faction::Ally, 100, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100, 100);
    simulation
        .set_observation_tier(observer, PerceptionAxis::Statuses, ObservationTier::Basic)
        .unwrap();

    let applied = tick(
        &mut simulation,
        &content,
        &[
            CombatRequest::use_skill(observer, target, "ward"),
            CombatRequest::use_skill(second_source, target, "ward"),
        ],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &applied, &content)
        .unwrap();
    let wards: Vec<_> = feedback
        .iter()
        .filter(|event| event.kind() == CombatFeedbackKind::StatusApplied)
        .collect();
    assert_eq!(wards.len(), 1);
    assert_eq!(wards[0].status_id(), Some("ward"));
    assert_eq!(wards[0].status_name(), Some("守護"));
    assert_eq!(
        wards[0].classification(),
        Some(StatusClassification::Beneficial)
    );
    assert_eq!(wards[0].source(), None);
    assert_eq!(wards[0].remaining_ticks(), None);
    assert_eq!(wards[0].stacks(), None);
    assert_eq!(wards[0].remaining_shield(), None);

    simulation
        .set_observation_tier(observer, PerceptionAxis::Statuses, ObservationTier::Precise)
        .unwrap();
    let detailed = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(observer, target, "ward")],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &detailed, &content)
        .unwrap();
    let ward = feedback
        .iter()
        .find(|event| event.kind() == CombatFeedbackKind::StatusApplied)
        .unwrap();
    assert_eq!(ward.remaining_ticks(), Some(20));
    assert_eq!(ward.stacks(), Some(1));
    assert_eq!(ward.remaining_shield(), Some(20));

    let shielded = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(enemy, target, "hit")],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &shielded, &content)
        .unwrap();
    let absorbed = feedback
        .iter()
        .find(|event| event.kind() == CombatFeedbackKind::ShieldAbsorbed)
        .unwrap();
    assert_eq!(absorbed.amount(), Some(10));

    let poisoned = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(enemy, target, "poison")],
    );
    assert!(
        simulation
            .project_combat_feedback(observer, &poisoned, &content)
            .unwrap()
            .iter()
            .any(|event| event.kind() == CombatFeedbackKind::StatusApplied)
    );
    let cleansed = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(observer, target, "cleanse")],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &cleansed, &content)
        .unwrap();
    assert_eq!(
        feedback
            .iter()
            .filter(|event| event.kind() == CombatFeedbackKind::Cleansed)
            .count(),
        1
    );
    assert_eq!(
        feedback
            .iter()
            .filter(|event| event.kind() == CombatFeedbackKind::StatusRemoved)
            .count(),
        0
    );
}

#[test]
fn feedback_shows_self_rejections_and_knockout_revive_but_hides_npc_skill_details() {
    let content = content();
    let mut simulation = Simulation::new_practice();
    let observer = spawn(&mut simulation, Faction::Ally, 100, 100, 100);
    let healer = spawn(&mut simulation, Faction::Ally, 100, 100, 100);
    let enemy = spawn(&mut simulation, Faction::Enemy, 300, 300, 100);
    simulation
        .set_sense_level(observer, SenseLevel::Precise)
        .unwrap();

    let started = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(enemy, observer, "slow_attack")],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &started, &content)
        .unwrap();
    let cast = feedback
        .iter()
        .find(|event| event.kind() == CombatFeedbackKind::CastStarted)
        .unwrap();
    assert_eq!(cast.skill_name(), None);
    assert_eq!(cast.skill_id(), None);

    let cancelled_and_rejected = tick(
        &mut simulation,
        &content,
        &[
            CombatRequest::cancel_cast(enemy),
            CombatRequest::use_skill(observer, observer, "private_request"),
            CombatRequest::use_skill(enemy, observer, "npc_private_request"),
        ],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &cancelled_and_rejected, &content)
        .unwrap();
    let cancelled = feedback
        .iter()
        .find(|event| event.kind() == CombatFeedbackKind::CastCancelled)
        .unwrap();
    assert_eq!(cancelled.cancel_reason(), None);
    let rejected: Vec<_> = feedback
        .iter()
        .filter(|event| event.kind() == CombatFeedbackKind::RequestRejected)
        .collect();
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0].skill_id(), Some("private_request"));
    assert!(rejected[0].rejection_reason().is_some());

    let completed_start = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(enemy, observer, "slow_attack")],
    );
    assert!(
        simulation
            .project_combat_feedback(observer, &completed_start, &content)
            .unwrap()
            .iter()
            .any(|event| event.kind() == CombatFeedbackKind::CastStarted)
    );
    tick(&mut simulation, &content, &[]);
    let completed = tick(&mut simulation, &content, &[]);
    let feedback = simulation
        .project_combat_feedback(observer, &completed, &content)
        .unwrap();
    let cast = feedback
        .iter()
        .find(|event| event.kind() == CombatFeedbackKind::CastCompleted)
        .unwrap();
    assert_eq!(cast.skill_name(), None);
    assert_eq!(cast.skill_id(), None);

    let knocked_out = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(enemy, observer, "fatal_attack")],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &knocked_out, &content)
        .unwrap();
    assert_eq!(
        feedback
            .iter()
            .filter(|event| event.kind() == CombatFeedbackKind::KnockedOut)
            .count(),
        1
    );

    let revived = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(healer, observer, "resurrect")],
    );
    let feedback = simulation
        .project_combat_feedback(observer, &revived, &content)
        .unwrap();
    let revives: Vec<_> = feedback
        .iter()
        .filter(|event| event.kind() == CombatFeedbackKind::Revived)
        .collect();
    assert_eq!(revives.len(), 1);
    assert_eq!(revives[0].amount(), Some(30));
    assert!(revives[0].mana_amount().is_some());
}

#[test]
fn mana_and_threat_feedback_follow_their_own_observer_tiers() {
    let content = content();
    let mut simulation = Simulation::new_practice();
    let observer = spawn(&mut simulation, Faction::Ally, 100, 100, 100);
    let second_observer = spawn(&mut simulation, Faction::Ally, 100, 100, 100);
    let ally = spawn(&mut simulation, Faction::Ally, 100, 100, 10);
    let enemy = spawn(&mut simulation, Faction::Enemy, 100, 100, 100);

    simulation
        .set_observation_tier(observer, PerceptionAxis::Mana, ObservationTier::Basic)
        .unwrap();
    let restored = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(observer, ally, "restore")],
    );
    assert!(
        !simulation
            .project_combat_feedback(observer, &restored, &content)
            .unwrap()
            .iter()
            .any(|event| event.kind() == CombatFeedbackKind::ManaRestored)
    );

    simulation
        .set_observation_tier(observer, PerceptionAxis::Mana, ObservationTier::Precise)
        .unwrap();
    let restored = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(observer, ally, "restore")],
    );
    let mana_event = simulation
        .project_combat_feedback(observer, &restored, &content)
        .unwrap()
        .into_iter()
        .find(|event| event.kind() == CombatFeedbackKind::ManaRestored)
        .unwrap();
    assert_eq!(mana_event.amount(), Some(30));
    assert_eq!(mana_event.skill_name(), Some("restore"));

    let engagement = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(enemy, observer, "hit")],
    );
    simulation
        .set_observation_tier(observer, PerceptionAxis::Threat, ObservationTier::Basic)
        .unwrap();
    let taunt = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(observer, enemy, "taunt")],
    );
    let basic = simulation
        .project_combat_feedback(observer, &taunt, &content)
        .unwrap()
        .into_iter()
        .find(|event| event.kind() == CombatFeedbackKind::ThreatChanged)
        .unwrap();
    assert_eq!(basic.threat_previous(), None);
    assert_eq!(basic.threat_current(), None);
    assert_eq!(basic.target(), Some(enemy));
    assert!(
        !simulation
            .project_combat_feedback(second_observer, &taunt, &content)
            .unwrap()
            .iter()
            .any(|event| event.kind() == CombatFeedbackKind::ThreatChanged)
    );

    simulation
        .set_observation_tier(observer, PerceptionAxis::Threat, ObservationTier::Precise)
        .unwrap();
    let taunt = tick(
        &mut simulation,
        &content,
        &[CombatRequest::use_skill(observer, enemy, "taunt")],
    );
    let precise = simulation
        .project_combat_feedback(observer, &taunt, &content)
        .unwrap()
        .into_iter()
        .find(|event| event.kind() == CombatFeedbackKind::ThreatChanged)
        .unwrap();
    assert_eq!(precise.threat_previous(), Some(51));
    assert_eq!(precise.threat_current(), Some(101));

    // The previous result still carries its event-time Basic tier.
    assert!(
        simulation
            .project_combat_feedback(observer, &engagement, &content)
            .unwrap()
            .iter()
            .all(|event| event.kind() != CombatFeedbackKind::ThreatChanged)
    );
}
