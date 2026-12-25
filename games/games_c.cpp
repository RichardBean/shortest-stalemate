// Every game of at most 10 White and 9 Black moves (White first) that ends in stalemate with a given final setup of Black, one line per game.
//   ./games_c setups.txt out_prefix threads slack
// Uses the reference program proof.cpp unchanged: its move generator and its rules for positions from which the setup can no longer be reached.
// First the number of completions of every position is counted (each position once), then the games are written out along the positions with at least one completion.
// slack > 0 weakens the rules for White's men (more positions are looked at; the result must stay the same); slack > 7 switches them off.
#define main main_proof
#include "../cpp/proof.cpp"
#undef main
#include <unordered_map>
#include <sstream>
#include <fstream>
static Setup parseRust(const string& l) { Setup F; stringstream s(l); int cv; s >> cv; F.castled = cv; static const int U[16] = {8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7};
  for (int u : U) { string w; s >> w; if (w == "x") { F.at[u] = -1; F.ty[u] = TYPE[u]; } else { F.ty[u] = string(LETTER).find(w[0]); F.at[u] = (w[1] - 'a') + 8 * (w[2] - '1'); } } return F; }
struct Key { u64 a, b; bool operator==(const Key& o) const { return a == o.a && b == o.b; } }; struct Hash { size_t operator()(const Key& k) const { return k.a ^ k.b * 0x9E3779B97F4A7C15ULL; } };
struct Lister19 : Searcher { unordered_map<Key, u64, Hash> memo; FILE* out = nullptr; u64 written = 0; Lister19() : Searcher(1) {}
  Key key(const Pos& p, int w) { u64 k1, k2; keys(p, k1, k2); return {k1, k2 | (u64)w}; }
  bool allowed(const Pos& p, const Move& m, int q, int& x) const { x = -1; if (p.stm == 0) { x = p.unit[m.flag & EN_PASSANT ? m.to - 8 : m.to]; if (x < 0 ? q < 1 : !(captured >> (x - 16) & 1)) return false; return !(x >= 0 && F.castled && !(p.cr & (B_DID_K | B_DID_Q)) && x == 16 + (F.castled == 1 ? RH : RA)); }
    return !((m.flag & CASTLE_K && F.castled != 1) || (m.flag & CASTLE_Q && F.castled != 2)); }
  int left(const Pos& p) const { int still = 0; for (unsigned z = captured; z; z &= z - 1) still += p.sq[16 + __builtin_ctz(z)] >= 0; return still; }
  u64 count(const Pos& p, int w) { const int still = left(p), q = w - still; int spare; bool solidNow; if (q < 0 || !blackPossible(p, p.stm == 0 ? w - 1 : w, spare, solidNow)) return 0;
    const Key k = key(p, w); auto it = memo.find(k); if (it != memo.end()) return it->second; nodes++; u64 total = 0;
    if (slack > 7 || whitePossible(p, q + slack, spare + slack, solidNow && !slack)) { Move L[256]; int n = p.legal(L), x; for (int i = 0; i < n; i++) { if (!allowed(p, L[i], q, x)) continue; Pos y = p; y.make(L[i]);
        if (p.stm == 1) total += count(y, w); else if (still - (x >= 0) == 0 && reached(y)) total++; else if (w > 1) total += count(y, w - 1); } }
    return memo[k] = total; }
  void write(const Pos& p, int w) { const int still = left(p), q = w - still; Move L[256]; int n = p.legal(L), x; for (int i = 0; i < n; i++) { if (!allowed(p, L[i], q, x)) continue; Pos y = p; y.make(L[i]); line.push_back(L[i]);
      if (p.stm == 0 && still - (x >= 0) == 0 && reached(y)) { string g; for (auto& z : line) g += (g.empty() ? "" : " ") + mv2str(z); fprintf(out, "%s\n", g.c_str()); written++; }
      else if (p.stm == 1 ? count(y, w) : w > 1 && count(y, w - 1)) write(y, p.stm == 1 ? w : w - 1); line.pop_back(); } } };
int main(int argc, char** argv) { initAll(); A_MOVES = 10; V_MOVES = 9; initOptions(); initRoutes(8, 9); vector<pair<string, Info>> all; ifstream f(argv[1]); string l; while (getline(f, l)) { Info I; if (listed(parseRust(l), 10, 9, I)) all.push_back({l, I}); else printf("REFUSED %s\n", l.c_str()); }
  const int threads = atoi(argv[3]); mutex mu; atomic<size_t> next{0}; parallel(threads, [&](int) { for (size_t j; (j = next++) < all.size();) { Completer W; Lister19 S; S.slack = atoi(argv[4]); W.run(all[j].second, SIZE_MAX); S.setup(all[j].second.F, W.out, j + 1); Pos p; p.init(0); S.line.clear(); const u64 n = S.count(p, 10); const long long pos = S.nodes;
      S.out = fopen((string(argv[2]) + to_string(j + 1) + ".txt").c_str(), "w"); if (n) S.write(p, 10); fclose(S.out); lock_guard<mutex> g(mu); printf("%zu | %s | %zu White sets | %llu games counted, %llu written | %lld positions\n", j + 1, all[j].first.c_str(), W.out.size(), (unsigned long long)n, (unsigned long long)S.written, pos); fflush(stdout); } }); }
