//! Прогоняет детерминированные турниры и печатает JSON и таблицу.
//! Используется для сравнения native и WASM: вывод должен совпасть байт в байт.
use padel_core::*;

fn main() {
    let names: Vec<String> = ["Аня", "Боря", "Вика", "Гоша", "Даша", "Ена", "Жора", "Зоя"].iter().map(|s| s.to_string()).collect();
    for seed in 0..200u32 {
        for mode in [DraftMode::Any, DraftMode::LosersOnly] {
            let mut t = Tournament::new(Settings { seed, draft_mode: mode, ..Settings::default() }, names.clone()).unwrap();
            let mut k = seed as u64 + 1;
            let mut next = move || {
                k = k.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                k >> 33
            };
            loop {
                match t.phase() {
                    Phase::Finished => break,
                    Phase::Playing { round, missing_courts } => {
                        for c in missing_courts {
                            let a = (next() % 22) as u32;
                            let a = if a == 21 - a { a + 1 } else { a };
                            t.set_score(round, c, a, 21 - a).unwrap();
                        }
                    }
                    Phase::Drafting { chooser, candidates, .. } => {
                        let i = (next() % candidates.len() as u64) as usize;
                        t.pick(chooser, candidates[i]).unwrap();
                    }
                }
            }
            println!("{}", t.to_json());
            print!("{}", t.standings_text());
        }
    }
}
