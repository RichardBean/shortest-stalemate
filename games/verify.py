"""Replay every game with python-chess: every move legal, stalemate at the end and not before, 19 plies, Black to move; the final setup of Black must be the stated one.
Usage: python3 verify.py setups.txt prefix out.tsv worker workers        (games of setup number i are in prefix<i>.txt, sorted)
out.tsv: setup number, board, White's castling rights, number of games, first game in alphabetical order"""
import sys, chess, collections
setups = [l.strip() for l in open(sys.argv[1])]; prefix, out, worker, workers = sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
START = "a8 b8 c8 d8 e8 f8 g8 h8 a7 b7 c7 d7 e7 f7 g7 h7".split()
res = open(out, "w"); total = nodes = 0
for i in range(worker, len(setups), workers):
    games = sorted(l.split() for l in open("%s%d.txt" % (prefix, i + 1))); assert len({tuple(g) for g in games}) == len(games), "a game twice"
    f = setups[i].split(); want = {}; castled = int(f[0])
    for home, x in zip(START, f[1:]): want[home] = None if x == "x" else (x[0], x[1:])
    b = chess.Board(); where = [{s: s for s in START}]; stack = []; found = collections.OrderedDict(); how = [0]
    for g in games:
        k = 0
        while k < len(stack) and k < len(g) and stack[k] == g[k]: k += 1
        while len(stack) > k: b.pop(); stack.pop(); where.pop(); how.pop()
        assert len(g) == 19, g
        for u in g[k:]:
            m = chess.Move.from_uci(u); nodes += 1
            assert not b.is_game_over(claim_draw=False), ("over too early", g); assert b.is_legal(m), ("illegal", g, u)
            w = dict(where[-1]); h = how[-1]; a, z = u[:2], u[2:4]                                  # w: square of every Black man that is still there -> its home square
            if b.turn == chess.WHITE:
                if b.is_en_passant(m): del w[z[0] + str(int(z[1]) - 1)]
                elif b.is_capture(m): del w[z]
            else:
                if b.is_castling(m): r = ("h8", "f8", 1) if z == "g8" else ("a8", "d8", 2); w[r[1]] = w.pop(r[0]); h = r[2]
                w[z] = w.pop(a)
            b.push(m); stack.append(u); where.append(w); how.append(h)
        assert b.is_stalemate() and b.turn == chess.BLACK, ("no stalemate", g)
        have = {h: None for h in START}
        for s, h in where[-1].items(): have[h] = (b.piece_at(chess.parse_square(s)).symbol().upper(), s)
        assert have == want and how[-1] == castled, ("other setup", g, have)
        key = (b.board_fen(), "".join(c for c, r in (("K", chess.BB_H1), ("Q", chess.BB_A1)) if b.clean_castling_rights() & r) or "-")
        if key in found: found[key][0] += 1
        else: found[key] = [1, " ".join(g)]
    for (board, cr), (n, g) in found.items(): res.write("%d\t%s\t%s\t%d\t%s\n" % (i + 1, board, cr, n, g))
    total += len(games)
res.close(); print("worker %d: %d games replayed with python-chess %s, %d moves checked, all legal and all stalemate after 19 plies" % (worker, total, chess.__version__, nodes))
