// Do the rules of METHOD.md accept stalemates that other people played or published? (stalemates of other kinds than Loyd's are the interesting ones)
//   ./real_games games.txt positions      one game per line: name | moves in coordinate notation; positions: limit for the search at the end, 0 = no search; optionally: number of moves and a file, for writing the setups of the games with that many moves in the format of the Rust program
// The program calls the stalemating side "White"; games in which the real White is stalemated are turned over (ranks mirrored) and the stalemated side moves first.
// For the final setup, with the numbers of moves really made: is it listed (Step 1), does the cover test pass, are the White men of the game among the sets of Step 2, and is every position of the game kept by the rules of Step 3?
// If the game is short (at most 10 + 10 moves), Step 3 must also find a stalemate with this setup by itself.
#define main main_proof
#ifdef FAST
#include "../cpp/proof_fast.cpp"      // compiled with -DFAST: the version used for the full search
#define SEARCH(S, p, n) S.start(p, n)
#else
#include "../cpp/proof.cpp"
#define SEARCH(S, p, n) S.node(p, n)
#endif
#undef main
#include <fstream>
static const int RORDER[16] = {8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7};
static string rustText(const Setup& F) { string r = to_string((int)F.castled); for (int u : RORDER) r += F.at[u] < 0 ? " x" : string(" ") + LETTER[F.ty[u]] + sq2str(F.at[u]); return r; }   // the setup in the format of the Rust program
int main(int argc, char** argv) { initAll(); initRoutes(8, 15); int bad = 0; const long long limit = argc > 2 ? atoll(argv[2]) : 0; ifstream f(argv[1]); string line;
  while (getline(f, line)) { size_t z = line.find('|'); if (z == string::npos) continue; string name = line.substr(0, z); vector<string> W = words(line.substr(z + 1).c_str()); const int first = W.size() % 2 == 0;   // an even number of plies: the first mover is stalemated
    if (first) for (auto& w : W) { w[1] = '1' + '8' - w[1]; w[3] = '1' + '8' - w[3]; }
    Pos p; p.init(first); vector<Pos> h; int a = 0, v = 0; bool legal = true; for (auto& w : W) { Move L[256]; int n = p.legal(L), i = 0; while (i < n && mv2str(L[i]) != w) i++; if (i == n) { printf("%s: ILLEGAL MOVE %s\n", name.c_str(), w.c_str()); legal = false; break; } h.push_back(p); (p.stm ? v : a)++; p.make(L[i]); }
    if (!legal) { bad++; continue; } if (!p.stalemated() || p.stm != 1) { printf("%-40s NOT a stalemate of the side to move\n", name.c_str()); bad++; continue; }
    Setup F = setupOf(p); Info I; A_MOVES = a; V_MOVES = v; initOptions(); CoverTest C; Completer M; bool dfs = false; Lister T; T.only = &F; T.found = [&](const Setup&) { dfs = true; }; T.start(); C.only = M.only = &p; bool l = listed(F, a, v, I), cv = l && C.possible(I), in = l && M.run(I, 1); C.only = M.only = nullptr;
    unsigned cap = 0; for (int u = 0; u < 16; u++) if (F.at[u] < 0) cap |= 1u << u; WhiteSet S0; for (int w = 0; w < 16; w++) if (p.sq[w] >= 0 && p.sq[w] != WHOME[w]) S0.m[S0.n++] = {(int8_t)w, (int8_t)p.ty[w], p.sq[w]};
    bool kept = true; { Searcher S(10); S.setup(F, {S0}, 1); int w = 0; for (int i = (int)h.size() - 1; i >= 0; i--) { const Pos& y = h[i]; if (y.stm == 0) w++; int still = 0; for (unsigned c = cap; c; c &= c - 1) still += y.sq[16 + __builtin_ctz(c)] >= 0; int spare; bool solid; kept &= w >= still && S.blackPossible(y, y.stm == 0 ? w - 1 : w, spare, solid) && S.whitePossible(y, w - still, spare, solid); } }
    if (argc > 3 && a == atoi(argv[3])) { FILE* o = fopen(argv[4], "a"); fprintf(o, "%s\n", rustText(F).c_str()); fclose(o); }
    printf("%-44s %d + %d moves, %s: listed %d %d, cover test %d, White men accepted %d, all positions kept %d", name.c_str(), a, v, first ? "first mover stalemated " : "second mover stalemated", dfs, l, cv, in, kept); bool ok = dfs && l && cv && in && kept;
    if (a <= 10 && limit > 0) { Completer Q; bool any = Q.run(I, 20000); Searcher S(24); S.setup(F, Q.out, 1); S.nodeLimit = limit; Pos q; q.init(first); if (any) SEARCH(S, q, a); printf(", found again by the search %d (%zu%s sets, %lld positions): %s", (int)S.found, Q.out.size(), Q.cut ? "+" : "", S.nodes, S.found ? S.game.c_str() : S.aborted ? "stopped at the limit" : ""); ok = ok && (S.found || S.aborted); }
    puts(ok ? "" : "   <-- PROBLEM"); fflush(stdout); bad += !ok; }
  printf("%d problems\n", bad); return bad > 0; }
