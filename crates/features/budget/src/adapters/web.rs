//! Входящий адаптер: страница «Обзор» — «Главное» (`main_page`) и «Подробно» (`details_page`).

use std::sync::Arc;

use askama::Template;
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Extension, Router};
use chrono::{Datelike, NaiveDate};
use kernel::i18n::{Lang, month_name};
use kernel::web::{PageCtx, PageResult, money_in, render, url_encode};
use rust_decimal::Decimal;
use serde::Deserialize;
use uuid::Uuid;

use crate::domain::{Dir, Level, Period, Row, SortKey, View, next_sort, sort_tree};
use crate::overview::{Free, Start, whole, whole_down};
use crate::ports::PlannedRec;
use crate::service::{BudgetService, Overview, Report};

type Svc = State<Arc<BudgetService>>;

pub fn router(service: Arc<BudgetService>) -> Router {
    Router::new().route("/", get(page)).with_state(service)
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Params {
    view: String,
    date: String,
    member: String,
    /// fact (по умолчанию) / forecast
    mode: String,
    /// Колонка сортировки «Расходов» (`SortKey::code`); пусто — порядок справочника.
    sort: String,
    /// asc / desc; пусто — направление колонки по умолчанию.
    dir: String,
    /// Месяц «Главного»: `2026-12`; пусто или будущий — текущий.
    month: String,
}

impl Params {
    /// «Подробно» открывают параметры отчёта: прежние ссылки и закладки (`?view=…`) ведут на прежний экран.
    fn details(&self) -> bool {
        [&self.view, &self.date, &self.member, &self.mode, &self.sort].iter().any(|p| !p.is_empty())
    }
}

/// Заголовок сортируемой колонки «Расходов».
struct SortHead {
    key: &'static str,
    label: String,
    /// Подпись для чтения с экрана, если `label` — значок.
    sr: String,
    /// Ссылка на следующее состояние сортировки по этой колонке.
    href: String,
    /// ascending / descending / пусто — колонка не активна.
    aria_sort: &'static str,
    /// Стрелка направления у активной колонки, нейтральный значок у остальных.
    icon: &'static str,
    num: bool,
}

struct RowView {
    code: String,
    parent: String,
    title: String,
    depth: usize,
    has_children: bool,
    limit: String,
    fact: String,
    planned: String,
    forecast: String,
    available: String,
    available_negative: bool,
    /// Доступно ограничено предком сильнее, чем своим лимитом.
    inherited: bool,
    percent: String,
    bar: u32,
    level: &'static str,
    children_over: bool,
    is_zero: bool,
    /// Суммы без курса к базовой валюте («10 $, 500 ₽») — в факт не вошли.
    no_rate: String,
}

struct UpcomingView {
    href: String,
    date: String,
    title: String,
    amount: String,
    /// Символ валюты суммы: базовой или, если курса нет, валюты счёта.
    cur: String,
    overdue: bool,
    is_expense: bool,
    is_transfer: bool,
}

#[derive(Template)]
#[template(path = "budget/page.html")]
struct BudgetPage {
    page: PageCtx,
    is_main: bool,
    main_href: String,
    details_href: String,
    view: &'static str,
    title: String,
    prev: String,
    next: String,
    today: String,
    /// Начало показанного периода (фильтр участника не сбрасывает период).
    current: String,
    member: String,
    /// Режим сводки: `fact` — что уже произошло, `forecast` — чем закончится период с учётом планов.
    mode: &'static str,
    /// Сортировка «Расходов» для скрытых полей формы участника (пусто — порядок справочника).
    sort: &'static str,
    dir: &'static str,
    /// Хвост ссылок периода и режима, сохраняющий сортировку: `&sort=…&dir=…` или пусто.
    sort_q: String,
    heads: Vec<SortHead>,
    expenses: Vec<RowView>,
    incomes: Vec<RowView>,
    exp_fact: String,
    exp_plan: String,
    exp_total: String,
    inc_fact: String,
    inc_plan: String,
    inc_total: String,
    net: String,
    net_negative: bool,
    /// Курсовая разница за период (пусто, если обменов не было).
    fx: String,
    fx_negative: bool,
    accounts: Vec<(String, String, String, bool)>,
    upcoming: Vec<UpcomingView>,
    missing_rates: String,
    base: String,
}

fn opt_money(lang: Lang, v: Option<Decimal>) -> String {
    v.map(|x| money_in(lang, x)).unwrap_or_default()
}

fn row_view(lang: Lang, cur: &dyn Fn(&str) -> String, r: Row) -> RowView {
    let money = |v: Decimal| money_in(lang, v);
    let no_rate =
        r.no_rate.iter().map(|(c, v)| format!("{}\u{a0}{}", money(*v), cur(c))).collect::<Vec<_>>().join(", ");
    let inherited = match (r.remaining, r.available) {
        (None, Some(_)) => true,
        (Some(rem), Some(av)) => av < rem,
        _ => false,
    };
    RowView {
        bar: r.percent.unwrap_or(0).min(100),
        percent: r.percent.map(|p| format!("{p}%")).unwrap_or_default(),
        level: r.level.code(),
        children_over: r.children_over_limit,
        available_negative: r.available.is_some_and(|a| a < Decimal::ZERO),
        is_zero: r.forecast.is_zero() && r.limit.is_none() && r.no_rate.is_empty(),
        no_rate,
        inherited: inherited && r.level != Level::None,
        code: r.code,
        parent: r.parent_code.unwrap_or_default(),
        title: r.title,
        depth: r.depth,
        has_children: r.has_children,
        limit: opt_money(lang, r.limit),
        fact: money(r.fact),
        planned: if r.planned.is_zero() { String::new() } else { money(r.planned) },
        forecast: money(r.forecast),
        available: opt_money(lang, r.available),
    }
}

fn period_title(p: &Period, page: &PageCtx) -> String {
    match p.view {
        View::Week => {
            format!("{:02}.{:02} — {:02}.{:02}.{}", p.from.day(), p.from.month(), p.to.day(), p.to.month(), p.to.year())
        }
        View::Month => format!("{} {}", month_name(page.lang, p.from.month()), p.from.year()),
        View::Year => p.from.year().to_string(),
    }
}

async fn page(State(svc): Svc, Extension(page): Extension<PageCtx>, Query(q): Query<Params>) -> PageResult {
    if q.details() { details_page(svc, page, q).await } else { main_page(svc, page, q).await }
}

// ---------------------------------------------------------------- «Главное»

/// «31 января», «31 January», «31 มกราคม».
fn day_month(lang: Lang, d: NaiveDate) -> String {
    const RU: [&str; 12] = [
        "января",
        "февраля",
        "марта",
        "апреля",
        "мая",
        "июня",
        "июля",
        "августа",
        "сентября",
        "октября",
        "ноября",
        "декабря",
    ];
    let month = if lang == Lang::Ru { RU[d.month0() as usize] } else { month_name(lang, d.month()) };
    format!("{} {month}", d.day())
}

/// Сумма без копеек: на «Главном» важен порядок, точные цифры — в расчёте и в «Подробно».
fn short(lang: Lang, v: Decimal) -> String {
    let s = money_in(lang, whole(v));
    s[..s.len() - 3].to_string()
}

struct Line {
    title: String,
    amount: String,
    cur: String,
    /// Срок «15.01» (у счёта — пусто).
    date: String,
    overdue: bool,
    /// Суммы в базовой валюте нет: в расчёт строка не вошла.
    no_rate: bool,
}

/// Главное число и его расчёт.
struct FreeView {
    /// Денег до конца месяца не хватает.
    short: bool,
    /// На счетах меньше нуля: дело не в платежах, а в неполных записях.
    minus_on_accounts: bool,
    until: String,
    value: String,
    per_day: String,
    days_left: i64,
    /// Доли полосы, %: ждут оплаты (или есть на счетах) и остаток.
    bar: u32,
    on_accounts: String,
    to_pay: String,
    /// Есть что вычитать: перед нулём минус не ставим.
    minus: bool,
    exact: String,
    ahead: String,
    savings: String,
    accounts: Vec<Line>,
    waiting: Vec<Line>,
    /// Ожидаемые поступления: сумма и строка «Зарплата, 31 января» (или «2 · 25 января»).
    income: String,
    income_note: String,
}

struct AlertView {
    title: String,
    text: String,
    href: String,
    action: String,
    danger: bool,
}

struct TopView {
    title: String,
    fact: String,
    note: String,
    over: bool,
    bar: Option<(u32, &'static str)>,
}

#[derive(Template)]
#[template(path = "budget/main.html")]
struct MainPage {
    page: PageCtx,
    /// Открыто «Главное» (вкладки общие с «Подробно»).
    is_main: bool,
    main_href: String,
    details_href: String,
    title: String,
    prev: String,
    /// Пусто — показан текущий месяц.
    next: String,
    base: String,
    missing_rates: String,
    /// Шаги новичка: `None` — уже не нужны.
    steps: Option<Start>,
    /// Есть что показать в суммах и категориях (траты уже были).
    ready: bool,
    balance_href: String,
    free: Option<FreeView>,
    /// Прошедший месяц: сколько осталось от доходов.
    past: bool,
    net: String,
    net_negative: bool,
    spent: String,
    received: String,
    pace: String,
    pace_more: bool,
    alerts: Vec<AlertView>,
    alerts_more: usize,
    /// Куда ведёт «Ещё»: к просроченным в календаре или к лимитам в «Подробно».
    alerts_href: String,
    top: Vec<TopView>,
    top_rest: String,
    upcoming: Vec<UpcomingView>,
    upcoming_more: usize,
    has_plans: bool,
}

/// Сколько строк помещается в блок «Главного», остальные — по ссылке.
const TOP_ROWS: usize = 5;
const ALERT_ROWS: usize = 3;

fn line(page: &PageCtx, base: &str, p: &PlannedRec, today: NaiveDate) -> Line {
    Line {
        title: p.title.clone(),
        amount: money_in(page.lang, p.amount),
        cur: page.cur(p.currency.as_deref().unwrap_or(base)).to_string(),
        date: format!("{:02}.{:02}", p.date.day(), p.date.month()),
        overdue: p.date < today,
        no_rate: p.currency.is_some(),
    }
}

fn occurrence_href(p: &PlannedRec, back: &str) -> String {
    format!("/planning/occurrence/{}/{}?back={}", p.plan_id, p.date, url_encode(back))
}

fn free_view(page: &PageCtx, base: &str, f: &Free, today: NaiveDate, month_end: NaiveDate) -> FreeView {
    let lang = page.lang;
    let exact = |v: Decimal| money_in(lang, v);
    let shortage = f.free < Decimal::ZERO;
    let shown = whole_down(f.free).abs();
    // Полоса: чего больше — денег или платежей, — то и вся длина.
    let (part, all) = if shortage { (f.on_accounts, f.to_pay) } else { (f.to_pay, f.on_accounts) };
    let bar = if all > Decimal::ZERO {
        (part.max(Decimal::ZERO) * Decimal::ONE_HUNDRED / all).round().to_string().parse().unwrap_or(0)
    } else {
        0
    };
    let income_note = match f.income.as_slice() {
        [] => String::new(),
        [one] if one.date < today => {
            format!("{}, {}", one.title, page.t("income_was").replace("{date}", &day_month(lang, one.date)))
        }
        [one] => format!("{}, {}", one.title, day_month(lang, one.date)),
        [first, ..] => page
            .t(if first.date < today { "income_many_late" } else { "income_many" })
            .replace("{n}", &f.income.len().to_string())
            .replace("{date}", &day_month(lang, first.date)),
    };
    FreeView {
        short: shortage,
        minus_on_accounts: f.on_accounts < Decimal::ZERO,
        until: page
            .t(if shortage { "short_until" } else { "free_until" })
            .replace("{date}", &day_month(lang, month_end)),
        value: short(lang, shown),
        per_day: if f.per_day().is_zero() { String::new() } else { short(lang, f.per_day()) },
        days_left: f.days_left,
        bar,
        on_accounts: exact(f.on_accounts),
        to_pay: exact(f.to_pay),
        minus: f.to_pay > Decimal::ZERO,
        exact: exact(f.free.abs()),
        ahead: if f.ahead.is_zero() { String::new() } else { exact(f.ahead) },
        savings: if f.savings.is_zero() { String::new() } else { exact(f.savings) },
        accounts: f
            .accounts
            .iter()
            .filter(|a| !a.balance.is_zero())
            .map(|a| Line {
                title: a.title.clone(),
                amount: exact(a.base.unwrap_or(a.balance)),
                cur: page.cur(if a.base.is_some() { base } else { &a.currency }).to_string(),
                date: String::new(),
                overdue: false,
                no_rate: a.base.is_none(),
            })
            .collect(),
        waiting: f.waiting.iter().map(|p| line(page, base, p, today)).collect(),
        income: if f.income_total.is_zero() { String::new() } else { short(lang, f.income_total) },
        income_note,
    }
}

/// Просроченные платежи, затем категории, где лимит почти или уже исчерпан.
fn alerts(page: &PageCtx, o: &Overview, back: &str, details: &str) -> Vec<AlertView> {
    let lang = page.lang;
    let base = page.cur(&o.report.base_currency).to_string();
    let late = o.overdue.iter().map(|p| {
        let cur = p.currency.as_deref().map_or(base.clone(), |c| page.cur(c).to_string());
        let key = if p.kind == "INCOME" { "income_late" } else { "overdue_since" };
        AlertView {
            title: p.title.clone(),
            text: page
                .t(key)
                .replace("{date}", &day_month(lang, p.date))
                .replace("{sum}", &format!("{}\u{a0}{cur}", money_in(lang, p.amount))),
            href: occurrence_href(p, back),
            action: page.t(if page.can_write() { "mark" } else { "look" }),
            danger: p.kind != "INCOME",
        }
    });
    let limits = o.report.expenses.iter().filter(|r| r.limit.is_some()).filter_map(|r| {
        let left = r.remaining.unwrap_or_default();
        let text = match r.level {
            Level::Over => page.t("limit_over"),
            Level::Warn => page.t("limit_warn"),
            _ => return None,
        };
        let text = text
            .replace("{percent}", &r.percent.unwrap_or_default().to_string())
            .replace("{sum}", &format!("{}\u{a0}{base}", short(lang, left.abs())));
        Some(AlertView {
            title: r.title.clone(),
            text: if r.planned.is_zero() { text } else { format!("{text}{}", page.t("top_planned")) },
            href: details.to_string(),
            action: page.t("look"),
            danger: r.level == Level::Over,
        })
    });
    late.chain(limits).collect()
}

fn top_view(page: &PageCtx, base: &str, r: &Row) -> TopView {
    let lang = page.lang;
    let sum = |v: Decimal| format!("{}\u{a0}{}", short(lang, v), page.cur(base));
    let over = r.remaining.is_some_and(|x| x < Decimal::ZERO);
    let note = match (r.limit, r.remaining) {
        (Some(limit), Some(left)) => {
            let text = page.t(if over { "top_over" } else { "top_left" });
            let text = text.replace("{left}", &sum(left.abs())).replace("{limit}", &sum(limit));
            if r.planned.is_zero() || (over && r.fact > limit) {
                text
            } else {
                format!("{text}{}", page.t("top_planned"))
            }
        }
        _ => page.t("top_no_limit"),
    };
    TopView {
        title: r.title.clone(),
        fact: short(lang, r.fact),
        note,
        over,
        bar: r.limit.map(|_| (r.percent.unwrap_or(if over { 100 } else { 0 }).min(100), r.level.code())),
    }
}

async fn main_page(svc: Arc<BudgetService>, page: PageCtx, q: Params) -> PageResult {
    let today = chrono::Local::now().date_naive();
    let date = format!("{}-01", q.month).parse::<NaiveDate>().unwrap_or(today);
    let s = page.session.clone();
    let o = svc.overview(s.project_id, &s.base_currency, date, page.lang, today).await?;
    let page = page.for_feature(crate::NAME, crate::i18n::dict);
    let (lang, base) = (page.lang, o.report.base_currency.clone());
    let period = o.report.period;
    let past = period.to < today;
    let month_href = |p: &Period| {
        if p.to < today { format!("/budget?month={}", p.from.format("%Y-%m")) } else { "/budget".to_string() }
    };
    let main_href = month_href(&period);
    let details_href = format!("/budget?view=month&date={}", period.from);

    let mut alerts = alerts(&page, &o, &main_href, &details_href);
    let alerts_more = alerts.len().saturating_sub(ALERT_ROWS);
    alerts.truncate(ALERT_ROWS);

    let mut roots: Vec<&Row> = o.report.expenses.iter().filter(|r| r.depth == 0 && r.fact > Decimal::ZERO).collect();
    roots.sort_by_key(|r| std::cmp::Reverse(r.fact));
    let rest: Decimal = roots.iter().skip(TOP_ROWS).map(|r| r.fact).sum();

    let (pace, pace_more) = match o.pace {
        Some((spent, before, day)) => {
            let key = if spent > before { "pace_more" } else { "pace_less" };
            let sum = format!("{}\u{a0}{}", short(lang, (spent - before).abs()), page.cur(&base));
            (page.t(key).replace("{sum}", &sum).replace("{date}", &day_month(lang, day)), spent > before)
        }
        None => (String::new(), false),
    };
    let net = o.report.net_fact();
    render(&MainPage {
        is_main: true,
        title: period_title(&period, &page),
        prev: month_href(&period.prev()),
        next: if past { month_href(&period.next()) } else { String::new() },
        missing_rates: o.missing_rates.join(", "),
        steps: o.start.fresh().then_some(o.start),
        ready: o.start.expense || !o.report.income_fact.is_zero(),
        balance_href: match o.report.accounts.as_slice() {
            [one] => format!("/accounts/{}/edit", kernel::web::url_segment(&one.code)),
            _ => "/accounts".to_string(),
        },
        free: o.free.as_ref().filter(|_| o.start.balance).map(|f| free_view(&page, &base, f, today, period.to)),
        past,
        net: short(lang, whole_down(net)),
        net_negative: net < Decimal::ZERO,
        spent: short(lang, o.report.expense_fact),
        received: short(lang, o.report.income_fact),
        pace,
        pace_more,
        alerts,
        alerts_more,
        alerts_href: if o.overdue.len() > ALERT_ROWS {
            format!("/planning?month={}", period.from.format("%Y-%m"))
        } else {
            details_href.clone()
        },
        top: roots.iter().take(TOP_ROWS).map(|r| top_view(&page, &base, r)).collect(),
        top_rest: if rest.is_zero() { String::new() } else { short(lang, rest) },
        upcoming: o
            .upcoming
            .iter()
            .take(TOP_ROWS)
            .map(|u| UpcomingView {
                href: occurrence_href(u, &main_href),
                date: format!("{:02}.{:02}", u.date.day(), u.date.month()),
                title: u.title.clone(),
                amount: if u.currency.is_some() { money_in(lang, u.amount) } else { short(lang, u.amount) },
                cur: page.cur(u.currency.as_deref().unwrap_or(&base)).to_string(),
                overdue: false,
                is_expense: u.kind == "EXPENSE",
                is_transfer: u.kind == "TRANSFER",
            })
            .collect(),
        upcoming_more: o.upcoming.len().saturating_sub(TOP_ROWS),
        has_plans: o.start.plan,
        main_href,
        details_href,
        base,
        page,
    })
}

// ---------------------------------------------------------------- «Подробно»

async fn details_page(svc: Arc<BudgetService>, page: PageCtx, q: Params) -> PageResult {
    let today = chrono::Local::now().date_naive();
    let view = View::parse(&q.view);
    let date = q.date.parse::<NaiveDate>().unwrap_or(today);
    let period = Period::containing(view, date);
    let member = Uuid::parse_str(&q.member).ok();
    let s = page.session.clone();
    let r: Report = svc.report(s.project_id, &s.base_currency, period, page.lang, member, today).await?;
    let lang = page.lang;
    let money = |v: Decimal| money_in(lang, v);

    let forecast = q.mode == "forecast";
    let mode = if forecast { "forecast" } else { "fact" };
    let sort = SortKey::parse(&q.sort).map(|k| (k, Dir::parse(&q.dir).unwrap_or(k.default_dir())));
    let sort_q =
        |s: Option<(SortKey, Dir)>| s.map(|(k, d)| format!("&sort={}&dir={}", k.code(), d.code())).unwrap_or_default();
    let base_q = format!("?view={}&date={}&member={}&mode={mode}", view.code(), period.from, url_encode(&q.member));
    let exp_total = r.expense_fact + r.expense_planned;
    let inc_total = r.income_fact + r.income_planned;
    let net = if forecast { r.net_forecast() } else { r.net_fact() };
    let upcoming = r
        .upcoming
        .iter()
        .map(|u| UpcomingView {
            href: format!(
                "/planning/occurrence/{}/{}?back=/planning?month={}-{:02}",
                u.plan_id,
                u.date,
                u.date.year(),
                u.date.month()
            ),
            date: format!("{:02}.{:02}", u.date.day(), u.date.month()),
            title: u.title.clone(),
            amount: money(u.amount),
            cur: page.cur(u.currency.as_deref().unwrap_or(&r.base_currency)).to_string(),
            overdue: u.status == "OVERDUE",
            is_expense: u.kind == "EXPENSE",
            is_transfer: u.kind == "TRANSFER",
        })
        .collect();
    let page = page.for_feature(crate::NAME, crate::i18n::dict);
    let heads = SortKey::ALL
        .into_iter()
        .map(|k| {
            let active = sort.filter(|(s, _)| *s == k).map(|(_, d)| d);
            SortHead {
                key: k.code(),
                label: if k == SortKey::Percent {
                    "%".into()
                } else {
                    page.t(if k == SortKey::Category { "category" } else { k.code() })
                },
                sr: if k == SortKey::Percent { page.t("percent") } else { String::new() },
                href: format!("{base_q}{}", sort_q(next_sort(sort, k))),
                aria_sort: match active {
                    Some(Dir::Asc) => "ascending",
                    Some(Dir::Desc) => "descending",
                    None => "",
                },
                icon: if active.is_some() { "chevron-down" } else { "chevrons-up-down" },
                num: k != SortKey::Category,
            }
        })
        .collect();
    let expenses = match sort {
        Some((k, d)) => sort_tree(r.expenses, k, d),
        None => r.expenses,
    };
    let marks = page.session.clone();
    let cur = move |code: &str| marks.cur(code).to_string();
    // Из прошедшего месяца «Главное» открывает тот же месяц, иначе — текущий.
    let main_href = if view == View::Month && period.to < today {
        format!("/budget?month={}", period.from.format("%Y-%m"))
    } else {
        "/budget".to_string()
    };
    render(&BudgetPage {
        is_main: false,
        main_href,
        details_href: format!("/budget?view={}&date={}", view.code(), period.from),
        view: view.code(),
        title: period_title(&period, &page),
        prev: period.prev().from.to_string(),
        next: period.next().from.to_string(),
        today: today.to_string(),
        current: period.from.to_string(),
        member: q.member,
        mode,
        sort: sort.map(|(k, _)| k.code()).unwrap_or_default(),
        dir: sort.map(|(_, d)| d.code()).unwrap_or_default(),
        sort_q: sort_q(sort),
        heads,
        exp_fact: money(r.expense_fact),
        exp_plan: money(r.expense_planned),
        exp_total: money(exp_total),
        inc_fact: money(r.income_fact),
        inc_plan: money(r.income_planned),
        inc_total: money(inc_total),
        net_negative: net < Decimal::ZERO,
        net: money(net),
        fx: if r.fx_result.is_zero() { String::new() } else { money(r.fx_result) },
        fx_negative: r.fx_result < Decimal::ZERO,
        accounts: r
            .accounts
            .iter()
            .map(|a| {
                let v = if forecast { a.forecast } else { a.balance };
                (a.title.clone(), money(v), a.currency.clone(), v < Decimal::ZERO)
            })
            .collect(),
        upcoming,
        missing_rates: r.missing_rates.join(", "),
        base: r.base_currency.clone(),
        expenses: expenses.into_iter().map(|x| row_view(lang, &cur, x)).collect(),
        incomes: r.incomes.into_iter().map(|x| row_view(lang, &cur, x)).collect(),
        page,
    })
}
