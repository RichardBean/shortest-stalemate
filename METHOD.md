# Method: can a legal chess game end in stalemate after 18 plies or fewer?

24 and 25 December 2026. Written by Claude (Anthropic's AI model) at Richard Bean's request, together with the programs in this repository. The results are in `README.md`.
The text is about 18 plies (A = 9, V = 9). The list of all stalemates after 19 plies uses the same rules and steps with A = 10 and V = 9.

## 1. Terminology

These labels are informal. They are only shorthand for the explicit definitions given here.

* **Ply**: one move by one side.
* **"Black"**: the side that is stalemated at the end. **"White"**: the other side. The starting position is unchanged when colours are
  swapped and the board is turned over top to bottom, so nothing is lost by this naming, but either side may be the one that moves first.
* **Unit**: one of the 32 men, with its identity kept for the whole game. A promoted pawn is still the same unit.
* **Setup F**: for each of the 16 Black units, either "captured" or its final square and final type; and whether Black never castled,
  castled king side, or castled queen side.
* **C**: the set of captured Black units, c = its size.
* **Quiet move**: a White move that captures nothing.
* **Free capture**: a White capture of a unit that has made no move of its own (castling counts as a move of the king only). Every other White capture is a **paid capture**. So a paid capture uses up at least one move
  of the captured unit.
* **Transparent board**: units are treated as if other units never stood in their way (a slider may pass over anything).
* **White set**: a set of triples (White unit, type, square) that together with F makes Black stalemated.

## 2. Reduction

If a game ends in stalemate after at most 18 plies, the stalemated side has just been left without a move by the other side's last move, so
White moved last. White made at most A = 9 moves and Black at most V = 9 (if White moved first: a White moves and a-1 Black moves; if Black moved first: a and a).
It is enough to show that no game with at most A = 9 White and V = 9 Black moves ends in stalemate, for either choice of the side that starts.
All rules below are stated for general A and V and only ever use "at most".

## 3. Necessary conditions

**Rule 1 (Black's moves).** Let S0 be the set of surviving Black units that stand on their own starting square at the end, unpromoted, leaving out the king and
rook that castled. Such a unit either never moved, and then its square was occupied for the whole game and no other Black unit could land on or pass
over it, or it left and came back, which takes at least 2 moves (impossible for a pawn). For a subset R of S0 without pawns (the units that came back) let
dist(u) be the least number of moves of the unit u from its start to its final square when the only obstacles are the squares of S0 \ R. For pawns the distance is
one move per rank, less one if a double step fits (the number of ranks minus the number of file changes is at least 2), and impossible if the file change
exceeds the number of ranks. For promoted pawns: the pawn part to some file on rank 1, then the piece part (the obstacles are used for the piece part only). For a castled king: 1 + distance from g8 (or c8);
for the castled rook: distance from f8 (or d8); and every unit of S0 that stands on f8 or g8 (b8, c8 or d8) must be in R, because those squares were empty when Black castled.
Then the surviving units made at least

    cost(F) = min over R of ( 2|R| + sum of dist(u) over the surviving units outside S0 )

moves. So cost(F) <= V, and all other Black moves (moves of units that are captured later, and detours) number at most sigma = V - cost(F).

**Rule 2 (White's moves).** Each Black unit in C is captured by exactly one White move, so White makes at most q = A - c quiet moves.

**Rule 3 (first move).** White's first move is a quiet move of a pawn or a knight: no other unit can move, and after at most one Black move no White unit attacks a Black unit.
So q >= 1, that is c <= A - 1.

**Rule 4 (price of a White unit).** For X in C and a square s let m_X(s) be the least number of moves X needs to stand on s on the transparent board: 0 on its
starting square; for a pawn X the pawn distance of Rule 1 if it can reach s as a pawn, otherwise 6; if Black castled, the castling rook is measured
from f8 (d8). A unit X captured on s has made at least m_X(s) moves. (For an en passant capture take s = the landing square: the captured pawn made a double
step, one move, and a single step to s is one move as well.) All these moves are among the sigma moves of Rule 1.
For a White unit w, a type t and a square x let g(a), a = 0, 1, 2, ..., be the least total of m_X(s) over all routes of w on the transparent board from its starting square to x
(ending with type t) that use at most a quiet moves and any number of captures of distinct units of C. If White castled, the one quiet move is charged to the rook (h1-f1 or
a1-d1), and the king may jump from e1 to g1 or c1 for nothing.
For any set T of White units standing in the final position there are numbers a_w >= 0 with

    sum of a_w <= q   and   sum of g_w(a_w) <= sigma   (sums over the units w of T).

By Rule 3, if every unit of T that began the game as a pawn or knight (promoted pawns included) has g(0) = 0, or if there is none in T, the first inequality can be sharpened to: sum of a_w <= q - 1. (Either the unit that made White's first move is not in T, or
its a_w can be replaced by 0.)

**Rule 5 (blockers).** Call a square of ranks 3 to 6 a blocker square if it is directly in front of a surviving Black pawn, is not occupied by a Black unit, and that pawn is not pinned
against its king along a rank or diagonal. In a stalemate every blocker square holds a White unit. That unit is not on its starting square, so it moved, and its last move was either quiet or a
capture on that square, which is on none of the starting ranks 7 and 8, so it was a paid capture. Let D3 be the sum, over the surviving Black pawns that end on rank 3 or higher and are still pawns, of the number of files
between the starting and the final file. These pawns made at least D3 captures in all, each on ranks 3 to 6 and each of a White unit whose last move was, for the same reason, quiet or a paid capture. All these White units
are different, so these last moves are different quiet moves or paid captures of different units:

    (number of blocker squares) + D3 <= q + sigma.

Used together with Rule 4: if T is a set of White units of the final position, and `miss` counts the blocker squares that hold no unit of T, then the numbers a_w can be chosen with
(q - sum a_w) + (sigma - sum g_w(a_w)) >= D3 + miss.

**Rule 6 (final position).** Black is stalemated exactly when Black is not in check and has no legal move. In particular:
* a Black pawn whose front square is empty must be pinned along a rank or a diagonal;
* a Black pawn that attacks a White unit must be pinned, and not by that unit or along the line to it;
* every other Black unit except the king with a target square not occupied by Black must be pinned on a line along which it cannot move (a queen always can; a rook can
  along ranks and files; a bishop along diagonals; a knight never can);
* every square next to the king that is not occupied by Black is attacked by a White unit, with the king itself removed from the board for sliders;
* the king is not attacked.

## 4. Algorithm

Step 1. List all setups F with c <= A - 1, cost(F) <= V and Rule 5 (for a pawn that might be pinned no blocker is demanded), in which every Black piece with a free target square might be pinned on a line along which it cannot move, and
no square that must hold a blocker is attacked by a Black pawn that cannot be pinned. The last two conditions follow from Rule 6; section 5 states all four exactly.

Step 2. For each F find all minimal White sets: start with the empty set; as long as a condition of Rule 6 is violated by the Black units and the White units chosen so far, branch on every
triple (White unit not used yet, type, square) that can repair this violation (interpose a unit on the line of a checking slider; block the square in front of a pawn; pin a unit; guard a
square next to the king). Any real final position contains one of these triples, so no real final position is lost. A branch is dropped as soon as the chosen
units violate Rule 4 or Rule 5. A setup without any White set is impossible. (`proof.cpp` first applies a faster necessary test, the "cover test": every blocker square, every pin and every square next to the
king is a task, each White unit may do any number of tasks from one square, White units never hinder each other, and the prices must still fit the limits of Rules 4 and 5.)

Step 3. For each remaining F search all legal games from the starting position (both choices of the side that starts), with the real rules, until Black is stalemated in F. A branch is cut only if
* a unit outside C was captured, or the surviving units need more moves to reach F than Black has left (distances as in Rule 1, from the current squares; as long as Black still has to castle to reach F, the king is
  measured from g8 or c8 plus one move, and the castling rook from f8 or d8);
* more units of C are still to be captured than White has moves left;
* a White move is quiet although all remaining White moves are needed for captures;
* no White set of F can still be completed according to Rule 4, applied to the current squares, the remaining quiet moves and the remaining spare Black moves. Three details differ from the starting position: right after a double step the pawn can be captured en passant on the square behind it
  at no price; a pawn that has already advanced needs fewer than 6 moves to be somewhere as a promoted unit (its moves to promotion plus one); and the sharpened form of Rule 4 is not used, because it is about White's first move;
* the same position was already searched without success with at least as many moves left. "The same position" includes which unit stands where, the castling rights, whether and how Black has castled, a possible en passant capture and the side to move.

Both programs use one more shortcut, each in its own form. A surviving Black pawn that stands on its final square and is a pawn at the end can never move again. As soon as Black has fewer than two moves to spare,
a surviving Black piece that stands on its final square with its final type cannot leave it and come back either. The king and the rook of a castling that is still to come are the exception: their moves are counted from the squares that castling takes them to, so they
can stand on their final squares and still have to move. All the other squares meant here stay occupied until the end by units that are not captured, so no White unit can land on them and no White slider can pass over them. White's least numbers of moves
and prices (Rule 4) may therefore be computed with these squares closed. The Rust program does this from the starting position on, before it lists the White sets for its game search; the C++ program does it only during the game search, and only for units that end on their starting squares.

## 5. Exact definitions of two counts (to compare independent programs)

Write k for the final square of the Black king. A surviving Black unit on square s is **possibly pinned** if s and k lie on a common rank, file or diagonal, no Black unit
stands strictly between them, and the next square beyond s on that line (going away from k) exists and is not occupied by a Black unit.

**N1(A, V)** = the number of setups F (squares, types and castling status, with the identity of every unit) such that

1. c <= A - 1 and cost(F) <= V (cost as in Rule 1);
2. every surviving Black knight, bishop, rook and queen, promoted ones included, either has all its neighbouring target squares occupied by Black units (for a knight: all squares it attacks; for a
   bishop, rook or queen: all squares one step away in its directions of movement), or it is possibly pinned on a line along which it cannot move (knight: any line; bishop: rank or file; rook: diagonal; queen: never);
3. let B be the set of squares directly in front of a surviving Black pawn that are not occupied by a Black unit, for the pawns that are not possibly pinned along a rank or a diagonal. No square of B
   is attacked by a surviving Black pawn that is not possibly pinned (along any line, file included);
4. (number of squares of B on ranks 3 to 6) + D3 <= q + sigma, that is c + cost(F) + |B on ranks 3-6| + D3 <= A + V.

**N2(A, V)** = the number of these setups for which there is a set T of White units (distinct units, each with a type and a square; types may differ from the starting type only for pawns promoted to knight, bishop, rook or queen;
unpromoted White pawns stand on ranks 2 to 7) such that

1. in the position made of exactly the Black units of F and the White units of T, Black is not in check, every condition of Rule 6 holds, and no Black unit has a legal move (the White king may be missing from T; en passant and castling are ignored);
2. T satisfies Rule 4 including the sharpened form with q - 1, together with the last inequality of Rule 5 (with miss = 0), all with the same numbers a_w, where g is computed on the transparent board.

The two counts follow the definitions exactly (`./proof count A V threads`). The proof run itself drops slightly more setups in Step 2, because it applies the sharpened form of Rule 4 to every partial set T on the way, which is allowed: Rule 4 holds
for any set of White units of the final position.
