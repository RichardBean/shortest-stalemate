#!/bin/bash
# The whole computation with both programs, for all games with at most A White and V Black moves ("White" is the side that gives stalemate).
#   ./run.sh A V threads folder
#   ./run.sh 8 8 8 out_8_8          up to 16 plies, a few minutes
#   ./run.sh 9 9 8 out_9_9          up to 18 plies, some hours
#   ./run.sh 10 9 200 out_10_9      19 plies, for a machine with many processors
# Each program lists the setups that need a search, the two lists are compared, each program searches all games to each setup, and the setups that end in stalemate are compared.
# The script stops with an error at the first program that fails and at the first disagreement.
# Settings: SECS (the C++ program hands a setup to big19f after so many seconds, default 300), BITS (big19f uses 2^BITS table entries of 16 bytes, default 26).
set -euo pipefail
export LC_ALL=C
[ $# = 4 ] || { sed -n '2,6s/^# //p' "$0"; exit 2; }
A=$1 V=$2 T=$3; [ ! -e "$4" ] || { echo "$4 exists already"; exit 2; }
mkdir -p "$4"; O=$(cd "$4" && pwd); cd "$(dirname "$0")"; make -s all
FIRST=2; [ "$A" -le "$V" ] || FIRST=0          # with more White than Black moves White must have moved first
step() { echo; echo "== $(date '+%F %T') $*"; }
number() { sed -n "s/.*$1 *= *\([0-9]*\).*/\1/p" "$2" | tail -1; }
lines() { wc -l < "$1" | tr -d ' '; }

step "Steps 1 and 2, C++"
bin/list19 "$A" "$V" "$T" "$O/list_cpp.txt" | tee "$O/list_cpp.log"; sort -o "$O/list_cpp.txt" "$O/list_cpp.txt"
step "Steps 1 and 2, Rust"
bin/proof_rs enum "$A" "$V" -t "$T" -o "$O/list_rs.raw" > "$O/list_rs.log"; tail -1 "$O/list_rs.log"; [ -e "$O/list_rs.raw" ] || : > "$O/list_rs.raw"
cut -d' ' -f1-17 "$O/list_rs.raw" | sort > "$O/list_rs.txt"; rm "$O/list_rs.raw"
n1=$(number "N1([0-9]*,[0-9]*)" "$O/list_cpp.log"); m1=$(number "N1" "$O/list_rs.log"); [ -n "$n1" ] && [ "$n1" = "$m1" ] || { echo "N1 differs: $n1 and $m1"; exit 1; }
cmp "$O/list_cpp.txt" "$O/list_rs.txt"; N=$(lines "$O/list_cpp.txt"); echo "N1 = $n1 and N2 = $N in both programs, and the $N setups are the same"

step "Step 3, Rust"
bin/proof_rs game "$A" "$V" "$O/list_cpp.txt" -t "$T" -l 1000000000000 -k "$O/games_rs.txt" > "$O/games_rs.log"; tail -1 "$O/games_rs.log"
[ "$(cut -d' ' -f6- "$O/games_rs.txt" | sort | cmp - "$O/list_cpp.txt" && echo same)" = same ]; awk '$4 != 0 {bad = 1} END {exit bad}' "$O/games_rs.txt" || { echo "a search was not finished"; exit 1; }
awk '$3 == 1' "$O/games_rs.txt" | cut -d' ' -f6- | sort > "$O/found_rs.txt"

step "Step 3, C++"
bin/all19f "$A" "$V" "$T" "$O/list_cpp.txt" 22 "$FIRST" "${SECS:-300}" "$O/games_cpp.txt" "$O/over.txt" > "$O/games_cpp.log"; tail -1 "$O/games_cpp.log"
[ "$(cut -d' ' -f1 "$O/games_cpp.txt" | sort -n | uniq | wc -l | tr -d ' ')" = "$N" ]; awk '$4 == 3 {bad = 1} END {exit bad}' "$O/games_cpp.txt" || { echo "a setup was refused"; exit 1; }
: > "$O/big_cpp.log"; if [ -s "$O/over.txt" ]; then bin/big19f "$A" "$V" "$T" "$O/over.txt" "${BITS:-26}" "$FIRST" | tee "$O/big_cpp.log" | cut -c1-200; fi
[ "$(lines "$O/big_cpp.log")" = "$(lines "$O/over.txt")" ]
{ sed -n 's/^STALEMATE \(.*\) | .*/\1/p' "$O/games_cpp.log"; sed -n 's/ | .*STALEMATE.*//p' "$O/big_cpp.log"; } | sort > "$O/found_cpp.txt"

step "Result"
cmp "$O/found_cpp.txt" "$O/found_rs.txt"; F=$(lines "$O/found_cpp.txt")
echo "$n1 setups listed, $N searched by both programs, $F of them end in stalemate (the same ones in both programs)"
[ "$F" = 0 ] || { cat "$O/found_cpp.txt"; echo "All games to these setups (only for A = 10, V = 9): games/collect.sh $O/found_cpp.txt $O/games $T"; }
