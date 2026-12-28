//! Use cases фичи «Планирование». Знает только домен и порты.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use chrono::NaiveDate;
use kernel::code::{ensure_ref, normalize};
use kernel::error::{AppError, AppResult};
use kernel::i18n::Lang;
use kernel::web::Choice;
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::domain::{Due, Plan, ToBase, status};
use crate::dto::{OccurrenceDto, PlanDto, PlanInput, TrashedPlanDto, recipient_of};
use crate::loan::Amounts;
use crate::ports::{Deps, PaidRef, PersonInfo, PlanRepository};

pub struct PlanningService {
    pub(crate) repo: Arc<dyn PlanRepository>,
    pub(crate) deps: Deps,
}

/// Всё, из чего складываются вхождения: оплаты, пропуски и свои суммы дат.
pub(crate) struct Facts {
    paid: HashMap<(Uuid, NaiveDate), PaidRef>,
    skips: HashSet<(Uuid, NaiveDate)>,
    amounts: HashMap<Uuid, Amounts>,
    currencies: HashMap<String, String>,
}

impl Facts {
    /// Свои суммы дат плана.
    pub(crate) fn amounts(&self, plan: Uuid) -> Amounts {
        self.amounts.get(&plan).cloned().unwrap_or_default()
    }

    /// Оплаченные и пропущенные даты плана.
    pub(crate) fn solved(&self, plan: Uuid) -> BTreeSet<NaiveDate> {
        self.paid.keys().chain(self.skips.iter()).filter(|k| k.0 == plan).map(|k| k.1).collect()
    }

    /// Валюта счёта.
    pub(crate) fn currency(&self, account: &str) -> String {
        self.currencies.get(account).cloned().unwrap_or_default()
    }

    /// Вхождение плана на дату его правила. `None` — его нет: план остановлен или в этом месяце платежа нет.
    pub(crate) fn occurrence(&self, plan: &Plan, date: NaiveDate, today: NaiveDate) -> Option<OccurrenceDto> {
        let key = (plan.id, date);
        let (paid, skipped) = (self.paid.get(&key), self.skips.contains(&key));
        let own = self.amounts.get(&plan.id).and_then(|a| a.get(&date)).copied();
        // Остановленный план показывает только уже решённые вхождения.
        if paid.is_none() && !skipped && (!plan.active || own.is_some_and(|a| a.is_zero())) {
            return None;
        }
        let st = status(date, today, paid.map(|p| (p.transaction_id, p.amount, p.paid_on)), skipped);
        let mut dto = PlanDto::from(plan.clone());
        // Своя сумма месяца — ожидаемая сумма этого вхождения: её видят календарь, обзор, ассистент и «Оплатил».
        dto.amount = own.filter(|a| !a.is_zero()).unwrap_or(plan.amount);
        Some(OccurrenceDto {
            plan: dto,
            date,
            status: st.code().into(),
            currency: self.currency(&plan.account_code),
            transaction_id: paid.map(|p| p.transaction_id),
            paid_amount: paid.map(|p| p.amount),
            paid_currency: paid.map(|p| p.currency.clone()),
            paid_on: paid.map(|p| p.paid_on),
        })
    }
}

/// Весь разумный диапазон дат: решения по планам за всё время.
pub(crate) fn all_dates() -> (NaiveDate, NaiveDate) {
    (NaiveDate::from_ymd_opt(1900, 1, 1).unwrap_or_default(), NaiveDate::from_ymd_opt(2999, 12, 31).unwrap_or_default())
}

/// Окно расчёта вхождений — не больше 3 лет за запрос.
const MAX_RANGE_DAYS: i64 = 3 * 366;

impl PlanningService {
    pub fn new(repo: Arc<dyn PlanRepository>, deps: Deps) -> Self {
        Self { repo, deps }
    }

    pub async fn create(&self, project_id: Uuid, user_id: Uuid, input: PlanInput) -> AppResult<PlanDto> {
        let plan = Plan::create(project_id, user_id, input.into_domain().map_err(AppError::Validation)?)
            .map_err(AppError::Validation)?;
        self.check_refs(project_id, &plan).await?;
        self.check_person(project_id, plan.for_person_code.as_deref(), None).await?;
        self.repo.insert(&plan).await?;
        Ok(plan.into())
    }

    pub async fn get(&self, project_id: Uuid, id: Uuid) -> AppResult<PlanDto> {
        Ok(self.load(project_id, id).await?.into())
    }

    /// Все планы проекта: активные сначала, затем по названию.
    pub async fn list(&self, project_id: Uuid) -> AppResult<Vec<PlanDto>> {
        let mut plans = self.repo.list(project_id).await?;
        plans.sort_by(|a, b| b.active.cmp(&a.active).then(a.name.text.cmp(&b.name.text)));
        Ok(plans.into_iter().map(Into::into).collect())
    }

    /// Правка плана. Сумма, счёт, категория, название меняются на месте — это касается только нерешённых
    /// вхождений: оплаты живут в транзакциях, пропуски — по дате. Смена правила дат, когда у плана уже есть
    /// прошедшие вхождения (этап 0, Ц4), не переписывает историю: план закрывается, а серию продолжает
    /// новый план. Возвращает план, который действует дальше (у продолжения — новый id).
    pub async fn update(&self, project_id: Uuid, id: Uuid, input: PlanInput) -> AppResult<PlanDto> {
        self.update_on(project_id, id, input, chrono::Local::now().date_naive()).await
    }

    /// [`Self::update`] с явным «сегодня».
    pub async fn update_on(
        &self,
        project_id: Uuid,
        id: Uuid,
        input: PlanInput,
        today: NaiveDate,
    ) -> AppResult<PlanDto> {
        let before = self.load(project_id, id).await?;
        let mut plan = before.clone();
        plan.change(input.into_domain().map_err(AppError::Validation)?).map_err(AppError::Validation)?;
        // Кредит: даты и срок платежей меняют в его карточке.
        if self.loan_of(project_id, &before).await?.is_some() {
            let same = plan.same_dates(&before) && plan.end_on == before.end_on && plan.active == before.active;
            if !same || plan.tx_kind != before.tx_kind {
                return Err(crate::loans::problem("", "err.loan_plan", &[]));
            }
        }
        self.check_refs(project_id, &plan).await?;
        self.check_person(project_id, plan.for_person_code.as_deref(), before.for_person_code.as_deref()).await?;
        if plan.same_dates(&before) || !before.has_dates_before(today) {
            self.repo.update(&plan).await?;
            return Ok(plan.into());
        }
        // Оплаченное или пропущенное заранее (с сегодняшнего дня) тоже остаётся у прежнего плана.
        let (_, far) = all_dates();
        let paid = self
            .deps
            .payments
            .paid(project_id, today, far)
            .await?
            .into_iter()
            .filter(|p| p.plan_id == id)
            .map(|p| p.plan_date);
        let skipped =
            self.repo.skips(project_id, today, far).await?.into_iter().filter(|(p, _)| *p == id).map(|(_, d)| d);
        let yesterday = today.pred_opt().unwrap_or(today);
        let last = paid.chain(skipped).max().map_or(yesterday, |d| d.max(yesterday));
        let (old, next) = before.split(plan, last).map_err(AppError::Validation)?;
        self.repo.continue_series(&old, &next).await?;
        Ok(next.into())
    }

    /// Удаление плана — в корзину: из календаря, списков и бюджета он пропадает, оплаты остаются в ленте,
    /// а вернуть его можно в любой момент ([`Self::restore`]).
    pub async fn delete(&self, project_id: Uuid, user_id: Uuid, id: Uuid) -> AppResult<()> {
        let plan = self.load(project_id, id).await?;
        let ids = match self.loan_of(project_id, &plan).await? {
            Some(loan) => self.series(project_id, loan.id).await?.iter().map(|p| p.id).collect(),
            None => vec![id],
        };
        if self.repo.trash(project_id, &ids, user_id).await? { Ok(()) } else { Err(not_found(id)) }
    }

    /// Корзина: последние удалённые — сначала.
    pub async fn trashed(&self, project_id: Uuid) -> AppResult<Vec<TrashedPlanDto>> {
        let loans: HashSet<Uuid> = self.repo.loans(project_id).await?.into_iter().map(|l| l.id).collect();
        let list = self.repo.trashed(project_id).await?;
        // Кредит — одной строкой: его последний план.
        let newest = |p: &Plan| {
            let same = list.iter().map(|t| &t.plan).filter(|x| x.series_id == p.series_id);
            same.max_by_key(|x| x.effective_from).is_some_and(|x| x.id == p.id)
        };
        Ok(list
            .iter()
            .filter(|t| !loans.contains(&t.plan.series_id) || newest(&t.plan))
            .map(|t| TrashedPlanDto { loan: loans.contains(&t.plan.series_id), ..t.clone().into() })
            .collect())
    }

    /// Вернуть план из корзины — с тем же id, оплатами и пропусками.
    pub async fn restore(&self, project_id: Uuid, id: Uuid) -> AppResult<()> {
        let list = self.repo.trashed(project_id).await?;
        let plan = &list.iter().find(|t| t.plan.id == id).ok_or_else(|| not_found(id))?.plan;
        let ids = match self.loan_of(project_id, plan).await? {
            Some(loan) => list.iter().map(|t| &t.plan).filter(|p| p.series_id == loan.id).map(|p| p.id).collect(),
            None => vec![id],
        };
        if self.repo.restore(project_id, &ids).await? { Ok(()) } else { Err(not_found(id)) }
    }

    /// Отметить сразу несколько планов: для кого (`all` или пусто — «Для всех»). Возвращает, сколько отмечено.
    pub async fn assign(&self, project_id: Uuid, ids: &[Uuid], person: &str) -> AppResult<u64> {
        let code = recipient_of(Some(person.to_string()))
            .flatten()
            .map(|c| normalize("for_person_code", &c))
            .transpose()
            .map_err(AppError::Validation)?;
        self.check_person(project_id, code.as_deref(), None).await?;
        self.repo.assign(project_id, ids, code.as_deref()).await
    }

    /// Ближайший нерешённый срок каждого активного плана; плана нет в ответе — ждать нечего.
    pub async fn due(&self, project_id: Uuid, today: NaiveDate) -> AppResult<HashMap<Uuid, Due>> {
        let (from, to) = all_dates();
        let mut solved: HashMap<Uuid, BTreeSet<NaiveDate>> = HashMap::new();
        for p in self.deps.payments.paid(project_id, from, to).await? {
            solved.entry(p.plan_id).or_default().insert(p.plan_date);
        }
        for (plan, date) in self.repo.skips(project_id, from, to).await? {
            solved.entry(plan).or_default().insert(date);
        }
        // Месяц кредита без платежа ждать не нужно.
        for (plan, date, _) in self.repo.amounts(project_id).await?.into_iter().filter(|x| x.2.is_zero()) {
            solved.entry(plan).or_default().insert(date);
        }
        let none = BTreeSet::new();
        let plans = self.repo.list(project_id).await?;
        Ok(plans
            .iter()
            .filter(|p| p.active)
            .filter_map(|p| Some((p.id, p.due(today, solved.get(&p.id).unwrap_or(&none))?)))
            .collect())
    }

    /// Удалить все планы проекта (удаление проекта или аккаунта).
    pub async fn purge_project(&self, project_id: Uuid) -> AppResult<u64> {
        self.repo.purge(project_id).await
    }

    /// Вхождения всех активных планов в периоде со статусами, по дате.
    pub async fn occurrences(
        &self,
        project_id: Uuid,
        from: NaiveDate,
        to: NaiveDate,
        today: NaiveDate,
    ) -> AppResult<Vec<OccurrenceDto>> {
        if to < from || (to - from).num_days() > MAX_RANGE_DAYS {
            return Err(AppError::Validation(format!("период: от 1 дня до {MAX_RANGE_DAYS} дней")));
        }
        let plans = self.repo.list(project_id).await?;
        let facts = self.facts(project_id, from, to).await?;
        let mut out = Vec::new();
        for plan in &plans {
            out.extend(plan.dates(from, to).into_iter().filter_map(|date| facts.occurrence(plan, date, today)));
        }
        out.sort_by(|a, b| a.date.cmp(&b.date).then(a.plan.name.cmp(&b.plan.name)));
        Ok(out)
    }

    /// Оплаты, пропуски и свои суммы для вхождений периода.
    pub(crate) async fn facts(&self, project_id: Uuid, from: NaiveDate, to: NaiveDate) -> AppResult<Facts> {
        let paid = self.deps.payments.paid(project_id, from, to).await?;
        let mut amounts: HashMap<Uuid, Amounts> = HashMap::new();
        for (plan, date, amount) in self.repo.amounts(project_id).await? {
            amounts.entry(plan).or_default().insert(date, amount);
        }
        Ok(Facts {
            paid: paid.into_iter().map(|p| ((p.plan_id, p.plan_date), p)).collect(),
            skips: self.repo.skips(project_id, from, to).await?.into_iter().collect(),
            amounts,
            currencies: self.account_currencies(project_id).await?,
        })
    }

    /// Одно вхождение (для страницы подтверждения).
    pub async fn occurrence(
        &self,
        project_id: Uuid,
        plan_id: Uuid,
        date: NaiveDate,
        today: NaiveDate,
    ) -> AppResult<OccurrenceDto> {
        let plan = self.load(project_id, plan_id).await?;
        if !plan.occurs_on(date) {
            return Err(AppError::NotFound(format!("план {plan_id} не приходится на {date}")));
        }
        self.occurrences(project_id, date, date, today)
            .await?
            .into_iter()
            .find(|o| o.plan.id == plan_id)
            .ok_or_else(|| AppError::NotFound(format!("вхождение {plan_id} / {date} не найдено")))
    }

    /// Публичный контракт для операций: тип плана и пропущено ли его вхождение `date`.
    /// `None` — плана нет в проекте или дата не из его правила (в т. ч. после `end_on`).
    pub async fn occurrence_kind(
        &self,
        project_id: Uuid,
        plan_id: Uuid,
        date: NaiveDate,
    ) -> AppResult<Option<(String, bool)>> {
        let Some(plan) = self.repo.find(project_id, plan_id).await? else { return Ok(None) };
        let none = |x: &(Uuid, NaiveDate, Decimal)| x.0 == plan_id && x.1 == date && x.2.is_zero();
        if !plan.occurs_on(date) || self.repo.amounts(project_id).await?.iter().any(none) {
            return Ok(None);
        }
        let skipped = self.repo.skips(project_id, date, date).await?.iter().any(|(p, _)| *p == plan_id);
        Ok(Some((plan.tx_kind, skipped)))
    }

    /// Публичный контракт для категорий: есть ли планы на категорию, хотя бы в корзине (тогда её тип не меняется).
    pub async fn uses_category(&self, project_id: Uuid, code: &str) -> AppResult<bool> {
        self.repo.uses_category(project_id, code).await
    }

    /// Пропустить вхождение (без транзакции). У кредита со сроком пропущенный платёж переносится в конец: долг от
    /// пропуска не уменьшается; тогда в ответе — его новая дата.
    pub async fn skip(
        &self,
        project_id: Uuid,
        user_id: Uuid,
        plan_id: Uuid,
        date: NaiveDate,
    ) -> AppResult<Option<NaiveDate>> {
        let today = chrono::Local::now().date_naive();
        let occ = self.occurrence(project_id, plan_id, date, today).await?;
        if occ.status == "PAID" {
            return Err(AppError::Conflict("вхождение уже оплачено — сначала удалите транзакцию".into()));
        }
        if occ.status == "SKIPPED" {
            return Ok(None);
        }
        if let Some(to) = self.skip_loan(project_id, user_id, &occ.plan, date).await? {
            return Ok(Some(to));
        }
        self.repo.add_skip(project_id, plan_id, date, user_id).await?;
        Ok(None)
    }

    /// Вернуть пропущенное вхождение в «ожидается».
    pub async fn unskip(&self, project_id: Uuid, plan_id: Uuid, date: NaiveDate) -> AppResult<()> {
        let plan = self.load(project_id, plan_id).await?;
        if self.unskip_loan(project_id, &plan, date).await? {
            return Ok(());
        }
        self.repo.remove_skip(project_id, plan_id, date).await
    }

    // ---- для страниц ----

    pub async fn account_choices(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<Choice>> {
        self.deps.accounts.choices(project_id, lang).await
    }

    pub async fn category_choices(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<Choice>> {
        self.deps.categories.choices(project_id, lang).await
    }

    /// Пересчёт сумм в базовую валюту проекта.
    pub async fn to_base(&self, project_id: Uuid, base_currency: &str) -> AppResult<ToBase> {
        Ok(ToBase::new(base_currency, self.deps.rates.all(project_id).await?))
    }

    /// Валюты счетов: код счёта → код валюты.
    pub async fn account_currencies(&self, project_id: Uuid) -> AppResult<HashMap<String, String>> {
        Ok(self.deps.accounts.currencies(project_id).await?.into_iter().collect())
    }

    /// Люди проекта, с архивными (форма показывает активных и получателя самого плана), имена — на языке `lang`.
    pub async fn people(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<PersonInfo>> {
        self.deps.people.all(project_id, lang).await
    }

    pub async fn category_titles(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<(String, String)>> {
        self.deps.categories.titles(project_id, lang).await
    }

    pub(crate) async fn load(&self, project_id: Uuid, id: Uuid) -> AppResult<Plan> {
        self.repo.find(project_id, id).await?.ok_or_else(|| not_found(id))
    }

    /// Для кого — активный человек проекта; получатель, который у плана уже был (`before`), остаётся и после
    /// архивации, как в операциях.
    pub(crate) async fn check_person(
        &self,
        project_id: Uuid,
        code: Option<&str>,
        before: Option<&str>,
    ) -> AppResult<()> {
        let Some(code) = code.filter(|c| Some(*c) != before) else { return Ok(()) };
        let people = self.deps.people.all(project_id, Lang::default()).await?;
        ensure_ref(people.iter().any(|p| p.code == code && !p.archived), "for_person_code", code)
    }

    pub(crate) async fn check_refs(&self, project_id: Uuid, plan: &Plan) -> AppResult<()> {
        ensure_ref(
            self.deps.accounts.exists(project_id, &plan.account_code).await?,
            "account_code",
            &plan.account_code,
        )?;
        if let Some(to) = &plan.to_account_code {
            ensure_ref(self.deps.accounts.exists(project_id, to).await?, "to_account_code", to)?;
        }
        let Some(code) = &plan.category_code else { return Ok(()) };
        match self.deps.categories.kind_of(project_id, code).await? {
            None => ensure_ref(false, "category_code", code),
            Some(k) if k != plan.tx_kind => {
                Err(AppError::Validation(format!("category_code: категория '{code}' — {k}, а план — {}", plan.tx_kind)))
            }
            Some(_) => Ok(()),
        }
    }
}

pub(crate) fn not_found(id: Uuid) -> AppError {
    AppError::NotFound(format!("План {id} не найден"))
}
