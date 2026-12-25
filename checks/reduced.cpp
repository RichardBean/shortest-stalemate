// Do the rules accept stalemates that have nothing to do with the known ones? Some Black men are taken off the starting position, so that stalemates come much earlier. They are found by brute force
// (all legal moves in a random order, no rules, up to a limit of positions for each start), and the program is asked about each of them with the numbers of moves really made:
// is it listed (Step 1), does the cover test pass, are its White men among the sets of Step 2, and does Step 3 find a stalemate with this setup from the reduced position?
//   ./reduced seconds threads seed maxplies positions tablebits maxpawns maxpieces maxtested
//   build:  c++ -O3 -std=c++17 -march=native -w -pthread -o reduced checks/reduced.cpp        (-DFAST: with proof_fast.cpp)
// The missing Black men count as captured by one extra White move each in Steps 1 and 2; the price tables get only the men that were really captured. Rule 3 (White starts with a quiet pawn or knight move)
// stays true: White's knights are only removed together with the rook beside them, and Black moves first only if it has no bishop, rook or queen.
#define main main_proof
#ifdef FAST
#include "../cpp/proof_fast.cpp"
#define SEARCH(S, p, n) S.start(p, n)
#else
#include "../cpp/proof.cpp"
#define SEARCH(S, p, n) S.node(p, n)
#endif
#undef main
#include <unordered_map>
#include <chrono>
struct Hit { Pos p; int a, v, first; string game; };
struct Brute {                                                          // every legal game up to `limit` plies; a position is not searched twice with the same or fewer plies left
  vector<pair<u64, u64>> tab; u64 mask; long long nodes = 0, cap; vector<Move> line; map<string, Hit> hits; int first; bool cut = false; u64 mix = 0;
  Brute(int bits, long long c) : tab(1ULL << bits), mask((1ULL << bits) - 1), cap(c) {}
  static string name(const Pos& p) { string r; for (int u = 16; u < 32; u++) { r += char(p.sq[u] + 2); r += char('0' + p.ty[u]); } r += char('0' + ((p.cr & B_DID_K) ? 1 : (p.cr & B_DID_Q) ? 2 : 0)); return r; }
  void go(const Pos& p, int left, int a, int v) {
    if (cut) return; if (++nodes > cap) { cut = true; return; }
    u64 k1 = 0x123456789ULL + first, k2 = 0x987654321ULL * (first + 1); for (int u = 0; u < 32; u++) { k1 ^= KEY1[u][p.sq[u] + 1][p.ty[u]]; k2 ^= KEY2[u][p.sq[u] + 1][p.ty[u]]; }
    k1 ^= AUX1[p.cr & 63]; k2 ^= AUX2[p.cr & 63]; if (p.stm) { k1 ^= AUX1[64]; k2 ^= AUX2[64]; } if (p.ep >= 0) { k1 ^= AUX1[65 + (p.ep & 7)]; k2 ^= AUX2[65 + (p.ep & 7)]; } k2 &= ~255ULL;
    auto& e = tab[k1 & mask]; if (e.first == k1 && (e.second & ~255ULL) == k2 && (int)(e.second & 255) >= left + 1) return;
    Move L[256]; int n = p.legal(L);
    if (!n && p.stm == 1 && !p.inCheck(1)) { string id = name(p); auto it = hits.find(id); if (it == hits.end() || a + v < it->second.a + it->second.v) { Hit h{p, a, v, first, ""}; for (auto& m : line) h.game += mv2str(m) + " "; hits[id] = h; } }
    const int off = n ? ((k2 ^ mix) * 0x9E3779B97F4A7C15ULL >> 33) % n : 0;
    if (left > 0) for (int i0 = 0; i0 < n; i0++) { const int i = (i0 + off) % n; Pos y = p; y.make(L[i]); line.push_back(L[i]); go(y, left - 1, a + (p.stm == 0), v + (p.stm == 1)); line.pop_back(); if (cut) return; }
    e = {k1, k2 | (u64)(left + 1)}; } };
int main(int argc, char** argv) { double secs = atof(argv[1]); int T = atoi(argv[2]); u64 seed = atoll(argv[3]); int maxp = atoi(argv[4]); const long long capN = argc > 5 ? atoll(argv[5]) : 6000000; const int bitsN = argc > 6 ? atoi(argv[6]) : 22, maxPawns = argc > 7 ? atoi(argv[7]) : 6, maxPieces = argc > 8 ? atoi(argv[8]) : 2; initAll(); initRoutes(T, 15);
  auto t0 = chrono::steady_clock::now(); auto el = [&] { return chrono::duration<double>(chrono::steady_clock::now() - t0).count(); }; mutex mu; long long arrays = 0, nodes = 0, stal = 0, bad = 0, cuts = 0, black[8] = {0}; map<int, long long> byPly, byMen; long long captured = 0, blockers = 0, pinned = 0, whiteMoves[12] = {0};
  struct Job { Hit h; unsigned absent; int wq; };
  auto whiteOff = [](Pos& p, int wq) { if (wq & 1) { p.take(0); p.take(1); p.cr &= ~WQ; } if (wq & 2) { p.take(7); p.take(6); p.cr &= ~WK; } };   /* without rook and knight of one side the first move is still a pawn or knight move */ vector<Job> jobs;
  parallel(T, [&](int t) { u64 r = seed * 0x9E3779B97F4A7C15ULL + t * 0xD6E8FEB86659FD93ULL + 1; auto rnd = [&] { r ^= r << 13; r ^= r >> 7; r ^= r << 17; return r * 0x2545F4914F6CDD1DULL >> 33; };
    while (el() < secs) { unsigned present = 1u << KE; int pawns = rnd() % (maxPawns + 1), pieces = rnd() % (maxPieces + 1); int wq = rnd() % 4; for (int i = 0; i < pawns; i++) present |= 1u << rnd() % 8; for (int i = 0; i < pieces; i++) present |= 1u << (8 + rnd() % 8); unsigned absent = 0xFFFF & ~present;
      const bool slider = present & (1u << RA | 1u << BC | 1u << QD | 1u << BF | 1u << RH);
      for (int first : {0, 1}) { if (first && slider) continue; Brute B(bitsN, capN); B.first = first; B.mix = rnd() * 0xD6E8FEB86659FD93ULL + rnd(); Pos p; p.init(first); for (int u = 0; u < 16; u++) if (absent >> u & 1) p.take(BHOME[u]); if (absent >> RH & 1) p.cr &= ~BK; if (absent >> RA & 1) p.cr &= ~BQ; whiteOff(p, wq); int lim = maxp - (first == 0 ? (maxp % 2 == 0) : (maxp % 2)); B.go(p, lim, 0, 0);
        lock_guard<mutex> g(mu); arrays++; nodes += B.nodes; cuts += B.cut; for (auto& x : B.hits) { stal++; byPly[x.second.a + x.second.v]++; byMen[__builtin_popcount(present)]++; jobs.push_back({x.second, absent, wq}); } } } });
  printf("%lld starts, %lld positions, %lld stopped at the limit, %lld different stalemates, %.0f s\n", arrays, nodes, cuts, stal, el()); for (auto& x : byPly) printf("  %d plies: %lld", x.first, x.second); puts(""); for (auto& x : byMen) printf("  %d Black men at the start: %lld", x.first, x.second); puts(""); fflush(stdout);
  // the program's verdict, with the numbers of moves really made; the absent men count as captured by extra White moves in Steps 1 and 2, but the price tables get the real captured set only
  const size_t maxJobs = argc > 9 ? atoll(argv[9]) : 20000; { u64 r = seed * 77 + 5; for (size_t i = jobs.size(); i > 1; i--) { r ^= r << 13; r ^= r >> 7; r ^= r << 17; swap(jobs[i - 1], jobs[r % i]); } if (jobs.size() > maxJobs) jobs.resize(maxJobs); }
  map<pair<int, int>, vector<int>> groups; for (size_t i = 0; i < jobs.size(); i++) groups[{jobs[i].h.a + __builtin_popcount(jobs[i].absent), jobs[i].h.v}].push_back(i); long long fail[6] = {0}, tested = 0, searched = 0, again = 0, gaveUp = 0;
  for (auto& G : groups) { A_MOVES = G.first.first; V_MOVES = G.first.second; initOptions(); atomic<size_t> next{0}; auto& J = G.second;
    parallel(T, [&](int) { Searcher S(18); for (size_t j; (j = next++) < J.size();) { const Job& x = jobs[J[j]]; const Pos& p = x.h.p; Setup F = setupOf(p); Info I; bool dfs = false; Lister Li; Li.only = &F; Li.found = [&](const Setup&) { dfs = true; }; Li.start();
          bool l = listed(F, A_MOVES, V_MOVES, I), cv = false, in = false, fnd = false, gave = false; if (l) { unsigned cap = 0; for (int u = 0; u < 16; u++) if (F.at[u] < 0 && !(x.absent >> u & 1)) cap |= 1u << u; I.cap15 = drop12(cap); CoverTest C; cv = C.possible(I); C.only = &p; cv = cv && C.possible(I); Completer M; M.only = &p; in = M.run(I, 1);
            Completer Q; if (Q.run(I, 4000000)) { S.setup(F, Q.out, J[j] + 1); S.nodeLimit = 300000; Pos q; q.init(x.h.first); for (int u = 0; u < 16; u++) if (x.absent >> u & 1) q.take(BHOME[u]); if (x.absent >> RH & 1) q.cr &= ~BK; if (x.absent >> RA & 1) q.cr &= ~BQ; whiteOff(q, x.wq); SEARCH(S, q, x.h.a); fnd = S.found; gave = S.aborted || (Q.cut && !S.found); } }
          lock_guard<mutex> g(mu); tested++; fail[0] += !dfs; fail[1] += !l; fail[2] += l && !cv; fail[3] += l && !in; fail[4] += l && !fnd && !gave; searched += l; again += fnd; gaveUp += gave; int c = 0; for (int u = 0; u < 16; u++) c += F.at[u] < 0 && !(x.absent >> u & 1); captured += c > 0; for (u64 z = I.pawns; l && z; z &= z - 1) { int s = lowest(z); if (s >= 24 && !(I.black >> (s - 8) & 1)) { blockers++; break; } }
          if (!dfs || !l || !cv || !in || (!fnd && !gave)) { if (bad++ < 10) printf("PROBLEM %d%d%d%d%d A %d V %d first %d: %s  | %s\n", dfs, l, cv, in, fnd, x.h.a, x.h.v, x.h.first, p.fen().c_str(), x.h.game.c_str()); } } }); }
  printf("%lld stalemates tested: refused by the listing %lld, by the conditions of Step 1 %lld, by the cover test %lld, White men not among the sets %lld, not found by the search %lld (found again %lld, stopped early %lld); with a capture %lld, with a White man in front of a pawn %lld; %lld problems, %.0f s\n", tested, fail[0], fail[1], fail[2], fail[3], fail[4], again, gaveUp, captured, blockers, bad, el()); return bad > 0; }
