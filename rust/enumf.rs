// Step 1: depth-first enumeration of the setups counted by N1(A,V), for one captured set C at a time.
use crate::base::*;
use crate::rules::*;

pub const NOC: u8 = 200;
pub struct Opts {
    pub list: Vec<Vec<Vec<(u8, u8, u8)>>>, // [st][u] -> (type, square, transparent cost)
    pub oc: Vec<[[[u8; 64]; 6]; 16]>,      // [st][u][type][square]
    pub mc: Vec<[[u8; 64]; 16]>,           // least cost over the types
}
impl Opts {
    /// lower bounds for the cost of a final place of every unit: transparent board
    pub fn new(vmax: u32) -> Opts {
        let mut o = Opts { list: vec![vec![vec![]; 16]; 3], oc: vec![[[[NOC; 64]; 6]; 16]; 3], mc: vec![[[NOC; 64]; 16]; 3] };
        let mut buf = [0u8; 64];
        for st in 0..3u8 {
            let cs = match st { 1 => bit(61) | bit(62), 2 => bit(57) | bit(58) | bit(59), _ => 0 };
            for u in 0..16usize {
                let mut add = |t: usize, s: usize, c: u32| { if c <= vmax && (c as u8) < o.oc[st as usize][u][t][s] { o.oc[st as usize][u][t][s] = c as u8; } };
                if u < 8 {
                    let (from, extra) = if u == 4 && st == 1 { (62, 1) } else if u == 4 && st == 2 { (58, 1) } else if u == 7 && st == 1 { (61, 0) } else if u == 0 && st == 2 { (59, 0) } else { (BSTART[u] as usize, 0) };
                    bfs(START_TY[u] as usize, from, 0, &mut buf);
                    for s in 0..64 {
                        let mut c = buf[s] as u32 + extra;
                        if s == BSTART[u] as usize && !is_castled_unit(st, u) && cs >> s & 1 == 1 { c = 2; }
                        add(START_TY[u] as usize, s, c);
                    }
                } else {
                    for s in 8..56 { add(P, s, bp_dist(BSTART[u] as usize, s)); }
                    for t in 1..5 { for f in 0..8 { let a = bp_dist(BSTART[u] as usize, f); bfs(t, f, 0, &mut buf); for s in 0..64 { add(t, s, a + buf[s] as u32); } } }
                }
            }
            for u in 0..16 {
                let mut l = vec![];
                for t in 0..6 { for s in 0..64 { let c = o.oc[st as usize][u][t][s]; if c < NOC { l.push((t as u8, s as u8, c)); if c < o.mc[st as usize][u][s] { o.mc[st as usize][u][s] = c; } } } }
                l.sort_by_key(|x| x.2);
                o.list[st as usize][u] = l;
            }
        }
        o
    }
}

pub struct Enum<'a> {
    pub g: &'a Geo, pub dt: &'a DistTab, pub o: &'a Opts,
    pub a: i32, pub v: i32,
    c: i32, k: usize, st: usize,
    occ: u64, un: u16,
    pub su: Setup,
    cost0: i32, d3: i32,
    pub nodes: u64, pub leaves: u64, pub n1: u64,
    pub target: Option<Setup>,
    pub plain: bool, // slow variant for testing: fixed order of the units, no demanded squares, weak bounds
}
const ORDER: [usize; 15] = [3, 0, 7, 2, 5, 1, 6, 8, 9, 10, 11, 12, 13, 14, 15];

impl<'a> Enum<'a> {
    pub fn new(g: &'a Geo, dt: &'a DistTab, o: &'a Opts, a: i32, v: i32) -> Enum<'a> {
        Enum { g, dt, o, a, v, c: 0, k: 0, st: 0, occ: 0, un: 0, su: Setup { st: 0, ty: START_TY, sq: [64; 16] }, cost0: 0, d3: 0, nodes: 0, leaves: 0, n1: 0, target: None, plain: false }
    }
    /// all setups with captured set cm and castling state st
    pub fn run<F: FnMut(&Setup, i32, u64, i32)>(&mut self, cm: u16, st: usize, cb: &mut F) {
        self.c = cm.count_ones() as i32;
        if self.c > self.a - 1 { return; }
        self.st = st;
        self.su = Setup { st: st as u8, ty: START_TY, sq: [64; 16] };
        for i in 0..self.o.list[st][4].len() {
            let (_, s, co) = self.o.list[st][4][i];
            if co as i32 > self.v { break; }
            if let Some(tg) = &self.target { if tg.sq[4] != s { continue; } }
            self.k = s as usize; self.su.sq[4] = s; self.occ = bit(s as usize); self.un = !cm & !(1 << 4);
            self.cost0 = co as i32; self.d3 = 0;
            if self.plain { self.rec_plain(cb) } else { self.rec(cb) }
        }
        self.su.sq[4] = 64;
    }
    #[inline(always)]
    fn assign<F: FnMut(&Setup, i32, u64, i32)>(&mut self, u: usize, t: usize, s: usize, co: i32, cb: &mut F) {
        if let Some(tg) = &self.target { if tg.sq[u] != s as u8 || tg.ty[u] != t as u8 { return; } }
        let d = if t == P && s >= 16 { ((s & 7) as i32 - (BSTART[u] & 7) as i32).abs() } else { 0 };
        self.su.ty[u] = t as u8; self.su.sq[u] = s as u8; self.occ |= bit(s); self.un &= !(1 << u); self.cost0 += co; self.d3 += d;
        if self.plain { self.rec_plain(cb) } else { self.rec(cb) }
        self.su.ty[u] = START_TY[u]; self.su.sq[u] = 64; self.occ &= !bit(s); self.un |= 1 << u; self.cost0 -= co; self.d3 -= d;
    }
    fn rec<F: FnMut(&Setup, i32, u64, i32)>(&mut self, cb: &mut F) {
        self.nodes += 1;
        let g = self.g; let k = self.k; let occ = self.occ;
        let mut tot = self.c + self.cost0 + self.d3;
        let mut openfile = 0u32; let mut fronts = 0u64; let mut att = 0u64; let mut dem = 0u64;
        for u in 8..16 {
            let s = self.su.sq[u] as usize;
            if s == 64 || self.su.ty[u] != 0 { continue; }
            let d = ppdir(g, k, s, occ);
            if d == 255 { att |= g.bp[s]; }
            if occ >> (s - 8) & 1 == 0 && !(d != 255 && d >= 2) {
                fronts |= bit(s - 8);
                if (s - 8) >= 16 { tot += 1; openfile |= 1 << (s & 7); }
            }
        }
        for i in 0..8usize {
            if self.un >> (8 + i) & 1 == 0 { continue; }
            if occ >> (40 + i) & 1 == 0 && openfile >> i & 1 == 0 {
                let d = ppdir(g, k, 48 + i, occ);
                if !(d != 255 && d >= 2) { tot += 1; }
            }
        }
        if tot > self.a + self.v { return; }
        dem |= fronts & att;
        for u in 0..16 {
            let s = self.su.sq[u] as usize; let t = self.su.ty[u] as usize;
            if s == 64 || t == P || u == 4 { continue; }
            let ex = g.exits[t][s] & !occ;
            if ex == 0 { continue; }
            let ok = if t == Q { false } else { let d = ppdir(g, k, s, occ); d != 255 && match t { N => true, B => d < 4, _ => d >= 4 } };
            if !ok { dem |= ex; }
        }
        let left = self.v - self.cost0;
        if dem != 0 {
            if dem.count_ones() > self.un.count_ones() { return; }
            let mut sum = 0i32; let mut bestn = 99; let mut bd = 64;
            for s in Bits(dem) {
                let mut mn = NOC; let mut cnt = 0;
                let mut un = self.un;
                while un != 0 { let u = un.trailing_zeros() as usize; un &= un - 1; let x = self.o.mc[self.st][u][s]; if x < mn { mn = x; } if x as i32 <= left { cnt += 1; } }
                sum += mn as i32;
                if sum > left { return; }
                if cnt < bestn { bestn = cnt; bd = s; }
            }
            let un0 = self.un;
            for u in 0..16 {
                if un0 >> u & 1 == 0 || self.o.mc[self.st][u][bd] as i32 > left { continue; }
                if u < 8 { let co = self.o.oc[self.st][u][START_TY[u] as usize][bd] as i32; if co <= left { self.assign(u, START_TY[u] as usize, bd, co, cb); } }
                else { for t in 0..5 { let co = self.o.oc[self.st][u][t][bd] as i32; if co <= left { self.assign(u, t, bd, co, cb); } } }
            }
            return;
        }
        if self.un == 0 {
            self.leaves += 1;
            let co = cost(self.dt, &self.su, self.v as u32) as i32;
            if co > self.v || tot - self.cost0 + co > self.a + self.v { return; }
            self.n1 += 1;
            let su = self.su;
            cb(&su, co, fronts, self.d3);
            return;
        }
        let u = *ORDER.iter().find(|&&u| self.un >> u & 1 == 1).unwrap();
        let o = self.o;
        for &(t, s, co) in o.list[self.st][u].iter() {
            if co as i32 > left { break; }
            if occ >> s & 1 == 1 { continue; }
            self.assign(u, t as usize, s as usize, co as i32, cb);
        }
    }
    /// does the enumeration (with all its pruning) produce this setup? Follows only the branches that agree with it.
    pub fn member(&mut self, t: &Setup) -> bool {
        self.target = Some(*t); let mut cm = 0u16; for u in 0..16 { if t.sq[u] == 64 { cm |= 1 << u; } }
        let mut n = 0; let tt = *t; self.run(cm, t.st as usize, &mut |s: &Setup, _, _, _| { if *s == tt { n += 1; } });
        n == 1
    }
    fn rec_plain<F: FnMut(&Setup, i32, u64, i32)>(&mut self, cb: &mut F) {
        self.nodes += 1;
        if self.c + self.cost0 + self.d3 > self.a + self.v { return; }
        if self.un == 0 {
            self.leaves += 1;
            if let Some((co, bs, d3)) = n1_check(self.g, self.dt, &self.su, self.a, self.v) { self.n1 += 1; let su = self.su; cb(&su, co, bs, d3); }
            return;
        }
        let u = 15 - (self.un.leading_zeros() as usize);
        let left = self.v - self.cost0;
        let o = self.o;
        for &(t, s, co) in o.list[self.st][u].iter() {
            if co as i32 > left { break; }
            if self.occ >> s & 1 == 1 { continue; }
            self.assign(u, t as usize, s as usize, co as i32, cb);
        }
    }
}
