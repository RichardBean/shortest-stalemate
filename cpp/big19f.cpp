// All threads together on one setup after another, with one shared table (for the largest setups):
//   ./big19f A V threads list.txt tablebits first(0 White, 1 Black, 2 both)
// A search is finished when one thread has completed it, or has found a stalemate. The threads try the moves in different orders. For the shared table see struct Entry in proof_fast.cpp.
// One line per setup. A line "REFUSED" is a setup of the list that does not satisfy the definition of N1 (METHOD.md, section 5); the program then ends with status 1.
#include "common_fast.h"
#include <new>
#include <sys/mman.h>
int main(int argc, char** argv) {
  if (argc < 7) { fprintf(stderr, "usage: big19f A V threads list.txt tablebits first(0 White, 1 Black, 2 both)\n"); return 2; }
  const int A = atoi(argv[1]), V = atoi(argv[2]), threads = atoi(argv[3]), bits = atoi(argv[5]), first = atoi(argv[6]); ifstream f(argv[4]); if (!f) { fprintf(stderr, "cannot read %s\n", argv[4]); return 2; }
  initAll(); A_MOVES = A; V_MOVES = V; initOptions(); initRoutes(threads, A - 1); vector<string> list; { string l; while (getline(f, l)) list.push_back(l); }
  typedef Searcher::Entry Entry; const size_t size = 1ULL << bits; void* room = mmap(nullptr, sizeof(Entry) * size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0); if (room == MAP_FAILED) { fprintf(stderr, "no memory for the table\n"); return 2; }
#ifdef MADV_HUGEPAGE
  madvise(room, sizeof(Entry) * size, MADV_HUGEPAGE);
#endif
  Entry* T = (Entry*)room; parallel(threads, [&](int t) { for (size_t i = size / threads * t, e = t == threads - 1 ? size : size / threads * (t + 1); i < e; i++) new (T + i) Entry; });
  int refused = 0, open = 0;
  for (size_t j = 0; j < list.size(); j++) { Info I; if (!listed(parseRust(list[j]), A, V, I)) { refused++; printf("%s | REFUSED\n", list[j].c_str()); fflush(stdout); continue; }
    timespec a, b; clock_gettime(CLOCK_MONOTONIC, &a); Completer W; W.run(I, SIZE_MAX); mutex mu; long long nodes = 0; double c = 0; bool found = false, finished = true; string game;
    for (int side : {1, 0}) if (first == 2 || side == first) if (!found) { atomic<bool> stop{false}; bool done = false;
      parallel(threads, [&](int t) { double c0 = cpu(); Searcher S(0); S.table = T; S.mask = size - 1; S.order = t * 0xD6E8FEB86659FD93ULL; S.stop = &stop; S.setup(I.F, W.out, j + 1); Pos p; p.init(side); S.start(p, side ? min(A, V) : min(A, V + 1));
        if (S.found || !S.aborted) stop = true; lock_guard<mutex> g(mu); nodes += S.nodes; c += cpu() - c0; if (S.found) { found = true; game = S.game; } else if (!S.aborted) done = true; });
      finished &= done; }
    clock_gettime(CLOCK_MONOTONIC, &b); open += !found && !finished; printf("%s | %zu sets, %lld positions, %.1f s elapsed, %.0f s processor time, %s %s\n", rustText(I.F).c_str(), W.out.size(), nodes, b.tv_sec - a.tv_sec + (b.tv_nsec - a.tv_nsec) * 1e-9, c, found ? "STALEMATE" : finished ? "none" : "NOT FINISHED", game.c_str()); fflush(stdout); }
  return refused || open ? 1 : 0; }
