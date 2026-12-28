//! Доменная модель «Планирование»: плановые операции, правила повторения, вхождения.

use std::collections::BTreeSet;

use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Utc};
use kernel::code::{normalize, require_text};
use kernel::i18n::{Lang, Localized};
use rust_decimal::Decimal;
use uuid::Uuid;

/// Правило повторения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recurrence {
    Once,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Recurrence {
    pub const VALUES: &'static [&'static str] = &["ONCE", "DAILY", "WEEKLY", "MONTHLY", "YEARLY"];

    pub fn as_str(&self) -> &'static str {
        match self {
            Recurrence::Once => "ONCE",
            Recurrence::Daily => "DAILY",
            Recurrence::Weekly => "WEEKLY",
            Recurrence::Monthly => "MONTHLY",
            Recurrence::Yearly => "YEARLY",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ONCE" => Some(Recurrence::Once),
            "DAILY" => Some(Recurrence::Daily),
            "WEEKLY" => Some(Recurrence::Weekly),
            "MONTHLY" => Some(Recurrence::Monthly),
            "YEARLY" => Some(Recurrence::Yearly),
            _ => None,
        }
    }
}

/// Название на трёх языках: оригинал + язык + переводы.
#[derive(Debug, Clone, PartialEq)]
pub struct Name {
    pub text: String,
    pub lang: Lang,
    pub ru: Option<String>,
    pub en: Option<String>,
    pub th: Option<String>,
}

impl Name {
    pub fn localized(&self) -> Localized<'_> {
        Localized {
            original: &self.text,
            lang: self.lang,
            ru: self.ru.as_deref(),
            en: self.en.as_deref(),
            th: self.th.as_deref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub id: Uuid,
    pub project_id: Uuid,
    pub name: Name,
    /// EXPENSE / INCOME / TRANSFER
    pub tx_kind: String,
    pub account_code: String,
    /// Категория расхода или дохода; у перевода — нет.
    pub category_code: Option<String>,
    /// Счёт зачисления перевода.
    pub to_account_code: Option<String>,
    /// Ожидаемая сумма в валюте счёта.
    pub amount: Decimal,
    pub recurrence: Recurrence,
    /// Каждые N единиц правила (N ≥ 1).
    pub interval: u32,
    pub start_on: NaiveDate,
    pub end_on: Option<NaiveDate>,
    pub active: bool,
    pub created_by: Uuid,
    /// Серия: планы, которые продолжают друг друга после смены правила дат. У первого — его id.
    pub series_id: Uuid,
    /// Даты правила раньше этой план не даёт: их оплаты и пропуски остались у прежнего плана серии.
    pub effective_from: Option<NaiveDate>,
    /// Для кого (код из справочника людей); `None` — «Для всех».
    pub for_person_code: Option<String>,
}

/// План в корзине: из календаря и списков он пропал, оплаты и пропуски остались.
#[derive(Debug, Clone, PartialEq)]
pub struct TrashedPlan {
    pub plan: Plan,
    pub deleted_at: DateTime<Utc>,
    /// Кто удалил.
    pub deleted_by: Option<Uuid>,
}

/// Ближайшая нерешённая дата плана.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// Последняя прошедшая дата осталась без оплаты и пропуска.
    Overdue(NaiveDate),
    Next(NaiveDate),
}

#[derive(Debug, Clone)]
pub struct PlanData {
    pub name: Name,
    pub tx_kind: String,
    pub account_code: String,
    pub category_code: Option<String>,
    pub to_account_code: Option<String>,
    pub amount: Decimal,
    pub recurrence: Recurrence,
    pub interval: u32,
    pub start_on: NaiveDate,
    pub end_on: Option<NaiveDate>,
    pub active: bool,
    /// Для кого: `None` — не указано (при правке остаётся прежним), `Some(None)` — «Для всех».
    pub for_person_code: Option<Option<String>>,
}

/// Предел вхождений за один расчёт (защита от DAILY на десятилетия).
pub const MAX_OCCURRENCES: usize = 3700;

impl Plan {
    pub fn create(project_id: Uuid, created_by: Uuid, data: PlanData) -> Result<Self, String> {
        let id = Uuid::new_v4();
        let mut p = Plan {
            id,
            project_id,
            name: data.name.clone(),
            tx_kind: String::new(),
            account_code: String::new(),
            category_code: None,
            to_account_code: None,
            amount: Decimal::ZERO,
            recurrence: data.recurrence,
            interval: 1,
            start_on: data.start_on,
            end_on: None,
            active: true,
            created_by,
            series_id: id,
            effective_from: None,
            for_person_code: None,
        };
        p.change(data)?;
        Ok(p)
    }

    /// То же правило дат: начало, повторение, интервал.
    pub fn same_dates(&self, other: &Plan) -> bool {
        (self.start_on, self.recurrence, self.interval) == (other.start_on, other.recurrence, other.interval)
    }

    /// Есть вхождения раньше `day`.
    pub fn has_dates_before(&self, day: NaiveDate) -> bool {
        day.pred_opt().is_some_and(|last| !self.dates(NaiveDate::MIN, last).is_empty())
    }

    /// Смена правила дат задним числом (этап 0, Ц4): `self` — план до правки, `changed` — после.
    /// Прежний план закрывается датой `last` (вчера или последнее решённое вхождение) и хранит свои
    /// оплаты и пропуски; продолжение серии — новый план с полями `changed`, который действует со
    /// следующего дня. Дата начала остаётся как задал пользователь: от неё считаются даты правила.
    pub fn split(&self, changed: Plan, last: NaiveDate) -> Result<(Plan, Plan), String> {
        let from = last.succ_opt().ok_or("start_on: дата за пределами календаря")?;
        let next = Plan { id: Uuid::new_v4(), series_id: self.series_id, effective_from: Some(from), ..changed };
        if next.dates(from, NaiveDate::MAX).is_empty() {
            return Err(format!(
                "start_on: у нового правила нет дат после {last}, а прошлые вхождения уже в истории — для разового платежа создайте новый план"
            ));
        }
        let mut old = self.clone();
        old.end_on = Some(self.end_on.map_or(last, |e| e.min(last)));
        Ok((old, next))
    }

    pub fn change(&mut self, d: PlanData) -> Result<(), String> {
        if !["EXPENSE", "INCOME", "TRANSFER"].contains(&d.tx_kind.as_str()) {
            return Err(format!("tx_kind: недопустимое значение '{}'", d.tx_kind));
        }
        let account_code = normalize("account_code", &d.account_code)?;
        let present = |v: Option<String>| v.filter(|s| !s.trim().is_empty());
        // Перевод — счёт зачисления вместо категории; расход и доход — категория.
        let (category_code, to_account_code) = if d.tx_kind == "TRANSFER" {
            let to = normalize(
                "to_account_code",
                &present(d.to_account_code).ok_or("to_account_code: выберите счёт зачисления")?,
            )?;
            if to == account_code {
                return Err("to_account_code: счёт зачисления должен отличаться от счёта списания".into());
            }
            (None, Some(to))
        } else {
            (
                Some(normalize(
                    "category_code",
                    &present(d.category_code).ok_or("category_code: выберите категорию")?,
                )?),
                None,
            )
        };
        if d.amount <= Decimal::ZERO {
            return Err("amount: сумма должна быть больше нуля".into());
        }
        if !(1..=366).contains(&d.interval) {
            return Err("interval: от 1 до 366".into());
        }
        if d.end_on.is_some_and(|e| e < d.start_on) {
            return Err("end_on: дата окончания раньше даты начала".into());
        }
        let for_person_code =
            d.for_person_code.map(|p| p.map(|c| normalize("for_person_code", &c)).transpose()).transpose()?;
        let lang = d.name.lang;
        let tr = |l: Lang, v: Option<String>| if l == lang { None } else { kernel::i18n::clean(v) };
        self.name = Name {
            text: require_text("name", &d.name.text)?,
            lang,
            ru: tr(Lang::Ru, d.name.ru),
            en: tr(Lang::En, d.name.en),
            th: tr(Lang::Th, d.name.th),
        };
        self.tx_kind = d.tx_kind;
        self.account_code = account_code;
        self.category_code = category_code;
        self.to_account_code = to_account_code;
        self.amount = d.amount;
        self.recurrence = d.recurrence;
        self.interval = d.interval;
        self.start_on = d.start_on;
        self.end_on = d.end_on;
        self.active = d.active;
        if let Some(code) = for_person_code {
            self.for_person_code = code;
        }
        Ok(())
    }

    /// k-я дата по правилу (k = 0 — дата начала). `None` — даты не существует (за пределами календаря).
    pub(crate) fn nth(&self, k: u32) -> Option<NaiveDate> {
        let n = k.checked_mul(self.interval)?;
        match self.recurrence {
            Recurrence::Once => (k == 0).then_some(self.start_on),
            Recurrence::Daily => self.start_on.checked_add_days(Days::new(n as u64)),
            Recurrence::Weekly => self.start_on.checked_add_days(Days::new(7 * n as u64)),
            // chrono сам переносит 31-е на последний день короткого месяца, 29.02 — на 28.02.
            Recurrence::Monthly => self.start_on.checked_add_months(Months::new(n)),
            Recurrence::Yearly => self.start_on.checked_add_months(Months::new(n.checked_mul(12)?)),
        }
    }

    /// Даты вхождений в периоде [from, to] (без учёта `active`).
    pub fn dates(&self, from: NaiveDate, to: NaiveDate) -> Vec<NaiveDate> {
        let from = self.effective_from.map_or(from, |e| e.max(from));
        let to = self.end_on.map_or(to, |e| e.min(to));
        if to < from || to < self.start_on {
            return Vec::new();
        }
        // Пропускаем заведомо ранние шаги, чтобы не перебирать годы ежедневного плана.
        let mut k: u32 = match self.recurrence {
            Recurrence::Daily if from > self.start_on => ((from - self.start_on).num_days() as u32) / self.interval,
            Recurrence::Weekly if from > self.start_on => {
                ((from - self.start_on).num_days() as u32) / (7 * self.interval)
            }
            Recurrence::Monthly if from > self.start_on => {
                let months =
                    (from.year() - self.start_on.year()) * 12 + from.month() as i32 - self.start_on.month() as i32;
                (months.max(1) as u32 - 1) / self.interval
            }
            _ => 0,
        };
        let mut out = Vec::new();
        while let Some(d) = self.nth(k) {
            if d > to || out.len() >= MAX_OCCURRENCES {
                break;
            }
            if d >= from {
                out.push(d);
            }
            if self.recurrence == Recurrence::Once {
                break;
            }
            k += 1;
        }
        out
    }

    /// Дней, в которые точно попадает хотя бы одна дата правила.
    fn span(&self) -> Days {
        let unit = match self.recurrence {
            Recurrence::Once | Recurrence::Daily => 1,
            Recurrence::Weekly => 7,
            Recurrence::Monthly => 31,
            Recurrence::Yearly => 366,
        };
        Days::new(unit * self.interval as u64 + 1)
    }

    /// Срок для списка планов: последняя прошедшая дата, если по ней нет решения, иначе ближайшая нерешённая
    /// с сегодняшнего дня. `solved` — оплаченные и пропущенные даты плана. `None` — ждать больше нечего.
    pub fn due(&self, today: NaiveDate, solved: &BTreeSet<NaiveDate>) -> Option<Due> {
        let yesterday = today.pred_opt()?;
        let since = match self.recurrence {
            Recurrence::Once => self.start_on.min(yesterday),
            _ => yesterday.checked_sub_days(self.span()).unwrap_or(NaiveDate::MIN),
        };
        if let Some(last) = self.dates(since, yesterday).pop()
            && !solved.contains(&last)
        {
            return Some(Due::Overdue(last));
        }
        // Дальше последней решённой даты и начала правила хватит одного шага.
        let edge = solved.last().copied().unwrap_or(today).max(today).max(self.start_on);
        let to = edge.checked_add_days(self.span()).unwrap_or(NaiveDate::MAX);
        self.dates(today, to).into_iter().find(|d| !solved.contains(d)).map(Due::Next)
    }

    /// `date` — одна из дат правила.
    pub fn occurs_on(&self, date: NaiveDate) -> bool {
        self.dates(date, date).first() == Some(&date)
    }
}

/// Статус вхождения.
#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    /// Ожидается (дата не прошла).
    Expected,
    /// Дата прошла, решения нет.
    Overdue,
    /// Оплачено транзакцией.
    Paid { transaction_id: Uuid, amount: Decimal, paid_on: NaiveDate },
    /// Пропущено.
    Skipped,
}

impl Status {
    pub fn code(&self) -> &'static str {
        match self {
            Status::Expected => "EXPECTED",
            Status::Overdue => "OVERDUE",
            Status::Paid { .. } => "PAID",
            Status::Skipped => "SKIPPED",
        }
    }
}

/// Статус вхождения по фактам: оплата → PAID, пропуск → SKIPPED, иначе по дате.
pub fn status(date: NaiveDate, today: NaiveDate, paid: Option<(Uuid, Decimal, NaiveDate)>, skipped: bool) -> Status {
    match (paid, skipped) {
        (Some((transaction_id, amount, paid_on)), _) => Status::Paid { transaction_id, amount, paid_on },
        (None, true) => Status::Skipped,
        (None, false) if date < today => Status::Overdue,
        _ => Status::Expected,
    }
}

/// Пересчёт в базовую валюту по тому же правилу, что в «Обзоре»: курс на дату, иначе последний
/// известный до неё, иначе самый ранний.
pub struct ToBase {
    base: String,
    /// (валюта, дата, курс к базовой).
    rates: Vec<(String, NaiveDate, Decimal)>,
}

impl ToBase {
    pub fn new(base: &str, rates: Vec<(String, NaiveDate, Decimal)>) -> Self {
        Self { base: base.to_string(), rates }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    /// Сумма в базовой валюте; `None` — курса к базовой нет.
    pub fn convert(&self, currency: &str, amount: Decimal, date: NaiveDate) -> Option<Decimal> {
        if currency == self.base {
            return Some(amount);
        }
        let rate = kernel::rates::rate_on(&self.rates, currency, &self.base, date)?;
        Some((amount * rate).round_dp(2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn plan(r: Recurrence, interval: u32, start: NaiveDate) -> Plan {
        Plan::create(
            Uuid::nil(),
            Uuid::nil(),
            PlanData {
                name: Name {
                    text: "Аренда".into(),
                    lang: Lang::Ru,
                    ru: Some("x".into()),
                    en: Some("Rent".into()),
                    th: None,
                },
                tx_kind: "EXPENSE".into(),
                account_code: "card".into(),
                category_code: Some("rent".into()),
                to_account_code: None,
                amount: Decimal::from(15000),
                recurrence: r,
                interval,
                start_on: start,
                end_on: None,
                active: true,
                for_person_code: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn monthly_on_31st_falls_back_to_last_day() {
        let p = plan(Recurrence::Monthly, 1, d(2026, 1, 31));
        assert_eq!(
            p.dates(d(2026, 1, 1), d(2026, 4, 30)),
            vec![d(2026, 1, 31), d(2026, 2, 28), d(2026, 3, 31), d(2026, 4, 30)]
        );
        assert_eq!(p.name.ru, None, "перевод на язык оригинала не хранится");
    }

    #[test]
    fn monthly_window_in_the_middle() {
        let p = plan(Recurrence::Monthly, 1, d(2025, 3, 5));
        assert_eq!(p.dates(d(2026, 10, 1), d(2026, 10, 31)), vec![d(2026, 10, 5)]);
        let q = plan(Recurrence::Monthly, 3, d(2026, 1, 10));
        assert_eq!(
            q.dates(d(2026, 1, 1), d(2026, 12, 31)),
            vec![d(2026, 1, 10), d(2026, 4, 10), d(2026, 7, 10), d(2026, 10, 10)]
        );
    }

    #[test]
    fn weekly_every_second_week() {
        let p = plan(Recurrence::Weekly, 2, d(2026, 10, 2));
        assert_eq!(p.dates(d(2026, 10, 1), d(2026, 10, 31)), vec![d(2026, 10, 2), d(2026, 10, 16), d(2026, 10, 30)]);
        assert!(p.occurs_on(d(2026, 10, 16)));
        assert!(!p.occurs_on(d(2026, 10, 9)));
    }

    #[test]
    fn once_daily_yearly_and_end() {
        assert_eq!(
            plan(Recurrence::Once, 1, d(2026, 11, 12)).dates(d(2026, 1, 1), d(2027, 12, 31)),
            vec![d(2026, 11, 12)]
        );
        let mut p = plan(Recurrence::Daily, 1, d(2026, 10, 1));
        p.end_on = Some(d(2026, 10, 3));
        assert_eq!(p.dates(d(2026, 9, 1), d(2026, 12, 1)).len(), 3);
        let y = plan(Recurrence::Yearly, 1, d(2024, 2, 29));
        assert_eq!(y.dates(d(2025, 1, 1), d(2025, 12, 31)), vec![d(2025, 2, 28)]);
    }

    /// Список планов: одна понятная дата — пропущенный без решения последний срок или следующий.
    #[test]
    fn due_date() {
        let today = d(2026, 10, 9);
        let none = BTreeSet::new();
        let p = plan(Recurrence::Monthly, 1, d(2025, 3, 5));
        assert_eq!(p.due(today, &none), Some(Due::Overdue(d(2026, 10, 5))), "последний срок, а не самый старый");
        assert_eq!(p.due(today, &BTreeSet::from([d(2026, 10, 5)])), Some(Due::Next(d(2026, 11, 5))));
        let ahead = BTreeSet::from([d(2026, 10, 5), d(2026, 11, 5), d(2026, 12, 5)]);
        assert_eq!(p.due(today, &ahead), Some(Due::Next(d(2027, 1, 5))), "оплачено вперёд");
        assert_eq!(p.due(d(2026, 10, 5), &BTreeSet::from([d(2026, 9, 5)])), Some(Due::Next(d(2026, 10, 5))));
        let once = plan(Recurrence::Once, 1, d(2024, 1, 12));
        assert_eq!(once.due(today, &none), Some(Due::Overdue(d(2024, 1, 12))));
        assert_eq!(once.due(today, &BTreeSet::from([d(2024, 1, 12)])), None, "ждать больше нечего");
        assert_eq!(plan(Recurrence::Once, 1, d(2030, 1, 12)).due(today, &none), Some(Due::Next(d(2030, 1, 12))));
        let far = plan(Recurrence::Yearly, 3, d(2025, 2, 1));
        assert_eq!(far.due(today, &none), Some(Due::Overdue(d(2025, 2, 1))));
        assert_eq!(far.due(today, &BTreeSet::from([d(2025, 2, 1)])), Some(Due::Next(d(2028, 2, 1))));
        let daily = plan(Recurrence::Daily, 1, d(2000, 1, 1));
        assert_eq!(daily.due(today, &none), Some(Due::Overdue(d(2026, 10, 8))), "ежедневный план за 26 лет");
        let mut ended = plan(Recurrence::Monthly, 1, d(2026, 1, 5));
        ended.end_on = Some(d(2026, 9, 30));
        assert_eq!(ended.due(today, &BTreeSet::from([d(2026, 9, 5)])), None);
    }

    /// Для кого: не указано — остаётся прежним, «Для всех» — очищает; код приводится к общему виду.
    #[test]
    fn recipient_is_kept_until_changed() {
        let mut p = plan(Recurrence::Monthly, 1, d(2026, 1, 5));
        let data = |who: Option<Option<&str>>| PlanData {
            name: p.name.clone(),
            tx_kind: "EXPENSE".into(),
            account_code: "card".into(),
            category_code: Some("rent".into()),
            to_account_code: None,
            amount: Decimal::ONE,
            recurrence: Recurrence::Monthly,
            interval: 1,
            start_on: d(2026, 1, 5),
            end_on: None,
            active: true,
            for_person_code: who.map(|w| w.map(Into::into)),
        };
        let (set, keep, clear) = (data(Some(Some("anna"))), data(None), data(Some(None)));
        assert_eq!(p.for_person_code, None, "по умолчанию — для всех");
        p.change(set).unwrap();
        assert_eq!(p.for_person_code.as_deref(), Some("ANNA"));
        p.change(keep).unwrap();
        assert_eq!(p.for_person_code.as_deref(), Some("ANNA"));
        p.change(clear).unwrap();
        assert_eq!(p.for_person_code, None);
    }

    #[test]
    fn statuses() {
        let today = d(2026, 10, 9);
        assert_eq!(status(d(2026, 10, 5), today, None, false), Status::Overdue);
        assert_eq!(status(d(2026, 10, 15), today, None, false), Status::Expected);
        assert_eq!(status(d(2026, 10, 5), today, None, true), Status::Skipped);
        assert_eq!(status(d(2026, 10, 5), today, Some((Uuid::nil(), Decimal::ONE, today)), true).code(), "PAID");
    }

    #[test]
    fn to_base_uses_rate_on_date() {
        let r = |m: u32, v: &str| ("RUB".to_string(), d(2026, m, 1), v.parse::<Decimal>().unwrap());
        let fx = ToBase::new("THB", vec![r(9, "0.4"), r(10, "0.38")]);
        let amount = Decimal::from(150_000);
        assert_eq!(fx.convert("THB", amount, d(2026, 10, 20)), Some(amount), "базовая — как есть");
        assert_eq!(fx.convert("RUB", amount, d(2026, 10, 20)), Some(Decimal::from(57_000)), "курс на дату");
        assert_eq!(
            fx.convert("RUB", amount, d(2026, 9, 20)),
            Some(Decimal::from(60_000)),
            "последний известный до даты"
        );
        assert_eq!(
            fx.convert("RUB", amount, d(2026, 1, 20)),
            Some(Decimal::from(60_000)),
            "раньше всех курсов — самый ранний"
        );
        assert_eq!(fx.convert("USD", amount, d(2026, 10, 20)), None, "курса нет");
    }

    #[test]
    fn validation() {
        let mut data = PlanData {
            name: Name { text: " ".into(), lang: Lang::Ru, ru: None, en: None, th: None },
            tx_kind: "EXPENSE".into(),
            account_code: "A".into(),
            category_code: Some("C".into()),
            to_account_code: None,
            amount: Decimal::ONE,
            recurrence: Recurrence::Monthly,
            interval: 1,
            start_on: d(2026, 1, 1),
            end_on: None,
            active: true,
            for_person_code: None,
        };
        assert!(Plan::create(Uuid::nil(), Uuid::nil(), data.clone()).is_err());
        data.name.text = "X".into();
        data.amount = Decimal::ZERO;
        assert!(Plan::create(Uuid::nil(), Uuid::nil(), data.clone()).is_err());
        data.amount = Decimal::ONE;
        data.end_on = Some(d(2025, 1, 1));
        assert!(Plan::create(Uuid::nil(), Uuid::nil(), data).is_err());
    }
}
