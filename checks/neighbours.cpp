// Is there a 19-ply stalemate near the known ones that the list does not have? None of the rules of METHOD.md are used here: only legal moves and the test for stalemate (move generator of proof.cpp).
//   ./neighbours all_games.txt start_games.txt changes threads seconds out.txt
// For every start game: play it again with up to `changes` of its 19 moves replaced by any other legal moves, in every possible way, the other moves kept (a line ends where a kept move is not legal).
// Every stalemate after 19 plies is looked up in all_games.txt; the ones that are not there are written to out.txt.
#define main main_proof
#include "../cpp/proof.cpp"
#undef main
#include <unordered_set>
#include <fstream>
#include <sstream>
static bool same(const Move& a, const Move& b) { return a.from == b.from && a.to == b.to && a.promo == b.promo; }
int main(int argc, char** argv) { initAll(); unordered_set<string> all; { ifstream f(argv[1]); string s; while (getline(f, s)) if (!s.empty()) all.insert(s); } vector<vector<string>> G; { ifstream f(argv[2]); string s; while (getline(f, s)) { istringstream is(s); vector<string> v; string t; while (is >> t) v.push_back(t); if (v.size() == 19) G.push_back(v); } }
  const int K = atoi(argv[3]), threads = atoi(argv[4]); const double secs = atof(argv[5]); FILE* out = fopen(argv[6], "w"); atomic<size_t> next{0}; atomic<long> nodes{0}, in{0}, notin{0}, done{0}; mutex mu; unordered_set<string> seen, fresh; const time_t t0 = time(0); atomic<bool> stop{false};
  parallel(threads, [&](int) { for (;;) { size_t g = next++; if (g >= G.size() || stop) return; const auto& W = G[g]; Move path[19]; long n = 0, a = 0; vector<string> hit;
      function<void(const Pos&, int, int)> go = [&](const Pos& p, int i, int left) { if (stop) return; if ((++n & 65535) == 0 && time(0) - t0 > secs) stop = true;
        if (i == 19) { Move L[256]; if (p.inCheck(1) || p.legal(L)) return; string s; for (int j = 0; j < 19; j++) s += (j ? " " : "") + mv2str(path[j]); hit.push_back(s); a++; return; }
        Move L[256]; const int m = p.legal(L); for (int j = 0; j < m; j++) { const bool keep = mv2str(L[j]) == W[i]; if (!keep && !left) continue; Pos q = p; q.make(L[j]); path[i] = L[j]; go(q, i + 1, left - !keep); } };
      Pos s; s.init(0); go(s, 0, K); nodes += n; if (stop) return; done++; lock_guard<mutex> l(mu); for (auto& h : hit) { if (all.count(h)) { in++; seen.insert(h); } else { notin++; if (fresh.insert(h).second) { fprintf(out, "%s\n", h.c_str()); fflush(out); } } } } });
  printf("%ld of %zu start games finished, up to %d moves changed, %ld positions, %.0f s; stalemates met %ld times: %zu different games that are in the list, %zu that are NOT in the list\n", done.load(), G.size(), K, nodes.load(), difftime(time(0), t0), in + notin, seen.size(), fresh.size()); }
