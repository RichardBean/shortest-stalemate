#!/bin/bash
# Tests of both programs, about two minutes.   ./test.sh [threads]
# Stops with an error at the first test that fails.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")"; make -s all; T=${1:-4}; D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
run() { local what=$1; shift; "$@" > "$D/log" 2>&1 || { tail -20 "$D/log"; echo "FAILED: $what"; exit 1; }; echo "ok: $what"; }
has() { [ "$(grep -c -- "$2" "$D/log" || true)" = "$1" ] || { tail -20 "$D/log"; echo "FAILED: expected $1 lines with \"$2\""; exit 1; }; }

run "C++: move generator, six published node counts" bin/proof perft
run "Rust: move generator, two published node counts" bin/proof_rs perft; has 1 "start depth 5 : 4865609"; has 1 "kiwipete depth 4 : 4085603"
run "C++: three known 19-ply stalemates are found with 10 + 9 moves, none with 9 + 9" bin/proof known
run "C++, faster search: the same" bin/proof_fast known
run "Rust: the same" bin/proof_rs known; has 3 "found 19 plies"; has 3 "found false"
run "Rust: nothing captured, 10 quiet moves" bin/proof_rs enum 10 9 -c 0 -t 1; has 1 "N1=11 .*N2def=0 "
run "shared table: no mixture of two entries is accepted" bin/table_test "$T" 5
run "C++, shared table: a stalemate in each of the 6 setups" bin/big19f 10 9 "$T" results/setups.txt 22 0; has 6 STALEMATE
run "Rust: a stalemate in each of the 6 setups" bin/proof_rs game 10 9 results/setups.txt -t "$T"; has 6 "^STALEMATE"
run "random real games: nothing refused" bin/proof_fast games 15 "$T" 1
run "random real stalemates: nothing refused" bin/proof_fast stalemates 15 "$T" 2
run "artificial stalemates: nothing refused" bin/proof geometry 15 "$T" 3
run "price tables against a plain computation" bin/proof tables 15 "$T" 4
run "both programs, up to 14 plies: the same setups, no stalemate" ./run.sh 7 7 "$T" "$D/out77"; has 1 "^N1 = 44526 and N2 = 3 "; has 1 " 0 of them end in stalemate"
run "both programs, up to 16 plies: the same setups, no stalemate" ./run.sh 8 8 "$T" "$D/out88"; has 1 "^N1 = 5326361 and N2 = 1594 "; has 1 " 0 of them end in stalemate"
echo "all tests passed"
