use super::abilities::{ignores_target_ability, suppresses_abilities, Abilities};
use super::state::{PokemonVolatileStatus, Terrain, Weather};
use crate::choices::{Choice, MoveCategory};
use crate::choices::{Choices, MOVES};
use crate::state::{
    Pokemon, PokemonBoostableStat, PokemonIndex, PokemonStatus, PokemonType, Side, SideReference,
    State,
};

#[rustfmt::skip]
#[cfg(any(feature = "champions", feature = "gen9",feature = "gen8",feature = "gen7",feature = "gen6"))]
const TYPE_MATCHUP_DAMAGE_MULTIPICATION: [[f32; 19]; 19] = [
/*         0    1    2    3    4    5    6    7    8    9   10   11   12   13   14   15   16   17   18  */
/*  0 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 1.0, 1.0, 0.5, 1.0, 1.0],
/*  1 */ [1.0, 0.5, 0.5, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 2.0, 1.0, 1.0],
/*  2 */ [1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
/*  3 */ [1.0, 1.0, 2.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
/*  4 */ [1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 1.0, 0.5, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 0.5, 1.0, 1.0],
/*  5 */ [1.0, 0.5, 0.5, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0],
/*  6 */ [2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5, 0.5, 0.5, 2.0, 0.0, 1.0, 2.0, 2.0, 0.5, 1.0],
/*  7 */ [1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 0.0, 2.0, 1.0],
/*  8 */ [1.0, 2.0, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.0, 1.0, 0.5, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0],
/*  9 */ [1.0, 1.0, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
/* 10 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 0.0, 0.5, 1.0, 1.0],
/* 11 */ [1.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 1.0, 0.5, 2.0, 1.0, 1.0, 0.5, 1.0, 2.0, 0.5, 0.5, 1.0],
/* 12 */ [1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
/* 13 */ [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0, 1.0],
/* 14 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.0, 1.0],
/* 15 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5, 1.0],
/* 16 */ [1.0, 0.5, 0.5, 0.5, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 0.5, 2.0, 1.0],
/* 17 */ [1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 0.5, 1.0, 1.0],
/* 18 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]
];

#[rustfmt::skip]
#[cfg(any(feature = "gen5",feature = "gen4"))]
const TYPE_MATCHUP_DAMAGE_MULTIPICATION: [[f32; 19]; 19] = [
/*         0    1    2    3    4    5    6    7    8    9   10   11   12   13   14   15   16   17   18  */
/*  0 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 1.0, 1.0, 0.5, 1.0, 1.0],
/*  1 */ [1.0, 0.5, 0.5, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 2.0, 1.0, 1.0],
/*  2 */ [1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
/*  3 */ [1.0, 1.0, 2.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0],
/*  4 */ [1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 1.0, 0.5, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 0.5, 1.0, 1.0],
/*  5 */ [1.0, 0.5, 0.5, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0],
/*  6 */ [2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5, 0.5, 0.5, 2.0, 0.0, 1.0, 2.0, 2.0, 0.5, 1.0],
/*  7 */ [1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 0.0, 2.0, 1.0],
/*  8 */ [1.0, 2.0, 1.0, 2.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.0, 1.0, 0.5, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0],
/*  9 */ [1.0, 1.0, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
/* 10 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 0.0, 0.5, 1.0, 1.0],
/* 11 */ [1.0, 0.5, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 1.0, 0.5, 2.0, 1.0, 1.0, 0.5, 1.0, 2.0, 0.5, 0.5, 1.0],
/* 12 */ [1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0],
/* 13 */ [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 1.0, 1.0],
/* 14 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.0, 1.0],
/* 15 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.5, 0.5, 1.0],
/* 16 */ [1.0, 0.5, 0.5, 0.5, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 0.5, 2.0, 1.0],
/* 17 */ [1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 0.5, 1.0, 1.0],
/* 18 */ [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]
];

#[cfg(any(feature = "gen4", feature = "gen5"))]
pub const CRIT_MULTIPLIER: f32 = 2.0;

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const CRIT_MULTIPLIER: f32 = 1.5;

#[allow(dead_code)]
pub enum DamageRolls {
    Average,
    Min,
    Max,
}

fn type_enum_to_type_matchup_int(type_enum: &PokemonType) -> usize {
    match type_enum {
        PokemonType::NORMAL => 0,
        PokemonType::FIRE => 1,
        PokemonType::WATER => 2,
        PokemonType::ELECTRIC => 3,
        PokemonType::GRASS => 4,
        PokemonType::ICE => 5,
        PokemonType::FIGHTING => 6,
        PokemonType::POISON => 7,
        PokemonType::GROUND => 8,
        PokemonType::FLYING => 9,
        PokemonType::PSYCHIC => 10,
        PokemonType::BUG => 11,
        PokemonType::ROCK => 12,
        PokemonType::GHOST => 13,
        PokemonType::DRAGON => 14,
        PokemonType::DARK => 15,
        PokemonType::STEEL => 16,
        PokemonType::FAIRY => 17,
        PokemonType::TYPELESS => 18,
        PokemonType::STELLAR => 18, // Stellar is typeless for type effectiveness
    }
}

pub fn type_effectiveness_modifier(attacking_type: &PokemonType, defender: &Pokemon) -> f32 {
    #[cfg(not(feature = "terastallization"))]
    let defending_types = defender.types;
    #[cfg(feature = "terastallization")]
    let defending_types = if defender.terastallized {
        (defender.tera_type, PokemonType::TYPELESS)
    } else {
        defender.types
    };
    _type_effectiveness_modifier(attacking_type, &defending_types)
}

pub fn effective_defending_types(
    defending_side: &Side,
    defending_pkmn: &Pokemon,
) -> (PokemonType, PokemonType) {
    if defending_pkmn.terastallized && !(defending_pkmn.tera_type == PokemonType::STELLAR) {
        return (defending_pkmn.tera_type, PokemonType::TYPELESS);
    }
    let mut defender_types = defending_pkmn.types;
    if defending_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::ROOST)
    {
        if defender_types.0 == PokemonType::FLYING {
            defender_types = (PokemonType::TYPELESS, defender_types.1);
        }
        if defender_types.1 == PokemonType::FLYING {
            defender_types = (defender_types.0, PokemonType::TYPELESS);
        }
    }
    defender_types
}

// the type effectiveness of a move against the defending side's active pokemon
pub fn move_type_effectiveness(choice: &Choice, defending_side: &Side) -> f32 {
    move_type_effectiveness_against_types(
        choice,
        &effective_defending_types(defending_side, defending_side.get_active_immutable()),
    )
}

pub fn move_type_effectiveness_against_types(
    choice: &Choice,
    defending_types: &(PokemonType, PokemonType),
) -> f32 {
    let effectiveness = _type_effectiveness_modifier(&choice.move_type, defending_types);
    if choice.move_id == Choices::FREEZEDRY
        && (defending_types.0 == PokemonType::WATER || defending_types.1 == PokemonType::WATER)
    {
        effectiveness * 4.0
    } else {
        effectiveness
    }
}

pub fn _type_effectiveness_modifier(
    attacking_type: &PokemonType,
    defending_types: &(PokemonType, PokemonType),
) -> f32 {
    let mut modifier = 1.0;
    let attacking_type_index = type_enum_to_type_matchup_int(attacking_type);
    modifier = modifier
        * TYPE_MATCHUP_DAMAGE_MULTIPICATION[attacking_type_index]
            [type_enum_to_type_matchup_int(&defending_types.0)];
    modifier = modifier
        * TYPE_MATCHUP_DAMAGE_MULTIPICATION[attacking_type_index]
            [type_enum_to_type_matchup_int(&defending_types.1)];
    modifier
}

fn strong_winds_type_effectiveness_modifier(
    attacking_type: &PokemonType,
    defending_types: &(PokemonType, PokemonType),
) -> f32 {
    let mut modifier = 1.0;
    let attacking_type_index = type_enum_to_type_matchup_int(attacking_type);
    for defending_type in [&defending_types.0, &defending_types.1] {
        let type_modifier = TYPE_MATCHUP_DAMAGE_MULTIPICATION[attacking_type_index]
            [type_enum_to_type_matchup_int(defending_type)];
        if *defending_type == PokemonType::FLYING && type_modifier > 1.0 {
            continue;
        }
        modifier *= type_modifier;
    }
    modifier
}

fn weather_modifier(attacking_move_type: &PokemonType, weather: &Weather) -> f32 {
    match weather {
        Weather::SUN => match attacking_move_type {
            PokemonType::FIRE => 1.5,
            PokemonType::WATER => 0.5,
            _ => 1.0,
        },
        Weather::RAIN => match attacking_move_type {
            PokemonType::WATER => 1.5,
            PokemonType::FIRE => 0.5,
            _ => 1.0,
        },
        Weather::HARSHSUN => match attacking_move_type {
            PokemonType::FIRE => 1.5,
            PokemonType::WATER => 0.0,
            _ => 1.0,
        },
        Weather::HEAVYRAIN => match attacking_move_type {
            PokemonType::WATER => 1.5,
            PokemonType::FIRE => 0.0,
            _ => 1.0,
        },
        _ => 1.0,
    }
}

fn stab_modifier(attacking_move_type: &PokemonType, active_pkmn: &Pokemon) -> f32 {
    if attacking_move_type == &PokemonType::TYPELESS {
        return 1.0;
    }

    let active_types = active_pkmn.types;
    let move_has_basic_stab =
        attacking_move_type == &active_types.0 || attacking_move_type == &active_types.1;
    if active_pkmn.terastallized {
        if &active_pkmn.tera_type == attacking_move_type && move_has_basic_stab {
            return 2.0;
        } else if &active_pkmn.tera_type == attacking_move_type || move_has_basic_stab {
            return 1.5;
        }
    } else if move_has_basic_stab {
        return 1.5;
    }
    1.0
}

// guts ignores the burn, as does facade from gen6
fn burn_modifier(choice: &Choice, attacker: &Pokemon) -> f32 {
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    if attacker.status == PokemonStatus::BURN
        && choice.category == MoveCategory::Physical
        && attacker.ability != Abilities::GUTS
        && choice.move_id != Choices::FACADE
    {
        return 0.5;
    }

    #[cfg(any(feature = "gen4", feature = "gen5"))]
    if attacker.status == PokemonStatus::BURN
        && choice.category == MoveCategory::Physical
        && attacker.ability != Abilities::GUTS
    {
        return 0.5;
    }

    1.0
}

pub fn terrain_modifier(
    terrain: &Terrain,
    attacker: &Pokemon,
    defender: &Pokemon,
    choice: &Choice,
) -> f32 {
    #[cfg(any(feature = "champions", feature = "gen9", feature = "gen8"))]
    let terrain_boost = 1.3;

    #[cfg(not(any(feature = "champions", feature = "gen9", feature = "gen8")))]
    let terrain_boost = 1.5;

    match terrain {
        Terrain::ELECTRICTERRAIN => {
            if choice.move_type == PokemonType::ELECTRIC && attacker.is_grounded() {
                terrain_boost
            } else {
                1.0
            }
        }
        Terrain::GRASSYTERRAIN => {
            if choice.move_type == PokemonType::GRASS && attacker.is_grounded() {
                terrain_boost
            } else if matches!(
                choice.move_id,
                Choices::EARTHQUAKE | Choices::BULLDOZE | Choices::MAGNITUDE
            ) {
                0.5
            } else {
                1.0
            }
        }
        Terrain::MISTYTERRAIN => {
            if choice.move_type == PokemonType::DRAGON && defender.is_grounded() {
                0.5
            } else {
                1.0
            }
        }
        Terrain::PSYCHICTERRAIN => {
            if choice.move_type == PokemonType::PSYCHIC && attacker.is_grounded() {
                terrain_boost
            } else {
                1.0
            }
        }
        Terrain::NONE => 1.0,
    }
}

fn truncate(damage: f32) -> f32 {
    damage as i32 as f32
}

fn volatile_status_modifier(choice: &Choice, attacking_side: &Side, defending_side: &Side) -> f32 {
    let mut modifier = 1.0;
    let atk = &attacking_side.volatile_statuses;
    if atk.contains(&PokemonVolatileStatus::FLASHFIRE) && choice.move_type == PokemonType::FIRE {
        modifier *= 1.5;
    }
    if atk.contains(&PokemonVolatileStatus::SLOWSTART) && choice.category == MoveCategory::Physical
    {
        modifier *= 0.5;
    }
    if (atk.contains(&PokemonVolatileStatus::PROTOSYNTHESISATK)
        || atk.contains(&PokemonVolatileStatus::QUARKDRIVEATK))
        && !suppresses_abilities(defending_side.get_active_immutable())
        && choice.category == MoveCategory::Physical
    {
        modifier *= 1.3;
    }
    if (atk.contains(&PokemonVolatileStatus::PROTOSYNTHESISSPA)
        || atk.contains(&PokemonVolatileStatus::QUARKDRIVESPA))
        && !suppresses_abilities(defending_side.get_active_immutable())
        && choice.category == MoveCategory::Special
    {
        modifier *= 1.3;
    }

    let def = &defending_side.volatile_statuses;
    if def.contains(&PokemonVolatileStatus::MAGNETRISE)
        && choice.move_type == PokemonType::GROUND
        && choice.move_id != Choices::THOUSANDARROWS
    {
        return 0.0;
    }
    if def.contains(&PokemonVolatileStatus::TARSHOT) && choice.move_type == PokemonType::FIRE {
        modifier *= 2.0;
    }
    if def.contains(&PokemonVolatileStatus::PHANTOMFORCE)
        || def.contains(&PokemonVolatileStatus::SHADOWFORCE)
        || def.contains(&PokemonVolatileStatus::BOUNCE)
        || def.contains(&PokemonVolatileStatus::DIG)
        || def.contains(&PokemonVolatileStatus::DIVE)
        || def.contains(&PokemonVolatileStatus::FLY)
    {
        return 0.0;
    }
    if def.contains(&PokemonVolatileStatus::GLAIVERUSH) {
        modifier *= 2.0;
    }
    if (def.contains(&PokemonVolatileStatus::PROTOSYNTHESISDEF)
        || def.contains(&PokemonVolatileStatus::QUARKDRIVEDEF))
        && !suppresses_abilities(attacking_side.get_active_immutable())
        && choice.targets_physical_defense()
    {
        modifier /= 1.3;
    }
    if (def.contains(&PokemonVolatileStatus::PROTOSYNTHESISSPD)
        || def.contains(&PokemonVolatileStatus::QUARKDRIVESPD))
        && !suppresses_abilities(attacking_side.get_active_immutable())
        && choice.targets_special_defense()
    {
        modifier /= 1.3;
    }

    modifier
}

fn get_defending_types(
    side: &Side,
    defending_pkmn: &Pokemon,
    attacking_pkmn: &Pokemon,
    attacking_choice: &Choice,
) -> (PokemonType, PokemonType) {
    let mut defender_types = effective_defending_types(side, defending_pkmn);
    if (attacking_pkmn.ability == Abilities::SCRAPPY
        || attacking_pkmn.ability == Abilities::MINDSEYE)
        && (attacking_choice.move_type == PokemonType::NORMAL
            || attacking_choice.move_type == PokemonType::FIGHTING)
    {
        if defender_types.0 == PokemonType::GHOST {
            defender_types = (PokemonType::TYPELESS, defender_types.1);
        }
        if defender_types.1 == PokemonType::GHOST {
            defender_types = (defender_types.0, PokemonType::TYPELESS);
        }
    }
    if attacking_choice.move_type == PokemonType::GROUND
        && side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SMACKDOWN)
    {
        if defender_types.0 == PokemonType::FLYING {
            defender_types = (PokemonType::TYPELESS, defender_types.1);
        }
        if defender_types.1 == PokemonType::FLYING {
            defender_types = (defender_types.0, PokemonType::TYPELESS);
        }
    }
    defender_types
}

fn get_attacking_and_defending_stats(
    attacker: &Pokemon,
    defender: &Pokemon,
    attacking_side: &Side,
    defending_side: &Side,
    choice: &Choice,
    effective_weather: Weather,
) -> (i16, i16, i16, i16) {
    let mut should_calc_attacker_boost = true;
    let mut should_calc_defender_boost = true;
    let defending_stat;
    let (
        attacking_final_stat,
        mut defending_final_stat,
        mut crit_attacking_stat,
        mut crit_defending_stat,
    );

    // Unaware checks
    // these apply to critical hits too: a crit only ignores the boosts that unaware would otherwise allow
    // only the attacker can ignore an ability (mold breaker, teravolt, sunsteel strike, ...),
    // so the defender's mold breaker never ignores the attacker's unaware
    if defender.ability == Abilities::UNAWARE
        && !ignores_target_ability(attacker, choice, &defender.ability)
    {
        should_calc_attacker_boost = false;
    }
    if attacker.ability == Abilities::UNAWARE {
        should_calc_defender_boost = false;
    }
    // these moves ignore the target's defensive boosts and drops
    if choice.move_id == Choices::SACREDSWORD
        || choice.move_id == Choices::DARKESTLARIAT
        || choice.move_id == Choices::CHIPAWAY
    {
        should_calc_defender_boost = false;
    }

    match choice.category {
        MoveCategory::Physical => {
            if should_calc_attacker_boost && attacking_side.attack_boost > 0 {
                crit_attacking_stat =
                    attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
            } else {
                crit_attacking_stat = attacker.attack;
            }
            if should_calc_defender_boost && defending_side.defense_boost <= 0 {
                crit_defending_stat =
                    defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
            } else {
                crit_defending_stat = defender.defense;
            }

            // Get the attacking stat

            // checks for moves that change which stat is used for the attacking_stat
            if choice.move_id == Choices::FOULPLAY {
                if should_calc_attacker_boost {
                    attacking_final_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
                } else {
                    attacking_final_stat = defender.attack;
                }
                // a crit only ignores negative boosts of the stat being used
                if should_calc_attacker_boost && defending_side.attack_boost > 0 {
                    crit_attacking_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
                } else {
                    crit_attacking_stat = defender.attack;
                }
            } else if choice.move_id == Choices::BODYPRESS {
                if should_calc_attacker_boost {
                    attacking_final_stat =
                        attacking_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
                } else {
                    attacking_final_stat = attacker.defense;
                }
                if should_calc_attacker_boost && attacking_side.defense_boost > 0 {
                    crit_attacking_stat =
                        attacking_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
                } else {
                    crit_attacking_stat = attacker.defense;
                }
            } else if should_calc_attacker_boost {
                attacking_final_stat =
                    attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
            } else {
                attacking_final_stat = attacker.attack;
            }

            // Get the defending stat
            defending_stat = PokemonBoostableStat::Defense;
            if should_calc_defender_boost {
                defending_final_stat =
                    defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
            } else {
                defending_final_stat = defender.defense;
            }
        }
        MoveCategory::Special => {
            if should_calc_attacker_boost && attacking_side.special_attack_boost > 0 {
                crit_attacking_stat =
                    attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack);
            } else {
                crit_attacking_stat = attacker.special_attack;
            }
            if should_calc_defender_boost && defending_side.special_defense_boost <= 0 {
                crit_defending_stat =
                    defending_side.calculate_boosted_stat(PokemonBoostableStat::SpecialDefense);
            } else {
                crit_defending_stat = defender.special_defense;
            }

            // Get the attacking stat
            if should_calc_attacker_boost {
                attacking_final_stat =
                    attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack);
            } else {
                attacking_final_stat = attacker.special_attack;
            }

            // Get the defending stat
            // check for moves that change which stat is used for the defending_stat
            if choice.move_id.targets_defense() {
                if should_calc_defender_boost && defending_side.defense_boost <= 0 {
                    crit_defending_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
                } else {
                    crit_defending_stat = defender.defense;
                }

                defending_stat = PokemonBoostableStat::Defense;
                if should_calc_defender_boost {
                    defending_final_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense);
                } else {
                    defending_final_stat = defender.defense;
                }
            } else {
                defending_stat = PokemonBoostableStat::SpecialDefense;
                if should_calc_defender_boost {
                    defending_final_stat =
                        defending_side.calculate_boosted_stat(PokemonBoostableStat::SpecialDefense);
                } else {
                    defending_final_stat = defender.special_defense;
                }
            }
        }
        _ => panic!("Can only calculate damage for physical or special moves"),
    }

    #[cfg(any(
        feature = "gen4",
        feature = "gen5",
        feature = "gen6",
        feature = "gen7",
        feature = "gen8",
        feature = "gen9",
        feature = "champions"
    ))]
    if effective_weather == Weather::SNOW
        && defender.has_type(&PokemonType::ICE)
        && defending_stat == PokemonBoostableStat::Defense
    {
        defending_final_stat = (defending_final_stat as f32 * 1.5) as i16;
        crit_defending_stat = (crit_defending_stat as f32 * 1.5) as i16;
    } else if effective_weather == Weather::SAND
        && defender.has_type(&PokemonType::ROCK)
        && defending_stat == PokemonBoostableStat::SpecialDefense
    {
        defending_final_stat = (defending_final_stat as f32 * 1.5) as i16;
        crit_defending_stat = (crit_defending_stat as f32 * 1.5) as i16;
    }

    (
        attacking_final_stat,
        defending_final_stat,
        crit_attacking_stat,
        crit_defending_stat,
    )
}

fn common_pkmn_damage_calc(
    attacking_side: &Side,
    attacker: &Pokemon,
    attacking_stat: i16,
    crit_attacking_stat: i16,
    defending_side: &Side,
    defender: &Pokemon,
    defending_stat: i16,
    crit_defending_stat: i16,
    weather: &Weather,
    terrain: &Terrain,
    choice: &Choice,
) -> (f32, f32) {
    let mut damage: f32;
    let mut crit_damage: f32;
    let mut common_damage = 2.0 * attacker.level as f32;
    common_damage = truncate(common_damage) / 5.0;
    common_damage = truncate(common_damage) + 2.0;
    let is_charged = choice.move_type == PokemonType::ELECTRIC
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::CHARGE);
    let base_power = if is_charged {
        choice.base_power * 2.0
    } else {
        choice.base_power
    };
    common_damage = truncate(common_damage) * base_power;

    damage = common_damage * attacking_stat as f32 / defending_stat as f32;
    damage = truncate(damage) / 50.0;
    damage = truncate(damage) + 2.0;

    crit_damage = common_damage * crit_attacking_stat as f32 / crit_defending_stat as f32;
    crit_damage = truncate(crit_damage) / 50.0;
    crit_damage = truncate(crit_damage) + 2.0;

    let mut damage_modifier = 1.0;
    if defender.terastallized && choice.move_type == PokemonType::STELLAR {
        damage_modifier *= 2.0;
    } else {
        let defending_types = get_defending_types(&defending_side, defender, attacker, choice);
        damage_modifier *= if *weather == Weather::DELTASTREAM {
            strong_winds_type_effectiveness_modifier(&choice.move_type, &defending_types)
        } else {
            _type_effectiveness_modifier(&choice.move_type, &defending_types)
        };
    }

    if attacker.ability != Abilities::CLOUDNINE
        && attacker.ability != Abilities::AIRLOCK
        && defender.ability != Abilities::CLOUDNINE
        && defender.ability != Abilities::AIRLOCK
    {
        damage_modifier *= weather_modifier(&choice.move_type, weather);
    }

    damage_modifier *= stab_modifier(&choice.move_type, &attacker);
    damage_modifier *= burn_modifier(&choice, &attacker);
    damage_modifier *= volatile_status_modifier(&choice, attacking_side, defending_side);
    damage_modifier *= terrain_modifier(terrain, attacker, defender, &choice);

    damage = damage * damage_modifier;
    crit_damage = crit_damage * damage_modifier;

    (damage, crit_damage)
}

// This is a basic damage calculation function that assumes special effects/modifiers
// are reflected in the `Choice` struct
//
// i.e. if an ability would multiply a move's base-power by 1.3x, that should already
// be reflected in the `Choice`
pub fn calculate_damage(
    state: &State,
    attacking_side: &SideReference,
    choice: &Choice,
    _damage_rolls: DamageRolls,
) -> Option<(i16, i16)> {
    if choice.category == MoveCategory::Status || choice.category == MoveCategory::Switch {
        return None;
    } else if choice.base_power == 0.0 {
        return Some((0, 0));
    }
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side);
    let attacker = attacking_side.get_active_immutable();
    let defender = defending_side.get_active_immutable();

    let effective_weather = if attacker.ability == Abilities::MEGASOL {
        Weather::SUN
    } else {
        state.get_weather()
    };

    let (attacking_stat, defending_stat, crit_attacking_stat, crit_defending_stat) =
        get_attacking_and_defending_stats(
            attacker,
            defender,
            attacking_side,
            defending_side,
            &choice,
            effective_weather,
        );

    let (mut damage, mut crit_damage) = common_pkmn_damage_calc(
        attacking_side,
        attacker,
        attacking_stat,
        crit_attacking_stat,
        defending_side,
        defender,
        defending_stat,
        crit_defending_stat,
        &effective_weather,
        &state.terrain.terrain_type,
        choice,
    );
    if attacker.ability != Abilities::INFILTRATOR && !choice.move_id.breaks_screens() {
        if defending_side.side_conditions.aurora_veil > 0 {
            damage *= 0.5
        } else if defending_side.side_conditions.reflect > 0
            && choice.category == MoveCategory::Physical
        {
            damage *= 0.5
        } else if defending_side.side_conditions.light_screen > 0
            && choice.category == MoveCategory::Special
        {
            damage *= 0.5
        }
    }

    crit_damage *= CRIT_MULTIPLIER;
    if attacker.ability == Abilities::SNIPER {
        crit_damage *= 1.5;
    }

    match _damage_rolls {
        DamageRolls::Average => {
            damage = truncate(damage) * 0.925;
            crit_damage = truncate(crit_damage) * 0.925;
        }
        DamageRolls::Min => {
            damage = truncate(damage) * 0.85;
            crit_damage = truncate(crit_damage) * 0.85;
        }
        DamageRolls::Max => {
            damage = truncate(damage);
            crit_damage = truncate(crit_damage);
        }
    }

    Some((damage as i16, crit_damage as i16))
}

pub fn calculate_futuresight_damage(
    attacking_side: &Side,
    defending_side: &Side,
    attacking_side_pokemon_index: &PokemonIndex,
) -> i16 {
    let attacking_stat = attacking_side.pokemon[attacking_side_pokemon_index].special_attack;
    let defending_stat = defending_side.get_active_immutable().special_defense;
    let attacker = attacking_side.get_active_immutable();
    let (mut damage, _) = common_pkmn_damage_calc(
        attacking_side,
        attacker,
        attacking_stat,
        attacking_stat,
        defending_side,
        defending_side.get_active_immutable(),
        defending_stat,
        defending_stat,
        &Weather::NONE,
        &Terrain::NONE,
        MOVES.get(&Choices::FUTURESIGHT).unwrap(),
    );
    if attacker.ability != Abilities::INFILTRATOR {
        if defending_side.side_conditions.light_screen > 0 {
            damage *= 0.5
        }
    }

    (damage * 0.925) as i16
}

#[cfg(test)]
mod tests {
    use super::super::state::{PokemonVolatileStatus, Weather};
    use super::*;
    use crate::state::{PokemonStatus, PokemonType, SideReference, State, VolatileStatusBitset};

    #[test]
    fn test_basic_damaging_move() {
        let state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        // level 100 tackle with 100 base stats across the board (attacker & defender)
        assert_eq!(32, dmg.unwrap().0);
    }

    #[test]
    fn test_basic_non_damaging_move() {
        let state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        choice.move_id = Choices::PROTECT;
        choice.category = MoveCategory::Status;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(None, dmg);
    }

    #[test]
    fn test_move_with_zero_base_power() {
        let state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 0.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(0, dmg.unwrap().0);
    }

    #[test]
    fn test_boosted_damaging_move() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        state.side_one.attack_boost = 1;
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(48, dmg.unwrap().0);
    }

    #[test]
    fn test_unaware_does_not_get_damaged_by_boosted_stats() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        state.side_one.attack_boost = 1;
        state.side_two.get_active().ability = Abilities::UNAWARE;
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(32, dmg.unwrap().0);
    }

    #[test]
    fn test_unaware_does_get_damaged_by_boosted_stats_if_attacker_has_moldbreaker() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };
        state.side_one.attack_boost = 1;
        state.side_two.get_active().ability = Abilities::UNAWARE;
        state.side_one.get_active().ability = Abilities::MOLDBREAKER;
        choice.move_id = Choices::TACKLE;
        choice.move_type = PokemonType::TYPELESS;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Physical;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(48, dmg.unwrap().0);
    }

    fn boosted_tackle_into_unaware(attacker_ability: Abilities, move_id: Choices) -> i16 {
        let mut state = State::default();
        state.side_one.attack_boost = 1;
        state.side_one.get_active().ability = attacker_ability;
        state.side_two.get_active().ability = Abilities::UNAWARE;
        let choice = Choice {
            move_id,
            move_type: PokemonType::TYPELESS,
            base_power: 40.0,
            category: MoveCategory::Physical,
            ..Default::default()
        };
        calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .0
    }

    #[test]
    fn test_unaware_is_ignored_by_teravolt_turboblaze_and_sunsteelstrike() {
        assert_eq!(
            32,
            boosted_tackle_into_unaware(Abilities::NONE, Choices::TACKLE)
        );
        assert_eq!(
            48,
            boosted_tackle_into_unaware(Abilities::TERAVOLT, Choices::TACKLE)
        );
        assert_eq!(
            48,
            boosted_tackle_into_unaware(Abilities::TURBOBLAZE, Choices::TACKLE)
        );
        assert_eq!(
            48,
            boosted_tackle_into_unaware(Abilities::NONE, Choices::SUNSTEELSTRIKE)
        );
    }

    #[test]
    fn test_attackers_unaware_is_not_ignored_by_defenders_moldbreaker() {
        let mut state = State::default();
        let choice = Choice {
            move_id: Choices::TACKLE,
            move_type: PokemonType::TYPELESS,
            base_power: 40.0,
            category: MoveCategory::Physical,
            ..Default::default()
        };
        state.side_one.get_active().ability = Abilities::UNAWARE;
        state.side_two.get_active().ability = Abilities::MOLDBREAKER;
        state.side_two.defense_boost = 2;

        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(32, dmg.unwrap().0);
    }

    fn physical_damage_with_status(move_id: Choices, status: PokemonStatus) -> i16 {
        let mut state = State::default();
        state.side_one.get_active().status = status;
        let choice = Choice {
            move_id,
            move_type: PokemonType::TYPELESS,
            base_power: 70.0,
            category: MoveCategory::Physical,
            ..Default::default()
        };
        calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .0
    }

    #[test]
    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    fn test_burn_does_not_weaken_facade() {
        assert_eq!(
            physical_damage_with_status(Choices::FACADE, PokemonStatus::NONE),
            physical_damage_with_status(Choices::FACADE, PokemonStatus::BURN),
        );
        // other physical moves are still weakened
        assert!(
            physical_damage_with_status(Choices::TACKLE, PokemonStatus::BURN)
                < physical_damage_with_status(Choices::TACKLE, PokemonStatus::NONE)
        );
    }

    #[test]
    #[cfg(any(feature = "gen4", feature = "gen5"))]
    fn test_burn_weakens_facade_before_gen6() {
        assert!(
            physical_damage_with_status(Choices::FACADE, PokemonStatus::BURN)
                < physical_damage_with_status(Choices::FACADE, PokemonStatus::NONE)
        );
    }

    fn crit_damage(state: &State, category: MoveCategory) -> i16 {
        let choice = Choice {
            move_id: Choices::TACKLE,
            move_type: PokemonType::TYPELESS,
            base_power: 40.0,
            category,
            ..Default::default()
        };
        calculate_damage(
            state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .1
    }

    #[test]
    fn test_sniper_boosts_crit_damage() {
        let mut state = State::default();
        let normal_crit = crit_damage(&state, MoveCategory::Physical) as f32;
        state.side_one.get_active().ability = Abilities::SNIPER;
        let sniper_crit = crit_damage(&state, MoveCategory::Physical) as f32;

        assert!((sniper_crit - normal_crit * 1.5).abs() <= 1.0);
    }

    #[test]
    fn test_unaware_ignores_attackers_boosts_on_a_crit() {
        let mut state = State::default();
        state.side_two.get_active().ability = Abilities::UNAWARE;
        let unboosted_physical = crit_damage(&state, MoveCategory::Physical);
        let unboosted_special = crit_damage(&state, MoveCategory::Special);

        state.side_one.attack_boost = 2;
        state.side_one.special_attack_boost = 2;

        assert_eq!(
            unboosted_physical,
            crit_damage(&state, MoveCategory::Physical)
        );
        assert_eq!(
            unboosted_special,
            crit_damage(&state, MoveCategory::Special)
        );
    }

    #[test]
    fn test_attacker_with_unaware_ignores_defenders_drops_on_a_crit() {
        let mut state = State::default();
        state.side_one.get_active().ability = Abilities::UNAWARE;
        let unboosted_physical = crit_damage(&state, MoveCategory::Physical);
        let unboosted_special = crit_damage(&state, MoveCategory::Special);

        state.side_two.defense_boost = -2;
        state.side_two.special_defense_boost = -2;

        assert_eq!(
            unboosted_physical,
            crit_damage(&state, MoveCategory::Physical)
        );
        assert_eq!(
            unboosted_special,
            crit_damage(&state, MoveCategory::Special)
        );
    }

    fn physical_crit_damage(state: &State, move_id: Choices) -> i16 {
        let choice = Choice {
            move_id,
            move_type: PokemonType::TYPELESS,
            base_power: 80.0,
            category: MoveCategory::Physical,
            ..Default::default()
        };
        calculate_damage(
            state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .1
    }

    #[test]
    fn test_bodypress_crit_keeps_positive_defense_boosts() {
        let mut state = State::default();
        let unboosted = physical_crit_damage(&state, Choices::BODYPRESS);

        state.side_one.defense_boost = 2;
        assert!(physical_crit_damage(&state, Choices::BODYPRESS) > unboosted);

        state.side_one.defense_boost = -2;
        assert_eq!(unboosted, physical_crit_damage(&state, Choices::BODYPRESS));
    }

    #[test]
    fn test_foulplay_crit_keeps_targets_positive_attack_boosts() {
        let mut state = State::default();
        let unboosted = physical_crit_damage(&state, Choices::FOULPLAY);

        state.side_two.attack_boost = 2;
        assert!(physical_crit_damage(&state, Choices::FOULPLAY) > unboosted);

        state.side_two.attack_boost = -2;
        assert_eq!(unboosted, physical_crit_damage(&state, Choices::FOULPLAY));
    }

    #[test]
    fn test_moldbreaker_crit_uses_boosts_against_unaware() {
        let mut state = State::default();
        state.side_two.get_active().ability = Abilities::UNAWARE;
        state.side_one.get_active().ability = Abilities::MOLDBREAKER;
        let unboosted = crit_damage(&state, MoveCategory::Special);

        state.side_one.special_attack_boost = 2;

        assert!(crit_damage(&state, MoveCategory::Special) > unboosted);
    }

    #[test]
    fn test_basic_super_effective_move() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };

        state.side_two.get_active().types = (PokemonType::FIRE, PokemonType::TYPELESS);
        choice.move_id = Choices::WATERGUN;
        choice.move_type = PokemonType::WATER;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Special;
        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(64, dmg.unwrap().0);
    }

    #[test]
    fn test_basic_not_very_effective_move() {
        let mut state = State::default();
        let mut choice = Choice {
            ..Default::default()
        };

        state.side_two.get_active().types = (PokemonType::WATER, PokemonType::TYPELESS);
        choice.move_id = Choices::WATERGUN;
        choice.move_type = PokemonType::WATER;
        choice.base_power = 40.0;
        choice.category = MoveCategory::Special;
        let dmg = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        );

        assert_eq!(15, dmg.unwrap().0);
    }

    macro_rules! weather_tests {
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (weather_type, move_type, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    state.weather.weather_type = weather_type;

                    choice.move_type = move_type;
                    choice.base_power = 40.0;
                    choice.category = MoveCategory::Special;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    weather_tests! {
        test_rain_boosting_water: (Weather::RAIN, PokemonType::WATER, 48),
        test_rain_not_boosting_normal: (Weather::RAIN, PokemonType::NORMAL, 48),
        test_sun_boosting_fire: (Weather::SUN, PokemonType::FIRE, 48),
        test_sun_reducing_water: (Weather::SUN, PokemonType::WATER, 15),
        test_sun_not_boosting_normal: (Weather::SUN, PokemonType::NORMAL, 48),
        test_heavy_rain_makes_fire_do_zero: (Weather::HEAVYRAIN, PokemonType::FIRE, 0),
        test_heavy_rain_boost_water: (Weather::HEAVYRAIN, PokemonType::WATER, 48),
        test_harsh_sun_makes_water_do_zero: (Weather::HARSHSUN, PokemonType::WATER, 0),
        test_harsh_sun_boosting_fire: (Weather::HARSHSUN, PokemonType::FIRE, 48),
    }

    fn strong_winds_damage(
        weather: Weather,
        defender_types: (PokemonType, PokemonType),
        move_type: PokemonType,
    ) -> i16 {
        let mut state = State::default();
        state.weather.weather_type = weather;
        state.side_two.get_active().types = defender_types;
        let choice = Choice {
            move_type,
            base_power: 40.0,
            category: MoveCategory::Special,
            ..Default::default()
        };
        calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .0
    }

    #[test]
    fn test_strong_winds_make_super_effective_moves_neutral_against_flying() {
        let flying = (PokemonType::FLYING, PokemonType::TYPELESS);
        let neutral = (PokemonType::NORMAL, PokemonType::TYPELESS);
        for move_type in [PokemonType::ICE, PokemonType::ELECTRIC, PokemonType::ROCK] {
            assert_eq!(
                strong_winds_damage(Weather::NONE, neutral, move_type),
                strong_winds_damage(Weather::DELTASTREAM, flying, move_type),
            );
            assert!(
                strong_winds_damage(Weather::NONE, flying, move_type)
                    > strong_winds_damage(Weather::DELTASTREAM, flying, move_type)
            );
        }
    }

    #[test]
    fn test_strong_winds_keep_the_weakness_of_the_other_type() {
        // ice is 4x against flying/dragon, strong winds only remove flying's weakness
        assert_eq!(
            strong_winds_damage(
                Weather::NONE,
                (PokemonType::DRAGON, PokemonType::TYPELESS),
                PokemonType::ICE
            ),
            strong_winds_damage(
                Weather::DELTASTREAM,
                (PokemonType::FLYING, PokemonType::DRAGON),
                PokemonType::ICE
            ),
        );
    }

    #[test]
    fn test_strong_winds_do_not_change_flying_resistances_or_immunities() {
        let flying = (PokemonType::FLYING, PokemonType::TYPELESS);
        for move_type in [PokemonType::GRASS, PokemonType::GROUND] {
            assert_eq!(
                strong_winds_damage(Weather::NONE, flying, move_type),
                strong_winds_damage(Weather::DELTASTREAM, flying, move_type),
            );
        }
        assert_eq!(
            0,
            strong_winds_damage(Weather::DELTASTREAM, flying, PokemonType::GROUND)
        );
    }

    #[test]
    fn test_strong_winds_do_not_affect_other_types() {
        let dragon = (PokemonType::DRAGON, PokemonType::TYPELESS);
        assert_eq!(
            strong_winds_damage(Weather::NONE, dragon, PokemonType::ICE),
            strong_winds_damage(Weather::DELTASTREAM, dragon, PokemonType::ICE),
        );
    }

    #[test]
    fn test_strong_winds_are_suppressed_by_air_lock() {
        let mut state = State::default();
        state.weather.weather_type = Weather::DELTASTREAM;
        state.side_two.get_active().types = (PokemonType::FLYING, PokemonType::TYPELESS);
        state.side_two.get_active().ability = Abilities::AIRLOCK;
        let choice = Choice {
            move_type: PokemonType::ICE,
            base_power: 40.0,
            category: MoveCategory::Special,
            ..Default::default()
        };
        let damage = calculate_damage(
            &state,
            &SideReference::SideOne,
            &choice,
            DamageRolls::Average,
        )
        .unwrap()
        .0;

        assert_eq!(
            strong_winds_damage(
                Weather::NONE,
                (PokemonType::FLYING, PokemonType::TYPELESS),
                PokemonType::ICE
            ),
            damage
        );
    }

    macro_rules! stab_tests {
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (attacker_types, attacking_move_type, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    state.side_one.get_active().types = attacker_types;

                    choice.move_type = attacking_move_type;
                    choice.base_power = 40.0;
                    choice.category = MoveCategory::Special;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    stab_tests! {
        test_basic_stab: ((PokemonType::WATER, PokemonType::FIRE), PokemonType::WATER, 48),
        test_basic_without_stab: ((PokemonType::WATER, PokemonType::FIRE), PokemonType::NORMAL, 32),
    }

    macro_rules! burn_tests {
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (attacking_move_category, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    state.side_one.get_active().status = PokemonStatus::BURN;

                    choice.category = attacking_move_category;
                    choice.move_type = PokemonType::TYPELESS;
                    choice.base_power = 40.0;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    burn_tests! {
        test_physical_move_when_burned_reduces: (MoveCategory::Physical, 15),
        test_special_move_when_burned_does_not_reduce: (MoveCategory::Special, 32),
    }

    macro_rules! screens_tests {
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (reflect_count, lightscreen_count, auroraveil_count, move_category, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    state.side_two.side_conditions.reflect = reflect_count;
                    state.side_two.side_conditions.light_screen = lightscreen_count;
                    state.side_two.side_conditions.aurora_veil = auroraveil_count;

                    choice.category = move_category;
                    choice.base_power = 40.0;
                    choice.move_type = PokemonType::TYPELESS;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    screens_tests! {
        test_reflect_reduces_physical_damage_by_half: (1, 0, 0, MoveCategory::Physical, 15),
        test_lightscreen_reduces_special_damage_by_half: (0, 1, 0, MoveCategory::Special, 15),
        test_auroraveil_reduces_physical_damage_by_half: (0, 0, 1, MoveCategory::Physical, 15),
        test_auroraveil_reduces_special_damage_by_half: (0, 0, 1, MoveCategory::Special, 15),
        test_reflect_does_not_reduce_special_damage: (1, 0, 0, MoveCategory::Special, 32),
        test_light_screen_does_not_reduce_physical_damage: (0, 1, 0, MoveCategory::Physical, 32),
        test_auroraveil_does_not_stack_with_reflect: (1, 1, 1, MoveCategory::Physical, 15),
        test_auroraveil_does_not_stack_with_lightscreen: (1, 1, 1, MoveCategory::Special, 15),
    }

    macro_rules! volatile_status_tests{
        ($($name:ident: $value:expr,)*) => {
            $(
                #[test]
                fn $name() {
                    let (attacking_volatile_status, defending_volatile_status, move_type, move_name, expected_damage_amount) = $value;
                    let mut state = State::default();
                    let mut choice = Choice {
                        ..Default::default()
                    };
                    let mut s1_vs = VolatileStatusBitset::default();
                    for vs in attacking_volatile_status {
                        s1_vs.insert(vs);
                    }
                    let mut s2_vs = VolatileStatusBitset::default();
                    for vs in defending_volatile_status {
                        s2_vs.insert(vs);
                    }
                    state.side_one.volatile_statuses = s1_vs;
                    state.side_two.volatile_statuses = s2_vs;

                    choice.move_id = move_name;
                    choice.category = MoveCategory::Physical;
                    choice.move_type = move_type;
                    choice.base_power = 40.0;
                    let dmg = calculate_damage(&state, &SideReference::SideOne, &choice, DamageRolls::Average);

                    assert_eq!(expected_damage_amount, dmg.unwrap().0);
                }
             )*
        }
    }
    volatile_status_tests! {
        test_flashfire_boosts_fire_move: (
            vec![PokemonVolatileStatus::FLASHFIRE],
            vec![],
            PokemonType::FIRE,
            Choices::NONE,
            48
        ),
        test_flashfire_does_not_boost_normal_move: (
            vec![PokemonVolatileStatus::FLASHFIRE],
            vec![],
            PokemonType::TYPELESS,
            Choices::NONE,
            32
        ),
        test_magnetrise_makes_pkmn_immune_to_ground_move: (
            vec![],
            vec![PokemonVolatileStatus::MAGNETRISE],
            PokemonType::GROUND,
            Choices::NONE,
            0
        ),
        test_thousandarrows_can_hit_magnetrise_pokemon: (
            vec![],
            vec![PokemonVolatileStatus::MAGNETRISE],
            PokemonType::GROUND,
            Choices::THOUSANDARROWS,
            32
        ),
        test_tarshot_boosts_fire_move: (
            vec![],
            vec![PokemonVolatileStatus::TARSHOT],
            PokemonType::FIRE,
            Choices::NONE,
            64
        ),
        test_slowstart_halves_move: (
            vec![PokemonVolatileStatus::SLOWSTART],
            vec![],
            PokemonType::NORMAL,
            Choices::NONE,
            24
        ),
        test_tarshot_and_flashfire_together: (
            vec![PokemonVolatileStatus::FLASHFIRE],
            vec![PokemonVolatileStatus::TARSHOT],
            PokemonType::FIRE,
            Choices::NONE,
            97
        ),
        test_glaiverush_doubles_damage_against: (
            vec![],
            vec![PokemonVolatileStatus::GLAIVERUSH],
            PokemonType::NORMAL,
            Choices::NONE,
            97
        ),
        test_phantomforce_on_defender_causes_0_damage: (
            vec![],
            vec![PokemonVolatileStatus::PHANTOMFORCE],
            PokemonType::NORMAL,
            Choices::NONE,
            0
        ),
    }
}
