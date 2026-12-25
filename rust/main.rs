mod base; mod rules; mod enumf; mod tsearch; mod game; mod tests;
use base::*; use rules::*; use enumf::*; use tsearch::*; use game::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use std::io::Write;

fn arg<T: std::str::FromStr>(a: &[String], name: &str, def: T) -> T {
    for i in 0..a.len() { if a[i] == name { if let Ok(x) = a[i + 1].parse() { return x; } } } def
}
fn cmd_perft() {
    let g = Geo::new();
    let p = Pos::start(0);
    for d in 1..=5 { println!("start depth {} : {}", d, perft(&p, &g, d)); }
    let k = Pos::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -");
    for d in 1..=4 { println!("kiwipete depth {} : {}", d, perft(&k, &g, d)); }
}
fn csets(a: i32) -> Vec<u16> {
    let mut v = vec![];
    for m in 0u32..65536 { if m & 16 != 0 { continue; } if (m.count_ones() as i32) < a { v.push(m as u16); } }
    v
}
/// Steps 1 and 2 for all captured sets, streaming
fn cmd_enum(args: &[String]) {
    let a: i32 = args[0].parse().unwrap(); let v: i32 = args[1].parse().unwrap();
    let threads = arg(args, "-t", 3usize); let seed = arg(args, "-s", 1u64); let maxc = arg(args, "-n", usize::MAX);
    let n2on = arg(args, "-n2", 1i32); let plain = arg(args, "-plain", 0i32) == 1; let onlyc = arg(args, "-c", -1i32); let sep = arg(args, "-sep", 0i32) == 1; let order = arg(args, "-order", 0u8); let nolb = arg(args, "-nolb", 0i32) == 1;
    let out: String = arg(args, "-o", String::new());
    let g = Geo::new(); let t0 = Instant::now();
    let dt = DistTab::new(threads); let o = Opts::new(v as u32);
    println!("tables ready {:.1}s", t0.elapsed().as_secs_f64());
    let mut cs = csets(a);
    if onlyc >= 0 { cs = vec![onlyc as u16]; }
    let mut r = Rng(seed); for i in (1..cs.len()).rev() { let j = r.below(i + 1); cs.swap(i, j); }
    let total = cs.len(); let lim = maxc.min(total);
    let ck: String = arg(args, "-k", String::new());
    let mut donec = std::collections::HashSet::new(); let mut tot0 = [0u64; 8];
    if !ck.is_empty() { if let Ok(t) = std::fs::read_to_string(&ck) { for l in t.lines() { let v: Vec<u64> = l.split_whitespace().filter_map(|x| x.parse().ok()).collect(); if v.len() == 9 && donec.insert(v[0] as u16) { for j in 0..8 { tot0[j] += v[j + 1]; } } } println!("resuming: {} captured sets already done", donec.len()); } }
    let ckf = Mutex::new(if ck.is_empty() { None } else { Some(std::fs::OpenOptions::new().create(true).append(true).open(&ck).unwrap()) });
    let next = AtomicUsize::new(0);
    let tot = Mutex::new(tot0); // n1, precheck passed, n2def, n2drop, nodes, leaves, tsnodes, csets done
    let file = Mutex::new(if out.is_empty() { None } else { Some(std::fs::OpenOptions::new().create(true).append(true).open(&out).unwrap()) });
    let last = Mutex::new(Instant::now());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| {
                let mut bf = Bufs::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed); if i >= lim { break; }
                    let cm = cs[i]; if donec.contains(&cm) { continue; } let cu: Vec<usize> = (0..16).filter(|&u| cm >> u & 1 == 1).collect();
                    let q = a - cu.len() as i32;
                    let mut l = [0u64; 8]; let mut lines = String::new();
                    for st in 0..3usize {
                        let mut en = Enum::new(&g, &dt, &o, a, v); en.plain = plain;
                        let mut tab: Option<Tab> = None;
                        en.run(cm, st, &mut |su: &Setup, co: i32, bs: u64, d3: i32| {
                            if n2on == 0 { if !out.is_empty() { lines += &enc(su); lines += "\n"; } return; }
                            if tab.is_none() { tab = Some(build_tab(&mut bf, &cu, st as u8, q as usize, v as usize, 0)); }
                            let tb = tab.as_ref().unwrap();
                            let mut ts = TS::new(&g, tb, su, v - co, bs, d3, if sep { Mode::Sep } else { Mode::Def }, false);
                            ts.order = order; ts.nolb = nolb;
                            if !nolb && !ts.precheck() { return; }
                            l[1] += 1;
                            let e = ts.exists(); l[6] += ts.nodes;
                            if e {
                                l[2] += 1;
                                let mut td = TS::new(&g, tb, su, v - co, bs, d3, Mode::Drop, false);
                                td.order = order;
                                let e2 = td.exists();
                                if e2 { l[3] += 1; }
                                lines += &enc(su); lines += if e2 { " 1\n" } else { " 0\n" };
                            }
                        });
                        l[0] += en.n1; l[4] += en.nodes; l[5] += en.leaves;
                    }
                    l[7] = 1;
                    if !lines.is_empty() { if let Some(f) = file.lock().unwrap().as_mut() { f.write_all(lines.as_bytes()).unwrap(); } }
                    if let Some(f) = ckf.lock().unwrap().as_mut() { f.write_all(format!("{} {} {} {} {} {} {} {} {}\n", cm, l[0], l[1], l[2], l[3], l[4], l[5], l[6], l[7]).as_bytes()).unwrap(); }
                    let mut tt = tot.lock().unwrap(); for j in 0..8 { tt[j] += l[j]; }
                    let mut la = last.lock().unwrap();
                    if la.elapsed().as_secs() >= 30 {
                        *la = Instant::now();
                        println!("[{:.0}s] sets of captured units {}/{} n1={} pre={} n2def={} n2drop={} nodes={} leaves={} tsnodes={}", t0.elapsed().as_secs_f64(), tt[7], total, tt[0], tt[1], tt[2], tt[3], tt[4], tt[5], tt[6]);
                        std::io::stdout().flush().unwrap();
                    }
                }
            });
        }
    });
    if let Some(f) = file.lock().unwrap().as_mut() { f.flush().unwrap(); }
    let tt = tot.lock().unwrap();
    println!("DONE A={} V={} captured sets {}/{} N1={} pre={} N2def={} N2drop={} nodes={} leaves={} tsnodes={} time {:.1}s", a, v, tt[7], total, tt[0], tt[1], tt[2], tt[3], tt[4], tt[5], tt[6], t0.elapsed().as_secs_f64());
}
pub struct Res { pub nsets: usize, pub nodes: u64, pub found: Option<(Vec<Mv>, u8)>, pub aborted: bool, pub overflow: bool, pub need: i32 }
/// Steps 2 (sharper version, all sets) and 3 for one setup
fn solve(g: &Geo, dt: &DistTab, zob: &Zob, tt: &mut TT, bf: &mut Bufs, su: &Setup, a: i32, v: i32, salt: u64, limit: u64, maxsets: usize) -> Res { solve_mode(g, dt, zob, tt, bf, su, a, v, salt, limit, maxsets, 0) }
/// tmode 0: White sets from the sharper table; 1: White sets exactly as in N2 (transparent board, definition); 2: no White sets at all, the game search only uses the moves Black needs and the number of captures
fn solve_mode(g: &Geo, dt: &DistTab, zob: &Zob, tt: &mut TT, bf: &mut Bufs, su: &Setup, a: i32, v: i32, salt: u64, limit: u64, maxsets: usize, tmode: u8) -> Res {
    let mut res = Res { nsets: 0, nodes: 0, found: None, aborted: false, overflow: false, need: 0 };
    let (_, bs, d3) = match n1_check(g, dt, su, a, v) { Some(x) => x, None => return res };
    let start = Pos::start(1);
    let nd = match black_need(&start, su, v) { Some(x) => x, None => return res };
    res.need = nd.need;
    let cu: Vec<usize> = (0..16).filter(|&u| su.sq[u] == 64).collect();
    let q = a - cu.len() as i32; let sigma = v - nd.need;
    let tab = if tmode == 0 { build_tab(bf, &cu, su.st, q as usize, sigma as usize, nd.perm) } else { build_tab(bf, &cu, su.st, q as usize, v as usize, 0) };
    let (co, _, _) = n1_check(g, dt, su, a, v).unwrap();
    let mut ts = TS::new(g, &tab, su, if tmode == 0 { sigma } else { v - co }, bs, d3, if tmode == 0 { Mode::Strong } else { Mode::Def }, true);
    ts.maxfound = maxsets;
    if tmode < 2 { if !ts.precheck() { return res; } ts.exists(); }
    let goal = if tmode == 2 { res.nsets = 1; Goal::new(su, &[vec![]]) } else if ts.overflow { res.overflow = true; res.nsets = ts.found.len(); Goal::new(su, &[vec![]]) } else {
        let l = minimal(std::mem::take(&mut ts.found)); res.nsets = l.len();
        if l.is_empty() { return res; }
        Goal::new(su, &l)
    };
    let act: Vec<u32> = (0..goal.ts.len() as u32).collect();
    let mut gm = Game { g, zob, goal: &goal, tt, salt, nodes: 0, limit, path: vec![], found: None, aborted: false, target: false };
    for first in [0u8, 1] {
        let p = Pos::start(first);
        let wl = if first == 0 { a.min(v + 1) } else { a.min(v) };
        let bl = if first == 0 { wl - 1 } else { wl };
        if let Some(nd2) = black_need(&p, su, bl) {
            let mut act2 = vec![];
            feasible_sets(&p, &goal, wl, bl, &nd2, &act, &mut act2);
            if act2.is_empty() { continue; }
            gm.path.clear();
            let r = if first == 0 { gm.white(&p, wl, &act2) } else { gm.black(&p, wl, &act2) };
            if r { res.found = Some((gm.found.clone().unwrap(), first)); break; }
            if gm.aborted { break; }
        }
    }
    res.nodes = gm.nodes; res.aborted = gm.aborted;
    res
}
fn show_game(ms: &[Mv], first: u8) -> String {
    // first = 0: the stalemating side is the real White; first = 1: the stalemating side is the real Black, so turn the board over
    ms.iter().map(|m| if first == 0 { mvname(m) } else { mvname_flip(m) }).collect::<Vec<_>>().join(" ")
}
fn play(g: &Geo, moves: &str) -> (Pos, Vec<Pos>, Vec<Mv>) {
    let mut p = Pos::start(0); let mut l = vec![p]; let mut mv = vec![]; let mut ms = vec![];
    for x in moves.split_whitespace() {
        p.legal(g, &mut ms);
        let m = *ms.iter().find(|m| mvname(m) == x).unwrap_or_else(|| panic!("illegal {}", x));
        p = p.make(&m); l.push(p); mv.push(m);
    }
    (p, l, mv)
}
fn setup_of(p: &Pos) -> Setup {
    let mut su = Setup { st: p.bcast, ty: START_TY, sq: [64; 16] };
    for u in 0..16 { if p.sq[1][u] < 64 { su.sq[u] = p.sq[1][u]; su.ty[u] = p.ty[1][u]; } }
    su
}
const KNOWN: [&str; 3] = [
    "e2e3 a7a5 d1h5 a8a6 h5a5 h7h5 a5c7 a6h6 h2h4 f7f6 c7d7 e8f7 d7b7 d8d3 b7b8 d3h7 b8c8 f7g6 c8e6",
    "c2c4 h7h5 h2h4 a7a5 d1a4 a8a6 a4a5 a6h6 a5c7 f7f6 c7d7 e8f7 d7b7 d8d3 b7b8 d3h7 b8c8 f7g6 c8e6",
    "d2d4 c7c5 d4c5 f7f6 d1d7 e8f7 d7d8 c8f5 d8b8 h7h5 b8a8 h8h6 a8b7 a7a6 b7a6 f5h7 h2h4 f7g6 a6e6"];
/// stalemates without captures (C. H. Wheeler was the first to find one, 1887), 12 moves each: only steps 1 and 2 (needs the build with 20 fields: rustc --cfg big)
fn cmd_nocap() {
    let g = Geo::new(); let dt = DistTab::new(1); let mut bf = Bufs::new();
    for gm in ["d2d4 d7d6 d1d2 e7e5 a2a4 e5e4 d2f4 f7f5 h2h3 f8e7 f4h2 c8e6 a1a3 c7c5 a3g3 d8a5 b1d2 e7h4 f2f3 e6b3 d4d5 e4e3 c2c4 f5f4",
               "d2d4 e7e5 d1d2 e5e4 d2f4 f7f5 h2h3 f8b4 b1d2 d7d6 f4h2 c8e6 a2a4 d8h4 a1a3 c7c5 a3g3 f5f4 f2f3 e6b3 d4d5 b4a5 c2c4 e4e3"] {
        // the first mover is stalemated: play with colours exchanged, i.e. "Black" (stalemated) starts
        let mut p = Pos::start(1); let mut ms = vec![];
        for x in gm.split_whitespace() { p.legal(&g, &mut ms); let m = *ms.iter().find(|m| mvname_flip(m) == x).unwrap_or_else(|| panic!("illegal {}", x)); p = p.make(&m); }
        p.legal(&g, &mut ms); let su = setup_of(&p);
        println!("legal replies {} check {} : {}", ms.len(), p.in_check(&g, 1), setup_name(&su));
        let (a, v) = (12, 12); let c = n1_check(&g, &dt, &su, a, v); println!("  N1(12,12) test {:?} cost_slow {}", c, cost_slow(&su));
        let o = Opts::new(v as u32); println!("  produced by the enumeration: {}", Enum::new(&g, &dt, &o, a, v).member(&su));
        let (co, bs, d3) = c.unwrap(); let tab = build_tab(&mut bf, &[], su.st, a as usize, v as usize, 0);
        for md in [Mode::Def, Mode::Drop, Mode::Strong] { let mut ts = TS::new(&g, &tab, &su, v - co, bs, d3, md, false); let pr = ts.precheck(); let e = ts.exists();
            println!("  step 2: precheck {} exists {} T = {:?}", pr, e, ts.found.first().map(|t| t.iter().map(|&(sl, s)| format!("{}{}@{}", ["P", "N", "B", "R", "Q", "K"][slot_type(sl as usize)], sqname(WSTART[slot_unit(sl as usize)] as usize), sqname(s as usize))).collect::<Vec<_>>())); }
    }
}
fn cmd_known() {
    let g = Geo::new(); let dt = DistTab::new(3); let zob = Zob::new(); let mut tt = TT::new(22); let mut bf = Bufs::new();
    for (i, gm) in KNOWN.iter().enumerate() {
        let (p, _, mv) = play(&g, gm);
        let mut ms = vec![]; p.legal(&g, &mut ms);
        let su = setup_of(&p);
        println!("game {}: {} plies, legal replies {}, in check {}; {}", i + 1, mv.len(), ms.len(), p.in_check(&g, 1), setup_name(&su));
        let (a, v) = (10, 9);
        let c = n1_check(&g, &dt, &su, a, v);
        println!("  N1 test: {:?}  cost_slow {}", c, cost_slow(&su));
        if let Some((co, bs, d3)) = c {
            let cu: Vec<usize> = (0..16).filter(|&u| su.sq[u] == 64).collect();
            let tab = build_tab(&mut bf, &cu, su.st, (a as usize) - cu.len(), v as usize, 0);
            for (nm, md) in [("definition", Mode::Def), ("dropping", Mode::Drop), ("strong", Mode::Strong)] {
                let mut ts = TS::new(&g, &tab, &su, v - co, bs, d3, md, false);
                let pre = ts.precheck(); let e = ts.exists();
                println!("  step 2 ({}): precheck {} exists {} nodes {} T = {:?}", nm, pre, e, ts.nodes, ts.found.first().map(|t| t.iter().map(|&(sl, s)| format!("{}{}@{}", ["P", "N", "B", "R", "Q", "K"][slot_type(sl as usize)], sqname(WSTART[slot_unit(sl as usize)] as usize), sqname(s as usize))).collect::<Vec<_>>()));
            }
            let t0 = Instant::now();
            let r = solve(&g, &dt, &zob, &mut tt, &mut bf, &su, a, v, 77 + i as u64, 2_000_000_000, 200_000);
            println!("  step 3: White sets {} nodes {} time {:.2}s found {}", r.nsets, r.nodes, t0.elapsed().as_secs_f64(), match &r.found { Some((m, f)) => format!("{} plies: {}", m.len(), show_game(m, *f)), None => "NOTHING".into() });
            let r = solve(&g, &dt, &zob, &mut tt, &mut bf, &su, 9, 9, 177 + i as u64, 2_000_000_000, 200_000);
            println!("  same setup with A=9 V=9: White sets {} nodes {} found {}", r.nsets, r.nodes, r.found.is_some());
        }
    }
}
/// every setup of the enumeration is tested again from scratch, and all are checked to be different
fn cmd_verify(args: &[String]) {
    let a: i32 = args[0].parse().unwrap(); let v: i32 = args[1].parse().unwrap(); let threads = arg(args, "-t", 1usize);
    let g = Geo::new(); let dt = DistTab::new(threads); let o = Opts::new(v as u32); let cs = csets(a); let t0 = Instant::now();
    let next = AtomicUsize::new(0); let all = Mutex::new(std::collections::HashSet::<Setup>::new()); let bad = AtomicUsize::new(0); let cnt = AtomicUsize::new(0); let slow = AtomicUsize::new(0);
    std::thread::scope(|sc| { for _ in 0..threads { sc.spawn(|| loop {
        let i = next.fetch_add(1, Ordering::Relaxed); if i >= cs.len() { break; }
        let mut l = vec![];
        for st in 0..3 { let mut en = Enum::new(&g, &dt, &o, a, v); en.run(cs[i], st, &mut |su: &Setup, co: i32, bs: u64, d3: i32| {
            l.push(*su);
            if n1_check(&g, &dt, su, a, v) != Some((co, bs, d3)) { bad.fetch_add(1, Ordering::Relaxed); }
            if l.len() % 50 == 0 { slow.fetch_add(1, Ordering::Relaxed); if cost_slow(su) as i32 != co { bad.fetch_add(1, Ordering::Relaxed); } }
        }); }
        cnt.fetch_add(l.len(), Ordering::Relaxed);
        let mut h = all.lock().unwrap(); for s in l { h.insert(s); }
    }); } });
    println!("verify A={} V={}: {} setups, {} different, {} with a wrong value ({} costs compared with the slow version), {:.1}s", a, v, cnt.load(Ordering::Relaxed), all.lock().unwrap().len(), bad.load(Ordering::Relaxed), slow.load(Ordering::Relaxed), t0.elapsed().as_secs_f64());
}
/// the three versions of the count N2 for the setups in a file (all satisfy the definition version)
fn cmd_n2(args: &[String]) {
    let a: i32 = args[0].parse().unwrap(); let v: i32 = args[1].parse().unwrap(); let threads = arg(args, "-t", 1usize);
    let g = Geo::new(); let dt = DistTab::new(threads);
    let txt = std::fs::read_to_string(&args[2]).unwrap(); let mut l: Vec<&str> = txt.lines().collect(); l.sort(); l.dedup();
    let next = AtomicUsize::new(0); let tot = Mutex::new([0u64; 5]);
    std::thread::scope(|sc| { for _ in 0..threads { sc.spawn(|| { let mut bf = Bufs::new(); let mut last: Option<(Vec<usize>, u8, Tab)> = None; loop {
        let i = next.fetch_add(1, Ordering::Relaxed); if i >= l.len() { break; }
        let su = dec(l[i]); let mut t = [0u64; 5]; t[0] = 1;
        if let Some((co, bs, d3)) = n1_check(&g, &dt, &su, a, v) {
            t[1] = 1;
            let cu: Vec<usize> = (0..16).filter(|&u| su.sq[u] == 64).collect();
            if !matches!(&last, Some((c, s, _)) if *c == cu && *s == su.st) { let tb = build_tab(&mut bf, &cu, su.st, (a as usize) - cu.len(), v as usize, 0); last = Some((cu.clone(), su.st, tb)); }
            let tab = &last.as_ref().unwrap().2;
            for (j, md) in [Mode::Def, Mode::Drop, Mode::Strong].iter().enumerate() { let mut ts = TS::new(&g, tab, &su, v - co, bs, d3, *md, false); if ts.precheck() && ts.exists() { t[2 + j] = 1; } }
        }
        let mut x = tot.lock().unwrap(); for j in 0..5 { x[j] += t[j]; }
    } }); } });
    let t = tot.lock().unwrap();
    println!("file {}: {} different setups, {} satisfy N1({},{}); N2 by the definition {}, with dropping of partial sets {}, with the sharper (order independent) form {}", args[2], t[0], t[1], a, v, t[2], t[3], t[4]);
}
/// print the White sets of one setup in the three versions
fn cmd_show(args: &[String]) {
    let a: i32 = args[0].parse().unwrap(); let v: i32 = args[1].parse().unwrap(); let su = dec(&args[2]);
    let g = Geo::new(); let dt = DistTab::new(1); let mut bf = Bufs::new();
    println!("{}", setup_name(&su));
    let r = n1_check(&g, &dt, &su, a, v); println!("n1 {:?}", r);
    if let Some((co, bs, d3)) = r {
        let cu: Vec<usize> = (0..16).filter(|&u| su.sq[u] == 64).collect();
        let tab = build_tab(&mut bf, &cu, su.st, (a as usize) - cu.len(), v as usize, 0);
        println!("q {} sigma {} D3 {} blockers {:?}", a as usize - cu.len(), v - co, d3, Bits(bs).map(|s| sqname(s)).collect::<Vec<_>>());
        for md in [Mode::Def, Mode::Drop, Mode::Strong] { let mut ts = TS::new(&g, &tab, &su, v - co, bs, d3, md, false); let e = ts.precheck() && ts.exists();
            println!("exists {} {:?}", e, ts.found.first().map(|t| t.iter().map(|&(sl, s)| format!("{}{}@{} g={:?}", ["P", "N", "B", "R", "Q", "K"][slot_type(sl as usize)], sqname(WSTART[slot_unit(sl as usize)] as usize), sqname(s as usize), &unpack(tab.gv[sl as usize][s as usize])[..=(a as usize - cu.len())])).collect::<Vec<_>>())); }
    }
}
fn cmd_game(args: &[String]) {
    let a: i32 = args[0].parse().unwrap(); let v: i32 = args[1].parse().unwrap(); let file = &args[2];
    let tmode = arg(args, "-mode", 0u8);
    let threads = arg(args, "-t", 3usize); let limit = arg(args, "-l", 200_000_000u64); let ttb = arg(args, "-tt", 21usize); let from = arg(args, "-from", 0usize); let cnt = arg(args, "-n", usize::MAX); let seed = arg(args, "-s", 1u64);
    let g = Geo::new(); let dt = DistTab::new(threads); let zob = Zob::new(); let t0 = Instant::now();
    let txt = std::fs::read_to_string(file).unwrap(); let mut l: Vec<&str> = txt.lines().collect();
    l.sort(); l.dedup();
    let mut r = Rng(seed); for i in (1..l.len()).rev() { let j = r.below(i + 1); l.swap(i, j); }
    let ck: String = arg(args, "-k", String::new()); let mut t00 = [0u64; 8];
    let mut have = std::collections::HashSet::new();
    if !ck.is_empty() { if let Ok(t) = std::fs::read_to_string(&ck) { for x in t.lines() { let v: Vec<&str> = x.splitn(6, ' ').collect(); if v.len() == 6 && have.insert(v[5].to_string()) { let y: Vec<u64> = v[..5].iter().map(|z| z.parse().unwrap()).collect(); t00[0] += 1; if y[0] > 0 { t00[1] += 1; } if y[1] > 0 { t00[2] += 1; } t00[3] += y[1]; t00[4] += y[2]; t00[5] += y[3]; t00[6] += y[4]; } } } println!("resuming: {} setups already done", have.len()); }
    let ckf = Mutex::new(if ck.is_empty() { None } else { Some(std::fs::OpenOptions::new().create(true).append(true).open(&ck).unwrap()) });
    let ntot = l.len();
    let l: Vec<&str> = l.into_iter().skip(from).take(cnt).filter(|x| !have.contains(*x)).collect();
    let next = AtomicUsize::new(0); let tot = Mutex::new(t00); let last = Mutex::new(Instant::now());
    std::thread::scope(|sc| { for _ in 0..threads { sc.spawn(|| {
        let mut bf = Bufs::new(); let mut tt = TT::new(ttb);
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed); if i >= l.len() { break; }
            let su = dec(l[i]);
            let t1 = Instant::now();
            let r = solve_mode(&g, &dt, &zob, &mut tt, &mut bf, &su, a, v, i as u64 + 1, limit, 200_000, tmode);
            let el = t1.elapsed().as_secs_f64();
            if let Some(f) = ckf.lock().unwrap().as_mut() { f.write_all(format!("{} {} {} {} {} {}\n", r.nsets, r.nodes, r.found.is_some() as u8, r.aborted as u8, r.overflow as u8, l[i]).as_bytes()).unwrap(); }
            let mut t = tot.lock().unwrap();
            t[0] += 1; if r.nsets > 0 { t[1] += 1; } if r.nodes > 0 { t[2] += 1; } t[3] += r.nodes; if r.found.is_some() { t[4] += 1; } if r.aborted { t[5] += 1; } if r.overflow { t[6] += 1; }
            if let Some((m, f)) = &r.found { println!("STALEMATE {} plies: {}   setup {}", m.len(), show_game(m, *f), enc(&su)); }
            if r.aborted { println!("UNRESOLVED nodes {} sets {} : {}", r.nodes, r.nsets, l[i]); }
            if el > 20.0 { println!("slow {:.1}s nodes {} sets {} need {} : {}", el, r.nodes, r.nsets, r.need, l[i]); }
            let mut la = last.lock().unwrap();
            if la.elapsed().as_secs() >= 30 { *la = Instant::now(); println!("[{:.0}s] {}/{} with sets {} searched {} nodes {} found {} unresolved {} overflow {}", t0.elapsed().as_secs_f64(), t[0], ntot, t[1], t[2], t[3], t[4], t[5], t[6]); }
            std::io::stdout().flush().unwrap();
        }
    }); } });
    let t = tot.lock().unwrap();
    println!("DONE games A={} V={} setups {} with White sets (sharper test) {} game search entered {} nodes {} stalemates {} unresolved {} overflow {} time {:.1}s", a, v, t[0], t[1], t[2], t[3], t[4], t[5], t[6], t0.elapsed().as_secs_f64());
}
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args[0].as_str() {
        "perft" => cmd_perft(),
        "enum" => cmd_enum(&args[1..]),
        "verify" => cmd_verify(&args[1..]),
        "n2" => cmd_n2(&args[1..]),
        "legal" => { let g = Geo::new(); let (p, _, mv) = play(&g, &args[1]); println!("legal, {} plies, {}", mv.len(), setup_name(&setup_of(&p))); }
        "show" => cmd_show(&args[1..]),
        "known" => cmd_known(),
        "nocap" => cmd_nocap(),
        "tgames" => tests::test_games(args[1].parse().unwrap(), args[2].parse().unwrap(), args[3].parse().unwrap()),
        "twalk" => tests::test_walk(args[1].parse().unwrap(), args[2].parse().unwrap(), args[3].parse().unwrap(), &args[4], args[5].parse().unwrap()),
        "sample" => tests::sample(args[1].parse().unwrap(), args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        "ttarget" => tests::test_target(args[1].parse().unwrap(), args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        "tts" => tests::test_tsearch(args[1].parse().unwrap(), args[2].parse().unwrap()),
        "tvec" => tests::test_vectors(args[1].parse().unwrap(), args[2].parse().unwrap()),
        "tenum" => tests::test_enum(args[1].parse().unwrap(), args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        "tlong" => tests::test_longer(args[1].parse().unwrap(), args[2].parse().unwrap(), args[3].parse().unwrap(), args[4].parse().unwrap()),
        "game" => cmd_game(&args[1..]),
        _ => println!("?"),
    }
}
