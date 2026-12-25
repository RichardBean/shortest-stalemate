// Rules 1-5: Black's costs, prices of captured units, vectors g(a) of the White units.
use crate::base::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Setup { pub st: u8, pub ty: [u8; 16], pub sq: [u8; 16] } // sq = 64: captured

pub fn setup_name(su: &Setup) -> String {
    let mut s = format!("castled={} ", ["no", "K", "Q"][su.st as usize]);
    for u in 0..16 {
        let l = ["", "N", "B", "R", "Q", "K"][su.ty[u] as usize];
        let home = sqname(BSTART[u] as usize);
        if su.sq[u] == 64 { s += &format!("{}:x ", home); } else { s += &format!("{}:{}{} ", home, l, sqname(su.sq[u] as usize)); }
    }
    s
}
pub fn enc(su: &Setup) -> String {
    let mut s = format!("{}", su.st);
    for u in 0..16 { if su.sq[u] == 64 { s += " x"; } else { s += &format!(" {}{}", ["P", "N", "B", "R", "Q", "K"][su.ty[u] as usize], sqname(su.sq[u] as usize)); } }
    s
}
pub fn dec(l: &str) -> Setup {
    let v: Vec<&str> = l.split_whitespace().collect();
    let mut su = Setup { st: v[0].parse().unwrap(), ty: START_TY, sq: [64; 16] };
    for u in 0..16 {
        let x = v[u + 1].as_bytes();
        if x[0] == b'x' { continue; }
        su.ty[u] = match x[0] { b'P' => 0, b'N' => 1, b'B' => 2, b'R' => 3, b'Q' => 4, _ => 5 };
        su.sq[u] = (x[1] - b'a') + 8 * (x[2] - b'1');
    }
    su
}

/// moves of a Black pawn from one square to another (Rule 1); 99 = impossible
#[inline(always)]
pub fn bp_dist(from: usize, to: usize) -> u32 {
    if from == to { return 0; }
    let r = (from >> 3) as i32 - (to >> 3) as i32;
    let d = ((from & 7) as i32 - (to & 7) as i32).abs();
    if r <= 0 || d > r { return 99; }
    (r - if from >> 3 == 6 && r - d >= 2 { 1 } else { 0 }) as u32
}

pub fn bfs(t: usize, start: usize, obs: u64, out: &mut [u8]) {
    for x in out.iter_mut() { *x = 99; }
    let e = !obs;
    let mut seen = bit(start); out[start] = 0;
    let mut fr = seen; let mut d = 0u8;
    while fr != 0 {
        d += 1;
        let nx = mvset(t, fr, e) & e & !seen;
        for s in Bits(nx) { out[s] = d; }
        seen |= nx; fr = nx;
    }
}

/// distances with the obstacles restricted to ranks 7 and 8
pub struct DistTab { pub d: Vec<u8> }
pub const CODES: usize = 44;
// codes 0..7 the pieces from their home; 8,9 king from g8,c8; 10,11 rook from f8,d8; 12 + (t-1)*8 + file: promoted piece t from rank 1
pub fn code_start(code: usize) -> (usize, usize) {
    if code < 8 { (START_TY[code] as usize, BSTART[code] as usize) }
    else { match code { 8 => (K, 62), 9 => (K, 58), 10 => (R, 61), 11 => (R, 59), _ => ((code - 12) / 8 + 1, (code - 12) % 8) } }
}
impl DistTab {
    pub fn new(threads: usize) -> DistTab {
        let mut d = vec![99u8; CODES * 65536 * 64];
        let chunk = 65536 * 64;
        let parts: Vec<(usize, &mut [u8])> = d.chunks_mut(chunk).enumerate().collect();
        let q = std::sync::Mutex::new(parts);
        std::thread::scope(|sc| {
            for _ in 0..threads {
                sc.spawn(|| loop {
                    let it = q.lock().unwrap().pop();
                    match it {
                        None => break,
                        Some((code, sl)) => {
                            let (t, s) = code_start(code);
                            for o in 0..65536usize { bfs(t, s, (o as u64) << 48, &mut sl[o * 64..o * 64 + 64]); }
                        }
                    }
                });
            }
        });
        DistTab { d }
    }
    #[inline(always)]
    pub fn get(&self, code: usize, obs: u64, t: usize) -> u32 { self.d[(code * 65536 + (obs >> 48) as usize) * 64 + t] as u32 }
}

#[inline(always)]
pub fn is_castled_unit(st: u8, u: usize) -> bool { (st == 1 && (u == 4 || u == 7)) || (st == 2 && (u == 4 || u == 0)) }

/// distance of a surviving unit u (not standing at home, or castled) to its final square, obstacles obs (Rule 1)
#[inline]
pub fn unit_dist(dt: &DistTab, st: u8, u: usize, ty: usize, sq: usize, obs: u64) -> u32 {
    if u < 8 {
        let code = if u == 4 && st == 1 { 8 } else if u == 4 && st == 2 { 9 } else if u == 7 && st == 1 { 10 } else if u == 0 && st == 2 { 11 } else { u };
        return dt.get(code, obs, sq);
    }
    if ty == P { return bp_dist(BSTART[u] as usize, sq); }
    let mut best = 99;
    for f in 0..8 {
        let a = bp_dist(BSTART[u] as usize, f);
        if a >= best { continue; }
        let b = dt.get(12 + (ty - 1) * 8 + f, obs, sq);
        if a + b < best { best = a + b; }
    }
    best
}

/// cost(F) of Rule 1. Returns 99 or more if impossible or above vmax.
pub fn cost(dt: &DistTab, su: &Setup, vmax: u32) -> u32 {
    let st = su.st;
    let mut homep = 0u64; let mut homeu: [usize; 8] = [0; 8]; let mut nh = 0; let mut forced = 0u64; let mut nf = 0;
    let mut mv: [usize; 16] = [0; 16]; let mut nm = 0;
    let castsq = match st { 1 => bit(61) | bit(62), 2 => bit(57) | bit(58) | bit(59), _ => 0 };
    for u in 0..16 {
        if su.sq[u] == 64 { continue; }
        if !is_castled_unit(st, u) && su.ty[u] == START_TY[u] && su.sq[u] == BSTART[u] {
            if u >= 8 { homep |= bit(su.sq[u] as usize); }
            else if bit(su.sq[u] as usize) & castsq != 0 { forced |= bit(su.sq[u] as usize); nf += 1; }
            else { homeu[nh] = u; nh += 1; }
        } else { mv[nm] = u; nm += 1; }
    }
    let _ = forced;
    let base = 2 * nf + if st != 0 { 1 } else { 0 };
    let sum = |obs: u64, lim: u32| -> u32 {
        let mut x = base;
        for i in 0..nm { x += unit_dist(dt, st, mv[i], su.ty[mv[i]] as usize, su.sq[mv[i]] as usize, obs); if x > lim { return 999; } }
        x
    };
    let l0 = sum(homep, vmax);
    if l0 > vmax { return 999; }
    let mut all = homep; for i in 0..nh { all |= bit(BSTART[homeu[i]] as usize); }
    let mut best = sum(all, vmax);
    if best == l0 { return best; }
    for r in 1u32..(1 << nh) {
        let j = r.count_ones();
        if 2 * j + l0 >= best || 2 * j + l0 > vmax { continue; }
        let mut obs = homep; for i in 0..nh { if r >> i & 1 == 0 { obs |= bit(BSTART[homeu[i]] as usize); } }
        let x = sum(obs, vmax) + 2 * j;
        if x < best { best = x; }
    }
    if best > vmax { 999 } else { best }
}

/// straightforward version of cost(F) for testing (no tables, all subsets R)
pub fn cost_slow(su: &Setup) -> u32 {
    let st = su.st;
    let mut home: Vec<usize> = vec![]; let mut mv: Vec<usize> = vec![];
    for u in 0..16 { if su.sq[u] == 64 { continue; } if !is_castled_unit(st, u) && su.ty[u] == START_TY[u] && su.sq[u] == BSTART[u] { home.push(u) } else { mv.push(u) } }
    let mut best = 999;
    'r: for r in 0u32..(1 << home.len()) {
        let mut obs = 0u64; let mut c = 2 * r.count_ones() + if st != 0 { 1 } else { 0 };
        for (i, &u) in home.iter().enumerate() {
            let inr = r >> i & 1 == 1; let s = BSTART[u] as usize;
            if inr && u >= 8 { continue 'r; }
            if !inr { obs |= bit(s); if (st == 1 && (s == 61 || s == 62)) || (st == 2 && (s >= 57 && s <= 59)) { continue 'r; } }
        }
        let mut buf = [0u8; 64];
        for &u in &mv {
            let (t, s) = (su.ty[u] as usize, su.sq[u] as usize);
            if u >= 8 {
                if t == P { c += bp_dist(BSTART[u] as usize, s); }
                else { let mut b = 999; for f in 0..8 { bfs(t, f, obs, &mut buf); b = b.min(bp_dist(BSTART[u] as usize, f) + buf[s] as u32); } c += b; }
            } else {
                let from = if u == 4 && st == 1 { 62 } else if u == 4 && st == 2 { 58 } else if u == 7 && st == 1 { 61 } else if u == 0 && st == 2 { 59 } else { BSTART[u] as usize };
                bfs(t, from, obs, &mut buf); c += buf[s] as u32;
            }
        }
        if c < best { best = c; }
    }
    best
}

pub fn d3_of(su: &Setup) -> i32 {
    let mut d = 0;
    for u in 8..16 { if su.sq[u] < 64 && su.ty[u] == 0 && su.sq[u] >> 3 >= 2 { d += ((su.sq[u] & 7) as i32 - (BSTART[u] & 7) as i32).abs(); } }
    d
}

/// direction from the king through s if the unit on s is possibly pinned (section 5), otherwise 255
#[inline(always)]
pub fn ppdir(g: &Geo, k: usize, s: usize, occ: u64) -> u8 {
    let d = g.dir[k][s];
    if d == 255 || g.btw[k][s] & occ != 0 { return 255; }
    let n = g.next[d as usize][s];
    if n == 64 || occ >> n & 1 == 1 { 255 } else { d }
}

/// exact test of the four conditions of N1, from scratch. Returns (cost, B, D3).
pub fn n1_check(g: &Geo, dt: &DistTab, su: &Setup, a: i32, v: i32) -> Option<(i32, u64, i32)> {
    let mut occ = 0u64; let mut c = 0;
    for u in 0..16 { if su.sq[u] == 64 { c += 1 } else { occ |= bit(su.sq[u] as usize) } }
    if occ.count_ones() as i32 + c != 16 || c > a - 1 { return None; }
    let k = su.sq[4] as usize;
    let mut bs = 0u64; let mut att = 0u64;
    for u in 0..16 {
        if su.sq[u] == 64 || u == 4 { continue; }
        let s = su.sq[u] as usize; let t = su.ty[u] as usize;
        let d = ppdir(g, k, s, occ);
        if t == P {
            if d == 255 { att |= g.bp[s]; }
            if occ >> (s - 8) & 1 == 0 && !(d != 255 && d >= 2) { bs |= bit(s - 8); }
        } else if g.exits[t][s] & !occ != 0 {
            let ok = d != 255 && match t { N => true, B => d < 4, R => d >= 4, _ => false };
            if !ok { return None; }
        }
    }
    if bs & att != 0 { return None; }
    let co = cost(dt, su, v as u32);
    if co > v as u32 { return None; }
    let co = co as i32; let d3 = d3_of(su);
    if c + co + (bs & R36).count_ones() as i32 + d3 > a + v { return None; }
    Some((co, bs, d3))
}

// ---------------------------------------------------------------- White units
pub type VW = u128; // NF fields of 6 bits
#[cfg(not(big))] pub const NF: usize = 11; // number of fields a = 0..10: at most 10 quiet moves, enough for 10 White moves with nothing captured
#[cfg(big)] pub const NF: usize = 20; // only for tests with longer games
pub const INF: u8 = 31;
pub const GUARD: VW = { let mut x: VW = 0; let mut i = 0; while i < NF { x |= 32 << (6 * i); i += 1; } x };
pub const NSLOT: usize = 48; // 0..7 pieces; 8 + 5*i + t : pawn i as type t (P,N,B,R,Q)
#[inline(always)]
pub fn slot_unit(s: usize) -> usize { if s < 8 { s } else { 8 + (s - 8) / 5 } }
#[inline(always)]
pub fn slot_type(s: usize) -> usize { if s < 8 { START_TY[s] as usize } else { (s - 8) % 5 } }
pub fn slot_of(u: usize, t: usize) -> usize { if u < 8 { u } else { 8 + 5 * (u - 8) + t } }
#[inline(always)]
pub fn pack(v: &[u8; NF]) -> VW { let mut r: VW = 0; for a in 0..NF { r |= (v[a] as VW) << (6 * a); } r }
#[inline(always)]
pub fn unpack(x: VW) -> [u8; NF] { let mut r = [0u8; NF]; for a in 0..NF { r[a] = (x >> (6 * a) & 63) as u8; } r }

/// squares where the captured unit X can be captured after exactly m_X(s) = p moves, p = 0..=v. obs: squares that are never free for Black.
pub fn price_rings(st: u8, x: usize, v: usize, obs: u64) -> Vec<u64> {
    let mut out = vec![0u64; v + 1];
    if x < 8 {
        let from = if x == 7 && st == 1 { 61 } else if x == 0 && st == 2 { 59 } else { BSTART[x] as usize };
        let mut buf = [0u8; 64]; bfs(START_TY[x] as usize, from, obs, &mut buf);
        for s in 0..64 { if buf[s] as usize <= v { out[buf[s] as usize] |= bit(s); } }
    } else {
        for s in 0..64 { if obs >> s & 1 == 1 { continue; } let d = bp_dist(BSTART[x] as usize, s); let d = if d < 99 { d } else { 6 }; if d as usize <= v { out[d as usize] |= bit(s); } }
    }
    out
}

pub struct Tab { pub q: usize, pub v: usize, pub gv: Vec<[VW; 64]>, pub fe: [u64; NSLOT], pub blka: Vec<[u8; NF]>, pub blkt: [u8; 64] }

pub struct Bufs { reach: Vec<u64>, cum: Vec<u64>, promo: Vec<u64> }
impl Bufs { pub fn new() -> Bufs { Bufs { reach: vec![], cum: vec![], promo: vec![] } } }

/// exact vectors g(a) for the captured set (list cu), castling state st, at most q quiet moves, prices up to v.
/// obs = squares that no unit can ever use (0 for the transparent board of METHOD.md; permanent obstacles in the sharper version used before the game search)
pub fn build_tab(bf: &mut Bufs, cu: &[usize], st: u8, q: usize, v: usize, obs: u64) -> Tab {
    let c = cu.len();
    assert!(q < NF, "{} quiet moves, but this build has room for {} only", q, NF - 1);
    let rings: Vec<Vec<u64>> = cu.iter().map(|&x| price_rings(st, x, v, obs)).collect();
    let mut tab = Tab { q, v, gv: vec![[VW::MAX; 64]; NSLOT], fe: [0; NSLOT], blka: vec![[INF; NF]; 64], blkt: [99; 64] };
    let inf = pack(&[INF; NF]);
    for sl in tab.gv.iter_mut() { for x in sl.iter_mut() { *x = inf; } }
    let nm = 1usize << c; let qa = q + 1; let vp = v + 1; let sz = nm * qa * vp;
    let e = !obs;
    let full = nm - 1;
    for unit in 0..16 {
        let t0 = START_TY[unit] as usize;
        bf.reach.clear(); bf.reach.resize(sz, 0); bf.cum.clear(); bf.cum.resize(sz, 0);
        bf.reach[0] = bit(WSTART[unit] as usize);
        if unit == 4 { bf.reach[0] |= bit(6) | bit(2); }
        let types: &[usize] = if t0 == P { &[P, N, B, R, Q] } else { std::slice::from_ref(&START_TYU[unit]) };
        let mut anypromo = false;
        for &t in types {
            if t0 == P && t != P {
                if !anypromo { break; }
                bf.reach.copy_from_slice(&bf.promo);
                for x in bf.cum.iter_mut() { *x = 0; }
            }
            if t == P { bf.promo.clear(); bf.promo.resize(sz, 0); }
            for mask in 0..nm {
                for a in 0..qa {
                    for p in 0..vp {
                        let i = (mask * qa + a) * vp + p;
                        let mut dom = 0u64;
                        if a > 0 { dom |= bf.cum[i - vp]; }
                        if p > 0 { dom |= bf.cum[i - 1]; }
                        let mut m = mask;
                        while m != 0 { let b = m & m.wrapping_neg(); m ^= b; dom |= bf.cum[((mask ^ b) * qa + a) * vp + p]; }
                        let mut new = bf.reach[i] & !dom;
                        bf.cum[i] = dom | new;
                        if new == 0 { continue; }
                        let (sq, sc);
                        if t == P {
                            let pr = new & RANK8;
                            if pr != 0 { bf.promo[i] = pr; anypromo = true; new &= !RANK8; }
                            sq = wpquiet(new, e); sc = wpcap(new) & e;
                        } else { sq = mvset(t, new, e) & e; sc = sq; }
                        if a < q { bf.reach[i + vp] |= sq; }
                        for (xi, rg) in rings.iter().enumerate() {
                            if mask >> xi & 1 == 1 { continue; }
                            let j0 = ((mask | 1 << xi) * qa + a) * vp + p;
                            for pp in 0..=(v - p) { let r = sc & rg[pp]; if r != 0 { bf.reach[j0 + pp] |= r; } }
                        }
                    }
                }
            }
            let slot = slot_of(unit, t);
            let mut vecs = [[INF; NF]; 64];
            for a in 0..qa {
                let mut seen = 0u64;
                for p in 0..vp {
                    let mut nw = bf.cum[(full * qa + a) * vp + p] & !seen;
                    if t == P { nw &= !RANK8; }
                    seen |= nw;
                    for s in Bits(nw) { vecs[s][a] = p as u8; }
                }
                tab.fe[slot] |= seen;
            }
            for s in Bits(tab.fe[slot]) {
                tab.gv[slot][s] = pack(&vecs[s]);
                for a in 0..qa { if vecs[s][a] < tab.blka[s][a] { tab.blka[s][a] = vecs[s][a]; } }
            }
        }
    }
    for s in 0..64 { for a in 0..qa { let x = tab.blka[s][a]; if x < INF { tab.blkt[s] = tab.blkt[s].min(x + a as u8); } } }
    tab
}
pub static START_TYU: [usize; 16] = [3, 1, 2, 4, 5, 2, 1, 3, 0, 0, 0, 0, 0, 0, 0, 0];

#[inline(always)]
pub fn conv(x: &[u8; NF], y: &[u8; NF], q: usize) -> [u8; NF] {
    let mut r = [INF; NF];
    for a in 0..=q { let mut b = INF; for i in 0..=a { let z = x[i] + y[a - i]; if z < b { b = z; } } r[a] = b; }
    r
}
