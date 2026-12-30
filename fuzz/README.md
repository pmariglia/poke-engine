# Fuzzing poke-engine against Pokemon Showdown

Plays gen 9 battles in Showdown, random battles or a folder of teams, with random choices and checks that poke-engine generates
the state Showdown reached. `LOG.md` has what is checked, every fix so far, the unresolved bugs and
the omitted cases. Read its "Unresolved" section before you start, so you don't redo that work.

## Setup

- A built Showdown checkout at `../pokemon-showdown`, or at `SHOWDOWN_PATH`. It is read only.
- The results in `LOG.md` are from Showdown commit `3d04c821e`, with a local edit to `sim/battle.ts`
  that ends games in a tie at turn 200. Another version can play different battles for the same
  seed, and can have different mechanics.
- Node, Rust, `taskset`, and the Python `venv` from `make dev`.

## Running

    fuzz/run.sh                                 # 100 games of seed 1, stops at the first divergence
    fuzz/run.sh --seed 200                      # other battles
    fuzz/run.sh --seed 200 --start 500 --games 1000
    fuzz/run.sh --seed 200 --keep               # survey: keep going after a divergence
    fuzz/run.sh --seed 200 --start 12 --step 34 # print one step (the id is seed:game:step)
    fuzz/run.sh --teams DIR                     # gen9ou with random teams from DIR, one export per file
    fuzz/run.sh --teams DIR --format gen9ubers  # another format
    fuzz/run.sh --shard 0/4                     # one of four independent processes
    fuzz/run.sh --corrupt --keep                # sanity check: every step must diverge

`run.sh` pins everything to one core (`FUZZ_CPU`, default 2).

    fuzz/test.sh                                # every generation's tests and the Python tests
    fuzz/bench.sh save                          # save the current code as the baseline
    fuzz/bench.sh                               # compare the current code to the baseline

The Python tests use the bindings that are installed in `venv`. Run `make dev` again after a change
to `poke-engine-py/src` or to the state, or they test the old code.

## Files

- `main.cjs`: plays the battles, compares every step and prints divergences
- `showdown.cjs`: loads Showdown and records the hits and rolls of each step
- `convert.cjs`: turns Showdown's state into a serialized poke-engine state, or skips the step
- `checker.rs`: generates the branches, compares them, and checks damage, speed and reversal
- `omissions.cjs`: the known gaps that are not reported
- `../src/fuzz_hooks.rs`: puts Showdown's damage into the engine, only with the `fuzz` feature

## Fixing a divergence

1. Run a new seed until it stops. Replay the step with the id it prints.
2. Find out why Showdown did what it did: its log, then `data/moves.ts`, `data/abilities.ts`,
   `data/items.ts`, `data/conditions.ts` and `sim/`. Showdown is the source of truth.
3. Decide which side is wrong. If the engine is given a wrong state, fix `convert.cjs`,
   `showdown.cjs` or `checker.rs`. Don't loosen a comparison to hide a difference in the engine.
4. For an engine bug, write a test in `tests/test_battle_mechanics.rs` that fails without the fix.
   Work out the expected values from Showdown's code, don't copy them from the engine's output.
5. Fix it, usually in `src/genx`. Gen 4 to 9, champions and terastallization share that code, so
   check `data/mods/gen4` to `gen8` in Showdown and use `#[cfg(feature = "...")]` where they differ.
6. Run `fuzz/test.sh`, replay the step, and run the seed again.
7. Run `fuzz/bench.sh` if the fix is on a path that runs for most moves.
8. Add a line to "Fixed" in `LOG.md` and commit.

If a bug can't be fixed, or needs a design decision, add it to "Unresolved" in `LOG.md`, add a rule
to `omissions.cjs` that is as narrow as possible, and continue.

After a run without divergences, use another seed. Look at the `skipped` and `omitted` counts too:
those steps were not compared.

## Rules

- Every fix has a test that follows the existing test patterns. A fix is only done when every
  generation's tests pass. An existing test may be changed if Showdown shows that it is wrong. List
  it in `LOG.md` with the reason.
- One local commit per fix, on the current branch. Never push. Only use `git add` and `git commit` to
  change the repository, and don't add attribution trailers.
- No single change may make the benchmark more than 3% slower. Revert it and explain it in `LOG.md`.
- Avoid allocations in the engine: no temporary `Vec`s, and no clones of `Choice` or `State`.
- Fuzz on one CPU. Tests and builds may use more.
- Don't add comments to the code.
- Import at the top of the file instead of writing paths like `crate::state::Pokemon` in the code.
- The state format may change, but old states must still parse. Update the Python bindings in
  `poke-engine-py` (`src/lib.rs` and `poke_engine.pyi`) with it.
- An end of turn effect of a new item, ability or volatile must be added to the check that guards it:
  `is_residual_berry`, `is_residual_heal_item`, `is_end_of_turn_item`, `is_end_of_turn_ability`,
  `END_OF_TURN_VOLATILES` or `RESIDUAL_DAMAGE_VOLATILES`. Otherwise it never runs.

## Where to start

- Seeds 27, 102 and 103 had no divergence in 100 games.
- Seed 210 had no divergence in 1000 games. Seeds 200 to 209 were used to find the fixes.
- Not from the fuzzer: `get_instructions_from_pursuit_hitting_switching_target` always puts
  `SideReference::SideOne` in `ToggleTerastallized`, also when side two uses Pursuit.
- Not from the fuzzer: 26 of about 77,000 randomly altered states were not restored after generating
  and reversing instructions. They may be impossible in a real battle. This was not investigated.
