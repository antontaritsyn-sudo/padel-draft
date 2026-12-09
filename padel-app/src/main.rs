use dioxus::prelude::*;
use padel_core::*;

const CSS: Asset = asset!("/assets/main.css");
const KEY: &str = "padel.tournament.v1";

// ---------- хранение ----------

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

fn load() -> Option<Tournament> {
    let raw = storage()?.get_item(KEY).ok()??;
    Tournament::from_json(&raw).ok()
}

fn persist(t: &Option<Tournament>) -> bool {
    let Some(st) = storage() else { return false };
    match t {
        Some(t) => st.set_item(KEY, &t.to_json()).is_ok(),
        None => st.remove_item(KEY).is_ok(),
    }
}

// ---------- общий контекст ----------

#[derive(Clone, Copy)]
struct Ctx {
    state: Signal<Option<Tournament>>,
    notice: Signal<Option<String>>,
    /// Окно с итогами уже закрыто пользователем.
    seen: Signal<bool>,
    /// Показано окно «Начать новый турнир?».
    confirm_new: Signal<bool>,
}

impl Ctx {
    /// Выполнить действие над турниром, сохранить результат и показать ошибку, если она есть.
    fn act(mut self, f: impl FnOnce(&mut Tournament) -> Result<(), Error>) {
        let mut result = Ok(());
        self.state.with_mut(|o| {
            if let Some(t) = o {
                result = f(t);
            }
        });
        match result {
            Err(e) => self.notice.set(Some(e.to_string())),
            Ok(()) => {
                let saved = persist(&self.state.read());
                if saved {
                    self.notice.set(None);
                } else {
                    self.notice.set(Some(
                        "Не удалось сохранить данные в браузере. Сразу сделайте копию на вкладке «Копия».".into(),
                    ));
                }
            }
        }
    }

    fn set_notice(mut self, msg: impl Into<String>) {
        self.notice.set(Some(msg.into()));
    }
}

/// Копирует текст в буфер обмена и сообщает результат.
fn copy_text(ctx: Ctx, text: String, ok_msg: &'static str) {
    let js = format!(
        "try {{ await navigator.clipboard.writeText({}); dioxus.send(true); }} catch (e) {{ dioxus.send(false); }}",
        serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".into())
    );
    spawn(async move {
        let mut ev = document::eval(&js);
        match ev.recv::<bool>().await {
            Ok(true) => ctx.set_notice(ok_msg),
            _ => ctx.set_notice("Не удалось скопировать. Выделите текст и скопируйте вручную."),
        }
    });
}

fn download_text(ctx: Ctx, filename: &str, text: String) {
    let js = format!(
        "try {{ const b = new Blob([{}], {{type: 'application/json'}}); const a = document.createElement('a'); a.href = URL.createObjectURL(b); a.download = {}; document.body.appendChild(a); a.click(); a.remove(); dioxus.send(true); }} catch (e) {{ dioxus.send(false); }}",
        serde_json::to_string(&text).unwrap_or_else(|_| "\"\"".into()),
        serde_json::to_string(filename).unwrap_or_else(|_| "\"backup.json\"".into()),
    );
    spawn(async move {
        let mut ev = document::eval(&js);
        match ev.recv::<bool>().await {
            Ok(true) => ctx.set_notice("Файл копии сохранён."),
            _ => ctx.set_notice("Не удалось скачать файл. Используйте «Скопировать копию»."),
        }
    });
}

// ---------- мелкие компоненты ----------

/// Круглый аватар игрока: цвет закреплён за номером игрока и одинаков на всех экранах.
#[component]
fn Avatar(id: PlayerId, name: String, #[props(default)] small: bool) -> Element {
    let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    rsx! {
        span {
            class: if small { "avatar sm" } else { "avatar" },
            style: "--c: var(--p{id})",
            aria_hidden: "true",
            "{initial}"
        }
    }
}

#[component]
fn Icon(kind: &'static str) -> Element {
    rsx! {
        svg {
            class: "ico",
            view_box: "0 0 24 24",
            width: "24",
            height: "24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            match kind {
                // ракетка для падела: цельная голова с отверстиями, короткая ручка, рядом мяч
                "play" => rsx! {
                    g { transform: "rotate(32 12 12)",
                        path { d: "M12 2.5c3.9 0 6.2 2.9 6.2 6.2 0 3.2-1.9 5-3.7 6.1H9.5c-1.8-1.1-3.7-2.9-3.7-6.1 0-3.3 2.3-6.2 6.2-6.2Z" }
                        path { d: "M12 14.8v6.2", stroke_width: "3" }
                        circle { cx: "9.8", cy: "7", r: "0.8", fill: "currentColor", stroke: "none" }
                        circle { cx: "12", cy: "7", r: "0.8", fill: "currentColor", stroke: "none" }
                        circle { cx: "14.2", cy: "7", r: "0.8", fill: "currentColor", stroke: "none" }
                        circle { cx: "9.8", cy: "9.6", r: "0.8", fill: "currentColor", stroke: "none" }
                        circle { cx: "12", cy: "9.6", r: "0.8", fill: "currentColor", stroke: "none" }
                        circle { cx: "14.2", cy: "9.6", r: "0.8", fill: "currentColor", stroke: "none" }
                        circle { cx: "11", cy: "12.2", r: "0.8", fill: "currentColor", stroke: "none" }
                        circle { cx: "13", cy: "12.2", r: "0.8", fill: "currentColor", stroke: "none" }
                    }
                    circle { cx: "4.6", cy: "18.4", r: "2.5", fill: "currentColor", stroke: "none" }
                },
                "plus" => rsx! { path { d: "M12 5v14M5 12h14" } },
                "table" => rsx! { path { d: "M7 4h10v4a5 5 0 0 1-10 0V4Zm0 2H4v1a3 3 0 0 0 3 3m10-4h3v1a3 3 0 0 1-3 3M12 13v4m-4 3h8m-6-3h4" } },
                _ => rsx! { path { d: "M12 3 5 6v5c0 4.4 2.9 8.3 7 10 4.1-1.7 7-5.6 7-10V6l-7-3Zm-3 9 2.2 2.2L15 10.5" } },
            }
        }
    }
}

/// Итоги: победитель и 2–3 места (при равенстве мест показываем всех).
fn podium(rows: &[Standing]) -> Element {
    let winners: Vec<&Standing> = rows.iter().filter(|r| r.place == 1).collect();
    let others: Vec<&Standing> = rows.iter().filter(|r| r.place == 2 || r.place == 3).collect();
    let title = if winners.len() > 1 { "Победители" } else { "Победитель" };
    rsx! {
        div { class: "pod-head",
            Icon { kind: "table" }
            span { "{title}" }
        }
        for w in winners {
            div { class: "pod-win", key: "{w.player}",
                Avatar { id: w.player, name: w.name.clone() }
                div {
                    div { class: "pod-name", "{w.name}" }
                    div { class: "pod-pts", "{w.points} очков ({fmt_diff(w.diff)})" }
                }
            }
        }
        for r in others {
            div { class: "pod-row", key: "{r.player}",
                span { class: "pod-place", "{r.place} место" }
                Avatar { id: r.player, name: r.name.clone(), small: true }
                span { "{r.name}" }
                span { class: "pod-sum", "{r.points} ({fmt_diff(r.diff)})" }
            }
        }
    }
}

/// Разница очков со знаком: +12, −5, 0.
fn fmt_diff(d: i32) -> String {
    match d {
        0 => "0".to_string(),
        d if d > 0 => format!("+{d}"),
        d => format!("−{}", -d),
    }
}

// ---------- приложение ----------

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Play,
    Table,
    Backup,
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let state = use_signal(load);
    let notice = use_signal(|| None::<String>);
    let seen = use_signal(|| false);
    let confirm_new = use_signal(|| false);
    let ctx = use_context_provider(|| Ctx { state, notice, seen, confirm_new });
    let mut tab = use_signal(|| Tab::Play);

    let tour = ctx.state.read().clone();
    let (cur, total, finished) = match &tour {
        None => (0, 0, false),
        Some(t) => match t.phase() {
            Phase::Playing { round, .. } | Phase::Drafting { round, .. } => (round, t.settings().rounds, false),
            Phase::Finished => (t.settings().rounds, t.settings().rounds, true),
        },
    };

    rsx! {
        document::Stylesheet { href: CSS }
        main { class: "app",
            header { class: "top",
                div { class: "brand",
                    span { class: "ball", aria_hidden: "true" }
                    h1 { "Sunday Padel" }
                    if tour.is_some() {
                        button {
                            class: "newbtn",
                            aria_label: "Начать новый турнир",
                            onclick: move |_| { let mut c = ctx.confirm_new; c.set(true) },
                            Icon { kind: "plus" }
                            span { class: "long", "Новый турнир" }
                            span { class: "short", "Новый" }
                        }
                    }
                }
                if tour.is_some() {
                    div { class: "rounds", role: "img", aria_label: "Раунд {cur} из {total}",
                        for r in 1..=total {
                            span {
                                key: "{r}",
                                class: if finished || r < cur { "rseg done" } else if r == cur { "rseg now" } else { "rseg" },
                            }
                        }
                    }
                    p { class: "sub",
                        if finished { "Турнир завершён" } else { "Раунд {cur} из {total}" }
                    }
                }
            }

            if tour.is_none() {
                Setup {}
            } else {
                match *tab.read() {
                    Tab::Play => rsx! { Play {} },
                    Tab::Table => rsx! { TableView {} },
                    Tab::Backup => rsx! { Backup {} },
                }
            }
        }

        if let Some(msg) = ctx.notice.read().clone() {
            div { class: "toast", role: "alert",
                span { "{msg}" }
                button { class: "toast-x", onclick: move |_| { let mut n = ctx.notice; n.set(None) }, "Закрыть" }
            }
        }

        if *ctx.confirm_new.read() {
            div { class: "overlay", role: "dialog", aria_modal: "true", aria_label: "Начать новый турнир",
                div { class: "sheet",
                    h2 { "Начать новый турнир?" }
                    p { class: "lead", "Текущий турнир удалится с этого устройства. Если он ещё нужен, сначала скопируйте его, потом его можно загрузить на вкладке «Копия»." }
                    if let Some(t) = tour.clone() {
                        button { class: "quiet", onclick: move |_| copy_text(ctx, t.to_json(), "Копия скопирована."), "Скопировать копию" }
                    }
                    button {
                        class: "danger",
                        onclick: move |_| {
                            let mut st = ctx.state;
                            st.set(None);
                            let mut sn = ctx.seen;
                            sn.set(false);
                            let mut c = ctx.confirm_new;
                            c.set(false);
                            let mut n = ctx.notice;
                            n.set(None);
                            persist(&None);
                        },
                        "Удалить и начать новый"
                    }
                    button { class: "quiet", onclick: move |_| { let mut c = ctx.confirm_new; c.set(false) }, "Отмена" }
                }
            }
        }

        if tour.is_some() {
            nav { class: "dock", aria_label: "Разделы",
                for (t , label , icon) in [(Tab::Play, "Игра", "play"), (Tab::Table, "Таблица", "table"), (Tab::Backup, "Копия", "save")] {
                    button {
                        key: "{label}",
                        class: if *tab.read() == t { "dock-b on" } else { "dock-b" },
                        aria_current: if *tab.read() == t { "page" } else { "false" },
                        onclick: move |_| tab.set(t),
                        span { class: "dock-i", Icon { kind: icon } }
                        span { class: "dock-l", "{label}" }
                    }
                }
            }
        }
    }
}

// ---------- создание турнира ----------

#[component]
fn Setup() -> Element {
    let mut ctx = use_context::<Ctx>();
    let mut names = use_signal(|| vec![String::new(); PLAYERS]);
    let mut points = use_signal(|| 21u32);
    let mut rounds = use_signal(|| 7u32);
    let mut mode = use_signal(|| DraftMode::Any);

    rsx! {
        section { class: "hero",
            div { class: "pitch mini", aria_hidden: "true",
                div { class: "netline" }
                span { class: "ball hero-ball" }
            }
            h2 { "Новый турнир" }
            p { class: "lead", "Восемь игроков, два корта. Напарников выбирают победители." }
        }

        section { class: "panel",
            h3 { "Игроки" }
            div { class: "players",
                for i in 0..PLAYERS {
                    label { class: "prow", key: "{i}",
                        span { class: "avatar", style: "--c: var(--p{i})", aria_hidden: "true",
                            if names.read()[i].trim().is_empty() { "{i + 1}" } else { "{names.read()[i].trim().chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()}" }
                        }
                        input {
                            class: "field",
                            placeholder: "Имя игрока",
                            autocomplete: "off",
                            enterkeyhint: "next",
                            aria_label: "Игрок {i + 1}",
                            value: "{names.read()[i]}",
                            oninput: move |e| names.write()[i] = e.value(),
                        }
                    }
                }
            }
        }

        section { class: "panel",
            h3 { "Правила" }
            div { class: "opt",
                span { class: "opt-label", "Играем до очков" }
                div { class: "seg",
                    for v in [15u32, 21, 25] {
                        button {
                            key: "{v}",
                            class: if *points.read() == v { "seg-b on" } else { "seg-b" },
                            onclick: move |_| points.set(v),
                            "{v}"
                        }
                    }
                }
            }
            div { class: "opt",
                span { class: "opt-label", "Раундов" }
                div { class: "seg",
                    for v in [5u32, 6, 7] {
                        button {
                            key: "{v}",
                            class: if *rounds.read() == v { "seg-b on" } else { "seg-b" },
                            onclick: move |_| rounds.set(v),
                            "{v}"
                        }
                    }
                }
            }
            div { class: "opt",
                span { class: "opt-label", "Кого можно выбрать в напарники" }
                div { class: "seg",
                    button {
                        class: if *mode.read() == DraftMode::Any { "seg-b on" } else { "seg-b" },
                        onclick: move |_| mode.set(DraftMode::Any),
                        "Любого"
                    }
                    button {
                        class: if *mode.read() == DraftMode::LosersOnly { "seg-b on" } else { "seg-b" },
                        onclick: move |_| mode.set(DraftMode::LosersOnly),
                        "Из проигравших"
                    }
                }
            }
        }

        button {
            class: "cta",
            onclick: move |_| {
                let seed = (js_sys::Math::random() * 4_294_967_295.0) as u32;
                let settings = Settings {
                    points_to_win: *points.read(),
                    rounds: *rounds.read(),
                    draft_mode: *mode.read(),
                    seed,
                };
                match Tournament::new(settings, names.read().clone()) {
                    Ok(t) => ctx.state.set(Some(t)),
                    Err(e) => {
                        ctx.set_notice(e.to_string());
                        return;
                    }
                }
                if persist(&ctx.state.read()) {
                    ctx.notice.set(None);
                } else {
                    ctx.set_notice("Не удалось сохранить данные в браузере. Делайте копии на вкладке «Копия».");
                }
            },
            "Начать турнир"
        }
        p { class: "foot", "Турнир сохраняется на этом устройстве автоматически." }
    }
}

// ---------- игра ----------

type Pair = [(PlayerId, String); 2];

fn pair_of(t: &Tournament, p: [PlayerId; 2]) -> Pair {
    [(p[0], t.name(p[0]).to_string()), (p[1], t.name(p[1]).to_string())]
}

#[component]
fn MatchCard(round: u32, court: u8, a: Pair, b: Pair, score: Option<[u32; 2]>, n: u32, locked: bool) -> Element {
    let ctx = use_context::<Ctx>();
    let mut av = use_signal(|| score.map(|s| s[0]).unwrap_or(n / 2));
    let cur = *av.read();
    let bv = n - cur;
    let saved = score == Some([cur, bv]);
    let label = if saved {
        "Счёт сохранён"
    } else if score.is_some() {
        "Обновить счёт"
    } else {
        "Сохранить счёт"
    };
    let (a_win, b_win) = match score {
        Some([x, y]) => (x > y, y > x),
        None => (false, false),
    };
    let a_label = format!("Добавить очко паре {} и {}", a[0].1, a[1].1);
    let b_label = format!("Добавить очко паре {} и {}", b[0].1, b[1].1);

    rsx! {
        section { class: "match",
            div { class: "match-head",
                h3 { "Корт {court}" }
                if saved {
                    span { class: "tag ok", "Сохранено" }
                } else if locked {
                    span { class: "tag", "Закрыт" }
                } else {
                    span { class: "tag warn", "Не сохранено" }
                }
            }

            div { class: "pitch",
                div { class: "netline", aria_hidden: "true" }
                button {
                    class: if a_win { "half win" } else { "half" },
                    disabled: locked || cur >= n,
                    aria_label: "{a_label}",
                    onclick: move |_| av += 1,
                    div { class: "duo",
                        for (id , name) in a.iter().cloned() {
                            div { class: "who-row", key: "{id}",
                                Avatar { id, name: name.clone(), small: true }
                                span { class: "who-name", "{name}" }
                            }
                        }
                    }
                    div { key: "a{cur}", class: "score", "{cur}" }
                }
                button {
                    class: if b_win { "half win" } else { "half" },
                    disabled: locked || cur == 0,
                    aria_label: "{b_label}",
                    onclick: move |_| av -= 1,
                    div { class: "duo",
                        for (id , name) in b.iter().cloned() {
                            div { class: "who-row", key: "{id}",
                                Avatar { id, name: name.clone(), small: true }
                                span { class: "who-name", "{name}" }
                            }
                        }
                    }
                    div { key: "b{bv}", class: "score", "{bv}" }
                }
            }

            if !locked {
                div { class: "slide",
                    span { class: "slide-n", "0" }
                    input {
                        r#type: "range",
                        min: "0",
                        max: "{n}",
                        value: "{cur}",
                        aria_label: "Очки левой пары",
                        oninput: move |e| {
                            if let Ok(v) = e.value().parse::<u32>() {
                                av.set(v.min(n));
                            }
                        },
                    }
                    span { class: "slide-n", "{n}" }
                }
                p { class: "tip", "Нажмите на половину корта, чтобы отдать очко этой паре, или двигайте ползунок." }
                button {
                    class: "cta",
                    disabled: saved,
                    onclick: move |_| {
                        let v = *av.read();
                        ctx.act(move |t| t.set_score(round, court, v, n - v));
                    },
                    "{label}"
                }
            }
        }
    }
}

#[component]
fn Play() -> Element {
    let ctx = use_context::<Ctx>();
    let Some(tour) = ctx.state.read().clone() else { return rsx! {} };
    let phase = tour.phase();
    let n = tour.settings().points_to_win;
    let round = tour.rounds().last().expect("раунд").clone();
    let drafted = tour.picks().iter().any(|p| p.round == round.number);
    let standings = tour.standings();
    let points_of = |id: PlayerId| standings.iter().find(|s| s.player == id).map(|s| s.points).unwrap_or(0);

    let cards: Vec<(u8, Pair, Pair, Option<[u32; 2]>)> = round
        .matches
        .iter()
        .map(|m| (m.court, pair_of(&tour, m.a), pair_of(&tour, m.b), m.score))
        .collect();

    rsx! {
        for (court , a , b , score) in cards {
            MatchCard { key: "{round.number}-{court}", round: round.number, court, a, b, score, n, locked: drafted }
        }

        match phase.clone() {
            Phase::Playing { missing_courts, .. } => rsx! {
                p { class: "status",
                    if missing_courts.len() == 2 { "Ждём счёт на обоих кортах." } else { "Ждём счёт на корте {missing_courts[0]}." }
                }
            },
            Phase::Drafting { captains, chooser, candidates, .. } => {
                let made: Vec<(PlayerId, PlayerId)> =
                    tour.picks().iter().filter(|p| p.round == round.number).map(|p| (p.chooser, p.chosen)).collect();
                let chooser_name = tour.name(chooser).to_string();
                rsx! {
                    section { class: "draft",
                        div { class: "draft-top",
                            Avatar { id: chooser, name: chooser_name.clone() }
                            div {
                                p { class: "draft-q", "Выбирает напарника" }
                                h2 { "{chooser_name}" }
                            }
                        }
                        ol { class: "queue", aria_label: "Очередь выбора",
                            for (i , c) in captains.iter().copied().enumerate() {
                                li { key: "{c}", class: if c == chooser { "q now" } else { "q" },
                                    span { class: "q-n", "{i + 1}" }
                                    Avatar { id: c, name: tour.name(c).to_string(), small: true }
                                    span { "{tour.name(c)}" }
                                    span { class: "q-pts", "{points_of(c)}" }
                                }
                            }
                        }
                        for (x , y) in made {
                            p { class: "made", key: "{x}",
                                Avatar { id: x, name: tour.name(x).to_string(), small: true }
                                span { "{tour.name(x)}" }
                                span { class: "arrow", "выбрал" }
                                Avatar { id: y, name: tour.name(y).to_string(), small: true }
                                span { "{tour.name(y)}" }
                            }
                        }
                        div { class: "tiles",
                            for c in candidates {
                                button {
                                    key: "{c}",
                                    class: "tile",
                                    onclick: move |_| ctx.act(move |t| t.pick(chooser, c)),
                                    Avatar { id: c, name: tour.name(c).to_string() }
                                    span { class: "tile-name", "{tour.name(c)}" }
                                    span { class: "tile-pts", "{points_of(c)} очков" }
                                }
                            }
                        }
                    }
                }
            }
            Phase::Finished => rsx! {
                section { class: "podium inline", { podium(&standings) } }
                button { class: "cta", onclick: move |_| { let mut c = ctx.confirm_new; c.set(true) }, "Начать новый турнир" }
                p { class: "status", "Полная таблица и копия данных на соседних вкладках." }
            },
        }

        if matches!(phase, Phase::Finished) && !*ctx.seen.read() {
            div { class: "overlay", role: "dialog", aria_modal: "true", aria_label: "Итоги турнира",
                div { class: "podium", { podium(&standings) }
                    button { class: "cta", onclick: move |_| { let mut sn = ctx.seen; sn.set(true) }, "Закрыть" }
                }
            }
        }

        button {
            class: "quiet",
            onclick: move |_| {
                let mut sn = ctx.seen;
                sn.set(false);
                ctx.act(|t| {
                    t.undo();
                    Ok(())
                })
            },
            "Отменить последнее действие"
        }
    }
}

// ---------- таблица ----------

#[component]
fn TableView() -> Element {
    let ctx = use_context::<Ctx>();
    let Some(tour) = ctx.state.read().clone() else { return rsx! {} };
    let rows = tour.standings();
    let text = tour.standings_text();
    let top = rows.first().map(|r| r.points).unwrap_or(1).max(1);

    rsx! {
        section { class: "panel flush",
            h2 { class: "pad", "Таблица" }
            ol { class: "board",
                for r in rows {
                    li { key: "{r.player}", class: if r.place == 1 { "row top1" } else { "row" },
                        span { class: "place", "{r.place}" }
                        Avatar { id: r.player, name: r.name.clone() }
                        div { class: "row-main",
                            div { class: "row-top",
                                span { class: "row-name", "{r.name}" }
                                span { class: "row-pts",
                                    "{r.points}"
                                    span { class: if r.diff > 0 { "diff up" } else if r.diff < 0 { "diff down" } else { "diff" }, " ({fmt_diff(r.diff)})" }
                                }
                            }
                            div { class: "bar", span { class: "bar-in", style: "width: {r.points * 100 / top}%" } }
                            span { class: "row-meta", "выиграно {r.wins} из {r.played} матчей" }
                        }
                    }
                }
            }
            div { class: "pad",
                button { class: "cta", onclick: move |_| copy_text(ctx, text.clone(), "Таблица скопирована."), "Скопировать таблицу" }
            }
        }
        for r in tour.rounds().iter().filter(|r| r.matches.iter().any(|m| m.score.is_some())) {
            section { class: "panel", key: "{r.number}",
                h3 { "Раунд {r.number}" }
                for m in r.matches.iter() {
                    if let Some([x , y]) = m.score {
                        div { class: "res", key: "{m.court}",
                            span { class: "res-c", "Корт {m.court}" }
                            span { class: if x > y { "res-t win" } else { "res-t" }, "{tour.name(m.a[0])} и {tour.name(m.a[1])}" }
                            b { class: "res-s", "{x}:{y}" }
                            span { class: if y > x { "res-t win r" } else { "res-t r" }, "{tour.name(m.b[0])} и {tour.name(m.b[1])}" }
                        }
                    }
                }
            }
        }
    }
}

// ---------- копия данных ----------

#[component]
fn Backup() -> Element {
    let mut ctx = use_context::<Ctx>();
    let Some(tour) = ctx.state.read().clone() else { return rsx! {} };
    let json = tour.to_json();
    let json2 = json.clone();
    let mut import = use_signal(String::new);

    rsx! {
        section { class: "panel",
            h2 { "Копия данных" }
            p { class: "lead", "Safari на iPhone может стереть данные сайта, если им долго не пользоваться. Сохраните копию после каждого турнира." }
            button { class: "cta", onclick: move |_| copy_text(ctx, json.clone(), "Копия скопирована."), "Скопировать копию" }
            button { class: "quiet", onclick: move |_| download_text(ctx, "padel-turnir.json", json2.clone()), "Скачать файл" }
        }
        section { class: "panel",
            h3 { "Загрузить из копии" }
            textarea {
                class: "field area",
                rows: "5",
                placeholder: "Вставьте сюда скопированный текст",
                value: "{import}",
                oninput: move |e| import.set(e.value()),
            }
            button {
                class: "cta",
                disabled: import.read().trim().is_empty(),
                onclick: move |_| {
                    let raw = import.read().trim().to_string();
                    match Tournament::from_json(&raw) {
                        Ok(t) => {
                            ctx.state.set(Some(t));
                            if persist(&ctx.state.read()) {
                                import.set(String::new());
                                ctx.set_notice("Турнир загружен из копии.");
                            } else {
                                ctx.set_notice("Загружено, но сохранить на устройстве не удалось.");
                            }
                        }
                        Err(e) => ctx.set_notice(format!("Копия не подошла: {e}")),
                    }
                },
                "Загрузить"
            }
        }
    }
}
