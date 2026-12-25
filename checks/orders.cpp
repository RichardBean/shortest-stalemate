// The same question as neighbours.cpp, with all move orders: start from the 19 moves of a known game, replace up to `changes` of them by any other legal moves of the same side, and play them in every legal order.
//   ./orders final_positions.txt start_games.txt changes threads seconds table_bits out.txt
// None of the rules of METHOD.md are used, only legal moves and the test for stalemate (move generator of proof.cpp). A position is not searched twice when the same moves are still to come.
// Every stalemate is compared with the known final positions (piece placement); a new one is written to out.txt with its game.
#define main main_proof
#include "../cpp/proof.cpp"
#undef main
#include <unordered_set>
#include <fstream>
#include <sstream>
static inline u64 mix(u64 h, u64 x) { h ^= x + 0x9E3779B97F4A7C15ULL + (h << 6) + (h >> 2); h *= 0xff51afd7ed558ccdULL; return h ^ (h >> 32); }
int main(int argc, char** argv) { initAll(); unordered_set<string> known; { ifstream f(argv[1]); string s; while (f >> s) known.insert(s); } vector<vector<string>> G; { ifstream f(argv[2]); string s; while (getline(f, s)) { istringstream is(s); vector<string> v; string t; while (is >> t) v.push_back(t); if (v.size() == 19) G.push_back(v); } }
  const int K = atoi(argv[3]), threads = atoi(argv[4]); const double secs = atof(argv[5]); const int bits = atoi(argv[6]); FILE* out = fopen(argv[7], "w"); atomic<size_t> next{0}; atomic<long> states{0}, hits{0}, done{0}, lost{0}; atomic<bool> stop{false}; mutex mu; unordered_map<string, long> met; const time_t t0 = time(0);
  parallel(threads, [&](int) { vector<u64> tab(1ULL << bits); const u64 M = tab.size() - 1; for (;;) { size_t g = next++; if (g >= G.size() || stop) return; fill(tab.begin(), tab.end(), 0); long n = 0, full = 0; Move path[19]; struct Mv { int f, t, p; }; Mv mv[2][10]; int cnt[2] = {10, 9};
      for (int i = 0; i < 19; i++) { const string& s = G[g][i]; mv[i & 1][i >> 1] = {(s[0] - 'a') + 8 * (s[1] - '1'), (s[2] - 'a') + 8 * (s[3] - '1'), s.size() > 4 ? (int)string("pnbrqk").find(s[4]) : 0}; }
      unordered_map<string, pair<long, string>> here;
      function<void(const Pos&, int, int, int, int)> go = [&](const Pos& p, int i, int wm, int bm, int left) { if (stop) return;
        if (i == 19) { if (!p.stalemated()) return; string f = p.fen(); f = f.substr(0, f.find(' ')); auto& h = here[f]; if (h.first++ == 0) { for (int j = 0; j < 19; j++) h.second += (j ? " " : "") + mv2str(path[j]); } return; }
        u64 k = mix(i * 1048576ULL + left * 4194304ULL * 16 + wm * 1024ULL + bm, 12345); for (int c = 0; c < 2; c++) for (int t = 0; t < 6; t++) k = mix(k, p.bb[c][t]); k = mix(k, (u64)(p.ep + 1) * 256 + p.cr); if (!k) k = 1;
        u64 a = k & M; int tries = 0; while (tab[a] && tab[a] != k && tries < 32) { a = (a + 1) & M; tries++; } if (tab[a] == k) return; if (tries < 32) tab[a] = k; else full++;
        if ((++n & 65535) == 0 && time(0) - t0 > secs) stop = true;
        Move L[256]; const int m = p.legal(L), c = i & 1, mask = c ? bm : wm; for (int j = 0; j < m; j++) { int z = -1; for (int q = 0; q < cnt[c]; q++) if (!(mask >> q & 1) && mv[c][q].f == L[j].from && mv[c][q].t == L[j].to && mv[c][q].p == L[j].promo) { z = q; break; }
          if (z < 0 && !left) continue; Pos q = p; q.make(L[j]); path[i] = L[j]; if (z >= 0) go(q, i + 1, c ? wm : wm | 1 << z, c ? bm | 1 << z : bm, left); else go(q, i + 1, wm, bm, left - 1); } };
      Pos s; s.init(0); go(s, 0, 0, 0, K); states += n; lost += full; if (stop) return; done++; lock_guard<mutex> l(mu); for (auto& h : here) { hits += h.second.first; if (met[h.first]++ == 0 && !known.count(h.first)) { fprintf(out, "%s | %s\n", h.first.c_str(), h.second.second.c_str()); fflush(out); } } } });
  long fresh = 0; for (auto& m : met) fresh += !known.count(m.first); printf("%ld of %zu start games finished, up to %d moves changed, all orders, %ld positions searched, %.0f s, %ld not stored; %zu different final positions met, %ld of them NOT known\n", done.load(), G.size(), K, states.load(), difftime(time(0), t0), lost.load(), met.size(), fresh); }
