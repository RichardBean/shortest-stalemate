// Step 2: White sets. Branch on every way to repair a violated condition of Rule 6.
use crate::base::*;
use crate::rules::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode { Def, Drop, Strong, Sep } // Sep: the inequalities of Rules 4 and 5 satisfied separately, each with its own numbers a_w

pub struct TS<'a> {
    pub g: &'a Geo, pub tab: &'a Tab,
    bb: u64, k: usize,
    pawns: [u8; 8], np: usize,
    pcs: [(u8, u8); 16], nc: usize,
    q: i32, sigma: i32, d3: i32, bdef: u64,
    pub mode: Mode,
    pub all: bool,
    forb: [u64; NSLOT],
    pub t: Vec<(u8, u8)>,
    pub found: Vec<Vec<(u8, u8)>>,
    pub nodes: u64, pub maxfound: usize, pub overflow: bool,
    bad: [u64; 6],
    pub nolb: bool, // tests: no lower bound for the blocker squares that are still empty
    pub order: u8, // which violated condition to repair next: 0 the one with the fewest ways (normal), 1 the first, 2 the last of the list (tests)
}
#[derive(Clone, Copy)]
struct Viol { mt: [u64; 6] }

pub fn isfirst(u: usize) -> bool { u >= 8 || u == 1 || u == 6 }

impl<'a> TS<'a> {
    pub fn new(g: &'a Geo, tab: &'a Tab, su: &Setup, sigma: i32, bdef: u64, d3: i32, mode: Mode, all: bool) -> TS<'a> {
        let mut bb = 0u64; let mut pawns = [0u8; 8]; let mut np = 0; let mut pcs = [(0u8, 0u8); 16]; let mut nc = 0;
        for u in 0..16 {
            if su.sq[u] == 64 { continue; }
            bb |= bit(su.sq[u] as usize);
            if u == 4 { continue; }
            if su.ty[u] == 0 { pawns[np] = su.sq[u]; np += 1; } else { pcs[nc] = (su.ty[u], su.sq[u]); nc += 1; }
        }
        let k = su.sq[4] as usize;
        let bad = [g.bp[k], g.knight[k], g.exits[B][k], g.exits[R][k], g.king[k], g.king[k]];
        TS { g, tab, bb, k, pawns, np, pcs, nc, q: tab.q as i32, sigma, d3, bdef, mode, all, forb: [0; NSLOT], t: vec![], found: vec![], nodes: 0, maxfound: 1_000_000, overflow: false, bad, nolb: false, order: 0 }
    }
    #[inline(always)]
    fn limits(&self, h: &[u8; NF], qmax: i32) -> VW {
        let mut m: VW = 0;
        for a in 0..NF as i32 {
            let mut l = -1i32;
            let mut ah = 0;
            while ah <= qmax - a {
                let hh = h[ah as usize] as i32;
                if hh <= self.sigma { let rem = self.sigma - hh; let z = rem.min(self.q - ah - a + rem - self.d3); if z > l { l = z; } }
                ah += 1;
            }
            m |= ((32 + l) as VW) << (6 * a);
        }
        m
    }
    #[inline(always)]
    fn feasible(&self, h: &[u8; NF], qmax: i32, extra: i32) -> bool {
        for a in 0..=qmax.max(-1) { let hh = h[a as usize] as i32; if hh <= self.sigma && self.q - a + self.sigma - hh >= self.d3 + extra { return true; } }
        false
    }
    fn unfilled(&self, occw: u64) -> u64 { self.bdef & !occw }
    /// cheap necessary test: the blockers alone
    pub fn precheck(&self) -> bool {
        let mut s = 0i32;
        for b in Bits(self.bdef) { s += self.tab.blkt[b] as i32; }
        if s > self.q + self.sigma - self.d3 { return false; }
        let mut h = [0u8; NF];
        for b in Bits(self.bdef) { h = conv(&h, &self.tab.blka[b], self.q as usize); }
        self.feasible(&h, self.q, 0)
    }
    pub fn exists(&mut self) -> bool {
        self.t.clear(); self.found.clear();
        self.node(0, 0, [0; NF], [INF; NF], false)
    }
    fn wtype_at(&self, s: usize) -> usize { for &(sl, x) in &self.t { if x as usize == s { return slot_type(sl as usize); } } 9 }
    /// pinning unit of the Black unit on s: (direction, square)
    fn pinned(&self, s: usize, occ: u64, occw: u64) -> Option<(usize, usize)> {
        let g = self.g; let d = g.dir[self.k][s];
        if d == 255 || g.btw[self.k][s] & occ != 0 { return None; }
        let ray = dirset(bit(s), !occ, d as usize) & occ;
        if ray == 0 || ray & occw == 0 { return None; }
        let x = ray.trailing_zeros() as usize;
        let t = self.wtype_at(x);
        if t == Q || (t == R && d < 4) || (t == B && d >= 4) { Some((d as usize, x)) } else { None }
    }
    /// squares from which a new unit pins the unit on s along direction d
    fn pinsq(&self, s: usize, occ: u64) -> (u64, usize) {
        let g = self.g; let d = g.dir[self.k][s];
        if d == 255 || g.btw[self.k][s] & occ != 0 { return (0, 9); }
        (dirset(bit(s), !occ, d as usize) & !occ, d as usize)
    }
    fn node(&mut self, used: u16, occw: u64, gv: [u8; NF], g1: [u8; NF], haspos: bool) -> bool {
        self.nodes += 1;
        let g = self.g; let k = self.k; let occ = self.bb | occw;
        let q = self.q as usize;
        // tests on T alone
        if !self.t.is_empty() && self.mode != Mode::Def && self.mode != Mode::Sep {
            let miss = (self.bdef & R36 & !occw).count_ones() as i32;
            if self.mode == Mode::Drop { if !self.feasible(&gv, if haspos { self.q } else { self.q - 1 }, miss) { return false; } }
            else if !self.strong_ok(&gv, &g1, miss) { return false; }
        }
        let mut vio: [Viol; 60] = [Viol { mt: [0; 6] }; 60]; let mut nv = 0;
        // checks and attack map
        let mut attw = 0u64;
        for i in 0..self.t.len() {
            let (sl, s) = (self.t[i].0 as usize, self.t[i].1 as usize);
            let t = slot_type(sl);
            let a = match t { P => g.wp[s], N => g.knight[s], K => g.king[s], _ => mvset(t, bit(s), !occ) };
            attw |= a;
            if a >> k & 1 == 1 {
                if t == P || t == N || t == K { return false; }
                let b = g.btw[s][k];
                if b == 0 { return false; }
                vio[nv].mt = [b; 6]; nv += 1;
            }
        }
        for n in Bits(g.king[k] & !self.bb & !attw) {
            let e = !occ;
            let (rr, bi) = (rookset(bit(n), e), bishset(bit(n), e));
            vio[nv].mt = [g.bp[n], g.knight[n], bi, rr, rr | bi, g.king[n]]; nv += 1;
        }
        for i in 0..self.np {
            let s = self.pawns[i] as usize;
            let tg = g.bp[s] & occw; let fr = s - 8; let open = occ >> fr & 1 == 0;
            if tg == 0 && !open { continue; }
            let pin = self.pinned(s, occ, occw);
            if tg != 0 {
                if let Some((_, x)) = pin { if tg >> x & 1 == 1 { return false; } }
                else {
                    let (ps, d) = self.pinsq(s, occ);
                    if ps == 0 { return false; }
                    vio[nv].mt = if d < 4 { [0, 0, 0, ps, ps, 0] } else { [0, 0, ps, 0, ps, 0] }; nv += 1;
                }
            }
            if open {
                let ok = match pin { Some((d, _)) => d >= 2, None => false };
                if !ok {
                    let b = bit(fr); let mut mt = [b; 6];
                    let (ps, d) = self.pinsq(s, occ);
                    if d >= 2 && d < 4 { mt[R] |= ps; mt[Q] |= ps; } else if d >= 4 && d < 8 { mt[B] |= ps; mt[Q] |= ps; }
                    vio[nv].mt = mt; nv += 1;
                }
            }
        }
        for i in 0..self.nc {
            let (t, s) = (self.pcs[i].0 as usize, self.pcs[i].1 as usize);
            if g.exits[t][s] & !self.bb == 0 { continue; }
            if t == Q { return false; }
            let d = g.dir[k][s];
            if d == 255 || (t == B && d >= 4) || (t == R && d < 4) { return false; }
            if self.pinned(s, occ, occw).is_some() { continue; }
            let (ps, d) = self.pinsq(s, occ);
            if ps == 0 { return false; }
            vio[nv].mt = if d < 4 { [0, 0, 0, ps, ps, 0] } else { [0, 0, ps, 0, ps, 0] }; nv += 1;
        }
        let unf = if self.nolb { 0 } else { self.unfilled(occw) };
        if nv == 0 {
            // T makes Black stalemated
            let ok = match self.mode {
                Mode::Strong => self.strong_ok(&gv, &g1, 0),
                Mode::Sep => self.feasible(&gv, self.q, 0) && self.feasible(&gv, if haspos { self.q } else { self.q - 1 }, -100),
                _ => self.feasible(&gv, if haspos { self.q } else { self.q - 1 }, 0),
            };
            if ok { let mut t = self.t.clone(); t.sort(); self.found.push(t); if self.found.len() >= self.maxfound { self.overflow = true; return true; } return !self.all; }
            if (self.mode != Mode::Def && self.mode != Mode::Sep) || haspos || !self.feasible(&gv, self.q, 0) { return false; }
            // definition of N2: a further pawn or knight with g(0) > 0 would make the unsharpened inequality sufficient
            let m = self.limits(&gv, self.q);
            for sl in 0..NSLOT {
                let u = slot_unit(sl);
                if used >> u & 1 == 1 || !isfirst(u) { continue; }
                let t = slot_type(sl);
                for s in Bits(self.tab.fe[sl] & !occ & !self.bad[t] & !self.forb[sl]) {
                    let v = self.tab.gv[sl][s];
                    let v0 = (v & 63) as u8;
                    if v0 == 0 || v0 == INF || (m - v) & GUARD == 0 { continue; }
                    let vv = unpack(v);
                    self.t.push((sl as u8, s as u8));
                    let r = self.node(used | 1 << u, occw | bit(s), conv(&gv, &vv, q), g1, true);
                    self.t.pop();
                    if r { return true; }
                }
            }
            return false;
        }
        // limit vectors
        let qm = self.q;
        let nb = unf.count_ones() as usize;
        let mut mb = [0 as VW; 17]; let mut bsq = [0usize; 17]; let mall;
        if nb == 0 { mall = self.limits(&gv, qm); }
        else {
            let mut pre = [[0u8; NF]; 18]; pre[0] = gv;
            let mut i = 0;
            for b in Bits(unf) { bsq[i] = b; pre[i + 1] = conv(&pre[i], &self.tab.blka[b], q); i += 1; }
            if !self.feasible(&pre[nb], qm, 0) { return false; }
            mall = self.limits(&pre[nb], qm);
            let mut suf = [0u8; NF];
            for j in (0..nb).rev() {
                mb[j] = self.limits(&conv(&pre[j], &suf, q), qm);
                suf = conv(&suf, &self.tab.blka[bsq[j]], q);
            }
        }
        // choose the violated condition with the fewest ways to repair it
        let mut best = usize::MAX; let mut cand: Vec<(u8, u8)> = Vec::new(); let mut cur: Vec<(u8, u8)> = Vec::with_capacity(64);
        let range = match self.order { 0 => 0..nv, 1 => 0..1, _ => nv - 1..nv };
        for i in range {
            cur.clear();
            let mt = &vio[i].mt;
            'sl: for sl in 0..NSLOT {
                if used >> slot_unit(sl) & 1 == 1 { continue; }
                let t = slot_type(sl);
                let mut x = mt[t] & self.tab.fe[sl] & !occ & !self.bad[t] & !self.forb[sl];
                while x != 0 {
                    let s = x.trailing_zeros() as usize; x &= x - 1;
                    let m = if unf >> s & 1 == 1 { mb[(unf & (bit(s) - 1)).count_ones() as usize] } else { mall };
                    if (m - self.tab.gv[sl][s]) & GUARD != 0 { cur.push((sl as u8, s as u8)); if cur.len() >= best { break 'sl; } }
                }
            }
            if cur.len() < best { best = cur.len(); std::mem::swap(&mut cand, &mut cur); if best == 0 { return false; } }
        }
        let mut res = false;
        let mut done = 0;
        for &(sl, s) in &cand {
            let u = slot_unit(sl as usize); let vv = unpack(self.tab.gv[sl as usize][s as usize]);
            let ngv = conv(&gv, &vv, q);
            let ng1 = if self.mode == Mode::Strong {
                let mut x = conv(&g1, &vv, q);
                if isfirst(u) { let mut v1 = vv; v1[0] = INF; let y = conv(&gv, &v1, q); for a in 0..NF { x[a] = x[a].min(y[a]); } }
                x
            } else { g1 };
            let hp = haspos || (isfirst(u) && vv[0] > 0);
            self.t.push((sl, s));
            let r = self.node(used | 1 << u, occw | bit(s as usize), ngv, ng1, hp);
            self.t.pop();
            self.forb[sl as usize] |= bit(s as usize); // later branches need not use this triple again
            done += 1;
            if r { res = true; break; }
        }
        for i in 0..done { let (sl, s) = cand[i]; self.forb[sl as usize] &= !bit(s as usize); }
        res
    }
    #[inline(always)]
    fn strong_ok(&self, gv: &[u8; NF], g1: &[u8; NF], miss: i32) -> bool {
        if self.feasible(gv, self.q - 1, miss) { return true; }
        let h = g1[self.q as usize] as i32;
        h <= self.sigma && self.sigma - h >= self.d3 + miss
    }
}
/// remove sets that contain another set of the list
pub fn minimal(mut l: Vec<Vec<(u8, u8)>>) -> Vec<Vec<(u8, u8)>> {
    l.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b))); l.dedup();
    if l.len() > 3000 { return l; }
    let mut r: Vec<Vec<(u8, u8)>> = vec![];
    for t in l { if !r.iter().any(|s| s.iter().all(|x| t.contains(x))) { r.push(t); } }
    r
}
