# Phase 4-B1 Acolyte skill catalog and save migration

## Status

Phase 4-B1 implementation contract for the TaskHub #971 change. `demo-v4` is the current content version. Save schema remains v6. This phase registers skill/tree identity, rank limits, prerequisites, skill point cost, and acquisition boundary. Rank effects that do not have an explicit compatibility implementation remain unavailable to combat requests.

## Stable project IDs and tree

The Acolyte project skill IDs are `al_heal`, `al_dp`, `al_demonbane`, `al_ruwach`, `al_pneuma`, `al_teleport`, `al_warp`, `al_incagi`, `al_decagi`, `al_holywater`, `al_crucis`, `al_angelus`, `al_blessing`, `al_cure`, and `al_holylight`. Eligible Novice inheritance is represented by `nv_basic`, `nv_firstaid`, and `we_callbaby`. `nv_trickdead` is excluded.

Skill ranks use stable nodes `acolyte_<skill-id>_rank_<rank>` or `novice_<skill-id>_rank_<rank>`. A rank above 1 requires the preceding learned rank. Ordinary rank nodes cost one skill point. The initial AL_HEAL rank 1 node remains free as the existing starter. `nv_firstaid`, `we_callbaby`, and `al_holylight` use `acquisition=quest`, cost zero skill points, and are not learnable through the skill point API. Their future quest award path is not implemented in this phase.

The checked maximum ranks are:

| Skill IDs | Maximum rank |
| --- | ---: |
| `al_heal`, `al_dp`, `al_demonbane`, `al_incagi`, `al_decagi`, `al_crucis`, `al_angelus`, `al_blessing` | 10 |
| `al_teleport` | 2 |
| `al_warp` | 4 |
| `al_ruwach`, `al_pneuma`, `al_holywater`, `al_cure`, `al_holylight`, `nv_firstaid`, `we_callbaby` | 1 |
| `nv_basic` | 9 |

These ranks do not add JobLv prerequisites beyond the tree's existing level-one floor. The Priest tree inherits the resolved Acolyte nodes before validating node prerequisites, so a Priest-owned node may depend on an inherited Acolyte node.

## Effect and use contract

Every skill rank has an explicit execution state. `implemented` uses the normal content effect path. `legacy_compatible` is the intentionally retained existing behavior for AL_HEAL ranks 1 and 2. `not_implemented` is catalog/tree metadata only: Godot labels it as unavailable, omits numeric use values, and core rejects the CombatRequest with `skill_effect_not_implemented` before target, resource, or timing mutation.

AL_HEAL rank 1 retains the old `basic_heal` effect and timing; rank 2 retains the old `greater_heal` effect and timing. Their rank-specific display names and icons remain distinct. Ranks 3-10 and the new Acolyte/Novice effects are not usable yet. RO cell/meter behavior, DEX cast changes, SP/MP rules, ACD, and all new rank effect formulas remain for their later effect stages. Existing `quick_heal` remains its own skill ID. The former custom damage-bonus skill remains `custom_damage_blessing`; the live status ID `blessing` is unchanged.

## Schema v6 migration contract

The migration runs only while loading a recognized legacy content version into `demo-v4`. A schema v6 snapshot with `demo-v3` is migrated explicitly; schema v6 `demo-v1`, `demo-v2`, unknown versions, and unrelated content versions remain rejected. Schemas v1-v5 keep their existing sequential schema migrations, then use the same recognized skill-ID mapping. Records that already contain only current stable IDs pass through unchanged. Save schema remains 6. There is no respec API in the existing progression contract; migration neither synthesizes a refund nor rewrites the historical paid-point ledger.

| Old saved value | New value | Rule |
| --- | --- | --- |
| `starter_basic_heal` node in `learned_nodes` or `previous_job_nodes` | `acolyte_al_heal_rank_1` | Keep the existing free starter rank. |
| `basic_heal` learned skill/rank/selection | `al_heal` rank 1 | The legacy skill rank must be 1 and its starter node must exist. When a legacy heal node/skill pair is present, its saved selected-rank entry must also be valid. |
| `greater_heal` node in `learned_nodes` or `previous_job_nodes` and learned skill, each with old rank 1 | `acolyte_al_heal_rank_2` and `al_heal` rank 2 | Both old base-heal node/skill and both greater-heal node/skill must be present. The old Acolyte ledger must already record at least one spent point. |
| `greater_heal` selected rank 1 | `al_heal` selected rank 2 | Applied only when the greater-heal pair is valid and it was selected. If the greater-heal pair is learned but the old basic-heal rank is selected, retain AL_HEAL selected rank 1. |
| old `blessing` learned skill/node/rank/selection | `custom_damage_blessing` equivalents | The runtime status ID `blessing` is outside progression data and is not renamed. |
| `quick_heal` | `quick_heal` | Preserve as an independent existing skill. |

`skill_point_history`, spent points, and unspent points are copied without recalculation. The old greater-heal point is not refunded or charged again. A mismatched node/skill pair, invalid legacy rank/selection, duplicate identity collision, or a rank-2 record without a paid point is rejected as an invalid progression snapshot. Unknown IDs remain for the normal strict validator to reject.

There is no respec operation in the current progression API. Training reset does not reset progression, so it does not participate in this migration. Existing saved rank/selection and point history are migrated in place in the loaded candidate only.

## Acceptance evidence

The implementation tests the complete Acolyte/Novice maximum-rank table, per-rank prerequisites and cost, Quest-only acquisition rejection, Priest prerequisite resolution after inheritance, and the explicit core rejection for an unimplemented skill. Save regression covers recognized legacy ID paths through schema v4/v5 and schema v6 `demo-v3` basic-only, paid greater-heal rank 2, Priest `previous_job_nodes`, unchanged point ledger, no-free-rank-2 rejection, and unknown/unsupported content-version rejection. JobLv 39/40/50 tests record full point allocation and the level-40 transition boundary.
