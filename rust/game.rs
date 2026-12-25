// Step 3: exact search of legal games that end with Black stalemated in the setup F.
// Convention: at a node with Black to move and w White moves left Black has at most w moves left; with White to move and w left, Black has at most w-1.
use crate::base::*;
use crate::rules::*;
use crate::tsearch::*;

pub struct Zob { pub z: Vec<[u64; 64]>, pub ep: [u64; 65], pub ca: [u64; 16], pub stm: u64 } // z[color*96 + unit*6 + type]
impl Zob {
    pub fn new() -> Zob {
        let mut r = Rng(20261223);
        let mut z = vec![[0u64; 64]; 192]; for a in z.iter_mut() { for b in a.iter_mut() { *b = r.next(); } }
        let mut ep = [0u64; 65]; for x in ep.iter_mut() { *x = r.next(); } ep[64] = 0;
        let mut ca = [0u64; 16]; for x in ca.iter_mut() { *x = r.next(); }
        Zob { z, ep, ca, stm: r.next() }
    }
    pub fn key(&self, g: &Geo, p: &Pos) -> u64 {
        let mut k = self.ca[p.castle as usize] ^ if p.stm == 1 { self.stm } else { 0 };
        for c in 0..2 { for u in 0..16 { let s = p.sq[c][u]; if s < 64 { k ^= self.z[c * 96 + u * 6 + p.ty[c][u] as usize][s as usize]; } } }
        if p.ep < 64 {
            // only if a pawn stands ready to capture en passant
            let c = p.stm as usize; let src = if c == 0 { g.bp[p.ep as usize] } else { g.wp[p.ep as usize] };
            let mut any = false; for u in 8..16 { let s = p.sq[c][u]; if s < 64 && p.ty[c][u] == 0 && src >> s & 1 == 1 { any = true; } }
            if any { k ^= self.ep[p.ep as usize]; }
        }
        k ^ (p.bcast as u64).wrapping_mul(0x1234567890abcdef)
    }
}
/// A complete position, with the number of the setup it was searched for. The hash key only chooses the place in the table; a stored result is used only if everything here is equal.
/// Only pawns can change their type, so the types of the other units are left out.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct State { goal: u64, sq: [[u8; 16]; 2], pawns: [[u8; 8]; 2], flags: [u8; 4] }
impl State {
    #[inline(always)]
    pub fn new(p: &Pos, goal: u64) -> State {
        let mut s = State { goal, sq: p.sq, pawns: [[0; 8]; 2], flags: [p.stm, p.ep, p.castle, p.bcast] };
        for c in 0..2 { s.pawns[c].copy_from_slice(&p.ty[c][8..16]); }
        s
    }
}
/// positions searched without success; the number beside each is 1 + the number of White moves that were left, 0 for an empty place
pub struct TT { t: Vec<(State, u8)>, mask: usize }
impl TT {
    pub fn new(bits: usize) -> TT { TT { t: vec![(State::default(), 0); 1 << bits], mask: (1 << bits) - 1 } }
    #[inline(always)]
    pub fn failed(&self, k: u64, w: i32, s: &State) -> bool { let i = k as usize & self.mask; [i, i ^ 1].iter().any(|&j| { let e = &self.t[j]; e.1 as i32 > w && e.0 == *s }) }
    #[inline(always)]
    pub fn store(&mut self, k: u64, w: i32, s: State) {
        let i = k as usize & self.mask; let n = w as u8 + 1;
        if self.t[i].1 > 0 && self.t[i].0 == s { self.t[i].1 = self.t[i].1.max(n); return; }
        if self.t[i].1 <= n { self.t[i ^ 1] = self.t[i]; self.t[i] = (s, n); } else { self.t[i ^ 1] = (s, n); }
    }
}

pub struct Goal {
    pub su: Setup, pub cm: u16,
    pub tri: Vec<(u8, u8, u8)>,  // unit, type, square
    pub ts: Vec<Vec<u16>>,       // White sets as lists of indices into tri
}
impl Goal {
    pub fn new(su: &Setup, sets: &[Vec<(u8, u8)>]) -> Goal {
        let mut cm = 0u16; for u in 0..16 { if su.sq[u] == 64 { cm |= 1 << u; } }
        let mut tri: Vec<(u8, u8, u8)> = vec![]; let mut ts = vec![];
        for s in sets {
            let mut l = vec![];
            for &(sl, x) in s {
                let t = (slot_unit(sl as usize) as u8, slot_type(sl as usize) as u8, x);
                let i = match tri.iter().position(|y| *y == t) { Some(i) => i, None => { tri.push(t); tri.len() - 1 } };
                l.push(i as u16);
            }
            ts.push(l);
        }
        Goal { su: *su, cm, tri, ts }
    }
}

/// least number of moves of a Black unit from (tc, x) to (tf, y) when the squares obs can never be used; 99 if more than maxd
pub fn dist_obs(tc: usize, x: usize, tf: usize, y: usize, obs: u64, maxd: i32) -> i32 {
    if tc == tf && x == y { return 0; }
    let e = !obs; let goal = bit(y);
    if tc == P {
        let mut fp = bit(x); let mut ft = 0u64; let mut seen = 0u64;
        for d in 1..=maxd {
            let np = bpquiet(fp, e) | (bpcap(fp) & e);
            let mut nt = 0u64;
            if tf != P {
                if ft != 0 { nt = mvset(tf, ft, e) & e & !seen; }
                nt |= np & RANK1 & !seen; seen |= nt;
                if nt & goal != 0 { return d; }
            } else if np & goal != 0 { return d; }
            fp = np & !RANK1; ft = nt;
            if fp == 0 && ft == 0 { break; }
        }
        return 99;
    }
    if tc != tf { return 99; }
    let mut fr = bit(x); let mut seen = fr;
    for d in 1..=maxd {
        fr = mvset(tc, fr, e) & e & !seen;
        if fr & goal != 0 { return d; }
        if fr == 0 { break; }
        seen |= fr;
    }
    99
}

pub struct Need { pub need: i32, pub perm: u64 }

/// lower bound for the moves the surviving Black units still need (Rule 1 from the current squares).
/// perm: squares of units that can never move again in a game that reaches F with at most bl further Black moves.
pub fn black_need(pos: &Pos, su: &Setup, bl: i32) -> Option<Need> {
    let st = su.st;
    if pos.bcast != 0 && pos.bcast != st { return None; }
    let pend = st != 0 && pos.bcast == 0;
    if pend && pos.castle & (if st == 1 { 4 } else { 8 }) == 0 { return None; }
    let csq = if !pend { 0 } else if st == 1 { bit(61) | bit(62) } else { bit(57) | bit(58) | bit(59) };
    let mut permp = 0u64; let mut sp = 0u64; let mut base = if pend { 1 } else { 0 };
    let mut mv = [(0u8, 0u8, 0u8, 0u8); 16]; let mut nm = 0;
    for u in 0..16usize {
        if su.sq[u] == 64 { continue; }
        let mut cur = pos.sq[1][u] as usize; let ct = pos.ty[1][u];
        if cur == 64 { return None; }
        if pend && is_castled_unit(st, u) {
            cur = if u == 4 { if st == 1 { 62 } else { 58 } } else if st == 1 { 61 } else { 59 };
            mv[nm] = (ct, cur as u8, su.ty[u], su.sq[u]); nm += 1;
            continue;
        }
        if cur == su.sq[u] as usize && ct == su.ty[u] {
            if ct == 0 { permp |= bit(cur); } else if csq >> cur & 1 == 1 { base += 2; } else { sp |= bit(cur); }
        } else { mv[nm] = (ct, cur as u8, su.ty[u], su.sq[u]); nm += 1; }
    }
    if base > bl { return None; }
    let sum = |obs: u64, lim: i32| -> i32 {
        let mut x = base;
        for i in 0..nm { let m = mv[i]; let d = dist_obs(m.0 as usize, m.1 as usize, m.2 as usize, m.3 as usize, obs, lim - x); if d >= 99 { return 999; } x += d; if x > lim { return 999; } }
        x
    };
    let l0 = sum(permp, bl);
    if l0 > bl { return None; }
    let mut best = if sp == 0 { l0 } else { sum(permp | sp, bl) };
    if best > l0 {
        // some settled pieces may step aside and come back
        let v: Vec<usize> = Bits(sp).collect();
        for r in 1u32..(1 << v.len()) {
            let j = 2 * r.count_ones() as i32;
            if j + l0 >= best || j + l0 > bl { continue; }
            let mut o = permp; for i in 0..v.len() { if r >> i & 1 == 0 { o |= bit(v[i]); } }
            let x = sum(o, bl - j) + j;
            if x < best { best = x; }
        }
        if best > bl { return None; }
    }
    Some(Need { need: best, perm: permp | if l0 + 2 > bl { sp } else { 0 } })
}

const M: usize = NF;
type Grid = [[u64; M]; M]; // [quiet moves][price]

/// squares reachable on a board where only the squares obs are closed; z[p] = squares where a unit of C can be captured after p more moves
fn reach(t: usize, cur: &mut Grid, cum: &mut Grid, promo: &mut Grid, q: usize, sg: usize, z: &[u64; M], obs: u64) {
    let e = !obs;
    for a in 0..=q {
        for p in 0..=sg {
            let mut dom = 0u64;
            if a > 0 { dom |= cum[a - 1][p]; }
            if p > 0 { dom |= cum[a][p - 1]; }
            let mut fr = cur[a][p] & !dom; let mut all = 0u64; let mut mq = 0u64; let mut mc = 0u64;
            while fr != 0 {
                all |= fr;
                let (x, y);
                if t == P { promo[a][p] |= fr & RANK8; let f2 = fr & !RANK8; x = wpquiet(f2, e); y = wpcap(f2) & e; } else { x = mvset(t, fr, e) & e; y = x; }
                mq |= x; mc |= y;
                fr = y & z[0] & !all & !dom;
            }
            cum[a][p] = dom | all;
            if all != 0 {
                for pp in 1..=(sg - p) { cur[a][p + pp] |= mc & z[pp]; }
                if a < q { cur[a + 1][p] |= mq; }
            }
        }
    }
}

/// prices of the units still to be captured, from the current position
pub fn price_sets(pos: &Pos, su: &Setup, cm: u16, sg: usize, perm: u64) -> [u64; M] {
    let mut z = [0u64; M];
    let e = !perm;
    let pend = su.st != 0 && pos.bcast == 0;
    for u in 0..16usize {
        if cm >> u & 1 == 0 { continue; }
        let mut x = pos.sq[1][u] as usize; if x == 64 { continue; }
        if pend && is_castled_unit(su.st, u) { x = if su.st == 1 { 61 } else { 59 }; }
        let t = pos.ty[1][u] as usize;
        z[0] |= bit(x);
        if t == P {
            let mut fp = bit(x); let mut ft = 0u64;
            for p in 1..=sg {
                let np = bpquiet(fp, e) | (bpcap(fp) & e);
                let nt = if ft != 0 { (mvset(Q, ft, e) | knightset(ft)) & e } else { 0 } | (np & RANK1);
                z[p] |= np | nt; fp = np & !RANK1; ft = nt;
            }
            if pos.stm == 0 && pos.ep < 64 && x + 8 == pos.ep as usize { z[0] |= bit(pos.ep as usize); }
        } else {
            let mut fr = bit(x); let mut seen = fr;
            for p in 1..=sg { fr = mvset(t, fr, e) & e & !seen; if fr == 0 { break; } seen |= fr; z[p] |= fr; }
        }
    }
    z
}

/// which White sets can still be completed? (Rule 4 from the current squares.) act: indices into goal.ts
pub fn feasible_sets(pos: &Pos, goal: &Goal, wl: i32, bl: i32, nd: &Need, act: &[u32], out: &mut Vec<u32>) {
    out.clear();
    let mut ncap = 0; for u in 0..16 { if goal.cm >> u & 1 == 1 && pos.sq[1][u] < 64 { ncap += 1; } }
    let q = wl - ncap; let sg = bl - nd.need;
    if q < 0 || sg < 0 { return; }
    if q >= M as i32 || sg >= M as i32 { out.extend_from_slice(act); return; } // outside the tables: no pruning
    let (q, sg) = (q as usize, sg as usize);
    let z = price_sets(pos, &goal.su, goal.cm, sg, nd.perm);
    let mut grids: Vec<Option<Box<[Grid; 6]>>> = (0..16).map(|_| None).collect();
    let nt = goal.tri.len();
    let mut vec: Vec<[u8; NF]> = vec![[255; NF]; nt];
    'ts: for &ti in act {
        let mut h = [0u8; NF]; let mut triv = true;
        for &ix in &goal.ts[ti as usize] {
            let ix = ix as usize; let (u, t, y) = goal.tri[ix]; let (u, t, y) = (u as usize, t as usize, y as usize);
            if vec[ix][0] == 255 {
                let mut v = [INF; NF];
                let x = pos.sq[0][u] as usize;
                if x < 64 && nd.perm >> y & 1 == 0 {
                    let ct = pos.ty[0][u] as usize;
                    if ct == t && x == y { v = [0; NF]; }
                    else if ct == t || ct == P {
                        if grids[u].is_none() {
                            let mut gr: Box<[Grid; 6]> = Box::new([[[0; M]; M]; 6]);
                            let mut cur: Grid = [[0; M]; M]; let mut promo: Grid = [[0; M]; M];
                            cur[0][0] = bit(x);
                            if u == 4 { if pos.castle & 1 != 0 { cur[0][0] |= bit(6); } if pos.castle & 2 != 0 { cur[0][0] |= bit(2); } }
                            reach(ct, &mut cur, &mut gr[ct], &mut promo, q, sg, &z, nd.perm);
                            if ct == P && promo.iter().any(|r| r.iter().any(|&b| b != 0)) {
                                for t2 in 1..5 { let mut c2 = promo; let mut d = [[0u64; M]; M]; reach(t2, &mut c2, &mut gr[t2], &mut d, q, sg, &z, nd.perm); }
                            }
                            grids[u] = Some(gr);
                        }
                        let gr = &grids[u].as_ref().unwrap()[t];
                        for a in 0..=q { for p in 0..=sg { if gr[a][p] >> y & 1 == 1 { v[a] = p as u8; break; } } }
                    }
                }
                vec[ix] = v;
            }
            let v = &vec[ix];
            if v[0] == 0 { continue; }
            if v[q] == INF { continue 'ts; }
            h = conv(&h, v, q); triv = false;
        }
        if triv || h[q] as usize <= sg { out.push(ti); }
    }
}

pub struct Game<'a> {
    pub g: &'a Geo, pub zob: &'a Zob, pub goal: &'a Goal, pub tt: &'a mut TT, pub salt: u64, // salt: a different number for every setup searched with the same table
    pub nodes: u64, pub limit: u64, pub path: Vec<Mv>, pub found: Option<Vec<Mv>>, pub aborted: bool, pub target: bool, // target: (tests only) reaching F with a White set of the goal counts as success
}
impl<'a> Game<'a> {
    /// White to move, wl White moves left, Black at most wl-1
    pub fn white(&mut self, pos: &Pos, wl: i32, act: &[u32]) -> bool {
        if wl <= 0 { return false; }
        self.nodes += 1; if self.nodes > self.limit { self.aborted = true; return false; }
        let key = self.zob.key(self.g, pos) ^ self.salt; let state = State::new(pos, self.salt);
        if self.tt.failed(key, wl, &state) { return false; }
        let mut ncap = 0; for u in 0..16 { if self.goal.cm >> u & 1 == 1 && pos.sq[1][u] < 64 { ncap += 1; } }
        let quiet_ok = wl - ncap >= 1;
        let nd = match black_need(pos, &self.goal.su, wl - 1) { Some(x) => x, None => return false };
        let mut ms = Vec::with_capacity(64); pos.gen(self.g, &mut ms);
        let mut act2 = Vec::with_capacity(act.len());
        for m in &ms {
            if m.cap == 255 { if !quiet_ok { continue; } } else if self.goal.cm >> m.cap & 1 == 0 { continue; }
            let np = pos.make(m);
            if np.in_check(self.g, 0) { continue; }
            feasible_sets(&np, self.goal, wl - 1, wl - 1, &nd, act, &mut act2);
            if act2.is_empty() { continue; }
            self.path.push(*m);
            let a2 = act2.clone();
            if self.black(&np, wl - 1, &a2) { return true; }
            self.path.pop();
            if self.aborted { return false; }
        }
        self.tt.store(key, wl, state);
        false
    }
    /// Black to move, wl White moves left, Black at most wl
    pub fn black(&mut self, pos: &Pos, wl: i32, act: &[u32]) -> bool {
        self.nodes += 1; if self.nodes > self.limit { self.aborted = true; return false; }
        let su = &self.goal.su;
        let mut same = pos.bcast == su.st;
        if same { for u in 0..16 { if pos.sq[1][u] != su.sq[u] || (su.sq[u] < 64 && pos.ty[1][u] != su.ty[u]) { same = false; break; } } }
        if wl == 0 && !same { return false; }
        if self.target && same && self.goal.ts.iter().any(|t| t.iter().all(|&ix| { let (u, ty, s) = self.goal.tri[ix as usize]; pos.sq[0][u as usize] == s && pos.ty[0][u as usize] == ty })) { self.found = Some(self.path.clone()); return true; }
        let key = self.zob.key(self.g, pos) ^ self.salt; let state = State::new(pos, self.salt);
        if self.tt.failed(key, wl, &state) { return false; }
        let mut ms = Vec::with_capacity(64); pos.legal(self.g, &mut ms);
        if ms.is_empty() {
            if !same || pos.in_check(self.g, 1) { return false; } // checkmate, or a stalemate that belongs to another setup
            self.found = Some(self.path.clone()); return true;
        }
        if wl > 0 {
            let mut act2: Vec<u32> = Vec::with_capacity(act.len()); let mut act3: Vec<u32> = Vec::with_capacity(act.len());
            for m in &ms {
                let np = pos.make(m);
                let nd = match black_need(&np, su, wl - 1) { Some(x) => x, None => continue };
                let src: &[u32] = if m.cap != 255 {
                    act3.clear();
                    for &t in act { if !self.goal.ts[t as usize].iter().any(|&ix| self.goal.tri[ix as usize].0 == m.cap) { act3.push(t); } }
                    &act3
                } else { act };
                feasible_sets(&np, self.goal, wl, wl - 1, &nd, src, &mut act2);
                if act2.is_empty() { continue; }
                self.path.push(*m);
                let a2 = act2.clone();
                if self.white(&np, wl, &a2) { return true; }
                self.path.pop();
                if self.aborted { return false; }
            }
        }
        self.tt.store(key, wl, state);
        false
    }
}
