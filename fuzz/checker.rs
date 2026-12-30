use poke_engine::choices::{Choices, MOVES};
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Weather};
use poke_engine::fuzz_hooks::{
    effective_speed, set_oracle, take_calculated, CalculatedDamage, Hit, SideOracle,
};
use poke_engine::state::{
    Pokemon, PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType, Side, SideReference, State,
};
use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::str::FromStr;

type View = BTreeMap<String, String>;

fn parse_choice(s: &str) -> MoveChoice {
    let index = &s[1..];
    match &s[..1] {
        "m" => MoveChoice::Move(PokemonMoveIndex::deserialize(index)),
        "t" => MoveChoice::MoveTera(PokemonMoveIndex::deserialize(index)),
        "s" => MoveChoice::Switch(PokemonIndex::deserialize(index)),
        _ => MoveChoice::None,
    }
}

fn parse_optional(s: &str) -> Option<i16> {
    s.parse::<i16>().ok()
}

fn parse_oracle(s: &str) -> SideOracle {
    let parts: Vec<&str> = s.split('|').collect();
    SideOracle {
        hits: parts[0]
            .split(',')
            .filter(|h| !h.is_empty())
            .map(|h| {
                let f: Vec<&str> = h.split(':').collect();
                Hit {
                    move_id: Choices::from_str(f[0]).unwrap(),
                    damage: f[1].parse().unwrap(),
                    crit: f[2] == "1",
                    roll: f[3].parse().unwrap(),
                }
            })
            .collect(),
        confusion: parse_optional(parts[1]),
        future_sight: parse_optional(parts[2]),
    }
}

fn lost_names(input: &str, state: &State) -> Vec<String> {
    let separator = |c: char| ",=/;:".contains(c);
    let serialized = state.serialize();
    let kept: HashSet<&str> = serialized.split(separator).collect();
    let mut lost: Vec<String> = input
        .split(separator)
        .filter(|t| t.chars().any(|c| c.is_ascii_uppercase()) && !kept.contains(t))
        .map(|t| t.to_string())
        .collect();
    lost.sort();
    lost.dedup();
    lost
}

fn view_pokemon(view: &mut View, prefix: &str, p: &Pokemon, pre: &Pokemon) {
    let mut put = |k: &str, v: String| {
        view.insert(format!("{} {}", prefix, k), v);
    };
    put("hp", p.hp.to_string());
    if p.hp <= 0 {
        return;
    }
    put("id", format!("{:?}", p.id));
    put(
        "status",
        format!(
            "{:?} rest={} sleep={}",
            p.status, p.rest_turns, p.sleep_turns
        ),
    );
    put("item", format!("{:?}", p.item));
    put("ability", format!("{:?}", p.ability));
    put("types", format!("{:?}", p.types));
    put("tera", p.terastallized.to_string());
    put("maxhp", p.maxhp.to_string());
    put(
        "stats",
        format!(
            "{:?}",
            (
                p.attack,
                p.defense,
                p.special_attack,
                p.special_defense,
                p.speed
            )
        ),
    );
    for (i, (after, before)) in p.moves.into_iter().zip(pre.moves.into_iter()).enumerate() {
        put(&format!("move{} id", i), format!("{:?}", after.id));
        if after.id != Choices::NONE {
            put(&format!("move{} disabled", i), after.disabled.to_string());
        }
        if before.pp < 10 {
            put(&format!("move{} pp", i), after.pp.max(0).to_string());
        }
    }
}

fn view_volatiles(side: &Side) -> String {
    let mut remaining = side.volatile_statuses.0;
    let mut names = vec![];
    while remaining != 0 {
        let v = PokemonVolatileStatus::from(remaining.trailing_zeros() as u8);
        remaining &= remaining - 1;
        if v != PokemonVolatileStatus::TYPECHANGE {
            names.push(format!("{:?}", v));
        }
    }
    names.sort();
    names.join(",")
}

fn view_side(view: &mut View, prefix: &str, side: &Side, pre: &Side, other: &Side) {
    for (i, (p, before)) in side
        .pokemon
        .pkmn
        .iter()
        .zip(pre.pokemon.pkmn.iter())
        .enumerate()
    {
        let slot = if i == side.active_index as usize {
            format!("{} active", prefix)
        } else {
            format!("{} bench{}", prefix, i)
        };
        view_pokemon(view, &slot, p, before);
    }

    let mut put = |k: &str, v: String| {
        view.insert(format!("{} {}", prefix, k), v);
    };
    put("active", format!("{:?}", side.active_index));
    put("force_switch", side.force_switch.to_string());
    if other.force_switch {
        put(
            "saved_move",
            format!("{:?}", side.switch_out_move_second_saved_move),
        );
    }
    put("baton_passing", side.baton_passing.to_string());
    put("shed_tailing", side.shed_tailing.to_string());

    let c = &side.side_conditions;
    for (name, value) in [
        ("aurora_veil", c.aurora_veil),
        ("light_screen", c.light_screen),
        ("reflect", c.reflect),
        ("safeguard", c.safeguard),
        ("mist", c.mist),
        ("tailwind", c.tailwind),
        ("spikes", c.spikes),
        ("toxic_spikes", c.toxic_spikes),
        ("stealth_rock", c.stealth_rock),
        ("sticky_web", c.sticky_web),
        ("healing_wish", c.healing_wish),
        ("lunar_dance", c.lunar_dance),
    ] {
        put(name, value.to_string());
    }
    if side.wish.0 > 0 {
        put("wish", format!("{:?}", side.wish));
    }
    if side.future_sight.0 > 0 {
        put("future_sight", format!("{:?}", side.future_sight));
    }

    let active = side.get_active_immutable();
    if active.hp <= 0 {
        return;
    }
    put("volatiles", view_volatiles(side));
    let d = &side.volatile_status_durations;
    for (volatile, name, value) in [
        (PokemonVolatileStatus::ENCORE, "encore", d.encore),
        (PokemonVolatileStatus::TAUNT, "taunt", d.taunt),
        (PokemonVolatileStatus::YAWN, "yawn", d.yawn),
        (PokemonVolatileStatus::SLOWSTART, "slowstart", d.slowstart),
        (PokemonVolatileStatus::HEALBLOCK, "healblock", d.healblock),
        (
            PokemonVolatileStatus::THROATCHOP,
            "throatchop",
            d.throatchop,
        ),
    ] {
        if side.volatile_statuses.contains(&volatile) {
            put(&format!("{} turns", name), value.to_string());
        }
    }
    if side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::SUBSTITUTE)
    {
        put("substitute", side.substitute_health.to_string());
    }
    if active.status == PokemonStatus::TOXIC {
        put("toxic_count", c.toxic_count.to_string());
    }
    put("protect", c.protect.to_string());
    for (name, value) in [
        ("atk", side.attack_boost),
        ("def", side.defense_boost),
        ("spa", side.special_attack_boost),
        ("spd", side.special_defense_boost),
        ("spe", side.speed_boost),
        ("acc", side.accuracy_boost),
        ("eva", side.evasion_boost),
    ] {
        put(&format!("boost {}", name), value.to_string());
    }
}

fn view(state: &State, pre: &State) -> View {
    let mut view = View::new();
    view_side(
        &mut view,
        "s1",
        &state.side_one,
        &pre.side_one,
        &state.side_two,
    );
    view_side(
        &mut view,
        "s2",
        &state.side_two,
        &pre.side_two,
        &state.side_one,
    );
    view.insert(
        "weather".to_string(),
        if state.weather.weather_type == Weather::NONE {
            "NONE".to_string()
        } else {
            state.weather.serialize()
        },
    );
    view.insert("terrain".to_string(), state.terrain.serialize());
    view.insert("trick_room".to_string(), state.trick_room.serialize());
    view
}

fn diff(showdown: &View, engine: &View) -> Vec<String> {
    let mut keys: Vec<&String> = showdown.keys().chain(engine.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|k| showdown.get(*k) != engine.get(*k))
        .map(|k| {
            let value = |v: &View| v.get(k).cloned().unwrap_or("-".to_string());
            format!("{}: ps={} pe={}", k, value(showdown), value(engine))
        })
        .collect()
}

fn is_boosted_by_weather(move_id: Choices, weather: &Weather) -> bool {
    matches!(
        (MOVES.get(&move_id).map(|c| c.move_type), weather),
        (Some(PokemonType::FIRE), Weather::SUN | Weather::HARSHSUN)
            | (Some(PokemonType::WATER), Weather::RAIN | Weather::HEAVYRAIN)
    )
}

fn check_damage(oracles: &[SideOracle; 2], weather: &Weather) -> Vec<String> {
    let mut problems = vec![];
    let calculated = take_calculated();
    for (i, side_ref) in [SideReference::SideOne, SideReference::SideTwo]
        .iter()
        .enumerate()
    {
        let hits = &oracles[i].hits;
        if hits.is_empty() || hits.iter().any(|h| h.move_id != hits[0].move_id) {
            continue;
        }
        let candidates: Vec<_> = calculated
            .iter()
            .filter(|c| c.side_ref == *side_ref && c.move_id == hits[0].move_id)
            .collect();
        if candidates.is_empty() {
            continue;
        }
        let hit = &hits[0];
        if hit.move_id == Choices::BEATUP {
            continue;
        }
        let average_all_hits = hit.move_id == Choices::TRIPLEAXEL;
        if average_all_hits && (hits.len() < 3 || hits.iter().any(|h| h.crit != hit.crit)) {
            continue;
        }
        let (damage, roll) = if average_all_hits {
            let n = hits.len() as f32;
            (
                hits.iter().map(|h| h.damage as f32).sum::<f32>() / n,
                hits.iter().map(|h| h.roll as f32).sum::<f32>() / n,
            )
        } else {
            (hit.damage as f32, hit.roll as f32)
        };
        let expected = |max: i16| max as f32 * (100.0 - roll) / 100.0;
        let calculated_max = |c: &&CalculatedDamage| {
            if hit.crit {
                c.max_crit
            } else {
                c.max
            }
        };
        let doubled = [1.0, 2.0];
        let power_multipliers = if hit.move_id == Choices::FICKLEBEAM {
            &doubled[..]
        } else {
            &doubled[..1]
        };
        if !candidates.iter().any(|c| {
            power_multipliers.iter().any(|m| {
                let e = expected(calculated_max(c)) * m;
                let rounding_steps = if c.effectiveness >= 4.0
                    || hit.crit
                    || is_boosted_by_weather(hit.move_id, weather)
                {
                    3.0
                } else {
                    2.0
                };
                (e - damage).abs() <= damage * 0.02 + 1.0 + rounding_steps * c.effectiveness * m
            })
        }) {
            problems.push(format!(
                "s{} damage {:?}: ps={} pe={} crit={}",
                i + 1,
                hit.move_id,
                hit.damage,
                expected(calculated_max(&candidates[0])),
                hit.crit
            ));
        }
    }
    problems
}

fn check(line: &str) -> Vec<String> {
    let f: Vec<&str> = line.split('\t').collect();
    let mut out = vec![];
    let (mut state, post) =
        match catch_unwind(|| (State::deserialize(f[0]), State::deserialize(f[5]))) {
            Ok(states) => states,
            Err(e) => return vec![format!("unparseable {}", panic_message(e))],
        };
    let mut lost = lost_names(f[0], &state);
    lost.extend(lost_names(f[5], &post));
    if !lost.is_empty() {
        lost.sort();
        lost.dedup();
        return vec![format!("unknown {}", lost.join(" "))];
    }

    let speeds: Vec<String> = [SideReference::SideOne, SideReference::SideTwo]
        .into_iter()
        .zip(f[6].split(','))
        .enumerate()
        .filter_map(|(i, (side_ref, showdown))| {
            let showdown = showdown.parse::<i16>().ok()?;
            let engine = effective_speed(&state, *side_ref);
            ((showdown - engine).abs() > 1)
                .then(|| format!("s{} speed: ps={} pe={}", i + 1, showdown, engine))
        })
        .collect();
    if !speeds.is_empty() {
        out.push("divergence speed".to_string());
        out.extend(speeds);
        return out;
    }

    let oracles = [parse_oracle(f[3]), parse_oracle(f[4])];
    set_oracle(oracles[0].clone(), oracles[1].clone());
    let pre = state.clone();
    let before = format!("{:?}", state);
    let generated = catch_unwind(AssertUnwindSafe(|| {
        generate_instructions_from_move_pair(
            &mut state,
            &parse_choice(f[1]),
            &parse_choice(f[2]),
            false,
        )
    }));
    let branches = match generated {
        Ok(branches) => branches,
        Err(e) => return vec![format!("divergence panic: {}", panic_message(e))],
    };
    if format!("{:?}", state) != before {
        return vec!["divergence state not restored after generating instructions".to_string()];
    }
    let total: f32 = branches.iter().map(|b| b.percentage).sum();
    if (total - 100.0).abs() > 0.1 {
        return vec![format!("divergence percentages sum to {}", total)];
    }

    let showdown = view(&post, &state);
    let mut best: Option<(Vec<String>, String)> = None;
    for branch in branches.iter().filter(|b| b.percentage > 0.0) {
        state.apply_instructions(&branch.instruction_list);
        let differences = diff(&showdown, &view(&state, &pre));
        state.reverse_instructions(&branch.instruction_list);
        if format!("{:?}", state) != before {
            return vec![format!(
                "divergence state not restored after reversing {:?}",
                branch
            )];
        }
        if best
            .as_ref()
            .map_or(true, |(d, _)| differences.len() < d.len())
        {
            best = Some((differences, format!("{:?}", branch)));
        }
    }
    let (differences, branch) = best.unwrap_or((vec!["no branches".to_string()], String::new()));
    if differences.is_empty() {
        let problems = check_damage(&oracles, &pre.weather.weather_type);
        if problems.is_empty() {
            out.push("match".to_string());
        } else {
            out.push("divergence damage".to_string());
            out.extend(problems);
        }
    } else {
        out.push(format!(
            "divergence state, closest of {} branches",
            branches.len()
        ));
        out.extend(differences);
        out.push(format!(
            "branch:{}",
            branch.replace('\n', " ").replace('\t', "")
        ));
    }
    out
}

fn panic_message(e: Box<dyn std::any::Any + Send>) -> String {
    e.downcast_ref::<String>()
        .cloned()
        .or(e.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default()
        .replace('\n', " ")
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let result = check(&line.unwrap());
        let mut lock = stdout.lock();
        writeln!(lock, "{}", result.join("\t")).unwrap();
        lock.flush().unwrap();
    }
}
