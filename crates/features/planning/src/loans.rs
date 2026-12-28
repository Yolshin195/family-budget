//! Use cases экрана «Кредиты»: карточка кредита поверх его планов.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use kernel::error::{AppError, AppResult, Problem};
use kernel::i18n::Lang;
use kernel::web::date_in;
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::domain::{MAX_OCCURRENCES, Name, Plan, PlanData, Recurrence};
use crate::dto::{OccurrenceDto, PlanDto, recipient_of};
use crate::loan::{
    Amounts, Change, Loan, LoanKind, MAX_PAYMENTS, Schedule, ScheduleError, SkipChange, Term, months_later, move_back,
    move_to_end, reschedule,
};
use crate::ports::NewPayment;
use crate::service::{Facts, PlanningService, all_dates, not_found};

/// Сколько будущих платежей показать у кредита без срока.
const AHEAD: u32 = 6;

/// Ошибка ввода со строкой из словаря фичи.
pub(crate) fn problem(field: &str, key: &str, args: &[(&str, &dyn std::fmt::Display)]) -> AppError {
    Problem::validation(field, kernel::i18n::tr(Some(crate::i18n::dict), key, args)).into()
}

fn conflict(key: &str, args: &[(&str, &dyn std::fmt::Display)]) -> AppError {
    AppError::Conflict(kernel::i18n::tr(Some(crate::i18n::dict), key, args))
}

fn day(d: NaiveDate) -> String {
    date_in(kernel::i18n::current(), d)
}

/// Кредит из формы: и новый, и правка (вид при правке не меняется).
#[derive(Debug, Clone)]
pub struct LoanInput {
    pub kind: LoanKind,
    pub name: String,
    pub name_lang: Lang,
    pub name_ru: Option<String>,
    pub name_en: Option<String>,
    pub name_th: Option<String>,
    pub account_code: String,
    pub category_code: String,
    /// Для кого: `None` — не указано, `all` или пусто — «Для всех».
    pub for_person_code: Option<String>,
    /// Платёж раз в месяц; у кредита с суммами по месяцам не нужен.
    pub amount: Decimal,
    /// Ближайший платёж; у сумм по месяцам не нужен.
    pub first_on: NaiveDate,
    /// Сколько платежей осталось; `None` — срок не известен.
    pub count: Option<usize>,
    /// Дата и сумма каждого платежа — для сумм по месяцам.
    pub rows: Vec<(NaiveDate, Decimal)>,
    /// Долг из выписки.
    pub debt: Option<Decimal>,
    /// На какую дату долг верен; `None` — сегодня, если он изменился.
    pub debt_on: Option<NaiveDate>,
}

impl LoanInput {
    fn term(&self) -> AppResult<Term> {
        let sane = |field: &str, d: NaiveDate| {
            let (from, to) = (NaiveDate::from_ymd_opt(1990, 1, 1), NaiveDate::from_ymd_opt(2150, 1, 1));
            if from.is_some_and(|f| d >= f) && to.is_some_and(|t| d < t) {
                Ok(())
            } else {
                Err(problem(field, "err.loan_date", &[]))
            }
        };
        if self.kind == LoanKind::ByMonth {
            for (date, amount) in &self.rows {
                sane("rows", *date)?;
                if *amount <= Decimal::ZERO {
                    return Err(problem("rows", "err.loan_amount", &[]));
                }
            }
            let mut rows = self.rows.clone();
            rows.sort();
            return Ok(Term::Rows(rows));
        }
        sane("first_on", self.first_on)?;
        if self.amount <= Decimal::ZERO {
            return Err(problem("amount", "err.loan_amount", &[]));
        }
        Ok(match self.count.filter(|_| self.kind != LoanKind::Card) {
            Some(n) => Term::Count(self.first_on, n),
            None => Term::Endless(self.first_on),
        })
    }

    fn data(&self, plan: Option<&Plan>, term: &Term) -> PlanData {
        let first = match term {
            Term::Count(d, _) | Term::Endless(d) => *d,
            Term::Rows(rows) => rows.iter().map(|r| r.0).min().unwrap_or(self.first_on),
        };
        let amount = match term {
            Term::Rows(rows) => rows.iter().min().map_or(Decimal::ONE, |r| r.1),
            _ => self.amount,
        };
        PlanData {
            name: Name {
                text: self.name.clone(),
                lang: self.name_lang,
                ru: self.name_ru.clone(),
                en: self.name_en.clone(),
                th: self.name_th.clone(),
            },
            tx_kind: "EXPENSE".into(),
            account_code: self.account_code.clone(),
            category_code: Some(self.category_code.clone()),
            to_account_code: None,
            // При правке даты и сумму меняет расписание, а не поля плана.
            amount: plan.map_or(amount, |p| p.amount),
            recurrence: Recurrence::Monthly,
            interval: 1,
            start_on: plan.map_or(first, |p| p.start_on),
            end_on: plan.and_then(|p| p.end_on),
            active: true,
            for_person_code: recipient_of(self.for_person_code.clone()),
        }
    }
}

fn schedule_error(kind: LoanKind, e: ScheduleError) -> AppError {
    let rows = kind == LoanKind::ByMonth;
    match e {
        ScheduleError::DifferentDays => problem("rows", "err.loan_days", &[]),
        ScheduleError::BeforeSolved(last) => {
            problem(if rows { "rows" } else { "first_on" }, "err.loan_before", &[("date", &day(last))])
        }
        ScheduleError::NoPayments if rows => problem("rows", "err.loan_rows", &[]),
        ScheduleError::NoPayments => problem("count", "err.loan_count", &[("max", &MAX_PAYMENTS)]),
        ScheduleError::TooLong => {
            problem(if rows { "rows" } else { "count" }, "err.loan_count", &[("max", &MAX_PAYMENTS)])
        }
    }
}

/// Кредит со всеми платежами — для экрана.
#[derive(Debug, Clone)]
pub struct LoanView {
    pub loan: Loan,
    /// Действующий план серии: название, счёт, категория, для кого.
    pub plan: PlanDto,
    /// Валюта счёта кредита.
    pub currency: String,
    /// Все платежи по дате; у кредита без срока — прошлые и несколько ближайших.
    pub payments: Vec<OccurrenceDto>,
}

impl LoanView {
    pub fn open(&self) -> impl Iterator<Item = &OccurrenceDto> {
        self.payments.iter().filter(|o| o.is_open())
    }

    pub fn paid(&self) -> impl Iterator<Item = &OccurrenceDto> {
        self.payments.iter().filter(|o| o.status == "PAID")
    }

    /// Ближайший нерешённый платёж.
    pub fn next(&self) -> Option<&OccurrenceDto> {
        self.open().next()
    }

    pub fn closed(&self) -> bool {
        self.loan.closed_on.is_some()
    }

    /// Срока нет (карта) или он не указан: сколько осталось, посчитать нельзя.
    pub fn endless(&self) -> bool {
        self.plan.end_on.is_none()
    }

    /// Осталось внести по расписанию, в валюте счёта.
    pub fn left(&self) -> Decimal {
        self.open().map(|o| o.plan.amount).sum()
    }

    /// Платежей в сроке: пропущенные перенесены в конец и второй раз не считаются.
    pub fn total(&self) -> usize {
        self.payments.iter().filter(|o| o.status != "SKIPPED").count()
    }

    /// Уже внесено, по валютам: платить могли с разных счетов.
    pub fn paid_sums(&self) -> Vec<(String, Decimal)> {
        let mut out: BTreeMap<String, Decimal> = BTreeMap::new();
        for o in self.paid() {
            let (amount, currency) = o.shown_amount();
            *out.entry(currency.to_string()).or_default() += amount;
        }
        out.into_iter().collect()
    }

    pub fn last_on(&self) -> Option<NaiveDate> {
        self.payments.iter().rfind(|o| o.status != "SKIPPED").map(|o| o.date)
    }

    /// Нерешённые платежи действующего расписания: дата и сумма.
    fn schedule(&self) -> impl Iterator<Item = (NaiveDate, Decimal)> {
        self.open().filter(|o| o.plan.id == self.plan.id).map(|o| (o.date, o.plan.amount))
    }

    /// Кредит как он есть — отправная точка правки: без изменений [`PlanningService::update_loan`] его не тронет.
    pub fn input(&self, today: NaiveDate) -> LoanInput {
        let p = &self.plan;
        let rows: Vec<(NaiveDate, Decimal)> = self.schedule().collect();
        // Всё внесено: ближайшим предлагаем следующий месяц — на случай, если срок продлили.
        let first = rows.first().map(|r| r.0).or_else(|| self.last_on().map(|d| months_later(d, 1)));
        LoanInput {
            kind: self.loan.kind,
            name: p.name.clone(),
            name_lang: Lang::parse(&p.name_lang).unwrap_or_default(),
            name_ru: p.name_ru.clone(),
            name_en: p.name_en.clone(),
            name_th: p.name_th.clone(),
            account_code: p.account_code.clone(),
            category_code: p.category_code.clone().unwrap_or_default(),
            for_person_code: Some(p.for_person_code.clone().unwrap_or_default()),
            amount: p.amount,
            first_on: first.unwrap_or(today),
            count: Some(rows.len()).filter(|n| *n > 0 && !self.endless()),
            rows,
            debt: self.loan.debt,
            debt_on: None,
        }
    }
}

/// Кредит и его планы по порядку.
struct Full {
    loan: Loan,
    /// Прежние планы серии: хранят только решённые платежи.
    old: Vec<Plan>,
    /// Действующий план: расписание кредита.
    tail: Plan,
}

impl PlanningService {
    /// Кредиты проекта (без корзины), ближайший платёж — сначала; закрытые — в конце, последние сначала.
    pub async fn loans(&self, project_id: Uuid, today: NaiveDate) -> AppResult<Vec<LoanView>> {
        let loans = self.repo.loans(project_id).await?;
        if loans.is_empty() {
            return Ok(Vec::new());
        }
        let (from, to) = all_dates();
        let facts = self.facts(project_id, from, to).await?;
        let mut series: BTreeMap<Uuid, Vec<Plan>> = BTreeMap::new();
        for plan in self.repo.list(project_id).await? {
            series.entry(plan.series_id).or_default().push(plan);
        }
        let mut out: Vec<LoanView> = loans
            .into_iter()
            .filter_map(|loan| series.remove(&loan.id).and_then(|plans| view(loan, plans, &facts, today)))
            .collect();
        out.sort_by_key(|v| {
            let next = v.next().map(|o| o.date);
            (v.loan.closed_on.map(std::cmp::Reverse), next.is_none(), next, v.plan.name.to_lowercase())
        });
        Ok(out)
    }

    pub async fn loan(&self, project_id: Uuid, id: Uuid, today: NaiveDate) -> AppResult<LoanView> {
        self.loans(project_id, today).await?.into_iter().find(|v| v.loan.id == id).ok_or_else(|| not_found(id))
    }

    /// Новый кредит: карточка и план его платежей. Возвращает id кредита.
    pub async fn create_loan(&self, project_id: Uuid, user_id: Uuid, input: LoanInput) -> AppResult<Uuid> {
        let term = input.term()?;
        if let Term::Rows(rows) = &term
            && rows.is_empty()
        {
            return Err(problem("rows", "err.loan_rows", &[]));
        }
        let plan = Plan::create(project_id, user_id, input.data(None, &term)).map_err(AppError::Validation)?;
        self.check_refs(project_id, &plan).await?;
        self.check_person(project_id, plan.for_person_code.as_deref(), None).await?;
        let made = reschedule(&plan, &Amounts::new(), &Default::default(), plan.amount, term)
            .map_err(|e| schedule_error(input.kind, e))?;
        let debt = input.debt.filter(|_| input.kind.has_debt());
        let loan = Loan {
            id: plan.id,
            project_id,
            kind: input.kind,
            debt,
            debt_on: debt.map(|_| input.debt_on.unwrap_or_else(|| chrono::Local::now().date_naive())),
            closed_on: None,
        };
        let id = loan.id;
        let change = Change {
            amounts: vec![(made.next.id, made.amounts)],
            insert: vec![made.next],
            loan: Some(loan),
            ..Default::default()
        };
        self.repo.apply(project_id, &change).await?;
        Ok(id)
    }

    /// Правка кредита. Расписание перестраивается, только если изменили платёж, ближайшую дату, срок или суммы;
    /// оплаченное и пропущенное остаётся как было.
    pub async fn update_loan(&self, project_id: Uuid, id: Uuid, input: LoanInput, today: NaiveDate) -> AppResult<()> {
        let full = self.full(project_id, id).await?;
        still_open(&full.loan)?;
        let view = self.loan(project_id, id, today).await?;
        let input = LoanInput { kind: full.loan.kind, ..input };
        let open: Vec<(NaiveDate, Decimal)> = view.schedule().collect();
        let term = match input.term()? {
            // Все платежи внесены, а новых не вписали: расписание прежнее.
            Term::Rows(rows) if rows.is_empty() && open.is_empty() => None,
            Term::Endless(_) if open.is_empty() && !view.endless() => None,
            term => Some(term),
        };
        let before = full.tail.clone();
        let mut tail = before.clone();
        let data = input.data(Some(&before), &Term::Endless(before.start_on));
        tail.change(PlanData { active: before.active, ..data }).map_err(AppError::Validation)?;
        self.check_refs(project_id, &tail).await?;
        self.check_person(project_id, tail.for_person_code.as_deref(), before.for_person_code.as_deref()).await?;

        let mut change = Change::default();
        // Кредит один — и название у всех его планов одно, иначе в календаре он был бы под двумя именами.
        for old in &full.old {
            if old.name != tail.name {
                change.update.push(Plan { name: tail.name.clone(), ..old.clone() });
            }
        }
        let dates_kept = match &term {
            None => true,
            Some(Term::Count(d, n)) => !view.endless() && open.first().is_some_and(|o| o.0 == *d) && open.len() == *n,
            Some(Term::Endless(d)) => view.endless() && open.first().is_some_and(|o| o.0 == *d),
            Some(Term::Rows(rows)) => rows.iter().map(|r| r.0).eq(open.iter().map(|o| o.0)),
        };
        let sums_kept = match &term {
            None => true,
            Some(Term::Rows(rows)) => *rows == open,
            Some(_) => input.amount == before.amount,
        };
        match term {
            Some(term) if !dates_kept || !sums_kept => {
                let (from, to) = all_dates();
                let facts = self.facts(project_id, from, to).await?;
                let made = reschedule(&tail, &facts.amounts(tail.id), &facts.solved(tail.id), input.amount, term)
                    .map_err(|e| schedule_error(full.loan.kind, e))?;
                let Schedule { next, amounts, old } = made;
                change.amounts.push((next.id, amounts));
                match old {
                    Some((old, kept)) => {
                        change.amounts.push((old.id, kept));
                        change.update.push(old);
                        change.insert.push(next);
                    }
                    None => change.update.push(next),
                }
                if !dates_kept {
                    // Срок задан заново: «Вернуть» прошлый пропуск уже не убирает платёж из конца.
                    let ids: Vec<Uuid> = full.old.iter().map(|p| p.id).chain([before.id]).collect();
                    let moves = self.repo.moves(project_id).await?.into_iter().filter(|m| ids.contains(&m.0));
                    change.skips = moves.map(|(plan, date, _)| SkipChange::Move { plan, date, to: None }).collect();
                }
            }
            _ => change.update.push(tail),
        }
        let debt = input.debt.filter(|_| full.loan.kind.has_debt());
        let debt_on = debt.map(|_| match input.debt_on {
            Some(on) => on,
            None => full.loan.debt_on.filter(|_| debt == full.loan.debt).unwrap_or(today),
        });
        if (debt, debt_on) != (full.loan.debt, full.loan.debt_on) {
            change.loan = Some(Loan { debt, debt_on, ..full.loan });
        }
        self.repo.apply(project_id, &change).await
    }

    /// Поправить сумму одного нерешённого платежа; остальные не меняются.
    pub async fn set_loan_amount(
        &self,
        project_id: Uuid,
        id: Uuid,
        date: NaiveDate,
        amount: Decimal,
        today: NaiveDate,
    ) -> AppResult<()> {
        if amount <= Decimal::ZERO {
            return Err(problem("amount", "err.loan_amount", &[]));
        }
        let view = self.loan(project_id, id, today).await?;
        let Some(open) = view.open().find(|o| o.date == date) else {
            return Err(conflict("err.loan_not_open", &[("date", &day(date))]));
        };
        let plan = self.load(project_id, open.plan.id).await?;
        let mut amounts = self.facts(project_id, date, date).await?.amounts(plan.id);
        if amount == plan.amount {
            amounts.remove(&date);
        } else {
            amounts.insert(date, amount);
        }
        self.repo.apply(project_id, &Change { amounts: vec![(plan.id, amounts)], ..Default::default() }).await
    }

    /// Долг банку из выписки и дата, на которую он верен; `None` — убрать.
    pub async fn set_loan_debt(
        &self,
        project_id: Uuid,
        id: Uuid,
        debt: Option<Decimal>,
        on: NaiveDate,
    ) -> AppResult<()> {
        if debt.is_some_and(|d| d < Decimal::ZERO) {
            return Err(problem("amount", "err.loan_debt", &[]));
        }
        let full = self.full(project_id, id).await?;
        if !full.loan.kind.has_debt() {
            return Err(problem("amount", "err.loan_no_debt", &[]));
        }
        let loan = Loan { debt, debt_on: debt.map(|_| on), ..full.loan };
        self.repo.apply(project_id, &Change { loan: Some(loan), ..Default::default() }).await
    }

    /// Закрыть кредит: нерешённые платежи уходят из календаря, история остаётся. `amount` — сколько внесли при
    /// закрытии: записывается как оплата ближайшего платежа.
    pub async fn close_loan(
        &self,
        project_id: Uuid,
        user_id: Uuid,
        id: Uuid,
        on: NaiveDate,
        amount: Option<Decimal>,
        today: NaiveDate,
    ) -> AppResult<()> {
        if on > today {
            return Err(problem("date", "err.loan_future", &[]));
        }
        let full = self.full(project_id, id).await?;
        still_open(&full.loan)?;
        if let Some(amount) = amount {
            if amount <= Decimal::ZERO {
                return Err(problem("amount", "err.loan_amount", &[]));
            }
            let view = self.loan(project_id, id, today).await?;
            let next = view.next().ok_or_else(|| problem("amount", "err.loan_all_paid", &[]))?;
            // Получатель из архива в новую операцию не идёт — как в «Оплатил».
            let people = self.deps.people.all(project_id, Lang::default()).await?;
            let person = next.plan.for_person_code.clone();
            let payment = NewPayment {
                plan_id: next.plan.id,
                plan_date: next.date,
                account_code: next.plan.account_code.clone(),
                category_code: next.plan.category_code.clone().unwrap_or_default(),
                for_person_code: person.filter(|c| people.iter().any(|p| p.code == *c && !p.archived)),
                amount,
                paid_on: on,
                description: next.plan.name.clone(),
                description_lang: Lang::parse(&next.plan.name_lang).unwrap_or_default(),
            };
            // Сначала оплата: если её записать нельзя, кредит остаётся открытым.
            self.deps.writer.pay(project_id, user_id, payment).await?;
        }
        self.set_closed(project_id, full, Some(on)).await
    }

    /// Открыть закрытый кредит: нерешённые платежи возвращаются в календарь.
    pub async fn reopen_loan(&self, project_id: Uuid, id: Uuid) -> AppResult<()> {
        let full = self.full(project_id, id).await?;
        self.set_closed(project_id, full, None).await
    }

    async fn set_closed(&self, project_id: Uuid, full: Full, closed_on: Option<NaiveDate>) -> AppResult<()> {
        let active = closed_on.is_none();
        let update = full.old.into_iter().chain([full.tail]).map(|p| Plan { active, ..p }).collect();
        let loan = Some(Loan { closed_on, ..full.loan });
        self.repo.apply(project_id, &Change { update, loan, ..Default::default() }).await
    }

    /// Кредит, которому принадлежит план.
    pub(crate) async fn loan_of(&self, project_id: Uuid, plan: &Plan) -> AppResult<Option<Loan>> {
        Ok(self.repo.loans(project_id).await?.into_iter().find(|l| l.id == plan.series_id))
    }

    /// Планы серии по порядку (без корзины).
    pub(crate) async fn series(&self, project_id: Uuid, id: Uuid) -> AppResult<Vec<Plan>> {
        let mut plans: Vec<Plan> =
            self.repo.list(project_id).await?.into_iter().filter(|p| p.series_id == id).collect();
        plans.sort_by_key(|p| p.effective_from);
        Ok(plans)
    }

    async fn full(&self, project_id: Uuid, id: Uuid) -> AppResult<Full> {
        let loan = self.repo.loans(project_id).await?.into_iter().find(|l| l.id == id).ok_or_else(|| not_found(id))?;
        let mut old = self.series(project_id, id).await?;
        let tail = old.pop().ok_or_else(|| not_found(id))?;
        Ok(Full { loan, old, tail })
    }

    /// Пропуск платежа кредита со сроком: переносит его в конец и возвращает новую дату. `None` — обычный пропуск.
    pub(crate) async fn skip_loan(
        &self,
        project_id: Uuid,
        user_id: Uuid,
        plan: &PlanDto,
        date: NaiveDate,
    ) -> AppResult<Option<NaiveDate>> {
        let Some(loan) = self.repo.loans(project_id).await?.into_iter().find(|l| l.id == plan.series_id) else {
            return Ok(None);
        };
        // Пропустить можно и платёж прежнего плана; конец срока — всегда у действующего.
        let tail = self.full(project_id, loan.id).await?.tail;
        let amounts = self.facts(project_id, date, date).await?.amounts(tail.id);
        let Some((next, out, to)) = move_to_end(&tail, &amounts, plan.amount) else { return Ok(None) };
        let skip = SkipChange::Add { plan: plan.id, date, by: user_id, moved_to: Some(to) };
        let change =
            Change { amounts: vec![(tail.id, out)], update: vec![next], skips: vec![skip], ..Default::default() };
        self.repo.apply(project_id, &change).await?;
        Ok(Some(to))
    }

    /// Снять пропуск, перенёсший платёж в конец: оттуда он убирается. `false` — пропуск обычный.
    pub(crate) async fn unskip_loan(&self, project_id: Uuid, plan: &Plan, date: NaiveDate) -> AppResult<bool> {
        let Some(loan) = self.loan_of(project_id, plan).await? else { return Ok(false) };
        still_open(&loan)?;
        let full = self.full(project_id, loan.id).await?;
        let mine = |id: Uuid| id == full.tail.id || full.old.iter().any(|p| p.id == id);
        let moves: Vec<_> = self.repo.moves(project_id).await?.into_iter().filter(|m| mine(m.0)).collect();
        let Some(moved) = moves.iter().find(|m| (m.0, m.1) == (plan.id, date)).map(|m| m.2) else {
            return Ok(false);
        };
        let (from, to) = all_dates();
        let facts = self.facts(project_id, from, to).await?;
        let tail = &full.tail;
        let (next, amounts, shifted) = move_back(tail, &facts.amounts(tail.id), &facts.solved(tail.id), moved)
            .map_err(|()| conflict("err.loan_moved", &[("date", &day(moved))]))?;
        let mut skips = vec![SkipChange::Remove { plan: plan.id, date }];
        // Перенесённые позже сдвинулись на одну дату раньше.
        for (plan, other, to) in moves {
            if let Some(i) = shifted.iter().position(|d| *d == to).filter(|i| *i > 0) {
                skips.push(SkipChange::Move { plan, date: other, to: Some(shifted[i - 1]) });
            }
        }
        let change = Change { amounts: vec![(tail.id, amounts)], update: vec![next], skips, ..Default::default() };
        self.repo.apply(project_id, &change).await?;
        Ok(true)
    }
}

fn still_open(loan: &Loan) -> AppResult<()> {
    if loan.closed_on.is_some() { Err(conflict("err.loan_closed", &[])) } else { Ok(()) }
}

fn view(loan: Loan, mut plans: Vec<Plan>, facts: &Facts, today: NaiveDate) -> Option<LoanView> {
    plans.sort_by_key(|p| p.effective_from);
    let mut payments = Vec::new();
    for plan in &plans {
        // У кредита без срока — до ближайших месяцев и дальше, если там уже что-то решено или поправлено.
        let until = plan.end_on.unwrap_or_else(|| {
            let far = facts.solved(plan.id).last().copied().max(facts.amounts(plan.id).keys().last().copied());
            months_later(far.map_or(today, |d| d.max(today)).max(plan.start_on), AHEAD)
        });
        let dates = plan.rule_from(NaiveDate::MIN).take_while(|d| *d <= until).take(MAX_OCCURRENCES);
        payments.extend(dates.filter_map(|d| facts.occurrence(plan, d, today)));
    }
    payments.sort_by_key(|o| o.date);
    let tail = plans.pop()?;
    let currency = facts.currency(&tail.account_code);
    Some(LoanView { loan, plan: tail.into(), currency, payments })
}
