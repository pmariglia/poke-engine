#!/bin/bash
cd "$(dirname "$0")/.."
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export LOGS=target/par/logs
mkdir -p $LOGS
rm -f $LOGS/*
one() {
	if [ "$1" = python ]; then
		make pytest
	else
		CARGO_TARGET_DIR=target/par/$1 cargo test --no-fail-fast -j4 --no-default-features --features "$1"
	fi > "$LOGS/$1.log" 2>&1 && echo "ok   $1" || echo "FAIL $1 (see $LOGS/$1.log)"
}
export -f one
suites="terastallization champions gen9 gen8 gen7 gen6 gen5 gen4 gen3 gen2 gen1 python"
results=$(printf '%s\n' $suites | xargs -P"${JOBS:-5}" -I{} bash -c 'one {}')
echo "$results"
grep -h '^test .*FAILED\|^error' $LOGS/*.log | sort | uniq -c | sort -rn | head -40
[ "$(grep -c '^ok' <<< "$results")" = 12 ] || exit 1
echo "all 12 suites pass, $(grep -h '^test result' $LOGS/*.log | awk '{s+=$4} END{print s}') rust tests"
