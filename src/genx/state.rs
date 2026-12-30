use super::abilities::{suppresses_abilities, Abilities};
use super::items::Items;
use crate::choices::{Choices, MoveCategory};
use crate::define_enum_with_from_str;
use crate::instruction::BoostInstruction;
use crate::instruction::{
    ChangeSideConditionInstruction, ChangeStatInstruction, ChangeType,
    ChangeVolatileStatusDurationInstruction, Instruction, RemoveVolatileStatusInstruction,
    StateInstructions,
};
use crate::pokemon::PokemonName;
use crate::state::VolatileStatusBitset;
use crate::state::{
    LastUsedMove, Pokemon, PokemonBoostableStat, PokemonIndex, PokemonMoveIndex, PokemonNature,
    PokemonSideCondition, PokemonStatus, PokemonType, Side, SideReference, State, StateWeather,
};
use core::panic;

fn common_pkmn_stat_calc(stat: u16, ev: u16, level: u16) -> u16 {
    // 31 IV always used
    ((2 * stat + 31 + (ev / 4)) * level) / 100
}

#[cfg(feature = "champions")]
fn stat_points_to_effective_ev(stat_points: u16) -> u16 {
    if stat_points == 0 {
        0
    } else {
        8 * stat_points - 4
    }
}

fn multiply_boost(boost_num: i8, stat_value: i16) -> i16 {
    match boost_num {
        -6 => stat_value * 2 / 8,
        -5 => stat_value * 2 / 7,
        -4 => stat_value * 2 / 6,
        -3 => stat_value * 2 / 5,
        -2 => stat_value * 2 / 4,
        -1 => stat_value * 2 / 3,
        0 => stat_value,
        1 => stat_value * 3 / 2,
        2 => stat_value * 4 / 2,
        3 => stat_value * 5 / 2,
        4 => stat_value * 6 / 2,
        5 => stat_value * 7 / 2,
        6 => stat_value * 8 / 2,
        _ => panic!("Invalid boost number: {}", boost_num),
    }
}

#[derive(Debug, PartialEq, Eq, Copy, Clone, Hash)]
pub enum MoveChoice {
    MoveTera(PokemonMoveIndex),
    MoveMega(PokemonMoveIndex),
    Move(PokemonMoveIndex),
    Switch(PokemonIndex),
    TeamPreview(PokemonIndex, PokemonIndex, PokemonIndex), // lead, second, third
    None,
}

impl MoveChoice {
    pub fn to_string(&self, side: &Side) -> String {
        match self {
            MoveChoice::MoveTera(index) => {
                format!("{}-tera", side.get_active_immutable().moves[&index].id).to_lowercase()
            }
            MoveChoice::MoveMega(index) => {
                format!("{}-mega", side.get_active_immutable().moves[&index].id).to_lowercase()
            }
            MoveChoice::Move(index) => {
                format!("{}", side.get_active_immutable().moves[&index].id).to_lowercase()
            }
            MoveChoice::Switch(index) => format!("{}", side.pokemon[*index].id).to_lowercase(),
            MoveChoice::TeamPreview(lead, second, third) => format!(
                "{},{},{}",
                side.pokemon[*lead].id, side.pokemon[*second].id, side.pokemon[*third].id
            )
            .to_lowercase(),
            MoveChoice::None => "No Move".to_string(),
        }
    }
    pub fn from_string(s: &str, side: &Side) -> Option<MoveChoice> {
        let s = s.to_lowercase();
        if s == "none" {
            return Some(MoveChoice::None);
        }

        let mut pkmn_iter = side.pokemon.into_iter();
        while let Some(pkmn) = pkmn_iter.next() {
            if pkmn.id.to_string().to_lowercase() == s
                && pkmn_iter.pokemon_index != side.active_index
            {
                return Some(MoveChoice::Switch(pkmn_iter.pokemon_index));
            }
        }
        let pkmn_id_strings = side
            .pokemon
            .pkmn
            .iter()
            .map(|pkmn| pkmn.id.to_string().to_lowercase())
            .collect::<Vec<String>>();
        let parts = s.split(',').collect::<Vec<&str>>();
        if parts.len() == 3
            && pkmn_id_strings.contains(&parts[0].to_string())
            && pkmn_id_strings.contains(&parts[1].to_string())
            && pkmn_id_strings.contains(&parts[2].to_string())
        {
            let lead_index = pkmn_id_strings
                .iter()
                .position(|id| id == parts[0])
                .unwrap();
            let second_index = pkmn_id_strings
                .iter()
                .position(|id| id == parts[1])
                .unwrap();
            let third_index = pkmn_id_strings
                .iter()
                .position(|id| id == parts[2])
                .unwrap();
            return Some(MoveChoice::TeamPreview(
                PokemonIndex::deserialize(&lead_index.to_string()),
                PokemonIndex::deserialize(&second_index.to_string()),
                PokemonIndex::deserialize(&third_index.to_string()),
            ));
        }

        // check if s endswith `-tera`
        // if it does, find the move with the name and return MoveChoice::MoveTera
        // if it doesn't, find the move with the name and return MoveChoice::Move
        let mut move_iter = side.get_active_immutable().moves.into_iter();
        let mut move_name = s;
        if move_name.ends_with("-tera") {
            move_name = move_name[..move_name.len() - 5].to_string();
            while let Some(mv) = move_iter.next() {
                if format!("{:?}", mv.id).to_lowercase() == move_name {
                    return Some(MoveChoice::MoveTera(move_iter.pokemon_move_index));
                }
            }
        } else if move_name.ends_with("-mega") {
            move_name = move_name[..move_name.len() - 5].to_string();
            while let Some(mv) = move_iter.next() {
                if format!("{:?}", mv.id).to_lowercase() == move_name {
                    return Some(MoveChoice::MoveMega(move_iter.pokemon_move_index));
                }
            }
        } else {
            while let Some(mv) = move_iter.next() {
                if format!("{:?}", mv.id).to_lowercase() == move_name {
                    return Some(MoveChoice::Move(move_iter.pokemon_move_index));
                }
            }
        }

        None
    }
}

define_enum_with_from_str! {
    #[repr(u8)]
    #[derive(PartialEq, Eq, Hash, Debug, Copy, Clone)]
    PokemonVolatileStatus {
        NONE,
        AQUARING,
        ATTRACT,
        AUTOTOMIZE,
        BANEFULBUNKER,
        BIDE,
        BOUNCE,
        BURNINGBULWARK,
        CHARGE,
        CONFUSION,
        CURSE,
        DEFENSECURL,
        DESTINYBOND,
        DIG,
        DISABLE,
        DIVE,
        ELECTRIFY,
        ELECTROSHOT,
        EMBARGO,
        ENCORE,
        ENDURE,
        FLASHFIRE,
        FLINCH,
        FLY,
        FOCUSENERGY,
        FOLLOWME,
        FORESIGHT,
        FREEZESHOCK,
        GASTROACID,
        GEOMANCY,
        GLAIVERUSH,
        GRUDGE,
        HEALBLOCK,
        HELPINGHAND,
        ICEBURN,
        IMPRISON,
        INGRAIN,
        KINGSSHIELD,
        LASERFOCUS,
        LEECHSEED,
        LIGHTSCREEN,
        LOCKEDMOVE,
        MAGICCOAT,
        MAGNETRISE,
        MAXGUARD,
        METEORBEAM,
        MINIMIZE,
        MIRACLEEYE,
        MUSTRECHARGE,
        NIGHTMARE,
        NORETREAT,
        OCTOLOCK,
        PARTIALLYTRAPPED,
        PERISH4,
        PERISH3,
        PERISH2,
        PERISH1,
        PHANTOMFORCE,
        POWDER,
        POWERSHIFT,
        POWERTRICK,
        PROTECT,
        PROTOSYNTHESISATK,
        PROTOSYNTHESISDEF,
        PROTOSYNTHESISSPA,
        PROTOSYNTHESISSPD,
        PROTOSYNTHESISSPE,
        QUARKDRIVEATK,
        QUARKDRIVEDEF,
        QUARKDRIVESPA,
        QUARKDRIVESPD,
        QUARKDRIVESPE,
        RAGE,
        RAGEPOWDER,
        RAZORWIND,
        REFLECT,
        ROOST,
        SALTCURE,
        SHADOWFORCE,
        SKULLBASH,
        SKYATTACK,
        SKYDROP,
        SILKTRAP,
        SLOWSTART,
        SMACKDOWN,
        SNATCH,
        SOLARBEAM,
        SOLARBLADE,
        SPARKLINGARIA,
        SPIKYSHIELD,
        SPOTLIGHT,
        STOCKPILE,
        SUBSTITUTE,
        SYRUPBOMB,
        TARSHOT,
        TAUNT,
        TELEKINESIS,
        THROATCHOP,
        TRUANT,
        TORMENT,
        TYPECHANGE,
        UNBURDEN,
        UPROAR,
        YAWN,
        TRAPPED,
    },
    default = NONE
}

define_enum_with_from_str! {
    #[repr(u8)]
    #[derive(Debug, PartialEq, Copy, Clone)]
    Weather {
        NONE,
        SUN,
        RAIN,
        SAND,
        HAIL,
        SNOW,
        HARSHSUN,
        HEAVYRAIN,
        DELTASTREAM,
    }
}

impl StateWeather {
    pub fn strong_winds_block_weather(&self) -> bool {
        self.weather_type == Weather::DELTASTREAM
    }
}

define_enum_with_from_str! {
    #[repr(u8)]
    #[derive(Debug, PartialEq, Copy, Clone)]
    Terrain {
        NONE,
        ELECTRICTERRAIN,
        PSYCHICTERRAIN,
        MISTYTERRAIN,
        GRASSYTERRAIN,
    }
}

impl Pokemon {
    pub fn can_mega_evolve(&self) -> bool {
        // this assumes that if you have the correct mega stone, you can always mega evolve
        // even if another pkmn on the team already mega evolved
        // it is incorrect but practically most teams aren't going to have multiple mega stones
        if let Some(_mega_evolve_data) = self.id.mega_evolve_target(self.item) {
            true
        } else {
            false
        }
    }

    pub fn recalculate_stats(
        &mut self,
        side_ref: &SideReference,
        instructions: &mut StateInstructions,
    ) {
        // recalculate stats from base-stats and push any changes made to the StateInstructions
        let stats = self.calculate_stats_from_base_stats();
        if stats.1 != self.attack {
            let ins = Instruction::ChangeAttack(ChangeStatInstruction {
                side_ref: *side_ref,
                amount: stats.1 - self.attack,
            });
            self.attack = stats.1;
            instructions.instruction_list.push(ins);
        }
        if stats.2 != self.defense {
            let ins = Instruction::ChangeDefense(ChangeStatInstruction {
                side_ref: *side_ref,
                amount: stats.2 - self.defense,
            });
            self.defense = stats.2;
            instructions.instruction_list.push(ins);
        }
        if stats.3 != self.special_attack {
            let ins = Instruction::ChangeSpecialAttack(ChangeStatInstruction {
                side_ref: *side_ref,
                amount: stats.3 - self.special_attack,
            });
            self.special_attack = stats.3;
            instructions.instruction_list.push(ins);
        }
        if stats.4 != self.special_defense {
            let ins = Instruction::ChangeSpecialDefense(ChangeStatInstruction {
                side_ref: *side_ref,
                amount: stats.4 - self.special_defense,
            });
            self.special_defense = stats.4;
            instructions.instruction_list.push(ins);
        }
        if stats.5 != self.speed {
            let ins = Instruction::ChangeSpeed(ChangeStatInstruction {
                side_ref: *side_ref,
                amount: stats.5 - self.speed,
            });
            self.speed = stats.5;
            instructions.instruction_list.push(ins);
        }
    }
    pub fn calculate_stats_from_base_stats(&self) -> (i16, i16, i16, i16, i16, i16) {
        let base_stats = self.id.base_stats();

        #[cfg(feature = "champions")]
        let evs = (
            stat_points_to_effective_ev(self.evs.0 as u16),
            stat_points_to_effective_ev(self.evs.1 as u16),
            stat_points_to_effective_ev(self.evs.2 as u16),
            stat_points_to_effective_ev(self.evs.3 as u16),
            stat_points_to_effective_ev(self.evs.4 as u16),
            stat_points_to_effective_ev(self.evs.5 as u16),
        );

        #[cfg(not(feature = "champions"))]
        let evs = (
            self.evs.0 as u16,
            self.evs.1 as u16,
            self.evs.2 as u16,
            self.evs.3 as u16,
            self.evs.4 as u16,
            self.evs.5 as u16,
        );

        let mut result = (
            (common_pkmn_stat_calc(base_stats.0 as u16, evs.0, self.level as u16)
                + self.level as u16
                + 10) as i16,
            (common_pkmn_stat_calc(base_stats.1 as u16, evs.1, self.level as u16) + 5) as i16,
            (common_pkmn_stat_calc(base_stats.2 as u16, evs.2, self.level as u16) + 5) as i16,
            (common_pkmn_stat_calc(base_stats.3 as u16, evs.3, self.level as u16) + 5) as i16,
            (common_pkmn_stat_calc(base_stats.4 as u16, evs.4, self.level as u16) + 5) as i16,
            (common_pkmn_stat_calc(base_stats.5 as u16, evs.5, self.level as u16) + 5) as i16,
        );

        match self.nature {
            PokemonNature::LONELY => {
                result.1 = result.1 * 11 / 10; // +Atk
                result.2 = result.2 * 9 / 10; // -Def
            }
            PokemonNature::ADAMANT => {
                result.1 = result.1 * 11 / 10; // +Atk
                result.3 = result.3 * 9 / 10; // -SpA
            }
            PokemonNature::NAUGHTY => {
                result.1 = result.1 * 11 / 10; // +Atk
                result.4 = result.4 * 9 / 10; // -SpD
            }
            PokemonNature::BRAVE => {
                result.1 = result.1 * 11 / 10; // +Atk
                result.5 = result.5 * 9 / 10; // -Spe
            }
            PokemonNature::BOLD => {
                result.2 = result.2 * 11 / 10; // +Def
                result.1 = result.1 * 9 / 10; // -Atk
            }
            PokemonNature::IMPISH => {
                result.2 = result.2 * 11 / 10; // +Def
                result.3 = result.3 * 9 / 10; // -SpA
            }
            PokemonNature::LAX => {
                result.2 = result.2 * 11 / 10; // +Def
                result.4 = result.4 * 9 / 10; // -SpD
            }
            PokemonNature::RELAXED => {
                result.2 = result.2 * 11 / 10; // +Def
                result.5 = result.5 * 9 / 10; // -Spe
            }
            PokemonNature::MODEST => {
                result.3 = result.3 * 11 / 10; // +SpA
                result.1 = result.1 * 9 / 10; // -Atk
            }
            PokemonNature::MILD => {
                result.3 = result.3 * 11 / 10; // +SpA
                result.2 = result.2 * 9 / 10; // -Def
            }
            PokemonNature::RASH => {
                result.3 = result.3 * 11 / 10; // +SpA
                result.4 = result.4 * 9 / 10; // -SpD
            }
            PokemonNature::QUIET => {
                result.3 = result.3 * 11 / 10; // +SpA
                result.5 = result.5 * 9 / 10; // -Spe
            }
            PokemonNature::CALM => {
                result.4 = result.4 * 11 / 10; // +SpD
                result.1 = result.1 * 9 / 10; // -Atk
            }
            PokemonNature::GENTLE => {
                result.4 = result.4 * 11 / 10; // +SpD
                result.2 = result.2 * 9 / 10; // -Def
            }
            PokemonNature::CAREFUL => {
                result.4 = result.4 * 11 / 10; // +SpD
                result.3 = result.3 * 9 / 10; // -SpA
            }
            PokemonNature::SASSY => {
                result.4 = result.4 * 11 / 10; // +SpD
                result.5 = result.5 * 9 / 10; // -Spe
            }
            PokemonNature::TIMID => {
                result.5 = result.5 * 11 / 10; // +Spe
                result.1 = result.1 * 9 / 10; // -Atk
            }
            PokemonNature::HASTY => {
                result.5 = result.5 * 11 / 10; // +Spe
                result.2 = result.2 * 9 / 10; // -Def
            }
            PokemonNature::JOLLY => {
                result.5 = result.5 * 11 / 10; // +Spe
                result.3 = result.3 * 9 / 10; // -SpA
            }
            PokemonNature::NAIVE => {
                result.5 = result.5 * 11 / 10; // +Spe
                result.4 = result.4 * 9 / 10; // -SpD
            }
            // Neutral natures: no change
            PokemonNature::HARDY
            | PokemonNature::DOCILE
            | PokemonNature::SERIOUS
            | PokemonNature::BASHFUL
            | PokemonNature::QUIRKY => {}
        }
        result
    }

    pub fn add_available_moves(
        &self,
        vec: &mut Vec<MoveChoice>,
        last_used_move: &LastUsedMove,
        encored: bool,
        taunted: bool,
        volatile_statuses: &VolatileStatusBitset,
        can_tera: bool,
        side_can_mega: bool,
    ) {
        let heal_blocked = volatile_statuses.contains(&PokemonVolatileStatus::HEALBLOCK);
        let throat_chopped = volatile_statuses.contains(&PokemonVolatileStatus::THROATCHOP);
        let mut iter = self.moves.into_iter();
        while let Some(p) = iter.next() {
            if !p.disabled && p.pp > 0 {
                if (heal_blocked && p.choice.flags.heal) || (throat_chopped && p.choice.flags.sound)
                {
                    continue;
                }
                match last_used_move {
                    LastUsedMove::Move(last_used_move) => {
                        if encored && last_used_move != &iter.pokemon_move_index {
                            continue;
                        } else if (self.moves[last_used_move].id == Choices::BLOODMOON
                            || self.moves[last_used_move].id == Choices::GIGATONHAMMER)
                            && &iter.pokemon_move_index == last_used_move
                        {
                            continue;
                        }
                    }
                    _ => {
                        // there are some situations where you switched out and got encored into
                        // a move from a different pokemon because you also have that move.
                        // just assume nothing is locked in this case
                    }
                }
                if (self.item == Items::ASSAULTVEST || taunted)
                    && self.moves[&iter.pokemon_move_index].choice.category == MoveCategory::Status
                {
                    continue;
                }
                vec.push(MoveChoice::Move(iter.pokemon_move_index));
                if can_tera {
                    vec.push(MoveChoice::MoveTera(iter.pokemon_move_index));
                }
                if side_can_mega && self.can_mega_evolve() {
                    vec.push(MoveChoice::MoveMega(iter.pokemon_move_index));
                }
            }
        }
    }

    pub fn add_move_from_choice(&self, vec: &mut Vec<MoveChoice>, choice: Choices) {
        let mut iter = self.moves.into_iter();
        while let Some(p) = iter.next() {
            if p.id == choice {
                vec.push(MoveChoice::Move(iter.pokemon_move_index));
            }
        }
    }

    #[cfg(feature = "terastallization")]
    pub fn has_type(&self, pkmn_type: &PokemonType) -> bool {
        if self.terastallized {
            pkmn_type == &self.tera_type
        } else {
            pkmn_type == &self.types.0 || pkmn_type == &self.types.1
        }
    }

    #[cfg(not(feature = "terastallization"))]
    pub fn has_type(&self, pkmn_type: &PokemonType) -> bool {
        pkmn_type == &self.types.0 || pkmn_type == &self.types.1
    }

    pub fn item_is_permanent(&self) -> bool {
        match self.item {
            Items::LUSTROUSGLOBE => self.id == PokemonName::PALKIAORIGIN,
            Items::GRISEOUSCORE => self.id == PokemonName::GIRATINAORIGIN,
            Items::ADAMANTCRYSTAL => self.id == PokemonName::DIALGAORIGIN,
            Items::RUSTEDSWORD => {
                self.id == PokemonName::ZACIANCROWNED || self.id == PokemonName::ZACIAN
            }
            Items::RUSTEDSHIELD => {
                self.id == PokemonName::ZAMAZENTACROWNED || self.id == PokemonName::ZAMAZENTA
            }
            Items::SPLASHPLATE => self.id == PokemonName::ARCEUSWATER,
            Items::TOXICPLATE => self.id == PokemonName::ARCEUSPOISON,
            Items::EARTHPLATE => self.id == PokemonName::ARCEUSGROUND,
            Items::STONEPLATE => self.id == PokemonName::ARCEUSROCK,
            Items::INSECTPLATE => self.id == PokemonName::ARCEUSBUG,
            Items::SPOOKYPLATE => self.id == PokemonName::ARCEUSGHOST,
            Items::IRONPLATE => self.id == PokemonName::ARCEUSSTEEL,
            Items::FLAMEPLATE => self.id == PokemonName::ARCEUSFIRE,
            Items::MEADOWPLATE => self.id == PokemonName::ARCEUSGRASS,
            Items::ZAPPLATE => self.id == PokemonName::ARCEUSELECTRIC,
            Items::MINDPLATE => self.id == PokemonName::ARCEUSPSYCHIC,
            Items::ICICLEPLATE => self.id == PokemonName::ARCEUSICE,
            Items::DRACOPLATE => self.id == PokemonName::ARCEUSDRAGON,
            Items::DREADPLATE => self.id == PokemonName::ARCEUSDARK,
            Items::FISTPLATE => self.id == PokemonName::ARCEUSFIGHTING,
            Items::BLANKPLATE => self.id == PokemonName::ARCEUS,
            Items::SKYPLATE => self.id == PokemonName::ARCEUSFLYING,
            Items::PIXIEPLATE => self.id == PokemonName::ARCEUSFAIRY,
            Items::BUGMEMORY => self.id == PokemonName::SILVALLYBUG,
            Items::FIGHTINGMEMORY => self.id == PokemonName::SILVALLYFIGHTING,
            Items::GHOSTMEMORY => self.id == PokemonName::SILVALLYGHOST,
            Items::PSYCHICMEMORY => self.id == PokemonName::SILVALLYPSYCHIC,
            Items::FLYINGMEMORY => self.id == PokemonName::SILVALLYFLYING,
            Items::STEELMEMORY => self.id == PokemonName::SILVALLYSTEEL,
            Items::ICEMEMORY => self.id == PokemonName::SILVALLYICE,
            Items::POISONMEMORY => self.id == PokemonName::SILVALLYPOISON,
            Items::FIREMEMORY => self.id == PokemonName::SILVALLYFIRE,
            Items::DRAGONMEMORY => self.id == PokemonName::SILVALLYDRAGON,
            Items::GROUNDMEMORY => self.id == PokemonName::SILVALLYGROUND,
            Items::WATERMEMORY => self.id == PokemonName::SILVALLYWATER,
            Items::DARKMEMORY => self.id == PokemonName::SILVALLYDARK,
            Items::ROCKMEMORY => self.id == PokemonName::SILVALLYROCK,
            Items::GRASSMEMORY => self.id == PokemonName::SILVALLYGRASS,
            Items::FAIRYMEMORY => self.id == PokemonName::SILVALLYFAIRY,
            Items::ELECTRICMEMORY => self.id == PokemonName::SILVALLYELECTRIC,
            Items::CORNERSTONEMASK => {
                self.id == PokemonName::OGERPONCORNERSTONE
                    || self.id == PokemonName::OGERPONCORNERSTONETERA
            }
            Items::HEARTHFLAMEMASK => {
                self.id == PokemonName::OGERPONHEARTHFLAME
                    || self.id == PokemonName::OGERPONHEARTHFLAMETERA
            }
            Items::WELLSPRINGMASK => {
                self.id == PokemonName::OGERPONWELLSPRING
                    || self.id == PokemonName::OGERPONWELLSPRINGTERA
            }
            Items::VENUSAURITE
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
            | Items::ABSOLITEZ
            | Items::BARBARACITE
            | Items::BAXCALIBRITE
            | Items::DARKRANITE
            | Items::DRAGALGITE
            | Items::EELEKTROSSITE
            | Items::FALINKSITE
            | Items::GARCHOMPITEZ
            | Items::GOLISOPITE
            | Items::HEATRANITE
            | Items::LUCARIONITEZ
            | Items::MAGEARNITE
            | Items::MALAMARITE
            | Items::PYROARITE
            | Items::RAICHUNITEX
            | Items::RAICHUNITEY
            | Items::SCOLIPITE
            | Items::SCRAFTINITE
            | Items::STARAPTITE
            | Items::TATSUGIRINITE
            | Items::ZERAORITE
            | Items::ZYGARDITE => true,
            _ => false,
        }
    }

    pub fn item_can_be_removed(&self) -> bool {
        if self.ability == Abilities::STICKYHOLD {
            return false;
        }
        !self.item_is_permanent()
    }

    pub fn is_grounded(&self) -> bool {
        if self.item == Items::IRONBALL {
            return true;
        }
        if self.has_type(&PokemonType::FLYING)
            || self.ability == Abilities::LEVITATE
            || self.ability == Abilities::EELEVATE
            || self.item == Items::AIRBALLOON
        {
            return false;
        }
        true
    }

    pub fn volatile_status_can_be_applied(
        &self,
        volatile_status: &PokemonVolatileStatus,
        active_volatiles: &VolatileStatusBitset,
        first_move: bool,
    ) -> bool {
        if active_volatiles.contains(volatile_status) || self.hp == 0 {
            return false;
        }
        match volatile_status {
            PokemonVolatileStatus::LEECHSEED => {
                if self.has_type(&PokemonType::GRASS)
                    || active_volatiles.contains(&PokemonVolatileStatus::SUBSTITUTE)
                {
                    return false;
                }
                true
            }
            PokemonVolatileStatus::CONFUSION => {
                if active_volatiles.contains(&PokemonVolatileStatus::SUBSTITUTE)
                    || self.ability == Abilities::OWNTEMPO
                {
                    return false;
                }
                true
            }
            #[cfg(not(any(feature = "gen4", feature = "gen5")))]
            PokemonVolatileStatus::TRAPPED if self.has_type(&PokemonType::GHOST) => false,
            PokemonVolatileStatus::TRAPPED => {
                if active_volatiles.contains(&PokemonVolatileStatus::SUBSTITUTE) {
                    return false;
                }
                true
            }
            PokemonVolatileStatus::SUBSTITUTE => self.hp > self.maxhp / 4,
            PokemonVolatileStatus::SMACKDOWN => {
                active_volatiles.contains(&PokemonVolatileStatus::MAGNETRISE)
                    || (self.item != Items::IRONBALL
                        && !active_volatiles.contains(&PokemonVolatileStatus::INGRAIN)
                        && (self.has_type(&PokemonType::FLYING)
                            || matches!(self.ability, Abilities::LEVITATE | Abilities::EELEVATE)))
            }
            PokemonVolatileStatus::FLINCH => first_move,
            PokemonVolatileStatus::PROTECT
            | PokemonVolatileStatus::BANEFULBUNKER
            | PokemonVolatileStatus::BURNINGBULWARK
            | PokemonVolatileStatus::SPIKYSHIELD
            | PokemonVolatileStatus::SILKTRAP
            | PokemonVolatileStatus::ENDURE => first_move,
            #[cfg(not(any(feature = "gen4", feature = "gen5")))]
            PokemonVolatileStatus::TAUNT if self.ability == Abilities::OBLIVIOUS => false,
            PokemonVolatileStatus::ATTRACT if self.ability == Abilities::OBLIVIOUS => false,
            _ => true,
        }
    }

    pub fn immune_to_stats_lowered_by_opponent(
        &self,
        stat: &PokemonBoostableStat,
        volatiles: &VolatileStatusBitset,
    ) -> bool {
        if [
            Abilities::CLEARBODY,
            Abilities::WHITESMOKE,
            Abilities::FULLMETALBODY,
        ]
        .contains(&self.ability)
            || ([Items::CLEARAMULET].contains(&self.item))
        {
            return true;
        }

        if volatiles.contains(&PokemonVolatileStatus::SUBSTITUTE) {
            return true;
        }

        if stat == &PokemonBoostableStat::Attack && self.ability == Abilities::HYPERCUTTER {
            return true;
        } else if stat == &PokemonBoostableStat::Accuracy && self.ability == Abilities::KEENEYE {
            return true;
        }

        false
    }
}

const ALL_POKEMON_INDICES: [PokemonIndex; 6] = [
    PokemonIndex::P0,
    PokemonIndex::P1,
    PokemonIndex::P2,
    PokemonIndex::P3,
    PokemonIndex::P4,
    PokemonIndex::P5,
];

impl Side {
    pub fn active_is_grounded(&self) -> bool {
        let active = self.get_active_immutable();
        if self
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SMACKDOWN)
        {
            return true;
        }
        active.is_grounded()
            && (active.item == Items::IRONBALL
                || !self
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::MAGNETRISE))
    }

    pub fn healing_is_blocked(&self) -> bool {
        self.volatile_statuses
            .contains(&PokemonVolatileStatus::HEALBLOCK)
    }

    #[cfg(feature = "gen4")]
    pub fn item_and_ability_healing_is_blocked(&self) -> bool {
        false
    }

    #[cfg(not(feature = "gen4"))]
    pub fn item_and_ability_healing_is_blocked(&self) -> bool {
        self.healing_is_blocked()
    }

    // generates BSS team preview options
    // BSS is a 6v6 game at team preview, but only 3v3 in battle.
    // This should generate all 60 options for both sides using MoveChoice::TeamPreview.
    // 60 options because: 6 choose 3 = 20, and each side must select a lead, so 20 * 3 = 60.
    // MoveChoice::TeamPreview(lead, reserve1, reserve2) where lead is the index of the lead pokemon,
    // and reserve1 and reserve2 are the indices of the other two pokemon.
    // Note that the order of reserve1 and reserve2 does not matter, so we can just generate all combinations of 3 pokemon from 6,
    // and then for each combination, generate 3 permutations of the 3 pokemon to determine the lead.
    pub fn bss_team_preview_get_all_options(&self) -> Vec<MoveChoice> {
        let mut options = Vec::with_capacity(60);

        let num_pkmn_indices = ALL_POKEMON_INDICES.len();
        for i in 0..num_pkmn_indices {
            for j in (i + 1)..num_pkmn_indices {
                for k in (j + 1)..num_pkmn_indices {
                    let lead = ALL_POKEMON_INDICES[i];
                    let reserve1 = ALL_POKEMON_INDICES[j];
                    let reserve2 = ALL_POKEMON_INDICES[k];
                    options.push(MoveChoice::TeamPreview(lead, reserve1, reserve2));
                    options.push(MoveChoice::TeamPreview(reserve1, lead, reserve2));
                    options.push(MoveChoice::TeamPreview(reserve2, lead, reserve1));
                }
            }
        }
        options
    }

    pub fn reset_negative_boosts(
        &mut self,
        side_ref: SideReference,
        instructions: &mut StateInstructions,
    ) -> bool {
        let mut changed = false;
        if self.attack_boost < 0 {
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref,
                    stat: PokemonBoostableStat::Attack,
                    amount: -self.attack_boost,
                }));
            self.attack_boost = 0;
            changed = true;
        }
        if self.defense_boost < 0 {
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref,
                    stat: PokemonBoostableStat::Defense,
                    amount: -self.defense_boost,
                }));
            self.defense_boost = 0;
            changed = true;
        }
        if self.special_attack_boost < 0 {
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref,
                    stat: PokemonBoostableStat::SpecialAttack,
                    amount: -self.special_attack_boost,
                }));
            self.special_attack_boost = 0;
            changed = true;
        }
        if self.special_defense_boost < 0 {
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref,
                    stat: PokemonBoostableStat::SpecialDefense,
                    amount: -self.special_defense_boost,
                }));
            self.special_defense_boost = 0;
            changed = true;
        }
        if self.speed_boost < 0 {
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref,
                    stat: PokemonBoostableStat::Speed,
                    amount: -self.speed_boost,
                }));
            self.speed_boost = 0;
            changed = true;
        }
        if self.accuracy_boost < 0 {
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref,
                    stat: PokemonBoostableStat::Accuracy,
                    amount: -self.accuracy_boost,
                }));
            self.accuracy_boost = 0;
            changed = true;
        }
        if self.evasion_boost < 0 {
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref,
                    stat: PokemonBoostableStat::Evasion,
                    amount: -self.evasion_boost,
                }));
            self.evasion_boost = 0;
            changed = true;
        }
        changed
    }
    pub fn active_is_semi_invulnerable(&self) -> bool {
        [
            PokemonVolatileStatus::BOUNCE,
            PokemonVolatileStatus::DIG,
            PokemonVolatileStatus::DIVE,
            PokemonVolatileStatus::FLY,
            PokemonVolatileStatus::PHANTOMFORCE,
            PokemonVolatileStatus::SHADOWFORCE,
        ]
        .iter()
        .any(|v| self.volatile_statuses.contains(v))
    }

    pub fn active_is_charging_move(&self) -> Option<PokemonMoveIndex> {
        const CHARGE_VOLATILES: &[(PokemonVolatileStatus, Choices)] = &[
            (PokemonVolatileStatus::BOUNCE, Choices::BOUNCE),
            (PokemonVolatileStatus::DIG, Choices::DIG),
            (PokemonVolatileStatus::DIVE, Choices::DIVE),
            (PokemonVolatileStatus::FLY, Choices::FLY),
            (PokemonVolatileStatus::FREEZESHOCK, Choices::FREEZESHOCK),
            (PokemonVolatileStatus::GEOMANCY, Choices::GEOMANCY),
            (PokemonVolatileStatus::ICEBURN, Choices::ICEBURN),
            (PokemonVolatileStatus::METEORBEAM, Choices::METEORBEAM),
            (PokemonVolatileStatus::ELECTROSHOT, Choices::ELECTROSHOT),
            (PokemonVolatileStatus::PHANTOMFORCE, Choices::PHANTOMFORCE),
            (PokemonVolatileStatus::RAZORWIND, Choices::RAZORWIND),
            (PokemonVolatileStatus::SHADOWFORCE, Choices::SHADOWFORCE),
            (PokemonVolatileStatus::SKULLBASH, Choices::SKULLBASH),
            (PokemonVolatileStatus::SKYATTACK, Choices::SKYATTACK),
            (PokemonVolatileStatus::SKYDROP, Choices::SKYDROP),
            (PokemonVolatileStatus::SOLARBEAM, Choices::SOLARBEAM),
            (PokemonVolatileStatus::SOLARBLADE, Choices::SOLARBLADE),
        ];

        let vs = &self.volatile_statuses;

        for (volatile, choice_id) in CHARGE_VOLATILES {
            if vs.contains(volatile) {
                let mut iter = self.get_active_immutable().moves.into_iter();
                while let Some(mv) = iter.next() {
                    if mv.id == *choice_id {
                        return Some(iter.pokemon_move_index);
                    }
                }
            }
        }
        None
    }

    pub fn calculate_highest_stat(&self) -> PokemonBoostableStat {
        let mut highest_stat = PokemonBoostableStat::Attack;
        let mut highest_stat_value = self.calculate_boosted_stat(PokemonBoostableStat::Attack);
        for stat in [
            PokemonBoostableStat::Defense,
            PokemonBoostableStat::SpecialAttack,
            PokemonBoostableStat::SpecialDefense,
            PokemonBoostableStat::Speed,
        ] {
            let stat_value = self.calculate_boosted_stat(stat);
            if stat_value > highest_stat_value {
                highest_stat = stat;
                highest_stat_value = stat_value;
            }
        }
        highest_stat
    }
    pub fn get_boost_from_boost_enum(&self, boost_enum: &PokemonBoostableStat) -> i8 {
        match boost_enum {
            PokemonBoostableStat::Attack => self.attack_boost,
            PokemonBoostableStat::Defense => self.defense_boost,
            PokemonBoostableStat::SpecialAttack => self.special_attack_boost,
            PokemonBoostableStat::SpecialDefense => self.special_defense_boost,
            PokemonBoostableStat::Speed => self.speed_boost,
            PokemonBoostableStat::Evasion => self.evasion_boost,
            PokemonBoostableStat::Accuracy => self.accuracy_boost,
        }
    }

    pub fn calculate_boosted_stat(&self, stat: PokemonBoostableStat) -> i16 {
        /*
        In Gen4, simple doubles the effective boost, without it visually being doubled
        It will not boost beyond an effective value of 6 though.
        */
        let active = self.get_active_immutable();
        match stat {
            PokemonBoostableStat::Attack => {
                #[cfg(feature = "gen4")]
                let boost = if active.ability == Abilities::SIMPLE {
                    (self.attack_boost * 2).min(6).max(-6)
                } else {
                    self.attack_boost
                };

                #[cfg(not(feature = "gen4"))]
                let boost = self.attack_boost;

                multiply_boost(boost, active.attack)
            }
            PokemonBoostableStat::Defense => {
                #[cfg(feature = "gen4")]
                let boost = if active.ability == Abilities::SIMPLE {
                    (self.defense_boost * 2).min(6).max(-6)
                } else {
                    self.defense_boost
                };
                #[cfg(not(feature = "gen4"))]
                let boost = self.defense_boost;

                multiply_boost(boost, active.defense)
            }
            PokemonBoostableStat::SpecialAttack => {
                #[cfg(feature = "gen4")]
                let boost = if active.ability == Abilities::SIMPLE {
                    (self.special_attack_boost * 2).min(6).max(-6)
                } else {
                    self.special_attack_boost
                };
                #[cfg(not(feature = "gen4"))]
                let boost = self.special_attack_boost;

                multiply_boost(boost, active.special_attack)
            }
            PokemonBoostableStat::SpecialDefense => {
                #[cfg(feature = "gen4")]
                let boost = if active.ability == Abilities::SIMPLE {
                    (self.special_defense_boost * 2).min(6).max(-6)
                } else {
                    self.special_defense_boost
                };
                #[cfg(not(feature = "gen4"))]
                let boost = self.special_defense_boost;

                multiply_boost(boost, active.special_defense)
            }
            PokemonBoostableStat::Speed => {
                #[cfg(feature = "gen4")]
                let boost = if active.ability == Abilities::SIMPLE {
                    (self.speed_boost * 2).min(6).max(-6)
                } else {
                    self.speed_boost
                };
                #[cfg(not(feature = "gen4"))]
                let boost = self.speed_boost;

                multiply_boost(boost, active.speed)
            }
            _ => {
                panic!("Not implemented")
            }
        }
    }

    pub fn has_alive_non_rested_sleeping_pkmn(&self) -> bool {
        for p in self.pokemon.into_iter() {
            if p.status == PokemonStatus::SLEEP && p.hp > 0 && p.rest_turns == 0 {
                return true;
            }
        }
        false
    }

    #[cfg(not(feature = "terastallization"))]
    pub fn can_use_tera(&self) -> bool {
        false
    }

    #[cfg(feature = "terastallization")]
    pub fn can_use_tera(&self) -> bool {
        for p in self.pokemon.into_iter() {
            if p.terastallized {
                return false;
            }
        }
        true
    }

    pub fn can_use_mega(&self) -> bool {
        for p in self.pokemon.into_iter() {
            if p.mega_evolved {
                return false;
            }
        }
        true
    }

    pub fn add_switches(&self, vec: &mut Vec<MoveChoice>) {
        let mut iter = self.pokemon.into_iter();
        while let Some(p) = iter.next() {
            if p.hp > 0 && iter.pokemon_index != self.active_index {
                vec.push(MoveChoice::Switch(iter.pokemon_index));
            }
        }
        if vec.len() == 0 {
            vec.push(MoveChoice::None);
        }
    }

    pub fn trapped(&self, opponent_active: &Pokemon) -> bool {
        let active_pkmn = self.get_active_immutable();
        if self
            .volatile_statuses
            .contains(&PokemonVolatileStatus::LOCKEDMOVE)
            || self
                .volatile_statuses
                .contains(&PokemonVolatileStatus::NORETREAT)
        {
            return true;
        }
        if active_pkmn.item == Items::SHEDSHELL || active_pkmn.has_type(&PokemonType::GHOST) {
            return false;
        } else if self
            .volatile_statuses
            .contains(&PokemonVolatileStatus::PARTIALLYTRAPPED)
            || self
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TRAPPED)
        {
            return true;
        } else if opponent_active.ability == Abilities::SHADOWTAG {
            return true;
        } else if opponent_active.ability == Abilities::ARENATRAP && active_pkmn.is_grounded() {
            return true;
        } else if opponent_active.ability == Abilities::MAGNETPULL
            && active_pkmn.has_type(&PokemonType::STEEL)
        {
            return true;
        }
        false
    }

    pub fn num_fainted_pkmn(&self) -> i8 {
        let mut count = 0;
        for p in self.pokemon.into_iter() {
            if p.hp == 0 && p.id != PokemonName::NONE {
                count += 1;
            }
        }
        count
    }
}

impl State {
    pub fn has_magic_guard(&self, side_ref: &SideReference) -> bool {
        let (side, other_side) = self.get_both_sides_immutable(side_ref);
        side.get_active_immutable().ability == Abilities::MAGICGUARD
            && !suppresses_abilities(other_side.get_active_immutable())
    }

    pub fn root_get_all_options(&self) -> (Vec<MoveChoice>, Vec<MoveChoice>) {
        #[cfg(feature = "bss")]
        if self.team_preview {
            return (
                self.side_one.bss_team_preview_get_all_options(),
                self.side_two.bss_team_preview_get_all_options(),
            );
        }

        if self.team_preview {
            let mut s1_options = Vec::with_capacity(6);
            let mut s2_options = Vec::with_capacity(6);

            let mut pkmn_iter = self.side_one.pokemon.into_iter();
            while let Some(_) = pkmn_iter.next() {
                if self.side_one.pokemon[pkmn_iter.pokemon_index].hp > 0 {
                    s1_options.push(MoveChoice::Switch(pkmn_iter.pokemon_index));
                }
            }
            let mut pkmn_iter = self.side_two.pokemon.into_iter();
            while let Some(_) = pkmn_iter.next() {
                if self.side_two.pokemon[pkmn_iter.pokemon_index].hp > 0 {
                    s2_options.push(MoveChoice::Switch(pkmn_iter.pokemon_index));
                }
            }
            return (s1_options, s2_options);
        }

        let (mut s1_options, mut s2_options) = self.get_all_options();

        if self.side_one.force_trapped {
            s1_options.retain(|x| match x {
                MoveChoice::Move(_) | MoveChoice::MoveTera(_) | MoveChoice::MoveMega(_) => true,
                MoveChoice::Switch(_) => false,
                MoveChoice::TeamPreview(_, _, _) => false,
                MoveChoice::None => true,
            });
        }
        if self.side_one.slow_uturn_move {
            s1_options.clear();
            let encored = self
                .side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::ENCORE);
            let taunted = self
                .side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TAUNT);
            self.side_one.get_active_immutable().add_available_moves(
                &mut s1_options,
                &self.side_one.last_used_move,
                encored,
                taunted,
                &self.side_one.volatile_statuses,
                self.side_one.can_use_tera(),
                self.side_one.can_use_mega(),
            );
        }

        if self.side_two.force_trapped {
            s2_options.retain(|x| match x {
                MoveChoice::Move(_) | MoveChoice::MoveTera(_) | MoveChoice::MoveMega(_) => true,
                MoveChoice::Switch(_) => false,
                MoveChoice::TeamPreview(_, _, _) => false,
                MoveChoice::None => true,
            });
        }
        if self.side_two.slow_uturn_move {
            s2_options.clear();
            let encored = self
                .side_two
                .volatile_statuses
                .contains(&PokemonVolatileStatus::ENCORE);
            let taunted = self
                .side_two
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TAUNT);
            self.side_two.get_active_immutable().add_available_moves(
                &mut s2_options,
                &self.side_two.last_used_move,
                encored,
                taunted,
                &self.side_two.volatile_statuses,
                self.side_two.can_use_tera(),
                self.side_two.can_use_mega(),
            );
        }

        if s1_options.len() == 0 {
            s1_options.push(MoveChoice::None);
        }
        if s2_options.len() == 0 {
            s2_options.push(MoveChoice::None);
        }

        (s1_options, s2_options)
    }

    pub fn get_all_options(&self) -> (Vec<MoveChoice>, Vec<MoveChoice>) {
        let mut side_one_options: Vec<MoveChoice> = Vec::with_capacity(9);
        let mut side_two_options: Vec<MoveChoice> = Vec::with_capacity(9);

        let side_one_active = self.side_one.get_active_immutable();
        let side_two_active = self.side_two.get_active_immutable();

        if self.side_one.force_switch {
            self.side_one.add_switches(&mut side_one_options);
            if self.side_two.switch_out_move_second_saved_move == Choices::NONE {
                side_two_options.push(MoveChoice::None);
            } else {
                self.side_two.get_active_immutable().add_move_from_choice(
                    &mut side_two_options,
                    self.side_two.switch_out_move_second_saved_move,
                );
            }
            return (side_one_options, side_two_options);
        }

        if self.side_two.force_switch {
            self.side_two.add_switches(&mut side_two_options);
            if self.side_one.switch_out_move_second_saved_move == Choices::NONE {
                side_one_options.push(MoveChoice::None);
            } else {
                self.side_one.get_active_immutable().add_move_from_choice(
                    &mut side_one_options,
                    self.side_one.switch_out_move_second_saved_move,
                );
            }
            return (side_one_options, side_two_options);
        }

        let side_one_force_switch = self.side_one.get_active_immutable().hp <= 0;
        let side_two_force_switch = self.side_two.get_active_immutable().hp <= 0;

        if side_one_force_switch && side_two_force_switch {
            self.side_one.add_switches(&mut side_one_options);
            self.side_two.add_switches(&mut side_two_options);
            return (side_one_options, side_two_options);
        }
        if side_one_force_switch {
            self.side_one.add_switches(&mut side_one_options);
            side_two_options.push(MoveChoice::None);
            return (side_one_options, side_two_options);
        }
        if side_two_force_switch {
            side_one_options.push(MoveChoice::None);
            self.side_two.add_switches(&mut side_two_options);
            return (side_one_options, side_two_options);
        }

        if self
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::MUSTRECHARGE)
        {
            side_one_options.push(MoveChoice::None);
        } else if let Some(mv_index) = self.side_one.active_is_charging_move() {
            side_one_options.push(MoveChoice::Move(mv_index));
        } else {
            let encored = self
                .side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::ENCORE);
            let taunted = self
                .side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TAUNT);
            self.side_one.get_active_immutable().add_available_moves(
                &mut side_one_options,
                &self.side_one.last_used_move,
                encored,
                taunted,
                &self.side_one.volatile_statuses,
                self.side_one.can_use_tera(),
                self.side_one.can_use_mega(),
            );
            if !self.side_one.trapped(side_two_active) {
                self.side_one.add_switches(&mut side_one_options);
            }
        }

        if self
            .side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::MUSTRECHARGE)
        {
            side_two_options.push(MoveChoice::None);
        } else if let Some(mv_index) = self.side_two.active_is_charging_move() {
            side_two_options.push(MoveChoice::Move(mv_index));
        } else {
            let encored = self
                .side_two
                .volatile_statuses
                .contains(&PokemonVolatileStatus::ENCORE);
            let taunted = self
                .side_two
                .volatile_statuses
                .contains(&PokemonVolatileStatus::TAUNT);
            self.side_two.get_active_immutable().add_available_moves(
                &mut side_two_options,
                &self.side_two.last_used_move,
                encored,
                taunted,
                &self.side_two.volatile_statuses,
                self.side_two.can_use_tera(),
                self.side_two.can_use_mega(),
            );
            if !self.side_two.trapped(side_one_active) {
                self.side_two.add_switches(&mut side_two_options);
            }
        }

        if side_one_options.len() == 0 {
            side_one_options.push(MoveChoice::None);
        }
        if side_two_options.len() == 0 {
            side_two_options.push(MoveChoice::None);
        }

        (side_one_options, side_two_options)
    }

    pub fn reset_toxic_count(
        &mut self,
        side_ref: &SideReference,
        vec_to_add_to: &mut Vec<Instruction>,
    ) {
        let side = self.get_side(side_ref);
        if side.side_conditions.toxic_count > 0 {
            vec_to_add_to.push(Instruction::ChangeSideCondition(
                ChangeSideConditionInstruction {
                    side_ref: *side_ref,
                    side_condition: PokemonSideCondition::ToxicCount,
                    amount: -1 * side.side_conditions.toxic_count,
                },
            ));
            side.side_conditions.toxic_count = 0;
        }
    }

    pub fn remove_volatile_statuses_on_switch(
        &mut self,
        side_ref: &SideReference,
        instructions: &mut Vec<Instruction>,
        baton_passing: bool,
        shed_tailing: bool,
    ) {
        let side = self.get_side(side_ref);

        // Take ownership of the current set to avoid borrow conflicts
        // since we may need to modify the side in the loop
        let mut volatile_statuses = std::mem::take(&mut side.volatile_statuses);

        volatile_statuses.retain(&mut |pkmn_volatile_status| {
            let should_retain = match pkmn_volatile_status {
                PokemonVolatileStatus::SUBSTITUTE => baton_passing || shed_tailing,
                PokemonVolatileStatus::LEECHSEED => baton_passing,
                PokemonVolatileStatus::TYPECHANGE => {
                    let active = side.get_active();
                    if active.base_types != active.types {
                        instructions.push(Instruction::ChangeType(ChangeType {
                            side_ref: *side_ref,
                            new_types: active.base_types,
                            old_types: active.types,
                        }));
                        active.types = active.base_types;
                    }
                    false
                }
                // While you can't switch out of a locked move you can be forced out in other ways
                PokemonVolatileStatus::LOCKEDMOVE => {
                    instructions.push(Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: *pkmn_volatile_status,
                            amount: -1 * side.volatile_status_durations.lockedmove,
                        },
                    ));
                    side.volatile_status_durations.lockedmove = 0;
                    false
                }
                PokemonVolatileStatus::YAWN => {
                    instructions.push(Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: *pkmn_volatile_status,
                            amount: -1 * side.volatile_status_durations.yawn,
                        },
                    ));
                    side.volatile_status_durations.yawn = 0;
                    false
                }
                PokemonVolatileStatus::HEALBLOCK => {
                    instructions.push(Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: *pkmn_volatile_status,
                            amount: -1 * side.volatile_status_durations.healblock,
                        },
                    ));
                    side.volatile_status_durations.healblock = 0;
                    false
                }
                PokemonVolatileStatus::THROATCHOP => {
                    instructions.push(Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: *pkmn_volatile_status,
                            amount: -1 * side.volatile_status_durations.throatchop,
                        },
                    ));
                    side.volatile_status_durations.throatchop = 0;
                    false
                }
                PokemonVolatileStatus::PARTIALLYTRAPPED => {
                    instructions.push(Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: *pkmn_volatile_status,
                            amount: -1 * side.volatile_status_durations.partiallytrapped,
                        },
                    ));
                    side.volatile_status_durations.partiallytrapped = 0;
                    false
                }
                PokemonVolatileStatus::CONFUSION if !baton_passing => {
                    let duration = side.volatile_status_durations.confusion;
                    if duration != 0 {
                        instructions.push(Instruction::ChangeVolatileStatusDuration(
                            ChangeVolatileStatusDurationInstruction {
                                side_ref: *side_ref,
                                volatile_status: *pkmn_volatile_status,
                                amount: -1 * duration,
                            },
                        ));
                        side.volatile_status_durations.confusion = 0;
                    }
                    false
                }
                PokemonVolatileStatus::TAUNT => {
                    instructions.push(Instruction::ChangeVolatileStatusDuration(
                        ChangeVolatileStatusDurationInstruction {
                            side_ref: *side_ref,
                            volatile_status: *pkmn_volatile_status,
                            amount: -1 * side.volatile_status_durations.taunt,
                        },
                    ));
                    side.volatile_status_durations.taunt = 0;
                    false
                }
                _ => false,
            };

            if !should_retain {
                instructions.push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: *pkmn_volatile_status,
                    },
                ));
            }
            should_retain
        });

        // Clean up by re-setting the volatile statuses
        side.volatile_statuses = volatile_statuses;
    }

    pub fn terrain_is_active(&self, terrain: &Terrain) -> bool {
        &self.terrain.terrain_type == terrain && self.terrain.turns_remaining > 0
    }

    pub fn get_terrain(&self) -> Terrain {
        if self.terrain.turns_remaining > 0 {
            self.terrain.terrain_type
        } else {
            Terrain::NONE
        }
    }

    pub fn get_weather(&self) -> Weather {
        if self.weather.turns_remaining == 0 {
            return Weather::NONE;
        }
        if self.weather_is_suppressed() {
            Weather::NONE
        } else {
            self.weather.weather_type
        }
    }

    pub fn weather_is_active(&self, weather: &Weather) -> bool {
        &self.weather.weather_type == weather && !self.weather_is_suppressed()
    }

    fn weather_is_suppressed(&self) -> bool {
        [&self.side_one, &self.side_two].iter().any(|side| {
            let active = side.get_active_immutable();
            matches!(active.ability, Abilities::AIRLOCK | Abilities::CLOUDNINE) && active.hp > 0
        })
    }

    fn _state_contains_any_move(&self, moves: &[Choices]) -> bool {
        for s in [&self.side_one, &self.side_two] {
            for pkmn in s.pokemon.into_iter() {
                for mv in pkmn.moves.into_iter() {
                    if moves.contains(&mv.id) {
                        return true;
                    }
                }
            }
        }

        false
    }

    pub fn set_damage_dealt_flag(&mut self) {
        if self._state_contains_any_move(&[
            Choices::COUNTER,
            Choices::MIRRORCOAT,
            Choices::METALBURST,
            Choices::COMEUPPANCE,
            Choices::FOCUSPUNCH,
            Choices::AVALANCHE,
        ]) || (self._state_contains_any_move(&[Choices::FUSIONBOLT])
            && self._state_contains_any_move(&[Choices::FUSIONFLARE]))
        {
            self.use_damage_dealt = true
        }
    }

    pub fn set_last_used_move_flag(&mut self) {
        if self._state_contains_any_move(&[
            Choices::ENCORE,
            Choices::FAKEOUT,
            Choices::FIRSTIMPRESSION,
            Choices::BLOODMOON,
            Choices::GIGATONHAMMER,
        ]) || [&self.side_one, &self.side_two].iter().any(|side| {
            side.pokemon
                .into_iter()
                .any(|p| matches!(p.ability, Abilities::SLOWSTART | Abilities::SPEEDBOOST))
        }) {
            self.use_last_used_move = true
        }
    }

    pub fn set_conditional_mechanics(&mut self) {
        /*
        These mechanics are not always relevant but when they are it
        is important that they are enabled. Enabling them all the time would
        suffer about a 20% performance hit.
        */
        self.set_damage_dealt_flag();
        self.set_last_used_move_flag();
    }
}
