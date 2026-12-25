// Geometry, move generator with unit identities, perft.
// Written from scratch (independent check, 23 Dec 2026). "White" = stalemating side (ranks 1,2), "Black" = stalemated side.
pub const P: usize = 0;
pub const N: usize = 1;
pub const B: usize = 2;
pub const R: usize = 3;
pub const Q: usize = 4;
pub const K: usize = 5;
pub const NOT_A: u64 = 0xfefefefefefefefe;
pub const NOT_H: u64 = 0x7f7f7f7f7f7f7f7f;
pub const RANK1: u64 = 0xff;
pub const RANK2: u64 = 0xff00;
pub const RANK7: u64 = 0x00ff000000000000;
pub const RANK8: u64 = 0xff00000000000000;
pub const R36: u64 = 0x0000ffffffff0000;
pub const START_TY: [u8; 16] = [3, 1, 2, 4, 5, 2, 1, 3, 0, 0, 0, 0, 0, 0, 0, 0];
pub const BSTART: [u8; 16] = [56, 57, 58, 59, 60, 61, 62, 63, 48, 49, 50, 51, 52, 53, 54, 55];
pub const WSTART: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

#[inline(always)]
pub fn bit(s: usize) -> u64 { 1u64 << s }

pub struct Bits(pub u64);
impl Iterator for Bits {
    type Item = usize;
    #[inline(always)]
    fn next(&mut self) -> Option<usize> {
        if self.0 == 0 { None } else { let s = self.0.trailing_zeros() as usize; self.0 &= self.0 - 1; Some(s) }
    }
}

#[inline(always)]
fn up(g0: u64, e: u64, s: u32, m: u64) -> u64 {
    let mut g = g0; let mut p = e & m;
    g |= p & (g << s); p &= p << s;
    g |= p & (g << (2 * s)); p &= p << (2 * s);
    g |= p & (g << (4 * s));
    (g << s) & m
}
#[inline(always)]
fn dn(g0: u64, e: u64, s: u32, m: u64) -> u64 {
    let mut g = g0; let mut p = e & m;
    g |= p & (g >> s); p &= p >> s;
    g |= p & (g >> (2 * s)); p &= p >> (2 * s);
    g |= p & (g >> (4 * s));
    (g >> s) & m
}
// direction index: 0 N,1 S,2 E,3 W,4 NE,5 NW,6 SE,7 SW
#[inline(always)]
pub fn dirset(b: u64, e: u64, d: usize) -> u64 {
    match d {
        0 => up(b, e, 8, !0), 1 => dn(b, e, 8, !0),
        2 => up(b, e, 1, NOT_A), 3 => dn(b, e, 1, NOT_H),
        4 => up(b, e, 9, NOT_A), 5 => up(b, e, 7, NOT_H),
        6 => dn(b, e, 7, NOT_A), 7 => dn(b, e, 9, NOT_H),
        _ => 0,
    }
}
#[inline(always)]
pub fn rookset(b: u64, e: u64) -> u64 { up(b, e, 8, !0) | dn(b, e, 8, !0) | up(b, e, 1, NOT_A) | dn(b, e, 1, NOT_H) }
#[inline(always)]
pub fn bishset(b: u64, e: u64) -> u64 { up(b, e, 9, NOT_A) | up(b, e, 7, NOT_H) | dn(b, e, 7, NOT_A) | dn(b, e, 9, NOT_H) }
#[inline(always)]
pub fn knightset(b: u64) -> u64 {
    let l1 = (b >> 1) & 0x7f7f7f7f7f7f7f7f; let l2 = (b >> 2) & 0x3f3f3f3f3f3f3f3f;
    let r1 = (b << 1) & 0xfefefefefefefefe; let r2 = (b << 2) & 0xfcfcfcfcfcfcfcfc;
    let h1 = l1 | r1; let h2 = l2 | r2;
    (h1 << 16) | (h1 >> 16) | (h2 << 8) | (h2 >> 8)
}
#[inline(always)]
pub fn kingset(b: u64) -> u64 {
    let ew = ((b << 1) & NOT_A) | ((b >> 1) & NOT_H);
    let s = b | ew;
    ew | (s << 8) | (s >> 8)
}
#[inline(always)]
pub fn wpcap(b: u64) -> u64 { ((b << 9) & NOT_A) | ((b << 7) & NOT_H) }
#[inline(always)]
pub fn bpcap(b: u64) -> u64 { ((b >> 7) & NOT_A) | ((b >> 9) & NOT_H) }
#[inline(always)]
pub fn wpquiet(b: u64, e: u64) -> u64 { let o = (b << 8) & e; o | (((((b & RANK2) << 8) & e) << 8) & e) }
#[inline(always)]
pub fn bpquiet(b: u64, e: u64) -> u64 { let o = (b >> 8) & e; o | (((((b & RANK7) >> 8) & e) >> 8) & e) }
/// union of the moves of pieces of type t (not pawns) standing on the squares b; e = squares that can be passed over
#[inline(always)]
pub fn mvset(t: usize, b: u64, e: u64) -> u64 {
    match t {
        N => knightset(b), B => bishset(b, e), R => rookset(b, e),
        Q => rookset(b, e) | bishset(b, e), K => kingset(b), _ => 0,
    }
}

pub struct Geo {
    pub knight: [u64; 64],
    pub king: [u64; 64],
    pub btw: Vec<[u64; 64]>,
    pub dir: Vec<[u8; 64]>,  // dir[a][b] direction from a to b, 255 if not aligned
    pub next: [[u8; 64]; 8], // next[d][s] or 64
    pub wp: [u64; 64],
    pub bp: [u64; 64],
    pub exits: [[u64; 64]; 6],
}
const DF: [i32; 8] = [0, 0, 1, -1, 1, -1, 1, -1];
const DR: [i32; 8] = [1, -1, 0, 0, 1, 1, -1, -1];
impl Geo {
    pub fn new() -> Geo {
        let mut g = Geo { knight: [0; 64], king: [0; 64], btw: vec![[0; 64]; 64], dir: vec![[255; 64]; 64], next: [[64; 64]; 8], wp: [0; 64], bp: [0; 64], exits: [[0; 64]; 6] };
        for s in 0..64usize {
            let (f, r) = ((s & 7) as i32, (s >> 3) as i32);
            let sq = |ff: i32, rr: i32| -> u64 { if ff >= 0 && ff < 8 && rr >= 0 && rr < 8 { 1u64 << (rr * 8 + ff) } else { 0 } };
            for (a, b) in [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)] { g.knight[s] |= sq(f + a, r + b); }
            for d in 0..8 {
                g.king[s] |= sq(f + DF[d], r + DR[d]);
                if d < 4 { g.exits[R][s] |= sq(f + DF[d], r + DR[d]); } else { g.exits[B][s] |= sq(f + DF[d], r + DR[d]); }
                let mut acc = 0u64; let (mut ff, mut rr) = (f + DF[d], r + DR[d]);
                let mut first = true;
                while sq(ff, rr) != 0 {
                    let t = (rr * 8 + ff) as usize;
                    if first { g.next[d][s] = t as u8; first = false; }
                    g.dir[s][t] = d as u8; g.btw[s][t] = acc; acc |= 1u64 << t;
                    ff += DF[d]; rr += DR[d];
                }
            }
            g.wp[s] = sq(f + 1, r + 1) | sq(f - 1, r + 1);
            g.bp[s] = sq(f + 1, r - 1) | sq(f - 1, r - 1);
            g.exits[N][s] = g.knight[s]; g.exits[Q][s] = g.king[s]; g.exits[K][s] = g.king[s];
        }
        g
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mv { pub from: u8, pub to: u8, pub unit: u8, pub promo: u8, pub flag: u8, pub cap: u8 } // flag 0 normal 1 double 2 ep 3 O-O 4 O-O-O; cap = unit or 255

#[derive(Clone, Copy)]
pub struct Pos {
    pub sq: [[u8; 16]; 2],
    pub ty: [[u8; 16]; 2],
    pub bd: [u8; 64],
    pub oc: [u64; 2],
    pub castle: u8, // 1 WK 2 WQ 4 BK 8 BQ
    pub ep: u8,
    pub stm: u8,
    pub bcast: u8, // how Black castled: 0 not, 1 king side, 2 queen side
}
pub fn sqname(s: usize) -> String { format!("{}{}", (b'a' + (s & 7) as u8) as char, (b'1' + (s >> 3) as u8) as char) }
pub fn mvname(m: &Mv) -> String {
    let mut x = format!("{}{}", sqname(m.from as usize), sqname(m.to as usize));
    if m.promo > 0 { x.push(['?', 'n', 'b', 'r', 'q', 'k'][m.promo as usize]); }
    x
}
/// the same move with the board turned over (used to print games when Black = the first mover in reality)
pub fn mvname_flip(m: &Mv) -> String {
    let mut x = format!("{}{}", sqname(m.from as usize ^ 56), sqname(m.to as usize ^ 56));
    if m.promo > 0 { x.push(['?', 'n', 'b', 'r', 'q', 'k'][m.promo as usize]); }
    x
}

impl Pos {
    pub fn empty() -> Pos { Pos { sq: [[64; 16]; 2], ty: [[0; 16]; 2], bd: [255; 64], oc: [0; 2], castle: 0, ep: 64, stm: 0, bcast: 0 } }
    pub fn put(&mut self, c: usize, u: usize, t: usize, s: usize) {
        self.sq[c][u] = s as u8; self.ty[c][u] = t as u8; self.bd[s] = (c * 16 + u) as u8; self.oc[c] |= bit(s);
    }
    pub fn start(stm: u8) -> Pos {
        let mut p = Pos::empty();
        for u in 0..16 { p.put(0, u, START_TY[u] as usize, WSTART[u] as usize); p.put(1, u, START_TY[u] as usize, BSTART[u] as usize); }
        p.castle = 15; p.stm = stm; p
    }
    pub fn from_fen(fen: &str) -> Pos {
        let mut p = Pos::empty();
        let parts: Vec<&str> = fen.split_whitespace().collect();
        let (mut f, mut r) = (0i32, 7i32);
        let mut cnt = [[0usize; 6]; 2];
        for ch in parts[0].chars() {
            if ch == '/' { f = 0; r -= 1; continue; }
            if let Some(d) = ch.to_digit(10) { f += d as i32; continue; }
            let c = if ch.is_uppercase() { 0 } else { 1 };
            let t = match ch.to_ascii_lowercase() { 'p' => P, 'n' => N, 'b' => B, 'r' => R, 'q' => Q, _ => K };
            let i = cnt[c][t]; cnt[c][t] += 1;
            let slots: &[usize] = match t { P => &[8, 9, 10, 11, 12, 13, 14, 15], N => &[1, 6], B => &[2, 5], R => &[0, 7], Q => &[3], _ => &[4] };
            p.put(c, slots[i], t, (r * 8 + f) as usize);
            f += 1;
        }
        p.stm = if parts[1] == "w" { 0 } else { 1 };
        for ch in parts[2].chars() { match ch { 'K' => p.castle |= 1, 'Q' => p.castle |= 2, 'k' => p.castle |= 4, 'q' => p.castle |= 8, _ => {} } }
        p
    }
    pub fn attacked(&self, g: &Geo, s: usize, by: usize) -> bool {
        let occ = self.oc[0] | self.oc[1];
        for u in 0..16 {
            let x = self.sq[by][u] as usize;
            if x == 64 { continue; }
            match self.ty[by][u] as usize {
                P => { if (if by == 0 { g.wp[x] } else { g.bp[x] }) >> s & 1 == 1 { return true; } }
                N => { if g.knight[x] >> s & 1 == 1 { return true; } }
                K => { if g.king[x] >> s & 1 == 1 { return true; } }
                t => {
                    let d = g.dir[x][s];
                    if d != 255 {
                        let ok = match t { B => d >= 4, R => d < 4, _ => true };
                        if ok && g.btw[x][s] & occ == 0 { return true; }
                    }
                }
            }
        }
        false
    }
    pub fn in_check(&self, g: &Geo, c: usize) -> bool { let k = self.sq[c][4] as usize; k < 64 && self.attacked(g, k, 1 - c) }
    pub fn gen(&self, g: &Geo, out: &mut Vec<Mv>) {
        out.clear();
        let c = self.stm as usize;
        let own = self.oc[c]; let opp = self.oc[1 - c]; let occ = own | opp; let e = !occ;
        for u in 0..16usize {
            let x = self.sq[c][u] as usize;
            if x == 64 { continue; }
            let t = self.ty[c][u] as usize;
            if t == P {
                let (one, startrank, lastrank) = if c == 0 { (x + 8, 1, 7) } else { (x - 8, 6, 0) };
                let addp = |out: &mut Vec<Mv>, to: usize, cap: u8, flag: u8| {
                    if to >> 3 == lastrank { for pr in 1..=4u8 { out.push(Mv { from: x as u8, to: to as u8, unit: u as u8, promo: pr, flag, cap }); } }
                    else { out.push(Mv { from: x as u8, to: to as u8, unit: u as u8, promo: 0, flag, cap }); }
                };
                if e >> one & 1 == 1 {
                    addp(out, one, 255, 0);
                    if x >> 3 == startrank {
                        let two = if c == 0 { x + 16 } else { x - 16 };
                        if e >> two & 1 == 1 { out.push(Mv { from: x as u8, to: two as u8, unit: u as u8, promo: 0, flag: 1, cap: 255 }); }
                    }
                }
                let att = if c == 0 { g.wp[x] } else { g.bp[x] };
                for s in Bits(att & opp) { addp(out, s, self.bd[s] & 15, 0); }
                if self.ep < 64 && att >> self.ep & 1 == 1 {
                    let ep = self.ep as usize;
                    let v = if c == 0 { ep - 8 } else { ep + 8 };
                    out.push(Mv { from: x as u8, to: ep as u8, unit: u as u8, promo: 0, flag: 2, cap: self.bd[v] & 15 });
                }
            } else {
                let m = mvset(t, bit(x), e) & !own;
                for s in Bits(m) { let cap = if opp >> s & 1 == 1 { self.bd[s] & 15 } else { 255 }; out.push(Mv { from: x as u8, to: s as u8, unit: u as u8, promo: 0, flag: 0, cap }); }
                if t == K {
                    let base = if c == 0 { 0usize } else { 56 };
                    let (rk, rq) = if c == 0 { (1u8, 2u8) } else { (4, 8) };
                    if self.castle & rk != 0 && occ & (0x60u64 << base) == 0 && !self.attacked(g, base + 4, 1 - c) && !self.attacked(g, base + 5, 1 - c) && !self.attacked(g, base + 6, 1 - c) {
                        out.push(Mv { from: x as u8, to: (base + 6) as u8, unit: u as u8, promo: 0, flag: 3, cap: 255 });
                    }
                    if self.castle & rq != 0 && occ & (0x0eu64 << base) == 0 && !self.attacked(g, base + 4, 1 - c) && !self.attacked(g, base + 3, 1 - c) && !self.attacked(g, base + 2, 1 - c) {
                        out.push(Mv { from: x as u8, to: (base + 2) as u8, unit: u as u8, promo: 0, flag: 4, cap: 255 });
                    }
                }
            }
        }
    }
    pub fn make(&self, m: &Mv) -> Pos {
        let mut p = *self;
        let c = self.stm as usize; let o = 1 - c;
        let (from, to, u) = (m.from as usize, m.to as usize, m.unit as usize);
        if m.cap != 255 {
            let v = m.cap as usize; let vs = p.sq[o][v] as usize;
            p.bd[vs] = 255; p.oc[o] &= !bit(vs); p.sq[o][v] = 64;
            if v == 0 && vs == (if o == 0 { 0 } else { 56 }) { p.castle &= !(if o == 0 { 2 } else { 8 }); }
            if v == 7 && vs == (if o == 0 { 7 } else { 63 }) { p.castle &= !(if o == 0 { 1 } else { 4 }); }
        }
        p.bd[from] = 255; p.bd[to] = (c * 16 + u) as u8; p.sq[c][u] = to as u8;
        p.oc[c] = (p.oc[c] & !bit(from)) | bit(to);
        if m.promo > 0 { p.ty[c][u] = m.promo; }
        if u == 4 { p.castle &= !(if c == 0 { 3 } else { 12 }); }
        if u == 0 { p.castle &= !(if c == 0 { 2 } else { 8 }); }
        if u == 7 { p.castle &= !(if c == 0 { 1 } else { 4 }); }
        p.ep = 64;
        if m.flag == 1 { p.ep = ((from + to) / 2) as u8; }
        if m.flag >= 3 {
            let base = if c == 0 { 0usize } else { 56 };
            let (ru, rf, rt) = if m.flag == 3 { (7usize, base + 7, base + 5) } else { (0usize, base, base + 3) };
            p.bd[rf] = 255; p.bd[rt] = (c * 16 + ru) as u8; p.sq[c][ru] = rt as u8;
            p.oc[c] = (p.oc[c] & !bit(rf)) | bit(rt);
            if c == 1 { p.bcast = m.flag - 2; }
        }
        p.stm = o as u8;
        p
    }
    pub fn legal(&self, g: &Geo, out: &mut Vec<Mv>) {
        let mut tmp = Vec::with_capacity(64);
        self.gen(g, &mut tmp);
        out.clear();
        for m in tmp { let np = self.make(&m); if !np.in_check(g, self.stm as usize) { out.push(m); } }
    }
}
pub fn perft(p: &Pos, g: &Geo, d: usize) -> u64 {
    let mut ms = Vec::with_capacity(64);
    p.gen(g, &mut ms);
    let mut n = 0;
    for m in &ms { let np = p.make(m); if np.in_check(g, p.stm as usize) { continue; } if d == 1 { n += 1 } else { n += perft(&np, g, d - 1) } }
    n
}
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 { self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15); let mut z = self.0; z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB); z ^ (z >> 31) }
    pub fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
}
