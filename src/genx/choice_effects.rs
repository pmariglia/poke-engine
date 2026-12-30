use super::abilities::{
    ability_after_damage_hit, ignores_target_ability, restore_ice_face, skill_swap,
    soulheart_after_indirect_faint, steal_items_after_move, suppresses_abilities,
    target_item_can_be_removed, Abilities,
};
use super::damage_calc::move_type_effectiveness;
use super::generate_instructions::{
    add_remove_status_instructions, apply_boost_from_opponent, apply_boost_instruction,
    survives_lethal_hit_with_sturdy,
};
use super::items::{
    eat_stolen_berry, is_berry, is_choice_item, rocky_helmet_after_damage_hit, Items,
};
use super::state::{PokemonVolatileStatus, Terrain, Weather};
use crate::choices::{
    Boost, Choice, Choices, Effect, Heal, MoveCategory, MoveTarget, Secondary, StatBoosts,
    VolatileStatus,
};
use crate::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeItemInstruction,
    ChangeSideConditionInstruction, ChangeStatusInstruction, ChangeSubsituteHealthInstruction,
    ChangeTerrain, ChangeType, ChangeVolatileStatusDurationInstruction, ChangeWeather,
    ChangeWishInstruction, DamageInstruction, HealInstruction, Instruction,
    RemoveVolatileStatusInstruction, SetFutureSightInstruction, SetSleepTurnsInstruction,
    StateInstructions, ToggleTrickRoomInstruction,
};
use crate::pokemon::PokemonName;
use crate::state::VolatileStatusBitset;
use crate::state::{
    pokemon_index_iter, LastUsedMove, Pokemon, PokemonBoostableStat, PokemonSideCondition,
    PokemonStatus, PokemonType, Side, SideReference, State,
};
use std::cmp;

pub const CHOICE_THAWS_USER: [Choices; 10] = [
    Choices::FLAMEWHEEL,
    Choices::SACREDFIRE,
    Choices::FLAREBLITZ,
    Choices::FUSIONFLARE,
    Choices::SCALD,
    Choices::STEAMERUPTION,
    Choices::BURNUP,
    Choices::PYROBALL,
    Choices::SCORCHINGSANDS,
    Choices::MATCHAGOTCHA,
];

// heavy metal doubles a pokemon's weight and light metal halves it
fn weight_kg(pkmn: &Pokemon, ignore_ability: bool) -> f32 {
    let weight = match pkmn.id {
        PokemonName::MINIORMETEOR => 40.0,
        PokemonName::PALAFINHERO => 97.4,
        _ if pkmn.ability == Abilities::SHIELDSDOWN => 0.3,
        _ => pkmn.weight_kg,
    };
    if ignore_ability {
        return weight;
    }
    match pkmn.ability {
        Abilities::HEAVYMETAL => weight * 2.0,
        // PS works in hectograms and truncates
        Abilities::LIGHTMETAL => ((weight * 10.0 / 2.0).trunc() / 10.0).max(0.1),
        _ => weight,
    }
}

#[cfg(feature = "gen4")]
const BOOSTED_HEAL_MODIFIER: f32 = 2.0 / 3.0;
#[cfg(not(feature = "gen4"))]
const BOOSTED_HEAL_MODIFIER: f32 = 0.667;

#[cfg(feature = "gen4")]
fn modified_heal_fraction(_maxhp: i16, modifier: f32) -> f32 {
    modifier
}

#[cfg(not(feature = "gen4"))]
fn modified_heal_fraction(maxhp: i16, modifier: f32) -> f32 {
    let modifier = (modifier * 4096.0) as i32;
    let healed = (maxhp as i32 * modifier + 2047) / 4096;
    healed as f32 / maxhp as f32
}

fn raises_own_stats(choice: &Choice) -> bool {
    match &choice.boost {
        Some(boost) => {
            boost.target == MoveTarget::User
                && (boost.boosts.attack > 0
                    || boost.boosts.defense > 0
                    || boost.boosts.special_attack > 0
                    || boost.boosts.special_defense > 0
                    || boost.boosts.speed > 0)
        }
        None => false,
    }
}

fn has_positive_boost(side: &Side) -> bool {
    side.attack_boost > 0
        || side.defense_boost > 0
        || side.special_attack_boost > 0
        || side.special_defense_boost > 0
        || side.speed_boost > 0
}

fn substitute_blocks_status_move(attacking_side: &Side, defending_side: &Side) -> bool {
    defending_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SUBSTITUTE)
        && (cfg!(any(feature = "gen4", feature = "gen5"))
            || attacking_side.get_active_immutable().ability != Abilities::INFILTRATOR)
}

pub fn reacting_move_fails(choice: &Choice, defender_choice: &Choice) -> bool {
    match choice.move_id {
        Choices::SUCKERPUNCH | Choices::THUNDERCLAP => {
            !choice.first_move || defender_choice.category == MoveCategory::Status
        }
        Choices::UPPERHAND => !choice.first_move || defender_choice.priority <= 0,
        _ => false,
    }
}

pub fn focus_was_lost(defending_side: &Side) -> bool {
    matches!(
        defending_side.damage_dealt.move_category,
        MoveCategory::Physical | MoveCategory::Special
    ) && !defending_side.damage_dealt.hit_substitute
        && defending_side.damage_dealt.damage > 0
}

pub fn modify_choice(
    state: &State,
    attacker_choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    match attacker_choice.move_id {
        Choices::ROOST => {
            let attacker = attacking_side.get_active_immutable();
            if attacker.hp == attacker.maxhp || attacker.terastallized {
                attacker_choice.volatile_status = None
            }
        }
        Choices::CURSE
            if attacking_side
                .get_active_immutable()
                .has_type(&PokemonType::GHOST) =>
        {
            attacker_choice.target = MoveTarget::Opponent;
            attacker_choice.boost = None;
            #[cfg(feature = "gen4")]
            if defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                return;
            }
            attacker_choice.volatile_status = Some(VolatileStatus {
                target: MoveTarget::Opponent,
                volatile_status: PokemonVolatileStatus::CURSE,
            });
        }
        Choices::CURSE => {
            attacker_choice.target = MoveTarget::User;
            attacker_choice.volatile_status = None;
        }
        Choices::ALLURINGVOICE | Choices::BURNINGJEALOUSY
            if !attacker_choice.first_move
                && raises_own_stats(defender_choice)
                && has_positive_boost(defending_side) =>
        {
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 100.0,
                target: MoveTarget::Opponent,
                effect: if attacker_choice.move_id == Choices::ALLURINGVOICE {
                    Effect::VolatileStatus(PokemonVolatileStatus::CONFUSION)
                } else {
                    Effect::Status(PokemonStatus::BURN)
                },
            });
        }
        Choices::ELECTROSHOT => {
            if state.weather_is_active(&Weather::RAIN) {
                attacker_choice.flags.charge = false;
            }
        }
        #[cfg(not(feature = "champions"))]
        Choices::DIRECLAW => {
            // percentages are a hack and are incorrect in situations
            // where one or more status effects are not possible
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 16.67,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::POISON),
            });
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 20.00,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::PARALYZE),
            });
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 25.0,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::SLEEP),
            });
        }
        #[cfg(feature = "champions")]
        Choices::DIRECLAW => {
            // percentages are a hack and are incorrect in situations
            // where one or more status effects are not possible
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 10.00,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::POISON),
            });
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 11.125,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::PARALYZE),
            });
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 12.25,
                target: MoveTarget::Opponent,
                effect: Effect::Status(PokemonStatus::SLEEP),
            });
        }
        Choices::DOUBLESHOCK => {
            if !attacking_side
                .get_active_immutable()
                .has_type(&PokemonType::ELECTRIC)
            {
                attacker_choice.remove_all_effects();
            }
        }
        Choices::BURNUP => {
            if !attacking_side
                .get_active_immutable()
                .has_type(&PokemonType::FIRE)
            {
                attacker_choice.remove_all_effects();
            }
        }
        // Flail and Reversal are the same move with different types
        Choices::FLAIL | Choices::REVERSAL => {
            let attacker = attacking_side.get_active_immutable();
            let hp_ratio = attacker.hp as f32 / attacker.maxhp as f32;
            if hp_ratio >= 0.688 {
                attacker_choice.base_power = 20.0;
            } else if hp_ratio >= 0.354 {
                attacker_choice.base_power = 40.0;
            } else if hp_ratio >= 0.208 {
                attacker_choice.base_power = 80.0;
            } else if hp_ratio >= 0.104 {
                attacker_choice.base_power = 100.0;
            } else if hp_ratio >= 0.042 {
                attacker_choice.base_power = 150.0;
            } else {
                attacker_choice.base_power = 200.0;
            }
        }
        Choices::AURAWHEEL => {
            if attacking_side.get_active_immutable().id == PokemonName::MORPEKOHANGRY {
                attacker_choice.move_type = PokemonType::DARK;
            }
        }
        Choices::IVYCUDGEL => {
            let attacker = attacking_side.get_active_immutable();
            match attacker.item {
                Items::WELLSPRINGMASK => {
                    attacker_choice.move_type = PokemonType::WATER;
                }
                Items::HEARTHFLAMEMASK => {
                    attacker_choice.move_type = PokemonType::FIRE;
                }
                Items::CORNERSTONEMASK => {
                    attacker_choice.move_type = PokemonType::ROCK;
                }
                _ => {}
            }
        }
        Choices::RAGINGBULL => match attacking_side.get_active_immutable().id {
            PokemonName::TAUROSPALDEACOMBAT => {
                attacker_choice.move_type = PokemonType::FIGHTING;
            }
            PokemonName::TAUROSPALDEABLAZE => {
                attacker_choice.move_type = PokemonType::FIRE;
            }
            PokemonName::TAUROSPALDEAAQUA => {
                attacker_choice.move_type = PokemonType::WATER;
            }
            _ => {}
        },
        Choices::BOLTBEAK | Choices::FISHIOUSREND => {
            if attacker_choice.first_move {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::HARDPRESS => {
            let defender = defending_side.get_active_immutable();
            attacker_choice.base_power = 100.0 * (defender.hp as f32 / defender.maxhp as f32);
        }
        Choices::LASTRESPECTS => {
            // Technically not correct because of reviving moves but good enough
            let mut bp_boost = 1.0;
            bp_boost += 1.0 * attacking_side.num_fainted_pkmn() as f32;
            attacker_choice.base_power *= bp_boost
        }
        Choices::CLANGOROUSSOUL => {
            let attacker = attacking_side.get_active_immutable();
            if attacker.hp as i32 * 100 > attacker.maxhp as i32 * 33 {
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::User,
                    amount: -0.33,
                });
                attacker_choice.boost = Some(Boost {
                    target: MoveTarget::User,
                    boosts: StatBoosts {
                        attack: 1,
                        defense: 1,
                        special_attack: 1,
                        special_defense: 1,
                        speed: 1,
                        accuracy: 0,
                    },
                });
            } else {
                attacker_choice.remove_all_effects();
                attacker_choice.flags.sound = false;
            }
        }
        Choices::EXPANDINGFORCE => {
            if state.terrain.terrain_type == Terrain::PSYCHICTERRAIN {
                attacker_choice.base_power *= 1.5;
            }
        }
        Choices::FILLETAWAY => {
            let attacker = attacking_side.get_active_immutable();
            if attacker.hp > attacker.maxhp / 2 {
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::User,
                    amount: -0.5,
                });
                attacker_choice.boost = Some(Boost {
                    target: MoveTarget::User,
                    boosts: StatBoosts {
                        attack: 2,
                        defense: 0,
                        special_attack: 2,
                        special_defense: 0,
                        speed: 2,
                        accuracy: 0,
                    },
                });
            }
        }
        Choices::GROWTH => {
            // as of writing this, growth should fail in champions if mega-sol is active
            // not that the 2x boost fails to activate, it literally fails to do anything
            // a) that's probably a bug?
            // b) can only have this happen with some skill swap shenanigans
            // so I won't bother implementing
            if state.weather_is_active(&Weather::SUN) {
                attacker_choice.boost = Some(Boost {
                    target: MoveTarget::User,
                    boosts: StatBoosts {
                        attack: 2,
                        defense: 0,
                        special_attack: 2,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                    },
                });
            }
        }
        Choices::HEX => {
            if defending_side.get_active_immutable().status != PokemonStatus::NONE {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::HYDROSTEAM => {
            if state.weather_is_active(&Weather::SUN) {
                attacker_choice.base_power *= 3.0; // 1.5x for being in sun, 2x for cancelling out rain debuff
            }
        }
        Choices::JUDGMENT => {
            attacker_choice.move_type = attacking_side.get_active_immutable().types.0;
        }
        Choices::MULTIATTACK => {
            attacker_choice.move_type = attacking_side.get_active_immutable().types.0;
        }
        Choices::MISTYEXPLOSION => {
            if state.terrain.terrain_type == Terrain::MISTYTERRAIN {
                attacker_choice.base_power *= 1.5;
            }
        }
        #[cfg(feature = "gen4")]
        Choices::EXPLOSION | Choices::SELFDESTRUCT => {
            attacker_choice.base_power *= 2.0;
        }

        Choices::MORNINGSUN | Choices::MOONLIGHT | Choices::SYNTHESIS => {
            let attacker = attacking_side.get_active_immutable();
            let modifier = if attacker.ability == Abilities::MEGASOL {
                BOOSTED_HEAL_MODIFIER
            } else {
                match state.get_weather() {
                    Weather::SUN => BOOSTED_HEAL_MODIFIER,
                    Weather::NONE => 0.5,
                    _ => 0.25,
                }
            };
            attacker_choice.heal = Some(Heal {
                target: MoveTarget::User,
                amount: modified_heal_fraction(attacker.maxhp, modifier),
            });
        }
        Choices::NORETREAT => {
            if attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::NORETREAT)
            {
                attacker_choice.boost = None;
            }
        }
        Choices::POLTERGEIST => {
            if defending_side.get_active_immutable().item == Items::NONE {
                attacker_choice.base_power = 0.0;
            }
        }
        Choices::PSYBLADE => {
            if state.terrain.terrain_type == Terrain::ELECTRICTERRAIN {
                attacker_choice.base_power *= 1.5;
            }
        }
        Choices::PURSUIT => {
            if defender_choice.category == MoveCategory::Switch {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::REVELATIONDANCE => {
            if attacking_side.get_active_immutable().terastallized {
                attacker_choice.move_type = attacking_side.get_active_immutable().tera_type;
            } else {
                attacker_choice.move_type = attacking_side.get_active_immutable().types.0;
            }
        }
        Choices::RISINGVOLTAGE => {
            if state.terrain.terrain_type == Terrain::ELECTRICTERRAIN {
                attacker_choice.base_power *= 1.5;
            }
        }
        Choices::SHOREUP => {
            let modifier = if state.weather_is_active(&Weather::SAND) {
                BOOSTED_HEAL_MODIFIER
            } else {
                0.5
            };
            attacker_choice.heal = Some(Heal {
                target: MoveTarget::User,
                amount: modified_heal_fraction(
                    attacking_side.get_active_immutable().maxhp,
                    modifier,
                ),
            });
        }
        Choices::STEELBEAM | Choices::CHLOROBLAST => {
            let attacker = attacking_side.get_active_immutable();
            let maxhp = attacker.maxhp;
            attacker_choice.heal = (attacker.ability != Abilities::MAGICGUARD
                || suppresses_abilities(defending_side.get_active_immutable()))
            .then(|| Heal {
                target: MoveTarget::User,
                amount: -1.0 * ((maxhp + 1) / 2) as f32 / maxhp as f32,
            });
            if attacker_choice.move_id == Choices::STEELBEAM {
                attacker_choice.crash = Some((((maxhp + 1) / 2) as f32 + 0.25) / maxhp as f32);
            }
        }
        Choices::STEELROLLER => {
            if state.terrain.terrain_type == Terrain::NONE {
                attacker_choice.base_power = 0.0;
            }
        }
        Choices::PARTINGSHOT => {
            let target = defending_side.get_active_immutable();
            let limit = if target.ability == Abilities::CONTRARY {
                6
            } else {
                -6
            };
            let no_volatiles = VolatileStatusBitset::default();
            let boost_fails = |stat: PokemonBoostableStat, current_boost: i8| {
                current_boost == limit
                    || target.immune_to_stats_lowered_by_opponent(&stat, &no_volatiles)
            };
            if target.ability != Abilities::MIRRORARMOR
                && boost_fails(PokemonBoostableStat::Attack, defending_side.attack_boost)
                && boost_fails(
                    PokemonBoostableStat::SpecialAttack,
                    defending_side.special_attack_boost,
                )
            {
                attacker_choice.flags.pivot = false;
            }
        }
        Choices::STRENGTHSAP if substitute_blocks_status_move(attacking_side, defending_side) => {
            attacker_choice.remove_all_effects();
        }
        Choices::STRENGTHSAP => {
            attacker_choice.boost = Some(Boost {
                target: MoveTarget::Opponent,
                boosts: StatBoosts {
                    attack: -1,
                    defense: 0,
                    special_attack: 0,
                    special_defense: 0,
                    speed: 0,
                    accuracy: 0,
                },
            });
            if defending_side.attack_boost != -6 {
                let defender_attack =
                    defending_side.calculate_boosted_stat(PokemonBoostableStat::Attack);
                let attacker_maxhp = attacking_side.get_active_immutable().maxhp;

                if defending_side.get_active_immutable().ability == Abilities::LIQUIDOOZE {
                    attacker_choice.heal = Some(Heal {
                        target: MoveTarget::User,
                        amount: -1.0 * defender_attack as f32 / attacker_maxhp as f32,
                    });
                } else {
                    attacker_choice.heal = Some(Heal {
                        target: MoveTarget::User,
                        amount: defender_attack as f32 / attacker_maxhp as f32,
                    });
                }
            }
        }
        Choices::TERABLAST => {
            let active = attacking_side.get_active_immutable();
            if active.terastallized {
                attacker_choice.move_type = active.tera_type;
                if attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack)
                    > attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack)
                {
                    attacker_choice.category = MoveCategory::Physical;
                }
                if active.tera_type == PokemonType::STELLAR {
                    attacker_choice.add_or_create_secondaries(Secondary {
                        chance: 100.0,
                        target: MoveTarget::User,
                        effect: Effect::Boost(StatBoosts {
                            attack: -1,
                            defense: 0,
                            special_attack: -1,
                            special_defense: 0,
                            speed: 0,
                            accuracy: 0,
                        }),
                    })
                }
            }
        }
        Choices::PHOTONGEYSER => {
            if attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack)
                > attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack)
            {
                attacker_choice.category = MoveCategory::Physical;
            }
        }
        Choices::TERRAINPULSE => match state.terrain.terrain_type {
            Terrain::ELECTRICTERRAIN => {
                attacker_choice.move_type = PokemonType::ELECTRIC;
                attacker_choice.base_power *= 2.0;
            }
            Terrain::GRASSYTERRAIN => {
                attacker_choice.move_type = PokemonType::GRASS;
                attacker_choice.base_power *= 2.0;
            }
            Terrain::MISTYTERRAIN => {
                attacker_choice.move_type = PokemonType::FAIRY;
                attacker_choice.base_power *= 2.0;
            }
            Terrain::PSYCHICTERRAIN => {
                attacker_choice.move_type = PokemonType::PSYCHIC;
                attacker_choice.base_power *= 2.0;
            }
            Terrain::NONE => {}
        },
        Choices::TOXIC => {
            if attacking_side
                .get_active_immutable()
                .has_type(&PokemonType::POISON)
            {
                attacker_choice.accuracy = 100.0;
            }
        }
        Choices::WEATHERBALL => {
            if attacking_side.get_active_immutable().ability == Abilities::MEGASOL {
                attacker_choice.base_power = 100.0;
                attacker_choice.move_type = PokemonType::FIRE;
            } else {
                match state.get_weather() {
                    Weather::SUN | Weather::HARSHSUN => {
                        attacker_choice.base_power = 100.0;
                        attacker_choice.move_type = PokemonType::FIRE;
                    }
                    Weather::RAIN | Weather::HEAVYRAIN => {
                        attacker_choice.base_power = 100.0;
                        attacker_choice.move_type = PokemonType::WATER;
                    }
                    Weather::SAND => {
                        attacker_choice.base_power = 100.0;
                        attacker_choice.move_type = PokemonType::ROCK;
                    }
                    Weather::HAIL | Weather::SNOW => {
                        attacker_choice.base_power = 100.0;
                        attacker_choice.move_type = PokemonType::ICE;
                    }
                    Weather::NONE | Weather::DELTASTREAM => {}
                }
            }
        }
        Choices::SOLARBEAM | Choices::SOLARBLADE => {
            if state.weather_is_active(&Weather::SUN) || state.weather_is_active(&Weather::HARSHSUN)
            {
                attacker_choice.flags.charge = false;
            } else if state.get_weather() != Weather::NONE {
                attacker_choice.base_power /= 2.0;
            }
        }
        Choices::BLIZZARD => {
            if state.weather_is_active(&Weather::HAIL) || state.weather_is_active(&Weather::SNOW) {
                attacker_choice.accuracy = 100.0;
            }
        }
        Choices::HURRICANE | Choices::THUNDER => {
            if state.weather_is_active(&Weather::RAIN)
                || state.weather_is_active(&Weather::HEAVYRAIN)
            {
                attacker_choice.accuracy = 100.0;
            } else if state.weather_is_active(&Weather::SUN)
                || state.weather_is_active(&Weather::HARSHSUN)
            {
                attacker_choice.accuracy = 50.0;
            }
        }

        #[cfg(any(
            feature = "gen6",
            feature = "gen7",
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        ))]
        Choices::KNOCKOFF => {
            // Bonus damage still applies if substitute is hit
            let defender = defending_side.get_active_immutable();
            if !defender.item_is_permanent() && defender.item != Items::NONE {
                attacker_choice.base_power = (attacker_choice.base_power * 1.5).floor();
            }
        }

        #[cfg(not(feature = "gen4"))]
        Choices::BEATUP => {
            let (mut total, mut hits) = (0.0, 0.0);
            for pkmn in attacking_side.pokemon.into_iter() {
                if pkmn.hp <= 0
                    || (pkmn.status != PokemonStatus::NONE
                        && pkmn.id != attacking_side.get_active_immutable().id)
                {
                    continue;
                }
                let base_attack = ((pkmn.attack as f32 - 5.0) * 100.0 / pkmn.level as f32
                    - 31.0
                    - pkmn.evs.1 as f32 / 4.0)
                    / 2.0;
                total += 5.0 + (base_attack / 10.0).max(0.0).floor();
                hits += 1.0;
            }
            if hits > 0.0 {
                attacker_choice.base_power = total / hits;
            }
        }
        Choices::ACROBATICS => {
            if attacking_side.get_active_immutable().item == Items::NONE {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::FOCUSPUNCH => {
            if focus_was_lost(defending_side) {
                attacker_choice.remove_all_effects();
            }
        }
        Choices::ELECTROBALL => {
            let attacker_speed = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Speed);
            let defender_speed = defending_side.calculate_boosted_stat(PokemonBoostableStat::Speed);
            let speed_ratio = attacker_speed as f32 / defender_speed as f32;
            if speed_ratio >= 4.0 {
                attacker_choice.base_power = 150.0;
            } else if speed_ratio >= 3.0 {
                attacker_choice.base_power = 120.0;
            } else if speed_ratio >= 2.0 {
                attacker_choice.base_power = 80.0;
            } else if speed_ratio >= 1.0 {
                attacker_choice.base_power = 60.0;
            } else {
                attacker_choice.base_power = 40.0;
            }
        }
        Choices::GYROBALL => {
            let attacker_speed = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Speed);
            let defender_speed = defending_side.calculate_boosted_stat(PokemonBoostableStat::Speed);

            attacker_choice.base_power =
                ((25.0 * defender_speed as f32 / attacker_speed as f32) + 1.0).min(150.0);
        }
        Choices::AVALANCHE => {
            if !attacker_choice.first_move && defending_side.damage_dealt.damage > 0 {
                attacker_choice.base_power *= 2.0;
            }
        }

        #[cfg(feature = "gen4")]
        Choices::PAYBACK => {
            if !attacker_choice.first_move {
                attacker_choice.base_power *= 2.0;
            }
        }

        #[cfg(any(
            feature = "gen5",
            feature = "gen6",
            feature = "gen7",
            feature = "gen8",
            feature = "gen9",
            feature = "champions"
        ))]
        Choices::PAYBACK => {
            if !attacker_choice.first_move && defender_choice.category != MoveCategory::Switch {
                attacker_choice.base_power *= 2.0;
            }
        }

        Choices::FUSIONBOLT | Choices::FUSIONFLARE => {
            let other_fusion_move = if attacker_choice.move_id == Choices::FUSIONBOLT {
                Choices::FUSIONFLARE
            } else {
                Choices::FUSIONBOLT
            };
            if !attacker_choice.first_move
                && defender_choice.move_id == other_fusion_move
                && defending_side.damage_dealt.damage > 0
            {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::FACADE => {
            if attacking_side.get_active_immutable().status != PokemonStatus::NONE {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::STOREDPOWER | Choices::POWERTRIP => {
            let total_boosts = attacking_side.attack_boost.max(0)
                + attacking_side.defense_boost.max(0)
                + attacking_side.special_attack_boost.max(0)
                + attacking_side.special_defense_boost.max(0)
                + attacking_side.speed_boost.max(0)
                + attacking_side.accuracy_boost.max(0)
                + attacking_side.evasion_boost.max(0);
            if total_boosts > 0 {
                attacker_choice.base_power += 20.0 * total_boosts as f32;
            }
        }
        Choices::BARBBARRAGE => {
            let defending_pkmn_status = defending_side.get_active_immutable().status;
            if defending_pkmn_status == PokemonStatus::POISON
                || defending_pkmn_status == PokemonStatus::TOXIC
            {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::SHELLSIDEARM => {
            let physical = attacking_side.calculate_boosted_stat(PokemonBoostableStat::Attack)
                as f32
                / defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense) as f32;
            let special = attacking_side.calculate_boosted_stat(PokemonBoostableStat::SpecialAttack)
                as f32
                / defending_side.calculate_boosted_stat(PokemonBoostableStat::SpecialDefense)
                    as f32;
            if physical > special {
                attacker_choice.category = MoveCategory::Physical;
                attacker_choice.flags.contact = true;
            }
        }
        Choices::FREEZEDRY => {
            if defending_side
                .get_active_immutable()
                .has_type(&PokemonType::WATER)
            {
                attacker_choice.base_power *= 4.0; // 2x for being super effective, 2x for nullifying water resistance
            }
        }
        Choices::ERUPTION | Choices::WATERSPOUT | Choices::DRAGONENERGY => {
            let attacker = attacking_side.get_active_immutable();
            let hp_ratio = attacker.hp as f32 / attacker.maxhp as f32;
            attacker_choice.base_power = (attacker_choice.base_power * hp_ratio).floor().max(1.0);
        }
        Choices::SUCKERPUNCH | Choices::THUNDERCLAP | Choices::UPPERHAND => {
            if reacting_move_fails(attacker_choice, defender_choice) {
                attacker_choice.remove_all_effects();
            }
        }
        Choices::COLLISIONCOURSE | Choices::ELECTRODRIFT => {
            if move_type_effectiveness(attacker_choice, defending_side) > 1.0 {
                attacker_choice.base_power *= 5461.0 / 4096.0;
            }
        }
        Choices::GRASSKNOT | Choices::LOWKICK => {
            let attacker = attacking_side.get_active_immutable();
            let defender = defending_side.get_active_immutable();
            let defender_weight = weight_kg(
                defender,
                ignores_target_ability(attacker, attacker_choice, &defender.ability),
            );
            if defender_weight < 10.0 {
                attacker_choice.base_power = 20.0;
            } else if defender_weight < 25.0 {
                attacker_choice.base_power = 40.0;
            } else if defender_weight < 50.0 {
                attacker_choice.base_power = 60.0;
            } else if defender_weight < 100.0 {
                attacker_choice.base_power = 80.0;
            } else if defender_weight < 200.0 {
                attacker_choice.base_power = 100.0;
            } else {
                attacker_choice.base_power = 120.0;
            }
        }
        Choices::HEATCRASH | Choices::HEAVYSLAM => {
            let attacker = attacking_side.get_active_immutable();
            let defender = defending_side.get_active_immutable();
            let defender_weight = weight_kg(
                defender,
                ignores_target_ability(attacker, attacker_choice, &defender.ability),
            );
            let weight_ratio = defender_weight / weight_kg(attacker, false);
            if weight_ratio > 0.5 {
                attacker_choice.base_power = 40.0;
            } else if weight_ratio > 0.3335 {
                attacker_choice.base_power = 60.0;
            } else if weight_ratio >= 0.2501 {
                attacker_choice.base_power = 80.0;
            } else if weight_ratio >= 0.2001 {
                attacker_choice.base_power = 100.0;
            } else {
                attacker_choice.base_power = 120.0;
            }
        }
        _ => {}
    }
}

pub fn user_can_finish_move(user_side: &Side, target_side: &Side) -> bool {
    user_side.get_active_immutable().hp > 0
        || (target_side.get_active_immutable().hp <= 0
            && target_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::DESTINYBOND))
}

pub fn choice_after_damage_hit(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
    hit_sub: bool,
) {
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
    if choice.move_id == Choices::GLAIVERUSH
        && attacking_side.get_active_immutable().hp > 0
        && !attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::GLAIVERUSH)
    {
        attacking_side
            .volatile_statuses
            .insert(PokemonVolatileStatus::GLAIVERUSH);
        instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: *attacking_side_ref,
                    volatile_status: PokemonVolatileStatus::GLAIVERUSH,
                },
            ));
    }
    let attacker_active = attacking_side.get_active();
    if choice.flags.recharge {
        let instruction = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: attacking_side_ref.clone(),
            volatile_status: PokemonVolatileStatus::MUSTRECHARGE,
        });
        instructions.instruction_list.push(instruction);
        attacking_side
            .volatile_statuses
            .insert(PokemonVolatileStatus::MUSTRECHARGE);

    // Recharging and truant are mutually exclusive, with recharge taking priority
    } else if attacker_active.ability == Abilities::TRUANT {
        let instruction = Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
            side_ref: attacking_side_ref.clone(),
            volatile_status: PokemonVolatileStatus::TRUANT,
        });
        instructions.instruction_list.push(instruction);
        attacking_side
            .volatile_statuses
            .insert(PokemonVolatileStatus::TRUANT);
    }
    match choice.move_id {
        Choices::FINALGAMBIT => {
            let attacker_active = attacking_side.get_active();
            instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_amount: attacker_active.hp,
                }));
            attacker_active.hp = 0;
        }
        Choices::DOUBLESHOCK if !attacking_side.get_active_immutable().terastallized => {
            let attacker_active = attacking_side.get_active_immutable();
            let instruction = if attacker_active.types.0 == PokemonType::ELECTRIC {
                Some(Instruction::ChangeType(ChangeType {
                    side_ref: *attacking_side_ref,
                    new_types: (PokemonType::TYPELESS, attacker_active.types.1),
                    old_types: attacker_active.types,
                }))
            } else if attacker_active.types.1 == PokemonType::ELECTRIC {
                Some(Instruction::ChangeType(ChangeType {
                    side_ref: *attacking_side_ref,
                    new_types: (attacker_active.types.0, PokemonType::TYPELESS),
                    old_types: attacker_active.types,
                }))
            } else {
                None
            };
            if let Some(typechange_instruction) = instruction {
                if !attacking_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::TYPECHANGE)
                {
                    instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: attacking_side_ref.clone(),
                                volatile_status: PokemonVolatileStatus::TYPECHANGE,
                            },
                        ));
                    attacking_side
                        .volatile_statuses
                        .insert(PokemonVolatileStatus::TYPECHANGE);
                }
                state.apply_one_instruction(&typechange_instruction);
                instructions.instruction_list.push(typechange_instruction);
            }
        }
        Choices::BURNUP if !attacking_side.get_active_immutable().terastallized => {
            let attacker_active = attacking_side.get_active_immutable();
            let instruction = if attacker_active.types.0 == PokemonType::FIRE {
                Some(Instruction::ChangeType(ChangeType {
                    side_ref: *attacking_side_ref,
                    new_types: (PokemonType::TYPELESS, attacker_active.types.1),
                    old_types: attacker_active.types,
                }))
            } else if attacker_active.types.1 == PokemonType::FIRE {
                Some(Instruction::ChangeType(ChangeType {
                    side_ref: *attacking_side_ref,
                    new_types: (attacker_active.types.0, PokemonType::TYPELESS),
                    old_types: attacker_active.types,
                }))
            } else {
                None
            };
            if let Some(typechange_instruction) = instruction {
                if !attacking_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::TYPECHANGE)
                {
                    instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: attacking_side_ref.clone(),
                                volatile_status: PokemonVolatileStatus::TYPECHANGE,
                            },
                        ));
                    attacking_side
                        .volatile_statuses
                        .insert(PokemonVolatileStatus::TYPECHANGE);
                }
                state.apply_one_instruction(&typechange_instruction);
                instructions.instruction_list.push(typechange_instruction);
            }
        }
        Choices::BRICKBREAK | Choices::PSYCHICFANGS | Choices::RAGINGBULL => {
            if defending_side.side_conditions.reflect > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            side_condition: PokemonSideCondition::Reflect,
                            amount: -1 * defending_side.side_conditions.reflect,
                        },
                    ));
                defending_side.side_conditions.reflect = 0;
            }
            if defending_side.side_conditions.light_screen > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            side_condition: PokemonSideCondition::LightScreen,
                            amount: -1 * defending_side.side_conditions.light_screen,
                        },
                    ));
                defending_side.side_conditions.light_screen = 0;
            }
            if defending_side.side_conditions.aurora_veil > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            side_condition: PokemonSideCondition::AuroraVeil,
                            amount: -1 * defending_side.side_conditions.aurora_veil,
                        },
                    ));
                defending_side.side_conditions.aurora_veil = 0;
            }
        }
        Choices::KNOCKOFF => {
            let defender_is_locked = defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::LOCKEDMOVE);
            let defender_active = defending_side.get_active();
            let attacker_active = attacking_side.get_active_immutable();
            if attacker_active.hp > 0
                && target_item_can_be_removed(attacker_active, defender_active, choice)
                && defender_active.item != Items::NONE
                && !hit_sub
            {
                let instruction = Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: attacking_side_ref.get_other_side(),
                    current_item: defender_active.item,
                    new_item: Items::NONE,
                });
                instructions.instruction_list.push(instruction);
                let released_choice_lock =
                    is_choice_item(defender_active.item) && !defender_is_locked;
                defender_active.item = Items::NONE;
                if released_choice_lock {
                    state.re_enable_disabled_moves(
                        &attacking_side_ref.get_other_side(),
                        &mut instructions.instruction_list,
                    );
                }
            }
        }
        Choices::BUGBITE | Choices::PLUCK => {
            let defender_active = defending_side.get_active();
            let berry = defender_active.item;
            if attacking_side.get_active_immutable().hp > 0
                && is_berry(berry)
                && target_item_can_be_removed(
                    attacking_side.get_active_immutable(),
                    defender_active,
                    choice,
                )
                && !hit_sub
            {
                instructions.instruction_list.push(Instruction::ChangeItem(
                    ChangeItemInstruction {
                        side_ref: attacking_side_ref.get_other_side(),
                        current_item: berry,
                        new_item: Items::NONE,
                    },
                ));
                defender_active.item = Items::NONE;
                eat_stolen_berry(berry, attacking_side_ref, attacking_side, instructions);
            }
        }
        Choices::THIEF => {
            let defender_is_locked = defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::LOCKEDMOVE);
            let attacker_active = attacking_side.get_active();
            let defender_active = defending_side.get_active();
            if target_item_can_be_removed(attacker_active, defender_active, choice)
                && defender_active.item != Items::NONE
                && attacker_active.item == Items::NONE
                && !hit_sub
            {
                let defender_item = defender_active.item;

                let instruction = Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: attacking_side_ref.get_other_side(),
                    current_item: defender_item,
                    new_item: Items::NONE,
                });
                instructions.instruction_list.push(instruction);
                defender_active.item = Items::NONE;

                let instruction = Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: *attacking_side_ref,
                    current_item: Items::NONE,
                    new_item: defender_item,
                });
                instructions.instruction_list.push(instruction);
                attacker_active.item = defender_item;
                if is_choice_item(defender_item) && !defender_is_locked {
                    state.re_enable_disabled_moves(
                        &attacking_side_ref.get_other_side(),
                        &mut instructions.instruction_list,
                    );
                }
            }
        }
        Choices::ICESPINNER if user_can_finish_move(attacking_side, defending_side) => {
            if state.terrain.terrain_type != Terrain::NONE && state.terrain.turns_remaining > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::NONE,
                        new_terrain_turns_remaining: 0,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::NONE;
                state.terrain.turns_remaining = 0;
            }
        }
        _ => {}
    }
}

#[cfg(any(feature = "gen4", feature = "gen5", feature = "gen6"))]
fn destinybond_before_move(
    attacking_side: &mut Side,
    attacking_side_ref: &SideReference,
    choice: &Choice,
    instructions: &mut StateInstructions,
) {
    // gens 2-6 destinybond is only removed if you are not using destinybond
    // destinybond is preserved, even if used twice in a row
    if choice.move_id != Choices::DESTINYBOND
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::DESTINYBOND)
    {
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *attacking_side_ref,
                    volatile_status: PokemonVolatileStatus::DESTINYBOND,
                },
            ));
        attacking_side
            .volatile_statuses
            .remove(&PokemonVolatileStatus::DESTINYBOND);
    }
}

#[cfg(any(
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
fn destinybond_before_move(
    attacking_side: &mut Side,
    attacking_side_ref: &SideReference,
    choice: &mut Choice,
    instructions: &mut StateInstructions,
) {
    // gens 7+ destinybond cannot be used if destinybond is active
    if attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::DESTINYBOND)
    {
        instructions
            .instruction_list
            .push(Instruction::RemoveVolatileStatus(
                RemoveVolatileStatusInstruction {
                    side_ref: *attacking_side_ref,
                    volatile_status: PokemonVolatileStatus::DESTINYBOND,
                },
            ));
        attacking_side
            .volatile_statuses
            .remove(&PokemonVolatileStatus::DESTINYBOND);
        if choice.move_id == Choices::DESTINYBOND {
            choice.remove_all_effects();
        }
    }
}

pub fn choice_before_status_checks(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let attacking_side = state.get_side(attacking_side_ref);
    if matches!(choice.move_id, Choices::FAKEOUT | Choices::FIRSTIMPRESSION)
        && matches!(attacking_side.last_used_move, LastUsedMove::Move(_))
    {
        choice.remove_all_effects();
    }

    if attacking_side.get_active_immutable().status == PokemonStatus::FREEZE
        && CHOICE_THAWS_USER.contains(&choice.move_id)
        && !attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::FLINCH)
    {
        add_remove_status_instructions(
            instructions,
            attacking_side.active_index,
            *attacking_side_ref,
            attacking_side,
        );
    }
}

pub fn choice_before_move(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);

    destinybond_before_move(attacking_side, attacking_side_ref, choice, instructions);

    #[cfg(not(any(feature = "gen4", feature = "gen5")))]
    if matches!(
        choice.move_id,
        Choices::HYPERSPACEFURY | Choices::HYPERSPACEHOLE | Choices::FEINT
    ) {
        for volatile_status in [
            PokemonVolatileStatus::PROTECT,
            PokemonVolatileStatus::SPIKYSHIELD,
            PokemonVolatileStatus::BANEFULBUNKER,
            PokemonVolatileStatus::BURNINGBULWARK,
            PokemonVolatileStatus::SILKTRAP,
        ] {
            if defending_side
                .volatile_statuses
                .remove_with_check(&volatile_status)
            {
                instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: attacking_side_ref.get_other_side(),
                            volatile_status,
                        },
                    ));
            }
        }
    }

    let attacker = attacking_side.get_active();
    let defender = defending_side.get_active_immutable();

    match choice.move_id {
        Choices::FUTURESIGHT => {
            choice.remove_all_effects();
            if attacking_side.future_sight.0 == 0 {
                instructions
                    .instruction_list
                    .push(Instruction::SetFutureSight(SetFutureSightInstruction {
                        side_ref: *attacking_side_ref,
                        pokemon_index: attacking_side.active_index,
                        previous_pokemon_index: attacking_side.future_sight.1,
                    }));
                attacking_side.future_sight = (3, attacking_side.active_index);
            }
        }
        Choices::EXPLOSION | Choices::SELFDESTRUCT | Choices::MISTYEXPLOSION
            if defender.ability != Abilities::DAMP =>
        {
            let damage_amount = attacker.hp;
            instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_amount,
                }));
            attacker.hp = 0;
        }
        Choices::MINDBLOWN if defender.ability != Abilities::DAMP => {
            let damage_amount =
                if attacker.ability == Abilities::MAGICGUARD && !suppresses_abilities(defender) {
                    0
                } else {
                    cmp::min((attacker.maxhp + 1) / 2, attacker.hp)
                };
            instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_amount,
                }));
            attacker.hp -= damage_amount;
        }
        Choices::METEORBEAM | Choices::ELECTROSHOT if choice.flags.charge => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::SpecialAttack,
                &1,
                attacking_side_ref,
                attacking_side_ref,
                instructions,
            );
        }
        _ => {}
    }
    let attacking_side = state.get_side(attacking_side_ref);
    let attacker = attacking_side.get_active();
    if choice.flags.charge
        && attacker.item == Items::POWERHERB
        && choice.move_id != Choices::SKYDROP
    {
        let instruction = Instruction::ChangeItem(ChangeItemInstruction {
            side_ref: *attacking_side_ref,
            current_item: Items::POWERHERB,
            new_item: Items::NONE,
        });
        attacker.item = Items::NONE;
        choice.flags.charge = false;
        instructions.instruction_list.push(instruction);
    }
}

pub fn choice_hazard_clear(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
    match choice.move_id {
        Choices::COURTCHANGE => {
            let mut instruction_list = vec![];
            let courtchange_swaps = [
                PokemonSideCondition::Stealthrock,
                PokemonSideCondition::Spikes,
                PokemonSideCondition::ToxicSpikes,
                PokemonSideCondition::StickyWeb,
                PokemonSideCondition::Reflect,
                PokemonSideCondition::LightScreen,
                PokemonSideCondition::AuroraVeil,
                PokemonSideCondition::Tailwind,
            ];

            for side in [SideReference::SideOne, SideReference::SideTwo] {
                for side_condition in courtchange_swaps {
                    let side_condition_num = state
                        .get_side_immutable(&side)
                        .get_side_condition(side_condition);
                    if side_condition_num > 0 {
                        instruction_list.push(Instruction::ChangeSideCondition(
                            ChangeSideConditionInstruction {
                                side_ref: side,
                                side_condition: side_condition,
                                amount: -1 * side_condition_num,
                            },
                        ));
                        instruction_list.push(Instruction::ChangeSideCondition(
                            ChangeSideConditionInstruction {
                                side_ref: side.get_other_side(),
                                side_condition: side_condition,
                                amount: side_condition_num,
                            },
                        ));
                    }
                }
            }
            state.apply_instructions(&instruction_list);
            for i in instruction_list {
                instructions.instruction_list.push(i)
            }
        }
        Choices::DEFOG
            if defending_side.get_active_immutable().ability != Abilities::GOODASGOLD
                || attacking_side.get_active_immutable().ability == Abilities::NEUTRALIZINGGAS =>
        {
            let user_side_ref = if defending_side.get_active_immutable().ability
                == Abilities::MAGICBOUNCE
                && attacking_side.get_active_immutable().ability != Abilities::NEUTRALIZINGGAS
            {
                attacking_side_ref.get_other_side()
            } else {
                *attacking_side_ref
            };
            let (attacking_side, defending_side) = state.get_both_sides(&user_side_ref);
            let behind_substitute = defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE);
            let infiltrates = behind_substitute
                && attacking_side.get_active_immutable().ability == Abilities::INFILTRATOR;
            if infiltrates {
                defending_side
                    .volatile_statuses
                    .remove(&PokemonVolatileStatus::SUBSTITUTE);
            }
            if !behind_substitute || infiltrates {
                apply_boost_from_opponent(
                    state,
                    &PokemonBoostableStat::Evasion,
                    &-1,
                    &user_side_ref.get_other_side(),
                    false,
                    instructions,
                );
            }
            if infiltrates {
                state
                    .get_side(&user_side_ref.get_other_side())
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::SUBSTITUTE);
            }
            if state.terrain.terrain_type != Terrain::NONE {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::NONE,
                        new_terrain_turns_remaining: 0,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::NONE;
                state.terrain.turns_remaining = 0;
            }
            let side_condition_clears = [
                PokemonSideCondition::Stealthrock,
                PokemonSideCondition::Spikes,
                PokemonSideCondition::ToxicSpikes,
                PokemonSideCondition::StickyWeb,
                PokemonSideCondition::Reflect,
                PokemonSideCondition::LightScreen,
                PokemonSideCondition::AuroraVeil,
            ];

            for side in [SideReference::SideOne, SideReference::SideTwo] {
                for side_condition in side_condition_clears {
                    let side_condition_num = state
                        .get_side_immutable(&side)
                        .get_side_condition(side_condition);
                    let is_own_screen = side == user_side_ref
                        && matches!(
                            side_condition,
                            PokemonSideCondition::Reflect
                                | PokemonSideCondition::LightScreen
                                | PokemonSideCondition::AuroraVeil
                        );
                    if side_condition_num > 0 && !is_own_screen {
                        let i = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                            side_ref: side,
                            side_condition: side_condition,
                            amount: -1 * side_condition_num,
                        });
                        state.apply_one_instruction(&i);
                        instructions.instruction_list.push(i)
                    }
                }
            }
        }
        Choices::TIDYUP => {
            let side_condition_clears = [
                PokemonSideCondition::Stealthrock,
                PokemonSideCondition::Spikes,
                PokemonSideCondition::ToxicSpikes,
                PokemonSideCondition::StickyWeb,
            ];

            for side in [SideReference::SideOne, SideReference::SideTwo] {
                for side_condition in side_condition_clears {
                    let side_condition_num = state
                        .get_side_immutable(&side)
                        .get_side_condition(side_condition);
                    if side_condition_num > 0 {
                        let i = Instruction::ChangeSideCondition(ChangeSideConditionInstruction {
                            side_ref: side,
                            side_condition: side_condition,
                            amount: -1 * side_condition_num,
                        });
                        state.apply_one_instruction(&i);
                        instructions.instruction_list.push(i)
                    }
                }
            }
            if state
                .side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSubstituteHealth(
                        ChangeSubsituteHealthInstruction {
                            side_ref: SideReference::SideOne,
                            health_change: -1 * state.side_one.substitute_health,
                        },
                    ));
                instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: SideReference::SideOne,
                            volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                        },
                    ));
                state.side_one.substitute_health = 0;
                state
                    .side_one
                    .volatile_statuses
                    .remove(&PokemonVolatileStatus::SUBSTITUTE);
            }
            if state
                .side_two
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSubstituteHealth(
                        ChangeSubsituteHealthInstruction {
                            side_ref: SideReference::SideTwo,
                            health_change: -1 * state.side_two.substitute_health,
                        },
                    ));
                instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: SideReference::SideTwo,
                            volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                        },
                    ));
                state.side_two.substitute_health = 0;
                state
                    .side_two
                    .volatile_statuses
                    .remove(&PokemonVolatileStatus::SUBSTITUTE);
            }
        }
        Choices::RAPIDSPIN | Choices::MORTALSPIN
            if cfg!(feature = "gen4") || user_can_finish_move(attacking_side, defending_side) =>
        {
            for volatile_status in [
                PokemonVolatileStatus::LEECHSEED,
                PokemonVolatileStatus::PARTIALLYTRAPPED,
            ] {
                if !attacking_side
                    .volatile_statuses
                    .remove_with_check(&volatile_status)
                {
                    continue;
                }
                instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: *attacking_side_ref,
                            volatile_status,
                        },
                    ));
                let duration = attacking_side.volatile_status_durations.partiallytrapped;
                if volatile_status == PokemonVolatileStatus::PARTIALLYTRAPPED && duration != 0 {
                    attacking_side.volatile_status_durations.partiallytrapped = 0;
                    instructions
                        .instruction_list
                        .push(Instruction::ChangeVolatileStatusDuration(
                            ChangeVolatileStatusDurationInstruction {
                                side_ref: *attacking_side_ref,
                                volatile_status,
                                amount: -1 * duration,
                            },
                        ));
                }
            }
            if attacking_side.side_conditions.stealth_rock > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: *attacking_side_ref,
                            side_condition: PokemonSideCondition::Stealthrock,
                            amount: -1 * attacking_side.side_conditions.stealth_rock,
                        },
                    ));
                attacking_side.side_conditions.stealth_rock = 0;
            }
            if attacking_side.side_conditions.spikes > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: *attacking_side_ref,
                            side_condition: PokemonSideCondition::Spikes,
                            amount: -1 * attacking_side.side_conditions.spikes,
                        },
                    ));
                attacking_side.side_conditions.spikes = 0;
            }
            if attacking_side.side_conditions.toxic_spikes > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: *attacking_side_ref,
                            side_condition: PokemonSideCondition::ToxicSpikes,
                            amount: -1 * attacking_side.side_conditions.toxic_spikes,
                        },
                    ));
                attacking_side.side_conditions.toxic_spikes = 0;
            }
            if attacking_side.side_conditions.sticky_web > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: *attacking_side_ref,
                            side_condition: PokemonSideCondition::StickyWeb,
                            amount: -1 * attacking_side.side_conditions.sticky_web,
                        },
                    ));
                attacking_side.side_conditions.sticky_web = 0;
            }
        }
        _ => {}
    }
}

pub fn disguise_was_broken(
    pokemon: &Pokemon,
    side_ref: &SideReference,
    instructions: &StateInstructions,
) -> bool {
    matches!(
        pokemon.id,
        PokemonName::MIMIKYUBUSTED | PokemonName::EISCUENOICE
    ) && instructions
        .instruction_list
        .iter()
        .rev()
        .take_while(|i| !matches!(i, Instruction::Switch(s) if s.side_ref == *side_ref))
        .any(|i| matches!(i, Instruction::FormeChange(f) if f.side_ref == *side_ref))
}

fn return_damage(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    damage: i16,
    instructions: &mut StateInstructions,
) {
    let target_side_ref = attacking_side_ref.get_other_side();
    let (attacking_side, target_side) = state.get_both_sides(attacking_side_ref);
    if damage > 0
        && target_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::SUBSTITUTE)
        && attacking_side.get_active_immutable().ability != Abilities::INFILTRATOR
    {
        let damage_amount = cmp::min(damage, target_side.substitute_health);
        target_side.substitute_health -= damage_amount;
        instructions
            .instruction_list
            .push(Instruction::DamageSubstitute(DamageInstruction {
                side_ref: target_side_ref,
                damage_amount,
            }));
        if target_side.substitute_health == 0 {
            target_side
                .volatile_statuses
                .remove(&PokemonVolatileStatus::SUBSTITUTE);
            instructions
                .instruction_list
                .push(Instruction::RemoveVolatileStatus(
                    RemoveVolatileStatusInstruction {
                        side_ref: target_side_ref,
                        volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                    },
                ));
        }
        return;
    }
    let is_enduring = target_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::ENDURE);
    let target = target_side.get_active();
    if disguise_was_broken(target, &target_side_ref, instructions) {
        return;
    }
    let mut damage_amount = cmp::min(damage, target.hp);
    if damage_amount <= 0 {
        return;
    }
    if damage_amount == target.hp {
        let at_full_hp = target.hp == target.maxhp;
        if is_enduring
            || (at_full_hp
                && survives_lethal_hit_with_sturdy(
                    attacking_side.get_active_immutable(),
                    choice,
                    target,
                ))
        {
            damage_amount -= 1;
        } else if at_full_hp && target.item == Items::FOCUSSASH {
            damage_amount -= 1;
            target.item = Items::NONE;
            instructions
                .instruction_list
                .push(Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: target_side_ref,
                    current_item: Items::FOCUSSASH,
                    new_item: Items::NONE,
                }));
        }
    }
    target.hp -= damage_amount;
    instructions
        .instruction_list
        .push(Instruction::Damage(DamageInstruction {
            side_ref: target_side_ref,
            damage_amount,
        }));
    let had_rocky_helmet = target.item == Items::ROCKYHELMET;
    ability_after_damage_hit(
        state,
        choice,
        attacking_side_ref,
        damage_amount,
        instructions,
    );
    if had_rocky_helmet {
        rocky_helmet_after_damage_hit(
            state,
            attacking_side_ref,
            choice,
            damage_amount,
            instructions,
        );
    }
    steal_items_after_move(state, choice, attacking_side_ref, instructions);
}

fn soak(state: &mut State, side_ref: SideReference, instructions: &mut StateInstructions) {
    let side = state.get_side(&side_ref);
    let target = side.get_active();
    let new_types = (PokemonType::WATER, PokemonType::TYPELESS);
    if target.hp == 0 || target.terastallized || target.types == new_types {
        return;
    }
    instructions
        .instruction_list
        .push(Instruction::ChangeType(ChangeType {
            side_ref,
            new_types,
            old_types: target.types,
        }));
    target.types = new_types;
    if !side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TYPECHANGE)
    {
        side.volatile_statuses
            .insert(PokemonVolatileStatus::TYPECHANGE);
        instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref,
                    volatile_status: PokemonVolatileStatus::TYPECHANGE,
                },
            ));
    }
}

pub fn choice_special_effect(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
    match choice.move_id {
        Choices::TAILWIND
            if attacking_side.side_conditions.tailwind == 0
                && attacking_side.get_active_immutable().ability == Abilities::WINDRIDER =>
        {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Attack,
                &1,
                attacking_side_ref,
                attacking_side_ref,
                instructions,
            );
        }
        Choices::BELLYDRUM => {
            let boost_amount = 6 - attacking_side.attack_boost;
            let attacker = attacking_side.get_active();
            if boost_amount > 0 && attacker.hp > attacker.maxhp / 2 {
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *attacking_side_ref,
                        damage_amount: attacker.maxhp / 2,
                    }));
                instructions
                    .instruction_list
                    .push(Instruction::Boost(BoostInstruction {
                        side_ref: *attacking_side_ref,
                        stat: PokemonBoostableStat::Attack,
                        amount: boost_amount,
                    }));
                attacker.hp -= attacker.maxhp / 2;
                attacking_side.attack_boost = 6;
            }
        }
        Choices::COUNTER => {
            if defending_side.damage_dealt.move_category == MoveCategory::Physical
                && !defending_side
                    .get_active_immutable()
                    .has_type(&PokemonType::GHOST)
            {
                let damage = defending_side.damage_dealt.damage * 2;
                return_damage(state, choice, attacking_side_ref, damage, instructions);
            }
        }
        Choices::MIRRORCOAT => {
            if defending_side.damage_dealt.move_category == MoveCategory::Special
                && !defending_side
                    .get_active_immutable()
                    .has_type(&PokemonType::DARK)
            {
                let damage = defending_side.damage_dealt.damage * 2;
                return_damage(state, choice, attacking_side_ref, damage, instructions);
            }
        }
        Choices::METALBURST | Choices::COMEUPPANCE => {
            if defending_side.damage_dealt.move_category != MoveCategory::Status
                && !defending_side.damage_dealt.hit_substitute
                && !choice.first_move
            {
                let damage = (defending_side.damage_dealt.damage * 3) / 2;
                return_damage(state, choice, attacking_side_ref, damage, instructions);
            }
        }
        Choices::WISH => {
            if attacking_side.wish.0 == 0 {
                let previous_wish_amount = attacking_side.wish.1;
                instructions.instruction_list.push(Instruction::ChangeWish(
                    ChangeWishInstruction {
                        side_ref: *attacking_side_ref,
                        wish_amount_change: attacking_side.get_active_immutable().maxhp / 2
                            - previous_wish_amount,
                    },
                ));
                attacking_side.wish = (2, attacking_side.get_active_immutable().maxhp / 2);
            }
        }
        Choices::REFRESH => {
            let active_index = attacking_side.active_index;
            let active_pkmn = attacking_side.get_active();
            if active_pkmn.status != PokemonStatus::NONE {
                add_remove_status_instructions(
                    instructions,
                    active_index,
                    *attacking_side_ref,
                    attacking_side,
                );
            }
        }
        Choices::HEALBELL | Choices::AROMATHERAPY => {
            for pkmn_index in pokemon_index_iter() {
                if attacking_side.pokemon[pkmn_index].status != PokemonStatus::NONE {
                    add_remove_status_instructions(
                        instructions,
                        pkmn_index,
                        *attacking_side_ref,
                        attacking_side,
                    );
                }
            }
        }
        Choices::HAZE => {
            state.reset_boosts(&SideReference::SideOne, &mut instructions.instruction_list);
            state.reset_boosts(&SideReference::SideTwo, &mut instructions.instruction_list);
        }
        Choices::CURSE
            if choice.volatile_status.is_some()
                && defending_side.get_active_immutable().hp > 0
                && !defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::CURSE) =>
        {
            let attacker = attacking_side.get_active();
            let damage_amount = cmp::min(attacker.maxhp / 2, attacker.hp);
            attacker.hp -= damage_amount;
            let fainted = attacker.hp == 0;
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
        Choices::TAKEHEART => {
            if attacking_side.get_active_immutable().status != PokemonStatus::NONE {
                let active_index = attacking_side.active_index;
                add_remove_status_instructions(
                    instructions,
                    active_index,
                    *attacking_side_ref,
                    attacking_side,
                );
            }
        }
        Choices::REST => {
            let terrain_prevents_sleep = state.terrain_is_active(&Terrain::ELECTRICTERRAIN)
                || state.terrain_is_active(&Terrain::MISTYTERRAIN);
            let sun_active = state.weather_is_active(&Weather::SUN);
            let attacking_side = state.get_side(attacking_side_ref);
            let active_index = attacking_side.active_index;
            let active_pkmn = attacking_side.get_active();
            let ability_prevents_sleep = match active_pkmn.ability {
                Abilities::INSOMNIA
                | Abilities::VITALSPIRIT
                | Abilities::SWEETVEIL
                | Abilities::COMATOSE
                | Abilities::PURIFYINGSALT => true,
                Abilities::LEAFGUARD => sun_active,
                Abilities::SHIELDSDOWN => active_pkmn.id == PokemonName::MINIORMETEOR,
                _ => false,
            };
            if active_pkmn.status != PokemonStatus::SLEEP
                && active_pkmn.hp < active_pkmn.maxhp
                && !ability_prevents_sleep
                && !(terrain_prevents_sleep && active_pkmn.is_grounded())
            {
                let heal_amount = active_pkmn.maxhp - active_pkmn.hp;
                instructions
                    .instruction_list
                    .push(Instruction::ChangeStatus(ChangeStatusInstruction {
                        side_ref: *attacking_side_ref,
                        pokemon_index: active_index,
                        old_status: active_pkmn.status,
                        new_status: PokemonStatus::SLEEP,
                    }));
                instructions
                    .instruction_list
                    .push(Instruction::SetRestTurns(SetSleepTurnsInstruction {
                        side_ref: *attacking_side_ref,
                        pokemon_index: active_index,
                        new_turns: 3,
                        previous_turns: active_pkmn.rest_turns,
                    }));
                instructions
                    .instruction_list
                    .push(Instruction::Heal(HealInstruction {
                        side_ref: *attacking_side_ref,
                        heal_amount,
                    }));
                active_pkmn.hp = active_pkmn.maxhp;
                active_pkmn.status = PokemonStatus::SLEEP;
                active_pkmn.rest_turns = 3;
            }
        }
        Choices::TRICKROOM => {
            let new_turns_remaining;
            if state.trick_room.active {
                new_turns_remaining = 0;
            } else {
                new_turns_remaining = 5;
            }
            instructions
                .instruction_list
                .push(Instruction::ToggleTrickRoom(ToggleTrickRoomInstruction {
                    currently_active: state.trick_room.active,
                    new_trickroom_turns_remaining: new_turns_remaining,
                    previous_trickroom_turns_remaining: state.trick_room.turns_remaining,
                }));
            state.trick_room.active = !state.trick_room.active;
            state.trick_room.turns_remaining = new_turns_remaining;
        }
        Choices::PAINSPLIT => {
            if !substitute_blocks_status_move(attacking_side, defending_side) {
                let attacker = attacking_side.get_active();
                let defender = defending_side.get_active();
                let average_hp = cmp::max((attacker.hp + defender.hp) / 2, 1);
                for (pokemon, side_ref) in [
                    (attacker, *attacking_side_ref),
                    (defender, attacking_side_ref.get_other_side()),
                ] {
                    let new_hp = cmp::min(average_hp, pokemon.maxhp);
                    instructions
                        .instruction_list
                        .push(Instruction::Damage(DamageInstruction {
                            side_ref,
                            damage_amount: pokemon.hp - new_hp,
                        }));
                    pokemon.hp = new_hp;
                }
            }
        }
        Choices::SUBSTITUTE | Choices::SHEDTAIL => {
            if attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                return;
            }
            let cannot_shed_tail =
                choice.move_id == Choices::SHEDTAIL && attacking_side.visible_alive_pkmn() <= 1;
            let sub_current_health = attacking_side.substitute_health;
            let active_pkmn = attacking_side.get_active();
            let sub_target_health = active_pkmn.maxhp / 4;
            let pkmn_health_reduction = if choice.move_id == Choices::SHEDTAIL {
                (active_pkmn.maxhp + 1) / 2
            } else {
                sub_target_health
            };
            if active_pkmn.hp > pkmn_health_reduction && !cannot_shed_tail {
                if choice.move_id == Choices::SHEDTAIL {
                    choice.flags.pivot = true;
                }

                let damage_instruction = Instruction::Damage(DamageInstruction {
                    side_ref: attacking_side_ref.clone(),
                    damage_amount: pkmn_health_reduction,
                });
                let set_sub_health_instruction =
                    Instruction::ChangeSubstituteHealth(ChangeSubsituteHealthInstruction {
                        side_ref: attacking_side_ref.clone(),
                        health_change: sub_target_health - sub_current_health,
                    });
                let apply_vs_instruction =
                    Instruction::ApplyVolatileStatus(ApplyVolatileStatusInstruction {
                        side_ref: attacking_side_ref.clone(),
                        volatile_status: PokemonVolatileStatus::SUBSTITUTE,
                    });
                active_pkmn.hp -= pkmn_health_reduction;
                attacking_side.substitute_health = sub_target_health;
                attacking_side
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::SUBSTITUTE);
                instructions.instruction_list.push(damage_instruction);
                instructions
                    .instruction_list
                    .push(set_sub_health_instruction);
                instructions.instruction_list.push(apply_vs_instruction);
                if attacking_side
                    .volatile_statuses
                    .remove_with_check(&PokemonVolatileStatus::PARTIALLYTRAPPED)
                {
                    instructions
                        .instruction_list
                        .push(Instruction::RemoveVolatileStatus(
                            RemoveVolatileStatusInstruction {
                                side_ref: *attacking_side_ref,
                                volatile_status: PokemonVolatileStatus::PARTIALLYTRAPPED,
                            },
                        ));
                    let duration = attacking_side.volatile_status_durations.partiallytrapped;
                    if duration != 0 {
                        attacking_side.volatile_status_durations.partiallytrapped = 0;
                        instructions.instruction_list.push(
                            Instruction::ChangeVolatileStatusDuration(
                                ChangeVolatileStatusDurationInstruction {
                                    side_ref: *attacking_side_ref,
                                    volatile_status: PokemonVolatileStatus::PARTIALLYTRAPPED,
                                    amount: -1 * duration,
                                },
                            ),
                        );
                    }
                }
            }
        }
        Choices::PERISHSONG => {
            for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
                let side = state.get_side(&side_ref);
                let pkmn = side.get_active();
                if pkmn.hp != 0
                    && pkmn.ability != Abilities::SOUNDPROOF
                    && !(side
                        .volatile_statuses
                        .contains(&PokemonVolatileStatus::PERISH4)
                        || side
                            .volatile_statuses
                            .contains(&PokemonVolatileStatus::PERISH3)
                        || side
                            .volatile_statuses
                            .contains(&PokemonVolatileStatus::PERISH2)
                        || side
                            .volatile_statuses
                            .contains(&PokemonVolatileStatus::PERISH1))
                {
                    instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: side_ref,
                                volatile_status: PokemonVolatileStatus::PERISH4,
                            },
                        ));
                    side.volatile_statuses
                        .insert(PokemonVolatileStatus::PERISH4);
                }
            }
        }
        Choices::SKILLSWAP => skill_swap(state, attacking_side_ref, instructions),
        Choices::SOAK => {
            let target_side_ref = match choice.target {
                MoveTarget::User => *attacking_side_ref,
                MoveTarget::Opponent => {
                    if substitute_blocks_status_move(attacking_side, defending_side) {
                        return;
                    }
                    attacking_side_ref.get_other_side()
                }
            };
            soak(state, target_side_ref, instructions);
        }
        Choices::TRICK | Choices::SWITCHEROO => {
            let defender_has_sub = substitute_blocks_status_move(attacking_side, defending_side);
            let attacker = attacking_side.get_active();
            let defender = defending_side.get_active();
            let attacker_item = attacker.item;
            let defender_item = defender.item;
            if (attacker_item == defender_item && !is_choice_item(attacker_item))
                || !target_item_can_be_removed(attacker, defender, choice)
                || defender_has_sub
            {
                return;
            }
            let change_attacker_item_instruction = Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: *attacking_side_ref,
                current_item: attacker_item,
                new_item: defender_item,
            });
            let change_defender_item_instruction = Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: attacking_side_ref.get_other_side(),
                current_item: defender_item,
                new_item: attacker_item,
            });
            attacker.item = defender_item;
            defender.item = attacker_item;
            instructions
                .instruction_list
                .push(change_attacker_item_instruction);
            instructions
                .instruction_list
                .push(change_defender_item_instruction);
            let attacker_is_locked = attacking_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::LOCKEDMOVE);
            let defender_is_locked = defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::LOCKEDMOVE);
            if is_choice_item(attacker_item) && !attacker_is_locked {
                state.re_enable_disabled_moves(
                    attacking_side_ref,
                    &mut instructions.instruction_list,
                );
            }
            if is_choice_item(defender_item) && !defender_is_locked {
                state.re_enable_disabled_moves(
                    &attacking_side_ref.get_other_side(),
                    &mut instructions.instruction_list,
                );
            }
        }
        Choices::SUNNYDAY => {
            if state.weather.weather_type != Weather::SUN
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::SUN,
                        new_weather_turns_remaining: 5,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::SUN;
                state.weather.turns_remaining = 5;
            }
        }
        Choices::RAINDANCE => {
            if state.weather.weather_type != Weather::RAIN
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::RAIN,
                        new_weather_turns_remaining: 5,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::RAIN;
                state.weather.turns_remaining = 5;
            }
        }
        Choices::SANDSTORM => {
            if state.weather.weather_type != Weather::SAND
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::SAND,
                        new_weather_turns_remaining: 5,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::SAND;
                state.weather.turns_remaining = 5;
            }
        }
        Choices::HAIL => {
            if state.weather.weather_type != Weather::HAIL
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::HAIL,
                        new_weather_turns_remaining: 5,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::HAIL;
                state.weather.turns_remaining = 5;
                restore_ice_face(state, instructions);
            }
        }
        Choices::SNOWSCAPE | Choices::CHILLYRECEPTION => {
            if state.weather.weather_type != Weather::SNOW
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::SNOW,
                        new_weather_turns_remaining: 5,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::SNOW;
                state.weather.turns_remaining = 5;
                restore_ice_face(state, instructions);
            }
        }
        Choices::ELECTRICTERRAIN => {
            if state.terrain.terrain_type != Terrain::ELECTRICTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::ELECTRICTERRAIN,
                        new_terrain_turns_remaining: 5,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
                state.terrain.turns_remaining = 5;
            }
        }
        Choices::GRASSYTERRAIN => {
            if state.terrain.terrain_type != Terrain::GRASSYTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::GRASSYTERRAIN,
                        new_terrain_turns_remaining: 5,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
                state.terrain.turns_remaining = 5;
            }
        }
        Choices::PSYCHICTERRAIN => {
            if state.terrain.terrain_type != Terrain::PSYCHICTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::PSYCHICTERRAIN,
                        new_terrain_turns_remaining: 5,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
                state.terrain.turns_remaining = 5;
            }
        }
        Choices::MISTYTERRAIN => {
            if state.terrain.terrain_type != Terrain::MISTYTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::MISTYTERRAIN,
                        new_terrain_turns_remaining: 5,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::MISTYTERRAIN;
                state.terrain.turns_remaining = 5;
            }
        }
        _ => {}
    }
}

pub fn charge_choice_to_volatile(choice: &Choices) -> PokemonVolatileStatus {
    match choice {
        Choices::BOUNCE => PokemonVolatileStatus::BOUNCE,
        Choices::DIG => PokemonVolatileStatus::DIG,
        Choices::DIVE => PokemonVolatileStatus::DIVE,
        Choices::FLY => PokemonVolatileStatus::FLY,
        Choices::FREEZESHOCK => PokemonVolatileStatus::FREEZESHOCK,
        Choices::GEOMANCY => PokemonVolatileStatus::GEOMANCY,
        Choices::ICEBURN => PokemonVolatileStatus::ICEBURN,
        Choices::METEORBEAM => PokemonVolatileStatus::METEORBEAM,
        Choices::ELECTROSHOT => PokemonVolatileStatus::ELECTROSHOT,
        Choices::PHANTOMFORCE => PokemonVolatileStatus::PHANTOMFORCE,
        Choices::RAZORWIND => PokemonVolatileStatus::RAZORWIND,
        Choices::SHADOWFORCE => PokemonVolatileStatus::SHADOWFORCE,
        Choices::SKULLBASH => PokemonVolatileStatus::SKULLBASH,
        Choices::SKYATTACK => PokemonVolatileStatus::SKYATTACK,
        Choices::SKYDROP => PokemonVolatileStatus::SKYDROP,
        Choices::SOLARBEAM => PokemonVolatileStatus::SOLARBEAM,
        Choices::SOLARBLADE => PokemonVolatileStatus::SOLARBLADE,
        _ => {
            panic!("Invalid choice for charge: {:?}", choice)
        }
    }
}
