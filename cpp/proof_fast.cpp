// proof_fast.cpp: the same as proof.cpp with a faster game search (sets of White men that have become impossible are dropped for the rest of a line) and a table that several threads can share.
// Exhaustive check whether a legal chess game can end in stalemate when the stalemating side makes at most A moves and the other side
// at most V moves. A = V = 9 covers every game of up to 18 plies. "Rule n", "Step n" and the terms used here are explained in METHOD.md.
// "Black" is always the side that is stalemated; either side may move first.
//
// Written by Claude (Anthropic) at Richard Bean's request, 24 December 2026.
//
// Build:  clang++ -O3 -std=c++17 -mcpu=native -o proof proof.cpp          (g++ -O3 -std=c++17 -march=native -pthread also works)
// Use:    ./proof run A V threads [survivors.txt]     Steps 1 to 3; prints every stalemate found
//         ./proof count A V threads [list.txt]        the two counts N1(A, V) and N2(A, V) of METHOD.md, for comparison with other programs
//         ./proof plain A V threads [n]               Step 3 without Step 2, for all setups of Step 1 or a random one in n (slow, for small A and V)
//         ./proof perft                               move generator against published node counts
//         ./proof known                               three known 19-ply stalemates must be found with A = 10, V = 9
//         ./proof games seconds threads seed          every rule and every cut is tried on random real games
//         ./proof stalemates seconds threads seed     real stalemates (random variations of known ones) must pass Steps 1 and 2; Step 3 must find the short ones
//         ./proof tables seconds threads seed         distance and price tables against a second, plain computation
//         ./proof geometry seconds threads seed       artificial stalemates of all kinds must pass the geometry of Steps 1 and 2
#include <algorithm>
#include <atomic>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <functional>
#include <map>
#include <mutex>
#include <set>
#include <string>
#include <thread>
#include <vector>
using namespace std;
typedef uint64_t u64;
typedef uint32_t u32;

// =====================================================================================================================================
// 1. Board geometry. Squares are numbered a1 = 0, b1 = 1, ..., h8 = 63; sets of squares are 64-bit masks.
// =====================================================================================================================================
enum { P, N, B, R, Q, K, NONE };
static const char* LETTER = "PNBRQK";
static inline u64 bit(int s) { return 1ULL << s; }
static inline int popcount(u64 b) { return __builtin_popcountll(b); }
static inline int lowest(u64 b) { return __builtin_ctzll(b); }
static const u64 RANK1 = 0xFFULL, RANK8 = 0xFFULL << 56, FILE_A = 0x0101010101010101ULL, FILE_H = FILE_A << 7;
static u64 KNIGHT[64], KING[64], DIAG1[64], ORTH1[64];                  // squares a knight / king attacks; one-step diagonal and orthogonal neighbours
static u64 WPAWN[64], BPAWN[64];                                        // squares attacked by a White / Black pawn on s (WPAWN[s] is also: where a Black pawn attacking s stands)
static u64 BETWEEN[64][64], RAY[64][8];
static int8_t LINE[64][64];                                             // 0: not on a common line; 1: rank; 2: file; 3: diagonal
static int8_t BEYOND[64][64], DIR[64][64];                              // next square after b when walking from a to b (-1: off the board); direction a -> b
static const int DX[8] = {1, -1, 0, 0, 1, 1, -1, -1}, DY[8] = {0, 0, 1, -1, 1, -1, 1, -1};
static string sq2str(int s) { return string(1, char('a' + (s & 7))) + char('1' + (s >> 3)); }

static void initGeometry() {
  memset(DIR, -1, sizeof DIR); memset(BEYOND, -1, sizeof BEYOND);
  for (int a = 0; a < 64; a++) {
    int f = a & 7, r = a >> 3;
    for (int dx = -2; dx <= 2; dx++) for (int dy = -2; dy <= 2; dy++) if (dx * dx + dy * dy == 5) {
      int x = f + dx, y = r + dy; if (x >= 0 && x < 8 && y >= 0 && y < 8) KNIGHT[a] |= bit(y * 8 + x); }
    for (int dx = -1; dx <= 1; dx += 2) if (f + dx >= 0 && f + dx < 8) { if (r < 7) WPAWN[a] |= bit(a + 8 + dx); if (r > 0) BPAWN[a] |= bit(a - 8 + dx); }
    for (int d = 0; d < 8; d++) {
      u64 passed = 0;
      for (int x = f + DX[d], y = r + DY[d]; x >= 0 && x < 8 && y >= 0 && y < 8; x += DX[d], y += DY[d]) {
        int b = y * 8 + x, x2 = x + DX[d], y2 = y + DY[d];
        if (!passed) { KING[a] |= bit(b); (d < 4 ? ORTH1 : DIAG1)[a] |= bit(b); }
        BETWEEN[a][b] = passed; passed |= bit(b); RAY[a][d] |= bit(b); DIR[a][b] = d;
        LINE[a][b] = d >= 4 ? 3 : DY[d] == 0 ? 1 : 2;
        if (x2 >= 0 && x2 < 8 && y2 >= 0 && y2 < 8) BEYOND[a][b] = y2 * 8 + x2; } } } }

static inline u64 slide(int s, int d, u64 occ) {                        // squares reached from s in direction d, up to and including the first occupied one
  u64 r = RAY[s][d], b = r & occ; if (!b) return r;
  int stop = (d == 0 || d == 2 || d == 4 || d == 6) ? lowest(b) : 63 - __builtin_clzll(b);   // these four directions increase the square number
  return r & ~RAY[stop][d]; }
static inline u64 rookAtt(int s, u64 occ) { return slide(s, 0, occ) | slide(s, 1, occ) | slide(s, 2, occ) | slide(s, 3, occ); }
static inline u64 bishopAtt(int s, u64 occ) { return slide(s, 4, occ) | slide(s, 5, occ) | slide(s, 6, occ) | slide(s, 7, occ); }
static inline u64 attacks(int t, int s, u64 occ) {                      // attacks of a piece (not a pawn)
  switch (t) { case N: return KNIGHT[s]; case B: return bishopAtt(s, occ); case R: return rookAtt(s, occ); case Q: return rookAtt(s, occ) | bishopAtt(s, occ); case K: return KING[s]; }
  return 0; }
static inline bool slidesOn(int t, int line) { return t == Q || (t == R && line != 3) || (t == B && line == 3); }   // can this slider attack along such a line?

// =====================================================================================================================================
// 2. Positions and legal moves. Every man keeps its identity: units 0-15 are White (pawns a-h = 0-7, then Ra1 Nb1 Bc1 Qd1 Ke1 Bf1 Ng1 Rh1 = 8-15),
//    units 16-31 are Black in the same order. In all other sections a Black unit is called 0-15 as well.
// =====================================================================================================================================
static const int TYPE[16] = {P, P, P, P, P, P, P, P, R, N, B, Q, K, B, N, R};
static const int WHOME[16] = {8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7};
static const int BHOME[16] = {48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63};
enum { RA = 8, NB = 9, BC = 10, QD = 11, KE = 12, BF = 13, NG = 14, RH = 15 };
enum { DOUBLE = 1, EN_PASSANT = 2, CASTLE_K = 4, CASTLE_Q = 8 };         // move flags
enum { WK = 1, WQ = 2, BK = 4, BQ = 8, B_DID_K = 16, B_DID_Q = 32 };      // castling rights, and whether Black has castled
struct Move { uint8_t from, to, promo, flag; };
static string mv2str(const Move& m) { string s = sq2str(m.from) + sq2str(m.to); if (m.promo) s += char(LETTER[m.promo] + 32); return s; }

struct Pos {
  u64 bb[2][6], occ[2]; int8_t unit[64], sq[32]; uint8_t ty[32], stm, cr; int8_t ep;   // stm: side to move, 0 White, 1 Black; ep: en passant square or -1
  void put(int u, int t, int s) { int c = u >> 4; bb[c][t] |= bit(s); occ[c] |= bit(s); unit[s] = u; sq[u] = s; ty[u] = t; }
  void take(int s) { int u = unit[s], c = u >> 4; bb[c][ty[u]] &= ~bit(s); occ[c] &= ~bit(s); unit[s] = -1; sq[u] = -1; }
  void clear() { memset(this, 0, sizeof *this); memset(unit, -1, sizeof unit); memset(sq, -1, sizeof sq); ep = -1; }
  void init(int first) { clear(); for (int i = 0; i < 16; i++) { put(i, TYPE[i], WHOME[i]); put(16 + i, TYPE[i], BHOME[i]); } stm = first; cr = WK | WQ | BK | BQ; }
  bool attacked(int s, int by, u64 all) const {
    if ((by == 0 ? BPAWN[s] : WPAWN[s]) & bb[by][P]) return true;
    if ((KNIGHT[s] & bb[by][N]) || (KING[s] & bb[by][K])) return true;
    return (rookAtt(s, all) & (bb[by][R] | bb[by][Q])) || (bishopAtt(s, all) & (bb[by][B] | bb[by][Q])); }
  bool inCheck(int c) const { return attacked(lowest(bb[c][K]), c ^ 1, occ[0] | occ[1]); }
  void make(const Move& m) {
    int u = unit[m.from], t = ty[u], c = stm; take(m.from);
    if (m.flag & EN_PASSANT) take(c == 0 ? m.to - 8 : m.to + 8); else if (unit[m.to] >= 0) take(m.to);
    put(u, m.promo ? m.promo : t, m.to);
    if (m.flag & CASTLE_K) { int r = unit[m.from + 3]; take(m.from + 3); put(r, R, m.from + 1); }
    if (m.flag & CASTLE_Q) { int r = unit[m.from - 4]; take(m.from - 4); put(r, R, m.from - 1); }
    if (c == 1 && (m.flag & CASTLE_K)) cr |= B_DID_K; if (c == 1 && (m.flag & CASTLE_Q)) cr |= B_DID_Q;
    for (int s : {(int)m.from, (int)m.to}) { if (s == 4) cr &= ~(WK | WQ); if (s == 60) cr &= ~(BK | BQ); if (s == 7) cr &= ~WK; if (s == 0) cr &= ~WQ; if (s == 63) cr &= ~BK; if (s == 56) cr &= ~BQ; }
    ep = (m.flag & DOUBLE) ? (m.from + m.to) / 2 : -1; stm ^= 1; }
  int legal(Move* L) const {
    int n = 0, c = stm, by = c ^ 1; u64 own = occ[c], opp = occ[by], all = own | opp;
    auto add = [&](int f, int t, int promo, int flag) {                  // keep the move if the own king is not attacked afterwards
      u64 captured = opp & bit(t), after = (all & ~bit(f)) | bit(t); if (flag & EN_PASSANT) { captured = bit(c == 0 ? t - 8 : t + 8); after &= ~captured; }
      int k = ty[unit[f]] == K ? t : lowest(bb[c][K]); u64 left = ~captured;
      if (((by == 0 ? BPAWN[k] : WPAWN[k]) & bb[by][P] & left) || (KNIGHT[k] & bb[by][N] & left) || (KING[k] & bb[by][K])) return;
      u64 rq = (bb[by][R] | bb[by][Q]) & left, bq = (bb[by][B] | bb[by][Q]) & left;
      if ((rq && (rookAtt(k, after) & rq)) || (bq && (bishopAtt(k, after) & bq))) return;
      L[n++] = {(uint8_t)f, (uint8_t)t, (uint8_t)promo, (uint8_t)flag}; };
    auto addPawn = [&](int f, int t, int flag) { if (t >= 56 || t < 8) { for (int p : {Q, R, B, N}) add(f, t, p, flag); } else add(f, t, 0, flag); };
    int up = c == 0 ? 8 : -8, startRank = c == 0 ? 1 : 6;
    for (u64 x = bb[c][P]; x; x &= x - 1) { int s = lowest(x);
      if (!(all >> (s + up) & 1)) { addPawn(s, s + up, 0); if ((s >> 3) == startRank && !(all >> (s + 2 * up) & 1)) add(s, s + 2 * up, 0, DOUBLE); }
      u64 a = c == 0 ? WPAWN[s] : BPAWN[s]; for (u64 y = a & opp; y; y &= y - 1) addPawn(s, lowest(y), 0);
      if (ep >= 0 && (a >> ep & 1)) add(s, ep, 0, EN_PASSANT); }
    for (int t = N; t <= K; t++) for (u64 x = bb[c][t]; x; x &= x - 1) { int s = lowest(x); for (u64 y = attacks(t, s, all) & ~own; y; y &= y - 1) add(s, lowest(y), 0, 0); }
    int k = c == 0 ? 4 : 60;
    if ((cr & (c == 0 ? WK : BK)) && !(all & (bit(k + 1) | bit(k + 2))) && !attacked(k, by, all) && !attacked(k + 1, by, all)) add(k, k + 2, 0, CASTLE_K);
    if ((cr & (c == 0 ? WQ : BQ)) && !(all & (bit(k - 1) | bit(k - 2) | bit(k - 3))) && !attacked(k, by, all) && !attacked(k - 1, by, all)) add(k, k - 2, 0, CASTLE_Q);
    return n; }
  bool stalemated() const { Move L[256]; return !inCheck(stm) && legal(L) == 0; }
  string fen() const { string r; for (int y = 7; y >= 0; y--) { int e = 0; for (int x = 0; x < 8; x++) { int u = unit[y * 8 + x]; if (u < 0) { e++; continue; } if (e) r += char('0' + e); e = 0; r += u < 16 ? LETTER[ty[u]] : char(LETTER[ty[u]] + 32); }
      if (e) r += char('0' + e); if (y) r += '/'; } return r + (stm ? " b" : " w"); }
};

// =====================================================================================================================================
// 3. Final setups of Black and the least number of moves to reach them (Rule 1)
// =====================================================================================================================================
static const int FAR = 60;                                              // "impossible"
struct Setup { int8_t castled; int8_t at[16]; uint8_t ty[16]; };         // castled: 0 no, 1 king side, 2 queen side; at: final square, -1 = captured
static uint8_t FREE_DIST[6][64][64];                                    // moves of a piece on an empty board

static int distance(int t, int from, int to, u64 obstacles) {            // moves of a piece when only the given squares are blocked
  if (from == to) return 0; u64 seen = bit(from), front = seen;
  for (int n = 1; front; n++) { u64 next = 0; for (u64 x = front; x; x &= x - 1) next |= attacks(t, lowest(x), obstacles);
    next &= ~seen & ~obstacles; if (next >> to & 1) return n; seen |= next; front = next; }
  return FAR; }
static inline int pawnMoves(int file, int to) {                         // Black pawn from rank 7 to a square, still a pawn (or just arrived on rank 1)
  int ranks = 6 - (to >> 3), files = abs((to & 7) - file); if (ranks < 0 || files > ranks) return FAR; return ranks - (ranks - files >= 2 ? 1 : 0); }
static inline int origin(int castled, int u) {                          // the castling move itself is charged to the king
  if (castled == 1) { if (u == KE) return 62; if (u == RH) return 61; } if (castled == 2) { if (u == KE) return 58; if (u == RA) return 59; } return BHOME[u]; }
static int unitMoves(const Setup& F, int u, u64 obstacles) {
  int s = F.at[u], t = F.ty[u];
  if (u < 8) { if (t == P) return pawnMoves(u, s); int best = FAR; for (int f = 0; f < 8; f++) if (pawnMoves(u, f) < FAR) best = min(best, pawnMoves(u, f) + distance(t, f, s, obstacles)); return best; }
  int o = origin(F.castled, u); return distance(t, o, s, obstacles & ~bit(o)) + (u == KE && F.castled ? 1 : 0); }
static bool castler(int castled, int u) { return castled && (u == KE || u == (castled == 1 ? RH : RA)); }
static u64 homeSquares(const Setup& F) {                                // S0: units that end unpromoted on their starting square, castled king and rook left out
  u64 h = 0; for (int u = 0; u < 16; u++) if (F.at[u] == BHOME[u] && F.ty[u] == TYPE[u] && !castler(F.castled, u)) h |= bit(BHOME[u]); return h; }
static int cost(const Setup& F, int limit) {                            // cost(F), exact when it is at most limit; otherwise some number above limit
  u64 home = homeSquares(F), path = F.castled == 1 ? bit(61) | bit(62) : F.castled == 2 ? bit(57) | bit(58) | bit(59) : 0, forced = home & path;
  auto total = [&](u64 obstacles) { int t = 0; for (int u = 0; u < 16; u++) if (F.at[u] >= 0 && !(home >> F.at[u] & 1 && F.at[u] == BHOME[u])) t += min(FAR, unitMoves(F, u, obstacles)); return t; };
  int fixedPart = 2 * popcount(forced), base = total(0) + fixedPart; if (base > limit) return base;
  int best = total(home & ~forced) + fixedPart;
  function<void(u64, u64, int)> comeBack = [&](u64 choice, u64 gone, int k) {   // k further units left and came back; pawns cannot
    if (base + 2 * (k + 1) >= best || fixedPart + 2 * (k + 1) > limit) return;
    for (u64 x = choice; x; x &= x - 1) { u64 b = x & -x, g = gone | b; best = min(best, total(home & ~forced & ~g) + fixedPart + 2 * (k + 1)); comeBack(x & (x - 1), g, k + 1); } };
  comeBack(home & ~forced & RANK8, 0, 0); return best; }

static inline u64 exits(int t, int s) { return t == N ? KNIGHT[s] : t == B ? DIAG1[s] : t == R ? ORTH1[s] : KING[s]; }   // first squares a piece can move to
static inline int possiblePin(int k, int s, u64 black) {                // line on which a Black unit on s might be pinned to its king on k; 0 if none
  int l = LINE[k][s], b = BEYOND[k][s]; return l && !(BETWEEN[k][s] & black) && b >= 0 && !(black >> b & 1) ? l : 0; }
static inline bool frozenByPin(int t, int line) { return t == N ? line != 0 : t == B ? (line == 1 || line == 2) : t == R ? line == 3 : false; }

// =====================================================================================================================================
// 4. Step 1: list every setup F counted by N1(A, V) (METHOD.md, section 5)
// =====================================================================================================================================
static int A_MOVES = 9, V_MOVES = 9;                                    // A and V
struct Info { Setup F; int cost, c, q, spare, E, k, D3, cap15; u64 black, pawns; };   // facts shared by the later steps; q: quiet moves; spare: sigma; E = q + sigma
static inline int drop12(unsigned m) { return (m & 0xFFF) | (m >> 13 << 12); }   // set of captured units as a 15-bit number (the king cannot be captured)
static const u64 RANKS3TO6 = 0x0000FFFFFFFF0000ULL;
static inline int filesFor(int u, int t, int s) { return t == P && s >= 16 ? abs((s & 7) - u) : 0; }   // a unit's part of D3 (Rule 5): files crossed by a pawn that ends on rank 3 or higher

static bool listed(const Setup& F, int A, int V, Info& I) {             // the definition of N1, checked from scratch
  I.F = F; I.c = 0; I.black = I.pawns = 0; I.D3 = 0; I.k = F.at[KE]; unsigned cap = 0;
  for (int u = 0; u < 16; u++) if (F.at[u] < 0) { I.c++; cap |= 1u << u; } else { I.black |= bit(F.at[u]); if (F.ty[u] == P) I.pawns |= bit(F.at[u]); }
  I.cap15 = drop12(cap); if (I.c > A - 1) return false;
  u64 blockers = 0, hit = 0;                                             // blocker squares; squares attacked by pawns that cannot be pinned
  for (int u = 0; u < 16; u++) { int s = F.at[u], t = F.ty[u]; if (s < 0 || u == KE) continue; int pin = possiblePin(I.k, s, I.black);
    if (t != P) { if ((exits(t, s) & ~I.black) && !frozenByPin(t, pin)) return false; continue; }
    if (!(I.black >> (s - 8) & 1) && pin != 1 && pin != 3) blockers |= bit(s - 8);
    if (!pin) hit |= BPAWN[s]; I.D3 += filesFor(u, t, s); }
  if (blockers & hit) return false;
  int limit = min(V, A + V - I.c - popcount(blockers & RANKS3TO6) - I.D3); if (limit < 0) return false;
  I.cost = cost(F, limit); if (I.cost > limit) return false;
  I.q = A - I.c; I.spare = V - I.cost; I.E = I.q + I.spare; return true; }

struct Option { uint8_t ty, sq, moves, files; };                         // a final type and square of a unit, its least moves on an empty board, files for D3
static vector<Option> OPTIONS[3][16], FILLERS[3][16][64];                // by castling status and unit (and square), cheapest first
static void initOptions() {
  for (int cv = 0; cv < 3; cv++) for (int u = 0; u < 16; u++) { auto& o = OPTIONS[cv][u]; Setup F; F.castled = cv; o.clear();
    for (int t = P; t <= K; t++) if (t == TYPE[u] || (u < 8 && t >= N && t <= Q)) for (int s = 0; s < 64; s++) {
      if (t == P && (s < 8 || s >= 56)) continue; F.at[u] = s; F.ty[u] = t; int m = unitMoves(F, u, 0);
      if (m <= V_MOVES) o.push_back({(uint8_t)t, (uint8_t)s, (uint8_t)m, (uint8_t)filesFor(u, t, s)}); }
    stable_sort(o.begin(), o.end(), [](const Option& a, const Option& b) { return a.moves < b.moves; });
    for (int s = 0; s < 64; s++) FILLERS[cv][u][s].clear(); for (auto& x : o) FILLERS[cv][u][x.sq].push_back(x); } }

struct Node {                                                           // partial setup
  u64 black, must, never, hit, blockers;                                // placed units; squares Black has to occupy; squares Black must leave empty; see listed()
  Setup F; uint16_t open, byPin; int8_t left, captured, nBlock, D3; };   // open: units not decided yet; byPin: pieces assumed to be pinned; left: Black moves left
struct Lister {
  vector<Node>* pieces = nullptr; int splitAt = 0; function<void(const Setup&)> found; const Setup* only = nullptr;   // only: tests, follow this setup alone
  static int order[15];
  static int budget(const Node& s) { return min<int>(s.left, A_MOVES + V_MOVES - s.captured - (V_MOVES - s.left) - s.nBlock - s.D3); }   // moves left for further units
  void place(const Node& s0, int u, const Option& o) {
    if ((s0.black | s0.never) >> o.sq & 1) return; if (only && (only->at[u] != o.sq || only->ty[u] != o.ty)) return;
    Node s = s0; int q = o.sq; s.black |= bit(q); s.must |= bit(q); s.left -= o.moves; s.D3 += o.files; s.open &= ~(1u << u); s.F.at[u] = q; s.F.ty[u] = o.ty; if (budget(s) < 0) return;
    int pin = possiblePin(s.F.at[KE], q, s.must);
    if (o.ty == P) { int front = q - 8; if (!pin) { s.hit |= BPAWN[q]; if (s.hit & s.blockers) return; }
      if (!(s.never >> front & 1)) { Node t = s; t.must |= bit(front); go(t); }                         // the pawn stands behind a Black unit
      if (!(s.must >> front & 1)) { Node t = s; t.never |= bit(front);                                  // it does not: blocked by White, or pinned
        if (pin != 1 && pin != 3) { if (!(t.blockers >> front & 1) && front >= 16) t.nBlock++; t.blockers |= bit(front); if ((t.hit & t.blockers) || budget(t) < 0) return; } go(t); }
      return; }
    u64 ex = exits(o.ty, q);
    if (!(ex & s.never)) { Node t = s; t.must |= ex; go(t); }                                            // every exit is occupied by Black
    if (frozenByPin(o.ty, pin)) { Node t = s; t.never |= BETWEEN[s.F.at[KE]][q] | bit(BEYOND[s.F.at[KE]][q]); t.byPin |= 1u << u; go(t); } }   // or the piece is pinned
  void go(const Node& s) {
    if (pieces && popcount(s.open) <= splitAt) { pieces->push_back(s); return; }
    if (s.must & s.never) return; u64 pending = s.must & ~s.black; int cv = s.F.castled;
    if (pending) {                                                      // branch on the unit that fills the hardest of these squares
      if (popcount(pending) > popcount(s.open)) return; int cap = budget(s), best = -1, bestN = 1 << 30, sum = 0;
      for (u64 x = pending; x; x &= x - 1) { int t = lowest(x), n = 0, least = FAR; for (unsigned y = s.open; y; y &= y - 1) for (auto& o : FILLERS[cv][__builtin_ctz(y)][t]) if (o.moves <= cap) { n++; least = min<int>(least, o.moves); }
        if (!n) return; sum += least; if (n < bestN) { bestN = n; best = t; } }
      if (sum > cap) return;
      for (unsigned y = s.open; y; y &= y - 1) { int u = __builtin_ctz(y); for (auto& o : FILLERS[cv][u][best]) if (o.moves <= cap) place(s, u, o); } return; }
    if (!s.open) { for (unsigned y = s.byPin; y; y &= y - 1) { int u = __builtin_ctz(y); if (!(exits(s.F.ty[u], s.F.at[u]) & ~s.black)) return; }   // counted in the other branch
      found(s.F); return; }
    int u = -1; for (int i : order) if (s.open >> i & 1) { u = i; break; }
    if (s.captured + 1 <= A_MOVES - 1 && !(only && only->at[u] >= 0)) { Node t = s; t.captured++; t.open &= ~(1u << u); t.F.at[u] = -1; t.F.ty[u] = TYPE[u]; if (budget(t) >= 0) go(t); }
    for (auto& o : OPTIONS[cv][u]) { if (o.moves > s.left) break; place(s, u, o); } }
  void start() { for (int cv = 0; cv < 3; cv++) for (auto& o : OPTIONS[cv][KE]) { if (only && (only->castled != cv || only->at[KE] != o.sq)) continue;
      Node s; memset(&s, 0, sizeof s); s.F.castled = cv; s.F.at[KE] = o.sq; s.F.ty[KE] = K; s.black = s.must = bit(o.sq); s.open = 0xFFFF & ~(1u << KE); s.left = V_MOVES - o.moves; go(s); } }
};
int Lister::order[15] = {QD, RA, RH, NB, NG, BC, BF, 3, 4, 2, 5, 1, 6, 0, 7};   // any order gives the same list

// =====================================================================================================================================
// 5. Prices of White units (Rule 4): g(a) for a = 0..7 quiet moves, packed as 8 nibbles, 15 = impossible. For a > 7 nothing is claimed (0).
// =====================================================================================================================================
static const int SETS = 32768, SLOTS = 48;                              // captured sets; 16 units with their own type + 8 pawns x 4 promoted types
static u32* ROUTE[3];                                                   // ROUTE[castled][((size_t)captured set * SLOTS + slot) * 64 + square]
static inline int slotOf(int w, int t) { return t == TYPE[w] ? w : 16 + 4 * w + (t - N); }
static inline int nibble(u32 v, int a) { return a > 7 ? 0 : v >> (4 * a) & 15; }
static inline u32 nibbleMin(u32 a, u32 b) { u32 r = 0; for (int i = 0; i < 32; i += 4) r |= min(a >> i & 15, b >> i & 15) << i; return r; }
static int feeding(int castled, int u, int s) {                          // m_X(s): moves a Black unit needs before it can be captured on s
  if (u >= 8) return min(15, (int)FREE_DIST[TYPE[u]][origin(castled, u)][s]); int m = pawnMoves(u, s); return m < FAR ? m : 6; }

static void buildRoutes(int cv, int w, int maxCaptured, const vector<int>& sets) {   // sets: captured sets ordered by size
  bool pawn = w < 8; int ns = pawn ? 5 * 64 : 64;                        // state = square, for promoted pawns type * 64 + square
  vector<vector<uint16_t>> quietFrom(ns), captureFrom(ns); int t0 = TYPE[w];
  if (pawn) {
    auto land = [&](vector<vector<uint16_t>>& T, int to, int from) { if (to >= 56) for (int t = N; t <= Q; t++) T[t * 64 + to].push_back(from); else T[to].push_back(from); };
    for (int s = 8; s < 56; s++) { land(quietFrom, s + 8, s); if (s < 16) land(quietFrom, s + 16, s); for (u64 a = WPAWN[s]; a; a &= a - 1) land(captureFrom, lowest(a), s); }
    for (int t = N; t <= Q; t++) for (int s = 0; s < 64; s++) for (u64 a = attacks(t, s, 0); a; a &= a - 1) { quietFrom[t * 64 + lowest(a)].push_back(t * 64 + s); captureFrom[t * 64 + lowest(a)].push_back(t * 64 + s); } }
  else for (int s = 0; s < 64; s++) for (u64 a = attacks(t0, s, 0); a; a &= a - 1) { quietFrom[lowest(a)].push_back(s); captureFrom[lowest(a)].push_back(s); }
  vector<uint8_t> val((size_t)SETS * 8 * ns, 15), step(ns); auto at = [&](int set, int a) { return &val[((size_t)set * 8 + a) * ns]; };
  at(0, 0)[WHOME[w]] = 0; if (w == KE) at(0, 0)[6] = at(0, 0)[2] = 0;                            // castling: the king's jump is free, the rook pays (h1-f1 and a1-d1 are ordinary rook moves here)
  static const int unitOf[15] = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15}; uint8_t m[15][64]; for (int i = 0; i < 15; i++) for (int s = 0; s < 64; s++) m[i][s] = feeding(cv, unitOf[i], s);
  for (int set : sets) for (int a = 0; a < 8; a++) { uint8_t* v = at(set, a);                    // v[s]: least feeding, exactly this set captured, at most a quiet moves
    if (a) { uint8_t* p = at(set, a - 1); for (int s = 0; s < ns; s++) { int x = min(v[s], p[s]); for (int y : quietFrom[s]) x = min<int>(x, p[y]); v[s] = x; } }
    if (popcount(set) == maxCaptured) continue; bool any = false; for (int s = 0; s < ns; s++) { int x = 15; for (int y : captureFrom[s]) x = min<int>(x, v[y]); step[s] = x; any |= x < 15; }
    if (any) for (int i = 0; i < 15; i++) if (!(set >> i & 1)) { uint8_t* z = at(set | 1 << i, a); for (int s = 0; s < ns; s++) z[s] = min<int>(z[s], step[s] + m[i][s & 63]); } }
  for (int t = pawn ? P : t0; t <= (pawn ? Q : t0); t++) for (int set : sets) {                  // allow any subset of the captured set
    u32* o = ROUTE[cv] + ((size_t)set * SLOTS + slotOf(w, t)) * 64; int base = pawn ? t * 64 : 0;
    for (int s = 0; s < 64; s++) { u32 x = 0; for (int a = 0; a < 8; a++) x |= (u32)min<int>(15, at(set, a)[base + s]) << (4 * a); o[s] = x; }
    for (int i = 0; i < 15; i++) if (set >> i & 1) { u32* q = ROUTE[cv] + ((size_t)(set ^ 1 << i) * SLOTS + slotOf(w, t)) * 64; for (int s = 0; s < 64; s++) o[s] = nibbleMin(o[s], q[s]); } } }
static void parallel(int threads, const function<void(int)>& f) { vector<thread> th; for (int i = 0; i < threads; i++) th.emplace_back(f, i); for (auto& t : th) t.join(); }
static void initRoutes(int threads, int maxCaptured) {
  vector<int> sets; for (int n = 0; n <= maxCaptured; n++) for (int s = 0; s < SETS; s++) if (popcount(s) == n) sets.push_back(s);
  for (int cv = 0; cv < 3; cv++) if (!ROUTE[cv]) { size_t n = (size_t)SETS * SLOTS * 64; ROUTE[cv] = (u32*)malloc(n * 4); memset(ROUTE[cv], 0xFF, n * 4); }
  atomic<int> next{0}; parallel(threads, [&](int) { for (int j; (j = next++) < 48;) buildRoutes(j / 16, j % 16, maxCaptured, sets); }); }
struct Price {                                                          // prices for one setup
  const u32* g; int q, spare, E;
  void init(const Info& I) { g = ROUTE[I.F.castled] + (size_t)I.cap15 * SLOTS * 64; freeOfCharge = !ROUTE[0]; q = I.q; spare = I.spare; E = I.E; }
  bool freeOfCharge = false;                                              // tests only: geometry without any limit on moves
  u32 vec(int w, int t, int s) const { return freeOfCharge ? 0 : g[slotOf(w, t) * 64 + s]; }
  int least(int w, int t, int s) const { u32 v = vec(w, t, s); int b = q > 7 ? 8 : 99; for (int a = 0; a <= min(q, 7); a++) { int f = v >> (4 * a) & 15; if (f <= spare) b = min(b, a + f); } return b; } };   // least a + g(a)

// =====================================================================================================================================
// 6. Step 2: the White sets of a setup
// =====================================================================================================================================
struct Man { int8_t w, t, sq; };                                        // White unit w stands on sq as a man of type t
struct WhiteSet { int n = 0; Man m[16]; };
static inline u64 behind(int k, int q, u64 black) { return slide(q, DIR[k][q], black) & ~black; }   // squares from which a White slider could pin the unit on q to the king on k
static inline u64 freePawnHits(const Info& I) { u64 h = 0; for (u64 x = I.pawns; x; x &= x - 1) { int s = lowest(x); if (!possiblePin(I.k, s, I.black)) h |= BPAWN[s]; } return h; }   // no White unit can stand there

static bool standsOn(const Pos& p, int w, int t, int s) { int u = p.unit[s]; return u >= 0 && u < 16 && p.ty[u] == t && (w == 16 ? u < 8 : u == w); }   // tests only: is this man (w = 16: some pawn) really there?

// 6a. Cover test: a fast necessary condition. Every task (occupy a blocker square, pin a piece, block or pin a pawn, guard a square next to the king) has to be done by
//     some White unit. Here White units never hinder each other and each unit is used at most once. By Rules 3 to 5 the prices a + g(a) add up to at most
//     E - max(D3, 1 if no pawn or knight with a positive price is used), and each blocker square needs a unit of its own with price at least 1.
struct CoverTest {
  struct Cand { int8_t w, t, sq, price; uint16_t tasks; bool checks; };   // w = 16: some promoted pawn; checks: attacks the king unless a unit is interposed
  const Info* I; vector<Cand> cand; vector<int> byTask[16]; int order[16], n; unsigned forFree; bool byDefinition = false; const Pos* only = nullptr;   // byDefinition: see countN2; only: tests, use the White men of this position alone
  bool search(unsigned left, unsigned used, int spent, bool pawnOrKnight, u64 white) {
    if (!left) return spent + max(pawnOrKnight || byDefinition ? 0 : 1, I->D3) <= I->E; int money = I->E - spent - I->D3; if (money < 0) return false;
    int task = -1; for (int i = 0; i < n; i++) if (left >> order[i] & 1) { task = order[i]; break; }
    for (int id : byTask[task]) { const Cand& c = cand[id]; if (c.price > money) break; if ((c.w < 16 && (used >> c.w & 1)) || (white >> c.sq & 1)) continue;
      unsigned rest = left & ~c.tasks; if (c.price == money && (rest & ~forFree)) continue;
      if (c.checks && !rest) { u64 b = BETWEEN[c.sq][I->k]; if (!(b & white) && !(b & (RANK1 | RANK1 << 8 | RANK8 | RANK8 >> 8)) && c.price + 1 > money) continue; }   // the interposed unit is on ranks 3-6 and costs at least 1
      if (search(rest, used | (c.w < 16 ? 1u << c.w : 0), spent + c.price, pawnOrKnight || (c.price > 0 && (c.t == P || c.w == NB || c.w == NG || c.w == 16)), white | bit(c.sq))) return true; }
    return false; }
  bool possible(const Info& info) {
    I = &info; const u64 black = I->black, noKing = black & ~bit(I->k); const int k = I->k; uint16_t cover[6][64]; memset(cover, 0, sizeof cover); n = 0; int nBlock = 0; u64 blockSq = 0;
    auto pinners = [&](int q, int line, uint16_t b) { for (u64 r = behind(k, q, black); r; r &= r - 1) for (int t = B; t <= Q; t++) if (slidesOn(t, line)) cover[t][lowest(r)] |= b; };
    for (int u = 0; u < 16 && n < 16; u++) { int s = I->F.at[u], t = I->F.ty[u]; if (s < 0 || u == KE) continue; int pin = possiblePin(k, s, black); uint16_t b = 1u << n;
      if (t != P) { if (exits(t, s) & ~black) { pinners(s, pin, b); n++; } continue; }
      if (black >> (s - 8) & 1) continue; for (int x = P; x <= K; x++) cover[x][s - 8] |= b;
      if (pin == 1 || pin == 3) pinners(s, pin, b); else if (s >= 24) { nBlock++; blockSq |= bit(s - 8); } n++; }
    for (u64 z = KING[k] & ~black; z && n < 16; z &= z - 1) { int s = lowest(z); uint16_t b = 1u << n++; u64 ra = rookAtt(s, noKing), ba = bishopAtt(s, noKing);
      for (u64 r = ra | ba; r; r &= r - 1) { int y = lowest(r); cover[Q][y] |= b; cover[ra >> y & 1 ? R : B][y] |= b; }
      for (u64 r = KNIGHT[s]; r; r &= r - 1) cover[N][lowest(r)] |= b; for (u64 r = BPAWN[s]; r; r &= r - 1) cover[P][lowest(r)] |= b; for (u64 r = KING[s]; r; r &= r - 1) cover[K][lowest(r)] |= b; }
    int money = I->E - I->D3 - max(0, nBlock - 1); if (money < 0) return false; Price pr; pr.init(*I); cand.clear(); forFree = 0; for (auto& l : byTask) l.clear();
    const u64 no = black | freePawnHits(*I), rookLines = rookAtt(k, black), bishopLines = bishopAtt(k, black);
    auto add = [&](int w, int t, int s, int price) { if (only && !standsOn(*only, w, t, s)) return; if (price > ((blockSq >> s & 1) || !nBlock ? money : money - 1)) return;
      bool checks = (t == Q && ((rookLines | bishopLines) >> s & 1)) || (t == R && (rookLines >> s & 1)) || (t == B && (bishopLines >> s & 1)); if (checks && !BETWEEN[s][k]) return;
      cand.push_back({(int8_t)w, (int8_t)t, (int8_t)s, (int8_t)price, cover[t][s], checks}); if (price == 0) forFree |= cover[t][s]; };
    for (int w = 0; w < 16; w++) { int t = TYPE[w]; u64 bad = no | (t == P ? BPAWN[k] : t == N ? KNIGHT[k] : t == K ? KING[k] : 0); for (int s = 0; s < 64; s++) if (cover[t][s] && !(bad >> s & 1)) add(w, t, s, pr.least(w, t, s)); }
    if (money >= 3) for (int t = N; t <= Q; t++) { u64 bad = no | (t == N ? KNIGHT[k] : 0); for (int s = 0; s < 64; s++) if (cover[t][s] && !(bad >> s & 1)) { int p = 99; for (int w = 0; w < 8; w++) p = min(p, pr.least(w, t, s)); add(16, t, s, p); } }
    sort(cand.begin(), cand.end(), [](const Cand& a, const Cand& b) { return a.price != b.price ? a.price < b.price : popcount(a.tasks) > popcount(b.tasks); });
    unsigned all = 0, full = (1u << n) - 1; for (size_t i = 0; i < cand.size(); i++) { all |= cand[i].tasks; for (unsigned m = cand[i].tasks; m; m &= m - 1) byTask[__builtin_ctz(m)].push_back(i); } if ((all & full) != full) return false;
    for (int i = 0; i < n; i++) order[i] = i; sort(order, order + n, [&](int a, int b) { return byTask[a].size() < byTask[b].size(); });
    return search(full, 0, 0, false, 0); }
};

// 6b. Exact geometry. Starting from the empty set, find a condition of Rule 6 that the Black units and the White units chosen so far violate, and branch on every White unit
//     and square that can repair it. Any real stalemate contains one of these men, so every real stalemate contains one of the sets found here.
struct Completer {
  const Info* I; const Pos* only = nullptr; Price pr; u64 forbidden; vector<WhiteSet> out; size_t limit; bool cut, byDefinition = false; long long calls;   // only: tests, use the White men of this position alone; byDefinition: see countN2
  // Rules 3 to 5 for the men of T; missing = blocker squares that still need a further White unit; firstMove = use the sharpened form of Rule 4
  bool affordable(const WhiteSet& T, int missing, bool firstMove) const {
    int q = I->q, best[24]; bool pawnOrKnight = false; for (int a = 0; a <= q; a++) best[a] = 0;   // best[a]: least total feeding with at most a quiet moves
    for (int i = 0; i < T.n; i++) { const Man& m = T.m[i]; u32 v = pr.vec(m.w, m.t, m.sq); if (nibble(v, 0) == 0) continue; if (m.w < 8 || m.w == NB || m.w == NG) pawnOrKnight = true;
      int nb[24]; for (int a = 0; a <= q; a++) { nb[a] = 99; for (int b = 0; b <= a; b++) nb[a] = min(nb[a], best[a - b] + nibble(v, b)); } memcpy(best, nb, sizeof(int) * (q + 1)); }
    for (int a = 0; a + (pawnOrKnight || !firstMove ? 0 : 1) <= q; a++) if (best[a] <= I->spare && (q - a) + (I->spare - best[a]) >= I->D3 + missing) return true;
    return false; }
  template <class Fn> void men(int s, u64 all, unsigned used, Fn use) {   // every White man that could stand on s
    if ((all | forbidden) >> s & 1) return;
    auto offer = [&](int w, int t) { if (only && !standsOn(*only, w, t, s)) return; if (pr.least(w, t, s) <= I->E) use(Man{(int8_t)w, (int8_t)t, (int8_t)s}); };
    for (int w = 0; w < 16; w++) if (!(used >> w & 1)) { offer(w, TYPE[w]); if (w < 8 && I->E >= 3) for (int t = N; t <= Q; t++) offer(w, t); } }
  static bool hits(const Man& m, int s, u64 occ) { if (m.t == P) return WPAWN[m.sq] >> s & 1; if (m.t == N) return KNIGHT[m.sq] >> s & 1; if (m.t == K) return KING[m.sq] >> s & 1;
    int l = LINE[m.sq][s]; return l && slidesOn(m.t, l) && !(BETWEEN[m.sq][s] & occ); }
  void extend(WhiteSet& T, unsigned used) {
    if (cut) return; calls++; const int k = I->k; const u64 black = I->black; u64 white = 0; for (int i = 0; i < T.n; i++) white |= bit(T.m[i].sq); const u64 all = black | white, noKing = all & ~bit(k);
    auto add = [&](const Man& m) { if (m.t == P ? WPAWN[m.sq] >> k & 1 : m.t == N ? KNIGHT[m.sq] >> k & 1 : m.t == K ? KING[m.sq] >> k & 1 : 0) return; T.m[T.n++] = m; extend(T, used | 1u << m.w); T.n--; };   // never in check
    int missing = 0; for (u64 x = I->pawns; x; x &= x - 1) { int s = lowest(x); if (s < 24 || (all >> (s - 8) & 1)) continue; int pin = possiblePin(k, s, black); if (pin && (BETWEEN[k][s] & white)) pin = 0; if (pin != 1 && pin != 3) missing++; }
    if (!affordable(T, missing, !byDefinition)) return;
    // state of a pin on the unit on s: 1 pinned by a man of T; 0 not yet, a pinner can still be added on the squares "from"; -1 impossible
    auto pinState = [&](int s, u64& from) { int l = LINE[k][s]; if (!l || (BETWEEN[k][s] & all)) return -1; u64 ray = slide(s, DIR[k][s], all), stop = ray & all; from = ray & ~all;
      if (stop & white) for (int i = 0; i < T.n; i++) if (T.m[i].sq == lowest(stop) && slidesOn(T.m[i].t, l)) return 1; return from ? 0 : -1; };
    auto addPinner = [&](int s, u64 from) { int l = LINE[k][s]; for (u64 r = from; r; r &= r - 1) men(lowest(r), all, used, [&](const Man& m) { if (slidesOn(m.t, l)) add(m); }); };
    // 1. a White slider attacks the king: a man must stand in between
    for (int i = 0; i < T.n; i++) if (T.m[i].t >= B && T.m[i].t <= Q && hits(T.m[i], k, all)) { for (u64 b = BETWEEN[T.m[i].sq][k]; b; b &= b - 1) men(lowest(b), all, used, add); return; }
    // 2. pawns that cannot be pinned along a rank or diagonal need a man in front (highest rank first)
    { int s = -1; for (u64 x = I->pawns; x; x &= x - 1) { int y = lowest(x), l = LINE[k][y]; u64 from; if (all >> (y - 8) & 1) continue; if ((l == 1 || l == 3) && pinState(y, from) >= 0) continue; if (s < 0 || (y >> 3) > (s >> 3)) s = y; }
      if (s >= 0) { men(s - 8, all, used, add); return; } }
    // 3. pieces with an exit must be pinned
    for (int u = 0; u < 16; u++) { int s = I->F.at[u], t = I->F.ty[u]; if (u == KE || s < 0 || t == P || !(exits(t, s) & ~black)) continue; if (!frozenByPin(t, LINE[k][s])) return; u64 from; int p = pinState(s, from); if (p < 0) return; if (p == 0) { addPinner(s, from); return; } }
    // 4. pawns that attack a White man must be pinned, and not along the line to it; pawns with a free square in front must be blocked or pinned
    for (u64 x = I->pawns; x; x &= x - 1) { int s = lowest(x); u64 hit = BPAWN[s] & white, from; bool open = !(all >> (s - 8) & 1); if (!open && !hit) continue; int l = LINE[k][s], p = l ? pinState(s, from) : -1;
      if (hit) { if (p < 0 || (l == 3 && BEYOND[k][s] >= 0 && (hit >> BEYOND[k][s] & 1))) return; if (p == 0) { addPinner(s, from & ~BPAWN[s]); return; } }
      if (open && !(p == 1 && l != 2)) { men(s - 8, all, used, add); if (p == 0 && l != 2) addPinner(s, from); return; } }
    // 5. squares next to the king must be guarded (the one with the fewest candidate squares first)
    { int s = -1, fewest = 1 << 30; for (u64 x = KING[k] & ~black; x; x &= x - 1) { int y = lowest(x); bool guarded = false; for (int i = 0; i < T.n && !guarded; i++) guarded = T.m[i].sq != y && hits(T.m[i], y, noKing); if (guarded) continue;
        int c = popcount((rookAtt(y, noKing) | bishopAtt(y, noKing)) & ~all) + popcount(KNIGHT[y] & ~all); if (c < fewest) { fewest = c; s = y; } }
      if (s >= 0) { u64 ra = rookAtt(s, noKing) & ~all, ba = bishopAtt(s, noKing) & ~all;
        for (u64 r = ra | ba; r; r &= r - 1) { int y = lowest(r), l = ra >> y & 1 ? 1 : 3; men(y, all, used, [&](const Man& m) { if (m.t >= B && m.t <= Q && slidesOn(m.t, l)) add(m); }); }
        for (u64 r = KNIGHT[s] & ~all; r; r &= r - 1) men(lowest(r), all, used, [&](const Man& m) { if (m.t == N) add(m); });
        for (u64 r = BPAWN[s] & ~all; r; r &= r - 1) men(lowest(r), all, used, [&](const Man& m) { if (m.t == P) add(m); });
        for (u64 r = KING[s] & ~all; r; r &= r - 1) men(lowest(r), all, used, [&](const Man& m) { if (m.t == K) add(m); });
        return; } }
    if (byDefinition && !affordable(T, 0, true)) {                       // the definition of N2 allows further men; a pawn or knight that made White's first move helps
      for (int s = 0; s < 64; s++) men(s, all, used, [&](const Man& m) { if ((m.w < 8 || m.w == NB || m.w == NG) && nibble(pr.vec(m.w, m.t, m.sq), 0)) add(m); }); return; }
    out.push_back(T); if (out.size() >= limit) cut = true; }
  bool run(const Info& info, size_t limit_) { I = &info; pr.init(info); forbidden = info.black | freePawnHits(info); limit = limit_; cut = false; calls = 0; out.clear(); WhiteSet T; extend(T, 0); return !out.empty(); }
};

// =====================================================================================================================================
// 7. Step 3: search of all legal games that end in one setup
// =====================================================================================================================================
static u64 KEY1[32][65][6], KEY2[32][65][6], AUX1[80], AUX2[80];        // random numbers for two independent 64-bit position keys
static u64 EMPTY_ATT[6][64], NEAR[6][64][8], PAWN_NEAR[64][8];           // squares within m moves of a piece / of a Black pawn (promotion included) on an empty board
static void initSearch() {
  u64 s = 0x9E3779B97F4A7C15ULL; auto rnd = [&] { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return s * 0x2545F4914F6CDD1DULL; };
  for (auto T : {KEY1, KEY2}) for (int u = 0; u < 32; u++) for (int q = 0; q < 65; q++) for (int t = 0; t < 6; t++) T[u][q][t] = rnd(); for (auto T : {AUX1, AUX2}) for (int i = 0; i < 80; i++) T[i] = rnd();
  for (int a = 0; a < 64; a++) for (int m = 0; m < 8; m++) {
    for (int t = N; t <= K; t++) { EMPTY_ATT[t][a] = attacks(t, a, 0); u64 b = 0; for (int q = 0; q < 64; q++) if (FREE_DIST[t][a][q] <= m) b |= bit(q); NEAR[t][a][m] = b; }
    u64 b = 0; int r = a >> 3, dbl = r == 6; for (int q = 0; q < 64; q++) { int ranks = r - (q >> 3), files = abs((q & 7) - (a & 7)); if (ranks >= 0 && files <= ranks && ranks - (dbl && ranks - files >= 2) <= m) b |= bit(q); }
    PAWN_NEAR[a][m] = m >= r - dbl + 1 ? ~0ULL : b; } }                  // one move more than the shortest way to promotion: anywhere

struct Searcher {
  static const int MAXT = 3072;                                         // 48 (unit, type) pairs x 64 squares
  Setup F; unsigned captured = 0; u64 home = 0; bool found = false, aborted = false; string game; long long nodes = 0, nodeLimit = 1LL << 62; int slack = 0; bool anyEnding = false;   // slack, anyEnding: tests only
  uint8_t free_[16][64], solid[16][64], freeP[16][64], solidP[16][64];   // moves from a square to the final square: empty board / home squares blocked; ...P: a pawn that still has to promote
  struct Target { int8_t w, t, sq; }; vector<Target> targets; struct Set { uint8_t n; uint16_t j[16]; }; vector<Set> sets; u64 solidAtt[6][64];
  // The table of positions that were searched without success. big19f lets several threads share one table without locks. rest: 56 further key bits and, in the low byte, 1 + the number of White moves left.
  // mixed = key XOR rest: when two threads write the same entry at the same time, a reader may get one word from each of them, and then mixed XOR rest does not give the key back and the entry is ignored
  // (R. M. Hyatt and T. Mann, A lock-less transposition table implementation for parallel search, ICGA Journal 25(1), 2002). Each word is atomic and is read once.
  struct Entry { atomic<u64> mixed{0}, rest{0}; }; vector<Entry> own; Entry* table = nullptr; u64 mask, salt, order = 0; atomic<bool>* stop = nullptr; vector<Move> line;
  bool searchedBefore(u64 k1, u64 k2, int w) const { const Entry& e = table[k1 & mask]; const u64 r = e.rest.load(memory_order_relaxed), m = e.mixed.load(memory_order_relaxed); return (m ^ r) == k1 && (r & ~255ULL) == k2 && (int)(r & 255) >= w + 1; }
  void remember(u64 k1, u64 k2, int w) { Entry& e = table[k1 & mask]; const u64 r = k2 | (u64)(w + 1); e.mixed.store(k1 ^ r, memory_order_relaxed); e.rest.store(r, memory_order_relaxed); }
  Searcher(int bits = 21) : own(bits ? 1ULL << bits : 0), mask((1ULL << bits) - 1) { table = own.data(); }

  void setup(const Setup& f, const vector<WhiteSet>& W, u64 id) {
    F = f; captured = 0; home = homeSquares(F); salt = (id + 1) * 0xD6E8FEB86659FD93ULL; found = aborted = false; nodes = 0; game = ""; line.clear();
    memset(free_, FAR, sizeof free_); memset(solid, FAR, sizeof solid); memset(freeP, FAR, sizeof freeP); memset(solidP, FAR, sizeof solidP);
    for (int u = 0; u < 16; u++) { int t = F.ty[u], x = F.at[u]; if (x < 0) { captured |= 1u << u; continue; }
      if (t == P) { for (int s = 8; s < 56; s++) { int ranks = (s >> 3) - (x >> 3), files = abs((s & 7) - (x & 7)); if (ranks >= 0 && files <= ranks) free_[u][s] = solid[u][s] = ranks - ((s >> 3) == 6 && ranks - files >= 2); } continue; }
      for (int s = 0; s < 64; s++) free_[u][s] = FREE_DIST[t][s][x];
      { u64 walls = home & ~bit(x), seen = bit(x), front = seen; solid[u][x] = 0; for (int n = 1; front; n++) { u64 next = 0; for (; front; front &= front - 1) next |= attacks(t, lowest(front), walls); next &= ~seen & ~walls; for (u64 y = next; y; y &= y - 1) solid[u][lowest(y)] = n; seen |= next; front = next; } }   // piece moves can be reversed
      if (u < 8) for (int s = 8; s < 56; s++) for (int f = 0; f < 8; f++) { int ranks = s >> 3, files = abs((s & 7) - f); if (files > ranks) continue; int m = ranks - (ranks == 6 && ranks - files >= 2); freeP[u][s] = min<int>(freeP[u][s], m + free_[u][f]); solidP[u][s] = min<int>(solidP[u][s], m + solid[u][f]); } }
    for (int t = N; t <= K; t++) for (int s = 0; s < 64; s++) solidAtt[t][s] = attacks(t, s, home) & ~home;
    targets.clear(); sets.clear(); for (auto& T : W) { Set z; z.n = T.n; for (int i = 0; i < T.n; i++) { size_t j = 0; while (j < targets.size() && !(targets[j].w == T.m[i].w && targets[j].t == T.m[i].t && targets[j].sq == T.m[i].sq)) j++; if (j == targets.size()) targets.push_back({T.m[i].w, T.m[i].t, T.m[i].sq}); z.j[i] = j; } sets.push_back(z); }
    if (targets.size() > MAXT) { fprintf(stderr, "too many targets\n"); exit(1); } }

  // Black: moves still needed by the surviving units; spare = moves left - moves needed. solidNow: the units that end at home are at home and can no longer afford to
  // leave and come back, so their squares are blocked from now on.
  bool blackPossible(const Pos& p, int movesLeft, int& spare, bool& solidNow) const {
    int need = 0, need2 = 0; bool atHome = true, toCastle = F.castled && !(p.cr & (F.castled == 1 ? B_DID_K : B_DID_Q)); int rook = F.castled == 1 ? RH : RA;
    if (toCastle && (!(p.cr & (F.castled == 1 ? BK : BQ)) || p.sq[16 + rook] != BHOME[rook])) return false;
    for (int u = 0; u < 16; u++) { if (captured >> u & 1) continue; int s = p.sq[16 + u], t = p.ty[16 + u]; if (s < 0) return false;
      if (toCastle && (u == KE || u == rook)) { int o = origin(F.castled, u); need += free_[u][o] + (u == KE); need2 += solid[u][o] + (u == KE); continue; }
      if (t == P && F.ty[u] != P) { need += freeP[u][s]; need2 += solidP[u][s]; continue; } if (t != F.ty[u]) return false;
      need += free_[u][s]; need2 += solid[u][s]; if (F.at[u] == BHOME[u] && (home >> F.at[u] & 1) && s != F.at[u]) atHome = false; }
    spare = movesLeft - need; solidNow = false; if (spare < 0) return false; if (spare < 2 && atHome) { spare = movesLeft - need2; solidNow = true; } return spare >= 0; }

  // White: can one of the White sets still be completed (Rule 4 from the current squares) with q quiet moves and the given number of spare Black moves?
  // alive: White sets that were still possible one move earlier; out: those possible now. A set that cannot be completed from a position cannot be completed after further moves either, so it is dropped for all that follows.
  bool whitePossible(const Pos& p, int q, int spare, bool solidNow, const vector<uint32_t>& alive, vector<uint32_t>& out) const {
    out.clear(); if (q > 7 || spare > 7) { out = alive; return true; } u64 prey[8] = {0};              // prey[m]: squares where a unit that is still to be captured can be after at most m moves
    for (unsigned z = captured; z; z &= z - 1) { int u = __builtin_ctz(z), s = p.sq[16 + u], t = p.ty[16 + u]; if (s < 0) continue;
      for (int m = 0; m <= spare; m++) { prey[m] |= t == P ? PAWN_NEAR[s][m] : NEAR[t][s][m]; if (F.castled && !(p.cr & (B_DID_K | B_DID_Q)) && u == (F.castled == 1 ? RH : RA)) prey[m] |= NEAR[R][origin(F.castled, u)][m]; } }
    if (p.stm == 0 && p.ep >= 0) for (int m = 0; m <= spare; m++) prey[m] |= bit(p.ep);   // en passant: the capture lands behind the pawn
    u32 need[MAXT]; bool known[MAXT]; memset(known, 0, targets.size());
    for (uint32_t id : alive) { const Set& S = sets[id]; int best[8] = {0}; bool ok = true;
      for (int i = 0; i < S.n && ok; i++) { int j = S.j[i]; const Target& T = targets[j]; int s = p.sq[T.w]; if (s < 0) { ok = false; break; } if (s == T.sq && p.ty[T.w] == T.t) continue;
        if (!known[j]) { u64 reach[8][8]; routes(p, T.w, T.t, q, spare, solidNow, prey, reach);
          for (size_t i2 = 0; i2 < targets.size(); i2++) if (!known[i2] && targets[i2].w == T.w && targets[i2].t == T.t) { u32 v = 0; for (int a = 0; a <= 7; a++) { int f = 0; while (f <= spare && !(reach[min(a, q)][f] >> targets[i2].sq & 1)) f++; v |= (u32)(f <= spare ? f : 15) << 4 * a; } need[i2] = v; known[i2] = true; } }
        u32 v = need[j]; int nb[8]; ok = false; for (int a = 0; a <= q; a++) { nb[a] = 99; for (int b = 0; b <= a; b++) nb[a] = min<int>(nb[a], best[a - b] + (v >> 4 * b & 15)); ok |= nb[a] <= spare; } memcpy(best, nb, sizeof(int) * (q + 1)); }
      if (ok && best[q] <= spare) out.push_back(id); }
    return !out.empty(); }
  bool whitePossible(const Pos& p, int q, int spare, bool solidNow) const { vector<uint32_t> all(sets.size()), out; for (size_t i = 0; i < all.size(); i++) all[i] = i; return whitePossible(p, q, spare, solidNow, all, out); }   // tests
  // reach[a][f]: squares where unit w can stand as a man of type t after at most a quiet moves and captures that need at most f feeding moves, on a transparent board
  void routes(const Pos& p, int w, int t, int q, int spare, bool solidNow, const u64* prey, u64 reach[8][8]) const {
    const int s = p.sq[w]; const bool pawn = p.ty[w] == P; u64 asPawn[8][8], hits[8][8]; const u64 (*ATT)[64] = solidNow ? solidAtt : EMPTY_ATT;
    auto diag = [](u64 y) { return (y & ~FILE_A) << 7 | (y & ~FILE_H) << 9; };
    for (int a = 0; a <= q; a++) for (int f = 0; f <= spare; f++) {
      if (pawn) { u64 r = a || f ? 0 : bit(s); if (a) { u64 y = asPawn[a - 1][f] & ~RANK8; r |= asPawn[a - 1][f] | y << 8 | (y & RANK1 << 8) << 16; } if (f) r |= asPawn[a][f - 1];
        for (int m = 1; m <= f; m++) r |= diag(asPawn[a][f - m] & ~RANK8) & prey[m]; for (u64 old = 0; old != r;) { old = r; r |= diag(r & ~RANK8) & prey[0]; } asPawn[a][f] = r;
        if (t == P) { reach[a][f] = r & ~RANK8; continue; } }
      else if (p.ty[w] != t) { reach[a][f] = 0; continue; }
      u64 r = pawn ? asPawn[a][f] & RANK8 : a || f ? 0 : bit(s), h = 0, done = 0;   // h: squares attacked from the squares in "done"
      if (a) { r |= reach[a - 1][f] | hits[a - 1][f]; h |= hits[a - 1][f]; done |= reach[a - 1][f]; } if (f) { r |= reach[a][f - 1]; h |= hits[a][f - 1]; done |= reach[a][f - 1]; }
      if (w == KE && s == 4 && (p.cr & (WK | WQ))) r |= bit(6) | bit(2); if (a && w == RH && s == 7 && (p.cr & WK)) r |= bit(5); if (a && w == RA && s == 0 && (p.cr & WQ)) r |= bit(3);
      for (int m = 1; m <= f; m++) r |= hits[a][f - m] & prey[m];
      for (u64 fresh; (fresh = r & ~done);) { done |= fresh; for (; fresh; fresh &= fresh - 1) h |= ATT[t][lowest(fresh)]; r |= h & prey[0]; }
      reach[a][f] = r; hits[a][f] = h; } }

  void keys(const Pos& p, u64& k1, u64& k2) const { k1 = salt; k2 = salt * 0x9E3779B97F4A7C15ULL; for (int u = 0; u < 32; u++) { k1 ^= KEY1[u][p.sq[u] + 1][p.ty[u]]; k2 ^= KEY2[u][p.sq[u] + 1][p.ty[u]]; }
    k1 ^= AUX1[p.cr & 63]; k2 ^= AUX2[p.cr & 63]; if (p.stm) { k1 ^= AUX1[64]; k2 ^= AUX2[64]; }
    if (p.ep >= 0 && ((p.stm == 0 ? BPAWN[p.ep] : WPAWN[p.ep]) & p.bb[p.stm][P])) { k1 ^= AUX1[65 + (p.ep & 7)]; k2 ^= AUX2[65 + (p.ep & 7)]; } k2 &= ~255ULL; }
  bool reached(const Pos& p) const { int spare; bool z; if (!blackPossible(p, 0, spare, z)) return false; if (!anyEnding) return p.stalemated();   // F is on the board
    for (auto& S : sets) { bool ok = true; for (int i = 0; i < S.n && ok; i++) { const Target& T = targets[S.j[i]]; ok = p.sq[T.w] == T.sq && p.ty[T.w] == T.t; } if (ok) return true; } return false; }

  // w = White moves left. Black has w - 1 moves left if White is to move and w moves left if Black is to move, whichever side started.
  vector<uint32_t> alive[64];                                            // alive[d]: possible sets after d plies (alive[0]: all)
  void start(const Pos& p, int w) { line.clear(); alive[0].resize(sets.size()); for (size_t i = 0; i < sets.size(); i++) alive[0][i] = i; node(p, w); }
  void node(const Pos& p, int w) {
    if (found || aborted) return; if (++nodes > nodeLimit || (stop && stop->load(memory_order_relaxed))) { aborted = true; return; }
    int still = 0; for (unsigned z = captured; z; z &= z - 1) still += p.sq[16 + __builtin_ctz(z)] >= 0; const int q = w - still; if (q < 0) return;
    int spare; bool solidNow; if (!blackPossible(p, p.stm == 0 ? w - 1 : w, spare, solidNow)) return;
    u64 k1, k2; keys(p, k1, k2); if (searchedBefore(k1, k2, w)) return;
    const int d = line.size(); if (slack > 7) alive[d + 1] = alive[d];
    if (slack > 7 || whitePossible(p, q + slack, spare + slack, solidNow && !slack, alive[d], alive[d + 1])) { Move L[256]; int n = p.legal(L); const int off = order && n ? ((k2 ^ order) * 0x9E3779B97F4A7C15ULL >> 40) % n : 0;
      for (int i0 = 0; i0 < n; i0++) { const Move& m = L[i0 + off < n ? i0 + off : i0 + off - n];
        if (p.stm == 0) { int x = p.unit[m.flag & EN_PASSANT ? m.to - 8 : m.to]; if (x < 0 ? q < 1 : !(captured >> (x - 16) & 1)) continue;   // a quiet move only if there is one to spare; captures only of units that F lists as captured
          if (x >= 0 && F.castled && !(p.cr & (B_DID_K | B_DID_Q)) && x == 16 + (F.castled == 1 ? RH : RA)) continue;                             // Black still has to castle with this rook
          Pos y = p; y.make(m); line.push_back(m); if (still - (x >= 0) == 0 && reached(y)) { found = true; for (auto& z : line) game += mv2str(z) + " "; return; } if (w > 1) node(y, w - 1); }
        else { if ((m.flag & CASTLE_K && F.castled != 1) || (m.flag & CASTLE_Q && F.castled != 2)) continue; Pos y = p; y.make(m); line.push_back(m); node(y, w); }
        if (found || aborted) return; line.pop_back(); } }
    remember(k1, k2, w); }
  bool run(int A, int V) { for (int first : {1, 0}) { Pos p; p.init(first); start(p, first == 1 ? min(A, V) : min(A, V + 1)); if (found || aborted) break; } return found; }
};

// =====================================================================================================================================
// 8. The proof run
// =====================================================================================================================================
static string setupText(const Setup& F) { string r; for (int y = 7; y >= 0; y--) { int e = 0; for (int x = 0; x < 8; x++) { int t = NONE; for (int u = 0; u < 16; u++) if (F.at[u] == y * 8 + x) t = F.ty[u]; if (t == NONE) { e++; continue; } if (e) r += char('0' + e); e = 0; r += char(LETTER[t] + 32); } if (e) r += char('0' + e); if (y) r += '/'; }
  r += F.castled == 1 ? " K " : F.castled == 2 ? " Q " : " - "; for (int u = 0; u < 16; u++) { r += u == 8 ? "," : ""; r += F.at[u] < 0 ? "--" : (F.ty[u] != TYPE[u] ? string(1, LETTER[F.ty[u]]) : "") + sq2str(F.at[u]); } return r; }   // board, castling, square of every unit
static void initAll() { initGeometry(); for (int t = N; t <= K; t++) for (int a = 0; a < 64; a++) for (int b = 0; b < 64; b++) FREE_DIST[t][a][b] = distance(t, a, b, 0); initSearch(); }
static string now() { time_t t = time(0); char b[64]; strftime(b, sizeof b, "%Y-%m-%d %H:%M:%S", localtime(&t)); return b; }
template <class T> static void shuffleList(vector<T>& v) { u64 s = 88172645463325252ULL; for (size_t i = v.size(); i > 1; i--) { s ^= s << 13; s ^= s >> 7; s ^= s << 17; swap(v[i - 1], v[s % i]); } }

static int runAll(int A, int V, int threads, const char* file, bool countN2) {   // countN2: stop after Step 2, and apply the sharpened form of Rule 4 to complete White sets only, exactly as in the definition of N2
  A_MOVES = A; V_MOVES = V; initOptions(); initRoutes(threads, A - 1); time_t t0 = time(0); mutex mu; atomic<size_t> next{0};
  printf("A = %d, V = %d, %d threads, started %s\n", A, V, threads, now().c_str()); fflush(stdout);
  vector<Node> pieces; { Lister L; L.pieces = &pieces; L.splitAt = 9; L.start(); } shuffleList(pieces);
  long long n1 = 0; vector<Info> kept;
  parallel(threads, [&](int) { long long n = 0; vector<Info> mine; CoverTest cover; cover.byDefinition = countN2; Lister L; L.found = [&](const Setup& F) { Info I; if (!listed(F, A, V, I)) return; n++; if (cover.possible(I)) mine.push_back(I); };
    for (size_t j; (j = next++) < pieces.size();) { L.go(pieces[j]); if (j % 200000 == 0) fprintf(stderr, "%s  step 1: piece %zu of %zu\n", now().c_str(), j, pieces.size()); } lock_guard<mutex> g(mu); n1 += n; kept.insert(kept.end(), mine.begin(), mine.end()); });
  printf("Step 1: N1(%d,%d) = %lld setups listed; %zu of them pass the cover test (%lds)\n", A, V, n1, kept.size(), (long)(time(0) - t0)); fflush(stdout); vector<Node>().swap(pieces); shuffleList(kept);
  FILE* fo = file ? fopen(file, "w") : nullptr; next = 0; long long n2 = 0, sets = 0, nodes = 0, most = 0, mostNodes = 0; int games = 0;
  parallel(threads, [&](int) { Completer C; C.byDefinition = countN2; Searcher S(countN2 ? 1 : 22);
    for (size_t j; (j = next++) < kept.size();) { const Info& I = kept[j]; if (j % 50000 == 0) { lock_guard<mutex> g(mu); fprintf(stderr, "%s  steps 2 and 3: setup %zu of %zu, %lld with White sets, %lld positions searched, %d stalemates\n", now().c_str(), j, kept.size(), n2, nodes, games); }
      if (!C.run(I, countN2 ? 1 : SIZE_MAX)) continue; if (!countN2) { S.setup(I.F, C.out, j); S.run(A, V); }
      lock_guard<mutex> g(mu); n2++; if (countN2) { if (fo) fprintf(fo, "%s\n", setupText(I.F).c_str()); continue; }
      sets += C.out.size(); most = max<long long>(most, C.out.size()); nodes += S.nodes; mostNodes = max(mostNodes, S.nodes); if (S.found) { games++; printf("STALEMATE: %s   setup %s\n", S.game.c_str(), setupText(I.F).c_str()); fflush(stdout); }
      if (fo) fprintf(fo, "%s c %d cost %d sets %zu positions %lld %s\n", setupText(I.F).c_str(), I.c, I.cost, C.out.size(), S.nodes, S.found ? "STALEMATE" : "none"); } });
  if (fo) fclose(fo);
  if (countN2) { printf("N2(%d,%d) = %lld (%lds)\n", A, V, n2, (long)(time(0) - t0)); return 0; }
  printf("Step 2: %lld setups have a White set; %lld White sets in all, at most %lld for one setup\n", n2, sets, most);
  printf("Step 3: %lld positions searched, at most %lld for one setup; setups that end in stalemate: %d\n", nodes, mostNodes, games);
  printf("%s (finished %s, %lds)\n", games ? "Stalemates exist within these limits." : "RESULT: no legal game ends in stalemate within these limits.", now().c_str(), (long)(time(0) - t0)); return 0; }

// A check of Step 2 for small A and V: Step 3 for the setups of Step 1 (all of them, or a random one in n), without any use of White sets.
static int runPlain(int A, int V, int threads, int oneIn) {
  A_MOVES = A; V_MOVES = V; initOptions(); vector<Setup> all; { Lister L; L.found = [&](const Setup& F) { Info I; if (listed(F, A, V, I)) all.push_back(F); }; L.start(); } shuffleList(all);
  size_t use = (all.size() + oneIn - 1) / oneIn; atomic<size_t> next{0}; atomic<long long> nodes{0}; atomic<int> games{0}; mutex mu; time_t t0 = time(0); printf("A = %d, V = %d: %zu setups listed, %zu searched without Step 2\n", A, V, all.size(), use); fflush(stdout);
  parallel(threads, [&](int) { Searcher S(22); S.slack = 8; for (size_t j; (j = next++) < use;) { S.setup(all[j], {}, j); S.run(A, V); nodes += S.nodes; if (S.found) { games++; lock_guard<mutex> g(mu); printf("STALEMATE: %s\n", S.game.c_str()); } if (j % (use / 20 + 1) == 0) fprintf(stderr, "%s  %zu of %zu, %lld positions, %d stalemates\n", now().c_str(), j, use, nodes.load(), games.load()); } });
  printf("%lld positions searched, setups that end in stalemate: %d (%lds)\n", nodes.load(), games.load(), (long)(time(0) - t0)); return 0; }

// =====================================================================================================================================
// 9. Tests
// =====================================================================================================================================
static long long perft(const Pos& p, int d) { Move L[256]; int n = p.legal(L); if (d == 1) return n; long long s = 0; for (int i = 0; i < n; i++) { Pos y = p; y.make(L[i]); s += perft(y, d - 1); } return s; }
static Pos fromFen(const char* f) { Pos p; p.clear(); int x = 0, y = 7, w = 0, b = 16; for (; *f != ' '; f++) { if (*f == '/') { y--; x = 0; } else if (*f <= '8') x += *f - '0'; else { const char* z = "PNBRQKpnbrqk"; int i = strchr(z, *f) - z; p.put(i < 6 ? w++ : b++, i % 6, y * 8 + x); x++; } }
  p.stm = f[1] == 'b'; for (f += 3; *f != ' '; f++) { if (*f == 'K') p.cr |= WK; if (*f == 'Q') p.cr |= WQ; if (*f == 'k') p.cr |= BK; if (*f == 'q') p.cr |= BQ; } f++; if (*f != '-') p.ep = f[0] - 'a' + 8 * (f[1] - '1'); return p; }
static int testPerft() {                                                // published counts, see chessprogramming.org/Perft_Results
  struct T { const char* fen; int d; long long n; } ts[] = {{"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq -", 5, 4865609}, {"r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -", 4, 4085603}, {"8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - -", 6, 11030083},
    {"r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq -", 5, 15833292}, {"rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ -", 5, 89941194}, {"r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - -", 4, 3894594}};
  bool ok = true; for (auto& t : ts) { long long n = perft(fromFen(t.fen), t.d); printf("%-75s depth %d: %lld, expected %lld %s\n", t.fen, t.d, n, t.n, n == t.n ? "ok" : "WRONG"); ok &= n == t.n; } return ok ? 0 : 1; }
static const char* KNOWN[] = {                                           // Loyd (1866); a second line supplied by Richard Bean; Frederick Rhine; the known stalemate with all 32 men on the board, colours reversed (*: Black moves first)
  "e2e3 a7a5 d1h5 a8a6 h5a5 h7h5 a5c7 a6h6 h2h4 f7f6 c7d7 e8f7 d7b7 d8d3 b7b8 d3h7 b8c8 f7g6 c8e6", "c2c4 h7h5 h2h4 a7a5 d1a4 a8a6 a4a5 a6h6 a5c7 f7f6 c7d7 e8f7 d7b7 d8d3 b7b8 d3h7 b8c8 f7g6 c8e6",
  "d2d4 c7c5 d4c5 f7f6 d1d7 e8f7 d7d8 c8f5 d8b8 h7h5 b8a8 h8h6 a8b7 a7a6 b7a6 f5h7 h2h4 f7g6 a6e6", "*d7d5 d2d3 d8d7 e2e4 a7a5 e4e5 d7f5 f2f4 h7h6 f1e2 f5h7 c1e3 a8a6 c2c4 a6g6 d1a4 b8d7 e2h5 f7f6 e3b6 d5d4 e5e6 c7c5 f4f5"};
static vector<string> words(const char* s) { vector<string> v; string t; for (; *s == '*'; s++) {} for (;; s++) { if (*s == ' ' || !*s) { if (!t.empty()) v.push_back(t); t = ""; if (!*s) break; } else t += *s; } return v; }
static Setup setupOf(const Pos& p) { Setup F; F.castled = (p.cr & B_DID_K) ? 1 : (p.cr & B_DID_Q) ? 2 : 0; for (int u = 0; u < 16; u++) { F.at[u] = p.sq[16 + u]; F.ty[u] = F.at[u] < 0 ? TYPE[u] : p.ty[16 + u]; } return F; }
static int testKnown(int threads) {
  initRoutes(threads, 9); A_MOVES = 10; V_MOVES = 9; initOptions(); bool good = true;
  for (int g = 0; g < 3; g++) { Pos p; p.init(0); for (auto& w : words(KNOWN[g])) { Move L[256]; int n = p.legal(L), i = 0; while (i < n && mv2str(L[i]) != w) i++; if (i == n) { printf("illegal move %s\n", w.c_str()); return 1; } p.make(L[i]); }
    Setup F = setupOf(p); Info I; bool l = listed(F, 10, 9, I); CoverTest C; Completer W; Searcher S(22); Lister T; T.only = &F; bool dfs = false; T.found = [&](const Setup&) { dfs = true; }; T.start(); bool c = l && C.possible(I), w = c && W.run(I, SIZE_MAX); if (w) { S.setup(F, W.out, 1); S.run(10, 9); }
    printf("game %d: stalemate %d, listed %d %d, cover test %d, White sets %zu, found again %d with %lld positions: %s\n", g + 1, p.stalemated(), l, dfs, c, W.out.size(), S.found, S.nodes, S.game.c_str()); good &= p.stalemated() && l && dfs && c && S.found;
    Info J; bool l2 = listed(F, 9, 9, J); if (l2 && W.run(J, SIZE_MAX)) { S.setup(F, W.out, 2); S.run(9, 9); printf("        same setup with 9 + 9 moves: White sets %zu, found %d, %lld positions\n", W.out.size(), S.found, S.nodes); } else printf("        same setup with 9 + 9 moves: excluded by Step %d\n", l2 ? 2 : 1); }
  return good ? 0 : 1; }
struct Rng { u64 s; Rng(u64 seed) : s(88172645463325252ULL ^ seed * 0x9E3779B97F4A7C15ULL) { for (int i = 0; i < 20; i++) next(); } u64 next() { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return s; } int below(int n) { return next() % n; } };

// Random real games: every rule must accept the game that was really played, and no cut of the search may remove any of its positions.
static int testGames(double secs, int threads, int seed) {
  initRoutes(8, 9); atomic<long> games{0}, positions{0}, setsTried{0}, wrong{0}, ep{0}, castles{0}, promos{0}, searched{0}, gaveUp{0}; mutex mu; time_t t0 = time(0);
  parallel(threads, [&](int id) { Rng r(seed * 1000 + id); Searcher S(10), big(18); Completer C; vector<pair<Pos, Move>> h;
    while (time(0) - t0 < secs) for (int rep = 0; rep < 100; rep++) {
      Pos p; p.init(r.below(2)); int len = 3 + r.below(r.below(3) ? 16 : 36), eager = r.below(4) * 8, lazy = r.below(3), runner = r.below(3) ? -1 : r.below(8); h.clear(); int a = 0, v = 0, mv[16] = {0}; bool ok = true;
      for (int i = 0; i < len || p.stm == 0; i++) { Move L[256]; int n = p.legal(L); if (!n) { ok = false; break; } int j = r.below(n);
        for (int k = 0; k < n; k++) if ((L[k].flag & EN_PASSANT && r.below(4)) || (L[k].flag & (CASTLE_K | CASTLE_Q) && r.below(2))) j = k;                                       // favour rare moves
        if (!(L[j].flag & ~DOUBLE)) { if (p.stm == 0) { for (int t = 0; t < eager && p.unit[L[j].to] < 0; t++) j = r.below(n); if (runner >= 0) for (int t = 0; t < 20 && p.unit[L[j].from] != runner; t++) j = r.below(n); }   // favour captures, and one pawn that runs
          else if (lazy) for (int t = 0; t < 12 && p.ty[p.unit[L[j].from]] != P && p.sq[p.unit[L[j].from]] == BHOME[p.unit[L[j].from] - 16]; t++) j = r.below(n); }
        const Move m = L[j]; h.push_back({p, m}); if (p.stm == 0) a++; else { v++; mv[p.unit[m.from] - 16]++; } ep += (m.flag & EN_PASSANT) != 0; castles += (m.flag & (CASTLE_K | CASTLE_Q)) != 0; promos += m.promo != 0; p.make(m); }
      if (!ok || p.stm != 1) continue; Setup F = setupOf(p); Info I; memset(&I, 0, sizeof I); I.F = F; unsigned cap = 0; int own = 0; I.k = F.at[KE]; for (int u = 0; u < 16; u++) { if (F.at[u] < 0) { cap |= 1u << u; I.c++; } else { own += mv[u]; I.black |= bit(F.at[u]); if (F.ty[u] == P) I.pawns |= bit(F.at[u]); I.D3 += filesFor(u, F.ty[u], F.at[u]); } }
      if (I.c > 9) continue; games++; I.cap15 = drop12(cap); I.cost = cost(F, 60); I.q = a - I.c; I.spare = v - I.cost; I.E = I.q + I.spare; string why; if (I.cost > own) why = "cost"; if (I.q < 1) why = "first move";
      WhiteSet T; vector<WhiteSet> one; if (why.empty()) { C.I = &I; C.pr.init(I); for (int z = 0; z < 4; z++) { T.n = 0; unsigned used = 0; for (int t = r.below(24); t >= 0; t--) { int w = r.below(16); if (p.sq[w] < 0 || (used >> w & 1) || T.n >= 9) continue; if (p.sq[w] == WHOME[w] && r.below(4)) continue; used |= 1u << w; T.m[T.n++] = {(int8_t)w, (int8_t)p.ty[w], p.sq[w]}; } int others = 0; for (int w = 0; w < 16; w++) others += p.sq[w] >= 16 && p.sq[w] < 48 && !(used >> w & 1);   // Rule 5 holds for all White men on ranks 3 to 6, not only for blockers
          setsTried++; if (!C.affordable(T, others, true)) { why = "prices"; break; } } }
      if (why.empty()) { S.setup(F, {T}, 1); int w = 0; for (int i = (int)h.size() - 1; i >= 0 && why.empty(); i--) { const Pos& y = h[i].first; const Move& m = h[i].second; if (y.stm == 0) w++; positions++; int still = 0; for (unsigned z = cap; z; z &= z - 1) still += y.sq[16 + __builtin_ctz(z)] >= 0; int q = w - still, spare; bool solid;
          if (q < 0) why = "captures left"; else if (!S.blackPossible(y, y.stm == 0 ? w - 1 : w, spare, solid)) why = "Black distance"; else if (!S.whitePossible(y, q, spare, solid)) why = "White set";
          else if (y.stm == 0) { int x = y.unit[m.flag & EN_PASSANT ? m.to - 8 : m.to]; if (x < 0 ? q < 1 : !(cap >> (x - 16) & 1)) why = "White move filter"; if (x >= 0 && F.castled && !(y.cr & (B_DID_K | B_DID_Q)) && x == 16 + (F.castled == 1 ? RH : RA)) why = "castling rook"; }
          else if ((m.flag & CASTLE_K && F.castled != 1) || (m.flag & CASTLE_Q && F.castled != 2)) why = "castling filter"; } }
      if (why.empty() && a + v <= 13 && I.c > 0 && I.spare <= 1 && r.below(4) == 0) {   // the search itself: with F and the final squares of all White men that moved as the goal, some game must be found
        WhiteSet G; for (int w = 0; w < 16; w++) if (p.sq[w] >= 0 && p.sq[w] != WHOME[w]) G.m[G.n++] = {(int8_t)w, (int8_t)p.ty[w], p.sq[w]}; big.setup(F, {G}, r.next()); big.anyEnding = true; big.nodeLimit = 3000000;
        Pos q; q.init(h[0].first.stm); big.start(q, h[0].first.stm == 1 ? min(a, v) : min(a, v + 1)); if (big.aborted) gaveUp++; else { searched++; if (!big.found) why = "search"; } }
      if (!why.empty() && wrong++ < 10) { lock_guard<mutex> g(mu); printf("WRONG (%s), White %d Black %d moves:", why.c_str(), a, v); for (auto& x : h) printf(" %s", mv2str(x.second).c_str()); printf("\n"); } } });
  printf("random games %ld, sets of White men %ld, positions %ld, en passant %ld, castling %ld, promotions %ld; games found again by the search %ld (gave up %ld); wrongly refused: %ld\n", games.load(), setsTried.load(), positions.load(), ep.load(), castles.load(), promos.load(), searched.load(), gaveUp.load(), wrong.load()); return wrong ? 1 : 0; }

// Real stalemates from random variations of the known games: Steps 1 and 2 must accept each one with its real move counts, and Step 3 must find the short ones.
static int testStalemates(double secs, int threads, int seed) {
  initRoutes(8, 9); atomic<long> plays{0}, distinct{0}, wrong{0}, again{0}, gaveUp{0}; map<int, long> length; mutex mu; set<u64> seen; time_t t0 = time(0); A_MOVES = V_MOVES = 16; initOptions();
  // the lister works with the global limits, so the limits of each game are applied under a lock
  parallel(threads, [&](int id) { Rng r(seed * 1000 + id); CoverTest C; Completer W; Searcher S(20);
    auto check = [&](const Pos& p, int a, int v, const string& game) { u64 k = 1469598103934665603ULL; for (int u = 0; u < 32; u++) k = (k ^ (u64)(p.sq[u] + 100 * p.ty[u] + 7)) * 1099511628211ULL; k = (k ^ (u64)(a * 64 + v)) * 1099511628211ULL;
      Setup F = setupOf(p); Info I; bool dfs = false; int c = 0; for (int u = 0; u < 16; u++) c += F.at[u] < 0; if (c > 9 || a > 16 || v > 16) return;
      { lock_guard<mutex> g(mu); if (!seen.insert(k).second) return; length[a + v]++; A_MOVES = a; V_MOVES = v; Lister T; T.only = &F; T.found = [&](const Setup&) { dfs = true; }; T.start(); A_MOVES = V_MOVES = 16; } distinct++;
      C.only = W.only = &p; bool l = listed(F, a, v, I), cv = l && C.possible(I), in = l && W.run(I, 1); C.only = W.only = nullptr; string miss = !dfs ? "listing" : !l ? "conditions" : !cv ? "cover test" : !in ? "White sets" : "";
      if (miss.empty() && a + v <= 21) { W.run(I, 3000); if (!W.cut) { S.setup(F, W.out, r.next()); S.nodeLimit = 3000000; S.run(a, v); if (S.found) again++; else if (S.aborted) gaveUp++; else miss = "search"; } }
      if (!miss.empty() && wrong++ < 10) { lock_guard<mutex> g(mu); printf("WRONG (%s) %s after %s\n", miss.c_str(), p.fen().c_str(), game.c_str()); } };
    while (time(0) - t0 < secs) { plays++; int b = r.below(4); vector<string> base = words(KNOWN[b]); int first = KNOWN[b][0] == '*'; vector<char> done(base.size(), 0); Pos p; p.init(first); int a = 0, v = 0, noise = 2 + r.below(28); string game = first ? "(Black first) " : "";
      for (int ply = 0; ply < 30; ply++) { Move L[256]; int n = p.legal(L), pick = -1; if (!n) break;
        if (p.stm == 0 && ply > 14) for (int i = 0; i < n; i++) { Pos y = p; y.make(L[i]); if (y.stalemated()) check(y, a + 1, v, game + mv2str(L[i])); }
        if (r.below(100) >= noise) for (size_t i = 0; i < base.size() && pick < 0; i++) if (!done[i] && ((int)(i & 1) ^ first) == p.stm) { for (int j = 0; j < n; j++) if (mv2str(L[j]) == base[i]) pick = j; if (pick >= 0) done[i] = 1; else if (r.below(2)) break; }
        if (pick < 0) pick = r.below(n); game += mv2str(L[pick]) + " "; (p.stm ? v : a)++; p.make(L[pick]); } } });
  printf("replays %ld, distinct real stalemates %ld; wrongly refused: %ld; found again by the search: %ld (gave up: %ld); by length:", plays.load(), distinct.load(), wrong.load(), again.load(), gaveUp.load()); for (auto& x : length) printf(" %d:%ld", x.first, x.second); printf("\n"); return wrong ? 1 : 0; }

// The tables behind Rules 1 and 4, compared with a second, plain computation in which every move is written out in coordinates.
struct Plain {                                                          // moves on a transparent board; a state is type * 64 + square
  static void steps(int t, int s, int up, vector<int>& quiet, vector<int>& capture) { quiet.clear(); capture.clear(); int x = s % 8, y = s / 8; auto on = [](int a, int b) { return a >= 0 && a < 8 && b >= 0 && b < 8; };
    if (t == P) { auto land = [&](vector<int>& v, int a, int b) { if (!on(a, b)) return; if (b == 0 || b == 7) for (int z : {N, B, R, Q}) v.push_back(z * 64 + b * 8 + a); else v.push_back(b * 8 + a); };
      land(quiet, x, y + up); if (y == (up > 0 ? 1 : 6)) land(quiet, x, y + 2 * up); land(capture, x - 1, y + up); land(capture, x + 1, y + up); return; }
    for (int a = 0; a < 8; a++) for (int b = 0; b < 8; b++) { int dx = abs(a - x), dy = abs(b - y); if (!dx && !dy) continue; bool straight = !dx || !dy, diagonal = dx == dy;
      if (t == N ? dx * dy == 2 : t == B ? diagonal : t == R ? straight : t == Q ? straight || diagonal : max(dx, dy) == 1) quiet.push_back(t * 64 + b * 8 + a); }
    capture = quiet; }
  static vector<int> blackMoves(int state) { vector<int> d(384, 99), q, c, todo{state}; d[state] = 0; for (size_t i = 0; i < todo.size(); i++) { int z = todo[i]; steps(z / 64, z % 64, -1, q, c); q.insert(q.end(), c.begin(), c.end()); for (int y : q) if (d[y] == 99) { d[y] = d[z] + 1; todo.push_back(y); } } return d; } };
static int testTables(double secs, int threads, int seed) {
  initRoutes(threads, 9); long wrong = 0, equal = 0, all = 0; static int m[3][16][64];                     // m: METHOD.md, Rule 4
  for (int cv = 0; cv < 3; cv++) for (int u = 0; u < 16; u++) if (u != KE) { int from = cv == 1 && u == RH ? 61 : cv == 2 && u == RA ? 59 : 48 + (u < 8 ? u : u - 8 + 8); auto d = Plain::blackMoves(TYPE[u] * 64 + from);
    for (int s = 0; s < 64; s++) { int least = 99; for (int t = P; t <= Q; t++) least = min(least, d[t * 64 + s]); int asPawn = 99; if (u < 8) for (int t = P; t <= Q; t++) if (t == P || s < 8) asPawn = min(asPawn, d[t * 64 + s]);
      m[cv][u][s] = u < 8 ? (asPawn < 99 ? asPawn : 6) : min(least, 15); all++; equal += min(least, 15) == feeding(cv, u, s); if (feeding(cv, u, s) > least || feeding(cv, u, s) != m[cv][u][s]) { wrong++; printf("WRONG feeding %d %d %s\n", cv, u, sq2str(s).c_str()); } } }
  for (int s = 0; s < 64; s++) for (int t = P; t <= K; t++) if (t != P || (s >= 8 && s < 56)) { auto d = Plain::blackMoves(t * 64 + s); for (int k = 0; k < 8; k++) for (int z = 0; z < 64; z++) { int least = 99; for (int y = P; y <= K; y++) least = min(least, d[y * 64 + z]);
    u64 b = t == P ? PAWN_NEAR[s][k] : NEAR[t][s][k]; if (least <= k && !(b >> z & 1)) { wrong++; printf("WRONG near %c %s %d %s\n", LETTER[t], sq2str(s).c_str(), k, sq2str(z).c_str()); } if (t != P && least > k && (b >> z & 1)) wrong++; } }
  printf("feeding table: %ld of %ld entries are the exact least number of moves, the others are smaller\n", equal, all);
  atomic<long> tables{0}, entries{0}, bad{0}; time_t t0 = time(0); mutex mu;
  parallel(threads, [&](int id) { Rng r(seed * 1000 + id); vector<vector<int>> qn(384), cn(384); for (int z = 0; z < 384; z++) if (z >= 64 || (z >= 8 && z < 56)) Plain::steps(z / 64, z % 64, 1, qn[z], cn[z]);
    while (time(0) - t0 < secs) { int cv = r.below(3), w = r.below(16), n = r.below(10); vector<int> cap; while ((int)cap.size() < n) { int u = r.below(16); if (u != KE && find(cap.begin(), cap.end(), u) == cap.end()) cap.push_back(u); }
      vector<uint8_t> best((size_t)(1 << n) * 8 * 384, 15); auto at = [&](int set, int a, int z) -> uint8_t& { return best[((size_t)set * 8 + a) * 384 + z]; }; at(0, 0, TYPE[w] * 64 + WHOME[w]) = 0; if (w == KE) at(0, 0, K * 64 + 6) = at(0, 0, K * 64 + 2) = 0;
      for (int set = 0; set < 1 << n; set++) for (int a = 0; a < 8; a++) for (int z = 0; z < 384; z++) { int v = at(set, a, z); if (v >= 15) continue; if (a < 7) { at(set, a + 1, z) = min<int>(at(set, a + 1, z), v); for (int y : qn[z]) at(set, a + 1, y) = min<int>(at(set, a + 1, y), v); }
        for (int y : cn[z]) for (int i = 0; i < n; i++) if (!(set >> i & 1)) { uint8_t& x = at(set | 1 << i, a, y); x = min<int>(x, v + m[cv][cap[i]][y % 64]); } }
      unsigned c = 0; for (int u : cap) c |= 1u << u; const u32* g = ROUTE[cv] + (size_t)drop12(c) * SLOTS * 64;
      for (int t = P; t <= K; t++) if (t == TYPE[w] || (w < 8 && t >= N && t <= Q)) for (int s = 0; s < 64; s++) for (int a = 0; a < 8; a++) { int x = 15; for (int set = 0; set < 1 << n; set++) x = min<int>(x, at(set, a, t * 64 + s)); entries++;
        if (x != nibble(g[slotOf(w, t) * 64 + s], a) && bad++ < 5) { lock_guard<mutex> l(mu); printf("WRONG price: castled %d unit %d type %c square %s quiet %d: %d, plain computation %d\n", cv, w, LETTER[t], sq2str(s).c_str(), a, nibble(g[slotOf(w, t) * 64 + s], a), x); } }
      tables++; } });
  printf("price tables compared %ld, entries %ld; wrongly refused: %ld\n", tables.load(), entries.load(), wrong + bad.load()); return wrong + bad ? 1 : 0; }

// Artificial stalemates, any mixture of men, made by random improvement of random positions: the geometry of Steps 1 and 2 must accept every one. White's moves cost nothing here. The cover test,
// however, uses least prices of real games (a man on ranks 3-6 costs at least 1, a promoted pawn 3); so positions that would leave fewer than 10 moves to spare for the at most 8 blockers are skipped.
static int testGeometry(double secs, int threads, int seed) {
  A_MOVES = V_MOVES = 23; initOptions(); atomic<long> made{0}, wrong{0}, pinned{0}, shielded{0}, promoted{0}, promotedW{0}, skipped{0}; map<int, long> men; mutex mu; time_t t0 = time(0);   // the price tables are not built, so White's moves cost nothing
  parallel(threads, [&](int id) { Rng r(seed * 1000 + id); CoverTest C; Completer W;
    while (time(0) - t0 < secs) { Pos p; p.clear(); p.stm = 1; int nB = 6 + r.below(11), nW = 1 + r.below(8); bool promo = r.below(4) == 0;
      auto fits = [&](int u, int t, int s) { if (p.unit[s] >= 0) return false; bool light = (s ^ s >> 3) & 1; if (u >= 16) { int b = u - 16; if (t == P) return s >= 8 && s < 56 && pawnMoves(b, s) < FAR; return !(b == BC || b == BF) || light == (((BHOME[b] ^ BHOME[b] >> 3) & 1) != 0); }
        if (t == P) return s >= 8 && s < 56; return !(u == BC || u == BF) || light == (((WHOME[u] ^ WHOME[u] >> 3) & 1) != 0); };
      auto drop = [&](int u, int t) { for (int i = 0; i < 200; i++) { int s = r.below(64); if (u >= 16 && r.below(3)) s = 32 + r.below(32); if (fits(u, t, s)) { p.put(u, t, s); return true; } } return false; };
      if (!drop(16 + KE, K) || !drop(KE, K)) continue; for (int i = 0; i < nB; i++) { int u = 16 + r.below(16); if (p.sq[u] >= 0) continue; int t = TYPE[u - 16]; if (t == P && promo && r.below(4) == 0) t = N + r.below(4); drop(u, t); } for (int i = 0; i < nW; i++) { int u = r.below(16); if (p.sq[u] < 0) drop(u, u < 8 && promo && r.below(3) ? N + r.below(4) : TYPE[u]); }
      auto badness = [&]() { Move L[256]; return p.legal(L) + 6 * p.inCheck(1) + 6 * p.inCheck(0); }; int now_ = badness();
      for (int i = 0; i < 4000 && now_; i++) { int u = r.below(32); if (p.sq[u] < 0) continue; int t = p.ty[u], s0 = p.sq[u]; p.take(s0); if (!drop(u, t)) { p.put(u, t, s0); continue; } int b = badness(); if (b <= now_ || r.below(400) == 0) now_ = b; else { p.take(p.sq[u]); p.put(u, t, s0); } }
      if (now_ || !p.stalemated()) continue; Setup F = setupOf(p); { int left = 46 - cost(F, 60); for (int u = 0; u < 16; u++) left -= F.at[u] < 0 ? 1 : filesFor(u, F.ty[u], F.at[u]); if (cost(F, 60) > 23 || left < 10) { skipped++; continue; } } made++; int n = 0; bool pr = false, pw = false; for (int u = 0; u < 16; u++) { n += F.at[u] >= 0; pr |= F.at[u] >= 0 && F.ty[u] != TYPE[u]; pw |= p.sq[u] >= 0 && p.ty[u] != TYPE[u]; } promoted += pr; promotedW += pw;
      bool pi = false, sh = false; for (int u = 0; u < 32; u++) if (p.sq[u] >= 0 && u != 28 && u != KE) { Pos y = p; y.take(p.sq[u]); if (y.inCheck(1)) (u >= 16 ? pi : sh) = true; } pinned += pi; shielded += sh; { lock_guard<mutex> g(mu); men[n]++; }
      bool dfs = false; Lister T; T.only = &F; T.found = [&](const Setup&) { dfs = true; }; T.start(); Info I; C.only = W.only = &p; bool l = listed(F, 23, 23, I), cv = l && C.possible(I), in = l && W.run(I, 1); C.only = W.only = nullptr;
      if ((!dfs || !l || !cv || !in) && wrong++ < 10) { lock_guard<mutex> g(mu); printf("WRONG (listing %d, conditions %d, cover test %d, White sets %d) %s\n", dfs, l, cv, in, p.fen().c_str()); } } });
  printf("artificial stalemates %ld (Black unit pinned %ld, White man shielding the king %ld, promoted Black unit %ld, promoted White unit %ld; %ld that need too many moves skipped); wrongly refused: %ld; by number of Black men:", made.load(), pinned.load(), shielded.load(), promoted.load(), promotedW.load(), skipped.load(), wrong.load()); for (auto& x : men) printf(" %d:%ld", x.first, x.second); printf("\n"); return wrong ? 1 : 0; }

int main(int argc, char** argv) {
  string mode = argc > 1 ? argv[1] : ""; initAll();
  if (mode == "run" && argc >= 5) return runAll(atoi(argv[2]), atoi(argv[3]), atoi(argv[4]), argc > 5 ? argv[5] : nullptr, false);
  if (mode == "count" && argc >= 5) return runAll(atoi(argv[2]), atoi(argv[3]), atoi(argv[4]), argc > 5 ? argv[5] : nullptr, true);
  if (mode == "plain" && argc >= 5) return runPlain(atoi(argv[2]), atoi(argv[3]), atoi(argv[4]), argc > 5 ? atoi(argv[5]) : 1);
  if (mode == "perft") return testPerft();
  if (mode == "known") return testKnown(4);
  if (mode == "games" && argc >= 5) return testGames(atof(argv[2]), atoi(argv[3]), atoi(argv[4]));
  if (mode == "stalemates" && argc >= 5) return testStalemates(atof(argv[2]), atoi(argv[3]), atoi(argv[4]));
  if (mode == "tables" && argc >= 5) return testTables(atof(argv[2]), atoi(argv[3]), atoi(argv[4]));
  if (mode == "geometry" && argc >= 5) return testGeometry(atof(argv[2]), atoi(argv[3]), atoi(argv[4]));
  printf("usage: proof run A V threads [survivors.txt] | count A V threads [list.txt] | plain A V threads [one_in_n] | perft | known | games secs threads seed | stalemates secs threads seed | geometry secs threads seed | tables secs threads seed\n"); return 2; }
