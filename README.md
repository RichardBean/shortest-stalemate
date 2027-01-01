# The shortest stalemates in chess

The programs in this repository show two things about legal chess games. (A ply is one move by one side.)

1. **No game ends in stalemate after 18 plies or fewer.**
2. **Exactly 183,469 games end in stalemate after 19 plies.** They end in 14 different positions.

So Sam Loyd's stalemate after White's tenth move (*Le Sphinx*, October 1866) is as short as possible. All 14 positions as diagrams: https://richardbean.id.au/chess/stalemates.html

**Who did what.** Claude (Anthropic's AI model, Opus 5.6) devised the method, wrote and ran the programs and wrote this text. Codex, OpenAI's coding agent, then checked the method, the programs and the results, and confirmed both statements.
All of this was done at Richard Bean's request from 23 to 25 December 2026. Richard Bean has not checked the programs, and no other person has reviewed them yet.

**A separate proof.** Tadayoshi Kamegai has proved statement 1 in [Lean 4](https://lean-lang.org/), a program that verifies mathematical proofs: https://github.com/Apiros3/stalemate19. It was worked out at the same time as this work, and separately. It does not count the games of 19 plies.

## The 14 positions

After 19 plies White has made 10 moves and Black 9, so Black is always the side that is stalemated. These 19 men stand on the same squares in all 14 positions:

    5bn1/4p1p1/4Qpkr/7p/7P/8/1P3PP1/RNB1K1NR

There is also always a Black bishop or queen on h7. White can still castle on both sides in all 14.

| no. | final position (FEN, pieces only) | games | one of them |
|---|---|---|---|
| 1.1 | `5bn1/4p1pb/4Qpkr/2p4p/2P4P/8/PP1PPPP1/RNB1KBNR` | 139,920 | 1.c4 a6 2.Qa4 c5 3.h4 f6 4.Qxd7+ Kf7 5.Qxb7 Bf5 6.Qxb8 h5 7.Qxd8 Rh6 8.Qxa8 Bh7 9.Qxa6 Kg6 10.Qe6 |
| 2.1 | `5bn1/p3p1pb/B3Qpkr/7p/7P/4P3/PPPP1PP1/RNB1K1NR` | 27,795 | 1.e3 Na6 2.Qf3 d6 3.Bxa6 Bf5 4.Qxb7 f6 5.Qxa8 Kf7 6.Qxd8 h5 7.Qxc7 Rh6 8.Qxd6 Bh7 9.Qe6+ Kg6 10.h4 |
| 2.2 | `5bn1/p3p1pb/B3Qpkr/7p/4P2P/8/PPPP1PP1/RNB1K1NR` | 12,261 | 1.e4 Na6 2.Qg4 c6 3.Bxa6 f6 4.Qxd7+ Kf7 5.Qxd8 Bf5 6.Qxa8 h5 7.Qxb7 Rh6 8.Qxc6 Bh7 9.Qe6+ Kg6 10.h4 |
| 3.1 | `5bn1/4p1pb/4Qpkr/2P4p/7P/8/PPP1PPP1/RNB1KBNR` | 3,384 | 1.d4 a6 2.h4 c5 3.dxc5 f6 4.Qxd7+ Kf7 5.Qxb7 Bf5 6.Qxb8 h5 7.Qxd8 Rh6 8.Qxa8 Bh7 9.Qxa6 Kg6 10.Qe6 |
| 4.1 | `5bnr/4p1pq/4Qpkr/7p/7P/2P5/PP1PPPP1/RNB1KBNR` | 15 | 1.c3 a5 2.Qa4 Ra6 3.Qxa5 h5 4.Qxc7 Rah6 5.h4 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6 |
| 4.2 | `5bnr/4p1pq/4Qpkr/7p/2P4P/8/PP1PPPP1/RNB1KBNR` | 15 | 1.c4 a5 2.Qa4 Ra6 3.Qxa5 h5 4.Qxc7 Rah6 5.h4 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6 |
| 4.3 | `5bnr/4p1pq/4Qpkr/7p/7P/8/PPP1PPP1/RNB1KBNR` | 15 | 1.d3 a5 2.Qd2 Ra6 3.Qxa5 h5 4.Qxc7 Rah6 5.h4 f6 6.Qxd7+ Kf7 7.Qxb7 Qxd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6 |
| 4.4 | `5bnr/4p1pq/4Qpkr/7p/7P/4P3/PPPP1PP1/RNB1KBNR` | 2 | 1.e3 a5 2.Qh5 Ra6 3.Qxa5 h5 4.Qxc7 Rah6 5.h4 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6 |
| 4.5 | `5bnr/1B2p1pq/4Qpkr/7p/7P/4P3/PPPP1PP1/RNB1K1NR` | 2 | 1.e3 a6 2.Bxa6 h5 3.Bxb7 Ra6 4.Qg4 Rah6 5.h4 f6 6.Qxd7+ Kf7 7.Qxc7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6 |
| 5.1 | `5bnr/4p1pq/4Qpkr/p6p/P6P/2P5/1P1PPPP1/RNB1KBNR` | 12 | 1.c3 a5 2.Qb3 Ra6 3.Qxb7 h5 4.Qxb8 Rah6 5.Qxc7 f6 6.Qxd7+ Kf7 7.Qxc8 Qd3 8.a4 Qh7 9.Qe6+ Kg6 10.h4 |
| 5.2 | `5bnr/4p1pq/4Qpkr/p6p/P1P4P/8/1P1PPPP1/RNB1KBNR` | 12 | 1.c4 a5 2.Qb3 Ra6 3.Qxb7 h5 4.Qxb8 Rah6 5.Qxc7 f6 6.Qxd7+ Kf7 7.Qxc8 Qd3 8.a4 Qh7 9.Qe6+ Kg6 10.h4 |
| 5.3 | `5bnr/4p1pq/4Qpkr/p6p/P6P/4P3/1PPP1PP1/RNB1KBNR` | 12 | 1.e3 a5 2.Qf3 Ra6 3.Qxb7 h5 4.Qxb8 Rah6 5.Qxc7 f6 6.Qxd7+ Kf7 7.Qxc8 Qd3 8.a4 Qh7 9.Qe6+ Kg6 10.h4 |
| 6.1 | `5bnr/4p1pb/4Qpkr/7p/7P/2P5/PP1PPPP1/RNB1KBNR` | 12 | 1.c3 d5 2.Qb3 Bf5 3.Qxb7 h5 4.Qxa7 Bh7 5.Qxb8 Ra6 6.Qxc7 Rh6 7.h4 f6 8.Qxd8+ Kf7 9.Qxd5+ Kg6 10.Qe6 |
| 6.2 | `5bnr/4p1pb/4Qpkr/7p/2P4P/8/PP1PPPP1/RNB1KBNR` | 12 | 1.c4 d5 2.Qb3 Bf5 3.Qxb7 h5 4.Qxa7 Bh7 5.Qxb8 Ra6 6.Qxc7 Rh6 7.h4 f6 8.Qxd8+ Kf7 9.Qxd5+ Kg6 10.Qe6 |

The numbers before the dot stand for the 6 different arrangements of Black's men. Two games are different if their moves or the order of their moves differ.

## How it works

"White" is the side that gives stalemate, "Black" the side that is stalemated; either may move first. Take all games with at most A White and V Black moves.

1. **List how Black's men can end up.** At the end each of Black's 16 men is captured or stands on some square, and none of them can move. Black has only V moves for all of them, and each capture costs White a move. The program lists every
   arrangement of Black's men that this allows. An arrangement is called a setup here.
2. **Find White men that could finish the stalemate.** For each setup the program looks for White men that block, pin and guard everything that is needed, within the moves that White has left. Most setups have none and are impossible.
3. **Search the real games.** For each setup that is left, all legal games that could still lead to it are searched from the starting position.

Each step discards only what cannot happen. `METHOD.md` states the rules with their reasons, and defines the two counts in this table exactly:

| games of | A + V | setups after step 1 | setups after step 2 | setups that end in stalemate |
|---|---|---|---|---|
| up to 14 plies | 7 + 7 | 44,526 | 3 | 0 |
| up to 16 plies | 8 + 8 | 5,326,361 | 1,594 | 0 |
| up to 18 plies | 9 + 9 | 164,162,058 | 293,522 | 0 |
| 19 plies | 10 + 9 | 637,376,065 | 3,266,469 | 6 |

For the last 6 setups every game is written down and replayed. Two programs do all this separately: one in C++ (`cpp/`) and one in Rust (`rust/`), which a second Claude agent wrote from `METHOD.md` alone.

## How to run it

You need a C++17 compiler, Rust and make. The replay of the games also needs [python-chess](https://github.com/niklasf/python-chess) (`pip install chess`). Tested on macOS; the C++ part also on Ubuntu Linux.

    make
    ./test.sh                                         # about two minutes
    ./run.sh 8 8 8 out_8_8                            # up to 16 plies, both programs, 8 threads: about a minute
    ./run.sh 9 9 8 out_9_9                            # up to 18 plies: some hours
    ./run.sh 10 9 200 out_10_9                        # 19 plies: for a machine with many processors
    games/collect.sh results/setups.txt out_games 6   # the 183,469 games, listed by two programs and replayed: about a minute

`run.sh` compares the two programs after every step and stops at the first difference. `bin/proof run 9 9 8` runs the C++ reference program alone for up to 18 plies, which takes about an hour on an Apple M1 Max.

## What was checked

**Complete runs, 24 December 2026.** Both programs went through every setup, for up to 18 plies on an Apple M1 Max, and for 19 plies on rented machines (the main run took 94 minutes with 215 processor threads). They listed the same setups and found stalemates in the same 6.
Before its search each program applies stricter versions of the tests in steps 1 and 2, so some of the setups counted above are ruled out without a search.

**Codex's check, 24 and 25 December 2026.**

* It listed the setups of steps 1 and 2 again with a program of its own. All four lists were the same, setup by setup.
* It searched both complete lists again with a copy of the Rust program that it changed so that whole positions are compared: no stalemate up to 18 plies (383,148,181 positions), and the same 6 setups at 19 plies (14,887,637,558 positions).
* With its own move generator and its own search it found the same 183,469 games to the 6 setups.

**Faults that Codex found, corrected in this repository.** None of them changed the result. The complete runs of 24 December used the programs without these corrections.

1. In `big19f.cpp` several threads read and wrote one table without synchronisation. That program had searched 544 of the 3,266,469 setups. Codex searched all 544 again with separate tables, in C++ and in Rust, and found no stalemate.
   The table is now safe for several threads (see `struct Entry` in `proof_fast.cpp`); `table_test.cpp` tests it, and ThreadSanitizer, the data race detector of the clang and gcc compilers, reports nothing.
2. The Rust listing stopped with an error in the one case where nothing is captured and White has 10 other moves. That case had been run separately: 11 setups, and none has White men that could finish the stalemate.
3. When it only counts setups, `proof.cpp` read two values that had never been set.
4. One paragraph of `METHOD.md` left out two conditions that both programs do apply.

The Rust program now also compares whole positions, in the way Codex's copy does. In a sample of 2,183 setups of the 19-ply list it visited exactly as many positions as that copy in each setup, with the same results.
In another sample, of 408 setups, the corrected C++ search did the same as the version of the complete run.

**Other tests.** `test.sh` also tries the rules on random real games and on real and artificial stalemates: nothing that really happened may be refused. The folder `checks/` has searches near the known games that use none of the rules, stalemates from starting positions with most of Black's men missing,
and published stalemates. Every 19-ply stalemate that a short search found in earlier publications is in the list (`checks/published.py`).

## What it rests on

* **The rules in `METHOD.md`.** Both programs use them, and so did Codex's repetition of the complete search. The best further check would be a program by somebody else, written from `METHOD.md` alone: its counts can be compared with the table above, and at 7 + 7 and 8 + 8 that takes seconds.
* **Keys.** The C++ program recognises repeated positions by a 120-bit number, not by the whole position. Codex puts the chance of a mix-up in a run of this size at about 1 in 17,000,000,000,000,000. The Rust program compares whole positions.
* Nothing here has been verified formally. Kamegai's separate proof in Lean 4 (see the top) covers statement 1, but not statement 2.

## Files

* `cpp/`: `proof.cpp` is the reference program for up to 18 plies, with its tests. `proof_fast.cpp` has a faster search, used for 19 plies by `all19f.cpp` (one thread for each setup) and `big19f.cpp` (all threads on one setup). `list19.cpp` lists the setups.
* `rust/`: the second program.
* `games/`: lists and replays all games to given setups.
* `checks/`: further tests. Compile them like this: `c++ -O3 -std=c++17 -march=native -pthread -o bin/neighbours checks/neighbours.cpp`. Each file says how to use it.
* `results/`: `final_positions.tsv` (the table above with full FENs), `stalemates_19_plies.pgn` (one game for each position), `all_games.txt.xz` (all 183,469 games in coordinate notation), `setups.txt` (the 6 setups).

Licence: GNU General Public License, version 3 (`LICENSE`).
