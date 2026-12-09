//! A/B-симуляция вариантов правил: режим выбора, число раундов, длина матча, стратегия выбора.
//! Игроки имеют скрытую силу; исход матча зависит от разницы средней силы пар.
//! cargo run --release -p padel-core --example ab
use padel_core::*;

struct R(u64);
impl R {
    fn u(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn gauss(&mut self) -> f64 {
        (self.u() + self.u() + self.u() + self.u() - 2.0) * 1.732
    }
}

fn ranks(v: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..v.len()).collect();
    idx.sort_by(|&a, &b| v[a].partial_cmp(&v[b]).unwrap());
    let mut r = vec![0.0; v.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && v[idx[j + 1]] == v[idx[i]] {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for k in i..=j {
            r[idx[k]] = avg;
        }
        i = j + 1;
    }
    r
}

fn spearman(a: &[f64], b: &[f64]) -> f64 {
    let (ra, rb) = (ranks(a), ranks(b));
    let n = ra.len() as f64;
    let (ma, mb) = (ra.iter().sum::<f64>() / n, rb.iter().sum::<f64>() / n);
    let (mut c, mut va, mut vb) = (0.0, 0.0, 0.0);
    for i in 0..ra.len() {
        c += (ra[i] - ma) * (rb[i] - mb);
        va += (ra[i] - ma).powi(2);
        vb += (rb[i] - mb).powi(2);
    }
    c / (va.sqrt() * vb.sqrt())
}

#[derive(Default)]
struct Acc {
    corr: f64,
    top1: f64,
    best_in_top3: f64,
    cv: f64,
    variety: f64,
    fallback: f64,
    skipped: f64,
    picks: f64,
    games: f64,
}

fn run(points: u32, rounds: u32, mode: DraftMode, best: bool, n: u32) -> Acc {
    let names: Vec<String> = (0..8).map(|i| format!("P{i}")).collect();
    let mut acc = Acc::default();
    for k in 0..n {
        let mut r = R(0x9E3779B97F4A7C15 ^ (k as u64 + 1).wrapping_mul(0xD1B54A32D192ED03));
        let skill: Vec<f64> = (0..8).map(|_| 1000.0 + 150.0 * r.gauss()).collect();
        let mut t = Tournament::new(Settings { points_to_win: points, rounds, draft_mode: mode, seed: k }, names.clone()).unwrap();
        loop {
            match t.phase() {
                Phase::Finished => break,
                Phase::Playing { round, missing_courts } => {
                    let rd = t.rounds()[(round - 1) as usize].clone();
                    for c in missing_courts {
                        let m = rd.matches.iter().find(|m| m.court == c).unwrap();
                        let sa = (skill[m.a[0] as usize] + skill[m.a[1] as usize]) / 2.0;
                        let sb = (skill[m.b[0] as usize] + skill[m.b[1] as usize]) / 2.0;
                        let p = 1.0 / (1.0 + 10f64.powf((sb - sa) / 400.0));
                        let q = 0.5 + (p - 0.5) * 0.5;
                        let a = (0..points).filter(|_| r.u() < q).count() as u32;
                        let a = if a == points - a { a + 1 } else { a };
                        t.set_score(round, c, a, points - a).unwrap();
                    }
                }
                Phase::Drafting { chooser, candidates, .. } => {
                    let pick = if best {
                        *candidates.iter().max_by(|&&x, &&y| skill[x as usize].partial_cmp(&skill[y as usize]).unwrap()).unwrap()
                    } else {
                        candidates[(r.u() * candidates.len() as f64) as usize % candidates.len()]
                    };
                    t.pick(chooser, pick).unwrap();
                }
            }
        }
        let st = t.standings();
        let mut pts = vec![0.0; 8];
        for s in &st {
            pts[s.player as usize] = s.points as f64;
        }
        acc.corr += spearman(&skill, &pts);
        let top = (0..8).max_by(|&a, &b| skill[a].partial_cmp(&skill[b]).unwrap()).unwrap();
        let place = st.iter().find(|s| s.player as usize == top).unwrap().place;
        acc.top1 += (place == 1) as u32 as f64;
        acc.best_in_top3 += (place <= 3) as u32 as f64;
        let mean = pts.iter().sum::<f64>() / 8.0;
        acc.cv += (pts.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 8.0).sqrt() / mean;
        // разнообразие партнёров: уникальных напарников на игрока / раундов
        let mut partners = vec![std::collections::HashSet::new(); 8];
        for rd in t.rounds() {
            for m in &rd.matches {
                for pair in [m.a, m.b] {
                    partners[pair[0] as usize].insert(pair[1]);
                    partners[pair[1] as usize].insert(pair[0]);
                }
            }
        }
        acc.variety += partners.iter().map(|s| s.len() as f64).sum::<f64>() / 8.0 / rounds as f64;
        // выбор не из проигравших (в режиме «из проигравших») и пропуски выбирающих
        for pick in t.picks() {
            acc.picks += 1.0;
            let rd = &t.rounds()[(pick.round - 1) as usize];
            let losers: Vec<u32> = rd.matches.iter().filter_map(|m| m.loser()).flatten().collect();
            if mode == DraftMode::LosersOnly && !losers.contains(&pick.chosen) {
                acc.fallback += 1.0;
            }
        }
        for rno in 1..rounds {
            acc.games += 1.0;
            if t.picks().iter().filter(|p| p.round == rno).count() != 2 {
                acc.skipped += 1.0;
            }
        }
    }
    let f = n as f64;
    Acc {
        corr: acc.corr / f,
        top1: acc.top1 / f,
        best_in_top3: acc.best_in_top3 / f,
        cv: acc.cv / f,
        variety: acc.variety / f,
        fallback: if acc.picks > 0.0 { acc.fallback / acc.picks } else { 0.0 },
        skipped: if acc.games > 0.0 { acc.skipped / acc.games } else { 0.0 },
        ..Default::default()
    }
}

fn main() {
    let n = 3000;
    println!("{n} турниров на вариант. corr — корреляция силы и итогового места (1 = всегда по силе), top1 — сильнейший занял 1 место, top3 — вошёл в тройку,");
    println!("cv — разброс очков (разница между игроками), var — доля уникальных партнёров, fb — выбор не из проигравших (режим «из проигравших»), skip — выбирающий не смог выбрать.\n");
    println!("{:<6} {:<4} {:<9} {:<8} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6}", "очков", "тур", "режим", "выбор", "corr", "top1", "top3", "cv", "var", "fb", "skip");
    for points in [15u32, 21, 25] {
        for rounds in [5u32, 6, 7] {
            for mode in [DraftMode::Any, DraftMode::LosersOnly] {
                for best in [true, false] {
                    let a = run(points, rounds, mode, best, n);
                    println!(
                        "{:<6} {:<4} {:<9} {:<8} {:>6.3} {:>6.3} {:>6.3} {:>6.3} {:>6.3} {:>6.3} {:>6.3}",
                        points, rounds, if mode == DraftMode::Any { "любой" } else { "проигр." },
                        if best { "сильных" } else { "случайно" },
                        a.corr, a.top1, a.best_in_top3, a.cv, a.variety, a.fallback, a.skipped
                    );
                }
            }
        }
    }
}
