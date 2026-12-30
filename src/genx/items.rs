#![allow(unused_variables)]
use super::abilities::{loses_secondaries_to_sheer_force, suppresses_abilities, Abilities};
use super::damage_calc::{
    effective_defending_types, move_type_effectiveness, move_type_effectiveness_against_types,
};
use super::generate_instructions::{apply_boost_instruction, immune_to_status};
use super::state::Terrain;
use crate::choices::{
    Choice, Choices, Effect, MoveCategory, MoveTarget, Secondary, StatBoosts, MOVES,
};
use crate::define_enum_with_from_str;
use crate::engine::generate_instructions::add_remove_status_instructions;
use crate::instruction::{
    ChangeItemInstruction, ChangeStatusInstruction, ChangeVolatileStatusDurationInstruction,
    DamageInstruction, HealInstruction, Instruction, RemoveVolatileStatusInstruction,
    StateInstructions,
};
use crate::pokemon::PokemonName;
use crate::state::{
    Pokemon, PokemonBoostableStat, PokemonStatus, PokemonType, Side, SideReference, State,
};
use std::cmp;

use super::state::PokemonVolatileStatus;

define_enum_with_from_str! {
    #[repr(u8)]
    #[derive(Debug, PartialEq, Clone, Copy)]
    Items {
        NONE,
        UNKNOWNITEM,
        ABSORBBULB,
        ADRENALINEORB,
        ADAMANTORB,
        ADAMANTCRYSTAL,
        AIRBALLOON,
        ASSAULTVEST,
        BABIRIBERRY,
        BLACKBELT,
        BLACKSLUDGE,
        BLACKGLASSES,
        BLANKPLATE,
        BOOSTERENERGY,
        CELLBATTERY,
        CHARCOAL,
        CHARTIBERRY,
        CHILANBERRY,
        CHOICEBAND,
        CHOICESPECS,
        CHOICESCARF,
        CHOPLEBERRY,
        COBABERRY,
        COLBURBERRY,
        COVERTCLOAK,
        CUSTAPBERRY,
        DRAGONFANG,
        DRAGONSCALE,
        DREADPLATE,
        EARTHPLATE,
        ELECTRICSEED,
        EXPERTBELT,
        EVIOLITE,
        FAIRYFEATHER,
        FISTPLATE,
        FLAMEORB,
        GRASSYSEED,
        HABANBERRY,
        KASIBBERRY,
        KEBIABERRY,
        LEFTOVERS,
        LIGHTCLAY,
        SCOPELENS,
        LIFEORB,
        LUSTROUSORB,
        LUSTROUSGLOBE,
        METALCOAT,
        MISTYSEED,
        MUSCLEBAND,
        MYSTICWATER,
        NEVERMELTICE,
        PINKBOW,
        POLKADOTBOW,
        OCCABERRY,
        ODDINCENSE,
        PASSHOBERRY,
        PAYAPABERRY,
        POISONBARB,
        POWERHERB,
        PSYCHICSEED,
        PUNCHINGGLOVE,
        RINDOBERRY,
        ROSELIBERRY,
        ROCKYHELMET,
        SEAINCENSE,
        SHARPBEAK,
        SPELLTAG,
        MIRACLESEED,
        SHELLBELL,
        SHUCABERRY,
        SILKSCARF,
        SILVERPOWDER,
        SKYPLATE,
        SOFTSAND,
        SOULDEW,
        GRISEOUSORB,
        GRISEOUSCORE,
        TANGABERRY,
        THROATSPRAY,
        THICKCLUB,
        TOXICORB,
        TOXICPLATE,
        TWISTEDSPOON,
        HARDSTONE,
        METALPOWDER,
        WACANBERRY,
        WAVEINCENSE,
        MAGNET,
        WEAKNESSPOLICY,
        WISEGLASSES,
        BLUNDERPOLICY,
        HEAVYDUTYBOOTS,
        CLEARAMULET,
        PROTECTIVEPADS,
        SHEDSHELL,
        YACHEBERRY,
        STONEPLATE,
        INSECTPLATE,
        SPOOKYPLATE,
        IRONBALL,
        IRONPLATE,
        FLAMEPLATE,
        SPLASHPLATE,
        MEADOWPLATE,
        ZAPPLATE,
        MINDPLATE,
        ICICLEPLATE,
        DRACOPLATE,
        PIXIEPLATE,
        LIGHTBALL,
        FOCUSSASH,
        ASPEARBERRY,
        CHERIBERRY,
        CHESTOBERRY,
        LUMBERRY,
        PECHABERRY,
        RAWSTBERRY,
        SITRUSBERRY,
        PETAYABERRY,
        SALACBERRY,
        LIECHIBERRY,
        NORMALGEM,
        BUGGEM,
        ELECTRICGEM,
        FIGHTINGGEM,
        GHOSTGEM,
        PSYCHICGEM,
        FLYINGGEM,
        STEELGEM,
        ICEGEM,
        POISONGEM,
        FIREGEM,
        DRAGONGEM,
        GROUNDGEM,
        WATERGEM,
        DARKGEM,
        ROCKGEM,
        GRASSGEM,
        FAIRYGEM,
        BUGMEMORY,
        FIGHTINGMEMORY,
        GHOSTMEMORY,
        PSYCHICMEMORY,
        FLYINGMEMORY,
        STEELMEMORY,
        ICEMEMORY,
        POISONMEMORY,
        FIREMEMORY,
        DRAGONMEMORY,
        GROUNDMEMORY,
        WATERMEMORY,
        DARKMEMORY,
        ROCKMEMORY,
        GRASSMEMORY,
        FAIRYMEMORY,
        ELECTRICMEMORY,
        WELLSPRINGMASK,
        HEARTHFLAMEMASK,
        CORNERSTONEMASK,
        WIDELENS,
        LOADEDDICE,
        RUSTEDSWORD,
        RUSTEDSHIELD,
        WHITEHERB,

        // mega stones
        VENUSAURITE,
        CHARIZARDITEX,
        CHARIZARDITEY,
        BLASTOISINITE,
        BEEDRILLITE,
        PIDGEOTITE,
        ALAKAZITE,
        SLOWBRONITE,
        GENGARITE,
        KANGASKHANITE,
        PINSIRITE,
        GYARADOSITE,
        AERODACTYLITE,
        MEWTWONITEX,
        MEWTWONITEY,
        AMPHAROSITE,
        STEELIXITE,
        SCIZORITE,
        HERACRONITE,
        HOUNDOOMINITE,
        TYRANITARITE,
        SCEPTILITE,
        BLAZIKENITE,
        SWAMPERTITE,
        GARDEVOIRITE,
        SABLENITE,
        MAWILITE,
        AGGRONITE,
        MEDICHAMITE,
        MANECTITE,
        SHARPEDONITE,
        CAMERUPTITE,
        ALTARIANITE,
        BANETTITE,
        ABSOLITE,
        GLALITITE,
        SALAMENCITE,
        METAGROSSITE,
        LATIASITE,
        LATIOSITE,
        LOPUNNITE,
        GARCHOMPITE,
        LUCARIONITE,
        ABOMASITE,
        GALLADITE,
        AUDINITE,
        DIANCITE,
        DRAGONINITE,
        CLEFABLITE,
        MEGANIUMITE,
        FERALIGITE,
        EMBOARITE,
        CHESNAUGHTITE,
        DELPHOXITE,
        GRENINJITE,
        CRABOMINITE,
        GOLURKITE,
        SCOVILLAINITE,
        GLIMMORANITE,
        FLOETTITE,
        VICTREEBELITE,
        STARMINITE,
        HAWLUCHANITE,
        SKARMORITE,
        MEOWSTICITE,
        FROSLASSITE,
        EXCADRITE,
        DRAMPANITE,
        CHIMECHITE,
        CHANDELURITE,
        STARAPTITE,
        SCOLIPITE,
        SCRAFTINITE,
        EELEKTROSSITE,
        PYROARITE,
        MALAMARITE,
        BARBARACITE,
        DRAGALGITE,
        FALINKSITE,
        RAICHUNITEX,
        RAICHUNITEY,
        DARKRANITE,
        GOLISOPITE,
        HEATRANITE,
        ABSOLITEZ,
        BAXCALIBRITE,
        GARCHOMPITEZ,
        LUCARIONITEZ,
        MAGEARNITE,
        TATSUGIRINITE,
        ZERAORITE,
        ZYGARDITE,
    },
    default = UNKNOWNITEM
}

pub fn is_choice_item(item: Items) -> bool {
    matches!(
        item,
        Items::CHOICEBAND | Items::CHOICESPECS | Items::CHOICESCARF
    )
}

fn can_activate_resist_berry(choice: &Choice) -> bool {
    choice.category != MoveCategory::Status
        && !matches!(
            choice.move_id,
            Choices::COMEUPPANCE
                | Choices::COUNTER
                | Choices::DRAGONRAGE
                | Choices::ENDEAVOR
                | Choices::FINALGAMBIT
                | Choices::FISSURE
                | Choices::GUILLOTINE
                | Choices::HORNDRILL
                | Choices::METALBURST
                | Choices::MIRRORCOAT
                | Choices::NATURESMADNESS
                | Choices::NIGHTSHADE
                | Choices::RUINATION
                | Choices::SEISMICTOSS
                | Choices::SHEERCOLD
                | Choices::SONICBOOM
                | Choices::SUPERFANG
        )
}

fn damage_reduction_berry(
    defending_pkmn: &mut Pokemon,
    defending_types: &(PokemonType, PokemonType),
    attacking_side_ref: &SideReference,
    choice: &mut Choice,
    berry: Items,
    pkmn_type: &PokemonType,
    instructions: &mut StateInstructions,
) {
    if &choice.move_type == pkmn_type
        && move_type_effectiveness_against_types(choice, defending_types) > 1.0
    {
        instructions
            .instruction_list
            .push(Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: attacking_side_ref.get_other_side(),
                current_item: berry,
                new_item: Items::NONE,
            }));
        defending_pkmn.item = Items::NONE;
        #[cfg(not(any(feature = "gen4", feature = "gen5")))]
        if choice.move_id == Choices::KNOCKOFF {
            choice.base_power = (choice.base_power * 1.5).floor();
        }
        choice.base_power /= 2.0;
    }
}

/*
NormalGem, FlyingGem, etc.
*/
fn power_up_gem(
    attacking_side_ref: &SideReference,
    attacking_pkmn: &mut Pokemon,
    choice: &mut Choice,
    gem_type: PokemonType,
    instructions: &mut StateInstructions,
) {
    if &choice.move_type == &gem_type {
        #[cfg(feature = "gen5")]
        {
            choice.base_power *= 1.5;
        }
        #[cfg(not(feature = "gen5"))]
        {
            choice.base_power *= 1.3;
        }

        instructions
            .instruction_list
            .push(Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: *attacking_side_ref,
                current_item: attacking_pkmn.item,
                new_item: Items::NONE,
            }));
        attacking_pkmn.item = Items::NONE;
    }
}

/*
Regarding berries:
    most berries (lum, sitrus, etc) activate right away when applicable, but there isn't
    logic in this engine to implement that. Attempting to activate these berries before the user's
    move AND at the end-of-turn should be accurate enough for a simulation. The item is
    removed after this is triggered so only one will take effect
*/
fn cure_status_and_confusion(
    side_ref: &SideReference,
    attacking_side: &mut Side,
    instructions: &mut StateInstructions,
) {
    let active_index = attacking_side.active_index;
    if attacking_side.get_active_immutable().status != PokemonStatus::NONE {
        add_remove_status_instructions(instructions, active_index, *side_ref, attacking_side);
    }
    if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CONFUSION)
    {
        let duration = attacking_side.volatile_status_durations.confusion;
        if duration != 0 {
            attacking_side.volatile_status_durations.confusion = 0;
            instructions
                .instruction_list
                .push(Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::CONFUSION,
                        amount: -1 * duration,
                    },
                ));
        }
        attacking_side
            .volatile_statuses
            .remove(&PokemonVolatileStatus::CONFUSION);
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: PokemonVolatileStatus::CONFUSION,
                },
            ));
    }
}

fn lum_berry(
    side_ref: &SideReference,
    attacking_side: &mut Side,
    instructions: &mut StateInstructions,
) {
    cure_status_and_confusion(side_ref, attacking_side, instructions);
    let active_pkmn = attacking_side.get_active();
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            current_item: Items::LUMBERRY,
            new_item: Items::NONE,
        }));
    active_pkmn.item = Items::NONE;
    cheek_pouch(side_ref, attacking_side, instructions);
}

fn cheek_pouch(side_ref: &SideReference, side: &mut Side, instructions: &mut StateInstructions) {
    let healing_is_blocked = side.healing_is_blocked();
    let active_pkmn = side.get_active();
    if active_pkmn.ability != Abilities::CHEEKPOUCH || active_pkmn.hp <= 0 || healing_is_blocked {
        return;
    }
    let heal_amount = cmp::min(active_pkmn.maxhp / 3, active_pkmn.maxhp - active_pkmn.hp);
    if heal_amount > 0 {
        active_pkmn.hp += heal_amount;
        instructions
            .instruction_list
            .push(Instruction::Heal(HealInstruction {
                side_ref: *side_ref,
                heal_amount,
            }));
    }
}

fn sitrus_berry(
    side_ref: &SideReference,
    attacking_side: &mut Side,
    instructions: &mut StateInstructions,
) {
    let active_pkmn = attacking_side.get_active();
    let heal_amount = cmp::min(active_pkmn.maxhp / 4, active_pkmn.maxhp - active_pkmn.hp);
    instructions
        .instruction_list
        .push(Instruction::Heal(HealInstruction {
            side_ref: *side_ref,
            heal_amount: heal_amount,
        }));
    active_pkmn.hp += heal_amount;
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            current_item: Items::SITRUSBERRY,
            new_item: Items::NONE,
        }));
    active_pkmn.item = Items::NONE;
    cheek_pouch(side_ref, attacking_side, instructions);
}

// A single-status-cure berry (Cheri/Chesto/Aspear/Pecha/Rawst): consume the berry and
// remove the active Pokemon's status. The caller's match guard ensures the held status is
// the one this berry cures, so `add_remove_status_instructions` removes the right status.
fn status_cure_berry(
    berry: Items,
    side_ref: &SideReference,
    attacking_side: &mut Side,
    instructions: &mut StateInstructions,
) {
    let active_index = attacking_side.active_index;
    let active_pkmn = attacking_side.get_active();
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            current_item: berry,
            new_item: Items::NONE,
        }));
    active_pkmn.item = Items::NONE;
    add_remove_status_instructions(instructions, active_index, *side_ref, attacking_side);
    cheek_pouch(side_ref, attacking_side, instructions);
}

fn boost_berry(
    side_ref: &SideReference,
    state: &mut State,
    stat: PokemonBoostableStat,
    instructions: &mut StateInstructions,
) {
    apply_boost_instruction(
        state.get_side(side_ref),
        &stat,
        &1,
        side_ref,
        side_ref,
        instructions,
    );
    let attacker = state.get_side(side_ref).get_active();
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            current_item: attacker.item,
            new_item: Items::NONE,
        }));
    attacker.item = Items::NONE;
}

pub fn is_berry(item: Items) -> bool {
    matches!(
        item,
        Items::ASPEARBERRY
            | Items::BABIRIBERRY
            | Items::CHARTIBERRY
            | Items::CHERIBERRY
            | Items::CHESTOBERRY
            | Items::CHILANBERRY
            | Items::CHOPLEBERRY
            | Items::COBABERRY
            | Items::COLBURBERRY
            | Items::CUSTAPBERRY
            | Items::HABANBERRY
            | Items::KASIBBERRY
            | Items::KEBIABERRY
            | Items::LIECHIBERRY
            | Items::LUMBERRY
            | Items::OCCABERRY
            | Items::PASSHOBERRY
            | Items::PAYAPABERRY
            | Items::PECHABERRY
            | Items::PETAYABERRY
            | Items::RAWSTBERRY
            | Items::RINDOBERRY
            | Items::ROSELIBERRY
            | Items::SALACBERRY
            | Items::SHUCABERRY
            | Items::SITRUSBERRY
            | Items::TANGABERRY
            | Items::WACANBERRY
            | Items::YACHEBERRY
    )
}

pub fn eat_stolen_berry(
    berry: Items,
    side_ref: &SideReference,
    side: &mut Side,
    instructions: &mut StateInstructions,
) {
    let active_index = side.active_index;
    let healing_is_blocked = side.healing_is_blocked();
    let active_pkmn = side.get_active();
    let cures_status = match berry {
        Items::ASPEARBERRY => active_pkmn.status == PokemonStatus::FREEZE,
        Items::CHERIBERRY => active_pkmn.status == PokemonStatus::PARALYZE,
        Items::CHESTOBERRY => active_pkmn.status == PokemonStatus::SLEEP,
        Items::PECHABERRY => matches!(
            active_pkmn.status,
            PokemonStatus::POISON | PokemonStatus::TOXIC
        ),
        Items::RAWSTBERRY => active_pkmn.status == PokemonStatus::BURN,
        _ => false,
    };
    if cures_status {
        add_remove_status_instructions(instructions, active_index, *side_ref, side);
    }
    match berry {
        Items::LUMBERRY => cure_status_and_confusion(side_ref, side, instructions),
        Items::SITRUSBERRY if !healing_is_blocked => {
            let active_pkmn = side.get_active();
            let heal_amount = cmp::min(active_pkmn.maxhp / 4, active_pkmn.maxhp - active_pkmn.hp);
            if heal_amount > 0 {
                active_pkmn.hp += heal_amount;
                instructions
                    .instruction_list
                    .push(Instruction::Heal(HealInstruction {
                        side_ref: *side_ref,
                        heal_amount,
                    }));
            }
        }
        Items::LIECHIBERRY | Items::PETAYABERRY | Items::SALACBERRY => {
            let stat = match berry {
                Items::LIECHIBERRY => PokemonBoostableStat::Attack,
                Items::PETAYABERRY => PokemonBoostableStat::SpecialAttack,
                _ => PokemonBoostableStat::Speed,
            };
            apply_boost_instruction(side, &stat, &1, side_ref, side_ref, instructions);
        }
        _ => {}
    }
    cheek_pouch(side_ref, side, instructions);
}

pub fn prevents_eating_berries(pokemon: &Pokemon) -> bool {
    pokemon.hp > 0
        && matches!(
            pokemon.ability,
            Abilities::UNNERVE | Abilities::ASONEGLASTRIER | Abilities::ASONESPECTRIER
        )
}

pub fn item_before_move(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let healing_is_blocked = attacking_side.item_and_ability_healing_is_blocked();
    let active_pkmn = attacking_side.get_active();
    // taken before borrowing the defender mutably: the resist berries need roost's effect on its types
    let defending_types =
        effective_defending_types(defending_side, defending_side.get_active_immutable());
    let berries_are_blocked = prevents_eating_berries(defending_side.get_active_immutable());
    let defending_pkmn = defending_side.get_active();
    match defending_pkmn.item {
        _ if !can_activate_resist_berry(choice) => {}
        Items::CHOPLEBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::CHOPLEBERRY,
            &PokemonType::FIGHTING,
            instructions,
        ),
        Items::BABIRIBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::BABIRIBERRY,
            &PokemonType::STEEL,
            instructions,
        ),
        Items::CHARTIBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::CHARTIBERRY,
            &PokemonType::ROCK,
            instructions,
        ),
        Items::CHILANBERRY => {
            // no type effectiveness check for chilan
            if &choice.move_type == &PokemonType::NORMAL {
                instructions.instruction_list.push(Instruction::ChangeItem(
                    ChangeItemInstruction {
                        side_ref: side_ref.get_other_side(),
                        current_item: Items::CHILANBERRY,
                        new_item: Items::NONE,
                    },
                ));
                defending_pkmn.item = Items::NONE;
                choice.base_power /= 2.0;
            }
        }
        Items::COBABERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::COBABERRY,
            &PokemonType::FLYING,
            instructions,
        ),
        Items::COLBURBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::COLBURBERRY,
            &PokemonType::DARK,
            instructions,
        ),
        Items::HABANBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::HABANBERRY,
            &PokemonType::DRAGON,
            instructions,
        ),
        Items::KASIBBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::KASIBBERRY,
            &PokemonType::GHOST,
            instructions,
        ),
        Items::KEBIABERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::KEBIABERRY,
            &PokemonType::POISON,
            instructions,
        ),
        Items::OCCABERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::OCCABERRY,
            &PokemonType::FIRE,
            instructions,
        ),
        Items::PASSHOBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::PASSHOBERRY,
            &PokemonType::WATER,
            instructions,
        ),
        Items::PAYAPABERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::PAYAPABERRY,
            &PokemonType::PSYCHIC,
            instructions,
        ),
        Items::RINDOBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::RINDOBERRY,
            &PokemonType::GRASS,
            instructions,
        ),
        Items::ROSELIBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::ROSELIBERRY,
            &PokemonType::FAIRY,
            instructions,
        ),
        Items::SHUCABERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::SHUCABERRY,
            &PokemonType::GROUND,
            instructions,
        ),
        Items::TANGABERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::TANGABERRY,
            &PokemonType::BUG,
            instructions,
        ),
        Items::WACANBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::WACANBERRY,
            &PokemonType::ELECTRIC,
            instructions,
        ),
        Items::YACHEBERRY => damage_reduction_berry(
            defending_pkmn,
            &defending_types,
            side_ref,
            choice,
            Items::YACHEBERRY,
            &PokemonType::ICE,
            instructions,
        ),
        _ => {}
    }
    match active_pkmn.item {
        Items::NORMALGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::NORMAL,
            instructions,
        ),
        Items::BUGGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::BUG,
            instructions,
        ),
        Items::ELECTRICGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::ELECTRIC,
            instructions,
        ),
        Items::FIGHTINGGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::FIGHTING,
            instructions,
        ),
        Items::GHOSTGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::GHOST,
            instructions,
        ),
        Items::PSYCHICGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::PSYCHIC,
            instructions,
        ),
        Items::FLYINGGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::FLYING,
            instructions,
        ),
        Items::STEELGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::STEEL,
            instructions,
        ),
        Items::ICEGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::ICE,
            instructions,
        ),
        Items::POISONGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::POISON,
            instructions,
        ),
        Items::FIREGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::FIRE,
            instructions,
        ),
        Items::DRAGONGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::DRAGON,
            instructions,
        ),
        Items::GROUNDGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::GROUND,
            instructions,
        ),
        Items::WATERGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::WATER,
            instructions,
        ),
        Items::DARKGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::DARK,
            instructions,
        ),
        Items::ROCKGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::ROCK,
            instructions,
        ),
        Items::GRASSGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::GRASS,
            instructions,
        ),
        Items::FAIRYGEM => power_up_gem(
            side_ref,
            active_pkmn,
            choice,
            PokemonType::FAIRY,
            instructions,
        ),
        Items::LUMBERRY
        | Items::SITRUSBERRY
        | Items::ASPEARBERRY
        | Items::CHERIBERRY
        | Items::CHESTOBERRY
        | Items::PECHABERRY
        | Items::RAWSTBERRY
        | Items::PETAYABERRY
        | Items::LIECHIBERRY
        | Items::SALACBERRY
            if berries_are_blocked => {}
        Items::LUMBERRY if active_pkmn.status != PokemonStatus::NONE => {
            lum_berry(side_ref, attacking_side, instructions)
        }
        Items::SITRUSBERRY
            if !healing_is_blocked
                && active_pkmn.ability == Abilities::GLUTTONY
                && active_pkmn.hp <= active_pkmn.maxhp / 2 =>
        {
            sitrus_berry(side_ref, attacking_side, instructions)
        }
        Items::SITRUSBERRY if !healing_is_blocked && active_pkmn.hp <= active_pkmn.maxhp / 4 => {
            sitrus_berry(side_ref, attacking_side, instructions)
        }
        Items::ASPEARBERRY if active_pkmn.status == PokemonStatus::FREEZE => {
            status_cure_berry(Items::ASPEARBERRY, side_ref, attacking_side, instructions)
        }
        Items::CHERIBERRY if active_pkmn.status == PokemonStatus::PARALYZE => {
            status_cure_berry(Items::CHERIBERRY, side_ref, attacking_side, instructions)
        }
        Items::CHESTOBERRY if active_pkmn.status == PokemonStatus::SLEEP => {
            status_cure_berry(Items::CHESTOBERRY, side_ref, attacking_side, instructions)
        }
        Items::PECHABERRY
            if active_pkmn.status == PokemonStatus::POISON
                || active_pkmn.status == PokemonStatus::TOXIC =>
        {
            status_cure_berry(Items::PECHABERRY, side_ref, attacking_side, instructions)
        }
        Items::RAWSTBERRY if active_pkmn.status == PokemonStatus::BURN => {
            status_cure_berry(Items::RAWSTBERRY, side_ref, attacking_side, instructions)
        }
        Items::PETAYABERRY if active_pkmn.hp <= active_pkmn.maxhp / 4 => boost_berry(
            side_ref,
            state,
            PokemonBoostableStat::SpecialAttack,
            instructions,
        ),
        Items::LIECHIBERRY if active_pkmn.hp <= active_pkmn.maxhp / 4 => {
            boost_berry(side_ref, state, PokemonBoostableStat::Attack, instructions)
        }
        Items::SALACBERRY if active_pkmn.hp <= active_pkmn.maxhp / 4 => {
            boost_berry(side_ref, state, PokemonBoostableStat::Speed, instructions)
        }
        Items::PROTECTIVEPADS => {
            choice.flags.contact = false;
        }
        _ => {}
    }
}

pub fn rocky_helmet_after_damage_hit(
    state: &mut State,
    attacking_side_ref: &SideReference,
    choice: &Choice,
    damage_dealt: i16,
    instructions: &mut StateInstructions,
) {
    if damage_dealt <= 0 || !choice.flags.contact {
        return;
    }
    let attacker = state.get_side(attacking_side_ref).get_active();
    let damage = cmp::min(attacker.maxhp / 6, attacker.hp);
    if attacker.ability != Abilities::MAGICGUARD && damage > 0 {
        attacker.hp -= damage;
        instructions
            .instruction_list
            .push(Instruction::Heal(HealInstruction {
                side_ref: *attacking_side_ref,
                heal_amount: -1 * damage,
            }));
    }
}

pub fn use_terrain_seed(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let active = state.get_side_immutable(side_ref).get_active_immutable();
    if active.hp > 0
        && matches!(
            active.item,
            Items::ELECTRICSEED | Items::GRASSYSEED | Items::MISTYSEED | Items::PSYCHICSEED
        )
    {
        item_on_switch_in(state, side_ref, instructions);
    }
}

pub fn item_on_switch_in(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let active_terrain = state.get_terrain();
    let switching_in_side = state.get_side(side_ref);
    let switching_in_pkmn = switching_in_side.get_active_immutable();
    match switching_in_pkmn.item {
        Items::ELECTRICSEED => {
            if active_terrain == Terrain::ELECTRICTERRAIN {
                if apply_boost_instruction(
                    switching_in_side,
                    &PokemonBoostableStat::Defense,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                ) {
                    state.get_side(side_ref).get_active().item = Items::NONE;
                    instructions.instruction_list.push(Instruction::ChangeItem(
                        ChangeItemInstruction {
                            side_ref: side_ref.clone(),
                            current_item: Items::ELECTRICSEED,
                            new_item: Items::NONE,
                        },
                    ));
                }
            }
        }
        Items::GRASSYSEED => {
            if active_terrain == Terrain::GRASSYTERRAIN {
                if apply_boost_instruction(
                    switching_in_side,
                    &PokemonBoostableStat::Defense,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                ) {
                    state.get_side(side_ref).get_active().item = Items::NONE;
                    instructions.instruction_list.push(Instruction::ChangeItem(
                        ChangeItemInstruction {
                            side_ref: side_ref.clone(),
                            current_item: Items::GRASSYSEED,
                            new_item: Items::NONE,
                        },
                    ));
                }
            }
        }
        Items::MISTYSEED => {
            if active_terrain == Terrain::MISTYTERRAIN {
                if apply_boost_instruction(
                    switching_in_side,
                    &PokemonBoostableStat::SpecialDefense,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                ) {
                    state.get_side(side_ref).get_active().item = Items::NONE;
                    instructions.instruction_list.push(Instruction::ChangeItem(
                        ChangeItemInstruction {
                            side_ref: side_ref.clone(),
                            current_item: Items::MISTYSEED,
                            new_item: Items::NONE,
                        },
                    ));
                }
            }
        }
        Items::PSYCHICSEED => {
            if active_terrain == Terrain::PSYCHICTERRAIN {
                if apply_boost_instruction(
                    switching_in_side,
                    &PokemonBoostableStat::SpecialDefense,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                ) {
                    state.get_side(side_ref).get_active().item = Items::NONE;
                    instructions.instruction_list.push(Instruction::ChangeItem(
                        ChangeItemInstruction {
                            side_ref: side_ref.clone(),
                            current_item: Items::PSYCHICSEED,
                            new_item: Items::NONE,
                        },
                    ));
                }
            }
        }
        _ => {}
    }
}

fn is_residual_berry(item: Items) -> bool {
    matches!(
        item,
        Items::LUMBERRY
            | Items::SITRUSBERRY
            | Items::ASPEARBERRY
            | Items::CHERIBERRY
            | Items::CHESTOBERRY
            | Items::PECHABERRY
            | Items::RAWSTBERRY
            | Items::PETAYABERRY
            | Items::LIECHIBERRY
            | Items::SALACBERRY
    )
}

fn eats_pinch_berry(pokemon: &Pokemon) -> bool {
    pokemon.hp <= pokemon.maxhp / 4
        || (pokemon.ability == Abilities::GLUTTONY && pokemon.hp <= pokemon.maxhp / 2)
}

#[inline]
pub fn berry_end_of_turn(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let item = state
        .get_side_immutable(side_ref)
        .get_active_immutable()
        .item;
    if is_residual_berry(item) {
        eat_residual_berry(state, side_ref, instructions);
    }
}

fn eat_residual_berry(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    if prevents_eating_berries(
        state
            .get_side_immutable(&side_ref.get_other_side())
            .get_active_immutable(),
    ) {
        return;
    }
    let attacking_side = state.get_side(side_ref);
    let healing_is_blocked = attacking_side.item_and_ability_healing_is_blocked();
    let is_confused = attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CONFUSION);
    let active_pkmn = attacking_side.get_active();
    match active_pkmn.item {
        Items::LUMBERRY if active_pkmn.status != PokemonStatus::NONE || is_confused => {
            lum_berry(side_ref, attacking_side, instructions)
        }
        Items::SITRUSBERRY if !healing_is_blocked && active_pkmn.hp <= active_pkmn.maxhp / 2 => {
            sitrus_berry(side_ref, attacking_side, instructions)
        }
        Items::ASPEARBERRY if active_pkmn.status == PokemonStatus::FREEZE => {
            status_cure_berry(Items::ASPEARBERRY, side_ref, attacking_side, instructions)
        }
        Items::CHERIBERRY if active_pkmn.status == PokemonStatus::PARALYZE => {
            status_cure_berry(Items::CHERIBERRY, side_ref, attacking_side, instructions)
        }
        Items::CHESTOBERRY if active_pkmn.status == PokemonStatus::SLEEP => {
            status_cure_berry(Items::CHESTOBERRY, side_ref, attacking_side, instructions)
        }
        Items::PECHABERRY
            if active_pkmn.status == PokemonStatus::POISON
                || active_pkmn.status == PokemonStatus::TOXIC =>
        {
            status_cure_berry(Items::PECHABERRY, side_ref, attacking_side, instructions)
        }
        Items::RAWSTBERRY if active_pkmn.status == PokemonStatus::BURN => {
            status_cure_berry(Items::RAWSTBERRY, side_ref, attacking_side, instructions)
        }
        Items::PETAYABERRY if eats_pinch_berry(active_pkmn) => boost_berry(
            side_ref,
            state,
            PokemonBoostableStat::SpecialAttack,
            instructions,
        ),
        Items::LIECHIBERRY if eats_pinch_berry(active_pkmn) => {
            boost_berry(side_ref, state, PokemonBoostableStat::Attack, instructions)
        }
        Items::SALACBERRY if eats_pinch_berry(active_pkmn) => {
            boost_berry(side_ref, state, PokemonBoostableStat::Speed, instructions)
        }
        _ => {}
    }
}

pub fn item_after_future_sight(
    state: &mut State,
    side_ref: &SideReference,
    hit_substitute: bool,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side(side_ref);
    let active = side.get_active_immutable();
    if active.hp == 0 {
        return;
    }
    let item = active.item;
    match item {
        Items::AIRBALLOON => {}
        Items::WEAKNESSPOLICY
            if !hit_substitute
                && move_type_effectiveness(MOVES.get(&Choices::FUTURESIGHT).unwrap(), side)
                    > 1.0 => {}
        _ => return,
    }
    side.get_active().item = Items::NONE;
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            current_item: item,
            new_item: Items::NONE,
        }));
    if item == Items::WEAKNESSPOLICY {
        for stat in [
            PokemonBoostableStat::Attack,
            PokemonBoostableStat::SpecialAttack,
        ] {
            apply_boost_instruction(side, &stat, &2, side_ref, side_ref, instructions);
        }
    }
}

pub fn is_residual_heal_item(item: Items) -> bool {
    matches!(item, Items::LEFTOVERS | Items::BLACKSLUDGE)
}

#[inline(never)]
pub fn item_on_residual_heal(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let attacking_side = state.get_side(side_ref);
    let active_pkmn = attacking_side.get_active();
    match active_pkmn.item {
        Items::BLACKSLUDGE => {
            if active_pkmn.has_type(&PokemonType::POISON) {
                if active_pkmn.hp < active_pkmn.maxhp {
                    let heal_amount =
                        cmp::min(active_pkmn.maxhp / 16, active_pkmn.maxhp - active_pkmn.hp);
                    let ins = Instruction::Heal(HealInstruction {
                        side_ref: side_ref.clone(),
                        heal_amount: heal_amount,
                    });
                    active_pkmn.hp += heal_amount;
                    instructions.instruction_list.push(ins);
                }
            } else if active_pkmn.ability != Abilities::MAGICGUARD {
                let damage_amount = cmp::min(active_pkmn.maxhp / 8, active_pkmn.hp);
                let ins = Instruction::Damage(DamageInstruction {
                    side_ref: side_ref.clone(),
                    damage_amount: damage_amount,
                });
                active_pkmn.hp -= damage_amount;
                instructions.instruction_list.push(ins);
            }
        }
        Items::LEFTOVERS => {
            let attacker = state.get_side(side_ref).get_active();
            if attacker.hp < attacker.maxhp {
                let heal_amount = cmp::min(attacker.maxhp / 16, attacker.maxhp - attacker.hp);
                let ins = Instruction::Heal(HealInstruction {
                    side_ref: side_ref.clone(),
                    heal_amount: heal_amount,
                });
                attacker.hp += heal_amount;
                instructions.instruction_list.push(ins);
            }
        }
        _ => {}
    }
}

pub fn is_end_of_turn_item(item: Items) -> bool {
    matches!(item, Items::FLAMEORB | Items::TOXICORB)
}

#[inline(never)]
pub fn item_end_of_turn(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let attacking_side = state.get_side(side_ref);
    let active_pkmn = attacking_side.get_active();
    match active_pkmn.item {
        Items::FLAMEORB => {
            if !immune_to_status(state, &MoveTarget::User, side_ref, &PokemonStatus::BURN) {
                let side = state.get_side(side_ref);
                let ins = Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: side_ref.clone(),
                    pokemon_index: side.active_index,
                    new_status: PokemonStatus::BURN,
                    old_status: PokemonStatus::NONE,
                });
                side.get_active().status = PokemonStatus::BURN;
                instructions.instruction_list.push(ins);
            }
        }
        Items::TOXICORB => {
            if !immune_to_status(state, &MoveTarget::User, side_ref, &PokemonStatus::TOXIC) {
                let side = state.get_side(side_ref);
                let ins = Instruction::ChangeStatus(ChangeStatusInstruction {
                    side_ref: side_ref.clone(),
                    pokemon_index: side.active_index,
                    new_status: PokemonStatus::TOXIC,
                    old_status: PokemonStatus::NONE,
                });
                side.get_active().status = PokemonStatus::TOXIC;
                instructions.instruction_list.push(ins);
            }
        }
        _ => {}
    }
}

pub fn item_modify_attack_against(
    state: &State,
    attacking_choice: &mut Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    match defending_side.get_active_immutable().item {
        Items::ABSORBBULB => {
            if attacking_choice.move_type == PokemonType::WATER {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 1,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                    }),
                    target: MoveTarget::Opponent,
                });
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::Opponent,
                });
            }
        }
        Items::AIRBALLOON => {
            if attacking_choice.move_type == PokemonType::GROUND
                && attacking_choice.move_id != Choices::THOUSANDARROWS
                && !defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SMACKDOWN)
            {
                attacking_choice.base_power = 0.0;
            }
        }
        Items::ASSAULTVEST => {
            if attacking_choice.targets_special_defense() {
                attacking_choice.base_power /= 1.5;
            }
        }
        Items::METALPOWDER if attacking_side.get_active_immutable().id == PokemonName::DITTO => {
            attacking_choice.base_power /= 1.5;
        }
        Items::CELLBATTERY => {
            if attacking_choice.move_type == PokemonType::ELECTRIC {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::Boost(StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                    }),
                    target: MoveTarget::Opponent,
                });
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::Opponent,
                });
            }
        }
        Items::EVIOLITE => {
            attacking_choice.base_power /= 1.5;
        }
        Items::WEAKNESSPOLICY => {
            if attacking_choice.category != MoveCategory::Status
                && attacking_choice
                    .move_id
                    .fixed_damage(
                        attacking_side.get_active_immutable(),
                        defending_side.get_active_immutable(),
                    )
                    .is_none()
                && move_type_effectiveness(attacking_choice, defending_side) > 1.0
            {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::Boost(StatBoosts {
                        attack: 2,
                        defense: 0,
                        special_attack: 2,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                    }),
                    target: MoveTarget::Opponent,
                });
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::Opponent,
                });
            }
        }
        Items::SOULDEW => {
            if defending_side.get_active_immutable().id == PokemonName::LATIOS
                || defending_side.get_active_immutable().id == PokemonName::LATIAS
            {
                #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
                if attacking_choice.category == MoveCategory::Special {
                    attacking_choice.base_power /= 1.5;
                }
            }
        }
        _ => {}
    }
}

pub fn item_modify_attack_being_used(
    state: &State,
    attacking_choice: &mut Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    match attacking_side.get_active_immutable().item {
        Items::WELLSPRINGMASK => match attacking_side.get_active_immutable().id {
            PokemonName::OGERPONWELLSPRING | PokemonName::OGERPONWELLSPRINGTERA => {
                attacking_choice.base_power *= 1.2;
            }
            _ => {}
        },
        Items::HEARTHFLAMEMASK => match attacking_side.get_active_immutable().id {
            PokemonName::OGERPONHEARTHFLAME | PokemonName::OGERPONHEARTHFLAMETERA => {
                attacking_choice.base_power *= 1.2;
            }
            _ => {}
        },
        Items::CORNERSTONEMASK => match attacking_side.get_active_immutable().id {
            PokemonName::OGERPONCORNERSTONE | PokemonName::OGERPONCORNERSTONETERA => {
                attacking_choice.base_power *= 1.2;
            }
            _ => {}
        },
        Items::BLACKBELT => {
            if attacking_choice.move_type == PokemonType::FIGHTING {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::BLACKGLASSES => {
            if attacking_choice.move_type == PokemonType::DARK {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::CHARCOAL => {
            if attacking_choice.move_type == PokemonType::FIRE {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::CHOICEBAND => {
            if attacking_choice.category == MoveCategory::Physical {
                attacking_choice.base_power *= 1.5;
            }
        }
        Items::CHOICESPECS => {
            if attacking_choice.category == MoveCategory::Special {
                attacking_choice.base_power *= 1.5;
            }
        }
        Items::DRAGONFANG | Items::DRAGONSCALE => {
            if attacking_choice.move_type == PokemonType::DRAGON {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::EXPERTBELT => {
            if move_type_effectiveness(attacking_choice, defending_side) > 1.0 {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::FAIRYFEATHER => {
            if attacking_choice.move_type == PokemonType::FAIRY {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::LIFEORB => {
            if attacking_choice.category != MoveCategory::Status {
                attacking_choice.base_power *= 1.3;

                #[cfg(feature = "gen4")]
                if !defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE)
                    && attacking_side.get_active_immutable().ability != Abilities::MAGICGUARD
                {
                    attacking_choice.add_or_create_secondaries(Secondary {
                        chance: 100.0,
                        effect: Effect::Heal(-0.1),
                        target: MoveTarget::User,
                    });
                }

                #[cfg(not(feature = "gen4"))]
                let negated_by_sheer_force = attacking_side.get_active_immutable().ability
                    == Abilities::SHEERFORCE
                    && !suppresses_abilities(defending_side.get_active_immutable())
                    && loses_secondaries_to_sheer_force(&attacking_choice.move_id);

                #[cfg(not(feature = "gen4"))]
                if attacking_side.get_active_immutable().ability != Abilities::MAGICGUARD
                    && !negated_by_sheer_force
                {
                    attacking_choice.add_or_create_secondaries(Secondary {
                        chance: 100.0,
                        effect: Effect::Heal(-0.1),
                        target: MoveTarget::User,
                    });
                }
            }
        }
        Items::METALCOAT => {
            if attacking_choice.move_type == PokemonType::STEEL {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::MUSCLEBAND => {
            if attacking_choice.category == MoveCategory::Physical {
                attacking_choice.base_power *= 1.1;
            }
        }
        Items::MYSTICWATER => {
            if attacking_choice.move_type == PokemonType::WATER {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::NEVERMELTICE => {
            if attacking_choice.move_type == PokemonType::ICE {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::PINKBOW | Items::POLKADOTBOW => {
            if attacking_choice.move_type == PokemonType::NORMAL {
                attacking_choice.base_power *= 1.1;
            }
        }
        Items::ODDINCENSE => {
            if attacking_choice.move_type == PokemonType::PSYCHIC {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::POISONBARB => {
            if attacking_choice.move_type == PokemonType::POISON {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::PUNCHINGGLOVE => {
            if attacking_choice.flags.punch {
                attacking_choice.base_power *= 1.1;
                attacking_choice.flags.contact = false
            }
        }
        Items::SEAINCENSE => {
            if attacking_choice.move_type == PokemonType::WATER {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::SHARPBEAK => {
            if attacking_choice.move_type == PokemonType::FLYING {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::SHELLBELL => {
            attacking_choice.drain = Some(0.125);
        }
        Items::SILKSCARF => {
            if attacking_choice.move_type == PokemonType::NORMAL {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::SILVERPOWDER => {
            if attacking_choice.move_type == PokemonType::BUG {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::SOFTSAND => {
            if attacking_choice.move_type == PokemonType::GROUND {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::SPELLTAG => {
            if attacking_choice.move_type == PokemonType::GHOST {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::MIRACLESEED => {
            if attacking_choice.move_type == PokemonType::GRASS {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::SOULDEW => {
            if attacking_side.get_active_immutable().id == PokemonName::LATIOS
                || attacking_side.get_active_immutable().id == PokemonName::LATIAS
            {
                #[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
                if attacking_choice.category == MoveCategory::Special {
                    attacking_choice.base_power *= 1.5;
                }

                #[cfg(not(any(feature = "gen4", feature = "gen5", feature = "gen6")))]
                if attacking_choice.move_type == PokemonType::DRAGON
                    || attacking_choice.move_type == PokemonType::PSYCHIC
                {
                    attacking_choice.base_power *= 1.2;
                }
            }
        }
        Items::GRISEOUSORB | Items::GRISEOUSCORE => {
            if [PokemonName::GIRATINAORIGIN, PokemonName::GIRATINA]
                .contains(&attacking_side.get_active_immutable().id)
            {
                if attacking_choice.move_type == PokemonType::DRAGON
                    || attacking_choice.move_type == PokemonType::GHOST
                {
                    attacking_choice.base_power *= 1.2;
                }
            }
        }
        Items::LUSTROUSORB | Items::LUSTROUSGLOBE => {
            if [PokemonName::PALKIAORIGIN, PokemonName::PALKIA]
                .contains(&attacking_side.get_active_immutable().id)
            {
                if attacking_choice.move_type == PokemonType::DRAGON
                    || attacking_choice.move_type == PokemonType::WATER
                {
                    attacking_choice.base_power *= 1.2;
                }
            }
        }
        Items::ADAMANTORB | Items::ADAMANTCRYSTAL => {
            if [PokemonName::DIALGAORIGIN, PokemonName::DIALGA]
                .contains(&attacking_side.get_active_immutable().id)
            {
                if attacking_choice.move_type == PokemonType::DRAGON
                    || attacking_choice.move_type == PokemonType::STEEL
                {
                    attacking_choice.base_power *= 1.2;
                }
            }
        }
        Items::THROATSPRAY => {
            if attacking_choice.flags.sound {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 1,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                    }),
                    target: MoveTarget::User,
                });
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::User,
                });
            }
        }
        Items::THICKCLUB => match attacking_side.get_active_immutable().id {
            PokemonName::CUBONE
            | PokemonName::MAROWAK
            | PokemonName::MAROWAKALOLA
            | PokemonName::MAROWAKALOLATOTEM => {
                attacking_choice.base_power *= 2.0;
            }
            _ => {}
        },
        Items::TWISTEDSPOON => {
            if attacking_choice.move_type == PokemonType::PSYCHIC {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::HARDSTONE => {
            if attacking_choice.move_type == PokemonType::ROCK {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::WAVEINCENSE => {
            if attacking_choice.move_type == PokemonType::WATER {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::MAGNET => {
            if attacking_choice.move_type == PokemonType::ELECTRIC {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::WISEGLASSES => {
            if attacking_choice.category == MoveCategory::Special {
                attacking_choice.base_power *= 1.1;
            }
        }
        Items::FISTPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::FIGHTING;
            }
            if attacking_choice.move_type == PokemonType::FIGHTING {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::SKYPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::FLYING;
            }
            if attacking_choice.move_type == PokemonType::FLYING {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::TOXICPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::POISON;
            }
            if attacking_choice.move_type == PokemonType::POISON {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::EARTHPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::GROUND;
            }
            if attacking_choice.move_type == PokemonType::GROUND {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::STONEPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::ROCK;
            }
            if attacking_choice.move_type == PokemonType::ROCK {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::INSECTPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::BUG;
            }
            if attacking_choice.move_type == PokemonType::BUG {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::SPOOKYPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::GHOST;
            }
            if attacking_choice.move_type == PokemonType::GHOST {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::IRONPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::STEEL;
            }
            if attacking_choice.move_type == PokemonType::STEEL {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::FLAMEPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::FIRE;
            }
            if attacking_choice.move_type == PokemonType::FIRE {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::SPLASHPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::WATER;
            }
            if attacking_choice.move_type == PokemonType::WATER {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::MEADOWPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::GRASS;
            }
            if attacking_choice.move_type == PokemonType::GRASS {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::ZAPPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::ELECTRIC;
            }
            if attacking_choice.move_type == PokemonType::ELECTRIC {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::MINDPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::PSYCHIC;
            }
            if attacking_choice.move_type == PokemonType::PSYCHIC {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::ICICLEPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::ICE;
            }
            if attacking_choice.move_type == PokemonType::ICE {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::DRACOPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::DRAGON;
            }
            if attacking_choice.move_type == PokemonType::DRAGON {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::DREADPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::DARK;
            }
            if attacking_choice.move_type == PokemonType::DARK {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::PIXIEPLATE => {
            if attacking_choice.move_id == Choices::JUDGMENT {
                attacking_choice.move_type = PokemonType::FAIRY;
            }
            if attacking_choice.move_type == PokemonType::FAIRY {
                attacking_choice.base_power *= 1.2;
            }
        }
        Items::LIGHTBALL => {
            if attacking_side
                .get_active_immutable()
                .id
                .is_pikachu_variant()
            {
                attacking_choice.base_power *= 2.0;
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUSES: [PokemonStatus; 7] = [
        PokemonStatus::NONE,
        PokemonStatus::BURN,
        PokemonStatus::SLEEP,
        PokemonStatus::FREEZE,
        PokemonStatus::PARALYZE,
        PokemonStatus::POISON,
        PokemonStatus::TOXIC,
    ];

    fn items_that_do_something(
        effect: fn(&mut State, &SideReference, &mut StateInstructions),
    ) -> Vec<Items> {
        let mut items = vec![];
        for item in (0..=u8::MAX).map(Items::from) {
            for status in STATUSES {
                for confused in [false, true] {
                    let mut state = State::default();
                    if confused {
                        state
                            .side_one
                            .volatile_statuses
                            .insert(PokemonVolatileStatus::CONFUSION);
                    }
                    let active = state.side_one.get_active();
                    active.item = item;
                    active.status = status;
                    active.hp = 1;

                    let mut instructions = StateInstructions::default();
                    effect(&mut state, &SideReference::SideOne, &mut instructions);
                    if !instructions.instruction_list.is_empty() && !items.contains(&item) {
                        items.push(item);
                    }
                }
            }
        }
        items
    }

    fn items_where(guard: fn(Items) -> bool) -> Vec<Items> {
        let mut items = vec![];
        for item in (0..=u8::MAX).map(Items::from) {
            if guard(item) && !items.contains(&item) {
                items.push(item);
            }
        }
        items
    }

    #[test]
    fn test_is_residual_berry_has_every_residual_berry() {
        assert_eq!(
            items_that_do_something(eat_residual_berry),
            items_where(is_residual_berry)
        );
    }

    #[test]
    fn test_is_residual_heal_item_has_every_residual_heal_item() {
        assert_eq!(
            items_that_do_something(item_on_residual_heal),
            items_where(is_residual_heal_item)
        );
    }

    #[test]
    fn test_is_end_of_turn_item_has_every_end_of_turn_item() {
        assert_eq!(
            items_that_do_something(item_end_of_turn),
            items_where(is_end_of_turn_item)
        );
    }
}
