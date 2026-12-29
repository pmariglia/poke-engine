#!/bin/bash
set -e
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR=target/bench
cargo build --quiet --release --no-default-features --features terastallization --bin benchmark
if [ "$1" = save ]; then
	cp target/bench/release/benchmark target/bench/baseline
	echo "saved the current code as the baseline"
	exit
fi
[ -x target/bench/baseline ] || { echo "no baseline: run 'fuzz/bench.sh save' before changing the engine"; exit 1; }
python3 - "${1:-9}" "${BENCH_CPU:-4}" <<'P'
import re, statistics, subprocess, sys

rounds, cpu = int(sys.argv[1]), sys.argv[2]
binaries = {"baseline": "target/bench/baseline", "current": "target/bench/release/benchmark"}
times = {name: [] for name in binaries}
for i in range(rounds):
    for name in list(binaries)[:: 1 if i % 2 else -1]:
        command = ["taskset", "-c", cpu, binaries[name], "--file-name", "gen9randombattle.txt", "-i", "7000"]
        output = subprocess.run(command, capture_output=True, text=True, check=True).stdout
        times[name].append(float(re.search(r"Took: ([\d.]+)", output).group(1)))
for name, f in (("min", min), ("median", statistics.median)):
    old, new = f(times["baseline"]), f(times["current"])
    print(f"{name:6} baseline {old:.3f}s current {new:.3f}s {100 * (new / old - 1):+.1f}%")
P
