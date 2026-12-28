//! Связка фичи `planning`: оплаты (из транзакций), счета, категории, курсы, люди.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::NaiveDate;
use kernel::error::AppResult;
use kernel::i18n::Lang;
use kernel::web::Choice;
use rust_decimal::Decimal;
use uuid::Uuid;

pub struct PaymentsAdapter(pub Arc<::transactions::Service>);

#[async_trait]
impl ::planning::PaymentsLookup for PaymentsAdapter {
    async fn paid(&self, project_id: Uuid, from: NaiveDate, to: NaiveDate) -> AppResult<Vec<::planning::PaidRef>> {
        Ok(self
            .0
            .payments(project_id, from, to)
            .await?
            .into_iter()
            .map(|p| ::planning::PaidRef {
                plan_id: p.plan_id,
                plan_date: p.plan_date,
                transaction_id: p.transaction_id,
                amount: p.amount,
                currency: p.currency,
                paid_on: p.occurred_on,
            })
            .collect())
    }
}

#[async_trait]
impl ::planning::PaymentsWriter for PaymentsAdapter {
    async fn pay(&self, project_id: Uuid, user_id: Uuid, p: ::planning::NewPayment) -> AppResult<()> {
        let item = ::transactions::dto::ItemInput {
            category_code: Some(p.category_code),
            amount: Some(p.amount),
            ..Default::default()
        };
        let input = ::transactions::dto::TransactionInput {
            occurred_on: p.paid_on,
            tx_kind: "EXPENSE".into(),
            account_code: p.account_code,
            items: vec![item],
            description: Some(p.description),
            description_lang: p.description_lang.upper().into(),
            plan_id: Some(p.plan_id),
            plan_date: Some(p.plan_date),
            for_person_code: p.for_person_code,
            ..Default::default()
        };
        self.0.create(project_id, user_id, input).await?;
        Ok(())
    }
}

pub struct AccountsAdapter(pub Arc<::accounts::Service>);

#[async_trait]
impl ::planning::AccountsLookup for AccountsAdapter {
    async fn exists(&self, project_id: Uuid, code: &str) -> AppResult<bool> {
        self.0.exists(project_id, code).await
    }
    async fn choices(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<Choice>> {
        self.0.choices(project_id, lang).await
    }
    async fn currencies(&self, project_id: Uuid) -> AppResult<Vec<(String, String)>> {
        Ok(self.0.all(project_id, true).await?.into_iter().map(|a| (a.code, a.currency_code)).collect())
    }
}

pub struct CategoriesAdapter(pub Arc<::categories::Service>);

#[async_trait]
impl ::planning::CategoriesLookup for CategoriesAdapter {
    async fn kind_of(&self, project_id: Uuid, code: &str) -> AppResult<Option<String>> {
        self.0.kind_of(project_id, code).await
    }
    async fn choices(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<Choice>> {
        self.0.choices(project_id, lang).await
    }
    async fn titles(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<(String, String)>> {
        Ok(self.0.nodes(project_id, lang).await?.into_iter().map(|n| (n.code, n.title)).collect())
    }
}

pub struct RatesAdapter(pub Arc<::rates::Service>);

#[async_trait]
impl ::planning::RatesLookup for RatesAdapter {
    async fn all(&self, project_id: Uuid) -> AppResult<Vec<(String, NaiveDate, Decimal)>> {
        Ok(self.0.all(project_id).await?.into_iter().map(|r| (r.currency_code, r.rate_date, r.rate)).collect())
    }
}

/// Люди из фичи `people` (без неё все планы — «Для всех»).
#[derive(Default)]
pub struct PeopleAdapter {
    #[cfg(feature = "people")]
    pub people: Option<Arc<::people::Service>>,
}

#[async_trait]
impl ::planning::PeopleLookup for PeopleAdapter {
    async fn all(&self, project_id: Uuid, lang: Lang) -> AppResult<Vec<::planning::PersonInfo>> {
        #[cfg(feature = "people")]
        if let Some(people) = &self.people {
            return Ok(people
                .all(project_id, true)
                .await?
                .into_iter()
                .map(|p| ::planning::PersonInfo {
                    title: p.title(lang),
                    code: p.code,
                    user_id: p.user_id,
                    archived: p.archived,
                })
                .collect());
        }
        let _ = (project_id, lang);
        Ok(Vec::new())
    }
}
