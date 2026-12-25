#!/bin/bash
# Every game of 10 White and 9 Black moves that ends in stalemate with one of the given setups.
#   games/collect.sh setups.txt folder threads
# Two programs list the games, the two lists are compared, and python-chess (pip install chess) replays every single game.
# folder/c/<n>.txt: all games to setup number n, one per line. folder/positions.tsv: setup number, final position, White's castling rights, number of games, first game.
set -euo pipefail
export LC_ALL=C
[ $# = 3 ] || { sed -n '2,5s/^# //p' "$0"; exit 2; }
S=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); T=$3; mkdir -p "$2/c" "$2/r" "$2/v"; O=$(cd "$2" && pwd); cd "$(dirname "$0")/.."
make -s bin/games_c bin/games_r; PY=${PYTHON:-python3}; "$PY" -c 'import chess' || { echo "python-chess is missing: pip install chess"; exit 1; }
bin/games_c "$S" "$O/c/" "$T" 0 > "$O/games_c.log"; bin/games_r "$S" "$O/r/" "$T" > "$O/games_r.log"; N=$(wc -l < "$S" | tr -d ' ')
if grep -h REFUSED "$O/games_c.log" "$O/games_r.log"; then exit 1; fi
for i in $(seq "$N"); do
  for x in c r; do sort -o "$O/$x/$i.txt" "$O/$x/$i.txt"; done
  cmp "$O/c/$i.txt" "$O/r/$i.txt" || { echo "setup $i: the programs list different games"; exit 1; }
  [ -s "$O/c/$i.txt" ] || { echo "setup $i: no game"; exit 1; }
done
echo "$N setups: both programs list the same $(cat "$O"/c/*.txt | wc -l | tr -d ' ') games"
pids=(); for w in $(seq 0 $((T - 1))); do "$PY" games/verify.py "$S" "$O/c/" "$O/v/$w.tsv" "$w" "$T" & pids+=($!); done
for p in "${pids[@]}"; do wait "$p" || { echo "a replay failed"; exit 1; }; done
sort -s -n -k1,1 "$O"/v/*.tsv > "$O/positions.tsv"; echo "$(wc -l < "$O/positions.tsv" | tr -d ' ') final positions, see $O/positions.tsv"
