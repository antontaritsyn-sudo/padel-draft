use padel_core::*;

fn names() -> Vec<String> {
    ["Аня", "Боря", "Вика", "Гоша", "Даша", "Ена", "Жора", "Зоя"].iter().map(|s| s.to_string()).collect()
}

/// Простой детерминированный «случайный» источник для сценариев.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
}

/// Проигрывает весь турнир; кандидат выбирается по индексу из генератора.
fn play(seed: u32, mode: DraftMode, script: u64) -> Tournament {
    let settings = Settings { seed, draft_mode: mode, ..Settings::default() };
    let n = settings.points_to_win;
    let mut t = Tournament::new(settings, names()).unwrap();
    let mut rng = Lcg(script);
    loop {
        match t.phase() {
            Phase::Finished => return t,
            Phase::Playing { round, missing_courts } => {
                for court in missing_courts {
                    let a = (rng.next() % (n as u64 + 1)) as u32;
                    let a = if a == n - a { a + 1 } else { a };
                    t.set_score(round, court, a, n - a).unwrap();
                }
            }
            Phase::Drafting { chooser, candidates, .. } => {
                let c = candidates[(rng.next() % candidates.len() as u64) as usize];
                t.pick(chooser, c).unwrap();
            }
        }
    }
}

fn points_after(t: &Tournament, rounds: usize) -> [u32; 8] {
    let mut p = [0u32; 8];
    for r in &t.rounds()[..rounds] {
        for m in &r.matches {
            let [x, y] = m.score.unwrap();
            for &i in &m.a {
                p[i as usize] += x;
            }
            for &i in &m.b {
                p[i as usize] += y;
            }
        }
    }
    p
}

#[test]
fn every_round_uses_all_eight_players_once() {
    for seed in 0..50 {
        let t = play(seed, DraftMode::Any, seed as u64 * 7 + 1);
        assert_eq!(t.rounds().len(), 7);
        for r in t.rounds() {
            let mut ids: Vec<_> = r.matches.iter().flat_map(|m| m.a.iter().chain(m.b.iter())).copied().collect();
            ids.sort();
            assert_eq!(ids, (0..8).collect::<Vec<_>>(), "seed {seed} round {}", r.number);
        }
    }
}

#[test]
fn draft_rules_hold_in_all_rounds() {
    for seed in 0..100 {
        let t = play(seed, DraftMode::Any, seed as u64 * 13 + 5);
        let mut seen: Vec<(u32, u32)> = Vec::new();
        for pick in t.picks() {
            // направленный лимит: один выбор человека одним игроком за турнир
            assert!(!seen.contains(&(pick.chooser, pick.chosen)), "повторный выбор, seed {seed}");
            seen.push((pick.chooser, pick.chosen));

            let r = (pick.round - 1) as usize;
            let round = &t.rounds()[r];
            let pts = points_after(&t, pick.round as usize);
            // выбирающий — из победившей пары, с меньшим числом очков (или равным)
            let winners: Vec<_> = round.matches.iter().filter_map(|m| m.winner()).collect();
            let pair = winners.iter().find(|w| w.contains(&pick.chooser)).expect("выбирающий из победителей");
            let other = if pair[0] == pick.chooser { pair[1] } else { pair[0] };
            assert!(pts[pick.chooser as usize] <= pts[other as usize]);
            // выбранный — не выбирающий в этом раунде
            let choosers: Vec<_> = t.picks().iter().filter(|p| p.round == pick.round).map(|p| p.chooser).collect();
            assert!(!choosers.contains(&pick.chosen));
            // в следующем раунде они партнёры
            let next = &t.rounds()[r + 1];
            let partners = next.matches.iter().any(|m| {
                let has = |s: &[u32; 2]| s.contains(&pick.chooser) && s.contains(&pick.chosen);
                has(&m.a) || has(&m.b)
            });
            assert!(partners, "выбранные не в одной паре, seed {seed}");
        }
    }
}

#[test]
fn auto_pairs_and_courts_follow_rating_and_sums() {
    for seed in 0..100 {
        let t = play(seed, DraftMode::Any, seed as u64 * 3 + 11);
        for r in 1..t.rounds().len() {
            let prev = r; // очки после раунда r (индексация раундов с 1)
            let pts = points_after(&t, prev);
            let picks: Vec<_> = t.picks().iter().filter(|p| p.round == prev as u32).collect();
            if picks.len() != 2 {
                continue; // пропуск выбирающего — редкий случай, проверяется отдельно
            }
            let used: Vec<u32> = picks.iter().flat_map(|p| [p.chooser, p.chosen]).collect();
            let mut rest: Vec<u32> = (0..8).filter(|p| !used.contains(p)).collect();
            rest.sort_by_key(|&p| std::cmp::Reverse(pts[p as usize]));
            let mut expected = vec![
                (pts[rest[0] as usize], pts[rest[3] as usize]),
                (pts[rest[1] as usize], pts[rest[2] as usize]),
            ];
            expected.sort();

            let next = &t.rounds()[r];
            let all_pairs: Vec<[u32; 2]> = next.matches.iter().flat_map(|m| [m.a, m.b]).collect();
            let mut actual: Vec<(u32, u32)> = all_pairs
                .iter()
                .filter(|p| !used.contains(&p[0]) && !used.contains(&p[1]))
                .map(|p| {
                    let (x, y) = (pts[p[0] as usize], pts[p[1] as usize]);
                    (x.max(y), x.min(y))
                })
                .collect();
            // приводим автопары к виду (больше, меньше) для сравнения
            let mut exp2: Vec<(u32, u32)> = expected.iter().map(|&(x, y)| (x.max(y), x.min(y))).collect();
            exp2.sort();
            actual.sort();
            assert_eq!(actual, exp2, "авто-пары 1+4 / 2+3, seed {seed}, раунд {r}");

            // корт 1 — две пары с большими суммами
            let sum = |p: &[u32; 2]| pts[p[0] as usize] + pts[p[1] as usize];
            let c1 = [sum(&next.matches[0].a), sum(&next.matches[0].b)];
            let c2 = [sum(&next.matches[1].a), sum(&next.matches[1].b)];
            assert!(c1.iter().min() >= c2.iter().max(), "корт 1 сильнее корта 2, seed {seed}, раунд {r}");
        }
    }
}

#[test]
fn reverse_pick_is_allowed() {
    // Если Аня выбирала Борю, Боря потом может выбрать Аню.
    let mut found = false;
    for seed in 0..400 {
        let t = play(seed, DraftMode::Any, seed as u64 * 17 + 3);
        let picks = t.picks();
        for (i, a) in picks.iter().enumerate() {
            if picks[i + 1..].iter().any(|b| b.chooser == a.chosen && b.chosen == a.chooser) {
                found = true;
            }
        }
        if found {
            break;
        }
    }
    assert!(found, "обратный выбор должен встречаться");
}

#[test]
fn losers_only_mode_picks_losers() {
    for seed in 0..60 {
        let t = play(seed, DraftMode::LosersOnly, seed as u64 * 5 + 9);
        let mut fallback = 0;
        for pick in t.picks() {
            let round = &t.rounds()[(pick.round - 1) as usize];
            let losers: Vec<u32> = round.matches.iter().filter_map(|m| m.loser()).flatten().collect();
            if !losers.contains(&pick.chosen) {
                fallback += 1;
            }
        }
        // Проигравших хватает: на каждого выбирающего 4 проигравших, а выборов за турнир не больше 6 на человека.
        assert!(fallback <= 2, "слишком много выборов не из проигравших, seed {seed}");
    }
}

#[test]
fn points_and_diff_balance() {
    for seed in 0..30 {
        let t = play(seed, DraftMode::Any, seed as u64 + 77);
        let st = t.standings();
        // Каждый матч даёт игрокам в сумме 2*N очков, 7 раундов * 2 матча.
        let total: u32 = st.iter().map(|s| s.points).sum();
        assert_eq!(total, 2 * 21 * 2 * 7);
        let diff: i32 = st.iter().map(|s| s.diff).sum();
        assert_eq!(diff, 0);
        assert!(st.iter().all(|s| s.played == 7));
        assert_eq!(st[0].place, 1);
    }
}

#[test]
fn same_input_same_schedule() {
    let a = play(42, DraftMode::Any, 99);
    let b = play(42, DraftMode::Any, 99);
    assert_eq!(a, b);
    assert_eq!(a.to_json(), b.to_json());
}

#[test]
fn json_roundtrip_restores_state_even_midgame() {
    let mut t = Tournament::new(Settings { seed: 5, ..Settings::default() }, names()).unwrap();
    // Проигрываем часть турнира и сохраняем посреди драфта.
    for court in [1u8, 2] {
        t.set_score(1, court, 15, 6).unwrap();
    }
    assert!(matches!(t.phase(), Phase::Drafting { .. }));
    let json = t.to_json();
    let loaded = Tournament::from_json(&json).unwrap();
    assert_eq!(t, loaded);
    assert_eq!(t.phase(), loaded.phase());
}

#[test]
fn undo_restores_previous_states() {
    let mut t = Tournament::new(Settings { seed: 9, ..Settings::default() }, names()).unwrap();
    let mut snapshots = vec![t.clone()];
    t.set_score(1, 1, 12, 9).unwrap();
    snapshots.push(t.clone());
    t.set_score(1, 2, 11, 10).unwrap();
    snapshots.push(t.clone());
    if let Phase::Drafting { chooser, candidates, .. } = t.phase() {
        t.pick(chooser, candidates[0]).unwrap();
        snapshots.push(t.clone());
    }
    while let Some(prev) = snapshots.pop() {
        assert_eq!(t, prev);
        if snapshots.is_empty() {
            break;
        }
        assert!(t.undo());
    }
    assert!(!t.undo());
}

#[test]
fn score_validation_and_edit() {
    let mut t = Tournament::new(Settings::default(), names()).unwrap();
    assert_eq!(t.set_score(1, 1, 10, 10), Err(Error::BadScore { expected_sum: 21 }));
    assert_eq!(t.set_score(1, 3, 10, 11), Err(Error::BadCourt));
    assert_eq!(t.set_score(2, 1, 10, 11), Err(Error::NotCurrentRound));
    t.set_score(1, 1, 10, 11).unwrap();
    t.set_score(1, 1, 12, 9).unwrap(); // правка счёта
    t.set_score(1, 2, 15, 6).unwrap();
    // выбор начался -> счёт раунда закрыт
    let Phase::Drafting { chooser, candidates, .. } = t.phase() else { panic!() };
    t.pick(chooser, candidates[0]).unwrap();
    assert_eq!(t.set_score(1, 1, 8, 13), Err(Error::DraftStarted));
}

#[test]
fn pick_validation() {
    let mut t = Tournament::new(Settings::default(), names()).unwrap();
    t.set_score(1, 1, 12, 9).unwrap();
    t.set_score(1, 2, 15, 6).unwrap();
    let Phase::Drafting { captains, chooser, candidates, .. } = t.phase() else { panic!() };
    let other = captains.iter().copied().find(|&c| c != chooser).unwrap();
    assert_eq!(t.pick(other, candidates[0]), Err(Error::NotYourTurn));
    assert_eq!(t.pick(chooser, other), Err(Error::NotAllowedPick)); // выбирающего выбрать нельзя
    assert_eq!(t.pick(chooser, chooser), Err(Error::NotAllowedPick));
}

#[test]
fn tournament_finishes_after_last_round_without_draft() {
    let t = play(1, DraftMode::Any, 4);
    assert_eq!(t.phase(), Phase::Finished);
    assert_eq!(t.picks().iter().map(|p| p.round).max(), Some(6));
    assert!(t.standings_text().starts_with("Итоговая таблица"));
}

#[test]
fn settings_and_players_validation() {
    let mut n = names();
    n[1] = "аня".into();
    assert!(matches!(Tournament::new(Settings::default(), n), Err(Error::InvalidPlayers(_))));
    assert!(matches!(Tournament::new(Settings::default(), names()[..7].to_vec()), Err(Error::InvalidPlayers(_))));
    let even = Settings { points_to_win: 24, ..Settings::default() };
    assert!(matches!(Tournament::new(even, names()), Err(Error::InvalidSettings(_))));
}

/// Все комбинации настроек: длина матча, число раундов (включая больше 7), режим выбора, много зёрен.
#[test]
fn all_configurations_play_to_the_end() {
    let mut combos = 0;
    for points in [3u32, 11, 15, 21, 25, 31] {
        for rounds in 1..=12u32 {
            for mode in [DraftMode::Any, DraftMode::LosersOnly] {
                for seed in 0..25u32 {
                    let settings = Settings { points_to_win: points, rounds, draft_mode: mode, seed };
                    let mut t = Tournament::new(settings, names()).unwrap();
                    let mut rng = Lcg(seed as u64 * 31 + rounds as u64);
                    let mut guard = 0;
                    loop {
                        guard += 1;
                        assert!(guard < 500, "турнир не завершается: {points}/{rounds}/{mode:?}/{seed}");
                        match t.phase() {
                            Phase::Finished => break,
                            Phase::Playing { round, missing_courts } => {
                                for c in missing_courts {
                                    let a = (rng.next() % (points as u64 + 1)) as u32;
                                    let a = if a == points - a { a + 1 } else { a };
                                    t.set_score(round, c, a, points - a).unwrap();
                                }
                            }
                            Phase::Drafting { chooser, candidates, .. } => {
                                assert!(!candidates.is_empty());
                                t.pick(chooser, candidates[(rng.next() % candidates.len() as u64) as usize]).unwrap();
                            }
                        }
                    }
                    assert_eq!(t.rounds().len() as u32, rounds);
                    // каждый раунд — все 8 игроков ровно по разу
                    for r in t.rounds() {
                        let mut ids: Vec<_> = r.matches.iter().flat_map(|m| m.a.iter().chain(m.b.iter())).copied().collect();
                        ids.sort();
                        assert_eq!(ids, (0..8).collect::<Vec<_>>());
                    }
                    // сумма очков и разниц
                    let st = t.standings();
                    assert_eq!(st.iter().map(|s| s.points).sum::<u32>(), 4 * points * rounds);
                    assert_eq!(st.iter().map(|s| s.diff).sum::<i32>(), 0);
                    // сохранение и загрузка дают то же состояние
                    assert_eq!(Tournament::from_json(&t.to_json()).unwrap(), t);
                    // лимит: пара «выбирающий → выбранный» не повторяется
                    let mut seen = std::collections::HashSet::new();
                    for p in t.picks() {
                        assert!(seen.insert((p.chooser, p.chosen)));
                    }
                    combos += 1;
                }
            }
        }
    }
    assert_eq!(combos, 6 * 12 * 2 * 25);
}

fn row(place: u32) -> Standing {
    Standing { player: 0, name: String::new(), points: 0, diff: 0, wins: 0, played: 0, place }
}

#[test]
fn medal_tiers_always_give_gold_silver_bronze() {
    let tiers = |places: &[u32]| medal_tiers(&places.iter().map(|&p| row(p)).collect::<Vec<_>>());
    // обычный случай
    assert_eq!(tiers(&[1, 2, 3, 4, 5, 6, 7, 8]), vec![1, 2, 3, 0, 0, 0, 0, 0]);
    // серебро разделили двое: бронза всё равно у следующего места
    assert_eq!(tiers(&[1, 2, 2, 4, 5, 6, 7, 8]), vec![1, 2, 2, 3, 0, 0, 0, 0]);
    // два победителя: серебро и бронза следующим местам
    assert_eq!(tiers(&[1, 1, 3, 4, 5, 6, 7, 8]), vec![1, 1, 2, 3, 0, 0, 0, 0]);
    // бронзу разделили двое
    assert_eq!(tiers(&[1, 2, 3, 3, 5, 6, 7, 8]), vec![1, 2, 3, 3, 0, 0, 0, 0]);
    // все равны
    assert_eq!(tiers(&[1; 8]), vec![1; 8]);
}
