//! Входящий адаптер: экран «Кредиты».

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Extension, Router};
use axum_extra::extract::Form;
use chrono::{Datelike, Months, NaiveDate};
use kernel::error::AppError;
use kernel::i18n::{Lang, month_name};
use kernel::web::{Choice, Flash, PageCtx, PageError, PageResult, parse_money, render, see_other_flash, url_encode};
use rust_decimal::Decimal;
use serde::Deserialize;
use uuid::Uuid;

use super::web::{
    Chip, PersonChoice, has_people, opt, pay_href, person_chips, person_choices, person_name, selected_person, today,
    tr,
};
use crate::dto::OccurrenceDto;
use crate::loan::{LoanKind, months_later};
use crate::loans::{LoanInput, LoanView, problem};
use crate::ports::PersonInfo;
use crate::service::PlanningService;

type Svc = State<Arc<PlanningService>>;

pub fn router(service: Arc<PlanningService>) -> Router {
    Router::new()
        .route("/", get(list))
        .route("/new", get(new_form).post(create))
        .route("/{id}", get(show))
        .route("/{id}/edit", get(edit_form).post(update))
        .route("/{id}/delete", post(delete))
        .route("/{id}/amount/{date}", get(amount_form).post(set_amount))
        .route("/{id}/debt", get(debt_form).post(set_debt))
        .route("/{id}/close", get(close_form).post(close))
        .route("/{id}/reopen", post(reopen))
        .with_state(service)
}

fn ctx(page: PageCtx) -> PageCtx {
    page.for_feature(crate::LOANS, crate::i18n::dict)
}

/// Вложенная страница: «Кредиты → …», а у шагов — и сам кредит.
fn nested(page: PageCtx, loan: Option<&LoanView>) -> PageCtx {
    let page = ctx(page);
    let title = page.t("loan.title");
    let page = page.crumb(title, "/loans");
    match loan {
        Some(v) => {
            let name = v.plan.title(page.lang).to_string();
            page.crumb(name, loan_href(v.loan.id))
        }
        None => page,
    }
}

fn loan_href(id: Uuid) -> String {
    format!("/loans/{id}")
}

fn list_href(filter: &str) -> String {
    match filter.trim() {
        "" => "/loans".into(),
        f => format!("/loans?for={}", url_encode(f)),
    }
}

/// «Для кого» — код человека, которого можно подставить в операцию (не из архива).
fn usable<'a>(people: &'a [PersonInfo], code: Option<&str>) -> Option<&'a str> {
    people.iter().find(|p| Some(p.code.as_str()) == code && !p.archived).map(|p| p.code.as_str())
}

/// Ошибка, которую показывает сама форма; остальное — страница ошибки.
fn form_text(e: AppError) -> Result<String, PageError> {
    match e {
        e @ (AppError::Validation(_) | AppError::Conflict(_) | AppError::Invalid(_)) => Ok(e.public_message()),
        e => Err(PageError(e)),
    }
}

// ---------------------------------------------------------------- список

/// Сумма с подписью под ней.
struct Big {
    amount: Decimal,
    note: String,
}

/// Карточка кредита в списке.
struct Card {
    v: LoanView,
    /// «Общий» или имя; пусто — показывать незачем.
    person: String,
    kind: String,
    /// Долг карты ещё не вписан.
    no_debt: bool,
    big: Vec<Big>,
    bar: Option<Bar>,
    next: Option<NextView>,
}

/// «Оплачено 8 из 24».
struct Bar {
    paid: usize,
    total: usize,
}

impl Bar {
    fn of(v: &LoanView) -> Option<Self> {
        Some(Self { paid: v.paid().count(), total: v.total() }).filter(|b| !v.endless() && b.total > 0)
    }

    /// Ширина полосы, %: первый платёж уже заметен.
    fn width(&self) -> usize {
        if self.paid == 0 { 0 } else { (self.paid * 100 / self.total).max(2) }
    }
}

/// Ближайший платёж.
struct NextView {
    amount: Decimal,
    date: NaiveDate,
    late: bool,
    pay: String,
    /// Адрес «Пропустить».
    skip: String,
}

impl NextView {
    fn of(o: &OccurrenceDto, people: &[PersonInfo], lang: Lang, back: &str) -> Self {
        Self {
            amount: o.plan.amount,
            date: o.date,
            late: o.status == "OVERDUE",
            pay: pay_href(o, usable(people, o.plan.for_person_code.as_deref()), lang, back),
            skip: format!("/planning/occurrence/{}/{}/skip", o.plan.id, o.date),
        }
    }
}

/// Итоги над списком — в базовой валюте.
struct Totals {
    month: String,
    to_pay: Decimal,
    late: usize,
    next_month: String,
    next_sum: Decimal,
    next_count: usize,
    left: Decimal,
    /// Есть кредиты без срока: в «осталось» их нет.
    endless: bool,
}

#[derive(Template)]
#[template(path = "loans/list.html")]
struct ListPage {
    page: PageCtx,
    chips: Vec<Chip>,
    totals: Totals,
    cards: Vec<Card>,
    closed: Vec<Card>,
    /// Кредиты есть, но под фильтр ни один не попал.
    filtered_out: bool,
    /// Хвост адреса с фильтром.
    query: String,
    missing_rates: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ListQuery {
    #[serde(rename = "for")]
    for_person: String,
    kind: String,
}

fn card(page: &PageCtx, people: &[PersonInfo], named: bool, v: LoanView, back: &str) -> Card {
    let debt = v
        .loan
        .debt
        .zip(v.loan.debt_on)
        .map(|(amount, on)| Big { amount, note: tr(page, "loan.debt_on").replace("{date}", &page.date(&on)) });
    let mut big = Vec::new();
    let is_card = v.loan.kind == LoanKind::Card;
    if !is_card {
        big.push(if v.endless() {
            Big { amount: v.next().map_or(v.plan.amount, |o| o.plan.amount), note: tr(page, "loan.monthly") }
        } else {
            let left = v.open().count();
            let note = match v.last_on().filter(|_| left > 0) {
                Some(last) => {
                    tr(page, "loan.left_until").replace("{n}", &left.to_string()).replace("{date}", &page.date(&last))
                }
                None => tr(page, "loan.all_paid_short"),
            };
            Big { amount: v.left(), note }
        });
    }
    Card {
        person: if named { person_name(people, &v.plan, &tr(page, "shared")) } else { String::new() },
        kind: tr(page, v.loan.kind.as_str()),
        no_debt: is_card && debt.is_none(),
        big: big.into_iter().chain(debt).collect(),
        bar: Bar::of(&v),
        next: v.next().map(|o| NextView::of(o, people, page.lang, back)),
        v,
    }
}

async fn list(State(svc): Svc, Extension(page): Extension<PageCtx>, Query(q): Query<ListQuery>) -> PageResult {
    let p = page.session.project_id;
    let t = today();
    let people = svc.people(p, page.lang).await?;
    let all = svc.loans(p, t).await?;
    let fx = svc.to_base(p, &page.session.base_currency).await?;

    let named = has_people(&people, all.iter().map(|v| &v.plan));
    let selected = selected_person(&people, &page, &q.for_person).filter(|_| named);
    let filter = if selected.is_some() { q.for_person.trim() } else { "" };
    let used = |code: &str| all.iter().any(|v| v.plan.for_person_code.as_deref() == Some(code));
    let chips =
        if named && !all.is_empty() { person_chips(&people, &page, selected, used, list_href) } else { Vec::new() };
    let total = all.len();
    let code = selected.map(|s| s.code.clone());
    let shown: Vec<LoanView> = all.into_iter().filter(|v| code.is_none() || v.plan.for_person_code == code).collect();

    let first = t.with_day(1).unwrap_or(t);
    let next = first.checked_add_months(Months::new(1)).unwrap_or(first);
    let after = first.checked_add_months(Months::new(2)).unwrap_or(next);
    let title = |d: NaiveDate| month_name(page.lang, d.month()).to_string();
    let mut totals = Totals {
        month: title(first),
        to_pay: Decimal::ZERO,
        late: 0,
        next_month: title(next),
        next_sum: Decimal::ZERO,
        next_count: 0,
        left: Decimal::ZERO,
        endless: false,
    };
    let mut missing = BTreeSet::new();
    for v in &shown {
        totals.endless |= v.endless() && !v.closed();
        for o in v.open() {
            // Без курса сумма в итоги не входит, как в календаре.
            let Some(amount) = fx.convert(&v.currency, o.plan.amount, o.date) else {
                missing.insert(v.currency.clone());
                continue;
            };
            if o.date < next {
                totals.to_pay += amount;
                totals.late += usize::from(o.status == "OVERDUE");
            } else if o.date < after {
                totals.next_sum += amount;
                totals.next_count += 1;
            }
            if !v.endless() {
                totals.left += amount;
            }
        }
    }
    let back = list_href(filter);
    let (closed, cards): (Vec<Card>, Vec<Card>) =
        shown.into_iter().map(|v| card(&page, &people, named, v, &back)).partition(|c| c.v.closed());
    render(&ListPage {
        filtered_out: cards.is_empty() && closed.is_empty() && total > 0,
        query: back.strip_prefix("/loans").unwrap_or_default().to_string(),
        chips,
        totals,
        cards,
        closed,
        missing_rates: missing.into_iter().collect::<Vec<_>>().join(", "),
        page: ctx(page),
    })
}

// ---------------------------------------------------------------- один кредит

/// Число под подписью; без суммы — текст.
struct Stat {
    label: String,
    amount: Option<(Decimal, String)>,
    text: String,
    note: String,
    /// Ссылка под числом: (адрес, подпись).
    link: Option<(String, String)>,
}

#[derive(Template)]
#[template(path = "loans/loan.html")]
struct LoanPage {
    page: PageCtx,
    v: LoanView,
    kind: String,
    category: String,
    account: String,
    person: String,
    next: Option<NextView>,
    stats: Vec<Stat>,
    bar: Option<Bar>,
    rows: Vec<OccurrenceDto>,
    /// Показаны не все платежи.
    more: bool,
    all: bool,
    back: String,
}

impl LoanPage {
    fn id(&self) -> Uuid {
        self.v.loan.id
    }

    fn has_debt(&self) -> bool {
        self.v.loan.kind.has_debt()
    }

    fn closed_note(&self) -> String {
        self.v
            .loan
            .closed_on
            .map(|d| self.page.t("loan.closed_on").replace("{date}", &self.page.date(&d)))
            .unwrap_or_default()
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ShowQuery {
    all: String,
}

fn loan_stats(page: &PageCtx, v: &LoanView) -> Vec<Stat> {
    let id = v.loan.id;
    let plain = |label: &str| Stat {
        label: tr(page, label),
        amount: None,
        text: String::new(),
        note: String::new(),
        link: None,
    };
    let count = |n: usize| tr(page, "loan.count_n").replace("{n}", &n.to_string());
    let left = v.open().count();
    let debt = match (v.loan.debt, v.loan.debt_on) {
        (Some(d), Some(on)) => Stat {
            amount: Some((d, v.currency.clone())),
            note: tr(page, "loan.statement_on").replace("{date}", &page.date(&on)),
            ..plain("loan.debt")
        },
        _ => Stat { text: tr(page, "loan.unknown"), note: tr(page, "loan.from_statement"), ..plain("loan.debt") },
    };
    let schedule = if !v.endless() {
        Stat { amount: Some((v.left(), v.currency.clone())), note: count(left), ..plain("loan.left") }
    } else {
        let link = (!v.closed()).then(|| (format!("/loans/{id}/edit"), tr(page, "loan.set_term")));
        Stat { text: tr(page, "loan.unknown"), link, ..plain("loan.term") }
    };
    let sums = v.paid_sums();
    let paid = if let [(currency, amount)] = sums.as_slice() {
        Stat { amount: Some((*amount, currency.clone())), ..plain("loan.paid") }
    } else if sums.is_empty() {
        Stat { amount: Some((Decimal::ZERO, v.currency.clone())), ..plain("loan.paid") }
    } else {
        let text = sums.iter().map(|(c, a)| format!("{} {}", page.money(a), page.cur(c))).collect::<Vec<_>>();
        Stat { text: text.join(" + "), ..plain("loan.paid") }
    };
    let paid = Stat { note: count(v.paid().count()), ..paid };
    let last = v.last_on().filter(|_| !v.endless()).map(|d| Stat { text: page.date(&d), ..plain("loan.last") });
    let mut out = Vec::new();
    match v.loan.kind {
        LoanKind::Card => {
            out.push(debt);
            if let Some(o) = v.next() {
                out.push(Stat {
                    amount: Some((o.plan.amount, o.currency.clone())),
                    note: tr(page, "loan.until").replace("{date}", &page.date(&o.date)),
                    ..plain("loan.minimum")
                });
            }
        }
        LoanKind::Mortgage => out.extend([schedule, debt]),
        LoanKind::Equal | LoanKind::ByMonth => out.push(schedule),
    }
    out.push(paid);
    out.extend(last);
    out
}

/// Сколько решённых и ближайших платежей видно сразу.
const SOLVED_SHOWN: usize = 3;
const OPEN_SHOWN: usize = 5;

async fn show(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path(id): Path<Uuid>,
    Query(q): Query<ShowQuery>,
) -> PageResult {
    let p = page.session.project_id;
    let v = svc.loan(p, id, today()).await?;
    let people = svc.people(p, page.lang).await?;
    let titles: HashMap<String, String> = svc.category_titles(p, page.lang).await?.into_iter().collect();
    let code = v.plan.category_code.clone().unwrap_or_default();
    let accounts = svc.account_choices(p, page.lang).await?;
    let account = accounts.into_iter().find(|a| a.code == v.plan.account_code).map(|a| a.label);
    let all = q.all == "1";
    let solved = v.payments.iter().filter(|o| !o.is_open()).count();
    let (mut seen_solved, mut seen_open) = (0, 0);
    let rows: Vec<OccurrenceDto> = v
        .payments
        .iter()
        .filter(|o| {
            if o.is_open() {
                seen_open += 1;
                all || seen_open <= OPEN_SHOWN
            } else {
                seen_solved += 1;
                all || seen_solved + SOLVED_SHOWN > solved
            }
        })
        .cloned()
        .collect();
    let back = loan_href(id);
    let named = has_people(&people, std::iter::once(&v.plan));
    render(&LoanPage {
        kind: tr(&page, v.loan.kind.as_str()),
        account: account.unwrap_or_else(|| v.plan.account_code.clone()),
        category: titles.get(&code).cloned().unwrap_or(code),
        person: if named { person_name(&people, &v.plan, &tr(&page, "shared")) } else { String::new() },
        next: v.next().map(|o| NextView::of(o, &people, page.lang, &back)),
        stats: loan_stats(&page, &v),
        bar: Bar::of(&v),
        more: rows.len() < v.payments.len(),
        rows,
        all,
        back,
        page: nested(page, None),
        v,
    })
}

// ---------------------------------------------------------------- форма

/// Форма кредита: поля приходят строками, чтобы вернуться на страницу как введены.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LoanForm {
    kind: String,
    name: String,
    name_lang: String,
    name_ru: String,
    name_en: String,
    name_th: String,
    account_code: String,
    category_code: String,
    for_person_code: Option<String>,
    amount: String,
    first_on: String,
    count: String,
    debt: String,
    /// Суммы по месяцам: дата и сумма каждой строки.
    row_on: Vec<String>,
    row_amount: Vec<String>,
    /// Кнопка, которая меняет саму форму, а не сохраняет: `kind:CARD`, `add`, `del:2`.
    act: String,
}

/// Строка «дата и сумма».
struct RowView {
    on: String,
    amount: String,
}

#[derive(Template)]
#[template(path = "loans/form.html")]
struct FormPage {
    page: PageCtx,
    /// Правка: кредит, которому она принадлежит.
    id: Option<Uuid>,
    /// Все платежи внесены: можно вписать новые.
    finished: bool,
    f: LoanForm,
    kind: LoanKind,
    rows: Vec<RowView>,
    accounts: Vec<Choice>,
    categories: Vec<Choice>,
    people: Vec<PersonChoice>,
    back: String,
    error: Option<String>,
}

impl FormPage {
    fn kinds(&self) -> [LoanKind; 4] {
        LoanKind::ALL
    }

    fn for_person(&self) -> &str {
        self.f.for_person_code.as_deref().unwrap_or_default()
    }

    fn choose_person(&self) -> bool {
        self.people.len() > 1 || !self.for_person().is_empty()
    }

    fn by_month(&self) -> bool {
        self.kind == LoanKind::ByMonth
    }

    fn is_card(&self) -> bool {
        self.kind == LoanKind::Card
    }

    fn hint(&self) -> String {
        self.page.t(match self.kind {
            LoanKind::Equal => "loan.hint_equal",
            LoanKind::ByMonth => "loan.hint_by_month",
            LoanKind::Card => "loan.hint_card",
            LoanKind::Mortgage => "loan.hint_mortgage",
        })
    }
}

impl LoanForm {
    fn kind(&self) -> LoanKind {
        LoanKind::parse(&self.kind).unwrap_or_default()
    }

    /// Выполнить кнопку формы; `false` — нажали «Сохранить».
    fn change(&mut self) -> bool {
        let act = std::mem::take(&mut self.act);
        if let Some(kind) = act.strip_prefix("kind:") {
            self.kind = kind.to_string();
            self.fill_rows();
        } else if let Some(i) = act.strip_prefix("del:").and_then(|i| i.parse::<usize>().ok()) {
            if i < self.row_on.len() {
                self.row_on.remove(i);
            }
            if i < self.row_amount.len() {
                self.row_amount.remove(i);
            }
        } else if act == "add" {
            let last = self.row_on.iter().filter_map(|d| d.parse::<NaiveDate>().ok()).max();
            let next = last.map_or_else(|| months_later(today(), 1), |d| months_later(d, 1));
            self.row_on.push(next.to_string());
            self.row_amount.push(String::new());
        } else {
            return false;
        }
        true
    }

    /// Новый кредит с суммами по месяцам начинается с трёх пустых строк.
    fn fill_rows(&mut self) {
        if self.kind() == LoanKind::ByMonth && self.row_on.is_empty() {
            let first = self.first_on.parse().unwrap_or_else(|_| months_later(today(), 1));
            self.row_on = (0..3).map(|n| months_later(first, n).to_string()).collect();
            self.row_amount = vec![String::new(); 3];
        }
    }

    fn rows(&self) -> Vec<RowView> {
        let amount = |i: usize| self.row_amount.get(i).cloned().unwrap_or_default();
        self.row_on.iter().enumerate().map(|(i, on)| RowView { on: on.clone(), amount: amount(i) }).collect()
    }

    fn to_input(&self) -> Result<LoanInput, AppError> {
        let invalid = AppError::Validation;
        let kind = self.kind();
        let date = |field: &str, v: &str| v.parse::<NaiveDate>().map_err(|_| problem(field, "err.loan_date", &[]));
        let mut rows = Vec::new();
        let (mut amount, mut first_on, mut count) = (Decimal::ZERO, today(), None);
        if kind == LoanKind::ByMonth {
            // Строка без суммы — ещё не заполненная, а не ошибка.
            for r in self.rows().iter().filter(|r| !r.amount.trim().is_empty()) {
                rows.push((date("rows", &r.on)?, parse_money("rows", &r.amount).map_err(invalid)?));
            }
        } else {
            amount = parse_money("amount", &self.amount).map_err(invalid)?;
            first_on = date("first_on", &self.first_on)?;
            let max = crate::loan::MAX_PAYMENTS;
            count = match (kind, self.count.trim()) {
                (LoanKind::Card, _) | (_, "") => None,
                (_, n) => Some(n.parse::<usize>().map_err(|_| problem("count", "err.loan_count", &[("max", &max)]))?),
            };
        }
        let debt = opt(&self.debt).filter(|_| kind.has_debt());
        let debt = debt.map(|d| parse_money("debt", &d)).transpose().map_err(invalid)?;
        if debt.is_some_and(|d| d < Decimal::ZERO) {
            return Err(problem("debt", "err.loan_debt", &[]));
        }
        Ok(LoanInput {
            kind,
            name: self.name.clone(),
            name_lang: Lang::parse(&self.name_lang).unwrap_or_default(),
            name_ru: opt(&self.name_ru),
            name_en: opt(&self.name_en),
            name_th: opt(&self.name_th),
            account_code: self.account_code.clone(),
            category_code: self.category_code.clone(),
            for_person_code: self.for_person_code.clone(),
            amount,
            first_on,
            count,
            rows,
            debt,
            debt_on: None,
        })
    }

    fn of(v: &LoanView) -> Self {
        let x = v.input(today());
        let text = |d: Decimal| d.normalize().to_string();
        Self {
            kind: x.kind.as_str().into(),
            name: x.name,
            name_lang: x.name_lang.upper().into(),
            name_ru: x.name_ru.unwrap_or_default(),
            name_en: x.name_en.unwrap_or_default(),
            name_th: x.name_th.unwrap_or_default(),
            account_code: x.account_code,
            category_code: x.category_code,
            for_person_code: x.for_person_code,
            amount: text(x.amount),
            first_on: x.first_on.to_string(),
            count: x.count.map(|n| n.to_string()).unwrap_or_default(),
            debt: x.debt.map(text).unwrap_or_default(),
            row_on: x.rows.iter().map(|r| r.0.to_string()).collect(),
            row_amount: x.rows.iter().map(|r| text(r.1)).collect(),
            act: String::new(),
        }
    }
}

async fn form_page(
    svc: &PlanningService,
    page: PageCtx,
    loan: Option<&LoanView>,
    f: LoanForm,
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
    let mut categories = svc.category_choices(p, page.lang).await?;
    categories.retain(|c| c.tag == "EXPENSE");
    render(&FormPage {
        page: nested(page, loan),
        id: loan.map(|v| v.loan.id),
        finished: loan.is_some_and(|v| v.next().is_none()),
        kind: loan.map_or(f.kind(), |v| v.loan.kind),
        rows: f.rows(),
        f,
        accounts,
        categories,
        people,
        back,
        error,
    })
}

async fn new_form(State(svc): Svc, Extension(page): Extension<PageCtx>, Query(q): Query<ListQuery>) -> PageResult {
    let people = svc.people(page.session.project_id, page.lang).await?;
    let mut f = LoanForm {
        kind: LoanKind::parse(&q.kind).unwrap_or_default().as_str().into(),
        name_lang: page.lang.upper().into(),
        first_on: months_later(today(), 1).to_string(),
        for_person_code: selected_person(&people, &page, &q.for_person).map(|p| p.code.clone()),
        ..Default::default()
    };
    f.fill_rows();
    form_page(&svc, page, None, f, list_href(&q.for_person), None).await
}

async fn create(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Query(q): Query<ListQuery>,
    Form(mut f): Form<LoanForm>,
) -> PageResult {
    let s = page.session.scope();
    let back = list_href(&q.for_person);
    if f.change() {
        return form_page(&svc, page, None, f, back, None).await;
    }
    let result = async {
        let input = f.to_input()?;
        let open_end = input.count.is_none() && matches!(input.kind, LoanKind::Equal | LoanKind::Mortgage);
        Ok((svc.create_loan(s.project_id, s.user_id, input).await?, open_end))
    }
    .await;
    match result {
        Ok((id, open_end)) => {
            let text = tr(&page, if open_end { "loan.added_no_term" } else { "loan.added" });
            Ok(see_other_flash(&page.config, &loan_href(id), Flash::ok(text)))
        }
        Err(e) => {
            let text = form_text(e)?;
            form_page(&svc, page, None, f, back, Some(text)).await
        }
    }
}

/// Кредит, который можно менять; закрытый — сначала открыть.
async fn editable(svc: &PlanningService, page: &PageCtx, id: Uuid) -> Result<LoanView, PageError> {
    let v = svc.loan(page.session.project_id, id, today()).await?;
    if v.closed() {
        return Err(PageError(AppError::Conflict(tr(page, "err.loan_closed"))));
    }
    Ok(v)
}

async fn edit_form(State(svc): Svc, Extension(page): Extension<PageCtx>, Path(id): Path<Uuid>) -> PageResult {
    let v = editable(&svc, &page, id).await?;
    form_page(&svc, page, Some(&v), LoanForm::of(&v), loan_href(id), None).await
}

async fn update(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path(id): Path<Uuid>,
    Form(mut f): Form<LoanForm>,
) -> PageResult {
    let v = editable(&svc, &page, id).await?;
    f.kind = v.loan.kind.as_str().into();
    let back = loan_href(id);
    if f.change() {
        f.kind = v.loan.kind.as_str().into();
        return form_page(&svc, page, Some(&v), f, back, None).await;
    }
    let result = async { svc.update_loan(page.session.project_id, id, f.to_input()?, today()).await }.await;
    match result {
        Ok(()) => Ok(see_other_flash(&page.config, &back, Flash::ok(page.t("toast.saved")))),
        Err(e) => {
            let text = form_text(e)?;
            form_page(&svc, page, Some(&v), f, back, Some(text)).await
        }
    }
}

/// Удаление без «Вы уверены?»: кредит со всеми платежами уходит в корзину планов.
async fn delete(State(svc): Svc, Extension(page): Extension<PageCtx>, Path(id): Path<Uuid>) -> PageResult {
    let s = page.session.scope();
    let v = svc.loan(s.project_id, id, today()).await?;
    svc.delete(s.project_id, s.user_id, v.plan.id).await?;
    let undo = format!("/planning/plans/{}/restore?back={}", v.plan.id, url_encode(&loan_href(id)));
    Ok(see_other_flash(&page.config, "/loans", Flash::with_undo(tr(&page, "loan.trashed"), undo)))
}

// ---------------------------------------------------------------- шаги: сумма месяца, долг, закрытие

/// Маленькая форма одного действия: сумма и, если нужно, дата.
#[derive(Template)]
#[template(path = "loans/step.html")]
struct StepPage {
    page: PageCtx,
    title: String,
    text: String,
    /// Подпись суммы; пусто — суммы нет.
    amount_label: String,
    amount_hint: String,
    amount_required: bool,
    currency: String,
    /// Подпись даты; пусто — даты нет.
    date_label: String,
    f: StepForm,
    button: String,
    back: String,
    error: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StepForm {
    amount: String,
    date: String,
}

fn amount_step(page: PageCtx, v: &LoanView, date: NaiveDate, f: StepForm, error: Option<String>) -> PageResult {
    render(&StepPage {
        title: tr(&page, "loan.amount_title").replace("{date}", &page.date(&date)),
        text: tr(&page, "loan.amount_text"),
        amount_label: page.t("amount"),
        amount_hint: String::new(),
        amount_required: true,
        currency: v.currency.clone(),
        date_label: String::new(),
        button: page.t("save"),
        back: loan_href(v.loan.id),
        f,
        error,
        page: nested(page, Some(v)),
    })
}

async fn amount_form(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path((id, date)): Path<(Uuid, NaiveDate)>,
) -> PageResult {
    let v = editable(&svc, &page, id).await?;
    let Some(o) = v.open().find(|o| o.date == date) else {
        let text = tr(&page, "err.loan_not_open").replace("{date}", &page.date(&date));
        return Ok(see_other_flash(&page.config, &loan_href(id), Flash::error(text)));
    };
    let f = StepForm { amount: o.plan.amount.normalize().to_string(), ..Default::default() };
    amount_step(page, &v, date, f, None)
}

async fn set_amount(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path((id, date)): Path<(Uuid, NaiveDate)>,
    Form(f): Form<StepForm>,
) -> PageResult {
    let p = page.session.project_id;
    let v = editable(&svc, &page, id).await?;
    let result = async {
        let amount = parse_money("amount", &f.amount).map_err(AppError::Validation)?;
        svc.set_loan_amount(p, id, date, amount, today()).await
    }
    .await;
    match result {
        Ok(()) => Ok(see_other_flash(&page.config, &loan_href(id), Flash::ok(tr(&page, "loan.amount_saved")))),
        Err(e) => amount_step(page, &v, date, f, Some(form_text(e)?)),
    }
}

fn debt_step(page: PageCtx, v: &LoanView, f: StepForm, error: Option<String>) -> PageResult {
    render(&StepPage {
        title: tr(&page, "loan.debt"),
        text: tr(&page, "loan.debt_text"),
        amount_label: tr(&page, "loan.debt_amount"),
        amount_hint: String::new(),
        amount_required: true,
        currency: v.currency.clone(),
        date_label: tr(&page, "loan.debt_date"),
        button: page.t("save"),
        back: loan_href(v.loan.id),
        f,
        error,
        page: nested(page, Some(v)),
    })
}

async fn debt_form(State(svc): Svc, Extension(page): Extension<PageCtx>, Path(id): Path<Uuid>) -> PageResult {
    let v = editable(&svc, &page, id).await?;
    let amount = v.loan.debt.map(|d| d.normalize().to_string()).unwrap_or_default();
    debt_step(page, &v, StepForm { amount, date: today().to_string() }, None)
}

fn step_date(value: &str) -> Result<NaiveDate, AppError> {
    value.parse().map_err(|_| problem("date", "err.loan_date", &[]))
}

async fn set_debt(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path(id): Path<Uuid>,
    Form(f): Form<StepForm>,
) -> PageResult {
    let p = page.session.project_id;
    let v = editable(&svc, &page, id).await?;
    let result = async {
        let amount = parse_money("amount", &f.amount).map_err(AppError::Validation)?;
        svc.set_loan_debt(p, id, Some(amount), step_date(&f.date)?).await
    }
    .await;
    match result {
        Ok(()) => Ok(see_other_flash(&page.config, &loan_href(id), Flash::ok(tr(&page, "loan.debt_saved")))),
        Err(e) => debt_step(page, &v, f, Some(form_text(e)?)),
    }
}

fn close_step(page: PageCtx, v: &LoanView, f: StepForm, error: Option<String>) -> PageResult {
    let left = v.open().count();
    let text = if left == 0 {
        tr(&page, "loan.close_text_done")
    } else if v.endless() {
        tr(&page, "loan.close_text_endless")
    } else {
        let sum = format!("{} {}", page.money(v.left()), page.cur(&v.currency));
        tr(&page, "loan.close_text_left").replace("{n}", &left.to_string()).replace("{sum}", &sum)
    };
    render(&StepPage {
        title: tr(&page, "loan.close_title"),
        text,
        amount_label: if left == 0 { String::new() } else { tr(&page, "loan.close_amount") },
        amount_hint: tr(&page, "loan.close_amount_hint"),
        amount_required: false,
        currency: v.currency.clone(),
        date_label: tr(&page, "loan.close_date"),
        button: tr(&page, "loan.close"),
        back: loan_href(v.loan.id),
        f,
        error,
        page: nested(page, Some(v)),
    })
}

async fn close_form(State(svc): Svc, Extension(page): Extension<PageCtx>, Path(id): Path<Uuid>) -> PageResult {
    let v = editable(&svc, &page, id).await?;
    close_step(page, &v, StepForm { date: today().to_string(), ..Default::default() }, None)
}

async fn close(
    State(svc): Svc,
    Extension(page): Extension<PageCtx>,
    Path(id): Path<Uuid>,
    Form(f): Form<StepForm>,
) -> PageResult {
    let s = page.session.scope();
    let v = editable(&svc, &page, id).await?;
    let result = async {
        let amount = opt(&f.amount).map(|a| parse_money("amount", &a)).transpose().map_err(AppError::Validation)?;
        svc.close_loan(s.project_id, s.user_id, id, step_date(&f.date)?, amount, today()).await
    }
    .await;
    match result {
        Ok(()) => Ok(see_other_flash(&page.config, "/loans", Flash::ok(tr(&page, "loan.closed_toast")))),
        Err(e) => close_step(page, &v, f, Some(form_text(e)?)),
    }
}

async fn reopen(State(svc): Svc, Extension(page): Extension<PageCtx>, Path(id): Path<Uuid>) -> PageResult {
    svc.reopen_loan(page.session.project_id, id).await?;
    Ok(see_other_flash(&page.config, &loan_href(id), Flash::ok(tr(&page, "loan.reopened"))))
}
