use super::abilities::Abilities;
use super::state::PokemonVolatileStatus;
use crate::choices::Choices;
use crate::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeAbilityInstruction,
    ChangeMoveInstruction, ChangeStatInstruction, ChangeType, ChangeWeightInstruction,
    DecrementPPInstruction, FormeChangeInstruction, Instruction, RemoveVolatileStatusInstruction,
    StateInstructions,
};
use crate::pokemon::PokemonName;
use crate::state::{Pokemon, PokemonBoostableStat, PokemonMoveIndex, SideReference, State};

/// Abilities that do nothing on a transformed Pokemon (Showdown's `notransform`)
const SUPPRESSED_WHEN_TRANSFORMED: [Abilities; 13] = [
    Abilities::DISGUISE,
    Abilities::EMBODYASPECTCORNERSTONE,
    Abilities::EMBODYASPECTHEARTHFLAME,
    Abilities::EMBODYASPECTTEAL,
    Abilities::EMBODYASPECTWELLSPRING,
    Abilities::GULPMISSILE,
    Abilities::HUNGERSWITCH,
    Abilities::ICEFACE,
    Abilities::NEUTRALIZINGGAS,
    Abilities::PROTOSYNTHESIS,
    Abilities::QUARKDRIVE,
    Abilities::TERASHIFT,
    Abilities::ZEROTOHERO,
];

const MOVE_SLOTS: [PokemonMoveIndex; 4] = [
    PokemonMoveIndex::M0,
    PokemonMoveIndex::M1,
    PokemonMoveIndex::M2,
    PokemonMoveIndex::M3,
];
const STAGES: [PokemonBoostableStat; 7] = [
    PokemonBoostableStat::Attack,
    PokemonBoostableStat::Defense,
    PokemonBoostableStat::SpecialAttack,
    PokemonBoostableStat::SpecialDefense,
    PokemonBoostableStat::Speed,
    PokemonBoostableStat::Accuracy,
    PokemonBoostableStat::Evasion,
];
// Showdown gives each copied move min(5, its PP), and every move has at least 5
const TRANSFORMED_PP: i8 = 5;

// Only Ditto transforms here: Imposter is Ditto's, and Ditto learns nothing but Transform. That is
// what lets a switch-out give back its species, its one move and its weight without storing them.
const DITTO_WEIGHT_KG: f32 = 4.0;
const DITTO_TRANSFORM_PP: i8 = 10;

/// Transform and Imposter copy the target's species, stats other than HP, types, ability, stat
/// stages, moves (at 5 PP each), weight and Focus Energy, as Showdown's transformInto does. The
/// copied ability's own switch-in effect is left to the caller.
pub fn transform_into(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (side, target_side) = state.get_both_sides_immutable(side_ref);
    let pkmn = side.get_active_immutable();
    let target = target_side.get_active_immutable();
    if pkmn.id != PokemonName::DITTO
        || target.hp <= 0
        || target_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
        || target_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TRANSFORM)
        || side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TRANSFORM)
    {
        return;
    }

    let side_ref = *side_ref;
    let mut list = vec![
        Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref,
            volatile_status: PokemonVolatileStatus::TRANSFORM,
        }),
        Instruction::FormeChange(FormeChangeInstruction {
            side_ref,
            name_change: target.id as i16 - pkmn.id as i16,
        }),
    ];
    list.extend(stat_changes(
        side_ref,
        stats(pkmn),
        (
            target.attack,
            target.defense,
            target.special_attack,
            target.special_defense,
            target.speed,
        ),
    ));
    if target.types != pkmn.types {
        list.push(Instruction::ChangeType(ChangeType {
            side_ref,
            new_types: target.types,
            old_types: pkmn.types,
        }));
    }
    let ability = if SUPPRESSED_WHEN_TRANSFORMED.contains(&target.ability) {
        Abilities::NONE
    } else {
        target.ability
    };
    if ability != pkmn.ability {
        list.push(Instruction::ChangeAbility(ChangeAbilityInstruction {
            side_ref,
            ability_change: ability as i16 - pkmn.ability as i16,
        }));
    }
    for stage in STAGES {
        let amount =
            target_side.get_boost_from_boost_enum(&stage) - side.get_boost_from_boost_enum(&stage);
        if amount != 0 {
            list.push(Instruction::Boost(BoostInstruction {
                side_ref,
                stat: stage,
                amount,
            }));
        }
    }
    for move_index in MOVE_SLOTS {
        let new_move = target.moves[&move_index].id;
        let new_pp = if new_move == Choices::NONE {
            0
        } else {
            TRANSFORMED_PP
        };
        list.push(Instruction::ChangeMove(ChangeMoveInstruction {
            side_ref,
            move_index,
            move_change: new_move as i16 - pkmn.moves[&move_index].id as i16,
        }));
        list.push(Instruction::DecrementPP(DecrementPPInstruction {
            side_ref,
            move_index,
            amount: pkmn.moves[&move_index].pp - new_pp,
        }));
    }
    if target.weight_kg != pkmn.weight_kg {
        list.push(Instruction::ChangeWeight(ChangeWeightInstruction {
            side_ref,
            change_hg: weight_hg(target.weight_kg) - weight_hg(pkmn.weight_kg),
        }));
    }
    let focus_energy = &PokemonVolatileStatus::FOCUSENERGY;
    match (
        side.volatile_statuses.contains(focus_energy),
        target_side.volatile_statuses.contains(focus_energy),
    ) {
        (false, true) => list.push(Instruction::ApplyVolatileStatus(
            ApplyVolatileStatusInstruction {
                side_ref,
                volatile_status: *focus_energy,
            },
        )),
        (true, false) => list.push(Instruction::RemoveVolatileStatus(
            RemoveVolatileStatusInstruction {
                side_ref,
                volatile_status: *focus_energy,
            },
        )),
        _ => {}
    }

    state.apply_instructions(&list);
    instructions.instruction_list.extend(list);
}

/// A transformed Ditto switching out turns back into Ditto. Its ability, stages and volatiles go
/// back with the other switch-out resets.
pub fn revert_transform(state: &mut State, side_ref: &SideReference, list: &mut Vec<Instruction>) {
    let side_ref = *side_ref;
    let side = state.get_side(&side_ref);
    if !side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRANSFORM)
    {
        return;
    }
    let pkmn = side.get_active();
    let mut reverted = vec![Instruction::FormeChange(FormeChangeInstruction {
        side_ref,
        name_change: PokemonName::DITTO as i16 - pkmn.id as i16,
    })];
    let mut ditto = pkmn.clone();
    ditto.id = PokemonName::DITTO;
    let (_, attack, defense, special_attack, special_defense, speed) =
        ditto.calculate_stats_from_base_stats();
    reverted.extend(stat_changes(
        side_ref,
        stats(pkmn),
        (attack, defense, special_attack, special_defense, speed),
    ));
    if pkmn.types != pkmn.base_types {
        reverted.push(Instruction::ChangeType(ChangeType {
            side_ref,
            new_types: pkmn.base_types,
            old_types: pkmn.types,
        }));
    }
    for move_index in MOVE_SLOTS {
        let (new_move, new_pp) = if move_index == PokemonMoveIndex::M0 {
            (Choices::TRANSFORM, DITTO_TRANSFORM_PP)
        } else {
            (Choices::NONE, 0)
        };
        reverted.push(Instruction::ChangeMove(ChangeMoveInstruction {
            side_ref,
            move_index,
            move_change: new_move as i16 - pkmn.moves[&move_index].id as i16,
        }));
        reverted.push(Instruction::DecrementPP(DecrementPPInstruction {
            side_ref,
            move_index,
            amount: pkmn.moves[&move_index].pp - new_pp,
        }));
    }
    if pkmn.weight_kg != DITTO_WEIGHT_KG {
        reverted.push(Instruction::ChangeWeight(ChangeWeightInstruction {
            side_ref,
            change_hg: weight_hg(DITTO_WEIGHT_KG) - weight_hg(pkmn.weight_kg),
        }));
    }

    state.apply_instructions(&reverted);
    list.extend(reverted);
}

type Stats = (i16, i16, i16, i16, i16);

fn stats(pkmn: &Pokemon) -> Stats {
    (
        pkmn.attack,
        pkmn.defense,
        pkmn.special_attack,
        pkmn.special_defense,
        pkmn.speed,
    )
}

/// The instructions that take attack, defense, special attack, special defense and speed from
/// `from` to `to`
fn stat_changes(side_ref: SideReference, from: Stats, to: Stats) -> Vec<Instruction> {
    let stat = |amount| ChangeStatInstruction { side_ref, amount };
    vec![
        (
            to.0 - from.0,
            Instruction::ChangeAttack(stat(to.0 - from.0)),
        ),
        (
            to.1 - from.1,
            Instruction::ChangeDefense(stat(to.1 - from.1)),
        ),
        (
            to.2 - from.2,
            Instruction::ChangeSpecialAttack(stat(to.2 - from.2)),
        ),
        (
            to.3 - from.3,
            Instruction::ChangeSpecialDefense(stat(to.3 - from.3)),
        ),
        (to.4 - from.4, Instruction::ChangeSpeed(stat(to.4 - from.4))),
    ]
    .into_iter()
    .filter(|(amount, _)| *amount != 0)
    .map(|(_, instruction)| instruction)
    .collect()
}

fn weight_hg(weight_kg: f32) -> i16 {
    (weight_kg * 10.0).round() as i16
}
