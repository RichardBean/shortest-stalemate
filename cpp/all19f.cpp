// Every setup of a long list, one thread per setup (the full 19-ply run of the second program):
//   ./all19f A V threads list.txt tablebits first(0 White, 1 Black, 2 both) seconds out.txt over.txt [priority.txt]
// out.txt:  one line per setup: line number in list.txt (from 1), White sets, positions, verdict (0 no stalemate, 1 stalemate, 2 stopped after the given number of seconds, 3 refused by the definition of N1).
//           A second start with the same files skips the setups that already have a verdict.
// over.txt: the setups that were stopped; big19f searches them afterwards with all threads together.
// priority.txt: setups to be searched first, in this order (the largest ones, so that no thread is left alone with one at the end). The others follow in random order.
#include "common_fast.h"
int main(int argc, char** argv) {
  const int A = atoi(argv[1]), V = atoi(argv[2]), threads = atoi(argv[3]), bits = atoi(argv[5]), first = atoi(argv[6]); const double limit = atof(argv[7]); const time_t t0 = time(0);
  initAll(); A_MOVES = A; V_MOVES = V; initOptions(); initRoutes(threads, A - 1);
  vector<string> list; { ifstream f(argv[4]); string l; while (getline(f, l)) list.push_back(l); }
  vector<char> state(list.size(), 0); size_t old = 0; { ifstream f(argv[8]); string l; while (getline(f, l)) { size_t i; long long s, n; int v; if (sscanf(l.c_str(), "%zu %lld %lld %d", &i, &s, &n, &v) == 4 && i >= 1 && i <= list.size() && !state[i - 1]) { state[i - 1] = 1; old++; } } }
  vector<uint32_t> order; { vector<uint32_t> rest; unordered_map<string, uint32_t> where; if (argc > 10) { for (size_t i = 0; i < list.size(); i++) where[list[i]] = i; ifstream f(argv[10]); string l; while (getline(f, l)) { auto it = where.find(l); if (it != where.end() && !state[it->second]) { order.push_back(it->second); state[it->second] = 2; } } }
    for (size_t i = 0; i < list.size(); i++) if (!state[i]) rest.push_back(i); shuffleList(rest); order.insert(order.end(), rest.begin(), rest.end()); }
  printf("A = %d, V = %d, %d threads, %zu setups, %zu already done, %zu to do, ready after %lds\n", A, V, threads, list.size(), old, order.size(), (long)(time(0) - t0)); fflush(stdout);
  FILE* out = fopen(argv[8], "a"); FILE* over = fopen(argv[9], "a"); if (!out || !over) { printf("cannot write\n"); return 1; }
  mutex mu; atomic<size_t> next{0}; long long done = 0, with = 0, searched = 0, nodes = 0, hits = 0, stopped = 0, refused = 0; double used = 0, longest = 0;
  vector<atomic<bool>> stop(threads); vector<atomic<long>> since(threads); for (int t = 0; t < threads; t++) { stop[t] = false; since[t] = 0; }
  auto ms = [] { timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000L + t.tv_nsec / 1000000; }; atomic<bool> finished{false};
  auto report = [&](const char* w) { printf("%s[%lds] %lld of %zu done, %lld with White sets, %lld searched, %lld positions, %lld stalemates, %lld stopped, %lld refused, %.0f s processor time, longest %.1f s\n", w, (long)(time(0) - t0), done, order.size(), with, searched, nodes, hits, stopped, refused, used, longest); fflush(stdout); fflush(out); };
  thread monitor([&] { long last = ms(); while (!finished) { this_thread::sleep_for(chrono::milliseconds(500)); long n = ms(); for (int t = 0; t < threads; t++) { long s = since[t]; if (s && n - s > limit * 1000) stop[t] = true; } if (n - last > 30000) { last = n; lock_guard<mutex> g(mu); report(""); } } });
  parallel(threads, [&](int t) { Completer W; Searcher S(bits); S.stop = &stop[t];
    for (size_t j; (j = next++) < order.size();) { const uint32_t i = order[j]; Info I; int verdict = 0; size_t sets = 0; long long n = 0; double c = cpu(); stop[t] = false; since[t] = ms();
      if (!listed(parseRust(list[i]), A, V, I)) verdict = 3;
      else { W.run(I, SIZE_MAX); sets = W.out.size(); if (sets) { S.setup(I.F, W.out, i + 1); if (first == 2) S.run(A, V); else { Pos p; p.init(first); S.start(p, first ? min(A, V) : A); } n = S.nodes; verdict = S.found ? 1 : S.aborted ? 2 : 0; } }
      since[t] = 0; c = cpu() - c; lock_guard<mutex> g(mu); done++; with += sets > 0; searched += n > 0; nodes += n; used += c; longest = max(longest, c); hits += verdict == 1; stopped += verdict == 2; refused += verdict == 3;
      if (verdict == 1) { printf("STALEMATE %s | %s\n", list[i].c_str(), S.game.c_str()); fflush(stdout); } if (verdict == 2) { fprintf(over, "%s\n", list[i].c_str()); fflush(over); }
      fprintf(out, "%u %zu %lld %d\n", i + 1, sets, n, verdict); } });
  finished = true; monitor.join(); report("DONE "); fclose(out); fclose(over); return 0; }
