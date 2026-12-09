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

const KEY_POINTS: &str = "padel.show_points.v1";

fn load_show_points() -> bool {
    storage().and_then(|s| s.get_item(KEY_POINTS).ok().flatten()).as_deref() == Some("1")
}

fn save_show_points(v: bool) {
    if let Some(s) = storage() {
        let _ = s.set_item(KEY_POINTS, if v { "1" } else { "0" });
    }
}

/// Ключ «где мы в турнире»: раунд и идёт ли выбор напарников. При смене страница прокручивается вверх.
fn view_key(t: &Tournament) -> (u32, bool) {
    (t.rounds().len() as u32, matches!(t.phase(), Phase::Drafting { .. }))
}

/// Скрипт, который рисует картинку с итогами (src/share.js).
const SHARE_JS: &str = include_str!("share.js");

/// Данные для картинки: места, очки, победы и адреса логотипов.
fn share_payload(t: &Tournament) -> String {
    let standings = t.standings();
    let tiers = medal_tiers(&standings);
    let rows: Vec<serde_json::Value> = standings
        .iter()
        .zip(&tiers)
        .map(|(r, tier)| serde_json::json!({ "place": r.place, "tier": tier, "name": r.name, "points": r.points, "wins": r.wins, "played": r.played }))
        .collect();
    #[cfg(feature = "brands")]
    let logos: Vec<String> = vec![brand::NOX.to_string(), brand::BABOLAT.to_string(), brand::ADIDAS.to_string(), brand::HEAD.to_string()];
    #[cfg(not(feature = "brands"))]
    let logos: Vec<String> = Vec::new();
    serde_json::json!({ "rows": rows, "logos": logos }).to_string()
}

/// Поделиться картинкой с итогами (меню «Поделиться» телефона) или скачать её.
fn share_card(ctx: Ctx, download: bool) {
    // Вызываем сразу в обработчике нажатия: телефон разрешает «Поделиться» только из жеста пользователя.
    let js = r#"
        const f = window.__padelFile;
        const download = __DL__;
        if (!f) { dioxus.send("notready"); }
        else if (window.AndroidShare) {
            // приложение для Android: системное меню «Поделиться» и сохранение в галерею
            const b64 = await new Promise((res) => { const r = new FileReader(); r.onload = () => res(String(r.result).split(",")[1]); r.readAsDataURL(f); });
            const ok = download ? window.AndroidShare.saveImage(b64, f.name) : window.AndroidShare.shareImage(b64, f.name, "Sunday Padel");
            dioxus.send(ok ? (download ? "saved" : "shared") : "failed");
        }
        else {
            let done = false;
            if (!download && navigator.canShare && navigator.canShare({ files: [f] })) {
                try { await navigator.share({ files: [f], title: "Sunday Padel" }); dioxus.send("shared"); done = true; }
                catch (e) { if (e && e.name === "AbortError") { dioxus.send("cancelled"); done = true; } }
            }
            if (!done) {
                const a = document.createElement("a");
                a.href = URL.createObjectURL(f); a.download = f.name;
                document.body.appendChild(a); a.click(); a.remove();
                dioxus.send("downloaded");
            }
        }
    "#
    .replace("__DL__", if download { "true" } else { "false" });
    let mut ev = document::eval(&js);
    spawn(async move {
        match ev.recv::<String>().await {
            Ok(r) if r == "downloaded" => ctx.set_notice("Картинка сохранена в загрузки."),
            Ok(r) if r == "saved" => ctx.set_notice("Картинка сохранена в галерее, папка Sunday Padel."),
            Ok(r) if r == "failed" => ctx.set_notice("Не удалось поделиться картинкой. Попробуйте ещё раз."),
            Ok(r) if r == "notready" => ctx.set_notice("Картинка ещё готовится, нажмите ещё раз через секунду."),
            Ok(_) => {}
            Err(_) => ctx.set_notice("Не удалось поделиться картинкой. Попробуйте «Скачать картинку»."),
        }
    });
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
    /// Показывать очки игроков на вкладке «Игра» (по умолчанию скрыты).
    show_points: Signal<bool>,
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

#[component]
fn Icon(kind: &'static str) -> Element {
    if kind == "play" {
        return play_icon();
    }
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
                "plus" => rsx! { path { d: "M12 5v14M5 12h14" } },
                "table" => rsx! { path { d: "M7 4h10v4a5 5 0 0 1-10 0V4Zm0 2H4v1a3 3 0 0 0 3 3m10-4h3v1a3 3 0 0 1-3 3M12 13v4m-4 3h8m-6-3h4" } },
                _ => rsx! { path { d: "M12 3 5 6v5c0 4.4 2.9 8.3 7 10 4.1-1.7 7-5.6 7-10V6l-7-3Zm-3 9 2.2 2.2L15 10.5" } },
            }
        }
    }
}

/// Золотой кубок (SVG).
const TROPHY_SVG: &str = r##"<svg viewBox="0 0 64 64" xmlns="http://www.w3.org/2000/svg" aria-hidden="true"><defs><linearGradient id="gold" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffe98f"/><stop offset="1" stop-color="#e49a00"/></linearGradient></defs><path d="M17 12H9c-.5 10 4 16 11 17.5M47 12h8c.5 10-4 16-11 17.5" fill="none" stroke="url(#gold)" stroke-width="4" stroke-linecap="round"/><path d="M17 8h30v13c0 11-6.5 17-15 17s-15-6-15-17V8z" fill="url(#gold)"/><path d="M28 37h8v9h-8z" fill="#e49a00"/><path d="M19 49h26a3 3 0 0 1 3 3v3H16v-3a3 3 0 0 1 3-3z" fill="url(#gold)"/><path d="M22 12h5v14c-3-2-5-6-5-10V12z" fill="#fff" opacity=".4"/><path d="M32 14.5l2.2 4.6 5 .6-3.7 3.4 1 5-4.5-2.5-4.5 2.5 1-5-3.7-3.4 5-.6z" fill="#c98500" opacity=".65"/></svg>"##;

/// Медаль за 2 (серебро) или 3 (бронза) место (SVG).
fn medal_svg(place: u32) -> String {
    let (id, c1, c2, ribbon, ink, rim) = if place == 2 {
        ("silver", "#ffffff", "#8e99a6", "#5f7b9f", "#3f4b59", "#6b7683")
    } else {
        ("bronze", "#f6c08e", "#b06a2c", "#8c4a1f", "#5a2f0e", "#7a4216")
    };
    format!(
        r##"<svg viewBox="0 0 40 48" xmlns="http://www.w3.org/2000/svg" aria-hidden="true"><defs><linearGradient id="{id}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{c1}"/><stop offset="0.55" stop-color="{c2}"/><stop offset="1" stop-color="{c1}" stop-opacity=".85"/></linearGradient></defs><path d="M11 0h9l5 17h-9z" fill="{ribbon}"/><path d="M29 0h-9l-5 17h9z" fill="{ribbon}" opacity=".8"/><circle cx="20" cy="30" r="15" fill="url(#{id})" stroke="{rim}" stroke-width="1.6"/><circle cx="20" cy="30" r="11.5" fill="none" stroke="{ink}" stroke-opacity=".35" stroke-width="1.4"/><path d="M10.5 27a10 10 0 0 1 8-9" fill="none" stroke="#fff" stroke-opacity=".8" stroke-width="2" stroke-linecap="round"/><text x="20" y="36" text-anchor="middle" font-size="17" font-weight="800" fill="{ink}" font-family="-apple-system, system-ui, sans-serif">{place}</text></svg>"##
    )
}

/// Итоги: победитель с кубком и серебряная и бронзовая медали (при равенстве мест показываем всех).
fn podium(rows: &[Standing]) -> Element {
    let tiers = medal_tiers(rows);
    let winners: Vec<&Standing> = rows.iter().zip(&tiers).filter(|(_, &t)| t == 1).map(|(r, _)| r).collect();
    let medals: Vec<(u8, &Standing)> = rows.iter().zip(&tiers).filter(|(_, &t)| t == 2 || t == 3).map(|(r, &t)| (t, r)).collect();
    let title = if winners.len() > 1 { "Победители" } else { "Победитель" };
    rsx! {
        div { class: "pod-head", span { "{title}" } }
        div { class: "pod-hero",
            div { class: "pod-wins",
                for w in winners {
                    div { class: "pod-win", key: "{w.player}",
                        div { class: "pod-name", "{w.name}" }
                        div { class: "pod-pts", "{w.points} очков" }
                    }
                }
            }
            span { class: "pod-trophy", dangerous_inner_html: TROPHY_SVG }
        }
        for (tier , r) in medals {
            div { class: if tier == 2 { "pod-row silver" } else { "pod-row bronze" }, key: "{r.player}",
                span { class: "pod-medal", dangerous_inner_html: medal_svg(tier as u32) }
                span { class: "pod-rname", "{r.name}" }
                span { class: "pod-sum", "{r.points}" }
            }
        }
    }
}

/// Итоги игрока по раундам: победа, поражение или ещё не сыграно.
fn form_of(t: &Tournament, id: PlayerId) -> Vec<Option<bool>> {
    let mut out: Vec<Option<bool>> = t
        .rounds()
        .iter()
        .map(|r| {
            r.matches.iter().find_map(|m| {
                let in_a = m.a.contains(&id);
                let in_b = m.b.contains(&id);
                if !in_a && !in_b {
                    return None;
                }
                m.score.map(|[x, y]| (in_a && x > y) || (in_b && y > x))
            })
        })
        .collect();
    out.resize(t.settings().rounds as usize, None);
    out
}

/// «из 1 матча», «из 2 матчей».
fn matches_word(n: u32) -> &'static str {
    if n == 1 { "матча" } else { "матчей" }
}

/// Иконка вкладки «Игра»: ракетка для падела и рядом мяч.
fn play_icon() -> Element {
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
            g { transform: "rotate(35 12 12)",
                path { d: "M12 1.6c4.5 0 7.3 3 7.3 6.8 0 3.9-2.6 6-5 7.7H9.7c-2.4-1.7-5-3.8-5-7.7 0-3.8 2.8-6.8 7.3-6.8Z" }
                path { d: "M9.6 16.3h4.8l-.7 2H10.3z", fill: "currentColor", stroke_width: "1" }
                path { d: "M12 18.3v3.9", stroke_width: "3.2" }
                circle { cx: "10.2", cy: "5.9", r: "0.85", fill: "currentColor", stroke: "none" }
                circle { cx: "13.8", cy: "5.9", r: "0.85", fill: "currentColor", stroke: "none" }
                circle { cx: "12", cy: "8.5", r: "0.85", fill: "currentColor", stroke: "none" }
                circle { cx: "8.8", cy: "9.2", r: "0.85", fill: "currentColor", stroke: "none" }
                circle { cx: "15.2", cy: "9.2", r: "0.85", fill: "currentColor", stroke: "none" }
                circle { cx: "10.5", cy: "11.9", r: "0.85", fill: "currentColor", stroke: "none" }
                circle { cx: "13.5", cy: "11.9", r: "0.85", fill: "currentColor", stroke: "none" }
            }
            circle { cx: "20.4", cy: "19.6", r: "2.2", fill: "currentColor", stroke: "none" }
        }
    }
}

/// Логотипы брендов подключаются только функцией `brands`: файлы лежат в `brand/` и в git не попадают.
#[cfg(feature = "brands")]
mod brand {
    use dioxus::prelude::*;
    pub const NOX: Asset = asset!("/brand/nox.png");
    pub const BABOLAT: Asset = asset!("/brand/babolat.png");
    pub const ADIDAS: Asset = asset!("/brand/adidas.png");
    pub const HEAD: Asset = asset!("/brand/head.png");
}

/// «powered by» с логотипами. `splash` — белые логотипы для стартового экрана,
/// иначе спокойные однотонные; `label` добавляет надпись «powered by».
#[component]
fn Powered(#[props(default)] splash: bool, #[props(default)] label: bool) -> Element {
    #[cfg(feature = "brands")]
    {
        // (ключ, файл, подпись, отношение ширины к высоте)
        let all = [
            ("nox", brand::NOX, "NOX", 3.41),
            ("babolat", brand::BABOLAT, "Babolat", 4.04),
            ("adidas", brand::ADIDAS, "Adidas", 1.57),
            ("head", brand::HEAD, "HEAD", 1.23),
        ];
        if splash {
            rsx! {
                div { class: "powered splash-logos",
                    span { class: "powered-l", "powered by" }
                    div { class: "brandchips",
                        for (key , src , alt , _r) in all {
                            img { key: "{key}", class: "{key}", src: "{src}", alt: "{alt}" }
                        }
                    }
                }
            }
        } else {
            rsx! {
                div { class: "brandrow", role: "group", aria_label: "Партнёры",
                    if label {
                        span { class: "powered-l", "powered by" }
                    }
                    for (key , src , alt , ratio) in all {
                        span { key: "{key}", class: "bm {key}", role: "img", aria_label: "{alt}", style: "--m: url({src}); --r: {ratio}" }
                    }
                }
            }
        }
    }
    #[cfg(not(feature = "brands"))]
    {
        let _ = (splash, label);
        rsx! {}
    }
}

/// Стартовый экран: название и «powered by». По кнопке ракетка бьёт по мячу, затем открывается приложение.
#[component]
fn Splash(open: Signal<bool>) -> Element {
    let mut open = open;
    let mut going = use_signal(|| false);
    let ctx = use_context::<Ctx>();
    let resume = ctx.state.read().is_some();
    rsx! {
        div { class: if *going.read() { "splash go" } else { "splash" }, role: "dialog", aria_label: "Sunday Padel",
            div { class: "splash-main",
                div { class: "ball-wrap",
                    span { class: "ball big", aria_hidden: "true" }
                    svg { class: "splash-racket", view_box: "0 0 24 24",
                        path { d: "M12 1.6c4.5 0 7.3 3 7.3 6.8 0 3.9-2.6 6-5 7.7H9.7c-2.4-1.7-5-3.8-5-7.7 0-3.8 2.8-6.8 7.3-6.8Z", fill: "#fff" }
                        path { d: "M9.6 16.3h4.8l-.7 2H10.3z", fill: "#fff" }
                        path { d: "M12 18.3v4.2", stroke: "#fff", stroke_width: "3.4", stroke_linecap: "round" }
                        circle { cx: "10.2", cy: "5.9", r: "0.9", fill: "#1d4aa8" }
                        circle { cx: "13.8", cy: "5.9", r: "0.9", fill: "#1d4aa8" }
                        circle { cx: "12", cy: "8.5", r: "0.9", fill: "#1d4aa8" }
                        circle { cx: "8.8", cy: "9.2", r: "0.9", fill: "#1d4aa8" }
                        circle { cx: "15.2", cy: "9.2", r: "0.9", fill: "#1d4aa8" }
                        circle { cx: "10.5", cy: "11.9", r: "0.9", fill: "#1d4aa8" }
                        circle { cx: "13.5", cy: "11.9", r: "0.9", fill: "#1d4aa8" }
                    }
                }
                h1 { "Sunday Padel" }
                p { class: "splash-sub", "Draft Mexicano" }
                button {
                    class: "cta splash-go",
                    disabled: *going.read(),
                    onclick: move |_| {
                        if *going.read() {
                            return;
                        }
                        going.set(true);
                        spawn(async move {
                            // ждём конец анимации удара и открываем приложение
                            gloo_timers::future::TimeoutFuture::new(1300).await;
                            open.set(false);
                        });
                    },
                    if resume { "Продолжить" } else { "Старт" }
                }
            }
            Powered { splash: true }
        }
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
    let show_points = use_signal(load_show_points);
    let ctx = use_context_provider(|| Ctx { state, notice, seen, confirm_new, show_points });
    let mut tab = use_signal(|| Tab::Play);
    let splash = use_signal(|| true);

    // Когда турнир закончен, заранее рисуем картинку с итогами.
    use_effect(move || {
        let st = ctx.state.read().clone();
        if let Some(t) = st {
            if matches!(t.phase(), Phase::Finished) {
                let _ = document::eval(&format!("{SHARE_JS}\nawait window.__padelMakeCard({});", share_payload(&t)));
            }
        }
    });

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
                if tour.is_none() || *tab.read() == Tab::Play {
                    Powered {}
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

        if *splash.read() {
            Splash { open: splash }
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
                        span { class: "pnum", aria_hidden: "true", "{i + 1}" }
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
            p { class: "lead", "8 игроков, 2 корта, 7 раундов, играем до 21 очка." }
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
                    points_to_win: 21,
                    rounds: 7,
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
    let start = score.map(|s| s[0]).unwrap_or(n / 2);
    let mut av = use_signal(|| start);
    let mut editing = use_signal(|| false);
    let cur = *av.read();
    let bv = n - cur;
    let has_score = score.is_some();
    let unchanged = score == Some([cur, bv]);
    let is_editing = *editing.read();
    // Сохранённый счёт заблокирован; править его можно только кнопкой «Изменить».
    let frozen = locked || (has_score && !is_editing);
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
                div { class: "match-actions",
                    if !has_score {
                        span { class: "tag warn", "Не сохранено" }
                    } else if is_editing && !unchanged {
                        span { class: "tag warn", "Изменено" }
                    } else {
                        span { class: "tag ok", "Сохранено" }
                    }
                    if has_score && !locked {
                        if is_editing {
                            button {
                                class: "editbtn",
                                onclick: move |_| {
                                    av.set(start);
                                    editing.set(false);
                                },
                                "Отмена"
                            }
                        } else {
                            button { class: "editbtn", onclick: move |_| editing.set(true), "Изменить" }
                        }
                    }
                }
            }

            div { class: "pitch",
                div { class: "netline", aria_hidden: "true" }
                button {
                    class: if a_win { "half win" } else { "half" },
                    disabled: frozen || cur >= n,
                    aria_label: "{a_label}",
                    onclick: move |_| av += 1,
                    div { class: "duo",
                        for (id , name) in a.iter().cloned() {
                            div { class: "who-row", key: "{id}",
                                span { class: "who-name", "{name}" }
                            }
                        }
                    }
                    div { key: "a{cur}", class: "score", "{cur}" }
                }
                button {
                    class: if b_win { "half win" } else { "half" },
                    disabled: frozen || cur == 0,
                    aria_label: "{b_label}",
                    onclick: move |_| av -= 1,
                    div { class: "duo",
                        for (id , name) in b.iter().cloned() {
                            div { class: "who-row", key: "{id}",
                                span { class: "who-name", "{name}" }
                            }
                        }
                    }
                    div { key: "b{bv}", class: "score", "{bv}" }
                }
            }

            if !frozen {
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
                    disabled: has_score && unchanged,
                    onclick: move |_| {
                        let v = *av.read();
                        editing.set(false);
                        ctx.act(move |t| t.set_score(round, court, v, n - v));
                    },
                    if has_score { "Обновить счёт" } else { "Сохранить счёт" }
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
    let show_pts = *ctx.show_points.read();

    // Когда счёт на всех кортах сохранён (начался выбор) или раунд сменился — прокручиваем страницу вверх.
    let mut last_key = use_signal(|| view_key(&tour));
    use_effect(move || {
        let key = ctx.state.read().as_ref().map(view_key);
        if let Some(k) = key {
            if k != *last_key.peek() {
                last_key.set(k);
                let _ = document::eval("window.scrollTo({ top: 0, behavior: 'smooth' });");
            }
        }
    });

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
                            div {
                                p { class: "draft-q", "Выбирает напарника" }
                                h2 { "{chooser_name}" }
                            }
                        }
                        ol { class: "queue", aria_label: "Очередь выбора",
                            for (i , c) in captains.iter().copied().enumerate() {
                                li { key: "{c}", class: if c == chooser { "q now" } else { "q" },
                                    span { class: "q-n", "{i + 1}" }
                                    span { "{tour.name(c)}" }
                                    if show_pts {
                                        span { class: "q-pts", "{points_of(c)}" }
                                    }
                                }
                            }
                        }
                        for (x , y) in made {
                            p { class: "made", key: "{x}",
                                span { "{tour.name(x)}" }
                                span { class: "arrow", "выбрал" }
                                span { "{tour.name(y)}" }
                            }
                        }
                        div { class: "tiles",
                            for c in candidates {
                                button {
                                    key: "{c}",
                                    class: "tile",
                                    onclick: move |_| ctx.act(move |t| t.pick(chooser, c)),
                                    span { class: "tile-name", "{tour.name(c)}" }
                                    if show_pts {
                                        span { class: "tile-pts", "{points_of(c)} очков" }
                                    }
                                }
                            }
                        }
                        button {
                            class: "linkbtn",
                            onclick: move |_| {
                                let v = !*ctx.show_points.read();
                                let mut sp = ctx.show_points;
                                sp.set(v);
                                save_show_points(v);
                            },
                            if show_pts { "Скрыть очки игроков" } else { "Показать очки игроков" }
                        }
                    }
                }
            }
            Phase::Finished => rsx! {
                section { class: "podium inline", { podium(&standings) } }
                button { class: "cta", onclick: move |_| share_card(ctx, false), "Поделиться результатами" }
                button { class: "quiet", onclick: move |_| { let mut c = ctx.confirm_new; c.set(true) }, "Начать новый турнир" }
                p { class: "status", "Полная таблица и копия данных на соседних вкладках." }
            },
        }

        if matches!(phase, Phase::Finished) && !*ctx.seen.read() {
            div { class: "overlay", role: "dialog", aria_modal: "true", aria_label: "Итоги турнира",
                div { class: "podium", { podium(&standings) }
                    button { class: "cta", onclick: move |_| share_card(ctx, false), "Поделиться результатами" }
                    button { class: "quiet light", onclick: move |_| { let mut sn = ctx.seen; sn.set(true) }, "Закрыть" }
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
    let finished = matches!(tour.phase(), Phase::Finished);
    // предпросмотр: подставляем готовую картинку, когда блок уже на экране
    use_effect(move || {
        let _ = document::eval("for (let i = 0; i < 25; i++) { const el = document.getElementById('share-preview'); if (el && window.__padelUrl) { el.src = window.__padelUrl; break; } await new Promise(r => setTimeout(r, 150)); }");
    });

    rsx! {
        Powered { label: true }
        if finished {
            section { class: "panel",
                h3 { "Результаты картинкой" }
                img { id: "share-preview", class: "share-preview", alt: "Картинка с итогами турнира" }
                button { class: "cta", onclick: move |_| share_card(ctx, false), "Поделиться" }
                button { class: "quiet", onclick: move |_| share_card(ctx, true), "Скачать картинку" }
            }
        }
        section { class: "panel flush",
            h2 { class: "pad", "Таблица" }
            ol { class: "board",
                for r in rows {
                    li { key: "{r.player}", class: if r.place == 1 { "row top1" } else { "row" },
                        span { class: "place", "{r.place}" }
                        div { class: "row-main",
                            div { class: "row-top",
                                span { class: "row-name", "{r.name}" }
                                span { class: "row-pts",
                                    "{r.points}"
                                }
                            }
                            div { class: "pips", role: "img", aria_label: "Результаты по раундам",
                                for (i , res) in form_of(&tour, r.player).into_iter().enumerate() {
                                    span { key: "{i}", class: match res { Some(true) => "pip win", Some(false) => "pip loss", None => "pip" } }
                                }
                            }
                            span { class: "row-meta", "выиграно {r.wins} из {r.played} {matches_word(r.played)}" }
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
                            span { class: "res-s",
                                span { class: if x > y { "sw" } else { "sl" }, "{x}" }
                                span { class: "sl", ":" }
                                span { class: if y > x { "sw" } else { "sl" }, "{y}" }
                            }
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
            p { class: "lead", "Данные хранятся только на этом устройстве. Они пропадут, если очистить данные приложения или сменить телефон. Сохраните копию после каждого турнира." }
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
