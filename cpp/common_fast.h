// helpers shared by the programs for the 19-ply list
#define main main_proof
#include "proof_fast.cpp"
#undef main
#include <time.h>
#include <iostream>
#include <sstream>
#include <fstream>
#include <map>
#include <unordered_map>
static double cpu() { timespec t; clock_gettime(CLOCK_THREAD_CPUTIME_ID, &t); return t.tv_sec + t.tv_nsec * 1e-9; }
static const int RORDER[16] = {8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7};
static string rustText(const Setup& F) { string r = to_string((int)F.castled); for (int u : RORDER) r += F.at[u] < 0 ? " x" : string(" ") + LETTER[F.ty[u]] + sq2str(F.at[u]); return r; }
static Setup parseRust(const string& l) { Setup F; stringstream s(l); int cv; s >> cv; F.castled = cv; for (int u : RORDER) { string w; s >> w; if (w == "x") { F.at[u] = -1; F.ty[u] = TYPE[u]; } else { F.ty[u] = string(LETTER).find(w[0]); F.at[u] = (w[1] - 'a') + 8 * (w[2] - '1'); } } return F; }
