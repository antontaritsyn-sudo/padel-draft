use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::fmt;

pub type PlayerId = u32;

pub const PLAYERS: usize = 8;
const COURTS: usize = 2;

const SALT_DRAW: u32 = 1;
const SALT_CAPTAIN: u32 = 10; // + номер корта
const SALT_ORDER: u32 = 20;
const SALT_RANK: u32 = 30;
const SALT_SUM: u32 = 40;

// ---------- Ошибки ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Error {
    InvalidSettings(String),
    InvalidPlayers(String),
    WrongPhase,
    NotCurrentRound,
    BadCourt,
    BadScore { expected_sum: u32 },
    DraftStarted,
    NotYourTurn,
    NotAllowedPick,
    Corrupt(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidSettings(s) => write!(f, "Неверные настройки: {s}"),
            Error::InvalidPlayers(s) => write!(f, "Неверный список игроков: {s}"),
            Error::WrongPhase => write!(f, "Сейчас это действие недоступно"),
            Error::NotCurrentRound => write!(f, "Счёт можно менять только в текущем раунде"),
            Error::BadCourt => write!(f, "Нет такого корта"),
            Error::BadScore { expected_sum } => {
                write!(f, "Сумма очков должна быть {expected_sum}")
            }
            Error::DraftStarted => write!(f, "Выбор напарников уже начался, счёт раунда закрыт (отмените выбор)"),
            Error::NotYourTurn => write!(f, "Сейчас выбирает другой игрок"),
            Error::NotAllowedPick => write!(f, "Этого игрока выбрать нельзя"),
            Error::Corrupt(s) => write!(f, "Данные повреждены: {s}"),
        }
    }
}

impl std::error::Error for Error {}

// ---------- Настройки и модели ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftMode {
    /// Выбирающий может взять любого из свободных игроков.
    Any,
    /// Победители выбирают напарника только из проигравших.
    LosersOnly,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Матч идёт до N очков, сумма очков двух сторон равна N (N нечётное, ничьих нет).
    pub points_to_win: u32,
    pub rounds: u32,
    pub draft_mode: DraftMode,
    /// Зерно жеребьёвки. Держать меньше 2^32, чтобы число безопасно жило в JS.
    pub seed: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { points_to_win: 21, rounds: 7, draft_mode: DraftMode::Any, seed: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Match {
    pub court: u8,
    pub a: [PlayerId; 2],
    pub b: [PlayerId; 2],
    /// Очки сторон (a, b).
    pub score: Option<[u32; 2]>,
}

impl Match {
    pub fn winner(&self) -> Option<[PlayerId; 2]> {
        self.score.map(|[x, y]| if x > y { self.a } else { self.b })
    }
    pub fn loser(&self) -> Option<[PlayerId; 2]> {
        self.score.map(|[x, y]| if x > y { self.b } else { self.a })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Round {
    pub number: u32,
    pub matches: Vec<Match>,
}

impl Round {
    fn complete(&self) -> bool {
        self.matches.iter().all(|m| m.score.is_some())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub round: u32,
    pub chooser: PlayerId,
    pub chosen: PlayerId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Score { round: u32, court: u8, a: u32, b: u32 },
    Pick { round: u32, chooser: PlayerId, chosen: PlayerId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Draft {
    round: u32,
    /// Выбирающие в порядке очереди.
    order: Vec<PlayerId>,
    /// Выбирающие, которым некого выбирать (уходят в автоподбор).
    skipped: Vec<PlayerId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum Phase {
    /// Идёт раунд, ждём счёт на кортах.
    Playing { round: u32, missing_courts: Vec<u8> },
    /// Раунд сыгран, выбирают напарников.
    Drafting { round: u32, captains: Vec<PlayerId>, chooser: PlayerId, candidates: Vec<PlayerId> },
    Finished,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Standing {
    pub player: PlayerId,
    pub name: String,
    pub points: u32,
    pub diff: i32,
    pub wins: u32,
    pub played: u32,
    /// Место; при полном равенстве очков и разницы места общие (1, 2, 2, 4).
    pub place: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentData {
    pub settings: Settings,
    pub players: Vec<Player>,
    pub events: Vec<Event>,
}

// ---------- Турнир ----------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tournament {
    settings: Settings,
    players: Vec<Player>,
    events: Vec<Event>,
    rounds: Vec<Round>,
    picks: Vec<Pick>,
    draft: Option<Draft>,
}

struct Stats {
    points: [u32; PLAYERS],
    diff: [i32; PLAYERS],
    wins: [u32; PLAYERS],
    played: [u32; PLAYERS],
}

impl Tournament {
    pub fn new(settings: Settings, names: Vec<String>) -> Result<Self, Error> {
        if settings.points_to_win < 3 || settings.points_to_win > 99 || settings.points_to_win % 2 == 0 {
            return Err(Error::InvalidSettings("число очков в матче — нечётное от 3 до 99".into()));
        }
        if settings.rounds == 0 || settings.rounds > 20 {
            return Err(Error::InvalidSettings("раундов от 1 до 20".into()));
        }
        if names.len() != PLAYERS {
            return Err(Error::InvalidPlayers(format!("нужно ровно {PLAYERS} игроков")));
        }
        let mut seen: Vec<String> = Vec::new();
        let mut players = Vec::new();
        for (i, raw) in names.iter().enumerate() {
            let name = raw.trim().to_string();
            if name.is_empty() {
                return Err(Error::InvalidPlayers("имя не может быть пустым".into()));
            }
            let key = name.to_lowercase();
            if seen.contains(&key) {
                return Err(Error::InvalidPlayers(format!("имя «{name}» повторяется")));
            }
            seen.push(key);
            players.push(Player { id: i as PlayerId, name });
        }

        // Раунд 1 — случайная жеребьёвка.
        let perm = Rng::new(settings.seed, 0, SALT_DRAW).permutation(PLAYERS);
        let p = |i: usize| perm[i] as PlayerId;
        let matches = vec![
            Match { court: 1, a: [p(0), p(1)], b: [p(2), p(3)], score: None },
            Match { court: 2, a: [p(4), p(5)], b: [p(6), p(7)], score: None },
        ];
        Ok(Tournament {
            settings,
            players,
            events: Vec::new(),
            rounds: vec![Round { number: 1, matches }],
            picks: Vec::new(),
            draft: None,
        })
    }

    pub fn from_data(data: TournamentData) -> Result<Self, Error> {
        let names = data.players.iter().map(|p| p.name.clone()).collect();
        let mut t = Tournament::new(data.settings, names)?;
        for (i, p) in data.players.iter().enumerate() {
            if p.id != i as PlayerId {
                return Err(Error::Corrupt("идентификаторы игроков должны идти по порядку 0..7".into()));
            }
        }
        for e in data.events {
            t.apply(e).map_err(|err| Error::Corrupt(err.to_string()))?;
        }
        Ok(t)
    }

    pub fn data(&self) -> TournamentData {
        TournamentData { settings: self.settings.clone(), players: self.players.clone(), events: self.events.clone() }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.data()).expect("сериализация данных турнира")
    }

    pub fn from_json(json: &str) -> Result<Self, Error> {
        let data: TournamentData = serde_json::from_str(json).map_err(|e| Error::Corrupt(e.to_string()))?;
        Tournament::from_data(data)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }
    pub fn players(&self) -> &[Player] {
        &self.players
    }
    pub fn rounds(&self) -> &[Round] {
        &self.rounds
    }
    pub fn picks(&self) -> &[Pick] {
        &self.picks
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    pub fn name(&self, id: PlayerId) -> &str {
        &self.players[id as usize].name
    }

    fn finished(&self) -> bool {
        self.rounds.len() as u32 == self.settings.rounds && self.rounds.last().map_or(false, Round::complete)
    }

    pub fn phase(&self) -> Phase {
        if self.finished() {
            return Phase::Finished;
        }
        if let Some(d) = &self.draft {
            if let Some(chooser) = self.next_chooser(d) {
                return Phase::Drafting {
                    round: d.round,
                    captains: d.order.clone(),
                    chooser,
                    candidates: self.candidates_for(d, chooser),
                };
            }
        }
        let round = self.rounds.last().expect("есть хотя бы один раунд");
        Phase::Playing {
            round: round.number,
            missing_courts: round.matches.iter().filter(|m| m.score.is_none()).map(|m| m.court).collect(),
        }
    }

    // ----- действия -----

    /// Ввести или исправить счёт матча текущего раунда: a — очки стороны a, b — стороны b.
    pub fn set_score(&mut self, round: u32, court: u8, a: u32, b: u32) -> Result<(), Error> {
        self.apply(Event::Score { round, court, a, b })
    }

    /// Выбор напарника выбирающим, чья очередь.
    pub fn pick(&mut self, chooser: PlayerId, chosen: PlayerId) -> Result<(), Error> {
        let round = self.draft.as_ref().ok_or(Error::WrongPhase)?.round;
        self.apply(Event::Pick { round, chooser, chosen })
    }

    /// Отменить последнее действие (счёт или выбор). false, если отменять нечего.
    pub fn undo(&mut self) -> bool {
        if self.events.is_empty() {
            return false;
        }
        let mut data = self.data();
        data.events.pop();
        *self = Tournament::from_data(data).expect("события без последнего всегда валидны");
        true
    }

    fn apply(&mut self, event: Event) -> Result<(), Error> {
        match event {
            Event::Score { round, court, a, b } => {
                if round != self.rounds.len() as u32 {
                    return Err(Error::NotCurrentRound);
                }
                if self.picks.iter().any(|p| p.round == round) {
                    return Err(Error::DraftStarted);
                }
                if a + b != self.settings.points_to_win {
                    return Err(Error::BadScore { expected_sum: self.settings.points_to_win });
                }
                let r = self.rounds.last_mut().expect("раунд");
                let m = r.matches.iter_mut().find(|m| m.court == court).ok_or(Error::BadCourt)?;
                m.score = Some([a, b]);
                let complete = r.complete();
                self.draft = None;
                if complete {
                    self.start_draft();
                }
            }
            Event::Pick { round, chooser, chosen } => {
                let d = self.draft.clone().ok_or(Error::WrongPhase)?;
                if round != d.round {
                    return Err(Error::WrongPhase);
                }
                if self.next_chooser(&d) != Some(chooser) {
                    return Err(Error::NotYourTurn);
                }
                if !self.candidates_for(&d, chooser).contains(&chosen) {
                    return Err(Error::NotAllowedPick);
                }
                self.picks.push(Pick { round, chooser, chosen });
                self.advance();
            }
        }
        self.events.push(event);
        Ok(())
    }

    // ----- драфт -----

    fn start_draft(&mut self) {
        let round = self.rounds.len() as u32;
        if round == self.settings.rounds {
            self.draft = None;
            return;
        }
        let order = self.captains();
        self.draft = Some(Draft { round, order, skipped: Vec::new() });
        self.advance();
    }

    fn done(&self, d: &Draft, c: PlayerId) -> bool {
        d.skipped.contains(&c) || self.picks.iter().any(|p| p.round == d.round && p.chooser == c)
    }

    fn next_chooser(&self, d: &Draft) -> Option<PlayerId> {
        d.order.iter().copied().find(|&c| !self.done(d, c))
    }

    /// Пропускает выбирающих без кандидатов; когда все отработали — собирает следующий раунд.
    fn advance(&mut self) {
        loop {
            let Some(d) = self.draft.clone() else { return };
            match self.next_chooser(&d) {
                None => {
                    self.build_next_round(&d);
                    self.draft = None;
                    return;
                }
                Some(c) => {
                    if self.candidates_for(&d, c).is_empty() {
                        self.draft.as_mut().expect("драфт").skipped.push(c);
                    } else {
                        return;
                    }
                }
            }
        }
    }

    fn stats(&self) -> Stats {
        let mut s = Stats { points: [0; PLAYERS], diff: [0; PLAYERS], wins: [0; PLAYERS], played: [0; PLAYERS] };
        for r in &self.rounds {
            for m in &r.matches {
                let Some([x, y]) = m.score else { continue };
                for &p in &m.a {
                    s.points[p as usize] += x;
                    s.diff[p as usize] += x as i32 - y as i32;
                    s.played[p as usize] += 1;
                    if x > y {
                        s.wins[p as usize] += 1;
                    }
                }
                for &p in &m.b {
                    s.points[p as usize] += y;
                    s.diff[p as usize] += y as i32 - x as i32;
                    s.played[p as usize] += 1;
                    if y > x {
                        s.wins[p as usize] += 1;
                    }
                }
            }
        }
        s
    }

    /// Выбирающие: из победившей пары корта — тот, у кого меньше очков (равенство — жребий).
    /// Порядок: у кого очков больше, выбирает первым (равенство — жребий).
    fn captains(&self) -> Vec<PlayerId> {
        let stats = self.stats();
        let round = self.rounds.last().expect("раунд");
        let seed = self.settings.seed;
        let mut caps: Vec<PlayerId> = Vec::new();
        for m in &round.matches {
            let w = m.winner().expect("раунд сыгран");
            let (x, y) = (w[0], w[1]);
            let (px, py) = (stats.points[x as usize], stats.points[y as usize]);
            let c = if px < py {
                x
            } else if py < px {
                y
            } else if Rng::new(seed, round.number, SALT_CAPTAIN + m.court as u32).next_u64() % 2 == 0 {
                x
            } else {
                y
            };
            caps.push(c);
        }
        let mut rng = Rng::new(seed, round.number, SALT_ORDER);
        let keys: Vec<u64> = caps.iter().map(|_| rng.next_u64()).collect();
        let mut idx: Vec<usize> = (0..caps.len()).collect();
        idx.sort_by_key(|&i| (Reverse(stats.points[caps[i] as usize]), keys[i]));
        idx.into_iter().map(|i| caps[i]).collect()
    }

    fn candidates_for(&self, d: &Draft, chooser: PlayerId) -> Vec<PlayerId> {
        let taken_this_round: Vec<PlayerId> =
            self.picks.iter().filter(|p| p.round == d.round).map(|p| p.chosen).collect();
        let chosen_before: Vec<PlayerId> =
            self.picks.iter().filter(|p| p.chooser == chooser).map(|p| p.chosen).collect();
        // Направленный лимит: выбрать того же человека второй раз нельзя,
        // а то, что он когда-то выбирал вас, ничего не запрещает.
        let base: Vec<PlayerId> = (0..PLAYERS as PlayerId)
            .filter(|p| !d.order.contains(p) && !taken_this_round.contains(p) && !chosen_before.contains(p))
            .collect();
        if self.settings.draft_mode == DraftMode::LosersOnly {
            let round = self.rounds.last().expect("раунд");
            let losers: Vec<PlayerId> =
                round.matches.iter().filter_map(Match::loser).flatten().collect();
            let only: Vec<PlayerId> = base.iter().copied().filter(|p| losers.contains(p)).collect();
            if !only.is_empty() {
                return only;
            }
            // Проигравшие кончились по лимиту — разрешаем остальных свободных.
        }
        base
    }

    fn build_next_round(&mut self, d: &Draft) {
        let stats = self.stats();
        let seed = self.settings.seed;
        let number = d.round + 1;

        let mut pairs: Vec<[PlayerId; 2]> = Vec::new();
        let mut used: Vec<PlayerId> = Vec::new();
        for p in self.picks.iter().filter(|p| p.round == d.round) {
            pairs.push([p.chooser, p.chosen]);
            used.push(p.chooser);
            used.push(p.chosen);
        }

        // Остальные — по рейтингу: 1-й с последним, 2-й с предпоследним (для четырёх: 1+4, 2+3).
        let tie = Rng::new(seed, number, SALT_RANK).permutation(PLAYERS);
        let mut rest: Vec<PlayerId> = (0..PLAYERS as PlayerId).filter(|p| !used.contains(p)).collect();
        rest.sort_by_key(|&p| (Reverse(stats.points[p as usize]), tie[p as usize]));
        let n = rest.len();
        for i in 0..n / 2 {
            pairs.push([rest[i], rest[n - 1 - i]]);
        }

        // Корты: две пары с наибольшей суммой очков — корт 1, остальные — корт 2.
        let mut rng = Rng::new(seed, number, SALT_SUM);
        let keys: Vec<u64> = pairs.iter().map(|_| rng.next_u64()).collect();
        let mut idx: Vec<usize> = (0..pairs.len()).collect();
        let sum = |p: [PlayerId; 2]| stats.points[p[0] as usize] + stats.points[p[1] as usize];
        idx.sort_by_key(|&i| (Reverse(sum(pairs[i])), keys[i]));
        let sorted: Vec<[PlayerId; 2]> = idx.into_iter().map(|i| pairs[i]).collect();

        let mut matches = Vec::new();
        for c in 0..COURTS {
            matches.push(Match { court: c as u8 + 1, a: sorted[2 * c], b: sorted[2 * c + 1], score: None });
        }
        self.rounds.push(Round { number, matches });
    }

    // ----- таблица -----

    pub fn standings(&self) -> Vec<Standing> {
        let s = self.stats();
        let mut rows: Vec<Standing> = self
            .players
            .iter()
            .map(|p| {
                let i = p.id as usize;
                Standing {
                    player: p.id,
                    name: p.name.clone(),
                    points: s.points[i],
                    diff: s.diff[i],
                    wins: s.wins[i],
                    played: s.played[i],
                    place: 0,
                }
            })
            .collect();
        rows.sort_by_key(|r| (Reverse(r.points), Reverse(r.diff), r.player));
        for i in 0..rows.len() {
            rows[i].place = if i > 0 && rows[i].points == rows[i - 1].points && rows[i].diff == rows[i - 1].diff {
                rows[i - 1].place
            } else {
                i as u32 + 1
            };
        }
        rows
    }

    /// Таблица текстом для мессенджера.
    pub fn standings_text(&self) -> String {
        let mut out = String::from("Итоговая таблица\n");
        for r in self.standings() {
            out.push_str(&format!("{}. {} — {}\n", r.place, r.name, r.points));
        }
        out
    }
}

/// Медальный ярус для каждой строки таблицы: 1 — золото, 2 — серебро, 3 — бронза, 0 — без медали.
/// Ярусы идут по различным местам: если серебро разделили двое, бронза всё равно достаётся следующим.
pub fn medal_tiers(rows: &[Standing]) -> Vec<u8> {
    let mut places: Vec<u32> = rows.iter().map(|r| r.place).collect();
    places.dedup();
    rows.iter()
        .map(|r| match places.iter().position(|&p| p == r.place) {
            Some(i) if i < 3 => i as u8 + 1,
            _ => 0,
        })
        .collect()
}
