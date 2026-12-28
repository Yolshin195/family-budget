//! Контракт HTTP API фичи «Планирование» и преобразования DTO ⇄ домен.

use chrono::{DateTime, NaiveDate, Utc};
use kernel::i18n::Lang;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::domain::{Name, Plan, PlanData, Recurrence, TrashedPlan};

/// Плановая операция: создание и изменение.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PlanInput {
    /// Название на языке ввода
    #[schema(example = "Аренда квартиры")]
    pub name: String,
    #[schema(example = "RU")]
    pub name_lang: String,
    #[serde(default)]
    pub name_ru: Option<String>,
    #[serde(default)]
    pub name_en: Option<String>,
    #[serde(default)]
    pub name_th: Option<String>,
    /// EXPENSE / INCOME / TRANSFER
    #[schema(example = "EXPENSE")]
    pub tx_kind: String,
    /// Счёт; у перевода — счёт списания
    pub account_code: String,
    /// Категория (расход и доход)
    #[serde(default)]
    pub category_code: Option<String>,
    /// Счёт зачисления (перевод)
    #[serde(default)]
    pub to_account_code: Option<String>,
    /// Ожидаемая сумма в валюте счёта
    #[schema(value_type = String, example = "15000")]
    pub amount: Decimal,
    /// ONCE / DAILY / WEEKLY / MONTHLY / YEARLY
    #[schema(example = "MONTHLY")]
    pub recurrence: String,
    /// Каждые N единиц правила
    #[serde(default = "one")]
    pub interval: u32,
    pub start_on: NaiveDate,
    #[serde(default)]
    pub end_on: Option<NaiveDate>,
    #[serde(default = "yes")]
    pub active: bool,
    /// Для кого (код из справочника людей); `all` или "" — «Для всех». Не указано — при правке остаётся прежним
    #[serde(default)]
    #[schema(example = "PINPAN")]
    pub for_person_code: Option<String>,
}

/// «Для всех» в запросах (код человека таким быть не может — его занимает справочник).
pub const ALL: &str = "all";

/// Получатель из запроса: `all` или пусто — «Для всех» явно.
pub fn recipient_of(value: Option<String>) -> Option<Option<String>> {
    value.map(|v| Some(v.trim().to_string()).filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case(ALL)))
}

fn one() -> u32 {
    1
}
fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PlanDto {
    pub id: Uuid,
    pub name: String,
    pub name_lang: String,
    pub name_ru: Option<String>,
    pub name_en: Option<String>,
    pub name_th: Option<String>,
    pub tx_kind: String,
    pub account_code: String,
    pub category_code: Option<String>,
    pub to_account_code: Option<String>,
    #[schema(value_type = String)]
    pub amount: Decimal,
    pub recurrence: String,
    pub interval: u32,
    pub start_on: NaiveDate,
    pub end_on: Option<NaiveDate>,
    pub active: bool,
    pub created_by: Uuid,
    /// Серия планов: продолжения после смены правила дат (у первого плана — его id).
    pub series_id: Uuid,
    /// Даты правила раньше этой план не даёт — они в прежнем плане серии.
    pub effective_from: Option<NaiveDate>,
    /// Для кого (код из справочника людей); пусто — «Для всех»
    pub for_person_code: Option<String>,
}

/// План в корзине.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TrashedPlanDto {
    pub plan: PlanDto,
    pub deleted_at: DateTime<Utc>,
    pub deleted_by: Option<Uuid>,
    /// Это кредит: вернётся вся карточка с её платежами
    pub loan: bool,
}

impl From<TrashedPlan> for TrashedPlanDto {
    fn from(t: TrashedPlan) -> Self {
        Self { plan: t.plan.into(), deleted_at: t.deleted_at, deleted_by: t.deleted_by, loan: false }
    }
}

/// Вхождение плана на конкретную дату.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OccurrenceDto {
    pub plan: PlanDto,
    /// Дата по плану
    pub date: NaiveDate,
    /// EXPECTED / OVERDUE / PAID / SKIPPED
    pub status: String,
    /// Валюта ожидаемой суммы — валюта счёта плана
    pub currency: String,
    /// Транзакция оплаты (для PAID)
    pub transaction_id: Option<Uuid>,
    /// Фактически оплачено (для PAID)
    #[schema(value_type = Option<String>)]
    pub paid_amount: Option<Decimal>,
    /// Валюта оплаты (для PAID; счёт оплаты может отличаться от счёта плана)
    pub paid_currency: Option<String>,
    pub paid_on: Option<NaiveDate>,
}

/// Период вхождений, обе границы включительно.
#[derive(Debug, Deserialize, IntoParams)]
pub struct RangeQuery {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

impl PlanInput {
    pub fn into_domain(self) -> Result<PlanData, String> {
        Ok(PlanData {
            name: Name {
                text: self.name,
                lang: Lang::parse(&self.name_lang)
                    .ok_or_else(|| format!("name_lang: '{}' — ожидается RU, EN или TH", self.name_lang))?,
                ru: self.name_ru,
                en: self.name_en,
                th: self.name_th,
            },
            tx_kind: self.tx_kind,
            account_code: self.account_code,
            category_code: self.category_code,
            to_account_code: self.to_account_code,
            amount: self.amount,
            recurrence: Recurrence::parse(&self.recurrence).ok_or_else(|| {
                format!("recurrence: '{}' — ожидается одно из {:?}", self.recurrence, Recurrence::VALUES)
            })?,
            interval: self.interval,
            start_on: self.start_on,
            end_on: self.end_on,
            active: self.active,
            for_person_code: recipient_of(self.for_person_code),
        })
    }
}

impl From<Plan> for PlanDto {
    fn from(p: Plan) -> Self {
        Self {
            id: p.id,
            name: p.name.text,
            name_lang: p.name.lang.upper().into(),
            name_ru: p.name.ru,
            name_en: p.name.en,
            name_th: p.name.th,
            tx_kind: p.tx_kind,
            account_code: p.account_code,
            category_code: p.category_code,
            to_account_code: p.to_account_code,
            amount: p.amount,
            recurrence: p.recurrence.as_str().into(),
            interval: p.interval,
            start_on: p.start_on,
            end_on: p.end_on,
            active: p.active,
            created_by: p.created_by,
            series_id: p.series_id,
            effective_from: p.effective_from,
            for_person_code: p.for_person_code,
        }
    }
}

impl PlanDto {
    fn localized(&self) -> kernel::i18n::Localized<'_> {
        kernel::i18n::Localized {
            original: &self.name,
            lang: Lang::parse(&self.name_lang).unwrap_or_default(),
            ru: self.name_ru.as_deref(),
            en: self.name_en.as_deref(),
            th: self.name_th.as_deref(),
        }
    }

    pub fn title(&self, lang: impl Into<Lang>) -> &str {
        self.localized().show(lang.into())
    }

    pub fn missing_tr(&self, lang: impl Into<Lang>) -> bool {
        self.localized().missing(lang.into())
    }

    /// Текст названия для языка `lang` и его фактический язык (для описания транзакции при оплате).
    pub fn title_with_lang(&self, lang: Lang) -> (String, Lang) {
        let l = self.localized();
        if lang != l.lang && l.translation(lang).is_some() {
            (l.show(lang).to_string(), lang)
        } else {
            (self.name.clone(), l.lang)
        }
    }

    pub fn is_expense(&self) -> bool {
        self.tx_kind == "EXPENSE"
    }

    pub fn is_transfer(&self) -> bool {
        self.tx_kind == "TRANSFER"
    }
}

impl OccurrenceDto {
    pub fn is_open(&self) -> bool {
        self.status == "EXPECTED" || self.status == "OVERDUE"
    }

    /// Сумма вхождения и её валюта: фактическая у оплаченного, иначе ожидаемая.
    pub fn shown_amount(&self) -> (Decimal, &str) {
        match (self.paid_amount, &self.paid_currency) {
            (Some(a), Some(c)) => (a, c),
            _ => (self.plan.amount, &self.currency),
        }
    }
}
