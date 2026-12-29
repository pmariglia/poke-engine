# Fuzzing poke-engine against Pokemon Showdown (gen 9 random battles)

## Running

    fuzz/run.sh                              # 100 games, stops at the first divergence
    fuzz/run.sh --start 500 --games 1000     # other games
    fuzz/run.sh --keep                       # survey: keep going after a divergence
    fuzz/run.sh --start 12 --step 34         # print one step of one game (id is seed:game:step)
    fuzz/run.sh --shard 0/4                  # one of four independent processes
    fuzz/run.sh --corrupt --keep             # sanity check: every step must diverge

`run.sh` pins everything to one core (`FUZZ_CPU`, default 2). It needs a built Showdown checkout at
`../pokemon-showdown` (or `SHOWDOWN_PATH`).

## What is checked

For every step of a Showdown battle with random choices, Showdown's state is converted to a
poke-engine state, `generate_instructions_from_move_pair` is called with the same choices, and one
of the generated branches must produce Showdown's next state. Every step restarts from Showdown's
state. The damage of each hit, the number of hits, confusion damage and Future Sight damage are
taken from Showdown (`src/fuzz_hooks.rs`, only compiled with the `fuzz` feature). The engine's own
damage calculation is checked separately, within 2% + 1.5 HP of the same roll.

Also checked: generating and reversing instructions restores the state, and percentages sum to 100.

Not checked: branch probabilities, the kill/crit damage split (`branch_on_damage`), and the
engine's approximated hit counts.

## Fixed

- **HP rounding.** Recover-style moves, drain and recoil round to nearest (recoil and drain at least 1); Morning Sun, Moonlight, Synthesis and Shore Up use Showdown's 4096-based modifier; Steel Beam, Chloroblast and Mind Blown round up; Rocky Helmet is exactly 1/6; Strength Sap heals exactly the Attack stat. Gen 4 floors everything.

## Existing tests that were changed

## Reverted for slowdown

## Unresolved / needs input

## Omitted from the fuzzer

