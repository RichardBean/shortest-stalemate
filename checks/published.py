"""Are the published 19-ply stalemates in the list, move for move?   python3 published.py prefix number_of_setups"""
import sys, chess, re
G = {
 "Sam Loyd (Wikipedia, Stalemate; Peter Wong, chess.com)": "1.e3 a5 2.Qh5 Ra6 3.Qxa5 h5 4.Qxc7 Rah6 5.h4 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6",
 "the same with 4.h4 and 5.Qxc7 exchanged (Peter Wong)": "1.e3 a5 2.Qh5 Ra6 3.Qxa5 h5 4.h4 Rah6 5.Qxc7 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6",
 "Frederick Rhine (Wikipedia, Stalemate)": "1.d4 c5 2.dxc5 f6 3.Qxd7+ Kf7 4.Qxd8 Bf5 5.Qxb8 h5 6.Qxa8 Rh6 7.Qxb7 a6 8.Qxa6 Bh7 9.h4 Kg6 10.Qe6",
 "television series Mr. Robot (Peter Wong, chess.com)": "1.c4 h5 2.Qa4 a5 3.h4 Ra6 4.Qxa5 Rah6 5.Qxc7 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6",
 "Uri Blass, TalkChess, 18 February 2012": "1.c4 h5 2.h4 a5 3.Qa4 Ra6 4.Qxa5 Rah6 5.Qxc7 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6",
 "the same with 1.c3 (Ajedrecista, TalkChess, 18 February 2012)": "1.c3 h5 2.h4 a5 3.Qa4 Ra6 4.Qxa5 Rah6 5.Qxc7 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6",
 "the idea d3, Qd2 and Qxd3 (rjgibert, TalkChess, 18 February 2012)": "1.d3 a5 2.Qd2 Ra6 3.Qxa5 h5 4.Qxc7 Rah6 5.h4 f6 6.Qxd7+ Kf7 7.Qxb7 Qxd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6",
 "Morkar_the_Northman, chess.com forum, 7 December 2023, post 8": "1.e3 Na6 2.Qg4 f6 3.Qxd7+ Kf7 4.Qxd8 Bf5 5.Qxa8 h5 6.Qxb7 c6 7.Qxc6 Rh6 8.h4 Bh7 9.Qe6+ Kg6 10.Bxa6",
 "Upmark - Johansson, Borlange 1995 (Nemo_Nobody, chess.com, 2014)": "1.c4 h5 2.h4 a5 3.Qa4 Ra6 4.Qxa5 Rah6 5.Qxc7 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6",
 "puzzleprime.com, 18 March 2020": "1.h4 h5 2.c4 a5 3.Qa4 Ra6 4.Qxa5 Rah6 5.Qxc7 f6 6.Qxd7+ Kf7 7.Qxb7 Qd3 8.Qxb8 Qh7 9.Qxc8 Kg6 10.Qe6"}
where = {l.strip(): i for i in range(1, int(sys.argv[2]) + 1) for l in open("%s%d.txt" % (sys.argv[1], i))}
for n, g in G.items():
    b = chess.Board(); u = []
    for x in re.sub(r"\d+\.", " ", g).split(): m = b.parse_san(x); u.append(m.uci()); b.push(m)
    print("%-68s stalemate %s, in the list: %s  %s" % (n, b.is_stalemate(), " ".join(u) in where, b.board_fen()))
