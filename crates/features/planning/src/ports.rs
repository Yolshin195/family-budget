//! Исходящие порты фичи «Планирование».

use std::sync::Arc;

use async_trait::async_trait;
use chrono::NaiveDate;
use kernel::error::AppResult;
use kernel::i18n::Lang;
use kernel::web::Choice;
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::domain::{Plan, TrashedPlan};
use crate::loan::{Change, Loan};

#[async_trait]
pub trait PlanRepository: Send + Sync {
    async fn insert(&self, plan: &Plan) -> AppResult<()>;
    async fn update(&self, plan: &Plan) -> AppResult<()>;
    /// Закрыть план `old` и записать продолжение серии `next` — вместе (смена правила дат, этап 0, Ц4).
    async fn continue_series(&self, old: &Plan, next: &Plan) -> AppResult<()>;
    /// План не из корзины.
    async fn find(&self, project_id: Uuid, id: Uuid) -> AppResult<Option<Plan>>;
    /// Планы без корзины.
    async fn list(&self, project_id: Uuid) -> AppResult<Vec<Plan>>;
    /// Убрать планы в корзину — вместе (у кредита их несколько); `false` — таких планов нет или они уже там.
    /// Пропуски остаются.
    async fn trash(&self, project_id: Uuid, ids: &[Uuid], by: Uuid) -> AppResult<bool>;
    /// Вернуть планы из корзины; `false` — в корзине их нет.
    async fn restore(&self, project_id: Uuid, ids: &[Uuid]) -> AppResult<bool>;
    /// Корзина: последние удалённые — сначала.
    async fn trashed(&self, project_id: Uuid) -> AppResult<Vec<TrashedPlan>>;
    /// Отметить планы (не из корзины): для кого. Возвращает, сколько отмечено.
    async fn assign(&self, project_id: Uuid, ids: &[Uuid], person: Option<&str>) -> AppResult<u64>;
    /// Есть ли планы на категорию — считая корзину: план оттуда можно вернуть.
    async fn uses_category(&self, project_id: Uuid, code: &str) -> AppResult<bool>;
    /// Карточки кредитов, считая те, чьи планы в корзине.
    async fn loans(&self, project_id: Uuid) -> AppResult<Vec<Loan>>;
    /// Свои суммы дат: (план, дата, сумма; 0 — в эту дату платежа нет).
    async fn amounts(&self, project_id: Uuid) -> AppResult<Vec<(Uuid, NaiveDate, Decimal)>>;
    /// Перенесённые в конец пропуски кредитов: (план, дата, куда).
    async fn moves(&self, project_id: Uuid) -> AppResult<Vec<(Uuid, NaiveDate, NaiveDate)>>;
    /// Записать изменения кредита вместе.
    async fn apply(&self, project_id: Uuid, change: &Change) -> AppResult<()>;
    /// Пропуски (plan_id, plan_date) в периоде.
    async fn skips(&self, project_id: Uuid, from: NaiveDate, to: NaiveDate) -> AppResult<Vec<(Uuid, NaiveDate)>>;
    async fn add_skip(&self, project_id: Uuid, plan_id: Uuid, date: NaiveDate, by: Uuid) -> AppResult<()>;
    async fn remove_skip(&self, project_id: Uuid, plan_id: Uuid, date: NaiveDate) -> AppResult<()>;
    /// Удалить все планы и пропуски проекта (удаление проекта или аккаунта).
    async fn purge(&self, project_id: Uuid) -> AppResult<u64>;
}

/// Оплата вхождения плана (её хранит транзакция).
#[derive(Debug, Clone)]
pub struct PaidRef {
    pub plan_id: Uuid,
    pub plan_date: NaiveDate,
    pub transaction_id: Uuid,
    pub amount: Decimal,
    /// Валюта `amount` (счёт оплаты, у перевода — счёт списания).
    pub currency: String,
    pub paid_on: NaiveDate,
}

/// Что нужно от фичи `transactions`.
#[async_trait]
pub trait PaymentsLookup: Send + Sync {
    /// Оплаченные вхождения с датой вхождения в периоде.
    async fn paid(&self, project_id: Uuid, from: NaiveDate, to: NaiveDate) -> AppResult<Vec<PaidRef>>;
}

/// Платёж, который записывает планирование: досрочное закрытие кредита.
#[derive(Debug, Clone)]
pub struct NewPayment {
    /// Вхождение, которое этим оплачено.
    pub plan_id: Uuid,
    pub plan_date: NaiveDate,
    pub account_code: String,
    pub category_code: String,
    pub for_person_code: Option<String>,
    pub amount: Decimal,
    pub paid_on: NaiveDate,
    pub description: String,
    pub description_lang: Lang,
}

/// Запись оплаты в фиче `transactions`.
#[async_trait]
pub trait PaymentsWriter: Send + Sync {
    async fn pay(&self, project_id: Uuid, user_id: Uuid, payment: NewPayment) -> AppResult<()>;
}

/// Что нужно от справочника `accounts`.
#[async_trait]
pub trait AccountsLookup: Send + Sync {
    async fn exists(&self, project_id: Uuid, code: &str) -> AppResult<bool>;
    async fn choices(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<Choice>>;
    /// Валюты счетов: (код счёта, код валюты), включая архивные.
    async fn currencies(&self, project_id: Uuid) -> AppResult<Vec<(String, String)>>;
}

/// Что нужно от справочника `rates`.
#[async_trait]
pub trait RatesLookup: Send + Sync {
    /// Все курсы проекта: (валюта, дата, курс к базовой).
    async fn all(&self, project_id: Uuid) -> AppResult<Vec<(String, NaiveDate, Decimal)>>;
}

/// Что нужно от справочника `categories`.
#[async_trait]
pub trait CategoriesLookup: Send + Sync {
    /// Тип активной категории (EXPENSE / INCOME) или `None`.
    async fn kind_of(&self, project_id: Uuid, code: &str) -> AppResult<Option<String>>;
    async fn choices(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<Choice>>;
    async fn titles(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<(String, String)>>;
}

/// Человек из справочника `people`: для кого план.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonInfo {
    pub code: String,
    /// Имя на языке запроса.
    pub title: String,
    /// Участник проекта: запись того, кто смотрит, в выборе — «Для себя».
    pub user_id: Option<Uuid>,
    pub archived: bool,
}

/// Что нужно от справочника `people`.
#[async_trait]
pub trait PeopleLookup: Send + Sync {
    /// Все люди проекта, с архивными: старый план показывает своего получателя.
    async fn all(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<PersonInfo>>;
}

/// Зависимости фичи. Реализации — crates/app/src/wiring/wire_planning.rs.
pub struct Deps {
    pub payments: Arc<dyn PaymentsLookup>,
    pub writer: Arc<dyn PaymentsWriter>,
    pub accounts: Arc<dyn AccountsLookup>,
    pub categories: Arc<dyn CategoriesLookup>,
    pub rates: Arc<dyn RatesLookup>,
    pub people: Arc<dyn PeopleLookup>,
}
