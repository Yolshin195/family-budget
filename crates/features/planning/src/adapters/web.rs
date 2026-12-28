//! Входящий адаптер: календарь платежей и плановые операции.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Extension, Form, Router};
use chrono::{Datelike, Days, Months, NaiveDate};
use kernel::error::AppError;
use kernel::i18n::{Lang, month_name, weekdays};
use kernel::web::{
    Choice, Flash, PageCtx, PageError, PageResult, money_in, parse_money, render, see_other_flash, url_encode,
};
use rust_decimal::Decimal;
use serde::Deserialize;
use uuid::Uuid;

use crate::domain::Due;
use crate::dto::{OccurrenceDto, PlanDto, PlanInput, TrashedPlanDto};
use crate::ports::PersonInfo;
use crate::service::PlanningService;

type Svc = State<Arc<PlanningService>>;

pub fn router(service: Arc<PlanningService>) -> Router {
    Router::new()
        .route("/", get(calendar))
        .route("/occurrence/{plan}/{date}", get(occurrence))
        .route("/occurrence/{plan}/{date}/skip", post(skip))
        .route("/occurrence/{plan}/{date}/unskip", post(unskip))
        .route("/plans", get(plans))
        .route("/plans/mark", post(mark))
        .route("/plans/trash", get(trash))
        .route("/plans/new", get(new_form).post(create))
        .route("/plans/{id}/edit", get(edit_form).post(update))
        .route("/plans/{id}/delete", post(delete))
        .route("/plans/{id}/restore", post(restore))
        .with_state(service)
}

fn ctx(page: PageCtx) -> PageCtx {
    page.for_feature(crate::NAME, crate::i18n::dict)
}

/// Вложенная страница: хлебные крошки «Календарь → …».
fn nested(page: PageCtx, plans: bool) -> PageCtx {
    let page = ctx(page);
    let cal = page.t("title");
    let page = page.crumb(cal, "/planning");
    if plans {
        let p = page.t("plans");
        page.crumb(p, "/planning/plans")
    } else {
        page
    }
}

/// Строка словаря фичи (для тостов до привязки контекста к фиче).
fn tr(page: &PageCtx, key: &str) -> String {
    kernel::i18n::t(page.lang, Some(crate::i18n::dict), key)
}

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

fn ym(d: NaiveDate) -> String {
    format!("{}-{:02}", d.year(), d.month())
}

fn month_start(s: &str) -> NaiveDate {
    let t = today();
    NaiveDate::parse_from_str(&format!("{s}-01"), "%Y-%m-%d").unwrap_or_else(|_| t.with_day(1).unwrap_or(t))
}

/// Ссылка «Оплатил»: форма транзакции, заполненная из плана (у перевода — форма перевода; сумму
/// зачисления при обмене валют вводят при оплате). `person` — для кого, если человек не в архиве.
fn pay_href(o: &OccurrenceDto, person: Option<&str>, lang: Lang, back: &str) -> String {
    let (desc, desc_lang) = o.plan.title_with_lang(lang);
    let target = match (&o.plan.to_account_code, &o.plan.category_code) {
        (Some(to), _) => format!("to_account={}", url_encode(to)),
        (None, Some(c)) => format!("category={}", url_encode(c)),
        (None, None) => String::new(),
    };
    format!(
        "/transactions/new?plan_id={}&plan_date={}&account={}&{target}&amount={}&kind={}&desc={}&desc_lang={}&for={}&back={}",
        o.plan.id,
        o.date,
        url_encode(&o.plan.account_code),
        o.plan.amount.normalize(),
        o.plan.tx_kind,
        url_encode(&desc),
        desc_lang.upper(),
        url_encode(person.unwrap_or_default()),
        url_encode(back)
    )
}

/// Куда идут деньги плана: категория или «→ счёт зачисления».
fn target(plan: &PlanDto, categories: &HashMap<String, String>, accounts: &HashMap<String, String>) -> String {
    match (&plan.to_account_code, &plan.category_code) {
        (Some(to), _) => format!("→ {}", accounts.get(to).cloned().unwrap_or_else(|| to.clone())),
        (None, Some(c)) => categories.get(c).cloned().unwrap_or_else(|| c.clone()),
        (None, None) => String::new(),
    }
}

// ---------------------------------------------------------------- календарь

#[derive(Clone)]
struct OccView {
    href: String,
    title: String,
    amount: String,
    /// Валюта суммы (валюта счёта).
    currency: String,
    /// «≈ сумма» в базовой валюте — только если валюта счёта не базовая.
    approx: String,
    status: String,
    is_expense: bool,
    is_transfer: bool,
}

struct DayCell {
    day: u32,
    in_month: bool,
    is_today: bool,
    items: Vec<OccView>,
}

/// День со вхождениями — для списка на телефоне.
struct AgendaDay {
    label: String,
    is_today: bool,
    items: Vec<OccView>,
}

#[derive(Template)]
#[template(path = "planning/calendar.html")]
struct CalendarPage {
    page: PageCtx,
    month_title: String,
    prev: String,
    next: String,
    this_month: String,
    weekdays: [&'static str; 7],
    weeks: Vec<Vec<DayCell>>,
    agenda: Vec<AgendaDay>,
    still_to_pay: String,
    paid: String,
    income: String,
    overdue: usize,
    base: String,
    /// Валюты без курса к базовой — их суммы не вошли в итоги месяца.
    missing_rates: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct MonthQuery {
    month: String,
}

async fn calendar(State(svc): Svc, Extension(page): Extension<PageCtx>, Query(q): Query<MonthQuery>) -> PageResult {
    let lang = page.lang;
    let first = month_start(&q.month);
    let last = first.checked_add_months(Months::new(1)).and_then(|d| d.pred_opt()).unwrap_or(first);
    // Сетка с понедельника по воскресенье, захватывая края соседних месяцев.
    let grid_from = first - Days::new(first.weekday().num_days_from_monday() as u64);
    let grid_to = last + Days::new(6 - last.weekday().num_days_from_monday() as u64);
    let t = today();
    let occ = svc.occurrences(page.session.project_id, grid_from, grid_to, t).await?;
    let fx = svc.to_base(page.session.project_id, &page.session.base_currency).await?;
    let mut missing = BTreeSet::new();
    // Итоги — в базовой валюте по курсу на дату вхождения, как в «Обзоре». Без курса сумма в итоги не
    // входит (этап 0, Ц3): у самого платежа видна сумма в его валюте.
    let mut to_base = |cur: &str, amount: Decimal, date: NaiveDate| {
        let v = fx.convert(cur, amount, date);
        if v.is_none() {
            missing.insert(cur.to_string());
        }
        v
    };

    let (mut to_pay, mut paid, mut income, mut overdue) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, 0);
    let mut by_day: HashMap<NaiveDate, Vec<OccView>> = HashMap::new();
    let back = format!("/planning?month={}", ym(first));
    for o in &occ {
        let in_month = o.date >= first && o.date <= last;
        // Плановый перевод не расход и не доход: в сводке месяца только как просроченный.
        let (amount, currency) = o.shown_amount();
        let converted = to_base(currency, amount, o.date);
        let in_base = converted.unwrap_or_default();
        if in_month && o.plan.is_transfer() {
            if o.status == "OVERDUE" {
                overdue += 1;
            }
        } else if in_month {
            match (o.plan.is_expense(), o.is_open(), o.status.as_str()) {
                (true, true, s) => {
                    to_pay += in_base;
                    if s == "OVERDUE" {
                        overdue += 1;
                    }
                }
                (true, false, "PAID") => paid += in_base,
                (false, true, _) | (false, false, "PAID") => income += in_base,
                _ => {}
            }
        }
        by_day.entry(o.date).or_default().push(OccView {
            href: format!("/planning/occurrence/{}/{}?back={}", o.plan.id, o.date, url_encode(&back)),
            title: o.plan.title(lang).to_string(),
            amount: money_in(lang, amount),
            approx: match converted {
                Some(v) if currency != fx.base() => money_in(lang, v),
                _ => String::new(),
            },
            currency: currency.to_string(),
            status: o.status.clone(),
            is_expense: o.plan.is_expense(),
            is_transfer: o.plan.is_transfer(),
        });
    }
    let mut weeks = Vec::new();
    let mut agenda = Vec::new();
    let mut d = grid_from;
    while d <= grid_to {
        let mut week = Vec::with_capacity(7);
        for _ in 0..7 {
            let items = by_day.remove(&d).unwrap_or_default();
            let in_month = d.month() == first.month();
            if in_month && !items.is_empty() {
                let wd = weekdays(lang)[d.weekday().num_days_from_monday() as usize];
                agenda.push(AgendaDay {
                    label: format!("{wd}, {}", page.date(&d)),
                    is_today: d == t,
                    items: items.clone(),
                });
            }
            week.push(DayCell { day: d.day(), in_month, is_today: d == t, items });
            d = d.succ_opt().unwrap_or(d);
        }
        weeks.push(week);
    }
    render(&CalendarPage {
        month_title: format!("{} {}", month_name(lang, first.month()), first.year()),
        prev: ym(first.checked_sub_months(Months::new(1)).unwrap_or(first)),
        next: ym(first.checked_add_months(Months::new(1)).unwrap_or(first)),
        this_month: ym(t),
        weekdays: weekdays(lang),
        weeks,
        agenda,
        still_to_pay: money_in(lang, to_pay),
        paid: money_in(lang, paid),
        income: money_in(lang, income),
        overdue,
        base: fx.base().to_string(),
        missing_rates: missing.into_iter().collect::<Vec<_>>().join(", "),
        page: ctx(page),
    })
}

// ---------------------------------------------------------------- вхождение

#[derive(Template)]
#[template(path = "planning/occurrence.html")]
struct OccurrencePage {
    page: PageCtx,
    o: OccurrenceDto,
    category: String,
    /// Для кого; пусто — «Для всех».
    person: String,
    pay_href: String,
    back: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct BackQuery {
    back: String,
}

fn safe_back(back: &str) -> String {
    if back.starts_with("/planning") { back.to_string() } else { "/planning".to_string() }
}

async fn occurrence(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path((plan, date)): Path<(Uuid, NaiveDate)>,
    Query(q): Query<BackQuery>,
) -> PageResult {
    let p = page.session.project_id;
    let o = svc.occurrence(p, plan, date, today()).await?;
    let titles: HashMap<String, String> = svc.category_titles(p, page.lang).await?.into_iter().collect();
    let accounts: HashMap<String, String> =
        svc.account_choices(p, page.lang).await?.into_iter().map(|a| (a.code, a.label)).collect();
    let person = match &o.plan.for_person_code {
        Some(code) => svc.people(p, page.lang).await?.into_iter().find(|x| x.code == *code),
        None => None,
    };
    let usable = person.as_ref().filter(|x| !x.archived).map(|x| x.code.as_str());
    let back = safe_back(&q.back);
    render(&OccurrencePage {
        category: target(&o.plan, &titles, &accounts),
        pay_href: pay_href(&o, usable, page.lang, &back),
        person: person.map(|x| x.title).unwrap_or_default(),
        o,
        back,
        page: nested(page, false),
    })
}

/// «Пропустить»: без транзакции, тост с «Отменить» (снять пропуск).
async fn skip(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path((plan, date)): Path<(Uuid, NaiveDate)>,
    Form(q): Form<BackQuery>,
) -> PageResult {
    let s = page.session.scope();
    svc.skip(s.project_id, s.user_id, plan, date).await?;
    let back = safe_back(&q.back);
    let undo = format!("/planning/occurrence/{plan}/{date}/unskip?back={}", url_encode(&back));
    Ok(see_other_flash(&page.config, &back, Flash::with_undo(tr(&page, "skipped_toast"), undo)))
}

async fn unskip(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path((plan, date)): Path<(Uuid, NaiveDate)>,
    Query(q): Query<BackQuery>,
    Form(f): Form<BackQuery>,
) -> PageResult {
    svc.unskip(page.session.project_id, plan, date).await?;
    let back = if f.back.is_empty() { safe_back(&q.back) } else { safe_back(&f.back) };
    Ok(see_other_flash(&page.config, &back, Flash::ok(tr(&page, "unskipped_toast"))))
}

// ---------------------------------------------------------------- планы

/// Кто в выборе «Для кого»: код и подпись («Для себя» — запись того, кто смотрит).
struct PersonChoice {
    code: String,
    label: String,
}

/// Люди для выбора: «Для себя» первым, затем остальные по имени; `keep` — код, который показывается и из архива.
fn person_choices(people: &[PersonInfo], me: Uuid, me_label: &str, keep: &str) -> Vec<PersonChoice> {
    let mut out: Vec<(bool, PersonChoice)> = people
        .iter()
        .filter(|p| !p.archived || p.code == keep)
        .map(|p| {
            let mine = p.user_id == Some(me);
            let label = if mine { me_label.to_string() } else { p.title.clone() };
            (!mine, PersonChoice { code: p.code.clone(), label })
        })
        .collect();
    out.sort_by_key(|a| (a.0, a.1.label.to_lowercase()));
    out.into_iter().map(|x| x.1).collect()
}

/// «Для кого» показывается, когда есть из кого выбирать: людей больше одного или план уже чей-то.
fn has_people<'a>(people: &[PersonInfo], mut plans: impl Iterator<Item = &'a PlanDto>) -> bool {
    people.iter().filter(|p| !p.archived).count() > 1 || plans.any(|p| p.for_person_code.is_some())
}

/// Чей план: имя или «Общий».
fn person_name(people: &[PersonInfo], plan: &PlanDto, shared: &str) -> String {
    let Some(code) = &plan.for_person_code else { return shared.to_string() };
    people.iter().find(|p| p.code == *code).map_or_else(|| code.clone(), |p| p.title.clone())
}

/// Фильтр «Мои» в адресе списка.
const MINE: &str = "me";

/// Кого выбрали в фильтре: `me` — того, кто смотрит, иначе код человека. `None` — «Все» (и незнакомый код).
fn selected_person<'a>(people: &'a [PersonInfo], page: &PageCtx, filter: &str) -> Option<&'a PersonInfo> {
    match filter.trim() {
        "" => None,
        MINE => people.iter().find(|p| p.user_id == Some(page.session.user_id)),
        code => people.iter().find(|p| p.code.eq_ignore_ascii_case(code)),
    }
}

/// Адрес списка планов с его фильтром; `mark` — режим отметки.
fn plans_href(filter: &str, mark: bool) -> String {
    let mut q = Vec::new();
    if !filter.trim().is_empty() {
        q.push(format!("for={}", url_encode(filter.trim())));
    }
    if mark {
        q.push("mark=1".to_string());
    }
    if q.is_empty() { "/planning/plans".into() } else { format!("/planning/plans?{}", q.join("&")) }
}

/// Кнопка фильтра.
struct Chip {
    label: String,
    href: String,
    on: bool,
}

/// Строка списка планов.
struct PlanRow {
    p: PlanDto,
    /// «Анна · Жильё · каждый месяц».
    note: String,
    amount: String,
    currency: String,
    /// Ближайшая дата; у остановленного — пусто.
    due: String,
    overdue: bool,
}

/// Группа списка: расходы, доходы или переводы.
struct PlanGroup {
    title: String,
    rows: Vec<PlanRow>,
}

#[derive(Template)]
#[template(path = "planning/plans.html")]
struct PlansPage {
    page: PageCtx,
    chips: Vec<Chip>,
    groups: Vec<PlanGroup>,
    /// Планов в списке с учётом фильтра.
    count: usize,
    /// Планы есть, но под фильтр ни один не попал.
    filtered_out: bool,
    trash: usize,
    /// Кого можно указать в «Отметить, для кого»; пусто — отмечать не из кого.
    people: Vec<PersonChoice>,
    /// Режим отметки: у строк — флажки.
    marking: bool,
    /// Хвост адресов с фильтром: «?for=…» или пусто.
    query: String,
    list_href: String,
    mark_href: String,
}

/// Список планов: фильтр по человеку и режим отметки.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct PlansQuery {
    #[serde(rename = "for")]
    for_person: String,
    mark: String,
}

async fn plans(State(svc): Svc, Extension(page): Extension<PageCtx>, Query(q): Query<PlansQuery>) -> PageResult {
    let p = page.session.project_id;
    let titles: HashMap<String, String> = svc.category_titles(p, page.lang).await?.into_iter().collect();
    let accounts: HashMap<String, String> =
        svc.account_choices(p, page.lang).await?.into_iter().map(|a| (a.code, a.label)).collect();
    let currencies = svc.account_currencies(p).await?;
    let due = svc.due(p, today()).await?;
    let people = svc.people(p, page.lang).await?;
    let all = svc.list(p).await?;

    let named = has_people(&people, all.iter());
    let selected = selected_person(&people, &page, &q.for_person).filter(|_| named);
    let filter = if selected.is_some() { q.for_person.trim() } else { "" };
    let mut chips = Vec::new();
    if named {
        let mut chip =
            |label: String, key: &str, on: bool| chips.push(Chip { label, href: plans_href(key, false), on });
        let me = page.session.user_id;
        chip(tr(&page, "filter_all"), "", selected.is_none());
        if let Some(mine) = people.iter().find(|x| x.user_id == Some(me)) {
            chip(tr(&page, "filter_mine"), MINE, selected == Some(mine));
        }
        // Человек из архива остаётся в фильтре, пока за ним есть планы.
        let used = |x: &PersonInfo| all.iter().any(|p| p.for_person_code.as_deref() == Some(x.code.as_str()));
        let mut others: Vec<&PersonInfo> =
            people.iter().filter(|x| x.user_id != Some(me) && (!x.archived || used(x))).collect();
        others.sort_by_key(|x| x.title.to_lowercase());
        for x in others {
            chip(x.title.clone(), &x.code, selected == Some(x));
        }
    }

    let shared = tr(&page, "shared");
    let total = all.len();
    let mut groups: Vec<PlanGroup> = Vec::new();
    let mut count = 0;
    let rows: Vec<PlanDto> = all
        .into_iter()
        .filter(|x| selected.is_none_or(|s| x.for_person_code.as_deref() == Some(s.code.as_str())))
        .collect();
    for (kind, title) in [("EXPENSE", "group_expense"), ("INCOME", "group_income"), ("TRANSFER", "group_transfer")] {
        let mut list: Vec<(bool, Option<NaiveDate>, PlanRow)> = Vec::new();
        for x in rows.iter().filter(|x| x.tx_kind == kind) {
            let mut repeat = tr(&page, &x.recurrence).to_lowercase();
            if x.interval > 1 {
                repeat = format!("{repeat} × {}", x.interval);
            }
            let person = if named { person_name(&people, x, &shared) } else { String::new() };
            let note = [person, target(x, &titles, &accounts), repeat];
            let (date, text, overdue) = match due.get(&x.id) {
                _ if !x.active => (None, String::new(), false),
                Some(Due::Overdue(d)) => (Some(*d), tr(&page, "overdue_on").replace("{date}", &page.date(d)), true),
                Some(Due::Next(d)) => (Some(*d), page.date(d), false),
                None => (None, tr(&page, "finished"), false),
            };
            let row = PlanRow {
                note: note.into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" · "),
                amount: money_in(page.lang, x.amount),
                currency: currencies.get(&x.account_code).cloned().unwrap_or_default(),
                due: text,
                overdue,
                p: x.clone(),
            };
            list.push((!x.active, date, row));
        }
        // Ближайшие — сверху; без даты и остановленные — внизу.
        list.sort_by_key(|(stopped, date, row)| (*stopped, date.is_none(), *date, row.p.name.to_lowercase()));
        count += list.len();
        if !list.is_empty() {
            groups.push(PlanGroup { title: tr(&page, title), rows: list.into_iter().map(|x| x.2).collect() });
        }
    }

    let choices = if named && page.can_write() {
        person_choices(&people, page.session.user_id, &tr(&page, "for_me"), "")
    } else {
        Vec::new()
    };
    let list_href = plans_href(filter, false);
    render(&PlansPage {
        filtered_out: count == 0 && total > 0,
        count,
        groups,
        chips,
        trash: svc.trashed(p).await?.len(),
        marking: q.mark == "1" && !choices.is_empty() && count > 0,
        people: choices,
        query: list_href.strip_prefix("/planning/plans").unwrap_or_default().to_string(),
        mark_href: plans_href(filter, true),
        list_href,
        page: nested(page, false),
    })
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct MarkForm {
    plan: Vec<Uuid>,
    for_person_code: String,
    back: String,
}

/// «Отметить, для кого» — сразу несколько планов.
async fn mark(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    axum_extra::extract::Form(f): axum_extra::extract::Form<MarkForm>,
) -> PageResult {
    let back = safe_back(&f.back);
    if f.plan.is_empty() {
        return Ok(see_other_flash(&page.config, &back, Flash::error(tr(&page, "mark_none"))));
    }
    let n = svc.assign(page.session.project_id, &f.plan, &f.for_person_code).await?;
    let text = tr(&page, "marked_toast").replace("{n}", &n.to_string());
    Ok(see_other_flash(&page.config, &back, Flash::ok(text)))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct PlanForm {
    name: String,
    name_lang: String,
    name_ru: String,
    name_en: String,
    name_th: String,
    tx_kind: String,
    account_code: String,
    category_code: String,
    to_account_code: String,
    amount: String,
    recurrence: String,
    interval: String,
    start_on: String,
    end_on: String,
    active: String,
    /// Для кого: пусто — «Для всех»; поля нет (`None`) — выбирать не из кого, и получатель не меняется.
    for_person_code: Option<String>,
}

#[derive(Template)]
#[template(path = "planning/plan_form.html")]
struct PlanFormPage {
    page: PageCtx,
    id: Option<Uuid>,
    f: PlanForm,
    recurrences: &'static [&'static str],
    accounts: Vec<Choice>,
    categories: Vec<Choice>,
    people: Vec<PersonChoice>,
    /// Список планов, с которого пришли (с его фильтром).
    back: String,
    error: Option<String>,
}

impl PlanFormPage {
    fn for_person(&self) -> &str {
        self.f.for_person_code.as_deref().unwrap_or_default()
    }

    /// Хвост адреса с фильтром списка — для «Удалить».
    fn query(&self) -> &str {
        self.back.strip_prefix("/planning/plans").unwrap_or_default()
    }

    /// Выбор «Для кого» нужен, когда есть из кого выбирать.
    fn choose_person(&self) -> bool {
        self.people.len() > 1 || !self.for_person().is_empty()
    }
}

fn opt(v: &str) -> Option<String> {
    Some(v.trim().to_string()).filter(|v| !v.is_empty())
}

impl PlanForm {
    fn to_input(&self) -> Result<PlanInput, AppError> {
        let v = AppError::Validation;
        Ok(PlanInput {
            name: self.name.clone(),
            name_lang: self.name_lang.clone(),
            name_ru: opt(&self.name_ru),
            name_en: opt(&self.name_en),
            name_th: opt(&self.name_th),
            tx_kind: self.tx_kind.clone(),
            account_code: self.account_code.clone(),
            category_code: if self.tx_kind == "TRANSFER" { None } else { opt(&self.category_code) },
            to_account_code: if self.tx_kind == "TRANSFER" { opt(&self.to_account_code) } else { None },
            amount: parse_money("amount", &self.amount).map_err(v)?,
            recurrence: self.recurrence.clone(),
            interval: self.interval.trim().parse().map_err(|_| v("interval: целое число ≥ 1".into()))?,
            start_on: self.start_on.parse().map_err(|_| v("start_on: неверная дата".into()))?,
            end_on: opt(&self.end_on).map(|s| s.parse()).transpose().map_err(|_| v("end_on: неверная дата".into()))?,
            active: self.active == "on" || self.active == "true",
            for_person_code: self.for_person_code.clone(),
        })
    }

    fn from_dto(p: PlanDto) -> Self {
        Self {
            name: p.name,
            name_lang: p.name_lang,
            name_ru: p.name_ru.unwrap_or_default(),
            name_en: p.name_en.unwrap_or_default(),
            name_th: p.name_th.unwrap_or_default(),
            tx_kind: p.tx_kind,
            account_code: p.account_code,
            category_code: p.category_code.unwrap_or_default(),
            to_account_code: p.to_account_code.unwrap_or_default(),
            amount: p.amount.normalize().to_string(),
            recurrence: p.recurrence,
            interval: p.interval.to_string(),
            start_on: p.start_on.to_string(),
            end_on: p.end_on.map(|d| d.to_string()).unwrap_or_default(),
            active: if p.active { "on".into() } else { String::new() },
            for_person_code: Some(p.for_person_code.unwrap_or_default()),
        }
    }
}

async fn form_page(
    svc: &PlanningService,
    page: PageCtx,
    id: Option<Uuid>,
    f: PlanForm,
    back: String,
    error: Option<String>,
) -> PageResult {
    let p = page.session.project_id;
    let people = person_choices(
        &svc.people(p, page.lang).await?,
        page.session.user_id,
        &tr(&page, "for_me"),
        f.for_person_code.as_deref().unwrap_or_default(),
    );
    let accounts = svc.account_choices(p, page.lang).await?;
    let categories = svc.category_choices(p, page.lang).await?;
    render(&PlanFormPage {
        page: nested(page, true),
        id,
        f,
        recurrences: crate::domain::Recurrence::VALUES,
        accounts,
        categories,
        people,
        back,
        error,
    })
}

async fn new_form(State(svc): Svc, Extension(page): Extension<PageCtx>, Query(q): Query<PlansQuery>) -> PageResult {
    let f = PlanForm {
        name_lang: page.lang.upper().into(),
        tx_kind: "EXPENSE".into(),
        recurrence: "MONTHLY".into(),
        interval: "1".into(),
        start_on: today().to_string(),
        active: "on".into(),
        // «Добавить» из списка с фильтром по человеку: новый план — сразу для него.
        for_person_code: selected_person(&svc.people(page.session.project_id, page.lang).await?, &page, &q.for_person)
            .map(|p| p.code.clone()),
        ..Default::default()
    };
    form_page(&svc, page, None, f, plans_href(&q.for_person, false), None).await
}

async fn create(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Query(q): Query<PlansQuery>,
    Form(f): Form<PlanForm>,
) -> PageResult {
    let s = page.session.scope();
    let back = plans_href(&q.for_person, false);
    let result = async { svc.create(s.project_id, s.user_id, f.to_input()?).await }.await;
    match result {
        Ok(_) => Ok(see_other_flash(&page.config, &back, Flash::ok(page.t("toast.saved")))),
        Err(AppError::Validation(m) | AppError::Conflict(m)) => form_page(&svc, page, None, f, back, Some(m)).await,
        Err(e) => Err(PageError(e)),
    }
}

async fn edit_form(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path(id): Path<Uuid>,
    Query(q): Query<PlansQuery>,
) -> PageResult {
    let p = svc.get(page.session.project_id, id).await?;
    form_page(&svc, page, Some(id), PlanForm::from_dto(p), plans_href(&q.for_person, false), None).await
}

async fn update(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path(id): Path<Uuid>,
    Query(q): Query<PlansQuery>,
    Form(f): Form<PlanForm>,
) -> PageResult {
    let p = page.session.project_id;
    let back = plans_href(&q.for_person, false);
    let result = async { svc.update(p, id, f.to_input()?).await }.await;
    match result {
        // Сменили правило дат при прошедших вхождениях: план продолжен новым (этап 0, Ц4).
        Ok(next) if next.id != id => {
            let from = page.date(&next.effective_from.unwrap_or(next.start_on));
            Ok(see_other_flash(&page.config, &back, Flash::ok(tr(&page, "series_toast").replace("{date}", &from))))
        }
        Ok(_) => Ok(see_other_flash(&page.config, &back, Flash::ok(page.t("toast.saved")))),
        Err(AppError::Validation(m) | AppError::Conflict(m)) => form_page(&svc, page, Some(id), f, back, Some(m)).await,
        Err(e) => Err(PageError(e)),
    }
}

/// Удаление плана без «Вы уверены?»: он уходит в корзину, в тосте — «Отменить».
async fn delete(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path(id): Path<Uuid>,
    Query(q): Query<PlansQuery>,
) -> PageResult {
    let s = page.session.scope();
    svc.delete(s.project_id, s.user_id, id).await?;
    let back = plans_href(&q.for_person, false);
    let undo = format!("/planning/plans/{id}/restore?back={}", url_encode(&back));
    Ok(see_other_flash(&page.config, &back, Flash::with_undo(tr(&page, "trashed_toast"), undo)))
}

// ---------------------------------------------------------------- корзина

/// План в корзине для страницы.
struct TrashView {
    t: TrashedPlanDto,
    /// «Общий» или имя; пусто — показывать незачем.
    person: String,
    /// «удалён 28.12.2026, Анна».
    note: String,
}

#[derive(Template)]
#[template(path = "planning/trash.html")]
struct TrashPage {
    page: PageCtx,
    plans: Vec<TrashView>,
}

async fn trash(State(svc): Svc, Extension(page): Extension<PageCtx>) -> PageResult {
    let p = page.session.project_id;
    let people = svc.people(p, page.lang).await?;
    let list = svc.trashed(p).await?;
    let named = has_people(&people, list.iter().map(|t| &t.plan));
    let shared = tr(&page, "shared");
    let plans = list
        .into_iter()
        .map(|t| {
            let day = t.deleted_at.with_timezone(&chrono::Local).date_naive();
            let mut note = tr(&page, "deleted_on").replace("{date}", &page.date(&day));
            if let Some(by) = t.deleted_by.filter(|_| page.session.members.len() > 1) {
                note = format!("{note}, {}", page.session.member_name(&by));
            }
            let person = if named { person_name(&people, &t.plan, &shared) } else { String::new() };
            TrashView { t, person, note }
        })
        .collect();
    render(&TrashPage { page: nested(page, true), plans })
}

/// «Вернуть» из корзины и «Отменить» в тосте после удаления.
async fn restore(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path(id): Path<Uuid>,
    Query(q): Query<BackQuery>,
) -> PageResult {
    let flash = match svc.restore(page.session.project_id, id).await {
        Ok(()) => Flash::ok(page.t("toast.restored")),
        // Уже вернули — в другой вкладке или другой участник.
        Err(AppError::NotFound(_)) => Flash::error(tr(&page, "not_in_trash")),
        Err(e) => return Err(PageError(e)),
    };
    let back = if q.back.is_empty() { "/planning/plans/trash".to_string() } else { safe_back(&q.back) };
    Ok(see_other_flash(&page.config, &back, flash))
}
