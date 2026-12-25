// The same as games_c.cpp with the parts of the independent Rust program (its move generator, its lower bounds, its White sets): every game that ends in stalemate with a given final setup, one line per game.
//   ./games_r setups.txt out_prefix threads
// Positions are remembered by their full description, not by a hash key, so a mix-up is impossible.
#![allow(dead_code)]
#[path = "../rust/base.rs"] mod base; #[path = "../rust/rules.rs"] mod rules; #[path = "../rust/tsearch.rs"] mod tsearch; #[path = "../rust/game.rs"] mod game;
use base::*; use rules::*; use tsearch::*; use game::*;
use std::collections::HashMap; use std::io::Write; use std::sync::atomic::{AtomicUsize, Ordering}; use std::sync::Mutex;
type Key = ([[u8; 16]; 2], [[u8; 16]; 2], [u8; 5]);
struct L<'a> { g: &'a Geo, goal: &'a Goal, memo: HashMap<Key, u64>, line: Vec<Mv>, out: Vec<u8>, written: u64 }
impl<'a> L<'a> {
    fn key(&self, p: &Pos, w: i32) -> Key {
        let mut ep = 64; if p.ep < 64 { let c = p.stm as usize; let src = if c == 0 { self.g.bp[p.ep as usize] } else { self.g.wp[p.ep as usize] }; for u in 8..16 { let s = p.sq[c][u]; if s < 64 && p.ty[c][u] == 0 && src >> s & 1 == 1 { ep = p.ep; } } }
        let mut ty = p.ty; for c in 0..2 { for u in 0..16 { if p.sq[c][u] == 64 { ty[c][u] = 9; } } }
        (p.sq, ty, [p.castle, ep, p.stm, p.bcast, w as u8])
    }
    fn there(&self, p: &Pos) -> bool { let su = &self.goal.su; p.bcast == su.st && (0..16).all(|u| p.sq[1][u] == su.sq[u] && (su.sq[u] == 64 || p.ty[1][u] == su.ty[u])) }
    fn ncap(&self, p: &Pos) -> i32 { (0..16).filter(|&u| self.goal.cm >> u & 1 == 1 && p.sq[1][u] < 64).count() as i32 }
    fn wmoves(&self, p: &Pos, wl: i32) -> Vec<Mv> { let q = wl - self.ncap(p); let mut ms = vec![]; if q < 0 { return ms; } p.legal(self.g, &mut ms); ms.retain(|m| if m.cap == 255 { q >= 1 } else { self.goal.cm >> m.cap & 1 == 1 }); ms }
    /// White to move, wl White moves and wl - 1 Black moves left
    fn white(&mut self, p: &Pos, wl: i32, act: &[u32]) -> u64 {
        if wl <= 0 { return 0; } let k = self.key(p, wl); if let Some(&x) = self.memo.get(&k) { return x; }
        let mut n = 0; if let Some(nd) = black_need(p, &self.goal.su, wl - 1) { let mut a2 = vec![]; for m in self.wmoves(p, wl) { let np = p.make(&m); feasible_sets(&np, self.goal, wl - 1, wl - 1, &nd, act, &mut a2); if a2.is_empty() { continue; } let a = a2.clone(); n += self.black(&np, wl - 1, &a); } }
        self.memo.insert(k, n); n
    }
    /// Black to move, wl moves left for each side
    fn black(&mut self, p: &Pos, wl: i32, act: &[u32]) -> u64 {
        let k = self.key(p, wl); if let Some(&x) = self.memo.get(&k) { return x; }
        let mut ms = vec![]; p.legal(self.g, &mut ms); let mut n = 0;
        if ms.is_empty() { if self.there(p) && !p.in_check(self.g, 1) { n = 1; } }
        else if wl > 0 { let mut a2 = vec![]; for m in &ms { let np = p.make(m); let nd = match black_need(&np, &self.goal.su, wl - 1) { Some(x) => x, None => continue };
            let src: Vec<u32> = act.iter().cloned().filter(|&t| m.cap == 255 || !self.goal.ts[t as usize].iter().any(|&ix| self.goal.tri[ix as usize].0 == m.cap)).collect();
            feasible_sets(&np, self.goal, wl, wl - 1, &nd, &src, &mut a2); if a2.is_empty() { continue; } let a = a2.clone(); n += self.white(&np, wl, &a); } }
        self.memo.insert(k, n); n
    }
    fn has(&self, p: &Pos, w: i32) -> bool { self.memo.get(&self.key(p, w)).map_or(false, |&x| x > 0) }
    fn write(&mut self, p: &Pos, wl: i32) {
        let mut ms = vec![]; if p.stm == 0 { ms = self.wmoves(p, wl); } else { p.legal(self.g, &mut ms); if ms.is_empty() { let s: Vec<String> = self.line.iter().map(|m| mvname(m)).collect(); writeln!(self.out, "{}", s.join(" ")).unwrap(); self.written += 1; return; } }
        for m in &ms { let np = p.make(m); let w = if p.stm == 0 { wl - 1 } else { wl }; if self.has(&np, w) { self.line.push(*m); self.write(&np, w); self.line.pop(); } }
    }
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let threads: usize = a[3].parse().unwrap(); let txt = std::fs::read_to_string(&a[1]).unwrap(); let l: Vec<&str> = txt.lines().collect();
    let g = Geo::new(); let dt = DistTab::new(threads); let next = AtomicUsize::new(0); let pr = Mutex::new(());
    std::thread::scope(|sc| { for _ in 0..threads { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(sc, || { let mut bf = Bufs::new(); loop {
        let i = next.fetch_add(1, Ordering::Relaxed); if i >= l.len() { break; } let su = dec(l[i]); let (aa, v) = (10i32, 9i32);
        let (_, bs, d3) = match n1_check(&g, &dt, &su, aa, v) { Some(x) => x, None => { println!("REFUSED {}", l[i]); continue; } };
        let start = Pos::start(0); let nd = black_need(&Pos::start(1), &su, v).expect("need"); let cu: Vec<usize> = (0..16).filter(|&u| su.sq[u] == 64).collect(); let q = aa - cu.len() as i32; let sigma = v - nd.need;
        let tab = build_tab(&mut bf, &cu, su.st, q as usize, sigma as usize, nd.perm); let mut ts = TS::new(&g, &tab, &su, sigma, bs, d3, Mode::Strong, true); ts.maxfound = 1 << 30; let pre = ts.precheck(); ts.exists();
        let sets = minimal(std::mem::take(&mut ts.found)); let goal = Goal::new(&su, &sets); let mut x = L { g: &g, goal: &goal, memo: HashMap::new(), line: vec![], out: vec![], written: 0 };
        let nd2 = black_need(&start, &su, 9).expect("need"); let all: Vec<u32> = (0..goal.ts.len() as u32).collect(); let mut act = vec![]; feasible_sets(&start, &goal, 10, 9, &nd2, &all, &mut act);
        let n = if act.is_empty() { 0 } else { x.white(&start, 10, &act) }; if n > 0 { x.write(&start, 10); } std::fs::write(format!("{}{}.txt", a[2], i + 1), &x.out).unwrap();
        let _p = pr.lock().unwrap(); println!("{} | {} | {} White sets (first test {}) | {} games counted, {} written | {} positions", i + 1, l[i], goal.ts.len(), pre, n, x.written, x.memo.len());
    } }).unwrap(); } });
}
