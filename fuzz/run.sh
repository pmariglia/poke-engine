#!/bin/sh
set -e
cd "$(dirname "$0")/.."
CARGO_TARGET_DIR=target/fuzz cargo build --quiet --release --features fuzz,terastallization --bin fuzz-checker
exec taskset -c "${FUZZ_CPU:-2}" node fuzz/main.cjs "$@"
