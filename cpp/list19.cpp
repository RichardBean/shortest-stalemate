// Steps 1 and 2 only: every setup that has a White set by the definition of N2 (METHOD.md, section 5), in the format of the Rust program.
//   ./list19 A V threads out.txt [part parts]      (part of the pieces of Step 1, for several machines)
#include "common.h"
int main(int argc, char** argv) {
  const int A = atoi(argv[1]), V = atoi(argv[2]), threads = atoi(argv[3]); const size_t part = argc > 6 ? atoi(argv[5]) : 0, parts = argc > 6 ? atoi(argv[6]) : 1; time_t t0 = time(0);
  initAll(); A_MOVES = A; V_MOVES = V; initOptions(); initRoutes(threads, A - 1); mutex mu; atomic<size_t> next{0}; vector<Node> pieces; { Lister L; L.pieces = &pieces; L.splitAt = 9; L.start(); } shuffleList(pieces);
  printf("A = %d, V = %d, %d threads, part %zu of %zu, %zu pieces, ready after %lds\n", A, V, threads, part, parts, pieces.size(), (long)(time(0) - t0)); fflush(stdout);
  long long n1 = 0; vector<Info> kept; double c1 = 0, c2 = 0; long long byC[16] = {0};
  parallel(threads, [&](int) { long long n = 0, bc[16] = {0}; vector<Info> mine; CoverTest cover; cover.byDefinition = true; double c = cpu(); Lister L; L.found = [&](const Setup& F) { Info I; if (!listed(F, A, V, I)) return; n++; bc[I.c]++; if (cover.possible(I)) mine.push_back(I); };
    for (size_t j; (j = next++) < pieces.size();) if (j % parts == part) L.go(pieces[j]); lock_guard<mutex> g(mu); n1 += n; c1 += cpu() - c; for (int i = 0; i < 16; i++) byC[i] += bc[i]; kept.insert(kept.end(), mine.begin(), mine.end()); });
  printf("Step 1: N1(%d,%d) = %lld setups listed; %zu pass the cover test (%lds elapsed, %.0f s processor time)\n by number of captured Black men:", A, V, n1, kept.size(), (long)(time(0) - t0), c1); for (int i = 0; i < 16; i++) if (byC[i]) printf(" %d:%lld", i, byC[i]); printf("\n"); fflush(stdout);
  vector<Node>().swap(pieces); shuffleList(kept); next = 0; FILE* fo = fopen(argv[4], "w"); long long n2 = 0;
  parallel(threads, [&](int) { Completer C; C.byDefinition = true; double c = cpu(); string buf; long long n = 0; for (size_t j; (j = next++) < kept.size();) { if (!C.run(kept[j], 1)) continue; n++; buf += rustText(kept[j].F) + "\n"; if (buf.size() > 60000) { lock_guard<mutex> g(mu); fputs(buf.c_str(), fo); buf.clear(); } }
    lock_guard<mutex> g(mu); fputs(buf.c_str(), fo); n2 += n; c2 += cpu() - c; });
  fclose(fo); printf("Step 2: N2(%d,%d) = %lld (%lds elapsed, %.0f s processor time)\n", A, V, n2, (long)(time(0) - t0), c2); return 0; }
