// Test of the table that several threads share in big19f (struct Entry in proof_fast.cpp).
//   c++ -O2 -g -std=c++17 -fsanitize=thread -pthread -o table_test table_test.cpp;  ./table_test threads seconds
// All threads write to and read from a table with very few places. Every artificial position has a fixed largest number of White moves with which it is ever stored.
// If a reader could take a mixture of two entries for a valid one, it would sooner or later accept a position with more moves than that, or a position that was never stored.
#define main main_proof
#include "proof_fast.cpp"
#undef main
int main(int argc, char** argv) {
  const int threads = argc > 1 ? atoi(argv[1]) : 6; const double secs = argc > 2 ? atof(argv[2]) : 10; const int places = 4, positions = 64; vector<Searcher::Entry> shared(places); atomic<long long> writes{0}, hits{0}, wrong{0}; atomic<bool> stop{false};
  // the position number i: two keys, and stored with 1 + i % 9 White moves; odd numbers are never stored
  auto keyOf = [](u64 i, u64& k1, u64& k2) { auto mix = [](u64 z) { z = (z ^ z >> 30) * 0xBF58476D1CE4E5B9ULL; z = (z ^ z >> 27) * 0x94D049BB133111EBULL; return z ^ z >> 31; }; k1 = mix(2 * i + 1); k2 = mix(2 * i + 2) & ~255ULL; };
  thread clock([&] { this_thread::sleep_for(chrono::duration<double>(secs)); stop = true; });
  parallel(threads, [&](int t) { Searcher S(0); S.table = shared.data(); S.mask = places - 1; Rng r(t + 1); long long w = 0, h = 0, bad = 0;
    while (!stop.load(memory_order_relaxed)) for (int n = 0; n < 1000; n++) { const int i = r.below(positions), moves = 1 + i % 9; u64 k1, k2; keyOf(i, k1, k2);
      if (i % 2 == 0 && r.below(2)) { S.remember(k1, k2, moves); w++; continue; }
      const int ask = 1 + r.below(10); if (S.searchedBefore(k1, k2, ask)) { h++; bad += i % 2 || ask > moves; } }
    writes += w; hits += h; wrong += bad; });
  clock.join(); printf("%lld entries written, %lld accepted, %lld wrongly accepted\n", writes.load(), hits.load(), wrong.load()); return wrong ? 1 : 0; }
