#![allow(unused_variables)]
use super::abilities::{sheer_force_applies, Abilities};
use super::damage_calc::{effectiveness_of_hit, type_effectiveness_modifier};
use super::generate_instructions::{apply_boost_instruction, immune_to_status};
use super::state::{PokemonVolatileStatus, Terrain, Weather};
use crate::choices::{
    Choice, Choices, Effect, MoveCategory, MoveTarget, Secondary, StatBoosts, MOVES,
};
use crate::define_enum_with_from_str;
use crate::engine::generate_instructions::add_remove_status_instructions;
use crate::instruction::{
    ChangeItemInstruction, ChangeStatusInstruction, DamageInstruction, DisableMoveInstruction,
    HealInstruction, Instruction, StateInstructions,
};
use crate::pokemon::PokemonName;
use crate::state::{
    Pokemon, PokemonBoostableStat, PokemonStatus, PokemonType, Side, SideReference, State,
};
use std::cmp;

/// How long a weather set by a Pokémon holding `item` lasts: 8 turns with the matching rock.
/// A weather that never ends (negative `turns`) stays so.
pub fn weather_turns(item: Items, weather: Weather, turns: i8) -> i8 {
    let rock = match weather {
        Weather::SUN => Items::HEATROCK,
        Weather::RAIN => Items::DAMPROCK,
        Weather::SAND => Items::SMOOTHROCK,
        Weather::HAIL | Weather::SNOW => Items::ICYROCK,
        _ => return turns,
    };
    if turns > 0 && item == rock {
        8
    } else {
        turns
    }
}

/// How long a terrain set by a Pokémon holding `item` lasts: 8 turns with a Terrain Extender.
pub fn terrain_turns(item: Items) -> i8 {
    if item == Items::TERRAINEXTENDER {
        8
    } else {
        5
    }
}

define_enum_with_from_str! {
    #[repr(i16)]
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
        BIGROOT,
        BRIGHTPOWDER,
        DAMPROCK,
        EJECTBUTTON,
        HEATROCK,
        ICYROCK,
        KINGSROCK,
        LEEK,
        LIGHTCLAY,
        MENTALHERB,
        QUICKCLAW,
        REDCARD,
        SCOPELENS,
        SMOOTHROCK,
        TERRAINEXTENDER,
    },
    default = UNKNOWNITEM
}

pub fn get_choice_move_disable_instructions(
    pkmn: &Pokemon,
    side_ref: &SideReference,
    move_name: &Choices,
) -> Vec<Instruction> {
    let mut moves_to_disable = vec![];
    let mut iter = pkmn.moves.into_iter();
    while let Some(p) = iter.next() {
        if &p.id != move_name && p.disabled == false {
            moves_to_disable.push(Instruction::DisableMove(DisableMoveInstruction {
                side_ref: *side_ref,
                move_index: iter.pokemon_move_index,
            }));
        }
    }
    moves_to_disable
}

/// After `pkmn` eats `berry`: it is kept for Harvest, and Cheek Pouch restores a third of its HP
fn ate_berry(
    side_ref: &SideReference,
    pkmn: &mut Pokemon,
    berry: Items,
    instructions: &mut StateInstructions,
) {
    if pkmn.eaten_berry != berry {
        instructions
            .instruction_list
            .push(Instruction::ChangeEatenBerry(ChangeItemInstruction {
                side_ref: *side_ref,
                item_change: berry as i16 - pkmn.eaten_berry as i16,
            }));
        pkmn.eaten_berry = berry;
    }
    if pkmn.ability != Abilities::CHEEKPOUCH || pkmn.hp == 0 {
        return;
    }
    let heal_amount = cmp::min(pkmn.maxhp / 3, pkmn.maxhp - pkmn.hp);
    if heal_amount > 0 {
        instructions
            .instruction_list
            .push(Instruction::Heal(HealInstruction {
                side_ref: *side_ref,
                heal_amount,
            }));
        pkmn.hp += heal_amount;
    }
}

/// A resist Berry answers a damaging move whose damage is calculated: not a Status move of its
/// type, nor a fixed amount like Counter's
fn resist_berry_can_answer(choice: &Choice) -> bool {
    choice.category != MoveCategory::Status
        && !matches!(
            choice.move_id,
            Choices::COUNTER | Choices::MIRRORCOAT | Choices::METALBURST | Choices::COMEUPPANCE
        )
}

fn damage_reduction_berry(
    defending_pkmn: &mut Pokemon,
    choice: &mut Choice,
    pkmn_type: &PokemonType,
) {
    if resist_berry_can_answer(choice)
        && &choice.move_type == pkmn_type
        && type_effectiveness_modifier(pkmn_type, &defending_pkmn) > 1.0
    {
        choice.base_power /= 2.0;
        choice.uses_target_berry = true;
    }
}

/*
NormalGem, FlyingGem, etc.
*/
fn power_up_gem(choice: &mut Choice, gem_type: PokemonType) {
    if &choice.move_type == &gem_type {
        #[cfg(feature = "gen5")]
        {
            choice.base_power *= 1.5;
        }
        #[cfg(not(feature = "gen5"))]
        {
            choice.base_power *= 1.3;
        }
        choice.uses_gem = true;
    }
}

/*
Regarding berries:
    most berries (lum, sitrus, etc) activate right away when applicable, but there isn't
    logic in this engine to implement that. Attempting to activate these berries before the user's
    move AND at the end-of-turn should be accurate enough for a simulation. The item is
    removed after this is triggered so only one will take effect
*/
fn lum_berry(
    side_ref: &SideReference,
    attacking_side: &mut Side,
    instructions: &mut StateInstructions,
) {
    let active_index = attacking_side.active_index;
    let active_pkmn = attacking_side.get_active();
    instructions
        .instruction_list
        .push(Instruction::ChangeStatus(ChangeStatusInstruction {
            side_ref: *side_ref,
            pokemon_index: active_index,
            new_status: PokemonStatus::NONE,
            old_status: active_pkmn.status,
        }));
    active_pkmn.status = PokemonStatus::NONE;
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            item_change: Items::NONE as i16 - Items::LUMBERRY as i16,
        }));
    active_pkmn.item = Items::NONE;
    ate_berry(side_ref, active_pkmn, Items::LUMBERRY, instructions);
}

/// Big Root's boost to HP drained by moves and Leech Seed
pub const BIG_ROOT_MULTIPLIER: f32 = 1.3;

pub fn is_berry(item: Items) -> bool {
    matches!(
        item,
        Items::BABIRIBERRY
            | Items::CHARTIBERRY
            | Items::CHILANBERRY
            | Items::CHOPLEBERRY
            | Items::COBABERRY
            | Items::COLBURBERRY
            | Items::CUSTAPBERRY
            | Items::HABANBERRY
            | Items::KASIBBERRY
            | Items::KEBIABERRY
            | Items::OCCABERRY
            | Items::PASSHOBERRY
            | Items::PAYAPABERRY
            | Items::RINDOBERRY
            | Items::ROSELIBERRY
            | Items::SHUCABERRY
            | Items::TANGABERRY
            | Items::WACANBERRY
            | Items::YACHEBERRY
            | Items::ASPEARBERRY
            | Items::CHERIBERRY
            | Items::CHESTOBERRY
            | Items::LUMBERRY
            | Items::PECHABERRY
            | Items::RAWSTBERRY
            | Items::SITRUSBERRY
            | Items::PETAYABERRY
            | Items::SALACBERRY
            | Items::LIECHIBERRY
    )
}

/// Unnerve (and As One) keeps the opposing Pokemon from eating Berries
pub fn unnerves(ability: Abilities) -> bool {
    matches!(
        ability,
        Abilities::UNNERVE | Abilities::ASONEGLASTRIER | Abilities::ASONESPECTRIER
    )
}

/// The item that takes effect: none for a Berry its holder is unnerved from eating
fn usable_item(item: Items, opponent_ability: Abilities) -> Items {
    if is_berry(item) && unnerves(opponent_ability) {
        Items::NONE
    } else {
        item
    }
}

/// Fling's base power with this item held; 0 for an item that cannot be flung
pub fn fling_base_power(item: Items) -> f32 {
    match item {
        Items::AIRBALLOON
        | Items::BABIRIBERRY
        | Items::CHARTIBERRY
        | Items::CHILANBERRY
        | Items::CHOICEBAND
        | Items::CHOICESPECS
        | Items::CHOICESCARF
        | Items::CHOPLEBERRY
        | Items::COBABERRY
        | Items::COLBURBERRY
        | Items::CUSTAPBERRY
        | Items::ELECTRICSEED
        | Items::EXPERTBELT
        | Items::FAIRYFEATHER
        | Items::GRASSYSEED
        | Items::HABANBERRY
        | Items::KASIBBERRY
        | Items::KEBIABERRY
        | Items::LEFTOVERS
        | Items::MISTYSEED
        | Items::MUSCLEBAND
        | Items::OCCABERRY
        | Items::ODDINCENSE
        | Items::PASSHOBERRY
        | Items::PAYAPABERRY
        | Items::POWERHERB
        | Items::PSYCHICSEED
        | Items::RINDOBERRY
        | Items::ROSELIBERRY
        | Items::SEAINCENSE
        | Items::SHUCABERRY
        | Items::SILKSCARF
        | Items::SILVERPOWDER
        | Items::SOFTSAND
        | Items::TANGABERRY
        | Items::METALPOWDER
        | Items::WACANBERRY
        | Items::WAVEINCENSE
        | Items::WISEGLASSES
        | Items::SHEDSHELL
        | Items::YACHEBERRY
        | Items::FOCUSSASH
        | Items::ASPEARBERRY
        | Items::CHERIBERRY
        | Items::CHESTOBERRY
        | Items::LUMBERRY
        | Items::PECHABERRY
        | Items::RAWSTBERRY
        | Items::SITRUSBERRY
        | Items::PETAYABERRY
        | Items::SALACBERRY
        | Items::LIECHIBERRY
        | Items::WIDELENS
        | Items::WHITEHERB
        | Items::BIGROOT
        | Items::BRIGHTPOWDER
        | Items::MENTALHERB
        | Items::REDCARD
        | Items::SMOOTHROCK => 10.0,
        Items::ABSORBBULB
        | Items::ADRENALINEORB
        | Items::BLACKBELT
        | Items::BLACKSLUDGE
        | Items::BLACKGLASSES
        | Items::BOOSTERENERGY
        | Items::CELLBATTERY
        | Items::CHARCOAL
        | Items::COVERTCLOAK
        | Items::DRAGONSCALE
        | Items::FLAMEORB
        | Items::LIFEORB
        | Items::METALCOAT
        | Items::MYSTICWATER
        | Items::NEVERMELTICE
        | Items::PUNCHINGGLOVE
        | Items::SPELLTAG
        | Items::MIRACLESEED
        | Items::SHELLBELL
        | Items::SOULDEW
        | Items::THROATSPRAY
        | Items::TOXICORB
        | Items::TWISTEDSPOON
        | Items::MAGNET
        | Items::CLEARAMULET
        | Items::PROTECTIVEPADS
        | Items::LIGHTBALL
        | Items::LOADEDDICE
        | Items::EJECTBUTTON
        | Items::KINGSROCK
        | Items::LIGHTCLAY
        | Items::SCOPELENS => 30.0,
        Items::EVIOLITE | Items::ICYROCK => 40.0,
        Items::SHARPBEAK
        | Items::BUGMEMORY
        | Items::FIGHTINGMEMORY
        | Items::GHOSTMEMORY
        | Items::PSYCHICMEMORY
        | Items::FLYINGMEMORY
        | Items::STEELMEMORY
        | Items::ICEMEMORY
        | Items::POISONMEMORY
        | Items::FIREMEMORY
        | Items::DRAGONMEMORY
        | Items::GROUNDMEMORY
        | Items::WATERMEMORY
        | Items::DARKMEMORY
        | Items::ROCKMEMORY
        | Items::GRASSMEMORY
        | Items::FAIRYMEMORY
        | Items::ELECTRICMEMORY => 50.0,
        Items::ADAMANTORB
        | Items::LUSTROUSORB
        | Items::ROCKYHELMET
        | Items::GRISEOUSORB
        | Items::WELLSPRINGMASK
        | Items::HEARTHFLAMEMASK
        | Items::CORNERSTONEMASK
        | Items::DAMPROCK
        | Items::HEATROCK
        | Items::LEEK
        | Items::TERRAINEXTENDER => 60.0,
        Items::DRAGONFANG | Items::POISONBARB => 70.0,
        Items::ASSAULTVEST
        | Items::WEAKNESSPOLICY
        | Items::BLUNDERPOLICY
        | Items::HEAVYDUTYBOOTS
        | Items::VENUSAURITE
        | Items::CHARIZARDITEX
        | Items::CHARIZARDITEY
        | Items::BLASTOISINITE
        | Items::BEEDRILLITE
        | Items::PIDGEOTITE
        | Items::ALAKAZITE
        | Items::SLOWBRONITE
        | Items::GENGARITE
        | Items::KANGASKHANITE
        | Items::PINSIRITE
        | Items::GYARADOSITE
        | Items::AERODACTYLITE
        | Items::MEWTWONITEX
        | Items::MEWTWONITEY
        | Items::AMPHAROSITE
        | Items::STEELIXITE
        | Items::SCIZORITE
        | Items::HERACRONITE
        | Items::HOUNDOOMINITE
        | Items::TYRANITARITE
        | Items::SCEPTILITE
        | Items::BLAZIKENITE
        | Items::SWAMPERTITE
        | Items::GARDEVOIRITE
        | Items::SABLENITE
        | Items::MAWILITE
        | Items::AGGRONITE
        | Items::MEDICHAMITE
        | Items::MANECTITE
        | Items::SHARPEDONITE
        | Items::CAMERUPTITE
        | Items::ALTARIANITE
        | Items::BANETTITE
        | Items::ABSOLITE
        | Items::GLALITITE
        | Items::SALAMENCITE
        | Items::METAGROSSITE
        | Items::LATIASITE
        | Items::LATIOSITE
        | Items::LOPUNNITE
        | Items::GARCHOMPITE
        | Items::LUCARIONITE
        | Items::ABOMASITE
        | Items::GALLADITE
        | Items::AUDINITE
        | Items::DIANCITE
        | Items::DRAGONINITE
        | Items::CLEFABLITE
        | Items::MEGANIUMITE
        | Items::FERALIGITE
        | Items::EMBOARITE
        | Items::CHESNAUGHTITE
        | Items::DELPHOXITE
        | Items::GRENINJITE
        | Items::CRABOMINITE
        | Items::GOLURKITE
        | Items::SCOVILLAINITE
        | Items::GLIMMORANITE
        | Items::FLOETTITE
        | Items::VICTREEBELITE
        | Items::STARMINITE
        | Items::HAWLUCHANITE
        | Items::SKARMORITE
        | Items::MEOWSTICITE
        | Items::FROSLASSITE
        | Items::EXCADRITE
        | Items::DRAMPANITE
        | Items::CHIMECHITE
        | Items::CHANDELURITE
        | Items::STARAPTITE
        | Items::SCOLIPITE
        | Items::SCRAFTINITE
        | Items::EELEKTROSSITE
        | Items::PYROARITE
        | Items::MALAMARITE
        | Items::BARBARACITE
        | Items::DRAGALGITE
        | Items::FALINKSITE
        | Items::RAICHUNITEX
        | Items::RAICHUNITEY
        | Items::DARKRANITE
        | Items::GOLISOPITE
        | Items::HEATRANITE
        | Items::ABSOLITEZ
        | Items::BAXCALIBRITE
        | Items::GARCHOMPITEZ
        | Items::LUCARIONITEZ
        | Items::MAGEARNITE
        | Items::TATSUGIRINITE
        | Items::ZERAORITE
        | Items::ZYGARDITE
        | Items::QUICKCLAW => 80.0,
        Items::DREADPLATE
        | Items::EARTHPLATE
        | Items::FISTPLATE
        | Items::SKYPLATE
        | Items::THICKCLUB
        | Items::TOXICPLATE
        | Items::STONEPLATE
        | Items::INSECTPLATE
        | Items::SPOOKYPLATE
        | Items::IRONPLATE
        | Items::FLAMEPLATE
        | Items::SPLASHPLATE
        | Items::MEADOWPLATE
        | Items::ZAPPLATE
        | Items::MINDPLATE
        | Items::ICICLEPLATE
        | Items::DRACOPLATE
        | Items::PIXIEPLATE => 90.0,
        Items::HARDSTONE => 100.0,
        Items::IRONBALL => 130.0,
        _ => 0.0,
    }
}

pub fn sitrus_berry(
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
            item_change: Items::NONE as i16 - Items::SITRUSBERRY as i16,
        }));
    active_pkmn.item = Items::NONE;
    ate_berry(side_ref, active_pkmn, Items::SITRUSBERRY, instructions);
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
            item_change: Items::NONE as i16 - berry as i16,
        }));
    active_pkmn.item = Items::NONE;
    add_remove_status_instructions(instructions, active_index, *side_ref, attacking_side);
    ate_berry(side_ref, attacking_side.get_active(), berry, instructions);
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
    let berry = attacker.item;
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            item_change: Items::NONE as i16 - berry as i16,
        }));
    attacker.item = Items::NONE;
    ate_berry(side_ref, attacker, berry, instructions);
}

/// Eats the held Berry whatever the holder's HP, as Stuff Cheeks does: a Berry with no use now
/// (a status Berry without that status, a type-resist Berry) is only used up
pub fn eat_held_berry(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side(side_ref);
    let active_pkmn = side.get_active();
    let status = active_pkmn.status;
    match active_pkmn.item {
        Items::SITRUSBERRY => sitrus_berry(side_ref, side, instructions),
        Items::LUMBERRY if status != PokemonStatus::NONE => lum_berry(side_ref, side, instructions),
        Items::ASPEARBERRY if status == PokemonStatus::FREEZE => {
            status_cure_berry(Items::ASPEARBERRY, side_ref, side, instructions)
        }
        Items::CHERIBERRY if status == PokemonStatus::PARALYZE => {
            status_cure_berry(Items::CHERIBERRY, side_ref, side, instructions)
        }
        Items::CHESTOBERRY if status == PokemonStatus::SLEEP => {
            status_cure_berry(Items::CHESTOBERRY, side_ref, side, instructions)
        }
        Items::PECHABERRY if matches!(status, PokemonStatus::POISON | PokemonStatus::TOXIC) => {
            status_cure_berry(Items::PECHABERRY, side_ref, side, instructions)
        }
        Items::RAWSTBERRY if status == PokemonStatus::BURN => {
            status_cure_berry(Items::RAWSTBERRY, side_ref, side, instructions)
        }
        Items::PETAYABERRY => boost_berry(
            side_ref,
            state,
            PokemonBoostableStat::SpecialAttack,
            instructions,
        ),
        Items::LIECHIBERRY => {
            boost_berry(side_ref, state, PokemonBoostableStat::Attack, instructions)
        }
        Items::SALACBERRY => {
            boost_berry(side_ref, state, PokemonBoostableStat::Speed, instructions)
        }
        berry => {
            instructions
                .instruction_list
                .push(Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: *side_ref,
                    item_change: Items::NONE as i16 - berry as i16,
                }));
            active_pkmn.item = Items::NONE;
            ate_berry(side_ref, active_pkmn, berry, instructions);
        }
    }
}

/// Cud Chew eats `berry` a second time: hand it back, then let it do what eating it does (a Lum
/// Berry with no status to cure does nothing)
pub fn eat_berry_again(
    state: &mut State,
    side_ref: &SideReference,
    berry: Items,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side(side_ref);
    instructions
        .instruction_list
        .push(Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *side_ref,
            item_change: berry as i16 - side.get_active_immutable().item as i16,
        }));
    side.get_active().item = berry;
    let has_status = side.get_active_immutable().status != PokemonStatus::NONE;
    match berry {
        Items::SITRUSBERRY => sitrus_berry(side_ref, side, instructions),
        Items::LUMBERRY if has_status => lum_berry(side_ref, side, instructions),
        Items::LIECHIBERRY => {
            boost_berry(side_ref, state, PokemonBoostableStat::Attack, instructions)
        }
        Items::PETAYABERRY => boost_berry(
            side_ref,
            state,
            PokemonBoostableStat::SpecialAttack,
            instructions,
        ),
        Items::SALACBERRY => {
            boost_berry(side_ref, state, PokemonBoostableStat::Speed, instructions)
        }
        _ => {
            instructions
                .instruction_list
                .push(Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: *side_ref,
                    item_change: Items::NONE as i16 - berry as i16,
                }));
            side.get_active().item = Items::NONE;
        }
    }
}

pub fn item_before_move(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let heal_blocked = attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HEALBLOCK);
    let active_pkmn = attacking_side.get_active();
    let defending_pkmn = defending_side.get_active();
    match usable_item(defending_pkmn.item, active_pkmn.ability) {
        Items::CHOPLEBERRY => {
            damage_reduction_berry(defending_pkmn, choice, &PokemonType::FIGHTING)
        }
        Items::BABIRIBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::STEEL),
        Items::CHARTIBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::ROCK),
        Items::CHILANBERRY => {
            // no type effectiveness check for chilan
            if resist_berry_can_answer(choice) && &choice.move_type == &PokemonType::NORMAL {
                choice.base_power /= 2.0;
                choice.uses_target_berry = true;
            }
        }
        Items::COBABERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::FLYING),
        Items::COLBURBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::DARK),
        Items::HABANBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::DRAGON),
        Items::KASIBBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::GHOST),
        Items::KEBIABERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::POISON),
        Items::OCCABERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::FIRE),
        Items::PASSHOBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::WATER),
        Items::PAYAPABERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::PSYCHIC),
        Items::RINDOBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::GRASS),
        Items::ROSELIBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::FAIRY),
        Items::SHUCABERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::GROUND),
        Items::TANGABERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::BUG),
        Items::WACANBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::ELECTRIC),
        Items::YACHEBERRY => damage_reduction_berry(defending_pkmn, choice, &PokemonType::ICE),
        _ => {}
    }
    match usable_item(active_pkmn.item, defending_pkmn.ability) {
        Items::NORMALGEM => power_up_gem(choice, PokemonType::NORMAL),
        Items::BUGGEM => power_up_gem(choice, PokemonType::BUG),
        Items::ELECTRICGEM => power_up_gem(choice, PokemonType::ELECTRIC),
        Items::FIGHTINGGEM => power_up_gem(choice, PokemonType::FIGHTING),
        Items::GHOSTGEM => power_up_gem(choice, PokemonType::GHOST),
        Items::PSYCHICGEM => power_up_gem(choice, PokemonType::PSYCHIC),
        Items::FLYINGGEM => power_up_gem(choice, PokemonType::FLYING),
        Items::STEELGEM => power_up_gem(choice, PokemonType::STEEL),
        Items::ICEGEM => power_up_gem(choice, PokemonType::ICE),
        Items::POISONGEM => power_up_gem(choice, PokemonType::POISON),
        Items::FIREGEM => power_up_gem(choice, PokemonType::FIRE),
        Items::DRAGONGEM => power_up_gem(choice, PokemonType::DRAGON),
        Items::GROUNDGEM => power_up_gem(choice, PokemonType::GROUND),
        Items::WATERGEM => power_up_gem(choice, PokemonType::WATER),
        Items::DARKGEM => power_up_gem(choice, PokemonType::DARK),
        Items::ROCKGEM => power_up_gem(choice, PokemonType::ROCK),
        Items::GRASSGEM => power_up_gem(choice, PokemonType::GRASS),
        Items::FAIRYGEM => power_up_gem(choice, PokemonType::FAIRY),
        Items::LUMBERRY if active_pkmn.status != PokemonStatus::NONE => {
            lum_berry(side_ref, attacking_side, instructions)
        }
        Items::SITRUSBERRY
            if active_pkmn.ability == Abilities::GLUTTONY
                && active_pkmn.hp <= active_pkmn.maxhp / 2
                && !heal_blocked =>
        {
            sitrus_berry(side_ref, attacking_side, instructions)
        }
        Items::SITRUSBERRY if active_pkmn.hp <= active_pkmn.maxhp / 4 && !heal_blocked => {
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
        Items::CHOICESPECS | Items::CHOICEBAND | Items::CHOICESCARF => {
            let ins = get_choice_move_disable_instructions(active_pkmn, side_ref, &choice.move_id);
            for i in ins {
                state.apply_one_instruction(&i);
                instructions.instruction_list.push(i);
            }
        }
        Items::PROTECTIVEPADS => {
            choice.flags.contact = false;
        }
        _ => {}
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
                            item_change: Items::NONE as i16 - Items::ELECTRICSEED as i16,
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
                            item_change: Items::NONE as i16 - Items::GRASSYSEED as i16,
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
                            item_change: Items::NONE as i16 - Items::MISTYSEED as i16,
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
                            item_change: Items::NONE as i16 - Items::PSYCHICSEED as i16,
                        },
                    ));
                }
            }
        }
        _ => {}
    }
}

pub fn item_end_of_turn(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let opponent_ability = defending_side.get_active_immutable().ability;
    let heal_blocked = attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::HEALBLOCK);
    let active_pkmn = attacking_side.get_active();
    match usable_item(active_pkmn.item, opponent_ability) {
        Items::LUMBERRY if active_pkmn.status != PokemonStatus::NONE => {
            lum_berry(side_ref, attacking_side, instructions)
        }
        Items::SITRUSBERRY if active_pkmn.hp <= active_pkmn.maxhp / 2 && !heal_blocked => {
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
        Items::BLACKSLUDGE => {
            if active_pkmn.has_type(&PokemonType::POISON) {
                if active_pkmn.hp < active_pkmn.maxhp && !heal_blocked {
                    let heal_amount =
                        cmp::min(active_pkmn.maxhp / 16, active_pkmn.maxhp - active_pkmn.hp);
                    let ins = Instruction::Heal(HealInstruction {
                        side_ref: side_ref.clone(),
                        heal_amount: heal_amount,
                    });
                    active_pkmn.hp += heal_amount;
                    instructions.instruction_list.push(ins);
                }
            } else {
                let damage_amount =
                    cmp::min(active_pkmn.maxhp / 16, active_pkmn.maxhp - active_pkmn.hp);
                let ins = Instruction::Damage(DamageInstruction {
                    side_ref: side_ref.clone(),
                    damage_amount: damage_amount,
                });
                active_pkmn.hp -= damage_amount;
                instructions.instruction_list.push(ins);
            }
        }
        Items::LEFTOVERS if !heal_blocked => {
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

pub fn item_late_end_of_turn(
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
                        evasion: 0,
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
            {
                attacking_choice.base_power = 0.0;
            } else if attacking_choice.target == MoveTarget::Opponent
                && attacking_choice.category != MoveCategory::Status
            {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    effect: Effect::RemoveItem,
                    target: MoveTarget::Opponent,
                });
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
                        evasion: 0,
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
                && effectiveness_of_hit(
                    defending_side,
                    defending_side.get_active_immutable(),
                    attacking_side.get_active_immutable(),
                    attacking_choice,
                ) > 1.0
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
                        evasion: 0,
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
        // a 10% flinch on each hit of a damaging move that does not already flinch
        Items::KINGSROCK if attacking_choice.category != MoveCategory::Status => {
            let already_flinches = attacking_choice.secondaries.as_ref().is_some_and(|s| {
                s.iter().any(|secondary| {
                    secondary.effect == Effect::VolatileStatus(PokemonVolatileStatus::FLINCH)
                })
            });
            if !already_flinches {
                attacking_choice.add_or_create_secondaries(Secondary {
                    chance: 10.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::VolatileStatus(PokemonVolatileStatus::FLINCH),
                });
            }
        }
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
        Items::WIDELENS => {
            attacking_choice.accuracy *= 1.1;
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
            if type_effectiveness_modifier(
                &attacking_choice.move_type,
                &defending_side.get_active_immutable(),
            ) > 1.0
            {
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
                // Sheer Force has already stripped the effects; the move's data still shows them
                let sheer_force = attacking_side.get_active_immutable().ability
                    == Abilities::SHEERFORCE
                    && MOVES
                        .get(&attacking_choice.move_id)
                        .is_some_and(sheer_force_applies);
                if sheer_force {
                    return;
                }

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
                if attacking_side.get_active_immutable().ability != Abilities::MAGICGUARD {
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
                        evasion: 0,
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

/// Use up the Gem and the damage-halving Berry the move counted on, now that it has hit
pub fn use_up_hit_items(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    if choice.protected_against {
        return;
    }
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
    let attacker = attacking_side.get_active();
    if choice.uses_gem && attacker.item != Items::NONE {
        instructions
            .instruction_list
            .push(Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: *attacking_side_ref,
                item_change: Items::NONE as i16 - attacker.item as i16,
            }));
        attacker.item = Items::NONE;
    }
    let defender = defending_side.get_active();
    if choice.uses_target_berry && defender.item != Items::NONE {
        let berry = defender.item;
        let defending_side_ref = attacking_side_ref.get_other_side();
        instructions
            .instruction_list
            .push(Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: defending_side_ref,
                item_change: Items::NONE as i16 - berry as i16,
            }));
        defender.item = Items::NONE;
        ate_berry(&defending_side_ref, defender, berry, instructions);
    }
}
