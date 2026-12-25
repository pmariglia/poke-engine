use super::abilities::{
    ability_on_switch_in, disguise_takes_hit, ignores_target_ability, Abilities, CANNOT_SKILL_SWAP,
};
use super::damage_calc::type_effectiveness_modifier;
use super::generate_instructions::{add_remove_status_instructions, apply_boost_instruction};
use super::items::{
    eat_held_berry, fling_base_power, get_choice_move_disable_instructions, is_berry,
    terrain_turns, weather_turns, Items, BIG_ROOT_MULTIPLIER,
};
use super::state::{PokemonVolatileStatus, Terrain, Weather};
use super::transform::transform_into;
use crate::choices::{
    Boost, Choice, Choices, Effect, Heal, MoveCategory, MoveTarget, Secondary, StatBoosts,
    VolatileStatus,
};
use crate::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeAbilityInstruction,
    ChangeItemInstruction, ChangeSideConditionInstruction, ChangeStatusInstruction,
    ChangeSubsituteHealthInstruction, ChangeTerrain, ChangeType, ChangeWeather,
    ChangeWishInstruction, DamageInstruction, EnableMoveInstruction, HealInstruction, Instruction,
    RemoveVolatileStatusInstruction, SetFutureSightInstruction, SetSleepTurnsInstruction,
    StateInstructions, ToggleTrickRoomInstruction,
};
use crate::pokemon::PokemonName;
use crate::state::{
    pokemon_index_iter, LastUsedMove, Pokemon, PokemonBoostableStat, PokemonMoveIndex, PokemonSideCondition,
    PokemonStatus, PokemonType, Side, SideReference, State,
};
use std::cmp;

fn is_choice_item(item: Items) -> bool {
    matches!(
        item,
        Items::CHOICEBAND | Items::CHOICESPECS | Items::CHOICESCARF
    )
}

/// A Pokémon locked by its Choice item is free once the item has left it for one that is not a Choice item
/// (Showdown drops the lock then): the moves the lock disabled come back. The engine keeps no other record of
/// the lock than the disabled moves, so with Disable on the side, where a move may be disabled for that
/// instead, nothing is re-enabled.
fn release_choice_lock(
    side: &mut Side,
    side_ref: SideReference,
    lost: Items,
    instructions: &mut StateInstructions,
) {
    let active = side.get_active();
    if !is_choice_item(lost)
        || is_choice_item(active.item)
        || side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::DISABLE)
    {
        return;
    }
    let active = side.get_active();
    for (move_index, m) in [
        (PokemonMoveIndex::M0, &mut active.moves.m0),
        (PokemonMoveIndex::M1, &mut active.moves.m1),
        (PokemonMoveIndex::M2, &mut active.moves.m2),
        (PokemonMoveIndex::M3, &mut active.moves.m3),
    ] {
        if m.disabled {
            m.disabled = false;
            instructions
                .instruction_list
                .push(Instruction::EnableMove(EnableMoveInstruction {
                    side_ref,
                    move_index,
                }));
        }
    }
}

const CHOICE_THAWS_USER: [Choices; 10] = [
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
    if ignore_ability {
        return pkmn.weight_kg;
    }
    match pkmn.ability {
        Abilities::HEAVYMETAL => pkmn.weight_kg * 2.0,
        // PS works in hectograms and truncates
        Abilities::LIGHTMETAL => ((pkmn.weight_kg * 10.0 / 2.0).trunc() / 10.0).max(0.1),
        _ => pkmn.weight_kg,
    }
}

pub fn modify_choice(
    state: &State,
    attacker_choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    match attacker_choice.move_id {
        _ if attacker_choice.move_id.is_ohko() => {
            let attacker = attacking_side.get_active_immutable();
            let defender = defending_side.get_active_immutable();
            let sheer_cold_immune = cfg!(not(any(
                feature = "gen4",
                feature = "gen5",
                feature = "gen6"
            ))) && attacker_choice.move_id == Choices::SHEERCOLD;
            if defender.level > attacker.level
                || (sheer_cold_immune && defender.has_type(&PokemonType::ICE))
                || (defender.ability == Abilities::STURDY
                    && !ignores_target_ability(attacker, attacker_choice, &defender.ability))
            {
                attacker_choice.remove_all_effects();
                return;
            }
            let base_accuracy = if sheer_cold_immune && !attacker.has_type(&PokemonType::ICE) {
                20.0
            } else {
                30.0
            };
            attacker_choice.accuracy = base_accuracy + (attacker.level - defender.level) as f32;
        }
        Choices::PARTINGSHOT => {
            // Parting Shot switches its user out only if it lowers a stat; as a sound move it goes
            // through a Substitute
            let defender = defending_side.get_active_immutable();
            let mut volatiles = defending_side.volatile_statuses.clone();
            volatiles.remove(&PokemonVolatileStatus::SUBSTITUTE);
            let lowers = |stat: PokemonBoostableStat, stage: i8| {
                stage > -6 && !defender.immune_to_stats_lowered_by_opponent(&stat, &volatiles)
            };
            if !lowers(PokemonBoostableStat::Attack, defending_side.attack_boost)
                && !lowers(
                    PokemonBoostableStat::SpecialAttack,
                    defending_side.special_attack_boost,
                )
            {
                attacker_choice.flags.pivot = false;
            }
        }
        Choices::CURSE => {
            // a Ghost type's Curse costs half its HP and curses the target instead of boosting
            if attacking_side
                .get_active_immutable()
                .has_type(&PokemonType::GHOST)
            {
                if defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::CURSE)
                {
                    attacker_choice.remove_all_effects();
                    return;
                }
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = None;
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::User,
                    amount: -0.5,
                });
                attacker_choice.volatile_status = Some(VolatileStatus {
                    target: MoveTarget::Opponent,
                    volatile_status: PokemonVolatileStatus::CURSE,
                });
            }
        }
        Choices::ROOST => {
            let attacker = attacking_side.get_active_immutable();
            if attacker.hp == attacker.maxhp {
                attacker_choice.volatile_status = None
            }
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
        Choices::RAGINGBULL => {
            // this gives the correct result even though it's not the "correct" way to implement it
            // reflect is only removed if the move hits, but I don't have a way to check that
            // doubling the power ensures the same damage calculation
            if defending_side.side_conditions.reflect > 0
                || defending_side.side_conditions.aurora_veil > 0
            {
                attacker_choice.base_power *= 2.0;
            }
            match attacking_side.get_active_immutable().id {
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
            }
        }
        Choices::BOLTBEAK | Choices::FISHIOUSREND => {
            if attacker_choice.first_move {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::CRUSHGRIP | Choices::WRINGOUT => {
            let defender = defending_side.get_active_immutable();
            attacker_choice.base_power = (120.0 * defender.hp as f32 / defender.maxhp as f32)
                .floor()
                .max(1.0);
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
            if attacker.hp > attacker.maxhp / 3 {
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
                        evasion: 0,
                    },
                });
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
                        evasion: 0,
                    },
                });
            }
        }
        Choices::FAKEOUT | Choices::FIRSTIMPRESSION => match attacking_side.last_used_move {
            LastUsedMove::Move(_) => attacker_choice.remove_all_effects(),
            _ => {}
        },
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
                        evasion: 0,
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
            if attacking_side.get_active_immutable().ability == Abilities::MEGASOL {
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::User,
                    amount: 0.667,
                })
            } else {
                match state.weather.weather_type {
                    Weather::SUN => {
                        attacker_choice.heal = Some(Heal {
                            target: MoveTarget::User,
                            amount: 0.667,
                        })
                    }
                    Weather::NONE => {}
                    _ => {
                        attacker_choice.heal = Some(Heal {
                            target: MoveTarget::User,
                            amount: 0.25,
                        })
                    }
                }
            }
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
        Choices::STUFFCHEEKS => {
            if is_berry(attacking_side.get_active_immutable().item) {
                attacker_choice.boost = Some(Boost {
                    target: MoveTarget::User,
                    boosts: StatBoosts {
                        attack: 0,
                        defense: 2,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                });
            } else {
                attacker_choice.remove_all_effects();
            }
        }
        Choices::RISINGVOLTAGE => {
            if state.terrain.terrain_type == Terrain::ELECTRICTERRAIN
                && defending_side.get_active_immutable().is_grounded()
            {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::SHOREUP => {
            if state.weather_is_active(&Weather::SAND) {
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::User,
                    amount: 0.667,
                });
            }
        }
        Choices::STEELROLLER => {
            if state.terrain.terrain_type == Terrain::NONE {
                attacker_choice.base_power = 0.0;
            }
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
                    evasion: 0,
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
                    let mut heal_amount = defender_attack as f32 / attacker_maxhp as f32;
                    if attacking_side.get_active_immutable().item == Items::BIGROOT {
                        heal_amount *= BIG_ROOT_MULTIPLIER;
                    }
                    attacker_choice.heal = Some(Heal {
                        target: MoveTarget::User,
                        amount: heal_amount,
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
                            evasion: 0,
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
        // Showdown's formula on boosted stats without items or abilities; a tie is a coin flip
        // there and Special here
        Choices::SHELLSIDEARM => {
            let level = attacking_side.get_active_immutable().level as i32;
            let base = (2 * level / 5 + 2) * 90;
            let score = |attack: PokemonBoostableStat, defense: PokemonBoostableStat| {
                base * attacking_side.calculate_boosted_stat(attack) as i32
                    / defending_side.calculate_boosted_stat(defense).max(1) as i32
                    / 50
            };
            if score(PokemonBoostableStat::Attack, PokemonBoostableStat::Defense)
                > score(
                    PokemonBoostableStat::SpecialAttack,
                    PokemonBoostableStat::SpecialDefense,
                )
            {
                attacker_choice.category = MoveCategory::Physical;
                attacker_choice.flags.contact = true;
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
                attacker_choice.set_always_hits();
            }
        }
        Choices::WEATHERBALL => {
            if attacking_side.get_active_immutable().ability == Abilities::MEGASOL {
                attacker_choice.base_power = 100.0;
                attacker_choice.move_type = PokemonType::FIRE;
            } else {
                match state.weather.weather_type {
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
            // Mega Sol plays its own moves as if in harsh sunlight
            if state.weather_is_active(&Weather::SUN)
                || state.weather_is_active(&Weather::HARSHSUN)
                || attacking_side.get_active_immutable().ability == Abilities::MEGASOL
            {
                attacker_choice.flags.charge = false;
            } else if !state.weather_is_active(&Weather::SUN)
                && state.weather.weather_type != Weather::NONE
            {
                attacker_choice.base_power /= 2.0;
            }
        }
        Choices::BLIZZARD => {
            if state.weather_is_active(&Weather::HAIL) || state.weather_is_active(&Weather::SNOW) {
                attacker_choice.set_always_hits();
            }
        }
        Choices::HURRICANE | Choices::THUNDER => {
            if state.weather_is_active(&Weather::RAIN)
                || state.weather_is_active(&Weather::HEAVYRAIN)
            {
                attacker_choice.set_always_hits();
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
                attacker_choice.base_power *= 1.5;
            }
        }

        Choices::RAGEFIST => {
            attacker_choice.base_power =
                50.0 + 50.0 * attacking_side.volatile_status_durations.times_attacked as f32;
        }
        // a Gem is used up before the damage is calculated
        Choices::ACROBATICS => {
            if attacking_side.get_active_immutable().item == Items::NONE || attacker_choice.uses_gem
            {
                attacker_choice.base_power *= 2.0;
            }
        }
        Choices::FOCUSPUNCH => {
            if (defending_side.damage_dealt.move_category == MoveCategory::Physical
                || defending_side.damage_dealt.move_category == MoveCategory::Special)
                && !defending_side.damage_dealt.hit_substitute
                && defending_side.damage_dealt.damage > 0
            {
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
            attacker_choice.base_power *= hp_ratio;
        }
        Choices::SUCKERPUNCH | Choices::THUNDERCLAP => {
            if !attacker_choice.first_move || defender_choice.category == MoveCategory::Status {
                attacker_choice.base_power = 0.0;
            }
        }
        Choices::UPPERHAND => {
            if !(attacker_choice.first_move && defender_choice.priority > 0) {
                attacker_choice.remove_all_effects()
            }
        }
        Choices::COLLISIONCOURSE | Choices::ELECTRODRIFT => {
            let defender_active = defending_side.get_active_immutable();
            if type_effectiveness_modifier(&attacker_choice.move_type, &defender_active) > 1.0 {
                attacker_choice.base_power *= 1.3;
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

pub fn choice_after_damage_hit(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
    hit_sub: bool,
) {
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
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
        Choices::FELLSTINGER if defending_side.get_active_immutable().hp == 0 => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Attack,
                &3,
                attacking_side_ref,
                attacking_side_ref,
                instructions,
            );
        }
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
        Choices::DOUBLESHOCK => {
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
        Choices::BURNUP => {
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
        Choices::RAGINGBULL => {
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
            let defender_active = defending_side.get_active();
            if defender_active.item_can_be_removed()
                && defender_active.item != Items::NONE
                && !hit_sub
            {
                let instruction = Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: attacking_side_ref.get_other_side(),
                    item_change: Items::NONE as i16 - defender_active.item as i16,
                });
                instructions.instruction_list.push(instruction);
                let lost = defender_active.item;
                defender_active.item = Items::NONE;
                release_choice_lock(
                    defending_side,
                    attacking_side_ref.get_other_side(),
                    lost,
                    instructions,
                );
            }
        }
        Choices::THIEF | Choices::COVET => {
            let attacker_active = attacking_side.get_active();
            let defender_active = defending_side.get_active();
            if defender_active.item_can_be_removed()
                && defender_active.item != Items::NONE
                && attacker_active.item == Items::NONE
                && !hit_sub
            {
                let defender_item = defender_active.item;

                let instruction = Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: attacking_side_ref.get_other_side(),
                    item_change: Items::NONE as i16 - defender_item as i16,
                });
                instructions.instruction_list.push(instruction);
                defender_active.item = Items::NONE;

                let instruction = Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: *attacking_side_ref,
                    item_change: defender_item as i16 - Items::NONE as i16,
                });
                instructions.instruction_list.push(instruction);
                attacker_active.item = defender_item;
            }
        }
        Choices::SPARKLINGARIA
            if defending_side.get_active_immutable().status == PokemonStatus::BURN && !hit_sub =>
        {
            add_remove_status_instructions(
                instructions,
                defending_side.active_index,
                attacking_side_ref.get_other_side(),
                defending_side,
            );
        }
        Choices::CLEARSMOG => {
            state.reset_boosts(
                &attacking_side_ref.get_other_side(),
                &mut instructions.instruction_list,
            );
        }
        Choices::ICESPINNER => {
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

/// The HP a move costs its user once it is used, whether or not it then hits: Explosion and its
/// like faint the user, Mind Blown takes half its HP. Not paid when the user cannot move.
pub fn choice_hp_cost_on_use(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let disguised = disguise_takes_hit(state, choice, attacking_side_ref);
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
    let attacker = attacking_side.get_active();
    let defender = defending_side.get_active_immutable();
    match choice.move_id {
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
        // the cost is paid even when the move misses
        Choices::MINDBLOWN if defender.ability != Abilities::DAMP => {
            let damage_amount = cmp::min((attacker.maxhp + 1) / 2, attacker.hp);
            instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_amount,
                }));
            attacker.hp -= damage_amount;
        }
        // no cost when Disguise takes the hit, as the move then dealt no damage; a miss into
        // Disguise, which should cost, is not told apart
        Choices::STEELBEAM if !disguised => {
            let damage_amount = cmp::min((attacker.maxhp + 1) / 2, attacker.hp);
            instructions
                .instruction_list
                .push(Instruction::Damage(DamageInstruction {
                    side_ref: *attacking_side_ref,
                    damage_amount,
                }));
            attacker.hp -= damage_amount;
        }
        _ => {}
    }
}

pub fn choice_before_move(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let attacking_side = state.get_side(attacking_side_ref);

    destinybond_before_move(attacking_side, attacking_side_ref, choice, instructions);

    if attacking_side.get_active_immutable().status == PokemonStatus::FREEZE
        && CHOICE_THAWS_USER.contains(&choice.move_id)
    {
        add_remove_status_instructions(
            instructions,
            attacking_side.active_index,
            *attacking_side_ref,
            attacking_side,
        );
    }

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
            item_change: Items::NONE as i16 - Items::POWERHERB as i16,
        });
        attacker.item = Items::NONE;
        choice.flags.charge = false;
        instructions.instruction_list.push(instruction);
    }
    if let Some(choice_volatile_status) = &choice.volatile_status {
        if choice_volatile_status.volatile_status == PokemonVolatileStatus::LOCKEDMOVE
            && choice_volatile_status.target == MoveTarget::User
        {
            let ins =
                get_choice_move_disable_instructions(attacker, attacking_side_ref, &choice.move_id);
            for i in ins {
                state.apply_one_instruction(&i);
                instructions.instruction_list.push(i);
            }
        }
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
            if defending_side.get_active_immutable().ability != Abilities::GOODASGOLD =>
        {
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
        Choices::RAPIDSPIN | Choices::MORTALSPIN => {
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
            // the spin also frees its user
            for volatile_status in [
                PokemonVolatileStatus::LEECHSEED,
                PokemonVolatileStatus::PARTIALLYTRAPPED,
            ] {
                if attacking_side.volatile_statuses.contains(&volatile_status) {
                    attacking_side.volatile_statuses.remove(&volatile_status);
                    instructions
                        .instruction_list
                        .push(Instruction::RemoveVolatileStatus(
                            RemoveVolatileStatusInstruction {
                                side_ref: *attacking_side_ref,
                                volatile_status,
                            },
                        ));
                }
            }
        }
        _ => {}
    }
}

/// The damage Counter, Mirror Coat, Metal Burst and Comeuppance return, from what the opponent
/// dealt this turn: 0 when they fail. They then hit like any fixed-damage move, so Life Orb, an Air
/// Balloon or a Focus Sash play their part.
pub fn counter_damage(choice: &Choice, defending_side: &Side) -> Option<i16> {
    let dealt = &defending_side.damage_dealt;
    let damage = match choice.move_id {
        Choices::COUNTER if dealt.move_category == MoveCategory::Physical => dealt.damage * 2,
        Choices::MIRRORCOAT if dealt.move_category == MoveCategory::Special => dealt.damage * 2,
        Choices::METALBURST | Choices::COMEUPPANCE
            if dealt.move_category != MoveCategory::Status
                && !dealt.hit_substitute
                && !choice.first_move =>
        {
            (dealt.damage * 3) / 2
        }
        Choices::COUNTER | Choices::MIRRORCOAT | Choices::METALBURST | Choices::COMEUPPANCE => 0,
        _ => return None,
    };
    Some(cmp::min(damage, defending_side.get_active_immutable().hp))
}

/// Each Pokemon's new ability then starts, the target's first: an Intimidate it is given lowers
/// the user's Attack
fn skill_swap(
    state: &mut State,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
    let user = attacking_side.get_active();
    let target = defending_side.get_active();
    if user.hp == 0
        || target.hp == 0
        || CANNOT_SKILL_SWAP.contains(&user.ability)
        || CANNOT_SKILL_SWAP.contains(&target.ability)
    {
        return;
    }
    let (user_ability, target_ability) = (user.ability, target.ability);
    instructions
        .instruction_list
        .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
            side_ref: *attacking_side_ref,
            ability_change: target_ability as i16 - user_ability as i16,
        }));
    user.ability = target_ability;
    instructions
        .instruction_list
        .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
            side_ref: attacking_side_ref.get_other_side(),
            ability_change: user_ability as i16 - target_ability as i16,
        }));
    target.ability = user_ability;
    ability_on_switch_in(state, &attacking_side_ref.get_other_side(), instructions);
    ability_on_switch_in(state, attacking_side_ref, instructions);
}

pub fn choice_special_effect(
    state: &mut State,
    choice: &mut Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(attacking_side_ref);
    match choice.move_id {
        Choices::STUFFCHEEKS if is_berry(attacking_side.get_active_immutable().item) => {
            eat_held_berry(state, attacking_side_ref, instructions);
        }
        Choices::FLING => {
            let attacker = attacking_side.get_active();
            let base_power = fling_base_power(attacker.item);
            if base_power == 0.0 || attacker.ability == Abilities::KLUTZ {
                choice.remove_all_effects();
                return;
            }
            choice.base_power = base_power;
            // a flung Sitrus Berry is eaten by the target; other Berries and a flung White or
            // Mental Herb are not modelled, only the damage
            if attacker.item == Items::SITRUSBERRY {
                choice.heal = Some(Heal {
                    target: MoveTarget::Opponent,
                    amount: 0.25,
                });
            }
            let effect = match attacker.item {
                Items::FLAMEORB => Some(Effect::Status(PokemonStatus::BURN)),
                Items::LIGHTBALL => Some(Effect::Status(PokemonStatus::PARALYZE)),
                Items::POISONBARB => Some(Effect::Status(PokemonStatus::POISON)),
                Items::TOXICORB => Some(Effect::Status(PokemonStatus::TOXIC)),
                Items::KINGSROCK => Some(Effect::VolatileStatus(PokemonVolatileStatus::FLINCH)),
                _ => None,
            };
            if let Some(effect) = effect {
                choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect,
                });
            }
            instructions
                .instruction_list
                .push(Instruction::ChangeItem(ChangeItemInstruction {
                    side_ref: *attacking_side_ref,
                    item_change: Items::NONE as i16 - attacker.item as i16,
                }));
            attacker.item = Items::NONE;
        }
        Choices::SOAK => {
            let defender = defending_side.get_active();
            let water = (PokemonType::WATER, PokemonType::TYPELESS);
            if defender.types != water {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeType(ChangeType {
                        side_ref: attacking_side_ref.get_other_side(),
                        new_types: water,
                        old_types: defender.types,
                    }));
                defender.types = water;
            }
        }
        Choices::TOPSYTURVY => {
            let target_side_ref = attacking_side_ref.get_other_side();
            for (boost, stat) in [
                (
                    &mut defending_side.attack_boost,
                    PokemonBoostableStat::Attack,
                ),
                (
                    &mut defending_side.defense_boost,
                    PokemonBoostableStat::Defense,
                ),
                (
                    &mut defending_side.special_attack_boost,
                    PokemonBoostableStat::SpecialAttack,
                ),
                (
                    &mut defending_side.special_defense_boost,
                    PokemonBoostableStat::SpecialDefense,
                ),
                (&mut defending_side.speed_boost, PokemonBoostableStat::Speed),
                (
                    &mut defending_side.accuracy_boost,
                    PokemonBoostableStat::Accuracy,
                ),
                (
                    &mut defending_side.evasion_boost,
                    PokemonBoostableStat::Evasion,
                ),
            ] {
                if *boost != 0 {
                    instructions
                        .instruction_list
                        .push(Instruction::Boost(BoostInstruction {
                            side_ref: target_side_ref,
                            stat,
                            amount: -2 * *boost,
                        }));
                    *boost = -*boost;
                }
            }
        }
        Choices::BELLYDRUM => {
            let boost_amount = 6 - attacking_side.attack_boost;
            let attacker = attacking_side.get_active();
            if attacker.hp > attacker.maxhp / 2 {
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
        Choices::SKILLSWAP => {
            skill_swap(state, attacking_side_ref, instructions);
        }
        Choices::TRANSFORM => {
            transform_into(state, attacking_side_ref, instructions);
            ability_on_switch_in(state, attacking_side_ref, instructions);
        }
        Choices::HAZE => {
            state.reset_boosts(&SideReference::SideOne, &mut instructions.instruction_list);
            state.reset_boosts(&SideReference::SideTwo, &mut instructions.instruction_list);
        }
        Choices::REST => {
            let electric_terrain_active = state.terrain_is_active(&Terrain::ELECTRICTERRAIN);
            let attacking_side = state.get_side(attacking_side_ref);
            let active_index = attacking_side.active_index;
            let active_pkmn = attacking_side.get_active();
            // Rest fails at full HP and for a Pokemon that cannot fall asleep
            if active_pkmn.status != PokemonStatus::SLEEP
                && !electric_terrain_active
                && active_pkmn.hp < active_pkmn.maxhp
                && !matches!(
                    active_pkmn.ability,
                    Abilities::INSOMNIA | Abilities::VITALSPIRIT
                )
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
        }
        Choices::PAINSPLIT => {
            if !defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE)
            {
                let average_hp = (attacking_side.get_active_immutable().hp
                    + defending_side.get_active_immutable().hp)
                    / 2;
                for (side, side_ref) in [
                    (attacking_side, *attacking_side_ref),
                    (defending_side, attacking_side_ref.get_other_side()),
                ] {
                    let pkmn = side.get_active();
                    let new_hp = cmp::min(average_hp, pkmn.maxhp);
                    instructions
                        .instruction_list
                        .push(Instruction::Damage(DamageInstruction {
                            side_ref,
                            damage_amount: pkmn.hp - new_hp,
                        }));
                    pkmn.hp = new_hp;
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
            let sub_current_health = attacking_side.substitute_health;
            let active_pkmn = attacking_side.get_active();
            let sub_target_health = active_pkmn.maxhp / 4;
            // Shed Tail costs half of max HP rounded up
            let pkmn_health_reduction = if choice.move_id == Choices::SHEDTAIL {
                (active_pkmn.maxhp + 1) / 2
            } else {
                sub_target_health
            };
            if active_pkmn.hp > pkmn_health_reduction {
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
                // a Substitute frees its user from a partial trap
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
        Choices::TRICK | Choices::SWITCHEROO => {
            let defender_has_sub = defending_side
                .volatile_statuses
                .contains(&PokemonVolatileStatus::SUBSTITUTE);
            let attacker = attacking_side.get_active();
            let defender = defending_side.get_active();
            let attacker_item = attacker.item;
            let defender_item = defender.item;
            if attacker_item == defender_item || !defender.item_can_be_removed() || defender_has_sub
            {
                return;
            }
            let change_attacker_item_instruction = Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: *attacking_side_ref,
                item_change: defender_item as i16 - attacker_item as i16,
            });
            let change_defender_item_instruction = Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: attacking_side_ref.get_other_side(),
                item_change: attacker_item as i16 - defender_item as i16,
            });
            attacker.item = defender_item;
            defender.item = attacker_item;
            instructions
                .instruction_list
                .push(change_attacker_item_instruction);
            instructions
                .instruction_list
                .push(change_defender_item_instruction);
            release_choice_lock(
                attacking_side,
                *attacking_side_ref,
                attacker_item,
                instructions,
            );
            release_choice_lock(
                defending_side,
                attacking_side_ref.get_other_side(),
                defender_item,
                instructions,
            );
        }
        Choices::SUNNYDAY => {
            let turns = weather_turns(
                state
                    .get_side_immutable(attacking_side_ref)
                    .get_active_immutable()
                    .item,
                Weather::SUN,
                5,
            );
            if state.weather.weather_type != Weather::SUN
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::SUN,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::SUN;
                state.weather.turns_remaining = turns;
            }
        }
        Choices::RAINDANCE => {
            let turns = weather_turns(
                state
                    .get_side_immutable(attacking_side_ref)
                    .get_active_immutable()
                    .item,
                Weather::RAIN,
                5,
            );
            if state.weather.weather_type != Weather::RAIN
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::RAIN,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::RAIN;
                state.weather.turns_remaining = turns;
            }
        }
        Choices::SANDSTORM => {
            let turns = weather_turns(
                state
                    .get_side_immutable(attacking_side_ref)
                    .get_active_immutable()
                    .item,
                Weather::SAND,
                5,
            );
            if state.weather.weather_type != Weather::SAND
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::SAND,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::SAND;
                state.weather.turns_remaining = turns;
            }
        }
        Choices::HAIL => {
            let turns = weather_turns(
                state
                    .get_side_immutable(attacking_side_ref)
                    .get_active_immutable()
                    .item,
                Weather::HAIL,
                5,
            );
            if state.weather.weather_type != Weather::HAIL
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::HAIL,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::HAIL;
                state.weather.turns_remaining = turns;
            }
        }
        Choices::SNOWSCAPE | Choices::CHILLYRECEPTION => {
            let turns = weather_turns(
                state
                    .get_side_immutable(attacking_side_ref)
                    .get_active_immutable()
                    .item,
                Weather::SNOW,
                5,
            );
            if state.weather.weather_type != Weather::SNOW
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::SNOW,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::SNOW;
                state.weather.turns_remaining = turns;
            }
        }
        Choices::ELECTRICTERRAIN => {
            let turns = terrain_turns(
                state
                    .get_side_immutable(attacking_side_ref)
                    .get_active_immutable()
                    .item,
            );
            if state.terrain.terrain_type != Terrain::ELECTRICTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::ELECTRICTERRAIN,
                        new_terrain_turns_remaining: turns,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
                state.terrain.turns_remaining = turns;
            }
        }
        Choices::GRASSYTERRAIN => {
            let turns = terrain_turns(
                state
                    .get_side_immutable(attacking_side_ref)
                    .get_active_immutable()
                    .item,
            );
            if state.terrain.terrain_type != Terrain::GRASSYTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::GRASSYTERRAIN,
                        new_terrain_turns_remaining: turns,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
                state.terrain.turns_remaining = turns;
            }
        }
        Choices::PSYCHICTERRAIN => {
            let turns = terrain_turns(
                state
                    .get_side_immutable(attacking_side_ref)
                    .get_active_immutable()
                    .item,
            );
            if state.terrain.terrain_type != Terrain::PSYCHICTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::PSYCHICTERRAIN,
                        new_terrain_turns_remaining: turns,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
                state.terrain.turns_remaining = turns;
            }
        }
        Choices::MISTYTERRAIN => {
            let turns = terrain_turns(
                state
                    .get_side_immutable(attacking_side_ref)
                    .get_active_immutable()
                    .item,
            );
            if state.terrain.terrain_type != Terrain::MISTYTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::MISTYTERRAIN,
                        new_terrain_turns_remaining: turns,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::MISTYTERRAIN;
                state.terrain.turns_remaining = turns;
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
