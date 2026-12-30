#[cfg(any(feature = "gen9", feature = "champions"))]
use super::abilities::protosynthesis_and_quarkdrive_after_field_change;
use super::abilities::{
    ability_after_damage_hit, ability_after_future_sight, ability_before_move, ability_end_of_turn,
    ability_modify_attack_against, ability_modify_attack_being_used, ability_on_residual_cure,
    ability_on_switch_in, ability_on_switch_out, ability_on_weather, ability_poison_heal,
    ability_unless_suppressed, has_protosynthesis_or_quarkdrive_volatile, ignores_target_ability,
    is_end_of_turn_ability, mold_breaker_ignores, protosynthesis_volatile_from_side,
    quarkdrive_volatile_from_side, soulheart_after_indirect_faint, steal_items_after_move,
    suppresses_abilities, Abilities,
};
use super::choice_effects::{
    charge_choice_to_volatile, choice_after_damage_hit, choice_before_move,
    choice_before_status_checks, choice_hazard_clear, choice_special_effect, disguise_was_broken,
    focus_was_lost, modify_choice, reacting_move_fails, user_can_finish_move, CHOICE_THAWS_USER,
};
use crate::choices::{
    Boost, Choices, Effect, Heal, MoveTarget, MultiHitMove, Secondary, SideCondition, StatBoosts,
    Status, VolatileStatus, MOVES,
};
#[cfg(feature = "fuzz")]
use crate::fuzz_hooks;
use crate::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeDamageDealtDamageInstruction,
    ChangeDamageDealtMoveCategoryInstruction, ChangeItemInstruction,
    ChangeSideConditionInstruction, ChangeTerrain, ChangeType,
    ChangeVolatileStatusDurationInstruction, ChangeWeather, DecrementRestTurnsInstruction,
    DecrementWishInstruction, DisableMoveInstruction, HealInstruction,
    RemoveVolatileStatusInstruction, SetSecondMoveSwitchOutMoveInstruction,
    SetSleepTurnsInstruction, ToggleBatonPassingInstruction,
    ToggleDamageDealtHitSubstituteInstruction, ToggleMegaEvolvedInstruction,
    ToggleShedTailingInstruction, ToggleTrickRoomInstruction,
};
use crate::instruction::{ChangeAbilityInstruction, ToggleTerastallizedInstruction};
use crate::instruction::{DecrementFutureSightInstruction, FormeChangeInstruction};
use crate::instruction::{
    DecrementPPInstruction, EnableMoveInstruction, SetLastUsedMoveInstruction,
};
use crate::pokemon::PokemonName;

use super::damage_calc::calculate_futuresight_damage;
#[cfg(feature = "fuzz")]
use super::damage_calc::move_type_effectiveness;
#[cfg(feature = "terastallization")]
use super::damage_calc::terrain_modifier;
use super::damage_calc::{calculate_damage, type_effectiveness_modifier, DamageRolls};
use super::items::{
    berry_end_of_turn, is_choice_item, is_end_of_turn_item, is_residual_heal_item,
    item_after_future_sight, item_before_move, item_end_of_turn, item_modify_attack_against,
    item_modify_attack_being_used, item_on_residual_heal, item_on_switch_in,
    prevents_eating_berries, rocky_helmet_after_damage_hit, use_terrain_seed, Items,
};
use super::state::{MoveChoice, PokemonVolatileStatus, Terrain, Weather};
use crate::choices::{Choice, MoveCategory};
use crate::instruction::{
    ChangeStatusInstruction, DamageInstruction, Instruction, StateInstructions, SwitchInstruction,
};
use crate::state::{
    DamageDealt, LastUsedMove, Pokemon, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex,
    PokemonSideCondition, PokemonStatus, PokemonType, Side, SideMovesFirst, SideReference, State,
};
use std::cmp;

#[cfg(feature = "terastallization")]
use crate::choices::MultiAccuracyMove;

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
pub const BASE_CRIT_CHANCE: f32 = 1.0 / 16.0;

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const BASE_CRIT_CHANCE: f32 = 1.0 / 24.0;

#[cfg(any(feature = "gen4"))]
pub const MAX_SLEEP_TURNS: i8 = 4;

#[cfg(any(
    feature = "gen5",
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
))]
pub const MAX_SLEEP_TURNS: i8 = 3;

#[cfg(feature = "champions")]
pub const MAX_SLEEP_TURNS: i8 = 2;

#[cfg(not(feature = "champions"))]
pub const THAW_CHANCE: f32 = 0.20;

#[cfg(feature = "champions")]
pub const THAW_CHANCE: f32 = 0.25;

#[cfg(not(feature = "champions"))]
pub const FULLY_PARALYZED_CHANCE: f32 = 0.25;

#[cfg(feature = "champions")]
pub const FULLY_PARALYZED_CHANCE: f32 = 0.125;

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const HIT_SELF_IN_CONFUSION_CHANCE: f32 = 1.0 / 3.0;

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
pub const HIT_SELF_IN_CONFUSION_CHANCE: f32 = 1.0 / 2.0;

#[cfg(any(
    feature = "gen5",
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const CONSECUTIVE_PROTECT_CHANCE: f32 = 1.0 / 3.0;

#[cfg(any(feature = "gen4"))]
pub const CONSECUTIVE_PROTECT_CHANCE: f32 = 1.0 / 2.0;

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
pub const PARALYSIS_SPEED_MULTIPLIER: f32 = 0.25;

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const PARALYSIS_SPEED_MULTIPLIER: f32 = 0.5;

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
pub const BURN_RESIDUAL_DAMAGE_PCT: f32 = 0.125;

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const BURN_RESIDUAL_DAMAGE_PCT: f32 = 0.0625;

#[cfg(any(feature = "gen4", feature = "gen5"))]
pub const PARTIALLY_TRAPPED_DAMAGE_PCT: f32 = 0.0625;

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const PARTIALLY_TRAPPED_DAMAGE_PCT: f32 = 0.125;

#[cfg(not(feature = "champions"))]
pub const SALT_CURE_DAMAGE_DIVISOR: f32 = 8.0;

#[cfg(feature = "champions")]
pub const SALT_CURE_DAMAGE_DIVISOR: f32 = 16.0;

pub const SIDE_CONDITION_DURATION: i8 = 5;
const LIGHT_CLAY_DURATION: i8 = 8;
pub const TAILWIND_DURATION: i8 = 4;

const PROTECT_VOLATILES: [PokemonVolatileStatus; 6] = [
    PokemonVolatileStatus::PROTECT,
    PokemonVolatileStatus::BANEFULBUNKER,
    PokemonVolatileStatus::BURNINGBULWARK,
    PokemonVolatileStatus::SPIKYSHIELD,
    PokemonVolatileStatus::SILKTRAP,
    PokemonVolatileStatus::ENDURE,
];

#[cfg(not(feature = "champions"))]
fn chance_to_wake_up(turns_asleep: i8, has_early_bird: bool) -> f32 {
    let counter_speed = if has_early_bird { 2 } else { 1 };
    let elapsed = turns_asleep * counter_speed;
    let ruled_out = elapsed.clamp(1, MAX_SLEEP_TURNS);
    let last_wake_up = MAX_SLEEP_TURNS + 1;
    ((elapsed + counter_speed).min(last_wake_up) - ruled_out) as f32
        / (last_wake_up - ruled_out) as f32
}

#[cfg(feature = "champions")]
fn chance_to_wake_up(turns_asleep: i8, has_early_bird: bool) -> f32 {
    match (turns_asleep, has_early_bird) {
        (0, false) => 0.0,
        (0, true) | (1, false) => 0.333,
        (1, true) | (2, _) => 1.0,
        _ => panic!("turns_asleep should never be above 2 when calculating wake up chance"),
    }
}

fn set_last_used_move_as_switch(
    side: &mut Side,
    new_pokemon_index: PokemonIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    incoming_instructions
        .instruction_list
        .push(Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
            side_ref: switching_side_ref,
            last_used_move: LastUsedMove::Switch(new_pokemon_index),
            previous_last_used_move: side.last_used_move,
        }));
    side.last_used_move = LastUsedMove::Switch(new_pokemon_index);
}

fn set_last_used_move_as_move(
    side: &mut Side,
    used_move: PokemonMoveIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLINCH)
    {
        // if we were flinched after just switching in we don't want our last used move to be switch
        // this makes sure fakeout/firstimpression can't be used on the following turn
        if matches!(side.last_used_move, LastUsedMove::Switch(_)) {
            incoming_instructions
                .instruction_list
                .push(Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
                    side_ref: switching_side_ref,
                    last_used_move: LastUsedMove::None,
                    previous_last_used_move: side.last_used_move,
                }));
            side.last_used_move = LastUsedMove::None;
        }
        return;
    }
    match side.last_used_move {
        LastUsedMove::Move(last_used_move) => {
            if last_used_move == used_move {
                return;
            }
        }
        _ => {}
    }
    incoming_instructions
        .instruction_list
        .push(Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
            side_ref: switching_side_ref,
            last_used_move: LastUsedMove::Move(used_move),
            previous_last_used_move: side.last_used_move,
        }));
    side.last_used_move = LastUsedMove::Move(used_move);
}

fn eat_berries_before_hazards(state: &mut State, incoming_instructions: &mut StateInstructions) {
    if cfg!(feature = "gen4") {
        return;
    }
    for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
        if state
            .get_side_immutable(&side_ref)
            .get_active_immutable()
            .hp
            > 0
        {
            berry_end_of_turn(state, &side_ref, incoming_instructions);
        }
    }
}

fn generate_instructions_from_switch(
    state: &mut State,
    new_pokemon_index: PokemonIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    replace_active_pokemon(
        state,
        new_pokemon_index,
        switching_side_ref,
        incoming_instructions,
    );
    eat_berries_before_hazards(state, incoming_instructions);
    generate_instructions_from_switch_in_effects(
        state,
        switching_side_ref,
        false,
        incoming_instructions,
    );
    activate_waiting_trace(
        state,
        switching_side_ref.get_other_side(),
        incoming_instructions,
    );
}

fn faster_side(state: &State) -> Option<SideReference> {
    let side_one_speed = get_effective_speed(state, &SideReference::SideOne);
    let side_two_speed = get_effective_speed(state, &SideReference::SideTwo);
    if side_one_speed == side_two_speed {
        None
    } else if (side_one_speed > side_two_speed) != state.trick_room.active {
        Some(SideReference::SideOne)
    } else {
        Some(SideReference::SideTwo)
    }
}

fn generate_instructions_from_double_switch(
    state: &mut State,
    side_one_index: PokemonIndex,
    side_two_index: PokemonIndex,
    tied_first_side: SideReference,
    replacing_fainted: bool,
    incoming_instructions: &mut StateInstructions,
) -> (SideReference, bool) {
    let index_for = |side_ref: SideReference| match side_ref {
        SideReference::SideOne => side_one_index,
        SideReference::SideTwo => side_two_index,
    };
    if replacing_fainted {
        for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
            replace_active_pokemon(state, index_for(side_ref), side_ref, incoming_instructions);
        }
        eat_berries_before_hazards(state, incoming_instructions);
        let faster = faster_side(state);
        let first = faster.unwrap_or(tied_first_side);
        for side_ref in [first, first.get_other_side()] {
            generate_instructions_from_switch_in_effects(
                state,
                side_ref,
                false,
                incoming_instructions,
            );
        }
        activate_waiting_trace(state, first, incoming_instructions);
        (first, faster.is_none())
    } else {
        let faster = faster_side(state);
        let first = faster.unwrap_or(tied_first_side);
        for side_ref in [first, first.get_other_side()] {
            generate_instructions_from_switch(
                state,
                index_for(side_ref),
                side_ref,
                incoming_instructions,
            );
        }
        (first, faster.is_none())
    }
}

fn replace_active_pokemon(
    state: &mut State,
    new_pokemon_index: PokemonIndex,
    switching_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let should_last_used_move = state.use_last_used_move;

    if suppresses_abilities(
        state
            .get_side_immutable(&switching_side_ref)
            .get_active_immutable(),
    ) {
        restart_ability_after_neutralizing_gas(state, switching_side_ref, incoming_instructions);
    }

    let (side, opposite_side) = state.get_both_sides(&switching_side_ref);
    if side.force_switch {
        side.force_switch = false;
        match switching_side_ref {
            SideReference::SideOne => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleSideOneForceSwitch);
            }
            SideReference::SideTwo => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleSideTwoForceSwitch);
            }
        }
    }

    let mut baton_passing = false;
    if side.baton_passing {
        baton_passing = true;
        side.baton_passing = false;
        match switching_side_ref {
            SideReference::SideOne => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleBatonPassing(
                        ToggleBatonPassingInstruction {
                            side_ref: SideReference::SideOne,
                        },
                    ));
            }
            SideReference::SideTwo => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleBatonPassing(
                        ToggleBatonPassingInstruction {
                            side_ref: SideReference::SideTwo,
                        },
                    ));
            }
        }
    }

    let mut shed_tailing = false;
    if side.shed_tailing {
        shed_tailing = true;
        side.shed_tailing = false;
        match switching_side_ref {
            SideReference::SideOne => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleShedTailing(
                        ToggleShedTailingInstruction {
                            side_ref: SideReference::SideOne,
                        },
                    ));
            }
            SideReference::SideTwo => {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ToggleShedTailing(
                        ToggleShedTailingInstruction {
                            side_ref: SideReference::SideTwo,
                        },
                    ));
            }
        }
    }

    #[cfg(feature = "gen5")]
    if side.get_active_immutable().status == PokemonStatus::SLEEP {
        let current_active_index = side.active_index;
        let active = side.get_active();
        if active.rest_turns > 0 {
            let current_rest_turns = active.rest_turns;
            incoming_instructions
                .instruction_list
                .push(Instruction::SetRestTurns(SetSleepTurnsInstruction {
                    side_ref: switching_side_ref,
                    pokemon_index: current_active_index,
                    new_turns: 3,
                    previous_turns: current_rest_turns,
                }));
            active.rest_turns = 3
        } else {
            let current_sleep_turns = active.sleep_turns;
            incoming_instructions
                .instruction_list
                .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: switching_side_ref,
                    pokemon_index: current_active_index,
                    new_turns: 0,
                    previous_turns: current_sleep_turns,
                }));
            active.sleep_turns = 0
        }
    }

    if opposite_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PARTIALLYTRAPPED)
    {
        let turns_remaining = opposite_side.volatile_status_durations.partiallytrapped;
        opposite_side.volatile_status_durations.partiallytrapped = 0;
        remove_volatile_with_duration(
            opposite_side,
            switching_side_ref.get_other_side(),
            PokemonVolatileStatus::PARTIALLYTRAPPED,
            turns_remaining,
            incoming_instructions,
        );
    }
    if opposite_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRAPPED)
    {
        incoming_instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: switching_side_ref.get_other_side(),
                    volatile_status: PokemonVolatileStatus::TRAPPED,
                },
            ));
        opposite_side
            .volatile_statuses
            .remove(&PokemonVolatileStatus::TRAPPED);
    }

    let side = state.get_side(&switching_side_ref);
    if side.side_conditions.protect > 0 {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: switching_side_ref,
                    side_condition: PokemonSideCondition::Protect,
                    amount: -1 * side.side_conditions.protect,
                },
            ));
        side.side_conditions.protect = 0;
    }

    if state
        .get_side_immutable(&switching_side_ref)
        .get_active_immutable()
        .id
        == PokemonName::MELOETTAPIROUETTE
    {
        change_meloetta_forme(state, &switching_side_ref, incoming_instructions);
    }

    state.re_enable_disabled_moves(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
    );
    state.remove_volatile_statuses_on_switch(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
        baton_passing,
        shed_tailing,
    );
    state.reset_toxic_count(
        &switching_side_ref,
        &mut incoming_instructions.instruction_list,
    );
    if !baton_passing {
        state.reset_boosts(
            &switching_side_ref,
            &mut incoming_instructions.instruction_list,
        );
    }

    ability_on_switch_out(state, &switching_side_ref, incoming_instructions);

    let switch_instruction = Instruction::Switch(SwitchInstruction {
        side_ref: switching_side_ref,
        previous_index: state.get_side(&switching_side_ref).active_index,
        next_index: new_pokemon_index,
    });

    let side = state.get_side(&switching_side_ref);
    side.active_index = new_pokemon_index;
    incoming_instructions
        .instruction_list
        .push(switch_instruction);

    if should_last_used_move {
        set_last_used_move_as_switch(
            side,
            new_pokemon_index,
            switching_side_ref,
            incoming_instructions,
        );
    }
}

fn generate_instructions_from_switch_in_effects(
    state: &mut State,
    switching_side_ref: SideReference,
    hazards_ignore_ability: bool,
    incoming_instructions: &mut StateInstructions,
) {
    let side = state.get_side(&switching_side_ref);
    let new_pokemon_index = side.active_index;
    if side.side_conditions.healing_wish > 0 {
        #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
        let mut healing_wish_consumed = false;

        #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6", feature = "gen7"))]
        let mut healing_wish_consumed = true;

        let switched_in_pkmn = side.get_active();
        if switched_in_pkmn.hp < switched_in_pkmn.maxhp {
            let heal_amount = switched_in_pkmn.maxhp - switched_in_pkmn.hp;
            let heal_instruction = Instruction::Heal(HealInstruction {
                side_ref: switching_side_ref,
                heal_amount,
            });
            incoming_instructions
                .instruction_list
                .push(heal_instruction);
            switched_in_pkmn.hp += heal_amount;
            healing_wish_consumed = true;
        }
        if switched_in_pkmn.status != PokemonStatus::NONE {
            add_remove_status_instructions(
                incoming_instructions,
                new_pokemon_index,
                switching_side_ref,
                side,
            );
            healing_wish_consumed = true;
        }

        if healing_wish_consumed {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: switching_side_ref,
                        side_condition: PokemonSideCondition::HealingWish,
                        amount: -1 * side.side_conditions.healing_wish,
                    },
                ));
            side.side_conditions.healing_wish = 0;
        }
    }

    let ability = side.get_active_immutable().ability;
    if hazards_ignore_ability {
        side.get_active().ability = Abilities::NONE;
    }

    let active = side.get_active_immutable();
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    if active.item == Items::HEAVYDUTYBOOTS
        && side.side_conditions.toxic_spikes > 0
        && active.has_type(&PokemonType::POISON)
        && active.is_grounded()
    {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: switching_side_ref,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: -1 * side.side_conditions.toxic_spikes,
                },
            ));
        side.side_conditions.toxic_spikes = 0;
    }

    let active = side.get_active_immutable();
    if active.item != Items::HEAVYDUTYBOOTS {
        let switched_in_pkmn = side.get_active_immutable();
        if side.side_conditions.sticky_web == 1 && switched_in_pkmn.is_grounded() {
            // a pkmn switching in doesn't have any other speed drops,
            // so no need to check for going below -6
            apply_boost_through_substitute(
                state,
                &PokemonBoostableStat::Speed,
                &-1,
                &switching_side_ref,
                incoming_instructions,
            );
        }

        let side = state.get_side_immutable(&switching_side_ref);
        let switched_in_pkmn = side.get_active_immutable();
        let mut toxic_spike_instruction: Option<Instruction> = None;
        if side.side_conditions.toxic_spikes > 0 && switched_in_pkmn.is_grounded() {
            if switched_in_pkmn.has_type(&PokemonType::POISON) {
                toxic_spike_instruction = Some(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: switching_side_ref,
                        side_condition: PokemonSideCondition::ToxicSpikes,
                        amount: -1 * side.side_conditions.toxic_spikes,
                    },
                ))
            } else if !switched_in_pkmn.has_type(&PokemonType::STEEL)
                && !immune_to_status(
                    &state,
                    &MoveTarget::User,
                    &switching_side_ref,
                    &PokemonStatus::POISON,
                )
            {
                if side.side_conditions.toxic_spikes == 1 {
                    toxic_spike_instruction =
                        Some(Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: switching_side_ref,
                            pokemon_index: side.active_index,
                            old_status: switched_in_pkmn.status,
                            new_status: PokemonStatus::POISON,
                        }))
                } else if side.side_conditions.toxic_spikes == 2 {
                    toxic_spike_instruction =
                        Some(Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: switching_side_ref,
                            pokemon_index: side.active_index,
                            old_status: switched_in_pkmn.status,
                            new_status: PokemonStatus::TOXIC,
                        }))
                }
            }

            if let Some(i) = toxic_spike_instruction {
                state.apply_one_instruction(&i);
                incoming_instructions.instruction_list.push(i);
            }
        }

        let has_magic_guard = state.has_magic_guard(&switching_side_ref);
        let side = state.get_side(&switching_side_ref);
        if !has_magic_guard {
            if side.side_conditions.stealth_rock == 1 {
                let switched_in_pkmn = side.get_active();
                let multiplier = type_effectiveness_modifier(&PokemonType::ROCK, &switched_in_pkmn);

                let dmg_amount = cmp::min(
                    (switched_in_pkmn.maxhp as f32 * multiplier / 8.0) as i16,
                    switched_in_pkmn.hp,
                );
                let stealth_rock_dmg_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: switching_side_ref,
                    damage_amount: dmg_amount,
                });
                switched_in_pkmn.hp -= dmg_amount;
                incoming_instructions
                    .instruction_list
                    .push(stealth_rock_dmg_instruction);
            }

            let switched_in_pkmn = side.get_active_immutable();
            if side.side_conditions.spikes > 0 && switched_in_pkmn.is_grounded() {
                // 1/8, 1/6 and 1/4 of maxhp for 1, 2 and 3 layers
                let layer_numerator = match side.side_conditions.spikes {
                    1 => 3,
                    2 => 4,
                    _ => 6,
                };
                let dmg_amount = cmp::min(
                    switched_in_pkmn.maxhp * layer_numerator / 24,
                    switched_in_pkmn.hp,
                );
                let spikes_dmg_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: switching_side_ref,
                    damage_amount: dmg_amount,
                });
                side.get_active().hp -= dmg_amount;
                incoming_instructions
                    .instruction_list
                    .push(spikes_dmg_instruction);
            }
        }
    }

    if hazards_ignore_ability {
        state.get_side(&switching_side_ref).get_active().ability = ability;
    }

    if state
        .get_side_immutable(&switching_side_ref)
        .get_active_immutable()
        .hp
        <= 0
    {
        soulheart_after_indirect_faint(state, &switching_side_ref, incoming_instructions);
        return;
    }
    berry_end_of_turn(state, &switching_side_ref, incoming_instructions);

    #[cfg(any(feature = "gen9", feature = "champions"))]
    let field_before_switch_in =
        boosting_field_is_present(state).then(|| incoming_instructions.instruction_list.len());
    ability_on_switch_in(state, &switching_side_ref, incoming_instructions);
    #[cfg(any(feature = "gen9", feature = "champions"))]
    {
        if let Some(first_new_instruction) = field_before_switch_in {
            end_field_abilities_after_change(state, first_new_instruction, incoming_instructions);
        }
        if state.weather.weather_type == Weather::SUN && !state.weather_is_active(&Weather::SUN) {
            end_protosynthesis(
                state,
                [&SideReference::SideOne, &SideReference::SideTwo],
                incoming_instructions,
            );
        }
        protosynthesis_and_quarkdrive_after_field_change(state, incoming_instructions);
    }
    item_on_switch_in(state, &switching_side_ref, incoming_instructions);
    use_terrain_seed(
        state,
        &switching_side_ref.get_other_side(),
        incoming_instructions,
    );
    for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
        use_white_herb(state, side_ref, incoming_instructions);
    }
}

fn has_embody_aspect_boost(side: &Side) -> bool {
    match side.get_active_immutable().ability {
        Abilities::EMBODYASPECTTEAL => side.speed_boost > 0,
        Abilities::EMBODYASPECTWELLSPRING => side.special_defense_boost > 0,
        Abilities::EMBODYASPECTHEARTHFLAME => side.attack_boost > 0,
        Abilities::EMBODYASPECTCORNERSTONE => side.defense_boost > 0,
        _ => false,
    }
}

#[cold]
#[inline(never)]
fn restart_ability_after_neutralizing_gas(
    state: &mut State,
    holder_side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let side_ref = holder_side_ref.get_other_side();
    let side = state.get_side_immutable(&side_ref);
    let active = side.get_active_immutable();
    if active.hp <= 0
        || active.ability == Abilities::NEUTRALIZINGGAS
        || has_protosynthesis_or_quarkdrive_volatile(side)
        || has_embody_aspect_boost(side)
        || side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SLOWSTART)
    {
        return;
    }
    let holder = state.get_side(&holder_side_ref).get_active();
    holder.ability = Abilities::NONE;

    #[cfg(any(feature = "gen9", feature = "champions"))]
    let field_before_restart =
        boosting_field_is_present(state).then(|| incoming_instructions.instruction_list.len());
    ability_on_switch_in(state, &side_ref, incoming_instructions);
    #[cfg(any(feature = "gen9", feature = "champions"))]
    {
        if let Some(first_new_instruction) = field_before_restart {
            end_field_abilities_after_change(state, first_new_instruction, incoming_instructions);
        }
        protosynthesis_and_quarkdrive_after_field_change(state, incoming_instructions);
    }
    use_terrain_seed(state, &side_ref, incoming_instructions);

    state.get_side(&holder_side_ref).get_active().ability = Abilities::NEUTRALIZINGGAS;
}

fn avoids_recoil_after_neutralizing_gas(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let defender = defending_side.get_active_immutable();
    defender.hp <= 0
        && defender.ability == Abilities::NEUTRALIZINGGAS
        && choice.move_id != Choices::STRUGGLE
        && matches!(
            attacking_side.get_active_immutable().ability,
            Abilities::MAGICGUARD | Abilities::ROCKHEAD
        )
}

fn neutralizing_gas_holder(state: &State) -> Option<SideReference> {
    [SideReference::SideOne, SideReference::SideTwo]
        .iter()
        .copied()
        .find(|s| suppresses_abilities(state.get_side_immutable(s).get_active_immutable()))
}

fn restart_ability_if_neutralizing_gas_ended(
    state: &mut State,
    previous_holder: Option<SideReference>,
    incoming_instructions: &mut StateInstructions,
) {
    let Some(side_ref) = previous_holder else {
        return;
    };
    let holder = state.get_side_immutable(&side_ref).get_active_immutable();
    if holder.ability == Abilities::NEUTRALIZINGGAS && holder.hp <= 0 {
        restart_ability_after_neutralizing_gas(state, side_ref, incoming_instructions);
    }
}

fn activate_waiting_trace(
    state: &mut State,
    side_ref: SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let active = state.get_side_immutable(&side_ref).get_active_immutable();
    if active.ability == Abilities::TRACE && active.hp > 0 {
        ability_on_switch_in(state, &side_ref, incoming_instructions);
    }
}

fn generate_instructions_from_increment_side_condition(
    state: &mut State,
    side_condition: &SideCondition,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let affected_side_ref;
    match side_condition.target {
        MoveTarget::Opponent => affected_side_ref = attacking_side_reference.get_other_side(),
        MoveTarget::User => affected_side_ref = *attacking_side_reference,
    }

    let max_layers = match side_condition.condition {
        PokemonSideCondition::Spikes => 3,
        PokemonSideCondition::ToxicSpikes => 2,
        _ => 1,
    };

    let affected_side = state.get_side(&affected_side_ref);
    if affected_side.get_side_condition(side_condition.condition) < max_layers {
        let ins = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
            side_ref: affected_side_ref,
            side_condition: side_condition.condition,
            amount: 1,
        });
        affected_side.update_side_condition(side_condition.condition, 1);
        incoming_instructions.instruction_list.push(ins);
    }
}

fn generate_instructions_from_duration_side_conditions(
    state: &mut State,
    side_condition: &SideCondition,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
    duration: i8,
) {
    let affected_side_ref = match side_condition.target {
        MoveTarget::Opponent => attacking_side_reference.get_other_side(),
        MoveTarget::User => *attacking_side_reference,
    };
    if side_condition.condition == PokemonSideCondition::AuroraVeil
        && !state.weather_is_active(&Weather::HAIL)
        && !state.weather_is_active(&Weather::SNOW)
    {
        return;
    }
    let affected_side = state.get_side(&affected_side_ref);
    if affected_side.get_side_condition(side_condition.condition) == 0 {
        let ins = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
            side_ref: affected_side_ref,
            side_condition: side_condition.condition,
            amount: duration,
        });
        affected_side.update_side_condition(side_condition.condition, duration);
        incoming_instructions.instruction_list.push(ins);
    }
}

fn generate_instructions_from_side_conditions(
    state: &mut State,
    side_condition: &SideCondition,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    match side_condition.condition {
        PokemonSideCondition::AuroraVeil
        | PokemonSideCondition::LightScreen
        | PokemonSideCondition::Reflect
        | PokemonSideCondition::Safeguard
        | PokemonSideCondition::Mist => {
            let extended_by_light_clay = matches!(
                side_condition.condition,
                PokemonSideCondition::AuroraVeil
                    | PokemonSideCondition::LightScreen
                    | PokemonSideCondition::Reflect
            ) && state
                .get_side_immutable(attacking_side_reference)
                .get_active_immutable()
                .item
                == Items::LIGHTCLAY;
            generate_instructions_from_duration_side_conditions(
                state,
                side_condition,
                attacking_side_reference,
                incoming_instructions,
                if extended_by_light_clay {
                    LIGHT_CLAY_DURATION
                } else {
                    SIDE_CONDITION_DURATION
                },
            );
        }
        PokemonSideCondition::Tailwind => {
            generate_instructions_from_duration_side_conditions(
                state,
                side_condition,
                attacking_side_reference,
                incoming_instructions,
                TAILWIND_DURATION,
            );
        }
        _ => generate_instructions_from_increment_side_condition(
            state,
            side_condition,
            attacking_side_reference,
            incoming_instructions,
        ),
    }
}

fn ability_blocks_volatile_status(
    ability: Abilities,
    volatile_status: PokemonVolatileStatus,
) -> bool {
    match ability {
        Abilities::INNERFOCUS => volatile_status == PokemonVolatileStatus::FLINCH,
        Abilities::AROMAVEIL => matches!(
            volatile_status,
            PokemonVolatileStatus::TAUNT
                | PokemonVolatileStatus::TORMENT
                | PokemonVolatileStatus::ENCORE
                | PokemonVolatileStatus::DISABLE
                | PokemonVolatileStatus::HEALBLOCK
                | PokemonVolatileStatus::ATTRACT
        ),
        _ => false,
    }
}

fn get_instructions_from_volatile_statuses(
    state: &mut State,
    attacker_choice: &Choice,
    volatile_status: &VolatileStatus,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let target_side: SideReference;
    match volatile_status.target {
        MoveTarget::Opponent => target_side = attacking_side_reference.get_other_side(),
        MoveTarget::User => target_side = *attacking_side_reference,
    }

    if volatile_status.volatile_status == PokemonVolatileStatus::YAWN
        && state
            .get_side_immutable(&target_side)
            .get_active_immutable()
            .ability
            != Abilities::COMATOSE
        && immune_to_status_ignoring_sleep_clause(
            state,
            &MoveTarget::Opponent,
            &target_side,
            &PokemonStatus::SLEEP,
        )
    {
        return;
    }
    let target_ability = ability_unless_suppressed(
        state
            .get_side_immutable(&target_side)
            .get_active_immutable(),
        state
            .get_side_immutable(&target_side.get_other_side())
            .get_active_immutable(),
    );
    if ability_blocks_volatile_status(target_ability, volatile_status.volatile_status)
        && !ignores_target_ability(
            state
                .get_side_immutable(attacking_side_reference)
                .get_active_immutable(),
            attacker_choice,
            &target_ability,
        )
    {
        return;
    }
    let side = state.get_side(&target_side);
    if volatile_status.volatile_status == PokemonVolatileStatus::SPARKLINGARIA {
        if side.get_active_immutable().status == PokemonStatus::BURN {
            let active_index = side.active_index;
            add_remove_status_instructions(incoming_instructions, active_index, target_side, side);
        }
        return;
    }
    let affected_pkmn = side.get_active_immutable();
    if affected_pkmn.volatile_status_can_be_applied(
        &volatile_status.volatile_status,
        &side.volatile_statuses,
        attacker_choice.first_move,
    ) {
        let ins = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: target_side,
            volatile_status: volatile_status.volatile_status,
        });

        side.volatile_statuses
            .insert(volatile_status.volatile_status);
        incoming_instructions.instruction_list.push(ins);

        if volatile_status.volatile_status == PokemonVolatileStatus::LOCKEDMOVE {
            disable_other_moves(
                state,
                &target_side,
                &attacker_choice.move_id,
                incoming_instructions,
            );
        }

        let duration = match volatile_status.volatile_status {
            PokemonVolatileStatus::HEALBLOCK
                if attacker_choice.move_id == Choices::PSYCHICNOISE =>
            {
                PSYCHIC_NOISE_HEALBLOCK_TURNS
            }
            PokemonVolatileStatus::HEALBLOCK => HEALBLOCK_TURNS,
            PokemonVolatileStatus::THROATCHOP => THROATCHOP_TURNS,
            PokemonVolatileStatus::PARTIALLYTRAPPED => PARTIALLYTRAPPED_TURNS,
            _ => 0,
        };
        if duration > 0 {
            let ins = Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref: target_side,
                    volatile_status: volatile_status.volatile_status,
                    amount: duration,
                },
            );
            state.apply_one_instruction(&ins);
            incoming_instructions.instruction_list.push(ins);
        }
    }
}

fn remove_volatile_with_duration(
    side: &mut Side,
    side_ref: SideReference,
    volatile_status: PokemonVolatileStatus,
    turns_remaining: i8,
    incoming_instructions: &mut StateInstructions,
) {
    side.volatile_statuses.remove(&volatile_status);
    incoming_instructions
        .instruction_list
        .push(Instruction::RemoveVolatileStatus(
            RemoveVolatileStatusInstruction {
                side_ref,
                volatile_status,
            },
        ));
    if turns_remaining != 0 {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref,
                    volatile_status,
                    amount: -1 * turns_remaining,
                },
            ));
    }
}

fn tick_volatile_duration(
    state: &mut State,
    side_ref: &SideReference,
    volatile_status: PokemonVolatileStatus,
    turns_remaining: i8,
    incoming_instructions: &mut StateInstructions,
) -> bool {
    let ticked =
        Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
            side_ref: *side_ref,
            volatile_status,
            amount: -1,
        });
    if turns_remaining > 1 {
        state.apply_one_instruction(&ticked);
        incoming_instructions.instruction_list.push(ticked);
        return true;
    }
    if turns_remaining == 1 {
        state.apply_one_instruction(&ticked);
    }
    remove_volatile_with_duration(
        state.get_side(side_ref),
        *side_ref,
        volatile_status,
        turns_remaining,
        incoming_instructions,
    );
    false
}

pub fn add_remove_status_instructions(
    incoming_instructions: &mut StateInstructions,
    pokemon_index: PokemonIndex,
    side_reference: SideReference,
    side: &mut Side,
) {
    /*
    Single place to check for status removals, add the necessary instructions, and update the pokemon's status

    This is necessary because of some side effects to removing statuses
    i.e. a pre-mature wake-up from rest must set rest_turns to 0
    */
    let pkmn = &mut side.pokemon[pokemon_index];
    incoming_instructions
        .instruction_list
        .push(Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: side_reference,
            pokemon_index: pokemon_index,
            old_status: pkmn.status,
            new_status: PokemonStatus::NONE,
        }));
    match pkmn.status {
        PokemonStatus::SLEEP => {
            if pkmn.rest_turns > 0 {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::SetRestTurns(SetSleepTurnsInstruction {
                        side_ref: side_reference,
                        pokemon_index,
                        new_turns: 0,
                        previous_turns: pkmn.rest_turns,
                    }));
                pkmn.rest_turns = 0;
            } else if pkmn.sleep_turns > 0 {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                        side_ref: side_reference,
                        pokemon_index,
                        new_turns: 0,
                        previous_turns: pkmn.sleep_turns,
                    }));
                pkmn.sleep_turns = 0;
            }
        }
        PokemonStatus::TOXIC => {
            if side.side_conditions.toxic_count != 0 {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: side_reference,
                            side_condition: PokemonSideCondition::ToxicCount,
                            amount: -1 * side.side_conditions.toxic_count,
                        },
                    ));
                side.side_conditions.toxic_count = 0;
            }
        }
        _ => {}
    }
    pkmn.status = PokemonStatus::NONE;
}

pub fn immune_to_status(
    state: &State,
    status_target: &MoveTarget,
    target_side_ref: &SideReference,
    status: &PokemonStatus,
) -> bool {
    immune_to_status_ignoring_sleep_clause(state, status_target, target_side_ref, status)
        || (status == &PokemonStatus::SLEEP
            && status_target == &MoveTarget::Opponent
            && state
                .get_side_immutable(target_side_ref)
                .has_alive_non_rested_sleeping_pkmn())
}

fn immune_to_status_ignoring_sleep_clause(
    state: &State,
    status_target: &MoveTarget,
    target_side_ref: &SideReference,
    status: &PokemonStatus,
) -> bool {
    let (target_side, attacking_side) = state.get_both_sides_immutable(target_side_ref);
    let target_pkmn = target_side.get_active_immutable();
    let attacking_pkmn = attacking_side.get_active_immutable();

    let target_ability = ability_unless_suppressed(target_pkmn, attacking_pkmn);

    // General Status Immunity
    match target_ability {
        Abilities::SHIELDSDOWN if target_pkmn.id == PokemonName::MINIORMETEOR => return true,
        Abilities::PURIFYINGSALT => return true,
        Abilities::COMATOSE => return true,
        Abilities::LEAFGUARD if state.weather_is_active(&Weather::SUN) => return true,
        _ => {}
    }

    if target_pkmn.status != PokemonStatus::NONE || target_pkmn.hp <= 0 {
        true
    } else if state.terrain.terrain_type == Terrain::MISTYTERRAIN
        && target_side.active_is_grounded()
    {
        true
    } else if (target_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SUBSTITUTE)
        || target_side.side_conditions.safeguard > 0)
        && status_target == &MoveTarget::Opponent
    // substitute/safeguard don't block if the target is yourself (eg. rest)
    {
        true
    } else {
        // Specific status immunity
        match status {
            PokemonStatus::BURN => {
                target_pkmn.has_type(&PokemonType::FIRE)
                    || [
                        Abilities::WATERVEIL,
                        Abilities::WATERBUBBLE,
                        Abilities::THERMALEXCHANGE,
                    ]
                    .contains(&target_ability)
            }
            PokemonStatus::FREEZE => {
                target_pkmn.has_type(&PokemonType::ICE)
                    || target_ability == Abilities::MAGMAARMOR
                    || state.weather_is_active(&Weather::SUN)
                    || state.weather_is_active(&Weather::HARSHSUN)
            }
            PokemonStatus::SLEEP => {
                (state.terrain.terrain_type == Terrain::ELECTRICTERRAIN
                    && target_side.active_is_grounded())
                    || [
                        Abilities::INSOMNIA,
                        Abilities::SWEETVEIL,
                        Abilities::VITALSPIRIT,
                    ]
                    .contains(&target_ability)
            }

            #[cfg(any(
                feature = "gen6",
                feature = "gen7",
                feature = "gen8",
                feature = "gen9",
                feature = "champions"
            ))]
            PokemonStatus::PARALYZE => {
                target_pkmn.has_type(&PokemonType::ELECTRIC) || target_ability == Abilities::LIMBER
            }

            #[cfg(any(feature = "gen4", feature = "gen5"))]
            PokemonStatus::PARALYZE => target_ability == Abilities::LIMBER,

            PokemonStatus::POISON | PokemonStatus::TOXIC => {
                ((target_pkmn.has_type(&PokemonType::POISON)
                    || target_pkmn.has_type(&PokemonType::STEEL))
                    && attacking_pkmn.ability != Abilities::CORROSION)
                    || [Abilities::IMMUNITY, Abilities::PASTELVEIL].contains(&target_ability)
            }
            _ => false,
        }
    }
}

fn get_instructions_from_status_of_move(
    state: &mut State,
    choice: &Choice,
    status: &Status,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
    hit_sub: bool,
) {
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_reference);
    let ability = defending_side.get_active_immutable().ability;
    let suppresses_ability = status.target == MoveTarget::Opponent
        && matches!(
            ability,
            Abilities::PURIFYINGSALT | Abilities::SWEETVEIL | Abilities::LEAFGUARD
        )
        && ignores_target_ability(attacking_side.get_active_immutable(), choice, &ability);
    if suppresses_ability {
        defending_side.get_active().ability = Abilities::NONE;
    }
    get_instructions_from_status_effects(
        state,
        status,
        attacking_side_reference,
        incoming_instructions,
        hit_sub,
    );
    if suppresses_ability {
        state
            .get_side(&attacking_side_reference.get_other_side())
            .get_active()
            .ability = ability;
    }
}

fn get_instructions_from_status_effects(
    state: &mut State,
    status: &Status,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
    hit_sub: bool,
) {
    let target_side_ref: SideReference;
    match status.target {
        MoveTarget::Opponent => target_side_ref = attacking_side_reference.get_other_side(),
        MoveTarget::User => target_side_ref = *attacking_side_reference,
    }

    if hit_sub || immune_to_status(state, &status.target, &target_side_ref, &status.status) {
        return;
    }

    let can_eat_berry = !prevents_eating_berries(
        state
            .get_side_immutable(&target_side_ref.get_other_side())
            .get_active_immutable(),
    );
    let target_side = state.get_side(&target_side_ref);
    let target_side_active = target_side.active_index;
    let target_pkmn = target_side.get_active();

    let instruction = if can_eat_berry && target_pkmn.item == Items::LUMBERRY {
        target_pkmn.item = Items::NONE;
        Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: target_side_ref,
            current_item: Items::LUMBERRY,
            new_item: Items::NONE,
        })
    } else if can_eat_berry
        && target_pkmn.item == Items::CHESTOBERRY
        && status.status == PokemonStatus::SLEEP
    {
        target_pkmn.item = Items::NONE;
        Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: target_side_ref,
            current_item: Items::CHESTOBERRY,
            new_item: Items::NONE,
        })
    } else {
        let old_status = target_pkmn.status;
        target_pkmn.status = status.status;
        Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: target_side_ref,
            pokemon_index: target_side_active,
            old_status,
            new_status: status.status,
        })
    };
    let status_was_applied = matches!(instruction, Instruction::ChangeStatus(_));
    incoming_instructions.instruction_list.push(instruction);
    let toxic_count = target_side.side_conditions.toxic_count;
    if status_was_applied && status.status == PokemonStatus::TOXIC && toxic_count > 0 {
        target_side.side_conditions.toxic_count = 0;
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: target_side_ref,
                    side_condition: PokemonSideCondition::ToxicCount,
                    amount: -1 * toxic_count,
                },
            ));
    }

    if status_was_applied
        && status.target == MoveTarget::Opponent
        && matches!(status.status, PokemonStatus::POISON | PokemonStatus::TOXIC)
        && state
            .get_side_immutable(attacking_side_reference)
            .get_active_immutable()
            .ability
            == Abilities::POISONPUPPETEER
    {
        let target_side = state.get_side(&target_side_ref);
        if target_side
            .get_active_immutable()
            .volatile_status_can_be_applied(
                &PokemonVolatileStatus::CONFUSION,
                &target_side.volatile_statuses,
                false,
            )
        {
            target_side
                .volatile_statuses
                .insert(PokemonVolatileStatus::CONFUSION);
            incoming_instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: target_side_ref,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                    },
                ));
        }
    }

    let target_pkmn = state
        .get_side_immutable(&target_side_ref)
        .get_active_immutable();
    if status_was_applied
        && !matches!(status.status, PokemonStatus::SLEEP | PokemonStatus::FREEZE)
        && target_pkmn.ability == Abilities::SYNCHRONIZE
    {
        #[cfg(feature = "gen4")]
        let copied_status = match status.status {
            PokemonStatus::TOXIC => PokemonStatus::POISON,
            other => other,
        };
        #[cfg(not(feature = "gen4"))]
        let copied_status = status.status;
        get_instructions_from_status_effects(
            state,
            &Status {
                target: match status.target {
                    MoveTarget::Opponent => MoveTarget::User,
                    MoveTarget::User => MoveTarget::Opponent,
                },
                status: copied_status,
            },
            attacking_side_reference,
            incoming_instructions,
            false,
        );
    }
}

pub fn get_boost_amount(side: &Side, boost: &PokemonBoostableStat, amount: i8) -> i8 {
    /*
    returns that amount that can actually be applied from the attempted boost amount
        e.g. using swordsdance at +5 attack would result in a +1 boost instead of +2
    */
    let current_boost = side.get_boost_from_boost_enum(boost);

    if amount > 0 {
        return cmp::min(6 - current_boost, amount);
    } else if amount < 0 {
        return cmp::max(-6 - current_boost, amount);
    }
    0
}

pub fn apply_boost_instruction(
    target_side: &mut Side,
    stat: &PokemonBoostableStat,
    boost: &i8,
    attacking_side_ref: &SideReference,
    target_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) -> bool {
    // Single point for checking whether a boost can be applied to a pokemon
    // along with side effects that that boost
    // applies the boost & side effects if applicable
    // returns whether the requested boost was actually applied
    let mut boost_was_applied = false;
    let target_pkmn = target_side.get_active_immutable();
    let target_pkmn_ability = target_pkmn.ability;

    if boost != &0
        && !(boost < &0
            && target_side_ref != attacking_side_ref
            && target_pkmn
                .immune_to_stats_lowered_by_opponent(&stat, &target_side.volatile_statuses))
        && target_pkmn.hp != 0
    {
        let mut boost_amount = *boost;
        if target_pkmn_ability == Abilities::CONTRARY {
            boost_amount *= -1;
        }
        boost_amount = get_boost_amount(target_side, &stat, boost_amount);
        if boost_amount != 0 {
            boost_was_applied = true;
            match stat {
                PokemonBoostableStat::Attack => target_side.attack_boost += boost_amount,
                PokemonBoostableStat::Defense => target_side.defense_boost += boost_amount,
                PokemonBoostableStat::SpecialAttack => {
                    target_side.special_attack_boost += boost_amount
                }
                PokemonBoostableStat::SpecialDefense => {
                    target_side.special_defense_boost += boost_amount
                }
                PokemonBoostableStat::Speed => target_side.speed_boost += boost_amount,
                PokemonBoostableStat::Evasion => target_side.evasion_boost += boost_amount,
                PokemonBoostableStat::Accuracy => target_side.accuracy_boost += boost_amount,
            }
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *target_side_ref,
                    stat: *stat,
                    amount: boost_amount,
                }));

            if boost_amount < 0 {
                if target_pkmn_ability == Abilities::DEFIANT
                    && attacking_side_ref != target_side_ref
                    && target_side.attack_boost < 6
                {
                    let defiant_boost_amount = cmp::min(6 - target_side.attack_boost, 2);
                    target_side.attack_boost += defiant_boost_amount;
                    instructions
                        .instruction_list
                        .push(Instruction::Boost(BoostInstruction {
                            side_ref: *target_side_ref,
                            stat: PokemonBoostableStat::Attack,
                            amount: defiant_boost_amount,
                        }));
                } else if target_pkmn_ability == Abilities::COMPETITIVE
                    && attacking_side_ref != target_side_ref
                    && target_side.special_attack_boost < 6
                {
                    let competitive_boost_amount =
                        cmp::min(6 - target_side.special_attack_boost, 2);
                    target_side.special_attack_boost += competitive_boost_amount;
                    instructions
                        .instruction_list
                        .push(Instruction::Boost(BoostInstruction {
                            side_ref: *target_side_ref,
                            stat: PokemonBoostableStat::SpecialAttack,
                            amount: competitive_boost_amount,
                        }));
                }
            }
        }
    }
    boost_was_applied
}

pub fn apply_boost_from_opponent(
    state: &mut State,
    stat: &PokemonBoostableStat,
    boost: &i8,
    target_side_ref: &SideReference,
    ignores_ability: bool,
    instructions: &mut StateInstructions,
) -> bool {
    let source_side_ref = target_side_ref.get_other_side();
    let is_suppressed = suppresses_abilities(
        state
            .get_side_immutable(&source_side_ref)
            .get_active_immutable(),
    );
    let target_side = state.get_side(target_side_ref);
    if boost < &0
        && !ignores_ability
        && !is_suppressed
        && target_side.get_active_immutable().ability == Abilities::MIRRORARMOR
        && target_side.get_active_immutable().hp > 0
    {
        if get_boost_amount(target_side, stat, *boost) != 0 {
            let source_side = state.get_side(&source_side_ref);
            let had_substitute = source_side
                .volatile_statuses
                .remove_with_check(&PokemonVolatileStatus::SUBSTITUTE);
            apply_boost_instruction(
                source_side,
                stat,
                boost,
                target_side_ref,
                &source_side_ref,
                instructions,
            );
            if had_substitute {
                source_side
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::SUBSTITUTE);
            }
        }
        return false;
    }
    let ability = target_side.get_active_immutable().ability;
    let suppresses_ability = is_suppressed || (ignores_ability && mold_breaker_ignores(&ability));
    if suppresses_ability {
        target_side.get_active().ability = Abilities::NONE;
    }
    let boost_was_applied = apply_boost_instruction(
        target_side,
        stat,
        boost,
        &source_side_ref,
        target_side_ref,
        instructions,
    );
    if suppresses_ability {
        target_side.get_active().ability = ability;
    }
    boost_was_applied
}

pub fn apply_boost_through_substitute(
    state: &mut State,
    stat: &PokemonBoostableStat,
    boost: &i8,
    target_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let had_substitute = state
        .get_side(target_side_ref)
        .volatile_statuses
        .remove_with_check(&PokemonVolatileStatus::SUBSTITUTE);
    apply_boost_from_opponent(state, stat, boost, target_side_ref, false, instructions);
    if had_substitute {
        state
            .get_side(target_side_ref)
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
    }
}

fn get_instructions_from_boosts(
    state: &mut State,
    boosts: &Boost,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let target_side_ref: SideReference;
    match boosts.target {
        MoveTarget::Opponent => target_side_ref = attacking_side_reference.get_other_side(),
        MoveTarget::User => target_side_ref = *attacking_side_reference,
    }
    let boostable_stats = boosts.boosts.get_as_pokemon_boostable();
    for (pkmn_boostable_stat, boost) in boostable_stats.iter().filter(|(_, b)| b != &0) {
        if boosts.target == MoveTarget::Opponent {
            let ignores_ability = matches!(
                state
                    .get_side_immutable(attacking_side_reference)
                    .get_active_immutable()
                    .ability,
                Abilities::MOLDBREAKER | Abilities::TERAVOLT | Abilities::TURBOBLAZE
            );
            apply_boost_from_opponent(
                state,
                pkmn_boostable_stat,
                boost,
                &target_side_ref,
                ignores_ability,
                incoming_instructions,
            );
            continue;
        }
        let is_suppressed = suppresses_abilities(
            state
                .get_side_immutable(&target_side_ref.get_other_side())
                .get_active_immutable(),
        );
        let side = state.get_side(&target_side_ref);
        let ability = side.get_active_immutable().ability;
        if is_suppressed {
            side.get_active().ability = Abilities::NONE;
        }
        apply_boost_instruction(
            side,
            pkmn_boostable_stat,
            boost,
            attacking_side_reference,
            &target_side_ref,
            incoming_instructions,
        );
        side.get_active().ability = ability;
    }
}

fn compare_health_with_damage_multiples(max_damage: i16, health: i16) -> (i16, i16) {
    let max_damage_f32 = max_damage as f32;
    let health_f32 = health as f32;

    let mut total_less_than = 0;
    let mut num_less_than = 0;
    let mut num_greater_than = 0;
    let increment = max_damage as f32 * 0.01;
    let mut damage = max_damage_f32 * 0.85;
    for _ in 0..16 {
        if damage < health_f32 {
            total_less_than += damage as i16;
            num_less_than += 1;
        } else if damage > health_f32 {
            num_greater_than += 1;
        }
        damage += increment;
    }

    (total_less_than / num_less_than, num_greater_than)
}

fn get_instructions_from_secondaries(
    state: &mut State,
    attacker_choice: &Choice,
    secondaries: &[Secondary],
    side_reference: &SideReference,
    mut incoming_instructions: StateInstructions,
    keep_len: usize,
    hit_sub: bool,
    final_instructions: &mut dyn BranchOutput,
) {
    // `incoming_instructions` are fully applied to the state when this is called
    // only the first `keep_len` of them are still applied when it returns
    for (i, secondary) in secondaries.iter().enumerate() {
        if secondary.target == MoveTarget::Opponent && hit_sub {
            continue;
        }
        let secondary_percent_hit = (secondary.chance / 100.0).min(1.0);

        if secondary_percent_hit <= 0.0 {
            continue;
        }

        if secondary_percent_hit < 1.0 {
            let applied_len = incoming_instructions.instruction_list.len();
            let mut secondary_miss_instructions = incoming_instructions.clone();
            secondary_miss_instructions.update_percentage(1.0 - secondary_percent_hit);
            get_instructions_from_secondaries(
                state,
                attacker_choice,
                &secondaries[i + 1..],
                side_reference,
                secondary_miss_instructions,
                applied_len,
                hit_sub,
                final_instructions,
            );
        }

        incoming_instructions.update_percentage(secondary_percent_hit);
        let goes_through_substitute = secondary.target == MoveTarget::Opponent
            && state
                .get_side(&side_reference.get_other_side())
                .volatile_statuses
                .remove_with_check(&PokemonVolatileStatus::SUBSTITUTE);
        match &secondary.effect {
            Effect::VolatileStatus(volatile_status) => {
                get_instructions_from_volatile_statuses(
                    state,
                    attacker_choice,
                    &VolatileStatus {
                        target: secondary.target.clone(),
                        volatile_status: volatile_status.clone(),
                    },
                    side_reference,
                    &mut incoming_instructions,
                );
            }
            Effect::Boost(boost) => {
                get_instructions_from_boosts(
                    state,
                    &Boost {
                        target: secondary.target.clone(),
                        boosts: boost.clone(),
                    },
                    side_reference,
                    &mut incoming_instructions,
                );
            }
            Effect::Status(status) => {
                get_instructions_from_status_of_move(
                    state,
                    attacker_choice,
                    &Status {
                        target: secondary.target.clone(),
                        status: status.clone(),
                    },
                    side_reference,
                    &mut incoming_instructions,
                    hit_sub,
                );
            }
            Effect::Heal(heal_amount) => {
                get_instructions_from_heal(
                    state,
                    &Heal {
                        target: secondary.target.clone(),
                        amount: *heal_amount,
                    },
                    side_reference,
                    &mut incoming_instructions,
                );
            }
            Effect::RemoveItem => {
                let secondary_target_side_ref: SideReference;
                match secondary.target {
                    MoveTarget::Opponent => {
                        secondary_target_side_ref = side_reference.get_other_side();
                    }
                    MoveTarget::User => {
                        secondary_target_side_ref = *side_reference;
                    }
                }
                let target_pkmn = state.get_side(&secondary_target_side_ref).get_active();
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ChangeItem(ChangeItemInstruction {
                        side_ref: secondary_target_side_ref,
                        current_item: target_pkmn.item.clone(),
                        new_item: Items::NONE,
                    }));
                target_pkmn.item = Items::NONE;
            }
        }
        if goes_through_substitute {
            state
                .get_side(&side_reference.get_other_side())
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
        }
    }

    final_instructions.push_and_unwind_to(state, incoming_instructions, keep_len);
}

const HP_FRACTION_EPSILON: f32 = 0.001;

fn truncate_hp(amount: f32) -> i16 {
    (amount + HP_FRACTION_EPSILON.copysign(amount)) as i16
}

#[cfg(feature = "gen4")]
fn round_hp(amount: f32) -> i16 {
    truncate_hp(amount)
}

#[cfg(not(feature = "gen4"))]
fn round_hp(amount: f32) -> i16 {
    truncate_hp(amount + 0.5)
}

fn get_instructions_from_heal(
    state: &mut State,
    heal: &Heal,
    attacking_side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    let target_side_ref: SideReference;
    match heal.target {
        MoveTarget::Opponent => target_side_ref = attacking_side_reference.get_other_side(),
        MoveTarget::User => target_side_ref = *attacking_side_reference,
    }

    let target_side = state.get_side(&target_side_ref);
    if heal.amount > 0.0 && target_side.healing_is_blocked() {
        return;
    }
    let target_pkmn = target_side.get_active();

    let fraction_of_maxhp = heal.amount * target_pkmn.maxhp as f32;
    let mut health_recovered = if heal.amount > 0.0 && heal.target == MoveTarget::User {
        round_hp(fraction_of_maxhp)
    } else {
        truncate_hp(fraction_of_maxhp)
    };
    let final_health = target_pkmn.hp + health_recovered;
    if final_health > target_pkmn.maxhp {
        health_recovered -= final_health - target_pkmn.maxhp;
    } else if final_health < 0 {
        health_recovered -= final_health;
    }

    if health_recovered != 0 {
        let ins = Instruction::Heal(HealInstruction {
            side_ref: target_side_ref,
            heal_amount: health_recovered,
        });
        target_pkmn.hp += health_recovered;
        incoming_instructions.instruction_list.push(ins);
        if health_recovered < 0 && target_pkmn.hp == 0 {
            soulheart_after_indirect_faint(state, &target_side_ref, incoming_instructions);
        }
    }
}

fn boosted_accuracy(accuracy_boost: i8) -> f32 {
    if accuracy_boost < 0 {
        3.0 / (3.0 - accuracy_boost as f32)
    } else {
        (3.0 + accuracy_boost as f32) / 3.0
    }
}

#[cfg(not(feature = "gen4"))]
fn beatup_hit_count(side: &Side) -> i8 {
    side.pokemon
        .into_iter()
        .filter(|p| p.hp > 0 && p.status == PokemonStatus::NONE)
        .count() as i8
        + (side.get_active_immutable().status != PokemonStatus::NONE) as i8
}

fn start_truant(
    state: &State,
    side_ref: &SideReference,
    choice: &Choice,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side_immutable(side_ref);
    if side.get_active_immutable().ability == Abilities::TRUANT
        && choice.move_id != Choices::NONE
        && side.get_active_immutable().hp > 0
        && !side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TRUANT)
        && !side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::MUSTRECHARGE)
    {
        instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::TRUANT,
                },
            ));
    }
}

fn end_move_volatiles_when_aborted(
    state: &State,
    side_ref: &SideReference,
    choice: &Choice,
    instructions: &mut StateInstructions,
) {
    if state
        .get_side_immutable(side_ref)
        .volatile_statuses
        .contains(&PokemonVolatileStatus::DESTINYBOND)
    {
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::DESTINYBOND,
                },
            ));
    }
    if cfg!(any(feature = "gen9", feature = "champions"))
        && choice.move_type == PokemonType::ELECTRIC
        && choice.move_id != Choices::CHARGE
        && state
            .get_side_immutable(side_ref)
            .volatile_statuses
            .contains(&PokemonVolatileStatus::CHARGE)
    {
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::CHARGE,
                },
            ));
    }
}

fn end_interrupted_locked_move(
    state: &State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side_immutable(side_ref);
    if !side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::LOCKEDMOVE)
        || side.volatile_status_durations.lockedmove >= 2
    {
        return;
    }
    let duration = side.volatile_status_durations.lockedmove;
    if duration != 0 {
        instructions
            .instruction_list
            .push(Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
                    amount: -1 * duration,
                },
            ));
    }
    instructions
        .instruction_list
        .push(Instruction::RemoveVolatileStatus(
            RemoveVolatileStatusInstruction {
                side_ref: *side_ref,
                volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
            },
        ));
    let active = side.get_active_immutable();
    if !is_choice_item(active.item) {
        for move_index in [
            PokemonMoveIndex::M0,
            PokemonMoveIndex::M1,
            PokemonMoveIndex::M2,
            PokemonMoveIndex::M3,
        ] {
            if active.moves[&move_index].disabled {
                instructions.instruction_list.push(Instruction::EnableMove(
                    EnableMoveInstruction {
                        side_ref: *side_ref,
                        move_index,
                    },
                ));
            }
        }
    }
}

fn take_crash_damage(
    state: &mut State,
    crash_fraction: f32,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let attacker = state.get_side(attacking_side_ref).get_active();
    let damage_amount = cmp::min((attacker.maxhp as f32 * crash_fraction) as i16, attacker.hp);
    attacker.hp -= damage_amount;
    let fainted = damage_amount > 0 && attacker.hp == 0;
    instructions
        .instruction_list
        .push(Instruction::Damage(DamageInstruction {
            side_ref: *attacking_side_ref,
            damage_amount,
        }));
    if fainted {
        soulheart_after_indirect_faint(state, attacking_side_ref, instructions);
    }
}

fn check_move_hit_or_miss(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    damage: Option<(i16, i16)>,
    incoming_instructions: &mut StateInstructions,
    frozen_instructions: &mut dyn BranchOutput,
) {
    /*
    Checks whether a move can miss

    If the move can miss - adds it to `frozen_instructions`, signifying that the rest of the
    half-turn will not run.

    Otherwise, update the incoming instructions' percent_hit to reflect the chance of the move hitting
    */
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let attacking_pokemon = attacking_side.get_active_immutable();

    let mut accuracy_boost = attacking_side.accuracy_boost;
    if choice.target == MoveTarget::Opponent
        && defending_side.get_active_immutable().ability == Abilities::UNAWARE
        && !ignores_target_ability(attacking_pokemon, choice, &Abilities::UNAWARE)
    {
        accuracy_boost = 0;
    }
    if choice.target == MoveTarget::Opponent
        && defending_side.evasion_boost < 0
        && attacking_pokemon.ability != Abilities::UNAWARE
    {
        accuracy_boost = (accuracy_boost - defending_side.evasion_boost).min(6);
    }
    let mut percent_hit = ((choice.accuracy / 100.0) * boosted_accuracy(accuracy_boost)).min(1.0);
    if choice.target == MoveTarget::Opponent
        && !choice.blocked
        && defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::GLAIVERUSH)
    {
        percent_hit = 1.0;
    }
    if Some((0, 0)) == damage {
        percent_hit = 0.0;
    }

    if percent_hit < 1.0 {
        let applied_len = incoming_instructions.instruction_list.len();
        let mut move_missed_instruction = incoming_instructions.clone();
        move_missed_instruction.update_percentage(1.0 - percent_hit);
        if let Some(crash_fraction) = choice.crash {
            take_crash_damage(
                state,
                crash_fraction,
                attacking_side_ref,
                &mut move_missed_instruction,
            );
            for instruction in move_missed_instruction.instruction_list[applied_len..]
                .iter()
                .rev()
            {
                state.reverse_one_instruction(instruction);
            }
        }

        let attacking_side = state.get_side_immutable(attacking_side_ref);
        let attacking_pokemon = attacking_side.get_active_immutable();
        if Items::BLUNDERPOLICY == attacking_pokemon.item {
            let boost_amount = get_boost_amount(attacking_side, &PokemonBoostableStat::Speed, 2);
            move_missed_instruction
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *attacking_side_ref,
                    stat: PokemonBoostableStat::Speed,
                    amount: boost_amount,
                }));
            move_missed_instruction
                .instruction_list
                .push(Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: *attacking_side_ref,
                    current_item: Items::BLUNDERPOLICY,
                    new_item: Items::NONE,
                }));
        }

        end_interrupted_locked_move(state, attacking_side_ref, &mut move_missed_instruction);
        start_truant(
            state,
            attacking_side_ref,
            choice,
            &mut move_missed_instruction,
        );

        frozen_instructions.push_partial(state, move_missed_instruction, applied_len);
    }
    incoming_instructions.update_percentage(percent_hit);
}

fn get_instructions_from_drag(
    state: &mut State,
    choice: &Choice,
    attacking_side_reference: &SideReference,
    mut incoming_instructions: StateInstructions,
    keep_len: usize,
    frozen_instructions: &mut dyn BranchOutput,
) {
    let defending_side = state.get_side(&attacking_side_reference.get_other_side());
    if defending_side.get_active_immutable().hp == 0 {
        frozen_instructions.push_and_unwind_to(state, incoming_instructions, keep_len);
        return;
    }

    let defending_side_alive_reserve_indices = defending_side.get_alive_pkmn_indices();

    let num_alive_reserve = defending_side_alive_reserve_indices.len();
    if num_alive_reserve > 0 {
        berry_end_of_turn(
            state,
            &attacking_side_reference.get_other_side(),
            &mut incoming_instructions,
        );
    }

    unwind_to(state, &incoming_instructions, keep_len);

    if num_alive_reserve == 0 {
        frozen_instructions.push_partial(state, incoming_instructions, keep_len);
        return;
    }

    for pkmn_id in defending_side_alive_reserve_indices {
        let mut cloned_instructions = incoming_instructions.clone();
        for instruction in cloned_instructions.instruction_list[keep_len..].iter() {
            state.apply_one_instruction(instruction);
        }
        let dragged_side_ref = attacking_side_reference.get_other_side();
        replace_active_pokemon(state, pkmn_id, dragged_side_ref, &mut cloned_instructions);
        let (attacking_side, dragged_side) =
            state.get_both_sides_immutable(attacking_side_reference);
        let hazards_ignore_ability = !cfg!(feature = "gen4")
            && ignores_target_ability(
                attacking_side.get_active_immutable(),
                choice,
                &dragged_side.get_active_immutable().ability,
            );
        generate_instructions_from_switch_in_effects(
            state,
            dragged_side_ref,
            hazards_ignore_ability,
            &mut cloned_instructions,
        );
        activate_waiting_trace(
            state,
            dragged_side_ref.get_other_side(),
            &mut cloned_instructions,
        );
        cloned_instructions.update_percentage(1.0 / num_alive_reserve as f32);
        frozen_instructions.push_and_unwind_to(state, cloned_instructions, keep_len);
    }
}

fn reset_damage_dealt(
    damage_dealt: &DamageDealt,
    side_reference: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    // This creates instructions but does not modify the side
    // because this function is called before the state applies the instructions

    if damage_dealt.damage != 0 {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeDamageDealtDamage(
                ChangeDamageDealtDamageInstruction {
                    side_ref: *side_reference,
                    damage_change: 0 - damage_dealt.damage,
                },
            ));
    }
    if damage_dealt.move_category != MoveCategory::Physical {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeDamageDealtMoveCatagory(
                ChangeDamageDealtMoveCategoryInstruction {
                    side_ref: *side_reference,
                    move_category: MoveCategory::Physical,
                    previous_move_category: damage_dealt.move_category,
                },
            ));
    }
    if damage_dealt.hit_substitute {
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleDamageDealtHitSubstitute(
                ToggleDamageDealtHitSubstituteInstruction {
                    side_ref: *side_reference,
                },
            ));
    }
}

fn set_damage_dealt(
    attacking_side: &mut Side,
    attacking_side_ref: &SideReference,
    damage_dealt: i16,
    choice: &Choice,
    hit_substitute: bool,
    incoming_instructions: &mut StateInstructions,
) {
    if attacking_side.damage_dealt.damage != damage_dealt {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeDamageDealtDamage(
                ChangeDamageDealtDamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_change: damage_dealt - attacking_side.damage_dealt.damage,
                },
            ));
        attacking_side.damage_dealt.damage = damage_dealt;
    }

    if attacking_side.damage_dealt.move_category != choice.category {
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeDamageDealtMoveCatagory(
                ChangeDamageDealtMoveCategoryInstruction {
                    side_ref: *attacking_side_ref,
                    move_category: choice.category,
                    previous_move_category: attacking_side.damage_dealt.move_category,
                },
            ));
        attacking_side.damage_dealt.move_category = choice.category;
    }

    if attacking_side.damage_dealt.hit_substitute != hit_substitute {
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleDamageDealtHitSubstitute(
                ToggleDamageDealtHitSubstituteInstruction {
                    side_ref: *attacking_side_ref,
                },
            ));
        attacking_side.damage_dealt.hit_substitute = hit_substitute;
    }
}

#[cfg(feature = "gen4")]
pub fn survives_lethal_hit_with_sturdy(
    _attacker: &Pokemon,
    _choice: &Choice,
    _defender: &Pokemon,
) -> bool {
    false
}

#[cfg(not(feature = "gen4"))]
pub fn survives_lethal_hit_with_sturdy(
    attacker: &Pokemon,
    choice: &Choice,
    defender: &Pokemon,
) -> bool {
    defender.ability == Abilities::STURDY
        && !suppresses_abilities(attacker)
        && !ignores_target_ability(attacker, choice, &defender.ability)
}

fn generate_instructions_from_damage(
    mut state: &mut State,
    choice: &mut Choice,
    calculated_damage: i16,
    attacking_side_ref: &SideReference,
    mut incoming_instructions: &mut StateInstructions,
) -> bool {
    /*
    TODO:
        - arbitrary other after_move as well from the old engine (triggers on hit OR miss)
            - dig/dive/bounce/fly volatilestatus
    */
    let mut hit_sub = false;
    let attacking_side = state.get_side(attacking_side_ref);
    let attacking_pokemon = attacking_side.get_active();

    if calculated_damage <= 0 {
        if let Some(crash_fraction) = choice.crash {
            let crash_amount = (attacking_pokemon.maxhp as f32 * crash_fraction) as i16;
            let damage_taken = cmp::min(crash_amount, attacking_pokemon.hp);
            let crash_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *attacking_side_ref,
                damage_amount: damage_taken,
            });
            attacking_pokemon.hp -= damage_taken;
            incoming_instructions
                .instruction_list
                .push(crash_instruction);
        }
        return hit_sub;
    }

    let percent_hit = (choice.accuracy / 100.0).min(1.0);

    if percent_hit > 0.0 {
        let should_use_damage_dealt = state.use_damage_dealt;
        let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
        let attacking_pokemon = attacking_side.get_active();
        let mut damage_dealt;
        let mut hit_pokemon = false;
        if defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
            && !choice.flags.sound
            && !matches!(
                choice.move_id,
                Choices::HYPERSPACEFURY | Choices::HYPERSPACEHOLE
            )
            && attacking_pokemon.ability != Abilities::INFILTRATOR
        {
            damage_dealt = cmp::min(calculated_damage, defending_side.substitute_health);
            let substitute_damage_dealt = cmp::min(calculated_damage, damage_dealt);
            let substitute_instruction = Instruction::DamageSubstitute(DamageInstruction {
                side_ref: attacking_side_ref.get_other_side(),
                damage_amount: substitute_damage_dealt,
            });
            defending_side.substitute_health -= substitute_damage_dealt;
            incoming_instructions
                .instruction_list
                .push(substitute_instruction);

            if should_use_damage_dealt {
                set_damage_dealt(
                    attacking_side,
                    attacking_side_ref,
                    damage_dealt,
                    choice,
                    true,
                    &mut incoming_instructions,
                );
            }

            if defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
                && defending_side.substitute_health == 0
            {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                        },
                    ));
                defending_side
                    .volatile_statuses
                    .remove(&PokemonVolatileStatus::SUBSTITUTE);
            }

            let defending_pokemon = defending_side.get_active();
            if defending_pokemon.item == Items::AIRBALLOON {
                defending_pokemon.item = Items::NONE;
                incoming_instructions
                    .instruction_list
                    .push(Instruction::ChangeItem(ChangeItemInstruction {
                        side_ref: attacking_side_ref.get_other_side(),
                        current_item: Items::AIRBALLOON,
                        new_item: Items::NONE,
                    }));
            }

            hit_sub = true;
        } else {
            let has_endure = defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::ENDURE);
            let attacking_pokemon = attacking_side.get_active();
            let defending_pokemon = defending_side.get_active();
            let mut knocked_out = false;
            damage_dealt = cmp::min(calculated_damage, defending_pokemon.hp);
            if damage_dealt != 0 {
                if damage_dealt >= defending_pokemon.hp {
                    let at_full_hp = defending_pokemon.maxhp == defending_pokemon.hp;
                    if has_endure
                        || (at_full_hp
                            && survives_lethal_hit_with_sturdy(
                                attacking_pokemon,
                                choice,
                                defending_pokemon,
                            ))
                    {
                        damage_dealt -= 1;
                    } else if at_full_hp && defending_pokemon.item == Items::FOCUSSASH {
                        damage_dealt -= 1;
                        defending_pokemon.item = Items::NONE;
                        incoming_instructions
                            .instruction_list
                            .push(Instruction::ChangeItem(ChangeItemInstruction {
                                side_ref: attacking_side_ref.get_other_side(),
                                current_item: Items::FOCUSSASH,
                                new_item: Items::NONE,
                            }));
                    }
                }

                if damage_dealt >= defending_pokemon.hp {
                    knocked_out = true;
                }

                let damage_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: attacking_side_ref.get_other_side(),
                    damage_amount: damage_dealt,
                });
                defending_pokemon.hp -= damage_dealt;
                incoming_instructions
                    .instruction_list
                    .push(damage_instruction);
                if !knocked_out && defending_pokemon.item == Items::AIRBALLOON {
                    defending_pokemon.item = Items::NONE;
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::ChangeItem(ChangeItemInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            current_item: Items::AIRBALLOON,
                            new_item: Items::NONE,
                        }));
                }

                if knocked_out
                    && defending_side
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::DESTINYBOND)
                {
                    let damage_instruction = Instruction::Damage(DamageInstruction {
                        side_ref: *attacking_side_ref,
                        damage_amount: attacking_pokemon.hp,
                    });
                    attacking_pokemon.hp = 0;
                    incoming_instructions
                        .instruction_list
                        .push(damage_instruction);
                }

                if should_use_damage_dealt {
                    set_damage_dealt(
                        attacking_side,
                        attacking_side_ref,
                        damage_dealt,
                        choice,
                        false,
                        &mut incoming_instructions,
                    );
                }

                if !knocked_out
                    && defending_side.get_active_immutable().status == PokemonStatus::FREEZE
                {
                    let thaws_target = !cfg!(any(feature = "gen4", feature = "gen5"))
                        && matches!(
                            choice.move_id,
                            Choices::HYDROSTEAM
                                | Choices::MATCHAGOTCHA
                                | Choices::SCALD
                                | Choices::SCORCHINGSANDS
                                | Choices::STEAMERUPTION
                        );
                    if thaws_target || choice.move_type == PokemonType::FIRE {
                        if thaws_target {
                            choice.secondaries = None;
                        }
                        add_remove_status_instructions(
                            &mut incoming_instructions,
                            defending_side.active_index,
                            attacking_side_ref.get_other_side(),
                            defending_side,
                        );
                    }
                }

                hit_pokemon = true;
            }
        }

        let attacking_side = state.get_side(attacking_side_ref);
        let healing_is_blocked = attacking_side.healing_is_blocked();
        let attacking_pokemon = attacking_side.get_active();
        if let Some(drain_fraction) = choice
            .drain
            .filter(|fraction| *fraction < 0.0 || !healing_is_blocked)
            .filter(|_| attacking_pokemon.hp > 0)
        {
            let drain_amount = if damage_dealt <= 0 {
                0
            } else if hit_sub && !cfg!(feature = "gen4") {
                (damage_dealt as f32 * drain_fraction.abs()).ceil() as i16
            } else {
                cmp::max(round_hp(damage_dealt as f32 * drain_fraction.abs()), 1)
            };
            let drain_amount = if drain_fraction < 0.0 {
                -1 * cmp::min(drain_amount, attacking_pokemon.hp)
            } else {
                drain_amount
            };
            let heal_amount =
                cmp::min(drain_amount, attacking_pokemon.maxhp - attacking_pokemon.hp);
            if heal_amount != 0 {
                let drain_instruction = Instruction::Heal(HealInstruction {
                    side_ref: *attacking_side_ref,
                    heal_amount: heal_amount,
                });
                attacking_pokemon.hp += heal_amount;
                incoming_instructions
                    .instruction_list
                    .push(drain_instruction);
            }
        }

        if hit_pokemon {
            if choice.move_id == Choices::CLEARSMOG {
                state.reset_boosts(
                    &attacking_side_ref.get_other_side(),
                    &mut incoming_instructions.instruction_list,
                );
            }
            let had_rocky_helmet = state
                .get_side_immutable(&attacking_side_ref.get_other_side())
                .get_active_immutable()
                .item
                == Items::ROCKYHELMET;
            ability_after_damage_hit(
                &mut state,
                choice,
                attacking_side_ref,
                damage_dealt,
                &mut incoming_instructions,
            );
            if had_rocky_helmet {
                rocky_helmet_after_damage_hit(
                    &mut state,
                    attacking_side_ref,
                    choice,
                    damage_dealt,
                    &mut incoming_instructions,
                );
            }
        }

        let recoil = choice
            .recoil
            .filter(|_| !avoids_recoil_after_neutralizing_gas(&state, choice, attacking_side_ref));
        if let Some(recoil_fraction) = recoil {
            if state.get_side(attacking_side_ref).get_active().hp > 0 {
                berry_end_of_turn(state, attacking_side_ref, incoming_instructions);
            }
            let attacking_pokemon = state.get_side(attacking_side_ref).get_active();
            let recoil_amount = if damage_dealt > 0 {
                cmp::max(round_hp(damage_dealt as f32 * recoil_fraction), 1)
            } else {
                0
            };
            let damage_amount = cmp::min(recoil_amount, attacking_pokemon.hp);
            let recoil_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *attacking_side_ref,
                damage_amount: damage_amount,
            });
            attacking_pokemon.hp -= damage_amount;
            incoming_instructions
                .instruction_list
                .push(recoil_instruction);
        }
        choice_after_damage_hit(
            &mut state,
            &choice,
            attacking_side_ref,
            &mut incoming_instructions,
            hit_sub,
        );
    }
    hit_sub
}

#[cfg(any(feature = "gen9", feature = "champions"))]
fn use_up_charge(
    state: &mut State,
    choice: &Choice,
    attacking_side: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    if choice.move_type == PokemonType::ELECTRIC
        && choice.move_id != Choices::CHARGE
        && state
            .get_side(attacking_side)
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::CHARGE)
    {
        incoming_instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *attacking_side,
                    volatile_status: PokemonVolatileStatus::CHARGE,
                },
            ));
    }
}

fn starts_charging(state: &State, choice: &Choice, attacking_side: &SideReference) -> bool {
    if !choice.flags.charge
        || state
            .get_side_immutable(attacking_side)
            .get_active_immutable()
            .item
            == Items::POWERHERB
    {
        return false;
    }
    match choice.move_id {
        Choices::SOLARBEAM | Choices::SOLARBLADE => {
            !state.weather_is_active(&Weather::SUN) && !state.weather_is_active(&Weather::HARSHSUN)
        }
        Choices::ELECTROSHOT => !state.weather_is_active(&Weather::RAIN),
        _ => true,
    }
}

#[cfg(not(feature = "gen4"))]
fn explode_without_target(
    state: &mut State,
    choice: &Choice,
    attacking_side: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    if !matches!(
        choice.move_id,
        Choices::EXPLOSION | Choices::MISTYEXPLOSION | Choices::SELFDESTRUCT
    ) {
        return;
    }
    let attacker = state.get_side(attacking_side).get_active();
    if attacker.status == PokemonStatus::SLEEP && !choice.sleep_talk_move {
        return;
    }
    incoming_instructions
        .instruction_list
        .push(Instruction::Damage(DamageInstruction {
            side_ref: *attacking_side,
            damage_amount: attacker.hp,
        }));
    attacker.hp = 0;
}

fn move_has_no_effect(state: &State, choice: &Choice, attacking_side_ref: &SideReference) -> bool {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let attacker = attacking_side.get_active_immutable();
    let defender = defending_side.get_active_immutable();

    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    if choice.flags.powder
        && choice.target == MoveTarget::Opponent
        && defender.has_type(&PokemonType::GRASS)
    {
        return true;
    }

    if choice.category == MoveCategory::Status
        && choice.target == MoveTarget::Opponent
        && choice.side_condition.is_none()
        && (choice.flags.protect || choice.flags.reflectable)
        && defending_side.active_is_semi_invulnerable()
        && attacker.ability != Abilities::NOGUARD
        && defender.ability != Abilities::NOGUARD
        && !(choice.move_id == Choices::TOXIC
            && !cfg!(any(feature = "gen4", feature = "gen5"))
            && attacker.has_type(&PokemonType::POISON))
    {
        return true;
    }

    if choice.move_type == PokemonType::ELECTRIC
        && choice.target == MoveTarget::Opponent
        && defender.has_type(&PokemonType::GROUND)
        && !(choice.category == MoveCategory::Status
            && matches!(
                defender.ability,
                Abilities::LIGHTNINGROD | Abilities::MOTORDRIVE | Abilities::VOLTABSORB
            ))
    {
        return true;
    } else if matches!(choice.move_id, Choices::HEALINGWISH | Choices::LUNARDANCE)
        && attacking_side.visible_alive_pkmn() <= 1
    {
        return true;
    } else if state.terrain_is_active(&Terrain::PSYCHICTERRAIN)
        && state
            .get_side_immutable(&attacking_side_ref.get_other_side())
            .active_is_grounded()
        && choice.target == MoveTarget::Opponent
        && choice.side_condition.is_none()
        && choice.priority > 0
    {
        return true;
    } else if choice.move_id == Choices::ENCORE {
        return match state
            .get_side_immutable(&attacking_side_ref.get_other_side())
            .last_used_move
        {
            LastUsedMove::None => true,
            LastUsedMove::Move(move_index) => {
                let last_move = &defender.moves[&move_index];
                last_move.pp <= 0
                    || matches!(
                        last_move.id,
                        Choices::ENCORE
                            | Choices::MIMIC
                            | Choices::MIRRORMOVE
                            | Choices::SKETCH
                            | Choices::STRUGGLE
                            | Choices::TRANSFORM
                    )
                    || (!cfg!(feature = "gen4")
                        && matches!(
                            last_move.id,
                            Choices::ASSIST
                                | Choices::COPYCAT
                                | Choices::DYNAMAXCANNON
                                | Choices::MEFIRST
                                | Choices::METRONOME
                                | Choices::NATUREPOWER
                                | Choices::SLEEPTALK
                        ))
            }
            LastUsedMove::Switch(_) => true,
        };
    }
    false
}

fn is_affected_by_pressure(choice: &Choice, attacker: &Pokemon) -> bool {
    choice.target == MoveTarget::Opponent
        && (choice.move_id != Choices::CURSE || attacker.has_type(&PokemonType::GHOST))
        || matches!(
            choice.move_id,
            Choices::HAZE
                | Choices::CHILLYRECEPTION
                | Choices::COURTCHANGE
                | Choices::PERISHSONG
                | Choices::SUNNYDAY
                | Choices::RAINDANCE
                | Choices::SANDSTORM
                | Choices::HAIL
                | Choices::SNOWSCAPE
                | Choices::ELECTRICTERRAIN
                | Choices::GRASSYTERRAIN
                | Choices::MISTYTERRAIN
                | Choices::PSYCHICTERRAIN
                | Choices::TRICKROOM
        )
}

fn cannot_use_move(state: &State, choice: &Choice, attacking_side_ref: &SideReference) -> bool {
    let attacking_side = state.get_side_immutable(attacking_side_ref);

    // If you were taunted, you can't use a Physical/Special move
    if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TAUNT)
        && matches!(choice.category, MoveCategory::Status)
    {
        return true;
    } else if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::FLINCH)
    {
        return true;
    } else if choice.flags.heal
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::HEALBLOCK)
    {
        return true;
    } else if choice.flags.sound
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::THROATCHOP)
    {
        return true;
    }
    false
}

#[cfg(feature = "terastallization")]
const BASE_POWER_ABILITIES: [Abilities; 10] = [
    Abilities::SHEERFORCE,
    Abilities::TECHNICIAN,
    Abilities::TOUGHCLAWS,
    Abilities::IRONFIST,
    Abilities::STRONGJAW,
    Abilities::RECKLESS,
    Abilities::SHARPNESS,
    Abilities::MEGALAUNCHER,
    Abilities::PUNKROCK,
    Abilities::SANDFORCE,
];

#[cfg(feature = "terastallization")]
fn terastallized_base_power_floor(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: &SideReference,
) {
    let attacker = state
        .get_side_immutable(attacking_side)
        .get_active_immutable();

    if attacker.terastallized
        && choice.move_type == attacker.tera_type
        && choice.base_power > 0.0
        && choice.base_power < 120.0
        && MOVES
            .get(&choice.move_id)
            .map_or(true, |base_choice| base_choice.priority <= 0)
        && choice.multi_hit() == MultiHitMove::None
        && choice.multi_accuracy() == MultiAccuracyMove::None
    {
        let mut modified_choice = choice.clone();
        modify_choice(state, &mut modified_choice, defender_choice, attacking_side);
        if !matches!(
            attacker.item,
            Items::CHOICEBAND
                | Items::CHOICESPECS
                | Items::EXPERTBELT
                | Items::LIFEORB
                | Items::LIGHTBALL
                | Items::THICKCLUB
        ) {
            item_modify_attack_being_used(state, &mut modified_choice, attacking_side);
        }
        if BASE_POWER_ABILITIES.contains(&attacker.ability) {
            ability_modify_attack_being_used(
                state,
                &mut modified_choice,
                defender_choice,
                attacking_side,
            );
        }
        let (attacker_side, defender_side) = state.get_both_sides_immutable(attacking_side);
        let modified_base_power = modified_choice.base_power
            * terrain_modifier(
                &state.terrain.terrain_type,
                attacker_side.get_active_immutable(),
                defender_side.get_active_immutable(),
                choice,
            );
        if modified_base_power > 0.0 && modified_base_power < 60.0 {
            choice.base_power *= 60.0 / modified_base_power;
        }
    }
}

fn before_move(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: &SideReference,
    incoming_instructions: &mut StateInstructions,
) {
    #[cfg(feature = "terastallization")]
    terastallized_base_power_floor(state, choice, defender_choice, attacking_side);

    let defending_side = state.get_side_immutable(&attacking_side.get_other_side());
    let hits_target = if matches!(
        defending_side.get_active_immutable().ability,
        Abilities::ICEFACE | Abilities::DISGUISE
    ) || state
        .get_side_immutable(attacking_side)
        .get_active_immutable()
        .ability
        == Abilities::GULPMISSILE
    {
        let mut modified_choice = choice.clone();
        modify_choice(state, &mut modified_choice, defender_choice, attacking_side);
        ability_modify_attack_being_used(
            state,
            &mut modified_choice,
            defender_choice,
            attacking_side,
        );
        ability_modify_attack_against(state, &mut modified_choice, defender_choice, attacking_side);
        choice.category = modified_choice.category;
        let attacker = state
            .get_side_immutable(attacking_side)
            .get_active_immutable();
        let hits_substitute = defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
            && !choice.flags.sound
            && !matches!(
                choice.move_id,
                Choices::HYPERSPACEFURY | Choices::HYPERSPACEHOLE
            )
            && attacker.ability != Abilities::INFILTRATOR
            && matches!(
                defending_side.get_active_immutable().ability,
                Abilities::ICEFACE | Abilities::DISGUISE
            );
        let is_immune = type_effectiveness_modifier(
            &modified_choice.move_type,
            defending_side.get_active_immutable(),
        ) == 0.0
            && !(matches!(attacker.ability, Abilities::SCRAPPY | Abilities::MINDSEYE)
                && matches!(
                    modified_choice.move_type,
                    PokemonType::NORMAL | PokemonType::FIGHTING
                ));
        let has_no_damage_to_return = match choice.move_id {
            Choices::COUNTER | Choices::MIRRORCOAT => {
                defending_side.damage_dealt.damage == 0
                    || defending_side.damage_dealt.move_category != choice.category
            }
            Choices::METALBURST | Choices::COMEUPPANCE => defending_side.damage_dealt.damage == 0,
            _ => false,
        };
        !hits_substitute
            && !is_immune
            && !has_no_damage_to_return
            && !(choice.base_power > 0.0 && modified_choice.base_power == 0.0)
            && !modified_choice.blocked
            && !(choice.flags.protect
                && [
                    PokemonVolatileStatus::PROTECT,
                    PokemonVolatileStatus::SPIKYSHIELD,
                    PokemonVolatileStatus::BANEFULBUNKER,
                    PokemonVolatileStatus::BURNINGBULWARK,
                    PokemonVolatileStatus::SILKTRAP,
                ]
                .iter()
                .any(|v| defending_side.volatile_statuses.contains(v)))
    } else {
        true
    };
    ability_before_move(
        state,
        choice,
        attacking_side,
        hits_target,
        reacting_move_fails(choice, defender_choice),
        incoming_instructions,
    );
    item_before_move(state, choice, attacking_side, incoming_instructions);
    choice_before_move(state, choice, attacking_side, incoming_instructions);

    modify_choice(state, choice, defender_choice, attacking_side);

    ability_modify_attack_being_used(state, choice, defender_choice, attacking_side);
    let blocked_by_protect = choice.flags.protect;
    let is_charging = choice.flags.charge
        && !state
            .get_side_immutable(attacking_side)
            .volatile_statuses
            .contains(&charge_choice_to_volatile(&choice.move_id));
    if !is_charging {
        ability_modify_attack_against(state, choice, defender_choice, attacking_side);
    }

    item_modify_attack_being_used(state, choice, attacking_side);
    item_modify_attack_against(state, choice, attacking_side);

    /*
        TODO: this needs to be here because from_drag is called after the substitute volatilestatus
            has already been removed
    */
    let defending_side = state.get_side_immutable(&attacking_side.get_other_side());
    if defending_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SUBSTITUTE)
        && choice.category != MoveCategory::Status
    {
        choice.flags.drag = false;
    }

    #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
    if defender_choice.move_id == Choices::BEAKBLAST
        && choice.first_move
        && choice.flags.contact
        && !choice.blocked
        && choice.category != MoveCategory::Status
    {
        choice.add_or_create_secondaries(Secondary {
            chance: 100.0,
            target: MoveTarget::User,
            effect: Effect::Status(PokemonStatus::BURN),
        });
    }

    // Update Choice for `charge` moves
    if is_charging {
        choice.remove_all_effects();
        choice.volatile_status = Some(VolatileStatus {
            target: MoveTarget::User,
            volatile_status: charge_choice_to_volatile(&choice.move_id),
        });
    }

    // modify choice if defender has protect active
    if (defending_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTECT)
        || defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SPIKYSHIELD)
        || defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::BANEFULBUNKER)
        || defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::BURNINGBULWARK)
        || defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SILKTRAP))
        && !is_charging
        && blocked_by_protect
    {
        choice.remove_effects_for_protect();
        if choice.crash.is_some() {
            choice.accuracy = 0.0;
        }

        if defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SPIKYSHIELD)
            && choice.flags.contact
            && !state.has_magic_guard(attacking_side)
        {
            choice.heal = Some(Heal {
                target: MoveTarget::User,
                amount: -0.125,
            })
        } else if defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::BANEFULBUNKER)
            && choice.flags.contact
        {
            choice.status = Some(Status {
                target: MoveTarget::User,
                status: PokemonStatus::POISON,
            })
        } else if defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::BURNINGBULWARK)
            && choice.flags.contact
        {
            choice.status = Some(Status {
                target: MoveTarget::User,
                status: PokemonStatus::BURN,
            })
        } else if defending_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SILKTRAP)
            && choice.flags.contact
        {
            choice.boost = Some(Boost {
                target: MoveTarget::User,
                boosts: StatBoosts {
                    attack: 0,
                    defense: 0,
                    special_attack: 0,
                    special_defense: 0,
                    speed: -1,
                    accuracy: 0,
                },
            })
        }
    }
}

fn generate_instructions_from_existing_status_conditions(
    state: &mut State,
    attacking_side_ref: &SideReference,
    attacker_choice: &Choice,
    incoming_instructions: &mut StateInstructions,
    final_instructions: &mut dyn BranchOutput,
) {
    let current_active_index = state.get_side_immutable(attacking_side_ref).active_index;
    let attacker_status = state
        .get_side_immutable(attacking_side_ref)
        .get_active_immutable()
        .status;
    match attacker_status {
        PokemonStatus::PARALYZE => {
            // Fully-Paralyzed Branch
            let applied_len = incoming_instructions.instruction_list.len();
            let mut fully_paralyzed_instruction = incoming_instructions.clone();
            fully_paralyzed_instruction.update_percentage(FULLY_PARALYZED_CHANCE);
            end_move_volatiles_when_aborted(
                state,
                attacking_side_ref,
                attacker_choice,
                &mut fully_paralyzed_instruction,
            );
            start_truant(
                state,
                attacking_side_ref,
                attacker_choice,
                &mut fully_paralyzed_instruction,
            );
            end_interrupted_locked_move(
                state,
                attacking_side_ref,
                &mut fully_paralyzed_instruction,
            );
            final_instructions.push_partial(state, fully_paralyzed_instruction, applied_len);

            // Non-Paralyzed Branch
            incoming_instructions.update_percentage(1.0 - FULLY_PARALYZED_CHANCE);
        }
        PokemonStatus::FREEZE => {
            let applied_len = incoming_instructions.instruction_list.len();
            let mut still_frozen_instruction = incoming_instructions.clone();
            still_frozen_instruction.update_percentage(1.0 - THAW_CHANCE);
            end_move_volatiles_when_aborted(
                state,
                attacking_side_ref,
                attacker_choice,
                &mut still_frozen_instruction,
            );
            final_instructions.push_partial(state, still_frozen_instruction, applied_len);

            incoming_instructions.update_percentage(THAW_CHANCE);
            state.get_side(attacking_side_ref).get_active().status = PokemonStatus::NONE;
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: attacking_side_ref.clone(),
                    pokemon_index: current_active_index,
                    old_status: PokemonStatus::FREEZE,
                    new_status: PokemonStatus::NONE,
                }));
        }
        PokemonStatus::SLEEP => {
            let attacker = state
                .get_side_immutable(attacking_side_ref)
                .get_active_immutable();
            let attacker_rest_turns = attacker.rest_turns;
            let has_early_bird = attacker.ability == Abilities::EARLYBIRD;
            match attacker_rest_turns {
                // Pokemon is not asleep because of Rest.
                0 => {
                    let current_sleep_turns = state
                        .get_side_immutable(attacking_side_ref)
                        .get_active_immutable()
                        .sleep_turns;
                    let chance_to_wake = chance_to_wake_up(current_sleep_turns, has_early_bird);
                    if chance_to_wake == 1.0 {
                        let attacker_active = state.get_side(attacking_side_ref).get_active();
                        attacker_active.status = PokemonStatus::NONE;
                        attacker_active.sleep_turns = 0;
                        incoming_instructions
                            .instruction_list
                            .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                                side_ref: *attacking_side_ref,
                                pokemon_index: current_active_index,
                                old_status: PokemonStatus::SLEEP,
                                new_status: PokemonStatus::NONE,
                            }));
                        incoming_instructions
                            .instruction_list
                            .push(Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                side_ref: *attacking_side_ref,
                                pokemon_index: current_active_index,
                                new_turns: 0,
                                previous_turns: current_sleep_turns,
                            }));
                    } else if chance_to_wake == 0.0 {
                        if attacker_choice.move_id == Choices::SLEEPTALK {
                            // if we are using sleeptalk we want to continue using this move
                            incoming_instructions.instruction_list.push(
                                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                    side_ref: *attacking_side_ref,
                                    pokemon_index: current_active_index,
                                    new_turns: current_sleep_turns + 1,
                                    previous_turns: current_sleep_turns,
                                }),
                            );
                        } else {
                            let applied_len = incoming_instructions.instruction_list.len();
                            let mut still_asleep_instruction = incoming_instructions.clone();
                            still_asleep_instruction.update_percentage(1.0);
                            still_asleep_instruction.instruction_list.push(
                                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                    side_ref: *attacking_side_ref,
                                    pokemon_index: current_active_index,
                                    new_turns: current_sleep_turns + 1,
                                    previous_turns: current_sleep_turns,
                                }),
                            );
                            end_move_volatiles_when_aborted(
                                state,
                                attacking_side_ref,
                                attacker_choice,
                                &mut still_asleep_instruction,
                            );
                            final_instructions.push_partial(
                                state,
                                still_asleep_instruction,
                                applied_len,
                            );
                            incoming_instructions.update_percentage(0.0);
                        }
                    } else {
                        // This code deals with the situation where there is a chance to wake up
                        // as well as a chance to stay asleep.
                        // This logic will branch the state and one branch will represent where
                        // nothing happens and the other will represent where something happens
                        // Normally "nothing happens" means you stay asleep and "something happens"
                        // means you wake up. If the move is sleeptalk these are reversed.
                        let applied_len = incoming_instructions.instruction_list.len();
                        let do_nothing_percentage;
                        let mut do_nothing_instructions = incoming_instructions.clone();
                        if attacker_choice.move_id == Choices::SLEEPTALK {
                            do_nothing_percentage = chance_to_wake;
                            let sleep_talk_pp = state
                                .get_side_immutable(attacking_side_ref)
                                .get_active_immutable()
                                .moves[&attacker_choice.move_index]
                                .pp;
                            if sleep_talk_pp < 10 {
                                do_nothing_instructions.instruction_list.push(
                                    Instruction::DecrementPP(DecrementPPInstruction {
                                        side_ref: *attacking_side_ref,
                                        move_index: attacker_choice.move_index,
                                        amount: 1,
                                    }),
                                );
                            }
                            do_nothing_instructions.instruction_list.push(
                                Instruction::ChangeStatus(ChangeStatusInstruction {
                                    side_ref: *attacking_side_ref,
                                    pokemon_index: current_active_index,
                                    old_status: PokemonStatus::SLEEP,
                                    new_status: PokemonStatus::NONE,
                                }),
                            );
                            do_nothing_instructions.instruction_list.push(
                                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                    side_ref: *attacking_side_ref,
                                    pokemon_index: current_active_index,
                                    new_turns: 0,
                                    previous_turns: current_sleep_turns,
                                }),
                            );
                        } else {
                            do_nothing_percentage = 1.0 - chance_to_wake;
                            do_nothing_instructions.instruction_list.push(
                                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                    side_ref: *attacking_side_ref,
                                    pokemon_index: current_active_index,
                                    new_turns: current_sleep_turns + 1,
                                    previous_turns: current_sleep_turns,
                                }),
                            );
                        }
                        if attacker_choice.move_id != Choices::SLEEPTALK {
                            end_move_volatiles_when_aborted(
                                state,
                                attacking_side_ref,
                                attacker_choice,
                                &mut do_nothing_instructions,
                            );
                        }
                        do_nothing_instructions.update_percentage(do_nothing_percentage);
                        final_instructions.push_partial(
                            state,
                            do_nothing_instructions,
                            applied_len,
                        );

                        let attacker_active = state.get_side(attacking_side_ref).get_active();
                        if attacker_choice.move_id == Choices::SLEEPTALK {
                            incoming_instructions.instruction_list.push(
                                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                    side_ref: *attacking_side_ref,
                                    pokemon_index: current_active_index,
                                    new_turns: current_sleep_turns + 1,
                                    previous_turns: current_sleep_turns,
                                }),
                            );
                            attacker_active.sleep_turns += 1;
                        } else {
                            incoming_instructions
                                .instruction_list
                                .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                                    side_ref: *attacking_side_ref,
                                    pokemon_index: current_active_index,
                                    old_status: PokemonStatus::SLEEP,
                                    new_status: PokemonStatus::NONE,
                                }));
                            incoming_instructions.instruction_list.push(
                                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                                    side_ref: *attacking_side_ref,
                                    pokemon_index: current_active_index,
                                    new_turns: 0,
                                    previous_turns: current_sleep_turns,
                                }),
                            );
                            attacker_active.status = PokemonStatus::NONE;
                            attacker_active.sleep_turns = 0;
                        }
                        incoming_instructions.update_percentage(1.0 - do_nothing_percentage);
                    }
                }
                // Pokemon is asleep because of Rest, and will wake up this turn
                1 | 2 if attacker_rest_turns == 1 || has_early_bird => {
                    let attacker_active = state.get_side(attacking_side_ref).get_active();
                    attacker_active.status = PokemonStatus::NONE;
                    attacker_active.rest_turns = 0;
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                            side_ref: *attacking_side_ref,
                            pokemon_index: current_active_index,
                            old_status: PokemonStatus::SLEEP,
                            new_status: PokemonStatus::NONE,
                        }));
                    for _ in 0..attacker_rest_turns {
                        incoming_instructions.instruction_list.push(
                            Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                                side_ref: *attacking_side_ref,
                            }),
                        );
                    }
                }
                // Pokemon is asleep because of Rest, and will stay asleep this turn
                2 | 3 => {
                    state.get_side(attacking_side_ref).get_active().rest_turns -= 1;
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::DecrementRestTurns(
                            DecrementRestTurnsInstruction {
                                side_ref: *attacking_side_ref,
                            },
                        ));
                }
                _ => panic!("Invalid rest_turns value: {}", attacker_rest_turns),
            }
        }
        _ => {}
    }

    let attacking_side = state.get_side(attacking_side_ref);
    if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CONFUSION)
    {
        attacking_side.volatile_status_durations.confusion += 1;
        incoming_instructions
            .instruction_list
            .push(Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref: *attacking_side_ref,
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                    amount: 1,
                },
            ));

        let applied_len = incoming_instructions.instruction_list.len();
        let mut hit_yourself_instruction = incoming_instructions.clone();
        hit_yourself_instruction.update_percentage(HIT_SELF_IN_CONFUSION_CHANCE);

        let attacking_stat = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
        let defending_stat = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Defense);

        let attacker_active = attacking_side.get_active();
        let mut damage_dealt = 2.0 * attacker_active.level as f32;
        damage_dealt = damage_dealt.floor() / 5.0;
        damage_dealt = damage_dealt.floor() + 2.0;
        damage_dealt = damage_dealt.floor() * 40.0; // 40 is the base power of confusion damage
        damage_dealt = damage_dealt * attacking_stat as f32 / defending_stat as f32;
        damage_dealt = damage_dealt.floor() / 50.0;
        damage_dealt = damage_dealt.floor() + 2.0;
        if attacker_active.status == PokemonStatus::BURN {
            damage_dealt /= 2.0;
        }

        #[cfg(feature = "fuzz")]
        let damage_dealt = fuzz_hooks::confusion_damage(*attacking_side_ref, damage_dealt as i16);

        let damage_dealt = cmp::min(damage_dealt as i16, attacker_active.hp);
        let knocks_itself_out = damage_dealt == attacker_active.hp;
        let damage_instruction = Instruction::Damage(DamageInstruction {
            side_ref: *attacking_side_ref,
            damage_amount: damage_dealt,
        });
        hit_yourself_instruction
            .instruction_list
            .push(damage_instruction);
        end_move_volatiles_when_aborted(
            state,
            attacking_side_ref,
            attacker_choice,
            &mut hit_yourself_instruction,
        );
        start_truant(
            state,
            attacking_side_ref,
            attacker_choice,
            &mut hit_yourself_instruction,
        );
        end_interrupted_locked_move(state, attacking_side_ref, &mut hit_yourself_instruction);
        if knocks_itself_out {
            let boost_start = hit_yourself_instruction.instruction_list.len();
            soulheart_after_indirect_faint(
                state,
                attacking_side_ref,
                &mut hit_yourself_instruction,
            );
            for instruction in hit_yourself_instruction.instruction_list[boost_start..]
                .iter()
                .rev()
            {
                state.reverse_one_instruction(instruction);
            }
        }

        final_instructions.push_partial(state, hit_yourself_instruction, applied_len);

        incoming_instructions.update_percentage(1.0 - HIT_SELF_IN_CONFUSION_CHANCE);
    }
}

fn generate_instructions_from_consecutive_protect(
    state: &mut State,
    attacking_side_ref: &SideReference,
    attacker_choice: &Choice,
    incoming_instructions: &mut StateInstructions,
    final_instructions: &mut dyn BranchOutput,
) {
    let attacking_side = state.get_side_immutable(attacking_side_ref);
    if attacking_side.side_conditions.protect > 0 {
        if let Some(vs) = &attacker_choice.volatile_status {
            if PROTECT_VOLATILES.contains(&vs.volatile_status) {
                let protect_success_chance =
                    CONSECUTIVE_PROTECT_CHANCE.powi(attacking_side.side_conditions.protect as i32);
                let applied_len = incoming_instructions.instruction_list.len();
                let mut protect_fail_instruction = incoming_instructions.clone();
                protect_fail_instruction.update_percentage(1.0 - protect_success_chance);
                final_instructions.push_partial(state, protect_fail_instruction, applied_len);
                incoming_instructions.update_percentage(protect_success_chance);
            }
        }
    }
}

struct MoveEntryConditions {
    damage_dealt: DamageDealt,
    must_recharge: bool,
    truant: bool,
}

impl MoveEntryConditions {
    fn from_state(state: &State, attacking_side: &SideReference) -> Self {
        let side = state.get_side_immutable(attacking_side);
        let opponent = state.get_side_immutable(&attacking_side.get_other_side());
        let opponent_is_alive = opponent.get_active_immutable().hp > 0;
        Self {
            damage_dealt: side.damage_dealt.clone(),
            must_recharge: side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::MUSTRECHARGE)
                && opponent_is_alive
                && !opponent.force_switch,
            truant: side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TRUANT)
                && opponent_is_alive,
        }
    }
}

pub fn generate_instructions_from_move(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: SideReference,
    incoming_instructions: StateInstructions,
    final_instructions: &mut dyn BranchOutput,
    branch_on_damage: bool,
) {
    let entry_conditions = MoveEntryConditions::from_state(state, &attacking_side);
    generate_instructions_from_move_with_applied_prefix(
        state,
        &entry_conditions,
        choice,
        defender_choice,
        attacking_side,
        incoming_instructions,
        0,
        final_instructions,
        branch_on_damage,
    );
}

fn generate_instructions_from_move_with_applied_prefix(
    state: &mut State,
    entry_conditions: &MoveEntryConditions,
    choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side: SideReference,
    mut incoming_instructions: StateInstructions,
    applied_len: usize,
    final_instructions: &mut dyn BranchOutput,
    branch_on_damage: bool,
) {
    if choice.category == MoveCategory::Switch {
        final_instructions.push_partial_and_unwind(state, incoming_instructions, applied_len);
        return;
    }

    if state.use_damage_dealt {
        reset_damage_dealt(
            &entry_conditions.damage_dealt,
            &attacking_side,
            &mut incoming_instructions,
        );
    }

    if choice.move_id == Choices::NONE {
        if entry_conditions.must_recharge {
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: attacking_side,
                        volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
                    },
                ));
        }
        final_instructions.push_partial_and_unwind(state, incoming_instructions, applied_len);
        return;
    }

    if entry_conditions.truant {
        for instruction in incoming_instructions.instruction_list[applied_len..].iter() {
            state.apply_one_instruction(instruction);
        }
        if !choice.first_move
            && state
                .get_side(&attacking_side.get_other_side())
                .force_switch
        {
            state
                .get_side(&attacking_side)
                .switch_out_move_second_saved_move = choice.move_id;
            final_instructions.push_and_unwind(state, incoming_instructions);
            return;
        }
        if matches!(
            state
                .get_side_immutable(&attacking_side)
                .get_active_immutable()
                .status,
            PokemonStatus::SLEEP | PokemonStatus::FREEZE
        ) {
            generate_instructions_from_existing_status_conditions(
                state,
                &attacking_side,
                choice,
                &mut incoming_instructions,
                final_instructions,
            );
            if incoming_instructions.percentage == 0.0 {
                state.reverse_instructions(&incoming_instructions.instruction_list);
                return;
            }
        }
        let instruction = Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
            side_ref: attacking_side,
            volatile_status: PokemonVolatileStatus::TRUANT,
        });
        state.apply_one_instruction(&instruction);
        incoming_instructions.instruction_list.push(instruction);
        final_instructions.push_and_unwind(state, incoming_instructions);
        return;
    }

    if !choice.first_move
        && (defender_choice.flags.drag || defender_choice.move_id == Choices::SLEEPTALK)
        && incoming_instructions
            .instruction_list
            .iter()
            .any(|i| matches!(i, Instruction::Switch(s) if s.side_ref == attacking_side))
    {
        final_instructions.push_partial_and_unwind(state, incoming_instructions, applied_len);
        return;
    }

    for instruction in incoming_instructions.instruction_list[applied_len..].iter() {
        state.apply_one_instruction(instruction);
    }

    if !choice.first_move && state.get_side_immutable(&attacking_side).force_switch {
        final_instructions.push_and_unwind(state, incoming_instructions);
        return;
    }

    if !choice.first_move
        && state
            .get_side(&attacking_side.get_other_side())
            .force_switch
    {
        state
            .get_side(&attacking_side)
            .switch_out_move_second_saved_move = choice.move_id;
        final_instructions.push_and_unwind(state, incoming_instructions);
        return;
    }

    let snap_out_chance = chance_to_snap_out_of_confusion(state, &attacking_side, choice);
    if snap_out_chance > 0.0 {
        let mut snapped_out = incoming_instructions.clone();
        snapped_out.update_percentage(snap_out_chance);
        let confusion_instructions = [
            Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
                side_ref: attacking_side,
                volatile_status: PokemonVolatileStatus::CONFUSION,
                amount: -1
                    * state
                        .get_side_immutable(&attacking_side)
                        .volatile_status_durations
                        .confusion,
            }),
            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: attacking_side,
                volatile_status: PokemonVolatileStatus::CONFUSION,
            }),
        ];
        for instruction in confusion_instructions {
            state.apply_one_instruction(&instruction);
            snapped_out.instruction_list.push(instruction);
        }
        let snapped_out_len = snapped_out.instruction_list.len();
        generate_instructions_from_move_with_applied_prefix(
            state,
            &MoveEntryConditions::from_state(state, &attacking_side),
            &mut choice.clone(),
            defender_choice,
            attacking_side,
            snapped_out,
            snapped_out_len,
            final_instructions,
            branch_on_damage,
        );
        if snap_out_chance >= 1.0 {
            return;
        }
        incoming_instructions.update_percentage(1.0 - snap_out_chance);
        state.apply_instructions(&incoming_instructions.instruction_list);
    }

    let side = state.get_side(&attacking_side);
    if side
        .volatile_statuses
        .remove_with_check(&PokemonVolatileStatus::GLAIVERUSH)
    {
        incoming_instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: attacking_side,
                    volatile_status: PokemonVolatileStatus::GLAIVERUSH,
                },
            ));
    }
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::ENCORE)
    {
        match side.last_used_move {
            LastUsedMove::Move(last_used_move) => {
                if choice.move_index != last_used_move {
                    let first_move = choice.first_move;
                    let priority = choice.priority;
                    let ignores_prankster = choice.category != MoveCategory::Status;
                    *choice = MOVES
                        .get(&side.get_active_immutable().moves[&last_used_move].id)
                        .unwrap()
                        .clone();
                    choice.first_move = first_move;
                    choice.priority = priority;
                    choice.ignores_prankster = ignores_prankster;
                    choice.move_index = last_used_move;
                }
            }
            _ => panic!("Encore should not be active when last used move is not a move"),
        }

        #[cfg(feature = "gen4")]
        {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: attacking_side,
                        volatile_status: PokemonVolatileStatus::ENCORE,
                        amount: 1,
                    },
                ));
            side.volatile_status_durations.encore += 1;
        }
    }

    if state
        .get_side_immutable(&attacking_side)
        .get_active_immutable()
        .hp
        == 0
    {
        final_instructions.push_and_unwind(state, incoming_instructions);
        return;
    }

    let mut continues_move = state
        .get_side_immutable(&attacking_side)
        .volatile_statuses
        .contains(&PokemonVolatileStatus::LOCKEDMOVE);

    // If the move is a charge move, remove the volatile status if damage was done
    if choice.flags.charge {
        let side = state.get_side(&attacking_side);
        let volatile_status = charge_choice_to_volatile(&choice.move_id);
        if side.volatile_statuses.contains(&volatile_status) {
            choice.flags.charge = false;
            continues_move = true;
            let instruction = Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                side_ref: attacking_side,
                volatile_status: volatile_status,
            });
            incoming_instructions.instruction_list.push(instruction);
            side.volatile_statuses.remove(&volatile_status);
        }
    }

    choice_before_status_checks(state, choice, &attacking_side, &mut incoming_instructions);

    if state.use_last_used_move {
        set_last_used_move_as_move(
            state.get_side(&attacking_side),
            choice.move_index,
            attacking_side,
            &mut incoming_instructions,
        );
    }

    if cannot_use_move(state, &choice, &attacking_side) {
        if matches!(
            state
                .get_side_immutable(&attacking_side)
                .get_active_immutable()
                .status,
            PokemonStatus::SLEEP | PokemonStatus::FREEZE
        ) && !choice.sleep_talk_move
            && !(state
                .get_side_immutable(&attacking_side)
                .get_active_immutable()
                .status
                == PokemonStatus::FREEZE
                && CHOICE_THAWS_USER.contains(&choice.move_id))
        {
            generate_instructions_from_existing_status_conditions(
                state,
                &attacking_side,
                &choice,
                &mut incoming_instructions,
                final_instructions,
            );
            if incoming_instructions.percentage == 0.0 {
                state.reverse_instructions(&incoming_instructions.instruction_list);
                return;
            }
        }
        let applied_len = incoming_instructions.instruction_list.len();
        end_move_volatiles_when_aborted(state, &attacking_side, choice, &mut incoming_instructions);
        start_truant(state, &attacking_side, choice, &mut incoming_instructions);
        end_interrupted_locked_move(state, &attacking_side, &mut incoming_instructions);
        for instruction in incoming_instructions.instruction_list[applied_len..].iter() {
            state.apply_one_instruction(instruction);
        }
        final_instructions.push_and_unwind(state, incoming_instructions);
        return;
    }

    if !choice.sleep_talk_move {
        generate_instructions_from_existing_status_conditions(
            state,
            &attacking_side,
            &choice,
            &mut incoming_instructions,
            final_instructions,
        );
    }
    // most of the time pp decrement doesn't matter and just adds another instruction
    // so we only decrement pp if the move is at 10 or less pp since that is when it starts
    // to matter
    let (attacker_side, defender_side) = state.get_both_sides(&attacking_side);
    let active = attacker_side.get_active();
    let kept_asleep = active.status == PokemonStatus::SLEEP && choice.move_id != Choices::SLEEPTALK;
    let lost_focus = !cfg!(feature = "gen4")
        && choice.move_id == Choices::FOCUSPUNCH
        && focus_was_lost(defender_side);
    if active.moves[&choice.move_index].pp < 10
        && !kept_asleep
        && !lost_focus
        && !continues_move
        && !choice.sleep_talk_move
        && incoming_instructions.percentage > 0.0
    {
        let pp_decrement_amount = if defender_side.get_active_immutable().ability
            == Abilities::PRESSURE
            && defender_side.get_active_immutable().hp > 0
            && is_affected_by_pressure(choice, active)
        {
            2
        } else {
            1
        };
        incoming_instructions
            .instruction_list
            .push(Instruction::DecrementPP(DecrementPPInstruction {
                side_ref: attacking_side,
                move_index: choice.move_index,
                amount: pp_decrement_amount,
            }));
        active.moves[&choice.move_index].pp -= pp_decrement_amount;
    }

    if !kept_asleep
        && !lost_focus
        && !choice.sleep_talk_move
        && incoming_instructions.percentage > 0.0
    {
        lock_moves_from_choice_item_or_ability(
            state,
            &attacking_side,
            choice,
            &mut incoming_instructions,
        );
    }

    // If the opponent has 0 hp, you can't use a non-status move
    if (choice.category != MoveCategory::Status
        || (choice.flags.protect
            && choice.target == MoveTarget::Opponent
            && choice.side_condition.is_none()))
        && incoming_instructions.percentage > 0.0
        && state
            .get_side_immutable(&attacking_side.get_other_side())
            .get_active_immutable()
            .hp
            == 0
        && choice.move_id != Choices::FUTURESIGHT
        && !starts_charging(state, choice, &attacking_side)
    {
        #[cfg(not(feature = "gen4"))]
        explode_without_target(state, choice, &attacking_side, &mut incoming_instructions);
        let applied_len = incoming_instructions.instruction_list.len();
        end_move_volatiles_when_aborted(state, &attacking_side, choice, &mut incoming_instructions);
        start_truant(state, &attacking_side, choice, &mut incoming_instructions);
        end_interrupted_locked_move(state, &attacking_side, &mut incoming_instructions);
        for instruction in incoming_instructions.instruction_list[applied_len..].iter() {
            state.apply_one_instruction(instruction);
        }
        final_instructions.push_and_unwind(state, incoming_instructions);
        return;
    }

    if !choice.sleep_talk_move {
        generate_instructions_from_consecutive_protect(
            state,
            &attacking_side,
            &choice,
            &mut incoming_instructions,
            final_instructions,
        );
    }

    let attacker = state
        .get_side_immutable(&attacking_side)
        .get_active_immutable();
    if choice.move_id == Choices::SLEEPTALK && attacker.status == PokemonStatus::SLEEP {
        let new_choices = attacker.get_sleep_talk_choices();
        let opponent = state
            .get_side_immutable(&attacking_side.get_other_side())
            .get_active_immutable();
        let opponent_has_pressure = opponent.ability == Abilities::PRESSURE && opponent.hp > 0;
        state.reverse_instructions(&incoming_instructions.instruction_list);
        let num_choices = new_choices.len() as f32;
        for mut new_choice in new_choices {
            new_choice.sleep_talk_move = true;
            new_choice.first_move = choice.first_move;
            let mut sleep_talk_instructions = incoming_instructions.clone();
            let sleep_talk_pp = state
                .get_side_immutable(&attacking_side)
                .get_active_immutable()
                .moves[&choice.move_index]
                .pp;
            if sleep_talk_pp > 1
                && sleep_talk_pp < 10
                && opponent_has_pressure
                && is_affected_by_pressure(
                    &new_choice,
                    state
                        .get_side_immutable(&attacking_side)
                        .get_active_immutable(),
                )
            {
                sleep_talk_instructions
                    .instruction_list
                    .push(Instruction::DecrementPP(DecrementPPInstruction {
                        side_ref: attacking_side,
                        move_index: choice.move_index,
                        amount: 1,
                    }));
            }
            sleep_talk_instructions.update_percentage(1.0 / num_choices);
            generate_instructions_from_move(
                state,
                &mut new_choice,
                defender_choice,
                attacking_side,
                sleep_talk_instructions,
                final_instructions,
                false,
            );
        }
        return;
    } else if attacker.status == PokemonStatus::SLEEP && !choice.sleep_talk_move {
        if incoming_instructions.percentage > 0.0 {
            final_instructions.push_and_unwind(state, incoming_instructions);
        } else {
            state.reverse_instructions(&incoming_instructions.instruction_list);
        }
        return;
    }

    before_move(
        state,
        choice,
        defender_choice,
        &attacking_side,
        &mut incoming_instructions,
    );
    if incoming_instructions.percentage == 0.0 {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        return;
    }

    if move_has_no_effect(state, &choice, &attacking_side) {
        #[cfg(any(feature = "gen9", feature = "champions"))]
        use_up_charge(state, choice, &attacking_side, &mut incoming_instructions);
        if let Some(crash_fraction) = choice.crash {
            if !state.has_magic_guard(&attacking_side) {
                take_crash_damage(
                    state,
                    crash_fraction,
                    &attacking_side,
                    &mut incoming_instructions,
                );
            }
        }
        final_instructions.push_and_unwind(state, incoming_instructions);
        return;
    }
    if !choice.blocked {
        choice_special_effect(state, choice, &attacking_side, &mut incoming_instructions);
        #[cfg(any(feature = "gen9", feature = "champions"))]
        if matches!(
            incoming_instructions.instruction_list.last(),
            Some(Instruction::ChangeWeather(_) | Instruction::ChangeTerrain(_))
        ) {
            let last_instruction = incoming_instructions.instruction_list.len() - 1;
            end_field_abilities_after_change(state, last_instruction, &mut incoming_instructions);
            protosynthesis_and_quarkdrive_after_field_change(state, &mut incoming_instructions);
        }
    }
    let (attacker_side, defender_side) = state.get_both_sides_immutable(&attacking_side);
    let attacker = attacker_side.get_active_immutable();
    let defender = defender_side.get_active_immutable();
    let fixed_damage = if choice.blocked {
        None
    } else {
        choice.move_id.fixed_damage(attacker, defender)
    };
    let broke_disguise = disguise_was_broken(
        defender,
        &attacking_side.get_other_side(),
        &incoming_instructions,
    );
    let damage = if broke_disguise {
        None
    } else if let Some(fixed_damage) = fixed_damage {
        if type_effectiveness_modifier(&choice.move_type, defender) == 0.0 {
            Some((0, 0))
        } else {
            Some((fixed_damage, fixed_damage))
        }
    } else {
        calculate_damage(state, &attacking_side, &choice, DamageRolls::Max)
    };
    #[cfg(any(feature = "gen9", feature = "champions"))]
    use_up_charge(state, choice, &attacking_side, &mut incoming_instructions);
    check_move_hit_or_miss(
        state,
        &choice,
        &attacking_side,
        damage,
        &mut incoming_instructions,
        final_instructions,
    );

    if incoming_instructions.percentage == 0.0 {
        state.reverse_instructions(&incoming_instructions.instruction_list);
        return;
    }

    // start multi-hit
    let hit_count;
    match choice.multi_hit() {
        #[cfg(not(feature = "gen4"))]
        _ if choice.move_id == Choices::BEATUP => {
            hit_count = beatup_hit_count(state.get_side_immutable(&attacking_side));
        }
        MultiHitMove::None => {
            hit_count = 1;
        }
        MultiHitMove::DoubleHit => {
            hit_count = 2;
        }
        MultiHitMove::TripleHit => {
            hit_count = 3;
        }
        MultiHitMove::TwoToFiveHits => {
            hit_count =
                if state.get_side(&attacking_side).get_active().ability == Abilities::SKILLLINK {
                    5
                } else if state.get_side(&attacking_side).get_active().item == Items::LOADEDDICE {
                    4
                } else {
                    3 // too lazy to implement branching here. Average is 3.2 so this is a fine approximation
                };
        }
        MultiHitMove::PopulationBomb => {
            // population bomb checks accuracy each time but lets approximate
            hit_count = if state.get_side(&attacking_side).get_active().item == Items::WIDELENS {
                9
            } else {
                6
            };
        }
        MultiHitMove::TripleAxel => {
            // triple axel checks accuracy each time but until multi-accuracy is implemented this
            // is the best we can do
            hit_count = 3
        }
    }

    let (attacker_side, defender_side) = state.get_both_sides(&attacking_side);
    let attacker_item = attacker_side.get_active_immutable().item;
    let defender_active = defender_side.get_active();
    let mut does_damage = false;
    let (mut branch_damage, mut regular_damage) = (0, 0);
    let mut branch_instructions: Option<StateInstructions> = None;
    if let Some((max_damage_dealt, max_crit_damage)) = damage {
        does_damage = true;
        let avg_damage_dealt = (max_damage_dealt as f32 * 0.925) as i16;
        let min_damage_dealt = (max_damage_dealt as f32 * 0.85) as i16;
        if fixed_damage.is_some() {
            regular_damage = max_damage_dealt;
        } else if branch_on_damage
            && max_damage_dealt >= defender_active.hp
            && min_damage_dealt < defender_active.hp
        {
            let (average_non_kill_damage, num_kill_rolls) =
                compare_health_with_damage_multiples(max_damage_dealt, defender_active.hp);

            let crit_rate = if defender_active.ability == Abilities::BATTLEARMOR
                || defender_active.ability == Abilities::SHELLARMOR
            {
                0.0
            } else if choice.move_id.guaranteed_crit() {
                1.0
            } else {
                crit_chance(choice, attacker_item)
            };

            // the chance of a branch is the chance of the roll killing + the chance of a crit
            let branch_chance = ((1.0 - crit_rate) * (num_kill_rolls as f32 / 16.0)) + crit_rate;

            let mut branch_ins = incoming_instructions.clone();
            branch_ins.update_percentage(branch_chance);
            branch_instructions = Some(branch_ins);
            branch_damage = defender_active.hp;

            incoming_instructions.update_percentage(1.0 - branch_chance);
            regular_damage = average_non_kill_damage;
        } else if branch_on_damage && max_damage_dealt < defender_active.hp {
            let crit_rate = if defender_active.ability == Abilities::BATTLEARMOR
                || defender_active.ability == Abilities::SHELLARMOR
            {
                0.0
            } else if choice.move_id.guaranteed_crit() {
                1.0
            } else {
                crit_chance(choice, attacker_item)
            };
            let mut branch_ins = incoming_instructions.clone();
            branch_ins.update_percentage(crit_rate);
            branch_instructions = Some(branch_ins);
            branch_damage = (max_crit_damage as f32 * 0.925) as i16;
            incoming_instructions.update_percentage(1.0 - crit_rate);
            regular_damage = (max_damage_dealt as f32 * 0.925) as i16;
        } else if choice.move_id.guaranteed_crit()
            && defender_active.ability != Abilities::BATTLEARMOR
            && defender_active.ability != Abilities::SHELLARMOR
        {
            regular_damage = (max_crit_damage as f32 * 0.925) as i16;
        } else {
            regular_damage = avg_damage_dealt;
        }
    }

    #[cfg(feature = "fuzz")]
    let hit_count = match damage {
        Some(calculated) if fixed_damage.is_none() => {
            let effectiveness = move_type_effectiveness(
                choice,
                state.get_side_immutable(&attacking_side.get_other_side()),
            );
            fuzz_hooks::hit_count(attacking_side, choice.move_id, calculated, effectiveness)
                .unwrap_or(hit_count)
        }
        _ => hit_count,
    };

    // both branches share the instructions generated so far, so these stay applied between them
    let branch_instructions = branch_instructions.filter(|i| i.percentage != 0.0);
    let keep_len = match branch_instructions {
        Some(_) => incoming_instructions.instruction_list.len(),
        None => 0,
    };

    if incoming_instructions.percentage != 0.0 {
        run_move(
            state,
            attacking_side,
            incoming_instructions,
            keep_len,
            hit_count,
            does_damage,
            regular_damage,
            choice,
            defender_choice,
            final_instructions,
        );
    } else {
        unwind_to(state, &incoming_instructions, keep_len);
    }

    // A branch representing either a roll that kills the opponent or a crit
    if let Some(branch_ins) = branch_instructions {
        run_move(
            state,
            attacking_side,
            branch_ins,
            0,
            hit_count,
            does_damage,
            branch_damage,
            choice,
            defender_choice,
            final_instructions,
        );
    }

    final_instructions.combine_duplicates();
    return;
}

fn unwind_to(state: &mut State, instructions: &StateInstructions, keep_len: usize) {
    for instruction in instructions.instruction_list[keep_len..].iter().rev() {
        state.reverse_one_instruction(instruction);
    }
}

pub trait BranchOutput {
    fn push_and_unwind(&mut self, state: &mut State, instructions: StateInstructions) {
        self.push_and_unwind_to(state, instructions, 0);
    }
    fn push_and_unwind_to(
        &mut self,
        state: &mut State,
        instructions: StateInstructions,
        keep_len: usize,
    );
    fn push_partial(
        &mut self,
        state: &mut State,
        instructions: StateInstructions,
        applied_len: usize,
    );
    fn push_partial_and_unwind(
        &mut self,
        state: &mut State,
        instructions: StateInstructions,
        applied_len: usize,
    );
    fn combine_duplicates(&mut self);
}

impl BranchOutput for Vec<StateInstructions> {
    fn push_and_unwind_to(
        &mut self,
        state: &mut State,
        instructions: StateInstructions,
        keep_len: usize,
    ) {
        unwind_to(state, &instructions, keep_len);
        self.push(instructions);
    }

    fn push_partial(
        &mut self,
        _state: &mut State,
        instructions: StateInstructions,
        _applied_len: usize,
    ) {
        self.push(instructions);
    }

    fn push_partial_and_unwind(
        &mut self,
        state: &mut State,
        instructions: StateInstructions,
        applied_len: usize,
    ) {
        for instruction in instructions.instruction_list[..applied_len].iter().rev() {
            state.reverse_one_instruction(instruction);
        }
        self.push(instructions);
    }

    fn combine_duplicates(&mut self) {
        combine_duplicate_instructions(self);
    }
}

const INLINE_BRANCH_LENS: usize = 16;

struct BranchLens {
    inline: [u16; INLINE_BRANCH_LENS],
    spilled: Vec<u16>,
    len: usize,
}

impl BranchLens {
    fn new() -> Self {
        Self {
            inline: [0; INLINE_BRANCH_LENS],
            spilled: Vec::new(),
            len: 0,
        }
    }
    fn push(&mut self, value: usize) {
        if self.len < INLINE_BRANCH_LENS {
            self.inline[self.len] = value as u16;
        } else {
            self.spilled.push(value as u16);
        }
        self.len += 1;
    }
    fn get(&self, index: usize) -> usize {
        if index < INLINE_BRANCH_LENS {
            self.inline[index] as usize
        } else {
            self.spilled[index - INLINE_BRANCH_LENS] as usize
        }
    }
    fn remove(&mut self, index: usize) {
        if index >= INLINE_BRANCH_LENS {
            self.spilled.remove(index - INLINE_BRANCH_LENS);
        } else {
            self.inline.copy_within(index + 1.., index);
            if !self.spilled.is_empty() {
                self.inline[INLINE_BRANCH_LENS - 1] = self.spilled.remove(0);
            }
        }
        self.len -= 1;
    }
}

struct EndOfTurnOutput<'a> {
    out: &'a mut Vec<StateInstructions>,
    unfinished_lens: BranchLens,
    first_move_side_ref: SideReference,
    skip_end_of_turn: bool,
    switched_in: [bool; 2],
    neutralizing_gas_holder: Option<SideReference>,
}

impl EndOfTurnOutput<'_> {
    fn finish(&self, state: &mut State, instructions: &mut StateInstructions) {
        after_move_finish_applied(state, instructions);
        restart_ability_if_neutralizing_gas_ended(
            state,
            self.neutralizing_gas_holder,
            instructions,
        );
        if !(self.skip_end_of_turn || state.side_one.force_switch || state.side_two.force_switch) {
            let mut switched_in = self.switched_in;
            for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
                if matches!(
                    state
                        .get_side_immutable(&side_ref)
                        .get_active_immutable()
                        .ability,
                    Abilities::SLOWSTART | Abilities::SPEEDBOOST
                ) {
                    switched_in[side_ref as usize] |= instructions.instruction_list.iter().any(
                        |i| matches!(i, Instruction::Switch(switch) if switch.side_ref == side_ref),
                    );
                }
            }
            let sides = [SideReference::SideOne, SideReference::SideTwo];
            let gas_holder = neutralizing_gas_holder(state);
            let was_alive =
                sides.map(|s| state.get_side_immutable(&s).get_active_immutable().hp > 0);
            add_end_of_turn_instructions(
                state,
                instructions,
                &self.first_move_side_ref,
                switched_in,
            );
            for side_ref in sides {
                if was_alive[side_ref as usize]
                    && state
                        .get_side_immutable(&side_ref)
                        .get_active_immutable()
                        .hp
                        <= 0
                {
                    soulheart_after_indirect_faint(state, &side_ref, instructions);
                }
            }
            restart_ability_if_neutralizing_gas_ended(state, gas_holder, instructions);
            activate_unburden(state, SideReference::SideOne, instructions);
            activate_unburden(state, SideReference::SideTwo, instructions);
        }
    }
}

impl BranchOutput for EndOfTurnOutput<'_> {
    fn push_and_unwind_to(
        &mut self,
        state: &mut State,
        mut instructions: StateInstructions,
        keep_len: usize,
    ) {
        self.unfinished_lens
            .push(instructions.instruction_list.len());
        self.finish(state, &mut instructions);
        unwind_to(state, &instructions, keep_len);
        self.out.push(instructions);
    }

    fn push_partial(
        &mut self,
        state: &mut State,
        mut instructions: StateInstructions,
        applied_len: usize,
    ) {
        for instruction in instructions.instruction_list[applied_len..].iter() {
            state.apply_one_instruction(instruction);
        }
        self.unfinished_lens
            .push(instructions.instruction_list.len());
        self.finish(state, &mut instructions);
        for instruction in instructions.instruction_list[applied_len..].iter().rev() {
            state.reverse_one_instruction(instruction);
        }
        self.out.push(instructions);
    }

    fn push_partial_and_unwind(
        &mut self,
        state: &mut State,
        mut instructions: StateInstructions,
        applied_len: usize,
    ) {
        for instruction in instructions.instruction_list[applied_len..].iter() {
            state.apply_one_instruction(instruction);
        }
        self.unfinished_lens
            .push(instructions.instruction_list.len());
        self.finish(state, &mut instructions);
        state.reverse_instructions(&instructions.instruction_list);
        self.out.push(instructions);
    }

    fn combine_duplicates(&mut self) {
        let mut i = 0;
        while i < self.out.len() {
            let mut j = i + 1;
            while j < self.out.len() {
                if self.unfinished_lens.get(i) == self.unfinished_lens.get(j)
                    && self.out[i].instruction_list[..self.unfinished_lens.get(i)]
                        == self.out[j].instruction_list[..self.unfinished_lens.get(j)]
                {
                    self.out[i].percentage += self.out[j].percentage;
                    self.out.remove(j);
                    self.unfinished_lens.remove(j);
                } else {
                    j += 1;
                }
            }
            i += 1;
        }
    }
}

fn combine_duplicate_instructions(list_of_instructions: &mut Vec<StateInstructions>) {
    for i in 0..list_of_instructions.len() {
        let mut j = i + 1;
        while j < list_of_instructions.len() {
            if list_of_instructions[i].instruction_list == list_of_instructions[j].instruction_list
            {
                list_of_instructions[i].percentage += list_of_instructions[j].percentage;
                list_of_instructions.remove(j);
            } else {
                j += 1;
            }
        }
    }
}

pub(crate) fn get_effective_speed(state: &State, side_reference: &SideReference) -> i16 {
    let side = state.get_side_immutable(side_reference);
    let active_pkmn = side.get_active_immutable();

    let ability_is_suppressed = suppresses_abilities(
        state
            .get_side_immutable(&side_reference.get_other_side())
            .get_active_immutable(),
    );
    let ability = if ability_is_suppressed {
        Abilities::NONE
    } else {
        active_pkmn.ability
    };

    let mut boosted_speed = side.calculate_boosted_stat(PokemonBoostableStat::Speed) as f32;

    match state.get_weather() {
        Weather::SUN | Weather::HARSHSUN if ability == Abilities::CHLOROPHYLL => {
            boosted_speed *= 2.0
        }
        Weather::RAIN | Weather::HEAVYRAIN if ability == Abilities::SWIFTSWIM => {
            boosted_speed *= 2.0
        }
        Weather::SAND if ability == Abilities::SANDRUSH => boosted_speed *= 2.0,
        Weather::HAIL | Weather::SNOW if ability == Abilities::SLUSHRUSH => boosted_speed *= 2.0,
        _ => {}
    }

    match ability {
        Abilities::SURGESURFER if state.terrain.terrain_type == Terrain::ELECTRICTERRAIN => {
            boosted_speed *= 2.0
        }
        Abilities::UNBURDEN
            if active_pkmn.item == Items::NONE
                && side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::UNBURDEN) =>
        {
            boosted_speed *= 2.0
        }
        Abilities::QUICKFEET if active_pkmn.status != PokemonStatus::NONE => boosted_speed *= 1.5,
        _ => {}
    }

    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SLOWSTART)
    {
        boosted_speed *= 0.5;
    }

    if !ability_is_suppressed
        && (side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPE)
            || side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::QUARKDRIVESPE))
    {
        boosted_speed *= 1.5;
    }

    if side.side_conditions.tailwind > 0 {
        boosted_speed *= 2.0
    }

    match active_pkmn.item {
        Items::IRONBALL => boosted_speed *= 0.5,
        Items::CHOICESCARF => boosted_speed *= 1.5,
        _ => {}
    }

    if active_pkmn.status == PokemonStatus::PARALYZE && ability != Abilities::QUICKFEET {
        boosted_speed *= PARALYSIS_SPEED_MULTIPLIER;
    }

    boosted_speed as i16
}

fn modify_choice_priority(state: &State, side_reference: &SideReference, choice: &mut Choice) {
    let side = state.get_side_immutable(side_reference);
    let active_pkmn = side.get_active_immutable();

    if choice.move_id == Choices::GRASSYGLIDE && state.terrain_is_active(&Terrain::GRASSYTERRAIN) {
        choice.priority += 1;
    }

    match active_pkmn.ability {
        Abilities::PRANKSTER if choice.category == MoveCategory::Status => choice.priority += 1,
        Abilities::GALEWINGS
            if choice.move_type == PokemonType::FLYING && active_pkmn.hp == active_pkmn.maxhp =>
        {
            choice.priority += 1
        }
        Abilities::TRIAGE if choice.flags.heal => choice.priority += 3,
        _ => {}
    }
}

fn moves_last_in_priority_bracket(pokemon: &Pokemon, choice: &Choice) -> bool {
    pokemon.ability == Abilities::MYCELIUMMIGHT && choice.category == MoveCategory::Status
}

fn eat_custap_berry(
    state: &State,
    side_ref: SideReference,
    choice: &Choice,
    opponent_choice: &Choice,
    incoming_instructions: &mut StateInstructions,
) -> bool {
    let (side, opponent_side) = state.get_both_sides_immutable(&side_ref);
    let active = side.get_active_immutable();
    let opponent = opponent_side.get_active_immutable();
    if active.item != Items::CUSTAPBERRY
        || active.hp <= 0
        || active.hp > active.maxhp / 4
        || choice.category == MoveCategory::Switch
        || (choice.move_id == Choices::NONE
            && !side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::MUSTRECHARGE))
        || moves_last_in_priority_bracket(active, choice)
        || opponent_side.force_switch
        || opponent.hp <= 0
        || prevents_eating_berries(opponent)
        || (cfg!(feature = "gen4") && opponent_choice.category == MoveCategory::Switch)
    {
        return false;
    }
    incoming_instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref,
            current_item: Items::CUSTAPBERRY,
            new_item: Items::NONE,
        }));
    true
}

fn moves_first(
    state: &State,
    side_one_choice: &Choice,
    side_two_choice: &Choice,
    incoming_instructions: &mut StateInstructions,
) -> SideMovesFirst {
    let side_one_eats_custap = eat_custap_berry(
        state,
        SideReference::SideOne,
        side_one_choice,
        side_two_choice,
        incoming_instructions,
    );
    let side_two_eats_custap = eat_custap_berry(
        state,
        SideReference::SideTwo,
        side_two_choice,
        side_one_choice,
        incoming_instructions,
    );

    if side_one_choice.category == MoveCategory::Switch
        && side_two_choice.category == MoveCategory::Switch
    {
        let side_one_effective_speed = get_effective_speed(state, &SideReference::SideOne);
        let side_two_effective_speed = get_effective_speed(state, &SideReference::SideTwo);
        return if side_one_effective_speed > side_two_effective_speed {
            SideMovesFirst::SideOne
        } else if side_one_effective_speed == side_two_effective_speed {
            SideMovesFirst::SpeedTie
        } else {
            SideMovesFirst::SideTwo
        };
    } else if side_one_choice.category == MoveCategory::Switch {
        return if side_two_choice.move_id != Choices::PURSUIT {
            SideMovesFirst::SideOne
        } else {
            SideMovesFirst::SideTwo
        };
    } else if side_two_choice.category == MoveCategory::Switch {
        return if side_one_choice.move_id == Choices::PURSUIT {
            SideMovesFirst::SideOne
        } else {
            SideMovesFirst::SideTwo
        };
    }

    let side_one_active = state.side_one.get_active_immutable();
    let side_two_active = state.side_two.get_active_immutable();
    if side_one_choice.priority == side_two_choice.priority {
        let side_one_moves_last = moves_last_in_priority_bracket(side_one_active, side_one_choice);
        let side_two_moves_last = moves_last_in_priority_bracket(side_two_active, side_two_choice);
        if side_one_moves_last != side_two_moves_last {
            return if side_one_moves_last {
                SideMovesFirst::SideTwo
            } else {
                SideMovesFirst::SideOne
            };
        }

        if side_one_eats_custap != side_two_eats_custap {
            return if side_one_eats_custap {
                SideMovesFirst::SideOne
            } else {
                SideMovesFirst::SideTwo
            };
        }

        let side_one_effective_speed = get_effective_speed(state, &SideReference::SideOne);
        let side_two_effective_speed = get_effective_speed(state, &SideReference::SideTwo);
        if side_one_effective_speed == side_two_effective_speed {
            return SideMovesFirst::SpeedTie;
        }

        match state.trick_room.active {
            true => {
                if side_one_effective_speed < side_two_effective_speed {
                    SideMovesFirst::SideOne
                } else {
                    SideMovesFirst::SideTwo
                }
            }
            false => {
                if side_one_effective_speed > side_two_effective_speed {
                    SideMovesFirst::SideOne
                } else {
                    SideMovesFirst::SideTwo
                }
            }
        }
    } else {
        if side_one_choice.priority > side_two_choice.priority {
            SideMovesFirst::SideOne
        } else {
            SideMovesFirst::SideTwo
        }
    }
}

fn get_active_protosynthesis(side: &Side) -> Option<PokemonVolatileStatus> {
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISATK)
    {
        Some(PokemonVolatileStatus::PROTOSYNTHESISATK)
    } else if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISDEF)
    {
        Some(PokemonVolatileStatus::PROTOSYNTHESISDEF)
    } else if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA)
    {
        Some(PokemonVolatileStatus::PROTOSYNTHESISSPA)
    } else if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPD)
    {
        Some(PokemonVolatileStatus::PROTOSYNTHESISSPD)
    } else if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::PROTOSYNTHESISSPE)
    {
        Some(PokemonVolatileStatus::PROTOSYNTHESISSPE)
    } else {
        None
    }
}

fn get_active_quarkdrive(side: &Side) -> Option<PokemonVolatileStatus> {
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::QUARKDRIVEATK)
    {
        Some(PokemonVolatileStatus::QUARKDRIVEATK)
    } else if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::QUARKDRIVEDEF)
    {
        Some(PokemonVolatileStatus::QUARKDRIVEDEF)
    } else if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::QUARKDRIVESPA)
    {
        Some(PokemonVolatileStatus::QUARKDRIVESPA)
    } else if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::QUARKDRIVESPD)
    {
        Some(PokemonVolatileStatus::QUARKDRIVESPD)
    } else if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::QUARKDRIVESPE)
    {
        Some(PokemonVolatileStatus::QUARKDRIVESPE)
    } else {
        None
    }
}

#[cfg(any(feature = "gen9", feature = "champions"))]
fn boosting_field_is_present(state: &State) -> bool {
    state.weather.weather_type == Weather::SUN
        || state.terrain.terrain_type == Terrain::ELECTRICTERRAIN
}

#[cfg(any(feature = "gen9", feature = "champions"))]
fn end_field_abilities_after_change(
    state: &mut State,
    first_new_instruction: usize,
    incoming_instructions: &mut StateInstructions,
) {
    let (mut sun_ended, mut electric_terrain_ended) = (false, false);
    for instruction in incoming_instructions.instruction_list[first_new_instruction..].iter() {
        match instruction {
            Instruction::ChangeWeather(i) => {
                sun_ended |= i.previous_weather == Weather::SUN && i.new_weather != Weather::SUN
            }
            Instruction::ChangeTerrain(i) => {
                electric_terrain_ended |= i.previous_terrain == Terrain::ELECTRICTERRAIN
                    && i.new_terrain != Terrain::ELECTRICTERRAIN
            }
            _ => {}
        }
    }
    let sides = [&SideReference::SideOne, &SideReference::SideTwo];
    if sun_ended {
        end_protosynthesis(state, sides, incoming_instructions);
    }
    if electric_terrain_ended {
        end_quarkdrive(state, sides, incoming_instructions);
    }
}

fn on_weather_end(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    if state.weather.weather_type == Weather::SUN {
        end_protosynthesis(state, sides, incoming_instructions);
    }
}

fn end_protosynthesis(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    for side_ref in sides {
        let side = state.get_side(side_ref);
        if side.get_active_immutable().ability == Abilities::PROTOSYNTHESIS {
            if let Some(volatile_status) = get_active_protosynthesis(side) {
                let active = side.get_active();
                if active.item == Items::BOOSTERENERGY {
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::ChangeItem(ChangeItemInstruction {
                            side_ref: *side_ref,
                            current_item: Items::BOOSTERENERGY,
                            new_item: Items::NONE,
                        }));
                    active.item = Items::NONE;
                    let new_volatile_status = protosynthesis_volatile_from_side(side);
                    if new_volatile_status != volatile_status {
                        side.volatile_statuses.remove(&volatile_status);
                        side.volatile_statuses.insert(new_volatile_status);
                        incoming_instructions.instruction_list.push(
                            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status,
                            }),
                        );
                        incoming_instructions.instruction_list.push(
                            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status: new_volatile_status,
                            }),
                        );
                    }
                } else {
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::RemoveVolatileStatus(
                            RemoveVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status,
                            },
                        ));
                    side.volatile_statuses.remove(&volatile_status);
                }
            }
        }
    }
}

fn on_terrain_end(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    if state.terrain.terrain_type == Terrain::ELECTRICTERRAIN {
        end_quarkdrive(state, sides, incoming_instructions);
    }
}

fn end_quarkdrive(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    for side_ref in sides {
        let side = state.get_side(side_ref);
        if side.get_active_immutable().ability == Abilities::QUARKDRIVE {
            if let Some(volatile_status) = get_active_quarkdrive(side) {
                let active = side.get_active();
                if active.item == Items::BOOSTERENERGY {
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::ChangeItem(ChangeItemInstruction {
                            side_ref: *side_ref,
                            current_item: Items::BOOSTERENERGY,
                            new_item: Items::NONE,
                        }));
                    active.item = Items::NONE;
                    let new_volatile_status = quarkdrive_volatile_from_side(side);
                    if new_volatile_status != volatile_status {
                        side.volatile_statuses.remove(&volatile_status);
                        side.volatile_statuses.insert(new_volatile_status);
                        incoming_instructions.instruction_list.push(
                            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status,
                            }),
                        );
                        incoming_instructions.instruction_list.push(
                            Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status: new_volatile_status,
                            }),
                        );
                    }
                } else {
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::RemoveVolatileStatus(
                            RemoveVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status,
                            },
                        ));
                    side.volatile_statuses.remove(&volatile_status);
                }
            }
        }
    }
}

const MAX_TOXIC_STAGE: i8 = 15;
const HEALBLOCK_TURNS: i8 = 5;
const PSYCHIC_NOISE_HEALBLOCK_TURNS: i8 = 2;
const THROATCHOP_TURNS: i8 = 2;

#[cfg(feature = "gen4")]
const PARTIALLYTRAPPED_TURNS: i8 = 4;
#[cfg(not(feature = "gen4"))]
const PARTIALLYTRAPPED_TURNS: i8 = 5;

const RESIDUAL_DAMAGE_VOLATILES: u128 = PokemonVolatileStatus::LEECHSEED.bit()
    | PokemonVolatileStatus::CURSE.bit()
    | PokemonVolatileStatus::PARTIALLYTRAPPED.bit()
    | PokemonVolatileStatus::SALTCURE.bit();

const END_OF_TURN_VOLATILES: u128 = PokemonVolatileStatus::TAUNT.bit()
    | PokemonVolatileStatus::ENCORE.bit()
    | PokemonVolatileStatus::HEALBLOCK.bit()
    | PokemonVolatileStatus::THROATCHOP.bit()
    | PokemonVolatileStatus::SLOWSTART.bit()
    | PokemonVolatileStatus::LOCKEDMOVE.bit()
    | PokemonVolatileStatus::YAWN.bit()
    | PokemonVolatileStatus::PERISH1.bit()
    | PokemonVolatileStatus::PERISH2.bit()
    | PokemonVolatileStatus::PERISH3.bit()
    | PokemonVolatileStatus::PERISH4.bit()
    | PokemonVolatileStatus::FLINCH.bit()
    | PokemonVolatileStatus::ROOST.bit()
    | PokemonVolatileStatus::PROTECT.bit()
    | PokemonVolatileStatus::BANEFULBUNKER.bit()
    | PokemonVolatileStatus::BURNINGBULWARK.bit()
    | PokemonVolatileStatus::SPIKYSHIELD.bit()
    | PokemonVolatileStatus::SILKTRAP.bit()
    | PokemonVolatileStatus::ENDURE.bit();

#[inline(never)]
fn end_of_turn_weather(
    state: &mut State,
    sides: [&SideReference; 2],
    mut incoming_instructions: &mut StateInstructions,
) {
    // Weather decrement / dissipation
    if state.weather.turns_remaining > 0 && state.weather.weather_type != Weather::NONE {
        let weather_dissipate_instruction = Instruction::DecrementWeatherTurnsRemaining;
        incoming_instructions
            .instruction_list
            .push(weather_dissipate_instruction);
        state.weather.turns_remaining -= 1;
        if state.weather.turns_remaining == 0 {
            on_weather_end(state, sides, &mut incoming_instructions);
            let weather_end_instruction = Instruction::ChangeWeather(ChangeWeather {
                new_weather: Weather::NONE,
                new_weather_turns_remaining: 0,
                previous_weather: state.weather.weather_type,
                previous_weather_turns_remaining: 0,
            });
            incoming_instructions
                .instruction_list
                .push(weather_end_instruction);
            state.weather.weather_type = Weather::NONE;
        }
    }

    // Weather Damage
    for side_ref in sides {
        if state.weather_is_active(&Weather::HAIL) {
            let has_magic_guard = state.has_magic_guard(side_ref);
            let active_pkmn = state.get_side(side_ref).get_active();
            if active_pkmn.hp == 0
                || has_magic_guard
                || active_pkmn.ability == Abilities::OVERCOAT
                || active_pkmn.ability == Abilities::ICEBODY
                || active_pkmn.has_type(&PokemonType::ICE)
            {
                continue;
            }

            let damage_amount =
                cmp::min((active_pkmn.maxhp as f32 * 0.0625) as i16, active_pkmn.hp);
            let hail_damage_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *side_ref,
                damage_amount: damage_amount,
            });

            active_pkmn.hp -= damage_amount;
            incoming_instructions
                .instruction_list
                .push(hail_damage_instruction);
        } else if state.weather_is_active(&Weather::SAND) {
            let has_magic_guard = state.has_magic_guard(side_ref);
            let active_pkmn = state.get_side(side_ref).get_active();
            if active_pkmn.hp == 0
                || has_magic_guard
                || active_pkmn.ability == Abilities::OVERCOAT
                || active_pkmn.has_type(&PokemonType::GROUND)
                || active_pkmn.has_type(&PokemonType::STEEL)
                || active_pkmn.has_type(&PokemonType::ROCK)
            {
                continue;
            }
            let damage_amount =
                cmp::min((active_pkmn.maxhp as f32 * 0.0625) as i16, active_pkmn.hp);
            let sand_damage_instruction = Instruction::Damage(DamageInstruction {
                side_ref: *side_ref,
                damage_amount: damage_amount,
            });
            active_pkmn.hp -= damage_amount;
            incoming_instructions
                .instruction_list
                .push(sand_damage_instruction);
        }
    }

    if state.weather.weather_type != Weather::NONE {
        for side_ref in sides {
            if state.get_side(side_ref).get_active().hp == 0 {
                continue;
            }
            ability_on_weather(state, side_ref, &mut incoming_instructions);
        }
    }
}

#[inline(never)]
fn end_of_turn_future_sight(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    // future sight
    for side_ref in sides {
        let (attacking_side, defending_side) = state.get_both_sides(side_ref);
        if attacking_side.future_sight.0 > 0 {
            let mut damage_dealt = 0;
            let mut hit_substitute = false;
            let decrement_future_sight_instruction =
                Instruction::DecrementFutureSight(DecrementFutureSightInstruction {
                    side_ref: *side_ref,
                });
            if attacking_side.future_sight.0 == 1 {
                let mut damage = calculate_futuresight_damage(
                    &attacking_side,
                    &defending_side,
                    &attacking_side.future_sight.1,
                );
                #[cfg(feature = "fuzz")]
                {
                    damage = fuzz_hooks::future_sight_damage(*side_ref, damage);
                }
                if defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE)
                {
                    hit_substitute = damage > 0;
                    damage = cmp::min(damage, defending_side.substitute_health);
                    defending_side.substitute_health -= damage;
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::DamageSubstitute(DamageInstruction {
                            side_ref: side_ref.get_other_side(),
                            damage_amount: damage,
                        }));
                    if defending_side.substitute_health == 0 {
                        defending_side
                            .volatile_statuses
                            .remove(&PokemonVolatileStatus::SUBSTITUTE);
                        incoming_instructions.instruction_list.push(
                            Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                                side_ref: side_ref.get_other_side(),
                                volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                            }),
                        );
                    }
                } else {
                    let is_enduring = defending_side
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::ENDURE);
                    let defender = defending_side.get_active();
                    if damage >= defender.hp && defender.hp == defender.maxhp && defender.hp > 0 {
                        if !cfg!(feature = "gen4") && defender.ability == Abilities::STURDY {
                            damage = defender.hp - 1;
                        } else if defender.item == Items::FOCUSSASH {
                            damage = defender.hp - 1;
                            defender.item = Items::NONE;
                            incoming_instructions
                                .instruction_list
                                .push(Instruction::ChangeItem(ChangeItemInstruction {
                                    side_ref: side_ref.get_other_side(),
                                    current_item: Items::FOCUSSASH,
                                    new_item: Items::NONE,
                                }));
                        }
                    }
                    if damage >= defender.hp && defender.hp > 0 && is_enduring {
                        damage = defender.hp - 1;
                    }
                    damage = cmp::min(damage, defender.hp);
                    let future_sight_damage_instruction = Instruction::Damage(DamageInstruction {
                        side_ref: side_ref.get_other_side(),
                        damage_amount: damage,
                    });
                    incoming_instructions
                        .instruction_list
                        .push(future_sight_damage_instruction);
                    defender.hp -= damage;
                    damage_dealt = damage;
                }
            }
            attacking_side.future_sight.0 -= 1;
            incoming_instructions
                .instruction_list
                .push(decrement_future_sight_instruction);
            if damage_dealt > 0 {
                ability_after_future_sight(state, side_ref, damage_dealt, incoming_instructions);
            }
            if damage_dealt > 0 || hit_substitute {
                item_after_future_sight(
                    state,
                    &side_ref.get_other_side(),
                    hit_substitute,
                    incoming_instructions,
                );
            }
        }
    }
}

#[inline(never)]
fn end_of_turn_wish(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    // wish
    for side_ref in sides {
        let side = state.get_side(side_ref);
        let side_wish = side.wish;
        let healing_is_blocked = side.healing_is_blocked();
        let active_pkmn = side.get_active();

        if side_wish.0 > 0 {
            let decrement_wish_instruction = Instruction::DecrementWish(DecrementWishInstruction {
                side_ref: *side_ref,
            });
            if side_wish.0 == 1
                && !healing_is_blocked
                && 0 < active_pkmn.hp
                && active_pkmn.hp < active_pkmn.maxhp
            {
                #[cfg(not(feature = "gen4"))]
                let heal_amount = cmp::min(active_pkmn.maxhp - active_pkmn.hp, side_wish.1);

                #[cfg(feature = "gen4")]
                let heal_amount =
                    cmp::min(active_pkmn.maxhp - active_pkmn.hp, active_pkmn.maxhp / 2);

                let wish_heal_instruction = Instruction::Heal(HealInstruction {
                    side_ref: *side_ref,
                    heal_amount,
                });
                incoming_instructions
                    .instruction_list
                    .push(wish_heal_instruction);
                active_pkmn.hp += heal_amount;
            }
            side.wish.0 -= 1;
            incoming_instructions
                .instruction_list
                .push(decrement_wish_instruction);
        }
    }
}

#[inline(never)]
fn end_of_turn_grassy_terrain(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    if state.terrain.terrain_type == Terrain::GRASSYTERRAIN && state.terrain.turns_remaining > 0 {
        for side_ref in sides {
            let side = state.get_side(side_ref);
            let healing_is_blocked = side.item_and_ability_healing_is_blocked();
            let is_roosting = side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::ROOST)
                && !side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::MAGNETRISE);
            let is_grounded = side.active_is_grounded();
            let active_pkmn = side.get_active();
            let is_grounded = is_grounded
                || (is_roosting
                    && !matches!(
                        active_pkmn.ability,
                        Abilities::LEVITATE | Abilities::EELEVATE
                    )
                    && active_pkmn.item != Items::AIRBALLOON);
            if healing_is_blocked || active_pkmn.hp == 0 || !is_grounded {
                continue;
            }
            let heal_amount = cmp::min(
                (active_pkmn.maxhp as f32 * 0.0625) as i16,
                active_pkmn.maxhp - active_pkmn.hp,
            );
            if heal_amount > 0 {
                let heal_instruction = Instruction::Heal(HealInstruction {
                    side_ref: *side_ref,
                    heal_amount,
                });
                active_pkmn.hp += heal_amount;
                incoming_instructions
                    .instruction_list
                    .push(heal_instruction);
            }
        }
    }
}

#[inline(never)]
fn end_of_turn_status_cure(
    state: &mut State,
    sides: [&SideReference; 2],
    mut incoming_instructions: &mut StateInstructions,
) {
    for side_ref in sides {
        let active_pkmn = state.get_side(side_ref).get_active();
        if active_pkmn.status == PokemonStatus::NONE || active_pkmn.hp == 0 {
            continue;
        }
        ability_on_residual_cure(state, side_ref, &mut incoming_instructions);
    }
}

#[inline(never)]
fn end_of_turn_leech_seed(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    // leechseed sap
    let both_seeded = [&state.side_one, &state.side_two].iter().all(|side| {
        side.volatile_statuses
            .contains(&PokemonVolatileStatus::LEECHSEED)
    });
    let leechseed_sides = if both_seeded {
        let speed_one = get_effective_speed(state, &SideReference::SideOne);
        let speed_two = get_effective_speed(state, &SideReference::SideTwo);
        if speed_one == speed_two {
            sides
        } else if (speed_one > speed_two) != state.trick_room.active {
            [&SideReference::SideOne, &SideReference::SideTwo]
        } else {
            [&SideReference::SideTwo, &SideReference::SideOne]
        }
    } else {
        sides
    };
    for side_ref in leechseed_sides {
        let has_magic_guard = state.has_magic_guard(side_ref);
        let other_has_magic_guard = state.has_magic_guard(&side_ref.get_other_side());
        let (leechseed_side, other_side) = state.get_both_sides(side_ref);
        if leechseed_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::LEECHSEED)
        {
            let other_healing_is_blocked = other_side.healing_is_blocked();
            let active_pkmn = leechseed_side.get_active();
            let other_active_pkmn = other_side.get_active();
            if active_pkmn.hp == 0 || other_active_pkmn.hp == 0 || has_magic_guard {
                continue;
            }

            let health_sapped = cmp::min((active_pkmn.maxhp as f32 * 0.125) as i16, active_pkmn.hp);
            let damage_ins = Instruction::Damage(DamageInstruction {
                side_ref: *side_ref,
                damage_amount: health_sapped,
            });
            active_pkmn.hp -= health_sapped;
            incoming_instructions.instruction_list.push(damage_ins);

            if active_pkmn.ability == Abilities::LIQUIDOOZE {
                if !other_has_magic_guard {
                    let damage_amount = cmp::min(health_sapped, other_active_pkmn.hp);
                    other_active_pkmn.hp -= damage_amount;
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::Damage(DamageInstruction {
                            side_ref: side_ref.get_other_side(),
                            damage_amount,
                        }));
                }
                continue;
            }

            let health_recovered = cmp::min(
                health_sapped,
                other_active_pkmn.maxhp - other_active_pkmn.hp,
            );
            if health_recovered > 0 && !other_healing_is_blocked {
                let heal_ins = Instruction::Heal(HealInstruction {
                    side_ref: side_ref.get_other_side(),
                    heal_amount: health_recovered,
                });
                other_active_pkmn.hp += health_recovered;
                incoming_instructions.instruction_list.push(heal_ins);
            }
        }
    }
}

#[inline(never)]
fn end_of_turn_status_damage(
    state: &mut State,
    sides: [&SideReference; 2],
    mut incoming_instructions: &mut StateInstructions,
) {
    // status damage
    for side_ref in sides {
        let (side, other_side) = state.get_both_sides(side_ref);
        let toxic_count = side.side_conditions.toxic_count;
        let active_pkmn = side.get_active();
        let other_side_active = other_side.get_active();
        if active_pkmn.hp == 0 {
            continue;
        }
        let abilities_are_suppressed = suppresses_abilities(other_side_active);
        let has_magic_guard =
            active_pkmn.ability == Abilities::MAGICGUARD && !abilities_are_suppressed;

        match active_pkmn.status {
            PokemonStatus::BURN if !has_magic_guard => {
                let mut damage_factor = BURN_RESIDUAL_DAMAGE_PCT;

                if active_pkmn.ability == Abilities::HEATPROOF && !abilities_are_suppressed {
                    damage_factor /= 2.0;
                }
                let damage_amount = cmp::max(
                    cmp::min(
                        (active_pkmn.maxhp as f32 * damage_factor) as i16,
                        active_pkmn.hp,
                    ),
                    1,
                );
                let burn_damage_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: *side_ref,
                    damage_amount,
                });
                active_pkmn.hp -= damage_amount;
                incoming_instructions
                    .instruction_list
                    .push(burn_damage_instruction);
            }
            PokemonStatus::POISON
                if !has_magic_guard
                    && (active_pkmn.ability != Abilities::POISONHEAL
                        || abilities_are_suppressed) =>
            {
                let damage_amount = cmp::max(
                    1,
                    cmp::min((active_pkmn.maxhp as f32 * 0.125) as i16, active_pkmn.hp),
                );

                let poison_damage_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: *side_ref,
                    damage_amount,
                });
                active_pkmn.hp -= damage_amount;
                incoming_instructions
                    .instruction_list
                    .push(poison_damage_instruction);
            }
            PokemonStatus::TOXIC => {
                if !has_magic_guard
                    && (active_pkmn.ability != Abilities::POISONHEAL || abilities_are_suppressed)
                {
                    let toxic_stage = cmp::min(toxic_count + 1, MAX_TOXIC_STAGE) as i16;
                    let damage_amount = cmp::min(
                        cmp::max(active_pkmn.maxhp / 16, 1) * toxic_stage,
                        active_pkmn.hp,
                    );
                    let toxic_damage_instruction = Instruction::Damage(DamageInstruction {
                        side_ref: *side_ref,
                        damage_amount,
                    });

                    active_pkmn.hp -= damage_amount;
                    incoming_instructions
                        .instruction_list
                        .push(toxic_damage_instruction);
                }

                // toxic counter is always incremented, even if the pokemon has poison heal
                if toxic_count < MAX_TOXIC_STAGE {
                    let toxic_counter_increment_instruction =
                        Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                            side_ref: *side_ref,
                            side_condition: PokemonSideCondition::ToxicCount,
                            amount: 1,
                        });
                    side.side_conditions.toxic_count += 1;
                    incoming_instructions
                        .instruction_list
                        .push(toxic_counter_increment_instruction);
                }
            }
            _ => {}
        }
    }

    for side_ref in sides {
        let active_pkmn = state.get_side(side_ref).get_active();
        if active_pkmn.status == PokemonStatus::NONE || active_pkmn.hp == 0 {
            continue;
        }
        if state
            .get_side(side_ref)
            .item_and_ability_healing_is_blocked()
        {
            continue;
        }
        ability_poison_heal(state, side_ref, &mut incoming_instructions);
    }
}

#[inline(never)]
fn end_of_turn_residual_volatiles(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    for side_ref in sides {
        let has_magic_guard = state.has_magic_guard(side_ref);
        let side = state.get_side(side_ref);
        if side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::CURSE)
        {
            let active_pkmn = side.get_active();
            if active_pkmn.hp > 0 && !has_magic_guard {
                let damage_amount = cmp::min(cmp::max(active_pkmn.maxhp / 4, 1), active_pkmn.hp);
                active_pkmn.hp -= damage_amount;
                incoming_instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *side_ref,
                        damage_amount,
                    }));
            }
        }
    }

    for side_ref in sides {
        if state.get_side(side_ref).get_active().hp == 0 {
            continue;
        }
        let has_magic_guard = state.has_magic_guard(side_ref);

        if state
            .get_side(side_ref)
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PARTIALLYTRAPPED)
        {
            let trapper_hp = state.get_side(&side_ref.get_other_side()).get_active().hp;
            let side = state.get_side(side_ref);
            let turns_remaining = side.volatile_status_durations.partiallytrapped;
            if trapper_hp == 0 {
                side.volatile_status_durations.partiallytrapped = 0;
                remove_volatile_with_duration(
                    side,
                    *side_ref,
                    PokemonVolatileStatus::PARTIALLYTRAPPED,
                    turns_remaining,
                    incoming_instructions,
                );
            } else if turns_remaining == 0
                || tick_volatile_duration(
                    state,
                    side_ref,
                    PokemonVolatileStatus::PARTIALLYTRAPPED,
                    turns_remaining,
                    incoming_instructions,
                )
            {
                let active_pkmn = state.get_side(side_ref).get_active();
                let damage_amount = cmp::min(
                    (active_pkmn.maxhp as f32 * PARTIALLY_TRAPPED_DAMAGE_PCT) as i16,
                    active_pkmn.hp,
                );
                if !has_magic_guard {
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::Damage(DamageInstruction {
                            side_ref: *side_ref,
                            damage_amount,
                        }));
                    active_pkmn.hp -= damage_amount;
                }
            }
        }
        let side = state.get_side(side_ref);
        if side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SALTCURE)
            && !has_magic_guard
        {
            let active_pkmn = side.get_active();
            let mut divisor = SALT_CURE_DAMAGE_DIVISOR;
            if active_pkmn.has_type(&PokemonType::WATER)
                || active_pkmn.has_type(&PokemonType::STEEL)
            {
                divisor /= 2.0;
            }
            let damage_amount =
                cmp::min((active_pkmn.maxhp as f32 / divisor) as i16, active_pkmn.hp);
            incoming_instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *side_ref,
                    damage_amount: damage_amount,
                }));
            active_pkmn.hp -= damage_amount;
        }
    }
}

#[inline(never)]
fn end_of_turn_volatiles(
    state: &mut State,
    sides: [&SideReference; 2],
    switched_in: [bool; 2],
    mut incoming_instructions: &mut StateInstructions,
) {
    for side_ref in sides {
        let side = state.get_side(side_ref);
        if side.get_active().hp == 0 {
            continue;
        }

        #[cfg(not(feature = "gen4"))]
        {
            if side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TAUNT)
            {
                let has_expired = tick_taunt_or_encore(
                    side,
                    side_ref,
                    PokemonVolatileStatus::TAUNT,
                    &mut incoming_instructions,
                );
                if has_expired
                    && !is_choice_item(side.get_active_immutable().item)
                    && !side
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::LOCKEDMOVE)
                {
                    state.re_enable_disabled_moves(
                        side_ref,
                        &mut incoming_instructions.instruction_list,
                    );
                }
            }
            let side = state.get_side(side_ref);
            if side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::ENCORE)
            {
                tick_taunt_or_encore(
                    side,
                    side_ref,
                    PokemonVolatileStatus::ENCORE,
                    &mut incoming_instructions,
                );
            }
        }

        let side = state.get_side(side_ref);
        let heal_blocked = side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::HEALBLOCK);
        let throat_chopped = side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::THROATCHOP);
        if heal_blocked {
            let turns_remaining = side.volatile_status_durations.healblock;
            tick_volatile_duration(
                state,
                side_ref,
                PokemonVolatileStatus::HEALBLOCK,
                turns_remaining,
                incoming_instructions,
            );
            if turns_remaining <= 1 {
                berry_end_of_turn(state, side_ref, incoming_instructions);
            }
        }
        if throat_chopped {
            let turns_remaining = state
                .get_side(side_ref)
                .volatile_status_durations
                .throatchop;
            tick_volatile_duration(
                state,
                side_ref,
                PokemonVolatileStatus::THROATCHOP,
                turns_remaining,
                incoming_instructions,
            );
        }
        let side = state.get_side(side_ref);

        if side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SLOWSTART)
            && !switched_in[*side_ref as usize]
        {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::SLOWSTART,
                        amount: -1,
                    },
                ));
            side.volatile_status_durations.slowstart -= 1;
            if side.volatile_status_durations.slowstart == 0 {
                incoming_instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: *side_ref,
                            volatile_status: PokemonVolatileStatus::SLOWSTART,
                        },
                    ));
                side.volatile_statuses
                    .remove(&PokemonVolatileStatus::SLOWSTART);
            }
        }

        if side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::LOCKEDMOVE)
        {
            // the number says 2 but this is 3 turns of using a locking move
            // because turn 0 is the first turn the move is used
            // branching is not implemented here so the engine assumes it always lasts 3 turns
            if side.volatile_status_durations.lockedmove == 2 {
                side.volatile_status_durations.lockedmove = 0;
                side.volatile_statuses
                    .remove(&PokemonVolatileStatus::LOCKEDMOVE);
                incoming_instructions.instruction_list.push(
                    Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
                            amount: -2,
                        },
                    ),
                );
                incoming_instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: *side_ref,
                            volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
                        },
                    ));
                if side.get_active_immutable().ability != Abilities::OWNTEMPO
                    && !side
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::CONFUSION)
                {
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status: PokemonVolatileStatus::CONFUSION,
                            },
                        ));
                    side.volatile_statuses
                        .insert(PokemonVolatileStatus::CONFUSION);
                }
                if !is_choice_item(side.get_active_immutable().item) {
                    state.re_enable_disabled_moves(
                        side_ref,
                        &mut incoming_instructions.instruction_list,
                    );
                }
                berry_end_of_turn(state, side_ref, &mut incoming_instructions);
            } else {
                side.volatile_status_durations.lockedmove += 1;
                incoming_instructions.instruction_list.push(
                    Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
                            amount: 1,
                        },
                    ),
                );
            }
        }

        let side = state.get_side(side_ref);
        if side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::YAWN)
        {
            match side.volatile_status_durations.yawn {
                0 => {
                    incoming_instructions.instruction_list.push(
                        Instruction::ChangeVolatileStatusDuration(
                            ChangeVolatileStatusDurationInstruction {
                                side_ref: *side_ref,
                                volatile_status: PokemonVolatileStatus::YAWN,
                                amount: 1,
                            },
                        ),
                    );
                    side.volatile_status_durations.yawn += 1;
                }
                1 => {
                    side.volatile_statuses.remove(&PokemonVolatileStatus::YAWN);
                    incoming_instructions
                        .instruction_list
                        .push(Instruction::RemoveVolatileStatus(
                            RemoveVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status: PokemonVolatileStatus::YAWN,
                            },
                        ));
                    incoming_instructions.instruction_list.push(
                        Instruction::ChangeVolatileStatusDuration(
                            ChangeVolatileStatusDurationInstruction {
                                side_ref: *side_ref,
                                volatile_status: PokemonVolatileStatus::YAWN,
                                amount: -1,
                            },
                        ),
                    );
                    side.volatile_status_durations.yawn -= 1;

                    let falls_asleep = !immune_to_status(
                        state,
                        &MoveTarget::User,
                        side_ref,
                        &PokemonStatus::SLEEP,
                    ) && !state
                        .get_side_immutable(side_ref)
                        .has_alive_non_rested_sleeping_pkmn();
                    let side = state.get_side(side_ref);
                    let active = side.get_active();
                    if falls_asleep {
                        active.status = PokemonStatus::SLEEP;
                        incoming_instructions
                            .instruction_list
                            .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                                side_ref: *side_ref,
                                pokemon_index: side.active_index,
                                old_status: PokemonStatus::NONE,
                                new_status: PokemonStatus::SLEEP,
                            }));
                        if !will_be_hurt_by_bad_dreams(state, side_ref) {
                            berry_end_of_turn(state, side_ref, &mut incoming_instructions);
                        }
                    }
                }
                _ => panic!(
                    "Yawn duration cannot be {} when yawn volatile is active",
                    side.volatile_status_durations.yawn
                ),
            }
        }

        let side = state.get_side(side_ref);
        if side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::LOCKEDMOVE)
            && side.get_active_immutable().status == PokemonStatus::SLEEP
        {
            let duration = side.volatile_status_durations.lockedmove;
            if duration != 0 {
                incoming_instructions.instruction_list.push(
                    Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
                            amount: -1 * duration,
                        },
                    ),
                );
                side.volatile_status_durations.lockedmove = 0;
            }
            side.volatile_statuses
                .remove(&PokemonVolatileStatus::LOCKEDMOVE);
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::LOCKEDMOVE,
                    },
                ));
            if !is_choice_item(side.get_active_immutable().item) {
                state.re_enable_disabled_moves(
                    side_ref,
                    &mut incoming_instructions.instruction_list,
                );
            }
        }

        let side = state.get_side(side_ref);
        if side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PERISH1)
        {
            let active_pkmn = side.get_active();
            incoming_instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *side_ref,
                    damage_amount: active_pkmn.hp,
                }));
            active_pkmn.hp = 0;
        }

        if side
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::PERISH2)
        {
            side.volatile_statuses
                .insert(PokemonVolatileStatus::PERISH1);
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::PERISH2,
                    },
                ));
            incoming_instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::PERISH1,
                    },
                ));
        }
        if side
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::PERISH3)
        {
            side.volatile_statuses
                .insert(PokemonVolatileStatus::PERISH2);
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::PERISH3,
                    },
                ));
            incoming_instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::PERISH2,
                    },
                ));
        }
        if side
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::PERISH4)
        {
            side.volatile_statuses
                .insert(PokemonVolatileStatus::PERISH3);
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::PERISH4,
                    },
                ));
            incoming_instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::PERISH3,
                    },
                ));
        }

        if side
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::FLINCH)
        {
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    },
                ));
        }
        if side
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::ROOST)
        {
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::ROOST,
                    },
                ));
        }

        let possible_statuses = [
            PokemonVolatileStatus::PROTECT,
            PokemonVolatileStatus::BANEFULBUNKER,
            PokemonVolatileStatus::BURNINGBULWARK,
            PokemonVolatileStatus::SPIKYSHIELD,
            PokemonVolatileStatus::SILKTRAP,
            PokemonVolatileStatus::ENDURE,
        ];

        let mut protect_vs = None;
        for status in &possible_statuses {
            if side.volatile_statuses.contains(status) {
                protect_vs = Some(*status);
                break;
            }
        }

        if let Some(protect_vs) = protect_vs {
            incoming_instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: protect_vs,
                    },
                ));
            side.volatile_statuses.remove(&protect_vs);
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: *side_ref,
                        side_condition: PokemonSideCondition::Protect,
                        amount: 1,
                    },
                ));
            side.side_conditions.protect += 1;
        } else if side.side_conditions.protect > 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: *side_ref,
                        side_condition: PokemonSideCondition::Protect,
                        amount: -1 * side.side_conditions.protect,
                    },
                ));
            side.side_conditions.protect -= side.side_conditions.protect;
        }
    }
}

fn has_end_of_turn_volatiles(side: &Side) -> bool {
    side.side_conditions.protect != 0 || side.volatile_statuses.0 & END_OF_TURN_VOLATILES != 0
}

#[inline(never)]
fn end_of_turn_side_conditions(
    state: &mut State,
    sides: [&SideReference; 2],
    incoming_instructions: &mut StateInstructions,
) {
    // Side Condition decrement
    for side_ref in sides {
        let side = state.get_side(side_ref);
        if side.side_conditions.reflect > 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: *side_ref,
                        side_condition: PokemonSideCondition::Reflect,
                        amount: -1,
                    },
                ));
            side.side_conditions.reflect -= 1;
        }
        if side.side_conditions.light_screen > 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: *side_ref,
                        side_condition: PokemonSideCondition::LightScreen,
                        amount: -1,
                    },
                ));
            side.side_conditions.light_screen -= 1;
        }
        if side.side_conditions.aurora_veil > 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: *side_ref,
                        side_condition: PokemonSideCondition::AuroraVeil,
                        amount: -1,
                    },
                ));
            side.side_conditions.aurora_veil -= 1;
        }
        if side.side_conditions.safeguard > 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: *side_ref,
                        side_condition: PokemonSideCondition::Safeguard,
                        amount: -1,
                    },
                ));
            side.side_conditions.safeguard -= 1;
        }
        if side.side_conditions.mist > 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: *side_ref,
                        side_condition: PokemonSideCondition::Mist,
                        amount: -1,
                    },
                ));
            side.side_conditions.mist -= 1;
        }
        if side.side_conditions.tailwind > 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::ChangeSideCondition(
                    ChangeSideConditionInstruction {
                        side_ref: *side_ref,
                        side_condition: PokemonSideCondition::Tailwind,
                        amount: -1,
                    },
                ));
            side.side_conditions.tailwind -= 1;
        }
    }
}

fn has_timed_side_conditions(side: &Side) -> bool {
    let conditions = &side.side_conditions;
    (conditions.reflect
        | conditions.light_screen
        | conditions.aurora_veil
        | conditions.safeguard
        | conditions.mist
        | conditions.tailwind)
        != 0
}

#[inline(never)]
fn end_of_turn_terrain(
    state: &mut State,
    sides: [&SideReference; 2],
    mut incoming_instructions: &mut StateInstructions,
) {
    // Terrain decrement / dissipation
    if state.terrain.turns_remaining > 0 && state.terrain.terrain_type != Terrain::NONE {
        let terrain_dissipate_instruction = Instruction::DecrementTerrainTurnsRemaining;
        incoming_instructions
            .instruction_list
            .push(terrain_dissipate_instruction);
        state.terrain.turns_remaining -= 1;
        if state.terrain.turns_remaining == 0 {
            on_terrain_end(state, sides, &mut incoming_instructions);
            let terrain_end_instruction = Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::NONE,
                new_terrain_turns_remaining: 0,
                previous_terrain: state.terrain.terrain_type,
                previous_terrain_turns_remaining: 0,
            });
            incoming_instructions
                .instruction_list
                .push(terrain_end_instruction);
            state.terrain.terrain_type = Terrain::NONE;
        }
    }
}

fn add_end_of_turn_instructions(
    state: &mut State,
    mut incoming_instructions: &mut StateInstructions,
    first_move_side: &SideReference,
    switched_in: [bool; 2],
) {
    if state.side_one.force_switch || state.side_two.force_switch {
        return;
    }

    let sides = [first_move_side, &first_move_side.get_other_side()];

    if state.weather.weather_type != Weather::NONE {
        end_of_turn_weather(state, sides, incoming_instructions);
    }

    for side_ref in sides {
        if state.get_side(side_ref).get_active().hp == 0 {
            continue;
        }
        berry_end_of_turn(state, side_ref, &mut incoming_instructions);
    }

    if state.side_one.future_sight.0 > 0 || state.side_two.future_sight.0 > 0 {
        end_of_turn_future_sight(state, sides, incoming_instructions);
    }

    if state.side_one.wish.0 > 0 || state.side_two.wish.0 > 0 {
        end_of_turn_wish(state, sides, incoming_instructions);
    }

    if state.terrain.terrain_type == Terrain::GRASSYTERRAIN {
        end_of_turn_grassy_terrain(state, sides, incoming_instructions);
    }

    let any_status = state.side_one.get_active_immutable().status != PokemonStatus::NONE
        || state.side_two.get_active_immutable().status != PokemonStatus::NONE;
    if any_status {
        end_of_turn_status_cure(state, sides, incoming_instructions);
    }

    for side_ref in sides {
        let side = state.get_side_immutable(side_ref);
        let active_pkmn = side.get_active_immutable();
        if !is_residual_heal_item(active_pkmn.item)
            || active_pkmn.hp == 0
            || side.item_and_ability_healing_is_blocked()
        {
            continue;
        }
        item_on_residual_heal(state, side_ref, &mut incoming_instructions);
    }

    let any_residual_volatile = (state.side_one.volatile_statuses.0
        | state.side_two.volatile_statuses.0)
        & RESIDUAL_DAMAGE_VOLATILES
        != 0;
    let sides_by_speed = if any_residual_volatile {
        match faster_side(state) {
            Some(SideReference::SideOne) => [&SideReference::SideOne, &SideReference::SideTwo],
            Some(SideReference::SideTwo) => [&SideReference::SideTwo, &SideReference::SideOne],
            None => sides,
        }
    } else {
        sides
    };
    if any_residual_volatile {
        end_of_turn_leech_seed(state, sides_by_speed, incoming_instructions);
    }

    if any_status {
        end_of_turn_status_damage(state, sides, incoming_instructions);
    }

    if any_residual_volatile {
        end_of_turn_residual_volatiles(state, sides_by_speed, incoming_instructions);
    }

    for side_ref in sides {
        if state.get_side(side_ref).get_active().hp == 0 {
            continue;
        }
        berry_end_of_turn(state, side_ref, &mut incoming_instructions);
    }

    if has_end_of_turn_volatiles(&state.side_one) || has_end_of_turn_volatiles(&state.side_two) {
        end_of_turn_volatiles(state, sides, switched_in, incoming_instructions);
    }

    if has_timed_side_conditions(&state.side_one) || has_timed_side_conditions(&state.side_two) {
        end_of_turn_side_conditions(state, sides, incoming_instructions);
    }

    // Trick Room decrement / dissipation
    if state.trick_room.turns_remaining > 0 && state.trick_room.active {
        incoming_instructions
            .instruction_list
            .push(Instruction::DecrementTrickRoomTurnsRemaining);
        state.trick_room.turns_remaining -= 1;
        if state.trick_room.turns_remaining == 0 {
            incoming_instructions
                .instruction_list
                .push(Instruction::ToggleTrickRoom(ToggleTrickRoomInstruction {
                    currently_active: true,
                    new_trickroom_turns_remaining: 0,
                    previous_trickroom_turns_remaining: 0,
                }));
            state.trick_room.active = false;
        }
    }

    if state.terrain.terrain_type != Terrain::NONE {
        end_of_turn_terrain(state, sides, incoming_instructions);
    }

    // ability/item end-of-turn effects
    for side_ref in sides {
        let active_pkmn = state.get_side_immutable(side_ref).get_active_immutable();
        if !is_end_of_turn_ability(active_pkmn.ability) || active_pkmn.hp == 0 {
            continue;
        }
        ability_end_of_turn(
            state,
            side_ref,
            switched_in[*side_ref as usize],
            &mut incoming_instructions,
        );
    }

    for side_ref in sides {
        let active_pkmn = state.get_side_immutable(side_ref).get_active_immutable();
        if !is_end_of_turn_item(active_pkmn.item) || active_pkmn.hp == 0 {
            continue;
        }
        item_end_of_turn(state, side_ref, &mut incoming_instructions);
    }
}

fn will_be_hurt_by_bad_dreams(state: &State, side_ref: &SideReference) -> bool {
    let (side, other_side) = state.get_both_sides_immutable(side_ref);
    let opponent = other_side.get_active_immutable();
    opponent.ability == Abilities::BADDREAMS
        && opponent.hp > 0
        && side.get_active_immutable().ability != Abilities::MAGICGUARD
}

#[cfg(not(feature = "gen4"))]
fn tick_taunt_or_encore(
    side: &mut Side,
    side_ref: &SideReference,
    volatile_status: PokemonVolatileStatus,
    instructions: &mut StateInstructions,
) -> bool {
    let encored_move_has_no_pp = volatile_status == PokemonVolatileStatus::ENCORE
        && match side.last_used_move {
            LastUsedMove::Move(move_index) => {
                side.get_active_immutable().moves[&move_index].pp <= 0
            }
            _ => false,
        };
    let duration = if volatile_status == PokemonVolatileStatus::TAUNT {
        &mut side.volatile_status_durations.taunt
    } else {
        &mut side.volatile_status_durations.encore
    };
    let has_expired = *duration >= 2 || encored_move_has_no_pp;
    let amount = if has_expired { -1 * *duration } else { 1 };
    *duration += amount;

    if has_expired {
        side.volatile_statuses.remove(&volatile_status);
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status,
                },
            ));
    }
    if amount != 0 {
        instructions
            .instruction_list
            .push(Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref: *side_ref,
                    volatile_status,
                    amount,
                },
            ));
    }
    has_expired
}

#[cfg(not(feature = "gen4"))]
fn extend_taunt_or_encore_if_target_has_moved(
    state: &mut State,
    choice: &Choice,
    defender_choice: &Choice,
    target_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let was_bounced = choice
        .volatile_status
        .as_ref()
        .map_or(false, |v| v.target == MoveTarget::User);
    let affected_side_ref = if was_bounced {
        target_side_ref.get_other_side()
    } else {
        *target_side_ref
    };
    if !was_bounced
        && (choice.first_move
            || (choice.move_id == Choices::TAUNT
                && defender_choice.category == MoveCategory::Switch))
    {
        return;
    }
    let volatile_status = match instructions.instruction_list.last() {
        Some(Instruction::ApplyVolatileStatus(i)) if i.side_ref == affected_side_ref => {
            i.volatile_status
        }
        _ => return,
    };
    if !matches!(
        volatile_status,
        PokemonVolatileStatus::TAUNT | PokemonVolatileStatus::ENCORE
    ) {
        return;
    }
    let instruction =
        Instruction::ChangeVolatileStatusDuration(ChangeVolatileStatusDurationInstruction {
            side_ref: affected_side_ref,
            volatile_status,
            amount: -1,
        });
    state.apply_one_instruction(&instruction);
    instructions.instruction_list.push(instruction);
}

fn is_choice_locked_into_other_move(pokemon: &Pokemon, move_id: Choices) -> bool {
    is_choice_item(pokemon.item)
        && pokemon.moves.into_iter().any(|m| m.disabled)
        && !pokemon
            .moves
            .into_iter()
            .any(|m| m.id == move_id && !m.disabled)
}

fn lock_moves_from_choice_item_or_ability(
    state: &mut State,
    side_ref: &SideReference,
    choice: &Choice,
    instructions: &mut StateInstructions,
) {
    let active = state.get_side_immutable(side_ref).get_active_immutable();
    if is_choice_item(active.item) || active.ability == Abilities::GORILLATACTICS {
        disable_other_moves(state, side_ref, &choice.move_id, instructions);
    }
}

fn disable_other_moves(
    state: &mut State,
    side_ref: &SideReference,
    move_id: &Choices,
    instructions: &mut StateInstructions,
) {
    let active = state.get_side(side_ref).get_active();
    for move_index in [
        PokemonMoveIndex::M0,
        PokemonMoveIndex::M1,
        PokemonMoveIndex::M2,
        PokemonMoveIndex::M3,
    ] {
        let pokemon_move = &mut active.moves[&move_index];
        if &pokemon_move.id != move_id && !pokemon_move.disabled {
            pokemon_move.disabled = true;
            instructions
                .instruction_list
                .push(Instruction::DisableMove(DisableMoveInstruction {
                    side_ref: *side_ref,
                    move_index,
                }));
        }
    }
}

#[cfg(any(feature = "gen4", feature = "gen5"))]
const CRIT_CHANCE_STAGE_TWO: f32 = 1.0 / 4.0;
#[cfg(not(any(feature = "gen4", feature = "gen5")))]
const CRIT_CHANCE_STAGE_TWO: f32 = 1.0 / 2.0;

fn crit_chance(choice: &Choice, attacker_item: Items) -> f32 {
    let has_crit_item = attacker_item == Items::SCOPELENS;
    match (choice.move_id.increased_crit_ratio(), has_crit_item) {
        (true, true) => CRIT_CHANCE_STAGE_TWO,
        (true, false) | (false, true) => 1.0 / 8.0,
        (false, false) => BASE_CRIT_CHANCE,
    }
}

fn change_meloetta_forme(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let active = state.get_side(side_ref).get_active();
    let (new_id, new_types) = match active.id {
        PokemonName::MELOETTA => (
            PokemonName::MELOETTAPIROUETTE,
            (PokemonType::NORMAL, PokemonType::FIGHTING),
        ),
        PokemonName::MELOETTAPIROUETTE => (
            PokemonName::MELOETTA,
            (PokemonType::NORMAL, PokemonType::PSYCHIC),
        ),
        _ => return,
    };
    if active.hp <= 0 {
        return;
    }
    instructions
        .instruction_list
        .push(Instruction::FormeChange(FormeChangeInstruction {
            side_ref: *side_ref,
            name_change: new_id as i16 - active.id as i16,
        }));
    active.id = new_id;
    active.recalculate_stats(side_ref, instructions);
    let change_type = Instruction::ChangeType(ChangeType {
        side_ref: *side_ref,
        new_types,
        old_types: active.types,
    });
    active.types = new_types;
    instructions.instruction_list.push(change_type);
}

fn chance_to_snap_out_of_confusion(
    state: &State,
    attacking_side_ref: &SideReference,
    choice: &Choice,
) -> f32 {
    let attacking_side = state.get_side_immutable(attacking_side_ref);
    if !attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CONFUSION)
        || choice.sleep_talk_move
        || cannot_use_move(state, choice, attacking_side_ref)
    {
        return 0.0;
    }
    let active = attacking_side.get_active_immutable();
    if active.hp <= 0
        || active.status == PokemonStatus::FREEZE
        || (active.status == PokemonStatus::SLEEP && choice.move_id != Choices::SLEEPTALK)
    {
        return 0.0;
    }
    match attacking_side.volatile_status_durations.confusion {
        0 => 0.0,
        1 => 1.0 / 4.0,
        2 => 1.0 / 3.0,
        3 => 1.0 / 2.0,
        _ => 1.0,
    }
}

fn lift_substitute_if_ignored(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    !cfg!(any(feature = "gen4", feature = "gen5"))
        && (choice.flags.sound
            || state
                .get_side_immutable(attacking_side_ref)
                .get_active_immutable()
                .ability
                == Abilities::INFILTRATOR)
        && state
            .get_side(&attacking_side_ref.get_other_side())
            .volatile_statuses
            .remove_with_check(&PokemonVolatileStatus::SUBSTITUTE)
}

fn is_halved_at_full_hp(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let defender = defending_side.get_active_immutable();
    defender.hp == defender.maxhp
        && matches!(
            defender.ability,
            Abilities::MULTISCALE | Abilities::SHADOWSHIELD
        )
        && !ignores_target_ability(
            attacking_side.get_active_immutable(),
            choice,
            &defender.ability,
        )
}

fn run_move(
    state: &mut State,
    attacking_side: SideReference,
    mut instructions: StateInstructions,
    keep_len: usize,
    hit_count: i8,
    does_damage: bool,
    damage_amount: i16,
    choice: &mut Choice,
    defender_choice: &Choice,
    final_instructions: &mut dyn BranchOutput,
) {
    let hit_count = if does_damage {
        hit_count
    } else {
        hit_count.min(1)
    };
    let mut attacker_is_alive = true;
    let mut hit_sub = false;
    #[cfg(any(feature = "gen9", feature = "champions"))]
    let field_before_move =
        boosting_field_is_present(state).then(|| instructions.instruction_list.len());
    let halved_at_full_hp = hit_count > 1 && is_halved_at_full_hp(state, choice, &attacking_side);
    for hit in 0..hit_count {
        let damage_amount =
            if halved_at_full_hp && !is_halved_at_full_hp(state, choice, &attacking_side) {
                damage_amount.saturating_mul(2)
            } else {
                damage_amount
            };
        #[cfg(feature = "fuzz")]
        let damage_amount =
            fuzz_hooks::hit_damage(attacking_side, choice.move_id, hit, damage_amount);

        if does_damage {
            hit_sub = generate_instructions_from_damage(
                state,
                choice,
                damage_amount,
                &attacking_side,
                &mut instructions,
            );
            if attacker_is_alive
                && state
                    .get_side_immutable(&attacking_side)
                    .get_active_immutable()
                    .hp
                    <= 0
            {
                attacker_is_alive = false;
                soulheart_after_indirect_faint(state, &attacking_side, &mut instructions);
            }
        } else if !choice.blocked && choice.move_id.has_effect_after_hit() {
            choice_after_damage_hit(state, choice, &attacking_side, &mut instructions, false);
        }
        if let Some(side_condition) = choice.side_condition.as_ref().filter(|_| {
            let (user_side, target_side) = state.get_both_sides_immutable(&attacking_side);
            attacker_is_alive || user_can_finish_move(user_side, target_side)
        }) {
            generate_instructions_from_side_conditions(
                state,
                side_condition,
                &attacking_side,
                &mut instructions,
            );
        }
        if !choice.blocked {
            choice_hazard_clear(state, &choice, &attacking_side, &mut instructions);
        }
        let lifted_substitute = (choice.volatile_status.is_some() || choice.status.is_some())
            && lift_substitute_if_ignored(state, choice, &attacking_side);
        if let Some(volatile_status) = choice
            .volatile_status
            .as_ref()
            .filter(|v| !(hit_sub && v.target == MoveTarget::Opponent))
        {
            get_instructions_from_volatile_statuses(
                state,
                &choice,
                volatile_status,
                &attacking_side,
                &mut instructions,
            );
        }
        #[cfg(not(feature = "gen4"))]
        if matches!(choice.move_id, Choices::TAUNT | Choices::ENCORE) {
            extend_taunt_or_encore_if_target_has_moved(
                state,
                choice,
                defender_choice,
                &attacking_side.get_other_side(),
                &mut instructions,
            );
        }
        if let Some(status) = &choice.status {
            get_instructions_from_status_of_move(
                state,
                choice,
                status,
                &attacking_side,
                &mut instructions,
                hit_sub,
            );
        }
        if lifted_substitute {
            state
                .get_side(&attacking_side.get_other_side())
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
        }
        if let Some(heal) = &choice.heal {
            get_instructions_from_heal(state, heal, &attacking_side, &mut instructions);
        }
        if hit + 1 < hit_count {
            for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
                if state.get_side(&side_ref).get_active().hp > 0 {
                    berry_end_of_turn(state, &side_ref, &mut instructions);
                }
            }
        }
    } // end multi-hit
    if does_damage && damage_amount > 0 && !hit_sub {
        steal_items_after_move(state, choice, &attacking_side, &mut instructions);
    }
    #[cfg(any(feature = "gen9", feature = "champions"))]
    if let Some(first_new_instruction) = field_before_move {
        end_field_abilities_after_change(state, first_new_instruction, &mut instructions);
    }

    // this is wrong, but I am deciding it is good enough for this engine (for now)
    // each multi-hit move should trigger a chance for a secondary effect,
    // but the way this engine was structured makes it difficult to implement
    // without some performance hits.

    let boosts_start = instructions.instruction_list.len();
    if let Some(boost) = &choice.boost {
        let lifted_substitute = boost.target == MoveTarget::Opponent
            && lift_substitute_if_ignored(state, choice, &attacking_side);
        get_instructions_from_boosts(state, boost, &attacking_side, &mut instructions);
        if lifted_substitute {
            state
                .get_side(&attacking_side.get_other_side())
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
        }
    }

    if matches!(
        choice.move_id,
        Choices::SWORDSDANCE
            | Choices::DRAGONDANCE
            | Choices::QUIVERDANCE
            | Choices::VICTORYDANCE
            | Choices::FEATHERDANCE
    ) && !choice.blocked
        && instructions.instruction_list.len() > boosts_start
    {
        let dancer_side_ref = attacking_side.get_other_side();
        let dancer = state
            .get_side_immutable(&dancer_side_ref)
            .get_active_immutable();
        if dancer.ability == Abilities::DANCER
            && dancer.hp > 0
            && !matches!(dancer.status, PokemonStatus::SLEEP | PokemonStatus::FREEZE)
            && !is_choice_locked_into_other_move(dancer, choice.move_id)
        {
            if let Some(boost) = &choice.boost {
                get_instructions_from_boosts(state, boost, &dancer_side_ref, &mut instructions);
            }
        }
    }

    if choice.move_id == Choices::RELICSONG && !choice.blocked && does_damage {
        change_meloetta_forme(state, &attacking_side, &mut instructions);
    }

    if !does_damage {
        let applied_len = instructions.instruction_list.len();
        start_truant(state, &attacking_side, choice, &mut instructions);
        for instruction in instructions.instruction_list[applied_len..].iter() {
            state.apply_one_instruction(instruction);
        }
    }

    if choice.blocked {
        let applied_len = instructions.instruction_list.len();
        end_interrupted_locked_move(state, &attacking_side, &mut instructions);
        for instruction in instructions.instruction_list[applied_len..].iter() {
            state.apply_one_instruction(instruction);
        }
        if let Some(crash_fraction) = choice.crash {
            take_crash_damage(state, crash_fraction, &attacking_side, &mut instructions);
        }
    }

    if choice.flags.drag
        && state
            .get_side_immutable(&attacking_side.get_other_side())
            .get_active_immutable()
            .ability
            != Abilities::GUARDDOG
    {
        let Some(secondaries) = &choice.secondaries else {
            get_instructions_from_drag(
                state,
                &choice,
                &attacking_side,
                instructions,
                keep_len,
                final_instructions,
            );
            return;
        };

        let mut branches: Vec<StateInstructions> = vec![];
        get_instructions_from_secondaries(
            state,
            &choice,
            secondaries,
            &attacking_side,
            instructions,
            keep_len,
            hit_sub,
            &mut branches,
        );
        for branch in branches {
            for instruction in branch.instruction_list[keep_len..].iter() {
                state.apply_one_instruction(instruction);
            }
            get_instructions_from_drag(
                state,
                &choice,
                &attacking_side,
                branch,
                keep_len,
                final_instructions,
            );
        }
        return;
    }

    // Only entered if the move causes a switch-out
    // U-turn, Volt Switch, Baton Pass, etc.
    // This deals with a bunch of flags that are required for the next turn to run properly
    if choice.flags.pivot && survives_own_secondaries(state, choice, &attacking_side) {
        let is_bounced =
            choice.move_id == Choices::PARTINGSHOT && choice.target == MoveTarget::User;
        let pivoting_side = if is_bounced {
            attacking_side.get_other_side()
        } else {
            attacking_side
        };
        let saves_second_move = choice.first_move && !is_bounced;
        match pivoting_side {
            SideReference::SideOne => {
                if state.side_one.visible_alive_pkmn() > 1 {
                    if choice.move_id == Choices::BATONPASS {
                        state.side_one.baton_passing = !state.side_one.baton_passing;
                        instructions
                            .instruction_list
                            .push(Instruction::ToggleBatonPassing(
                                ToggleBatonPassingInstruction {
                                    side_ref: SideReference::SideOne,
                                },
                            ));
                    } else if choice.move_id == Choices::SHEDTAIL {
                        state.side_one.shed_tailing = !state.side_one.shed_tailing;
                        instructions
                            .instruction_list
                            .push(Instruction::ToggleShedTailing(
                                ToggleShedTailingInstruction {
                                    side_ref: SideReference::SideOne,
                                },
                            ));
                    }
                    state.side_one.force_switch = !state.side_one.force_switch;
                    instructions
                        .instruction_list
                        .push(Instruction::ToggleSideOneForceSwitch);

                    if saves_second_move && state.side_two.get_active_immutable().hp > 0 {
                        instructions.instruction_list.push(
                            Instruction::SetSideTwoMoveSecondSwitchOutMove(
                                SetSecondMoveSwitchOutMoveInstruction {
                                    new_choice: defender_choice.move_id,
                                    previous_choice: state
                                        .side_two
                                        .switch_out_move_second_saved_move,
                                },
                            ),
                        );
                        state.side_two.switch_out_move_second_saved_move = defender_choice.move_id;
                    } else {
                        instructions.instruction_list.push(
                            Instruction::SetSideTwoMoveSecondSwitchOutMove(
                                SetSecondMoveSwitchOutMoveInstruction {
                                    new_choice: Choices::NONE,
                                    previous_choice: state
                                        .side_two
                                        .switch_out_move_second_saved_move,
                                },
                            ),
                        );
                        state.side_two.switch_out_move_second_saved_move = Choices::NONE;
                    }
                }
            }
            SideReference::SideTwo => {
                if state.side_two.visible_alive_pkmn() > 1 {
                    if choice.move_id == Choices::BATONPASS {
                        state.side_two.baton_passing = !state.side_two.baton_passing;
                        instructions
                            .instruction_list
                            .push(Instruction::ToggleBatonPassing(
                                ToggleBatonPassingInstruction {
                                    side_ref: SideReference::SideTwo,
                                },
                            ));
                    } else if choice.move_id == Choices::SHEDTAIL {
                        state.side_two.shed_tailing = !state.side_two.shed_tailing;
                        instructions
                            .instruction_list
                            .push(Instruction::ToggleShedTailing(
                                ToggleShedTailingInstruction {
                                    side_ref: SideReference::SideTwo,
                                },
                            ));
                    }
                    state.side_two.force_switch = !state.side_two.force_switch;
                    instructions
                        .instruction_list
                        .push(Instruction::ToggleSideTwoForceSwitch);

                    if saves_second_move && state.side_one.get_active_immutable().hp > 0 {
                        instructions.instruction_list.push(
                            Instruction::SetSideOneMoveSecondSwitchOutMove(
                                SetSecondMoveSwitchOutMoveInstruction {
                                    new_choice: defender_choice.move_id,
                                    previous_choice: state
                                        .side_one
                                        .switch_out_move_second_saved_move,
                                },
                            ),
                        );
                        state.side_one.switch_out_move_second_saved_move = defender_choice.move_id;
                    } else {
                        instructions.instruction_list.push(
                            Instruction::SetSideOneMoveSecondSwitchOutMove(
                                SetSecondMoveSwitchOutMoveInstruction {
                                    new_choice: Choices::NONE,
                                    previous_choice: state
                                        .side_one
                                        .switch_out_move_second_saved_move,
                                },
                            ),
                        );
                        state.side_one.switch_out_move_second_saved_move = Choices::NONE;
                    }
                }
            }
        }
    }

    if let Some(secondaries_vec) = &choice.secondaries {
        let target_is_protected = hit_sub
            || state
                .get_side_immutable(&attacking_side.get_other_side())
                .get_active_immutable()
                .item
                == Items::COVERTCLOAK;
        get_instructions_from_secondaries(
            state,
            &choice,
            secondaries_vec,
            &attacking_side,
            instructions,
            keep_len,
            target_is_protected,
            final_instructions,
        );
    } else {
        final_instructions.push_and_unwind_to(state, instructions, keep_len);
    }
}

fn after_move_finish(state: &mut State, final_instructions: &mut Vec<StateInstructions>) {
    for state_instructions in final_instructions.iter_mut() {
        state.apply_instructions(&state_instructions.instruction_list);
        after_move_finish_applied(state, state_instructions);
        state.reverse_instructions(&state_instructions.instruction_list);
    }
}

fn activate_unburden(
    state: &mut State,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side(&side_ref);
    let active = side.get_active_immutable();
    if active.ability != Abilities::UNBURDEN
        || side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::UNBURDEN)
    {
        return;
    }
    for instruction in instructions.instruction_list.iter().rev() {
        match instruction {
            Instruction::Switch(i) if i.side_ref == side_ref => return,
            Instruction::ChangeItem(i)
                if i.side_ref == side_ref && i.current_item != Items::NONE =>
            {
                side.volatile_statuses
                    .insert(PokemonVolatileStatus::UNBURDEN);
                instructions
                    .instruction_list
                    .push(Instruction::ApplyVolatileStatus(
                        ApplyVolatileStatusInstruction {
                            side_ref,
                            volatile_status: PokemonVolatileStatus::UNBURDEN,
                        },
                    ));
                return;
            }
            _ => {}
        }
    }
}

fn survives_own_secondaries(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    let attacker = state
        .get_side_immutable(attacking_side_ref)
        .get_active_immutable();
    let mut remaining_hp = attacker.hp;
    for secondary in choice.secondaries.iter().flatten() {
        if let (MoveTarget::User, Effect::Heal(amount)) = (&secondary.target, &secondary.effect) {
            if *amount < 0.0 {
                remaining_hp += truncate_hp(amount * attacker.maxhp as f32);
            }
        }
    }
    remaining_hp > 0
}

fn use_white_herb(
    state: &mut State,
    side_ref: SideReference,
    state_instructions: &mut StateInstructions,
) {
    let side = state.get_side(&side_ref);
    if side.get_active_immutable().item == Items::WHITEHERB
        && side.reset_negative_boosts(side_ref, state_instructions)
    {
        side.get_active().item = Items::NONE;
        state_instructions
            .instruction_list
            .push(Instruction::ChangeItem(ChangeItemInstruction {
                side_ref,
                current_item: Items::WHITEHERB,
                new_item: Items::NONE,
            }));
    }
}

fn after_move_finish_applied(state: &mut State, state_instructions: &mut StateInstructions) {
    // check if anybody has negative boosts and a whiteherb
    // if so, consume the item and set the boosts to 0
    for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
        let active = state.get_side_immutable(&side_ref).get_active_immutable();
        match active.item {
            Items::NONE => {}
            Items::WHITEHERB => use_white_herb(state, side_ref, state_instructions),
            Items::ELECTRICSEED | Items::GRASSYSEED | Items::MISTYSEED | Items::PSYCHICSEED => {
                use_terrain_seed(state, &side_ref, state_instructions)
            }
            _ => {
                if active.hp > 0 {
                    berry_end_of_turn(state, &side_ref, state_instructions);
                }
            }
        }
        activate_unburden(state, side_ref, state_instructions);
    }
}

fn switched_in_this_turn(state: &State, side_ref: &SideReference) -> bool {
    let waiting_on_other_side = state
        .get_side_immutable(&side_ref.get_other_side())
        .force_switch;
    waiting_on_other_side
        && state.use_last_used_move
        && state
            .get_side_immutable(side_ref)
            .switch_out_move_second_saved_move
            == Choices::NONE
        && matches!(
            state.get_side_immutable(side_ref).last_used_move,
            LastUsedMove::Switch(_)
        )
}

fn handle_both_moves(
    state: &mut State,
    first_move_side_choice: &mut Choice,
    second_move_side_choice: &mut Choice,
    first_move_side_ref: SideReference,
    incoming_instructions: StateInstructions,
    state_instructions_vec: &mut Vec<StateInstructions>,
    branch_on_damage: bool,
    skip_end_of_turn: bool,
) {
    let gas_holder = neutralizing_gas_holder(state);
    let mut first_move_instructions = Vec::with_capacity(4);
    generate_instructions_from_move(
        state,
        first_move_side_choice,
        second_move_side_choice,
        first_move_side_ref,
        incoming_instructions,
        &mut first_move_instructions,
        branch_on_damage,
    );
    second_move_side_choice.first_move = false;
    let second_move_side_ref = first_move_side_ref.get_other_side();
    let entry_conditions = MoveEntryConditions::from_state(state, &second_move_side_ref);
    let mut switched_in = [
        switched_in_this_turn(state, &SideReference::SideOne),
        switched_in_this_turn(state, &SideReference::SideTwo),
    ];
    switched_in[first_move_side_ref as usize] |=
        first_move_side_choice.category == MoveCategory::Switch;
    switched_in[second_move_side_ref as usize] |=
        second_move_side_choice.category == MoveCategory::Switch;
    let mut unfinished_lens = BranchLens::new();
    for i in state_instructions_vec.iter() {
        unfinished_lens.push(i.instruction_list.len());
    }
    let mut end_of_turn_output = EndOfTurnOutput {
        unfinished_lens,
        out: state_instructions_vec,
        first_move_side_ref,
        skip_end_of_turn,
        switched_in,
        neutralizing_gas_holder: None,
    };
    let mut remaining_instructions = first_move_instructions.into_iter().peekable();
    while let Some(mut state_instruction) = remaining_instructions.next() {
        state.apply_instructions(&state_instruction.instruction_list);
        after_move_finish_applied(state, &mut state_instruction);
        restart_ability_if_neutralizing_gas_ended(state, gas_holder, &mut state_instruction);
        end_of_turn_output.neutralizing_gas_holder = neutralizing_gas_holder(state);
        let applied_len = state_instruction.instruction_list.len();
        let mut cloned_choice;
        let choice = if remaining_instructions.peek().is_some() {
            cloned_choice = second_move_side_choice.clone(); // this clone is needed because the choice may be modified in this loop
            &mut cloned_choice
        } else {
            &mut *second_move_side_choice
        };
        generate_instructions_from_move_with_applied_prefix(
            state,
            &entry_conditions,
            choice,
            first_move_side_choice,
            second_move_side_ref,
            state_instruction,
            applied_len,
            &mut end_of_turn_output,
            branch_on_damage,
        );
    }
}

fn change_ogerpon_forme(
    state: &mut State,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    let active = state.get_side(&side_ref).get_active();
    let (new_id, new_ability) = match active.id {
        PokemonName::OGERPON => (PokemonName::OGERPONTEALTERA, Abilities::EMBODYASPECTTEAL),
        PokemonName::OGERPONWELLSPRING => (
            PokemonName::OGERPONWELLSPRINGTERA,
            Abilities::EMBODYASPECTWELLSPRING,
        ),
        PokemonName::OGERPONHEARTHFLAME => (
            PokemonName::OGERPONHEARTHFLAMETERA,
            Abilities::EMBODYASPECTHEARTHFLAME,
        ),
        PokemonName::OGERPONCORNERSTONE => (
            PokemonName::OGERPONCORNERSTONETERA,
            Abilities::EMBODYASPECTCORNERSTONE,
        ),
        _ => return,
    };
    let forme_instructions = [
        Instruction::FormeChange(FormeChangeInstruction {
            side_ref,
            name_change: new_id as i16 - active.id as i16,
        }),
        Instruction::ChangeAbility(ChangeAbilityInstruction {
            side_ref,
            ability_change: new_ability as i16 - active.ability as i16,
        }),
        Instruction::ChangeBaseAbility(ChangeAbilityInstruction {
            side_ref,
            ability_change: new_ability as i16 - active.base_ability as i16,
        }),
    ];
    for instruction in forme_instructions {
        state.apply_one_instruction(&instruction);
        instructions.instruction_list.push(instruction);
    }
    ability_on_switch_in(state, &side_ref, instructions);
}

fn run_mega_evolutions(
    state: &mut State,
    s1_mega: bool,
    s2_mega: bool,
    incoming_instructions: &mut StateInstructions,
) {
    match (s1_mega, s2_mega) {
        (true, true) => {
            let s1_speed = get_effective_speed(state, &SideReference::SideOne);
            let s2_speed = get_effective_speed(state, &SideReference::SideTwo);

            // technically missing a branch if s1_speed == s2_speed,
            // but practically this is rare enough for me to not care
            if s1_speed > s2_speed {
                mega_evolve(state, SideReference::SideOne, incoming_instructions);
                mega_evolve(state, SideReference::SideTwo, incoming_instructions);
            } else {
                mega_evolve(state, SideReference::SideTwo, incoming_instructions);
                mega_evolve(state, SideReference::SideOne, incoming_instructions);
            }
        }
        (true, false) => {
            mega_evolve(state, SideReference::SideOne, incoming_instructions);
        }
        (false, true) => {
            mega_evolve(state, SideReference::SideTwo, incoming_instructions);
        }
        (false, false) => {}
    }
}

fn mega_evolve(state: &mut State, side_ref: SideReference, instructions: &mut StateInstructions) {
    let side = state.get_side(&side_ref);
    let active_pkmn = side.get_active();

    // assumes that you can mega-evolve if this function is called
    let mega_evolve_data = active_pkmn
        .id
        .mega_evolve_target(active_pkmn.item)
        .unwrap_or_else(|| {
            panic!(
                "cannot mega evolve {:?} with {:?}",
                active_pkmn.id, active_pkmn.item
            )
        });

    // change id
    instructions
        .instruction_list
        .push(Instruction::FormeChange(FormeChangeInstruction {
            side_ref,
            name_change: mega_evolve_data.id as i16 - active_pkmn.id as i16,
        }));
    active_pkmn.id = mega_evolve_data.id;

    // change stats
    active_pkmn.recalculate_stats(&side_ref, instructions);

    // change ability / base_ability
    // base_ability is used to revert a pokemon's ability when it switches out
    // so it also needs to be changed if the mega evolution changes the pokemon's ability
    if mega_evolve_data.ability != active_pkmn.ability {
        instructions
            .instruction_list
            .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref,
                ability_change: mega_evolve_data.ability as i16 - active_pkmn.ability as i16,
            }));
        active_pkmn.ability = mega_evolve_data.ability;
    }
    if mega_evolve_data.ability != active_pkmn.base_ability {
        instructions
            .instruction_list
            .push(Instruction::ChangeBaseAbility(ChangeAbilityInstruction {
                side_ref,
                ability_change: mega_evolve_data.ability as i16 - active_pkmn.base_ability as i16,
            }));
        active_pkmn.base_ability = mega_evolve_data.ability;
    }

    // change type
    if mega_evolve_data.types != active_pkmn.types {
        instructions
            .instruction_list
            .push(Instruction::ChangeType(ChangeType {
                side_ref,
                new_types: mega_evolve_data.types,
                old_types: active_pkmn.types,
            }));
        active_pkmn.types = mega_evolve_data.types;
    }

    instructions
        .instruction_list
        .push(Instruction::ToggleMegaEvolved(
            ToggleMegaEvolvedInstruction { side_ref },
        ));
    active_pkmn.mega_evolved = true;

    // ability on switch in
    ability_on_switch_in(state, &side_ref, instructions);
}

pub fn generate_instructions_for_bss_team_preview(
    state: &mut State,
    side_one_move: (PokemonIndex, PokemonIndex, PokemonIndex),
    side_two_move: (PokemonIndex, PokemonIndex, PokemonIndex),
) -> Vec<StateInstructions> {
    let mut state_instructions: StateInstructions = StateInstructions::default();
    let should_last_used_move = state.use_last_used_move;

    // run the switches
    for (side_ref, move_choice) in [
        (SideReference::SideOne, side_one_move),
        (SideReference::SideTwo, side_two_move),
    ] {
        let side = state.get_side(&side_ref);
        state_instructions
            .instruction_list
            .push(Instruction::Switch(SwitchInstruction {
                side_ref,
                previous_index: side.active_index,
                next_index: move_choice.0,
            }));
        if should_last_used_move {
            state_instructions
                .instruction_list
                .push(Instruction::SetLastUsedMove(SetLastUsedMoveInstruction {
                    side_ref,
                    last_used_move: LastUsedMove::Switch(move_choice.0),
                    previous_last_used_move: side.last_used_move,
                }));
            side.last_used_move = LastUsedMove::Switch(move_choice.0);
        }
        side.active_index = move_choice.0;
    }

    let pkmn_speed_order = if get_effective_speed(state, &SideReference::SideOne)
        > get_effective_speed(state, &SideReference::SideTwo)
    {
        vec![SideReference::SideOne, SideReference::SideTwo]
    } else {
        vec![SideReference::SideTwo, SideReference::SideOne]
    };

    for side_ref in pkmn_speed_order.iter() {
        ability_on_switch_in(state, side_ref, &mut state_instructions);
        item_on_switch_in(state, side_ref, &mut state_instructions);
    }
    state.reverse_instructions(&state_instructions.instruction_list);

    // after this point the instructions are reversed,
    // so the state does not need to be modified to reflect the additional instructions added

    // faint the pkmn that were not selected
    for (side_ref, move_choice) in [
        (SideReference::SideOne, side_one_move),
        (SideReference::SideTwo, side_two_move),
    ] {
        let pkmn_indices = [move_choice.0, move_choice.1, move_choice.2];
        let mut pkmn_iter = state.get_side_immutable(&side_ref).pokemon.into_iter();
        while let Some(_) = pkmn_iter.next() {
            if !pkmn_indices.contains(&pkmn_iter.pokemon_index) {
                state_instructions
                    .instruction_list
                    .push(Instruction::TeamPreviewFaintIndex(
                        side_ref,
                        pkmn_iter.pokemon_index,
                    ));
            }
        }
    }

    state_instructions
        .instruction_list
        .push(Instruction::ToggleTeamPreview);

    vec![state_instructions]
}

pub fn generate_instructions_from_move_pair(
    state: &mut State,
    side_one_move: &MoveChoice,
    side_two_move: &MoveChoice,
    branch_on_damage: bool,
) -> Vec<StateInstructions> {
    #[cfg(feature = "bss")]
    if state.team_preview {
        let (s1_lead, s1_reserve_1, s1_reserve_2) = match side_one_move {
            MoveChoice::TeamPreview(a, b, c) => (*a, *b, *c),
            _ => panic!("Side one move is not a team preview"),
        };
        let (s2_lead, s2_reserve_1, s2_reserve_2) = match side_two_move {
            MoveChoice::TeamPreview(a, b, c) => (*a, *b, *c),
            _ => panic!("Side two move is not a team preview"),
        };
        return generate_instructions_for_bss_team_preview(
            state,
            (s1_lead, s1_reserve_1, s1_reserve_2),
            (s2_lead, s2_reserve_1, s2_reserve_2),
        );
    }

    let mut side_one_choice;
    let mut s1_tera = false;
    let mut s1_mega = false;
    let mut s1_replacing_fainted_pkmn = false;
    match side_one_move {
        MoveChoice::Switch(switch_id) => {
            if state.side_one.get_active().hp == 0 {
                s1_replacing_fainted_pkmn = true;
            }
            side_one_choice = Choice::default();
            side_one_choice.switch_id = *switch_id;
            side_one_choice.category = MoveCategory::Switch;
        }
        MoveChoice::Move(move_index) => {
            side_one_choice = state.side_one.get_active().moves[move_index].choice.clone();
            side_one_choice.move_index = *move_index;
        }
        MoveChoice::MoveTera(move_index) => {
            side_one_choice = state.side_one.get_active().moves[move_index].choice.clone();
            side_one_choice.move_index = *move_index;
            s1_tera = true;
        }
        MoveChoice::MoveMega(move_index) => {
            side_one_choice = state.side_one.get_active().moves[move_index].choice.clone();
            side_one_choice.move_index = *move_index;
            s1_mega = true;
        }
        MoveChoice::TeamPreview(_, _, _) => {
            panic!("Team preview should not be handled in generate_instructions_from_move_pair");
        }
        MoveChoice::None => {
            side_one_choice = Choice::default();
        }
    }

    let mut side_two_choice;
    let mut s2_replacing_fainted_pkmn = false;
    let mut s2_tera = false;
    let mut s2_mega = false;
    match side_two_move {
        MoveChoice::Switch(switch_id) => {
            if state.side_two.get_active().hp == 0 {
                s2_replacing_fainted_pkmn = true;
            }
            side_two_choice = Choice::default();
            side_two_choice.switch_id = *switch_id;
            side_two_choice.category = MoveCategory::Switch;
        }
        MoveChoice::Move(move_index) => {
            side_two_choice = state.side_two.get_active().moves[move_index].choice.clone();
            side_two_choice.move_index = *move_index;
        }
        MoveChoice::MoveTera(move_index) => {
            side_two_choice = state.side_two.get_active().moves[move_index].choice.clone();
            side_two_choice.move_index = *move_index;
            s2_tera = true;
        }
        MoveChoice::MoveMega(move_index) => {
            side_two_choice = state.side_two.get_active().moves[move_index].choice.clone();
            side_two_choice.move_index = *move_index;
            s2_mega = true;
        }
        MoveChoice::TeamPreview(_, _, _) => {
            panic!("Team preview should not be handled in generate_instructions_from_move_pair");
        }
        MoveChoice::None => {
            side_two_choice = Choice::default();
        }
    }

    let mut state_instructions_vec: Vec<StateInstructions> = Vec::with_capacity(4);
    let mut incoming_instructions: StateInstructions = StateInstructions::default();

    // short-circuit if pursuit hitting a switching target
    // pursuit screws up some assumptions so it's just easier to separate the logic if we detect
    // that pursuit is being used against a switching target
    //
    // normally, the order of operations is:
    //     run switches -> run megas/teras -> run moves
    // however, if pursuit is used against a switching opponent, the order of operations becomes:
    //    run megas/teras -> run pursuit -> run switches
    if side_one_choice.move_id == Choices::PURSUIT
        && side_two_choice.category == MoveCategory::Switch
    {
        get_instructions_from_pursuit_hitting_switching_target(
            state,
            SideReference::SideOne,
            SideReference::SideTwo,
            &mut side_one_choice,
            &mut side_two_choice,
            incoming_instructions,
            &mut state_instructions_vec,
            s1_mega,
            s1_tera,
            branch_on_damage,
        );
        return state_instructions_vec;
    } else if side_two_choice.move_id == Choices::PURSUIT
        && side_one_choice.category == MoveCategory::Switch
    {
        get_instructions_from_pursuit_hitting_switching_target(
            state,
            SideReference::SideTwo,
            SideReference::SideOne,
            &mut side_two_choice,
            &mut side_one_choice,
            incoming_instructions,
            &mut state_instructions_vec,
            s2_mega,
            s2_tera,
            branch_on_damage,
        );
        return state_instructions_vec;
    }

    if let (MoveChoice::Switch(side_one_index), MoveChoice::Switch(side_two_index)) =
        (side_one_move, side_two_move)
    {
        let replacing_fainted = s1_replacing_fainted_pkmn && s2_replacing_fainted_pkmn;
        let (first, tied) = generate_instructions_from_double_switch(
            state,
            *side_one_index,
            *side_two_index,
            SideReference::SideOne,
            replacing_fainted,
            &mut incoming_instructions,
        );
        state.reverse_instructions(&incoming_instructions.instruction_list);
        let mut tied_branch = None;
        if tied {
            let mut instructions = StateInstructions::default();
            let (tied_first, _) = generate_instructions_from_double_switch(
                state,
                *side_one_index,
                *side_two_index,
                SideReference::SideTwo,
                replacing_fainted,
                &mut instructions,
            );
            state.reverse_instructions(&instructions.instruction_list);
            let is_same_outcome = incoming_instructions.instruction_list.len()
                == instructions.instruction_list.len()
                && incoming_instructions
                    .instruction_list
                    .iter()
                    .all(|i| instructions.instruction_list.contains(i))
                && instructions
                    .instruction_list
                    .iter()
                    .all(|i| incoming_instructions.instruction_list.contains(i));
            if !is_same_outcome {
                incoming_instructions.update_percentage(0.5);
                instructions.update_percentage(0.5);
                tied_branch = Some((tied_first, instructions));
            }
        }
        for (first, instructions) in
            std::iter::once((first, incoming_instructions)).chain(tied_branch)
        {
            let (first_choice, second_choice) = match first {
                SideReference::SideOne => (&mut side_one_choice, &mut side_two_choice),
                SideReference::SideTwo => (&mut side_two_choice, &mut side_one_choice),
            };
            handle_both_moves(
                state,
                first_choice,
                second_choice,
                first,
                instructions,
                &mut state_instructions_vec,
                branch_on_damage,
                s1_replacing_fainted_pkmn || s2_replacing_fainted_pkmn,
            );
        }
        return state_instructions_vec;
    }

    // run switches
    if let MoveChoice::Switch(switch_id) = side_one_move {
        generate_instructions_from_switch(
            state,
            *switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );
    }
    if let MoveChoice::Switch(switch_id) = side_two_move {
        generate_instructions_from_switch(
            state,
            *switch_id,
            SideReference::SideTwo,
            &mut incoming_instructions,
        );
    }
    if s1_tera {
        state.side_one.get_active().terastallized = true;
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleTerastallized(
                ToggleTerastallizedInstruction {
                    side_ref: SideReference::SideOne,
                },
            ));
        change_ogerpon_forme(state, SideReference::SideOne, &mut incoming_instructions);
    }
    if s2_tera {
        state.side_two.get_active().terastallized = true;
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleTerastallized(
                ToggleTerastallizedInstruction {
                    side_ref: SideReference::SideTwo,
                },
            ));
        change_ogerpon_forme(state, SideReference::SideTwo, &mut incoming_instructions);
    }

    run_mega_evolutions(state, s1_mega, s2_mega, &mut incoming_instructions);

    modify_choice_priority(&state, &SideReference::SideOne, &mut side_one_choice);
    modify_choice_priority(&state, &SideReference::SideTwo, &mut side_two_choice);

    let applied_len = incoming_instructions.instruction_list.len();
    let order_uses_transformed_speed =
        !cfg!(any(feature = "gen4", feature = "gen5", feature = "gen6"))
            && (s1_tera || s2_tera || s1_mega || s2_mega);

    // reverse instructions because mega-evolving might've added some
    if !order_uses_transformed_speed {
        state.reverse_instructions(&incoming_instructions.instruction_list);
    }
    let order = moves_first(
        &state,
        &side_one_choice,
        &side_two_choice,
        &mut incoming_instructions,
    );
    if order_uses_transformed_speed {
        for instruction in incoming_instructions.instruction_list[..applied_len]
            .iter()
            .rev()
        {
            state.reverse_one_instruction(instruction);
        }
    }

    let skip_end_of_turn = s1_replacing_fainted_pkmn || s2_replacing_fainted_pkmn;
    match order {
        SideMovesFirst::SideOne => {
            handle_both_moves(
                state,
                &mut side_one_choice,
                &mut side_two_choice,
                SideReference::SideOne,
                incoming_instructions,
                &mut state_instructions_vec,
                branch_on_damage,
                skip_end_of_turn,
            );
        }
        SideMovesFirst::SideTwo => {
            handle_both_moves(
                state,
                &mut side_two_choice,
                &mut side_one_choice,
                SideReference::SideTwo,
                incoming_instructions,
                &mut state_instructions_vec,
                branch_on_damage,
                skip_end_of_turn,
            );
        }
        SideMovesFirst::SpeedTie => {
            let mut side_one_moves_first_instruction = incoming_instructions.clone();
            incoming_instructions.update_percentage(0.5);
            side_one_moves_first_instruction.update_percentage(0.5);

            // side_one moves first
            // the choices are cloned because they are modified while generating instructions
            // and side_two moving first needs the originals
            handle_both_moves(
                state,
                &mut side_one_choice.clone(),
                &mut side_two_choice.clone(),
                SideReference::SideOne,
                side_one_moves_first_instruction,
                &mut state_instructions_vec,
                branch_on_damage,
                skip_end_of_turn,
            );

            // side_two moves first
            let mut side_two_moves_first_si = Vec::with_capacity(4);
            handle_both_moves(
                state,
                &mut side_two_choice,
                &mut side_one_choice,
                SideReference::SideTwo,
                incoming_instructions,
                &mut side_two_moves_first_si,
                branch_on_damage,
                skip_end_of_turn,
            );

            // combine both vectors into the final vector
            state_instructions_vec.extend(side_two_moves_first_si);
        }
    }
    state_instructions_vec
}

fn get_instructions_from_pursuit_hitting_switching_target(
    state: &mut State,
    pursuiting_side_ref: SideReference,
    switching_side_ref: SideReference,
    pursuit_choice: &mut Choice,
    switching_choice: &mut Choice,
    mut incoming_instructions: StateInstructions,
    state_instructions_vec: &mut Vec<StateInstructions>,
    pursuiting_side_mega: bool,
    pursuiting_side_tera: bool,
    branch_on_damage: bool,
) {
    // pursuiting side mega / tera
    if pursuiting_side_mega {
        mega_evolve(state, pursuiting_side_ref, &mut incoming_instructions);
    }
    if pursuiting_side_tera {
        state
            .get_side(&pursuiting_side_ref)
            .get_active()
            .terastallized = true;
        incoming_instructions
            .instruction_list
            .push(Instruction::ToggleTerastallized(
                ToggleTerastallizedInstruction {
                    side_ref: SideReference::SideOne,
                },
            ));
    }

    // reverse instructions because mega/tera might've added some
    state.reverse_instructions(&incoming_instructions.instruction_list);

    // pursuiting move
    generate_instructions_from_move(
        state,
        pursuit_choice,
        switching_choice,
        pursuiting_side_ref,
        incoming_instructions,
        state_instructions_vec,
        branch_on_damage,
    );
    after_move_finish(state, state_instructions_vec);

    // loop through branches from pursuiting move, and apply the switching move on each of them
    let mut i = 0;
    let vec_len = state_instructions_vec.len();
    switching_choice.first_move = false;
    while i < vec_len {
        let mut state_instruction = state_instructions_vec.remove(0);
        state.apply_instructions(&state_instruction.instruction_list);
        if state.get_side(&switching_side_ref).get_active().hp > 0 {
            generate_instructions_from_switch(
                state,
                switching_choice.switch_id,
                switching_side_ref,
                &mut state_instruction,
            );
        }
        state.reverse_instructions(&state_instruction.instruction_list);
        after_move_finish(state, state_instructions_vec);
        state_instructions_vec.push(state_instruction);
        i += 1;
    }

    let mut switched_in = [false; 2];
    switched_in[switching_side_ref as usize] = true;
    for state_instruction in state_instructions_vec.iter_mut() {
        state.apply_instructions(&state_instruction.instruction_list);
        add_end_of_turn_instructions(
            state,
            state_instruction,
            &SideReference::SideOne,
            switched_in,
        );
        state.reverse_instructions(&state_instruction.instruction_list);
    }
}

pub fn calculate_damage_rolls(
    mut state: State,
    attacking_side_ref: &SideReference,
    mut choice: Choice,
    mut defending_choice: &Choice,
) -> Option<Vec<i16>> {
    let mut incoming_instructions = StateInstructions::default();

    if choice.flags.charge {
        choice.flags.charge = false;
    }
    if choice.move_id == Choices::FAKEOUT || choice.move_id == Choices::FIRSTIMPRESSION {
        state.get_side(attacking_side_ref).last_used_move = LastUsedMove::Switch(PokemonIndex::P0);
    }

    let attacker_active = state
        .get_side_immutable(attacking_side_ref)
        .get_active_immutable();
    let defender_active = state
        .get_side_immutable(&attacking_side_ref.get_other_side())
        .get_active_immutable();
    match choice.move_id {
        Choices::SEISMICTOSS => {
            if type_effectiveness_modifier(&PokemonType::NORMAL, &defender_active) == 0.0 {
                return None;
            }
            return Some(vec![attacker_active.level as i16]);
        }
        Choices::NIGHTSHADE => {
            if type_effectiveness_modifier(&PokemonType::GHOST, &defender_active) == 0.0 {
                return None;
            }
            return Some(vec![attacker_active.level as i16]);
        }
        Choices::FINALGAMBIT => {
            if type_effectiveness_modifier(&PokemonType::GHOST, &defender_active) == 0.0 {
                return None;
            }
            return Some(vec![attacker_active.hp]);
        }
        Choices::ENDEAVOR => {
            if type_effectiveness_modifier(&PokemonType::GHOST, &defender_active) == 0.0
                || defender_active.hp <= attacker_active.hp
            {
                return None;
            }
            return Some(vec![defender_active.hp - attacker_active.hp]);
        }
        Choices::PAINSPLIT => {
            if type_effectiveness_modifier(&PokemonType::GHOST, &defender_active) == 0.0
                || defender_active.hp <= attacker_active.hp
            {
                return None;
            }
            return Some(vec![
                defender_active.hp - (attacker_active.hp + defender_active.hp) / 2,
            ]);
        }
        Choices::SUPERFANG
            if type_effectiveness_modifier(&PokemonType::NORMAL, &defender_active) == 0.0 =>
        {
            return None;
        }
        Choices::SUPERFANG | Choices::NATURESMADNESS | Choices::RUINATION => {
            return Some(vec![defender_active.hp / 2]);
        }
        Choices::SUCKERPUNCH | Choices::THUNDERCLAP => {
            defending_choice = MOVES.get(&Choices::TACKLE).unwrap();
        }

        _ => {}
    }

    before_move(
        &mut state,
        &mut choice,
        defending_choice,
        attacking_side_ref,
        &mut incoming_instructions,
    );

    if choice.move_id == Choices::FUTURESIGHT {
        choice = MOVES.get(&Choices::FUTURESIGHT)?.clone();
    }

    let mut return_vec = Vec::with_capacity(4);
    if let Some((damage, crit_damage)) =
        calculate_damage(&state, attacking_side_ref, &choice, DamageRolls::Max)
    {
        return_vec.push(damage);
        return_vec.push(crit_damage);
        Some(return_vec)
    } else {
        None
    }
}

pub fn calculate_both_damage_rolls(
    state: &State,
    mut s1_choice: Choice,
    mut s2_choice: Choice,
    side_one_moves_first: bool,
) -> (Option<Vec<i16>>, Option<Vec<i16>>) {
    if side_one_moves_first {
        s1_choice.first_move = true;
        s2_choice.first_move = false;
    } else {
        s1_choice.first_move = false;
        s2_choice.first_move = true;
    }

    let damages_dealt_s1 = calculate_damage_rolls(
        state.clone(),
        &SideReference::SideOne,
        s1_choice.clone(),
        &s2_choice,
    );
    let damages_dealt_s2 = calculate_damage_rolls(
        state.clone(),
        &SideReference::SideTwo,
        s2_choice,
        &s1_choice,
    );

    (damages_dealt_s1, damages_dealt_s2)
}

#[cfg(test)]
mod tests {
    use super::super::abilities::Abilities;
    use super::super::state::{PokemonVolatileStatus, Terrain, Weather};
    use super::*;
    use crate::choices::{Choices, MOVES};
    use crate::instruction::{
        ApplyVolatileStatusInstruction, BoostInstruction, ChangeItemInstruction,
        ChangeStatusInstruction, ChangeSubsituteHealthInstruction, ChangeTerrain,
        DamageInstruction, EnableMoveInstruction, SwitchInstruction,
    };
    use crate::state::{
        Move, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonSideCondition,
        PokemonStatus, SideReference, State,
    };

    fn add_end_of_turn_instructions(
        state: &mut State,
        incoming_instructions: &mut StateInstructions,
        first_move_side: &SideReference,
    ) {
        super::add_end_of_turn_instructions(
            state,
            incoming_instructions,
            first_move_side,
            [false; 2],
        );
    }

    #[test]
    fn test_drag_move_as_second_move_exits_early_if_opponent_used_drag_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::DRAGONTAIL).unwrap().to_owned();
        choice.first_move = false;

        let dragged_out = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
        };

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::DRAGONTAIL).unwrap(),
            SideReference::SideOne,
            dragged_out.clone(),
            &mut instructions,
            false,
        );
        assert_eq!(instructions, vec![dragged_out])
    }

    #[test]
    fn test_electric_move_does_nothing_versus_ground_type() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::THUNDERBOLT).unwrap().to_owned();
        state.side_two.get_active().types = (PokemonType::GROUND, PokemonType::TYPELESS);
        choice.first_move = false;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );
        assert_eq!(instructions, vec![StateInstructions::default()])
    }

    #[test]
    fn test_grass_type_cannot_have_powder_move_used_against_it() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::SPORE).unwrap().to_owned(); // Spore is a powder move
        state.side_two.get_active().types = (PokemonType::GRASS, PokemonType::TYPELESS);
        choice.first_move = false;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        #[cfg(any(
            feature = "gen6",
            feature = "gen7",
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        ))]
        let expected_instructions = vec![StateInstructions::default()];

        #[cfg(any(feature = "gen4", feature = "gen5"))]
        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideTwo,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::SLEEP,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_spikes_sets_first_layer() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::SPIKES).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: 1,
                },
            )],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_spikes_layers_cannot_exceed_3() {
        let mut state: State = State::default();
        state.side_two.side_conditions.spikes = 3;
        let mut choice = MOVES.get(&Choices::SPIKES).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_aurora_veil_works_in_hail() {
        let mut state: State = State::default();
        state.weather.weather_type = Weather::HAIL;
        let mut choice = MOVES.get(&Choices::AURORAVEIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::AuroraVeil,
                    amount: 5,
                },
            )],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_auroa_veil_fails_outside_hail() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::AURORAVEIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_auroa_veil_fails_outside_of_hail() {
        let mut state: State = State::default();
        state.weather.weather_type = Weather::NONE;
        let mut choice = MOVES.get(&Choices::AURORAVEIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_stealthrock_cannot_exceed_1_layer() {
        let mut state: State = State::default();
        state.side_two.side_conditions.stealth_rock = 1;
        let mut choice = MOVES.get(&Choices::STEALTHROCK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_stoneaxe_damage_and_stealthrock_setting() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::STONEAXE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideReference::SideTwo,
                        side_condition: PokemonSideCondition::Stealthrock,
                        amount: 1,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_ceaselessedge_damage_and_stealthrock_setting() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CEASELESSEDGE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                        side_ref: SideReference::SideTwo,
                        side_condition: PokemonSideCondition::Spikes,
                        amount: 1,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_100_percent_secondary_volatilestatus() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CHATTER).unwrap().to_owned();
        // chatter's base power and confusion chance differ by generation,
        // this test is about a secondary that always happens
        choice.base_power = 65.0;
        choice.secondaries.as_mut().unwrap()[0].chance = 100.0;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 51,
                }),
                Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_possible_secondary_volatilestatus() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CONFUSION).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 40,
                })],
            },
            StateInstructions {
                percentage: 10.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 40,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_possible_secondary_volatilestatus_with_possible_accuracy() {
        let mut state: State = State::default();
        state.side_two.get_active().hp = 400;
        state.side_two.get_active().maxhp = 400;
        let mut choice = MOVES.get(&Choices::AXEKICK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 50, // This move has recoil lol
                })],
            },
            StateInstructions {
                percentage: 63.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 188,
                })],
            },
            StateInstructions {
                percentage: 27.0000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 188,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_volatile_status_applied_to_self() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::AQUARING).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::AQUARING,
                },
            )],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_volatile_status_applied_to_opponent() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ATTRACT).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::ATTRACT,
                },
            )],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_cannot_apply_volatile_status_twice() {
        let mut state: State = State::default();
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::ATTRACT);
        let mut choice = MOVES.get(&Choices::ATTRACT).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_substitute_failing_if_user_has_less_than_25_percent_hp() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 25;
        let mut choice = MOVES.get(&Choices::SUBSTITUTE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_shedtail_failing_if_user_has_less_than_50_percent_hp() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 50;
        let mut choice = MOVES.get(&Choices::SHEDTAIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_drag_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::WHIRLWIND).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                })],
            },
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P2,
                })],
            },
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P3,
                })],
            },
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P4,
                })],
            },
            StateInstructions {
                percentage: 20.0,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P5,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_drag_move_with_fainted_reserve() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        let mut choice = MOVES.get(&Choices::WHIRLWIND).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 33.333336,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P2,
                })],
            },
            StateInstructions {
                percentage: 33.333336,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P4,
                })],
            },
            StateInstructions {
                percentage: 33.333336,
                instruction_list: vec![Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideTwo,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P5,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_damaging_drag_move_with_fainted_reserve() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        let mut choice = MOVES.get(&Choices::DRAGONTAIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.0000019,
                instruction_list: vec![], // The move missed
            },
            StateInstructions {
                percentage: 30.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P2,
                    }),
                ],
            },
            StateInstructions {
                percentage: 30.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P4,
                    }),
                ],
            },
            StateInstructions {
                percentage: 30.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P5,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_damaging_drag_that_knocks_out_defender() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        state.side_two.get_active().hp = 5;
        let mut choice = MOVES.get(&Choices::DRAGONTAIL).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.0000019,
                instruction_list: vec![], // The move missed
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 5,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_drag_versus_no_alive_reserved() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P2].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        state.side_two.pokemon[PokemonIndex::P4].hp = 0;
        state.side_two.pokemon[PokemonIndex::P5].hp = 0;
        let mut choice = MOVES.get(&Choices::WHIRLWIND).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_drag_move_with_fainted_reserve_and_prior_instruction() {
        let mut state: State = State::default();
        state.side_two.pokemon[PokemonIndex::P1].hp = 0;
        state.side_two.pokemon[PokemonIndex::P3].hp = 0;
        let mut choice = MOVES.get(&Choices::WHIRLWIND).unwrap().to_owned();

        let previous_instruction = StateInstructions {
            percentage: 50.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 5,
            })],
        };

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            previous_instruction,
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 16.666668,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideOne,
                        damage_amount: 5,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P2,
                    }),
                ],
            },
            StateInstructions {
                percentage: 16.666668,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideOne,
                        damage_amount: 5,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P4,
                    }),
                ],
            },
            StateInstructions {
                percentage: 16.666668,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideOne,
                        damage_amount: 5,
                    }),
                    Instruction::Switch(SwitchInstruction {
                        side_ref: SideReference::SideTwo,
                        previous_index: PokemonIndex::P0,
                        next_index: PokemonIndex::P5,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen9", feature = "champions"))]
    fn test_basic_status_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::GLARE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideTwo,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::PARALYZE,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen9", feature = "champions"))]
    fn test_status_move_that_can_miss() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::THUNDERWAVE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::PARALYZE,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_status_move_that_can_miss_but_is_blocked_by_ability() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::LIMBER;
        let mut choice = MOVES.get(&Choices::THUNDERWAVE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody_conditional_burn_on_contact() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 70.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                })],
            },
            StateInstructions {
                percentage: 30.0000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideOne,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_protectivepads_stops_flamebody() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        state.side_one.get_active().item = Items::PROTECTIVEPADS;
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 48,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody_versus_noncontact_move() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::WATERGUN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 32,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody_versus_fire_type() {
        let mut state: State = State::default();
        state.side_one.get_active().types.0 = PokemonType::FIRE;
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::WATERGUN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 32,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_move_with_multiple_secondaries() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::FIREFANG).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 5.00000095,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 76.9499969,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 51,
                })],
            },
            StateInstructions {
                percentage: 8.55000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    }),
                ],
            },
            StateInstructions {
                percentage: 8.55000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
            StateInstructions {
                percentage: 0.949999988,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 51,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        volatile_status: PokemonVolatileStatus::FLINCH,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 70.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 48,
                })],
            },
            StateInstructions {
                percentage: 30.000002,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 48,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideOne,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flamebody_creating_a_move_with_multiple_secondaries() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::FLAMEBODY;
        let mut choice = MOVES.get(&Choices::FIREPUNCH).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 63.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 60,
                })],
            },
            StateInstructions {
                percentage: 27.0000019,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 60,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideOne,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
            StateInstructions {
                percentage: 7.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 60,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
            StateInstructions {
                percentage: 3.0,
                instruction_list: vec![
                    Instruction::Damage(DamageInstruction {
                        side_ref: SideReference::SideTwo,
                        damage_amount: 60,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideTwo,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                    Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: SideReference::SideOne,
                        pokemon_index: PokemonIndex::P0,
                        old_status: PokemonStatus::NONE,
                        new_status: PokemonStatus::BURN,
                    }),
                ],
            },
        ];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_substitute_does_not_block_rest() {
        let mut state: State = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_one.get_active().hp = state.side_one.get_active().maxhp - 1;
        let mut choice = MOVES.get(&Choices::REST).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::SLEEP,
                }),
                Instruction::SetRestTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 3,
                    previous_turns: 0,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 1,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_heal_move() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 1;
        let mut choice = MOVES.get(&Choices::RECOVER).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 50,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_heal_move_generates_no_instruction_at_maxhp() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::RECOVER).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_negative_heal_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::EXPLOSION).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 100,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_negative_heal_move_does_not_overkill() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 1;
        let mut choice = MOVES.get(&Choices::EXPLOSION).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_heal_move_does_not_overheal() {
        let mut state: State = State::default();
        state.side_one.get_active().hp = 55;
        let mut choice = MOVES.get(&Choices::RECOVER).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 45,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_boosting_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::SWORDSDANCE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 2,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_does_not_overboost() {
        let mut state: State = State::default();
        state.side_one.attack_boost = 5;
        let mut choice = MOVES.get(&Choices::SWORDSDANCE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Attack,
                amount: 1,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_no_instruction_when_boosting_at_max() {
        let mut state: State = State::default();
        state.side_one.attack_boost = 6;
        let mut choice = MOVES.get(&Choices::SWORDSDANCE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_boost_lowering_that_can_miss() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::KINESIS).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 19.999998,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 80.0,
                instruction_list: vec![Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideTwo,
                    stat: PokemonBoostableStat::Accuracy,
                    amount: -1,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_basic_boost_lowering() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CHARM).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideTwo,
                stat: PokemonBoostableStat::Attack,
                amount: -2,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_cannot_boost_lower_than_negative_6() {
        let mut state: State = State::default();
        state.side_two.attack_boost = -5;
        let mut choice = MOVES.get(&Choices::CHARM).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideTwo,
                stat: PokemonBoostableStat::Attack,
                amount: -1,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_no_boost_when_already_at_minimum() {
        let mut state: State = State::default();
        state.side_two.attack_boost = -6;
        let mut choice = MOVES.get(&Choices::CHARM).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_clearbody_blocks_stat_lowering() {
        let mut state: State = State::default();
        state.side_two.get_active().ability = Abilities::CLEARBODY;
        let mut choice = MOVES.get(&Choices::CHARM).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_clearbody_does_not_block_self_stat_lowering() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::CLEARBODY;
        let mut choice = MOVES.get(&Choices::SHELLSMASH).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 2,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: -1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::SpecialAttack,
                    amount: 2,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::SpecialDefense,
                    amount: -1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: 2,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_defog_does_not_change_terrain_if_terrain_is_none() {
        let mut state: State = State::default();

        let mut choice = MOVES.get(&Choices::DEFOG).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideTwo,
                stat: PokemonBoostableStat::Evasion,
                amount: -1,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_defog_clears_terrain() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state.terrain.turns_remaining = 1;

        let mut choice = MOVES.get(&Choices::DEFOG).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideTwo,
                    stat: PokemonBoostableStat::Evasion,
                    amount: -1,
                }),
                Instruction::ChangeTerrain(ChangeTerrain {
                    new_terrain: Terrain::NONE,
                    new_terrain_turns_remaining: 0,
                    previous_terrain: Terrain::ELECTRICTERRAIN,
                    previous_terrain_turns_remaining: 1,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_defog_clears_terrain_and_side_conditions() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state.terrain.turns_remaining = 1;
        state.side_one.side_conditions.reflect = 1;
        state.side_two.side_conditions.reflect = 1;

        let mut choice = MOVES.get(&Choices::DEFOG).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideTwo,
                    stat: PokemonBoostableStat::Evasion,
                    amount: -1,
                }),
                Instruction::ChangeTerrain(ChangeTerrain {
                    new_terrain: Terrain::NONE,
                    new_terrain_turns_remaining: 0,
                    previous_terrain: Terrain::ELECTRICTERRAIN,
                    previous_terrain_turns_remaining: 1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Reflect,
                    amount: -1,
                }),
            ],
        }];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_electric_terrain_sets_terrain() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ELECTRICTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::ELECTRICTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::NONE,
                previous_terrain_turns_remaining: 0,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_electric_terrain_fails_if_already_active() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state.terrain.turns_remaining = 3;
        let mut choice = MOVES.get(&Choices::ELECTRICTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_grassy_terrain_replaces_other_terrain() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state.terrain.turns_remaining = 2;
        let mut choice = MOVES.get(&Choices::GRASSYTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::GRASSYTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::ELECTRICTERRAIN,
                previous_terrain_turns_remaining: 2,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_psychic_terrain_sets_terrain() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::PSYCHICTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::PSYCHICTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::NONE,
                previous_terrain_turns_remaining: 0,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_misty_terrain_sets_terrain() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::MISTYTERRAIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeTerrain(ChangeTerrain {
                new_terrain: Terrain::MISTYTERRAIN,
                new_terrain_turns_remaining: 5,
                previous_terrain: Terrain::NONE,
                previous_terrain_turns_remaining: 0,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_tidyup_clears_side_conditions_and_substitutes() {
        let mut state: State = State::default();
        state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_one.substitute_health = 10;
        state.side_two.substitute_health = 25;
        state.terrain.turns_remaining = 1;
        state.side_one.side_conditions.spikes = 2;
        state.side_two.side_conditions.stealth_rock = 1;

        let mut choice = MOVES.get(&Choices::TIDYUP).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: -2,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::ChangeSubstituteHealth(ChangeSubsituteHealthInstruction {
                    side_ref: SideReference::SideOne,
                    health_change: -10,
                }),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                }),
                Instruction::ChangeSubstituteHealth(ChangeSubsituteHealthInstruction {
                    side_ref: SideReference::SideTwo,
                    health_change: -25,
                }),
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideTwo,
                    volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: 1,
                }),
            ],
        }];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    fn test_rapidspin_clears_hazards() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;

        let mut choice = MOVES.get(&Choices::RAPIDSPIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 61,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    amount: 1,
                    stat: PokemonBoostableStat::Speed,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_missing_rapidspin_does_not_clear_hazards() {
        let mut state: State = State::default();
        state.side_two.get_active().types = (PokemonType::GHOST, PokemonType::NORMAL);
        state.side_one.side_conditions.stealth_rock = 1;

        let mut choice = MOVES.get(&Choices::RAPIDSPIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_acid_into_steel_type() {
        let mut state: State = State::default();
        state.side_two.get_active().types = (PokemonType::STEEL, PokemonType::NORMAL);

        let mut choice = MOVES.get(&Choices::ACID).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        }];
        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    fn test_rapidspin_clears_multiple_hazards() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.side_conditions.toxic_spikes = 2;
        state.side_one.side_conditions.spikes = 3;
        state.side_one.side_conditions.sticky_web = 1;

        let mut choice = MOVES.get(&Choices::RAPIDSPIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 61,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: -3,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: -2,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::StickyWeb,
                    amount: -1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    amount: 1,
                    stat: PokemonBoostableStat::Speed,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    fn test_rapidspin_does_not_clear_opponent_hazards() {
        let mut state: State = State::default();
        state.side_two.side_conditions.stealth_rock = 1;
        state.side_two.side_conditions.toxic_spikes = 2;
        state.side_two.side_conditions.spikes = 3;
        state.side_two.side_conditions.sticky_web = 1;

        let mut choice = MOVES.get(&Choices::RAPIDSPIN).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 61,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    amount: 1,
                    stat: PokemonBoostableStat::Speed,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_courtchange_basic_swap() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;

        let mut choice = MOVES.get(&Choices::COURTCHANGE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: 1,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_courtchange_complicated_swap() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_two.side_conditions.toxic_spikes = 2;
        state.side_two.side_conditions.spikes = 3;
        state.side_two.side_conditions.sticky_web = 1;

        let mut choice = MOVES.get(&Choices::COURTCHANGE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: -1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Stealthrock,
                    amount: 1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: -3,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Spikes,
                    amount: 3,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: -2,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: 2,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideTwo,
                    side_condition: PokemonSideCondition::StickyWeb,
                    amount: -1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::StickyWeb,
                    amount: 1,
                }),
            ],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_stoneaxe_does_not_set_stealthrock_if_already_set() {
        let mut state: State = State::default();
        state.side_two.side_conditions.stealth_rock = 1;
        let mut choice = MOVES.get(&Choices::STONEAXE).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions = vec![
            StateInstructions {
                percentage: 10.000002,
                instruction_list: vec![],
            },
            StateInstructions {
                percentage: 90.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 51,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_flinched_pokemon_cannot_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::FLINCH);

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );
        assert_eq!(instructions, vec![StateInstructions::default()])
    }

    #[test]
    fn test_dead_pokemon_moving_second_does_nothing() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        choice.first_move = false;
        state.side_one.get_active().hp = 0;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );
        assert_eq!(instructions, vec![StateInstructions::default()])
    }

    #[test]
    #[cfg(not(feature = "gen4"))]
    fn test_cannot_ohko_versus_study() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::EARTHQUAKE).unwrap().to_owned();
        state.side_two.get_active().ability = Abilities::STURDY;
        state.side_two.get_active().hp = 50;
        state.side_two.get_active().maxhp = 50;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 49,
            })],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_cannot_ohko_versus_sash() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::EARTHQUAKE).unwrap().to_owned();
        state.side_two.get_active().item = Items::FOCUSSASH;
        state.side_two.get_active().hp = 50;
        state.side_two.get_active().maxhp = 50;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideTwo,
                    current_item: Items::FOCUSSASH,
                    new_item: Items::NONE,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 49,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_sturdy_does_not_affect_non_ohko_move() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::EARTHQUAKE).unwrap().to_owned();
        state.side_two.get_active().ability = Abilities::STURDY;
        state.side_two.get_active().hp = 45;
        state.side_two.get_active().maxhp = 50;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 45,
            })],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_beastboost_boosts_on_kill() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().ability = Abilities::BEASTBOOST;
        state.side_one.get_active().attack = 500; // highest stat
        state.side_two.get_active().hp = 1;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }),
            ],
        };
        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_beastboost_boosts_different_stat_on_kill() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().ability = Abilities::BEASTBOOST;
        state.side_one.get_active().defense = 500; // highest stat
        state.side_two.get_active().hp = 1;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }),
            ],
        };
        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_beastboost_does_not_overboost() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().ability = Abilities::BEASTBOOST;
        state.side_one.get_active().attack = 500; // highest stat
        state.side_one.attack_boost = 6; // max boosts already
        state.side_two.get_active().hp = 1;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 1,
            })],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_beastboost_does_not_boost_without_kill() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().ability = Abilities::BEASTBOOST;
        state.side_one.get_active().attack = 150; // highest stat
        state.side_two.get_active().hp = 100;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 72,
            })],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_drain_move_heals() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ABSORB).unwrap().to_owned();
        state.side_one.get_active().hp = 100;
        state.side_one.get_active().maxhp = 200;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 16,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 8,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_drain_move_does_not_overheal() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ABSORB).unwrap().to_owned();
        state.side_one.get_active().hp = 100;
        state.side_one.get_active().maxhp = 105;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 16,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 5,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_recoil_damage() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::BRAVEBIRD).unwrap().to_owned();
        state.side_one.get_active().hp = 105;
        state.side_one.get_active().maxhp = 105;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 94,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 31,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_recoil_cannot_overkill() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::BRAVEBIRD).unwrap().to_owned();
        state.side_one.get_active().hp = 5;
        state.side_one.get_active().maxhp = 105;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 94,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_drain_and_recoil_together() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::ABSORB).unwrap().to_owned();
        choice.recoil = Some(0.33);
        state.side_one.get_active().hp = 1;
        state.side_one.get_active().maxhp = 105;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 16,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 8,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_crash_move_missing() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::JUMPKICK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: Vec<StateInstructions> = vec![
            StateInstructions {
                percentage: 5.000001,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 50,
                })],
            },
            StateInstructions {
                percentage: 95.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_crash_move_missing_versus_ghost_type() {
        let mut state: State = State::default();
        state.side_two.get_active().types.0 = PokemonType::GHOST;
        let mut choice = MOVES.get(&Choices::JUMPKICK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: Vec<StateInstructions> = vec![StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 50,
            })],
        }];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    fn test_crash_move_missing_cannot_overkill() {
        let mut state: State = State::default();
        state.get_side(&SideReference::SideOne).get_active().hp = 5;
        let mut choice = MOVES.get(&Choices::JUMPKICK).unwrap().to_owned();

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: Vec<StateInstructions> = vec![
            StateInstructions {
                percentage: 5.000001,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                })],
            },
            StateInstructions {
                percentage: 95.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen9", feature = "champions"))]
    fn test_knockoff_removing_item() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::KNOCKOFF).unwrap().to_owned();
        state.get_side(&SideReference::SideTwo).get_active().item = Items::HEAVYDUTYBOOTS;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 76,
                }),
                Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: SideReference::SideTwo,
                    current_item: Items::HEAVYDUTYBOOTS,
                    new_item: Items::NONE,
                }),
            ],
        };

        assert_eq!(instructions, vec![expected_instructions])
    }

    #[test]
    fn test_blunderpolicy_boost() {
        let mut state: State = State::default();
        let mut choice = MOVES.get(&Choices::CROSSCHOP).unwrap().to_owned();
        state.get_side(&SideReference::SideOne).get_active().item = Items::BLUNDERPOLICY;

        let mut instructions = vec![];
        generate_instructions_from_move(
            &mut state,
            &mut choice,
            &MOVES.get(&Choices::TACKLE).unwrap(),
            SideReference::SideOne,
            StateInstructions::default(),
            &mut instructions,
            false,
        );

        let expected_instructions: Vec<StateInstructions> = vec![
            StateInstructions {
                percentage: 19.999998,
                instruction_list: vec![
                    Instruction::Boost(BoostInstruction {
                        side_ref: SideReference::SideOne,
                        stat: PokemonBoostableStat::Speed,
                        amount: 2,
                    }),
                    Instruction::ChangeItem(ChangeItemInstruction {
                        side_ref: SideReference::SideOne,
                        current_item: Items::BLUNDERPOLICY,
                        new_item: Items::NONE,
                    }),
                ],
            },
            StateInstructions {
                percentage: 80.0,
                instruction_list: vec![Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 100,
                })],
            },
        ];

        assert_eq!(instructions, expected_instructions);
    }

    #[test]
    fn test_basic_switch_functionality_with_no_prior_instructions() {
        let mut state: State = State::default();
        let mut choice = Choice {
            ..Default::default()
        };

        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_volatile_statuses() {
        let mut state: State = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::LEECHSEED,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_toxic_count() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_count = 2;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicCount,
                    amount: -2,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_boost() {
        let mut state: State = State::default();
        state.side_one.attack_boost = 2;
        state.side_one.speed_boost = 5;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Attack,
                    amount: -2,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: -5,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_disabled_move() {
        let mut state: State = State::default();
        state.side_one.get_active().moves.m0 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m1 = Move {
            id: Choices::NONE,
            disabled: false,
            pp: 32,
            ..Default::default()
        };

        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M0,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_with_multiple_disabled_moves() {
        let mut state: State = State::default();
        state.side_one.get_active().moves.m0 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m1 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m2 = Move {
            id: Choices::NONE,
            disabled: false,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m3 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M0,
                }),
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M1,
                }),
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M3,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_basic_switch_functionality_with_a_prior_instruction() {
        let mut state: State = State::default();
        let mut incoming_instructions = StateInstructions::default();
        let mut choice = Choice {
            ..Default::default()
        };

        choice.switch_id = PokemonIndex::P1;
        incoming_instructions
            .instruction_list
            .push(Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            }));

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switch_with_regenerator() {
        let mut state: State = State::default();
        state.side_one.get_active().hp -= 10;
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 10,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switch_with_regenerator_plus_move_enabling() {
        let mut state: State = State::default();
        state.side_one.get_active().moves.m0 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m1 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m2 = Move {
            id: Choices::NONE,
            disabled: false,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().moves.m3 = Move {
            id: Choices::NONE,
            disabled: true,
            pp: 32,
            ..Default::default()
        };
        state.side_one.get_active().hp -= 10;
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M0,
                }),
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M1,
                }),
                Instruction::EnableMove(EnableMoveInstruction {
                    side_ref: SideReference::SideOne,
                    move_index: PokemonMoveIndex::M3,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 10,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switch_with_regenerator_but_no_damage_taken() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_fainted_pokemon_with_regenerator_does_not_heal() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        state.side_one.get_active().hp = 0;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_regenerator_only_heals_one_third() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::REGENERATOR;
        state.side_one.get_active().base_ability = Abilities::REGENERATOR;
        state.side_one.get_active().hp = 3;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 33,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_naturalcure() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::NATURALCURE;
        state.side_one.get_active().base_ability = Abilities::NATURALCURE;
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    old_status: PokemonStatus::PARALYZE,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_naturalcure_with_no_status() {
        let mut state: State = State::default();
        state.side_one.get_active().ability = Abilities::NATURALCURE;
        state.side_one.get_active().base_ability = Abilities::NATURALCURE;
        state.side_one.get_active().status = PokemonStatus::NONE;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stealthrock() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: state.side_one.get_active().hp / 8,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_resisted_stealthrock() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.pokemon[PokemonIndex::P1].types = (PokemonType::GROUND, PokemonType::NORMAL);
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: state.side_one.get_active().hp / 16,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stealthrock_does_not_overkill() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.pokemon[PokemonIndex::P1].hp = 5;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stickyweb() {
        let mut state: State = State::default();
        state.side_one.side_conditions.sticky_web = 1;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: -1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stickyweb_with_heavydutyboots() {
        let mut state: State = State::default();
        state.side_one.side_conditions.sticky_web = 1;
        state.side_one.pokemon[PokemonIndex::P1].item = Items::HEAVYDUTYBOOTS;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stickyweb_with_contrary() {
        let mut state: State = State::default();
        state.side_one.side_conditions.sticky_web = 1;
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::CONTRARY;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideOne,
                    stat: PokemonBoostableStat::Speed,
                    amount: 1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_single_layer_toxicspikes() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_spikes = 1;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P1,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::POISON,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_double_layer_toxicspikes() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_spikes = 2;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P1,
                    old_status: PokemonStatus::NONE,
                    new_status: PokemonStatus::TOXIC,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_double_layer_toxicspikes_as_flying_type() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_spikes = 2;
        state.side_one.pokemon[PokemonIndex::P1].types.0 = PokemonType::FLYING;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_double_layer_toxicspikes_as_poison_and_flying_type() {
        let mut state: State = State::default();
        state.side_one.side_conditions.toxic_spikes = 2;
        state.side_one.pokemon[PokemonIndex::P1].types.0 = PokemonType::FLYING;
        state.side_one.pokemon[PokemonIndex::P1].types.1 = PokemonType::POISON;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_in_with_intimidate() {
        let mut state: State = State::default();
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Boost(BoostInstruction {
                    side_ref: SideReference::SideTwo,
                    stat: PokemonBoostableStat::Attack,
                    amount: -1,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_in_with_intimidate_when_opponent_is_already_lowest_atk_boost() {
        let mut state: State = State::default();
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
        state.side_two.attack_boost = -6;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_in_with_intimidate_versus_clearbody() {
        let mut state: State = State::default();
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
        state.side_two.get_active().ability = Abilities::CLEARBODY;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Switch(SwitchInstruction {
                side_ref: SideReference::SideOne,
                previous_index: PokemonIndex::P0,
                next_index: PokemonIndex::P1,
            })],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_double_layer_toxicspikes_as_poison_type() {
        let mut state: State = State::default();
        state.side_one.pokemon[PokemonIndex::P1].types.0 = PokemonType::POISON;
        state.side_one.side_conditions.toxic_spikes = 2;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicSpikes,
                    amount: -2,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stealthrock_and_spikes_does_not_overkill() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.side_conditions.spikes = 1;
        state.side_one.pokemon[PokemonIndex::P1].hp = 15;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 12,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 3,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_stealthrock_and_multiple_layers_of_spikes_does_not_overkill() {
        let mut state: State = State::default();
        state.side_one.side_conditions.stealth_rock = 1;
        state.side_one.side_conditions.spikes = 3;
        state.side_one.pokemon[PokemonIndex::P1].hp = 25;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 12,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 13,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_two_layers_of_spikes() {
        let mut state: State = State::default();
        state.side_one.side_conditions.spikes = 2;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 16,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_switching_into_three_layers_of_spikes() {
        let mut state: State = State::default();
        state.side_one.side_conditions.spikes = 3;
        let mut choice = Choice {
            ..Default::default()
        };
        choice.switch_id = PokemonIndex::P1;

        let expected_instructions: StateInstructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Switch(SwitchInstruction {
                    side_ref: SideReference::SideOne,
                    previous_index: PokemonIndex::P0,
                    next_index: PokemonIndex::P1,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 25,
                }),
            ],
            ..Default::default()
        };

        let mut incoming_instructions = StateInstructions::default();
        generate_instructions_from_switch(
            &mut state,
            choice.switch_id,
            SideReference::SideOne,
            &mut incoming_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_healthy_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions::default();

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            &mut vec![],
        );

        assert_eq!(expected_instructions, incoming_instructions);
    }

    #[test]
    fn test_rest_turns_at_3_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().rest_turns = 3;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementRestTurns(
                DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                },
            )],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];

        let frozen_instructions = &mut vec![];
        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_rest_turns_at_2_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().rest_turns = 2;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementRestTurns(
                DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                },
            )],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_paralyzed_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: (1.0 - FULLY_PARALYZED_CHANCE) * 100.0,
            instruction_list: vec![],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: FULLY_PARALYZED_CHANCE * 100.0,
            instruction_list: vec![],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_confused_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0 * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![Instruction::ChangeVolatileStatusDuration(
                ChangeVolatileStatusDurationInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                    amount: 1,
                },
            )],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: 100.0 * (HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 35,
                }),
            ],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_confused_pokemon_with_prior_instruction() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        let mut incoming_instructions = StateInstructions::default();
        incoming_instructions.instruction_list = vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideOne,
            damage_amount: 1,
        })];

        let expected_instructions = StateInstructions {
            percentage: 100.0 * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
            ],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: 100.0 * HIT_SELF_IN_CONFUSION_CHANCE,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 35,
                }),
            ],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_confused_pokemon_with_prior_instruction_does_not_overkill() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        let mut incoming_instructions = StateInstructions::default();
        state.side_one.get_active().hp = 2;
        incoming_instructions.instruction_list = vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideOne,
            damage_amount: 1,
        })];

        let expected_instructions = StateInstructions {
            percentage: 100.0 * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
            ],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: 100.0 * HIT_SELF_IN_CONFUSION_CHANCE,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 1,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 2,
                }),
            ],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_frozen_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::FREEZE;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: THAW_CHANCE * 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: state.side_one.active_index,
                old_status: PokemonStatus::FREEZE,
                new_status: PokemonStatus::NONE,
            })],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: (1.0 - THAW_CHANCE) * 100.0,
            instruction_list: vec![],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_asleep_pokemon_with_no_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().sleep_turns = MAX_SLEEP_TURNS;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 0,
                    previous_turns: MAX_SLEEP_TURNS,
                }),
            ],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_asleep_waking_up_and_confused() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().sleep_turns = MAX_SLEEP_TURNS;
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0 * (1.0 - HIT_SELF_IN_CONFUSION_CHANCE),
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 0,
                    previous_turns: MAX_SLEEP_TURNS,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
            ],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: 100.0 * HIT_SELF_IN_CONFUSION_CHANCE,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::SetSleepTurns(SetSleepTurnsInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: PokemonIndex::P0,
                    new_turns: 0,
                    previous_turns: MAX_SLEEP_TURNS,
                }),
                Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: SideReference::SideOne,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: 1,
                    },
                ),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 35,
                }),
            ],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_asleep_pokemon_waking_up_with_1_rest_turn() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().rest_turns = 1;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
            ],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];
        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_asleep_pokemon_staying_asleep_with_two_rest_turns() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::SLEEP;
        state.side_one.get_active().rest_turns = 1;
        let mut incoming_instructions = StateInstructions::default();

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: SideReference::SideOne,
                    pokemon_index: state.side_one.active_index,
                    old_status: PokemonStatus::SLEEP,
                    new_status: PokemonStatus::NONE,
                }),
                Instruction::DecrementRestTurns(DecrementRestTurnsInstruction {
                    side_ref: SideReference::SideOne,
                }),
            ],
        };

        let expected_frozen_instructions: &mut Vec<StateInstructions> = &mut vec![];
        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_paralyzed_pokemon_preserves_prior_instructions() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        let mut incoming_instructions = StateInstructions::default();
        incoming_instructions.instruction_list = vec![Instruction::Damage(DamageInstruction {
            side_ref: SideReference::SideOne,
            damage_amount: 1,
        })];

        let expected_instructions = StateInstructions {
            percentage: (1.0 - FULLY_PARALYZED_CHANCE) * 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            })],
        };

        let expected_frozen_instructions = &mut vec![StateInstructions {
            percentage: FULLY_PARALYZED_CHANCE * 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 1,
            })],
        }];

        let frozen_instructions = &mut vec![];

        generate_instructions_from_existing_status_conditions(
            &mut state,
            &SideReference::SideOne,
            &Choice::default(),
            &mut incoming_instructions,
            frozen_instructions,
        );

        assert_eq!(expected_instructions, incoming_instructions);
        assert_eq!(expected_frozen_instructions, frozen_instructions);
    }

    #[test]
    fn test_basic_side_two_moves_first() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_custap_berry_when_less_than_25_percent_activates() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().item = Items::CUSTAPBERRY;
        state.side_one.get_active().hp = 24;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_quarkdrivespe_boost_works() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::QUARKDRIVESPE);
        state.side_one.get_active().hp = 24;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_protosynthesisspe_boost_works() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::PROTOSYNTHESISSPE);
        state.side_one.get_active().hp = 24;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_custap_berry_when_greater_than_25_percent_does_not_activate() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().item = Items::CUSTAPBERRY;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_custap_berry_does_not_matter_when_opponent_uses_increased_priority_move() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        state.side_one.get_active().item = Items::CUSTAPBERRY;
        state.side_one.get_active().hp = 24;
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_slowstart_halves_effective_speed() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SLOWSTART);

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_basic_side_one_moves_first() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 101;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_paralysis_reduces_effective_speed() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();

        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        state.side_one.get_active().speed = 101;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    #[cfg(any(
        feature = "gen7",
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    ))]
    fn test_later_gen_speed_cutting_in_half() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        state.side_one.get_active().speed = 100;

        assert_eq!(50, get_effective_speed(&state, &SideReference::SideOne))
    }

    #[test]
    #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
    fn test_earlier_gen_speed_cutting_by_75_percent() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        state.side_one.get_active().speed = 100;

        assert_eq!(25, get_effective_speed(&state, &SideReference::SideOne))
    }

    #[test]
    fn test_choicescarf_multiplying_speed() {
        let mut state = State::default();
        state.side_one.get_active().speed = 100;
        state.side_one.get_active().item = Items::CHOICESCARF;

        assert_eq!(150, get_effective_speed(&state, &SideReference::SideOne))
    }

    #[test]
    fn test_iron_ball_halving_speed() {
        let mut state = State::default();
        state.side_one.get_active().speed = 100;
        state.side_one.get_active().item = Items::IRONBALL;

        assert_eq!(50, get_effective_speed(&state, &SideReference::SideOne))
    }

    #[test]
    fn test_speed_tie_goes_to_side_two() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SpeedTie,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_higher_priority_ignores_speed_diff() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        state.side_one.get_active().speed = 100;
        state.side_two.get_active().speed = 101;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_side_two_higher_priority_ignores_speed_diff() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::TACKLE).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        state.side_one.get_active().speed = 101;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_both_higher_priority_defaults_back_to_speed() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        let side_two_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        state.side_one.get_active().speed = 101;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_switch_always_goes_first() {
        let mut state = State::default();
        let mut side_one_choice = MOVES.get(&Choices::SPLASH).unwrap().to_owned();
        side_one_choice.category = MoveCategory::Switch;
        let side_two_choice = MOVES.get(&Choices::QUICKATTACK).unwrap().to_owned();
        state.side_one.get_active().speed = 99;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_double_switch_checks_higher_speed() {
        let mut state = State::default();
        let mut side_one_choice = MOVES.get(&Choices::SPLASH).unwrap().to_owned();
        side_one_choice.category = MoveCategory::Switch;
        let mut side_two_choice = MOVES.get(&Choices::SPLASH).unwrap().to_owned();
        side_two_choice.category = MoveCategory::Switch;

        state.side_one.get_active().speed = 99;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideTwo,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_pursuit_goes_before_switch() {
        let mut state = State::default();
        let side_one_choice = MOVES.get(&Choices::PURSUIT).unwrap().to_owned();
        let mut side_two_choice = MOVES.get(&Choices::SPLASH).unwrap().to_owned();
        side_two_choice.category = MoveCategory::Switch;

        state.side_one.get_active().speed = 50;
        state.side_two.get_active().speed = 100;

        assert_eq!(
            SideMovesFirst::SideOne,
            moves_first(
                &state,
                &side_one_choice,
                &side_two_choice,
                &mut StateInstructions::default()
            )
        )
    }

    #[test]
    fn test_end_of_turn_hail_damage() {
        let mut state = State::default();
        state.weather.weather_type = Weather::HAIL;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 6,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_end_of_turn_hail_damage_against_ice_type() {
        let mut state = State::default();
        state.weather.weather_type = Weather::HAIL;
        state.side_two.get_active().types.0 = PokemonType::ICE;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                // no damage to side_two
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_end_of_turn_sand_damage() {
        let mut state = State::default();
        state.weather.weather_type = Weather::SAND;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 6,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_end_of_turn_sand_damage_against_ground_type() {
        let mut state = State::default();
        state.weather.weather_type = Weather::SAND;
        state.side_two.get_active().types.0 = PokemonType::GROUND;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,

            // no damage to side_two
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_hail_does_not_overkill() {
        let mut state = State::default();
        state.weather.weather_type = Weather::HAIL;
        state.side_one.get_active().hp = 3;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 3,
                }),
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideTwo,
                    damage_amount: 6,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_fainted_pkmn_does_not_take_hail_dmg() {
        let mut state = State::default();
        state.weather.weather_type = Weather::HAIL;
        state.side_one.get_active().hp = 0;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideTwo,
                damage_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    #[cfg(not(feature = "gen4"))]
    fn test_wished_pokemon_gets_healed() {
        let mut state = State::default();
        state.side_one.wish = (1, 5);
        state.side_one.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 5,
                }),
                Instruction::DecrementWish(DecrementWishInstruction {
                    side_ref: SideReference::SideOne,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_wish_does_not_overheal() {
        let mut state = State::default();
        state.side_one.wish = (1, 50);
        state.side_one.get_active().hp = 95;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 5,
                }),
                Instruction::DecrementWish(DecrementWishInstruction {
                    side_ref: SideReference::SideOne,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_wish_does_nothing_when_maxhp() {
        let mut state = State::default();
        state.side_one.wish = (1, 50);
        state.side_one.get_active().hp = 100;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementWish(DecrementWishInstruction {
                side_ref: SideReference::SideOne,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_wish_does_nothing_when_fainted() {
        let mut state = State::default();
        state.side_one.wish = (1, 50);
        state.side_one.get_active().hp = 0;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementWish(DecrementWishInstruction {
                side_ref: SideReference::SideOne,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_wish_at_2_does_not_heal() {
        let mut state = State::default();
        state.side_one.wish = (2, 50);
        state.side_one.get_active().hp = 95;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::DecrementWish(DecrementWishInstruction {
                side_ref: SideReference::SideOne,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leftovers_heals_at_end_of_turn() {
        let mut state = State::default();
        state.side_one.get_active().hp = 50;
        state.side_one.get_active().item = Items::LEFTOVERS;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leftovers_does_not_overheal() {
        let mut state = State::default();
        state.side_one.get_active().hp = 99;
        state.side_one.get_active().item = Items::LEFTOVERS;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 1,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leftovers_generates_no_instruction_at_maxhp() {
        let mut state = State::default();
        state.side_one.get_active().hp = 100;
        state.side_one.get_active().item = Items::LEFTOVERS;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leftovers_generates_no_instruction_when_fainted() {
        let mut state = State::default();
        state.side_one.get_active().hp = 0;
        state.side_one.get_active().item = Items::LEFTOVERS;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_blacksludge_heal_as_poison_type() {
        let mut state = State::default();
        state.side_one.get_active().hp = 50;
        state.side_one.get_active().item = Items::BLACKSLUDGE;
        state.side_one.get_active().types.0 = PokemonType::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_blacksludge_damage_as_non_poison_type() {
        let mut state = State::default();
        state.side_one.get_active().hp = 50;
        state.side_one.get_active().item = Items::BLACKSLUDGE;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_blacksludge_does_not_overheal() {
        let mut state = State::default();
        state.side_one.get_active().hp = 99;
        state.side_one.get_active().item = Items::BLACKSLUDGE;
        state.side_one.get_active().types.0 = PokemonType::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 1,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_flameorb_end_of_turn_burn() {
        let mut state = State::default();
        state.side_one.get_active().item = Items::FLAMEORB;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::BURN,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_fire_type_cannot_be_burned_by_flameorb() {
        let mut state = State::default();
        state.side_one.get_active().item = Items::FLAMEORB;
        state.side_one.get_active().types.0 = PokemonType::FIRE;
        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_toxicorb_applies_status() {
        let mut state = State::default();
        state.side_one.get_active().item = Items::TOXICORB;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeStatus(ChangeStatusInstruction {
                side_ref: SideReference::SideOne,
                pokemon_index: PokemonIndex::P0,
                old_status: PokemonStatus::NONE,
                new_status: PokemonStatus::TOXIC,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_toxicorb_does_not_apply_to_poison_type() {
        let mut state = State::default();
        state.side_one.get_active().item = Items::TOXICORB;
        state.side_one.get_active().types.0 = PokemonType::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poisonheal_heals_at_end_of_turn() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::POISONHEAL;
        state.side_one.get_active().status = PokemonStatus::POISON;
        state.side_one.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poisonheal_while_toxiced_still_increases_toxic_count() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::POISONHEAL;
        state.side_one.get_active().status = PokemonStatus::TOXIC;
        state.side_one.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicCount,
                    amount: 1,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideOne,
                    heal_amount: 12,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poisonheal_does_not_overheal() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::POISONHEAL;
        state.side_one.get_active().status = PokemonStatus::POISON;
        state.side_one.get_active().hp = 99;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Heal(HealInstruction {
                side_ref: SideReference::SideOne,
                heal_amount: 1,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poisonheal_does_nothing_at_maxhp() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::POISONHEAL;
        state.side_one.get_active().status = PokemonStatus::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_speedboost() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::SPEEDBOOST;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Boost(BoostInstruction {
                side_ref: SideReference::SideOne,
                stat: PokemonBoostableStat::Speed,
                amount: 1,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_speedboost_does_not_boost_beyond_6() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::SPEEDBOOST;
        state.side_one.speed_boost = 6;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_end_of_turn_poison_damage() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::POISON;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_poison_damage_does_not_overkill() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::POISON;
        state.side_one.get_active().hp = 5;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 5,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    #[cfg(any(
        feature = "gen9",
        feature = "gen8",
        feature = "gen7",
        feature = "champions"
    ))]
    fn test_end_of_turn_burn_damage() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::BURN;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
    fn test_early_generation_burn_one_eigth() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::BURN;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_burn_damage_does_not_overkill() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::BURN;
        state.side_one.get_active().hp = 5;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 5,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_burn_damage_ignored_if_has_magicguard() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::BURN;
        state.side_one.get_active().ability = Abilities::MAGICGUARD;
        state.side_one.get_active().hp = 5;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_first_toxic_damage() {
        let mut state = State::default();
        state.side_one.get_active().status = PokemonStatus::TOXIC;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 6,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::ToxicCount,
                    amount: 1,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leechseed_sap() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        state.side_one.get_active().hp = 50;
        state.side_two.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 12,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideTwo,
                    heal_amount: 12,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leechseed_sap_does_not_heal_if_receiving_side_is_maxhp() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        state.side_one.get_active().hp = 50;
        state.side_two.get_active().hp = 100;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leechseed_sap_does_not_overkill() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        state.side_one.get_active().hp = 5;
        state.side_two.get_active().hp = 50;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 5,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideTwo,
                    heal_amount: 5,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_leechseed_sap_does_not_overheal() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        state.side_one.get_active().hp = 50;
        state.side_two.get_active().hp = 95;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::Damage(DamageInstruction {
                    side_ref: SideReference::SideOne,
                    damage_amount: 12,
                }),
                Instruction::Heal(HealInstruction {
                    side_ref: SideReference::SideTwo,
                    heal_amount: 5,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_protect_volatile_being_removed() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::PROTECT);

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![
                Instruction::RemoveVolatileStatus(RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::PROTECT,
                }),
                Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Protect,
                    amount: 1,
                }),
            ],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_protect_side_condition_being_removed() {
        let mut state = State::default();
        state.side_one.side_conditions.protect = 2;

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: SideReference::SideOne,
                    side_condition: PokemonSideCondition::Protect,
                    amount: -2,
                },
            )],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_roost_vs_removal() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::ROOST);

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: SideReference::SideOne,
                    volatile_status: PokemonVolatileStatus::ROOST,
                },
            )],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_partiallytrapped_damage() {
        let mut state = State::default();
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::PARTIALLYTRAPPED);

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        #[cfg(any(feature = "gen4", feature = "gen5"))]
        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 6,
            })],
        };

        #[cfg(any(
            feature = "gen6",
            feature = "gen7",
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        ))]
        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: 12,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_saltcure_on_water_type_damage() {
        let mut state = State::default();
        state.side_one.get_active().types.0 = PokemonType::WATER;
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SALTCURE);

        let mut incoming_instructions = StateInstructions::default();
        add_end_of_turn_instructions(
            &mut state,
            &mut incoming_instructions,
            &SideReference::SideOne,
        );

        let expected_damage = (2.0 * (100.0 / SALT_CURE_DAMAGE_DIVISOR)) as i16;
        let expected_instructions = StateInstructions {
            percentage: 100.0,
            instruction_list: vec![Instruction::Damage(DamageInstruction {
                side_ref: SideReference::SideOne,
                damage_amount: expected_damage,
            })],
        };

        assert_eq!(expected_instructions, incoming_instructions)
    }

    #[test]
    fn test_volatile_masks_have_every_volatile_with_an_end_of_turn_effect() {
        let sides = [&SideReference::SideOne, &SideReference::SideTwo];
        for volatile_status in (0..128u8).map(PokemonVolatileStatus::from) {
            let mut residual_damage = false;
            let mut end_of_turn = false;
            for duration in 0..=2 {
                let mut state = State::default();
                state.side_one.volatile_statuses.insert(volatile_status);
                state.side_one.volatile_status_durations = crate::state::VolatileStatusDurations {
                    confusion: duration,
                    encore: duration,
                    lockedmove: duration,
                    slowstart: duration,
                    taunt: duration,
                    yawn: duration.min(1),
                    healblock: duration,
                    throatchop: duration,
                    partiallytrapped: duration,
                };

                let mut instructions = StateInstructions::default();
                end_of_turn_leech_seed(&mut state.clone(), sides, &mut instructions);
                end_of_turn_residual_volatiles(&mut state.clone(), sides, &mut instructions);
                residual_damage |= !instructions.instruction_list.is_empty();

                let mut instructions = StateInstructions::default();
                end_of_turn_volatiles(&mut state, sides, [false, false], &mut instructions);
                end_of_turn |= !instructions.instruction_list.is_empty();
            }

            assert!(
                !residual_damage || RESIDUAL_DAMAGE_VOLATILES & volatile_status.bit() != 0,
                "{}",
                volatile_status
            );
            assert!(
                !end_of_turn || END_OF_TURN_VOLATILES & volatile_status.bit() != 0,
                "{}",
                volatile_status
            );
        }
    }

    #[test]
    fn test_branch_lens_matches_a_vec_when_spilling() {
        for removed_index in 0..20 {
            let mut expected: Vec<usize> = (100..120).collect();
            let mut lens = BranchLens::new();
            for len in expected.iter() {
                lens.push(*len);
            }

            expected.remove(removed_index);
            lens.remove(removed_index);
            expected.remove(0);
            lens.remove(0);
            expected.push(200);
            lens.push(200);

            assert_eq!(expected.len(), lens.len);
            for (index, len) in expected.iter().enumerate() {
                assert_eq!(*len, lens.get(index));
            }
        }
    }

    #[test]
    fn test_chance_to_wake_up_with_no_turns_asleep_is_0() {
        assert_eq!(0.0, chance_to_wake_up(0, false));
    }

    #[test]
    #[cfg(any(feature = "gen4"))]
    fn test_gen4_25_percent_to_wake_after_1_sleep_turn() {
        assert_eq!(0.25, chance_to_wake_up(1, false));
    }

    #[test]
    #[cfg(any(feature = "gen4"))]
    fn test_gen4_100_percent_to_wake_after_4_sleep_turn() {
        assert_eq!(1.0, chance_to_wake_up(4, false));
    }
}
