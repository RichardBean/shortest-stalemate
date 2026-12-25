// Self-tests of the independent program.
use crate::base::*; use crate::rules::*; use crate::enumf::*; use crate::tsearch::*; use crate::game::*;
use crate::{setup_of, show_game, play, solve, KNOWN};
use std::time::Instant;

/// a random legal game; returns positions and moves. Ends after a White move.
pub fn random_game(g: &Geo, r: &mut Rng, maxw: usize) -> (Vec<Pos>, Vec<Mv>) {
    loop {
        let first = r.below(2) as u8;
        let nw = 3 + r.below(maxw - 2);
        let plies = if first == 0 { 2 * nw - 1 } else { 2 * nw };
        let mut p = Pos::start(first); let mut l = vec![p]; let mut mv = vec![]; let mut ms = vec![];
        let style = r.below(8);
        let foc = [[r.below(16), r.below(16)], [r.below(16), r.below(16)]];
        let fw = [1usize, 3, 12, 40][r.below(4)];
        let mut ok = true;
        for _ in 0..plies {
            p.legal(g, &mut ms);
            if ms.is_empty() { ok = false; break; }
            let c = p.stm as usize;
            let w: Vec<usize> = ms.iter().map(|m| {
                let mut w = 2usize;
                if foc[c].contains(&(m.unit as usize)) { w *= fw; }
                if m.cap != 255 { w *= [1, 4, 12, 4, 30, 6, 6, 3][style]; }
                if m.flag == 2 { w *= 40; }
                if m.flag >= 3 { w *= 30; }
                if m.flag == 1 { w *= 2; }
                if m.promo > 0 { w *= 20; }
                if style == 3 && m.unit >= 8 { w *= 6; }
                if style == 5 { // prefer going home
                    let h = if c == 0 { WSTART[m.unit as usize] } else { BSTART[m.unit as usize] };
                    if m.to == h { w *= 40; }
                    if c == 1 && (m.unit < 8) { w *= 3; }
                }
                if style >= 6 { // castle early, then walk home again
                    let side = if style == 6 { [5usize, 6, 14, 12] } else { [1, 2, 3, 11] };
                    let done = if c == 1 { p.bcast != 0 } else { p.castle & 3 == 0 };
                    if m.flag >= 3 { w *= 500; }
                    if !done { if side.contains(&(m.unit as usize)) { w *= 25; } if m.unit == 4 || m.unit == 0 || m.unit == 7 { if m.flag < 3 { w = 1; } } }
                    else { let h = if c == 0 { WSTART[m.unit as usize] } else { BSTART[m.unit as usize] }; if m.unit == 4 || m.unit == 0 || m.unit == 7 { w *= 12; } if m.to == h { w *= 60; } if m.cap != 255 && (m.cap == 0 || m.cap == 7) { w *= 30; } }
                }
                w
            }).collect();
            let s: usize = w.iter().sum(); let mut x = r.below(s); let mut i = 0; while x >= w[i] { x -= w[i]; i += 1; }
            let m = ms[i]; p = p.make(&m); l.push(p); mv.push(m);
        }
        if ok { return (l, mv); }
    }
}

pub fn test_games(n: usize, seed: u64, maxw: usize) {
    let g = Geo::new(); let dt = DistTab::new(3); let mut bf = Bufs::new(); let mut r = Rng(seed);
    let mut st = std::collections::BTreeMap::<&str, u64>::new();
    let mut add = |k: &'static str, x: u64| { *st.entry(k).or_insert(0) += x; };
    let t0 = Instant::now();
    for it in 0..n {
        let (l, mv) = random_game(&g, &mut r, maxw);
        let fin = l.last().unwrap(); let su = setup_of(fin);
        let mut bm = [0i32; 16]; let mut wq = [0i32; 16]; let (mut nw, mut nb) = (0, 0);
        for (i, m) in mv.iter().enumerate() {
            if l[i].stm == 1 { nb += 1; bm[m.unit as usize] += 1; if m.promo > 0 { add("black promotions", 1); } if m.flag >= 3 { add("black castlings", 1); } if m.flag == 2 { add("black en passant", 1); } }
            else { nw += 1; if m.cap == 255 { wq[if m.flag >= 3 { if m.flag == 3 { 7 } else { 0 } } else { m.unit as usize }] += 1; } if m.promo > 0 { add("white promotions", 1); } if m.flag >= 3 { add("white castlings", 1); } if m.flag == 2 { add("white en passant", 1); } }
        }
        let fail = |what: &str| { println!("FAIL {} game {}: {}  {}", what, it, show_game(&mv, l[0].stm), setup_name(&su)); std::process::exit(1); };
        add("games", 1);
        // how often do the special cases of the review occur?
        for (i, m) in mv.iter().enumerate() {
            if l[i].stm == 0 && m.cap != 255 { let v = m.cap as usize; let vs = l[i].sq[1][v]; let moved = bm[v] > 0 && mv[..i].iter().enumerate().any(|(j, x)| l[j].stm == 1 && x.unit == m.cap);
                if moved && vs == BSTART[v] { add("case: captured at home after leaving and returning", 1); }
                if su.st > 0 && is_castled_unit(su.st, v) { add("case: castled rook captured", 1); }
                if l[i].ty[1][v] != START_TY[v] { add("case: promoted black unit captured", 1); } }
            if l[i].stm == 1 && m.cap != 255 && l[i].ty[0][m.cap as usize] != START_TY[m.cap as usize] { add("case: promoted white unit captured", 1); }
        }
        if su.st > 0 { if su.sq[4] == 60 { add("case: castled king back on e8", 1); } let ru = if su.st == 1 { 7 } else { 0 }; if su.sq[ru] == BSTART[ru] { add("case: castled rook back in its corner", 1); }
            for u in if su.st == 1 { vec![5, 6] } else { vec![1, 2, 3] } { if su.sq[u] == BSTART[u] { add("case: unit back on a square crossed by castling", 1); } } }
        if fin.ty[0][8..16].iter().zip(fin.sq[0][8..16].iter()).any(|(t, s)| *t != 0 && *s < 64) { add("case: promoted white unit at the end", 1); }
        if (8..16).any(|u| su.ty[u] != 0) { add("case: promoted black unit at the end", 1); }
        if (0..8).any(|u| su.sq[u] < 64 && u != 4 && su.sq[u] != BSTART[u] && BSTART[..8].contains(&su.sq[u])) { add("case: piece on the starting square of another piece", 1); }
        let surv: i32 = (0..16).filter(|&u| su.sq[u] < 64).map(|u| bm[u]).sum();
        let home = (0..16).filter(|&u| su.sq[u] < 64 && su.sq[u] == BSTART[u] && bm[u] > 0).count(); add("black units that came home", home as u64);
        let co = cost(&dt, &su, 40) as i32;
        if co > surv { fail("rule 1"); }
        if co == surv { add("rule 1 tight", 1); }
        if it % 20 == 0 { if cost_slow(&su) as i32 != co { fail("cost tables"); } add("cost compared with slow version", 1); }
        let c = (0..16).filter(|&u| su.sq[u] == 64).count() as i32;
        if c > nw - 1 { fail("rule 3"); }
        let q = nw - c; let sigma = nb - co;
        if (q as usize) >= NF { continue; }
        // rule 5 counting
        let mut occb = 0u64; let mut occw = 0u64; for u in 0..16 { if su.sq[u] < 64 { occb |= bit(su.sq[u] as usize); } if fin.sq[0][u] < 64 { occw |= bit(fin.sq[0][u] as usize); } }
        let mut blk = 0u64; for u in 8..16 { if su.sq[u] < 64 && su.ty[u] == 0 { let f = su.sq[u] as usize - 8; if bit(f) & R36 & occw != 0 { blk |= bit(f); } } }
        let d3 = d3_of(&su); if d3 > 0 { add("games with D3 > 0", 1); }
        if blk.count_ones() as i32 + d3 > q + sigma { fail("rule 5"); }
        if blk.count_ones() as i32 + d3 == q + sigma { add("rule 5 tight", 1); }
        // rule 4 with random subsets
        let cu: Vec<usize> = (0..16).filter(|&u| su.sq[u] == 64).collect();
        let tab = build_tab(&mut bf, &cu, su.st, q as usize, sigma as usize, 0);
        for j in 0..6 {
            let mut h = [0u8; NF]; let mut h1 = [INF; NF]; let mut hp = false; let mut occt = 0u64;
            for u in 0..16 {
                if fin.sq[0][u] == 64 || (j > 0 && r.below(100) < [0, 30, 50, 60, 70, 80][j]) { continue; }
                let sl = slot_of(u, fin.ty[0][u] as usize); let v = unpack(tab.gv[sl][fin.sq[0][u] as usize]);
                if isfirst(u) { let mut v1 = v; v1[0] = INF; let a = conv(&h1, &v, q as usize); let b = conv(&h, &v1, q as usize); for i in 0..NF { h1[i] = a[i].min(b[i]); } if v[0] > 0 { hp = true; } }
                else { h1 = conv(&h1, &v, q as usize); }
                h = conv(&h, &v, q as usize); occt |= bit(fin.sq[0][u] as usize);
            }
            let miss = (blk & !occt).count_ones() as i32;
            let ok = |hh: &[u8; NF], qm: i32| -> bool { for a in 0..=qm { let x = hh[a as usize] as i32; if x <= sigma && q - a + sigma - x >= d3 + miss { return true; } } false };
            if !ok(&h, if hp { q } else { q - 1 }) { fail("rule 4/5 joint"); }
            if !(ok(&h, q - 1) || ((h1[q as usize] as i32) <= sigma && sigma - h1[q as usize] as i32 >= d3 + miss)) { fail("rule 4 strong form"); }
            add("rule 4 sets", 1);
            if !ok(&h, if hp { q - 1 } else { q - 2 }) { add("rule 4 sets with no spare quiet move", 1); }
        }
        // the sharper table of solve(): permanent obstacles
        {
            let nd = match black_need(&l[0], &su, nb) { None => { fail("need at the start"); return; } Some(x) => x };
            if nd.need < co { fail("need at the start below cost(F)"); }
            if nd.perm != 0 { add("sharper table: games with permanent obstacles", 1); }
            let s2 = nb - nd.need; let tab2 = build_tab(&mut bf, &cu, su.st, q as usize, s2 as usize, nd.perm);
            for j in 0..4 {
                let mut h = [0u8; NF]; let mut h1 = [INF; NF]; let mut occt = 0u64;
                for u in 0..16 {
                    if fin.sq[0][u] == 64 || (j > 0 && r.below(2) == 0) { continue; }
                    let v = unpack(tab2.gv[slot_of(u, fin.ty[0][u] as usize)][fin.sq[0][u] as usize]);
                    if isfirst(u) { let mut v1 = v; v1[0] = INF; let a = conv(&h1, &v, q as usize); let b = conv(&h, &v1, q as usize); for i in 0..NF { h1[i] = a[i].min(b[i]); } }
                    else { h1 = conv(&h1, &v, q as usize); }
                    h = conv(&h, &v, q as usize); occt |= bit(fin.sq[0][u] as usize);
                }
                let miss = (blk & !occt).count_ones() as i32;
                let mut ok = (h1[q as usize] as i32) <= s2 && s2 - h1[q as usize] as i32 >= d3 + miss;
                for a in 0..q { let x = h[a as usize] as i32; if x <= s2 && q - a + s2 - x >= d3 + miss { ok = true; } }
                if !ok { fail("sharper table"); }
                add("sharper table: sets", 1);
            }
        }
        // step 3 pruning along the game
        let mut sets: Vec<Vec<(u8, u8)>> = vec![];
        for j in 0..4 { let mut t = vec![]; for u in 0..16 { if fin.sq[0][u] == 64 || (j > 0 && r.below(2) == 0) { continue; } t.push((slot_of(u, fin.ty[0][u] as usize) as u8, fin.sq[0][u])); } sets.push(t); }
        let goal = Goal::new(&su, &sets); let act: Vec<u32> = (0..sets.len() as u32).collect(); let mut out = vec![];
        let (mut wl, mut bl) = (nw, nb);
        for (i, p) in l.iter().enumerate() {
            if i > 0 { if l[i - 1].stm == 0 { wl -= 1; } else { bl -= 1; } }
            let mut rem = 0; for (j, m) in mv.iter().enumerate().skip(i) { if l[j].stm == 1 && su.sq[m.unit as usize] < 64 { rem += 1; } }
            let nd = match black_need(p, &su, bl) { None => { fail("step 3 need"); return; } Some(x) => x };
            if nd.need > rem { fail("step 3 need too large"); }
            // units in perm must not move any more
            for m in mv.iter().skip(i).enumerate().filter(|(j, _)| l[i + j].stm == 1).map(|x| x.1) { if nd.perm >> p.sq[1][m.unit as usize].min(63) & 1 == 1 && p.sq[1][m.unit as usize] < 64 { fail("step 3 perm"); } }
            feasible_sets(p, &goal, wl, bl, &nd, &act, &mut out);
            if out.len() != act.len() { fail("step 3 sets"); }
            add("step 3 positions", 1);
            if i < mv.len() && p.stm == 0 {
                let ncap = (0..16).filter(|&u| su.sq[u] == 64 && p.sq[1][u] < 64).count() as i32;
                if mv[i].cap == 255 && wl - ncap < 1 { fail("step 3 quiet"); }
            }
        }
        if wl != 0 || bl != 0 { fail("count"); }
    }
    println!("random games test passed, seed {}, up to {} White moves, {:.1}s", seed, maxw, t0.elapsed().as_secs_f64());
    for (k, v) in &st { println!("   {} : {}", k, v); }
}

/// step 2 logic against brute force: random placements; T-search restricted to the White units of the placement
pub fn test_tsearch(n: usize, seed: u64) {
    let g = Geo::new(); let mut r = Rng(seed); let mut cnt = [0u64; 4]; let t0 = Instant::now();
    let zero = pack(&[0; NF]); let inf = pack(&[INF; NF]);
    for it in 0..n {
        let k = if r.below(3) == 0 { [0, 7, 56, 63, 1, 8, 57, 40][r.below(8)] } else { r.below(64) };
        let mut su = Setup { st: 0, ty: START_TY, sq: [64; 16] }; su.sq[4] = k as u8;
        let mut occ = bit(k);
        let place = |r: &mut Rng, occ: &mut u64| -> usize { loop {
            let s = if r.below(4) > 0 { // near the king
                let f = (k & 7) as i32 + r.below(5) as i32 - 2; let q = (k >> 3) as i32 + r.below(5) as i32 - 2; if f < 0 || f > 7 || q < 0 || q > 7 { continue; } (q * 8 + f) as usize } else { r.below(64) };
            if *occ >> s & 1 == 0 { *occ |= bit(s); return s; } } };
        let nbk = r.below(5);
        for _ in 0..nbk { let u = [0, 1, 2, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13][r.below(13)]; if su.sq[u] < 64 { continue; } let s = place(&mut r, &mut occ); if u >= 8 && (s < 8 || s >= 56) { occ &= !bit(s); continue; } su.sq[u] = s as u8; }
        let mut wu: Vec<(usize, usize, usize)> = vec![]; let nwu = 1 + r.below(7);
        for _ in 0..nwu { let u = r.below(16); if wu.iter().any(|x| x.0 == u) { continue; } let t = if u >= 8 { if r.below(3) == 0 { 1 + r.below(4) } else { 0 } } else { START_TY[u] as usize }; let s = place(&mut r, &mut occ); if t == 0 && (s < 8 || s >= 56) { occ &= !bit(s); continue; } wu.push((u, t, s)); }
        // brute force over subsets
        let mut base = Pos::empty(); base.stm = 1; for u in 0..16 { if su.sq[u] < 64 { base.put(1, u, su.ty[u] as usize, su.sq[u] as usize); } }
        let mut ms = vec![];
        let mut stale = |set: &[(usize, usize, usize)]| -> bool { let mut p = base; for &(u, t, s) in set { p.put(0, u, t, s); } if p.in_check(&g, 1) { return false; } p.legal(&g, &mut ms); ms.is_empty() };
        let mut any = false; let mut mins: Vec<Vec<(u8, u8)>> = vec![];
        for m in 0u32..(1 << wu.len()) { let set: Vec<_> = (0..wu.len()).filter(|i| m >> i & 1 == 1).map(|i| wu[i]).collect(); if stale(&set) { any = true; let mut v: Vec<(u8, u8)> = set.iter().map(|&(u, t, s)| (slot_of(u, t) as u8, s as u8)).collect(); v.sort(); mins.push(v); } }
        let mut tab = Tab { q: 5, v: 5, gv: vec![[inf; 64]; NSLOT], fe: [0; NSLOT], blka: vec![[0; NF]; 64], blkt: [0; 64] };
        for &(u, t, s) in &wu { let sl = slot_of(u, t); tab.gv[sl][s] = zero; tab.fe[sl] |= bit(s); }
        // blockers as in N1
        let mut occb = 0u64; for u in 0..16 { if su.sq[u] < 64 { occb |= bit(su.sq[u] as usize); } }
        let mut bdef = 0u64; for u in 8..16 { if su.sq[u] < 64 { let s = su.sq[u] as usize; let d = ppdir(&g, k, s, occb); if occb >> (s - 8) & 1 == 0 && !(d != 255 && d >= 2) { bdef |= bit(s - 8); } } }
        let mut ts = TS::new(&g, &tab, &su, 5, bdef, 0, Mode::Def, false);
        let e = ts.exists();
        if e != any { println!("FAIL tsearch it {} exists {} brute {} {} {:?}", it, e, any, setup_name(&su), wu); std::process::exit(1); }
        let mut ta = TS::new(&g, &tab, &su, 5, bdef, 0, Mode::Def, true); ta.exists();
        let a = minimal(ta.found.clone()); let b = minimal(mins);
        if a != b { println!("FAIL minimal sets it {} {:?} {:?}", it, a, b); std::process::exit(1); }
        cnt[0] += 1; if any { cnt[1] += 1; cnt[2] += a.len() as u64; if a.iter().any(|t| t.len() >= 3) { cnt[3] += 1; } }
    }
    println!("step 2 logic test passed: {} placements, {} with a White set, {} minimal sets, {} with 3 or more units, {:.1}s", cnt[0], cnt[1], cnt[2], cnt[3], t0.elapsed().as_secs_f64());
}

/// vectors g(a) against a plain recursive search of all routes
pub fn test_vectors(n: usize, seed: u64) {
    let g = Geo::new(); let mut r = Rng(seed); let mut bf = Bufs::new(); let t0 = Instant::now(); let mut cmpd = 0u64;
    fn tr(g: &Geo, t: usize, s: usize, mv: &mut Vec<(usize, bool, bool)>) { // target, quiet allowed, capture allowed
        mv.clear();
        if t == P { if s < 56 { mv.push((s + 8, true, false)); if s >> 3 == 1 { mv.push((s + 16, true, false)); } for x in Bits(g.wp[s]) { mv.push((x, false, true)); } } }
        else { for x in 0..64 { if x == s { continue; } let ok = match t { N => g.knight[s] >> x & 1 == 1, K => g.king[s] >> x & 1 == 1, B => (x & 7) as i32 - (s & 7) as i32 == (x >> 3) as i32 - (s >> 3) as i32 || (x & 7) as i32 - (s & 7) as i32 == (s >> 3) as i32 - (x >> 3) as i32, R => x & 7 == s & 7 || x >> 3 == s >> 3, _ => x & 7 == s & 7 || x >> 3 == s >> 3 || ((x & 7) as i32 - (s & 7) as i32).abs() == ((x >> 3) as i32 - (s >> 3) as i32).abs() }; if ok { mv.push((x, true, true)); } } }
    }
    fn go(g: &Geo, price: &Vec<Vec<u32>>, t: usize, s: usize, mask: usize, a: usize, p: u32, q: usize, v: u32, best: &mut Vec<Vec<Vec<u32>>>, seen: &mut std::collections::HashMap<(usize, usize, usize, usize), u32>) {
        if t != P || s < 56 { if p < best[t][s][a] { best[t][s][a] = p; } }
        if let Some(&x) = seen.get(&(t, s, mask, a)) { if x <= p { return; } } seen.insert((t, s, mask, a), p);
        if t == P && s >= 56 { for t2 in 1..5 { go(g, price, t2, s, mask, a, p, q, v, best, seen); } return; }
        let mut mv = vec![]; tr(g, t, s, &mut mv);
        for (x, qu, ca) in mv {
            if qu && a < q { go(g, price, t, x, mask, a + 1, p, q, v, best, seen); }
            if ca { for i in 0..price.len() { if mask >> i & 1 == 0 && p + price[i][x] <= v { go(g, price, t, x, mask | 1 << i, a, p + price[i][x], q, v, best, seen); } } }
        }
    }
    for _ in 0..n {
        let c = r.below(6); let mut cu: Vec<usize> = vec![]; while cu.len() < c { let u = r.below(16); if u != 4 && !cu.contains(&u) { cu.push(u); } } cu.sort();
        let st = r.below(3) as u8; let q = r.below(5); let v = r.below(7);
        let tab = build_tab(&mut bf, &cu, st, q, v, 0);
        let price: Vec<Vec<u32>> = cu.iter().map(|&x| (0..64).map(|s| {
            // least number of moves on the empty board, by definition of Rule 4
            if x >= 8 { let d = bp_dist(BSTART[x] as usize, s); if d < 99 { d } else { 6 } }
            else { let from = if x == 7 && st == 1 { 61 } else if x == 0 && st == 2 { 59 } else { BSTART[x] as usize }; let mut b = [0u8; 64]; bfs(START_TY[x] as usize, from, 0, &mut b); b[s] as u32 }
        }).collect()).collect();
        for u in 0..16 {
            let mut best = vec![vec![vec![99u32; q + 1]; 64]; 6]; let mut seen = std::collections::HashMap::new();
            go(&g, &price, START_TY[u] as usize, WSTART[u] as usize, 0, 0, 0, q, v as u32, &mut best, &mut seen);
            if u == 4 { for s in [6, 2] { go(&g, &price, K, s, 0, 0, 0, q, v as u32, &mut best, &mut seen); } }
            let types: Vec<usize> = if u < 8 { vec![START_TY[u] as usize] } else { vec![0, 1, 2, 3, 4] };
            for t in types { for s in 0..64 {
                let ve = unpack(tab.gv[slot_of(u, t)][s]); let mut m = 99;
                for a in 0..=q { m = m.min(best[t][s][a]); let w = if ve[a] == INF { 99 } else { ve[a] as u32 }; cmpd += 1; if w != m { println!("FAIL vector unit {} type {} square {} a {} table {} search {} C {:?} st {} q {} v {}", u, t, sqname(s), a, w, m, cu, st, q, v); std::process::exit(1); } }
            } }
        }
    }
    println!("vector test passed: {} captured sets, {} entries compared, {:.1}s", n, cmpd, t0.elapsed().as_secs_f64());
}

/// completeness of step 1: random walk through setups that satisfy the four conditions (tested from scratch); each must be produced by the enumeration
pub fn test_enum(n: usize, seed: u64, a: i32, v: i32) {
    let g = Geo::new(); let dt = DistTab::new(3); let o = Opts::new(v as u32); let mut r = Rng(seed); let t0 = Instant::now();
    // starting points: known games
    let mut pool: Vec<Setup> = vec![];
    for k in KNOWN.iter() { let (p, _, _) = play(&g, k); pool.push(setup_of(&p)); }
    pool.retain(|s| n1_check(&g, &dt, s, a, v).is_some());
    if pool.is_empty() { println!("no starting point for {} {}", a, v); return; }
    let mut cur = pool[0]; let mut acc = 0u64; let mut distinct = std::collections::HashSet::new(); let mut stc = [0u64; 3]; let mut promo = 0u64;
    for it in 0..n {
        if it % 200000 == 0 { cur = pool[r.below(pool.len())]; }
        let mut s = cur;
        if r.below(40) == 0 { s.st = r.below(3) as u8; }
        for _ in 0..1 + r.below(3) {
            let u = r.below(16);
            match r.below(10) {
                0 | 1 => { if u != 4 { s.sq[u] = 64; s.ty[u] = START_TY[u]; } }
                2 | 3 => { s.sq[u] = BSTART[u]; s.ty[u] = START_TY[u]; }
                4 => { let w = r.below(16); if s.sq[u] < 64 && s.sq[w] < 64 { let x = s.sq[u]; s.sq[u] = s.sq[w]; s.sq[w] = x; } }
                5 if u >= 8 && r.below(6) == 0 => { s.ty[u] = 1 + r.below(4) as u8; s.sq[u] = r.below(64) as u8; }
                _ => { let l = &o.list[s.st as usize][u]; let m = l.len().min(if u >= 8 { 12 } else { 40 }); let x = l[r.below(m)]; s.ty[u] = x.0; s.sq[u] = x.1; }
            }
        }
        let mut bad = false; for u in 0..16 { if s.sq[u] < 64 && s.ty[u] == 0 && (s.sq[u] < 8 || s.sq[u] >= 56) { bad = true; } if s.sq[u] == 64 { s.ty[u] = START_TY[u]; } }
        if bad { continue; }
        if n1_check(&g, &dt, &s, a, v).is_some() {
            cur = s; acc += 1; stc[s.st as usize] += 1; if (8..16).any(|u| s.ty[u] > 0) { promo += 1; }
            if distinct.len() < 3_000_000 { distinct.insert(s); }
            if !Enum::new(&g, &dt, &o, a, v).member(&s) { println!("FAIL enumeration misses {}", setup_name(&s)); std::process::exit(1); }
        }
    }
    println!("step 1 completeness test A={} V={}: {} tries, {} setups met (castling none/K/Q {:?}, {} with a promoted unit), {} distinct, all produced by the enumeration, {:.1}s", a, v, n, acc, stc, promo, distinct.len(), t0.elapsed().as_secs_f64());
}

/// stalemates in longer games made from the known ones by inserting detours; steps 2 and 3 must find a stalemate in every such setup
pub fn test_longer(n: usize, seed: u64, extra: usize, maxtry: u64) {
    let g = Geo::new(); let dt = DistTab::new(3); let zob = Zob::new(); let mut tt = TT::new(22); let mut bf = Bufs::new(); let mut r = Rng(seed); let t0 = Instant::now();
    let mut done = 0; let mut tried = 0u64; let mut seen = std::collections::HashSet::new(); let mut nodes = 0u64; let mut maxn = 0; let mut lim = 0; let mut byp = std::collections::BTreeMap::<usize, u32>::new();
    while done < n {
        tried += 1; if tried > maxtry { break; }
        let (_, _, base) = play(&g, KNOWN[r.below(3)]);
        let mut wq: Vec<Mv> = base.iter().step_by(2).cloned().collect(); let mut bq: Vec<Mv> = base.iter().skip(1).step_by(2).cloned().collect();
        // play with random interleaving: at random moments one side makes a random move instead
        let mut p = Pos::start(r.below(2) as u8); let first = p.stm; let mut mv: Vec<Mv> = vec![]; let mut ms = vec![]; let mut ex = extra; let mut ok = true;
        wq.reverse(); bq.reverse();
        while !(wq.is_empty() && p.stm == 0) && mv.len() < 40 {
            p.legal(&g, &mut ms); if ms.is_empty() { break; }
            let qu = if p.stm == 0 { &mut wq } else { &mut bq };
            let want = qu.last().and_then(|w| ms.iter().find(|m| m.unit == w.unit && m.to == w.to && m.promo == w.promo).cloned());
            let m = if want.is_none() || (ex > 0 && r.below(6) == 0) { if ex == 0 { ok = false; break; } ex -= 1; ms[r.below(ms.len())] } else { qu.pop(); want.unwrap() };
            p = p.make(&m); mv.push(m);
            if wq.is_empty() && p.stm == 1 { break; }
        }
        if !ok || p.stm != 1 || p.in_check(&g, 1) { continue; }
        p.legal(&g, &mut ms); if !ms.is_empty() { continue; }
        let su = setup_of(&p);
        let nw = mv.iter().enumerate().filter(|(i, _)| (i % 2 == 0) == (first == 0)).count() as i32; let nb = mv.len() as i32 - nw;
        if !seen.insert((su, nw, nb)) { continue; }
        let c = su.sq.iter().filter(|&&s| s == 64).count() as i32; if nw - c >= NF as i32 { continue; }
        let chk = n1_check(&g, &dt, &su, nw, nb);
        if chk.is_none() { println!("FAIL N1 test rejects a real stalemate {} : {}", show_game(&mv, first), setup_name(&su)); std::process::exit(1); }
        let o = Opts::new(nb as u32); if !Enum::new(&g, &dt, &o, nw, nb).member(&su) { println!("FAIL enumeration misses a real stalemate {}", setup_name(&su)); std::process::exit(1); }
        let (co, bs, d3) = chk.unwrap(); let cu: Vec<usize> = (0..16).filter(|&u| su.sq[u] == 64).collect();
        let tab = build_tab(&mut bf, &cu, su.st, (nw - c) as usize, nb as usize, 0);
        for md in [Mode::Def, Mode::Drop, Mode::Strong] { let mut ts = TS::new(&g, &tab, &su, nb - co, bs, d3, md, false); if !ts.precheck() || !ts.exists() { println!("FAIL step 2 rejects a real stalemate {}", setup_name(&su)); std::process::exit(1); } }
        let t1 = Instant::now(); let re = solve(&g, &dt, &zob, &mut tt, &mut bf, &su, nw, nb, r.next(), 1_000_000, 100_000);
        if t1.elapsed().as_secs_f64() > 5.0 { println!("   slow {:.1}s sets {} nodes {} plies {} {}", t1.elapsed().as_secs_f64(), re.nsets, re.nodes, mv.len(), setup_name(&su)); } if re.aborted || re.overflow { lim += 1; }
        else if re.found.is_none() { println!("FAIL step 3 finds nothing for {} : {}", show_game(&mv, first), setup_name(&su)); std::process::exit(1); }
        *byp.entry(mv.len()).or_insert(0) += 1; done += 1; nodes += re.nodes; maxn = maxn.max(re.nodes);
    }
    println!("  by number of plies {:?}, search limit reached {}", byp, lim); println!("longer stalemates test passed: {} different (setup, lengths) with up to {} extra moves, {} attempts, nodes {} (largest {}), {:.1}s", done, extra, tried, nodes, maxn, t0.elapsed().as_secs_f64());
}

/// many different stalemates in legal games, found by a random walk through near-stalemates that starts from the known games
/// (the walk uses only the move generator); every one must pass steps 1, 2 and (within a node limit) 3
pub fn test_walk(secs: f64, seed: u64, maxw: usize, file: &str, thr: i32) {
    let g = Geo::new(); let dt = DistTab::new(1); let zob = Zob::new(); let mut tt = TT::new(22); let mut bf = Bufs::new(); let mut r = Rng(seed); let t0 = Instant::now();
    let mut seen = std::collections::HashSet::new(); let mut byp = std::collections::BTreeMap::<usize, u32>::new(); let mut lim = 0; let mut solved = 0; let mut stc = [0u32; 3]; let mut prom = 0; let mut skipped = 0; let mut epc = 0; let mut pinned = 0; let mut evals = 0u64; let mut kings = std::collections::BTreeSet::new(); let mut d3c = 0;
    let mut fh = std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap();
    let mut ms = Vec::with_capacity(64); let mut ms2 = Vec::with_capacity(64);
    while t0.elapsed().as_secs_f64() < secs {
        // a new walk
        let nw = 10 + r.below(maxw - 9); let (_, _, base) = play(&g, KNOWN[r.below(3)]);
        let first = r.below(2) as u8; let plies = if first == 0 { 2 * nw - 1 } else { 2 * nw };
        let rnd = Mv { from: 0, to: 0, unit: 99, promo: 0, flag: 0, cap: 255 };
        // one list of moves for each side
        let mut seq: [Vec<Mv>; 2] = [base.iter().step_by(2).cloned().collect(), base.iter().skip(1).step_by(2).cloned().collect()];
        let need = [nw, plies - nw];
        for c in 0..2 { while seq[c].len() < need[c] { let j = r.below(seq[c].len() + 1); seq[c].insert(j, rnd); } }
        let mut cur = 1000i32; let mut firsttry = true;
        for _ in 0..60_000 {
            if t0.elapsed().as_secs_f64() > secs { break; }
            let mut s2 = seq.clone();
            if !firsttry { for _ in 0..1 + r.below(2) { let c = r.below(2); let v = &mut s2[c]; if v.is_empty() { continue; } match r.below(6) {
                0 => { let i = r.below(v.len()); v.remove(i); let j = r.below(v.len() + 1); v.insert(j, rnd); }
                1 => { let i = r.below(v.len()); let j = r.below(v.len()); v.swap(i, j); }
                2 => { let i = r.below(v.len()); let j = i + 1; if j < v.len() { v.swap(i, j); } }
                _ => { let i = r.below(v.len()); v[i].unit = 99; }
            } } }
            firsttry = false;
            evals += 1;
            let mut p = Pos::start(first); let mut best = 1000; let mut hit = None; let mut ep = false; let mut out: Vec<Mv> = Vec::with_capacity(plies); let mut o2: [Vec<Mv>; 2] = [vec![], vec![]];
            for i in 0..plies {
                p.legal(&g, &mut ms); if ms.is_empty() { best = best.max(500); break; }
                let c = p.stm as usize; let j = o2[c].len();
                let m = if j < s2[c].len() { let w = s2[c][j]; ms.iter().find(|m| m.unit == w.unit && m.to == w.to && m.promo == w.promo).cloned() } else { None };
                let m = m.unwrap_or_else(|| { if r.below(8) == 0 { let sp: Vec<Mv> = ms.iter().filter(|m| m.flag >= 2 || m.promo > 0).cloned().collect(); if !sp.is_empty() { return sp[r.below(sp.len())]; } } ms[r.below(ms.len())] });
                out.push(m); o2[c].push(m); if m.flag == 2 { ep = true; }
                p = p.make(&m);
                if p.stm == 1 && i + 5 >= plies {
                    p.legal(&g, &mut ms2); let chk = p.in_check(&g, 1);
                    if ms2.is_empty() && !chk { hit = Some((p, ep, out.clone())); best = 0; break; }
                    best = best.min(ms2.len() as i32 * 10 + if chk { 60 } else { 0 });
                }
            }
            if best <= cur || best <= thr { cur = best; for c in 0..2 { while o2[c].len() < need[c] { o2[c].push(rnd); } } seq = o2; }
            if let Some((p, ep, mv)) = hit {
                let su = setup_of(&p); let nw = mv.iter().enumerate().filter(|(i, _)| (i % 2 == 0) == (first == 0)).count() as i32; let nb = mv.len() as i32 - nw;
                if !seen.insert(su) { continue; }
                { use std::io::Write; writeln!(fh, "{} {} {} | {}", mv.len(), first, enc(&su), show_game(&mv, first)).unwrap(); }
                *byp.entry(mv.len()).or_insert(0) += 1; stc[su.st as usize] += 1; if (8..16).any(|u| su.ty[u] > 0) { prom += 1; } if ep { epc += 1; } kings.insert(su.sq[4]);
                let c = su.sq.iter().filter(|&&s| s == 64).count() as i32;
                let fail = |w: &str| { println!("FAIL {} : {} | {}", w, setup_name(&su), show_game(&mv, first)); std::process::exit(1); };
                let chk = n1_check(&g, &dt, &su, nw, nb); if chk.is_none() { fail("N1 test"); }
                let (co, bs, d3) = chk.unwrap(); if d3 > 0 { d3c += 1; }
                let k = su.sq[4] as usize; let mut occ = 0; for u in 0..16 { if su.sq[u] < 64 { occ |= bit(su.sq[u] as usize); } }
                if (0..16).any(|u| u != 4 && su.sq[u] < 64 && su.ty[u] != 0 && g.exits[su.ty[u] as usize][su.sq[u] as usize] & !occ != 0) { pinned += 1; }
                let o = Opts::new(nb as u32); if !Enum::new(&g, &dt, &o, nw, nb).member(&su) { fail("enumeration"); }
                if nw - c >= NF as i32 { skipped += 1; continue; }
                let cu: Vec<usize> = (0..16).filter(|&u| su.sq[u] == 64).collect();
                let tab = build_tab(&mut bf, &cu, su.st, (nw - c) as usize, (nb - co) as usize, 0);
                for md in [Mode::Def, Mode::Drop, Mode::Strong] { let mut ts = TS::new(&g, &tab, &su, nb - co, bs, d3, md, false); if !ts.precheck() || !ts.exists() { fail("step 2"); } }
                let re = solve(&g, &dt, &zob, &mut tt, &mut bf, &su, nw, nb, r.next(), 30_000, 3_000);
                if re.found.is_some() { solved += 1; } else if re.aborted { lim += 1; } else { fail("step 3"); }
            }
        }
    }
    println!("walk test passed: {} games tried, {} different stalemated setups, by number of plies {:?} (castling none/K/Q {:?}, promoted unit {}, en passant in the game {}, with a pinned piece {}, with D3 > 0 {}, king squares {}); step 3 found a stalemate in {}, node limit reached in {}, too many quiet moves for the tables {}, {:.0}s", evals, seen.len(), byp, stc, prom, epc, pinned, d3c, kings.len(), solved, lim, skipped, t0.elapsed().as_secs_f64());
}

/// random setups near the N1 set with the verdict of n1_check, for comparison with check_n1.py
pub fn sample(n: usize, seed: u64, a: i32, v: i32) {
    let g = Geo::new(); let dt = DistTab::new(1); let o = Opts::new(v as u32); let mut r = Rng(seed);
    let (p, _, _) = play(&g, KNOWN[2]); let mut cur = setup_of(&p); let mut out = 0; let mut yes = 0; let mut it = 0u64;
    while out < n {
        it += 1; let mut s = cur; if r.below(20) == 0 { s.st = r.below(3) as u8; }
        for _ in 0..1 + r.below(3) { let u = r.below(16); match r.below(10) {
            0 | 1 => { if u != 4 { s.sq[u] = 64; s.ty[u] = START_TY[u]; } }
            2 | 3 => { s.sq[u] = BSTART[u]; s.ty[u] = START_TY[u]; }
            _ => { let l = &o.list[s.st as usize][u]; let m = l.len().min(if u >= 8 && r.below(20) > 0 { 12 } else { 40 }); let x = l[r.below(m)]; s.ty[u] = x.0; s.sq[u] = x.1; }
        } }
        let mut occ = 0u64; let mut dup = false; for u in 0..16 { if s.sq[u] < 64 { if occ >> s.sq[u] & 1 == 1 { dup = true; } occ |= bit(s.sq[u] as usize); } } if dup { continue; }
        let c = n1_check(&g, &dt, &s, a, v);
        if c.is_some() { cur = s; }
        if it % 50 != 0 { continue; }
        if c.is_none() && yes * 2 < out { continue; }
        out += 1; if c.is_some() { yes += 1; }
        println!("{} | {}", enc(&s), match c { Some((x, y, z)) => format!("{} {} {}", x, y, z), None => "no".into() });
    }
}

/// the game search on arbitrary targets: the end of a random legal game must be found again by the search with the same number of moves
pub fn test_target(n: usize, seed: u64, maxw: usize, limit: u64) {
    let g = Geo::new(); let zob = Zob::new(); let mut tt = TT::new(21); let mut r = Rng(seed); let t0 = Instant::now();
    let mut st = std::collections::BTreeMap::<&str, u64>::new(); let mut nodes = 0u64;
    for it in 0..n {
        let (l, mv) = random_game(&g, &mut r, maxw); let fin = l.last().unwrap(); let su = setup_of(fin);
        let nw = l.iter().take(mv.len()).filter(|p| p.stm == 0).count() as i32;
        let part = r.below(3); // 0: all White units, 1 or 2: a random part of them
        let mut t = vec![]; for u in 0..16 { if fin.sq[0][u] == 64 || (part > 0 && r.below(4) == 0) { continue; } t.push((slot_of(u, fin.ty[0][u] as usize) as u8, fin.sq[0][u])); }
        let goal = Goal::new(&su, &[t]);
        let mut gm = Game { g: &g, zob: &zob, goal: &goal, tt: &mut tt, salt: r.next(), nodes: 0, limit, path: vec![], found: None, aborted: false, target: true };
        let p = l[0]; let act = [0u32];
        let bl = if p.stm == 0 { nw - 1 } else { nw };
        let mut out = vec![]; let nd = match black_need(&p, &su, bl) { Some(x) => x, None => { println!("FAIL target need {}", it); std::process::exit(1) } };
        feasible_sets(&p, &goal, nw, bl, &nd, &act, &mut out);
        let ok = !out.is_empty() && if p.stm == 0 { gm.white(&p, nw, &act) } else { gm.black(&p, nw, &act) };
        *st.entry("games").or_insert(0) += 1; nodes += gm.nodes;
        let feat: Vec<&'static str> = { let mut f = vec![]; for (i, m) in mv.iter().enumerate() { let b = l[i].stm == 1; if m.flag == 2 { f.push(if b { "with black en passant" } else { "with white en passant" }); } if m.flag >= 3 { f.push(if b { "with black castling" } else { "with white castling" }); } if m.promo > 0 { f.push(if b { "with black promotion" } else { "with white promotion" }); } } f.sort(); f.dedup(); f };
        if gm.aborted { *st.entry("node limit reached").or_insert(0) += 1; continue; }
        if !ok { println!("FAIL target {} not found again: {} | {}", it, show_game(&mv, l[0].stm), setup_name(&su)); std::process::exit(1); }
        *st.entry("found again").or_insert(0) += 1; for f in feat { *st.entry(f).or_insert(0) += 1; }
        // the game found must be legal and end in the target
        let mut q = l[0]; let mut ms = vec![]; for m in gm.found.as_ref().unwrap() { q.legal(&g, &mut ms); if !ms.contains(m) { println!("FAIL illegal"); std::process::exit(1); } q = q.make(m); }
        if setup_of(&q) != su { println!("FAIL wrong end"); std::process::exit(1); }
    }
    println!("target test passed, up to {} White moves, seed {}, node limit {}: nodes {}, {:.1}s", maxw, seed, limit, nodes, t0.elapsed().as_secs_f64());
    for (k, v) in &st { println!("   {} : {}", k, v); }
}
